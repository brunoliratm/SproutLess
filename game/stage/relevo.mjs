// Elevated positions in the compact Guardiões gardens. Terrain and architecture
// are authored from the same boxes used by movement, navigation and gunfire.
import { Kit, face, pictogram } from './details.mjs';

const themes={
    vila:{names:['Varanda do pomar','Colina do jardim'],deck:[5.0,4.3,1.92],bank:[3.3,5.1,1.76,.72,.60],
        wall:'#a78e70',cap:'#d6bb91',trim:'#8a6251',accent:'#8caa64',soil:['#b39b75','#9a8967','#9e9169'],turf:['#80965b','#a2b576','#b9c18a'],surface:'tiles',mark:'leaf'},
    neve:{names:['Mirante dos esquiadores','Duna de neve'],deck:[5.3,4.0,2.08],bank:[3.0,5.4,1.76,.66,.68],
        wall:'#887b71',cap:'#dde9ee',trim:'#6e8793',accent:'#c0d6e1',soil:['#849ba9','#a5bcc9','#bbd0da'],turf:['#dceaf1','#eff6f8','#c8dce6'],surface:'boards',mark:'mountain'},
    neon:{names:['Plataforma de vigia','Talude do parque urbano'],deck:[5.6,3.8,2.16],bank:[3.6,4.4,1.54,.58,.78],
        wall:'#4e586e',cap:'#78879c',trim:'#303d55',accent:'#8ad7cf',soil:['#4e5b70','#63748a','#657575'],turf:['#6c8f83','#87a895','#91b0af'],surface:'metal',mark:'bolt'},
    farol:{names:['Mirante da enseada','Promontório da costa'],deck:[5.5,4.0,2.12],bank:[3.2,5.0,1.98,.66,.72],
        wall:'#9e9b84',cap:'#b8b2a0',trim:'#6e888a',accent:'#c8a77e',soil:['#8a9088','#a8aa92','#7e8d82'],turf:['#8ca16e','#a8b18a','#b7b593'],surface:'boards',mark:'anchor'},
    ruinas:{names:['Tribuna do santuário','Terraço das pedras antigas'],deck:[4.7,4.7,1.98],bank:[3.2,5.4,1.87,.70,.64],
        wall:'#8c907a',cap:'#b4b39c',trim:'#667f68',accent:'#d1bb83',soil:['#828974','#a2a58e','#6c806c'],turf:['#7a9568','#9bac81','#b2b59b'],surface:'tiles',mark:'sun'},
    fungos:{names:['Sacada micelial','Colina dos esporos'],deck:[5.1,4.1,2.00],bank:[3.4,5.2,1.76,.76,.60],
        wall:'#776b88',cap:'#a495b2',trim:'#544e70',accent:'#bbd6c8',soil:['#6d6585','#817795','#9688a3'],turf:['#9587ab','#b5a5c4','#9aacc0'],surface:'tiles',mark:'leaf'},
};

const box=(x,z,w,d,h,base=0)=>({x,z,w,d,h,base});
const overlaps=(a,b,margin=0)=>Math.abs(a.x-b.x)<(a.w+b.w)/2+margin
    && Math.abs(a.z-b.z)<(a.d+b.d)/2+margin;
const near=(o,[x,z],margin)=>Math.abs(o.x-x)<o.w/2+margin&&Math.abs(o.z-z)<o.d/2+margin;
const distance=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
const midpoint=o=>[o.x,o.z];
const floorBox=(p,alongX,u,v,length,span,h,base=0)=>box(
    p[0]+(alongX?u:v),p[1]+(alongX?v:u),alongX?length:span,alongX?span:length,h,base);

function bounds(boxes) {
    const left=Math.min(...boxes.map(o=>o.x-o.w/2)),right=Math.max(...boxes.map(o=>o.x+o.w/2));
    const top=Math.min(...boxes.map(o=>o.z-o.d/2)),bottom=Math.max(...boxes.map(o=>o.z+o.d/2));
    return box((left+right)/2,(top+bottom)/2,right-left,bottom-top,Math.max(...boxes.map(o=>o.h)));
}

