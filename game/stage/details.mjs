// Hand-built decorative kits, baked into a few draw calls with the other arena
// meshes. They are deliberately attached to existing collision obstacles or
// kept at ground level, so the tactical shape of every map stays intact.
import * as T from 'three';
import { samambaia, tufo } from './folhagem.mjs';

const PI=Math.PI, TAU=PI*2;
const box=new T.BoxGeometry(), ball=new T.SphereGeometry(1,8,5);
const petal=new T.SphereGeometry(1,6,3);
const cylinder=new T.CylinderGeometry(1,1,1,10), cone=new T.ConeGeometry(1,1,8);
const thinCylinder=new T.CylinderGeometry(1,1,1,5);
const stone=new T.IcosahedronGeometry(1,0);
const torus=new T.TorusGeometry(1,.083,5,20);
const quad=new T.CircleGeometry(1,20);
const ring=new T.RingGeometry(.83,1,20);
const triangle=new T.BufferGeometry();
triangle.setAttribute('position',new T.Float32BufferAttribute([-.5,-.5,0,.5,-.5,0,0,.5,0,0,.5,0,.5,-.5,0,-.5,-.5,0],3));
triangle.computeVertexNormals();
const Y=new T.Vector3(0,1,0);

class Kit {
    constructor(seed,exclude=null,canPlant=()=>true) {
        this.seed=seed;
        this.batches=new Map();
        this.exclude=exclude;
        this.canPlant=canPlant;
    }
    rand(a=0,b=1) {
        this.seed=(Math.imul(this.seed,1664525)+1013904223)>>>0;
        return a+(b-a)*this.seed/4294967296;
    }
    choose(options) { return options[Math.floor(this.rand(0,options.length))]; }
    part(g,p,s,tone,r=[0,0,0],type='solid') {
        if(s.some(v=>v<=0))return;
        if(this.exclude?.(p,s,type))return;
        if(p[1]<.15&&(g===tufo||g===samambaia)
            &&!this.canPlant(p[0],p[2],(g===tufo ? .23 : .60)*Math.max(s[0],s[2])))return;
        if(g===ball&&Math.max(...s)<.20)g=petal;
        const q=r.isQuaternion?r:new T.Quaternion().setFromEuler(new T.Euler(...r,'YXZ'));
        const m=new T.Matrix4().compose(new T.Vector3(...p),q,new T.Vector3(...s));
        const nm=new T.Matrix3().getNormalMatrix(m);
        let batch=this.batches.get(type);
        if(!batch){batch={p:[],n:[],c:[]};this.batches.set(type,batch);}
        const v=new T.Vector3(), c=new T.Color(tone), index=g.index;
        const tint=g.attributes.color,paint=tint&&new T.Color();
        for(let i=0;i<(index?.count??g.attributes.position.count);i++){
            const n=index?.getX(i)??i;
            v.fromBufferAttribute(g.attributes.position,n).applyMatrix4(m);
            batch.p.push(...v.toArray());
            v.fromBufferAttribute(g.attributes.normal,n).applyNormalMatrix(nm);
            batch.n.push(...v.toArray());
            const color=tint?paint.fromBufferAttribute(tint,n).multiply(c):c;
            batch.c.push(color.r,color.g,color.b);
        }
    }
    box(p,s,c,r=[0,0,0],type='solid'){this.part(box,p,s,c,r,type);}
    ball(p,s,c,r=[0,0,0],type='solid'){this.part(ball,p,s,c,r,type);}
    rod(a,b,r,c,type='solid'){
        const A=new T.Vector3(...a),B=new T.Vector3(...b),direction=B.clone().sub(A);
        if(direction.lengthSq()<.00001)return;
        const q=new T.Quaternion().setFromUnitVectors(Y,direction.clone().normalize());
        this.part(r<.042?thinCylinder:cylinder,A.add(B).multiplyScalar(.5).toArray(),[r,direction.length(),r],c,q,type);
    }
    ground(x,z,w,d,c,rotation=0,y=.076) {
        this.box([x,y-.009,z],[w,.018,d],c,[0,rotation,0],'ground');
    }
    disc(x,z,r,d,c,y=.076,type='ground') {
        this.part(quad,[x,y,z],[r,d,1],c,[-PI/2,0,0],type);
    }
    flush(asset,soil) {
        for(const [type,batch] of this.batches) {
            const g=new T.BufferGeometry();
            for(const [attr,value] of [['position',batch.p],['normal',batch.n],['color',batch.c]])
                g.setAttribute(attr,new T.Float32BufferAttribute(value,3));
            const material=type==='light'?new T.MeshBasicMaterial():new T.MeshStandardMaterial();
            const motion={casts:type==='solid'};
            if(type==='trail')motion.soil=soil+1;
            asset.add(g,new T.Matrix4(),material,motion);
        }
    }
}
function face(k,x,z,ry=0) {
    const a=Math.sin(ry),b=Math.cos(ry);
    const p=(u,y,d)=>[x+u*b+d*a,y,z-u*a+d*b];
    const part=(geom,u,y,d,w,h,l,c,r=0,type='solid')=>
        k.part(geom,p(u,y,d),[w,h,l],c,[0,ry,r],type);
    return {
        p,
        box:(u,y,d,w,h,l,c,r=0,type='solid')=>part(box,u,y,d,w,h,l,c,r,type),
        disc:(u,y,d,w,h,c,type='solid')=>part(quad,u,y,d,w,h,1,c,0,type),
        ring:(u,y,d,w,h,c,type='solid')=>part(ring,u,y,d,w,h,1,c,0,type),
        tri:(u,y,d,w,h,c,r=0,type='solid')=>part(triangle,u,y,d,w,h,1,c,r,type),
        rod:(u,v,u2,v2,d,r,c,type='solid')=>k.rod(p(u,v,d),p(u2,v2,d),r,c,type),
    };
}
function sides(k,o) {
    return [
        [face(k,o.x,o.z+o.d/2,0),o.w],
        [face(k,o.x,o.z-o.d/2,PI),o.w],
        [face(k,o.x+o.w/2,o.z,PI/2),o.d],
        [face(k,o.x-o.w/2,o.z,-PI/2),o.d],
    ];
}
const has=(world,x,z)=>world.obstacles.find(o=>o.x===x&&o.z===z);
const safeGround=(world,x,z,r=.16)=>![...world.obstacles,...(world.excluded??[])].some(o=>Math.abs(x-o.x)<o.w/2+r&&Math.abs(z-o.z)<o.d/2+r);
function bolt(f,x,y,d,c='#92795b') {f.disc(x,y,d,.031,.031,c);}
function frame(f,x,y,w,h,trim,depth=.045,material='#485f70') {
    f.box(x,y,depth,w+.13,h+.15,.08,trim);
    f.box(x,y,depth+.052,w,h,.039,material);
    for(const side of [-1,1]){
        f.box(x+side*w/2,y,depth+.083,.075,h+.13,.08,trim);
        f.box(x,y+side*h/2,depth+.083,w+.1,.072,.08,trim);
    }
    f.box(x,y,depth+.082,.033,h,.048,trim);
    f.box(x,y,depth+.082,w,.035,.048,trim);
    f.box(x,y-h/2-.09,depth+.09,w+.25,.12,.22,trim);
}
function awning(f,x,y,w,cloth,cream) {
    for(let i=0;i<5;i++){
        const p=x+(i-2)*w/5;
        f.box(p,y,.20,w/5+.012,.075,.33,i%2?cloth:cream);
        f.tri(p,y-.09,.36,w/5,.22,i%2?cloth:cream,PI);
    }
}
function shutter(f,x,y,w,h,c,trim) {
    f.box(x,y,.105,w,h,.075,c);
    for(let j=1;j<5;j++)f.box(x,y-h/2+j*h/5,.151,w*.82,.022,.026,trim);
    for(const v of [-.35,.35])f.box(x,y+v*h,.154,w+.01,.055,.036,trim);
}
function door(f,h=1.72,wood='#806454',trim='#d9c298',d=.074,x=0) {
    f.box(x,h/2,d,.87,h+.10,.12,trim);
    f.box(x,h/2,d+.071,.7,h,.06,wood);
    for(let j=-2;j<=2;j++)f.box(x+j*.115,h*.46,d+.108,.018,h*.83,.018,'#58493f');
    for(const side of [-1,1]){
        f.box(x,h*(side===1?.20:.82),d+.12,.69,.09,.032,trim);
        f.box(x-.28,h*(side===1?.25:.75),d+.13,.12,.05,.026,'#655e50');
    }
    f.disc(x+.25,h*.51,d+.151,.04,.04,'#eac47a');
    f.box(x,.075,d+.13,1.02,.15,.20,trim);
}
function pictogram(f,x,y,r,d,kind,c,back='#544c3f') {
    f.disc(x,y,d,r,r,back);
    f.ring(x,y,d+.015,r*.94,r*.94,c);
    const z=d+.025;
    switch(kind){
        case 'leaf':
            f.rod(x-r*.46,y-r*.37,x+r*.41,y+r*.36,z,r*.058,c);
            f.tri(x-r*.05,y+r*.05,z,r*.70,r*.61,c,-.68);
            break;
        case 'bolt':
            f.tri(x+r*.06,y+r*.19,z,r*.72,r*.78,c,-.26);
            f.tri(x-r*.08,y-r*.19,z,r*.72,r*.78,c,PI-.26);
            break;
        case 'fish':
            f.disc(x-r*.08,y,z,r*.47,r*.25,c);
            f.tri(x+r*.45,y,z,r*.45,r*.51,c,PI/2);
            f.disc(x-r*.28,y+r*.05,z+.009,r*.055,r*.055,back);
            break;
        case 'anchor':
            f.ring(x,y+r*.43,z,r*.13,r*.13,c);
            f.rod(x,y+r*.31,x,y-r*.45,z,r*.051,c);
            f.rod(x-r*.31,y+r*.12,x+r*.31,y+r*.12,z,r*.044,c);
            for(const s of [-1,1]){
                f.rod(x,y-r*.43,x+s*r*.38,y-r*.2,z,r*.05,c);
                f.tri(x+s*r*.39,y-r*.18,z,r*.22,r*.23,c,0);
            }
            break;
        case 'mountain':
            f.tri(x-r*.19,y-r*.06,z,r*.74,r*.87,c,0);
            f.tri(x+r*.28,y-r*.15,z,r*.51,r*.64,c,0);
            break;
        case 'sun':
            f.disc(x,y,z,r*.29,r*.29,c);
            for(let i=0;i<8;i++){const a=i*TAU/8;f.rod(x+Math.cos(a)*r*.37,y+Math.sin(a)*r*.37,x+Math.cos(a)*r*.67,y+Math.sin(a)*r*.67,z,r*.041,c);}
            break;
        case 'cargo':
            f.box(x,y,z,r*.8,r*.62,.024,c);
            f.rod(x-r*.4,y-r*.31,x+r*.4,y+r*.31,z+.02,r*.045,back);
            f.rod(x-r*.4,y+r*.31,x+r*.4,y-r*.31,z+.02,r*.045,back);
            break;
        case 'flower':
            for(let i=0;i<5;i++){const a=i*TAU/5;f.disc(x+Math.sin(a)*r*.26,y+Math.cos(a)*r*.26,z,r*.23,r*.23,c);}
            f.disc(x,y,z+.017,r*.15,r*.15,back);
            break;
    }
}
function crateDetails(k,o,map) {
    const [front,back,left,right]=sides(k,o).map(s=>s[0]);
    const h=o.h;
    // Slat seams, dark nail heads and recessed boards all stay on the crate.
    for(const [f,w] of sides(k,o)){
        for(let j=1;j<4;j++)f.box(-w*.43+j*w*.22,h*.5,.012,.018,h*.73,.014,'#76583f');
        for(const x of [-w*.39,w*.39])for(const y of [.115,h-.115])bolt(f,x,y,.081,'#493e32');
    }
    if(map==='farol'||map==='porto'){
        for(let j=0;j<4;j++)k.part(torus,[o.x,o.h+.04+j*.015,o.z],[o.w*.25+j*.018,o.w*.25+j*.018,o.w*.25],[ '#bca27a','#e1caa1'][j%2],[-PI/2,0,0]);
        pictogram(back,0,h*.55,Math.min(.28,h*.25),.06,map==='farol'?'fish':'cargo','#e9dbbf','#6e736a');
    }else if(map==='neve'){
        for(const x of [-.20,.20]) {
            k.box([o.x+x,o.h+.036,o.z],[.13,.055,o.d*.78],'#987858',[0,.15,0]);
            k.box([o.x+x,o.h+.07,o.z+.11],[.145,.06,.23],'#c39059',[0,.15,0]);
        }
    }else{
        pictogram(back,0,h*.52,Math.min(h,o.w)*.23,.055,'leaf','#ead7a1','#916137');
    }
}

