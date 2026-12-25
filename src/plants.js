import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

// A small shared set of finishes distinguishes leaf fibre, fruit skin and sap.
const materials = {
  matte: new THREE.MeshStandardMaterial({ vertexColors: true, roughness: .78, metalness: .02 }),
  skin: new THREE.MeshStandardMaterial({ vertexColors: true, roughness: .52, metalness: .01 }),
  glass: new THREE.MeshStandardMaterial({ vertexColors: true, roughness: .2, metalness: .16 }),
  glow: new THREE.MeshStandardMaterial({ vertexColors: true, roughness: .35, emissive: 0x83bfc6, emissiveIntensity: .14 }),
};
const sphereGeometry = new THREE.SphereGeometry(1, 18, 12);
const lowSphereGeometry = new THREE.SphereGeometry(1, 10, 8);
const cylinderGeometry = new THREE.CylinderGeometry(1, 1, 1, 16);
const diamondGeometry = new THREE.OctahedronGeometry(1);
const scaleShape = new THREE.Shape();
scaleShape.moveTo(0,1);
scaleShape.lineTo(.98,0);
scaleShape.lineTo(0,-1);
scaleShape.lineTo(-.98,0);
scaleShape.closePath();
const scaleGeometry = new THREE.ExtrudeGeometry(scaleShape,{depth:.28,bevelEnabled:true,bevelThickness:.22,bevelSize:.10,bevelSegments:2,steps:1});
scaleGeometry.translate(0,0,-.16);
const ringGeometry = new THREE.TorusGeometry(1, .12, 8, 24);
const Y = new THREE.Vector3(0, 1, 0), Z = new THREE.Vector3(0, 0, 1);
const V = (x,y,z) => new THREE.Vector3(x,y,z);
const PI = Math.PI;
const color = c => new THREE.Color(c);

class Model {
  constructor(root = new THREE.Group()) {
    this.root = root;
    this.batches = {};
    this.motion = [];
  }
  add(g, c, position, size, rotation, material = 'matte') {
    const geometry = g.clone();
    if (!geometry.index) {
      const n = geometry.getAttribute('position').count;
      geometry.setIndex(Array.from({length:n},(_,i)=>i));
    }
    const m = new THREE.Matrix4();
    m.compose(position, rotation, size);
    geometry.applyMatrix4(m);
    const rgb = color(c);
    const count = geometry.getAttribute('position').count;
    const baked = geometry.getAttribute('color');
    const colors = new Float32Array(count * 3);
    for (let i = 0; i < count; i++) {
      colors[i*3] = rgb.r*(baked?baked.getX(i):1);
      colors[i*3+1] = rgb.g*(baked?baked.getY(i):1);
      colors[i*3+2] = rgb.b*(baked?baked.getZ(i):1);
    }
    geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3));
    (this.batches[material] ||= []).push(geometry);
  }
  finish() {
    for (const [name, parts] of Object.entries(this.batches)) {
      const merged = mergeGeometries(parts);
      const mesh = new THREE.Mesh(merged, materials[name]);
      mesh.castShadow = true;
      mesh.receiveShadow = true;
      this.root.add(mesh);
      for (const g of parts) g.dispose();
    }
    return this.root;
  }
}
const quat = (rx=0,ry=0,rz=0) => new THREE.Quaternion().setFromEuler(new THREE.Euler(rx,ry,rz));
function ball(m, x,y,z, sx,sy,sz, c, material='matte', rot=quat(), low=false) {
  m.add(low ? lowSphereGeometry : sphereGeometry,c,V(x,y,z),V(sx,sy,sz),rot,material);
}
function rod(m,a,b,r,c,material='matte',endRadius=r) {
  const start=V(...a), end=V(...b), direction=end.clone().sub(start);
  const g = endRadius===r ? cylinderGeometry : new THREE.CylinderGeometry(endRadius,r,1,16);
  const scale = endRadius===r ? V(r,direction.length(),r) : V(1,direction.length(),1);
  m.add(g,c,start.lerp(end,.5),scale,
    new THREE.Quaternion().setFromUnitVectors(Y,direction.normalize()),material);
  if (g!==cylinderGeometry) g.dispose();
}
function torus(m,x,y,z,r,c, material='matte', rot=quat(), sx=1,sy=1,sz=1) {
  m.add(ringGeometry,c,V(x,y,z),V(r*sx,r*sy,r*sz),rot,material);
}
function pipe(m, points,r,c,material='matte',closed=false) {
  const line = new THREE.CatmullRomCurve3(points.map(p=>V(...p)),closed);
  const g = new THREE.TubeGeometry(line, Math.max(6,points.length*4),r,7,closed);
  m.add(g,c,V(0,0,0),V(1,1,1),quat(),material);
  g.dispose();
}
// A fleshy leaf with a curved spine, tapered edge and volume. The same profile
// also forms petals, bracts and scales, with each surface given a different bend.
function leaf(m,a,b,width,c,curve=.15,thickness=.17,normal=[0,0,1],material='skin',vein=false,serration=0) {
  const start=V(...a), end=V(...b), axis=end.clone().sub(start), len=axis.length();
  if (len<.001) return;
  const y=axis.clone().normalize(), x=y.clone().cross(V(...normal)).normalize();
  if (x.lengthSq()<.001) x.copy(y).cross(V(1,0,0)).normalize();
  const z=x.clone().cross(y).normalize();
  const positions=[], indices=[];
  const n=serration?24:12, sides=10;
  for(let i=0;i<=n;i++) {
    const t=i/n, silhouette=Math.pow(Math.sin(PI*t),.8)*(.84+.35*(1-t))*(1-serration*.5*(1+Math.cos(t*PI*18)))+.006;
    for(let j=0;j<sides;j++) {
      const u=j/sides*2*PI;
      const point=start.clone().addScaledVector(y,t*len)
        .addScaledVector(x,Math.cos(u)*width*silhouette)
        .addScaledVector(z,Math.sin(u)*width*thickness*silhouette + Math.sin(PI*t)*curve*len);
      positions.push(point.x,point.y,point.z);
      if (i<n) {
        const a=i*sides+j, b=i*sides+(j+1)%sides, c=a+sides, d=b+sides;
        indices.push(a,c,b,b,c,d);
      }
    }
  }
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setIndex(indices); g.computeVertexNormals();
  g.setAttribute('uv',new THREE.Float32BufferAttribute(new Float32Array((n+1)*sides*2),2));
  m.add(g,c,V(0,0,0),V(1,1,1),quat(),material); g.dispose();
  if (vein) {
    const veinColor=color(c).lerp(color('#a6ec8c'),.26);
    const path=[];
    for(const t of [.12,.36,.69,.9]) {
      const p=start.clone().addScaledVector(y,t*len)
        .addScaledVector(z,Math.sin(PI*t)*(curve*len+width*thickness+.007));
      path.push(p.toArray());
    }
    pipe(m,path,Math.min(.011,width*.063),veinColor,'skin');
  }
}
function diamond(m,x,y,z,w,h,d,c,rx=0,ry=0) {
  m.add(diamondGeometry,c,V(x,y,z),V(w,h,d),quat(rx,ry,0),'skin');
}
const palettes = {
  abacaxi: {body:'#eeb239', leaf:'#348a3d', light:'#81d14e', dark:'#255834', trim:'#d35e35', eye:'#382b20'},
  pimenta: {body:'#ef3b36', leaf:'#7c2a36', light:'#ff8b49', dark:'#8d2222', trim:'#f2b64a', eye:'#542333', base:{leaf:'#559c46',light:'#81bd55',dark:'#3a6e42'}},
  bambu: {body:'#8bc64b', leaf:'#4f8c4a', light:'#c2e66d', dark:'#3c6536', trim:'#c58a4a', eye:'#2e4232'},
  melancia: {body:'#4d9d55', leaf:'#297247', light:'#90d75e', dark:'#28573f', trim:'#ed6260', eye:'#283b31'},
  lirio: {body:'#77bfd9', leaf:'#478b99', light:'#c9f6fa', dark:'#385b85', trim:'#8f83e8', eye:'#334662'},
  caju: {body:'#eea735', leaf:'#4e9947', light:'#ffcf5a', dark:'#945a32', trim:'#a96d42', eye:'#553c2e', base:{leaf:'#559d4d',light:'#91c65d',dark:'#3e7642'}},
  orquidea: {body:'#d849a2', leaf:'#674e86', light:'#ffbcf0', dark:'#783476', trim:'#67d8cb', eye:'#422b58', base:{leaf:'#529467',light:'#8ec58c',dark:'#3e7355'}},
  cacau: {body:'#945333', leaf:'#5c7c40', light:'#d38a4a', dark:'#513b2d', trim:'#c3a06a', eye:'#342822', base:{leaf:'#688e45',light:'#9eb965',dark:'#4d773d'}},
  hortela: {body:'#58bba1', leaf:'#358f71', light:'#b5f3b7', dark:'#337467', trim:'#dcf4d7', eye:'#254d48'},
  pitaya: {body:'#dc479c', leaf:'#468d57', light:'#ff98ce', dark:'#983576', trim:'#cdee80', eye:'#47274d', base:{leaf:'#428a58',light:'#89be65',dark:'#326a4a'}},
  cebola: {body:'#9771c6', leaf:'#52946b', light:'#d6aff6', dark:'#614581', trim:'#bde26f', eye:'#453453', base:{leaf:'#6eab71',light:'#a4cd89',dark:'#48794e'}},
  milho: {body:'#efbd3e', leaf:'#4b9c47', light:'#ffe884', dark:'#825f2d', trim:'#dd773d', eye:'#55452b', base:{leaf:'#5b9b43',light:'#9bc85c',dark:'#3c7539'}},
};


