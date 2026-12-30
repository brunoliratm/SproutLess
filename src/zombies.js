import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

// A Maré Roxa. All the sculptures are built once, in rigid articulated pieces.
// Instances share the colored geometry and material.
const sculptCache = new Map();
let normalMaterial;
let hurtMaterials = [];
const TAU = Math.PI * 2;
const INK = 0x23303b, BONE = 0xffe9b0, GOLD = 0xffb944, STEEL = 0x7294a2;
const V = (x,y,z) => new THREE.Vector3(x,y,z);

function materials() {
  if (!normalMaterial) {
    normalMaterial = new THREE.MeshStandardMaterial({
      vertexColors: true, roughness: 0.73, metalness: 0.035,
    });
    hurtMaterials = [0.12, 0.28, 0.58].map(intensity =>
      new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.66,
        emissive: 0xff536f, emissiveIntensity: intensity }));
  }
}

// Low-poly curves and softly bevelled surfaces stay readable at combat distance.
class Sculpture {
  constructor() { this.geometries = []; }
  add(geometry, color, x=0, y=0, z=0, rx=0, ry=0, rz=0, sx=1, sy=1, sz=1) {
    if (!geometry.index) {
      const indices = Array.from({ length: geometry.attributes.position.count }, (_, i) => i);
      geometry.setIndex(indices);
    }
    geometry.scale(sx, sy, sz);
    if (rx) geometry.rotateX(rx);
    if (ry) geometry.rotateY(ry);
    if (rz) geometry.rotateZ(rz);
    geometry.translate(x,y,z);
    const c = new THREE.Color(color);
    const colors = new Float32Array(geometry.attributes.position.count * 3);
    for (let i = 0; i < colors.length; i += 3) {
      colors[i] = c.r; colors[i+1] = c.g; colors[i+2] = c.b;
    }
    geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3));
    this.geometries.push(geometry);
  }
  ball(c,x,y,z,sx,sy=sx,sz=sx,rz=0,rx=0) {
    this.add(new THREE.SphereGeometry(1, 12, 8),c,x,y,z,rx,0,rz,sx,sy,sz);
  }
  box(c,x,y,z,sx,sy,sz,rz=0,rx=0,ry=0) {
    this.add(new THREE.BoxGeometry(sx,sy,sz),c,x,y,z,rx,ry,rz);
  }
  cyl(c,x,y,z,rt,rb,h,rx=0,rz=0,segments=12) {
    this.add(new THREE.CylinderGeometry(rt,rb,h,segments),c,x,y,z,rx,0,rz);
  }
  rod(c,a,b,r1,r2=r1,segments=10) {
    const start = V(...a), end = V(...b);
    const geometry = new THREE.CylinderGeometry(r2,r1,start.distanceTo(end),segments);
    geometry.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(V(0,1,0),end.clone().sub(start).normalize()));
    const center = start.add(end).multiplyScalar(0.5);
    this.add(geometry,c,center.x,center.y,center.z);
  }
  ring(c,x,y,z,r,thickness,rx=0,ry=0,rz=0,sx=1,sy=1) {
    this.add(new THREE.TorusGeometry(r,thickness,6,16),c,x,y,z,rx,ry,rz,sx,sy,1);
  }
  tube(c,points,r,segments=10) {
    this.add(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(points.map(p=>V(...p))),segments,r,7,false),c);
  }
  poly(c,x,y,z,points,depth=0.045,bevel=0.015,rx=0,ry=0,rz=0) {
    const shape = new THREE.Shape();
    shape.moveTo(...points[0]);
    for (const p of points.slice(1)) shape.lineTo(...p);
    shape.closePath();
    const geom = new THREE.ExtrudeGeometry(shape,{depth,bevelEnabled: bevel>0,
      bevelThickness:bevel,bevelSize:bevel,bevelSegments:1,steps:1,curveSegments:3});
    geom.translate(0,0,-depth/2);
    this.add(geom,c,x,y,z,rx,ry,rz);
  }
  gem(c,x,y,z,sx,sy,sz,rz=0) {
    this.add(new THREE.OctahedronGeometry(1,0),c,x,y,z,0,0,rz,sx,sy,sz);
  }
  finish() {
    if (!this.geometries.length) return null;
    const model = mergeGeometries(this.geometries,false);
    for (const g of this.geometries) g.dispose();
    this.geometries.length = 0;
    model.computeBoundingSphere();
    return model;
  }
}

// scale is the actor height / 2. The rest are silhouette controls.
const roster = {
  marujo:     {height:1.95,skin:0x5999a4,shade:0x386b7f,coat:0x29465f,trim:0xeabf69,shoe:0x563c43,wide:1.04,head:1.03},
  sprinter:   {height:1.60,skin:0x618b9b,shade:0x355b76,coat:0xd96043,trim:0xf4ce4f,shoe:0x34426c,wide:.83,head:1.12},
  cuspidor:   {height:1.90,skin:0x50999b,shade:0x2b6675,coat:0xddd9b2,trim:0xb2dd45,shoe:0x41324c,wide:.98,head:1.11},
  escudo:     {height:2.12,skin:0x7583a8,shade:0x444c78,coat:0x36465d,trim:0xe5a336,shoe:0x303646,wide:1.17,head:.97},
  bruto:      {height:2.70,skin:0x43878d,shade:0x275961,coat:0x587483,trim:0xf2aa4a,shoe:0x573a35,wide:1.62,head:1.1,big:true},
  bomba:      {height:1.65,skin:0x5b8b9d,shade:0x3a607a,coat:0xac5245,trim:0xffc94e,shoe:0x3f393e,wide:1.09,head:1.12},
  medico:     {height:1.94,skin:0x8aa7b4,shade:0x586c9c,coat:0xd2cfbd,trim:0x7acbb4,shoe:0x365361,wide:.94,head:1.04,ghost:true},
  morcego:    {height:1.15,skin:0x645b96,shade:0x473d72,coat:0x523b75,trim:0xf292b0,shoe:0x433363,wide:.88,head:1.38,wings:true},
  mergulhador:{height:2.05,skin:0x478c8c,shade:0x315c77,coat:0x977851,trim:0xe8ae57,shoe:0x3b5260,wide:1.16,head:1.05},
  roqueiro:   {height:2.00,skin:0x7980a6,shade:0x4c5a87,coat:0x362d49,trim:0xe650a3,shoe:0x302e40,wide:.94,head:1.05},
  ninja:      {height:1.85,skin:0x4b999b,shade:0x31546e,coat:0x302d51,trim:0xc969d4,shoe:0x302640,wide:.88,head:.96},
  geada:      {height:2.04,skin:0x70afb8,shade:0x406b9b,coat:0x38589b,trim:0x9ee9f1,shoe:0x334466,wide:.94,head:1.05,robe:true},
  mineiro:    {height:1.83,skin:0x708899,shade:0x454d64,coat:0x92634e,trim:0xf3a63e,shoe:0x483a35,wide:1.19,head:1.05},
  capitao:    {height:2.25,skin:0x7291a3,shade:0x4a5d84,coat:0x743c63,trim:0xe8ba59,shoe:0x45344a,wide:1.27,head:1.03},
  almirante:  {height:3.70,skin:0x427f91,shade:0x315768,coat:0x503b72,trim:0xe7b858,shoe:0x3b304b,wide:1.65,head:1.13,big:true},
  sucata:     {height:4.00,skin:0x579899,shade:0x386577,coat:0x77868a,trim:0xfaad36,shoe:0x404b51,wide:1.72,head:.97,big:true,robot:true},
  matriarca:  {height:3.60,skin:0x8475b2,shade:0x534e86,coat:0x624190,trim:0xefa7f3,shoe:0x423362,wide:1.28,head:1.05,robe:true,ghost:true},
};

