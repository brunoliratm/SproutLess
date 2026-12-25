// Each file is a passive, pre-sized chunk. Classic scripts allow both HTTP
// caching and an offline launch from file:// without disabling browser security.
import {createHash} from 'node:crypto';
import {existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, statSync, writeFileSync} from 'node:fs';
import {basename, dirname, resolve, join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {build} from 'esbuild';

const root = fileURLToPath(new URL('..',import.meta.url));
if (!process.argv[2]) throw Error('Informe a pasta de saída do wasm-bindgen.');
const wasm = resolve(process.argv[2]);
const dest = resolve(process.argv[3] || process.env.SPROUTLESS_WEB_DIR || join(root,'../Navegador'));
const out = join(dest,'dados');
process.chdir(root);

const demo = readFileSync('sim/src/demo.rs','utf8');
function catalogue(name) {
    const match = demo.match(new RegExp(`pub const ${name}:\\s*\\[&str;\\s*(\\d+)\\]\\s*=\\s*\\[([^\\]]*)\\];`));
    if(!match) throw Error('Lista de prévia ausente: '+name);
    const ids = [...match[2].matchAll(/"([a-z0-9-]+)"/g)].map(([,id])=>id);
    if(ids.length!==Number(match[1]) || new Set(ids).size!==ids.length) throw Error('Lista inválida: '+name);
    return ids;
}

const plants = catalogue('PLANTS');
const fighters = catalogue('FIGHTERS');
const modes = catalogue('MODES');
const maps = catalogue('MAPS');
const data = JSON.parse(readFileSync('assets/data.json','utf8'));
for (const [ids, roster] of [[plants, data.plants], [fighters, data.fighters]]) {
    for (const id of ids) {
        if (!roster.some(h=>h.id===id) || !data.categories[id])
            throw Error('Personagem da prévia ausente no elenco do PC: '+id);
    }
}
const gardens = maps.filter(id=>id==='vila' && modes.includes('defesa')).map(id=>data.gardens[id].map);
const teamMaps = maps.map(id=>data.arenas_by_team[id]);
const baseMaps = maps.map(id=>data.maps.find(map=>map.id===id));
// Data::arenas also includes retained base maps even when the demo plays
// on their team arena. The cover index remains global, so the prefix must
// include every original record up to that maximum, without renumbering.
const retained = [...baseMaps,...teamMaps,...gardens];
if(retained.some(map=>!map)) throw Error('Mapa da prévia ausente em data.json.');
const expectedCover = retained.reduce((max,map)=>map.obstacles.reduce((n,o)=>Math.max(n,o.shape??0),max),0);

function coverPrefix() {
    const bytes = readFileSync('assets/cover.bin');
    let count=0,offset=0,end=0;
    while(offset<bytes.length){
        if(offset+4>bytes.length)throw Error('Registro de cobertura truncado.');
        const length=bytes.readUInt32LE(offset);
        if(length<18 || offset+4+length>bytes.length || bytes[offset+4]!==0x1f || bytes[offset+5]!==0x8b) {
            throw Error('Registro de cobertura inválido: '+(count+1));
        }
        offset+=4+length;
        if(++count===expectedCover)end=offset;
    }
    if(count<expectedCover || expectedCover>0 && !end)throw Error('Arquivo de cobertura incompleto para a prévia.');
    console.log('Coberturas preservadas:',expectedCover,'de',count);
    return bytes.subarray(0,end);
}

const actors = [
    ...plants.map(id=>`plant-${id}.bin.gz`),
    ...plants.map(id=>`weapon-${id}.bin.gz`),
    // The first-person weapons of playable zombies use undead-*.
    ...fighters.map(id=>`undead-${id}.bin.gz`),
    // All horde NPCs remain available in Guardiões.
    ...readdirSync('cast/assets').filter(name=>/^zombie-[a-z0-9-]+\.bin\.gz$/.test(name)).sort(),
].map(name=>'cast/assets/'+name);
// Menu backdrop is vila; Batalha/Escolta share each short team arena.
// Guardiões uses its garden layout. The other base map is used by cover
// validation, but its scenery is never requested by the preview runtime.
const layouts = [...new Set(['vila',...teamMaps.map(map=>map.id),...gardens.map(map=>map.id)])];
const assets = [
    ...actors,
    'stage/assets/sala.gz',
    ...layouts.map(id=>`stage/assets/${id}.gz`),
    ...layouts.map(id=>`stage/assets/ambient/${id}.rg.gz`),
];
const interfaceFiles = {
    'titulo.png':'assets/sproutless-title.png',
    'icone.png':'assets/broto-bravo.png',
    'vila.png':'assets/vila-rua.png',
    'lilita-one.ttf':'assets/lilita-one.ttf',
    'nunito.ttf':'assets/nunito.ttf',
    'lilita-one-OFL.txt':'assets/lilita-one-OFL.txt',
    'nunito-OFL.txt':'assets/nunito-OFL.txt',
    'motor.js':join(wasm,'game.js'),
};
// Direct media URLs keep the optional movies out of the WASM startup payload.
for(const id of modes) interfaceFiles['modo-'+id+'.webm']='assets/modos/'+id+'.webm';
const posters=modes.map(id=>{
    const clip=readFileSync('assets/modos/'+id+'.mjpg');
    const end=clip.indexOf(Buffer.from([0xff,0xd9]));
    if(end<0)throw Error('Clipe de modo incompleto: '+id);
    return [id,clip.subarray(0,end+2)];
});
// Fail before changing the output if a required asset is missing.
for(const path of [...assets,...Object.values(interfaceFiles),join(wasm,'game_bg.wasm')]) {
    if(!statSync(path,{throwIfNoEntry:false})?.isFile())throw Error('Arquivo necessário ausente: '+path);
}
const cover = coverPrefix();

mkdirSync(out,{recursive:true});
const files={};
let total=0,encoded=0;
function put(name,data) {
    const file=join(dest,name);
    encoded+=data.length;
    if (existsSync(file) && readFileSync(file).equals(data)) return;
    const staging=file+'.part-'+process.pid;
    writeFileSync(staging,data,{flag:'wx'});
    renameSync(staging,file);
}
function store(id,raw) {
    const js=Buffer.from('sproutData("'+raw.toString('base64')+'");\n');
    const name='dados/'+id.replace(/^(stage|cast)\/assets\//,'$1-').replace(/[./]/g,'-')+'.js';
    if(Object.values(files).some(entry=>entry[0]===name))throw Error('Colisão de nomes em '+id);
    const sum=createHash('sha256').update(js).digest('base64');
    files[id]=[name,raw.length,'sha256-'+sum];
    put(name,js);
    total+=raw.length;
}

for(const path of assets)store(path,readFileSync(path));
store('assets/cover.bin',cover);
store('game.wasm',readFileSync(join(wasm,'game_bg.wasm')));
const code=await build({
    entryPoints:['web/jogo.js'],bundle:true,write:false,format:'iife',
    minify:true,target:'es2021',charset:'utf8',legalComments:'none',
    define:{__GAME_FILES__:JSON.stringify(files)},
});
for(const [name,source] of Object.entries(interfaceFiles))put('dados/'+name,readFileSync(source));
for(const [id,image] of posters)put('dados/modo-'+id+'.jpg',image);
put('dados/jogo.js',Buffer.from(code.outputFiles[0].contents));
const {version}=JSON.parse(readFileSync('../package.json','utf8'));
const counts=`${plants.length+fighters.length} personagens · ${modes.length} modos · ${maps.length} mapas`;
const fullCounts=[data.plants.length+data.fighters.length,data.modes.length,data.maps.length].join(',');
const html=readFileSync('web/index.html','utf8')
    .replace(/src="dados\/(motor|jogo)\.js"/g,(_,name)=>{
        const sum=createHash('sha256').update(readFileSync(join(out,name+'.js'))).digest('hex');
        return 'src="dados/'+name+'.js?v='+sum.slice(0,12)+'"';
    })
    .replace(/(<span id="version">)[^<]*(<\/span>)/,(_,before,after)=>before+version+after)
    .replace(/(<p id="catalogue">)[^<]*(<\/p>)/,(_,before,after)=>before+counts+after)
    .replace(/data-full="[\d,]+"/,'data-full="'+fullCounts+'"');
put('index.html',Buffer.from(html));

// Keep repeat builds compact without deleting old distributions or touching
// unrelated user files. Move only obsolete generated chunks to a sibling
// archive after the current output and manifest have been written.
const current=new Set(Object.values(files).map(([path])=>basename(path)));
const generated=/^(?:cast-(?:plant|weapon|undead|zombie)-[a-z0-9-]+-bin-gz|stage-[a-z0-9-]+-gz|assets-cover-bin|game-wasm)\.js$/;
const obsolete=readdirSync(out,{withFileTypes:true}).filter(entry=>entry.isFile()&&generated.test(entry.name)&&!current.has(entry.name));
if(obsolete.length) {
    const archive=mkdtempSync(join(dirname(dest),basename(dest)+'-dados-anteriores-'));
    for(const entry of obsolete)renameSync(join(out,entry.name),join(archive,entry.name));
    console.log(obsolete.length,'partes obsoletas arquivadas em',archive);
}
console.log(dest,Object.keys(files).length,'partes independentes,',
    (total/1048576).toFixed(1),'MiB de dados,',
    (encoded/1000000).toFixed(1),'MB no pacote antes dos avisos de licença.');
