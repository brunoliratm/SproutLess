// Tactical geometry for the native arenas. This is the single source of truth
// for rooms, cover and ceilings exported to the simulation. All dimensions
// are metres in the original world coordinates; geometry and colliders are
// built together.
import * as T from 'three';
import { Kit, face, pictogram, miniFlower } from './details.mjs';
import { gardenDesign, lanePath } from './guardians.mjs';
import { placeHeights, lookout } from './relevo.mjs';
import { stationFloor } from './bases.mjs';
import { apronRadius, laneHalf, gateRadius, bedRadius } from './canteiros.mjs';
import { varandas } from './varandas.mjs';
import { routes } from './escolta.mjs';
import { caminhosDaFazenda, direcao, leira, muda, samambaia, soloDoMapa, tufo } from './folhagem.mjs';

const PI=Math.PI, TAU=PI*2, wallThickness=.43;
const box=new T.BoxGeometry(), cylinder=new T.CylinderGeometry(1,1,1,12);
const cone=new T.ConeGeometry(1,1,10), sphere=new T.SphereGeometry(1,10,6);
const smallSphere=new T.SphereGeometry(1,6,3);
const rock=new T.IcosahedronGeometry(1,1), chip=new T.IcosahedronGeometry(1,0);
const torus=new T.TorusGeometry(1,.07,6,22);
const arch=new T.TorusGeometry(1,.095,6,20,PI);
// Rectangular four-sided hipped roof, in local coordinates with no diagonal
// scaling of the rectangular footprint.
const hip=new T.BufferGeometry();
hip.setAttribute('position',new T.Float32BufferAttribute([
    -.5,-.5,-.5, -.5,-.5,.5, -.26,.5,.26, -.5,-.5,-.5, -.26,.5,.26, -.26,.5,-.26,
    .5,-.5,-.5, .26,.5,-.26, .26,.5,.26, .5,-.5,-.5, .26,.5,.26, .5,-.5,.5,
    -.5,-.5,-.5, -.26,.5,-.26, .26,.5,-.26, -.5,-.5,-.5, .26,.5,-.26, .5,-.5,-.5,
    -.5,-.5,.5, .5,-.5,.5, .26,.5,.26, -.5,-.5,.5, .26,.5,.26, -.26,.5,.26,
    -.26,.5,-.26, -.26,.5,.26, .26,.5,.26, -.26,.5,-.26, .26,.5,.26, .26,.5,-.26
],3));
hip.computeVertexNormals();
const gable=new T.BufferGeometry();
gable.setAttribute('position',new T.Float32BufferAttribute([
    -.5,0,-.5, 0,1,-.5, .5,0,-.5,
    -.5,0,.5, .5,0,.5, 0,1,.5,
    -.5,0,-.5, -.5,0,.5, 0,1,.5, -.5,0,-.5, 0,1,.5, 0,1,-.5,
    .5,0,-.5, 0,1,-.5, 0,1,.5, .5,0,-.5, 0,1,.5, .5,0,.5,
    -.5,0,-.5, .5,0,-.5, .5,0,.5, -.5,0,-.5, .5,0,.5, -.5,0,.5
],3));
gable.computeVertexNormals();
const V=(...v)=>v;
const W=(side,offset=0,width=3.7)=>[side,offset,width];
const O=(type,x,z,w,d,h)=>({type,x,z,w,d,h});
const R=(name,x,z,w,d,kind,doors,props,roof='gable',height=4.7)=>
    ({name,x,z,w,d,kind,doors,props,roof,height});
const C=(kind,x,z,w,d,h)=>({kind,x,z,w,d,h});

// Each layout has a different rhythm and sequence of sheltered spaces.
// Offsets on a wall are measured along that wall, clockwise from its left.
const designs={
    vila:{
        rooms:[
            R('Padaria do Largo',-11,-5,12.5,15,'bakery',
                [W('E',2.5,4.7),W('S',-1.4,4.0),W('N',2.3,3.7)],
                [O('counter',-3.8,-2.2,2.3,3.5,1.17),O('shelf',2.9,-4.7,1.2,2.9,2.15),O('table',2.0,3.9,2.4,1.35,1.05)]),
            R('Oficina dos Ventos',10.8,-12.8,12.4,12.3,'workshop',
                [W('S',-2.0,4.2),W('W',-1.1,4.0),W('N',1.75,3.8)],
                [O('cabinet',-3.6,-3.45,2.5,1.5,2.42),O('crate',3.3,.2,1.7,1.45,1.23),O('table',-2.6,3.4,1.7,2.3,1.02)]),
            R('Estufa Comunitária',9.3,10.9,11.1,10.5,'greenhouse',
                [W('W',0,4.5),W('S',1.3,3.8),W('E',-1.2,3.8)],
                [O('planter',-2.7,-2.1,1.55,3.0,1.0),O('planter',2.65,2.1,1.55,2.9,1.0)],'glass',4.9),
        ],
        covers:[C('crate',-4.75,3.25,2.0,1.25,1.16),C('stone',4.5,-2.0,1.7,1.45,1.35),C('planter',-3.95,-17.05,1.6,1.3,.96),C('crate',4.5,19.7,1.8,1.3,1.23)]
    },
    deserto:{
        rooms:[
            R('Mercado das Tendas',0,-10.8,22,10.6,'market',
                [W('N',0,5.8),W('S',0,5.8)],
                [O('counter',-6.4,1.8,1.6,4.2,1.04),O('counter',6.4,-1.9,1.7,4.2,1.08),O('urn',-4.8,-2.5,1.25,1.25,1.75),O('produce_stall',0,-1.55,2.55,1.55,2.33)],'bazaar',4.90),
            R('Galeria dos Ceramistas',-14.5,-3.2,7.0,15.0,'market',
                [W('S',0,3.9),W('W',2.0,4.0),W('N',0,3.8),W('E',-4.7,3.7)],
                [O('counter',-1.35,1.2,1.35,3.5,1.18),O('urn',1.3,-3.4,1.3,1.30,1.75)],'arcade',4.68),
            R('Casa das Cisternas',14.7,-9.2,7.4,13,'cistern',
                [W('S',0,4.0),W('E',.7,3.9),W('N',0,3.7)],
                [O('well',.9,-2.0,2.1,2.1,1.30),O('urn',-.9,3.8,1.35,1.35,1.75)],'dome',4.8),
            R('Pátio dos Tecelões',-6.8,12.5,12.2,10.5,'market',
                [W('N',1.4,4.2),W('E',-.3,4.2),W('W',.9,3.8),W('S',1.4,4.0)],
                [O('counter',-2.8,0,1.5,3.4,1.11),O('urn',2.5,2.3,1.25,1.25,1.80)],'bazaar',4.62),
        ],
        covers:[C('urn',4.4,-2.1,1.55,1.45,1.5),C('stone',-4.5,3.0,1.85,1.45,1.32),C('counter',12.2,5.8,2.15,1.2,1.10)]
    },
    neve:{
        rooms:[
            R('Estação de Bagagens',0,-11.7,24.2,8.8,'alpine',
                [W('N',0,5.4),W('S',0,5.4),W('W',-.7,4.3),W('E',.5,4.3)],
                [O('baggage_cart',0,-.20,2.40,1.28,2.11),O('cabinet',-7.5,-1.0,3.6,1.5,2.55),O('bench',7.6,1.1,3.6,1.4,1.02),O('crate',-4.0,1.7,1.8,1.4,1.35)],'station',4.9),
            R('Garagem do Teleférico',-12.8,-.55,9.0,13.5,'alpine',
                [W('S',.4,4.3),W('E',-1.0,4.2),W('W',1.8,4.1)],
                [O('cabinet',-1.6,-2.7,1.6,3.4,2.3),O('crate',1.6,2.5,1.6,1.45,1.3)],'snow',4.72),
            R('Abrigo dos Alpinistas',10.8,11.1,13.0,10.6,'lodge',
                [W('N',-2.1,4.2),W('W',0.4,4.2),W('S',2.3,3.9)],
                [O('stove',-3.3,-2.25,1.6,1.7,2.4),O('table',2.7,2.1,2.9,1.5,1.12),O('shelf',3.6,-3.0,1.3,2.2,2.2)],'snow',4.8),
            R( 'Oficina de Trenós',16.9,-2.4,8.8,11.3,'alpine',
                [W('S',.5,4.3),W('W',0,4.2),W('N',-.4,4.1)],
                [O('cabinet',1.6,-2.1,1.45,2.8,2.25),O('crate',-1.5,2.4,1.7,1.5,1.25)],'station',4.58),
        ],
        covers:[C('crate',-4.5,3.7,1.8,1.5,1.24),C('stone',4.8,-1.0,2.0,1.3,1.08),C('bench',-4.1,-18.3,1.6,1.4,1.05)]
    },
    neon:{
        rooms:[
            R('Saguão do Metrô',0,-8.1,11.4,20.2,'terminal',
                [W('N',0,5.4),W('S',0,5.8),W('E',-6.1,4.6),W('W',5.9,4.5)],
                [O('kiosk',-2.85,-4.2,1.35,2.4,2.45),O('ticket_island',0,4.4,2.15,2.35,2.42),O('bench',-2.8,6.7,1.5,2.35,1.1)],'metro',5.6),
            R('Terminal Ômega',-12.0,-11.2,12.6,13.1,'terminal',
                [W('W',2.1,4.6),W('N',1.5,4.3),W('S',-2.0,4.5)],
                [O('console',-3.0,-3.1,1.8,4.1,1.6),O('kiosk',2.7,2.8,1.5,2.3,2.45),O('bench',-3.0,3.7,2.35,1.35,1.1)],'tower',5.05),
            R('Subestação Cobalto',12.2,-1.9,13.0,13.6,'substation',
                [W('E',-1.0,4.6),W('S',-2.7,4.5),W('N',2.0,4.3)],
                [O('power',-3.2,-2.4,2.25,3.0,2.7),O('power',3.1,2.7,1.85,2.9,2.7),O('console',3.2,-4.0,2.3,1.35,1.3)],'tower',5.3),
            R('Galeria das Máquinas',-9.9,12.0,14.2,9.7,'substation',
                [W('N',1.1,4.4),W('E',0,4.5),W('S',-2.0,4.4)],
                [O('power',-3.4,-1.1,2.25,2.65,2.75),O('console',3.2,2.0,2.5,1.4,1.35)],'vault',4.95),
        ],
        covers:[C('console',5.2,7.9,1.8,1.35,1.3),C('kiosk',-4.9,4.8,1.6,1.8,2.3),C('console',9.7,-18.8,1.7,1.6,1.45)]
    },
    farol:{
        rooms:[
            R('Oficina de Barcos',0,-15.0,20.0,9.6,'boatyard',
                [W('N',0,5.6),W('S',0,5.6),W('W',-.4,4.1),W('E',-.3,4.1)],
                [O('boat_cradle',0,-1.0,2.35,3.5,2.02),O('cabinet',-6.2,-1.6,2.5,1.4,2.25),O('crate',-4.6,2.0,1.8,1.4,1.2)],'boat_shed',5.0),
            R( 'Mercado de Peixes',-14.9,-3.8,9.7,13.3,'fishmarket',
                [W('N',.5,4.2),W('E',.1,4.3),W('S',-1.0,4.0)],
                [O('counter',-2.1,-1.2,1.5,4.0,1.1),O('barrel',2.1,3.2,1.5,1.65,1.36),O('crate',1.9,-3.8,1.5,1.4,1.25)],'arcade_wood',4.75),
            R( 'Armazém das Redes',13.0,-3.5,9.9,12.4,'boatyard',
                [W('W',.2,4.4),W('S',-1.0,4.0),W('E',1.4,4.1)],
                [O('barrel',-2.2,1.1,1.85,1.7,1.34),O('cabinet',2.3,-2.4,1.3,2.8,2.35)],'boat_shed',4.86),
            R('Abrigo dos Pescadores',8.8,13.9,13.2,8.5,'fishmarket',
                [W('N',-2.1,4.3),W('W',.4,4.2),W('S',1.9,4.0)],
                [O('counter',-3.0,-1.3,2.4,1.4,1.1),O('barrel',2.7,1.7,1.55,1.55,1.32)],'arcade_wood',4.6),
        ],
        covers:[C('barrel',4.35,2.9,1.55,1.55,1.25),C('crate',-4.4,4.8,1.85,1.3,1.18),C('stone',-7.7,11.1,1.5,2.2,1.2)]
    },
    ruinas:{
        rooms:[
            R('Templo Solar',0,-13.8,18.8,10.6,'temple',
                [W('N',0,5.6),W('S',0,5.7),W('W',.6,4.2),W('E',-.2,4.2)],
                [O('pillar',-5.0,-1.5,1.65,1.65,3.75),O('altar',5.1,1.5,2.4,1.6,1.4),O('ritual_statue',0,-1.5,2.15,1.85,2.75)],'ziggurat',5.05),
            R('Claustro das Palmeiras',-13.4,-.9,8.0,16.2,'cloister',
                [W('E',-4.5,4.1),W('E',3.8,4.2),W('S',.3,4.2),W('W',1.5,3.9)],
                [O('pillar',-1.6,-3.6,1.3,1.3,2.85),O('altar',1.5,2.5,1.8,1.4,1.3)],'ruin',4.70),
            R( 'Arquivo das Cachoeiras',14.6,-5.9,10.4,13.8,'temple',
                [W('N',-1.5,4.0),W('W',-3.9,4.3),W('S',1.35,4.1),W('E',1.4,4.0)],
                [O('pillar',2.3,-2.7,1.6,1.6,3.0),O('altar',-2.5,2.3,1.65,2.4,1.35),O('stone',2.4,4.7,1.5,1.4,1.32)],'ruin',4.88),
            R('Galeria das Estátuas',7.6,13.1,15.5,8.7,'cloister',
                [W('N',-2.0,4.1),W('S',-1.7,4.2),W('W',0,4.2),W('E',.2,3.8)],
                [O('pillar',3.7,1.35,1.35,1.35,2.8),O('altar',-3.6,-1.8,2.4,1.5,1.4)],'ruin',4.56),
        ],
        covers:[C('stone',4.15,2.4,1.65,1.55,1.24),C('pillar',-4.35,4.3,1.35,1.35,2.8),C('stone',-5.0,-6.2,2.1,1.4,1.30)]
    },
    vulcao:{
        rooms:[
            R('Túnel da Forja',0,-10.5,9.4,19.0,'mine',
                [W('N',0,5.4),W('S',0,5.8),W('W',-6.5,4.5),W('E',6.1,4.4)],
                [O('ore',2.75,-4.1,1.35,2.25,1.45),O('mine_cart',0,4.6,2.1,2.65,2.1),O('rock',-2.65,4.0,1.35,1.55,2.65)],'cavern',5.22),
            R('Galeria da Fornalha',-12.0,-10.7,14.6,12.1,'forge',
                [W('W',.9,4.6),W('N',-2.4,4.2),W('S',2.3,4.4)],
                [O('furnace',-3.7,-2.3,2.3,3.0,3.25),O('anvil',2.8,2.5,2.3,1.5,1.40),O('barrel',-3.7,3.8,1.65,1.6,1.4)],'forge',4.96),
            R('Mina Rubra',11.7,-4.6,14.0,13.1,'mine',
                [W('E',1.2,4.4),W('S',-2.6,4.6),W('N',2.1,4.2)],
                [O('rock',3.6,-2.8,2.4,2.0,2.65),O('ore',-3.35,2.0,1.95,2.6,1.45),O('furnace',3.3,4.2,1.9,1.7,2.65)],'cavern',5.05),
            R('Oficina das Caldeiras',-8.7,12.4,13.0,10.5,'forge',
                [W('N',1.1,4.2),W('S',0.8,4.1),W('E',-.3,4.3),W('W',1.0,4.0)],
                [O('anvil',-3.2,-.4,2.3,2.1,1.45),O('furnace',3.2,.4,2.1,2.7,2.8)],'forge',4.78),
        ],
        covers:[C('ore',4.65,5.0,1.7,1.45,1.42),C('rock',-4.4,3.3,1.6,1.6,2.1),C('barrel',7.0,17.0,1.45,1.45,1.25)]
    },
    fungos:{
        rooms:[
            R('Cúpula dos Esporos',-2.1,-12.4,18.5,13.8,'mycelium',
                [W('N',-2.1,5.3),W('S',2.1,5.3),W('W',2.3,4.3),W('E',-2.3,4.2)],
                [O('mushroom_cluster',2.1,-2.15,2.15,2.30,2.75),O('stem',-5.2,-1.6,2.05,2.05,4.3),O('fungus',3.4,2.6,2.4,2.2,1.4),O('crystal',4.8,-3.2,1.65,1.65,2.35)],'cap',5.15),
            R( 'Salão das Lanternas',12.0,1.8,13.6,13.4,'mycelium',
                [W('W',.9,4.6),W('N',2.0,4.3),W('S',-1.8,4.2),W('E',-1.8,3.8)],
                [O('stem',2.5,-1.5,1.85,1.85,4.2),O('fungus',-2.7,2.8,2.4,2.3,1.35),O('crystal',-3.5,-3.0,1.55,1.55,2.25)],'cap',4.83),
            R('Gruta de Safira',-10.8,11.7,13.8,12.1,'grotto',
                [W('N',1.6,4.4),W('E',-.8,4.5),W('S',-1.8,4.1),W('W',1.3,3.9)],
                [O('crystal',-3.1,-1.6,2.0,2.0,2.5),O('fungus',2.8,2.0,1.75,2.2,1.35),O('rock',-3.6,3.8,1.5,1.5,1.36)],'cavern',5.0),
        ],
        covers:[C('fungus',-4.8,3.0,1.8,1.55,1.3),C('crystal',4.55,-3.5,1.55,1.55,2.0),C('rock',8.2,17.8,1.9,1.5,1.35)]
    },
    fazenda:{
        rooms:[
            R('Celeiro da Colheita',-10.8,-9.2,13.0,17.0,'barn',
                [W('E',2.5,4.6),W('N',-2.2,4.3),W('S',2.3,4.3),W('W',-.3,4.2)],
                [O('hay',-3.1,-2.7,2.25,3.0,1.45),O('crate',3.0,3.2,2.2,2.5,2.2),O('shelf',-3.5,4.6,1.3,2.6,2.35)],'gambrel',5.25),
            R('Silo das Sementes',9.5,-13.1,12.5,10.2,'farmshop',
                [W('W',.1,4.3),W('S',-1.8,4.2),W('N',1.8,4.0),W('E',-.35,3.9)],
                [O('counter',-3.15,-.6,1.6,3.1,1.1),O('hay',2.8,-2.4,2.3,2.0,1.4),O('crate',2.9,2.7,1.7,1.4,1.3)],'silo',5.0),
            R('Estufa de Irrigação',10.7,9.6,13.1,10.9,'greenhouse',
                [W('N',-1.8,4.3),W('W',-.1,4.5),W('S',1.9,4.1)],
                [O('planter',-3.3,-1.8,1.5,3.0,1.05),O('well',2.8,2.3,2.0,2.0,1.3),O('planter',3.4,-3,1.35,2.1,1.0)],'glass',4.8),
            R('Oficina do Pomar',-11.4,12.5,9.8,8.8,'farmshop',
                [W('N',1.1,4.2),W('E',0,4.1),W('S',-1.5,3.8)],
                [O('crate',-2.3,-1.1,1.8,1.5,1.55),O('counter',2.2,1.9,2.05,1.35,1.10)],'gable',4.65),
        ],
        covers:[C('hay',-4.55,2.9,1.9,1.55,1.3),C('hay',4.45,3.9,1.8,1.45,1.32),C('crate',10.5,-3.7,1.75,1.6,1.25)]
    },
    canais:{
        rooms:[
            R('Galeria das Águas',0,10.8,18.4,8.6,'pavilion',
                [W('N',0,5.6),W('S',0,5.6),W('E',.2,4.2),W('W',-.2,4.1)],
                [O('screen',-5.1,.1,1.5,2.5,2.45),O('planter',5.2,-.4,2.05,2.4,1.05)],'pagoda_walk',4.75),
            R('Casa de Chá da Ponte',-12.4,-11.7,11.8,11.1,'teahouse',
                [W('N',-1.6,4.1),W('E',.8,4.5),W('S',2.05,4.1)],
                [O('counter',-2.8,-.8,1.65,3.9,1.08),O('planter',2.7,2.4,1.55,2.1,1.1),O('cabinet',2.9,-3.0,1.15,2.2,2.3)],'pagoda',4.85),
            R('Pavilhão das Lanternas',10.5,-10.1,13.6,12.0,'pavilion',
                [W('W',-.6,4.6),W('N',2.4,4.2),W('S',-2.1,4.4),W('E',1.4,4.0)],
                [O('planter',-3.1,-2.1,1.55,2.7,1.1),O('screen',3.3,2.6,2.1,1.35,2.5),O('table',3.2,-3.6,1.7,1.3,1.0)],'pagoda',5.05),
            R( 'Jardim do Peixe Lunar',-13.6,5.1,8.8,11.1,'pavilion',
                [W('N',.5,4.0),W('E',.2,4.1),W('S',-.8,4.0)],
                [O('planter',-1.9,-2.1,1.5,2.3,1.06),O('screen',1.8,2.0,1.5,1.8,2.1)],'pagoda_walk',4.65),
        ],
        covers:[C('planter',4.3,-.3,1.5,1.7,1.2),C('screen',-4.5,-1.8,1.5,1.3,2.0),C('planter',14.5,5.5,1.6,1.6,1.1)]
    },
    porto:{
        rooms:[
            R('Porão do Navio Aurora',-14.0,-3.0,18.0,10.8,'ship',
                [W('E',.3,4.5),W('N',3.1,4.7),W('S',-3.8,4.8)],
                [O('container',-5.1,-1.7,3.7,2.0,2.8),O('crate',4.1,2.0,2.3,2.2,2.45),O('barrel',-5.2,2.6,1.9,1.8,1.4)],'ship',5.05),
            R('Armazém Atlântico',8.5,-13.7,15.3,10.9,'warehouse',
                [W('W',.3,4.7),W('S',-2.7,4.4),W('N',2.7,4.6),W('E',-1.1,4.2)],
                [O('container',-3.5,-1.4,2.3,4.5,2.8),O('crate',3.5,2.0,2.25,2.2,2.45),O('barrel',3.7,-2.7,1.7,1.6,1.4)],'warehouse',5.3),
            R('Pátio de Manutenção',12.6,9.4,11.7,14.2,'garage',
                [W('N',-1.6,4.6),W('W',-3.4,4.7),W('W',3.4,4.4),W('S',1.8,4.5)],
                [O('power',2.75,-3.0,1.8,3.1,2.75),O('crate',-2.5,2.6,2.1,2.15,1.42),O('cabinet',2.1,4.7,1.6,1.9,2.4)],'vault',4.95),
            R('Posto de Carga',-5.5,13.3,11.0,8.2,'warehouse',
                [W('N',1.9,4.3),W('E',0,4.4),W('S',-1.2,4.2)],
                [O('container',-2.6,-.1,1.95,3.4,2.65),O('crate',2.6,1.65,1.7,1.6,1.35)],'warehouse',4.65),
        ],
        covers:[C('crate',-4.3,5.8,1.8,1.5,1.4),C('console',4.45,-2.9,1.75,1.5,1.35),C('barrel',-4.15,-20.0,1.5,1.5,1.25)]
    },
    outono:{
        rooms:[
            R('Santuário das Folhas',0,-13.7,17.2,11.6,'shrine',
                [W('N',0,5.4),W('S',0,5.8),W('W',.4,4.0),W('E',-.4,4.0)],
                [O('altar',-4.7,-1.4,2.4,2.1,1.35),O('screen',4.1,1.8,1.65,2.5,2.45),O('shrine_brazier',0,-1.8,2.2,1.8,2.45)],'pagoda_grand',5.30),
            R( 'Arquivo de Bronze',-13.5,-2.6,8.8,15.5,'archive',
                [W('E',-4.15,4.2),W('E',3.5,4.4),W('W',.5,4.1),W('S',.6,4.1)],
                [O('cabinet',-1.65,-2.6,1.45,3.2,2.5),O('altar',1.65,2.4,1.75,1.65,1.32),O('screen',1.7,-4.6,1.3,2.2,2.4)],'pagoda_walk',4.62),
            R('Mosteiro das Lanternas',12.0,4.0,12.8,13.6,'shrine',
                [W('N',-1.6,4.2),W('W',-2.7,4.4),W('W',3.1,4.3),W('S',2.1,4.2)],
                [O('pillar',-3.2,-1.7,1.5,1.5,2.8),O('altar',3.1,2.15,2.25,1.55,1.3),O('screen',2.8,-3.3,1.5,2.0,2.35)],'pagoda',4.95),
            R('Casa do Silêncio',-9.5,14.0,11.2,9.4,'archive',
                [W('N',1.4,4.1),W('E',0,4.3),W('S',-1.4,4.0)],
                [O('pillar',-2.8,-1.2,1.4,1.4,2.75),O('altar',2.4,1.6,2.0,1.6,1.32)],'pagoda_walk',4.65),
        ],
        covers:[C('screen',4.5,9.0,1.45,1.4,2.1),C('planter',-4.35,4.5,1.65,1.35,1.08),C('altar',4.4,-5.6,1.8,1.45,1.35)]
    }
};

// Contact-safe planning ------------------------------------------------------

const edges=['N','E','S','W'];
const isHorizontal=side=>side==='N'||side==='S';
const perimeter=(r,side)=>{
    switch(side){
        case 'N':return {x:r.x,z:r.z-r.d/2,ry:PI,length:r.w};
        case 'S':return {x:r.x,z:r.z+r.d/2,ry:0,length:r.w};
        case 'E':return {x:r.x+r.w/2,z:r.z,ry:PI/2,length:r.d};
        case 'W':return {x:r.x-r.w/2,z:r.z,ry:-PI/2,length:r.d};
    }
};
const along=(r,side,u,depth=0)=>{
    const p=perimeter(r,side);
    return [p.x+Math.cos(p.ry)*u+Math.sin(p.ry)*depth,p.z-Math.sin(p.ry)*u+Math.cos(p.ry)*depth];
};
const local=(r,side,x,z)=>{
    const p=perimeter(r,side),dx=x-p.x,dz=z-p.z;
    return [dx*Math.cos(p.ry)-dz*Math.sin(p.ry),dx*Math.sin(p.ry)+dz*Math.cos(p.ry)];
};
const rectangle=(x,z,w,d,h)=>({x,z,w,d,h});
const overlap=(a,b,margin=0)=>
    Math.abs(a.x-b.x)<(a.w+b.w)/2+margin-1e-5 && Math.abs(a.z-b.z)<(a.d+b.d)/2+margin-1e-5;
const nearPoint=(a,p,margin)=>Math.abs(a.x-p[0])<a.w/2+margin&&Math.abs(a.z-p[1])<a.d/2+margin;
const coreBlocked=o=>Math.hypot(Math.max(0,Math.abs(o.x)-o.w/2),Math.max(0,Math.abs(o.z)-o.d/2))<3.02;
const vehicleAxis=o=>{
    const alongX=o.w>o.d;
    return {alongX,wide:Math.min(o.w,o.d),long:Math.max(o.w,o.d),
        point:(u,v)=>alongX?[o.x+v,o.z-u]:[o.x+u,o.z+v]};
};
// The tractor faces local +Z. Its cab is above the large rear wheels.
const tractorCab=-.24, tractorHood={offset:.21,width:.62,depth:.50,top:1.31};
const streetGround=.036;
// Walking volumes for the chassis and the narrower tall load or cab.
const signatureProfiles={
    flower_cart:[1.02,.84,.68,.06],
    produce_stall:[1.04,.92,.55,-.19],
    baggage_cart:[.72,.82,.80,.02],
    loaded_sled:[.57,.84,.70,.04],
    ticket_island:[1.08,.88,.70,0],
    taxi:[1.02,.85,.58,.04],
    boat_cradle:[1.08,.88,.72,.04],
    fish_cart:[.96,.88,.71,.02],
    fallen_statue:[.78,.90,.72,.02],
    ritual_statue:[.68,.80,.72,.02],
    mine_cart:[.78,.87,.79,.02],
    forge_battery:[1.20,.90,.70,.05],
    mushroom_cluster:[.64,.77,.74,.02],
    crystal_garden:[.68,.80,.75,.02],
    tractor:[1.05,.81,.42,tractorCab],
    hay_wagon:[.81,.93,.79,.02],
    irrigation_rig:[.84,.89,.68,-.10],
    tea_cart:[.98,.88,.68,.05],
    lotus_screen:[.90,.88,.70,.02],
    forklift:[.78,.83,.65,-.08],
    cargo_truck:[1.04,.88,.65,.10],
    cargo_tug:[.82,.86,.68,.02],
    shrine_brazier:[.79,.82,.72,.02],
};
function coverParts(o){
    const kind=o.kind??o.type,profile=signatureProfiles[kind];
    if(!profile)return [rectangle(o.x,o.z,o.w,o.d,o.h)];
    const [base,w,d,v]=profile,a=vehicleAxis(o);
    function body(width,depth,offset,h){
        const [x,z]=a.point(0,offset*a.long);
        return rectangle(x,z,a.alongX?a.long*depth:a.wide*width,a.alongX?a.wide*width:a.long*depth,h);
    }
    const parts=[rectangle(o.x,o.z,o.w,o.d,Math.min(base,o.h)),body(w,d,v,o.h)];
    if(kind==='tractor'){
        const {width,depth,offset,top}=tractorHood;
        parts.push(body(width,depth,offset,streetGround+top));
    }
    return parts;
}
const collidesPoints=(o,points,margin=1.12)=>points.some(p=>nearPoint(o,p,margin));
const obstacleOnWall=(r,side,a,b,h,depth=wallThickness)=>{
    const [x,z]=along(r,side,(a+b)/2);
    return isHorizontal(side)?rectangle(x,z,b-a,depth,h):rectangle(x,z,depth,b-a,h);
};

// Joined wings share a real masonry wall with aligned openings. One room
// owns each contacting span, avoiding duplicated coplanar geometry and
// allowing different roof heights on opposite sides of it.
function connectRooms(rooms){
    const opposite={N:'S',S:'N',E:'W',W:'E'};
    for(const room of rooms)room.shared={N:[],S:[],E:[],W:[]};
    for(let i=0;i<rooms.length;i++)for(let j=i+1;j<rooms.length;j++){
        const a=rooms[i],b=rooms[j];
        for(const side of edges){
            const other=opposite[side],p=perimeter(a,side),q=perimeter(b,other);
            const horizontal=isHorizontal(side);
            const perpendicular=horizontal?'z':'x',axis=horizontal?'x':'z';
            if(Math.abs(p[perpendicular]-q[perpendicular])>.025)continue;
            const low=Math.max(p[axis]-p.length/2,q[axis]-q.length/2);
            const high=Math.min(p[axis]+p.length/2,q[axis]+q.length/2);
            if(high-low<.10)continue;
            const point=u=>horizontal?[u,p.z]:[p.x,u];
            const localRange=(r,s)=>{
                const [u]=local(r,s,...point(low)),[v]=local(r,s,...point(high));
                return [Math.min(u,v),Math.max(u,v)];
            };
            const rangeA=localRange(a,side),rangeB=localRange(b,other);
            const owner=a.height>=b.height?a:b;
            a.shared[side].push({a:rangeA[0],b:rangeA[1],owner:owner===a});
            b.shared[other].push({a:rangeB[0],b:rangeB[1],owner:owner===b});
            if(high-low<3.25)continue;
            // Match the overlap center, then propagate pre-existing
            // entrances within this shared span to both sides.
            const requested=[];
            for(const [room,s,range] of [[a,side,rangeA],[b,other,rangeB]]){
                for(const d of room.doors.filter(d=>d[0]===s)){
                    const from=d[1]-d[2]/2,to=d[1]+d[2]/2;
                    if(Math.min(to,range[1])-Math.max(from,range[0])<2.6)continue;
                    const [x,z]=along(room,s,d[1]);
                    requested.push({center:horizontal?x:z,width:d[2]});
                }
            }
            if(!requested.length)requested.push({center:(low+high)/2,width:Math.min(4.6,high-low-.16)});
            for(const r of requested){
                const [x,z]=point(r.center);
                const [u]=local(a,side,x,z),[v]=local(b,other,x,z);
                a.doors.push(W(side,u,r.width));b.doors.push(W(other,v,r.width));
            }
        }
    }
}

function ownedSpans(room,side,a,b){
    let intervals=[[a,b]];
    for(const share of room.shared?.[side]??[]){
        if(share.owner)continue;
        const next=[];
        for(const [from,to] of intervals){
            if(to<=share.a||from>=share.b)next.push([from,to]);
            else{
                if(from<share.a)next.push([from,share.a]);
                if(to>share.b)next.push([share.b,to]);
            }
        }
        intervals=next;
    }
    return intervals;
}
const ownsOpening=(room,side,a,b)=>!(room.shared?.[side]??[]).some(s=>!s.owner&&(a+b)/2>s.a-.05&&(a+b)/2<s.b+.05);

function doorOpenings(room,side,critical) {
    const half=perimeter(room,side).length/2;
    const requests=room.doors.filter(d=>d[0]===side).map(d=>[d[1]-d[2]/2,d[1]+d[2]/2]);
    for(const [x,z] of critical){
        const [u,v]=local(room,side,x,z);
        if(Math.abs(v)<1.74&&Math.abs(u)<half+1.15)requests.push([u-1.95,u+1.95]);
    }
    const fits=[];
    for(let [a,b] of requests){
        a=Math.max(a,-half);b=Math.min(b,half);
        if(a>=half||b<=-half||b-a<.06)continue;
        if(b-a<3.2){if(a<=-half+.02)b=Math.min(half,a+3.2);else a=Math.max(-half,b-3.2);}
        fits.push([a,b]);
    }
    const merged=[];
    for(const [a,b] of fits.sort((a,b)=>a[0]-b[0])){
        const last=merged.at(-1);
        if(last&&a-last[1]<.68)last[1]=Math.max(last[1],b);
        else merged.push([a,b]);
    }
    return merged;
}

function wallPlan(room,side,critical){
    const half=perimeter(room,side).length/2, height=room.height;
    const entries=doorOpenings(room,side,critical);
    const walls=[],openings=[],ceilings=[];
    const wall=(a,b,h,base=0,style='full')=>{
        for(const [from,to] of ownedSpans(room,side,a,b)){
            if(to-from<.08||h-base<.05)continue;
            const o=obstacleOnWall(room,side,from,to,h);
            if(base===0)walls.push({o,a:from,b:to,h,base,style});
            else ceilings.push({...o,base,side,a:from,b:to,style});
        }
    };
    const stoneKind=['temple','cloister','grotto','mine','mycelium'].includes(room.kind);
    const techKind=['terminal','substation','garage','warehouse','forge'].includes(room.kind);
    const broad=['pavilion','teahouse','market','greenhouse','cloister'].includes(room.kind);
    const doorTop=Math.min(height-.24,4.35);
    function solidSpan(a,b,index) {
        const length=b-a;
        if(length<.10)return;
        if(room.base||room.solid||length<3.25){
            wall(a,b,height);
            return;
        }
        // A firing window is a real opening with a low wall and a solid header.
        // Broad galleries get two windows on their longest unbroken wall.
        const count=length>7.2&&!room.long?2:1;
        const step=length/count;
        for(let i=0;i<count;i++){
            const from=a+i*step,to=from+step,center=(from+to)/2;
            const grove=room.roof==='cap';
            const w=Math.min(step-1.25,grove?3.40:broad?2.45:techKind?2.0:stoneKind?1.45:1.85);
            if(w<1.05){wall(from,to,height);continue;}
            const wa=center-w/2,wb=center+w/2;
            const sill=grove?.72:techKind?1.14:stoneKind?.88:broad?.78:.98;
            const top=grove?height:stoneKind?2.72:techKind?2.52:2.60;
            wall(from,wa,height);wall(wb,to,height);
            wall(wa,wb,sill,0,'sill');
            if(!grove)wall(wa,wb,height,top,'window_header');
            if(ownsOpening(room,side,wa,wb))openings.push({a:wa,b:wb,bottom:sill,top,kind:'window'});
        }
    }
    let cursor=-half;
    entries.forEach(([a,b],index)=>{
        solidSpan(cursor,a,index);
        wall(a,b,height,doorTop,'door_header');
        if(ownsOpening(room,side,a,b))openings.push({a,b,bottom:0,top:doorTop,kind:'door'});
        cursor=b;
    });
    solidSpan(cursor,half,entries.length);
    return {walls,ceilings,openings,doorRanges:entries,entries:entries.map(([a,b])=>along(room,side,(a+b)/2))};
}

