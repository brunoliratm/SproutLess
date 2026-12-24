// Valores do elenco nativo. Intervalo em segundos, tamanho em metros.
function hero(id,name,role,color,hp,speed,ammo,reload,rate,damage,spread,kick,weapon,text,skill,power,cool,icon){
 return {id,name,role,color,hp,speed,ammo,reload,rate,damage,spread,kick,weapon,text,skill,power,cool,icon};
}
export const plants=[
 hero('maracuja','Maracujá','Controle','#d59bff',120,6.9,27,1.45,.406,23,.014,.49,
  'Trio de néctar','Três dardos por rajada. Seis acertos consecutivos deixam o alvo sonolento.',
  'Boa noite','Espalha pólen na área da mira. Os inimigos param por alguns instantes.',15,'wind'),
 hero('coco','Coco','Defesa','#f1bd75',210,5.25,5,2.15,.69,128,.008,1.55,
  'Casca de canhão','Lança cocos pesados em arco. O impacto direto causa dano extra.',
  'Palmeira de ferro','Ganha 110 de escudo por oito segundos e empurra os rivais próximos.',17,'shield'),
 hero('lavanda','Lavanda','Suporte','#cb95ff',115,7.05,28,1.31,.143,24,.016,.49,
  'Buquê lilás','Acertos enviam uma pequena dose de cura ao aliado ferido mais próximo.',
  'Brisa da serra','Cura você e aliados próximos. Deixa uma área de cura por seis segundos.',14,'health'),
 hero('vitoria','Vitória-régia','Proteção','#6cf0ca',175,5.85,12,1.74,.35,68,.009,.91,
  'Folha cortante','Uma lâmina larga atravessa os adversários que estiverem alinhados.',
  'Manto do lago','Concede um escudo temporário a você e aos aliados próximos. Dura dez segundos.',18,'shield'),
 hero('bananeira','Bananeira','Artilharia','#ffd65e',148,6.4,9,1.74,.451,74,.016,.91,
  'Cacho curvo','Frutos com trajetória curva explodem ao atingir um obstáculo ou um adversário.',
  'Pista de cascas','Cobre a área da mira por oito segundos. As cascas retardam e derrubam os rivais.',13,'dash'),
 hero('dioneia','Dioneia','Corpo a corpo','#86e38c',155,6.6,0,0,.56,68,0,.85,
  'Mordida','Morde um rival num arco de 156° à frente, até 2,8 m. Ao ferir, recupera 12 de vida.',
  'Túnel','Mergulhe no chão e viaje mais rápido por até 4 s. Use a habilidade de novo para sair antes.',13,'sprout')
];
export const fighters=[
 hero('apicultor','Apicultor','Controle','#ffbc3e',132,6.8,20,1.64,.183,33,.013,.43,
  'Favo de mel','Dispara gotas pegajosas que reduzem a velocidade de quem for atingido.',
  'Enxame','Uma nuvem de abelhas persegue e fere por seis segundos os rivais na área marcada.',14,'burst'),
 hero('maquinista','Maquinista','Vanguarda','#ff9962',155,6.1,9,1.83,.55,18,.084,1.26,
  'Caldeira','A pressão do vapor lança oito lascas de carvão de uma só vez.',
  'A todo vapor','Libera uma nuvem de vapor, recupera munição e acelera os disparos por seis segundos.',14,'wind'),
 hero('ferreiro','Ferreiro','Tanque','#ff8343',205,5.1,25,2,.186,37,.021,.89,
  'Rebitador','A rajada de rebites fica menos precisa quando você se move.',
  'Malho sísmico','Golpeia o chão, causa dano e atordoa rivais próximos por um instante.',15,'bomb'),
 hero('arqueiro','Arqueiro','Precisão','#91ed75',114,6.95,7,1.56,.665,127,.004,1.07,
  'Arco de espinho','Flechas perfurantes de longo alcance. Mire de perto para ganhar precisão.',
  'Chuva de flechas','Flechas caem na área marcada durante quatro segundos. Requer céu aberto.',17,'target'),
 hero('medico','Médico','Suporte','#63f4c6',121,6.7,16,1.48,.26,32,.009,.37,
  'Injetor duplo','Os dardos curam aliados e ferem rivais. Alterne a mira entre os dois.',
  'Plantão','Por 4 s, pulsos de cura acompanham você e restauram sua vida e a de aliados por perto.',14,'health'),
 hero('cartografo','Cartógrafo','Suporte','#ffd267',134,6.45,12,1.6,.37,48,.006,.6,
  'Bússola de pulso','Dispara pulsos precisos a média distância.',
  'Ponto de encontro','Por 6 s, a baliza dá escudo e velocidade à equipe. Rivais visíveis na área recebem 22% mais dano.',15,'shield'),
 hero('ninja','Ninja','Corpo a corpo','#c695ff',116,7.4,0,0,.38,48,0,.78,
  'Lâmina curva','Corte os rivais à frente com golpes rápidos de até 3 m.',
  'Corte de sombra','Avance até 8 m e corte os rivais no caminho. Cada alvo recebe um golpe.',10,'dash')
];
const enemy=(id,name,role,hp,speed,damage,height,radius,info,extra={})=>({id,name,role,hp,speed,damage,height,radius,info,range:1.65,interval:1.35,windup:.38,...extra});
export const zombies=[
 enemy('apicultor','Apicultor','Controle',96,2.4,12,1.97,.46,'As gotas de mel grudam e deixam você lento. Use o impulso para se soltar.',{range:14,interval:2.48,windup:.61,shot:'honey'}),
 enemy('maquinista','Maquinista','Vanguarda',146,2.3,18,2.05,.51,'A caldeira alimenta uma investida. Abra distância quando ele soltar vapor.',{range:2.24,interval:1.9,windup:.64}),
 enemy('ferreiro','Ferreiro','Demolição',216,1.93,27,2.47,.62,'O martelo acerta uma área inteira. Saia do alcance quando ele o erguer.',{range:2.46,interval:1.92,windup:.82}),
 enemy('arqueiro','Arqueiro','Precisão',78,2.05,23,1.94,.46,'Um arqueiro de longo alcance. Quebre sua linha de visão usando as paredes.',{range:26,interval:3.29,windup:.86,shot:'arrow'}),
 enemy('cartografo','Cartógrafo','Estrategista',104,2.67,12,1.9,.47,'Guia os companheiros pelas laterais. Tente separá-lo do grupo.'),
 enemy('ilusionista','Ilusionista','Emboscada',86,3.13,13,1.96,.43,'Muda de posição para preparar outro disparo. Observe as faíscas e procure os flancos.',{range:14,interval:2.4,windup:.53,shot:'spark'}),
 enemy('zelador','Zelador','Bloqueio',125,2.74,15,2.03,.5,'Deixa o caminho escorregadio. Dê a volta na área ou salte para escapar.',{range:1.85}),
 enemy('faroleiro','O Faroleiro','Chefe',2100,1.96,24,3.85,.98,'Emite rajadas de luz do alto do farol. Procure uma passagem coberta e aguarde uma abertura.',{boss:true,range:21,interval:2.9,windup:.87,shot:'beacon'})
];
export const modeText={
 defesa:'Proteja o broto por 20 ondas. Plante nos vasos e enfrente um chefe a cada cinco ondas.',
 infinito:'Sobreviva com uma só vida. A cada três ondas, um chefe entra na arena.',
 colheita:'Em 3 minutos, encha 3 cestos com 5 sementes cada. Derrote zumbis, recolha as sementes e defenda cada cesto cheio dentro do círculo.',
 escolta:'Ataque e defenda em duas rodadas. Fique junto à carga para avançar ou bloquear. Vence quem chegar mais longe ou entregar mais rápido.',
 treino:'Treine com plantas ou zumbis. Vida e munição infinitas, alvos parados ou móveis e Surto sempre pronto após o efeito.',
 equipes:'Jogue com três aliados contra quatro rivais. Vence quem eliminar 25 ou liderar após quatro minutos.',
 dominio:'Dispute três bandeiras em equipes de quatro. Cada uma rende um ponto por segundo. Vença ao chegar a 150.'
};
