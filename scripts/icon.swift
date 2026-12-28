// Render the optical P directly at each app-icon scale. All paths share a
// top-left origin on a 100 point plate, including the full-bleed logo.
import AppKit

let directory = URL(fileURLWithPath: CommandLine.arguments[1])
let space = CGColorSpace(name: CGColorSpace.sRGB)!

func color(_ rgb: Int, _ a: CGFloat = 1) -> CGColor {
  CGColor(
    colorSpace: space,
    components: [
      CGFloat(rgb >> 16) / 255, CGFloat(rgb >> 8 & 255) / 255, CGFloat(rgb & 255) / 255, a,
    ])!
}

func render(_ pixels: Int, full: Bool = false) -> Data {
  let c = CGContext(
    data: nil, width: pixels, height: pixels, bitsPerComponent: 8, bytesPerRow: 0,
    space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  let side = CGFloat(pixels)
  let inset = full ? 0 : (side * 0.09).rounded()
  let scale = (side - 2 * inset) / 100
  c.translateBy(x: inset, y: side - inset)
  c.scaleBy(x: scale, y: -scale)
  let small = pixels <= 32
  func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: x, y: y) }
  func clipped(_ path: CGPath, _ draw: () -> Void) {
    c.saveGState()
    c.addPath(path)
    c.clip(using: .evenOdd)
    draw()
    c.restoreGState()
  }
  func wash(_ colors: [Int], _ start: CGPoint, _ end: CGPoint) {
    let g = CGGradient(
      colorsSpace: space, colors: colors.map { color($0) } as CFArray, locations: nil)!
    c.drawLinearGradient(
      g, start: start, end: end, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
  }
  func light(_ center: CGPoint, _ radius: CGFloat, _ rgb: Int, _ alpha: CGFloat) {
    let g = CGGradient(
      colorsSpace: space,
      colors: [
        color(rgb, alpha), color(rgb, alpha * 0.32),
        color(rgb, 0),
      ] as CFArray, locations: nil)!
    c.drawRadialGradient(
      g, startCenter: center, startRadius: 0, endCenter: center, endRadius: radius, options: [])
  }
  func edge(_ path: CGPath, _ width: CGFloat, _ rgb: Int, _ alpha: CGFloat) {
    c.addPath(path)
    c.setLineWidth(width)
    c.setStrokeColor(color(rgb, alpha))
    c.strokePath()
  }
  let radius: CGFloat = full ? 0 : 22
  let plate = CGPath(
    roundedRect: CGRect(x: 0, y: 0, width: 100, height: 100),
    cornerWidth: radius, cornerHeight: radius, transform: nil)
  if !full && !small {
    c.saveGState()
    c.setShadow(offset: CGSize(width: 0, height: -scale), blur: 1.9 * scale, color: color(0, 0.32))
    c.addPath(plate)
    c.fillPath()
    c.restoreGState()
  }
  clipped(plate) {
    wash([0x18263f, 0x070d21, 0x040619], pt(10, 0), pt(61, 90))
    light(pt(30, 44), 50, 0x0362ad, 0.45)
    light(pt(63, 60), 40, 0x5633ce, 0.4)
    // The counter is a clear aperture, enlarged at the two smallest sizes.
    let p = CGMutablePath()
    p.move(to: pt(20, 88))
    p.addLine(to: pt(20, 38))
    p.addCurve(to: pt(48, 12), control1: pt(20, 21), control2: pt(31, 12))
    p.addLine(to: pt(54, 12))
    p.addCurve(to: pt(83, 40), control1: pt(72, 12), control2: pt(83, 23))
    p.addCurve(to: pt(53, 68), control1: pt(83, 57), control2: pt(71, 68))
    p.addLine(to: pt(41, 68))
    p.addCurve(to: pt(20, 88), control1: pt(41, 81), control2: pt(31, 88))
    p.closeSubpath()
    let d: CGFloat = small ? 2 : 0
    p.move(to: pt(41 - d, 49 + d))
    p.addLine(to: pt(41 - d, 40))
    p.addCurve(to: pt(51, 30 - d), control1: pt(41 - d, 34 - d), control2: pt(45, 30 - d))
    p.addLine(to: pt(53, 30 - d))
    p.addCurve(to: pt(64 + d, 40), control1: pt(60 + d, 30 - d), control2: pt(64 + d, 34))
    p.addCurve(to: pt(53, 49 + d), control1: pt(64 + d, 46 + d), control2: pt(60, 49 + d))
    p.closeSubpath()
    clipped(p) {
      wash([0xf0ffff, 0x65f5ff, 0x15aafc, 0x1856c3, 0x8edfff], pt(33, 12), pt(54, 82))
      if !small {
        // A cool inner reflection follows the curved entrance face.
        let inner = CGMutablePath()
        inner.move(to: pt(18, 81))
        inner.addCurve(to: pt(77, 19), control1: pt(24, 24), control2: pt(42, 7))
        inner.addLine(to: pt(90, 80))
        inner.closeSubpath()
        clipped(inner) {
          wash([0xffffff, 0x91eaff, 0x2470de, 0x032c7a, 0x00bcff], pt(42, 18), pt(58, 50))
          light(pt(36, 43), 21, 0x19efff, 0.93)
        }
        edge(inner, 0.54, 0xe5ffff, 0.8)
        light(pt(23, 32), 14, 0xffffff, 0.86)
        light(pt(78, 34), 20, 0x696fff, 1)
      }
      // A fan of nested arcs joins the tip of the stem to the bowl.
      // Their shared focus gives the lower rim its narrow spectral caustic.
      func arc(_ depth: CGFloat) -> CGPath {
        let path = CGMutablePath()
        path.move(to: pt(20, 88))
        path.addCurve(
          to: pt(85, 22), control1: pt(23 + depth * 13, 31 + depth * 37),
          control2: pt(84 + depth * 2, 62 + depth * 21))
        path.addLine(to: pt(100, 105))
        path.addLine(to: pt(14, 105))
        path.closeSubpath()
        return path
      }
      clipped(arc(0)) {
        wash([0xfaffff, 0x8cecff, 0x4674fc, 0x7552ff, 0xec7dff], pt(24, 78), pt(75, 48))
        light(pt(47, 51), 21, 0x00afff, 0.94)
      }
      if !small {
        clipped(arc(0.34)) {
          wash([0x74efff, 0x2264e9, 0x25239b, 0x8038d9, 0xff588f], pt(25, 86), pt(80, 51))
          light(pt(42, 67), 13, 0x3bdbff, 0.95)
          light(pt(75, 59), 18, 0xff8246, 0.95)
        }
        clipped(arc(0.73)) {
          wash([0xdeffff, 0x1ca5ff, 0x736dff, 0xff78d1, 0xffcf64], pt(29, 81), pt(78, 57))
        }
        edge(arc(0.73), 0.48, 0xfffee4, 0.86)
        edge(arc(0.34), 0.35, 0xcffaff, 0.8)
        edge(arc(0), 0.95, 0xffffff, 0.94)
        edge(p, 1.6, 0xb3f4ff, 0.47)
        edge(p, 0.62, 0xffffff, 0.8)
        light(pt(25, 70), 9, 0xecfeff, 0.92)
        light(pt(64, 45), 8, 0xffecff, 0.98)
      }
    }
    if !full {
      edge(plate, 0.86, 0xffffff, 0.24)
    }
  }
  return NSBitmapImageRep(cgImage: c.makeImage()!).representation(using: .png, properties: [:])!
}
for size in [16, 32, 128, 256, 512] {
  for scale in [1, 2] {
    let data = render(size * scale)
    try data.write(
      to: directory.appendingPathComponent("icon_\(size)x\(size)\(scale == 2 ? "@2x" : "").png"))
  }
}
if CommandLine.arguments.contains("--refresh") {
  try render(512).write(to: URL(fileURLWithPath: "assets/AppIcon.png"))
  try render(1024, full: true).write(to: URL(fileURLWithPath: "assets/Phaseglass.png"))
}
