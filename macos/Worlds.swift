import SwiftUI

private final class DragSample { var point: [Double]? }

struct SimulationBrowser: View {
  @EnvironmentObject var studio: Studio
  @ObservedObject var player: WorldPlayer
  @State private var query = ""
  @AppStorage("worldStars") private var pins = ""
  private var sections: [(title: String, items: [WorldLab])] {
    let saved = Set(favorites)
    var order = ["Favorites"]
    var groups = [String: [WorldLab]]()
    for lab in player.labs {
      if !query.isEmpty
        && !(lab.name + " " + lab.group + " " + lab.hint).localizedCaseInsensitiveContains(query)
      {
        continue
      }
      let group = saved.contains(lab.id) ? "Favorites" : lab.group
      if groups[group] == nil && group != "Favorites" { order.append(group) }
      groups[group, default: []].append(lab)
    }
    return order.compactMap { title in groups[title].map { (title, $0) } }
  }
  private var favorites: [String] { pins.components(separatedBy: "|") }
  private func pinned(_ l: WorldLab) -> Bool { favorites.contains(l.id) }
  private func toggle(_ l: WorldLab) {
    var items = favorites.filter { !$0.isEmpty && $0 != l.id }
    if !pinned(l) { items.append(l.id) }
    pins = items.joined(separator: "|")
  }
  var body: some View {
    VStack(spacing: 6) {
      VStack(alignment: .leading) {
        HStack {
          Button("Lab", systemImage: "chevron.left") { studio.inWorlds = false }
          Spacer()
          Button("Gallery", systemImage: "square.grid.2x2") { player.gallery = true }
        }.buttonStyle(.plain)
        TextField("Search simulations", text: $query).textFieldStyle(.roundedBorder)
      }.padding(.horizontal, 14).padding(.top, 6)
      // Keep native list construction out of the first layout transaction.
      if player.controlsReady {
        ScrollViewReader { proxy in
          List(
            selection: Binding<String?>(
              get: { player.lab.id },
              set: { id in
                if let l = player.labs.first(where: { $0.id == id }) { player.select(l) }
              })
          ) {
            ForEach(sections, id: \.title) { section in
              Section(section.title) {
                ForEach(section.items) { l in
                  Text(l.name).tag(l.id)
                }
              }
            }
          }.listStyle(.sidebar)
            .contextMenu(forSelectionType: String.self) { selection in
              if let key = selection.first, let lab = player.labs.first(where: { $0.id == key }) {
                Button(pinned(lab) ? "Unfavorite" : "Favorite") { toggle(lab) }
              }
            }
            .clipped().onChange(of: player.lab.id) { _, id in proxy.scrollTo(id) }
        }
      } else {
        Spacer(minLength: 0)
      }
    }
    .navigationSplitViewColumnWidth(min: 190, ideal: 214, max: 300)
  }
}

struct WorldWorkspace: View {
  @EnvironmentObject var studio: Studio
  @ObservedObject var player: WorldPlayer

