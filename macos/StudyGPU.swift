import Combine
@preconcurrency import Metal
import QuartzCore
import SwiftUI
import os

/// Rust overwrites the entire field on each render. A pinned reference or
/// outstanding Metal command keeps its own lease until the last reader exits.
final class FieldLease: Sendable {
  private static let free = OSAllocatedUnfairLock(initialState: [MTLBuffer]())
  let buffer: MTLBuffer
  init?(device: MTLDevice) {
    guard
      let storage = Self.free.withLock({ $0.popLast() })
        ?? device.makeBuffer(length: 960 * 480 * 12, options: .storageModeShared)
    else { return nil }
    buffer = storage
  }
  deinit {
    Self.free.withLock { if $0.count < 4 { $0.append(buffer) } }
  }
}

/// One render surface owns a pair of these, alternating writes so the
/// previous frame remains available for temporal blending. Metal orders
/// subsequent writes after outstanding reads on the same command queue.
final class ScenePyramid {
  let texture: MTLTexture
  let levels: [MTLTexture]
  init?(device: MTLDevice, width: Int, height: Int) {
    let td = MTLTextureDescriptor.texture2DDescriptor(
      pixelFormat: .rgba16Float, width: width, height: height, mipmapped: true)
    td.storageMode = .private
    td.usage = [.shaderRead, .shaderWrite, .renderTarget, .pixelFormatView]
    guard let tex = device.makeTexture(descriptor: td) else { return nil }
    var views: [MTLTexture] = []
    for level in 1..<tex.mipmapLevelCount {
      guard
        let view = tex.makeTextureView(
          pixelFormat: tex.pixelFormat, textureType: .type2D, levels: level..<(level + 1),
          slices: 0..<1)
      else { return nil }
      views.append(view)
    }
    texture = tex
    levels = views
  }
}

/// Keep the linear field and vector geometry, so a paused scene can be
/// rasterized again on a different display without advancing the solver.
final class StudyPicture: Sendable {
  private let field: MTLBuffer?
  private let lease: FieldLease?
  private let strokes: MTLBuffer?
  let fallback: CGImage?
  private let slit: SlitFrame?
  private let kerr: KerrFrame?
  private let radial: RadialFrame?
  #if DEBUG
    var usesRadialPipeline: Bool { radial != nil }
  #endif
  init(
    field: MTLBuffer? = nil, strokes: MTLBuffer? = nil, fallback: CGImage? = nil,
    slit: SlitFrame? = nil, kerr: KerrFrame? = nil, radial: RadialFrame? = nil,
    lease: FieldLease? = nil
  ) {
    self.kerr = kerr
    self.radial = radial
    self.slit = slit
    self.lease = lease
    self.field = lease?.buffer ?? field
    self.strokes = strokes
    self.fallback = fallback
  }
  func texture(width: Int, height: Int? = nil) -> MTLTexture? {
    guard let target = pyramid(width: width, height: height) else { return nil }
    return render(into: target)
  }
  func render(into target: ScenePyramid) -> MTLTexture? {
    guard let field, let gpu = StudyGPU.shared else { return nil }
    return gpu.prepare(
      field, strokes: strokes, target: target, slit: slit, kerr: kerr, radial: radial, lease: lease)
  }
  func pyramid(width: Int, height: Int?, reusing target: ScenePyramid? = nil) -> ScenePyramid? {
    let pixels = max(960, (width + 1) & ~1)
    let rows = slit == nil ? pixels / 2 : max(1, height ?? pixels / 2)
    if let target, target.texture.width == pixels, target.texture.height == rows { return target }
    guard let gpu = StudyGPU.shared else { return nil }
    return ScenePyramid(device: gpu.device, width: pixels, height: rows)
  }
}

