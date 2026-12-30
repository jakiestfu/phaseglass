import SwiftUI

// Composite the stationary illumination separately. Repainting a cached
// Retina bitmap into the window's floating-point backing consumed most of
// the main thread during a drag, even when the camera hadn't moved.
struct BenchIllumination: View {
  @Environment(\.colorScheme) private var scheme
  var body: some View {
    let dark = scheme == .dark
    let ink = Color(white: dark ? 0.045 : 1)
    EllipticalGradient(
      colors: [Color(white: dark ? 0.064 : 1), ink.opacity(0.94), ink.opacity(0.8),
        ink.opacity(0.42), ink.opacity(0)],
      center: .center, startRadiusFraction: 0.08, endRadiusFraction: 0.5)
      .allowsHitTesting(false)
  }
}

struct OpticalCanvas: NSViewRepresentable {
  @ObservedObject var studio: Studio
  let onReady: (() -> Void)?
  @Environment(\.colorScheme) var scheme
  func makeNSView(context: Context) -> BenchView {
    let v = BenchView()
    v.wantsLayer = true
    return v
  }
  func updateNSView(_ v: BenchView, context: Context) {
    v.studio = studio
    v.onReady = onReady
    studio.canvas = v
    v.dark = scheme == .dark
    v.sync()
  }
}

extension CGPoint {
  static func + (a: Self, b: Self) -> Self { Self(x: a.x + b.x, y: a.y + b.y) }
  static func - (a: Self, b: Self) -> Self { Self(x: a.x - b.x, y: a.y - b.y) }
  static func * (a: Self, b: Double) -> Self { Self(x: a.x * b, y: a.y * b) }
  var length: Double { hypot(x, y) }
  func dot(_ b: Self) -> Double { x * b.x + y * b.y }
}
extension Item {
  var at: CGPoint { CGPoint(x: x, y: y) }
  var axis: CGPoint { CGPoint(x: cos(angle), y: sin(angle)) }
  var tangent: CGPoint { CGPoint(x: -sin(angle), y: cos(angle)) }
  var height: Double {
    switch kind {
    case .source: return diameter / 2
    case .prism: return size / sqrt(3)
    case .guide: return thickness / 2
    default: return size / 2
    }
  }
}

