import SwiftUI

struct LabActions: View {
  let s: Studio
  @ObservedObject var tools: Measurements
  var body: some View {
    Button("Physics Guide", systemImage: "book") { s.guide() }
    Button("Copy Experiment Link", systemImage: "link") { s.copyExperimentLink() }
    Menu("Measure & Annotate", systemImage: "ruler") {
      ForEach(Instrument.allCases, id: \.self) { item in
        Button(item.rawValue, systemImage: item.symbol) { s.instrument(item) }
      }
      Toggle("Snap to Grid", isOn: $tools.snap)
      Button("Clear Marks") {
        tools.marks = []
        tools.rays = []
      }
      Button("Done") { tools.active = nil }.disabled(tools.active == nil)
    }
  }
}

struct LabCommand: Identifiable {
  let title, symbol, detail: String
  let run: @MainActor () -> Void
  var id: String { detail + ":" + title }
  var hint: String {
    guard detail == "Action" else { return detail }
    switch title {
    case "Copy Experiment Link": return "⇧⌘C"
    case "Home": return "⌘1"
    case "New Bench": return "⌘N"
    case "Find Experiment": return "⌘F"
    case "Save As…": return "⌘S"
    case "Open File…", "Open Experiment…": return "⌘O"
    case "Switch Rendering Mode": return "⇧⌘T"
    case "Toggle Presentation": return "⇧⌘P"
    case "Projects…": return "⌘J"
    case "Explore Parameters…": return "⌘E"
    case "Time Machine…": return "⇧⌘K"
    case "Undo": return "⌘Z"
    case "Redo": return "⇧⌘Z"
    default: return ""
    }
  }
}

@MainActor extension Studio {
  func instrument(_ item: Instrument) {
    placing = nil
    tools.active = item
  }

  func guide() {
    if presenting { presenting = false }
    inspector = true
    showingPhysics = true
  }

  func changeWaveMode(_ mode: WaveMode) {
    guard isWave, waveMode != mode else { return }
    waveMode = mode
    if mode != .photons { edit(1) { $0.distinguishability = mode == .paths ? 1 : 0 } }
  }

