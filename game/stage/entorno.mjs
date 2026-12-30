import { Box3, Triangle, Vector3 } from 'three';

export const extendX=(x,half)=>x+Math.max(-1,Math.min(1,x/24))*(half-24);

// Distant props have no colliders. Even a triangle of an older hill or
// mushroom overhanging the fence is a hole in the collision model.
function checkPanorama(p,id,half=24) {
    // The village also needs room outside the fence for both residential
    // streets. An overlapping hillside can bury the houses up to the roof.
    const arena=id==='vila'
        ?new Box3(new Vector3(-half-24,.045,-30),new Vector3(half+17,6,31))
        :new Box3(new Vector3(-half,.045,-24),new Vector3(half,6,24));
    const t=new Triangle();
    for(let i=0;i<p.length;i+=9){
        t.a.fromArray(p,i);
        t.b.fromArray(p,i+3);
        t.c.fromArray(p,i+6);
        if(arena.intersectsTriangle(t))throw new Error(id+' com cenário distante dentro do mapa em '+p.slice(i,i+9));
    }
}

// Author in the original 48 m square, then extend the scenery with the map.
// The four sides remain outside the collision boundary in every layout.
export function addSurroundings(w,id,kit,half=24) {
    const batches=[w.solidBatch,w.terrainBatch,w.glowBatch,w.distanceBatch,w.trails];
    const starts=batches.map(b=>b.p.length);
    const count=w.obstacles.length;
    // The original panorama was extended when the vertices were emitted.
    // Only the new scenery and terrain below still use the original scale.
    const extend=x=>extendX(x,half);
    checkPanorama(w.distanceBatch.p,id,half);

    // Give the buildings, roads and water a common grade. Blend back into
    // the rolling hills beyond the new street. Leave the playable floor alone.
    const terrain=w.terrainBatch.group.children.find(m=>m.geometry?.type==='PlaneGeometry').geometry;
    const p=terrain.attributes.position;
    for(let i=0;i<p.count;i++){
        const x=p.getX(i),z=p.getZ(i);
        // Only stretch the outermost strip. The high garden camera used to
        // reveal two cut corners of the 180 m terrain against the sky.
        if(half>24)p.setX(i,extend(x));
        if(Math.abs(x)===90)p.setX(i,Math.sign(x)*220);
        if(Math.abs(z)===90)p.setZ(i,Math.sign(z)*220);
        if(id==='farol'&&(Math.abs(z)>=33||Math.abs(x)>=42)){
            p.setY(i,-.15);
            continue;
        }
        const edge=Math.max(Math.abs(x),Math.abs(z));
        if(edge<27)continue;
        const t=Math.min(1,Math.max(0,(edge-51)/12));
        p.setY(i,-.06+(p.getY(i)+.06)*t*t*(3-2*t));
    }
    terrain.computeVertexNormals();
    surroundings[id](w,kit);

    if(half>24)for(const [i,b] of batches.entries()){
        for(let j=starts[i];j<b.p.length;j+=3)b.p[j]=extend(b.p[j]);
    }
    // Catch overhanging props and unintentional collision changes at export
    // time. These batches must never visually encroach on a route or a gate.
    if(w.obstacles.length!==count)throw new Error(id+' alterou a colisão no entorno');
    batches.forEach(({p},b)=>{
        for(let i=starts[b];i<p.length;i+=9){
            const x1=p[i],x2=p[i+3],x3=p[i+6],z1=p[i+2],z2=p[i+5],z3=p[i+8];
            const outside=Math.max(Math.min(x1,x2,x3)-half+24,-Math.max(x1,x2,x3)-half+24,
                Math.min(z1,z2,z3),-Math.max(z1,z2,z3));
            if(!(outside>=24.05) || !Number.isFinite(p[i+1]+p[i+4]+p[i+7]))
                throw new Error(id+' com objeto do entorno na arena em '+p.slice(i,i+9));
        }
    });
}

// The source buildings face +Z. Turn their doors and windows towards the
// street when viewed from the playable side of the fence.
function facingGarden(w,build,x,z,...args) {
    const batches=[w.solidBatch,w.terrainBatch,w.glowBatch,w.distanceBatch];
    const starts=batches.map(b=>b.p.length);
    build(w,x,z,...args);
    batches.forEach(({p,n},b)=>{
        for(let i=starts[b];i<p.length;i+=3){
            p[i]=2*x-p[i]; p[i+2]=2*z-p[i+2];
            n[i]*=-1; n[i+2]*=-1;
        }
    });
}

function foothills(w,tones) {
    for(let i=-3;i<=3;i++){
        w.stone(i*17+w.rand(-4,4),-3,w.rand(58,67),w.rand(15,22),w.rand(9,19),
            w.rand(12,18),w.choose(tones),w.rand(0,3),w.distanceBatch,true);
    }
}

