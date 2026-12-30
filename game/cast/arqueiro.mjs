import * as THREE from 'three';
import { MarchingCubes } from 'three/addons/objects/MarchingCubes.js';

// The palm, thumb pad and wrist share one surface. Sample the joints only
// during export. The game loads ordinary indexed triangles, like any weapon.
function sculpt(m,p,center,span,edge,pose){
  const n=52,step=span/n;
  const field=new MarchingCubes(n,new THREE.MeshBasicMaterial(),false,false,30000);
  field.isolation=0;
  field.field.fill(-span);
  const origin=center.map(v=>v-span/2);
  function blend(distance,k){
    for(let i=0,z=0;z<n;z++)for(let y=0;y<n;y++)for(let x=0;x<n;x++,i++){
      const d=distance(origin[0]+x*step,origin[1]+y*step,origin[2]+z*step);
      const old=field.field[i],h=Math.max(0,k-Math.abs(old-d));
      field.field[i]=Math.max(old,d)+h*h/(4*k);
    }
  }
  function pad(x,y,z,a,b,c,k=.012){
    const r=Math.min(a,b,c);
    blend((u,v,w)=>r*(1-Math.sqrt(((u-x)/a)**2+((v-y)/b)**2+((w-z)/c)**2)),k);
  }
  function curl(joints,k=.003){
    for(let i=1;i<joints.length;i++){
      const [x,y,z,r]=joints[i-1], [u,v,w,s]=joints[i];
      const a=u-x,b=v-y,c=w-z,length=a*a+b*b+c*c;
      blend((px,py,pz)=>{
        const t=Math.min(1,Math.max(0,((px-x)*a+(py-y)*b+(pz-z)*c)/length));
        return r+(s-r)*t-Math.sqrt((px-x-t*a)**2+(py-y-t*b)**2+(pz-z-t*c)**2);
      },i===1?k:.003);
    }
  }
  pose(pad,curl);
  field.update();
  if(!field.count||field.count>field.positionArray.length/3)throw Error('Invalid archery hand');
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.BufferAttribute(field.positionArray.slice(0,field.count*3),3));
  g.setAttribute('normal',new THREE.BufferAttribute(field.normalArray.slice(0,field.count*3),3));
  g.setAttribute('uv',new THREE.BufferAttribute(new Float32Array(field.count*2),2));
  g.scale(span/2,span/2,span/2);
  g.normalizeNormals();
  field.geometry.dispose();
  field.material.dispose();
  m.add(g,p.skin,...center);
  // Tailor the hide directly on the hand. The edge follows the bent
  // knuckles, so the finger openings never slip when the string is released.
  const {position,normal,color,surface}=g.attributes;
  const leather=new THREE.Color(0x785239),skin=new THREE.Color(p.skin),c=new THREE.Color();
  const smooth=THREE.MathUtils.smoothstep;
  for(let i=0;i<field.count;i++){
    const x=position.getX(i),y=position.getY(i),z=position.getZ(i);
    const [hem,strap]=edge(x,y,z);
    // Sample the rolled edges over one grid cell to avoid a stair-step
    // border at the angle where the cuff meets the palm.
    const hide=smooth(hem,-.003,.003),belt=smooth(strap,-.003,.003);
    const border=Math.exp(-((hem-.003)**2)/.000015);
    const piping=Math.exp(-(strap**2)/.000012);
    const lift=hide*(.0018+.0013*border+.002*belt+.001*piping);
    const shade=(.94+.06*normal.getY(i))*(1-.43*border-.4*belt+.54*piping);
    if(hem>0)surface.setX(i,8);
    c.copy(skin).lerp(leather,hide);
    color.setXYZ(i,c.r*shade,c.g*shade,c.b*shade);
    position.setXYZ(i,x+normal.getX(i)*lift,y+normal.getY(i)*lift,z+normal.getZ(i)*lift);
  }
}

export function bowGrip(m,p){
  sculpt(m,p,[-.014,-.070,-.240],.245,
    (x,y,z)=>[.017-x, z-.51*x-.39*y+.109],
    (pad,curl)=>{
    // The heel sits against the riser, with the thumb pointing forward.
    pad(-.075,-.089,-.193,.042,.046,.046);
    pad(-.062,-.072,-.237,.034,.063,.050);
    pad(-.045,-.051,-.204,.048,.039,.029);
    curl([[-.052,-.050,-.193,.029],[-.015,-.032,-.191,.025],
      [.025,-.019,-.203,.022],[.052,-.015,-.226,.019],[.062,-.016,-.252,.016]],.015);
    for(let i=0;i<4;i++){
      const y=-.021-i*.034,r=.0175-i*.001;
      curl([[-.067,y-.013,-.239,r*1.18],[-.068,y,-.272,r],[-.040,y,-.305,r],
        [.002,y-.004,-.314,r*.92],[.034-i*.007,y-.013,-.300,r*.84],
        [.048-i*.008,y-.021,-.281-i*.007,r*.73]],.009);
    }
  });
}

export function drawGrip(m,p){
  sculpt(m,p,[.047,.025,.131],.229,
    (x,y,z)=>[Math.min(Math.max(z-.125,x-.011,.069-y),Math.max(z-.092,x-.025,y+.018)),z+.29*x-.178],
    (pad,curl)=>{
    // Flat across the knuckles, with a narrower bridge into the forearm.
    pad(.080,.025,.184,.039,.043,.044);
    pad(.061,.019,.136,.034,.059,.061);
    pad(.050,.019,.098,.028,.064,.046);
    pad(.048,-.009,.129,.024,.036,.045);
    // Thenar eminence flows into a thumb laid along the index finger.
    pad(.036,.049,.146,.029,.033,.046,.019);
    curl([[.043,.050,.152,.028],[.022,.069,.143,.025],
      [.003,.091,.126,.021],[-.011,.102,.112,.019],[-.022,.101,.094,.016]],.022);
    // The little finger folds back into the palm, away from the string.
    curl([[.058,-.028,.103,.020],[.042,-.046,.080,.016],
      [.015,-.045,.064,.015],[-.001,-.030,.076,.014],[.005,-.023,.091,.012]],.009);
  });
}

export function drawHook(m,p){
  // Top finger above the nock, two below it. The last joints are bent
  // towards the wrist. They all open around the knuckles on release.
  sculpt(m,p,[.021,.021,.056],.178,
    (x,y,z)=>[Math.min(x-.020,z+.34*x-.056),-1],
    (_,curl)=>{
    for(const [i,y] of [.075,.014,-.021].entries()){
      const z=i===2?.012:.021,r=.0165-i*.0006;
      curl([[.053,y*.76+.003,.100,r*1.21],[.047,y*.87+.002,.061,r*1.08],
        [.031,y,z+.009,r],[.008,y,z-.001,r],[-.012,y-.002,z+.005,r*.93],
        [-.019,y-.005,z+.021,r*.88],[-.014,y-.008,z+.037,r*.76]]);
    }
  });
}
