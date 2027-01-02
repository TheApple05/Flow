// Texture coordinates repeat every 256 blocks. A 512-wide band per material
// leaves a guard margin around both ends when rasterising far from spawn.
fn pipeline_fragment(input: PipelineInput) -> vec4<f32> {
    let flags = floor((input.uv + vec2<f32>(64.0)) / 512.0);
    let bits = u32(flags.y);
    let voxel = (bits & 64u) != 0u;
    let grid = input.uv - flags * 512.0;
    let uv = select(grid, (floor(grid * 16.0) + vec2<f32>(0.5)) / 16.0, voxel);
    let realistic = f32(bits & 1u);
    let encoded_flow = u32(flags.x);
    let roughness = 1.0 - f32((encoded_flow >> 5u) & 15u) / 15.0;
    let foam_enabled = (encoded_flow & 31u) < 16u;
    let impact = select(0.0, f32(encoded_flow & 15u) / 15.0, foam_enabled);
    let light = pow(f32((bits >> 2u) & 15u) / 15.0, 2.2);
    let p = uv * (6.2831853 / 256.0);
    let t = select(frame.time, floor(frame.time * 10.0) * 0.1, voxel);
    let footprint = max(length(dpdx(input.position)), length(dpdy(input.position)));
    let detail = 1.0 - smoothstep(0.022, 0.13, footprint);

    // Derive the reflecting plane from this frame's displaced vertices, so
    // boat wakes and collisions change the reflection as the crest goes by.
    let plane = cross(dpdx(input.position), dpdy(input.position));
    let geometric = plane * inverseSqrt(max(dot(plane, plane), 1e-20));
    let up = select(-geometric, geometric, geometric.y >= 0.0);
    // Negative U is reserved for verified sides of falling water. Its
    // height is distance below the exposed head, never height above sea.
    // Sample by travel time so material accelerates without sliding up
    // at the boundary between two blocks or across a section seam.
    if flags.x < 0.0 {
        let drop=max(0.0,uv.y);
        let travel=(sqrt(1.0+19.62*drop)-1.0)/9.81-t;
        let broken=smoothstep(0.18,8.0,drop);
        let seam=sin(p.x*123.0+travel*4.7);
        let braid=sin(p.x*501.0-travel*6.3+0.86*seam);
        let x=p.x+0.0014*(0.64*seam+braid)*(0.38+broken);
        let shoulder=cos(x*943.0+travel*11.3+1.41*braid);
        let ribbon=sin(x*1491.0+travel*33.6+1.3*shoulder);
        let spray=cos(x*3169.0-travel*79.6+2.1*ribbon);
        let thread=0.5+0.18*shoulder+0.15*braid+detail*(0.105*ribbon+0.065*spray);
        let veil=smoothstep(0.19,0.86,thread);
        let froth=select(0.0,smoothstep(0.32,0.84,thread+0.13*broken), (bits&2u)!=0u);
        let sky=0.044+light*0.956;
        let film=mix(vec3<f32>(0.017,0.103,0.155),vec3<f32>(0.12,0.39,0.41),veil);
        let pearl=mix(film,vec3<f32>(0.73,0.90,0.96),froth*(0.49+0.41*broken));
        let glint=detail*smoothstep(0.69,0.91,thread)*(0.29+0.28*realistic);
        let alpha=0.12+0.19*veil+0.43*froth+0.11*glint;
        if flags.x < -1.5 {
            // The region reports actual eighths crossing the downward
            // face. A weak release divides into fingers. A full release
            // fills the gaps between them and catches more sky.
            let flow=sqrt(clamp(input.color.a,0.0,1.0));
            let edge=0.18*seam+0.31*braid+0.08*ribbon;
            let tongue=smoothstep(-0.52,0.34,edge+0.92*flow-0.40);
            // At the lip a continuous sheet turns the sky towards the
            // viewer. Ridges farther down split and entrain air. Travel
            // time and drop are continuous through stacked cells.
            let lip=1.0-smoothstep(0.0,0.39,drop);
            let trail=smoothstep(0.08,1.67,drop+0.14*seam);
            let rib=0.48*shoulder+0.37*braid+0.15*detail*ribbon;
            let along=vec3<f32>(abs(up.z),0.0,abs(up.x));
            let eye=normalize(frame.eye-input.position);
            let facing=select(-up,up,dot(eye,up)>0.0);
            let roll=vec3<f32>(0.0,1.31*lip+0.24*rib,0.0);
            let normal=normalize(facing+along*(0.53*rib+0.15*seam)+roll);
            let ray=reflect(-eye,normal);
            let highlight=smoothstep(0.03,0.5,ray.y)*(1.0-smoothstep(0.48,0.99,ray.y));
            let torn=thread+0.18*trail+0.105*seam+0.064*detail*spray;
            let churn=select(0.0,smoothstep(0.28,0.82,torn)*(0.21+0.79*trail),(bits&2u)!=0u);
            let clean=mix(vec3<f32>(0.005,0.057,0.098),vec3<f32>(0.063,0.55,0.47),veil);
            let shine=(0.21+0.59*highlight)*vec3<f32>(0.73,0.93,1.0);
            let fold=mix(clean,shine,0.28*lip+0.61*highlight);
            let milk=mix(vec3<f32>(0.38,0.75,0.78),vec3<f32>(0.98,0.99,0.94),froth);
            let pale=mix(fold,milk,churn*(0.48+0.52*flow));
            let cover=(0.11+0.73*tongue+0.13*highlight)*(0.65+0.35*flow);
            return vec4<f32>((pale+0.69*glint)*sky,cover);
        }
        return vec4<f32>((pearl+glint)*sky,alpha);
    }
    if ((bits & 128u) != 0u) {
        let diffuse=abs(dot(up,vec3<f32>(-0.465,0.795,0.389)));
        return vec4<f32>(vec3<f32>(0.31,0.56,0.66)*(0.19+0.81*diffuse),1.0);
    }
    let eye = normalize(frame.eye - input.position);
    let a = dot(p, vec2<f32>(35.0, 13.0)) - t * 2.63;
    let b = dot(p, vec2<f32>(-22.0, 59.0)) - t * 3.35;
    let chop = sin(dot(p, vec2<f32>(109.0, 317.0)) - t * 4.21 + 0.55*sin(a));
    let eddy = cos(dot(p, vec2<f32>(503.0, -111.0)) - t * 5.75 + 0.55*sin(b));
    if ((bits & 2u) != 0u) {
        // Track narrow folds where a bundle of light rays converges.
        // Cross the long trains with a shorter one and vary their strength
        // slowly over the bed. Integer wave numbers keep the 256 block wrap.
        let u=sin(dot(p,vec2<f32>(179.0,57.0))+0.98*chop+0.81*sin(b)+t);
        let v=cos(dot(p,vec2<f32>(-46.0,203.0))+0.84*eddy+0.90*cos(a)-0.71*t);
        let w=sin(dot(p,vec2<f32>(315.0,-178.0))+1.67*u+0.82*v-t*2.09);
        let k=vec3<f32>(0.89*u,1.19*v,0.48*w)*(1.12+0.22*sin(a)*cos(b));
        let xx=1.0+dot(k,vec3<f32>(0.908,0.049,0.758));
        let zz=1.0+dot(k,vec3<f32>(0.092,0.951,0.242));
        let xz=dot(k,vec3<f32>(0.289,-0.216,-0.428));
        let area=abs(xx*zz-xz*xz);
        let span=0.086+min(0.32,footprint*3.0);
        let blade=(1.0-smoothstep(0.0,span,area))*sqrt(0.086/span);
        let pool=0.25*(1.0-smoothstep(0.0,0.53,area));
        let focus=min(1.0,blade+pool);
        let spectrum=mix(vec3<f32>(0.67,0.97,1.0),vec3<f32>(1.0,0.92,0.72),0.5+0.5*sin(b));
        return vec4<f32>(input.color.rgb*spectrum*light,input.color.a*focus*detail);
    }
    let ripples = vec2<f32>(cos(a) + 0.52*eddy, cos(b) + 0.73*chop);
    let strength = select(0.129+0.051*realistic,0.04+0.036*realistic,voxel);
    let steepness = strength*roughness + 0.09*impact;
    let n = normalize(up + vec3<f32>(ripples.x, 0.03, ripples.y) * steepness * detail);
    let ray = reflect(-eye, n);
    let facing = clamp(abs(dot(n, eye)), 0.0, 1.0);
    let fresnel = 0.022 + 0.978*pow(1.0-facing, 5.0);
    let sky = mix(vec3<f32>(0.70,0.86,0.95), vec3<f32>(0.13,0.37,0.65),
                  smoothstep(0.0, 0.92, ray.y));
    let glint = pow(clamp(dot(ray, vec3<f32>(0.409, 0.709, 0.574)), 0.0, 1.0), 106.0) * detail;
    let crest = max(roughness, impact)*smoothstep(0.71, 1.32, sin(a) + 0.42*sin(b));
    let swing = smoothstep(-0.21,0.32,dot(eye.xz,n.xz));
    let energy = select(roughness,0.0,voxel);
    let side = 1.0-energy*(0.43-0.40*swing);
    let shallows = input.color.rgb * (0.67 + crest*0.73)*side;
    let lip = smoothstep(0.07,0.44,length(up.xz))*energy*detail;
    let tip = lip*smoothstep(-0.21,0.73,0.61*eddy+0.57*chop);
    let stripe = exp(-14.0*abs(ray.y-0.095))*energy*detail+0.84*tip;
    let sheen = mix(shallows, sky, clamp(0.08 + fresnel + 0.23*stripe,0.0,1.0));

    // Steep moving crests and turbulent impact zones aerate. Break the edge
    // into wind-streaked threads and bubble clusters at resolvable distances.
    let strain = length(up.xz);
    let breaker = crest * smoothstep(0.086,0.24,strain);
    let radial = length(fract(uv) - vec2<f32>(0.5) + 0.085*vec2<f32>(eddy,chop));
    let eddy_lift = 1.0 - smoothstep(0.21,0.62,radial);
    let air = clamp((0.28 + 0.66*eddy_lift)*impact + 0.75*breaker + 0.61*tip, 0.0, 1.0);
    let lace = 0.5 + 0.20*chop + 0.16*eddy +
        0.14*sin(dot(p,vec2<f32>(932.0,631.0)) - 2.5*t + chop + eddy);
    let foam = select(0.0, mix(air, smoothstep(0.63,0.89,air + lace*0.58), detail), foam_enabled);
    let color = mix(sheen + vec3<f32>(glint), vec3<f32>(0.77,0.92,0.97), foam);
    let cover = 0.21 + realistic*0.21 + 0.45*fresnel + 0.26*glint + 0.28*stripe;
    let opacity = mix(cover, 0.91, foam) * input.color.a;
    return vec4<f32>(color * (0.035 + 0.965*light), opacity);
}
