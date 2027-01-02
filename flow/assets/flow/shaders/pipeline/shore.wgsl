// Four corners share air coverage across cell boundaries. The three low
// bits of each byte carry fresh fraction, sediment and local velocity.
// UV bands carry coordinates and per-draw controls including the sun angle.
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
// offshore.rs packs four blend factors in the low nibbles. The high
// nibbles preserve foam at the wet rim, row spacing and surveyed depth.
// Interpolate in the local grid. A shoal can end one lane before another.
fn sea_sample(p:vec2<f32>,bytes:vec4<u32>)->vec3<f32> {
    let a=bytes>>vec4<u32>(4u);
    let data=a.x|(a.y<<4u)|(a.z<<8u)|(a.w<<12u);
    let stride=f32(1u<<((data>>10u)&3u));
    let f=fract(vec2<f32>(p.x,(p.y-40.0)/stride));
    let distance=vec4<f32>(bytes&vec4<u32>(15u))/15.0;
    let blend=mix(mix(distance.x,distance.w,f.x),mix(distance.y,distance.z,f.x),f.y);
    let air=mix(f32(data&31u),f32((data>>5u)&31u),f.x)*(1.0/31.0);
    let depth=f32(data>>12u);
    return vec3<f32>(blend,air*(1.0-smoothstep(40.0,41.0,p.y)),depth);
}
// Match the terrain sheet's depth ramp and sixteen coverage levels before
// the last moving cell. The bent normal can still catch a sunlit crest.
fn sea_section(depth:f32,biome:vec3<f32>,light:vec3<f32>)->vec4<f32> {
    let palette=mix(vec3<f32>(57.0,191.0,168.0),vec3<f32>(19.0,84.0,121.0),depth*0.125);
    let tint=(2.0*biome+5.0*palette/255.0)/7.0;
    let coverage=round((61.0+18.0*depth)/17.0)/15.0;
    return vec4<f32>(tint*tint*vec3<f32>(0.81,0.94,0.86)*light,coverage);
}

