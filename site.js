// Recorte local do almanaque e das regras da versão 1.5.8.
const details = {
  abacaxi: {"category":"Ataque","frame":[5,6,128,128]},
  pimenta: {"category":"Ataque","frame":[141,6,128,128]},
  bambu: {"category":"Ataque","frame":[277,6,128,128]},
  melancia: {"category":"Ataque","frame":[413,6,128,128]},
  lirio: {"category":"Defesa","frame":[549,6,128,128]},
  orquidea: {"category":"Ataque","frame":[685,6,128,128]},
  cacau: {"category":"Defesa","frame":[821,6,128,128]},
  hortela: {"category":"Suporte","frame":[957,6,128,128]},
  pitaya: {"category":"Ataque","frame":[1093,6,128,128]},
  cebola: {"category":"Suporte","frame":[1229,6,128,128]},
  milho: {"category":"Ataque","frame":[1365,6,128,128]},
  maracuja: {"category":"Suporte","frame":[1501,6,128,128]},
  coco: {"category":"Defesa","frame":[1637,6,128,128]},
  lavanda: {"category":"Suporte","frame":[1773,6,128,128]},
  vitoria: {"category":"Defesa","frame":[1909,6,128,128]},
  bananeira: {"category":"Suporte","frame":[5,142,128,128]},
  dioneia: {"category":"Ataque","frame":[155,156,100,100]},
  marujo: {"category":"Defesa","frame":[277,142,128,128]},
  cuspidor: {"category":"Defesa","frame":[413,142,128,128]},
  mergulhador: {"category":"Ataque","frame":[549,142,128,128]},
  geada: {"category":"Defesa","frame":[685,142,128,128]},
  roqueiro: {"category":"Suporte","frame":[821,142,128,128]},
  bomba: {"category":"Ataque","frame":[957,142,128,128]},
  apicultor: {"category":"Suporte","frame":[1093,142,128,128]},
  maquinista: {"category":"Ataque","frame":[1229,142,128,128]},
  ferreiro: {"category":"Ataque","frame":[1365,142,128,128]},
  arqueiro: {"category":"Ataque","frame":[1501,142,128,128]},
  medico: {"category":"Suporte","frame":[1637,142,128,128]},
  cartografo: {"category":"Suporte","frame":[1773,142,128,128]},
  ninja: {"category":"Ataque","frame":[1909,142,128,128]}
};
const rules = {
  defesa: "Plante reforços nos vasos e aguente 20 ondas. A cada cinco, um chefe vem atrás do broto.",
  infinito: "Uma vida e nenhum limite de ondas. A cada três, um chefe entra na arena.",
  colheita: "Derrube zumbis, recolha as sementes e defenda cada cesto cheio. Você tem três minutos para completar os três.",
  escolta: "Uma rodada para atacar, outra para defender. Leve a carga mais longe que os rivais ou faça a entrega em menos tempo.",
  treino: "Acerte alvos parados ou em movimento. Teste as habilidades e o Surto com vida e munição infinitas.",
  equipes: "Quatro contra quatro. A primeira equipe a chegar à meta vence. Se os quatro minutos acabarem, ganha quem estiver na frente.",
  dominio: "Cada bandeira da sua equipe vale um ponto por segundo. Divida o time entre os três pontos e chegue a 150 primeiro."
};

const get = selector => document.querySelector(selector);
const all = selector => [...document.querySelectorAll(selector)];
const picture = (id, suffix = '') => 'imagens/Personagens/Modelos/' + id + suffix + '.webp';
const mapPath = (id, type='rua') => 'imagens/Mapas/Vistas/' + id + '-' + type + '.webp';
const symbol = id => '<svg aria-hidden="true"><use href="#' + id + '"/></svg>';
function select(buttons, selected) {
  for (const b of buttons) b.setAttribute('aria-pressed', b === selected);
}
function animate(node) {
  if (!node.classList.contains('reveal')) {
    node.classList.add('reveal');
  } else {
    for (const animation of node.getAnimations()) {
      if (animation.animationName === 'appear') animation.currentTime = 0;
    }
  }
}