function stitch(p,x,y,z,dx=.12,dy=.045,c=INK) {
  p.rod(c,[x-dx/2,y-dy/2,z],[x+dx/2,y+dy/2,z],.009);
  for (const f of [-.33,0,.33]) {
    const cx=x+dx*f, cy=y+dy*f;
    p.rod(c,[cx-.011,cy+.024,z],[cx+.011,cy-.024,z],.009);
  }
}
function bolt(p,x,y,z,c=STEEL,r=.026) {
  p.cyl(c,x,y,z,r,r,.022,Math.PI/2,0,6);
  p.box(INK,x,y,z+.015,r*.9,.009,.009,.23);
}
function belt(p,d,y=.80) {
  const w=d.wide;
  p.ball(0x382e42,0,y,0,.36*w,.085,.232);
  p.box(d.trim,0,y,.233,.14,.115,.036,0);
  p.box(INK,0,y,.257,.079,.056,.014);
}
// Each expression is sculpted into the head. Sizes, pupil offsets and the
// asymmetric bite distinguish the characters even without their costumes.
const expressions = {
  marujo:     {eyes:[.103,.093,.082,.071], brow:[-.19,.15], mouth:[-.008,-.056,.169,.128,-.12], bite:'gasp', look:.013},
  sprinter:   {eyes:[.103,.087,.089,.068], brow:[-.28,.36], mouth:[.033,-.032,.219,.068,.26], bite:'grin', look:.027},
  cuspidor:   {eyes:[.101,.103,.078,.086], brow:[.12,.36], mouth:[.045,-.048,.133,.125,-.35], bite:'drool', look:-.022},
  escudo:     {eyes:[.075,.044,.090,.048], brow:[-.31,.30], mouth:[-.020,-.055,.172,.057,-.08], bite:'grit', look:.003},
  bruto:      {eyes:[.084,.055,.071,.042], brow:[-.36,.43], mouth:[.017,-.052,.223,.098,.13], bite:'underbite', look:.004},
  bomba:      {eyes:[.115,.115,.074,.096], brow:[.33,-.25], mouth:[-.012,-.066,.126,.139,.10], bite:'gasp', look:-.014},
  medico:     {eyes:[.096,.104,.080,.093], brow:[.29,-.32], mouth:[.025,-.041,.183,.071,.08], bite:'smile', look:-.006},
  morcego:    {eyes:[.112,.113,.104,.112], brow:[-.1,.08], mouth:[0,-.051,.155,.102,.01], bite:'fangs', look:.007},
  mergulhador:{eyes:[.092,.059,.064,.039], brow:[-.35,.30], mouth:[.033,-.045,.153,.054,-.03], bite:'grit', look:.009},
  roqueiro:   {eyes:[.100,.061,.072,.080], brow:[-.25,.37], mouth:[.044,-.048,.183,.096,.27], bite:'grin', look:.03},
  ninja:      {eyes:[.091,.040,.087,.044], brow:[-.45,.41], mouth:null, look:.008},
  geada:      {eyes:[.076,.067,.092,.047], brow:[-.34,.40], mouth:[.030,-.052,.130,.052,.19], bite:'grit', look:-.011},
  mineiro:    {eyes:[.096,.065,.061,.050], brow:[-.11,.32], mouth:[-.033,-.056,.188,.089,-.21], bite:'underbite', look:.018},
  capitao:    {eyes:[.094,.075,.098,.069], brow:[-.35,.42], mouth:[.015,-.060,.181,.113,-.13], bite:'fangs', look:.011},
  almirante:  {eyes:[.088,.061,.072,.052], brow:[-.46,.46], mouth:[0,-.072,.213,.139,.03], bite:'roar', look:.008},
  sucata:     {eyes:[.096,.102,.086,.099], brow:[.25,.20], mouth:[.026,-.021,.160,.072,-.28], bite:'grin', look:.021},
  matriarca:  {eyes:[.098,.042,.095,.050], brow:[-.32,.33], mouth:[.038,-.044,.159,.047,.18], bite:'smile', look:-.017},
};
function eye(p,x,y,z,rx,ry,tilt,d,look,slit=false) {
  p.ball(d.shade,x,y,z,rx*1.22,ry*1.37,.065,tilt);
  const pale=slit?0xffd96a:0xffec97;
  p.ball(pale,x,y,z+.044,rx,ry,.052,tilt);
  p.ball(0xf2b738,x+look,y-.006,z+.079,rx*.44,ry*.63,.023);
  p.ball(INK,x+look,y-.004,z+.096,rx*(slit?.20:.27),ry*.49,.014);
  p.ball(0xfff8db,x+look-.012,y+ry*.22,z+.104,rx*.17,ry*.21,.009);
}
function sculptMouth(p,id,d,expr) {
  if(!expr.mouth) return;
  const [x,y,w,h,tilt]=expr.mouth;
  const bite=expr.bite;
  const s=d.head;
  const depth=.223;
  p.ball(d.shade,x*s,y+.004,depth-.008,w*s+.023,h+.018,.079,tilt);
  p.ball(0x252b38,x*s,y,depth,w*s,h,.083,tilt);
  if(bite==='roar'||bite==='gasp'||bite==='drool'||bite==='fangs') {
    p.ball(0x9a6477,x*s+.023,y-h*.45,depth+.054,w*.49,h*.25,.028,tilt);
  }
  const open=h>.10;
  const tooth=(cx,cy,tw,th,angle,upper=true,color=BONE)=>{
    const z=depth+.075*(1-Math.abs(cx-x*s)/(.32*s));
    const pts=upper?
      [[-tw*.5,th*.37],[tw*.52,th*.40],[tw*.40,-th*.43],[-tw*.29,-th*.47]]:
      [[-tw*.48,-th*.39],[tw*.44,-th*.40],[tw*.30,th*.44],[-tw*.39,th*.34]];
    p.poly(color,cx,cy,z,pts,.031,.008,0,0,angle);
  };
  const count=(bite==='gasp'||bite==='drool')?3:5;
  for(let i=0;i<count;i++){
    if((bite==='grin'&&i===1)||(bite==='underbite'&&i===3)) continue;
    const f=(i-(count-1)/2)/(count/2);
    const cx=(x+f*w*.86)*s;
    const cy=y+h*(open?.69:.48)-Math.abs(f)*h*.24+f*w*Math.sin(tilt);
    const htooth=open?.058:.042;
    tooth(cx,cy,w*.30,htooth*(i%2?.75:1),tilt+f*.22,true,i%2?0xe9d89e:BONE);
  }
  const lowerCount=bite==='underbite'?4:bite==='smile'||bite==='grit'?1:3;
  for(let i=0;i<lowerCount;i++){
    const f=(i-(lowerCount-1)/2)/(lowerCount/2);
    const cx=(x+f*w*.65)*s;
    const cy=y-h*(open?.71:.63)+Math.abs(f)*h*.16+f*w*Math.sin(tilt);
    tooth(cx,cy,w*.31,bite==='underbite'?.071:.032,tilt-f*.16,false);
  }
  if(bite==='fangs'||bite==='roar'){
    for(const side of [-1,1]) p.rod(BONE,[(x+side*w*.70)*s,y+h*.55,depth+.063],[(x+side*w*.61)*s,y-h*.18,depth+.090],.028,.006,6);
  }
  if(bite==='drool'||bite==='roar'||id==='marujo'){
    const saliva=bite==='drool'?0xb6d855:0x74b8af;
    const sx=(x+w*.71)*s;
    p.tube(saliva,[[sx,y-.05,.292],[sx+.012,y-.13,.299],[sx-.007,y-h-.096,.286]],.014,6);
    p.ball(saliva,sx-.007,y-h-.097,.286,.018,.037,.016);
    if(bite==='drool') p.ball(saliva,x-.044,y+h*.08,.297,.038,.043,.016);
  }
}
function sculptEar(p,d,x,y,side) {
  p.ball(d.skin,x,y,-.018,.085*d.head,.122,.070,-side*.23);
  p.ball(d.shade,x+side*.012*d.head,y,.022,.052*d.head,.078,.026,-side*.23);
}
function face(p,id,d) {
  const s=d.head;
  const expr=expressions[id];
  const ca=(c,x,y,z,sx,sy,sz,rz=0)=>p.ball(c,x*s,y,z,sx*s,sy,sz,rz);
  const skull=d.robot?.27:id==='bruto'?.34:id==='ninja'?.30:.32;
  const long=['almirante','marujo','capitao','cuspidor'].includes(id);
  const jawY=long?-.012:.018;
  ca(d.skin,0,.17,0,skull,.285,.248);
  ca(d.skin,-.017,jawY,.055,id==='bruto'?.29:.25,long?.18:.154,.208,-.08);
  ca(d.shade,-.19,-.020,.139,.096,.073,.082,.3);
  ca(d.skin,.178,-.006,.147,.108,.086,.105,-.4);
  // Otto's ears sit inside the diving bell, behind its side valves.
  if(id!=='mergulhador') for (const side of [-1,1]) {
    const earx=(skull+.012)*side;
    const earY=.115+(id==='bomba'&&side<0?.035:0);
    sculptEar(p,d,earx*s,earY,side);
  }
  if (id==='ninja') {
    ca(d.coat,0,-.019,.162,.268,.128,.153);
    p.tube(d.trim,[[-.28*s,.04,.223],[-.10*s,.00,.321],[.12*s,.005,.31],[.27*s,.06,.219]],.018);
  }
  const narrow=expr.eyes[1]<.067;
  const [lW,lH,rW,rH]=expr.eyes;
  eye(p,-.129*s,.184,.206,lW*s,lH,expr.brow[0]*.37,d,expr.look,narrow);
  eye(p,.134*s,.185,.210,rW*s,rH,expr.brow[1]*.37,d,expr.look,narrow);
  const brow=d.coat===0x302d51?0x594165:id==='roqueiro'?0x4b2f56:INK;
  ca(brow,-.132,.184+lH+.042,.211,.139,.037,.060,expr.brow[0]);
  ca(brow,.132,.185+rH+.045,.210,.129,.039,.056,expr.brow[1]);
  ca(d.skin,-.006,.088,.256,.058,.073,.099,-.14);
  ca(d.shade,-.031,.047,.314,.026,.014,.012);
  sculptMouth(p,id,d,expr);
  if(id!=='ninja'){
    stitch(p,.238*s,.058,.214,.081,.083,d.shade);
    if(['mineiro','bruto','almirante','capitao'].includes(id)) {
      stitch(p,-.22*s,.155,.205,.103,-.055,d.shade);
      ca(d.shade,-.21,.025,.195,.037,.026,.022);
    }
  }
  if(id==='sprinter'||id==='roqueiro') {
    for(let i=0;i<3;i++) ca(0xb18aa4,-.223-i*.022,.041+i*.026,.198,.016,.022,.013,.3);
  }
  if(id==='cuspidor') {
    for(let i=0;i<3;i++) ca(0xabd071,.22+i*.018,.018+i*.043,.224,.018,.022,.017);
  }
  if(id==='morcego') {
    for (const side of [-1,1]) {
      p.poly(d.skin,side*.235*s,.29,-.03,[[0,-.065],[side*.16,.21],[side*.23,-.035]],.08,.025);
      p.poly(d.trim,side*.254*s,.30,.036,[[0,0],[side*.109,.136],[side*.135,-.015]],.018,.005);
    }
  }
}

