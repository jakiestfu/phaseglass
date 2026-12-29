import Metal
@preconcurrency import QuartzCore

/// Keep at most one outstanding request per layer. When the compositor owns
/// all the drawables, replace the pending view rather than queueing stale edits.
@MainActor final class DrawableQueue {
  private var pending: ((CAMetalDrawable) -> Void)?
  private var outstanding = 0
  private(set) var waiting = false

  func request(_ layer: CAMetalLayer, draw: @escaping (CAMetalDrawable) -> Void) {
    // Reserve one slot for the image being scanned out. Use a free
    // slot directly during AppKit layout and throughout a paced drag.
    // When the pool can be full, only the worker waits for the compositor.
    if !waiting && outstanding < layer.maximumDrawableCount - 1,
      let frame = layer.nextDrawable() {
      deliver(frame, draw)
      return
    }
    pending = draw
    if !waiting { acquire(layer) }
  }

  func cancel() { pending = nil }

  private func deliver(_ frame: CAMetalDrawable, _ draw: (CAMetalDrawable) -> Void) {
    outstanding += 1
    frame.addPresentedHandler { [weak self] _ in
      Task { @MainActor in self?.outstanding -= 1 }
    }
    draw(frame)
  }

  private func acquire(_ layer: CAMetalLayer) {
    waiting = true
    DispatchQueue.global(qos: .userInteractive).async { [weak self] in
      let start = CACurrentMediaTime()
      let frame = layer.nextDrawable()
      let elapsed = CACurrentMediaTime() - start
      DispatchQueue.main.async {
        guard let self else { return }
        self.waiting = false
        FrameBenchmark.shared.traceStall("background drawable", elapsed: elapsed)
        guard let draw = self.pending else { return }
        // A window can resize, cross displays or switch HDR while waiting.
        guard let frame, frame.texture.width == Int(layer.drawableSize.width),
          frame.texture.height == Int(layer.drawableSize.height),
          frame.texture.pixelFormat == layer.pixelFormat
        else {
          self.acquire(layer)
          return
        }
        self.pending = nil
        self.deliver(frame, draw)
      }
    }
  }
}

// Accumulate linear light, build a filtered image pyramid for optical
// bloom, then apply the display transform once, after all overlaps.
@MainActor final class MetalLight {
  struct Beam {
    let endpoints: SIMD4<Float>
    let color: SIMD4<Float>
    let profile: SIMD4<Float>
  }
  struct Glint {
    let face: SIMD4<Float>
    let extent: SIMD4<Float>
    let color: SIMD4<Float>
  }
  let layer = CAMetalLayer()
  let device: MTLDevice
  let queue: MTLCommandQueue
  private let pipelines: Pipelines
  private let drawables = DrawableQueue()
  private lazy var benchmark = BenchmarkSurface()
  private var levels: [MTLTexture] = []
  #if DEBUG
    var exportTarget: MTLTexture?
  #endif

  init?() {
    guard let cached = Pipelines.shared, let commands = cached.device.makeCommandQueue() else {
      return nil
    }
    pipelines = cached
    let gpu = cached.device
    device = gpu
    queue = commands
    layer.device = gpu
    layer.isOpaque = false
    layer.pixelFormat = .bgra8Unorm
    layer.framebufferOnly = true
    layer.presentsWithTransaction = false
    layer.maximumDrawableCount = 3
  }

  // Pipeline construction is independent of AppKit and the lifetime of a
  // particular bench. Compile once while SwiftUI constructs the first window.
  struct Pipelines: Sendable {
    static let shared = Pipelines()
    let device: MTLDevice
    let accumulate, glint, downsample, upsample, resolve, technicalResolve: MTLRenderPipelineState
    private init?() {
      guard let gpu = MTLCreateSystemDefaultDevice() else { return nil }
      device = gpu
      do {
        let lib = try gpu.makeLibrary(source: MetalLight.source, options: nil)
        func pipeline(_ vs: String, _ fs: String, _ format: MTLPixelFormat, add: Bool) throws
          -> MTLRenderPipelineState
        {
          let desc = MTLRenderPipelineDescriptor()
          desc.vertexFunction = lib.makeFunction(name: vs)
          desc.fragmentFunction = lib.makeFunction(name: fs)
          let color = desc.colorAttachments[0]!
          color.pixelFormat = format
          color.isBlendingEnabled = add
          color.destinationRGBBlendFactor = .one
          color.destinationAlphaBlendFactor = .one
          return try gpu.makeRenderPipelineState(descriptor: desc)
        }
        accumulate = try pipeline("beamVertex", "beamFragment", .rgba16Float, add: true)
        glint = try pipeline("contactVertex", "contactFragment", .rgba16Float, add: true)
        downsample = try pipeline("screenVertex", "reduceLight", .rgba16Float, add: false)
        upsample = try pipeline("screenVertex", "spreadLight", .rgba16Float, add: true)
        technicalResolve = try pipeline(
          "screenVertex", "technicalFragment", .bgra8Unorm, add: false)
        resolve = try pipeline("screenVertex", "screenFragment", .bgra8Unorm, add: false)
      } catch {
        NSLog("Phaseglass Metal: %@", error.localizedDescription)
        return nil
      }
    }

  }

