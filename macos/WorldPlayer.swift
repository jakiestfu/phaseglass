import Combine
import SwiftUI

struct WorldObject: Codable, Equatable {
  var kind: String
  var pos = [0.0, 0.0, 0.0]
  var yaw = 0.0, pitch = 0.0, radius = 0.35, power = 1.0
}
struct WorldConfig: Codable, Equatable {
  var key: String
  var values, camera: [Double]
  var objects: [WorldObject]
  var material: [Double]
  var links: [[Int]]
  var mode: Int
  var follow: Bool
  var accelerator: Beamline?
}
struct WorldLab: Decodable, Identifiable {
  let group, name, hint, model: String
  let tools, modes, kinds: [String]
  let controls: [Parameter]
  let preset: WorldConfig
  var id: String { preset.key }
}
struct WorldStroke: Encodable {
  let tool: String
  let a, b: [Double]
  let radius, strength: Double
}
struct WorldRequest: Encodable {
  let config: WorldConfig
  var reset = false, steps = 0, rewind = 0, detail = 1
  var strokes = [WorldStroke]()
  var technical = false
  func render(preview: Bool = false) async throws -> (WorldFrame, StudyPicture) {
    let json = String(decoding: try JSONEncoder().encode(self), as: UTF8.self)
    let worker = preview ? StudyWorker.gallery : StudyWorker.shared
    if config.key == "gr-kerr" || config.key == "gr-flare", let field = KerrFrame.filaments {
      let frame: WorldFrame = try Engine.call(preview ? "diskPreview" : "diskFrame", json)
      return (frame, StudyPicture(field: field, kerr: KerrFrame(frame, technical: technical)))
    }
    return try await worker.raster(
      (preview ? "preview:" : "world:") + json, WorldFrame.self)
  }
}
struct WorldFile: Codable {
  let version: Int
  let snapshot: String
  let keys: [[Double]]
}
struct WorldFrame: Decodable {
  let tick, history: Int
  let note: String
  let config: WorldConfig
}

