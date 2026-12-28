import Combine
import SwiftUI

enum WaveMode: String, CaseIterable {
  case waves = "Waves"
  case photons = "Single photons"
  case paths = "Which path"
}

// Own the Rust exposure for the lifetime of one optical configuration.
final class WaveSession {
  let handle: OpaquePointer
  init?(_ items: String) {
    guard let h = phaseglass_wave_new(items) else { return nil }
    handle = h
  }
  deinit { phaseglass_wave_free(handle) }
}

private struct Snapshot {
  var image: CGImage?
  var native: StudyPicture?
  var curve = [Double]()
  var counts = [UInt64]()
  var total: UInt64 = 0

  init() {}
  init(_ f: WaveFrame, native: StudyPicture?) {
    self.native = native
    curve = Array(UnsafeBufferPointer(start: f.curve, count: f.width))
    counts = Array(UnsafeBufferPointer(start: f.histogram, count: f.bins))
    total = f.count
    guard native == nil else { return }
    let bytes = Data(bytes: f.rgba, count: f.width * f.height * 4)
    let provider = CGDataProvider(data: bytes as CFData)!
    image = CGImage(
      width: f.width, height: f.height, bitsPerComponent: 8, bitsPerPixel: 32,
      bytesPerRow: f.width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
      bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue),
      provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
  }
}

struct WaveBench: View {
  @EnvironmentObject var s: Studio
  @State private var frame = Snapshot()
  // Mount the native layer with real slit data during the first layout,
  // without waiting for a timer tick or constructing an empty detector plot.
  private var initialFrame: Snapshot {
    guard let wave = s.wave, frame.native == nil, frame.image == nil else { return frame }
    return snapshot(wave, events: 0, clear: false)
  }
  @State private var paused = false
  @State private var rate = 350.0
  @State private var theory = true
  @State private var time = 0.0
  @State private var displayedRevision = -1
  @State private var last = ProcessInfo.processInfo.systemUptime
  private let clock = Timer.publish(every: 1 / 60, on: .main, in: .common).autoconnect()
  private var photons: Bool { s.waveMode == .photons }

