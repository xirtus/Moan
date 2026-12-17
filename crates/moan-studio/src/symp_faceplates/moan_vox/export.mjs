// Offline asset compiler. Arguments: Moan-Vox studio web directory and vox/src/vocal.rs.
import {readFileSync as read, writeFileSync as write, copyFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {gzipSync} from 'node:zlib';
const web = file => resolve(process.argv[2], file);
const load = file => import(pathToFileURL(web(file)));
const T = await load('vendor/three.js');
const {identity} = await load('identities.js');
const {sculpt} = await load('anatomy.js');
const {names} = JSON.parse(read(web('../connected/scores.json')));
const vocal = read(process.argv[3],'utf8');
const voiceNames = [...vocal.match(/pub const NAMES:[^=]+= \[([^\]]+)/)[1].matchAll(/"([^"]+)"/g)].map(x=>x[1]);
const voices = [...vocal.matchAll(/Self::\w+ => VoiceArchetypeSpec \{([^}]+)/g)].map(([,spec]) =>
  ['tract_cm','nasality','base_breath','base_rd','vib_depth_cents','vib_rate_hz'].map(key =>
  Number(spec.split(key+':')[1].split(',')[0])));
if(voices.length!==29 || voiceNames.length!==29) throw Error("Voice calibration changes");
const ids = Array.from({length:37},(_,i)=>identity(i));
const styles = [...new Set(ids.map(id=>id.hair))];
const banks = [0,2,9,5,1,3,4,6];
const models = ids.map(({shape,tilt=0,cheek=0,hair,light},i)=>{
  const v=i<8?banks[i]:i-8;
  const rgb=light?[light>>16,(light>>8)&255,light&255].map(c=>c/255):[.14,.45,.83];
  return {name:i<8?names[i]:voiceNames[v],hair:styles.indexOf(hair),shape:[...shape,tilt,cheek],rgb,voice:voices[v]};
});
write("models.json",JSON.stringify(models,null,1)+"\n");
copyFileSync(web('vendor/MakeHuman.txt'),'MakeHuman.txt');
const meshes=[];
const {hairStyle,articulate}=sculpt(T,(geometry,color,density,skin,kind)=>{
 const mesh=new T.Mesh(geometry,{uniforms:{nasal:{value:0}}});
 meshes.push({geometry,color,density,kind,mesh});
 return mesh;
});
// Sample the original procedural rig in six independent directions.
const rest=[.22,.28,.31,.31,.34,.36,.37,.34,.32,.31,.28,.27,.26,.26,.37,.46];
function pose(overrides){
 const {jaw,protrude,width}=articulate(Object.assign([...rest],overrides));
 for(const m of meshes.filter(m=>m.kind===0||m.kind>=4)){
  const p=m.geometry.attributes.position.array.map((x,i)=>x+m.mesh.position.getComponent(i%3));
  if(!m.base){m.base=p;m.deltas=[];m.norm=m.geometry.attributes.normal.array.slice();}
  else m.deltas.push(p.map((x,i)=>x-m.base[i]));
 }
 return [jaw,protrude,width];
}
pose({});
pose({15:.028});
pose({6:.11,7:.11,8:.11,15:.22,14:.37});
pose({2:.38,3:.46,4:.47,5:.43,6:.42,7:.44,8:.42,9:.32,10:.23,11:.14,12:.09,13:.15});
pose({5:.19,6:.15,7:.14,8:.14,9:.14,10:.14,11:.14,12:.14,13:.14});
pose({15:.019,14:.04});
const [points,faces]=JSON.parse(read(web('head.json')));
for(const p of points){
 const [x,y,z]=p;if(z<1.12) continue;
 p[2]+=.062*Math.exp(-(x*x/.012+(y-7.085)**2/.067));
 p[0]*=1-.049*Math.exp(-(((y-6.39)/.24)**2));
}
const base = new T.BufferGeometry();
base.setAttribute('position',new T.Float32BufferAttribute(points.flat(),3));
base.setIndex(faces.flatMap(([a,b,c,d])=>[a,b,c,a,c,d]));
base.computeVertexNormals();
const geo = new T.BufferGeometry();
const verts=faces.flat();
for(const key of ['position','normal']){
 const a=base.attributes[key].array;
 geo.setAttribute(key,new T.Float32BufferAttribute(verts.flatMap(i=>[a[3*i],a[3*i+1],a[3*i+2]]),3));
}
geo.setAttribute('uv',new T.Float32BufferAttribute(faces.flatMap(()=>[0,0,1,0,1,1,0,1]),2));
geo.setIndex(faces.flatMap((_,i)=>{const j=i*4;return [j,j+1,j+2,j,j+2,j+3]}));
const skin={geometry:geo,color:[.2,.54,.97],density:[1,1],kind:7};
// One indexed draw per render pass, with 40-byte packed GPU vertices.
const parts=[];
function part(group){
 let start=0;
 const count=group.reduce((n,g)=>n+g.geometry.attributes.position.count,0);
 const data=Buffer.alloc(count*40);
 const indices=[];
 const pack=(x,scale)=>Math.round(Math.min(1,Math.max(-1,x))*scale);
 for(const {geometry:g,kind,color,density,base,norm,deltas} of group){
  const {position,normal,uv}=g.attributes;
  for(let i=0;i<position.count;i++){
   const k=(start+i)*40;
   for(let j=0;j<3;j++){
    const t=i*3+j;
    const p=(base??position.array)[t]-(j===1?7:0);
    if(!Number.isFinite(p)||Math.abs(p)>4) throw Error("bad point "+p);
    data.writeInt16LE(pack(p/4,32767),k+2*j);
    data.writeInt8(pack((norm??normal.array)[t],127),k+8+j);
    data[k+16+j]=pack(color[j],255);
    for(let n=0;n<5;n++)data.writeInt8(pack((deltas?.[n][t]??0)*4,127),k+20+4*n+j);
   }
   data.writeInt16LE(kind,k+6);
   for(let j=0;j<2;j++){
    data.writeUInt16LE(pack(uv.array[2*i+j],65535),k+12+j*2);
    data[k+23+4*j]=density[j];
   }
  }
  for(const idx of g.index.array)indices.push(start+idx);
  start+=position.count;
 }
 const header=Buffer.alloc(8);
 header.writeUInt32LE(count);header.writeUInt32LE(indices.length,4);
 const bytes=gzipSync(Buffer.concat([header,data,Buffer.from(new Uint32Array(indices).buffer)]));
 const len=Buffer.alloc(4);len.writeUInt32LE(bytes.length);parts.push(len,bytes);
 console.log(count,indices.length/3,bytes.length);
}
part(meshes.filter(m=>m.kind===0));
part(meshes.filter(m=>m.kind>=4));
part([skin]);
part(meshes.filter(m=>m.kind===2||m.kind===3));
for(const style of styles){
 // hair.js curtain() references an unscoped style. Bind it to the active cut.
 globalThis.style=style;
 hairStyle(style,true);
 part(meshes.filter(m=>m.kind===1&&m.mesh.visible));
}
write('anatomy.bin',Buffer.concat(parts));
