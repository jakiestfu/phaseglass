import AppKit
import Compression

/// A recipe for the current experiment. Never includes a document URL, history or project.
struct SharedSetup: Codable {
  enum Content: Codable {
    case bench(
      [Item], center: CGPoint?, zoom: Double, labels: Bool, reflections: Bool, mode: WaveMode)
    case study(StudySetup, zoom: Double, pan: CGSize)
    case simulation(WorldConfig)
  }
  var content: Content
  let technical: Bool
  let overlays: [Measurement]

  static let web = "https://jakiestfu.github.io/phaseglass/#"
  static let custom = "phaseglass://open/bench/custom"
  static let invalid = Problem(
    error: "This experiment link is invalid or requires a newer Phaseglass.")
  static let limit = 131072

  func link(_ route: String) throws -> URL {
    let large = Problem(error: "This setup is too large for a link. Use Save As to share a file.")
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.sortedKeys]
    let data = try encoder.encode(self)
    guard data.count < Self.limit else { throw large }
    var bytes = [UInt8](repeating: 0, count: 12288)
    let capacity = bytes.count
    let n = data.withUnsafeBytes { raw in
      compression_encode_buffer(
        &bytes, capacity, raw.baseAddress!, raw.count, nil, COMPRESSION_ZLIB)
    }
    guard n > 0 else { throw large }
    let token = Data(bytes.prefix(n)).base64EncodedString().replacingOccurrences(of: "+", with: "-")
      .replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    guard let url = URL(string: Self.web + route.dropFirst("phaseglass://".count) + "/v1/" + token)
    else { throw Self.invalid }
    return url
  }

  static func parse(_ url: URL) throws -> (String, SharedSetup?) {
    var raw = url.absoluteString
    guard raw.utf8.count <= 16640 else { throw invalid }
    if raw.hasPrefix(web) { raw = "phaseglass://" + raw.dropFirst(web.count) }
    let parts = raw.components(separatedBy: "/v1/")
    let route = parts[0]
    guard LabCatalog.links[route] != nil || route == custom else { throw invalid }
    if parts.count == 1 && route != custom { return (route, nil) }
    guard parts.count == 2, (1...16384).contains(parts[1].count),
      parts[1].utf8.allSatisfy({
        (48...57).contains($0) || (65...90).contains($0) || (97...122).contains($0) || $0 == 45
          || $0 == 95
      })
    else { throw invalid }
    var token = parts[1].replacingOccurrences(of: "-", with: "+").replacingOccurrences(
      of: "_", with: "/")
    while token.count % 4 != 0 { token += "=" }
    guard let data = Data(base64Encoded: token), !data.isEmpty else { throw invalid }
    // Reject truncated output and bound expansion before decoding any user input.
    var output = [UInt8](repeating: 0, count: limit)
    let n = data.withUnsafeBytes { raw in
      compression_decode_buffer(&output, limit, raw.baseAddress!, raw.count, nil, COMPRESSION_ZLIB)
    }
    guard n > 0, n < limit,
      let setup = try? JSONDecoder().decode(Self.self, from: Data(output.prefix(n))),
      setup.overlays.count <= Measurements.limit, setup.overlays.allSatisfy(\.valid)
    else { throw invalid }
    return (route, setup)
  }

  // Apply the same Rust constraints as the document readers before touching the workspace.
  mutating func validate(for item: LibraryEntry?, stage: Int?) throws {
    switch content {
    case .bench(let items, let center, let zoom, let labels, let reflections, let mode):
      guard item?.isBench ?? true, (0.08...50).contains(zoom),
        abs(center?.x ?? 0) <= 10000, abs(center?.y ?? 0) <= 10000
      else { throw Self.invalid }
      let ron: String = try Engine.call("save", Engine.encode(items))
      let checked: [Item] = try Engine.call("open", ron)
      content = .bench(
        checked, center: center, zoom: zoom, labels: labels, reflections: reflections, mode: mode)
    case .study(let setup, let zoom, let pan):
      guard item?.id == (setup.line == nil ? setup.study : "accelerator"),
        setup.line?.stage == stage,
        (1...5).contains(zoom), abs(pan.width) <= 2, abs(pan.height) <= 2
      else { throw Self.invalid }
      let _: String = try Engine.call(
        "writeStudy", String(decoding: JSONEncoder().encode(setup), as: UTF8.self))
    case .simulation(let config):
      guard item?.id == "world:" + config.key else { throw Self.invalid }
      let checked: WorldConfig = try Engine.call(
        "validateWorld",
        String(decoding: JSONEncoder().encode(config), as: UTF8.self))
      content = .simulation(checked)
    }
  }
}

