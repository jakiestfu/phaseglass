import SwiftUI

/// A private destination for completion-only runs. Match the window's
/// backing pixels and bound queued command buffers like a drawable layer.
@MainActor final class BenchmarkSurface {
  private var texture: MTLTexture?
  private let slots = DispatchSemaphore(value: 3)

  func target(_ device: MTLDevice, size: CGSize, format: MTLPixelFormat) -> MTLTexture? {
    if texture?.width != Int(size.width) || texture?.height != Int(size.height)
      || texture?.pixelFormat != format {
      let descriptor = MTLTextureDescriptor.texture2DDescriptor(
        pixelFormat: format, width: Int(size.width), height: Int(size.height), mipmapped: false)
      descriptor.storageMode = .private
      descriptor.usage = .renderTarget
      texture = device.makeTexture(descriptor: descriptor)
    }
    return texture
  }

  func submit(_ encode: (@escaping MTLCommandBufferHandler) -> Bool) -> Bool {
    slots.wait()
    let submitted = CACurrentMediaTime()
    let success = encode { [slots] cmd in
      let time = CACurrentMediaTime()
      slots.signal()
      guard cmd.status == .completed else { return }
      Task { @MainActor in FrameBenchmark.shared.completed(time, submitted: submitted) }
    }
    if !success { slots.signal() }
    return success
  }
}

