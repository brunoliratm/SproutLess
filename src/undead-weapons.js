import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

const cache = new Map();
const materials = new Map();
const PI = Math.PI;
const BRASS = 0xc9934d, GOLD = 0xffd078, PATINA = 0x806746;
const IRON = 0x49515d, STEEL = 0x9db0b0, INK = 0x283241;

function material(name = 'normal') {
  if (materials.has(name)) return materials.get(name);
  const metal = name === 'metal';
  const glow = name === 'slime' ? 0x5bbd31 : name === 'ice' ? 0x55c8ef :
    name === 'pink' ? 0xff47b9 : name === 'fuse' ? 0xff7326 : 0;
  const result = new THREE.MeshStandardMaterial({
    vertexColors: true,
    roughness: metal ? .39 : .74,
    metalness: metal ? .36 : .025,
    emissive: glow,
    emissiveIntensity: glow ? .48 : 0,
  });
  materials.set(name,result);
  return result;
}
const V = ([x,y,z]) => new THREE.Vector3(x,y,z);

class Sculpture {
  constructor(world=false) { this.pieces = new Map(); this.world = world; }
  add(geo,c,x=0,y=0,z=0,rx=0,ry=0,rz=0,sx=1,sy=1,sz=1,kind='normal') {
    if(!geo.index) geo.setIndex(Array.from({length:geo.attributes.position.count},(_,i)=>i));
    geo.scale(sx,sy,sz);
    if(rx) geo.rotateX(rx);
    if(ry) geo.rotateY(ry);
    if(rz) geo.rotateZ(rz);
    geo.translate(x,y,z);
    const color=new THREE.Color(c);
    const values=new Float32Array(geo.attributes.position.count*3);
    for(let i=0;i<values.length;i+=3) {
      values[i]=color.r; values[i+1]=color.g; values[i+2]=color.b;
    }
    geo.setAttribute('color',new THREE.BufferAttribute(values,3));
    if(!this.pieces.has(kind)) this.pieces.set(kind,[]);
    this.pieces.get(kind).push(geo);
  }
  ball(c,x,y,z,sx,sy=sx,sz=sx,rx=0,ry=0,rz=0,kind='normal') {
    this.add(this.world?new THREE.SphereGeometry(1,8,5):new THREE.SphereGeometry(1,16,10),c,x,y,z,rx,ry,rz,sx,sy,sz,kind);
  }
  box(c,x,y,z,sx,sy,sz,rx=0,ry=0,rz=0,kind='normal') {
    this.add(new THREE.BoxGeometry(sx,sy,sz),c,x,y,z,rx,ry,rz,1,1,1,kind);
  }
  cyl(c,x,y,z,rt,rb,h,rx=0,ry=0,rz=0,kind='normal',n=14) {
    this.add(new THREE.CylinderGeometry(rt,rb,h,this.world?Math.min(n,10):n),c,x,y,z,rx,ry,rz,1,1,1,kind);
  }
  rod(c,a,b,r1,r2=r1,kind='normal',n=12) {
    const u=V(a),v=V(b);
    const g=new THREE.CylinderGeometry(r2,r1,u.distanceTo(v),this.world?Math.min(n,7):n);
    g.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0,1,0),v.clone().sub(u).normalize()));
    const p=u.add(v).multiplyScalar(.5);
    this.add(g,c,p.x,p.y,p.z,0,0,0,1,1,1,kind);
  }
  tube(c,points,r,kind='normal',segments=12) {
    const line = new THREE.CatmullRomCurve3(points.map(V));
    this.add(new THREE.TubeGeometry(line,this.world?Math.min(segments,6):segments,r,this.world?5:7,false),c,0,0,0,0,0,0,1,1,1,kind);
  }
  ring(c,x,y,z,r,th,rx=0,ry=0,rz=0,kind='normal') {
    this.add(new THREE.TorusGeometry(r,th,this.world?4:8,this.world?12:24),c,x,y,z,rx,ry,rz,1,1,1,kind);
  }
  poly(c,x,y,z,pts,depth=.026,bevel=.008,rx=0,ry=0,rz=0,kind='normal') {
    const shape=new THREE.Shape();
    shape.moveTo(...pts[0]);
    for(const p of pts.slice(1)) shape.lineTo(...p);
    shape.closePath();
    const geo=new THREE.ExtrudeGeometry(shape,{depth,bevelSize:bevel,bevelThickness:bevel,
      bevelEnabled:bevel>0,bevelSegments:1,steps:1,curveSegments:3});
    geo.translate(0,0,-depth/2);
    this.add(geo,c,x,y,z,rx,ry,rz,1,1,1,kind);
  }
  crystal(c,x,y,z,sx,sy,sz,rx=0,ry=0,rz=0,kind='normal') {
    this.add(new THREE.OctahedronGeometry(1),c,x,y,z,rx,ry,rz,sx,sy,sz,kind);
  }
  lathe(c,x,y,z,profile,kind='metal',segments=24) {
    // Radial profile in the (radius,z) plane, to make real hollowed muzzles.
    const g=this.world?new THREE.LatheGeometry(profile.map(([r,d])=>new THREE.Vector2(r,d)),12)
      :new THREE.LatheGeometry(profile.map(([r,d])=>new THREE.Vector2(r,d)),segments);
    this.add(g,c,x,y,z,PI/2,0,0,1,1,1,kind);
  }
  finish(origin=[0,0,0]) {
    const result=[];
    for(const [kind,geometries] of this.pieces) {
      const g=mergeGeometries(geometries,false);
      for(const part of geometries) part.dispose();
      g.translate(-origin[0],-origin[1],-origin[2]);
      g.computeBoundingSphere();
      result.push({geometry:g,kind});
    }
    this.pieces.clear();
    return result;
  }
}

