// Perimeter architecture for the playable square. The simulation's edge is
// 24 m from the centre on each axis; nothing solid is built inside it here.
import { Kit, face } from './details.mjs';

const limit=24, bayLength=3;
const styles={
    vila:    {kind:'picket',base:'#b8a180',post:'#d8c3a0',rail:'#f1dfbd',bar:'#e8cfaa',cap:'#ac7958',mark:'#f1dbc1',line:'#8f825d'},
    deserto: {kind:'adobe',base:'#bd8d62',post:'#d6a674',rail:'#e9c591',bar:'#789a91',cap:'#ecce9a',mark:'#efd4a5',line:'#a97851'},
    neve:    {kind:'alpine',base:'#9daeb0',post:'#816c5b',rail:'#9f8268',bar:'#a18c78',cap:'#eef5f6',mark:'#657f88',line:'#c6dce1'},
    neon:    {kind:'industrial',base:'#424b61',post:'#4b6378',rail:'#627d92',bar:'#62788d',cap:'#38465b',mark:'#7fdbdf',line:'#536c80',light:'#8cf1f0',light2:'#e9a1e2'},
    farol:   {kind:'marine',base:'#9caa9e',post:'#e1d9bb',rail:'#688e91',bar:'#557e82',cap:'#9ebbb4',mark:'#ece4c8',line:'#778e87'},
    ruinas:  {kind:'temple',base:'#969981',post:'#b5b69a',rail:'#c9c7a6',bar:'#a8ad8d',cap:'#d4caa7',mark:'#d9cfad',line:'#7b8d68'},
    vulcao:  {kind:'industrial',base:'#544850',post:'#756869',rail:'#a58b74',bar:'#75666a',cap:'#7c635b',mark:'#e8b479',line:'#6c5656',light:'#ffaa62',light2:'#f3cb7e',baseHeight:.53,hazard:true},
    fungos:  {kind:'roots',base:'#665b76',post:'#907498',rail:'#a28aaf',bar:'#9884a1',cap:'#b478b5',mark:'#cebbdf',line:'#8a779d',light:'#a5efe3',light2:'#efa3db'},
    fazenda: {kind:'farm',base:'#a68b60',post:'#a57d55',rail:'#bfa06d',bar:'#bd9e73',cap:'#8f6851',mark:'#ddc591',line:'#8c8053'},
    canais:  {kind:'garden',base:'#b7baa4',post:'#af6556',rail:'#bc7660',bar:'#ad6757',cap:'#527e78',mark:'#e4d5ba',line:'#849c8d'},
    porto:   {kind:'industrial',base:'#718388',post:'#718389',rail:'#a0aaa5',bar:'#718589',cap:'#596b70',mark:'#e5c16f',line:'#717b78',light:'#e7bd73',light2:'#d9dfce',hazard:true},
    outono:  {kind:'shrine',base:'#a49b80',post:'#baad92',rail:'#a96b51',bar:'#aa7657',cap:'#827e6c',mark:'#eccb98',line:'#a38d68',light:'#f8d79a'},
};

