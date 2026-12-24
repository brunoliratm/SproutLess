// Distâncias em metros, intervalos e recargas em segundos.
export const MODES = [
  {id:'defesa', name:'Guardiões do broto', short:'Guardiões', goal:'Proteja o broto', text:'Defenda o broto de cinco ondas. Entre elas, escolha uma melhoria. Um chefe comanda a invasão final.', icon:'shield'},
  {id:'infinito', name:'Sobrevivência', short:'Sobrevivência', goal:'Sobreviva às ondas', text:'Aguente o máximo de ondas que conseguir. A cada três ondas, surge um chefe. Você só tem uma vida.', icon:'infinity'},
  {id:'conquista', name:'Conquista', short:'Conquista', goal:'Capture os 3 pontos', text:'Ocupe cada um dos três círculos por 10 segundos. Expulse os zumbis para avançar antes que os três minutos acabem.', icon:'flag'},
  {id:'chefes', name:'Caça aos chefes', short:'Caça aos chefes', goal:'Derrote os 3 chefes', text:'Enfrente os três líderes da horda, um de cada vez. Esquive-se das áreas de perigo e escolha melhorias nos intervalos.', icon:'skull'},
  {id:'colheita', name:'Colheita dourada', short:'Colheita', goal:'Entregue 15 sementes', text:'Recolha sementes dos zumbis derrotados e volte ao cesto. Você carrega até cinco por vez e tem três minutos.', icon:'seed'},
  {id:'escolta', name:'Escolta', short:'Escolta', goal:'Acompanhe o carrinho', text:'Leve o carrinho por três paradas em quatro minutos. Fique no círculo e elimine os zumbis que bloqueiam o caminho.', icon:'cart'},
  {id:'tempo', name:'Contra o tempo', short:'Contra o tempo', goal:'Elimine 50 zumbis', text:'Derrote 50 zumbis em 90 segundos. Cada eliminação com um tiro na cabeça devolve um segundo ao relógio.', icon:'clock'},
  {id:'treino', name:'Campo de treino', short:'Treino', goal:'Teste suas habilidades', text:'Experimente ataques e poderes sem perder vida ou gastar munição. Troque de alvo à vontade. Pause para sair.', icon:'target'},
  {id:'equipes', name:'Batalha 4 × 4', short:'Batalha 4 × 4', goal:'Marque 25 eliminações', text:'Escolha o lado. Você e três aliados enfrentam quatro adversários. Vence a equipe que fizer 25 eliminações ou liderar após quatro minutos.', icon:'skull',teams:true},
  {id:'dominio', name:'Domínio', short:'Domínio', goal:'Controle as bandeiras', text:'Dispute três bandeiras em equipes de quatro. Cada bandeira gera um ponto por segundo para quem a controla. A primeira equipe a marcar 150 vence.', icon:'flag',teams:true}
];
export const DIFFICULTIES = [
  {name:'Fácil', hp:.76, speed:.81, damage:.56, pace:1.23, score:.8},
  {name:'Normal', hp:1, speed:1, damage:1, pace:1, score:1},
  {name:'Difícil', hp:1.28, speed:1.16, damage:1.38, pace:.81, score:1.5}
];
export const PLANTS = [
  {id:'abacaxi',name:'Abacaxi',role:'Assalto',color:'#ffca38',hp:135,speed:6.6,ammo:32,reload:1.48,rate:.113,damage:24,spread:.013,kick:.65,weapon:'Semeadora',text:'Dispara sementes automáticas com boa precisão a média distância.',skill:'Coroa de espinhos',power:'Lança duas rajadas circulares de espinhos que atravessam os inimigos.',cool:11,icon:'burst'},
  {id:'pimenta',name:'Pimenta',role:'Incendiária',color:'#ff623e',hp:145,speed:7.2,ammo:60,reload:1.6,rate:.07,damage:14,spread:.12,kick:.28,weapon:'Bafo de dragão',text:'Um cone de fogo incendeia grupos a até 12 metros.',skill:'Chão em brasa',power:'Deixa um anel de fogo no chão por 7 segundos. Quem atravessa pega fogo.',cool:14,icon:'fire'},
  {id:'bambu',name:'Bambu',role:'Precisão',color:'#b2f057',hp:100,speed:6.4,ammo:7,reload:1.68,rate:.64,damage:132,spread:.004,kick:1.45,weapon:'Vara longa',text:'Disparos perfurantes. Use a mira telescópica para acertar várias cabeças em linha.',skill:'Corte de vento',power:'Por 7 segundos, atira duas vezes mais rápido e sem gastar munição.',cool:17,icon:'wind'},
  {id:'melancia',name:'Melancia',role:'Demolição',color:'#ff617e',hp:180,speed:5.65,ammo:6,reload:1.82,rate:.6,damage:118,spread:.009,kick:1.34,weapon:'Lança-polpa',text:'Bombas em arco explodem no impacto. Mire nos pés dos grupos.',skill:'Chuva de verão',power:'Bombardeia o ponto da mira com uma sequência de melancias explosivas.',cool:15,icon:'bomb'},
  {id:'lirio',name:'Lírio',role:'Controle',color:'#7adaff',hp:115,speed:6.7,ammo:26,reload:1.33,rate:.138,damage:27,spread:.014,kick:.52,weapon:'Agulha polar',text:'Os cristais desaceleram os zumbis e congelam o alvo a cada quatro acertos.',skill:'Frente fria',power:'Congela os inimigos em um raio de 14 metros. Chefes descongelam antes.',cool:13,icon:'snow'},
  {id:'caju',name:'Caju',role:'Corpo a corpo',color:'#ff9936',hp:160,speed:6.8,ammo:9,reload:1.65,rate:.57,damage:19,spread:.105,kick:1.4,weapon:'Quebra-castanha',text:'Espalha nove fragmentos por disparo. Chegue perto para concentrar o dano.',skill:'Castanha de ferro',power:'Arma uma mina no chão. Ela explode quando um inimigo se aproxima.',cool:8,icon:'bomb'},
  {id:'orquidea',name:'Orquídea',role:'Eletricista',color:'#e08bff',hp:105,speed:7.1,ammo:20,reload:1.53,rate:.2,damage:35,spread:.006,kick:.45,weapon:'Arco violeta',text:'Raios saltam entre até três inimigos próximos, perdendo força a cada salto.',skill:'Tempestade',power:'Raios atingem todos os inimigos a até 18 metros e os atordoam.',cool:14,icon:'bolt'},
  {id:'cacau',name:'Cacau',role:'Tanque',color:'#e59761',hp:205,speed:5.3,ammo:90,reload:2.15,rate:.066,damage:16,spread:.032,kick:.47,weapon:'Moedor',text:'Metralhadora de grãos. Mantenha o disparo para acelerar os canos.',skill:'Casca dura',power:'Ganha uma couraça que absorve até 150 de dano por 10 segundos.',cool:17,icon:'shield'},
  {id:'hortela',name:'Hortelã',role:'Curandeira',color:'#5ff3ba',hp:120,speed:7,ammo:25,reload:1.32,rate:.128,damage:22,spread:.011,kick:.48,weapon:'Gota de seiva',text:'Dispare cristais de seiva para recuperar parte do dano causado como vida.',skill:'Fonte de vida',power:'Restaura 70 de vida e cria um jardim que cura você e o broto por 8 segundos.',cool:16,icon:'health'},
  {id:'pitaya',name:'Pitaya',role:'Duelista',color:'#ff66ae',hp:110,speed:8,ammo:20,reload:1.13,rate:.207,damage:24,spread:.009,kick:.65,weapon:'Farpas gêmeas',text:'Atira dois espinhos por vez. Alta mobilidade e recarga rápida.',skill:'Passo fantasma',power:'Fica invisível e mais veloz por 5 segundos. Seus tiros causam 60% a mais de dano.',cool:15,icon:'wind'},
  {id:'cebola',name:'Cebola',role:'Alquimista',color:'#b990ff',hp:125,speed:6.35,ammo:12,reload:1.5,rate:.36,damage:54,spread:.014,kick:.84,weapon:'Chora-chora',text:'Frascos deixam poças de ácido que ferem e desaceleram a horda.',skill:'Névoa tóxica',power:'Cria uma nuvem ácida na mira por 9 segundos. Ela corrói armaduras e causa dano.',cool:15,icon:'flask'},
  {id:'milho',name:'Milho',role:'Rajada',color:'#ffe153',hp:130,speed:6.5,ammo:30,reload:1.5,rate:.345,damage:27,spread:.019,kick:.68,weapon:'Pipoqueira',text:'Cada aperto dispara uma rajada de três grãos. O último causa uma pequena explosão.',skill:'Pipoca doce',power:'Enche o carregador e faz todos os tiros explodirem por 7 segundos.',cool:16,icon:'burst'}
];
export const PLANT = Object.fromEntries(PLANTS.map(p=>[p.id,p]));
export const MODES_BY_ID=Object.fromEntries(MODES.map(m=>[m.id,m]));
export const FIGHTERS=[
  {id:'marujo',name:'Marujo',role:'Vanguarda',color:'#ffb873',hp:165,speed:6.85,ammo:8,reload:1.48,rate:.56,damage:18,spread:.099,kick:1.3,weapon:'Bacamarte',text:'Uma salva de oito projéteis, perfeita para a curta distância.',skill:'Maré alta',power:'Empurra os adversários próximos com uma onda que também os atordoa.',cool:11,icon:'wind'},
  {id:'cuspidor',name:'Babão',role:'Corrosivo',color:'#a7ff57',hp:135,speed:6.7,ammo:14,reload:1.48,rate:.33,damage:60,spread:.012,kick:.78,weapon:'Lança-lodo',text:'Despeja gosma corrosiva que causa dano contínuo e reduz a velocidade.',skill:'Sopa de lodo',power:'Recupera 90 de vida e espalha uma poça corrosiva ao seu redor.',cool:14,icon:'flask'},
  {id:'mergulhador',name:'Escafandro',role:'Precisão',color:'#6bdce6',hp:125,speed:6.1,ammo:6,reload:1.73,rate:.64,damage:116,spread:.004,kick:1.3,weapon:'Arpão de latão',text:'Lança arpões perfurantes. A mira telescópica ajuda nos disparos de longe.',skill:'Pesca pesada',power:'Puxa o inimigo na direção da mira e o imobiliza por 2 segundos.',cool:10,icon:'target'},
  {id:'geada',name:'Frio de Rachar',role:'Controle',color:'#84d9ff',hp:115,speed:6.7,ammo:25,reload:1.36,rate:.138,damage:26,spread:.012,kick:.57,weapon:'Cetro de geada',text:'Os cristais reduzem a velocidade. Quatro acertos congelam o adversário.',skill:'Granizo',power:'Cria uma tempestade no ponto de mira. Ela congela e fere quem entrar.',cool:15,icon:'snow'},
  {id:'roqueiro',name:'Ruído',role:'Suporte',color:'#ff77d9',hp:125,speed:7.3,ammo:22,reload:1.48,rate:.195,damage:33,spread:.009,kick:.57,weapon:'Guitarra elétrica',text:'As descargas saltam entre até três adversários próximos.',skill:'Pede bis!',power:'Durante 8 segundos, toda a sua equipe ganha velocidade e dispara mais rápido.',cool:18,icon:'bolt'},
  {id:'bomba',name:'Pavio Curto',role:'Demolição',color:'#ff855e',hp:145,speed:6.6,ammo:7,reload:1.8,rate:.56,damage:111,spread:.01,kick:1.28,weapon:'Lança-barris',text:'Atira barris explosivos em arco. Acerte o chão perto dos pés do alvo.',skill:'Festa surpresa',power:'Um barril gigante cai na mira e explode depois de um segundo.',cool:12,icon:'bomb'}
];
export const FIGHTER=Object.fromEntries(FIGHTERS.map(p=>[p.id,p]));
export function isUndead(config){return !!MODES_BY_ID[config.mode]?.teams&&config.side==='zombie'}
export function chosenHero(config){return isUndead(config)?FIGHTER[config.fighter]||FIGHTERS[0]:PLANT[config.plant]}

