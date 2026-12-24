import test from 'node:test';
import assert from 'node:assert/strict';
import {separateFaces} from './faces.mjs';

function panel(k,n,z,l,r,t,d) {
    const vertices=[[l,t],[l,d],[r,t],[r,d]].map(([x,y])=>{
        const p=[0,0,0,0,0,0,40,68,92];
        p[k]=z;p[(k+1)%3]=x;p[(k+2)%3]=y;
        p[k+3]=32767*n;
        return p;
    });
    const indices=n>0?[0,2,1,2,3,1]:[0,1,2,1,3,2];
    return {motion:{},vertices,indices};
}

test('molduras coplanares preservam a frente, orientação e área sem duplicar fragmentos',()=>{
    for(let k=0;k<3;k++)for(const sign of [-1,1]){
        const pieces=[
            panel(k,sign,7,0,8,0,7),panel(k,sign,7,2,6,2,5),
            panel(k,sign,7,1,4,3,8),panel(k,sign,7,3,5,1,4)
        ];
        separateFaces(pieces);
        const u=(k+1)%3,v=(k+2)%3;
        const grid=Array.from({length:8},()=>Array(8).fill(-1));
        for(const [id,{indices,vertices}] of pieces.entries()){
            for(let i=0;i<indices.length;i+=6){
                const [a,b,c]=indices.slice(i,i+3).map(j=>vertices[j]);
                assert.ok(sign*((b[u]-a[u])*(c[v]-a[v])-(c[u]-a[u])*(b[v]-a[v]))>0);
                const quad=indices.slice(i,i+6).map(j=>vertices[j]);
                const xs=quad.map(p=>p[u]),ys=quad.map(p=>p[v]);
                for(let x=Math.min(...xs);x<Math.max(...xs);x++)for(let y=Math.min(...ys);y<Math.max(...ys);y++){
                    assert.equal(grid[y][x],-1);
                    grid[y][x]=id;
                }
            }
        }
        grid.forEach((row,y)=>row.forEach((id,x)=>{
            const expected=x>=3&&x<5&&y>=1&&y<4?3:x>=1&&x<4&&y>=3?2:
                x>=2&&x<6&&y>=2&&y<5?1:y<7?0:-1;
            assert.equal(id,expected);
        }));
    }
});

test('faces opostas, animadas, de outro plano e triângulos independentes permanecem intactos',()=>{
    const parts=[panel(1,1,0,0,2,0,2),panel(1,-1,0,0,2,0,2),panel(1,1,1,0,2,0,2)];
    parts.push({...structuredClone(parts[0]),motion:{speed:1}});
    parts.push({...structuredClone(parts[0]),indices:[0,2,1]});
    const expected=parts.map(p=>p.indices.slice());
    separateFaces(parts);
    assert.deepEqual(parts.map(p=>p.indices),expected);
    const pair=[structuredClone(parts[0]),structuredClone(parts[0])];
    separateFaces(pair);
    assert.deepEqual(pair[0].indices,[]);
    assert.equal(pair[1].indices.length,6);
});