function fazenda(w,{sunflower,barn}) {
    const {rand,box,cyl,cone,tree,patch,bush}=w;
    foothills(w,['#a6b561','#99ab5a','#c4c56f']);
    w.path([[-42,29],[-13,28],[5,29],[18,28],[40,31]],2.8,'#ceaf78','#a99555');
    w.path([[4,29],[6,37],[7,53]],3.2,'#cfb279','#ab9657');
    // Raised beds, cart track and a small orchard behind the fence.
    for(const x of [-21,-14,-7,0,12,19,26]){
        patch(x,26,5.4,1.45,'#96623f');
        for(let j=-2;j<=2;j++)sunflower(w,x+j+rand(-.16,.16),rand(25.7,26.3),rand(1.06,1.74));
    }
    for(let i=0;i<6;i++){
        const x=10+i*3.4;
        patch(x,38,2.95,11.9,i%2?'#996644':'#99613b');
        for(let j=-2;j<=2;j++){
            tree(x+rand(-.18,.18),38+2.38*j,rand(.63,.93));
        }
    }
    for(const x of [-34,-26,-23,-1,2,31,36])tree(x,rand(31,34),rand(1.05,1.46));
    facingGarden(w,barn,-11,38,10,7,5,false);
    for(const x of [-18.5,-22.5]){
        const h=x<-20?6:8;
        cyl(x,h*.5,39,1.81,h,'#c4bba0');
        for(let y=.6;y<h;y+=1.35)cyl(x,y,39,1.85,.10,'#948878');
        cone(x,h+.77,39,2,1.54,'#a95440');
    }
    for(const [x,z] of [[-5,32],[-27,39],[0,43],[24,46]]){
        for(const [dx,y] of [[-1,.79],[1,.79],[0,2.24]]){
            cyl(x+dx,y,z,.85,2.2,'#edbd55',w.solidBatch,Math.PI/2);
            cyl(x+dx,y,z,.68,2.23,'#d49b40',w.solidBatch,Math.PI/2);
            for(const dz of [-.6,.6])cyl(x+dx,y,z+dz,.872,.09,'#995e3a',w.solidBatch,Math.PI/2);
        }
    }
    for(let i=0;i<13;i++){
        const x=-38+i*6;
        bush(x,46,rand(1,1.8));
        box(x,.51,46,.14,1.1,.14,'#8f6641');
        if(i<12)box(x+3,.87,46,6,.14,.1,'#d3ae6c');
    }
}

// Ripples and broken lines of foam are deliberately low contrast next to
// the high-contrast silhouettes of the arena's actual perimeter.
function water(w,x,z,width,depth,color,foam) {
    w.patch(x,z,width,depth,color,.049);
    for(let j=0;j<width*depth/33;j++){
        const px=x+w.rand(-.47,.47)*width,pz=z+w.rand(-.49,.49)*depth;
        w.patch(px,pz,w.rand(.48,2.4),w.rand(.07,.23),w.choose(foam),.065,w.rand(-.1,.1));
    }
}

function sea(w,near,north,side,waterColor) {
    const foam=['#6298a9','#92babe','#80b4bf'];
    water(w,0,(near+90)/2,180,90-near,waterColor,foam);
    water(w,0,-(north+90)/2,180,90-north,waterColor,foam);
    for(const s of [-1,1]){
        water(w,s*(side+90)/2,(near-north)/2,90-side,near+north,waterColor,foam);
        w.patch(0,s*155,440,130,waterColor,.049);
        w.patch(s*155,0,130,180,waterColor,.049);
    }
}

