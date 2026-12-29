import AppKit

/// Search metadata stays separate from renderer and solver state. Study and
/// simulation keys have independent namespaces (both contain "nebula").
struct LibraryEntry: Identifiable {
  enum Destination {
    case lab(Int)
    case simulation(Int)
  }
  let id: String
  let title, family, topic, icon, hint: String
  let destination: Destination
  let search: SearchTerms
  var live: Bool {
    if case .simulation = destination { return true }
    return false
  }
  var isBench: Bool { topic == "Optical benches" }
  var detail: String { live ? "\(family) · Simulation" : isBench ? topic : family }

  init(
    id: String, title: String, family: String, icon: String, hint: String,
    destination: Destination, keywords: String = "", bench: Bool = false
  ) {
    self.id = id
    self.title = title
    self.family = family
    self.icon = icon
    self.hint = hint
    self.destination = destination
    let section = bench ? "Optical benches" : Self.section(family)
    topic = section
    let type: String
    switch destination {
    case .simulation: type = "simulation live"
    case .lab: type = bench ? "bench" : "study"
    }
    search = SearchTerms(title, "\(family) \(section) \(type)", "\(keywords) \(hint)")
  }

  static func section(_ family: String) -> String {
    switch family {
    case "Gaussian optics", "Coherent fields", "Spatial optics", "Spatial lab", "Wave optics",
      "Nonlinear optics", "Light and matter", "Imaging physics":
      "Optics & imaging"
    case "Beam physics", "Free-electron lasers", "Accelerator physics": "Particle beams"
    case "Quantum optics", "Quantum", "Quantum fluids": "Quantum physics"
    case "Atomic physics", "Molecular physics", "Astrophysical spectroscopy",
      "Semiconductor physics":
      "Light & matter"
    case "Circuits and RF", "Electromagnetism", "Maxwell fields", "Coupled physics":
      "Electricity & fields"
    case "Plasma physics", "Magnetofluids", "Coupled fields": "Plasma & magnetism"
    case "Classical mechanics", "Solid mechanics", "Granular physics": "Mechanics"
    case "Thermodynamic systems", "Statistical mechanics", "Thermodynamics",
      "Matter and fields":
      "Heat & materials"
    case "Surface physics", "Fluid dynamics", "Flow & atmosphere": "Fluids & surfaces"
    case "Gravity", "Relativity", "Earth and sky": "Earth & space"
    default: family
    }
  }
}

struct SearchTerms {
  let title, family, other: String

  static func normalize(_ value: String) -> String {
    let folded = value.precomposedStringWithCompatibilityMapping
      .folding(options: [.caseInsensitive, .diacriticInsensitive], locale: .current)
      .replacingOccurrences(of: "’", with: "").replacingOccurrences(of: "'", with: "")
    return folded.split(whereSeparator: { !$0.isLetter && !$0.isNumber }).joined(separator: " ")
  }

  init(_ name: String, _ group: String, _ keywords: String) {
    title = Self.normalize(name)
    family = Self.normalize(group)
    other = Self.normalize(keywords)
  }

  struct Query {
    let text: String
    let words: [Substring]
    init(_ raw: String) {
      text = SearchTerms.normalize(raw)
      words = text.split(separator: " ")
    }
  }

  func rank(_ query: Query) -> Int? {
    if query.words.isEmpty { return 0 }
    if title == query.text { return 0 }
    if title.hasPrefix(query.text) { return 1 }
    var rank = 2
    for word in query.words {
      func hit(_ source: String) -> Bool {
        word.count <= 2
          ? (source.hasPrefix(word) || source.contains(" " + word))
          : source.contains(word)
      }
      if hit(title) { continue }
      if hit(family) { rank += 2 } else if hit(other) { rank += 4 } else { return nil }
    }
    return rank
  }
}

struct ExperimentIndex {
  let entries: [LibraryEntry]
  let byID: [String: LibraryEntry]
  let topics: [String]
  let studies: [LibraryEntry]

