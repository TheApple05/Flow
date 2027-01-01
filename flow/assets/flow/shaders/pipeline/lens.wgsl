// Camera-relative droplets and the moving waterline. The center transmits the
// actual scene. A narrow bright lobe follows the sky with a darker lip
// below it. No screen texture or change to the depth buffer is needed.
fn pipeline_fragment(input:PipelineInput) -> vec4<f32> {
    let a=input.uv;
    let neck=1.0+0.87*smoothstep(0.0,1.42,-a.y);
    let p=vec2<f32>(a.x*neck,a.y*select(0.70,1.14,a.y>=0.0));
    let d=dot(p,p);
    let aa=clamp(fwidth(d),0.024,0.25);
    // Waterline patches carry signed distance in blocks in V. The wave is
    // reconstructed at each node, so tilt, roll and passing wakes move this
    // boundary independently of the single fog state selected by Horizon.
    let dy=clamp(fwidth(a.y),0.00008,0.0028);
    if a.x>2.0 {
        let wet=smoothstep(-dy,dy,a.y);
        let lip=1.0-smoothstep(1.4*dy,4.2*dy,abs(a.y));
        let sun=1.0-smoothstep(0.25*dy,1.65*dy,abs(a.y+1.35*dy));
        let scatter=input.color.rgb;
        let line=mix(scatter,scatter*0.15,lip);
        let color=line+vec3<f32>(0.61,0.85,0.91)*sun*sqrt(scatter.g);
        let alpha=clamp(0.18*wet+0.32*lip+0.21*sun,0.0,0.74);
        return vec4<f32>(color,alpha*input.color.a);
    }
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
