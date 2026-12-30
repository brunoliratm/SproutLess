import { pathDistance } from './folhagem.mjs';
import { laneHalf } from './guardians.mjs';
import { springSize } from './riachos.mjs';

export { laneHalf };
export const apronRadius=3.65, gateRadius=1.71, bedRadius=.86;

// Bake the exclusion areas once, in world metres. The check runs while
// exporting the map and never adds collision volumes or work per frame.
export function plantingArea(plan,paving=[]){
    const {garden,id,rooms,bases=[],long}=plan;
    const roads=garden ? garden.lanes.map(points=>({points,radius:laneHalf+.02}))
        : long ? [{points:plan.rail,radius:1.88}] : [...paving];
    for(const bank of plan.heights?.banks??plan.banks??[]){
        if(bank.course){
            roads.push({points:bank.course,radius:1.36});
            const pool=springSize(bank);
            if(pool)roads.push({points:[bank.course[0]],radius:Math.max(...pool)+.29});
            if(bank.use==='irrigation'){
                const [x,z]=bank.course[0];
                roads.push({points:[[x,z],[x+4.91,z]],radius:3.07});
            }
        }
        for(const points of bank.trails??[])roads.push({points,radius:.79});
    }
    const pads=[];
    const rect=(x,z,w,d)=>pads.push({x,z,w,d});
    const disc=(center,radius)=>roads.push({points:[center],radius});
    if(garden){
        disc(garden.core,apronRadius);
        for(const gate of garden.gates)disc(gate,gateRadius);
        for(const bed of garden.beds)disc(bed,bedRadius);
    }
    if(!long){
        if(id==='canais')rect(0,-2.65,45,3.55);
        if(id==='farol')rect(0,-1.5,3.16,40);
        if(id==='fungos')disc([0,0],2.46);
    }
    for(const room of plan.roomMetadata??rooms){
        const apron=long ? 1.8 : .55;
        rect(room.x,room.z,room.w+apron,room.d+apron);
        for(const [x,z] of room.entries??[]){
            const east=Math.abs(x-room.x)>room.w/2-.05;
            const span=long ? 6.2 : 1.1;
            rect(x+(east?Math.sign(x-room.x)*span/2:0),z+(east?0:Math.sign(z-room.z)*span/2),
                east?span:2.9,east?2.9:span);
        }
    }
    // The three paved exits and the two side approaches of stationFloor.
    for(const {x,z} of bases){
        const side=Math.sign(x);
        rect(x-side*8.9,z,8.8,4.26);
        for(const s of [-1,1]){
            rect(x,z+s*8.2,4.26,4.5);
            rect(x-side*8,z+s*9.7,16,2.6);
        }
    }
    return (x,z,r=0)=>!pads.some(b=>Math.abs(b.x-x)<b.w/2+r&&Math.abs(b.z-z)<b.d/2+r)
        && !roads.some(({points,radius})=>pathDistance(points,x,z)<radius+r);
}