const archedRoofs=new Set(['bazaar','boat_shed','metro','vault','cavern','arcade_wood']);
const vaultRise=r=>r.roof==='cavern'?1.85:r.roof==='boat_shed'?1.8:r.roof==='bazaar'?1.30:r.roof==='metro'?1.25:1.55;
const vaultY=(r,u,half)=>r.height+vaultRise(r)*Math.sqrt(Math.max(0,1-(u/half)**2));
function roofCollision(room){
    // Axis-aligned bands approximate each curved roof's actual silhouette
    // and leave the open corners of mushroom caps and broken ruins free.
    const boxes=[];
    if(archedRoofs.has(room.roof)){
        const swap=room.w>room.d,span=Math.min(room.w,room.d)+.65,depth=Math.max(room.w,room.d)+.65;
        const bands=12,step=span/bands;
        for(let i=0;i<bands;i++){
            const a=-span/2+i*step,b=a+step,u=(a+b)/2;
            const base=Math.min(vaultY(room,a,span/2),vaultY(room,b,span/2))-.08;
            const h=Math.max(vaultY(room,a,span/2),vaultY(room,b,span/2))+.20;
            boxes.push({...rectangle(room.x+(swap?0:u),room.z+(swap?-u:0),swap?depth:step+.035,swap?step+.035:depth,h),base});
        }
    }else if(room.roof==='cap'){
        const rx=room.w*.57,rz=room.d*.58,bands=12,step=rx*2/bands;
        for(let i=0;i<bands;i++){
            const a=-rx+i*step,b=a+step,u=(a+b)/2;
            const hz=rz*Math.sqrt(Math.max(0,1-(u/rx)**2))*.98;
            boxes.push({...rectangle(room.x+u,room.z,step+.04,hz*2,room.height+2.25),base:room.height});
        }
    }else if(room.roof==='ruin'){
        const width=room.w*.78;
        boxes.push({...rectangle(room.x-room.w*.08,room.z,width,room.d+.25,room.height+.40),base:room.height});
        boxes.push({...rectangle(room.x+room.w*.40,room.z-room.d*.32,room.w*.20,room.d*.36,room.height+.32),base:room.height});
    }else {
        boxes.push({...rectangle(room.x,room.z,room.w+.38,room.d+.38,room.height+.24),base:room.height});
    }
    return boxes;
}

function furnitureFits(o,room,entryPoints,critical,already,spacing=2.15){
    if(Math.abs(o.x-room.x)+o.w/2>room.w/2-.72 || Math.abs(o.z-room.z)+o.d/2>room.d/2-.72)return false;
    if(collidesPoints(o,[...critical,...entryPoints],1.24)||coreBlocked(o))return false;
    // Very narrow dead ends are avoided by keeping free approach around the
    // freestanding cover. A wall-side furnishing may instead seal one tiny gap.
    return !already.some(p=>overlap(o,p,spacing));
}

function entryApproaches(room){
    const points=[];
    if(room.gallery){
        for(const entry of room.entries)for(const offset of [-1.7,-1.15,-.6,0,.6,1.15,1.7])
            points.push([entry[0],entry[1]+offset]);
        return points;
    }
    for(const side of edges){
        const p=perimeter(room,side);
        for(const entry of room.sides[side]?.entries??[]){
            for(const offset of [-1.7,-1.15,-.6,0,.6,1.15,1.7]){
                points.push([entry[0]+Math.sin(p.ry)*offset,entry[1]+Math.cos(p.ry)*offset]);
            }
        }
    }
    return points;
}

function resolveDoorways(room,wallObstacles){
    room.entries=[];
    for(const side of edges){
        const planned=room.sides[side];
        if(!planned)continue;
        const entries=[];
        for(const [from,to] of planned.doorRanges){
            const runs=[];
            let current=null;
            // A combined opening at a shared wing may straddle an
            // exterior corner. Locate the actual clear approach on
            // either side of that corner instead of marking its midpoint.
            for(let u=from+.92;u<to-.90;u+=.12){
                const clear=[-1.6,-1.0,-.50,0,.50,1.0,1.6].every(depth=>
                    !wallObstacles.some(o=>nearPoint(o,along(room,side,u,depth),1.08)));
                if(clear){
                    if(!current){current=[];runs.push(current);}
                    current.push(u);
                }else current=null;
            }
            for(const run of runs)if(run.length>1)
                entries.push(along(room,side,(run[0]+run.at(-1))/2));
        }
        planned.entries=entries;
        room.entries.push(...entries);
    }
    if(room.entries.length<2)throw new Error('A única saída de '+room.name+' ficou bloqueada');
}

const furnitureOffsets=[];
for(let x=-2.4;x<=2.41;x+=.6)for(let z=-2.4;z<=2.41;z+=.6)
    furnitureOffsets.push([Math.round(x*10)/10,Math.round(z*10)/10]);
furnitureOffsets.sort((a,b)=>(a[0]**2+a[1]**2)-(b[0]**2+b[1]**2));

function placeFurniture(spec,room,approaches,critical,already,spacing=2.15){
    for(const [dx,dz] of furnitureOffsets){
        const o={...spec,x:room.x+spec.x+dx,z:room.z+spec.z+dz};
        // A shelf or counter near a wall should either allow a proper
        // aisle around it or sit close to the wall. Avoid very narrow
        // boss-sized strips that the visibility graph cannot traverse.
        for(const [axis,extent] of [['x','w'],['z','d']]){
            const gap=room[extent]/2-Math.abs(o[axis]-room[axis])-o[extent]/2;
            if(gap>=2.0&&gap<2.80)o[axis]+=Math.sign(o[axis]-room[axis])*(gap-1.55);
        }
        if(o.type==='stem'&&room.roof==='cap'){
            const radial=((o.x-room.x)/(room.w*.57))**2+((o.z-room.z)/(room.d*.58))**2;
            o.h=room.height+1.70*Math.sqrt(Math.max(0,1-radial));
        }
        if(furnitureFits(o,room,approaches,critical,already,spacing))return o;
    }
    return null;
}

const roomKits={
    bakery:[['shelf',2.25,1.24,2.45],['counter',2.65,1.40,1.15]],
    workshop:[['cabinet',2.1,1.35,2.4],['table',2.45,1.45,1.10]],
    greenhouse:[['plant_rack',2.3,1.30,2.45],['planter',2.4,1.42,1.08]],
    market:[['stall',2.45,1.45,2.60],['counter',2.4,1.35,1.10]],
    cistern:[['stall',2.25,1.35,2.55],['urn',1.55,1.55,1.65]],
    alpine:[['ski_rack',2.3,1.28,2.45],['crate',1.8,1.35,1.35]],
    lodge:[['shelf',2.0,1.28,2.39],['table',2.35,1.40,1.08]],
    terminal:[['kiosk',2.05,1.55,2.5],['console',2.5,1.52,1.35]],
    substation:[['power',2.3,1.55,2.65],['console',2.35,1.45,1.35]],
    fishmarket:[['net_rack',2.45,1.35,2.48],['counter',2.5,1.4,1.12]],
    boatyard:[['net_rack',2.45,1.35,2.52],['barrel',1.65,1.7,1.36]],
    cloister:[['statue',1.65,1.65,2.95],['altar',2.25,1.45,1.3]],
    temple:[['pillar',1.55,1.55,3.1],['altar',2.25,1.5,1.38]],
    forge:[['pipe_rack',2.35,1.55,2.88],['ore',2.25,1.4,1.44]],
    mine:[['rock',1.85,1.9,2.65],['ore',2.35,1.45,1.47]],
    grotto:[['crystal',1.85,1.7,2.68],['fungus',2.15,1.55,1.35]],
    mycelium:[['stem',1.75,1.75,3.85],['fungus',2.3,1.5,1.40]],
    barn:[['hay_stack',2.3,1.8,2.55],['hay',2.3,1.45,1.4]],
    farmshop:[['hay_stack',2.25,1.55,2.35],['crate',1.9,1.43,1.32]],
    teahouse:[['screen',2.0,1.4,2.48],['counter',2.25,1.35,1.14]],
    pavilion:[['screen',2.0,1.4,2.45],['planter',2.25,1.4,1.10]],
    warehouse:[['container',2.2,2.1,2.8],['crate',2.2,1.6,1.42]],
    garage:[['pipe_rack',2.35,1.55,2.65],['console',2.25,1.5,1.36]],
    ship:[['net_rack',2.1,1.35,2.5],['barrel',1.65,1.55,1.38]],
    shrine:[['statue',1.65,1.65,2.9],['altar',2.15,1.45,1.36]],
    archive:[['cabinet',2.1,1.35,2.5],['altar',2.15,1.45,1.36]],
};
const streetLandmarks={
    deserto:[{kind:'fabric',x:0,z:-.65,w:10.7,d:3.3,h:4.95}],
    neve:[{kind:'lift',x:0,z:2.5,w:7.7,d:1.10,h:5.45}],
    farol:[{kind:'dock',x:0,z:-3.0,w:8.3,d:1.05,h:5.35}],
    ruinas:[{kind:'ruin_arch',x:0,z:-3.2,w:7.5,d:1.22,h:5.1}],
    fazenda:[{kind:'trellis',x:0,z:2.7,w:7.0,d:2.9,h:4.85}],
    canais:[{kind:'canal_gate',x:0,z:-2.75,w:6.6,d:.92,h:5.15}],
    porto:[{kind:'gantry',x:0,z:.95,w:9.2,d:1.12,h:5.8}],
    outono:[{kind:'torii',x:0,z:-3.4,w:7.35,d:.90,h:5.25}],
};
const streetSignatures={
    vila:[C('flower_cart',.0,-5.4,2.55,3.15,2.15),C('produce_stall',.1,-15.0,2.65,2.05,2.30),C('flower_cart',-9.2,4.0,2.25,2.9,2.04),C('produce_stall',12.7,2.9,2.5,2.1,2.25)],
    deserto:[C('produce_stall',4.7,-2.8,2.7,2.0,2.38),C('baggage_cart',6.8,5.2,2.25,2.8,2.05),C('produce_stall',-9.5,6.0,2.5,2.05,2.28)],
    neve:[C('loaded_sled',.0,-4.52,3.05,2.60,2.05),C('baggage_cart',5.5,1.3,2.3,2.7,2.2),C('loaded_sled',-5.0,13.0,2.2,2.85,1.95)],
    neon:[C('taxi',.0,10.5,2.8,4.0,2.05),C('ticket_island',7.7,6.6,2.35,2.3,2.4),C('taxi',-11.0,1.8,2.7,3.5,2.05)],
    farol:[C('boat_cradle',.0,-5.7,2.55,3.60,2.00),C('fish_cart',-6.5,9.6,2.35,2.85,2.15),C('fish_cart',8.5,4.8,2.5,2.4,2.15)],
    ruinas:[C('fallen_statue',.0,-4.25,2.70,2.2,2.45),C('ritual_statue',-8.5,10.8,2.3,2.25,2.8),C('fallen_statue',7.0,2.2,2.5,2.7,2.32)],
    vulcao:[C('mine_cart',.0,12.0,2.45,3.15,2.15),C('forge_battery',10.4,13.0,2.4,2.35,2.65),C('mine_cart',-12.2,1.2,2.5,2.85,2.15)],
    fungos:[C('mushroom_cluster',-4.2,-3.3,2.45,2.55,3.0),C('crystal_garden',6.5,10.0,2.4,2.4,2.65),C('mushroom_cluster',-8.2,2.0,2.55,2.65,2.85)],
    fazenda:[C('tractor',0,-5.7,2.40,3.55,2.63),C('hay_wagon',.0,-15.2,2.65,3.35,2.25),C('irrigation_rig',8.7,2.6,2.55,2.5,2.28),C('hay_wagon',-4.6,10.7,2.5,3.1,2.2)],
    canais:[C('tea_cart',0,-6.8,2.4,2.7,2.42),C('lotus_screen',-7.1,.9,2.45,2.35,2.70),C('tea_cart',7.3,3.6,2.25,2.65,2.30)],
    porto:[C('forklift',0,-5.4,2.35,3.05,2.72),C('cargo_truck',-4.0,-15.4,2.65,3.9,2.65),C('cargo_tug',6.4,-.2,2.3,3.25,2.05),C('forklift',-12.7,11.0,2.45,3.0,2.55)],
    outono:[C('shrine_brazier',0,-4.27,2.55,.93,2.48),C('ritual_statue',6.9,-14.2,2.45,2.35,2.72),C('lotus_screen',-7.2,8.0,2.35,2.25,2.48)]
};
const streetVariants={
    vila:[C('planter',0,0,2.4,1.55,1.12),C('bench',0,0,2.6,1.45,1.16),C('stall',0,0,2.35,1.65,2.45)],
    deserto:[C('urn',0,0,2.1,1.7,1.72),C('stall',0,0,2.45,1.85,2.48),C('stone',0,0,2.35,1.8,1.28)],
    neve:[C('ski_rack',0,0,2.3,1.6,2.4),C('bench',0,0,2.45,1.4,1.1),C('stone',0,0,2.3,1.8,1.3)],
    neon:[C('power',0,0,2.25,1.85,2.55),C('console',0,0,2.4,1.65,1.30),C('kiosk',0,0,1.9,1.8,2.45)],
    farol:[C('net_rack',0,0,2.45,1.60,2.48),C('barrel',0,0,2.45,1.65,1.38),C('counter',0,0,2.4,1.5,1.08)],
    ruinas:[C('pillar',0,0,1.75,1.75,3.0),C('altar',0,0,2.6,1.7,1.4),C('stone',0,0,2.4,1.65,1.3)],
    vulcao:[C('pipe_rack',0,0,2.35,1.8,2.7),C('ore',0,0,2.4,1.7,1.42),C('rock',0,0,2.05,1.85,2.5)],
    fungos:[C('stem',0,0,1.85,1.85,3.15),C('fungus',0,0,2.4,1.75,1.38),C('rock',0,0,2.2,1.8,1.45)],
    fazenda:[C('hay_stack',0,0,2.35,1.95,2.45),C('hay',0,0,2.65,1.85,1.4),C('planter',0,0,2.4,1.7,1.12)],
    canais:[C('planter',0,0,2.45,1.7,1.14),C('screen',0,0,2.15,1.55,2.5),C('well',0,0,2.0,1.9,1.3)],
    porto:[C('container',0,0,2.45,2.85,2.72),C('barrel',0,0,2.4,1.75,1.4),C('pipe_rack',0,0,2.35,1.8,2.62)],
    outono:[C('altar',0,0,2.45,1.7,1.35),C('pillar',0,0,1.65,1.65,2.95),C('planter',0,0,2.45,1.7,1.12)]
};

// One meter-level visibility pass samples the actual collision layout,
// prioritizing long rays rather than simply placing another object in a
// vacant grid cell. It is deterministic and used only by the asset exporter.
function rayHit(o,ray){
    let near=0,far=ray.length;
    for(const [v,d,c,e] of [[ray.x,ray.dx,o.x,o.w/2],[ray.z,ray.dz,o.z,o.d/2]]){
        if(Math.abs(d)<1e-8){if(Math.abs(v-c)>e)return Infinity;}
        else{
            const a=(c-e-v)/d,b=(c+e-v)/d;
            near=Math.max(near,Math.min(a,b));far=Math.min(far,Math.max(a,b));
        }
        if(near>far)return Infinity;
    }
    return near;
}
function longRays(obstacles,critical){
    const tall=obstacles.filter(o=>o.h>=1.60);
    const points=critical.map(p=>[...p,2.1]);
    for(let x=-20;x<=20;x+=4)for(let z=-20;z<=20;z+=4)
        points.push([x,z,Math.abs(x)<4.1?1.30:.72]);
    const rays=[];
    for(const [x,z,weight] of points){
        if(obstacles.some(o=>nearPoint(o,[x,z],1.05)))continue;
        for(let i=0;i<20;i++){
            const a=i*TAU/20,dx=Math.cos(a),dz=Math.sin(a);
            const bx=Math.abs(dx)<1e-8?Infinity:(24*Math.sign(dx)-x)/dx;
            const bz=Math.abs(dz)<1e-8?Infinity:(24*Math.sign(dz)-z)/dz;
            const ray={x,z,dx,dz,length:Math.min(48,bx,bz),weight};
            for(const o of tall)ray.length=Math.min(ray.length,rayHit(o,ray));
            if(ray.length>=14.0)rays.push(ray);
        }
    }
    return rays;
}
function coverBenefit(spec,rays){
    const tall=coverParts(spec).filter(o=>o.h>=1.6);
    if(!tall.length)return 0;
    let score=0;
    for(const ray of rays){
        const hit=Math.min(...tall.map(o=>rayHit(o,ray)));
        if(hit>1.2&&hit<ray.length)score+=ray.weight*Math.min(15,ray.length-hit);
    }
    return score;
}

function fillFurnishings(room,approaches,critical,furniture){
    const kit=roomKits[room.kind];
    const area=room.w*room.d,target=area>150?4:area>87?3:2;
    const anchors=[];
    for(const a of [-.32,.32,-.20,.20,0])for(const b of [-.32,.32,-.23,.23,0])
        anchors.push([a*room.w,b*room.d]);
    // Prioritize a real tall silhouette before another low prop, especially
    // in gardens, fish stalls and seed shops with large horizontal counters.
    let needsHigh=!furniture.some(o=>o.h>=1.9);
    for(let attempt=0;attempt<target+3&&(furniture.length<target||needsHigh);attempt++){
        const item=kit[needsHigh?0:attempt%2];
        let selected=null;
        for(const reduction of [1,.81,.66]){
            for(const [x,z] of anchors){
                for(const swap of [false,true]){
                    const [type,w,d,h]=item;
                    const spacing=furniture.length<2?1.75:2.15;
                    const o=placeFurniture(O(type,x,z,(swap?d:w)*reduction,(swap?w:d)*reduction,h),room,approaches,critical,furniture,spacing);
                    if(o){selected=o;break;}
                }
                if(selected)break;
            }
            if(selected)break;
        }
        if(!selected)break;
        furniture.push(selected);
        needsHigh=!furniture.some(o=>o.h>=1.9);
    }
    if(needsHigh&&furniture.length){
        const largest=furniture.reduce((a,b)=>a.w*a.d>b.w*b.d?a:b);
        largest.type=kit[0][0];
        largest.h=kit[0][3];
    }
}

export function planTactics(id,runtime) {
    const design=designs[id];
    if(!design)throw new Error('missing tactical design '+id);
    const plan=planArena(id,runtime,design);
    // The two outside loops offer a choice of covered retreats. Preserve
    // the central duel distances, the harvest circle and the training alley.
    plan.half=[32,24];
    const edges={
        vila:[9,-7],deserto:[-5,10],neve:[13,-10],neon:[-12,8],
        farol:[7,-11],ruinas:[12,2],vulcao:[-8,3],fungos:[-6,5],
        fazenda:[8,-8],canais:[-2,7],porto:[-9,6],outono:[5,-11],
    }[id];
    plan.zones=[[-26.6,edges[0]],[0,0],[26.6,edges[1]]];
    plan.spawns=runtime.spawns.slice();
    for(const [i,side] of [-1,1].entries()){
        const zones=plan.zones, flag=zones[2*i];
        const items=streetVariants[id], features=streetSignatures[id];
        const fixed=plan.rooms.flatMap(entryApproaches).concat(plan.critical,plan.pickups);
        const occupied=p=>[...plan.obstacles,...plan.posts].some(o=>nearPoint(o,p,1.45));
        // Place the substantial local landmark first, then stagger the lower
        // pieces so the path along the boundary never becomes a straight trench.
        const targets=[-Math.sign(edges[i])*11,18,-18,1,9,-9,14,-14,-4,4];
        let count=0;
        for(const [j,z] of targets.entries()){
            if(count>=6)break;
            const options=count===0?[...features,...items]:items;
            search:for(let q=0;q<options.length;q++){
                const item=options[(q+2*i+j)%options.length];
                for(const dz of [0,1.3,-1.3,-2.7,2.7])for(const x of (j+i)%2?[28.4,26,24.8]:[24.8,26.4,28.5]){
                    const o={...item,x:side*x,z:z+dz};
                    if(x+o.w/2>30.8||Math.abs(o.z)+o.d/2>22.7||collidesPoints(o,zones,3.52)
                        ||collidesPoints(o,fixed,1.56)||plan.rooms.some(r=>overlap(r,o,1.62))
                        ||[...plan.obstacles,...plan.posts].some(a=>overlap(a,o,2.15)))continue;
                    o.parts=coverParts(o);
                    plan.obstacles.push(...o.parts);
                    plan.covers.push(o);
                    plan.clearRegions.push({...rectangle(o.x,o.z,o.w+.4,o.d+.4,o.h+1)});
                    count++;
                    break search;
                }
            }
        }
        if(count<4)throw Error(id+' ala sem abrigo '+side);
        for(const sign of [-1,1]){
            const position=[20.5,15,10,5,2].flatMap(z=>[29.7,26.4,24.1].map(x=>[side*x,sign*z]))
                .find(p=>!occupied(p)&&Math.abs(p[1]-flag[1])>4.);
            if(!position)throw Error(id+' ala sem acesso '+side);
            plan.spawns.push(position);
        }
        const stash=[12,-12,7,-7,17,-17,0].flatMap(z=>[26.9,29.3,24.8].map(x=>[side*x,z]))
            .find(p=>!occupied(p)&&Math.abs(p[1]-flag[1])>4.2
                && plan.spawns.every(([x,z])=>Math.hypot(p[0]-x,p[1]-z)>3.5));
        if(!stash)throw Error(id+' falta reposição lateral');
        plan.pickups.push(stash);
    }
    return plan;
}

// Existing streets remain life-size. The extra ground is playable on both
// sides. Route, bases and objectives refer to the same two station aprons.
// Sight breaks between the three pairs of gates in compact team arenas.
// Reuse the actual solid props and their shot meshes, including side faces.
const streetBreaks={
    vila:[C('crate',-21.5,4.5,.96,1.95,2.69),C('cabinet',-20,-1.5,.96,1.45,2.51),C('crate',11.5,-1,.96,1.95,2.83)],
    deserto:[C('pillar',13,7,.96,1.95,2.69),C('crate',22.5,3,.96,2.85,2.51),C('pillar',21.5,-2,.96,1.45,2.83)],
    // The pine's upper boughs leave a clear diagonal between base exits.
    // Use the visible stack beside the bend to break that sightline.
    neve:[C('container',-20.5,1,.96,3.8,2.69),C('crate',1,5.35,.96,2.85,2.51)],
    neon:[C('power',22,-2,.96,2.85,2.69),C('kiosk',-12.5,2.5,.5,3.8,2.51)],
    farol:[C('crate',-23,11.5,.96,3.8,2.69),C('container',-4.25,1.5,.96,3.8,2.51),C('crate',-7,-2.75,.96,2.85,2.83),C('cabinet',-23,5.5,.96,1.45,2.53)],
    ruinas:[C('pillar',-2.5,7,.96,2.85,2.69),C('pillar',5.5,2,.96,1.45,2.51)],
    vulcao:[C('furnace',-23,2,.96,1.95,2.69),C('power',-27,-10.5,.96,1.45,2.51)],
    fungos:[C('pillar',-19.5,2,.96,3.8,2.69),C('pillar',-22.5,-2.75,.96,1.45,2.51),C('pillar',-13.25,-3.25,.96,2.85,2.83)],
    fazenda:[C('hay',4.25,.25,.96,3.8,2.69),C('crate',20.75,-7.5,.96,1.45,2.51),C('hay',.5,4.25,.96,1.45,2.83)],
    canais:[C('screen',22,-2.5,.96,1.95,2.69),C('screen',24.5,10.5,.96,3.8,2.51),C('pillar',-23,-6,.96,1.95,2.83)],
    outono:[C('pillar',25,-.5,.96,1.45,2.69),C('screen',23.25,-6,.5,1.95,2.51),C('screen',9.5,-4.75,3.8,.96,2.83)],
};

export function planTeam(id,runtime) {
    const plan=planArena(id,runtime,designs[id]);
    const route=routes[id], rail=[route.start,...route.legs.flat()];
    const ends=[rail[0],rail.at(-1)];
    const limit=ends[1][0]+15;
    const fitting=o=>Math.abs(o.x)+o.w/2<limit-1.2 && Math.abs(o.z)+o.d/2<22.9;
    const onTrack=(o,pad=1.46)=>{
        for(let i=1;i<rail.length;i++){
            const [x,z]=rail[i-1],dx=rail[i][0]-x,dz=rail[i][1]-z;
            if(Math.abs(o.x-x)>o.w/2+pad+Math.abs(dx)||Math.abs(o.z-z)>o.d/2+pad+Math.abs(dz))continue;
            const length=Math.hypot(dx,dz);
            const hit=rayHit({...o,w:o.w+2*pad,d:o.d+2*pad},{x,z,dx:dx/length,dz:dz/length,length});
            if(hit!==Infinity||nearPoint(o,[x,z],pad))return true;
        }
        return false;
    };
    const zones=[ends[0],[0,0],ends[1]];
    plan.half=[limit,24];
    plan.zones=zones;
    const blocks=o=>onTrack(o)||collidesPoints(o,zones,3.4);
    // Remove the whole rendered prop and all parts of its collision mesh,
    // never just one of the two. Keep the released cover for the side yards.
    const retired=new Set(),reuse=[];
    function keep(o){
        if(!blocks(o))return true;
        for(const part of o.parts??[o])retired.add(part);
        if(o.parts&&o.kind)reuse.push(o);
        if(!o.parts) {
            plan.removed.push(o);
            plan.clearRegions.push({...o,w:o.w+2.15,d:o.d+2.15,h:o.h+1.7});
        }
        return false;
    }
    plan.retained=plan.retained.filter(keep);
    plan.covers=plan.covers.filter(keep);
    for(const room of plan.rooms)room.furniture=room.furniture.filter(keep);
    plan.obstacles=plan.obstacles.filter(p=>!retired.has(p));
    const templates=plan.rooms.filter(r=>!r.gallery&&r.kind!=='ship');
    function build(room){
        room.sides={};room.entries=[];room.furniture=[];
        for(const side of edges){
            const wall=wallPlan(room,side,[]);
            room.sides[side]=wall;
            room.entries.push(...wall.entries);
            plan.obstacles.push(...wall.walls.map(s=>s.o));
            plan.ceilings.push(...wall.ceilings.map(({x,z,w,d,h,base})=>({x,z,w,d,h,base})));
        }
        plan.ceilings.push(...roofCollision(room));
        plan.rooms.push(room);
        const {name,x,z,w,d,entries}=room;
        const meta={name,x,z,w,d,entries};
        plan.roomMetadata.push(meta);
        plan.clearRegions.push({...rectangle(x,z,w+1,d+1,room.height+3)});
        return meta;
    }
    plan.bases=ends.map(([x,z],i)=>{
        const s=Math.sign(x);
        const home=templates[i%templates.length];
        const r=R(i?'Base leste':'Base oeste',s*(limit-5),z,9,12,home.kind,
            [W(i?'W':'E',0,4.8),W('N',0,3.6),W('S',0,3.6)],[],home.roof==='ruin'?'gable':home.roof,5.15);
        r.base=true;
        return build(r);
    });
    // Short covered cut-throughs on alternating sides give a second way
    // around the fighting at each terminal. Keep all three exits independent.
    for(const [i,[x,z]] of ends.entries()){
        const s=Math.sign(x), flank=z>0?-1:1;
        const room=templates[(i+1)%templates.length];
        const [w,d]=limit===45?[11,9]:[9.5,8];
        const center=flank*(16-(id.length+i)%3);
        const annex=R(i?'Galeria leste':'Galeria oeste',s*(limit-9.5),center,w,d,room.kind,
            [W('W',0,3.9),W('E',0,3.9),W(flank>0?'N':'S',i?1:-1,3.65)],[],room.roof,4.5);
        if(blocks(annex)||plan.rooms.some(r=>overlap(r,annex,2.6)))continue;
        build(annex);
        const [type,width,depth,h]=roomKits[room.kind][0];
        const o=O(type,annex.x,annex.z+flank*(d/2-depth/2-.72),width,depth,h);
        o.parts=coverParts(o);
        plan.obstacles.push(...o.parts);
        annex.furniture.push(o);
    }
    const fixed=plan.rooms.flatMap(entryApproaches).concat(plan.critical,plan.pickups);
    const free=o=>fitting(o)&&!blocks(o)&&!collidesPoints(o,fixed,1.35)&&
        !plan.rooms.some(r=>overlap(o,r,1.55))&&!plan.obstacles.some(p=>overlap(o,p,1.65))&&
        !plan.posts.some(p=>overlap(o,p,1.5));
    function place(spec,x,z,reach){
        for(let j=0;j<33;j++){
            const angle=j*2.4,r=reach*Math.sqrt(j/32);
            const o={kind:spec.kind,x:x+r*Math.cos(angle),z:z+r*Math.sin(angle),w:spec.w,d:spec.d,h:spec.h};
            if(!free(o))continue;
            o.parts=coverParts(o);
            plan.obstacles.push(...o.parts);plan.covers.push(o);
            plan.clearRegions.push({...rectangle(o.x,o.z,o.w+.4,o.d+.4,o.h+1)});
            return true;
        }
        return false;
    }
    // Relocate carts and stalls by a few metres before looking for space
    // farther out. Preserve the central sight breaks on the wider footprint.
    for(const o of reuse)place(o,o.x,o.z,6.9);
    for(const [i,[x,z]] of ends.entries()){
        const s=Math.sign(x), out=z>0?1:-1;
        const street=streetSignatures[id], low=streetVariants[id];
        const yards=[[1,-5.9],[7,10.8],[.5,6.5],[8,15.7],[.6,17],[7,-8],[9,-24],[-3.6,-10.7],[.4,-14.2],[-4,9.8],[-2.4,14.5]];
        for(const [j,[u,v]] of yards.entries()){
            const item=j%3===0?street[(i+j/3)%street.length]:low[(i+j)%low.length];
            place(item,x+u*s,Math.max(-20,Math.min(20,z+v*out)),j<3?2.6:5);
        }
    }
    // Stock the flanks, keeping the cart, flags and exits free.
    for(const [x,z] of ends){
        const s=Math.sign(x), step=z>0?-1:1;
        const pos=[[3,9],[-1,10],[2,-9],[5,-10],[6,8],[-3,14],[8,10]].map(([u,v])=>[x+u*s,z+step*v])
            .find(([x,z])=>Math.abs(z)<22 && ![...plan.obstacles,...plan.posts].some(o=>nearPoint(o,[x,z],1.25))&&!onTrack(rectangle(x,z,1,1,1),2.1));
        if(pos)plan.pickups.push(pos);
    }
    for(const spec of streetBreaks[id]??[]){
        const o={...spec};
        if(blocks(o)||!fitting(o)||collidesPoints(o,plan.pickups,1.15)||
            [...plan.obstacles,...plan.posts].some(other=>overlap(o,other,1.06)))
            throw Error(id+' obstáculo fora da área livre: '+JSON.stringify(o));
        o.parts=coverParts(o);
        plan.covers.push(o);
        plan.obstacles.push(...o.parts);
        plan.clearRegions.push(rectangle(o.x,o.z,o.w+.3,o.d+.3,o.h+1));
    }
    const blocked=[...plan.obstacles,...plan.posts].filter(o=>onTrack(o,1.302));
    if(blocked.length)throw Error(id+' obstrução no trilho '+JSON.stringify(blocked[0]));
    return plan;
}

// Large escort-only districts use authored streets in their own coordinates.
// The legacy planners above intentionally retain the compact map footprint.
export function planLongDistrict(id, design, route) {
    const {half}=design;
    const rail=[route.start,...route.legs.flat()];
    const ends=[rail[0],rail.at(-1)];
    const zones=route.legs.map(leg=>leg.at(-1));
    const onTrack=(o,pad=1.55)=>{
        const expanded={...o,w:o.w+2*pad,d:o.d+2*pad};
        return rail.slice(1).some(([x,z],i)=>{
            const [a,b]=rail[i],dx=x-a,dz=z-b,length=Math.hypot(dx,dz);
            return length>1e-5&&rayHit(expanded,{x:a,z:b,dx:dx/length,dz:dz/length,length})!==Infinity;
        });
    };
    const templates=design.rooms.filter(room=>!room.solid);
    const rooms=[];
    const authored=design.rooms.map(r=>({...r,long:true,doors:r.doors.map(d=>[...d]),props:r.props.map(o=>({...o}))}));
    const bases=ends.map(([x,z],i)=>{
        const sign=Math.sign(x), source=templates[i%templates.length];
        const room=R(i?'Base leste':'Base oeste',sign*(half[0]-5.25),z,9,12,source.kind,
            [W(i?'W':'E',0,4.8),W('N',0,3.6),W('S',0,3.6)],[],source.roof,5.45);
        room.base=true;
        room.long=true;
        return room;
    });
    const offsets=[[0,0]];
    for(const radius of [1.2,2.4,3.6,4.8,6,7.5,9])
        for(let i=0;i<16;i++)offsets.push([radius*Math.cos(i*TAU/16),radius*Math.sin(i*TAU/16)]);
    const fits=(room,existing)=>Math.abs(room.x)+room.w/2<=half[0]-.55
        &&Math.abs(room.z)+room.d/2<=half[1]-.75&&!onTrack(room,2.15)
        &&!existing.some(r=>overlap(r,room,1.6));
    // Keep authored locations whenever possible; nudge a building onto
    // the shoulder of its block if the rounded rails occupy a corner.
    for(const original of authored){
        let room;
        for(const scale of [1,.95,.87,.8]){
            for(const [dx,dz] of offsets){
                const candidate={...original,x:original.x+dx,z:original.z+dz,w:original.w*scale,d:original.d*scale};
                if(fits(candidate,[...rooms,...bases])){room=candidate;break;}
            }
            if(room)break;
        }
        if(!room)throw Error(id+' edifício sem espaço: '+original.name);
        rooms.push(room);
    }
    rooms.push(...bases);
    const plan={id,long:true,half:[...half],rooms,obstacles:[],ceilings:[],posts:[],roomMetadata:[],retained:[],
        removed:[],clearRegions:[],covers:[],landmarks:[],walkable:[],terraces:[],pickups:[],zones,
        spawns:[],critical:[...ends,...zones],rail};
    for(let i=0;i<rooms.length;i++){
        const room=rooms[i];
        if(Math.abs(room.x)+room.w/2>half[0]-.55||Math.abs(room.z)+room.d/2>half[1]-.75||
            onTrack(room,2.15)||rooms.slice(0,i).some(r=>overlap(r,room,1.6)))
            throw Error(id+' edifício mal posicionado: '+room.name);
        room.sides={};room.entries=[];room.furniture=[];
        for(const side of edges){
            const wall=wallPlan(room,side,[]);
            room.sides[side]=wall;
            room.entries.push(...wall.entries);
            if(!room.solid){
                plan.obstacles.push(...wall.walls.map(s=>s.o));
                plan.ceilings.push(...wall.ceilings.map(({x,z,w,d,h,base})=>({x,z,w,d,h,base})));
            }
        }
        if(room.solid)plan.obstacles.push(rectangle(room.x,room.z,room.w+.43,room.d+.43,room.height));
        plan.ceilings.push(...roofCollision(room));
        plan.clearRegions.push(rectangle(room.x,room.z,room.w+.9,room.d+.9,room.height+2));
    }
    const walls=plan.obstacles.slice();
    for(const room of rooms){
        if(room.solid)continue;
        if(!room.base)resolveDoorways(room,walls);
        const {name,x,z,w,d,entries}=room;
        plan.roomMetadata.push({name,x,z,w,d,entries});
        if(!room.base){
            const approaches=entryApproaches(room);
            for(const spec of room.props){
                const o=placeFurniture(spec,room,approaches,plan.critical,room.furniture);
                if(o)room.furniture.push(o);
            }
            fillFurnishings(room,approaches,plan.critical,room.furniture);
            for(const o of room.furniture){
                o.parts=coverParts(o);plan.obstacles.push(...o.parts);
            }
        }
    }
    const approach=bases.map(room=>edges.flatMap(side=>room.sides[side].entries.map(([x,z])=>{
        const {ry}=perimeter(room,side);
        return [x+Math.sin(ry)*2.4,z+Math.cos(ry)*2.4];
    })));
    plan.bases=bases.map(({name,x,z,w,d,entries})=>({name,x,z,w,d,entries}));
    plan.spawns=bases.flatMap((r,i)=>[[r.x,r.z],...approach[i]]);
    const fixed=[...rooms.flatMap(entryApproaches),...plan.critical,...plan.spawns];
    plan.critical=fixed;
    for(const original of design.terraces){
        const sides=['N','E','S','W'];
        let terrace;
        for(const turn of [0,1,3,2]){
            const angle=turn*PI/2,cos=Math.round(Math.cos(angle)),sin=Math.round(Math.sin(angle));
            for(const [dx,dz] of [...offsets,...[10.5,12,14].flatMap(radius=>Array.from({length:16},(_,i)=>[radius*Math.cos(i*TAU/16),radius*Math.sin(i*TAU/16)]))]){
                const rotate=o=>{
                    const x=o.x-original.x,z=o.z-original.z;
                    return {...o,x:original.x+dx+x*cos-z*sin,z:original.z+dz+x*sin+z*cos,
                        w:turn%2?o.d:o.w,d:turn%2?o.w:o.d};
                };
                const boxes=original.boxes.map(rotate);
                if(boxes.some(o=>Math.abs(o.x)+o.w/2>half[0]-1.2||Math.abs(o.z)+o.d/2>half[1]-1.2||
                    onTrack(o,1.8)||rooms.some(r=>overlap(r,o,1.35))||collidesPoints(o,fixed,1.25)
                    ||plan.terraces.some(t=>t.boxes.some(b=>overlap(b,o,1.6)))))continue;
                terrace={...original,x:original.x+dx,z:original.z+dz,w:boxes[0].w,d:boxes[0].d,
                    side:sides[(sides.indexOf(original.side)+turn)%4],boxes,bounds:rotate(original.bounds)};
                break;
            }
            if(terrace)break;
        }
        if(!terrace)throw Error(id+' terraço sem espaço: '+original.name);
        plan.terraces.push(terrace);
        for(const o of terrace.boxes){
            if(Math.abs(o.x)+o.w/2>half[0]-1.2||Math.abs(o.z)+o.d/2>half[1]-1.2||
                onTrack(o,1.8)||rooms.some(r=>overlap(r,o,1.35))||collidesPoints(o,fixed,1.25))
                throw Error(id+' terraço mal posicionado: '+terrace.name+' '+JSON.stringify(o));
            plan.walkable.push(plan.obstacles.length);
            plan.obstacles.push(o);
        }
        plan.clearRegions.push(terrace.bounds);
    }
    plan.posts=freeStandingPosts(plan,fixed);
    const free=o=>Math.abs(o.x)+o.w/2<half[0]-1.25&&Math.abs(o.z)+o.d/2<half[1]-1.25
        && !onTrack(o,1.70)&&!collidesPoints(o,fixed,1.45)
        && !rooms.some(r=>overlap(r,o,1.55))&&![...plan.obstacles,...plan.posts].some(r=>overlap(r,o,1.45));
    const variants=[...streetSignatures[id],...streetVariants[id]];
    function placeCover(x,z,i){
        for(let j=0;j<variants.length;j++){
            const spec=variants[(i+j)%variants.length];
            const o={...spec,x,z};
            if(!free(o))continue;
            o.parts=coverParts(o);
            plan.obstacles.push(...o.parts);plan.covers.push(o);
            plan.clearRegions.push(rectangle(x,z,o.w+.3,o.d+.3,o.h+1));
            return true;
        }
        return false;
    }
    // Shelter alternates sides of the physical railway. In the broad yards
    // also fill authored landmarks, while preserving every clear approach.
    let distance=0,next=7,index=0;
    for(let i=1;i<rail.length;i++){
        const [x,z]=rail[i-1],dx=rail[i][0]-x,dz=rail[i][1]-z,len=Math.hypot(dx,dz);
        while(next<distance+len){
            const t=(next-distance)/len,px=x+dx*t,pz=z+dz*t;
            const sign=index%2?1:-1;
            for(const off of [sign*4.7,sign*6.8,-sign*4.7,-sign*6.8,sign*9.0]){
                if(placeCover(px-dz/len*off,pz+dx/len*off,index))break;
            }
            index++;next+=6.1;
        }
        distance+=len;
    }
    for(const [i,[x,z]] of design.coverAnchors.entries())placeCover(x,z,i+index);
    for(const [x,z] of [...design.pickups,...approach.flat()]){
        let chosen;
        for(let r=0;!chosen&&r<=6;r+=.7)for(let a=0;a<16;a++){
            const q=[x+Math.cos(a*TAU/16)*r,z+Math.sin(a*TAU/16)*r];
            if(Math.abs(q[0])<half[0]-1.3&&Math.abs(q[1])<half[1]-1.3&&
                !onTrack(rectangle(...q,.12,.12,0),2.1)&&
                ![...plan.obstacles,...plan.posts].some(o=>nearPoint(o,q,1.05))&&
                !plan.pickups.some(p=>Math.hypot(p[0]-q[0],p[1]-q[1])<5.5)){
                chosen=q;break;
            }
        }
        if(chosen)plan.pickups.push(chosen);
    }
    const boxes=[...plan.obstacles,...plan.posts];
    const blocked=boxes.find(o=>onTrack(o));
    if(blocked)throw Error(id+' obstrução na via '+JSON.stringify(blocked));
    for(const a of approach[0])for(const b of approach[1]){
        const dx=b[0]-a[0],dz=b[1]-a[1],length=Math.hypot(dx,dz);
        if(!boxes.some(o=>o.h>1.8&&rayHit(o,{x:a[0],z:a[1],dx:dx/length,dz:dz/length,length})!==Infinity))
            throw Error(id+' visada direta entre saídas '+a+' -> '+b);
    }
    return plan;
}