function cap(p,d,color=d.coat,y=.39) {
  p.ball(color,0,y,.004,.335*d.head,.127,.262);
  p.ball(d.shade,0,y-.046,.177,.339*d.head,.035,.205);
  p.ball(d.trim,0,y+.015,.242,.076,.064,.026);
}
function tricorne(p,d,y=.38,boss=false) {
  p.ball(0x302b49,0,y,.005,.35*d.head,.145,.27);
  p.poly(d.coat,0,y+.02,.16,[[-.43,-.04],[-.34,.22],[-.17,.105],[0,.30],[.17,.105],[.34,.22],[.43,-.04],[.29,-.17],[-.29,-.17]],.09,.025);
  p.tube(d.trim,[[-.421,y-.012,.22],[-.34,y+.232,.23],[-.17,y+.13,.23],[0,y+.32,.23],[.17,y+.13,.23],[.34,y+.232,.23],[.42,y-.012,.22]],boss?.024:.017);
  p.gem(d.trim,0,y+.08,.255,.058,.075,.029);
  for (let i=-1;i<=1;i++) p.ball(BONE,i*.04,y-.034,.247,.017);
  if (boss) {
    p.poly(0xc83e83,.27,y+.12,.01,[[0,0],[-.04,.21],[.02,.39],[.14,.54],[.32,.62],[.47,.58],[.52,.45],[.45,.34],[.43,.43],[.36,.38],[.26,.23],[.17,.29],[.13,.13]],.060,.016,.08,-.13,-.16);
    p.tube(0xf180b5,[[.29,y+.14,.066],[.36,y+.33,.061],[.46,y+.49,.043],[.59,y+.64,.025],[.72,y+.64,-.005]],.024,11);
    for(let i=0;i<4;i++){
      const u=i*.073;
      p.tube(0xf080ab,[[.36+u,y+.33+u,.054],[.39+u,y+.40+u,.061],[.34+u,y+.47+u,.045]],.012,5);
    }
    p.ring(d.trim,.32,y+.17,.235,.049,.015);
    p.gem(0xe1aa69,.32,y+.17,.249,.031,.045,.027);
  }
}
// One pressure shell, with a recessed face seal and a machined front flange.
// The profile runs from the back of the bell towards the face along Z.
function divingBell(p,d) {
  const brass=0xbd8749, bronze=0x976336, gasket=0x425e65;
  const turn=(c,profile)=>{
    const points=profile.map(([r,z])=>new THREE.Vector2(r,z));
    p.add(new THREE.LatheGeometry(points,44),c,0,.18,0,Math.PI/2);
  };
  turn(bronze,[[0,-.34],[.10,-.334],[.21,-.30],[.295,-.246],[.352,-.168],
    [.381,-.082],[.386,.026],[.373,.054],[.343,.047],[.339,-.046]]);
  turn(gasket,[[.381,-.032],[.394,-.026],[.394,-.006],[.382,.004]]);
  turn(brass,[[.385,-.008],[.404,.002],[.406,.023],[.397,.033],
    [.397,.066],[.388,.079],[.343,.079],[.337,.072],[.337,.014]]);
  turn(d.trim,[[.397,.042],[.401,.046],[.401,.055],[.397,.060]]);
  turn(gasket,[[.345,.060],[.347,.081],[.341,.090],[.315,.090],[.307,.08],[.308,.005]]);
  turn(d.trim,[[.383,.076],[.380,.084],[.352,.084],[.348,.079]]);
  for(let i=0;i<10;i++){
    const a=TAU*i/10;
    bolt(p,.366*Math.sin(a),.18+.366*Math.cos(a),.092,0xf7d47c,.019);
  }
  // A pair of recessed pressure valves, with the grille captive in its lip.
  for(const s of [-1,1]){
    const cap=(c,x,r,h,sides=24)=>p.cyl(c,s*x,.17,-.076,r,r,h,0,Math.PI/2,sides);
    cap(brass,.364,.121,.089);
    cap(gasket,.404,.109,.024);
    cap(d.trim,.418,.098,.018);
    cap(gasket,.428,.079,.012);
    for(const j of [-1,0,1]){
      p.box(brass,s*.434,.17+.033*j,-.076,.009,.013,j?.141:.159);
    }
  }
  p.cyl(brass,0,.549,-.068,.098,.127,.046,0,0,24);
  p.cyl(d.trim,0,.574,-.068,.091,.095,.019,0,0,24);
  p.cyl(0x8aada7,0,.584,-.068,.063,.07,.015,0,0,24);
}
function ninjaCowl(p,d) {
  p.ball(d.coat,0,.256,-.012,.332*d.head,.209,.257);
  p.ball(0x42355d,0,.335,.08,.32*d.head,.099,.21);
  p.box(d.trim,0,.323,.246,.52,.064,.046,.02);
  p.gem(0xe3c1e6,0,.32,.282,.038,.027,.02);
}
function headgear(p,id,d) {
  switch (id) {
    case 'marujo':
      p.cyl(0xf2dfb9,0,.405,-.015,.254,.34,.13);
      p.ring(0x405a76,0,.37,-.015,.324,.033,Math.PI/2,0,0,1,.86);
      p.ball(0xe3cfa5,0,.469,-.018,.254,.040,.231);
      p.rod(d.trim,[0,.37,.30],[0,.47,.269],.014);
      p.ring(d.trim,0,.41,.304,.045,.012);
      p.tube(d.trim,[[-.066,.385,.30],[-.044,.359,.318],[0,.35,.32],[.044,.359,.318],[.066,.385,.30]],.014);
      p.ring(d.trim,-.343,.055,.071,.040,.012);
      break;
    case 'sprinter':
      cap(p,d,0xed623f,.37);
      p.ball(0xefb54a,-.02,.343,-.236,.283,.036,.23,0);
      for (const side of [-1,1]) p.box(0xffdd8b,side*.19,.396,.217,.039,.086,.023,-side*.32);
      p.ball(GOLD,0,.426,.246,.055,.041,.022);
      break;
    case 'cuspidor':
      for (let i=-2;i<=2;i++) p.ball(0xccd5af,i*.112,.386+Math.abs(i)*-.03,-.01,.082,.12,.105,i*.37);
      p.ring(INK,-.127*d.head,.183,.249,.125,.026,0,0,.04);
      p.ring(INK,.127*d.head,.183,.25,.105,.026);
      p.rod(STEEL,[-.04,.23,.277],[.045,.23,.282],.025);
      p.box(0x8aadb0,0,.018,-.238,.30,.08,.045);
      break;
    case 'escudo':
      p.ball(d.coat,0,.315,-.032,.36,.205,.28);
      p.ball(0x637a90,0,.384,-.005,.333,.139,.243);
      p.box(d.trim,0,.403,.247,.082,.13,.036);
      p.ball(INK,0,.318,.215,.35,.047,.17);
      for (const side of [-1,1]) {
        p.box(0x45576a,side*.313,.143,-.008,.11,.20,.145,-side*.12);
        bolt(p,side*.32,.14,.073);
      }
      break;
    case 'bruto':
      p.ball(0x493d43,-.09,.374,-.038,.246,.085,.208,-.12);
      p.ball(0xa14c3c,.14,.35,.015,.20,.05,.238,.11);
      p.ring(GOLD,.337,.035,.089,.054,.017);
      p.tube(INK,[[-.07,.27,.214],[-.07,.365,.211],[-.02,.42,.17]],.012);
      break;
    case 'bomba':
      cap(p,d,0xa4513d,.387);
      p.ball(0xf3b043,0,.4,.273,.099,.079,.025);
      p.poly(0x503b45,0,.4,.305,[[-.037,-.048],[.043,.014],[.012,.015],[.034,.058],[-.04,0],[-.015,0]],.012,.004);
      p.box(INK,.21,.105,.239,.1,.09,.027,-.17);
      p.ring(d.trim,.25,.108,.252,.037,.012);
      break;
    case 'medico':
      p.ball(0xd8ead9,0,.38,-.016,.319,.117,.25);
      p.poly(0xd8ead9,0,.398,.169,[[-.24,-.075],[-.19,.14],[.19,.14],[.24,-.075]],.08,.025);
      p.box(0x3eab8e,0,.414,.233,.047,.107,.018);
      p.box(0x3eab8e,0,.414,.237,.107,.047,.025);
      break;
    case 'mergulhador':
      divingBell(p,d);
      break;
    case 'roqueiro':
      for (let i=0;i<6;i++) {
        const z=.19-i*.077;
        p.rod(i%2?0xef689f:0xd54089,[0,.36,z],[.085,.69-i*.036,z-.135],.096,.008,5);
      }
      p.box(0x4b3a5b,-.25,.24,.118,.11,.22,.05,.36);
      for (let i=0;i<3;i++) p.ring(STEEL,-.322,.15-i*.051,.055,.028,.010);
      p.rod(STEEL,[.05,-.095,.276],[.11,-.095,.276],.012);
      break;
    case 'ninja':
      ninjaCowl(p,d);
      p.poly(d.trim,.24,.30,-.055,[[0,0],[.22,.045],[.37,-.08],[.24,-.054],[.09,-.088]],.024,.008,0,-.3,.07);
      p.poly(0xa650a8,.25,.28,-.055,[[0,0],[.19,-.07],[.31,-.22],[.17,-.14],[.04,-.108]],.024,.008);
      break;
    case 'geada':
      p.ball(d.coat,0,.30,-.085,.35,.25,.27);
      p.poly(d.coat,0,.34,-.06,[[-.32,-.02],[-.16,.18],[.04,.37],[.25,.22],[.33,-.02],[0,-.035]],.20,.026);
      p.tube(d.trim,[[-.31,.30,.06],[-.23,.45,.10],[.04,.55,.13],[.25,.40,.1],[.31,.27,.05]],.024);
      p.gem(0xa6ffec,.045,.52,.13,.076,.13,.060,.16);
      break;
    case 'mineiro':
      p.ball(d.trim,0,.373,-.022,.359,.175,.282);
      p.ball(0x7d5b43,0,.322,.13,.374,.043,.27);
      p.cyl(0x6c655e,0,.394,.28,.112,.112,.114,Math.PI/2);
      p.cyl(0xffd96a,0,.394,.342,.078,.078,.024,Math.PI/2);
      p.ball(0xfff4b1,0,.394,.362,.044,.044,.023);
      p.ring(0xf9d07d,0,.394,.358,.085,.016);
      break;
    case 'capitao':
      tricorne(p,d);
      p.ball(0x332b45,-.126*d.head,.184,.283,.122,.094,.03,-.15);
      p.rod(INK,[-.31,.28,.12],[.056,.12,.283],.018);
      p.ring(GOLD,.35,.05,.068,.053,.015);
      break;
    case 'almirante':
      tricorne(p,d,.395,true);
      for (let i=-2;i<=2;i++) {
        const x=i*.09;
        p.tube(d.shade,[[x,.011,.24],[x*1.2,-.16,.27],[x*1.5,-.28+.04*Math.abs(i),.19],[x*1.8,-.23,.28]],.046,8);
        p.ball(d.skin,x*1.8,-.23,.28,.055,.057,.061);
        for (const y of [-.10,-.167]) p.ball(0x9eabb2,x*1.25,y,.313,.022,.019,.013);
      }
      p.ring(d.trim,.335,.085,.045,.046,.015);
      break;
    case 'sucata':
      p.ball(0x765340,0,.36,-.025,.33,.12,.235);
      p.ring(d.trim,-.12,.185,.258,.12,.024);
      p.ring(d.trim,.12,.185,.258,.12,.024);
      p.box(0x6b5548,0,.185,.27,.075,.051,.030);
      p.rod(0x41494c,[.26,.28,-.12],[.41,.49,-.15],.022);
      p.ball(0xff784a,.41,.49,-.15,.058);
      break;
    case 'matriarca':
      p.ball(0x553c7e,0,.30,-.10,.37,.29,.264);
      p.ring(0xd5a4dc,0,.366,-.025,.32,.037,Math.PI/2);
      for (let i=-2;i<=2;i++) {
        const x=i*.133, y=.49-.045*Math.abs(i);
        p.gem(i%2?0xa47cf3:0xf1a4ea,x,y,.118,.092,.17-.025*Math.abs(i),.080,-i*.23);
        p.gem(0xe9f3fe,x,y+.02,.16,.034,.108,.031,-i*.23);
      }
      p.gem(d.trim,0,.30,.255,.07,.085,.027);
      for (const side of [-1,1]) p.gem(0xffc299,side*.34,.028,.077,.05,.093,.048,side*.15);
      break;
  }
}

