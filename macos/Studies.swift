import Combine
import SwiftUI

struct Parameter: Decodable, Equatable {
  let name, unit: String
  let min, max, value, step: Double
  func quantize(_ x: Double) -> Double {
    Swift.min(max, Swift.max(min, min + ((x - min) / step).rounded() * step))
  }
  var choices: [String]? {
    switch name {
    case "Element": return ["Hydrogen", "Helium", "Sodium"]
    case "Reference": return ["Original", "Hydrogen", "Helium", "Sodium", "Carbon dioxide", "Water"]
    case "Molecule": return ["Carbon dioxide", "Water"]
    case "Normal mode": return ["Symmetric stretch", "Bend", "Asymmetric stretch"]
    case "Channel": return ["Composite", "Hα", "O III", "S II"]
    default: return nil
    }
  }
  func label(_ x: Double) -> String {
    if let choices, choices.indices.contains(Int(x - min)) { return choices[Int(x - min)] }
    let digits =
      abs(quantize(x) - x) > 1e-8 ? 4 : step >= 1 ? 0 : step >= 0.1 ? 1 : step >= 0.01 ? 2 : 3
    return x.formatted(.number.precision(.fractionLength(0...digits)))
      + (unit.isEmpty ? "" : " " + unit)
  }
}
struct Mark: Codable, Equatable, Sendable {
  let tool: Int
  var path: [[Double]]
}
// The same analytic spectrum is used for save files and live Systems links.
struct LightSpectrum: Codable, Equatable, Sendable {
  let range: [Double]
  let throughput: Double
  let deficits: [[Double]]
  let temperature: Double
  let lines: [[Double]]
}

struct StudySetup: Codable, Equatable, Sendable {
  let study: String
  var values: [Double]
  var mode: Int
  var line: Beamline? = nil
  var marks: [Mark]? = nil
  var stroke: [[Double]]? = nil
  var section: Double? = nil
  var follow: [Double]? = nil
  var incident: LightSpectrum?
  var comparison: LightSpectrum?
}
struct Study: Decodable {
  let key, name, group, symbol, hint, model, renderer: String
  let controls: [Parameter]
  let modes: [String]
  let drag_axes: Bool
  var preset: StudySetup { StudySetup(study: key, values: controls.map(\.value), mode: 0) }
}
final class StudyReadout: Decodable, Sendable {
  let spectrum: LightSpectrum?
  let outputs: [NodePort]
  let metrics: [[String]]
  let beam: BeamSummary?
  let caption, plot, left, right: String
  let series: [Double]
  let cursor: Double?
}

actor StudyWorker {
  static let shared = StudyWorker()
  static let gallery = StudyWorker()
  func render(_ setup: StudySetup, technical: Bool = false) throws -> (StudyReadout, StudyPicture) {
    try Task.checkCancellation()
    let text = String(decoding: try JSONEncoder().encode(setup), as: UTF8.self)
    if setup.mode == 0, ["blackhole", "accretion", "geodesics"].contains(setup.study),
      let radial = RadialFrame(setup, technical: technical), let field = KerrFrame.filaments
    {
      let info: StudyReadout = try Engine.call("radialFrame", text)
      return (info, StudyPicture(field: field, radial: radial))
    }
    return try raster((technical ? "technical:" : "") + text, StudyReadout.self)
  }
  func raster<T: Decodable & Sendable>(_ text: String, _ type: T.Type) throws
    -> (T, StudyPicture)
  {
    try Task.checkCancellation()
    var strokes: MTLBuffer?
    if let gpu = StudyGPU.shared,
      let field = FieldLease(device: gpu.device),
      // The Rust layer invokes the stroke receiver synchronously, before
      // returning the frame. Keep the typed storage alive for that call.
      let raw = withUnsafeMutablePointer(
        to: &strokes,
        { slot in
          phaseglass_study(
            text, field.buffer.contents().assumingMemoryBound(to: UInt8.self), field.buffer.length,
            slot,
            { context, data, count in
              guard let context, let data, let gpu = StudyGPU.shared,
                let copy = gpu.device.makeBuffer(
                  bytes: data, length: count * 32, options: .storageModeShared)
              else { return false }
              context.assumingMemoryBound(to: Optional<MTLBuffer>.self).pointee = copy
              return true
            })
        })
    {
      defer { phaseglass_free(raw) }
      return (
        try JSONDecoder().decode(T.self, from: Data(bytes: raw, count: strlen(raw))),
        StudyPicture(strokes: strokes, lease: field)
      )
    }
    if StudyGPU.shared != nil && text.hasPrefix("world:") {
      throw Problem(error: "Simulation rendering failed.")
    }
    var data = Data(count: 960 * 480 * 4)
    let raw = data.withUnsafeMutableBytes { ptr in
      phaseglass_study(
        text, ptr.baseAddress!.assumingMemoryBound(to: UInt8.self), ptr.count, nil, nil)
    }
    guard let raw else { throw Problem(error: "Unable to compute this experiment.") }
    defer { phaseglass_free(raw) }
    guard let source = CGDataProvider(data: data as CFData),
      let image = CGImage(
        width: 960, height: 480, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: 960 * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue),
        provider: source, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
    else { throw Problem(error: "Unable to display this experiment.") }
    return (
      try JSONDecoder().decode(T.self, from: Data(bytes: raw, count: strlen(raw))),
      StudyPicture(fallback: image)
    )
  }
}

