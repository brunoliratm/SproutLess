// Terrain, pavements and skyline for the seven long rail districts.
// Inside the playable fence all street furniture taller than ankle height is
// authored in the tactical plan, so it shares the shot and movement geometry.
import * as T from 'three';
import {Kit} from './details.mjs';
import {soloDoMapa,tufo} from './folhagem.mjs';

const {PI,sin,cos}=Math;
const rock=new T.IcosahedronGeometry(1,0);
const drum=new T.CylinderGeometry(1,1,1,12);
const roof=new T.CylinderGeometry(.42,1,1,8);
const spike=new T.ConeGeometry(1,1,6);
const palettes={
    // Soil, verge, paving, railway bed, stripe, cliff, foliage, accent
    farol:  ['#b5af85','#a5aa75','#c7b893','#958d7c','#eee6bc','#7e9294','#4c8466','#ba5640'],
    vulcao: ['#624c4d','#70514d','#83615d','#493d43','#edad61','#4a414b','#9b5951','#ff874a'],
    fungos: ['#474966','#4e5577','#656385','#383d5b','#73d8cc','#343854','#5a547f','#ed8cd8'],
    fazenda:['#9fa553','#aba75e','#ccb075','#98714d','#f7db91','#858355','#687b35','#b34c33'],
    canais: ['#799558','#8f9f67','#bfac89','#776f5c','#e7d09b','#667f73','#427d57','#ae513e'],
    porto:  ['#77888e','#889699','#a4a6a3','#576268','#f8c261','#546373','#558987','#bc5535'],
    outono: ['#ad8f58','#ba995c','#d2b576','#836950','#ffe7ac','#887562','#bb542f','#f2a434'],
};

function ground(asset,plan,p){
    const [a,b]=plan.half;
    const terrain=new T.PlaneGeometry(2*a+4,2*b+4,a+2,b+2).rotateX(-PI/2);
    const positions=terrain.attributes.position,colors=[];
    const dark=new T.Color(p[0]),light=new T.Color(p[1]);
    for(let i=0;i<positions.count;i++){
        const x=positions.getX(i),z=positions.getZ(i);
        const f=.46+.20*sin(x*.37+z*.16)+.17*cos(z*.29-x*.12)+.1*sin(x*2+z);
        colors.push(...dark.clone().lerp(light,f).toArray());
    }
    terrain.setAttribute('color',new T.Float32BufferAttribute(colors,3));
    const motion={casts:false,soil:soloDoMapa(plan.id)};
    asset.add(terrain,new T.Matrix4(),new T.MeshStandardMaterial(),motion);
}

// Parallel strips sharing the same joins as the rails. At tight bends the
// inside edge must stay inside the radius of curvature, even at the kerb.
function railway(asset,plan,p){
    const rail=plan.rail,positions=[],colors=[];
    const path=rail.map(([x,z])=>new T.Vector2(x,z));
    const tangent=i=>path[i+1].clone().sub(path[i]).normalize();
    path[0].addScaledVector(tangent(0),-1.15);
    path.at(-1).addScaledVector(tangent(path.length-2),1.15);
    const offsets=path.map((_,i)=>{
        const a=tangent(Math.max(0,i-1)),b=tangent(Math.min(i,path.length-2));
        const t=a.clone().add(b).normalize();
        return new T.Vector2(-t.y,t.x).divideScalar(t.dot(a));
    });
    const vertex=(i,u,h,tone)=>{
        const xy=path[i].clone().addScaledVector(offsets[i],u);
        positions.push(xy.x,h,xy.y);colors.push(...tone.toArray());
    };
    const strip=(l,r,h,tone)=>{
        const c=new T.Color(tone);
        for(let i=1;i<path.length;i++){
            vertex(i-1,l,h,c);vertex(i,r,h,c);vertex(i,l,h,c);
            vertex(i-1,l,h,c);vertex(i-1,r,h,c);vertex(i,r,h,c);
        }
    };
    const flush=motion=>{
        const road=new T.BufferGeometry();
        road.setAttribute('position',new T.Float32BufferAttribute(positions,3));
        road.setAttribute('color',new T.Float32BufferAttribute(colors,3));
        road.computeVertexNormals();
        asset.add(road,new T.Matrix4(),new T.MeshStandardMaterial(),motion);
        positions.length=colors.length=0;
    };
    strip(-1.82,1.82,.045,p[3]);
    flush({casts:false,soil:soloDoMapa(plan.id)+1});
    // Both markings lie on the bed, below the .052 m station paving.
    // The paving has its own raised dashes where the two routes meet.
    const paint=.0485;
    for(const s of [-1,1]){
        strip(1.31*s-.20,1.31*s+.20,paint,p[2]);
        strip(1.65*s-.034,1.65*s+.034,paint,p[4]);
    }
    flush({casts:false});
}