// Botanical bases are clusters of roots and flexible leaves rather than legs.
function growth(m,points,radii,c,material='skin',rib=0) {
  const line=new THREE.CatmullRomCurve3(points.map(p=>V(...p)));
  const segments=26, sides=18;
  const frames=line.computeFrenetFrames(segments,false);
  const positions=[],indices=[],uv=[];
  for(let i=0;i<=segments;i++) {
    const t=i/segments, p=line.getPointAt(t);
    const k=t*(radii.length-1), j=Math.min(radii.length-2,Math.floor(k));
    const r=THREE.MathUtils.lerp(radii[j],radii[j+1],k-j);
    for(let l=0;l<sides;l++) {
      const a=l/sides*2*PI, rr=r*(1+rib*Math.cos(a*5));
      const q=p.clone().addScaledVector(frames.normals[i],rr*Math.cos(a))
        .addScaledVector(frames.binormals[i],rr*Math.sin(a));
      positions.push(...q.toArray()); uv.push(l/sides,t);
      if(i<segments){ const a0=i*sides+l,b0=i*sides+(l+1)%sides; indices.push(a0,b0,a0+sides,b0,b0+sides,a0+sides); }
    }
  }
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  g.setIndex(indices);g.computeVertexNormals();
  m.add(g,c,V(0,0,0),V(1,1,1),quat(),material);g.dispose();
}
function stem(m,points,radii,p,details=true) {
  growth(m,points,radii,p.leaf,'skin',.07);
  if(details) {
    const lightPoints=points.map((pt,i)=>[pt[0]-.014,pt[1],pt[2]+radii[Math.min(i,radii.length-1)]*.74]);
    pipe(m,lightPoints,.012,p.light,'skin');
  }
}
function roots(m,p,rx=.47,rz=.39,n=7) {
  const green=p.base??p;
  for(let i=0;i<n;i++){
    const a=i*2*PI/n, x=Math.sin(a),z=Math.cos(a), w=rx*(.83+.22*Math.sin(i*7.3));
    growth(m,[[x*.075,.075,z*.065],[x*w*.46,.045,z*rz*.42],[x*w*.80,.024,z*rz*.83],[x*w,.012,z*rz]],
      [.037,.026,.012,.003],i%2?'#80734d':green.dark,'matte');
  }
  ball(m,0,.098,0,.255,.10,.235,green.dark,'skin');
}
function rosette(m,p,rx=.70,rz=.55,y=.15,n=8,tip=.38,serration=.15) {
  const green=p.base??p;
  for(let i=0;i<n;i++){
    const a=i*2*PI/n, x=Math.sin(a),z=Math.cos(a), k=.92+.13*Math.cos(i*2.3);
    const spread=rx*1.16, depth=rz*1.25;
    const width=Math.max(.183,spread*.29)+(i%2)*.027;
    leaf(m,[x*.063,Math.min(.25,y),z*.055],[x*spread*k,.048+.075*(i%3),z*depth*k],width,
      i%3===1?green.light:i%3===0?green.leaf:green.dark,.22+.08*(i%2),.26,[0,1,0],'skin',true,serration*.66);
  }
  // Smaller central leaves overlap the larger ground cover and hide exposed roots.
  for(let i=0;i<5;i++){
    const a=i*PI*2/5+.36,x=Math.sin(a),z=Math.cos(a);
    leaf(m,[x*.058,Math.min(.22,y),z*.042],[x*rx*.62,Math.min(.37,tip*.68),z*rz*.57],.135,
      i%2?green.light:green.leaf,.15,.25,[0,1,0],'skin',true,serration*.55);
  }
}
function flutter(m,pivot,build,amount=.05,frequency=1.7) {
  const pivotRoot=new THREE.Group(), branch=new Model();
  const child=branch.root;child.position.set(-pivot[0],-pivot[1],-pivot[2]);
  build(branch);branch.finish();pivotRoot.position.set(...pivot);pivotRoot.add(child);
  m.root.add(pivotRoot);
  m.motion.push({root:pivotRoot,amount,frequency,phase:m.motion.length*1.6});
}
function foliage(m,p,a,b,w=.13,serration=.12,c=p.light,normal=[0,0,1]){
  leaf(m,a,b,w,c,.17,.22,normal,'skin',true,serration);
  const start=V(...a), axis=V(...b).sub(start), len=axis.length();
  const y=axis.clone().normalize(), x=y.clone().cross(V(...normal)).normalize();
  if(x.lengthSq()<.001)x.copy(y).cross(V(1,0,0)).normalize();
  const z=x.clone().cross(y).normalize();
  // Draw vascular branches directly on the cambered leaf surface.
  const surface=(t,lateral)=>{
    const outline=Math.pow(Math.sin(PI*t),.8)*(.84+.35*(1-t))*(1-serration*.5*(1+Math.cos(t*PI*18)))+.006;
    const rise=Math.sin(PI*t)*.17*len+w*.22*outline*Math.sqrt(1-lateral*lateral)+.004;
    return start.clone().addScaledVector(y,t*len).addScaledVector(x,lateral*w*outline).addScaledVector(z,rise).toArray();
  };
  for(const t of [.34,.56]) for(const sign of [-1,1]){
    const vein=[surface(t,0),surface(t+.045,sign*.22),surface(t+.112,sign*.51),surface(t+.17,sign*.75)];
    pipe(m,vein,Math.min(.007,w*.057),color(c).lerp(color(p.base?.light??p.light),.40),'skin');
  }
}
function organicFace(m,p,y,z,spacing=.34,rx=.088,ry=.126,expression='warm',centerX=0,tilt=0,sclera=false) {
  const lids=new Model();
  for(const sign of [-1,1]){
    const x=centerX+sign*spacing*.5, yy=y+sign*tilt, angle=sign*(expression==='fierce'?.18:expression==='sleepy'?-.10:.03);
    const eyeR=expression==='sleepy'?ry*.72:ry;
    ball(m,x,yy,z-.019,rx*1.14,eyeR*1.09,.037,p.light,'skin',quat(0,sign*.14,angle));
    if(sclera) ball(m,x,yy,z+.013,rx*1.08,eyeR*1.04,.045,'#fff2c9','skin',quat(0,sign*.14,angle));
    ball(m,x-sign*(sclera?.014:0),yy,z+(sclera?.05:.01),rx*(sclera?.72:1),eyeR*(sclera?.78:1),.041,p.eye,'glass',quat(0,sign*.14,angle));
    ball(m,x-rx*.26,yy+eyeR*.36,z+(sclera?.088:.047),rx*.25,eyeR*.22,.010,'#fff8d6','glass',quat(0,0,-.19));
    ball(m,x+rx*.23,yy-eyeR*.25,z+(sclera?.089:.048),rx*.10,rx*.10,.007,'#94baa4','glass');
    ball(lids,x,0,z+(sclera?.070:.038),rx*1.04,eyeR*1.04,.044,p.body,'skin');
    pipe(lids,[[x-rx*.8,-eyeR*.19,z+.056],[x,-eyeR*.30,z+.083],[x+rx*.8,-eyeR*.19,z+.056]],.007,p.eye);
    if(expression==='fierce'){
      leaf(m,[x-sign*rx*.9,yy+eyeR*.62,z+.035],[x+sign*rx*1.26,yy+eyeR*1.05,z+.027],.031,p.dark,.04,.42);
    }
  }
  const lidRoot=lids.finish();
  lidRoot.position.y=y; lidRoot.visible=false; m.root.add(lidRoot);
  m.motion.push({lid:true,root:lidRoot,y,eyeH:ry});
}
function mouth(m,p,x,y,z,width=.12,shape='smile') {
  if(shape==='open'){
    ball(m,x,y,z,width*.78,width*.49,.029,p.eye,'skin');
    ball(m,x,y-width*.17,z+.022,width*.40,width*.16,.008,p.trim,'skin');
  }else if(shape==='fierce'){
    pipe(m,[[x-width,y+.024,z],[x-width*.4,y-.019,z+.018],[x+width*.3,y-.017,z+.021],[x+width,y+.013,z]],.017,p.dark,'skin');
  }else{
    pipe(m,[[x-width,y+.02,z],[x-width*.45,y-.022,z+.015],[x+width*.25,y-.027,z+.019],[x+width,y+.034,z]],.016,p.eye,'skin');
  }
}
function stripFruit(m,x,y,z,sx,sy,sz,c1,c2,ribs=10,ripple=.01) {
  const g=new THREE.SphereGeometry(1,56,32);
  const a=g.attributes.position, colors=[];
  const A=color(c1), B=color(c2);
  for(let i=0;i<a.count;i++){
    const vx=a.getX(i),vy=a.getY(i),vz=a.getZ(i),theta=Math.atan2(vx,vz);
    const groove=Math.cos(theta*ribs+Math.sin(vy*8)*.9+Math.sin(vy*17+theta*3)*.23);
    const k=THREE.MathUtils.smoothstep(groove,.03,.67);
    const rgb=A.clone().lerp(B,k);
    colors.push(rgb.r,rgb.g,rgb.b);
    const scale=1+ripple*groove*(1-vy*vy);
    a.setXYZ(i,vx*scale,vy,vz*scale);
  }
  g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));g.computeVertexNormals();
  m.add(g,'#ffffff',V(x,y,z),V(sx,sy,sz),quat(),'skin');g.dispose();
}
function seed(m,x,y,z,r,c,rotate=0) {
  ball(m,x,y,z,r*.55,r,r*.57,c,'skin',quat(0,rotate,rotate*.35),true);
}
function icy(m,x,y,z,r,c,rot=0){
  diamond(m,x,y,z,r*.68,r*1.2,r*.7,c,0,rot);
  diamond(m,x-r*.10,y+r*.17,z+r*.28,r*.23,r*.58,r*.41,'#d6f4ef',0,rot);
}
function popcorn(m,x,y,z,r){
  ball(m,x,y,z,r*.73,r*.83,r*.69,'#e9ac43','skin',quat(),true);
  for(let j=0;j<5;j++) {
    const a=j*PI*2/5;
    ball(m,x+Math.cos(a)*r*.48,y+.02+Math.sin(a)*r*.35,z+Math.sin(a)*r*.34,r*.62,r*.62,r*.58,
      j%2?'#fff0bb':'#fff9da','skin',quat(),true);
  }
}
// Pineapple scales are plump lozenges with a darker, fibrous eye at the lower edge.
function pineappleScales(m,cx,cy,cz,sx,sy,sz,skipFace=false,rows=8,count=14){
  ball(m,cx,cy,cz,sx,sy,sz,'#e4a239','skin');
  for(let row=0;row<rows;row++){
    const t=(row+.5)/rows, yy=(t-.5)*1.75, rr=Math.sqrt(Math.max(.12,1-yy*yy));
    for(let i=0;i<count;i++){
      const a=(i+.5*(row%2))/count*2*PI;
      if(skipFace&&Math.cos(a)>.74&&t>.35&&t<.80)continue;
      const x=cx+sx*.98*rr*Math.sin(a), y=cy+sy*yy,z=cz+sz*.98*rr*Math.cos(a);
      const w=sx*.32*rr+.014, h=sy*.19, d=sz*.17;
      const c=['#efb13a','#e7a039','#f9c64e','#e4a43d'][(row+i)%4];
      const normal=V(Math.sin(a)*rr,yy*.72,Math.cos(a)*rr).normalize();
      m.add(scaleGeometry,c,V(x,y,z),V(w,h,d),new THREE.Quaternion().setFromUnitVectors(Z,normal),'skin');
      ball(m,x+(x-cx)*.045,y-h*.45,z+(z-cz)*.095,w*.19,h*.13,d*.28,'#a96e2e','skin',quat(0,a,0),true);
    }
  }
}

