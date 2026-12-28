extension MetalLight {
  nonisolated static let source = """
    #include <metal_stdlib>
    using namespace metal;
    constant float2 corners[6]={{0,-1},{1,-1},{1,1},{0,-1},{1,1},{0,1}};
    struct Beam { float4 ends, color, profile; };
    struct Contact { float4 face, extent, color; };
    struct Out {
        float4 position [[position]];
        float3 uv;
        float4 color;
        float4 profile;
    };
    float4 clip(float2 point, float2 size) {
        return float4(point/size*float2(2,-2)+float2(-1,1),0,1);
    }
    // Reconstruct the transverse and spectral sample spacing at the fragment,
    // including a sub-point antialiasing floor. Never extrapolate a singular
    // differential near the critical angle across the whole screen.
    float sigma(float4 profile, float distance) {
        float2 pitch=profile.xy+distance*profile.zw;
        return min(11.0, sqrt(0.24+0.34*dot(pitch,pitch)));
    }
    vertex Out beamVertex(uint vertexID [[vertex_id]], uint index [[instance_id]],
            device const Beam *beams [[buffer(0)]], constant float4 &params [[buffer(1)]]) {
        Beam b=beams[index];
        float2 c=corners[vertexID];
        float2 d=b.ends.zw-b.ends.xy;
        float len=length(d);
        float2 axis=d/max(0.0001,len);
        float along=mix(-0.5,len+0.5,c.x);
        float offset=c.y*(params.w>0 ? 1.0 : 3.6*sigma(b.profile,along));
        float2 point=b.ends.xy+along*axis+float2(-axis.y,axis.x)*offset;
        return {clip(point,params.xy),float3(along,offset,len),b.color,b.profile};
    }
    fragment half4 beamFragment(Out in [[stage_in]], constant float4 &params [[buffer(0)]]) {
        float beyond=max(-in.uv.x,in.uv.x-in.uv.z);
        float coverage=1-smoothstep(-0.35,0.35,beyond);
        float y=in.uv.y;
        if(params.w>0) {
            float core=(1-smoothstep(0.02,0.90,abs(y)))*coverage;
            return half4(float4(in.color.rgb*core*in.color.a,core));
        }
        float w=sigma(in.profile, in.uv.x);
        // Unit integral per ray. A denser bundle at a focus is brighter.
        float density=0.39894228*exp(-0.5*y*y/(w*w))/w;
        float power=in.color.a*density*coverage;
        return half4(float4(in.color.rgb*power,power));
    }
    vertex Out contactVertex(uint vertexID [[vertex_id]], uint index [[instance_id]],
            device const Contact *hits [[buffer(0)]], constant float4 &params [[buffer(1)]]) {
        Contact b=hits[index];
        float2 uv=(corners[vertexID]*float2(2,1)-float2(1,0))*float2(12,30);
        float2 n=b.face.zw;
        float2 point=b.face.xy+n*uv.x+float2(-n.y,n.x)*uv.y;
        return {clip(point,params.xy),float3(uv,0),b.color,b.extent};
    }
    fragment half4 contactFragment(Out in [[stage_in]]) {
        float2 d=in.uv.xy*in.uv.xy;
        float edge=in.profile.y-abs(in.uv.y-in.profile.x);
        float mask=smoothstep(-0.2,0.6,edge);
        float spread=in.profile.z;
        float2 widths=float2(1.67,spread);
        float2 sigma=sqrt(widths*widths+in.profile.w*in.profile.w);
        float2 line=widths/sigma*exp(-0.5*d.y/(sigma*sigma));
        float facet=0.85*exp(-0.95*d.x)*line.x+0.084*exp(-1.6*d.x)*line.y;
        float pool=0.034*exp(-0.032*(d.x+d.y));
        float response=(mask*facet+pool)*in.color.a;
        return half4(float4(in.color.rgb*response,response));
    }

    struct Screen { float4 position [[position]]; float2 uv; };
    vertex Screen screenVertex(uint v [[vertex_id]]) {
        float2 uv=float2(v==1 ? 2:0,v==2 ? 2:0);
        return {float4(uv*float2(2,-2)+float2(-1,1),0,1),uv};
    }
    constexpr sampler linearFilter(coord::normalized, address::clamp_to_edge, filter::linear);
    // Filter before decimation to keep half-pixel rays stable while dragging.
    fragment half4 reduceLight(Screen in [[stage_in]],texture2d<half> src [[texture(0)]]) {
        float2 step=1.5/float2(src.get_width(),src.get_height());
        half4 result=0;
        for(int y=-1;y<=1;y++) {
            for(int x=-1;x<=1;x++) {
                half w=(x==0?0.5h:0.25h)*(y==0?0.5h:0.25h);
                result+=src.sample(linearFilter,in.uv+float2(x,y)*step)*w;
            }
        }
        return result;
    }
    fragment half4 spreadLight(Screen in [[stage_in]], texture2d<half> src [[texture(0)]]) {
        float2 d=0.53/float2(src.get_width(),src.get_height());
        float2 cross=float2(d.x,-d.y);
        return 0.21h*(src.sample(linearFilter,in.uv-d)+src.sample(linearFilter,in.uv+d)
                    +src.sample(linearFilter,in.uv-cross)+src.sample(linearFilter,in.uv+cross));
    }
    fragment half4 technicalFragment(Screen in [[stage_in]],texture2d<half,access::read> light [[texture(0)]],
            constant float4 &params [[buffer(0)]]) {
        float3 v=float3(light.read(uint2(in.position.xy)).rgb);
        float peak=max(v.r,max(v.g,v.b));
        float3 hue=v/max(peak,1e-6);
        float white=min(hue.r,min(hue.g,hue.b));
        if(params.z<0.5) hue=mix(hue*0.78,float3(0.18),smoothstep(0.32,0.78,white));
        float alpha=saturate(peak*1.35);
        return half4(float4(hue*alpha,alpha));
    }
    float3 encode(float3 linear) {
        return select(12.92*linear,1.055*pow(linear,float3(1.0/2.4))-0.055,linear>0.0031308);
    }
    fragment half4 screenFragment(Screen in [[stage_in]],texture2d<half,access::read> light [[texture(0)]],
            texture2d<half> glow [[texture(1)]],constant float4 &params [[buffer(0)]]) {
        float3 core=float3(light.read(uint2(in.position.xy)).rgb);
        float3 bloom=0.103*float3(glow.sample(linearFilter,in.uv).rgb);
        bool dark=params.z>0.5;
        float3 radiance=core+bloom*(dark?1.0:0.23);
        float peak=max(radiance.r,max(radiance.g,radiance.b));
        if(peak<0.00004) return half4(0);
        float3 hue=radiance/peak;
        float body=1-exp(-1.85*peak);
        float shoulder=1-exp(-0.185*max(0.0,peak-2.1));
        float3 rgb=encode(mix(hue,float3(1),shoulder)*body);
        float opacity=max(rgb.r,max(rgb.g,rgb.b));
        if(!dark) {
            float neutral=smoothstep(0.34,0.86,min(hue.r,min(hue.g,hue.b)));
            float3 ink=mix(encode(hue)*0.86,float3(0.28+0.72*smoothstep(1.0,4.0,peak)),neutral);
            opacity=sqrt(body);
            rgb=ink*opacity;
        } else {
            // Stationary sub-LSB dither prevents banding in faint halos.
            float noise=fract(52.982*fract(dot(in.position.xy,float2(0.06711056,0.00583715))));
            rgb=clamp(rgb+(noise-0.5)/255.0,0.0,1.0);
            opacity=max(rgb.r,max(rgb.g,rgb.b));
        }
        return half4(float4(rgb,opacity));
    }
    """
}