const appearance={
  marujo:      {skin:0x5999a4,shade:0x386b7f,coat:0x29465f,cuff:0xebe1bc,button:GOLD},
  cuspidor:    {skin:0x50999b,shade:0x2b6675,coat:0xddd9b2,cuff:0xe8dfb7,button:0x82a04a},
  mergulhador: {skin:0x478c8c,shade:0x315c77,coat:0x977851,cuff:0x405e67,button:GOLD,glove:0x3b5260},
  geada:       {skin:0x70afb8,shade:0x406b9b,coat:0x38589b,cuff:0x9ee9f1,button:0xc6f4fc},
  roqueiro:    {skin:0x7980a6,shade:0x4c5a87,coat:0x362d49,cuff:0xe650a3,button:STEEL},
  bomba:       {skin:0x5b8b9d,shade:0x3a607a,coat:0xac5245,cuff:0xd7954e,button:GOLD},
};
const sideX=PI/2;
function rivet(m,x,y,z,c=GOLD,r=.014,top=false,side=-1) {
  if(top){
    m.cyl(c,x,y,z,r,r,.010,0,0,0,'metal',7);
    m.box(PATINA,x,y+.007,z,r*.94,.005,.005,0,0,0);
  }else{
    m.cyl(c,x,y,z,r,r,.010,0,0,sideX,'metal',7);
    m.box(PATINA,x+side*.007,y,z,.006,r*.95,.005,0,0,.14);
  }
}
function woundStitch(m,x,y,z,color) {
  m.tube(color,[[x-.024,y+.008,z-.004],[x,y,z],[x+.024,y-.009,z+.004]],.0033,'normal',5);
  for(let i=-1;i<=1;i++) {
    m.rod(color,[x+i*.016-.004,y+.011-i*.005,z-.002],
      [x+i*.016+.004,y-.011-i*.005,z+.005],.0028,.0028);
  }
}
function sleeve(m,p,side,wrist,end,r=.06){
  const c=p.coat; const u=V(wrist),v=V(end),d=v.clone().sub(u).normalize();
  const collar=u.clone().addScaledVector(d,.035).toArray();
  m.rod(c,collar,end,r*.93,r*1.36);
  m.ball(c,...end,r*1.36,r*1.19,r*1.45);
  m.rod(p.cuff,wrist,collar,r*.99,r*.99);
  for(let i=0;i<3;i++){
    const a=u.clone().addScaledVector(d,.06+i*.035);
    m.ball(p.button,a.x+side*r*.66,a.y+r*.59,a.z,.012,.009,.012);
  }
  if(c===0x29465f) {
    const a=u.clone().addScaledVector(d,.075),b=a.clone().addScaledVector(d,.022);
    m.rod(0xe8deb2,a.toArray(),b.toArray(),r*1.05,r*1.08);
  } else if(c===0x362d49) {
    for(let i=0;i<3;i++) {
      const pnt=u.clone().addScaledVector(d,.033);
      m.crystal(STEEL,pnt.x+(i-1)*.033,pnt.y+.062,pnt.z,.012,.020,.012);
    }
  }
}

// Wrapped fingers and sleeves remain connected with the component being held.
function triggerHand(m,p,{x=.042,y=-.102,z=.115}={}){
  const c=p.glove||p.skin,shade=p.glove?0x293d4a:p.shade;
  sleeve(m,p,1,[x+.035,y-.065,z+.043],[x+.19,y-.26,z+.33],.058);
  m.ball(c,x+.024,y-.043,z+.031,.051,.073,.050,.28,0,-.15);
  m.ball(c,x+.045,y-.009,z,.038,.063,.046);
  for(let i=0;i<3;i++){
    const yy=y-.012-i*.028;
    m.tube(c,[[x+.04,yy,z+.025],[x+.025,yy,z-.015],[x-.016,yy-.008,z-.022]],.015,'normal',6);
    if(!p.glove)m.ball(0xc9d1bc,x-.019,yy-.006,z-.026,.011,.007,.010);
  }
  m.tube(c,[[x+.048,y+.045,z+.024],[x+.041,y+.076,z-.010],[x+.012,y+.068,z-.053]],.016,'normal',7);
  m.ball(shade,x+.02,y+.011,z+.059,.018,.012,.009);
  if(!p.glove)woundStitch(m,x+.015,y-.024,z+.078,shade);
}
function supportHand(m,p,{x=-.045,y=-.081,z=-.18,round=.050}={}){
  const c=p.glove||p.skin,shade=p.glove?0x2d424c:p.shade;
  sleeve(m,p,-1,[x-.035,y-.05,z+.065],[x-.21,y-.24,z+.30],.053);
  m.ball(c,x-.003,y-.019,z,.064,.049,.065,-.15,0,-.22);
  for(let i=0;i<4;i++){
    const zz=z+(i-1.5)*.032;
    m.tube(c,[[x-.043,y-.009,zz],[x-.058,y+.032,zz],[x-.038,y+round,zz],[x-.012,y+round,zz]],.015,'normal',7);
    if(!p.glove)m.ball(0xc9d6bd,x-.010,y+round+.008,zz,.012,.007,.010);
  }
  m.tube(c,[[x+.035,y-.020,z+.030],[x+.064,y+.016,z+.019],[x+.036,y+.037,z+.008]],.017,'normal',7);
  if(!p.glove)woundStitch(m,x-.03,y-.048,z+.034,shade);
}

function grip(m,x,y,z,wood=0x704735) {
  m.rod(wood,[x,y+.068,z-.026],[x,y-.14,z+.025],.055,.041);
  for(let i=0;i<5;i++) m.box(0x493944,x,y-.084+i*.024,z-.025+i*.007,.084,.012,.067,-.28);
  m.ring(BRASS,x,y-.130,z+.025,.041,.008,PI/2,0,0,'metal');
}
function triggerGuard(m,z=.06){
  m.tube(BRASS,[[-.05,-.045,z-.079],[-.057,-.11,z-.08],[-.05,-.151,z-.034],[-.045,-.136,z+.023],[-.05,-.055,z+.03]],.012,'metal',12);
  m.rod(IRON,[0,-.05,z-.025],[0,-.101,z-.009],.013,.009,'metal');
}
// Keep the handle, trigger and gripping fingers in the same frame.
function pistolGrip(m,p,y,z,wood,guard){
  grip(m,0,y,z,wood);
  triggerGuard(m,guard);
  triggerHand(m,p,{x:.030,y:y-.039,z:z+.012,handle:{y,z,guard}});
}
function leatherBand(m,x,y,z,r,w,col=0x79513d) {
  m.cyl(col,x,y,z,r,r,w,PI/2,0,0,'normal',18);
  for(let i=0;i<9;i++){
    const a=i*2*PI/9;
    m.rod(0xd2aa78,[x+r*Math.sin(a),y+r*Math.cos(a),z-w*.35],[x+r*Math.sin(a),y+r*Math.cos(a),z+w*.35],.003,.003);
  }
}
function collar(m,x,y,z,r,w=.035,c=BRASS) {
  m.cyl(c,x,y,z,r,r,w,PI/2,0,0,'metal');
  m.ring(GOLD,x,y,z-w*.46,r*.96,.008,0,0,0,'metal');
  m.ring(PATINA,x,y,z+w*.46,r*.97,.006,0,0,0,'metal');
}
function sight(m,x,y,z,c=BRASS){
  m.box(IRON,x,y,z,.047,.024,.052);
  m.box(c,x,y+.027,z,.026,.047,.024,0,0,0,'metal');
  m.ball(GOLD,x,y+.050,z,.010,.009,.011);
}
function indicator(m,x,y,z,r=.05,kind='slime'){
  m.ring(BRASS,x,y,z,r,.011,-PI/2,0,0,'metal');
  m.cyl(INK,x,y+.001,z,r*.82,r*.82,.012);
  for(let i=0;i<5;i++) {
    const a=-1.8+i*.9;
    m.rod(0xe4cd95,[x+Math.sin(a)*r*.63,y+.009,z+Math.cos(a)*r*.63],
      [x+Math.sin(a)*r*.78,y+.009,z+Math.cos(a)*r*.78],.0029);
  }
  m.rod(kind==='slime'?0xc8ed8a:0xffa96e,[x,y+.012,z],[x+r*.62,y+.012,z-r*.35],.004,.003,kind==='slime'?'slime':'normal');
  m.ball(STEEL,x,y+.012,z,.008,.006,.008);
}

