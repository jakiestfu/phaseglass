import Metal

enum FieldCompute {
  static let pipelines: [MTLComputePipelineState]? = {
    guard let device = StudyGPU.shared?.device else { return nil }
    let shader = """
      #include <metal_stdlib>
      using namespace metal;
      kernel void magnetic(device float* f [[buffer(0)]],device const float4* grid [[buffer(1)]],uint i [[thread_position_in_grid]]){
        if(i<=192||i>=18239)return;
        uint a=4*i;
        float d=grid[i].y;
        f[a+1]=d*(f[a+1]-.65f*(f[a+768]-f[a]));
        f[a+2]=d*(f[a+2]+.65f*(f[a+4]-f[a]));
      }
      kernel void electric(device float* f [[buffer(0)]],device const float4* grid [[buffer(1)]],constant float2& wave [[buffer(2)]],uint i [[thread_position_in_grid]]){
        if(i<=192||i>=18239)return;
        uint a=4*i;
        float4 g=grid[i];
        float curl=f[a+2]-f[a-2]-f[a+1]+f[a-767];
        f[a]=g.x==0.f?0.f:g.y*(f[a]+.65f*g.x*curl+wave.y*g.z*sin(wave.x+g.w));
      }
      """
    do {
      let lib = try device.makeLibrary(source: shader, options: nil)
      return try ["magnetic", "electric"].map {
        try device.makeComputePipelineState(function: lib.makeFunction(name: $0)!)
      }
    } catch {
      NSLog("Field compute unavailable: %@", error.localizedDescription)
      return nil
    }
  }()
}
@_cdecl("phaseglass_maxwell") public func maxwell(
  _ grid: UnsafeRawPointer, _ field: UnsafeMutableRawPointer, _ steps: Int, _ omega: Float,
  _ pulse: Bool
) -> Bool {
  let count = 192 * 96
  guard let gpu = StudyGPU.shared, let stages = FieldCompute.pipelines,
    let g = gpu.device.makeBuffer(bytes: grid, length: count * 16, options: .storageModeShared),
    let f = gpu.device.makeBuffer(length: count * 16, options: .storageModeShared),
    let cmd = gpu.queue.makeCommandBuffer(), let e = cmd.makeComputeCommandEncoder()
  else { return false }
  e.setBuffer(f, offset: 0, index: 0)
  e.setBuffer(g, offset: 0, index: 1)
  for k in 0..<steps {
    let u = Float(k) * omega
    let z = (u - 10) / 4
    var wave = SIMD2<Float>(u, pulse ? exp(-z * z) : min(1, u / 8))
    e.setBytes(&wave, length: 8, index: 2)
    for stage in stages {
      e.setComputePipelineState(stage)
      e.dispatchThreads(
        MTLSize(width: count, height: 1, depth: 1),
        threadsPerThreadgroup: MTLSize(width: 128, height: 1, depth: 1))
      e.memoryBarrier(scope: .buffers)
    }
  }
  e.endEncoding()
  cmd.commit()
  cmd.waitUntilCompleted()
  guard cmd.status == .completed else { return false }
  field.copyMemory(from: f.contents(), byteCount: count * 16)
  return true
}
