import SwiftUI

private struct Entry: Identifiable {
  let id: Int
  let key, title, group, icon, hint: String
}
struct LabBrowser: View {
  @EnvironmentObject var s: Studio
  @AppStorage("phaseglassFavorites") private var favorites = ""
  @AppStorage("phaseglassHistory") private var history = ""
  @FocusState private var focus: Bool
  private var selectedID: Int? { s.document.setup?.line == nil ? s.document.lab : -2 }
  private var entries: [Entry] {
    let c = s.catalog
    var rows = c.experiments.enumerated().map { i, x in
      Entry(
        id: i, key: "bench-" + x.name, title: x.name, group: x.group, icon: x.symbol, hint: x.hint)
    }
    rows.append(
      Entry(
        id: -2, key: "accelerator", title: "Accelerator", group: "Beam physics",
        icon: "point.3.connected.trianglepath.dotted", hint: "RF linac compressor FEL"))
    rows += c.studies.enumerated().map { i, x in
      Entry(
        id: i + c.experiments.count, key: x.key, title: x.name, group: x.group, icon: x.symbol,
        hint: x.hint)
    }
    return rows
  }
  private var stars: [String] { favorites.components(separatedBy: "|").filter { !$0.isEmpty } }
  private func remember(_ id: Int) {
    guard !CommandLine.arguments.contains("--benchmark-fps") else { return }
    guard !CommandLine.arguments.contains("--previews"),
      let key = entries.first(where: { $0.id == id })?.key
    else { return }
    let previous = history.components(separatedBy: "|").filter { !$0.isEmpty && $0 != key }
    history = ([key] + previous.prefix(7)).joined(separator: "|")
  }
  private func toggle(_ row: Entry) {
    favorites = (stars.contains(row.key) ? stars.filter { $0 != row.key } : stars + [row.key])
      .joined(separator: "|")
  }
  private func open(_ id: Int) {
    if id != selectedID { s.load(id) }
    focus = false
    s.search = ""
  }
  private func row(_ entry: Entry) -> some View {
    Label(entry.title, systemImage: entry.icon).lineLimit(1)
      .tag(entry.id).id(entry.id)
  }
  var body: some View {
    let rows = entries
    let query = s.search.trimmingCharacters(in: .whitespacesAndNewlines)
    let visible = rows.filter { entry in
      if query.isEmpty || entry.title.lowercased().hasPrefix(query.lowercased()) { return true }
      if query.count >= 3 && entry.title.localizedCaseInsensitiveContains(query) { return true }
      if query.caseInsensitiveCompare("FEL") == .orderedSame
        && entry.group == "Free-electron lasers"
      {
        return true
      }
      return (entry.title + " " + entry.group + " " + entry.hint).split(whereSeparator: {
        !$0.isLetter && !$0.isNumber
      }
      )
      .contains { $0.lowercased().hasPrefix(query.lowercased()) }
    }
    let pins = visible.filter { stars.contains($0.key) }
    let rest = visible.filter { !stars.contains($0.key) }
    let groups = rest.reduce(into: [String]()) { a, b in
      if !a.contains(b.group) { a.append(b.group) }
    }
    let recent = history.components(separatedBy: "|").compactMap { key in
      rows.first { $0.key == key }
    }
    VStack(spacing: 1) {
      HStack(spacing: 6) {
        Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
        TextField("Search", text: $s.search).textFieldStyle(.plain).focused($focus)
          .onSubmit {
            if let first = visible.first(where: {
              $0.title.lowercased().hasPrefix(query.lowercased())
            }
            ) ?? pins.first ?? rest.first {
              open(first.id)
            }
          }
          .onExitCommand {
            s.search = ""
            focus = false
          }
        if !s.search.isEmpty {
          Button("Clear search", systemImage: "xmark.circle.fill") { s.search = "" }.buttonStyle(
            .plain
          ).labelStyle(.iconOnly)
        } else {
          Menu {
            if let entry = rows.first(where: { $0.id == selectedID }) {
              Button(
                stars.contains(entry.key) ? "Unfavorite current" : "Favorite current",
                systemImage: "star"
              ) { toggle(entry) }
            }
            Section("Recently opened") {
              ForEach(recent) { e in Button(e.title, systemImage: e.icon) { open(e.id) } }
            }
          } label: {
            Image(systemName: "clock.arrow.circlepath")
          }
          .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize().help(
            "Favorites and recent experiments")
        }
      }.padding(.horizontal, 9).frame(height: 28).background(
        .quaternary.opacity(0.55), in: .rect(cornerRadius: 8)
      )
      .padding(.horizontal, 12).padding(.bottom, 5).padding(.top, 3)
      ScrollViewReader { proxy in
        List(selection: Binding<Int?>(get: { selectedID }, set: { if let id = $0 { open(id) } })) {
          if query.isEmpty || "Simulations".localizedCaseInsensitiveContains(query) {
            Button("Simulations", systemImage: "cube.transparent") {
              s.monitor.pause(s)
              s.inWorlds = true
            }.buttonStyle(.plain).help("Open live simulations (⌘L)")
          }
          if !pins.isEmpty { Section("Favorites") { ForEach(pins) { entry in row(entry) } } }
          ForEach(groups, id: \.self) { group in
            Section(group) { ForEach(rest.filter { $0.group == group }) { entry in row(entry) } }
          }
        }.listStyle(.sidebar)
          .contextMenu(forSelectionType: Int.self) { selection in
            if let id = selection.first, let entry = rows.first(where: { $0.id == id }) {
              let pinned = stars.contains(entry.key)
              Button(
                pinned ? "Remove from Favorites" : "Add to Favorites",
                systemImage: pinned ? "star.slash" : "star"
              ) { toggle(entry) }
            }
          }
          .overlay {
            if visible.isEmpty {
              Text("No experiments found").font(.callout).foregroundStyle(.secondary)
            }
          }
          .onChange(of: selectedID, initial: true) { _, id in
            if let id {
              proxy.scrollTo(id)
              remember(id)
            }
          }
          .onChange(of: query) { _, q in
            if let id = q.isEmpty ? selectedID : (pins.first ?? rest.first)?.id {
              proxy.scrollTo(id)
            }
          }
      }
    }.onChange(of: s.searching, initial: true) { _, active in
      if active {
        focus = true
        s.searching = false
      }
    }
  }
}
