// Close-combat sculptures for the native first-person cast. Work in the
// weapon's inclined frame (across, along the handle, toward the viewer).
import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

const V = p => new THREE.Vector3(...p);
const axis = V([0,.46,-.888]).normalize();
const normal = V([0,-axis.z,axis.y]);
const frame = new THREE.Matrix4().makeBasis(V([1,0,0]),axis,normal);
const local = p => V(p).applyMatrix4(frame.clone().invert()).toArray();
const PI = Math.PI;
const clamp = x => THREE.MathUtils.clamp(x,0,1);
const mix = (a,b,t) => new THREE.Color(a).lerp(new THREE.Color(b),clamp(t));

class Sculpture {
  constructor() { this.parts = new Map(); }
  add(g,color,glow=false) {
    if(!g.index) g.setIndex(Array.from({length:g.attributes.position.count},(_,i)=>i));
    if(!g.hasAttribute('color')){
      const a=g.attributes.position, colors=[];
      for(let i=0;i<a.count;i++){
        const c=typeof color==='function'?color(a.getX(i),a.getY(i),a.getZ(i)):new THREE.Color(color);
        colors.push(c.r,c.g,c.b);
      }
      g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
    }
    g.deleteAttribute('uv');
    g.applyMatrix4(frame);
    if(!this.parts.has(glow)) this.parts.set(glow,[]);
    this.parts.get(glow).push(g);
  }
  ball(color,p,size,glow=false) {
    const g=new THREE.SphereGeometry(1,16,10);
    g.scale(...size);g.translate(...p);this.add(g,color,glow);
  }
  rod(color,a,b,r1,r2=r1,n=14) {
    const u=V(a),v=V(b),g=new THREE.CylinderGeometry(r2,r1,u.distanceTo(v),n);
    g.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(V([0,1,0]),v.clone().sub(u).normalize()));
    g.translate(...u.add(v).multiplyScalar(.5).toArray());this.add(g,color);
  }
  tube(color,points,r,glow=false,segments=24) {
    const curve=new THREE.CatmullRomCurve3(points.map(V));
    const g=new THREE.TubeGeometry(curve,segments,1,10,false),a=g.attributes.position;
    // Taper or swell individual rings without breaking the continuous surface.
    for(let i=0;i<=segments;i++){
      const s=i/segments, center=curve.getPointAt(s);
      const k=Array.isArray(r)?s*(r.length-1):0, j=Math.floor(k);
      const radius=Array.isArray(r)?THREE.MathUtils.lerp(r[j],r[Math.min(j+1,r.length-1)],k-j):r;
      for(let j=0;j<=10;j++){
        const ix=i*11+j,p=new THREE.Vector3().fromBufferAttribute(a,ix);
        p.sub(center).multiplyScalar(radius).add(center);
        a.setXYZ(ix,p.x,p.y,p.z);
      }
    }
    g.computeVertexNormals();this.add(g,color,glow);
  }
  ring(color,p,r,th,aroundHandle=false) {
    const g=new THREE.TorusGeometry(r,th,9,32);
    if(aroundHandle) g.rotateX(PI/2);
    g.translate(...p);this.add(g,color);
  }
  plate(color,shape,d,thickness,bevel=.008,glow=false) {
    const g=new THREE.ExtrudeGeometry(shape,{depth:thickness,bevelEnabled:bevel>0,
      bevelSize:bevel,bevelThickness:bevel,bevelSegments:2,steps:1,curveSegments:12});
    g.translate(0,0,d-thickness/2);this.add(g,color,glow);
  }
  finish(root) {
    for(const [glow,pieces] of this.parts){
      const g=mergeGeometries(pieces,false);
      pieces.forEach(p=>p.dispose());
      const material=new THREE.MeshStandardMaterial({vertexColors:true,roughness:.65,
        emissive:glow?0xff681d:0,emissiveIntensity:glow?.77:0});
      const mesh=new THREE.Mesh(g,material);mesh.name=glow?'brasas':'escultura';
      root.add(mesh);
    }
  }
}

function polygon(points) {
  const shape=new THREE.Shape();
  shape.moveTo(...points[0]);points.slice(1).forEach(p=>shape.lineTo(...p));shape.closePath();
  return shape;
}
function rectangle(x,y,w,h) {
  return polygon([[x-w/2,y-h/2],[x+w/2,y-h/2],[x+w/2,y+h/2],[x-w/2,y+h/2]]);
}

// Closed sections with custom color bands. The two longitudinal surfaces form
// one continuous blade; the slender tips and edges are physical geometry.
function ribbon(m,point,color,reverse=false,rows=48,sectors=40) {
  const positions=[],colors=[],indices=[];
  for(let i=0;i<=rows;i++){
    for(let j=0;j<sectors;j++){
      const t=i/rows,a=j/sectors*2*PI,w=Math.cos(a),h=Math.sin(a);
      positions.push(...point(t,w,h));
      const c=color(t,w,h);colors.push(c.r,c.g,c.b);
      if(i===rows) continue;
      const p=i*sectors+j,q=i*sectors+(j+1)%sectors;
      const tri=[p,p+sectors,q,q,p+sectors,q+sectors];
      if(reverse) for(let k=0;k<tri.length;k+=3) [tri[k+1],tri[k+2]]=[tri[k+2],tri[k+1]];
      indices.push(...tri);
    }
  }
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
  g.setIndex(indices);g.computeVertexNormals();m.add(g);
}

