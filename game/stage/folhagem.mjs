// Plantas estáticas. A variação vem da posição para não consumir o gerador do mapa.
import * as T from 'three';

const volta=2*Math.PI;
export const direcao=(x,z)=>x*7.31+z*4.17;

// O shader usa o ímpar para o terreno e o par seguinte para o caminho.
const solos={
    vila:1,fazenda:1,ruinas:1,canais:1,farol:1,outono:1,
    fungos:3,neve:5,vulcao:7,neon:9,deserto:11,porto:13,
};
export const soloDoMapa=id=>solos[id];

// A one-point path is a round plaza. Always test the whole polyline,
// including turns and other lanes crossing the one we are decorating.
export function pathDistance(points,x,z){
    let nearest=Math.hypot(x-points[0][0],z-points[0][1]);
    for(let i=1;i<points.length;i++){
        const [a,b]=points[i-1],dx=points[i][0]-a,dz=points[i][1]-b;
        const length=dx*dx+dz*dz;
        if(!length)continue;
        const t=Math.max(0,Math.min(1,((x-a)*dx+(z-b)*dz)/length));
        nearest=Math.min(nearest,Math.hypot(x-a-t*dx,z-b-t*dz));
    }
    return nearest;
}

// As margens de relva acompanham os mesmos trechos que o piso.
export const caminhosDaFazenda=[
    [[[-6,-26],[-3,-12],[0,0],[2,7],[5,25]],3.2,'#c5ae80','#939251'],
    [[[-23,3],[-12,3],[-1,7],[12,7],[23,11]],2.6,'#c7b081','#939251']
];

// Uma faixa contínua com margens de terra irregulares que descem até o
// gramado. O centro conserva a altura das antigas placas e dos entroncamentos.
export function trilha(comprimento,largura,piso,margem,fase){
    const pontos=[],cores=[],meio=new T.Color(piso),borda=new T.Color(margem);
    const n=Math.ceil(comprimento/.34);
    const secao=i=>{
        const z=(i/n-.5)*(comprimento+.07);
        const lado=s=>{
            const a=fase+z*2.1+s*3.7;
            const x=largura/2+.052*Math.sin(a)+.035*Math.sin(a*3.7);
            return [[s*(x+.28+.09*Math.cos(a*2.4)),-.074,z,borda],
                    [s*x,.021,z,meio]];
        };
        return [...lado(-1),...lado(1).reverse()];
    };
    const vertice=([x,y,z,c])=>{
        pontos.push(x,y,z);
        cores.push(c.r,c.g,c.b);
    };
    let a=secao(0);
    for(let i=1;i<=n;i++){
        const b=secao(i);
        for(let j=0;j<3;j++){
            vertice(a[j]);vertice(b[j]);vertice(b[j+1]);
            vertice(a[j]);vertice(b[j+1]);vertice(a[j+1]);
        }
        a=b;
    }
    const g=new T.BufferGeometry();
    g.setAttribute('position',new T.Float32BufferAttribute(pontos,3));
    g.setAttribute('color',new T.Float32BufferAttribute(cores,3));
    g.computeVertexNormals();
    return g;
}