function access(o,alongX,sign) {
    const end=(alongX?o.w:o.d)/2+1.15;
    return [o.x+(alongX?sign*end:0),o.z+(alongX?0:sign*end)];
}

function terrace(p,alongX,sign,length,span,height,stairWidth,tread,attached) {
    const levels=Math.ceil(height/.23),rise=height/levels;
    const deck=floorBox(p,alongX,0,0,length,span,height);
    const steps=Array.from({length:levels-1},(_,i)=>floorBox(p,alongX,
        sign*(length/2+(i+.5)*tread),0,tread,stairWidth,height-(i+1)*rise));
    const boxes=[deck,...steps];
    return {deck,steps,boxes,bounds:bounds(boxes),accesses:[access(steps.at(-1),alongX,sign)],
        alongX,sign,attached:attached?.name??null};
}

function bank(p,alongX,crestLength,span,height,leftTread,rightTread) {
    const levels=Math.ceil(height/.23),rise=height/levels;
    const crest=floorBox(p,alongX,0,0,crestLength,span,height);
    const slopes=[];
    for(const [sign,tread] of [[-1,leftTread],[1,rightTread]]){
        const side=[];
        for(let i=1;i<levels;i++){
            const progress=i/(levels-1),offset=sign*.36*Math.sin(progress*1.7);
            // The shoulders broaden gradually, while retaining a continuous
            // flat-tread ascent in the centre and an open landing at each end.
            const width=span*(1-.31*progress**1.85);
            side.push(floorBox(p,alongX,sign*(crestLength/2+(i-.5)*tread),offset,tread,width,height-i*rise));
        }
        slopes.push(side);
    }
    const boxes=[...slopes[0].slice().reverse(),crest,...slopes[1]];
    return {crest,boxes,bounds:bounds(boxes),accesses:[access(boxes[0],alongX,-1),access(boxes.at(-1),alongX,1)],alongX};
}

function fits(plan,feature,clearOfLane,attached=null) {
    const occupied=[...plan.critical,...plan.approaches,...plan.heights.terraces.flatMap(t=>t.accesses)];
    const footprint=feature.bounds;
    if(Math.abs(footprint.x)+footprint.w/2>30.7||Math.abs(footprint.z)+footprint.d/2>22.7)return false;
    for(const o of feature.boxes){
        if(!clearOfLane(o)||occupied.some(p=>near(o,p,1.2)))return false;
        if(plan.rooms.some(r=>overlaps(r,o,r===attached ? .54 : 1.25)))return false;
        if(plan.obstacles.some(b=>overlaps(o,b,attached&&overlaps(attached,b,.32) ? .18 : 1.15)))return false;
        if(plan.ceilings.some(b=>o.h+1.95>(b.base??0)&&o.h<b.h&&overlaps(o,b,.34)))return false;
    }
    // Room entrances and the street must remain reachable at the foot of
    // the stairs. The landing is reserved but has no new physical obstacle.
    for(const [x,z] of feature.accesses){
        const landing=box(x,z,1.8,1.8,.1);
        if(Math.abs(x)>30.6||Math.abs(z)>22.6||!clearOfLane(landing)
            ||plan.rooms.some(r=>overlaps(r,landing,.15))
            ||plan.obstacles.some(o=>overlaps(o,landing,.25))
            ||occupied.some(p=>near(landing,p,.3)))return false;
    }
    return true;
}