function cottageDetails(k,o,h,flavor) {
    const alpine=flavor==='neve',marine=flavor==='farol';
    const trim=alpine?'#a98c77':marine?'#e4d7b7':'#e8cf9f';
    const wood=alpine?'#866651':marine?'#658489':'#9d7355';
    const shutterTone=marine?'#7ba8a6':alpine?'#96765e':'#71a59a';
    const s=sides(k,o);
    // The source furnished the sunny façade. Furnish the rear as a real
    // second entrance and balance the side windows the player strafes past.
    const [back,w]=s[1];
    door(back,Math.min(1.74,h*.65),wood,trim);
    for(const a of [-1,1]){
        const x=a*w*.31,y=h*.60;
        frame(back,x,y,.74,.78,trim,.045,alpine?'#667c86':'#55798a');
        shutter(back,x+a*.53,y,.20,.91,shutterTone,wood);
        if(!alpine){
            back.box(x,y-.48,.21,.88,.18,.22,marine?'#936b54':'#a47353');
            for(let i=0;i<5;i++){
                const p=back.p(x-.32+i*.16,y-.29,.22);
                k.ball(p,[.09,.10,.09],k.choose(['#f9d879','#e68d80','#f0a8ab']));
                k.ball([p[0],p[1]-.08,p[2]],[.11,.065,.13],'#7fa35b');
            }
        } else back.box(x,y+.49,.12,1.02,.10,.29,'#f1f7fa');
    }
    pictogram(back,0,h*.64+.30,.24,.09,marine?'fish':alpine?'mountain':'leaf',trim,wood);
    for(const [f,w] of s.slice(2)){
        f.box(0,.19,.05,w+.05,.28,.10,alpine?'#8eaaa8':'#bd9e79');
        for(const a of [-1,1]){
            f.box(a*w*.43,h*.49,.028,.10,h*.87,.06,trim);
            f.box(a*w*.40,.24,.052,.23,.17,.13,wood);
        }
        f.box(0,h-.15,.042,w,.11,.09,wood);
        // Breaking up the broad gable plaster with exposed timber masonry.
        if(alpine){
            for(let y=.39;y<h-.25;y+=.34)f.box(0,y,.003,w*.93,.022,.018,'#9c7158');
        }else{
            for(let row=0;row<3;row++)for(let i=0;i<5;i++){
                let u=-w*.44+i*w*.215+(row%2)*.08;
                f.box(u,.44+row*.13,.026,.23,.065,.038,k.choose(['#dbc29a','#ccb195','#e1c9a5']));
            }
        }
    }
    // Side-mounted gutter pipe on the rear corner.
    const a=back.p(w*.46,h-.10,.16),b=back.p(w*.46,.31,.16);
    k.rod(a,b,.038,alpine?'#81766a':marine?'#6f8b88':'#976f52');
    for(let i=0;i<3;i++)back.box(w*.46,.48+i*h*.27,.12,.12,.043,.14,'#aa9071');
}