function porto(w,{crane,container,lamp}) {
    const {box,patch,cyl,stone}=w;
    sea(w,31,41,42,'#437e91');
    patch(0,-33,80,6,'#6b7981',.023);
    for(let x=-32;x<=32;x+=4)patch(x,-33,2.15,.13,'#e6bb64',.036);
    // Loading bay below the north crane. Keep its hook and the quay road clear.
    container(w,-17.5,-28.4,4.36,2.34,2.47,'#447a83',false);
    container(w,-12.87,-28.4,4.36,2.34,2.04,'#b9714e',false);
    lamp(w,-20.88,-28.55,4.75,'#596e75','#ffedb6');
    for(const side of [-1,1]){
        patch(side*37,-5,6,72,'#6c777f');
        for(let z=-38;z<30;z+=4.5)patch(side*37,z,.13,2.55,'#e6bb64',.028);
        for(let z=-38;z<31;z+=4.5){
            box(side*41.7,.32,z,.52,.8,4.42,'#556c72');
            box(side*41.7,.78,z,.54,.13,1.94,'#eab15a');
            if((z+38)%13.5===0)lamp(w,side*40,z,4.8,'#496475','#fff3ba');
        }
        for(const z of [-31,-17,-3,11,25]){
            box(side*44,.22,z,5.3,.55,2.4,'#77898e');
            cyl(side*46,.79,z,.24,1.24,'#e6b355');
        }
        stone(side*53,.18,9,3.71,1.95,12.12,'#415f68',0,w.distanceBatch,true);
        box(side*53,1.51,9,4.5,1.18,18,'#99afb0');
        box(side*53,3.24,15,3.9,2.55,3.4,'#d1d1b4');
        for(let z=3;z<13;z+=2.6)box(side*53,2.86,z,3.25,1.65,2.45,z<7?'#c29758':'#627488');
    }
    patch(0,27,84,4,'#6b7981',.026);
    for(let x=-40;x<=40;x+=4){
        patch(x,27,2.1,.14,'#e7c276',.036);
        box(x,.14,31.15,3.94,.4,.53,'#566b71');
        box(x,.4,31,1.75,.2,.31,'#e8b353');
        cyl(x,.79,30.55,.19,.85,'#354d57');
        cyl(x,1.16,30.55,.31,.12,'#e9b362');
    }
    for(const x of [-27,-12,2,13,28])lamp(w,x,29.6,4.25,'#4e626e','#fff3a8');
    // A pair of loading slips. Keep the taller gantry off the garden corner.
    for(const x of [-20,17]){
        box(x,.15,38,10,.62,14,'#788990');
        for(const side of [-1,1]){
            box(x+side*4.8,.48,38,.31,.1,13.75,'#efbe52');
            for(let z=32;z<45;z+=3)box(x+side*5,.26,z,.59,.93,1.1,'#364b57');
        }
    }
    crane(w,-20,35,1);
    for(const [x,z,h,tone] of [[-20,42,3.5,'#ba6244'],[17,35,2.9,'#da9e41'],[17,38,5.4,'#557f88'],[17,41,2.9,'#bb634e']])
        container(w,x,z,7,2.59,h,tone,false);
    for(const [x,z,s] of [[-5,39,1],[32,51,1.17],[-39,50,1.32]]){
        const deck='#e1e0c1',steel='#374b5c';
        stone(x,.24,z,10.2*s,2.17*s,3.06*s,steel,0,w.solidBatch,true);
        box(x,1.59*s,z,15.3*s,1.17*s,4.13*s,'#b44e40');
        box(x,2.22*s,z,15.1*s,.22*s,4.03*s,deck);
        box(x-4.4*s,3.56*s,z,3.16*s,2.6*s,3.5*s,deck);
        box(x-4.4*s,4.37*s,z,3.28*s,.68*s,3.6*s,steel);
        box(x-4.4*s,5*s,z,3.7*s,.27*s,3.9*s,'#52707b');
        cyl(x-5*s,6.26*s,z,.64*s,2.6*s,'#a94935');
        cyl(x-5*s,7.53*s,z,.7*s,.38*s,steel);
        for(let i=0;i<3;i++)box(x+(i*3-.86)*s,3.16*s,z,2.88*s,1.72*s,3.26*s,['#528d92','#e9ae4a','#a85442'][i]);
    }
}
function vila(w,{cottage,lamp}) {
    const {tree,bush,rand,path}=w;
    foothills(w,['#8fbe65','#70b469','#88bd86']);
    path([[-39,33],[-22,30],[-4,29],[13,31],[39,29]],3.1,'#dbc898','#b6a165');
    path([[2,30],[6,42],[6,53]],2.7,'#e1cda3','#cba97a');
    for(const [x,z,h,paint,tile] of [
        [-26,38,3.8,'#efc37c','#b0533e'],[-14,36,4.3,'#f0a77d','#a45247'],
        [-4,36,3.7,'#fadd9b','#498281'],[13,38,4.6,'#9dcac1','#b4553f'],[25,37,3.9,'#e3a074','#ad533c']
    ]){
        facingGarden(w,cottage,x,z,6.8,5.8,h,paint,tile,false);
        path([[x,z-3.2],[x,30]],1.55,'#dbbc8a');
        lamp(w,x-2,32.4,3.02,'#527060','#fff2a2');
        w.fence(x+3.3,32.7,3.5,'x','#f8e7bc');
    }
    for(const x of [-25,-19,-8,3,12,22]){
        tree(x,26.95,rand(.74,1.08));
        bush(x-1.6,26.25,.74);
        bush(x+1.3,26.2,.96);
    }
    for(let i=0;i<14;i++)tree(i*5-32+rand(-1,1),rand(43,49),rand(1.02,1.68));
    for(const s of [-1,1]){
        // Original cottages move five metres outwards when the arena grows.
        // Run the road past their doors, with short paths up to the sills.
        const street=s*39;
        path([[street,s<0?33:29],[street,21],[street,-20],[s*32,-31]],2.74,'#dbc898','#b6a165');
        for(const [x,z] of s<0?[[-34,-10.4],[-35,10]]:[[34,-6.15],[34,18.75]]){
            path([[x,z],[x,z+1.5],[street,z+1.5]],1.28,'#e1cda3');
        }
        for(const z of [-28,-21,-14,3,12,23,30]){
            tree(s*rand(42,44.5),s<0&&z===12?7:z,rand(.91,1.42));
            bush(s*31.25,z-2,rand(.73,1.51));
        }
    }
    pomar(w);
}

