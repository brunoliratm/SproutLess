// Points are relative to the arch, from the spring / sluice to the outlet.
// The millrace crosses *under* the existing cobbled road before the bridge.
import * as T from 'three';
import {laneHalf,lanePath} from './guardians.mjs';
import {pathDistance} from './folhagem.mjs';

const channels={
    mill:[[-1.74,-9.5],[-.6,-8.95],[.67,-7.8],[1.03,-6.4],[.93,-5.1],
        [.38,-3.74],[0,-2.55],[0,2.55],[-.29,3.82],[-1.16,5.16],[-1.69,6.38],[-1.76,8.85]],
    lotus:[[.84,-7.64],[.59,-6.35],[.1,-4.61],[0,-2.5],[0,2.5],[.04,3.95]],
    sluice:[[0,-9.2],[0,-2.5],[0,2.5],[0,5.64]],
    irrigation:[[0,-10.83],[0,-4.5],[0,4.5],[0,6.46]],
    cooling:[[0,-6.34],[0,-2.25],[0,2.25],[0,6.56]],
};
const lakes={mill:[2.22,1.59],lotus:[2.49,2.1],sluice:[2.06,2.06]};
const waterHalf=1.05;
export function waterCourse(b){
    const top=b.boxes[(b.boxes.length-1)/2];
    return channels[b.use]?.map(([u,v])=>[top.x+(b.alongX?u:v),top.z+(b.alongX?v:u)]);
}
export function springSize(b){return lakes[b.use];}

const rock=new T.IcosahedronGeometry(1,0);
const ring=new T.TorusGeometry(1,.078,5,24);
const petal=new T.SphereGeometry(1,5,3);

function waterLily(k,x,z,scale){
    k.disc(x,z,.236*scale,.18*scale,'#85b33e',.060);
    k.disc(x+.19*scale,z-.12*scale,.118*scale,.104*scale,'#539344',.065);
    for(let n=0;n<6;n++){
        const a=n*Math.PI/3;
        k.part(petal,[x+.064*scale*Math.cos(a),.06+.061*scale,z+.064*scale*Math.sin(a)],
            [.074*scale,.09*scale,.048*scale],n%2?'#ed91ad':'#ffe0d7',[0,-a,-.66],'ground');
    }
    k.ball([x,.06+.112*scale,z],[.05,.056,.05],'#ffcb51',[0,0,0],'ground');
}

function spring(k,b,colors){
    const [x,z]=b.course[0], [rx,rz]=springSize(b);
    const pump=b.use==='sluice';
    for(const [r,y,c] of [[1.06,.024,colors[0]],[.99,.042,colors[1]],[.83,.047,colors[2]]])
        k.disc(x,z,rx*r,rz*r,c,y);
    for(let i=0;i<23;i++){
        const a=i*Math.PI*2/23,dx=Math.cos(a),dz=Math.sin(a);
        const setback=pump?0:.13+.04*Math.cos(i*2.3);
        const px=x+(rx+setback)*dx,pz=z+(rz+setback)*dz;
        // The channel can already be turning where it meets the ellipse.
        // Leave the entire stone (or the half-diagonal of a curb) clear.
        const radius=pump?.30:.32+.045*Math.sin(i*2.5);
        if(pathDistance(b.course,px,pz)<waterHalf+radius)continue;
        if(pump){
            k.box([px,.068,pz],[.544,.185,.25],i%2?'#757875':'#a2afa5',[0,-a+Math.PI/2,0],'ground');
        }else{
            k.part(rock,[px,.038,pz],[radius,.16+.052*Math.sin(i*1.6),radius*.95],
                i%3===0?'#92ad67':'#a3a47c',[.17,i*.78,.13],'ground');
            if(i%4===0)for(let j=-2;j<=2;j++){
                const tip=[px*.99+x*.01+j*.117,.32+.124*Math.cos(j*2),pz+.09*Math.sin(j)];
                k.rod([px,.02,pz],tip,.035,j%2?'#668a39':'#92b93e','ground');
                if(j===0)k.rod(tip,[tip[0],tip[1]+.145,tip[2]],.041,'#a55935','ground');
            }
        }
    }
    if(pump){
        for(let i=-4;i<=4;i++){
            const dz=i*.27;
            k.ground(x,z+dz,2*Math.sqrt(1.72-dz*dz),.133,'#4b6560',0,.077);
        }
        k.part(ring,[x,.078,z],[1.31,1.31,.55],'#cf9a58',[-Math.PI/2,0,0],'ground');
    }else for(const [u,v,r] of [[-.62,.04,.98],[.12,-.55,1.15],[.41,-.42,.62],[-.14,.55,1.23]])
        waterLily(k,x+u*rx,z+v*rz,r);
}