function groundChain(k,world,points,width,palette,style='tiles') {
    if(world.garden)return; // Guardiões has its own paving between the core and each gate.
    for(let j=0;j<points.length-1;j++){
        const [x,z]=points[j],[a,b]=points[j+1],dx=a-x,dz=b-z,length=Math.hypot(dx,dz);
        const angle=Math.atan2(dx,dz),nx=dz/length,nz=-dx/length;
        for(let i=.3;i<length;i+=style==='rail'?1.15:1.02)for(const sign of [-1,1]){
            const u=x+dx*i/length+nx*width*.46*sign,v=z+dz*i/length+nz*width*.46*sign;
            if(!safeGround(world,u,v,.28))continue;
            const c=k.choose(palette);
            if(style==='rail'){
                k.ground(u,v,.055,.85,c,angle,.085);
                k.ground(u,v,.34,.065,palette[0],angle,.078);
            }else if(style==='leaf'){
                k.part(triangle,[u,.081,v],[.16,.28,1],c,[-PI/2,k.rand(-PI,PI),0],'ground');
            }else{
                k.ground(u,v,.21,k.rand(.25,.58),c,angle+k.rand(-.10,.10),.078);
                if(k.rand()<.33)k.ground(u+nx*.18*sign,v+nz*.18*sign,.092,.12,palette[0],angle,.078);
            }
        }
    }
}
function cover(k,x,z,shape='round',tone='#697b79'){
    if(shape==='round'){
        k.disc(x,z,.43,.43,'#414e4f',.079);
        k.disc(x,z,.37,.37,tone,.081);
        for(let i=0;i<6;i++)k.ground(x,z-.25+i*.10,.58-Math.abs(2.5-i)*.10,.025,'#435151',0,.088);
        for(const a of [-1,1])k.disc(x+a*.27,z,.035,.035,'#adb9aa',.088);
    }else{
        k.ground(x,z,.72,.83,'#343b48',0,.079);
        k.ground(x,z,.65,.75,tone,0,.081);
        for(let i=0;i<6;i++)k.ground(x,z-.29+i*.117,.53,.038,'#363f48',0,.084);
    }
}
function rug(k,x,z,ry,palette){
    for(let j=0;j<7;j++)k.ground(x,z+(j-3)*.11,1.34,.106,palette[j%palette.length],ry,.081);
    for(const a of [-1,1])k.ground(x+a*.62,z,.045,.80,palette[0],ry,.087);
}
function miniFlower(k,x,z,y,c,h=.22){
    if(y<.15&&!k.canPlant(x,z,.14))return;
    k.rod([x,y<.15?-.067:y,z],[x+.025,y+h,z],.016,'#638b4f');
    k.part(petal,[x+.06,y+h*.50,z],[.07,.022,.035],'#90bc61',[0,.4,.4]);
    for(let i=0;i<5;i++){let a=TAU*i/5;k.part(petal,[x+.025+Math.sin(a)*.055,y+h,z+Math.cos(a)*.055],[.046,.026,.043],c);}
    k.part(petal,[x+.025,y+h+.021,z],[.032,.021,.032],'#e6bc58');
}
function planterDetails(k,o,c='#c6b494'){
    for(const [f,w] of sides(k,o)){
        for(let j=1;j<Math.ceil(w/.34);j++){
            const x=-w*.5+j*.34;
            f.box(x,.31,.016,.032,.38,.027,'#9a825f');
            f.box(x,.12,.036,.20,.042,.045,c);
        }
        f.box(0,.08,.026,w,.14,.045,c);
    }
    const rows=Math.ceil(o.w/.28);
    for(let i=0;i<rows;i++){
        const x=o.x-o.w*.42+i*o.w*.84/rows;
        const z=o.z+(i%2?-.22:.22);
        k.ball([x,.746,z],[.14,.064,.15],'#6b6541');
        k.ball([x,.81,z],[.12,.115,.15],k.choose(['#689746','#8cb450','#517e43']));
        miniFlower(k,x,z,.76,k.choose(['#f7d785','#f5b0b4','#fc9271','#f1d2bc']),.18+k.rand(0,.22));
    }
}
function flagstonePath(k,world,points,width,palette){
    if(world.garden)return;
    let serial=0;
    for(let j=0;j<points.length-1;j++){
        const [x,z]=points[j],[a,b]=points[j+1],dx=a-x,dz=b-z,d=Math.hypot(dx,dz);
        const nx=dz/d,nz=-dx/d,angle=Math.atan2(dx,dz);
        for(let i=.3;i<d-.2;i+=.72){
            if(Math.hypot(x+dx*i/d,z+dz*i/d)<3.3)continue;
            for(let row=0;row<5;row++){
                // Broken, staggered paving leaves some of the original packed earth exposed.
                if(k.rand()<.20)continue;
                const side=(row-2)*width*.175,shift=(row%2)*.29;
                const px=x+dx*(i+shift)/d+nx*side,pz=z+dz*(i+shift)/d+nz*side;
                if(safeGround(world,px,pz,.35)){
                    const tone=palette[(serial++)%palette.length];
                    k.ground(px,pz,width*.156,k.rand(.46,.65),tone,angle+k.rand(-.035,.035),.084+row*.0001);
                }
            }
        }
    }
}
function lampDetails(k,x,z,h,tone,kind='regular'){
    const center=[x+.38,h-.19,z],w=.33,d=.33;
    for(const a of [-1,1])for(const b of [-1,1]){
        const xx=center[0]+a*.16,zz=center[2]+b*.16;
        k.rod([xx,h-.31,zz],[xx,h-.055,zz],.019,tone);
    }
    k.box([center[0],h-.30,center[2]],[w+.034,.074,d+.034],tone);
    k.box([center[0],h+.015,center[2]],[w+.11,.055,d+.09],tone);
    k.part(cone,[center[0],h+.10,center[2]],[.20,.17,.20],tone);
    k.ball([center[0],h+.20,center[2]],[.050,.050,.050],kind==='neon'?'#a6f1e4':'#d7ba7c');
    k.rod([x,h-.59,z],[x+.29,h-.23,z],.038,tone);
    for(let i=0;i<3;i++)k.part(torus,[x,.22+i*.085,z],[.105,.105,.105],tone,[-PI/2,0,0]);
}
function village(k,world,id) {
    const specs=id==='vila'?[[-9,-15,2.95],[10,-16,2.95],[-15,0,2.95],[16,1,2.95],[-11,9,2.95],[12,10,2.95],[-7,19,2.95],[8,20,2.95]]:
        id==='neve'?[[-9,-12,3.2],[11,-12,3.35],[-15,6,2.8],[13,15,3],[6,13,2.6],[-7,13,2.7]]:
        [[-9,-15,2.8],[13,-13,3.15],[-15,1,2.55],[9,17,2.7],[-11,16,2.65]];
    for(const [x,z,h] of specs){const o=has(world,x,z);if(o)cottageDetails(k,o,h,id);}
    for(const o of world.obstacles){
        if(o.w<1.8&&o.d<1.6&&o.h<1.5&&o.h>.9)crateDetails(k,o,id);
        if(id==='vila'&&o.d===.85&&o.h===.82)planterDetails(k,o);
    }
    if(id==='vila'){
        flagstonePath(k,world,[[0,-25],[0,25]],3.70,['#d2bd95','#deca9f','#cbb890','#dfcca3','#d5c29a']);
        groundChain(k,world,[[0,-24],[0,24]],4.6,['#bda884','#d9c19a','#cab493']);
        groundChain(k,world,[[-24,-8],[-15,-8],[-6,-4],[5,-4],[13,-8],[24,-8]],3.05,['#bda884','#d9c19a','#cab493']);
        for(const x of [-4.65,4.65])for(const z of [-10,2,12])lampDetails(k,x,z,2.9,'#65756b');
        // A planted border between the lane and lawn, with patches of dark soil,
        // soft gravel and a varied selection of low flowers.
        for(const side of [-1,1])for(let z=-23;z<23;z+=2.8){
            if(Math.abs(z)<6.0)continue;
            const x=side*(3.20+k.rand(-.18,.24));
            if(!safeGround(world,x,z,.55))continue;
            k.disc(x,z,.41,.61,'#7b9c4f',.025);
            k.disc(x,z,.25,.48,'#9aac62',.028);
            for(let i=0;i<5;i++)miniFlower(k,x+k.rand(-.27,.27),z+k.rand(-.45,.45),.034,k.choose(['#f6ca59','#f79481','#f1e7c4','#ed91ab']),k.rand(.12,.25));
        }
        for(let i=0;i<70;i++){
            const x=k.rand(-23,23),z=k.rand(-23,23);
            if(Math.abs(x)>3.3&&safeGround(world,x,z,.45)){
                k.disc(x,z,k.rand(.18,.56),k.rand(.19,.40),'#91bc5c',.004);
                for(let j=0;j<3;j++){
                    const h=k.rand(.31,.56);
                    k.part(tufo,[x+.11*(j-1),0,z+k.rand(-.10,.10)],[.49,h,.46],
                        k.choose(['#689e42','#a7cb63','#7db34a']),[0,j,.1*(j-1)],'ground');
                }
            }
        }
        // Distinct shop emblems and rain gutters distinguish the front elevations
        // while preserving the existing hand-painted houses.
        for(let i=0;i<specs.length;i++){
            const [x,z,h]=specs[i],o=has(world,x,z);
            if(!o)continue;
            const f=sides(k,o)[0][0],kind=['leaf','flower','sun','fish'][i%4];
            f.box(0,h*.75,.13,.64,.49,.10,['#9f674d','#69968d','#b08a54','#967458'][i%4]);
            pictogram(f,0,h*.75,.21,.19,kind,'#f4dfac','#755647');
            const u=o.w*.45;
            k.rod(f.p(u,h-.11,.15),f.p(u,.32,.15),.038,'#967856');
            for(let j=0;j<3;j++)f.box(u,.49+j*.95,.13,.12,.045,.13,'#c29b73');
        }
        for(const [x,z] of [[-3,-11],[3,-11],[-3,11],[3,11],[-8,-6],[9,8]]){
            if(!safeGround(world,x,z,.42))continue;
            for(let i=0;i<4;i++)miniFlower(k,x+(i-1.5)*.16,z+k.rand(-.15,.15),.03,k.choose(['#ffc96d','#ee9789','#f4d3dd']),k.rand(.12,.26));
        }
    }else if(id==='neve'){
        groundChain(k,world,[[-6,-24],[-3,-17],[0,-7],[3,12],[2,24]],4.4,['#b1c9d4','#d9ecf1','#c4d7dd']);
        for(const x of [-18,18])for(let i=0;i<4;i++)lampDetails(k,x,-17+i*11,2.8,'#657a82');
        for(let i=0;i<40;i++){
            const x=k.rand(-21,21),z=k.rand(-21,21);
            if(safeGround(world,x,z,.3)){
                const a=k.rand(-1,1);
                k.ground(x,z,.13,.30,'#c0d5e2',a,.078);
                k.ground(x+.17,z-.21,.14,.30,'#c5dce7',a,.078);
            }
        }
    }else{
        flagstonePath(k,world,[[4,-24],[2,-13],[-1,1],[-4,9],[-8,24]],3.2,['#d0c2a4','#c7ba99','#d8cbb0','#c1b394']);
        groundChain(k,world,[[4,-24],[2,-13],[-1,1],[-4,9],[-8,24]],4.2,['#b9aa8f','#dacaac','#bcbfa5']);
        for(const x of [-5,5])for(const z of [-18,-6,8,19])lampDetails(k,x,z,2.65,'#6f8583');
        for(const [x,z] of [[-5,-17],[5,-6],[-5,8],[5,19]])if(safeGround(world,x,z,.5))cover(k,x+.55,z,'round','#899b9a');
    }
}

