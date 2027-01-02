// A single depth-tested boundary, drawn in place of the portable water
// shader. The optional cove buffer contains only observations from this view.
// Field offsets and ring orientation are defined in shore/light.rs.
fn wave_hash(p: vec2<f32>) -> f32 {
    var q=fract(p.xyx*vec3<f32>(0.1031,0.1030,0.0973));
    q+=dot(q,q.yzx+vec3<f32>(33.33));
    return fract((q.x+q.y)*q.z);
}
fn grain(p: vec2<f32>) -> f32 {
    let c=floor(p);
    let f=fract(p);
    let a=f*f*(3.0-2.0*f);
    return mix(mix(wave_hash(c),wave_hash(c+vec2<f32>(1,0)),a.x),
               mix(wave_hash(c+vec2<f32>(0,1)),wave_hash(c+vec2<f32>(1,1)),a.x),a.y);
}
fn rgb(v:f32)->vec3<f32> {
    let word=u32(v);
    let b=vec3<f32>(vec3<u32>(word>>16u,(word>>8u)&255u,word&255u))/255.0;
    return b*b;
}
fn terrain(p:vec2<f32>)->vec4<f32> {
    let grid=vec2<i32>(floor(p))+vec2<i32>(16,12);
    if any(grid<vec2<i32>(0)) || any(grid>=vec2<i32>(64)) {return vec4<f32>(-512.0,0.0,0.0,0.0);}
    return cove[25+grid.x+grid.y*64];
}
// A negative last channel marks a wet column under a canopy or bridge.
// Retain the upper block for reflected rays and use the actual submerged
// block for refraction. The two layers share the packed light sample.
fn covered_light(cell:vec4<f32>)->vec2<f32>{
    let data=u32(max(0.0,-cell.w-1.0));
    return vec2<f32>(vec2<u32>((data>>4u)&15u,data&15u))/15.0;
}
fn riverbed(p:vec2<f32>)->vec4<f32> {
    let cell=terrain(p);
    if cell.w>=0.0 {return cell;}
    let h=floor((-cell.w-1.0)/256.0)-32.0;
    return vec4<f32>(h,cell.z,covered_light(cell));
}
// The CPU sends gradients of the connected liquid, independent of bed
// depth. Use the mesh interpolation fraction to avoid snapping at 20 Hz.
// The second quality bank begins at 2.0 and shares this same clock.
fn slope_at(p:vec2<i32>)->vec4<f32>{
    let q=clamp(p,vec2<i32>(0),vec2<i32>(31,39));
    return cove[5481+q.y*32+q.x];
}
fn sheet_normal(p:vec2<f32>)->vec3<f32> {
    let grid=vec2<i32>(floor(p));
    let f=fract(p);
    let state=mix(mix(slope_at(grid),slope_at(grid+vec2<i32>(1,0)),f.x),
                  mix(slope_at(grid+vec2<i32>(0,1)),slope_at(grid+vec2<i32>(1,1)),f.x),f.y);
    let time=cove[0].w-select(0.0,2.0,cove[0].w>1.5);
    let v=mix(state.xy,state.zw,time);
    return normalize(vec3<f32>(-v.x,1.0,-v.y));
}
// Filter the returned light, never the depth used for collision or
// occlusion. A ray can miss the retained area or hit a cliff above water.
fn wet_return(cell:vec2<f32>,level:f32)->vec4<f32> {
    let bank=riverbed(cell);
    let valid=smoothstep(-32.0,-29.0,bank.x)*(1.0-smoothstep(-0.5,0.4,bank.x-level));
    let glow=vec3<f32>(1.0,0.49,0.12)*bank.w*bank.w;
    return vec4<f32>((rgb(bank.y)*(0.38+0.48*bank.z)+glow)*valid,valid);
}
fn submerged(p:vec2<f32>,level:f32,base:vec3<f32>)->vec3<f32> {
    let cell=floor(p-0.5)+0.5;
    let f=fract(p-0.5);
    let a=mix(wet_return(cell,level),wet_return(cell+vec2<f32>(1,0),level),f.x);
    let b=mix(wet_return(cell+vec2<f32>(0,1),level),wet_return(cell+vec2<f32>(1,1),level),f.x);
    let r=mix(a,b,f.y);
    return r.rgb+(1.0-r.a)*base;
}
fn bed_clearance(p:vec3<f32>)->f32 {
    return clamp(p.y-riverbed(p.xz).x,0.12,10.0);
}
// A wetting surface rises at the wall, tipping its normal toward the
// pool. Check only the two nearest faces of this block. An internal seam
// between two open water columns cannot bend the reflection.
fn rim_slope(p:vec3<f32>, detail:f32) -> vec2<f32> {
    let f=fract(p.xz);
    let d=min(f,1.0-f);
    let ds=select(vec2<f32>(-1.0),vec2<f32>(1.0),f>vec2<f32>(0.5));
    var slope=vec2<f32>(0.0);
    for(var k=0;k<2;k++) {
        if d[k]>=0.115 {continue;}
        var next=floor(p.xz)+0.5;
        next[k]+=ds[k];
        let wall=riverbed(next).x;
        let contact=smoothstep(-0.055,0.06,wall-p.y);
        let lip=1.0-d[k]*(1.0/0.115);
        slope[k]=-ds[k]*0.58*lip*lip*contact;
    }
    return slope*detail;
}
fn water_depth(p:vec3<f32>)->f32 {
    let cell=vec3<f32>(floor(p.x-0.5)+0.5,p.y,floor(p.z-0.5)+0.5);
    let f=fract(p.xz-0.5);
    return mix(mix(bed_clearance(cell),bed_clearance(cell+vec3<f32>(1,0,0)),f.x),
               mix(bed_clearance(cell+vec3<f32>(0,0,1)),bed_clearance(cell+vec3<f32>(1,0,1)),f.x),f.y);
}
// Outer water uses Horizon's static section mesh. Approach the same
// biome and depth response before reaching a loaded source on that mesh.
// An unobserved exterior, a dry cell or a disconnected shelf has weight 0.
fn outside_light(k:i32,light:vec3<f32>)->vec4<f32> {
    let a=cove[6761+k];
    let gain=(0.12+0.88*a.w)*light;
    return vec4<f32>(rgb(a.y)*gain*vec3<f32>(0.81,0.94,0.86),a.z);
}
fn adjacent(uv:vec2<f32>,y:f32,light:vec3<f32>,source:vec4<f32>,air:f32)->vec4<f32> {
    let u=clamp(uv,vec2<f32>(0.0),vec2<f32>(31.999,71.999));
    let reach=max(0.0,cove[6761+i32(u.x)].x-512.0);
    let west=min(u.x,32.0-u.x);
    let south=min(u.y,40.0+reach-u.y);
    var k=select(32,0,u.y>20.0)+i32(u.x);
    if west<south && u.y<40.0 {k=select(64,104,u.x>16.0)+i32(u.y);}
    let edge=outside_light(k,light);
    let distance=min(west,south);
    let code=cove[6761+k].x;
    let contact_y=select(code,-1.0/9.0,code>=512.0);
    let contact=(1.0-smoothstep(0.0,5.75,distance))*(1.0-smoothstep(0.55,1.5,abs(contact_y-y)));
    return mix(source,edge,select(0.0,contact*(1.0-air),edge.a>0.0));
}
fn dye(p:vec2<i32>)->vec4<f32>{
    let q=clamp(p,vec2<i32>(0),vec2<i32>(31,39));
    return cove[4121+q.y*32+q.x];
}
fn tracer(p:vec2<f32>)->vec4<f32> {
    let grid=vec2<i32>(floor(p));
    let f=fract(p);
    let a=f*f*(3.0-2.0*f);
    return mix(mix(dye(grid),dye(grid+vec2<i32>(1,0)),a.x),
               mix(dye(grid+vec2<i32>(0,1)),dye(grid+vec2<i32>(1,1)),a.x),a.y);
}
// Block sediment and flow remain at full resolution. Interpolate the
// volume-weighted dissolved color at the centers of four-block patches.
fn swatch(cell:vec2<i32>)->vec4<f32> {
    let q=clamp(cell,vec2<i32>(0),vec2<i32>(7,9));
    return cove[5401+q.y*8+q.x];
}
// The incident vector is followed by four exposure values per
// vec4. Interpolate at tile centres to avoid visible four-block seams.
fn lee_at(i:vec2<i32>)->f32 {
    let q=clamp(i,vec2<i32>(0),vec2<i32>(7,9));
    return cove[6906+q.y*2+(q.x>>2u)][u32(q.x)&3u];
}
fn gust(p:vec2<f32>)->vec2<f32> {
    let base=cove[6905].xy;
    let u=p*0.25-vec2<f32>(0.5);
    let i=vec2<i32>(floor(u));
    let f=smoothstep(vec2<f32>(0.0),vec2<f32>(1.0),fract(u));
    let scale=mix(mix(lee_at(i),lee_at(i+vec2<i32>(1,0)),f.x),
        mix(lee_at(i+vec2<i32>(0,1)),lee_at(i+vec2<i32>(1,1)),f.x),f.y);
    return base*mix(scale,1.0,smoothstep(40.0,46.0,p.y));
}
// The last plane is a short-lived response to agitation, packed as four
// adjacent columns per vector. Draw darkness with no spontaneous sparks.
fn plankton_at(i:vec2<i32>) -> f32 {
    let q=clamp(i,vec2<i32>(0),vec2<i32>(31,39));
    return cove[6926+q.y*8+(q.x>>2u)][u32(q.x)&3u];
}
fn plankton(p:vec2<f32>) -> f32 {
    let u=p-vec2<f32>(0.5);
    let i=vec2<i32>(floor(u));
    let f=smoothstep(vec2<f32>(0.0),vec2<f32>(1.0),fract(u));
    return mix(mix(plankton_at(i),plankton_at(i+vec2<i32>(1,0)),f.x),
               mix(plankton_at(i+vec2<i32>(0,1)),plankton_at(i+vec2<i32>(1,1)),f.x),f.y);
}
fn chemistry(p:vec2<f32>)->vec4<f32> {
    let uv=p*0.25-0.5;
    let q=vec2<i32>(floor(uv));
    let f=fract(uv);
    return mix(mix(swatch(q),swatch(q+vec2<i32>(1,0)),f.x),
        mix(swatch(q+vec2<i32>(0,1)),swatch(q+vec2<i32>(1,1)),f.x),f.y);
}
// Reflected rays meet nearby cliffs, trees and builds before reaching sky.
// The field stores height, map color and sky and block light. Objects use a
// small list of moving bounds. Missing columns never occlude the horizon.
// Timbers share the moving section used to lower the mesh inside the
// hull. The fraction of the actor count identifies these leading records.
fn timber_count()->u32 {
    return u32(fract(cove[1].w)*16.0);
}
fn hull_space(p:vec3<f32>,shape:vec4<f32>)->vec3<f32> {
    let local=vec2<f32>(dot(p.xz,shape.yx),dot(p.xz,vec2<f32>(-shape.x,shape.y)));
    return vec3<f32>(local.x,p.y-dot(local,shape.zw),local.y);
}
// The visible hull cuts the water at the same rounded shoulders as the
// mesh. Use the velocity relative to the film for short bow folds. The
// simulation keeps the travelling wake after the timber has passed.
fn timber_line(p:vec3<f32>,flow:vec2<f32>,time:f32,ripple:f32,air_eye:bool)->vec4<f32> {
    var line=vec4<f32>(0.0);
    let count=timber_count();
    for(var j=0u;j<8u;j++) {
        if j>=count {break;}
        let keel=cove[9u+j*2u];
        let v=p-keel.xyz;
        if dot(v.xz,v.xz)>3.24 {continue;}
        let shape=cove[10u+j*2u];
        let local=hull_space(v,shape);
        // Stay inside the actual wooden rim, including either end of
        // a chest boat. Never show the floor of the displaced volume as
        // a turquoise second surface through the sheet in front of it.
        let q=abs(local.xz)-vec2<f32>(0.46,0.82);
        let edge=max(q,vec2<f32>(0.0));
        let dist=length(edge);
        let d=dist+min(max(q.x,q.y),0.0)-0.16;
        if d>0.62 {continue;}
        let packed=u32(keel.w);
        let dry=f32(packed&255u)*(1.0/255.0);
        if air_eye && dry>0.98 && local.y> -0.05 && local.y<0.55 && d< -0.112 {discard;}
        if d< -0.27 {continue;}
        let motion=(vec2<f32>(f32((packed>>8u)&127u),f32(packed>>15u))-64.0)*0.125;
        let wet=smoothstep(-0.04,0.10,local.y)*(1.0-smoothstep(0.69,1.04,local.y))*dry;
        let contact=wet*(1.0-smoothstep(0.0,0.27,abs(d-0.021)));
        let outward=sign(local.xz)*edge/max(0.001,dist);
        let side=outward.x*shape.yx+outward.y*vec2<f32>(-shape.x,shape.y);
        let relative=motion-flow;
        let pressure=smoothstep(0.035,2.24,dot(relative,side));
        let shoulder=smoothstep(0.035,2.24,length(relative));
        let trail=wet*(0.72*pressure+0.28*shoulder)*smoothstep(-0.12,0.025,d)
                *(1.0-smoothstep(0.12,0.62,d));
        let radius=clamp((d-0.036)/0.564,0.0,1.0);
        let rise=4.0*radius*(1.0-radius)*wet*smoothstep(0.29,0.65,local.y);
        if contact+trail+0.23*rise>line.z+line.w {
            let phase=d*23.0+dot(relative,v.xz)*1.72-4.52*time;
            let crease=sin(phase)+0.38*cos(phase*1.64+local.z*5.2);
            // The dry well rises toward the water outside the boat.
            // Its normal points back toward the timber.
            line=vec4<f32>(side*(-0.45*contact-0.58*rise+0.32*trail*crease*ripple),contact,trail);
        }
    }
    return line;
}
// A moving paddle leaves a packet whose faster, longer waves lead the
// short folds. The server already supplied the stroke angle. The observed
// launch point is fixed, even when the boat turns or the observer moves.
fn blade_wash(p:vec3<f32>,flow:vec2<f32>,grain_value:f32)->vec4<f32> {
    var result=vec4<f32>(0.0);
    let count=u32(cove[2].w);
    for(var i=0u;i<4u;i++) {
        if i>=count {break;}
        let hit=cove[5u+i];
        let age=fract(hit.w);
        let delta=p.xz-hit.xz-flow*(0.41*age);
        if dot(delta,delta)>9.0 || abs(p.y-hit.y)>0.85 {continue;}
        let code=u32(hit.w);
        let pull=normalize(vec2<f32>(f32(code&31u),f32(code>>5u))-15.5);
        // The eddy travels down the actual stroke. The first small
        // pressure wave spreads faster, with a long fan behind the blade.
        let along=dot(delta,pull);
        let crosswise=delta-pull*along;
        let r=length(delta);
        let fan=smoothstep(-0.55,0.69,along/max(0.04,r));
        let run=0.16+age*(3.68-1.38*age);
        let curl=grain(p.xz*2.16-1.22*pull*age+0.14*grain_value);
        let front=run*(0.63+0.37*fan)+0.16*(curl-0.5);
        let d=r-front;
        let width=0.23+0.49*age;
        let weight=(1.0-smoothstep(0.28,0.84,abs(p.y-hit.y)))*
                    (1.0-smoothstep(0.44,1.0,age))/(1.0+2.35*age);
        let wave=weight*(1.0-smoothstep(0.012,width,abs(d+0.42*width)));
        let fold=sin(d*(23.0-9.0*age)-10.0*age+0.83*grain_value);
        let envelope=wave*(0.24+0.76*fan)*(0.54+0.68*curl);
        let offset=along-0.54*run;
        let broad=0.18+0.25*age;
        let lengthwise=0.32+0.68*age;
        let radius2=dot(crosswise,crosswise)/(broad*broad)+offset*offset/(lengthwise*lengthwise);
        let boil=weight*(1.0-smoothstep(0.05,1.54,radius2+0.56*(curl-0.5)));
        let froth=boil*(1.0-smoothstep(0.17,0.63,age))*(0.42+0.57*curl);
        let eddy=vec2<f32>(-delta.y,delta.x)*boil;
        let normal=delta/max(0.025,r)*(0.38*fold*envelope)+0.54*eddy-0.24*pull*boil;
        result=vec4<f32>(result.xy+normal,max(result.z,max(envelope,boil)),max(result.w,froth));
    }
    return result;
}

