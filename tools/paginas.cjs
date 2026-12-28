// Run node tools/paginas.cjs [--check] after editing the Portuguese pages,
// idioma.js, elenco.js, the release notes or the demo. Only static files ship.
// Reuse the game's playwright-core and Chrome to render the same news tables offline.
const {readFileSync: read, writeFileSync: write, mkdirSync, readdirSync, existsSync} = require('node:fs');
const {join, dirname, relative, resolve} = require('node:path');
const {createHash} = require('node:crypto');
const {chromium} = require(require.resolve('playwright-core', {paths: [__dirname, resolve(__dirname, '../../jogo')]}));
process.chdir(resolve(__dirname, '..'));

const site = 'https://brunoliratm.github.io/SproutLess/';
const languages = [
  {lang:'pt-BR', dir:'', name:'Português', locale:'pt_BR',
    image:'Naná à esquerda e Bóris à direita do logotipo de Sproutless.',
    home:['Sproutless | FPS grátis para Windows e Linux', 'Escolha uma planta ou um zumbi entre 30 personagens. Jogue offline com bots ou em rede local com até 4 pessoas. Baixe grátis ou teste a demo no navegador.'],
    news:['Sproutless | Novidades e notas de atualização', 'Compare as versões de Sproutless. Veja quais personagens ganharam melhorias, quais ataques perderam alcance e o que mudou nos mapas, modos e sons.'],
    creditos:['Sproutless | Créditos e licenças', 'Conheça os créditos de Sproutless e consulte as licenças das fontes, bibliotecas de gráficos e ferramentas usadas na demo para navegador.']},
  {lang:'en', dir:'en/', name:'English', locale:'en_US',
    image:'Naná stands to the left of the Sproutless logo and Bóris to the right.',
    home:['Sproutless | Free hero shooter for Windows and Linux', 'Play as one of 30 plants and zombies. Fight bots offline or bring up to four players together over LAN. Download Sproutless for free or try the browser demo.'],
    news:['Sproutless | News and patch notes', 'Compare Sproutless updates, from character buffs and nerfs to map changes, new sounds and fixes. Check attack ranges and cooldowns before your next match.'],
    creditos:['Sproutless | Credits and licenses', 'Explore the credits for Sproutless. Look up licenses for the fonts, graphics libraries and WebAssembly tools used in the browser demo.']},
  {lang:'es', dir:'es/', name:'Español', locale:'es_ES',
    image:'Naná a la izquierda y Bóris a la derecha del logotipo de Sproutless.',
    home:['Sproutless | FPS gratis para Windows y Linux', 'Elige entre 30 plantas y zombis. Juega sin conexión contra bots o en red local con hasta 4 personas. Descarga Sproutless gratis o prueba la demo en el navegador.'],
    news:['Sproutless | Noticias y notas de actualización', 'Compara versiones de Sproutless. Consulta los ajustes de personajes, el alcance de los ataques, los cambios en los modos de juego y las correcciones.'],
    creditos:['Sproutless | Créditos y licencias', 'Consulta los créditos de Sproutless y las licencias de las fuentes, bibliotecas gráficas y herramientas de WebAssembly que utiliza la demo en el navegador.']}
];
const cacheKey = file => '?v='+createHash('sha256').update(read(file)).digest('hex').slice(0,12);
const imageFile = 'imagens/Identidade/Sproutless-social.jpg';
const image = site+imageFile+cacheKey(imageFile);
const files = new Map();
const urls = [];
const load = file => read(file, 'utf8');
const escape = value => value.replaceAll('&','&amp;').replaceAll('"','&quot;').replaceAll('<','&lt;');
function block(html, name, content) {
  const start = '<!-- '+name+' -->', end = '<!-- /'+name+' -->';
  const a = html.indexOf(start), b = html.indexOf(end);
  if (a < 0 || b < a) throw Error('Missing block '+name);
  return html.slice(0, a+start.length)+'\n'+content+'\n'+html.slice(b);
}

