// Native port of Moan-Vox identities.js and head.js. Coordinates are in head.json units.
struct Scene {
    shape: vec4f, // breadth, length, mandibular flare, bridge
    detail: vec4f, // brow, chin, tilt, cheek
    tint: vec4f, // hair tint, nasal velum
    rotation: vec4f, // sin/cos yaw, sin/cos pitch
    projection: vec4f, // inverse half-width/height, pan
    center: vec4f, // y/z offsets, jaw displacement, protrusion
    pose: vec4f, // lip closure, rounding, tongue front, tongue height
};
@group(0) @binding(0) var<uniform> s: Scene;

fn sq(x:f32)->f32{return x*x;}
fn sat(x:f32)->f32{return clamp(x,0.,1.);}
fn sculpt(point:vec3f)->vec3f {
    var p=point;
    let front=smoothstep(.78,1.42,p.z);
    let jaw=exp(-sq((p.y-6.41)/.36))*smoothstep(.45,1.04,p.z);
    let bridge=exp(-sq(p.x/.118)-sq((p.y-7.07)/.27));
    let brow=exp(-sq((p.y-7.458)/.116)-sq(sq(p.x/.54)));
    let chin=exp(-sq((p.y-6.238)/.177));
    let orbit=exp(-sq((p.y-7.27)/.235))*front;
    p.y+=s.detail.z*orbit*clamp((abs(p.x)-.315)*3.4,-1.,1.);
    let cheek=exp(-sq((p.y-6.97)/.22))*smoothstep(.13,.51,abs(p.x))*front;
    p.x*=1.+s.detail.w*cheek;
    p.z+=s.detail.w*cheek;
    p.x*=s.shape.x+s.shape.z*(jaw*smoothstep(.23,.46,abs(p.x))+.49*(1.-smoothstep(5.97,6.42,p.y)));
    p.y-=s.detail.x*smoothstep(1.2,1.39,p.z)*exp(-sq((p.y-7.35)/.255))*(p.y-7.26)*3.;
    p.y=7.25+(p.y-7.25)*s.shape.y-s.detail.x*brow*.64*front;
    p.z+=front*(s.shape.w*bridge+s.detail.x*brow+s.detail.y*chin);
    return p;
}
fn rotate(p:vec3f)->vec3f {
    let r=s.rotation;
    let z=p.z*r.y-p.x*r.x;
    return vec3f(p.x*r.y+p.z*r.x,p.y*r.w-z*r.z,p.y*r.z+z*r.w);
}
struct Vertex {
    @builtin(position) clip:vec4f,
    @location(0) n:vec3f,
    @location(1) p:vec3f,
    @location(2) grid:vec2f,
    @location(3) color:vec3f,
    @location(4) density:vec2f,
    @location(5) @interpolate(flat) kind:i32,
}
@vertex fn vs(@location(0) pos:vec4i,@location(1) normal:vec4f,@location(2) uv:vec2f,
    @location(3) color:vec4f,@location(4) a:vec4i,@location(5) b:vec4i,
    @location(6) c:vec4i,@location(7) d:vec4i,@location(8) e:vec4i)->Vertex {
    var p=vec3f(pos.xyz)*(4./32767.)+vec3f(0,7,0);
    if(pos.w==7 && p.z>=.55 && p.y<=6.85){
        let lips=exp(-sq(sq(p.x/.305))-sq((p.y-6.62)/.133))*sat((p.z-1.22)*4.);
        let jaw=sat((6.635-p.y)*25.)*sat((p.z-.55)*1.25)*s.center.z;
        p.x*=1.-.35*s.pose.y*lips;
        p.y-=jaw;
        p.z+=lips*s.center.w-.16*jaw;
    }else{
        p+=(vec3f(a.xyz)*(s.pose.x-.55*s.pose.y-s.tint.w)+vec3f(b.xyz)*s.pose.y
            +vec3f(c.xyz)*s.pose.z+vec3f(d.xyz)*s.pose.w+vec3f(e.xyz)*s.tint.w)/508.;
    }
    let q=rotate(sculpt(p)+vec3f(0,s.center.xy));
    let clip=vec4f((q.xy+s.projection.zw)*s.projection.xy,.5-q.z*.08,1.);
    return Vertex(clip,rotate(normal.xyz),p,uv,color.rgb,vec2f(f32(a.w),f32(b.w)),pos.w);
}
@fragment fn fs(i:Vertex)->@location(0) vec4f {
    let skin=i.kind==7;
    let g=i.grid;
    let p=i.p;
    let v=g*i.density;
    let d=max(fwidth(v),vec2f(.0001));
    var line=(1.-smoothstep(vec2f(0),vec2f(1.15),abs(fract(v+.5)-.5)/d))*(1.-smoothstep(vec2f(.16),vec2f(.65),d));
    if(skin){
        line=pow(line*(1.-smoothstep(vec2f(.1),vec2f(.49),g)),vec2f(1.55));
    }
    let wire=max(line.x,line.y);
    let n=normalize(i.n);
    let rim=pow(sat(1.-abs(n.z)),select(2.4,2.2,skin));
    let light=max(0.,dot(n,normalize(vec3f(.35,.8,.45))));
    let col=i.color;
    let uv=select(g.yx,g,i.density.y==62.);
    let t=uv.y;
    let flow=uv.x+.05*sin(5.*t+3.*uv.x)*sin(3.14159*uv.x)+.015*sin(8.*t+9.*uv.x)+.009*cos(17.*uv.x-5.*t);
    let df=fwidth(flow);
    switch i.kind {
        case 1:{
            let fibers=.5+.5*sin(flow*1040.+1.8*sin(flow*294.))*(1.-smoothstep(1.,4.,df*1040.));
            let locks=.5+.5*cos(flow*64.+.7*sin(flow*23.));
            let glint=pow(max(0.,dot(n*sign(n.z),normalize(vec3f(-.32,.82,.56)))),7.);
            let edge=exp(-g.y*150.)+exp(-g.x*145.);
            let intensity=.034+.086*locks+.105*fibers+.032*wire+(.16+.21*locks)*glint+.55*rim+.8*edge;
            return vec4f(s.tint.rgb*intensity+vec3f(.11,.16,.22)*(glint+rim+edge),1.);
        }
        case 2:{return vec4f(col*(.55+.39*light+.4*rim+.13*wire),.94);}
        case 3:{
            let r=length((g-vec2f(.5,.51))*vec2f(1.95,1.));
            let iris=.75*smoothstep(.21,.36,r)+.6*smoothstep(.46,.5,r)-.62*smoothstep(.39,.45,r);
            let shine=1.-smoothstep(.02,.083,length((g-vec2f(.418,.722))*vec2f(1.95,1.)));
            return vec4f(col*(.21+.77*iris)+vec3f(.66,.85,1.)*shine,.99);
        }
        case 4:{return vec4f(col*(.6+.4*light+.37*wire+.51*rim),(.16+.44*rim+.14*wire)*(1.-.92*smoothstep(6.08,6.27,p.y)*smoothstep(.46,.58,p.z)));}
        case 5:{return vec4f(col*(.46+.38*light+.14*wire+.34*rim),.018+.37*pow(smoothstep(1.1,1.5,p.z),3.));}
        case 6:{return vec4f(mix(col,vec3f(.38,.97,.59),s.tint.w),(.018+.13*rim+.048*wire)*(1.+2.*s.tint.w));}
        case 7:{
            let fade=smoothstep(5.55,6.04,p.y);
            let feature=smoothstep(1.25,1.48,p.z)*smoothstep(6.76,7.,p.y);
            let a=(.016+wire*(.084+.11*light)+.98*rim+.088*light*light+feature*.042)*fade;
            let beard=smoothstep(.048,.07,s.detail.y)*smoothstep(.68,.98,p.z)*(1.-smoothstep(6.46,6.52,p.y-.18*abs(p.x)));
            let stubble=fract(sin(dot(floor(p*142.),vec3f(13.12,62.1,17.43)))*6734.7);
            return vec4f(col*(.44+.42*wire+.36*light+.5*rim)+vec3f(.16,.22,.23)*rim,a+beard*(.024+.13*stubble)*smoothstep(5.99,6.22,p.y));
        }
        default:{return vec4f(col*(.46+.53*light+.52*rim+.16*wire)+vec3f(.55,.38,.31)*(rim+.21*wire+.28*pow(light,6.)),.94);}
    }
}