// Fixed clusters keep the village's seeded placements intact. The second
// row of roofs stops west of the windmill and the opening towards the sea.
function pomar({box,roof,stone,distanceBatch}) {
    const far=distanceBatch;
    for(const [x,z,h,wall,tile,yaw] of [
        [-44,15,6.1,'#f6c77c','#ae4937',0],[-43,-6,4.5,'#f5d49a','#438483',Math.PI/2],
        [-29,-.3,5.1,'#f4ba81','#467b80',Math.PI/2],[-28.2,-23.7,4.3,'#f6db99','#bd5841',0],
        [-28,-37,5.6,'#f4bd91','#a84838',0],[-15,-40,6.1,'#f2d798','#4a8581',0]
    ]){
        box(x,h/2-.1,z,6,h+.2,6,wall,0,0,0,far);
        roof(x,h,z,6.9,2.8,6.9,tile,far,yaw);
        box(x-1.9,h+1.6,z-1.9,.82,3.4,.82,'#f5deb0',0,0,0,far);
        box(x-1.9,h+3.3,z-1.9,1.06,.32,1.06,'#a6533c',0,0,0,far);
        for(const side of [-1,1]){
            box(x+side*1.65,h-.88,z+3,.96,1.22,.18,'#456475',0,0,0,far);
            box(x+3,h-.88,z+side*1.65,.18,1.22,.96,'#456475',0,0,0,far);
        }
    }
    // Narrow cypresses break the roofline behind the lower, spreading citrus.
    for(const [x,z,h] of [[-41,20,9],[-42,18,6.7],[-31,10,10.3],[-31,7,7.6],
        [-28,-14,8.2],[-26,-30,9.1],[-22,-29,6.2],[-15,-32,7.3]]){
        stone(x,h*.42,z,1.46,h*.52,1.42,'#407e54',.3,far,true);
        stone(x+.12,h*.69,z,1.09,h*.34,1.08,'#5c9d50',.7,far,true);
    }
    for(const [x,z,s] of [[-29,21,1.1],[-27.5,17,.79],[-30,14,1.38],
        [-29,-7,1.31],[-27,-10,.84],[-28,5,1.04],[-20,-27,1.14],[-16,-28,.82],[-6,-30,1.03]]){
        box(x,1.36*s,z,.57*s,2.94*s,.57*s,'#835437',0,.3,-.09,far);
        stone(x-.72*s,3.23*s,z,1.85*s,1.68*s,1.89*s,'#488849',.2,far,true);
        stone(x+.96*s,3.44*s,z+.26*s,1.57*s,1.51*s,1.56*s,'#74b542',.8,far,true);
        stone(x,4.47*s,z-.18*s,1.82*s,1.61*s,1.66*s,'#94c34c',.5,far,true);
        for(const [dx,y,dz] of [[2.26,3.35,.57],[1.7,2.94,1.46],[.06,4.16,1.43],[-.98,2.65,1.62]])
            stone(x+dx*s,y*s,z+dz*s,.33*s,.37*s,.33*s,'#ffac32',.3,far);
    }
}

function deserto(w,{adobe,marketStall}) {
    const {tree,stone,rand,disc,choose}=w;
    w.path([[-37,30],[-10,28],[6,30],[28,28],[42,31]],2.6,'#f1ca8e','#c38f58');
    for(const [x,z,h] of [[-22,37,4.4],[-13,37,5.6],[-4,35,3.7],[24,37,4.7],[30,35,3.9]]){
        facingGarden(w,adobe,x,z,6.4,5.4,h,choose(['#c8895c','#dfad75','#dea065']),false);
        if(h>4)w.ball(x,h+.06,z,2.15,2,2.12,h>5?'#499698':'#bb6d4f');
    }
    for(const [x,tone] of [[-19,'#ab5344'],[-12,'#338581'],[-5,'#d3943c'],[17,'#b9473c'],[26,'#5e939d']]){
        facingGarden(w,marketStall,x,26.04,4,2.25,tone,false);
    }
    // Turquoise oasis and stepping rocks outside the souk.
    disc(10,.02,39,10.6,7.06,'#c1b46e');
    disc(10,.04,39,9.8,6.32,'#7bbda8');
    disc(10,.06,39,8.45,5.26,'#429e9e');
    for(const [x,z] of [[-28,30],[-17,32],[-9,32],[-1,33],[3,31],[6,46],[13,45],[16,34],[19,38],[23,29]]){
        tree(x,z,rand(.83,1.36),'palm');
        w.bush(x-1,z,rand(.55,1.1));
    }
    for(let j=0;j<18;j++){
        const a=rand(0,Math.PI*2);
        stone(10+Math.cos(a)*9.6,.04,39+Math.sin(a)*6.1,rand(.61,1.43),rand(.35,.93),.8,'#bf8056',a);
    }
    for(const [x,z,s] of [[-38,45,1.1],[-30,48,.76],[32,51,1.1],[40,48,.85]]){
        stone(x,3*s,z,6*s,8*s,5*s,'#bb8058',.4,w.distanceBatch);
        stone(x-.7*s,8*s,z,4.5*s,2*s,4.1*s,'#dfac70',.4,w.distanceBatch);
    }
    for(const s of [-1,1]){
        w.path([[s*36,29],[s*34,8],[s*37,-13],[s*29,-34]],2.52,'#e7bd7d','#c38f58');
        for(const z of [-24,-14,-4,4,14,23,30]){
            tree(39*s,z,rand(.78,1.28),'palm');
            stone(s*41,.24,z+1.75,2.61,rand(1.83,3.56),3.12,'#bd895a',.44);
        }
    }
}

