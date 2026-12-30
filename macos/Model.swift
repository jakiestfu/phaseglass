import Combine
import SwiftUI
import UniformTypeIdentifiers

struct Catalog: Decodable {
  let stages: [Stage]
  let outputs: [String: [Int]]
  let accelerator: StudySetup
  let studies: [Study]
  let experiments: [Experiment]
  let materials: [String]
}
// Immutable Rust metadata can decode while AppKit is preparing the first window.
// Static initialization also synchronizes any early open-file or preview request.
enum LabCatalog {
  static let studies: Catalog = try! Engine.call("catalog")
  static let simulations: [WorldLab] = try! Engine.call("worlds")
  static let index = ExperimentIndex(studies, simulations)
  struct Destination: Decodable {
    let id: String
    let stage: Int?
  }
  static let links: [String: Destination] = try! Engine.call("links")
}

@Observable final class LibraryQuery {
  var text = ""
}

struct Experiment: Decodable {
  let name, hint, data, group, symbol: String
  let selection: Int
}

enum Kind: String, Codable, CaseIterable {
  case source, prism, guide, mirror, lens, splitter, aperture, detector, doubleSlit
  var title: String {
    switch self {
    case .doubleSlit: return "Double slit"
    case .guide: return "Light guide"
    case .lens: return "Thin lens"
    default: return rawValue.capitalized
    }
  }
  var symbol: String {
    switch self {
    case .doubleSlit: return "water.waves"
    case .source: return "rays"
    case .prism: return "triangle"
    case .guide: return "waveform.path"
    case .mirror: return "rectangle.portrait"
    case .lens: return "oval.portrait"
    case .splitter: return "arrow.triangle.branch"
    case .aperture: return "camera.aperture"
    case .detector: return "chart.bar"
    }
  }
}

struct Item: Codable, Equatable {
  var kind: Kind
  var slit_width = 16e-6, spacing = 100e-6, open = "Both", distinguishability = 0.0
  var x = 0.0, y = 0.0, angle = 0.0, size = 0.16
  var glass = "N-BK7", index = 1.5, thickness = 0.06
  var focal = 0.25, reflectance = 0.5, opening = 0.025
  var white = false, wavelength = 532e-9, pulsed = false, power = 1.0
  var energy = 0.001, duration = 1e-8, rate = 1000.0
  var diameter = 0.006, divergence = 0.0, samples = 9, threshold = 1e4

  var name: String {
    guard kind == .source else { return kind.title }
    return pulsed ? "Pulsed laser" : white ? "White light" : "Laser"
  }
  mutating func constrain() {
    x = min(100, max(-100, x))
    y = min(100, max(-100, y))
    opening = min(opening, size)
  }
}

struct Reading: Decodable {
  var points: [[Double]]
  var watts: Double
  var index, span, peak, average, irradiance, fluence: Double?
  var spectrum: [Double]?
}

struct Report: Decodable {
  var readings: [Reading] = []
  var emitted = 0.0, escaped = 0.0, blocked = 0.0, unresolved = 0.0, detected = 0.0
  var issue: String?
  var period, visibility: Double?
}
struct Problem: Decodable, LocalizedError {
  let error: String
  var errorDescription: String? { error }
}