function marujo(b,p){
  b.add('body',m=>{
    // Carved walnut stock, oversized flared sea-brass barrel.
    m.poly(0x825135,0,-.005,.055,[[-.26,.014],[-.18,.082],[.22,.078],[.48,.031],[.48,-.053],
      [.14,-.082],[-.052,-.069],[-.13,-.156],[-.23,-.135]],.144,.021,0,PI/2);
    m.poly(0x9b683f,0,-.006,.055,[[-.245,.004],[-.177,.052],[.22,.045],[.45,.012],
      [.45,-.041],[.13,-.071],[-.04,-.051],[-.14,-.124],[-.23,-.112]],.170,.010,0,PI/2);
    m.lathe(BRASS,0,.055,0,[[.118,-.580],[.113,-.552],[.098,-.516],[.079,-.449],
      [.065,-.328],[.054,-.204],[.053,-.111],[.065,-.09],[.065,.037],[.054,.04]],'metal');
    m.cyl(INK,0,.055,-.552,.094,.094,.014,PI/2);
    m.ring(GOLD,0,.055,-.579,.109,.017,0,0,0,'metal');
    m.ring(PATINA,0,.055,-.539,.104,.008,0,0,0,'metal');
    m.cyl(0x687477,0,.055,-.068,.071,.071,.20,PI/2,0,0,'metal');
    for(const z of [-.17,-.366]) collar(m,0,.055,z,z<-.3?.077:.066,.030);
    for(const side of [-1,1]) {
      m.poly(PATINA,side*.081,-.005,-.035,[[-.135,.036],[.122,.052],[.167,-.011],
        [.10,-.055],[-.115,-.043]],.013,.007,0,PI/2);
      for(const z of [-.13,.055]) rivet(m,side*.096,.005,z,BRASS,.012,false,side);
      for(let i=0;i<3;i++) {
        m.tube(i%2?0x68432f:0xb67e4c,[[side*.096,-.041-i*.014,.192],
          [side*.094,-.035-i*.013,.102],[side*.089,-.032-i*.013,-.027],
          [side*.091,-.014-i*.012,-.20]],.0034,'normal',11);
      }
    }
    for(let i=0;i<5;i++) m.ring(0xc6ac7d,0,.030,-.270+i*.015,.083,.009);
    // A carved shell and knotted rope hung at the side of the stock.
    m.tube(0xc4af83,[[-.077,.024,-.26],[-.118,-.015,-.242],[-.105,-.096,-.244],
      [-.118,-.083,-.230],[-.096,-.027,-.231]],.010,'normal',12);
    m.ball(0xecc89b,-.116,-.097,-.240,.046,.044,.020,-.22,.2,.2);
    for(let i=-2;i<=2;i++) m.tube(0xc69573,[[-.116,-.072,-.224],[-.116+i*.014,-.095,-.217],
      [-.116+i*.016,-.125,-.232]],.003,'normal',6);
    sight(m,0,.155,-.52);
    m.ring(GOLD,0,-.025,.179,.068,.010,0,0,0,'metal');
    grip(m,.005,-.075,.101,0x75452f);triggerGuard(m,.008);
    triggerHand(m,p,{x:.025,y:-.115,z:.12});
  });
  b.add('support',m=>supportHand(m,p,{x:-.042,y:-.080,z:-.245,round:.050}),[-.042,-.08,-.245]);
  b.add('hammer',m=>{
    m.cyl(BRASS,-.104,.041,.071,.023,.024,.025,0,0,PI/2,'metal');
    m.tube(IRON,[[-.120,.041,.071],[-.128,.124,.075],[-.128,.154,.023]],.021,'metal',8);
    m.box(PATINA,-.128,.148,.008,.040,.041,.068,-.27,.0,0,'metal');
    m.crystal(STEEL,-.13,.127,-.026,.033,.021,.035,.10);
    rivet(m,-.139,.041,.071,GOLD,.011);
  },[-.104,.041,.071]);
  return [0,.055,-.586];
}