export function planGarden(id,runtime) {
    if(!designs[id])throw new Error('missing tactical design '+id);
    const plan=planArena(id,runtime,gardenDesign(id,designs[id],streetSignatures[id],streetVariants[id],streetLandmarks[id]));
    plan.half=[32,24];
    return plan;
}

function gardenPoints(garden){
    const [x,z]=garden.core,length=Math.hypot(x,z),nx=x/length,nz=z/length;
    const spawn=[x+4.5*nx,z+4.5*nz];
    const pot=[spawn[0]-2.32*nx-1.45*nz,spawn[1]-2.32*nz+1.45*nx];
    return [garden.core,spawn,pot,...garden.gates,...garden.beds];
}

function blocksGardenLane(o,garden){
    const [x,z]=garden.core;
    if(Math.hypot(Math.max(0,Math.abs(o.x-x)-o.w/2),Math.max(0,Math.abs(o.z-z)-o.d/2))<6.7)return true;
    // Keep the full boss-width approach clear, including both corners of
    // the obstacle's box. The other objects provide cover on its shoulders.
    const expanded={...o,w:o.w+4.1,d:o.d+4.1};
    return garden.lanes.some(path=>path.some(([a,b],i)=>{
        if(!i)return false;
        const [x,z]=path[i-1],length=Math.hypot(a-x,b-z);
        return rayHit(expanded,{x,z,dx:(a-x)/length,dz:(b-z)/length,length})!==Infinity;
    }));
}

function planArena(id,runtime,design) {
    const garden=design.garden;
    const critical=garden?gardenPoints(garden):[...runtime.zones,...runtime.pickups,...runtime.spawns,[0,0],[0,6.1],[0,-10],[0,-20]];
    const rooms=design.rooms.map(r=>({...r,doors:r.doors.map(d=>[...d]),props:r.props.map(p=>({...p}))}));
    connectRooms(rooms);
    // Replace existing whole pieces if a new footprint approaches them too
    // closely. Adjacent old walls must not strand agents in sub-width alleys.
    const removed=runtime.obstacles.filter(o=>garden||rooms.some(r=>overlap(r,o,1.45)));
    const retained=runtime.obstacles.filter(o=>!removed.includes(o));
    const clearRegions=[...rooms.map(r=>({...r,w:r.w+1.2,d:r.d+1.2,h:r.height+2.5})),
        ...removed.map(o=>({...o,w:o.w+2.15,d:o.d+2.15,h:o.h+1.7}))];
    if(garden){
        const [x,z]=garden.core;
        clearRegions.push(rectangle(x,z,14,14,8));
        for(const path of garden.lanes){
            const lane=lanePath(path);
            for(let t=0;t<lane.length;t+=1.6)clearRegions.push(rectangle(...lane.at(t),5,5,8));
        }
    }
    const obstacles=[...retained],ceilings=[],roomMetadata=[];
    for(const room of rooms){
        room.sides={};
        room.entries=[];
        if(room.gallery){
            room.entries=[along(room,'N',0),along(room,'S',0)];
            ceilings.push(...roofCollision(room));
            room.furniture=[];
            roomMetadata.push({name:room.name,x:room.x,z:room.z,w:room.w,d:room.d,entries:room.entries});
            continue;
        }
        for(const side of edges){
            const planned=wallPlan(room,side,critical);
            room.sides[side]=planned;
            room.entries.push(...planned.entries);
            obstacles.push(...planned.walls.map(w=>w.o));
            ceilings.push(...planned.ceilings.map(({x,z,w,d,h,base})=>({x,z,w,d,h,base})));
        }
        ceilings.push(...roofCollision(room));
    }
    const wallObstacles=obstacles.slice(retained.length);
    for(const room of rooms)if(!room.gallery){
        resolveDoorways(room,wallObstacles);
        roomMetadata.push({name:room.name,x:room.x,z:room.z,w:room.w,d:room.d,entries:room.entries});
    }
    const approaches=rooms.flatMap(entryApproaches);
    // A retained crate just outside a new entrance can still choke the
    // approach even though it sits outside the building footprint. Remove
    // its old primitive group as well; cover candidates will be added back
    // only where they cannot obstruct a doorway.
    for(let i=retained.length-1;i>=0;i--){
        const o=retained[i];
        if(!collidesPoints(o,approaches,1.18))continue;
        retained.splice(i,1);
        obstacles.splice(obstacles.indexOf(o),1);
        removed.push(o);
        clearRegions.push({...o,w:o.w+2.15,d:o.d+2.15,h:o.h+1.7});
    }
    for(const room of rooms){
        if(room.gallery)continue;
        const furniture=[];
        for(const spec of room.props){
            const o=placeFurniture(spec,room,approaches,critical,furniture);
            if(!o)continue;
            furniture.push(o);
        }
        fillFurnishings(room,approaches,critical,furniture);
        for(const o of furniture){
            o.parts=coverParts(o);
            obstacles.push(...o.parts);
        }
        room.furniture=furniture;
    }
    // The ship's bow visibly tapers beyond the western arena boundary. Seal
    // the narrow slice of that hull still inside the playable world as well.
    for(const r of rooms.filter(r=>r.kind==='ship'))
        obstacles.push(rectangle(r.x-r.w/2-.46,r.z,.92,r.d*.88,r.height));
    const terrain={walkable:[]};
    if(garden){
        Object.assign(terrain,{id,garden,rooms,obstacles,ceilings,clearRegions,critical,approaches});
        placeHeights(terrain,o=>!blocksGardenLane(o,garden));
        const {terraces,banks}=terrain.heights;
        for(const feature of [...terraces,...banks])approaches.push(...feature.accesses);
    }
    const landmarks=[];
    for(const original of garden?design.landmarks:streetLandmarks[id]??[]){
        const candidates=[];
        if(garden){
            // Straddle the northern road, away from doorways and spawn pads.
            const route=lanePath(garden.lanes.at(-1));
            for(const fraction of [.32,.21,.14,.45,.54,.09,.6,.69]){
                const {x,z,dz}=route.sample(route.length*fraction);
                if(Math.abs(dz)<.7)continue;
                for(const w of [original.w,7.4,6.8,9.5]){
                    for(const offset of [0,-.55,.55,-1.,1.])
                        candidates.push({...original,x:x+offset,z,w});
                }
            }
        }else for(const [shift,width] of [[0,1],[-1.6,1],[1.6,1],[0,.83],[-1.6,.83],[1.6,.83],[-2.8,.92],[2.8,.92]])
            candidates.push({...original,z:original.z+shift,w:original.w*width});
        for(const l of candidates){
            const posts=[];
            const wide=l.kind==='fabric'||l.kind==='trellis';
            for(const a of [-1,1])for(const b of (wide?[-1,1]:[0]))
                posts.push(rectangle(l.x+a*l.w*.5,l.z+b*l.d*.5,wide?.37:.65,wide?.37:.70,l.h-.28));
            if(posts.some(o=>(garden?blocksGardenLane(o,garden):coreBlocked(o))||collidesPoints(o,[...critical,...approaches],1.24)
                || rooms.some(r=>overlap(r,o,.7))||obstacles.some(p=>overlap(p,o,1.30))))continue;
            landmarks.push({...l,posts});
            obstacles.push(...posts);
            for(const o of posts)clearRegions.push({...o,w:o.w+.65,d:o.d+.65});
            ceilings.push({...rectangle(l.x,l.z,l.w+.55,l.d+.22,l.h+.18),base:l.h-.28});
            break;
        }
    }
    const covers=[];
    const feasible=spec=>{
        const o=rectangle(spec.x,spec.z,spec.w,spec.d,spec.h);
        return Math.abs(o.x)+o.w/2<(garden?30.8:22.9)&&Math.abs(o.z)+o.d/2<22.9&&!(garden?blocksGardenLane(o,garden):coreBlocked(o))
            && !collidesPoints(o,[...critical,...approaches],garden?1.9:1.35)
            && !rooms.some(r=>overlap(r,o,.82))
            && !obstacles.some(p=>overlap(p,o,1.55));
    };
    const tryCover=spec=>{
        if(!feasible(spec))return false;
        const placed={...spec,parts:coverParts(spec)};
        obstacles.push(...placed.parts);covers.push(placed);return true;
    };
    if(garden){
        // Keep each featured street object near the authored shoulder;
        // do not use the normal arena's extra sightline-blocking cover pass.
        const offsets=[[0,0]];
        for(const radius of [.9,1.8,2.7,3.6,4.5])for(let i=0;i<12;i++)
            offsets.push([radius*Math.cos(i*TAU/12),radius*Math.sin(i*TAU/12)]);
        for(const desired of design.covers){
            for(const [dx,dz] of offsets){
                if(tryCover({...desired,x:desired.x+dx,z:desired.z+dz}))break;
            }
        }
        // Leave low, theme-specific shelter beside the approaches. The
        // solid pieces are exported to exactly the same geometry as bullets.
        const side=Math.sign(garden.core[0]),options=streetVariants[id];
        for(const [i,[x,z]] of [[-27,-7],[27,3],[-28,15],[28,-18],[-17,18],[26,8],[28,-8],[-27,4],[-5,19],[20,11],[7,-16],[-17,10],[-2,3],[6,5],[-19,-16],[4,18],
            [20,-13],[1,-9],[-20,20],[-10,7],[10,-20]].entries()){
            if(covers.length>=16)break;
            const item=options[(i+1)%options.length];
            for(const [dx,dz] of offsets){
                if(tryCover({...item,x:side*(x+dx),z:z+dz}))break;
            }
        }
    }else{
    const authored=streetSignatures[id]??[];
    const offsets=[[0,0],[0,-.32],[0,.32],[0,-.45],[0,.45],[0,-.7],[0,.7],[.8,0],[-.8,0],[0,-1.4],[0,1.4],[1.6,0],[-1.6,0],[.8,.8],[-.8,.8],[.8,-.8],[-.8,-.8],[0,-2.2],[0,2.2],[2.3,0],[-2.3,0]];
    for(const desired of authored){
        // The specifically authored centerpiece goes first. Search nearby
        // positions to accommodate old colliders and doorway approaches.
        const rays=longRays(obstacles,critical);
        const nearAxis=Math.abs(desired.x)<.5;
        const choices=[];
        for(const [dx,dz] of offsets){
            if(nearAxis&&Math.abs(dx)>1.6)continue;
            for(const swap of [false,true]){
                const o={...desired,x:desired.x+dx,z:desired.z+dz,w:swap?desired.d:desired.w,d:swap?desired.w:desired.d};
                if(!feasible(o))continue;
                const move=Math.hypot(dx,dz);
                const score=coverBenefit(o,rays)-move*(nearAxis?112:42)-(swap?36:0);
                choices.push({o,score});
            }
        }
        choices.sort((a,b)=>b.score-a.score);
        if(choices.length)tryCover(choices[0].o);
    }
    for(const cover of design.covers)tryCover(cover);
    const group=roomKits[rooms[0].kind];
    const candidates=[];
    // Remaining large gaps on the main street and flanks are measured by
    // rays. Stagger furniture rather than adding a regular array of crates.
    for(let z=-19.0,i=0;z<=19.3;z+=3.2,i++){
        for(const x of [0,i%2===0?-2.9:2.9,i%2===0?3.5:-3.5,-5.3,5.3,-7.7,7.7,-10.5,10.5,-14.1,14.1,-17.9,17.9,-20.0,20.0])
            candidates.push([x,z]);
    }
    const target=11;
    for(let iteration=0;covers.length<target&&iteration<target+2;iteration++){
        const rays=longRays(obstacles,critical);
        let best=null;
        const variants=[...authored,...(streetVariants[id]??[])];
        const useLow=covers.filter(o=>o.h<1.6).length<2&&covers.length>4;
        for(const [x,z] of candidates){
            for(const template of variants){
                const count=covers.filter(o=>o.kind===template.kind).length;
                if(count>=3 || (useLow&&template.h>=1.6))continue;
                for(const swap of [false,true]){
                    const w=Math.min(swap?template.d:template.w,2.65),d=Math.min(swap?template.w:template.d,2.9);
                    const o={...template,x,z,w,d,h:template.h};
                    if(!feasible(o))continue;
                    const score=coverBenefit(o,rays)/(1+count*.44)+Math.max(0,4.5-Math.abs(x))*4+(useLow?12:0);
                    if(!best||score>best.score)best={o,score};
                }
            }
        }
        if(!best||best.score<8)break;
        tryCover(best.o);
    }
    // When the layout cannot hold another vehicle, a smaller themed cover
    // completes an actual flank without sacrificing circulation.
    for(const [x,z] of candidates){
        if(covers.length>=target)break;
        const [kind,w,d,h]=group[covers.length%2];
        tryCover(C(kind,x,z,Math.min(w,2.05),Math.min(d,1.65),h));
    }
    }
    const bad=obstacles.filter(o=>collidesPoints(o,critical,1.05));
    if(bad.length)throw new Error(id+' has inaccessible critical point: '+JSON.stringify(bad));
    for(const o of covers)clearRegions.push({...o,w:o.w+.28,d:o.d+.28});
    const plan={id,rooms,retained,removed,clearRegions,covers,landmarks,obstacles,ceilings,roomMetadata,critical};
    const fixed=garden?[...critical,...approaches]:[...runtime.zones,...runtime.spawns,...approaches,[0,0],[0,6.1],[0,-10],[0,-20]];
    plan.posts=freeStandingPosts(plan,fixed);
    if(garden){
        plan.garden=garden;
        plan.walkable=terrain.walkable;
        plan.heights=terrain.heights;
        for(const bank of plan.heights.banks)lookout(plan,bank);
        plan.pickups=[];
        for(const [x,z] of runtime.pickups)plan.pickups.push(gardenPickup([x*1.27,z],plan));
    }else plan.pickups=runtime.pickups.map(point=>pickupNear(point,plan));
    return plan;
}

function gardenPickup(origin,plan){
    const boxes=[...plan.obstacles,...plan.posts];
    const occupied=[...gardenPoints(plan.garden),...plan.pickups];
    const available=p=>Math.abs(p[0])<30.5&&Math.abs(p[1])<22.5&&!boxes.some(o=>nearPoint(o,p,1.15))&&
        !occupied.some(([x,z])=>Math.hypot(p[0]-x,p[1]-z)<2.5);
    if(available(origin))return origin;
    for(let r=.5;r<=16;r+=.5)for(let a=0;a<24;a++){
        const p=[origin[0]+r*Math.cos(a*TAU/24),origin[1]+r*Math.sin(a*TAU/24)];
        if(available(p))return p;
    }
    throw Error(plan.id+' garden pickup trapped at '+origin);
}

function pickupNear(point,{obstacles,posts,id}){
    if(!posts.some(o=>nearPoint(o,point,1.06)))return point;
    const boxes=[...obstacles,...posts];
    for(let i=1;i<=15;i++)for(let j=0;j<24;j++){
        const a=j*PI/12;
        const p=[point[0]+i*.2*Math.cos(a),point[1]+i*.2*Math.sin(a)];
        if(p.every(x=>Math.abs(x)<22.9)&&!boxes.some(o=>nearPoint(o,p,1.06)))return p;
    }
    throw Error(id+' pickup trapped at '+point);
}

// Doorways can reach the end of an open gallery. Where masonry is absent,
// the two trim posts are still solid. Keep the actual gap between them.
function freeStandingPosts(plan,fixed){
    const posts=[];
    for(const room of plan.rooms)for(const [side,wall] of Object.entries(room.sides)){
        for(const opening of wall.openings){
            if(opening.kind!=='door')continue;
            opening.jambs=jambOffsets(opening).filter(u=>{
                const [x,z]=along(room,side,u);
                if(plan.obstacles.some(o=>o.h>=opening.top-.15 && nearPoint(o,[x,z],.025)))return true;
                const pair=[-1,1].map(sign=>{
                    const [px,pz]=along(room,side,u,sign*(wallThickness/2+.008+jamb.depth));
                    return rectangle(px,pz,isHorizontal(side)?jamb.w:jamb.d,isHorizontal(side)?jamb.d:jamb.w,opening.top);
                });
                if(pair.some(o=>collidesPoints(o,fixed,1.06)))return false;
                posts.push(...pair);
                return true;
            });
        }
    }
    return posts;
}
const jamb={w:.16,d:.14,depth:.08};
const jambOffsets=({a,b,jambs})=>jambs??[a-.075,b+.075];
export function exportLayout(plan){
    return {obstacles:[...plan.obstacles,...plan.posts],ceilings:plan.ceilings,rooms:plan.roomMetadata,pickups:plan.pickups,
        ...(plan.bases?{bases:plan.bases,half:plan.half,zones:plan.zones}:{half:plan.half,spawns:plan.spawns,zones:plan.zones}),
        ...(plan.garden?{walkable:plan.walkable,garden:{...plan.garden,spawn:gardenPoints(plan.garden)[1],home:gardenPoints(plan.garden)[2]}}:{}),
        ...(plan.long?{walkable:plan.walkable,spawns:plan.spawns}:{})};
}

// Architecture, fixtures and furnishings -----------------------------------
const palettes={
    bakery:     {style:'plaster',wall:'#ead0a0',trim:'#f7e3c1',beam:'#91634b',roof:'#b55445',shade:'#c9a77e',accent:'#6f9d87',floor:['#cbb48c','#e0c7a1','#b9a17c'],glow:'#ffe8b2',sign:'leaf'},
    workshop:   {style:'wood',wall:'#c8ab84',trim:'#f1d6a7',beam:'#795c49',roof:'#ad623d',shade:'#a88366',accent:'#628e8c',floor:['#b8a083','#c4ac87','#ab8d71'],glow:'#ffe4ac',sign:'sun'},
    greenhouse: {style:'glass',wall:'#a8c7b1',trim:'#d4e5c8',beam:'#638b72',roof:'#8bb8b4',shade:'#91ab90',accent:'#d1e7ac',floor:['#a5a584','#c0b88f','#cbbf9c'],glow:'#eaf5c8',sign:'flower'},
    market:     {style:'adobe',wall:'#d6a36e',trim:'#f0cf95',beam:'#92664c',roof:'#c18a5e',shade:'#b28559',accent:'#68999a',floor:['#d0a778','#c2a070','#e0ba86'],glow:'#ffd59a',sign:'sun'},
    cistern:    {style:'adobe',wall:'#d7b180',trim:'#e8cfa2',beam:'#9d7354',roof:'#b58f62',shade:'#af916e',accent:'#709395',floor:['#c9ad81','#e0c49b','#b89d77'],glow:'#fff0bb',sign:'fish'},
    alpine:     {style:'wood',wall:'#af856d',trim:'#e5e9e7',beam:'#725747',roof:'#637f8a',shade:'#8d7568',accent:'#87b8c4',floor:['#908a7d','#a8a49b','#b6b7b1'],glow:'#ffe7bd',sign:'mountain'},
    lodge:      {style:'wood',wall:'#c9a183',trim:'#ede2d4',beam:'#755547',roof:'#8e9ca4',shade:'#a48675',accent:'#b86f58',floor:['#ab967d','#c1ac92','#938579'],glow:'#ffdb9b',sign:'mountain'},
    terminal:   {style:'metal',wall:'#526881',trim:'#8ba4ab',beam:'#3b4e66',roof:'#43576e',shade:'#48586d',accent:'#69e2df',floor:['#4b596f','#58647c','#42556b'],glow:'#8af2eb',sign:'bolt'},
    substation: {style:'metal',wall:'#605577',trim:'#a69bb7',beam:'#4a435e',roof:'#48465d',shade:'#504964',accent:'#d78ad5',floor:['#555067','#646075','#504a66'],glow:'#e6a8ef',sign:'bolt'},
    fishmarket: {style:'wood',wall:'#c7c6ae',trim:'#eee1c7',beam:'#806f59',roof:'#738d92',shade:'#a9ac9b',accent:'#75a89f',floor:['#b9a68e','#cbbda6','#9da49d'],glow:'#ffeacc',sign:'fish'},
    boatyard:   {style:'wood',wall:'#a9b7b3',trim:'#d9ceb7',beam:'#746e60',roof:'#59818a',shade:'#8b9e9e',accent:'#af6e57',floor:['#999b8b','#b6b4a2','#a59b85'],glow:'#fff0cf',sign:'anchor'},
    cloister:   {style:'stone',wall:'#b0af8b',trim:'#d5cba7',beam:'#788e77',roof:'#92987a',shade:'#919a83',accent:'#7a9c71',floor:['#a6aa8f','#c0bca0','#919b84'],glow:'#fff0c5',sign:'leaf'},
    temple:     {style:'stone',wall:'#aaa78a',trim:'#d4c69e',beam:'#858b75',roof:'#898e76',shade:'#8f9580',accent:'#6f987d',floor:['#b1ad91','#c1b897','#929982'],glow:'#ffe4a1',sign:'sun'},
    forge:      {style:'metal',wall:'#756366',trim:'#b79378',beam:'#51494f',roof:'#5b5258',shade:'#69585b',accent:'#e69b59',floor:['#62545a','#806c67','#6b5d60'],glow:'#ffa85c',sign:'bolt'},
    mine:       {style:'cave',wall:'#75635e',trim:'#a98b78',beam:'#554950',roof:'#65575a',shade:'#69575b',accent:'#ee9b54',floor:['#756363','#826c66','#63575a'],glow:'#ffbf72',sign:'sun'},
    grotto:     {style:'cave',wall:'#78778e',trim:'#b3a9c6',beam:'#5e567a',roof:'#665b7d',shade:'#686984',accent:'#8de6d8',floor:['#77728f','#88809d','#675f82'],glow:'#a0f3e2',sign:'flower'},
    mycelium:   {style:'organic',wall:'#997eaf',trim:'#c4b3c9',beam:'#786590',roof:'#ad83bb',shade:'#877098',accent:'#e2a6da',floor:['#80748f','#9a8bac','#726a85'],glow:'#edafe8',sign:'flower'},
    barn:       {style:'wood',wall:'#b66b57',trim:'#e0c4a0',beam:'#8b5948',roof:'#6f715f',shade:'#a15d4c',accent:'#d9b760',floor:['#b4a17e','#c3ad87','#a38d68'],glow:'#ffe8b2',sign:'sun'},
    farmshop:   {style:'wood',wall:'#b8a17e',trim:'#dac69d',beam:'#8a7658',roof:'#8a7962',shade:'#a18a69',accent:'#819d56',floor:['#b3a17d','#c5b38d','#a49372'],glow:'#ffe7ad',sign:'leaf'},
    teahouse:   {style:'lattice',wall:'#d5c2a2',trim:'#ebd5b5',beam:'#a26852',roof:'#4f888a',shade:'#b6a58c',accent:'#709e9b',floor:['#c8b79b','#bca88e','#d1c2a7'],glow:'#ffe1ad',sign:'flower'},
    pavilion:   {style:'lattice',wall:'#d2bfa5',trim:'#ead6bb',beam:'#a9554e',roof:'#4e8589',shade:'#b6a08f',accent:'#71a0a0',floor:['#c6b39c','#b9aa95','#d3c3a8'],glow:'#ffdab0',sign:'flower'},
    warehouse:  {style:'metal',wall:'#859798',trim:'#c0c3b6',beam:'#57696c',roof:'#667b81',shade:'#78898a',accent:'#d2af61',floor:['#778487','#909a96','#6d7d80'],glow:'#f4d9a8',sign:'cargo'},
    garage:     {style:'metal',wall:'#8e9298',trim:'#c4b7a0',beam:'#616b73',roof:'#667981',shade:'#777e86',accent:'#d49d5d',floor:['#8b8a83','#797c7c','#a09d90'],glow:'#ffe0ab',sign:'cargo'},
    ship:       {style:'metal',wall:'#778d8b',trim:'#c2c7b8',beam:'#50696c',roof:'#84908a',shade:'#667e7d',accent:'#baba8b',floor:['#8a8d7c','#9da394','#78857e'],glow:'#f4dfb7',sign:'anchor'},
    shrine:     {style:'lattice',wall:'#c2ae87',trim:'#e0ccaa',beam:'#a45f48',roof:'#66796d',shade:'#a99779',accent:'#d3a35d',floor:['#bba984','#d0bea1','#a99878'],glow:'#ffd9a5',sign:'sun'},
    archive:    {style:'lattice',wall:'#c1af90',trim:'#e1caa5',beam:'#96624f',roof:'#8a8063',shade:'#aa9677',accent:'#d0a269',floor:['#bda987','#cdbb9e','#ae9c7e'],glow:'#ffdca3',sign:'leaf'},
};

function panelFaces(k,room,side) {
    const p=perimeter(room,side), offset=wallThickness/2+.008;
    const [x,z]=along(room,side,0,offset),[ix,iz]=along(room,side,0,-offset);
    return [[face(k,x,z,p.ry),1],[face(k,ix,iz,p.ry+PI),-1]];
}

// These palettes belong to the full-sized districts. The silhouettes and
// treatments follow the use of the building (storehouse, shrine, kiln),
// while the compact levels continue to consume their original palettes.
function longPalette(room,p,theme) {
    const name=room.name;
    let facade,colors={};
    switch(theme){
        case 'farol':
            if(name.includes('Sinais')){
                facade='beacon';colors={wall:'#e9dfbd',shade:'#b4b9ae',beam:'#728b88',trim:'#fbf0d5',accent:'#b65f4d',roof:'#557d82'};
            }else if(room.kind==='boatyard'){
                facade='dock';colors={wall:'#83a4a5',shade:'#71969b',beam:'#526d70',trim:'#e0d2ad',accent:'#b97654',roof:'#4d7f88'};
            }else if(/Conservas|Sal/.test(name)){
                facade='coast_store';colors={wall:name.includes('Sal')?'#d7c8a5':'#9aafa6',shade:'#9d9c83',beam:'#637b75',trim:'#f1dfb9',accent:'#397b83',roof:'#789092'};
            }else{
                facade='harbor';colors={wall:'#c9c3a2',shade:'#a2aa97',beam:'#64817c',trim:'#f2dfbd',accent:'#426f7b',roof:'#537e8a'};
            }
            break;
        case 'vulcao':
            facade=room.kind==='mine'?'mineshaft':/Forno/.test(name)?'kiln':/Caldeiras|Chaminés|Refrigeração/.test(name)?'boiler':'foundry';
            colors=room.kind==='mine'?{wall:'#6d605e',trim:'#b59b84',roof:'#58545a',accent:'#c48e5a'}:
                facade==='kiln'?{wall:'#935e53',shade:'#784b46',beam:'#583f40',trim:'#c49071',accent:'#fa9b4c',roof:'#59494a'}:
                facade==='boiler'?{wall:'#68676a',shade:'#57575b',beam:'#413f46',trim:'#b1a38f',accent:'#e89b5b',roof:'#514e58'}:
                {wall:'#7d6863',shade:'#65565a',beam:'#47454c',trim:'#bfa18c',accent:'#d79862',roof:'#534f55'};
            break;
        case 'fungos':
            facade=room.kind==='mycelium'?'mycelium':'crystal';
            colors=facade==='mycelium'?{wall:'#9b7eaf',shade:'#76668b',beam:'#685a80',trim:'#c7aed9',roof:name.includes('Safira')?'#7595be':'#ab78be',accent:'#eeb6d7',glow:'#edbafe'}:
                {wall:'#77788f',shade:'#626980',beam:'#535872',trim:'#adadd2',roof:'#5b677f',accent:'#80d7d4',glow:'#b6faff'};
            break;
        case 'fazenda':
            facade=room.kind==='barn'?'barn':room.kind==='greenhouse'?'glasshouse':room.roof==='silo'?'silo':'farm';
            if(facade==='barn')colors={wall:name.includes('Aveia')?'#ab8a5c':'#b15c47',shade:'#8d533d',beam:'#e0c197',trim:'#fff0c5',accent:'#c49855',roof:'#667b67'};
            if(facade==='glasshouse')colors={wall:'#9bc5b2',shade:'#719d92',beam:'#688b78',trim:'#e5eaca',accent:'#90c5a2',roof:'#95bcb4'};
            if(facade==='silo')colors={wall:'#d3bd8d',shade:'#ad976a',beam:'#8f795e',trim:'#e6dbc0',accent:'#778b66',roof:'#a49d7c'};
            if(facade==='farm')colors={wall:name.includes('Irrigação')?'#9baf82':'#c8aa78',shade:'#a78e67',beam:'#74634d',trim:'#eddfab',accent:'#778b4d',roof:'#8d845f'};
            break;
        case 'canais':
            facade=room.kind==='shrine'?'water_shrine':room.kind==='archive'?'water_archive':'water_house';
            colors=facade==='water_shrine'?{wall:'#ddcba2',shade:'#a9a487',beam:'#995f4e',trim:'#f2e2b9',accent:'#4e9997',roof:'#427d84'}:
                facade==='water_archive'?{wall:'#c0c7ad',shade:'#9cab9b',beam:'#536e69',trim:'#ede2c0',accent:'#769c94',roof:'#648b84'}:
                {wall:'#ded5b6',shade:'#adac96',beam:'#a16e58',trim:'#efe4c6',accent:'#71aea6',roof:'#4b9093'};
            break;
        case 'porto':
            facade=room.roof==='tower'?'port_control':room.kind==='garage'?'workshop':'port_store';
            colors=name.includes('Frigorífico')?{wall:'#b9c6c9',shade:'#94a9af',beam:'#627b87',trim:'#d5ded9',accent:'#82b5c2',roof:'#668891'}:
                facade==='port_control'?{wall:'#91a6a8',shade:'#718c91',beam:'#516772',trim:'#d0d5ca',accent:'#c7ab61',roof:'#536f79'}:
                /Contêineres|Seco/.test(name)?{wall:'#91a4a4',shade:'#758f92',beam:'#4f676c',trim:'#cbd0be',accent:'#c58d55',roof:'#587f85'}:
                {wall:'#8ca1a7',shade:'#758991',beam:'#4b6572',trim:'#bec8c3',accent:'#d0ad61',roof:'#637d88'};
            break;
        case 'outono':
            facade=room.kind==='shrine'?'autumn_shrine':'autumn_archive';
            colors=facade==='autumn_shrine'?{wall:'#ceb28a',shade:'#af9875',beam:'#984f3f',trim:'#ead4a9',accent:'#d39a52',roof:'#766b5e'}:
                {wall:'#d7c7a3',shade:'#baa27c',beam:'#7b5441',trim:'#f1dfb6',accent:'#b47c48',roof:'#8a765d'};
            break;
    }
    return {...p,...colors,longTheme:theme,facade};
}

function longWallSurface(k,f,room,side,p,segment){
    const {a,b,base=0,h}=segment,length=b-a,tall=h-base,mid=(a+b)/2;
    if(length<.14||tall<.20)return;
    const band=(y,hh,color,depth=.035)=> {
        if(y-hh/2>=base&&y+hh/2<=h)f.box(mid,y,depth,length-.05,hh,.045,color);
    };
    const bays=(spacing,draw)=>{
        const count=Math.max(1,Math.round(length/spacing));
        for(let j=0;j<count;j++)draw(a+(j+.5)*length/count,length/count,j);
    };
    switch(p.facade){
        case 'beacon':
            // Broad light-painted courses and the red navigation stripe.
            for(let y=base+.47;y<h-.19;y+=.70)band(y,.028,p.shade,.013);
            for(const y of [3.8,7.1])band(y,.75,p.accent,.022);
            break;
        case 'harbor': case 'dock': case 'coast_store':
            // Wide salt-bleached horizontal boards; warehouses have the
            // vertical bracing of timber sheds instead of a continuous grid.
            for(let y=base+.30;y<h-.12;y+=p.facade==='harbor'?.45:.56)band(y,.032,p.shade,.018);
            if(tall>1.8)bays(p.facade==='harbor'?3.4:2.6,(u,w)=>f.box(u-w*.47,base+tall*.5,.042,.085,tall-.12,.085,p.beam));
            if(base===0&&tall>1.1)band(.28,.28,p.beam,.038);
            if(tall>3.3)band(h-.40,.15,p.accent,.064);
            break;
        case 'kiln': case 'boiler': case 'foundry': case 'port_control': case 'port_store': case 'workshop':
            // Panel joints and broad reinforcing uprights, with weathered
            // bottom panels and occasional bolts. No glowing office grid.
            if(base===0&&tall>.95)band(.39,.55,p.shade,.020);
            for(let y=base+1.35;y<h-.18;y+=2.25)band(y,.038,p.shade,.025);
            bays(p.longTheme==='porto'?2.2:2.7,(u,w,j)=>{
                if(tall>1.0){
                    f.box(u-w*.47,base+tall*.5,.048,.105,tall-.09,.075,p.beam);
                    for(const y of [base+.20,h-.23])f.disc(u-w*.47,y,.094,.042,.042,p.trim);
                }
                if(p.facade==='port_store'&&w>1.2){
                    for(let x=u-w*.28;x<u+w*.34;x+=.44)f.box(x,base+tall*.5,.014,.028,tall-.1,.035,p.shade);
                }
            });
            if(tall>2.2)band(h-.26,.12,p.accent,.048);
            break;
        case 'crystal': case 'mineshaft':
            // Faces of weathered rock occur in irregular courses instead
            // of the tiny uniform panels on a manufactured facade.
            for(let y=base+.28,row=0;y<h-.15;y+=.78,row++){
                for(let u=a+.48+(row%2?.28:0);u<b-.30;u+=1.12){
                    const w=Math.min(.84,b-u-.07);
                    const q=f.p(u,y,.014);
                    k.part(chip,q,[w,.30,.13],k.choose([p.wall,p.wall,p.roof,p.shade,p.trim]),[k.rand(-.18,.18),perimeter(room,side).ry+k.rand(-.14,.14),k.rand(-.16,.16)]);
                }
            }
            if(base===0&&tall>1.3)band(.23,.18,p.beam,.036);
            break;
        case 'mycelium':
            // The tall ribs are organic growth. Vary their spacing, taper
            // and hue; the upper spore clusters glow locally.
            bays(1.8,(u,w,j)=>{
                const wave=Math.sin(u+room.x);
                k.ball(f.p(u,base+tall*.48,.032),[Math.min(.46,w*.30),tall*.43,.15],j%2?p.shade:p.wall,[0,perimeter(room,side).ry,.045*wave]);
                f.rod(u,base+.12,u+wave*.13,h-.13,.096,.034,p.beam);
                if(tall>2.5){
                    f.disc(u+wave*.08,base+tall*.71,.16,.10,.16,p.glow,'light');
                    f.disc(u-wave*.19,base+tall*.59,.13,.066,.08,p.accent,'light');
                }
            });
            break;
        case 'barn': case 'silo': case 'farm': case 'glasshouse':
            if(p.facade==='barn'){
                bays(.52,(u,w,j)=>f.box(u,base+tall*.5,.017,w-.036,tall-.07,.027,j%3?p.wall:p.shade));
                bays(4.0,(u,w)=>f.box(u-w*.47,base+tall*.5,.042,.12,tall-.06,.085,p.beam));
                band(h-.28,.18,p.trim,.054);
            }else if(p.facade==='glasshouse'){
                bays(1.35,(u,w)=>{
                    f.box(u,base+tall*.5,.025,w-.10,tall-.12,.06,p.shade);
                    f.box(u,base+tall*.5,.066,w-.24,tall-.27,.038,p.wall);
                    f.box(u-w*.48,base+tall*.5,.085,.075,tall-.12,.06,p.beam);
                });
                if(tall>1.6)band(base+tall*.58,.075,p.trim,.105);
            }else{
                for(let y=base+.28;y<h-.15;y+=.52)band(y,.028,p.shade,.017);
                if(tall>2.2)bays(3.5,(u,w)=>f.box(u-w*.47,base+tall*.5,.041,.10,tall-.1,.075,p.beam));
            }
            if(base===0&&tall>.9)band(.24,.26,p.beam,.044);
            break;
        default:
            // Lacquered columns frame larger plaster or rice-paper bays.
            // Let the sealed screens supply the fine lattice only where
            // there is a real design reason for a window.
            bays(p.longTheme==='outono'?2.75:2.45,(u,w)=>{
                f.box(u,base+tall*.5,.026,w-.15,tall-.12,.045,p.wall);
                f.box(u-w*.47,base+tall*.5,.059,.12,tall-.05,.074,p.beam);
            });
            if(base===0&&tall>1.1)band(.37,.38,p.shade,.059);
            if(tall>2.8)band(base+tall*.56,.11,p.beam,.061);
            if(tall>2.0)band(h-.24,.17,p.accent,.065);
            break;
    }
}

