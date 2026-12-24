// Definições do combate nativo. O gerador mantém o protótipo web intacto.
const corpo = { role:'Corpo a corpo', ammo:0, reload:0, spread:0 };
const estilos = {
  lavanda:{skill:'Buquê de reserva',icon:'health',
    power:'Lance três botões de flor. Aliados feridos os recolhem para se curar. Os que sobram florescem e curam ao redor.'},
  abacaxi:{skill:'Coroa de volta',icon:'burst',
    power:'Lance sete espinhos em leque. Mude de posição e use de novo para trazê-los de volta por outro ângulo.'},
  pimenta:{skill:'Rastro de brasa',icon:'fire',
    power:'Deixe sementes pelo caminho por 3,4 s. Acenda uma com seu lança-chamas para incendiar a trilha em sequência.'},
  cuspidor:{skill:'Gole de lodo',icon:'flask',
    power:'Deslize e deixe uma poça. Volte e use de novo para beber o lodo e se curar. Quanto antes, maior a cura.'},
  dioneia:{ skill:'Toca de espreita',
    power:'Cave por até 4 s. Use de novo para sair. Depois, você tem 3 s para voltar pelo túnel se não atacar.' },
  melancia:{ skill:'Morteiro de polpa',
    power:'Lance seis melancias em arco. A primeira e a última caem no centro da área marcada.' },
  bambu:{ skill:'Rajada de taquaras',
    power:'Por 7 s, dispare em dobro sem gastar munição. A cada três tiros, sai uma lâmina mais larga.' },
  lirio:{skill:'Jardim de inverno',icon:'sprout',
    power:'Plante um broto e use de novo em até 3,5 s para plantar outro. A raiz entre os dois desacelera os rivais.'},
  orquidea:{ skill:'Corrente ascendente',icon:'wind',
    power:'Salte e deixe uma corrente para um aliado. Segure o pulo ao cair para planar, até sem usar a habilidade.' },
  milho:{skill:'Estouro no ponto',icon:'burst',
    power:'Receba 45% menos dano. Após 0,45 s, use de novo para empurrar ou espere 1,35 s pelo estouro maior.'},
  pitaya:{skill:'Casca fantasma',icon:'wind',
    power:'Fique invisível por até 5 s. Uma cópia repete seus últimos passos e se desfaz ao ser atingida. Atacar revela você.',
    ...corpo, hp:128, rate:.32, damage:37, weapon:'Garras de pitaya',
    text:'Dois cortes rápidos e uma estocada mais forte. Segure para encadear os três golpes.'},
  vitoria:{skill:'Dobra do lago',icon:'shield',
    power:'Erga uma folha de 160 de vida. Ao atacar, abaixe a folha e dê proteção breve aos aliados que estavam atrás.',
    ...corpo, speed:6.35, rate:.59, damage:65, weapon:'Folha em meia-lua',
    text:'A folha corta em arco. Segure o botão direito para aparar golpes pela frente.'},
  marujo:{skill:'Ressaca',icon:'wind',
    power:'Uma onda varre a faixa à frente e arrasta os rivais de lado. Use a âncora para puxar quem se separar.',
    ...corpo, speed:7.05, rate:.68, damage:72, weapon:'Âncora de bordo',
    text:'A âncora puxa o primeiro rival atingido para perto de você.'},
  ferreiro:{skill:'Investida da forja',icon:'dash',
    power:'Erga o martelo por 0,45 s e avance até 9 m. Cada rival atingido é jogado de lado. Use de novo para frear.',
    ...corpo, speed:5.85, rate:.88, damage:87, weapon:'Malho da forja',
    text:'O golpe pesado quebra escudos e interrompe ataques. Mire no centro do grupo.'},
  hortela:{skill:'Raiz de passagem',icon:'health',
    power:'Divida a cura com um aliado, o broto ou uma defesa à vista. Sem alvo, plante um jardim de cura aos seus pés.',
    role:'Suporte',weapon:'Seiva vital',
    text:'Mire em um aliado ou no broto para curar. Atingir rivais devolve um pouco de vida.'},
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
    text:'O barril fica onde cai e explode após meio segundo. O anel mostra o alcance.'},
  arqueiro:{skill:'Fio de caça',icon:'target',
    power:'Estique um fio entre duas flechas. Quando um rival o cruza, um sino toca e marca o local para sua equipe.',
    rate:.34,weapon:'Arco de espinho',text:'Toque para atirar rápido. Segure para tensionar a corda e disparar com força total.'},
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
  Object.assign(data.perks.find(p=>p.id==='turret'), {
    name:'Reforço extra',text:'O apoio carrega 35% mais rápido e ganha 4 segundos de duração.'
  });
}
