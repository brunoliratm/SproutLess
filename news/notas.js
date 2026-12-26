// Latest public release first. Keep the notes available offline, without a GitHub request.
(() => {
  const releases = [
    {
      "version": "1.6.0",
      "date": "2026-12-26",
      "pt": {
        "title": "Pipô vira sentinela e Iara controla a correnteza",
        "summary": "Firme o Pipô no chão para disparar sem pausa ou junte os rivais no redemoinho da Iara.",
        "added": [
          "Com Pipô, aperte Q para criar raízes por até 7 s. Mire em terceira pessoa e atire sem pausa. Enquanto estiver fixo, você recebe 15% a mais de dano. O Surto dispara a explosão de pipoca.",
          "Segure o botão direito para erguer o escudo de Iara ou Bóris, se proteger sob a terra com Dina ou manter a raiz de cura da Menta ligada a um aliado.",
          "Depois de cair, acompanhe um aliado até voltar à partida."
        ],
        "changed": [
          "Os comandos padrão agora são Q para a habilidade, E para o impulso e C para o Surto. O atalho F foi removido.",
          "O Q da Iara puxa inimigos para o centro do redemoinho. O da Menta planta um jardim de cura. Silvo mantém a flecha carregada até você soltar o botão.",
          "Os espinhos da Naná seguem a inclinação da mira e deixam ácido. O buquê da Vanda chega mais longe.",
          "Os barris do Fusco avisam pelo pavio. O raio do disparo é de 2,6 m e o do Q, de 3,8 m."
        ],
        "fixed": [
          "A mira do Pipô fica centralizada enquanto ele gira. Passar a mira por uma quina distante deixou de aproximar a câmera.",
          "A investida do Bóris desloca os adversários para os lados. As armas e os braços acompanham melhor o movimento dos personagens."
        ]
      },
      "en": {
        "title": "Pipô digs in and Iara turns the tide",
        "summary": "Root Pipô in place for sustained fire or pull a group of rivals into Iara’s vortex.",
        "added": [
          "Press Q as Pipô to take root for up to 7 seconds. Aim in third person and fire without pausing. You take 15% more damage while rooted. Surge triggers a popcorn blast.",
          "Hold right-click to raise a shield as Iara or Bóris, dig underground as Dina, or keep Menta’s healing root attached to an ally.",
          "When you fall, follow a teammate until you respawn."
        ],
        "changed": [
          "The default controls are Q for your ability, E to dash and C for Surge. The F action has been removed.",
          "Iara’s Q pulls enemies into a vortex. Menta’s Q plants a healing garden. Silvo holds a fully drawn arrow until you release the button.",
          "Naná’s thorns follow your aim up and down and leave acid on impact. Vanda’s bouquet reaches farther.",
          "Watch the fuse on Fusco’s barrels. Primary shots have a 2.6 m blast radius and the Q barrel has a 3.8 m radius."
        ],
        "fixed": [
          "Pipô’s crosshair stays centered as you turn. Aiming past distant corners no longer pulls the camera forward.",
          "Bóris knocks opponents aside when he charges. Arms and weapons now follow character movement more closely."
        ]
      },
      "es": {
        "title": "Pipô echa raíces e Iara controla la corriente",
        "summary": "Fija a Pipô en el suelo para disparar sin pausa o reúne a tus rivales en el remolino de Iara.",
        "added": [
          "Pulsa Q con Pipô para echar raíces hasta 7 s. Apunta en tercera persona y dispara sin pausa. Mientras estés inmóvil, recibes un 15 % más de daño. El Impulso supremo provoca una explosión de palomitas.",
          "Mantén pulsado el botón derecho para levantar el escudo de Iara o Bóris, esconderte bajo tierra con Dina o mantener la raíz de Menta conectada a un aliado para curarlo.",
          "Si caes, sigue a un compañero hasta que reaparezcas."
        ],
        "changed": [
          "Los controles predeterminados son Q para la habilidad, E para esquivar y C para el Impulso supremo. Se eliminó la acción de la tecla F.",
          "La Q de Iara atrae a los enemigos al centro del remolino. La de Menta planta un jardín de curación. Silvo mantiene la flecha cargada hasta que sueltas el botón.",
          "Las espinas de Naná siguen la inclinación de la mira y dejan ácido. El ramo de Vanda llega más lejos.",
          "Fíjate en la mecha de los barriles de Fusco. El radio de explosión es de 2,6 m en el disparo principal y de 3,8 m en la Q."
        ],
        "fixed": [
          "La mira de Pipô se mantiene centrada al girar. Apuntar a una esquina lejana ya no acerca la cámara.",
          "La embestida de Bóris aparta a los rivales. Los brazos y las armas acompañan mejor el movimiento de cada personaje."
        ]
      },
      "art": "sentry"
    },
    {
      "version": "1.5.9",
      "date": "2026-12-25",
      "pt": {
        "title": "Até quatro jogadores na rede local",
        "summary": "Jogue com seus amigos ou enfrente a turma em Batalha, Domínio e Escolta, mesmo entre Windows e Linux.",
        "added": [
          "Escolha seu modo, mapa e personagem na mesma sala para partidas solo e em rede.",
          "Clique em uma vaga para convidar um amigo ou adicionar um bot. Cada convidado deve marcar Pronto.",
          "Em Guardiões do broto, se um amigo sair, um bot assume a planta dele e mantém as melhorias.",
          "No PC, o menu avisa quando há uma nova versão disponível."
        ],
        "changed": [
          "Em Batalha, vença com 40 eliminações ou lidere o placar ao fim de cinco minutos. Em caso de empate, vale a morte súbita.",
          "Os bots se reagrupam perto dos objetivos e reagem aos disparos.",
          "Com a saída de Colheita dourada, agora há seis modos de jogo."
        ],
        "fixed": [
          "Quando uma barreira baixa bloqueia os tiros, os bots procuram outro ângulo para revidar.",
          "Os bots com martelo agora contornam barreiras antes de atacar."
        ]
      },
      "en": {
        "title": "Up to four players on LAN",
        "summary": "Team up or face off in Battle, Domination and Escort, even if some friends use Windows and others use Linux.",
        "added": [
          "Pick a mode, map and character in one lobby for solo and LAN play.",
          "Click an open slot to invite a friend or add a bot. Every guest needs to select Ready.",
          "In Sprout Guardians, if a guest leaves, a bot takes over their plant and keeps its upgrades.",
          "On PC, the menu lets you know when a new version is available."
        ],
        "changed": [
          "In Battle, reach 40 eliminations or lead after five minutes to win. Ties go to sudden death.",
          "Bots regroup near objectives and react to incoming fire.",
          "With Golden Harvest retired, six modes remain."
        ],
        "fixed": [
          "When low cover blocks their shots, bots look for a clear angle to return fire.",
          "Bots with hammers now move around obstacles that block their swings."
        ]
      },
      "es": {
        "title": "Hasta cuatro jugadores en red local",
        "summary": "Forma equipo con tus amigos o enfréntate a ellos en Batalla, Dominio y Escolta, incluso entre Windows y Linux.",
        "added": [
          "Elige modo, mapa y personaje en una misma sala para jugar en solitario o en red.",
          "Haz clic en un espacio libre para invitar a un amigo o añadir un bot. Todos los invitados deben marcar Listo.",
          "En Guardianes del brote, si un invitado se desconecta, un bot toma el control de su planta y conserva las mejoras.",
          "En PC, el menú te avisa cuando hay una nueva versión disponible."
        ],
        "changed": [
          "En Batalla, gana el equipo que consiga 40 eliminaciones o vaya en cabeza tras cinco minutos. Si hay empate, se pasa a muerte súbita.",
          "Los bots se reagrupan cerca de los objetivos y responden al fuego enemigo.",
          "Ahora hay seis modos. Cosecha dorada ya no está disponible."
        ],
        "fixed": [
          "Si un obstáculo bajo bloquea sus disparos, los bots buscan otro ángulo para devolver el fuego.",
          "Los bots con martillo ahora rodean los obstáculos que bloquean sus golpes."
        ]
      },
      "art": "party"
    },
    {
      "version": "1.5.8",
      "date": "2026-12-24",
      "pt": {
        "title": "Sproutless estreia no Windows e no Linux",
        "summary": "Escolha entre 30 personagens e dispute partidas em 12 mapas e sete modos de jogo.",
        "added": [
          "Jogue offline com bots ou em dupla na rede local, inclusive entre Windows e Linux.",
          "Defenda o jardim por 20 ondas em Guardiões do broto. A cada cinco ondas, chega um chefe.",
          "Jogue ao lado de um amigo ou contra ele em Batalha, Domínio e Escolta. Os bots completam as equipes.",
          "Escolha entre português, inglês e espanhol para os textos do jogo."
        ],
        "changed": [],
        "fixed": []
      },
      "en": {
        "title": "Sproutless launches on Windows and Linux",
        "summary": "Pick one of 30 characters and play across 12 maps and seven modes.",
        "added": [
          "Play offline with bots or with a friend over LAN, even between Windows and Linux.",
          "Defend the garden for 20 waves in Sprout Guardians. A boss appears every fifth wave.",
          "Team up with a friend or face off in Battle, Domination and Escort. Bots fill the remaining slots.",
          "Choose English, Portuguese or Spanish for the in-game text."
        ],
        "changed": [],
        "fixed": []
      },
      "es": {
        "title": "Sproutless llega a Windows y Linux",
        "summary": "Elige entre 30 personajes y juega en 12 mapas y siete modos de juego.",
        "added": [
          "Juega sin conexión con bots o con un amigo en red local, incluso entre Windows y Linux.",
          "Defiende el jardín durante 20 oleadas en Guardianes del brote. Cada cinco oleadas aparece un jefe.",
          "Juega con un amigo o enfréntate a él en Batalla, Dominio y Escolta. Los bots completan los equipos.",
          "Elige español, portugués o inglés para los textos del juego."
        ],
        "changed": [],
        "fixed": []
      },
      "art": "launch"
    }
  ];

  const editions = document.querySelector('.editions');
  const list = document.querySelector('[data-news]');
  const categories = {added:'Adições', changed:'Alterações', fixed:'Correções'};
  const entries = editions ? releases : releases.slice(0, 2);
  const dialog = document.querySelector('#news-dialog');

  function story(release, full) {
    const article = document.createElement('article');
    const id = 'v' + release.version;
    const cover = '<div class="news-art ' + release.art + '" aria-hidden="true"><i></i><i></i><i></i><i></i></div>';
    const meta = '<div class="news-byline"><span>' + id + '</span><time datetime="' + release.date + '"></time></div>';
    if (full) {
      article.innerHTML = '<div>' + cover + '</div><div class="changelog">' + meta +
        '<h2 aria-live="polite"></h2><p></p><div class="changes"></div><a class="release-link" target="_blank" rel="noopener noreferrer" href="https://github.com/brunoliratm/SproutLess/releases/tag/' + id +
        '"><span></span><svg aria-hidden="true"><use href="#open"/></svg></a></div>';
    } else {
      article.innerHTML = '<a class="news-link" aria-haspopup="dialog" data-open-news="' + id + '" href="news/#' + id + '">' +
        cover + '<div>' + meta + '<h3></h3><p></p></div></a>';
    }
    return article;
  }

  const stories = entries.map(release => {
    const article = story(release, !!editions);
    if (editions) {
      const link = document.createElement('a');
      article.id = link.textContent = 'v' + release.version;
      article.tabIndex = -1;
      link.href = '#' + article.id;
      editions.append(link);
    }
    list.append(article);
    return article;
  });

  function fill(article, release) {
    const lang = document.documentElement.lang;
    const format = new Intl.DateTimeFormat(lang, {day:'numeric',month:'long',year:'numeric',timeZone:'UTC'});
    const copy = release[lang.split('-')[0]] || release.en;
    article.querySelector('time').textContent = format.format(new Date(release.date));
    article.querySelector('h2,h3').textContent = copy.title;
    article.querySelector('p').textContent = copy.summary;
    const changes = article.querySelector('.changes');
    if (!changes) return;
    article.querySelector('.release-link span').textContent = t('Ver no GitHub');
    changes.replaceChildren();
    for (const [key, name] of Object.entries(categories)) {
      if (!copy[key].length) continue;
      const heading = document.createElement('h3');
      heading.textContent = t(name);
      const items = document.createElement('ul');
      for (const description of copy[key]) {
        const item = document.createElement('li');
        item.textContent = description;
        items.append(item);
      }
      changes.append(heading, items);
    }
  }

  function render() {
    stories.forEach((article, i) => fill(article, entries[i]));
  }
  document.addEventListener('site-language', render);
  render();

  // Direct links still work in a new tab and on browsers without native dialogs.
  if (!dialog?.showModal) return;
  const versions = dialog.querySelector('.news-versions');
  const content = dialog.querySelector('.news-content');
  const choices = releases.map(release => {
    const button = document.createElement('button');
    button.textContent = 'v' + release.version;
    button.onclick = () => select(release);
    versions.append(button);
    return button;
  });
  function select(release) {
    const article = story(release, true);
    fill(article, release);
    content.replaceChildren(article);
    content.scrollTop = 0;
    choices.forEach((button, i) => button.setAttribute('aria-pressed', releases[i] === release));
  }
  let opener;
  for (const link of document.querySelectorAll('[data-open-news]')) {
    link.addEventListener('click', event => {
      if (event.defaultPrevented || event.button || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      opener = link;
      const release = releases.find(r => 'v' + r.version === link.dataset.openNews) || releases[0];
      select(release);
      dialog.showModal();
      choices[releases.indexOf(release)].focus({preventScroll:true});
      versions.scrollLeft = 0;
    });
  }
  dialog.addEventListener('close', () => {
    content.replaceChildren();
    const back = opener.getClientRects().length ? opener : document.querySelector('#menu');
    back.focus({preventScroll:true});
  });
})();
