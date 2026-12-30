import * as THREE from 'three';
import { capim, caminhosDaFazenda, direcao, girassol, soloDoMapa, trilha, tufo } from '../game/stage/folhagem.mjs';

export const MAPS = [
  {id:'vila', name:'Vila dos Ventos', description:'Casas solares, jardins floridos e um moinho à beira-mar.', accent:'#76b94f'},
  {id:'deserto', name:'Mercado das Dunas', description:'Becos de adobe, tecidos coloridos e dunas douradas.', accent:'#e5a246'},
  {id:'neve', name:'Estação da Aurora', description:'Uma estação alpina cercada de pinheiros e montanhas geladas.', accent:'#83c9e1'},
  {id:'neon', name:'Distrito Elétrico', description:'Ruas molhadas, luminosos e arranha-céus à meia-noite.', accent:'#b879ff'},
  {id:'farol', name:'Farol da Maré', description:'Falésias, barcos e construções marítimas de madeira.', accent:'#f0a16a'},
  {id:'ruinas', name:'Jardins Soterrados', description:'Ruínas antigas entre cachoeiras e vegetação tropical.', accent:'#4ab3a3'},
  {id:'vulcao', name:'Forja Rubra', description:'Pedras vulcânicas, rios incandescentes e fornalhas.', accent:'#ef6944'},
  {id:'fungos', name:'Bosque Bioluminescente', description:'Cogumelos gigantes, esporos e luzes de outro mundo.', accent:'#ba83ed'},
  {id:'fazenda', name:'Vale dos Girassóis', description:'Celeiros, pomares e campos ondulados ao pôr do sol.', accent:'#ffbe46'},
  {id:'canais', name:'Canais de Lótus', description:'Pavilhões, jardins aquáticos e pontes ornamentadas.', accent:'#ed90b1'},
  {id:'porto', name:'Estaleiro das Sucatas', description:'Contêineres, guindastes e maquinário de um velho porto.', accent:'#f9ae51'},
  {id:'outono', name:'Santuário das Folhas', description:'Templos de pedra e cobre entre árvores de outono.', accent:'#e67d45'},
];

function randomGenerator(seed) {
  let n = seed;
  return () => {
    n = (Math.imul(n, 1664525) + 1013904223) | 0;
    return (n >>> 0) / 4294967296;
  };
}

const colorCache = new Map();
function color(value) {
  if (!colorCache.has(value)) colorCache.set(value, new THREE.Color(value));
  return colorCache.get(value);
}

const geometryCache = new Map();
function geometry(key, create) {
  if (!geometryCache.has(key)) {
    const g = create();
    geometryCache.set(key, g.index ? g.toNonIndexed() : g);
    if (g.index) g.dispose();
  }
  return geometryCache.get(key);
}

const boxGeometry = geometry('box', () => new THREE.BoxGeometry(1,1,1));
const sphereGeometry = geometry('sphere', () => new THREE.SphereGeometry(1,10,6));
const detailSphere = geometry('detailSphere', () => new THREE.SphereGeometry(1,6,4));
const rockGeometry = geometry('rock', () => new THREE.IcosahedronGeometry(1,0));
const fineRockGeometry = geometry('rock2', () => new THREE.IcosahedronGeometry(1,1));
const circleGeometry = geometry('circle', () => new THREE.CircleGeometry(1,24).rotateX(-Math.PI/2));
const cylinderGeometry = geometry('cylinder', () => new THREE.CylinderGeometry(1,1,1,12));
const coneGeometry = geometry('cone', () => new THREE.ConeGeometry(1,1,12));
const gableGeometry = geometry('gable', () => {
  const g = new THREE.BufferGeometry();
  const a = [-.5,0,-.5], b=[.5,0,-.5], c=[0,1,-.5];
  const d = [-.5,0,.5], e=[.5,0,.5], f=[0,1,.5];
  g.setAttribute('position',new THREE.Float32BufferAttribute([...a,...c,...b, ...d,...e,...f, ...a,...d,...f,...a,...f,...c, ...c,...f,...e,...c,...e,...b, ...a,...b,...e,...a,...e,...d],3));
  g.computeVertexNormals();
  return g;
});

class Batch {
  constructor(group, material, cast = true, receive = true) {
    this.group = group;
    this.material = material;
    this.cast = cast;
    this.receive = receive;
    this.p = [];
    this.n = [];
    this.c = [];
    this.matrix = new THREE.Matrix4();
    this.normalMatrix = new THREE.Matrix3();
    this.q = new THREE.Quaternion();
    this.euler = new THREE.Euler();
    this.position = new THREE.Vector3();
    this.scale = new THREE.Vector3();
    this.v = new THREE.Vector3();
  }
  add(g, x,y,z,sx,sy,sz,tone, rx=0,ry=0,rz=0) {
    this.euler.set(rx,ry,rz);
    this.q.setFromEuler(this.euler);
    this.matrix.compose(this.position.set(x,y,z),this.q,this.scale.set(sx,sy,sz));
    this.normalMatrix.getNormalMatrix(this.matrix);
    const positions = g.attributes.position.array;
    const normals = g.attributes.normal.array;
    const tint = g.attributes.color?.array;
    const col = color(tone);
    for(let i=0;i<positions.length;i+=3) {
      this.v.fromArray(positions,i).applyMatrix4(this.matrix);
      this.p.push(this.v.x,this.v.y,this.v.z);
      this.v.fromArray(normals,i).applyNormalMatrix(this.normalMatrix);
      this.n.push(this.v.x,this.v.y,this.v.z);
      if(tint)this.c.push(col.r*tint[i],col.g*tint[i+1],col.b*tint[i+2]);
      else this.c.push(col.r,col.g,col.b);
    }
  }
  finish() {
    if(!this.p.length) return;
    const g = new THREE.BufferGeometry();
    g.setAttribute('position',new THREE.Float32BufferAttribute(this.p,3));
    g.setAttribute('normal',new THREE.Float32BufferAttribute(this.n,3));
    g.setAttribute('color',new THREE.Float32BufferAttribute(this.c,3));
    g.computeBoundingSphere();
    const mesh = new THREE.Mesh(g,this.material);
    mesh.castShadow = this.cast;
    mesh.receiveShadow = this.receive;
    this.group.add(mesh);
    this.p=[]; this.n=[]; this.c=[];
    return mesh;
  }
}

function createSky(scene, theme) {
  const sky = new THREE.Mesh(new THREE.SphereGeometry(220,32,20), new THREE.ShaderMaterial({
    uniforms: {
      zenith:{value:color(theme.sky)}, horizon:{value:color(theme.fog)},
      solar:{value:color(theme.solar ?? '#ffefcb')}, sunDirection:{value:new THREE.Vector3(...theme.sun).normalize()},
      glow:{value:theme.glow ?? .21},
    },
    side: THREE.BackSide,
    depthWrite:false,
    vertexShader:`varying vec3 vDirection;
      void main(){vDirection=position; gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.0);}`,
    fragmentShader:`uniform vec3 zenith; uniform vec3 horizon; uniform vec3 solar; uniform vec3 sunDirection; uniform float glow;
      varying vec3 vDirection;
      void main(){vec3 d=normalize(vDirection); float height=smoothstep(-.11,.72,d.y);
      float disc=pow(max(dot(d,sunDirection),0.0),180.0);
      float shine=pow(max(dot(d,sunDirection),0.0),12.0);
      vec3 c=mix(horizon,zenith,height); c=mix(c,solar, glow*shine+disc*.65);
      gl_FragColor=vec4(c,1.0);
      #include <tonemapping_fragment>
      #include <colorspace_fragment>
      }`
  }));
  sky.renderOrder=-1;
  scene.add(sky);
}

