import SwiftUI
import UniformTypeIdentifiers

struct ExplorerSheet: View {
  @EnvironmentObject var s: Studio
  @Environment(\.dismiss) var dismiss
  @StateObject var model: Explorer
  @State private var saved = false
  @State private var locked = false
  init(_ record: Record) { _model = StateObject(wrappedValue: Explorer(record)) }
  private var run: Record { model.run }
  private var spec: Scan { run.spec }
  private var axes: [Parameter] { model.axes }
  private var point: ScanPoint? {
    if let k = model.selection, run.points.indices.contains(k) { return run.points[k] }
    return nil
  }
  private func axis(_ i: Int, _ isX: Bool) -> some View {
    let axis = axes[i]
    let values = run.points.map { isX ? $0.x : $0.y ?? 0 }
    let range =
      values.isEmpty
      ? "" : "\(significant(values.min()!)) … \(significant(values.max()!)) \(axis.unit)"
    return HStack(spacing: 4) {
      Image(systemName: isX ? "arrow.right" : "arrow.up")
      Text(axis.name)
      Text(range).foregroundStyle(.secondary)
    }.font(.caption).lineLimit(1)
  }
  private var inputs: some View {
    HStack {
      Picker(
        "X",
        selection: Binding(
          get: { spec.x },
          set: { new in
            var next = spec
            if next.y == new { next.y = next.x }
            next.x = new
            model.run.spec = next
          })
      ) {
        ForEach(axes.indices, id: \.self) { i in Text(axes[i].name).tag(i) }
      }
      Picker("Y", selection: $model.run.spec.y) {
        Text("None").tag(Int?.none)
        ForEach(axes.indices.filter { $0 != spec.x }, id: \.self) { i in
          Text(axes[i].name).tag(Optional(i))
        }
      }
      Picker(spec.jitter ? "Trials" : "Samples", selection: $model.run.spec.n) {
        ForEach([7, 11, 21, 31], id: \.self) { n in
          Text(spec.jitter ? "\(n*n)" : spec.y == nil ? "\(n)" : "\(n) × \(n)").tag(n)
        }
      }.frame(width: 142)
    }
  }
  private var distribution: some View {
    HStack {
      if spec.jitter {
        Picker("Noise", selection: $model.run.spec.gaussian) {
          Text("Gaussian").tag(true)
          Text("Uniform").tag(false)
        }.frame(width: 166)
        Stepper("Seed \(spec.seed)", value: $model.run.spec.seed, in: 1...9999).fixedSize()
      }
      Text(spec.jitter ? (spec.gaussian ? "σ" : "±") : "Span")
      Slider(value: $model.run.spec.span, in: 0.005...1, step: 0.005)
      Text(spec.span.formatted(.percent.precision(.fractionLength(0...1))) + " of range")
        .monospacedDigit().frame(width: 111, alignment: .trailing)
    }.font(.callout)
  }
  private var objective: some View {
    HStack {
      Picker("Result", selection: $model.run.metric) {
        ForEach(run.names.indices, id: \.self) { i in Text(run.names[i]).tag(i) }
      }
      if !spec.jitter {
        Picker("Goal", selection: $model.run.goal) {
          Text("Highest").tag(0)
          Text("Lowest").tag(1)
          Text("Closest").tag(2)
        }.frame(width: 138)
      }
      if spec.jitter || run.goal == 2 {
        Text("Target")
        TextField("Target", value: $model.run.target, format: .number).frame(width: 82)
        if spec.jitter {
          Text("±")
          TextField("Tolerance", value: $model.run.tolerance, format: .number).frame(width: 74)
        }
      }
      if !spec.jitter {
        Button("Find best") {
          if let k = run.best {
            locked = true
            model.select(k, in: s)
          }
        }.disabled(!run.complete || run.best == nil)
        Button("Robust") {
          if let k = run.robust {
            locked = true
            model.select(k, in: s)
          }
        }.disabled(!run.complete || run.robust == nil).help(
          "Optimize the worst result within one grid step on each axis. Skips edges and flagged neighborhoods."
        )
      }
    }
  }
  private func correlation(_ x: [Double], _ y: [Double]) -> String {
    guard x.count > 1 else { return "—" }
    func centered(_ v: [Double]) -> [Double] {
      let mean = v.reduce(0, +) / Double(v.count)
      return v.map { $0 - mean }
    }
    let a = centered(x)
    let b = centered(y)
    func dot(_ a: [Double], _ b: [Double]) -> Double { zip(a, b).reduce(0) { $0 + $1.0 * $1.1 } }
    let d = sqrt(dot(a, a) * dot(b, b))
    return d > 0 ? String(format: "%+.2f", dot(a, b) / d) : "—"
  }
  @ViewBuilder private var summary: some View {
    let valid = run.valid
    let values = valid.map { run.value($0) }
    let count = values.filter { abs($0 - run.target) <= abs(run.tolerance) }.count
    if spec.jitter && !valid.isEmpty {
      HStack {
        Text(
          "\(count)/\(valid.count) in tolerance · \((Double(count)/Double(valid.count)).formatted(.percent.precision(.fractionLength(1))))"
        ).fontWeight(.medium)
        Spacer()
        Text("Pearson r   X " + correlation(valid.map { run.points[$0].x }, values))
        if spec.y != nil { Text("Y " + correlation(valid.map { run.points[$0].y ?? 0 }, values)) }
      }.help(
        "Linear correlation between sampled controls and the result. Trials are bounded by each control’s valid interval."
      )
    }
    if run.points.count > valid.count {
      Text("\(run.points.count-valid.count) flagged samples excluded from tuning and yield.")
        .foregroundStyle(.secondary)
    }
  }
  private var chart: some View {
    VStack(alignment: .leading, spacing: 8) {
      HStack {
        axis(spec.x, true)
        Spacer()
        if let i = spec.y {
          axis(i, false)
        } else if run.names.indices.contains(run.metric) {
          Label(run.names[run.metric], systemImage: "arrow.up").font(.caption)
        }
      }
      MapPlot(
        run: run, selected: model.selection,
        select: { k in
          if k != model.selection { model.select(k, in: s) }
        }, locked: $locked)
      summary.font(.caption.monospacedDigit())
    }
  }
  private var readout: some View {
    VStack(alignment: .leading, spacing: 9) {
      PreviewPane(monitor: model.preview)
      if let p = point {
        LabeledContent(axes[spec.x].name, value: axes[spec.x].label(p.x))
        if let i = spec.y, let v = p.y { LabeledContent(axes[i].name, value: axes[i].label(v)) }
        Divider()
        Text(run.names[run.metric]).foregroundStyle(.secondary)
        Text(significant(p.values[run.metric])).font(.title2.weight(.medium))
        if !p.warning.isEmpty {
          Text(p.warning).font(.caption).foregroundStyle(.secondary).fixedSize(
            horizontal: false, vertical: true)
        }
        Spacer(minLength: 0)
        if !spec.jitter {
          Button("Test tolerances here") {
            guard let k = model.selection, let setup = try? spec.sample(k) else { return }
            model.run.target = p.values[run.metric]
            model.run.tolerance = max(0.00001, abs(model.run.target) * 0.05)
            model.run.spec.setup = setup
            model.run.spec.jitter = true
          }
        }
      } else if model.busy {
        ProgressView().controlSize(.small)
      } else {
        Text("Choose a sample").foregroundStyle(.secondary)
      }
    }.font(.callout.monospacedDigit()).frame(width: 236, alignment: .topLeading)
  }
  private func export(_ csv: Bool) {
    let panel = NSSavePanel()
    panel.allowedContentTypes = [csv ? .commaSeparatedText : .json]
    panel.nameFieldStringValue =
      (s.catalog.studies.first { $0.key == spec.setup.study }?.name ?? "Scan")
      + (csv ? ".csv" : ".json")
    guard panel.runModal() == .OK, let url = panel.url else { return }
    do {
      let data = csv ? run.csv(axes) : try Engine.json(spec)
      try data.write(to: url, atomically: true, encoding: .utf8)
    } catch { model.error = error.localizedDescription }
  }
  private var footer: some View {
    HStack {
      if model.busy {
        ProgressView(value: Double(run.points.count), total: Double(spec.n * spec.rows)).frame(
          width: 110)
        Button("Stop") { model.stop() }
      } else {
        Button(run.complete ? "Run again" : "Run") {
          model.start(in: s)
          saved = false
          locked = false
        }
      }
      Menu("Export") {
        Button("Results as CSV…") { export(true) }.disabled(!run.complete)
        Button("Replay file…") { export(false) }
      }.fixedSize()
      Button(saved ? "Saved" : "Save run") {
        do {
          var record = run
          record.pinned = model.selection
          try s.library.capture(s, run: record)
          saved = true
        } catch { model.error = error.localizedDescription }
      }.disabled(!run.complete || saved).help("Save this run to the active project")
      Spacer()
      Button("Close") { dismiss() }.keyboardShortcut(.cancelAction)
      Button("Apply point") {
        guard let k = model.selection else { return }
        do {
          let setup = try spec.sample(k)
          s.restoreStudy(setup)
          dismiss()
        } catch { model.error = error.localizedDescription }
      }.keyboardShortcut(.defaultAction).disabled(point == nil)
    }
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 13) {
      HStack {
        Text("Explore").font(.title2.weight(.semibold))
        Text(s.catalog.studies.first { $0.key == spec.setup.study }?.name ?? "").foregroundStyle(
          .secondary)
        Spacer()
        Picker("Analysis", selection: $model.run.spec.jitter) {
          Text("Sweep").tag(false)
          Text("Tolerances").tag(true)
        }.pickerStyle(.segmented).labelsHidden().fixedSize().onChange(of: spec.jitter) { _, on in
          model.run.spec.span = on ? 0.025 : 0.4
        }
      }
      if !axes.isEmpty {
        inputs
        distribution
        Divider()
        if !run.names.isEmpty { objective }
        HStack(alignment: .top, spacing: 18) {
          chart
          readout
        }.frame(maxHeight: .infinity)
        HStack {
          Text(
            locked
              ? "Selection pinned. Click again to follow the pointer."
              : "Move to preview. Click to pin a point."
          ).foregroundStyle(.secondary)
          Spacer()
          if spec.jitter {
            Text("Noise is bounded by each control’s range.").foregroundStyle(.secondary)
          }
        }.font(.caption)
      }
      if let error = model.error { Text(error).foregroundStyle(.red) }
      Divider()
      footer
    }.padding(20).frame(width: 816, height: 570)
      .onChange(of: spec) { _, _ in
        saved = false
        locked = false
        model.start(in: s)
      }
      .onChange(of: run.metric) { _, _ in
        saved = false
        if let value = point?.values[run.metric] {
          model.run.target = value
          model.run.tolerance = max(0.00001, abs(value) * 0.05)
        }
      }
      .onChange(of: run.goal) { _, _ in saved = false }
      .onChange(of: run.target) { _, _ in saved = false }
      .onChange(of: run.tolerance) { _, v in
        saved = false
        if v < 0 { model.run.tolerance = -v }
      }
      .onAppear {
        if run.complete {
          locked = run.pinned != nil
          model.select(run.pinned ?? run.points.count / 2, in: s)
        } else if !axes.isEmpty {
          model.start(in: s)
        }
      }
      .onDisappear {
        model.stop()
        model.preview.stop(keeping: nil)
      }
  }
}
