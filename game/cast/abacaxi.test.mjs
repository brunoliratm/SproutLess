import test from 'node:test';
import assert from 'node:assert/strict';
import {Vector3} from 'three';
import {pineappleCrown,pineappleRind} from './abacaxi.mjs';

for(const make of [pineappleRind,pineappleCrown]){
  test(`${make.name} continua fechado e sem faces invertidas após a quantização`,()=>{
    const g=make(),index=g.index.array,position=g.attributes.position;
    const points=Array.from({length:position.count},(_,i)=>new Vector3().fromBufferAttribute(position,i));
    // The exporter stores positions in units of 1/8192. A thin fold can
    // disappear or reverse winding even when the source mesh is closed.
    const packed=points.map(p=>p.clone().multiplyScalar(8192).round());
    const edges=new Set();
    for(let i=0;i<index.length;i+=3){
      const [a,b,c]=index.subarray(i,i+3);
      const normal=p=>p[b].clone().sub(p[a]).cross(p[c].clone().sub(p[a]));
      assert.ok(normal(points).dot(normal(packed))>0,`Face ${i/3}`);
      for(const [u,v] of [[a,b],[b,c],[c,a]]){
        edges.add(u*points.length+v);
      }
    }
    assert.ok(index.length>0);
    assert.equal(edges.size,index.length);
    for(const key of edges){
      const a=Math.floor(key/points.length),b=key%points.length;
      assert.ok(edges.has(b*points.length+a),`Aresta aberta entre ${a} e ${b}`);
    }
  });
}
