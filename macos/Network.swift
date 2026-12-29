import SwiftUI
import UniformTypeIdentifiers

struct NodePort: Codable, Equatable, Sendable {
  let title: String
  let value: Double
  init(from decoder: Decoder) throws {
    var c = try decoder.unkeyedContainer()
    title = try c.decode(String.self)
    value = try c.decode(Double.self)
  }
  func encode(to encoder: Encoder) throws {
    var c = encoder.unkeyedContainer()
    try c.encode(title)
    try c.encode(value)
  }
  var unit: String { title.components(separatedBy: " · ").dropFirst().last ?? "" }
}
struct PatchNode: Identifiable, Codable {
  var id = UUID()
  var name: String
  var location: CGPoint
  var setup: StudySetup
}
// Nonnegative indices are scalar controls. Negative indices are typed
// spectrum sockets and never participate in scalar gain or delay arithmetic.
enum SpectrumInput: Int, CaseIterable {
  case incident = -1
  case comparison = -2
  var name: String { self == .incident ? "Incident light" : "Comparison spectrum" }
  func accepts(_ study: Study) -> Bool {
    switch self {
    case .incident:
      return ["absorption", "infrared", "redshift", "exosphere", "photodiode", "solarcell",
              "photoelectric"].contains(study.key)
    case .comparison: return study.modes.contains("Spectrometer")
    }
  }
}