function lanes(k,plan,p){
    const [a,b]=plan.half;
    for(const r of plan.rooms){
        if(r.base)continue;
        // Continuous foundations with larger paving slabs around the doorways.
        k.ground(r.x,r.z,r.w+1.8,r.d+1.8,p[3],0,.017);
        for(const side of [1,-1]){
            for(const transverse of [false,true]){
                const n=Math.ceil((transverse?r.d:r.w)/1.45);
                const h=(transverse?r.w:r.d)*.5;
                const len=(transverse?r.d:r.w)/n;
                for(let j=0;j<n;j++){
                    const u=(j+.5-.5*n)*len;
                    k.ground(r.x+(transverse?side*(h+.5):u),r.z+(transverse?u:side*(h+.5)),
                        transverse?.71:len-.04,transverse?len-.04:.71,p[2],0,.023);
                }
            }
        }
        for(const [x,z] of r.entries){
            const horizontal=Math.abs(x-r.x)>r.w/2-.05;
            const dir=horizontal?Math.sign(x-r.x):Math.sign(z-r.z);
            for(let row=0;row<6;row++)for(let col=-1;col<2;col++){
                const u=1.34+row*.88;
                const tx=x+(horizontal?dir*u:col*.91),tz=z+(horizontal?col*.91:dir*u);
                if(Math.abs(tx)>a-.7||Math.abs(tz)>b-.7)continue;
                if(plan.clearRegions.some(o=>Math.abs(tx-o.x)<o.w/2+.36&&Math.abs(tz-o.z)<o.d/2+.36))continue;
                k.ground(tx,tz,.857,.838,k.rand()<.82?p[2]:p[1],k.rand(-.023,.023),.027);
            }
        }
    }
    const nearTrack=(x,z)=>plan.rail.slice(1).some(([bx,bz],i)=>{
        const [ax,az]=plan.rail[i],dx=bx-ax,dz=bz-az;
        const t=Math.max(0,Math.min(1,((x-ax)*dx+(z-az)*dz)/(dx*dx+dz*dz)));
        return (x-ax-dx*t)**2+(z-az-dz*t)**2<5.8;
    });
    for(let i=0;i<a*b/5;i++){
        const x=k.rand(-a+.4,a-.4),z=k.rand(-b+.4,b-.4);
        if(nearTrack(x,z)||plan.clearRegions.some(o=>Math.abs(x-o.x)<o.w/2+.8&&Math.abs(z-o.z)<o.d/2+.8))continue;
        const a0=k.rand(-PI,PI);
        if(plan.id==='porto'){
            k.ground(x,z,.05,k.rand(.16,.84),p[3],a0,.012);
            if(i%5===0)k.ground(x+.08,z+.05,.03,.24,p[2],a0,.014);
        }else if(i%3===0){
            for(let j=-1;j<2;j++)k.part(tufo,[x+j*.08,0,z],[.54,k.rand(.43,.70),.52],
                j?p[6]:p[1],[.04,a0+j,j*-.12],'ground');
        }else if(plan.id==='fungos'&&i%5===0){
            k.rod([x,0,z],[x,.145,z],.031,p[2]);
            k.ball([x,.16,z],[.1,.056,.1],i%2?p[4]:p[7],[0,0,0],'light');
        }else{
            k.part(rock,[x,.024,z],[k.rand(.08,.21),k.rand(.023,.07),k.rand(.04,.12)],
                i%5===0?p[7]:p[1],[0,a0,0],'ground');
        }
    }
}