function curb(f,u,w,s,h=.22){
    // Depth increases away from the arena. Recess the wall behind the
    // column so its face never coincides with the column or its foot.
    f.box(u,h/2,.24,w,h,.30,s.base);
    f.box(u,h+.045,.225,w,.09,.34,s.cap);
}
function rail(f,u,w,y,s,h=.13){
    f.box(u,y,.19,w,h,.19,s.rail);
}
function bars(f,u,w,s,base,top,spacing=.40,barWidth=.105){
    const count=Math.ceil(w/spacing);
    for(let j=0;j<count;j++){
        const x=u-w/2+(j+.5)*w/count;
        f.box(x,(base+top)/2,.19,barWidth,top-base,.12,s.bar);
    }
}
function post(k,f,u,s,beacon){
    // The face, plinth and crown have distinct depths even at grazing angles.
    f.box(u,1.20,.235,.42,2.40,.38,s.post);
    f.box(u,.17,.24,.47,.34,.46,s.base);
    f.box(u,2.34,.25,.48,.18,.47,s.cap);
    switch(s.kind){
        case 'picket': case 'adobe': case 'temple': case 'marine':
            f.box(u,2.47,.24,.36,.09,.38,s.rail);
            f.box(u,1.38,.06,.21,.14,.09,s.cap);
            break;
        case 'alpine':
            f.box(u,2.47,.25,.46,.10,.49,s.cap);
            f.box(u,1.21,.05,.21,.25,.10,'#c4a07a');
            break;
        case 'farm':
            f.box(u,2.45,.24,.34,.14,.34,s.cap);
            f.box(u,1.72,.05,.29,.07,.09,s.cap);
            break;
        case 'garden': case 'shrine':
            f.box(u,2.45,.26,.58,.12,.52,s.cap);
            f.box(u,2.57,.26,.38,.13,.40,s.cap);
            if(s.kind==='shrine'&&beacon){
                f.box(u,1.88,.048,.25,.27,.06,s.cap);
                f.box(u,1.88,.013,.16,.17,.022,s.light,0,'light');
            }
            break;
        case 'roots':
            k.ball(f.p(u,2.46,.36),[.35,.17,.30],s.cap);
            k.ball(f.p(u,2.56,.36),[.24,.11,.22],s.post);
            f.box(u,1.32,.07,.13,.71,.09,beacon?s.light2:s.light,0,'light');
            break;
        case 'industrial':
            f.box(u,1.86,.048,.22,.34,.06,s.cap);
            f.box(u,1.86,.013,.13,.23,.022,beacon?s.light2:s.light,0,'light');
            f.box(u,.38,.049,.27,.10,.075,s.mark);
            break;
    }
}
function picket(f,u,w,s){
    curb(f,u,w,s);
    for(const y of [.53,1.48,2.19])rail(f,u,w,y,s,.15);
    bars(f,u,w,s,.25,2.14,.34,.15);
}
function adobe(f,u,w,s){
    curb(f,u,w,s,.88);
    for(const y of [1.18,2.17])rail(f,u,w,y,s,.18);
    bars(f,u,w,s,.95,2.15,.38,.10);
    for(let i=0;i<Math.floor(w/.60);i++){
        const x=u-w/2+.30+i*.60;
        f.box(x,1.62,.16,.12,.30,.09,s.rail,Math.PI/4);
        f.box(x,.62,.045,.37,.07,.09,s.rail);
    }
}
function alpine(f,u,w,s){
    curb(f,u,w,s,.32);
    for(const y of [.58,1.39,2.17])rail(f,u,w,y,s,.18);
    bars(f,u,w,s,.35,2.12,.52,.12);
    f.box(u,1.02,.16,Math.hypot(w,.84),.14,.12,s.post,Math.atan2(.84,w));
    f.box(u,2.29,.21,w,.09,.25,s.cap);
}
function marine(f,u,w,s){
    curb(f,u,w,s,.56);
    for(const y of [1.12,2.18])rail(f,u,w,y,s,.14);
    bars(f,u,w,s,.64,2.17,.36,.075);
    f.box(u,1.52,.14,.34,.34,.10,s.cap,Math.PI/4);
}
function temple(f,u,w,s){
    curb(f,u,w,s,.87);
    for(const y of [.40,2.16])rail(f,u,w,y,s,.19);
    bars(f,u,w,s,.95,2.10,.48,.21);
    for(let j=0;j<Math.floor(w/.61);j++){
        const x=u-w/2+.30+j*.61;
        f.box(x,.64,.047,.31,.09,.09,s.rail);
    }
}
function industrial(f,u,w,s,index){
    curb(f,u,w,s,s.baseHeight??.27);
    for(const y of [.64,1.55,2.17])rail(f,u,w,y,s,.14);
    bars(f,u,w,s,.30,2.14,.36,.085);
    // Independent lit bars make the line clear even on the night maps.
    const color=index%2?s.light2:s.light;
    f.box(u,2.17,.087,w,.055,.035,color,0,'light');
    if(s.hazard){
        const panel=Math.min(w*.47,1.25);
        f.box(u,.91,.105,panel,.29,.17,s.cap);
        for(let j=0;j<4;j++){
            const x=u+(j-1.5)*panel*.19;
            f.box(x,.91,.025,.078,.23,.045,s.mark,-.55);
        }
    }
}
function roots(f,u,w,s,index){
    curb(f,u,w,s,.29);
    for(const y of [.65,1.36,2.18])rail(f,u,w,y,s,.16);
    const count=Math.ceil(w/.38);
    for(let j=0;j<count;j++){
        const x=u-w/2+(j+.5)*w/count;
        f.box(x,1.26,.20,.14,1.86,.18,s.bar,(j%2?.09:-.09));
    }
    f.box(u,2.18,.091,w,.042,.035,index%2?s.light2:s.light,0,'light');
}
function farm(f,u,w,s){
    curb(f,u,w,s,.18);
    for(const y of [.42,1.36,2.17])rail(f,u,w,y,s,.17);
    bars(f,u,w,s,.22,2.12,.45,.12);
    for(const sign of [-1,1])f.box(u,.90,.156+sign*.016,Math.hypot(w,.94),.12,.14,s.post,sign*Math.atan2(.94,w));
}
function garden(f,u,w,s){
    curb(f,u,w,s,.47);
    for(const y of [.75,1.40,2.17])rail(f,u,w,y,s,.12);
    bars(f,u,w,s,.53,2.12,.40,.11);
    f.box(u,2.27,.22,w,.13,.37,s.cap);
    const count=Math.ceil(w/.73);
    for(let j=0;j<count;j++){
        const x=u-w/2+(j+.5)*w/count;
        f.box(x,1.69,.175,.17,.17,.12,s.rail,Math.PI/4);
    }
}
function shrine(f,u,w,s){
    curb(f,u,w,s,.67);
    for(const y of [1.10,1.70,2.18])rail(f,u,w,y,s,.14);
    bars(f,u,w,s,.73,2.14,.36,.12);
    f.box(u,2.28,.23,w,.12,.34,s.cap);
    f.box(u,.82,.145,w,.055,.15,s.mark);
}
const panels={picket,adobe,alpine,marine,temple,industrial,roots,farm,garden,shrine};

