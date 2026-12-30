import SwiftUI

#if DEBUG

  // Exercise the live SwiftUI document and the Rust bridge with no user files.
  @MainActor func preview(_ studio: Studio) async {
    let activity = ProcessInfo.processInfo.beginActivity(
      options: [.userInitiatedAllowingIdleSystemSleep], reason: "Running native study previews")
    defer { ProcessInfo.processInfo.endActivity(activity) }
    try? await Task.sleep(for: .milliseconds(750))
    guard let window = NSApp.windows.first(where: { $0.isVisible && $0.frame.width > 800 }) else {
      exit(2)
    }
    window.setContentSize(NSSize(width: 1370, height: 850))
    window.center()
    if CommandLine.arguments.contains("--features") {
      do { try await previewFeatures(studio, window) }
      catch { print("Feature check failed", error); exit(1) }
      exit(0)
    }
    if CommandLine.arguments.contains("--library") {
      let index = studio.experimentIndex
      let count = studio.catalog.experiments.count + studio.catalog.studies.count + studio.worlds.labs.count
      precondition(index.byID.count == count + 1)
      func find(_ query: String) -> [LibraryEntry] { ExperimentIndex.results(index.entries, query) }
      precondition(find("Newtons prism").first?.isBench == true)
      precondition(find("Zeeman").first != nil && find("spectrometer").count >= 22)
      precondition(find("  ").count == count + 1 && find("NoSuchExperiment").isEmpty)
      precondition(find("photon rings").first?.live == true)
      precondition(index.byID["world:nebula"]?.live == true && index.byID["nebula"]?.live == false)
      precondition(SearchTerms.normalize("CO₂") == "co2")
      func capture(_ label: String) async {
        guard CommandLine.arguments.contains("--home") else { return }
        try? await Task.sleep(for: .milliseconds(400))
        print("window", window.windowNumber, label)
        fflush(stdout)
        try? await Task.sleep(for: .milliseconds(450))
      }
      let links = LabCatalog.links
      precondition(links.count == count + studio.catalog.stages.count)
      precondition(links.values.allSatisfy { index.byID[$0.id] != nil })
      precondition(links["phaseglass://open/simulation/nebula"]?.id == "world:nebula")
      precondition(links["phaseglass://open/study/nebula"]?.id == "nebula")
      precondition(links["phaseglass://open/bench/newton-s-prism"]?.id == "bench-Newton’s prism")
      precondition(links["phaseglass://open/study/nebula?file=x"] == nil)
      if CommandLine.arguments.contains("--home") {
        precondition(studio.atHome)
        await capture("home")
      }
      window.setContentSize(NSSize(width: 960, height: 620))
      await capture("small")
      if studio.atHome { await check("home") }
      studio.openLink(URL(string: "phaseglass://open/stage/rf-linac")!)
      precondition(!studio.atHome && studio.document.setup?.line?.stage == 1)
      studio.showHome()
      studio.resume()
      precondition(!studio.atHome && studio.document.setup?.line?.stage == 1)
      func check(_ label: String) async {
        try? await Task.sleep(for: .milliseconds(450))
        let visible = window.attachedSheet ?? window
        func findView<T: NSView>(_ view: NSView, _: T.Type, matching: (T) -> Bool) -> T? {
          if let match = view as? T, matching(match) { return match }
          for child in view.subviews {
            if let found = findView(child, T.self, matching: matching) { return found }
          }
          return nil
        }
        let content = visible.contentView!
        let placeholder = label == "systems" ? "Find a study" : label == "gallery" ? "Search" : "Search experiments"
        let field = findView(content, NSTextField.self) { $0.placeholderString == placeholder }
        precondition((field?.bounds.width ?? 0) >= 110, "Missing or clipped search field in \(label)")
        if visible == window {
          let table = findView(content, NSTableView.self) { $0.frame.width < 345 }
          precondition(table != nil)
          if label == "home", let table {
            // Exercise the actual disclosure hit area, away from its chevron.
            func clickFirstRow() async {
              let row = table.rect(ofRow: 0)
              let point = table.convert(NSPoint(x: row.midX, y: row.midY), to: nil)
              for kind in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
                let event = NSEvent.mouseEvent(with: kind, location: point,
                  modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                  windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1,
                  pressure: 1)!
                NSApp.postEvent(event, atStart: false)
              }
              try? await Task.sleep(for: .milliseconds(300))
            }
            precondition(table.numberOfRows == index.topics.count)
            await clickFirstRow()
            precondition(table.numberOfRows == index.topics.count + studio.catalog.experiments.count,
              "The topic row must expand on click")
            await clickFirstRow()
            precondition(studio.atHome && table.numberOfRows == index.topics.count)
          } else if label == "search" {
            precondition(table?.numberOfRows == find("spectrometer").count + 1)
          } else {
            precondition((table?.selectedRow ?? -1) >= 0,
              "Missing selection in \(label) with \(table?.numberOfRows ?? -1) rows, query \(studio.query.text), lab \(studio.labKey ?? "-")")
          }
        }
      }
      studio.load(0)
      await check("bench")
      await capture("sidebar")
      studio.searching = true
      await check("focus")
      studio.query.text = "spectrometer"
      await check("search")
      precondition(!studio.searching)
      let entry = index.byID["nebula"]!
      studio.openLink(URL(string: "phaseglass://open/study/nebula")!)
      await check("study")
      precondition(studio.labKey == entry.id)
      var edited = studio.document.setup!
      edited.mode = 1
      studio.adjust(edited)
      let pastCount = studio.past.count
      studio.openLink(URL(string: "phaseglass://open/simulation/nebula")!)
      await check("live")
      await capture("live")
      studio.showHome()
      studio.resume()
      precondition(studio.inWorlds && studio.worlds.lab.id == "nebula")
      studio.worlds.gallery = true
      await check("gallery")
      studio.worlds.gallery = false
      await check("return")
      studio.openExperiment(entry)
      precondition(!studio.inWorlds && studio.past.count == pastCount && studio.document.setup == edited)
      studio.panel = .network
      await check("systems")
      print("Verified \(count) experiments + accelerator, \(index.topics.count) topics, \(find("spectrometer").count) spectrometer matches")
      print(index.topics)
      exit(0)
    }
    if CommandLine.arguments.contains("--workspace-layout") {
      func check(_ label: String) async {
        try? await Task.sleep(for: .milliseconds(950))
        print("window", window.windowNumber, label)
        fflush(stdout)
        try? await Task.sleep(for: .milliseconds(550))
      }
      studio.load(0)
      await check("bench")
      studio.technical = true
      await check("technical")
      studio.technical = false
      studio.load(studio.catalog.experiments.firstIndex { $0.name == "Double slit" }!)
      await check("slits")
      studio.loadStudy(studio.catalog.studies.firstIndex { $0.key == "blackhole" }!)
      await check("study")
      window.setContentSize(NSSize(width: 960, height: 630))
      studio.accelerator()
      await check("accelerator")
      studio.load(0)
      await check("compact")
      studio.inWorlds = true
      await check("world")
      window.setContentSize(NSSize(width: 1370, height: 850))
      await check("expanded")
      studio.presenting = true
      await check("present")
      exit(0)
    }
    if CommandLine.arguments.contains("--retina") {
      // Test the same projection on 1× and 2× backings and above the old
      // 4K limit. Keep the Rust reference independent of the Metal shortcut.
      let gpu = StudyGPU.shared!
      for key in ["blackhole", "accretion", "geodesics"] {
        let setup = studio.catalog.studies.first { $0.key == key }!.preset
        let text = String(decoding: try! JSONEncoder().encode(setup), as: UTF8.self)
        for technical in [false, true] {
          let (_, cpu) = try! await StudyWorker.gallery.raster(
            (technical ? "technical:" : "") + text, StudyReadout.self)
          let (_, native) = try! await StudyWorker.shared.render(setup, technical: technical)
          precondition(native.usesRadialPipeline)
          let a =
            gpu.snapshot(cpu.texture(width: 960)!, width: 960, style: .technical)!.dataProvider!
            .data! as Data
          let b =
            gpu.snapshot(native.texture(width: 960)!, width: 960, style: .technical)!.dataProvider!
            .data! as Data
          var delta = 0
          for i in a.indices where i % 4 != 3 { delta += abs(Int(a[i]) - Int(b[i])) }
          let error = Double(delta) / (960 * 480 * 3)
          print(key, "technical", technical, "mean channel error / 255", error)
          precondition(error < 2.0)
        }
      }
      for key in ["gr-kerr", "gr-flare"] {
        let lab = studio.worlds.labs.first { $0.id == key }!
        for mode in 0...2 {
          var config = lab.preset
          config.mode = mode == 2 ? 1 : 0
          config.camera[1] += 0.13 * Double(mode)
          let request = WorldRequest(
            config: config, reset: true, steps: 11, detail: 2, technical: mode > 0)
          let text = String(decoding: try! JSONEncoder().encode(request), as: UTF8.self)
          let (_, cpu) = try! await StudyWorker.gallery.raster("preview:" + text, WorldFrame.self)
          let (_, native) = try! await request.render(preview: true)
          func pixels(_ picture: StudyPicture) -> Data {
            let img = gpu.snapshot(picture.texture(width: 960)!, width: 960, style: .technical)!
            return img.dataProvider!.data! as Data
          }
          let a = pixels(cpu)
          let b = pixels(native)
          var delta = 0
          for i in a.indices where i % 4 != 3 {
            delta += abs(Int(a[i]) - Int(b[i]))
          }
          let error = Double(delta) / (960 * 480 * 3)
          print(key, "view", mode, "mean channel error / 255", error)
          precondition(error < 2.0)
          if mode == 0 {
            for w in [1728, 3456, 4098] {
              let texture = native.texture(width: w)!
              precondition(texture.width == w && texture.height == w / 2)
              precondition(gpu.snapshot(texture, width: w) != nil)
            }
          }
        }
      }
      studio.load(studio.catalog.experiments.firstIndex { $0.name == "Double slit" }!)
      try? await Task.sleep(for: .seconds(1))
      print("window", window.windowNumber, "slits")
      fflush(stdout)
      try? await Task.sleep(for: .milliseconds(550))
      studio.inWorlds = true
      let p = studio.worlds
      p.select(p.labs.first { $0.id == "gr-kerr" }!)
      p.tool = "Orbit"
      try? await Task.sleep(for: .seconds(1))
      for i in 0..<110 {
        p.drag([0, 0], [0.006, 0.002])
        if i == 46 {
          print("window", window.windowNumber, "orbit")
          fflush(stdout)
        }
        try? await Task.sleep(for: .milliseconds(14))
      }
      print("verified Retina textures and Kerr reference images")
      exit(0)
    }
    if CommandLine.arguments.contains("--layout") {
      try? await Task.sleep(for: .seconds(1))
      print("window", window.windowNumber, "collapsed")
      fflush(stdout)
      try? await Task.sleep(for: .milliseconds(500))
      studio.inWorlds = true
      try? await Task.sleep(for: .seconds(2))
      print("window", window.windowNumber, "fill")
      fflush(stdout)
      try? await Task.sleep(for: .milliseconds(500))
      studio.worlds.select(studio.worlds.labs.first(where: { $0.id == "wave-bessel" })!)
      studio.worlds.drag([-1, 0], [-0.45, -0.65])
      try? await Task.sleep(for: .seconds(1))
      print("window", window.windowNumber, "wave")
      fflush(stdout)
      try? await Task.sleep(for: .milliseconds(500))
      studio.worlds.select(studio.worlds.labs.last!)
      try? await Task.sleep(for: .seconds(1))
      print("window", window.windowNumber, "scroll")
      fflush(stdout)
      try? await Task.sleep(for: .milliseconds(500))
      NotificationCenter.default.post(name: .phaseglassPreviewSidebar, object: nil)
      try? await Task.sleep(for: .seconds(1))
      print("window", window.windowNumber, "closed")
      fflush(stdout)
      try? await Task.sleep(for: .milliseconds(500))
      studio.worlds.select(studio.worlds.labs.first(where: { $0.id == "astro-merger" })!)
      studio.presenting = true
      try? await Task.sleep(for: .seconds(1.4))
      print("window", window.windowNumber, "present")
      fflush(stdout)
      try? await Task.sleep(for: .milliseconds(500))
      exit(0)
    }
    if CommandLine.arguments.contains("--cosmos") {
      let folder = FileManager.default.temporaryDirectory.appending(
        path: "phaseglass-sky-" + UUID().uuidString)
      try! FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      print("sky", folder.path)
      fflush(stdout)
      for technical in [false, true] {
        func capture(_ image: StudyPicture, _ id: String) {
          let frame = StudyGPU.shared!.snapshot(
            image.texture(width: 1200)!, width: 1200, style: technical ? .technical : Grade())!
          let png = NSBitmapImageRep(cgImage: frame).representation(using: .png, properties: [:])!
          try! png.write(to: folder.appending(path: (technical ? "T" : "L") + id + ".png"))
        }
        for l in studio.worlds.labs
        where ["Gravity", "Relativity"].contains(l.group)
          || ["wave-pair", "gas-chop", "fel-chirp"].contains(l.id)
        {
          let req = WorldRequest(
            config: l.preset, reset: true, steps: 16, detail: 2, technical: technical)
          let (_, image) = try! await req.render(preview: true)
          capture(image, l.id)
        }
        for l in studio.worlds.labs
        where ["wave-bessel", "wave-iris", "gas-ink", "studio", "mhd-sheet"].contains(l.id) {
          let brush = [
            WorldStroke(tool: "Block", a: [-1, 0], b: [-0.45, -0.65], radius: 0.12, strength: 1)
          ]
          let request = WorldRequest(
            config: l.preset, reset: true, steps: 12, detail: 2,
            strokes: l.id.hasPrefix("wave-") ? brush : [], technical: technical)
          let (_, image) = try! await request.render(preview: true)
          capture(image, l.id)
        }
        for l in studio.catalog.studies where l.group == "Relativity" {
          let (_, image) = try! await StudyWorker.shared.render(l.preset, technical: technical)
          capture(image, l.key)
        }
      }
      exit(0)
    }
    if CommandLine.arguments.contains("--worlds") {
      studio.inWorlds = true
      let p = studio.worlds
      if CommandLine.arguments.contains("--interaction") {
        let lab = p.labs.first { $0.id == "astro-merger" }!
        p.select(lab)
        p.running = false
        try? await Task.sleep(for: .seconds(1.1))
        precondition(p.picture != nil)
        p.drag([-0.45, -0.3], [0.25, 0.1], release: true)
        try? await Task.sleep(for: .milliseconds(800))
        precondition(p.frame?.note.contains("3 stars") == true)
        p.rewind()
        try? await Task.sleep(for: .milliseconds(650))
        precondition(p.frame?.note.contains("2 stars") == true)
        let paused = p.picture
        studio.technical = true
        try? await Task.sleep(for: .milliseconds(600))
        precondition(paused !== p.picture && p.frame?.tick == 0)
        studio.technical = false
        try? await Task.sleep(for: .milliseconds(500))
        p.gallery = true
        try? await Task.sleep(for: .seconds(2.2))
        print("window", window.attachedSheet?.windowNumber ?? window.windowNumber, "gallery")
        fflush(stdout)
        try? await Task.sleep(for: .milliseconds(400))
        p.gallery = false
        try? await Task.sleep(for: .milliseconds(600))
        let snapshot: String = try! Engine.call("saveWorld")
        let restored: WorldConfig = try! Engine.call("openWorld", snapshot)
        precondition(restored == p.config)
        let f = WorldFile(version: 1, snapshot: snapshot, keys: [p.config.camera])
        let stored = try! JSONEncoder().encode(f)
        let decoded = try! JSONDecoder().decode(WorldFile.self, from: stored)
        precondition(decoded.snapshot == snapshot)
        let png = StudyGPU.shared!.snapshot(
          p.picture!.texture(width: 3840)!, width: 3840, style: .technical)!
        precondition(png.width == 3840 && png.height == 1920)
        print("verified launch, rewind, gallery, snapshot, 4K")
        fflush(stdout)
      }
      for l in p.labs.reversed() {
        if CommandLine.arguments.contains("--interaction")
          && ![
            "studio", "astro-merger", "gr-kerr", "wave-vortex", "qm-atom", "gas-adaptive",
            "mhd-sheet", "fel-path", "pulse-mix", "astro-flyby", "gr-flare", "gas-chop",
            "wave-pair", "fel-chirp",
          ].contains(l.id)
        {
          continue
        }
        p.select(l)
        for _ in 0..<60 {
          try? await Task.sleep(for: .milliseconds(100))
          if p.frame?.config.key == l.id && p.picture != nil { break }
        }
        try? await Task.sleep(for: .milliseconds(400))
        guard p.frame?.config.key == l.id && p.picture != nil else {
          print("failed", l.id, p.error ?? "")
          exit(2)
        }
        print("window", window.windowNumber, l.id)
        fflush(stdout)
        try? await Task.sleep(for: .milliseconds(300))
      }
      exit(0)
    }
    if CommandLine.arguments.contains("--gallery") {
      let folder = FileManager.default.temporaryDirectory.appending(
        path: "phaseglass-" + UUID().uuidString)
      try! FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      print("gallery", folder.path)
      fflush(stdout)
      let gpu = StudyGPU.shared!
      var setups = studio.catalog.studies.map(\.preset)
      setups.append(studio.catalog.accelerator)
      var flight = studio.catalog.accelerator
      flight.follow = [0.62, 315]
      setups.append(flight)
      if CommandLine.arguments.contains("--all-displays") {
        for lab in studio.catalog.studies {
          for i in lab.modes.indices.dropFirst() {
            var p = lab.preset
            p.mode = i
            setups.append(p)
          }
        }
      }
      for (i, p) in setups.enumerated() {
        let (_, image) = try! await StudyWorker.shared.render(p)
        for technical in [false, true] {
          autoreleasepool {
            let detail = [
              "fodo", "steering", "ring", "precession", "helix", "relparticle", "undulator",
              "geodesics", "tokamak", "sase",
            ].contains(p.study)
            let frame = gpu.snapshot(
              image.texture(width: detail ? 1920 : 960)!, width: detail ? 1920 : 960,
              style: technical ? .technical : Grade())!
            let prefix = technical ? "T" : "L"
            let name = String(format: "%03d", i) + "-" + p.study + "-" + String(p.mode)
            let png = NSBitmapImageRep(cgImage: frame).representation(using: .png, properties: [:])!
            try! png.write(to: folder.appending(path: prefix + name + ".png"))
          }
        }
      }
      print("rendered", setups.count * 2)
      if CommandLine.arguments.contains("--benches") {
        for id in studio.catalog.experiments.indices {
          studio.load(id)
          for tech in [false, true] {
            studio.technical = tech
            try? await Task.sleep(for: .milliseconds(385))
            print("window", window.windowNumber, (tech ? "BT" : "BL") + String(format: "%02d", id))
            fflush(stdout)
            try? await Task.sleep(for: .milliseconds(350))
          }
        }
      }
      exit(0)
    }
    if CommandLine.arguments.contains("--spectra") {
      let net = studio.network
      func waitForChain() async -> Double {
        for _ in 0..<300 {
          if !net.busy { break }
          try? await Task.sleep(for: .milliseconds(20))
        }
        precondition(!net.busy && net.message == nil, net.message ?? "No spectrum")
        let sample = net.results[net.patch.nodes[1].id]!
        precondition(sample.setup.comparison != nil && sample.setup.mode == 2)
        let sensor = net.results[net.patch.nodes[2].id]!
        precondition(sensor.setup.incident == sample.frame.spectrum && sensor.setup.incident != nil)
        return sensor.frame.outputs.first { $0.title == "Current · mA" }!.value
      }
      net.spectroscopy(studio.catalog)
      let filtered = await waitForChain()
      let data = try! JSONEncoder().encode(net.patch)
      net.patch = try! JSONDecoder().decode(Patch.self, from: data)
      net.patch.nodes[1].setup.values[0] = 0
      net.solve(studio.catalog)
      let clear = await waitForChain()
      precondition(clear > filtered && filtered > 0)
      print("Gas → photodiode passed", filtered, clear)
      exit(0)
    }
    if CommandLine.arguments.contains("--phases") {
      precondition(NSSound(data: ToneButton.samples(440)) != nil)
      let s = studio
      func snap(_ n: Int) async {
        try? await Task.sleep(for: .milliseconds(380))
        print("window", window.windowNumber, n)
        fflush(stdout)
        try? await Task.sleep(for: .milliseconds(460))
      }
      for (n, key) in [
        "accretion", "twostream", "evanescent", "wake", "shear", "convection", "smoke", "phased",
        "chladni", "wigner", "tokamak", "aurora", "einstein", "precession", "eraser", "diffraction",
      ].enumerated() {
        let i = s.catalog.studies.firstIndex { $0.key == key }!
        s.loadStudy(i)
        if key == "tokamak", var p = s.document.setup {
          p.mode = 2
          s.restoreStudy(p)
        }
        for _ in 0..<200 {
          if s.monitor.rendered == s.document.setup { break }
          try? await Task.sleep(for: .milliseconds(20))
        }
        precondition(s.monitor.rendered == s.document.setup, key)
        await snap(n)
      }
      s.panel = .network
      await snap(16)
      let net = s.network
      precondition(net.results.count == 2 && net.message == nil, net.message ?? "No results")
      let accelerator = net.patch.nodes[1].id
      let old = net.results[accelerator]!.setup
      let tuner = s.catalog.studies.first { $0.key == "resonance" }!.preset
      net.add(tuner, s.catalog)
      let third = net.patch.nodes[2].id
      try! net.patch.connect(
        Connection(
          source: accelerator, output: "Energy · MeV", destination: third, control: 0,
          delayed: false, gain: 1))
      net.solve(s.catalog)
      for _ in 0..<120 {
        if !net.busy { break }
        try? await Task.sleep(for: .milliseconds(25))
      }
      precondition(
        net.results.count == 3 && net.message == nil, net.message ?? "Third stage missing")
      let before = net.results[third]!.frame.outputs.first!.value
      net.patch.nodes[0].setup.values[0] = 2.8
      net.solve(s.catalog)
      for _ in 0..<100 {
        if !net.busy { break }
        try? await Task.sleep(for: .milliseconds(25))
      }
      precondition(old != net.results[net.patch.nodes[1].id]?.setup && net.message == nil)
      precondition(net.results[third]!.frame.outputs.first!.value != before)
      print("RF → accelerator → wavelength OK")
      var test = try! JSONDecoder().decode(Patch.self, from: JSONEncoder().encode(net.patch))
      var link = test.links[0]
      link.id = UUID()
      link.destination = link.source
      link.control = 1
      do {
        try test.connect(link)
        preconditionFailure("Cycle accepted")
      } catch {}
      link.delayed = true
      try! test.connect(link)
      net.template(s.catalog, rf: false)
      for _ in 0..<120 {
        if !net.busy { break }
        try? await Task.sleep(for: .milliseconds(25))
      }
      precondition(net.results.count == 2 && net.message == nil, net.message ?? "Heating missing")
      s.panel = nil
      try? await Task.sleep(for: .milliseconds(500))
      s.loadStudy(s.catalog.studies.firstIndex { $0.key == "accretion" }!)
      s.panel = .timeline
      for _ in 0..<200 {
        if s.timeline.preview.image != nil { break }
        try? await Task.sleep(for: .milliseconds(20))
      }
      await snap(17)
      let t = s.timeline
      t.grade.hdr = true
      t.position = 0.58
      t.branch(s.catalog)
      t.refresh(s)
      for _ in 0..<250 {
        if t.second.image != nil
          && t.preview.rendered == t.tracks[t.index].sample(t.position, catalog: s.catalog)
        {
          break
        }
        try? await Task.sleep(for: .milliseconds(20))
      }
      await snap(18)
      precondition(t.tracks.count == 2 && t.compare == 0)
      if let gpu = StudyGPU.shared {
        precondition(gpu.extended != nil)
        let img = gpu.snapshot(t.preview.image!.texture(width: 7680)!, width: 7680)
        precondition(img?.width == 7680 && img?.height == 3840)
      }
      let recorder = SequenceStudio()
      recorder.add([t.tracks[0].keys[0]])
      recorder.recording = true
      for i in 1...12 {
        recorder.observe(t.tracks[0].sample(Double(i) / 12, catalog: s.catalog))
        try? await Task.sleep(for: .milliseconds(12))
      }
      precondition(
        recorder.tracks[0].keys.count >= 4 && recorder.tracks[0].keys.last == t.tracks[0].keys.last)
      let file = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString + ".mov")
      let clip = (0..<6).map { t.tracks[0].sample(Double($0) / 5, catalog: s.catalog) }
      try! await MovieWriter().render(clip, file, Grade(width: 1920)) { _ in }
      precondition((try! Data(contentsOf: file)).count > 1024)
      try? FileManager.default.removeItem(at: file)
      print("System, sequence, export OK")
      exit(0)
    }
    if CommandLine.arguments.contains("--suite") {
      func snap(_ id: Int) async {
        try? await Task.sleep(for: .milliseconds(500))
        print("window", window.attachedSheet?.windowNumber ?? window.windowNumber, id)
        fflush(stdout)
        try? await Task.sleep(for: .milliseconds(480))
      }
      let s = studio
      for (i, key) in ["focusdrift", "rlc", "rfdrive"].enumerated() {
        s.loadStudy(s.catalog.studies.firstIndex { $0.key == key }!)
        await snap(i)
        precondition(s.monitor.rendered == s.document.setup)
      }
      s.sendRF()
      precondition(s.document.setup?.line != nil)
      var spec = Scan(s.document.setup!)
      let runner = Explorer(Record(spec: spec))
      runner.start(in: s)
      for _ in 0..<600 {
        if !runner.busy { break }
        try? await Task.sleep(for: .milliseconds(40))
      }
      precondition(runner.run.complete && runner.run.best != nil)
      let run = runner.run
      let file = FileManager.default.temporaryDirectory.appending(
        path: "pg-check-" + UUID().uuidString + ".json")
      let library = ProjectLibrary(file: file)
      try! library.create("Preview")
      try! library.capture(s, name: "First run", run: run)
      let restored = ProjectLibrary(file: file)
      let restoredItem = restored.active.items[0]
      precondition(restoredItem.run?.points[0].values == run.points[0].values)
      try! restored.load(restoredItem, in: s)
      try! await restored.compare(restoredItem, in: s)
      precondition(s.sceneTools.reference != nil)
      try? FileManager.default.removeItem(at: file)
      try! s.library.create("Accelerator")
      try! s.library.capture(s, name: "Reference shot")
      try! s.library.edit { $0.baseline = $0.items.first?.id }
      try! s.library.capture(s, name: "Compression map", run: run)
      precondition(run.robust != nil)
      precondition(run.csv(runner.axes).split(separator: "\n").count == run.points.count + 1)
      var trial = spec
      trial.y = nil
      trial.n = 7
      runner.run.spec = trial
      runner.start(in: s)
      runner.stop()
      precondition(!runner.busy)
      runner.start(in: s)
      for _ in 0..<300 {
        if !runner.busy { break }
        try? await Task.sleep(for: .milliseconds(20))
      }
      precondition(runner.run.points.count == 7 && runner.run.complete)
      s.panel = .explore(run)
      await snap(3)
      s.panel = nil
      try? await Task.sleep(for: .milliseconds(450))
      spec.jitter = true
      spec.span = 0.025
      s.panel = .explore(Record(spec: spec, target: 210, tolerance: 20))
      try? await Task.sleep(for: .seconds(3))
      await snap(4)
      s.panel = nil
      try? await Task.sleep(for: .milliseconds(450))
      s.projects()
      await snap(5)
      s.panel = nil
      try? await Task.sleep(for: .milliseconds(450))
      window.setContentSize(NSSize(width: 960, height: 620))
      s.query.text = "RF"
      await snap(6)
      exit(0)
    }
    if CommandLine.arguments.contains("--scenes") {
      let s = studio
      for (i, key) in [
        "seeded", "paint", "camera", "charges", "trap", "cooling", "strain", "solenoid", "seeded",
        "magnet", "drop", "induction", "cyclotron", "fodo", "steering", "ring",
      ].enumerated() {
        let index = s.catalog.studies.firstIndex { $0.key == key }!
        var p = s.catalog.studies[index].preset
        if key == "seeded" {
          p.line = s.catalog.accelerator.line
          p.follow = [i == 0 ? 0.39 : 0.94, 340]
        }
        if key == "camera" || key == "paint" { p.section = 0.38 }
        if key == "cooling" {
          p.mode = 1
          p.stroke = [[0.3, 0.2], [0.7, 0.8]]
        }
        if key == "strain" { p.mode = 2 }
        s.loadStudy(index, p)
        for _ in 0..<200 {
          if s.monitor.rendered == p { break }
          try? await Task.sleep(for: .milliseconds(10))
        }
        precondition(s.monitor.rendered == p)
        let json = String(decoding: try! JSONEncoder().encode(p), as: UTF8.self)
        let file: String = try! Engine.call("writeStudy", json)
        let restored: StudySetup = try! Engine.call("readStudy", file)
        precondition(restored == p)
        if i == 0 {
          if let tex = s.monitor.image?.texture(width: 1920) {
            let export = StudyGPU.shared!.snapshot(tex)
            precondition(export?.width == 3840)
            print("Metal 3840 export")
          } else {
            print("CPU fallback")
          }
        }
        if i == 3 {
          s.sceneTools.pin(s.monitor)
          s.sceneTools.divider = 0.45
          var other = p
          other.values[1] = 4
          s.adjust(other)
          for _ in 0..<200 {
            if s.monitor.rendered == other { break }
            try? await Task.sleep(for: .milliseconds(10))
          }
          precondition(s.sceneTools.reference?.setup == p && s.monitor.rendered == other)
        }
        if i == 4 { s.presenting = true }
        if i == 6 { window.setContentSize(NSSize(width: 960, height: 620)) }
        if i == 7 { window.setContentSize(NSSize(width: 1370, height: 850)) }
        try? await Task.sleep(for: .milliseconds(420))
        print("window", window.windowNumber, i)
        fflush(stdout)
        try? await Task.sleep(for: .milliseconds(440))
        if i == 4 { s.presenting = false }
      }
      print("Presented", StudyPresentation.shared.frames)
      exit(0)
    }
    if CommandLine.arguments.contains("--accelerator") {
      await acceleratorPreview(studio, window)
      exit(0)
    }
    if CommandLine.arguments.contains("--studies") {
      for (i, lab) in studio.catalog.studies.enumerated() {
        studio.loadStudy(i)
        let original = studio.document.setup!
        let data = String(decoding: try! JSONEncoder().encode(original), as: UTF8.self)
        let saved: String = try! Engine.call("writeStudy", data)
        let decoded: StudySetup = try! Engine.call("readStudy", saved)
        precondition(original == decoded)
        for _ in 0..<100 {
          if studio.monitor.rendered == original { break }
          try? await Task.sleep(for: .milliseconds(20))
        }
        precondition(studio.monitor.rendered == original, lab.name)
        if lab.key == "sase" || lab.key == "waist" {
          studio.beginEdit()
          studio.monitor.playing = true
          try? await Task.sleep(for: .milliseconds(950))
          studio.monitor.pause(studio)
          precondition(studio.document.setup != original, "Playback did not advance")
          studio.undo()
          precondition(studio.document.setup == original)
        }
        if lab.key == "sase" || lab.key == "seeded" {
          var map = original
          map.mode = 3
          map.values[0] = 13
          studio.adjust(map)
          for _ in 0..<100 {
            if studio.monitor.rendered == map { break }
            try? await Task.sleep(for: .milliseconds(20))
          }
          precondition(studio.monitor.rendered == map)
          try? await Task.sleep(for: .milliseconds(200))
          print("window", window.windowNumber, 100 + i)
          fflush(stdout)
          try? await Task.sleep(for: .milliseconds(500))
          studio.reset()
        }
        try? await Task.sleep(for: .milliseconds(270))
        print("window", window.windowNumber, i)
        fflush(stdout)
        try? await Task.sleep(for: .milliseconds(420))
        var next = original
        next.mode = 1
        studio.adjust(next)
        studio.undo()
        precondition(studio.document.setup == original)
        studio.redo()
        precondition(studio.document.setup == next)
        studio.reset()
        precondition(studio.document.setup == original)
      }
      studio.load(0)
      try? await Task.sleep(for: .milliseconds(200))
      exit(0)
    }
    for id in studio.catalog.experiments.indices {
      studio.load(id)
      precondition(studio.report.issue == nil && studio.report.detected > 0)
      let original = studio.document.items
      let ron: String = try! Engine.call("save", Engine.encode(original))
      let restored: [Item] = try! Engine.call("open", ron)
      precondition(restored == original)
      studio.technical =
        studio.catalog.experiments[id].name == "Laser focusing"
        && !CommandLine.arguments.contains("--luminous")
      try? await Task.sleep(for: .milliseconds(440))
      print("window", window.windowNumber, id)
      fflush(stdout)
      try? await Task.sleep(for: .milliseconds(500))
    }
    studio.load(3)
    studio.edit(1) { $0.reflectance = 0.25 }
    precondition(abs(studio.report.readings[2].watts - 1.5) < 1e-10)
    studio.undo()
    precondition(abs(studio.report.readings[2].watts - 1) < 1e-10)
    studio.clear()
    studio.place(.source, at: .zero)
    studio.place(.detector, at: CGPoint(x: 0.25, y: 0))
    precondition(studio.report.detected > 0.99)
    studio.delete()
    precondition(studio.report.detected == 0)
    exit(0)
  }
