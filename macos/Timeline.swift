import AVFoundation
import SwiftUI
import UniformTypeIdentifiers

struct Grade: Codable, Equatable, Sendable {
  var ev = 0.0
  var glow = 1.0
  var auto = false
  var hdr = false
  var trail = 0.0
  var width = 3840
  var params: SIMD4<Float> { SIMD4(Float(ev), Float(glow), auto ? 1 : 0, Float(trail)) }
  static let technical = Grade(glow: -1)
}
struct SequenceTrack: Codable, Identifiable {
  var id = UUID()
  var name: String
  var keys: [StudySetup]
  func sample(_ u: Double, catalog: Catalog) -> StudySetup {
    let pos = min(1, max(0, u)) * Double(keys.count - 1)
    let k = Int(pos)
    var a = keys[k]
    guard k + 1 < keys.count, pos > Double(k),
      let lab = catalog.studies.first(where: { $0.key == a.study })
    else { return a }
    let b = keys[k + 1]
    let f = pos - Double(k)
    func mix(_ x: Double, _ y: Double) -> Double { x + (y - x) * f }
    for i in a.values.indices {
      let p = lab.controls[i]
      let x = mix(a.values[i], b.values[i])
      a.values[i] = max(p.min, min(p.max, p.step >= 1 ? x.rounded() : x))
    }
    if let line = a.line, let other = b.line {
      for j in line.values.indices {
        for i in line.values[j].indices {
          a.line?.values[j][i] = mix(line.values[j][i], other.values[j][i])
        }
      }
    }
    if let x = a.follow?.first, let y = b.follow?.first { a.follow?[0] = mix(x, y) }
    return a
  }
}
@MainActor final class SequenceStudio: ObservableObject {
  @Published var tracks: [SequenceTrack] = []
  @Published var index = 0
  @Published var compare: Int?
  @Published var position = 0.0
  @Published var playing = false
  @Published var recording = false
  @Published var seconds = 6.0
  @Published var reverse = false
  @Published var error: String?
  @Published var grade = Grade()
  @Published var progress: Double?
  let preview = StudyMonitor()
  let second = StudyMonitor()
  var movie: Task<Void, Never>?
  private var last = 0.0
  func begin(_ setup: StudySetup, _ c: Catalog) {
    error = nil
    recording = false
    playing = false
    if tracks.indices.contains(index), tracks[index].keys[0].study == setup.study,
      (tracks[index].keys[0].line == nil) == (setup.line == nil)
    {
      return
    }
    var first = setup
    var last = setup
    if let line = setup.line {
      let stage = line.stage
      let control = c.stages[stage].controls[0]
      first.line?.values[stage][0] = control.min
      last.line?.values[stage][0] = control.max
    } else if let p = c.studies.first(where: { $0.key == setup.study })?.controls.first {
      first.values[0] = p.min
      last.values[0] = p.max
    }
    add([first, last])
  }
  func add(_ keys: [StudySetup]) {
    if tracks.count >= 100 {
      error = "Save your tracks and remove a track to make room."
      return
    }
    compare = nil
    index = tracks.count
    tracks.append(SequenceTrack(name: "\(keys[0].study) · \(index+1)", keys: keys))
    position = 0
  }
  func branch(_ c: Catalog) {
    let track = tracks[index]
    let key = track.sample(position, catalog: c)
    var head = Array(track.keys.prefix(Int(position * Double(track.keys.count - 1)) + 1))
    if head.last != key { head.append(key) }
    let old = index
    guard tracks.count < 100 else {
      error = "Save your tracks and remove a track to branch."
      return
    }
    add(head)
    position = 1
    compare = old
  }
  func observe(_ setup: StudySetup) {
    guard recording else { return }
    guard tracks.indices.contains(index), let key = tracks[index].keys.first,
      key.study == setup.study, (key.line == nil) == (setup.line == nil),
      tracks[index].keys.count < 600
    else {
      recording = false
      return
    }
    let now = CACurrentMediaTime()
    if now - last < 1 / 30.0 && tracks[index].keys.count > 1 {
      tracks[index].keys[tracks[index].keys.count - 1] = setup
      return
    }
    if tracks[index].keys.last != setup { tracks[index].keys.append(setup) }
    position = 1
    last = now
  }
  func refresh(_ s: Studio) {
    guard tracks.indices.contains(index) else { return }
    preview.request(tracks[index].sample(position, catalog: s.catalog), in: s)
    if let i = compare, tracks.indices.contains(i) {
      second.request(tracks[i].sample(position, catalog: s.catalog), in: s)
    }
  }
  func files(_ load: Bool) {
    do {
      if load {
        let p = NSOpenPanel()
        p.allowedContentTypes = [.json]
        guard p.runModal() == .OK, let url = p.url else { return }
        let list = try JSONDecoder().decode([SequenceTrack].self, from: Data(contentsOf: url))
        guard !list.isEmpty, list.count <= 100, Set(list.map(\.id)).count == list.count else {
          throw Problem(error: "Expected 1–100 tracks.")
        }
        for track in list {
          guard let first = track.keys.first, track.keys.count <= 600 else {
            throw Problem(error: "Expected 1–600 keyframes.")
          }
          for key in track.keys {
            guard key.study == first.study, (key.line == nil) == (first.line == nil) else {
              throw Problem(error: "Mixed studies in one track.")
            }
            let _: String = try Engine.call("writeStudy", Engine.json(key))
          }
        }
        compare = nil
        index = 0
        position = 0
        tracks = list
      } else {
        let p = NSSavePanel()
        p.allowedContentTypes = [.json]
        p.nameFieldStringValue = "Tracks.json"
        if p.runModal() == .OK, let url = p.url {
          try JSONEncoder().encode(tracks).write(to: url, options: .atomic)
        }
      }
    } catch { self.error = error.localizedDescription }
  }
  func export(_ s: Studio) {
    playing = false
    let p = NSSavePanel()
    p.allowedContentTypes = [.quickTimeMovie]
    p.nameFieldStringValue = "Sequence.mov"
    guard p.runModal() == .OK, let url = p.url else { return }
    let count = Int(seconds * 24)
    let clip = tracks[index]
    let frames = (0..<count).map { i in
      clip.sample(Double(reverse ? count - 1 - i : i) / Double(count - 1), catalog: s.catalog)
    }
    let look = grade
    progress = 0
    movie = Task {
      defer {
        progress = nil
        movie = nil
      }
      do {
        try await MovieWriter().render(frames, url, look) { value in self.progress = value }
      } catch is CancellationError {} catch { self.error = error.localizedDescription }
    }
  }
}
actor MovieWriter {
  func render(
    _ frames: [StudySetup], _ url: URL, _ grade: Grade,
    progress: @MainActor @Sendable (Double) -> Void
  ) async throws {
    let temp = url.deletingLastPathComponent().appending(path: UUID().uuidString + ".mov")
    defer { try? FileManager.default.removeItem(at: temp) }
    let writer = try AVAssetWriter(outputURL: temp, fileType: .mov)
    defer { if writer.status == .writing { writer.cancelWriting() } }
    let w = min(3840, grade.width)
    let input = AVAssetWriterInput(
      mediaType: .video,
      outputSettings: [
        AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: w, AVVideoHeightKey: w / 2,
      ])
    let adaptor = AVAssetWriterInputPixelBufferAdaptor(
      assetWriterInput: input,
      sourcePixelBufferAttributes: [
        kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
        kCVPixelBufferWidthKey as String: w, kCVPixelBufferHeightKey as String: w / 2,
      ])
    guard writer.canAdd(input) else { throw Problem(error: "Unavailable movie encoder.") }
    writer.add(input)
    guard writer.startWriting() else { throw writer.error ?? Problem(error: "Cannot start movie.") }
    writer.startSession(atSourceTime: .zero)
    var prev: MTLTexture?
    for (i, frame) in frames.enumerated() {
      try Task.checkCancellation()
      while !input.isReadyForMoreMediaData {
        guard writer.status == .writing else {
          throw writer.error ?? Problem(error: "Encoding stopped.")
        }
        try await Task.sleep(for: .milliseconds(5))
      }
      let (_, image) = try await StudyWorker.shared.render(frame, technical: grade.glow < 0)
      try autoreleasepool {
        let texture = image.texture(width: w)
        guard
          let cg = image.fallback
            ?? texture.flatMap({
              StudyGPU.shared?.snapshot($0, width: w, style: grade, previous: prev)
            }),
          let pool = adaptor.pixelBufferPool
        else { throw Problem(error: "No video frame available.") }
        var buffer: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pool, &buffer)
        guard let buffer else { throw Problem(error: "Insufficient video memory.") }
        CVPixelBufferLockBaseAddress(buffer, [])
        let ctx = CGContext(
          data: CVPixelBufferGetBaseAddress(buffer), width: w, height: w / 2, bitsPerComponent: 8,
          bytesPerRow: CVPixelBufferGetBytesPerRow(buffer), space: CGColorSpaceCreateDeviceRGB(),
          bitmapInfo: CGBitmapInfo.byteOrder32Little.rawValue
            | CGImageAlphaInfo.premultipliedFirst.rawValue)
        ctx?.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: w / 2))
        CVPixelBufferUnlockBaseAddress(buffer, [])
        guard ctx != nil,
          adaptor.append(buffer, withPresentationTime: CMTime(value: Int64(i), timescale: 24))
        else { throw writer.error ?? Problem(error: "Cannot append frame.") }
        prev = grade.trail > 0 ? texture : nil
      }
      await progress(Double(i + 1) / Double(frames.count))
    }
    input.markAsFinished()
    await writer.finishWriting()
    guard writer.status == .completed else {
      throw writer.error ?? Problem(error: "Could not finish movie.")
    }
    if FileManager.default.fileExists(atPath: url.path) {
      _ = try FileManager.default.replaceItemAt(url, withItemAt: temp)
    } else {
      try FileManager.default.moveItem(at: temp, to: url)
    }
  }
}
private struct FilmFrame: View {
  @ObservedObject var monitor: StudyMonitor
  let grade: Grade
  var body: some View {
    VStack {
      ZStack {
        Color.black
        if let image = monitor.image {
          if let cg = image.fallback {
            Image(decorative: cg, scale: 1).resizable()
          } else {
            StudySurface(picture: image, monitor: monitor, style: grade)
          }
        }
      }.aspectRatio(2, contentMode: .fit).clipShape(.rect(cornerRadius: 12))
      if let frame = monitor.frame {
        Text(frame.metrics.prefix(2).map { $0.joined(separator: " ") }.joined(separator: "   ·   "))
          .font(.caption.monospacedDigit()).lineLimit(1)
      }
    }
  }
}
struct SequenceEditor: View {
  @EnvironmentObject var s: Studio
  @Environment(\.dismiss) var dismiss
  @ObservedObject var studio: SequenceStudio
  private var track: SequenceTrack { studio.tracks[studio.index] }
  private func play() async {
    if !studio.playing { return }
    if studio.position == (studio.reverse ? 0 : 1) { studio.position = studio.reverse ? 1 : 0 }
    var last = CACurrentMediaTime()
    while studio.playing && !Task.isCancelled {
      try? await Task.sleep(for: .milliseconds(16))
      if Task.isCancelled { return }
      let now = CACurrentMediaTime()
      let pos = studio.position + (studio.reverse ? -1 : 1) * (now - last) / studio.seconds
      last = now
      studio.position = max(0, min(1, pos))
      if pos >= 1 || pos <= 0 { studio.playing = false }
    }
  }
  private var toolbar: some View {
    HStack {
      Text("Time Machine").font(.title2.bold())
      Picker("Track", selection: $studio.index) {
        ForEach(studio.tracks.indices, id: \.self) { i in Text(studio.tracks[i].name).tag(i) }
      }.labelsHidden().frame(width: 150)
      Picker("Compare", selection: $studio.compare) {
        Text("Off").tag(Int?.none)
        ForEach(studio.tracks.indices, id: \.self) { i in
          Text(studio.tracks[i].name).tag(Optional(i))
        }
      }.frame(width: 202)
      Spacer()
      Menu("File") {
        Button("Remove selected track", role: .destructive) {
          studio.compare = nil
          let i = studio.index
          studio.index = 0
          studio.tracks.remove(at: i)
          studio.position = 0
          studio.refresh(s)
        }.disabled(studio.tracks.count <= 1)
        Divider()
        Button("Save tracks…") { studio.files(false) }
        Button("Open tracks…") {
          studio.files(true)
          studio.refresh(s)
        }
        Button("Export movie…") { studio.export(s) }
      }.fixedSize()
      Button("Done") { dismiss() }.keyboardShortcut(.cancelAction)
    }
  }
  private var shuttle: some View {
    VStack {
      HStack {
        Button("Rewind", systemImage: "backward.end.fill") {
          studio.playing = false
          studio.position = 0
        }
        Button("Reverse", systemImage: "backward.fill") {
          studio.reverse = true
          studio.playing = true
        }
        Button("Play", systemImage: studio.playing ? "pause.fill" : "play.fill") {
          studio.reverse = false
          studio.playing.toggle()
        }.keyboardShortcut(.space, modifiers: [])
        Slider(value: $studio.position, in: 0...1).accessibilityLabel("Time")
        Text(String(format: "%.2f s", studio.position * studio.seconds)).monospacedDigit()
        Picker("Duration", selection: $studio.seconds) {
          ForEach([2.0, 6, 12, 30], id: \.self) { t in Text("\(Int(t)) s").tag(t) }
        }.labelsHidden().frame(width: 75)
      }.labelStyle(.iconOnly)
      HStack {
        Text("\(track.keys.count) keys").foregroundStyle(.secondary)
        Button("Previous", systemImage: "backward.frame") {
          let n = Double(max(1, track.keys.count - 1))
          studio.position = max(0, (ceil(studio.position * n) - 1) / n)
        }.labelStyle(.iconOnly)
        Button("Next", systemImage: "forward.frame") {
          let n = Double(max(1, track.keys.count - 1))
          studio.position = min(1, (floor(studio.position * n) + 1) / n)
        }.labelStyle(.iconOnly)
        Button("Branch") {
          studio.branch(s.catalog)
          studio.refresh(s)
        }
        Button("Append current") {
          if let key = s.document.setup {
            studio.tracks[studio.index].keys.append(key)
            studio.position = 1
            studio.refresh(s)
          }
        }.disabled(
          track.keys.first?.study != s.document.setup?.study
            || (track.keys.first?.line == nil) != (s.document.setup?.line == nil)
            || track.keys.count >= 600)
        Button("Record edits", systemImage: "record.circle") {
          if let setup = s.document.setup {
            studio.add([setup])
            studio.recording = true
            dismiss()
          }
        }.disabled(studio.tracks.count >= 100)
        Spacer()
        Button("Apply frame") {
          s.restoreStudy(track.sample(studio.position, catalog: s.catalog))
          s.sceneTools.grade = studio.grade
          s.technical = false
          dismiss()
        }.keyboardShortcut(.defaultAction)
      }
    }
  }
  var body: some View {
    VStack(spacing: 12) {
      if studio.tracks.indices.contains(studio.index) {
        toolbar
        HStack {
          FilmFrame(monitor: studio.preview, grade: studio.grade)
          if studio.compare != nil { FilmFrame(monitor: studio.second, grade: studio.grade) }
        }.frame(maxHeight: .infinity)
        shuttle
        Divider()
        HStack {
          Text("Exposure")
          Slider(value: $studio.grade.ev, in: -4...4).frame(width: 108)
          Toggle("Auto", isOn: $studio.grade.auto)
          Toggle("HDR", isOn: $studio.grade.hdr).help(
            "Extended highlights on supported displays. Files use SDR."
          ).disabled(StudyGPU.shared?.extended == nil)
          Text("Bloom")
          Slider(value: $studio.grade.glow, in: 0...4)
          Text("Echo")
          Slider(value: $studio.grade.trail, in: 0...0.85)
          Picker("Export", selection: $studio.grade.width) {
            Text("HD").tag(1920)
            Text("4K").tag(3840)
            Text("8K still").tag(7680)
          }.labelsHidden().frame(width: 95)
          Button("Reset") { studio.grade = Grade() }
        }.font(.callout)
        if let error = studio.error { Text(error).foregroundStyle(.red) }
      }
    }.padding(18).frame(width: 810, height: 540)
      .disabled(studio.progress != nil)
      .overlay {
        if let progress = studio.progress {
          VStack {
            ProgressView(value: progress).frame(width: 240)
            Button("Cancel export") { studio.movie?.cancel() }
          }.padding().background(.regularMaterial, in: .rect(cornerRadius: 12))
        }
      }
      .onAppear {
        if let setup = s.document.setup {
          studio.begin(setup, s.catalog)
          studio.grade = s.sceneTools.grade
          studio.refresh(s)
        }
      }
      .onChange(of: studio.position) { studio.refresh(s) }
      .onChange(of: studio.compare) { studio.refresh(s) }
      .onChange(of: studio.index) { studio.refresh(s) }
      .task(id: studio.playing) { await play() }
      .onDisappear { studio.playing = false }
  }
}
