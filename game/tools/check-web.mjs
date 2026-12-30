// Run from the Rust project after tools/web.sh. The default opens the
// distributed index.html offline, in a fresh Chrome profile. --http checks
// the same files from a throwaway loopback-only static server. --todos
// checks all legal mode/map combinations. --sem-captura exercises browser
// mouse capture failures. --saida checks the link back to the presentation.
// SPROUTLESS_WEB_DIR selects the package.
import {strict as assert} from 'node:assert';
import {readFile, readdir, stat} from 'node:fs/promises';
import {createReadStream} from 'node:fs';
import {createServer} from 'node:http';
import {join,extname,resolve} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {browserSession, scratch} from '../../tests/chrome.mjs';

const root = resolve(process.env.SPROUTLESS_WEB_DIR || fileURLToPath(new URL('../../Navegador',import.meta.url)));
const index = pathToFileURL(join(root,'index.html'));
const exit = process.argv.includes('--saida');
const http = exit || process.argv.includes('--http');
const extended = process.argv.includes('--todos');
const demo=await readFile(new URL('../sim/src/demo.rs',import.meta.url),'utf8');
function catalogue(name) {
  const match=demo.match(new RegExp(`pub const ${name}:\\s*\\[&str;\\s*(\\d+)\\]\\s*=\\s*\\[([^\\]]*)\\];`));
  assert(match,'Lista de prévia ausente: '+name);
  const ids=[...match[2].matchAll(/"([a-z0-9-]+)"/g)].map(([,id])=>id);
  assert.equal(new Set(ids).size,Number(match[1]));
  assert.equal(ids.length,Number(match[1]));
  return ids;
}
const plants=catalogue('PLANTS'), fighters=catalogue('FIGHTERS');
const modes=catalogue('MODES'), maps=catalogue('MAPS');
const data=JSON.parse(await readFile(new URL('../assets/data.json',import.meta.url)));
assert.equal(plants.length,6);
assert.equal(fighters.length,6);
for(const [ids,roster] of [[plants,data.plants],[fighters,data.fighters]]) {
  assert(ids.every(id=>roster.some(h=>h.id===id)&&data.categories[id]));
}
const cases=[
  ['defesa','vila','abacaxi'],
  ['escolta','neve','milho'],
  ['equipes','vila','ferreiro'],
  ['equipes','neve','bambu'],
  ['equipes','neve','medico'],
  ['equipes','vila','cartografo'],
  ['equipes','vila','ninja'],
  ['escolta','vila','mergulhador'],
];
assert.deepEqual([...new Set(cases.map(c=>c[0]))].sort(),[...modes].sort());
assert.deepEqual([...new Set(cases.map(c=>c[1]))].sort(),[...maps].sort());
for(const [mode,map,actor] of cases) {
  assert(plants.includes(actor)||fighters.includes(actor),actor);
  assert(mode!=='defesa'||map==='vila'&&plants.includes(actor),mode);
}
const wanted = process.argv.slice(2).filter(a=>!a.startsWith('--'));
assert(wanted.every(mode=>modes.includes(mode)), 'Modo de teste desconhecido: '+wanted.join(', '));
const noLock=process.argv.includes('--sem-captura');
const tests = noLock ? ['denied','missing','legacy','silent','throws'].map(reason=>['equipes','vila','hortela',reason]) :
  wanted.length ? cases.filter(c=>wanted.includes(c[0])) : extended ? cases : [cases[http?1:0]];
assert(tests.length);
const storage = 'sproutless-previa-v1';
const {version}=JSON.parse(await readFile(new URL('../../package.json',import.meta.url)));
const catalogueText=`${plants.length+fighters.length} personagens · ${modes.length} modos · ${maps.length} mapas`;