function desert(k,world){
    for(const [x,z,_,__,h] of [[-13,-8,5,5,3.4],[-17,-1,4.1,4.7,2.5],[10,-16,4.7,4.8,3.3],[16,2,4.6,4.8,3.5],[-10,15,4.7,4.3,3.4],[8,15,3.2,4,2.9],[7,1,3.3,3,2.5]]){
        const o=has(world,x,z);if(!o)continue;
        const [back,w]=sides(k,o)[1], shade='#a77753',trim='#e5c18b';
        door(back,1.57,'#9b7654',trim,.05);
        back.disc(0,1.54,.065,.43,.42,trim);
        back.disc(0,1.54,.079,.32,.32,'#7f6c54');
        for(const a of [-1,1]){
            const u=a*w*.32;
            frame(back,u,h*.62,.55,.70,trim,.045,'#668589');
            for(let j=-1;j<=1;j++)back.box(u+j*.15,h*.62,.135,.039,.69,.044,'#ba8c61');
        }
        for(const [f,s] of sides(k,o)){
            f.box(0,h-.23,.072,s*.89,.09,.08,'#c69567');
            for(let i=0;i<Math.floor(s/.55);i++){
                const u=-s*.42+i*.55;
                f.tri(u,h-.42,.075,.21,.18,'#f2d7a5',PI);
                f.box(u,.18,.02,.34,.11,.066,shade);
            }
            for(let i=0;i<3;i++)f.box(-s*.45,.4+i*.16,.025,.27,.079,.05,'#e2b17c');
        }
    }
    for(const [x,z] of [[-5,-9],[9,-3],[-12,-16],[-19,7],[16,8],[-4,16]]){
        const o=has(world,x,z);if(!o)continue;
        const [front,w]=sides(k,o)[0];
        // Woven carpets, stacked bowls, spice bowls and bottles on the trading counter.
        for(let j=0;j<9;j++)front.box(0,.29+j*.064,.031,.92,.062,.034,['#a65442','#e3aa5e','#ded1a1','#6c8b8a'][j%4]);
        for(const a of [-1,1])front.box(.43*a,.53,.058,.035,.57,.025,'#f2d89c');
        for(let i=0;i<4;i++){
            const xx=x-.94+i*.58, zz=z-.47;
            k.part(cylinder,[xx,1.245,zz],[.16,.26,.16],['#ba8251','#71979a','#d9ac61','#9b5d42'][i]);
            k.part(cylinder,[xx,1.40,zz],[.11,.075,.11],'#e7ca8b');
            k.part(torus,[xx,1.44,zz],[.107,.107,.107],'#6b6351',[-PI/2,0,0]);
        }
        for(let i=0;i<5;i++)k.ball([x-.93+i*.13,1.18,z+.65],[.065,.065,.07],k.choose(['#c95a46','#efa94f','#a8b65b']));
        pictogram(front,w*.36,.73,.16,.075,'sun','#efd09a','#9f6148');
    }
    groundChain(k,world,[[4,-24],[2,-18],[-1,-5],[-3,9],[5,24]],3.7,['#cba574','#b9895e','#f0c893']);
    for(const x of [-17,17])for(let i=0;i<4;i++)lampDetails(k,x,-18+i*12,2.6,'#79654b');
    for(const o of world.obstacles)if(o.w<1.5&&o.d<1.3&&o.h>1)crateDetails(k,o,'deserto');
    for(const [x,z] of [[-7,3],[7,4],[-14,-4],[12,10]])if(safeGround(world,x,z,.75))rug(k,x,z,0,['#a96c51','#c98a6a','#e1bb84','#7f9790']);
}