@MainActor extension Studio {
  func experimentLink() throws -> URL {
    guard !atHome else { throw SharedSetup.invalid }
    let id = inWorlds ? "world:" + worlds.lab.id : labKey
    let stage = inWorlds ? nil : document.setup?.line?.stage
    let route = LabCatalog.links.first { $0.value.id == id && $0.value.stage == stage }?.key
    let content: SharedSetup.Content
    if inWorlds {
      content = .simulation(worlds.config)
    } else if let setup = document.setup {
      content = .study(setup, zoom: sceneTools.zoom, pan: sceneTools.offset)
    } else {
      content = .bench(
        document.items, center: isWave ? nil : canvas?.center, zoom: zoom,
        labels: labels, reflections: reflections, mode: waveMode)
    }
    var snapshot = SharedSetup(content: content, technical: technical, overlays: tools.marks)
    try snapshot.validate(for: id.flatMap { experimentIndex.byID[$0] }, stage: stage)
    return try snapshot.link(route ?? SharedSetup.custom)
  }

  func copyExperimentLink() {
    do {
      let url = try experimentLink()
      NSPasteboard.general.clearContents()
      NSPasteboard.general.setString(url.absoluteString, forType: .string)
    } catch { errorMessage = error.localizedDescription }
  }

  func pasteExperimentLink() {
    guard let string = NSPasteboard.general.string(forType: .string),
      let url = URL(string: string.trimmingCharacters(in: .whitespacesAndNewlines))
    else {
      errorMessage = SharedSetup.invalid.error
      return
    }
    openLink(url)
  }

  func openLink(_ url: URL) {
    do {
      guard panel == nil, !commandPalette, !worlds.gallery else {
        throw Problem(error: "Close the open sheet before following an experiment link.")
      }
      var (path, snapshot) = try SharedSetup.parse(url)
      let route = LabCatalog.links[path]
      let item = route.flatMap { experimentIndex.byID[$0.id] }
      try snapshot?.validate(for: item, stage: route?.stage)
      if let item, item.live, snapshot != nil || item.id != "world:" + worlds.lab.id,
        worlds.config != worlds.lab.preset
      {
        let alert = NSAlert()
        alert.messageText = "Switch to \(item.title)?"
        alert.informativeText = "Unsaved changes to \(worlds.lab.name) will be lost."
        alert.addButton(withTitle: "Cancel")
        alert.addButton(withTitle: "Switch")
        guard alert.runModal() == .alertSecondButtonReturn else { return }
      }
      presenting = false
      worlds.gallery = false
      if let snapshot {
        monitor.pause(self)
        atHome = false
        inWorlds = item?.live ?? false
        switch snapshot.content {
        case .bench(let items, let center, let zoom, let labels, let reflections, let mode):
          var lab: Int?
          if case .lab(let i) = item?.destination { lab = i }
          loadSharedBench(items, lab: lab, center: center, magnification: zoom)
          self.labels = labels
          self.reflections = reflections
          waveMode = mode
        case .study(let setup, let zoom, let pan):
          guard let i = catalog.studies.firstIndex(where: { $0.key == setup.study }) else {
            throw SharedSetup.invalid
          }
          sceneTools = SceneTools()
          loadStudy(i, setup)
          sceneTools.zoom = zoom
          sceneTools.offset = pan
        case .simulation(let config):
          guard case .simulation(let i) = item?.destination else { throw SharedSetup.invalid }
          worlds.select(worlds.labs[i], custom: config, restart: true)
        }
        technical = snapshot.technical
        tools.marks = snapshot.overlays
      } else if let item {
        openExperiment(item)
        if let stage = route?.stage, catalog.stages.indices.contains(stage),
          var setup = document.setup, setup.line?.stage != stage
        {
          monitor.pause(self)
          monitor.parameter = 0
          setup.line?.stage = stage
          adjust(setup)
        }
      }
    } catch { errorMessage = error.localizedDescription }
  }
}