const menu = get('#menu');
function toggleMenu(open) {
  menu.setAttribute('aria-expanded', open);
  get('nav').classList.toggle('visible',open);
}
menu.onclick = () => toggleMenu(menu.getAttribute('aria-expanded') === 'false');
document.addEventListener('click',e=>{ if(!menu.contains(e.target)) toggleMenu(false) });
document.addEventListener('keydown',e=>{
  if(e.key==='Escape' && menu.getAttribute('aria-expanded')==='true'){
    toggleMenu(false);
    menu.focus();
  }
});
const sections = all('main > section');
const links = all('#nav a');
let currentSection;
function markSection(){
  const active = sections.filter(s=>s.getBoundingClientRect().top <= innerHeight * .4).at(-1) || sections[0];
  if (active === currentSection) return;
  currentSection = active;
  for(const link of links){
    if(link.hash === '#' + active.id) link.setAttribute('aria-current','location');
    else link.removeAttribute('aria-current');
  }
}
window.addEventListener('scroll',markSection,{passive:true});
window.addEventListener('resize',markSection);
requestAnimationFrame(markSection);
const downloads=get('#downloads');
const systems=all('[data-system]');
const preferredSystem=/^win/i.test(navigator.userAgentData?.platform || navigator.platform) ? 'windows' : 'linux';
function selectSystem(id){
  for(const row of systems){
    const match=row.dataset.system===id;
    const heading=row.querySelector('button');
    heading.setAttribute('aria-expanded',match);
    get('#'+heading.getAttribute('aria-controls')).inert=!match;
  }
}
for(const row of systems) row.querySelector('button').onclick=()=>selectSystem(row.dataset.system);
for(const button of all('[data-download]')) button.onclick = () => {
  selectSystem(button.dataset.download || preferredSystem);
  downloads.showModal();
  downloads.scrollTop=0;
  if(button.dataset.download){
    const active=downloads.querySelector('[aria-expanded=true]');
    active.focus({preventScroll:true});
    active.parentElement.scrollIntoView({block:'nearest',behavior:'instant'});
  }
};
for(const dialog of all('dialog')){
  dialog.querySelector('.close').onclick = () => dialog.close();
  dialog.addEventListener('click',e=>{
    const r = dialog.getBoundingClientRect();
    if(e.target===dialog && (e.clientX<r.left || e.clientX>r.right || e.clientY<r.top || e.clientY>r.bottom)) dialog.close();
  });
}

