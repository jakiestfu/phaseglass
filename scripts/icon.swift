// The mark is drawn directly at each optical size. Coordinates are in a
// 100-unit square, with the origin at the top left of the opaque plate.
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
    data: nil, width: pixels, height: pixels, bitsPerComponent: 8,
    bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  let side = CGFloat(pixels)
  let inset = full ? 0 : (side * 0.09).rounded()
  let scale = (side - 2 * inset) / 100
  c.translateBy(x: inset, y: side - inset)
  c.scaleBy(x: scale, y: -scale)
  let small = pixels <= 32
  func point(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: x, y: y) }
  func fill(_ shape: CGPath, _ colors: [Int], from: CGPoint, to: CGPoint) {
    c.saveGState()
    c.addPath(shape)
    c.clip(using: .evenOdd)
    let gradient = CGGradient(
      colorsSpace: space, colors: colors.map { color($0) } as CFArray, locations: nil)!
    c.drawLinearGradient(
      gradient, start: from, end: to, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    c.restoreGState()
  }
  let radius: CGFloat = full ? 0 : 22
  let plate = CGPath(
    roundedRect: CGRect(x: 0, y: 0, width: 100, height: 100), cornerWidth: radius,
    cornerHeight: radius, transform: nil)
  if !full && !small {
    c.saveGState()
    c.setShadow(offset: CGSize(width: 0, height: -scale), blur: 1.9 * scale, color: color(0, 0.32))
    c.addPath(plate)
    c.fillPath()
    c.restoreGState()
  }
  fill(plate, [0x213255, 0x0b1230, 0x070a1c], from: point(25, 0), to: point(70, 92))
  c.addPath(plate)
  c.clip()
  // A single folded P. The optical axis through its bowl is also the
  // diagonal cut that separates the two faces of the ribbon.
  let p = CGMutablePath()
  p.move(to: point(17, 87))
  p.addLine(to: point(29, 33))
  p.addCurve(to: point(54, 14), control1: point(32, 20), control2: point(41, 14))
  p.addCurve(to: point(84, 39), control1: point(74, 14), control2: point(84, 24))
  p.addCurve(to: point(51, 68), control1: point(84, 56), control2: point(70, 68))
  p.addLine(to: point(41, 68))
  p.addCurve(to: point(17, 87), control1: point(37, 81), control2: point(30, 87))
  p.closeSubpath()
  let gap: CGFloat = small ? 2 : 0
  p.move(to: point(44 - gap, 51 + gap))
  p.addLine(to: point(47 - gap, 38))
  p.addCurve(
    to: point(57, 30 - gap), control1: point(48 - gap, 33 - gap), control2: point(52, 30 - gap))
  p.addCurve(to: point(66 + gap, 39), control1: point(63, 30 - gap), control2: point(66 + gap, 34))
  p.addCurve(
    to: point(52, 51 + gap), control1: point(66 + gap, 46 + gap), control2: point(60, 51 + gap))
  p.closeSubpath()
  fill(p, [0xf3ffff, 0x79ffec, 0x16d6ff, 0x4976ff], from: point(36, 18), to: point(51, 85))
  c.saveGState()
  c.addPath(p)
  c.clip(using: .evenOdd)
  let facet = CGMutablePath()
  facet.move(to: point(14, 89))
  facet.addCurve(to: point(88, 31), control1: point(31, 49), control2: point(81, 58))
  facet.addLine(to: point(92, 92))
  facet.closeSubpath()
  fill(facet, [0xe9fcff, 0x5ebcff, 0x7560ff, 0xf283ff], from: point(22, 82), to: point(84, 47))
  if !small {
    c.addPath(facet)
    c.setLineWidth(0.65)
    c.setStrokeColor(color(0xffffff, 0.77))
    c.strokePath()
    c.addPath(p)
    c.setLineWidth(1.4)
    c.setStrokeColor(color(0xffffff, 0.32))
    c.strokePath()
  }
  c.restoreGState()
  if !full {
    c.addPath(plate)
    c.setLineWidth(0.9)
    c.setStrokeColor(color(0xffffff, 0.28))
    c.strokePath()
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
