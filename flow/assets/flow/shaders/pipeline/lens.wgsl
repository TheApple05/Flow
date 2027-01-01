// One small, camera-relative patch per drop. The center transmits the
// actual scene. A narrow bright lobe follows the sky with a darker lip
// below it. No screen texture or change to the depth buffer is needed.
fn pipeline_fragment(input:PipelineInput) -> vec4<f32> {
    let a=input.uv;
    let neck=1.0+0.87*smoothstep(0.0,1.42,-a.y);
    let p=vec2<f32>(a.x*neck,a.y*select(0.70,1.14,a.y>=0.0));
    let d=dot(p,p);
    let aa=clamp(fwidth(d),0.024,0.25);
    if d>1.0+aa {discard;}
    let n=normalize(vec3<f32>(p,sqrt(max(0.001,1.0-d))));
    let reflection=reflect(vec3<f32>(0.0,0.0,-1.0),n);
    let src=normalize(vec3<f32>(-0.34,-0.87,0.29));
    let gleam=pow(max(0.0,dot(reflection,src)),35.0);
    let rim=smoothstep(0.56,0.96,d);
    let sky=1.0-smoothstep(-0.73,-0.12,reflection.y);
    let lower=pow(max(0.0,p.y),3.0)*(1.0-rim);
    let light=0.09+0.91*input.color.r;
    let glass=mix(vec3<f32>(0.004,0.016,0.034),vec3<f32>(0.42,0.69,0.97),sky);
    let color=(glass+vec3<f32>(1.0,0.95,0.87)*(1.43*gleam+0.76*lower))*light;
    let alpha=clamp(0.031+0.21*rim+0.69*gleam+0.29*lower+0.08*sky,0.0,0.90);
    return vec4<f32>(color,input.color.a*alpha*(1.0-smoothstep(1.0-aa,1.0+aa,d)));
}