function neon(k,world){
    for(const o of world.obstacles){
        if(o.h>4){
            const [front,back,left,right]=sides(k,o);
            for(const [f,w] of [back,left,right]){
                f.box(0,.91,.06,w*.81,1.68,.07,'#333c55');
                f.box(0,.17,.095,w*.83,.15,.10,'#73869a');
                f.box(0,1.79,.11,w*.83,.14,.12,'#566a81');
                for(const a of [-1,1]){
                    const u=a*w*.35;
                    f.box(u,1.00,.114,.14,1.49,.12,'#708198');
                    f.box(u,1.00,.181,.036,1.23,.025,a>0?'#df7edb':'#69e1e6',0,'light');
                }
                for(let j=0;j<4;j++){
                    const u=-w*.28+j*w*.185;
                    f.box(u,.92,.113,w*.168,.94,.065,'#48586d');
                    f.box(u,1.09,.153,w*.131,.43,.018,k.choose(['#6d8ca4','#785d91','#4d8c9b']));
                    f.box(u,.60,.154,w*.096,.046,.022,'#7186a1');
                }
                // Street-level overhead service grilles.
                f.box(0,2.15,.072,w*.65,.42,.075,'#373f50');
                for(let j=0;j<8;j++)f.box(0,1.99+j*.045,.12,w*.57,.025,.038,'#74889e');
                pictogram(f,0,2.67,.38,.139,'bolt','#86dfe5','#4d5671');
                f.ring(0,2.67,.160,.41,.41,'#e38ee0','light');
            }
            const [f,w]=front;
            // Backlit entry and a different pictogram storefront on each tower.
            f.box(0,.82,.18,w*.47,1.48,.14,'#374a60');
            f.box(0,.82,.26,w*.38,1.31,.06,'#5a738d');
            f.box(0,.82,.30,.045,1.32,.06,'#8ea4b5');
            f.box(0,1.55,.31,w*.44,.084,.06,'#77d4de',0,'light');
            f.box(0,2.23,.18,w*.59,.50,.12,'#35465b');
            const theme=o.x>0?'#e58add':'#80e6e7';
            f.box(0,2.46,.252,w*.52,.043,.043,theme,0,'light');
            f.box(0,2.00,.252,w*.52,.043,.043,theme,0,'light');
            pictogram(f,0,2.23,.20,.265,o.z<0?'bolt':'leaf',theme,'#444c65');
            f.box(-w*.29,.68,.13,.45,1.14,.10,'#3c455d');
            f.box(-w*.29,.68,.19,.33,.88,.035,'#759aaa');
            for(let i=0;i<4;i++)f.box(-w*.29,.31+i*.17,.216,.24,.054,.035,'#39495e');
            f.box(-w*.29,1.065,.21,.16,.078,.024,'#72f1c6',0,'light');
        }else if(o.w===1.7){
            for(const [f,w] of sides(k,o)){
                f.box(0,.65,.05,w*.63,.47,.08,'#343b51');
                for(let i=0;i<5;i++)f.box(0,.47+i*.075,.104,w*.54,.045,.043,'#76819b');
                f.box(w*.39,.20,.105,.10,.10,.07,'#9de4dc',0,'light');
            }
        }
    }
    groundChain(k,world,[[0,-25],[0,25]],6.5,['#738397','#608299','#9d86a4'],'rail');
    for(const x of [-5,5,-20,20])for(let z=-21;z<=21;z+=10)lampDetails(k,x,z,3.6,'#607f91','neon');
    // Broken highlights on the damp asphalt imply the colored signs above.
    for(let i=0;i<46;i++){
        const z=k.rand(-22,22),x=k.choose([-1,1])*k.rand(3.45,11.0);
        if(!safeGround(world,x,z,.32))continue;
        const c=k.choose(['#4f5e77','#525873','#625774','#625d77','#445c70']);
        k.disc(x,z,.29,k.rand(.43,1.05),c,.063);
        for(let j=0;j<3;j++)k.ground(x+j*.08,z+k.rand(-.2,.2),.037,k.rand(.16,.51),k.choose(['#6c809b','#9873a5','#7777a0']),.07,.071);
    }
    for(let z=-19;z<20;z+=5.7){
        for(const x of [-2.23,2.23])if(safeGround(world,x,z,.5))cover(k,x,z,'square','#687287');
        for(const x of [-4.7,4.7])if(safeGround(world,x,z,.5)){
            for(let i=0;i<3;i++)k.ground(x+.14*(i-1),z+.11*i,.10,.53,['#6c788e','#7d6a8a','#7a8197'][i],.31,.07);
        }
    }
}

