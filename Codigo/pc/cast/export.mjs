/*
 * Offline asset conversion. Sculptures are loaded from the original sources.
 * Extra pivots are attached to radial foliage and knees before batching. The
 * converted archive contains only rig metadata and packed geometry.
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import * as THREE from 'three';
import {dressCape} from './mantos.mjs';
import {contacts} from './contact.mjs';
import {refinePlants} from './botanica.mjs';
import {addStance} from './stance.mjs';
import {makeMelee} from './laminas.mjs';
import {finishBuds} from './ponteiras.mjs';
import {finishPlants, finishZombies, finishUndeadWeapons} from './acabamento.mjs';
import {addHeldKeg} from './barril.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const source = path.join(here, '../../src');
const plantIds = ['abacaxi', 'pimenta', 'bambu', 'melancia', 'lirio',
  'orquidea', 'cacau', 'hortela', 'pitaya', 'cebola', 'milho',
  'maracuja','coco','lavanda','vitoria','bananeira','dioneia'];
const zombieIds = ['marujo', 'sprinter', 'cuspidor', 'escudo', 'bruto', 'bomba', 'medico',
  'morcego', 'mergulhador', 'roqueiro', 'ninja', 'geada', 'mineiro', 'capitao',
  'almirante', 'sucata', 'matriarca',
  'apicultor','maquinista','ferreiro','arqueiro','cartografo','ilusionista','zelador','faroleiro'];
const undeadIds = ['marujo', 'cuspidor', 'mergulhador', 'geada', 'roqueiro', 'bomba',
  'apicultor','maquinista','ferreiro','arqueiro','medico','cartografo','ninja'];
const undeadOnly = process.argv.includes('--undead-only');
const selected = process.argv.slice(2).filter(name=>name!=='--undead-only');
if(selected.some(name => !(undeadOnly?undeadIds:[...plantIds,...zombieIds]).includes(name))) {
  throw new Error('Pass valid actor IDs to export only their assets');
}
const included = id => selected.length===0 || selected.includes(id);

function patch(code, before, after) {
  if (!code.includes(before)) throw new Error('Source changed: ' + before);
  return code.replace(before, after);
}

async function load(file, sculpt) {
  let code = fs.readFileSync(path.join(source, file), 'utf8');
  // A data URL permits additions to the runtime hierarchy without writing or
  // changing the original game. The Three module imports get resolved first.
  code = code.replace(/from '(three[^']*)'/g, (_, packageName) =>
    "from '" + import.meta.resolve(packageName) + "'");
  code = sculpt(code);
  const extension = file === "undead-weapons.js" ? "undead-extra.js" : file.replace(".js", "-extra.js");
  code += "\n" + fs.readFileSync(path.join(here,extension), "utf8");
  if (file === "zombies.js") code += "\n" + fs.readFileSync(path.join(here,"costura.js"),"utf8");
  if (file === "zombies.js") code += "\n" + fs.readFileSync(path.join(here,"boss-extra.js"),"utf8");
  if (file === "plants.js") code += "\n" + fs.readFileSync(path.join(here,"dioneia.js"),"utf8");
  const finish = file === 'plants.js' ? finishPlants : file === 'zombies.js' ? finishZombies : finishUndeadWeapons;
  code = finish(code, patch);
  if (file === 'plants.js') code = finishBuds(code, patch);
  return import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
}

const plants = await load('plants.js', original => {
  let code = refinePlants(original,patch);
  // A leaf keeps its own surface and vein geometry under one anchored pivot.
  const branch = `
function anchored(m, name, a, b, draw) {
  const pivot = new THREE.Group(), local = new Model();
  pivot.name = name; pivot.position.set(...a); pivot.userData.tip = b;
  draw(local); local.finish();
  local.root.position.set(-a[0], -a[1], -a[2]);
  pivot.add(local.root); m.root.add(pivot);
}
`;
  code = patch(code, 'function roots(m,p', branch + 'function rootCluster(m,p');
  code = patch(code, 'growth(m,[[x*.075,.075,z*.065]', 'anchored(m,"root-fibre",[x*.075,.075,z*.065],[x*w,.012,z*rz],b=>growth(b,[[x*.075,.075,z*.065]');
  code = patch(code, "[.037,.026,.012,.003],i%2?'#80734d':green.dark,'matte');", "[.037,.026,.012,.003],i%2?'#80734d':green.dark,'matte'));");
  // Keep a single tier around the crown. The original overlapping inner
  // ring placed its blades through the stems before wind was even applied.
  const cluster=code.slice(code.indexOf('function rosette('),code.indexOf('function flutter('));
  if (!cluster.startsWith('function rosette(')) throw Error('Missing rosette builder');
  code = patch(code, cluster, `
function leafCluster(m,id,p,rx=.70,rz=.55,y=.15,n=8,tip=.38,serration=.15) {
  const green=p.base??p;
  const tight=['abacaxi','melancia','pitaya','cacau','lavanda','milho','dioneia'].includes(id);
  // Leave open sectors for the three bamboo shoots and the lateral
  // vines and the pendant banana flower. Start each blade outside its stalk.
  const sectors={
    bambu:    [[5,.32],[63,.65],[124,.54],[164,.29],[203,.29],[246,.57],[286,.33],[324,.32]],
    melancia: [[0,.36],[26,.39],[119,.38],[180,.36],[241,.38],[329,.39]],
    bananeira:[[4,.35],[107,.35],[156,.35],[207,.35],[259,.35],[311,.35]],
    pitaya:   [[0,.28],[44,.29],[120,.29],[160,.28],[200,.28],[240,.29],[316,.29]],
  }[id];
  const palm=id==='coco';
  const count=sectors?.length??n;
  // Limit the width to the angular sector between neighbours, leaving
  // room for twist at the outer rim.
  for(let i=0;i<count;i++){
    const a=sectors?sectors[i][0]*PI/180:i*2*PI/count;
    const rearStalk=id==='lavanda' && Math.cos(a)<-.8;
    const seat=sectors ? sectors[i][1] : (palm||rearStalk) ? .35 : tight ? .28 : .245;
    const x=Math.sin(a),z=Math.cos(a);
    const k=.972+.078*Math.cos(i*2.3);
    const radius=Math.max(seat+.27,k*Math.hypot(x*rx*1.16,z*rz*1.25));
    // Seats further down a leaning stalk need extra clearance above
    // the rising roots. Lower the arch by the same amount at midspan.
    // Bamboo leaves emerge above the first raised joint of the cane.
    const rise=(id==='bambu' ? .050 : .013)+.24*Math.max(0,seat-.24);
    const shoulder=.169+.14*y+rise;
    const origin=[x*seat,shoulder,z*seat];
    const end=[x*radius,.058+.042*(i%3),z*radius];
    const gap=sectors ? Math.min((sectors[i][0]+360-sectors[(i+count-1)%count][0])%360,
      (sectors[(i+1)%count][0]+360-sectors[i][0])%360)*PI/360:PI/n;
    const width=Math.min(id==='orquidea' ? .182 : .212,(seat+radius)*.355*Math.tan(gap),.55*(radius-seat));
    const curve=(tight ? .112 : .165)+.16*tip+.043*(i%2)-.63*rise;
    const paint=i%3===1?green.light:i%3===0?green.leaf:green.dark;
    growth(m,[[x*.11,.119,z*.11],[x*.19,shoulder-.016,z*.19],origin],[.043,.029,.015],paint,'skin',.025,true);
    anchored(m,'rosette-leaf',origin,end,b=>
      leaf(b,origin,end,width,paint,curve,.235,[0,1,0],'skin',true,serration*.66));
  }
}
`);
  code=patch(code, 'rosette(m,p,.78,.64,.20,11,.39,.25);\n  rosette(m,p,.62,.49,.30,9,.48,.29);',
    'rosette(m,p,.78,.64,.20,9,.39,.25);');
  code = patch(code, 'function flutter(m,pivot,build,amount=.05,frequency=1.7) {', `
function base(m, draw) {
  const base = new Model();
  base.root.name = 'plant-base';
  draw(base); base.finish(); m.root.add(base.root);
}
function roots(m,...args){base(m,b=>rootCluster(b,...args));}
// Mount the blades on the same moving crown as the lower stems. Only
// the roots have independent ground contact during a change of direction.
function rosette(m,...args){leafCluster(m,m.plantId,...args);}
function flutter(m,pivot,build,amount=.05,frequency=1.7) {
`);
  code = patch(code, 'm.motion.push({root:pivotRoot,amount,frequency,phase:m.motion.length*1.6});',
    `pivotRoot.name = 'flutter';
    pivotRoot.userData = {amount, frequency, phase:m.motion.length*1.6};
    m.motion.push({root:pivotRoot,amount,frequency,phase:m.motion.length*1.6});`);
  code = patch(code, 'heroes[name](m,p);m.finish();root.add(m.root);', `
    m.plantId=name;
    heroes[name](m,p);m.finish();
    m.root.name='plant-body';
    root.name='plant-actor';root.add(m.root);
    for(const base of [...m.root.children]) {
      if(base.name==='plant-base') root.add(base);
    }
`);
  code = patch(code, 'animate(0,0);\n  return {root,animate};', 'return {root,animate};');
  code = patch(code, 'const end=buds[name](m,p,rotating);m.finish();root.add(m.root);',
    "const end=buds[name](m,p,rotating);m.finish();root.add(m.root);root.name='fps';m.root.name='weapon-body';for(const stock of [...m.root.children]){if(stock.name==='weapon-stock') root.add(stock);}plantFuel(m.root,name,p,end);");
  code = patch(code, 'function fpsStem(m,p,r=.077) {', `
function fpsStem(m,p,r=.077){anchored(m,'weapon-stock',[0,0,0],[0,0,.20],b=>fpsStemGeometry(b,p,r));}
function fpsStemGeometry(m,p,r=.077) {
`);
  code = patch(code, 'spin=new THREE.Group();', "spin=new THREE.Group();spin.name='rotor';");
  code = patch(code, 'animate(0,0,{});\n  return {root,muzzle,animate};', 'return {root,muzzle,animate};');
  code = patch(code, 'foliage(m,p,[s*.033,-.054,.111],[s*.158,-.053,-.132],.075,.18,s===1?p.light:p.leaf,[s,1,0]);',
    'anchored(m,"weapon-leaf",[s*.033,-.054,.111],[s*.158,-.053,-.132],b=>foliage(b,p,[s*.033,-.054,.111],[s*.158,-.053,-.132],.075,.18,s===1?p.light:p.leaf,[s,1,0]));');
  code = patch(code, 'leaf(m,[s*.041,-.085,.135],[s*.19,-.19,.046],.067,p.light,.10,.32,[s,1,0],\'skin\',true,.17);',
    'anchored(m,"weapon-leaf",[s*.041,-.085,.135],[s*.19,-.19,.046],b=>leaf(b,[s*.041,-.085,.135],[s*.19,-.19,.046],.067,p.light,.10,.32,[s,1,0],\'skin\',true,.17));');
  code = patch(code, 'leaf(m,[x+dx*r*.46,y+dy*r*.46,z+.04],[x+dx*r*1.32,y+dy*r*1.32,z-length],r*.44,\n      i%2?c:c2,.12,.25,[dx,dy,0],\'skin\',true);',
    'anchored(m,"weapon-petal",[x+dx*r*.46,y+dy*r*.46,z+.04],[x+dx*r*1.32,y+dy*r*1.32,z-length],b=>leaf(b,[x+dx*r*.46,y+dy*r*.46,z+.04],[x+dx*r*1.32,y+dy*r*1.32,z-length],r*.44,i%2?c:c2,.12,.25,[dx,dy,0],\'skin\',true));');
  return code;
});

const zombies = await load('zombies.js', original => {
  let code = original;
  // The hand used to contain a permanently fused stick of dynamite. The
  // desktop thrower carries a removable barrel on its own forearm pivot.
  code = patch(code, `  } else if(id==='bomba'){
    p.cyl(0xc44e43,.006,y,.25,.075,.075,.28,Math.PI/2+.1);
    p.cyl(0xeab55a,.006,y,.40,.072,.072,.048,Math.PI/2+.1);
    p.tube(0x3c3b42,[[.006,y,.424],[.065,y+.07,.45],[.10,y+.09,.45]],.014,7);
    p.ball(0xffb743,.10,y+.09,.45,.033);
  } else if(id==='medico'){`, `  } else if(id==='medico'){`);
  // Keep the socket and painted scars in the skull. The sclera, iris and
  // glint ride together, and each eyebrow pivots about its own root.
  code = patch(code, "add('head',[0,1.55-hip,.028],p=>{face(p,id,d); headgear(p,id,d);});",
    'articulatedHead(add,id,d,hip);');
  code = patch(code,'const pale=slit?',`
    p=p.feature('lid',x,y,z+.044);
    const pale=slit?`);
  code = patch(code,'ca(brow,-.132',`
    const ridge=(c,x,y,z,sx,sy,sz,tilt)=>
      p.feature('ridge',x*s,y,z).ball(c,x*s,y,z,sx*s,sy,sz,tilt);
    ridge(brow,-.132`);
  code = patch(code,'ca(brow,.132','ridge(brow,.132');
  // Seat the saliva against the original lip before grouping it with the
  // teeth. The mask on the ninja is a single rigid piece.
  code = patch(code,'sculptMouth(p,id,d,expr);',`
    if(expr.mouth){
      const start=p.geometries.length;
      sculptMouth(p,id,d,expr);
      const [x,y]=expr.mouth;
      p.feature('bite',x*s,y,.223).geometries.push(...p.geometries.splice(start));
    }`);
  // The guitar's original frets were level above a descending round neck.
  // Keep the body and wooden core, then fit a flat playing surface.
  const frets = code.match(/p\.rod\(0x62515b,\[\.22,y\+\.16,\.315\][\s\S]*?p\.ball\(STEEL,\.305,y\+\.016,\.31,\.025\);/);
  if(!frets)throw new Error('Missing guitar fretboard');
  code = patch(code,frets[0],'fretboard(p,d,y);');
  // Seat the fittings against their curved surfaces in the desktop rig.
  code = patch(code, '.113,0xf7d47c,.025', '.099,0xf7d47c,.025');
  code = patch(code, '-.20,-.27,.14,.032,.11,.025', '-.159,-.247,.100,.032,.094,.025');
  code = patch(code, 'p.rod(STEEL,[.02,y+.21,.52],[.02,y+.28,.62],.025,.004);',
    `p.rod(0x436675,[.02,y+.167,.471],[.02,y+.211,.528],.050,.027);
     p.rod(STEEL,[.02,y+.204,.519],[.02,y+.28,.62],.021,.004);`);
  // The archer has a separate wrist-local mesh for the moving hand.
  code = patch(code, "add(name+'Fore',elbow,p=>lowerArm(p,id,d,side),name,elbow);", `
    if(id==='arqueiro'){
      const fore=new Sculpture(),hand=new Sculpture();
      const wrist=[side*.013,-.445,.082];
      lowerArm(fore,id,d,side,hand);
      const foreGeom=fore.finish();foreGeom.translate(...elbow.map(x=>-x));
      pieces[name+'Fore']={geometry:foreGeom,position:elbow,parent:name};
      const handGeom=hand.finish();
      pieces[name+'Hand']={geometry:handGeom,position:wrist.map((x,i)=>x-elbow[i]),parent:name+'Fore'};
    }else add(name+'Fore',elbow,p=>lowerArm(p,id,d,side),name,elbow);`);
  code = patch(code, 'p.gem(d.trim,0,-.05,.173,.058,.063,.030);',
    'p.gem(d.trim,0,-.05,.213,.058,.063,.030);');
  code = patch(code, 'function leg(p,id,d,side) {', 'function leg(p,id,d,side,lower,foot) {');
  // The knee bolt must move with its axle, not with the toe.
  code = patch(code, '    bolt(p,0,-.35,.135,0x485460,.042);\n', '');
  code = patch(code, 'p.cyl(d.trim,0,-.34,.090,.112,.112,.063,Math.PI/2);',
    'p.cyl(d.trim,0,-.34,.090,.112,.112,.063,Math.PI/2); bolt(p,0,-.34,.126,0x485460,.042); p=lower;');
  code = patch(code, 'p.ball(pants,side*.013,upper,.018,r*.91,r*.89,r*.91);',
    'p.ball(pants,side*.013,upper,.018,r*.91,r*.89,r*.91); p=lower;');
  code = patch(code, 'p.box(0x37434d,0,-.71,.080,.44,.19,.52);',
    'p=foot;p.box(0x37434d,0,-.71,.080,.44,.19,.52);');
  code = patch(code, 'p.ball(shoe,0,-.694,.105,r*1.22,.106,.202,side*.025);',
    'p=foot;p.ball(shoe,0,-.694,.105,r*1.22,.106,.202,side*.025);');
  code = patch(code,
    "add('legR',[x,.802,0],p=>leg(p,id,d,1),'bodyRig');\n    add('legL',[-x,.802,0],p=>leg(p,id,d,-1),'bodyRig');",
    `for(const side of [1,-1]){
      const name=side===1?'legR':'legL';
      const thigh=new Sculpture(), shin=new Sculpture(),foot=new Sculpture();
      const knee=d.robot?[0,-.34,0]:[side*.014,id==='sprinter'?-.27:-.35,.015];
      leg(thigh,id,d,side,shin,foot);
      pieces[name]={geometry:thigh.finish(),position:[side*x,.802,0],parent:'bodyRig'};
      const geom=shin.finish();geom.translate(-knee[0],-knee[1],-knee[2]);
      pieces[name+'Shin']={geometry:geom,position:knee,parent:name};
      const ankle=d.robot?[0,-.63,.005]:[side*.015,-.63,.025];
      const boot=foot.finish();boot.translate(-ankle[0],-ankle[1],-ankle[2]);
      pieces[name+'Foot']={geometry:boot,position:ankle.map((v,i)=>v-knee[i]),parent:name+'Shin'};
    }`);
  code = patch(code, 'const upper=new THREE.Group();', "const upper=new THREE.Group();rig.name='rig';body.name='bodyRig';upper.name='upper';");
  code = patch(code, 'animate(0,0,{});\n  return {root,animate};',
    'root.userData={height:d.height,big:!!d.big,ghost:!!d.ghost,wings:!!d.wings,stance:stance[key]};return {root,animate};');
  return code;
});
const undead = await load('undead-weapons.js', code => {
  code = patch(code, 'const end=builders[id](b,appearance[id]);', 'const end=builders[id](b,appearance[id]);weaponEnergy(b,id,end);');
  return patch(code, 'animate(0,0,{});\n  return {root,muzzle,animate};',
    "root.name='fps';model.name='weapon-body';root.userData.weaponPose=poses[name];return {root,muzzle,animate};");
});

// Preserve the native vertex layout and carry the finish per draw part.
// Plant primitives carry an explicit tag; the undead palettes distinguish
// skin and clothing even when the original sculpture merges them together.
// The world rig batches armor, equipment and fabric under the same
// animated pivot. Keep the hardware's original metal response after merging.
const fittings={
  escudo: [0x415262, 0x586a7b, 0x53616d, 0x7f8b8c, 0x6e6c69],
  mergulhador: [0x8aada7, 0x425e65, 0x819796, 0x7b96a2],
  cuspidor: [0x435963, 0x647879, 0xb4c3a2, 0x52636a],
  mineiro: [0x77737b, 0x5f626d, 0x9fabb1, 0x5d6672],
  maquinista: [0x545964, 0x788d94, 0x536c80, 0x647e8c],
  ferreiro: [0x62626b, 0x52515c, 0x99919a, 0x4e5356],
  faroleiro: [0xa77e5d, 0x875b56, 0xb7a477, 0x9f7959],
  almirante: [0x637481, 0x484659, 0xa67c54],
};

function materialFor(mesh,kind,palette,i) {
  const geometry=mesh.geometry, tagged=geometry.attributes.surface;
  if(tagged)return tagged.getX(i);
  const material=mesh.material;
  if(material.emissiveIntensity>0&&material.emissive.getHex()!==0)return 0;
  if(kind==='plant'||kind==='weapon'){
    if(mesh.name==='escultura'){
      const c=geometry.attributes.color;
      return c.getY(i)>c.getX(i)*.80&&c.getY(i)>c.getZ(i)*1.12?1:2;
    }
    return 2;
  }
  if(material.metalness>.14)return 5;
  const name=mesh.name;
  if(name.startsWith('expression-lid'))return 6;
  const c=geometry.attributes.color;
  const r=c.getX(i),g=c.getY(i),b=c.getZ(i);
  const distance=target=>target ? Math.abs(r-target.r)+Math.abs(g-target.g)+Math.abs(b-target.b) : Infinity;
  const skin=Math.min(distance(palette.skin),distance(palette.shade));
  const cloth=distance(palette.coat), trim=distance(palette.trim), leather=Math.min(distance(palette.shoe),distance(palette.glove));
  if(name==='expression-bite')return r>.55&&g>.38?0:3;
  if(name.startsWith('expression-'))return 3;
  if(palette.fittings){
    const limit=Math.min(.055,skin,cloth,leather);
    for(const tone of palette.fittings)if(distance(tone)<limit)return 5;
  }
  if(skin<.19&&skin<cloth&&skin<leather)return 3;
  if(leather<.14&&leather<cloth&&leather<trim)return 7;
  if(trim<.15&&trim<cloth)return 5;
  if(cloth<.20)return 4;
  if(palette.robot)return 5;
  if(name.includes('Foot'))return 7;
  if(name==='head')return geometry.attributes.position.getY(i)>.27?4:3;
  if(kind==='undead'||name.toLowerCase().includes('weapon')||name.includes('Fore')||name.includes('npc-bow')){
    return r>g*1.3&&g>b*1.35?7:5;
  }
  return 4;
}

function meshBatches(mesh,kind,palette) {
  const originalIndex=mesh.geometry.index;
  const surfaces=new Uint8Array(mesh.geometry.attributes.position.count);
  for(let i=0;i<surfaces.length;i++)surfaces[i]=materialFor(mesh,kind,palette,i);
  const groups=new Map();
  for(let i=0;i<originalIndex.count;i+=3){
    const a=originalIndex.getX(i),b=originalIndex.getX(i+1),c=originalIndex.getX(i+2);
    const surface=surfaces[b]===surfaces[c]?surfaces[b]:surfaces[a];
    if(!groups.has(surface))groups.set(surface,[]);
    groups.get(surface).push(a,b,c);
  }
  // A tiny detail is not worth a separate draw. The batches preserve every
  // triangle and all continue to use the original animation pivot.
  const ordered=[...groups].sort((a,b)=>b[1].length-a[1].length);
  for(let i=ordered.length-1;i>0;i--){
    if(ordered[i][1].length>=216||ordered[i][0]===6)continue;
    ordered[0][1].push(...ordered[i][1]);ordered.splice(i,1);
  }
  const shade=contacts(mesh.geometry);
  return ordered.map(([surface,indices])=>packMesh(mesh,indices,surface,shade));
}

function packMesh(mesh,sourceIndices,surface,shade) {
  const p = mesh.geometry.attributes.position;
  const n = mesh.geometry.attributes.normal;
  const c = mesh.geometry.attributes.color;
  const lookup = new Map();
  const indexMap = new Map();
  const vertices = Buffer.allocUnsafe(Math.min(p.count,sourceIndices.length) * 12);
  const vertex = Buffer.allocUnsafe(12);
  let count = 0;
  for(const i of sourceIndices) {
    if(indexMap.has(i))continue;
    for(let axis=0;axis<3;axis++) {
      const value = p.array[i*3+axis];
      const packed = Math.round(value * 8192);
      if(!Number.isFinite(packed) || Math.abs(packed)>32767) throw new Error('Invalid position ' + value);
      vertex.writeInt16LE(packed,axis*2);
      const normal = n.array[i*3+axis];
      if(!Number.isFinite(normal)) throw new Error('Invalid normal');
      vertex.writeInt8(Math.round(127*Math.max(-1,Math.min(1,normal))),6+axis);
      const linear = c.array[i*3+axis] * (shade?.[i] ?? 1);
      const srgb = THREE.ColorManagement.convert(new THREE.Color(linear,linear,linear),THREE.LinearSRGBColorSpace,THREE.SRGBColorSpace).r;
      vertex.writeUInt8(Math.round(255*Math.max(0,Math.min(1,srgb))),9+axis);
    }
    const key = vertex.toString('latin1');
    let index = lookup.get(key);
    if(index===undefined){
      index=count++;
      vertex.copy(vertices,index*12);
      lookup.set(key,index);
    }
    indexMap.set(i,index);
  }
  const wide=count>65535;
  const indices=Buffer.allocUnsafe(sourceIndices.length*(wide?4:2));
  for(let i=0;i<sourceIndices.length;i++) {
    const value=indexMap.get(sourceIndices[i]);
    if(wide) indices.writeUInt32LE(value,i*4);
    else indices.writeUInt16LE(value,i*2);
  }
  return {
    info:{count, indices:sourceIndices.length, wide, surface, emissive:mesh.material.emissive.clone().multiplyScalar(mesh.material.emissiveIntensity).toArray()},
    buffers:[vertices.subarray(0,count*12),indices]
  };
}

function exportAsset(id, kind, actor) {
  const root = actor.root;
  if(kind==='zombie')dressCape(root,id,zombies.desktopPalette(id).wide);
  if(kind==='zombie'&&id==='bomba')addHeldKeg(actor);
  root.updateMatrixWorld(true);
  const bounds = new THREE.Box3().setFromObject(root,true);
  // Dormant forms must not resize the base character or its viewmodel.
  if(kind==='zombie') zombies.addBossForms(actor,id);
  addStance(actor,id,kind);
  const nodes=[], parts=[], buffers=[];
  const colors=kind==='zombie'?zombies.desktopPalette(id):kind==='undead'?undead.desktopPalette(id):{};
  const palette={robot:colors.robot};
  if(kind==='zombie' && fittings[id])palette.fittings=fittings[id].map(c=>new THREE.Color(c));
  for(const name of ['skin','shade','coat','trim','shoe','glove']){
    const value=colors[name];if(value!==undefined)palette[name]=new THREE.Color(value);
  }
  let muzzle = null;
  function visit(node,parent) {
    const index=nodes.length;
    nodes.push({parent,name:node.name,position:node.position.toArray(),data:node.userData});
    if(node.isMesh) {
      for(const packed of meshBatches(node,kind,palette)){
        packed.info.node=index;parts.push(packed.info);
        buffers.push(...packed.buffers);
      }
    }
    if(node===actor.muzzle) muzzle=index;
    for(const child of node.children) visit(child,index);
  }
  visit(root,-1);
  const info = {id,kind,nodes,parts,muzzle,center:bounds.getCenter(new THREE.Vector3()).toArray(),size:bounds.getSize(new THREE.Vector3()).toArray()};
  const metadata=Buffer.from(JSON.stringify(info));
  const length=Buffer.allocUnsafe(4);length.writeUInt32LE(metadata.length);
  const archive=gzipSync(Buffer.concat([length,metadata,...buffers]),{level:9});
  fs.writeFileSync(path.join(here,'assets',kind+'-'+id+'.bin.gz'),archive);
  console.log(id,kind,parts.length,(archive.length/1024).toFixed(1)+' KiB');
}

if(!undeadOnly){
  for(const id of plantIds.filter(included)) exportAsset(id,'plant',plants.makePlant(id));
  for(const id of zombieIds.filter(included)) exportAsset(id,'zombie',zombies.makeZombie(id));
  for(const id of plantIds.filter(included)) if(id!=='dioneia') exportAsset(id,'weapon',makeMelee(id) ?? plants.makeWeapon(id));
}
for(const id of undeadIds.filter(included)) exportAsset(id,'undead',makeMelee(id) ?? undead.makeUndeadWeapon(id));
