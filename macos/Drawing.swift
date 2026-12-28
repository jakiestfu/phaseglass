import AppKit

// Display palette only. The solver operates on wavelength and radiant power.
func lightColor(_ nm: Double) -> NSColor {
  let anchors: [(Double, Double, Double, Double)] = [
    (400, 0.46, 0.055, 1), (438, 0.23, 0.14, 1), (466, 0.012, 0.36, 1),
    (485, 0.01, 0.86, 1), (508, 0.01, 1, 0.46), (530, 0.12, 1, 0.055),
    (556, 0.65, 1, 0.015), (580, 1, 0.86, 0.01), (596, 1, 0.46, 0.006),
    (623, 1, 0.12, 0.01), (655, 1, 0.015, 0.03), (701, 0.97, 0.005, 0.085),
  ]
  for (a, b) in zip(anchors, anchors.dropFirst()) where nm <= b.0 {
    let t = max(0, (nm - a.0) / (b.0 - a.0))
    return NSColor(
      srgbRed: a.1 + (b.1 - a.1) * t, green: a.2 + (b.2 - a.2) * t, blue: a.3 + (b.3 - a.3) * t,
      alpha: 1)
  }
  return .white
}

func gray(_ value: Double, _ a: Double = 1) -> CGColor { CGColor(gray: value, alpha: a) }
func line(_ cg: CGContext, _ a: CGPoint, _ b: CGPoint, _ width: Double, _ color: CGColor) {
  cg.setLineWidth(width)
  cg.setStrokeColor(color)
  cg.move(to: a)
  cg.addLine(to: b)
  cg.strokePath()
}
private func gradient(_ colors: [CGColor]) -> CGGradient {
  CGGradient(
    colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: colors as CFArray, locations: nil)!
}

