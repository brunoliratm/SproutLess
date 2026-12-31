// Latest public release first. Keep the notes available offline, without a GitHub request.
(() => {
  const releases = [
    {
      "version": "1.7.0",
      "date": "2026-12-30",
      "pt": {
        "title": "Três visuais para cada personagem",
        "summary": "Vista a Naná de exploradora ou o Doca de viking. Cada um dos 30 personagens tem o visual original, uma nova combinação de cores e um figurino próprio.",
        "added": [
          "Abra Jogar → Personagem → Visuais. Clique no visual que quiser usar. Arraste o personagem para girá-lo e segure C para ver o Surto. O jogo salva a escolha de cada personagem. Todos os visuais mantêm a mesma velocidade, o mesmo dano e a mesma área de acerto.",
          "Em rede local, duas pessoas podem jogar com o mesmo personagem e usar visuais diferentes. Instale a revisão mais recente em todos os PCs da sala, mesmo que o menu já mostre 1.7.0.",
          "Os mirantes têm um muro baixo voltado para o objetivo. Use a ponta mais alta para se proteger ou desça pelo outro lado para voltar ao caminho principal."
        ],
        "changed": [
          "Na Escolta, se um zumbi empurra a carga sozinho, outro pode ajudar quando o primeiro fica com menos de 72% de vida ou uma planta entra na disputa.",
          "O Shift deixou de acelerar o personagem, e os bots de equipe perderam a aceleração temporária. Para se esquivar, use o Impulso com E na direção do movimento.",
          "O placar da Escolta, a barra de vida e o nome do local agora aparecem sem os painéis escuros ao fundo.",
          "Quando um aliado recupera vida ou ganha escudo, o efeito aparece junto a ele. Fica mais fácil ver quem recebeu ajuda em meio aos disparos."
        ],
        "fixed": [
          "O WASD voltou à velocidade da 1.6.1. O Doca anda a 7,05 m/s. As passadas acompanham o movimento, inclusive para os lados.",
          "Ao mirar com o botão direito, as armas da Lira e da Íria apontam na direção dos disparos.",
          "Em primeira pessoa, as folhas do Pipô Xerife continuam ligadas à base, e as pétalas da Carmela abrem entre as bananas sem atravessar a casca.",
          "Os cartões de melhoria entre ondas têm fundo uniforme. Surto acelerado usa o mesmo raio lilás da barra de habilidades.",
          "Aperte Q de novo com a Naná e dê um passo para o lado. Os espinhos agora acompanham o movimento dela na volta e param ao atingir uma parede, inclusive em rede local."
        ]
      },
      "en": {
        "title": "Three skins for every character",
        "summary": "Dress Naná as an explorer or Doca as a Viking. Each of the 30 characters has an original look, a new color scheme and a costume.",
        "added": [
          "Open Play → Character → Skins. Click a skin to equip it. Drag to rotate the character and hold C to preview Surge. The game remembers your choice for each character. All three skins keep that character’s speed, damage and hitbox.",
          "Two players in a LAN match can pick the same character and wear different skins. Install the latest build on every PC in the room, even if the menu already shows 1.7.0.",
          "Hilltop lookouts have a low wall facing the objective. Take cover behind the high end or head down the other side to rejoin the main path."
        ],
        "changed": [
          "In Escort, a second zombie can help a lone pusher when the first drops below 72% health or a plant contests the payload.",
          "Shift no longer makes you sprint. Team bots also lost their temporary speed boost. Press E while moving to dash in that direction.",
          "We removed the dark panels behind the Escort scoreboard, health bar and location name.",
          "Healing and shield effects now appear around the teammate who receives them, so you can see who got help in a firefight."
        ],
        "fixed": [
          "WASD movement is back to its 1.6.1 speed. Doca walks at 7.05 m/s. Footsteps match the distance traveled, even when strafing.",
          "When you hold right-click to aim, Lira and Íria point their weapons along the path of their shots.",
          "In first person, Sheriff Pipô’s leaves stay attached, and Carmela’s petals open between the bananas without clipping through the peel.",
          "Upgrade cards between waves now have a solid background. Faster Surge uses the same lilac lightning bolt as the ability bar.",
          "Naná’s spines now follow her as she moves after recalling them. Walls block the return path, including in LAN matches."
        ]
      },
      "es": {
        "title": "Tres aspectos para cada personaje",
        "summary": "Viste a Naná de exploradora o a Doca de vikingo. Cada uno de los 30 personajes tiene su aspecto original, una nueva combinación de colores y un traje propio.",
        "added": [
          "Abre Jugar → Personaje → Aspectos. Haz clic en el aspecto que quieras usar. Arrastra al personaje para girarlo y mantén pulsada la tecla C para ver el Impulso supremo. El juego guarda tu elección para cada personaje. Los tres aspectos mantienen la velocidad, el daño y la zona de impacto del personaje.",
          "En red local, dos jugadores pueden elegir el mismo personaje y usar aspectos distintos. Instala la última revisión en todos los equipos de la sala, aunque el menú ya muestre la versión 1.7.0.",
          "Los miradores tienen un muro bajo orientado hacia el objetivo. Cúbrete en el extremo más alto o baja por el otro lado para volver al camino principal."
        ],
        "changed": [
          "En Escolta, un segundo zombi puede ayudar al que empuja la carga solo si su salud baja del 72% o una planta disputa la carga.",
          "Mayús ya no sirve para correr. Los bots de equipo también pierden el aumento temporal de velocidad. Pulsa E mientras te mueves para esquivar en esa dirección.",
          "Se han retirado los fondos oscuros del marcador de Escolta, la barra de vida y el nombre del lugar.",
          "Los efectos de curación y escudo aparecen alrededor del aliado que los recibe. Así es más fácil ver a quién has ayudado en pleno combate."
        ],
        "fixed": [
          "El movimiento con WASD recupera la velocidad de la versión 1.6.1. Doca camina a 7,05 m/s. Los pasos se ajustan a la distancia recorrida, incluso al moverse de lado.",
          "Al mantener pulsado el botón derecho para apuntar, las armas de Lira e Íria se orientan en la dirección de los disparos.",
          "En primera persona, las hojas de Pipô con el aspecto de Sheriff se mantienen unidas al tallo. Los pétalos de Carmela se abren entre los plátanos sin atravesar la cáscara.",
          "Las tarjetas de mejora entre oleadas tienen un fondo uniforme. Impulso supremo acelerado usa el mismo rayo lila que la barra de habilidades.",
          "Al pulsar Q por segunda vez, las espinas de Naná siguen sus movimientos en el camino de vuelta. Las paredes las detienen, incluso en partidas en red local."
        ]
      },
      "art": "skins"
    },
    {
      "version": "1.6.1",
      "date": "2026-12-26",
      "pt": {
        "title": "Novos sons para as batalhas e poças menores",
        "summary": "Ouça a trilha de cada mapa e fique de olho no chão. Agora basta um passo mais curto para escapar do ácido da Cecê e do Gosmo.",
        "added": [
          "Cada um dos 12 mapas ganhou uma trilha própria. A música muda quando chega um chefe ou a partida entra na prorrogação.",
          "O menu tem um novo tema. Armas, habilidades e ambientes também ganharam novos sons."
        ],
        "changed": [
          "Cecê e Gosmo deixam poças menores. A borda visível fica dentro da área que causa dano.",
          "Serena precisa mirar o pólen mais perto do grupo. As cascas da Carmela e o granizo do Nival também cobrem menos espaço."
        ],
        "fixed": [
          "Os disparos rápidos voltaram a ser ouvidos por quem está perto, mesmo quando a rede entrega vários tiros de uma vez."
        ]
      },
      "en": {
        "title": "New battle music and smaller acid pools",
        "summary": "Listen for a different score on each map. A shorter sidestep now gets you clear of Cecê’s and Gosmo’s acid.",
        "added": [
          "Each of the 12 maps has its own music. The score changes when a boss arrives or a match goes into overtime.",
          "The main menu has a new theme. Weapons, abilities and map ambience have new sounds, too."
        ],
        "changed": [
          "Cecê and Gosmo leave smaller pools. The visible edge stays inside the damage radius.",
          "Aim Serena’s pollen closer to the group. Carmela’s peels and Nival’s hail also cover less ground."
        ],
        "fixed": [
          "Nearby players can hear each shot in a burst, even when several shots arrive in the same network update."
        ]
      },
      "es": {
        "title": "Nueva música de combate y charcos más pequeños",
        "summary": "Cada mapa tiene su propia música. Ahora basta un paso más corto para salir del ácido de Cecê y Gosmo.",
        "added": [
          "Los 12 mapas tienen música propia. La banda sonora cambia cuando aparece un jefe o la partida entra en la prórroga.",
          "El menú principal tiene un tema nuevo. También hay nuevos sonidos para las armas, las habilidades y los entornos."
        ],
        "changed": [
          "Cecê y Gosmo dejan charcos más pequeños. El borde visible se mantiene dentro del radio de daño.",
          "Apunta el polen de Serena más cerca del grupo. Las cáscaras de Carmela y el granizo de Nival también cubren menos terreno."
        ],
        "fixed": [
          "Los jugadores cercanos oyen cada disparo de la ráfaga aunque varios lleguen en la misma actualización de red."
        ]
      },
      "art": "echo",
      "balance": [
        ["nerf", 3, 1.25, "m", "Cecê · Poça de ácido (raio)", "Cecê · Acid pool (radius)", "Cecê · Charco de ácido (radio)"],
        ["nerf", 2.5, 1.25, "m", "Cecê · Impacto (raio)", "Cecê · Impact (radius)", "Cecê · Impacto (radio)"],
        ["nerf", 3.2, 2.25, "m", "Cecê · Nuvem corrosiva (raio)", "Cecê · Corrosive cloud (radius)", "Cecê · Nube corrosiva (radio)"],
        ["nerf", 2.45, 1.05, "m", "Gosmo · Poça de ácido (raio)", "Gosmo · Acid pool (radius)", "Gosmo · Charco de ácido (radio)"],
        ["nerf", 2.5, 1.05, "m", "Gosmo · Impacto (raio)", "Gosmo · Impact (radius)", "Gosmo · Impacto (radio)"],
        ["nerf", 3.35, 2.25, "m", "Quincas · Coco (raio)", "Quincas · Coconut (radius)", "Quincas · Coco (radio)"],
        ["nerf", 3.55, 2.4, "m", "Carmela · Banana (raio)", "Carmela · Banana (radius)", "Carmela · Banana (radio)"],
        ["nerf", 4.6, 3, "m", "Carmela · Cascas (raio)", "Carmela · Peels (radius)", "Carmela · Cáscaras (radio)"],
        ["nerf", 4.55, 3, "m", "Melô · Melancia (raio)", "Melô · Watermelon (radius)", "Melô · Sandía (radio)"],
        ["nerf", 3.65, 2.5, "m", "Melô · cada fruta do morteiro (raio)", "Melô · Each mortar hit (radius)", "Melô · Cada impacto de mortero (radio)"],
        ["nerf", 6.6, 4, "m", "Serena · Pólen (raio)", "Serena · Pollen (radius)", "Serena · Polen (radio)"],
        ["nerf", 3.4, 2.25, "m", "Nival · Estilhaço (raio)", "Nival · Ice shard (radius)", "Nival · Esquirla de hielo (radio)"],
        ["nerf", 5.5, 3.5, "m", "Nival · Granizo do jogador (raio)", "Nival · Player hail (radius)", "Nival · Granizo del jugador (radio)"],
        ["nerf", 3.75, 2.8, "m", "Nival · Granizo do bot (raio)", "Nival · Bot hail (radius)", "Nival · Granizo del bot (radio)"]
      ]
    },
    {
      "version": "1.6.0",
      "date": "2026-12-26",
      "pt": {
        "title": "Pipô vira sentinela e Iara controla a correnteza",
        "summary": "Firme o Pipô no chão para disparar sem pausa ou junte os rivais no redemoinho da Iara.",
        "added": [
          "Pipô trocou a explosão do Q pelo modo sentinela. Firme as raízes e mire em terceira pessoa por até 7 s. Você dispara sem pausas e recebe 15% a mais de dano. A pipoca explode 0,75 s depois de ativar o Surto.",
          "Segure o botão direito para erguer o escudo de Iara ou Bóris, se proteger sob a terra com Dina ou manter a raiz de cura da Menta ligada a um aliado.",
          "Depois de cair, acompanhe um aliado até voltar à partida.",
          "Cinco Surtos ganharam efeitos automáticos. Naná dispara espinhos extras, Cauê devolve impactos frontais com a casca fechada, Fusco espalha estilhaços, Fumaça solta vapor e Kuro projeta um corte de sombra."
        ],
        "changed": [
          "Q ativa a habilidade, E dá impulso e C ativa o Surto com um toque. A ação do F saiu do jogo.",
          "Iara trocou a folha no Q por um redemoinho. Mire no chão a até 8 m para reunir os rivais, causar 30 de dano e aplicar lentidão por 1,2 s. A folha passou para o botão direito.",
          "Menta sempre planta o jardim com Q, mesmo quando há um aliado ferido. Segure o botão direito para curar pela raiz.",
          "Lira causa dano e lentidão num raio de 3 m assim que o broto nasce. Use Q de novo em até 3,5 s para ligar os brotos com pulsos de gelo.",
          "Naná lança os sete espinhos na inclinação da mira, em um leque mais fechado. O ácido causa 24 de dano em 3 s. Outro acerto renova a duração sem acumular o dano.",
          "Vanda lança os botões mais longe pela rota. Cada um pode curar um aliado a até 2,4 m. Os que sobram florescem e curam em área.",
          "Silvo segura a flecha na força máxima até você soltar o botão de ataque. O rastro de lodo do Gosmo deixa os adversários mais lentos.",
          "Fusco avisa pelo pavio e pelas faíscas. Os círculos vermelhos saíram e as cargas menores agora caem mais perto do barril."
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
          "Pipô’s Q now turns him into a sentry for up to 7 s. Aim in third person and fire continuously while rooted. You take 15% more damage. The popcorn blast moved to Surge and goes off after 0.75 s.",
          "Hold right-click to raise a shield as Iara or Bóris, dig underground as Dina, or keep Menta’s healing root attached to an ally.",
          "When you fall, follow a teammate until you respawn.",
          "Five Surges gain automatic effects. Naná fires extra thorns, Cauê reflects frontal hits with his shell closed, Fusco scatters shrapnel, Fumaça vents steam and Kuro sends out a shadow slash."
        ],
        "changed": [
          "Q uses your ability, E dashes and one press of C activates Surge. The F action has been removed.",
          "Iara swapped her Q shield for a vortex. Aim at the ground up to 8 m away to pull rivals together, deal 30 damage and slow them for 1.2 s. Hold right-click to raise the leaf.",
          "Menta always plants a healing garden with Q, even near an injured ally. Hold right-click to heal through the root.",
          "Lira damages and slows enemies within 3 m as soon as the sprout appears. Press Q again within 3.5 s to link sprouts with pulses of ice.",
          "Naná fires seven thorns in a tighter fan that follows your aim up or down. Acid deals 24 damage over 3 s. Further hits refresh the duration without stacking damage.",
          "Vanda sends flower buds farther down the lane. Each bud can heal an ally within 2.4 m. Leftover buds bloom and heal nearby teammates.",
          "Silvo holds a fully drawn arrow until you release the attack button. Gosmo’s slime trail slows enemies who cross it.",
          "Fusco’s barrels now warn you with a burning fuse and sparks. The red circles are gone and smaller charges land closer to the barrel."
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
          "La Q de Pipô lo convierte en centinela hasta 7 s. Apunta en tercera persona y dispara sin pausas. Recibes un 15 % más de daño. Las palomitas ahora explotan 0,75 s después de activar el Impulso supremo.",
          "Mantén pulsado el botón derecho para levantar el escudo de Iara o Bóris, esconderte bajo tierra con Dina o mantener la raíz de Menta conectada a un aliado para curarlo.",
          "Si caes, sigue a un compañero hasta que reaparezcas.",
          "Cinco Impulsos supremos ganan efectos automáticos. Naná dispara espinas extra, Cauê devuelve impactos frontales con la cáscara cerrada, Fusco dispersa metralla, Fumaça suelta vapor y Kuro lanza un corte de sombra."
        ],
        "changed": [
          "Q usa la habilidad, E permite esquivar y C activa el Impulso supremo con un toque. Se eliminó la acción de F.",
          "Iara cambia el escudo de la Q por un remolino. Apunta al suelo a un máximo de 8 m para reunir a los rivales, infligir 30 de daño y ralentizarlos durante 1,2 s. Mantén el botón derecho para alzar la hoja.",
          "Menta siempre planta el jardín de curación con Q, incluso cerca de un aliado herido. Mantén el botón derecho para curar a través de la raíz.",
          "Lira daña y ralentiza a los rivales a 3 m al plantar el brote. Vuelve a pulsar Q en 3,5 s para conectar los brotes con pulsos de hielo.",
          "Naná lanza siete espinas en un abanico más estrecho que sigue la inclinación de la mira. El ácido inflige 24 de daño en 3 s. Otro impacto renueva la duración sin acumular daño.",
          "Vanda lanza los capullos más lejos. Cada uno puede curar a un aliado a 2,4 m. Los que sobran florecen y curan en área.",
          "Silvo mantiene la flecha a máxima potencia hasta que sueltas el botón de ataque. El rastro de lodo de Gosmo ralentiza a los enemigos.",
          "La mecha y las chispas avisan de la explosión de los barriles de Fusco. Desaparecen los círculos rojos y las cargas pequeñas caen más cerca del barril."
        ],
        "fixed": [
          "La mira de Pipô se mantiene centrada al girar. Apuntar a una esquina lejana ya no acerca la cámara.",
          "La embestida de Bóris aparta a los rivales. Los brazos y las armas acompañan mejor el movimiento de cada personaje."
        ]
      },
      "art": "sentry",
      "balance": [
        ["buff", 8, 14, "m", "Naná · Alcance da coroa", "Naná · Crown range", "Naná · Alcance de la corona"],
        ["buff", 0.76, 2.4, "m", "Vanda · Alcance de cura do botão", "Vanda · Bud healing range", "Vanda · Alcance de curación del capullo"],
        ["buff", 2.6, 3.8, "m", "Vanda · Raio da floração", "Vanda · Bloom radius", "Vanda · Radio de floración"],
        ["buff", 18, 14, "s", "Iara · Recarga do Q", "Iara · Q cooldown", "Iara · Recarga de la Q"],
        ["nerf", 4.2, 2.6, "m", "Fusco · Raio do tiro principal", "Fusco · Primary blast radius", "Fusco · Radio del disparo principal"],
        ["nerf", 6, 3.8, "m", "Fusco · Raio do Q do jogador", "Fusco · Player Q blast radius", "Fusco · Radio de la Q del jugador"],
        ["nerf", 5, 3.8, "m", "Fusco · Raio do Q do bot", "Fusco · Bot Q blast radius", "Fusco · Radio de la Q del bot"],
        ["nerf", 2.15, 1.55, "m", "Fusco · Raio de cada carga", "Fusco · Blast radius per charge", "Fusco · Radio de cada carga"]
      ]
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
          "Com a saída de Colheita dourada, agora há seis modos de jogo.",
          "Bóris alcança mais longe e cobre um arco maior com o martelo."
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
          "With Golden Harvest retired, six modes remain.",
          "Bóris can reach farther and hit rivals in a wider arc."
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
          "Ahora hay seis modos. Cosecha dorada ya no está disponible.",
          "Bóris alcanza más lejos y golpea en un arco más amplio."
        ],
        "fixed": [
          "Si un obstáculo bajo bloquea sus disparos, los bots buscan otro ángulo para devolver el fuego.",
          "Los bots con martillo ahora rodean los obstáculos que bloquean sus golpes."
        ]
      },
      "art": "party",
      "balance": [
        ["rule", 2, 4, "", "Jogadores na LAN em modos 4 × 4", "LAN players in 4v4 modes", "Jugadores en LAN en modos 4 contra 4"],
        ["rule", 25, 40, "", "Batalha · Eliminações para vencer", "Battle · Eliminations to win", "Batalla · Eliminaciones para ganar"],
        ["rule", 4, 5, "min", "Batalha · Duração", "Battle · Time limit", "Batalla · Tiempo límite"],
        ["buff", 3.05, 3.6, "m", "Bóris · Alcance do martelo", "Bóris · Hammer reach", "Bóris · Alcance del martillo"],
        ["buff", 100, 120, "°", "Bóris · Arco do golpe", "Bóris · Swing arc", "Bóris · Arco del golpe"]
      ]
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
        '<h2 aria-live="polite"></h2><p></p></div><div class="patch"><div class="changes"></div><a class="release-link" target="_blank" rel="noopener noreferrer" href="https://github.com/brunoliratm/SproutLess/releases/tag/' + id +
        '"><span></span><svg aria-hidden="true"><use href="#open"/></svg></a></div>';
    } else {
      article.innerHTML = '<a class="news-link" aria-haspopup="dialog" data-open-news="' + id + '" href="news/#' + id + '">' +
        cover + '<div>' + meta + '<h3></h3><p></p></div></a>';
    }
    return article;
  }

  const stories = list.querySelector('article') ? [] : entries.map(release => {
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

  // Only compare consecutive public versions. The launch entry has no baseline.
  const groups = {
    buff: ['Buffs', 'Buffs', 'Mejoras'],
    nerf: ['Nerfs', 'Nerfs', 'Debilitamientos'],
    rule: ['Regras da partida', 'Match rules', 'Reglas de la partida']
  };

  function comparison(release, lang, kind, rows) {
    const locale = {pt:0, en:1, es:2}[lang.split('-')[0]] ?? 1;
    const previous = releases[releases.indexOf(release) + 1];
    const format = new Intl.NumberFormat(lang);
    const table = document.createElement('table');
    table.className = 'balance';
    table.dataset.group = kind;
    const caption = table.createCaption();
    caption.textContent = groups[kind][locale];
    const row = table.createTHead().insertRow();
    const name = ['Ajuste', 'Change', 'Ajuste'][locale];
    for (const text of [name, 'v' + previous.version, 'v' + release.version]) {
      const th = document.createElement('th');
      th.scope = 'col';
      th.textContent = text;
      row.append(th);
    }
    const body = table.createTBody();
    // A shorter cooldown is a buff. Direction alone cannot describe a balance change.
    const impact = {buff:['Melhoria','Buff','Mejora'], nerf:['Enfraquecimento','Nerf','Debilitamiento']};
    for (const [, before, after, unit, ...names] of rows) {
      const line = body.insertRow();
      const label = document.createElement('th');
      label.scope = 'row';
      label.textContent = names[locale];
      line.append(label);
      const suffix = unit && unit !== '°' ? ' ' + unit : unit;
      line.insertCell().textContent = format.format(before) + suffix;
      const current = line.insertCell();
      current.textContent = format.format(after) + suffix;
      if (impact[kind]) {
        current.className = kind;
        current.title = impact[kind][locale];
        current.setAttribute('aria-label', current.textContent + ' · ' + current.title);
      }
    }
    return table;
  }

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
    if (release.balance) {
      for (const kind of Object.keys(groups)) {
        const rows = release.balance.filter(row => row[0] === kind);
        if (rows.length) changes.append(comparison(release, lang, kind, rows));
      }
    }
    for (const [key, name] of Object.entries(categories)) {
      if (!copy[key].length) continue;
      const heading = document.createElement('h3');
      heading.textContent = t(name);
      const items = document.createElement('ul');
      for (const description of copy[key]) {
        const item = document.createElement('li');
        const hero = /^(Naná|Lira|Iara|Menta|Vanda|Silvo|Fusco|Pipô|Bóris|Cecê|Serena)(?= |’)/.exec(description);
        if (hero) {
          const name = document.createElement('strong');
          name.textContent = hero[0];
          item.append(name, description.slice(hero[0].length));
        } else item.textContent = description;
        items.append(item);
      }
      changes.append(heading, items);
    }
  }

  stories.forEach((article, i) => fill(article, entries[i]));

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