function torso(p,id,d) {
  const w=d.wide;
  const big=d.big;
  const bodyY=big?1.10:1.13;
  p.ball(d.shade,0,.81,-.012,.29*w,.20,.22);
  p.ball(d.coat,0,bodyY,-.015,(big?.385:.305)*w,big?.39:.35,big?.302:.219);
  p.ball(d.coat,0,1.29,-.03,(big?.38:.31)*w,.18,big?.26:.196);
  p.cyl(d.skin,0,1.465,-.015,.108*d.head,.125*d.head,.18);
  belt(p,d,big?.76:.83);

  const surface=big?.29:.217;
  const collar=(c)=> {
    p.poly(c,-.10*w,1.365,surface,[[-.15*w,.037],[.01,.043],[.09,-.125],[-.13,-.078]],.035,.009);
    p.poly(c,.10*w,1.365,surface,[[-.01,.043],[.15*w,.037],[.13,-.078],[-.09,-.125]],.035,.009);
  };
  if (id==='marujo') {
    for (let i=0;i<3;i++) p.ball(0xebe2ba,0,1.00+i*.119,.196,.274*w,.032,.045);
    p.poly(0xd5c9a5,0,1.34,.218,[[-.28*w,.037],[.27*w,.037],[.22,-.044],[0,-.17],[-.22,-.044]],.045,.013);
    p.poly(0xaf6252,0,1.21,.274,[[-.071,.046],[.071,.046],[.045,-.056],[.078,-.18],[-.01,-.15],[-.083,-.23],[-.049,-.056]],.040,.008);
    for (const s of [-1,1]) p.ball(d.trim,s*.30*w,.95,.169,.041);
  } else if (id==='sprinter') {
    p.poly(0xffce62,0,1.155,.226,[[-.18,.16],[.13,.18],[.11,.095],[.20,.09],[-.13,-.177],[-.046,-.037],[-.12,-.04]],.025,.006);
    for (const s of [-1,1]) p.ball(0xecc49a,s*.25*w,1.11,.107,.057,.20,.096,s*.18);
    // A tiny cracked deck strapped to the backpack.
    p.ball(0x4b8792,0,1.11,-.228,.178,.365,.049,-.30);
    p.ball(0xe2bd53,0,1.25,-.274,.164,.080,.022,-.30);
    for (const s of [-1,1]) for (const y of [.9,1.30]) p.ball(0xb9b1a0,s*.12,y,-.275,.046,.046,.033);
  } else if (id==='cuspidor' || id==='medico') {
    collar(0xf0edc7);
    const under=id==='cuspidor'?0x507a79:0x599d94;
    p.poly(under,0,1.137,.238,[[-.078,.19],[.078,.19],[.047,-.20],[-.047,-.20]],.030,.008);
    for (const s of [-1,1]) {
      p.poly(0xe6e8cb,s*.15,1.01,.216,[[-.1,.06],[.1,.06],[.084,-.07],[-.084,-.07]],.036,.008);
    }
    if (id==='cuspidor') {
      for (const s of [-1,1]) {
        p.cyl(0x435963,s*.18,1.19,-.215,.094,.094,.43);
        p.cyl(0xaeef4d,s*.18,1.19,-.245,.079,.079,.31);
        p.cyl(STEEL,s*.18,1.405,-.235,.100,.100,.047);
        p.tube(0x4b4659,[[s*.18,1.43,-.23],[s*.27,1.48,-.14],[s*.28,1.36,.15]],.031,7);
      }
      p.poly(0x789f46,-.15,1.01,.242,[[-.08,0],[0,.03],[.06,-.017],[.023,-.067],[-.01,-.023]],.024,.004);
      for(let i=0;i<3;i++) p.ball(0xb2d850,-.18+i*.04,1.04-i*.03,.266,.014);
    } else {
      p.tube(0x536f7b,[[-.15,1.38,.18],[-.21,1.24,.25],[-.12,1.10,.276],[.08,1.08,.276],[.18,1.27,.24],[.12,1.38,.18]],.015,11);
      p.ring(STEEL,0,1.08,.298,.046,.012);
      p.box(0x48a98d,.145,1.20,.246,.024,.077,.023);
      p.box(0x48a98d,.145,1.20,.249,.077,.024,.025);
    }
  } else if (id==='escudo') {
    collar(0x576b83);
    p.poly(0x586a7b,0,1.14,.229,[[-.27,.17],[.27,.17],[.21,-.18],[-.21,-.18]],.065,.033);
    p.poly(0xe4a94b,0,1.13,.28,[[-.09,.08],[.09,.08],[.08,-.07],[0,-.13],[-.08,-.07]],.022,.008);
    p.poly(0x6e6c69,0,1.13,.303,[[-.05,.046],[.05,.046],[.044,-.035],[0,-.072],[-.044,-.035]],.011,.002);
    for (const s of [-1,1]) {
      p.ball(0x405467,s*.32*w,1.34,.016,.14,.144,.19);
      p.box(d.trim,s*.30*w,1.34,.194,.12,.045,.026,-s*.17);
    }
    for (let i=0;i<3;i++) p.box(INK,0,.91+i*.047,.256,.24,.013,.018);
  } else if (id==='bruto') {
    p.ball(d.skin,0,1.12,.253,.395*w,.31,.145);
    p.ball(d.shade,0,1.18,.382,.038,.027,.014);
    // Broad suspenders over a striped old work singlet.
    for (const s of [-1,1]) {
      p.tube(0x3e596a,[[s*.31*w,1.40,.16],[s*.29*w,1.31,.27],[s*.24*w,1.08,.335],[s*.19*w,.80,.247]],.079,9);
      p.box(d.trim,s*.23*w,1.03,.424,.105,.10,.042,s*.13);
      p.box(INK,s*.23*w,1.03,.45,.057,.057,.018,s*.13);
    }
    stitch(p,.16,1.21,.403,.13,-.055,d.shade);
  } else if (id==='bomba') {
    // Round keg worn as a harness, steel hoops and a conspicuous bundle.
    p.cyl(0x7a4d3e,0,1.09,-.06,.35*w,.32*w,.60,0,0,14);
    p.cyl(0x986343,0,1.07,-.06,.354*w,.35*w,.44,0,0,14);
    for (const y of [.87,1.29]) p.cyl(0x4e515d,0,y,-.06,.375*w,.375*w,.082);
    for (let i=0;i<12;i++) {
      const a=i*TAU/12;
      p.rod(0x694638,[Math.cos(a)*.355*w,.94,Math.sin(a)*.355*w-.06],[Math.cos(a)*.355*w,1.23,Math.sin(a)*.355*w-.06],.011);
    }
    for(let i=-1;i<=1;i++) {
      p.cyl(0xce504c,i*.083,1.14,.314,.046,.046,.36,0,i*.08);
      p.cyl(0xef9e57,i*.083,1.32,.314,.044,.044,.038);
    }
    p.box(INK,0,1.11,.366,.277,.067,.027,.06);
    p.tube(0x3d3b3d,[[0,1.35,.315],[.11,1.45,.36],[.23,1.41,.37]],.014,8);
    p.ball(0xffb743,.23,1.41,.37,.035);
    p.ball(0xffe8a4,.24,1.42,.38,.018);
  } else if (id==='morcego') {
    p.ball(d.skin,0,1.08,.168,.215,.28,.09);
    p.poly(d.trim,0,1.122,.261,[[-.15,.03],[-.01,.146],[.02,.06],[.12,.12],[.17,-.015],[0,-.165]],.03,.009);
    p.ball(0x433463,0,1.35,-.12,.27,.13,.13);
  } else if (id==='mergulhador') {
    p.cyl(0xb38752,0,1.37,-.012,.286,.312,.088,0,0,32);
    p.cyl(d.trim,0,1.397,-.012,.303,.305,.022,0,0,32);
    p.ball(0x7b613f,0,1.11,.2,.282,.239,.079);
    p.ring(STEEL,0,1.14,.282,.12,.033);
    p.ball(0x425e65,0,1.14,.286,.104,.104,.034);
    p.rod(d.trim,[0,1.14,.323],[.054,1.199,.323],.012);
    for(const s of [-1,1]) {
      p.cyl(0x8aada7,s*.17,1.19,-.23,.114,.126,.52);
      p.cyl(d.trim,s*.17,1.42,-.23,.124,.124,.08);
      p.tube(0x3e525d,[[s*.17,1.44,-.23],[s*.32,1.45,-.19],[s*.30,1.35,.14],[s*.20,1.22,.25]],.035,11);
    }
  } else if (id==='roqueiro') {
    collar(0x6a4a67);
    p.poly(0x93476c,0,1.12,.22,[[-.13,.20],[.13,.20],[.11,-.19],[-.11,-.19]],.027,.009);
    p.tube(0xd4c2b8,[[-.23,1.39,.14],[-.13,1.31,.253],[.02,1.13,.277],[.22,.91,.184]],.037,10);
    for (const s of [-1,1]) for(let i=0;i<3;i++) {
      p.gem(STEEL,s*(.15+i*.045),1.36-i*.046,.239,.034,.034,.030);
    }
  } else if (id==='ninja') {
    p.poly(0x504363,0,1.18,.235,[[-.25,.18],[-.09,.19],[.26,-.15],[.12,-.18]],.03,.009);
    p.poly(d.trim,0,.89,.238,[[-.27,.07],[.273,.07],[.27,-.065],[-.27,-.065]],.034,.008,.0,.0,.035);
    p.ball(0x8e56a8,.085,.89,.279,.106,.066,.048);
    p.poly(d.trim,.10,.87,.24,[[0,0],[.155,-.035],[.22,-.297],[.11,-.26]],.025,.009);
  } else if (id==='geada' || id==='matriarca') {
    const crown=id==='matriarca';
    p.cyl(d.coat,0,.63,-.014,.26*w,(crown?.52:.43)*w,.72,0,0,10);
    p.poly(crown?0x936bb9:0x547eb7,0,.71,.325,[[-.18*w,.32],[.18*w,.32],[.30*w,-.40],[.06,-.32],[0,-.40],[-.06,-.32],[-.29*w,-.4]],.036,.01);
    p.tube(d.trim,[[-.27*w,.35,.365],[-.22*w,.68,.315],[0,.99,.241],[.22*w,.68,.315],[.27*w,.35,.365]],.022);
    p.gem(crown?0xf8b0e2:0x90f4f0,0,1.16,.295,.115,.168,.058);
    for(const s of [-1,1]){
      p.gem(crown?0xcb7de2:0x72cde4,s*.31*w,1.36,0,.15,.26,.16,-s*.45);
      p.gem(d.trim,s*.39*w,1.26,.055,.09,.18,.105,-s*.71);
      if(crown) p.gem(0xab6ade,s*.38*w,.45,.04,.22,.43,.21,-s*.20);
    }
  } else if (id==='mineiro') {
    p.ball(0x607180,0,1.07,.19,.281*w,.25,.09);
    for (const s of [-1,1]) {
      p.tube(d.trim,[[s*.29,1.43,.09],[s*.22,1.24,.218],[s*.18,1.05,.27]],.039,8);
      p.box(0x556271,s*.17,1.04,.30,.091,.075,.031);
      for(let i=0;i<3;i++) p.box(0x77737b,s*.16,.91-i*.041,.28,.11,.018,.025);
    }
  } else if (id==='capitao' || id==='almirante') {
    collar(d.trim);
    for (const s of [-1,1]) {
      p.poly(0x352d51,s*.18*w,1.12,surface,[[-.13,.21],[.13,.20],[.09,-.30],[-.10,-.27]],.043,.008,-.03);
      for(let i=0;i<3;i++) p.ball(d.trim,s*.11*w,1.17-i*.12,surface+.055,.034,.034,.025);
      p.ball(d.trim,s*.35*w,1.37,.006,.14,.082,.18);
      for(let i=0;i<4;i++) p.rod(0xe5bd70,[s*(.29*w+i*.028),1.355,.178],[s*(.29*w+i*.028),1.24,.190],.016);
      if(id==='almirante') {
        p.tube(d.trim,[[s*.31*w,1.34,.242],[s*.25*w,1.24,.292],[s*.24*w,1.06,.324],[s*.31*w,.88,.264]],.018,8);
        p.tube(0xdeb56e,[[s*.32*w,1.34,.195],[s*.32*w,1.19,.206],[s*.38*w,1.15,.169]],.018,6);
        p.gem(0xf8d882,s*.26*w,1.205,.343,.045,.052,.031,s*.25);
        p.tube(d.skin,[[s*.27*w,.88,.02],[s*.49*w,.64,.081],[s*.56*w,.24,.146],[s*.77*w,.21,.25],[s*.79*w,.32,.34]],.068,13);
        p.tube(d.shade,[[s*.30*w,.80,-.07],[s*.51*w,.61,-.18],[s*.65*w,.20,-.1],[s*.84*w,.21,.08]],.064,11);
        for(let i=0;i<3;i++) p.ball(0x91aeb2,s*(.52*w+i*.07),.29+.07*i,.215,.028,.033,.017);
      }
    }
    p.tube(d.trim,[[-.32*w,1.25,surface+.02],[-.17*w,1.11,surface+.07],[0,1.07,surface+.08],[.15*w,1.11,surface+.07]],.024);
    p.gem(0xdb6d8f,0,1.05,surface+.13,.055,.081,.027);
  } else if (d.robot) {
    p.box(0x424d5b,0,1.08,-.024,1.18,.59,.61);
    p.ball(0x79858a,0,1.33,-.022,.62,.174,.337);
    p.box(0x82999b,-.31,1.13,.299,.43,.37,.085,-.038);
    p.box(0x69767f,.32,1.12,.30,.45,.34,.087,.03);
    p.box(0x534d54,0,1.09,.345,.26,.39,.077);
    p.ring(d.trim,0,1.12,.4,.112,.027);
    p.ball(0xea7940,0,1.12,.417,.078,.078,.026);
    p.ball(0xffd06d,0,1.12,.437,.048,.048,.013);
    for(const side of [-1,1]){
      for(let i=0;i<3;i++) p.box(0xe3b049,side*.308,.98+i*.105,.356,.30,.05,.017,-side*.36);
      bolt(p,side*.52,1.32,.34,d.trim,.05);
      bolt(p,side*.52,.88,.34,d.trim,.05);
      p.cyl(0x4e5a5f,side*.46,1.3,-.32,.087,.105,.36);
      p.cyl(0x9a7a5b,side*.46,1.48,-.32,.12,.12,.058);
      p.ball(0x252f40,side*.46,1.51,-.32,.07,.023,.07);
      p.rod(d.trim,[side*.39,1.42,.24],[side*.39,1.52,.23],.058);
    }
    p.ring(0xe3ac4b,0,1.44,-.025,.32,.041,Math.PI/2);
  }
  if (!['bruto','bomba','sucata','geada','matriarca'].includes(id)) {
    stitch(p,-.21*w,.96,.193,.075,.085,0x5d5260);
  }
}

