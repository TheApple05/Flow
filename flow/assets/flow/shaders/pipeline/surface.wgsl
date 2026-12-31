// Light riding on the existing water surface. Leave the biome tint, the visible
// bottom and the block texture underneath this partially transparent layer.
fn pipeline_fragment(input: PipelineInput) -> vec4<f32> {
    let realistic = input.color.r;
    let wind = input.color.g;
    let light = input.color.b;
    let p = input.uv * (6.2831853 / 256.0);
    let t = frame.time;
    // Integer wave vectors meet at the UV wrap. Each term is the analytic slope
    // of a travelling wave, with shorter waves moving more slowly through space.
    let a = cos(dot(p, vec2<f32>(47.0, 18.0)) - t * 2.1);
    let b = cos(dot(p, vec2<f32>(-25.0, 63.0)) - t * 2.7);
    let c = cos(dot(p, vec2<f32>(113.0, 330.0)) - t * 4.8);
    let d = cos(dot(p, vec2<f32>(541.0, -87.0)) - t * 6.1);
    let slope = vec2<f32>(a - 0.27*b + 0.22*d, 0.39*a + 0.70*b + 0.29*c);
    let n = normalize(vec3<f32>(-slope.x, 8.0 - 3.5*wind, -slope.y));
    let eye = normalize(frame.eye - input.position);
    let facing = clamp(dot(n, eye), 0.0, 1.0);
    let grazing = pow(1.0 - facing, 4.0);
    let glint = smoothstep(0.72, 1.42, 0.6*a + 0.39*b + 0.34*c + 0.22*d);
    let brightness = 0.07 + 0.93 * light;
    let tint = mix(vec3<f32>(0.055, 0.29, 0.39), vec3<f32>(0.40, 0.68, 0.89), grazing);
    let reflection = mix(tint, vec3<f32>(0.86, 0.97, 1.0), glint);
    let opacity = (0.05 + 0.11*grazing + 0.32*glint) * (0.78 + 0.50*realistic);
    return vec4<f32>(reflection * brightness, input.color.a * opacity);
}