function laneDistance(plan,p) {
    let nearest=Infinity;
    for(const route of plan.garden.lanes??plan.garden.gates.map(g=>[g,plan.garden.core])){
        for(let i=1;i<route.length;i++){
            const [x,z]=route[i-1],dx=route[i][0]-x,dz=route[i][1]-z;
            const length=dx*dx+dz*dz;
            if(length===0)continue;
            const t=Math.max(0,Math.min(1,((p[0]-x)*dx+(p[1]-z)*dz)/length));
            nearest=Math.min(nearest,Math.hypot(p[0]-x-t*dx,p[1]-z-t*dz));
        }
    }
    return nearest;
}

function hidden(plan,from,to,height) {
    const dx=to[0]-from[0],dz=to[1]-from[1];
    return [...plan.obstacles,...plan.ceilings].some(o=>{
        let lo=0,hi=1;
        for(const [value,delta,center,span] of [[from[0],dx,o.x,o.w],[from[1],dz,o.z,o.d]]){
            if(Math.abs(delta)<1e-7){if(Math.abs(value-center)>span/2)return false;}
            else{
                const a=(center-span/2-value)/delta,b=(center+span/2-value)/delta;
                lo=Math.max(lo,Math.min(a,b));hi=Math.min(hi,Math.max(a,b));
                if(lo>hi)return false;
            }
        }
        const upper=height+(1.3-height)*lo,lower=height+(1.3-height)*hi;
        return o.h>Math.min(upper,lower)&&(o.base??0)<Math.max(upper,lower);
    });
}

function overlookScore(plan,surface) {
    const p=midpoint(surface),core=plan.garden.core;
    const gateTargets=plan.garden.gates.map(g=>[g[0]*.37+core[0]*.63,g[1]*.37+core[1]*.63]);
    const targets=[core,...gateTargets];
    const seen=targets.map(t=>!hidden(plan,p,t,surface.h+1.65));
    return (seen[0]?8:0)+seen.filter(Boolean).length*3
        -Math.abs(laneDistance(plan,p)-6)*.7-Math.abs(distance(p,core)-20)*.28;
}

function bestTerrace(plan,palette,clearOfLane) {
    const [length,span,height]=palette.deck;
    let best=null,score=-Infinity;
    function consider(candidate,room,bonus){
        if(!fits(plan,candidate,clearOfLane,room))return;
        const value=overlookScore(plan,candidate.deck)+bonus;
        if(value>score){best=candidate;score=value;}
    }
    // Prefer a landing along a closed facade, with the stairs running
    // parallel to the building rather than entering the doorway of a shop.
    for(const room of plan.rooms)for(const alongX of [true,false])for(const side of [-1,1]){
        const door=room.entries?.some(([x,z])=>Math.abs((alongX?z-room.z:x-room.x)-side*(alongX?room.d:room.w)/2)<.4);
        const extent=alongX?room.w:room.d,depth=alongX?room.d:room.w;
        for(const scale of [1,.87,.74])for(const gap of [.57,1.65,2.8]){
            const size=span*scale,offset=side*(depth/2+gap+size/2);
            for(const shift of [0,-.23*extent,.23*extent,-.43*extent,.43*extent]){
                const p=[room.x+(alongX?shift:offset),room.z+(alongX?offset:shift)];
                for(const sign of [-1,1])consider(terrace(p,alongX,sign,length*scale,size,height*scale,
                    Math.min(size-.26,2.66),.65,room),room,9+(door?0:5)-gap*.65+scale*2);
            }
        }
    }
    if(best)return best;
    // Some blocks have occupied facades on all four sides. A smaller
    // standalone lookout on the shoulders of the approaches still gives
    // the defender a high position without narrowing a doorway.
    for(const scale of [.96,.82,.72,.63]){
        for(let x=-28;x<=28;x+=1.65)for(let z=-20;z<=20;z+=1.65){
            for(const alongX of [true,false])for(const sign of [-1,1]){
                const size=span*scale;
                consider(terrace([x,z],alongX,sign,length*scale,size,height*scale,
                    Math.min(size-.16,2.48),.61,null),null,scale*3);
            }
        }
        if(best)return best;
    }
    return null;
}