function worldBuilder(scene, theme, seed, canPlant) {
  const rng=randomGenerator(seed);
  const staticGroup = new THREE.Group();
  scene.add(staticGroup);
  const material = new THREE.MeshStandardMaterial({vertexColors:true, roughness:.87});
  // Fine world-space texture strengthens the hand-painted surfaces, including
  // the ground and walls, without any external textures or separate draw calls.
  material.onBeforeCompile = shader => {
    shader.vertexShader=shader.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vPaintWorld;')
      .replace('#include <begin_vertex>','#include <begin_vertex>\nvPaintWorld=(modelMatrix*vec4(position,1.0)).xyz;');
    shader.fragmentShader=shader.fragmentShader.replace('#include <common>', `#include <common>
      varying vec3 vPaintWorld;
      float paintHash(vec2 p){ return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453); }
      float paintNoise(vec2 p){ vec2 i=floor(p), f=fract(p); f=f*f*(3.0-2.0*f);
        return mix(mix(paintHash(i),paintHash(i+vec2(1.,0.)),f.x),mix(paintHash(i+vec2(0.,1.)),paintHash(i+vec2(1.,1.)),f.x),f.y); }
    `).replace('#include <color_fragment>',`#include <color_fragment>
      vec2 paintUv=vPaintWorld.xz+vPaintWorld.y*vec2(.79,.51);
      float mottle=paintNoise(paintUv*2.25);
      float grain=paintNoise(paintUv*22.0);
      float variation=.91+.16*mottle+.075*grain;
      diffuseColor.rgb*=variation;
    `);
  };
  const brightMaterial = new THREE.MeshBasicMaterial({vertexColors:true});
  const solidBatch = new Batch(staticGroup,material,true,true);
  const terrainBatch = new Batch(staticGroup,material,false,true);
  // Keep the dirt tracks separate from steps, building trim and painted shadows.
  const trails = new Batch(staticGroup,material,false,true);
  const distanceBatch = new Batch(staticGroup,material,false,false);
  const glowBatch = new Batch(staticGroup,brightMaterial,false,false);
  const animations=[];
  const obstacles=[];
  const paving=[];
  const shotMeshes=new Map();
  const rand=(a,b)=>a+(b-a)*rng();
  const choose=(arr)=>arr[Math.floor(rng()*arr.length)];
  const layout=theme.layout;
  const zones=layout.zones;
  const pickups=layout.pickups;
  const spawnRandom=randomGenerator(seed+371);
  const spawns=layout.spawns.map(([x,z],i) => {
    const shift=Math.round(spawnRandom()*4-2);
    if(i===2)return [0,-20];
    if(Math.abs(z)>=19)return [Math.max(-21,Math.min(21,x+shift)),z];
    return [x,Math.max(-20,Math.min(20,z+shift*2))];
  });
  function free(x,z,w,d) {
    if(Math.abs(x)+w/2>22 || Math.abs(z)+d/2>22) return false;
    const avoid = [[0,0,3.1],[0,6,3.1],...zones.map(([x,z])=>[x,z,2.9]),...pickups.map(([x,z])=>[x,z,1.2]),...spawns.map(([x,z])=>[x,z,1.1])];
    if(avoid.some(([a,b,r]) => Math.hypot(Math.max(Math.abs(x-a)-w/2,0), Math.max(Math.abs(z-b)-d/2,0))<r)) return false;
    if(z<7 && z>-21 && Math.abs(x)<w/2+2.0) return false;
    return !obstacles.some(o => Math.abs(x-o.x)<(w+o.w)/2+.7 && Math.abs(z-o.z)<(d+o.d)/2+.7);
  }
  function obstacle(x,z,w,d,h,drawCover) {
    if(!free(x,z,w,d)) return false;
    const part={x,z,w,d,h};
    obstacles.push(part);
    // Retain rendered triangles for irregular cover. The footprint still
    // determines where a character can stand, independently of the canopy.
    if(drawCover){
      const first=solidBatch.p.length;
      drawCover();
      shotMeshes.set(part,solidBatch.p.slice(first));
    }
    return true;
  }
  function box(x,y,z,w,h,d,c,rx=0,ry=0,rz=0,b=solidBatch) { b.add(boxGeometry,x,y,z,w,h,d,c,rx,ry,rz); }
  function ball(x,y,z,w,h,d,c,b=solidBatch) { b.add(Math.max(w,h,d)<.36?detailSphere:sphereGeometry,x,y,z,w,h,d,c); }
  function stone(x,y,z,w,h,d,c,ry=0,b=solidBatch,fine=false) { b.add(fine?fineRockGeometry:rockGeometry,x,y,z,w,h,d,c,0,ry,0); }
  function disc(x,y,z,w,d,c,b=terrainBatch) { b.add(circleGeometry,x,y,z,w,1,d,c); }
  function cyl(x,y,z,r,h,c,b=solidBatch,rx=0,ry=0,rz=0) { b.add(cylinderGeometry,x,y,z,r,h,r,c,rx,ry,rz); }
  function cone(x,y,z,r,h,c,b=solidBatch) { b.add(coneGeometry,x,y,z,r,h,r,c); }
  function taper(x,y,z,r,top,h,c,b=solidBatch) {
    const g=geometry('taper'+top,()=>new THREE.CylinderGeometry(top,1,1,12));
    b.add(g,x,y,z,r,h,r,c);
  }
  function roof(x,y,z,w,h,d,c,b=solidBatch,ry=0) { b.add(gableGeometry,x,y,z,w,h,d,c,0,ry,0); }
  function rod(a,b,r,c,batch=solidBatch) {
    const dx=b[0]-a[0],dy=b[1]-a[1],dz=b[2]-a[2];
    const len=Math.hypot(dx,dy,dz);
    const q=new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0,1,0),new THREE.Vector3(dx,dy,dz).normalize());
    const e=new THREE.Euler().setFromQuaternion(q);
    batch.add(cylinderGeometry,(a[0]+b[0])/2,(a[1]+b[1])/2,(a[2]+b[2])/2,r,len,r,c,e.x,e.y,e.z);
  }
  function patch(x,z,w,d,c,y=.012,ry=0,batch=terrainBatch) {
    box(x,y-.018,z,w,.036,d,c,0,ry,0,batch);
  }
  function path(points,width,c,edge) {
    paving.push({points,radius:width/2+(edge ? .24 : .08)});
    for(let j=0;j<points.length-1;j++) {
      const [x,z]=points[j], [a,b]=points[j+1];
      const len=Math.hypot(a-x,b-z), angle=Math.atan2(a-x,b-z);
      // Neon and Porto have level streets with straight, painted kerbs.
      if(edge && !theme.flat){
        const strip=trilha(len,width,c,edge,direcao(x,z));
        trails.add(strip,(x+a)/2,0,(z+b)/2,1,1,1,'#ffffff',0,angle);
        disc(a,.023,b,width/2,width/2,c,trails);
        continue;
      }
      const count=Math.ceil(len/2.5);
      for(let k=0;k<count;k++){
        const t=(k+.5)/count;
        if(edge) patch(x+(a-x)*t,z+(b-z)*t,width+.4,len/count+.12,edge,.007,angle,trails);
        patch(x+(a-x)*t,z+(b-z)*t,width,len/count+.07,c,.021,angle,trails);
      }
      disc(a,.023,b,width/2,width/2,c,trails);
    }
  }
  function shadow(x,z,w,d,c=theme.shadow) { disc(x,.005,z,w,d,c); }
  function cloud(x,y,z,s=1,tone=theme.cloud) {
    if(!tone)return;
    const lumps=[[-2,0,.2,2.5,1.2,1.25],[-.3,.5,0,2.3,1.85,1.6],[1.8,-.1,.2,2.4,1.4,1.4],[3,-.25,0,1.4,.8,.9],[-3,-.3,.1,1.2,.7,.8]];
    for(const [dx,dy,dz,w,h,d] of lumps) ball(x+dx*s,y+dy*s,z+dz*s,w*s,h*s,d*s,tone,distanceBatch);
  }
  function tree(x,z,s=1,type='round',b=solidBatch,palette=theme.leaves) {
    const bark=theme.bark??'#806249';
    if(type==='pine') {
      taper(x,s*.9,z,.24*s,.62,2.2*s,bark,b);
      for(let j=0;j<3;j++) {
        cone(x,(2.1+j*1.23)*s,z,(1.52-j*.34)*s,2.2*s,choose(palette),b);
        if(theme.snow) cone(x,(2.48+j*1.23)*s,z,(1.25-j*.30)*s,1.9*s,'#eaf7ff',b);
      }
    } else if(type==='palm') {
      cyl(x,2.1*s,z,.22*s,4.2*s,bark,b,0,0,-.1);
      for(let j=0;j<8;j++) {
        const angle=j*Math.PI/4;
        b.add(sphereGeometry,x+Math.cos(angle)*1.2*s,4.1*s,z+Math.sin(angle)*1.2*s,1.9*s,.17*s,.55*s,choose(palette),0,-angle, -.17);
      }
      ball(x,4*s,z,.42*s,.55*s,.42*s,'#875a34',b);
    } else {
      taper(x,1.05*s,z,.3*s,.65,2.1*s,bark,b);
      rod([x,1.2*s,z],[x-.65*s,2.8*s,z+.2*s],.13*s,bark,b);
      rod([x,1.4*s,z],[x+.75*s,2.65*s,z],.14*s,bark,b);
      for(let j=0;j<5;j++) {
        const a=j*Math.PI*2/5;
        ball(x+Math.cos(a)*.76*s, (2.9+rand(-.15,.45))*s,z+Math.sin(a)*.76*s,1.14*s,1.27*s,1.0*s,choose(palette),b);
      }
      ball(x,3.7*s,z,1.14*s,1.4*s,1.13*s,choose(palette),b);
    }
  }
  function bush(x,z,s=1,palette=theme.leaves,b=solidBatch) {
    for(let j=0;j<3;j++)ball(x+(j-1)*.43*s,(.38+.12*(j%2))*s,z+rand(-.2,.2)*s,.59*s,.6*s,.58*s,choose(palette),b);
  }
  function grass(x,z,s=1,tone=choose(theme.leaves)) {
    if(canPlant&&!canPlant(x,z,s*.53))return;
    solidBatch.add(capim,x,0,z,s,s,s,tone,0,direcao(x,z));
  }
  function flower(x,z,s=1,tone='#f4da55') {
    const h=rand(.22,.42)*s;
    if(canPlant&&!canPlant(x,z,s*.18))return;
    cyl(x,h*.5-.04,z,.022*s,h+.08,'#45854b');
    ball(x-.07*s,h*.5,z,.11*s,.038*s,.06*s,'#6eb45a');
    for(let j=0;j<5;j++) {
      const a=j*Math.PI*2/5;
      ball(x+Math.cos(a)*.077*s,h,z+Math.sin(a)*.077*s,.072*s,.035*s,.072*s,tone);
    }
    ball(x,h+.025*s,z,.055*s,.035*s,.055*s,'#eebc37');
  }
  function fence(x,z,length,axis='x',tone='#e3e0c5') {
    const n=Math.max(2,Math.round(length/1.3));
    for(let j=0;j<=n;j++){
      const dx=axis==='x' ? -length/2+j*length/n:0;
      const dz=axis==='z' ? -length/2+j*length/n:0;
      box(x+dx,.48,z+dz,.13,.96,.13,tone);
      cone(x+dx,1.02,z+dz,.105,.18,tone);
    }
    for(const y of [.36,.7])box(x,y,z,axis==='x'?length:.11,.11,axis==='z'?length:.11,tone);
  }
  function crate(x,z,w=1.4,d=1.3,h=1.35,tone='#ad7444',inside=true) {
    if(inside&&!obstacle(x,z,w,d,h))return;
    shadow(x,z,w*.66,d*.71);
    box(x,h/2,z,w,h,d,tone);
    for(const y of [.11,h-.11]) {
      box(x,y,z+d/2+.018,w+.09,.15,.09,'#6e5037');
      box(x,y,z-d/2-.018,w+.09,.15,.09,'#6e5037');
      box(x-w/2-.018,y,z,.09,.15,d+.09,'#6e5037');
      box(x+w/2+.018,y,z,.09,.15,d+.09,'#6e5037');
    }
    for(const side of [-1,1]) {
      box(x+side*(w/2-.08),h/2,z+d/2+.035,.16,h,.075,'#d2a361');
      box(x+side*(w/2-.08),h/2,z-d/2-.035,.16,h,.075,'#d2a361');
    }
    box(x,h/2,z+d/2+.04,.13,Math.hypot(w,h)*.85,.09,'#d2a361',0,0,-Math.atan(w/h));
    for(let j=-1;j<=1;j++)box(x+j*w*.23,h+.014,z,.025,.03,d*.86,'#86613d');
  }
  function terrain() {
    const g=new THREE.PlaneGeometry(180,180,60,60).rotateX(-Math.PI/2);
    const p=g.attributes.position;
    const colors=[];
    for(let j=0;j<p.count;j++){
      const x=p.getX(j),z=p.getZ(j);
      const a=Math.sin(x*.18)*Math.cos(z*.14), b=Math.sin((x+z)*.33);
      const col=color(theme.ground).clone().lerp(color(theme.ground2),.35+a*.19+b*.12+rand(0,.14));
      colors.push(col.r,col.g,col.b);
      if(Math.max(Math.abs(x),Math.abs(z))>27 && !theme.flat) p.setY(j,Math.sin(x*.074)*Math.cos(z*.081)*1.7-.19);
      else p.setY(j,-.06);
    }
    g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
    g.computeVertexNormals();
    const m=new THREE.Mesh(g,material); m.receiveShadow=true; staticGroup.add(m);
    m.userData.soil=theme.soil;
    // the tessellated plain stays exactly flat inside the arena.
  }
  function finish() {
    solidBatch.finish(); terrainBatch.finish(); distanceBatch.finish(); glowBatch.finish();
    const trail=trails.finish();
    if(trail){
      trail.userData.soil=theme.soil+1;
      trail.userData.road=true;
    }
    return {obstacles, shotMeshes, zones, spawns, pickups, paving, update:(time, dt)=>{ for(const animate of animations) animate(time,dt); }};
  }
  function dynamic(x,y,z,build,animate) {
    const group=new THREE.Group(); group.position.set(x,y,z); scene.add(group);
    const batch=new Batch(group,material,true,true);
    build(batch); batch.finish();
    animations.push((time,dt)=>animate(group,time,dt));
    return group;
  }
  scene.background=color(theme.fog);
  scene.fog=new THREE.Fog(color(theme.fog),theme.fogNear??48,theme.fogFar??134);
  createSky(scene,theme);
  const hemisphere=new THREE.HemisphereLight(color(theme.skyLight??theme.sky),color(theme.groundLight??theme.ground),theme.ambient??1.6);
  scene.add(hemisphere);
  const sunlight=new THREE.DirectionalLight(color(theme.solar??'#fff2d9'),theme.intensity??2.7);
  sunlight.position.set(...theme.sun); sunlight.target.position.set(0,0,0);
  sunlight.castShadow=true;
  sunlight.shadow.mapSize.set(1024,1024);
  Object.assign(sunlight.shadow.camera,{left:-31,right:31,top:31,bottom:-31,near:1,far:140});
  sunlight.shadow.bias=-.0003; sunlight.shadow.normalBias=.035;
  scene.add(sunlight,sunlight.target);
  function atmosphereLight(x,y,z,tone,intensity,distance){
    const point=new THREE.PointLight(tone,intensity,distance,1.5);
    point.position.set(x,y,z); scene.add(point);
  }
  terrain();
  // layered clouds occupy the distant sky above the silhouette of the arena.
  if(theme.cloud) {
    for(let j=0;j<14;j++){
      const a=j/14*Math.PI*2+rand(-.12,.12), dist=rand(69,100);
      cloud(Math.cos(a)*dist,rand(17,31),Math.sin(a)*dist,rand(1.65,3.7));
    }
  }
  return {rand,choose,free,obstacle,box,ball,stone,disc,cyl,cone,taper,roof,rod,patch,path,paving,shadow,cloud,tree,bush,grass,flower,fence,crate,solidBatch,terrainBatch,distanceBatch,glowBatch,trails,finish,dynamic,theme,obstacles,atmosphereLight};
}

// Layout values are shared by the visual scene and its collision placement.
const commonSpawns=[[-20,-20],[-9,-21],[0,-20],[10,-21],[20,-20],[-21,2],[21,2],[-19,20],[19,20],[0,21]];
const layouts = {
  vila:{zones:[[-12,-8],[12,-7],[0,-13]],pickups:[[-8,5],[8,5],[-16,-15],[16,-15],[1,16],[-15,16]],spawns:commonSpawns},
  deserto:{zones:[[-13,7],[11,-9],[-5,-15]],pickups:[[-5,10],[4,-7],[-18,-14],[13,13],[2,17],[17,-17]],spawns:commonSpawns},
  neve:{zones:[[-14,-6],[12,7],[3,-16]],pickups:[[-6,-2],[8,-7],[-17,12],[14,-16],[0,18],[5,10]],spawns:commonSpawns},
  neon:{zones:[[-11,-13],[13,-3],[-9,12]],pickups:[[-5,-7],[9,8],[-1,17],[17,-15],[-17,5],[5,-16]],spawns:commonSpawns},
  farol:{zones:[[-12,-8],[13,9],[5,-15]],pickups:[[-8,5],[8,-4],[-17,-16],[17,16],[0,18],[-14,13]],spawns:commonSpawns},
  ruinas:{zones:[[-15,4],[13,-10],[-6,-15]],pickups:[[-5,-5],[9,4],[-17,-16],[14,14],[0,19],[-12,14]],spawns:commonSpawns},
  vulcao:{zones:[[-11,-12],[13,4],[-10,13]],pickups:[[-5,-4],[7,-9],[-18,4],[17,-16],[0,18],[13,16]],spawns:commonSpawns},
  fungos:{zones:[[-14,-10],[12,-5],[6,15]],pickups:[[-7,6],[6,-10],[-17,15],[16,12],[0,-17],[-3,17]],spawns:commonSpawns},
  fazenda:{zones:[[-13,-8],[13,-11],[9,12]],pickups:[[-7,5],[7,-4],[-17,13],[17,7],[0,-18],[-5,17]],spawns:commonSpawns},
  canais:{zones:[[-13,-4],[14,5],[0,-15]],pickups:[[-7,8],[7,-7],[-15,-15],[15,-17],[0,18],[14,16]],spawns:commonSpawns},
  porto:{zones:[[-13,6],[13,-10],[-4,-14]],pickups:[[-6,-3],[8,5],[-16,-16],[16,15],[0,18],[14,-19]],spawns:commonSpawns},
  outono:{zones:[[-14,-9],[11,9],[6,-15]],pickups:[[-8,5],[6,-5],[-16,15],[16,-17],[0,18],[-5,-17]],spawns:commonSpawns},
};