const scenes = [
  ['vila','abacaxi','roqueiro'],
  ['neve','dioneia','ferreiro'],
  ['fungos','pitaya','ninja']
];
const hero = get('.hero');
const reduced=matchMedia('(prefers-reduced-motion: reduce)');
const canPrepareMedia=()=>!navigator.connection?.saveData && !['slow-2g','2g'].includes(navigator.connection?.effectiveType);
// Stop decoding outside the visible section, in background tabs and under dialogs.
function watchSection(section,update,options){
  let visible=false;
  const sync=()=>update(visible && !document.hidden && !get('dialog[open]'));
  new IntersectionObserver(entries=>{
    const entry=entries.at(-1);
    visible=entry.isIntersecting && entry.intersectionRatio >= (options?.threshold ?? 0);
    sync();
  },options).observe(section);
  const observer=new MutationObserver(sync);
  for(const dialog of all('dialog'))observer.observe(dialog,{attributes:true,attributeFilter:['open']});
  document.addEventListener('visibilitychange',sync);
  return sync;
}
const film=get('#opening');
const toggleFilm=get('#toggle-film');
const cinema=get('#cinema');
let playIntro=!reduced.matches;
// Give the opening a head start over the gallery. A slow or blocked video
// must never prevent a visitor from seeing or choosing a character.
const introReady = new Promise(resolve=>{
  if(!playIntro || document.hidden || location.hash || scrollY) return resolve();
  if(canPrepareMedia()) film.preload='auto';
  const timer=setTimeout(resolve,1100);
  film.addEventListener('loadeddata',()=>{clearTimeout(timer);resolve()},{once:true});
});
function filmControl(){
  const playing=!film.paused;
  toggleFilm.setAttribute('aria-label',t(playing?'Pausar vídeo':film.currentTime?'Continuar vídeo':'Ver vídeo de abertura'));
  toggleFilm.innerHTML=symbol(playing?'pause':'play');
}
const syncIntro=watchSection(hero,visible=>{
  if(visible && playIntro){
    film.play().catch(error=>{
      if(error.name==='AbortError')return;
      playIntro=false;
      filmControl();
    });
  }else film.pause();
});
film.onplaying=()=>{
  hero.classList.add('filming');
  filmControl();
};
film.onpause=filmControl;
film.addEventListener('error',()=>{
  if(film.networkState===film.NETWORK_NO_SOURCE || film.error){
    hero.classList.remove('filming');
    get('.playback').hidden=true;
  }
},true);
toggleFilm.onclick=()=>{
  playIntro=film.paused;
  syncIntro();
};
reduced.addEventListener('change',()=>{
  playIntro=!reduced.matches;
  if(!playIntro)hero.classList.remove('filming');
  syncIntro();
});
document.addEventListener('site-language',filmControl);
get('#expand-film').onclick=()=>{
  let trailer=cinema.querySelector('video');
  if(!trailer){
    trailer=film.cloneNode(true);
    trailer.removeAttribute('id');
    trailer.removeAttribute('aria-hidden');
    trailer.controls=true;
    trailer.loop=false;
    cinema.append(trailer);
  }
  cinema.showModal();
  trailer.currentTime=0;
  trailer.play().catch(()=>{}); // Native playback controls stay available.
};
let resumeCinema=false;
cinema.onclose=()=>{
  resumeCinema=false;
  cinema.querySelector('video').pause();
};
document.addEventListener('visibilitychange',()=>{
  if(!cinema.open) return;
  const trailer=cinema.querySelector('video');
  if(document.hidden){
    resumeCinema=!trailer.paused;
    trailer.pause();
  }else if(resumeCinema){
    resumeCinema=false;
    trailer.play().catch(()=>{});
  }
});
const sceneKeys = all('.scenes button');
sceneKeys.forEach((button,index)=>{
  button.onclick=()=>{
    const [map,plant,zombie]=scenes[index];
    select(sceneKeys,button);
    hero.dataset.slide=index;
    get('.scenery').style.backgroundImage='url('+mapPath(map)+')';
    get('.plant').style.setProperty('--sprite','url('+picture(plant)+')');
    get('.zombie').style.setProperty('--sprite','url('+picture(zombie)+')');
    animate(get('.scene'));
  };
});
const motion = matchMedia('(hover:hover) and (prefers-reduced-motion:no-preference)');
hero.onpointermove = e=>{
  if(!motion.matches || hero.classList.contains('filming'))return;
  const r=hero.getBoundingClientRect();
  hero.style.setProperty('--pan', (e.clientX/r.width-.5)*10+'px');
  hero.style.setProperty('--tilt', ((e.clientY-r.top)/r.height-.5)*8+'px');
};
hero.onpointerleave=()=>{
  hero.style.removeProperty('--pan');
  hero.style.removeProperty('--tilt');
};

const teamButtons=all('.teams button');
const group=get('.portraits');
watchSection(group,near=>{
  if(near) introReady.then(()=>group.classList.add('ready'));
},{rootMargin:'320px 0px'});
const model=get('.illustration');
const roles={Ataque:'crosshair',Defesa:'shield',Suporte:'heart'};
const displayActor=characterStage(model,introReady);
let roster, current;
function caption(){
  const item=roster[current];
  const {category}=details[item.id];
  get('#name').textContent=t(item.name);
  get('#role').innerHTML=symbol(roles[category])+t(category)+' · '+t(item.weapon);
}
function showHero(i,transform=true){
  current=(i+roster.length)%roster.length;
  select(group.children,group.children[current]);
  caption();
  animate(get('.caption'));
  displayActor(roster[current].id,transform);
}
function team(button,transform=true){
  const side=button.dataset.side;
  get('#personagens').dataset.team=side;
  select(teamButtons,button);
  roster=data[side];
  group.replaceChildren(...roster.map((item,index)=>{
    const option=document.createElement('button');
    option.setAttribute('aria-label',t(item.name));
    option.title=t(item.name);
    const [x,y,w,h]=details[item.id].frame;
    option.style.setProperty('--cx',100*x/(2048-w)+'%');
    option.style.setProperty('--cy',100*y/(272-h)+'%');
    option.style.setProperty('--w',2048/w*100+'%');
    option.style.setProperty('--h',272/h*100+'%');
    option.onclick=()=>showHero(index);
    return option;
  }));
  showHero(side==='plants'?roster.findIndex(p=>p.id==='pitaya'):0,transform);
}
teamButtons.forEach(b=>b.onclick=()=>team(b));
team(teamButtons[0],false);
get('.stage .prev').onclick=()=>showHero(current-1);
get('.stage .next').onclick=()=>showHero(current+1);