function cuspidor(b,p){
  b.add('body',m=>{
    m.ball(0x566369,0,-.003,.012,.113,.105,.197);
    m.box(0x64777a,0,-.019,-.20,.148,.116,.38,0,0,0,'metal');
    m.cyl(IRON,0,.035,-.314,.073,.088,.24,PI/2,0,0,'metal');
    m.lathe(0x809a83,0,.035,0,[[.102,-.520],[.102,-.49],[.080,-.45],
      [.072,-.39],[.082,-.32],[.077,-.24]],'metal');
    m.ring(0xadc185,0,.035,-.521,.094,.011,0,0,0,'metal');
    m.cyl(INK,0,.035,-.507,.077,.077,.012,PI/2);
    m.ring(0x8be052,0,.035,-.527,.056,.011,0,0,0,'slime');
    const ym=.097,zm=.025;
    m.cyl(0x91d849,0,ym,zm,.083,.083,.239,PI/2,0,0,'slime');
    m.ball(0xc4ee78,0,ym,zm+.110,.082,.083,.039,0,0,0,'slime');
    m.ball(0xb6e75d,0,ym,zm-.116,.083,.083,.037,0,0,0,'slime');
    for(const z of [zm-.124,zm+.128]) {
      collar(m,0,ym,z,.100,.040,0x667a70);
      m.ring(0x9dca64,0,ym,z-.019,.085,.011);
    }
    for(const side of [-1,1]) {
      m.rod(0x566f65,[side*.093,ym+.018,zm-.131],[side*.093,ym+.018,zm+.133],.012,.012,'metal');
      for(let i=0;i<3;i++){
        m.rod(0xd1eeb1,[side*.072,ym+.043,zm+.02-i*.040],[side*.065,ym+.057,zm-.02-i*.04],.005,.002);
      }
    }
    for(const side of [-1,1]){
      m.tube(0x46555e,[[side*.077,ym,zm-.13],[side*.135,.043,-.14],
        [side*.133,.025,-.295],[side*.074,.035,-.351]],.021,'normal',12);
      m.tube(0x89bd51,[[side*.078,ym,zm-.13],[side*.128,.043,-.14],
        [side*.127,.029,-.295],[side*.071,.035,-.351]],.009,'slime',12);
      for(let i=0;i<3;i++)rivet(m,side*.081,-.042,-.06-i*.09,STEEL,.012,false,side);
    }
    m.box(0x8d8c64,0,.099,-.220,.110,.047,.106);
    indicator(m,0,.128,-.22,.048,'slime');
    m.cyl(0x586965,0,.016,.179,.11,.099,.043,PI/2,0,0,'metal');
    pistolGrip(m,p,-.068,.090,0x385759,.040);
  });
  b.add('support',m=>supportHand(m,p,{x:-.049,y:-.085,z:-.245,round:.06}),[-.049,-.085,-.245]);
  b.add('bubbles',m=>{
    for(let i=0;i<9;i++){
      const a=i*2.40,z=.025+Math.cos(i*2.2)*.090;
      const x=Math.cos(a)*.079,y=.097+Math.sin(a)*.079;
      const r=.009+(i%3)*.005;
      m.ball(i%2?0xe7f9a3:0x5fbe49,x,y,z,r,r*1.05,r,0,0,0,'slime');
      m.ball(0xe8ffd1,x-.003,y+.004,z+.008,r*.35,r*.35,r*.29);
    }
  },[0,.097,.025]);
  b.add('valve',m=>{
    m.cyl(GOLD,0,.138,.173,.027,.027,.029,0,0,0,'metal',8);
    m.ring(0x9ca79e,0,.160,.173,.046,.010,-PI/2,0,0,'metal');
    for(let i=0;i<4;i++) {
      const a=i*PI/2;
      m.rod(STEEL,[0,.160,.173],[Math.cos(a)*.045,.160,.173+Math.sin(a)*.045],.007,.007,'metal');
    }
  },[0,.160,.173]);
  return [0,.035,-.54];
}