  init(_ catalog: Catalog, _ simulations: [WorldLab]) {
    var items = catalog.experiments.enumerated().map { i, bench in
      LibraryEntry(
        id: "bench-" + bench.name, title: bench.name, family: bench.group,
        icon: bench.symbol, hint: bench.hint, destination: .lab(i), bench: true)
    }
    items.append(
      LibraryEntry(
        id: "accelerator", title: "Accelerator", family: "Beam physics",
        icon: "point.3.connected.trianglepath.dotted", hint: "RF linac, compressor and FEL",
        destination: .lab(-2)))
    studies = catalog.studies.enumerated().map { i, study in
      let extra = study.group == "Free-electron lasers" ? "FEL" : ""
      let fields = study.modes + study.controls.map(\.name)
      return LibraryEntry(
        id: study.key, title: study.name, family: study.group, icon: study.symbol,
        hint: study.hint, destination: .lab(i + catalog.experiments.count),
        keywords: fields.joined(separator: " ") + " " + extra)
    }
    items += studies
    items += simulations.enumerated().map { i, lab in
      LibraryEntry(
        id: "world:" + lab.id, title: lab.name, family: lab.group,
        icon: "cube.transparent", hint: lab.hint, destination: .simulation(i),
        keywords: (lab.modes + lab.controls.map(\.name)).joined(separator: " "))
    }
    entries = items
    byID = Dictionary(uniqueKeysWithValues: items.map { ($0.id, $0) })
    topics = items.reduce(into: []) { if !$0.contains($1.topic) { $0.append($1.topic) } }
  }

  static func results(_ rows: [LibraryEntry], _ text: String) -> [LibraryEntry] {
    let query = SearchTerms.Query(text)
    guard !query.words.isEmpty else { return rows }
    return rows.compactMap { entry in entry.search.rank(query).map { ($0, entry) } }
      .sorted { $0.0 < $1.0 }.map { $0.1 }
  }
}

@MainActor extension Studio {
  var labKey: String? {
    if document.setup?.line != nil { return "accelerator" }
    if let setup = document.setup { return setup.study }
    return document.lab.map { "bench-" + catalog.experiments[$0].name }
  }
  func openLink(_ url: URL) {
    guard url.scheme == "phaseglass" else { return }
    guard let route = LabCatalog.links[url.absoluteString],
      let item = experimentIndex.byID[route.id]
    else {
      errorMessage = "This link doesn’t match an experiment in this version of Phaseglass."
      return
    }
    if panel != nil {
      errorMessage = "Close the open sheet before following an experiment link."
      return
    }
    if item.live && item.id != "world:" + worlds.lab.id && worlds.config != worlds.lab.preset {
      let alert = NSAlert()
      alert.messageText = "Switch to \(item.title)?"
      alert.informativeText = "Unsaved changes to \(worlds.lab.name) will be lost."
      alert.addButton(withTitle: "Cancel")
      alert.addButton(withTitle: "Switch")
      guard alert.runModal() == .alertSecondButtonReturn else { return }
    }
    presenting = false
    worlds.gallery = false
    openExperiment(item)
    if let stage = route.stage, catalog.stages.indices.contains(stage),
      var setup = document.setup, setup.line?.stage != stage {
      monitor.pause(self)
      monitor.parameter = 0
      setup.line?.stage = stage
      adjust(setup)
    }
  }
  func openExperiment(_ item: LibraryEntry) {
    if atHome { atHome = false }
    switch item.destination {
    case .simulation(let index):
      if !inWorlds { monitor.pause(self) }
      let target = worlds.labs[index]
      if target.id != worlds.lab.id { worlds.select(target) }
      if !inWorlds { inWorlds = true }
    case .lab(let id):
      if inWorlds { inWorlds = false }
      if item.id != labKey { load(id) }
    }
  }
}
