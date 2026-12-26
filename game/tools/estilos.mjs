// Definições do combate nativo. O gerador mantém o protótipo web intacto.
const corpo = { role:'Corpo a corpo', ammo:0, reload:0, spread:0 };
const estilos = {
  lavanda:{skill:'Buquê de reserva',icon:'health',
    power:'Lance três botões até 9,5 m. Cada um cura um aliado a até 2,4 m. Os que sobram florescem e curam em área.'},
  abacaxi:{skill:'Coroa de volta',icon:'burst',
    power:'Lance sete espinhos até 14 m. O ácido causa mais 24 de dano em 3 s. Use Q de novo para puxá-los de volta.'},
  pimenta:{skill:'Rastro de brasa',icon:'fire',
    power:'Deixe sementes pelo caminho por 3,4 s. Acenda uma com seu lança-chamas para incendiar a trilha em sequência.'},
  cuspidor:{skill:'Gole de lodo',icon:'flask',
    power:'Deslize e deixe um rastro que fere e desacelera rivais. Volte e use Q para beber o lodo. Quanto antes, maior a cura.'},
  dioneia:{ skill:'Toca de espreita',
    text:'Morda a até 2,8 m e recupere 12 de vida ao acertar. Segure o botão direito para se recolher por até 1,6 s e receber 70% menos dano.',
    power:'Cave por até 4 s. Use de novo para sair. Depois, você tem 3 s para voltar pelo túnel se não atacar.' },
  melancia:{ skill:'Morteiro de polpa',
    power:'Lance seis melancias em arco. A primeira e a última caem no centro da área marcada.' },
  bambu:{ skill:'Rajada de taquaras',
    power:'Por 7 s, dispare em dobro sem gastar munição. A cada três tiros, sai uma lâmina mais larga.' },
  lirio:{skill:'Jardim de inverno',icon:'sprout',
    power:'O broto fere e desacelera os rivais ao nascer. Use Q de novo em até 3,5 s para espalhar pulsos de gelo pela raiz.'},
  orquidea:{ skill:'Corrente ascendente',icon:'wind',
    power:'Salte e deixe uma corrente para um aliado. Segure o pulo ao cair para planar, até sem usar a habilidade.' },
  milho:{skill:'Modo sentinela',icon:'target',
    power:'Firme as raízes por até 7 s para atirar sem pausas entre rajadas. Você recebe 15% mais dano. Use de novo para sair.'},
  pitaya:{skill:'Casca fantasma',icon:'wind',
    power:'Fique invisível por até 5 s. Uma cópia repete seus últimos passos e se desfaz ao ser atingida. Atacar revela você.',
    ...corpo, hp:128, rate:.32, damage:37, weapon:'Garras de pitaya',
    text:'Dois cortes rápidos e uma estocada mais forte. Segure para encadear os três golpes.'},
  vitoria:{skill:'Redemoinho de pétalas',icon:'wind',cool:14,
    power:'Mire no chão a até 8 m. Após 0,45 s, a corrente puxa os rivais para o centro, causa 30 de dano e os deixa lentos por 1,2 s.',
    ...corpo, speed:6.35, rate:.59, damage:65, weapon:'Folha em meia-lua',
    text:'Corte em arco. Segure o botão direito para erguer uma folha de 160 de vida.'},
  marujo:{skill:'Ressaca',icon:'wind',
    power:'Uma onda varre a faixa à frente e arrasta os rivais de lado. Use a âncora para puxar quem se separar.',
    ...corpo, speed:7.05, rate:.68, damage:72, weapon:'Âncora de bordo',
    text:'A âncora puxa o primeiro rival atingido para perto de você.'},
  ferreiro:{skill:'Investida da forja',icon:'dash',
    power:'Erga o martelo por 0,45 s e avance até 9 m. Cada rival atingido é jogado de lado. Use de novo para frear.',
    ...corpo, speed:5.85, rate:.88, damage:87, weapon:'Malho da forja',
    text:'O martelo quebra escudos e interrompe ataques. Segure o botão direito para projetar um escudo de 180 de vida.'},
  hortela:{skill:'Jardim de menta',icon:'health',
    power:'Plante um jardim por 8 s. Ele cura você e os aliados em um raio de 2,25 m.',
    role:'Suporte',weapon:'Seiva vital',
    text:'Atire para curar aliados ou roubar vida dos rivais. Segure o botão direito para ligar uma raiz de cura a um aliado a até 9,5 m.'},
  apicultor:{skill:'Colmeia de escolta',icon:'shield',
    power:'Proteja o aliado na mira ou a si mesmo. O favo bloqueia um tiro leve e solta abelhas atrás do atirador.',
    role:'Suporte', rate:.235, damage:39,
    text:'Mel cria uma camada de proteção nos aliados. Contra rivais, diminui a velocidade.'},
  roqueiro:{skill:'Passagem de som',icon:'wind',
    power:'Acelere o grupo por 6,5 s. Use de novo para converter o ritmo em cura. O terceiro acorde reforça a cura.',
    role:'Suporte', rate:.39, damage:58, weapon:'Guitarra sísmica',
    text:'Atinge os rivais em um cone à frente. O terceiro acorde também os empurra.'},
  geada:{skill:'Frente polar',
    power:'Congele e fira rivais na tempestade. O primeiro congelamento dá 42 de escudo por 3 s.',
    rate:.27, damage:47, ammo:16, weapon:'Estaca de gelo',
    text:'Uma estaca torna o alvo frágil. O próximo acerto estilhaça o gelo nos rivais próximos.' },
  coco:{skill:'Portão de fibra',icon:'shield',
    power:'O portão tem 240 de vida e dura 9 s. Abre para aliados. Fechado, bloqueia tiros e passagem.',
    text:'O impacto do coco empurra o alvo e causa dano extra. Ótimo para afastar invasores.'},
  cebola:{skill:'Camada por camada',icon:'shield',
    power:'Proteja um aliado ou a si com duas camadas. Use de novo na última para soltar uma nuvem que corrói escudos.',
    text:'Deixa poças de ácido que corroem os escudos dos adversários.'},
  maracuja:{skill:'Jardim do sono',
    power:'Espalhe pólen em um raio de 6,6 m. Os rivais ficam lentos e os primeiros a entrar adormecem.',
    ammo:24, rate:.39, damage:34, weapon:'Dose de néctar',
    text:'Dois dardos com uma curta pausa. Seis acertos deixam o rival sonolento.'},
  bananeira:{text:'O fruto quica uma vez no piso antes de explodir. Um acerto direto é imediato.'},
  bomba:{rate:.71,damage:123,skill:'Barril de estilhaços',
    power:'Lance um barril de pavio curto. Ele explode após 1 s e espalha três cargas que detonam em sequência.',
    text:'O barril explode meio segundo após cair. Acerte o chão perto do alvo.'},
  arqueiro:{skill:'Fio de caça',icon:'target',
    power:'Estique um fio entre duas flechas. Quando um rival o cruza, um sino toca e marca o local para sua equipe.',
    rate:.34,weapon:'Arco de espinho',text:'Segure para tensionar o arco. Solte para disparar, mesmo após atingir a força máxima.'},
  mergulhador:{skill:'Arco de maré',icon:'target',
    power:'Fisgue um rival ou avance em curva com o arpão na parede. Mire alto para subir. Use de novo para soltar.'},
  cacau:{skill:'Têmpera da casca',icon:'shield',
    power:'Feche a casca para receber 35% menos dano e andar mais devagar. Abra para liberar o calor dos golpes frontais.',
    cool:1.6},
  maquinista:{skill:'Válvula de escape',icon:'bolt',
    power:'Alterne entre rifle e caldeira. Com dois acertos, o rifle recua e estabiliza a mira. A caldeira avança.',
    rate:.49,damage:15,cool:1.6,
    text:'Oito lascas de carvão por disparo. A cada três tiros, o vapor concentra a rajada.'}
};
// A stable id is shared by records, the asset rig and the AI. Only display
// text changes. A fighter and its wave counterpart must use the same name.
const elenco = {
  abacaxi:'Naná', pimenta:'Brasa', bambu:'Bento', melancia:'Melô',
  lirio:'Lira', orquidea:'Íria', cacau:'Cauê',
  hortela:'Menta', pitaya:'Taya', cebola:'Cecê', milho:'Pipô',
  maracuja:'Serena', coco:'Quincas', lavanda:'Vanda',
  vitoria:'Iara', bananeira:'Carmela',
  dioneia:'Dina',

  marujo:'Doca', sprinter:'Risco', cuspidor:'Gosmo', escudo:'Tranca',
  bruto:'Tonho', bomba:'Fusco', medico:'Dr. Ponto', morcego:'Vésper',
  mergulhador:'Otto', roqueiro:'Riff', ninja:'Kuro', geada:'Nival',
  mineiro:'Tatu', capitao:'Breu', apicultor:'Zito', maquinista:'Fumaça',
  ferreiro:'Bóris', arqueiro:'Silvo', cartografo:'Rumo', ilusionista:'Miro',
  zelador:'Chico',

  almirante:'Baltazar', sucata:'Rebite', matriarca:'Vitra', faroleiro:'Lúmen'
};
const ocupacao = {
  cuspidor:'Cuspidor', escudo:'Escudeiro', bomba:'Bombardeiro',
  medico:'Médico', morcego:'Morcego', roqueiro:'Guitarrista',
  ninja:'Ninja', geada:'Mago do gelo', mineiro:'Mineiro', capitao:'Capitão',
  faroleiro:'Faroleiro'
};