function mergulhador(b,p){
  b.add('body',m=>{
    m.poly(0x795b43,0,-.024,.055,[[-.24,.043],[-.17,.07],[.38,.041],[.71,.011],[.71,-.047],
      [.27,-.057],[-.015,-.063],[-.105,-.117],[-.22,-.104]],.108,.015,0,PI/2);
    m.box(0x44555e,0,.022,-.237,.108,.075,.69,0,0,0,'metal');
    m.box(0x98b8b8,0,.065,-.25,.079,.041,.63,0,0,0,'metal');
    for(const side of [-1,1]) {
      m.rod(IRON,[side*.063,.016,.059],[side*.043,.021,-.590],.013,.013,'metal');
      m.rod(BRASS,[side*.060,.041,-.380],[side*.051,.027,-.620],.013,.011,'metal');
      // Clamp both ends of the exposed rails into the breech and fore-end.
      for(const z of [.053,-.376]){
        m.box(0x354853,side*.057,.024,z,.044,.071,.054,0,0,0,'metal');
        m.cyl(BRASS,side*.080,.024,z,.022,.020,.008,0,0,PI/2,'metal',8);
        m.cyl(INK,side*.085,.024,z,.011,.011,.006,0,0,PI/2,'metal',6);
      }
    }
    m.box(BRASS,0,.040,-.60,.135,.092,.045,0,0,0,'metal');
    m.ring(PATINA,0,.039,-.625,.053,.010,0,0,0,'metal');
    // Recessed spool with wound retrieval line.
    m.cyl(IRON,0,-.073,-.24,.078,.078,.115,0,0,PI/2,'metal');
    for(let i=0;i<8;i++)m.ring(0xb69c71,-.047+i*.013,-.073,-.24,.060,.004,0,PI/2,0);
    for(const side of [-1,1]) {
      m.cyl(BRASS,side*.067,-.073,-.24,.077,.077,.025,0,0,PI/2,'metal');
      m.cyl(0x58737a,side*.083,-.073,-.24,.055,.055,.012,0,0,PI/2,'metal');
      rivet(m,side*.092,-.073,-.24,GOLD,.020,false,side);
      m.tube(0xb0a080,[[side*.055,-.064,-.24],[side*.078,-.021,-.38],
        [side*.070,.029,-.53],[side*.029,.039,-.62]],.007,'normal',11);
    }
    // One pressure housing shared by the held and external models. A flange
    // and two saddle clamps secure the sight above the sliding harpoon.
    const shell=(color,profile,kind='metal')=>m.lathe(color,0,.155,0,profile,kind,48);
    shell(0x436572,[[.066,-.239],[.066,-.214],[.055,-.181],[.055,.083],
      [.072,.124],[.073,.148],[.068,.16]]);
    shell(BRASS,[[.06,-.25],[.06,-.257],[.074,-.257],[.08,-.252],
      [.08,-.232],[.076,-.227],[.068,-.226],[.068,-.217]]);
    m.cyl(0x6797a2,0,.155,-.245,.062,.062,.008,PI/2,0,0,'metal',24);
    for(const z of [-.154,.039]){
      m.box(IRON,0,.068,z,.114,.022,.052,0,0,0,'metal');
      m.box(0x344c55,0,.09,z,.092,.046,.038,0,0,0,'metal');
      shell(0x41505c,[[.054,z-.017],[.063,z-.014],[.063,z+.014],[.054,z+.017]]);
      shell(BRASS,[[.063,z-.006],[.065,z-.004],[.065,z+.004],[.063,z+.006]]);
      for(const side of [-1,1]){
        m.cyl(BRASS,side*.046,.089,z,.010,.012,.008,0,0,PI/2,'metal',8);
        if(!m.world)m.box(INK,side*.051,.089,z,.003,.003,.013,.55,0,0,'metal');
      }
    }
    // Fixed shoulder, rotating focus sleeve and its retaining washer.
    shell(0x896337,[[.055,.057],[.060,.060],[.065,.071],[.065,.082],[.068,.085]]);
    shell(INK,[[.065,.073],[.069,.076],[.069,.082],[.067,.084],[.067,.114]]);
    if(m.world)shell(BRASS,[[.067,.082],[.074,.085],[.074,.109],[.067,.112]]);
    shell(0x967849,[[.067,.111],[.073,.114],[.073,.117],[.070,.120],[.069,.121]]);
    // Recessed convex glass. Keep all graduations below the lip of the
    // rubber eyecup. Reflections move with the camera and the level light.
    shell(0xa4743e,[[.069,.119],[.078,.122],[.079,.125],[.079,.144],[.076,.147]]);
    shell(0x293643,[[.074,.145],[.081,.149],[.081,.155],[.078,.157],
      [.078,.163],[.082,.165],[.082,.171],[.078,.173],[.078,.180],[.083,.182]],'normal');
    shell(0x394851,[[.082,.181],[.086,.185],[.086,.197],[.083,.201],
      [.065,.201],[.060,.196],[.060,.169]],'normal');
    shell(0xeab563,[[.060,.184],[.064,.188],[.064,.192],[.059,.192],[.057,.189],[.057,.176]]);
    shell(0x3d6f89,[[.060,.168],[.055,.174],[.041,.180],[.023,.183],[0,.184]]);
    // The long index at twelve o'clock is aligned with the depth scale.
    m.poly(GOLD,0,.228,.202,[[-.008,.005],[.008,.005],[0,-.008]],.002,0,0,0,0,'metal');
    if(!m.world)for(let i=0;i<12;i++){
      const a=i*PI/6, x=Math.cos(a), y=Math.sin(a);
      if(i%3===0){
        m.rod(INK,[x*.007,.155+y*.007,.185],[x*.044,.155+y*.044,.185],.0012,.0022,'metal',5);
      }
      const r=i%3===0?.039:.047;
      m.rod(0xe5c58c,[x*r,.155+y*r,.185],[x*.054,.155+y*.054,.185],.0015,.0015,'metal',5);
    }
    m.cyl(0x435864,-.071,.154,-.061,.032,.032,.046,0,0,PI/2,'metal',20);
    m.cyl(IRON,-.094,.154,-.061,.027,.027,.014,0,0,PI/2,'metal',16);
    m.cyl(BRASS,-.103,.154,-.061,.026,.023,.007,0,0,PI/2,'metal',20);
    m.cyl(INK,-.107,.154,-.061,.021,.021,.003,0,0,PI/2,'metal',20);
    // Split compass needle set into the port-side dial.
    for(const side of [-1,1]){
      m.poly(side>0?GOLD:STEEL,-.109,.154,-.061,[[0,side*.019],[-.006,0],[.006,0]],
        .002,0,0,-PI/2,.46,'metal');
    }
    m.cyl(0x3e525d,0,.221,-.061,.033,.033,.036,0,0,0,'metal',20);
    m.cyl(BRASS,0,.239,-.061,.028,.036,.009,0,0,0,'metal',20);
    m.cyl(INK,0,.244,-.061,.019,.019,.004,0,0,0,'metal',16);
    m.box(STEEL,0,.246,-.061,.005,.003,.030,0,.33,0,'metal');
    for(let i=0;i<7;i++){
      const a=i*2*PI/7;
      m.rod(GOLD,[Math.cos(a)*.034,.205,-.061+Math.sin(a)*.034],
        [Math.cos(a)*.034,.231,-.061+Math.sin(a)*.034],.003,.003,'metal');
    }
    // This stock is deeper than the other rifles. Seat the guard and lever
    // beneath the timber so the gloved index can reach the trigger.
    m.rod(0x455a63,[0,-.084,.104],[0,-.257,.164],.052,.043);
    m.rod(BRASS,[0,-.247,.161],[0,-.260,.165],.045,.044,'metal');
    m.tube(BRASS,[[0,-.077,-.038],[0,-.142,-.034],[0,-.181,-.012],
      [0,-.183,.041],[0,-.158,.076],[0,-.122,.091]],.008,'metal',16);
    m.tube(IRON,[[0,-.099,.028],[0,-.127,.033],[0,-.144,.044],
      [0,-.161,.034]],.008,'metal',9);
    triggerHand(m,p,{x:.026,y:-.166,z:.154});
  });
  b.add('support',m=>supportHand(m,p,{x:-.038,y:-.089,z:-.454,round:.052}),[-.038,-.089,-.454]);
  b.add('harpoon',m=>{
    m.rod(STEEL,[0,.094,.049],[0,.094,-.682],.013,.011,'metal');
    m.rod(BRASS,[0,.094,.056],[0,.094,-.052],.020,.018,'metal');
    m.rod(0xc6d5cb,[0,.094,-.663],[0,.094,-.79],.044,.003,'metal',4);
    for(const side of [-1,1]) {
      m.poly(STEEL,0,.094,-.665,[[0,.064],[side*.047,-.048],[side*.017,-.017]],.016,.003,-PI/2);
      m.rod(GOLD,[0,.094,-.615],[side*.029,.094,-.638],.008,.006,'metal');
    }
  },[0,.094,0]);
  return [0,.094,-.791];
}