  @State private var previous = DragSample()
  @State private var origin: CGPoint?
  @State private var cursor: CGPoint?
  @State private var zoom: Double?
  @State private var cameraOpen = false
  let columns: NavigationSplitViewVisibility
  @AppStorage("worldStars") private var pins = ""
  private var favorites: [String] { pins.components(separatedBy: "|") }
  private func pinned(_ l: WorldLab) -> Bool { favorites.contains(l.id) }
  private func toggle(_ l: WorldLab) {
    var items = favorites.filter { !$0.isEmpty && $0 != l.id }
    if !pinned(l) { items.append(l.id) }
    pins = items.joined(separator: "|")
  }
  @AppStorage("phaseglassAmbient") private var ambient = true
  var body: some View {
    canvas.overlay {
      if !studio.presenting && player.controlsReady {
        VStack(spacing: 0) {
          header
          Spacer(minLength: 0)
          HStack(spacing: 10) {
            SimulationStatus(player: player, monitor: player.monitor)
            if !player.running { Text("Paused") }
          }.font(.caption).foregroundStyle(.secondary).padding(.horizontal, 18)
          // Keep transport centered until it would reach the status readout.
          HStack(spacing: 0) {
            Color.clear.frame(width: FrameRate.gutter)
            controls.fixedSize()
            Color.clear.frame(minWidth: 12, maxWidth: FrameRate.gutter)
          }
          .frame(height: 44).padding(.top, 9).padding(.bottom, FrameRate.inset - 4)
        }
      }
    }
    .ignoresSafeArea(.container, edges: .top)
    .background(Color.black).foregroundStyle(.white).environment(\.colorScheme, .dark)
    .sheet(isPresented: $player.gallery) { WorldGallery(player: player) }
    .onChange(of: studio.technical, initial: true) { player.technical = studio.technical }
    .task { await player.play() }
    .alert(
      "Simulation",
      isPresented: Binding(get: { player.error != nil }, set: { if !$0 { player.error = nil } })
    ) {
      Button("OK") { player.error = nil }
    } message: {
      Text(player.error ?? "")
    }
  }
  private var header: some View {
    HStack(spacing: 10) {
      Text(player.lab.name).font(.headline).lineLimit(1).truncationMode(.tail)
      Spacer(minLength: 0)
      HStack(spacing: 12) {
        Picker("Rendering", selection: $studio.technical) {
          Text("Luminous").tag(false)
          Text("Technical").tag(true)
        }.labelsHidden().fixedSize().help("Rendering mode (⇧⌘T)")
        Divider().frame(height: 14)
        Button("Present", systemImage: "arrow.up.left.and.arrow.down.right") {
          studio.presenting = true
        }.help("Present simulation (⇧⌘P). Escape to return.")
        Menu {
          Button(pinned(player.lab) ? "Remove Favorite" : "Add Favorite", systemImage: "star") {
            toggle(player.lab)
          }
          Divider()
          Toggle("Ambient surround", isOn: $ambient).disabled(studio.technical)
          if player.lab.group != "Relativity" {
            Toggle("Adaptive sampling", isOn: $player.adaptive)
          }
          Divider()
          Button("Open Simulation…") { player.open() }
          Button("Save Simulation As…") { player.save() }
          Button("Export PNG…") { player.export(studio.technical) }
        } label: {
          Label("Simulation options", systemImage: "ellipsis.circle")
        }.menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
        Button("Inspector", systemImage: "sidebar.right") { studio.inspector.toggle() }
          .help("Toggle inspector")
      }.buttonStyle(.plain).labelStyle(.iconOnly).fixedSize().padding(.horizontal, 14)
        .frame(height: 36).glassEffect()
    }
    .padding(.leading, columns == .detailOnly ? 158 : 18)
    .padding(.trailing, 14).frame(height: 54)
  }
  private var canvas: some View {
    GeometryReader { proxy in
      let bounds = proxy.size
      // The interaction surface and Metal use the same inscribed rectangle.
      // Surround pixels never count as brush input or get exported.
      let reserve: CGFloat = studio.presenting ? 0 : 164
      let height = max(1, min(bounds.width / 2, bounds.height - reserve))
      let size = CGSize(width: 2 * height, height: height)
      let viewport = SIMD2<Float>(Float(bounds.width / size.width), Float(bounds.height / height))
      ZStack {
        if let fallback = player.picture?.fallback {
          Image(decorative: fallback, scale: 1).resizable().frame(width: size.width, height: height)
        } else {
          StudySurface(
            picture: player.displayPicture(), monitor: player.monitor,
            style: studio.technical ? .technical : Grade(),
            viewport: viewport, ambient: ambient && !studio.technical
          )
          .allowsHitTesting(false)
        }
        interaction(size)
      }.frame(width: bounds.width, height: bounds.height)
    }
  }
  private func interaction(_ size: CGSize) -> some View {
    ZStack {
      Color.clear
      if let cursor, let origin, player.tool == "Launch" {
        Path { path in
          path.move(to: origin)
          path.addLine(to: cursor)
        }.stroke(.white, style: StrokeStyle(lineWidth: 1, dash: [5, 3]))
      } else if let cursor,
        !["Orbit", "Pan", "Move", "Launch", "Section", "Source"].contains(player.tool)
      {
        Circle().stroke(.white.opacity(0.65), lineWidth: 1).frame(
          width: max(size.height, size.width / 2) * player.radius * player.config.camera[2]
        ).position(cursor)
      }
    }.frame(width: size.width, height: size.height).clipped().contentShape(Rectangle())
      .onContinuousHover { phase in
        guard !["Orbit", "Pan", "Move", "Launch", "Section", "Source"].contains(player.tool)
        else { return }
        if case .active(let p) = phase { cursor = p } else { cursor = nil }
      }
      .gesture(
        DragGesture(minimumDistance: 0).onChanged { d in
          let point = location(d.location, size)
          if player.tool == "Launch" { origin = d.startLocation }
          if previous.point == nil && player.tool == "Move" { player.pick(point) }
          player.drag(previous.point ?? point, point)
          previous.point = point
        }.onEnded { d in
          if player.tool == "Launch" {
            player.drag(
              location(d.startLocation, size), location(d.location, size), release: true)
          }
          previous.point = nil
          origin = nil
        }
      )
      .simultaneousGesture(
        MagnifyGesture().onChanged { d in
          let z = zoom ?? player.config.camera[2]
          zoom = z
          player.adjusting = true
          player.config.camera[2] = min(8, max(0.25, z * d.magnification))
        }.onEnded { _ in
          zoom = nil
          player.adjusting = false
        })
  }
  private func location(_ pt: CGPoint, _ size: CGSize) -> [Double] {
    let halfHeight = max(1, size.height / 2, size.width / 4)
    return [
      min(2, max(-2, (pt.x - size.width / 2) / halfHeight)),
      min(1, max(-1, (pt.y - size.height / 2) / halfHeight)),
    ]
  }
  private var controls: some View {
    HStack(spacing: 4) {
      Button("Restart", systemImage: "arrow.counterclockwise") { player.reset() }
        .help("Restart with current settings")
      Button("Rewind", systemImage: "backward.frame") { player.rewind() }
        .help("Back one frame").contextMenu {
          Button("Back ten frames") { player.rewind(10) }
          Button("Earliest retained state") { player.rewind(64) }
        }.disabled((player.frame?.history ?? 0) == 0)
      Button {
        player.running.toggle()
      } label: {
        Image(systemName: player.running ? "pause.fill" : "play.fill")
          .font(.body.bold()).frame(width: 32, height: 32)
          .background(.white.opacity(0.15), in: Circle())
      }.help(player.running ? "Pause (Space)" : "Play (Space)")
        .accessibilityLabel(player.running ? "Pause" : "Play")
      Button("Step", systemImage: "forward.frame") { player.step() }.help("Advance one frame")
      Menu {
        Picker("Steps per frame", selection: $player.speed) {
          ForEach([1, 2, 4], id: \.self) { Text("\($0)×") }
        }
      } label: {
        Text("\(player.speed)×").monospacedDigit()
      }
      .help("Steps per frame").fixedSize()
      Divider().frame(height: 16).padding(.horizontal, 6)
      Menu {
        Picker("Tool", selection: $player.tool) {
          ForEach(player.lab.tools, id: \.self) { Text($0) }
        }
      } label: {
        HStack(spacing: 5) {
          Text(player.tool).lineLimit(1)
          Image(systemName: "chevron.up.chevron.down").font(.caption2)
        }
      }.fixedSize().help("Interaction tool")
      Button("Camera", systemImage: "camera") { cameraOpen.toggle() }
        .popover(isPresented: $cameraOpen) { camera }.help("Camera and zoom")
    }.buttonStyle(TransportButtonStyle()).menuStyle(.borderlessButton)
      .menuIndicator(.hidden).labelStyle(.iconOnly)
      .padding(.horizontal, 10).frame(height: 44).glassEffect()
  }
  private var camera: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text("Camera").font(.headline)
      Slider(value: $player.config.camera[2], in: 0.25...8) { Text("Zoom") }
      if player.lab.tools.contains("Orbit") {
        Toggle("Orbit", isOn: $player.orbit).onChange(of: player.orbit) {
          if player.orbit { player.flying = false }
        }
      }
      HStack {
        Button("Add key") { player.keys.append(player.config.camera) }.disabled(
          player.keys.count >= 1000)
        Button("Fly · \(player.keys.count)") { player.fly() }.disabled(player.keys.count < 2)
        Button("Clear") {
          player.flying = false
          player.keys = []
        }
      }
      Button("Fit scene") {
        player.config.camera = player.lab.preset.camera
        player.flying = false
        player.orbit = false
      }
    }.padding(18).frame(width: 270)
  }
}

