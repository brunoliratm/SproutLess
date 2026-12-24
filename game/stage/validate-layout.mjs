// Focused, deterministic check of the native tactical layouts. Mirrors the
// visibility graph used by broto_sim, with larger boss-clearance as well as
// the escort radius. Runs against the planned geometry or the exported JSON.
import * as T from 'three';
import {buildWorld,MAPS} from '../../src/world.js';
import {planTactics,exportLayout} from './tactics.mjs';
import {readFileSync} from 'node:fs';

const assert=(cond,msg)=>{if(!cond)throw new Error(msg);};
let half;
const point=(x,z)=>[x,z];
const free=(boxes,p,r)=>Math.abs(p[0])<=half[0]-r && Math.abs(p[1])<=half[1]-r && !boxes.some(o=>Math.abs(o.x-p[0])<o.w/2+r-1e-6&&Math.abs(o.z-p[1])<o.d/2+r-1e-6);

function clear(boxes,a,b,r){
    const dx=b[0]-a[0],dz=b[1]-a[1];
    for(const o of boxes){
        let lo=0,hi=1;
        for(const [start,direction,center,extent] of [[a[0],dx,o.x,o.w/2+r],[a[1],dz,o.z,o.d/2+r]]){
            if(Math.abs(direction)<1e-8){
                if(Math.abs(start-center)>extent){lo=2;break;}
            }else{
                const p=(center-extent-start)/direction,q=(center+extent-start)/direction;
                lo=Math.max(lo,Math.min(p,q));hi=Math.min(hi,Math.max(p,q));
            }
        }
        if(lo<=hi)return false;
    }
    return true;
}

function visibilityGraph(boxes,r){
    const nodes=[];
    for(const o of boxes)for(const a of [-1,1])for(const b of [-1,1]){
        const p=point(o.x+a*(o.w/2+r+.08),o.z+b*(o.d/2+r+.08));
        if(free(boxes,p,r))nodes.push(p);
    }
    const visited=new Uint8Array(nodes.length),queue=[];
    for(let i=0;i<nodes.length;i++){
        if(clear(boxes,[0,0],nodes[i],r-.012)){
            visited[i]=1;queue.push(i);
        }
    }
    for(let k=0;k<queue.length;k++){
        const i=queue[k];
        for(let j=0;j<nodes.length;j++)if(!visited[j]&&clear(boxes,nodes[i],nodes[j],r-.012)){
            visited[j]=1;queue.push(j);
        }
    }
    return {reachable:p=>clear(boxes,[0,0],p,r-.012)||queue.some(i=>clear(boxes,nodes[i],p,r-.012)),nodes};
}