/// The solver provides linear, unclamped radiance. All scene families use
/// the same reconstruction, soft halo and display transform at drawable size.
final class StudyGPU: Sendable {
  static let shared = StudyGPU()
  let device: MTLDevice
  let queue: MTLCommandQueue
  let upload: MTLComputePipelineState
  let reduce: MTLComputePipelineState
  let diffraction: MTLComputePipelineState
  let radialPipeline: MTLComputePipelineState
  let kerrPipeline: MTLComputePipelineState
  let strokePipeline: MTLRenderPipelineState
  let output: MTLRenderPipelineState
  let extended: MTLRenderPipelineState?
  init?() {
    guard let d = MTLCreateSystemDefaultDevice(), let q = d.makeCommandQueue() else { return nil }
    device = d
    queue = q
    do {
      let lib = try d.makeLibrary(
        source: Self.source + "\n" + SlitFrame.source + "\n" + KerrFrame.source + "\n"
          + RadialFrame.source, options: nil)
      upload = try d.makeComputePipelineState(function: lib.makeFunction(name: "packScene")!)
      reduce = try d.makeComputePipelineState(function: lib.makeFunction(name: "reduceScene")!)
      diffraction = try d.makeComputePipelineState(function: lib.makeFunction(name: "slitField")!)
      radialPipeline = try d.makeComputePipelineState(
        function: lib.makeFunction(name: "radialDisk")!)
      kerrPipeline = try d.makeComputePipelineState(function: lib.makeFunction(name: "rayDisk")!)
      let lines = MTLRenderPipelineDescriptor()
      lines.vertexFunction = lib.makeFunction(name: "lineVertex")
      lines.fragmentFunction = lib.makeFunction(name: "lineCoverage")
      let attachment = lines.colorAttachments[0]!
      attachment.pixelFormat = .rgba16Float
      attachment.isBlendingEnabled = true
      attachment.sourceRGBBlendFactor = .one
      attachment.destinationRGBBlendFactor = .one
      strokePipeline = try d.makeRenderPipelineState(descriptor: lines)
      let desc = MTLRenderPipelineDescriptor()
      desc.vertexFunction = lib.makeFunction(name: "corners")
      desc.fragmentFunction = lib.makeFunction(name: "resolveScene")
      desc.colorAttachments[0].pixelFormat = .bgra8Unorm
      output = try d.makeRenderPipelineState(descriptor: desc)
      desc.colorAttachments[0].pixelFormat = .rgba16Float
      extended = try? d.makeRenderPipelineState(descriptor: desc)
    } catch {
      NSLog("Phaseglass study renderer: %@", error.localizedDescription)
      return nil
    }
  }
  fileprivate func prepare(
    _ buffer: MTLBuffer, strokes: MTLBuffer?, target: ScenePyramid,
    slit: SlitFrame?, kerr: KerrFrame?, radial: RadialFrame?, lease: FieldLease?
  ) -> MTLTexture? {
    let tex = target.texture
    let width = tex.width
    let height = tex.height
    guard let cmd = queue.makeCommandBuffer(),
      let e = cmd.makeComputeCommandEncoder()
    else { return nil }
    if let radial {
      e.setComputePipelineState(radialPipeline)
      var args = radial.args
      e.setBytes(&args, length: MemoryLayout<RadialFrame.Args>.stride, index: 1)
      e.setBuffer(radial.rays, offset: 0, index: 2)
    } else if var kerr {
      e.setComputePipelineState(kerrPipeline)
      e.setBytes(&kerr, length: MemoryLayout<KerrFrame>.stride, index: 1)
    } else if var slit {
      e.setComputePipelineState(diffraction)
      e.setBytes(&slit, length: MemoryLayout<SlitFrame>.stride, index: 1)
    } else {
      e.setComputePipelineState(upload)
    }
    e.setBuffer(buffer, offset: 0, index: 0)
    e.setTexture(tex, index: 0)
    e.dispatchThreads(
      MTLSize(width: width, height: height, depth: 1),
      threadsPerThreadgroup: MTLSize(width: 16, height: 8, depth: 1))
    e.endEncoding()
    if let strokes {
      let pass = MTLRenderPassDescriptor()
      pass.colorAttachments[0].texture = tex
      pass.colorAttachments[0].loadAction = .load
      pass.colorAttachments[0].storeAction = .store
      guard let render = cmd.makeRenderCommandEncoder(descriptor: pass) else { return nil }
      render.setRenderPipelineState(strokePipeline)
      render.setVertexBuffer(strokes, offset: 0, index: 0)
      render.drawPrimitives(
        type: .triangleStrip, vertexStart: 0, vertexCount: 4, instanceCount: strokes.length / 32)
      render.endEncoding()
    }
    // A box mip chain imprints its coarse texel grid on isolated highlights.
    // Low-pass in linear light before each 2:1 reduction instead.
    guard let m = cmd.makeComputeCommandEncoder() else { return nil }
    m.setComputePipelineState(reduce)
    var src = tex
    for dst in target.levels {
      m.setTexture(src, index: 0)
      m.setTexture(dst, index: 1)
      m.dispatchThreads(
        MTLSize(width: dst.width, height: dst.height, depth: 1),
        threadsPerThreadgroup: MTLSize(width: 16, height: 8, depth: 1))
      m.memoryBarrier(scope: .textures)
      src = dst
    }
    m.endEncoding()
    if let lease {
      cmd.addCompletedHandler { _ in withExtendedLifetime(lease) {} }
    }
    // A single command queue orders upload, presentation and export.
    cmd.commit()
    return tex
  }
  func draw(
    _ image: MTLTexture, target: MTLTexture, drawable: CAMetalDrawable? = nil,
    style: Grade = Grade(), previous: MTLTexture? = nil, viewport: SIMD2<Float> = .one,
    ambient: Bool = false, completion: MTLCommandBufferHandler? = nil
  )
    -> MTLCommandBuffer?
  {
    let pass = MTLRenderPassDescriptor()
    pass.colorAttachments[0].texture = target
    pass.colorAttachments[0].loadAction = .dontCare
    pass.colorAttachments[0].storeAction = .store
    guard let cmd = queue.makeCommandBuffer(),
      let e = cmd.makeRenderCommandEncoder(descriptor: pass)
    else { return nil }
    let edr = target.pixelFormat == .rgba16Float
    e.setRenderPipelineState(edr ? (extended ?? output) : output)
    var headroom: Float = edr ? 1 : 0
    e.setFragmentBytes(&headroom, length: MemoryLayout<Float>.size, index: 1)
    var viewport = viewport
    var surround: Float = ambient ? 1 : 0
    e.setFragmentBytes(&surround, length: MemoryLayout<Float>.size, index: 2)
    e.setVertexBytes(&viewport, length: MemoryLayout<SIMD2<Float>>.stride, index: 0)
    e.setFragmentTexture(image, index: 0)
    e.setFragmentTexture(previous ?? image, index: 1)
    var args = style.params
    e.setFragmentBytes(&args, length: MemoryLayout<SIMD4<Float>>.stride, index: 0)
    e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
    e.endEncoding()
    if let completion { cmd.addCompletedHandler(completion) }
    if let drawable {
      let submitted = CACurrentMediaTime()
      if FrameBenchmark.observing {
        cmd.addCompletedHandler { buffer in
          guard buffer.status == .completed else { return }
          let time = CACurrentMediaTime()
          Task { @MainActor in
            FrameBenchmark.shared.gpuReady(
              time, submitted: submitted, bench: FrameBenchmark.shared.waveBench)
          }
        }
      }
      drawable.addPresentedHandler { d in
        let time = d.presentedTime
        if time > 0 {
          Task { @MainActor in StudyPresentation.shared.record(time, submitted: submitted) }
        }
      }
      cmd.present(drawable)
    }
    cmd.commit()
    return cmd
  }
  func snapshot(
    _ image: MTLTexture, width: Int = 3840, style: Grade = Grade(), previous: MTLTexture? = nil
  ) -> CGImage? {
    let desc = MTLTextureDescriptor.texture2DDescriptor(
      pixelFormat: .bgra8Unorm, width: width, height: width / 2, mipmapped: false)
    desc.usage = .renderTarget
    desc.storageMode = .shared
    guard let out = device.makeTexture(descriptor: desc),
      let cmd = draw(image, target: out, style: style, previous: previous)
    else {
      return nil
    }
    cmd.waitUntilCompleted()
    guard cmd.status == .completed,
      let ctx = CGContext(
        data: nil, width: out.width, height: out.height, bitsPerComponent: 8,
        bytesPerRow: out.width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGBitmapInfo.byteOrder32Little.rawValue
          | CGImageAlphaInfo.premultipliedFirst.rawValue)
    else { return nil }
    out.getBytes(
      ctx.data!, bytesPerRow: out.width * 4, from: MTLRegionMake2D(0, 0, out.width, out.height),
      mipmapLevel: 0)
    return ctx.makeImage()
  }
  private static let source = """
    #include <metal_stdlib>
    using namespace metal;
    kernel void packScene(device const packed_float3* rgb [[buffer(0)]],texture2d<half,access::write> dst [[texture(0)]],uint2 p [[thread_position_in_grid]]){
      float3 c;
      if(dst.get_width()==960){
        c=rgb[p.y*960+p.x];
      }else{
        float2 uv=clamp((float2(p)+.5f)*(960.f/float(dst.get_width()))-.5f,float2(0),float2(958.9999f,478.9999f));
        float2 f=fract(uv);
        // Bounded cubic interpolation in linear radiance. Avoid both
        // negative lobes at high-contrast edges and blur from repeated scaling.
        float3 rows[4];
        for(int j=0;j<4;++j) {
          int o=clamp(int(uv.y)+j-1,0,479)*960;
          int x=int(uv.x);
          float3 a=rgb[o+max(0,x-1)], b=rgb[o+x], d=rgb[o+min(959,x+2)], e=rgb[o+x+1];
          rows[j]=clamp(b+.5f*f.x*((e-a)+f.x*((2.f*a-5.f*b+4.f*e-d)+f.x*(3.f*(b-e)+d-a))),min(b,e),max(b,e));
        }
        float3 a=rows[0],b=rows[1],e=rows[2],d=rows[3];
        c=clamp(b+.5f*f.y*((e-a)+f.y*((2.f*a-5.f*b+4.f*e-d)+f.y*(3.f*(b-e)+d-a))),min(b,e),max(b,e));
      }
      dst.write(half4(half3(clamp(c,0.f,60000.f)),1.h),p);
    }
    struct Stroke {float4 ends; float4 rgb;};
    struct Edge {float4 position [[position]];float3 uv;float3 color;};
    vertex Edge lineVertex(uint i [[vertex_id]],uint k [[instance_id]],device const Stroke *segments [[buffer(0)]]){
      Stroke line=segments[k];
      if(line.rgb.w<0.f) {
        float2 local=float2((i&1)?3:-3,(i&2)?3:-3);
        float2 p=line.ends.xy+.5f-local*line.rgb.w;
        return {float4(p/float2(480,-240)+float2(-1,1),0,1),float3(local,0),line.rgb.xyz};
      }
      if(line.rgb.w>0.f) {
        float2 local=float2((i&1)?1:-1,(i&2)?1:-1)*line.rgb.w;
        float2 p=line.ends.xy+.5f+local;
        return {float4(p/float2(480,-240)+float2(-1,1),0,1),float3(local,-line.rgb.w),line.rgb.xyz};
      }
      float2 axis=line.ends.zw-line.ends.xy;
      float len=length(axis);
      float2 unit=axis/max(1e-6f,len);
      float2 local=float2((i&1)?len+1.32f:-1.32f,(i&2)?2.4f:-2.4f);
      float2 p=line.ends.xy+.5f+unit*local.x+float2(-unit.y,unit.x)*local.y;
      return {float4(p/float2(480,-240)+float2(-1,1),0,1),float3(local,len),line.rgb.xyz};
    }
    fragment half4 lineCoverage(Edge edge [[stage_in]]){
      // Integrated longitudinal coverage partitions the intensity at joins.
      float3 q=edge.uv;
      if(q.z==0.f) {
        float r2=dot(q.xy,q.xy);
        float t=saturate((9.f-r2)*.25f);
        return half4(half3(edge.color*(exp(-r2)*t*t*(3.f-2.f*t))),0.h);
      }
      if(q.z<0.f) {
        // Compact core, faint wings and a six-ray pupil response on bright sources.
        // Integrate the footprint of the target pixel to suppress motion shimmer.
        float2 d=abs(q.xy);
        float r2=dot(d,d);
        float sigma=.185f+.167f*powr(fwidth(q.x),2.f);
        float flux=.52f/sigma*exp(-r2/sigma)+.034f/(1.f+r2);
        if(q.z < -2.f) {
          float axis=min(d.x,abs(.5f*d.x-.8660254f*d.y));
          flux+=.082f*exp(-axis*axis/sigma)/(1.f+.16f*r2);
        }
        return half4(half3(edge.color*flux*saturate(2.f-2.f*r2/(q.z*q.z))),0.h);
      }
      float cap=smoothstep(-1.32f,1.32f,q.x)-smoothstep(-1.32f,1.32f,q.x-q.z);
      return half4(half3(edge.color*(.845f*cap*exp(-2.24f*q.y*q.y))),0.h);
    }
    kernel void reduceScene(texture2d<float> input [[texture(0)]],texture2d<half,access::write> dst [[texture(1)]],uint2 p [[thread_position_in_grid]]){
      constexpr sampler s(address::clamp_to_edge,filter::linear);
      float2 inv=1.f/float2(input.get_width(),input.get_height());
      float2 uv=(float2(p)+.5f)/float2(dst.get_width(),dst.get_height());
      // Separable [1 3 3 1]/8 in four bilinear taps. Coarse levels
      // still use cubic reconstruction to avoid squares around highlights.
      float2 d=.75f*inv;
      float3 sum=.25f*(input.sample(s,uv-d,level(0)).rgb+input.sample(s,uv+d,level(0)).rgb+
        input.sample(s,uv+float2(-d.x,d.y),level(0)).rgb+input.sample(s,uv+float2(d.x,-d.y),level(0)).rgb);
      dst.write(half4(half3(sum),1.h),p);
    }
    struct Vertex {float4 position [[position]]; float2 uv;};
    vertex Vertex corners(uint i [[vertex_id]], constant float2& viewport [[buffer(0)]]){
      float2 p=float2((i<<1)&2,i&2);
      return {float4(p*float2(2,-2)+float2(-1,1),0,1),.5f+(p-.5f)*viewport};
    }
    constexpr sampler linearSampler(address::clamp_to_edge,filter::linear,mip_filter::linear);
    // Continuous reconstruction of the filtered pyramid, including distant halos.
    float3 smoothLevel(texture2d<float> scene,float2 uv,uint lod){
      float2 dim=float2(scene.get_width(lod),scene.get_height(lod));
      float2 q=uv*dim-.5f,f=fract(q),k=1.f-f;
      float2 w0=k*k*k/6.f,w1=(4.f-6.f*f*f+3.f*f*f*f)/6.f;
      float2 w3=f*f*f/6.f,w2=1.f-w0-w1-w3;
      float2 a=w0+w1,b=w2+w3;
      float2 lo=(floor(q)-.5f+w1/a)/dim,hi=(floor(q)+1.5f+w3/b)/dim;
      return mix(mix(scene.sample(linearSampler,lo,level(lod)).rgb,scene.sample(linearSampler,float2(hi.x,lo.y),level(lod)).rgb,b.x),
                 mix(scene.sample(linearSampler,float2(lo.x,hi.y),level(lod)).rgb,scene.sample(linearSampler,hi,level(lod)).rgb,b.x),b.y);
    }
    fragment float4 resolveScene(Vertex v [[stage_in]], texture2d<float> scene [[texture(0)]],texture2d<float> past [[texture(1)]],constant float4& param [[buffer(0)]],constant float& edr [[buffer(1)]],constant float& ambient [[buffer(2)]]) {
      // Keep halo radii in scene units and use the actual last mip for metering.
      uint last=scene.get_num_mip_levels()-1;
      uint extra=uint(round(log2(float(scene.get_width())/960.f)));
      float3 detail=scene.sample(linearSampler,v.uv).rgb;
      float3 c=detail;
      float2 outside=max(abs(v.uv-.5f)-.5f,0.f);
      float dist=length(outside);
      if(dist>0.f && ambient==0.f) return float4(.018f,.024f,.04f,1.f);
      if(param.w>0.f)c=mix(c,past.sample(linearSampler,v.uv).rgb,param.w);
      if(param.y>0.f && dist==0.f){
        float3 near=scene.sample(linearSampler,v.uv,level(extra+2)).rgb;
        float3 mid=smoothLevel(scene,v.uv,extra+4);
        float3 far=smoothLevel(scene,v.uv,extra+5);
        c+=param.y*(.158f*near+.084f*mid+.046f*far);
      }
      if(ambient>0.f) {
        // Diffuse only the lowest spatial frequencies into the unused area.
        // Keep the field itself intact and never mirror its geometry.
        float2 q=clamp(.5f+(v.uv-.5f)*float2(.82f,.48f),.08f,.92f);
        float3 spill=smoothLevel(scene,q,extra+7);
        float3 air=spill/(.45f+dot(spill,float3(.25f,.65f,.1f)));
        float2 fade=smoothstep(.15f,.5f,abs(v.uv-.5f));
        float rim=1.f-(1.f-fade.x)*(1.f-fade.y);
        float3 tint=float3(.0007f,.0011f,.0018f)+air*.115f;
        if(dist>0.f) {
          c=tint*exp(-3.6f*dist);
        } else {
          c+=tint*rim;
        }
      }
      float3 avg=scene.sample(linearSampler,float2(.5),level(last)).rgb;
      float meter=dot(avg,float3(.2126,.7152,.0722));
      float scale=exp2(param.x)*mix(1.f,clamp(.085f/(.001f+meter),.2f,6.f),param.z);
      c*=scale;
      float peak=max(max(c.x,c.y),c.z);
      float3 col=mix(c/max(peak,1e-8),float3(1),saturate((peak-1.5)*0.12));
      if(edr>0.f){
        float3 hdr=col*(peak/(peak+.55f))*(1.f+2.f*smoothstep(.8f,9.f,peak));
        return float4(hdr+float3(.0014,.0019,.0031),1.f);
      }
      float3 light=saturate(col*peak/(peak+.55f));
      float3 rgb=select(12.92f*light,1.055f*pow(light,float3(1.f/2.4f))-.055f,light>.0031308f);
      float noise=fract(52.982f*fract(dot(v.position.xy,float2(.06711056f,.00583715f))))-.5f;
      return float4(mix(float3(.018,.024,.04),float3(1),rgb)+noise/255.f,1);
    }
    """
}
@MainActor final class StudyPresentation {
  static let shared = StudyPresentation()
  private(set) var frames = 0
  private(set) var lastSubmission = 0.0
  func record(_ time: Double, submitted: Double) {
    frames += 1
    lastSubmission = max(lastSubmission, submitted)
    FrameMeter.shared.frame(time, submitted: submitted)
  }
}