struct Connection: Identifiable, Codable {
  var id = UUID()
  var source: UUID
  var output: String
  var destination: UUID
  var control: Int
  var delayed: Bool
  var gain: Double
}
struct Patch: Codable {
  var nodes: [PatchNode] = []
  var links: [Connection] = []
  var version = 1
  var tick = 0
  var previous: [UUID: [NodePort]] = [:]
  func order() throws -> [UUID] {
    var left = Set(nodes.map(\.id))
    guard tick >= 0, tick < Int.max - 1,
      nodes.allSatisfy({ abs($0.location.x) < 100000 && abs($0.location.y) < 100000 }),
      Set(links.map(\.id)).count == links.count, left.count == nodes.count, nodes.count <= 64,
      version == 1, links.count <= 512,
      links.allSatisfy({
        left.contains($0.source) && left.contains($0.destination) && $0.gain.isFinite
      })
    else { throw Problem(error: "Invalid system file.") }
    var ids = [UUID]()
    while !left.isEmpty {
      guard
        let id = nodes.map(\.id).first(where: { id in
          left.contains(id)
            && !links.contains(where: {
              $0.destination == id && left.contains($0.source) && !$0.delayed
            })
        })
      else { throw Problem(error: "Add a one-step delay to close a feedback loop.") }
      ids.append(id)
      left.remove(id)
    }
    return ids
  }
  mutating func connect(_ edge: Connection) throws {
    var next = self
    next.links.removeAll { $0.destination == edge.destination && $0.control == edge.control }
    next.links.append(edge)
    _ = try next.order()
    self = next
  }
  mutating func merge(_ patch: Patch) throws {
    var index = [UUID: UUID]()
    let offset = (nodes.map { $0.location.x }.max() ?? -235) + 235
    for var item in patch.nodes {
      let old = item.id
      item.id = UUID()
      index[old] = item.id
      previous[item.id] = patch.previous[old]
      item.location.x += offset
      nodes.append(item)
    }
    for var edge in patch.links {
      guard let a = index[edge.source], let b = index[edge.destination] else {
        throw Problem(error: "Missing node.")
      }
      edge.id = UUID()
      edge.source = a
      edge.destination = b
      links.append(edge)
    }
    _ = try order()
  }
}
struct NodeResult {
  let setup: StudySetup
  let frame: StudyReadout
  let image: StudyPicture
}
@MainActor final class Network: ObservableObject {
  @Published var patch = Patch()
  var initialized = false
  @Published var results: [UUID: NodeResult] = [:]
  @Published var selected: UUID?
  @Published var message: String?
  @Published var busy = false
  private var work: Task<Void, Never>?
  func controls(_ node: PatchNode, _ catalog: Catalog) -> [Parameter] {
    guard let lab = catalog.studies.first(where: { $0.key == node.setup.study }) else { return [] }
    if node.setup.line != nil { return catalog.stages.flatMap(\.controls) }
    return lab.controls
  }
  func values(_ setup: StudySetup) -> [Double] { setup.line?.values.flatMap { $0 } ?? setup.values }
  func set(_ setup: inout StudySetup, _ i: Int, _ value: Double) {
    if let line = setup.line {
      var index = i
      for j in line.values.indices {
        if index < line.values[j].count {
          setup.line?.values[j][index] = value
          return
        }
        index -= line.values[j].count
      }
    } else {
      setup.values[i] = value
    }
  }
  func add(_ setup: StudySetup, _ catalog: Catalog, at pt: CGPoint? = nil) {
    guard patch.nodes.count < 64,
      let study = catalog.studies.first(where: { $0.key == setup.study })
    else { return }
    let k = patch.nodes.count
    let node = PatchNode(
      name: setup.line == nil ? study.name : "Accelerator",
      location: pt ?? CGPoint(x: 22 + 233 * (k % 3), y: 20 + 202 * (k / 3)), setup: setup)
    initialized = true
    patch.nodes.append(node)
    selected = node.id
    solve(catalog)
  }
  func template(_ catalog: Catalog, rf: Bool) {
    patch = Patch()
    let keys = rf ? ["rfdrive", "seeded"] : ["focusdrift", "heat"]
    for key in keys {
      var setup = catalog.studies.first { $0.key == key }!.preset
      if key == "seeded" { setup = catalog.accelerator }
      add(setup, catalog)
    }
    let a = patch.nodes[0].id
    let b = patch.nodes[1].id
    for (port, i) in rf ? [("Voltage · MV", 6), ("Phase · °", 5)] : [("Absorbed · W", 1)] {
      patch.links.append(
        Connection(source: a, output: port, destination: b, control: i, delayed: false, gain: 1))
    }
    selected = a
    solve(catalog)
  }
  func spectroscopy(_ c: Catalog) {
    patch = Patch()
    for key in ["emission", "absorption", "photodiode"] {
      guard let study = c.studies.first(where: { $0.key == key }) else { return }
      var setup = study.preset
      if key == "emission" { setup.values[0] = 1 }
      if key == "absorption" { setup.mode = 2 }
      add(setup, c)
    }
    for (a, b, socket) in [(0, 1, SpectrumInput.incident), (0, 1, .comparison), (1, 2, .incident)] {
      patch.links.append(Connection(source: patch.nodes[a].id, output: "Spectrum",
        destination: patch.nodes[b].id, control: socket.rawValue, delayed: false, gain: 1))
    }
    selected = patch.nodes[1].id
    solve(c)
  }
  func solve(_ c: Catalog) {
    work?.cancel()
    message = nil
    busy = true
    let state = patch
    work = Task {
      defer { if !Task.isCancelled { busy = false } }
      var computed = [UUID: NodeResult]()
      do {
        for id in try state.order() {
          try Task.checkCancellation()
          guard let node = state.nodes.first(where: { $0.id == id }) else { continue }
          var setup = node.setup
          let controls = controls(node, c)
          for edge in state.links where edge.destination == id {
            if let socket = SpectrumInput(rawValue: edge.control) {
              guard !edge.delayed, edge.gain == 1, edge.output == "Spectrum",
                let light = computed[edge.source]?.frame.spectrum,
                let study = c.studies.first(where: { $0.key == setup.study }), socket.accepts(study)
              else { throw Problem(error: "Invalid spectrum connection.") }
              if socket == .incident { setup.incident = light }
              else { setup.comparison = light; setup.mode = 2 }
              continue
            }
            guard controls.indices.contains(edge.control) else {
              throw Problem(error: "Missing input.")
            }
            let input = controls[edge.control]
            let ports =
              edge.delayed ? state.previous[edge.source] : computed[edge.source]?.frame.outputs
            if edge.delayed && ports == nil { continue }
            guard let out = ports?.first(where: { $0.title == edge.output }), !out.unit.isEmpty,
              out.unit == input.unit
            else { throw Problem(error: "Choose ports with the same physical unit.") }
            let x = out.value * edge.gain
            guard x >= input.min, x <= input.max else {
              throw Problem(
                error:
                  "\(node.name) needs \(input.name) between \(input.label(input.min)) and \(input.label(input.max))."
              )
            }
            set(&setup, edge.control, input.step >= 1 ? x.rounded() : x)
          }
          if let cache = results[id], cache.setup == setup {
            computed[id] = cache
          } else {
            let (frame, image) = try await StudyWorker.shared.render(setup)
            try Task.checkCancellation()
            computed[id] = NodeResult(setup: setup, frame: frame, image: image)
          }
        }
        results = computed
      } catch is CancellationError {} catch {
        if !Task.isCancelled {
          results = computed
          message = error.localizedDescription
        }
      }
    }
  }
  func advance(_ c: Catalog) {
    guard !busy, message == nil, patch.tick < Int.max - 2 else { return }
    patch.previous = results.mapValues { $0.frame.outputs }
    patch.tick += 1
    solve(c)
  }
  func save() {
    let d = NSSavePanel()
    d.nameFieldStringValue = "System.json"
    d.allowedContentTypes = [.json]
    if d.runModal() == .OK, let url = d.url {
      do { try JSONEncoder().encode(patch).write(to: url, options: .atomic) } catch {
        message = error.localizedDescription
      }
    }
  }
  func read(_ c: Catalog, merge: Bool) {
    let d = NSOpenPanel()
    d.allowedContentTypes = [.json]
    guard d.runModal() == .OK, let url = d.url else { return }
    do {
      let data = try JSONDecoder().decode(Patch.self, from: Data(contentsOf: url))
      _ = try data.order()
      for node in data.nodes {
        let _: String = try Engine.call("writeStudy", Engine.json(node.setup))
      }
      var next = patch
      if merge { try next.merge(data) } else { next = data }
      patch = next
      selected = patch.nodes.first?.id
      solve(c)
    } catch { message = error.localizedDescription }
  }
}