function ruins(k,world){
    const sand=['#a1a485','#c5be9d','#8f9478'];
    for(const o of world.obstacles){
        if(o.h<1.4)continue;
        const pillar=o.w<1.7&&o.d<1.7;
        for(const [f,w] of sides(k,o)){
            if(pillar){
                f.box(0,.94,.048,w*.70,.50,.075,'#969a7f');
                f.box(0,.94,.094,w*.57,.40,.034,'#c8c3a3');
                f.tri(0,.94,.116,.31,.34,'#929679',0);
                f.disc(0,.86,.127,.075,.075,'#e0d4ae');
                f.box(0,o.h-.38,.045,w*.76,.12,.085,'#c5be9c');
                for(const a of [-1,1])f.box(a*w*.30,1.47,.034,.055,.51,.05,'#a09d7f');
            }else if(w>1.5){
                // Repaired carved stone band on the broad surviving walls.
                const y=Math.min(1.34,o.h*.63);
                f.box(0,y,.062,w*.76,.25,.073,'#958f77');
                for(let i=0;i<Math.floor(w/.51);i++){
                    const u=-w*.34+i*.48;
                    if(u>w*.34)break;
                    f.tri(u,y,.111,.20,.17,'#d8cba5',i%2?PI:0);
                    f.disc(u,y+.065*(i%2?1:-1),.115,.027,.027,'#7a856c');
                }
            }
            if(w>.8){
                const x=w*.29;
                let last=f.p(x,Math.min(o.h-.12,2.22),.055);
                for(let j=1;j<7;j++){
                    const y=last[1]-.21,u=x+.11*Math.sin(j*1.3+o.x);
                    const next=f.p(u,y,.077);
                    k.rod(last,next,.026,'#62844c');
                    const leaf=f.p(u+(j%2?.1:-.1),y+.07,.108);
                    k.ball(leaf,[.11,.056,.075],k.choose(['#539b60','#83aa69','#47835a']),[.3,o.x,.65*(j%2?1:-1)]);
                    last=next;
                }
            }
        }
    }
    groundChain(k,world,[[0,-24],[0,24]],3.9,sand);
    groundChain(k,world,[[-23,0],[-11,0],[0,-2],[11,-3],[23,-3]],2.8,sand);
    for(let i=0;i<26;i++){
        const x=k.rand(-21,21),z=k.rand(-21,21);
        if(safeGround(world,x,z,.27)&&Math.abs(x)>3){
            k.part(stone,[x,.06,z],[.16,.08,.13],k.choose(sand),[0,k.rand(0,TAU),0],'ground');
            k.ground(x+.15,z,.14,.16,'#829962',.4,.029);
        }
    }
}

function forge(k,world){
    for(const o of world.obstacles){
        if(o.w<3.2||o.h<4)continue;
        const [front,back,left,right]=sides(k,o).map(s=>s[0]);
        for(const f of [back,left,right]){
            f.box(0,1.42,.05,1.89,2.24,.11,'#514950');
            f.box(0,1.42,.12,1.63,1.98,.11,'#8c7768');
            f.box(0,1.48,.19,1.38,1.47,.03,'#5c5355');
            for(const a of [-1,1])for(const y of [.55,2.28])bolt(f,a*.75,y,.19,'#d3ae79');
            f.box(0,1.09,.23,1.15,.58,.09,'#3e3945');
            for(let j=0;j<5;j++)f.box(0,.86+j*.115,.29,1.03,.048,.048,'#b58b6c');
            f.disc(-.36,1.98,.255,.27,.27,'#443c43');
            f.disc(-.36,1.98,.27,.21,.21,'#d5c1a2');
            f.rod(-.36,1.98,-.23,2.09,.29,.016,'#8f543e');
            f.disc(.37,1.98,.28,.12,.12,'#ffc070','light');
            f.ring(.37,1.98,.30,.15,.15,'#b27951');
            f.rod(-.87,.39,-.87,2.72,.22,.073,'#b5987b');
            f.rod(.88,.39,.88,2.72,.22,.073,'#b5987b');
            for(const a of [-1,1])f.box(a*.87,2.42,.22,.15,.15,.16,'#5c5150');
        }
        for(const a of [-1,1]){
            front.box(a*.95,1.03,.206,.21,1.88,.15,'#ad8261');
            for(const y of [.29,.67,1.39,1.83])bolt(front,a*.95,y,.29,'#e3bd91');
        }
        for(let j=0;j<6;j++)front.box(-.65+j*.26,.30,.20,.17,.09,.03,j%2?'#c0a36b':'#4b474a',.35);
    }
    groundChain(k,world,[[6,-24],[2,-15],[0,-3],[-4,7],[-5,24]],4.1,['#b09979','#594e4e','#9e7262']);
    for(let z=-22;z<23;z+=4.6)for(const x of [-20.8,20.8])if(safeGround(world,x,z,.5)){
        k.ground(x,z,.72,.9,'#594e52',0,.081);
        for(let i=0;i<5;i++)k.ground(x,z+(i-2)*.15,.67,.047,'#b18c6d',0,.091);
    }
}