const themes = {
  vila:{sky:'#58b9e8',fog:'#cadfea',ground:'#82b94a',ground2:'#a2d264',shadow:'#609443',leaves:['#49994d','#69b850','#84c257'],sun:[-34,49,23],cloud:'#fff8eb',solar:'#fff0d4',skyLight:'#d9f1ff'},
  deserto:{sky:'#60bfd8',fog:'#f2d99f',ground:'#d4a15c',ground2:'#ecc17d',shadow:'#b98c4d',leaves:['#517f4d','#72974e','#a8b45d'],sun:[-41,52,-17],cloud:'#fff0d6',solar:'#fff0c7',skyLight:'#f7f5e3'},
  neve:{sky:'#6a91c8',fog:'#dceaf6',ground:'#dae9f2',ground2:'#f0f7fb',shadow:'#adccd8',leaves:['#31586a','#42777c','#608c90'],bark:'#695b59',sun:[-38,31,7],cloud:'#edf6ff',solar:'#f9dbcb',snow:true,skyLight:'#cee3ff'},
  neon:{sky:'#191437',fog:'#25254e',ground:'#37374e',ground2:'#57596a',shadow:'#28243f',leaves:['#4e5777','#676294'],sun:[18,38,-25],solar:'#b6c2ff',skyLight:'#aaa5f0',groundLight:'#5a4a76',ambient:1.25,intensity:1.8,flat:true,fogNear:42,fogFar:105},
  farol:{sky:'#78b6c1',fog:'#d6e1d3',ground:'#a0ae79',ground2:'#c2c391',shadow:'#7b956f',leaves:['#648956','#7aab67','#a2b870'],sun:[-45,27,-20],cloud:'#e8e4d6',solar:'#ffddaa',skyLight:'#e8f1e9'},
  ruinas:{sky:'#71bebe',fog:'#c5dec8',ground:'#688e50',ground2:'#9eb66b',shadow:'#4a7546',leaves:['#267a61','#499c67','#70b56e'],sun:[-30,54,11],cloud:'#eef4d5',solar:'#fff2c1',skyLight:'#cceee1',fogNear:34,fogFar:113},
  vulcao:{sky:'#52445f',fog:'#b2756e',ground:'#655458',ground2:'#80615c',shadow:'#453942',leaves:['#695456','#765653'],sun:[-25,38,-36],solar:'#ffb18d',skyLight:'#cfb4c4',groundLight:'#9b6558',ambient:1.3,intensity:2.0,cloud:'#b89b9e'},
  fungos:{sky:'#444679',fog:'#7779a5',ground:'#625b79',ground2:'#837b9a',shadow:'#4e455f',leaves:['#678b9e','#8497ac','#8e7fb2'],sun:[25,32,-22],solar:'#b5d5ff',skyLight:'#aaa9ed',groundLight:'#846c99',ambient:1.45,intensity:1.8,fogNear:34,fogFar:105},
  fazenda:{sky:'#e9ae89',fog:'#f6d1a4',ground:'#8da757',ground2:'#b8bc6c',shadow:'#738a45',leaves:['#789848','#a1b451','#c4ba58'],sun:[-47,21,-20],cloud:'#ffe2bd',solar:'#ffdab0',skyLight:'#fff0d9',glow:.45},
  canais:{sky:'#82c2d1',fog:'#dfdfd2',ground:'#a3b28a',ground2:'#c4cd9b',shadow:'#82956f',leaves:['#609b78','#87b88a','#cf839b'],sun:[-34,53,-7],cloud:'#fff4e6',solar:'#fff2cb',skyLight:'#e9f7f4'},
  porto:{sky:'#91b2c5',fog:'#cbd5d6',ground:'#858b90',ground2:'#abb1b0',shadow:'#5e7075',leaves:['#5f896f','#759681'],sun:[-22,50,-22],cloud:'#e9f0ef',solar:'#fff2dc',skyLight:'#ecf8ff',flat:true},
  outono:{sky:'#88bbcd',fog:'#f2daba',ground:'#b39e65',ground2:'#cfbd7b',shadow:'#948052',leaves:['#bc6a42','#e29045','#e4b355','#ca8152'],sun:[-36,36,-15],cloud:'#fff2db',solar:'#ffdfb2',skyLight:'#ffead2'},
};

// Small architectural kits share construction methods while preserving the themes.
function cottage(w,x,z,width,depth,height,wall,tile,inside=true,style='village') {
  const {box,roof,cyl,cone,shadow,obstacle,rand,choose}=w;
  if(inside&&!obstacle(x,z,width,depth,height+1.6))return;
  const trim=style==='alpine'?'#654f43':'#f8e5c7';
  const frame=style==='alpine'?'#a37556':'#9f704d';
  const roofTrim=style==='alpine'?'#5b4746':'#a65b48';
  shadow(x,z,width*.61,depth*.68);
  box(x,height/2,z,width,height,depth,wall);
  box(x,.18,z,width+.09,.36,depth+.09,style==='alpine'?'#9dadaf':'#e6cba1');
  roof(x,height-.01,z,width+.58,height*.51,depth+.65,tile);
  const pitch=height*.51/((width+.58)/2), angle=Math.atan(pitch);
  for(const side of [-1,1]){
    for(let i=0;i<Math.ceil(depth/.43);i++){
      const dz=-depth/2-.22+i*.43;
      const run=(width+.58)/2;
      box(x+side*run/2,height+height*.255+.037,z+dz,Math.hypot(run,height*.51)+.03,.055,.085,style==='alpine'?'#f0f4f6':choose([tile,roofTrim]),0,0,-side*angle);
    }
    box(x+side*(width+.42)/2,height-.05,z,.13,.2,depth+.8,roofTrim);
  }
  box(x,height+height*.51,z,.18,.14,depth+.8,roofTrim);
  // Decorative gable trim and a small attic shutter.
  for(const side of [-1,1]){
    box(x+side*(width+.36)*.25,height+height*.255,z+depth/2+.34,Math.hypot((width+.58)*.5,height*.51),.13,.13,roofTrim,0,0,-side*angle);
  }
  box(x,height+.41,z+depth/2+.31,.64,.55,.12,trim);
  box(x,height+.41,z+depth/2+.39,.48,.40,.08,'#517b89');
  box(x,height+.41,z+depth/2+.43,.045,.38,.05,frame);
  for(let k=0;k<2;k++){
    for(const a of [-1,1])box(x+a*(width/2-.23),.58+k*1.06,z+depth/2+.04,.36,.14,.07,style==='alpine'?'#9c816c':'#dcbe9c');
  }
  const front=z+depth/2+.035;
  box(x,.83,front,.82,1.66,.1,trim);
  box(x,.82,front+.065,.69,1.52,.075,style==='alpine'?'#6f5542':'#72564b');
  box(x+.21,.83,front+.12,.05,.07,.03,'#d6bb75');
  box(x,.10,front+.27,1.0,.20,.56,'#d8cab1');
  for(const side of [-1,1]){
    const wx=x+side*width*.31;
    box(wx,height*.57,front,.88,1.02,.1,trim);
    box(wx,height*.57,front+.067,.73,.83,.08,'#4d7c91');
    box(wx,height*.57,front+.119,.06,.85,.045,frame);
    box(wx,height*.57,front+.121,.75,.06,.045,frame);
    box(wx-.49,height*.57,front+.06,.19,.94,.08,style==='alpine'?frame:'#70a99d');
    box(wx+.49,height*.57,front+.06,.19,.94,.08,style==='alpine'?frame:'#70a99d');
    box(wx,height*.57-.52,front+.10,1,.12,.3,trim);
    if(style==='village'){
      box(wx,height*.57-.56,front+.19,.87,.23,.28,'#a16e54');
      for(let j=0;j<4;j++){
        w.ball(wx-.30+j*.20,height*.57-.34,front+.19,.09,.09,.09,w.choose(['#ee8366','#f1cb59','#edabcb']));
        w.ball(wx-.30+j*.20,height*.57-.40,front+.20,.12,.075,.11,'#75a45a');
      }
      if(width>4.2)for(let j=0;j<5;j++){
        const awning=wall==='#e8b3a0'?'#70a9a3':tile;
        box(wx-.44+j*.22,height*.57+.63,front+.23,.22,.055,.54,j%2?awning:'#f6e4c5',-.28);
        box(wx-.44+j*.22,height*.57+.47,front+.50,.22,.16,.045,j%2?awning:'#f6e4c5');
      }
    } else {
      box(wx,height*.57+.53,front+.12,1.04,.13,.34,'#e5edf0');
    }
    const sx=x+side*(width/2+.025);
    for(const tz of [-depth*.23,depth*.25]){
      box(sx,height*.57,z+tz,.1,.99,.77,trim);
      box(sx+side*.057,height*.57,z+tz,.07,.82,.61,'#527c89');
      box(sx+side*.095,height*.57,z+tz,.07,.08,.67,frame);
      box(sx+side*.095,height*.57,z+tz,.07,.85,.07,frame);
    }
  }
  box(x-width*.22,height+height*.42,z-depth*.25,.39,1.6,.48,'#b58062');
  box(x-width*.22,height+height*.42+.79,z-depth*.25,.5,.15,.61,trim);
  cyl(x+width*.27,.34,front+.27,.31,.66,'#ab6e4c');
  if(style==='village'){
    w.bush(x+width*.27,front+.3,.43,['#5c9953','#6db75a']);
    for(let i=0;i<4;i++)w.flower(x+width*.27+rand(-.18,.18),front+.3+rand(-.16,.16),.70,choose(['#ff7164','#f2cb4c','#f3a0a8']));
  }
}

function planter(w,x,z,length=3,width=.85,tone='#efcf9b',inside=true,flowers=true){
  if(inside&&!w.obstacle(x,z,length,width,.82))return;
  w.shadow(x,z,length*.57,width*.72);
  w.box(x,.29,z,length,.58,width,tone);
  w.box(x,.59,z,length+.12,.15,width+.13,tone);
  w.box(x,.675,z,length-.14,.025,width-.12,'#6c6347');
  for(let i=0;i<Math.round(length/.55);i++){
    const px=x-length/2+.25+i*.55;
    w.bush(px,z,.36);
    if(flowers) for(let j=0;j<2;j++) {
      w.ball(px+w.rand(-.13,.13),.99,z+w.rand(-.24,.24),.125,.1,.125,w.choose(['#ff9075','#ffdc6a','#f9dfed']));
    }
  }
}

function marketStall(w,x,z,width,depth,tone,inside=true) {
  const {box,rod,shadow,obstacle,cyl,ball,choose}=w;
  if(inside&&!obstacle(x,z,width,depth,2.5))return;
  shadow(x,z,width*.6,depth*.66);
  box(x,.55,z,width,.9,depth,'#875d3d');
  box(x,1.05,z,width+.16,.16,depth+.13,'#d6ac72');
  for(const dx of [-1,1])for(const dz of [-1,1])box(x+dx*(width/2-.13),1.22,z+dz*(depth/2-.13),.11,2.45,.11,'#73543d');
  for(let j=0;j<6;j++){
    const dx=(j-2.5)*width/6;
    box(x+dx,2.58,z,width/6+.015,.11,depth+.5,j%2?tone:'#f8e5b9',-.13);
    box(x+dx,2.4,z+depth/2+.26,width/6+.015,.30,.07,j%2?tone:'#f8e5b9');
  }
  for(let j=0;j<3;j++){
    const dx=(j-1)*width*.29;
    cyl(x+dx,1.22,z+.24,.21,.3,'#b27a4b');
    for(let k=0;k<3;k++)ball(x+dx+(k-1)*.12,1.39,z+.24,.085,.085,.085,choose(['#efa348','#d7ba50','#b75e42','#9caf56']));
  }
}

function windmill(w,x,z,scale=1) {
  const {taper,cyl,cone,box,rod,dynamic}=w;
  const h=8.1*scale,r=2.22*scale;
  taper(x,h/2,z,r,.75,h,'#f0d9af');
  cyl(x,.25,z,r+.1*scale,.5*scale,'#c7a982');
  cone(x,h+1.25*scale,z,r,2.6*scale,'#b9513f');
  cyl(x,h-.15*scale,z,r*.89,.23*scale,'#ac7959');
  box(x,1.1*scale,z+r*.93,1.2*scale,2.2*scale,.15*scale,'#79533d');
  box(x,h*.49,z+r*.84,.78*scale,1.02*scale,.19*scale,'#bd9870');
  box(x,h*.49,z+r*.85+.15,.55*scale,.78*scale,.10,'#557e8d');
  const bladeZ=z+r*.79+.28*scale;
  dynamic(x,h-.43*scale,bladeZ, batch=>{
    cyl(0,0,0,.4*scale,.4*scale,'#875f47',batch,Math.PI/2);
    for(let j=0;j<4;j++){
      const a=j*Math.PI/2+.45, dx=Math.sin(a),dy=Math.cos(a),px=Math.cos(a),py=-Math.sin(a);
      const start=[dx*.38*scale,dy*.38*scale,0];
      const end=[dx*4.65*scale,dy*4.65*scale,0];
      rod(start,end,.105*scale,'#8c6248',batch);
      const points=[1.4,4.58];
      for(const t of points) rod([dx*t*scale,dy*t*scale,0],[dx*t*scale+px*1.02*scale,dy*t*scale+py*1.02*scale,0],.06*scale,'#8c6248',batch);
      rod([dx*1.4*scale+px*1.02*scale,dy*1.4*scale+py*1.02*scale,0],[dx*4.58*scale+px*1.02*scale,dy*4.58*scale+py*1.02*scale,0],.06*scale,'#8c6248',batch);
      for(let k=0;k<8;k++){
        const t=(1.47+k*.39)*scale;
        box(dx*t+px*.52*scale,dy*t+py*.52*scale,.055*scale,1.02*scale,.24*scale,.055*scale,k%2?'#f5e8cc':'#dfcba5',0,0,-a,batch);
      }
    }
  },(group,time)=>{group.rotation.z=time*.27;});
}