function meta(page, language, path, version) {
  const url = site+language.dir+path;
  const [title, description] = language[page];
  const tags = [
    '<title>'+escape(title)+'</title>',
    '<meta name="description" content="'+escape(description)+'">',
    '<link rel="canonical" href="'+url+'">'
  ];
  if (page !== 'demo') {
    for (const other of [...languages,{lang:'x-default',dir:''}]) {
      tags.push('<link rel="alternate" hreflang="'+other.lang+'" href="'+site+other.dir+path+'">');
    }
  }
  const og = {
    type:'website',site_name:'Sproutless',title,description,url,locale:language.locale,
    image,'image:width':'3840','image:height':'2160','image:alt':language.image
  };
  for (const [name, value] of Object.entries(og)) {
    tags.push('<meta property="og:'+name+'" content="'+escape(value)+'">');
  }
  tags.push('<meta name="twitter:card" content="summary_large_image">');
  if (page === 'home') {
    const game = {
      '@context':'https://schema.org', '@type':'VideoGame', '@id':site+'#game',
      name:'Sproutless', url, description, image, genre:'First-person shooter',
      gamePlatform:['Windows','Linux'], inLanguage:languages.map(l=>l.lang),
      playMode:['https://schema.org/SinglePlayer','https://schema.org/MultiPlayer','https://schema.org/CoOp'],
      numberOfPlayers:{'@type':'QuantitativeValue',minValue:1,maxValue:4},
      softwareVersion:version, isAccessibleForFree:true,
      downloadUrl:'https://github.com/brunoliratm/SproutLess/releases/latest',
      sameAs:['https://brunoliratm.itch.io/sproutless','https://snapcraft.io/sproutless','https://github.com/brunoliratm/SproutLess']
    };
    tags.push('<script type="application/ld+json">\n'+JSON.stringify(game,null,2)+'\n</script>');
  }
  return tags.join('\n');
}

function languageLinks(language, path) {
  const options = [{lang:'auto',dir:language.dir,name:'Automático'}, ...languages];
  return options.map(item=>{
    const href = relative(language.dir+path, item.dir+path) || '.';
    const lang = item.lang==='auto' ? '' : ' lang="'+item.lang+'" hreflang="'+item.lang+'"';
    return '    <a role="menuitemradio" tabindex="-1" data-lang="'+item.lang.split('-')[0]+'"'+lang+
      ' aria-checked="'+(language===item)+'" href="'+href+'/">'+item.name+'</a>';
  }).join('\n');
}

// Only localize navigation. All languages share the same images, scripts,
// fonts, game resources, English guide and playable browser demo.
function assets(html, language, path) {
  return html.replace(/\b(src|href)="([^"#?]+)(\?v=[a-f0-9]+)?"/g, (match, attr, href, hash) => {
    if (/^https?:|\/$/.test(href) && !['wiki/','jogar/'].includes(href)) return match;
    const file = join(path,href);
    const target = relative(language.dir+path,file)+(href.endsWith('/')?'/':'');
    const query = hash ? cacheKey(file) : '';
    return attr+'="'+target+query+'"';
  });
}

async function generate(browser, page, language, version) {
  const path = page==='home' ? '' : page+'/';
  const file = path+'index.html';
  let html = load(file).replace('<html lang="pt-BR">','<html lang="'+language.lang+'">');
  html = block(html, 'SEO', meta(page,language,path,version));
  html = block(html, 'languages', languageLinks(language,path));
  if (page!=='creditos') html = block(html,'stories','');
  if (page==='news') html = block(html,'editions','');
  if (page==='home') html = block(html,'modes','');
  html = assets(html,language,path);
  const tab = await browser.newPage({offline:true});
  try {
    // No game engine, videos or external requests are needed to build the HTML.
    const body = html.slice(html.indexOf('<body'));
    await tab.setContent('<!doctype html><html lang="'+language.lang+'">'+body);
    for (const name of ['textos-jogo.js','elenco.js','idioma.js']) {
      await tab.addScriptTag({content:load(name)});
    }
    if (page!=='creditos') await tab.addScriptTag({content:load('news/notas.js')});
    const parts = await tab.evaluate(() => {
      const q = s=>document.querySelector(s);
      const articles = [...document.querySelectorAll('[data-news] article')].map(a=>a.outerHTML);
      const editions = [...document.querySelectorAll('.editions a')].map(a=>a.outerHTML);
      if (q('[data-news]') && !articles.length) throw Error('Release notes failed to render');
      const modes = data.modes.map((m,i)=>'<button aria-pressed="'+(i===0)+'">'+t(m.name)+'<svg aria-hidden="true"><use href="#next"></use></svg></button>');
      const translations = {};
      const nodes = document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
      while (nodes.nextNode()) {
        const text = nodes.currentNode.nodeValue.trim();
        if (text && text!==t(text)) translations[text]=t(text);
      }
      for (const el of document.querySelectorAll('[aria-label]')) {
        const label = el.getAttribute('aria-label');
        if (label!==t(label)) translations[label]=t(label);
      }
      translations['Todos os avisos']=t('Todos os avisos');
      return {articles,editions,modes,translations};
    });
    if (language.dir) {
      // Preserve inline SVG, whitespace and the original HTML of the source pages.
      const translate = text => Object.hasOwn(parts.translations,text) ? escape(parts.translations[text]) : text;
      const main = body.replace(/>([^<>]+)</g, (_,text) => '>'+text.replace(text.trim(),()=>translate(text.trim()))+'<')
        .replace(/aria-label="([^"]+)"/g, (_,label) => 'aria-label="'+translate(label)+'"');
      html = html.slice(0,html.indexOf('<body'))+main;
    }
    if (page!=='creditos') html=block(html,'stories',parts.articles.join('\n').replaceAll('</tr>','</tr>\n').replaceAll('</li>','</li>\n'));
    if (page==='news') html=block(html,'editions',parts.editions.join('\n'));
    if (page==='home') html=block(html,'modes',parts.modes.join('\n'));
    urls.push(site+language.dir+path);
    files.set(language.dir+file,html);
  } finally { await tab.close(); }
}

