import SwiftUI

// Measure completed canvas frames while the scene is changing. An idle bench
// deliberately schedules no frames, so keep that state separate from slow draws.
@MainActor final class FrameMeter: ObservableObject {
  static let shared = FrameMeter()
  @Published private(set) var fps: Double?
  private var last = 0.0, start = 0.0, count = 0
  private var idle: Timer?
  func frame(_ t: Double, submitted: Double? = nil) {
    guard t > last else { return }

    DragBenchmark.shared.didPresent(t)
    if submitted == nil { FrameBenchmark.shared.generated(t) }
    FrameBenchmark.shared.presented(t, submitted: submitted ?? t)

    if last == 0 || t - last > 0.5 {
      start = t
      count = 0
    } else {
      count += 1
    }
    last = t
    if t - start >= 0.45 {
      fps = Double(count) / (t - start)
      count = 0
      start = t
      idle?.invalidate()
      idle = Timer.scheduledTimer(withTimeInterval: 0.85, repeats: false) { _ in
        Task { @MainActor in self.fps = nil }
      }
    }
  }
}

/// A single status position in the detail column, independent of canvas
/// controls and of the changing width of experiment-specific readouts.
struct FrameRate: View {
  static let inset: CGFloat = 18
  static let width: CGFloat = 48
  static let gutter = inset + width + 12
  @ObservedObject private var meter = FrameMeter.shared

  var body: some View {
    HStack(spacing: 4) {
      Text("FPS")
      Text(meter.fps.map { String(format: "%.0f", $0) } ?? "—")
        .monospacedDigit().frame(width: 22, alignment: .trailing)
    }
    .font(.caption.weight(.medium)).foregroundStyle(.primary.opacity(0.68))
    .lineLimit(1).frame(width: Self.width, height: 36)
    .accessibilityElement(children: .ignore)
    .accessibilityLabel("Frames per second")
    .accessibilityValue(meter.fps.map { String(format: "%.0f", $0) } ?? "Idle")
    .help("Frames per second during playback or interaction. A dash means the canvas is idle.")
  }
}

// Drive the same edit path used by a continuous drag, once per display refresh.
@MainActor final class DragBenchmark: NSObject {
  static let shared = DragBenchmark()
  private var link: CADisplayLink?
  private var start = 0.0
  private var times: [Double] = []
  private var shown: [Double] = []
  func didPresent(_ time: Double) {
    if studio != nil && time - start > 0.7 { shown.append(time) }
  }
  private var costs: [Double] = []
  private var studio: Studio?
  func begin(_ s: Studio) async {
    try? await Task.sleep(for: .milliseconds(800))
    guard let window = NSApp.windows.first(where: { $0.isVisible && $0.frame.width > 800 }) else {
      exit(2)
    }
    window.setContentSize(NSSize(width: 1370, height: 850))
    window.center()

    s.load(0)
    if CommandLine.arguments.contains("--dense") {
      s.edit(0) { $0.samples = 17 }
      s.reflections = true
    }
    print("Traced segments:", s.rays.count)
    s.beginEdit()
    studio = s
    link = window.displayLink(target: self, selector: #selector(step))
    link?.add(to: .main, forMode: .common)
    start = CACurrentMediaTime()
    print("Window", window.frame.size, "scale", window.backingScaleFactor)
  }
  func record(_ elapsed: Double) {
    if studio != nil && CACurrentMediaTime() - start > 0.7 {
      times.append(CACurrentMediaTime())
      costs.append(elapsed)
    }
  }
  @objc func step() {
    let elapsed = CACurrentMediaTime() - start
    if elapsed > 4 && times.count > 2 {
      let fps = Double(times.count - 1) / (times.last! - times.first!)
      let ordered = costs.sorted()
      print(
        String(
          format: "%d completed canvas draws, %.1f FPS, median %.2f ms, p95 %.2f ms", times.count,
          fps, ordered[times.count / 2] * 1000, ordered[Int(Double(times.count) * 0.95)] * 1000))
      if shown.count > 2 {
        print(
          String(
            format: "%.1f presented FPS", Double(shown.count - 1) / (shown.last! - shown.first!)))
      }
      exit(0)
    }
    if elapsed > 12 { exit(2) }
    studio?.edit(1) { $0.angle = (-22 + 0.55 * sin(elapsed * 4)) * .pi / 180 }
  }
}
