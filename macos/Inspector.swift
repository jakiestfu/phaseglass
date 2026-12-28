import SwiftUI

struct Inspector: View {
  @EnvironmentObject var s: Studio
  @State private var refresh = 0
  @State private var positionVisible = false
  var body: some View {
    let _ = refresh
    VStack(spacing: 0) {
      HStack(spacing: 8) {
        Picker(
          "Component",
          selection: Binding(
            get: { s.document.selected ?? -1 }, set: { s.select($0 < 0 ? nil : $0) })
        ) {
          Text("Bench").tag(-1)
          ForEach(s.document.items.indices, id: \.self) { i in
            Text("\(i+1) · \(s.document.items[i].name)").tag(i)
          }
        }
        .frame(maxWidth: .infinity)
        if s.document.selected != nil {
          Button(role: .destructive) {
            s.delete()
          } label: {
            Image(systemName: "trash").font(.system(size: 13))
              .frame(width: 24, height: 24).contentShape(Rectangle())
          }
          .buttonStyle(.plain).foregroundStyle(.red)
          .accessibilityLabel("Delete Component").help("Delete Component")
        }
      }.padding(.horizontal, 16).padding(.top, 14).padding(.bottom, 4)
      ScrollView {
        LazyVStack(alignment: .leading, spacing: 14) {
          if let i = s.document.selected, s.document.items.indices.contains(i) {
            let item = s.document.items[i]
            // Translation only changes the position fields and detectors.
            // Skip recreating all the other editors on a canvas drag.
            Properties(i: i, e: item, positionVisible: $positionVisible).equatable().id(i)
          } else {
            Section("On the bench") {
              Text(
                "Click + to add a component. Drag an optic to move it, or its round handle to rotate. Drag empty space to pan."
              )
              ForEach(s.document.items.indices, id: \.self) { i in
                let e = s.document.items[i]
                Button {
                  s.select(i)
                } label: {
                  Label(e.name, systemImage: e.kind.symbol)
                }.buttonStyle(.plain)
              }
            }
          }
          if let issue = s.report.issue { Text(issue) }
          forEachDetector
        }.padding(16)
      }
    }.onReceive(s.readingsChanged) { _ in refresh &+= 1 }
  }
  @ViewBuilder var forEachDetector: some View {
    ForEach(s.report.readings.indices, id: \.self) { i in
      if s.document.items.indices.contains(i), s.document.items[i].kind == .detector {
        let r = s.report.readings[i]
        Section("Detector \(i+1)") {
          HStack(alignment: .firstTextBaseline) {
            Text(watts(r.watts)).font(.title2.weight(.medium)).monospacedDigit()
            Spacer()
            if s.report.emitted > 0 {
              Text((r.watts / s.report.emitted).formatted(.percent.precision(.fractionLength(1))))
                .foregroundStyle(.secondary)
            }
          }
          if let span = r.span {
            LabeledContent("Hit span", value: String(format: "%.3f mm", span * 1000))
          }
          if let bands = r.spectrum { SpectrumChart(bands: bands) }
        }
      }
    }
  }
}

private struct SpectrumChart: View {
  let bands: [Double]
  @State var index: Int?
  var body: some View {
    VStack(spacing: 5) {
      GeometryReader { geo in
        let peak = max(1e-30, bands.max() ?? 0)
        let w = geo.size.width / Double(bands.count)
        Canvas { ctx, size in
          for i in bands.indices {
            let h = 3 + (size.height - 3) * bands[i] / peak
            let rect = CGRect(x: Double(i) * w, y: size.height - h, width: max(1, w - 1), height: h)
            let color = Color(nsColor: lightColor(400 + Double(i) * 10))
            ctx.fill(
              Path(roundedRect: rect, cornerRadius: 1.5),
              with: .color(color.opacity(bands[i] > 0 ? 1 : 0.23)))
          }
        }
        .contentShape(Rectangle())
        .onContinuousHover { phase in
          if case .active(let p) = phase {
            index = min(30, max(0, Int(p.x / w)))
          } else {
            index = nil
          }
        }
      }.frame(height: 65)
      HStack {
        if let index {
          Text("\(400+10*index) nm")
          Spacer()
          Text(watts(bands[index]))
        } else {
          Text("400 nm")
          Spacer()
          Text("700 nm")
        }
      }.font(.caption).foregroundStyle(.secondary)
    }.padding(.vertical, 5)
  }
}