struct NetworkEditor: View {
  @EnvironmentObject var s: Studio
  @Environment(\.dismiss) var dismiss
  @ObservedObject var net: Network
  @State private var origin: CGPoint?
  @State private var source: UUID?
  @State private var showingLibrary = false
  @State private var spectrumSource: UUID?
  @State private var port: NodePort?
  @State private var delay = false
  @State private var gain = 1.0
  private var catalog: Catalog { s.catalog }
  private var nodes: [PatchNode] { net.patch.nodes }
  private func card(_ node: PatchNode) -> some View {
    let result = net.results[node.id]
    return VStack(alignment: .leading, spacing: 7) {
      HStack {
        Image(systemName: "circle.grid.2x2").foregroundStyle(.secondary)
        Text(node.name).fontWeight(.medium).lineLimit(1)
        Spacer()
      }
      ZStack {
        Color.black
        if let p = result?.image {
          if let image = p.fallback {
            Image(decorative: image, scale: 1).resizable()
          } else {
            StudySurface(
              picture: p, monitor: nil, style: s.technical ? .technical : s.sceneTools.grade)
          }
        }
      }.frame(width: 168, height: 84).clipShape(.rect(cornerRadius: 6)).allowsHitTesting(false)
      HStack {
        Image(systemName: "arrow.right.to.line").foregroundStyle(.secondary)
        Spacer()
        Menu {
          if result?.frame.spectrum != nil {
            Button("Spectrum") {
              spectrumSource = node.id
              port = nil
            }
          }
          ForEach(result?.frame.outputs ?? [], id: \.title) { out in
            Button(out.title) {
              spectrumSource = nil
              source = node.id
              port = out
              gain = 1
            }.disabled(out.unit.isEmpty)
          }
        } label: {
          Label("Output", systemImage: "circle.fill")
        }.fixedSize().help("Choose an output, then select a destination node")
      }.font(.caption)
    }.padding(12).frame(width: 192, height: 172)
      .background(.regularMaterial, in: .rect(cornerRadius: 13))
      .overlay {
        RoundedRectangle(cornerRadius: 13).stroke(
          node.id == net.selected ? Color.accentColor : Color.secondary.opacity(0.24),
          lineWidth: 1.5)
      }
      .onTapGesture { net.selected = node.id }
      .gesture(
        DragGesture(minimumDistance: 5).onChanged { event in
          guard let i = nodes.firstIndex(where: { $0.id == node.id }) else { return }
          if origin == nil {
            origin = node.location
            net.selected = node.id
          }
          if let start = origin {
            net.patch.nodes[i].location = CGPoint(
              x: max(4, start.x + event.translation.width),
              y: max(4, start.y + event.translation.height))
          }
        }.onEnded { _ in origin = nil }
      )
      .offset(x: node.location.x, y: node.location.y)
  }
  private var board: some View {
    ScrollView([.horizontal, .vertical]) {
      ZStack(alignment: .topLeading) {
        Canvas { ctx, size in
          for edge in net.patch.links {
            guard let a = nodes.first(where: { $0.id == edge.source }),
              let b = nodes.first(where: { $0.id == edge.destination })
            else { continue }
            let from = CGPoint(x: a.location.x + 192, y: a.location.y + 146)
            let to = CGPoint(x: b.location.x, y: b.location.y + 40 + CGFloat(edge.control % 4) * 18)
            var path = Path()
            path.move(to: from)
            path.addCurve(
              to: to, control1: CGPoint(x: from.x + 55, y: from.y),
              control2: CGPoint(x: to.x - 55, y: to.y))
            ctx.stroke(
              path, with: .color(.secondary),
              style: StrokeStyle(lineWidth: 2, dash: edge.delayed ? [5, 3] : []))
            ctx.fill(
              Path(ellipseIn: CGRect(x: to.x - 4, y: to.y - 4, width: 8, height: 8)),
              with: .color(.accentColor))
          }
        }
        ForEach(nodes) { node in card(node) }
      }.frame(
        width: max(650, (nodes.map { $0.location.x }.max() ?? 0) + 240),
        height: max(500, (nodes.map { $0.location.y }.max() ?? 0) + 220), alignment: .topLeading
      )
      .dropDestination(for: String.self) { keys, location in
        guard let lab = catalog.studies.first(where: { $0.key == keys.first }) else { return false }
        net.add(lab.preset, catalog, at: location)
        return true
      }
    }
  }
  private func inspector(_ node: PatchNode) -> some View {
    let inputs = net.controls(node, catalog)
    let values = net.values(net.results[node.id]?.setup ?? node.setup)
    return Form {
      if let origin = spectrumSource, let study = catalog.studies.first(where: { $0.key == node.setup.study }) {
        Section("Connect spectrum") {
          if origin == node.id {
            Text("Select a different study to receive this spectrum.")
          } else {
            let sockets = SpectrumInput.allCases.filter { $0.accepts(study) }
            if sockets.isEmpty { Text("Choose a study with a spectrometer.") }
            ForEach(sockets, id: \.rawValue) { socket in
              Button("Connect to " + socket.name) {
                do {
                  try net.patch.connect(Connection(source: origin, output: "Spectrum",
                    destination: node.id, control: socket.rawValue, delayed: false, gain: 1))
                  spectrumSource = nil
                  net.solve(catalog)
                } catch { net.message = error.localizedDescription }
              }
            }
          }
          Button("Cancel connection") { spectrumSource = nil }
        }
      }
      if let port, let source {
        Section("Connect " + port.title) {
          let choices = inputs.indices.filter { inputs[$0].unit == port.unit }
          if choices.isEmpty {
            Text("Select a node with a \(port.unit) input.").foregroundStyle(.secondary)
          } else {
            Toggle("Delay one step", isOn: $delay)
            TextField("Gain", value: $gain, format: .number)
            ForEach(choices, id: \.self) { i in
              Button("Connect to " + inputs[i].name) {
                do {
                  try net.patch.connect(
                    Connection(
                      source: source, output: port.title, destination: node.id, control: i,
                      delayed: delay, gain: gain))
                  self.port = nil
                  net.solve(catalog)
                } catch { net.message = error.localizedDescription }
              }
            }
          }
          Button("Cancel connection") { self.port = nil }
        }
      }
      Section(node.name) {
        ForEach(net.patch.links.filter { $0.destination == node.id && $0.control < 0 }) { link in
          if let socket = SpectrumInput(rawValue: link.control) {
            Button("Disconnect " + socket.name, systemImage: "link") {
              net.patch.links.removeAll { $0.id == link.id }
              net.solve(catalog)
            }
          }
        }
        ForEach(inputs.indices, id: \.self) { i in
          let input = inputs[i]
          let link = net.patch.links.first { $0.destination == node.id && $0.control == i }
          VStack {
            LabeledContent(input.name, value: input.label(values[i]))
            if let link {
              Button("Disconnect " + link.output, systemImage: "link.badge.plus") {
                net.patch.links.removeAll { $0.id == link.id }
                net.solve(catalog)
              }.font(.caption)
            } else {
              Slider(
                value: Binding(
                  get: { values[i] },
                  set: { x in
                    guard let idx = nodes.firstIndex(where: { $0.id == node.id }) else { return }
                    net.set(&net.patch.nodes[idx].setup, i, input.quantize(x))
                    net.solve(catalog)
                  }), in: input.min...input.max)
            }
          }
        }
      }
      if let result = net.results[node.id] {
        Section("Results") {
          ForEach(result.frame.outputs, id: \.title) { out in
            LabeledContent(out.title, value: significant(out.value))
          }
        }
      }
      Button("Remove node", role: .destructive) {
        net.patch.previous[node.id] = nil
        net.patch.nodes.removeAll { $0.id == node.id }
        net.patch.links.removeAll { $0.source == node.id || $0.destination == node.id }
        net.selected = nodes.first?.id
        port = nil
        net.solve(catalog)
      }
    }.formStyle(.grouped)
  }
  var body: some View {
    VStack(spacing: 0) {
      HStack {
        Text("Systems").font(.title2.bold())
        Toggle(isOn: $showingLibrary) { Label("Library", systemImage: "books.vertical") }
          .toggleStyle(.button).labelStyle(.iconOnly).help("Drag studies from the library")
        Menu("Add") {
          if let setup = s.document.setup { Button("Current study") { net.add(setup, catalog) } }
          Button("Accelerator") { net.add(catalog.accelerator, catalog) }
          ForEach(Array(Set(catalog.studies.map(\.group))).sorted(), id: \.self) { g in
            Menu(g) {
              ForEach(catalog.studies.filter { $0.group == g }, id: \.key) { lab in
                Button(lab.name) { net.add(lab.preset, catalog) }
              }
            }
          }
        }.fixedSize()
        Menu("File") {
          Button("Open…") {
            net.read(catalog, merge: false)
            port = nil
          }
          Button("Insert system…") { net.read(catalog, merge: true) }
          Button("Save as…") { net.save() }
          Divider()
          Button("Emission → Gas → Photodiode") {
            net.spectroscopy(catalog)
            port = nil
          }
          Button("RF → Accelerator") {
            net.template(catalog, rf: true)
            port = nil
          }
          Button("Window → Heating") {
            net.template(catalog, rf: false)
            port = nil
          }
          Button("New empty system") {
            net.patch = Patch()
            net.solve(catalog)
            port = nil
          }
        }.fixedSize()
        Spacer()
        if net.busy { ProgressView().controlSize(.small) }
        Button("Step \(net.patch.tick)", systemImage: "forward.frame") { net.advance(catalog) }
          .disabled(net.busy || net.message != nil).help("Advance delayed connections one step")
        Button("Open study") {
          if let id = net.selected, let result = net.results[id] {
            s.restoreStudy(result.setup)
            dismiss()
          }
        }.disabled(net.busy || net.selected.flatMap { net.results[$0] } == nil)
        Button("Done") { dismiss() }.keyboardShortcut(.cancelAction)
      }.padding(14)
      Divider()
      if showingLibrary {
        StudyShelf(index: s.experimentIndex) { key in
          if let lab = catalog.studies.first(where: { $0.key == key }) {
            net.add(lab.preset, catalog)
          }
        }
        Divider()
      }
      HStack(spacing: 0) {
        board
        Divider()
        if let node = nodes.first(where: { $0.id == net.selected }) {
          inspector(node).frame(width: 248)
        }
      }
      Divider()
      Text(
        net.message
          ?? (port == nil && spectrumSource == nil
            ? "Drag nodes to arrange. Pick an output, then select another node to connect matching units."
            : "Choose a destination node and connect an input in the inspector.")
      ).font(.callout).foregroundStyle(.secondary).padding(10)
    }.frame(width: 900, height: 550)
      .onChange(of: nodes.map(\.id)) { _, ids in
        if let id = spectrumSource, !ids.contains(id) { spectrumSource = nil }
      }
      .onAppear {
        #if DEBUG
          if CommandLine.arguments.contains("--library") { showingLibrary = true }
        #endif
        if !net.initialized { net.template(catalog, rf: true) } else { net.solve(catalog) }
      }
  }
}

