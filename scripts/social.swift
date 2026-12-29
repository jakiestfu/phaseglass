// Native social cards use the same logo and simulated light as the app.
// Run from the repository root. The optional argument sets the output directory.
import AppKit

let directory = URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "site/social")
try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
let description = try String(contentsOfFile: "assets/description.txt", encoding: .utf8)
  .split(separator: "\n")
let icon = NSImage(contentsOfFile: "assets/AppIcon.png")!
let sky = NSImage(contentsOfFile: "docs/photon-rings.png")!
let night = NSColor(srgbRed: 0.016, green: 0.021, blue: 0.036, alpha: 1)

func card(_ name: String, width: Int, height: Int) throws {
  let w = CGFloat(width)
  let h = CGFloat(height)
  let square = width == height
  let bounds = CGRect(x: 0, y: 0, width: w, height: h)
  let pixels = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
    samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
    bytesPerRow: 0, bitsPerPixel: 0)!
  let context = NSGraphicsContext(bitmapImageRep: pixels)!
  NSGraphicsContext.saveGraphicsState()
  defer { NSGraphicsContext.restoreGraphicsState() }
  NSGraphicsContext.current = context
  context.imageInterpolation = .high
  night.setFill()
  bounds.fill()

  // Preserve the camera aspect. The two compositions share the same focal point.
  let skyHeight = square ? 775 : h * 1.04
  let center = CGPoint(x: square ? w / 2 : w * 0.765, y: square ? 351 : h / 2)
  let scene = CGRect(
    x: center.x - skyHeight, y: center.y - skyHeight / 2,
    width: skyHeight * 2, height: skyHeight)
  sky.draw(in: scene)
  let fade = NSGradient(colors: [
    night, night.withAlphaComponent(0.97),
    night.withAlphaComponent(0.64), night.withAlphaComponent(0),
  ])!
  fade.draw(
    from: square ? CGPoint(x: 0, y: scene.maxY) : CGPoint(x: scene.minX - 2, y: 0),
    to: square ? CGPoint(x: 0, y: 488) : CGPoint(x: w * 0.6, y: 0), options: [])

  func label(
    _ value: String, _ size: CGFloat, _ weight: NSFont.Weight,
    top: CGFloat, tracking: CGFloat, opacity: CGFloat = 1
  ) {
    let text = NSAttributedString(
      string: value,
      attributes: [
        .font: NSFont.systemFont(ofSize: size, weight: weight),
        .foregroundColor: NSColor.white.withAlphaComponent(opacity),
        .kern: tracking,
      ])
    let left = square ? (w - text.size().width) / 2 : 72
    text.draw(at: CGPoint(x: left.rounded(), y: h - top - text.size().height))
  }
  let side: CGFloat = square ? 164 : 120
  let left: CGFloat = square ? (w - side) / 2 : 65
  let top: CGFloat = square ? 32 : h / 2 - 218
  icon.draw(in: CGRect(x: left, y: h - top - side, width: side, height: side))
  label(
    "Phaseglass", square ? 142 : 99, .bold, top: square ? 192 : h / 2 - 93,
    tracking: square ? -3.5 : -2.4)
  for (index, line) in description.enumerated() {
    let y = (square ? 372 : h / 2 + 36) + CGFloat(index) * (square ? 45 : 34)
    label(String(line), square ? 37 : 26, .medium, top: y, tracking: -0.4, opacity: 0.88)
  }

  let data = pixels.representation(using: .jpeg, properties: [.compressionFactor: 0.93])!
  try data.write(to: directory.appendingPathComponent(name + ".jpg"), options: .atomic)
}

try card("og", width: 1200, height: 630)
try card("og-square", width: 1200, height: 1200)
try card("social", width: 1280, height: 640)