// These rises have the exact same treads as the movement and shot geometry.
// The varied shoulders frame a continuous path between the two low ends.
function embankments(k,plan,p){
    const timber=plan.id==='farol',metal=plan.id==='porto';
    const paved=timber||metal||plan.id==='canais'||plan.id==='outono';
    const side=timber?'#725846':p[5],cap=timber?'#bd936a':paved?p[2]:p[1];
    for(const {alongX,boxes,steps} of plan.banks){
        for(const [i,o] of boxes.entries()){
            const len=alongX?o.w:o.d,span=alongX?o.d:o.w;
            const pos=(u,v,h)=>[o.x+(alongX?u:v),h,o.z+(alongX?v:u)];
            const slab=(u,v,h,w,d,t,c)=>k.box(pos(u,v,h),[alongX?w:d,t,alongX?d:w],c);
            slab(0,0,o.h*.5,len,span,o.h,side);
            const divided=i===steps?4:1;
            for(let j=0;j<divided;j++){
                const u=len*((j+.5)/divided-.5);
                slab(u,0,o.h-.009,len/divided-.022,span-.04,.044,cap);
                if(!paved)slab(u,0,o.h+.009,len/divided-.026,k.rand(2.1,2.57),.019,p[0]);
            }
            for(const sign of [-1,1]){
                const edge=sign*(span*.5-.27);
                if(paved){
                    slab(0,edge,o.h+.007,len-.06,.18,.044,p[3]);
                    slab(0,edge-sign*.2,o.h+.009,len*.63,.075,.03,p[4]);
                    for(const h of [.18,.92,1.58]){
                        if(h<o.h-.09)slab(0,sign*(span*.5),h,len-.04,.09,.13,p[3]);
                    }
                }else{
                    // Tufts and small pieces of rock on the exposed strata.
                    for(let j=0;j<2;j++){
                        const v=sign*(span*.5-.075);
                        k.part(rock,pos(k.rand(-.23,.23)*len,v,o.h*.48),[.39,o.h*.61,.39],
                            k.choose([p[3],p[5],p[1]]),[0,k.rand(),0]);
                    }
                    if(i%3!==1)for(let j=-1;j<=1;j++)k.part(tufo,pos(0,edge+j*.078,o.h),
                        [.54,k.rand(.5,.76),.61],j?p[6]:p[7],[.06,j*1.01,j*.12],'ground');
                }
            }
        }
    }
}