fn pipeline_fragment(input:PipelineInput) -> PipelineSurface {
    let bits=vec2<u32>(floor((input.uv+vec2<f32>(8.0))/64.0));
    let local=input.uv-64.0*vec2<f32>(bits);
    let kind=(bits.x>>8u)&7u;
    let controls=vec4<f32>(1.0,0.08,0.5,1.5);
    let specular_scale=controls[(bits.x>>11u)&3u];
    let optical_scale=controls[(bits.x>>13u)&3u];
    let effects=(bits.x>>2u)&63u;
    let style=bits.x&3u;
    let cube=style==3u;
    let real=style==2u;
    let phase=f32(bits.y&1023u)*(6.2831853/1024.0);
    let storm=f32((bits.y>>10u)&7u)/7.0;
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
    let dx=dpdx(input.uv);
    let dy=dpdy(input.uv);
    let footprint=max(abs(dx.x),abs(dy.x));
    let detail=1.0-smoothstep(0.035,0.24,max(length(dx),length(dy)));
    let plane=cross(dpdx(input.position),dpdy(input.position));
    let normal=plane*inverseSqrt(max(1e-20,dot(plane,plane)));
    let geom=select(normal,-normal,normal.y<0.0);
    // When only the pool has CPU coverage, require a nearby opaque
    // backdrop along each ray. Sky and bare ocean cannot carry a fall.
    if (bits.y&8192u)!=0u && depth>32.0 {discard;}
    // The same vertices, projected with a single fixed light. The
    // diagnostic has no time-varying color, sky, mist, foam or noise.
    if style==0u {
        if kind==2u && length(local*2.0-1.0)>1.0 {discard;}
        let diffuse=abs(dot(geom,vec3<f32>(-0.465,0.795,0.389)));
        let gray=vec3<f32>(0.31,0.56,0.66)*(0.19+0.81*diffuse);
        return PipelineSurface(vec4<f32>(gray,1.0),input.position);
    }
    let info=pow(clamp(input.color.rgb,vec3<f32>(0.0),vec3<f32>(1.0)),vec3<f32>(1.0/2.2));
    let age=input.color.a;
    let mist=vec3<f32>(0.84,0.95,0.96)*light;
    if kind==7u {
        // Ambient suspended grains use a soft disc in the second U interval.
        // True gas bubbles and their rings stay on the first one.
        if local.x>1.5 {
            let pos=(p-vec2<f32>(2.0,0.0))*2.0-1.0;
            let edge=1.0-smoothstep(0.025,1.0,dot(pos,pos));
            let mineral=mix(vec3<f32>(0.32,0.64,0.60),vec3<f32>(0.60,0.74,0.65),info.y);
            let grit=mix(mineral,vec3<f32>(0.52,0.38,0.18),info.x);
            let faded=mix(grit,vec3<f32>(0.07,0.25,0.27),smoothstep(1.0,12.0,span));
            let fleck=faded*light*(0.56+0.44*info.z);
            return PipelineSurface(vec4<f32>(fleck,age*edge),input.position);
        }
        let pos=p*2.0-1.0;
        let r=length(pos);
        if r>1.0 {discard;}
        if info.x>0.0 {
            let lace=cove_noise(3.0*pos+vec2<f32>(info.z*18.0,t*0.3));
            let rim=1.0-smoothstep(0.035,0.19,abs(r-0.74+0.16*(lace-0.5)));
            let opacity=age*rim*(1.0-info.x)*smoothstep(0.19,0.58,lace);
            if opacity<0.032 {discard;}
            return PipelineSurface(vec4<f32>(mist,opacity),input.position);
        }
        let highlight=1.0-smoothstep(0.02,0.32,length(pos-vec2<f32>(-0.32,-0.43)));
        let lens=0.055+0.71*smoothstep(0.56,0.95,r);
        let fresnel=clamp(lens+0.65*highlight,0.0,1.0);
        let glimmer=vec3<f32>(0.56,0.89,1.0)*highlight;
        let color=mix(vec3<f32>(0.014,0.085,0.116)*light,mist,fresnel)+glimmer*light;
        let opacity=age*(0.18+0.76*fresnel)*(1.0-smoothstep(0.86,1.0,r));
        return PipelineSurface(vec4<f32>(color,opacity),input.position);
    }
    if kind==2u {
        let f=p*2.0-1.0;
        let r=dot(f,f);
        if r>0.94 { discard; }
        if info.x>0.53 {
            // The parcel already travels with the jet. Restrict the
            // secondary motion to a few folds along its moving edge.
            let current=vec2<f32>(p.x*4.3,p.y*(2.6+3.7*info.y)-t*1.12);
            let fold=cove_noise(current);
            let filament=cove_noise(current*vec2<f32>(2.75,1.08)+fold);
            let edge=r+0.42*(0.5-fold)+0.22*(0.5-filament);
            let veil=1.0-smoothstep(0.49,0.92,edge);
            let aerated=smoothstep(0.34,0.92,0.59*fold+0.41*filament+0.21*info.y);
            let glint=1.0-smoothstep(0.03,0.14,abs(edge-0.54));
            let color=mix(vec3<f32>(0.032,0.25,0.29)*light,mist,0.16+0.74*aerated);
            return PipelineSurface(vec4<f32>(color+0.46*glint*light,veil*(0.33+0.52*aerated)),input.position);
        }
        let top=f+vec2<f32>(0.27,0.36);
        let shine=pow(max(0.0,1.0-dot(top,top)),13.0);
        let ring=smoothstep(0.44,0.94,r);
        let lens=mix(vec3<f32>(0.037,0.27,0.31)*light,mist,0.34+0.56*ring-0.19*f.y);
        return PipelineSurface(vec4<f32>(lens+shine*light,0.43+0.35*ring+0.2*shine),input.position);
    }
    if kind==3u && local.x>=41.5 {
        // Reserve two narrow UV bands outside the 32-column ground sheet.
        // One hugs the bank. The other folds the water up toward the stone.
        let glass=abs(info.x-0.60)<0.09;
        let soil=abs(info.x-0.20)<0.09;
        let view=abs(dot(geom,face));
        let film=mix(vec3<f32>(0.006,0.014,0.019),vec3<f32>(0.093,0.22,0.25),
                     0.28+0.38*pow(1.0-view,3.0));
        if local.x>43.5 {
            // A meniscus bends the reflection at the wall. Only direct
            // glints and water carrying air should whiten a quiet bank.
            let y=clamp(p.y,0.0,1.0);
            let bent=normalize(geom+vec3<f32>(0.0,1.4*(1.0-y),0.0));
            let ray=reflect(-face,bent);
            let grazing=1.0-clamp(abs(dot(face,bent)),0.0,1.0);
            let silver=specular_scale*(0.021+0.979*pow(grazing,5.0));
            let sunspot=pow(max(0.0,dot(ray,sun)),64.0)*noon*(1.0-storm);
            let spark=clamp(sunspot*specular_scale,0.0,1.0);
            let air=select(0.0,smoothstep(0.06,0.82,info.z),(effects&1u)!=0u);
            // Integrate the narrow contact across the pixel footprint.
            // An unresolved curve should fade instead of flashing on motion.
            let coverage=min(1.0,0.65/max(0.001,abs(dx.y)+abs(dy.y)));
            let rim=smoothstep(0.18,0.97,y);
            let clear=mix(film,vec3<f32>(0.29,0.52,0.69),min(1.0,silver));
            let color=mix(clear*light,mist,air*rim*0.69)+0.72*spark*light;
            let opacity=age*coverage*(0.062+rim*(0.092+0.37*air)+0.41*spark);
            if opacity<0.012 {discard;}
            return PipelineSurface(vec4<f32>(color,opacity),input.position);
        }
        // A cutout or missing wall must show through even if a higher
        // solid block in this column was present at the last observation.
        if depth*max(view,0.12)>0.029 || view<0.028 {discard;}
        let u=p.x-42.0+info.y*13.0;
        let down=(1.0-clamp(p.y,0.0,1.0))*max(0.04,info.z*8.0);
        let edge=cove_noise(vec2<f32>(11.0*u,1.72*down));
        let trails=cove_noise(vec2<f32>(u*43.0+0.73*edge,down*2.9));
        let run=smoothstep(0.63,0.90,trails+0.18*edge);
        let retained=smoothstep(0.0,0.29,age+0.32*run-0.32*edge);
        let border=1.0-smoothstep(0.0,0.046,down);
        let sheen=pow(1.0-view,3.0)+0.14*border;
        let tint=mix(film,vec3<f32>(0.50,0.74,0.87),0.19*sheen+0.12*run)*light;
        let darkness=select(0.33,0.45,soil);
        let opacity=age*retained*(select(darkness,0.07,glass)+0.21*run+0.19*border);
        if opacity<0.02 {discard;}
        return PipelineSurface(vec4<f32>(tint,opacity),input.position);
    }
    if kind==3u {
        let edging=cove_noise(p*3.2);
        let q=fract(p);
        let packed=u32(round(select(info.y,info.z,q.y>=0.5)*255.0));
        let count=f32((packed>>select(0u,4u,q.x>=0.5))&15u);
        let anchor=vec2<f32>(0.37+0.28*edging,0.48+0.16*cove_noise(p.yx));
        let bead=(fract(p*2.0)-anchor)/(0.08+0.053*sqrt(count));
        let radius=dot(bead,bead);
        let reflected=pow(1.0-abs(face.y),4.0);
        let glass=abs(info.x-0.60)<0.09;
        if count>0.5 && radius<1.0 && detail>0.05 {
            let h=bead+vec2<f32>(0.28,0.31);
            let rim=pow(radius,3.0);
            let focus=pow(max(0.0,1.0-dot(h,h)),16.0);
            let tint=vec3<f32>(0.04,0.21,0.24)+vec3<f32>(0.35*rim+focus+0.22*reflected);
            return PipelineSurface(vec4<f32>(tint*light,0.46+focus*0.44+rim*0.09),input.position);
        }
        if age<edging*0.4 { discard; }
        let wet=vec3<f32>(0.012,0.038,0.048)+0.26*reflected*light;
        return PipelineSurface(vec4<f32>(wet,select(0.39,0.12,glass)*age),input.position);
    }
    if kind==6u && local.y < -0.5 {
        let solid=info.x>0.5;
        let stem=clamp(-1.0-p.y,0.0,1.0);
        let rim=pow(1.0-abs(dot(normal,face)),3.0);
        let spec=pow(max(dot(reflect(-face,normal),sun),0.0),46.0)*specular_scale;
        let flank=0.5+0.5*abs(dot(normal,sun));
        let edge=1.0-smoothstep(0.005,0.11,min(p.x,1.0-p.x));
        let lens=1.0-smoothstep(0.055,0.23,length(vec2<f32>(p.x-0.32,stem-0.64)));
        let frost=select(lens*0.44,(1.0-stem)*0.38+edge*0.33*detail,solid);
        let body=mix(vec3<f32>(0.023,0.123,0.176),vec3<f32>(0.52,0.80,0.87),0.17+frost+0.33*rim);
        let glint=(spec*0.58+edge*0.13+0.16*lens)*flank;
        let tint=(body*flank+vec3<f32>(glint))*light;
        return PipelineSurface(vec4<f32>(tint,min(0.92,select(0.24,0.52,solid)+0.34*rim+0.26*frost+glint)),input.position);
    }
    if kind==6u {
        let q=p+0.13*cove_noise(p*2.3);
        let crystals=cove_noise(q*1.91)*0.66+0.34*cove_noise(q*7.6);
        let opacity=smoothstep(0.47,0.75,crystals+0.86*age-0.42);
        if opacity<0.025 {discard;}
        let line=1.0-smoothstep(0.002,0.035,abs(cove_noise(q*4.27)-0.5));
        let pearl=vec3<f32>(0.34,0.65,0.78)+0.23*line*detail+0.2*pow(1.0-abs(face.y),3.0);
        return PipelineSurface(vec4<f32>(pearl*light,opacity*(0.58+age*0.25)),input.position);
    }
    if kind==5u {
        let a=p*2.0-1.0;
        let n=cove_noise(vec2<f32>(p.x*3.2-t*0.26+age*17.3,p.y*1.93+t*0.53));
        let fine=cove_noise(p*7.0+vec2<f32>(1.85*n,t*0.84));
        let cloud=(1.0-smoothstep(0.03,1.0,dot(a,a)))*(0.25+0.62*n+0.19*fine);
        let haze=cloud*smoothstep(0.3,4.0,span)*smoothstep(0.0,1.8,depth);
        if haze<0.045 {discard;}
        // The primary bow is centered opposite the sun. Its red edge has
        // the larger viewing angle. Keep the light inside the spray.
        let radius=dot(face,sun);
        let bands=(vec3<f32>(radius)-vec3<f32>(0.742,0.753,0.766))*104.0;
        let bow=exp(-bands*bands)*info.x*noon*(1.0-storm)*smoothstep(0.16,0.60,haze);
        let shade=mix(0.72,1.0,info.x);
        let color=mist*shade+0.65*bow;
        return PipelineSurface(vec4<f32>(color,0.44*haze*info.y),input.position);
    }
    if kind==1u {
        // Material time follows a parcel released with 1 block/s of downward
        // speed. The footprint of a transverse eddy stretches as it falls.
        let height=max(3.0,info.z*176.0);
        let down=max(0.0,height-p.y*4.0);
        let gravity=9.81*clamp(1.5*info.x,0.4,1.5);
        let speed=sqrt(1.0+2.0*gravity*down);
        let along=(speed-1.0)/gravity-t;
        let u=smoothstep(0.0,1.0,down/height);
        // Only Realistic receives the most recent collision height for
        // this lane. A missing sample must never whiten a cut-off stream.
        let gap=max(0.0,4.0*p.y-(192.0*age-16.0));
        let zone=select(0.0,1.0-smoothstep(0.0,1.15+0.15*speed,gap),real && age<0.998);
        if real && p.x>7.0 {
            // A free edge uses its own domain two units wide. The first
            // coordinate runs outward from the last wet vertex. Stretch the
            // drops in flight time, so they follow the accelerating sheet.
            let rail=floor(0.5*p.x);
            let x=p.x-2.0*rail;
            let swell=cove_noise(vec2<f32>(rail*7.2,along*4.5));
            let curl=cove_noise(vec2<f32>(rail*2.8+x*1.7,along*17.0+swell*0.64));
            let arc=x+0.19*(swell-0.5)+0.087*(curl-0.5);
            let knot=cove_noise(vec2<f32>(rail*8.0+arc*5.7,along*26.0+curl));
            let dust=cove_noise(vec2<f32>(rail*8.1+arc*23.0,along*110.0+2.1*knot));
            let pearl=smoothstep(0.5,0.92,dust)*smoothstep(0.21,0.76,curl);
            let lace=smoothstep(0.43,0.79,knot+0.16*(swell-0.5));
            let fill=mix(0.16,lace*(0.25+0.51*curl)+pearl*(0.5+0.61*zone),detail);
            let fade=1.0-smoothstep(0.12,0.94,x+0.33*(0.5-curl)-0.17*zone);
            let coverage=fill*fade*(0.38+info.y)*smoothstep(0.5,4.0,down);
            if coverage<0.03 {discard;}
            let glow=light*(0.49+0.32*knot+0.34*pearl);
            return PipelineSurface(vec4<f32>(glow,min(0.87,coverage)),input.position);
        }
        let side=p.x-2.5;
        let density=cove_noise(vec2<f32>(p.x*1.38,along*4.2));
        let route=vec2<f32>(p.x*2.42+0.84*density,along*13.6);
        let fold=cove_noise(route);
        let roll=cove_noise(vec2<f32>(p.x*4.9+1.21*fold,along*30.3+0.82*density));
        let spread=0.13+0.71*u;
        let swirl=spread*(0.61*(density-0.5)+0.47*(fold-0.5)+0.24*(roll-0.5));
        let stream=vec2<f32>(p.x+swirl,along+0.009*roll+0.015*fold);
        let fingers=cove_noise(stream*vec2<f32>(7.8,30.5)+density);
        let bubbles=cove_noise(stream*vec2<f32>(17.7,74.0)+1.28*fingers);
        let fleck=cove_noise(stream*vec2<f32>(37.1,148.0)+1.43*bubbles);
        let froth=mix(0.5,mix(bubbles,fleck,0.38),detail);
        let broken=0.44*roll+0.26*fingers+0.30*froth;
        let thickness=0.47*density+0.35*fold+0.18*broken;
        let margin=abs(side+0.56*swirl)+u*0.45*(broken-0.45);
        let edge=smoothstep(1.34,2.54,margin);
        let shreds=smoothstep(0.26,0.7,broken+0.69*(fold-0.44));
        let core=1.0-edge;
        // Light passes through gaps between stretched ribbons. The
        // material coordinate is shared by adjoining lanes. Dense,
        // aerated strands scatter light even in the thinner margins.
        let thread=smoothstep(0.41,0.79,0.55*fingers+0.30*froth+0.15*roll);
        let white=clamp(0.07+0.18*u+0.40*shreds+0.30*thread+0.31*(froth-0.45),0.0,1.0);
        let body=mix(vec3<f32>(0.012,0.085,0.095),vec3<f32>(0.17,0.46,0.49),thickness);
        let backlight=pow(max(0.0,dot(face,-sun)),4.0);
        let glint=detail*smoothstep(0.76,0.98,fleck)*smoothstep(0.55,0.85,bubbles);
        let shade=0.68+0.21*fold+0.085*noon+0.15*backlight;
        var col=mix(body*light,mist,white)*shade + (0.41*glint+0.14*thread*thread)*light;
        let coverage=0.39*thickness+0.44*broken+0.17*fold;
        let mask=smoothstep(0.08+0.36*edge+0.065*u,0.42+0.39*edge,coverage);
        let porous=mix(1.0,0.39+0.61*smoothstep(0.16,0.68,broken+0.27*(density-0.52)),u);
        var opacity=clamp((0.37*core+0.29*white+0.22*thickness+0.18*thread)*mask*
            (0.46+info.y)*porous*select(1.0,0.91,real),0.0,0.94);
        if real {
            // Folds stretch in free fall. Break the high ridges into
            // clusters on the moving sheet instead of repeating a comb
            // across every lane. Keep the clear paths between clusters.
            let ripple=0.42*fold+0.35*fingers+0.23*froth;
            let ridge=smoothstep(0.48,0.81,ripple+0.13*(roll-0.5));
            let entrained=smoothstep(0.5,13.0,down)*(0.24+0.76*shreds);
            let impact=zone*smoothstep(0.14,0.73,0.57*roll+0.43*froth+0.2*(density-0.5));
            let scatter=smoothstep(0.11,0.91,0.53*entrained+0.25*thread+0.22*ridge+
                                   0.58*impact+0.28*(froth-0.49));
            let clear=mix(vec3<f32>(0.009,0.055,0.071),vec3<f32>(0.15,0.41,0.39),thickness);
            let silver=(0.18*ridge*ridge+0.47*glint)*(0.41+0.59*shreds);
            col=mix(clear*light,mist,scatter)*(0.52+0.39*thickness+0.12*backlight)+silver*light;
            let tear=smoothstep(0.16,0.63,0.62*broken+0.38*fold+0.17*(density-0.53));
            let skin=mix(0.68+0.28*thickness,0.34+0.66*tear,smoothstep(0.5,9.0,down));
            opacity=clamp(mask*(0.33+0.42*scatter+0.25*thickness+0.13*impact)*
                          (0.52+info.y)*skin,0.0,0.94);
        }
        if cube {
            // Follow flight time and the real edge breakup. Stretch the
            // highlights in falling columns and break them into bright
            // square patches of spray close to impact.
            let panel=floor((0.55*fold+0.45*roll)*4.0)*0.25;
            let jet=smoothstep(0.34,0.67,broken+0.21*(fold-0.5));
            let milk=floor(clamp(jet*0.77+0.23*thread+0.12*u,0.0,1.0)*4.0+0.5)*0.25;
            let flux=mix(vec3<f32>(0.018,0.13,0.22),vec3<f32>(0.097,0.48,0.63),panel);
            let blocks=mix(flux*light,mist,milk)*(0.68+0.27*panel+0.11*backlight);
            let edge_fill=smoothstep(0.22,0.32,mask+0.16*thread);
            col=mix(col,blocks,detail);
            opacity=mix(opacity,min(0.97,(0.42+0.48*milk)*edge_fill*(0.46+info.y)),detail);
        }
        if opacity<0.022 { discard; }
        return PipelineSurface(vec4<f32>(col,opacity),input.position);
    }
    let packed=vec4<u32>(round(vec4<f32>(age,info)*255.0));
    let air=vec4<f32>(packed>>vec4<u32>(3u))*(1.0/31.0);
    let offshore=kind==0u && local.y>40.0;
    var sample=vec4<f32>(packed&vec4<u32>(7u));
    var sea=vec3<f32>(0.0);
    if offshore {
        let coords=vec2<f32>(local.x,40.0+(local.y-40.0)*(8.0/3.0));
        sea=sea_sample(coords,packed);
        sample=vec4<f32>(0.0,0.0,3.0,2.3);
    }
    // A ray from the air below a raised pool may pass through a cutout
    // leaf or a gap in the support. It is entering water, not emerging
    // from a deep ocean. The negative V range carries the local thickness
    // of the liquid, independent of the distance to the next opaque cliff.
    if kind==0u && local.y< -0.5 {
        let film=clamp((-local.y-1.0)*(1.0/6.0),0.0,1.0);
        let along=min(depth,film/max(0.19,-face.y));
        let cosine=clamp(abs(dot(geom,face)),0.0,1.0);
        let reflectance=0.021+0.979*pow(1.0-cosine,5.0);
        let mud=select(0.0,sample.y/7.0,(effects&4u)!=0u);
        let tint=mix(vec3<f32>(0.034,0.090,0.117),vec3<f32>(0.080,0.164,0.119),sample.x/7.0);
        let liquid=mix(tint,vec3<f32>(0.17,0.105,0.046),mud);
        let ray=reflect(-face,geom);
        let sparkle=noon*pow(max(0.0,dot(ray,sun)),94.0)*(1.0-storm);
        let scatter=1.0-exp(-along*(0.42+0.63*mud)/optical_scale);
        let film_light=specular_scale*(0.27*reflectance+0.6*sparkle);
        let bubbles=select(0.0,0.25*dot(air,vec4<f32>(1.0)),(effects&1u)!=0u);
        let layer=mix(liquid,vec3<f32>(0.69,0.82,0.84),bubbles)*light;
        let attenuate=1.0-exp(-along*5.8);
        let alpha=clamp(0.78*scatter+attenuate*(0.11+film_light+0.76*bubbles),0.0,0.97);
        let gleam=vec3<f32>(0.73,0.82,0.86)*film_light*light;
        return PipelineSurface(vec4<f32>(layer+gleam,select(1.0,alpha,(effects&8u)!=0u)),input.position);
    }
    let a=fract(p);
    // Low three bits per component. Match current_code in view.rs.
    let code=sample.zw-vec2<f32>(3.0);
    let magnitude=abs(code);
    let folded=code*magnitude*(0.04+0.08*magnitude);
    let velocity=select(folded,code,offshore || cube || kind==4u);
    let speed=select(min(1.0,length(velocity)*0.25),info.z,kind==4u);
    let layer=select(mix(mix(air.x,air.w,a.x),mix(air.y,air.z,a.x),a.y),sea.y,offshore);
    let foam=select(0.0,select(layer,age,kind==4u),(effects&1u)!=0u);
    let mud=select(0.0,select(sample.y/7.0,info.y,kind==4u),(effects&4u)!=0u);
    let fresh=select(sample.x/7.0,info.x,kind==4u);
    let ripple=swell_slope(p,t);
    let grad=max(length(dx),length(dy));
    // Use the same plane-side test as the full lighting path. Tiny
    // capillary ripples may bend light but cannot change the medium.
    let under=select(face.y<0.0,dot(geom,face)<0.0,kind==0u && geom.y>0.0001);
    let surface=!cube && !under;
    let tilt=length(geom.xz);
    let strain=smoothstep(0.025,0.38,tilt);
    let motion=select(smoothstep(0.0,0.13,foam+storm+speed),
        max(strain,smoothstep(0.0,0.077,foam+storm+speed)),surface);
    var slope=select(0.0,(0.027+0.043*speed+0.049*storm)*motion,(effects&32u)!=0u);
    let fine=1.0-smoothstep(0.014,0.058,grad);
    var wave=ripple;
    if surface && slope>0.0 {
        slope=motion*(0.085+0.059*speed+0.045*storm+0.025*strain);
        let body=dot(p,vec2<f32>(1.42,-2.16))-1.63*t+0.82*ripple.y;
        let run=dot(p,vec2<f32>(-3.73,4.89))+2.78*t+1.18*sin(body);
        let fold=sin(run)+0.41*sin(2.0*run+0.68*ripple.x);
        wave+=vec2<f32>(-0.62,0.78)*fold*0.55;
        let drift=select(velocity/(1.0+length(velocity)),vec2<f32>(0.0),kind==4u);
        let q=p-drift*0.084*sin(body)+0.034*ripple;
        let seam=sin(dot(q,vec2<f32>(13.14,27.1))-t*5.37+0.67*fold);
        wave+=fine*vec2<f32>(0.27,0.48)*seam;
    }
    let bend_normal=wave*detail*slope*select(1.0,1.18,real);
    let n=normalize(geom+vec3<f32>(bend_normal.x,0.0,bend_normal.y));
    let ray=reflect(-face,n);
    let cosine=clamp(abs(dot(n,face)),0.0,1.0);
    let horizon=1.0-smoothstep(0.03,0.60,ray.y);
    let fresnel=0.024+0.976*pow(1.0-cosine,5.0);
    let refraction=1.0-smoothstep(0.58,0.69,cosine);
    let interfacial=clamp(specular_scale*select(fresnel,max(fresnel,refraction),under),0.0,1.0);
    let sky=mix(vec3<f32>(0.071,0.242,0.58),vec3<f32>(0.71,0.89,0.98),horizon);
    let toward=max(0.0,dot(ray,sun));
    let sunset=dawn*pow(toward,3.0);
    let horizon_color=mix(sky*light,vec3<f32>(1.0,0.49,0.18),sunset);
    let glint=pow(toward, mix(400.0,108.0,storm+0.15*speed))*(1.0-storm);
    let moon=pow(max(0.0,dot(ray,-sun)),196.0)*(1.0-noon);
    let reflection=horizon_color+vec3<f32>(1.0,0.91,0.74)*glint*2.8*noon+vec3<f32>(0.46,0.68,1.0)*moon;
    let salt=mix(vec3<f32>(0.022,0.42,0.38),vec3<f32>(0.012,0.068,0.125),smoothstep(0.3,11.0,depth));
    let river=mix(vec3<f32>(0.11,0.59,0.56),vec3<f32>(0.026,0.17,0.25),smoothstep(0.3,11.0,depth));
    let water=mix(mix(salt,river,fresh),vec3<f32>(0.24,0.18,0.085),mud*0.81);
    let path=select(depth,min(depth,0.64),kind==4u);
    let scattering=1.0-exp(-path*(0.154+0.29*mud-0.04*fresh)/optical_scale);
    let shine=max(0.12,dot(sun,n));
    let lightpath=mix(0.48,1.18,shine)*(1.0-storm*0.32);
    let lip=select(0.0,1.0,kind==4u);
    let transmitted=mix(water,vec3<f32>(0.087,0.78,0.64),lip*0.82)*light*lightpath;
    let caustic=abs(ripple.x+0.64*ripple.y+0.35*sin(9.7*p.y+2.3*t));
    let focus=(1.0-smoothstep(0.0,0.17,caustic))*detail*exp(-path*0.42)*shine*
        smoothstep(0.11,0.75,path)*motion;
    let bend=select(0.0,focus,(effects&16u)!=0u);
    var col=mix(transmitted+0.36*bend*light,reflection,interfacial);
    if under {
        col=mix(horizon_color*0.92,vec3<f32>(0.0,0.14,0.20)*light,interfacial)+0.32*light*glint;
    }
    let clear=select(1.0,clamp(0.11+0.83*scattering+0.83*interfacial+0.24*lip+0.39*glint,0.14,0.995),(effects&8u)!=0u);
    var alpha=clear;
    let contact=(1.0-smoothstep(0.025,0.21,depth))*detail;
    if surface {
        let toward_eye=smoothstep(-0.25,0.33,dot(n.xz,face.xz));
        let side=1.0-(0.57-0.50*toward_eye)*motion;
        let peak=max(lip,0.68*strain+0.32*smoothstep(0.06,0.48,length(n.xz))*motion);
        let transparent=(effects&8u)!=0u;
        let blue=vec3<f32>(0.019,0.63,0.49)*peak*(0.25+0.73*toward_eye)*(1.0-mud)*light;
        let deep=mix(vec3<f32>(1.0),vec3<f32>(0.26,0.48,0.81),smoothstep(0.45,8.2,path)*(1.0-mud));
        let body=transmitted*deep*side+blue+vec3<f32>(0.51,0.68,0.58)*bend*light;
        let stitch=exp(-15.0*abs(ray.y-0.105))*smoothstep(-0.08,0.06,ray.y)*motion*fine;
        let scatter=select(1.0,clamp(0.079+0.94*scattering+0.21*lip+0.13*peak+
                            0.11*(1.0-toward_eye)*motion,0.06,1.0),transparent);
        let facing=smoothstep(-0.06,0.16,dot(face,n));
        let reflection_weight=interfacial*(0.18+0.82*facing);
        let sheen=specular_scale*(0.17*stitch+0.09*contact+0.45*noon*glint);
        let silver=clamp(reflection_weight+(1.0-reflection_weight)*sheen,0.0,1.0);
        let flash=vec3<f32>(1.0,0.84,0.54)*glint*glint*noon*3.6;
        alpha=mix(scatter,1.0,silver);
        col=mix(body,reflection+flash,silver/alpha);
    }
    var aeration=0.0;
    let collision=contact*smoothstep(0.028,0.36,speed+0.35*foam)*0.42;
    let air_mass=select(foam,max(foam,collision),surface && (effects&1u)!=0u);
    if air_mass>0.012 {
        let advected=p+0.074*wave*motion;
        let age0=fract(t*0.86);
        let flow=select(velocity,vec2<f32>(0.0),kind==4u)*0.58;
        let p0=advected-flow*age0;
        let p1=advected-flow*fract(age0+0.5);
        let w=abs(age0*2.0-1.0);
        let lace=mix(cove_noise(p0*3.6),cove_noise(p1*3.6),w);
        let froth=mix(cove_noise(p0*13.6+lace),cove_noise(p1*13.6+lace),w);
        let bubbles=0.80*lace+0.20*mix(0.5,froth,fine);
        let filaments=1.0-smoothstep(0.01,0.08+0.045*air_mass,abs(bubbles-0.535));
        let large=smoothstep(0.61,0.97,bubbles+air_mass*0.41+filaments*0.19);
        let coverage=max(large,0.82*filaments)*smoothstep(0.018,0.34,air_mass);
        aeration=clamp(0.11*air_mass+0.94*coverage,0.0,1.0);
        col=mix(col,mist*(0.74+0.21*froth+0.12*shine),aeration);
        alpha=mix(alpha,1.0,aeration);
    }
    if cube && detail>0.0 {
        let facet=clamp((ripple.x-ripple.y)*0.48,-1.0,1.0);
        let energy=select(0.0,motion,slope>0.0);
        let sheen=step(0.57,facet)*energy;
        let wet=col*(1.0+0.12*floor(facet*2.5+0.5)*energy);
        let blocks=mix(wet+vec3<f32>(0.09,0.17,0.19)*sheen*light,mist,step(0.23,aeration)*0.4);
        col=mix(col,blocks,detail);
    }
    if offshore {
        // The cheaper shader has no biome buffer.
        let section=sea_section(sea.z,vec3<f32>(0.247,0.463,0.894),light);
        let moving=sea.x*(1.0-0.67*smoothstep(40.0,45.25,local.y));
        let weight=mix(moving,1.0,clamp(aeration+0.82*glint*sea.x*noon,0.0,1.0));
        col=mix(section.rgb,col,weight);
        alpha=select(1.0,mix(section.a,alpha,weight),(effects&8u)!=0u);
    }
    return PipelineSurface(vec4<f32>(col,alpha),input.position);
}