function cubic(a,b,c,d,t) {
  const u=1-t;
  return a*u*u*u+3*b*u*u*t+3*c*u*t*t+d*t*t*t;
}

const lilyWrist=[.043,-.051,.095];
function stem(m,color,light,end,pitaya=false) {
  const points=pitaya
    ?[local([.22,-.25,.43]),local([.12,-.135,.25]),[-.006,-.075,.015],[0,.065,0],end]
    :[local(lilyWrist),[.007,-.023,.007],[0,.085,0],[0,.265,0],end];
  const curve=new THREE.CatmullRomCurve3(points.map(V)),n=52,sides=60,frames=curve.computeFrenetFrames(n,false);
  const radii=pitaya?[.046,.054,.046,.043,.033]:[.052,.058,.051,.064,.039];
  const positions=[],indices=[],colors=[];
  const front=V([0,0,1]),foldColor=pitaya?0xb9ca64:0x8cad66;
  const shade=pitaya?0x1e4f3a:0x284c42,edge=pitaya?0x8f9d45:0x9f706c;
  function sample(t){
    const p=curve.getPointAt(t),k=t*(radii.length-1),j=Math.floor(k);
    const r=THREE.MathUtils.lerp(radii[j],radii[Math.min(j+1,radii.length-1)],k-j);
    // A sheath between stem rings must also follow the bend between them.
    const i=Math.floor(t*n),f=t*n-i;
    const direction=v=>v[i].clone().lerp(v[Math.min(i+1,n)],f).normalize();
    const normal=direction(frames.normals),binormal=direction(frames.binormals);
    const view=Math.atan2(binormal.dot(front),normal.dot(front));
    return {p,r,normal,binormal,view};
  }
  function relief(t,a,view){
    const w=a+.48*t,rib=Math.pow(.5+.5*Math.cos((pitaya?3:5)*w),4);
    const vein=Math.pow(.5+.5*Math.cos(15*w),5);
    // A shallow spiral leaf scar has a shadow edge and a lighter raised rim.
    const scar=t-.64-.068*Math.cos(a+.4);
    const lip=Math.exp(-((scar/.042)**2)),crease=Math.exp(-(((scar+.072)/.030)**2));
    const sweep=Math.atan2(Math.sin(a-view-.73*t),Math.cos(a-view-.73*t));
    const seam=Math.exp(-(((Math.abs(sweep)-.72)/.082)**2));
    return {rib,vein,lip,crease,seam};
  }
  for(let i=0;i<=n;i++){
    const t=i/n,{p,r,normal,binormal,view}=sample(t);
    for(let l=0;l<sides;l++){
      const a=l/sides*2*PI,{rib,vein,lip,crease,seam}=relief(t,a,view);
      const rr=r*(.97+.12*rib+.034*vein+.067*lip+.07*seam);
      const q=p.clone().addScaledVector(normal,rr*Math.cos(a))
        .addScaledVector(binormal,rr*Math.sin(a));
      positions.push(...q.toArray());
      const pigment=mix(color,light,.10+.16*t+.26*rib+.20*vein+.17*lip)
        .lerp(new THREE.Color(shade),.24*crease+.21*(1-rib))
        .lerp(new THREE.Color(edge),.49*seam);
      colors.push(...pigment.toArray());
      if(i<n){
        const a=i*sides+l,b=i*sides+(l+1)%sides;indices.push(a,b,a+sides,b,b+sides,a+sides);
      }
    }
  }
  for(const end of [0,n]){
    const center=positions.length/3,first=end*sides;
    positions.push(...curve.getPointAt(end/n).toArray());
    colors.push(...new THREE.Color(color).toArray());
    for(let j=0;j<sides;j++){
      const a=first+j,b=first+(j+1)%sides;
      if(end===0)indices.push(center,b,a);else indices.push(center,a,b);
    }
  }
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
  g.setIndex(indices);g.computeVertexNormals();m.add(g);

  // The cactus has a ridged petiole. Its bracts start on the pink skin.
  if(pitaya)return;
  // The blade grows from overlapping, tapered sheaths which wrap the actual
  // petiole instead of looking like separate rings or glued-on leaves.
  for(const side of [-1,1]){
    const start=.37,end=side===1?.96:.90;
    ribbon(m,(t,w,h)=>{
      const v=THREE.MathUtils.lerp(start,end,t),{p,r,normal,binormal,view}=sample(v);
      const a=view+side*(.64+.44*t)+w*.61*Math.sin(PI*t)**.56;
      const {rib,vein,lip,seam}=relief(v,a,view);
      const span=Math.sin(PI*t)**.6;
      const radius=r*(.97+.12*rib+.034*vein+.067*lip+.07*seam)
        -.007*(1-span)+span*(.006+.004*h+.010*w*w*t);
      return p.addScaledVector(normal,radius*Math.cos(a)).addScaledVector(binormal,radius*Math.sin(a)).toArray();
    },(t,w,h)=>{
      const vascular=Math.pow(1-Math.abs(w),9)*Math.sin(PI*t);
      return mix(color,foldColor,.19+.32*t+.27*vascular+.12*h)
        .lerp(new THREE.Color(edge),.46*Math.abs(w)**6).multiplyScalar(h<0?.84:1);
    },false,32,24);
  }
}