function neve(w,{cottage,lamp}) {
    const {tree,rand,box,ball,cyl}=w;
    w.path([[-40,30],[-13,28],[-5,29],[6,28],[31,31]],3.1,'#b1ceda','#90adbf');
    for(const [x,z] of [[-21,36],[-11,35],[19,38]]){
        facingGarden(w,cottage,x,z,6.55,5.6,4.16,'#aa6c4e','#deedf1',false,'alpine');
        w.fence(x+2.9,z-4.82,3.8,'x','#906446');
        lamp(w,x+1.2,z-4.79,3.12,'#546e7f','#ffca76');
    }
    w.disc(5,.017,38,9.8,6.7,'#e7f4fb');
    w.disc(5,.038,38,8.4,5.78,'#7daac2');
    for(let k=0;k<9;k++)w.patch(rand(.1,9.1),rand(35,41),rand(.84,2.29),.15,'#bfdfeb',.056,.36);
    for(const x of [-29,-16,-6,2,11,21,28]){
        tree(x,26.8,rand(.84,1.21),'pine');
        ball(x-1,.07,26.6,2.1,.74,1.1,'#e7f0f4');
    }
    for(let j=0;j<16;j++)tree(j*4-31+rand(-1.1,1.1),rand(45,49),rand(.8,1.68),'pine');
    for(const s of [-1,1]){
        w.path([[s*33,29],[s*31,8],[s*34,-13],[s*31,-34]],3.54,'#b3cbd5','#87abbc');
        for(let j=0;j<11;j++){
            const z=j*5-24,x=s*rand(36.4,41);
            tree(x,z,rand(1.07,1.88),'pine');
            ball(x,.12,z,rand(1.68,3.31),.87,2.55,'#d8e9f4');
            if(j%3===0){
                tree(x+s*3,z+3,1.4,'pine');
                lamp(w,s*(j<4?31:29),z,3.52,'#536879','#ffcb93');
            }
        }
    }
    // A sled with stacked firewood at the edge of the frozen pond.
    for(const x of [-23.7,13.7]){
        for(const dz of [-.58,.58])box(x,.14,31+dz,3.8,.19,.17,'#805343');
        box(x,.36,31,3.64,.25,1.78,'#aa6147');
        for(const [dz,y] of [[-.42,.87],[.42,.87],[0,1.5]]){
            cyl(x,y,31+dz,.43,3.33,'#715448',w.solidBatch,0,0,Math.PI/2);
            cyl(x,y,31+dz,.33,3.37,'#daa679',w.solidBatch,0,0,Math.PI/2);
        }
    }
}

