// Naná's first-person fruit. Both surfaces are baked into the existing bud
// batches, in local coordinates with the flower pointing towards -Z.
import { BufferGeometry, Color, Float32BufferAttribute, MathUtils } from 'three';

const tau=2*Math.PI;
const {sin,cos,abs}=Math;
const {smoothstep}=MathUtils;

function skin(xyz,rgb,triangles,surface){
  const g=new BufferGeometry();
  g.setAttribute('position',new Float32BufferAttribute(xyz,3));
  g.setAttribute('color',new Float32BufferAttribute(rgb,3));
  g.setAttribute('uv',new Float32BufferAttribute(new Float32Array(2*xyz.length/3),2));
  g.setIndex(triangles);
  g.computeVertexNormals();
  g.userData.surface=surface;
  return g;
}

// Lay out the eyes in staggered rows on an unwrapped cylinder. The rim is
// part of both neighbouring eyes, including at the angular seam. Rings
// follow the crease directly so diagonals never cross a rectangular grid.
export function pineappleRind(){
  const xyz=[],rgb=[],triangles=[],rim=new Map();
  const rows=9,cols=10;
  const corners=[[0,-.79],[.5,-.21],[.5,.21],[0,.79],[-.5,.21],[-.5,-.21]];
  const amber=new Color('#d07a1b'),gold=new Color('#ffb32a'),light=new Color('#ffe17b');
  const bark=new Color('#814423'),olive=new Color('#6e7026');
  const vertex=(x,y,z,c)=>{
    rgb.push(...c.toArray());
    return xyz.push(x,y,z)/3-1;
  };
  const back=vertex(0,.03,.14,olive),front=vertex(0,.03,-.299,olive);
  // Radius fraction, relief (mm), pigment. A small dry eye sits under a
  // raised lip. Its offset and the ripeness vary from one scale to the next.
  const rings=[[.14,6.4,bark],[.23,7.5,amber],[.41,8.6,gold],[.59,8.1,gold],
    [.78,6.2,gold],[.92,3.5,amber],[1,0,olive]];
  // Emit the side facing the player first so depth rejection can skip
  // shading the far side. No run-time sorting, also safe during reload.
  for(let stripe=0;stripe<cols;stripe++)for(let row=0;row<rows;row++){
    const col=(stripe+6)%cols;
    const cx=col+.5*(row%2),phase=col*2.37+row*4.09;
    const sun=.5+.5*cos(phase+row*.74);
    const point=(du,dv,r,height,pigment)=>{
      const u=cx+du+.068*sin(phase)*(1-r),v=row+dv+(.11+.072*cos(phase))*(1-r);
      const key=r===1 ? Math.round(u*1000+cols*1000)%(cols*1000)+':'+Math.round(v*1000) : null;
      if(key && rim.has(key))return rim.get(key);
      const theta=tau*u/cols;
      const a=theta+.054*v+.034*sin(theta*4+v*1.1)+.014*sin(theta*9+v);
      const t=(v+1.05+.071*sin(theta*6-v*1.21)+.031*sin(theta*11+v*1.38))/(rows+1.1);
      const swell=sin(Math.PI*t)**.60;
      const raised=height*.001*(.90+.18*sun);
      const c=pigment.clone().lerp(olive,.55*smoothstep(t,.69,1))
        .lerp(amber,.3*r**6*(1+sin(v*3+theta*7)))
        .multiplyScalar(.85+.13*swell+.092*sin(37*theta+v*10)*cos(4*v-13*theta));
      const i=vertex(sin(a)*(.126+raised)*swell,.03+cos(a)*(.121+raised)*swell,.14-.439*t,c);
      if(key)rim.set(key,i);
      return i;
    };
    const eye=point(0,0,0,8.3,gold);
    let inside=[eye];
    for(const [r,height,base] of rings){
      // Keep the full sampling on the outline. The centre occupies just a
      // few pixels, so both of its inner loops can use half as many points.
      const steps=r<.3?2:4,ring=[];
      for(let side=0;side<6;side++){
        const [x,y]=corners[side],[nx,ny]=corners[(side+1)%6];
        for(let j=0;j<steps;j++){
          const dx=x+(nx-x)*j/steps,dy=y+(ny-y)*j/steps;
          const fold=smoothstep(dy,0,.32);
          const lip=fold*Math.exp(-(((r-.27)/.27)**2));
          const fibre=cos(dx*27+phase+dy*4)*.5+.5;
          const band=sin(Math.PI*r);
          const c=base.clone().lerp(light,.70*lip+.37*fibre*band*band)
            .lerp(olive,(1-r)*.41*fold*(1-sun)+.42*(1-sun)*smoothstep(r,.6,1));
          const arch=.42+.58*r;
          const dv=dy*arch+(.49*dx*dx+.15*sin(phase*3)*dx)*(1-r);
          ring.push(point(dx*r,dv*r,r,height+lip*4.5+1.3*fibre*band,c));
        }
      }
      const inner=j=>inside[Math.floor(j*inside.length/ring.length)];
      for(let j=0;j<ring.length;j++){
        const next=(j+1)%ring.length;
        triangles.push(inner(j),ring[j],ring[next]);
        if(inner(j)!==inner(next))triangles.push(inner(j),ring[next],inner(next));
        if(r===1){
          const side=Math.floor(j/steps);
          if(row===0 && (side===5||side===0))triangles.push(back,ring[next],ring[j]);
          if(row===rows-1 && (side===2||side===3))triangles.push(front,ring[next],ring[j]);
        }
      }
      inside=ring;
    }
  }
  return skin(xyz,rgb,triangles,2);
}

// Seven pointed sepals alternate with the flower petals. The last rows
// roll underneath their edges and return to the hidden centre of the bud.
export function pineappleCrown(){
  const xyz=[],rgb=[],triangles=[];
  const blades=7,sides=blades*24,layers=14;
  const forest=new Color('#22572f'),green=new Color('#6aa632'),rib=new Color('#e0ed75');
  for(let i=0;i<=layers+3;i++)for(let j=0;j<sides;j++){
    const blade=j*blades/sides,v=abs(2*(blade-Math.round(blade)));
    const wave=cos(Math.round(blade)%blades*2.51);
    const under=Math.max(0,i-layers),f=Math.min(1,i/layers);
    const length=.49+(.48+.03*wave)*(1-v**.95);
    const t=f*length*[1,.994,.965,.71][under];
    const a=tau*(j/sides+.5/blades)+.15*(t-1);
    const mid=Math.exp(-((v/.12)**2)),edge=smoothstep(f,.86,1);
    const radius=.057+.021*sin(Math.PI*t)+.047*t**5+.004*mid-.007*v**4
      -.006*Math.exp(-(((t-.66)/.15)**2))-.0026*under;
    const c=forest.clone().lerp(green,.22+.48*(1-v*v)+.08*wave)
      .lerp(rib,.48*mid+.36*edge+.10*t).lerp(forest,under*.29);
    xyz.push(sin(a)*radius,.030+.006*t+cos(a)*radius,-.194-.189*t);
    rgb.push(...c.toArray());
  }
  const last=xyz.length/3-sides,base=last+sides;
  xyz.push(0,.03,-.194,0,.035,-.332);
  rgb.push(...forest.toArray(),...forest.toArray());
  for(let i=0;i<last;i++){
    const next=i%sides===sides-1?i+1-sides:i+1;
    triangles.push(i,next,i+sides,next,next+sides,i+sides);
    if(i<sides)triangles.push(base,next,i,base+1,last+i,last+next);
  }
  return skin(xyz,rgb,triangles,1);
}