  func render(
    _ beams: [Beam], contacts: [Glint], size: CGSize, scale: Double, dark: Bool, technical: Bool
  ) -> Bool {
    drawables.cancel()
    let width = Int(ceil(size.width * scale))
    let height = Int(ceil(size.height * scale))
    guard width > 0, height > 0, !beams.isEmpty else { return false }
    if width != levels.first?.width || height != levels.first?.height
      || scale != layer.contentsScale
    {
      var textures: [MTLTexture] = []
      for i in 0...7 {
        let td = MTLTextureDescriptor.texture2DDescriptor(
          pixelFormat: .rgba16Float, width: max(1, width >> i), height: max(1, height >> i),
          mipmapped: false)
        td.storageMode = .private
        td.usage = [.renderTarget, .shaderRead]
        guard let texture = device.makeTexture(descriptor: td) else { return false }
        textures.append(texture)
      }
      levels = textures
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      layer.frame = CGRect(origin: .zero, size: size)
      layer.contentsScale = scale
      layer.drawableSize = CGSize(width: width, height: height)
      CATransaction.commit()
    }
    guard let target = levels.first,
      let buffer = device.makeBuffer(
        bytes: beams, length: MemoryLayout<Beam>.stride * beams.count, options: .storageModeShared),
      let command = queue.makeCommandBuffer()
    else { return false }
    var params = SIMD4<Float>(
      Float(size.width), Float(size.height), dark ? 1 : 0, technical ? 1 : 0)
    let pass = MTLRenderPassDescriptor()
    pass.colorAttachments[0].texture = target
    pass.colorAttachments[0].loadAction = .clear
    pass.colorAttachments[0].clearColor = MTLClearColorMake(0, 0, 0, 0)
    pass.colorAttachments[0].storeAction = .store
    guard let encoder = command.makeRenderCommandEncoder(descriptor: pass) else { return false }
    encoder.setRenderPipelineState(pipelines.accumulate)
    encoder.setFragmentBytes(&params, length: MemoryLayout.size(ofValue: params), index: 0)
    encoder.setVertexBuffer(buffer, offset: 0, index: 0)
    encoder.setVertexBytes(&params, length: MemoryLayout.size(ofValue: params), index: 1)
    encoder.drawPrimitives(
      type: .triangle, vertexStart: 0, vertexCount: 6, instanceCount: beams.count)
    if !contacts.isEmpty,
      let highlights = device.makeBuffer(
        bytes: contacts, length: MemoryLayout<Glint>.stride * contacts.count,
        options: .storageModeShared)
    {
      encoder.setRenderPipelineState(pipelines.glint)
      encoder.setVertexBuffer(highlights, offset: 0, index: 0)
      encoder.drawPrimitives(
        type: .triangle, vertexStart: 0, vertexCount: 6, instanceCount: contacts.count)
    }
    encoder.endEncoding()
    pass.colorAttachments[0].loadAction = .dontCare
    if !technical {
      // Reconstruct progressively. Sampling coarse levels directly leaves
      // visible texel boundaries at shallow angles.
      let last = scale > 1.5 ? 7 : 6
      for i in 1...last {
        pass.colorAttachments[0].texture = levels[i]
        guard let filter = command.makeRenderCommandEncoder(descriptor: pass) else { return false }
        filter.setRenderPipelineState(pipelines.downsample)
        filter.setFragmentTexture(levels[i - 1], index: 0)
        filter.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        filter.endEncoding()
      }
      pass.colorAttachments[0].loadAction = .load
      for i in (2...last).reversed() {
        pass.colorAttachments[0].texture = levels[i - 1]
        guard let filter = command.makeRenderCommandEncoder(descriptor: pass) else { return false }
        filter.setRenderPipelineState(pipelines.upsample)
        filter.setFragmentTexture(levels[i], index: 0)
        filter.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        filter.endEncoding()
      }
    }
    // Acquire a drawable only for the final resolve, after encoding the HDR passes.
    #if DEBUG
      if let exportTarget {
        return resolve(command, destination: exportTarget, drawable: nil, params: params, technical: technical)
      }
    #endif
    if FrameBenchmark.shared.renderOnly {
      guard let destination = benchmark.target(
        device, size: layer.drawableSize, format: layer.pixelFormat)
      else { return false }
      return resolve(command, destination: destination, drawable: nil, params: params, technical: technical)
    }
    drawables.request(layer) { [weak self] frame in
      _ = self?.resolve(
        command, destination: frame.texture, drawable: frame, params: params, technical: technical)
    }
    return true
  }

  private func resolve(
    _ command: MTLCommandBuffer, destination: MTLTexture, drawable: CAMetalDrawable?,
    params: SIMD4<Float>, technical: Bool
  ) -> Bool {
    var params = params
    let pass = MTLRenderPassDescriptor()
    pass.colorAttachments[0].texture = destination
    pass.colorAttachments[0].storeAction = .store
    pass.colorAttachments[0].loadAction = .dontCare
    guard let output = command.makeRenderCommandEncoder(descriptor: pass) else { return false }
    output.setRenderPipelineState(technical ? pipelines.technicalResolve : pipelines.resolve)
    output.setFragmentTexture(levels[0], index: 0)
    if !technical { output.setFragmentTexture(levels[1], index: 1) }
    output.setFragmentBytes(&params, length: MemoryLayout.size(ofValue: params), index: 0)
    output.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
    output.endEncoding()
    #if DEBUG
      if exportTarget != nil {
        command.commit()
        command.waitUntilCompleted()
        return command.status == .completed
      }
    #endif
    guard let drawable else {
      return benchmark.submit { completion in
        command.addCompletedHandler(completion)
        command.commit()
        return true
      }
    }
    let submitted = CACurrentMediaTime()
    if FrameBenchmark.observing {
      command.addCompletedHandler { buffer in
        guard buffer.status == .completed else { return }
        let time = CACurrentMediaTime()
        Task { @MainActor in FrameBenchmark.shared.gpuReady(time, submitted: submitted, bench: true)
        }
      }
    }
    drawable.addPresentedHandler { d in
      let time = d.presentedTime
      if time > 0 { Task { @MainActor in FrameMeter.shared.frame(time, submitted: submitted) } }
    }
    command.present(drawable)
    command.commit()
    return true
  }

}
