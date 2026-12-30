// Details inside the volume of each playable crossing. The walking surface
// and the two pieces of cover are the same boxes used by the simulation.
import * as T from 'three';
import {face} from './details.mjs';
import {brook} from './riachos.mjs';
import {lanePath} from './guardians.mjs';

const pi=Math.PI;
const industrial=use=>['cooling','smelter','relay','switch','freight'].includes(use);
const grove=use=>['mycelium','nursery','prism'].includes(use);
const crest=b=>b.boxes[(b.boxes.length-1)/2];
const across=(b,o)=>b.alongX?o.d:o.w;
const along=(b,o)=>b.alongX?o.w:o.d;
const point=(b,o,u,y,v)=>[o.x+(b.alongX?u:v),y,o.z+(b.alongX?v:u)];
const size=(b,w,h,d)=>b.alongX?[w,h,d]:[d,h,w];

// A culvert, too low for a character. Recessed bars show that it blocks
// movement and projectiles while the water can pass under the walking deck.
function arch(k,b,p,o){
    const h=o.h,d=across(b,o),w=along(b,o),lip=h-.24;
    const span=Math.min(1.05,w*.36),rise=lip*.72;
    const body=(x,y,width,height,tone)=>k.box(point(b,o,x,y,0),size(b,width,height,d),tone);
    body(0,h-.115,w,.23,p.soil[0]);
    for(const s of [-1,1])body(s*(w*.5+span)*.5,lip/2,w*.5-span,lip+.018,p.soil[1]);
    for(let j=0;j<14;j++){
        const x=span*((j+.5)/7-1);
        const y=lip-rise+rise*Math.sqrt(Math.max(0,1-(x/span)**2));
        body(x,(lip+y)/2,span/7+.005,lip-y+.038,p.soil[1]);
    }
    for(const side of [-1,1]){
        const f=face(k,o.x+(b.alongX?0:side*d*.5),o.z+(b.alongX?side*d*.5:0),
            (b.alongX?0:pi*.5)+(side===1?0:pi));
        for(let i=-4;i<=4;i++){
            const u=i*span/4.7, y=lip-rise+rise*Math.sqrt(1-(u/span)**2);
            f.box(u,y/2,-.072,.063,y,.078,'#4b4a42');
        }
        for(let j=0;j<11;j++){
            const a=pi*(j+.5)/11;
            const x=(span+.069)*Math.cos(a),y=lip-rise+(rise+.041)*Math.sin(a);
            const length=pi/11*Math.hypot((span+.069)*Math.sin(a),(rise+.041)*Math.cos(a));
            f.box(x,y,.025,length-.018,j===5?.26:.205,.16,j%2?p.soil[0]:p.cap,
                -Math.atan2((rise+.041)*Math.cos(a),(span+.069)*Math.sin(a)));
        }
        for(const s of [-1,1])f.box(s*(span+.08),(lip-rise)/2,.038,.21,lip-rise,.17,p.cap);
    }
}