function neon(w,{tower,lamp}) {
    const {patch,box,rand,choose,glowBatch}=w;
    patch(0,30.2,112,7.66,'#282f4d',.027);
    for(let x=-50;x<53;x+=4)patch(x,30.2,2.06,.11,'#e6cb87',.04);
    for(const x of [-19,2,23]){
        for(let i=-4;i<=4;i++)patch(x,30.2+.79*i,2.41,.34,'#929fb5',.052);
        for(const side of [-1,1])lamp(w,x-2.7,30.2+side*4.2,4.5,'#536594',x===2?'#fa9ee1':'#83dce6');
    }
    for(let i=-4;i<=4;i++){
        const x=i*9.25,z=rand(39.2,41.2),h=rand(6.7,13.8);
        const color=choose(['#6bd3d8','#cc76b8','#e7a562','#898ad9']);
        facingGarden(w,tower,x,z,7.7,6.9,h,'#494d6e',color,false);
        box(x,3.4,z-3.9,7.4,.16,.67,color,0,0,0,glowBatch);
        box(x-3,2,z-3.68,.19,3.2,.2,color,0,0,0,glowBatch);
    }
    for(const side of [-1,1]){
        box(0,.4,30.2+side*4.4,90,.88,.45,'#393f58');
        for(let i=-9;i<=9;i++)box(i*4.8,.8,30.2+side*4.4,4.46,.1,.53,side>0?'#a38cd7':'#578ead',0,0,0,glowBatch);
    }
    for(const s of [-1,1]){
        patch(s*39,0,8.6,97,'#272c46');
        for(let z=-47;z<47;z+=4)patch(s*39,z,.13,2.1,'#e6cb87',.044);
        for(let i=-4;i<=4;i++){
            const x=s*rand(48.4,53),z=10.36*i,h=rand(8,24);
            box(x,h/2,z,9.4,h,9.5,'#41436a',0,0,0,w.distanceBatch);
            box(x,h,z,9.86,.27,9.8,'#59609b');
            for(let y=2;y<h;y+=1.84)
                box(x-s*4.73,y,z,.13,.25,7.42,choose(['#7c80c5','#568abb','#a3639f']),0,0,0,glowBatch);
        }
    }
    for(let i=-7;i<=7;i++){
        const x=10*i,z=rand(53,64),h=rand(16,32);
        box(x,h*.5,z,9.4,h,10,choose(['#38364d','#3b4266','#555177']),0,0,0,w.distanceBatch);
        for(let y=12;y<h;y+=2.8)box(x,y,z-5.03,7.8,.17,.1,'#8865b0',0,0,0,glowBatch);
    }
    for(const [x,z,c] of [[-9,28.2,'#bf5b72'],[11,32.1,'#5ea8b6'],[30,28.2,'#dba345']]){
        box(x,.57,z,4.5,.76,1.91,c);
        box(x,1.18,z,2.72,.69,1.68,'#536882');
        box(x,1.58,z,2.72,.12,1.76,c);
        for(const s of [-1,1])for(const r of [-1,1]){
            w.cyl(x+1.38*s,.42,z+.88*r,.42,.24,'#242537',w.solidBatch,Math.PI/2);
            box(x+s*2.26,.63,z+.55*r,.12,.23,.46,s>0?'#fbd38d':'#f8678f',0,0,0,glowBatch);
        }
    }
}
function farol(w,{lamp}) {
    const {stone,rand,choose,box,rod,cyl}=w;
    sea(w,30,36,41,'#45959d');
    w.patch(0,27.64,82,4.87,'#d2bf8c',.025);
    for(let j=0;j<=28;j++){
        const x=j*2.75-38;
        if(Math.min(Math.abs(x-11),Math.abs(x+18))<3)continue;
        stone(x,.08,30,rand(1.65,2.7),rand(.62,1.82),rand(1,2.53),choose(['#878e86','#999b8a','#bda986']),rand(0,3),w.solidBatch,true);
        if(j%4===1)w.bush(x,27.4,rand(.72,1.23));
    }
    for(const x of [-18,11]){
        for(let i=0;i<22;i++)box(x,.51,27+i*.69,3.39,.31,.665,i%3===0?'#8a6149':'#a77753');
        for(const s of [-1,1]){
            for(let z=27;z<43;z+=3){
                cyl(x+s*1.67,.72,z,.19,1.62,'#74564b');
                cyl(x+s*1.67,1.4,z,.21,.17,'#f1ce93');
                if(z>27)rod([x+s*1.67,1.21,z-3],[x+s*1.67,1.21,z],.054,'#e4c18b');
            }
        }
        lamp(w,x,41.6,3.88,'#657676','#ffd594');
        w.crate(x+.89,28.68,1.05,1.22,1.73,'#8b735b',false);
    }
    for(const [x,z,s,color] of [[-9,37,1.19,'#b94b39'],[3,43,1.36,'#edb245'],[20,36,1,'#297081'],[42,52,1.49,'#ce6940'],[-32,51,1.23,'#57737d']]){
        stone(x,.27,z,4*s,.96*s,1.45*s,color,0,w.solidBatch,true);
        box(x,1.02*s,z,6.06*s,.2*s,2.02*s,'#f1dab2');
        cyl(x,3.85*s,z,.09*s,5.73*s,'#745d4b');
        // Battened cream sail with a contrasting stripe and a pennant.
        for(let i=0;i<16;i++){
            const width=(16-i)*.16*s;
            box(x+width*.5,(1.58+i*.3)*s,z,width,.31*s,.11*s,i===3||i===4?color:'#fff4d1');
        }
        box(x-.66*s,6.29*s,z,1.32*s,.63*s,.14*s,color);
        rod([x,5.94*s,z],[x-2.62*s,s,z],.04*s,'#f1ddbf');
    }
    for(const [x,z] of [[-31,41],[26,51],[0,68],[-49,-19],[58,7]]){
        for(let i=-3;i<=3;i++)stone(x+3*i,.1,z+rand(-3,3),4.6,rand(2,5.5),3.41,'#839793',.63,w.distanceBatch,true);
    }
}