function enemy(id,name,role,hp,speed,damage,height,radius,info,extras={}) {
  return {id,name,role,hp,speed,damage,height,radius,info,range:1.6,interval:1.35,windup:.38,...extras};
}
export const ZOMBIES=[
  enemy('marujo','Marujo','Linha de frente',76,2.45,12,1.95,.44,'Avança com o remo em punho. Mantenha distância e mire acima do nariz.'),
  enemy('sprinter','Patinador','Velocista',50,4.9,9,1.6,.39,'Rápido e frágil. Desvie para o lado quando ele se aproximar.',{interval:1.1,windup:.23}),
  enemy('cuspidor','Babão','Atirador',70,2.2,12,1.9,.44,'Cospe gosma roxa de longe. Use paredes como cobertura.',{range:15,interval:2.8,windup:.61,shot:'slime'}),
  enemy('escudo','Barricada','Blindado',150,1.86,19,2.12,.54,'Sua placa metálica reduz o dano frontal no corpo. Mire na cabeça ou nas costas.'),
  enemy('bruto','Estivador','Tanque',260,1.94,26,2.7,.72,'Luvas enormes e um soco pesado. Aproveite a preparação lenta para escapar.',{range:2.28,interval:1.85,windup:.71}),
  enemy('bomba','Pavio Curto','Explosivo',66,3.75,36,1.65,.45,'Acende o pavio quando chega perto. Fuja do círculo e a explosão atingirá outros zumbis.',{range:2.45,windup:.94}),
  enemy('medico','Dr. Sutura','Curandeiro',92,2.45,10,1.94,.43,'Restaura a vida de companheiros próximos em pulsos verdes. Priorize este alvo.'),
  enemy('morcego','Asa Torta','Voador',56,3.9,10,1.15,.42,'Sobrevoa caixas e cospe do alto. Olhe para cima ao ouvir o disparo.',{range:8.5,interval:2.2,windup:.42,shot:'bat',fly:true}),
  enemy('mergulhador','Escafandro','Artilheiro',140,1.75,22,2.05,.5,'Seu arpão é rápido. Quando vir o aviso laranja, corra de lado.',{range:21,interval:3.35,windup:.85,shot:'harpoon'}),
  enemy('roqueiro','Ruído','Incentivador',106,2.28,13,2,.47,'A guitarra acelera os aliados próximos. Elimine o músico antes que a banda chegue.'),
  enemy('ninja','Sombra','Emboscada',84,3.4,16,1.85,.43,'Avança de uma vez quando está com você na mira. Use o impulso para desviar.',{interval:1.14,windup:.26}),
  enemy('geada','Frio de Rachar','Feiticeiro',90,2.25,13,2.04,.48,'As bolas de gelo diminuem sua velocidade por alguns segundos.',{range:16,interval:2.9,windup:.68,shot:'ice'}),
  enemy('mineiro','Broca','Escavador',95,2.95,17,1.83,.46,'Mergulha no chão e reaparece perto do alvo. A poeira anuncia a chegada.'),
  enemy('capitao','Capitão Breu','Invocador',175,2.05,19,2.25,.5,'Chama novos marujos para o combate. Interrompa os reforços derrotando o capitão.',{range:1.9}),
  enemy('almirante','Almirante Abissal','Chefe',1580,1.85,22,3.7,.92,'Dispara salvas de canhão e convoca marujos. Passe pelas lacunas entre os tiros.',{boss:true,range:17,interval:2.85,windup:.8,shot:'cannon'}),
  enemy('sucata','Titã de Sucata','Chefe',2090,2.2,32,4,1.02,'Salta sobre a posição marcada e esmaga tudo ao pousar. Saia do círculo vermelho.',{boss:true,range:3,interval:1.8,windup:.72}),
  enemy('matriarca','Rainha de Vidro','Chefe',2320,2.05,20,3.6,.92,'Invoca cristais, dispara gelo em leque e chama criaturas aladas. Mantenha-se em movimento.',{boss:true,range:16,interval:2.6,windup:.85,shot:'crystal'})
];
export const ZOMBIE=Object.fromEntries(ZOMBIES.map(z=>[z.id,z]));
export const BOSSES=ZOMBIES.filter(z=>z.boss).map(z=>z.id);
export const PERKS=[
  {id:'damage',name:'Adubo turbo',text:'Mais 22% de dano com a arma principal.',icon:'bolt',color:'#ffce45'},
  {id:'health',name:'Raízes fortes',text:'Ganhe 40 de vida máxima e recupere toda a vida.',icon:'health',color:'#73e886'},
  {id:'reload',name:'Brotação rápida',text:'Recargas 25% mais rápidas e 20% mais munição.',icon:'reload',color:'#6bdcff'},
  {id:'power',name:'Fotossíntese',text:'Reduz em 25% o tempo de espera do poder e do impulso.',icon:'sun',color:'#ffaf54'},
  {id:'steal',name:'Seiva doce',text:'Recupere 6 de vida a cada eliminação.',icon:'drop',color:'#f887b0'},
  {id:'turret',name:'Guarda extra',text:'Seu sentinela recarrega 35% mais rápido e dura mais 4 segundos.',icon:'sprout',color:'#b2f057'},
  {id:'boots',name:'Folhas ao vento',text:'Ganhe 15% de velocidade e um escudo de 50 pontos a cada onda.',icon:'wind',color:'#dc99ff'},
  {id:'repair',name:'Enxerto',text:'Restaure 120 de vida do broto e aumente sua vida máxima em 80.',icon:'shield',color:'#62e2bc'}
];
