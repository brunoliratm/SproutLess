import test from 'node:test';
import assert from 'node:assert/strict';
import {Ray,Scene,Vector3} from 'three';
import {buildWorld} from '../../src/world.js';
import {buildTacticalMeshes,planTactics,planTeam} from './tactics.mjs';
import {planLong} from './longas.mjs';

for(const planner of [planTactics,planTeam,planLong]){
    test(`trator em ${planner.name} tem colisões distintas na cabine e no capô`,()=>{
        const plan=planner('fazenda',buildWorld(new Scene(),'fazenda'));
        const tractors=plan.covers.filter(o=>o.kind==='tractor');
        assert.ok(tractors.length>0);
        for(const tractor of tractors){
            assert.ok(tractor.parts.every(part=>plan.obstacles.includes(part)));
            // Sample the rear cab across its width, including both doors.
            const heightAt=(side,along)=>{
                const [u,v]=tractor.w>tractor.d?[along,-side]:[side,along];
                const x=tractor.x+tractor.w*u,z=tractor.z+tractor.d*v;
                const boxes=tractor.parts.filter(b=>Math.abs(x-b.x)<b.w/2&&Math.abs(z-b.z)<b.d/2);
                return Math.max(...boxes.map(b=>b.h));
            };
            for(const side of [-.37,0,.37]){
                for(const rear of [-.4,-.24,-.08])assert.equal(heightAt(side,rear),tractor.h);
            }
            for(const front of [.08,.21,.4])assert.ok(Math.abs(heightAt(0,front)-1.35)<.02);
        }
    });
}

test('a malha do trator fecha o vão entre o eixo traseiro e a cabine',()=>{
    const plan=planLong('fazenda');
    const tractor=plan.covers.find(o=>o.kind==='tractor');
    const sample={...plan,rooms:plan.rooms.slice(0,1),landmarks:[],covers:[tractor]};
    let hit=false;
    buildTacticalMeshes(null,sample,(_,points,kind)=>{
        if(kind!=='tractor')return;
        const {x,z,w,d}=tractor;
        const ray=w>d
            ? new Ray(new Vector3(x-w*.24,1.16,z+2),new Vector3(0,0,-1))
            : new Ray(new Vector3(x+2,1.16,z-d*.24),new Vector3(-1,0,0));
        const a=new Vector3(),b=new Vector3(),c=new Vector3(),contact=new Vector3();
        for(let i=0;i<points.length;i+=9){
            a.fromArray(points,i);
            b.fromArray(points,i+3);
            c.fromArray(points,i+6);
            if(ray.intersectTriangle(a,b,c,false,contact)){
                hit=true;
                break;
            }
        }
    });
    assert.ok(hit);
});
