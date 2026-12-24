// Ferramenta de autoria. O jogo instalado só lê os recursos binários e JSON locais.
import fs from 'node:fs';
import {inflateSync,gzipSync} from 'node:zlib';
import {fileURLToPath} from 'node:url';
import {Scene} from 'three';
import {MODES, PLANTS, FIGHTERS, ZOMBIES, PERKS, DIFFICULTIES} from '../../src/content.js';
import {buildWorld,MAPS} from '../../src/world.js';
import {planTactics,planGarden,planTeam,exportLayout,buildTacticalMeshes} from '../stage/tactics.mjs';
import {addGateSurfaces} from '../stage/bases.mjs';
import {planLong, longRoutes} from '../stage/longas.mjs';
import {routes} from '../stage/escolta.mjs';
import {gardenIds} from '../stage/guardians.mjs';
import {aplicarEstilos} from './estilos.mjs';
import * as extra from './expansao.mjs';
process.chdir(fileURLToPath(new URL('..',import.meta.url)));
fs.mkdirSync('assets',{recursive:true});
const standard=JSON.parse(fs.readFileSync('stage/layout.json','utf8'));
const team=JSON.parse(fs.readFileSync('stage/layout-equipes.json','utf8'));
const escort=JSON.parse(fs.readFileSync('stage/layout-escolta.json','utf8'));
const defense=JSON.parse(fs.readFileSync('stage/layout-defesa.json','utf8'));
const defenses={
  vila:'Defenda a curva da padaria. Da varanda, vigie a rua que contorna a estufa.',
  neve:'Duas rotas cercam a estação. Use a duna de neve para trocar de lado.',
  neon:'Quatro entradas alimentam a avenida. Defenda o cruzamento da subestação.',
  farol:'As rotas se cruzam perto do cais. Vigie a saída do mercado e a curva do armazém.',
  ruinas:'Duas trilhas se unem ao sul do templo. A terceira contorna o arquivo.',
  fungos:'Proteja as duas faces da gruta e vigie o flanco atrás dos cogumelos.',
};
const districts={
  farol:'Atravesse o mercado e a doca seca. O mirante da enseada domina a primeira curva.',
  vulcao:'Contorne os fornos. A galeria dá acesso ao norte e as escadas levam à caldeira.',
  fungos:'Siga pelos cogumelos gigantes ou suba ao platô para cruzar fogo sobre a linha.',
  fazenda:'Acompanhe a carga entre os silos ou use os celeiros para ganhar o flanco.',
  canais:'Passe pelos pavilhões do lago e use as rotas laterais para contornar o palácio.',
  porto:'Cruze os armazéns do cais. A doca elevada cobre o trecho que leva à entrega.',
  outono:'Avance entre os pagodes. O altar dá vista para a curva junto ao salão das lanternas.',
};
// One compressed record per cover, decoded lazily by broto_sim. The rendered
// triangles, including gaps and angled faces, determine projectile contacts.
const surfaces=[];
function saveCover(parts,points,kind){
  if(!parts?.length||!points.length||points.length%9||!points.every(Number.isFinite))
    throw Error('Geometria inválida em '+kind);
  for(const part of parts)part.shape=surfaces.length+1;
  const bytes=Buffer.alloc(points.length*4);
  for(let i=0;i<points.length;i++)bytes.writeFloatLE(points[i],i*4);
  const packed=gzipSync(bytes);
  const size=Buffer.alloc(4);
  size.writeUInt32LE(packed.length);
  surfaces.push(Buffer.concat([size,packed]));
}
function buildMap(m,plan,planner) {
  const scene=new Scene();
  const runtime=buildWorld(scene,m.id);
  const draft=planner(m.id,runtime);
  const layout=exportLayout(draft);
  if(JSON.stringify(plan[m.id])!==JSON.stringify(layout))
    throw Error('Exporte novamente o cenário '+m.id+(plan===escort?' --long':plan===team?' --team':plan===defense?' --garden':''));
  // Drop an original tree with its collider when the arena replaces it.
  for(const [part,points] of runtime.shotMeshes){
    if(layout.obstacles.includes(part))saveCover([part],points,'tree');
  }
  buildTacticalMeshes(null,draft,saveCover);
  scene.traverse(o=>{o.geometry?.dispose(); o.material?.dispose(); o.shadow?.dispose()});
  scene.clear();
  const map={...m,obstacles:[...layout.obstacles,...layout.ceilings],
    rooms:layout.rooms,zones:runtime.zones,pickups:layout.pickups,spawns:runtime.spawns};
  if(plan===standard)return {...map,half:layout.half,zones:layout.zones,spawns:layout.spawns};
  if(plan===team||plan===escort) {
    const arena={...map,id:'arena-'+m.id,bases:layout.bases,half:layout.half,zones:layout.zones};
    if(plan===escort)Object.assign(arena,{id:'arena-longa-'+m.id,description:districts[m.id],spawns:layout.spawns,walkable:layout.walkable});
    addGateSurfaces(arena,saveCover);
    return arena;
  }
  const {core,beds,gates,home,spawn,lanes}=layout.garden;
  if(beds.length!==5||gates.length<2||gates.length>4||lanes.length!==gates.length)
    throw Error('Rotas de defesa inválidas em '+m.id);
  return {map:{...map,id:'defesa-'+m.id,description:defenses[m.id],half:layout.half,zones:[],spawns:gates,walkable:layout.walkable},
    core,beds,home,spawn,lanes};
}
// Keep the normal maps' collision indices stable. A variant always uses its
// own exact mesh and landmarks, including the openings around its covers.
const maps=MAPS.map(m=>buildMap(m,standard,planTactics));
const gardens=Object.fromEntries(MAPS.filter(m=>gardenIds.includes(m.id)).map(m=>[m.id,buildMap(m,defense,planGarden)]));
const arenas_by_team=Object.fromEntries(MAPS.map(m=>[m.id,buildMap(m,team,planTeam)]));
const escorts=Object.fromEntries(MAPS.filter(m=>longRoutes[m.id]).map(m=>[m.id,buildMap(m,escort,planLong)]));
fs.writeFileSync('assets/cover.bin',Buffer.concat(surfaces));
console.log(surfaces.length+' geometrias de cobertura');
// The legacy prototype also contains game modes without a native ruleset.
const modes=MODES.filter(item=>Object.hasOwn(extra.modeText,item.id))
  .map(item=>({...item,text:extra.modeText[item.id],
    ...(item.id==='escolta'?{teams:true,goal:'Dispute o carrinho'}:{}),
    // Team size has its own label at the right of the selection ribbon.
    ...(item.id==='equipes'?{name:'Batalha',short:'Batalha',icon:'duel'}:{})}));