private struct TransportButtonStyle: ButtonStyle {
  func makeBody(configuration: Configuration) -> some View {
    configuration.label.frame(minWidth: 27, minHeight: 32).contentShape(Rectangle())
      .opacity(configuration.isPressed ? 0.5 : 1)
  }
}

private struct SimulationStatus: View {
  let player: WorldPlayer
  @ObservedObject var monitor: StudyMonitor
  var body: some View {
    Text(player.frame?.note ?? "Preparing…").lineLimit(1)
    Text("t \(player.frame?.tick ?? 0)").monospacedDigit()
  }
}

// Mount the controls after the first surface update. In particular, creating
// all the element sliders should never hold up the first visible photons.
struct WorldInspector: View {
  @ObservedObject var p: WorldPlayer
  @State private var ready: String?
  var body: some View {
    Group {
      if p.controlsReady && ready == p.lab.id {
        SimulationParameters(p: p)
      } else {
        Text(p.lab.hint).font(.callout).padding(.horizontal, 16).padding(.vertical, 12)
          .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
      }
    }.task(id: p.lab.id) {
      let id = p.lab.id
      while p.frame == nil && p.error == nil && !Task.isCancelled {
        try? await Task.sleep(for: .milliseconds(12))
      }
      if !Task.isCancelled && id == p.lab.id { ready = id }
    }
  }
}

