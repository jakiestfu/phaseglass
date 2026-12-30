import AppKit
#if DEBUG
  import Metal
#endif

struct RayPath {
  let a, b: CGPoint
  let r: LightRay
}

@MainActor final class LightRenderer {
  // Selection changes and pointer inspection reuse previously submitted rays.
  private struct Key: Equatable {
    let revision: Int, frame: CGRect, origin: CGPoint
    let scale, density: Double
    let dark, technical, reflections: Bool
  }
  private let metal = MetalLight()
  #if DEBUG
    // Headless bench previews use the same beam reconstruction and bloom as the live view.
    func snapshot(_ context: CGContext, view: BenchView, width: Int) -> CGImage? {
      let height = Int(ceil(view.bounds.height * 2))
      guard let metal else { return nil }
      let desc = MTLTextureDescriptor.texture2DDescriptor(
        pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
      desc.storageMode = .shared
      desc.usage = .renderTarget
      guard let texture = metal.device.makeTexture(descriptor: desc) else { return nil }
      metal.exportTarget = texture
      defer { metal.exportTarget = nil }
      view.wantsLayer = true
      _ = draw(context, view: view, studio: view.studio)
      guard accelerated, let overlay = CGContext(
        data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGBitmapInfo.byteOrder32Little.rawValue | CGImageAlphaInfo.premultipliedFirst.rawValue)
      else { return nil }
      texture.getBytes(overlay.data!, bytesPerRow: width * 4,
        from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
      return overlay.makeImage()
    }
  #endif
  private var previous: Key?
  private var accelerated = false
  private var paths: [RayPath] = []
  private var beams: [MetalLight.Beam] = []
  private var contacts: [MetalLight.Glint] = []
  private var linearPalette: [Double: SIMD3<Float>] = [:]
  private func radiance(_ nm: Double) -> SIMD3<Float> {
    if let value = linearPalette[nm] { return value }
    let value = Self.linear(color(nm))
    if linearPalette.count > 512 { linearPalette.removeAll(keepingCapacity: true) }
    linearPalette[nm] = value
    return value
  }
  private var palette: [Double: SIMD3<Float>] = [:]
  private func color(_ nm: Double) -> SIMD3<Float> {
    if let hit = palette[nm] { return hit }
    let c = lightColor(nm).usingColorSpace(.sRGB)!
    let value = SIMD3<Float>(Float(c.redComponent), Float(c.greenComponent), Float(c.blueComponent))
    if palette.count > 512 { palette.removeAll(keepingCapacity: true) }
    palette[nm] = value
    return value
  }

  // The spectrum chart and technical rays use the same illustrative sRGB
  // swatches. Convert them before integration and balance equal-energy white.
  private static func linear(_ c: SIMD3<Float>) -> SIMD3<Float> {
    func decode(_ x: Float) -> Float {
      x <= 0.04045 ? x / 12.92 : pow((x + 0.055) / 1.055, 2.4)
    }
    return SIMD3(decode(c.x), decode(c.y), decode(c.z))
  }
  private lazy var balance: SIMD3<Float> = {
    var sum = SIMD3<Float>.zero
    for nm in stride(from: 400, through: 700, by: 10) {
      sum += Self.linear(color(Double(nm)))
    }
    return SIMD3<Float>(repeating: 31) / sum
  }()

  func draw(_ cg: CGContext, view: BenchView, studio s: Studio) -> [RayPath] {
    let rect = view.bounds
    let density = view.window?.backingScaleFactor ?? 2
    let next = Key(
      revision: s.revision, frame: rect, origin: view.center, scale: view.factor, density: density,
      dark: view.dark, technical: s.technical, reflections: s.reflections)
    if previous != next {
      previous = next
      paths.removeAll(keepingCapacity: true)
      beams.removeAll(keepingCapacity: true)
      let items = s.document.items
      // A single camera exposure keeps relative power across emitters, branches
      // and wavelength bins. Never use the brightest pixel to set exposure.
      let reference = max(1e-20, s.report.readings.compactMap(\.average).max() ?? 1)
      let exposure = 14 * min(2.5, max(0.25, pow(reference, 0.16))) / reference
      contacts.removeAll(keepingCapacity: true)
      let visible = rect.insetBy(dx: -48, dy: -48)
      let origin = view.screen(.zero)
      let k = view.factor
      for r in s.rays {
        if r.secondary == 1 && (!s.reflections || r.fraction < 1e-4) { continue }
        let a = origin + CGPoint(x: r.x * k, y: r.y * k)
        let len =
          r.distance < 0
          ? hypot(rect.width, rect.height) + (a - CGPoint(x: rect.midX, y: rect.midY)).length
          : r.distance * k
        let b = a + CGPoint(x: r.dx, y: r.dy) * len
        let box = CGRect(
          x: min(a.x, b.x), y: min(a.y, b.y), width: abs(a.x - b.x) + 1, height: abs(a.y - b.y) + 1)
        if !box.intersects(visible) { continue }
        paths.append(RayPath(a: a, b: b, r: r))
        let source = items[Int(r.source)]
        let ends = SIMD4(Float(a.x), Float(a.y), Float(b.x), Float(b.y))
        if next.technical {
          let white = r.launch == 1 && source.white
          if white && r.nm > 401 { continue }
          let tint = white ? SIMD3<Float>(repeating: 1) : color(r.nm)
          beams.append(
            .init(
              endpoints: ends, color: SIMD4(tint, Float(0.86 * pow(r.fraction, 0.44))),
              profile: .zero))
          continue
        }
        let rgb = radiance(r.nm) * (source.white ? balance : SIMD3(repeating: 1))
        let power = Float(r.watts * exposure)
        let pitch = SIMD4(
          Float(k * r.samplePitch), Float(k * r.spectralPitch),
          Float(r.sampleAngle), Float(r.spectralAngle))
        beams.append(.init(endpoints: ends, color: SIMD4(rgb, power), profile: pitch))
        // Surface response is confined to the illuminated face. The far end
        // of an escaped ray and the open part of a slit have no contact.
        func glint(_ point: CGPoint, _ n: CGPoint, _ e: Item) {
          guard visible.contains(point), power > 0.00001 else { return }
          let tangent = CGPoint(x: -n.y, y: n.x)
          let center = (view.screen(e.at) - point).dot(tangent)
          var halfLength = e.height * k
          var gain: Float = 1.1
          var spread: Float = 6.0
          switch e.kind {
          case .source:
            halfLength = max(5.5, halfLength + 1.7)
            spread = 2.4
          case .detector: gain = 2.2
          case .prism: halfLength = e.size * k / 2
          case .guide: if abs(n.dot(e.tangent)) > 0.5 { halfLength = e.size * k / 2 }
          case .lens: gain = 0.54
          case .aperture: spread = 1.6
          default: break
          }
          // Project the reconstruction kernel onto the actual face. A wide
          // collimated beam should illuminate it continuously between samples.
          let t = e.kind == .source ? 0 : len
          let delta = hypot(
            r.samplePitch * k + t * r.sampleAngle, r.spectralPitch * k + t * r.spectralAngle)
          let cosine = max(1e-8, abs(r.dx * n.x + r.dy * n.y))
          let blur = min(7, Float(0.58 * delta / cosine))
          contacts.append(
            .init(
              face: SIMD4(Float(point.x), Float(point.y), Float(n.x), Float(n.y)),
              extent: SIMD4(Float(center), Float(halfLength), spread, blur),
              color: SIMD4(rgb, power * gain)))
        }
        if r.launch == 1 { glint(a, source.axis, source) }
        if r.contact == 1 {
          glint(b, CGPoint(x: r.normalX, y: r.normalY), items[Int(r.hit)])
        }
      }
      if let metal, let parent = view.layer {
        if metal.layer.superlayer !== parent { parent.addSublayer(metal.layer) }
        accelerated = metal.render(
          beams, contacts: contacts, size: rect.size, scale: density, dark: view.dark,
          technical: s.technical)
        metal.layer.isHidden = !accelerated
      }
    }
    if !accelerated {
      for path in paths {
        let r = path.r
        line(
          cg, path.a, path.b, 1,
          lightColor(r.nm).withAlphaComponent(0.25 + 0.75 * sqrt(r.fraction)).cgColor)
      }
      FrameMeter.shared.frame(CACurrentMediaTime())
    }
    return paths
  }
}