export function crossing(k,b,p){
    const {boxes,use}=b, top=crest(b);
    const wood=['mooring','fishery','irrigation'].includes(use);
    const metal=industrial(use);
    const deck=wood?'#b88151':metal?'#617581':p.cap;
    const [main,dark,accent]=paint[use];
    if(b.course)brook(k,b,p);
    for(const [i,o] of boxes.entries()){
        const w=along(b,o),d=across(b,o),h=o.h;
        const block=(u,y,v,a,c,l,tone,kind='solid')=>k.box(point(b,o,u,y,v),size(b,a,c,l),tone,[0,0,0],kind);
        if(o===top&&b.course)arch(k,b,p,o);
        else{
            block(0,(h-.09)/2,0,w,h-.09,d,wood?'#61453a':metal?'#394454':p.soil[1]);
            for(const side of [-1,1]){
                for(let y=.19;y<h-.21;y+=.36){
                    block(0,y,side*d/2,w-.026,.285,.09,wood?'#876045':metal?'#495963':p.soil[0]);
                }
                if(wood||metal)block(-w*.36,h*.48,side*(d*.5+.031),.116,h*.92,.112,p.soil[1]);
            }
        }
        const n=Math.max(1,Math.round(w/(wood?.27:metal?.85:.7)));
        for(let j=0;j<n;j++){
            const u=w*((j+.5)/n-.5), color=new T.Color(deck).multiplyScalar(.94+.08*Math.sin(i*2.7+j*5.7));
            const slabs=wood||metal?1:Math.ceil(d/1.15);
            for(let a=0;a<slabs;a++)block(u,h-.047,d*((a+.5)/slabs-.5),w/n-.011,.117,d/slabs-.012,color);
            if(wood)for(const s of [-1,1])block(u,h+.017,s*(d*.5-.23),.047,.015,.048,'#604437');
            if(metal)for(let t=-2;t<=2;t++)block(u+t*w/n*.13,h+.018,0,.036,.014,d*.55,'#435360');
        }
        for(const s of [-1,1]){
            const v=s*(d*.5-.115);
            block(0,h+.035,v,w-.014,.108,.208,wood?'#835337':metal?'#323b45':p.soil[0]);
            if(metal)block(0,h+.093,v,w*.68,.012,.14,use==='relay'?'#55ecef':'#f5b23b',use==='relay'?'light':'solid');
            if(use==='mill'||use==='lotus'){
                block(0,h+.068,v,w-.035,.168,.254,main);
                block(0,h+.157,v,w-.048,.044,.23,dark);
                if(o===top)for(const sign of [-1,1]){
                    block(sign*(w*.5-.19),h*.51,v,.315,h+.24,.347,main);
                    block(sign*(w*.5-.19),h+.149,v,.37,.122,.397,dark);
                }
            }else if(wood&&o===top){
                for(let j=-1;j<=1;j++){
                    const u=j*w*.423;
                    k.part(drum,point(b,o,u,h*.5,v),[.156,h+.24,.156],dark);
                    for(const r of [.23,.32,.87])
                        k.part(drum,point(b,o,u,h*r,v),[.173,.057,.173],accent);
                }
                for(const j of [-1,1])k.rod(point(b,o,0,.073,v),point(b,o,j*w*.42,h-.067,v),.092,main);
            }
        }
    }
    // Sloped runners for the port's cargo dollies and the slipway cradle.
    // The walking line and its step heights are unchanged.
    if(['freight','mooring','smelter'].includes(use)){
        for(const side of [-1,1]){
            const end=boxes.at(side<0?0:-1);
            const run=Math.abs(b.alongX?end.x-top.x:end.z-top.z)+along(b,end)/2;
            const high=along(b,top)*.5;
            const a=Math.atan2(top.h-end.h,run-high),len=Math.hypot(run-high,top.h-end.h);
            const tilt=b.alongX?[0,0,-side*a]:[side*a,0,0];
            for(const s of [-1,1]){
                const v=s*(across(b,end)/2-.686);
                for(const [y,width,tone] of [[.015,.245,dark],[.055,.123,wood?'#d59551':'#9babae']]){
                    const centre=point(b,top,side*(run+high)*.5,(top.h+end.h)*.5+y,v);
                    k.box(centre,size(b,len,.057,width),tone,tilt);
                    if(side===1)k.box(point(b,top,0,top.h+y,v),size(b,high*2,.057,width),tone);
                }
            }
        }
    }
}

const roof=new T.CylinderGeometry(.4,1,1,4,1,false,pi/4);
const drum=new T.CylinderGeometry(1,1,1,12);
const crystal=new T.OctahedronGeometry(1);
const paint={
    beacon:['#ebdbb1','#b95139','#fff2a1'],fishery:['#417f86','#743f30','#ffb763'],
    mooring:['#76533d','#3c5056','#daba79'],harvest:['#d49b48','#995530','#ffdb78'],
    rescue:['#997869','#b64735','#f8f4e2'],relay:['#313a52','#202b42','#62f0db'],
    freight:['#985132','#414c54','#f9d049'],switch:['#576d7a','#304046','#f3a436'],
    cooling:['#66535b','#413640','#ff9951'],smelter:['#7b5547','#44363d','#ff713a'],
    shrine:['#b34c34','#5d3837','#ffde81'],archive:['#82523f','#4e3833','#ffc272'],
    lotus:['#b35143','#603231','#ffc764'],sluice:['#417979','#254e54','#ffc877'],
    mill:['#c4a574','#774438','#f6ce73'],irrigation:['#697450','#523b32','#efb856'],
    mycelium:['#645070','#3b394f','#90fbeb'],nursery:['#465773','#322d53','#ff86de'],
    prism:['#47728c','#3c435b','#7cfcff'],sundial:['#b0ad80','#696555','#f4c264'],
};