const shots={
  defesa:'Guardioes/Onda-3',escolta:'Escolta/Escolta-disputa',equipes:'Combate/Boris-Investida',
  dominio:'Mapas/Vistas/ruinas-equipes',infinito:'Mapas/Vistas/fungos-rua',
  colheita:'Mapas/Vistas/fazenda-rua',treino:'Habilidades/Dr-Ponto'
};
const modes=Object.keys(shots).map(id=>data.modes.find(m=>m.id===id));
const still=get('#mode-fallback'), pauseModes=get('#toggle-modes');
let clip=get('#gameplay'), standby=clip.cloneNode(false), prepared=-1;
standby.removeAttribute('id');
standby.muted=true;
const progress=get('.elapsed');
let modeIndex=0, rotating=!reduced.matches, inView=false, fallbackTimer;
const modeKeys=modes.map((m,index)=>{
  const button=document.createElement('button');
  button.onclick=()=>showMode(index);
  get('.pick').append(button);
  return button;
});
function modeCaption(){
  const m=modes[modeIndex];
  get('#mode').textContent=t(m.goal);
  get('#rule').textContent=t(rules[m.id]);
  clip.setAttribute('aria-label',t(m.name));
  still.alt=t(m.name);
}
function modeControl(){
  pauseModes.innerHTML=symbol(rotating?'pause':'play');
  pauseModes.setAttribute('aria-label',t(rotating?'Pausar modos':'Reproduzir modos'));
}
function translateModes(){
  modeKeys.forEach((button,i)=>button.innerHTML=t(modes[i].name)+symbol('next'));
  modeCaption();
  modeControl();
}
function nextMode(){
  if (rotating && inView) showMode((modeIndex+1)%modes.length);
}
function loadMode(video,index){
  video.preload=rotating?'auto':'metadata';
  const format=video.canPlayType('video/mp4; codecs="avc1.64001f"')?'mp4':'webm';
  video.src='media/Modos/'+modes[index].id+'.'+format;
}
function prepareNext(){
  // Buffer a single successor, only once the current clip has a head start.
  if(prepared!==-1 || !rotating || !inView || clip.paused || !canPrepareMedia()) return;
  if(clip.currentTime<1 || !clip.buffered.length || clip.buffered.end(0)<clip.duration-.1) return;
  prepared=(modeIndex+1)%modes.length;
  loadMode(standby,prepared);
}
function playMode(){
  clearTimeout(fallbackTimer);
  if(!inView){clip.pause();return}
  if(!still.hidden){
    if(rotating) fallbackTimer=setTimeout(nextMode,6000);
    return;
  }
  if(!clip.hasAttribute('src')) loadMode(clip,modeIndex);
  if(!rotating){clip.pause();return}
  if(clip.ended){nextMode();return}
  const playing=clip;
  playing.play().catch(error=>{
    if(playing===clip && error.name==='NotAllowedError'){
      rotating=false;
      modeControl();
    }
  });
}
function showMode(index){
  progress.style.transition='none';
  progress.style.transform='scaleX(0)';
  if(index===modeIndex && !clip.error && clip.readyState>=2 && clip.seekable.length){
    clip.currentTime=0;
    playMode();
    return;
  }
  clip.pause();
  if(index===prepared){
    // Reuse the actual buffered element, including its decoded first frame.
    clip.removeAttribute('id');
    standby.id='gameplay';
    clip.replaceWith(standby);
    [clip,standby]=[standby,clip];
  }else if(clip.hasAttribute('src')){
    clip.removeAttribute('src');
    clip.load();
  }
  if(standby.hasAttribute('src')){
    standby.removeAttribute('src');
    standby.load();
  }
  prepared=-1;
  modeIndex=index;
  select(modeKeys,modeKeys[index]);
  modeCaption();
  clip.hidden=false;
  still.hidden=true;
  if(clip.error) modeError();
  else playMode();
}
function modeError(){
  // Never request a photo for a working clip, even while buffering.
  if(!clip.error || !clip.hasAttribute('src'))return;
  if(clip.src.endsWith('.mp4') && clip.canPlayType('video/webm')){
    clip.src=clip.src.replace(/\.mp4$/,'.webm');
  }else{
    clip.hidden=true;
    still.src='imagens/'+shots[modes[modeIndex].id]+'.webp';
    still.hidden=false;
  }
  playMode();
}
for(const video of [clip,standby]){
  video.onerror=()=>{if(video===clip) modeError()};
  video.onended=()=>{if(video===clip && video.ended) nextMode()};
  video.ontimeupdate=()=>{
    if(video!==clip || !(clip.duration>0)) return;
    progress.style.removeProperty('transition');
    progress.style.transform='scaleX('+clip.currentTime/clip.duration+')';
    prepareNext();
  };
}
pauseModes.onclick=()=>{
  rotating=!rotating;
  modeControl();
  playMode();
};
reduced.addEventListener('change',()=>{
  rotating=!reduced.matches;
  modeControl();
  playMode();
});
translateModes();
showMode(0);
watchSection(get('.monitor'),near=>{
  if(near && canPrepareMedia() && rotating && still.hidden && !clip.hasAttribute('src')) loadMode(clip,modeIndex);
},{rootMargin:'48px 0px'});
watchSection(get('.monitor'),visible=>{
  inView=visible;
  playMode();
});