function upperArm(p,id,d,side) {
  const r=d.big?.175:.108;
  if(d.robot){
    p.ball(0x596875,0,-.03,0,.23,.21,.21);
    p.cyl(0x414b54,0,-.20,0,.12,.145,.28);
    p.ball(0x647981,0,-.345,0,.155,.155,.153);
    bolt(p,side*.13,-.27,.16,GOLD,.038);
    return;
  }
  p.ball(d.coat,0,-.07,0,r*1.26,.18,r*1.15);
  p.rod(d.coat,[0,-.04,0],[side*.018,-.26,.028],r*1.13,r*.87);
  p.ball(id==='roqueiro'||id==='sprinter'||id==='bruto'?d.skin:d.shade,side*.018,-.27,.04,r,.11,r);
  if(id==='marujo') {
    for(let i=0;i<2;i++) p.ring(0xecd9aa,0,-.13-i*.065,.008,r*.97,.016,Math.PI/2);
  } else if(id==='roqueiro') {
    for(let i=-1;i<=1;i++) p.rod(STEEL,[i*.08,.018,-.03],[i*.105,.105,-.06],.027,.003,6);
  } else if(id==='sprinter') {
    p.ball(0xecd6b4,0,-.18,.074,r*.90,.052,.076,side*.15);
  } else if(id==='almirante') {
    p.ring(d.trim,0,-.12,0,r*1.07,.023,Math.PI/2);
    p.gem(d.trim,0,-.05,.173,.058,.063,.030);
  }
}
function lowerArm(p,id,d,side) {
  const r=d.big?.175:.108;
  const end=d.big?-.55:-.50;
  if(d.robot){
    p.box(0x79878b,0,-.44,.018,.34,.34,.32,side*.05);
    p.box(d.trim,0,-.39,.189,.244,.096,.037);
    p.box(0x3f4b58,0,-.55,.033,.36,.36,.35);
    for(let i=-1;i<=1;i++){
      p.box(0x929d9b,i*.11,-.74,.058,.09,.16,.18,0,.10);
      p.box(STEEL,i*.11,-.59,.216,.095,.13,.048);
    }
    return;
  }
  p.rod(d.skin,[side*.018,-.28,.03],[side*.013,end+.045,.085],r*.87,r*.68);
  const glove=['bruto','escudo','mergulhador','mineiro','ninja'].includes(id);
  const c=glove?(id==='bruto'?0xad5c45:d.shoe):d.skin;
  p.ball(c,side*.012,end,.093,r*(d.big?1.4:1.02),r*(d.big?1.26:1.1),r*1.06);
  const grip=side===1?['marujo','cuspidor','bomba','medico','mergulhador','ninja','geada','matriarca','mineiro','capitao','almirante'].includes(id):['escudo','roqueiro','ninja','capitao','matriarca','almirante'].includes(id);
  for(let i=0;i<3;i++) {
    p.ball(c,side*.012+(i-1)*r*.54,end-(grip?.027:.055),grip?.19:.13,r*.37,r*(grip?.43:.58),r*.63);
    if(!glove&&!grip) p.ball(d.shade,side*.012+(i-1)*r*.54,end-.088,.176,r*.19,.025,.012);
  }
  p.ball(glove?c:d.shade,-side*r*.71,end+.026,grip?.175:.14,r*.44,.081,r*.49);
  if(glove||['sprinter','roqueiro','capitao','almirante','geada','matriarca'].includes(id)){
    p.cyl(id==='bruto'?0x584745:d.trim,side*.012,end+.13,.055,r*1.13,r*1.11,.065);
    if(id==='bruto') for(let i=0;i<3;i++) p.ball(0xd88358,(i-1)*r*.60,end-.04,.22,r*.32,r*.35,r*.27);
    if(id==='roqueiro') for(let i=0;i<3;i++) p.gem(STEEL,(i-1)*r*.6,end+.13,.17,.028,.028,.028);
    if(id==='almirante') p.cyl(0x524471,side*.012,end+.075,.061,r*1.19,r*1.19,.036);
    if(id==='sprinter') p.ring(0xbc4e48,side*.012,end+.122,.055,r*.95,.022,Math.PI/2);
  }
  if(side===1) rightWeapon(p,id,d,end);
  if(side===-1) leftWeapon(p,id,d,end);
}

