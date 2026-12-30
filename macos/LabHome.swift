import SwiftUI

// Reuse four offline stills from the catalog. No live solver or gallery
// renderer is mounted until an experiment is opened.
private struct StartingPoint: Identifiable {
  let id, instruction: String
  let image: NSImage?

  init(_ id: String, _ preview: String, _ instruction: String) {
    self.id = id
    self.instruction = instruction
    let source = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().appending(path: "site/media/previews/\(preview).webp")
    image = NSImage(
      contentsOf: Bundle.main.url(forResource: preview, withExtension: "webp") ?? source)
  }
}

struct LabHome: View {
  let s: Studio
  @AppStorage("phaseglassHistory") private var history = ""
  @AppStorage("phaseglassFavorites") private var favorites = ""
  @AppStorage("worldStars") private var worldStars = ""
  @State private var showFavorites = false
  private static let feature = StartingPoint(
    "world:gr-kerr", "simulation-gr-kerr",
    "Tilt your view to see the far side of the disk curve over the black hole.")
  private static let starters = [
    StartingPoint(
      "bench-Newton’s prism", "bench-newton-s-prism",
      "Turn the prism to separate the colors in white light."),
    StartingPoint(
      "dendrite", "study-dendrite", "Change the vapor level and watch the branches compete."),
    StartingPoint("nebula", "study-nebula", "See where hydrogen, oxygen and sulfur glow."),
  ]
  private var recent: [LibraryEntry] {
    let current = s.resumeLive.flatMap { $0 ? "world:" + s.worlds.lab.id : s.labKey }
    return history.split(separator: "|").compactMap { s.experimentIndex.byID[String($0)] }
      .filter { $0.id != current }
  }
  private var saved: [LibraryEntry] {
    let ids =
      favorites.split(separator: "|").map(String.init)
      + worldStars.split(separator: "|").map { "world:" + $0 }
    return ids.compactMap { s.experimentIndex.byID[$0] }
  }

  var body: some View {
    GeometryReader { geo in
      let small = geo.size.width < 780
      ScrollView {
        VStack(alignment: .leading, spacing: small ? 20 : 26) {
          HStack(spacing: 10) {
            Text("Phaseglass").font(.largeTitle.bold())
            Spacer()
            Button("Open…", systemImage: "folder") { s.chooseFile() }
              .help("Open an experiment or simulation (⌘O)")
            Button("Projects", systemImage: "folder.badge.gearshape") { s.projects() }
              .help("Open projects (⌘J)")
            Button("New Bench", systemImage: "plus") { s.clear() }
              .help("Build an optical bench (⌘N)")
          }.controlSize(.large).lineLimit(1)
          if let live = s.resumeLive {
            Button {
              s.resume()
            } label: {
              HStack(spacing: 10) {
                Image(systemName: "play.circle.fill").font(.title2)
                Text("Resume").fontWeight(.medium)
                Text(live ? s.worlds.lab.name : s.title).foregroundStyle(.secondary).lineLimit(1)
                Spacer()
              }.padding(.horizontal, 14).frame(height: 44)
                .background(.quaternary.opacity(0.5), in: .rect(cornerRadius: 12))
                .contentShape(.rect)
            }.buttonStyle(HomeButtonStyle())
          }
          spotlight(small)
          VStack(alignment: .leading, spacing: 14) {
            HStack {
              Text("Experiments").font(.title2.bold())
              Spacer()
              Button {
                s.commandPalette = true
              } label: {
                Label("Search the lab", systemImage: "magnifyingglass")
                Text("⌘K").foregroundStyle(.secondary)
              }.buttonStyle(.borderless).help("Find an experiment or action")
            }
            HStack(alignment: .top, spacing: small ? 14 : 20) {
              ForEach(Self.starters) { point in
                if let entry = s.experimentIndex.byID[point.id] {
                  Button {
                    s.openExperiment(entry)
                  } label: {
                    VStack(alignment: .leading, spacing: 5) {
                      Color.black.aspectRatio(2, contentMode: .fit)
                        .overlay {
                          if let image = point.image {
                            Image(nsImage: image).resizable().scaledToFit()
                          }
                        }
                        .clipShape(.rect(cornerRadius: 12)).padding(.bottom, 5)
                      Text(entry.title).font(.headline)
                      Text(point.instruction).foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                    }.frame(maxWidth: .infinity, alignment: .leading).contentShape(.rect)
                  }.buttonStyle(HomeButtonStyle())
                }
              }
            }
          }
          if !recent.isEmpty || !saved.isEmpty { historyList }
        }
        .frame(maxWidth: 960).padding(.horizontal, small ? 24 : 40).padding(.vertical, 22)
        .frame(maxWidth: .infinity)
      }
    }
  }

