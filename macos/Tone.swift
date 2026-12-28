import SwiftUI

/// Short mono PCM audition of the fundamental, with a 20 ms ramp at both ends.
struct ToneButton: View {
  let hz: Double
  @State private var sound: NSSound?
  static func samples(_ hz: Double) -> Data {
    let rate = 44100
    let count = rate * 3 / 5
    var data = Data()
    func tag(_ str: String) { data.append(contentsOf: str.utf8) }
    func put<T: FixedWidthInteger>(_ value: T) {
      withUnsafeBytes(of: value.littleEndian) { data.append(contentsOf: $0) }
    }
    tag("RIFF")
    put(UInt32(36 + count * 2))
    tag("WAVEfmt ")
    put(UInt32(16))
    put(UInt16(1))
    put(UInt16(1))
    put(UInt32(rate))
    put(UInt32(rate * 2))
    put(UInt16(2))
    put(UInt16(16))
    tag("data")
    put(UInt32(count * 2))
    for i in 0..<count {
      let ramp = min(1, Double(min(i, count - 1 - i)) / 882)
      let phase = 2 * Double.pi * hz * Double(i) / Double(rate)
      put(Int16(2100 * ramp * sin(phase)))
    }
    return data
  }
  var body: some View {
    Button("Preview frequency", systemImage: "speaker.wave.2") {
      sound?.stop()
      sound = NSSound(data: Self.samples(hz))
      sound?.play()
    }.labelStyle(.iconOnly).controlSize(.small)
      .help("Play \(hz.formatted(.number.precision(.fractionLength(1)))) Hz for 0.6 seconds")
      .disabled(!(20...16000).contains(hz))
      .onDisappear { sound?.stop() }
  }
}
