import SwiftUI

@_cdecl("phaseglass_main") @MainActor public func launch(
  _ bytes: UnsafePointer<UInt8>, _ length: Int
) {
  #if DEBUG
    if CommandLine.arguments.dropFirst().first == "--hero-frames" {
      Task {
        do {
          try await renderHeroFrames()
          exit(0)
        } catch {
          FileHandle.standardError.write(Data("Hero export failed: \(error)\n".utf8))
          exit(1)
        }
      }
      dispatchMain()
    }
  #endif
  FrameBenchmark.shared.launch()
  Task.detached(priority: .userInitiated) { _ = LabCatalog.index }
  Task.detached(priority: .userInitiated) {
    _ = MetalLight.Pipelines.shared
    _ = StudyGPU.shared
  }
  NSApplication.shared.setActivationPolicy(.regular)
  if Bundle.main.bundleURL.pathExtension != "app" {
    NSApp.applicationIconImage = NSImage(data: Data(bytes: bytes, count: length))
  }
  PhaseglassApp.main()
}

struct PhaseglassApp: App {
  @StateObject private var studio = Studio()
  #if PHASEGLASS_SPARKLE
    @StateObject private var updates = AppUpdates()
  #endif
  @AppStorage("phaseglassAppearance") private var appearance = 0
  private var colorScheme: ColorScheme? {
    #if DEBUG
      if ProcessInfo.processInfo.environment["PHASEGLASS_PREVIEW_LIGHT"] == "1" { return .light }
    #endif
    return appearance == 0 ? nil : appearance == 1 ? .light : .dark
  }
  var body: some Scene {
    Window("Phaseglass", id: "main") {
      Workspace().environmentObject(studio)
        .frame(minWidth: 940, minHeight: 590)
        .preferredColorScheme(colorScheme)
        .onAppear {
          NSApp.activate(ignoringOtherApps: true)
          Task(priority: .utility) { await studio.worlds.prewarm() }
          #if DEBUG
            if CommandLine.arguments.contains("--previews") { Task { await preview(studio) } }
          #endif
          if CommandLine.arguments.contains("--benchmark-accelerator") {
            Task {
              studio.accelerator()
              try? await Task.sleep(for: .seconds(1))
              await benchmarkAccelerator(studio)
              exit(0)
            }
          }
          if CommandLine.arguments.contains("--benchmark-fps") {
            Task { await FrameBenchmark.shared.run(studio) }
          }
          if CommandLine.arguments.contains("--benchmark-drag") {
            Task { await DragBenchmark.shared.begin(studio) }
          }
        }
    }
    .windowStyle(.hiddenTitleBar)
    .defaultSize(width: 1370, height: 850)
    .commands {
      #if PHASEGLASS_SPARKLE
        CommandGroup(after: .appInfo) { updates.menu }
      #endif
      CommandGroup(replacing: .newItem) {
        Button("Command Palette…") { studio.commandPalette = true }
          .keyboardShortcut("k").disabled(studio.panel != nil || studio.worlds.gallery)
        Button("Copy Experiment Link") { studio.copyExperimentLink() }
          .keyboardShortcut("c", modifiers: [.command, .shift]).disabled(studio.atHome)
        Button("Open Link from Clipboard") { studio.pasteExperimentLink() }
        Divider()
        Button("Home") { studio.showHome() }.keyboardShortcut("1")
        Button(studio.inWorlds ? "Back to Lab" : "Simulations…") {
          studio.monitor.pause(studio)
          studio.inWorlds.toggle()
        }.keyboardShortcut("l")
        Button("Find Experiment…") {
          studio.presenting = false
          studio.searching = true
        }.keyboardShortcut("f")
        Button("New Bench") {
          studio.inWorlds = false
          studio.clear()
        }.keyboardShortcut("n")
        Button("Projects…") {
          studio.inWorlds = false
          studio.projects()
        }.keyboardShortcut("j")
        if !studio.inWorlds {
          Button("Open…") { studio.chooseFile() }.keyboardShortcut("o")
          Button("Save As…") { studio.save() }.keyboardShortcut("s").disabled(studio.atHome)
          Divider()
          Button("Systems…") {
            studio.atHome = false
            studio.monitor.pause(studio)
            studio.panel = .network
          }.keyboardShortcut("g")
          Button("Time Machine…") {
            studio.monitor.pause(studio)
            studio.panel = .timeline
          }.keyboardShortcut("k", modifiers: [.command, .shift]).disabled(studio.atHome || studio.study == nil)
          Button("Explore Parameters…") { studio.explore() }.keyboardShortcut("e").disabled(
            studio.atHome || studio.study == nil)
        } else {
          Button("Open Simulation…") { studio.worlds.open() }.keyboardShortcut("o")
          Button("Save Simulation As…") { studio.worlds.save() }.keyboardShortcut("s")
        }
      }
      CommandGroup(replacing: .undoRedo) {
        if !studio.inWorlds && !studio.atHome {
          Button("Undo") { studio.undo() }.keyboardShortcut("z").disabled(studio.past.isEmpty)
          Button("Redo") { studio.redo() }.keyboardShortcut("z", modifiers: [.command, .shift])
            .disabled(studio.future.isEmpty)
        }
      }
      CommandMenu("Lab") {
        LabActions(s: studio, tools: studio.tools).disabled(studio.atHome)
      }
      CommandGroup(after: .toolbar) {
        Picker("Appearance", selection: $appearance) {
          Text("System").tag(0)
          Text("Light").tag(1)
          Text("Dark").tag(2)
        }
        Button(
          studio.presenting
            ? "Exit Presentation" : (studio.inWorlds ? "Present Simulation" : "Present Study")
        ) {
          studio.presenting.toggle()
        }.keyboardShortcut("p", modifiers: [.command, .shift]).disabled(
          studio.atHome || (!studio.inWorlds && studio.study == nil))
        if studio.inWorlds {
          Button("Play or Pause") { studio.worlds.running.toggle() }.keyboardShortcut(
            .space, modifiers: [])
        }
        Button("Switch Rendering Mode") { studio.technical.toggle() }.keyboardShortcut(
          "t", modifiers: [.command, .shift])
        if !studio.inWorlds && !studio.atHome {
          Button("Zoom In") { studio.changeZoom(1.2) }.keyboardShortcut("+")
          Button("Zoom Out") { studio.changeZoom(1 / 1.2) }.keyboardShortcut("-")
          Button("Fit Bench") { studio.fit() }.keyboardShortcut("0")
        }
      }
    }
  }
}