function pineapple(m,p) {
  roots(m,p,.50,.43); rosette(m,p,.78,.64,.20,11,.39,.25);
  rosette(m,p,.62,.49,.30,9,.48,.29);
  // The two branches start inside the same node, even on the outside
  // of the curved stem. Short, folded bracts grow along the fork.
  const node=[-.042,.35,.008];
  stem(m,[[0,.083,0],[-.02,.216,-.015],node,[-.062,.50,.008],[-.04,.658,.014]],
    [.126,.173,.149,.139,.181],p);
  for(const s of [-1,1]){
    leaf(m,[s*.032-.03,.176,.099],[s*.235-.04,.466,.129],.078,'#509841',.12,.29,[0,0,1],'skin',true);
    leaf(m,[s*.031-.03,.237,-.095],[s*.224-.04,.523,-.148],.088,'#43863e',.15,.29,[0,0,-1],'skin',true);
  }
  leaf(m,[-.02,.182,.113],[-.078,.523,.188],.101,'#73b849',.127,.28,[0,0,1],'skin',true);
  pineappleScales(m,0,1.13,0,.48,.61,.40,true);
  organicFace(m,{...p,eye:'#432c20'},1.30,.411,.35,.121,.133,'fierce',0,0,true);
  const grin=new THREE.Shape();
  grin.moveTo(-.15,.025);grin.quadraticCurveTo(0,-.032,.15,.036);
  grin.quadraticCurveTo(.09,-.112,0,-.106);grin.quadraticCurveTo(-.10,-.10,-.15,.025);
  const grinGeo=new THREE.ShapeGeometry(grin,16);
  m.add(grinGeo,'#543a28',V(0,1.10,.434),V(1,1,1),quat(),'skin');grinGeo.dispose();
  pipe(m,[[-.105,1.108,.442],[-.044,1.091,.45],[.037,1.093,.45],[.10,1.12,.442]],.017,'#fff2cb','skin');
  ball(m,.014,1.028,.443,.052,.017,.009,'#e58b49','skin');
  flutter(m,[0,1.64,0],b=>{
    for(let i=0;i<10;i++){
      const a=i*2*PI/10,x=Math.sin(a),z=Math.cos(a);
      foliage(b,p,[x*.105,1.65,z*.085],[x*(.43+.11*Math.sin(i)),1.99+.16*Math.sin(i*2.1),z*.30],.112,.10,i%2?p.light:p.leaf,[x,.2,z]);
    }
    foliage(b,p,[0,1.65,.02],[-.12,2.27,.015],.125,.15,'#70b84a');
    foliage(b,p,[.03,1.69,.02],[.55,1.91,.11],.123,.16,p.dark);
  },.06,1.5);
  for(const side of [-1,1]) foliage(m,p,[side*.045,1.40,.446],[side*.30,1.52,.375],.050,.11,p.dark);
  // The two flowering seed buds grow from the lower crown and aim forward.
  for(const sign of [-1,1]){
    stem(m,[node,[sign*.17-.023,.353,.045],[sign*.37,.391,.095],[sign*.478,.47,.16],[sign*.57,.675,.28]],
      [.097,.093,.071,.064,.074],p);
    leaf(m,[sign*.24,.34,.12],[sign*.45,.496,.235],.052,'#67aa40',.095,.27,[0,-.4,1],'skin',true);
    pineappleScales(m,sign*.57,.70,.28,.17,.235,.17,false,4,9);
    leaf(m,[sign*.58,.91,.26],[sign*.72,1.11,.20],.07,p.light,.1,.27);
    for(let i=0;i<6;i++){
      const a=i*PI*2/6, x=Math.sin(a),y=Math.cos(a);
      leaf(m,[sign*.57+x*.059,.70+y*.059,.405],[sign*.57+x*.123,.70+y*.12,.505],.047,i%2?'#e64d36':'#f3843b',.13,.27,[x,y,0]);
    }
    ball(m,sign*.57,.70,.46,.060,.064,.024,'#7d542d','skin');
    seed(m,sign*.57,.70,.50,.040,'#efbf55',sign*.4);
  }
}
function chili(m,p) {
  roots(m,p,.46,.37);rosette(m,p,.65,.55,.17,6,.25,.12);
  stem(m,[[0,.16,-.05],[-.31,.60,-.11],[-.31,1.30,-.14],[-.12,1.87,-.10],[.25,1.83,-.04]],[.11,.076,.064,.06,.047],{...p,leaf:'#487e45',light:'#82b75c'});
  flutter(m,[-.26,1.2,-.11],b=>{
    foliage(b,p,[-.28,1.14,-.1],[-.69,1.64,-.05],.13,.18,'#62a34e');
    foliage(b,p,[-.22,1.49,-.1],[.00,2.05,-.02],.14,.14,'#3e9149');
    foliage(b,p,[-.30,.77,-.1],[-.71,.85,.11],.12,.15,'#7cae52');
  },.065,1.9);
  growth(m,[[.22,1.69,0],[.20,1.44,.04],[.22,1.08,.10],[.40,.80,.22],[.68,.75,.30],[.73,1.00,.31]],
    [.14,.325,.28,.18,.09,.006],p.body,'skin',.035);
  ball(m,.20,1.44,.02,.32,.32,.26,p.body,'skin');
  organicFace(m,p,1.45,.356,.278,.088,.113,'fierce',.20,.014);
  mouth(m,p,.205,1.25,.402,.102,'fierce');
  // Tips retain the warm orange hue of a ripened pepper and split into flame-like bracts.
  leaf(m,[.50,.78,.24],[.82,1.12,.29],.105,'#f8813c',-.04,.64);
  leaf(m,[.56,.80,.29],[.72,1.03,.42],.059,'#fbc457',.05,.34);
  for(let i=0;i<5;i++){
    const a=i*PI*2/5;
    leaf(m,[.20,1.72,.00],[.20+Math.sin(a)*.21,1.60,.18*Math.cos(a)],.07,'#477f44',.13,.26,[Math.sin(a),1,Math.cos(a)]);
  }
}
function bamboo(m,p) {
  roots(m,p,.61,.45,9);rosette(m,p,.71,.51,.13,8,.24,.06);
  const stalk=(x,z,height,bend,r,main)=>{
    const n=Math.round(height/.31), base=.17;
    for(let i=0;i<n;i++){
      const t=i/n, u=(i+1)/n, y0=base+(height-base)*t,y1=base+(height-base)*u;
      const a=[x+bend*t*t,y0,z],b=[x+bend*u*u,y1,z];
      rod(m,a,b,r*(1-t*.25),i%2===0?p.body:'#a7cc60','skin',r*(1-u*.25));
      ball(m,...a,r*(1-t*.25)*1.12,.034,r*(1-t*.25)*1.12,p.dark,'skin');
      ball(m,...a,r*(1-t*.25)*1.15,.017,r*(1-t*.25)*1.15,p.light,'skin');
    }
    ball(m,x+bend,height,z,r*.77,.04,r*.77,p.dark,'skin');
    if(main) {
      const yy=height-.43, xx=x+bend*.65;
      ball(m,xx,yy,z+r*.27,r*.97,.22,r*.81,p.body,'skin');
      organicFace(m,p,yy+.04,z+r*.96,.23,.065,.09,'sleepy',xx);
      mouth(m,p,xx,yy-.117,z+r*.985,.066);
    }
    flutter(m,[x+bend,height-.18,z],b=>{
      for(let j=0;j<5;j++){
        const a=j*PI*2/5;
        foliage(b,p,[x+bend,height-.12,z],[x+bend+.42*Math.sin(a),height+.12+.09*Math.cos(j),z+.30*Math.cos(a)],.09,.03,j%2?p.dark:p.light,[0,1,0]);
      }
    },.04,1.7);
  };
  stalk(-.39,-.17,1.61,-.18,.11,false);
  stalk(.33,-.22,2.05,.16,.106,false);
  stalk(-.04,.055,1.92,.06,.195,true);
  stalk(.42,.21,1.18,.17,.148,false);
  // The youngest hollow shoot is the natural nozzle.
  growth(m,[[.454,.62,.211],[.49,.74,.292],[.51,.81,.43]],[.091,.119,.10],p.leaf,'skin');
  torus(m,.51,.81,.455,.104,p.light,'skin');ball(m,.51,.81,.479,.077,.077,.014,p.dark,'skin');
}
function watermelon(m,p) {
  roots(m,p,.65,.49,10);rosette(m,p,.89,.70,.12,8,.26,.30);
  for(const s of [-1,1]){
    growth(m,[[s*.27,.305,-.03],[s*.69,.27,.19],[s*.88,.20,.43],[s*.73,.13,.64]],[.073,.05,.035,.006],p.dark,'skin');
    foliage(m,p,[s*.67,.24,.18],[s*.92,.41,.44],.18,.25,p.light,[0,1,0]);
  }
  stripFruit(m,0,.78,0,.70,.64,.56,'#5daf65','#236b46',9,.012);
  organicFace(m,p,.97,.525,.41,.113,.122,'warm');
  mouth(m,p,0,.774,.557,.16,'smile');
  for(const s of [-1,1]) ball(m,s*.34,.88,.508,.055,.029,.016,'#e6a16a','skin');
  flutter(m,[0,1.38,-.02],b=>{
    stem(b,[[0,1.37,-.02],[.02,1.46,-.07],[-.16,1.56,-.16],[-.24,1.62,-.11]],[.066,.045,.028,.008],p);
    foliage(b,p,[.03,1.40,-.04],[.48,1.55,-.07],.18,.30,p.light,[0,1,0]);
    foliage(b,p,[-.03,1.40,-.04],[-.47,1.65,-.13],.17,.29,p.leaf,[0,1,0]);
  },.05,1.4);
  stripFruit(m,.63,.48,.34,.26,.25,.24,'#87ba5b','#3c8a54',6,.01);
  ball(m,.63,.47,.553,.145,.138,.04,'#e18b7c','skin');
  for(let i=0;i<5;i++){
    const a=i*PI*2/5;
    seed(m,.63+.084*Math.sin(a),.47+.079*Math.cos(a),.59,.025,'#563b2f',a);
  }
  ball(m,.63,.47,.604,.050,.052,.015,'#633f36','skin');
}
function lily(m,p) {
  roots(m,p,.42,.35,7);
  rosette(m,p,.66,.53,.16,7,.31,.03);
  stem(m,[[0,.15,-.04],[-.19,.59,-.02],[-.12,1.01,0],[0,1.37,.016]],[.115,.087,.065,.17],p);
  foliage(m,p,[-.15,.63,-.03],[-.61,.98,.03],.105,.07,'#64b7bb');
  foliage(m,p,[-.11,.93,-.02],[.39,1.16,.06],.10,.03,'#75b9cc');
  const cy=1.43;
  flutter(m,[0,cy,.01],b=>{
    for(let i=0;i<6;i++){
      const a=i*2*PI/6+.08,x=Math.sin(a),y=Math.cos(a);
      leaf(b,[x*.13,cy+y*.13,-.05],[x*.67,cy+y*.67,.02],.217,i%2?'#a0d3ea':'#d5f3f9',-.20,.20,[0,0,1],'skin',true);
      leaf(b,[x*.14,cy+y*.13,.015],[x*.46,cy+y*.46,.055],.062,'#9fc0ef',-.10,.18);
      icy(b,x*.55,cy+y*.55,.027,.039,'#d9f9ff',a);
      for(let j=0;j<3;j++){
        const t=.21+j*.07; ball(b,x*t+.032*Math.cos(a),cy+y*t-.03*Math.sin(a),.09,.013,.013,.012,'#779ec0','skin');
      }
    }
  },.045,1.7);
  ball(m,0,cy,.07,.29,.27,.235,'#70b6da','skin');
  ball(m,0,cy,.216,.244,.225,.133,'#8ed1e9','skin');
  organicFace(m,p,1.48,.344,.243,.07,.11,'sleepy');
  mouth(m,p,0,1.28,.34,.07);
  for(const s of [-1,1]){
    growth(m,[[s*.16,1.35,.17],[s*.31,1.27,.26],[s*.34,1.21,.33]],[.02,.026,.015],'#c5f4f4','skin');
    icy(m,s*.34,1.21,.33,.052,'#96dfef');
  }
}
function cashew(m,p) {
  roots(m,p,.51,.40,8);rosette(m,p,.69,.52,.12,7,.29,.12);
  stem(m,[[0,.17,-.08],[-.29,.49,-.10],[-.36,1.10,-.12],[-.11,1.65,-.12],[.20,1.80,-.055]],[.12,.101,.078,.058,.040],{...p,leaf:'#558b47'});
  flutter(m,[-.26,1.21,-.1],b=>{
    foliage(b,p,[-.31,1.12,-.1],[-.75,1.51,-.06],.175,.12,'#6dae4f');
    foliage(b,p,[-.15,1.65,-.1],[.04,2.10,-.1],.14,.04,'#8dc35f');
    foliage(b,p,[-.01,1.70,-.10],[.48,1.87,-.04],.15,.08,'#5a954c');
  },.07,1.45);
  growth(m,[[.20,1.76,-.01],[.24,1.61,.035],[.25,1.30,.065],[.22,.98,.085],[.17,.89,.06]],
    [.07,.21,.34,.39,.12],p.body,'skin',.035);
  organicFace(m,p,1.36,.38,.28,.091,.108,'warm',.23);
  mouth(m,p,.23,1.16,.445,.100,'smile');
  growth(m,[[.18,.88,.054],[.30,.78,.12],[.39,.58,.13],[.26,.44,.17],[.08,.50,.18],[.03,.64,.18]],
    [.10,.137,.15,.137,.097,.035],'#a87545','skin',.04);
  pipe(m,[[.23,.81,.151],[.34,.66,.24],[.27,.52,.28],[.14,.55,.28]],.035,'#d7a75d','skin');
  stem(m,[[.00,.34,-.03],[.47,.47,.04],[.56,.68,.24]],[.07,.055,.045],p);
  ball(m,.56,.66,.25,.16,.20,.16,'#ed9b43','skin');
  growth(m,[[.58,.50,.28],[.67,.44,.34],[.65,.36,.35],[.57,.37,.35]],[.059,.075,.06,.013],'#8f6948','skin');
}
function orchid(m,p) {
  roots(m,p,.45,.37); rosette(m,p,.76,.53,.16,6,.31);
  stem(m,[[0,.14,-.03],[.21,.55,-.02],[.11,1.04,0],[-.03,1.36,.0]],[.09,.069,.063,.14],{...p,leaf:'#518a62',light:'#8bbb7c'});
  foliage(m,p,[.16,.64,-.03],[.68,.99,.01],.158,.06,'#6b9f6d');
  foliage(m,p,[.11,.93,-.04],[-.39,.99,-.10],.153,.06,'#549364');
  const c=1.45;
  flutter(m,[0,c,0],b=>{
    leaf(b,[0,c+.12,-.045],[.01,2.15,-.03],.245,'#dd60b4',-.11,.27,[0,0,1],'skin',true);
    for(const s of [-1,1]){
      leaf(b,[s*.09,c+.03,-.035],[s*.64,c+.36,-.02],.25,'#f39bd1',-.16,.28,[0,0,1],'skin',true);
      leaf(b,[s*.10,c-.05,-.045],[s*.52,c-.40,.06],.228,'#cf4f9c',-.17,.25,[0,0,1],'skin',true);
      pipe(b,[[s*.10,c,.09],[s*.27,c+.17,.10],[s*.50,c+.32,.057]],.018,'#b84c9a','skin');
    }
    leaf(b,[0,c-.10,.07],[.02,c-.59,.29],.27,'#e975bd',.20,.32,[0,0,1],'skin',true,.16);
  },.052,2.1);
  ball(m,0,c,.09,.31,.26,.25,'#b84a99','skin');
  ball(m,0,c,.225,.25,.215,.139,'#f291c6','skin');
  organicFace(m,p,c+.035,.357,.242,.083,.088,'warm');
  mouth(m,p,0,c-.115,.36,.075,'open');
  for(const s of [-1,1]){
    leaf(m,[s*.12,c-.06,.23],[s*.30,c-.20,.35],.072,'#eab2df',.19,.27);
    icy(m,s*.21,c-.19,.365,.041,'#76e6ce',s*.3);
  }
}
function cacao(m,p) {
  roots(m,p,.60,.43,9);rosette(m,p,.72,.53,.14,8,.23,.06);
  stem(m,[[0,.18,-.09],[.23,.51,-.13],[.20,1.21,-.15],[.10,1.79,-.13]],[.15,.11,.11,.055],{...p,leaf:'#806341',light:'#b08b58'});
  stripFruit(m,-.025,1.02,.08,.51,.75,.38,'#aa6941','#78452f',10,.10);
  organicFace(m,p,1.20,.467,.37,.100,.108,'fierce',-.025);
  mouth(m,p,-.025,.99,.467,.126,'fierce');
  flutter(m,[.10,1.70,-.12],b=>{
    foliage(b,p,[.10,1.73,-.12],[-.48,2.02,-.12],.18,.06,'#739e4c');
    foliage(b,p,[.13,1.72,-.12],[.65,1.97,-.09],.18,.06,'#97b15b');
    foliage(b,p,[.12,1.59,-.12],[.39,1.70,.29],.125,.04,'#7c9a49',[0,1,0]);
  },.04,1.4);
  for(const s of [-1,1]){
    stem(m,[[-.025,.46,.069],[s*.25,.393,.065],[s*.44,.42,.098],[s*.58,.59,.22]],[.077,.081,.062,.052],{...p,leaf:'#806344'});
    stripFruit(m,s*.57,.63,.24,.18,.29,.16,'#c78a51','#835333',7,.08);
    seed(m,s*.57,.62,.405,.055,'#755038');
  }
}
function mint(m,p) {
  roots(m,p,.48,.40,8);rosette(m,p,.73,.56,.15,8,.30,.30);
  for(let i=0;i<6;i++){
    const a=i*2*PI/6, x=Math.sin(a),z=Math.cos(a);
    stem(m,[[x*.08,.17,z*.07],[x*.24,.56,z*.18],[x*.38,1.02,z*.28]],[.065,.047,.023],p);
    flutter(m,[x*.24,.56,z*.18],b=>{
      foliage(b,p,[x*.24,.55,z*.18],[x*.61,z>.45?.81:.96,z*.35],.173,.32,i%2?'#7ed7a5':'#3aa782',[0,1,0]);
      foliage(b,p,[x*.27,.79,z*.20],[x*.48,z>.45?1.05:1.32,z*.28],.165,.34,i%2?'#5ac19c':'#96dab0');
    },.06,1.65);
  }
  stem(m,[[0,.18,-.03],[.02,.58,-.01],[.025,1.24,-.01],[0,1.85,-.09]],[.079,.064,.046,.017],p);
  foliage(m,p,[0,.91,.08],[.00,2.02,.08],.36,.31,'#7bd9ad',[0,0,1]);
  ball(m,0,1.40,.270,.238,.32,.091,'#71cc9c','skin');
  organicFace(m,p,1.47,.365,.245,.081,.105,'warm');
  mouth(m,p,0,1.28,.377,.076);
  for(const s of [-1,1]){
    foliage(m,p,[s*.04,.92,.11],[s*.56,1.44,.105],.156,.3,p.light);
    icy(m,s*.38,.69,.29,.053,'#b7f0ba',s*.45);
  }
}
function pitaya(m,p) {
  roots(m,p,.52,.45,9);rosette(m,p,.78,.62,.13,8,.31,.13);
  for(const s of [-1,1]){
    growth(m,[[s*.13,.22,-.03],[s*.43,.29,.05],[s*.70,.38,.22],[s*.83,.51,.32]],
      [.09,.07,.05,.006],p.leaf,'skin',.19);
  }
  ball(m,0,1.07,.03,.48,.63,.40,p.body,'skin');
  for(let row=0;row<5;row++){
    for(let i=0;i<9;i++){
      const a=(i+.5*(row%2))/9*2*PI, y=.65+row*.18,r=Math.sqrt(Math.max(.14,1-Math.pow((y-1.07)/.67,2)));
      if(Math.cos(a)>.73&&row>=1&&row<=4) continue;
      const x=Math.sin(a),z=Math.cos(a);
      leaf(m,[x*.40*r,y,.03+z*.34*r],[x*.49*r,y+.33,.03+z*.43*r],.106,row%2?'#4ca45c':'#82bd58',.13,.32,[x,0,z],'skin',true);
    }
  }
  organicFace(m,p,1.26,.432,.34,.094,.106,'fierce');
  mouth(m,p,0,1.062,.454,.105,'smile');
  flutter(m,[0,1.62,0],b=>{
    for(let i=0;i<5;i++){
      const a=i*PI*2/5;
      foliage(b,p,[Math.sin(a)*.12,1.61,Math.cos(a)*.10],[Math.sin(a)*.43,1.98,Math.cos(a)*.27],.12,.08,i%2?p.light:p.leaf);
    }
  },.045,1.8);
  for(const s of [-1,1]){
    leaf(m,[s*.36,.32,.11],[s*.72,.55,.48],.13,'#65a65b',.13,.38,[0,1,0]);
    leaf(m,[s*.64,.43,.35],[s*.75,.51,.64],.07,'#d5e992',.09,.4,[0,1,0]);
  }
}
function onion(m,p) {
  roots(m,{...p,dark:'#b7a18a',leaf:'#bba481'},.63,.47,10);
  stripFruit(m,0,.74,0,.55,.58,.43,'#b28acf','#9b6abd',13,.022);
  ball(m,0,1.09,-.005,.36,.30,.30,p.body,'skin');
  for(let i=0;i<7;i++){
    const a=i*2*PI/7;
    leaf(m,[Math.sin(a)*.12,.24,Math.cos(a)*.11],[Math.sin(a)*.54,.50,Math.cos(a)*.44],.105,'#d4b1de',.10,.18,[Math.sin(a),0,Math.cos(a)]);
  }
  organicFace(m,p,.91,.421,.326,.09,.125,'sleepy');
  mouth(m,p,0,.685,.447,.103,'open');
  flutter(m,[0,1.25,0],b=>{
    for(let i=0;i<5;i++){
      const a=i*2*PI/5,x=Math.sin(a),z=Math.cos(a);
      growth(b,[[x*.09,1.25,z*.08],[x*.16,1.48,z*.11],[x*.32,1.81+(i===0?.13:0),z*.22],[x*.42,2.09+(i===0?.12:0),z*.26]],
        [.096,.078,.059,.003],i%2?'#5eae77':'#84c489','skin',.025);
    }
  },.085,1.3);
  for(const s of [-1,1]){
    growth(m,[[s*.236,.35,.104],[s*.374,.321,.19],[s*.47,.37,.25],[s*.50,.51,.40]],[.072,.071,.063,.048],'#a77bc3','skin');
    torus(m,s*.50,.51,.409,.063,'#c6aacd','skin');
    ball(m,s*.50,.51,.427,.036,.036,.011,'#b3d96f','glow');
  }
}
function corn(m,p) {
  roots(m,p,.51,.40,8);rosette(m,p,.66,.54,.13,7,.26,.10);
  stem(m,[[0,.16,-.04],[-.03,.47,-.03],[.04,.73,-.01]],[.12,.10,.135],p);
  ball(m,.045,1.16,0,.35,.66,.30,'#dda03a','skin',quat(0,0,-.08));
  for(let row=0;row<10;row++){
    const t=(row+.5)/10, yy=(t-.5)*1.77, r=Math.sqrt(Math.max(.11,1-yy*yy));
    for(let i=0;i<12;i++){
      const a=(i+.5*(row%2))/12*PI*2;
      if(Math.cos(a)>.86&&row>=5&&row<=7)continue;
      const xx=.045+.352*r*Math.sin(a)+(t-.5)*.09,z=.30*r*Math.cos(a);
      ball(m,xx,1.16+.68*yy,z,.087*r+.014,.072,.065,
        ['#f7da62','#f6c94e','#ebb93e'][(i+row)%3],'skin',quat(0,a,0),true);
    }
  }
  organicFace(m,p,1.37,.332,.255,.068,.091,'warm',.055);
  mouth(m,p,.055,1.16,.366,.065,'smile');
  flutter(m,[0,.57,0],b=>{
    for(let i=0;i<5;i++){
      const a=(i/5)*2*PI+.5,x=Math.sin(a),z=Math.cos(a);
      foliage(b,p,[x*.12,.54,z*.09],[x*.45,Math.cos(a)>.55?.91:1.57,z*.33],.173,.05,i%2?p.light:p.leaf,[x,.1,z]);
      leaf(b,[x*.14,.56,z*.11],[x*.63,.95,z*.43],.10,p.leaf,.12,.29,[0,1,0]);
    }
  },.06,1.25);
  for(let i=0;i<7;i++){
    const a=i*2*PI/7;
    popcorn(m,.20*Math.cos(a)+.06,1.79+.04*Math.sin(a),.16*Math.sin(a),.075);
  }
  popcorn(m,.06,1.92,0,.102);
}
const heroes={abacaxi:pineapple,pimenta:chili,bambu:bamboo,melancia:watermelon,lirio:lily,caju:cashew,
  orquidea:orchid,cacau:cacao,hortela:mint,pitaya,cebola:onion,milho:corn};