fn environment(o:vec3<f32>,dir:vec3<f32>,light:vec3<f32>,sky:vec3<f32>,t:f32)->vec3<f32> {
    var reach=47.0;
    var reflected=sky;
    var d=0.35;
    let steps=select(12,19,cove[0].w>1.5);
    for (var i=0;i<19;i=i+1) {
        if i>=steps {break;}
        let point=o+d*dir;
        let retained=terrain(point.xz);
        if retained.x== -512.0 {break;}
        let overhead=retained.w<0.0;
        var a=retained;
        if overhead {a=vec4<f32>(retained.xy,covered_light(retained));}
        // A low grazing ray can pass under the roof. Its top must not
        // become a vertical wall at the water's edge.
        if (!overhead || point.y>=a.x-1.12) && a.x>point.y+0.08 && a.x>o.y+0.045 {
            let tile=floor(vec2<f32>(point.x+point.z*0.17,point.y+point.z*0.41)*12.0);
            let grain_light=0.70+0.23*wave_hash(tile);
            let bounce=light*(0.29+0.71*a.z)+vec3<f32>(1.0,0.55,0.18)*a.w*a.w;
            let stone=rgb(a.y)*bounce*grain_light;
            reflected=mix(stone,sky,0.07+smoothstep(17.0,44.0,d)*0.74);
            reach=d;
            break;
        }
        d=d*select(1.30,1.18,cove[0].w>1.5)+0.30;
    }
    let fall=cove[3];
    if fall.w>0.0 && dir.z< -0.001 {
        let cross_t=(fall.z-o.z+4.0)/dir.z;
        let hit=o+cross_t*dir;
        if cross_t>0.0 && cross_t<reach && hit.y>0.0 && hit.y<fall.y && abs(hit.x-fall.x)<3.9 {
            let air=grain(vec2<f32>(hit.x*3.0,hit.y*0.27+t*4.0));
            reflected=mix(reflected,light*vec3<f32>(0.72,0.93,1.0),0.37+0.4*air);
            reach=cross_t;
        }
    }
    let actors=min(8u,u32(cove[1].w));
    for (var j=0u;j<8u;j=j+1u) {
        if j>=actors {break;}
        let entity=cove[9u+j*2u];
        let shape=cove[10u+j*2u];
        var tint=entity.w;
        var half_size=shape.xyz;
        var origin=entity.xyz-o;
        var beam=dir;
        if j<timber_count() {
            origin=hull_space(origin,shape)+vec3<f32>(0.0,0.265,0.0);
            beam=hull_space(dir,shape);
            half_size=vec3<f32>(0.613,0.265,0.96);
            tint=9920561.0;
        }
        let inverse=select(vec3<f32>(-1.0),vec3<f32>(1.0),beam>=vec3<f32>(0.0))/max(vec3<f32>(0.0001),abs(beam));
        let axis=origin*inverse;
        let edge=half_size*abs(inverse);
        let low=axis-edge;
        let high=axis+edge;
        let near_hit=max(max(low.x,low.y),low.z);
        if near_hit>0.025 && near_hit<reach && min(min(high.x,high.y),high.z)>near_hit {
            reflected=rgb(tint)*light;
            reach=near_hit;
        }
    }
    return reflected;
}
fn sky_light_at(o:vec3<f32>,sun:vec3<f32>)->f32 {
    var f=1.0;
    if sun.y>0.03 {
        for (var i=1;i<=6;i=i+1){
            let p=o+sun*(f32(i*i)*0.55);
            f=min(f,1.0-0.62*smoothstep(-0.17,0.65,terrain(p.xz).x-p.y));
        }
    }
    return f;
}
fn micro(p:vec2<f32>,t:f32)->vec2<f32> {
    let a=dot(p,vec2<f32>(2.92,3.23))-t*2.27;
    let b=dot(p,vec2<f32>(-4.66,2.05))+t*2.61+sin(a)*0.53;
    let c=dot(p,vec2<f32>(7.6,12.7))+sin(b)*0.92-t*3.42;
    return vec2<f32>(0.68*cos(a)+0.35*sin(b),0.55*sin(a)-0.56*cos(b)+0.23*cos(c));
}
// Each local packet has two crossing trains and a shorter oblique
// ripple. Filter each direction by its projected wavelength. A long
// footprint looking along the water can still resolve a crosswise wave.
fn packet_slope(id:vec2<f32>,d:vec2<f32>,t:f32,dx:vec2<f32>,dy:vec2<f32>)->vec2<f32> {
    let seed=wave_hash(id);
    let axis=vec2<f32>(cos(6.2831853*seed),sin(6.2831853*seed));
    let cross_axis=vec2<f32>(-axis.y,axis.x);
    let fine_axis=0.8*axis-0.6*cross_axis;
    let k=vec3<f32>(14.2,34.0,65.0)+vec3<f32>(15.4,18.0,32.0)*fract(seed*vec3<f32>(29.31,61.97,89.71));
    let phase=6.2831853*fract(seed*vec3<f32>(67.87,113.31,193.07));
    let u=vec3<f32>(axis.x,cross_axis.x,fine_axis.x);
    let v=vec3<f32>(axis.y,cross_axis.y,fine_axis.y);
    let footprint=k*max(abs(u*dx.x+v*dx.y),abs(u*dy.x+v*dy.y));
    let visible=1.0-smoothstep(vec3<f32>(0.82),vec3<f32>(2.55),footprint);
    let wave=k*(u*d.x+v*d.y)-sqrt(9.81*k)*0.39*t+phase;
    let slopes=visible*vec3<f32>(0.79,0.56,0.31)*sin(wave);
    return vec2<f32>(dot(slopes,u),dot(slopes,v));
}
fn ripple_packets(p:vec2<f32>,t:f32,dx:vec2<f32>,dy:vec2<f32>)->vec2<f32> {
    let q=(p-vec2<f32>(0.14,-0.09)*t)*0.70;
    let id=floor(q+dot(q,vec2<f32>(0.3660254)));
    let a=q-id+dot(id,vec2<f32>(0.21132487));
    let side=select(vec2<f32>(0.0,1.0),vec2<f32>(1.0,0.0),a.x>a.y);
    let b=a-side+0.21132487;
    let c=a-0.57735027;
    let r=max(vec3<f32>(0.0),vec3<f32>(0.5)-vec3<f32>(dot(a,a),dot(b,b),dot(c,c)));
    let w=normalize(r*r);
    return w.x*packet_slope(id,a/0.70,t,dx,dy)+w.y*packet_slope(id+side,b/0.70,t,dx,dy)
          +w.z*packet_slope(id+1.0,c/0.70,t,dx,dy);
}
// Three crossing capillary waves focus refracted sunlight. Approximate
// the area change under a small bundle of rays by the determinant of the
// horizontal mapping. The thin bright folds widen as the pixel footprint
// grows, then fade. With no movement there is no focusing.
fn focus_fold(q:vec2<f32>,clock:f32,depth:f32,energy:f32,footprint:f32)->f32 {
    let a=dot(q,vec2<f32>(2.92,3.23))-clock*2.27;
    let b=dot(q,vec2<f32>(-4.66,2.05))+clock*2.61+0.53*sin(a);
    let c=dot(q,vec2<f32>(7.60,12.7))-clock*3.42+0.92*sin(b);
    let k=vec3<f32>(0.64*sin(a),0.92*sin(b),0.49*sin(c));
    let bend=energy*(1.0-exp(-depth*0.82))*1.57;
    let xx=1.0+bend*dot(k,vec3<f32>(0.45,0.84,0.26));
    let zz=1.0+bend*dot(k,vec3<f32>(0.55,0.16,0.74));
    let xz=bend*dot(k,vec3<f32>(0.497,-0.369,0.441));
    let area=abs(xx*zz-xz*xz);
    let width=0.083+min(0.35,footprint*3.8);
    let line=(1.0-smoothstep(0.0,width,area))*sqrt(0.083/width);
    let spread=0.23*(1.0-smoothstep(0.0,0.56,area));
    return min(1.0,line+spread)*smoothstep(0.08,0.55,energy);
}
// A connected network of thin Plateau borders between bubbles. Use
// the two nearest jittered centres instead of repeating a foam tile.
fn foam_rims(q:vec2<f32>,width:f32)->f32 {
    let cell=floor(q);
    let p=fract(q);
    var pair=vec2<f32>(8.0);
    for(var y=-1; y<=1; y++) {
        for(var x=-1; x<=1; x++) {
            let n=vec2<f32>(f32(x),f32(y));
            let seed=wave_hash(cell+n);
            let center=n+0.13+0.74*vec2<f32>(seed,fract(35.07*seed));
            let v=center-p;
            let d=dot(v,v);
            pair=vec2<f32>(min(d,pair.x),min(max(d,pair.x),pair.y));
        }
    }
    let distance=sqrt(pair.y)-sqrt(pair.x);
    return 1.0-smoothstep(0.017,width,distance);
}