function staff(p,d,x,y,z,crystal) {
  p.rod(0x625176,[x,y-.41,z],[x,y+.64,z],.033,.04);
  p.rod(0xb5a3a1,[x,y+.49,z],[x,y+.66,z],.058,.061);
  p.ring(d.trim,x,y+.75,z,.115,.025);
  p.gem(crystal,x,y+.77,z,.100,.194,.083,.06);
  p.gem(0xe8f8ee,x+.024,y+.802,z+.039,.033,.099,.025);
}
function rightWeapon(p,id,d,y) {
  if(id==='marujo') {
    p.rod(0x8c5e43,[.027,y-.32,.13],[.027,y+.21,.13],.031);
    p.box(0x7b96a2,.027,y-.37,.13,.26,.088,.077);
    p.ring(0x8ea6aa,.027,y+.25,.13,.06,.017);
    p.tube(STEEL,[[-.24,y-.27,.13],[-.19,y-.40,.13],[.027,y-.46,.13],[.243,y-.40,.13],[.29,y-.27,.13]],.034,12);
    for(const s of [-1,1]) p.poly(STEEL,s*.25,y-.27,.13,[[0,.10],[-.072,-.024],[.069,-.024]],.048,.007);
  } else if(id==='cuspidor'){
    p.ball(0xb9d957,.028,y-.016,.24,.12,.13,.11);
    p.cyl(0x647879,.028,y+.12,.24,.067,.044,.067);
    p.cyl(0xb4c3a2,.028,y+.16,.24,.074,.074,.03);
    p.ball(0xe3ed70,.058,y+.013,.325,.032,.043,.015);
    p.tube(0x92b94c,[[.0,y-.1,.24],[-.018,y-.20,.28],[.035,y-.18,.30]],.018);
  } else if(id==='bomba'){
    p.cyl(0xc44e43,.006,y,.25,.075,.075,.28,Math.PI/2+.1);
    p.cyl(0xeab55a,.006,y,.40,.072,.072,.048,Math.PI/2+.1);
    p.tube(0x3c3b42,[[.006,y,.424],[.065,y+.07,.45],[.10,y+.09,.45]],.014,7);
    p.ball(0xffb743,.10,y+.09,.45,.033);
  } else if(id==='medico'){
    p.rod(0x61a9a0,[.02,y-.13,.13],[.02,y+.10,.42],.032,.042);
    p.rod(0xcfe0c4,[.02,y+.02,.28],[.02,y+.18,.49],.074,.070);
    p.rod(STEEL,[.02,y+.21,.52],[.02,y+.28,.62],.025,.004);
    p.ring(STEEL,.02,y+.12,.42,.059,.015,-.65);
    p.rod(0x61d5ae,[.02,y+.07,.33],[.02,y+.16,.45],.060);
  } else if(id==='mergulhador'){
    p.rod(0x7b593d,[.015,y+.02,-.17],[.015,y+.02,.56],.058,.052);
    p.rod(STEEL,[.015,y+.07,.02],[.015,y+.07,.71],.029,.024);
    p.box(0x9d7b43,.015,y+.025,.077,.148,.13,.33);
    p.rod(d.trim,[.015,y+.07,.40],[.015,y+.07,.56],.042);
    p.rod(0xc2d3cf,[.015,y+.07,.65],[.015,y+.07,.91],.079,.004,4);
    p.rod(STEEL,[.015,y+.07,.72],[.105,y+.07,.59],.023,.006,5);
    p.rod(STEEL,[.015,y+.07,.72],[-.075,y+.07,.59],.023,.006,5);
  } else if(id==='ninja'){
    p.rod(0x805c7d,[0,y+.12,.126],[0,y-.12,.126],.037);
    p.rod(d.trim,[-.095,y-.14,.126],[.095,y-.14,.126],.027);
    p.poly(0xa5bdc9,0,y-.16,.14,[[-.045,0],[.045,0],[.08,-.28],[.005,-.45],[-.051,-.31]],.035,.008);
    p.poly(0xe0e3d1,0,y-.16,.163,[[.025,0],[.045,0],[.08,-.28],[.005,-.45],[.038,-.26]],.008,.002);
  } else if(id==='geada'||id==='matriarca'){
    staff(p,d,.014,y,.177,id==='geada'?0x77e3f6:0xea94f1);
    if(id==='matriarca') {
      for(const s of [-1,1]){
        p.tube(0xa578b7,[[.014,y+.45,.18],[s*.19,y+.60,.17],[s*.21,y+.87,.16],[s*.10,y+1.,.17]],.028,9);
        p.gem(0xcba5fa,s*.21,y+.88,.17,.048,.11,.057);
      }
    }
  } else if(id==='mineiro'){
    p.cyl(0x5f626d,0,y,.25,.158,.158,.24,Math.PI/2);
    p.cyl(d.trim,0,y,.39,.174,.174,.065,Math.PI/2);
    p.rod(0x9fabb1,[0,y,.42],[0,y,.85],.149,.012,10);
    const points=[];
    for(let i=0;i<20;i++){
      const f=i/19, ang=f*TAU*2.35, radius=.145*(1-f)+.012;
      points.push([Math.cos(ang)*radius,y+Math.sin(ang)*radius,.42+f*.41]);
    }
    p.tube(0x5d6672,points,.032,26);
    p.rod(d.trim,[0,y,.035],[0,y,.20],.037);
  } else if(id==='capitao'){
    p.rod(0x6b5046,[0,y+.12,.13],[0,y-.13,.13],.045);
    p.tube(d.trim,[[-.045,y+.10,.13],[-.145,y+.02,.13],[-.12,y-.15,.13],[0,y-.19,.13],[.1,y-.13,.13]],.024,10);
    p.poly(0xacbfc5,0,y+.15,.13,[[0,0],[-.035,.16],[-.045,.38],[.055,.57],[.052,.38],[.02,.18],[.055,0]],.045,.009);
  } else if(id==='almirante') {
    // Stubby naval cannon integrated into the oversized gauntlet.
    p.cyl(0x484659,0,y,.19,.194,.19,.50,Math.PI/2);
    p.cyl(0xd4aa65,0,y,.41,.199,.199,.075,Math.PI/2);
    p.cyl(0x637481,0,y,.52,.172,.205,.23,Math.PI/2);
    p.ring(GOLD,0,y,.65,.171,.039);
    p.ball(INK,0,y,.654,.125,.125,.024);
    p.ring(0x6d5f67,0,y,.10,.195,.036);
    for(let i=0;i<6;i++) bolt(p,.171*Math.cos(i*TAU/6),y+.171*Math.sin(i*TAU/6),.667,GOLD,.021);
  }
}
function leftWeapon(p,id,d,y) {
  if(id==='escudo'){
    // Weathered octagonal utility sign, with original diagonal crest.
    const corners=Array.from({length:8},(_,i)=>[.368*Math.cos((i+.5)*TAU/8),.39*Math.sin((i+.5)*TAU/8)]);
    p.poly(0x415262,0,y+.14,.258,corners,.10,.025);
    p.poly(0xd7be7d,0,y+.14,.337,corners.map(([x,y])=>[x*.94,y*.94]),.028,.012);
    p.poly(0xb2554f,0,y+.14,.36,corners.map(([x,y])=>[x*.83,y*.83]),.026,.009);
    p.poly(0xf3dbae,0,y+.14,.385,[[-.20,.18],[-.10,.22],[.23,-.14],[.12,-.22]],.013,.004);
    for(let i=0;i<8;i++) {
      const a=(i+.5)*TAU/8;
      bolt(p,.30*Math.cos(a),y+.14+.33*Math.sin(a),.389,0x7f8b8c,.020);
    }
    stitch(p,-.1,y+.27,.393,.12,-.037,0x8b474b);
  } else if(id==='roqueiro'){
    p.poly(0x422a4f,.19,y+.12,.19,[[-.15,.16],[-.23,.25],[-.24,-.04],[-.05,-.16],[.15,-.14],[.27,.03],[.16,.22],[.05,.09]],.10,.022,0,0,-.16);
    p.poly(0xe45b9c,.19,y+.12,.253,[[-.13,.15],[-.19,.21],[-.20,-.035],[-.03,-.13],[.125,-.11],[.23,.03],[.14,.17],[.045,.065]],.033,.012,0,0,-.16);
    p.rod(0x9f775c,[.22,y+.16,.26],[.63,y+.59,.24],.054,.041);
    p.rod(0x62515b,[.22,y+.16,.315],[.63,y+.59,.285],.033,.035);
    p.box(d.trim,.659,y+.614,.26,.13,.16,.075,-.54);
    for(let i=0;i<5;i++){
      const f=i*.09;
      p.rod(STEEL,[.24+f,y+.14+f,.346],[.183+f,y+.20+f,.346],.008);
    }
    for(let i=-1;i<=1;i++) p.rod(BONE,[.14+i*.027,y+.043,.311],[.62+i*.027,y+.59,.31],.004);
    p.box(INK,.19,y+.11,.31,.103,.050,.024,-.77);
    p.ball(STEEL,.305,y+.016,.31,.025);
  } else if(id==='ninja'){
    p.rod(0x805c7d,[.0,y+.12,.126],[.0,y-.12,.126],.037);
    p.rod(d.trim,[-.09,y-.14,.126],[.09,y-.14,.126],.025);
    p.poly(0xb0bfca,0,y-.15,.136,[[-.045,0],[.045,0],[.076,-.25],[.005,-.42],[-.051,-.30]],.035,.008);
  } else if(id==='capitao') {
    p.ring(GOLD,0,y-.08,.159,.05,.019);
    p.tube(0xabc4c6,[[0,y-.11,.15],[0,y-.21,.15],[-.09,y-.26,.15],[-.16,y-.19,.15],[-.12,y-.10,.15]],.032,11);
  } else if(id==='matriarca') {
    p.ring(d.trim,0,y-.09,.17,.11,.023,0,0,.15);
    p.gem(0xf4b4e9,0,y-.09,.19,.08,.12,.08);
    p.gem(0xc8a8f4,0,y-.24,.19,.037,.08,.038);
  } else if(id==='almirante') {
    p.ring(d.trim,0,y-.05,.16,.078,.025);
    p.tube(STEEL,[[0,y-.11,.16],[0,y-.28,.16],[-.14,y-.35,.16],[-.24,y-.26,.16],[-.18,y-.12,.16]],.050,12);
  }
}