@MainActor final class StudyMonitor: ObservableObject {
  // Keep swapping the Metal surface at solver speed. Refresh labels and
  // the SwiftUI form independently so layout cannot starve the renderer.
  let pictures = PassthroughSubject<StudyPicture, Never>()
  weak var drawables: DrawableQueue?
  private var lastLabels = 0.0
  private var pendingLabels: Task<Void, Never>?
  private(set) var frame: StudyReadout?
  func refreshLabels() {
    pendingLabels?.cancel()
    pendingLabels = nil
    lastLabels = CACurrentMediaTime()
    objectWillChange.send()
  }
  var image: StudyPicture?
  var editing = false
  var generatedAt = 0.0
  var rendered: StudySetup?
  @Published var playing = false
  @Published var parameter = 0
  @Published var speed = 1.0
  // Guided studies are pure functions of a setup. Overlap independent
  // sweeps, but publish in input order. Stateful worlds never use this queue.
  private typealias ResultFrame = (StudyReadout, StudyPicture)
  private struct Job {
    let setup: StudySetup
    let task: Task<ResultFrame, Error>
  }
  private let workers = [StudyWorker(), StudyWorker(), StudyWorker()]
  private var cursor = 0
  private var jobs: [Job] = []
  private var pending: StudySetup?
  private var draining: Task<Void, Never>?
  var canRequest: Bool { jobs.count < workers.count }
  private func enqueue(_ setup: StudySetup, technical: Bool) {
    let worker = workers[cursor]
    cursor = (cursor + 1) % workers.count
    // Begin the solve during the first SwiftUI layout transaction.
    let task = Task.detached(priority: .userInitiated) {
      try await worker.render(setup, technical: technical)
    }
    jobs.append(Job(setup: setup, task: task))
  }
  func request(_ next: StudySetup, in s: Studio) {
    guard canRequest else {
      pending = next
      return
    }
    enqueue(next, technical: s.technical)
    guard draining == nil else { return }
    draining = Task {
      while !Task.isCancelled, let job = jobs.first {
        let result = await job.task.result
        guard !Task.isCancelled else { return }
        jobs.removeFirst()
        if let pending {
          self.pending = nil
          enqueue(pending, technical: s.technical)
        }
        switch result {
        case .success(let output):
          publish(output, for: job.setup)
        case .failure:
          pause(s)
          s.errorMessage = "Unable to render " + job.setup.study
        }
      }
      if !Task.isCancelled { draining = nil }
    }
  }
  func stop(keeping next: StudySetup?) {
    pendingLabels?.cancel()
    pendingLabels = nil
    draining?.cancel()
    draining = nil
    for job in jobs { job.task.cancel() }
    jobs.removeAll()
    pending = nil
    if playing { playing = false }
    if parameter != 0 { parameter = 0 }
    if next != nil && next == rendered { return }
    frame = nil
    image = nil
    rendered = nil
  }
  private func publish(_ result: ResultFrame, for setup: StudySetup) {
    let (readout, picture) = result
    image = picture
    rendered = setup
    frame = readout
    generatedAt = CACurrentMediaTime()
    pictures.send(picture)
    if picture.fallback != nil { FrameMeter.shared.frame(generatedAt) }
    if picture.fallback != nil || generatedAt - lastLabels > 0.085 || !playing && !editing {
      refreshLabels()
    } else if pendingLabels == nil {
      pendingLabels = Task {
        try? await Task.sleep(for: .milliseconds(85))
        if !Task.isCancelled { refreshLabels() }
      }
    }
  }
  func pause(_ s: Studio) {
    if playing {
      playing = false
      s.endEdit()
    }
  }
}