function bestBank(plan,palette,clearOfLane) {
    const [length,span,height,left,right]=palette.bank;
    let best=null,score=-Infinity;
    for(const scale of [1,.88,.76,.66]){
        for(let x=-27;x<=27;x+=1.45)for(let z=-20;z<=20;z+=1.45)for(const alongX of [true,false]){
            const candidate=bank([x,z],alongX,length*scale,span*scale,height*scale,left,right);
            if(!fits(plan,candidate,clearOfLane))continue;
            const separation=Math.min(23,...plan.heights.terraces.map(t=>distance([x,z],midpoint(t.deck))));
            const value=overlookScore(plan,candidate.crest)+separation*.2;
            if(value>score){best=candidate;score=value;}
        }
        if(best)return best;
    }
    return null;
}

function parapets(plan,t) {
    const {deck,alongX}=t,p=midpoint(deck);
    const length=alongX?deck.w:deck.d,span=alongX?deck.d:deck.w;
    const toward=(alongX?plan.garden.core[1]-p[1]:plan.garden.core[0]-p[0])>0?1:-1;
    // One low firing position and a taller shoulder for reloading. Both
    // leave the centre and the stair entrance free of obstructions.
    return [floorBox(p,alongX,0,toward*(span/2-.25),length*.78,.42,deck.h+.82,deck.h),
        floorBox(p,alongX,-t.sign*length*.24,-toward*(span/2-.24),length*.43,.44,deck.h+1.42,deck.h)];
}

function add(plan,feature) {
    for(const o of feature.boxes){
        plan.walkable.push(plan.obstacles.length);
        plan.obstacles.push(o);
    }
    plan.obstacles.push(...(feature.parapets??[]));
    const o=feature.bounds;
    plan.clearRegions.push({...o,w:o.w+.8,d:o.d+.8,h:Math.max(o.h+1.6,3)});
    for(const [x,z] of feature.accesses){
        plan.clearRegions.push(box(x,z,2.6,2.6,2));
    }
}

export function placeHeights(plan,clearOfLane) {
    plan.heights={terraces:[],banks:[]};
    const palette=themes[plan.id];
    if(!palette)return;
    const t=bestTerrace(plan,palette,clearOfLane);
    if(!t)throw Error(plan.id+' mirante dos Guardiões sem posição livre');
    t.name=palette.names[0];
    t.parapets=parapets(plan,t);
    add(plan,t);
    plan.heights.terraces.push(t);
    const b=bestBank(plan,palette,clearOfLane);
    if(!b)throw Error(plan.id+' relevo dos Guardiões sem dois acessos livres');
    b.name=palette.names[1];
    add(plan,b);
    plan.heights.banks.push(b);
}

// Finish a solid box in multiple materials without moving any exposed
// walkable face away from its collision height.
function solid(k,o,tone,cap,thickness=.065) {
    const base=o.base??0,h=o.h-base,top=Math.min(h*.4,thickness);
    k.box([o.x,base+(h-top)/2,o.z],[o.w,h-top,o.d],tone);
    k.box([o.x,o.h-top/2,o.z],[o.w,top,o.d],cap);
}

function walls(o,k,draw) {
    for(const alongX of [true,false])for(const sign of [-1,1]){
        const x=o.x+(alongX?0:sign*(o.w/2+.005)),z=o.z+(alongX?sign*(o.d/2+.005):0);
        const f=face(k,x,z,alongX?(sign>0?0:Math.PI):sign*Math.PI/2);
        draw(f,alongX?o.w:o.d);
    }
}