function villa(w) {
  const {path,patch,disc,box,ball,stone,bush,tree,fence,grass,flower,rand,choose,crate,distanceBatch}=w;
  // Seaside lane and a cobbled square at the heart of the village.
  path([[0,-29],[0,-16],[0,-4],[0,7],[0,26]],4.6,'#e1cda3','#cba97a');
  path([[-25,-8],[-15,-8],[-6,-4],[5,-4],[13,-8],[25,-8]],3.05,'#dbc89c','#bca271');
  path([[-21,15],[-11,13],[0,11],[10,13],[23,16]],2.25,'#e1cda3','#cba97a');
  for(let j=-23;j<=23;j+=1.03){
    for(const x of [-2.12,2.12]) box(x,.037,j,.34,.075,.83,choose(['#bcaa83','#d2bf95','#e6d1a9']),0,rand(-.11,.11),0,w.trails);
    if(j%3<1)box(rand(-1.7,1.7),.037,j,.3,.035,.22,'#edd9af',0,rand(-.6,.6),0,w.trails);
  }
  for(const [x,z,wall,roofColor] of [[-9,-15,'#f5d28b','#b95845'],[10,-16,'#e8b3a0','#b45a43'],[-15,0,'#f0dcb6','#b35b49'],[16,1,'#cde0c6','#b46b49'],[-11,9,'#f0bb86','#c56c44'],[12,10,'#f3d5a6','#b75645'],[-7,19,'#c6d7b9','#a74f42'],[8,20,'#f5ba9b','#b45145']])
    cottage(w,x,z,4.65,4.7,2.95,wall,roofColor);
  for(const [x,z,s,wall] of [[-20,-31,1.07,'#eab877'],[-11,-34,1.26,'#e4a7a3'],[-3,-37,1.12,'#f5d092'],[16,-33,1.33,'#d4e0bb'],[25,-31,1.1,'#eed099'],[-29,-13,1.03,'#e8d9b2'],[29,-9,1.14,'#e9b49c'],[-30,7,1.2,'#bfd3bd'],[29,16,1.1,'#e7d8a8']])
    cottage(w,x,z,5.2*s,5*s,3.2*s,wall,choose(['#b45443','#c36c4a','#a9503f']),false);
  windmill(w,7.4,-34,1.15);
  for(const [x,z] of [[-7,-1],[8,-1],[-15,5],[15,6],[-5,-10],[5,9]]) planter(w,x,z,2.25,.85);
  for(const [x,z] of [[-5,2],[5,2],[-9,15],[13,-2],[-18,-5],[18,13]])crate(x,z,1.25,1.15,.98);
  for(const [x,z,len,axis] of [[-19,-25,13,'x'],[19,-25,13,'x'],[-25,3,39,'z'],[25,3,39,'z'],[-18,25,13,'x'],[18,25,13,'x']])fence(x,z,len,axis);
  for(const [x,z] of [[-23,-14],[-22,-5],[-24,13],[24,-17],[24,0],[23,11],[-12,-25],[12,-25],[-32,-27],[33,-25],[-35,7],[30,27]])tree(x,z,rand(.9,1.25));
  for(let k=0;k<65;k++){
    const x=rand(-24,24),z=rand(-24,24);
    if(Math.abs(x)>3.5&&w.free(x,z,.45,.45)) {
      grass(x,z,rand(.65,1.1)); if(k%2===0)flower(x+.18,z+.2,rand(.85,1.1),choose(['#ff8b79','#ffe36a','#f2f0da','#dd95bf']));
    }
  }
  for(const side of [-1,1]){
    for(let k=0;k<7;k++){
      const x=side*rand(26,41),z=rand(-27,31);
      bush(x,z,rand(.75,1.25));
      for(let j=0;j<4;j++)flower(x+rand(-.8,.8),z+rand(-.6,.6),rand(.75,1.25),choose(['#ffe259','#ed7593','#f3eee2']));
    }
    for(let k=0;k<8;k++){
      const distance=rand(43,81),z=rand(-75,30);
      const rx=rand(11,26),h=rand(6,10),rz=rand(10,24);
      const tint=choose(['#7bb76c','#92bd79','#6dac74']), yaw=rand(0,3);
      // Keep the whole rotated hillside behind the street and the western orchard.
      const extent=Math.hypot(rx*Math.cos(yaw),rz*Math.sin(yaw));
      const setback=side<0?48:41;
      const x=side*(z+Math.max(rx,rz)<-30?distance:Math.max(distance,setback+extent));
      stone(x,-2,z,rx,h,rz,tint,yaw,distanceBatch,true);
    }
  }
  // Cliffs and silhouettes of islands close the view beyond the houses.
  box(0,-1.9,-73,167,.4,55,'#56aabc',0,0,0,distanceBatch);
  for(let j=0;j<7;j++){
    const x=-78+j*25;
    stone(x,-.4,-66-rand(0,15),rand(13,26),rand(3,8),rand(8,13),choose(['#78b6a5','#a0c6ad','#9dc6b2']),rand(0,3),distanceBatch,true);
  }
  for(let j=0;j<14;j++)stone(rand(-40,40),.2,-40-rand(0,6),rand(1,2.8),rand(.7,2),rand(.9,2.5),'#b8b8a6',rand(0,6),distanceBatch);
}

export function buildWorld(scene,id='vila',canPlant) {
  const key=themes[id]?id:'vila';
  const w=worldBuilder(scene,{...themes[key],layout:layouts[key],soil:soloDoMapa(key)}, MAPS.findIndex(map=>map.id===key)*193+364,canPlant);
  (builders[key]??villa)(w);
  decorate(w,key);
  return w.finish();
}

const builders={vila:villa,deserto:desert,neve:snow,neon,farol,ruinas:ruins,vulcao:lava,fungos:mushrooms,fazenda:farm,canais:canals,porto:port,outono:autumn};

function lamp(w,x,z,h=3,tone='#d4b06f',light='#ffdda0'){
  w.cyl(x,h/2,z,.08,h,tone);
  w.cyl(x,.13,z,.23,.26,tone);
  w.rod([x,h-.15,z],[x+.38,h,z],.06,tone);
  w.box(x+.38,h-.19,z,.33,.21,.33,light,0,0,0,w.glowBatch);
  w.box(x+.38,h-.05,z,.43,.1,.43,tone);
}

function adobe(w,x,z,width,depth,h,wall,inside=true){
  const {box,obstacle,shadow,ball,cone,cyl}=w;
  if(inside&&!obstacle(x,z,width,depth,h+.6))return;
  shadow(x,z,width*.63,depth*.63);
  box(x,h/2,z,width,h,depth,wall);
  box(x,h,z,width+.12,.16,depth+.12,'#e3b97f');
  for(const a of [-1,1]){
    box(x+a*(width/2-.12),h+.32,z,.24,.64,depth+.12,wall);
    box(x,h+.32,z+a*(depth/2-.12),width+.1,.64,.24,wall);
  }
  box(x,.76,z+depth/2+.027,1,1.52,.10,'#7b684f');
  ball(x,1.52,z+depth/2+.05,.5,.52,.075,'#7b684f');
  box(x,.9,z+depth/2+.1,.62,1.76,.06,'#67564b');
  for(const a of [-1,1]){
    box(x+a*width*.31,h*.65,z+depth/2+.04,.71,.87,.1,'#f3d8a0');
    box(x+a*width*.31,h*.65,z+depth/2+.105,.48,.65,.06,'#567a80');
    for(let k=-1;k<=1;k++)box(x+a*width*.31+k*.12,h*.65,z+depth/2+.15,.035,.65,.045,'#ad9064');
    box(x+a*(width/2+.05),h*.65,z,.09,.8,.7,'#836b54');
  }
  for(let i=0;i<6;i++)box(x-width*.46+i*width*.18,h-.35,z+depth/2+.12,.11,.13,.38,'#9c7950');
  if(h>3.0){
    box(x-.5,h+.45,z-.6,1.35,.9,1.3,wall);
    ball(x-.5,h+.91,z-.6,.78,.6,.75,'#66a5a6');
    cyl(x-.5,h+1.51,z-.6,.07,.28,'#aa8e67');
  }
}

function desert(w) {
  const {path,patch,stone,tree,box,cyl,ball,cone,rand,choose,crate,disc,distanceBatch}=w;
  path([[-24,2],[-16,2],[-7,-1],[0,-2],[6,-3],[16,-16],[24,-19]],3.4,'#ebc88f','#ba9360');
  path([[4,-27],[2,-18],[-1,-5],[-3,9],[5,25]],3.7,'#f1d196','#cca467');
  for(const [x,z,ww,d,h] of [[-13,-8,5,5,3.4],[-17,-1,4.1,4.7,2.5],[10,-16,4.7,4.8,3.3],[16,2,4.6,4.8,3.5],[-10,15,4.7,4.3,3.4],[8,15,3.2,4,2.9],[7,1,3.3,3,2.5]])
    adobe(w,x,z,ww,d,h,choose(['#d7a56e','#e2b781','#d88e63','#efc58b']));
  for(const [x,z] of [[-5,-9],[9,-3],[-12,-16],[-19,7],[16,8],[-4,16]])marketStall(w,x,z,2.7,1.9,choose(['#b55245','#48969a','#ce9651','#6c83a4']));
  for(const [x,z] of [[-22,-32],[-12,-30],[-3,-34],[8,-35],[19,-32],[-29,-10],[-29,11],[29,-4],[29,18]])adobe(w,x,z,rand(5,7.5),rand(5,7),rand(3.4,5.5),choose(['#d9b07a','#e5ba7a','#d59868']),false);
  for(const x of [-20,-8,6,18])tree(x,-27,1.1,'palm');
  for(const z of [-17,-3,11,18])for(const x of [-25,25])tree(x,z,rand(.8,1.2),'palm');
  for(const [x,z] of [[-6,-2],[9,8],[-16,17],[17,-15],[-6,-19]])crate(x,z,1.3,1.1,1.25);
  for(let i=0;i<65;i++){
    const x=rand(-22,22),z=rand(-22,22);
    if(Math.abs(x)>3&&w.free(x,z,.7,.7)){
      if(i%5===0){
        cyl(x,.4,z,.14,.8,'#688b55');
        ball(x,.85,z,.15,.26,.15,'#7c9d59');
        w.rod([x,.4,z],[x+.21,.63,z],.085,'#688b55');
      }else stone(x,.08,z,rand(.10,.34),rand(.06,.14),rand(.12,.35),'#b58d5f',rand(0,3));
    }
  }
  // Rounded layered dunes and angular sandstone buttes.
  for(let i=0;i<27;i++){
    const a=i/27*Math.PI*2, r=rand(54,88);
    ball(Math.cos(a)*r,-2,Math.sin(a)*r,rand(13,29),rand(4,9),rand(10,21),choose(['#dcae70','#e6ba7d','#eac68b']),distanceBatch);
  }
  for(const [x,z,s] of [[-32,-48,1.1],[23,-48,1.5],[47,-39,1.25],[-49,-20,.9]]){
    stone(x,5*s,z,7*s,9*s,5*s,'#c59469',.4,distanceBatch);
    stone(x-1.8*s,9*s,z+.5*s,5*s,3*s,4*s,'#d7ad77',.4,distanceBatch);
  }
  for(const x of [-17,17])for(let i=0;i<4;i++)lamp(w,x,-18+i*12,2.6,'#79654b');
}

function snow(w){
  const {path,patch,stone,tree,box,cyl,cone,rand,choose,crate,disc,rod,distanceBatch}=w;
  path([[-6,-27],[-3,-17],[0,-7],[3,12],[2,25]],4.4,'#a7c0ca','#95b5c6');
  path([[-24,-2],[-11,-2],[0,1],[10,4],[24,8]],3.5,'#b7cbd3','#99b8c5');
  for(const [x,z,ww,d,h] of [[-9,-12,4.7,5,3.2],[11,-12,5.2,4.7,3.35],[-15,6,4.6,4.2,2.8],[13,15,5.1,4.3,3],[6,13,3.2,3,2.6],[-7,13,3.8,3.3,2.7]])
    cottage(w,x,z,ww,d,h,choose(['#b88767','#b4745e','#d1af83','#b89a7d']),'#d6e6ed',true,'alpine');
  for(const [x,z] of [[-9,3],[9,-1],[-16,-17],[17,9],[-13,16],[7,-18]])crate(x,z,1.6,1.35,1.15,'#897568');
  for(const [x,z] of [[-7,-5],[8,3],[-17,1],[16,-5]]){
    if(w.obstacle(x,z,1.5,1.5,2.3,()=>tree(x,z,.53,'pine')))
      disc(x,.027,z,1.1,1.1,'#c8dce3');
  }
  for(const x of [-25,25])for(let z=-24;z<=24;z+=6.5)tree(x+rand(-1,1),z,rand(.85,1.4),'pine');
  for(let i=0;i<18;i++)tree(rand(-38,38),rand(-44,-29),rand(.9,1.6),'pine');
  // Alpine lift with pylons, suspension cables and colourful suspended cars.
  for(const [x,z] of [[-18,-31],[1,-38],[24,-43]]){
    const base=7;
    box(x,base/2,z,.55,base,.55,'#778d94');
    box(x,base,z,5,.35,.58,'#5c7078');
    for(const a of [-1,1])rod([x,base-2,z],[x+a*2.2,base,z],.13,'#758d92');
  }
  for(const a of [-1,1]){
    rod([-20,7.2,-31+a*.4],[1,7.2,-38+a*.4],.036,'#63747e');
    rod([1,7.2,-38+a*.4],[24,7.2,-43+a*.4],.036,'#63747e');
  }
  for(const [x,z,c] of [[-8,-34.3,'#cc6851'],[12,-40.4,'#d8b157']]){
    rod([x,7.1,z],[x,5.9,z],.08,'#526772');
    box(x,5.1,z,1.75,1.72,1.45,c);
    box(x,5.47,z+.75,1.43,.78,.06,'#627c8f');
    box(x,5.95,z,1.95,.17,1.65,'#e0edf0');
  }
  for(let i=0;i<18;i++){
    const a=i/18*Math.PI*2, r=rand(60,82),x=Math.cos(a)*r,z=Math.sin(a)*r;
    const h=rand(15,29),sx=rand(12,25);
    stone(x,h*.19,z,sx,h,rand(13,25),choose(['#8ca5bf','#a2b7cc','#9fb4cb']),rand(0,3),distanceBatch);
    stone(x,h*.71,z,sx*.58,h*.43,sx*.52,'#e4eff6',.3,distanceBatch);
  }
  for(let j=0;j<48;j++){
    const x=rand(-24,24),z=rand(-24,24);
    if(w.free(x,z,.5,.5)&&Math.abs(x)>3)stone(x,.08,z,rand(.12,.38),rand(.05,.17),rand(.15,.45),'#c1d5de',rand(0,3));
  }
  for(const x of [-18,18])for(let i=0;i<4;i++)lamp(w,x,-17+i*11,2.8,'#657a82','#ffd7a2');
}

