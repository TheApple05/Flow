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
    let footprint = max(length(dpdx(input.uv)), length(dpdy(input.uv)));
    let detail = 1.0 - smoothstep(0.022, 0.13, footprint);

    // Derive the reflecting plane from this frame's displaced vertices, so
    // boat wakes and collisions change the reflection as the crest goes by.
    let plane = cross(dpdx(input.position), dpdy(input.position));
    let geometric = plane * inverseSqrt(max(dot(plane, plane), 1e-20));
    let up = select(-geometric, geometric, geometric.y >= 0.0);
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
        // A mobile network of focused light on shallow, sunlit riverbeds.
        // This pass is drawn after opaque geometry and before ordinary water.
        let u = sin(dot(p,vec2<f32>(179.0,57.0)) + 0.73*chop + 0.85*sin(b) + t);
        let v = cos(dot(p,vec2<f32>(-46.0,203.0)) + 0.61*eddy + 0.88*cos(a) - 0.71*t);
        let focus = 1.0 - smoothstep(0.0,0.26,abs(u + v + 0.31*chop));
        return vec4<f32>(input.color.rgb * light, input.color.a * focus * detail);
    }
    let ripples = vec2<f32>(cos(a) + 0.52*eddy, cos(b) + 0.73*chop);
    let steepness = (0.04 + 0.036*realistic)*roughness + 0.09*impact;
    let n = normalize(up + vec3<f32>(ripples.x, 0.03, ripples.y) * steepness * detail);
    let ray = reflect(-eye, n);
    let facing = clamp(abs(dot(n, eye)), 0.0, 1.0);
    let fresnel = 0.022 + 0.978*pow(1.0-facing, 5.0);
    let sky = mix(vec3<f32>(0.70,0.86,0.95), vec3<f32>(0.13,0.37,0.65),
                  smoothstep(0.0, 0.92, ray.y));
    let glint = pow(clamp(dot(ray, vec3<f32>(0.409, 0.709, 0.574)), 0.0, 1.0), 106.0) * detail;
    let crest = max(roughness, impact)*smoothstep(0.71, 1.32, sin(a) + 0.42*sin(b));
    let shallows = input.color.rgb * (0.67 + crest*0.73);
    let sheen = mix(shallows, sky, clamp(0.08 + fresnel,0.0,1.0));

    // Steep moving crests and turbulent impact zones aerate. Break the edge
    // into wind-streaked threads and bubble clusters at resolvable distances.
    let strain = length(up.xz);
    let breaker = crest * smoothstep(0.086,0.24,strain);
    let radial = length(fract(uv) - vec2<f32>(0.5) + 0.085*vec2<f32>(eddy,chop));
    let eddy_lift = 1.0 - smoothstep(0.21,0.62,radial);
    let air = clamp((0.28 + 0.66*eddy_lift)*impact + 0.87*breaker, 0.0, 1.0);
    let lace = 0.5 + 0.20*chop + 0.16*eddy +
        0.14*sin(dot(p,vec2<f32>(932.0,631.0)) - 2.5*t + chop + eddy);
    let foam = select(0.0, mix(air, smoothstep(0.63,0.89,air + lace*0.58), detail), foam_enabled);
    let color = mix(sheen + vec3<f32>(glint), vec3<f32>(0.77,0.92,0.97), foam);
    let cover = 0.13 + realistic*0.21 + 0.38*fresnel + 0.22*glint;
    let opacity = mix(cover, 0.91, foam) * input.color.a;
    return vec4<f32>(color * (0.035 + 0.965*light), opacity);
}
