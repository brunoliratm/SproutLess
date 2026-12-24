// The two extensions to a street are actual playable courtyards. The
// team-dependent light curtains are drawn by the client after the side draw.
import {face, pictogram} from './details.mjs';

export function stationFloor(k,plan,p){
    for(const base of plan.bases){
        const {x,z}=base, sign=Math.sign(x);
        const f=face(k,x,z,-sign*Math.PI/2);
        // Compass inlaid in the arrival floor and arrows to each of the doors.
        k.disc(x,z,2.64,2.64,p.beam,.156);
        k.disc(x,z,2.49,2.49,p.trim,.160);
        k.disc(x,z,2.37,2.37,p.shade,.164);
        k.disc(x,z,1.87,1.87,p.accent,.168);
        for(let i=0;i<12;i++){
            const a=i*Math.PI/6;
            k.ground(x+2.136*Math.sin(a),z+2.136*Math.cos(a),.106,.32,p.trim,a,.169);
        }
        for(let j=0;j<2;j++)for(const side of [-1,1])
            k.ground(x-sign*(.95*j-.65),z+.36*side,.22,1.13,p.trim,sign*side*.88,.176);
        for(const [u,v] of [[0,4.5],[-6,0],[6,0]]){
            const front=u===0;
            const [gx,,gz]=f.p(u,0,v);
            const yaw=front?-sign*Math.PI/2:u>0?(sign>0?0:Math.PI):(sign>0?Math.PI:0);
            const gate=face(k,gx,gz,yaw), w=front?4.8:3.6;
            for(const dir of [-1,1]){
                gate.box((w/2-.12)*dir,2.19,0,.13,4.19,.43,p.beam);
                gate.box((w/2-.21)*dir,2.21,0,.05,4,.24,p.glow,0,'light');
                gate.box((w/2-.12)*dir,.38,0,.26,.62,.61,p.trim);
                const wall=face(k,gx,gz,yaw+(dir<0?Math.PI:0));
                wall.box(0,3.84,.27,1.46,.85,.22,p.beam);
                wall.box(0,3.84,.39,1.30,.69,.06,p.accent);
                pictogram(wall,0,3.84,.26,.445,p.sign,p.glow,p.beam);
                for(let i=0;i<2;i++)
                    wall.box(dir*(1.04+i*.34),3.82,.32,.136,.42,.07,p.trim,-dir*.39);
            }
            // A paved apron, with a branch to the outer bypass on either side.
            for(let row=0;row<(front?10:5);row++){
                for(let j=-2;j<=2;j++){
                    const [a,,b]=gate.p(.84*j,0,.59+row*.85);
                    if(Math.abs(b)>plan.half[1]-.65||plan.rooms.some(r=>Math.abs(a-r.x)<r.w/2+.44&&Math.abs(b-r.z)<r.d/2+.44))continue;
                    k.ground(a,b,.823,.831,k.choose(p.floor),k.rand(-.009,.009),.052);
                    if(Math.abs(j)===2 && row%2===1)
                        k.ground(a,b,.105,.53,p.trim,yaw,.065);
                }
            }
        }
        // A distinct threshold for each of the two alternate approaches.
        for(const side of [-1,1])for(let j=0;j<16;j++){
            const a=x-sign*(j+.5), b=z+side*9.7;
            if(Math.abs(b)>plan.half[1]-1.4||Math.abs(a)<23.2||plan.rooms.some(r=>Math.abs(a-r.x)<r.w/2+.6&&Math.abs(b-r.z)<r.d/2+1.3))continue;
            for(let t=-1;t<=1;t++)k.ground(a,b+t*.85,.96,.83,k.choose(p.floor),0,.043);
        }
    }
}

// Gate faces block shots in both directions. A zero-height footprint keeps
// them out of the walking graph. Enemy movement is checked against the room.
export function addGateSurfaces(map,saveCover){
    for(const room of map.bases)for(const [x,z] of room.entries){
        const front=Math.abs(z-room.z)<.1;
        const dx=front?0:1.8, dz=front?2.4:0;
        const a=[x-dx,0,z-dz],b=[x+dx,0,z+dz],c=[x+dx,4.35,z+dz],d=[x-dx,4.35,z-dz];
        const footprint={x,z,w:2*dx,d:2*dz,h:0};
        saveCover([footprint],[...a,...b,...c,...a,...c,...d],'porta da base');
        map.obstacles.push(footprint);
    }
}