function fungi(k,world){
    const spec=[[-12,-2,1.25],[12,1,1.25],[-7,-12,1.05],[10,-14,1.1],[-10,13,1.05],[15,13,.89],[-17,-8,.9],[18,-15,.95]];
    for(const [x,z,s] of spec){
        if(!has(world,x,z))continue;
        for(let i=0;i<11;i++){
            const a=TAU*i/11,d=.36*s;
            const p=[x+Math.cos(a)*d,.30*s,z+Math.sin(a)*d];
            const q=[x+Math.cos(a)*d*.86,1.38*s,z+Math.sin(a)*d*.86];
            k.rod(p,q,.018*s,i%2?'#a48ba5':'#d0a5bf');
            for(let j=0;j<3;j++){
                const h=(.45+j*.48)*s,rad=d*(1-j*.09);
                k.ball([x+Math.cos(a)*rad,h,z+Math.sin(a)*rad],[.037*s,.05*s,.035*s],i%2?'#e2b4eb':'#a6eee8',[0,0,0],'light');
            }
        }
        const r=1.66*s,h=2.9*s;
        for(let j=0;j<12;j++){
            const a=TAU*j/12;
            const p=[x+Math.cos(a)*r*.65,h*.79,z+Math.sin(a)*r*.65];
            const q=[x+Math.cos(a)*r*.92,h*.86,z+Math.sin(a)*r*.92];
            k.rod(p,q,.025*s,j%2?'#d0c4da':'#a2cfe2');
            k.ball(q,[.044*s,.07*s,.044*s],'#f8bfef',[0,0,0],'light');
        }
        // Small, luminous fruiting bodies beside the stem.
        for(let i=0;i<5;i++){
            const a=TAU*i/5,rr=.6*s;
            const px=x+Math.cos(a)*rr,pz=z+Math.sin(a)*rr,h=k.rand(.12,.22);
            k.rod([px,.04,pz],[px,h,pz],.025,'#b8a4bf');
            k.ball([px,h,pz],[.105,.046,.105],k.choose(['#c5a4e6','#8ad4cb','#e3a7d1']));
            k.ball([px,h+.039,pz],[.036,.022,.036],'#f4cbea',[0,0,0],'light');
        }
    }
    groundChain(k,world,[[0,-24],[1.5,-17],[0,-9],[0,3],[-1,10],[4,24]],3.4,['#9b87ae','#708b9a','#beb3d1']);
    for(let i=0;i<30;i++){
        const x=k.rand(-21,21),z=k.rand(-21,21);
        if(safeGround(world,x,z,.27)&&Math.abs(x)>3){
            k.disc(x,z,.095,.23,i%2?'#85b4bd':'#c3a1d2',.082,'light');
            k.disc(x+.14,z+.11,.045,.06,'#d5c0e2',.082,'light');
        }
    }
}

function farm(k,world){
    for(const [x,z,w,d,h] of [[-13,-16,6,4.6,3.4],[13,0,5.5,4.7,3.3],[-11,10,5.4,4.7,3.2]]){
        const o=has(world,x,z);if(!o)continue;
        for(const [f,width] of sides(k,o).slice(1)){
            for(let i=0;i<width/.26;i++)f.box(-width*.5+i*.26,.5*h,.013,.025,h*.86,.03,'#a15347');
            f.box(0,.19,.063,width+.03,.34,.10,'#d5ad87');
            f.box(0,h-.13,.065,width+.14,.21,.11,'#e6c79a');
            for(const a of [-1,1])f.box(a*width*.46,h*.5,.067,.15,h*.86,.14,'#e0c29a');
            for(const a of [-1,1])frame(f,a*width*.26,h*.68,.66,.68,'#e0c29a',.08,'#707d77');
        }
        const f=sides(k,o)[1][0];
        f.box(0,1.05,.10,1.48,2.10,.18,'#deb98e');
        f.box(0,1.05,.21,1.30,1.94,.09,'#864b40');
        for(const a of [-1,1]){
            f.rod(a*.60,.2,-a*.60,1.91,.265,.064,'#d9c09d');
            f.box(a*.60,1.05,.27,.09,1.88,.074,'#d6b28c');
        }
        f.box(0,1.08,.28,.10,1.90,.076,'#c29068');
        pictogram(f,0,h-.22,.27,.16,'sun','#f1d59a','#806b4c');
    }
    for(const o of world.obstacles.filter(o=>o.w===2.1&&o.d===1.5)){
        for(const x of [o.x-.55,o.x+.55]){
            for(let i=0;i<10;i++){
                const a=i*TAU/10;
                for(const z of [o.z-.49,o.z+.49]){
                    const r=.56;
                    k.rod([x+Math.cos(a)*r*.15,.64+Math.sin(a)*r*.15,z],[x+Math.cos(a+.4)*r,.64+Math.sin(a+.4)*r,z],.023,k.choose(['#e4c875','#ad8d4f','#ddbb66']));
                }
            }
            k.part(torus,[x,.64,o.z-.26],[.64,.64,.64],'#baa070',[0,0,0]);
            k.part(torus,[x,.64,o.z+.26],[.64,.64,.64],'#bca36d',[0,0,0]);
        }
    }
    groundChain(k,world,[[-6,-24],[-3,-12],[0,0],[2,7],[5,24]],3.2,['#9c8b62','#ceb98e','#af9e72'],'rail');
    for(let i=0;i<24;i++){
        const x=k.rand(-22,22),z=k.rand(-22,22);
        if(safeGround(world,x,z,.26)&&Math.abs(x)>4){
            for(let j=0;j<3;j++)miniFlower(k,x+j*.12,z+k.rand(-.12,.12),.04,'#ebc166',k.rand(.13,.22));
        }
    }
}

