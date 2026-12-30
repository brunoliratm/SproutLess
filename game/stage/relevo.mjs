// Elevated positions in the compact Guardiões gardens. Terrain and architecture
// are authored from the same boxes used by movement, navigation and gunfire.
import { Kit, face, pictogram, miniFlower } from './details.mjs';
import * as T from 'three';
import { approaches, crossing, fixture } from './passagens.mjs';
import { waterCourse } from './riachos.mjs';
import { rounded } from './escolta.mjs';
import { pathDistance, tufo, malhaOrganica } from './folhagem.mjs';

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
    const lanes=plan.garden.lanes??plan.garden.gates.map(g=>[g,plan.garden.core]);
    return Math.min(...lanes.map(route=>pathDistance(route,...p)));
}

// Shared by sight lines and the clear width of a walking trail. The
// interval is the portion of the segment inside the expanded footprint.
function crossingRange(o,from,to,radius=0) {
    let lo=0,hi=1;
    for(const [i,center,extent] of [[0,o.x,o.w/2+radius],[1,o.z,o.d/2+radius]]){
        const value=from[i],delta=to[i]-value;
        if(Math.abs(delta)<1e-7){
            if(Math.abs(value-center)>extent)return null;
        }else{
            const a=(center-extent-value)/delta,b=(center+extent-value)/delta;
            lo=Math.max(lo,Math.min(a,b));hi=Math.min(hi,Math.max(a,b));
            if(lo>hi)return null;
        }
    }
    return [lo,hi];
}