#endif

#if DEBUG
  @MainActor private func acceleratorPreview(_ s: Studio, _ window: NSWindow) async {
    func waitForFrame() async {
      for _ in 0..<150 {
        if s.monitor.rendered == s.document.setup && s.monitor.frame?.beam != nil { return }
        try? await Task.sleep(for: .milliseconds(12))
      }
      preconditionFailure("Missing frame for " + s.title)
    }
    s.load(-2)
    await waitForFrame()
    let initial = s.document.setup!
    precondition(initial.line != nil)
    var p = initial
    let data = String(decoding: try! JSONEncoder().encode(p), as: UTF8.self)
    let file: String = try! Engine.call("writeStudy", data)
    let reload: StudySetup = try! Engine.call("readStudy", file)
    precondition(reload == initial)
    s.beginEdit()
    s.monitor.playing = true
    try? await Task.sleep(for: .milliseconds(950))
    s.monitor.pause(s)
    await waitForFrame()
    precondition(s.monitor.rendered != initial)
    s.undo()
    await waitForFrame()
    precondition(s.monitor.rendered == initial)
    // Flood the renderer while a frame is in flight and check the last edit wins.
    s.beginEdit()
    for i in 0..<80 {
      var step = initial
      step.line!.values[1][1] += Double(i) / 2
      s.adjust(step)
      if i % 10 == 0 { await Task.yield() }
    }
    s.endEdit()
    await waitForFrame()
    precondition(s.monitor.rendered?.line?.values[1][1] == 164.5)
    s.undo()
    await waitForFrame()
    precondition(s.monitor.rendered == initial)
    for (i, key) in ["seeded", "seeded", "sase", "bunching", "undulator", "resonance", "seeded"]
      .enumerated()
    {
      let id = s.catalog.studies.firstIndex { $0.key == key }!
      let before = s.document.setup?.line
      if s.study?.key != key { s.load(id + s.catalog.experiments.count) }
      precondition(s.document.setup?.line == before)
      p = s.document.setup!
      p.line!.stage = [1, 3, 2, 0, 4, 5, 1][i]
      if i == 2 { p.mode = 3 }
      s.adjust(p)
      await waitForFrame()
      if i == 6 { window.setContentSize(NSSize(width: 960, height: 620)) }
      try? await Task.sleep(for: .milliseconds(275))
      print("window", window.windowNumber, i)
      fflush(stdout)
      try? await Task.sleep(for: .milliseconds(480))
    }
    s.link(false)
    precondition(s.document.setup?.line == nil)
    try? await Task.sleep(for: .milliseconds(220))
    s.link(true)
    await waitForFrame()
    if CommandLine.arguments.contains("--timing") {
      window.setContentSize(NSSize(width: 1370, height: 850))
      try? await Task.sleep(for: .milliseconds(400))
      await benchmarkAccelerator(s)
    }
  }
#endif

@MainActor func benchmarkAccelerator(_ s: Studio) async {
  for stage in [1, 3] {
    try? await Task.sleep(for: .milliseconds(200))
    let shown = StudyPresentation.shared.frames
    var times = [Double]()
    let begin = CACurrentMediaTime()
    s.beginEdit()
    for i in 0..<120 {
      var p = s.document.setup!
      p.line!.stage = stage
      p.line!.values[1][0] = 10 + Double(i % 40) * 0.2
      let start = CACurrentMediaTime()
      s.adjust(p)
      while s.monitor.rendered != p && CACurrentMediaTime() - start < 2 {
        try? await Task.sleep(for: .milliseconds(1))
      }
      precondition(s.monitor.rendered == p)
      times.append((s.monitor.generatedAt - start) * 1000)
    }
    s.endEdit()
    times.sort()
    print(
      "RF sweep with", s.catalog.stages[stage].name, "plots, median / p95 ms",
      (times[59] + times[60]) / 2, times[113],
      "frames/s",
      120 / (CACurrentMediaTime() - begin), "presented/s",
      Double(StudyPresentation.shared.frames - shown) / (CACurrentMediaTime() - begin))
    fflush(stdout)
  }
}
