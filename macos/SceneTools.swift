import SwiftUI
import UniformTypeIdentifiers

struct SceneReference {
  let setup: StudySetup
  let image: StudyPicture
  var frame: StudyReadout? = nil
}
@MainActor final class SceneTools: ObservableObject {
  @Published var grade = Grade()
  @Published var zoom = 1.0
  @Published var offset = CGSize.zero
  @Published var moving = false
  @Published var reference: SceneReference?
  @Published var divider = 0.5
  @Published var low: Double?
  @Published var high: Double?
  @Published var loop = true
  func resetRange() {
    low = nil
    high = nil
  }
  func resetCamera() {
    zoom = 1
    offset = .zero
    moving = false
  }
  func pin(_ monitor: StudyMonitor) {
    if let setup = monitor.rendered, let image = monitor.image {
      reference = SceneReference(setup: setup, image: image, frame: monitor.frame)
      divider = 0.5
    }
  }
  func export(_ monitor: StudyMonitor, in s: Studio) {
    guard let image = monitor.image else { return }
    monitor.pause(s)
    let panel = NSSavePanel()
    panel.allowedContentTypes = [.png]
    panel.nameFieldStringValue = s.title + ".png"
    guard panel.runModal() == .OK, let url = panel.url else { return }
    guard
      let cg = image.fallback
        ?? image.texture(width: grade.width).flatMap({
          StudyGPU.shared?.snapshot($0, width: grade.width, style: s.technical ? .technical : grade)
        }
        ),
      let data = NSBitmapImageRep(cgImage: cg).representation(using: .png, properties: [:])
    else {
      s.errorMessage = "Could not render the study snapshot."
      return
    }
    do { try data.write(to: url, options: .atomic) } catch {
      s.errorMessage = error.localizedDescription
    }
  }
}
extension StudySetup {
  var paintable: Bool {
    [
      "microwave", "waveguide", "crystal", "evanescent", "antenna", "resonator", "diffraction",
      "tirfield", "wake", "shear", "convection", "foil", "smoke", "vortexflow", "channel", "room",
    ].contains(study)
  }
  var thermal: Bool { ["paint", "cooling", "junction", "strain"].contains(study) }
  var hasSection: Bool {
    thermal || ["charges", "magnet", "solenoid", "camera", "caustic", "reflector"].contains(study)
  }
  var sensor: Int? {
    switch study {
    case "camera", "caustic": return 0
    case "reflector": return 2
    default: return nil
    }
  }
}
struct TimelineButton: View {
  @EnvironmentObject var s: Studio
  @ObservedObject var timeline: SequenceStudio
  let monitor: StudyMonitor
  var body: some View {
    Button(
      timeline.recording ? "Stop recording" : "Time Machine",
      systemImage: timeline.recording ? "stop.circle.fill" : "clock.arrow.circlepath"
    ) {
      monitor.pause(s)
      s.panel = .timeline
    }.foregroundStyle(timeline.recording ? Color.red : Color.primary)
      .help(
        timeline.recording
          ? "Stop recording and view timeline (⇧⌘K)" : "Time Machine and rendering (⇧⌘K)")
  }
}
struct SceneButtons: View {
  @EnvironmentObject var s: Studio
  @ObservedObject var tools: SceneTools
  let monitor: StudyMonitor
  let setup: StudySetup
  var body: some View {
    HStack(spacing: 12) {
      TimelineButton(timeline: s.timeline, monitor: monitor)
      if setup.line != nil {
        Button(
          "Follow bunch",
          systemImage: setup.follow == nil
            ? "location.viewfinder" : "waveform.path"
        ) {
          monitor.pause(s)
          monitor.parameter = 0
          var next = setup
          next.follow = setup.follow == nil ? [0.16, 315] : nil
          s.adjust(next)
        }.help(
          setup.follow == nil
            ? "Follow a bunch from the gun to the undulator" : "Return to the FEL output")
      }
      if setup.hasSection {
        Button("Cross-section", systemImage: "rectangle.split.1x2") {
          monitor.pause(s)
          var n = setup
          n.section = setup.section == nil ? 0.5 : nil
          if n.section != nil && setup.thermal && setup.mode == 2 { n.mode = 0 }
          s.adjust(n)
        }.foregroundStyle(setup.section == nil ? Color.secondary : Color.accentColor)
          .help(
            setup.sensor == nil
              ? "Drag a horizontal section through the field"
              : "Show the sensor spot and drag horizontally to change its position")
      }
      Button(
        "Compare",
        systemImage: tools.reference == nil ? "rectangle.split.2x1" : "rectangle.split.2x1.fill"
      ) {
        if tools.reference == nil { tools.pin(monitor) } else { tools.reference = nil }
      }.help("Pin this frame and drag the divider to compare")
      Menu {
        Button("Time Machine & Rendering…") {
          monitor.pause(s)
          s.panel = .timeline
        }
        if let ref = tools.reference {
          Button("Restore reference") {
            monitor.pause(s)
            s.adjust(ref.setup)
            tools.reference = nil
          }
          Button("Swap reference and live") {
            monitor.pause(s)
            tools.pin(monitor)
            s.adjust(ref.setup)
          }
          Button("Update reference") { tools.pin(monitor) }
          Divider()
        }
        Button("Zoom in", systemImage: "plus.magnifyingglass") {
          tools.zoom = min(tools.zoom * 1.3, 5)
        }
        Button("Zoom out", systemImage: "minus.magnifyingglass") {
          tools.zoom = max(1, tools.zoom / 1.3)
        }
        Toggle("Pan by dragging", isOn: $tools.moving)
        Button("Reset camera") { tools.resetCamera() }
        Divider()
        if setup.paintable, !(setup.marks ?? []).isEmpty || setup.stroke != nil {
          Button("Clear drawing") {
            var n = setup
            n.marks = nil
            n.stroke = nil
            s.adjust(n)
          }
        }
        if setup.thermal && setup.stroke != nil {
          Button("Restore sample path") {
            var n = setup
            n.stroke = nil
            s.adjust(n)
          }
        }
        Button("Export scene as PNG…", systemImage: "square.and.arrow.up") {
          tools.export(monitor, in: s)
        }
      } label: {
        Image(systemName: "ellipsis.circle")
      }
      .menuIndicator(.hidden).fixedSize().help("Camera, comparison and image export")
      Button("Presentation", systemImage: "arrow.up.left.and.arrow.down.right") {
        s.presenting = true
      }.help("Hide interface · Escape to return")
    }.labelStyle(.iconOnly).buttonStyle(.plain).foregroundStyle(.secondary)
  }
}
struct StudyCanvas: View {
  @EnvironmentObject var s: Studio
  @ObservedObject var tools: SceneTools
  @ObservedObject var monitor: StudyMonitor
  let lab: Study
  let setup: StudySetup
  @State private var drag: StudySetup?
  @State private var originalOffset = CGSize.zero
  @State private var startZoom: Double?
  @State private var intent = ""
  @State private var charge = 2
  @State private var path = [[Double]]()
  @ViewBuilder func layer(_ picture: StudyPicture?, live: Bool = true) -> some View {
    if let image = picture?.fallback {
      let original = Image(decorative: image, scale: 1).resizable().interpolation(.high)
      original.overlay {
        if !s.technical { original.blur(radius: 5).opacity(0.22).blendMode(.plusLighter) }
      }.compositingGroup()
    } else {
      StudySurface(
        picture: picture, monitor: live ? monitor : nil,
        style: s.technical ? Grade.technical : tools.grade)
    }
  }
  // Store pan in fractions of the unscaled viewport for resizing and shared setups.
  func panOffset(_ size: CGSize) -> CGSize {
    panning(size, CGSize(width: tools.offset.width * size.width, height: tools.offset.height * size.height))
  }
  func panning(_ size: CGSize, _ d: CGSize) -> CGSize {
    let x = size.width * (tools.zoom - 1) / 2
    let y = size.height * (tools.zoom - 1) / 2
    return CGSize(width: min(x, max(-x, d.width)), height: min(y, max(-y, d.height)))
  }
  func manipulate(_ size: CGSize) -> some Gesture {
    DragGesture(minimumDistance: 0).onChanged { event in
      guard size.width > 0 && size.height > 0 else { return }
      let off = panOffset(size)
      @MainActor func unit(_ pt: CGPoint) -> CGPoint {
        CGPoint(
          x: max(0, min(1, 0.5 + ((pt.x - off.width) / size.width - 0.5) / tools.zoom)),
          y: max(0, min(1, 0.5 + ((pt.y - off.height) / size.height - 0.5) / tools.zoom)))
      }
      let pt = unit(event.location)
      if intent.isEmpty {
        let a = unit(event.startLocation)
        if tools.reference != nil && abs(event.startLocation.x - tools.divider * size.width) < 22 {
          intent = "compare"
        } else if tools.moving || NSEvent.modifierFlags.contains(.option) {
          intent = "pan"
          originalOffset = off
        } else {
          intent = "edit"
          monitor.pause(s)
          s.beginEdit()
          drag = setup
          path = []
          if setup.study == "charges" {
            let dist = { (i: Int) -> Double in
              hypot(240 * (a.x - 0.5) - setup.values[i], 120 * (0.5 - a.y) - setup.values[i + 1])
            }
            charge = dist(2) < dist(4) ? 2 : 4
          }
        }
      }
      if intent == "compare" {
        tools.divider = min(0.98, max(0.02, event.location.x / size.width))
        return
      }
      if intent == "pan" {
        let shift = panning(
          size,
          CGSize(
            width: originalOffset.width + event.translation.width,
            height: originalOffset.height + event.translation.height))
        tools.offset = CGSize(width: shift.width / size.width, height: shift.height / size.height)
        return
      }
      guard var next = drag else { return }
      func put(_ i: Int, _ x: Double) { next.values[i] = lab.controls[i].quantize(x) }
      if next.follow != nil {
        next.follow?[0] = min(1, max(0, (pt.x * 960 - 88) / 784))
      } else if next.section != nil {
        if let i = next.sensor {
          let c = lab.controls[i]
          put(i, c.min + pt.x * (c.max - c.min))
          next.section = pt.x
        } else {
          next.section = pt.y
        }
      } else if next.thermal || next.paintable {
        guard next.paintable || next.mode != 2 else { return }
        if let last = path.last, hypot(pt.x - last[0], pt.y - last[1]) < 0.003 { return }
        if path.count >= 512 { path = stride(from: 0, to: path.count, by: 2).map { path[$0] } }
        path.append([pt.x, pt.y])
        if next.paintable {
          var marks = next.marks ?? []
          if marks.count < 64 {
            marks.append(
              Mark(tool: next.study == "room" ? 0 : Int(next.values.last ?? 0), path: path))
            next.marks = marks
          }
        } else {
          next.stroke = path
        }
      } else if ["einstein", "starlens"].contains(next.study) {
        put(0, (pt.x - 0.5) * 960 / 126)
        put(1, (pt.y - 0.5) * 480 / 126)
      } else if next.mode > 0, lab.modes.contains("Spectrometer") {
        let n = lab.controls.count
        put(n - 1, (pt.x * 960 - 40) / 8.8)
        put(n - 4, 30 * pow(2000, 1 - pt.y))
      } else if lab.drag_axes {
        for (i, position) in [pt.x, 1 - pt.y].enumerated() {
          let c = lab.controls[i]
          put(i, c.min + position * (c.max - c.min))
        }
      } else if next.study == "charges" {
        put(charge, 240 * (pt.x - 0.5))
        put(charge + 1, 120 * (0.5 - pt.y))
      } else if next.study == "magnet" {
        put(0, atan2(0.5 - pt.y, 2 * (pt.x - 0.5)) * 180 / Double.pi)
      } else if next.study == "solenoid" {
        put(2, abs(0.5 - pt.y) * 120)
        put(3, abs(pt.x - 0.5) * 480)
      } else if next.study == "fodo" || next.study == "steering" {
        put(0, (pt.x * 960 - 96) / 7.68)
      } else if next.study == "ring" {
        let tilt = next.mode == 1 ? 1 : sin(next.values[3] * Double.pi / 180)
        let degrees = atan2((0.5 - pt.y) / tilt, (pt.x - 0.5) * 2) * 180 / Double.pi
        put(0, degrees < 0 ? degrees + 360 : degrees)
      } else if next.study == "astigmatism" {
        put(0, pt.x * 400)
      } else if let i = lab.controls.firstIndex(where: { $0.name == "Orbit" }) {
        put(i, next.values[i] + event.translation.width * 0.55)
        put(i + 1, next.values[i + 1] - event.translation.height * 0.35)
      }
      s.adjust(next)
    }.onEnded { _ in
      if drag != nil { s.endEdit() }
      drag = nil
      intent = ""
      path = []
    }
  }
  var body: some View {
    GeometryReader { proxy in
      let size = proxy.size
      let delta = panOffset(size)
      ZStack {
        Color(red: 0.018, green: 0.024, blue: 0.04)
        // Subscribe the Metal view before the first result arrives.
        layer(monitor.image).scaleEffect(tools.zoom).offset(delta)
        if monitor.image != nil {
          if let ref = tools.reference {
            layer(ref.image, live: false).scaleEffect(tools.zoom).offset(delta)
              .mask(alignment: .leading) { Rectangle().frame(width: size.width * tools.divider) }
            Rectangle().fill(.white.opacity(0.9)).frame(width: 1).offset(
              x: size.width * (tools.divider - 0.5))
            Image(systemName: "arrow.left.and.right").font(.caption2.bold()).padding(6).background(
              .regularMaterial, in: Circle()
            ).offset(x: size.width * (tools.divider - 0.5))
            HStack {
              Text("Pinned")
              Spacer()
              Text("Live")
            }.font(.caption.bold()).foregroundStyle(.white).padding(12).frame(
              maxHeight: .infinity, alignment: .top)
          }
          if let section = setup.section, setup.sensor == nil {
            Rectangle().fill(.white.opacity(0.78)).frame(height: 1).offset(
              y: (section - 0.5) * size.height * tools.zoom + delta.height)
          }
        } else {
          ProgressView().controlSize(.small)
        }
      }.frame(width: size.width, height: size.height)
        .clipShape(.rect(cornerRadius: 12))
        .contentShape(Rectangle()).gesture(manipulate(size))
        .simultaneousGesture(
          MagnifyGesture().onChanged { event in
            if startZoom == nil { startZoom = tools.zoom }
            tools.zoom = min(5, max(1, (startZoom ?? 1) * event.magnification))
          }.onEnded { _ in
            startZoom = nil
            tools.offset = panning(CGSize(width: 1, height: 1), tools.offset)
          }
        )
        .overlay { MeasurementLayer(tools: s.measurements, zoom: tools.zoom, delta: delta) }
        .accessibilityLabel(lab.name + " simulation")
    }
  }
}