function groundMark(f,u,w,s,plan,index){
    const [x,,z]=f.p(u,0,-.19);
    const [a,,b]=f.p(u-w/2,0,-.29),[c,,d]=f.p(u+w/2,0,-.09);
    // The narrow floor band must never be painted through a building or its
    // foundation. The fence's raised sill remains visible on both sides.
    if(plan.obstacles.some(o=>Math.abs(x-o.x)<o.w/2+Math.abs(c-a)/2&&Math.abs(z-o.z)<o.d/2+Math.abs(d-b)/2))return;
    f.box(u,.092,-.19,w,.018,.20,s.line,0,'ground');
    if(index%2===0)f.box(u,.105,-.24,w*.58,.018,.078,s.mark,0,'ground');
}

function sideRanges(plan,rotation,limit){
    // At the western edge of the port, the bow itself is the physical boundary.
    // Its tapered hull passes across the perimeter, so the dock rails end at
    // the steel shell instead of being visible inside the ship.
    if(plan.half[0]===24&&plan.id==='porto'&&rotation===-Math.PI/2){
        const ship=plan.rooms.find(r=>r.kind==='ship');
        if(ship){
            const half=ship.d*.4;
            return [[-limit,ship.z-half],[ship.z+half,limit]];
        }
    }
    return [[-limit,limit]];
}

export function drawBoundary(asset,plan){
    const s=styles[plan.id];
    if(!s)throw new Error('Perímetro sem tema: '+plan.id);
    const k=new Kit(1);
    const [width,depth]=plan.half??[limit,limit];
    const sides=[[0,depth,0,width],[width,0,Math.PI/2,depth],[0,-depth,Math.PI,width],[-width,0,-Math.PI/2,depth]];
    for(const [x,z,rotation,limit] of sides){
        const f=face(k,x,z,rotation);
        for(const [start,end] of sideRanges(plan,rotation,limit)){
            const count=Math.ceil((end-start)/bayLength), w=(end-start)/count;
            for(let j=0;j<count;j++){
                const u=start+(j+.5)*w;
                panels[s.kind](f,u,w,s,j);
                groundMark(f,u,w,s,plan,j);
                const left=start+j*w;
                if(left>-limit+.01)post(k,f,left,s,j%3===0);
            }
            if(end<limit-.01)post(k,f,end,s,true);
        }
    }
    // Four shared corner posts close the adjoining rails and avoid duplicated
    // columns. The body of each post sits wholly beyond the playable square.
    for(const sign of [-1,1]){
        post(k,face(k,sign*width,depth,0),sign*.21,s,true);
        post(k,face(k,sign*width,-depth,Math.PI),-sign*.21,s,true);
    }
    k.flush(asset);
}