  func commands(matching text: String) -> [LabCommand] {
    let query = SearchTerms.Query(text)
    var hits = [(Int, LabCommand)]()
    func add(
      _ name: String, _ icon: String, _ keywords: String = "",
      _ run: @escaping @MainActor () -> Void
    ) {
      let alias =
        !query.text.isEmpty
        && keywords.lowercased().split(separator: " ").contains(Substring(query.text))
      if let rank = alias ? 1 : SearchTerms(name, "Action", keywords).rank(query) {
        hits.append((rank, LabCommand(title: name, symbol: icon, detail: "Action", run: run)))
      }
    }
    if !atHome {
      if showingPhysics && inspector {
        add("Show Controls", "slider.horizontal.3", "close physics guide") {
          self.showingPhysics = false
        }
      } else {
        add("Physics Guide", "book", "equations assumptions model references explain") {
          self.guide()
        }
      }
      add("Copy Experiment Link", "link", "share URL") { self.copyExperimentLink() }
      for tool in Instrument.allCases {
        let terms =
          switch tool {
          case .ruler: "measure distance length millimeters"
          case .angle: "measure angle degrees"
          case .note: "annotate label note text"
          }
        add(tool.rawValue, tool.symbol, terms) {
          self.instrument(tool)
        }
      }
      if let id = inWorlds ? worlds.lab.id : labKey {
        let key = inWorlds ? "worldStars" : "phaseglassFavorites"
        var ids = (UserDefaults.standard.string(forKey: key) ?? "").split(separator: "|").map(
          String.init)
        add(ids.contains(id) ? "Remove Favorite" : "Add Favorite", "star") {
          if ids.contains(id) { ids.removeAll { $0 == id } } else { ids.append(id) }
          UserDefaults.standard.set(ids.joined(separator: "|"), forKey: key)
        }
      }
      add(tools.snap ? "Turn Off Grid Snapping" : "Snap to Grid", "grid") {
        self.tools.snap.toggle()
      }
      if tools.active != nil {
        add("Finish Measuring", "checkmark", "done") { self.tools.active = nil }
      }
      if !tools.marks.isEmpty || !tools.rays.isEmpty {
        add("Undo Last Mark", "arrow.uturn.backward") { self.tools.undo() }
        add("Clear Marks", "trash", "annotations") {
          self.tools.marks = []
          self.tools.rays = []
        }
      }
      add("Home", "house") { self.showHome() }
      add("Save As…", "square.and.arrow.down") { self.inWorlds ? self.worlds.save() : self.save() }
      add("Toggle Inspector", "sidebar.right") {
        if self.showingPhysics {
          self.showingPhysics = false
          self.inspector = true
        } else {
          self.inspector.toggle()
        }
      }
      add("Switch Rendering Mode", "sparkles", "technical luminous") { self.technical.toggle() }
      if inWorlds || study != nil {
        add("Toggle Presentation", "arrow.up.left.and.arrow.down.right", "fullscreen") {
          self.presenting.toggle()
        }
        add("Export PNG…", "square.and.arrow.up", "save image") {
          if self.inWorlds {
            self.worlds.export(self.technical)
          } else {
            self.sceneTools.export(self.monitor, in: self)
          }
        }
      }
      if inWorlds || study != nil || isWave {
        add("Play or Pause", "playpause", "sweep") {
          if self.inWorlds { self.worlds.running.toggle() } else { self.playbackCommand.send() }
        }
      }
      if inWorlds {
        let p = worlds
        add("Restart Simulation", "arrow.counterclockwise") { p.reset() }
        add("Rewind One Frame", "backward.frame") { p.rewind() }
        add("Advance One Frame", "forward.frame") { p.step() }
        add("Toggle Ambient Surround", "rectangle.inset.filled") {
          let store = UserDefaults.standard
          let current = store.object(forKey: "phaseglassAmbient") as? Bool ?? true
          store.set(!current, forKey: "phaseglassAmbient")
        }
        add("Add Camera Key", "camera") {
          if p.keys.count < 1000 { p.keys.append(p.config.camera) }
        }
        if p.keys.count >= 2 { add("Fly Camera Path", "video") { p.fly() } }
        if !p.keys.isEmpty {
          add("Clear Camera Path", "trash") {
            p.flying = false
            p.keys.removeAll()
          }
        }
        add("Reset Camera", "camera") { p.config.camera = p.lab.preset.camera }
        for name in p.lab.tools {
          add("Tool · " + name, "hand.draw") {
            p.measurements.active = nil
            p.tool = name
          }
        }
        for (i, name) in p.lab.modes.enumerated() {
          add("View · " + name, "eye") { p.config.mode = i }
        }
      } else {
        add("Reset Experiment", "arrow.counterclockwise") { self.reset() }
        if !past.isEmpty { add("Undo", "arrow.uturn.backward") { self.undo() } }
        if !future.isEmpty { add("Redo", "arrow.uturn.forward") { self.redo() } }
        if !isWave {
          add("Zoom In", "plus.magnifyingglass") { self.changeZoom(1.2) }
          add("Zoom Out", "minus.magnifyingglass") { self.changeZoom(1 / 1.2) }
          add("Fit Canvas", "viewfinder", "reset camera") { self.fit() }
        }
        if let study {
          add("Time Machine…", "clock", "timeline recording movie") {
            self.monitor.pause(self)
            self.panel = .timeline
          }
          add("Explore Parameters…", "square.grid.3x3", "sweep tolerance") { self.explore() }
          add("Toggle Comparison", "rectangle.split.2x1", "pin reference") {
            if self.sceneTools.reference == nil {
              self.sceneTools.pin(self.monitor)
            } else {
              self.sceneTools.reference = nil
            }
          }
          if let current = document.setup {
            if current.line != nil {
              add("Toggle Follow Bunch", "location.viewfinder") {
                self.monitor.pause(self)
                self.monitor.parameter = 0
                var next = current
                next.follow = current.follow == nil ? [0.16, 315] : nil
                self.adjust(next)
              }
            }
            if catalog.outputs[current.study] != nil {
              add(current.line == nil ? "Link Accelerator" : "Use Standalone FEL", "link") {
                self.link(current.line == nil)
              }
            }
            if current.hasSection {
              add("Toggle Cross-section", "rectangle.split.1x2") {
                self.monitor.pause(self)
                var next = current
                next.section = current.section == nil ? 0.5 : nil
                if next.section != nil && next.thermal && next.mode == 2 { next.mode = 0 }
                self.adjust(next)
              }
            }
          }
          for (i, name) in study.modes.enumerated() {
            add("View · " + name, "eye") {
              guard var setup = self.document.setup else { return }
              self.monitor.pause(self)
              if (setup.thermal && i == 2) || setup.sensor != nil { setup.section = nil }
              setup.mode = i
              self.adjust(setup)
            }
          }
        } else if isWave {
          for mode in WaveMode.allCases {
            add("View · " + mode.rawValue, "eye") { self.changeWaveMode(mode) }
          }
        } else {
          for kind in Kind.allCases where kind != .doubleSlit {
            add("Add " + kind.title, kind.symbol, "component") {
              self.tools.active = nil
              self.placing = kind
            }
          }
          add("Toggle Component Labels", "tag") { self.labels.toggle() }
          add("Toggle Fresnel Reflections", "light.max") { self.reflections.toggle() }
          if document.selected != nil { add("Delete Component", "trash") { self.delete() } }
        }
      }
    } else if resumeLive != nil {
      add("Resume", "arrow.uturn.left") { self.resume() }
    }
    if atHome { add("Open Experiment…", "folder", "file") { self.chooseFile() } }
    add("Open Link from Clipboard", "link", "paste shared URL") { self.pasteExperimentLink() }
    add("Find Experiment", "magnifyingglass", "search") {
      self.presenting = false
      self.searching = true
    }
    add("New Bench", "plus") {
      self.inWorlds = false
      self.clear()
    }
    if !atHome {
      add("Open File…", "folder") { self.inWorlds ? self.worlds.open() : self.chooseFile() }
    }
    add("Simulation Gallery", "square.grid.2x2") {
      self.monitor.pause(self)
      self.inWorlds = true
      self.worlds.gallery = true
    }
    add("Systems…", "point.3.connected.trianglepath.dotted", "network") {
      self.monitor.pause(self)
      self.atHome = false
      self.inWorlds = false
      self.panel = .network
    }
    add("Projects…", "folder.badge.gearshape") {
      self.inWorlds = false
      self.projects()
    }
    for (i, name) in ["System", "Light", "Dark"].enumerated() {
      add("Appearance · " + name, "circle.lefthalf.filled") {
        UserDefaults.standard.set(i, forKey: "phaseglassAppearance")
      }
    }
    for (i, stage) in catalog.stages.enumerated() {
      add("Accelerator · " + stage.name, "point.3.connected.trianglepath.dotted", "stage") {
        if let path = LabCatalog.links.first(where: { $0.value.stage == i })?.key,
          let url = URL(string: path)
        {
          self.openLink(url)
        }
      }
    }
    for entry in experimentIndex.entries {
      guard let rank = entry.search.rank(query) else { continue }
      hits.append(
        (
          rank,
          LabCommand(title: entry.title, symbol: entry.icon, detail: entry.detail) {
            self.openExperiment(entry)
          }
        ))
    }
    return hits.sorted { $0.0 < $1.0 }.map(\.1)
  }
}