function ruinas(w,{ruinPillar,ruinWall}) {
    const {tree,bush,stone,box,rand}=w;
    foothills(w,['#497c62','#699761','#658e67']);
    // Enclosed reflecting pool. Two fragments of the old colonnade still
    // span the water, broken up by palms and fallen stones.
    water(w,0,34.25,37.5,12.8,'#5a9e8f',['#9dbba1','#77bda6']);
    for(let i=-6;i<=6;i++){
        box(i*3,.31,27.4,2.94,.74,1.03,'#aaa882');
        box(i*3,.31,41,2.94,.74,1.06,'#9b9c75');
    }
    for(const x of [-17,-12,-7,3,8,13,18]){
        const h=x===-7||x===3?2.8:5.5;
        ruinPillar(w,x,36,h,1.51,false);
        if(x===-17||x===8||x===13){
            box(x+2.5,5.94,36,5,.68,1.69,'#b4b68a');
            box(x+2.5,6.35,36,5.14,.18,2.06,'#808d69');
            for(let i=0;i<4;i++)w.ball(x+rand(.12,4.6),5.69,35.13,.46,rand(.4,1.33),.22,'#477446');
        }
    }
    for(const x of [-26,-21,-9,2,16,22,28]){
        tree(x,rand(28.6,31.9),rand(.91,1.4),'palm');
        bush(x-1.4,26.8,1.1);
        bush(x+1.1,26.7,1.44);
        stone(x+.77,.5,27.35,1.66,.89,1.34,'#7f9268',.22);
    }
    for(const x of [-31,0,31]){
        for(let i=0;i<6;i++)box(x,i*.87,45,12-i,1,8-i*.5,i%2?'#858d65':'#ada97d');
        ruinWall(w,x,45,5,1.76,7,false);
    }
    for(const s of [-1,1])for(let i=0;i<10;i++){
        const z=i*5-21;
        stone(s*rand(39,48),.34,z,rand(4,9),rand(4,10),5.1,'#4c7651',rand(0,3),w.distanceBatch,true);
        if(i%2===0)ruinPillar(w,s*38,z,rand(3,6.8),1.74,false);
    }
}

function vulcao(w,{furnace}) {
    const {stone,disc,rand,glowBatch,box,cyl}=w;
    foothills(w,['#5d4652','#594653','#734f54']);
    // Molten channel around a casting workshop. Dark ledges frame the
    // bright seam, with only a narrow hot band visible from ground level.
    for(let i=-8;i<=8;i++){
        const x=i*3.2,z=29+.94*Math.sin(i*.9);
        disc(x,.088,z,4.13,3.28,'#c45432',glowBatch);
        disc(x,.097,z,3.13,1.71,'#fd833d',glowBatch);
        disc(x,.11,z,2.51,.56,'#ffc16a',glowBatch);
        stone(x,rand(.11,.42),26.86,2.38,rand(.96,1.48),1.75,'#493d49',rand(0,1),w.solidBatch,true);
        stone(x,.21,32.6,2.7,rand(1.1,2.38),1.91,'#563f45',rand(0,1),w.solidBatch,true);
    }
    for(const x of [-19,-12,6,13,20])facingGarden(w,furnace,x,37,false);
    for(const x of [-26,-9,3,26]){
        const h=rand(6,11);
        w.taper(x,h/2,41,1.77,.65,h,'#51414a');
        for(let i=1;i<=4;i++)cyl(x,h*i/4,41,1.94-i*.16,.29,'#947365');
        cyl(x,h+.16,41,1,.23,'#ff8a3b',glowBatch);
    }
    for(const z of [35,42]){
        w.rod([-30,3.9,z],[31,3.9,z],.27,'#a86a48');
        for(let i=-29;i<30;i+=6){
            box(i,1.9,z,.39,3.8,.45,'#523f44');
            w.rod([i-.19,3.9,z],[i+.19,3.9,z],.39,'#977668');
        }
    }
    for(let i=-4;i<=4;i++){
        const x=8.2*i;
        stone(x,.63,48,5.4,rand(4.68,8.06),5.74,'#654751',rand(-.71,.83),w.distanceBatch,true);
    }
    // Basalt shelves hide the base of the northern cones. Keep a notch
    // between each group so players can still see the distant lava falls.
    for(const [x,z,h] of [[-21,-32,3.7],[-14,-34,5.3],[-7,-31,2.7],[4,-33,3.4],[13,-34,4.7],[21,-31,2.9]]){
        stone(x,.24,z,3.14,h,2.24,'#57434c',.17,w.distanceBatch,true);
        stone(x-1.9,.13,z+1.23,1.94,h*.52,1.83,'#423743',-.32,w.distanceBatch,true);
        disc(x+.6,.074,z+2.52,3.15,1.58,'#af4531',glowBatch);
        disc(x+.5,.082,z+2.54,2.19,.9,'#ee7b43',glowBatch);
    }
}
function fungos(w,{mushroom}) {
    const {rand,stone,disc,glowBatch,choose}=w;
    const caps=['#509da9','#7364c4','#904da2','#a65587'];
    for(const [x,z,s] of [[-23,35,1.87],[-16,31,1.17],[-7,40,2.41],[2,34,1.52],[14,36,1.96],[21,32,1.32]]){
        mushroom(w,x,z,s,choose(caps),false);
        mushroom(w,x+3.1,z-1.9,s*.43,choose(caps),false);
        stone(x-1.6,.33,z-1.16,2.8,.96,1.48,'#483864',.4,w.solidBatch,true);
    }
    for(let i=-5;i<=5;i++){
        const x=i*4.4,z=29+.7*Math.sin(i*1.6);
        disc(x,.032,z,4.44,2.79,'#478597');
        disc(x,.048,z,3.13,1.89,'#4fbdba');
        disc(x,.076,z,2.94,1.7,'#35738c');
        for(const s of [-1,1]){
            const y=rand(.76,2.45),r=rand(.23,.42);
            w.cyl(x+s*.64,y*.5,26.5,r,y,'#495779',w.solidBatch,0,0,-s*.19);
            w.cone(x+s*(.64+y*.095),y+.39,26.5,r,.99,choose(['#74d9cd','#bf87b3','#6fbedb']),glowBatch);
            stone(x+rand(-2,2),.12,26.4,1.12,.84,.88,'#4e4361',.25);
        }
    }
    for(let i=-4;i<=4;i++)mushroom(w,i*8.65,rand(45,51),rand(1.65,3.24),choose(caps),false,true);
}

