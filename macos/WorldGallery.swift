import SwiftUI

private struct WorldTile: View {
  let lab: WorldLab
  let technical: Bool
  @State private var hovering = false
  @State private var image: StudyPicture?
  @Environment(\.accessibilityReduceMotion) private var reduced
  var body: some View {
    VStack(alignment: .leading, spacing: 7) {
      ZStack {
        Rectangle().fill(.black)
        if let image {
          StudySurface(picture: image, monitor: nil, style: technical ? .technical : Grade())
        } else {
          ProgressView().controlSize(.small)
        }
      }.aspectRatio(2, contentMode: .fit).clipShape(RoundedRectangle(cornerRadius: 10))
      Text(lab.name).font(.headline)
      Text(lab.group).font(.caption).foregroundStyle(.secondary)
    }.onHover { hovering = $0 }
      .task(id: hovering) {
        if image != nil && (!hovering || reduced) { return }
        var t = 0
        repeat {
          var c = lab.preset
          let h = sin(Double(t) * 0.14)
          if lab.tools.contains("Orbit") { c.camera[0] += h * 0.48 }
          if lab.id.hasPrefix("wave-") {
            c.values[0] = max(1, c.values[0] * (1 + h * 0.55))
            c.values[3] += 0.35 * h
          }
          if lab.id.hasPrefix("pulse-") { c.values[6] = 0.55 + 0.42 * h }
          if lab.id.hasPrefix("fel-") { c.values[0] += h * 4 }
          if lab.id == "gr-lens" { c.values[2] += h * 0.32 }
          let req = WorldRequest(
            config: c, reset: true, steps: t % 16 + 1, detail: 0, technical: technical)
          guard let result = try? await req.render(preview: true), !Task.isCancelled else { return }
          image = result.1
          if !hovering || reduced { return }
          try? await Task.sleep(for: .milliseconds(80))
          t += 1
        } while !Task.isCancelled
      }
  }
}

struct WorldGallery: View {
  @EnvironmentObject var studio: Studio
  let player: WorldPlayer
  @Environment(\.dismiss) var close
  @AppStorage("pgWorldCollections") private var saved = Data()
  @AppStorage("worldStars") private var pins = ""
  @State private var filter = "All"
  @State private var query = ""
  @State private var name = ""
  @State private var creating = false
  private var collections: [String: [String]] {
    (try? JSONDecoder().decode([String: [String]].self, from: saved)) ?? [:]
  }
  private let sets = [
    "Highlights": ["astro-merger", "gr-kerr", "wave-vortex", "gas-bloom", "fel-path"],
    "New experiments": ["astro-flyby", "gr-flare", "wave-pair", "gas-chop", "fel-chirp"],
  ]
  private var items: [WorldLab] {
    let words = SearchTerms.Query(query)
    return player.labs.filter { l in
      (filter == "All"
        || (filter == "Favorites"
          ? pins.components(separatedBy: "|").contains(l.id)
          : (sets[filter] ?? collections[filter])?.contains(l.id) == true))
        && studio.experimentIndex.byID["world:" + l.id]?.search.rank(words) != nil
    }
  }
  private func edit(_ collection: String, _ id: String) {
    var c = collections
    var ids = c[collection] ?? []
    if ids.contains(id) { ids.removeAll { $0 == id } } else { ids.append(id) }
    c[collection] = ids
    if let data = try? JSONEncoder().encode(c) { saved = data }
  }
  var body: some View {
    VStack(spacing: 16) {
      HStack {
        Text("Simulations").font(.title2.bold())
        TextField("Search", text: $query).textFieldStyle(.roundedBorder)
        Picker("Collection", selection: $filter) {
          ForEach(
            ["All", "Highlights", "New experiments", "Favorites"] + collections.keys.sorted(),
            id: \.self
          ) { Text($0) }
        }.labelsHidden().frame(width: 146)
        Button("New collection", systemImage: "folder.badge.plus") { creating = true }.labelStyle(
          .iconOnly)
        Button("Done") { close() }.keyboardShortcut(.cancelAction)
      }
      ScrollView {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 218), spacing: 16)], spacing: 22) {
          ForEach(items) { l in
            Button {
              if l.id != player.lab.id { player.select(l) }
              close()
            } label: {
              WorldTile(lab: l, technical: player.technical)
            }
            .buttonStyle(.plain)
            .contextMenu {
              ForEach(collections.keys.sorted(), id: \.self) { g in
                Button((collections[g]?.contains(l.id) == true ? "Remove from " : "Add to ") + g) {
                  edit(g, l.id)
                }
              }
              Button("New collection…") { creating = true }
            }
          }
        }
      }.overlay {
        if items.isEmpty {
          ContentUnavailableView(
            "No simulations", systemImage: "square.grid.2x2",
            description: Text(
              "Clear the search or use a simulation’s context menu in All to add it here."))
        }
      }
      Text("Hover to preview · Control-click to organize").font(.caption).foregroundStyle(
        .secondary)
    }.padding(20).frame(width: 812, height: 545)
      .alert("New collection", isPresented: $creating) {
        TextField("Name", text: $name)
        Button("Cancel", role: .cancel) {}
        Button("Create") {
          var groups = collections
          groups[name] = []
          if let data = try? JSONEncoder().encode(groups) { saved = data }
          name = ""
        }.disabled(
          name.trimmingCharacters(in: .whitespaces).isEmpty || ["All", "Favorites"].contains(name)
            || sets[name] != nil
            || collections[name] != nil)
      }
  }
}