function leg(p,id,d,side) {
  if(d.robot) {
    p.box(0x4c5664,0,-.16,0,.32,.32,.30);
    p.cyl(0x778c90,0,-.34,0,.182,.182,.14,Math.PI/2);
    p.cyl(d.trim,0,-.34,.090,.112,.112,.063,Math.PI/2);
    p.box(0x869393,0,-.50,.005,.35,.27,.33,side*.035);
    p.box(0x5c6d79,0,-.50,.18,.25,.11,.043);
    p.box(0x37434d,0,-.71,.080,.44,.19,.52);
    p.box(0x788588,0,-.667,.125,.40,.105,.32);
    bolt(p,0,-.35,.135,0x485460,.042);
    for(let i=-1;i<=1;i++) p.box(0x9d9382,i*.12,-.72,.34,.055,.10,.042);
    return;
  }
  const r=d.big?.17:.116;
  const pants=['bomba','mineiro','bruto','mergulhador','marujo'].includes(id)?0x55626e:d.coat;
  const shoe=d.shoe;
  const upper=id==='sprinter'?-.27:-.35;
  p.rod(pants,[0,.015,0],[side*.014,upper,.015],r*1.1,r*.88);
  p.ball(pants,side*.013,upper,.018,r*.91,r*.89,r*.91);
  if(id==='sprinter'||id==='morcego') {
    p.rod(d.skin,[side*.014,upper,.018],[side*.020,-.61,.025],r*.74,r*.60);
    p.cyl(d.trim,side*.02,-.59,.026,.087,.091,.06);
  } else {
    p.rod(pants,[side*.014,upper,.018],[side*.015,-.63,.025],r*.85,r*.67);
  }
  if(['escudo','mergulhador','mineiro','bruto'].includes(id)){
    p.ball(id==='bruto'?0x4a5865:0x677987,side*.012,-.40,.083,r*.91,.103,.064);
    p.box(d.trim,side*.01,-.403,.141,r,.029,.018,side*.08);
  }
  p.ball(shoe,0,-.694,.105,r*1.22,.106,.202,side*.025);
  p.ball(shoe,0,-.625,.015,r*1.04,.137,.116);
  p.ball(id==='sprinter'?0xe9c4a1:0x303b47,0,-.77,.102,r*1.27,.034,.209);
  if(id==='sprinter') {
    p.ball(0xe87851,0,-.684,.154,r*1.14,.082,.142);
    p.ball(0xffe2a6,0,-.68,.263,r*.97,.044,.056);
    for(let i=0;i<3;i++) p.box(0xece1b3,0,-.627-i*.018,.11+i*.037,r*.85,.022,.024,side*.05);
  } else if(id==='mergulhador'){
    p.poly(0x536f70,0,-.753,.245,[[-r*1.33,-.03],[r*1.33,-.03],[r*1.05,.03],[-r*1.05,.03]],.22,.014,Math.PI/2);
    for(let i=-1;i<=1;i++) p.box(0x819796,i*.077,-.709,.25,.025,.023,.12);
  } else {
    p.box(0x98704e,0,-.635,.084,r*1.5,.054,.036,side*.03);
    p.box(d.trim,0,-.634,.109,r*.52,.048,.018);
  }
}

function ghostTail(p,id,d) {
  const c=id==='matriarca'?0x8460b4:0xa3c9c1;
  p.ball(c,0,-.19,-.025,.24,.26,.20);
  p.rod(c,[0,-.22,-.015],[.08,-.43,-.13],.22,.13);
  p.rod(c,[.08,-.43,-.13],[.22,-.55,-.24],.14,.06);
  p.ball(c,.22,-.55,-.24,.071,.074,.075,-.39);
  p.rod(c,[.22,-.55,-.24],[.29,-.48,-.33],.065,.006,9);
  p.gem(id==='matriarca'?0xc17be7:0x70d5bb,-.20,-.27,.14,.032,.11,.025,-.30);
}
function wing(p,side) {
  const pts=[[0,0],[.20,.37],[.52,.47],[.88,.34],[.74,.15],[.64,-.16],[.44,-.07],[.31,-.30],[.17,-.16],[.03,-.21]].map(([x,y])=>[side*x,y]);
  p.poly(0x593c77,0,0,0,pts,.052,.025);
  const inner=[[.14,.025],[.24,.30],[.52,.39],[.79,.30],[.67,.12],[.59,-.08],[.44,-.01],[.32,-.225],[.19,-.12]].map(([x,y])=>[side*x,y]);
  p.poly(0x8764a5,0,0,.036,inner,.012,.006);
  for(const [x,y] of [[.89,.34],[.64,-.16],[.31,-.30]]) {
    p.tube(0x453466,[[0,-.015,.045],[side*x*.35,.27,.055],[side*x,.06+y,.05],[side*x,y,.036]],.025,10);
  }
  p.gem(0xe5a5c2,side*.52,.42,.038,.047,.10,.044,-side*.42);
  p.ball(0x77598f,side*.06,.02,.025,.097,.12,.084);
}
function cape(p,id,d) {
  const w=d.wide;
  const big=id==='almirante'||id==='matriarca';
  const main=id==='matriarca'?0x6b3b96:0x773b65;
  const edge=id==='matriarca'?0xe59bdc:d.trim;
  const pts=[[-.26*w,0],[.26*w,0],[.39*w,-.59], [.21*w,-.76],[0,-.65],[-.20*w,-.79],[-.40*w,-.60]];
  p.poly(main,0,0,0,pts,.055,.014,0,0,0);
  p.poly(id==='matriarca'?0x4b346f:0x45273f,0,-.005,-.039,pts.map(([x,y])=>[x*.91,y*.94]),.021,.006);
  for(const s of [-1,1]) p.tube(edge,[[s*.25*w,0,.006],[s*.31*w,-.40,.007],[s*.38*w,-.59,.006],[s*.21*w,-.75,.006]],.018);
  if(big) p.gem(edge,0,-.34,-.056,.105,.15,.022);
}

function sculpt(id,d) {
  const pieces={};
  const add=(name,position,draw,parent='upper',pivot=null) => {
    const part=new Sculpture();
    draw(part);
    const geometry=part.finish();
    if(geometry&&pivot) geometry.translate(-pivot[0],-pivot[1],-pivot[2]);
    pieces[name]={geometry,position,parent};
  };
  const hip=.80;
  add('body',[0,-hip,0],p=>torso(p,id,d));
  add('head',[0,1.55-hip,.028],p=>{face(p,id,d); headgear(p,id,d);});
  const ax=(d.big?.34:.295)*d.wide;
  for(const side of [-1,1]){
    const name=side===1?'right':'left';
    const elbow=d.robot?[0,-.345,0]:[side*.018,-.27,.036];
    add(name,[side*ax,1.36-hip,0],p=>upperArm(p,id,d,side));
    add(name+'Fore',elbow,p=>lowerArm(p,id,d,side),name,elbow);
  }
  if(d.ghost){
    add('tail',[0,.79,-.018],p=>ghostTail(p,id,d),'bodyRig');
  } else {
    const x=(d.big?.22:.17)*d.wide;
    add('legR',[x,.802,0],p=>leg(p,id,d,1),'bodyRig');
    add('legL',[-x,.802,0],p=>leg(p,id,d,-1),'bodyRig');
  }
  if(d.wings) {
    add('wingR',[.17,1.35-hip,-.10],p=>wing(p,1));
    add('wingL',[-.17,1.35-hip,-.10],p=>wing(p,-1));
  }
  if(['capitao','almirante','matriarca','geada'].includes(id)) {
    add('cape',[0,1.43-hip,-(d.big?.26:.21)],p=>cape(p,id,d));
  }
  return pieces;
}

