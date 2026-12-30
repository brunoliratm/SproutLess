// Exclusive districts for Escolta. All coordinates are authored in metres.
import { Kit, face, pictogram } from './details.mjs';
import { rounded, stations } from './escolta.mjs';
import { planLongDistrict } from './tactics.mjs';
import { lookout } from './relevo.mjs';

const room=(name,x,z,w,d,kind,roof,height,doors='NESW',props=[])=>({name,x,z,w,d,kind,roof,height,doors:[...doors].map(side=>[side,0,4.2]),props});
const block=(name,x,z,w,d,kind,roof,height)=>({...room(name,x,z,w,d,kind,roof,height,''),solid:true});
const terrace=(name,x,z,w,d,h,side,run)=>{
    const count=Math.ceil(h/.25),rise=h/count,tread=run/count,width=3.6;
    const horizontal=side==='W'||side==='E',sign=side==='W'||side==='N'?-1:1;
    const length=count*tread,edge=horizontal?w/2:d/2;
    const box=(x,z,w,d,h)=>({x,z,w,d,h});
    const deck=box(x,z,w,d,h);
    const steps=Array.from({length:count},(_,i)=>{
        const off=sign*(edge+(i+.5)*tread);
        return box(x+(horizontal?off:0),z+(horizontal?0:off),horizontal?tread:width,horizontal?width:tread,h-i*rise);
    });
    return {name,x,z,w,d,h,side,count,rise,tread,width,boxes:[deck,...steps],bounds:box(x+(horizontal?sign*length*.5:0),z+(horizontal?0:sign*length*.5),w+(horizontal?length:0),d+(horizontal?0:length),h)};
};

