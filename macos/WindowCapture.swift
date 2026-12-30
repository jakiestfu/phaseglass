#if DEBUG
  import SwiftUI

  /// Render isolated native views for review, including the offscreen Metal pass.
  /// Avoid capturing the desktop, other apps or saved project names.
  @MainActor enum WindowCapture {
    static func view(_ view: NSView, _ label: String) {
      view.layoutSubtreeIfNeeded()
      guard
        let rep = NSBitmapImageRep(
          bitmapDataPlanes: nil, pixelsWide: Int(view.bounds.width * 2),
          pixelsHigh: Int(view.bounds.height * 2), bitsPerSample: 8, samplesPerPixel: 4,
          hasAlpha: true,
          isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 32)
      else { return }
      rep.size = view.bounds.size
      let cg = NSGraphicsContext(bitmapImageRep: rep)!
      NSGraphicsContext.saveGraphicsState()
      NSGraphicsContext.current = cg
      NSColor(white: 0.125, alpha: 1).setFill()
      view.bounds.fill()
      NSGraphicsContext.restoreGraphicsState()
      view.cacheDisplay(in: view.bounds, to: rep)
      write(rep.cgImage!, label)
    }
    static func write(_ image: CGImage, _ label: String) {
      try! NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])!.write(
        to: URL(fileURLWithPath: "target/review-\(label).png"))
    }

    static func home(_ s: Studio, size: CGSize, name: String) {
      let prefs = UserDefaults(suiteName: UUID().uuidString)!
      let isLight = name == "small"
      let host = NSHostingView(
        rootView: LabHome(s: s).defaultAppStorage(prefs).frame(
          width: size.width, height: size.height
        )
        .background(Color(nsColor: .windowBackgroundColor)).environment(
          \.colorScheme, isLight ? .light : .dark))
      host.appearance = NSAppearance(named: isLight ? .aqua : .darkAqua)
      host.frame = CGRect(origin: .zero, size: size)
      view(host, name)
    }

    static func bench(_ view: BenchView) {
      let size = view.bounds.size
      let width = Int(ceil(size.width * 2))
      let height = Int(ceil(size.height * 2))
      let context = CGContext(
        data: nil, width: width, height: height, bitsPerComponent: 8,
        bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGBitmapInfo.byteOrder32Little.rawValue
          | CGImageAlphaInfo.premultipliedFirst.rawValue)!
      context.scaleBy(x: 2, y: 2)
      context.setFillColor(gray: view.dark ? 0.06 : 1, alpha: 1)
      context.fill(view.bounds)
      context.saveGState()
      context.translateBy(x: 0, y: size.height)
      context.scaleBy(x: 1, y: -1)
      for (i, item) in view.studio.document.items.enumerated() {
        view.drawPart(context, item, i, false)
      }
      context.restoreGState()
      let light = LightRenderer().snapshot(context, view: view, width: width)!
      context.draw(light, in: view.bounds)
      let tools = view.studio.measurements
      let layer = ImageRenderer(
        content: MeasurementLayer(tools: tools, bench: true, interactive: false)
          .overlay(alignment: .top) { InstrumentStrip(tools: tools) }
          .frame(width: size.width, height: size.height).environment(\.colorScheme, .dark))
      layer.scale = 2
      context.draw(layer.cgImage!, in: view.bounds)
      write(context.makeImage()!, "bench")
    }
  }
#endif