function canais(w,{pavilion,bridge,lamp}) {
    const {tree,disc,box,ball,rand,choose}=w;
    foothills(w,['#659669','#8eb37a','#809d6b']);
    water(w,0,30.2,68,5.68,'#58a9a6',['#8bd0bf','#a6d6c9','#6cb9b3']);
    for(let i=-11;i<=11;i++){
        for(const z of [27.24,33.17]){
            if(Math.abs(i)!==9)box(i*3,.18,z,2.94,.43,.47,'#c8b99a');
        }
        if([5,-5,0].includes(i))continue;
        const x=i*3,z=rand(28.22,32.15);
        disc(x,.09,z,.91,.72,'#588755');
        disc(x+.47,.1,z+.24,.6,.52,'#83ab60');
        for(let k=0;k<6;k++){
            const a=k*Math.PI/3;
            ball(x+.18*Math.cos(a),.22,z+.18*Math.sin(a),.16,.16,.16,k%2?'#f6a8c2':'#fcd7ce');
        }
        ball(x,.33,z,.14,.13,.14,'#e5b947');
    }
    w.path([[-38,36],[37,36]],3.54,'#d9bc8e','#b6a074');
    for(const x of [-15,0,15]){
        bridge(w,x,30.2,1.6);
        facingGarden(w,pavilion,x,42,x===0?1.84:1.29,false);
        for(const side of [-1,1])lamp(w,x+side*2.88,26,2.8,'#8f5443','#ffcf81');
    }
    for(let i=-4;i<=4;i++){
        const x=i*7.5+3.75;
        tree(x,rand(39,44),rand(.84,1.48),'round',w.solidBatch,['#d27ba1','#dc8e99','#8cb785']);
        if(i%2===0)tree(x,34.7,1.18,'round',w.solidBatch,['#b6678b','#eea6b8','#dc919f']);
        w.bush(x,25.98,.94,[choose(['#6b956b','#89a849','#c2678b'])]);
    }
    for(const s of [-1,1])for(let j=0;j<6;j++){
        const z=13*j-31;
        w.stone(s*rand(44,50),.25,z,rand(7,12),rand(2,6),8.36,'#7ba378',.4,w.distanceBatch,true);
        tree(s*rand(38,41),z,rand(1.24,1.68),'round',w.solidBatch,['#d5869b','#e5a4ac','#81b484']);
    }
}

function outono(w,{gate,pavilion}) {
    const {box,tree,rand,cyl,glowBatch}=w;
    w.path([[-42,29],[0,29],[42,29]],3.25,'#dabb85','#a48560');
    w.path([[0,28],[0,44]],5,'#c6a17b','#a38056');
    // Lantern walk and a short flight of steps towards the distant shrine.
    for(const z of [30,35,40])gate(w,0,z,z===30?1.47:1.15);
    for(let i=0;i<9;i++)box(0,.1+i*.055,41.05+i*.54,5.42,.21+i*.11,.57,'#95866c');
    facingGarden(w,pavilion,0,48,1.77,false);
    for(let i=0;i<6;i++)for(const s of [-1,1]){
        const x=s*(i*5.27+5.6);
        tree(x,32.6+rand(-1,.88),rand(.97,1.57));
        tree(x+s*1.69,rand(37.54,43.65),rand(1.11,1.82));
        w.bush(x+1,26.16,rand(.76,1.4));
        box(x,1.27,26,.19,2.64,.19,'#89483a');
        box(x,2.65,26,1.64,.16,.23,'#6b4540');
        for(const dx of [-.61,.61]){
            cyl(x+dx,2.09,26,.33,.85,'#f7ae65',glowBatch);
            cyl(x+dx,1.66,26,.28,.14,'#a1533c');
            cyl(x+dx,2.52,26,.27,.12,'#ae613f');
        }
    }
    for(const side of [-1,1]){
        w.path([[side*33,-35],[side*33,30]],2.84,'#d5b675','#b4835d');
        for(let z=-22;z<24;z+=7){
            tree(side*rand(36,38),z,rand(.97,1.72));
            w.stone(side*rand(38,43),.13,z-2.4,3.81,rand(1.68,3.9),4.44,'#99876b',rand(0,3));
        }
    }
}

const surroundings={vila,deserto,neve,neon,farol,ruinas,vulcao,fungos,fazenda,canais,porto,outono};
