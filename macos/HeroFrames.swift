#if DEBUG
  import Foundation

  // Headless input for scripts/render-hero.py.
  // Use the app's normal Rust session and Metal export, without window chrome.
  private struct Reel: Decodable {
    let width, framesPerShot: Int
    let shots: [Shot]

    struct Shot: Decodable {
      enum Kind: String, Decodable { case simulation, study }
      let kind: Kind?
      let key: String
      let mode: String?
      let controls: [String: [Double]]?
      let camera: [[Double]]?
      let warmup, steps: Int?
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

  func renderHeroFrames() async throws {
    let worlds: [WorldLab] = try Engine.call("worlds")
    let catalog: Catalog = try Engine.call("catalog")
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
      for i in 0..<reel.framesPerShot {
        let picture = try await shot.render(i, reel.framesPerShot, world, study)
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