function tower(w,x,z,width,depth,h,facade,trim,inside=true) {
  const {box,obstacle,shadow,glowBatch}=w;
  if(inside&&!obstacle(x,z,width,depth,h))return;
  shadow(x,z,width*.62,depth*.65);
  box(x,h/2,z,width,h,depth,facade);
  box(x,h*.16,z,width+.13,.2,depth+.14,trim);
  box(x,h-.16,z,width+.4,.32,depth+.42,trim);
  for(let y=1.25;y<h-.48;y+=.94){
    for(let c=-Math.floor(width/1.35/2);c<=Math.floor(width/1.35/2);c++){
      const dx=c*1.02;
      box(x+dx,y,z+depth/2+.024,.64,.55,.035,'#262d4a');
      if(w.rand(0,1)>.35)box(x+dx,y+.02,z+depth/2+.05,.49,.35,.04,w.choose(['#6ac9d7','#f0c882','#bb7fd8','#637fd2']),0,0,0,w.glowBatch);
    }
    for(const s of [-1,1])for(let c=-1;c<=1;c++)box(x+s*(width/2+.04),y,z+c*depth*.24,.045,.51,.57,w.choose(['#3a425a','#57708d','#718ca5']));
  }
  box(x,h*.53,z+depth/2+.13,.20,h*.83,.12,trim,0,0,0,glowBatch);
  box(x-width*.34,h*.93,z+depth/2+.14,1.18,.55,.13,trim,0,0,0,glowBatch);
  box(x,h+.35,z,1,.7,1.1,'#4b536b');
  box(x,h+.99,z,.08,1.2,.08,trim,0,0,0,glowBatch);
}

function neon(w){
  w.atmosphereLight(-7,4,-5,'#69c8f8',20,20);
  w.atmosphereLight(9,4,-13,'#db79e8',25,24);
  w.atmosphereLight(5,3,11,'#7f89fc',15,18);
  const {box,patch,path,obstacle,rand,choose,disc,glowBatch,distanceBatch}=w;
  path([[0,-27],[0,26]],6.5,'#454652','#575b6b');
  path([[-27,-6],[27,-6]],5.0,'#474957','#656275');
  path([[-27,13],[27,13]],3.7,'#555460','#6d6678');
  for(let z=-24;z<24;z+=2.0){
    box(0,.032,z,.10,.03,.89,'#bbb3a7',0,0,0,w.terrainBatch);
    for(const x of [-3.1,3.1])box(x,.046,z,.07,.035,1.6,'#68bfc9',0,0,0,glowBatch);
  }
  for(const [x,z,ww,d,h,c] of [[-14,-5,5,5,6.7,'#7f5f80'],[11,-15,5,5,7.6,'#4c637d'],[-7,-17,3.3,3.3,5.5,'#58627e'],[9,3,4,4,4.8,'#735775'],[-16,6,4,5,5.4,'#586983'],[8,17,3.7,4,5.2,'#4d657b']])
    tower(w,x,z,ww,d,h,c,choose(['#78d6e0','#d879d7','#f0b977']));
  for(let z=-26;z<=27;z+=8){
    tower(w,-30,z,6.2,6.5,rand(7,16),'#4b536a',choose(['#547fae','#d788d6','#70bcc5']),false);
    tower(w,30,z,6.1,6.8,rand(7,17),'#535676',choose(['#a884ce','#d1a96e','#6cacd5']),false);
  }
  for(let x=-41;x<=41;x+=7.5)tower(w,x,-37,6,7,rand(11,24),choose(['#4f586f','#575777','#555b7f']),choose(['#518fbc','#be7dce','#82c4c9']),false);
  for(let i=0;i<15;i++){
    const x=rand(-68,68),z=rand(-87,-56),h=rand(15,33);
    box(x,h/2,z,rand(5,10),h,rand(6,10),choose(['#373951','#444663','#52506c']),0,0,0,distanceBatch);
    box(x,h,z,rand(4,7),.15,rand(4,7),'#856aaa',0,0,0,distanceBatch);
  }
  for(const [x,z,c] of [[-9,-3,'#8baed0'],[7,-6,'#e5a7d6'],[-5,16,'#b9a0da'],[17,12,'#80c6c8']]){
    if(!obstacle(x,z,1.7,1.7,1.15))continue;
    box(x,.54,z,1.7,1.08,1.7,'#4b5068');
    box(x,1.03,z,1.69,.08,1.6,c,0,0,0,glowBatch);
    box(x,.54,z+.861,1.2,.18,.026,c,0,0,0,glowBatch);
  }
  for(const x of [-5,5,-20,20])for(let z=-21;z<=21;z+=10)lamp(w,x,z,3.6,'#667182',choose(['#88dfea','#ec87d5','#afabed']));
  for(const x of [-18,18])for(let z=-22;z<22;z+=6){
    patch(x,z,3.6,5.7,'#626477');
    for(let k=0;k<4;k++)patch(x-1.42+k*.94,z,.05,5.7,'#484c61',.024);
  }
  // Low luminous marks evoke reflections without affecting navigation.
  for(let j=0;j<52;j++){
    const x=rand(-22,22),z=rand(-22,22);
    if(w.free(x,z,.2,.5))patch(x,z,.12,rand(.3,1.1),choose(['#647592','#6b6b92','#6e577e']),.03);
  }
}

function lighthouse(w,x,z) {
  const {taper,cone,cyl,box,rod,dynamic,glowBatch}=w;
  const h=12,r=2.2;
  for(let i=0;i<6;i++){
    const bottom=r*(1-i*.08);
    taper(x,(i+.5)*h/6,z,bottom,.92,h/6+.01,i%2?'#c86352':'#f4e9cf');
  }
  cyl(x,h+.15,z,1.72,.28,'#6e7475');
  cyl(x,h+.85,z,1.20,1.4,'#d1cda7');
  for(let i=0;i<12;i++){
    const a=i*Math.PI/6, px=x+Math.cos(a)*1.215,pz=z+Math.sin(a)*1.215;
    cyl(px,h+.85,pz,.038,1.45,'#54767e');
    cyl(x+Math.cos(a)*1.65,h+.47,z+Math.sin(a)*1.65,.035,.56,'#52666a');
    const b=a+Math.PI/6;
    rod([x+Math.cos(a)*1.65,h+.72,z+Math.sin(a)*1.65],[x+Math.cos(b)*1.65,h+.72,z+Math.sin(b)*1.65],.04,'#52666a');
  }
  cyl(x,h+1.6,z,1.47,.19,'#6d5a51');
  cone(x,h+2.25,z,1.6,1.2,'#ab594b');
  cyl(x,h+.87,z,1.19,1.12,'#ffe39c',glowBatch);
  box(x,1,z+r*.97,.68,1.96,.09,'#57676b');
  for(let j=1;j<=3;j++)box(x,j*2.75,z+r*(1-j*.105),.50,.73,.11,'#52747c');
  dynamic(x,h+.84,z,batch=>{
    box(0,0,1.12,1.43,.52,.10,'#fff1b6',0,0,0,batch);
  },(group,time)=>group.rotation.y=time*.47);
}
function boat(w,x,z,s,tone){
  const {stone,box,rod,ball}=w;
  stone(x,-.45,z,2.6*s,.73*s,.85*s,tone,0,w.distanceBatch,true);
  box(x,.02,z,3.5*s,.10*s,1.15*s,'#ba986a',0,0,0,w.distanceBatch);
  box(x+.15*s,.65*s,z,.075*s,1.3*s,.075*s,'#745c45',0,0,0,w.distanceBatch);
  rod([x+.15*s,1.25*s,z],[x+1.2*s,.28*s,z],.035*s,'#e6d7af',w.distanceBatch);
  w.distanceBatch.add(gableGeometry,x+.67*s,.25*s,z,1.1*s,1.0*s,.045*s,'#eadbbc',0,0,-.05);
}
function farol(w){
  const {box,path,patch,stone,ball,tree,fence,rand,choose,crate,disc,distanceBatch}=w;
  path([[4,-25],[2,-13],[-1,1],[-4,9],[-8,25]],4.2,'#d8c69f','#a69a77');
  path([[-24,9],[-9,8],[1,9],[9,12],[24,12]],2.8,'#d3c19a','#ac9b79');
  path([[-22,-15],[-11,-15],[-2,-9],[7,-11],[22,-18]],2.7,'#d5c29a','#ac9b79');
  for(const [x,z,ww,d,h,c] of [[-9,-15,4.8,3.9,2.8,'#e3c9a5'],[13,-13,4.4,4.9,3.15,'#8eb3b7'],[-15,1,5,3.4,2.55,'#cfad85'],[9,17,4.7,3.9,2.7,'#c8b3a0'],[-11,16,5,4.8,2.65,'#a4b5ab']])
    cottage(w,x,z,ww,d,h,c,choose(['#657e82','#b77762','#728f8e']));
  for(const [x,z] of [[-18,-13],[-7,2],[8,-8],[14,2],[-8,18],[16,16]])crate(x,z,1.5,1.35,1.2,'#9c8062');
  for(const [x,z] of [[-8,-3],[10,-1],[-17,10],[15,-18]]){
    if(!w.obstacle(x,z,1.9,1.5,1.0))continue;
    stone(x,.38,z,1.06,.65,.82,'#959b91',rand(0,3),w.solidBatch,true);
    stone(x+.35,.26,z+.5,.60,.45,.55,'#acb0a1');
  }
  lighthouse(w,5,-34);
  for(let i=0;i<16;i++){
    const x=-39+i*5.2,z=rand(-35,-32);
    stone(x,-1.15,z,4.5,3.5,3.9,choose(['#9f9e92','#acac9f','#929a94']),rand(0,3),distanceBatch,true);
  }
  box(0,-1.2,-66,164,.4,59,'#5599a5',0,0,0,distanceBatch);
  for(let i=0;i<7;i++)boat(w,-43+i*13,-52-rand(0,10),rand(.9,1.4),choose(['#9a5e52','#6c8a9a','#cc9c61']));
  for(const s of [-1,1]){
    for(let k=0;k<9;k++){
      const x=s*rand(28,42),z=rand(-26,27);
      stone(x,.4,z,rand(2.7,7),rand(1.7,3.3),rand(2.6,5),choose(['#9fa398','#acac9e','#909c94']),rand(0,3),distanceBatch,true);
      tree(s*rand(28,40),z,rand(.65,1.05));
    }
    fence(s*23,1,40,'z','#c3ba9d');
    fence(s*15,-25,13,'x','#c3ba9d');
  }
  for(const x of [-5,5])for(const z of [-18,-6,8,19])lamp(w,x,z,2.65,'#6f8583','#ffe0af');
  for(let i=0;i<60;i++){ const x=rand(-23,23),z=rand(-23,23); if(Math.abs(x)>3&&w.free(x,z,.55,.55))w.grass(x,z,rand(.7,1.3),'#88995d');}
}

function ruinPillar(w,x,z,h=3,width=1.0,inside=true) {
  const {box,cyl,taper,bush,obstacle,shadow,rand,choose}=w;
  if(inside&&!obstacle(x,z,width*1.28,width*1.28,h+.2))return;
  shadow(x,z,width*.8,width*.8);
  box(x,.20,z,width*1.28,.4,width*1.28,'#aeae88');
  for(let y=.55;y<h-.15;y+=.55)box(x,y,z,width,.52,width,choose(['#b5b38d','#b2b190','#a7aa83']),0,rand(-.035,.035));
  box(x,h-.1,z,width*1.22,.25,width*1.22,'#c5c19a');
  box(x,h+.06,z,width*1.36,.11,width*1.36,'#999f7f');
  if(h<3.3)bush(x,z+width*.68,.32,['#4d8760','#72a96a']);
}
function ruinWall(w,x,z,width,depth,h,inside=true) {
  const {box,stone,ball,shadow,obstacle,choose,rand}=w;
  if(inside&&!obstacle(x,z,width,depth,h))return;
  shadow(x,z,width*.58,depth*.68);
  const rows=Math.ceil(h/.5),cols=Math.ceil(width/.70);
  for(let j=0;j<rows;j++)for(let i=0;i<cols;i++){
    if(j===rows-1 && w.rand(0,1)<.35)continue;
    box(x-width/2+(i+.5)*width/cols,(j+.5)*h/rows,z,width/cols-.025,h/rows-.022,depth,choose(['#b8b294','#abae8f','#c2bba0','#aab08c']),0,rand(-.026,.026));
  }
  for(let i=0;i<3;i++)ball(x+rand(-width*.4,width*.4),h-.2,z+depth/2,.26,.44,.13,'#618557');
}
function ruins(w){
  const {box,path,patch,stone,tree,cone,bush,rand,choose,disc,ball,distanceBatch,glowBatch}=w;
  path([[0,-25],[0,-16],[0,-4],[0,16],[0,24]],3.9,'#b5b28e','#a09f77');
  path([[-23,0],[-11,0],[0,-2],[11,-3],[23,-3]],2.8,'#bebc96','#9eaa7c');
  for(let z=-22;z<23;z+=1.45)for(let k=-1;k<=1;k++)patch(k*1.27+rand(-.06,.06),z,1.15,1.32,choose(['#c4c19d','#b0b296','#d0c8a7']),.032,rand(-.025,.025));
  for(const [x,z,ww,dd,h] of [[-11,-7,4.4,1.1,2.3],[10,-14,3.9,1.15,2.45],[14,3,4.9,1.2,2.0],[-12,9,4.7,1.15,2.25],[5,15,3.5,1.2,2.3]])
    ruinWall(w,x,z,ww,dd,h);
  for(const [x,z,h] of [[-6,-3,2.5],[6,-7,3.1],[-15,-10,3.4],[-5,10,2.8],[11,9,3.5],[17,16,2.2],[-17,16,2.5],[16,-16,2.2]])ruinPillar(w,x,z,h,1);
  // Monumental sanctuary outside the arena, with layered masonry and hanging foliage.
  for(let k=0;k<5;k++)box(0,k*.58-1.0,-36,19-k*1.65,.6,14-k*.85,'#a8ae8d');
  for(let x=-7.5;x<=7.5;x+=3)ruinPillar(w,x,-32,6.2,1.25,false);
  box(0,6.25,-33,17.2,.69,2.5,'#c1bea0');
  box(0,6.77,-33,18.0,.38,3.0,'#969e80');
  w.roof(0,6.9,-35,16.5,3.7,6.8,'#a6a889');
  box(0,3.8,-41,16.7,5.8,2.9,'#a3a789');
  for(const x of [-16,16]) {
    for(let j=0;j<6;j++)ruinPillar(w,x,-34+j*2.6,rand(2.8,4.4),1.05,false);
    ruinWall(w,x,-37,8,1.2,3.8,false);
  }
  for(let j=0;j<18;j++){
    const x=(j%2?-1:1)*rand(25,44),z=rand(-41,26);
    tree(x,z,rand(1,1.6),j%3?'round':'palm');
    stone(x,1.1,z,rand(2,5),rand(1.8,4),rand(2,5),choose(['#708c70','#78977c','#8aa18a']),rand(0,3),distanceBatch,true);
  }
  for(const x of [-19,19]){
    stone(x,3.5,-48,10,9,6,'#83a392',0,distanceBatch,true);
    box(x,3.4,-40,2.2,6.8,.16,'#78c8cb',0,0,0,w.solidBatch);
    box(x-.7,3.2,-39.9,.12,6.4,.05,'#d8e9d9',0,0,0,glowBatch);
    for(let k=0;k<4;k++)ball(x+rand(-1,1),.30,-39+rand(-.6,.5),.7,.2,.55,'#d7e2ce');
  }
  for(let i=0;i<60;i++){
    const x=rand(-23,23),z=rand(-23,23);
    if(Math.abs(x)>3&&w.free(x,z,.6,.6)){
      w.grass(x,z,rand(1,1.4)); if(i%4===0)w.flower(x,z,1.3,'#f1a65b');
    }
  }
}