enum Engine {
  static func call<T: Decodable>(
    _ command: String, _ text: String = "", into rays: UnsafeMutablePointer<[LightRay]>? = nil
  ) throws -> T {
    let raw = phaseglass_request(command, text, rays) { context, buffer, count in
      if let context {
        context.assumingMemoryBound(to: [LightRay].self).pointee = Array(
          UnsafeBufferPointer(start: buffer, count: count))
      }
    }!
    defer { phaseglass_free(raw) }
    let data = Data(bytesNoCopy: raw, count: strlen(raw), deallocator: .none)
    let decoder = JSONDecoder()
    // The Rust bridge emits a single-key object on error. Avoid parsing
    // every successful catalog, trace and mouse edit twice.
    if data.starts(with: #"{"error":"#.utf8) { throw try decoder.decode(Problem.self, from: data) }
    return try decoder.decode(T.self, from: data)
  }
  static func encode(_ items: [Item]) throws -> String {
    String(decoding: try JSONEncoder().encode(items), as: UTF8.self)
  }
}

struct Document {
  var parent: UUID?
  var lab: Int?
  var file: URL?
  var items: [Item] = []
  var selected: Int?
  var baseline: [Item] = []
  var setup: StudySetup?
  var initialSetup: StudySetup?
}

@MainActor final class Studio: ObservableObject {
  @Published var inWorlds = false {
    didSet {
      if inWorlds && atHome { atHome = false }
      if oldValue != inWorlds {
        measurements.active = nil
        worlds.measurements.active = nil
      }
    }
  }
  @Published var atHome = false
  private(set) var resumeLive: Bool?
  func showHome() {
    guard !atHome else { return }
    monitor.pause(self)
    presenting = false
    tools.active = nil
    resumeLive = inWorlds
    inWorlds = false
    atHome = true
  }
  func resume() {
    guard let resumeLive else { return }
    inWorlds = resumeLive
    atHome = false
  }
  let worlds = WorldPlayer()
  let measurements = Measurements()
  var tools: Measurements { inWorlds ? worlds.measurements : measurements }
  var benchCenter: CGPoint?
  var pendingCommand: (() -> Void)?
  @Published var commandPalette = false
  @Published var showingPhysics = false
  let playbackCommand = PassthroughSubject<Void, Never>()
  let network = Network()
  let timeline = SequenceStudio()
  @Published var panel: StudioPanel?
  let query = LibraryQuery()
  @Published var searching = false
  let library =
    CommandLine.arguments.contains("--previews")
      || CommandLine.arguments.contains("--benchmark-fps")
      || CommandLine.arguments.contains("--hero-frames")
    ? ProjectLibrary(file: nil) : ProjectLibrary()
  let catalog: Catalog
  var experimentIndex: ExperimentIndex { LabCatalog.index }
  let monitor = StudyMonitor()
  var sceneTools = SceneTools()
  var study: Study? {
    guard let key = document.setup?.study else { return nil }
    return catalog.studies.first { $0.key == key }
  }
  func adjust(_ next: StudySetup) {
    guard let current = document.setup, next.study == current.study, next != current else { return }
    record()
    // During a sweep only the study views need to observe new frames.
    localEdit = grouped && current.line?.stage == next.line?.stage
    document.setup = next
    timeline.observe(next)
    localEdit = false
    monitor.request(next, in: self)
  }
  func link(_ linked: Bool) {
    guard var setup = document.setup, catalog.outputs[setup.study] != nil else { return }
    monitor.pause(self)
    setup.line = linked ? catalog.accelerator.line : nil
    setup.follow = nil
    loadStudy(document.lab! - catalog.experiments.count, setup)
  }
  func accelerator() {
    guard let i = catalog.studies.firstIndex(where: { $0.key == catalog.accelerator.study }) else {
      return
    }
    loadStudy(i, catalog.accelerator)
  }
  func loadStudy(_ index: Int, _ setup: StudySetup? = nil, _ url: URL? = nil) {
    monitor.pause(self)
    var initial = setup ?? catalog.studies[index].preset
    if setup == nil, catalog.outputs[initial.study] != nil, let upstream = document.setup?.line {
      initial.line = upstream
    }
    record()
    replace(
      Document(
        lab: catalog.experiments.count + index, file: url, setup: initial, initialSetup: initial))
  }
  // A continuous edit should invalidate the canvas, not the entire navigation
  // hierarchy. Refresh auxiliary measurements at a legible cadence.
  weak var canvas: BenchView?
  let readingsChanged = ObservableObjectPublisher()
  private var lastUpdate = 0.0
  private var localEdit = false
  var document = Document() {
    willSet { if !localEdit { objectWillChange.send() } }
  }
  @Published var placing: Kind?
  @Published var waveMode = WaveMode.waves
  var isWave: Bool { document.items.contains { $0.kind == .doubleSlit } }
  private(set) var wave: WaveSession?
  @Published var presenting = false
  @Published var inspector = true
  @Published var technical = false {
    didSet {
      if !inWorlds, oldValue != technical, study?.group == "Relativity", let setup = document.setup
      {
        monitor.request(setup, in: self)
      }
    }
  }
  @Published var reflections = false
  @Published var labels = true
  @Published var errorMessage: String?
  let zoomChanged = PassthroughSubject<Double, Never>()
  private(set) var zoom = 1.0 {
    didSet {
      canvas?.needsDisplay = true
      zoomChanged.send(zoom)
    }
  }
  @Published var cameraReset = 0
  private(set) var report = Report()
  private(set) var rays: [LightRay] = []
  private(set) var revision = 0
  private(set) var past: [Document] = [], future: [Document] = []
  private var grouped = false
  private var started = false
  var title: String {
    if let study { return document.setup?.line == nil ? study.name : "Accelerator – " + study.name }
    return document.file?.deletingPathExtension().lastPathComponent ?? document.lab.map {
      catalog.experiments[$0].name
    } ?? "Untitled bench"
  }
  var hint: String {
    if let study { return study.hint }
    if let tool = placing { return "Click to place \(tool.title.lowercased()) · Esc to cancel" }
    return document.lab.map { catalog.experiments[$0].hint }
      ?? "Add components with + and drag to arrange them."
  }