// Reject a package polluted by chunks from the complete edition. This also
// checks the dormant horde models and both sets of first-person weapons.
const layouts = ['vila',...maps.map(id=>data.arenas_by_team[id].id),data.gardens.vila.map.id];
const expectedChunks = new Set([
  ...plants.map(id=>`cast-plant-${id}-bin-gz.js`),
  ...plants.map(id=>`cast-weapon-${id}-bin-gz.js`),
  ...fighters.map(id=>`cast-undead-${id}-bin-gz.js`),
  ...data.zombies.map(z=>`cast-zombie-${z.id}-bin-gz.js`),
  ...layouts.map(id=>`stage-${id}-gz.js`),
  ...layouts.map(id=>`stage-ambient-${id}-rg-gz.js`),
  'stage-sala-gz.js','assets-cover-bin.js','game-wasm.js',
]);
const generated=/^(?:cast-(?:plant|weapon|undead|zombie)-[a-z0-9-]+-bin-gz|stage-[a-z0-9-]+-gz|assets-cover-bin|game-wasm)\.js$/;
assert.deepEqual(new Set((await readdir(join(root,'dados'))).filter(name=>generated.test(name))),expectedChunks);
const prefix = http ? 'http' : 'web';
const serve = createServer(async (req,res) => {
  let file=req.url.split('?')[0];
  if(exit){
    if(file==='/SproutLess/')return res.writeHead(200,{'Content-Type':'text/html; charset=utf-8'})
      .end('<title>Sproutless</title><a href="./jogar/">Jogar prévia</a>');
    if(!file.startsWith('/SproutLess/jogar/'))return res.writeHead(404).end();
    file=file==='/SproutLess/jogar/'?'/index.html':file.slice('/SproutLess/jogar'.length);
  }
  if(!/^\/(index\.html|dados\/[a-z0-9._-]+)$/.test(file)) return res.writeHead(404).end();
  const src = join(root,file);
  const size = (await stat(src).catch(()=>null))?.size;
  if(!size) return res.writeHead(404).end();
  const type={'.js':'text/javascript','.html':'text/html','.png':'image/png','.webm':'video/webm','.jpg':'image/jpeg','.ttf':'font/ttf'};
  res.writeHead(200,{'Content-Type':type[extname(src)]||'application/octet-stream','Content-Length':size});
  createReadStream(src).pipe(res);
});

// Observe WebGL submissions and PCM that actually reached Web Audio. No test
// flags, dummy fight or external service is included in the shipping game.
function instrument({storage,config,reducedGPU}) {
  // In a fresh context seed only an empty profile. For file:// a reload
  // can reset sessionStorage even though the saved game is still present.
  if (localStorage.getItem(storage)===null) {
    localStorage.setItem(storage, JSON.stringify({config,settings:{fx:85, music:51, radar:true}}));
  }
  const log=window.stats={draws:0, peak:0, stereo:0, grids:[], played:0};
  const proto=WebGL2RenderingContext.prototype;
  const get=proto.getParameter, volume=proto.texStorage3D, draw=proto.drawElements;
  if(reducedGPU) proto.getParameter=function(id) {
    return id===this.MAX_3D_TEXTURE_SIZE?256:get.call(this,id);
  };
  proto.texStorage3D=function(...args) {
    log.grids.push(args.slice(3));
    return volume.apply(this,args);
  };
  proto.drawElements=function(...args) {log.draws++;return draw.apply(this,args);};
  const start=AudioBufferSourceNode.prototype.start;
  AudioBufferSourceNode.prototype.start=function(...args) {
    const buffer=this.buffer;
    if(buffer?.numberOfChannels===2 && this.context.state==='running') {
      const a=buffer.getChannelData(0),b=buffer.getChannelData(1);
      log.played+=a.length;
      for(let i=0;i<a.length;i+=16) {
        log.peak=Math.max(log.peak,Math.abs(a[i]),Math.abs(b[i]));
        log.stereo=Math.max(log.stereo,Math.abs(a[i]-b[i]));
      }
    }
    return start.apply(this,args);
  };
}

function unavailable(reason) {
  let first=true;
  const attempt=()=>{
    if(reason==='denied')return Promise.reject(new DOMException('Mouse capture denied','NotAllowedError'));
    if(reason==='throws'){
      // Losing focus during transfer must pause the match as soon as it's ready.
      if(first)queueMicrotask(()=>window.dispatchEvent(new Event('blur')));
      first=false;
      throw new DOMException('Mouse capture denied','SecurityError');
    }
    if(reason==='legacy')queueMicrotask(()=>document.dispatchEvent(new Event('pointerlockerror')));
    // Some embedded browsers never report success or failure.
  };
  Object.defineProperty(HTMLCanvasElement.prototype,'requestPointerLock',{configurable:true,value:reason==='missing'?undefined:attempt});
}

