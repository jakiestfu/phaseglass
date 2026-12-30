import SwiftUI

enum Instrument: String, CaseIterable {
  case ruler = "Ruler"
  case angle = "Protractor"
  case note = "Annotation"
  var symbol: String {
    switch self {
    case .ruler: "ruler"
    case .angle: "angle"
    case .note: "text.bubble"
    }
  }
}

enum Measurement: Codable, Equatable {
  case line(CGPoint, CGPoint)
  case angle(CGPoint, CGPoint, CGPoint)
  case note(CGPoint, String)

  var valid: Bool {
    func ok(_ p: CGPoint) -> Bool { abs(p.x) <= 10000 && abs(p.y) <= 10000 }
    switch self {
    case .line(let a, let b): return ok(a) && ok(b)
    case .angle(let a, let b, let c): return ok(a) && ok(b) && ok(c)
    case .note(let a, let text):
      return ok(a) && text.count <= 80 && !text.contains(where: \.isNewline)
    }
  }
}

/// Bench coordinates are meters. Elsewhere measure the projected image, in fractions of its width.
struct MeasureSpace: Equatable {
  var origin: CGPoint
  var x: CGFloat
  var y: CGFloat
  var bench = false

  static func image(_ size: CGSize, zoom: Double, delta: CGSize) -> Self {
    Self(
      origin: CGPoint(
        x: size.width * (1 - zoom) / 2 + delta.width,
        y: size.height * (1 - zoom) / 2 + delta.height),
      x: max(1, size.width * zoom), y: max(1, size.height * zoom))
  }
  var spacing: CGFloat {
    if !bench { return x / 20 }
    let d = pow(10, ceil(log10(19 / x))) * x
    return d > 95 ? d / 5 : d > 48 ? d / 2 : d
  }
  func point(_ p: CGPoint, snap: Bool) -> CGPoint {
    func quantize(_ v: CGFloat) -> CGFloat { snap ? (v / spacing).rounded() * spacing : v }
    return CGPoint(x: quantize(p.x - origin.x) / x, y: quantize(p.y - origin.y) / y)
  }
  func screen(_ p: CGPoint) -> CGPoint { CGPoint(x: p.x * x + origin.x, y: p.y * y + origin.y) }
  func length(_ a: CGPoint, _ b: CGPoint) -> String {
    let d = hypot(a.x - b.x, a.y - b.y) / x
    return bench ? String(format: "%.4g mm", d * 1000) : String(format: "%.2f%% width", d * 100)
  }
  static func sweep(_ center: CGPoint, _ a: CGPoint, _ b: CGPoint) -> Double {
    let delta = atan2(b.y - center.y, b.x - center.x) - atan2(a.y - center.y, a.x - center.x)
    return atan2(sin(delta), cos(delta))
  }
}

@MainActor final class Measurements: ObservableObject {
  nonisolated static let limit = 64
  @Published var active: Instrument? { didSet { rays.removeAll() } }
  @Published var marks: [Measurement] = []
  @Published var snap = false
  @Published var rays: [CGPoint] = []
  @Published var projection: MeasureSpace?
  func reset() {
    active = nil
    marks = []
    snap = false
    projection = nil
  }
  func undo() {
    if !rays.isEmpty { rays.removeLast() } else { _ = marks.popLast() }
  }
  func append(_ mark: Measurement) {
    if marks.count < Self.limit && mark.valid { marks.append(mark) } else { NSSound.beep() }
  }
  var instruction: String {
    if marks.count >= Self.limit { return "Limit reached · Undo or clear" }
    switch active {
    case .ruler: return "Drag to measure"
    case .angle:
      return ["Click the corner", "Set the first side", "Set the second side"][min(2, rays.count)]
    case .note: return "Click to label"
    case nil: return ""
    }
  }
}

struct InstrumentStrip: View {
  @ObservedObject var tools: Measurements
  var body: some View {
    if tools.active != nil {
      VStack(spacing: 5) {
        HStack(spacing: 12) {
          ForEach(Instrument.allCases, id: \.self) { item in
            Button(item.rawValue, systemImage: item.symbol) { tools.active = item }
              .foregroundStyle(tools.active == item ? Color.accentColor : Color.primary)
              .help(item.rawValue)
          }
          Divider().frame(height: 16)
          Button("Snap to Grid", systemImage: "grid") { tools.snap.toggle() }
            .foregroundStyle(tools.snap ? Color.accentColor : Color.primary).help("Snap to grid")
          Button("Undo mark", systemImage: "arrow.uturn.backward") { tools.undo() }
            .disabled(tools.marks.isEmpty && tools.rays.isEmpty).help("Undo last mark")
          Button("Clear", systemImage: "trash") {
            tools.marks = []
            tools.rays = []
          }
          .disabled(tools.marks.isEmpty && tools.rays.isEmpty).help("Clear all marks")
          Button("Done") { tools.active = nil }.fontWeight(.medium)
        }.buttonStyle(.plain).labelStyle(.iconOnly)
        Text(tools.instruction).font(.caption).foregroundStyle(.primary)
      }
      .padding(.horizontal, 16).padding(.vertical, 9)
      .background(.regularMaterial, in: .rect(cornerRadius: 18)).shadow(
        color: .black.opacity(0.12), radius: 6
      )
      .padding(.top, 58)
    }
  }
}

