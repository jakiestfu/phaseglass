#if DEBUG
  import SwiftUI

  @MainActor func previewFeatures(_ s: Studio, _ window: NSWindow) async throws {
    func wait(_ ms: Int = 400) async { try? await Task.sleep(for: .milliseconds(ms)) }
    func capture(_ label: String) async {
      await wait()
      let visible = window.attachedSheet ?? window
      if label == "palette" { WindowCapture.view(visible.contentView!, label) }
      if label == "home" {
        WindowCapture.home(s, size: CGSize(width: 1030, height: 655), name: label)
        WindowCapture.home(s, size: CGSize(width: 624, height: 510), name: "small")
      }
      if label == "bench", let canvas = s.canvas { WindowCapture.bench(canvas) }
      print("window", visible.windowNumber, label)
      fflush(stdout)
      await wait(500)
    }
    s.atHome = true
    await capture("home")
    s.atHome = false
    await wait(450)
    let all = s.commands(matching: "")
    precondition(Set(all.map(\.id)).count == all.count)
    precondition(all.filter { $0.detail != "Action" }.count == s.experimentIndex.entries.count)
    precondition(s.commands(matching: "photon rings").first?.title == "Photon rings")
    precondition(s.commands(matching: "angle").first?.title == "Protractor")
    precondition(s.commands(matching: "note").first?.title == "Annotation")
    precondition(s.commands(matching: "share").first?.title == "Copy Experiment Link")
    let code =
      s.worlds.labs.map { Principle.sourceFile(player: $0) }
      + s.catalog.studies.map { Principle.sourceFile(study: $0) }
      + [
        Principle.sourceFile(), Principle.sourceFile(wave: true),
        Principle.sourceFile(study: s.catalog.studies.first, line: true),
      ]
    for file in Set(code) {
      precondition(FileManager.default.fileExists(atPath: file), "Missing guide source \(file)")
    }
    for (path, route) in LabCatalog.links {
      let entry = s.experimentIndex.byID[route.id]!
      var content: SharedSetup.Content
      var key = route.id
      switch entry.destination {
      case .simulation(let i):
        content = .simulation(s.worlds.labs[i].preset)
      case .lab(let i) where i == -2:
        var setup = s.catalog.accelerator
        let index = route.stage!
        setup.line?.stage = index
        key = index == 5 ? "accelerator" : "stage\(index)"
        content = .study(setup, zoom: 1, pan: .zero)
      case .lab(let i) where entry.isBench:
        let items: [Item] = try Engine.call("open", s.catalog.experiments[i].data)
        content = .bench(
          items, center: .zero, zoom: 1, labels: true, reflections: false, mode: .waves)
        key = Studio.benchGuides[s.catalog.experiments[i].name]!
      case .lab(let i):
        let lab = s.catalog.studies[i - s.catalog.experiments.count]
        content = .study(lab.preset, zoom: 1.5, pan: .zero)
      }
      precondition(Principle.catalog[key] != nil, "Missing guide for \(key)")
      let snapshot = SharedSetup(content: content, technical: true, overlays: [])
      let url = try snapshot.link(path)
      var (parsed, received) = try SharedSetup.parse(url)
      precondition(parsed == path && received?.technical == true)
      try received!.validate(for: entry, stage: route.stage)
    }
    print("Checked \(LabCatalog.links.count) routes")
    fflush(stdout)
    let space = MeasureSpace(origin: .zero, x: 1000, y: 1000, bench: true)
    precondition(space.length(.zero, CGPoint(x: 30, y: 40)) == "50 mm")
    precondition(space.point(CGPoint(x: 48, y: 52), snap: true) == CGPoint(x: 0.04, y: 0.06))
    precondition(
      abs(MeasureSpace.sweep(.zero, CGPoint(x: 1, y: 0), CGPoint(x: 0, y: -1)) + .pi / 2) < 1e-6)
    s.commandPalette = true
    await capture("palette")
    precondition(
      window.attachedSheet?.firstResponder is NSTextView, "Palette search should get keyboard focus"
    )
    func sendKey(_ key: String, _ code: UInt16) async {
      let sheet = window.attachedSheet!
      let event = NSEvent.keyEvent(
        with: .keyDown, location: .zero, modifierFlags: [],
        timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: sheet.windowNumber,
        context: nil, characters: key, charactersIgnoringModifiers: key, isARepeat: false,
        keyCode: code)!
      sheet.sendEvent(event)
      await wait(90)
    }
    await sendKey("\u{f701}", 125)
    await sendKey("\u{f701}", 125)
    await sendKey("\r", 36)
    await wait(550)
    precondition(s.tools.active == .ruler)
    let canvas = s.canvas!
    func mouse(_ type: NSEvent.EventType, _ x: Double, _ y: Double, on surface: NSView? = nil) {
      let event = NSEvent.mouseEvent(
        with: type, location: (surface ?? canvas).convert(CGPoint(x: x, y: y), to: nil),
        modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
        windowNumber: window.windowNumber,
        context: nil, eventNumber: 1, clickCount: 1, pressure: 1)!
      // Dispatch through the actual hit-tested surface even on an inactive test window.
      let hit = window.contentView!.hitTest(event.locationInWindow)!
      switch type {
      case .leftMouseDown: hit.mouseDown(with: event)
      case .leftMouseDragged: hit.mouseDragged(with: event)
      case .leftMouseUp: hit.mouseUp(with: event)
      default: preconditionFailure()
      }
    }
    func input(in root: NSView) -> MeasurementInput.Surface? {
      if let surface = root as? MeasurementInput.Surface { return surface }
      for child in root.subviews {
        if let surface = input(in: child) { return surface }
      }
      return nil
    }
    func checkRuler(_ label: String) async {
      s.instrument(.ruler)
      s.tools.snap = true
      await wait(600)
      guard let surface = input(in: window.contentView!) else {
        preconditionFailure("No ruler on \(label)")
      }
      let w = surface.bounds.width
      let y = surface.bounds.height * 0.6
      mouse(.leftMouseDown, w * 0.204, y, on: surface)
      mouse(.leftMouseDragged, w * 0.604, y, on: surface)
      mouse(.leftMouseUp, w * 0.604, y, on: surface)
      await wait(100)
      guard case .line(let a, let b) = s.tools.marks.last else {
        preconditionFailure("Ruler missed \(label)")
      }
      precondition(abs(a.x - 0.2) < 0.001 && abs(b.x - 0.6) < 0.001, "\(label) grid \(a) \(b)")
      s.tools.undo()
      precondition(s.tools.marks.isEmpty)
      s.tools.active = nil
      s.tools.snap = false
      print("Checked snap, drag and undo on", label)
    }
    await capture("ruler")
    precondition(s.tools.projection != nil)
    let prism = s.document.items[1]
    let source = s.document.items[0]
    let h = prism.size * 0.5
    let k = h / sqrt(3.0)
    let apex = canvas.screen(prism.at - prism.tangent * (2 * k))
    let left = canvas.screen(prism.at - prism.axis * h + prism.tangent * k)
    let right = canvas.screen(prism.at + prism.axis * h + prism.tangent * k)
    let start = left + prism.tangent * 26
    let end = right + prism.tangent * 26
    let anchor = canvas.screen(source.at + source.axis * 0.1)
    mouse(.leftMouseDown, start.x, start.y)
    await wait(70)
    mouse(.leftMouseDragged, end.x, end.y)
    await wait(70)
    mouse(.leftMouseUp, end.x, end.y)
    await wait(120)
    precondition(s.tools.marks.count == 1, "Ruler missed the bench")
    s.commandPalette = true
    await wait(550)
    let search = window.attachedSheet!.firstResponder as! NSTextView
    search.insertText("angle", replacementRange: search.selectedRange())
    await wait(150)
    await sendKey("\r", 36)
    await wait(550)
    precondition(s.tools.active == .angle, "Typing angle should open the protractor")
    for p in [apex, left, right] {
      mouse(.leftMouseDown, p.x, p.y)
      await wait(50)
      mouse(.leftMouseUp, p.x, p.y)
      await wait(80)
    }
    precondition(s.tools.marks.count == 2, "Angle missed the bench")
    s.instrument(.note)
    await wait(100)
    mouse(.leftMouseDown, anchor.x, anchor.y)
    mouse(.leftMouseUp, anchor.x, anchor.y)
    await wait(450)
    guard let sheet = window.attachedSheet, let editor = sheet.firstResponder as? NSTextView else {
      preconditionFailure("The annotation field needs keyboard focus")
    }
    editor.insertText("White light", replacementRange: editor.selectedRange())
    await wait(180)
    await sendKey("\r", 36)
    await wait(450)
    precondition(
      s.tools.marks.count == 3 && window.attachedSheet == nil,
      "Annotation failed, marks \(s.tools.marks.count), open \(window.attachedSheet != nil)")
    mouse(.leftMouseDown, anchor.x, anchor.y)
    mouse(.leftMouseUp, anchor.x, anchor.y)
    await wait(450)
    let extra = window.attachedSheet!.firstResponder as! NSTextView
    extra.insertText(String(repeating: "a", count: 81), replacementRange: extra.selectedRange())
    await wait(150)
    await sendKey("\r", 36)
    precondition(window.attachedSheet != nil && s.tools.marks.count == 3)
    await sendKey("\u{1b}", 53)
    await wait(450)
    precondition(window.attachedSheet == nil && s.tools.marks.count == 3)
    s.instrument(.angle)
    await capture("bench")
    s.commandPalette = true
    await wait(550)
    await sendKey("\u{1b}", 53)
    await wait(450)
    precondition(!s.commandPalette && window.attachedSheet == nil && s.tools.active == .angle)
    let annotations = s.tools.marks
    let link = try s.experimentLink()
    s.clear()
    s.openLink(link)
    precondition(s.tools.marks == annotations && s.document.lab == 0)
    s.clear()
    s.place(.lens, at: .zero)
    let custom = try s.experimentLink()
    s.load(1)
    s.openLink(custom)
    precondition(s.document.lab == nil && s.document.items.first?.kind == .lens)
    s.openLink(URL(string: "phaseglass://open/study/waist")!)
    s.sceneTools.zoom = 2
    s.sceneTools.offset = CGSize(width: 0.25, height: 0)
    var setup = s.document.setup!
    setup.values[0] = 490
    s.adjust(setup)
    s.technical = true
    let study = try s.experimentLink()
    s.load(0)
    s.technical = false
    s.openLink(study)
    precondition(
      s.document.setup == setup && s.sceneTools.zoom == 2 && s.sceneTools.offset.width == 0.25
        && s.technical)
    for bad in [
      study.absoluteString.replacingOccurrences(of: "waist", with: "telescope"),
      "phaseglass://open/study/waist/v1/invalid", "phaseglass://open/study/waist?file=x",
      "phaseglass://open/bench/custom", "file:///tmp/test",
    ] {
      s.openLink(URL(string: bad)!)
      precondition(s.errorMessage != nil && s.document.setup == setup)
      s.errorMessage = nil
    }
    var invalid = s.worlds.labs[0].preset
    invalid.camera = []
    let badCamera = SharedSetup(content: .simulation(invalid), technical: false, overlays: [])
    let route = LabCatalog.links.first { $0.value.id == "world:" + invalid.key }!.key
    s.openLink(try badCamera.link(route))
    precondition(s.errorMessage != nil && !s.inWorlds && s.document.setup == setup)
    s.errorMessage = nil
    s.guide()
    await wait()
    s.openLink(URL(string: "phaseglass://open/study/zeeman")!)
    s.guide()
    await wait()
    precondition(s.principleKey == "zeeman")
    s.fit()
    await checkRuler("study")
    s.openLink(URL(string: "phaseglass://open/bench/double-slit")!)
    await checkRuler("wave bench")
    s.showingPhysics = false
    s.openLink(URL(string: "phaseglass://open/stage/rf-linac")!)
    let stage = try s.experimentLink()
    s.load(0)
    s.openLink(stage)
    precondition(s.document.setup?.line?.stage == 1)
    s.openLink(URL(string: "phaseglass://open/simulation/astro-roche")!)
    s.worlds.config.camera[2] = 1.35
    let live = try s.experimentLink()
    s.worlds.select(s.worlds.labs[0])
    s.openLink(live)
    precondition(s.worlds.config.key == "astro-roche" && s.worlds.config.camera[2] == 1.35)
    s.technical = false
    s.guide()
    await checkRuler("live simulation")
    await wait(250)
    print("Feature checks passed")
  }
#endif