private struct SimulationParameters: View {
  @EnvironmentObject var studio: Studio
  @ObservedObject var p: WorldPlayer
  @ObservedObject private var monitor: StudyMonitor
  init(p: WorldPlayer) {
    self.p = p
    self.monitor = p.monitor
  }
  var body: some View {
    ScrollView {
      LazyVStack(alignment: .leading, spacing: 14) {
        Section {
          Text(p.lab.hint).font(.callout)
          if p.lab.id.hasPrefix("fel-"), let line = studio.document.setup?.line {
            Button("Use current accelerator") {
              let a = line.values
              p.config.accelerator = line
              p.config.values.replaceSubrange(
                0..<5, with: [a[1][0], a[1][1], a[2][0], a[5][0], a[5][2]])
            }
          }
          if p.lab.modes.count > 1 {
            Picker("Display", selection: $p.config.mode) {
              ForEach(Array(p.lab.modes.enumerated()), id: \.offset) { i, mode in Text(mode).tag(i)
              }
            }
          }
          if p.lab.tools.contains("Launch") { Toggle("Follow newest body", isOn: $p.config.follow) }
          if p.lab.tools.contains("Launch") || p.lab.id == "qm-atom"
            || (p.lab.kinds.contains("Lens") && p.config.mode != 0)
          {
            dial("Cut plane", $p.config.camera[5], -1...1)
          }
        }
        if !["Orbit", "Move", "Pan", "Section", "Source"].contains(p.tool) {
          Section(p.tool) {
            dial(p.tool == "Launch" ? "Mass" : "Radius", $p.radius, 0.015...0.5)
            dial(p.tool == "Launch" ? "Speed scale" : "Strength", $p.strength, -3...3)
          }
        }
        Section("Parameters") {
          ForEach(Array(p.lab.controls.enumerated()), id: \.offset) { i, a in
            dial(a.name, value(i), a.min...a.max, a.step)
          }
          Button("Restore preset") { p.select(p.lab) }
        }
        if p.lab.kinds.contains("Jet") { links }
        if !p.lab.kinds.isEmpty {
          objects
          material
        }
        Section("Model") { Text(p.lab.model).font(.caption).foregroundStyle(.secondary) }
      }.padding(.horizontal, 16).padding(.vertical, 12)
    }.id(p.lab.id)
  }
  private func value(_ i: Int) -> Binding<Double> {
    Binding(
      get: { p.config.values.indices.contains(i) ? p.config.values[i] : 0 },
      set: {
        if p.config.values.indices.contains(i) {
          if (p.lab.id.hasPrefix("pulse-") && i == 6) || (p.lab.id.hasPrefix("wave-") && i == 0)
            || (p.lab.id.hasPrefix("fel-") && i == 5)
          {
            p.running = false
          }
          p.config.values[i] = $0
        }
      })
  }
  private func dial(
    _ title: String, _ value: Binding<Double>, _ range: ClosedRange<Double>, _ step: Double = 0.01
  ) -> some View {
    VStack(spacing: 2) {
      HStack {
        Text(title)
        Spacer()
        Text(value.wrappedValue.formatted(.number.precision(.fractionLength(0...3))))
          .foregroundStyle(.secondary).monospacedDigit()
      }
      // Asking NSSlider for discrete ticks scales layout cost with the
      // number of steps. Snap edits without creating thousands of marks.
      Slider(
        value: Binding(
          get: { value.wrappedValue },
          set: { x in
            let snapped = range.lowerBound + step * ((x - range.lowerBound) / step).rounded()
            value.wrappedValue = min(range.upperBound, max(range.lowerBound, snapped))
          }), in: range, onEditingChanged: { p.adjusting = $0 }
      ).labelsHidden().controlSize(.small).accessibilityLabel(title)
    }
  }
  @State private var driver = 0
  @State private var target = 0
  private let inputs = ["Temperature", "Density", "Charge", "Magnetic", "Light"]
  private let outputs = ["Index", "Heating", "Lorentz force", "Gradient force", "Buoyancy"]
  private var links: some View {
    Section("Field links") {
      ForEach(Array(p.config.links.enumerated()), id: \.offset) { i, pair in
        HStack {
          Text(inputs[pair[0]] + " → " + outputs[pair[1]]).font(.callout)
          Spacer()
          Button("Remove", systemImage: "minus.circle") {
            if p.config.links.indices.contains(i) { p.config.links.remove(at: i) }
          }.labelStyle(.iconOnly).buttonStyle(.plain)
        }
      }
      DisclosureGroup("Connect fields") {
        Picker("From", selection: $driver) {
          ForEach(inputs.indices, id: \.self) { Text(inputs[$0]) }
        }
        Picker("To", selection: $target) {
          ForEach(outputs.indices, id: \.self) { Text(outputs[$0]) }
        }
        Button("Connect") { p.config.links.append([driver, target]) }.disabled(
          p.config.links.count >= 8 || p.config.links.contains([driver, target]))
      }
    }
  }
  @AppStorage("worldMaterial") private var sample = Data()
  private var material: some View {
    Section("Material") {
      DisclosureGroup("Properties") {
        dial("Index at 550 nm", $p.config.material[0], 1...3)
        dial("Dispersion", $p.config.material[1], 0...1)
        dial("Thermal diffusion", $p.config.material[2], 0...0.2, 0.001)
        dial("Charge relaxation", $p.config.material[3], 0...0.2, 0.001)
        dial("Mass density", $p.config.material[4], 0.1...10)
        dial("Heat capacity", $p.config.material[5], 0.1...10)
        HStack {
          Button("Store") { sample = (try? JSONEncoder().encode(p.config.material)) ?? Data() }
          Button("Apply") {
            if let m = try? JSONDecoder().decode([Double].self, from: sample), m.count == 6 {
              p.config.material = m
            }
          }.disabled(sample.isEmpty)
        }
      }
    }
  }
  @AppStorage("worldGeometry") private var geometry = Data()
  private var reusable: [WorldObject]? {
    guard let stored = try? JSONDecoder().decode([WorldObject].self, from: geometry),
      stored.count + p.config.objects.count <= 32,
      stored.allSatisfy({ p.lab.kinds.contains($0.kind) && $0.pos.count == 3 })
    else { return nil }
    return stored
  }
  private var objects: some View {
    Section("Elements") {
      HStack {
        if p.config.objects.isEmpty {
          Text("Add an element").foregroundStyle(.secondary)
          Spacer()
        } else {
          Picker("Element", selection: $p.selected) {
            ForEach(Array(p.config.objects.enumerated()), id: \.offset) { i, item in
              Text("\(i+1) · " + item.kind).tag(i)
            }
          }.labelsHidden()
        }
        Menu {
          ForEach(p.lab.kinds, id: \.self) { k in
            Button(k) {
              p.config.objects.append(WorldObject(kind: k))
              p.selected = p.config.objects.count - 1
              p.tool = "Move"
              if p.lab.id == "gas-blank" { p.running = true }
            }
          }
          Divider()
          Button("Store layout") {
            geometry = (try? JSONEncoder().encode(p.config.objects)) ?? Data()
          }.disabled(p.config.objects.isEmpty)
          Button("Insert layout") {
            if let stored = reusable {
              p.selected = p.config.objects.count
              p.config.objects.append(contentsOf: stored)
              p.tool = "Move"
            }
          }.disabled(reusable == nil)
        } label: {
          Image(systemName: "plus")
        }.fixedSize().disabled(p.config.objects.count >= 32)
      }
      if p.config.objects.indices.contains(p.selected) {
        let obj = Binding<WorldObject>(
          get: {
            p.config.objects.indices.contains(p.selected)
              ? p.config.objects[p.selected] : WorldObject(kind: "")
          },
          set: {
            if p.config.objects.indices.contains(p.selected) { p.config.objects[p.selected] = $0 }
          })
        ForEach(0..<(p.lab.kinds.contains("Jet") ? 2 : 3), id: \.self) { i in
          dial(["X", "Y", "Z"][i], obj.pos[i], -3...3)
        }
        if !p.lab.kinds.contains("Jet") || ["Jet", "Laser"].contains(obj.wrappedValue.kind) {
          dial("Yaw", obj.yaw, -3.14...3.14)
        }
        if !p.lab.kinds.contains("Jet") { dial("Pitch", obj.pitch, -1.57...1.57) }
        dial("Radius", obj.radius, 0.02...1.5)
        if !["Screen", "Wall", "Mirror", "Stop"].contains(obj.wrappedValue.kind) {
          dial("Power", obj.power, -5...5)
        }
        Button("Remove element", role: .destructive) {
          p.config.objects.remove(at: p.selected)
          p.selected = max(0, p.selected - 1)
        }.buttonStyle(.plain).foregroundStyle(.red)
      }
    }
  }
}