export const longDesigns={
    farol:{
        half:[65,40],
        controls:[[-49,-13],[-35,-13],[-28,-22],[-9,-22],[-9,2],[5,2],[5,21],[22,21],[22,7],[34,7],[41,14],[49,14]],
        rooms:[
            room('Mercado da Enseada',-43,8,17,14,'fishmarket','arcade_wood',6.1,'NSE'),
            room('Estaleiro das Velas',-45,-29,15,10,'boatyard','boat_shed',6.5,'NES'),
            block('Conservas da Maré',-21.8,-6,15.5,16,'fishmarket','gable',8.0),
            room('Oficina dos Mestres',-24,17,16,16,'boatyard','boat_shed',6.3,'NEW'),
            block('Casa de Sinais do Farol',-4,-32,11,10,'boatyard','tower',9.6),
            block('Armazém do Sal',12,-11,16,14,'fishmarket','gable',7.3),
            room('Galeria dos Mestres de Rede',18,33,19,9,'fishmarket','arcade_wood',5.8,'NEW'),
            room('Doca Seca do Leste',36,-20,23,16,'boatyard','boat_shed',7.0,'NESW'),
            room('Mercado do Peixe Vivo',43,-3,14,12,'fishmarket','arcade_wood',5.9,'NSW'),
            block('Casa das Cartas Náuticas',-5,30,10,12,'fishmarket','gable',7.3),
            block('Armazém das Cordas',49,31,14,11,'boatyard','boat_shed',6.7),
            block('Depósito dos Botes',-53,29,13,12,'boatyard','gable',6.4),
            block('Casa da Capitania',-1,10,7,9,'fishmarket','gable',6.9),
        ],
        terraces:[terrace('Mirante da Enseada',-18.1,-29.4,8,7,3.25,'W',12),terrace('Pátio elevado das redes',12.7,14.6,7.2,8,2.5,'N',12)],
        banks:[[-46,-8,14,5],[36,29,8,18]],
        coverAnchors:[[-52,-32],[-52,19],[-14,12],[26,-31],[51,-18],[14,14],[-13,-32]],
        pickups:[[-49,1],[-20,-31],[-14,18],[2,-15],[26,29],[43,2],[48,-29]],
    },
    vulcao:{
        half:[70,43],
        controls:[[-53,12],[-39,12],[-32,2],[-18,2],[-18,-19],[3,-19],[3,-5],[16,-5],[16,16],[32,16],[38,8],[53,8]],
        rooms:[
            room('Usina do Basalto',-48,-9,22,14,'forge','forge',7.5,'NSE'),
            block('Chaminés da Fundição',-35,-26,16,14,'forge','tower',10.2),
            room('Expedição de Minérios',-41,29,18,17,'mine','cavern',6.5,'NEW'),
            block('Forno de Revérbero',-7,11,17,12,'forge','forge',8.8),
            room('Galeria dos Veios',-6,-31,19,13,'mine','cavern',6.7,'NESW'),
            room('Laboratório da Obsidiana',12,-31,10,13,'forge','tower',6.6,'NES'),
            block('Casa das Caldeiras',27,-9,15,19,'forge','forge',9.4),
            room('Pátio dos Lingotes',36,-27,23,16,'forge','vault',7.0,'NESW'),
            room('Túnel de Ventilação',4,28,18,16,'mine','cavern',7.0,'NSE'),
            block('Torre de Refrigeração',26,31,14,15,'forge','tower',10.8),
            room('Separação de Escória',48,26,19,15,'forge','forge',6.7,'NSW'),
            block('Estação da Pedra Negra',53,-7,17,14,'mine','cavern',7.0),
            block('Depósito dos Martelos',-23.5,23,12,18,'forge','vault',7.2),
        ],
        terraces:[terrace('Posto da caldeira',-25,-32,8,7,3.5,'E',12),terrace('Carregador da forja',9,12,7,7,3.0,'N',10.8)],
        banks:[[13,-14,4.5,13],[39,-7,5,14]],
        coverAnchors:[[-58,-25],[-48,2],[-27,15],[-10,-9],[9,4],[33,-16],[55,32]],
        pickups:[[-50,-1],[-31,22],[-10,-30],[-8,5],[23,-24],[35,27],[53,-16]],
    },
    fungos:{
        half:[62,42],
        controls:[[-45,-19],[-32,-19],[-26,-6],[-14,-6],[-14,19],[5,19],[11,7],[24,7],[24,-18],[36,-18],[45,-9]],
        rooms:[
            room('Cúpula dos Micélios',-42,2,19,16,'mycelium','cap',6.6,'NES'),
            block('Núcleo das Grotas',-19,-25,14,15,'grotto','cavern',8.7),
            room('Berçário Luminoso',-46,-32,12,11,'mycelium','cap',5.8,'NE'),
            room('Salão dos Esporos',-36,24,20,16,'mycelium','cap',6.8,'NESW'),
            block('Muralha de Cristal',0,4,14,14,'grotto','cavern',9.0),
            room('Gruta dos Cogumelos',1,-27,19,15,'grotto','cavern',6.7,'NESW'),
            block('Santuário das Brumas',9.5,-12.55,8.4,10.4,'mycelium','cap',8.2),
            block('Anfiteatro de Micélio',4,31,13,13,'mycelium','cap',7.3),
            room('Pavilhão das Hifas',21,29,20,16,'mycelium','cap',6.4,'NEW'),
            room('Gruta dos Prismas',39,8,16,17,'grotto','cavern',6.9,'NESW'),
            block('Colônia de Safira',43,-31,15,13,'mycelium','cap',8.0),
            room('Casa das Lanternas',17,-33,11,11,'mycelium','cap',5.8,'NES'),
            block('Guardião das Raízes',-20,32,11,13,'grotto','cavern',7.5),
            block('Vigília dos Fungos',48,29,15,14,'mycelium','cap',7.7),
        ],
        terraces:[terrace('Platô das Esporas',-3,-10,7,8,2.75,'N',10.8),terrace('Sacada das Hifas',15.5,-.5,7,7,3.25,'N',12)],
        banks:[[-8,30,7,17],[47,-20,14,5]],
        coverAnchors:[[-51,16],[-31,-32],[-25,12],[5,-13],[16,13],[41,-3],[51,18]],
        pickups:[[-37,-10],[-42,16],[-17,29],[4,-8],[12,30],[37,-28],[49,6]],
    },
    fazenda:{
        half:[72,44],
        controls:[[-55,19],[-42,19],[-42,-10],[-31,-23],[-10,-23],[5,-11],[25,-11],[31,7],[55,7]],
        rooms:[
            room('Estábulo da Cooperativa',-57,-1,15,21,'barn','gambrel',6.9,'NES'),
            block('Silos da Colheita',-27,-5,19,17,'farmshop','silo',8.7),
            room('Bazar dos Lavradores',-55,-28,19,15,'farmshop','gable',6.1,'NESW'),
            room('Celeiro do Pomar',-30,26,19,19,'barn','gambrel',7.5,'NSE'),
            block('Casa das Sementes',-8,5,17,16,'farmshop','silo',8.2),
            room('Estufa dos Rabanetes',-13,-34,20,10,'greenhouse','glass',6.2,'NEW'),
            room('Galpão da Irrigação',12,-30,20,14,'farmshop','gable',6.8,'NESW'),
            room('Estufa dos Girassóis',18,17,19,17,'greenhouse','glass',6.3,'NESW'),
            block('Celeiro da Aveia',43,-22,19,17,'barn','gambrel',8.0),
            room('Feira do Leste',53,25,24,16,'farmshop','gable',6.2,'NSW'),
            block('Casa das Abelhas',0,32,14,17,'farmshop','gable',6.7),
            block('Armazém do Milho',-15,27,10,11,'barn','gambrel',7.3),
            block('Silos da Água',62,-16,11,16,'farmshop','silo',8.9),
        ],
        terraces:[terrace('Rampa do pomar',-33.9,9.5,8,8,3,'E',10.8),terrace('Tribuna do leilão',35.4,-4.8,8,7,2.75,'E',12)],
        banks:[[-46,32,9,20],[34,23,6,16]],
        coverAnchors:[[-57,30],[-35,4],[-30,-33],[-5,-11],[9,2],[27,31],[41,14],[57,-34]],
        pickups:[[-56,9],[-36,-32],[-34,13],[-6,19],[12,-22],[27,4],[56,18]],
    },
    canais:{
        half:[65,43],
        controls:[[-49,0],[-36,0],[-36,24],[-17,24],[-17,7],[-2,-5],[14,-5],[14,-23],[32,-23],[36,-8],[49,-8]],
        rooms:[
            room('Casa de Chá das Garças',-49,18,15,17,'teahouse','pagoda',6.4,'NES'),
            room('Pavilhão das Sombras',-46,-20,20,15,'pavilion','pagoda_walk',6.8,'NESW'),
            block('Mosteiro do Lago',-25,3,13,17,'shrine','pagoda_grand',8.8),
            room('Galeria das Barcas',-25,34,13,9,'pavilion','pagoda_walk',5.7,'NES'),
            block('Torre dos Sinos de Água',-5,20,15,14,'shrine','pagoda',9.0),
            room('Casa dos Oleiros',-18,-28,19,18,'teahouse','pagoda',6.5,'NESW'),
            room('Mercado das Lanternas',2,-22,14,13,'pavilion','pagoda',6.0,'NESW'),
            block('Palácio dos Ciprestes',27,5,18,16,'shrine','pagoda_grand',8.4),
            room('Salão das Pontes',9,29,18,16,'pavilion','pagoda_walk',6.4,'NESW'),
            room('Entreposto das Águas',46,13,19,16,'teahouse','pagoda',6.1,'NSW'),
            block('Arquivo dos Peixes Lunares',48,-30,15,14,'archive','pagoda',8.1),
            block('Templo do Pôr do Sol',33,31,16,17,'shrine','pagoda_grand',8.7),
            block('Jardim da Porta Azul',-9,35,9,10,'archive','pagoda',6.7),
            block('Casa das Bombas',-10,-11.25,6.5,12,'archive','pagoda_walk',7.4),
        ],
        terraces:[terrace('Ponte de observação',-9,5,7,7,2.75,'E',10.8),terrace('Mirante das águas',42.2,-17.4,7.5,7.5,3.25,'E',12)],
        banks:[[-36,34,5,14],[35,-32,5,14]],
        coverAnchors:[[-54,-32],[-52,32],[-31,-13],[-23,17],[-2,8],[19,-11],[38,25],[52,0]],
        pickups:[[-49,-8],[-45,30],[-22,-16],[-10,13],[8,20],[29,-32],[49,2]],
    },
    porto:{
        half:[70,41],
        controls:[[-53,-17],[-39,-17],[-30,-7],[-30,13],[-11,13],[-3,-3],[15,-3],[15,17],[36,17],[42,9],[53,9]],
        rooms:[
            room('Oficina do Pórtico',-54,3,16,18,'garage','vault',7.1,'NES'),
            block('Armazém Frigorífico',-17,-10,17,20,'warehouse','warehouse',8.8),
            room('Centro de Triagem Oeste',-46,27,22,15,'warehouse','vault',7.1,'NEW'),
            block('Depósito dos Contêineres',-30,-31,18,13,'warehouse','warehouse',8.4),
            room('Terminal dos Conferentes',-6,-28,20,15,'warehouse','warehouse',6.9,'NESW'),
            block('Torre da Capitania',2,15,14,15,'garage','tower',10.5),
            room('Oficina de Rebocadores',23,-21,23,17,'garage','vault',7.0,'NESW'),
            block('Armazém da Granelaria',36,0,17,14,'warehouse','warehouse',8.3),
            room('Posto de Carga dos Trilhos',24,31,20,13,'warehouse','warehouse',6.8,'NESW'),
            room('Pátio dos Operadores',54,-13,19,16,'garage','vault',7.0,'NSW'),
            block('Porto Seco',53,29,18,13,'warehouse','warehouse',8.0),
            block('Depósito das Âncoras',-16,29,17,14,'warehouse','warehouse',7.0),
            block('Torre de Controle de Guindastes',12,-32,11,10,'garage','tower',9.4),
        ],
        terraces:[terrace('Plataforma de inspeção',-37.85,2,7,8,3,'S',10.8),terrace('Doca elevada do leste',20.9,-5.1,8,8,3.5,'S',12)],
        banks:[[-52,-28,6,16],[52,4,13,4.5]],
        coverAnchors:[[-58,-30],[-51,14],[-34,24],[-14,-33],[7,1],[29,-7],[39,30],[58,-29]],
        pickups:[[-53,-7],[-44,15],[-16,20],[-2,-16],[21,-9],[28,24],[53,-3]],
    },
    outono:{
        half:[63,40],
        controls:[[-47,14],[-34,14],[-30,-8],[-16,-20],[3,-20],[3,2],[18,2],[25,19],[36,19],[41,-14],[47,-14]],
        rooms:[
            room('Arquivo da Montanha',-46,-3,17,16,'archive','pagoda',6.4,'NES'),
            room('Pavilhão das Folhas de Bronze',-46,30,16,11,'shrine','pagoda_walk',6.1,'NEW'),
            block('Pagode dos Ancestrais',-18,4,15,18,'shrine','pagoda_grand',9.5),
            block('Salão dos Estandartes',-31,-29,14,11,'archive','pagoda',7.3),
            room('Mosteiro das Figuras de Pedra',-7,-32,21,10,'shrine','pagoda',6.5,'NESW'),
            room('Casa dos Escribas',-7,23,18,15,'archive','pagoda',6.3,'NESW'),
            block('Templo das Sete Espadas',19,-15,17,16,'shrine','pagoda_grand',9.1),
            room('Galeria da Lua Rubra',17,29,14,12,'archive','pagoda_walk',6.4,'NESW'),
            block('Torre do Sino de Outono',32,-31,13,13,'shrine','pagoda',9.0),
            room('Jardim dos Mestres',49,14,13,16,'shrine','pagoda',6.2,'NSW'),
            block('Casa das Máscaras',51,32,14,9,'archive','pagoda',7.5),
            block('Palácio das Folhas',-26,30,13,12,'shrine','pagoda_grand',8.3),
            room('Oficina dos Sinetes',48,-28,16,12,'archive','pagoda',6.1,'NES'),
        ],
        terraces:[terrace('Altar dos mirantes',-6,-4,8,7,3.25,'N',12),terrace('Garatéia das lanternas',29,6,7,7,3,'N',10.8)],
        banks:[[-1,7,13,4.5],[12,-27,13,4.5]],
        coverAnchors:[[-53,-25],[-38,22],[-25,-1],[-18,-33],[-2,12],[10,-8],[30,29],[49,-5]],
        pickups:[[-49,4],[-37,-22],[-15,19],[-8,-7],[13,13],[31,-23],[49,3]],
    },
};