function terraceLook(k,t,p) {
    for(const o of t.boxes){
        const deck=o===t.deck;
        solid(k,o,p.wall,p.cap,deck?.11:.065);
        if(deck){
            // Wood decking, ceramic pavers and sheet metal differ by their
            // actual division and detail rather than a single recolour.
            const nx=Math.ceil(o.w/(p.surface==='boards'?.44:1.05));
            const nz=Math.ceil(o.d/(p.surface==='boards'?1.95:1.05));
            for(let u=0;u<nx;u++)for(let v=0;v<nz;v++){
                const x=o.x+((u+.5)/nx-.5)*o.w,z=o.z+((v+.5)/nz-.5)*o.d;
                k.ground(x,z,o.w/nx-.025,o.d/nz-.025,(u*2+v)%7?p.cap:p.accent,0,o.h+.003);
                if(p.surface==='metal')for(const sign of [-1,1])k.disc(x+sign*(o.w/nx*.5-.073),z,.023,.023,p.trim,o.h+.006);
            }
            walls(o,k,(f,length)=>{
                f.box(0,.20,.004,length-.035,.17,.014,p.trim);
                f.box(0,o.h-.17,.004,length-.035,.13,.014,p.trim);
                const n=Math.max(2,Math.floor(length/1.47));
                for(let i=1;i<n;i++)f.box((i/n-.5)*length,o.h*.50,.003,.083,o.h*.64,.012,p.trim);
            });
            k.disc(o.x,o.z,.55,.55,p.trim,o.h+.006);
            k.disc(o.x,o.z,.45,.45,p.accent,o.h+.009);
        }else{
            const horizontal=t.alongX;
            k.ground(o.x+(horizontal?t.sign*(o.w/2-.075):0),o.z+(horizontal?0:t.sign*(o.d/2-.075)),
                horizontal?.09:o.w*.94,horizontal?o.d*.94:.09,p.trim,0,o.h+.004);
        }
    }
    for(const o of t.parapets){
        solid(k,o,p.wall,p.trim,.10);
        walls(o,k,(f,length)=>{
            f.box(0,o.base+.17,.003,length-.025,.16,.012,p.cap);
            f.box(0,o.h-.17,.003,length-.025,.045,.012,p.accent);
            if(o.h-o.base>1.1&&length>1.2)pictogram(f,0,(o.base+o.h)*.5,.26,.018,p.mark,p.accent,p.trim);
        });
    }
}

function bankLook(k,b,p) {
    for(const [i,o] of b.boxes.entries()){
        const soil=p.soil[i%p.soil.length],cap=p.turf[i%p.turf.length];
        solid(k,o,soil,cap,.14);
        // Low stepped contours form the silhouette. Layered faces suggest
        // packed snow, exposed cliff, moss or mycelium within those bounds.
        walls(o,k,(f,length)=>{
            if(o.h>.42)for(let band=.21,j=0;band<o.h-.17;band+=.31,j++){
                const count=Math.max(1,Math.floor(length/.8));
                for(let c=0;c<count;c++){
                    const size=length/count*.78;
                    f.box((c+.5-count*.5)*length/count,band,.002,size,.045+(c%3)*.025,.008,p.soil[(i+j+c+1)%3]);
                }
            }
        });
        const len=b.alongX?o.w:o.d,span=b.alongX?o.d:o.w;
        const patchCount=Math.max(1,Math.floor(len/.8));
        for(let j=0;j<patchCount;j++){
            const u=((j+.5)/patchCount-.5)*len;
            for(const side of [-1,1]){
                const v=side*(span*.27+k.rand(-.08,.08));
                const x=o.x+(b.alongX?u:v),z=o.z+(b.alongX?v:u);
                const r=Math.min(len/patchCount*.38,.42);
                k.disc(x,z,b.alongX?r:.35,b.alongX?.35:r,p.turf[(i+j+(side>0?1:2))%3],o.h+.003);
            }
        }
    }
}

export function drawHeights(asset,plan) {
    if(!plan.heights?.terraces.length)return;
    const k=new Kit(1703+plan.id.length),p=themes[plan.id];
    for(const terrace of plan.heights.terraces)terraceLook(k,terrace,p);
    for(const bank of plan.heights.banks)bankLook(k,bank,p);
    k.flush(asset);
}