@MainActor final class BenchView: NSView {
  weak var studio: Studio!
  override var isFlipped: Bool { true }
  override var acceptsFirstResponder: Bool { true }
  var dark = false
  var center = CGPoint.zero
  var scale = 1.0
  var reset = -1
  var previous = CGSize.zero
  var factor: Double { scale * studio.zoom }
  let renderer = LightRenderer()
  var onReady: (() -> Void)?
  private enum Drag {
    case pan(CGPoint)
    case move(Int, CGPoint)
    case turn(Int)
  }
  private var drag: Drag?
  private var pointer: CGPoint?
  private var tracking: NSTrackingArea?
  func screen(_ p: CGPoint) -> CGPoint {
    CGPoint(x: bounds.midX, y: bounds.midY) + (p - center) * factor
  }
  func world(_ p: CGPoint) -> CGPoint {
    center + (p - CGPoint(x: bounds.midX, y: bounds.midY)) * (1 / factor)
  }
  var measureSpace: MeasureSpace {
    MeasureSpace(origin: screen(.zero), x: factor, y: factor, bench: true)
  }
  func handle(_ e: Item) -> CGPoint { screen(e.at) - e.tangent * (max(16, e.height * factor) + 26) }
  func sync() {
    if studio.cameraReset != reset || bounds.size != previous { fit() }
    needsDisplay = true
  }
  func fit(padding: CGSize = CGSize(width: 142, height: 228)) {
    guard bounds.width > 0, bounds.height > 0 else { return }
    reset = studio.cameraReset
    previous = bounds.size
    var r = CGRect.null
    for info in studio.report.readings {
      for p in info.points {
        r = r.union(CGRect(x: p[0], y: p[1], width: 0.00001, height: 0.00001))
      }
    }
    if r.isNull { r = CGRect(x: -0.4, y: -0.24, width: 0.8, height: 0.48) }
    center = studio.benchCenter ?? CGPoint(x: r.midX, y: r.midY)
    scale = max(
      0.5,
      min((bounds.width - padding.width) / max(0.45, r.width),
          (bounds.height - padding.height) / max(0.25, r.height)))
  }
  func hit(_ p: CGPoint) -> Int? {
    studio.document.items.indices.reversed().first { i in
      let e = studio.document.items[i]
      let d = p - screen(e.at)
      let x = d.dot(e.axis)
      let y = d.dot(e.tangent)
      let h = e.size * factor / 2
      switch e.kind {
      case .prism: return y <= h / sqrt(3) + 6 && y >= abs(x) * sqrt(3) - 2 * h / sqrt(3) - 10
      case .guide: return abs(x) <= h + 6 && abs(y) <= e.height * factor + 6
      case .source: return (-52...9).contains(x) && abs(y) <= max(16, e.height * factor + 8)
      default: return abs(x) <= 14 && abs(y) <= h + 8
      }
    }
  }
  override func updateTrackingAreas() {
    super.updateTrackingAreas()
    if let tracking { removeTrackingArea(tracking) }
    let new = NSTrackingArea(
      rect: .zero,
      options: [.activeInKeyWindow, .inVisibleRect, .mouseMoved, .mouseEnteredAndExited],
      owner: self)
    addTrackingArea(new)
    tracking = new
  }
  func point(_ event: NSEvent) -> CGPoint { convert(event.locationInWindow, from: nil) }
  override func mouseMoved(with event: NSEvent) {
    let p = point(event)
    pointer = p
    if studio.placing != nil {
      NSCursor.crosshair.set()
    } else if hit(p) != nil || onHandle(p) {
      NSCursor.openHand.set()
    } else {
      NSCursor.arrow.set()
    }
    needsDisplay = true
  }
  override func mouseExited(with event: NSEvent) {
    pointer = nil
    NSCursor.arrow.set()
    needsDisplay = true
  }
  func showHandle(_ e: Item) -> Bool {
    if studio.technical || drag != nil { return true }
    guard let pointer else { return false }
    let r = max(e.height, e.kind == .guide ? e.size / 2 : 0)
    return (pointer - screen(e.at)).length < r * factor + 65
  }
  func onHandle(_ p: CGPoint) -> Bool {
    guard let i = studio.document.selected else { return false }
    return (handle(studio.document.items[i]) - p).length < 11
  }
  override func mouseDown(with event: NSEvent) {
    window?.makeFirstResponder(self)
    let p = point(event)
    if let kind = studio.placing {
      studio.place(kind, at: measureSpace.point(p, snap: studio.measurements.snap))
      return
    }
    studio.beginEdit()
    if let i = studio.document.selected, onHandle(p) {
      drag = .turn(i)
    } else if let i = hit(p) {
      studio.select(i)
      if event.clickCount == 2 { studio.inspector = true }
      drag = .move(i, studio.document.items[i].at - world(p))
    } else {
      drag = .pan(p)
    }
    NSCursor.closedHand.set()
  }
  override func mouseDragged(with event: NSEvent) {
    let p = point(event)
    switch drag {
    case .pan(let start):
      didPan = true
      center = center - (p - start) * (1 / factor)
      studio.benchCenter = center
      drag = .pan(p)
    case .turn(let i):
      studio.edit(i) { e in
        let d = p - screen(e.at)
        e.angle = atan2(d.x, -d.y)
      }
    case .move(let i, let offset):
      let xy = measureSpace.point(p + offset * factor, snap: studio.measurements.snap)
      studio.edit(i) {
        $0.x = xy.x
        $0.y = xy.y
      }
    case nil: break
    }
    needsDisplay = true
  }
  override func mouseUp(with event: NSEvent) {
    if case .pan = drag, event.clickCount > 0, !didPan { studio.select(nil) }
    didPan = false
    drag = nil
    studio.endEdit()
    mouseMoved(with: event)
  }
  private var didPan = false
  override func rightMouseDown(with event: NSEvent) { studio.placing = nil }
  private func zoom(_ event: NSEvent, _ by: Double) {
    let p = point(event)
    let before = world(p)
    studio.changeZoom(by)
    center = center + before - world(p)
    studio.benchCenter = center
    needsDisplay = true
  }
  override func magnify(with event: NSEvent) { zoom(event, 1 + event.magnification) }
  override func scrollWheel(with event: NSEvent) {
    zoom(event, exp(event.scrollingDeltaY * (event.hasPreciseScrollingDeltas ? 0.006 : 0.08)))
  }