const load=process.argv.includes('--exported')?JSON.parse(readFileSync(new URL('./layout.json',import.meta.url),'utf8')):null;
for(const m of MAPS){
    const old=buildWorld(new T.Scene(),m.id);
    const plan=planTactics(m.id,old), layout=load?.[m.id]??exportLayout(plan);
    const boxes=layout.obstacles;
    half=layout.half;
    if(load)assert(JSON.stringify(layout)===JSON.stringify(exportLayout(plan)),m.id+' exported layout is stale');
    assert(plan.rooms.every(room=>room.furniture.length>=2&&room.furniture.some(o=>o.h>=1.9)),
        m.id+' needs at least two cover clusters and one tall silhouette per room');
    assert(plan.covers.length>=8,m.id+' has too little cover in the streets');
    const coreDistance=Math.min(...boxes.map(o=>Math.hypot(Math.max(0,Math.abs(o.x)-o.w/2),Math.max(0,Math.abs(o.z)-o.d/2))));
    assert(coreDistance>=2.95,m.id+' harvest core surround is too narrow');
    const axialCover=Math.min(30,...boxes.filter(o=>o.h>=1.6&&Math.abs(o.x)<o.w/2&&o.z+o.d/2<6.1)
        .map(o=>6.1-(o.z+o.d/2)));
    assert(axialCover<22,m.id+' retains an uninterrupted frontal sightline');
    for(let i=0;i<layout.rooms.length;i++)for(let j=i+1;j<layout.rooms.length;j++){
        const a=layout.rooms[i],b=layout.rooms[j];
        assert(Math.abs(a.x-b.x)>=(a.w+b.w)/2-.025||Math.abs(a.z-b.z)>=(a.d+b.d)/2-.025,
            m.id+' overlapping building interiors '+a.name+' / '+b.name);
    }
    // The game now relocates training targets; the streets can bend around
    // actual cover as long as the origin and initial spawn remain clear.
    for(const p of [[0,6.1],[0,-10],[0,-20]])assert(free(boxes,p,1.05),m.id+' spawn blocked '+p);
    assert(layout.pickups.length===old.pickups.length+2,m.id+' missing pickup');
    for(const side of [-1,1]) {
        assert(plan.covers.filter(o=>o.x*side>23).length>=4,m.id+' flanco sem abrigo');
        assert(layout.spawns.filter(p=>p[0]*side>23).length>=2,m.id+' flanco sem acessos');
        assert(layout.pickups.some(p=>p[0]*side>23),m.id+' flanco sem kit');
    }
    for(const p of layout.zones)assert(boxes.every(o=>Math.hypot(Math.max(0,Math.abs(o.x-p[0])-o.w*.5),
        Math.max(0,Math.abs(o.z-p[1])-o.d*.5))>=2.95),m.id+' ponto obstruído '+p);
    const safe=[...layout.zones,...layout.pickups,...layout.spawns,[0,0],[0,6.11],[0,-10],[0,-20]];
    for(const r of [.86,1.05]){
        const graph=visibilityGraph(boxes,r);
        for(const p of safe){
            assert(free(boxes,p,r),m.id+' critical '+p+' blocked r='+r);
            assert(graph.reachable(p),m.id+' critical '+p+' disconnected r='+r);
        }
        for(const room of layout.rooms){
            assert(room.entries.length>=2,m.id+' '+room.name+' single escape');
            for(const p of room.entries){
                assert(free(boxes,p,r),m.id+' '+room.name+' doorway '+p+' blocked r='+r);
                assert(graph.reachable(p),m.id+' '+room.name+' doorway '+p+' disconnected r='+r);
                const nx=Math.abs(p[0]-room.x)>room.w/2-.025?Math.sign(p[0]-room.x):0;
                const nz=nx===0?Math.sign(p[1]-room.z):0;
                const approach=1.5;
                const outside=[p[0]+nx*approach,p[1]+nz*approach];
                const inside=[p[0]-nx*approach,p[1]-nz*approach];
                assert(free(boxes,outside,r)&&free(boxes,inside,r)&&clear(boxes,outside,inside,r-.012),
                    m.id+' '+room.name+' doorway '+p+' has obstructed approach r='+r);
            }
            const floor=[];
            for(let x=room.x-room.w/2+r+.25;x<room.x+room.w/2-r-.25;x+=.65)
                for(let z=room.z-room.d/2+r+.25;z<room.z+room.d/2-r-.25;z+=.65)if(free(boxes,[x,z],r))floor.push([x,z]);
            assert(floor.length>40,m.id+' '+room.name+' lacks combat space');
            const reachable=floor.filter(p=>graph.reachable(p)).length;
            assert(reachable/floor.length>.94,m.id+' '+room.name+' isolated interior '+reachable+'/'+floor.length+' r='+r);
        }
    }
    const area=layout.rooms.reduce((sum,r)=>sum+r.w*r.d,0);
    console.log(m.id.padEnd(9),layoutsSummary(layout), 'room footprints',Math.round(area/(half[0]*half[1]*4)*100)+'%', 'boss/cart OK',
        plan.rooms.reduce((n,r)=>n+r.furniture.length,0)+' indoor cover groups',plan.covers.length+' outside',
        'axial LOS '+axialCover.toFixed(1)+'m');
}
function layoutsSummary(layout){
    return layout.rooms.length+' rooms, '+layout.rooms.reduce((n,r)=>n+r.entries.length,0)+' entries, '+layout.obstacles.length+' obstacles';
}
