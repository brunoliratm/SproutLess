// Entrances, bends, beds and buildings share metre coordinates. Reflect the
// entire design, including doorways, when defending the western corner.
import * as T from 'three';
import { rounded } from './escolta.mjs';

const arenas={
    // Village streets curve around the bakery and the greenhouse.
    vila:{side:1,core:[20,15],
        lanes:[
            [[-28,5],[-13,5],[-6,12],[6,12],[12,15]],
            [[-27,-19],[-14,-19],[-9,-11],[-9,-2],[1,4.5],[9,4.5]],
            [[11,-21],[11,-12],[16,-7],[16,1],[20,7]],
        ],
        rooms:[[0,-22,-6,9,11],[1,24,-11,8,12],[2,2,-6,11,10]],
        beds:[[-14,9],[-4,5],[5,8.5],[10,-3],[21,0]],
        cover:[[-11,-5],[-11,1],[-4,-16],[4,-16],[-3,18],[2,1],[10,20],[24,3]]},
    // Two long flanks around the station. The central platform breaks sight.
    neve:{side:1,core:[20.5,15.5],
        lanes:[
            [[-28,-17],[-12,-17],[-12,7],[-3,14]],
            [[2,-21],[2,-10],[16,-10],[24,-3],[24,6]],
        ],
        rooms:[[0,-22,-3,9,11],[1,15,-18.5,9,8],[2,-21,15,12,10],[3,7,1,13,10]],
        beds:[[-16,-10],[-7,0],[-5,9],[8,-14],[19,3]],
        cover:[[-7,-16],[-7,-9],[-19,6],[-12,18],[26,-13],[14,10],[2,19],[28,10]]},
    // Four gates. The two inner streets share a boulevard under crossfire.
    neon:{side:-1,core:[20,15.5],
        lanes:[
            [[-28,12],[-7,12],[1,18],[11,18]],
            [[-28,-11],[-16,-11],[-16,3],[9,3],[9,10],[15,15.5]],
            [[-6,-21],[-6,3],[9,3],[9,10],[15,15.5]],
            [[25,-21],[25,-6],[17,-6],[17,6]],
        ],
        rooms:[[0,-24,1,8,11],[1,8,-17.5,11,8],[2,6,-5.5,9,8.5],[3,-16,19,14,7.5]],
        beds:[[-15,7],[-10,-5],[3,8],[14,-11],[21,2]],
        cover:[[-22,-18],[-14,-18],[-1,-13],[-1,-4],[10,-11],[0,12],[15,6],[26,0]]},
    // The fish market separates the pier approach from the northern quay.
    farol:{side:1,core:[20,14.5],
        lanes:[
            [[-28,11],[-9,11],[-1,3],[6,3],[12,14.5]],
            [[11,-21],[11,-14],[1,-6],[1,3],[16,3],[20,9]],
        ],
        rooms:[[0,-5,-18,13,8.5],[1,-21,-2,9,13],[2,24,-12,8,13],[3,-5,18.5,12,7]],
        beds:[[-15,7],[-4,-2],[3,10],[4.8,-12.8],[18,-2]],
        cover:[[-11,-5],[-11,-15],[-6,6],[8,-4],[-22,18],[5,20],[24,2],[14,-10]]},
    // Two alleys merge at the temple. A third winds behind the archive.
    ruinas:{side:-1,core:[21,15],
        lanes:[
            [[-28,5],[-15,5],[-7,0],[3,0],[11,9]],
            [[-24,-20],[-12,-20],[-12,-8],[-7,0],[3,0],[11,9]],
            [[13,-21],[13,-14],[17,-10],[17,3],[23,8]],
        ],
        rooms:[[0,1,-15,12,10],[1,-23,-6,8,10],[2,25,-10,7,14],[3,-13,16,14,9]],
        beds:[[-19,9],[-7,-9],[0,5],[11,-3],[12.5,14]],
        cover:[[-18,-12],[0,-5],[-7,7],[3,15],[9,-15],[11,3],[22,1],[6,20]]},
    // Attack from three sides of the grove, including a path behind the cave.
    fungos:{side:-1,core:[24.5,8],
        lanes:[
            [[-14,21],[-5,14],[6,14],[13,19],[21,16]],
            [[-28,-9],[-16,-9],[-9,-2],[-9,5],[1,8],[10,4],[17,4]],
            [[-4,-21],[6,-14],[17,-14],[24,-7]],
        ],
        rooms:[[0,-16,-18,11,8],[1,5,-5,11,10],[2,-21,6,12,12]],
        beds:[[-14.7,-2.8],[-3,11],[3,3],[14,-10],[13,14]],
        cover:[[-4,-8],[-7,-17],[-21,17],[9,-18],[18,-4],[7,19],[16,10],[1,19]]},
};

