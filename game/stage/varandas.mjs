import { face } from './details.mjs';

// The gable boards sit 44 cm beyond the wall axis. Keep the shop marks
// above the small door signs, even when an entrance moves off centre.
function letreiro(f,y,kind,p){
    const fundo=kind==='bakery'?p.roof:kind==='workshop'?p.accent:'#396856';
    for(const s of [-1,1]){
        f.box(s*1.42,y-.19,.49,1.87,.14,.12,p.beam);
        f.box(s*1.25,y-.19,.56,1.41,.05,.04,p.trim);
    }
    f.disc(0,y,.565,.60,.60,p.trim);
    f.disc(0,y,.575,.54,.54,fundo);
    if(kind==='greenhouse'){
        for(let i=0;i<8;i++){
            const a=i*Math.PI/4;
            f.disc(.28*Math.cos(a),y+.28*Math.sin(a),.58+i*.002,.16,.16,'#ffcc53');
        }
        f.disc(0,y,.61,.19,.19,'#995433');
    }else if(kind==='bakery'){
        f.disc(0,y,.58,.45,.26,'#ffc45e');
        for(const x of [-.21,0,.21])f.box(x,y+.06,.60,.066,.24,.025,p.trim,-.42);
    }else{
        for(let i=0;i<4;i++){
            const a=.54+i*Math.PI/2;
            f.box(.25*Math.cos(a),y+.25*Math.sin(a),.59,.37,.15,.04,p.trim,a-.27);
        }
        f.disc(0,y,.62,.13,.13,'#ffc45e');
    }
}

function floreira(k,f,x,y,w,ry,p){
    for(const s of [-1,1])f.box(x+s*w*.35,y-.13,.27,.12,.35,.47,p.beam);
    f.box(x,y,.38,w,.28,.46,'#b65f45');
    f.box(x,y+.11,.38,w+.09,.10,.53,'#ed9864');
    const folha=(u,v,d,a,c)=>k.ball(f.p(u,v,d),[.31,.16,.17],c,[0,ry,a]);
    for(let i=-2;i<=2;i++){
        const u=x+i*w*.20;
        folha(u,y+.23+.06*Math.cos(i*3),.45,i*.24,i%2?'#73a542':'#497f42');
    }
    // Two uneven trails fold over the lip, leaving the firing slit clear.
    for(const s of [-1,1]){
        const u=x+s*w*.31;
        for(let i=0;i<(s<0?3:2);i++){
            const a=i%2?s:-s;
            folha(u+a*.08,y+.14-i*.23,.66,a*.69,i%2?'#8ebd46':'#5c9744');
        }
    }
    for(const i of [-1,0,1]){
        const u=x+i*w*.26,v=y+(i===0?.38:.28);
        for(let j=0;j<4;j++){
            const a=j*Math.PI/2;
            f.disc(u+.10*Math.cos(a),v+.10*Math.sin(a),.69+j*.003,.11,.11,i?'#ff8174':'#fff1c3');
        }
        f.disc(u,v,.71,.078,.078,'#ffbf39');
    }
}

export function varandas(k,room,p){
    const {x,z,w,d,height,kind}=room;
    const fachadas=[
        ['S',x,z+d/2,0],['N',x,z-d/2,Math.PI],
        ['E',x+w/2,z,Math.PI/2],['W',x-w/2,z,-Math.PI/2],
    ];
    for(const [side,cx,cz,ry] of fachadas){
        const f=face(k,cx,cz,ry);
        const lateral=side==='E'||side==='W';
        if((w>d)===lateral)letreiro(f,height+.95,kind,p);
        const {openings,walls}=room.sides[side];
        if(kind==='greenhouse'){
            for(const {a,b,h} of walls){
                if(h===height&&b-a>2.75)floreira(k,f,(a+b)/2,3.69,2.14,ry,p);
            }
        }
        for(const {a,b,kind:type,top} of openings){
            const u=(a+b)/2;
            if(kind==='greenhouse'&&type==='window')floreira(k,f,u,top+.84,b-a+.18,ry,p);
            if(kind==='bakery'&&side==='E'&&type==='door'){
                const faixa=(b-a+.26)/11;
                for(const s of [-1,1])f.box(u+s*faixa*5,top+.22,.40,.11,.14,.59,p.beam);
                for(let i=-5;i<=5;i++){
                    const cor=i%2?p.trim:p.roof;
                    f.box(u+i*faixa,top+.29,.66,faixa,.085,.29,cor);
                    f.tri(u+i*faixa,top+.17,.80,faixa,.22,cor,Math.PI);
                }
            }
            if(kind==='workshop'&&side==='S'&&type==='window'){
                for(const s of [-1,1]){
                    f.box(u+s*(b-a+.69)/2,top-.81,.36,.34,1.53,.10,p.accent);
                    for(const v of [.28,1.34])f.box(u+s*(b-a+.69)/2,top-v,.43,.40,.11,.06,p.trim);
                }
            }
        }
    }
}