// The village road stays level. Its lowest paving layer is at 0.062 m,
// above the water and its highlights. Only the two mouths are visible.
function culvert(k,course){
    for(const side of [-1,1]){
        const z=12+side*laneHalf;
        const i=course.findIndex(p=>p[1]>=z);
        const [ax,az]=course[i-1], [bx,bz]=course[i];
        const x=ax+(bx-ax)*(z-az)/(bz-az);
        const ledge=(u,y,v,w,h,d,c)=>k.box([x+u,y,z+v*side],[w,h,d],c);
        // The opening lies outside the travelled surface. Recess the
        // ironwork into a shadow and finish the kerb in dressed stone.
        ledge(0,.112,.007,2.04,.126,.088,'#273236');
        for(let j=-6;j<=6;j++)ledge(j*.15,.112,.061,.035,.139,.034,'#514a3d');
        for(const s of [-1,1]){
            ledge(s*1.115,.105,.112,.257,.243,.362,'#775942');
            ledge(s*1.115,.247,.115,.335,.091,.401,'#c7ae83');
        }
        for(let j=-2;j<=2;j++){
            ledge(j*.402,.201,.094,.398,.093,.306,j%2?'#b89c78':'#ceb58b');
        }
        ledge(0,.059,.259,1.966,.012,.20,'#236674');
    }
}

// The wheel and mill are on the far bank, entirely beyond the playable fence.
function watermill(k,x,z){
    const y=1.36, oak='#7e4733', ash='#c08750', metal='#454b48';
    for(const s of [-1,1]){
        const px=x+s*.81;
        k.box([px,.13,z],[.66,.32,2.44],'#948a73');
        for(const j of [-1,1])k.rod([px,.16,z+j*1.03],[px,y+.04,z],.121,oak);
        k.box([px,y,z],[.36,.34,.82],ash);
        k.part(ring,[x+s*.46,y,z],[1.22,1.22,1.21],oak,[0,Math.PI/2,0]);
        for(let i=0;i<6;i++)k.box([x+s*.46,y,z],[.12,.131,2.43],ash,[i*Math.PI/6,0,0]);
    }
    for(let i=0;i<18;i++){
        const a=i*Math.PI/9;
        k.box([x,y+1.23*Math.cos(a),z+1.23*Math.sin(a)],[1.16,.32,.082],ash,[a,0,0]);
    }
    k.rod([x-1.2,y,z],[x+1.2,y,z],.17,metal);
    k.rod([x-.6,y,z],[x+.6,y,z],.27,oak);
    const centre=x-3.05, tile='#b04832', cream='#f0cf91';
    const timber=(u,h,v,w,height,depth,tone,roll=0)=>
        k.box([centre+u,h,z+v],[w,height,depth],tone,[0,0,roll]);
    timber(0,1.63,0,3.74,3.26,2.36,cream);
    timber(0,.39,0,3.85,.86,2.43,'#968467');
    for(const s of [-1,1]){
        for(const u of [-1.81,-.62,.62,1.81])timber(u,1.95,s*1.194,.115,2.67,.12,oak);
        for(const a of [.895,2.91])timber(0,a,s*1.205,3.76,.145,.127,oak);
        for(const u of [-1.22,1.22]){
            timber(u,1.99,s*1.206,.8,1.05,.09,'#45747a');
            timber(u,1.97,s*1.251,.058,1.05,.045,ash);
            timber(u,1.96,s*1.251,.83,.06,.044,ash);
            timber(u,1.48,s*1.257,.96,.09,.14,oak);
        }
        timber(0,1.21,s*1.211,.97,2.42,.102,oak);
        for(const r of [-1,1])timber(0,1.21+r*.43,s*1.275,.88,.11,.07,ash);
        timber(s*1.95,1.84,0,.175,3.15,.193,oak);
        timber(s*1.10,3.662,0,2.55,.205,2.88,tile,-s*.508);
        for(let j=0;j<5;j++){
            const u=.255+j*.444;
            timber(s*u,4.355-.56*u,0,.095,.115,2.91,'#d56142',-s*.508);
        }
    }
    for(let j=0;j<11;j++)
        timber(0,3.24+j*.10,0,3.65-j*.341,.106,2.33,ash);
    timber(0,4.35,0,.197,.203,3.02,tile);
}