function bract(m,a,b,width,color,edge) {
  const start=V(a),d=V(b).sub(start),side=V([d.y,-d.x,0]).normalize();
  const surface=(t,w,h)=>{
    const swell=Math.sin(PI*t)*.994+.006;
    const p=start.clone().addScaledVector(d,t).addScaledVector(side,w*width*swell);
    p.z+=.012*Math.sin(PI*t)+(h*.18+.11*w*w)*width*swell;
    return p.toArray();
  };
  ribbon(m,surface,(t,w,h)=>mix(color,edge,.12+.47*t+.22*Math.abs(w)+.09*h+.12*Math.pow(1-Math.abs(w),6)),false,18,16);
  m.tube(mix(color,edge,.38),Array.from({length:8},(_,i)=>surface(i/7,0,1)),[.0014,.0023,.0004],false,10);
}

function pitaya(m) {
  stem(m,0x326048,0x9fc659,[0,.205,0],true);
  // The triangular cactus receptacle is red with pressed scales and deep
  // magenta ribs. Behind the two cut pulp blades it remains one shell.
  const shell=(t,a,offset=0)=>{
    const r=.055-.020*t+.076*Math.sin(PI*t)**.72-.026*(1-t)**12;
    const s=r*(1+.08*Math.cos(a*5+.24*t))+offset;
    return [Math.cos(a)*s,.018+.259*t,.008+Math.sin(a)*s*(.87-.07*t)];
  };
  ribbon(m,(t,w,h)=>shell(t,Math.atan2(h,w)),(t,w,h)=>{
    const a=Math.atan2(h,w),ridge=Math.pow(.5+.5*Math.cos(a*5+.24*t),5);
    const collar=mix(0x345f38,0x9dc446,.28+.52*ridge);
    return mix(0x9b245d,0xf679ae,.23+.33*Math.sin(PI*t)+.16*ridge)
      .lerp(new THREE.Color(0x79354f),.24*(1-ridge)**3)
      .lerp(collar,1-THREE.MathUtils.smoothstep(t-.062*ridge,.03,.145));
  },false,44,48);
  // Alternating scales grow along the same ridges as the flesh. The tips
  // curve out before the claws separate, leaving the pulp unobstructed.
  for(let row=0;row<2;row++)for(let i=0;i<5;i++){
    const a=(i+row*.5)*2*PI/5+.34;
    ribbon(m,(t,w,h)=>{
      const span=Math.sin(PI*t)**.64;
      const s=row===0?.018+.55*t:.39+.55*t;
      const arc=a+.14*t+w*(.44*span+.003);
      const lift=.008*span+.029*t**4+.004*h*span-.005*(1-t)**7;
      return shell(s,arc,lift);
    },(t,w,h)=>{
      const green=mix(0x39894a,0xc8df62,.67*t+.29*Math.abs(w)**4+.18*h);
      const pink=mix(0xb0296d,0xff8bba,.19+.5*t+.22*h);
      return pink.lerp(green,THREE.MathUtils.smoothstep(t+.05*w*w,.20,.73));
    },false,21,20);
  }

  for(const side of [-1,1]){
    // The outer rind arcs outward and the sharp point curls back inward.
    // The exposed pulp is convex, thin near the pink rind, with real inset seeds.
    const face=(t,w,h)=>{
      const outerX=cubic(.051,.238,.274,.081,t),outerT=cubic(.156,.252,.523,.646,t);
      const innerX=cubic(.021,.105,.101,.078,t),innerT=cubic(.156,.29,.508,.644,t);
      return [side*THREE.MathUtils.lerp(innerX,outerX,(1+w)/2),
        THREE.MathUtils.lerp(innerT,outerT,(1+w)/2),
        side*.011+.014*Math.sin(PI*t)+h*(.040*Math.sin(PI*t)**.65+.0015)];
    };
    ribbon(m,face,(t,w,h)=>{
      const edge=clamp((Math.abs(w)-.60)*4+.4*Math.max(0,(t-.91)*10));
      const rind=w>0?mix(0x9c225d,0xe656ac,.42+.20*h):mix(0xa51f61,0xf581b5,.48+.2*h);
      const pulp=mix(0xc99dbd,0xffefda,.60+.25*h+.027*Math.sin(t*47+w*7));
      return pulp.lerp(rind,edge);
    },side<0);
    for(let i=0;i<12;i++){
      const t=.14+i*.065;
      for(let j=0;j<3;j++){
        const w=(j-1)*.43+.11*Math.sin(i*4.7+j*3.2);
        const p=face(t,w,Math.sqrt(1-w*w));
        p[2]+=.001;
        m.ball((i+j)%3===0?0x523143:0x342132,p,[.0045,.0068,.0029]);
      }
    }
  }
  return [0,.645,0];
}