  @ViewBuilder private func spotlight(_ small: Bool) -> some View {
    let point = Self.feature
    if let entry = s.experimentIndex.byID[point.id] {
      Button {
        s.openExperiment(entry)
      } label: {
        GeometryReader { bounds in
          ZStack(alignment: .leading) {
            Color(red: 0.035, green: 0.034, blue: 0.04)
            if let image = point.image {
              Image(nsImage: image).resizable().scaledToFill()
                .frame(width: bounds.size.width * 0.69, height: bounds.size.height)
                .clipped().mask(
                  LinearGradient(
                    stops: [
                      .init(color: .clear, location: 0), .init(color: .black, location: 0.31),
                    ], startPoint: .leading, endPoint: .trailing)
                )
                .frame(maxWidth: .infinity, alignment: .trailing)
            }
            VStack(alignment: .leading, spacing: small ? 8 : 12) {
              Text(entry.title).font(.system(size: small ? 25 : 32, weight: .bold))
              Text(point.instruction).font(small ? .body : .title3)
                .foregroundStyle(.white.opacity(0.82)).fixedSize(horizontal: false, vertical: true)
              Label("Open experiment", systemImage: "play.fill").font(.headline)
                .padding(.horizontal, 16).frame(height: 32)
                .foregroundStyle(.black).background(.white, in: Capsule()).padding(.top, 5)
            }.foregroundStyle(.white)
              .frame(width: bounds.size.width * 0.33, alignment: .leading)
              .padding(.leading, small ? 22 : 34)
          }.clipShape(.rect(cornerRadius: 18)).contentShape(.rect)
        }.frame(height: small ? 200 : 262)
      }.buttonStyle(HomeButtonStyle())
    }
  }

  private var historyList: some View {
    let useFavorites = recent.isEmpty || (showFavorites && !saved.isEmpty)
    return VStack(alignment: .leading, spacing: 6) {
      HStack {
        Text(useFavorites ? "Favorites" : "Recently opened").font(.title2.bold())
        Spacer()
        if !recent.isEmpty && !saved.isEmpty {
          Picker("Show", selection: $showFavorites) {
            Text("Recent").tag(false)
            Text("Favorites").tag(true)
          }.labelsHidden().pickerStyle(.segmented).fixedSize()
        }
      }.padding(.bottom, 4)
      ForEach(useFavorites ? saved : recent) { entry in
        Button {
          s.openExperiment(entry)
        } label: {
          HStack(spacing: 12) {
            Image(systemName: entry.icon).frame(width: 22).foregroundStyle(.secondary)
            Text(entry.title).lineLimit(1)
            Spacer()
            Text(entry.detail).foregroundStyle(.secondary).font(.callout).lineLimit(1)
          }.frame(height: 32).contentShape(.rect)
        }.buttonStyle(HomeButtonStyle()).help(entry.hint)
        Divider()
      }
    }
  }
}

private struct HomeButtonStyle: ButtonStyle {
  @State private var hovering = false
  func makeBody(configuration: Configuration) -> some View {
    configuration.label
      .background {
        RoundedRectangle(cornerRadius: 12).fill(
          Color.primary.opacity(
            configuration.isPressed ? 0.12 : hovering ? 0.06 : 0
          )
        ).padding(-6)
      }
      .onHover { hovering = $0 }
  }
}
