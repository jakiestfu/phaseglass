import SwiftUI
import UniformTypeIdentifiers

extension Engine {
  static func json<T: Encodable>(_ value: T) throws -> String {
    String(decoding: try JSONEncoder().encode(value), as: UTF8.self)
  }
}
struct Scan: Codable, Equatable, Sendable {
  var version = 1
  var setup: StudySetup
  var x = 0
  var y: Int? = 1
  var n = 11
  var span = 1.0
  var jitter = false
  var gaussian = true
  var seed = 37
  var rows: Int { y == nil && !jitter ? 1 : n }
  init(_ source: StudySetup) {
    setup = source
    if source.line != nil {
      x = 5
      y = 7
      span = 0.4
      setup.follow = nil
    }
    if source.study == "rlc" {
      x = 1
      y = 5
    }
    if source.study == "waist" {
      x = 2
      y = 3
    }
  }
  func axes() throws -> [Parameter] {
    try Engine.call("axes", Engine.json(setup))
  }
  func query(_ k: Int) throws -> String {
    "[\(try Engine.json(self)),\(k%n),\(k/n)]"
  }
  func sample(_ k: Int) throws -> StudySetup {
    try Engine.call("scanPoint", query(k))
  }
}
struct ScanPoint: Codable, Sendable {
  let x: Double
  let y: Double?
  let values: [Double]
  let warning: String
}
struct ScanRow: Decodable, Sendable {
  let names: [String]
  let points: [ScanPoint]
}
struct Record: Codable, Sendable {
  var spec: Scan
  var names: [String] = []
  var points: [ScanPoint] = []
  var pinned: Int?
  var metric = 0
  var goal = 0
  var target = 0.0
  var tolerance = 1.0
  var complete: Bool { points.count == spec.rows * spec.n }
  var valid: [Int] { points.indices.filter { points[$0].warning.isEmpty } }
  func value(_ i: Int) -> Double { points[i].values[metric] }
  func score(_ i: Int) -> Double {
    goal == 0 ? -value(i) : goal == 1 ? value(i) : abs(value(i) - target)
  }
  var best: Int? { valid.min { score($0) < score($1) } }
  // Optimize the worst case over one grid step in either direction.
  // Boundary and truncated neighborhoods cannot certify the requested margin.
  var robust: Int? {
    guard complete, !spec.jitter else { return nil }
    let n = spec.n
    var winner: Int?
    var lowest = Double.infinity
    for k in valid {
      guard k % n > 0, k % n < n - 1 else { continue }
      let offsets = spec.rows == 1 ? [0] : [-n, 0, n]
      let neighborhood = offsets.flatMap { offset in [-1, 0, 1].map { k + offset + $0 } }
      guard neighborhood.allSatisfy({ points.indices.contains($0) && points[$0].warning.isEmpty })
      else { continue }
      let worst = neighborhood.map(score).max()!
      if worst < lowest {
        winner = k
        lowest = worst
      }
    }
    return winner
  }
  func csv(_ axes: [Parameter]) -> String {
    func heading(_ i: Int) -> String {
      [axes[i].name, axes[i].unit].filter { !$0.isEmpty }.joined(separator: " ")
    }
    func quote(_ s: String) -> String {
      "\"" + s.replacingOccurrences(of: "\"", with: "\"\"") + "\""
    }
    var columns = [heading(spec.x)]
    if let y = spec.y { columns.append(heading(y)) }
    var lines = [(columns + names + ["Warning"]).map(quote).joined(separator: ",")]
    for point in points {
      var values = [point.x]
      if let y = point.y { values.append(y) }
      lines.append(
        (values + point.values).map { String($0) }.joined(separator: ",") + ","
          + quote(point.warning))
    }
    return lines.joined(separator: "\n") + "\n"
  }
}
private actor Sampler {
  func row(_ spec: Scan, _ j: Int) throws -> ScanRow {
    try Task.checkCancellation()
    return try Engine.call("scanRow", spec.query(j * spec.n))
  }
}
@MainActor final class Explorer: ObservableObject {
  @Published var run: Record
  @Published var axes: [Parameter] = []
  @Published var busy = false
  @Published var selection: Int?
  @Published var error: String?
  private var task: Task<Void, Never>?
  let preview = StudyMonitor()
  private let sampler = Sampler()
  init(_ record: Record) {
    run = record
    do { axes = try record.spec.axes() } catch { self.error = error.localizedDescription }
  }
  func stop() {
    task?.cancel()
    task = nil
    busy = false
  }
  func select(_ k: Int, in s: Studio) {
    guard run.points.indices.contains(k) else { return }
    selection = k
    do { preview.request(try run.spec.sample(k), in: s) } catch {
      self.error = error.localizedDescription
    }
  }
  func start(in s: Studio) {
    stop()
    let spec = run.spec
    preview.stop(keeping: nil)
    run.pinned = nil
    run.points = []
    selection = nil
    error = nil
    busy = true
    task = Task {
      defer { if !Task.isCancelled { busy = false } }
      do {
        try await Task.sleep(for: .milliseconds(110))
        for row in 0..<spec.rows {
          let part = try await sampler.row(spec, row)
          try Task.checkCancellation()
          guard row == 0 || run.names == part.names else {
            throw Problem(error: "The solver outputs changed during the sweep.")
          }
          if row == 0 {
            if run.names != part.names { run.metric = 0 }
            run.names = part.names
          }
          run.points.append(contentsOf: part.points)
          if selection == nil && row == spec.rows / 2 { select(row * spec.n + spec.n / 2, in: s) }
        }
      } catch is CancellationError {} catch {
        if !Task.isCancelled { self.error = error.localizedDescription }
      }
    }
  }
}
func significant(_ x: Double) -> String { String(format: "%.4g", x) }
struct PreviewPane: View {
  @EnvironmentObject var s: Studio
  @ObservedObject var monitor: StudyMonitor
  var body: some View {
    ZStack {
      Color.black
      if let p = monitor.image {
        if let img = p.fallback {
          Image(decorative: img, scale: 1).resizable()
        } else {
          StudySurface(
            picture: p, monitor: monitor, style: s.technical ? .technical : s.sceneTools.grade)
        }
      } else {
        Image(systemName: "scope").font(.largeTitle).foregroundStyle(.gray)
      }
    }.aspectRatio(2, contentMode: .fit).clipShape(.rect(cornerRadius: 10))
  }
}