struct CommandPalette: View {
  let s: Studio
  @State private var text = ""
  @State private var selection = 0
  @FocusState private var focused: Bool
  private func run(_ command: LabCommand) {
    s.pendingCommand = command.run
    s.commandPalette = false
  }
  var body: some View {
    let results = s.commands(matching: text)
    VStack(spacing: 0) {
      HStack(spacing: 12) {
        Image(systemName: "command").foregroundStyle(.secondary)
        TextField("Find an experiment or action", text: $text).textFieldStyle(.plain)
          .focused($focused).onSubmit {
            if results.indices.contains(selection) { run(results[selection]) }
          }
          .onKeyPress(.downArrow) {
            selection = min(selection + 1, max(0, results.count - 1))
            return .handled
          }
          .onKeyPress(.upArrow) {
            selection = max(0, selection - 1)
            return .handled
          }
        Button("Close", systemImage: "xmark.circle.fill") { s.commandPalette = false }
          .buttonStyle(.plain).labelStyle(.iconOnly).foregroundStyle(.secondary)
      }.font(.title3).padding(18)
      Divider()
      ScrollViewReader { reader in
        ScrollView {
          LazyVStack(spacing: 2) {
            ForEach(results.indices, id: \.self) { i in
              let item = results[i]
              Button {
                run(item)
              } label: {
                HStack(spacing: 10) {
                  Image(systemName: item.symbol).frame(width: 22)
                  Text(item.title).lineLimit(1)
                  Spacer()
                  Text(item.hint).font(.callout).foregroundStyle(.secondary).lineLimit(1)
                  if selection == i { Image(systemName: "return").font(.caption) }
                }.padding(.horizontal, 12).frame(height: 34).contentShape(.rect)
                  .background(
                    selection == i ? Color.accentColor.opacity(0.17) : .clear,
                    in: .rect(cornerRadius: 8))
              }.buttonStyle(.plain).id(i)
            }
          }.padding(8)
        }
        .overlay { if results.isEmpty { ContentUnavailableView.search(text: text) } }
        .onChange(of: text) {
          selection = 0
          reader.scrollTo(0, anchor: .top)
        }
        .onChange(of: selection) { reader.scrollTo(selection) }
      }
      Divider()
      HStack(spacing: 12) {
        Text("\(results.count) \(results.count == 1 ? "result" : "results")")
        Spacer()
        Label("Navigate", systemImage: "arrow.up.arrow.down")
        Label("Open", systemImage: "return")
        Label("Close", systemImage: "escape")
      }.font(.caption).foregroundStyle(.secondary).padding(.horizontal, 18).frame(height: 32)
    }.frame(width: 534, height: 430)
      .onAppear { focused = true }
      .onExitCommand { s.commandPalette = false }
  }
}