const data={modes,plants:[...PLANTS,...extra.plants],fighters:[...FIGHTERS,...extra.fighters],
    zombies:[...ZOMBIES,...extra.zombies],perks:PERKS,difficulties:DIFFICULTIES,maps,gardens,arenas_by_team,escorts,routes:{...routes,...longRoutes}};
aplicarEstilos(data);
fs.writeFileSync('assets/data.json',JSON.stringify(data,null,2)+'\n');
console.log(Object.fromEntries(Object.entries(data).map(([k,v])=>[k,Object.keys(v).length])));

// A versão WOFF 1 do Fontsource contém as próprias tabelas TrueType em zlib.
// Mantenha os bytes de cada tabela e reconstitua o diretório sfnt para o Rust.
function sfnt(src){
  const input=fs.readFileSync(src);
  if(input.toString('ascii',0,4)!=='wOFF')throw Error(src);
  let n=input.readUInt16BE(12), offset=12+16*n;
  const out=Buffer.alloc(input.readUInt32BE(16));
  const power=Math.floor(Math.log2(n));
  input.copy(out,0,4,8);
  out.writeUInt16BE(n,4);out.writeUInt16BE(16<<power,6);
  out.writeUInt16BE(power,8); out.writeUInt16BE(16*n-(16<<power),10);
  let head;
  for(let i=0;i<n;i++){
    const base=44+20*i,entry=12+16*i;
    const p=input.readUInt32BE(base+4), len=input.readUInt32BE(base+8),full=input.readUInt32BE(base+12);
    const raw=input.subarray(p,p+len);
    const buf=len===full?raw:inflateSync(raw);
    if(buf.length!==full)throw Error('WOFF truncado');
    input.copy(out,entry,base,base+4);input.copy(out,entry+4,base+16,base+20);
    out.writeUInt32BE(offset,entry+8);out.writeUInt32BE(full,entry+12);
    buf.copy(out,offset);
    if(input.toString('ascii',base,base+4)==='head')head=offset;
    offset+=(full+3)&~3;
  }
  if(!head||offset!==out.length)throw Error('WOFF inválido');
  out.writeUInt32BE(0,head+8);
  let sum=0;for(let i=0;i<out.length;i+=4)sum=(sum+out.readUInt32BE(i))>>>0;
  out.writeUInt32BE((0xB1B0AFBA-sum)>>>0,head+8);
  return out;
}
for(const [name,weight] of [['lilita-one',400],['nunito',800]]){
  const base='../node_modules/@fontsource/'+name;
  fs.writeFileSync('assets/'+name+'.ttf',sfnt(base+'/files/'+name+'-latin-'+weight+'-normal.woff'));
  fs.copyFileSync(base+'/LICENSE','assets/'+name+'-OFL.txt');
}