function furnace(w,x,z,inside=true) {
  const {box,cyl,taper,rod,obstacle,shadow,glowBatch}=w;
  if(inside&&!obstacle(x,z,3.4,3.0,4.2))return;
  shadow(x,z,2,1.9);
  box(x,1.55,z,3.4,3.1,3,'#74676a');
  box(x,1.1,z+1.51,1.75,1.66,.08,'#413b46');
  box(x,1.08,z+1.58,1.42,1.25,.075,'#ff9751',0,0,0,glowBatch);
  for(const dx of [-.42,0,.42])box(x+dx,1.08,z+1.65,.08,1.23,.10,'#574a4b');
  cyl(x,3.36,z,.89,.53,'#84716c');
  cyl(x,4.1,z,.52,1.3,'#554a52');
  cyl(x,4.79,z,.66,.17,'#8e7268');
  for(const s of [-1,1]){
    box(x+s*1.28,1.5,z+1.52,.13,2.7,.13,'#ab8a6b');
    rod([x+s*1.73,.5,z],[x+s*1.73,2.75,z],.13,'#4d454d');
  }
}
function lava(w){
  w.atmosphereLight(-13,3,-6,'#ff9158',24,19);
  w.atmosphereLight(11,3,-10,'#ff8354',25,20);
  w.atmosphereLight(8,2,10,'#e98551',14,15);
  const {box,path,stone,disc,ball,rand,choose,obstacle,glowBatch,distanceBatch,patch}=w;
  path([[6,-28],[2,-15],[0,-3],[-4,7],[-5,26]],4.1,'#95776c','#473f48');
  path([[-25,2],[-13,0],[0,-3],[11,-6],[25,-9]],2.8,'#8b756c','#473f48');
  for(const [x,z] of [[-12,-5],[12,-10],[-16,6],[8,12],[-7,17],[16,-17]])furnace(w,x,z);
  for(const [x,z,s] of [[-5,-10,1.1],[5,-4,1.1],[-6,8,1.2],[16,13,1.2],[-17,-15,1.25],[8,-19,1],[-17,16,.8]]){
    if(!obstacle(x,z,2.3*s,2.2*s,2.9*s))continue;
    for(let j=0;j<3;j++)stone(x+rand(-.45,.45)*s,(.48+j*.64)*s,z+rand(-.3,.3)*s,1.14*s,.94*s,.98*s,choose(['#575058','#71606a','#695c62']),rand(0,5),w.solidBatch,true);
    box(x,1.24*s,z+.97*s,.72,.09,.11,'#ffa154',0,0,.25,glowBatch);
  }
  // Lava runnels and dark shelves along the unplayable border.
  for(const s of [-1,1]){
    for(let z=-31;z<=31;z+=3.9){
      disc(s*(25+rand(-.25,.55)),.07,z,2.5,3.3,'#d96e40',glowBatch);
      disc(s*(24.9+rand(-.2,.5)),.079,z,1.2,2.3,'#ffa657',glowBatch);
      stone(s*28,.7,z,2.6,2.1,2.4,'#5b4c53',rand(0,3),distanceBatch,true);
    }
    for(let i=0;i<11;i++){
      const z=rand(-50,38),x=s*rand(33,55);
      stone(x,.6,z,rand(4,7),rand(4,9),rand(4,7),'#6d565c',rand(0,3),distanceBatch);
    }
  }
  for(const [x,z,s] of [[-30,-55,.9],[7,-60,1.25],[37,-59,.76]]){
    stone(x,4*s,z,18*s,16*s,15*s,'#78595b',.4,distanceBatch,true);
    w.taper(x,14*s,z,8.7*s,.42,12*s,'#835c59',distanceBatch);
    w.cyl(x,20*s,z,3.6*s,.13,'#e4794e',glowBatch);
    for(let j=0;j<4;j++)ball(x+rand(-1.8,1.8)*s,(22+j*2.2)*s,z+rand(-1,1)*s,(2+j*.4)*s,2.3*s,(2+j*.4)*s,'#b69b9a',distanceBatch);
    for(const a of [-1,1])w.rod([x+a*2.8*s,19.4*s,z+2.3*s],[x+a*7.2*s,9.2*s,z+6.9*s],.35*s,'#e89051',glowBatch);
  }
  for(let j=0;j<75;j++){
    const x=rand(-23,23),z=rand(-23,23);
    if(Math.abs(x)>2.8&&w.free(x,z,.6,.5))stone(x,.1,z,rand(.15,.38),rand(.08,.20),rand(.1,.36),choose(['#564c53','#9b756c','#7d6260']),rand(0,3));
  }
}

function mushroom(w,x,z,s,tone,inside=true,decor=false){
  const {box,ball,taper,cyl,disc,obstacle,rand,choose,glowBatch}=w;
  const h=2.9*s,r=1.66*s;
  if(inside&&!obstacle(x,z,1.4*s,1.4*s,h+1.1*s))return;
  const capTop=decor?w.distanceBatch:w.solidBatch;
  disc(x,.018,z,r*.80,r*.80,'#504962');
  taper(x,h*.51,z,s*.39,.57,h*1.04,'#cbc0ab',capTop);
  ball(x,h*.86,z,r,.30*s,r,'#a8b3c2',capTop);
  ball(x,h*1.05,z,r,1.02*s,r,tone,capTop);
  for(let j=0;j<9;j++){
    const a=j*Math.PI*2/9,rad=rand(.45,.81)*r;
    ball(x+Math.cos(a)*rad,h*1.05+Math.sqrt(1-(rad/r)**2)*s*.99,z+Math.sin(a)*rad,.13*s,.055*s,.16*s,'#f7dcd3',glowBatch);
  }
  for(let j=0;j<8;j++){
    const a=j*Math.PI/4;
    w.rod([x,h*.94,z],[x+Math.cos(a)*r*.90,h*.88,z+Math.sin(a)*r*.9],.035*s,'#d4b8ce',capTop);
  }
}
function mushrooms(w){
  w.atmosphereLight(-9,3,-9,'#75e8e7',20,20);
  w.atmosphereLight(12,3,-4,'#e28acb',25,22);
  w.atmosphereLight(5,3,9,'#7dd8ee',17,15);
  const {box,path,patch,disc,ball,stone,tree,rand,choose,glowBatch,distanceBatch}=w;
  path([[-25,-6],[-17,-3],[-8,2],[0,4],[9,3],[18,-3],[24,-6]],3.5,'#9589a0','#514a64');
  path([[0,-25],[1.5,-17],[0,-9],[0,3],[-1,10],[4,26]],3.4,'#9388a0','#514a64');
  for(const [x,z,s,c] of [[-12,-2,1.25,'#b95691'],[12,1,1.25,'#c282c6'],[-7,-12,1.05,'#7bb9bc'],[10,-14,1.1,'#9a74c4'],[-10,13,1.05,'#c780a0'],[15,13,.89,'#7d8fc8'],[-17,-8,.9,'#c57c9e'],[18,-15,.95,'#9c86d8']])mushroom(w,x,z,s,c);
  for(let k=0;k<22;k++){
    const s=k%2?-1:1,x=s*rand(24,39),z=rand(-35,29);
    mushroom(w,x,z,rand(.9,2.6),choose(['#795cac','#925fa8','#b56e9d','#74a9bb']),false,true);
  }
  for(let j=0;j<9;j++)mushroom(w,-34+j*8.5,rand(-55,-38),rand(1.8,3.4),choose(['#9066b1','#d08ca7','#7c9cba']),false,true);
  for(const [x,z] of [[-6,-4],[6,-3],[-15,5],[15,-10],[-9,18],[13,9]]){
    if(!w.obstacle(x,z,2.2,1.7,1.35))continue;
    stone(x,.46,z,1.2,.9,.85,'#74718a',rand(0,3),w.solidBatch,true);
    for(let j=0;j<3;j++){
      const dx=rand(-.75,.75);
      w.taper(x+dx,.55,z+.2,.15,.15,.9,'#a8e5df',glowBatch);
      w.cone(x+dx,1.12,z+.2,.15,.28,'#cef5e8',glowBatch);
    }
  }
  for(let i=0;i<68;i++){
    const x=rand(-23,23),z=rand(-23,23);
    if(Math.abs(x)>3&&w.free(x,z,.5,.5)){
      mushroom(w,x,z,rand(.12,.24),choose(['#d39ab8','#b5a5e3','#70b7c3']),false);
      if(i%3===0)disc(x,.026,z,.6,.4,'#8e81a0');
    }
  }
  for(let i=0;i<30;i++){
    const a=i/30*Math.PI*2,r=rand(45,85);
    stone(Math.cos(a)*r,.3,Math.sin(a)*r,rand(8,13),rand(6,14),rand(8,15),'#75789c',rand(0,3),distanceBatch,true);
  }
}

function barn(w,x,z,ww,d,h,inside=true) {
  const {box,roof,cyl,obstacle,shadow}=w;
  if(inside&&!obstacle(x,z,ww,d,h+1.8))return;
  shadow(x,z,ww*.64,d*.65);
  box(x,h/2,z,ww,h,d,'#b65f4e');
  roof(x,h,z,ww+.5,h*.62,d+.6,'#746b59');
  for(let j=0;j<Math.floor(d/.24);j++)for(const side of [-1,1]){
    const z1=z-d/2+j*.24;
    box(x+side*ww*.26,h+h*.31+.05,z1,Math.hypot(ww*.53,h*.62),.07,.038,'#a19272',0,0,-side*Math.atan(h*.62/(ww*.53)));
  }
  const front=z+d/2+.06;
  box(x,h*.41,front,ww*.56,h*.82,.12,'#e0c9a2');
  for(const side of [-1,1]){
    box(x+side*ww*.13,h*.41,front+.07,ww*.25,h*.76,.09,'#954e43');
    box(x+side*ww*.13,h*.41,front+.13,.10,Math.hypot(ww*.25,h*.76)*.96,.075,'#e9d5af',0,0,side*Math.atan(ww*.25/(h*.76)));
    box(x+side*(ww/2-.11),h*.50,front,.16,h,.12,'#d6c3a3');
    box(x+side*ww*.5,h*.51,z,.14,h,.14,'#d5bd97');
  }
  box(x,h*1.13,front,ww*.23,h*.22,.08,'#e0cdb0');
  box(x,h*1.13,front+.05,ww*.17,h*.16,.06,'#6b7268');
  for(let i=0;i<ww/.26;i++)box(x-ww*.5+i*.26,h*.5,front-.02,.035,h,.035,'#a15147');
}
function sunflower(w,x,z,s=1) {
  const a=direcao(x,z);
  const yaw=Math.atan2(-x,6-z)+.36*Math.sin(a);
  const lean=.12*Math.cos(a);
  w.solidBatch.add(girassol,x,0,z,s,s,s,'#ffffff',-.12,yaw,lean);
  w.solidBatch.add(tufo,x,0,z,1,.64,1,'#99b840',0,a);
}
function farm(w){
  const {box,path,patch,stone,tree,fence,cyl,cone,rand,choose,disc,crate,distanceBatch}=w;
  for(const estrada of caminhosDaFazenda)path(...estrada);
  for(const [x,z,ww,d,h] of [[-13,-16,6.0,4.6,3.4],[13,0,5.5,4.7,3.3],[-11,10,5.4,4.7,3.2]])barn(w,x,z,ww,d,h);
  barn(w,2,-33,10,7,5.3,false);
  barn(w,-19,-36,7,6,4.3,false);
  cottage(w,18,-31,6,5,3.5,'#e4c18b','#9e6b48',false);
  for(const [x,z] of [[-8,-4],[8,-8],[-16,0],[14,16],[-14,17],[6,17]]){
    if(!w.obstacle(x,z,2.1,1.5,1.35))continue;
    for(let j=0;j<2;j++)cyl(x-.55+j*1.10,.64,z,.65,1.0,'#c6ab57',w.solidBatch,Math.PI/2);
    for(let j=0;j<2;j++)for(const a of [-1,1])w.cyl(x-.55+j*1.1,.64,z+a*.36,.665,.04,'#8e7c42',w.solidBatch,Math.PI/2);
  }
  for(const x of [-7.2,7.2]){
    w.obstacle(x,0,1.1,1.1,2.8,()=>tree(x,0,.74,'round',w.solidBatch,['#9bb25d','#aeb95e','#829a51']));
  }
  for(const s of [-1,1]){
    for(let z=-24;z<26;z+=5.1){
      patch(s*24,z,2.8,4.85,'#a58f5b');
      for(let j=0;j<4;j++)sunflower(w,s*(22.9+j*.62),z+rand(-1.3,1.3),rand(.68,1.0));
      if(z%3<1)tree(s*28,z,rand(.8,1.2));
    }
    fence(s*25,1,42,'z','#ba9a63');
    fence(s*16,-25,15,'x','#ba9a63');
    for(let i=0;i<9;i++){
      stone(s*rand(39,77),-2,rand(-71,24),rand(12,25),rand(5,11),rand(11,22),choose(['#9dac63','#b6b875','#c0bd74']),rand(0,3),distanceBatch,true);
    }
  }
  for(let z=-33;z<22;z+=7.0)for(const x of [-32,32])tree(x,z,1.1);
  for(const x of [-5,5])for(let z=-21;z<=21;z+=5.2){
    if(w.free(x,z,.5,.5))for(let i=0;i<2;i++)sunflower(w,x+rand(-.45,.45),z+rand(-.45,.45),rand(.55,.85));
  }
  for(const [x,z] of [[-27,-30],[25,-32]]){
    cyl(x,3.2,z,1.9,6.4,'#b5b3a1');
    cone(x,7.1,z,2.05,1.4,'#868d87');
    for(let i=1;i<7;i++)cyl(x,i*.9,z,1.93,.07,'#969b8e');
  }
}