export const longIds=Object.keys(longDesigns);
export const longRoutes=Object.fromEntries(longIds.map(id=>[id,stations(rounded(longDesigns[id].controls,2.2))]));
export function planLong(id){
    const design=longDesigns[id];
    if(!design)throw Error('Distrito de Escolta desconhecido: '+id);
    const plan=planLongDistrict(id,design,longRoutes[id]);
    // Keep the high route useful under fire. A tall corner is for reloading,
    // and a shorter breastwork on the other side allows shooting over it.
    plan.parapets=[];
    for(const t of plan.terraces){
        const alongX=t.side==='N'||t.side==='S';
        const sign=t.side==='N'||t.side==='W'?1:-1;
        for(const dir of [1,-1]){
            const long=dir>0?2.26:2.72,wide=.56;
            const w=alongX?long:wide,d=alongX?wide:long;
            const x=t.x+(alongX?dir:sign)*((t.w-w)*.5-.16);
            const z=t.z+(alongX?sign:dir)*((t.d-d)*.5-.16);
            const o={x,z,w,d,base:t.h,h:t.h+(dir>0?1.88:.89)};
            plan.obstacles.push(o);
            plan.parapets.push(o);
        }
    }
    plan.banks=design.banks.map(([x,z,w,d])=>{
        const alongX=w>d,length=Math.max(w,d),width=Math.min(w,d);
        const steps=Math.floor((length-3.4)/2),tread=(length-3.4)/(2*steps);
        const boxes=[];
        // A continuous route up one side and down the other. The path narrows
        // near its feet so approaching players can also stay at street level.
        const overlaps=(o,m)=>Math.abs(o.x-x)<(o.w+w)/2+m&&Math.abs(o.z-z)<(o.d+d)/2+m;
        if(plan.obstacles.some(o=>overlaps(o,1.18))||
           plan.critical.some(([x,z])=>overlaps({x,z,w:0,d:0},1.18)))
            throw Error(id+' acesso obstruído junto ao talude '+[x,z]);
        for(let i=-steps;i<=steps;i++){
            const u=Math.abs(i);
            const offset=i?Math.sign(i)*(1.7+(u-.5)*tread):0;
            const span=width*(1-.21*(u/steps)**2);
            const len=i?tread:3.4;
            const o={x:x+(alongX?offset:0),z:z+(alongX?0:offset),w:alongX?len:span,d:alongX?span:len,
                h:(steps+1-u)*.22};
            plan.walkable.push(plan.obstacles.length);
            plan.obstacles.push(o);
            boxes.push(o);
        }
        plan.clearRegions.push({x,z,w,d,h:boxes[steps].h});
        return {alongX,boxes,steps};
    });
    for(const bank of plan.banks)lookout(plan,bank);
    return plan;
}