// The palm turns with the blade, while the trailing petiole hinges inside
// this rounded socket. Author its length along camera +Z as for the hammer.
function lilyArm(root) {
  const arm=new THREE.Group(),m=new Sculpture();
  arm.name='lily-arm';
  arm.position.set(...lilyWrist);
  arm.userData.tip=[0,0,.45];
  m.tube((x,y,z)=>{
    const angle=Math.atan2(axis.y*y+normal.y*z,x);
    return mix(0x215344,0x72b96b,.45+.32*Math.cos(5*angle));
  },
    [[0,0,0],[0,0,.14],[.012,.014,.29],arm.userData.tip].map(local),[.046,.055,.064,.074]);
  // Overlapping sepals clasp the wrist, with a pink lip like the blade.
  for(let i=0;i<6;i++){
    const a=i*PI/3;
    ribbon(m,(t,w,h)=>{
      const span=Math.sin(PI*t)**.68,angle=a+.23*t+.63*w*span;
      const r=.043+.009*t+span*(.018+.007*h+.005*w*w);
      return local([r*Math.cos(angle),r*Math.sin(angle),-.022+.158*t]);
    },(t,w,h)=>mix(0x287056,0xb3db75,.16+.35*t+.25*h)
      .lerp(new THREE.Color(0xe58ea0),clamp((t-.64)*4)),false,16,16);
  }
  m.finish(arm);
  root.add(arm);
}

function vitoria(m) {
  stem(m,0x28634d,0x9ed888,[0,.424,0]);
  m.ball(0x41875b,local(lilyWrist),[.059,.059,.059]);
  for(const s of [-1,1]){
    bract(m,[s*.02,.26,.012],[s*.085,.432,.019],.033,0x38884e,0xb3d27b);
    bract(m,[s*.015,.38,.025],[s*.115,.476,.020],.028,0x659c4e,0xf6a2be);
  }
  // Sculpt the lily's radiating veins into the surface, so the highlights
  // stay continuous when the player turns the pink edge towards the camera.
  const vein=(u,w)=>{
    const spread=.28+.72*(1+w)/2;
    const rib=(u-.5)/(.092*spread);
    return Math.exp(-((rib-Math.round(rib))**2/.019))*clamp(5-Math.abs(rib))*(1-w*w);
  };
  const leaf=(u,w,h)=>{
    const a=(u-.5)*PI,c=Math.cos(a);
    const x=Math.sin(a)*(.215+.008*w*c);
    const y=.338+c*(.188+.113*w);
    const curled=Math.pow(Math.abs(w),6)*(1+.14*Math.cos(a*17));
    const d=.006+.017*w*w*c+.016*Math.sin(a)**2+.013*h*Math.sqrt(c)+.018*curled*c
      +.0035*vein(u,w)*h;
    return [x,y,d];
  };
  ribbon(m,leaf,(u,w,h)=>{
    const sin=Math.sin(u*PI),stripe=.5+.5*Math.cos((u-.5)*PI*19+w*4);
    const green=mix(0x256d50,0x9bd26d,.26+.25*sin+.17*stripe+.19*h);
    green.lerp(new THREE.Color(0xc0e27e),.74*vein(u,w));
    const rim=mix(0xb34876,0xf2b5a1,.42+.30*h);
    return green.lerp(rim,clamp((Math.abs(w)-.69)*5.5));
  },true,128,48);
  m.tube((x,y,z)=>mix(0x3a8553,0x95c66e,clamp((y-.37)*9)),[[0,.383,.006],[0,.413,.019],[0,.449,.028]],[.023,.027,.011],false,20);
  for(const [u,w,r] of [[.23,.37,.012],[.34,.13,.010],[.57,.48,.014],[.73,.50,.009],[.64,-.08,.008],[.45,.67,.007]]){
    const p=leaf(u,w,Math.sqrt(1-w*w));p[2]+=.28*r;
    m.ball((x,y,z)=>{
      const shine=Math.exp(-(((x-p[0]+r*.29)/(r*.34))**2+((y-p[1]-r*.27)/(r*.30))**2));
      return mix(0x65c4b0,0xe3fff2,.18+.72*shine);
    },p,[r,r*.80,r*.68]);
  }
  return [0,.64,0];
}

// Fingers curl around the same handle that extends through the palm. Each
// phalanx has a softer crease near the knuckle and a small, discolored nail.
function anchorHand(m) {
  const skin=0x5999a4,shade=0x386b7f;
  const coat=0x29465f;
  const wrist=[.091,-.088,.024],elbow=local([.22,-.25,.43]);
  const d=V(elbow).sub(V(wrist)).normalize(),cuff=V(wrist).addScaledVector(d,.067);
  const sleeve=V(wrist).addScaledVector(d,.107);
  m.tube(coat,[cuff.toArray(),sleeve.toArray(),elbow],[.060,.072,.090],false,24);
  m.rod(0xeee2bf,cuff.toArray(),sleeve.toArray(),.065,.068);
  for(const t of [.068,.099]){
    const a=V(wrist).addScaledVector(d,t),b=a.clone().addScaledVector(d,.008);
    m.rod(0xf7e7c3,a.toArray(),b.toArray(),.070,.071);
  }
  m.tube(skin,[wrist,cuff.toArray(),sleeve.toArray()],[.047,.055,.047],false,12);
  m.ball(skin,[.054,-.013,.022],[.057,.074,.048]);
  for(let i=0;i<4;i++){
    const y=.049-i*.029,length=1-i*.06;
    m.tube(skin,[[.078,y,.012],[.054,y+.002,.042],[.014,y,.056],[-.022*length,y-.002,.045],
      [-.043*length,y-.006,.014]],[.016,.015,.016,.014,.0115],false,14);
    m.ball(skin,[.049,y,.039],[.018,.017,.018]);
    m.ball(0xbdd4ba,[-.038*length,y-.006,.025],[.007,.009,.004]);
    m.tube(shade,[[.028,y+.010,.058],[.018,y+.009,.064],[.007,y+.008,.065]],.0017,false,6);
  }
  m.tube(skin,[[.089,.018,.005],[.080,.071,.020],[.038,.092,.044],[-.005,.070,.048]],
    [.024,.021,.017,.014],false,14);
  m.ball(0xc1d0af,[-.004,.071,.056],[.012,.009,.005]);
  // A short seam on the back of the zombie's hand.
  m.tube(shade,[[.084,-.058,.058],[.098,-.038,.054],[.097,-.016,.052]],.0026,false,8);
  for(let i=0;i<3;i++)m.rod(shade,[.089,-.058+i*.014,.058],[.104,-.055+i*.014,.054],.0018);
  const p=V(wrist).addScaledVector(d,.084);
  m.ball(0xeabf69,[p.x+.019,p.y,p.z+.060],[.012,.012,.006]);
}