private struct StudyShelf: View {
  let index: ExperimentIndex
  let add: (String) -> Void
  @State private var query = ""
  var body: some View {
    let rows = ExperimentIndex.results(index.studies, query)
    VStack(spacing: 8) {
      HStack {
        TextField("Find a study", text: $query).textFieldStyle(.roundedBorder)
          .onSubmit { if let first = rows.first { add(first.id) } }
        if !query.isEmpty { Button("Clear") { query = "" } }
        Text("\(rows.count) of \(index.studies.count)").monospacedDigit().foregroundStyle(.secondary)
      }
      ScrollView {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 205), alignment: .leading)], spacing: 8) {
          ForEach(rows) { row in
            Button {
              add(row.id)
            } label: {
              Label {
                VStack(alignment: .leading, spacing: 2) {
                  Text(row.title).lineLimit(1)
                  Text(row.family).font(.caption).foregroundStyle(.secondary)
                }
              } icon: { Image(systemName: row.icon) }
              .frame(maxWidth: .infinity, alignment: .leading).contentShape(.rect)
            }.buttonStyle(.plain).draggable(row.id).help(row.title + " · " + row.hint)
          }
        }
      }.frame(height: 108)
        .overlay { if rows.isEmpty { Text("No matching studies").foregroundStyle(.secondary) } }
    }.padding(12)
  }
}
