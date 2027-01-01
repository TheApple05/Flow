// U bands 2 and 3 carry the morning layer and the warmer rising plumes.
// Separate from depth-writing liquid so translucent wisps can overlap.
fn fog_hash(p:vec2<f32>)->f32 {
    let q=fract(p.xyx*vec3<f32>(0.1031,0.1030,0.0973));
    let r=q+dot(q,q.yzx+33.33);
    return fract((r.x+r.y)*r.z);
}
fn fog_noise(p:vec2<f32>)->f32 {
    let q=floor(p);
    let f=smoothstep(vec2<f32>(0.0),vec2<f32>(1.0),fract(p));
    return mix(mix(fog_hash(q),fog_hash(q+vec2<f32>(1.0,0.0)),f.x),
               mix(fog_hash(q+vec2<f32>(0.0,1.0)),fog_hash(q+vec2<f32>(1.0)),f.x),f.y);
}
// Sun and weather are fixed for a whole draw. Small offsets retain
// sub-pixel detail regardless of world position.
fn pipeline_fragment(input:PipelineInput) -> vec4<f32> {
    let band = floor((input.uv+vec2<f32>(0.5))/4.0);
    let local = input.uv-4.0*band;
    let p=select(local,(floor(local*12.0)+vec2<f32>(0.5))/12.0,band.x>0.5);
    let time=u32(band.y);
    let sun=sin(f32(time&1023u)*(6.2831853/1024.0));
    let storm=f32(time>>10u)/7.0;
    let light=mix(vec3<f32>(0.11,0.17,0.26),vec3<f32>(1.0),smoothstep(-0.12,0.35,sun))
         *mix(vec3<f32>(1.0),vec3<f32>(0.38,0.49,0.56),storm);
    let mist=vec3<f32>(0.84,0.95,0.96)*light;
    let info=pow(clamp(input.color.rgb,vec3<f32>(0.0),vec3<f32>(1.0)),vec3<f32>(1.0/2.2));
    let age=input.color.a;
    if band.x>=2.0 {
        let steam=info.x>0.5;
        let uv=select(local,(floor(local*16.0)+0.5)/16.0,band.x>2.5);
        let center=uv*2.0-1.0;
        let envelope=1.0-smoothstep(0.046,0.99,dot(center,center));
        if envelope<0.031 {discard;}
        let rise=select(0.32,2.3,steam);
        let off=vec2<f32>(info.y*53.0-info.z,info.z*rise);
        let n=fog_noise(uv*vec2<f32>(3.8,1.93)+off);
        let fine=fog_noise(uv*vec2<f32>(7.1,5.0)+off*2.0+1.7*n);
        let alpha=age*envelope*(0.21+0.73*n+0.35*fine)*select(0.35,0.49,steam);
        if alpha<0.009 {discard;}
        let gold=vec3<f32>(1.0,0.68,0.46);
        let sky=mix(mist,gold,0.49*(1.0-storm)*(1.0-smoothstep(0.0,0.36,abs(sun))));
        return vec4<f32>(mix(sky,vec3<f32>(0.94)*light,select(0.0,0.55,steam)),alpha);
    }
    let form=u32(round(info.x*5.0));
    let point=p*2.0-1.0;
    let side=abs(point.y);
    let x=point.x;
    let tone=info.y;
    if form==5u {
        let delta=length(point)-0.74;
        let wave=1.0-smoothstep(0.022,0.093,abs(delta));
        let opacity=wave*age*0.64;
        if opacity<0.015 {discard;}
        let water=mix(vec3<f32>(0.06,0.18,0.19)*light,mist,0.35+0.53*smoothstep(-0.048,0.05,delta));
        return vec4<f32>(water,opacity);
    }
    var pigment=vec3<f32>(0.0);
    if form==0u {
        let width=0.53-0.54*abs(x+0.06)-0.13*x+0.031*sin(24.0*x);
        if side>width && !(x<0.0 && side<0.032) {discard;}
        let vein=min(side,abs(fract(2.95*x-3.9*side)-0.5)*0.57);
        pigment=mix(vec3<f32>(0.117,0.245,0.023),vec3<f32>(0.66,0.29,0.032),tone*tone);
        pigment+=vec3<f32>(0.12,0.085,0.01)*(1.0-smoothstep(0.012,0.042,vein));
        pigment*=0.73+0.4*smoothstep(-0.051,0.14,point.y);
    } else if form==1u {
        let petal=vec2<f32>((x-0.16)/0.79,(side-0.17)/0.47);
        if dot(petal,petal)>1.0 || side>0.54*(x+0.79) {discard;}
        pigment=mix(vec3<f32>(0.86,0.205,0.29),vec3<f32>(1.0,0.74,0.83),clamp(0.45+0.7*x+0.15*tone,0.0,1.0));
    } else if form==2u {
        let bark=abs(point.y-0.066*sin(5.0*x));
        if bark>0.078 && !(x>0.0 && x<0.61 && abs(point.y-0.65*x)<0.049) {discard;}
        pigment=vec3<f32>(0.275,0.126,0.036)*(0.48+0.55*tone+0.29*smoothstep(-0.02,0.04,point.y));
    } else if form==3u {
        if min(length(point),min(length(point-vec2<f32>(0.56,0.34)),length(point+vec2<f32>(0.19,0.54))))>0.21 {discard;}
        pigment=vec3<f32>(0.85,0.61,0.073);
    } else {
        let leg=min(abs(x+0.58*side-0.05),min(abs(x-0.44*side-0.21),abs(x+0.49+0.35*side)));
        let body=length(point*vec2<f32>(1.7,6.5));
        if body>1.0 && (side>0.91 || leg>0.042) {discard;}
        pigment=vec3<f32>(0.012,0.018,0.019)+vec3<f32>(0.08,0.132,0.168)*(1.0-smoothstep(0.1,0.57,body));
    }
    return vec4<f32>(pigment*light,age*0.97);
}