function geada(b,p){
  b.add('body',m=>{
    // Twisted wood and frosted copper filigree around a crystal power core.
    m.rod(0x50465f,[0,-.04,.26],[0,-.01,-.434],.046,.056);
    m.tube(0x7f6886,[[0,.004,.25],[-.043,.023,.10],[-.028,.034,-.01],
      [.025,.033,-.15],[.033,.030,-.26],[0,.035,-.43]],.017,'normal',18);
    m.tube(0x313c70,[[0,-.065,.21],[.047,-.030,.08],[.039,-.043,-.08],
      [-.045,-.047,-.21],[-.039,-.042,-.36],[0,-.032,-.442]],.016,'normal',18);
    for(const z of [.181,-.125,-.307]) {
      m.ring(0x9cbeca,0,-.016,z,.052,.014,0,0,0,'metal');
      m.ring(0xb5f4f2,0,-.016,z-.013,.051,.005,0,0,0,'ice');
    }
    leatherBand(m,0,-.027,.067,.058,.122,0x474d6c);
    m.crystal(0x90d9e9,0,-.028,.281,.065,.065,.058,0,0,.17,'ice');
    m.ball(0xc7f0f6,0,-.016,-.390,.096,.090,.082);
    for(let i=0;i<5;i++){
      const a=i*2*PI/5;
      const x=Math.cos(a),y=Math.sin(a);
      m.tube(0x7896ae,[[x*.039,y*.039-.015,-.36],[x*.112,y*.112-.015,-.46],
        [x*.127,y*.127-.015,-.56],[x*.093,y*.093-.015,-.625]],.016,'metal',10);
      m.crystal(0x9ceaf1,x*.124,y*.124-.015,-.570,.035,.034,.072,.2,a,a,'ice');
    }
    triggerHand(m,p,{x:.023,y:-.062,z:.115});
  });
  b.add('support',m=>supportHand(m,p,{x:-.029,y:-.076,z:-.214,round:.036}),[-.029,-.076,-.214]);
  b.add('crystal',m=>{
    m.crystal(0x63cfe9,0,-.015,-.552,.097,.112,.184,0,0,.11,'ice');
    m.crystal(0xc8fbfa,-.021,.012,-.614,.046,.066,.091,0,0,.11,'ice');
    m.crystal(0xe1ffff,.045,.041,-.58,.025,.047,.062,.18,0,-.18,'ice');
    for(let i=0;i<4;i++){
      const a=i*PI/2+.40;
      m.crystal(0x9de7ee,Math.cos(a)*.105,Math.sin(a)*.105-.015,-.47,.034,.037,.105,.20,a,a,'ice');
    }
  },[0,-.015,-.55]);
  b.add('aura',m=>{
    m.ring(0x83d4f0,0,-.015,-.505,.140,.008,0,0,0,'ice');
    m.ring(0x9ae8f3,0,-.015,-.605,.127,.006,.36,.25,0,'ice');
    for(let i=0;i<5;i++){
      const a=i*2*PI/5;
      m.crystal(0xe3fbfc,Math.cos(a)*.14,Math.sin(a)*.14-.015,-.505,.015,.025,.018,0,0,a,'ice');
    }
  },[0,-.015,-.55]);
  return [0,-.015,-.74];
}

function roqueiro(b,p){
  b.add('body',m=>{
    const outline=[[-.153,-.10],[-.193,.105],[-.096,.186],[-.053,.119],
      [.056,.130],[.157,.203],[.191,.075],[.133,-.125],[.024,-.180],[-.063,-.137]];
    m.poly(0x412e58,0,-.006,.052,outline,.102,.017,-PI/2);
    m.poly(0xea589b,0,.052,.052,outline.map(([x,y])=>[x*.92,y*.93]),.025,.010,-PI/2);
    m.poly(0x76365d,0,.076,.053,[[.008,-.145],[.114,-.086],[.119,.110],[.070,.155],[-.007,.076]],.012,.009,-PI/2);
    m.poly(0xf8b3d7,-.015,.083,.050,[[-.076,.10],[.052,-.13],[.030,-.005],[.088,-.029],
      [-.043,.153],[-.010,.045]],.007,.003,-PI/2);
    m.box(0x8c655d,0,.022,-.328,.072,.065,.48);
    m.box(0x443a50,0,.056,-.333,.076,.022,.475);
    for(let i=0;i<12;i++){
      const f=i/11,z=-.110-(.434*f);
      m.box(STEEL,0,.075,z,.070,.009,.009,0,0,0,'metal');
      if([2,4,6,9].includes(i))m.ball(0xf7b4da,0,.082,z+.015,.008,.004,.007);
    }
    m.poly(0xd45e9d,0,.025,-.585,[[-.054,-.035],[.054,-.035],[.080,.10],[-.034,.127],[-.068,.073]],.05,.009,-PI/2);
    for(const z of [.117,-.027]){
      m.box(0x312942,0,.080,z,.099,.025,.044);
      for(let i=0;i<5;i++)m.ball(STEEL,(i-2)*.018,.095,z,.005,.004,.005,0,0,0,'metal');
    }
    m.box(STEEL,0,.088,.166,.110,.028,.039,0,0,0,'metal');
    for(let i=0;i<6;i++){
      const x=(i-2.5)*.012;
      m.rod(i%2?STEEL:0xe7d6d9,[x,.100,.165],[x,.084,-.650],.0023,.0018,'metal');
      const zz=-.642+i%3*.037, side=i<3?-1:1;
      m.rod(STEEL,[side*.035,.057,zz],[side*.084,.057,zz],.007,.006,'metal');
      m.ball(0xefa8d1,side*.079,.057,zz,.016,.011,.012);
    }
    for(const [x,z] of [[.115,.104],[.128,.052],[.113,.005]]){
      m.cyl(IRON,x,.091,z,.017,.021,.026);
      m.ring(STEEL,x,.104,z,.013,.005,PI/2,0,0,'metal');
      m.rod(0xf2c8df,[x,.108,z],[x+.006,.108,z-.008],.003);
    }
    for (const [x,z] of [[-.145,-.019],[-.102,.123],[.131,-.060]]) rivet(m,x,.075,z,STEEL,.008,true);
    m.rod(IRON,[-.078,-.030,.155],[-.078,-.030,.23],.014);
    m.tube(0x4f394f,[[-.078,-.03,.23],[-.145,-.055,.28],[-.17,-.16,.24]],.013,'normal',10);
  });
  b.add('support',m=>supportHand(m,p,{x:-.035,y:-.018,z:-.315,round:.086}),[-.035,-.018,-.315]);
  b.add('strum',m=>{
    sleeve(m,p,1,[.127,-.006,.18],[.28,-.24,.36],.060);
    m.ball(p.skin,.097,.043,.145,.062,.045,.060,-.15,.0,-.35);
    for(let i=0;i<3;i++){
      m.tube(p.skin,[[.081,.068,.135+i*.026],[.049,.094,.126+i*.025],
        [.024,.079,.114+i*.024]],.014,'normal',8);
    }
    m.tube(p.skin,[[.106,.06,.115],[.069,.094,.080],[.026,.089,.068]],.019,'normal',8);
    m.poly(0xffe0a3,.013,.089,.065,[[-.013,.012],[.018,.012],[.004,-.022]],.01,.004,-PI/2);
    woundStitch(m,.106,.076,.153,p.shade);
  },[.125,.0,.17]);
  b.add('sparks',m=>{
    for(let i=0;i<4;i++){
      const s=i%2?-1:1,z=-.57-i*.026;
      const pts=[[s*.034,.055,z+.053],[s*.080,.083,z+.026],[s*.050,.107,z-.002],
        [s*.114,.111,z-.034],[s*.087,.155,z-.086]];
      for(let j=0;j<pts.length-1;j++)m.rod(i%2?0xf2a9e8:0xff70d2,pts[j],pts[j+1],.0048,.0035,'pink',6);
      m.crystal(0xfad3f6,s*.112,.111,z-.035,.008,.012,.012,0,0,0,'pink');
    }
  },[0,.055,-.58]);
  return [0,.057,-.722];
}