  private func draw(_ events: Double = 0, clear: Bool = false) {
    guard let wave = s.wave else { return }
    displayedRevision = s.revision
    frame = snapshot(wave, events: events, clear: clear)
  }
  private func snapshot(_ wave: WaveSession, events: Double, clear: Bool) -> Snapshot {
    // Zero events reads the detector without generating the portable
    // preview. Native wavefronts are evaluated at each drawable pixel.
    var result = phaseglass_wave_frame(wave.handle, time, photons ? events : 0, clear)
    let picture = SlitFrame.make(
      result, time: time, photons: photons, nm: s.document.items[0].wavelength * 1e9)
    if picture == nil {
      if !photons { result = phaseglass_wave_frame(wave.handle, time, -1, false) }
      FrameMeter.shared.frame(CACurrentMediaTime())
    }
    return Snapshot(result, native: picture)
  }
  var body: some View {
    if let issue = s.report.issue {
      Text(issue)
    } else if s.isWave {
      GeometryReader { geo in
        let frame = initialFrame
        VStack(spacing: 12) {
          HStack {
            Picker(
              "View",
              selection: Binding(
                get: { s.waveMode },
                set: { mode in
                  guard s.waveMode != mode else { return }
                  s.waveMode = mode
                  if mode != .photons {
                    s.edit(1) { $0.distinguishability = mode == .paths ? 1 : 0 }
                  }
                  last = ProcessInfo.processInfo.systemUptime
                  paused = false
                  draw(clear: true)
                })
            ) {
              ForEach(WaveMode.allCases, id: \.self) { Text($0.rawValue).tag($0) }
            }.labelsHidden().pickerStyle(.segmented).frame(maxWidth: 380)
            Spacer()
            Button(paused ? "Resume" : "Pause", systemImage: paused ? "play.fill" : "pause.fill") {
              last = ProcessInfo.processInfo.systemUptime
              paused.toggle()
            }
          }
          HStack {
            if photons {
              Text("\(frame.total.formatted()) detections").font(.headline)
              Spacer()
              Button("+1") {
                paused = true
                draw(1)
              }.help("Pause and add one detection")
              Button("Clear") {
                paused = true
                draw(clear: true)
              }
            } else {
              Text(s.waveMode == .paths ? "Path markers" : "Wavefronts").font(.headline)
              Spacer()
              Text("Magnified schematic").foregroundStyle(.secondary)
            }
          }
          Group {
            if let native = frame.native {
              StudySurface(picture: native, monitor: nil, style: s.technical ? .technical : Grade())
            } else if let image = frame.image {
              Image(decorative: image, scale: 1).resizable().interpolation(.high)
            }
          }
          .frame(
            width: max(1, geo.size.width - 40),
            height: max(100, geo.size.height * 0.68 - (photons ? 230 : 194))
          )
          .clipShape(RoundedRectangle(cornerRadius: 10))
          if photons {
            HStack {
              Text("\(Int(rate)) hits/s").frame(minWidth: 80, alignment: .leading)
              Slider(
                value: Binding(get: { log10(rate) }, set: { rate = pow(10, $0).rounded() }),
                in: 0...log10(5000)
              ).accessibilityLabel("Detection rate")
              Toggle("Theory", isOn: $theory)
            }
          }
          HStack {
            Text(photons ? "Detection histogram" : "Detector intensity").font(.headline)
            Spacer()
            Text(photons ? "Relative counts" : watts(s.report.detected) + " received")
              .foregroundStyle(.secondary)
          }
          DetectorPlot(
            frame: frame, photons: photons, theory: theory,
            color: Color(nsColor: lightColor(s.document.items[0].wavelength * 1e9)),
            span: s.document.items[2].size * 1000,
            gain: pow(s.document.items[0].power * 1000, 0.25)
          )
          .frame(height: max(98, geo.size.height * 0.32))
          Text(caption).font(.callout).foregroundStyle(.secondary)
            .frame(maxWidth: .infinity, alignment: .leading).lineLimit(2)
        }
        .monospacedDigit().padding(20)
      }
      .onChange(of: s.revision, initial: true) {
        if displayedRevision != s.revision { draw(clear: true) }
      }
      .onReceive(clock) { _ in
        let now = ProcessInfo.processInfo.systemUptime
        let dt = min(0.1, max(0, now - last))
        // Slider samples do not invalidate the split view. Consume the
        // newest configuration on this tick, even when playback is paused.
        if !paused || displayedRevision != s.revision {
          last = now
          if paused {
            draw(clear: true)
            return
          }
          time += dt
          draw(dt * rate)
        }
      }
    }
  }
  private var caption: String {
    if s.document.items[1].open != "Both" {
      return "One slit gives a broad pattern. Open both to compare."
    }
    switch s.waveMode {
    case .photons: return "Each dot is one hit. Changing the optics clears the exposure."
    case .paths: return "Move from unmarked to marked to watch fringes disappear."
    case .waves: return "Move the slits closer together to spread the fringes apart."
    }
  }
}

private struct DetectorPlot: View {
  let frame: Snapshot
  let photons, theory: Bool
  let color: Color
  let span, gain: Double
  @State private var cursor: Double?
  var body: some View {
    VStack(spacing: 5) {
      Canvas { ctx, size in
        let w = size.width
        let h = size.height
        let top = photons ? 10.0 : h * 0.34
        let base = h - 6
        guard !frame.curve.isEmpty else { return }
        let dx = w / Double(frame.curve.count)
        var path = Path()
        for i in frame.curve.indices {
          let x = Double(i) * dx
          let power = frame.curve[i]
          if !photons {
            let rect = CGRect(x: x, y: 0, width: dx + 0.5, height: top - 8)
            ctx.fill(Path(rect), with: .color(color.opacity(min(1, sqrt(power) * gain))))
          }
          let point = CGPoint(x: x + dx / 2, y: base - power * (base - top))
          if i == 0 { path.move(to: point) } else { path.addLine(to: point) }
        }
        for i in 1...7 {
          let x = Double(i) * w / 8
          ctx.fill(
            Path(CGRect(x: x, y: top, width: 1, height: base - top)),
            with: .color(.white.opacity(i == 4 ? 0.28 : 0.1)))
        }
        if photons {
          let step = w / Double(frame.counts.count)
          let maxCount = Double(max(1, frame.counts.max() ?? 0))
          for i in frame.counts.indices {
            let height = (base - top) * Double(frame.counts[i]) / maxCount
            ctx.fill(
              Path(
                CGRect(
                  x: Double(i) * step, y: base - height, width: step * 0.9, height: height)),
              with: .color(color.opacity(0.78)))
          }
        }
        if !photons || theory {
          ctx.stroke(path, with: .color(photons ? .white : color), lineWidth: 1.7)
        }
        if let cursor {
          ctx.fill(Path(CGRect(x: cursor * w, y: 0, width: 1, height: h)), with: .color(.white))
        }
      }
      .background(
        Color(red: 0.027, green: 0.047, blue: 0.082), in: RoundedRectangle(cornerRadius: 8)
      )
      .clipShape(RoundedRectangle(cornerRadius: 8))
      .overlay {
        GeometryReader { geo in
          Color.clear.contentShape(Rectangle()).onContinuousHover { phase in
            if case .active(let p) = phase {
              cursor = min(1, max(0, p.x / geo.size.width))
            } else {
              cursor = nil
            }
          }
        }
      }
      HStack {
        Text(String(format: "−%.1f mm", span / 2))
        Spacer()
        if let cursor, !frame.curve.isEmpty {
          let x = (cursor - 0.5) * span
          if photons {
            let i = min(frame.counts.count - 1, Int(cursor * Double(frame.counts.count)))
            Text(String(format: "%+.2f mm", x) + " · \(frame.counts[i]) hits")
          } else {
            let i = min(frame.curve.count - 1, Int(cursor * Double(frame.curve.count)))
            Text(String(format: "%+.2f mm · %.1f%% of peak", x, 100 * frame.curve[i]))
          }
        } else {
          Text("0 mm")
        }
        Spacer()
        Text(String(format: "+%.1f mm", span / 2))
      }.font(.caption).foregroundStyle(.secondary)
    }
  }
}