// Shutters, loading gates and glazed upper panels on sealed blocks. All
// are opaque relief on masonry: real ground-floor openings are still
// produced solely by wallPlan/openingTrim.
function longGlazing(f,u,y,w,h,p,n=3){
    f.box(u,y,.087,w+.16,h+.16,.12,p.trim);
    f.box(u,y,.158,w,h,.045,p.beam);
    for(let j=0;j<n;j++){
        const cell=w/n,x=u-w/2+(j+.5)*cell;
        f.box(x,y,.187,cell-.075,h-.11,.025,j%2?'#638e9a':'#456d80');
        f.box(x,y+h*.34,.207,(cell-.10)*.82,.075,.016,'#b4d6d5');
        if(j===1)f.box(x,y-h*.32,.209,(cell-.11)*.70,.038,.014,'#91b5b6');
    }
    f.box(u,y-h/2-.075,.139,w+.25,.13,.15,p.trim);
}
function longLouvers(f,u,y,w,h,p,vertical=false){
    f.box(u,y,.079,w+.14,h+.14,.10,p.trim);
    f.box(u,y,.143,w,h,.035,p.beam);
    const span=vertical?w:h,count=Math.max(3,Math.min(8,Math.ceil(span/.25)));
    for(let i=0;i<count;i++){
        const off=-span/2+(i+.5)*span/count;
        f.box(u+(vertical?off:0),y+(vertical?0:off),.179,vertical?span/count*.56:w-.14,vertical?h-.12:span/count*.56,.045,p.shade);
    }
}
function longShutter(f,u,y,w,h,p,metal=false){
    f.box(u,y,.090,w+.20,h+.17,.10,p.trim);
    f.box(u,y,.157,w,h,.045,p.beam);
    const count=Math.max(4,Math.min(10,Math.ceil((metal?h:w)/.34)));
    for(let i=0;i<count;i++){
        const off=((i+.5)/count-.5)*(metal?h:w);
        f.box(u+(metal?0:off),y+(metal?off:0),.188,metal?w-.13:w/count-.052,metal?h/count-.038:h-.12,.036,i%3?p.shade:p.wall);
    }
    if(!metal){
        for(const v of [-1,1]){
            f.box(u+v*w*.25,y+h*.32,.216,w*.45,.105,.036,p.trim);
            f.box(u+v*w*.25,y-h*.32,.216,w*.45,.105,.036,p.trim);
            f.rod(u+v*.055,y-h*.31,u+v*w*.44,y+h*.31,.219,.056,p.trim);
        }
    }else f.box(u,y-h*.33,.215,w*.91,.125,.035,p.accent);
    // Handles/latch visibly identify a closed, solid gate.
    for(const v of [-1,1])f.box(u+v*.18,y-h*.11,.232,.070,.24,.055,p.trim);
    f.box(u,y-h*.11,.264,.23,.055,.032,p.beam);
}
function longPaper(f,u,y,w,h,p,autumn){
    f.box(u,y,.083,w+.18,h+.18,.105,p.beam);
    f.box(u,y,.146,w,h,.038,autumn?'#b7a684':'#b9ccb8');
    for(let j=1;j<Math.floor(w/.28);j++){
        const x=u-w/2+j*w/Math.floor(w/.28);
        f.box(x,y,.179,.045,h-.08,.037,p.beam);
    }
    for(const k of [0.23,.69])f.box(u,y-h/2+k*h,.184,w-.06,.049,.039,p.beam);
    f.box(u,y+h*.37,.205,w,.075,.039,p.accent);
}
function longPorthole(f,u,y,r,p,lit=false){
    f.disc(u,y,.103,r*1.13,r*1.13,p.trim);
    f.disc(u,y,.118,r*.91,r*.91,p.beam);
    f.disc(u,y,.139,r*.74,r*.74,lit?p.glow:'#6e9baa',lit?'light':'solid');
    f.rod(u-r*.36,y+r*.17,u+r*.19,y+r*.37,.153,.023,'#c4dadd');
}

function longClosedFacade(k,room,p,rail){
    const closest=rail.reduce((a,b)=>
        Math.hypot(a[0]-room.x,a[1]-room.z)<Math.hypot(b[0]-room.x,b[1]-room.z)?a:b);
    const dx=(closest[0]-room.x)/room.w,dz=(closest[1]-room.z)/room.d;
    const front=Math.abs(dx)>Math.abs(dz)?(dx>0?'E':'W'):(dz>0?'S':'N');
    const height=room.height;
    for(const side of edges){
        const f=panelFaces(k,room,side)[0][0],span=perimeter(room,side).length,main=side===front;
        const pair=(draw)=> {
            const centers=span>=11.5?[-span*.24,span*.24]:[0];
            for(const u of centers)draw(u);
        };
        const cornice=(y,color=p.trim)=>f.box(0,y,.083,span-.26,.17,.095,color);
        const emblem=(y,kind=p.sign)=>pictogram(f,0,Math.min(y,height-.43),.43,.105,kind,p.trim,p.beam);
        switch(p.facade){
            case 'beacon':
                for(let y=1.8;y<height-.85;y+=2.6)longPorthole(f,0,y,.61,p);
                cornice(height-.25,p.accent);
                if(main)f.box(0,1.10,.075,1.1,1.8,.082,p.beam);
                break;
            case 'harbor':
                if(main)longShutter(f,0,1.36,1.45,2.55,p);
                pair(u=>longGlazing(f,u,3.4,Math.min(1.7,span*.19),1.7,p,2));
                if(height>6.4)pair(u=>longGlazing(f,u,height-1.47,1.2,1.27,p,2));
                cornice(height-.29,p.roof);
                if(main)emblem(2.85,'anchor');
                break;
            case 'dock': case 'coast_store':
                if(main)pair(u=>longShutter(f,u,1.68,Math.min(3.3,span*.31),3.20,p));
                else pair(u=>longLouvers(f,u,1.95,1.55,1.80,p,true));
                pair(u=>longGlazing(f,u,height*.72,Math.min(2.8,span*.30),1.1,p,3));
                cornice(height-.30,p.accent);
                if(main)emblem(4.15,p.facade==='dock'?'anchor':'fish');
                break;
            case 'kiln':
                if(main)pair(u=>{
                    const w=Math.min(3.0,span*.30);
                    f.disc(u,2.45,.083,w*.61,w*.55,p.trim);
                    f.box(u,1.53,.105,w,2.9,.08,p.trim);
                    f.disc(u,2.45,.143,w*.49,w*.45,p.beam);
                    f.box(u,1.45,.166,w*.8,2.58,.085,p.beam);
                    f.box(u,1.42,.217,w*.08,1.70,.055,p.glow,0,'light');
                    f.box(u,1.42,.251,w*.90,.12,.04,p.accent);
                    f.disc(u+w*.29,1.66,.258,.089,.089,p.trim);
                });
                else pair(u=>longLouvers(f,u,height*.65,1.8,1.7,p));
                cornice(height-.36,p.shade);
                break;
            case 'boiler': case 'foundry': case 'mineshaft':
                if(main)longShutter(f,0,1.70,Math.min(3.9,span*.40),3.24,p,true);
                pair(u=>{
                    const ventWidth=Math.min(2.3,span*.29);
                    longLouvers(f,u,height*.73,ventWidth,1.1,p);
                    if(p.facade==='boiler'){
                        f.rod(u,height*.48,u,height*.71,.105,.074,p.accent);
                        f.ring(u,height*.48,.148,.38,.38,p.trim);
                        f.disc(u,height*.48,.162,.30,.30,p.beam);
                        f.rod(u-.15,height*.48,u+.13,height*.59,.182,.024,p.accent);
                    }
                });
                if(main)emblem(3.88,'bolt');
                cornice(height-.27,p.accent);
                break;
            case 'crystal': case 'mycelium':
                // Mineral pores and mycelial bulbs read as living masonry.
                // Vary sizes and elevations by facade, not a row of windows.
                for(let j=0;j<Math.max(2,Math.floor(span/3.2));j++){
                    const u=-span/2+(j+.5)*span/Math.max(2,Math.floor(span/3.2));
                    const y=height*(j%2?.54:.37);
                    const r=.47+(j%3)*.14;
                    f.disc(u,y,.109,r*1.34,r*1.63,p.beam);
                    f.disc(u,y,.127,r*1.10,r*1.36,p.accent);
                    f.disc(u,y,.143,r*.65,r*.82,p.facade==='crystal'?p.glow:p.shade,p.facade==='crystal'?'light':'solid');
                    for(const s of [-1,1]){
                        f.rod(u,y-r*.57,u+s*r*.55,y-r*1.48,.12,.040,p.trim);
                        f.rod(u+s*r*.55,y-r*1.48,u+s*r*.76,y-r*1.79,.10,.028,p.accent);
                        const q=f.p(u+s*r*.47,y+r*.91,.125);
                        k.part(chip,q,[.14,.24,.12],p.glow,[.18,perimeter(room,side).ry,s*.35],j%2?'light':'solid');
                    }
                }
                break;
            case 'barn': case 'silo': case 'farm':
                if(main)longShutter(f,0,1.70,Math.min(4.0,span*.44),3.25,p);
                else pair(u=>longShutter(f,u,1.22,1.35,2.24,p));
                if(height>5.4){
                    if(p.facade==='barn')longLouvers(f,0,height-1.55,2.35,1.64,p,true);
                    else pair(u=>longGlazing(f,u,height-1.68,1.7,1.2,p,2));
                }
                if(main)emblem(3.85,p.facade==='silo'?'leaf':'sun');
                cornice(height-.3,p.trim);
                break;
            case 'port_control': case 'port_store': case 'workshop':
                if(main)pair(u=>longShutter(f,u,1.68,Math.min(3.55,span*.33),3.20,p,true));
                else pair(u=>longLouvers(f,u,1.96,1.60,2.08,p,true));
                if(p.facade==='port_control')longGlazing(f,0,height-1.35,span*.79,1.28,p,Math.max(3,Math.ceil(span*.48)));
                else pair(u=>longLouvers(f,u,height*.73,Math.min(3.6,span*.32),1.12,p));
                cornice(height-.34,p.accent);
                if(main){
                    emblem(4.16,'cargo');
                    for(let s of [-1,1])for(let j=0;j<4;j++)f.box(s*(span*.40-j*.21),.55,.114,.10,.44,.024,p.accent,-.45);
                }
                break;
            default:{
                const autumn=p.longTheme==='outono',shrine=p.facade.endsWith('shrine');
                if(main&&shrine){
                    longPaper(f,0,1.52,Math.min(3.25,span*.48),2.8,p,autumn);
                    f.disc(0,1.68,.225,.89,.89,p.beam);
                    pictogram(f,0,1.68,.37,.238,autumn?'leaf':'sun',p.trim,p.beam);
                }else pair(u=>longPaper(f,u,1.65,Math.min(1.8,span*.22),2.45,p,autumn));
                const rows=height>7.6?2:1;
                for(let j=0;j<rows;j++){
                    const y=height-1.44-j*2.20;
                    pair(u=>longPaper(f,u,y,Math.min(shrine?2.5:2.2,span*.26),1.38,p,autumn));
                }
                for(let y=3.0;y<height-.85;y+=2.25)cornice(y,p.accent);
                if(main)emblem(height-.55,autumn?'leaf':'flower');
                break;
            }
        }
    }
}

function wallBox(k,room,side,a,b,low,high,tone,deeper=wallThickness) {
    const [x,z]=along(room,side,(a+b)/2),w=b-a,h=high-low;
    if(w<.035||h<.032)return;
    k.box([x,(high+low)/2,z],isHorizontal(side)?[w,h,deeper]:[deeper,h,w],tone);
}
function visibleSegment(k,room,side,segment,p) {
    const {a,b,base=0,h,style}=segment;
    const length=b-a, tall=h-base;
    wallBox(k,room,side,a,b,base,h,p.wall);
    for(const [f,sign] of panelFaces(k,room,side)){
        if(room.long&&room.solid&&sign<0)continue;
        const mid=(a+b)/2*sign;
        if(room.long&&sign===1)longWallSurface(k,f,room,side,p,segment);
        else switch(p.style){
            case 'wood':
                for(let y=base+.30;y<h-.16;y+=.34)
                    f.box(mid,y,.011,length-.03,.026,.033,p.shade);
                if(tall>1.0){
                    for(let j=0;j<=Math.floor(length/1.12);j++){
                        const u=(a+Math.min(length-.09,.08+j*1.12))*sign;
                        f.box(u,base+tall/2,.045,.092,tall-.07,.10,p.beam);
                    }
                    if(length>1.45&&tall>2.75){
                        f.rod(a*sign+.12*sign,base+.46,b*sign-.12*sign,Math.min(h-.42,base+2.7),.055,.071,p.trim);
                    }
                }
                break;
            case 'metal':
                for(let y=base+.44;y<h-.18;y+=1.14)
                    f.box(mid,y,.012,length-.025,.041,.033,p.shade);
                for(let j=0;j<=Math.floor(length/.64);j++){
                    const u=(a+.075+j*.64)*sign;
                    if(Math.abs(u-mid)>length/2-.02)continue;
                    f.box(u,base+tall/2,.042,.075,tall-.06,.09,p.beam);
                    if(tall>1.7){
                        f.disc(u,base+.18,.093,.035,.035,p.trim);
                        f.disc(u,h-.18,.093,.035,.035,p.trim);
                    }
                }
                if(length>1.2&&tall>2.0)f.box(mid,base+1.24,.044,length*.82,.055,.054,p.accent,0,'light');
                if(room.kind==='ship'&&tall>2.0){
                    f.box(mid,base+.52,.058,length-.04,.40,.09,'#526c71');
                    f.box(mid,h-.43,.065,length-.045,.23,.11,'#b2bbac');
                    for(let u=a+.46;u<b-.35;u+=.91){
                        f.disc(u*sign,base+tall*.64,.09,.20,.20,'#465d68');
                        f.ring(u*sign,base+tall*.64,.11,.235,.235,'#b6c2b3');
                        f.disc(u*sign,base+tall*.64,.112,.13,.13,'#81a2ad');
                    }
                }
                break;
            case 'cave':
                // Natural fracture faces rather than rectangular masonry.
                for(let y=base+.25,row=0;y<h-.08;y+=.60,row++){
                    let u=a+.17+(row%2?.10:0);
                    while(u<b-.06){
                        const w=Math.min(k.rand(.34,.64),b-u+.02);
                        if(w<.13)break;
                        const q=f.p((u+w*.35)*sign,Math.min(h-.06,y+k.rand(-.055,.055)),.016);
                        k.part(chip,q,[w*.72,Math.min(.38,tall*.33),.14],k.choose([p.wall,p.wall,p.roof,p.shade,p.trim]),[k.rand(-.4,.4),perimeter(room,side).ry+(sign<0?PI:0),k.rand(-.23,.23)]);
                        u+=w+.025;
                    }
                }
                break;
            case 'stone':
                for(let y=base+.21,row=0;y<h-.075;y+=.53,row++){
                    const rowHeight=Math.min(.48,h-y+.21);
                    let u=a+.035+(row%2?.29:0);
                    while(u<b-.08){
                        const width=Math.min(k.rand(.53,.91),b-u-.035);
                        if(width<.14)break;
                        f.box((u+width/2)*sign,y+.025,.023,width,rowHeight,.052,k.choose([p.wall,p.wall,p.trim,p.shade]));
                        u+=width+.045;
                    }
                }
                break;
            case 'lattice': case 'glass':
                if(tall>.44){
                    f.box(mid,base+tall/2,.02,length-.06,tall-.14,.046,p.shade);
                    const inner=p.style==='glass'?'#a6c3bb':p.wall;
                    for(let j=0;j<Math.floor(length/.48);j++){
                        const u=(a+.26+j*.48)*sign;
                        f.box(u,base+tall/2,.052,.37,tall-.21,.050,inner);
                        f.box(u,base+tall/2,.084,.037,tall-.21,.043,p.beam);
                    }
                    for(let y=base+.45;y<h-.15;y+=.55)f.box(mid,y,.084,length-.10,.052,.050,p.beam);
                }
                break;
            case 'organic':
                for(let u=a+.28;u<b-.1;u+=.56){
                    const o=u*sign,wave=Math.sin(u+room.x);
                    if(room.roof==='cap'){
                        const shell=f.p(o,base+tall*.42,.035);
                        k.ball(shell,[.23,tall*.43,.19],k.choose([p.wall,p.shade,p.trim]),[.035,k.rand(0,TAU),wave*.10]);
                        const root=f.p(o,base+.15,.13);
                        k.part(chip,root,[.26,.23,.24],p.shade,[0,k.rand(0,TAU),0]);
                    }
                    f.rod(o,base+.08,o+wave*.09,base+tall*.58,.085,.055,p.accent);
                    if(tall>1.0){
                        f.disc(o+wave*.09,base+tall*.59,.14,.073,.094,p.glow,'light');
                        f.rod(o+wave*.09,base+tall*.58,o-wave*.08,h-.08,.08,.045,p.trim);
                    }
                }
                break;
            default: // Stucco and adobe, with a base of pressed clay / stonework.
                for(let row=0;row<2;row++){
                    if(tall<.35+row*.13)continue;
                    for(let i=0;i<Math.floor(length/.48);i++){
                        const u=a+.22+i*.48+(row%2)*.08;
                        if(u+ .15>=b)continue;
                        f.box(u*sign,base+.15+row*.16,.024,.38,.117,.048,k.choose([p.shade,p.trim,p.wall]));
                    }
                }
                if(tall>2.0&&length>1.1){
                    f.box(mid,h-.27,.019,length-.045,.13,.035,p.trim);
                    for(let u=a+.2;u<b-.12;u+=.55)f.tri(u*sign,h-.42,.040,.19,.14,p.accent,PI);
                }
                break;
        }
        // Crisp skirting and cap trim establish thickness in the doorway view.
        f.box(mid,base+Math.min(.085,tall*.2),.05,length,.13,.09,p.beam);
        if(style==='sill')f.box(mid,h-.035,.10,length+.06,.11,.22,p.trim);
        if(style==='full'&&tall>.6)f.box(mid,h-.09,.05,length,.14,.10,p.trim);
    }
}

function openingTrim(k,room,side,opening,p) {
    const {a,b,bottom,top,kind}=opening;
    const width=b-a,height=top-bottom,mid=(a+b)/2;
    const broad=p.style==='adobe'||p.style==='stone'||p.style==='lattice'||p.style==='organic';
    for(const [f,sign] of panelFaces(k,room,side)){
        // Trim lies on the solid part of the jambs. The aperture does not lose
        // its intended navigation width to decorative meshes.
        for(const u of jambOffsets(opening)){
            f.box(u*sign,bottom+height/2,jamb.depth,jamb.w,height,jamb.d,p.beam);
            f.box(u*sign,bottom+.13,.14,.24,.24,.21,p.trim);
            if(kind==='door')f.box(u*sign,top-.12,.135,.25,.34,.19,p.trim);
        }
        f.box(mid*sign,top+.055,.082,width+.23,.16,.15,p.trim);
        if(kind==='window'){
            f.box(mid*sign,bottom-.03,.11,width+.24,.12,.25,p.trim);
            if(broad){
                // A carved arch over a rectangular opening, with the stone
                // relief entirely above the firing window.
                const pp=f.p(mid*sign,top+.19,.155);
                k.part(arch,pp,[width*.38,.26,.34],p.accent,[0,perimeter(room,side).ry+(sign<0?PI:0),0]);
            }
            if(['wood','lattice','glass'].includes(p.style)){
                for(const end of [a,b]){
                    const offset=end===a?-.26:.26;
                    f.box((end+offset)*sign,bottom+height*.54,.11,.25,height*.90,.075,p.accent);
                    for(let j=1;j<=4;j++)f.box((end+offset)*sign,bottom+height*j/5,.16,.21,.033,.048,p.beam);
                }
            }
        }else{
            // Color and relief at head height mark entrances without signs
            // that obscure the passage or require reading.
            if(room.height-top>.35){
                f.box(mid*sign,top+(room.height-top)*.53,.13,Math.min(width*.66,1.8),.26,.12,p.beam);
                f.box(mid*sign,top+.12,.2,Math.min(width*.69,2.0),.05,.055,p.accent,p.style==='metal'?0:0,p.style==='metal'?'light':'solid');
            }
            if(p.style==='metal'){
                for(const u of jambOffsets(opening))f.box(u*sign,1.95,.166,.061,3.55,.052,p.glow,0,'light');
            }
        }
    }
    if(kind==='door'){
        const edge=perimeter(room,side),[x,z]=along(room,side,mid,.39);
        const f=face(k,x,z,edge.ry);
        pictogram(f,0,room.height+.18,.27,.05,p.sign,p.trim,p.beam);
        if(broad&&p.style!=='organic'){
            // A shallow, striped entrance canopy attached above the doorway.
            const bands=Math.max(5,Math.ceil(width/.40));
            for(let i=0;i<bands;i++){
                const u=mid-width/2+(i+.5)*width/bands;
                const q=along(room,side,u,.52);
                k.box([q[0],top+.34,q[1]],isHorizontal(side)?[width/bands+.015,.09,.64]:[.64,.09,width/bands+.015],i%2?p.accent:p.trim);
                const f2=face(k,...along(room,side,0,.86),edge.ry);
                f2.tri(u,top+.27,.025,width/bands+.02,.16,i%2?p.accent:p.trim,PI);
            }
        }
    }
}

function drawWalls(k,room,p){
    for(const side of edges){
        const plan=room.sides[side];
        if(!plan)continue;
        for(const seg of plan.walls)visibleSegment(k,room,side,seg,p);
        for(const seg of plan.ceilings)visibleSegment(k,room,side,seg,p);
        for(const opening of plan.openings)openingTrim(k,room,side,opening,p);
    }
    // Four corner piers make the rooms read as coherent buildings rather than
    // independent cover walls. The visual caps stay on the actual wall boxes.
    for(const sx of [-1,1])for(const sz of [-1,1]){
        const x=room.x+sx*room.w/2,z=room.z+sz*room.d/2;
        const occupied=Object.values(room.sides).some(side=>side.walls.some(w=>nearPoint(w.o,[x,z],.05)&&w.h>room.height-.1));
        if(!occupied)continue;
        k.box([x,room.height*.53,z],[.48,room.height*.94,.48],p.beam);
        k.box([x,.18,z],[.56,.36,.56],p.trim);
        k.box([x,room.height-.17,z],[.56,.23,.56],p.trim);
    }
}

function floor(k,r,p) {
    k.box([r.x,.038,r.z],[r.w-.18,.17,r.d-.18],p.floor[0],[0,0,0],'ground');
    const tile=p.style==='stone'||p.style==='cave'||p.style==='adobe'||p.style==='lattice';
    if(tile){
        const step=p.style==='stone'?1.05:p.style==='adobe'?.90:.92;
        for(let z=-r.d/2+.52,row=0;z<r.d/2-.44;z+=step,row++){
            for(let x=-r.w/2+.48+(row%2?step*.38:0);x<r.w/2-.41;x+=step){
                k.ground(r.x+x,r.z+z,.83*step,.88*step,k.choose(p.floor),k.rand(-.015,.015),.134);
            }
        }
        if(p.style==='adobe'||p.style==='lattice'){
            for(const x of [-1,1])for(let z=-r.d/2+.6;z<r.d/2-.55;z+=.70){
                k.ground(r.x+x*(r.w/2-.38),r.z+z,.20,.48,p.accent,0,.143);
                k.ground(r.x+x*(r.w/2-.66),r.z+z,.07,.55,p.trim,0,.143);
            }
        }
    }else if(p.style==='organic'){
        for(let z=-r.d/2+.55;z<r.d/2-.5;z+=.78){
            for(let x=-r.w/2+.56;x<r.w/2-.5;x+=.89){
                const tone=k.choose(p.floor);
                if(k.rand()>.21)k.disc(r.x+x+k.rand(-.13,.13),r.z+z+k.rand(-.12,.12),.39,.31,tone,.135);
                if(k.rand()<.18)k.disc(r.x+x,r.z+z,.055,.095,p.glow,.141,'light');
            }
        }
        for(const side of [-1,1])for(let z=-r.d/2+.7;z<r.d/2-.6;z+=.65)
            k.disc(r.x+side*(r.w*.33+(Math.sin(z)*.14)),r.z+z,.075,.17,p.accent,.142,'light');
    }else if(p.style==='wood'){
        for(let z=-r.d/2+.22;z<r.d/2-.14;z+=.42){
            k.ground(r.x,r.z+z,r.w-.35,.37,k.choose(p.floor),0,.133);
            const seam=k.rand(-r.w*.32,r.w*.32);
            k.ground(r.x+seam,r.z+z,.017,.37,p.shade,0,.141);
        }
    }else{
        for(let z=-r.d/2+.64;z<r.d/2-.58;z+=1.30){
            for(let x=-r.w/2+.70;x<r.w/2-.63;x+=1.42){
                k.ground(r.x+x,r.z+z,1.37,1.25,k.choose(p.floor),0,.133);
            }
        }
        for(const sx of [-1,1])for(let z=-r.d/2+.50;z<r.d/2-.45;z+=.72){
            k.ground(r.x+sx*(r.w/2-.44),r.z+z,.15,.50,p.accent,0,.142);
        }
    }
    // Thresholds are broad floor-level stones/strips. They visibly indicate
    // each doorway yet leave the ground collision continuous.
    for(const e of r.entries){
        if(Math.abs(e[1]-r.z)>r.d/2-.14)k.ground(e[0],e[1],2.85,.74,p.trim,0,.146);
        else k.ground(e[0],e[1],.74,2.85,p.trim,0,.146);
    }
}

function roofAxis(r){
    const swap=r.w>r.d,angle=swap?PI/2:0;
    return {
        span:Math.min(r.w,r.d),length:Math.max(r.w,r.d),
        point:(u,y,v)=>swap?[r.x+v,y,r.z-u]:[r.x+u,y,r.z+v],
        rotation:slope=>new T.Quaternion().setFromEuler(new T.Euler(0,angle,slope,'YXZ')),
        angle
    };
}

function roofingBeam(k,axis,u1,u2,y1,y2,v,depth,tone,width=.13){
    const u=(u1+u2)/2,y=(y1+y2)/2,slant=Math.hypot(u2-u1,y2-y1);
    const angle=Math.atan2(y2-y1,u2-u1);
    k.part(box,axis.point(u,y,v),[slant+.055,width,depth],tone,axis.rotation(angle));
}

function roofVault(k,r,p){
    const axis=roofAxis(r),span=axis.span+.65,depth=axis.length+.65,half=span/2;
    const n=12,canvas=r.roof==='bazaar',cave=r.roof==='cavern',boat=r.roof==='boat_shed';
    for(let i=0;i<n;i++){
        const u1=-half+i*span/n,u2=u1+span/n;
        const y1=vaultY(r,u1,half),y2=vaultY(r,u2,half);
        const tone=canvas?k.choose(['#ba7455','#debf8a','#6b9a98','#d2a15c']):cave?p.roof:boat?p.roof:p.shade;
        roofingBeam(k,axis,u1,u2,y1,y2,0,depth,tone,cave?.31:.20);
        roofingBeam(k,axis,u1,u2,y1-.10,y2-.10,0,depth,canvas?k.choose(['#dfcdb0','#b87961','#79a4a1','#e3aa65']):p.wall,.055);
        // Ribs follow the barrel vault in the actual interior, creating a
        // recognizable tunnel or station above the player.
        for(let v=-depth/2+.15;v<depth/2;v+=canvas?1.35:1.55){
            roofingBeam(k,axis,u1,u2,y1-.16,y2-.16,v,cave?.38:.19,p.beam,cave?.23:.12);
        }
        if(!cave){
            const yy=(y1+y2)/2+.15;
            k.part(box,axis.point((u1+u2)/2,yy,0),[.045,.075,depth+.085],p.trim,axis.rotation(Math.atan2(y2-y1,u2-u1)));
        }
    }
    for(const side of [-1,1]){
        k.part(box,axis.point(side*(half+.04),r.height-.02,0),[.20,.27,depth+.15],p.beam,axis.rotation(0));
        for(let v=-depth/2+.35;v<depth/2-.2;v+=.72){
            if(canvas){
                const q=axis.point(side*half,r.height-.16,v);
                k.part(box,q,[.23,.28,.68],k.choose(['#b75e4a','#ecc887','#6f9d99','#d9a36c']),axis.rotation(0));
            }else if(cave){
                const q=axis.point(side*(half-.3),r.height+.25,v);
                k.part(rock,q,[.67,.75,k.rand(.55,.88)],k.choose([p.roof,p.shade,p.wall]),[.2,k.rand(0,TAU),.2]);
            }
        }
    }
    if(cave){
        // Large faceted rock masses form the actual mine/cave profile,
        // with hanging crystals and occasional colorful mineral seams.
        for(let v=-depth/2+.55;v<depth/2;v+=2.0){
            for(const side of [-1,1]){
                const u=side*k.rand(half*.15,half*.78),yy=vaultY(r,u,half);
                k.part(rock,axis.point(u,yy+.48,v),[k.rand(.75,1.55),k.rand(.55,1.1),k.rand(.78,1.35)],k.choose([p.roof,p.wall,p.shade]),[.16,k.rand(0,TAU),.14]);
            }
            const u=k.rand(-half*.75,half*.75),yy=vaultY(r,u,half)-.30;
            k.part(cone,axis.point(u,yy-.22,v),[.19,.45,.19],p.trim,[PI,k.rand(0,TAU),0]);
            k.ball(axis.point(u,yy-.46,v),[.068,.13,.068],p.glow,[0,0,0],'light');
        }
    }else if(r.roof==='metro'){
        for(let v=-depth/2+2;v<depth/2;v+=4.0){
            k.part(box,axis.point(0,r.height+vaultRise(r)+.32,v),[span*.36,.25,1.6],p.beam,axis.rotation(0));
            k.part(box,axis.point(0,r.height+vaultRise(r)+.48,v),[span*.31,.09,1.35],p.accent,axis.rotation(0),'light');
        }
    }
    // Cable supports keep the fixture itself attached to a curved ceiling.
    k.part(box,axis.point(0,r.height-.10,0),[.16,.22,depth],p.beam,axis.rotation(0));
}

function roofCap(k,r,p){
    const rx=r.w*.57,rz=r.d*.58,y=r.height;
    const canopy=new T.SphereGeometry(1,36,14,0,TAU,0,PI/2);
    k.part(canopy,[r.x,y+.14,r.z],[rx,2.15,rz],p.roof);
    k.part(canopy,[r.x,y-.025,r.z],[rx*.976,1.72,rz*.976],p.wall);
    const rim=new T.TorusGeometry(1,.025,7,42);
    k.part(rim,[r.x,y+.08,r.z],[rx,rz,1],p.trim,[-PI/2,0,0]);
    for(let i=0;i<30;i++){
        const a=i*TAU/30,rad=k.rand(.40,.90),u=Math.cos(a)*rx*rad,v=Math.sin(a)*rz*rad;
        const top=y+.14+2.15*Math.sqrt(1-rad*rad);
        k.ball([r.x+u,top+.03,r.z+v],[.25,.09,.27],i%2?p.glow:p.trim,[0,0,0],i%3===0?'light':'solid');
    }
    for(let i=0;i<18;i++){
        const a=i*TAU/18,u=Math.cos(a)*rx*.92,v=Math.sin(a)*rz*.92;
        const root=[r.x+u,y+.20,r.z+v];
        k.rod([r.x,y+1.59,r.z],root,.055,p.trim);
        k.ball([root[0],root[1]-.09,root[2]],[.12,.10,.13],p.glow,[0,0,0],'light');
    }
}

function roofRuin(k,r,p){
    const y=r.height,w=r.w,d=r.d;
    k.box([r.x-w*.08,y+.18,r.z],[w*.78,.36,d+.25],p.roof);
    k.box([r.x+w*.40,y+.15,r.z-d*.32],[w*.20,.30,d*.36],p.roof);
    for(let z=-d/2+.4;z<d/2;z+=.95){
        for(let x=-w*.46;x<w*.30;x+=1.15)k.box([r.x+x,y+.39,r.z+z],[1.04,.19,.86],k.choose([p.wall,p.roof,p.shade]),[0,k.rand(-.032,.032),0]);
    }
    for(let z=-d/2+.4;z<d/2;z+=1.6){
        const x=r.x+w*.30;
        k.part(rock,[x,y+.43,r.z+z],[.40,.30,.52],p.trim,[.2,k.rand(0,TAU),.15]);
        if(k.rand()<.7){
            k.ball([x,y+.55,r.z+z],[.40,.18,.38],'#72965f');
            for(let j=0;j<3;j++)k.ball([x+.17*j,y+.47,r.z+z+.16*j],[.15,.12,.18],'#8aa568');
        }
    }
    for(let z=-d/2+.6;z<d/2-.4;z+=2.5)k.box([r.x-w*.08,y-.19,r.z+z],[w*.78,.27,.32],p.beam);
}

function roofPitch(k,r,p){
    const axis=roofAxis(r),wide=axis.span+.93,deep=axis.length+.88,half=wide/2;
    const y=r.height+.23,snow=r.roof==='snow'||r.roof==='station',glass=r.roof==='glass',barn=r.roof==='gambrel';
    const pitch=snow?2.35:barn?2.75:1.65;
    const profile=barn?[[-half,y],[-half*.66,y+pitch*.64],[0,y+pitch],[half*.66,y+pitch*.64],[half,y]]:
        [[-half,y],[0,y+pitch],[half,y]];
    for(let i=0;i<profile.length-1;i++){
        const [u1,y1]=profile[i],[u2,y2]=profile[i+1];
        roofingBeam(k,axis,u1,u2,y1,y2,0,deep,p.roof,.17);
        for(let v=-deep/2+.16;v<deep/2;v+=glass?.92:.5){
            roofingBeam(k,axis,u1,u2,y1+.11,y2+.11,v,glass?.075:.08,snow?'#e3f1f4':glass?p.beam:k.choose([p.roof,p.beam]),.066);
        }
        for(const end of [-1,1]){
            roofingBeam(k,axis,u1,u2,y1,y2,end*(deep/2+.035),.16,p.trim,.14);
        }
        for(const t of [.24,.53,.82]){
            const u=u1+(u2-u1)*t,yy=y1+(y2-y1)*t;
            if(glass||barn)k.part(box,axis.point(u,yy+.105,0),[.085,.095,deep+.05],p.trim,axis.rotation(Math.atan2(y2-y1,u2-u1)));
        }
    }
    // Closed gable end panels under the roof, plus a snow station clock
    // and attic vents. The profile itself is intentionally decorative
    // above the simulation's horizontal structural ceiling.
    for(const end of [-1,1]){
        if(!barn){
            const q=axis.point(0,y,0);
            // A gable wedge already includes both sloping sides; its thin
            // depth sits entirely at the façade.
            k.part(gable,axis.point(0,y,end*(deep/2-.045)),[wide,pitch,.09],p.wall,[0,axis.angle,0]);
        }else{
            const fill=new T.BufferGeometry();
            const coords=[];
            for(let i=0;i<profile.length-1;i++){
                const [u1,y1]=profile[i],[u2,y2]=profile[i+1];
                if(y2-y>.001)coords.push(u1,0,0,u2,0,0,u2,y2-y,0);
                if(y1-y>.001)coords.push(u1,0,0,u2,y2-y,0,u1,y1-y,0);
            }
            fill.setAttribute('position',new T.Float32BufferAttribute(coords,3));fill.computeVertexNormals();
            k.part(fill,axis.point(0,y,end*(deep/2-.055)),[1,1,1],p.wall,[0,axis.angle,end===1?0:0]);
        }
        if(r.roof==='station'){
            const q=axis.point(0,y+pitch*.48,end*(deep/2+.12)),ry=axis.angle+(end<0?PI:0);
            pictogram(face(k,q[0],q[2],ry),0,q[1],.46,.03,'mountain',p.trim,p.beam);
        }
        if(barn){
            const q=axis.point(0,y+pitch*.48,end*(deep/2+.10)),f=face(k,q[0],q[2],axis.angle+(end<0?PI:0));
            f.box(0,q[1],.03,1.03,.74,.08,p.trim);
            f.box(0,q[1],.08,.76,.47,.05,p.beam);
            for(let i=-2;i<=2;i++)f.box(i*.13,q[1],.12,.034,.48,.043,p.wall);
        }
    }
    k.part(box,axis.point(0,y+pitch+.09,0),[.23,.18,deep+.14],p.beam,axis.rotation(0));
    for(const side of [-1,1])k.part(box,axis.point(side*half,y-.05,0),[.19,.22,deep+.12],p.beam,axis.rotation(0));
}