struct StudySurface: NSViewRepresentable {
  let picture: StudyPicture?
  let monitor: StudyMonitor?
  var style = Grade()
  var viewport = SIMD2<Float>.one
  var ambient = false
  func makeNSView(context: Context) -> Surface {
    let view = Surface(frame: .zero)
    view.style = style
    monitor?.drawables = view.drawables
    view.subscription = monitor?.pictures.sink { [weak view] image in
      view?.picture = image
      view?.redraw()
    }
    return view
  }
  func updateNSView(_ view: Surface, context: Context) {
    if view.picture !== picture || view.style != style || view.viewport != viewport
      || view.ambient != ambient
    {
      view.viewport = viewport
      view.ambient = ambient
      view.style = style
      view.previous = nil
      view.picture = picture
      view.redraw()
    }
  }
  final class Surface: NSView {
    var subscription: AnyCancellable?
    var picture: StudyPicture?
    let metal = CAMetalLayer()
    override init(frame: NSRect) {
      super.init(frame: frame)
      wantsLayer = true
      metal.device = StudyGPU.shared?.device
      metal.pixelFormat = .bgra8Unorm
      metal.isOpaque = true
      metal.allowsNextDrawableTimeout = true
      layer = metal
    }
    required init?(coder: NSCoder) { fatalError() }
    override func layout() {
      super.layout()
      redraw()
    }
    override func viewDidChangeBackingProperties() {
      super.viewDidChangeBackingProperties()
      redraw()
    }
    override func viewDidMoveToWindow() {
      super.viewDidMoveToWindow()
      redraw()
    }
    private var lastSize = CGSize.zero
    weak var previous: StudyPicture?
    var style = Grade()
    var viewport = SIMD2<Float>.one
    var ambient = false
    private func didSubmit(_ scene: ScenePyramid, picture: StudyPicture, size: CGSize) {
      nextScene = lastScene
      lastScene = scene
      lastSize = size
      previous = picture
    }
    private var nextScene: ScenePyramid?
    private var lastScene: ScenePyramid?
    let drawables = DrawableQueue()
    private lazy var benchmark = BenchmarkSurface()
    func redraw() {
      drawables.cancel()
      guard let window, let picture, bounds.width > 1, bounds.height > 1 else { return }
      FrameBenchmark.shared.mark("surface layout")
      let scale = window.backingScaleFactor
      let pixels = convertToBacking(bounds).size
      let size = CGSize(width: ceil(pixels.width), height: ceil(pixels.height))
      if previous === picture && size == lastSize && metal.contentsScale == scale { return }
      if metal.contentsScale != scale { metal.contentsScale = scale }
      let hdr = style.hdr && StudyGPU.shared?.extended != nil
      if metal.wantsExtendedDynamicRangeContent != hdr {
        metal.pixelFormat = hdr ? .rgba16Float : .bgra8Unorm
        metal.colorspace = hdr ? CGColorSpace(name: CGColorSpace.extendedLinearSRGB) : nil
        metal.wantsExtendedDynamicRangeContent = hdr
        lastScene = nil
      }
      if FrameBenchmark.shared.renderOnly {
        render(picture, size: size, frame: nil)
        return
      }
      FrameBenchmark.shared.mark("drawable requested")
      if metal.drawableSize != size { metal.drawableSize = size }
      drawables.request(metal) { [weak self] frame in
        guard let self, self.window != nil else { return }
        self.render(picture, size: size, frame: frame)
      }
    }

