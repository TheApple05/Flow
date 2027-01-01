// The water surface and the canopy use separate height samples. A tree can
// reflect in a covered stream without hiding that stream from the scanner.
fn bank_cell(pos:vec2<f32>) -> i32 {
    let width = i32(banks[0].w);
    let c = vec2<i32>(floor(pos));
    if any(c<vec2<i32>(0)) || any(c>=vec2<i32>(width)) { return -1; }
    return 2+2*(c.y*width+c.x);
}
fn bank_color(t:f32) -> vec3<f32> {
    let n=u32(t);
    let rgb=vec3<f32>(vec3<u32>(n>>16u,(n>>8u)&255u,n&255u))/255.0;
    return rgb*rgb;
}
fn river_mirror(pos:vec3<f32>, ray:vec3<f32>, daylight:vec3<f32>, sky:vec3<f32>) -> vec3<f32> {
    var dist=0.61;
    for(var n=0;n<9;n=n+1) {
        let spot=pos+dist*ray;
        let index=bank_cell(spot.xz);
        if index<0 { break; }
        let bed=banks[index];
        let top=banks[index+1];
        let leaf=spot.y<top.x && spot.y>top.x-4.4;
        let solid=bed.x>spot.y && top.z<=0.0;
        if solid || leaf {
            let tint=bank_color(select(bed.y,top.y,leaf));
            let lamp=bed.w*bed.w*vec3<f32>(1.0,0.49,0.16);
            let falloff=1.0-smoothstep(4.0,23.0,dist);
            let shade=select(0.22+0.51*bed.z,0.32+0.21*ray.y,leaf);
            return mix(sky,tint*(shade*daylight+lamp)+0.46*lamp,0.98*falloff);
        }
        dist=dist*1.39+0.14;
    }
    return sky;
}
fn pipeline_fragment(input:PipelineInput) -> vec4<f32> {
    let tags=floor((input.uv+vec2<f32>(64.0))/512.0);
    let bits=u32(tags.y);
    let voxel=(bits&64u)!=0u;
    let real=(bits&1u)!=0u;
    let grid=input.uv-tags*512.0;
    let uv=select(grid,(floor(grid*16.0)+0.5)/16.0,voxel);
    let p=uv*(6.2831853/256.0);
    let t=select(frame.time,floor(frame.time*12.0)/12.0,voxel);
    let detail=1.0-smoothstep(0.044,0.19,max(length(dpdx(input.uv)),length(dpdy(input.uv))));
    let position=input.position+banks[0].xyz;
    let plane=cross(dpdx(input.position),dpdy(input.position));
    let geom=plane*inverseSqrt(max(1e-20,dot(plane,plane)));
    let up=select(geom,-geom,geom.y<0.0);
    let eye=normalize(frame.eye-input.position);
    let thunder=clamp(banks[1].y,0.0,1.0);
    let angle=banks[1].x*6.2831853;
    let sun=normalize(vec3<f32>(cos(angle),sin(angle),-0.115));
    let lit=smoothstep(-0.14,0.44,sun.y);
    let shadow=pow(f32((bits>>2u)&15u)/15.0,1.64);
    let dusk=1.0-smoothstep(0.02,0.46,abs(sun.y));
    let home=bank_cell(position.xz);
    if home<0 { discard; }
    let bottom=banks[home];
    let surface=banks[home+1];
    let depth=surface.z;
    let turbidity=clamp(surface.w,0.0,1.0);
    let open=smoothstep(0.5,7.0,depth);
    let encoded_flow=u32(tags.x);
    let roughness=1.0-f32((encoded_flow>>5u)&15u)/15.0;
    let foam_enabled=(encoded_flow&31u)<16u;
    let impact=select(0.0,f32(encoded_flow&15u)/15.0,foam_enabled);
    let drift=dot(p,vec2<f32>(35.0,13.0))-t*2.63;
    let wind=dot(p,vec2<f32>(-22.0,59.0))-t*3.35;
    let shear=sin(dot(p,vec2<f32>(175.0,191.0))+1.61*sin(drift)-t*4.1);
    let bow=cos(dot(p,vec2<f32>(257.0,-113.0))+1.17*cos(wind)-t*3.3);
    let ripple=sin(dot(p,vec2<f32>(-510.0,357.0))+1.6*bow+t*5.22);
    let micro=vec2<f32>(0.7*shear+0.53*ripple+cos(drift),0.78*bow+0.49*ripple+sin(wind));
    let agitation=roughness*(0.014+0.022*open+0.035*thunder)+0.11*impact;
    let normal=normalize(up+vec3<f32>(micro.x,0.0,micro.y)*agitation*detail*banks[1].w);
    let cosine=clamp(abs(dot(normal,eye)),0.0,1.0);
    let reflected=reflect(-eye,normal);
    let fresnel=0.022+0.978*pow(1.0-cosine,5.0);
    let zenith=mix(vec3<f32>(0.009,0.021,0.06),vec3<f32>(0.085,0.32,0.65),lit);
    let horizon=mix(vec3<f32>(0.047,0.079,0.13),vec3<f32>(0.67,0.84,0.91),lit)
        +dusk*vec3<f32>(0.79,0.23,0.071)*max(0.0,dot(reflected,sun));
    let sky=mix(horizon,zenith,smoothstep(-0.06,0.89,reflected.y));
    let weather=mix(vec3<f32>(1.0),vec3<f32>(0.35,0.43,0.52),thunder);
    let daylight=mix(vec3<f32>(0.061,0.093,0.17),vec3<f32>(1.0),lit)*weather;
    let glare=pow(max(0.0,dot(reflected,sun)),select(154.0,289.0,real))*(1.0-thunder)*shadow;
    let mirror=river_mirror(position,reflected,daylight,weather*sky)
        +glare*vec3<f32>(1.61,1.31,0.76)*(0.71+detail);
    let refracted=refract(-eye,normal,0.751);
    let next=bank_cell(position.xz+refracted.xz*min(depth,6.0)*banks[1].z);
    let destination=banks[select(home,next,next>=0)];
    let through=exp(-min(depth,24.0)*vec3<f32>(0.46,0.141,0.086))*(1.0-turbidity);
    let dark=mix(vec3<f32>(0.034,0.28,0.23),vec3<f32>(0.002,0.029,0.096),smoothstep(2.0,15.0,depth));
    let blue=mix(dark,input.color.rgb,0.39+0.48*turbidity);
    let glow=vec3<f32>(1.0,0.52,0.17)*bottom.w*bottom.w;
    let water=(blue+bank_color(destination.y)*through*0.42)*(daylight*(0.23+0.75*bottom.z)+glow);
    let silver=clamp(0.055+fresnel+0.079*thunder,0.0,1.0);
    var color=mix(water,mirror,silver);
    if eye.y<0.0 {
        let total=1.0-smoothstep(0.62,0.72,cosine);
        color=mix(0.66*sky*weather,water*0.67+0.11*daylight,total);
    }
    let crest=max(roughness,impact)*smoothstep(0.10,0.25,length(up.xz))*smoothstep(0.16,0.86,cos(drift)+0.38*sin(wind));
    let lace=0.17*shear+0.11*bow+0.12*ripple+0.078*sin(wind*11.0+3.12*bow);
    let foam=select(0.0,smoothstep(0.52,1.06,0.94*impact+0.68*crest+lace*detail*max(roughness,impact)),foam_enabled);
    color=mix(color,vec3<f32>(0.76,0.91,0.95)*(daylight+glow),foam);
    let alpha=clamp(0.36+0.46*open+0.42*silver+0.44*foam+0.36*turbidity,0.0,1.0);
    // The low-cost fallback receives three discrete rings of alpha. The
    // bank buffer lets us replace them with a continuous per-pixel blend.
    let edges=min(position.xz, vec2<f32>(banks[0].w)-position.xz);
    let margin=min(edges.x,edges.y);
    let ring=clamp(floor(margin),1.0,3.0)/3.0;
    let weight=smoothstep(1.0,4.0,margin);
    return vec4<f32>(color,alpha*min(1.0,input.color.a/ring)*weight);
}