const maps=['vila','fungos','outono','neon','neve','farol','deserto','ruinas','vulcao','canais','fazenda','porto']
  .map(id=>data.maps.find(m=>m.id===id));
const total=maps.length/3;
let page=0;
function showMap(map,aerial=false){
  get('#place-title').textContent=t(map.name);
  get('#place-description').textContent=t(map.description);
  get('#large-map').src=mapPath(map.id,aerial?'vista':'rua');
  get('#large-map').alt=t(map.name)+' · '+t(aerial?'Vista aérea':'Ao nível dos olhos');
  get('#view').innerHTML=symbol('map')+t(aerial?'Ao nível dos olhos':'Vista aérea');
  get('#view').onclick=()=>showMap(map,!aerial);
  const dialog=get('#landscape');
  dialog.dataset.map=map.id;
  dialog.dataset.aerial=String(aerial);
  if(!dialog.open) dialog.showModal();
}
const guides = ['abacaxi','ninja','arqueiro','roqueiro','geada','marujo','pimenta','dioneia','ferreiro','orquidea','mergulhador','milho'];
function showPage(i){
  page=(i+total)%total;
  get('#page').textContent=(page+1)+' / '+total;
  get('#places').replaceChildren(...maps.slice(page*3,page*3+3).map((map,index)=>{
    const card=document.createElement('button');
    card.className='place';
    card.innerHTML='<img loading="lazy" decoding="async" src="'+mapPath(map.id)+'" alt="">'+t(map.name)+symbol('open');
    const visitor = document.createElement('span');
    visitor.className='visitor';
    visitor.style.setProperty('--guest','url('+picture(guides[page*3+index])+')');
    card.append(visitor);
    card.onclick=()=>showMap(map);
    return card;
  }));
  animate(get('#places'));
}
watchSection(get('#places'),near=>{
  if(near && canPrepareMedia()) get('#places').classList.add('ready');
},{rootMargin:'320px 0px'});
showPage(0);
get('.paging .prev').onclick=()=>showPage(page-1);
get('.paging .next').onclick=()=>showPage(page+1);

document.addEventListener('site-language',()=>{
  caption();
  Array.from(group.children).forEach((button,i)=>{
    button.title=t(roster[i].name);
    button.setAttribute('aria-label',button.title);
  });
  translateModes();
  const dialog=get('#landscape');
  if(dialog.open) showMap(maps.find(m=>m.id===dialog.dataset.map),dialog.dataset.aerial==='true');
  showPage(page);
});

const req = get('#requisitos');
watchSection(req,near=>{ if(near) req.classList.add('ready') },{rootMargin:'520px 0px'});
const profiles = all('[data-spec]');
for (const b of profiles) b.onclick = () => {
  select(profiles, b);
  req.querySelector('table').dataset.active = b.dataset.spec;
};
get('.requirements').onclick = () => {
  downloads.close();
  req.focus({preventScroll:true});
  req.scrollIntoView({block:'start'});
};