// Exercise the real menu and WASM under a project subdirectory. The
// presentation must also work as the destination of a direct game link.
async function checkExit(origin) {
  const site=origin+'/SproutLess/', play=site+'jogar/';
  await browserSession(async page=>{
    page.setDefaultTimeout(30000);
    const ready=async()=>{
      await page.waitForFunction(()=>document.querySelector('#splash').hidden);
      await page.evaluate(()=>document.fonts.ready);
    };
    await page.setViewportSize({width:800,height:450});
    await page.goto(site);
    await page.getByRole('link',{name:'Jogar prévia'}).click();
    await ready();
    // Clicking the last row must work even during the entrance animation.
    await page.mouse.click(105,385);
    await page.waitForURL(site,{timeout:4000});
    assert.equal(await page.title(),'Sproutless');
    await page.goto(play+'index.html');
    await ready();
    await page.keyboard.press('ArrowUp');
    await page.keyboard.press('Enter');
    await page.waitForURL(site,{timeout:4000});
    assert.equal(page.context().pages().length,1);
    console.log('Saída da prévia por clique e teclado na mesma aba.');
  },origin);
  // Follow the actual links. The local presentation and gallery live
  // beside the preview, whereas a standalone export has neither.
  for (const [path,selector,fragment] of [
    ['Site/proposta.html','.headline .try','#proposta'],
    ['Site/proposta.html','#downloads .try','#proposta'],
    ['Site/proposta.html','footer a[href$="#proposta"]','#proposta'],
    ['Site/index.html','.hero .play','#site'],
    ['Galerias/index.html','.launch .play','#galerias'],
  ]) {
    const home = new URL('../'+path,index);
    if (!await stat(home).catch(()=>null)) continue;
    await browserSession(async page=>{
      page.setDefaultTimeout(30000);
      await page.setViewportSize({width:800,height:450});
      await page.goto(home.href);
      if (selector.startsWith('#downloads')) await page.locator('header [data-download]').click();
      await page.locator(selector).click();
      await page.waitForURL(index.href+fragment);
      await page.waitForFunction(()=>document.querySelector('#splash')?.hidden);
      await page.mouse.click(105,385);
      await page.waitForURL(home.href,{timeout:6000});
      assert.equal(page.context().pages().length,1);
      assert.equal(await page.evaluate(()=>scrollY),0);
      console.log('Retorno local',path,selector);
    });
  }
  // A standalone copy must stay usable without a parent site or gallery.
  await browserSession(async page=>{
    await page.goto(index.href);
    await page.waitForFunction(()=>document.querySelector('#splash').hidden);
    await page.keyboard.press('Shift+Tab');
    await page.keyboard.press('Space');
    const playAgain=page.getByRole('button',{name:'Jogar prévia',exact:true});
    await playAgain.waitFor({timeout:4000});
    assert.equal(page.url(),index.href);
    assert(await page.locator('canvas').isHidden());
    await playAgain.click();
    await page.waitForFunction(()=>document.querySelector('#splash').hidden);
    assert(await page.locator('canvas').isVisible());
    console.log('Saída e reabertura pelo arquivo local.');
  });
}