// Give the tool exclusive pointer input over both AppKit benches and SwiftUI scenes.
// Removing this view restores the underlying gestures without a persistent event monitor.
struct MeasurementInput: NSViewRepresentable {
  let drag: (CGPoint, CGPoint, Bool) -> Void
  let hover: (CGPoint?) -> Void
  func makeNSView(context: Context) -> Surface { Surface() }
  func updateNSView(_ view: Surface, context: Context) { view.input = self }

  final class Surface: NSView {
    var input: MeasurementInput?
    var start = CGPoint.zero
    override var isFlipped: Bool { true }
    override func resetCursorRects() { addCursorRect(bounds, cursor: .crosshair) }
    override func updateTrackingAreas() {
      super.updateTrackingAreas()
      for area in trackingAreas where area.owner === self { removeTrackingArea(area) }
      addTrackingArea(
        NSTrackingArea(
          rect: .zero,
          options: [.activeInKeyWindow, .inVisibleRect, .mouseMoved, .mouseEnteredAndExited],
          owner: self, userInfo: nil))
    }
    func local(_ event: NSEvent) -> CGPoint { convert(event.locationInWindow, from: nil) }
    override func mouseMoved(with event: NSEvent) { input?.hover(local(event)) }
    override func mouseExited(with event: NSEvent) { input?.hover(nil) }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseDown(with event: NSEvent) { start = local(event) }
    override func mouseDragged(with event: NSEvent) { input?.drag(start, local(event), false) }
    override func mouseUp(with event: NSEvent) { input?.drag(start, local(event), true) }
  }
}

struct MeasurementLayer: View {
  @ObservedObject var tools: Measurements
  var bench = false
  var interactive = true
  var zoom = 1.0
  var delta = CGSize.zero
  @State private var draft: Measurement?
  @State private var anchor = CGPoint.zero
  @State private var enteringNote = false
  @State private var note = ""
  @FocusState private var editingNote: Bool

  var body: some View {
    GeometryReader { proxy in
      if tools.active != nil || !tools.marks.isEmpty || tools.snap {
        let space =
          bench ? tools.projection : MeasureSpace.image(proxy.size, zoom: zoom, delta: delta)
        if let space {
          Canvas { context, size in
            if tools.snap {
              var grid = Path()
              let step = space.spacing
              for x in stride(
                from: space.origin.x.truncatingRemainder(dividingBy: step),
                through: size.width, by: step)
              {
                grid.move(to: CGPoint(x: x, y: 0))
                grid.addLine(to: CGPoint(x: x, y: size.height))
              }
              for y in stride(
                from: space.origin.y.truncatingRemainder(dividingBy: step),
                through: size.height, by: step)
              {
                grid.move(to: CGPoint(x: 0, y: y))
                grid.addLine(to: CGPoint(x: size.width, y: y))
              }
              context.stroke(grid, with: .color(.white.opacity(0.23)), lineWidth: 1)
              context.stroke(grid, with: .color(.black.opacity(0.17)), lineWidth: 0.5)
            }
            for mark in tools.marks { draw(mark, in: &context, space, size) }
            if let draft { draw(draft, in: &context, space, size) }
            if let v = tools.rays.first {
              draw(.line(v, tools.rays.last!), in: &context, space, size, label: false)
            }
          }
          .clipped().allowsHitTesting(false)
          if interactive && tools.active != nil {
            MeasurementInput { start, location, ended in
              let p = space.point(location, snap: tools.snap)
              if !ended {
                if tools.active == .ruler { draft = .line(space.point(start, snap: tools.snap), p) }
                return
              }
              draft = nil
              switch tools.active {
              case .ruler:
                let a = space.point(start, snap: tools.snap)
                if a != p { tools.append(.line(a, p)) }
              case .angle:
                if tools.rays.first == p { return }
                if tools.rays.count == 2 {
                  tools.append(.angle(tools.rays[0], tools.rays[1], p))
                  tools.rays = []
                } else {
                  tools.rays.append(p)
                }
              case .note:
                note = ""
                anchor = p
                enteringNote = true
              case nil: break
              }
            } hover: { location in
              guard tools.active == .angle else { return }
              draft = nil
              if let location, let a = tools.rays.first {
                let p = space.point(location, snap: tools.snap)
                draft = tools.rays.count == 2 ? .angle(a, tools.rays[1], p) : .line(a, p)
              }
            }
          }
        }
      }
    }
    .onChange(of: tools.active) { draft = nil }
    .onChange(of: tools.rays) { draft = nil }
    .sheet(isPresented: $enteringNote) {
      VStack(alignment: .leading, spacing: 14) {
        Text("Add annotation").font(.headline)
        TextField("Label", text: $note)
          .focused($editingNote).textFieldStyle(.roundedBorder)
          .onSubmit { addNote() }
        HStack {
          Text("\(note.count) / 80").font(.caption.monospacedDigit())
            .foregroundStyle(note.count > 80 ? Color.red : .secondary)
          Spacer()
          Button("Cancel") { enteringNote = false }.keyboardShortcut(.cancelAction)
          Button("Add") { addNote() }.keyboardShortcut(.defaultAction).disabled(!canAdd)
        }
      }.padding(20).frame(width: 350).onAppear { editingNote = true }
    }
  }
  private var canAdd: Bool {
    note.count <= 80 && !note.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
  }
  private func addNote() {
    guard enteringNote, canAdd else { return }
    tools.append(.note(anchor, note.trimmingCharacters(in: .whitespacesAndNewlines)))
    enteringNote = false
  }