  init() {
    // The catalogue is compiled into the Rust executable and checked by the workspace tests.
    catalog = LabCatalog.studies
    load(0)
    if let name = CommandLine.arguments.dropFirst().first, !name.hasPrefix("-") {
      open(URL(fileURLWithPath: name))
    } else {
      let automation = CommandLine.arguments.contains {
        $0.hasPrefix("--benchmark-") || $0 == "--previews" || $0 == "--hero-frames"
      }
      atHome = !automation
      #if DEBUG
        if CommandLine.arguments.contains("--home") { atHome = true }
      #endif
    }
    started = true
  }

  private func trace() {
    revision &+= 1
    wave = nil
    do {
      let data = try Engine.encode(document.items)
      report = try Engine.call("trace", data, into: &rays)
      if isWave {
        rays = []
        wave = WaveSession(data)
        if wave == nil { report.issue = "Unable to initialize the wave display." }
      }
    } catch {
      rays = []
      report = Report(issue: error.localizedDescription)
    }
  }
  func beginEdit() {
    monitor.editing = document.setup != nil
    grouped = true
    startedGroup = false
  }
  func endEdit() {
    if monitor.editing {
      monitor.editing = false
      monitor.refreshLabels()
    }
    if startedGroup { objectWillChange.send() }
    grouped = false
    startedGroup = false
  }
  private var startedGroup = false
  private func record() {
    if started && !startedGroup {
      past.append(document)
      if past.count > 100 { past.removeFirst() }
      future.removeAll()
      startedGroup = grouped
    }
  }
  func fit() {
    if study != nil {
      sceneTools.resetCamera()
      return
    }
    benchCenter = nil
    if zoom != 1 { zoom = 1 }
    cameraReset &+= 1
  }
  func changeZoom(_ scale: Double) {
    if study != nil {
      sceneTools.zoom = min(5, max(1, sceneTools.zoom * scale))
    } else {
      zoom = min(50, max(0.08, zoom * scale))
    }
  }
  func select(_ i: Int?) {
    placing = nil
    document.selected = i
  }
  func edit(_ index: Int, _ update: (inout Item) -> Void) {
    guard document.items.indices.contains(index) else { return }
    var new = document.items[index]
    update(&new)
    new.constrain()
    guard new != document.items[index] else { return }
    record()
    localEdit = grouped
    document.items[index] = new
    trace()
    if localEdit {
      if !isWave { canvas?.needsDisplay = true }
      let now = CACurrentMediaTime()
      if now - lastUpdate >= 0.075 {
        readingsChanged.send()
        lastUpdate = now
      }
    }
    localEdit = false
  }
  func place(_ kind: Kind, at: CGPoint) {
    guard document.items.count < 128 else {
      errorMessage = "Limit of 128 components per bench."
      return
    }
    var item = Item(kind: kind, x: at.x, y: at.y)
    if kind == .mirror || kind == .splitter { item.angle = .pi / 4 }
    if kind == .guide { item.size = 0.35 }
    item.constrain()
    record()
    document.items.append(item)
    select(document.items.count - 1)
    inspector = true
    trace()
  }
  func delete() {
    guard !isWave, study == nil else { return }
    guard let i = document.selected else { return }
    record()
    document.selected = nil
    document.items.remove(at: i)
    trace()
  }
  func loadSharedBench(_ items: [Item], lab: Int?, center: CGPoint?, magnification: Double) {
    record()
    replace(Document(lab: lab, items: items, baseline: items))
    benchCenter = center
    zoom = magnification
    cameraReset &+= 1
  }
  private func replace(_ next: Document) {
    measurements.reset()
    if atHome { atHome = false }
    let reuseCanvas = study == nil && !isWave && !inWorlds
    if next.setup == nil && presenting { presenting = false }
    endEdit()
    if placing != nil { placing = nil }
    if next.setup?.study != document.setup?.study
      || next.setup?.line?.stage != document.setup?.line?.stage
    {
      sceneTools = SceneTools()
    }
    monitor.stop(keeping: next.setup)
    document = next
    if let setup = next.setup {
      monitor.request(setup, in: self)
      rays = []
      wave = nil
      report = Report()
      return
    }
    let mode: WaveMode = isWave && next.items[1].distinguishability > 0 ? .paths : .waves
    if waveMode != mode { waveMode = mode }
    trace()
    fit()
    // On a bench-to-bench switch the existing view already has its final
    // size. Submit its new rays before the sidebar and inspector relayout.
    if reuseCanvas && !isWave, let canvas, canvas.window != nil {
      canvas.sync()
      canvas.displayIfNeeded()
    }
  }
  func undo() {
    guard let last = past.popLast() else { return }
    future.append(document)
    replace(last)
  }
  func redo() {
    guard let next = future.popLast() else { return }
    past.append(document)
    replace(next)
  }
  func load(_ id: Int) {
    if id == -2 {
      accelerator()
      return
    }
    if id >= catalog.experiments.count {
      loadStudy(id - catalog.experiments.count)
      return
    }
    let lab = catalog.experiments[id]
    do {
      let items: [Item] = try Engine.call("open", lab.data)
      record()
      replace(Document(lab: id, items: items, selected: lab.selection, baseline: items))
    } catch { errorMessage = error.localizedDescription }
  }
  func reset() {
    record()
    var next = document
    if let initial = next.initialSetup {
      next.setup = initial
      replace(next)
      return
    }
    next.items = next.baseline
    next.selected = next.lab.map { catalog.experiments[$0].selection } ?? next.items.indices.first
    replace(next)
  }
  func clear() {
    record()
    replace(Document())
  }
  func restoreProjectSnapshot(_ item: ProjectSnapshot) throws {
    if let setup: StudySetup = try? Engine.call("readStudy", item.data),
      let i = catalog.studies.firstIndex(where: { $0.key == setup.study })
    {
      loadStudy(i, setup)
    } else {
      let items: [Item] = try Engine.call("open", item.data)
      record()
      replace(Document(items: items, selected: items.indices.first, baseline: items))
    }
    document.parent = item.id
  }
  func open(_ url: URL) {
    do {
      let data = try String(contentsOf: url, encoding: .utf8)
      if let setup: StudySetup = try? Engine.call("readStudy", data),
        let index = catalog.studies.firstIndex(where: { $0.key == setup.study })
      {
        loadStudy(index, setup, url)
        return
      }
      let items: [Item] = try Engine.call("open", data)
      record()
      let lab = catalog.experiments.firstIndex {
        (try? Engine.call("open", $0.data) as [Item]) == items
      }
      replace(
        Document(
          lab: lab, file: url, items: items,
          selected: lab.map { catalog.experiments[$0].selection } ?? items.indices.first,
          baseline: items))
    } catch { errorMessage = error.localizedDescription }
  }
  func chooseFile() {
    let dialog = NSOpenPanel()
    dialog.allowedContentTypes = ["ron", "world"].compactMap { UTType(filenameExtension: $0) }
    guard dialog.runModal() == .OK, let url = dialog.url else { return }
    if url.pathExtension.lowercased() == "world" {
      monitor.pause(self)
      worlds.open(url)
      inWorlds = true
    } else {
      open(url)
    }
  }
  func save() {
    let dialog = NSSavePanel()
    dialog.allowedContentTypes = [UTType(filenameExtension: "ron") ?? .data]
    dialog.nameFieldStringValue = title + ".ron"
    guard dialog.runModal() == .OK, let url = dialog.url else { return }
    do {
      let output: String
      if let setup = document.setup {
        output = try Engine.call(
          "writeStudy", String(decoding: JSONEncoder().encode(setup), as: UTF8.self))
      } else {
        output = try Engine.call("save", Engine.encode(document.items))
      }
      try output.write(to: url, atomically: true, encoding: .utf8)
      document.file = url
    } catch { errorMessage = error.localizedDescription }
  }
}

func watts(_ n: Double) -> String {
  if n == 0 { return "0 W" }
  for (scale, unit) in [
    (1e9, "GW"), (1e6, "MW"), (1e3, "kW"), (1, "W"), (1e-3, "mW"), (1e-6, "µW"), (1e-9, "nW"),
  ] where n >= scale * 0.999999 {
    return String(format: "%.4g %@", n / scale, unit)
  }
  return String(format: "%.2e W", n)
}
