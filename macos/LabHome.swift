import SwiftUI

// Reuse just three offline stills from the catalog. No live solver or gallery
// renderer is mounted until an experiment is opened.
private struct StartingPoint: Identifiable {
  let id, instruction: String
  let image: NSImage?

  init(_ id: String, _ preview: String, _ instruction: String) {
    self.id = id
    self.instruction = instruction
    let source = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().appending(path: "site/media/previews/\(preview).webp")
    image = NSImage(contentsOf: Bundle.main.url(forResource: preview, withExtension: "webp") ?? source)
  }
}

struct LabHome: View {
  let s: Studio
  @AppStorage("phaseglassHistory") private var history = ""
  private static let starters = [
    StartingPoint("bench-Newton’s prism", "bench-newton-s-prism", "Rotate the prism to split white light."),
    StartingPoint("world:gr-kerr", "simulation-gr-kerr", "Tilt the view around a black hole."),
    StartingPoint("dendrite", "study-dendrite", "Change the vapor level to grow a crystal."),
  ]

  private var recent: [LibraryEntry] {
    let current = s.resumeLive.flatMap { $0 ? "world:" + s.worlds.lab.id : s.labKey }
    return history.split(separator: "|").compactMap { s.experimentIndex.byID[String($0)] }
      .filter { $0.id != current }
  }

  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 30) {
        HStack(spacing: 10) {
          Text("Home").font(.largeTitle.bold())
          Spacer()
          Button("Open…", systemImage: "folder") { s.chooseFile() }
            .help("Open an experiment or simulation (⌘O)")
          Button("Projects", systemImage: "folder.badge.gearshape") { s.projects() }
          Button("New Bench", systemImage: "plus") { s.clear() }
        }.controlSize(.large)
        if let live = s.resumeLive {
          Button { s.resume() } label: {
            Label("Resume \(live ? s.worlds.lab.name : s.title)", systemImage: "play.circle.fill")
              .lineLimit(1)
          }.controlSize(.large)
        }
        VStack(alignment: .leading, spacing: 14) {
          Text("Start exploring").font(.title2.bold())
          HStack(alignment: .top, spacing: 18) {
            ForEach(Self.starters) { point in
              if let entry = s.experimentIndex.byID[point.id] {
                Button { s.openExperiment(entry) } label: {
                  VStack(alignment: .leading, spacing: 6) {
                    Color.black.aspectRatio(2, contentMode: .fit)
                      .overlay {
                        if let image = point.image {
                          Image(nsImage: image).resizable().scaledToFit()
                        }
                      }
                      .clipShape(.rect(cornerRadius: 13)).padding(.bottom, 5)
                    Text(entry.title).font(.headline)
                    Text(point.instruction).font(.callout).foregroundStyle(.secondary)
                      .fixedSize(horizontal: false, vertical: true)
                  }.frame(maxWidth: .infinity, alignment: .leading).contentShape(.rect)
                }.buttonStyle(HomeButtonStyle())
              }
            }
          }
        }
        let previous = recent
        let more = ["world:gas-jets", "accelerator", "aurora", "bench-Double slit"].compactMap {
          s.experimentIndex.byID[$0]
        }
        VStack(alignment: .leading, spacing: 8) {
          HStack {
            Text(previous.isEmpty ? "More to explore" : "Recently opened").font(.title2.bold())
            Spacer()
            Button("Find Experiment", systemImage: "magnifyingglass") { s.searching = true }
              .buttonStyle(.borderless).help("Search all experiments (⌘F)")
          }
          ForEach((previous.isEmpty ? more : previous).prefix(5)) { entry in
            Button { s.openExperiment(entry) } label: {
              HStack(spacing: 12) {
                Image(systemName: entry.icon).frame(width: 22).foregroundStyle(.secondary)
                Text(entry.title).lineLimit(1)
                Spacer()
                Text(entry.detail).foregroundStyle(.secondary).font(.callout).lineLimit(1)
              }.frame(height: 33).contentShape(.rect)
            }.buttonStyle(HomeButtonStyle()).help(entry.hint)
            Divider()
          }
        }
      }
      .frame(maxWidth: 900).padding(.horizontal, 38).padding(.vertical, 22)
      .frame(maxWidth: .infinity)
    }
  }
}

private struct HomeButtonStyle: ButtonStyle {
  @State private var hovering = false
  func makeBody(configuration: Configuration) -> some View {
    configuration.label
      .background {
        RoundedRectangle(cornerRadius: 12).fill(Color.primary.opacity(
          configuration.isPressed ? 0.12 : hovering ? 0.06 : 0
        )).padding(-6)
      }
      .onHover { hovering = $0 }
  }
}
