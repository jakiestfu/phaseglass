import AppKit
import Metal

// The detector bins and event history stay in Rust. Evaluate the magnified
// schematic directly at the current pixel centers, even while dragging.
struct SlitFrame: Sendable {
  let aperture, illumination, tint: SIMD4<Float>
  @MainActor static func make(_ f: WaveFrame, time: Double, photons: Bool, nm: Double)
    -> StudyPicture?
  {
    guard let gpu = StudyGPU.shared,
      let field = gpu.device.makeBuffer(bytes: f.rgba, length: photons ? f.width * f.height * 4 : 4)
    else { return nil }
    let rgb = lightColor(nm).usingColorSpace(.sRGB) ?? .white
    return StudyPicture(
      field: field,
      slit: SlitFrame(
        aperture: SIMD4(f.half_gap, f.radius, f.period, f.overlap),
        illumination: SIMD4(
          f.left, f.right, f.brightness, Float((time * 1.15).truncatingRemainder(dividingBy: 1))),
        tint: SIMD4(
          Float(rgb.redComponent), Float(rgb.greenComponent), Float(rgb.blueComponent),
          photons ? 1 : 0)))
  }

  static let source = """
    struct SlitArgs { float4 mask, source, tint; };
    float crest(float turns) {
      float u = .5f + .5f*cos(6.2831853f*turns);
      return u*u*u*u;
    }
    kernel void slitField(device const uchar4* detector [[buffer(0)]],
                          constant SlitArgs& a [[buffer(1)]],
                          texture2d<half,access::write> dst [[texture(0)]],
                          uint2 p [[thread_position_in_grid]]) {
      float2 dx=float2(768,288)/float2(dst.get_width(),dst.get_height());
      float2 pixel=(float2(p)+.5f)*dx;
      if(a.tint.w>0.f) {
        // Each resolved photon has a finite footprint in detector space.
        float2 q=clamp(pixel-.5f,0.f,float2(766.9999f,286.9999f));
        uint i=uint(q.x)+768*uint(q.y);
        float2 f=fract(q);
        float3 c=mix(mix(float3(detector[i].rgb),float3(detector[i+1].rgb),f.x),
            mix(float3(detector[i+768].rgb),float3(detector[i+769].rgb),f.x),f.y);
        c=max((c-float3(7,12,21))*(1.f/240.f),0.f);
        dst.write(half4(half3(3.f*c*c),1.h),p);
        return;
      }
      float x=pixel.x-384.f,y=pixel.y-57.5f;
      float2 distances=x+float2(a.mask.x,-a.mask.x);
      float2 open=a.source.xy;
      float2 hole=open*(1.f-smoothstep(a.mask.y-.5f*dx.x,a.mask.y+.5f*dx.x,abs(distances)));
      float wall=(1.f-max(hole.x,hole.y))*(1.f-smoothstep(4.5f-dx.y*.5f,4.5f+dx.y*.5f,abs(y)));
      float strength;
      if(y<=4.5f) {
        strength=.78f*saturate((200.f-abs(x))/80.f)*(.184f+.725f*crest(y/a.mask.z-a.source.w));
      } else {
        float2 r=sqrt(distances*distances+y*y);
        float2 b=open*pow(y/r,float2(.55f))*(.58f+.42f/(1.f+.015f*r));
        float2 phase=r/a.mask.z-a.source.w;
        float2 angle=phase*6.2831853f;
        float2 sum=float2(dot(b,cos(angle)),dot(b,sin(angle)));
        float amp=length(sum);
        float level=.5f+.5f*sum.x/max(1e-7f,amp);
        float independent=dot(b,.161f+.588f*float2(crest(phase.x),crest(phase.y)));
        strength=mix(independent,amp*(.184f+.725f*level*level*level*level),a.mask.w);
      }
      strength*=a.source.z;
      float3 color=a.tint.rgb*strength*strength+powr(saturate(strength),6.f)*.18f;
      float metal=.055f+.18f*saturate(.5f-y*.11f)+.31f*exp(-6.f*(y+4.f)*(y+4.f));
      dst.write(half4(half3(mix(color,metal*float3(.72f,.84f,1.f),wall)),1.h),p);
    }
    """
}