// A right hand in a leather smith's mitt. The hammer strikes along -X,
// +Y is the length of the handle and +Z is its inward (thumb) side.
function hammerGlove(m){
  const hide=0x774332, shadow=0x422b2b, edge=0xb67647, brass=0xe2a053;
  // Heel, metacarpals and wrist form one continuous padded leather palm.
  const palm=new THREE.SphereGeometry(1,30,22),a=palm.attributes.position;
  for(let i=0;i<a.count;i++){
    const u=a.getX(i),v=a.getY(i),w=a.getZ(i);
    a.setXYZ(i,.032+.073*u-.016*v,.076*v-.013,-.053+.034*w-.006*u);
  }
  palm.computeVertexNormals();m.add(palm,hide);
  m.tube(hide,[[.042,-.011,-.054],[.077,-.03,-.046],[.101,-.055,-.038]],[.047,.056,.044]);
  m.tube(edge,[[.060,.014,-.060],[.089,.004,-.031],[.097,-.048,-.003]],.004);
  // The proximal knuckles sit on the far side. Fingertips close around the
  // grip before the thumb crosses the top two fingers on the camera side.
  for(let i=0;i<4;i++){
    const y=.048-.033*i,z=.042-.003*i;
    m.tube(i%2?0x714032:0x814a34,[[.016,y-.007,-.058],[-.028,y,-.048],[-.053,y,-.019],
      [-.050,y+.002,.016],[-.026,y,z],[.003,y-.005,z+.008],[.022,y-.012,z+.005]],
      [.020,.020,.019,.018,.017,.016,.009],false,20);
    m.ball(0x70412f,[.018,y-.011,z+.005],[.009,.012,.011]);
    m.tube(shadow,[[-.029,y-.009,z+.010],[-.020,y,z+.017],[-.015,y+.008,z+.020]],.0015,false,6);
  }
  m.tube(0x895139,[[.054,-.018,-.052],[.063,.024,-.032],[.061,.047,.005],
    [.045,.049,.038],[.015,.025,.062],[-.010,.018,.062]],
    [.033,.031,.027,.023,.020,.009],false,24);
  m.ball(0x895139,[-.010,.018,.062],[.010,.009,.010]);
  m.tube(edge,[[.047,.064,.027],[.038,.065,.042],[.018,.044,.06],[.006,.036,.061]],.0023);
  // The bracer starts at the wrist. It swivels with the forearm.
  m.rod(shadow,[.076,-.036,-.044],[.123,-.057,-.040],.059,.055);
  m.ball(brass,[.087,-.044,.011],[.009,.009,.005]);
}

// Author along camera +Z. Runtime keeps the elbow at the screen edge as
// the wrist describes an arc, independent of the head's rotation.
function hammerSleeve(root) {
  const joint=new THREE.Group();joint.name='forge-arm';
  const m=new Sculpture(),at=z=>local([0,0,z]);
  m.rod(0x4a3330,at(-.026),at(.058),.048,.067);
  m.rod(0x946142,at(.019),at(.112),.066,.074);
  m.rod(0x573842,at(.108),at(.41),.074,.099);
  for(const z of [.023,.094])m.rod(0xe9a14b,at(z),at(z+.012),.077,.077,24);
  for(let i=0;i<8;i++){
    const a=PI*i/4;
    m.ball(0xd4a056,local([.071*Math.cos(a),.071*Math.sin(a),.062]),[.008,.008,.008]);
  }
  for(const z of [.126,.150])m.rod(0x392e3c,at(z),at(z+.018),.081,.081);
  m.finish(joint);
  root.add(joint);
}