function pagodaRoof(k,r,p){
    const y=r.height,w=r.w,d=r.d,grand=r.roof==='pagoda_grand',walk=r.roof==='pagoda_walk';
    const tiers=grand?3:walk?2:2;
    for(let j=0;j<tiers;j++){
        const t=Math.pow(grand?.57:.68,j),yy=y+.54+j*1.45;
        const wide=(w+1.25)*t,deep=(d+1.25)*t;
        k.part(hip,[r.x,yy,r.z],[wide,1.12,deep],p.roof);
        k.box([r.x,yy-.50,r.z],[wide+.32,.18,deep+.32],p.beam);
        k.box([r.x,yy-.40,r.z],[wide+.38,.10,deep+.38],p.accent);
        // Layered ribs and dramatically upturned corner eaves.
        for(const sx of [-1,1])for(const sz of [-1,1]){
            const a=[r.x+sx*wide*.45,yy-.37,r.z+sz*deep*.45];
            const b=[r.x+sx*(wide*.53+.10),yy-.13,r.z+sz*(deep*.53+.10)];
            const c=[r.x+sx*(wide*.57+.15),yy+.13,r.z+sz*(deep*.57+.15)];
            k.rod(a,b,.092,p.trim);k.rod(b,c,.070,p.accent);
            k.ball(c,[.115,.10,.115],p.accent);
        }
        for(let x=-wide*.42;x<wide*.43;x+=.7){
            for(const s of [-1,1])k.rod([r.x+x*.55,yy+.48,r.z+s*deep*.26],[r.x+x,yy-.40,r.z+s*deep*.50],.035,p.trim);
        }
        if(j<tiers-1){
            k.box([r.x,yy+.91,r.z],[wide*.49,.74,deep*.49],p.wall);
            for(const a of [-1,1]){
                k.box([r.x+a*wide*.245,yy+.93,r.z],[.06,.64,deep*.50],p.beam);
                k.box([r.x,yy+.93,r.z+a*deep*.245],[wide*.50,.64,.06],p.beam);
            }
        }
    }
    if(grand){
        const top=y+.54+(tiers-1)*1.45+.64;
        k.part(cylinder,[r.x,top+.27,r.z],[.26,.55,.26],p.accent);
        k.part(cone,[r.x,top+.79,r.z],[.17,.66,.17],p.trim);
        k.ball([r.x,top+1.16,r.z],[.10,.10,.10],p.accent);
    }
}

function shipRoof(k,r,p){
    const y=r.height,w=r.w,d=r.d;
    k.box([r.x,y+.20,r.z],[w+.46,.35,d+.60],'#8e9386');
    for(let x=-w/2+.18;x<w/2;x+=.54)k.box([r.x+x,y+.395,r.z],[.035,.025,d+.38],'#6e796f');
    // Long ship hull, bow tapered outside the arena, and lifeboat rails.
    const bow=r.x-w/2;
    const hull=new T.BufferGeometry();
    const verts=[
        bow-5.7,.35,r.z, bow,.35,r.z-d*.50, bow, y+.15,r.z-d*.57,
        bow-5.7,.35,r.z, bow,y+.15,r.z-d*.57,bow-5.15,y+.25,r.z,
        bow-5.7,.35,r.z,bow,y+.15,r.z+d*.57,bow,.35,r.z+d*.50,
        bow-5.7,.35,r.z,bow-5.15,y+.25,r.z,bow,y+.15,r.z+d*.57,
        bow-5.15,y+.25,r.z,bow,y+.15,r.z-d*.57,bow,y+.15,r.z+d*.57,
    ];
    hull.setAttribute('position',new T.Float32BufferAttribute(verts,3));hull.computeVertexNormals();
    k.part(hull,[0,0,0],[1,1,1],'#657a7c');
    for(const side of [-1,1]){
        k.box([r.x,y-.06,r.z+side*(d/2+.13)],[w+.25,.23,.19],'#b9c6b4');
        for(let x=-w/2+.25;x<w/2;x+=.74){
            k.rod([r.x+x,y+.35,r.z+side*d*.51],[r.x+x,y+.98,r.z+side*d*.51],.035,'#b8c1b1');
        }
        for(const h of [.61,.97])k.rod([r.x-w/2,y+h,r.z+side*d*.51],[r.x+w/2,y+h,r.z+side*d*.51],.050,'#bbc9bc');
    }
    const bx=r.x-w*.25,bz=r.z;
    k.box([bx,y+1.12,bz],[3.7,1.48,d*.70],'#c1c5b8');
    k.box([bx,y+1.95,bz],[4.15,.20,d*.77],'#9ca7a0');
    for(const a of [-1,1])for(let j=-2;j<=2;j++){
        k.box([bx+1.87*a,y+1.29,bz+j*d*.115],[.06,.53,.75],'#4f7886');
        k.box([bx+1.91*a,y+1.29,bz+j*d*.115],[.04,.035,.69],'#d5d7bf');
    }
    for(const a of [-1,1])k.part(cylinder,[bx+a*.66,y+2.48,bz],[.43,1.05,.43],'#64777a');
    k.rod([bx,y+1.98,bz],[bx,y+4.25,bz],.055,'#b4b9a6');
    k.rod([bx,y+3.55,bz-1.9],[bx,y+3.55,bz+1.9],.042,'#a2b3a8');
    for(const a of [-1,1])k.ball([bx,y+3.55,bz+a*1.92],[.10,.10,.10],a<0?'#ed9d62':'#89ded3',[0,0,0],'light');
}

function longStack(k,x,z,y,r,h,p){
    const taper=new T.CylinderGeometry(.78,1,1,14);
    k.part(cylinder,[x,y+.14,z],[r*1.19,.28,r*1.19],p.beam);
    k.part(taper,[x,y+.24+h*.5,z],[r,h,r],p.shade);
    for(const v of [.22,.61]){
        const radius=r*(1-.22*v)+.032;
        k.part(cylinder,[x,y+.24+h*v,z],[radius,.14,radius],p.beam);
    }
    k.part(cylinder,[x,y+h+.24,z],[r*.87,.21,r*.87],p.trim);
    k.disc(x,z,r*.68,r*.68,'#383638',y+h+.35,'solid');
}

function longTowerRoof(k,r,p){
    const {x,z,w,d,height:y}=r;
    // The deck remains the actual roof slab. Only inaccessible equipment
    // and recognizable district silhouettes rise above the walkable floor.
    k.box([x,y+.12,z],[w+.38,.24,d+.38],p.beam);
    k.box([x,y+.29,z],[w+.76,.13,d+.76],p.roof);
    if(p.longTheme==='farol'){
        const r0=Math.min(w,d)*.23;
        k.part(cylinder,[x,y+.94,z],[r0,1.36,r0],p.wall);
        k.part(cylinder,[x,y+1.19,z],[r0+.025,.28,r0+.025],p.accent);
        k.part(cylinder,[x,y+1.66,z],[r0*1.20,.21,r0*1.20],p.trim);
        // Glazed lantern room, its central light band and the gallery rail.
        const glass=r0*.74;
        k.part(cylinder,[x,y+2.35,z],[glass,1.22,glass],'#527f92');
        k.part(cylinder,[x,y+2.44,z],[glass+.025,.40,glass+.025],'#f9e6a6',[0,0,0],'light');
        for(let i=0;i<12;i++){
            const a=i*TAU/12,u=Math.cos(a),v=Math.sin(a);
            k.rod([x+u*glass,y+1.78,z+v*glass],[x+u*glass,y+2.99,z+v*glass],.043,p.beam);
            const b=(i+1)*TAU/12,rr=r0*1.14;
            k.rod([x+u*rr,y+1.76,z+v*rr],[x+u*rr,y+2.24,z+v*rr],.026,p.beam);
            k.rod([x+u*rr,y+2.24,z+v*rr],[x+Math.cos(b)*rr,y+2.24,z+Math.sin(b)*rr],.032,p.beam);
        }
        k.part(cylinder,[x,y+3.00,z],[r0*.92,.20,r0*.92],p.trim);
        k.part(cone,[x,y+3.68,z],[r0*.96,1.22,r0*.96],p.roof);
        k.rod([x,y+4.28,z],[x,y+4.79,z],.041,p.beam);
        k.ball([x,y+4.82,z],[.085,.105,.085],p.accent);
        return;
    }
    if(p.longTheme==='vulcao'){
        if(r.name.includes('Refrigeração')){
            // Flared cooling-tower shell, with a visible open throat.
            const radius=Math.min(w,d)*.23;
            const profile=[[1.06,0],[.99,.55],[.79,1.3],[.73,2.1],[.83,3.0],[.96,3.8],[.99,4.05],[.88,4.05],[.86,3.8]].map(([rr,yy])=>new T.Vector2(radius*rr,yy));
            k.part(new T.LatheGeometry(profile,24),[x,y+.36,z],[1,1,1],p.shade);
            k.part(cylinder,[x,y+.46,z],[radius*1.12,.20,radius*1.12],p.beam);
            k.part(cylinder,[x,y+4.44,z],[radius*1.015,.12,radius*1.015],p.trim);
            k.disc(x,z,radius*.88,radius*.88,'#424044',y+4.378,'solid');
            for(let i=0;i<12;i++){
                const a=i*TAU/12,u=Math.cos(a),v=Math.sin(a),q=radius*.93;
                k.rod([x+u*q,y+.59,z+v*q],[x+u*radius*.76,y+2.15,z+v*radius*.76],.075,p.beam);
                k.rod([x+u*radius*.76,y+2.15,z+v*radius*.76],[x+u*q,y+4.34,z+v*q],.06,p.beam);
            }
        }else if(r.name.includes('Chaminés')){
            longStack(k,x-w*.21,z-d*.10,y+.36,1.10,5.3,p);
            longStack(k,x+w*.22,z+d*.05,y+.36,1.24,4.6,p);
            k.box([x,y+.86,z+d*.21],[w*.48,1.0,2.15],p.beam);
            k.box([x,y+1.40,z+d*.21],[w*.51,.18,2.28],p.trim);
        }else{
            longStack(k,x-w*.22,z,y+.36,.65,2.5,p);
            longStack(k,x+w*.24,z+d*.14,y+.36,.48,1.75,p);
            k.box([x,y+.86,z-d*.16],[w*.36,1.0,2.05],p.beam);
            k.box([x,y+1.42,z-d*.16],[w*.40,.14,2.18],p.trim);
        }
        return;
    }
    // A harbour traffic-control wheelhouse: a continuous horizontal band
    // of windows beneath a broad cabin canopy, rather than an office tower.
    const tw=w*.66,td=d*.59,cabin=y+.40;
    k.box([x,cabin+.48,z],[tw,.96,td],p.shade);
    k.box([x,cabin+1.31,z],[tw,1.0,td],p.beam);
    for(const [fx,fz,ry,span] of [[x,z+td/2,0,tw],[x,z-td/2,PI,tw],[x+tw/2,z,PI/2,td],[x-tw/2,z,-PI/2,td]]){
        const f=face(k,fx,fz,ry);
        const count=Math.max(3,Math.round(span/1.25));
        for(let i=0;i<count;i++){
            const u=-span/2+(i+.5)*span/count;
            f.box(u,cabin+1.33,.036,span/count-.12,.76,.055,i%2?'#5e8796':'#456e80');
            f.box(u,cabin+1.57,.068,span/count-.25,.045,.025,'#a4c6ce');
        }
    }
    k.box([x,cabin+1.96,z],[tw+.62,.22,td+.62],p.trim);
    k.box([x,cabin+2.10,z],[tw+.45,.11,td+.45],p.roof);
    const tip=[x,cabin+3.32,z];
    k.rod([x,cabin+2.16,z],tip,.054,p.beam);
    k.rod([x-tw*.25,cabin+3.08,z],[x+tw*.25,cabin+3.08,z],.038,p.trim);
    k.box([x,cabin+3.04,z],[tw*.36,.16,.09],p.accent);
    k.ball(tip,[.08,.10,.08],p.glow,[0,0,0],'light');
}

function longForgeStacks(k,r,p){
    const {x,z,w,d,height:y}=r;
    if(p.facade==='kiln'){
        longStack(k,x-w*.19,z-d*.19,y+.46,1.05,3.55,p);
        k.part(cylinder,[x+w*.23,y+.90,z-d*.16],[.85,.80,.85],p.beam);
        k.part(cylinder,[x+w*.23,y+1.33,z-d*.16],[.96,.12,.96],p.trim);
    }else if(p.facade==='boiler'){
        for(const a of [-1,1]){
            longStack(k,x+a*w*.21,z-d*.15,y+.46,.73,2.2+(a>0?.68:0),p);
            k.part(cylinder,[x+a*w*.22,y+1.17,z+d*.20],[.80,1.4,.80],p.shade);
            k.part(cylinder,[x+a*w*.22,y+1.91,z+d*.20],[.87,.12,.87],p.trim);
        }
    }else{
        longStack(k,x-w*.23,z-d*.18,y+.46,.66,3.1,p);
        longStack(k,x+w*.22,z-d*.15,y+.46,.50,2.45,p);
    }
}

function longRoofAccent(k,r,p){
    const {x,z,w,d,height:y}=r;
    if(r.roof==='cap'){
        // Patches of larger scales and bioluminescent growth near the
        // crown break up the uniformly domed mushroom silhouette.
        const rx=w*.57,rz=d*.58;
        for(let i=0;i<9;i++){
            const a=i*TAU/9,dist=.36+.19*(i%2);
            const xx=x+Math.cos(a)*rx*dist,zz=z+Math.sin(a)*rz*dist;
            const top=y+.14+2.15*Math.sqrt(1-dist*dist);
            if(i%3===0){
                k.ball([xx,top+.12,zz],[.43,.20,.38],p.trim,[0,0,.12]);
                k.ball([xx,top+.30,zz],[.18,.10,.16],p.glow,[0,0,0],'light');
            }else k.part(chip,[xx,top+.04,zz],[.42,.17,.35],p.accent,[.12,a,.18]);
        }
    }else if(r.roof==='cavern'&&p.longTheme==='fungos'){
        const axis=roofAxis(r);
        for(let i=-1;i<=1;i++){
            const v=i*axis.length*.25;
            const origin=axis.point(0,y+vaultRise(r)+.43,v);
            for(let j=0;j<3;j++){
                const a=(j-1)*.35,base=[origin[0]+a,origin[1],origin[2]+a*.6];
                k.part(cone,[base[0],base[1]+.42,base[2]],[.24,.96-(j%2)*.25,.24],j===1?p.glow:p.accent,[a,j*.8,-a],j===1?'light':'solid');
            }
        }
    }else if(r.roof==='boat_shed'||r.roof==='arcade_wood'){
        const axis=roofAxis(r),top=y+vaultRise(r);
        for(const end of [-1,1]){
            const q=axis.point(0,top+.16,end*axis.length*.26);
            k.part(box,q,[1.35,.42,.66],p.beam,axis.rotation(0));
            k.part(box,[q[0],q[1]+.27,q[2]],[1.54,.12,.84],p.trim,axis.rotation(0));
        }
    }else if(r.roof==='gambrel'){
        // Small ventilated hayloft cupola at the ridge.
        const axis=roofAxis(r),q=axis.point(0,y+3.24,0);
        k.part(box,q,[.92,.54,1.12],p.beam,axis.rotation(0));
        k.part(box,[q[0],q[1],q[2]],[1.01,.10,1.21],p.trim,axis.rotation(0));
        k.part(hip,[q[0],q[1]+.42,q[2]],[1.37,.40,1.51],p.roof,axis.rotation(0));
    }else if(r.roof==='glass'){
        const axis=roofAxis(r);
        for(const end of [-1,1]){
            const q=axis.point(0,y+2.04,end*axis.length*.27);
            k.part(box,q,[.91,.28,1.45],p.beam,axis.rotation(0));
            k.part(box,[q[0],q[1]+.18,q[2]],[.78,.07,1.28],p.trim,axis.rotation(0));
        }
    }else if(['pagoda','pagoda_walk','pagoda_grand'].includes(r.roof)){
        const grand=r.roof==='pagoda_grand',tiers=grand?3:2;
        const span=(w+1.25)*Math.pow(grand?.57:.68,tiers-1),top=y+.54+(tiers-1)*1.45+.55;
        // Ceramic ridge ends in the water district; warm bronze finials
        // on the monastery roofs at dusk.
        for(const a of [-1,1]){
            const u=x+a*span*.23;
            k.part(cylinder,[u,top+.085,z],[.16,.19,.16],p.trim);
            if(p.longTheme==='outono'){
                k.part(cone,[u,top+.28,z],[.12,.31,.12],p.accent);
                k.ball([u,top+.45,z],[.068,.075,.068],p.accent);
            }else{
                k.ball([u,top+.23,z],[.23,.14,.14],p.accent);
                k.rod([u,top+.17,z],[u+a*.28,top+.41,z],.055,p.trim);
            }
        }
    }
}

// The rotating head shares the fixed mast's centerline on the west silo.
function vaneHub(r){
    return [r.x-r.w*.22,r.height+4.98,r.z];
}

function roof(k,r,p){
    const y=r.height,w=r.w,d=r.d;
    if(r.long&&r.roof==='tower')return longTowerRoof(k,r,p);
    if(archedRoofs.has(r.roof)){
        roofVault(k,r,p);
        if(r.long)longRoofAccent(k,r,p);
        return;
    }
    if(r.roof==='cap'){
        roofCap(k,r,p);
        if(r.long)longRoofAccent(k,r,p);
        return;
    }
    if(r.roof==='ruin')return roofRuin(k,r,p);
    k.box([r.x,y+.12,r.z],[w+.38,.24,d+.38],p.beam);
    k.box([r.x,y-.015,r.z],[w+.27,.04,d+.27],p.shade);
    if(['gable','snow','station','barn','glass','gambrel'].includes(r.roof)){
        roofPitch(k,r,p);
    }else if(['hip','pagoda','pagoda_walk','pagoda_grand'].includes(r.roof)){
        pagodaRoof(k,r,p);
    }else if(r.roof==='ship'){
        shipRoof(k,r,p);
    }else if(['industrial','tower','forge','warehouse'].includes(r.roof)){
        k.box([r.x,y+.30,r.z],[w+.82,.22,d+.82],p.roof);
        for(let x=-w/2+.22;x<w/2;x+=r.long?1.05:.65)k.box([r.x+x,y+.45,r.z],[.08,.09,d+.76],p.beam);
        for(let i=0;i<Math.floor(d/4);i++){
            const z=r.z-d/2+2+i*4;
            k.box([r.x,y+.52,z],[w*.36,.16,1.24],p.trim);
            k.box([r.x,y+.63,z],[w*.32,.08,.98],p.accent);
            for(let j=0;j<5;j++)k.box([r.x-w*.13+j*w*.065,y+.686,z],[.048,.06,.99],p.beam);
        }
        if(r.roof==='tower'){
            const tw=w*.70,td=d*.68,th=r.kind==='substation'?5.8:8.6;
            k.box([r.x,y+th/2+.33,r.z],[tw,th,td],p.shade);
            k.box([r.x,y+th+.45,r.z],[tw+.45,.28,td+.45],p.beam);
            for(const [fx,fz,ry,width] of [[r.x,r.z+td/2,0,tw],[r.x,r.z-td/2,PI,tw],[r.x+tw/2,r.z,PI/2,td],[r.x-tw/2,r.z,-PI/2,td]]){
                const f=face(k,fx,fz,ry);
                for(let h=1.0;h<th-.4;h+=1.04)for(let u=-width*.40;u<width*.40;u+=.84){
                    f.box(u,y+.33+h,.028,.62,.55,.05,p.beam);
                    if(k.rand()>.24)f.box(u,y+.33+h,.066,.45,.35,.045,k.choose([p.glow,p.accent,'#8cc1da','#e7bc91']),0,'light');
                }
                f.box(width*.43,y+.33+th*.49,.075,.14,th*.88,.08,p.accent,0,'light');
            }
            k.rod([r.x,y+th+.58,r.z],[r.x,y+th+2.5,r.z],.058,p.trim);
            k.ball([r.x,y+th+2.58,r.z],[.10,.10,.10],p.glow,[0,0,0],'light');
        }else if(r.roof==='forge'){
            if(r.long)longForgeStacks(k,r,p);
            else for(const a of [-1,1]){
                const x=r.x+a*w*.24,z=r.z-d*.20;
                k.part(cylinder,[x,y+1.5,z],[.58,2.45,.58],p.beam);
                k.part(cylinder,[x,y+2.77,z],[.70,.20,.70],p.trim);
                k.part(cylinder,[x,y+2.90,z],[.42,.10,.42],p.glow,[0,0,0],'light');
            }
        }
    }else{
        k.box([r.x,y+.36,r.z],[w+.65,.34,d+.65],p.roof);
        for(const a of [-1,1]){
            k.box([r.x+a*(w/2+.19),y+.64,r.z],[.31,.29,d+.50],p.wall);
            k.box([r.x,y+.64,r.z+a*(d/2+.19)],[w+.50,.29,.31],p.wall);
            k.box([r.x+a*(w/2+.21),y+.82,r.z],[.34,.10,d+.54],p.trim);
            k.box([r.x,y+.82,r.z+a*(d/2+.21)],[w+.56,.10,.34],p.trim);
        }
        if(r.roof==='arcade'){
            for(let z=-d/2+.35,i=0;z<d/2-.2;z+=.7,i++)
                k.box([r.x,y-.073,r.z+z],[w+.12,.06,.69],i%2?p.accent:p.trim);
        }else if(r.roof==='dome'){
            k.part(cylinder,[r.x,y+1.10,r.z],[w*.30,.78,d*.30],p.trim);
            k.part(new T.SphereGeometry(1,24,12,0,TAU,0,PI/2),[r.x,y+1.48,r.z],[w*.32,1.95,d*.32],p.accent);
            k.part(cylinder,[r.x,y+3.52,r.z],[.14,.27,.14],p.beam);
            k.ball([r.x,y+3.77,r.z],[.15,.15,.15],p.trim);
        }else if(r.roof==='silo'){
            if(r.long){
                const count=w>15?3:2,radius=Math.min(1.78,w/count*.35),water=r.name.includes('Água');
                for(let j=0;j<count;j++){
                    const x=r.x+(j-(count-1)/2)*radius*2.35,z=r.z,h=2.95+.43*(j%2);
                    k.part(cylinder,[x,y+.44+h*.5,z],[radius,h,radius],water?'#8ba9a6':'#c9b491');
                    for(let a=1;a<5;a++)k.part(cylinder,[x,y+.44+h*a/5,z],[radius+.055,.10,radius+.055],p.beam);
                    k.part(cone,[x,y+.44+h+.64,z],[radius+.14,1.28,radius+.14],p.roof);
                    k.box([x,y+.44+h+1.3,z],[.20,.16,.20],p.trim);
                }
                k.rod([r.x-radius*count*.65,y+1.20,r.z+radius*.98],[r.x+radius*count*.65,y+1.20,r.z+radius*.98],.095,p.beam);
            }else for(const a of [-1,1]){
                const x=r.x+a*w*.22,z=r.z;
                k.part(cylinder,[x,y+1.68,z],[1.65,2.72,1.65],'#aaa997');
                for(let j=0;j<5;j++)k.part(cylinder,[x,y+.52+j*.53,z],[1.70,.08,1.70],'#7e847f');
                k.part(cone,[x,y+3.60,z],[1.82,1.20,1.82],'#777e76');
                k.box([x,y+4.20,z],[.18,.16,.18],p.trim);
                if(a===-1){
                    const hub=vaneHub(r);
                    k.part(cylinder,[x,y+4.27,z],[.13,.13,.13],p.beam);
                    k.rod([x,y+4.28,z],hub,.048,p.beam);
                    k.ball(hub,[.094,.094,.094],p.accent);
                }
            }
        }else if(r.roof==='ziggurat'){
            for(let j=0;j<4;j++){
                const t=1-j*.175,yy=y+.64+j*.72;
                k.box([r.x,yy,r.z],[w*t,.75,d*t],j%2?p.wall:p.roof);
                k.box([r.x,yy+.38,r.z],[w*t+.22,.14,d*t+.22],p.trim);
            }
            k.box([r.x,y+3.37,r.z],[w*.31,.68,d*.36],p.beam);
            k.part(cone,[r.x,y+4.03,r.z],[1.18,.88,1.18],p.accent);
        }
    }
    if(r.long)longRoofAccent(k,r,p);
    if(r.solid)return;
    for(let z=-d/2+.9;z<d/2-.75;z+=2.65){
        const center=r.z+z;
        k.box([r.x,y-.14,center],[w+.13,.25,.19],p.beam);
        k.box([r.x,y-.275,center],[w+.02,.05,.25],p.trim);
        for(const a of [-1,1]){
            k.box([r.x+a*w*.43,y-.18,center],[.28,.30,.39],p.beam);
            k.rod([r.x+a*w*.49,y-.62,center],[r.x+a*w*.42,y-.16,center],.065,p.beam);
        }
    }
    for(const a of [-1,1])k.box([r.x+a*(w/2-.16),y-.21,r.z],[.19,.28,d],p.beam);
}

function hangingFixture(k,r,p,x,z,lights,index){
    const y=r.height-.20,tech=p.style==='metal',cave=p.style==='cave'||p.style==='organic';
    const tint=new T.Color(p.glow).multiplyScalar(tech?14:cave?11:12);
    lights.push({position:[x,y-.65,z],color:tint.toArray(),range:tech?10.5:9.0});
    if(archedRoofs.has(r.roof)){
        const cross=r.w>r.d?r.z-z:x-r.x,half=Math.min(r.w,r.d)/2+.325;
        k.rod([x,y+.09,z],[x,vaultY(r,cross,half)-.15,z],.028,p.beam);
    }else if(r.roof==='cap'){
        const radial=((x-r.x)/(r.w*.57))**2+((z-r.z)/(r.d*.58))**2;
        k.rod([x,y+.10,z],[x,r.height+1.64*Math.sqrt(Math.max(0,1-radial)),z],.035,p.beam);
    }
    if(tech){
        k.box([x,y-.07,z],[2.10,.22,.45],p.beam);
        k.box([x,y-.212,z],[1.86,.07,.28],p.glow,[0,0,0],'light');
        for(const a of [-1,1]){
            k.box([x+a*.68,y+.10,z],[.075,.32,.08],p.trim);
            k.box([x+a*.85,y-.20,z],[.09,.07,.36],p.accent);
        }
    }else if(cave){
        k.rod([x,y+.15,z],[x,y-.32,z],.055,p.beam);
        k.ball([x,y-.32,z],[.30,.24,.30],p.accent);
        for(let i=0;i<7;i++){
            const a=i*TAU/7;
            k.ball([x+Math.sin(a)*.23,y-.43,z+Math.cos(a)*.23],[.084,.13,.084],p.glow,[0,0,0],'light');
        }
    }else{
        k.rod([x,y+.12,z],[x,y-.26,z],.026,p.beam);
        k.part(cylinder,[x,y-.31,z],[.20,.10,.20],p.beam);
        k.part(cylinder,[x,y-.49,z],[.175,.30,.175],p.glow,[0,0,0],'light');
        k.part(cylinder,[x,y-.66,z],[.20,.075,.20],p.beam);
        for(let i=0;i<6;i++){
            const a=i*TAU/6,px=x+Math.cos(a)*.185,pz=z+Math.sin(a)*.185;
            k.rod([px,y-.33,pz],[px,y-.64,pz],.016,p.beam);
        }
        k.ball([x,y-.71,z],[.033,.063,.033],p.accent);
    }
}

function fixtures(k,r,p,lights){
    const count=r.d>12?2:1;
    for(let i=0;i<count;i++){
        const z=r.z+(i-(count-1)/2)*r.d*.44;
        const x=r.x+(i%2?.28:-.28);
        hangingFixture(k,r,p,x,z,lights,i);
    }
    // A few wall sconces and artwork at eye height make the long interior
    // walls legible even under the midday shadow. They sit against solid spans.
    for(const side of edges){
        const plan=r.sides[side];if(!plan)continue;
        const segments=plan.walls.filter(s=>s.h>3.5&&s.b-s.a>1.1);
        if(!segments.length)continue;
        const seg=segments[Math.floor(segments.length/2)];
        const f=panelFaces(k,r,side)[1][0];
        const u=-(seg.a+seg.b)/2;
        const y=2.55;
        f.box(u,y,.13,.38,.48,.18,p.beam);
        f.box(u,y,.243,.235,.285,.09,p.glow,0,'light');
        f.box(u,y+.28,.19,.46,.09,.26,p.trim);
        f.box(u,y-.29,.19,.46,.09,.26,p.trim);
        if(seg.b-seg.a>2.0)pictogram(f,u,y-.79,.22,.09,p.sign,p.trim,p.beam);
    }
}

function bodyFaces(k,o){
    return [[face(k,o.x,o.z+o.d/2,0),o.w],[face(k,o.x,o.z-o.d/2,PI),o.w],
        [face(k,o.x+o.w/2,o.z,PI/2),o.d],[face(k,o.x-o.w/2,o.z,-PI/2),o.d]];
}
const baseY=.11;
const pl=(o,u,y,v)=>[o.x+u,baseY+y,o.z+v];
function solidBody(k,o,tone,bottom=0,top=o.h-.11) {
    if(top>bottom)k.box(pl(o,0,(top+bottom)/2,0),[o.w,top-bottom,o.d],tone);
}
function crates(k,o,p,industrial=false){
    const H=o.h-baseY,tall=H>1.8,levels=tall?2:1,unit=H/levels;
    for(let l=0;l<levels;l++){
        const h=unit*(l+.5),offset=l*.013;
        k.box(pl(o,offset,h,0),[o.w-.035,unit-.018,o.d-.018],industrial?'#8a9186':'#ae824f');
        for(const [f,w] of bodyFaces(k,o)){
            for(let i=1;i<Math.ceil(w/.26);i++){
                const u=-w*.5+i*.26;
                if(u<w*.5)f.box(u,baseY+h,.014,.021,unit-.12,.026,industrial?'#66756e':'#765737');
            }
            for(const v of [-1,1]){
                f.box(0,baseY+h+v*(unit/2-.085),.05,w,.13,.08,industrial?'#687876':'#74563e');
                f.box(v*(w/2-.075),baseY+h,.054,.13,unit,.08,industrial?'#aeb6a7':'#d0a56b');
                for(const j of [-1,1])f.disc(v*(w/2-.10),baseY+h+j*(unit*.4),.107,.032,.032,'#514d40');
            }
            f.rod(-w*.37,baseY+h-unit*.33,w*.37,baseY+h+unit*.33,.075,.060,industrial?'#bba76b':'#cc9d64');
        }
    }
    for(let i=1;i<Math.ceil(o.w/.25);i++)k.box(pl(o,-o.w*.5+i*.25,H+.012,0),[.018,.024,o.d*.92],'#76583e');
    if(o.h>1.25){
        const f=bodyFaces(k,o)[0][0];
        pictogram(f,o.w*.23,o.h*.72,.19,.115,industrial?'cargo':p.sign,'#efe1be','#765b47');
    }
}
function cabinet(k,o,p,open=false){
    const H=o.h-baseY;
    solidBody(k,o,p.beam);
    const sides=bodyFaces(k,o),front=sides[0][0];
    front.box(0,baseY+H/2,.037,o.w*.90,H*.87,.075,p.shade);
    if(open){
        const levels=Math.max(2,Math.floor(H/.54));
        for(let j=0;j<levels;j++){
            const y=baseY+.26+(j+.5)*(H-.42)/levels;
            front.box(0,y,.090,o.w*.84,.078,.11,p.trim);
            for(let i=0;i<Math.floor(o.w/.34);i++){
                const x=-o.w*.37+i*.34;
                const tone=k.choose([p.accent,p.trim,p.wall,'#bb8958']);
                if(i%2===0)front.box(x,y+.16,.085,.18,.25,.10,tone);
                else k.part(cylinder,front.p(x,y+.145,.13),[.084,.20,.084],tone);
            }
        }
    }else{
        for(const a of [-1,1]){
            front.box(a*o.w*.23,baseY+H*.52,.10,o.w*.43,H*.74,.08,p.wall);
            front.box(a*o.w*.10,baseY+H*.52,.159,.045,.23,.055,p.trim);
            front.box(a*o.w*.23,baseY+H*.18,.15,o.w*.36,.07,.049,p.accent);
            for(let j=0;j<3;j++)front.box(a*o.w*.23,baseY+H*.72+j*.095,.151,o.w*.31,.035,.04,p.beam);
        }
    }
    k.box(pl(o,0,H-.03,0),[o.w+.045,.10,o.d+.045],p.trim);
    for(const [f,w] of sides.slice(1)){
        f.box(0,baseY+H*.5,.034,w*.84,H*.77,.062,p.wall);
        f.box(0,baseY+H*.64,.073,w*.70,.038,.037,p.beam);
    }
}
function goods(k,o,p,kind,H){
    // Counter goods lie within the obstacle envelope and remain recognizably
    // themed when viewed from the first-person side of the counter.
    const count=Math.max(3,Math.min(7,Math.floor(Math.max(o.w,o.d)/.42)));
    for(let i=0;i<count;i++){
        const along=-.40+.80*(i+.5)/count;
        const x=o.w>=o.d?o.x+along*o.w:o.x+k.rand(-.21,.21)*o.w;
        const z=o.w>=o.d?o.z+k.rand(-.18,.18)*o.d:o.z+along*o.d;
        const y=baseY+H-.22;
        switch(kind){
            case 'market': case 'cistern': case 'teahouse':
                k.part(cylinder,[x,y+.105,z],[.142,.21,.142],k.choose(['#a56f51','#dbb082','#668d91','#8f805f']));
                k.part(cylinder,[x,y+.225,z],[.10,.065,.10],p.trim);
                k.part(torus,[x,y+.26,z],[.11,.11,.11],p.beam,[-PI/2,0,0]);
                if(i%2===0)k.ball([x,y+.29,z],[.064,.05,.064],p.accent);
                break;
            case 'fishmarket':
                k.ball([x,y+.065,z],[.19,.061,.083],k.choose(['#94b2b5','#bfd4cb','#a6ad94']));
                k.part(cone,[x+.17,y+.062,z],[.074,.13,.074],'#779a9f',[0,0,-PI/2]);
                k.ball([x-.13,y+.076,z+.068],[.018,.018,.018],'#4f5e62');
                break;
            case 'bakery':
                k.ball([x,y+.09,z],[.13,.10,.21],k.choose(['#d5a45e','#e5bd77','#cc8f51']));
                for(let j=0;j<3;j++)k.box([x,y+.163,z-.105+j*.085],[.13,.015,.028],'#aa793e',[0,.35,0]);
                break;
            case 'farmshop':
                k.box([x,y+.055,z],[.29,.11,.25],'#986b45');
                for(let j=0;j<4;j++)k.ball([x+(j%2-.5)*.12,y+.15,z+(Math.floor(j/2)-.5)*.12],[.067,.071,.067],k.choose(['#caa457','#e3ac4e','#b3ba64']));
                break;
            default:
                k.box([x,y+.08,z],[.21,.16,.24],k.choose([p.trim,p.accent,p.shade]));
                k.box([x,y+.17,z],[.12,.045,.13],p.beam);
                break;
        }
    }
}
function counter(k,o,p,roomKind,table=false){
    const H=o.h-baseY;
    const bodyTop=H-.24;
    solidBody(k,o,p.beam,0,Math.max(.35,bodyTop));
    k.box(pl(o,0,bodyTop-.035,0),[o.w+.05,.13,o.d+.05],p.trim);
    for(const [f,w] of bodyFaces(k,o)){
        f.box(0,baseY+bodyTop*.49,.035,w*.92,bodyTop*.73,.05,p.wall);
        for(let i=1;i<w/.46;i++)f.box(-w*.5+i*.46,baseY+bodyTop*.49,.065,.032,bodyTop*.68,.036,p.beam);
        if(w>1.3&&bodyTop>.5)f.box(0,baseY+bodyTop*.65,.074,w*.32,.055,.05,p.trim);
    }
    goods(k,o,p,roomKind,H);
}
function planter(k,o,p){
    const H=o.h-baseY,wall=H*.61;
    solidBody(k,o,p.trim,0,wall);
    k.box(pl(o,0,wall-.055,0),[o.w+.04,.13,o.d+.04],p.beam);
    k.box(pl(o,0,wall+.023,0),[o.w-.15,.045,o.d-.15],'#756448');
    const count=Math.max(3,Math.floor(Math.max(o.w,o.d)/.28));
    for(let i=0;i<count;i++){
        const a=-.41+i*.82/count,x=o.x+(o.w>o.d?a*o.w:k.rand(-.22,.22)*o.w),z=o.z+(o.w>o.d?k.rand(-.22,.22)*o.d:a*o.d);
        k.ball([x,baseY+wall+.09,z],[.15,.12,.16],k.choose(['#57964e','#79ad58','#96bc62']));
        miniFlower(k,x,z,baseY+wall+.08,k.choose(['#ffc66f','#e58ca5','#ecd7bb']),Math.min(.21,H-wall-.08));
    }
    for(const [f,w] of bodyFaces(k,o))for(let i=1;i<w/.38;i++)
        f.box(-w*.5+i*.38,baseY+wall/2,.038,.035,wall*.72,.04,p.shade);
}
function barrel(k,o,p,type='barrel'){
    const H=o.h-baseY;
    const rows=o.w>o.d?Math.max(1,Math.round(o.w/1.1)):1;
    const cols=o.d>o.w?Math.max(1,Math.round(o.d/1.1)):1;
    for(let i=0;i<rows;i++)for(let j=0;j<cols;j++){
        const x=o.x-o.w/2+(i+.5)*o.w/rows,z=o.z-o.d/2+(j+.5)*o.d/cols;
        const rx=o.w/rows*.48,rz=o.d/cols*.48;
        const water=type==='well',urn=type==='urn';
        const c=water?p.wall:urn?'#b77f59':'#ad8056';
        const silhouette=new T.CylinderGeometry(urn?.77:1,1,1,14);
        k.part(silhouette,[x,baseY+H/2,z],[rx,H,rz],c);
        for(const a of [.12,.47,.86]){
            const bandColor=water?p.trim:urn?'#d1a276':'#665747';
            k.part(cylinder,[x,baseY+H*a,z],[rx+.018,.06,rz+.018],bandColor);
        }
        k.part(cylinder,[x,o.h-.045,z],[rx*.94,.075,rz*.94],water?'#67939a':urn?'#775b47':'#816443');
        k.part(torus,[x,o.h-.010,z],[rx*.96,rz*.96,Math.min(rx,rz)],water?p.trim:p.beam,[-PI/2,0,0]);
        if(!water&&!urn){
            for(let i=0;i<8;i++){
                const a=i*TAU/8;
                k.rod([x+Math.cos(a)*rx,baseY+.15,z+Math.sin(a)*rz],[x+Math.cos(a)*rx,o.h-.14,z+Math.sin(a)*rz],.014,'#866344');
            }
        }
        if(water){
            k.ball([x+rx*.22,o.h+.015,z+rz*.11],[.05,.015,.06],p.glow,[0,0,0],'light');
        }
    }
}
function hay(k,o,p){
    const H=o.h-baseY;
    solidBody(k,o,'#c1a459');
    for(const [f,w] of bodyFaces(k,o)){
        for(let y=baseY+.14;y<o.h;y+=.18){
            for(let i=0;i<Math.floor(w/.26);i++){
                const u=-w*.43+i*.26;
                f.box(u+.07,y,.026,k.rand(.11,.22),.026,.024,k.choose(['#d7bc6d','#b59850','#e4c87a']),k.rand(-.30,.30));
            }
        }
        for(const a of [-1,1])f.box(w*.30*a,baseY+H/2,.043,.07,H,.05,'#8f7948');
    }
    for(const a of [-1,1])k.box(pl(o,o.w*.3*a,H+.012,0),[.07,.025,o.d+.04],'#927a47');
}
function bench(k,o,p){
    const H=o.h-baseY;
    solidBody(k,o,p.beam,0,H*.63);
    k.box(pl(o,0,H*.62,0),[o.w+.08,.11,o.d+.04],p.trim);
    k.box(pl(o,0,H*.79,-o.d*.41),[o.w,H*.42,.19],p.wall);
    for(const [f,w] of bodyFaces(k,o))f.box(0,baseY+H*.31,.04,w*.88,.24,.045,p.wall);
}
function stoneCover(k,o,p,kind){
    const H=o.h-baseY;
    if(kind==='pillar'||kind==='altar'){
        solidBody(k,o,p.wall,.14,H-.09);
        k.box(pl(o,0,.09,0),[o.w,.18,o.d],p.shade);
        k.box(pl(o,0,H-.07,0),[o.w+.045,.14,o.d+.045],p.trim);
        for(const [f,w] of bodyFaces(k,o)){
            f.box(0,baseY+H*.56,.038,w*.73,H*.57,.06,p.shade);
            f.box(0,baseY+H*.56,.075,w*.60,H*.45,.036,p.wall);
            pictogram(f,0,baseY+H*.60,Math.min(.25,H*.19),.107,p.sign,p.trim,p.beam);
            for(const y of [.21,H-.18])f.box(0,baseY+y,.08,w*.88,.07,.10,p.accent);
        }
        if(kind==='altar')for(const a of [-1,1])k.part(cylinder,pl(o,o.w*.3*a,H+.045,0),[.09,.10,.09],p.accent);
    }else{
        k.box(pl(o,0,.28,0),[o.w*.88,.56,o.d*.9],p.shade);
        k.part(rock,pl(o,0,H*.47,0),[o.w*.48,H*.52,o.d*.48],p.wall,[0,.28,0]);
        for(let i=0;i<4;i++){
            const a=i*TAU/4;
            k.part(chip,pl(o,o.w*.29*Math.sin(a),H*.27,o.d*.29*Math.cos(a)),[o.w*.22,H*.28,o.d*.22],k.choose([p.shade,p.trim,p.beam]),[.22,a,.19]);
        }
    }
}
function screen(k,o,p){
    const H=o.h-baseY;
    solidBody(k,o,p.beam);
    for(const [f,w] of bodyFaces(k,o)){
        f.box(0,baseY+H*.52,.042,w*.82,H*.81,.07,p.wall);
        for(let u=-w*.36;u<w*.38;u+=.28)f.box(u,baseY+H*.53,.082,.035,H*.75,.045,p.accent);
        for(let y=.29;y<H-.19;y+=.42)f.box(0,baseY+y,.086,w*.80,.045,.051,p.beam);
        f.box(0,baseY+H*.94,.12,w*.94,.14,.15,p.trim);
    }
}