/// Exercise the native workspace and edit handlers. Count presentation timestamps
/// over a fixed wall-clock interval, including gaps at either end of the sample.
@MainActor final class FrameBenchmark {
  static let shared = FrameBenchmark()
  nonisolated static let observing = CommandLine.arguments.contains("--benchmark-fps")
  private static let profiling = ProcessInfo.processInfo.environment["PROFILE"] == "1"
  private var launchedAt: Double?
  func launch() {
    if Self.profiling { launchedAt = CACurrentMediaTime() }
  }
  private var traceStart = 0.0
  private var traced = Set<String>()
  func mark(_ event: String) {
    guard Self.profiling, traceStart > 0, traced.insert(event).inserted else { return }
    print(String(format: "  +%.2f ms", (CACurrentMediaTime() - traceStart) * 1000), event)
  }
  private func beginSelection() -> Double {
    traced.removeAll(keepingCapacity: true)
    traceStart = CACurrentMediaTime()
    return traceStart
  }
  func traceStall(_ operation: String, since start: Double) {
    traceStall(operation, elapsed: CACurrentMediaTime() - start)
  }
  func traceStall(_ operation: String, elapsed: Double) {
    guard Self.profiling && active else { return }
    let ms = elapsed * 1000
    if ms >= 40 { print("  stall", operation, String(format: "%.1f ms", ms)) }
  }
  private var samples = [Double]()
  private var active = false
  private var failures = 0, cases = 0
  private let env = ProcessInfo.processInfo.environment
  private var floor = 60.0, duration = 1.5, budget = 200.0, intervalBudget = 20.0
  private var filter = Set<String>()
  private(set) var renderOnly = false
  func completed(_ t: Double, submitted: Double) {
    if active && renderOnly && submitted >= selectedAt { samples.append(t) }
  }
  private var selectedAt = 0.0
  private var firstReady: Double?
  private var useCompletion = false
  private(set) var waveBench = false
  // A static scene can submit a single drawable. macOS may defer its
  // presentation callback until replacement, long after the image is visible.
  func gpuReady(_ time: Double, submitted: Double, bench: Bool = false) {
    if let launchedAt, bench, submitted >= launchedAt {
      print(
        String(
          format: "Native launch to opening bench GPU completion %.1f ms",
          (time - launchedAt) * 1000))
      self.launchedAt = nil
    }
    guard active, !renderOnly, submitted >= selectedAt else { return }
    if bench && useCompletion {
      samples.append(time)
    } else if useCompletion && firstReady == nil {
      firstReady = time
    }
  }
  func generated(_ t: Double) {
    if active && useCompletion && t >= selectedAt { samples.append(t) }
  }
  func presented(_ t: Double, submitted: Double) {
    // A drawable from the previous selection may arrive after the click.
    if active && !renderOnly && !useCompletion && submitted >= selectedAt { samples.append(t) }
  }
  private func sample(_ id: String, _ edit: ((Double) -> Void)? = nil) async {
    let begin = CACurrentMediaTime()
    let start = begin + 0.4
    let end = start + duration
    samples.removeAll(keepingCapacity: true)
    while CACurrentMediaTime() < end {
      let tick = CACurrentMediaTime()
      edit?(tick - begin)
      if edit != nil { traceStall("edit", since: tick) }
      let suspended = CACurrentMediaTime()
      try? await Task.sleep(for: .milliseconds(edit == nil ? 25 : 8))
      traceStall("main actor resume", since: suspended)
    }
    try? await Task.sleep(for: .milliseconds(85))
    let shown = samples.filter { $0 >= start && $0 < end }.sorted()
    if shown.isEmpty {
      print(
        "FAIL", id, "no frames presented. Keep the benchmark window visible on an active display.")
      exit(2)
    }
    let fps = Double(shown.count) / duration
    var gaps = zip([start] + shown, shown + [end]).map { ($1 - $0) * 1000 }
    gaps.sort()
    let p95 = gaps[Int(Double(gaps.count) * 0.95)]
    let ok = fps >= floor && p95 <= intervalBudget
    print(
      ok ? "PASS" : "FAIL", id,
      String(format: "%.1f FPS  p95 %.1f ms  worst %.1f ms", fps, p95, gaps.last!))
    fflush(stdout)
    if !ok { failures += 1 }
    cases += 1
  }
  private func first(_ id: String, since start: Double, ready: () -> Bool) async {
    selectedAt = start
    firstReady = nil
    let bench = id.hasPrefix("bench-")
    useCompletion = !renderOnly && (bench || id.hasPrefix("study-") || id == "accelerator")
    defer { useCompletion = bench }
    func firstTime() -> Double? { firstReady ?? samples.first(where: { $0 >= start }) }
    while CACurrentMediaTime() - start < 5 && (!ready() || firstTime() == nil) {
      try? await Task.sleep(for: .milliseconds(2))
    }
    mark("ready and visible")
    let ms = ((firstTime() ?? CACurrentMediaTime()) - start) * 1000
    let ok = ready() && firstTime() != nil && ms <= budget
    print(
      ok ? "PASS" : "FAIL", id, String(format: "open %.1f ms", ms),
      useCompletion ? "render ready" : "")
    if !ok { failures += 1 }
  }
  func run(_ s: Studio) async {
    guard !active else { return }
    let process = ProcessInfo.processInfo
    let activity = process.beginActivity(
      options: [.userInitiated, .idleDisplaySleepDisabled],
      reason: "Measuring Phaseglass frame presentation")
    defer { process.endActivity(activity) }
    active = true
    guard let minimum = Double(env["MIN_FPS"] ?? "60"), minimum.isFinite, minimum > 0,
      let seconds = Double(env["SECONDS_PER_CASE"] ?? "1.5"), (0.5...120).contains(seconds),
      let limit = Double(env["MAX_OPEN_MS"] ?? "200"), limit.isFinite, limit > 0,
      let interval = Double(env["MAX_P95_MS"] ?? String(1200 / minimum)), interval.isFinite,
      interval > 0
    else {
      print("Invalid benchmark settings")
      exit(2)
    }
    renderOnly = env["MEASURE"] == "render"
    floor = minimum
    duration = seconds
    budget = limit
    intervalBudget = interval
    filter = Set((env["SCENES"] ?? "").split(separator: ",").map(String.init))
    var suite = env["SUITE"] ?? "all"
    if suite == "light" {
      let families = ["Atomic physics", "Molecular physics", "Astrophysical spectroscopy",
                      "Semiconductor physics"]
      let ids = Set(s.catalog.studies.filter { families.contains($0.group) }.map { "study-" + $0.key })
      guard filter.isSubset(of: ids) else { print("Unknown Light & Matter study"); exit(2) }
      if filter.isEmpty { filter = ids }
      suite = "studies"
    }
    let all = filter.isEmpty
    try? await Task.sleep(for: .milliseconds(600))
    guard let window = NSApp.windows.first(where: { $0.isVisible && $0.frame.width > 800 }) else {
      exit(2)
    }
    window.setContentSize(NSSize(width: 1370, height: 850))
    window.center()
    window.makeKeyAndOrderFront(nil)
    let fullScreen = env["FULLSCREEN"] == "1"
    if fullScreen {
      guard let screen = window.screen else { exit(2) }
      let expected = screen.frame.size
      if !window.styleMask.contains(.fullScreen) { window.toggleFullScreen(nil) }
      let deadline = CACurrentMediaTime() + 8
      // Notched displays reserve the camera strip above the full-screen window.
      while !window.styleMask.contains(.fullScreen) || window.frame.width < expected.width - 1
        || window.frame.height < screen.visibleFrame.height - 1
      {
        if CACurrentMediaTime() > deadline {
          print("Could not enter full screen", window.frame, expected)
          exit(2)
        }
        try? await Task.sleep(for: .milliseconds(40))
      }
      try? await Task.sleep(for: .milliseconds(600))
    }
    let p = s.worlds
    let present = fullScreen || env["PRESENT"] == "1"
    let technical = env["RENDERING"] == "technical"
    if s.technical != technical { s.technical = technical }
    print(
      "Phaseglass", renderOnly ? "GPU completion" : "display presentation", window.frame.size,
      window.backingScaleFactor, present ? "presentation" : "workspace",
      technical ? "Technical" : "Luminous", "minimum FPS", floor, "maximum open ms", budget,
      "maximum p95 ms", intervalBudget)
    for l in p.labs
    where suite != "studies" && suite != "benches" && (all || filter.remove(l.id) != nil) {
      samples.removeAll()
      let start = beginSelection()
      if !s.inWorlds { s.inWorlds = true }
      p.select(l)
      p.running = true
      await first(l.id, since: start) { p.frame?.config.key == l.id && p.controlsReady }
      if present && !s.presenting {
        s.presenting = true
        try? await Task.sleep(for: .milliseconds(450))
      }
      await sample(l.id + "/play")
      let move = l.tools.contains("Move") && !p.config.objects.isEmpty && l.kinds.contains("Lens")
      p.tool = move ? "Move" : l.tools.contains("Orbit") ? "Orbit" : l.tools[0]
      if move { p.selected = min(1, p.config.objects.count - 1) }
      var previous = [l.id.hasPrefix("wave-") ? -1.0 : 0.0, 0.0]
      await sample(l.id + "/" + p.tool) { t in
        let x = l.id.hasPrefix("wave-") ? -1.0 : 0.0
        let q = [x + 0.23 * sin(t * 3.7), 0.17 * sin(t * 5.1)]
        p.drag(previous, q)
        previous = q
      }
      if let error = p.error {
        print("ERROR", l.id, error)
        failures += 1
      }
    }
    if present { s.presenting = false }
    if suite != "simulations" {
      s.inWorlds = false
      try? await Task.sleep(for: .milliseconds(300))
      for (i, lab) in s.catalog.studies.enumerated()
      where suite != "benches" && (all || filter.remove("study-" + lab.key) != nil) {
        let id = "study-" + lab.key
        var preset = lab.preset
        if let raw = env["STUDY_MODE"] {
          guard let mode = Int(raw), lab.modes.indices.contains(mode) else {
            print("FAIL", id, "invalid STUDY_MODE", raw)
            exit(2)
          }
          preset.mode = mode
          print(id, "view", lab.modes[mode])
        }
        samples.removeAll()
        let start = beginSelection()
        s.loadStudy(i, preset)
        if present && !s.presenting { s.presenting = true }
        await first(id, since: start) { s.monitor.rendered?.study == lab.key }
        // Choose a real control with sufficient distinct settings. The Rust
        // bridge rejects fractional values on integer sliders.
        // Exercise the scene itself, not just an overlaid spectrometer probe.
        let physical = lab.modes.contains("Spectrometer") && preset.mode == 0
        let steps = lab.controls.dropLast(physical ? 4 : 0).map { ($0.max - $0.min) / $0.step }
        guard let index = steps.indices.max(by: { steps[$0] < steps[$1] }), steps[index] >= 1 else {
          print("FAIL", id, "missing adjustable parameter")
          failures += 1
          continue
        }
        let control = lab.controls[index]
        s.beginEdit()
        var ordinal = 0
        let span = Int(min(90, steps[index]))
        let stride = max(1, (steps[index] / Double(span)).rounded(.down))
        await sample(id + "/adjust") { _ in
          var setup = preset
          let step = span - abs(ordinal % (2 * span) - span)
          setup.values[index] = control.quantize(control.min + Double(step) * stride * control.step)
          ordinal += 1
          s.adjust(setup)
        }
        s.endEdit()
      }
      if present { s.presenting = false }
      if suite != "benches" && (all || filter.remove("accelerator") != nil) {
        samples.removeAll()
        let start = beginSelection()
        s.accelerator()
        await first("accelerator", since: start) { s.monitor.rendered?.line != nil }
        s.beginEdit()
        await sample("accelerator/RF") { t in
          var setup = s.catalog.accelerator
          let control = s.catalog.stages[1].controls[0]
          setup.line?.values[1][0] = control.quantize(
            control.min + (control.max - control.min) * (0.5 + 0.22 * sin(t * 6)))
          s.adjust(setup)
        }
        s.endEdit()
      }
      for i in s.catalog.experiments.indices
      where suite != "studies" && (all || filter.remove("bench-\(i)") != nil) {
        let id = "bench-\(i)"
        samples.removeAll()
        let start = beginSelection()
        s.load(i)
        waveBench = s.isWave
        await first(id, since: start) { s.document.lab == i }
        print(id, s.isWave ? "wave GPU completion" : "optical bench GPU completion")
        let index = s.document.selected ?? 0
        guard s.document.items.indices.contains(index) else {
          print("FAIL", id, "invalid element")
          exit(2)
        }
        let item = s.document.items[index]
        s.beginEdit()
        if s.isWave {
          // Slits are fixed to the origin. Move the openings symmetrically.
          await sample(id + "/spacing") { t in
            s.edit(index) { $0.spacing = item.spacing * (1 + 0.25 * sin(t * 4)) }
          }
        } else {
          await sample(id + "/move") { t in s.edit(index) { $0.x = item.x + 0.025 * sin(t * 4) } }
        }
        s.endEdit()
      }
    }
    if cases == 0 || !filter.isEmpty {
      print("Unknown or empty selection", filter)
      exit(2)
    }
    print(cases, "FPS samples,", failures, "failed checks")
    exit(failures == 0 ? 0 : 1)
  }
}
