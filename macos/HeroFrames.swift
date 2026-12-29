#if DEBUG
  import AppKit

  // Headless input for scripts/render-hero.py.
  // Use the app's normal Rust session and Metal export, without window chrome.
  private struct Reel: Decodable {
    let width, framesPerShot: Int
    let shots: [Shot]

    struct Shot: Decodable {
      enum Kind: String, Decodable { case simulation, study, bench, stage }
      let kind: Kind?
      let key: String
      let mode: String?
      let controls: [String: [Double]]?
      let camera: [[Double]]?
      let warmup, steps: Int?
      let objects: [WorldObject]?
      let station: Double?
      let exposure: Double?

      func render(_ frame: Int, _ frameCount: Int, _ lab: WorldLab?, _ study: Study?) async throws
        -> StudyPicture
      {
        let t = frameCount == 1 ? 0.5 : Double(frame) / Double(frameCount - 1)
        let controls = self.controls ?? [:]
        let params = lab?.controls ?? study?.controls ?? []
        let modes = lab?.modes ?? study?.modes ?? []
        guard var values = lab?.preset.values ?? study?.preset.values else {
          throw Problem(error: "Unknown simulation or study: \(key)")
        }
        var modeIndex = lab?.preset.mode ?? study?.preset.mode ?? 0
        if let mode {
          guard let index = modes.firstIndex(of: mode) else {
            throw Problem(error: "\(key) has no view named \(mode)")
          }
          modeIndex = index
        }
        for (label, pair) in controls {
          guard let i = params.firstIndex(where: { $0.name == label }), pair.count == 2,
            pair.allSatisfy({ (params[i].min...params[i].max).contains($0) })
          else {
            throw Problem(error: "\(key) has no control or range matching \(label) \(pair)")
          }
          let value = pair[0] + t * (pair[1] - pair[0])
          values[i] = params[i].step >= 1 ? value.rounded() : value
        }
        if let lab {
          var config = lab.preset
          config.mode = modeIndex
          if let objects { config.objects = objects }
          config.values = values
          if let camera {
            guard camera.count == 2, camera[0].count == camera[1].count,
              (2...5).contains(camera[0].count)
            else {
              throw Problem(error: "\(key) needs two matching camera arrays")
            }
            for i in camera[0].indices {
              config.camera[i] = camera[0][i] + t * (camera[1][i] - camera[0][i])
            }
          }
          var ticks = frame == 0 ? warmup ?? 0 : steps ?? 1
          guard (0...4096).contains(ticks) else { throw Problem(error: "Invalid tick count") }
          var reset = frame == 0
          while ticks > 16 {
            _ = try await WorldRequest(config: config, reset: reset, steps: 16, detail: 0).render()
            ticks -= 16
            reset = false
          }
          return try await WorldRequest(config: config, reset: reset, steps: ticks, detail: 2)
            .render().1
        }
        guard camera == nil, steps == nil, warmup == nil else {
          throw Problem(error: "\(key) is a guided study. Animate its controls instead.")
        }
        let setup = StudySetup(study: key, values: values, mode: modeIndex)
        return try await StudyWorker.shared.render(setup).1
      }
    }
  }

  @MainActor private func benchFrame(_ name: String, width: Int, gpu: StudyGPU) throws -> CGImage {
    let studio = Studio()
    guard let index = studio.catalog.experiments.firstIndex(where: { $0.name == name })
    else { throw Problem(error: "Unknown bench: \(name)") }
    studio.load(index)
    guard studio.document.lab == index, studio.report.issue == nil else {
      throw Problem(error: "Unable to trace \(name)")
    }
    if let wave = studio.wave {
      let frame = phaseglass_wave_frame(wave.handle, 0, 0, false)
      guard let picture = SlitFrame.make(frame, time: 0, photons: false,
        nm: studio.document.items[0].wavelength * 1e9),
        let field = picture.texture(width: width), let image = gpu.snapshot(field, width: width)
      else { throw Problem(error: "No slit image") }
      return image
    }
    // Compose the flipped AppKit instruments below the Metal light layer at 2x.
    let view = BenchView(frame: CGRect(x: 0, y: 0, width: width / 2, height: width / 4))
    view.studio = studio
    view.dark = true
    view.fit(padding: CGSize(width: 128, height: 56))
    guard let ctx = CGContext(data: nil, width: width, height: width / 2, bitsPerComponent: 8,
      bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
      bitmapInfo: CGBitmapInfo.byteOrder32Little.rawValue | CGImageAlphaInfo.premultipliedFirst.rawValue)
    else { throw Problem(error: "No bench context") }
    ctx.scaleBy(x: 2, y: 2)
    ctx.setFillColor(red: 0.025, green: 0.031, blue: 0.046, alpha: 1)
    ctx.fill(view.bounds)
    ctx.saveGState()
    ctx.translateBy(x: 0, y: view.bounds.height)
    ctx.scaleBy(x: 1, y: -1)
    for (i, item) in studio.document.items.enumerated() { view.drawPart(ctx, item, i, false) }
    ctx.restoreGState()
    guard let light = view.renderer.snapshot(ctx, view: view, width: width)
    else { throw Problem(error: "No light layer for \(name)") }
    ctx.draw(light, in: view.bounds)
    guard let image = ctx.makeImage() else { throw Problem(error: "No bench image") }
    return image
  }

  func renderHeroFrames() async throws {
    let worlds = LabCatalog.simulations
    let catalog = LabCatalog.studies
    let input = try FileHandle.standardInput.readToEnd() ?? Data()
    let reel = try JSONDecoder().decode(Reel.self, from: input)
    guard (960...3840).contains(reel.width), reel.width.isMultiple(of: 4),
      (1...3600).contains(reel.framesPerShot), !reel.shots.isEmpty, let gpu = StudyGPU.shared
    else { throw Problem(error: "Invalid frame settings or Metal unavailable") }
    for shot in reel.shots {
      // The Plasma lantern simulation and Emission nebulae study share a key.
      let world = shot.kind == .study ? nil : worlds.first { $0.id == shot.key }
      let study = shot.kind == .simulation ? nil : catalog.studies.first { $0.key == shot.key }
      let grade = Grade(ev: shot.exposure ?? 0)
      FileHandle.standardError.write(Data("Rendering \(shot.key)\n".utf8))
      if shot.kind == .bench {
        guard reel.framesPerShot == 1,
          let bytes = try await benchFrame(shot.key, width: reel.width, gpu: gpu).dataProvider?.data
        else { throw Problem(error: "Bench previews require one frame") }
        try FileHandle.standardOutput.write(contentsOf: bytes as Data)
        continue
      }
      for i in 0..<reel.framesPerShot {
        let picture: StudyPicture
        if shot.kind == .stage {
          guard let stage = catalog.stages.firstIndex(where: { $0.name == shot.key }) else {
            throw Problem(error: "Unknown accelerator stage: \(shot.key)")
          }
          var setup = catalog.accelerator
          setup.line?.stage = stage
          setup.follow = [shot.station ?? 0.5, 315]
          picture = try await StudyWorker.shared.render(setup).1
        } else {
          picture = try await shot.render(i, reel.framesPerShot, world, study)
        }
        try autoreleasepool {
          guard let texture = picture.texture(width: reel.width),
            let frame = gpu.snapshot(texture, width: reel.width, style: grade),
            let bytes = frame.dataProvider?.data,
            CFDataGetLength(bytes) == reel.width * reel.width * 2
          else { throw Problem(error: "No frame for \(shot.key) at \(i)") }
          try FileHandle.standardOutput.write(contentsOf: bytes as Data)
        }
      }
    }
  }
#endif