function pavilionDetails(k,o,s,autumn){
    const center={x:o.x,z:o.z,w:o.w*.66,d:o.d*.70};
    for(const [f,w] of sides(k,center).slice(1)){
        f.box(0,.95*s,.055,w*.78,1.64*s,.10,'#bd9b7e');
        f.box(0,1.08*s,.12,w*.68,1.22*s,.065,autumn?'#a77b51':'#729693');
        for(let j=0;j<9;j++)f.box(-w*.31+j*w*.0775,1.08*s,.163,.028*s,1.19*s,.052*s,'#debfa0');
        for(let j=0;j<3;j++)f.box(0,.72*s+j*.37*s,.17,w*.67,.045*s,.059*s,'#debfa0');
        f.box(0,.30*s,.16,w*.78,.15*s,.18*s,'#a86850');
        pictogram(f,0,2.13*s,.22*s,.12,autumn?'sun':'flower','#efcf9b','#906951');
    }
    for(const side of [-1,1]){
        const x=o.x+side*o.w*.31,z=o.z+o.d*.43;
        for(let i=0;i<8;i++){
            const a=TAU*i/8;
            k.rod([x+Math.sin(a)*.155*s,2.02*s,z+Math.cos(a)*.155*s],[x+Math.sin(a)*.155*s,2.5*s,z+Math.cos(a)*.155*s],.012*s,'#af7557');
        }
        for(const y of [2.04,2.48])k.part(torus,[x,y*s,z],[.16*s,.16*s,.16*s],'#93634c',[-PI/2,0,0]);
        k.rod([x,1.84*s,z],[x,2.03*s,z],.020*s,'#ae7554');
        k.ball([x,1.81*s,z],[.04*s,.071*s,.04*s],'#d49e65');
    }
}

function eastern(k,world,autumn){
    const list=autumn?[[-11,-15,1],[14,-9,1.1],[-14,5,.92],[15,15,.93],[-6,15,.86]]:
        [[-10,-12,1],[12,-12,1.1],[-14,8,.96],[11,13,1.1],[6,2,.78],[-7,17,.9]];
    for(const [x,z,s] of list){
        const o=has(world,x,z);
        if(o)pavilionDetails(k,o,s,autumn);
    }
    for(const o of world.obstacles){
        if(o.h===.82)planterDetails(k,o,'#c7bca3');
        if(autumn&&o.h===1.8&&o.w===1.05){
            for(const [f,w] of sides(k,{x:o.x,z:o.z,w:.64,d:.64})){
                f.box(0,1.23,.047,.51,.37,.035,'#978d72');
                f.box(0,1.23,.073,.36,.30,.03,'#f8d799',0,'light');
                f.rod(-.14,1.08,.14,1.38,.093,.019,'#9b8e72');
                f.rod(-.14,1.38,.14,1.08,.093,.019,'#9b8e72');
            }
        }
    }
    groundChain(k,world,[[0,-24],[0,24]],3.65,['#ab9b80','#d7c7a5','#b4ac8e']);
    if(autumn){
        for(let i=0;i<85;i++){
            const x=k.rand(-21,21),z=k.rand(-21,21);
            if(safeGround(world,x,z,.12)&&Math.abs(x)>1.9){
                k.part(triangle,[x,.082,z],[.13,.20,1],k.choose(['#d5914a','#b2694d','#ddab52']),[-PI/2,k.rand(0,TAU),0],'ground');
                k.ground(x,z,.012,.11,'#956844',k.rand(0,TAU),.085);
            }
        }
    }else{
        for(const side of [-1,1])for(let z=-22;z<22;z+=4.6){
            const x=side*(25.8+world.shift)+k.rand(-.7,.7);
            k.disc(x,z,.32,.29,'#7dac7d',.084);
            for(let i=0;i<7;i++){
                const a=i*TAU/7;
                k.ball([x+Math.sin(a)*.10,.15,z+Math.cos(a)*.1],[.08,.045,.07],k.choose(['#f1b7d2','#e99fae','#f5cbd9']),[.23,a,0]);
            }
            k.ball([x,.18,z],[.066,.04,.066],'#f4d38a');
        }
    }
}

function port(k,world){
    for(const o of world.obstacles){
        if(o.h>2.3&&o.w>2.2&&o.d>2.2){
            const pairs=sides(k,o);
            const short=o.w<o.d?[pairs[0],pairs[1]]:[pairs[2],pairs[3]];
            for(const [f,w] of short){
                for(const a of [-1,1]){
                    f.box(a*w*.245,o.h*.5,.10,w*.45,o.h*.79,.09,'#657b80');
                    f.box(a*w*.245,o.h*.5,.16,w*.39,o.h*.70,.043,'#829697');
                    for(let j=0;j<5;j++)f.box(a*w*.245-w*.14+j*w*.07,o.h*.50,.192,w*.022,o.h*.68,.033,'#6c8289');
                    for(const y of [.30,o.h-.28]){
                        f.box(a*w*.43,y,.22,.14,.095,.09,'#b7bfba');
                        bolt(f,a*w*.43,y,.274,'#48585d');
                    }
                    f.rod(a*w*.14,.27,a*w*.14,o.h-.25,.23,.038,'#c3c8bb');
                    for(const y of [.59,o.h-.64])f.box(a*w*.14,y,.265,.10,.095,.045,'#596b73');
                    f.box(a*w*.18,o.h*.45,.27,.21,.065,.06,'#a4aa9b');
                }
                f.box(0,o.h*.46,.218,.026,o.h*.74,.042,'#43545e');
            }
            for(const [f,w] of pairs){
                const y=o.h*.70;
                f.box(w*.24,y,.104,.56,.36,.043,'#dbd1ae');
                pictogram(f,w*.24,y,.15,.133,'cargo','#e7dfba','#4f6470');
                for(const a of [-1,1])for(const v of [.12,o.h-.10])bolt(f,w*.44*a,v,.128,'#c5b595');
            }
        } else if(o.h<1.5&&o.d<1.6&&o.w<1.8)crateDetails(k,o,'porto');
    }
    groundChain(k,world,[[0,-25],[0,25]],6,['#a5aea8','#63747c','#c9ac74'],'rail');
    for(let z=-19;z<20;z+=6.3){
        for(const x of [-4.5,4.5])if(safeGround(world,x,z,.5))cover(k,x,z,'square','#788789');
        for(const x of [-19.5,19.5]){
            if(!safeGround(world,x,z,.4))continue;
            for(let j=0;j<6;j++)k.ground(x,z+(j-2.5)*.18,.60,.055,j%2?'#d1bd81':'#4e5e66',.6,.084);
        }
    }
}

export function addDetails(asset,id,world){
    const k=new Kit(Array.from(id).reduce((n,c)=>n*31+c.charCodeAt(0),721),(p,s)=>
        world.excluded?.some(o=>Math.abs(p[0]-o.x)<o.w/2&&Math.abs(p[2]-o.z)<o.d/2),world.canPlant);
    switch(id){
        case 'vila': case 'neve': case 'farol': village(k,world,id);break;
        case 'deserto': desert(k,world);break;
        case 'neon': neon(k,world);break;
        case 'ruinas': ruins(k,world);break;
        case 'vulcao': forge(k,world);break;
        case 'fungos': fungi(k,world);break;
        case 'fazenda': farm(k,world);break;
        case 'canais': eastern(k,world,false);break;
        case 'porto': port(k,world);break;
        case 'outono': eastern(k,world,true);break;
    }
    k.flush(asset);
}

export { Kit, face, pictogram, miniFlower };