extension BenchView {
  func backdrop(_ cg: CGContext, _ technical: Bool) {
    // The illumination behind the bench is independent of the camera,
    // optics and hover state. Cache at exactly the current backing scale.
    let scale = window?.backingScaleFactor ?? 1
    func paint(_ context: CGContext) {
      // Let the window material show through at every edge. Only the
      // backing fades; the Metal light and drawn instruments stay intact.
      let ink = dark ? 0.045 : 1.0
      let grad = gradient([
        gray(dark ? 0.064 : 1), gray(ink, 0.94), gray(ink, 0.8),
        gray(ink, 0.42), gray(ink, 0),
      ])
      context.saveGState()
      context.translateBy(x: bounds.midX, y: bounds.midY)
      context.scaleBy(x: bounds.width / 2, y: bounds.height / 2)
      context.drawRadialGradient(
        grad, startCenter: .zero, startRadius: 0.16, endCenter: .zero, endRadius: 1,
        options: .drawsBeforeStartLocation)
      context.restoreGState()
    }
    let size = bounds.size
    if backgroundImage?.size != size || backgroundImage?.scale != scale
      || backgroundImage?.dark != dark
    {
      backgroundImage = nil
      if !inLiveResize, size.width > 0, size.height > 0,
        let bitmap = CGContext(
          data: nil, width: Int(ceil(size.width * scale)), height: Int(ceil(size.height * scale)),
          bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
      {
        bitmap.scaleBy(x: scale, y: scale)
        paint(bitmap)
        if let image = bitmap.makeImage() { backgroundImage = (size, scale, dark, image) }
      }
    }
    if let backgroundImage { cg.draw(backgroundImage.image, in: bounds) } else { paint(cg) }
    if technical {
      var spacing = pow(10, ceil(log10(19 / factor))) * factor
      if spacing > 95 { spacing /= 5 } else if spacing > 48 { spacing /= 2 }
      let origin = screen(.zero)
      let color = gray(dark ? 1 : 0, 0.085)
      for x in stride(
        from: origin.x.truncatingRemainder(dividingBy: spacing), through: bounds.width, by: spacing)
      {
        line(cg, CGPoint(x: x, y: 0), CGPoint(x: x, y: bounds.height), 0.65, color)
      }
      for y in stride(
        from: origin.y.truncatingRemainder(dividingBy: spacing), through: bounds.height, by: spacing
      ) {
        line(cg, CGPoint(x: 0, y: y), CGPoint(x: bounds.width, y: y), 0.65, color)
      }
      let a = CGPoint(x: 26, y: bounds.height - 87)
      let b = a + CGPoint(x: 2 * spacing, y: 0)
      let tick = CGPoint(x: 0, y: 3)
      for (p, q) in [(a, b), (a - tick, a + tick), (b - tick, b + tick)] {
        line(cg, p, q, 1, gray(dark ? 0.8 : 0.25))
      }
      caption(String(format: "%.3g mm", spacing * 2000 / factor), b + CGPoint(x: 39, y: 0))
    }
  }

  func caption(_ text: String, _ p: CGPoint, _ hover: Bool = false) {
    let font =
      hover
      ? NSFont.monospacedDigitSystemFont(ofSize: 12, weight: .medium)
      : NSFont.systemFont(ofSize: 11.5, weight: .regular)
    let attrs: [NSAttributedString.Key: Any] = [
      .font: font, .foregroundColor: NSColor(white: dark ? 0.91 : 0.12, alpha: hover ? 1 : 0.70),
    ]
    let sz = text.size(withAttributes: attrs)
    let origin = CGPoint(
      x: max(9, min(p.x - sz.width / 2, bounds.width - sz.width - 9)), y: p.y - sz.height / 2)
    guard p.x > -5, p.x < bounds.width + 5 else { return }
    if hover {
      NSColor(white: dark ? 0.19 : 0.98, alpha: 0.97).setFill()
      NSBezierPath(
        roundedRect: CGRect(origin: origin, size: sz).insetBy(dx: -9, dy: -6), xRadius: 8,
        yRadius: 8
      ).fill()
    }
    text.draw(at: origin, withAttributes: attrs)
  }

  func drawPart(_ cg: CGContext, _ e: Item, _ i: Int, _ selected: Bool) {
    let c = screen(e.at)
    let h = max(2, e.height * factor)
    let w = e.size * factor * 0.5
    cg.saveGState()
    defer { cg.restoreGState() }
    cg.translateBy(x: c.x, y: c.y)
    cg.rotate(by: e.angle)
    cg.setLineJoin(.round)
    let outline = gray(dark ? 0.88 : 0.18, selected ? 0.98 : 0.68)
    func stroke(_ path: CGPath, _ color: CGColor, _ width: Double) {
      cg.addPath(path)
      cg.setStrokeColor(color)
      cg.setLineWidth(width)
      cg.strokePath()
    }
    func fill(_ path: CGPath, _ colors: [CGColor], _ start: CGPoint, _ end: CGPoint) {
      cg.saveGState()
      cg.addPath(path)
      cg.clip()
      cg.drawLinearGradient(
        gradient(colors), start: start, end: end,
        options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
      cg.restoreGState()
    }
    func point(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: x, y: y) }
    func bevel(_ path: CGPath, _ a: CGPoint, _ b: CGPoint, _ width: CGFloat = 1.0) {
      cg.saveGState()
      cg.addPath(path)
      cg.setLineWidth(width)
      cg.replacePathWithStrokedPath()
      cg.clip()
      let colors = [gray(1, 0.95), gray(1, 0.22), gray(0.35, 0.38), gray(1, 0.65), gray(1, 0.2)]
      cg.drawLinearGradient(
        gradient(colors), start: a, end: b,
        options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
      cg.restoreGState()
    }
    func body(_ rect: CGRect, _ radius: Double, vertical: Bool = true) {
      let path = CGPath(
        roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
      let corner = point(rect.minX, rect.minY)
      let end = point(rect.maxX, rect.maxY)
      let across = vertical ? point(rect.maxX, rect.minY) : point(rect.minX, rect.maxY)
      let material: [CGColor] =
        dark
        ? [
          gray(0.21), gray(0.41), gray(0.29), gray(0.215), gray(0.18), gray(0.14), gray(0.09),
          gray(0.2),
        ]
        : [gray(0.66), gray(0.85), gray(0.78), gray(0.75), gray(0.71), gray(0.62), gray(0.54)]
      cg.saveGState()
      cg.setShadow(offset: CGSize(width: 0, height: -2), blur: 5, color: gray(0, 0.26))
      cg.addPath(path)
      cg.setFillColor(gray(0.23))
      cg.fillPath()
      cg.restoreGState()
      fill(path, material, corner, across)
      stroke(path, gray(0, 0.34), 1.4)
      bevel(path, corner, end, 0.8)
    }
    // Low contrast in the clear bulk, high contrast only along the bevel.
    // Keep the large reflected panel aligned with the room as the optic turns.
    let glass: [CGColor] = [
      CGColor(srgbRed: 0.89, green: 0.95, blue: 1, alpha: 0.22),
      CGColor(srgbRed: 0.54, green: 0.69, blue: 0.81, alpha: 0.11),
      CGColor(srgbRed: 0.52, green: 0.70, blue: 0.90, alpha: 0.034),
      CGColor(srgbRed: 0.34, green: 0.49, blue: 0.64, alpha: 0.16),
      CGColor(srgbRed: 0.75, green: 0.85, blue: 1, alpha: 0.26),
    ]
    func polish(_ path: CGPath, _ rx: Double, _ ry: Double) {
      let a = point(-rx, -ry)
      let b = point(rx, ry)
      fill(path, glass, a, b)
      cg.saveGState()
      cg.addPath(path)
      cg.clip()
      let u = point(cos(e.angle + 0.39), -sin(e.angle + 0.39))
      let radius = abs(u.x) * rx + abs(u.y) * ry
      let sheen = [gray(1, 0.01), gray(1, 0.17), gray(1, 0.076), gray(1, 0.02), gray(1, 0)]
      fill(path, sheen, u * (-radius * 0.94), u * (radius * 0.32))
      fill(
        path, [gray(1, 0), gray(1, 0.045), gray(1, 0.11), gray(1, 0.01), gray(1, 0)],
        u * (radius * 0.19), u * (radius * 0.62))
      let rim = min(4.8, min(rx, ry) * 0.31)
      stroke(path, gray(0, 0.32), rim * 2.4)
      stroke(path, gray(1, 0.18), rim * 2.05)
      stroke(path, gray(0, 0.54), rim * 1.75)
      stroke(path, gray(1, 0.18), rim * 0.68)
      cg.restoreGState()
      stroke(path, gray(dark ? 1 : 0.13, selected ? 0.52 : 0.34), 0.8)
      bevel(path, a, b, 1)
    }
    switch e.kind {
    case .prism, .guide:
      let p = CGMutablePath()
      if e.kind == .prism {
        p.addLines(between: [point(0, -h), point(w, h / 2), point(-w, h / 2)])
      } else {
        p.addRect(CGRect(x: -w, y: -h, width: 2 * w, height: 2 * h))
      }
      p.closeSubpath()
      polish(p, w, h)
      let vertices =
        e.kind == .prism
        ? [point(0, -h), point(w, h / 2), point(-w, h / 2)]
        : [point(-w, -h), point(w, -h), point(w, h), point(-w, h)]
      let inset = min(4.8, min(w, h) * 0.26)
      let sx = e.kind == .prism ? 1 - 2 * inset / h : 1 - inset / w
      let sy = e.kind == .prism ? sx : 1 - inset / h
      for j in vertices.indices {
        let u = vertices[j]
        let v = vertices[(j + 1) % vertices.count]
        let start = point(u.x * sx, u.y * sy)
        let end = point(v.x * sx, v.y * sy)
        let facet = CGMutablePath()
        facet.addLines(between: [u, v, end, start])
        facet.closeSubpath()
        let edge = (v - u) * (1 / max(0.001, (v - u).length))
        let viewLight = point(cos(e.angle + 0.72), -sin(e.angle + 0.72))
        let spec = pow(abs(edge.dot(viewLight)), 4)
        fill(
          facet,
          [
            gray(1, 0.46), gray(1, 0.03), gray(1, 0.10 + spec * 0.42), gray(1, 0.01), gray(1, 0.24),
          ], u, v)
        bevel(facet, v, u, 0.65)
        line(cg, start, end, 0.55, gray(1, 0.12 + spec * 0.52))
      }
    case .source:
      // Machined housing, a recessed optical port and one status inset.
      let a = max(10, h + 5)
      body(CGRect(x: -51, y: -a, width: 49, height: 2 * a), min(7, a * 0.48), vertical: false)
      let z = max(3, a - 1)
      for x in [-35.5, -9.0] {
        line(cg, point(x, -z), point(x, z), 0.8, gray(0, 0.58))
        line(cg, point(x + 0.85, -z), point(x + 0.85, z), 0.7, gray(1, 0.31))
      }
      let collar = CGPath(
        roundedRect: CGRect(x: -8, y: -z, width: 6, height: 2 * z),
        cornerWidth: 1.8, cornerHeight: 1.8, transform: nil)
      fill(
        collar, [gray(0.2), gray(0.65), gray(0.29), gray(0.12), gray(0.36)], point(0, -z),
        point(0, z))
      let port = max(5.5, h + 1.7)
      let face = CGPath(
        roundedRect: CGRect(x: -6, y: -port, width: 6, height: port * 2), cornerWidth: 2,
        cornerHeight: 2, transform: nil)
      fill(face, [gray(0.24), gray(0.04), gray(0.11)], point(-6, 0), point(0, 0))
      bevel(face, point(-6, -port), point(0, port), 0.7)
      let tint = e.white ? gray(1) : lightColor(e.wavelength * 1e9).cgColor
      let dot = CGRect(x: -42, y: -1.4, width: 2.8, height: 2.8)
      cg.setFillColor(gray(0, 0.4))
      cg.fillEllipse(in: dot.insetBy(dx: -0.7, dy: -0.7))
      cg.setFillColor(tint)
      cg.fillEllipse(in: dot)
      line(cg, point(-1, -max(2, h)), point(-1, max(2, h)), 1.2, tint)
    case .lens:
      let p = CGMutablePath()
      let width = max(4, min(18, h * 0.15))
      let edge = e.focal > 0 ? 1.8 : width
      let mid = e.focal > 0 ? 2 * width : 6 - width
      p.move(to: point(-edge, -h))
      p.addQuadCurve(to: point(-edge, h), control: point(-mid, 0))
      p.addLine(to: point(edge, h))
      p.addQuadCurve(to: point(edge, -h), control: point(mid, 0))
      p.closeSubpath()
      polish(p, width, h)
      fill(
        p, [gray(1, 0), gray(1, 0.33), gray(1, 0.04), gray(1, 0)], point(-width, -h * 0.3),
        point(width, h * 0.15))
      // Conformal specular reflection on the curved rim.
      for sign in [-1.0, 1] {
        let curve = CGMutablePath()
        curve.move(to: point(sign * edge * 0.83, -h * 0.97))
        curve.addQuadCurve(
          to: point(sign * edge * 0.83, h * 0.97), control: point(sign * mid * 0.82, 0))
        bevel(curve, point(0, -h * 0.86), point(0, h * 0.90), 0.72)
      }
      if studio.technical {
        for sign in [-1.0, 1] {
          let x = e.focal * factor * sign
          line(cg, point(x, -5), point(x, 5), 1, outline)
          line(cg, point(x - 5, 0), point(x + 5, 0), 1, outline)
        }
      }
    case .mirror, .detector:
      let detector = e.kind == .detector
      let depth = detector ? 11.0 : 6.0
      body(CGRect(x: 0, y: -h, width: depth, height: 2 * h), min(3, h * 0.35))
      let z = max(1, h - 3)
      line(cg, point(2, -z), point(2, z), detector ? 3 : 1.8, gray(detector ? 0.08 : 0.95))
      line(cg, point(0, -z), point(0, z), 1, gray(1, 0.68))
      if detector && studio.technical {
        for j in -9...9 {
          let y = h * Double(j) / 10
          line(cg, point(j % 5 == 0 ? 4 : 7, y), point(10, y), 0.6, outline)
        }
      }
    case .doubleSlit: return
    case .aperture:
      let a = e.opening * factor / 2
      if h > a {
        for y in [-h, a] {
          body(CGRect(x: -5, y: y, width: 10, height: h - a), min(2.5, (h - a) / 2))
        }
      }
    case .splitter:
      let p = CGPath(
        roundedRect: CGRect(x: -4, y: -h, width: 8, height: 2 * h), cornerWidth: 1.4,
        cornerHeight: 1.4, transform: nil)
      polish(p, 4, h)
      line(cg, point(0, -h), point(0, h), 0.7, outline)
    }
    if selected && showHandle(e) {
      let radius = max(16, h) + 26
      let y = -radius
      cg.addArc(
        center: .zero, radius: radius, startAngle: -Double.pi / 2 - 13 / radius,
        endAngle: -Double.pi / 2 + 13 / radius, clockwise: false)
      cg.setStrokeColor(gray(dark ? 1 : 0, 0.46))
      cg.setLineWidth(1)
      cg.strokePath()
      cg.setFillColor(gray(dark ? 0.18 : 1))
      cg.fillEllipse(in: CGRect(x: -4.5, y: y - 4.5, width: 9, height: 9))
      cg.setStrokeColor(outline)
      cg.setLineWidth(1)
      cg.strokeEllipse(in: CGRect(x: -4.5, y: y - 4.5, width: 9, height: 9))
    }
  }
}
