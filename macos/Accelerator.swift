import SwiftUI

struct Stage: Decodable {
  let name, hint: String
  let controls: [Parameter]
}
struct Beamline: Codable, Equatable, Sendable {
  var stage: Int
  var values: [[Double]]
}
final class BeamSummary: Decodable, Sendable {
  struct Plot: Decodable, Sendable {
    let title, label: String
    let scatter: Bool
    let data, second: [[Double]]
    // Rasterize on the study worker. A compound SwiftUI path with thousands
    // of overlapping contours can otherwise block the next slider event.
    func raster() -> CGImage? {
      let width = 560
      let height = 190
      guard
        let ctx = CGContext(
          data: nil, width: width, height: height, bitsPerComponent: 8,
          bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
          bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
      else { return nil }
      let w = Double(width)
      let h = Double(height)
      ctx.setFillColor(red: 0.024, green: 0.031, blue: 0.048, alpha: 1)
      ctx.fill(CGRect(x: 0, y: 0, width: w, height: h))
      ctx.setFillColor(gray: 1, alpha: 0.1)
      for i in 1..<4 {
        ctx.fill(CGRect(x: 0, y: Double(i) * h / 4, width: w, height: 1))
      }
      func pt(_ p: [Double]) -> CGPoint {
        CGPoint(x: p[0] * w, y: h * (0.06 + p[1] * 0.88))
      }
      let blue = CGColor(red: 0.40, green: 0.82, blue: 1, alpha: 1)
      let amber = CGColor(red: 1, green: 0.72, blue: 0.35, alpha: 1)
      ctx.setBlendMode(.plusLighter)
      if scatter {
        ctx.fill(CGRect(x: w / 2, y: 0, width: 1, height: h))
        for p in data {
          let a = pt(p)
          let tint = p[1] > 0.5 ? amber : blue
          ctx.setFillColor(tint)
          ctx.setAlpha(0.055)
          ctx.fill(CGRect(x: a.x - 4, y: a.y - 4, width: 8, height: 8))
          ctx.setAlpha(0.83)
          ctx.fill(CGRect(x: a.x - 1.5, y: a.y - 1.5, width: 3, height: 3))
        }
      } else {
        for (points, tint) in [(data, blue), (second, amber)] where !points.isEmpty {
          ctx.setStrokeColor(tint)
          let path = points.map(pt)
          for thickness in [10.0, 2.6] {
            ctx.setAlpha(thickness > 3 ? 0.10 : 0.95)
            ctx.setLineWidth(thickness)
            ctx.addLines(between: path)
            ctx.strokePath()
          }
        }
      }
      return ctx.makeImage()
    }
  }
  let plots: [CGImage?]
  let stats, readings: [[String]]
  let charts: [Plot]
  let notice: String
  init(from decoder: Decoder) throws {
    struct Data: Decodable {
      let stats, readings: [[String]]
      let charts: [Plot]
      let notice: String
    }
    let value = try Data(from: decoder)
    stats = value.stats
    readings = value.readings
    notice = value.notice
    charts = value.charts
    plots = charts.map { $0.raster() }
  }
}

struct MachineHeader: View {
  @EnvironmentObject var s: Studio
  let study: String
  let stage: Int
  let monitor: StudyMonitor
  var body: some View {
    HStack {
      Label("Accelerator", systemImage: "point.3.connected.trianglepath.dotted")
        .font(.title2.weight(.semibold)).fixedSize()
      Spacer()
      Menu {
        ForEach(
          s.catalog.studies.indices.filter { s.catalog.outputs[s.catalog.studies[$0].key] != nil },
          id: \.self
        ) { i in
          let lab = s.catalog.studies[i]
          Button {
            if study != lab.key { s.loadStudy(i) }
          } label: {
            Label(lab.name, systemImage: study == lab.key ? "checkmark" : lab.symbol)
          }
        }
        Divider()
        Button(s.document.setup?.follow == nil ? "Follow a bunch" : "Return to FEL output") {
          guard var next = s.document.setup else { return }
          monitor.pause(s)
          monitor.parameter = 0
          next.follow = next.follow == nil ? [0.16, 315] : nil
          s.adjust(next)
        }
        Button("Use standalone FEL") { s.link(false) }
      } label: {
        Label(s.study?.name ?? "FEL output", systemImage: "link")
      }.fixedSize().help("Choose the FEL output or unlink the accelerator")
    }
    let stagePicker = Picker(
      "Stage",
      selection: Binding(
        get: { stage },
        set: { stage in
          guard var next = s.document.setup, next.line != nil else { return }
          monitor.pause(s)
          monitor.parameter = 0
          next.line?.stage = stage
          s.adjust(next)
        })
    ) {
      ForEach(s.catalog.stages.indices, id: \.self) { i in
        Text(s.catalog.stages[i].name).tag(i)
      }
    }.labelsHidden()
    ViewThatFits(in: .horizontal) {
      stagePicker.pickerStyle(.segmented).fixedSize()
      stagePicker.pickerStyle(.menu).fixedSize()
    }
  }
}

struct BeamDashboard: View {
  @EnvironmentObject var s: Studio
  let beam: BeamSummary
  let stage: Int
  let width: CGFloat
  var body: some View {
    VStack(spacing: 8) {
      HStack(spacing: 5) {
        ForEach(beam.stats.indices, id: \.self) { i in
          let metric = beam.stats[i]
          VStack(alignment: .leading, spacing: 3) {
            Text(metric[0]).font(.caption).foregroundStyle(.secondary)
            Text(metric[1]).font(.system(.title3, design: .rounded, weight: .medium))
              .monospacedDigit()
          }.lineLimit(1).minimumScaleFactor(0.75).frame(
            width: (width - 15) / 4, alignment: .leading)
        }
      }
      HStack(spacing: 10) {
        ForEach(beam.charts.indices, id: \.self) { i in
          let chart = beam.charts[i]
          VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 4) {
              Text(chart.title).fontWeight(.medium)
              Spacer(minLength: 0)
              Text(chart.label).monospacedDigit().foregroundStyle(.secondary)
            }.lineLimit(1).minimumScaleFactor(0.66).font(.caption)
            if let plot = beam.plots[i] {
              GeometryReader { g in
                Image(decorative: plot, scale: 2).resizable()
                  .frame(width: g.size.width, height: g.size.height)
                  .contentShape(Rectangle())
                  .onTapGesture { point in
                    guard chart.scatter, var n = s.document.setup else { return }
                    let near = { (k: Int) -> Double in
                      let p = chart.data[k]
                      return hypot(
                        p[0] * g.size.width - point.x,
                        (0.94 - p[1] * 0.88) * g.size.height - point.y)
                    }
                    guard let tag = chart.data.indices.min(by: { near($0) < near($1) }) else {
                      return
                    }
                    s.monitor.pause(s)
                    s.monitor.parameter = 0
                    n.follow = [[0.0, 0.28, 0.44][i], Double(tag)]
                    s.adjust(n)
                  }
                  .help(
                    chart.scatter
                      ? "Click a particle to track it through the accelerator" : chart.label
                  )
                  .accessibilityLabel(chart.title + " " + chart.label)
                  .clipShape(.rect(cornerRadius: 9))
                  .overlay {
                    ZStack {
                      if let tag = s.document.setup?.follow?[1], chart.scatter,
                        chart.data.indices.contains(Int(tag))
                      {
                        let dot = chart.data[Int(tag)]
                        Circle().stroke(.white, lineWidth: 1.5).frame(width: 11, height: 11)
                          .position(
                            x: dot[0] * g.size.width, y: (0.94 - dot[1] * 0.88) * g.size.height
                          ).allowsHitTesting(false)
                      }
                      if chart.scatter && stage == i {
                        RoundedRectangle(cornerRadius: 9).stroke(
                          .secondary.opacity(0.72), lineWidth: 1)
                      }
                    }.allowsHitTesting(false)
                  }
              }
            }
          }.frame(width: (width + 10) / Double(beam.charts.count) - 10)
        }
      }
    }
  }
}