const terracePalette={
    farol:['#b1aa96','#e2d5b4','#7b8f87','#506970'],vulcao:['#6b6265','#a79a8b','#aa7559','#e1a465'],
    fungos:['#81718a','#bfaac7','#8b9b9d','#a7dbc5'],fazenda:['#ac936b','#dbc596','#a78452','#71583e'],
    canais:['#949d88','#d9ccb1','#ae7161','#607f77'],porto:['#7c9294','#bcc5b8','#839492','#c8aa60'],
    outono:['#a6a08b','#dbceb1','#9d6e55','#a9855e'],
};
export function drawTerraces(asset,plan){
    const [stone,cap,trim,mark]=terracePalette[plan.id];
    const k=new Kit(295+plan.id.length);
    for(const t of plan.terraces){
        const deck=t.boxes[0];
        k.box([deck.x,deck.h*.5,deck.z],[deck.w,deck.h,deck.d],stone);
        // The main entry and the centre of the landing stay clear.
        for(const o of t.boxes){
            if(o!==deck)k.box([o.x,o.h*.5,o.z],[o.w,o.h,o.d],stone);
            if(o===deck){
                const nx=Math.ceil(o.w/1.65),nz=Math.ceil(o.d/1.55);
                for(let ix=0;ix<nx;ix++)for(let iz=0;iz<nz;iz++)
                    k.ground(o.x+((ix+.5)/nx-.5)*o.w,o.z+((iz+.5)/nz-.5)*o.d,
                        o.w/nx-.022,o.d/nz-.022,(ix*2+iz)%9?cap:stone,0,o.h+.014);
                // Inlaid compass rose on each lookout.
                k.disc(o.x,o.z,.91,.91,trim,o.h+.021);
                k.disc(o.x,o.z,.78,.78,cap,o.h+.024);
                for(let j=0;j<8;j++){
                    const a=Math.PI*j/4;
                    k.ground(o.x+.56*Math.sin(a),o.z+.56*Math.cos(a),.08,j%2?.23:.5,mark,a,o.h+.028);
                }
                k.disc(o.x,o.z,.21,.21,mark,o.h+.032);
            }else k.ground(o.x,o.z,o.w-.035,o.d-.035,cap,0,o.h+.012);
            for(const side of ['N','S','E','W']){
                const horizontal=side==='N'||side==='S',sign=side==='N'||side==='W'?-1:1;
                const length=horizontal?o.w:o.d;
                const f=face(k,o.x+(horizontal?0:sign*(o.w/2+.009)),o.z+(horizontal?sign*(o.d/2+.009):0),side==='N'?Math.PI:side==='E'?Math.PI/2:side==='W'?-Math.PI/2:0);
                f.box(0,o.h-.09,.025,length-.03,.12,.035,trim);
                if(o===deck){
                    f.box(0,.18,.025,length-.07,.12,.035,trim);
                    for(let j=0;j<Math.floor(length/2.4);j++){
                        const u=-length/2+(j+.5)*length/Math.floor(length/2.4);
                        f.box(u,o.h*.51,.035,.80,o.h*.42,.04,trim);
                        if(j%2===0)pictogram(f,u,o.h*.51,.24,.04,'leaf',cap,mark);
                    }
                }
            }
        }
        const horizontal=t.side==='W'||t.side==='E';
        for(const o of t.boxes.slice(1))k.ground(o.x,o.z,horizontal?.09:o.w*.88,horizontal?o.d*.88:.09,mark,0,o.h+.018);
        for(let j=0;j<6;j++){
            const q=t.x-t.w/2+(j+.5)*t.w/6;
            k.ground(q,t.z-t.d/2+.26,t.w/6*.82,.09,mark,0,t.h+.018);
        }
    }
    for(const o of plan.parapets){
        const height=o.h-o.base,wide=o.w>o.d;
        k.box([o.x,o.base+height/2,o.z],[o.w,height,o.d],stone);
        k.box([o.x,o.h-.072,o.z],[o.w+.05,.145,o.d+.05],trim);
        for(const sign of [-1,1]){
            const f=face(k,o.x+(wide?0:o.w/2*sign),o.z+(wide?o.d/2*sign:0),
                wide?(sign>0?0:Math.PI):sign*Math.PI/2);
            const w=Math.max(o.w,o.d);
            f.box(0,o.base+.135,.015,w-.06,.16,.046,trim);
            f.box(0,o.h-.235,.012,w-.08,.055,.034,mark);
            for(let j of [-1,1])f.box(j*(w*.5-.13),o.base+height*.5,.009,.16,height-.22,.057,cap);
            if(height>1.1)pictogram(f,0,o.base+height*.5,.36,.04,'leaf',cap,mark);
        }
    }
    k.flush(asset);
}
