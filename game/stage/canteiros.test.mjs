import test from 'node:test';
import assert from 'node:assert/strict';
import {Scene} from 'three';
import {buildWorld} from '../../src/world.js';
import {planGarden} from './tactics.mjs';
import {gardenIds,laneHalf,lanePath} from './guardians.mjs';
import {Kit} from './details.mjs';
import {brook,springSize} from './riachos.mjs';
import {fixture} from './passagens.mjs';
import {longIds,planLong} from './longas.mjs';
import {apronRadius,plantingArea} from './canteiros.mjs';
import {pathDistance} from './folhagem.mjs';
import {connectTrails} from './relevo.mjs';

test('o riacho da Vila passa sob o calçamento sem pedras ou água na pista',()=>{
    const plan=planGarden('vila',buildWorld(new Scene(),'vila'));
    const bridge=plan.heights.banks.find(b=>b.use==='mill');
    const k=new Kit(71);
    brook(k,bridge,{soil:['#999','#777']});
    const z=12, floor=.062;
    assert.ok(pathDistance(plan.garden.lanes[0],1,z)<.01);
    const mouths=new Set();
    let water=0;
    for(const {p} of k.batches.values())for(let i=0;i<p.length;i+=3){
        const dz=p[i+2]-z;
        if(Math.abs(dz)<laneHalf-.15){
            assert.ok(p[i+1]<floor,'geometria do riacho atravessa a rua');
            if(p[i+1]>.04)water++;
        }else if(Math.abs(dz)<laneHalf+.22&&p[i+1]>.14)mouths.add(Math.sign(dz));
    }
    assert.ok(water>0);
    assert.equal(mouths.size,2);
});

test('as margens acompanham os lagos e deixam o leito do riacho aberto nas curvas',()=>{
    const village=planGarden('vila',buildWorld(new Scene(),'vila'));
    const banks=[...village.heights.banks,...planLong('canais').banks].filter(springSize);
    assert.equal(banks.length,3);
    for(const b of banks){
        const [x,z]=b.course[0],[rx,rz]=springSize(b);
        const k=new Kit(71),shore=[];
        brook(k,b,{soil:['#999','#777']});
        // Sample the rendered bank, excluding the water, floating flowers and intake grate.
        for(const {p} of k.batches.values())for(let i=0;i<p.length;i+=3){
            const u=p[i],v=p[i+2],r=Math.hypot((u-x)/rx,(v-z)/rz);
            if(p[i+1]<=.08||r<.84||r>1.2)continue;
            assert.ok(pathDistance(b.course,u,v)>=.82,b.use+' obstrui o riacho');
            shore.push([u,v]);
        }
        // Catch a second gap left on dry land if the outlet changes direction.
        for(let i=0;i<90;i++){
            const angle=i*Math.PI*2/90,u=x+rx*Math.cos(angle),v=z+rz*Math.sin(angle);
            if(pathDistance(b.course,u,v)<1.52)continue;
            assert.ok(shore.some(([a,c])=>Math.hypot(a-u,c-v)<.61),b.use+' margem sem acabamento');
        }
    }
});

test('o piso e as entradas de Guardiões ficam livres de vegetação',()=>{
    for(const id of gardenIds){
        const world=buildWorld(new Scene(),id);
        const plan=planGarden(id,world);
        const canPlant=plantingArea(plan,world.paving);
        const {core,gates,beds,lanes}=plan.garden;
        for(const [x,z] of [core,...gates,...beds])assert.ok(!canPlant(x,z),id);
        assert.ok(!canPlant(core[0]+apronRadius+.12,core[1],.22),id);
        for(const lane of lanes){
            const {length,at}=lanePath(lane);
            for(let s=0;s<length;s+=.5)assert.ok(!canPlant(...at(s)),id);
        }
        // Former fern roots on the stone apron near the sprout.
        if(id==='vila'){
            for(const pos of [[21.312,14.691],[21.94,14.602],[22.34,14.392]])
                assert.ok(!canPlant(...pos),pos.join(', '));
        }
        assert.ok(Array.from({length:45},(_,i)=>i-22).some(z=>canPlant(12,z,.3)),id);
    }
});

test('as trilhas dos mirantes chegam a um destino sem atravessar paredes nem canteiros',()=>{
    for(const id of gardenIds)checkTrails(planGarden(id,buildWorld(new Scene(),id)));
    for(const id of longIds)checkTrails(planLong(id));
});

function checkTrails(plan){
    const id=plan.id;
    connectTrails(plan);
    const canPlant=plantingArea(plan);
    const routes=plan.garden?.lanes??[plan.rail];
    const entries=plan.roomMetadata.flatMap(room=>room.entries??[]).concat(plan.pickups);
    const banks=plan.heights?.banks??plan.banks;
    for(const bank of banks){
        const k=new Kit(71);
        fixture(k,bank);
        for(const {p,n,c} of k.batches.values())
            assert.ok([p,n,c].every(values=>values.every(Number.isFinite)),id+' '+bank.use);
        assert.equal(bank.trails.length,2,id+' deve dar acesso pelos dois lados');
        const top=bank.boxes[(bank.boxes.length-1)/2];
        for(const o of [bank.breastwork,bank.pier]){
            assert.ok(top.w/2-Math.abs(o.x-top.x)-o.w/2>=.22,id+' suporte em X');
            assert.ok(top.d/2-Math.abs(o.z-top.z)-o.d/2>=.22,id+' suporte em Z');
            const side=bank.alongX?Math.abs(o.z-top.z)-o.d/2:Math.abs(o.x-top.x)-o.w/2;
            assert.ok(side>=1.199,id+' passagem central');
        }
        if(bank.course){
            const water=lanePath(bank.course);
            for(let m=0;m<water.length;m+=.35)
                assert.ok(!canPlant(...water.at(m)),id+' leito livre');
        }
        const solids=[...plan.obstacles,...plan.posts].filter(o=>!bank.boxes.includes(o)&&(o.base??0)<1.8);
        for(const trail of bank.trails){
            const [x,z]=trail.at(-1);
            assert.ok(entries.some(([a,b])=>a===x&&b===z)
                ||routes.some(path=>pathDistance(path,x,z)<.001),id);
            for(const [i,[x,z]] of trail.entries()){
                assert.ok(Number.isFinite(x)&&Number.isFinite(z),id);
                assert.ok(Math.abs(x)<plan.half[0]-.5&&Math.abs(z)<plan.half[1]-.5,id+' limite');
                assert.ok(!canPlant(x,z),id);
                const [u,v]=trail[Math.max(0,i-1)];
                const steps=Math.max(1,Math.ceil(Math.hypot(x-u,z-v)/.1));
                for(let j=1;j<=steps;j++){
                    const a=u+(x-u)*j/steps,b=v+(z-v)*j/steps;
                    for(const o of solids){
                        assert.ok(Math.abs(o.x-a)>o.w/2+.6||Math.abs(o.z-b)>o.d/2+.6,
                            id+' '+bank.use+' sem folga em '+a+', '+b);
                    }
                }
            }
        }
    }
}