// offshore.rs packs four blend factors in the low nibbles. The high
// nibbles preserve foam at the wet rim, row spacing and surveyed depth.
// Interpolate in the local grid. A shoal can end one lane before another.
fn sea_sample(p:vec2<f32>,bytes:vec4<u32>)->vec4<f32> {
    let a=bytes>>vec4<u32>(4u);
    let data=a.x|(a.y<<4u)|(a.z<<8u)|(a.w<<12u);
    let stride=f32(1u<<((data>>10u)&3u));
    let f=fract(vec2<f32>(p.x,(p.y-40.0)/stride));
    let distance=vec4<f32>(bytes&vec4<u32>(15u))/15.0;
    let blend=mix(mix(distance.x,distance.w,f.x),mix(distance.y,distance.z,f.x),f.y);
    let air=mix(f32(data&31u),f32((data>>5u)&31u),f.x)*(1.0/31.0);
    let depth=f32(data>>12u);
    return vec4<f32>(blend,air*(1.0-smoothstep(40.0,41.0,p.y)),depth,stride);
}
// Two cell-centered gradients per vec4, in the same row order as
// the wave mesh. Interpolate the slopes before normalizing, including
// across the diagonal of a quad. Vertical closing faces keep their plane.
fn swell_at(p:vec2<i32>,last:i32)->vec2<f32> {
    let q=clamp(p,vec2<i32>(0),vec2<i32>(31,last));
    let pair=cove[7246+q.y*16+q.x/2];
    return select(pair.xy,pair.zw,(q.x&1)!=0);
}
fn swell_normal(p:vec2<f32>,stride:f32)->vec4<f32> {
    let grid=vec2<f32>(p.x,(p.y-40.0)/stride)-0.5;
    let q=vec2<i32>(floor(grid));
    let f=fract(grid);
    let last=i32(32.0/stride)-1;
    let nw=swell_at(q,last);
    let ne=swell_at(q+vec2<i32>(1,0),last);
    let sw=swell_at(q+vec2<i32>(0,1),last);
    let se=swell_at(q+vec2<i32>(1,1),last);
    let a=mix(nw,ne,f.x);
    let b=mix(sw,se,f.x);
    // Convergence of the measured slopes is positive at a convex ridge.
    // A tilted plane has none. This is a visual whitecap estimate.
    let convergence=mix(nw.x-ne.x,sw.x-se.x,f.y)+(a.y-b.y)/stride;
    let d=mix(a,b,f.y);
    let face=normalize(vec3<f32>(-d.x,1.0,-d.y));
    if grid.y<0.0 {
        return vec4<f32>(mix(sheet_normal(p-0.5),face,smoothstep(-0.5,0.0,grid.y)),0.0);
    }
    return vec4<f32>(face,convergence);
}
// Match the terrain sheet's depth ramp and sixteen coverage levels before
// the last moving cell. The bent normal can still catch a sunlit crest.
fn sea_section(depth:f32,biome:vec3<f32>,light:vec3<f32>)->vec4<f32> {
    let palette=mix(vec3<f32>(57.0,191.0,168.0),vec3<f32>(19.0,84.0,121.0),depth*0.125);
    let tint=(2.0*biome+5.0*palette/255.0)/7.0;
    let coverage=round((61.0+18.0*depth)/17.0)/15.0;
    return vec4<f32>(tint*tint*vec3<f32>(0.81,0.94,0.86)*light,coverage);
}