// Left forearm, independent of the right-hand weapon. The emitter mouth
// sits at the group origin, shared with the in-world barrier projection.
function shieldArm(root,forge) {
  const arm=new THREE.Group(),m=new Sculpture();
  arm.name='shield-arm';
  const at=(z,x=0,y=0)=>local([x,y,z]);
  if(forge){
    m.rod(0x5b3c33,at(.23),at(.69),.096,.128,24);
    m.rod(0x443641,at(.14),at(.34),.107,.133,24);
    m.rod(0x62626b,at(.014),at(.23),.088,.107,32);
    for(const [z,r,w] of [[.004,.094,.022],[.18,.112,.031],[.25,.135,.025],[.333,.142,.026]]){
      m.rod(0xb87a42,at(z),at(z+w),r,r,32);
      m.rod(0xf5ba60,at(z),at(z+.006),r+.003,r+.003,32);
    }
    for(let i=0;i<8;i++){
      const a=PI*i/4, x=Math.cos(a),y=Math.sin(a);
      m.rod(0x443641,at(.032,x*.088,y*.088),at(.165,x*.101,y*.101),.012,.013);
      m.ball(0xffce6e,at(.211,x*.106,y*.106),[.011,.011,.011]);
      m.rod(0x936440,at(.27,x*.117,y*.117),at(.333,x*.125,y*.125),.013,.013);
    }
    m.rod(0x4d3830,at(.003),at(.024),.076,.076,32);
    m.ball(0xffbe5d,at(0),[.061,.061,.061],true);
  } else {
    m.tube(0x428552,[at(0),at(.14),at(.36,-.015,-.042),at(.54,-.06,-.094)], [.038,.044,.059,.078]);
    for(let i=0;i<6;i++){
      const angle=i*PI/3;
      ribbon(m,(t,w,h)=>{
        const span=Math.sin(PI*t)**.69, a=angle+.44*w*span;
        const r=.048+span*(.03+.006*h+.006*w*w);
        return at(.17-.22*t,r*Math.cos(a),r*Math.sin(a));
      }, (t,w,h)=>mix(0x28634d,0xb3df7a,.1+.65*t+.18*h)
         .lerp(new THREE.Color(0xf18cab),clamp((t-.69)*3.2)),false,12,12);
    }
    m.ball(0xb9ed87,at(0),[.038,.043,.038]);
  }
  m.finish(arm);
  root.add(arm);
}

function grip(m,forge) {
  const wood=forge?0x674834:0x805d44;
  m.rod(wood,[0,-.15,0],[0,.452,0],.039,.032,16);
  for(let i=0;i<4;i++){
    const a=i*PI/2;
    m.tube(0xb28657,[[Math.cos(a)*.036,-.13,Math.sin(a)*.036],
      [Math.cos(a+.12)*.038,.04,Math.sin(a+.12)*.038],
      [Math.cos(a)*.031,.35,Math.sin(a)*.031]],.0022,false,14);
  }
  for(let i=0;i<6;i++)m.ring(forge?0x483831:0x9b7654,[0,-.102+.030*i,0],.039,.0048,true);
  for(const y of [-.134,.105]) {
    m.rod(forge?0x6c6e72:0xa87343,[0,y-.010,0],[0,y+.010,0],.041,.041);
    m.ring(forge?0xca9665:0xe0b575,[0,y,0],.042,.004,true);
  }
  if(forge)hammerGlove(m);else anchorHand(m);
}

function marujo(m) {
  grip(m,false);
  const iron=(x,y,z)=>mix(0x365262,0x8cb2bb,.38+.28*Math.abs(x)/.22+.17*Math.sin(y*19)+.14*Math.sign(z));
  const copper=0xbf8c52;
  // The crown joins the heavy curved flukes in one forged piece.
  const anchor=new THREE.Shape();
  anchor.moveTo(-.036,.466);anchor.lineTo(.036,.466);
  anchor.quadraticCurveTo(.103,.474,.145,.407);
  anchor.lineTo(.106,.422);anchor.lineTo(.163,.306);anchor.lineTo(.218,.406);anchor.lineTo(.190,.423);
  anchor.quadraticCurveTo(.174,.522,.093,.564);
  anchor.quadraticCurveTo(0,.617,-.093,.564);
  anchor.quadraticCurveTo(-.174,.522,-.19,.423);
  anchor.lineTo(-.218,.406);anchor.lineTo(-.163,.306);anchor.lineTo(-.106,.422);anchor.lineTo(-.145,.407);
  anchor.quadraticCurveTo(-.103,.474,-.036,.466);anchor.closePath();
  m.plate(iron,anchor,0,.060,.010);

  m.plate(0x486673,polygon([[-.035,.224],[.035,.224],[.040,.555],[0,.585],[-.040,.555]]),0,.070,.010);
  m.plate(0x94bbc5,polygon([[-.009,.295],[.009,.295],[.019,.525],[0,.551],[-.019,.525]]),.042,.006,.002);
  // The anchor's stock and rope-wrapped shank retain the warm colors of old
  // deck hardware; the upper eye is attached directly to the pommel.
  m.rod(0x487482,[-.109,.236,0],[.109,.236,0],.027,.027,12);
  for(const s of [-1,1]){
    m.rod(copper,[s*.095,.236,0],[s*.113,.236,0],.032,.029);
    m.ball(0xd8ad72,[s*.113,.236,0],[.012,.026,.026]);
    m.tube(0xa4c3c7,[[s*.042,.525,.035],[s*.105,.502,.035],[s*.145,.462,.035],[s*.167,.419,.033]],
      [.004,.005,.004,.002],false,14);
    m.plate(0x77959e,polygon([[s*.163,.335],[s*.181,.394],[s*.143,.399]].reverse()),.033,.006,.002);
    for(const [x,y] of [[s*.092,.541],[s*.164,.453]]){
      m.ball(copper,[x,y,.033],[.012,.012,.007]);
      m.ball(0xedd0a0,[x-.003,y+.003,.04],[.004,.004,.0025]);
    }
  }
  m.ring(copper,[0,-.178,0],.043,.010);
  m.rod(0x547783,[0,-.155,0],[0,-.129,0],.024,.028);
  // Twisted hemp lies over the shaft. A return strand forms a secured knot.
  const rope=(phase)=>Array.from({length:49},(_,i)=>{
    const s=i/48,a=s*PI*9+phase;
    return [.042*Math.cos(a),.119+s*.097,.042*Math.sin(a)];
  });
  m.tube(0x9e8059,rope(0),.0085,false,52);
  m.tube(0xd5bd85,rope(.65),.0046,false,52);
  m.tube(0xb39a6e,[[-.035,.197,.035],[-.06,.206,.036],[-.055,.238,.032],[-.025,.229,.038],[-.030,.203,.045]],
    .008,false,16);
  m.ball(0xc4a678,[-.043,.204,.034],[.018,.022,.017]);
  return [0,.594,0];
}

