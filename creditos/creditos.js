// Read the same notices shipped with the demo. The package name identifies its
// category, but each version gets a separate entry and its own complete text.
const categories = [
  ['type', 'Fontes e texto', ['lilita-one-OFL.txt', 'nunito-OFL.txt', 'fontdue', 'ttf-parser']],
  ['cube', 'Gráficos e matemática', ['glow', 'glam', 'core_maths', 'libm']],
  ['picture', 'Imagens e compressão', ['png', 'adler2', 'crc32fast', 'fdeflate', 'flate2', 'miniz_oxide', 'simd-adler32', 'zlib-rs']],
  ['globe', 'Navegador e WebAssembly', ['js-sys', 'web-sys', 'wasm-bindgen', 'wasm-bindgen-macro', 'wasm-bindgen-macro-support', 'wasm-bindgen-shared']],
  ['data', 'Dados e JSON', ['serde', 'serde_core', 'serde_derive', 'serde_json', 'itoa', 'memchr', 'zmij']],
  ['chip', 'Tarefas e memória', ['futures-core', 'futures-task', 'futures-util', 'pin-project-lite', 'bumpalo', 'slab', 'slotmap']],
  ['code', 'Ferramentas de Rust', ['bitflags', 'cfg-if', 'proc-macro2', 'quote', 'rustversion', 'syn', 'unicode-ident', 'version_check']],
  ['file', 'Outras bibliotecas', []]
];
const fonts = {
  'lilita-one-OFL.txt': ['Lilita One', 'Juan Montoreano'],
  'nunito-OFL.txt': ['Nunito', 'The Nunito Project Authors']
};
const byId = id => document.getElementById(id);
const filters = byId('filters'), choose = byId('choose');
const query = byId('query'), clear = byId('clear');
const notices = byId('notices'), retry = byId('retry');
const groups = [];
let current, records = [];

function normalize(value) {
  return value.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim();
}

function parse(text) {
  // The heading between fonts and crates, and the standard-library pointer
  // after the last crate, are not part of the respective license texts.
  const sections = text.replace(/\r\n/g, '\n').split(/^--- ([^\n]+) ---$/m);
  const items = [];
  for (let i = 1; i < sections.length; i += 2) {
    const [key, version] = sections[i].split(' ');
    const body = sections[i+1].split(/^(?:Bibliotecas Rust e dependências de compilação|Biblioteca padrão Rust:)/m)[0].trim();
    const font = fonts[key];
    const name = font ? font[0] : key;
    const author = font ? font[1] : version;
    const license = font ? 'SIL OFL 1.1' : body.match(/^Licença: (.+)$/m)?.[1];
    if (!body || !name || !author || !license) throw Error('Invalid notice');
    items.push({
      key, name, author, license, body, font,
      id: 'license-' + (version ? key + '-' + version : key),
      search: normalize([name, author, license, font ? 'SIL Open Font License' : ''].join(' '))
    });
  }
  if (!items.length) throw Error('No notices');
  return items;
}

function make(tag, className, text) {
  const element = document.createElement(tag);
  element.className = className;
  element.textContent = text;
  return element;
}
function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  const use = document.createElementNS(svg.namespaceURI, 'use');
  svg.setAttribute('aria-hidden', 'true');
  use.setAttribute('href', '#' + name);
  svg.append(use);
  return svg;
}

function entry(item) {
  const row = document.createElement('details');
  row.id = item.id;
  const title = document.createElement('summary');
  const sample = make('span', 'sample', item.font ? 'Aa' : '');
  sample.setAttribute('aria-hidden', 'true');
  if (!item.font) sample.append(icon('code'));
  const name = make('span', 'name', item.name);
  name.append(make('small', '', item.author));
  const plus = make('span', 'plus', '');
  plus.setAttribute('aria-hidden', 'true');
  title.append(sample, name, make('span', 'license', item.license), plus);
  const full = make('pre', '', item.body);
  full.lang = 'en';
  full.tabIndex = 0;
  full.setAttribute('aria-label', item.name + ' · ' + item.author);
  row.append(title, full);
  return row;
}

function groupItems() {
  const remaining = new Set(records);
  for (const [symbol, label, names] of categories) {
    const items = names.length ? names.flatMap(key => records.filter(r => r.key === key)) : [...remaining];
    if (!items.length) continue;
    for (const item of items) remaining.delete(item);
    const button = document.createElement('button');
    button.setAttribute('aria-controls', 'notices');
    const caption = make('span', '', t(label));
    button.append(icon(symbol), caption, make('small', '', items.length));
    const group = { label, items, button, caption };
    button.onclick = () => {
      current = group;
      query.value = '';
      closeCategories();
      render();
      const start = choose.offsetWidth ? choose : byId('heading');
      if (start.getBoundingClientRect().top < document.querySelector('.top').offsetHeight) {
        start.scrollIntoView({block: 'start'});
      }
    };
    filters.append(button);
    groups.push(group);
  }
  current = groups[0];
}

function localize() {
  query.placeholder = t('Buscar por nome ou licença');
  for (const group of groups) group.caption.textContent = t(group.label);
  if (!current) {
    notices.textContent = t(retry.hidden ? 'Carregando licenças…' :
      'Não foi possível carregar as licenças. Consulte os documentos originais.');
    return;
  }
  const heading = t(normalize(query.value) ? 'Resultados da busca' : current.label);
  byId('heading').textContent = heading;
  const total = notices.childElementCount;
  byId('status').textContent = heading + ' · ' + total;
  if (!total) notices.textContent = t('Nenhum resultado. Tente outro nome ou licença.');
}
function render() {
  const term = normalize(query.value);
  const items = term ? records.filter(item => item.search.includes(term)) : current.items;
  clear.hidden = !query.value;
  for (const group of groups) group.button.setAttribute('aria-pressed', !term && group === current);
  notices.replaceChildren(...items.map(entry));
  localize();
}

function closeCategories() {
  if (filters.contains(document.activeElement) && choose.offsetWidth) choose.focus({preventScroll:true});
  choose.setAttribute('aria-expanded', 'false');
}
choose.onclick = () => choose.setAttribute('aria-expanded', choose.getAttribute('aria-expanded') !== 'true');
choose.parentElement.onkeydown = e => {
  if (e.key === 'Escape') closeCategories();
};
query.onfocus = closeCategories;
query.oninput = render;
clear.onclick = () => {
  query.value = '';
  render();
  query.focus();
};
document.addEventListener('site-language', localize);

async function load() {
  retry.hidden = true;
  localize();
  try {
    const response = await fetch(byId('original').href);
    if (!response.ok) throw Error(response.status);
    records = parse(await response.text());
  } catch {
    retry.hidden = false;
    localize();
    return;
  }
  groupItems();
  choose.hidden = false;
  query.parentElement.hidden = false;
  render();
}
retry.onclick = load;
load();