// Create a keyboard responder only while the user is entering a value.
private struct ParameterEditor: View {
  let parameter: Parameter
  @Binding var value: Double
  @Binding var editing: Bool
  @State var input: String
  @FocusState private var focused: Bool
  private func commit() {
    if let x = try? Double(input, format: .number), x.isFinite, abs(value - x) > 1e-8 { value = x }
    editing = false
  }
  var body: some View {
    TextField(parameter.name, text: $input).frame(width: 90).multilineTextAlignment(.trailing)
      .focused($focused).onAppear { focused = true }
      .onSubmit { commit() }.onExitCommand { editing = false }
      .onChange(of: focused) { _, active in if !active && editing { commit() } }
  }
}
private struct ParameterField: View {
  let parameter: Parameter
  @Binding var value: Double
  let pause: () -> Void
  @State private var editing = false
  private func edit() {
    pause()
    editing = true
  }
  var body: some View {
    if editing {
      ParameterEditor(
        parameter: parameter, value: $value, editing: $editing,
        input: value.formatted(.number.grouping(.never).precision(.fractionLength(0...8))))
    } else {
      Text(parameter.label(value)).monospacedDigit().foregroundStyle(.secondary)
        .contentShape(.rect).onTapGesture { edit() }
        .accessibilityAddTraits(.isButton).accessibilityAction { edit() }
        .help(
          "Edit " + parameter.name + " · " + parameter.label(parameter.min) + " to "
            + parameter.label(parameter.max)
        )
        .contextMenu {
          Button("Reset " + parameter.name) {
            pause()
            value = parameter.value
          }
        }
    }
  }
}
struct StudyInspector: View {
  let lab: Study
  let initial: StudySetup
  @ObservedObject var monitor: StudyMonitor
  @State private var ready = false
  var body: some View {
    Group {
      if ready && monitor.image != nil {
        StudyParameters(lab: lab, initial: initial, monitor: monitor)
      } else {
        Text(lab.hint).font(.callout).padding()
          .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
      }
    }.task(id: monitor.image != nil) {
      // Commit the first canvas layout before constructing the sliders,
      // readouts and beamline controls. Do this only once per selection.
      let available = monitor.image != nil
      if available { await Task.yield() }
      if !Task.isCancelled { ready = available }
    }
  }
}

// Rebuilding every slider, formatter and context menu for one changing
// parameter stalls the main thread during a sweep. Only refresh changed rows.
struct StudySlider: View, Equatable {
  let s: Studio
  let study: String
  let stage: Int?
  let i: Int
  let p: Parameter
  let current: Double
  nonisolated static func == (lhs: Self, rhs: Self) -> Bool {
    lhs.s === rhs.s && lhs.study == rhs.study && lhs.stage == rhs.stage
      && lhs.i == rhs.i && lhs.p == rhs.p && lhs.current == rhs.current
  }
  var body: some View {
    let binding = Binding<Double>(
      get: { current },
      set: { x in
        guard x.isFinite, var next = s.document.setup, next.study == study,
          stage == nil || next.line?.stage == stage else { return }
        if let stage {
          next.line?.values[stage][i] = p.quantize(x)
        } else {
          next.values[i] = p.quantize(x)
        }
        s.adjust(next)
      })
    return VStack(spacing: 4) {
      LabeledContent(p.name) {
        ParameterField(parameter: p, value: binding, pause: { s.monitor.pause(s) })
      }
      Slider(
        value: binding, in: p.min...p.max,
        onEditingChanged: { editing in
          if editing {
            s.monitor.pause(s)
            s.beginEdit()
          } else {
            s.endEdit()
          }
        }
      ).controlSize(.small).accessibilityLabel(p.name)
    }.padding(.vertical, 2)
  }
}