private struct Properties: View, Equatable {
  @Binding var positionVisible: Bool
  let positionExpanded: Bool
  init(i: Int, e: Item, positionVisible: Binding<Bool>) {
    self.i = i
    self.e = e
    self._positionVisible = positionVisible
    positionExpanded = positionVisible.wrappedValue
  }
  nonisolated static func == (a: Properties, b: Properties) -> Bool {
    guard a.i == b.i, a.positionExpanded == b.positionExpanded else { return false }
    var visible = a.e
    if !a.positionExpanded {
      visible.x = b.e.x
      visible.y = b.e.y
    }
    return visible == b.e
  }
  @EnvironmentObject var s: Studio
  let i: Int
  let e: Item
  var reading: Reading? { s.report.readings.indices.contains(i) ? s.report.readings[i] : nil }

  func bind<T>(_ key: WritableKeyPath<Item, T>) -> Binding<T> {
    Binding(get: { e[keyPath: key] }, set: { value in s.edit(i) { $0[keyPath: key] = value } })
  }
  func number(
    _ name: String, _ key: WritableKeyPath<Item, Double>, _ scale: Double, _ unit: String,
    _ range: ClosedRange<Double>, log: Bool = false, slider: Bool = true
  ) -> some View {
    let value = Binding<Double>(
      get: { e[keyPath: key] * scale },
      set: { x in
        guard x.isFinite else { return }
        s.edit(i) { $0[keyPath: key] = min(range.upperBound, max(range.lowerBound, x)) / scale }
      })
    let position = Binding<Double>(
      get: { log ? log10(max(value.wrappedValue, range.lowerBound)) : value.wrappedValue },
      set: { value.wrappedValue = log ? pow(10, $0) : $0 })
    return VStack(spacing: 4) {
      HStack(spacing: 4) {
        Text(name).fixedSize()
        Spacer()
        TextField(
          name, value: value, format: .number.precision(.fractionLength(0...5)).grouping(.never)
        )
        .labelsHidden().multilineTextAlignment(.trailing).monospacedDigit().textFieldStyle(
          .roundedBorder
        )
        .frame(maxWidth: 90)
        if !unit.isEmpty { Text(unit).foregroundStyle(.secondary) }
      }
      if slider {
        Slider(
          value: position, in: log ? log10(range.lowerBound)...log10(range.upperBound) : range,
          onEditingChanged: { down in if down { s.beginEdit() } else { s.endEdit() } }
        )
        .controlSize(.small).accessibilityLabel(name)
      }
    }.padding(.vertical, 2)
  }
  var body: some View {
    Section(e.name) {
      number("Rotation", \.angle, 180 / .pi, "°", -180...180)
      switch e.kind {
      case .source: source
      case .prism, .guide: material
      case .splitter: number("Reflectance", \.reflectance, 100, "%", 0...100)
      case .lens:
        Picker(
          "Type",
          selection: Binding(
            get: { e.focal > 0 },
            set: { positive in s.edit(i) { $0.focal = abs($0.focal) * (positive ? 1 : -1) } })
        ) {
          Text("Converging").tag(true)
          Text("Diverging").tag(false)
        }
        number("Focal length", \.focal, e.focal > 0 ? 1000 : -1000, "mm", 1...2000, log: true)
      case .aperture: number("Opening", \.opening, 1000, "mm", 0...(e.size * 1000))
      default: EmptyView()
      }
      if e.kind != .source {
        number(
          e.kind == .prism ? "Side length" : e.kind == .guide ? "Length" : "Width", \.size, 1000,
          "mm", 1...1500, log: true)
      }
    }
    if e.kind == .source, let r = reading, let peak = r.peak, let avg = r.average,
      let irradiance = r.irradiance
    {
      Section("At the source") {
        LabeledContent("Average", value: watts(avg))
        LabeledContent("Peak", value: watts(peak))
        LabeledContent("Peak W/cm²", value: String(format: "%.4g", irradiance / 1e4))
        if let f = r.fluence {
          LabeledContent("Fluence", value: String(format: "%.4g J/cm²", f / 1e4))
          number("Reference", \.threshold, 1e-4, "J/cm²", 1e-5...1000, log: true)
          if f >= e.threshold { Label("Above reference", systemImage: "exclamationmark.triangle") }
          Text("Rectangular pulses · uniform circular source. Reference only.").font(.caption)
            .foregroundStyle(.secondary)
        }
      }
    }
    DisclosureGroup("Position", isExpanded: $positionVisible) {
      number("X", \.x, 1000, "mm", -100000...100000, slider: false)
      number("Y", \.y, 1000, "mm", -100000...100000, slider: false)
    }
  }
  @ViewBuilder var material: some View {
    Picker(
      "Material",
      selection: Binding(
        get: { e.glass },
        set: { glass in
          s.edit(i) {
            $0.glass = glass
            if $0.index < 1 { $0.index = 1.5 }
          }
        })
    ) {
      ForEach(s.catalog.materials, id: \.self) { Text($0).tag($0) }
      Text("Custom").tag("")
    }
    if e.glass.isEmpty { number("Index", \.index, 1, "", 1...3) }
    if let n = reading?.index {
      LabeledContent("Index at 550 nm", value: String(format: "%.5f", n))
      LabeledContent("Critical angle", value: String(format: "%.2f°", asin(1 / n) * 180 / .pi))
    }
    if e.kind == .guide { number("Thickness", \.thickness, 1000, "mm", 1...300) }
  }
  @ViewBuilder var source: some View {
    Picker("Spectrum", selection: bind(\.white)) {
      Text("Single line").tag(false)
      Text("White light").tag(true)
    }
    if !e.white { number("Wavelength", \.wavelength, 1e9, "nm", 400...700) }
    Picker("Emission", selection: bind(\.pulsed)) {
      Text("Continuous").tag(false)
      Text("Pulsed").tag(true)
    }
    if e.pulsed {
      number("Energy", \.energy, 1e3, "mJ", 1e-5...10000, log: true)
      number("Duration", \.duration, 1e9, "ns", 0.001...1000, log: true)
      number("Rate", \.rate, 1, "Hz", 1...1e6, log: true)
    } else {
      number("Power", \.power, 1, "W", 0.00001...1e6, log: true)
    }
    number("Diameter", \.diameter, 1000, "mm", 0.1...250, log: true)
    number("Divergence ±", \.divergence, 1000, "mrad", 0...200)
    Stepper("Rays per line   \(e.samples)", value: bind(\.samples), in: 1...101)
  }
}

