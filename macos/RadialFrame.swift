@preconcurrency import Metal
import os

/// Schwarzschild studies share the Rust integrator. The GPU interpolates
/// that immutable trajectory table and shades intersections per display pixel.
struct RadialFrame: Sendable {
  struct Args: Sendable { let view, mode: SIMD4<Float> }
  let args: Args
  let rays: MTLBuffer
  private static let cache = OSAllocatedUnfairLock(initialState: (0.0, Optional<MTLBuffer>.none))

  init?(_ setup: StudySetup, technical: Bool) {
    let p = setup.values
    guard p.count == 4, let device = StudyGPU.shared?.device else { return nil }
    let height = p[2]
    let buffer = Self.cache.withLock { pair -> MTLBuffer? in
      if pair.0 == height { return pair.1 }
      let count = 3921 * 601
      guard let table = device.makeBuffer(length: count * 4, options: .storageModeShared),
        phaseglass_radial_samples(
          height, table.contents().assumingMemoryBound(to: Float.self), count)
      else { return nil }
      pair = (height, table)
      return table
    }
    guard let buffer else { return nil }
    rays = buffer
    let orbit = Float(p[0] * Double.pi / 180)
    let tilt = Float(p[1] * Double.pi / 180)
    args = Args(
      view: SIMD4(cos(orbit), sin(orbit), cos(tilt), sin(tilt)),
      mode: SIMD4(Float(height), Float(p[3]), technical ? 1 : 0, setup.study == "blackhole" ? 1 : 0)
    )
  }
  static let source = """
    struct RadialArgs { float4 view, mode; };
    float dustCloud(float2 p) {
      return .64f*skyNoise(p,65536)+.33f*skyNoise(p*2.13f,65536)
        +.19f*skyNoise(p*4.41f,65536)+.11f*skyNoise(p*9.3f,65536);
    }
    float3 planeSky(float2 p) {
      float dust=dustCloud(p*3.6f);
      float lane=p.y+.25f*p.x+.13f*sin(p.x*3.f)+.16f*dust;
      float f=exp(-lane*lane*6.5f);
      float mist=max(0.f,.35f+dust*.34f+dustCloud(p*12.f)*.28f);
      float3 c=mix(float3(.26,.53,1),float3(.8,.39,.27),saturate(.29f+dustCloud(p*3.f+17.f)*.52f));
      return c*(.0017f+f*.035f*mist*mist)+skyStar(p*49.f,65536)+skyStar(p*107.f,65536)*(.19f+.42f*f);
    }
    float3 remoteGalaxy(float2 p) {
      float r=length(p);
      if(r>1.15f) return 0.f;
      float dust=dustCloud(p*42.f), clouds=dustCloud(p*130.f);
      float spiral=cos((atan2(p.y,p.x)-.2f)*2.f+log(r+.024f)*5.f+dust*.94f);
      float arm=.5f+.5f*spiral;
      float stars=arm*arm*(.86f+.61f*clouds+.45f*dust)*exp((clouds+dust)*1.9f);
      float3 light=float3(.36,.62,1)*(.17f+stars)+float3(1,.16,.38)*(.09f*stars);
      float3 core=float3(1,.59,.29)*(2.5f*exp(-37.f*r)+4.f*exp(-2600.f*r*r));
      return (light*exp(-9.4f*r)+core)*exp(-1.45f*max(0.f,dust+.12f));
    }
    float3 radialLight(device const float* field,float r,float az,float g,float4 mode) {
      float inner=r-6.f;
      float fade=(1.f-exp(-inner*3.5f))*smoothstep(0.f,10.12f,22.f-r);
      float power=powr(6.f/r,2.45f)*g*g*g*mode.y*fade;
      if(mode.z>0.f) return float3(1,.73,.42)*(1.45f*power);
      float f=filament(field,az,0.f,log(r/3.f)/2.85f,0.f);
      float temp=powr(6.f/r,.74f)*g*(.93f+.23f*f);
      float3 hot=mix(float3(1,.107,.018),float3(1,.46,.11),saturate((temp-.28f)*2.5f));
      hot=mix(hot,float3(1,.91,.71),saturate((temp-.68f)*2.85f));
      hot=mix(hot,float3(.65,.83,1),saturate((temp-1.03f)*4.f));
      return hot*min(10.f,power*(1.49f+3.7f*exp(-inner*1.7f))*exp(f*2.14f));
    }
    float3 radialSample(float2 d, constant RadialArgs& z, device const float* field, device const float* table) {
      float b=length(d);
      if (b<1.e-7f) return 0.f;
      float2 q=d/b;
      float fi=clamp(b*1750.f/z.mode.x-.5f,0.f,3919.999f), t=fract(fi);
      device const float* a=table+uint(fi)*601;
      float stop=mix(a[0],a[601],t);
      float3 c=0.f;
      float4 v=z.view;
      if(b>5.19615242f) {
        float2 source=float2(v.x*q.x-v.y*q.y,v.x*q.y+v.y*q.x)*(.023f*b-stop+tauK*.5f);
        c=planeSky(source);
        if(z.mode.w>0.f) {
          float2 target=source-float2(.088f,-.026f);
          c+=z.mode.z>0.f ? float3(1,.38,.055)*exp(-250.f*dot(target,target)) : remoteGalaxy(target*2.4f);
        } else c*=z.mode.z>0.f ? .46f : .55f;
      }
      if(z.mode.y==0.f) return c;
      float first=atan2(v.z,q.y*v.w);
      for(int k=1;k>=0;--k) {
        float phi=first+float(k)*tauK*.5f;
        if(phi>=stop) continue;
        float u=phi/.016f;
        uint i=1+uint(u);
        float inv=mix(mix(a[i],a[i+1],fract(u)),mix(a[i+601],a[i+602],fract(u)),t);
        if(inv<1.f/22.f || inv>1.f/6.f) continue;
        float r=1.f/inv;
        float theta=atan2(q.y*sin(phi)*v.z+cos(phi)*v.w,q.x*sin(phi))+atan2(v.y,v.x);
        float dop=sqrt(1.f-3.f*inv)/(1.f+d.x*v.w*inv*sqrt(inv));
        float alpha=saturate((r-6.f)*2.f)*saturate((22.f-r)/6.f)*saturate(z.mode.y);
        c=c*(1.f-alpha)+radialLight(field,r,theta,dop,z.mode);
      }
      return c;
    }
    kernel void radialDisk(device const float* field [[buffer(0)]],constant RadialArgs& z [[buffer(1)]],
        device const float* table [[buffer(2)]],texture2d<half,access::write> dst [[texture(0)]],
        uint2 p [[thread_position_in_grid]]) {
      float pitch=2.f*z.mode.x/float(dst.get_height());
      float2 d=(float2(p)+.5f-.5f*float2(dst.get_width(),dst.get_height()))*pitch;
      float3 c=radialSample(d,z,field,table);
      if(abs(length(d)-5.19615242f)<=.36f) {
        for(int j=-1;j<=1;j++) for(int i=-1;i<=1;i++) {
          if(i!=0||j!=0) c+=radialSample(d+float2(i,j)*pitch/3.f,z,field,table);
        }
        c/=9.f;
      }
      dst.write(half4(half3(c),1.h),p);
    }
    """
}
