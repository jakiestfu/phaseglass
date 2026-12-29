import SwiftUI

enum StudioPanel: Identifiable {
  case explore(Record)
  case network, timeline
  case projects
  var id: String {
    switch self {
    case .network: return "systems"
    case .timeline: return "timeline"
    case .projects: return "projects"
    case .explore: return "explore"
    }
  }
}

extension Studio {
  func restoreStudy(_ setup: StudySetup) {
    guard let index = catalog.studies.firstIndex(where: { $0.key == setup.study }) else { return }
    monitor.pause(self)
    if document.setup?.study == setup.study && document.setup?.line?.stage == setup.line?.stage {
      adjust(setup)
    } else {
      loadStudy(index, setup)
    }
  }
  func explore() {
    guard let setup = document.setup else { return }
    monitor.pause(self)
    panel = .explore(Record(spec: Scan(setup)))
  }
  func projects() {
    monitor.pause(self)
    panel = .projects
  }
  func sendRF() {
    guard let setup = document.setup else { return }
    do {
      let next: StudySetup = try Engine.call("handoff", Engine.json(setup))
      restoreStudy(next)
    } catch { errorMessage = error.localizedDescription }
  }
}

struct ProjectSnapshot: Identifiable, Codable {
  var id = UUID()
  var name: String
  var date = Date()
  var data: String
  var parent: UUID?
  var run: Record?
  var favorite = false
}

struct Project: Identifiable, Codable {
  var id = UUID()
  var name: String
  var items: [ProjectSnapshot] = []
  var baseline: UUID?
}

private struct LibraryData: Codable {
  var version = 1
  var projects = [Project(name: "My experiments")]
  var active = 0
}

