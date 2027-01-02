// The water surface and the canopy use separate height samples. A tree can
// reflect in a covered stream without hiding that stream from the scanner.
fn bank_cell(pos:vec2<f32>) -> i32 {
    let width = i32(banks[0].w);
    let c = vec2<i32>(floor(pos));
    if any(c<vec2<i32>(0)) || any(c>=vec2<i32>(width)) { return -1; }
    return 24+2*(c.y*width+c.x);
}
// Sample the *simulated* foam, without extending it through a dry
// corner or projecting the upper sheet down onto a lower one. Negative
// heights still leave a positive fractional part after floor().
fn air_sample(cell:vec2<i32>, level:f32) -> vec2<f32> {
    let width=i32(banks[0].w);
    if any(cell<vec2<i32>(0)) || any(cell>=vec2<i32>(width)) { return vec2<f32>(0.0); }
    let i=cell.y*width+cell.x;
    let v=banks[2202+i/4][i%4];
    let linked=abs(floor(v)-level)<=9.0;
    return select(vec2<f32>(0.0),vec2<f32>(fract(v)*2.0,1.0),linked);
}
fn aeration(p:vec2<f32>, height:f32) -> f32 {
    let level=round(height*9.0);
    let cell=vec2<i32>(floor(p));
    let d=fract(p)-0.5;
    let step=select(vec2<i32>(-1),vec2<i32>(1),d>=vec2<f32>(0.0));
    let a=air_sample(cell,level);
    let b=air_sample(cell+vec2<i32>(step.x,0),level);
    let c=air_sample(cell+vec2<i32>(0,step.y),level);
    let e=air_sample(cell+step,level);
    let corner=e.x*max(b.y,c.y);
    let f=smoothstep(vec2<f32>(0.0),vec2<f32>(1.0),abs(d));
    return sqrt(mix(mix(a.x,b.x,f.x),mix(c.x,corner,f.x),f.y));
}
fn bank_color(t:f32) -> vec3<f32> {
    let n=u32(t);
    let rgb=vec3<f32>(vec3<u32>(n>>16u,(n>>8u)&255u,n&255u))/255.0;
    return rgb*rgb;
}
// Direction comes from connected changes in the water level. Decode the
// signed six-bit components above the original skylight value.
fn current_at(packed:f32) -> vec2<f32> {
    let word=u32(packed*0.5);
    let pair=vec2<u32>(word,word>>6u);
    return (vec2<f32>((pair+32u)&vec2<u32>(63u))-32.0)/31.0;
}
// Two nearby columns are enough for the meniscus, the strip of shade
// under a bank and the thin end of a descending surface. All three
// disappear before the middle of the cell. No texture moves in a pond.
fn bank_contact(p:vec3<f32>, level:f32, detail:f32, flow:ptr<function,vec2<f32>>) -> vec4<f32> {
    let here=*flow;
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
            let diff=level-wall-water;
            if abs(diff)<0.95 {
                let weight=0.5*(1.0-smoothstep(0.0,0.48,d[k]));
                *flow+=weight*(current_at(banks[idx].z)-here);
            }
            let step_down=smoothstep(0.37,1.27,diff);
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
        let index=24+2*(cell.y*size+cell.x);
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
            let shade=select(0.24+1.24*fract(0.5*bed.z),0.32+0.21*ray.y,crown);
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
// Each tile has 256 columns and 16 groups of conservative height bounds.
// Offsets are local to this view, even at the world border. Zero in
// the directory means the client has no usable data for that chunk.
fn lake_tile(cell:vec2<i32>) -> i32 {
    if any(cell<vec2<i32>(0)) || any(cell>=vec2<i32>(i32(banks[2].w))) { return 0; }
    let chunk=cell/16;
    let i=chunk.y*9+chunk.x;
    return i32(banks[3+i/4][i%4]);
}
// Only evaluate this while the survey is filling or a chunk is missing.
// A missing diagonal needs a rounded corner, even between two valid edges.
fn lake_coverage(local:vec2<f32>) -> f32 {
    if banks[23].y!=0.0 { return 1.0; }
    let p=local+banks[2].xy;
    let q=fract(p/16.0)*16.0;
    let side=select(vec2<i32>(-16),vec2<i32>(16),q>=vec2<f32>(8.0));
    let d=min(q,16.0-q);
    let cell=vec2<i32>(floor(p));
    var room=8.0;
    if lake_tile(cell+vec2<i32>(side.x,0))==0 {room=d.x;}
    if lake_tile(cell+vec2<i32>(0,side.y))==0 {room=min(room,d.y);}
    if lake_tile(cell+side)==0 {room=min(room,length(d));}
    return smoothstep(0.0,7.0,room);
}
fn lake_material(local:vec2<f32>) -> vec2<f32> {
    let cell=vec2<i32>(floor(local+banks[2].xy));
    let tile=lake_tile(cell);
    if tile==0 { return vec2<f32>(0.0); }
    let q=cell%16;
    return banks[tile+q.y*16+q.x].xy;
}
fn linear565(code:u32) -> vec3<f32> {
    let rgb=vec3<f32>(vec3<u32>((code>>11u)&31u,(code>>5u)&63u,code&31u))/vec3<f32>(31.0,63.0,31.0);
    return rgb*rgb;
}

// Both meshes read one column. The texture of a blue water block is
// never a substitute for the rock or silt underneath a full source.
fn lake_tint(site:u32, options:u32, depth:f32, storm:f32) -> vec4<f32> {
    let soil=(site>>5u)&3u;
    var tint=vec3<f32>(0.016,0.216,0.33);
    if (options&16u)!=0u {tint=mix(tint,linear565(site>>8u),0.57);}
    var amount=0.0;
    if (site&128u)!=0u && (options&128u)!=0u {
        tint=mix(tint,vec3<f32>(0.069,0.20,0.031),0.36);
        amount+=0.18;
    }
    if soil==2u && (options&32u)!=0u {
        tint=mix(tint,vec3<f32>(0.166,0.084,0.04),0.48);
        amount+=0.4;
    }
    if soil!=0u && (options&64u)!=0u {
        let s=(0.16+0.6*storm)/(1.0+depth*0.15);
        amount+=s;
        tint=mix(tint,vec3<f32>(0.476,0.30,0.136),s);
    }
    return vec4<f32>(tint,min(amount,1.0));
}

// March the reflected ray through the loaded height field. Step to
// the next four-block boundary only if the entire square lies below
// the ray. A single post remains visible between two spans of water.
fn opposite_bank(pos:vec3<f32>, ray:vec3<f32>, daylight:vec3<f32>, sky:vec3<f32>) -> vec3<f32> {
    let start=pos.xz+banks[2].xy;
    let forward=ray.xz>=vec2<f32>(0.0);
    let inverse=1.0/max(abs(ray.xz),vec2<f32>(0.00001));
    let rise=max(0.0,ray.y);
    var enter=0.015;
    var across=false;
    for(var n=0;n<42;n++) {
        let at=start+ray.xz*enter;
        let cell=vec2<i32>(floor(at));
        let tile=lake_tile(cell);
        if tile==0 { break; }
        let q=cell%16;
        let group=tile+256+4*(q.y/4)+q.x/4;
        let y=pos.y+rise*enter;
        // The ray never descends. Cross the largest clear square
        // containing this cell without stepping over a post or leaf.
        let bounds=banks[group].xyz;
        let empty=bounds.x<=y;
        let wide=select(8.0,16.0,bounds.z<=y);
        let size=select(select(1.0,4.0,empty),wide,bounds.y<=y);
        let part=fract(at/size);
        let edge=select(part,1.0-part,forward)*size*inverse;
        let leave=enter+min(edge.x,edge.y);
        if !empty {
            let column=banks[tile+q.y*16+q.x];
            let solid=y<column.x && column.y>=0.0;
            let crown=y<column.z && pos.y+rise*leave>column.z-4.4;
            if solid || crown {
                let leaves=crown && !solid;
                let tint=bank_color(select(column.y,column.w,leaves));
                let face=select(0.59,0.77,across);
                // Upper branches catch more skylight than a cliff foot.
                let elevation=smoothstep(0.0,10.0,y-pos.y);
                let shade=select(face*(0.68+0.32*elevation),0.31+0.18*elevation,leaves);
                let haze=0.017+0.21*smoothstep(9.0,54.0,enter);
                return mix(daylight*tint*shade,sky,haze);
            }
        }
        if leave>67.0 { break; }
        across=edge.x<edge.y;
        enter=leave+0.0002;
    }
    return sky;
}

// Let different trains carry the reflection in and out of a gust.
// Frequencies are whole cycles per 256 blocks. Each wave travels at its
// own gravity-wave speed and softens as its wavelength approaches a pixel.
const WAVE_X=vec4<f32>(123.0,-222.0,103.0,337.0);
const WAVE_Z=vec4<f32>(92.0,78.0,-381.0,655.0);
const WAVE_HEIGHT=vec4<f32>(0.0051,0.0027,0.00129,0.00048);

fn wind_phase(p:vec2<f32>, t:f32, low:vec2<f32>) -> vec4<f32> {
    let bend=vec2<f32>(sin(dot(p,vec2<f32>(47.0,-54.0))+0.73*low.y-t*1.37),
                       cos(dot(p,vec2<f32>(76.0,31.0))+0.95*low.x+t*1.08));
    let q=p+0.0039*bend+0.0028*low;
    return WAVE_X*q.x+WAVE_Z*q.y-t*vec4<f32>(6.08,7.53,9.75,13.32);
}

// Follow sunlight back from the bed through a mean water plane. The wave
// curvature changes the footprint of a bundle of rays on the bed. Freeze
// the slowly varying bend over the bundle and use the same four phases
// as the surface. A finite footprint softens the narrowest folds.
fn focused_light(phase:vec4<f32>, strength:f32, height:f32, receiver:vec2<f32>,
                 sun:vec3<f32>, footprint:f32, fine:f32) -> f32 {
    let inside=0.751*sun.xz;
    let rise=sqrt(max(0.4,1.0-dot(inside,inside)));
    let shift=(receiver+inside*(height/rise))*(6.2831853/256.0);
    let incoming=phase+WAVE_X*shift.x+WAVE_Z*shift.y;
    let scale=(1.0-0.751*sun.y/rise)*height*strength*(6.2831853/256.0);
    let k=sin(incoming)*WAVE_HEIGHT*vec4<f32>(1.0,1.0,1.0,fine)*scale;
    let xx=1.0+dot(k,WAVE_X*WAVE_X);
    let zz=1.0+dot(k,WAVE_Z*WAVE_Z);
    let xz=dot(k,WAVE_X*WAVE_Z);
    let area=abs(xx*zz-xz*xz);
    let width=0.13+min(0.43,footprint*3.2);
    let sharp=1.0-smoothstep(0.0,width,area);
    let soft=1.0-smoothstep(0.12,0.93,area);
    return 1.55*sharp*sqrt(0.13/width)+0.68*soft-0.19*smoothstep(1.0,2.3,area);
}

// Mix oppositely travelling ridges instead of multiplying time by a
// per-cell direction. A change in the current cannot reset their phase.
fn running_ripples(p:vec2<f32>,t:f32,flow:vec2<f32>,low:vec2<f32>) -> vec2<f32> {
    let phase=p*364.0+low*1.86;
    let travel=t*8.1;
    return abs(flow)*sin(phase)*cos(travel)-flow*cos(phase)*sin(travel);
}

fn pipeline_fragment(input:PipelineInput) -> vec4<f32> {
    let distant=input.uv.y < -512.0;
    let tags=floor((input.uv+vec2<f32>(64.0))/512.0);
    let bits=select(u32(max(0.0,tags.y)),60u,distant);
    let voxel=select((bits&64u)!=0u,input.color.g>0.5,distant);
    let real=select((bits&1u)!=0u,input.color.r>0.5,distant);
    let position=input.position+banks[0].xyz;
    let coarse=select(input.uv-tags*512.0,input.uv+vec2<f32>(0.0,1024.0),distant);
    // The UV bands retain the integer offset even when interpolation
    // discards small fractions. Recover those from the actual vertex.
    let grid=position.xz+round(coarse-position.xz);
    let uv=select(grid,(floor(grid*16.0)+0.5)/16.0,voxel);
    let p=uv*(6.2831853/256.0);
    let t=select(frame.time,floor(frame.time*12.0)/12.0,voxel);
    // Packed material bands can put UVs above 200,000. A derivative
    // across their rounded low bits makes bright steps on a moving sheet.
    let footprint=max(length(dpdx(input.position.xz)),length(dpdy(input.position.xz)));
    let detail=1.0-smoothstep(0.044,0.19,footprint);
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
    let edges=min(position.xz, vec2<f32>(banks[0].w)-position.xz);
    let margin=min(edges.x,edges.y);
    var column_data=vec2<f32>(0.0);
    if banks[2].w>0.0 && eye.y>0.0 && abs(position.y-banks[2].z)<=0.42 {
        column_data=lake_material(position.xz);
    }
    let lake=column_data.y<0.0;
    if distant {
        if !lake || (margin>=1.0 && home>=0 && banks[home+1].z>0.0) { discard; }
    } else if home<0 { discard; }
    var bottom=vec4<f32>(0.0);
    var surface=vec4<f32>(0.0);
    var dye=input.color.rgb;
    var current=vec2<f32>(0.0);
    if lake {
        let site=u32(-column_data.y)-1u;
        let rock=u32(column_data.x);
        let deep=max(1.0/9.0,f32(site&31u)-1.0/9.0);
        let material=lake_tint(site,options,deep,thunder);
        bottom=vec4<f32>(banks[2].z-deep,column_data.x,f32((rock>>16u)&15u)/15.0,f32(rock>>20u)/15.0);
        surface=vec4<f32>(-2048.0,0.0,deep,material.w);
        dye=material.xyz;
    } else {
        bottom=banks[home];
        current=current_at(bottom.z);
        bottom.z=2.0*fract(0.5*bottom.z);
        surface=banks[home+1];
    }
    let depth=surface.z;
    let corners=u32(surface.w*0.5);
    let turbidity=clamp(surface.w-f32(corners)*2.0,0.0,1.0);
    let open=smoothstep(0.5,7.0,depth);
    let encoded_flow=select(u32(max(tags.x,0.0)),15u*32u,distant);
    let roughness=1.0-f32((encoded_flow>>5u)&15u)/15.0;
    let foam_enabled=(encoded_flow&31u)<16u;
    var impact=select(0.0,f32(encoded_flow&15u)/15.0,foam_enabled);
    if !distant && !voxel && foam_enabled && (options&8u)!=0u {
        impact=aeration(position.xz,bottom.x+depth);
    }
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
    let drive=clamp(select(roughness,0.0,lake)+impact,0.0,1.0)*banks[1].w;
    let moving=select(0.0,drive,rolling);
    let fine=1.0-smoothstep(0.014,0.062,footprint);
    var contact=vec4<f32>(0.0);
    if detail>0.04 && up.y>0.68 && water_side>=0.0 {
        contact=bank_contact(position,bottom.x+depth,detail,&current);
    }
    var slope=micro*agitation*detail*banks[1].w;
    slope+=low*(0.046+0.058*open)*broad*near_sea*moving*(1.0-0.60*detail);
    var phase=vec4<f32>(0.0);
    var strength=0.0;
    if moving>0.0 && detail>0.0 {
        let shelter_band=sin(dot(p,vec2<f32>(20.0,-13.0))-t*0.83+0.76*low.y);
        let slack=smoothstep(-0.44,0.86,shelter_band)*(1.0-thunder);
        phase=wind_phase(p,t,low);
        let wave=cos(phase)*WAVE_HEIGHT*vec4<f32>(1.0,1.0,1.0,fine);
        let wind_wave=vec2<f32>(dot(WAVE_X,wave),dot(WAVE_Z,wave));
        let stream=running_ripples(p,t,current,low);
        // Exposure already reduces the wave energy in sheltered water.
        // Retain short crossing waves even where the current is zero.
        let crossing=vec2<f32>(shear+0.66*ripple,0.92*bow-0.53*ripple);
        let fold=wind_wave+0.78*crossing+0.68*stream+0.50*up.xz*bow;
        strength=(select(0.159,0.198,real)+0.036*open+0.04*thunder)*moving*detail*(1.09-0.23*slack);
        slope+=fold*strength;
    }
    if !voxel {slope+=contact.xy;}
    if lake && !voxel {
        // A travelling wind patch interrupts the still reflection.
        // The longer folds survive minification without drawing the
        // high-frequency pattern across the whole lake.
        let swell=dot(p,vec2<f32>(15.0,-8.0))-0.81*t;
        let gust=sin(swell+0.91*sin(dot(p,vec2<f32>(4.0,7.0))+0.33*t));
        let energy=0.12+0.88*smoothstep(-0.43,0.78,gust);
        let chop=vec2<f32>(cos(wind+0.84*shear),sin(drift+0.57*bow));
        let crosswind=sin(0.46*drift-0.63*wind+0.93*gust+0.27*t);
        let folds=vec2<f32>(cos(wind+1.47*crosswind),sin(1.33*drift+0.68*gust));
        let ruffle=(low*0.011+folds*0.012)*broad+chop*0.018*detail+micro*(0.012*detail+0.016*fine);
        let strength=(0.21+energy*1.21+thunder*1.25)*banks[1].w;
        slope=mix(slope,ruffle*strength+contact.xy,1.0-smoothstep(0.02,0.48,impact));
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
    var mirror=vec3<f32>(0.0);
    if lake {
        mirror=opposite_bank(position,reflected,daylight,weather*sky);
    } else {
        mirror=river_mirror(position,reflected,daylight,weather*sky);
    }
    mirror+=glare*vec3<f32>(1.61,1.31,0.76)*(0.71+detail);
    let refracted=refract(-eye,normal,0.751);
    // A shallow ray often meets the side of a step before reaching
    // the bottom of its column. Use the actual opaque hit as an upper
    // bound and limit the path through a clear water column by Snell's law.
    let column=depth/max(0.15,-refracted.y);
    let distance_in_water=select(0.0,min(path,min(column,32.0)),depth_fade);
    let bent=position.xz+refracted.xz*min(distance_in_water,8.0);
    var floor_color=vec3<f32>(0.0);
    if lake {
        // A bent path may cross the near survey boundary in either
        // direction. Read the same material beyond that edge.
        var hit=column_data;
        if refraction && distance_in_water<10.0 {
            let next=lake_material(bent);
            if next.y<0.0 { hit=next; }
        }
        floor_color=linear565(u32(hit.x))*(1.0-smoothstep(4.0,10.0,distance_in_water));
    } else {
        let next=bank_cell(bent);
        var destination=bottom;
        if refraction && next>=0 {destination=banks[next];}
        floor_color=bank_color(destination.y);
    }
    let through=exp(-distance_in_water*vec3<f32>(0.58,0.169,0.089))*(1.0-turbidity);
    // Extinction of the bed and light returned by the water have
    // different colours. Preserve clear windows over gravel and let a
    // deep column lose green gradually, before the sky reflects in it.
    let body=smoothstep(0.54,select(9.6,7.4,real),distance_in_water);
    let clear_shoal=select(vec3<f32>(0.018,0.33,0.31),vec3<f32>(0.024,0.39,0.34),real);
    let dark=mix(clear_shoal,vec3<f32>(0.002,0.023,0.071),body);
    let tint_weight=mix(0.41-0.23*body,0.87,turbidity);
    var blue=mix(dark,dye,tint_weight);
    if lake {
        // In long paths the clay and gravel lose contrast. Mineral
        // scatter remains visible below the silhouette of the bank.
        let mineral=mix(vec3<f32>(0.016,0.35,0.29),vec3<f32>(0.003,0.069,0.105),body);
        blue=mix(blue,mineral,0.76*(1.0-turbidity));
    }
    let glow=vec3<f32>(1.0,0.52,0.17)*bottom.w*bottom.w;
    let shelter_light=1.0-contact.z*vec3<f32>(0.65,0.56,0.43);
    let incident=daylight*(0.23+0.75*bottom.z)*shelter_light+glow;
    let bed=floor_color*through;
    var water=(blue+bed*mix(0.52,0.34,body))*incident;
    if !lake && !voxel && water_side>0.0 && depth_fade {
        // The ray may end on a vertical step before the bed of its column.
        // Keep a warm window over the shallows and let the deep water
        // take over as the red and green channels disappear.
        let height=min(depth,max(0.0,eye.y*path));
        let clear_path=(1.0-turbidity)*(1.0-smoothstep(3.2,8.4,distance_in_water));
        let scatter=blue*(vec3<f32>(1.0)-0.62*through);
        let sand=floor_color*exp(-distance_in_water*vec3<f32>(0.37,0.134,0.077));
        water=mix(water,(scatter+0.88*sand)*incident,clear_path);
        let sunlit=smoothstep(0.02,0.42,sun.y)*(1.0-thunder)*shadow;
        if (options&256u)!=0u && strength>0.0 && sunlit*clear_path>0.0 && height>0.05 {
            let flat=-eye.xz*(0.751*height/sqrt(max(0.4,1.0-0.564*dot(eye.xz,eye.xz))));
            let shift=select(-eye.xz*min(8.0,path),mix(flat,bent-position.xz,0.28),refraction);
            let focus=focused_light(phase,strength,height,shift,sun,footprint,fine);
            let energy=clear_path*sunlit*(1.0-contact.z)*smoothstep(0.0,0.42,height);
            water+=sand*daylight*energy*focus*vec3<f32>(1.04,1.03,0.92);
        }
    }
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
    let sheen=select(fresnel*facing*shelter,fresnel+(1.0-fresnel)*open*(0.11+0.24*(1.0-smoothstep(0.12,0.58,cosine))),lake);
    let silver=clamp(sheen+glint+0.35*ridge+fringe,0.0,1.0);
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
    // A steep facet, its breaking crest and a recent impulse can all
    // describe the same patch of air. Adding them filled the entire
    // sloping quad with white, even above a very thin veil of water.
    let jet=max(crest*0.71,rushing*0.64);
    let air=max(impact,jet);
    let streak=sin(1.61*bow+0.83*shear+0.47*wind-1.13*t);
    let pocket=0.5+0.5*streak;
    let froth=air*(0.61+0.34*pocket+0.34*lace*detail);
    let volume=smoothstep(0.0,0.17,min(depth,path))*0.92;
    let dense=smoothstep(0.62,1.08,froth)*volume;
    let film=fine*thread*smoothstep(0.1,0.84,air)*0.77*volume;
    let flecks=thread*front*volume*smoothstep(0.09,0.58,0.56+0.26*ripple-0.27*shear);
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
    let ring=clamp(floor(margin),1.0,3.0)/3.0;
    var weight=smoothstep(1.0,4.0,margin);
    if lake {
        let edge=abs(position.xz-vec2<f32>(banks[0].w*0.5));
        let range=1.0-smoothstep(43.0,63.0,max(edge.x,edge.y));
        weight=mix(weight,range,lake_coverage(position.xz));
    }
    // For the long return path under the water, let the existing
    // section carry the engine's fog through to the survey boundary.
    // Leave the near Snell window visible in both directions.
    if water_side<0.0 {
        weight*=1.0-smoothstep(3.0,9.0,length(dir))*(1.0-smoothstep(0.48,0.73,cosine));
    } else if !lake {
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
    let coverage=select(min(1.0,input.color.a/(ring*tint)),1.0,lake);
    return vec4<f32>(color,alpha*coverage*weight);
}