struct WaveInspector: View {
  @EnvironmentObject var s: Studio
  @State private var refresh = 0
  private func slider(
    _ name: String, _ index: Int, _ key: WritableKeyPath<Item, Double>,
    _ scale: Double, _ limits: ClosedRange<Double>, _ unit: String, step: Double = 1
  ) -> some View {
    let value = Binding<Double>(
      get: {
        s.document.items.indices.contains(index)
          ? s.document.items[index][keyPath: key] * scale : limits.lowerBound
      },
      set: { x in
        let snapped = limits.lowerBound + step * ((x - limits.lowerBound) / step).rounded()
        s.edit(index) {
          $0[keyPath: key] = min(limits.upperBound, max(limits.lowerBound, snapped)) / scale
        }
      })
    return VStack(spacing: 3) {
      LabeledContent(
        name,
        value: value.wrappedValue.formatted(.number.precision(.fractionLength(0...2))) + " " + unit)
      Slider(
        value: value, in: limits,
        onEditingChanged: { down in
          if down { s.beginEdit() } else { s.endEdit() }
        }
      ).controlSize(.small).accessibilityLabel(name)
    }.frame(maxWidth: .infinity)
  }
  var body: some View {
    if s.isWave {
      let _ = refresh
      let mask = s.document.items[1]
      ScrollView {
        LazyVStack(alignment: .leading, spacing: 14) {
          Section("Slits") {
            Picker(
              "Open slits",
              selection: Binding(
                get: { mask.open }, set: { value in s.edit(1) { $0.open = value } })
            ) {
              ForEach(["Left", "Both", "Right"], id: \.self) { Text($0) }
            }.pickerStyle(.segmented).labelsHidden()
            slider("Width", 1, \.slit_width, 1e6, 5...30, "µm")
            slider("Spacing", 1, \.spacing, 1e6, 40...160, "µm")
          }
          if s.waveMode != .waves {
            Section("Path markers") {
              slider("Distinguishability", 1, \.distinguishability, 100, 0...100, "%")
              LabeledContent(
                "Fringe visibility",
                value: mask.open == "Both"
                  ? (s.report.visibility ?? 0).formatted(.percent.precision(.fractionLength(0)))
                  : "—")
              HStack {
                Button("Unmarked") { s.edit(1) { $0.distinguishability = 0 } }
                Button("Marked") { s.edit(1) { $0.distinguishability = 1 } }
              }
            }.disabled(mask.open != "Both")
          }
          Section("Laser") {
            slider("Wavelength", 0, \.wavelength, 1e9, 400...700, "nm")
            slider("Power", 0, \.power, 1000, 0.1...5, "mW", step: 0.1)
          }
          Section("Detector") {
            slider("Distance", 2, \.x, 100, 50...200, "cm")
            slider("Screen width", 2, \.size, 1000, 10...120, "mm")
            if mask.open == "Both" && mask.distinguishability < 1 {
              LabeledContent(
                "Fringe spacing", value: String(format: "%.3f mm", (s.report.period ?? 0) * 1000))
            }
            LabeledContent("Received", value: watts(s.report.detected))
          }
        }.padding(16)
      }.monospacedDigit().onReceive(s.readingsChanged) { _ in refresh &+= 1 }
    }
  }
}