export const gardenIds=Object.keys(arenas);
export function gardenDesign(id,original,signatures,variants,landmark){
    const spec=arenas[id];
    if(!spec)throw new Error('missing garden design '+id);
    const flip=([x,z])=>[x*spec.side,z];
    const core=flip(spec.core),beds=spec.beds.map(flip);
    const lanes=spec.lanes.map(path=>rounded([...path.map(flip),core],3.3)
        .map(p=>p.map(v=>+v.toFixed(4))));
    const gates=lanes.map(lane=>lane[0]);
    const rooms=spec.rooms.map(([index,x,z,w,d])=>{
        const template=original.rooms[index];
        return {...template,x:x*spec.side,z,w,d,
            doors:[['N',0,4.3],['S',0,4.3],[x*spec.side>0?'W':'E',0,4.1]],
            props:template.props.map(o=>({...o,x:o.x*w/template.w,z:o.z*d/template.d}))};
    });
    const objects=[...signatures,...variants,...original.covers];
    const covers=spec.cover.map(([x,z],index)=>({...objects[index%objects.length],x:x*spec.side,z}));
    const extra={
        vila:{kind:'trellis',w:7.3,d:2.6,h:4.9},
        neon:{kind:'gantry',w:8.2,d:1.1,h:5.9},
        fungos:{kind:'ruin_arch',w:8.4,d:1.1,h:5.4},
    };
    const landmarks=(landmark??[extra[id]]).map(l=>({...l,x:gates.at(-1)[0],z:gates.at(-1)[1]}));
    return {rooms,covers,landmarks,garden:{core,gates,beds,lanes}};
}

// One continuous strip joins the exact waypoints used by the horde. Pavers
// share the same cross-sections, so adjacent tiles cannot cross on a bend.
export const laneHalf=1.66;
export function lanePath(points){
    const sections=[];
    for(let i=0;i<points.length;i++){
        const [x,z]=points[i];
        const [px,pz]=points[i-1]??points[i], [nx,nz]=points[i+1]??points[i];
        const before=Math.hypot(x-px,z-pz), after=Math.hypot(nx-x,nz-z);
        const ax=before?(x-px)/before:(nx-x)/after, az=before?(z-pz)/before:(nz-z)/after;
        const bx=after?(nx-x)/after:ax, bz=after?(nz-z)/after:az;
        const scale=1/(1+ax*bx+az*bz);
        sections.push({x,z,t:(sections.at(-1)?.t??0)+before,dx:(ax+bx)*scale,dz:(az+bz)*scale});
    }
    const length=sections.at(-1).t;
    function sample(t){
        const i=sections.findIndex(s=>s.t>=t);
        if(i<=0)return i===0?sections[0]:sections.at(-1);
        const a=sections[i-1], b=sections[i], f=(t-a.t)/(b.t-a.t);
        return {x:a.x+(b.x-a.x)*f,z:a.z+(b.z-a.z)*f,t,dx:a.dx+(b.dx-a.dx)*f,dz:a.dz+(b.dz-a.dz)*f};
    }
    function at(t,u=0){
        const {x,z,dx,dz}=sample(t);
        return [x+u*dz,z-u*dx];
    }
    function strip(k,start,end,left,right,y,color,skirt=false,type='trail'){
        const rows=[sample(start),...sections.filter(s=>s.t>start&&s.t<end),sample(end)];
        const vertices=[];
        const edge=({x,z,dx,dz},u,h=y)=>[x+u*dz,h,z-u*dx];
        const quad=(a,b,c,d)=>vertices.push(...a,...b,...c,...b,...d,...c);
        for(let i=1;i<rows.length;i++){
            const a=rows[i-1],b=rows[i];
            const l=edge(a,left),r=edge(a,right),ll=edge(b,left),rr=edge(b,right);
            quad(l,ll,r,rr);
            if(skirt){
                quad(l,edge(a,left,0),ll,edge(b,left,0));
                quad(r,rr,edge(a,right,0),edge(b,right,0));
            }
        }
        const geo=new T.BufferGeometry();
        geo.setAttribute('position',new T.Float32BufferAttribute(vertices,3));
        geo.computeVertexNormals();
        k.part(geo,[0,0,0],[1,1,1],color,[0,0,0],type);
    }
    return {length,at,sample,strip};
}