// Arestas compartilhadas suavizam a luz nas dobras. Os dois lotes de cenário
// recebem triângulos e o exportador volta a compactar os vértices iguais.
export function malhaOrganica(desenhar){
    const pontos=[],cores=[],indices=[];
    function ponto(x,y,z,cor){
        pontos.push(x,y,z);
        cores.push(...new T.Color(cor).toArray());
        return cores.length/3-1;
    }
    function triangulo(a,b,c){indices.push(a,b,c);}
    // Lâmina com nervura central e ponta arqueada, orientada no plano XZ.
    function folha(y,a,comprimento,largura,altura,queda,base,meio,ponta){
        const s=Math.sin(a),c=Math.cos(a);
        const v=(d,h,l,cor)=>ponto(d*s+l*c,y+h,d*c-l*s,cor);
        const raiz=v(0,0,0,base),veia=v(comprimento*.47,altura,0,meio);
        const topo=v(comprimento*.76,altura-queda*.28,largura*.08,ponta);
        const fim=v(comprimento,altura-queda,largura*.21,ponta);
        for(const lado of [-1,1]){
            const borda=v(comprimento*.41,altura-largura*.38,lado*largura,base);
            const dobra=v(comprimento*.74,altura-queda*.3-largura*.24,lado*largura*.72,meio);
            const face=(a,b,c)=>lado>0?triangulo(a,b,c):triangulo(a,c,b);
            face(raiz,veia,borda);
            face(veia,topo,borda);
            face(borda,topo,dobra);
            face(topo,fim,dobra);
        }
    }
    function caule(y,h,r,topo,n){
        const raiz=[],fim=[];
        for(let i=0;i<n;i++){
            const a=i*volta/n,x=Math.cos(a),z=Math.sin(a);
            raiz.push(ponto(r*x,y,r*z,'#487134'));
            fim.push(ponto(topo*x,h,topo*z,'#89a842'));
        }
        for(let i=0;i<n;i++){
            const j=(i+1)%n;
            triangulo(raiz[i],fim[i],raiz[j]);
            triangulo(fim[i],fim[j],raiz[j]);
        }
    }
    desenhar({ponto,triangulo,folha,caule});
    const g=new T.BufferGeometry();
    g.setAttribute('position',new T.Float32BufferAttribute(pontos,3));
    g.setAttribute('color',new T.Float32BufferAttribute(cores,3));
    g.setIndex(indices);
    g.computeVertexNormals();
    return g.toNonIndexed();
}

function capinzal(grupos){
  return malhaOrganica(({ponto,triangulo})=>{
    // Três touceiras assimétricas. O lado mais exposto de cada haste
    // clareia do pé à ponta, com uma dobra acima do solo.
    for(const [x,z,s,n] of grupos){
        for(let i=0;i<n;i++){
            const a=i*2.4+x*13,c=Math.cos(a),d=Math.sin(a);
            const r=(.008+.008*(i%5))*s,w=(.018+.004*(i%3))*s;
            const h=(.21+.038*(i%5))*s,curva=(.09+.028*(i%4))*s;
            const v=(l,y,t,cor)=>ponto(x+c*l-d*t,y,z+d*l+c*t,cor);
            // O terreno fica a -6 cm. Até o menor tufo (escala .31) toca nele.
            const a0=v(r,-.22,-w,'#535833'),b0=v(r,-.22,w,'#535833');
            const a1=v(r+curva*.29,h*.6,-w*.72,'#d4efbb');
            const b1=v(r+curva*.32,h*.6,w*.72,'#a4cb78');
            const ponta=v(r+curva,h,.016*Math.sin(i*4),'#ffffd2');
            triangulo(a0,b0,a1);
            triangulo(a1,b0,b1);
            triangulo(a1,b1,ponta);
        }
    }
  });
}
export const capim=capinzal([[0,0,1,11],[.32,-.14,.72,7],[-.26,.17,.57,6]]);
export const tufo=capinzal([[0,0,1,6]]);

export const samambaia=malhaOrganica(({folha,caule})=>{
    caule(-.365,.04,.048,.022,5);
    for(let i=0;i<9;i++){
        const h=.27+.09*(i%3);
        folha(0,i*2.4,.59-i*.025,.12,h,.16,'#859571','#e6f5d4','#fffcc6');
    }
});