// Preserve the hue and attenuation of the actual water. Group the
// value into a few perceptual steps, then put broken, light-catching
// facets on the same 16-texel grid as the moving water and foam.
fn block_paint(tint:vec3<f32>,sky:vec3<f32>,ripple:vec2<f32>,energy:f32,air:f32,near:f32)->vec3<f32> {
    let lightness=sqrt(max(0.0,dot(tint,vec3<f32>(0.21,0.72,0.07))));
    let band=floor(lightness*9.0+0.5)/9.0;
    let value=mix(lightness,band,0.72);
    let enamel=tint*((0.018+value*value)/(0.018+lightness*lightness));
    let plane=clamp((ripple.x-ripple.y)*0.48,-1.0,1.0);
    let edge=step(0.57,plane)+0.69*step(0.78,plane);
    let facet=floor(plane*2.5+0.5);
    let water=enamel*(1.0+facet*0.12*energy);
    let flash=vec3<f32>(0.33,0.64,0.71)*edge*0.27*energy;
    let froth=step(0.18,air)*0.26+step(0.52,air)*0.44;
    let blocks=mix(water+flash*sky,sky*vec3<f32>(0.82,0.96,0.99),froth);
    return mix(tint,blocks,near);
}

fn pipeline_fragment(input:PipelineInput)->PipelineSurface {
    let group=vec2<u32>(floor((input.uv+vec2<f32>(8.0))/64.0));
    let uv=input.uv-64.0*vec2<f32>(group);
    let kind=(group.x>>8u)&7u;
    let controls=vec4<f32>(1.0,0.08,0.5,1.5);
    let refl=controls[(group.x>>11u)&3u];
    let clarity=controls[(group.x>>13u)&3u];
    let effects=(group.x>>2u)&63u;
    let style=group.x&3u;
    let square=style==3u;
    let realistic=style==2u;
    let angle=f32(group.y&1023u)*(6.2831853/1024.0);
    let storm=f32(group.y>>10u)/7.0;
    let t=select(frame.time,floor(frame.time*12.0)/12.0,square);
    // A packed tile has 56 positive UV units. The outer 32 rows
    // occupy twelve of them. Return to block space before shading.
    let offshore=kind==0u && uv.y>40.0;
    let position=select(uv,vec2<f32>(uv.x,40.0+(uv.y-40.0)*(8.0/3.0)),offshore);
    let s=select(position,(floor(position*16.0)+0.5)/16.0,square);
    let dir=frame.eye-input.position;
    let eye=normalize(dir);
    let span=length(dir);
    let point=input.position+cove[0].xyz;
    let delta=pipeline_scene_distance(input)-span;
    let path=clamp(delta,0.0,48.0);
    let grad=max(length(dpdx(input.uv)),length(dpdy(input.uv)));
    // Stride-compressed offshore UVs are not physical wavelengths.
    let footprint_x=dpdx(position);
    let footprint_y=dpdy(position);
    let detail=1.0-smoothstep(0.063,0.31,grad);
    let plane=cross(dpdx(input.position),dpdy(input.position));
    let raw=plane*inverseSqrt(max(1e-20,dot(plane,plane)));
    let geom=select(raw,-raw,raw.y<0.0);
    let film=mix(tracer(s-0.5),vec4<f32>(0.0,0.0,0.0,-0.7),smoothstep(40.0,46.0,s.y));
    let fresh=clamp(film.x,0.0,1.0);
    let mud=select(0.0,clamp(film.y,0.0,1.0),(effects&4u)!=0u);
    let speed=min(length(film.zw),5.0);
    let sun=normalize(vec3<f32>(cos(angle),sin(angle),-0.115));
    let noon=smoothstep(-0.16,0.38,sun.y);
    let day=mix(vec3<f32>(0.07,0.12,0.23),vec3<f32>(1.0),noon);
    let dusk=1.0-smoothstep(0.05,0.47,abs(sun.y));
    let light=day*mix(vec3<f32>(1.0),vec3<f32>(0.36,0.43,0.54),storm);
    // Classify the side of the geometric plane once per triangle.
    // Comparing sampled height with the eye cuts a single tilted wave
    // into two materials along the middle of the screen.
    var under=select(eye.y<0.0,dot(geom,eye)<0.0,kind==0u && geom.y>0.0001);
    let lip=kind==4u;
    let info=pow(clamp(input.color.rgb,vec3<f32>(0.0),vec3<f32>(1.0)),vec3<f32>(1.0/2.2));
    if kind==7u {
        let k=clamp(i32(round(uv.y))*32+i32(round(uv.x)),0,143);
        let outside=outside_light(k,light);
        return PipelineSurface(vec4<f32>(outside.rgb,select(1.0,outside.a,(effects&8u)!=0u)),input.position);
    }
    if kind==5u {
        // The card lies just above an actual opaque face. Reject gaps
        // across stairs, moving blocks or an occupied water column.
        if abs(delta*eye.y)>0.046 || detail<=0.0 || sun.y<0.08 {discard;}
        let deep=input.color.a*8.0;
        let beam=refract(-sun,vec3<f32>(0.0,1.0,0.0),0.751);
        let lift=deep/max(0.4,-beam.y);
        let origin=point-beam*lift;
        let direct=smoothstep(0.41,0.97,sky_light_at(origin,sun));
        if direct<0.015 {discard;}
        let deposit=chemistry(origin.xz);
        let murk=0.21*deposit.x+0.42*deposit.y+0.98*deposit.z+0.86*mud;
        let clear=exp(-lift*(0.125+murk))*exp(-1.9*info.x);
        let energy=clamp(0.22+0.82*sqrt(speed)+storm*0.36,0.0,1.0);
        let ripple_axis=select(origin.xz,(floor(origin.xz*16.0)+0.5)/16.0,square);
        let wrinkle=micro(ripple_axis*0.75,t*0.71)*0.078*energy;
        let fold=focus_fold(ripple_axis+wrinkle,t,deep,energy,grad);
        let lit=fold*direct*sun.y*(1.0-storm)*clear*detail;
        if lit<0.014 {discard;}
        let spectrum=mix(vec3<f32>(1.0,0.91,0.68),vec3<f32>(0.50,0.92,1.0),1.0-exp(-deep*0.41));
        return PipelineSurface(vec4<f32>(spectrum,lit*select(0.52,0.71,realistic)),input.position);
    }
    let bytes=vec4<u32>(round(vec4<f32>(input.color.a,info)*255.0));
    let corners=vec4<f32>(bytes>>vec4<u32>(3u))/31.0;
    let a=fract(s);
    var air=mix(mix(corners.x,corners.w,a.x),mix(corners.y,corners.z,a.x),a.y);
    var sea=vec4<f32>(0.0,0.0,0.0,1.0);
    if offshore {
        sea=sea_sample(position,bytes);
        air=sea.y;
    }
    let foam=select(0.0,select(air,input.color.a,lip),(effects&1u)!=0u);
    // Keep the wave phases in the water's local coordinates. The long
    // irregular groups survive for a few blocks and break the repeating
    // diagonal of short wind waves. No phase changes the surface at rest.
    let moving=kind==0u && !square && (effects&32u)!=0u && detail>0.0;
    var wave_uv=s;
    if moving {
        let eddy=grain(0.37*s-vec2<f32>(0.071,0.046)*t)-0.5;
        let crosswind=grain(0.67*s.yx+vec2<f32>(0.127,-0.042)*t)-0.5;
        wave_uv=s+vec2<f32>(0.72*eddy-0.39*crosswind,0.54*eddy+0.48*crosswind);
    }
    let ripples=micro(wave_uv,t);
    var wind=vec2<f32>(0.0);
    var chop=storm;
    if cove[6905].z>0.5 {
        wind=gust(s);
        chop=smoothstep(0.0,10.0,length(wind));
    }
    let liquid=kind==0u || lip;
    var face=geom;
    var bank=vec2<f32>(0.0);
    var timber=vec4<f32>(0.0);
    var wash=vec4<f32>(0.0);
    var cresting=0.0;
    if offshore && !square && geom.y>0.45 {
        let swell=swell_normal(position,sea.w);
        face=mix(geom,swell.xyz,smoothstep(0.45,0.91,geom.y));
        let rise=smoothstep(0.08,0.70,point.y)*smoothstep(41.0,44.0,position.y);
        let cap=smoothstep(0.052,0.224,swell.w);
        cresting=cap*rise*sea.x;
    } else if kind==0u && !square && s.x>=0.0 && s.y>=0.0 && s.x<=32.0 && s.y<=40.0 {
        let soft=sheet_normal(s-0.5);
        // Keep vertical walls, curls and perched curtains. A narrow wet
        // contact line also bends the reflected image in a sheltered pool.
        let free=smoothstep(0.45,0.91,geom.y)*(1.0-smoothstep(2.0,4.0,point.y));
        face=mix(geom,soft,free);
        if free*detail>0.04 {
            bank=rim_slope(point,free*detail);
        }
        // The steep dry well sits outside the smooth sheet. Include the
        // whole wet rim even where the mesh normal is nearly horizontal.
        if timber_count()>0u {
            let air_eye=cove[4].w==0.0;
            let lit=timber_line(point,film.zw,t,select(0.0,1.0,(effects&32u)!=0u),air_eye);
            // The mesh follows the cutout on a 1/6-block grid. Keep
            // its depth but shade the shoulder with the continuous rail
            // slope from timber_line. Individual triangles must not switch
            // between the underwater ceiling and sky against a dry seat.
            let shoulder=smoothstep(0.012,0.18,lit.z+length(lit.xy));
            face=mix(face,soft,shoulder);
            if air_eye && shoulder>0.0 {
                under=false;
            }
            // Only the high frequencies disappear with distance. The
            // water mask and shadow need to survive at glancing angles.
            timber=lit*vec4<f32>(detail,detail,1.0,detail);
        }
        if !under && cove[2].w>0.5 && detail>0.0 {
            wash=blade_wash(point,film.zw,ripples.x)*detail;
        }
    }
    let surface=liquid && !square && !under;
    let resolved=length(face.xz);
    let strain=smoothstep(0.016,0.38,resolved);
    let motion=smoothstep(0.002,0.091,speed+foam*0.92+chop*0.43+timber.w+wash.z);
    let forcing=max(cresting,max(strain,motion));
    let activity=smoothstep(0.001,0.085,speed+0.1*chop+foam);
    var perturb=select(0.0,(0.023+0.012*speed+0.050*chop)*detail*activity,(effects&32u)!=0u);
    var capillary=ripples;
    if surface {
        // Cross-slope compression makes a short, steep sunward face
        // above a broader trough. Use the measured slope for both sides.
        let boost=0.43*strain*(1.0-smoothstep(0.49,0.87,resolved));
        face+=vec3<f32>(face.x*boost,0.0,face.z*boost);
        let scale=select(0.096,0.133,realistic)+0.028*sqrt(speed)+0.045*chop+0.039*strain;
        perturb=select(0.0,scale*detail*forcing,(effects&32u)!=0u);
    } else if moving {
        // The underside catches the same changing slopes in Snell's window.
        perturb=detail*forcing*(0.069+0.027*strain+0.033*chop);
    }
    if chop>0.0 && cove[6905].z>0.5 && perturb>0.0 {
        let axis=wind/max(0.01,length(wind));
        let phase=dot(axis,s)*18.2-t*5.74+0.86*ripples.y;
        let train=sin(phase)+0.42*sin(1.43*phase+0.74*ripples.x+0.46*t);
        capillary=mix(capillary,axis*train+0.22*ripples,0.71*chop);
    }
    let drift=film.zw/(1.0+speed);
    let fine=1.0-smoothstep(0.012,0.054,grad);
    if (surface || moving) && perturb>0.0 {
        // Two moving scales break distant sky bands into glancing strips.
        // Warp the short trains by the long train and the local current.
        // Both disappear at rest, the finer one before it aliases.
        // A continuous angular field steers short waves toward the
        // local flow. Vary the spacing between packets as they run over
        // the longer wave. Keep the third band out of unresolved pixels.
        let swell=wave_uv-s;
        let curl=vec2<f32>(swell.y,-swell.x);
        let roll=dot(wave_uv,vec2<f32>(1.42,-2.16))-1.63*t+0.78*ripples.y;
        let strength_group=smoothstep(-0.78,0.88,sin(roll*0.72+0.8*ripples.x)+swell.y);
        let run=dot(wave_uv,vec2<f32>(-3.73,4.89))+2.78*t+1.18*sin(roll);
        let fold=sin(run)+0.37*sin(2.0*run+0.68*ripples.x);
        let streak=dot(wave_uv+0.71*curl,vec2<f32>(-3.04,10.92))+4.04*t+1.18*sin(run);
        let ribbons=sin(streak+1.4*ripples.x)+0.38*sin(1.88*streak-ripples.y);
        capillary+=(vec2<f32>(-0.62,0.78)+0.53*swell)*fold*0.46+drift*sin(roll);
        capillary+=(vec2<f32>(-0.26,0.96)+0.77*curl)*ribbons*select(0.48,0.71,realistic)*(0.36+strength_group*0.89);
        let packet_detail=1.0-smoothstep(0.043,0.12,grad);
        if packet_detail>0.0 {
            let q=s+swell*0.38+curl*0.22-drift*0.092*sin(roll)+0.045*ripples;
            let short=ripple_packets(q,t,footprint_x,footprint_y);
            capillary+=short*select(1.06,1.28,realistic)*packet_detail*(1.15-0.33*strength_group);
        }
    }
    let wet_edge=bank+timber.xy+select(vec2<f32>(0.0),wash.xy,(effects&32u)!=0u);
    let edge_line=clamp(1.75*length(bank)+0.37*timber.z+0.23*wash.z,0.0,1.0);
    let turn=wet_edge+capillary*perturb;
    let normal=normalize(face+vec3<f32>(turn.x,0.0,turn.y));
    let ray=reflect(-eye,normal);
    let cosine=clamp(abs(dot(eye,normal)),0.0,1.0);
    let glitter=max(0.0,dot(ray,sun));
    let glint=pow(glitter,mix(640.0,103.0,min(1.0,storm+0.11*speed)))*(1.0-storm);
    let moon=pow(max(0.0,dot(ray,-sun)),158.0)*(1.0-noon);
    let horizon=1.0-smoothstep(0.0,0.56,ray.y);
    let dome=mix(vec3<f32>(0.077,0.267,0.61),vec3<f32>(0.49,0.71,0.94),horizon);
    let cloud_uv=(point.xz+ray.xz*(92.0/max(0.07,ray.y))-vec2<f32>(t*0.5,0.0))/12.0;
    let clouds=grain(mix(cloud_uv,floor(cloud_uv)+0.5,select(0.13,1.0,square))*0.38);
    let sky=mix(mix(dome,vec3<f32>(0.91,0.95,1.0),smoothstep(0.53,0.62,clouds)*0.44)*light,
            vec3<f32>(1.0,0.47,0.15),dusk*pow(glitter,2.3));
    let shine=sky+vec3<f32>(1.0,0.91,0.74)*glint*2.3*noon+vec3<f32>(0.5,0.71,1.0)*moon;
    var mirror=shine;
    if !under && span<126.0 {
        mirror=environment(point+normal*0.05,ray,light,shine,t);
    }
    if surface {
        // Below the local horizon a reflected ray runs into another
        // face of the swell. Give it water radiance instead of bright sky.
        let exposed=smoothstep(-0.085,0.115,ray.y+0.027*dot(face.xz,eye.xz));
        let back=mix(vec3<f32>(0.009,0.095,0.135),vec3<f32>(0.017,0.19,0.18),fresh);
        mirror=mix(back*light,mirror,exposed);
    }
    let fresnel=clamp(refl*(0.021+0.979*pow(1.0-cosine,5.0)),0.0,1.0);
    if kind==3u {
        let wet=input.color.a;
        let packed=select(bytes.z,bytes.w,a.y>=0.5);
        let count=f32((packed>>select(0u,4u,a.x>=0.5))&15u);
        let grainline=grain(floor(s*2.0)*0.727);
        let offset=vec2<f32>(0.32+0.36*grainline,0.36+0.25*grain(s.yx));
        let bead=(fract(s*2.0)-offset)/(0.075+0.057*sqrt(count));
        let r=dot(bead,bead);
        if count>0.5 && r<1.0 && detail>0.05 {
            let curve=normalize(vec3<f32>(bead.x,sqrt(max(0.0,1.0-r)),bead.y));
            let raylet=reflect(-eye,curve);
            let rim=pow(r,3.0);
            let white=pow(max(0.0,dot(raylet,sun)),32.0);
            let reflection=mix(mirror,sky,clamp(raylet.y+0.3,0.0,1.0));
            return PipelineSurface(vec4<f32>(reflection*(0.8+0.51*rim)+1.35*white*light,0.61+0.31*rim),input.position);
        }
        if wet<grain(s*5.8)*0.3 {discard;}
        let hold=select(0.50,0.13,abs(info.x-0.6)<0.09);
        return PipelineSurface(vec4<f32>(mix(vec3<f32>(0.009,0.016,0.018),mirror,0.09+0.72*fresnel),wet*hold),input.position);
    }
    if kind==6u {
        let q=s+0.13*grain(2.3*s);
        let crystals=grain(q*1.91)*0.66+0.34*grain(q*7.6);
        let ice=smoothstep(0.47,0.75,crystals+0.86*input.color.a-0.42);
        if ice<0.025 {discard;}
        let line=1.0-smoothstep(0.002,0.035,abs(grain(q*4.27)-0.5));
        let pearl=vec3<f32>(0.34,0.65,0.78)+0.23*line*detail;
        return PipelineSurface(vec4<f32>(mix(pearl*light,mirror,0.1+fresnel*0.66),ice*(0.58+input.color.a*0.25)),input.position);
    }
    let thickness=select(path,min(0.61,path),lip);
    let biome=cove[1].xyz*cove[1].xyz;
    let light_through=sky_light_at(point,sun);
    let bed=riverbed(point.xz);
    let bent=refract(-eye,normal,0.751);
    // A grazing view can see a far wall through a very thin pool.
    // Bound that ray by the bed along the transmitted direction. Use
    // the camera depth when the survey missed, or the ray hits a step.
    var travel=thickness;
    if surface && !lip && bed.x> -32.0 && bed.x<point.y && bent.y< -0.08 {
        travel=min(thickness,(point.y-bed.x)/(-bent.y));
    }
    let depth=travel/clarity;
    let warm=vec3<f32>(1.0,0.44,0.12)*bed.w*bed.w;
    let sunlit=clamp(dot(normal,sun),0.0,1.0)*light_through;
    let tint=mix(vec3<f32>(0.014,0.29,0.27),vec3<f32>(0.066,0.46,0.42),fresh);
    let coast=mix(tint,biome,select(0.18,0.05,realistic));
    let blue=mix(coast,vec3<f32>(0.003,0.025,0.076),1.0-exp(-depth*0.22));
    let material=chemistry(s);
    let algal=material.x;
    let tannin=material.y;
    let effluent=material.z;
    let spring=material.w*fresh;
    let mineral=mix(blue,vec3<f32>(0.058,0.49,0.54),spring*0.35);
    let stained=mix(mineral,vec3<f32>(0.17,0.111,0.026),tannin*0.81);
    let bloom=mix(stained,vec3<f32>(0.106,0.29,0.052),algal*0.95);
    let cloudy=mix(bloom,vec3<f32>(0.081,0.092,0.068),effluent*0.89);
    let silty=mix(cloudy,vec3<f32>(0.24,0.16,0.063),mud*0.91);
    let extinction=algal*vec3<f32>(0.54,0.18,0.84)+tannin*vec3<f32>(0.08,0.21,0.51)+0.96*effluent;
    let absorption=vec3<f32>(0.36,0.12,0.067)+mud*vec3<f32>(0.12,0.36,0.52)+extinction;
    let transmittance=exp(-depth*absorption);
    let scattering=1.0-dot(transmittance,vec3<f32>(0.28,0.53,0.19));
    let spot=point.xz+bent.xz*min(5.0,travel);
    let ground=riverbed(spot);
    let bed_light=rgb(ground.y)*transmittance;
    let glow=select(0.0,0.54*sunlit+0.15,lip);
    let lit=silty*(0.52+0.54*sunlit)+vec3<f32>(0.027,0.47,0.43)*glow;
    let transmitted=((lit+0.24*bed_light)*light+warm*0.61)*cove[2].xyz;
    var col=mix(transmitted,mirror,fresnel);
    var opacity=clamp(0.14+0.85*scattering+0.89*fresnel+0.24*glow+0.28*glint+0.17*(1.0-light_through),0.14,0.999);
    // Let a wave show two distinct sides even in a roofed channel.
    // A steep backlit face carries transmitted blue-green light. The
    // neighbouring face sees the dark floor, or a strip of reflected sky.
    if surface {
        let airy=(effects&8u)!=0u;
        // The broad face carries light through a wave. The much smaller
        // ripples bend the reflected image without carving dark holes in it.
        let toward=dot(mix(face.xz,normal.xz,0.26),eye.xz);
        let exposure=smoothstep(-0.24,0.31,toward);
        let slope=length(normal.xz);
        let lifted=smoothstep(0.035,0.41,point.y)*(1.0-smoothstep(1.2,2.35,point.y));
        let shoulder=max(glow,strain*(0.15+0.85*lifted));
        let clear_water=(1.0-mud*0.91)*(1.0-effluent*0.88)*(1.0-algal*0.63)*(1.0-tannin*0.69);
        let face_light=smoothstep(0.056,0.45,mix(resolved,slope,0.24));
        let peak=lifted*max(strain,0.46*motion);
        let swell=clamp(0.96*shoulder+0.38*face_light*forcing+0.22*peak,0.0,1.0);
        let caul=light_through*(0.30+0.70*noon)*(1.0-0.44*storm);
        let blue_light=vec3<f32>(0.034,0.62,0.46)*clear_water*caul;
        let crest_light=smoothstep(-0.25,0.75,dot(-eye.xz,sun.xz));
        let spill=0.26+exposure*(0.61+0.40*crest_light);
        let scatter_light=blue_light*(swell*spill+0.38*peak*exposure);
        let near_rock=smoothstep(0.025,0.77,travel);
        let shade=(1.0-exposure)*(1.0-0.53*lifted);
        let trough=smoothstep(0.12,0.72,0.23+0.74*shade-0.41*point.y);
        let hollow=1.0-(0.09+select(0.54,0.70,realistic)*trough)*forcing*near_rock;
        let tint_path=vec3<f32>(1.0)-transmittance;
        let chroma=mix(vec3<f32>(1.0),tint_path/max(scattering,0.035),select(0.14,0.28,realistic));
        let dark=select(vec3<f32>(0.12,0.40,0.70),vec3<f32>(0.056,0.25,0.65),realistic);
        let deep_tint=mix(vec3<f32>(1.0),dark,smoothstep(0.6,8.0,depth)*clear_water);
        let seen=select(0.0,1.0,ground.x> -32.0 && ground.x<point.y);
        let floor_light=bed_light*seen*(0.12+0.27*ground.z)*light_through;
        let body=hollow*(lit*chroma*deep_tint+floor_light)+scatter_light;
        let through=(body*light+warm*0.61)*cove[2].xyz;
        let fog=clamp(0.086+select(1.05,1.24,realistic)*scattering+0.33*glow
                    +0.16*(1.0-light_through)+0.14*swell+0.18*trough*forcing,0.06,1.0);
        let scatter=select(1.0,fog,airy);
        // Mask reflection on the lee side of a steep facet. Widen the
        // sun path over disturbed water but keep its brightest core narrow.
        let facing=smoothstep(-0.06,0.16,dot(eye,normal));
        let reflected=mix(0.18,1.0,facing)*fresnel;
        let sky_band=exp(-abs(ray.y-0.105)*11.0)*smoothstep(-0.08,0.06,ray.y);
        let ridge=sky_band*(0.42+0.58*exposure)*forcing*fine;
        let chisel=smoothstep(0.058,0.31,slope)*smoothstep(0.034,0.155,ray.y)*forcing;
        let curl=chisel*(1.0-smoothstep(0.14,0.41,ray.y));
        let sheen=clamp(edge_line*0.18+ridge*0.125+glint*light_through*noon*0.51
                        +curl*select(0.079,0.14,realistic),0.0,0.82)*refl;
        let silver=clamp(reflected+sheen*(1.0-reflected),0.0,1.0);
        let skim=mix(mirror,sky,max(0.26*edge_line,0.25*ridge)*light_through);
        let flash=vec3<f32>(1.0,0.84,0.54)*noon*light_through*glint*(1.3+3.6*glint);
        // The engine uses straight alpha. Do not dim a reflection twice
        // when the player can still see the bottom.
        opacity=mix(scatter,1.0,silver);
        col=mix(through,skim+flash,silver/opacity);
        if timber.z>0.0 {
            // The overhanging rail cuts light to the water underneath.
            // Keep a thin brighter band where the film turns up the wood.
            let line=timber.z;
            let lip_light=smoothstep(0.29,0.83,0.47+0.29*ripples.y+0.42*timber.w);
            let fillet=smoothstep(0.60,0.75,line)*(1.0-smoothstep(0.75,0.83,line));
            let dark_wood=vec3<f32>(0.047,0.026,0.013)*light+warm*0.15;
            col=mix(col,dark_wood,0.72*line);
            col+=mix(vec3<f32>(0.66,0.94,0.98)*light,sky,0.41)*fillet*refl*(0.043+0.28*lip_light);
            opacity=mix(opacity,0.93,line);
        }
    }
    var return_path=0.0;
    var interface_scatter=vec3<f32>(0.0);
    if under {
        // Snell's window. Outside the critical angle the underside reflects
        // the submerged bank. Inside it the real world behind the free
        // surface stays visible. Both paths inherit the water's attenuation.
        let cos2=cosine*cosine;
        let out2=1.0-(1.0-cos2)*1.77556;
        let critical=smoothstep(-0.06,0.085,out2);
        let out_cos=sqrt(max(0.001,out2));
        let rs=(cosine-0.7505*out_cos)/(cosine+0.7505*out_cos);
        let rp=(out_cos-0.7505*cosine)/(out_cos+0.7505*cosine);
        let total=mix(1.0,0.5*(rs*rs+rp*rp),critical);
        // Clamp the search for a bed texel to our local field. The
        // reflected light still crosses the entire column. The outer
        // swell has its own surveyed floor beyond the local height map.
        var floor_depth=sea.z;
        if !offshore {
            floor_depth=water_depth(point);
        }
        let reflected_length=min(96.0,floor_depth/max(0.04,-ray.y));
        let distance_to_bed=min(16.0,reflected_length);
        return_path=reflected_length*total;
        let strike=point+ray*distance_to_bed;
        let bounce=submerged(strike.xz,point.y,coast);
        let fog=mix(coast,silty,0.33);
        let reflected=mix(fog,bounce,exp(-absorption*distance_to_bed*0.72));
        let wet_light=clamp(light_through*sun.y*(1.0-storm),0.0,1.0);
        let window=mix(vec3<f32>(0.06,0.39,0.46),vec3<f32>(0.46,0.91,0.96),wet_light);
        let through=exp(-min(span,22.0)*(absorption*0.37));
        let ceiling=mix(window,reflected,total);
        // A sunlit fold and its bubbles lie on the interface. Reflected
        // bed light travels the extra leg to the floor but this light
        // only traverses the path between the swimmer and that fold.
        if moving && wet_light>0.0 && cove[4].w>0.0 {
            let ridge=smoothstep(-0.06,0.44,dot(normal.xz,eye.xz));
            let curl=smoothstep(0.06,0.49,length(normal.xz));
            let band=forcing*detail*curl*(0.13+0.87*ridge);
            let scatter=(0.23+0.77*total)*wet_light*(0.31*band+0.15*foam);
            interface_scatter=vec3<f32>(0.14,0.79,0.68)*scatter*through;
        }
        col=mix(fog*0.66,ceiling,through)*light+glint*0.21;
        opacity=mix(0.19,0.98,total)+0.12*(1.0-total)*(1.0-through.y);
    }
    // The simulation supplies entrained air. A thin additional line of
    // bubbles can form at an immersed obstacle only with actual flow.
    // Stretch the voids along that flow and let threads tear in the eddies.
    var aeration=0.0;
    let spray=max(0.89*timber.w,0.92*wash.w);
    let collision=max(spray,edge_line*smoothstep(0.028,0.67,speed+0.46*foam)*0.51);
    // Vary the leading edge along the ridge. Leave troughs clear even
    // when the upper portion of a neighbouring wave is fully aerated.
    var breaking=0.0;
    if cresting>0.012 && (effects&1u)!=0u {
        let fray=grain(s*vec2<f32>(0.89,1.72)+vec2<f32>(0.08,0.5)*t);
        let lift=0.31*dot(face.xz,vec2<f32>(0.13,-1.0));
        breaking=cresting*smoothstep(0.10,0.82,fray+lift+0.21*ripples.y*detail);
    }
    let air_mass=select(foam,max(foam,max(breaking,collision)),surface && (effects&1u)!=0u);
    if air_mass>0.012 {
        let stream=film.zw*0.69+select(storm*vec2<f32>(0.08,0.047),wind*0.035,cove[6905].z>0.5);
        let bend=0.072*ripples+0.042*capillary*detail;
        let q=s+bend;
        let offset=t*0.78+0.17*grain(s*0.44);
        let a0=fract(offset);
        let a1=fract(offset+0.5);
        let w=abs(a0*2.0-1.0);
        let p0=q-stream*a0;
        let p1=q-stream*a1;
        // Compress only the advected displacement. Scaling the whole
        // position by a varying velocity would make the pattern swim.
        let jitter=vec2<f32>(0.18,-0.24)*grain(q*2.21)+drift*0.25*sin(3.14*q.x+q.y);
        let lace=mix(grain(3.04*p0+jitter),grain(3.04*p1+jitter),w);
        let bead=mix(grain(p0*15.4+lace*1.47),grain(p1*15.4+lace*1.47),w);
        let patches=0.73*lace+0.27*mix(0.5,bead,fine);
        let vein=1.0-smoothstep(0.006,0.042+0.047*air_mass,abs(patches-0.54));
        var rim=vein;
        if surface && fine>0.0 && air_mass>0.054 {
            let size=select(4.0,5.3,realistic);
            let width=0.064+air_mass*0.083;
            let shift=(0.74*lace+0.16*bead)*vec2<f32>(1.0,-0.64);
            let pores=mix(foam_rims(p0*size+shift,width),foam_rims(p1*size+shift,width),w);
            let islands=smoothstep(0.22,0.66,lace+air_mass*0.37);
            rim=mix(vein,max(vein*(0.44+bead*0.44),pores*islands),fine);
        }
        let thin=0.78*rim+0.20*smoothstep(0.67,0.89,bead)*fine;
        let dense=smoothstep(0.66,0.96,patches+0.31*air_mass+0.17*vein);
        let holes=smoothstep(0.09,0.39,bead);
        let lather=max(thin,dense*mix(1.0,holes,fine))*smoothstep(0.012,0.39,air_mass);
        aeration=clamp(0.079*air_mass+0.93*lather,0.0,1.0);
        let shadow=0.43+0.53*light_through;
        let ice_blue=vec3<f32>(0.56,0.79,0.87);
        let cream=vec3<f32>(1.0,0.985,0.90);
        let froth=mix(ice_blue,cream,clamp(0.46*rim+0.57*sunlit+0.19*(bead-0.5),0.0,1.0));
        col=mix(col*(1.0-0.19*lather),light*froth*shadow,aeration);
    }
    if square && detail>0.0 {
        let energy=select(0.0,activity,perturb>0.0);
        let exposure=light*(0.36+0.64*light_through);
        col=block_paint(col,exposure,ripples,energy,aeration,detail);
    }
    if offshore {
        // Depth and material come from the live offshore survey. A wet
        // crest can scatter light even near the end of the survey.
        let section=sea_section(sea.z,cove[1].xyz,light);
        let deep=smoothstep(47.0,68.0,position.y);
        let movement=max(cresting,smoothstep(0.032,0.26,resolved));
        let moving=sea.x*(1.0-deep*(0.61-0.43*movement));
        let white=clamp(aeration+0.82*glint*sea.x*noon,0.0,1.0);
        let weight=mix(moving,1.0,white);
        let tint=mix(section.rgb,col,weight);
        col=tint;
        opacity=mix(section.a,opacity,weight);
    } else if kind==0u && !under && (s.y>34.25 || s.x<5.75 || s.x>26.25 || s.y<5.75) {
        // Keep the aerated rim. A wave reaching the boundary should
        // still show the foam that arrived with it.
        let edge=adjacent(s,point.y,light,vec4<f32>(col,opacity),aeration);
        col=edge.rgb;
        opacity=edge.a;
    }
    if sun.y<0.08 && kind==0u && detail>0.0 && !offshore {
        let flash=plankton(s)*(1.0-smoothstep(-0.34,0.08,sun.y))*(1.0-aeration*0.83);
        if flash>0.003 {
            let age=fract(t*0.74);
            let off=s*10.7;
            let shape=mix(grain(off-film.zw*age*3.7),grain(off-film.zw*(age-1.0)*3.7),age);
            let dots=smoothstep(0.61,0.96,shape);
            let strength=flash*(0.36+1.21*dots)*detail;
            col+=vec3<f32>(0.018,0.74,1.23)*strength;
            opacity=mix(opacity,1.0,clamp(1.4*strength,0.0,0.75));
        }
    }
    if under && kind==0u {
        // The water between the camera and a distant crest is the same
        // medium seen against the bed. Fade the underside into that fog.
        // In the near field preserve the window and the reflected floor.
        let medium=cove[4];
        if medium.w>0.0 {
            // Include the reflected leg at grazing angles. Inside the
            // window only the small Fresnel fraction travels that leg.
            let distance=max(0.0,span-1.0)+return_path;
            let path=distance*medium.w;
            let veil=1.0-exp(-distance*absorption*0.26-vec3<f32>(path*path*3.0));
            let near_path=span*medium.w;
            col=mix(col,medium.rgb,veil)+interface_scatter*exp(-3.0*near_path*near_path);
            opacity=mix(opacity,1.0,veil.y);
        }
    }
    let clear=select(1.0,opacity,(effects&8u)!=0u);
    return PipelineSurface(vec4<f32>(col,mix(clear,1.0,aeration)),input.position);
}