async function main() {
  const version = load('index.html').match(/Versão completa · ([\d.]+)/)[1];
  const browser = await chromium.launch({executablePath:process.env.CHROME_BIN || '/opt/google/chrome/chrome',
    chromiumSandbox:true,args:['--disable-background-networking','--renderer-process-limit=1']});
  try {
    for (const page of ['home','news','creditos']) {
      for (const language of languages) await generate(browser,page,language,version);
    }
  } finally { await browser.close(); }

  // The demo has its own title and language setting. Keep its static
  // search snippet and the three in-game descriptions in sync after exports.
  const descriptions = [
    'Teste Sproutless grátis no navegador do PC. Jogue sozinho com 12 personagens, 3 modos e 2 mapas. Use o mouse e o teclado para entrar na partida.',
    'Try Sproutless for free in your desktop browser. Play solo with 12 characters, 3 modes and 2 maps using your mouse and keyboard.',
    'Prueba Sproutless gratis en el navegador de tu PC. Juega en solitario con 12 personajes, 3 modos y 2 mapas. Usa el ratón y el teclado.'
  ];
  let i=0;
  const demo = load('jogar/index.html').replace(/description:'[^']*'/g, () => "description:'"+descriptions[i++]+"'");
  if (i!==descriptions.length) throw Error('Unexpected browser demo translations');
  const language = {...languages[0],demo:[demo.match(/<title>([^<]+)<\/title>/)[1],demo.match(/description:'([^']+)'/)[1]]};
  files.set('jogar/index.html',demo.replace(/<title>[\s\S]*?(?=<link rel="icon")/,()=>meta('demo',language,'jogar/').replaceAll('\n','\n  ')+'\n  '));
  urls.push(site+'jogar/');
  const guide = languages.find(language=>language.lang==='en');
  for (const file of readdirSync('wiki').filter(file=>file.endsWith('.html'))) {
    const path = 'wiki/'+file;
    files.set(path,load(path)
      .replace(/(<meta property="og:image" content=")[^"]*/,'$1'+image)
      .replace(/(<meta property="og:image:alt" content=")[^"]*/,'$1'+escape(guide.image)));
    urls.push(site+'wiki/'+(file==='index.html'?'':file));
  }
  files.set('sitemap.xml','<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'+
    urls.sort().map(url=>'  <url><loc>'+url+'</loc></url>').join('\n')+'\n</urlset>\n');
  for (const [file,content] of files) {
    if (existsSync(file) && load(file)===content) continue;
    if (process.argv.includes('--check')) throw Error('Out of date: '+file);
    mkdirSync(dirname(file),{recursive:true});
    write(file,content);
    console.log('Updated '+file);
  }
  console.log(urls.length+' canonical URLs');
}
main().catch(error=>{console.error(error);process.exitCode=1;});