// Keep the wide, low section clear above the firing line. Mount the tall
// machinery or light at a single end and align it with its shot collider.
export function fixture(k,b){
    const {breastwork:o,pier:t,use}=b,[main,dark,accent]=paint[use];
    const w=along(b,o),d=across(b,o),h=o.base,foot=t.base;
    const block=(u,y,v,l,a,breadth,c)=>k.box(point(b,o,u,h+y,v),size(b,l,a,breadth),c);
    const ring=(r,y,height,c,kind='solid')=>k.part(drum,[t.x,foot+y,t.z],[r,height,r],c,[0,0,0],kind);
    const faces=(dir,fn)=>{
        for(const sign of [-1,1]){
            const angle=(b.alongX?0:pi*.5)+(sign>0?0:pi);
            fn(face(k,dir.x+Math.sin(angle)*d*.5,dir.z+Math.cos(angle)*d*.5,angle));
        }
    };
    const slats=['mooring','fishery','harvest','rescue','archive','irrigation'].includes(use);
    const lantern=['mill','lotus','shrine','beacon'].includes(use);
    const plant=grove(use),tech=industrial(use);
    block(0,.073,0,w,.146,d,dark);
    if(plant){
        for(let i=0;i<8;i++){
            const a=w*((i+.5)/8-.5);
            k.ball(point(b,o,a,h+.45,0),size(b,.24,.45+.038*Math.sin(i),.285),i%2?main:dark);
            for(const s of [-1,1])k.ball(point(b,o,a,h+.54+.1*Math.sin(i*5),.27*s),
                [.044,.05,.05],accent,[0,0,0],'light');
        }
    }else if(use==='harvest'){
        for(let i=-1;i<=1;i++){
            const x=i*w/3;
            block(x,.515,0,w/3-.033,.746,d-.015,main);
            for(const s of [-1,1])block(x+s*.19,.51,0,.048,.79,d+.035,'#845634');
            for(let j=0;j<6;j++)block(x,.218+.117*j,0,w/3-.075,.022,d+.014,j%2?'#c98431':'#ffd884');
        }
    }else if(slats){
        for(let i=0;i<4;i++)block(0,.238+i*.174,0,w-.07,.168,d-.045,main);
        for(const x of [-1,1])block(x*(w*.5-.12),.48,0,.165,.8,d+.017,dark);
    }else if(tech){
        block(0,.48,0,w-.045,.71,d,main);
        faces(o,f=>{
            for(let i=-3;i<=3;i++)f.box(i*.26,h+.455,.009,.13,.455,.036,dark,.24);
            f.box(0,h+.745,.015,w-.18,.056,.055,accent,0,use==='relay'?'light':'solid');
        });
    }else{
        for(let i=0;i<3;i++)for(let j=0;j<4;j++){
            const len=(w-.056)/4;
            block(len*(j-1.5),.257+.23*i,0,len-.012,.223,d-.01,
                new T.Color(main).multiplyScalar(.94+.08*Math.cos(i+4*j)));
        }
    }
    block(0,.861,0,w,.118,d,lantern?dark:main);
    if(use==='sundial'||use==='beacon'){
        // The dial and the coastal marker both point back to the stair.
        faces(o,f=>{
            f.box(0,h+.48,.006,w-.32,.61,.04,dark);
            for(let j=-2;j<=2;j++){
                const x=j*(w-.67)/5;
                f.box(x,h+.48,.042,.251,.251,.047,accent,pi*.25);
                f.box(x,h+.48,.072,.149,.149,.044,main,pi*.25);
            }
        });
    }
    if(use==='mooring'||use==='fishery'){
        // A folded net hangs from the quay rail. The two cable runs
        // stay on the timber face, clear of the lane and the handrail.
        faces(o,f=>{
            const half=w/2-.18;
            for(let i=0;i<10;i++){
                const a=(2*i/10-1)*half, b=(2*(i+1)/10-1)*half;
                for(const side of [-1,1])f.rod(a,h+.50+.216*side,b,h+.50-.216*side,.055,.014,'#d5bd92');
            }
            for(const y of [.277,.722])f.rod(-half,h+y,half,h+y,.061,.025,'#f7ddae');
            for(const j of [-1,1])f.disc(j*half,h+.715,.099,.062,.062,accent);
        });
    }
    if(use==='archive'){
        // Rolled maps stacked on both sides of the scribes' return shelf.
        faces(o,f=>{
            f.box(0,h+.49,.001,w-.37,.639,.041,dark);
            f.box(0,h+.485,.038,w-.38,.044,.061,main);
            for(let j=-3;j<=3;j++)for(const y of [.344,.643]){
                f.disc(j*.256,h+y,.041,.112,.112,'#f6d89f');
                f.ring(j*.256,h+y,.049,.065,.065,'#b47749');
            }
        });
    }
    if(use==='shrine'||use==='lotus'){
        faces(o,f=>{
            f.box(0,h+.464,.008,1.62,.615,.042,dark);
            if(use==='lotus'){
                for(let i=-2;i<=2;i++)f.box(i*.139,h+.471-Math.abs(i)*.036,.047,.091,.375,.038,accent,-i*.55);
            }else{
                f.disc(0,h+.474,.04,.223,.223,accent);
                for(const j of [-1,1])for(let i=0;i<2;i++)
                    f.box(j*.538,h+.415+i*.117,.041,.305-.068*i,.045,.024,accent);
            }
        });
    }
    if(lantern){
        if(use==='beacon'){
            for(let j=0;j<4;j++)ring(.304-j*.021,.084+j*.157,.162,j%2?dark:main);
            ring(.302,.64,.076,dark);
            ring(.218,.777,.244,accent,'light');
            ring(.26,.929,.083,dark);
        }else{
            ring(.287,.13,.26,dark);ring(.315,.287,.07,main);
            ring(.227,.528,.436,accent,'light');
            for(const s of [-1,1])for(const j of [-1,1])
                k.box([t.x+s*.18,foot+.513,t.z+j*.18],[.054,.48,.054],dark);
            ring(.314,.763,.082,dark);
            k.part(roof,[t.x,foot+.879,t.z],[.48,.196,.48],main);
            ring(.087,.99,.06,accent);
        }
    }else if(plant){
        if(use==='prism'){
            for(let i=-1;i<=1;i++)k.part(crystal,point(b,t,i*.16,foot+.37,0),
                [.18,i?.45:.65,.238],i?main:accent,[0,.3,i*.18],i?'solid':'light');
        }else{
            ring(.21,.31,.64,'#e9c7ad');
            k.ball([t.x,foot+.71,t.z],[.365,.309,.344],use==='nursery'?'#c3519f':'#9859b5');
            ring(.331,.59,.054,accent,'light');
            for(let i=0;i<7;i++){
                const a=2*pi*i/7;
                k.ball([t.x+.303*Math.cos(a),foot+.848,t.z+.285*Math.sin(a)],
                    [.055,.044,.054],accent,[0,0,0],'light');
            }
        }
    }else if(use==='harvest'){
        for(const y of [.225,.68]){
            k.box([t.x,foot+y,t.z],[.581,.429,.567],dark);
            faces(t,f=>{
                for(let i=0;i<3;i++)f.box(0,foot+y+.128*(i-1),.005,.59,.09,.081,'#bf7741');
            });
        }
        for(let i=-1;i<=1;i++)for(const j of [-1,1])k.ball(point(b,t,.172*i,foot+.914,j*.106),
            [.106,.11,.102],i===j?'#fdc83b':'#ce4638');
    }else if(use==='mooring'||use==='fishery'||use==='cooling'||use==='smelter'){
        ring(.239,.493,.974,dark);ring(.307,.094,.14,main);ring(.315,.93,.17,main);
        for(let j=0;j<5;j++)ring(.266,.27+j*.115,.083,accent,tech?'light':'solid');
        if(use==='fishery')faces(o,f=>{
            f.disc(0,h+.48,0,.34,.34,'#f2e9c7');
            f.ring(0,h+.48,.011,.302,.302,'#dd6138');
            f.disc(0,h+.48,.016,.16,.16,main);
        });
    }else{
        k.box([t.x,foot+.496,t.z],size(b,.54,.99,.532),dark);
        k.box([t.x,foot+.956,t.z],size(b,.615,.127,.599),main);
        faces(t,f=>{
            if(use==='rescue'){
                f.box(0,foot+.488,-.01,.487,.681,.078,main);
                for(const s of [-1,1])f.box(.084*s,foot+.5,.04,.083,.485,.056,accent,s*.55);
            }else if(tech){
                for(let i=0;i<3;i++)f.disc(0,foot+.243+i*.227,.016,.084,.084,
                    i===2?accent:'#202d38',i===2?'light':'solid');
            }else{
                const wheel=use!=='sundial';
                f.ring(0,foot+.49,.025,.284,.284,accent);
                const hub=wheel?.092:.13;
                f.disc(0,foot+.49,.028,hub,hub,wheel?main:accent);
                for(let i=0;i<8;i++){
                    const a=pi*i/4,x=Math.cos(a),y=Math.sin(a);
                    f.rod(x*(wheel?.077:.154),foot+.49+y*(wheel?.077:.154),x*.25,foot+.49+y*.25,
                        .032,.02,accent);
                }
            }
        });
    }
}