function ferreiro(m) {
  grip(m,true);
  const steel=(x,y,z)=>mix(0x3b414d,0xa3b0b5,.30+.15*Math.sign(z)+.25*Math.abs(x)/.2+.18*Math.cos(y*17));
  const brass=0xca894e;
  // A forged central housing and two thick striking cheeks. The extrusion
  // bevels are true facets; copper collars sit flush against the dark steel.
  m.plate(steel,polygon([[-.145,.335],[.145,.335],[.155,.365],[.155,.539],[.126,.569],
    [-.126,.569],[-.155,.539],[-.155,.365]]),0,.139,.013);
  for(const s of [-1,1]){
    m.plate(0x3f4955,rectangle(s*.162,.452,.068,.242),0,.155,.010);
    m.plate(steel,rectangle(s*.186,.452,.045,.258),0,.171,.010);
    // Dark forged face with a ground bevel and bright wear along the sides.
    for(const k of [-1,1]){
      m.rod(0x606772,[s*.209,.358,k*.064],[s*.209,.546,k*.064],.0026,.0026,6);
      m.rod(0x606772,[s*.209,.452+k*.094,-.063],[s*.209,.452+k*.094,.063],.0026,.0026,6);
    }
    m.plate(brass,rectangle(s*.127,.452,.022,.215),0,.159,.005);
    m.plate(0xf2b96b,rectangle(s*.127,.452,.006,.215),.084,.006,.001);
    for(const y of [.373,.529]){
      m.ball(0xc48f55,[s*.164,y,.090],[.011,.012,.005]);
      m.ball(0x35414c,[s*.164,y,.095],[.0045,.007,.002]);
    }
  }
  m.rod(0x404751,[0,.270,0],[0,.365,0],.047,.058,16);
  m.rod(brass,[0,.302,0],[0,.324,0],.052,.054,16);
  m.ring(0xf2bb72,[0,.313,0],.053,.005,true);
  m.plate(0x252d38,polygon([[-.085,.397],[-.067,.373],[.067,.373],[.085,.397],[.085,.505],
    [.064,.531],[-.064,.531],[-.085,.505]]),.075,.016,.006);
  m.plate(0x98643e,polygon([[-.063,.422],[-.027,.422],[-.024,.472],[-.062,.472],[-.080,.493],
    [.067,.493],[.052,.465],[.022,.465],[.026,.422],[.055,.422],[.055,.403],[-.063,.403]]),.089,.009,.003);
  // Molten seams recessed in charcoal grooves. Small forks and hot copper
  // plugs provide the sense of a tool freshly pulled from a forge.
  for(const s of [-1,1]){
    const paths=[
      [[s*.091,.525,.081],[s*.073,.505,.087],[s*.092,.48,.081],[s*.081,.459,.088]],
      [[s*.10,.388,.081],[s*.081,.410,.087],[s*.091,.433,.081],[s*.074,.452,.088]],
      [[s*.090,.480,.082],[s*.105,.49,.081],[s*.114,.515,.081]],
    ];
    for(const pts of paths){
      m.tube(0x25242a,pts,.006,false,12);
      m.tube(0xff7e26,pts.map(([x,y,z])=>[x,y,z+.004]),[.0015,.003,.001],true,12);
    }
    m.ball(0xff9637,[s*.103,.451,.080],[.013,.018,.010],true);
    m.ring(0x9b6e49,[s*.103,.451,.080],.013,.0028);
  }
  return [-.216,.452,0];
}