function nomear(data) {
  const usados = new Set();
  for (const h of [...data.plants, ...data.zombies, ...data.fighters]) {
    const name = elenco[h.id];
    if (!name) throw new Error('Falta nome para '+h.id);
    h.identity = ocupacao[h.id] ?? h.identity ?? h.name;
    h.name = name;
    usados.add(name);
  }
  if (usados.size !== Object.keys(elenco).length) throw new Error('Nome repetido ou fora do elenco');
}

export function aplicarEstilos(data){
  data.plants = data.plants.filter(p => Object.hasOwn(elenco, p.id));
  nomear(data);
  for(const h of [...data.plants,...data.fighters]){
    Object.assign(h,estilos[h.id]);
    // Aumente a janela de reação sem mudar a ordem de resistência das classes.
    h.hp = 5 * Math.round(h.hp * 1.16 / 5);
  }
  // A função na equipe independe da especialidade exibida na ficha.
  const grupos = {
    Ataque:['abacaxi','pimenta','bambu','melancia','orquidea','pitaya','milho','dioneia',
            'mergulhador','bomba','maquinista','ferreiro','arqueiro','ninja'],
    Defesa:['lirio','cacau','coco','vitoria','marujo','cuspidor','geada'],
    Suporte:['hortela','cebola','maracuja','lavanda','bananeira','roqueiro','apicultor','medico','cartografo']
  };
  data.categories=Object.fromEntries(Object.entries(grupos).flatMap(([grupo,ids])=>ids.map(id=>[id,grupo])));
  data.zombies.find(z=>z.id==='marujo').info='Avança com a âncora em punho. Desvie de lado quando ele preparar o golpe.';
}