// Dois lombos de terra sob as mudas. As pontas e as laterais terminam
// abaixo da relva para que a fileira não pareça uma sequência de placas.
export function leira(x,inicio,fim){
    return malhaOrganica(({ponto,triangulo})=>{
        const n=Math.ceil((fim-inicio)/.24);
        let anterior;
        for(let i=0;i<=n;i++){
            const z=inicio+(fim-inicio)*i/n, fase=direcao(x,z);
            const borda=i===0||i===n;
            const secao=[-.49,-.19,0,.19,.49].map((u,j)=>{
                const a=fase*2.6+j*3.7,oscilacao=Math.sin(a);
                const lado=j===0||j===4;
                const y=borda||lado?-.087:(j===2?-.006:.032)+.011*oscilacao;
                const cor=lado?'#998457':j===2?'#825536':oscilacao>0?'#b78251':'#a67146';
                return ponto(x+u+(lado?.052:.029)*oscilacao,y,z+.041*Math.cos(a),cor);
            });
            if(anterior)for(let j=0;j<4;j++){
                triangulo(anterior[j],secao[j],secao[j+1]);
                triangulo(anterior[j],secao[j+1],anterior[j+1]);
            }
            anterior=secao;
        }
    });
}

export const muda=malhaOrganica(({folha,caule})=>{
    caule(-.095,.24,.021,.013,4);
    for(let i=0;i<6;i++){
        const h=.09+i*.032;
        folha(.022+i*.028,i*2.4,.21-i*.018,.057,h,.071,
            '#477442',i%2?'#7baf46':'#92bb48','#d2df64');
    }
    // Espiga em formação, envolta pelas folhas superiores.
    for(let i=0;i<3;i++)folha(.15,i*volta/3,.064,.041,.123,-.077,'#85933e','#f3b531','#ffe894');
});

export const girassol=malhaOrganica(({ponto,triangulo,folha,caule})=>{
    const h=1.05;
    caule(-.12,h,.045,.03,6);
    for(let i=0;i<5;i++){
        folha(.16+i*.15,i*2.4+.6,.32-i*.022,.123-i*.01,.135,.098,
            '#467135',i%2?'#84ac3f':'#719f3d','#bccc59');
    }
    // Duas coroas defasadas, com bases alaranjadas e pontas iluminadas.
    for(const lado of [-1,1]){
        const polar=(a,r,z,cor)=>ponto(Math.cos(a)*r,h+Math.sin(a)*r,z*lado,cor);
        for(let i=0;i<13;i++){
            const a=(i+(lado<0?.5:0))*volta/13;
            const r=.30+.016*Math.sin(i*4);
            const base=polar(a,.086,.019,'#e58516');
            const esq=polar(a-.30,.20,.028,'#ffb311');
            const dir=polar(a+.30,.20,.028,'#ffcd1e');
            const meio=polar(a,.239,.057,'#ffdf33');
            const ponta=polar(a+.045,r,.032,'#fff08a');
            triangulo(base,esq,meio);
            triangulo(base,meio,dir);
            const curva=polar(a-.132,r-.017,.039,'#ffe552');
            const dobra=polar(a+.164,r-.023,.044,'#fff280');
            triangulo(meio,esq,curva);
            triangulo(meio,curva,ponta);
            triangulo(meio,ponta,dobra);
            triangulo(meio,dobra,dir);
        }
        const centro=polar(0,0,.104,'#683122');
        const miolo=[],borda=[];
        for(let i=0;i<16;i++){
            const a=i*volta/16;
            miolo.push(polar(a,.094,.083,i%2?'#a25426':'#87411d'));
            borda.push(polar(a,.142,.048,'#632e1e'));
        }
        for(let i=0;i<16;i++){
            const j=(i+1)%16;
            triangulo(centro,miolo[i],miolo[j]);
            triangulo(miolo[i],borda[i],borda[j]);
            triangulo(miolo[i],borda[j],miolo[j]);
            if(i%2===0){
                const a=i*volta/16;
                const semente=polar(a,.07,.096,'#db9043');
                const esquerda=polar(a-.19,.079,.088,'#a15b28');
                const direita=polar(a+.19,.079,.088,'#a15b28');
                const alto=polar(a,.091,.085,'#db9043');
                triangulo(semente,esquerda,alto);
                triangulo(semente,alto,direita);
            }
        }
    }
});