function bomba(b,p){
  b.add('body',m=>{
    const y=.034;
    m.cyl(0x895047,0,y,-.195,.117,.146,.57,PI/2,0,0,'normal',18);
    m.cyl(0xb15e46,0,y,-.127,.134,.138,.405,PI/2,0,0,'normal',16);
    for(let i=0;i<12;i++){
      const a=i*2*PI/12;
      const r1=.134,r2=.146;
      m.tube(i%2?0x8b473e:0xd07a50,[[Math.sin(a)*r1,y+Math.cos(a)*r1,.103],
        [Math.sin(a)*r2,y+Math.cos(a)*r2,-.08],[Math.sin(a)*r2,y+Math.cos(a)*r2,-.29],
        [Math.sin(a)*.118,y+Math.cos(a)*.118,-.478]],.0055,'normal',12);
    }
    for(const z of [.06,-.085,-.380]){
      m.cyl(0x4c505b,0,y,z,z===-.38?.143:.148,z===-.38?.143:.148,.052,PI/2,0,0,'metal');
      m.ring(0x7b7471,0,y,z-.026,z===-.38?.139:.145,.007,0,0,0,'metal');
      for(let i=0;i<8;i++){
        const a=i*PI/4;
        m.ball(BRASS,Math.cos(a)*.145,y+Math.sin(a)*.145,z,.012,.012,.011);
      }
    }
    m.lathe(IRON,0,y,-.07,[[.153,-.465],[.155,-.423],[.136,-.392],[.119,-.356]],'metal');
    m.ring(BRASS,0,y,-.534,.144,.021,0,0,0,'metal');
    m.cyl(INK,0,y,-.509,.120,.120,.015,PI/2);
    m.ring(0x9c5a46,0,y,-.532,.119,.008,0,0,0,'metal');
    // A heavy stock plus brass latches around the cartridge chamber.
    m.box(IRON,0,-.043,.167,.184,.130,.103,0,0,0,'metal');
    m.ball(0x5d4c49,0,-.024,.202,.111,.102,.054);
    m.box(BRASS,0,.071,.185,.14,.074,.048,0,0,0,'metal');
    for(const side of [-1,1]){
      m.poly(0x695d59,side*.103,-.006,.083,[[-.09,.056],[.08,.061],[.13,-.016],
        [.055,-.076],[-.087,-.05]],.022,.012,0,PI/2);
      for(const z of [.14,.03]) rivet(m,side*.124,.021,z,GOLD,.014,false,side);
    }
    m.box(0xd9aa72,0,.177,-.13,.105,.028,.166,0,0,0,'metal');
    // Warning crest painted on top of the launcher.
    m.poly(0x684842,0,.195,-.143,[[-.038,-.067],[.036,-.067],[.036,.067],[-.038,.067]],.007,.004,-PI/2);
    m.poly(0xffd67f,0,.202,-.143,[[-.015,.049],[.023,.049],[.004,.005],
      [.028,.005],[-.023,-.050],[-.004,-.009],[-.027,-.009]],.007,.003,-PI/2);
    pistolGrip(m,p,-.080,.114,0x654644,.067);
  });
  b.add('support',m=>supportHand(m,p,{x:-.068,y:-.103,z:-.267,round:.068}),[-.068,-.103,-.267]);
  b.add('cartridge',m=>{
    // Three sticks of dynamite and a lit rope fuse in a removable breech cassette.
    for(let i=-1;i<=1;i++){
      m.cyl(0xbc4749,i*.059,.153,.046,.034,.034,.184,PI/2,0,0,'normal',12);
      m.cyl(0xeeb366,i*.059,.153,-.051,.035,.035,.024,PI/2);
      m.cyl(0xc4a167,i*.059,.153,.146,.035,.035,.024,PI/2);
      m.rod(0xe0806c,[i*.059-.016,.182,-.032],[i*.059-.016,.182,.124],.003,.003);
    }
    m.box(IRON,0,.153,.025,.218,.088,.040);
    m.box(0x8a6153,0,.202,.025,.216,.021,.036);
    m.tube(0x5b4943,[[0,.153,-.063],[-.006,.203,-.103],[.034,.235,-.082],[.065,.218,-.113]],.008,'normal',9);
    m.ball(0xffbe55,.065,.218,-.113,.015,.015,.015,0,0,0,'fuse');
  },[0,.15,.04]);
  b.add('fuse',m=>{
    for(let i=0;i<5;i++){
      const a=i*PI*2/5;
      m.rod(0xffb34e,[.065,.218,-.113],[.065+Math.cos(a)*.035,.218+Math.sin(a)*.035,-.132],.004,.001,'fuse',5);
      m.ball(0xffe3a2,.065+Math.cos(a)*.035,.218+Math.sin(a)*.035,-.132,.004,.005,.004,0,0,0,'fuse');
    }
  },[.065,.218,-.113]);
  return [0,.034,-.555];
}

