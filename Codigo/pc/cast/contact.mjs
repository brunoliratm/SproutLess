// Bake short-range occlusion into the linear vertex colours, before packing.
// Work on one rigid mesh at a time. A moving hand, petal or eyelid must
// never leave a dark print on the neighbouring part when it moves away.
import { Vector3 } from 'three';

const rays = [];
for (let z=-1; z<=1; z++) for (let y=-1; y<=1; y++) for (let x=-1; x<=1; x++) {
  if (x || y || z) rays.push(new Vector3(x,y,z).normalize());
}

export function contacts(geometry) {
  const {position,normal}=geometry.attributes;
  if (position.count < 180 || !geometry.index) return null;
  geometry.computeBoundingBox();
  const bounds=geometry.boundingBox, span=bounds.getSize(new Vector3());
  const edge=Math.max(span.x,span.y,span.z);
  if (edge<.14) return null;
  const cell=Math.max(.013,edge/140);
  const steps=7, pad=steps+2;
  const size=span.divideScalar(cell).ceil().addScalar(2*pad+1);
  const width=size.x, layer=width*size.y;
  const occupied=new Uint8Array(layer*size.z);
  const points=position.array, normals=normal.array, triangles=geometry.index.array;
  const origin=bounds.min.clone().addScalar(-pad*cell);
  const point=(out,i)=>out.fromArray(points,i*3).sub(origin).divideScalar(cell);
  const a=new Vector3(),b=new Vector3(),c=new Vector3(),p=new Vector3();
  // Sample the whole triangle, including the wide flat panels between
  // vertices. This is a temporary grid; no texture is loaded by the game.
  for (let i=0;i<triangles.length;i+=3) {
    point(a,triangles[i]);
    point(b,triangles[i+1]).sub(a);
    point(c,triangles[i+2]).sub(a);
    const divisions=Math.max(1,Math.ceil(1.25*Math.max(b.length(),c.length(),b.distanceTo(c))));
    b.divideScalar(divisions);
    c.divideScalar(divisions);
    for(let u=0;u<=divisions;u++) {
      p.copy(a).addScaledVector(b,u);
      for(let v=u;v<=divisions;v++,p.add(c)){
        occupied[Math.round(p.x)+width*Math.round(p.y)+layer*Math.round(p.z)]=1;
      }
    }
  }
  const tint=new Float32Array(position.count);
  const n=new Vector3();
  for(let i=0;i<position.count;i++){
    point(a,i);
    n.fromArray(normals,i*3).normalize();
    let blocked=0, total=0;
    for(const r of rays){
      const cosine=n.dot(r);
      if(cosine<=.12) continue;
      total+=cosine;
      // Offset the ray above its own face, then trace a short hemisphere.
      p.copy(a).addScaledVector(n,1.15);
      for(let j=1;j<=steps;j++){
        p.add(r);
        if(occupied[Math.round(p.x)+width*Math.round(p.y)+layer*Math.round(p.z)]){
          blocked+=cosine*(1-j/(steps+1));
          break;
        }
      }
    }
    tint[i]=1-Math.min(.48, .95*blocked/Math.max(total,1));
  }
  return tint;
}