function ninja(m) {
  const wrap=0x302640, violet=0xc969d4, metal=0x566776;
  m.rod(wrap,[0,-.154,0],[0,.140,0],.038,.037,16);
  for(let i=0;i<7;i++){
    const y=-.12+i*.035;
    for(const side of [-1,1])m.tube(0x805c7d,[
      [side*.027,y-.015,.027],[0,y+.001,.040],[-side*.027,y+.017,.027]
    ],.004,false,10);
  }
  m.rod(metal,[0,-.151,0],[0,-.136,0],.042,.042);
  m.plate(metal,polygon([[-.092,.121],[-.072,.142],[.072,.142],[.092,.121],
    [.064,.105],[-.065,.105]]),0,.052,.007);
  m.rod(violet,[0,.145,0],[0,.178,0],.044,.039);

  // One continuous forged, curved blade, with a ground edge following
  // the asymmetrical sweep of its spine all the way to the point.
  const silhouette=new THREE.Shape();
  silhouette.moveTo(-.039,.166);
  silhouette.quadraticCurveTo(-.060,.350,-.024,.518);
  silhouette.quadraticCurveTo(.026,.689,.151,.787);
  silhouette.quadraticCurveTo(.091,.637,.075,.492);
  silhouette.quadraticCurveTo(.052,.310,.038,.166);
  silhouette.closePath();
  const steel=(x,y,z)=>mix(0x445463,0xb8c9d8,.44+.19*Math.sin(y*12)+.19*Math.sign(z)+.18*Math.abs(x)/.15);
  m.plate(steel,silhouette,0,.022,.008);
  for(const s of [-1,1]){
    const edge=new THREE.Shape();
    edge.moveTo(.151,.787);
    edge.quadraticCurveTo(.091,.637,.075,.492);
    edge.quadraticCurveTo(.052,.310,.038,.166);
    edge.lineTo(.018,.166);
    edge.quadraticCurveTo(.030,.310,.049,.492);
    edge.quadraticCurveTo(.071,.637,.151,.787);
    edge.closePath();
    m.plate(0xe0e4df,edge,s*.016,.004,.001);
    m.tube(0x7896a6,[[s*.002,.192,s*.017],[-.018,.320,s*.017],
      [-.015,.468,s*.017],[.030,.612,s*.014]], [.0022,.0031,.0022,.001],false,24);
  }
  // One closed glove from the knuckles through the heel of the palm.
  // The cuff swings around the padded wrist instead of orbiting the blade.
  const rings=[ // y, centre x/z, radii across/deep
    [-.136,.078,.022,0,0],[-.127,.078,.022,.031,.031],
    [-.110,.078,.022,.046,.046],[-.086,.078,.022,.054,.053],
    [-.062,.070,.021,.055,.052],[-.039,.060,.018,.054,.047],
    [-.010,.055,.014,.052,.047],[.026,.055,.012,.051,.047],
    [.048,.053,.011,.045,.043],[.061,.048,.009,.034,.029],
    [.071,.045,.009,.016,.015],[.074,.045,.009,0,0]
  ];
  ribbon(m,(t,u,v)=>{
    const [y,x,z,w,h]=rings[Math.round(t*(rings.length-1))];
    return [x+w*u,y,z+h*v];
  },(t,u,v)=>mix(wrap,0x51415f,.34+.16*v+.10*u),false,rings.length-1,20);
  for(let i=0;i<4;i++){
    const y=.046-i*.028;
    m.tube(wrap,[[.075,y,.014],[.045,y,.041],[.010,y,.052],[-.026,y,.040],[-.039,y-.008,.012]],
      [.017,.016,.015,.013,.011],false,14);
    m.tube(0x514359,[[.052,y+.008,.042],[.026,y+.008,.056],[.006,y+.006,.057]],.0024,false,8);
  }
  m.tube(wrap,[[.079,-.011,.017],[.071,.053,.027],[.027,.083,.046],[-.005,.064,.042]],
    [.023,.022,.018,.012],false,16);
  return [.151,.787,0];
}

// The pivot is authored in blade space. Only the sleeve extends along +Z,
// so wrist rotation never swings the end of the arm into the picture.
function knifeSleeve(parent,side){
  const joint=new THREE.Group(),m=new Sculpture(),at=z=>local([0,0,z]);
  joint.name='knife-arm';
  joint.position.copy(V([side*.078,-.086,.022]).applyMatrix4(frame));
  joint.userData.tip=[0,0,.48];
  m.tube(0x302d51,[at(.048),at(.13),at(.48)],[.061,.069,.090],false,12);
  m.rod(0x302640,at(-.012),at(.081),.050,.064,20);
  m.rod(0x51415f,at(.029),at(.056),.059,.064,20);
  m.rod(0xc969d4,at(.054),at(.083),.066,.067,20);
  m.rod(0x8e589e,at(.083),at(.089),.067,.066,20);
  m.finish(joint);
  parent.add(joint);
}

// The exporter stores positions and pivots. Bake the reflection and reverse
// the winding so the left glove and bevels keep their outward normals.
function leftHand(geometry) {
  geometry.scale(-1,1,1);
  const index=geometry.index.array;
  for(let i=0;i<index.length;i+=3)[index[i],index[i+1]]=[index[i+1],index[i]];
  return geometry;
}

const sculptors={pitaya,vitoria,marujo,ferreiro,ninja};
export function makeMelee(id) {
  if(!Object.hasOwn(sculptors,id)) return undefined;
  const root=new THREE.Group();root.name='fps';
  root.userData.weaponPose=[.36,-.33,-.77,.2,0,.04];
  const m=new Sculpture(),tip=sculptors[id](m);
  m.finish(root);
  if(id==='ninja'||id==='pitaya'){
    const left=new THREE.Group();left.name=id+'-left';
    for(const mesh of root.children){
      const mirror=new THREE.Mesh(leftHand(mesh.geometry.clone()),mesh.material);
      if(id==='ninja')mirror.name='knife-left';
      left.add(mirror);
    }
    root.add(left);
    if(id==='ninja'){
      knifeSleeve(root,1);
      knifeSleeve(left,-1);
    }
  }
  if(id==='ferreiro')hammerSleeve(root);
  if(id==='vitoria')lilyArm(root);
  if(id==='vitoria'||id==='ferreiro')shieldArm(root,id==='ferreiro');
  const muzzle=new THREE.Object3D();muzzle.name='muzzle';
  muzzle.position.copy(V(tip).applyMatrix4(frame));root.add(muzzle);
  return {root,muzzle};
}