@MainActor final class WorldPlayer: ObservableObject {
  let labs: [WorldLab]
  @Published var lab: WorldLab
  // Drag and sweep samples are consumed directly by play(). Updating the whole
  // split view for every pointer sample stalls Metal delivery.
  private var continuous = false
  var adjusting = false {
    didSet { if oldValue && !adjusting { objectWillChange.send() } }
  }
  var config: WorldConfig {
    willSet { if !continuous && !adjusting { objectWillChange.send() } }
  }
  let monitor = StudyMonitor()
  @Published var gallery = false
  @Published private(set) var controlsReady = false
  var technical = false
  private(set) var picture: StudyPicture?
  private var firstView: StudyPicture?
  // Prepare the landing image independently of the live solver. Never
  // advance the user's clock, install a preview as state or touch history.
  func prewarm() async {
    guard firstView == nil, frame == nil, let first = labs.first else { return }
    let request = WorldRequest(config: first.preset, reset: true, detail: 1, technical: technical)
    firstView = try? await request.render(preview: true).1
    // Populate the shared texture off the UI thread, before the first orbit.
    _ = await Task.detached(priority: .utility) { KerrFrame.filaments != nil }.value
  }
  func displayPicture() -> StudyPicture? {
    if let picture { return picture }
    guard frame == nil, config == labs.first?.preset, !technical else { return nil }
    FrameBenchmark.shared.mark(firstView == nil ? "landing pending" : "landing available")
    return firstView
  }
  private(set) var frame: WorldFrame?
  @Published var running = true
  @Published var tool: String
  @Published var selected = 0
  @Published var radius = 0.12
  @Published var strength = 1.0
  @Published var speed = 1
  @Published var error: String?
  @Published var keys = [[Double]]()
  @Published var flying = false
  @Published var orbit = false
  @Published var adaptive = true
  private var pathTime = 0.0
  private var pending = [WorldStroke]()
  private var backwards = 0, forward = 0
  private var generation = 0
  private var fresh = true
  private var saving: URL?
  private var opening: URL?
  private var exporting: (URL, Bool)?
  init() {
    let catalog = LabCatalog.simulations
    labs = catalog
    lab = catalog[0]
    config = catalog[0].preset
    tool = catalog[0].tools[0]
  }
  let measurements = Measurements()
  func select(_ l: WorldLab, custom: WorldConfig? = nil, restart: Bool = false) {
    measurements.reset()
    adjusting = false
    generation += 1
    sweep = 0
    lab = l
    config = custom ?? l.preset
    selected = 0
    running =
      !l.id.hasPrefix("pulse-")
      && !["gr-flight", "fel-path", "fel-chirp", "qm-atom", "gas-blank"].contains(l.id)
      && (!l.id.hasPrefix("wave-") || l.id == "wave-scatter" || l.id == "wave-pair")
    tool = l.tools[0]
    frame = nil
    picture = nil
    fresh = custom == nil || restart
    pending = []
    backwards = 0
    forward = 0
    keys = []
    orbit = false
    flying = false
  }
  func reset() {
    let edited = config
    select(lab)
    config = edited
  }
  func rewind(_ steps: Int = 1) {
    running = false
    backwards = steps
    orbit = false
    flying = false
  }
  func step() {
    running = false
    forward = 1
  }
  func fly() {
    pathTime = 0
    flying = true
    orbit = false
  }
  func save() {
    let panel = NSSavePanel()
    panel.nameFieldStringValue = lab.name + ".world"
    if panel.runModal() == .OK { saving = panel.url }
  }
  func open() {
    let panel = NSOpenPanel()
    if panel.runModal() == .OK, let url = panel.url { open(url) }
  }
  func open(_ url: URL) { opening = url }
  func export(_ technical: Bool) {
    let panel = NSSavePanel()
    panel.nameFieldStringValue = lab.name + ".png"
    if panel.runModal() == .OK, let url = panel.url { exporting = (url, technical) }
  }
  private var sweep = 0.0
  private func animate(_ dt: Double) {
    if running {
      sweep += dt
      if lab.id.hasPrefix("pulse-") { config.values[6] = 0.5 + 0.49 * sin(sweep * 0.84) }
      if lab.id.hasPrefix("wave-") && config.mode == 1 && lab.id != "wave-pair" {
        config.values[3] = 1 + 0.5 * sin(sweep)
      }
      if lab.id.hasPrefix("wave-") && config.values[5] == 0 && config.mode != 1 {
        config.values[0] = max(1, 80 + 79 * sin(sweep * 0.54))
      }
      if lab.id.hasPrefix("fel-") { config.values[5] = 120 * sin(sweep * 0.7) }
      if ["gr-flight", "qm-atom"].contains(lab.id) && !orbit && !flying {
        config.camera[0] = (config.camera[0] + dt * 0.25).truncatingRemainder(
          dividingBy: Double.pi * 2)
      }
    }
    if orbit {
      config.camera[0] = (config.camera[0] + dt * 0.21).truncatingRemainder(
        dividingBy: 2 * Double.pi)
    }
    if flying && keys.count >= 2 {
      pathTime = min(Double(keys.count - 1), pathTime + dt / 3)
      let i = min(keys.count - 2, Int(pathTime))
      let t = pathTime - Double(i)
      let h = t * t * (3 - 2 * t)
      config.camera = zip(keys[i], keys[i + 1]).map { $0 * (1 - h) + $1 * h }
      if pathTime >= Double(keys.count - 1) { flying = false }
    }
  }
  func play() async {
    FrameBenchmark.shared.mark("player mounted")
    defer {
      controlsReady = false
      adjusting = false
    }
    let mountedAt = CACurrentMediaTime()
    var last = mountedAt
    var changed = last
    var quality = 1
    var done = false
    var rendered: WorldConfig?
    var lastUI = 0.0
    var lastStyle: Bool?
    while !Task.isCancelled {
      if gallery {
        try? await Task.sleep(for: .milliseconds(100))
        continue
      }
      let start = CACurrentMediaTime()
      // An async dispatch can still land in AppKit's first layout transaction.
      // Wait for the canvas to reach the display before building both panels.
      // A covered or paused window may never receive a presentation callback.
      if !controlsReady && picture != nil
        && (StudyPresentation.shared.lastSubmission >= mountedAt
          || picture?.fallback != nil || start - mountedAt > 0.16)
      {
        FrameBenchmark.shared.mark("mount controls")
        controlsReady = true
      }
      do {
        if let url = opening {
          opening = nil
          let data = try Data(contentsOf: url, options: .mappedIfSafe)
          guard data.count <= 20_000_000 else {
            throw Problem(error: "Simulation file is too large.")
          }
          let project = try JSONDecoder().decode(WorldFile.self, from: data)
          guard project.version == 1, project.keys.count <= 1000,
            project.keys.allSatisfy({
              $0.count == 6 && $0.allSatisfy { abs($0) <= 100 } && (0.2...12).contains($0[2])
            })
          else { throw Problem(error: "Invalid camera path or simulation version.") }
          let file = project.snapshot
          let loaded: WorldConfig = try Engine.call("openWorld", file)
          guard let l = labs.first(where: { $0.id == loaded.key }) else {
            throw Problem(error: "Unknown simulation")
          }
          select(l, custom: loaded)
          keys = project.keys
          running = false
        }
        continuous = true
        animate(min(start - last, 0.08))
        continuous = false
        last = start
        if lastStyle != technical || config != rendered || running || !pending.isEmpty || fresh
          || backwards > 0
          || forward > 0
        {
          changed = start
          done = false
        }
        let refine = (!running && start - changed > 0.16) || exporting != nil
        if !done || saving != nil || exporting != nil {
          let id = generation
          let request = WorldRequest(
            config: config, reset: fresh, steps: running ? speed : forward, rewind: backwards,
            detail: refine || !adaptive || lab.group == "Relativity"
              ? 2 : (frame == nil ? 0 : quality), strokes: pending,
            technical: exporting?.1 ?? technical)
          pending = []
          fresh = false
          backwards = 0
          forward = 0
          FrameBenchmark.shared.mark("solver start")
          let (info, image) = try await request.render()
          FrameBenchmark.shared.mark("solver done")
          if id != generation || Task.isCancelled { continue }
          if request.rewind > 0 && config == request.config {
            config = info.config
            selected = min(selected, max(0, config.objects.count - 1))
          }
          lastStyle = request.technical
          rendered = info.config
          let first = frame == nil
          let historyChanged = (frame?.history ?? 0) == 0 && info.history > 0
          frame = info
          let update = first || refine || start - lastUI > 0.2
          picture = image
          monitor.pictures.send(image)
          if update {
            lastUI = start
            monitor.objectWillChange.send()
          }
          if ((first || historyChanged) && controlsReady) || image.fallback != nil {
            objectWillChange.send()
          }
          done = refine
          let duration = CACurrentMediaTime() - start
          if duration > 0.016 { quality = 0 } else if duration < 0.008 { quality = 1 }
          if let url = saving, request.config == config {
            saving = nil
            let file: String = try Engine.call("saveWorld")
            try JSONEncoder().encode(WorldFile(version: 1, snapshot: file, keys: keys)).write(
              to: url, options: .atomic)
          }
          if request.detail == 2, let (url, technical) = exporting {
            exporting = nil
            guard
              let cg = image.fallback
                ?? image.texture(width: 3840).flatMap({
                  StudyGPU.shared?.snapshot(
                    $0, width: 3840, style: technical ? .technical : Grade())
                }),
              let png = NSBitmapImageRep(cgImage: cg).representation(using: .png, properties: [:])
            else { throw Problem(error: "Unable to export image") }
            try png.write(to: url, options: .atomic)
          }
        }
      } catch is CancellationError { return } catch {
        running = false
        done = true
        rendered = config
        controlsReady = true
        self.error = error.localizedDescription
        exporting = nil
        saving = nil
      }
      // Preserve display backpressure for the stateful solver without
      // blocking input. Keep servicing file actions if the window is covered.
      while monitor.drawables?.waiting == true && CACurrentMediaTime() - start < 0.05
        && !Task.isCancelled {
        try? await Task.sleep(for: .milliseconds(1))
      }
      // Allow headroom for scheduling jitter.
      let interval = done ? 0.008 : 1.0 / 90
      let delay = interval - (CACurrentMediaTime() - start)
      if delay > 0 { try? await Task.sleep(nanoseconds: UInt64(delay * 1e9)) }
    }
  }
  func pick(_ q: [Double]) {
    let c = config.camera
    var closest = 0.35
    for (i, element) in config.objects.enumerated() {
      let x = element.pos[0]
      let y = element.pos[1]
      let z = element.pos[2]
      let u = x * cos(c[0]) + z * sin(c[0])
      let v = y * cos(c[1]) + (z * cos(c[0]) - x * sin(c[0])) * sin(c[1])
      let distance = hypot(q[0] - u * c[2] - c[3], q[1] - v * c[2] - c[4])
      if distance < closest {
        selected = i
        closest = distance
      }
    }
  }
  func drag(_ a: [Double], _ b: [Double], release: Bool = false) {
    continuous = true
    defer { continuous = false }
    let dx = b[0] - a[0]
    let dy = b[1] - a[1]
    let x = (b[0] - config.camera[3]) / config.camera[2]
    let y = (b[1] - config.camera[4]) / config.camera[2]
    if lab.id.hasPrefix("wave-") && a[0] > config.camera[3] && tool != "Pan" {
      if running { running = false }
      config.values[0] = min(620, max(1, x * 310))
      if config.mode == 1 { config.mode = 0 }
      return
    }
    if tool == "Section" {
      if running { running = false }
      config.values[6] = max(0, min(1, (y + 1) * 0.5))
      return
    }
    if tool == "Source" {
      config.values[2] = min(1, max(-1, x))
      config.values[3] = min(0.8, max(-0.8, y))
      return
    }
    switch tool {
    case "Orbit":
      config.camera[0] = (config.camera[0] + dx * 1.8).truncatingRemainder(
        dividingBy: 2 * Double.pi)
      config.camera[1] = max(-1.56, min(1.56, config.camera[1] + dy * 1.8))
    case "Pan":
      config.camera[3] = max(-8, min(8, config.camera[3] + dx))
      config.camera[4] = max(-8, min(8, config.camera[4] + dy))
    case "Move":
      guard config.objects.indices.contains(selected) else { return }
      let u = config.camera[0]
      let v = config.camera[1]
      let z = config.camera[2]
      let delta = [
        dx * cos(u) - dy * sin(u) * sin(v), dy * cos(v), dx * sin(u) + dy * cos(u) * sin(v),
      ]
      for i in 0..<3 {
        config.objects[selected].pos[i] = min(
          3, max(-3, config.objects[selected].pos[i] + delta[i] / z))
      }
    case "Launch" where !release: break
    default:
      if lab.kinds.contains("Lens") && config.mode == 0 { config.mode = 1 }
      if pending.count < 512 {
        pending.append(WorldStroke(tool: tool, a: a, b: b, radius: radius, strength: strength))
      }
    }
  }
}