private struct StudyParameters: View {
  @EnvironmentObject var s: Studio
  let lab: Study
  let initial: StudySetup
  private var setup: StudySetup {
    guard let current = s.document.setup, current.study == lab.key else { return initial }
    return current
  }
  @ObservedObject var monitor: StudyMonitor
  func slider(_ p: Parameter, _ i: Int, _ stage: Int? = nil) -> some View {
    let current = stage.flatMap { setup.line?.values[$0][i] } ?? setup.values[i]
    return StudySlider(s: s, study: lab.key, stage: stage, i: i, p: p, current: current).equatable()
  }
  var body: some View {
    ScrollView {
      LazyVStack(alignment: .leading, spacing: 14) {
        if lab.key == "rfdrive" {
          Section {
            Button("Send to accelerator", systemImage: "arrow.right.circle") { s.sendRF() }
          }
        }
        if let line = setup.line {
          let stage = s.catalog.stages[line.stage]
          Section(stage.name) {
            ForEach(stage.controls.indices, id: \.self) { i in
              slider(stage.controls[i], i, line.stage)
            }
            Text(stage.hint).font(.callout).foregroundStyle(.secondary).fixedSize(
              horizontal: false, vertical: true)
          }.id(line.stage)
          if setup.follow == nil {
            Section(lab.name) {
              ForEach(s.catalog.outputs[lab.key] ?? [], id: \.self) { i in
                slider(lab.controls[i], i)
              }
            }
          }
        } else {
          Section("Parameters") {
            ForEach(lab.controls.indices, id: \.self) { i in
              if let choices = lab.controls[i].choices {
                Picker(lab.controls[i].name, selection: Binding(
                  get: { Int(setup.values[i] - lab.controls[i].min) },
                  set: { index in
                    monitor.pause(s)
                    var next = setup
                    next.values[i] = Double(index) + lab.controls[i].min
                    s.adjust(next)
                  })
                ) {
                  ForEach(choices.indices, id: \.self) { j in Text(choices[j]).tag(j) }
                }
              } else if lab.controls[i].name == "Brush" {
                let options =
                  lab.group == "Fluid dynamics"
                  ? ["Wall", "Velocity", "Heat", "Cyan", "Amber"]
                  : ["Conductor", "Dielectric", "Source"]
                Picker(
                  "Brush",
                  selection: Binding(
                    get: { Int(setup.values[i]) },
                    set: { x in
                      var next = setup
                      next.values[i] = Double(x)
                      s.adjust(next)
                    })
                ) {
                  ForEach(options.indices, id: \.self) { j in Text(options[j]).tag(j) }
                }
              } else {
                slider(lab.controls[i], i)
              }
            }
            if setup.incident != nil || setup.comparison != nil {
              Button("Detach linked spectra") {
                var next = setup
                next.incident = nil
                next.comparison = nil
                s.adjust(next)
              }
            }
            if setup.paintable && setup.marks != nil {
              Button("Clear drawing") {
                var next = setup
                next.marks = nil
                next.stroke = nil
                s.adjust(next)
              }
            }
          }
        }
        if let f = monitor.frame {
          Section("Results") {
            ForEach(f.metrics.indices, id: \.self) { i in
              LabeledContent(f.metrics[i][0], value: f.metrics[i][1]).monospacedDigit()
            }
          }
          if let beam = f.beam {
            Section("Bunch at undulator") {
              ForEach(beam.readings.indices, id: \.self) { i in
                LabeledContent(beam.readings[i][0], value: beam.readings[i][1]).monospacedDigit()
              }
            }
          }
        }
        Section("Model") {
          Text(
            setup.line == nil
              ? lab.model
              : "First-order transport. Longitudinal plots show arrival time against energy offset with RMS labels. The collective solver uses local current and energy distributions. Power is scaled."
          ).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
      }.padding(16)
    }
  }
}

struct StudyPane<Controls: View>: View {
  @EnvironmentObject var s: Studio
  let lab: Study
  let initial: StudySetup
  private var setup: StudySetup {
    guard let current = s.document.setup, current.study == lab.key else { return initial }
    return current
  }
  @ObservedObject var monitor: StudyMonitor
  let controls: (Bool) -> Controls
  @ObservedObject var tools: SceneTools
  @State private var direction = 1.0
  @State private var controlsReady = false
  private var knobs: [Parameter] {
    if setup.follow != nil {
      return [Parameter(name: "Lattice position", unit: "%", min: 0, max: 100, value: 0, step: 0.1)]
    }
    if let line = setup.line { return s.catalog.stages[line.stage].controls }
    return lab.controls
  }
  private var index: Int { min(monitor.parameter, knobs.count - 1) }
  private var control: Parameter { knobs[index] }
  private var value: Double {
    if let follow = setup.follow { return follow[0] * 100 }
    if let line = setup.line { return line.values[line.stage][index] }
    return setup.values[index]
  }
  private func set(_ x: Double) {
    guard var next = s.document.setup, next.study == lab.key, next.line?.stage == setup.line?.stage
    else { return }
    if next.follow != nil {
      next.follow?[0] = control.quantize(x) / 100
    } else if let stage = setup.line?.stage {
      next.line?.values[stage][index] = control.quantize(x)
    } else {
      next.values[index] = control.quantize(x)
    }
    s.adjust(next)
  }
  private func togglePlay() {
    if monitor.playing {
      monitor.pause(s)
    } else {
      let low = tools.low ?? control.min
      let high = tools.high ?? control.max
      s.beginEdit()
      if value >= high || value < low {
        direction = 1
        set(low)
      }
      monitor.playing = true
    }
  }
  private var playback: some View {
    HStack(spacing: 10) {
      Menu {
        Picker(
          "Sweep",
          selection: Binding(
            get: { index },
            set: { value in
              monitor.pause(s)
              tools.resetRange()
              monitor.parameter = value
              direction = 1
            })
        ) {
          ForEach(knobs.indices, id: \.self) { i in Text(knobs[i].name).tag(i) }
        }
        Divider()
        Button("Set start here") {
          tools.low = value
          if value >= (tools.high ?? control.max) { tools.resetRange() }
        }
        Button("Set end here") {
          tools.high = value
          if value <= (tools.low ?? control.min) { tools.resetRange() }
        }
        Button("Full range") { tools.resetRange() }
        Toggle("Loop", isOn: $tools.loop)
        Divider()
        Picker("Speed", selection: $monitor.speed) {
          Text("¼×").tag(0.25)
          Text("½×").tag(0.5)
          Text("1×").tag(1.0)
          Text("2×").tag(2.0)
        }
      } label: {
        Text(control.name).lineLimit(1)
      }.fixedSize().help("Choose a parameter and sweep speed")
      Button("Step back", systemImage: "backward.frame.fill") {
        monitor.pause(s)
        set(value - control.step)
      }
      Button(
        monitor.playing ? "Pause" : "Play",
        systemImage: monitor.playing ? "pause.fill" : "play.fill"
      ) {
        togglePlay()
      }.keyboardShortcut(.space, modifiers: [])
      Button("Step forward", systemImage: "forward.frame.fill") {
        monitor.pause(s)
        set(value + control.step)
      }
      Slider(
        value: Binding(get: { value }, set: set), in: control.min...control.max,
        onEditingChanged: { down in
          if down {
            monitor.pause(s)
            s.beginEdit()
          } else {
            s.endEdit()
          }
        }
      ).controlSize(.small).accessibilityLabel(control.name)
        .overlay {
          GeometryReader { area in
            ForEach([tools.low, tools.high].compactMap { $0 }, id: \.self) { mark in
              Rectangle().fill(Color.accentColor).frame(width: 2, height: 5).offset(
                x: 6 + (area.size.width - 12) * (mark - control.min) / (control.max - control.min),
                y: -3)
            }
          }.allowsHitTesting(false)
        }
      Text(control.label(value)).monospacedDigit().frame(
        minWidth: 72, alignment: .trailing)
    }.buttonStyle(.plain).labelStyle(.iconOnly).font(.callout)
  }
  private func play() async {
    guard monitor.playing else { return }
    let low = tools.low ?? control.min
    let high = tools.high ?? control.max
    var x = min(high, max(low, value))
    var last = CACurrentMediaTime()
    while monitor.playing && !Task.isCancelled {
      try? await Task.sleep(for: .milliseconds(8))
      guard !Task.isCancelled, monitor.playing else { return }
      // Avoid a queue of stale heavy simulation jobs during playback.
      guard monitor.canRequest else { continue }
      let now = CACurrentMediaTime()
      x += direction * (high - low) * min(0.1, now - last) * monitor.speed / 10
      last = now
      if x >= high {
        x = high
        if !tools.loop {
          set(x)
          monitor.pause(s)
          direction = 1
          return
        }
        direction = -1
      }
      if x <= low {
        x = low
        if !tools.loop {
          set(x)
          monitor.pause(s)
          direction = 1
          return
        }
        direction = 1
      }
      set(x)
    }
  }
  var body: some View {
    let linked = setup.line != nil
    GeometryReader { geometry in
      let narrow = geometry.size.width < 620
      if s.presenting {
        ZStack {
          Color.black
          StudyCanvas(tools: tools, monitor: monitor, lab: lab, setup: setup).aspectRatio(
            2, contentMode: .fit)
        }.ignoresSafeArea()
      } else {
        VStack(alignment: .leading, spacing: linked ? 9 : 12) {
          if let line = setup.line {
            MachineHeader(study: setup.study, stage: line.stage, monitor: monitor)
            if let beam = monitor.frame?.beam {
              GeometryReader { area in
                BeamDashboard(beam: beam, stage: line.stage, width: area.size.width)
              }.frame(height: geometry.size.height < 680 ? 118 : 150)
              if !beam.notice.isEmpty {
                Text(beam.notice).font(.caption).foregroundStyle(.secondary)
              }
            }
          }
          HStack {
            Text(setup.follow != nil ? "Follow a bunch" : lab.name).font(
              linked ? .headline : .title2.weight(.semibold)
            ).lineLimit(1)
              .minimumScaleFactor(0.8)
            Spacer()
            if lab.group == "Acoustics",
              let hz = monitor.frame?.outputs.first(where: { $0.unit == "Hz" })?.value
            {
              ToneButton(hz: hz)
            }
            if !linked && s.catalog.outputs[lab.key] != nil {
              Button("Link accelerator", systemImage: "link") { s.link(true) }.controlSize(.small)
                .help(
                  "Drive this experiment from the accelerator")
            }
            let display = Picker(
              "Display",
              selection: Binding(
                get: { setup.mode },
                set: { value in
                  guard var next = s.document.setup, next.study == lab.key else { return }
                  monitor.pause(s)
                  if next.thermal && value == 2 { next.section = nil }
                  if next.sensor != nil { next.section = nil }
                  next.mode = value
                  s.adjust(next)
                })
            ) {
              ForEach(lab.modes.indices, id: \.self) { i in Text(lab.modes[i]).tag(i) }
            }.labelsHidden()
            if setup.follow != nil {
              Text("Drag a packet or select a dot above").font(.caption).foregroundStyle(.secondary)
            } else if narrow {
              display.pickerStyle(.menu).fixedSize()
            } else {
              display.pickerStyle(.segmented).fixedSize()
            }
          }
          if !linked {
            Text(
              setup.section != nil
                ? (setup.sensor == nil
                  ? "Drag the line through the field to update the profile."
                  : "Drag horizontally to move the sensor. The inset shows its cross-section.")
                : setup.mode > 0 && lab.modes.contains("Spectrometer")
                  ? "Drag to move the wavelength probe and change resolving power. Compare places the reference below."
                  : lab.hint
            ).font(.callout).foregroundStyle(.secondary)
          }
          StudyCanvas(tools: tools, monitor: monitor, lab: lab, setup: setup)
            .help(setup.mode > 0 && lab.modes.contains("Spectrometer")
              ? "Drag horizontally to scan wavelengths, vertically to increase resolving power"
              : lab.drag_axes
              ? "Drag horizontally for \(lab.controls[0].name), vertically for \(lab.controls[1].name)"
              : lab.hint)
            .id(lab.key).aspectRatio(2, contentMode: .fit).frame(
              maxWidth: .infinity, maxHeight: .infinity)
          if let frame = monitor.frame {
            Text(frame.caption).font(.caption).foregroundStyle(.secondary).lineLimit(1)
            StudyPlot(frame: frame, baseline: tools.reference?.frame).frame(
              height: linked ? 72 : 106)
          } else {
            // Reserve the plot and caption so the first image keeps its
            // final size when the readout arrives.
            Color.clear.frame(height: linked ? 72 : 106)
            Text(" ").font(.caption)
          }
          if controlsReady {
            playback
            HStack(spacing: 4) {
              Spacer(minLength: 0)
              SceneButtons(tools: tools, monitor: monitor, setup: setup).fixedSize()
              Spacer(minLength: 0)
              controls(geometry.size.width < 530)
            }
            .padding(.leading, FrameRate.gutter - (narrow ? 13 : 22))
          } else {
            Color.clear.frame(height: 22)
            Color.clear.frame(height: 36)
          }
        }
        .padding(.horizontal, narrow ? 13 : 22).padding(.vertical, FrameRate.inset)
        .frame(width: geometry.size.width, height: geometry.size.height)
      }
    }
    .onChange(of: lab.key) { _, _ in direction = 1 }
    .onChange(of: monitor.parameter) { _, _ in tools.resetRange() }
    .onChange(of: setup.line?.stage) { _, _ in
      tools.resetRange()
      direction = 1
    }
    .onChange(of: setup.follow != nil) { _, _ in
      tools.resetRange()
      direction = 1
    }
    .task(id: monitor.image != nil || s.errorMessage != nil) {
      // Let the first picture reach the canvas before building playback
      // menus. Keep them mounted for later switches and for solver errors.
      guard !controlsReady, monitor.image != nil || s.errorMessage != nil else { return }
      await Task.yield()
      if !Task.isCancelled { controlsReady = true }
    }
    .onReceive(s.playbackCommand) { togglePlay() }
    .task(id: monitor.playing) { await play() }
  }
}

struct StudyPlot: View {
  let frame: StudyReadout
  var baseline: StudyReadout?
  var body: some View {
    let compatible =
      baseline?.plot == frame.plot && baseline?.left == frame.left && baseline?.right == frame.right
    let reference = compatible ? (baseline?.series ?? []) : []
    let low = min(0, frame.series.min() ?? 0, reference.min() ?? 0)
    let high = max(low + 1e-12, frame.series.max() ?? 1, reference.max() ?? 0)
    VStack(spacing: 4) {
      HStack {
        Text(frame.plot).fontWeight(.medium)
        if baseline != nil {
          Text(compatible ? "Dashed baseline" : "Different axes").foregroundStyle(.secondary)
        }
        Spacer()
        Text(String(format: "%.3g … %.3g", low, high)).foregroundStyle(.secondary)
      }
      Canvas { ctx, size in
        var curve = Path()
        for (i, y) in frame.series.enumerated() {
          let p = CGPoint(
            x: size.width * Double(i) / Double(max(1, frame.series.count - 1)),
            y: size.height * (high - y) / (high - low))
          if i == 0 { curve.move(to: p) } else { curve.addLine(to: p) }
        }
        var area = curve
        area.addLine(to: CGPoint(x: size.width, y: size.height))
        area.addLine(to: CGPoint(x: 0, y: size.height))
        area.closeSubpath()
        ctx.fill(
          area,
          with: .linearGradient(
            Gradient(colors: [.primary.opacity(0.23), .primary.opacity(0.02)]),
            startPoint: .zero, endPoint: CGPoint(x: 0, y: size.height)))
        ctx.stroke(curve, with: .color(.primary.opacity(0.8)), lineWidth: 1.3)
        if !reference.isEmpty {
          var path = Path()
          for (i, y) in reference.enumerated() {
            let p = CGPoint(
              x: size.width * Double(i) / Double(max(1, reference.count - 1)),
              y: size.height * (high - y) / (high - low))
            if i == 0 { path.move(to: p) } else { path.addLine(to: p) }
          }
          ctx.stroke(
            path, with: .color(.secondary), style: StrokeStyle(lineWidth: 1.4, dash: [4, 3]))
        }
        if let x = frame.cursor {
          let px = x * size.width
          ctx.fill(
            Path(CGRect(x: px, y: 0, width: 1, height: size.height)), with: .color(.secondary))
        }
      }
      HStack {
        Text(frame.left)
        Spacer()
        Text(frame.right)
      }.foregroundStyle(.secondary)
    }.font(.caption.monospacedDigit())
  }
}