function pavilion(w,x,z,s=1,inside=true) {
  const {box,roof,cyl,rod,obstacle,shadow}=w;
  const width=4*s,d=3.7*s,h=2.7*s;
  if(inside&&!obstacle(x,z,width,d,h+1.35*s))return;
  shadow(x,z,width*.65,d*.65);
  box(x,.13*s,z,width+.45*s,.26*s,d+.45*s,'#d0bba0');
  box(x,1.35*s,z,width*.66,2.5*s,d*.70,'#e1cdb2');
  for(const a of [-1,1])for(const b of [-1,1]){
    box(x+a*width*.41,h/2,z+b*d*.40,.23*s,h,.23*s,'#a45146');
    box(x+a*width*.41,.18*s,z+b*d*.40,.39*s,.32*s,.39*s,'#b69779');
  }
  box(x,h,z,width+1.0*s,.22*s,d+.75*s,'#4e8889');
  roof(x,h+.1*s,z,width+1.1*s,1.3*s,d+.94*s,'#4b8589');
  for(const a of [-1,1]){
    box(x+a*(width+.98*s)/2,h+.03*s,z,.17*s,.18*s,d+1.0*s,'#3c666b');
    rod([x+a*(width+.93*s)/2,h+.12*s,z+(d+1.0*s)/2],[x+a*(width+1.2*s)/2,h+.48*s,z+(d+1.3*s)/2],.10*s,'#658d8c');
  }
  box(x,h+1.32*s,z,.16*s,.14*s,d+1.0*s,'#b29c71');
  box(x,1.16*s,z+d*.35+.04*s,width*.37,2*s,.075*s,'#799194');
  for(let j=-2;j<=2;j++)box(x+j*.27*s,1.16*s,z+d*.35+.1*s,.05*s,2*s,.05*s,'#c8ad94');
  for(const a of [-1,1]){
    const px=x+a*width*.31;
    cyl(px,2.26*s,z+d*.43,.15*s,.48*s,'#db966b',w.glowBatch);
    box(px,2.55*s,z+d*.43,.38*s,.09*s,.32*s,'#8e5548');
  }
}
function bridge(w,x,z,s=1) {
  const {box,rod}=w;
  for(let j=-4;j<=4;j++){
    const y=(.6-.12*Math.abs(j))*s;
    box(x,y,z+j*.40*s,3.1*s,.15*s,.43*s,'#b89c76');
    for(const side of [-1,1])box(x+side*1.52*s,y+.48*s,z+j*.4*s,.10*s,.85*s,.10*s,'#ad6253');
  }
  for(const a of [-1,1])for(let j=-4;j<4;j++)rod([x+a*1.52*s,(1.03-.12*Math.abs(j))*s,z+j*.40*s],[x+a*1.52*s,(1.03-.12*Math.abs(j+1))*s,z+(j+1)*.40*s],.09*s,'#ad6253');
}
function canals(w){
  const {box,path,patch,disc,ball,tree,stone,fence,rand,choose,glowBatch,distanceBatch}=w;
  path([[0,-24],[0,-16],[0,-4],[0,7],[0,24]],3.6,'#d6c6ad','#9e9e87');
  path([[-24,2],[-14,2],[-5,3],[5,3],[14,0],[24,0]],2.6,'#d6c6ad','#a89d85');
  for(let z=-21;z<23;z+=1.4)for(let i=-1;i<=1;i++)patch(i*1.17,z,1.12,1.31,choose(['#decfb8','#c8bca3','#d8c6ab']),.033);
  for(const [x,z,s] of [[-10,-12,1.0],[12,-12,1.1],[-14,8,.96],[11,13,1.1],[6,2,.78],[-7,17,.9]])pavilion(w,x,z,s);
  for(const [x,z] of [[-5,-5],[7,-5],[-18,16],[-15,-13],[16,16],[7,19]])planter(w,x,z,2.15,.9,'#d7cab5',true);
  for(let z=-35;z<=35;z+=2.0)for(const x of [-26,26]){
    patch(x,z,5.2,2.06,'#66a7a8',.04);
    if(z%4===1){
      disc(x+rand(-1,1),.05,z+.22,.54,.45,'#739b6d');
      for(let j=0;j<5;j++)ball(x+Math.cos(j*1.26)*.13,.1,z+Math.sin(j*1.26)*.13,.12,.06,.12,'#e2a3b8');
    }
  }
  for(const x of [-23.3,23.3])for(let z=-25;z<26;z+=1.3)box(x,.16,z,.45,.32,1.25,'#b6b7a0');
  for(const x of [-26,26])for(const z of [-16,3,19])bridge(w,x,z,1.1);
  for(const [x,z,s] of [[-15,-31,1.3],[11,-32,1.45],[30,-7,1.1],[-30,9,1.2],[29,21,1.2]])pavilion(w,x,z,s,false);
  for(let i=0;i<19;i++){
    const x=(i%2?-1:1)*rand(29,39),z=rand(-39,29);
    tree(x,z,rand(.9,1.35),'round',w.solidBatch,['#d19aab','#e4aab8','#ca879e','#93b594']);
  }
  for(const [x,z] of [[-18,-9],[18,-6],[-18,6],[17,10]])lamp(w,x,z,2.8,'#9b6e54','#ffce95');
  for(let i=0;i<65;i++){
    const x=rand(-23,23),z=rand(-23,23);
    if(Math.abs(x)>3&&w.free(x,z,.5,.5)){w.grass(x,z,rand(.7,1.25));if(i%3===0)w.flower(x,z,1.05,'#e99fb5');}
  }
  for(let i=0;i<16;i++){
    const a=i/16*Math.PI*2,r=rand(60,84);
    stone(Math.cos(a)*r,-1.2,Math.sin(a)*r,rand(10,24),rand(6,13),rand(9,18),choose(['#91af99','#a6bc97','#98b89f']),rand(0,3),distanceBatch,true);
  }
}
function container(w,x,z,width,depth,h,tone,inside=true) {
  const {box,shadow,obstacle}=w;
  if(inside&&!obstacle(x,z,width,depth,h))return;
  shadow(x,z,width*.65,depth*.65);
  box(x,h/2,z,width,h,depth,tone);
  const rim='#59656a';
  for(const y of [.12,h-.11]){
    box(x,y,z,width+.12,.22,depth+.12,rim);
  }
  for(const a of [-1,1])for(const b of [-1,1])box(x+a*(width/2-.08),h/2,z+b*(depth/2+.025),.16,h,.13,rim);
  for(let j=0;j<Math.floor(width/.29);j++)for(const a of [-1,1])box(x-width*.46+j*.29,h/2,z+a*(depth/2+.022),.075,h-.44,.09,tone);
  for(let j=0;j<Math.floor(depth/.29);j++)for(const a of [-1,1])box(x+a*(width/2+.024),h/2,z-depth*.46+j*.29,.09,h-.44,.075,tone);
  for(const a of [-1,1])box(x+a*width*.18,h*.5,z+depth/2+.11,.085,h-.4,.07,'#a3aaa4');
  box(x,h*.54,z+depth/2+.15,width*.4,.13,.04,'#e7d1b1');
}
function crane(w,x,z,s=1) {
  const {box,rod,cyl,glowBatch}=w;
  const tone='#d0a34f';
  for(const a of [-1,1]){
    box(x+a*2*s,3.8*s,z,.45*s,7.6*s,.45*s,tone);
    box(x+a*2*s,.24*s,z,1.45*s,.48*s,1.75*s,'#59676c');
    rod([x+a*2*s,1.1*s,z],[x,6.2*s,z],.14*s,tone);
  }
  box(x,7.6*s,z,5.7*s,.56*s,.7*s,tone);
  box(x,8.1*s,z,1.6*s,.78*s,1.25*s,'#75838b');
  rod([x,7.6*s,z],[x+9*s,12.6*s,z],.25*s,tone);
  rod([x,8.6*s,z],[x+9*s,12.6*s,z],.16*s,'#d9b76a');
  rod([x+9*s,12.6*s,z],[x+9*s,5.7*s,z],.052*s,'#5b6366');
  box(x+9*s,5.45*s,z,1.1*s,.38*s,.58*s,'#9f7846');
  box(x,8.31*s,z+.63*s,1.1*s,.40*s,.08*s,'#a5c7ca');
}
function port(w){
  const {box,path,patch,disc,cyl,stone,rand,choose,crate,obstacle,distanceBatch,glowBatch}=w;
  path([[0,-25],[0,25]],6,'#717c82','#b7a17a');
  path([[-25,-5],[25,-5]],3.9,'#727f86','#a9a495');
  for(let z=-23;z<=24;z+=2.0)for(const x of [-2.8,2.8])patch(x,z,.13,1.43,'#d7b564',.035);
  for(const [x,z,ww,d,h,c] of [[-12,-8,5,2.4,2.54,'#738f9e'],[10,-15,2.5,5.2,2.55,'#c67e5d'],[-17,1,2.35,5.7,2.6,'#b4a05e'],[14,5,5.6,2.4,2.6,'#7e9c94'],[-10,15,4.55,2.45,2.57,'#b5765d'],[7,15,2.6,4.6,2.56,'#698d9d'],[17,-18,3.1,2.4,2.4,'#c3aa6c']])container(w,x,z,ww,d,h,c);
  for(const [x,z] of [[-6,-9],[8,-3],[-5,11],[15,14],[-18,16],[10,6]])crate(x,z,1.5,1.4,1.3,'#a18b66');
  for(const s of [-1,1]){
    for(let z=-24;z<=24;z+=6.5){
      const c=choose(['#78939f','#b87660','#c4a468','#7d978d']);
      container(w,s*28,z,3.0,5.7,2.7,c,false);
      if(rand(0,1)>.3)container(w,s*32,z+.2,3.0,5.7,5.1,choose(['#8ea0a1','#9c7463','#81929e']),false);
    }
    for(let i=-22;i<=22;i+=2.1)box(s*23,.15,i,.35,.30,2.0,'#8a9896');
  }
  crane(w,-19,-33,1.2);
  crane(w,15,-38,1.55);
  for(const x of [-7,7])for(const z of [-20,-9,4,19])lamp(w,x,z,3.6,'#6c797f','#f8d29c');
  box(0,-1.25,-64,160,.55,64,'#648f9c',0,0,0,distanceBatch);
  for(let i=0;i<6;i++){
    const x=-55+i*22;
    stone(x,-.3,-54,9.8,1.6,3.5,'#65787d',0,distanceBatch,true);
    box(x,1.35,-54,14.2,1.2,4.5,'#9b9e91',0,0,0,distanceBatch);
    box(x+3.1,3,-54,3.1,2.1,3.6,'#c3ccc4',0,0,0,distanceBatch);
    box(x+3.1,3.35,-52.19,2.5,.68,.07,'#597985',0,0,0,distanceBatch);
  }
  for(let i=0;i<42;i++){
    const x=rand(-23,23),z=rand(-23,23);
    if(w.free(x,z,.45,.45))patch(x,z,.5,.07,choose(['#6f7b80','#adb2aa','#bda987']),.04,rand(0,3));
  }
}

function gate(w,x,z,s=1){
  const {box,rod}=w;
  for(const a of [-1,1]){
    box(x+a*1.8*s,2.0*s,z,.38*s,4*s,.38*s,'#a75d49');
    box(x+a*1.8*s,.25*s,z,.52*s,.5*s,.52*s,'#aaa18a');
  }
  box(x,3.5*s,z,4.8*s,.22*s,.32*s,'#b66c50');
  box(x,4.08*s,z,5.2*s,.37*s,.49*s,'#a05844');
  box(x,4.27*s,z,5.45*s,.14*s,.55*s,'#66736c');
  for(const a of [-1,1])rod([x+a*2.3*s,4.29*s,z],[x+a*2.83*s,4.55*s,z],.12*s,'#66736c');
  box(x,3.72*s,z,.62*s,.64*s,.12*s,'#725d51');
}
function autumn(w){
  const {box,path,patch,disc,stone,tree,ball,cone,rand,choose,glowBatch,distanceBatch}=w;
  path([[0,-25],[0,-13],[0,-6],[0,7],[0,25]],3.65,'#cfbc95','#927c58');
  path([[-24,5],[-12,6],[-2,3],[6,2],[15,-1],[24,-4]],2.5,'#cab68f','#a39469');
  for(let z=-23;z<23;z+=1.28)for(let i=-1;i<=1;i++)patch(i*1.12,z,1.05,1.20,choose(['#d5c9a7','#b6ab8b','#c8b996']),.033);
  for(const [x,z,s] of [[-11,-15,1.0],[14,-9,1.1],[-14,5,.92],[15,15,.93],[-6,15,.86]])pavilion(w,x,z,s);
  pavilion(w,0,-37,2.0,false);
  gate(w,0,-28,1.55);
  for(const [x,z] of [[-7,-4],[8,-3],[-16,-16],[9,-16],[-15,15],[8,16]]){
    w.obstacle(x,z,2.0,1.85,2.2,()=>{
      box(x,.18,z,1.8,.36,1.7,'#b7ad8c');
      tree(x,z,.68,'round');
    });
  }
  for(const [x,z] of [[-7,5],[7,9],[-12,-3],[14,1],[-7,-19],[15,-19]])if(w.obstacle(x,z,1.05,1.05,1.8)){
    box(x,.24,z,1.0,.48,1.0,'#beb89f');
    w.cyl(x,.73,z,.13,.7,'#afaa94');
    box(x,1.23,z,.64,.44,.64,'#ded1a9');
    box(x,1.23,z+.33,.34,.3,.065,'#f5ce8b',0,0,0,glowBatch);
    cone(x,1.66,z,.52,.41,'#928e79');
  }
  for(const s of [-1,1])for(let z=-28;z<=28;z+=5.3){
    tree(s*rand(24.8,28.6),z,rand(.95,1.42));
    w.bush(s*25,z,rand(.65,.85),['#b5734d','#d3a657','#9c8356']);
  }
  for(let j=0;j<13;j++){
    tree(rand(-38,38),rand(-47,-34),rand(1.15,1.7));
  }
  for(let i=0;i<180;i++){
    const x=rand(-24,24),z=rand(-24,24);
    if(w.free(x,z,.2,.2))patch(x,z,.09,rand(.09,.19),choose(['#ce8b48','#ad6649','#db9c4d','#a58550']),.04,rand(0,3));
  }
  for(let i=0;i<18;i++){
    const a=i/18*Math.PI*2, r=rand(55,79);
    stone(Math.cos(a)*r,-1.5,Math.sin(a)*r,rand(11,24),rand(7,13),rand(12,22),choose(['#c1a477','#ad9a77','#a7a689']),rand(0,3),distanceBatch,true);
  }
}