// Keep the junction below both the garden paving and the train track.
// The two shoulders carry the material or service line to the destination.
export function approaches(k,b,p){
    const {use}=b, [,dark,accent]=paint[use];
    const spores=grove(use),glow=use==='relay';
    const cargo=industrial(use)&&!glow;
    const boards=['fishery','mooring','irrigation'].includes(use);
    const track=use==='harvest'||use==='rescue';
    const trim=glow||spores||cargo||boards?dark:p.trim;
    const tone=boards?'#bb8e63':glow?'#53627b':cargo?'#727e88':p.cap;
    const width=cargo?.949:boards?.811:.667;
    for(const path of b.trails){
        const {length,strip,at}=lanePath(path);
        if(spores){
            // Broken stepping stones through the beds. Scatter the spores
            // away from the walking line, on both banks of the path.
            strip(k,0,length,-width,width,.031,trim,true,'ground');
            const n=Math.max(1,Math.ceil(length/.69));
            for(let i=0;i<n;i++){
                const t=(i+.5)*length/n;
                const [x,z]=at(t,.144*Math.cos(i*3));
                k.disc(x,z,.438+.06*Math.sin(i),.405,tone,.043+i%3*.003);
                for(const s of [-1,1]){
                    const [a,c]=at(t,s*(.591+.116*Math.cos(i*2.1+s)));
                    k.disc(a,c,.074,.06,accent,.059,'light');
                }
            }
            continue;
        }
        strip(k,0,length,-width,width,.031,trim,true,'ground');
        for(let i=0,n=Math.ceil(length/(boards?.36:.94));i<n;i++){
            const start=i*length/n+.009,end=(i+1)*length/n-.009;
            strip(k,start,end,-width+.062,width-.062,.036,tone,false,'ground');
            if(glow||cargo||track)for(const side of [-1,1]){
                const w=side*(track?.344:glow?.58:.78);
                const c=track?use==='rescue'?'#99b2bd':'#a47848':accent;
                const len=cargo?(end-start)*.61:end-start;
                const half=cargo?.076:.037;
                strip(k,start,start+len,w-half,w+half,.041,c,false,glow?'light':'ground');
                if(cargo)strip(k,start,end,side*.52-.034,side*.52+.034,.04,dark,false,'ground');
            }
        }
    }
    const top=crest(b),h=top.h+.027;
    if(use==='sundial'){
        for(const [r,y,tone] of [[1.19,h,dark],[1.10,h+.006,accent],[.978,h+.011,'#697b6d'],
            [.46,h+.017,accent],[.384,h+.023,'#c98933']])k.disc(top.x,top.z,r,r,tone,y);
        for(let j=0;j<16;j++){
            const a=j*pi/8;
            const [x,,z]=point(b,top,.732*Math.cos(a),h,.732*Math.sin(a));
            k.ground(x,z,j%2?.20:.353,j%2?.056:.11,accent,-a,h+.022);
        }
    }else if(use==='shrine'||use==='archive'){
        // Dyed runners climb each tread. Under the red shrine a brass
        // leaf marks the altar, the archive only carries two black borders.
        const shrine=use==='shrine';
        for(const o of b.boxes){
            const len=along(b,o);
            if(shrine)k.box(point(b,o,0,o.h+.019,0),size(b,len-.009,.018,1.58),'#ae3730');
            for(const s of [-1,1]){
                k.box(point(b,o,0,o.h+.028,s*.701),size(b,len-.017,.017,.065),shrine?accent:dark);
                k.box(point(b,o,0,o.h+.026,s*.608),size(b,len-.017,.018,.031),accent);
            }
        }
        if(shrine)for(let j=-2;j<=2;j++){
            const a=j*pi/5;
            k.ball([top.x+.43*Math.sin(a),h+.014,top.z+.281-.44*Math.cos(a)],
                [.106,.012,.328],accent,[0,-a,0],'ground');
        }
    }else if(spores){
        for(const [i,o] of b.boxes.entries())for(const s of [-1,1]){
            const [x,,z]=point(b,o,0,0,s*(.812+.103*Math.cos(i*2+s)));
            k.disc(x,z,.082,.064,accent,o.h+.019,'light');
        }
    }else if(use==='rescue'){
        for(const o of b.boxes)for(const s of [-1,1]){
            k.box(point(b,o,0,o.h+.014,s*.344),size(b,along(b,o)-.023,.017,.079),'#92b3c9');
        }
    }else if(glow||cargo){
        // Cables and rail stripes line up with the alley approaches.
        for(const o of b.boxes)for(const s of [-1,1]){
            const w=along(b,o),v=s*.58;
            k.box(point(b,o,0,o.h+.015,v),size(b,w-.013,.024,.102),dark);
            k.box(point(b,o,0,o.h+.031,v),size(b,w*(cargo?.64:.96),.012,.052),accent,
                [0,0,0],glow?'light':'solid');
        }
    }
}
