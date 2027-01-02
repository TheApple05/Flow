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
// Two nearby columns are enough for the meniscus, the strip of shade
// under a bank and the thin end of a descending surface. All three
// disappear before the middle of the cell. No texture moves in a pond.
fn bank_contact(p:vec3<f32>, level:f32, detail:f32) -> vec4<f32> {
    let f=fract(p.xz);
    let d=min(f,1.0-f);
    let ds=select(vec2<f32>(-1.0),vec2<f32>(1.0),f>vec2<f32>(0.5));
    var slope=vec2<f32>(0.0);
    var shade=0.0;
    var thin=0.0;
    for(var k=0;k<2;k++) {
        if d[k]>=0.48 {continue;}
        var next=floor(p.xz)+0.5;
        next[k]+=ds[k];
        let idx=bank_cell(next);
        if idx<0 {continue;}
        let wall=banks[idx].x;
        let water=banks[idx+1].z;
        let lip=1.0-smoothstep(0.0,0.125,d[k]);
        if water>0.0 {
            // Check still levels. Motion of the camera or the crest cannot
            // turn a shared edge between two level cells into a white line.
            let step_down=smoothstep(0.37,1.27,level-wall-water);
            thin=max(thin,step_down*lip);
        } else {
            let rise=wall-p.y;
            let contact=smoothstep(-0.055,0.06,rise);
            slope[k]=-ds[k]*0.65*lip*lip*contact;
            let cover=contact*(0.52+0.48*smoothstep(0.0,1.5,rise));
            shade=max(shade,cover*(1.0-smoothstep(0.0,0.48,d[k])));
        }
    }
    return vec4<f32>(slope,shade,thin)*detail;
}
fn river_mirror(pos:vec3<f32>, ray:vec3<f32>, daylight:vec3<f32>, sky:vec3<f32>) -> vec3<f32> {
    // Visit each crossed column, including one-block walls and banks
    // caught only at a corner. A long step can jump right over a rim.
    var cell=vec2<i32>(floor(pos.xz));
    let step=select(vec2<i32>(-1),vec2<i32>(1),ray.xz>=vec2<f32>(0.0));
    let stride=1.0/max(abs(ray.xz),vec2<f32>(0.000001));
    let start=fract(pos.xz);
    var edge=select(start,1.0-start,step>vec2<i32>(0))*stride;
    let size=i32(banks[0].w);
    var enter=0.0;
    for(var n=0;n<28;n++) {
        if any(cell<vec2<i32>(0)) || any(cell>=vec2<i32>(size)) { break; }
        let index=2+2*(cell.y*size+cell.x);
        let bed=banks[index];
        let top=banks[index+1];
        let leave=min(edge.x,edge.y);
        let y=pos.y+ray.y*enter;
        let end=pos.y+ray.y*min(leave,23.0);
        let leaf=min(y,end)<top.x && max(y,end)>top.x-4.4;
        let solid=bed.x>min(y,end) && top.z<=0.0;
        if (solid || leaf) && leave>enter {
            let crown=leaf && (!solid || y>bed.x);
            let tint=bank_color(select(bed.y,top.y,crown));
            let lamp=bed.w*bed.w*vec3<f32>(1.0,0.49,0.16);
            let falloff=1.0-smoothstep(6.0,23.0,enter);
            let shade=select(0.24+0.62*bed.z,0.32+0.21*ray.y,crown);
            return mix(sky,tint*(shade*daylight+lamp)+0.46*lamp,falloff);
        }
        if leave>=23.0 { break; }
        let crossed=edge<=edge.yx;
        cell+=select(vec2<i32>(0),step,crossed);
        edge+=select(vec2<f32>(0.0),stride,crossed);
        enter=leave;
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
    // Packed material bands can put UVs above 200,000. A derivative
    // across their rounded low bits makes bright steps on a moving sheet.
    let footprint=max(length(dpdx(input.position.xz)),length(dpdy(input.position.xz)));
    let detail=1.0-smoothstep(0.044,0.19,footprint);
    let position=input.position+banks[0].xyz;
    let plane=cross(dpdx(input.position),dpdy(input.position));
    let geom=plane*inverseSqrt(max(1e-20,dot(plane,plane)));
    let up=select(geom,-geom,geom.y<0.0);
    let dir=frame.eye-input.position;
    let eye=normalize(dir);
    let opaque=pipeline_scene_distance(input);
    let path=max(0.0,opaque-length(dir));
    let options=u32(banks[1].z);
    let refraction=(options&1u)!=0u;
    let depth_fade=(options&2u)!=0u;
    let transparent=(options&4u)!=0u;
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
    let corners=u32(surface.w*0.5);
    let turbidity=clamp(surface.w-f32(corners)*2.0,0.0,1.0);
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
    let water_side=dot(up,eye);
    // The small folds disappear before the broad reflection does.
    // At grazing angles the pixel footprint can cover half a block.
    let broad=1.0-smoothstep(0.22,0.86,footprint);
    let low=vec2<f32>(cos(drift+0.62*sin(wind)),sin(wind+0.79*cos(drift)));
    let near_sea=smoothstep(1.8,4.2,depth)*smoothstep(0.53,0.96,up.y);
    let rolling=!voxel && water_side>=0.0;
    let drive=clamp(roughness+impact,0.0,1.0)*banks[1].w;
    let moving=select(0.0,drive,rolling);
    let fine=1.0-smoothstep(0.014,0.062,footprint);
    var slope=micro*agitation*detail*banks[1].w;
    slope+=low*(0.046+0.058*open)*broad*near_sea*moving*(1.0-0.60*detail);
    if moving>0.0 && detail>0.0 {
        // Let a steep moving front crease the sky as it runs over gravel.
        // The signal comes from exposure, surface grade and local impacts.
        let leading=sin(dot(p,vec2<f32>(-142.0,276.0))+0.84*bow+0.55*shear-t*3.47);
        let broken=sin(dot(p,vec2<f32>(-673.0,-917.0))+1.29*leading+0.9*ripple+t*5.54);
        let train=vec2<f32>(-0.46,0.89)*leading+vec2<f32>(0.59,0.80)*broken*fine;
        let fold=0.86*micro+0.76*train+0.68*up.xz*bow;
        slope+=fold*(select(0.131,0.187,real)+0.034*open+0.04*thunder)*moving*detail;
    }
    var contact=vec4<f32>(0.0);
    if detail>0.04 && up.y>0.68 && water_side>=0.0 {
        contact=bank_contact(position,bottom.x+depth,detail);
        if !voxel {slope+=contact.xy;}
    }
    let normal=normalize(up+vec3<f32>(slope.x,0.0,slope.y));
    let cosine=clamp(abs(dot(normal,eye)),0.0,1.0);
    let reflected=reflect(-eye,normal);
    let fresnel=0.022+0.978*pow(1.0-cosine,5.0);
    let zenith=mix(vec3<f32>(0.009,0.021,0.06),vec3<f32>(0.085,0.32,0.65),lit);
    let horizon=mix(vec3<f32>(0.047,0.079,0.13),vec3<f32>(0.67,0.84,0.91),lit)
        +dusk*vec3<f32>(0.79,0.23,0.071)*max(0.0,dot(reflected,sun));
    let dome=mix(horizon,zenith,smoothstep(-0.06,0.89,reflected.y));
    // The moving cover uses world coordinates, so panning the survey
    // window does not slide the reflected sky across a still pond.
    let cloud=uv+reflected.xz*80.0/max(0.06,reflected.y)-vec2<f32>(0.49*t,0.0);
    let tile=mix(cloud/8.0,floor(cloud/8.0)+0.5,select(0.15,1.0,voxel));
    let cover=cos(dot(tile,vec2<f32>(1.0,2.0))*0.19634954)
             +0.69*sin(dot(tile,vec2<f32>(-3.0,1.0))*0.19634954);
    let clouds=smoothstep(0.5,1.22,cover)*lit*detail*smoothstep(0.035,0.32,reflected.y);
    let sky=mix(dome,vec3<f32>(0.91,0.95,1.0),0.48*clouds);
    let weather=mix(vec3<f32>(1.0),vec3<f32>(0.35,0.43,0.52),thunder);
    let daylight=mix(vec3<f32>(0.061,0.093,0.17),vec3<f32>(1.0),lit)*weather;
    let glare=pow(max(0.0,dot(reflected,sun)),select(154.0,289.0,real))*(1.0-thunder)*shadow;
    let mirror=river_mirror(position,reflected,daylight,weather*sky)
        +glare*vec3<f32>(1.61,1.31,0.76)*(0.71+detail);
    let refracted=refract(-eye,normal,0.751);
    // A shallow ray often meets the side of a step before reaching
    // the bottom of its column. Use the actual opaque hit as an upper
    // bound and limit the path through a clear water column by Snell's law.
    let column=depth/max(0.15,-refracted.y);
    let distance_in_water=select(0.0,min(path,min(column,32.0)),depth_fade);
    let next=bank_cell(position.xz+refracted.xz*min(distance_in_water,8.0));
    let destination=banks[select(home,next,refraction && next>=0)];
    let through=exp(-distance_in_water*vec3<f32>(0.58,0.169,0.089))*(1.0-turbidity);
    // Extinction of the bed and light returned by the water have
    // different colours. Preserve clear windows over gravel and let a
    // deep column lose green gradually, before the sky reflects in it.
    let body=smoothstep(0.54,select(9.6,7.4,real),distance_in_water);
    let clear_shoal=select(vec3<f32>(0.018,0.33,0.31),vec3<f32>(0.024,0.39,0.34),real);
    let dark=mix(clear_shoal,vec3<f32>(0.002,0.023,0.071),body);
    let tint_weight=mix(0.41-0.23*body,0.87,turbidity);
    let blue=mix(dark,input.color.rgb,tint_weight);
    let glow=vec3<f32>(1.0,0.52,0.17)*bottom.w*bottom.w;
    let shelter_light=1.0-contact.z*vec3<f32>(0.65,0.56,0.43);
    let incident=daylight*(0.23+0.75*bottom.z)*shelter_light+glow;
    let bed=bank_color(destination.y)*through;
    let water=(blue+bed*mix(0.52,0.34,body))*incident;
    // Reflected light arrives before transmission. Dividing its weight
    // by the final opacity keeps the bank and horizon visible at grazing
    // angles even when the bed remains visible looking down.
    let scattered=1.0-dot(through,vec3<f32>(0.28,0.53,0.19));
    let exposure=smoothstep(-0.21,0.32,dot(normal.xz,eye.xz));
    let over_bed=smoothstep(0.015,0.6,path);
    let shape=moving*over_bed;
    let slope_length=length(up.xz);
    let front=smoothstep(0.065,0.43,slope_length)*shape;
    let split=1.0-shape*(0.79-0.63*exposure);
    let ridge=exp(-14.0*abs(reflected.y-0.105))*smoothstep(-0.1,0.06,reflected.y)*fine*shape;
    let facing=select(1.0,mix(0.20,1.0,smoothstep(-0.06,0.16,dot(eye,normal))),rolling);
    let thin=smoothstep(0.01,0.51,min(path,depth));
    let haze=clamp(0.052+0.11*thin+0.92*scattered+0.09*thunder
                   +0.13*shape*(1.0-exposure)+0.18*contact.z,0.0,1.0);
    let glint=clamp(0.35*glare,0.0,1.0);
    let fringe=front*(0.17+0.58*smoothstep(0.32,0.82,0.65*bow+0.49*shear));
    // A low ray across open water catches the next facet, especially
    // when many slopes share one pixel. Leave the near reflection clear.
    let visible_sky=smoothstep(-0.075,0.18,reflected.y);
    let shelter=mix(1.0,0.16+visible_sky*(0.28+0.56*detail),near_sea);
    let silver=clamp(fresnel*facing*shelter+glint+0.35*ridge+fringe,0.0,1.0);
    let opacity=mix(haze,1.0,silver);
    let curl=smoothstep(0.08,0.53,length(normal.xz))*exposure*(1.0-turbidity);
    let blue_light=vec3<f32>(0.012,0.38,0.35)*curl*shape*daylight*bottom.z;
    let flash=vec3<f32>(1.0,0.83,0.54)*1.7*glare*glare*shape;
    let clear=mix(water*split+blue_light,vec3<f32>(0.008,0.043,0.079)*daylight,
                  0.46*shape*(1.0-exposure)*(1.0-turbidity));
    let edge_light=contact.w*(0.18+0.82*shape)*(1.0-turbidity);
    let lip_light=vec3<f32>(0.047,0.42,0.35)*edge_light*incident;
    var color=mix(clear+lip_light,mirror+flash,silver/opacity);
    // A sloping surface can pass through eye height without crossing
    // the camera. Its geometric plane determines which side we see.
    if water_side<0.0 {
        let total=1.0-smoothstep(0.62,0.72,cosine);
        color=mix(0.66*sky*weather,water*0.67+0.11*daylight,total);
    }
    let crest=max(roughness,impact)*smoothstep(0.10,0.25,length(up.xz))*smoothstep(0.16,0.86,cos(drift)+0.38*sin(wind));
    let lace=0.17*shear+0.11*bow+0.12*ripple+0.078*sin(wind*11.0+3.12*bow);
    let thread=1.0-smoothstep(0.015,0.12,abs(lace-0.064));
    let rushing=smoothstep(0.10,0.43,slope_length)*moving;
    let air=0.94*impact+0.53*crest+0.68*rushing;
    let dense=smoothstep(0.52,1.06,air+lace*detail*max(roughness,impact));
    let film=fine*thread*smoothstep(0.1,0.84,air)*0.83;
    let flecks=thread*front*smoothstep(0.09,0.58,0.56+0.26*ripple-0.27*shear);
    let foam=select(0.0,max(max(dense,film),0.94*flecks),foam_enabled);
    color=mix(color,vec3<f32>(0.77,0.93,0.95)*(daylight+glow),foam);
    if voxel && detail>0.0 {
        // Match the falling and shore water. Keep the shelf's shadow
        // and the light emitted by blocks under the surface.
        let face=clamp((micro.x-micro.y)*0.48,-1.0,1.0);
        let energy=clamp(roughness+impact,0.0,1.0)*banks[1].w;
        let sheen=step(0.57,face)*energy;
        let wet=color*(1.0+0.12*floor(face*2.5+0.5)*energy);
        let sky=daylight*shadow+glow;
        let blocks=mix(wet+vec3<f32>(0.09,0.17,0.19)*sheen*sky,vec3<f32>(0.82,0.96,0.99)*sky,step(0.23,foam)*0.4);
        color=mix(color,blocks,detail);
    }
    let alpha=select(1.0,clamp(opacity+0.52*foam,0.0,1.0),transparent);
    // The low-cost fallback receives three discrete rings of alpha. The
    // bank buffer lets us replace them with a continuous per-pixel blend.
    let edges=min(position.xz, vec2<f32>(banks[0].w)-position.xz);
    let margin=min(edges.x,edges.y);
    let ring=clamp(floor(margin),1.0,3.0)/3.0;
    var weight=smoothstep(1.0,4.0,margin);
    // For the long return path under the water, let the existing
    // section carry the engine's fog through to the survey boundary.
    // Leave the near Snell window visible in both directions.
    if water_side<0.0 {
        weight*=1.0-smoothstep(3.0,9.0,length(dir))*(1.0-smoothstep(0.48,0.73,cosine));
    } else {
        let grazing=1.0-smoothstep(0.09,0.31,water_side);
        weight*=1.0-0.85*grazing*(1.0-0.83*detail)*smoothstep(0.59,0.98,up.y);
    }
    // At the surveyed sea the moving sheet ends on the terrain
    // material. Approach it continuously from this side as well.
    if corners!=0u {
        let d=vec4<f32>((vec4<u32>(corners)>>vec4<u32>(0u,3u,6u,9u))&vec4<u32>(7u));
        let f=fract(position.xz);
        let contact=mix(mix(d.x,d.y,f.y),mix(d.w,d.z,f.y),f.x);
        weight*=1.0-smoothstep(0.0,4.0,contact);
    }
    // The base tint already includes its own alpha. Remove just that
    // factor, then apply the true optical opacity once in this pass.
    let tint=select(1.0,clamp((153.0+60.0*turbidity+42.0*min(1.0,depth*0.12))/255.0,0.6,1.0),transparent);
    return vec4<f32>(color,alpha*min(1.0,input.color.a/(ring*tint))*weight);
}