function bench(w,x,z,tone='#a97748',trim='#78654e'){
  if(!w.obstacle(x,z,2.0,.62,.84))return;
  w.box(x,.45,z,2,.12,.59,tone);
  w.box(x,.74,z-.24,2,.31,.10,tone);
  for(const a of [-1,1]){
    w.box(x+a*.79,.23,z,.13,.46,.48,trim);
    w.box(x+a*.79,.66,z+.02,.12,.07,.55,trim);
    w.box(x+a*.79,.55,z-.24,.10,.64,.1,trim);
  }
  for(const a of [-1,1])w.box(x,.45,z+a*.18,1.95,.02,.035,trim);
}

function plaza(w,x,z,r,tone,trim,style='round'){
  const {disc,patch,box,choose}=w;
  w.paving.push({points:[[x,z]],radius:style==='round'?r:r*1.31});
  if(style==='round'){
    disc(x,.048,z,r,r,trim);
    disc(x,.058,z,r-.26,r-.26,tone);
    for(let j=0;j<34;j++){
      const a=j*Math.PI*2/34;
      patch(x+Math.sin(a)*(r-.15),z+Math.cos(a)*(r-.15),.40,.12,tone,.068,a);
    }
    for(let j=0;j<12;j++){
      const a=j*Math.PI*2/12;
      patch(x+Math.sin(a)*(r*.67),z+Math.cos(a)*(r*.67),.28,.59,trim,.069,a);
    }
  }else{
    patch(x,z,r*1.85,r*1.85,trim,.049);
    for(let j=-3;j<=3;j++)for(let k=-3;k<=3;k++){
      const s=r*.26;
      patch(x+j*s,z+k*s,s-.055,s-.055,(j+k)%2===0?tone:trim,.063);
    }
  }
}

function decorate(w,key){
  const {rand,choose,free,grass,flower,disc,patch,box,stone,rod,bush,theme}=w;
  const lawn = ['vila','farol','ruinas','fazenda','canais','outono'].includes(key);
  // Painted detail on the ground, clumps of small foliage and inlaid surfaces.
  if(lawn){
    for(let i=0;i<135;i++){
      const x=rand(-23,23),z=rand(-23,23);
      if((Math.abs(x)>3.6||Math.abs(z)>14)&&free(x,z,.34,.34)){
        grass(x,z,rand(.62,.99),choose(theme.leaves));
        if(i%4===0)disc(x,.009,z,rand(.22,.46),rand(.17,.37),theme.ground2);
        if(i%7===0)for(let k=0;k<3;k++)flower(x+rand(-.25,.25),z+rand(-.25,.25),rand(.65,1.10),choose(['#f8b175','#efd36d','#f9e4db','#ee92a1']));
      }
    }
  } else if(key==='deserto'||key==='vulcao'||key==='neve'){
    for(let i=0;i<130;i++){
      const x=rand(-23,23),z=rand(-23,23);
      if(free(x,z,.26,.26)){
        const tone=key==='deserto'?choose(['#ca9e64','#efc284','#dbb274']):key==='neve'?choose(['#c4dbe5','#ccdce7','#eaf3f5']):choose(['#80645e','#94766a','#554d54']);
        disc(x,.008,z,rand(.08,.44),rand(.04,.19),tone);
      }
    }
  }
  if(key==='vila'){
    plaza(w,0,0,3.15,'#ddc69c','#bea77f');
    for(const x of [-4.8,4.8])for(const z of [-5.7,5.2]){
      if(!free(x,z,1.5,1.3))continue;
      disc(x,.023,z,1,.57,'#759e4b');
      bush(x,z,.37,['#6ca84d','#80b454']);
      for(let j=0;j<7;j++)flower(x+rand(-.7,.7),z+rand(-.43,.43),rand(.8,1.3),choose(['#ed7464','#f6d354','#f3a0bc','#fff4d3']));
    }
    for(const [x,z] of [[-9,0],[9,0],[-12,-6],[12,3]])bench(w,x,z);
    for(const x of [-4.65,4.65])for(const z of [-10,2,12])lamp(w,x,z,2.9,'#65756b','#ffe5a5');
    // Festival garlands frame the central lane in the distance.
    for(const x of [-6,6]){w.cyl(x,2.2,-23,.10,4.4,'#795f4a');w.cone(x,4.51,-23,.17,.22,'#c7a070');}
    for(let i=0;i<12;i++){
      const x=-6+i;
      const y=3.24+.035*(x+.5)**2,yn=3.24+.035*(x+1.5)**2;
      rod([x,y,-23],[x+1,yn,-23],.024,'#926b58');
      w.solidBatch.add(gableGeometry,x+.5,(y+yn)/2-.31,-23,.55,.31,.035,choose(['#eb695a','#ecc060','#71b5b1','#f1dbc0']),0,0,Math.PI);
    }
  } else if(key==='deserto'){
    plaza(w,-1,-1,2.8,'#e0b377','#bb915d','square');
    for(const [x,z] of [[-5,1],[7,-7],[-8,-4],[15,13]]) {
      if(!free(x,z,1.2,1.1))continue;
      disc(x,.027,z,.76,.56,'#b58e58');
      w.taper(x,.37,z,.34,.78,.75,'#b5734f');
      w.cyl(x,.74,z,.28,.13,'#e3a678');
      w.cyl(x,.43,z,.35,.08,'#dcba7e');
    }
    for(const [x,z] of [[-10,-4],[11,4],[-14,16]])if(free(x,z,2,1.5)){
      patch(x,z,2,1.4,'#b26758',.03);
      patch(x,z,1.78,1.2,'#ebbd83',.036);
      for(let j=-2;j<=2;j++)patch(x+j*.27,z,.12,1.09,'#789292',.041);
    }
  } else if(key==='neve'){
    disc(-.4,.052,0,2.72,1.85,'#bed3dd');
    for(let j=-2;j<=2;j++)patch(j*.62,0,.06,2.3,'#d8e9ed',.064,.2);
    for(const [x,z] of [[-4,-3],[4,-2],[-11,7],[11,11]]){
      if(!free(x,z,1.1,1.1))continue;
      w.ball(x,.35,z,.40,.37,.40,'#edf5f8');
      w.ball(x,.87,z,.32,.30,.32,'#e9f1f3');
      w.ball(x,1.28,z,.23,.23,.23,'#f2f7f8');
      w.cone(x,1.53,z,.24,.26,'#ca7763');
      w.rod([x-.3,.91,z],[x-.55,1.15,z+.16],.022,'#88725e');
      w.rod([x+.3,.91,z],[x+.55,1.15,z+.16],.022,'#88725e');
    }
    for(let i=0;i<42;i++){
      const x=rand(-20,20),z=rand(-20,20);
      if(free(x,z,.7,.5))disc(x,.032,z,rand(.18,.52),rand(.12,.38),'#d8e7ef');
    }
  } else if(key==='neon'){
    // Crosswalks, service grates and bright low-level road accents.
    for(const z of [-3,10])for(let j=-4;j<=4;j++)patch(j*.56,z,.31,1.12,'#85899c',.055);
    for(const x of [-4.6,4.6])for(let z=-23;z<=23;z+=7.5){
      patch(x,z,.64,.90,'#343b52',.033);
      for(let k=0;k<5;k++)patch(x,z-.31+k*.15,.55,.055,'#6c7892',.038);
    }
    for(const [x,z] of [[-7,1],[7,1],[-11,-10],[12,10]])bench(w,x,z,'#76839b','#4b5b75');
    for(let i=0;i<3;i++){
      const z=-27-i*.25;
      box(-9.4+i*.3,8.8+i*.45,z,2.3,.15,.15,choose(['#e78eca','#a7a5ec','#80d3df']),0,0,0,w.glowBatch);
    }
  } else if(key==='farol'){
    for(const x of [-4.7,4.7])for(let z=-18;z<20;z+=9){
      if(free(x,z,1.1,1.1)){
        w.cyl(x,.5,z,.13,1.0,'#b39872');
        w.cyl(x,.91,z,.21,.16,'#d8c5aa');
        w.rod([x,.65,z],[x+.18,.65,z],.08,'#e1d8bc');
      }
    }
    for(const [x,z] of [[-8,-1],[9,6],[-13,-5]])bench(w,x,z,'#bc9b75','#726f64');
  } else if(key==='ruinas'){
    for(let j=-2;j<=2;j++)for(let k=-1;k<=1;k++)patch(j*.95,k*1.25,.90,1.20,choose(['#bdbaa0','#b5b99a','#c7c3a3']),.058,.02*rand(-1,1));
    for(const [x,z] of [[-5,1],[5,-2],[-11,15],[12,12]])if(free(x,z,1,1)){
      stone(x,.14,z,.55,.27,.48,'#b4b49a',rand(0,3));
      bush(x+.26,z-.1,.30);
    }
  } else if(key==='vulcao'){
    for(let j=-2;j<=2;j++)patch(j*.88,0,.74,3.2,choose(['#907569','#78666a','#7d6b68']),.057,rand(-.13,.13));
    patch(0,0,3.8,.09,'#d0956c',.068,.24);
    for(const x of [-4.7,4.7])for(let z=-19;z<21;z+=9)if(free(x,z,1.2,1.2)){
      w.cyl(x,.56,z,.30,1.1,'#5d5257');
      w.cyl(x,1.11,z,.37,.16,'#a57357');
      w.cyl(x,1.2,z,.23,.12,'#f8b76a',w.glowBatch);
      w.box(x,1.54,z,.78,.11,.54,'#656063');
    }
  } else if(key==='fungos'){
    disc(0,.055,0,2.46,2.46,'#6c728e');
    disc(0,.061,0,2.28,2.28,'#9389a8');
    for(let j=0;j<10;j++){const a=j*Math.PI/5; w.ball(Math.cos(a)*2.34,.085,Math.sin(a)*2.34,.11,.031,.11,'#b4dedc',w.glowBatch);}
    for(const x of [-3.8,3.8])for(let z=-17;z<18;z+=5)if(free(x,z,.6,.6)){
      mushroom(w,x,z,.32,'#be9dbd',false);
      mushroom(w,x+.42,z-.18,.19,'#92bacb',false);
    }
  } else if(key==='fazenda'){
    for(const [x,z] of [[-4.1,-3],[4.1,-3],[-5,9],[5,9]]){
      if(!free(x,z,1.2,1.2))continue;
      patch(x,z,1.2,1.1,'#b5a26b',.025);
      sunflower(w,x-.26,z-.22,.76);
      sunflower(w,x+.27,z+.19,.82);
    }
    for(const [x,z] of [[-6,4],[8,4],[-11,-3]])bench(w,x,z,'#aa8755','#827454');
  } else if(key==='canais'){
    disc(0,.053,0,2.65,2.65,'#c8b99f');
    for(let j=0;j<8;j++){const a=j*Math.PI/4; disc(Math.cos(a)*.91,.063,Math.sin(a)*.91,1.04,.38,'#e2c4b3');}
    disc(0,.072,0,.46,.46,'#ddcb9d');
    for(const [x,z] of [[-4,-3],[5,-3],[-8,8],[8,6]])bench(w,x,z,'#b68168','#8e725f');
  } else if(key==='porto'){
    for(const z of [-1.7,1.7])patch(0,z,4.35,.14,'#d8b76b',.057);
    for(let j=-3;j<=3;j++)patch(j*.60,0,.34,3.0,'#a0a098',.055,-.40);
    for(const x of [-4.6,4.6])for(let z=-20;z<18;z+=6.8){
      patch(x,z,.8,.95,'#657077',.032);
      for(let j=-2;j<=2;j++)patch(x,z+j*.14,.69,.07,'#a6a79b',.04);
    }
  } else if(key==='outono') {
    for(let j=0;j<22;j++){const a=j*Math.PI*2/22;patch(Math.cos(a)*2.4,Math.sin(a)*2.4,.54,.24,'#b4a37d',.055,Math.PI/2-a);}
    for(let j=0;j<12;j++)patch(rand(-1.6,1.6),rand(-1.6,1.6),.12,.22,choose(['#bb824a','#d6a05d','#b96547']),.056,rand(0,3));
    for(const [x,z] of [[-5,0],[5,-2],[-9,10],[8,-10]])bench(w,x,z,'#9d7856','#756b56');
  }
}