@MainActor final class ProjectLibrary: ObservableObject {
  @Published private var data = LibraryData()
  private let file: URL?
  private var original: Data?
  private(set) var issue: String?
  var projects: [Project] { data.projects }
  var active: Project { data.projects[data.active] }
  init(
    file: URL? = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)
      .first?.appending(path: "Phaseglass/Projects.json")
  ) {
    self.file = file
    guard let file, FileManager.default.fileExists(atPath: file.path) else { return }
    do {
      let bytes = try Data(contentsOf: file)
      let decoded = try JSONDecoder().decode(LibraryData.self, from: bytes)
      guard decoded.version == 1, decoded.projects.indices.contains(decoded.active) else {
        throw Problem(error: "Unsupported project library.")
      }
      data = decoded
      original = bytes
    } catch { issue = error.localizedDescription }
  }
  private func update(_ change: (inout LibraryData) -> Void) throws {
    if let issue { throw Problem(error: issue) }
    var next = data
    change(&next)
    if let file {
      try FileManager.default.createDirectory(
        at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      if FileManager.default.fileExists(atPath: file.path) {
        let bytes = try Data(contentsOf: file)
        guard original == bytes else {
          throw Problem(
            error:
              "Projects changed in another window. Reopen Phaseglass to load the latest library.")
        }
      }
      let encoded = try JSONEncoder().encode(next)
      try encoded.write(to: file, options: .atomic)
      original = encoded
    }
    data = next
  }
  func create(_ name: String) throws {
    try update {
      $0.projects.append(Project(name: name))
      $0.active = $0.projects.count - 1
    }
  }
  func choose(_ id: UUID) throws {
    if let i = projects.firstIndex(where: { $0.id == id }) { try update { $0.active = i } }
  }
  func edit(_ change: (inout Project) -> Void) throws {
    try update { d in
      let i = d.active
      change(&d.projects[i])
    }
  }
  func capture(_ s: Studio, name: String = "", run: Record? = nil) throws {
    let encoded: String
    if let setup = run?.spec.setup ?? s.document.setup {
      if let run, let i = run.pinned {
        encoded = try Engine.call("writeStudy", Engine.json(run.spec.sample(i)))
      } else {
        encoded = try Engine.call("writeStudy", Engine.json(setup))
      }
    } else {
      encoded = try Engine.call("save", Engine.encode(s.document.items))
    }
    let title =
      run.flatMap { r in s.catalog.studies.first { $0.key == r.spec.setup.study }?.name }.map {
        $0 + (run?.spec.jitter == true ? " · Trials" : " · Sweep")
      } ?? s.title
    let item = ProjectSnapshot(
      name: name.isEmpty ? title : name, data: encoded, parent: s.document.parent, run: run)
    try edit { $0.items.insert(item, at: 0) }
    if run == nil { s.document.parent = item.id }
  }
  func load(_ item: ProjectSnapshot, in s: Studio) throws {
    try s.restoreProjectSnapshot(item)
  }
  func compare(_ snapshot: ProjectSnapshot, in s: Studio) async throws {
    let base: StudySetup = try Engine.call("readStudy", snapshot.data)
    guard let setup = s.document.setup, base.study == setup.study, base.mode == setup.mode,
      (base.line == nil) == (setup.line == nil), (base.follow == nil) == (setup.follow == nil)
    else { throw Problem(error: "Choose a baseline from the same study and display mode.") }
    let (frame, picture) = try await StudyWorker.shared.render(base, technical: s.technical)
    guard s.document.setup == setup else { return }
    s.sceneTools.reference = SceneReference(setup: base, image: picture, frame: frame)
    s.sceneTools.divider = 0.5
  }
}
struct ProjectsSheet: View {
  @EnvironmentObject var s: Studio
  @ObservedObject var library: ProjectLibrary
  @Environment(\.dismiss) var dismiss
  @State private var query = ""
  @State private var title = ""
  @State private var newProject = false
  @State private var issue: String?
  @State private var remove: ProjectSnapshot?
  private var project: Project { library.active }
  private var trimmed: String { title.trimmingCharacters(in: .whitespacesAndNewlines) }
  private var matches: [ProjectSnapshot] {
    project.items.filter { query.isEmpty || $0.name.localizedCaseInsensitiveContains(query) }
      .sorted { $0.favorite != $1.favorite ? $0.favorite : $0.date > $1.date }
  }
  private func perform(_ action: () throws -> Void) {
    do {
      try action()
      issue = nil
    } catch { issue = error.localizedDescription }
  }
  private func row(_ item: ProjectSnapshot) -> some View {
    HStack(spacing: 12) {
      Button {
        perform {
          try library.edit { p in
            if let i = p.items.firstIndex(where: { $0.id == item.id }) {
              p.items[i].favorite.toggle()
            }
          }
        }
      } label: {
        Image(systemName: item.favorite ? "star.fill" : "star")
      }.help("Favorite")
      VStack(alignment: .leading, spacing: 2) {
        Text(item.name).fontWeight(.medium)
        HStack(spacing: 6) {
          Text(item.date.formatted(date: .abbreviated, time: .shortened))
          if let run = item.run { Text("· \(run.points.count) samples") }
          if let from = project.items.first(where: { $0.id == item.parent }) {
            Text("· from " + from.name)
          }
        }.font(.caption).foregroundStyle(.secondary).lineLimit(1)
      }
      Spacer()
      if item.run != nil {
        Button("Results") {
          guard let run = item.run else { return }
          perform {
            let axes = try run.spec.axes()
            guard run.spec.version == 1, (2...64).contains(run.spec.n),
              axes.indices.contains(run.spec.x),
              run.spec.y.map({ axes.indices.contains($0) }) ?? true,
              run.names.indices.contains(run.metric), run.complete,
              run.pinned.map({ run.points.indices.contains($0) }) ?? true,
              run.points.allSatisfy({
                $0.values.count == run.names.count && ($0.y == nil) == (run.spec.y == nil)
              })
            else { throw Problem(error: "Unsupported scan.") }
            _ = try run.spec.sample(0)
            s.panel = .explore(run)
          }
        }.buttonStyle(.bordered)
      }
      Button("Open") {
        perform {
          try library.load(item, in: s)
          dismiss()
        }
      }.buttonStyle(.bordered).help("Open a copy and save edits as a new variant")
      Menu {
        Button(project.baseline == item.id ? "Unpin baseline" : "Pin as baseline") {
          perform { try library.edit { $0.baseline = $0.baseline == item.id ? nil : item.id } }
        }
        Divider()
        Button("Delete…", role: .destructive) { remove = item }
      } label: {
        Image(systemName: "ellipsis.circle")
      }.fixedSize().menuIndicator(.hidden)
    }.buttonStyle(.plain).padding(.vertical, 6)
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 14) {
      HStack {
        Text("Projects").font(.title2.bold())
        Picker(
          "Project",
          selection: Binding(get: { project.id }, set: { id in perform { try library.choose(id) } })
        ) {
          ForEach(library.projects) { p in Text(p.name).tag(p.id) }
        }.labelsHidden().fixedSize()
        Button("New project", systemImage: "folder.badge.plus") {
          newProject.toggle()
          title = ""
        }.labelStyle(.iconOnly).help("New project")
        Spacer()
        TextField("Search project", text: $query).frame(width: 155)
      }
      if !s.atHome || newProject {
        HStack {
          TextField(newProject ? "Project name" : s.title, text: $title)
          Button(newProject ? "Create project" : "Save variant") {
            perform {
              if newProject {
                try library.create(trimmed)
                newProject = false
              } else {
                try library.capture(s, name: trimmed)
              }
              title = ""
              query = ""
            }
          }.disabled(newProject && trimmed.isEmpty)
          if newProject {
            Button("Cancel") {
              newProject = false
              title = ""
            }
          }
        }
      }
      if !s.atHome, let base = project.items.first(where: { $0.id == project.baseline }) {
        HStack {
          Label(base.name, systemImage: "pin.fill").lineLimit(1)
          Spacer()
          Button("Compare with current study") {
            Task {
              do {
                try await library.compare(base, in: s)
                dismiss()
              } catch { issue = error.localizedDescription }
            }
          }.disabled(s.study == nil)
        }.foregroundStyle(.secondary)
      }
      List(matches) { item in row(item) }.listStyle(.inset).clipShape(.rect(cornerRadius: 10))
        .overlay {
          if matches.isEmpty {
            ContentUnavailableView(
              query.isEmpty ? "Save your first variant" : "No matching variants",
              systemImage: "square.stack",
              description: Text(
                query.isEmpty
                  ? (s.atHome ? "Open an experiment and save a variant in Projects." : "Save the current setup, then open a copy to branch from it.")
                  : "Try another name."))
          }
        }
      if let message = issue ?? library.issue { Text(message).foregroundStyle(.red) }
      HStack {
        Text("Changes to an open copy leave saved variants intact.").font(.caption).foregroundStyle(
          .secondary)
        Spacer()
        Button("Done") { dismiss() }.keyboardShortcut(.cancelAction)
      }
    }.padding(20).frame(width: 610, height: 450)
      .alert(
        "Delete this saved variant?",
        isPresented: Binding(get: { remove != nil }, set: { if !$0 { remove = nil } }),
        presenting: remove
      ) { item in
        Button("Delete", role: .destructive) {
          perform {
            try library.edit {
              $0.items.removeAll { $0.id == item.id }
              if $0.baseline == item.id { $0.baseline = nil }
            }
          }
        }
        Button("Cancel", role: .cancel) {}
      }
  }
}