    private func render(_ picture: StudyPicture, size: CGSize, frame: CAMetalDrawable?) {
      // Only the inscribed field needs geometry. Ambient light is resolved
      // directly into the full window at its backing resolution.
      let sceneWidth = Int((size.width / CGFloat(viewport.x)).rounded())
      guard
        let scene = picture.pyramid(
          width: sceneWidth, height: Int(size.height), reusing: nextScene),
        let source = picture.render(into: scene)
      else { return }
      FrameBenchmark.shared.mark("scene encoded")
      guard let gpu = StudyGPU.shared else { return }
      guard let frame else {
        // A separate, explicitly requested metric for unattended GPU runs.
        // Keep the actual view size, shader pipeline and UI edit path.
        guard let target = benchmark.target(gpu.device, size: size, format: metal.pixelFormat),
          benchmark.submit({ completion in
            gpu.draw(
              source, target: target, style: style, previous: lastScene?.texture, viewport: viewport,
              ambient: ambient, completion: completion) != nil
          })
        else { return }
        FrameBenchmark.shared.mark("GPU submitted")
        didSubmit(scene, picture: picture, size: size)
        return
      }
      guard gpu.draw(
          source, target: frame.texture, drawable: frame, style: style,
          previous: lastScene?.texture,
          viewport: viewport, ambient: ambient)
          != nil
      else { return }
      FrameBenchmark.shared.mark("GPU submitted")
      didSubmit(scene, picture: picture, size: size)
    }
  }
}