function machine(k,o,p,type){
    const H=o.h-baseY,hot=['stove','furnace','anvil'].includes(type),low=type==='anvil'||type==='console',c=hot?'#65565a':p.shade;
    solidBody(k,o,c,0,H);
    k.box(pl(o,0,.13,0),[o.w+.045,.25,o.d+.045],p.beam);
    k.box(pl(o,0,H-.10,0),[o.w+.035,.19,o.d+.04],p.trim);
    for(const [f,w] of bodyFaces(k,o)){
        f.box(0,baseY+H*.50,.041,w*.85,H*.66,.075,p.beam);
        for(const a of [-1,1]){
            f.box(a*w*.38,baseY+H*.5,.088,.075,H*.63,.075,p.trim);
            for(const y of [.21,H-.20])f.disc(a*w*.35,baseY+y,.13,.035,.035,p.trim);
        }
        if(hot){
            const h=Math.min(.64,H*.40),y=baseY+H*.51;
            f.box(0,y,.11,w*.52,h,.075,'#413840');
            f.box(0,y,.16,w*.44,h*.75,.037,p.glow,0,'light');
            for(const a of [-1,0,1])f.box(a*w*.13,y,.20,.043,h*.79,.058,p.beam);
            f.box(0,y-h*.60,.15,w*.64,.08,.13,p.trim);
        }else{
            const y=baseY+H*.66,displayWidth=w*.59;
            f.box(0,y,.11,displayWidth,H*.30,.070,'#384652');
            f.box(0,y,.157,displayWidth*.85,H*.23,.032,p.accent,0,'light');
            for(let j=0;j<4;j++)f.box(-displayWidth*.28+j*displayWidth*.19,y,.189,displayWidth*.06,H*.10,.017,p.beam);
            for(let i=0;i<3;i++)f.disc(-w*.18+i*w*.18,baseY+H*.39,.12,.052,.052,k.choose(['#efbc68','#78d5c5','#da8ca2']),'light');
        }
    }
    if(type==='furnace'||type==='stove'){
        const x=o.x+o.w*.24,z=o.z-o.d*.23;
        k.part(cylinder,[x,o.h-.32,z],[.20,.64,.20],p.beam);
        k.part(cylinder,[x,o.h-.02,z],[.26,.12,.26],p.trim);
        const f=bodyFaces(k,o)[0][0];
        f.disc(0,baseY+H*.90,.145,.15,.15,p.trim);
        f.disc(0,baseY+H*.90,.156,.115,.115,'#d7bb91');
        f.rod(0,baseY+H*.90,.065,baseY+H*.97,.17,.015,p.beam);
    }else if(type==='power'){
        for(const a of [-1,1]){
            k.part(cylinder,pl(o,a*o.w*.27,H*.85,0),[.13,.31,.13],p.beam);
            for(let i=0;i<3;i++)k.part(torus,pl(o,a*o.w*.27,H*.80+i*.12,0),[.18,.18,.18],p.accent,[-PI/2,0,0]);
        }
    }else if(type==='anvil'){
        k.box(pl(o,0,H-.07,0),[o.w*.76,.20,o.d*.57],p.beam);
        for(const a of [-1,1])k.part(chip,pl(o,a*o.w*.31,H-.02,0),[.27,.17,.35],p.trim);
    }
}
function container(k,o,p){
    const H=o.h-baseY;
    solidBody(k,o,p.wall);
    for(const [f,w] of bodyFaces(k,o)){
        for(let u=-w*.47;u<w*.47;u+=.25)f.box(u,baseY+H*.52,.045,.063,H*.76,.085,p.shade);
        for(const u of [-w*.45,w*.45])f.box(u,baseY+H*.5,.10,.12,H,.13,p.beam);
        for(const y of [.11,H-.11])f.box(0,baseY+y,.10,w,.15,.14,p.beam);
    }
    for(const a of [-1,1]){
        const f=bodyFaces(k,o)[0][0];
        f.box(a*o.w*.23,baseY+H*.52,.119,o.w*.43,H*.71,.095,p.shade);
        f.rod(a*o.w*.12,baseY+.18,a*o.w*.12,baseY+H-.18,.18,.036,p.trim);
        f.box(a*o.w*.17,baseY+H*.46,.22,.16,.057,.073,p.accent);
    }
    const f=bodyFaces(k,o)[2][0];
    pictogram(f,0,baseY+H*.62,.28,.13,'cargo',p.trim,p.beam);
}
function organicCover(k,o,p,kind){
    const H=o.h-baseY;
    k.box(pl(o,0,.22,0),[o.w*.88,.44,o.d*.88],p.shade);
    if(kind==='ore'){
        k.box(pl(o,0,H*.32,0),[o.w,.64*H,o.d],p.beam);
        for(const [f,w] of bodyFaces(k,o)){
            f.box(0,baseY+H*.33,.044,w*.86,H*.46,.065,p.wall);
            f.box(0,baseY+H*.15,.09,w*.85,.08,.09,p.trim);
        }
        for(let i=0;i<6;i++){
            k.part(chip,pl(o,k.rand(-.37,.37)*o.w,H*.73+k.rand(0,.08),k.rand(-.35,.35)*o.d),[.29,.25,.32],k.choose([p.accent,p.trim,p.wall]),[.35,i,.25]);
        }
    }else if(kind==='crystal'){
        k.part(rock,pl(o,0,H*.23,0),[o.w*.48,H*.26,o.d*.46],p.shade);
        for(let i=0;i<5;i++){
            const a=i*TAU/5,r=i===0?0:.28;
            const x=o.w*r*Math.cos(a),z=o.d*r*Math.sin(a);
            const h=H*(i===0?.65:k.rand(.26,.45));
            k.part(cone,pl(o,x,H*.28+h/2,z),[.19,h,.19],i%2?p.accent:p.trim,[.17*Math.sin(a),a,.16*Math.cos(a)]);
            k.part(cone,pl(o,x,H*.28+h-.10,z),[.085,.22,.085],p.glow,[.16*Math.sin(a),a,.15*Math.cos(a)],'light');
        }
    }else{
        k.part(rock,pl(o,0,H*.25,0),[o.w*.47,.30,o.d*.44],p.shade);
        for(let i=0;i<5;i++){
            const a=i*TAU/5,rr=i===0?0:.30;
            const x=o.w*rr*Math.cos(a),z=o.d*rr*Math.sin(a),h=i===0?H*.70:H*.46;
            k.part(cylinder,pl(o,x,h*.45,z),[.12,h*.55,.12],p.trim);
            k.ball(pl(o,x,h*.79,z),[Math.min(o.w,o.d)*.22,.16,Math.min(o.w,o.d)*.22],i%2?k.choose([p.accent,p.roof]):p.wall);
            k.ball(pl(o,x,h*.94,z),[.062,.039,.068],p.glow,[0,0,0],'light');
        }
    }
}
function boat(k,o,p){
    const H=o.h-baseY;
    // A hull on timber cradles occupies the painted rectangular repair bay.
    for(const a of [-1,1]){
        k.box(pl(o,0,.16,a*o.d*.29),[o.w*.82,.32,.22],p.beam);
        k.box(pl(o,0,.31,a*o.d*.29),[o.w*.66,.15,.28],p.trim);
    }
    k.part(rock,pl(o,0,H*.47,0),[o.w*.46,H*.36,o.d*.48],p.accent,[0,PI/9,0]);
    k.box(pl(o,0,H*.74,0),[o.w*.77,.10,o.d*.78],p.beam);
    k.box(pl(o,0,H*.81,0),[o.w*.66,.08,o.d*.71],p.trim);
    for(const a of [-1,1]){
        k.rod(pl(o,o.w*.36*a,H*.85,-o.d*.38),pl(o,o.w*.40*a,H*.85,o.d*.36),.047,p.wall);
        k.rod(pl(o,o.w*.26*a,H*.88,-o.d*.34),pl(o,o.w*.26*a,H*.88,o.d*.36),.032,p.trim);
        k.box(pl(o,o.w*.26*a,H*.89,o.d*.34),[.15,.04,.34],p.beam,[0,0,0]);
    }
    for(const a of [-1,0,1])k.box(pl(o,0,H*.855,a*o.d*.24),[o.w*.72,.065,.19],p.beam);
}
function plantRack(k,o,p){
    const H=o.h-baseY;
    solidBody(k,o,p.beam);
    for(const [f,w] of bodyFaces(k,o)){
        f.box(0,baseY+H*.50,.043,w*.88,H*.84,.08,'#78926c');
        for(const a of [-1,1])f.box(a*w*.42,baseY+H*.50,.10,.09,H*.89,.11,p.trim);
        for(const fraction of [.22,.49,.76]){
            const y=baseY+H*fraction;
            f.box(0,y,.13,w*.87,.10,.22,p.beam);
            for(let u=-w*.37;u<w*.36;u+=.32){
                const spot=f.p(u,y+.13,.17);
                k.part(cylinder,spot,[.10,.19,.10],k.choose(['#ad7554','#c19769','#94765b']));
                const leaf=f.p(u,y+.26,.17);
                for(let j=0;j<3;j++)k.ball([leaf[0]+.06*Math.cos(j*2.1),leaf[1]+.07*j,leaf[2]+.06*Math.sin(j*2.1)],[.091,.095,.087],k.choose(['#6ca655','#9aba65','#8cc26b']));
            }
        }
    }
}
function marketStall(k,o,p){
    const H=o.h-baseY;
    solidBody(k,o,'#ac8059');
    for(const [f,w] of bodyFaces(k,o)){
        f.box(0,baseY+H*.31,.035,w*.86,H*.39,.07,p.wall);
        f.box(0,baseY+H*.63,.042,w*.86,H*.26,.08,'#6b6853');
        for(const a of [-1,1])f.box(a*w*.42,baseY+H*.48,.11,.10,H*.88,.12,p.trim);
        const bands=Math.max(4,Math.ceil(w/.33));
        for(let j=0;j<bands;j++){
            const u=-w/2+(j+.5)*w/bands,c=['#bd6651','#e5c087','#6ca09f','#d6a05b'][j%4];
            f.box(u,baseY+H*.88,.12,w/bands+.012,H*.19,.14,c);
            f.tri(u,baseY+H*.76,.20,w/bands+.012,.22,c,PI);
        }
        for(let u=-w*.35;u<w*.35;u+=.34){
            const y=baseY+H*.43;
            f.box(u,y,.15,.24,.21,.14,k.choose(['#a97451','#e0bd83','#7a9a91']));
            f.disc(u,y+.035,.232,.073,.063,p.trim);
        }
    }
}
function skiRack(k,o,p){
    const H=o.h-baseY;
    solidBody(k,o,p.beam);
    for(const [f,w] of bodyFaces(k,o)){
        f.box(0,baseY+H*.51,.037,w*.87,H*.83,.073,p.wall);
        f.box(0,baseY+H*.30,.09,w*.93,.11,.15,p.trim);
        f.box(0,baseY+H*.82,.09,w*.91,.12,.15,p.trim);
        for(let i=0;i<Math.max(2,Math.floor(w/.32));i++){
            const u=-w*.36+i*w*.73/Math.max(2,Math.floor(w/.32));
            const c=k.choose(['#bb795d','#728f9a','#d4b887','#8aa4ac']);
            f.box(u,baseY+H*.55,.14,.115,H*.73,.073,c,(i%2?1:-1)*.08);
            f.box(u,baseY+H*.53,.20,.135,.19,.10,p.beam);
            f.disc(u,baseY+H*.86,.20,.06,.06,p.trim);
        }
        f.rod(-w*.36,baseY+.29,w*.35,baseY+H*.90,.18,.025,p.shade);
    }
}
function netRack(k,o,p){
    const H=o.h-baseY;
    solidBody(k,o,p.shade);
    for(const [f,w] of bodyFaces(k,o)){
        f.box(0,baseY+H*.48,.043,w*.88,H*.81,.07,p.wall);
        for(const a of [-1,1])f.box(a*w*.43,baseY+H*.51,.09,.10,H*.90,.11,p.beam);
        f.box(0,baseY+H*.89,.11,w*.96,.13,.14,p.trim);
        const cols=Math.max(3,Math.ceil(w/.22));
        for(let j=0;j<cols;j++){
            const u=-w*.43+j*w*.86/(cols-1);
            f.rod(u,baseY+.33,Math.min(w*.43,u+.30),baseY+H*.80,.16,.018,'#b8a689');
            f.rod(u,baseY+H*.80,Math.max(-w*.43,u-.30),baseY+.33,.16,.018,'#9e927a');
        }
        for(let u=-w*.34;u<w*.36;u+=.36){
            f.disc(u,baseY+H*.30,.21,.10,.12,k.choose(['#c87d5b','#e7d2a2','#789e9e']));
            f.ring(u,baseY+H*.62,.20,.14,.14,'#d4c6a1');
        }
    }
}
function statue(k,o,p){
    const H=o.h-baseY;
    k.box(pl(o,0,.22,0),[o.w,.44,o.d],p.beam);
    k.box(pl(o,0,.48,0),[o.w*.89,.16,o.d*.89],p.trim);
    k.part(rock,pl(o,0,H*.44,0),[o.w*.39,H*.27,o.d*.39],p.wall,[0,.3,0]);
    k.part(rock,pl(o,0,H*.78,0),[o.w*.32,H*.20,o.d*.30],p.shade,[0,.15,0]);
    for(const a of [-1,1]){
        k.ball(pl(o,a*o.w*.15,H*.81,o.d*.27),[.10,.075,.055],p.trim);
        k.part(cone,pl(o,a*o.w*.22,H*.90,0),[.14,H*.16,.15],p.accent,[0,0,a*.18]);
        k.part(rock,pl(o,a*o.w*.34,H*.35,o.d*.16),[o.w*.17,H*.13,o.d*.15],p.trim,[.1,.5*a,.2*a]);
    }
    const f=bodyFaces(k,o)[0][0];
    pictogram(f,0,baseY+.26,Math.min(.18,o.w*.13),.08,p.sign,p.trim,p.beam);
}
function pipeRack(k,o,p){
    const H=o.h-baseY;
    solidBody(k,o,p.beam);
    for(const [f,w] of bodyFaces(k,o)){
        f.box(0,baseY+H*.5,.045,w*.88,H*.85,.07,p.wall);
        const n=Math.max(2,Math.floor(w/.43));
        for(let i=0;i<n;i++){
            const u=-w*.36+i*w*.72/(n-1);
            f.rod(u,baseY+.28,u,baseY+H-.23,.16,.075,k.choose([p.trim,p.accent,p.shade]));
            for(const y of [.29,H-.33])f.box(u,baseY+y,.19,.21,.095,.21,p.beam);
        }
        f.rod(-w*.35,baseY+H*.69,w*.35,baseY+H*.69,.20,.080,p.trim);
        f.disc(0,baseY+H*.57,.24,.17,.17,'#68544b');
        f.ring(0,baseY+H*.57,.26,.21,.21,p.accent);
        for(let i=0;i<5;i++){const a=i*TAU/5;f.rod(0,baseY+H*.57,Math.cos(a)*.17,baseY+H*.57+Math.sin(a)*.17,.276,.021,p.trim);}
    }
}
function stemCover(k,o,p){
    const H=o.h-baseY;
    k.part(new T.CylinderGeometry(.64,1,1,14),pl(o,0,H/2,0),[o.w*.48,H,o.d*.48],p.trim);
    k.part(cylinder,pl(o,0,.16,0),[o.w*.48,.30,o.d*.48],p.shade);
    for(let i=0;i<10;i++){
        const a=TAU*i/10,dx=Math.cos(a),dz=Math.sin(a);
        k.rod(pl(o,dx*o.w*.43,.20,dz*o.d*.43),pl(o,dx*o.w*.26,H*.91,dz*o.d*.26),.040,p.wall);
        for(let j=0;j<3;j++){
            const y=(j+.7)*H*.26;
            k.ball(pl(o,dx*o.w*.39,y,dz*o.d*.39),[.066,.095,.066],p.glow,[0,0,0],'light');
        }
        k.part(chip,pl(o,dx*o.w*.32,.17,dz*o.d*.32),[.26,.16,.26],p.shade,[0,a,0]);
    }
    k.ball(pl(o,0,H-.09,0),[o.w*.38,.22,o.d*.36],p.accent);
}
function hayStack(k,o,p){
    const H=o.h-baseY;
    const levels=Math.max(2,Math.round(H/.70)),unit=H/levels;
    for(let i=0;i<levels;i++){
        const h=unit*(i+.5);
        k.box(pl(o,0,h,0),[o.w-(i%2)*.045,unit-.018,o.d-(i%2)*.035],k.choose(['#b89b54','#c7ac61','#d4b365']));
        for(const [f,w] of bodyFaces(k,o)){
            f.box(0,baseY+h,.027,w*.97,unit-.045,.05,'#c6a45b');
            for(let y=baseY+i*unit+.11;y<baseY+(i+1)*unit-.10;y+=.17)
                for(let u=-w*.38;u<w*.36;u+=.27)f.box(u+.095,y,.046,.19,.025,.024,'#e3c77a',k.rand(-.33,.33));
            for(const a of [-1,1])f.box(a*w*.30,baseY+h,.062,.06,unit-.02,.045,'#8c7547');
        }
    }
}
// Bespoke street cover -------------------------------------------------------
function vehicleFrame(k,o){
    const axis=vehicleAxis(o),ry=axis.alongX?PI/2:0;
    const ground=o.groundY??baseY;
    const point=(u,y,v)=>{const [x,z]=axis.point(u,v);return [x,ground+y,z];};
    const rotation=(r=[0,0,0])=>new T.Quaternion().setFromEuler(new T.Euler(0,ry,0,'YXZ')).multiply(new T.Quaternion().setFromEuler(new T.Euler(...r,'YXZ')));
    const part=(g,u,y,v,w,h,d,tone,r=[0,0,0],type='solid')=>k.part(g,point(u,y,v),[w,h,d],tone,rotation(r),type);
    return {...axis,point,rotation,part,ground,
        box:(u,y,v,w,h,d,c,r=[0,0,0],type='solid')=>part(box,u,y,v,w,h,d,c,r,type),
        ball:(u,y,v,w,h,d,c,r=[0,0,0],type='solid')=>part(Math.max(w,h,d)<.20?smallSphere:sphere,u,y,v,w,h,d,c,r,type),
        rod:(a,b,r,c,type='solid')=>k.rod(point(...a),point(...b),r,c,type),
        face:(u,v,angle=0)=>{const q=point(u,0,v);return face(k,q[0],q[2],ry+angle);}
    };
}
function wheel(f,u,v,y,r,width,metal='#d1a36a',tire='#4a4a40'){
    f.part(cylinder,u,y,v,r,width,r,tire,[0,0,PI/2]);
    const sign=u<0?-1:1;
    f.part(cylinder,u+sign*width*.53,y,v,r*.73,.08,r*.73,metal,[0,0,PI/2]);
    f.part(cylinder,u+sign*width*.64,y,v,r*.22,.075,r*.22,'#655b4c',[0,0,PI/2]);
    for(let i=0;i<8;i++){
        const a=i*TAU/8;
        f.rod([u+sign*width*.61,y+Math.sin(a)*r*.20,v+Math.cos(a)*r*.20],
            [u+sign*width*.61,y+Math.sin(a)*r*.60,v+Math.cos(a)*r*.60],Math.max(.017,r*.037),metal);
    }
}
function cartBase(f,paint='#9b6c48',wheelRadius=.36){
    const {wide:w,long:d}=f;
    for(const a of [-1,1])for(const b of [-1,1])wheel(f,a*w*.43,b*d*.30,wheelRadius,wheelRadius,Math.min(.20,w*.12),'#c29b66');
    f.box(0,wheelRadius*1.45,0,w*.88,.28,d*.91,'#806144');
    f.box(0,wheelRadius*1.84,0,w*.91,.15,d*.89,paint);
    for(const a of [-1,1])f.box(a*w*.43,wheelRadius*2.2,0,.13,.29,d*.86,'#d5ad75');
}
function largeFlower(f,u,y,v,color,scale=1){
    f.rod([u,y,v],[u,y+.33*scale,v],.019*scale,'#548849');
    f.ball(u+.09*scale,y+.16*scale,v,.12*scale,.047*scale,.08*scale,'#79ab53',[0,.4,.5]);
    for(let i=0;i<5;i++){
        const a=i*TAU/5;
        f.ball(u+Math.cos(a)*.087*scale,y+.35*scale,v+Math.sin(a)*.087*scale,.075*scale,.040*scale,.080*scale,color);
    }
    f.ball(u,y+.38*scale,v,.052*scale,.035*scale,.052*scale,'#e6b74f');
}
function stackedCrate(f,u,y,v,w,d,h,c='#a98154'){
    f.box(u,y+h/2,v,w,h,d,c);
    for(const a of [-1,1]){
        f.box(u+a*(w*.47),y+h*.5,v,.08,h*.95,d+.035,'#735b41');
        f.box(u,y+.065,v+a*d*.49,w,.12,.08,'#c4a06d');
        f.box(u,y+h-.065,v+a*d*.49,w,.12,.08,'#c4a06d');
    }
    for(let i=1;i<Math.ceil(w/.28);i++)f.box(u-w/2+i*.28,y+h*.53,v+d*.51,.022,h*.76,.022,'#84613e');
}
function flowerCart(k,o,p,produce=false){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground;
    if(!produce)cartBase(f,'#669b8f',.34);
    else {
        f.box(0,.15,0,w*.91,.28,d*.90,'#806145');
        for(const a of [-1,1])for(const b of [-1,1])f.box(a*w*.41,.48,b*d*.42,.14,.88,.14,'#77583e');
    }
    f.box(0,.90,0,w*.91,.49,d*.89,produce?'#a9784b':'#b47c59');
    for(const a of [-1,1]){
        f.box(a*w*.47,.94,0,.11,.34,d*.91,produce?'#d8ab70':'#73a898');
        for(let i=0;i<Math.floor(d/.32);i++)f.box(a*w*.475,.94,-d*.42+i*.32,.035,.28,.025,'#876744');
    }
    if(produce){
        const v=-d*.19;
        f.box(0,H*.72,v,w*.89,H*.53,.20,'#9d7952');
        f.box(0,H*.58,v+.12,w*.86,.12,.37,'#e0bd84');
        f.box(0,H*.91,v,w*.96,.11,.58,'#b36952');
        for(let i=0;i<8;i++){
            const u=-w*.43+(i+.5)*w*.86/8;
            f.box(u,H*.97,v+.03,w*.86/8+.01,.075,.64,i%2?'#e8d2a2':'#c67559');
            f.box(u,H*.93,v+.36,w*.86/8+.01,.15,.05,i%2?'#e8d2a2':'#c67559');
        }
        for(let i=0;i<4;i++){
            const u=(i-1.5)*w*.20;
            f.part(cylinder,u,H*.68,v+.20,.105,.24,.105,k.choose(['#ac7050','#d6ae78','#719b94']));
            f.part(cylinder,u,H*.82,v+.20,.080,.055,.080,'#e4c48b');
        }
    }else{
        f.box(0,H*.73,-d*.16,w*.68,H*.48,d*.49,'#9a7252');
        f.box(0,H*.92,-d*.16,w*.83,.11,d*.57,'#cfa776');
        f.box(0,H*.92,-d*.16,w*.72,.045,d*.48,'#776445');
        for(let i=0;i<5;i++)largeFlower(f,(i-2)*w*.14,H*.90,-d*.15+Math.sin(i)*d*.11,k.choose(['#f5bd63','#e88881','#e7bdd1','#e3d9a1']),.73);
    }
    for(const v of [-d*.26,d*.26]){
        for(let j=0;j<3;j++){
            const u=(j-1)*w*.26;
            stackedCrate(f,u,1.09,v,w*.23,d*.24,.19,'#b78d58');
            if(produce){
                for(let k0=0;k0<4;k0++)f.ball(u+(k0%2-.5)*.12,1.36,v+(Math.floor(k0/2)-.5)*.12,.071,.076,.071,k.choose(['#dc9b47','#e0bb58','#a6b85f','#c97d56']));
            }else for(let k0=0;k0<3;k0++)largeFlower(f,u+(k0-1)*.085,1.29,v+Math.sin(k0)*.05,k.choose(['#eeac75','#efc45b','#f1c5c9','#eddbb4']),.52);
        }
    }
    const fg=f.face(0,d*.46);
    pictogram(fg,0,1.04,.22,.065,produce?'sun':'flower','#f1ddb1','#8a694d');
}
function luggage(f,u,y,v,w,h,d,c){
    f.box(u,y+h/2,v,w,h,d,c);
    for(const a of [-1,1]){
        f.box(u+a*w*.37,y+h/2,v,w*.09,h+.04,d+.026,'#735e4a');
        f.box(u,y+h/2,v+a*d*.49,w*.93,.04,.035,'#c9b59a');
    }
    f.rod([u-w*.15,y+h+.03,v],[u+w*.15,y+h+.03,v],.038,'#6a5c50');
    f.box(u,y+h*.54,v+d*.52,.10,.068,.030,'#e0c193');
}
function baggageSled(k,o,p,sled){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground;
    if(sled){
        for(const a of [-1,1]){
            f.rod([a*w*.43,.13,-d*.46],[a*w*.43,.13,d*.33],.066,'#7f8586');
            f.rod([a*w*.43,.13,d*.33],[a*w*.43,.36,d*.49],.066,'#9ca7a8');
            for(const b of [-1,1])f.rod([a*w*.43,.15,b*d*.28],[a*w*.36,.47,b*d*.28],.08,'#826653');
        }
        f.box(0,.48,0,w*.88,.18,d*.87,'#9b7757');
    }else cartBase(f,'#ab7859',.29);
    const base=sled?.58:.77;
    const cols=w>1.80?2:1;
    for(let level=0;level<2;level++)for(let i=0;i<cols;i++){
        const u=(i-(cols-1)/2)*w*.36;
        for(const a of [-1,1])luggage(f,u,base+level*(H-base)*.49,a*d*.18,w*.36+(cols===1?.2:0),(H-base)*.47,d*.33,k.choose(['#a47d61','#6c8c9a','#be9664','#bd795c']));
    }
    for(const a of [-1,1]){
        f.rod([a*w*.40,base+.05,-d*.37],[a*w*.40,H*.95,d*.37],.025,'#b8a07b');
        if(sled){
            f.box(a*w*.37,H-.02,-d*.05,.12,.065,d*.80,a>0?'#b76d57':'#6f9da9');
            f.box(a*w*.37,H+.02,-d*.01,.15,.09,.22,'#735d50');
        }
    }
}
function ticketIsland(k,o,p){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground;
    f.box(0,.31,0,w*.97,.62,d*.96,'#465568');
    const rows=Math.max(2,Math.floor(w/.55));
    for(let i=0;i<rows;i++){
        const u=(i-(rows-1)/2)*w*.78/rows;
        f.box(u,H*.58,0,w*.82/rows-.04,H*.82,d*.69,i%2?'#526582':'#5c6d91');
        f.box(u,H*.69,d*.36,w*.70/rows,.33,.08,'#344556');
        f.box(u,H*.70,d*.405,w*.58/rows,.24,.045,i%2?'#e58ddf':'#84e5df',[0,0,0],'light');
        for(let j=0;j<3;j++)f.box(u+(j-1)*w*.12/rows,H*.69,d*.434,w*.056/rows,.12,.015,'#3f5367');
        f.box(u,H*.42,d*.37,w*.51/rows,.075,.10,'#a9b4b9');
        f.ball(u,H*.42,d*.43,.046,.046,.046,i%2?'#f3cb82':'#8bf6cd',[0,0,0],'light');
    }
    f.box(0,H-.06,0,w*.91,.13,d*.77,'#7d99a5');
    f.box(0,H-.04,d*.40,w*.89,.046,.05,p.accent,[0,0,0],'light');
    pictogram(f.face(0,-d*.37,PI),0,f.ground+H*.63,.25,.08,'bolt','#bbecdf','#41556d');
}
function taxi(k,o){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground,paint='#d4ae52';
    for(const a of [-1,1])for(const b of [-1,1])wheel(f,a*w*.43,b*d*.29,.36,.36,.18,'#b3b9b3','#3f4652');
    f.box(0,.63,0,w*.93,.63,d*.88,paint);
    f.box(0,.90,d*.29,w*.91,.29,d*.27,paint);
    f.box(0,.90,-d*.31,w*.89,.27,d*.24,'#e0ba60');
    f.box(0,H*.72,0,w*.80,H*.54,d*.58,'#374f68');
    f.box(0,H-.105,0,w*.86,.15,d*.60,paint);
    for(const a of [-1,1]){
        f.box(a*w*.411,H*.73,0,.052,H*.41,d*.53,'#748fa7');
        f.box(a*w*.438,H*.73,0,.053,H*.44,.065,paint);
        f.box(a*w*.475,.72,-d*.11,.044,.046,.21,'#e2c77b');
        f.box(a*w*.40,.79,d*.44,.34,.18,.06,'#f4e6b3',[0,0,0],'light');
        f.box(a*w*.40,.78,-d*.44,.30,.15,.06,'#ed9293',[0,0,0],'light');
    }
    f.box(0,.48,d*.46,w*.85,.16,.12,'#939c9d');
    f.box(0,.48,-d*.46,w*.85,.16,.12,'#939c9d');
    f.box(0,.75,d*.455,w*.40,.19,.06,'#4d5962');
    for(let j=0;j<5;j++)f.box((j-2)*w*.07,.75,d*.49,.035,.17,.03,'#bfc3b1');
    f.box(0,H+.025,0,w*.35,.14,d*.19,'#f9e3a6');
    f.box(0,H+.04,d*.10,w*.26,.065,.025,'#7ad6ce',[0,0,0],'light');
}
function cradleBoat(k,o,p,fish=false){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground;
    if(fish){cartBase(f,'#679397',.32);f.box(0,.92,0,w*.92,.47,d*.90,'#9b896a');}
    else{
        for(const a of [-1,1]){
            f.box(0,.19,a*d*.28,w*.88,.37,.27,'#756755');
            f.box(0,.39,a*d*.28,w*.58,.17,.35,'#a48768');
        }
        const sections=[[-d*.48,.10],[-d*.34,.37],[0,.49],[d*.33,.33],[d*.48,.04]],verts=[];
        for(let i=0;i<sections.length-1;i++){
            const [v1,b1]=sections[i],[v2,b2]=sections[i+1];
            for(const a of [-1,1]){
                const top1=[a*b1*w,H*.65,v1],top2=[a*b2*w,H*.65,v2];
                const bot1=[a*b1*w*.55,.48,v1],bot2=[a*b2*w*.55,.48,v2];
                verts.push(...bot1,...bot2,...top2,...bot1,...top2,...top1);
            }
        }
        const hull=new T.BufferGeometry();hull.setAttribute('position',new T.Float32BufferAttribute(verts,3));hull.computeVertexNormals();
        k.part(hull,f.point(0,0,0),[1,1,1],p.accent,f.rotation());
        f.box(0,H*.65,0,w*.68,.10,d*.65,'#c4ab83');
        for(const a of [-1,1]){
            for(let i=0;i<sections.length-1;i++){
                const [v1,b1]=sections[i],[v2,b2]=sections[i+1];
                f.rod([a*b1*w,H*.66,v1],[a*b2*w,H*.66,v2],.050,'#ddd0a7');
                f.rod([a*b1*w*.80,H*.53,v1],[a*b2*w*.80,H*.53,v2],.026,p.beam);
            }
            f.rod([a*w*.32,H*.69,-d*.37],[a*w*.32,H*.69,d*.35],.03,'#92765b');
        }
        for(const a of [-1,0,1])f.box(0,H*.70,a*d*.22,w*.76,.09,.21,'#95795e');
    }
    const base=fish?1.13:H*.72;
    for(let i=0;i<3;i++){
        const v=(i-1)*d*.23;
        stackedCrate(f,0,base,v,w*.67,d*.21,.25,'#b19268');
        if(fish){
            for(let j=0;j<4;j++){
                const u=(j-1.5)*w*.15;
                f.ball(u,base+.32,v,.15,.07,.095,'#a8bdbe');
                f.part(cone,u,base+.32,v+.12,.055,.10,.06,'#7e9ea4',[PI/2,0,0]);
            }
        }else{
            for(let j=0;j<3;j++)f.part(torus,(j-1)*w*.17,base+.32,v,.13,.13,.13,'#b7a58a',[-PI/2,0,0]);
        }
    }
    f.box(0,H*.91,-d*.10,w*.70,.20,d*.48,fish?'#6d9696':'#967e65');
    for(const a of [-1,1])f.part(torus,a*w*.20,H*.96,-d*.10,.16,.16,.16,'#c2b091',[-PI/2,0,0]);
}
function mineMachine(k,o,p,forge){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground;
    if(!forge){
        for(const a of [-1,1])for(const b of [-1,1])wheel(f,a*w*.43,b*d*.29,.29,.29,.16,'#b49d84','#544d51');
        f.box(0,.55,0,w*.87,.27,d*.87,'#615657');
        f.part(new T.CylinderGeometry(.98,.70,1,4,1),0,H*.48,0,w*.63,H*.57,d*.63,'#88756a',[0,PI/4,0]);
        f.box(0,H*.75,0,w*.87,.14,d*.86,'#b29378');
        f.box(0,H*.72,0,w*.70,.055,d*.69,'#514951');
        for(let i=0;i<9;i++){
            const u=k.rand(-w*.32,w*.32),v=k.rand(-d*.31,d*.31);
            f.part(chip,u,H*.80+k.rand(0,.12),v,.22,.24,.22,k.choose(['#a47d62','#d69a65','#6e5b58','#eaad70']),[.31,i,.20]);
            if(i%3===0)f.part(chip,u,H*.88,v,.095,.12,.09,'#f9b36e',[.3,i,0],'light');
        }
    }else{
        f.box(0,.47,0,w*.98,.94,d*.95,'#514850');
        f.box(0,H*.60,0,w*.80,H*.68,d*.64,'#8f7163');
        for(const a of [-1,1]){
            f.part(cylinder,a*w*.28,H*.72,-d*.14,.19,H*.50,.19,'#675558');
            for(let i=0;i<3;i++)f.part(cylinder,a*w*.28,H*.52+i*.22,-d*.14,.23,.08,.23,'#b29373');
        }
        f.box(0,H*.52,d*.33,w*.58,.49,.075,'#ffb06d',[0,0,0],'light');
        for(let i=0;i<5;i++)f.box((i-2)*w*.12,H*.52,d*.38,.052,.49,.045,'#5c4e4b');
        f.part(cylinder,0,H-.27,-d*.20,.20,.54,.20,'#67565a');
        f.part(cylinder,0,H-.015,-d*.20,.27,.08,.27,'#b19477');
    }
    pictogram(f.face(0,d*.46),0,f.ground+H*.50,.19,.07,'bolt','#e6ba7e','#665454');
}
function fungalCluster(k,o,p,crystal){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground;
    f.part(rock,0,.35,0,w*.47,.37,d*.47,p.shade,[0,.36,0]);
    for(let i=0;i<6;i++){
        const a=i*TAU/6,q=i===0?0:.26;
        const u=Math.cos(a)*w*q,v=Math.sin(a)*d*q,h=i===0?H*.88:H*k.rand(.43,.68);
        if(crystal){
            f.part(cone,u,h*.53,v,.23,h*.85,.23,k.choose([p.accent,p.trim,p.wall]),[.11*Math.sin(a),a,.15*Math.cos(a)]);
            f.part(cone,u,h*.91,v,.10,.32,.10,p.glow,[.11*Math.sin(a),a,.15*Math.cos(a)],'light');
        }else{
            f.part(new T.CylinderGeometry(.64,1,1,10),u,h*.46,v,.18,h*.83,.18,p.trim);
            f.ball(u,h*.88,v,Math.min(w,d)*.22,.19,Math.min(w,d)*.22,k.choose([p.roof,p.accent,p.wall]));
            for(let j=0;j<4;j++){const b=j*TAU/4;f.ball(u+.11*Math.cos(b),h*.95,v+.11*Math.sin(b),.039,.045,.039,p.glow,[0,0,0],'light');}
        }
    }
}
function tractor(k,o,p,irrigation=false){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground,paint=irrigation?'#79a39b':'#bd6955';
    const rear=.51,front=.36;
    for(const a of [-1,1]){
        wheel(f,a*w*.42,-d*.26,rear,rear,.22,'#d4b25e','#4c4c41');
        wheel(f,a*w*.43,d*.32,front,front,.17,'#d4b25e','#4c4c41');
    }
    f.box(0,.68,0,w*.81,.47,d*.87,paint);
    if(irrigation){
        f.part(cylinder,0,H*.53,-d*.09,w*.37,d*.72,w*.37,'#9bb3a5',[PI/2,0,0]);
        for(const a of [-1,1])f.part(torus,0,H*.53,a*d*.27,w*.40,w*.40,w*.40,'#657c73');
        f.box(0,H*.30,d*.35,w*.64,.43,.32,'#688678');
        f.rod([w*.26,H*.53,d*.13],[w*.26,H*.40,d*.40],.075,'#667c73');
        f.rod([w*.26,H*.40,d*.40],[w*.38,H*.20,d*.40],.072,'#667c73');
        f.part(cylinder,0,H-.11,-d*.12,.14,.22,.14,'#647b72');
        f.part(torus,0,H-.01,-d*.12,.16,.16,.16,'#dec58d',[-PI/2,0,0]);
    }else{
        const cab=d*tractorCab, sill=1.26, roof=H-.15;
        const {width,depth,offset,top}=tractorHood;
        f.box(0,top-.28,d*offset,w*width,.56,d*depth,paint);
        const nose=d*(offset+depth/2);
        f.box(0,1.03,nose+.019,w*.55,.43,.06,'#655f52');
        for(let i=0;i<6;i++)f.box((i-2.5)*w*.078,1.03,nose+.060,.028,.36,.035,'#b1a38b');
        for(const a of [-1,1])f.box(a*w*.33,1.19,d*.44,.17,.16,.07,'#e6d8aa',[0,0,0],'light');
        // Extend the body above the rear axle to support the cabin floor.
        f.box(0,(.88+sill)/2,cab,w*.79,sill-.88,d*.42,paint);
        f.box(0,(sill+roof)/2,cab,w*.74,roof-sill,d*.42,'#415e63');
        f.box(0,H-.075,cab,w*.83,.15,d*.49,paint);
        for(const a of [-1,1]){
            f.box(a*(w*.37+.018),(sill+roof)/2,cab,.045,roof-sill-.16,d*.38,'#89a59f');
            f.box(a*w*.39,(sill+roof)/2,cab,.07,roof-sill,.05,paint);
            f.box(a*w*.395,sill+.14,cab-d*.06,.044,.055,.20,'#e3c98c');
            // Leave daylight above the tyre, even at the top of its tread.
            f.box(a*w*.42,rear*2+.10,-d*.26,.34,.14,d*.42,paint);
        }
        f.part(cylinder,w*.24,1.54,d*.17,.07,.95,.07,'#5e5c51');
        f.part(cylinder,w*.24,2.04,d*.17,.12,.07,.12,'#8a826b');
        f.ball(0,H+.035,cab,.088,.075,.088,'#eab976',[0,0,0],'light');
    }
}
function hayWagon(k,o,p){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground;
    cartBase(f,'#ad8250',.36);
    const base=.80;
    for(let level=0;level<2;level++){
        const y=base+level*(H-base)*.49,h=(H-base)*.46;
        for(const a of [-1,1]){
            f.box(a*w*.23,y+h/2,0,w*.43,h,d*.80,k.choose(['#c4a858','#d1b465','#b99b55']));
            for(let j=0;j<7;j++){
                const v=-d*.34+j*d*.11;
                f.box(a*w*.45,y+h*.52,v,.036,.028,.17,'#e5c77a',[0,0,.1]);
            }
            f.box(a*w*.24,y+h/2,d*.41,.055,h,.050,'#897345');
        }
    }
    for(const a of [-1,1])f.box(a*w*.27,H+.01,0,.07,.045,d*.83,'#92774b');
}
function cargoVehicle(k,o,p,type){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground;
    const truck=type==='cargo_truck',fork=type==='forklift',paint=truck?'#7d9a9a':fork?'#d4ac59':'#c18c60';
    const axles=truck?[-.32,.06,.33]:[-.31,.29];
    for(const a of [-1,1])for(const v of axles)wheel(f,a*w*.43,d*v,.36,.36,.18,'#a6b1ae','#434c4e');
    f.box(0,.61,0,w*.92,.49,d*.91,paint);
    if(fork){
        f.box(0,.94,-d*.24,w*.84,.54,d*.40,paint);
        f.box(0,H*.60,-d*.20,w*.72,H*.53,d*.37,'#4c626b');
        f.box(0,H*.90,-d*.20,w*.82,.12,d*.46,paint);
        for(const a of [-1,1]){
            f.box(a*w*.37,H*.62,-d*.21,.055,H*.47,d*.32,'#8cabad');
            f.box(a*w*.40,H*.62,-d*.21,.075,H*.49,.05,paint);
            f.box(a*w*.32,H*.49,d*.16,.12,H*.89,.15,'#535f64');
            f.box(a*w*.25,.36,d*.33,.13,.15,d*.35,'#69757a');
            f.box(a*w*.29,H*.80,d*.16,.065,.22,.21,'#c0b18b');
        }
        f.box(0,H*.50,d*.17,w*.75,.12,.19,'#9da8a4');
        stackedCrate(f,0,.63,d*.30,w*.66,d*.32,H*.65,'#b69a72');
        for(const a of [-1,1])f.box(a*w*.22,H*.88,d*.31,.055,.065,d*.33,'#705e49');
    }else if(truck){
        f.box(0,H*.68,d*.26,w*.87,H*.58,d*.34,'#839d9d');
        f.box(0,H*.79,d*.43,w*.76,H*.25,.065,'#57717e');
        for(const a of [-1,1]){
            f.box(a*w*.447,H*.73,d*.26,.05,H*.28,d*.28,'#547580');
            f.box(a*w*.472,H*.50,d*.30,.045,.055,.16,'#d4bf91');
        }
        const v=-d*.15;
        f.box(0,H*.57,v,w*.90,H*.72,d*.62,'#ac9171');
        for(const a of [-1,1]){
            for(let i=0;i<Math.floor(d*.60/.23);i++)f.box(a*w*.455,H*.56,v-d*.27+i*.23,.036,H*.64,.06,'#7e7770');
            f.box(a*w*.48,H*.84,v,.10,.10,d*.65,'#b8b6a0');
        }
        f.box(0,H*.95,v,w*.95,.12,d*.65,'#878b80');
    }else{
        f.box(0,H*.55,-d*.25,w*.79,H*.67,d*.38,'#667f82');
        f.box(0,H*.77,-d*.25,w*.68,H*.34,d*.30,'#779ba0');
        f.box(0,H-.07,-d*.25,w*.86,.14,d*.44,paint);
        for(const a of [-1,1]){
            f.part(cylinder,a*w*.18,.99,d*.24,.26,.70,.26,'#a38967');
            f.part(torus,a*w*.18,1.34,d*.24,.25,.25,.25,'#d0bb8f',[-PI/2,0,0]);
        }
    }
    f.box(0,.43,d*.47,w*.86,.15,.13,'#a5b0aa');
    for(const a of [-1,1])f.box(a*w*.35,.71,d*.46,.22,.14,.08,'#e8d7a0',[0,0,0],'light');
    pictogram(f.face(0,-d*.46,PI),0,f.ground+H*.45,.18,.06,'cargo','#e4d3a6','#5d6c6c');
}
function templeStreetCover(k,o,p,type){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground;
    f.box(0,.23,0,w*.95,.46,d*.94,p.shade);
    f.box(0,.49,0,w*.86,.12,d*.85,p.trim);
    if(type==='shrine_brazier'){
        f.box(0,H*.57,0,w*.78,H*.60,d*.65,p.wall);
        f.box(0,H*.84,0,w*.89,.16,d*.83,p.beam);
        f.part(cylinder,0,H*.89,0,w*.36,.18,d*.31,'#8b7358');
        f.part(torus,0,H*.99,0,w*.37,d*.35,.50,p.trim,[-PI/2,0,0]);
        for(let i=0;i<5;i++){
            const a=i*TAU/5;
            f.part(chip,Math.cos(a)*w*.22,H*.96,Math.sin(a)*d*.24,.08,.13,.08,'#ffc47d',[.1,a,.12],'light');
        }
        pictogram(f.face(0,d*.39),0,f.ground+H*.56,.20,.08,'sun',p.trim,p.beam);
    }else if(type==='lotus_screen'){
        f.box(0,H*.58,0,w*.87,H*.73,d*.69,p.beam);
        f.box(0,H*.61,0,w*.70,H*.52,d*.74,p.wall);
        for(const a of [-1,1]){
            f.box(a*w*.37,H*.55,0,.10,H*.80,d*.84,p.trim);
            for(let j=0;j<6;j++)f.box((j-2.5)*w*.12,H*.60,a*d*.37,.035,H*.51,.045,p.accent);
        }
        f.box(0,H-.10,0,w*.94,.18,d*.90,p.roof);
        pictogram(f.face(0,d*.39),0,f.ground+H*.64,.27,.06,'flower',p.trim,p.beam);
    }else{
        const y=type==='fallen_statue'?H*.42:H*.54;
        f.part(rock,0,y,0,w*.43,H*.27,d*.42,p.wall,[.05,.38,.22]);
        f.part(rock,0,H*.78,-d*.04,w*.31,H*.20,d*.30,p.shade,[.12,.2,.2]);
        for(const a of [-1,1]){
            f.ball(a*w*.13,H*.82,d*.24,.084,.070,.055,p.trim);
            f.part(cone,a*w*.19,H*.90,0,.13,H*.18,.13,p.accent,[0,0,a*.24]);
            f.part(chip,a*w*.37,H*.31,d*.20,w*.17,.23,d*.18,p.trim,[.15,.35*a,0]);
            f.ball(a*w*.28,.37,d*.34,.16,.10,.15,'#71985f');
        }
        f.box(0,.74,d*.37,w*.58,.11,.10,p.trim);
        pictogram(f.face(0,d*.39),0,.53,.19,.06,p.sign,p.trim,p.beam);
    }
}
function teaCart(k,o,p){
    const f=vehicleFrame(k,o),w=f.wide,d=f.long,H=o.h-f.ground;
    cartBase(f,'#a56d55',.30);
    f.box(0,.94,0,w*.91,.48,d*.86,p.wall);
    for(const a of [-1,1]){
        f.box(a*w*.40,H*.58,-d*.14,.09,H*.67,.10,p.beam);
        f.box(a*w*.44,.94,0,.08,.32,d*.80,p.accent);
    }
    f.box(0,H*.64,-d*.16,w*.80,H*.43,.22,p.beam);
    f.box(0,H*.70,-d*.01,w*.77,H*.30,.12,p.wall);
    for(let j=0;j<6;j++)f.box((j-2.5)*w*.12,H*.70,-d*.085,.04,H*.30,.045,p.accent);
    f.part(hip,0,H-.14,-d*.07,w*.96,.36,d*.71,p.roof);
    f.box(0,H-.28,-d*.07,w+.12,.10,d*.80,p.beam);
    for(let j=0;j<4;j++){
        const u=(j-1.5)*w*.19;
        f.part(cylinder,u,1.27,d*.25,.095,.22,.095,k.choose(['#a7755f','#7ea29d','#d6bd8e']));
        f.part(cylinder,u,1.39,d*.25,.075,.055,.075,p.trim);
    }
    f.part(cylinder,w*.32,H*.63,d*.19,.10,.22,.10,p.glow,[0,0,0],'light');
}
function decorateCover(k,o,p,kind,roomKind){
    switch(kind){
        case 'flower_cart':return flowerCart(k,o,p,false);
        case 'produce_stall':return flowerCart(k,o,p,true);
        case 'baggage_cart':return baggageSled(k,o,p,false);
        case 'loaded_sled':return baggageSled(k,o,p,true);
        case 'ticket_island':return ticketIsland(k,o,p);
        case 'taxi':return taxi(k,o);
        case 'boat_cradle':return cradleBoat(k,o,p,false);
        case 'fish_cart':return cradleBoat(k,o,p,true);
        case 'mine_cart':return mineMachine(k,o,p,false);
        case 'forge_battery':return mineMachine(k,o,p,true);
        case 'mushroom_cluster':return fungalCluster(k,o,p,false);
        case 'crystal_garden':return fungalCluster(k,o,p,true);
        case 'tractor':return tractor(k,o,p,false);
        case 'irrigation_rig':return tractor(k,o,p,true);
        case 'hay_wagon':return hayWagon(k,o,p);
        case 'forklift':case 'cargo_truck':case 'cargo_tug':return cargoVehicle(k,o,p,kind);
        case 'fallen_statue':case 'ritual_statue':case 'shrine_brazier':case 'lotus_screen':return templeStreetCover(k,o,p,kind);
        case 'tea_cart':return teaCart(k,o,p);
        case 'crate':return crates(k,o,p,p.style==='metal');
        case 'cabinet':return cabinet(k,o,p,false);
        case 'shelf':return cabinet(k,o,p,true);
        case 'counter':case 'table':return counter(k,o,p,roomKind,kind==='table');
        case 'planter':return planter(k,o,p);
        case 'barrel':case 'urn':case 'well':return barrel(k,o,p,kind);
        case 'hay':return hay(k,o,p);
        case 'bench':return bench(k,o,p);
        case 'pillar':case 'altar':case 'stone':case 'rock':return stoneCover(k,o,p,kind);
        case 'screen':return screen(k,o,p);
        case 'stove':case 'furnace':case 'anvil':case 'console':case 'power':case 'kiosk':return machine(k,o,p,kind);
        case 'container':return container(k,o,p);
        case 'crystal':case 'ore':case 'fungus':return organicCover(k,o,p,kind);
        case 'boat':return boat(k,o,p);
        case 'plant_rack':return plantRack(k,o,p);
        case 'stall':return marketStall(k,o,p);
        case 'ski_rack':return skiRack(k,o,p);
        case 'net_rack':return netRack(k,o,p);
        case 'statue':return statue(k,o,p);
        case 'pipe_rack':return pipeRack(k,o,p);
        case 'stem':return stemCover(k,o,p);
        case 'hay_stack':return hayStack(k,o,p);
        default:throw new Error('Unknown cover '+kind);
    }
}