private struct NewBenchButton: View {
  let action: () -> Void
  @State private var hovering = false

  var body: some View {
    Button(action: action) {
      HStack(spacing: 9) {
        Image(systemName: "plus.circle").font(.title3)
        Text("New Bench").fontWeight(.medium).lineLimit(1)
        Spacer(minLength: 0)
      }
      .padding(.horizontal, 5)
      .frame(height: 34)
      .background(
        hovering ? AnyShapeStyle(.quaternary) : AnyShapeStyle(.clear), in: .rect(cornerRadius: 9)
      )
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
    .onHover { hovering = $0 }
    .help("Create an empty optical bench (⌘N)")
    .padding(.horizontal, 9)
    .padding(.vertical, 8)
  }
}

extension Notification.Name {
  static let phaseglassPreviewSidebar = Notification.Name("phaseglassPreviewSidebar")
}
private struct Workspace: View {
  @EnvironmentObject var s: Studio
  @AppStorage("phaseglassAppearance") private var appearance = 0
  @Environment(\.colorScheme) private var scheme
  @State private var showBudget = false
  // An empty bench and an unmounted bench are distinct.
  private enum MountedBench: Equatable { case bench(Int?) }
  @State private var mounted: MountedBench?
  @State private var libraryReady = false
  @State private var previousColumns: NavigationSplitViewVisibility = .all
  @State private var hadInspector = true
  @State private var columns: NavigationSplitViewVisibility =
    CommandLine.arguments.contains("--layout") ? .detailOnly : .all
  var body: some View {
    let _ = FrameBenchmark.shared.mark("workspace update")
    NavigationSplitView(columnVisibility: $columns) {
      VStack(spacing: 0) {
        if libraryReady {
          LabBrowser(s: s, query: s.query, labKey: s.labKey, home: s.atHome, live: s.inWorlds,
            presenting: s.presenting, searching: s.searching)
        } else { Color.clear }
        if !s.atHome {
          Divider().padding(.horizontal, 12)
          if s.inWorlds {
            HStack {
              Button("Back to Lab", systemImage: "chevron.left") { s.inWorlds = false }
                .help("Back to Lab (⌘L)")
              Spacer()
              Button("Gallery", systemImage: "square.grid.2x2") { s.worlds.gallery = true }
            }.buttonStyle(.plain).padding(14)
          } else {
            HStack(spacing: 0) {
              NewBenchButton { s.clear() }
              Button("Simulations", systemImage: "cube.transparent") {
                s.monitor.pause(s)
                s.inWorlds = true
              }.labelStyle(.iconOnly).buttonStyle(.plain).help("Simulations (⌘L)").padding(.trailing, 6)
              Button("Systems", systemImage: "point.3.connected.trianglepath.dotted") {
                s.monitor.pause(s)
                s.panel = .network
              }.labelStyle(.iconOnly).buttonStyle(.plain).help("Systems (⌘G)").padding(.trailing, 6)
              Button("Projects", systemImage: "folder") { s.projects() }.labelStyle(.iconOnly)
                .buttonStyle(.plain)
                .help("Projects (⌘J)").padding(.trailing, 15)
            }
          }
        }
      }
      .onChange(of: s.atHome || mounted != nil || s.isWave || s.study != nil || s.inWorlds, initial: true) {
        _, ready in
        // Keep the list mounted across switches so filters and scroll position survive.
        if ready && !libraryReady { libraryReady = true }
      }
      .navigationSplitViewColumnWidth(min: 242, ideal: 260, max: 340)
    } detail: {
      ZStack {
        if s.atHome {
          LabHome(s: s)
        } else if s.inWorlds {
          WorldWorkspace(player: s.worlds, columns: columns)
        } else if let study = s.study, let setup = s.document.setup {
          StudyPane(
            lab: study, initial: setup, monitor: s.monitor, controls: controls, tools: s.sceneTools
          )
          .padding(.top, columns == .detailOnly ? 54 : 0)
          .ignoresSafeArea(.container, edges: .top)
        } else if s.isWave {
          VStack(spacing: 0) {
            WaveBench()
            controls().frame(maxWidth: .infinity, alignment: .trailing)
              .padding(.leading, FrameRate.gutter)
              .padding([.trailing, .bottom], FrameRate.inset)
          }
        } else {
          bench
        }
      }
      .overlay(alignment: .top) {
        if !s.atHome { InstrumentStrip(tools: s.tools) }
      }
      .overlay(alignment: .bottomLeading) {
        if !s.atHome && !s.presenting {
          FrameRate()
            .environment(\.colorScheme, s.inWorlds ? .dark : scheme)
            .padding([.leading, .bottom], FrameRate.inset)
            .allowsHitTesting(false)
        }
      }
      .toolbar(removing: .sidebarToggle)
      .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
      .inspector(isPresented: Binding(
        get: { !s.atHome && s.inspector },
        set: { if !s.atHome { s.inspector = $0 } })
      ) {
        Group {
          if s.showingPhysics {
            PhysicsGuide(s: s, player: s.worlds)
          } else if s.inWorlds {
            WorldInspector(p: s.worlds)
          } else if let study = s.study, let setup = s.document.setup {
            StudyInspector(lab: study, initial: setup, monitor: s.monitor).id(study.key)
          } else if s.isWave {
            WaveInspector()
          } else if mounted == .bench(s.document.lab) {
            Inspector()
          } else {
            Color.clear
          }
        }.ignoresSafeArea(.container, edges: .top)
          .inspectorColumnWidth(min: 260, ideal: 284, max: 390)
      }

    }
    .transaction(value: s.inWorlds) { transaction in
      transaction.animation = nil
      transaction.disablesAnimations = true
    }
    .sheet(isPresented: $s.commandPalette, onDismiss: {
      let command = s.pendingCommand
      s.pendingCommand = nil
      command?()
    }) { CommandPalette(s: s) }
    .sheet(item: $s.panel) { panel in
      switch panel {
      case .network: NetworkEditor(net: s.network).environmentObject(s)
      case .timeline: SequenceEditor(studio: s.timeline).environmentObject(s)
      case .projects: ProjectsSheet(library: s.library).environmentObject(s)
      case .explore(let record): ExplorerSheet(record).environmentObject(s)
      }
    }
    .onChange(of: s.atHome) { _, home in
      if home { columns = .all }
    }
    .onChange(of: s.inWorlds) { _, _ in
      if s.presenting { s.presenting = false }
      if columns != .all { columns = .all }
    }
    .onReceive(NotificationCenter.default.publisher(for: .phaseglassPreviewSidebar)) { _ in
      if CommandLine.arguments.contains("--layout") { columns = .detailOnly }
    }
    .onChange(of: s.searching) { _, on in if on { columns = .all } }
    .onChange(of: s.presenting) { _, active in
      if active {
        previousColumns = columns
        hadInspector = s.inspector
        columns = .detailOnly
        s.inspector = false
      } else {
        columns = s.searching ? .all : previousColumns
        s.inspector = hadInspector || s.showingPhysics
      }
    }
    .onExitCommand {
      if s.tools.active != nil { s.tools.active = nil } else if s.presenting { s.presenting = false } else if !s.inWorlds && !s.atHome { s.select(nil) }
    }
    .onOpenURL {
      if $0.isFileURL {
        s.inWorlds = false
        s.open($0)
      } else {
        s.openLink($0)
      }
    }
    .onDeleteCommand { if !s.inWorlds && !s.atHome { s.delete() } }
    .alert(
      "Phaseglass",
      isPresented: Binding(get: { s.errorMessage != nil }, set: { _ in s.errorMessage = nil })
    ) {
      Button("OK") { s.errorMessage = nil }
    } message: {
      Text(s.errorMessage ?? "")
    }
  }
  var options: some View {
    Menu {
      LabActions(s: s, tools: s.tools)
      Divider()
      if !s.isWave && s.study == nil {
        Toggle("Fresnel Reflections", isOn: $s.reflections)
        Toggle("Component Labels", isOn: $s.labels)
        Divider()
      }
      Picker("Appearance", selection: $appearance) {
        Text("System").tag(0)
        Text("Light").tag(1)
        Text("Dark").tag(2)
      }
      Divider()
      Button("Open…", systemImage: "folder") { s.chooseFile() }
      Button("Save As…", systemImage: "square.and.arrow.down") { s.save() }
      Button("Systems…", systemImage: "point.3.connected.trianglepath.dotted") {
        s.monitor.pause(s)
        s.panel = .network
      }
      Button("Projects…", systemImage: "folder.badge.gearshape") { s.projects() }
      Button("Undo", systemImage: "arrow.uturn.backward") { s.undo() }.disabled(s.past.isEmpty)
      Button("Redo", systemImage: "arrow.uturn.forward") { s.redo() }.disabled(s.future.isEmpty)
    } label: {
      Label("View options", systemImage: "slider.horizontal.3")
    }
    .help("View options")
  }
  func controls(compact: Bool = false) -> some View {
    HStack(spacing: 14) {
      if !s.isWave && s.study == nil {
        Menu {
          ForEach(Kind.allCases.filter { $0 != .doubleSlit }, id: \.self) { kind in
            Button(kind.title, systemImage: kind.symbol) { s.measurements.active = nil; s.placing = kind }
          }
        } label: {
          Label("Add component", systemImage: "plus")
        }
        .help("Add a component")
      }
      if s.study != nil {
        Button("Explore parameters", systemImage: "square.grid.3x3") { s.explore() }.help(
          "Parameter map and tolerance trials (⌘E)")
      }
      Button("Reset", systemImage: "arrow.counterclockwise") { s.reset() }.help(
        "Restore the original setup")
      Menu {
        Picker("Rendering", selection: $s.technical) {
          Label("Luminous", systemImage: "sparkles").tag(false)
          Label("Technical", systemImage: "grid").tag(true)
        }.pickerStyle(.inline)
      } label: {
        if compact {
          Image(systemName: s.technical ? "grid" : "sparkles")
        } else {
          HStack(spacing: 4) {
            Text(s.technical ? "Technical" : "Luminous").font(.callout)
            Image(systemName: "chevron.down").font(.caption2.weight(.semibold)).foregroundStyle(
              .secondary)
          }
        }
      }.accessibilityLabel("Rendering mode").accessibilityValue(
        s.technical ? "Technical" : "Luminous"
      )
      .help("Rendering mode (⇧⌘T)")
      options
      Button("Inspector", systemImage: "sidebar.right") { s.inspector.toggle() }.help(
        "Toggle inspector")
    }
    .buttonStyle(.plain).menuStyle(.borderlessButton).menuIndicator(.hidden).labelStyle(.iconOnly)
    .fixedSize().padding(.horizontal, compact ? 12 : 16).frame(height: 36).glassEffect()
  }
  private var bench: some View {
    let target = MountedBench.bench(s.document.lab)
    return OpticalCanvas(
      studio: s,
      onReady: mounted == target
        ? nil
        : {
          if !s.inWorlds && s.study == nil && !s.isWave && target == .bench(s.document.lab) {
            mounted = target
          }
        }
    )
    .background { BenchIllumination() }
    .overlay { MeasurementLayer(tools: s.measurements, bench: true) }
    .overlay(alignment: .bottom) {
      PulseStatus(studio: s).padding(.bottom, 78).allowsHitTesting(false)
    }
    .overlay(alignment: .topLeading) {
      VStack(alignment: .leading, spacing: 4) {
        if columns == .detailOnly || s.document.file != nil { Text(s.title).font(.headline) }
        Text(s.report.issue ?? s.hint)
          .font(.callout).foregroundStyle(s.report.issue == nil ? Color.secondary : Color.primary)
          .fixedSize(horizontal: false, vertical: true)
      }.padding(.leading, columns == .detailOnly ? 158 : 22).padding(.top, 20)
        .allowsHitTesting(false)
    }
    .overlay(alignment: .bottom) {
      if mounted != nil {
        GeometryReader { area in
          let compact = area.size.width < 540
          HStack(spacing: 0) {
            Button {
              showBudget.toggle()
            } label: {
              if compact {
                Image(systemName: "chart.bar").frame(width: 24, height: 28)
              } else {
                HStack(spacing: 12) {
                  Divider().frame(height: 12)
                  SegmentCount(studio: s)
                }.font(.caption.monospacedDigit()).frame(height: 28)
              }
            }
            .fixedSize().buttonStyle(.plain)
            .help("Power balance").accessibilityLabel("Power balance")
            .popover(isPresented: $showBudget) { budget }
            Spacer(minLength: 8)
            controls(compact: area.size.width < 370)
            Spacer(minLength: 8)
            ZoomControls(s: s, compact: compact).fixedSize()
          }.frame(width: area.size.width, height: area.size.height)
        }
        .frame(height: 36)
        .padding(.leading, FrameRate.gutter)
        .padding([.trailing, .bottom], FrameRate.inset)
      }
    }
    .ignoresSafeArea(.container, edges: .top)
    // A recreated canvas needs its own first draw, even when returning to the
    // same bench. Defer the inspector and transport until that draw completes.
    .onDisappear { mounted = nil }
  }
  var budget: some View {
    VStack(alignment: .leading, spacing: 9) {
      Text("Power balance").font(.headline)
      SegmentCount(studio: s).font(.callout).foregroundStyle(.secondary)
      LabeledContent("Emitted", value: watts(s.report.emitted))
      LabeledContent("Detected", value: watts(s.report.detected))
      LabeledContent("Escaped", value: watts(s.report.escaped))
      LabeledContent("Blocked", value: watts(s.report.blocked))
      LabeledContent("Trace limits", value: watts(s.report.unresolved))
      Divider()
      Toggle("Fresnel reflections", isOn: $s.reflections)
      Text("Reflected power is included even when hidden.").font(.caption).foregroundStyle(
        .secondary)
    }.monospacedDigit().padding().frame(width: 250)
  }
}

private struct ZoomControls: View {
  let s: Studio
  let compact: Bool
  @State private var value = 1.0
  var body: some View {
    Group {
      if compact {
        Menu {
          Button("Zoom In", systemImage: "plus.magnifyingglass") { s.changeZoom(1.2) }
          Button("Zoom Out", systemImage: "minus.magnifyingglass") { s.changeZoom(0.8) }
          Button("Fit Bench", systemImage: "arrow.up.left.and.arrow.down.right") { s.fit() }
        } label: {
          Text(value.formatted(.percent.precision(.fractionLength(0)))).monospacedDigit()
        }.menuStyle(.borderlessButton).help("Zoom and fit bench")
      } else {
        HStack(spacing: 14) {
          Button("Zoom out", systemImage: "minus") { s.changeZoom(0.8) }
          Button(value.formatted(.percent.precision(.fractionLength(0)))) { s.fit() }.monospacedDigit()
            .help("Fit bench")
          Button("Zoom in", systemImage: "plus") { s.changeZoom(1.25) }
          Divider().frame(height: 15)
          Button("Fit", systemImage: "arrow.up.left.and.arrow.down.right") { s.fit() }
        }.buttonStyle(.plain).labelStyle(.iconOnly)
      }
    }.padding(.horizontal, compact ? 12 : 15).frame(height: 36)
      .glassEffect()
      .onAppear { value = s.zoom }
      .onReceive(s.zoomChanged) { value = $0 }
  }
}