function irrigation(k,x,z){
    k.ground(x,z,1.11,6.2,'#91704e',0,.032);
    k.ground(x,z,.85,6.1,'#458b89',0,.04);
    k.ground(x-.5,z,.167,6.2,'#79614b',0,.092);
    for(const s of [-1,1]){
        k.ground(x,z+s*3.05,1.18,.16,'#79614b',0,.092);
        k.ground(x+.5,z+s*2.04,.16,2,'#9c8158',0,.085);
        const c=z+s*2.14;
        for(let j=0;j<2;j++){
            const a=c+s*(j-.5)*.84;
            k.ground(x+2.87,a,4.51,.71,'#775435',0,.045);
            k.ground(x+2.7,a,4.16,.18,'#553f2f',0,.054);
            for(let i=0;i<6;i++){
                const px=x+1.04+.69*i;
                for(let n=0;n<4;n++)k.part(petal,[px,.151,a],[.129,.088,.283],
                    n%2?'#669746':'#c1d961',[0,Math.PI*.5*n,.16],'ground');
                if((i+j)%2===0)k.part(petal,[px,.218,a],[.123,.143,.123],
                    j?'#ffb235':'#ec7933',[0,i,0],'ground');
            }
        }
    }
}

export function brook(k,b,p){
    const {at,strip,length}=lanePath(b.course);
    const hot=b.use==='cooling', lined=hot||b.use==='sluice'||b.use==='irrigation';
    const colors=hot?['#5d3840','#a8462d','#f36b20','#ffcc4b']:lined?
        ['#84905e','#458b89','#367d83','#b6f4ca']:['#9bb864','#56b9ad','#268c97','#c8f6e1'];
    const [x,z]=b.course[0],[endX,endZ]=b.course.at(-1);
    strip(k,0,length,-1.23,1.23,.029,lined?p.soil[1]:colors[0],true,'ground');
    strip(k,0,length,-waterHalf,waterHalf,.043,colors[1],false,'ground');
    strip(k,0,length,-.82,.82,.048,colors[2],false,hot?'light':'ground');
    const pool=springSize(b);
    if(pool)spring(k,b,colors);
    if(b.use==='mill'){
        watermill(k,endX,endZ-.31);
        culvert(k,b.course);
    }
    if(b.use==='irrigation')irrigation(k,x,z);
    if(hot){
        // Both banks are walkable. Cover the glowing heat duct with a
        // flush grate all the way into the foundry, including the intake.
        const n=Math.ceil(length/.286);
        for(let i=0;i<n;i++){
            k.box([x+(i+.5)*length/n,.091,z],[.114,.086,2.24],'#453e43');
        }
        for(let j=-3;j<=3;j++){
            k.box([(x+endX)/2,.084,z+j*.305],[length,.078,.046],'#352f3c');
        }
        for(let i=0;i<=3;i++)k.box([x+.166*i,.099,z],[.137,.105,2.29],'#615055');
        for(const s of [-1,1])k.box([x+.26,.153,z+s*.76],[.42,.014,.089],'#e6aa47');
    }
    const top=b.boxes[(b.boxes.length-1)/2];
    for(const side of [-1,1]){
        for(let j=0;j<length/.58;j++){
            const t=Math.min(length,(j+.3)*.58),phase=j*5.12+side*2.7;
            const [a,c]=at(t,side*(1.09+.07*Math.cos(phase)));
            if(b.alongX?Math.abs(c-top.z)<top.d/2:Math.abs(a-top.x)<top.w/2)continue;
            // Test each bank separately. The inner bend reaches dry land later.
            if(pool&&Math.hypot((a-x)/(pool[0]+.14),(c-z)/(pool[1]+.14))<1)continue;
            // No plants, foam or stones through the village road or fence foundations.
            if(b.use==='mill'&&(Math.abs(c-12)<laneHalf+.55||Math.abs(c-24.5)<.39))continue;
            if(lined){
                k.box([a,.056,z+side*1.125],[.563,.125,.185],j%2?colors[0]:p.soil[0],[0,0,0],'ground');
            }else{
                k.part(rock,[a,.018,c],[.29,.13,.275],j%3===0?p.soil[0]:colors[0],[.1,phase,-.1],'ground');
                if(j%3===1)for(let i=-1;i<=1;i++)
                    k.rod([a,.03,c],[a+.083*i,.27+.09*Math.cos(i*3.9+j),c+.03],.026,'#628739','ground');
                if(j%6===1)waterLily(k,...at(t,side*.55),.83);
            }
            const u=side*(.52+.18*Math.sin(phase));
            strip(k,Math.max(0,t-.16),Math.min(length,t+.15+.11*Math.cos(phase)),u-.027,u+.019,
                .056,colors[3],false,hot?'light':'ground');
        }
    }
}