function hidden(plan,from,to,height) {
    return [...plan.obstacles,...plan.ceilings].some(o=>{
        const interval=crossingRange(o,from,to);
        if(!interval)return false;
        const [lo,hi]=interval;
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

// The hill is a through-route with a firing position on the side facing
// the objective. Keep its entire centre free for passing and retreating.
export function lookout(plan,bank){
    const {alongX,boxes}=bank;
    const uses={
        vila:['mill'],neve:['rescue'],neon:['relay'],ruinas:['sundial'],
        farol:plan.garden?['beacon']:['fishery','mooring'],
        fungos:plan.garden?['mycelium']:['nursery','prism'],
        canais:['lotus','sluice'],fazenda:['irrigation','harvest'],
        vulcao:['cooling','smelter'],porto:['freight','switch'],
        outono:['shrine','archive'],
    };
    bank.use=uses[plan.id][plan.banks?.indexOf(bank)??0];
    bank.course=waterCourse(bank);
    const top=boxes[(boxes.length-1)/2], p=midpoint(top);
    const target=plan.garden?.core??plan.rail.reduce((a,b)=>distance(p,a)<distance(p,b)?a:b);
    const toward=Math.sign(alongX?target[1]-top.z:target[0]-top.x)||1;
    const span=alongX?top.d:top.w;
    // Set the cover on the paved crown, beyond the 2.4 m through-lane.
    const depth=.58, offset=toward*Math.max(1.2+depth/2,Math.min(1.85,span/2-.68));
    const length=Math.min(2.44,(alongX?top.w:top.d)-.66);
    bank.breastwork=floorBox(p,alongX,0,offset,length,depth,top.h+.92,top.h);
    // One tall end gives a single player hard cover while leaving the
    // sightline above the rest of the wall and both exits unobstructed.
    const end=(alongX?target[0]-top.x:target[1]-top.z)>0?-1:1;
    bank.pier=floorBox(p,alongX,end*(length-.66)/2,offset,.6,depth,top.h+1.94,bank.breastwork.h);
    plan.posts.push(bank.breastwork,bank.pier);
}

// Where a stair faces the fence, follow the quay or turn around the
// neighbouring building. The last corner lines up with a door or pickup.
const returns={
    mooring:[[36,39],[30,39],[30,33]],
    nursery:[[-8,40],[-12.25,40],[-12.25,24.1]],
    irrigation:[[-46,43],[-30,43]],
    harvest:[[34,32],[38.8,32],[38.8,25]],
    sluice:[[35,-40],[29,-40]],
    freight:[[-52,-38],[-64.75,-38]],
    archive:[[21,-27],[21,-24],[29.4,-24]],
};

// Continue each stair into the nearest reachable lane or doorway. The short
// lead-out keeps a player coming down the stairs facing open ground.
function trailConnections(plan,bank) {
    const {boxes,alongX}=bank;
    const routes=plan.garden?.lanes??[plan.rail];
    const entries=plan.roomMetadata.flatMap(r=>r.entries??[]);
    const solids=[...plan.obstacles,...plan.posts].filter(o=>!boxes.includes(o)&&(o.base??0)<1.8);
    const trails=[];
    for(const side of [-1,1]){
        const end=boxes.at(side<0?0:-1);
        const edge=access(end,alongX,side),dx=alongX?side:0,dz=alongX?0:side;
        const start=[edge[0]-dx*1.18,edge[1]-dz*1.18];
        const spots=entries.concat(plan.pickups);
        const bends=returns[bank.use];
        if(bends&&distance(bends[0],edge)<2){
            const last=bends.at(-1);
            const dest=spots.sort((a,b)=>distance(last,a)-distance(last,b))[0];
            const line=rounded([start,...bends,dest],.7);
            const route=[start];
            for(let i=1;i<line.length;i++){
                const a=line[i-1],b=line[i],n=Math.ceil(distance(a,b)*4);
                for(let j=1;j<=n;j++)route.push(j===n?b:a.map((x,l)=>x+(b[l]-x)*j/n));
            }
            trails.push(route);
            continue;
        }
        for(const path of routes)for(let i=1;i<path.length;i++){
            const [x,z]=path[i-1],u=path[i][0]-x,v=path[i][1]-z;
            if(!u&&!v)continue;
            const t=Math.max(0,Math.min(1,((edge[0]-x)*u+(edge[1]-z)*v)/(u*u+v*v)));
            spots.push([x+u*t,z+v*t]);
        }
        for(const dest of spots.sort((a,b)=>distance(a,edge)-distance(b,edge))){
            const len=distance(dest,edge);
            if(len>16)break;
            if(len<.45||((dest[0]-edge[0])*dx+(dest[1]-edge[1])*dz)<-len*.51)continue;
            let found=false;
            for(const off of [0,2.5,-2.5,4,-4,5,-5]){
                if(off*((dest[0]-edge[0])*dz-(dest[1]-edge[1])*dx)<0)continue;
                const turn=[edge[0]+off*dz,edge[1]-off*dx];
                const curve=new T.CubicBezierCurve(...[start,edge,turn,dest].map(a=>new T.Vector2(...a)));
                const path=curve.getPoints(Math.ceil((len+1.18)*3)).map(p=>p.toArray());
                // Test the swept footprint, including the gaps between
                // samples. A wide bot needs 0.55 m plus a little leeway.
                if(path.some((p,i)=>Math.abs(p[0])>plan.half[0]-.68||Math.abs(p[1])>plan.half[1]-.68
                    ||i>0&&solids.some(o=>crossingRange(o,path[i-1],p,.61))))continue;
                trails.push(path);
                found=true;
                break;
            }
            if(found)break;
        }
    }
    return trails;
}

export function connectTrails(plan){
    const banks=plan.heights?.banks??plan.banks??[];
    for(const b of banks)b.trails=trailConnections(plan,b);
}

export function drawLookout(k,bank,p){
    approaches(k,bank,p);
    fixture(k,bank);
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

const outcrop=new T.IcosahedronGeometry(1,0);

// A single continuous skin on each shoulder. Sections share their boundary
// vertices so the slope follows the bend without steps in its silhouette.
function hillside(bank,widths,side,p) {
    const {alongX,boxes}=bank;
    const step=(o)=>alongX?o.w:o.d, span=(o)=>alongX?o.d:o.w;
    return malhaOrganica(({ponto,triangulo})=>{
        let previous;
        function section(o,i,u,neighbor=i,toe=false) {
            const other=boxes[neighbor];
            const edge=span(o)/2, dz=(alongX?other.z-o.z:other.x-o.x)*side;
            const outer=(edge+span(other)/2+dz)/2;
            const inside=Math.min(widths[i]/2,widths[neighbor]/2+dz)-.085;
            const phase=i*1.63+side*3.41+u*1.54;
            const lift=.045*Math.sin(phase);
            const y=toe?-.04:(o.h+other.h)*.5;
            const low=toe?-.12:Math.min(o.h,other.h)-.18;
            const v=outer+.045*Math.cos(phase);
            const pt=(t,h,c)=>{
                const a=side*(inside+(v-inside)*t);
                return ponto(o.x+(alongX?u:a),h,o.z+(alongX?a:u),c);
            };
            const row=[
                pt(-.2,low,p.soil[0]),
                pt(.06,y+.018,p.turf[0]),
                pt(.39,y+.075+lift,p.turf[1]),
                pt(.77,y+.034-lift*.55,p.turf[2]),
                pt(.96,y-.04,p.turf[0]),
                pt(1,y-.14+lift,p.soil[1]),
                pt(.99,y*.43+lift,p.soil[0]),
                pt(1.05,-.11,p.soil[2]),
            ];
            if(previous){
                for(let j=1;j<row.length;j++){
                    const a=previous[j-1],b=previous[j],c=row[j-1],d=row[j];
                    if(alongX===(side>0)){triangulo(a,b,c);triangulo(b,d,c);}
                    else {triangulo(a,c,b);triangulo(b,c,d);}
                }
            }
            previous=row;
        }
        for(const [i,o] of boxes.entries()) {
            const len=step(o);
            if(i===0)section(o,i,-len*.5-.25,i,true);
            section(o,i,-len*.5,Math.max(0,i-1));
            const n=Math.ceil(len/1.2);
            for(let j=0;j<n;j++)section(o,i,len*((j+.5)/n-.5));
            if(i===boxes.length-1){
                section(o,i,len*.5);
                section(o,i,len*.5+.25,i,true);
            }
        }
    });
}

// The path is exactly level with the traversable treads. The wide summit
// opens to the parapet and the descending trail on the other side.
export function bankLook(k,b,p,id){
    const {alongX,boxes}=b;
    if(!['rescue','mycelium','nursery','prism','sundial','beacon','archive','harvest'].includes(b.use))return crossing(k,b,p);
    const cold=id==='neve', spores=id==='fungos';
    const colors=spores?['#947fae','#75b9ac']:cold?['#82b3bc','#78989a']:['#689342','#a4b34f'];
    const crest=(boxes.length-1)/2;
    const widths=boxes.map((o,i)=>i===crest?(alongX?o.d:o.w)-.28:
        Math.min(2.4,(alongX?o.d:o.w)-.86)+.055*Math.sin(i*1.65));
    for(const side of [-1,1])k.part(hillside(b,widths,side,p),[0,0,0],[1,1,1],'#fff');
    for(const [i,o] of boxes.entries()){
        const len=alongX?o.w:o.d,span=alongX?o.d:o.w;
        const pos=(u,v,h)=>[o.x+(alongX?u:v),h,o.z+(alongX?v:u)];
        const scale=(u,v,h)=>[alongX?u:v,h,alongX?v:u];
        const count=Math.ceil(len/1.2),w=widths[i];
        // A recessed riser under the stone lip keeps the steps readable
        // from below. Its ends disappear into the surrounding earth.
        k.box(pos(0,0,(o.h-.086)/2),scale(len,w-.034,o.h-.086),p.soil[0]);
        for(let j=0;j<count;j++){
            const u=len*((j+.5)/count-.5);
            const offset=.135*Math.sin(1.25*i+j);
            const cuts=[-w*.5,-w*.19+offset,w*.17-offset,w*.5];
            for(let n=0;n<3;n++){
                const v=(cuts[n]+cuts[n+1])/2;
                const tone=new T.Color(p.cap).lerp(new T.Color(p.soil[0]),.16+.15*Math.sin(7.7*i+1.8*n+j));
                k.box(pos(u,v,o.h-.046),scale(len/count-.014,cuts[n+1]-cuts[n]-.016,.116),tone);
            }
            for(const sign of [-1,1]){
                if(i===crest)continue;
                const phase=i*5.2+sign*2.7+j*.88;
                const v=sign*(w*.5+(span-w)*(.235+.095*Math.sin(phase)));
                if(spores&&Math.sin(phase)>.21){
                    const height=.22+.119*Math.cos(phase*2);
                    const cap=b.use==='nursery'?'#ff99c7':b.use==='mycelium'?'#a8f3d5':'#80cfee';
                    k.rod(pos(u,v,o.h-.19),pos(u,v,o.h+height),.04,p.cap);
                    k.ball(pos(u,v,o.h+height),[.157,.044,.157],cap,[0,0,0],'light');
                    k.ball(pos(u,v,o.h+height+.042),[.168,.093,.168],
                        b.use==='nursery'?'#bc589e':b.use==='mycelium'?'#936cbd':'#5878ad');
                }else if(Math.sin(phase)<-.58){
                    k.part(outcrop,pos(u,v,o.h+.035),[.25,.19,.18],p.soil[i%3],[.2,phase,.05]);
                }else if(Math.cos(phase)>.05){
                    for(let a=-1;a<2;a++){
                        k.part(tufo,pos(u+a*.125,v+a*.056,o.h+.044),[.9,.83+.23*a,.93],
                            colors[(a+i+2)%2],[0,phase+a,0],'ground');
                    }
                    if(!cold&&!spores&&i%3===1){
                        const [x,y,z]=pos(u,v,o.h-.115);
                        miniFlower(k,x,z,y,'#ffe7a2',.45);
                    }
                }
            }
        }
    }
}

export function drawHeights(asset,plan) {
    if(!plan.heights?.terraces.length)return;
    const k=new Kit(1703+plan.id.length),p=themes[plan.id];
    for(const terrace of plan.heights.terraces)terraceLook(k,terrace,p);
    for(const bank of plan.heights.banks){
        bankLook(k,bank,p,plan.id);
        drawLookout(k,bank,p);
    }
    k.flush(asset);
}
