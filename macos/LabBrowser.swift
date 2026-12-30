import SwiftUI

private enum Shelf: String, CaseIterable {
  case all = "All experiments"
  case benches = "Optical benches"
  case studies = "Guided studies"
  case simulations = "Simulations"
  case favorites = "Favorites"
  case recent = "Recent"
  var icon: String {
    switch self {
    case .all: "square.stack"
    case .benches: "triangle"
    case .studies: "book"
    case .simulations: "cube.transparent"
    case .favorites: "star"
    case .recent: "clock"
    }
  }
}

struct LabBrowser: View {
  // Only selection and search state affect this list. Keep it independent
  // of Studio's camera, detector, playback and inspector invalidations.
  let s: Studio
  @Bindable var query: LibraryQuery
  let labKey: String?
  let home, live, presenting, searching: Bool
  @AppStorage("phaseglassFavorites") private var favorites = ""
  @AppStorage("worldStars") private var worldStars = ""
  @AppStorage("phaseglassHistory") private var history = ""
  @FocusState private var focus: Bool
  @State private var shelf = Shelf.all
  @State private var expanded: Set<String> = []
  @State private var revealed: String?
  @State private var worldID: String?
  @State private var scrollTarget: String?
  @State private var picked: String?

  private var index: ExperimentIndex { s.experimentIndex }
  private var selection: String? {
    if home { return nil }
    return live ? "world:" + (worldID ?? s.worlds.lab.id) : labKey
  }
  private var pinned: Set<String> {
    Set(
      favorites.split(separator: "|").map(String.init)
        + worldStars.split(separator: "|").map { "world:" + $0 })
  }
  private func toggle(_ entry: LibraryEntry) {
    let key = entry.live ? String(entry.id.dropFirst("world:".count)) : entry.id
    var keys = (entry.live ? worldStars : favorites).split(separator: "|").map(String.init)
    if keys.contains(key) { keys.removeAll { $0 == key } } else { keys.append(key) }
    let value = keys.joined(separator: "|")
    if entry.live { worldStars = value } else { favorites = value }
  }
  private func remember(_ id: String) {
    guard !CommandLine.arguments.contains("--benchmark-fps"),
      !CommandLine.arguments.contains("--previews")
    else { return }
    let recent = history.split(separator: "|").map(String.init).filter { $0 != id }
    let next = ([id] + recent.prefix(11)).joined(separator: "|")
    if next != history { history = next }
  }
  private func items(_ stars: Set<String>) -> [LibraryEntry] {
    switch shelf {
    case .all: index.entries
    case .benches: index.entries.filter(\.isBench)
    case .studies: index.studies
    case .simulations: index.entries.filter(\.live)
    case .favorites: index.entries.filter { stars.contains($0.id) }
    case .recent: history.split(separator: "|").compactMap { index.byID[String($0)] }
    }
  }
  private func open(_ entry: LibraryEntry) {
    focus = false
    s.openExperiment(entry)
  }
  private func reset() {
    query.text = ""
    shelf = .all
    focus = false
  }
  private func choose(_ next: Shelf) {
    shelf = next
    focus = false
    let first = items(pinned).first?.topic
    revealed = first
  }
  private func expansion(_ group: String) -> Binding<Bool> {
    Binding(
      get: { expanded.contains(group) || revealed == group },
      set: { show in
        if show {
          expanded.insert(group)
        } else {
          if revealed == group { revealed = nil }
          expanded.remove(group)
        }
      })
  }
  private func row(_ item: LibraryEntry, _ saved: Bool, detail: Bool) -> some View {
    Label {
      HStack(spacing: 5) {
        VStack(alignment: .leading, spacing: 2) {
          Text(item.title).foregroundStyle(Color.primary).lineLimit(2)
            .fixedSize(horizontal: false, vertical: true)
          if detail {
            Text(item.detail).font(.caption).foregroundStyle(.secondary).lineLimit(1)
          }
        }
        Spacer(minLength: 0)
        if saved {
          Image(systemName: "star.fill").font(.caption2).foregroundStyle(.secondary)
            .accessibilityLabel("Favorite")
        }
      }
    } icon: {
      Image(systemName: item.icon).foregroundStyle(.secondary)
    }.padding(.leading, detail ? 0 : 11)
      .tag(item.id).id(item.id).help("\(item.detail) · \(item.hint)")
  }
  private func header(_ rows: [LibraryEntry]) -> some View {
    VStack(spacing: 9) {
      HStack(spacing: 8) {
        Button {
          reset()
          s.showHome()
        } label: {
          HStack(spacing: 8) {
            Image(systemName: home ? "house.fill" : "house").frame(width: 18)
            Text("Home").fontWeight(.medium)
            Spacer()
          }
          .padding(.horizontal, 9).frame(height: 30)
          .background(home ? Color.primary.opacity(0.11) : .clear, in: .rect(cornerRadius: 9))
          .contentShape(.rect)
        }.buttonStyle(.plain).help("Home (⌘1)")
          .accessibilityAddTraits(home ? .isSelected : [])
        Button { s.commandPalette = true } label: {
          Text("⌘K").font(.callout.weight(.medium)).foregroundStyle(.secondary)
            .padding(.horizontal, 6).padding(.vertical, 3)
            .background(.quaternary.opacity(0.55), in: .rect(cornerRadius: 6))
        }.buttonStyle(.plain).accessibilityLabel("Command Palette").help("Command Palette (⌘K)")
      }
      HStack(spacing: 6) {
        Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
        TextField("Search experiments", text: $query.text).textFieldStyle(.plain).focused($focus)
          .onSubmit { if let first = rows.first, !query.text.isEmpty { open(first) } }
          .onExitCommand {
            query.text = ""
            focus = false
          }
        if !query.text.isEmpty {
          Button("Clear search", systemImage: "xmark.circle.fill") {
            query.text = ""
            focus = true
          }.buttonStyle(.plain).labelStyle(.iconOnly)
        }
      }
      .padding(.horizontal, 8).frame(height: 28)
      .background(.quaternary.opacity(0.55), in: .rect(cornerRadius: 8))
      HStack(spacing: 8) {
        Menu {
          Picker("Show", selection: Binding(get: { shelf }, set: choose)) {
            ForEach(Shelf.allCases, id: \.self) { scope in
              Label(scope.rawValue, systemImage: scope.icon).tag(scope)
            }
          }.pickerStyle(.inline)
          if let selection, let current = index.byID[selection] {
            Divider()
            Button(
              pinned.contains(selection) ? "Unfavorite current" : "Favorite current",
              systemImage: "star"
            ) { toggle(current) }
          }
          if query.text.isEmpty && shelf != .recent && shelf != .favorites && shelf != .benches {
            Divider()
            Button("Expand all") { expanded = Set(index.topics) }
            Button("Collapse all") {
              expanded.removeAll()
              revealed = nil
            }
          }
        } label: {
          HStack(spacing: 4) {
            Text(shelf.rawValue).fontWeight(.medium).lineLimit(1)
            Image(systemName: "chevron.down").font(.caption2)
          }
        }.menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize(horizontal: false, vertical: true)
        Spacer(minLength: 0)
        ForEach([Shelf.favorites, .recent], id: \.self) { scope in
          Button(scope.rawValue, systemImage: scope.icon + (shelf == scope ? ".fill" : "")) {
            choose(shelf == scope ? .all : scope)
          }.buttonStyle(.plain).labelStyle(.iconOnly).frame(width: 18, height: 22).help(scope.rawValue)
        }
      }.padding(.horizontal, 3)
    }.padding(.horizontal, 12).padding(.top, 5).padding(.bottom, 6)
  }
  private var empty: some View {
    VStack(spacing: 8) {
      let searching = !query.text.isEmpty
      Image(systemName: searching ? "magnifyingglass" : shelf.icon).font(.title2)
      Text(searching ? "No matches" : "No \(shelf.rawValue.lowercased())").font(.headline)
      if !searching && shelf == .favorites {
        Text("Control-click an experiment to add it here.").font(.callout)
      }
      Button("Show all experiments") { reset() }.controlSize(.small)
    }.multilineTextAlignment(.center).foregroundStyle(.secondary).padding()
  }
  var body: some View {
    let stars = pinned
    let rows = ExperimentIndex.results(items(stars), query.text)
    let groups = Dictionary(grouping: rows, by: \.topic)
    let topics = index.topics.filter { groups[$0] != nil }
    let flat = !query.text.isEmpty || shelf == .recent || shelf == .favorites || topics.count == 1
    VStack(spacing: 0) {
      header(rows)
      Divider().padding(.horizontal, 12)
      ScrollViewReader { proxy in
        List(
          selection: Binding<String?>(
            get: { selection },
            set: { key in
              guard let key, key != selection, let entry = index.byID[key] else { return }
              picked = key
              open(entry)
            })
        ) {
          if flat && !rows.isEmpty {
            Text("\(rows.count) \(rows.count == 1 ? "result" : "results")")
              .font(.caption).foregroundStyle(.secondary).selectionDisabled()
            ForEach(rows) { item in row(item, stars.contains(item.id), detail: true) }
          } else {
            ForEach(topics, id: \.self) { topic in
              let section = groups[topic] ?? []
              let shown = expansion(topic)
              Button {
                shown.wrappedValue.toggle()
              } label: {
                HStack(spacing: 7) {
                  Image(systemName: "chevron.right").font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary).frame(width: 11)
                    .rotationEffect(.degrees(shown.wrappedValue ? 90 : 0))
                  Text(topic).fontWeight(.medium).foregroundStyle(Color.primary).lineLimit(1)
                  Spacer(minLength: 0)
                  Text("\(section.count)").font(.caption.monospacedDigit()).foregroundStyle(.secondary)
                }.padding(.trailing, 5).frame(minHeight: 27).contentShape(.rect)
              }.buttonStyle(.plain).selectionDisabled()
                .accessibilityValue(shown.wrappedValue ? "Expanded" : "Collapsed")
              if shown.wrappedValue {
                ForEach(section) { item in row(item, stars.contains(item.id), detail: false) }
              }
            }
          }
        }.listStyle(.sidebar)
          .contentMargins(.vertical, 5, for: .scrollContent)
          .clipped()
          .contextMenu(forSelectionType: String.self) { keys in
            if let key = keys.first, let item = index.byID[key] {
              let saved = stars.contains(key)
              Button(
                saved ? "Remove from Favorites" : "Add to Favorites",
                systemImage: saved ? "star.slash" : "star"
              ) { toggle(item) }
            }
          }
          .overlay { if rows.isEmpty { empty } }
          .onChange(of: selection, initial: true) { _, id in
            guard let id, let item = index.byID[id], !presenting else { return }
            remember(id)
            // Keep the clicked row under the pointer. Reveal outside selections such as links.
            defer { picked = nil }
            if picked != id {
              revealed = item.topic
              if !rows.contains(where: { $0.id == id }) { reset() }
              scrollTarget = id
            }
          }
          .onChange(of: query.text) { _, query in
            if query.isEmpty, let selection { revealed = index.byID[selection]?.topic }
            scrollTarget = query.isEmpty ? selection : rows.first?.id
          }
          .onChange(of: shelf) { _, _ in
            if shelf == .all && query.text.isEmpty, let selection {
              revealed = index.byID[selection]?.topic
              scrollTarget = selection
            } else {
              scrollTarget = rows.first?.id
            }
          }
          .task(id: scrollTarget) {
            guard let id = scrollTarget, !presenting else { return }
            await Task.yield()
            if !Task.isCancelled {
              proxy.scrollTo(id, anchor: query.text.isEmpty && id == selection ? .center : nil)
              scrollTarget = nil
            }
          }
      }
    }
    .onReceive(s.worlds.$lab) { lab in
      if worldID != lab.id { worldID = lab.id }
    }
    .onChange(of: home) { _, active in
      if active {
        revealed = nil
        scrollTarget = nil
      }
    }
    .onChange(of: searching, initial: true) { _, active in
      if active {
        shelf = .all
        query.text = ""
        focus = true
        s.searching = false
      }
    }
  }
}