const stance = {
  // lean, tilt, right shoulder, left shoulder, right elbow, left elbow.
  marujo:      [.19,-.06,-.11,-.34,-.24,-.65],
  sprinter:    [.31,.06,-.43,.36,-.98,-1.06],
  cuspidor:    [.21,-.07,-.25,-.26,-.66,-.42],
  escudo:      [.12,.025,.13,.10,-.33,-.26],
  bruto:       [.23,.015,-.36,-.34,-.63,-.56],
  bomba:       [.22,-.05,-.24,-.28,-.65,-.44],
  medico:      [.09,.05,-.20,-.22,-.54,-.35],
  morcego:     [.19,.01,-.34,-.27,-.70,-.57],
  mergulhador: [.13,.02,.15,-.25,-.34,-.44],
  roqueiro:    [-.07,-.12,-.20,-.29,-.38,-.22],
  ninja:       [.28,.045,-.52,-.36,-.35,-.59],
  geada:       [.08,-.07,.08,-.24,-.19,-.47],
  mineiro:     [.20,.065,.08,-.34,-.30,-.48],
  capitao:     [.12,-.06,-.28,-.31,-.52,-.51],
  almirante:   [.20,.025,.12,-.45,-.25,-.64],
  sucata:      [.10,0,-.22,-.22,-.37,-.37],
  matriarca:   [-.02,.035,-.03,-.32,-.08,-.49],
};

export function makeZombie(id) {
  const key = Object.hasOwn(roster,id) ? id : 'marujo';
  const d = roster[key];
  materials();
  if(!sculptCache.has(key)) sculptCache.set(key,sculpt(key,d));
  const source=sculptCache.get(key);
  const root=new THREE.Group();
  root.name=key;
  const rig=new THREE.Group();
  const body=new THREE.Group();
  const upper=new THREE.Group();
  upper.position.y=.80;
  body.add(upper);
  rig.scale.setScalar(d.height/2);
  root.add(rig);
  rig.add(body);
  const parts={};
  for(const [name,part] of Object.entries(source)){
    if(!part.geometry) continue;
    const mesh=new THREE.Mesh(part.geometry,normalMaterial);
    mesh.position.set(...part.position);
    mesh.name=name;
    // Shadows are provided by the scene's shared contact shadow objects.
    const parent=part.parent==='upper'?upper:part.parent==='bodyRig'?body:parts[part.parent];
    parent.add(mesh);
    parts[name]=mesh;
  }
  const phase=Math.random()*TAU;
  let gait=phase;
  let lastHurt=-1;
  const big=d.big;
  const agile=key==='sprinter'||key==='ninja';
  const aimed=['mergulhador','mineiro','almirante'].includes(key);
  const caster=['geada','matriarca'].includes(key);
  const heavy=key==='bruto'||key==='sucata';
  const [lean,tilt,rightRest,leftRest,rightBend,leftBend]=stance[key];
  const animate=(t,dt,state={})=>{
    const move=state.move||0, attack=state.attack||0, hurt=state.hurt||0;
    const dead=state.dead||0, special=state.special||0;
    const alive=1-dead;
    const idle=t*2.6+phase;
    const cadence=agile?12.0:big?6.0:8.5;
    gait+=Math.min(Math.max(dt,0),.15)*cadence*move;
    const step=Math.sin(gait)*move*alive;
    const bounce=Math.abs(Math.cos(gait))*move*alive;
    const idleBob=Math.sin(idle)*.017;
    const stride=agile?.86:big?.39:.57;
    const recoil=hurt*.19;
    rig.position.y=Math.sin(dead*Math.PI)*.045*d.height;
    rig.rotation.x=-dead*dead*1.50;
    rig.rotation.z=dead*.17;
    body.position.y=(idleBob+bounce*(big?.062:.072)-.024*(agile?1:0))*alive;
    if(d.ghost) body.position.y=(.09+.05*Math.sin(idle))*alive;
    if(d.wings) body.position.y=(.04+.05*Math.sin(t*8+phase))*alive;
    body.rotation.z=(step*(big?.042:.06)+Math.sin(idle*.57)*.014)*alive;
    upper.rotation.set((lean+Math.sin(idle)*.035+move*(agile?.13:.048)+attack*.11-recoil)*alive,
      (Math.sin(idle*.45)*.05+step*.11+attack*.12)*alive,
      (tilt+step*.035+Math.sin(idle*.67)*.018)*alive);
    const head=parts.head;
    const headTilt=key==='roqueiro'?.16:key==='marujo'?-.13:key==='bomba'?.10:key==='cuspidor'?-.08:0;
    head.rotation.y=(Math.sin(idle*.52)*.09+step*.09+attack*.10)*alive;
    head.rotation.z=(headTilt+Math.sin(idle*.61)*.045-step*.06+hurt*.11)*alive;
    head.rotation.x=(-lean*.52+Math.sin(idle)*.038+attack*.10-recoil)*alive;
    head.position.y=.75-.018*move+special*.045;
    head.position.z=.028+lean*.10;

    // The hand and equipment share the forearm's geometry, making the grip
    // rigid through the elbow movement. Attacks start at the resting pose.
    const idleReach=Math.sin(idle)*.07;
    const walkSwing=agile?.78:big?.32:.55;
    let rX=rightRest-walkSwing*step-1.03*attack-.48*special+recoil+idleReach;
    let lX=leftRest+walkSwing*step-.62*attack-.37*special+recoil-idleReach;
    let rZ=heavy?.17:-.08, lZ=heavy?-.17:.08;
    let rY=-.18*attack, lY=.14*attack;
    let rB=rightBend+.37*attack-.22*special;
    let lB=leftBend+.20*attack-.16*special;
    if(aimed) {
      // Keep the cannon, drill and harpoon pointed down the line of fire.
      rX=rightRest-.24*step-.14*attack+.22*hurt;
      rB=rightBend+.12*step+.09*attack;
      rZ=.02-.07*special;
      rY=-.06*attack;
    } else if(key==='escudo') {
      lX=.14-.20*attack-.07*special+.10*step;
      lB=-.26+.08*attack-.06*special;
      lZ=.05;
      lY=.08*attack;
    } else if(key==='roqueiro') {
      const strum=Math.sin(t*17+phase)*(.09+.19*Math.max(attack,special));
      rX=-.22+strum; rB=-.48-.09*strum; rZ=-.56; rY=.10;
      lX=-.28-.033*Math.sin(idle); lB=-.20; lZ=.20; lY=.02;
    } else if(heavy) {
      rZ=.20+.14*attack;
      lZ=-.20-.14*attack;
      lX-=.50*attack;
      rB-=.12*attack;
    } else if(key==='ninja') {
      rZ=.15+.56*attack;
      lZ=-.19-.57*attack;
      rY=-.25-.30*attack;
      lY=.23+.22*attack;
      upper.rotation.y-=.40*attack;
    } else if(caster) {
      rX=rightRest-.23*attack-.16*special;
      rB=rightBend-.14*attack;
      rZ=.13+.20*special;
      lZ=-.13-.30*special;
      lX-=.31*special;
    } else if(key==='sprinter'){
      rZ=-.14; lZ=.14;
      rB-=.11*step; lB+=.11*step;
    } else if(key==='marujo'){
      lZ=-.17-.14*attack;
      lX-=.16*attack;
    }
    parts.right.rotation.set(rX*alive,rY*alive,rZ);
    parts.left.rotation.set(lX*alive,lY*alive,lZ);
    parts.rightFore.rotation.x=rB*alive;
    parts.leftFore.rotation.x=lB*alive;
    if(parts.legR){
      const spread=key==='ninja'||heavy?.16:key==='roqueiro'||key==='almirante'?.10:.065;
      const stagger=agile?.20:key==='marujo'||key==='capitao'?.12:.058;
      parts.legR.rotation.x=-(step*stride+stagger*(1-move)*alive);
      parts.legL.rotation.x=step*stride+stagger*.75*(1-move)*alive;
      parts.legR.rotation.z=spread+.14*dead;
      parts.legL.rotation.z=-spread-.14*dead;
      parts.legR.rotation.y=-.075;
      parts.legL.rotation.y=.075;
    }
    if(parts.tail) {
      parts.tail.rotation.x=.13+.13*Math.sin(idle)+move*.30;
      parts.tail.rotation.z=.14*Math.sin(idle*.78);
    }
    if(parts.wingR) {
      const flap=Math.sin(t*(move?17:12)+phase);
      parts.wingR.rotation.z= .40*flap+.08-.95*dead;
      parts.wingL.rotation.z=-.40*flap-.08+.95*dead;
      parts.wingR.rotation.y=.28*Math.cos(t*(move?17:12)+phase)+.16;
      parts.wingL.rotation.y=-parts.wingR.rotation.y;
    }
    if(parts.cape){
      parts.cape.rotation.x=move*.30+Math.sin(t*5+phase)*.10+special*.14;
      parts.cape.rotation.z=.04*Math.sin(t*4+phase)+step*.08;
    }
    const hurtLevel=hurt>.67?3:hurt>.37?2:hurt>.12?1:0;
    if(hurtLevel!==lastHurt) {
      const material=hurtLevel?hurtMaterials[hurtLevel-1]:normalMaterial;
      for(const mesh of Object.values(parts)) mesh.material=material;
      lastHurt=hurtLevel;
    }
  };
  animate(0,0,{});
  return {root,animate};
}

export function disposeZombies(){
  for(const parts of sculptCache.values()) {
    for(const part of Object.values(parts)) part.geometry?.dispose();
  }
  sculptCache.clear();
  normalMaterial?.dispose();
  for(const m of hurtMaterials) m.dispose();
  normalMaterial=undefined;
  hurtMaterials=[];
}