async function check([mode,map,actor,reason],origin) {
  const zombie=fighters.includes(actor);
  assert(zombie || plants.includes(actor),actor);
  const config=zombie ? {mode,map,side:'zombie',fighter:actor} : {mode,map,plant:actor};
  const small=mode==='equipes' && map==='neve';
  await browserSession(async page=>{
    page.setDefaultTimeout(45000);
    await page.setViewportSize(reason?{width:800,height:511}:extended && !['defesa','escolta'].includes(mode) ? {width:832,height:520} : {width:1152,height:720});
    const warnings=[],files=new Set();
    page.on('console',m=>{if(m.type()==='warning' && /INVALID_|GL_ERROR|uninitialized texture|feedback loop|incomplete framebuffer/i.test(m.text())) warnings.push(m.text());});
    const versioned=new Set();
    page.on('request',r=>{
      const url=new URL(r.url());
      const file=url.pathname.split('/').at(-1);
      files.add(file);
      if(url.searchParams.get('v')?.length===12)versioned.add(file);
    });
    await page.addInitScript(instrument,{storage,config,reducedGPU:small});
    if(reason)await page.addInitScript(unavailable,reason);
    const shot=what=>page.screenshot({path:join(scratch,prefix+'-'+mode+'-'+map+'-'+actor+'-'+what+'.png')});
    const ready=async()=>{
      await page.waitForFunction(()=>document.querySelector('#splash').hidden || !document.querySelector('#retry').hidden);
      assert(await page.locator('#retry').isHidden(), await page.locator('#detail').innerText());
      assert(await page.evaluate(()=>window.stats.draws>0),'Menu sem desenho');
    };
    const frames=async(n=3)=>{
      const before=await page.evaluate(()=>window.stats.draws);
      await page.waitForFunction(a=>window.stats.draws>a,before);
      await page.evaluate(async n=>{for(let i=0;i<n;i++) await new Promise(requestAnimationFrame);},n);
    };
    try {
      await page.goto(origin?origin+'/index.html':index.href);
      assert.equal(await page.title(),'Sproutless — Prévia para navegador');
      assert.equal(await page.locator('#edition').textContent(),'Prévia limitada · Solo · '+version);
      assert.match(await page.locator('#controls').textContent(),/WASD.*atirar.*P para pausar/);
      const full=await page.locator('#full').textContent();
      assert(full.includes([data.plants.length+data.fighters.length,'personagens,',data.modes.length,'modos e',data.maps.length,'mapas'].join(' ')));
      assert.match(full,/versão completa no PC.*rede local.*4 pessoas.*2 em Guardiões/);
      assert.equal(await page.locator('#catalogue').textContent(),catalogueText);
      if(mode==='defesa' && await page.locator('#splash').isVisible()) await shot('inicio');
      await ready();
      await frames();
      assert(files.has('game-wasm.js')&&!files.has('assets-cover-bin.js'));
      if(mode==='defesa'||reason==='denied'){
        await frames(32); // Let the title and the preview label finish sliding in.
        await shot('menu');
      }
      await page.keyboard.press('Enter');
      await frames(4);
      await ready();
      assert(files.has('stage-sala-gz.js'), 'Sala 3D não carregada');
      if(mode==='defesa')await shot('setup');
      assert(![...files].some(f=>f.startsWith('modo-')), 'Vídeos antes de abrir os modos');
      if(extended && actor==='mergulhador'){
        // Switch back to the original and re-equip the skin at native QHD.
        // The saved skin must survive the return to a smaller window.
        await page.setViewportSize({width:2560,height:1440});
        await frames(5);
        const size=await page.locator('#game').evaluate(c=>[c.width,c.height]);
        assert.deepEqual(size,[2560,1440]);
        const click=async(x,y)=>{await page.mouse.click(x*2,y*2);await frames();};
        const saved=expected=>page.waitForFunction(({key,expected})=>{
          const p=JSON.parse(localStorage.getItem(key));
          return (p?.skins?.mergulhador??'original')===expected &&
                 (p?.config?.skin??'original')===expected;
        },{key:storage,expected});
        await click(155,405);
        await click(1170,46); // Skins
        await click(1090,323);
        await saved('abissal');
        await shot('abissal');
        await click(1090,171);
        await saved('original');
        await click(1090,475);
        await saved('cosmonauta');
        await shot('cosmonauta');
        await click(1115,660);
        await page.setViewportSize({width:1152,height:720});
        await frames(4);
        assert.deepEqual(await page.locator('#game').evaluate(c=>[c.width,c.height]),[1152,720]);
        await saved('cosmonauta');
      }
      if(mode==='defesa' && !reason) {
        const click=async(x,y)=>{await page.mouse.click(x*0.9,36+y*0.9);await frames();};
        const video=page.locator('#mode-video');
        await click(155,241);
        await page.waitForFunction(()=>document.querySelector('#mode-video').currentTime>0);
        assert.match(await video.getAttribute('src'),/defesa\.webm$/);
        const box=await video.boundingBox();
        assert(Math.abs(box.x-464*0.9)<2 && Math.abs(box.y-(36+82*0.9))<2 && Math.abs(box.width-768*0.9)<2);
        await click(510,661);
        assert(await video.evaluate(v=>v.paused));
        await click(182,178);
        assert.match(await video.getAttribute('src'),/equipes\.webm$/);
        await page.mouse.move(180*0.9,36+355*0.9);
        await frames();
        assert.match(await video.getAttribute('src'),/equipes\.webm$/);
        await click(510,661);
        await page.waitForFunction(()=>document.querySelector('#mode-video').currentTime>0.1);
        await shot('modos');
        await page.keyboard.press('Escape');
        await frames();
        assert(await video.isHidden() && !(await video.getAttribute('src')));
        await video.evaluate(v=>{
          v.play=()=>{
            delete v.play;
            return Promise.reject(new DOMException('Autoplay blocked','NotAllowedError'));
          };
        });
        await click(155,241);
        assert.match(await video.getAttribute('src'),/defesa\.webm$/);
        await frames();
        assert(await video.evaluate(v=>v.paused && v.poster.endsWith('.jpg')));
        await click(510,661);
        await page.waitForFunction(()=>document.querySelector('#mode-video').currentTime>0.1);
        await click(1095,665);
        assert(await video.isHidden());
        await page.mouse.down({clickCount:2});
        await page.mouse.up({clickCount:2});
        await frames();
        assert(!files.has('assets-cover-bin.js'), 'Duplo clique em Selecionar iniciou uma partida');
        await page.mouse.move(1105*0.9,36+665*0.9); // Point at Start, not a character seat.
        await frames();
      }
      if(origin && extended && actor==='bambu') {
        // The left seat opens under the fourth attack portrait. The cursor
        // hasn't moved yet, so opening it must not request a different hero.
        const orchid='cast-plant-orquidea-bin-gz.js';
        await page.mouse.click(374*0.65,26+200*0.65);
        await frames(5);
        assert(!files.has(orchid));
        await page.evaluate(()=>{
          const proto=wasm_bindgen.Sproutless.prototype, key=proto.key;
          window.surgeKeys=[];
          proto.key=function(...args){
            if(args[0]==='KeyC') window.surgeKeys.push(args[1]);
            return key.apply(this,args);
          };
        });
        // Release while the model is loading and verify both edges reach Rust.
        await page.route(url=>url.pathname.endsWith('/'+orchid),async route=>{
          await page.keyboard.up('c');
          await route.fallback();
        });
        await page.keyboard.down('c');
        await page.mouse.move(389*0.65,26+200*0.65);
        await frames(6);
        assert(files.has(orchid));
        assert.deepEqual(await page.evaluate(()=>window.surgeKeys),[true,false]);
        await page.mouse.move(1050*0.65,26+490*0.65);
        await frames(9);
        await shot('bot-surto');
        await page.keyboard.press('Escape');
        await frames(5);
      }
      if(reason){
        await page.mouse.click(684,446);
        await page.waitForFunction(()=>window.stats.grids.length>1 || document.querySelector('#capture')?.offsetWidth);
        assert(await page.locator('#capture').isHidden(), 'Batalha com Menta bloqueada por Voltar à partida');
      } else {
        await page.keyboard.press('Enter');
        await page.waitForFunction(()=>!!document.pointerLockElement);
      }
      await page.waitForFunction(()=>window.stats.grids.length>1 && document.querySelector('#splash').hidden);
      await frames(6);
      assert(files.has('assets-cover-bin.js'));
      if(http)for(const file of ['motor.js','jogo.js','assets-cover-bin.js','game-wasm.js']){
        assert(versioned.has(file),'Arquivo sem revisão no cache HTTP: '+file);
      }
      if(reason==='throws'){
        assert.equal(await page.locator('#game').getAttribute('data-aim'),'menu');
        await page.evaluate(()=>window.dispatchEvent(new Event('focus')));
        await page.keyboard.press('p');
        await page.waitForFunction(()=>document.querySelector('#game').dataset.aim==='drag');
      }
      const layout=mode==='defesa'?data.gardens[map].map.id:data.arenas_by_team[map].id;
      assert(files.has('stage-'+layout+'-gz.js'),layout);
      assert(files.has('stage-ambient-'+layout+'-rg-gz.js'),layout);
      assert(files.has('cast-'+(zombie?'zombie':'plant')+'-'+actor+'-bin-gz.js'),actor);
      assert(files.has('cast-'+(zombie?'undead':'weapon')+'-'+actor+'-bin-gz.js'),actor);
      if(mode==='defesa')assert(data.zombies.every(z=>files.has('cast-zombie-'+z.id+'-bin-gz.js')),'Elenco completo de NPCs de Guardiões');
      if(reason) {
        assert.equal(await page.locator('#game').getAttribute('data-aim'),'drag');
        assert(await page.locator('#aim-help').isVisible());
        // Observe calls at the JS/Wasm boundary without replacing gameplay.
        await page.evaluate(()=>{
          const proto=wasm_bindgen.Sproutless.prototype;
          window.inputLog=[];
          for(const name of ['button','motion','key']){
            const call=proto[name];
            proto[name]=function(...args){window.inputLog.push([name,...args]);return call.apply(this,args);};
          }
        });
        await page.mouse.move(325,220);
        await page.mouse.down({button:'right'});
        await page.mouse.move(405,208,{steps:4});
        await page.mouse.up({button:'right'});
        await page.mouse.move(384,215);
      }
      await shot(reason||'partida');
      await page.keyboard.down('w');
      await page.mouse.move(490,290);
      await page.mouse.down();
      await frames(5);
      await page.mouse.up();
      await page.keyboard.up('w');
      await frames(2);
      const result=await page.evaluate(()=>({
        ...window.stats, lock:document.pointerLockElement?.id,
        gl:document.querySelector('#game').getContext('webgl2').getError()
      }));
      assert.equal(result.gl,0);
      assert.equal(result.lock,reason?undefined:'game');
      if(reason){
        const log=await page.evaluate(()=>window.inputLog);
        for(const button of [0,2]) for(const pressed of [true,false]){
          assert(log.some(([op,b,down])=>op==='button'&&b===button&&down===pressed),'Comando de disparo ou mira perdido');
        }
        const movement=log.filter(([op])=>op==='motion');
        assert(movement.length && movement.every(([,x,y,dx,dy])=>dx>0&&dy<=0),'A câmera só deve girar durante o arraste');
        assert(log.some(([op,key,down])=>op==='key'&&key==='KeyW'&&down),'Movimento bloqueado');
        if(reason==='missing'){
          // Simulate releasing fire outside the window and returning with
          // just the aim button down. Neither control may get stuck.
          const buttons=await page.evaluate(()=>{
            window.inputLog=[];
            const canvas=document.querySelector('#game');
            for(const [type,button,buttons] of [['mousedown',2,2],['mousedown',0,3],['mousemove',0,2],['mouseup',2,0]])
              canvas.dispatchEvent(new MouseEvent(type,{bubbles:true,button,buttons,clientX:350,clientY:215}));
            return window.inputLog.filter(([op])=>op==='button').map(([,b,press])=>[b,press]);
          });
          assert.deepEqual(buttons,[[2,true],[0,true],[0,false],[2,false]]);
        }
      }
      assert(result.peak>0.02&&result.played>1000);
      if(small)assert(result.grids.every(g=>Math.max(...g)<=256));
      await page.keyboard.press('p');
      await page.waitForFunction(()=>!document.pointerLockElement && document.querySelector('#game').dataset.aim==='menu');
      await frames();
      await page.keyboard.press('p');
      await page.waitForFunction(mode=>document.querySelector('#game').dataset.aim===mode,reason?'drag':'locked');
      await frames();
      if(reason){
        await page.keyboard.press('Escape');
        await frames();
        assert.equal(await page.locator('#game').getAttribute('data-aim'),'menu');
        assert(await page.locator('#aim-help').isHidden());
        // A second attempt after pausing may have a real user gesture.
        if(reason==='denied')await page.evaluate(()=>delete HTMLCanvasElement.prototype.requestPointerLock);
        await page.keyboard.press('Enter');
        await page.waitForFunction(mode=>document.querySelector('#game').dataset.aim===mode,reason==='denied'?'locked':'drag');
        await frames(2);
        if(reason==='denied'){
          assert.equal(await page.evaluate(()=>document.pointerLockElement?.id),'game');
          assert(await page.locator('#aim-help').isHidden());
        }
      }
      if(mode==='defesa') {
        await page.evaluate(()=>document.exitPointerLock());
        await page.waitForFunction(()=>!document.pointerLockElement);
        await frames();
        await shot('pausa');
        await page.keyboard.press('p');
        await page.waitForFunction(()=>!!document.pointerLockElement);
        await frames(1);
      }
      if(extended && mode==='escolta' && map==='neve') {
        // Same safe area as the PC, letterboxed at 1152 × 720.
        const click=async(x,y)=>{await page.mouse.click(x*0.9,36+y*0.9);await frames();};
        await page.keyboard.press('p');
        await page.waitForFunction(()=>!document.pointerLockElement);
        await frames();
        await click(163,410);
        for(const [tag,title] of [['en','Browser preview'],['es','Vista previa para navegador']]){
          await click(330,498);
          await page.waitForFunction(t=>document.documentElement.lang===t,tag);
          assert.equal(await page.title(),'Sproutless — '+title);
          const edition=tag==='en'?'Limited preview · Solo':'Vista previa limitada · Un jugador';
          assert.equal(await page.locator('#edition').textContent(),edition+' · '+version);
          assert.match(await page.locator('#controls').textContent(),tag==='en'?/WASD.*fire.*P to pause/:/WASD.*disparar.*P para pausar/);
          assert.match(await page.locator('#full').textContent(),tag==='en'?/full game on PC.*4 players.*2 in Guardians/:/versión completa para PC.*4 personas.*2 en Guardianes/);
        }
        await page.waitForFunction(key=>JSON.parse(localStorage.getItem(key))?.settings?.language==='es',storage);
        await shot('idioma');
        await click(78,46);
        await click(160,534);
        await click(761,425);
        await click(160,322);
        // The arena preview can upload the lighting grid before Start.
        const n=await page.evaluate(()=>window.stats.grids.length);
        await click(120,156);
        await click(1095,665); // Select returns to the room.
        assert.equal(await page.locator('#game').getAttribute('data-aim'),'menu');
        await click(160,405);
        await click(1095,665);
        assert.equal(await page.locator('#game').getAttribute('data-aim'),'menu');
        await shot('equipe');
        await click(1095,665); // Start is only available there.
        await page.waitForFunction(({first,key})=>!!document.pointerLockElement &&
          window.stats.grids.length>first && document.querySelector('#splash').hidden &&
          JSON.parse(localStorage.getItem(key))?.config?.map==='vila',{first:n,key:storage});
        await frames(6);
        assert(files.has('stage-'+data.arenas_by_team.vila.id+'-gz.js'));
        await shot('troca');
        await page.reload();
        await ready();
        await frames();
        assert.equal(await page.title(),'Sproutless — Vista previa para navegador');
        assert.equal(await page.locator('html').getAttribute('lang'),'es');
        assert.equal(await page.evaluate(key=>JSON.parse(localStorage.getItem(key)).config.map,storage),'vila');
        await shot('retorno');
      }
      assert.deepEqual(warnings,[]);
      console.log(prefix,mode,map,actor,reason||'FPS','arquivos',files.size,'pico',result.peak.toFixed(3),'volume',result.grids.at(-1).join('x'));
    } catch(err) {
      await shot('falha').catch(()=>{});
      console.error('Ponto de falha',mode,await page.evaluate(()=>window.stats).catch(()=>null),[...files].slice(-10));
      throw err;
    }
  },origin);
}

try {
  if(http) await new Promise((ok,fail)=>serve.once('error',fail).listen(0,'127.0.0.1',ok));
  const origin=http?'http://127.0.0.1:'+serve.address().port:null;
  if(exit)await checkExit(origin);
  else for(const item of tests)await check(item,origin);
} finally {
  if(http) serve.close();
}
