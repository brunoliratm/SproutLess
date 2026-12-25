// The party meets on a hill above the village. This is a set, not an arena:
// no level layout, colliders, spawn points or simulation are loaded with it.
import * as T from 'three';

export function buildClearing({worldBuilder, themes, layouts, windmill, cottage, sunflower}, asset) {
    const scene=new T.Scene();
    const w=worldBuilder(scene,{
        ...themes.vila,layout:layouts.vila,grassy:true,ground:'#627946',ground2:'#a6994f',
        cloud:null,leaves:['#446e51','#598444','#78a444','#aaa940']
    }, 632);
    const {box,cyl,rod,stone,ball,rand,choose,grass,tree,bush,flower,distanceBatch,glowBatch}=w;
    const gold='#ffdf8c', timber='#693f31', cord='#613d34';
    const lights=[];
    function light(x,y,z,power,range) {
        lights.push({position:[x,y,z],color:[power,power*.53,power*.17],range});
    }
    // Distant layers in progressively cooler colours, with a turning mill.
    for(let i=0;i<16;i++) {
        const x=-55+i*7;
        stone(x,-4,rand(-72,-52),rand(7,15),rand(8,16),11,choose(['#8f6695','#596887','#93708c']),0,distanceBatch);
        stone(x*.7,-3,rand(-43,-34),rand(5,12),rand(5,10),8,choose(['#496378','#446677']),0,distanceBatch);
    }
    for(let i=0;i<14;i++) {
        const x=rand(-35,35),y=rand(7,16),z=rand(-49,-33);
        for(let j=-2;j<=2;j++) {
            ball(x+j*1.9,y,z,rand(2,4),rand(.64,1.7),2,'#ffd5ab',distanceBatch);
        }
    }
    windmill(w,6.7,-20,.91);
    const houses=[[-15,-16,5.1,4.3],[-8.6,-21,4.2,2.8],[.2,-26,5.4,3.5],[14,-18,6.4,4]];
    for (const [x,z,d,h] of houses) {
        cottage(w,x,z,d,4,h,'#ecd09c',choose(['#954b49','#b84933','#4f728d']),false);
        for(const side of [-1,1])box(x+side*d*.31,h*.55,z+2.08,.46,.76,.07,gold,0,0,0,glowBatch);
    }
    for(let i=0;i<29;i++) {
        const x=rand(-21,21), z=rand(-30,-12);
        const pine=z<-21 || Math.abs(x)>14;
        tree(x,z,rand(.46,pine?1.06:.79),pine?'pine':'round',distanceBatch,
            pine?['#254c48','#335d59','#356454']:['#386053','#567344','#a0643b']);
    }
    for(const side of [-1,1]){
        tree(side*8.25,-6.3,2.35);
        tree(side*6.48,-1.63,1.8);
        tree(side*3.86,.85,1.3);
        for(let j=0;j<7;j++)bush(side*rand(4.1,6.5),rand(-3.2,.1),rand(.47,1.15));
        for(let j=0;j<5;j++)sunflower(w,side*rand(3.58,4.9),rand(-1.6,.53),rand(.42,.85));
        w.fence(side*5.25,-4.95,8.3,'x','#95613b');
        for(let j=0;j<9;j++)bush(side*rand(1.4,7.4),rand(-6.7,-5.5),rand(.46,.95));
    }
    // Broad level apron below the party, framed with the same wildflowers
    // and painted earth as the playable maps.
    w.path([[-12,.74],[-4,.12],[4.7,-.16],[10,-1.4]],4.7,'#b58152','#788240');
    w.path([[-.15,-1.5],[-.25,-6],[1,-16]],2.22,'#c09360','#a5914d');
    for(let j=0;j<130;j++) {
        const x=rand(-5,5),z=rand(-3.7,2.7);
        if(Math.abs(x)<3.45&&Math.abs(z)<1.65)continue;
        grass(x,z,rand(.56,1.46));
        if(j%5===0)flower(x,z,rand(.44,.92),choose([gold,'#fff1bd','#ff9363']));
    }
    for(let j=0;j<120;j++) {
        const x=rand(-4.9,4.9),z=rand(-2,2.4),s=rand(.015,.083);
        stone(x,.021,z,s*1.6,s*.44,s,choose(['#98724e','#e3b36e','#ba8256']),rand(0,6));
    }
    // Warm pools of light and a garland, high enough to clear nameplates.
    function lantern(x,z,h) {
        cyl(x,h/2,z,.1,h,timber);
        cyl(x,h,z,.175,.07,'#bd7e48');
        cyl(x,h+.2,z,.138,.37,gold,glowBatch);
        for(let i=0;i<4;i++)rod([x+.146*Math.sin(i*1.571),h,z+.146*Math.cos(i*1.571)],
            [x+.146*Math.sin(i*1.571),h+.39,z+.146*Math.cos(i*1.571)],.015,cord);
        w.cone(x,h+.46,z,.226,.17,'#463246');
        ball(x,h+.56,z,.037,.05,.037,gold);
        light(x,h+.16,z,8.,2.9);
    }
    for(const sign of [-1,1]){
        lantern(sign*3.35,-1.9,.78);
        lantern(sign*1.09,-4.97,1.07);
        lantern(sign*3.38,.9,.41);
    }
    const wire = i => [-7.2+i*.4,4.03+1.11*Math.pow((i-18)/18,2),-5.2];
    for(const sign of [-1,1])cyl(sign*7.2,2.59,-5.2,.095,5.18,timber);
    for(let i=1;i<=36;i++){
        const [x,y,z]=wire(i);
        rod(wire(i-1),wire(i),.014,cord);
        cyl(x,y-.051,z,.027,.10,cord);
        ball(x,y-.14,z,.048,.065,.048,i%3?gold:'#fff9d8',glowBatch);
    }
    w.finish();
    scene.updateMatrixWorld(true);
    scene.traverse(m=>{
        if(!m.isMesh||m.material.isShaderMaterial)return;
        const motion={casts:m.castShadow,soil:m.userData.soil??0};
        // The windmill sails are the only animated batch in this set.
        if(m.parent.position.lengthSq()>0){
            motion.origin=m.parent.position.toArray();
            motion.axis=[0,0,1];
            motion.speed=.27;
            asset.add(m.geometry,m.matrix,m.material,motion);
        }else asset.add(m.geometry,m.matrixWorld,m.material,motion);
    });
    asset.write('sala',{
        sky:{
            zenith:[.098,.095,.31],horizon:[1,.414,.224],solar:[1,.72,.33],
            sun_dir:new T.Vector3(-.28,.172,-1).normalize().toArray(),
            glow:.7,fog:[.55,.23,.18],fog_near:30,fog_far:56,
            hemisphere:[.58,.66,1.18],ground:[.83,.44,.30],sun_color:[3.6,2.05,.97]
        },lights
    });
}