  override func viewDidChangeBackingProperties() {
    super.viewDidChangeBackingProperties()
    needsDisplay = true
  }

  override func draw(_ dirtyRect: NSRect) {

    let begin = CACurrentMediaTime()
    defer {
      FrameBenchmark.shared.traceStall("bench draw", since: begin)
      DragBenchmark.shared.record(CACurrentMediaTime() - begin)
    }

    guard let s = studio, let cg = NSGraphicsContext.current?.cgContext else { return }
    if previous != bounds.size || reset != s.cameraReset { fit() }
    let projection = measureSpace
    if s.measurements.projection != projection { s.measurements.projection = projection }
    if s.technical { drawGrid(cg) }
    for (i, e) in s.document.items.enumerated() { drawPart(cg, e, i, s.document.selected == i) }
    let rays = renderer.draw(cg, view: self, studio: s)
    // Commit the first exposure before requesting the inspector's controls.
    if let onReady {
      self.onReady = nil
      DispatchQueue.main.async { onReady() }
    }
    if s.labels {
      for (i, e) in s.document.items.enumerated() {
        let c = screen(e.at)
        guard s.report.readings.indices.contains(i) else { continue }
        let info = s.report.readings[i]
        let y = info.points.map { screen(CGPoint(x: $0[0], y: $0[1])).y }.max() ?? c.y
        var t = e.name
        if e.kind == .source && !e.white { t = String(format: "%.0f nm", e.wavelength * 1e9) }
        if e.kind == .detector { t = "D\(i+1)  ·  " + watts(info.watts) }
        let top =
          (e.kind == .detector && e.axis.y < -0.75)
          || (e.kind == .mirror && c.y < bounds.midY && abs(e.axis.y) > 0.75)
        var loc = CGPoint(
          x: c.x + (e.kind == .source ? -14 : 0), y: top ? 2 * c.y - y - 31 : max(y, c.y + 13) + 22)
        if e.kind == .source {
          loc.y = max(
            loc.y,
            c.y + max(0, -51 * e.axis.y) + max(10, e.height * factor + 5) * abs(e.axis.x) + 16)
        }
        if e.kind == .source && abs(e.axis.y) > 0.8 {
          loc = CGPoint(x: c.x - 43, y: c.y - 18 * e.axis.y)
        }
        if e.kind == .splitter { loc.x += 43 }
        caption(t, loc)
      }
    }
    if let p = pointer, drag == nil {
      if let kind = s.placing {
        let xy = measureSpace.point(p, snap: s.measurements.snap)
        var e = Item(kind: kind, x: xy.x, y: xy.y)
        if kind == .guide { e.size = 0.35 }
        if kind == .splitter || kind == .mirror { e.angle = .pi / 4 }
        cg.saveGState()
        cg.setAlpha(0.5)
        drawPart(cg, e, -1, false)
        cg.restoreGState()
      } else if hit(p) == nil {
        var best = 6.0
        var ray: LightRay?
        for path in rays {
          let d = path.b - path.a
          let m = p - path.a
          let dist = (m - d * min(1, max(0, m.dot(d) / max(1e-10, d.dot(d))))).length
          if dist < best {
            best = dist
            ray = path.r
          }
        }
        if let r = ray {
          let angle =
            r.hit < 0 ? "" : String(format: "  ·  %.2f° incidence", r.incidence * 180 / .pi)
          caption(
            String(format: "%.0f nm  ·  %@ per ray", r.nm, watts(r.watts)) + angle
              + (r.tir == 1 ? "  ·  TIR" : ""), p + CGPoint(x: 0, y: 28), true)
        }
      }
    }
  }
}
