import Metal

/// Per-frame inputs for the native counterpart of worlds/gr.rs. Camera
/// motion and playback always use the same integration step and pixel grid.
struct KerrFrame: Sendable {
  let view, disk, mode, flare: SIMD4<Float>

  init(_ frame: WorldFrame, technical: Bool) {
    let c = frame.config
    let a = c.camera.map(Float.init)
    let p = c.values.map(Float.init)
    view = SIMD4(a[0], a[1], a[2], Float(frame.tick) * 0.45)
    disk = SIMD4(a[3], a[4], p[0], p[1])
    mode = SIMD4(p[2], technical ? 1 : 0, c.mode == 1 ? 1 : 0, 0)
    flare = c.key == "gr-flare" ? SIMD4(p[3], p[4], p[5], 0) : .zero
  }

  // A static copy of Rust's exact seamless emission field. No I/O or
  // procedural regeneration in the camera loop.
  static let filaments: MTLBuffer? = {
    guard let gpu = StudyGPU.shared, let data = phaseglass_disk_filaments() else { return nil }
    return gpu.device.makeBuffer(bytes: data, length: 1024 * 512 * 4)
  }()

  static let source = """
    struct KerrArgs { float4 view, disk, mode, flare; };
    constant float tauK=6.28318530718f;
    uint skyHash(int2 cell, int period) {
      uint h=uint(cell.x & (period-1))*0x9e3779b9u ^ uint(cell.y)*0x85ebca6bu;
      h=(h^(h>>16))*0x7feb352du;
      h=(h^(h>>15))*0x846ca68bu;
      return h^(h>>16);
    }
    float skyNoise(float2 p,int n) {
      int2 i=int2(floor(p));
      float2 f=smoothstep(0.f,1.f,fract(p));
      return mix(mix(float(skyHash(i,n)),float(skyHash(i+int2(1,0),n)),f.x),
        mix(float(skyHash(i+int2(0,1),n)),float(skyHash(i+1,n)),f.x),f.y)*4.65661287e-10f-1.f;
    }
    float3 skyStar(float2 p,int n) {
      uint h=skyHash(int2(floor(p)),n);
      if((h&7u)!=1u) return 0.f;
      float2 d=abs(fract(p)-.19f-float2((h>>3)&255u,(h>>11)&255u)*(.62f/255.f));
      float r=dot(d,d);
      if(r>.1f) return 0.f;
      float f=float((h>>19)&1023u)/1023.f;
      float axis=min(d.x,abs(.5f*d.x-.8660254f*d.y));
      float core=exp(-310.f*r)+.018f*exp(-52.f*r);
      float flux=core*(.092f+3.6f*powr(f,12.f))+.35f*exp(-1200.f*axis*axis-45.f*r)*powr(f,64.f);
      return flux*((h>>29)<2u ? float3(1,.66,.36) : float3(.62,.78,1));
    }
    float3 kerrSky(float az,float lat) {
      float2 p=float2(az/tauK,lat);
      float lane=lat+.44f*sin(az)+.24f*cos(az);
      float rough=skyNoise(p*float2(16,7),16)+.5f*skyNoise(p*float2(64,21),64)
        +.33f*skyNoise(p*float2(256,80),256);
      float q=lane+.1f*rough;
      float fog=exp(-12.f*q*q), mist=max(0.f,rough+.56f);
      float3 c=mix(float3(.26,.53,1),float3(.79,.46,.31),saturate(.42f+.32f*cos(az)+.21f*rough));
      return .48f*(c*(.0007f+.011f*mist*mist*fog)+skyStar(p*float2(256,42),256)
        +skyStar(p*float2(1024,152),1024)*(.18f+fog*.48f));
    }
    float filament(device const float* field,float phi,float freq,float depth,float epoch) {
      float u=(phi-(fract(epoch)-.5f)*66.f*freq)/tauK+depth*.47f+floor(epoch)*.381f;
      float2 p=float2(fract(u)*1024.f,clamp(depth,0.f,.997f)*512.f);
      uint i=uint(p.y)*1024u+uint(p.x);
      uint j=uint(p.y)*1024u+((uint(p.x)+1u)&1023u);
      return mix(mix(field[i],field[j],fract(p.x)),mix(field[i+1024],field[j+1024],fract(p.x)),fract(p.y));
    }
    float3 diskLight(constant KerrArgs& z, device const float* field,float r,float az,float l) {
      float a=z.disk.z, k=r*sqrt(r);
      float g=sqrt(max(.02f,1.f-3.f/r+2.f*a/k))/max(.1f,1.f+(a-l)/k);
      float inner=max(0.f,r-z.disk.w);
      float envelope=(1.f-exp(-3.5f*inner))*smoothstep(0.f,18.4f,40.f-r);
      if(z.mode.z>0.f) {
        float3 tint=g<1.f ? mix(float3(1,.06,.025),float3(1),saturate((g-.48f)/.52f))
                          : mix(float3(1),float3(.26,.53,1),saturate((g-1.f)*2.6f));
        return tint*envelope*z.mode.x*.68f;
      }
      float power=powr(z.disk.w/r,2.45f)*g*g*g*z.mode.x*envelope;
      float3 c=float3(1,.73,.42)*(1.45f*power);
      if(z.mode.y==0.f) {
        float depth=log(r/3.f)/2.85f, t=z.view.w/66.f, freq=1.f/(k+a);
        float f=mix(filament(field,az,freq,depth,t),filament(field,az,freq,depth,t+.5f),abs(fract(t)*2.f-1.f));
        float temp=powr(z.disk.w/r,.74f)*g*(.93f+.23f*f);
        float3 hot=mix(float3(1,.107,.018),float3(1,.46,.11),saturate((temp-.28f)*2.5f));
        hot=mix(hot,float3(1,.91,.71),saturate((temp-.68f)*2.85f));
        hot=mix(hot,float3(.65,.83,1),saturate((temp-1.03f)*4.f));
        c=hot*min(10.f,power*(1.49f+3.7f*exp(-inner*1.7f))*exp(f*2.14f));
      }
      if(z.flare.z>0.f) {
        float orbit=z.flare.x, theta=z.view.w/(orbit*sqrt(orbit)+a);
        float d2=r*r+orbit*orbit-2.f*r*orbit*cos(az-theta);
        c+=float3(.62f,1.18f,1.5f)*z.flare.z*exp(-.5f*d2/(z.flare.y*z.flare.y))*g*g*g;
      }
      return c;
    }
    float3 traceDisk(float2 xy,constant KerrArgs& z,device const float* field,thread bool& grazing) {
      float a=z.disk.z, a2=a*a;
      float m=sin(z.view.y), co=cos(z.view.y), l=-xy.x*co;
      float q=xy.y*xy.y+(xy.x*xy.x-a2)*m*m;
      if(q<=0.f) return 0.f;
      float b=q+l*l-a2, c=q+(l-a)*(l-a), h=.054f*rsqrt(dot(xy,xy)+4.f);
      float horizon=.999f/(1.f+sqrt(1.f-a2));
      float u=0.f, phi=0.f, dm=xy.y*co;
      float origin=z.view.x-atan2(l*m,dm);
      // Kick-drift-kick, carrying the half-step velocities between iterations.
      float du=1.f;
      dm-=.5f*h*m*(b+2.f*a2*m*m);
      float3 light=0.f;
      float transmission=1.f;
      for(int step=0;step<255;step++) {
        // Long paths wind around the critical curve. Flag these pixels
        // identically in playback, during camera edits and in stills.
        if(step==96) grazing=true;
        float u0=u, m0=m;
        u+=h*du;
        m+=h*dm;
        float kick=-h*m*(b+2.f*a2*m*m);
        if(u>=horizon) break;
        if(u<=0.f) {
          if(z.mode.y+z.mode.z==0.f) {
            float mu=clamp(mix(m0,m,u0/(u0-u)),-1.f,1.f);
            light+=transmission*kerrSky(origin+phi+atan2(l*mu,dm+.5f*kick),asin(mu));
          }
          break;
        }
        float am=a2*m*m;
        float dphi=h*(l*am/(q+am)+a*(2.f*u-a*l*u*u)/(1.f-2.f*u+a2*u*u));
        if(m*m0<=0.f && m!=m0) {
          float f=m0/(m0-m);
          float r=1.f/mix(u0,u,f);
          if(r>=z.disk.w && r<=40.f) {
            float az=origin+phi+f*dphi+(dm+.5f*kick<0.f ? .5f*tauK : 0.f);
            light+=transmission*diskLight(z,field,r,az,l);
            if(r<=24.f || transmission<1.f) break;
            transmission=smoothstep(24.f,40.f,r);
          }
        }
        phi+=dphi;
        du+=h*u*(-b+u*(3.f*c-2.f*a2*q*u));
        dm+=kick;
      }
      return light;
    }
    kernel void rayDisk(device const float* field [[buffer(0)]],constant KerrArgs& z [[buffer(1)]],
                        texture2d<half,access::write> dst [[texture(0)]],uint2 p [[thread_position_in_grid]]) {
      float2 scale=float2(4,-2)*(11.f/z.view.z)/float2(dst.get_width(),dst.get_height());
      float2 xy=(float2(p)+.5f-.5f*float2(dst.get_width(),dst.get_height()))*scale
        -z.disk.xy*float2(11,-11)/z.view.z;
      bool grazing=false;
      float3 radiance=traceDisk(xy,z,field,grazing);
      if(grazing) {
        // Integrate four subpixel rays plus the central ray in linear light.
        for(int j=0;j<4;++j) {
          float2 offset=float2((j&1)?.32f:-.32f,(j&2)?.32f:-.32f);
          radiance+=traceDisk(xy+offset*scale,z,field,grazing);
        }
        radiance*=.2f;
      }
      dst.write(half4(half3(radiance),1.h),p);
    }
    """
}