function ropeCoil(k,f,u,y,depth,r,tone){
    const q=f.p(u,y,depth);
    for(let j=0;j<3;j++){
        const radius=r*(.80+j*.09);
        for(let i=0;i<11;i++){
            const a=i*TAU/11,b=(i+1)*TAU/11;
            f.rod(u+Math.cos(a)*radius,y+Math.sin(a)*radius,u+Math.cos(b)*radius,y+Math.sin(b)*radius,depth+j*.014,.016,tone);
        }
    }
}
function wallGoods(k,f,u,y,p,kind){
    f.box(u,y,.12,1.06,.075,.24,p.beam);
    for(const a of [-1,1])f.rod(u+a*.39,y,u+a*.39,y-.22,.13,.035,p.trim);
    for(let j=0;j<4;j++){
        const x=u-.37+j*.25,point=f.p(x,y+.14,.18);
        if(kind==='bakery'){
            k.ball(point,[.102,.105,.19],k.choose(['#d3a05d','#e5ba74','#d8a96b']));
        }else if(kind==='greenhouse'){
            k.part(cylinder,point,[.09,.20,.09],k.choose(['#a66f4e','#b58c61']));
            const pp=f.p(x,y+.30,.18);
            for(let j=0;j<3;j++)k.ball([pp[0]+.045*Math.cos(j*2.1),pp[1]+.04*j,pp[2]+.05*Math.sin(j*2.1)],[.075,.09,.075],'#81b65c');
        }else{
            k.part(cylinder,point,[.092,.24,.092],k.choose(['#bb8754','#77a09b','#d5bb85','#b8816a']));
            k.part(cylinder,f.p(x,y+.27,.18),[.072,.045,.072],p.trim);
        }
    }
}
function hangingHerbs(k,f,u,y){
    for(let i=0;i<5;i++){
        const x=u+(i-2)*.13,h=.28+(i%3)*.045;
        f.rod(x,y,x,y-h,.12,.013,'#8b784c');
        for(let j=0;j<3;j++){
            const point=f.p(x+(j%2?.046:-.040),y-h+.043*j,.14);
            k.ball(point,[.055,.09,.05],k.choose(['#739b56','#9ab568','#b8a56a']),[.22,0,.3]);
        }
    }
}
function fixtureWall(k,room,p,side,seg,index){
    const f=panelFaces(k,room,side)[1][0],width=seg.b-seg.a;
    const u=-(seg.a+seg.b)/2,kind=room.kind;
    const variant=(index+Math.round(Math.abs(room.x+room.z)))%3;
    const y=1.67+variant*.19;
    if(['bakery','workshop','greenhouse','market','cistern','farmshop','barn','teahouse'].includes(kind)){
        if(variant!==2){
            wallGoods(k,f,u,y,p,kind);
            if(index%2===0)f.box(u,y-.40,.064,.65,.35,.045,p.wall);
        }else if(kind==='market'||kind==='cistern'||kind==='teahouse'){
            const c=kind==='teahouse'?'#bd8a79':'#af7154';
            f.box(u,y,.049,.92,1.04,.06,c);
            for(let j=0;j<7;j++)f.box(u,y-.43+j*.145,.077,.86,.070,.025,k.choose([p.trim,p.accent,'#cf9d61']));
            for(const a of [-1,1])f.box(u+a*.43,y,.10,.045,1.05,.038,p.trim);
        }else if(kind==='barn'||kind==='farmshop'||kind==='workshop'){
            const wood='#9d7753';
            for(const a of [-1,1]){
                f.rod(u+a*.20,y-.62,u+a*.25,y+.51,.14,.027,wood);
                f.box(u+a*.25,y+.55,.18,.18,.13,.07,p.trim);
                if(a>0)for(let j=-1;j<=1;j++)f.rod(u+a*.25+j*.06,y-.68,u+a*.25+j*.06,y-.46,.17,.012,p.beam);
                else f.box(u+a*.19,y-.67,.18,.22,.27,.08,p.beam);
            }
        }else{
            hangingHerbs(k,f,u,y+.44);
            if(kind==='greenhouse'){
                f.rod(u-.48,y+.46,u+.48,y+.46,.15,.032,p.beam);
                for(const x of [-.33,.33])k.part(cylinder,f.p(u+x,y-.06,.17),[.15,.27,.15],p.shade);
            }
        }
    }else if(['alpine','lodge'].includes(kind)){
        if(variant===1){
            f.box(u,y,.10,.78,.91,.085,p.beam);
            f.box(u,y,.158,.64,.76,.034,'#c3bba5');
            for(let i=0;i<5;i++)f.rod(u-.26+i*.12,y-.28,u-.18+i*.12,y+.21,.19,.013,'#7993a0');
            pictogram(f,u,y+.07,.23,.206,'mountain',p.trim,p.shade);
        }else{
            for(const a of [-1,1]){
                f.box(u+a*.18,y,.09,.113,1.42,.085,a<0?'#98b7c0':'#c29b7b',a*.12);
                f.box(u+a*.18,y-.04,.145,.17,.20,.06,p.beam);
                f.rod(u+a*.36,y-.67,u+a*.32,y+.64,.15,.021,p.trim);
            }
            f.box(u,y+.56,.12,.79,.07,.19,p.beam);
        }
    }else if(['terminal','substation','garage','warehouse','ship','forge','mine'].includes(kind)){
        const hot=kind==='forge'||kind==='mine';
        if(variant===0){
            f.box(u,y,.075,.88,.75,.095,p.beam);
            f.box(u,y+.11,.135,.68,.35,.044,hot?p.trim:p.accent,0,hot?'solid':'light');
            for(let i=0;i<4;i++)f.box(u-.23+i*.14,y+.11,.165,.045,.20,.02,p.beam);
            for(let i=0;i<3;i++)f.disc(u-.18+i*.18,y-.24,.15,.045,.045,k.choose(['#e3ad74','#84d6c5','#d8a0b2']),'light');
        }else if(variant===1){
            for(const a of [-1,1]){
                f.rod(u+a*.26,y-.65,u+a*.26,y+.71,.15,.070,a<0?p.accent:p.trim);
                f.box(u+a*.26,y-.42,.18,.20,.10,.20,p.beam);
                f.box(u+a*.26,y+.49,.18,.20,.10,.20,p.beam);
            }
            f.rod(u-.37,y+.63,u+.39,y+.63,.15,.061,p.beam);
            f.disc(u,y+.04,.22,.16,.16,p.trim);
            f.ring(u,y+.04,.245,.20,.20,p.accent);
            for(let j=0;j<4;j++){const a=j*TAU/4;f.rod(u,y+.04,u+.17*Math.cos(a),y+.04+.17*Math.sin(a),.25,.019,p.beam);}
        }else{
            f.box(u,y,.064,.92,.75,.09,p.shade);
            for(let j=0;j<7;j++)f.box(u,y-.28+j*.092,.13,.80,.045,.055,p.beam);
            f.box(u,y+.42,.14,.93,.08,.10,p.trim);
            if(kind==='ship')pictogram(f,u,y+.78,.18,.10,'anchor',p.trim,p.beam);
        }
    }else if(['fishmarket','boatyard'].includes(kind)){
        if(variant===0){
            ropeCoil(k,f,u,y,.155,.32,'#b6a184');
            ropeCoil(k,f,u-.25,y-.43,.12,.20,'#c4b28f');
            f.disc(u+.31,y+.29,.17,.085,.085,'#b86b53');
        }else if(variant===1){
            for(let j=0;j<6;j++){
                const x=u-.43+j*.17;
                f.rod(x,y-.46,Math.min(u+.46,x+.24),y+.45,.10,.014,'#ae9e7e');
                f.rod(x,y+.45,Math.max(u-.46,x-.24),y-.46,.10,.014,'#d0bf94');
            }
            f.rod(u-.48,y+.49,u+.48,y+.49,.11,.035,p.beam);
        }else{
            for(const a of [-1,1]){
                f.rod(u+a*.22,y-.60,u+a*.30,y+.70,.14,.035,p.trim);
                f.box(u+a*.29,y-.64,.17,.23,.40,.055,p.accent,a*.13);
            }
            f.ring(u,y+.09,.17,.21,.21,'#d9c9a2');
        }
    }else if(['temple','cloister'].includes(kind)){
        if(variant===0){
            f.box(u,y,.041,.69,.86,.08,p.shade);
            pictogram(f,u,y,.28,.09,p.sign,p.trim,p.beam);
            for(const a of [-1,1])f.tri(u+a*.30,y+.29,.11,.14,.17,p.accent,0);
        }else{
            let x=u-.12,top=y+.64;
            for(let j=0;j<8;j++){
                const yy=top-j*.18,xx=x+.12*Math.sin(j*1.4);
                f.rod(x,yy+.18,xx,yy,.115,.024,'#638a55');
                const pp=f.p(xx+(j%2?.10:-.10),yy,.16);
                k.ball(pp,[.13,.065,.10],k.choose(['#58955f','#87aa63','#6c9b5a']),[.3,j,.4]);
                x=xx;
            }
        }
    }else if(['grotto','mycelium'].includes(kind)){
        for(let i=0;i<4;i++){
            const x=u-.30+i*.20,h=.12+(i%3)*.13,point=f.p(x,y-h,.14);
            k.part(chip,point,[.16,.25,.12],k.choose([p.accent,p.trim,p.roof]),[.10,i,.20]);
            k.ball(f.p(x,y-h+.17,.20),[.066,.10,.07],p.glow,[0,0,0],'light');
        }
        for(let j=0;j<5;j++)f.rod(u+.25,y+j*.10,u+.31*Math.sin(j*1.5),y+.13+j*.10,.10,.014,p.accent);
    }else if(['pavilion','shrine','archive'].includes(kind)){
        if(variant===1){
            f.box(u,y,.060,.73,1.13,.065,p.trim);
            f.box(u,y,.10,.55,.87,.032,p.wall);
            pictogram(f,u,y,.24,.133,p.sign,p.accent,p.shade);
            f.box(u,y-.54,.14,.80,.06,.1,p.beam);
        }else{
            for(const a of [-1,1]){
                const x=u+a*.27,pp=f.p(x,y+.27,.16);
                k.rod(f.p(x,y+.57,.14),pp,.018,p.beam);
                k.part(cylinder,pp,[.112,.28,.112],p.glow,[0,0,0],'light');
                k.part(cylinder,f.p(x,y+.43,.16),[.134,.055,.134],p.accent);
                k.part(cylinder,f.p(x,y+.10,.16),[.134,.06,.134],p.accent);
                k.rod(f.p(x,y+.07,.16),f.p(x,y-.10,.16),.016,p.beam);
            }
        }
    }
}
function themedWalls(k,room,p){
    for(const side of edges){
        const plan=room.sides[side];if(!plan)continue;
        let index=0;
        for(const seg of plan.walls){
            if(seg.h<3.2||seg.b-seg.a<.95)continue;
            fixtureWall(k,room,p,side,seg,index++);
        }
        // Fabric valances and timber overhangs use the space above openings
        // instead of adding obstacles to their clear approach.
        for(const opening of plan.openings){
            if(opening.kind!=='door')continue;
            const f=panelFaces(k,room,side)[1][0],width=opening.b-opening.a,mid=-(opening.a+opening.b)/2;
            if(['market','teahouse','pavilion','shrine','fishmarket'].includes(room.kind)){
                for(let i=0;i<Math.ceil(width/.32);i++){
                    const u=mid-width/2+(i+.5)*width/Math.ceil(width/.32);
                    f.box(u,opening.top+.12,.14,width/Math.ceil(width/.32),.20,.10,i%2?p.accent:p.trim);
                }
            }
        }
    }
}

// Street-facing architectural detail. All fixtures are wall mounted;
 // their thin relief is already in the shadow of an actual wall collider.
function exteriorFacade(k,room,p){
    const kind=room.kind;
    for(const side of edges){
        const plan=room.sides[side];if(!plan)continue;
        const f=panelFaces(k,room,side)[0][0];
        const exposed=u=>!(room.shared?.[side]??[]).some(s=>u>s.a-.16&&u<s.b+.16);
        for(const window of plan.openings.filter(o=>o.kind==='window')){
            const u=(window.a+window.b)/2,w=window.b-window.a;
            if(!exposed(u))continue;
            if(['bakery','workshop','greenhouse','fishmarket','teahouse','pavilion','shrine','archive'].includes(kind)){
                const y=window.bottom-.10;
                f.box(u,y,.23,w*.86,.22,.36,kind==='bakery'?'#9e7154':kind==='fishmarket'?'#76948c':p.beam);
                f.box(u,y+.12,.22,w*.74,.045,.26,'#756748');
                if(!['fishmarket','workshop'].includes(kind)){
                    for(let j=0;j<Math.floor(w/.24);j++){
                        const x=u-w*.35+j*.24,pp=f.p(x,y+.15,.25);
                        k.ball(pp,[.10,.10,.12],k.choose(['#78a357','#94b562','#689a58']));
                        const flower=f.p(x,y+.17,.24);
                        miniFlower(k,flower[0],flower[2],flower[1],k.choose(['#f1b569','#ef9490','#f2d3e0','#f5d992']),.12);
                    }
                }else{
                    for(let j=0;j<3;j++)f.disc(u+(j-1)*w*.24,y+.03,.43,.07,.07,p.trim);
                }
            }
            if(['bakery','market','cistern','fishmarket'].includes(kind)){
                const count=Math.max(4,Math.floor(w/.24));
                for(let j=0;j<count;j++){
                    const x=u-w*.56+(j+.5)*w*1.12/count,c=j%2?p.accent:p.trim;
                    f.box(x,window.top+.26,.24,w*1.12/count+.015,.08,.59,c,0);
                    f.tri(x,window.top+.13,.54,w*1.12/count,.21,c,PI);
                }
            }
            if(['alpine','lodge'].includes(kind)){
                f.box(u,window.top+.25,.17,w+.18,.10,.38,'#e4f0f3');
                for(let j=0;j<5;j++){
                    const q=f.p(u-w*.39+j*w*.19,window.top+.13,.32);
                    k.part(cone,q,[.022,.20-(j%3)*.035,.022],'#b7d7e2',[PI,0,0]);
                }
            }
        }
        let index=0;
        for(const seg of plan.walls){
            const width=seg.b-seg.a,u=(seg.a+seg.b)/2;
            if(seg.h<3.2||width<.85||!exposed(u))continue;
            const variant=(index++ + Math.round(Math.abs(room.x-room.z)))%3;
            const y=1.50+variant*.15;
            if(['bakery','workshop','greenhouse','farmshop','barn'].includes(kind)){
                if(variant===0||kind==='bakery'){
                    f.rod(u-.31,.38,u-.31,Math.min(3.0,seg.h-.4),.08,.031,'#846e50');
                    f.rod(u+.31,.38,u+.31,Math.min(3.0,seg.h-.4),.08,.031,'#846e50');
                    for(let j=0;j<6;j++){
                        const yy=.52+j*.33;
                        f.rod(u-.31,yy,u+.31,yy,.095,.025,'#a38b60');
                        const xx=u+.19*Math.sin(j*1.8),q=f.p(xx,yy,.16);
                        for(let i=0;i<3;i++)k.ball([q[0]+.065*Math.cos(i*2.1),q[1]+.065*Math.sin(i*2.1),q[2]],[.082,.055,.060],k.choose(['#628f48','#89ad59','#79a354']));
                    }
                }else if(kind==='barn'||kind==='farmshop'){
                    for(const a of [-1,1]){
                        f.rod(u+a*.20,y-.72,u+a*.27,y+.60,.11,.029,'#9a7851');
                        f.box(u+a*.20,y-.67,.15,.18,.29,.065,p.beam);
                    }
                    pictogram(f,u,y+.85,.22,.10,'sun',p.trim,p.beam);
                }else{
                    f.box(u,y,.088,.67,.51,.12,p.beam);
                    pictogram(f,u,y,.24,.17,p.sign,p.trim,p.shade);
                }
            }else if(['market','cistern'].includes(kind)){
                f.box(u,y,.075,.69,.98,.06,'#b97958');
                for(let j=0;j<6;j++)f.box(u,y-.39+j*.16,.12,.63,.075,.035,k.choose([p.trim,p.accent,'#c8915e']));
                for(const a of [-1,1])f.box(u+a*.31,y,.14,.042,.97,.043,p.trim);
            }else if(['alpine','lodge'].includes(kind)){
                for(const a of [-1,1]){
                    f.box(u+a*.13,y,.11,.13,1.32,.08,a<0?'#9ab7c4':'#c2a078',a*.07);
                    f.box(u+a*.13,y-.13,.17,.16,.19,.06,p.beam);
                    f.rod(u+a*.31,y-.65,u+a*.30,y+.55,.12,.025,p.trim);
                }
            }else if(['terminal','substation','garage','warehouse','ship','forge','mine'].includes(kind)){
                if(variant===0){
                    f.box(u,y,.077,.65,.89,.10,p.beam);
                    f.box(u,y+.14,.15,.51,.34,.06,p.accent,0,'light');
                    for(let j=0;j<3;j++)f.box(u+(j-1)*.16,y+.14,.19,.05,.21,.025,p.beam);
                    f.box(u,y-.25,.15,.52,.08,.07,p.trim);
                }else if(variant===1){
                    for(const a of [-1,1]){
                        f.rod(u+a*.22,y-.65,u+a*.22,y+.75,.14,.047,p.trim);
                        f.box(u+a*.22,y+.58,.16,.15,.10,.15,p.beam);
                    }
                    f.rod(u-.32,y+.73,u+.32,y+.73,.14,.050,p.accent);
                }else{
                    f.box(u,y,.070,.65,.71,.10,p.shade);
                    for(let j=0;j<5;j++)f.box(u,y-.26+j*.13,.14,.54,.05,.04,p.beam);
                    if(kind==='ship'||kind==='warehouse')pictogram(f,u,y+.65,.21,.09,kind==='ship'?'anchor':'cargo',p.trim,p.beam);
                }
            }else if(['fishmarket','boatyard'].includes(kind)){
                if(variant===1){
                    f.ring(u,y,.15,.28,.28,'#d8c8a1');
                    for(const a of [-1,1])f.rod(u,y-.17,u+a*.20,y+.16,.15,.025,'#bd7859');
                }else if(variant===0){
                    ropeCoil(k,f,u,y,.14,.29,'#b7a58b');
                }else pictogram(f,u,y+.32,.29,.10,'anchor',p.trim,p.beam);
            }else if(['temple','cloister','grotto','mycelium'].includes(kind)){
                for(let j=0;j<7;j++){
                    const yy=2.7-j*.30,xx=u+.14*Math.sin(j*1.9),q=f.p(xx,yy,.13);
                    f.rod(u,yy+.15,xx,yy,.12,.025,kind==='mycelium'||kind==='grotto'?p.accent:'#658957');
                    k.ball(q,[.12,.055,.10],kind==='mycelium'||kind==='grotto'?p.glow:'#87a668',[.2,j,.4],kind==='mycelium'?'light':'solid');
                }
            }else if(['teahouse','pavilion','archive','shrine'].includes(kind)){
                const q=f.p(u,2.55,.19);
                k.part(cylinder,q,[.14,.32,.14],p.glow,[0,0,0],'light');
                k.part(cylinder,f.p(u,2.73,.18),[.17,.07,.17],p.beam);
                k.part(cylinder,f.p(u,2.36,.18),[.17,.065,.17],p.beam);
                pictogram(f,u,1.66,.24,.09,p.sign,p.trim,p.beam);
            }
        }
    }
}