// First-person view presents the growing end of the plant. All receivers and
// barrels are seed pods, flower throats, thick stems or buds, seen along the vine.
function socket(m,x,y,z,r,outer,inside) {
  torus(m,x,y,z,r,outer,'skin');
  ball(m,x,y,z-.014,r*.85,r*.85,.025,inside,'skin');
  ball(m,x,y,z-.028,r*.58,r*.58,.017,'#253f31','skin');
}
function fpsStem(m,p,r=.077) {
  growth(m,[[.15,-.23,.22],[.094,-.104,.145],[.018,-.023,.065],[0,.014,-.09]],[r*.7,r,r,r*.87],p.leaf,'skin',.10);
  pipe(m,[[.125,-.22,.237],[.055,-.109,.16],[-.029,-.011,.083],[0,.071,-.075]],.009,p.light,'skin');
  for(const s of [-1,1]){
    foliage(m,p,[s*.033,-.054,.111],[s*.158,-.053,-.132],.075,.18,s===1?p.light:p.leaf,[s,1,0]);
    leaf(m,[s*.041,-.085,.135],[s*.19,-.19,.046],.067,p.light,.10,.32,[s,1,0],'skin',true,.17);
  }
}
function seedFlower(m,x,y,z,r,c,c2,num=6,length=.11) {
  for(let i=0;i<num;i++){
    const a=i*PI*2/num, dx=Math.sin(a),dy=Math.cos(a);
    leaf(m,[x+dx*r*.46,y+dy*r*.46,z+.04],[x+dx*r*1.32,y+dy*r*1.32,z-length],r*.44,
      i%2?c:c2,.12,.25,[dx,dy,0],'skin',true);
  }
}
function pineappleBud(m,p) {
  fpsStem(m,p,.086);
  // Horizontal fruit: the socket grows directly out of the crown.
  ball(m,0,.030,-.065,.131,.126,.205,'#db9832','skin');
  for(let row=0;row<7;row++){
    const z=.09-row*.050, rr=Math.sqrt(Math.max(.12,1-Math.pow((z+.075)/.224,2)));
    for(let i=0;i<10;i++){
      const a=(i+.5*(row%2))/10*PI*2,x=.131*rr*Math.sin(a),y=.03+.125*rr*Math.cos(a);
      m.add(scaleGeometry,['#fbc84e','#eba336','#f0b441'][(row+i)%3],V(x,y,z),V(.041,.035,.038),new THREE.Quaternion().setFromUnitVectors(Z,V(Math.sin(a),Math.cos(a),0)),'skin');
      ball(m,x*1.08,.03+(y-.03)*1.08,z-.007,.009,.009,.01,'#91622f','skin',quat(),true);
    }
  }
  growth(m,[[0,.03,-.19],[0,.032,-.28],[0,.037,-.391]],[.091,.079,.057],p.leaf,'skin',.14);
  seedFlower(m,0,.036,-.36,.087,'#f14935','#e77b38',7,.088);
  socket(m,0,.036,-.417,.063,'#c59b45','#654a2b');
  seed(m,0,.036,-.443,.041,'#e9bb53');
  for(const s of [-1,1]) foliage(m,p,[s*.05,.09,.095],[s*.16,.145,-.05],.055,.24,p.dark,[s,1,0]);
  return [0,.036,-.465];
}
function chilliBud(m,p){
  fpsStem(m,{...p,leaf:'#5e8548',light:'#91bf5b'},.078);
  growth(m,[[0,.005,.14],[0,.005,.028],[0,.016,-.13],[.01,.034,-.30],[0,.051,-.40]],
    [.067,.141,.128,.082,.054],p.body,'skin',.04);
  for(const s of [-1,1]){
    growth(m,[[s*.05,.04,.14],[s*.12,.05,.065],[s*.11,.07,-.11],[s*.045,.081,-.28]],[.02,.028,.026,.007],'#f47c41','skin');
    leaf(m,[s*.045,.045,-.15],[s*.105,.109,-.355],.052,'#f28c40',.10,.40,[s,.4,0]);
    leaf(m,[s*.03,.004,-.22],[s*.077,-.055,-.398],.039,'#fabe58',.08,.27,[s,0,0]);
  }
  seedFlower(m,0,.05,-.354,.071,'#e68b37','#f6b94c',5,.075);
  socket(m,0,.051,-.416,.056,'#f6a846','#9e4425');
  return [0,.051,-.459];
}
function bambooBud(m,p){
  fpsStem(m,p,.062);
  const sections=[.16,.045,-.075,-.195,-.315,-.425];
  for(let i=0;i<sections.length-1;i++){
    const a=sections[i], b=sections[i+1],r=.070-i*.006;
    growth(m,[[0,.031,a],[0,.031,(a+b)*.5],[0,.031,b]],[r,r*.93,r],i%2?'#a6c85d':p.body,'skin');
    torus(m,0,.031,b,r*1.12,p.dark,'skin');
    torus(m,0,.031,b-.018,r*1.06,p.light,'skin');
    for(const s of [-1,1]) pipe(m,[[s*r,.032,a],[s*r*.93,.03,(a+b)*.5],[s*r,.032,b]],.007,p.light,'skin');
  }
  growth(m,[[0,.108,.10],[0,.135,-.02],[0,.135,-.19]],[.039,.035,.032],p.leaf,'skin',.08);
  socket(m,0,.135,-.20,.034,'#b6d47e','#537443');
  ball(m,0,.108,.108,.031,.031,.012,'#6ba187','glass');
  for(const s of [-1,1]) foliage(m,p,[s*.035,.034,.095],[s*.13,.072,-.105],.047,.03,p.light,[s,1,0]);
  socket(m,0,.031,-.443,.065,'#bdd877',p.dark);
  return [0,.031,-.47];
}
function watermelonBud(m,p){
  fpsStem(m,p,.103);
  // The watermelon is prolate in the direction of its stem.
  const g=new THREE.SphereGeometry(1,48,30);
  const v=g.attributes.position,c=[];
  for(let i=0;i<v.count;i++){
    const a=Math.atan2(v.getX(i),v.getY(i)),z=v.getZ(i);
    const stripe=THREE.MathUtils.smoothstep(Math.cos(a*9+Math.sin(z*9)*.7),.09,.65);
    const rgb=color('#5bac5e').lerp(color('#2a744a'),stripe);
    c.push(rgb.r,rgb.g,rgb.b);
  }
  g.setAttribute('color',new THREE.Float32BufferAttribute(c,3));
  m.add(g,'#ffffff',V(0,.024,-.08),V(.158,.147,.222),quat(),'skin');g.dispose();
  for(const s of [-1,1]){
    foliage(m,p,[s*.045,.072,.128],[s*.168,.119,-.195],.075,.30,p.light,[s,1,0]);
    growth(m,[[s*.06,-.018,.13],[s*.18,-.03,.04],[s*.165,-.026,-.20],[s*.107,.014,-.30]],[.021,.024,.022,.011],p.leaf,'skin');
  }
  ball(m,0,.029,-.294,.13,.121,.044,'#f08e83','skin');
  torus(m,0,.029,-.316,.128,'#8cb95b','skin');
  for(let i=0;i<7;i++){
    const a=i*PI*2/7;seed(m,.079*Math.sin(a),.029+.074*Math.cos(a),-.34,.022,'#383f2f',a);
  }
  socket(m,0,.029,-.354,.065,'#d27764','#7c4b36');
  seedFlower(m,0,.029,-.345,.108,'#68a653','#b8d378',5,.055);
  return [0,.029,-.43];
}
function lilyBud(m,p){
  fpsStem(m,p,.073);
  growth(m,[[0,.026,.13],[0,.025,.02],[0,.034,-.16],[0,.037,-.31]],[.081,.100,.071,.056],p.body,'skin',.09);
  for(let i=0;i<6;i++){
    const a=i*PI*2/6,x=Math.sin(a),y=Math.cos(a);
    leaf(m,[x*.05,.03+y*.05,.087],[x*.139,.03+y*.139,-.40],.067,i%2?'#b4e0f2':'#d5f2fa',-.18,.23,[x,y,0],'skin',true);
    icy(m,x*.086,.03+y*.086,-.247,.038,'#9adbeb',a);
    icy(m,x*.113,.03+y*.113,-.356,.042,'#cff3f5',a);
  }
  seedFlower(m,0,.037,-.365,.087,'#c3eff1','#85c5dc',6,.065);
  socket(m,0,.037,-.427,.056,'#a4e7ee','#456c8c');
  return [0,.037,-.468];
}
function cashewBud(m,p){
  fpsStem(m,p,.085);
  ball(m,0,.022,-.065,.133,.118,.20,'#eea43e','skin');
  ball(m,0,.05,.055,.093,.083,.102,'#f2c65b','skin');
  for(let i=0;i<3;i++){
    const x=(i-1)*.079;
    growth(m,[[x*.50,.02,-.115],[x,.033,-.21],[x*1.2,.051,-.325],[x*1.09,.045,-.383]],
      [.060,.071,.066,.047],i===1?'#bc854b':'#ac7544','skin',.08);
    pipe(m,[[x*.55,.08,-.13],[x,.10,-.235],[x*1.2,.10,-.326]],.018,'#d7a66d','skin');
    socket(m,x*1.09,.045,-.393,.044,'#d1a372','#715038');
  }
  for(const s of [-1,1]) foliage(m,p,[s*.031,.038,.13],[s*.14,.115,-.13],.072,.08,p.light,[s,1,0]);
  return [0,.045,-.434];
}
function orchidBud(m,p){
  fpsStem(m,{...p,leaf:'#568b6b',light:'#87be91'},.074);
  growth(m,[[0,.017,.12],[0,.029,.017],[0,.037,-.12],[0,.04,-.29]],[.067,.106,.086,.057],p.body,'skin',.07);
  for(let i=0;i<5;i++){
    const a=i*PI*2/5,x=Math.sin(a),y=Math.cos(a);
    leaf(m,[x*.05,.04+y*.05,.05],[x*.145,.04+y*.145,-.38],.089,i%2?'#e66bb8':'#f298d1',-.12,.28,[x,y,0],'skin',true);
    growth(m,[[x*.06,.04+y*.06,-.03],[x*.105,.04+y*.105,-.20],[x*.065,.04+y*.065,-.405]],[.014,.022,.008],'#77dac5','skin');
    icy(m,x*.066,.04+y*.066,-.405,.03,'#81efce',a);
  }
  ball(m,0,.04,-.365,.057,.055,.078,'#69dac0','glow');
  seedFlower(m,0,.04,-.355,.081,'#df71bd','#9f4b99',5,.096);
  socket(m,0,.04,-.439,.045,'#9ef4d7','#4a8580');
  return [0,.04,-.47];
}
function cacaoBud(m,p,rotating){
  fpsStem(m,p,.10);
  growth(m,[[0,.014,.16],[0,.019,.05],[0,.028,-.11],[0,.03,-.22]],[.093,.145,.128,.104],'#ad7042','skin',.12);
  for(let i=0;i<8;i++){
    const a=i*PI*2/8,x=Math.sin(a),y=Math.cos(a);
    pipe(m,[[x*.069,.016+y*.069,.142],[x*.138,.019+y*.138,.02],[x*.129,.028+y*.129,-.13],[x*.105,.03+y*.105,-.22]],.021,i%2?'#d39654':'#815036','skin');
  }
  for(let i=0;i<6;i++){
    const a=i*PI*2/6,x=.078*Math.sin(a),y=.03+.078*Math.cos(a);
    growth(rotating,[[x,y,-.19],[x*1.05,y,-.29],[x*1.07,y,-.411]],[.037,.044,.031],'#92603c','skin',.10);
    socket(rotating,x*1.07,y,-.42,.032,'#c59b5b','#5a4330');
  }
  growth(rotating,[[0,.03,-.205],[0,.03,-.345],[0,.03,-.43]],[.045,.056,.047],'#b68a56','skin');
  socket(rotating,0,.03,-.438,.043,'#d3a773','#654a36');
  return [0,.03,-.473];
}
function mintBud(m,p){
  fpsStem(m,p,.073);
  growth(m,[[0,.018,.13],[0,.028,-.006],[0,.034,-.18],[0,.037,-.36]],[.083,.109,.079,.051],p.leaf,'skin',.12);
  for(let i=0;i<7;i++){
    const a=i*PI*2/7,x=Math.sin(a),y=Math.cos(a);
    foliage(m,p,[x*.06,.03+y*.06,.105],[x*.143,.03+y*.143,-.26],.070,.35,i%2?'#9fe2ac':'#58b992',[x,y,0]);
    icy(m,x*.077,.03+y*.077,-.23,.029,'#b8eeb2',a);
  }
  seedFlower(m,0,.035,-.353,.071,'#9ce2ac','#72b992',6,.085);
  socket(m,0,.037,-.424,.056,'#c8edbe','#43886a');
  icy(m,0,.037,-.448,.042,'#b9efb4');
  return [0,.037,-.48];
}
function pitayaBud(m,p){
  fpsStem(m,p,.078);
  ball(m,0,.027,-.04,.113,.107,.173,p.body,'skin');
  for(let row=0;row<4;row++){
    const z=.091-row*.078;
    for(let i=0;i<7;i++){
      const a=(i+.5*(row%2))*2*PI/7,x=Math.sin(a),y=Math.cos(a);
      leaf(m,[x*.092,.03+y*.092,z],[x*.135,.03+y*.135,z-.112],.038,i%2?p.leaf:p.light,.10,.33,[x,y,0],'skin',true);
    }
  }
  for(const s of [-1,1]){
    growth(m,[[s*.039,.021,-.11],[s*.086,.036,-.22],[s*.093,.039,-.391]],[.043,.050,.032],p.leaf,'skin',.18);
    growth(m,[[s*.065,.024,-.13],[s*.168,.030,-.22],[s*.205,.045,-.32],[s*.173,.055,-.393]],
      [.035,.034,.028,.006],p.light,'skin',.12);
    leaf(m,[s*.10,.05,-.245],[s*.096,.061,-.442],.038,'#c6df76',.11,.38,[0,1,0]);
    socket(m,s*.092,.039,-.415,.034,'#b8da79','#516f43');
  }
  return [0,.039,-.458];
}
function onionBud(m,p){
  fpsStem(m,p,.082);
  growth(m,[[0,.01,.15],[0,.022,.055],[0,.033,-.095],[0,.036,-.25],[0,.038,-.35]],
    [.064,.143,.132,.083,.054],p.body,'skin',.025);
  for(let i=0;i<9;i++){
    const a=i*PI*2/9,x=Math.sin(a),y=Math.cos(a);
    leaf(m,[x*.064,.02+y*.064,.143],[x*.125,.032+y*.125,-.20],.057,i%2?'#c8a8e2':'#996cc0',.095,.22,[x,y,0],'skin',true);
    pipe(m,[[x*.058,.02+y*.058,.127],[x*.133,.029+y*.133,.035],[x*.124,.036+y*.124,-.12],[x*.075,.038+y*.075,-.23]],.010,'#79528f','skin');
  }
  for(const s of [-1,1]){
    growth(m,[[s*.06,.065,-.19],[s*.102,.08,-.29],[s*.092,.081,-.39]],[.035,.042,.013],'#9bc579','skin');
    leaf(m,[s*.065,.04,.106],[s*.146,.086,-.06],.058,p.leaf,.10,.27,[s,1,0]);
  }
  seedFlower(m,0,.038,-.368,.075,'#c2d68f','#99bf79',5,.066);
  socket(m,0,.038,-.427,.062,'#b7cd86','#526b49');
  return [0,.038,-.468];
}
function cornBud(m,p){
  fpsStem(m,p,.083);
  ball(m,0,.026,-.074,.113,.119,.21,'#d6a03c','skin');
  for(let row=0;row<8;row++){
    const z=.102-row*.048,r=Math.sqrt(Math.max(.12,1-Math.pow((z+.08)/.22,2)));
    for(let i=0;i<9;i++){
      const a=(i+.5*(row%2))*PI*2/9;
      ball(m,.111*r*Math.sin(a),.026+.118*r*Math.cos(a),z,.038,.038,.032,i%2?'#f9d976':'#ebbd43','skin',quat(0,0,-a),true);
    }
  }
  for(let i=0;i<5;i++){
    const a=i*PI*2/5,x=Math.sin(a),y=Math.cos(a);
    leaf(m,[x*.05,.03+y*.05,.14],[x*.153,.03+y*.153,-.258],.067,i%2?'#96c259':'#5c9d48',.12,.29,[x,y,0],'skin',true);
  }
  for(let i=0;i<3;i++){
    const a=i*PI*2/3+PI/2,x=.058*Math.cos(a),y=.039+.052*Math.sin(a);
    growth(m,[[x*.7,y,-.20],[x,y,-.29],[x,y,-.39]],[.045,.054,.045],'#d4a246','skin');
    socket(m,x,y,-.405,.047,'#e9c664','#765936');
    popcorn(m,x,y,-.422,.034);
  }
  return [0,.039,-.47];
}
const buds={abacaxi:pineappleBud,pimenta:chilliBud,bambu:bambooBud,melancia:watermelonBud,lirio:lilyBud,
  caju:cashewBud,orquidea:orchidBud,cacau:cacaoBud,hortela:mintBud,pitaya:pitayaBud,cebola:onionBud,milho:cornBud};