struct MapPlot: View {
  let run: Record
  let selected: Int?
  let select: (Int) -> Void
  @Binding var locked: Bool
  var body: some View {
    let values = run.points.map { $0.values[run.metric] }
    let low = values.min() ?? 0
    let high = values.max() ?? 1
    let spec = run.spec
    let cols = spec.n
    let rows = spec.rows
    let jitter = spec.jitter
    let line = rows == 1
    let xs = run.points.map(\.x)
    let ys = run.points.map { $0.y ?? $0.values[run.metric] }
    let xmin = xs.min() ?? 0
    let ymin = ys.min() ?? 0
    let dx = max((xs.max() ?? 1) - xmin, 1e-16)
    let dy = max((ys.max() ?? 1) - ymin, 1e-16)
    VStack(spacing: 6) {
      GeometryReader { geo in
        let size = geo.size
        let w = size.width / Double(cols)
        let h = size.height / Double(rows)
        let point: (Int) -> CGPoint = { i in
          if jitter {
            return CGPoint(
              x: 10 + (xs[i] - xmin) / dx * (size.width - 20),
              y: size.height - 10 - (ys[i] - ymin) / dy * (size.height - 20))
          }
          let y =
            line
            ? 10 + (size.height - 20) * (1 - (values[i] - low) / max(high - low, 1e-16))
            : size.height - (Double(i / cols) + 0.5) * h
          return CGPoint(x: (Double(i % cols) + 0.5) * w, y: y)
        }
        let pick: (CGPoint) -> Void = { p in
          guard w > 0, h > 0 else { return }
          if jitter {
            func distance(_ k: Int) -> Double {
              let a = point(k)
              return hypot(a.x - p.x, a.y - p.y)
            }
            if let i = values.indices.min(by: { distance($0) < distance($1) }) { select(i) }
          } else {
            let i = min(cols - 1, max(0, Int(p.x / w)))
            let j = min(rows - 1, max(0, Int((size.height - p.y) / h)))
            if values.indices.contains(i + j * cols) { select(i + j * cols) }
          }
        }
        Canvas { ctx, _ in
          var curve = Path()
          for i in values.indices {
            let p = point(i)
            let f = (values[i] - low) / max(high - low, 1e-16)
            let color = Color(
              hue: 0.695 - f * 0.21, saturation: 0.80 - 0.6 * pow(f, 3),
              brightness: 0.24 + 0.76 * sqrt(f))
            let dot = CGRect(x: p.x - 4, y: p.y - 4, width: 8, height: 8)
            let rect = CGRect(x: p.x - w / 2, y: p.y - h / 2, width: w + 0.5, height: h + 0.5)
            if line { if i == 0 { curve.move(to: p) } else { curve.addLine(to: p) } }
            ctx.fill(line || jitter ? Path(ellipseIn: dot) : Path(rect), with: .color(color))
            if !run.points[i].warning.isEmpty {
              var slash = Path()
              slash.move(to: CGPoint(x: p.x - 4, y: p.y + 4))
              slash.addLine(to: CGPoint(x: p.x + 4, y: p.y - 4))
              ctx.stroke(slash, with: .color(.orange), lineWidth: 2)
            }
          }
          if line { ctx.stroke(curve, with: .color(.cyan), lineWidth: 1.5) }
          if let i = selected, values.indices.contains(i) {
            let p = point(i)
            let circle = Path(ellipseIn: CGRect(x: p.x - 7, y: p.y - 7, width: 14, height: 14))
            ctx.stroke(circle, with: .color(.black.opacity(0.6)), lineWidth: 4)
            ctx.stroke(circle, with: .color(.white), lineWidth: 2)
          }
        }.background(Color(white: 0.045)).clipShape(.rect(cornerRadius: 10))
          .contentShape(.rect)
          .gesture(
            DragGesture(minimumDistance: 0).onChanged { pick($0.location) }.onEnded { _ in
              locked.toggle()
            }
          )
          .onContinuousHover { phase in if !locked, case .active(let p) = phase { pick(p) } }
          .accessibilityLabel("Parameter map").accessibilityAdjustableAction { dir in
            if !values.isEmpty {
              select(max(0, min(values.count - 1, (selected ?? 0) + (dir == .increment ? 1 : -1))))
            }
          }
      }
      HStack {
        Text(significant(low))
        LinearGradient(
          colors: (0...20).map { i in
            let f = Double(i) / 20
            return Color(
              hue: 0.695 - f * 0.21, saturation: 0.8 - 0.6 * pow(f, 3),
              brightness: 0.24 + 0.76 * sqrt(f))
          }, startPoint: .leading, endPoint: .trailing
        ).frame(height: 6).clipShape(Capsule())
        Text(significant(high))
      }.font(.caption.monospacedDigit()).foregroundStyle(.secondary)
    }
  }
}
