// The original capes were flat extrusions with no interior joints. Both
// sides of this tailored mesh share a collar, folds and a closed hem.
import * as THREE from 'three';

const patterns = {
  // Shell, lining, trim, length, number of pleats.
  capitao:    [0x75335d,0x462443,0xeeb25a,.78,3],
  almirante:  [0x582546,0x411f39,0xffbe5e,.83,4],
  matriarca:  [0x763ea0,0x40285e,0xf29fdb,.88,4],
  geada:      [0x45759f,0x253760,0x8ff4ff,.78,3],
  ilusionista:[0x723960,0x412044,0xe48ec6,.84,2],
  arqueiro:   [0x547249,0x364e40,0xced07b,.74,3],
};

export function dressCape(root,id,wide) {
  const mesh=root.getObjectByName('cape')||root.getObjectByName('cloak');
  if(!mesh)return;
  const [shell,lining,trim,length,pleats]=patterns[id];
  const archer=id==='arqueiro',queen=id==='matriarca',admiral=id==='almirante';
  const depth=admiral?.364:archer?.276:.294;
  // Weave the crest into the moving surface so folds cannot leave
  // floating pieces. Only the two embroidered capes need a finer grid.
  const crest=queen||admiral;
  const cols=crest?64:36,rows=crest?52:24,layer=(cols+1)*(rows+1);
  const xyz=[],indices=[],rgb=[];
  // Closely spaced edge rows make the binding part of the fabric itself.
  const remap=(i,n)=>i===0?0:i===n?1:.022+.956*(i-1)/(n-2);
  for(let face=0;face<2;face++)for(let j=0;j<=rows;j++)for(let i=0;i<=cols;i++) {
    let u=2*remap(i,cols)-1, t=remap(j,rows);
    if(crest){
      u=u*(.63+.37*u*u);
      const dy=t-.43;
      t=.43+dy*(.62+.38*(dy/(dy<0?.43:.57))**2);
    }
    const fan=THREE.MathUtils.smoothstep(t,0,.8);
    const width=wide*(archer?.211+.106*fan:.223+.157*fan);
    const fold=Math.cos(u*pleats*Math.PI);
    const scallop=Math.abs(Math.abs(u)-.52);
    const cut=archer ? .11*Math.abs(u+.12) : .33*scallop+.03*fold;
    const down=length*(t-cut*t**4);
    const x=width*u;
    // Tuck the sewn top edge into the garment, then clear the shoulder.
    const collar=(1-THREE.MathUtils.smoothstep(t,0,.12))*(archer?.077:.121);
    const waist=queen?.123*THREE.MathUtils.smoothstep(down,.09,.37):0;
    const crease=(archer?.009:.013+.013*fan)*fold*(.55+.45*fan);
    const z=-depth-mesh.position.z+collar-waist+crease+(face?.009:-.009);
    xyz.push(x,-down,z);
    const hem=j>=rows-1||i<=1||i>=cols-1;
    const color=new THREE.Color(hem?trim:face?lining:shell);
    if(!hem)color.multiplyScalar(.82+.18*fold+.15*(1-t));
    if(crest&&!face&&!hem){
      const h=Math.abs(x)/.179,v=Math.abs(down-.363)/.178;
      const arm=Math.max(h,v)+2.8*Math.min(h,v);
      const smooth=(lo,hi,x)=>THREE.MathUtils.smoothstep(x,lo,hi);
      const ring=admiral?Math.hypot(h,v):h+v;
      const jewel=1-smooth(admiral?.68:.86,admiral?.82:.98,arm);
      const rim=1-smooth(.023,.108,Math.abs(ring-.87));
      const middle=1-smooth(.07,.18,h+v);
      const thread=new THREE.Color(admiral?0xffc756:0xf5b9f6);
      color.lerp(thread,Math.max(rim,jewel)).lerp(new THREE.Color(0xfff4ce),middle);
    }
    rgb.push(...color.toArray());
    const k=xyz.length/3-1;
    if(i&&j){
      const a=k-cols-2,b=a+1,c=k-1;
      if(face)indices.push(a,c,b,b,c,k);
      else indices.push(a,b,c,b,k,c);
    }
  }
  const edge=(a,b)=>indices.push(b,a,a+layer,b,a+layer,b+layer);
  for(let i=0;i<cols;i++){
    edge(i,i+1);edge(layer-1-i,layer-2-i);
  }
  for(let j=0;j<rows;j++){
    const k=j*(cols+1);
    edge(k+cols,k+cols*2+1);edge(k+cols+1,k);
  }
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(xyz,3));
  g.setAttribute('color',new THREE.Float32BufferAttribute(rgb,3));
  g.setAttribute('surface',new THREE.Uint8BufferAttribute(new Uint8Array(xyz.length/3).fill(4),1));
  g.setIndex(indices);
  g.computeVertexNormals();
  mesh.geometry.dispose();
  mesh.geometry=g;
}