const builders={marujo,cuspidor,mergulhador,geada,roqueiro,bomba};
const poses={
  // x, y, z, yaw, roll, pitch. The muzzle is near but below the reticle.
  marujo:[.38,-.270,-.745,.49,.07,.081],
  cuspidor:[.38,-.291,-.755,.50,.06,.065],
  mergulhador:[.405,-.294,-.785,.435,.045,.055],
  geada:[.40,-.290,-.755,.455,.13,.065],
  roqueiro:[.415,-.305,-.785,.47,.17,.09],
  bomba:[.40,-.300,-.800,.51,.05,.07],
};
function template(id){
  const parts={};
  const b={
    add(name,draw,origin=[0,0,0]){
      const m=new Sculpture();
      draw(m);
      parts[name]={origin,meshes:m.finish(origin)};
    }
  };
  const end=builders[id](b,appearance[id]);
  return {parts,end};
}
export function makeUndeadWeapon(id){
  const name=Object.hasOwn(builders,id)?id:'marujo';
  if(!cache.has(name))cache.set(name,template(name));
  const source=cache.get(name);
  const root=new THREE.Group();
  root.name='fps-'+name;
  const model=new THREE.Group();
  root.add(model);
  const parts={};
  for(const [key,part] of Object.entries(source.parts)){
    const group=new THREE.Group();
    group.name=key;
    group.position.set(...part.origin);
    for(const geometry of part.meshes) {
      group.add(new THREE.Mesh(geometry.geometry,material(geometry.kind)));
    }
    model.add(group);
    parts[key]=group;
  }
  const muzzle=new THREE.Object3D();
  muzzle.name='muzzle';
  muzzle.position.set(...source.end);
  model.add(muzzle);
  let phase=0,spin=0;
  const [x,y,z,yaw,roll,pitch]=poses[name];

  function animate(t,dt,state={}){
    const {move=0,kick=0,reload=0,aim=0,sprint=0,skill=0,swayX=0,swayY=0}=state;
    const delta=Math.min(Math.max(dt,0),.08);
    phase+=delta*move*(7+sprint*4);
    const bob=Math.sin(phase)*move,step=Math.cos(phase*2)*move;
    const reloadBend=Math.sin(PI*Math.min(Math.max(reload,0),1));
    const inertia=1-aim*.75;
    const breath=Math.sin(t*2.3);
    root.position.set(x-aim*.235+.016*bob*inertia+.014*swayX+.055*sprint+.074*reloadBend,
      y+aim*.033+.011*step*inertia+.010*swayY-.077*sprint-.12*reloadBend-.012*skill+.003*breath,
      z-.025*aim+.064*kick+.035*sprint+.038*reloadBend);
    root.rotation.set(pitch-pitch*aim+.13*kick+.017*step*inertia-.31*reloadBend-
      .19*sprint+.08*skill+.019*swayY,
      yaw-.23*aim+.025*swayX+.34*sprint+.44*reloadBend,
      roll-roll*.75*aim-.018*bob*inertia-.29*sprint-.32*reloadBend+.042*skill);
    model.rotation.z=.008*Math.sin(t*2.1)*(1-aim);
    const support=parts.support;
    support.position.set(...source.parts.support.origin);
    support.position.z+=.035*reloadBend;
    support.rotation.set(.04*reloadBend,0,.055*reloadBend);
    if(name==='marujo'){
      parts.hammer.rotation.x=-.29+.68*kick-.57*reloadBend;
      support.position.z+=.085*reloadBend;
      support.position.y+=.012*kick;
      support.rotation.x=-.12*reloadBend;
    }else if(name==='cuspidor'){
      spin+=delta*(.9+kick*9+skill*4);
      parts.bubbles.rotation.z=spin;
      parts.bubbles.position.y=.097+Math.sin(t*8)*.004;
      parts.bubbles.scale.setScalar(1+.035*kick);
      parts.valve.rotation.y=spin*.74+reloadBend*PI;
      support.position.y+=reloadBend*.047;
    }else if(name==='mergulhador'){
      const harpoon=parts.harpoon;
      harpoon.position.z=-kick*.075+reloadBend*.20;
      harpoon.scale.z=1-.09*reloadBend;
      support.position.set(...source.parts.support.origin);
      support.rotation.set(0,0,0);
    }else if(name==='geada'){
      spin+=delta*(.65+skill*5+kick*2.6);
      parts.crystal.rotation.z=spin*.43;
      parts.crystal.position.z=-.55-.025*kick-.008*Math.sin(t*3.4);
      parts.crystal.scale.setScalar(1+.12*kick+.15*skill-.11*reloadBend);
      parts.aura.rotation.z=-spin;
      parts.aura.rotation.y=.16*Math.sin(t*2.8);
      parts.aura.scale.setScalar(1+.18*skill+.1*kick-.09*reloadBend);
      support.position.y+=.04*reloadBend;
    }else if(name==='roqueiro'){
      const strum=parts.strum;
      const vibrato=Math.sin(t*22)*(kick*.13+skill*.30)+.035*Math.sin(t*5);
      strum.rotation.z=-.13-kick*.28+vibrato;
      strum.rotation.x=.16*reloadBend;
      strum.position.x=.125-(.039*kick+.02*skill);
      parts.sparks.scale.setScalar(.43+.56*kick+.68*skill+.06*Math.sin(t*19));
      parts.sparks.rotation.z=.10*Math.sin(t*17)+kick*.20;
      parts.sparks.visible=reloadBend<.65;
      support.position.z-=.07*reloadBend;
    }else if(name==='bomba'){
      parts.cartridge.position.y=.182+.095*reloadBend;
      parts.cartridge.position.z=.04+.058*reloadBend;
      parts.cartridge.rotation.x=.27*reloadBend;
      parts.fuse.position.y=.25;
      parts.fuse.visible=reloadBend<.3;
      parts.fuse.rotation.z=t*4;
      parts.fuse.scale.setScalar(.7+.14*Math.sin(t*23)+.7*kick+.45*skill);
      support.position.y+=.018*reloadBend;
      support.position.z+=.08*reloadBend;
      // Heavy cask recoil, with the support hand staying on the same stock.
      root.position.z+=kick*.023;
      root.rotation.x+=kick*.045;
    }
  }
  animate(0,0,{});
  return {root,muzzle,animate};
}
export function disposeUndeadWeapons(){
  for(const template of cache.values()){
    for(const part of Object.values(template.parts)){
      for(const mesh of part.meshes)mesh.geometry.dispose();
    }
  }
  cache.clear();
  for(const m of materials.values())m.dispose();
  materials.clear();
}