  private func draw(
    _ mark: Measurement, in ctx: inout GraphicsContext, _ space: MeasureSpace,
    _ size: CGSize, label: Bool = true
  ) {
    var line = Path()
    var dots = [CGPoint]()
    var text: String
    var position: CGPoint
    switch mark {
    case .line(let u, let v):
      let a = space.screen(u)
      let b = space.screen(v)
      dots = [a, b]
      line.move(to: a)
      line.addLine(to: b)
      position = CGPoint(x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 - 16)
      text = space.length(a, b)
    case .angle(let vertex, let u, let v):
      let c = space.screen(vertex)
      let a = space.screen(u)
      let b = space.screen(v)
      dots = [c, a, b]
      let start = atan2(a.y - c.y, a.x - c.x)
      let sweep = MeasureSpace.sweep(c, a, b)
      line.move(to: a)
      line.addLine(to: c)
      line.addLine(to: b)
      line.move(to: CGPoint(x: c.x + cos(start) * 18, y: c.y + sin(start) * 18))
      line.addRelativeArc(
        center: c, radius: 18, startAngle: .radians(start), delta: .radians(sweep))
      let mid = start + sweep / 2
      position = CGPoint(x: c.x + cos(mid) * 48, y: c.y + sin(mid) * 48)
      text = String(format: "%.1f°", abs(sweep) * 180 / .pi)
    case .note(let a, let value):
      dots = [space.screen(a)]
      position = CGPoint(x: dots[0].x, y: dots[0].y - 21)
      text = value
    }
    ctx.stroke(line, with: .color(.black.opacity(0.55)), lineWidth: 3)
    ctx.stroke(line, with: .color(.white), lineWidth: 1.3)
    for p in dots {
      let dot = Path(ellipseIn: CGRect(x: p.x - 3, y: p.y - 3, width: 6, height: 6))
      ctx.fill(dot, with: .color(.white))
      ctx.stroke(dot, with: .color(.black.opacity(0.65)), lineWidth: 1)
    }
    guard label, CGRect(origin: .zero, size: size).insetBy(dx: -22, dy: -22).contains(position)
    else { return }
    let value = ctx.resolve(
      Text(verbatim: text).font(.system(size: 12, weight: .medium)).monospacedDigit()
        .foregroundColor(.white))
    let fit = value.measure(in: CGSize(width: max(1, min(220, size.width - 22)), height: 100))
    let box = CGRect(
      x: max(9, min(position.x - fit.width / 2, size.width - fit.width - 9)),
      y: max(6, min(position.y - fit.height / 2, size.height - fit.height - 6)), width: fit.width,
      height: fit.height)
    ctx.fill(
      Path(roundedRect: box.insetBy(dx: -6, dy: -3), cornerRadius: 6),
      with: .color(.black.opacity(0.78)))
    ctx.draw(value, in: box)
  }
}