function panorama(k,plan,p,asset,animate){
    const {id,half:[a,b]}=plan;
    const coast=id==='farol'||id==='porto',pond=id==='canais',lava=id==='vulcao';
    const sea=coast||pond||lava;
    k.box([0,-1.2,0],[475,.21,475],sea?(lava?'#d75834':pond?'#459d96':'#397f9c'):p[5],
        [0,0,0],lava?'light':'ground');
    k.box([0,-.87,0],[2*a+3.9,1.71,2*b+3.9],p[5],[0,0,0],'ground');
    const far=(geo,pos,size,tone,rot=0,glow=false)=>k.part(geo,pos,size,tone,[0,rot,0],glow?'light':'ground');
    const box=(pos,size,tone,yaw=0)=>k.box(pos,size,tone,[0,yaw,0],'ground');
    const hill=(x,z,w,h,d,c)=>far(rock,[x,-2,z],[w,h,d],c,k.rand(-.2,.2));
    const cube=new T.BoxGeometry(),bead=new T.IcosahedronGeometry(1);
    const anim=(geo,options)=>animate(asset,geo,{position:[0,0,0],...options});
    function lighthouse(x,z){
        hill(x,z,7.9,3.12,6.8,p[5]);
        for(let j=0;j<7;j++){
            const a=j*2*PI/7;
            hill(x+6*cos(a),z+4.85*sin(a),k.rand(1.8,3.25),k.rand(2.15,3.5),2.07,p[5]);
        }
        far(roof,[x,5.6,z],[3.8,13,3.8],'#f8edcd');
        for(const [h,r] of [[2.7,3.32],[7,2.58],[11.1,1.88]]){
            far(new T.CylinderGeometry(r-.19,r+.16,2.05,14),[x,h,z],[1,1,1],'#ce5038');
            box([x,h+.78,z+r-.04],[.54,1.34,.39],'#26404a');
        }
        for(const y of [12.1,14.8])far(drum,[x,y,z],[2.36,.33,2.36],'#3c4a47');
        far(drum,[x,13.47,z],[1.34,2.42,1.34],'#ffe29a',0,true);
        for(let i=0;i<8;i++){
            const angle=i*PI/4;
            box([x+1.52*cos(angle),13.47,z+1.52*sin(angle)],[.16,2.6,.16],'#435254');
        }
        far(spike,[x,15.97,z],[2.36,2.32,2.36],'#b64a38');
        anim(cube,{position:[0,0,1.64],origin:[x,13.46,z],scale:[1.05,.96,.46],axis:[0,1,0],
            speed:.95,color:'#fffdcc',lit:false});
    }
    function crane(x,z,height){
        // The cranes stand on real piers, with loading bollards and fenders.
        box([x,.02,z],[17,1.84,12],p[5]);
        box([x,.97,z],[17.45,.31,12.3],p[2]);
        box([x,0,z-Math.sign(z)*6.96],[6.24,1.68,6],p[3]);
        for(const sign of [-1,1])for(let j=-1;j<=1;j++){
            const q=x+j*6.7,v=z+sign*5.36;
            far(drum,[q,1.58,v],[.37,1.3,.37],p[3]);
            far(drum,[q,2.15,v],[.48,.21,.48],p[4]);
            box([q,.18,v+sign*.74],[1.05,1.67,.51],p[3]);
        }
        const yellow='#dea64d',steel='#556675';
        box([x,height*.44,z],[4,height,4],steel);
        box([x,height,z],[5.2,1.4,5.2],yellow);
        box([x,height+3.1,z],[1.05,5.5,1.05],yellow);
        box([x+5,height+1.46,z],[23,.87,1.21],yellow);
        box([x-5.4,height+.54,z],[2,2.94,2.1],steel);
        for(const diff of [-6,9,16])k.rod([x,height+5.64,z],[x+diff,height+1.7,z],.094,steel,'ground');
        for(const s of [-.28,.28])k.rod([x+12,height+1,z+s],[x+12,height-4,z+s],.053,steel,'ground');
        box([x+12,height-4,z],[.85,1.2,.85],yellow);
    }
    function temple(x,z){
        hill(x,z,11.6,3.3,10.2,p[5]);
        box([x,.53,z],[11.25,1.35,11.25],p[2]);
        for(let i=0;i<4;i++){
            const radius=5.6-i*.8,y=1.6+i*3.7;
            box([x,y,z],[radius*1.41,4.2,radius*1.41],'#994f3d');
            for(let j=-2;j<=2;j++)box([x+j*radius*.235,y+.55,z+radius*.71],
                [radius*.15,1.58,.18],'#eed088');
            far(roof,[x,y+2.44,z],[radius*1.37,2.35,radius*1.37],'#3f6060',PI/8);
            far(drum,[x,y+1.35,z],[radius*1.36,.15,radius*1.36],p[4]);
        }
        far(spike,[x,17.6,z],[.62,4.86,.62],p[4]);
    }
    // The distant horizon may be sparse, but the foreground on every side
    // should have recognizable silhouettes. Track actual landmark clusters;
    // small random hills alone do not count as a feature of a district.
    const occupied=Array.from({length:4},()=>Array(4).fill(false));
    const quarter=(horizontal,sign,n)=>{
        const len=horizontal?b:a;
        if(n < -len || n >= len)return;
        const edge=horizontal?(sign>0?2:3):(sign>0?0:1);
        occupied[edge][Math.floor((n/len+1)*2)]=true;
    };
    function shoreLandmark(horizontal,sign,index){
        const len=horizontal?b:a,outer=horizontal?a:b;
        const along=(index-1.5)*len/2,v=sign*(outer+12);
        const x=horizontal?v:along,z=horizontal?along:v;
        const at=(u,y,d)=>[x+(horizontal?sign*d:u),y,z+(horizontal?u:sign*d)];
        const prism=(u,y,d,w,h,l,tone)=>box(at(u,y,d),horizontal?[l,h,w]:[w,h,l],tone);
        if(lava){
            // Angular basalt needles and their warm mineral seams continue
            // the landscape between the much larger distant volcanoes.
            hill(x,z,3.6,3.1,3.6,p[5]);
            for(const [u,d,h,r] of [[0,0,7.2,1.40],[-2.5,.7,4.1,1.05],[2.1,1.3,5.2,.92]]){
                far(new T.CylinderGeometry(r*.63,r,h,7),at(u,h*.5-1.05,d),[1,1,1],p[5],index*.37);
                far(rock,at(u,h-1.06,d),[r*.64,.49,r*.64],p[3],index*.27);
                if(u===0)prism(u,h*.66-1.05,d-sign*.90,.12,h*.27,.12,p[7]);
            }
        }else if(id==='farol'){
            // Fishing shelter on a small stone jetty; a mast and flag
            // lead the eye from the main lighthouse round the shoreline.
            hill(x,z,5.1,2.9,4.2,p[5]);
            prism(0,.23,0,6.7,.66,5.15,p[2]);
            prism(0,1.67,.20,3.9,2.25,2.8,'#d7ceae');
            prism(0,2.84,.20,4.45,.25,3.34,p[3]);
            far(roof,at(0,3.43,.20),[2.78,1.07,2.78],p[7],PI/8);
            for(const s of [-1,1])prism(s*1.28,1.8,-1.22,.65,.72,.11,'#315a66');
            far(drum,at(2.48,3.05,.62),[.09,5.4,.09],p[3]);
            prism(3.05,5.18,.62,1.27,.70,.09,p[7]);
        }else if(pond){
            // A modest tea pavilion raised on a reed-covered islet.
            // Four open bays keep its architecture distinct from the temple.
            hill(x,z,4.5,2.9,4.5,p[5]);
            prism(0,.28,0,5.9,.72,5.4,p[2]);
            for(const u of [-2,2])for(const d of [-1.78,1.78]){
                prism(u,2.08,d,.36,3.25,.36,p[7]);
            }
            prism(0,3.76,0,5.10,.22,4.55,'#8e5844');
            far(roof,at(0,4.37,0),[3.30,1.27,3.30],'#367573',PI/8);
            far(drum,at(0,5.14,0),[.18,.30,.18],p[4]);
            for(const s of [-1,1]){
                far(drum,at(s*1.45,3.28,-1.78),[.19,.39,.19],'#ffe1a4',0,true);
                far(drum,at(s*1.45,3.08,-1.78),[.22,.08,.22],p[7]);
            }
        }else if(id==='porto'){
            // A service dock with containers and its overhead loading rail.
            prism(0,.12,0,9.35,1.36,7.2,p[5]);
            prism(0,.87,0,9.55,.17,7.4,p[2]);
            prism(-1.65,2.1,.5,4.04,2.25,2.45,p[7]);
            prism(1.49,1.94,-1.54,3.20,1.96,2.4,p[3]);
            for(let j=-2;j<=2;j++)prism(-1.65+j*.71,2.11,-.76,.08,2.08,.10,p[3]);
            for(const s of [-1,1])prism(s*4.05,2.89,2.45,.33,4.25,.36,p[3]);
            prism(0,5.02,2.45,8.45,.36,.48,p[4]);
        }else if(id==='fungos'){
            far(drum,at(0,2.8,0),[.73,6.2,.73],'#9386a6');
            k.ball(at(0,5.9,0),[2.96,1.82,2.96],p[6],[0,0,0],'ground');
            for(let j=0;j<6;j++){
                const t=j*PI/3;
                far(rock,at(2.32*cos(t),6.55,2.32*sin(t)),[.35,.31,.35],p[7],0,true);
            }
        }else{
            // A compact grove in the remaining rural or autumn scenery.
            for(const [u,d,h] of [[0,0,6.1],[-2.9,1.1,4.7],[2.65,1.8,5.2]]){
                far(drum,at(u,h*.39,d),[.43,h*.82,.43],'#6a523d');
                far(rock,at(u,h,d),[2.12,2.56,2.05],u===0?p[6]:p[7],index*.31);
            }
        }
    }
    for(const sign of [-1,1]){
        if(id==='farol'){
            lighthouse(sign*a*.41,sign*(b+10));
            quarter(false,sign,sign*a*.41);
            // Moored fishing boats break up the silhouette beyond the sea wall.
            for(let j=0;j<3;j++){
                const x=-sign*a*(.12+j*.28),z=sign*(b+14+j%2*5);
                quarter(false,sign,x);
                const paint=[p[7],'#467688','#579488'][j];
                box([x,-.59,z],[8.3,1.87,2.97],paint);
                box([x,.44,z],[8.54,.26,3.22],'#f3e5ce');
                box([x-.88,1.2,z],[3.47,1.53,2.53],'#dbc6ae');
                box([x-.88,1.62,z],[3.56,.67,2.64],'#2f5362');
                box([x-.88,2.14,z],[3.92,.33,2.97],paint);
                far(drum,[x+1.54,3.16,z],[.087,6.1,.087],p[3]);
                k.rod([x-3.67,.57,z],[x+1.54,5.79,z],.035,p[3],'ground');
                box([x+2.35,5.75,z],[1.58,.83,.09],paint);
            }
        }
        if(id==='porto')for(const t of [-1,1]){
            crane(a*t*.6,sign*(b+10),17+t*3);
            quarter(false,sign,a*t*.6);
        }
        if(id==='outono'||pond){
            temple(sign*a*.35,sign*(b+15));
            quarter(false,sign,sign*a*.35);
        }
        if(id==='fazenda'){
            const x=-sign*a*.34,z=(b+8)*sign;
            for(let i=0;i<3;i++){
                far(drum,[x+i*5.55,5,z],[2.59,13,2.59],i===1?'#eee7c1':'#ccc1a3');
                far(spike,[x+i*5.55,12.56,z],[2.72,2.22,2.72],p[7]);
                for(const h of [1,5,9,11.47])far(drum,[x+i*5.55,h,z],[2.67,.15,2.67],p[3]);
                quarter(false,sign,x+i*5.55);
            }
            const center=[-x,10,z-sign*2.7];
            far(roof,[-x,5,z],[3.4,13,3.4],p[4]);
            far(spike,[-x,12.9,z],[2.85,3.08,2.85],p[7]);
            quarter(false,sign,-x);
            for(let i=0;i<4;i++){
                const angle=i*PI/2;
                anim(cube,{position:[3.12*cos(angle),3.12*sin(angle),0],rotation:[0,0,angle],
                    scale:[6.2,.85,.17],origin:center,axis:[0,0,1],speed:.62,color:'#e5cd9b'});
            }
        }
        if(lava){
            const x=a*.53*sign,z=(b+24)*sign;
            far(new T.CylinderGeometry(6,19,21,10),[x,8,z],[1,1,1],p[5]);
            far(drum,[x,18.4,z],[6.1,.65,6.1],'#ff964c',0,true);
            for(let i=0;i<8;i++){
                const angle=i*PI/4;
                k.rod([x+6*cos(angle),18.55,z+6*sin(angle)],
                      [x+17*cos(angle),1.4,z+17*sin(angle)],.27,'#ff9243','light');
            }
        }
        // Elevation varies on every edge. Keep the entire silhouette, including
        // the widest treetop, far outside the fence and the flanking alleys.
        for(const horizontal of [false,true]){
            const len=horizontal?b:a;
            for(let n=-len-12;n<len+16;n+=k.rand(9,16)){
                const v=(horizontal?a:b)+k.rand(26,53);
                if(!coast||horizontal||n%3>1)
                    hill(horizontal?sign*v:n,horizontal?n:sign*v,k.rand(9,20),k.rand(8,27),k.rand(9,20),k.choose([p[5],p[6],p[5]]));
            }
            for(let n=-len+1;n<len;n+=k.rand(3.6,8.3)){
                const v=(horizontal?a:b)+k.rand(6,18),x=horizontal?sign*v:n,z=horizontal?n:sign*v;
                if(sea&&!horizontal){
                    if(k.rand()<.38&&(!coast||v<b+8))hill(x,z,3,k.rand(2.7,4.7),3,p[5]);
                    continue;
                }
                const scale=k.rand(.66,1.34);
                hill(x,z,3.3,k.rand(2.16,4.4),3.36,p[5]);
                if(id==='fungos'){
                    quarter(horizontal,sign,n);
                    const h=k.rand(4,11);
                    far(drum,[x,h*.43,z],[.89,h,1.05],'#9386a6');
                    k.ball([x,h,z],[3.1*scale,1.96*scale,3.1*scale],k.choose(['#9b5590','#5657a1','#834889']),[0,0,0],'ground');
                    for(let j=0;j<8;j++){
                        const t=j*PI/4;
                        far(rock,[x+scale*2.59*cos(t),h+scale*.74,z+scale*2.59*sin(t)],
                            [.36,.33,.36],j%2?p[7]:p[4],0,true);
                    }
                }else if(id==='porto'||lava){
                    if(k.rand()<.38){
                        quarter(horizontal,sign,n);
                        const h=k.rand(11,19);
                        far(drum,[x,h/2-1,z],[1.22,h,1.22],p[3]);
                        for(const y of [h-1,h-3,h-5])far(drum,[x,y,z],[1.32,.68,1.32],p[4]);
                    }
                }else{
                    quarter(horizontal,sign,n);
                    far(drum,[x,2.24,z],[.46,6.38,.46],'#6a523d');
                    for(let j=-1;j<=1;j++)far(rock,[x+j*1.37,4.89+scale*2-Math.abs(j)*1.2,z],
                        [2.42*scale,2.91*scale,2.55*scale],
                        id==='outono'?k.choose([p[7],p[6],'#c9873b']):k.choose([p[6],'#658646','#709651']));
                }
            }
        }
        if(sea)for(let j=0;j<22;j++){
            const x=k.rand(-a,a),z=sign*(b+k.rand(3,31));
            k.ground(x,z,k.rand(.7,7.4),.1,lava?'#ff994f':'#9fc9c6',0,-1.064);
            if(j%3===0)anim(cube,{scale:[k.rand(.8,3.2),.02,.14],origin:[x,-1.011,z],
                color:lava?'#ffd083':'#afe0d5',drift:[1.1,0,.4],phase:j,speed:.5,lit:false});
        }
    }
    // Fill only missing stretches; keep the seeded plants, islands, and
    // horizon scenery unchanged. Quarter anchors sit well behind the fence
    // even on the deeper layouts, including the widest pavilion roof.
    for(let edge=0;edge<occupied.length;edge++){
        for(let q=0;q<4;q++)if(!occupied[edge][q]){
            shoreLandmark(edge>=2,edge%2===0?1:-1,q);
        }
    }
    // Keep ambient particles near the edges and above heads, never on the reticle.
    if(lava||id==='fungos'||id==='outono')for(let j=0;j<30;j++){
        const [x,z]=plan.rail[Math.floor(k.rand(0,plan.rail.length))];
        anim(bead,{scale:[.046,.068,.032],origin:[x+k.rand(-6,6),k.rand(3.5,5.8),z+k.rand(-7,7)],
            color:j%3?p[7]:p[4],bob:.75,drift:[1.2,0,.65],speed:.83,phase:j*1.43,lit:false});
    }
}

export function drawDistrict(asset,plan,animate){
    const p=palettes[plan.id];
    const k=new Kit(9241+plan.id.charCodeAt(0));
    ground(asset,plan,p);
    railway(asset,plan,p);
    lanes(k,plan,p);
    embankments(k,plan,p);
    panorama(k,plan,p,asset,animate);
    k.flush(asset);
}