struct PulseReadout: View {
  let duration, peak, average: Double
  var body: some View {
    HStack(spacing: 24) {
      VStack(alignment: .leading, spacing: 4) {
        Text("Peak power").font(.caption).foregroundStyle(.secondary)
        Text(watts(peak)).font(.title2.weight(.medium))
        Text(watts(average) + " average").font(.caption)
      }.monospacedDigit()
      VStack {
        Text("Duration · log–log").font(.caption).foregroundStyle(.secondary)
        Canvas { context, size in
          let x = min(1, max(0, (log10(duration) + 12) / 6))
          let end = CGPoint(x: size.width, y: size.height)
          var path = Path()
          path.move(to: .zero)
          path.addLine(to: end)
          context.stroke(path, with: .foreground, lineWidth: 1.5)
          context.fill(
            Path(ellipseIn: CGRect(x: end.x * x - 4, y: end.y * x - 4, width: 8, height: 8)),
            with: .foreground)
        }.frame(height: 26).padding(.horizontal, 10)
        HStack {
          Text("1 ps")
          Spacer()
          Text("1 ns")
          Spacer()
          Text("1 µs")
        }.font(.caption2).foregroundStyle(.secondary)
      }.frame(width: 136)
    }.padding(.vertical, 12).padding(.horizontal, 20).glassEffect(in: .rect(cornerRadius: 20))
  }
}

struct PulseStatus: View {
  @ObservedObject var studio: Studio
  @State private var refresh = 0
  var body: some View {
    let _ = refresh
    Group {
      if let i = studio.document.selected, studio.report.readings.indices.contains(i),
        studio.document.items[i].pulsed, let peak = studio.report.readings[i].peak,
        let average = studio.report.readings[i].average
      {
        PulseReadout(duration: studio.document.items[i].duration, peak: peak, average: average)
      }
    }.onReceive(studio.readingsChanged) { _ in refresh &+= 1 }
  }
}
struct SegmentCount: View {
  @ObservedObject var studio: Studio
  @State private var refresh = 0
  var body: some View {
    let _ = refresh
    Text("\(studio.rays.count) segments").onReceive(studio.readingsChanged) { _ in refresh &+= 1 }
  }
}