function coverFloorAccent(k,o,p,kind){
    if(p.style==='metal'){
        for(let i=0;i<Math.max(3,Math.floor(o.w/.25));i++){
            const x=o.x-o.w/2+.12+i*.25;
            for(const a of [-1,1])k.ground(x,o.z+a*(o.d/2+.24),.18,.12,i%2?p.accent:p.beam,.23,.147);
        }
    }else if(kind==='market'||kind==='cistern'||kind==='teahouse'){
        const w=o.w+.32,d=o.d+.38;
        k.ground(o.x,o.z,w,d,'#af7658',0,.132);
        for(const a of [-1,1]){
            k.ground(o.x+a*w*.46,o.z,.11,d,p.trim,0,.141);
            k.ground(o.x,o.z+a*d*.46,w,.11,p.accent,0,.141);
        }
    }else if(kind==='temple'||kind==='cloister'||kind==='shrine'||kind==='archive'){
        // Sit between the rotated floor tiles (.134) and the trim (.142).
        k.ground(o.x,o.z,o.w+.24,o.d+.24,p.shade,0,.138);
        for(const a of [-1,1])k.ground(o.x+a*(o.w*.5+.10),o.z,.085,o.d+.18,p.trim,0,.142);
    }
}
function thresholdAccents(k,room,p){
    for(const e of room.entries){
        const end=Math.abs(e[1]-room.z)>room.d/2-.18;
        const inside=end?Math.sign(room.z-e[1]):Math.sign(room.x-e[0]);
        if(p.style==='metal'){
            for(let i=0;i<7;i++){
                const u=(i-3)*.34;
                const x=e[0]+(end?u:inside*.77),z=e[1]+(end?inside*.77:u);
                k.ground(x,z,end?.24:.43,end?.43:.24,i%2?p.accent:p.beam,0,.148);
            }
        }else{
            for(let i=0;i<5;i++){
                const u=(i-2)*.44;
                const x=e[0]+(end?u:inside*.51),z=e[1]+(end?inside*.51:u);
                k.ground(x,z,end?.39:.65,end?.65:.39,k.choose([p.trim,p.shade,p.floor[0]]),0,.148);
            }
        }
    }
}

function drawLandmark(k,l,p){
    const {x,z,w,d,h,kind}=l;
    const stone=kind==='ruin_arch',metal=['lift','gantry'].includes(kind),oriental=['torii','canal_gate'].includes(kind);
    const tone=stone?'#aaa98c':metal?(kind==='gantry'?'#b7a052':'#798a92'):oriental?'#a7624c':p.beam;
    for(const q of l.posts){
        k.box([q.x,.22,q.z],[q.w+.14,.44,q.d+.14],stone?'#a3a48b':p.shade);
        k.box([q.x,(q.h+.30)/2,q.z],[q.w,q.h-.30,q.d],tone);
        k.box([q.x,q.h-.18,q.z],[q.w+.20,.22,q.d+.20],p.trim);
        if(stone){
            for(let y=.7;y<q.h-.35;y+=.51)k.box([q.x,y,q.z],[q.w+.055,.07,q.d+.055],p.shade);
            for(let j=0;j<7;j++){
                const y=.7+j*.37,xx=q.x+.25*Math.sin(j*1.2);
                k.rod([q.x,y,q.z+.39],[xx,y+.40,q.z+.39],.022,'#6d995f');
                k.ball([xx+.13,y+.23,q.z+.41],[.13,.065,.10],'#82aa6e',[.2,0,.5]);
            }
        }
    }
    if(kind==='fabric'){
        for(let i=0,n=18;i<n;i++){
            const u=-w/2+(i+.5)*w/n,yy=h-.11+Math.abs(u)/w*.13;
            k.box([x+u,yy,z],[w/n+.018,.10,d+.35],['#c96e58','#e7be82','#6f9f9e','#dd9e5d'][i%4],[0,0,u>0?.027:-.027]);
            for(const s of [-1,1])face(k,x,z+s*(d/2+.18),s>0?0:PI).tri(u*s,yy-.15,.015,w/n+.02,.24,['#c96e58','#e7be82','#6f9f9e','#dd9e5d'][i%4],PI);
        }
        for(const a of [-1,1])k.rod([x-w/2,h-.25,z+a*d/2],[x+w/2,h-.25,z+a*d/2],.055,p.beam);
    }else if(kind==='trellis'){
        for(let i=0;i<14;i++){
            const xx=x-w/2+i*w/13;
            k.box([xx,h-.11,z],[.14,.23,d+.42],p.beam);
            for(let j=0;j<3;j++){
                const zz=z+(j-1)*d*.37;
                k.ball([xx,h+.05,zz],[.32,.16,.36],k.choose(['#86a65b','#729653','#9bb567']));
                for(let q=0;q<3;q++)k.ball([xx+(q-1)*.10,h-.16,zz+.08],[.045,.075,.047],'#e4bc67');
            }
        }
        for(const a of [-1,1])k.box([x,h-.20,z+a*d*.48],[w+.55,.25,.18],p.trim);
    }else if(kind==='ruin_arch'){
        for(let i=0;i<9;i++){
            const a=PI*i/8;
            const xx=x+Math.cos(a)*w*.51,yy=h-.14+Math.sin(a)*.91;
            k.part(rock,[xx,yy,z],[.53,.39,.43],k.choose([p.wall,p.trim,p.shade]),[0,.18*i,.18*(i-4)]);
        }
        k.box([x,h-.03,z],[w+.15,.37,.87],p.wall);
        for(let j=0;j<12;j++){
            const xx=x-w*.43+j*w*.078;
            k.box([xx,h+.20,z],[.47,.13,.96],k.choose([p.trim,p.shade]));
        }
        pictogram(face(k,x,z+.46),0,h+.10,.28,.06,'sun',p.trim,p.beam);
    }else if(oriental){
        k.box([x,h-.05,z],[w+.78,.30,.73],p.beam);
        k.box([x,h+.22,z],[w+1.1,.27,1.05],kind==='torii'?'#6b7970':'#528b88');
        for(const a of [-1,1]){
            k.rod([x+a*w*.48,h+.32,z],[x+a*(w*.57+.2),h+.63,z],.13,p.accent);
            k.ball([x+a*(w*.57+.2),h+.63,z],[.13,.11,.13],p.accent);
            const xx=x+a*w*.39;
            k.part(cylinder,[xx,h-.38,z],[.13,.29,.13],p.glow,[0,0,0],'light');
            k.part(cylinder,[xx,h-.56,z],[.16,.055,.16],p.beam);
        }
        k.box([x,h-.25,z+.16],[.64,.37,.32],p.accent);
        pictogram(face(k,x,z+.35),0,h-.25,.19,.05,p.sign,p.trim,p.beam);
    }else{
        k.box([x,h-.04,z],[w+.64,.45,d+.16],tone);
        for(const a of [-1,1]){
            k.rod([x+a*w*.50,h-1.15,z],[x+a*w*.36,h-.04,z],.078,p.trim);
        }
        if(kind==='lift'){
            for(const a of [-1,1])k.rod([x-w*.53,h+.47,z+a*.30],[x+w*.53,h+.47,z+a*.30],.033,'#536772');
            k.box([x-w*.20,h+.14,z],[1.40,.75,1.16],'#bb795f');
            k.box([x-w*.20,h+.27,z+.61],[1.13,.34,.09],'#a1bac8');
        }else if(kind==='gantry'){
            for(let i=0;i<8;i++){
                const xx=x-w/2+i*w/8;
                k.rod([xx,h-.18,z-.49],[xx+w/8,h+.15,z-.49],.058,'#d6bc73');
                k.rod([xx,h+.15,z+.49],[xx+w/8,h-.18,z+.49],.058,'#d6bc73');
            }
            k.box([x+w*.20,h+.32,z],[1.08,.40,.87],p.beam);
            k.rod([x+w*.20,h+.13,z],[x+w*.20,h-.57,z],.035,'#4d5a61');
            k.part(torus,[x+w*.20,h-.66,z],[.18,.19,.17],p.accent);
        }else{
            const pp=face(k,x,z+.56);
            pictogram(pp,0,h-.06,.25,.04,'anchor',p.trim,p.beam);
            for(const a of [-1,1]){
                k.part(torus,[x+a*w*.37,h-.38,z],[.16,.16,.16],p.trim);
                k.rod([x+a*w*.37,h-.22,z],[x+a*w*.37,h-.80,z],.019,p.beam);
            }
        }
    }
}

function freeDecoration(plan,x,z,r=.15){
    if(Math.abs(x)>plan.half[0]-.8||Math.abs(z)>23.2)return false;
    return !plan.rooms.some(o=>nearPoint(o,[x,z],r))&&!plan.obstacles.some(o=>nearPoint(o,[x,z],r));
}
function fern(k,x,z,y,size,tone){
    k.part(samambaia,[x,y,z],[size,size,size],tone,[0,direcao(x,z),0]);
}
function smallMushroom(k,x,z,size,p){
    if(!k.canPlant(x,z,size*.53))return;
    k.part(cylinder,[x,size*.44-.04,z],[size*.16,size*.88+.08,size*.16],p.trim);
    k.ball([x,size*.92,z],[size*.53,size*.27,size*.53],p.roof);
    k.ball([x+size*.12,size*1.12,z+.03],[size*.105,size*.055,size*.10],p.glow,[0,0,0],'light');
}
// Guardiões lays its own diagonal roads above the original street.
// Keep the sleepers and planks below even the lowest lane (y=.062).
function streetHeight(plan,y){
    return plan.garden?y-.04:y;
}
function paintTracks(k,plan,z,kind,p){
    for(let x=-22;x<22;x+=.75){
        if(!freeDecoration(plan,x,z,.40))continue;
        const c=kind==='neve'?'#94a1a0':kind==='vulcao'?'#6d5954':'#6f7f82';
        k.ground(x,z,.52,1.62,c,0,streetHeight(plan,.080));
        for(const a of [-1,1])k.ground(x,z+a*.60,.77,.08,p.trim,0,streetHeight(plan,.087));
    }
}
function gardenGround(k,plan,p){
    const {core,lanes,beds}=plan.garden;
    // Each road occupies its own layer even along a shared approach.
    const metallic=['neon','porto','vulcao'].includes(plan.id);
    const cold=['neve','fungos'].includes(plan.id);
    const hard=metallic||['ruinas','outono','canais'].includes(plan.id);
    for(const [lane,path] of lanes.entries()){
        const [gx,gz]=path[0];
        const {length,at,sample,strip}=lanePath(path);
        const height=.062+lane*.021;
        const tone=cold?(plan.id==='neve'?'#a8bccc':'#726588'):p.floor[0];
        const reach=length-2.35;
        strip(k,0,reach,-laneHalf,laneHalf,height,p.shade,true);
        strip(k,0,reach,-1.515,1.515,height+.004,tone);
        k.disc(gx,gz,gateRadius,gateRadius,p.shade,height+.006);
        k.disc(gx,gz,1.50,1.50,tone,height+.012,'trail');
        for(let t=2.38,n=0;t<reach-.65;t+=1.35,n++){
            const {dx,dz}=sample(t);
            const rotation=Math.atan2(dx,dz);
            for(const side of [-1,1]){
                const w=k.rand(.9,1.3);
                if(hard){
                    strip(k,t-.65,t+.65,side*.72-.705,side*.72+.705,height+.009,k.choose(p.floor));
                }else if(n%2===0||side===1){
                    const chip=cold?'#b7c8d1':k.choose([p.floor[1],p.floor[2],p.shade]);
                    k.ground(...at(t,side*k.rand(.48,1.01)),w*.45,k.rand(.16,.56),chip,rotation+k.rand(-.24,.24),height+.009);
                }
                if(n%2===0||metallic){
                    const half=metallic?.635:.475;
                    strip(k,t-half,t+half,side*1.57-.085,side*1.57+.085,height+.014,metallic?p.accent:p.trim,false,'ground');
                }
                const [x,z]=at(t,side*1.98);
                if(!freeDecoration(plan,x,z,.35)||beds.some(([a,b])=>Math.hypot(a-x,b-z)<1.33)||length-t<8)continue;
                if(plan.id==='fungos'&&n%3===1)smallMushroom(k,x,z,.36,p);
                else if(metallic&&n%3===0)k.ground(x,z,.28,.64,p.beam,rotation,.093);
                else if(!metallic&&!cold&&n%3===2){
                    fern(k,x,z,.025,.45,plan.id==='outono'?'#ad9b4b':'#689350');
                    if(n%2===0)miniFlower(k,x,z,.06,p.glow,.29);
                }
            }
        }
        for(let t=1;t<5;t+=1.3){
            const {dx,dz}=sample(t);
            for(const side of [-1,1])
                k.ground(...at(t,side*.34),.19,.83,p.trim,Math.atan2(dx,dz)-side*.99,height+.018);
        }
    }
    // The central paved apron has room to circle the broto, with smaller
    // prepared planting beds along the different approaches.
    k.disc(...core,apronRadius,apronRadius,p.shade,.148);
    k.disc(...core,3.52,3.52,p.floor[0],.151);
    k.disc(...core,2.12,2.12,p.accent,.155);
    k.disc(...core,1.98,1.98,p.floor[1],.158);
    k.disc(...core,1.46,1.46,p.shade,.161);
    for(let i=0;i<18;i++){
        const a=i*TAU/18;
        k.ground(core[0]+1.76*Math.sin(a),core[1]+1.76*Math.cos(a),.13,.27,p.trim,a,.162);
    }
    for(let i=0;i<12;i++){
        const a=i*TAU/12;
        k.ground(core[0]+3.18*Math.sin(a),core[1]+3.18*Math.cos(a),.35,.14,p.trim,a,.154);
    }
    for(const [x,z] of [gardenPoints(plan.garden)[2],...beds]){
        k.disc(x,z,bedRadius,bedRadius,p.shade,.163);
        k.disc(x,z,.76,.76,p.floor[1],.166);
        for(let i=0;i<6;i++){
            const a=i*TAU/6;
            k.ground(x+Math.sin(a)*.75,z+Math.cos(a)*.75,.21,.12,p.trim,a,.17);
        }
    }
}
// Plant clustered borders in the gaps between lanes. Test the full patch,
// including the outer leaves, against every junction and respawn approach.
function gardenBorders(k,plan,p){
    const rng=new Kit(3803),{core,lanes,beds,gates}=plan.garden;
    const clear=[...beds,...gates,...plan.pickups];
    const cold=plan.id==='neve',urban=plan.id==='neon',cave=plan.id==='fungos';
    const tones=urban?['#568d88','#69ab94']:['#669645','#92ad41','#a7bb5a'];
    function clump(x,z){
        if(!k.canPlant(x,z,.77)||!freeDecoration(plan,x,z,.8)
            ||clear.some(([a,b])=>Math.hypot(x-a,z-b)<1.68))return;
        clear.push([x,z]);
        const phase=direcao(x,z),tone=rng.choose(tones);
        if(cave)smallMushroom(k,x,z,.49,p);
        else if(cold||urban||phase%4>1){
            k.part(chip,[x,.057,z],[.42,.28,.28],cold?'#dce7ee':p.shade,[.28,phase,.13],'ground');
        }else fern(k,x,z,.026,.76,tone);
        for(let i=0;i<7;i++){
            const a=phase+2.4*i, d=rng.rand(.21,.53);
            const u=x+Math.sin(a)*d,v=z+Math.cos(a)*d;
            const size=rng.rand(.52,1.03);
            if(i===1||i===3){
                if(cave)smallMushroom(k,u,v,.23+size*.1,p);
                else if(cold||urban)k.part(chip,[u,.03,v],[.19,.14,.18],cold?'#acc2d4':p.beam,[.05,a,.2],'ground');
                else miniFlower(k,u,v,.028,rng.choose(['#ffeea6','#ff9874','#fff4da']),.26+.11*size);
            }else k.part(tufo,[u,-.04,v],[size,size*.82,size],
                cold?'#729ba0':cave?'#8b77a4':rng.choose(tones),[0,a,0],'ground');
        }
    }
    for(let i=0;i<22;i++){
        const a=TAU*i/22,d=rng.rand(4.49,5.28);
        clump(core[0]+d*Math.sin(a),core[1]+d*Math.cos(a));
    }
    for(const points of lanes){
        const {length,at}=lanePath(points);
        for(const side of [-1,1])for(let t=5;t<length-2;t+=rng.rand(3.1,6.2)){
            clump(...at(length-t,side*rng.rand(2.53,3.21)));
        }
    }
}

// Small details on the two strips behind the broto. Leave the retreat and
// respawn area walkable, with a clear view over the low verge.
function gardenVerge(k,plan,p){
    const side=Math.sign(plan.garden.core[0]);
    const clear=[...gardenPoints(plan.garden),...plan.pickups];
    for(const across of [true,false])for(let i=0;i<8;i++){
        const along=5.1+i*2.39+k.rand(-.4,.4),edge=k.rand(21.68,22.96);
        const x=side*(across?along:edge+plan.half[0]-24),z=across?edge:along;
        if(!freeDecoration(plan,x,z,.91)||clear.some(([a,b])=>Math.hypot(a-x,b-z)<1.95))continue;
        const turn=across?0:PI/2;
        if(['porto','neon','vulcao'].includes(plan.id)){
            k.ground(x,z,1.66,.82,p.shade,turn,.074);
            for(let j=-3;j<=3;j++){
                const dx=across?j*.208:0,dz=across?0:j*.208;
                k.ground(x+dx,z+dz,.094,.56,(i+j)%5?p.beam:p.accent,turn,.084);
            }
        }else if(plan.id==='fungos'){
            smallMushroom(k,x,z,.45,p);
            smallMushroom(k,x+.39,z-.29,.31,p);
        }else if(['neve','deserto','farol'].includes(plan.id)){
            const tone=plan.id==='neve'?'#e5f1f6':plan.id==='deserto'?'#bd8a59':'#98a39b';
            for(let j=0;j<4;j++)k.part(chip,[x+k.rand(-.46,.46),.056,z+k.rand(-.36,.36)],
                [.46,k.rand(.16,.39),.31],tone,[.06,k.rand(0,TAU),0],'ground');
            if(plan.id!=='neve')fern(k,x-.46,z+.17,.06,.64,'#7a984c');
        }else{
            if(!k.canPlant(x,z,.91))continue;
            fern(k,x,z,.03,.97,plan.id==='outono'?'#ac763a':'#608046');
            fern(k,x+.4,z-.21,.03,.71,'#8ca951');
            if(i%3!==0)miniFlower(k,x-.1,z,.08,plan.id==='fazenda'?'#ffbe45':p.glow,.43);
        }
    }
}
function farmFields(k,plan){
    // Keep the meadow out of the map's seeded placement and collision streams.
    const scatter=new Kit(73921);
    const tones=['#8cb441','#aac44a','#729d3c','#c5c952','#92ae3a'];
    const roads=caminhosDaFazenda.flatMap(([points,width])=>points.slice(1).map(([u,v],i)=>{
        const [x,z]=points[i],length=Math.hypot(u-x,v-z);
        return {x,z,dx:(u-x)/length,dz:(v-z)/length,length,width};
    }));
    const onRoad=(x,z)=>roads.some(road=>rayHit({x,z,w:road.width+.96,d:road.width+.96},road)!==Infinity);
    function patch(x,z,count){
        const tone=scatter.choose(tones);
        for(let i=0;i<Math.floor(count);i++){
            const a=scatter.rand(0,TAU),r=scatter.rand(.04,.64);
            const px=x+r*Math.cos(a),pz=z+r*Math.sin(a);
            if(!freeDecoration(plan,px,pz,.24))continue;
            if(onRoad(px,pz))continue;
            const s=scatter.rand(.52,1.13),h=scatter.rand(.32,.69)*(1-r*.51);
            k.part(tufo,[px,-.03,pz],[s,h,s],i%4?tone:scatter.choose(tones),
                [0,a,0],'ground');
        }
    }
    for(const [points,width] of caminhosDaFazenda){
        const {length,at}=lanePath(points);
        for(const side of [-1,1]){
            for(let t=.3;t<length;t+=scatter.rand(.73,2.08)){
                const [x,z]=at(t,side*(width*.5+scatter.rand(1.08,1.63)));
                patch(x,z,scatter.rand(3,9));
            }
        }
    }
    for(const side of [-1,1])for(let z=-2;z<4.4;z+=.74){
        patch(side*4.40,z,6);
    }
    for(let i=0;i<150;i++)patch(scatter.rand(-22,22),scatter.rand(-22,22),scatter.rand(3,7));

    // Join adjacent rows of soil, leaving the existing cover gaps open.
    for(const side of [-1,1])for(let x=5.1;x<17.5;x+=1.15){
        const xx=x*side,step=.76;
        let start;
        for(let z=-2;z<=6.5+step;z+=step){
            if(z>6.5||!freeDecoration(plan,xx,z,.39)||onRoad(xx,z)){
                if(start!==undefined){
                    k.part(leira(xx,start-step/2,z-step/2),[0,0,0],[1,1,1],'#ffffff',[0,0,0],'ground');
                    start=undefined;
                }
                continue;
            }
            start??=z;
            for(let i=0;i<2;i++){
                const px=xx+(i-.5)*.30;
                const a=direcao(px,z),s=1+.19*Math.sin(a);
                k.part(muda,[px,.014,z+.056*Math.cos(a)],[s,s,s],'#ffffff',[0,a,0]);
            }
        }
    }
}

function streetDecor(k,plan,p){
    const id=plan.id;
    // Fill the outer walls and yards with small in-scale detail while
    // retaining walkable cover routes and the original placement of objectives.
    for(const room of plan.rooms){
        for(const side of edges){
            const planned=room.sides[side];if(!planned)continue;
            for(const seg of planned.walls){
                if(seg.h<3.1||seg.b-seg.a<1.25)continue;
                const u=(seg.a+seg.b)/2,q=along(room,side,u,.52),x=q[0],z=q[1];
                if(!freeDecoration(plan,x,z,.23))continue;
                if(['vila','ruinas','fazenda','canais','outono','farol'].includes(id)){
                    const c=id==='outono'?'#b18954':'#739e56';
                    k.disc(x,z,.29,.22,'#94815c',.027);
                    fern(k,x,z,.03,.34,c);
                    if(id==='vila'||id==='canais')for(let i=0;i<3;i++)miniFlower(k,x+k.rand(-.18,.18),z+k.rand(-.16,.16),.04,k.choose(['#f5c871','#e4948f','#f0c5d1']),.15);
                    if(id==='ruinas')k.part(chip,[x,.11,z],[.17,.14,.16],p.trim,[.24,k.rand(0,TAU),0],'ground');
                }else if(id==='fungos'){
                    smallMushroom(k,x,z,.20,p);smallMushroom(k,x+.15,z-.10,.13,p);
                }else if(id==='neon'||id==='porto'||id==='vulcao'){
                    k.ground(x,z,.46,.53,p.shade,.12,.068);
                    for(let i=0;i<4;i++)k.ground(x-.16+i*.11,z,.048,.44,p.beam,.12,.074);
                }
            }
        }
    }
    for(let i=0;i<180;i++){
        const x=k.rand(-22,22),z=k.rand(-22,22);
        if(Math.abs(x)<2.4||!freeDecoration(plan,x,z,.31))continue;
        switch(id){
            case 'vila':
                if(i%2===0&&k.canPlant(x,z,.30)){k.disc(x,z,.30,.23,'#99b761',.011);fern(k,x,z,.03,.28,'#7aa34d');}
                break;
            case 'deserto':
                if(i%3===0){
                    k.ground(x,z,.52,.38,k.choose(['#c49c70','#ad8459','#e2b780']),k.rand(-.4,.4),.069);
                    for(let j=0;j<3;j++)k.ground(x+(j-1)*.12,z,.04,.30,p.accent,.20,.077);
                }
                break;
            case 'neve':
                if(i%2===0){
                    k.disc(x,z,.38,.23,'#d1e2e8',.044);
                    k.part(chip,[x,.08,z],[.17,.10,.20],'#e9f1ef',[0,k.rand(0,TAU),0],'ground');
                }
                break;
            case 'neon':
                if(i%2===0)k.ground(x,z,.12,k.rand(.35,.9),k.choose(['#6b809b','#856c9b','#64778f']),.25,.080);
                break;
            case 'farol':
                if(i%2===0){k.disc(x,z,.25,.22,'#b2ae91',.03);k.part(chip,[x,.08,z],[.14,.10,.14],'#a4a698',[0,k.rand(0,TAU),0],'ground');}
                break;
            case 'ruinas':
                k.disc(x,z,.32,.26,k.choose(['#7b9862','#829b72','#97ad75']),.019);
                if(i%2===0)fern(k,x,z,.035,.43,'#6e9d62');
                if(i%4===0)k.part(chip,[x+.20,.11,z],[.23,.13,.17],p.trim,[0,k.rand(0,TAU),0],'ground');
                break;
            case 'vulcao':
                if(i%2===0){
                    k.ground(x,z,.11,.49,'#b26f56',k.rand(0,TAU),.071);
                    k.ground(x+.05,z,.055,.22,'#ffb267',k.rand(0,TAU),.079);
                    k.part(chip,[x-.14,.10,z],[.13,.15,.16],'#5c5154',[0,k.rand(0,TAU),0],'ground');
                }
                break;
            case 'fungos':
                if(i%2===0){smallMushroom(k,x,z,.17,p);smallMushroom(k,x+.20,z,.13,p);k.disc(x,z,.29,.17,'#9786ab',.032);}
                break;
            case 'fazenda':
                if(i%2===0)fern(k,x,z,-.05,.48,'#91b34e');
                break;
            case 'canais':
                if(i%3===0)fern(k,x,z,.035,.27,'#759e72');
                break;
            case 'porto':
                if(i%3===0){k.ground(x,z,.51,.42,'#73817f',.09,.075);k.ground(x,z,.43,.035,'#b5b2a1',.09,.082);}
                break;
            case 'outono':
                for(let j=0;j<3;j++){
                    const xx=x+k.rand(-.18,.18),zz=z+k.rand(-.18,.18);
                    k.part(chip,[xx,.043,zz],[.09,.026,.13],k.choose(['#d69b50','#b77450','#dcb45d']),[.03,k.rand(0,TAU),.1],'ground');
                }
                if(i%4===0)fern(k,x,z,.035,.29,'#b3a063');
                break;
        }
    }
    if(id==='neve')paintTracks(k,plan,-5.6,'neve',p);
    if(id==='vulcao')paintTracks(k,plan,2.2,'vulcao',p);
    if(id==='porto')paintTracks(k,plan,-.7,'porto',p);
    if(id==='farol'){
        for(let z=-21;z<18;z+=.48)if(freeDecoration(plan,0,z,.34)){
            k.ground(0,z,3.1,.43,k.choose(['#b09b7d','#c0aa8b','#b5a185']),0,streetHeight(plan,.083));
            for(const a of [-1,1])k.disc(a*1.39,z,.019,.027,'#776e60',streetHeight(plan,.089));
        }
    }
    if(id==='canais'){
        const waterZ=-2.65,waterDepth=2.75;
        for(let x=-21.8;x<=21.8;x+=1.35){
            if(!freeDecoration(plan,x,waterZ,.40))continue;
            k.ground(x,waterZ,1.38,waterDepth,'#72a9aa',0,.085);
            for(const a of [-1,1])k.ground(x,waterZ+a*(waterDepth*.5+.045),1.38,.17,'#bbb99e',0,.096);
            if(Math.abs(x)>2.2&&Math.abs(x-10)>1.5&&Math.abs(x+10)>1.5&&k.rand()>.4){
                const zz=waterZ+k.rand(-.85,.85);
                k.disc(x,zz,.27,.235,'#78a676',.102);
                for(let j=0;j<5;j++){const a=j*TAU/5;k.ball([x+.07*Math.cos(a),.145,zz+.07*Math.sin(a)],[.052,.037,.045],'#e8b4cb');}
                k.ball([x,.17,zz],[.034,.026,.034],'#f1c87e');
            }
        }
        for(const x of [0,-10,10]){
            if(!freeDecoration(plan,x,waterZ,.45))continue;
            for(let z=waterZ-waterDepth*.62;z<=waterZ+waterDepth*.62;z+=.36)
                k.ground(x,z,x===0?3.5:2.20,.34,k.choose(['#b79b79','#c7ae8e','#b19b81']),0,.135);
            for(const a of [-1,1])k.ground(x+a*(x===0?1.62:1.0),waterZ,.12,waterDepth*1.28,p.beam,0,.142);
        }
    }
    if(id==='fazenda')farmFields(k,plan);
}

function animatedTacticalDetail(asset,plan){
    const id=plan.id,r=plan.rooms[0],p=palettes[r.kind];
    const dynamic=(origin,axis,speed,amplitude,bob,phase,build)=>{
        const kit=new Kit(1209+Math.round(phase*71));
        build(kit);
        kit.flush({add(geometry,matrix,material,motion){
            asset.add(geometry,matrix,material,{origin,axis,speed,amplitude,bob,phase,casts:false});
        }});
    };
    if(id==='vila'||id==='deserto'){
        // Small cloth pennants tied beside the principal market/bakery gate.
        for(const a of [-1,1]){
            const x=r.x+a*Math.min(3.7,r.w*.31),z=r.z+r.d/2+.36;
            dynamic([x,r.height+.04,z],[1,0,0],1.65,.20,0,a+1,k=>{
                for(let i=0;i<4;i++)k.box([0,-.12-i*.18,0],[.48,.18,.045],i%2?p.accent:p.trim);
                k.part(chip,[0,-.82,0],[.05,.07,.05],p.accent);
            });
        }
    }else if(id==='neve'){
        const l=plan.landmarks.find(l=>l.kind==='lift');
        if(l)dynamic([l.x+l.w*.19,l.h+.14,l.z],[0,0,1],.72,.064,0,1.0,k=>{
            k.box([0,-.09,0],[1.18,.67,1.05],'#d0a25c');
            k.box([0,.03,.55],[.96,.31,.08],'#9db9c7');
            k.rod([0,.24,0],[0,.58,0],.05,'#647883');
        });
    }else if(id==='neon'){
        for(const a of [-1,1])dynamic([r.x+a*r.w*.36,r.height-.45,r.z+r.d/2+.22],[0,1,0],.75,0,0,a+1,k=>{
            k.box([0,.04,0],[.36,.23,.31],p.glow,[0,0,0],'light');
            k.part(torus,[0,.04,0],[.25,.15,.25],p.accent,[0,0,0],'light');
        });
    }else if(id==='farol'){
        const l=plan.landmarks.find(l=>l.kind==='dock');
        if(l)for(const a of [-1,1])dynamic([l.x+a*l.w*.37,l.h-.14,l.z],[0,0,1],1.10,.19,0,a+1,k=>{
            k.rod([0,0,0],[0,-.42,0],.019,'#a99371');
            k.part(torus,[0,-.56,0],[.18,.18,.18],'#ca8c66');
            k.ball([0,-.56,0],[.10,.10,.10],'#d9c69d');
        });
    }else if(id==='ruinas'){
        const l=plan.landmarks.find(l=>l.kind==='ruin_arch');
        if(l)for(const a of [-1,1])dynamic([l.x+a*l.w*.40,l.h+.19,l.z+.40],[0,0,1],1.0,.11,0,a+1,k=>{
            for(let i=0;i<7;i++){
                const y=-.19*i,x=.05*Math.sin(i*1.6);
                k.ball([x,y,0],[.105,.063,.08],i%2?'#83ac67':'#62985b',[.2,i,.25]);
                k.rod([x,y,0],[0,y-.12,0],.018,'#648954');
            }
        });
    }else if(id==='vulcao'){
        const foundry=plan.rooms.find(r=>r.roof==='forge');
        for(let i=0;i<5;i++)dynamic([foundry.x+foundry.w*.24+(i%2)*.19,foundry.height+2.95+i*.24,foundry.z-foundry.d*.20],[0,0,0],1.7,0,.21,i*.8,k=>{
            k.part(chip,[0,0,0],[.072,.13,.072],i%2?'#ffaf65':'#ffdc89',[.2,i,.2],'light');
        });
    }else if(id==='fungos'){
        for(let i=0;i<6;i++){
            const a=i*TAU/6;
            dynamic([r.x+Math.cos(a)*r.w*.30,r.height-.22,r.z+Math.sin(a)*r.d*.32],[0,0,0],1.24,0,.46,i*.9,k=>{
                k.ball([0,0,0],[.058,.10,.058],p.glow,[0,0,0],'light');
            });
        }
    }else if(id==='fazenda'){
        const silo=plan.rooms.find(r=>r.roof==='silo');
        dynamic(vaneHub(silo),[0,1,0],.29,0,0,0,k=>{
            k.rod([-.42,0,0],[.42,0,0],.031,p.beam);
            k.part(cone,[.41,0,0],[.12,.26,.12],p.accent,[0,0,-PI/2]);
            k.box([-.35,0,0],[.22,.14,.07],p.trim);
        });
    }else if(id==='canais'){
        for(const a of [-1,1])dynamic([a*2.5,.18,-2.65],[0,0,0],1.6,0,.028,a+1,k=>{
            k.disc(0,0,.22,.18,'#78a77a',0);
            for(let j=0;j<6;j++){const a=j*TAU/6;k.ball([.08*Math.cos(a),.07,.08*Math.sin(a)],[.058,.036,.05],'#eab5cd');}
            k.ball([0,.11,0],[.045,.028,.045],'#edc777');
        });
    }else if(id==='porto'){
        dynamic([r.x-r.w*.25,r.height+3.56,r.z],[0,1,0],1.75,.24,0,0,k=>{
            for(let i=0;i<6;i++)k.box([.08+i*.13,-.15+(i%2)*.015,0],[.14,.28,.036],i%2?'#86b9b2':'#d1bb83');
        });
    }else if(id==='outono'){
        const l=plan.landmarks.find(l=>l.kind==='torii');
        if(l)for(const a of [-1,1])dynamic([l.x+a*l.w*.39,l.h-.30,l.z],[0,0,1],1.05,.14,0,a+1,k=>{
            k.rod([0,0,0],[0,-.24,0],.018,p.beam);
            k.part(cylinder,[0,-.38,0],[.115,.28,.115],p.glow,[0,0,0],'light');
            k.part(cylinder,[0,-.53,0],[.135,.055,.135],p.accent);
        });
    }
}

export function buildTacticalMeshes(asset,plan,saveCover=null) {
    const k=new Kit(Array.from(plan.id).reduce((n,c)=>n*37+c.charCodeAt(0),17191),null,plan.canPlant);
    // Read exactly the triangles submitted by each prop, including its
    // rotated parts, without running the seeded decoration code twice.
    const cover=(o,p,kind,roomKind)=>{
        const counts=saveCover && new Map([...k.batches].map(([key,b])=>[key,b.p.length]));
        decorateCover(k,o,p,kind,roomKind);
        if(saveCover){
            const points=[];
            for(const [key,batch] of k.batches){
                if(key==='ground')continue;
                for(let i=counts.get(key)??0;i<batch.p.length;i++)points.push(batch.p[i]);
            }
            saveCover(o.parts,points,kind);
        }
    };
    const lights=[];
    for(const room of plan.rooms){
        const original=palettes[room.kind];
        const p=plan.long?longPalette(room,original,plan.id):original;
        if(!room.solid)floor(k,room,p);
        drawWalls(k,room,p);
        roof(k,room,p);
        if(room.solid){
            longClosedFacade(k,room,p,plan.rail);
            continue;
        }
        fixtures(k,room,p,lights);
        themedWalls(k,room,p);
        exteriorFacade(k,room,p);
        if(plan.id==='vila'&&!room.base&&!room.gallery)varandas(k,room,p);
        thresholdAccents(k,room,p);
        for(const o of room.furniture){
            coverFloorAccent(k,o,p,room.kind);
            cover(o,p,o.type,room.kind);
        }
    }
    const p=palettes[plan.rooms[0].kind];
    for(const landmark of plan.landmarks)drawLandmark(k,landmark,p);
    if(!plan.long)streetDecor(k,plan,p);
    if(plan.garden)gardenGround(k,plan,p);
    if(plan.bases)stationFloor(k,plan,p);
    for(const o of plan.covers){
        if(signatureProfiles[o.kind]){
            k.ground(o.x,o.z,o.w*.96,o.d*.95,p.floor[0],0,.032);
            cover({...o,groundY:streetGround},p,o.kind,plan.rooms[0].kind);
        }else{
            k.box([o.x,.047,o.z],[o.w,.126,o.d],p.shade);
            cover(o,p,o.kind,plan.rooms[0].kind);
        }
    }
    if(!asset)return;
    if(plan.garden){
        gardenVerge(k,plan,p);
        gardenBorders(k,plan,p);
    }
    k.flush(asset,soloDoMapa(plan.id));
    if(!plan.long)animatedTacticalDetail(asset,plan);
    return lights;
}
