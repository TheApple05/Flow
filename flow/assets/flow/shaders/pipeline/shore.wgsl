// Cove materials use only the public world pipeline. The four interpolants
// carry air coverage, fresh fraction, sediment and current speed. UV bands
// carry the local coordinates and per-draw controls, including the sun angle.
fn cove_hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031,0.1030,0.0973));
    q += dot(q, q.yzx + vec3<f32>(33.33));
    return fract((q.x+q.y)*q.z);
}
fn cove_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let a = f*f*(3.0-2.0*f);
    return mix(mix(cove_hash(i),cove_hash(i+vec2<f32>(1.0,0.0)),a.x),
               mix(cove_hash(i+vec2<f32>(0.0,1.0)),cove_hash(i+vec2<f32>(1.0,1.0)),a.x),a.y);
}
fn swell_slope(p:vec2<f32>,t:f32) -> vec2<f32>{
    let u=dot(p,vec2<f32>(1.71,-2.23))+t*1.56;
    let v=dot(p,vec2<f32>(3.21,4.65))+0.62*sin(u)-t*2.07;
    let m=cos(dot(p,vec2<f32>(-14.52,9.43))+0.85*sin(v)+t*3.29);
    let n=cos(dot(p,vec2<f32>(21.72,17.04))+0.61*sin(u)-t*3.93);
    let swell=vec2<f32>(0.84*cos(u)+0.54*m-0.36*n,0.68*sin(v)+0.35*n+0.47*m);
    return swell;
}
fn pipeline_fragment(input:PipelineInput) -> PipelineSurface {
    let bits=vec2<u32>(floor((input.uv+vec2<f32>(8.0))/64.0));
    let local=input.uv-64.0*vec2<f32>(bits);
    let kind=bits.x>>8u;
    let effects=(bits.x>>2u)&63u;
    let style=bits.x&3u;
    let cube=style==3u;
    let real=style==2u;
    let phase=f32(bits.y&1023u)*(6.2831853/1024.0);
    let storm=f32(bits.y>>10u)/7.0;
    let sun=normalize(vec3<f32>(cos(phase),sin(phase),-0.105));
    let noon=smoothstep(-0.12,0.35,sun.y);
    let dawn=(1.0-smoothstep(0.0,0.38,abs(sun.y)))*0.82;
    let day=mix(vec3<f32>(0.11,0.17,0.26),vec3<f32>(1.0),noon);
    let light=day*mix(vec3<f32>(1.0),vec3<f32>(0.38,0.49,0.56),storm);
    let t=select(frame.time, floor(frame.time*12.0)/12.0,cube);
    let p=select(local,(floor(local*16.0)+vec2<f32>(0.5))/16.0,cube);
    let dir=frame.eye-input.position;
    let face=normalize(dir);
    let span=length(dir);
    let depth=clamp(pipeline_scene_distance(input)-span,0.0,45.0);
    let detail=1.0-smoothstep(0.035,0.24,max(length(dpdx(input.uv)),length(dpdy(input.uv))));
    let plane=cross(dpdx(input.position),dpdy(input.position));
    let normal=plane*inverseSqrt(max(1e-20,dot(plane,plane)));
    let geom=select(normal,-normal,normal.y<0.0);
    let info=sqrt(clamp(input.color.rgb,vec3<f32>(0.0),vec3<f32>(1.0)));
    let age=input.color.a;
    let mist=vec3<f32>(0.84,0.95,0.96)*light;
    if kind==2u {
        let f=p*2.0-1.0;
        let r=dot(f,f);
        if r>0.94 { discard; }
        return PipelineSurface(vec4<f32>((0.68+0.32*r-0.31*f.y)*mist,0.87),input.position);
    }
    if kind==3u {
        let edging=cove_noise(p*3.2);
        if age<edging*0.4 { discard; }
        let wet=vec3<f32>(0.012,0.038,0.048)+0.26*pow(1.0-abs(face.y),4.0)*light;
        return PipelineSurface(vec4<f32>(wet,0.43*age),input.position);
    }
    if kind==1u {
        // A free fall stretches structures along its length. Narrow streams
        // accelerate and spread into aerated tails on the way down.
        let twist=0.06*sin(p.y*2.5+t*4.3)+0.16*age*sin(p.y*0.67+3.1*t);
        let q=vec2<f32>(p.x+twist,p.y+0.62*t+5.2*t*age);
        let ripple=cove_noise(q*vec2<f32>(8.3,0.82));
        let streak=cove_noise(q*vec2<f32>(3.31,0.42)+2.8);
        let f=0.63*streak+0.37*ripple;
        let edge=abs(info.x-0.5)*2.0;
        let plume=smoothstep(0.38,0.84,f+age*0.28);
        let gleam=pow(max(0.0,sin(35.0*q.x+0.87*ripple+age*3.2)),8.0);
        let blue=mix(vec3<f32>(0.095,0.39,0.45),vec3<f32>(0.29,0.62,0.68),streak);
        let col=mix(blue*light,mist,plume)+gleam*light*0.23*detail;
        let opacity=clamp(0.40+0.46*plume+0.14*gleam-0.23*edge,0.11,0.98);
        if f<0.065+0.20*edge*age { discard; }
        return PipelineSurface(vec4<f32>(col,opacity),input.position);
    }
    let speed=info.z;
    let foam=select(0.0,age,(effects&1u)!=0u);
    let mud=select(0.0,info.y,(effects&4u)!=0u);
    let fresh=info.x;
    let ripple=swell_slope(p,t);
    let slope=select(0.0,0.027+0.043*speed+0.049*storm,(effects&32u)!=0u);
    let n=normalize(geom+vec3<f32>(ripple.x,0.0,ripple.y)*detail*slope*select(1.0,1.37,real));
    let ray=reflect(-face,n);
    let cosine=clamp(abs(dot(n,face)),0.0,1.0);
    let horizon=1.0-smoothstep(0.03,0.60,ray.y);
    let under=face.y<0.0;
    let fresnel=0.024+0.976*pow(1.0-cosine,5.0);
    let refraction=1.0-smoothstep(0.58,0.69,cosine);
    let interfacial=select(fresnel,max(fresnel,refraction),under);
    let sky=mix(vec3<f32>(0.17,0.4,0.65),vec3<f32>(0.72,0.87,0.96),horizon);
    let toward=max(0.0,dot(ray,sun));
    let sunset=dawn*pow(toward,3.0);
    let horizon_color=mix(sky*light,vec3<f32>(1.0,0.49,0.18),sunset);
    let glint=pow(toward, mix(400.0,108.0,storm+0.15*speed))*(1.0-storm);
    let moon=pow(max(0.0,dot(ray,-sun)),196.0)*(1.0-noon);
    let reflection=horizon_color+vec3<f32>(1.0,0.91,0.74)*glint*(1.6+1.2*noon)+vec3<f32>(0.46,0.68,1.0)*moon;
    let salt=mix(vec3<f32>(0.022,0.42,0.38),vec3<f32>(0.012,0.068,0.125),smoothstep(0.3,11.0,depth));
    let river=mix(vec3<f32>(0.11,0.59,0.56),vec3<f32>(0.026,0.17,0.25),smoothstep(0.3,11.0,depth));
    let water=mix(mix(salt,river,fresh),vec3<f32>(0.24,0.18,0.085),mud*0.81);
    let path=select(depth,min(depth,0.64),kind==4u);
    let scattering=1.0-exp(-path*(0.154+0.29*mud-0.04*fresh));
    let shine=max(0.12,dot(sun,n));
    let lightpath=mix(0.48,1.18,shine)*(1.0-storm*0.32);
    let lip=select(0.0,1.0,kind==4u);
    let transmitted=mix(water,vec3<f32>(0.087,0.78,0.64),lip*0.82)*light*lightpath;
    let caustic=abs(ripple.x+0.64*ripple.y+0.35*sin(9.7*p.y+2.3*t));
    let focus=(1.0-smoothstep(0.0,0.17,caustic))*detail*exp(-path*0.42)*shine;
    let bend=select(0.0,focus,(effects&16u)!=0u);
    var col=mix(transmitted+0.36*bend*light,reflection,interfacial);
    if under {
        col=mix(horizon_color*0.92,vec3<f32>(0.0,0.14,0.20)*light,interfacial)+0.32*light*glint;
    }
    let advected=p+vec2<f32>(0.09,0.17)*t+0.061*ripple;
    let lace=cove_noise(advected*3.6);
    let froth=cove_noise(advected*13.6+lace);
    let bubbles=0.72*lace+0.28*froth;
    let filaments=1.0-smoothstep(0.0,0.078,abs(bubbles-0.57));
    let coverage=smoothstep(0.72,1.17,bubbles+foam*0.83+filaments*foam*0.43)*smoothstep(0.018,0.23,foam);
    let aeration=clamp(0.46*foam+0.71*coverage,0.0,1.0);
    col=mix(col,mist*(0.80+0.20*froth),aeration);
    let clear=select(1.0,clamp(0.11+0.83*scattering+0.83*interfacial+0.24*lip+0.39*glint,0.14,0.995),(effects&8u)!=0u);
    let alpha=mix(clear,1.0,aeration);
    return PipelineSurface(vec4<f32>(col,alpha),input.position);
}