export function makePlant(id){
  const name=heroes[id]?id:'abacaxi',p=palettes[name];
  const root=new THREE.Group(), m=new Model();
  heroes[name](m,p);m.finish();root.add(m.root);
  const delay=Object.keys(heroes).indexOf(name)*.47;
  function animate(t,dt){
    const breath=Math.sin(t*2.1);
    m.root.scale.set(1+.004*breath,1+.008*breath,1+.004*breath);
    m.root.rotation.z=.012*Math.sin(t*1.25+delay);
    const blinkPhase=(t+delay)%4.7,blink=Math.max(0,1-Math.abs(blinkPhase-3.7)/.11);
    for(const part of m.motion){
      if(part.lid){
        part.root.visible=blink>.06;part.root.scale.y=Math.max(.02,blink);
        part.root.position.y=part.y+part.eyeH*(1-blink);
      }else{
        part.root.rotation.z=Math.sin(t*part.frequency+part.phase)*part.amount;
        part.root.rotation.x=Math.cos(t*part.frequency*.7+part.phase)*part.amount*.64;
      }
    }
  }
  animate(0,0);
  return {root,animate};
}

export function makeWeapon(id){
  const name=buds[id]?id:'abacaxi',p=palettes[name],root=new THREE.Group();
  const m=new Model(), rotating=name==='cacau'?new Model():m;
  const end=buds[name](m,p,rotating);m.finish();root.add(m.root);
  const muzzle=new THREE.Object3D();muzzle.position.set(...end);m.root.add(muzzle);
  let spin;
  if(rotating!==m){
    spin=new THREE.Group();
    spin.position.set(0,.03,0);
    const pod=rotating.finish();pod.position.y=-.03;spin.add(pod);m.root.add(spin);
  }
  let phase=0, spinAngle=0;
  function animate(t,dt,state={}){
    const {move=0,kick=0,reload=0,aim=0,sprint=0,skill=0,swayX=0,swayY=0}=state;
    phase+=Math.min(dt,.08)*move*(7+sprint*4);
    const bob=Math.sin(phase)*move,step=Math.cos(phase*2)*move;
    const reloadBend=reload>0?Math.sin(PI*Math.min(reload,1)):0;
    const inertia=1-aim*.75;
    root.position.set(
      .39-aim*.25+.017*bob*inertia+.016*swayX+.07*sprint+.08*reloadBend,
      -.254+aim*.014+.010*step*inertia+.012*swayY-.07*sprint-.13*reloadBend-.011*skill,
      -.73-aim*.035+.061*kick+.04*sprint+.04*reloadBend
    );
    root.rotation.set(
      .085-aim*.085+.14*kick+.017*step*inertia-.32*reloadBend-.20*sprint+.13*skill+.018*swayY,
      .52-aim*.23+.025*swayX+.39*sprint+.60*reloadBend,
      .09-aim*.07-.02*bob*inertia-.34*sprint-.38*reloadBend+.05*skill
    );
    m.root.scale.set(1+skill*.018,1+kick*.027+skill*.033,1-kick*.035);
    m.root.rotation.z=Math.sin(t*2)*.012*(1-aim);
    if(spin){spinAngle+=Math.min(dt,.1)*(1+kick*24+skill*14);spin.rotation.z=spinAngle;}
  }
  animate(0,0,{});
  return {root,muzzle,animate};
}
export function disposePlants(){
  for(const g of [sphereGeometry,lowSphereGeometry,cylinderGeometry,diamondGeometry,scaleGeometry,ringGeometry])g.dispose();
  for(const m of Object.values(materials))m.dispose();
}
