// Offline asset preparation. Requires the original project's development dependencies.
import * as T from 'three';
import { kegModel } from '../cast/barril.mjs';
import { buildWorld, MAPS } from '../../src/world.js';
import { readFileSync, writeFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { addDetails } from './details.mjs';
import { planTactics, planGarden, planTeam, exportLayout, buildTacticalMeshes } from './tactics.mjs';
import { planLong, longIds, drawTerraces } from './longas.mjs';
import { drawDistrict } from './paisagem-longa.mjs';
import { gardenIds } from './guardians.mjs';
import { connectTrails, drawHeights } from './relevo.mjs';
import { drawBoundary } from './perimetro.mjs';
import { separateFaces } from './faces.mjs';
import { buildClearing } from './sala.mjs';
import { plantingArea } from './canteiros.mjs';

const destination = new URL('./assets/', import.meta.url);
const vec = value => value.toArray();
const lightColor = light => vec(light.color.clone().multiplyScalar(light.intensity));
const axis = (x,y,z) => new T.Vector3(x,y,z);

// Intercept the original primitive batches at export time. The original JS
// stays untouched and the runtime uses no JavaScript. Keep one anchor for
// every component of a tree, house or fence, even for nested decorations.
function preparedBuilder(){
    const original=readFileSync(new URL('../../src/world.js',import.meta.url),'utf8');
    const importLine="import * as THREE from 'three';";
    const hook='const positions = g.attributes.position.array;';
    const vertex='this.p.push(this.v.x,this.v.y,this.v.z);';
    const panorama='const distanceBatch = new Batch(staticGroup,material,false,false);';
    const landscape='decorate(w,key);';
    const cloudTone='tone=theme.cloud';
    if(![importLine,hook,vertex,panorama,landscape,cloudTone].every(s=>original.includes(s)))
        throw new Error('O formato da malha original foi alterado');
    // Keep the complete clusters outside the fence, including the widest
    // hill, rock and mushroom cap. Preserve the seeded stream and all props.
    const objects=/function (\w+)\((w,)?x,z(?=[,)])/g;
    const modified=original
        .replace('../game/stage/folhagem.mjs',new URL('./folhagem.mjs',import.meta.url).href)
        // sky.frag paints the whole cloud layer. Keep the original placement
        // calls (and their RNG draws), but omit the static ellipsoids.
        .replace(cloudTone,'tone=null')
        .replace(objects,(signature,name,world)=>{
            if(['free','obstacle','patch','shadow','plaza'].includes(name))return signature;
            return `function ${name}(...args){ return place(${name}Parts,args,${world?1:0}); }
            ${signature.replace(name+'(',name+'Parts(')}`;
        })
        .replace('s*rand(39,77),-2,rand(-71,24)','s*rand(50,77),-2,rand(-71,24)')
        .replace('rand(25,44),z=rand(-41,26)','rand(30,44),z=rand(-41,26)')
        .replace('s*rand(24,39),z=rand(-35,29)','s*rand(29.5,39),z=rand(-35,29)')
        .replace(importLine,`import * as THREE from '${import.meta.resolve('three')}';
        import { addSurroundings, extendX } from '${new URL('./entorno.mjs',import.meta.url).href}';
        export { worldBuilder, themes, layouts, windmill, cottage, sunflower };
        let stageDiscardGeometry = null, halfWidth = 24, anchor;
        function place(build,args,i) {
            if (!stageDiscardGeometry || anchor) return build(...args);
            anchor={x:args[i],z:args[i+1],panorama:build===boatParts || build===mushroomParts && args[6]};
            try { return build(...args); } finally { anchor=undefined; }
        }
        export function setStageFilter(fn, width=24) { stageDiscardGeometry = fn; halfWidth = width; }`)
        // Reuse the original architecture after the last gameplay placement.
        .replace(landscape,landscape+`
            stageDiscardGeometry=null;
            addSurroundings(w,key,{adobe,barn,bridge,container,cottage,crane,furnace,gate,
                lamp,marketStall,mushroom,pavilion,ruinPillar,ruinWall,sunflower,tower},halfWidth);`)
        // A panorama can span several materials, e.g. the bright spots on
        // a mushroom. Stretch those vertices together, once.
        .replace(panorama,panorama+' distanceBatch.panorama=true;')
        .replace(hook,`const horizon=stageDiscardGeometry && (this.panorama || anchor?.panorama || (!anchor && z < -45));
            if(!horizon && stageDiscardGeometry?.(g,this.matrix,this.group,anchor)) return;
            ${hook}`)
        .replace(vertex,'if(horizon)this.v.x=extendX(this.v.x,halfWidth); '+vertex);
    return import('data:text/javascript;base64,'+Buffer.from(modified).toString('base64'));
}
const prepared=await preparedBuilder();

function clearBuildings(plan,shift){
    const bounds=new T.Box3(),center=new T.Vector3(),size=new T.Vector3();
    return (geometry,matrix,group,anchor)=>{
        if(anchor){
            const {x,z}=anchor;
            if(Math.abs(x)>21.8 && Math.abs(z)<27){
                matrix.elements[12]+=Math.sign(x)*shift;
                return false;
            }
            if(Math.abs(z)>=24.5)return false;
            // Retain all parts of original cover whose collider survived.
            if(plan.retained.some(o=>o.x===x&&o.z===z))return false;
            return plan.clearRegions.some(r=>Math.abs(x-r.x)<r.w/2 && Math.abs(z-r.z)<r.d/2);
        }
        if(!geometry.boundingBox)geometry.computeBoundingBox();
        bounds.copy(geometry.boundingBox).applyMatrix4(matrix);
        bounds.translate(group.position);
        bounds.getCenter(center);bounds.getSize(size);
        // Move the original scenery beyond the new end fences. Keep
        // primitives intact (the street itself and road surfaces stay put).
        const strip=plan.id==='vulcao'||plan.id==='canais'||plan.id==='fazenda';
        if(Math.abs(center.x)>21.80 && Math.abs(center.z)<(strip?36:27) && size.x<28
            && (bounds.max.y>.12||strip && Math.abs(center.x)>=23.25) && bounds.min.y<18) {
            matrix.elements[12]+=Math.sign(center.x)*shift;
            return false;
        }
        // Large distant silhouettes and the original terrain stay intact.
        if(bounds.min.y>18||size.x>26||size.z>26)return false;
        const within=region=>Math.abs(center.x-region.x)<region.w/2+Math.min(.50,size.x*.19)
            && Math.abs(center.z-region.z)<region.d/2+Math.min(.50,size.z*.19);
        if(bounds.max.y<.135){
            // Roads and other flat artwork will be covered by the new floor,
            // but pre-painted building shadows are removed with the buildings.
            return bounds.max.y<.022&&geometry.attributes.position.count===72
                && plan.removed.some(within);
        }
        return plan.clearRegions.some(within);
    };
}

class Asset {
    constructor() {
        this.parts = [];
        this.meshes = [];
        this.payloads = [];
    }

    add(geometry, matrix, material, motion) {
        const positions = geometry.attributes.position;
        const normals = geometry.attributes.normal;
        const colors = geometry.attributes.color;
        const index = geometry.index;
        const normalMatrix = new T.Matrix3().getNormalMatrix(matrix);
        const position = new T.Vector3(), normal = new T.Vector3(), col = new T.Color();
        const vertices = [], indices = [], lookup = new Map();
        const srcColor = material.color ?? new T.Color(1,1,1);
        const lit = !material.isMeshBasicMaterial;
        // Color bytes against sRGB palette in order to preserve even dark saturated
        // colors. Rust converts to linear on load.
        for (let i = 0, count = index?.count ?? positions.count; i < count; i++) {
            const id = index?.getX(i) ?? i;
            position.fromBufferAttribute(positions, id).applyMatrix4(matrix);
            normal.fromBufferAttribute(normals,id).applyNormalMatrix(normalMatrix);
            if (colors) col.fromBufferAttribute(colors,id).multiply(srcColor);
            else col.copy(srcColor);
            const [r,g,b] = col.convertLinearToSRGB().toArray().map(v => Math.round(T.MathUtils.clamp(v,0,1)*255));
            const row = [
                ...vec(position).map(Math.fround),
                ...vec(normal).map(v=>Math.round(v*32767)), r,g,b
            ];
            const key = row.join(',');
            let dst = lookup.get(key);
            if (dst === undefined) {
                dst = vertices.length; lookup.set(key, dst); vertices.push(row);
            }
            indices.push(dst);
        }
        this.parts.push({vertices,indices,lit,motion});
    }

    pack({vertices,indices,lit,motion}) {
        const verts = Buffer.allocUnsafe(vertices.length*21);
        vertices.forEach((v,i)=>{
            const p = i*21;
            for(let k=0;k<3;k++) verts.writeFloatLE(v[k],p+k*4);
            for(let k=0;k<3;k++) verts.writeInt16LE(v[k+3],p+12+k*2);
            for(let k=0;k<3;k++) verts[p+18+k] = v[k+6];
        });
        const wide = vertices.length>65536;
        const inds = Buffer.allocUnsafe(indices.length*(wide?4:2));
        indices.forEach((v,i)=>wide?inds.writeUInt32LE(v,i*4):inds.writeUInt16LE(v,i*2));
        this.meshes.push({ vertices:vertices.length, indices:indices.length, wide, lit, ...motion });
        this.payloads.push(verts,inds);
    }

    write(id, metadata) {
        if(id!=='props')separateFaces(this.parts);
        for(const part of this.parts)this.pack(part);
        const header = Buffer.from(JSON.stringify({ ...metadata, meshes:this.meshes }));
        const length = Buffer.alloc(4);
        length.writeUInt32LE(header.length);
        const bytes = gzipSync(Buffer.concat([length,header,...this.payloads]), {level:7});
        writeFileSync(new URL(id+'.gz', destination),bytes);
        console.log(id, this.meshes.length, Math.round(bytes.length/1024)+' KiB');
    }
}

function decoration(asset,geometry,{position,color,scale=[1,1,1],origin=[0,0,0],rotation=[0,0,0],axis=[0,0,1],speed=0,amplitude=0,bob=0,phase=0,drift=[0,0,0],lit=true,casts=false}){
    const m = new T.Matrix4().compose(new T.Vector3(...position),new T.Quaternion().setFromEuler(new T.Euler(...rotation)),new T.Vector3(...scale));
    asset.add(geometry,m,lit?new T.MeshStandardMaterial({color}):new T.MeshBasicMaterial({color}),{origin,axis,speed,amplitude,bob,phase,drift,casts});
}

// The legacy builder batches even self-contained features such as tram cars
// and fabric panels. Recover those features by their authored world bounds,
// preserving their original vertices, normals and palette.
function animatedBatches(asset, mesh, matrix, id, motion, shift) {
    const g=mesh.geometry;
    if(g.index || !g.attributes.color || !motion.casts || motion.speed) return false;
    const parts=[];
    const select=(origin,half,options)=>parts.push({origin,half,options,indices:[]});
    if(id==='neve') {
        for(const [x,z] of [[-8,-34.3],[12,-40.4]])
            select([x,5.68,z],[1.04,1.50,.88],{origin:[x,7.10,z],axis:[0,0,1],speed:.79,amplitude:.08,phase:x});
    } else if(id==='deserto') {
        for(const [x,z] of [[-5,-9],[9,-3],[-12,-16],[-19,7],[16,8],[-4,16]])
            select([x,2.4,z+1.21],[1.38,.152,.04],{origin:[x,2.55,z+1.21],axis:[1,0,0],speed:2.3,amplitude:.17,phase:x});
    } else if(id==='fazenda') {
        const shades=['#6c8a41','#75934c','#8ca956','#e9b941','#765742'].map(hex=>new T.Color(hex));
        for(const side of [-1,1]) for(let z=-24;z<26;z+=5.1)
            select([side*(23.83+shift),.52,z],[1.65,.77,1.75],{origin:[side*(23.83+shift),0,z],axis:[0,0,1],speed:1.6,amplitude:.07,phase:z*.7,shades});
    } else return false;
    const p=g.attributes.position.array, c=g.attributes.color.array;
    const remaining=[];
    const close=(value,center,half)=>Math.abs(value-center)<=half+.001;
    for(let i=0;i<p.length;i+=9) {
        const part=parts.find(part=>{
            if(part.options.shades && !part.options.shades.some(s=>Math.abs(c[i]-s.r)+Math.abs(c[i+1]-s.g)+Math.abs(c[i+2]-s.b)<.0001)) return false;
            for(let j=0;j<9;j++)
                if(!close(p[i+j],part.origin[j%3],part.half[j%3])) return false;
            return true;
        });
        (part?.indices ?? remaining).push(i);
    }
    function extract(indices,origin=[0,0,0]) {
        const out=new T.BufferGeometry();
        for(const key of ['position','normal','color']) {
            const source=g.attributes[key].array, target=new Float32Array(indices.length*9);
            indices.forEach((i,j)=>{
                for(let k=0;k<9;k++) target[j*9+k]=source[i+k]-(key==='position'?origin[k%3]:0);
            });
            out.setAttribute(key,new T.BufferAttribute(target,3));
        }
        return out;
    }
    if(!parts.some(part=>part.indices.length)) return false;
    asset.add(extract(remaining),matrix,mesh.material,motion);
    for(const part of parts) {
        if(!part.indices.length) continue;
        const {shades,...options}=part.options;
        asset.add(extract(part.indices,options.origin),matrix,mesh.material,{...motion,...options});
    }
    return true;
}

function animateLandscape(asset, id, runtime) {
    const sphere = new T.SphereGeometry(1,9,5);
    const cube = new T.BoxGeometry();
    const ring = new T.RingGeometry(.86,1,20).rotateX(-Math.PI/2);
    const random = (i,k) => ((Math.sin(i*93.173+k*117.67)*43758.54)%1+1)%1;
    if (['porto','farol'].includes(id)) {
        // Surface glints pick up the rhythm of the distant ocean in both harbours.
        for(let i=0;i<22;i++)
            decoration(asset,cube,{position:[0,0,0],origin:[random(i,1)*116-58,-.94,-39-random(i,2)*45],scale:[1.2+3*random(i,3),.017,.11],color:'#c6e5df',lit:false,bob:.025,phase:i,drift:[1.2,0,.4],speed:.7});
    } else if(id==='ruinas') {
        for(let i=0;i<16;i++){
            const x=i%2===0?-19:19;
            decoration(asset,sphere,{position:[0,0,0],origin:[x-.8+random(i,2)*1.6,1.1+(i%6)*.89,-39.89],scale:[.035,.24,.045],color:'#e0f5e8',lit:false,bob:.75,phase:i*1.42,speed:2.8});
        }
    } else if(id==='vulcao') {
        for(let i=0;i<14;i++)
            decoration(asset,sphere,{position:[0,0,0],origin:[(i%2===0?1:-1)*(25+runtime.shift+random(i,2)),.14,random(i,3)*44-22],scale:[.08,.08,.08],color:'#ffdc8a',lit:false,bob:.19,phase:i*1.4,speed:2});
    } else if(id==='fungos') {
        for(let i=0;i<16;i++)
            decoration(asset,sphere,{position:[0,0,0],origin:[random(i,1)*52-26,1.2+random(i,2)*3.4,random(i,3)*52-26],scale:[.047,.075,.047],color:i%2?'#a2fff2':'#ffacef',lit:false,bob:.42,phase:i*1.4,drift:[.7,0,.4],speed:1.4});
    } else if(id==='canais') {
        for(let i=0;i<14;i++)
            decoration(asset,ring,{position:[0,0,0],origin:[(i%2===0?1:-1)*(25.5+runtime.shift+random(i,1)),.067,random(i,2)*43-21],scale:[.5+random(i,3),1,.5+random(i,3)],color:'#c6f0dd',lit:false,bob:.018,phase:i*.5,speed:1.8,drift:[.6,0,.4]});
    } else if(id==='neon') {
        for(let i=0;i<12;i++) {
            const z=-20+i*3.5;
            decoration(asset,cube,{position:[0,0,0],origin:[i%2?3.1:-3.1,.074,z],scale:[.09,.032,.53],color:i%2?'#8ff5ff':'#ea92ff',lit:false,phase:i*.8,drift:[0,0,.67],speed:2});
        }
    } else if(id==='outono') {
        // Lantern flames gently rise and fall inside the stone lamp doors.
        for(const [x,z] of [[-7,5],[7,9],[-12,-3],[14,1],[-7,-19],[15,-19]]) {
            if(!runtime.obstacles.some(o=>o.x===x&&o.z===z)) continue;
            decoration(asset,sphere,{position:[0,0,0],origin:[x,1.23,z+.37],scale:[.055,.075,.024],color:'#fff2ad',lit:false,bob:.025,phase:x,speed:4.1});
        }
    }
}

function exportMap(id) {
    const original=buildWorld(new T.Scene(),id);
    const plan=planner(id,original);
    connectTrails(plan);
    plan.canPlant=plantingArea(plan,original.paving);
    const scene = new T.Scene();
    // Leave room for overhanging foliage, and keep the old canal and
    // lava banks close to the new fence. Ripples, sparks and plants follow.
    const shift=plan.half[0]-(id==='vulcao'||id==='canais'?22:id==='vila'?19:20.5);
    // Large districts use the theme's sky and daylight, with their own terrain.
    if (!long) prepared.setStageFilter(clearBuildings(plan,shift),plan.half[0]);
    const runtime = long ? buildWorld(scene,id) : prepared.buildWorld(scene,id,plan.canPlant);
    prepared.setStageFilter(null);
    scene.updateMatrixWorld(true);
    const skies = scene.children.find(mesh=>mesh.material?.isShaderMaterial).material.uniforms;
    const hemi = scene.children.find(mesh=>mesh.isHemisphereLight);
    const sun = scene.children.find(mesh=>mesh.isDirectionalLight);
    const lights = long ? [] : scene.children.filter(light=>light.isPointLight).map(light=>({position:vec(light.position),color:lightColor(light),range:light.distance}));
    const asset = new Asset();
    const start = new Map();
    if (!long) scene.traverse(node=>{
        if(node.isMesh && !node.material.isShaderMaterial) start.set(node, node.matrixWorld.clone());
    });
    runtime.update(1,1);
    scene.updateMatrixWorld(true);
    for (const [mesh,matrix] of start){
        // Guardiões builds its own routes. Omit the original street as a
        // unit, including raised curbs that would otherwise cross the pond.
        if(plan.garden && mesh.userData.road)continue;
        const motion = { casts: mesh.castShadow };
        if(mesh.userData.soil)motion.soil=mesh.userData.soil;
        if(!matrix.equals(mesh.matrixWorld)){
            const origin = new T.Vector3(), q = new T.Quaternion(), scale = new T.Vector3();
            const p1 = new T.Vector3(), q1 = new T.Quaternion(), s1 = new T.Vector3();
            matrix.decompose(origin,q,scale);
            mesh.matrixWorld.decompose(p1,q1,s1);
            const dq = q1.multiply(q.invert());
            const rad = Math.acos(T.MathUtils.clamp(dq.w,-1,1));
            const axis = new T.Vector3(dq.x,dq.y,dq.z).normalize();
            motion.origin = vec(origin);
            motion.axis = vec(axis);
            motion.speed = rad*2;
            matrix.setPosition(0,0,0);
        }
        if(!animatedBatches(asset,mesh,matrix,id,motion,shift)) asset.add(mesh.geometry,matrix,mesh.material,motion);
    }
    const retained={...runtime,shift,obstacles:plan.retained,excluded:plan.clearRegions,garden:plan.garden,canPlant:plan.canPlant};
    if(long){
        drawDistrict(asset,plan,decoration);
        drawTerraces(asset,plan);
    }else{
        animateLandscape(asset,id,retained);
        addDetails(asset,id,retained);
    }
    if(plan.garden)drawHeights(asset,plan);
    lights.push(...buildTacticalMeshes(asset,plan));
    drawBoundary(asset,plan);
    asset.write(long?'arena-longa-'+id:team?'arena-'+id:garden?'defesa-'+id:id,{
        sky:{
            zenith:vec(skies.zenith.value),horizon:vec(skies.horizon.value),
            solar:vec(skies.solar.value),sun_dir:vec(skies.sunDirection.value),
            glow:skies.glow.value,fog:vec(scene.fog.color),
            fog_near:scene.fog.near,fog_far:scene.fog.far,
            hemisphere:lightColor(hemi),ground:vec(hemi.groundColor.clone().multiplyScalar(hemi.intensity)),
            sun_color:lightColor(sun)
        },
        lights
    });
    return exportLayout(plan);
}

const args=process.argv.slice(2), layoutOnly=args.includes('--layout-only');
const garden=args.includes('--garden'), team=args.includes('--team');
const long=args.includes('--long');
if(Number(long)+Number(team)+Number(garden)>1)throw Error('Escolha somente uma variante');
const planner=long?planLong:team?planTeam:garden?planGarden:planTactics;
const selected=args.filter(a=>!a.startsWith('--'));
const propsOnly=args.includes('--props-only');
const roomOnly=args.includes('--lobby');
const maps=propsOnly||roomOnly?[]:selected.length?selected:long?longIds:garden?gardenIds:MAPS.map(map=>map.id);
const layoutFile=new URL(long?'./layout-escolta.json':team?'./layout-equipes.json':garden?'./layout-defesa.json':'./layout.json',import.meta.url);
let layouts={};
if(selected.length){
    try{layouts=JSON.parse(readFileSync(layoutFile,'utf8'));}catch{}
}
for(const id of maps) {
    if(!MAPS.some(map=>map.id===id))throw new Error('Mapa desconhecido: '+id);
    layouts[id]=layoutOnly?exportLayout(planner(id,buildWorld(new T.Scene(),id))):exportMap(id);
}
if(!propsOnly&&!roomOnly)writeFileSync(layoutFile,JSON.stringify(layouts,null,2)+'\n');
if(roomOnly||(!args.length))buildClearing(prepared, new Asset());

function exportProps(){
    const asset = new Asset(), matrix = new T.Matrix4();
    const lit = new T.MeshStandardMaterial(), unlit = new T.MeshBasicMaterial();
    for(const [geom,mat] of [
        [new T.SphereGeometry(1,12,8),lit],
        [new T.BoxGeometry(),lit],
        [new T.CylinderGeometry(1,1,1,18),lit],
        [new T.SphereGeometry(1,10,7),unlit],
        [new T.BoxGeometry(),unlit],
        [new T.IcosahedronGeometry(1,0),unlit],
        [new T.CircleGeometry(1,40).rotateX(-Math.PI/2),unlit],
        [new T.RingGeometry(.955,1,54).rotateX(-Math.PI/2),unlit],
        [new T.CylinderGeometry(1,1,1,7),unlit],
        [new T.SphereGeometry(1,10,6),unlit],
        [new T.SphereGeometry(1,10,6),lit],
        [new T.TorusGeometry(1,.10,8,32).rotateX(Math.PI/2),lit],
        [new T.ConeGeometry(1,1,12),lit],
    ]) asset.add(geom,matrix,mat,{});
    // The forearm holds the fuse along +Z. Projectiles use +Y for up.
    matrix.makeRotationX(-Math.PI/2);
    for (const part of kegModel().children) {
        asset.add(part.geometry,matrix,part.material.emissive.getHex() ? unlit : lit,{});
    }
    // A curved tongue of fire. Start at the white-hot root, taper
    // through amber to a red tip. +Y follows the clipped ray.
    const profile = [[0,-.5],[.74,-.42],[1,-.23],[.94,-.08],
        [.64,.09],[.37,.23],[.22,.35],[0,.5]];
    const flame = new T.LatheGeometry(profile.map(([r,y])=>new T.Vector2(r,y)),9);
    const p = flame.attributes.position, tint = [];
    const root = new T.Color('#fff2a0'), body = new T.Color('#ff902b'), tip = new T.Color('#ff3910');
    for(let i=0;i<p.count;i++){
        const t = p.getY(i)+.5;
        const curve = Math.sin(Math.PI*t)*Math.sin(2*Math.PI*t)*.44;
        p.setX(i,p.getX(i)+curve);
        const color = t<.52 ? root.clone().lerp(body,t/.52) : body.clone().lerp(tip,(t-.52)/.48);
        tint.push(color.r,color.g,color.b);
    }
    flame.setAttribute('color',new T.Float32BufferAttribute(tint,3));
    flame.computeVertexNormals();
    asset.add(flame,matrix.identity(),unlit,{});
    asset.write('props',{});
}
if(!roomOnly&&!layoutOnly&&!garden&&!team&&!long)exportProps();
