// A deliberately distinct diagnostic material. Bright cyan isolines
// follow optical depth. A zero screen depth change has no opacity jump.
fn pipeline_fragment(input:PipelineInput) -> PipelineSurface {
    let distance=length(frame.eye-input.position);
    let depth=clamp(pipeline_scene_distance(input)-distance,0.0,24.0);
    let band=1.0-smoothstep(0.01,0.08,abs(fract(depth+0.5)-0.5));
    let tint=mix(vec3<f32>(0.13,0.66,0.62),vec3<f32>(0.02,0.07,0.2),1.0-exp(-depth*0.25));
    return PipelineSurface(vec4<f32>(tint+vec3<f32>(0.49,0.86,0.91)*band,0.48+0.20*band),input.position);
}
