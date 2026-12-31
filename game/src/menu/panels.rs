use super::*;
use crate::controls::Ability;

impl Menu {
    fn panel(&mut self, p: &mut Paint, title: &str) {
        p.block(p.frame, DEEP.a(0.85));
        self.back(p);
        p.title(title, 63., 119., 52., CREAM);
        p.block(r(62., 162., 1155., 2.), PALE.a(0.28));
    }
    pub(super) fn career(&mut self, p: &mut Paint, profile: &Profile) {
        self.panel(p, "Carreira");
        let medals = profile.medals();
        let won = medals.iter().filter(|m| m.done()).count();
        p.icon("star", 1012., 58., 32., GOLD);
        p.title(&format!("Nível {}", profile.level()), 1042., 58., 25., GOLD);
        p.slant(r(998., 90., 205., 12.), 2., PALE.a(0.22));
        p.slant(
            r(998., 90., 205. * (profile.xp % 1000) as f32 / 1000., 12.),
            2.,
            LIME,
        );
        p.body(
            &format!("{} / 1000 XP", profile.xp % 1000),
            998.,
            125.,
            17.,
            PALE,
        );
        for (i, (label, n)) in [
            ("Partidas", profile.games),
            ("Vitórias", profile.wins),
            ("Eliminações", profile.kills),
            ("Chefes", profile.bosses),
            ("Tiros na cabeça", profile.heads),
            ("Melhor sequência", profile.combo),
        ]
        .iter()
        .enumerate()
        {
            let x = 62. + i as f32 * 196.;
            p.title(&n.to_string(), x, 202., 35., LIME);
            p.body(label, x, 236., 17., CREAM);
        }
        p.title("Conquistas", 62., 302., 32., WHITE);
        p.title(&format!("{won} / {}", medals.len()), 260., 303., 23., GOLD);
        for (i, m) in medals.iter().enumerate() {
            let x = 64. + (i % 3) as f32 * 393.;
            let y = 356. + (i / 3) as f32 * 83.;
            let color = if m.done() { GOLD } else { PALE };
            p.icon(m.id, x + 20., y + 11., 32., color);
            p.title(m.name, x + 52., y, 22., if m.done() { GOLD } else { CREAM });
            p.body(m.goal, x + 52., y + 25., 15.5, PALE);
            p.block(r(x + 53., y + 45., 271., 4.), PALE.a(0.18));
            p.block(
                r(x + 53., y + 45., 271. * m.value as f32 / m.total as f32, 4.),
                LIME,
            );
            if m.done() {
                p.icon("check", x + 332., y, 19., LIME)
            } else {
                p.right(&format!("{}/{}", m.value, m.total), x + 342., y, 15., PALE)
            }
        }
    }
    pub(super) fn guide(&mut self, p: &mut Paint, profile: &Profile) {
        self.panel(p, "Como jogar");
        let k = &profile.settings;
        let movement = (0..4).map(|i| k.key(i)).collect::<Vec<_>>().join("  ");
        let targets = format!("{}  /  {}", k.key(8), k.key(9));
        let keys = [
            ("Movimento", movement.as_str()),
            ("Olhar ao redor", "Mouse"),
            ("Atirar", "Botão esquerdo"),
            ("Mirar ou se defender", "Botão direito"),
            ("Pular", k.key(4)),
            ("Recarregar", k.key(5)),
            ("Poder do personagem", k.key(Ability::Power.key())),
            ("Impulso", k.key(Ability::Dash.key())),
            ("Surto", k.key(Ability::Surge.key())),
            #[cfg(not(target_arch = "wasm32"))]
            ("Alvo e movimento no treino", &targets),
            ("Trocar semente, plantar ou reparar", &targets),
            ("Pausar", "Esc  /  P"),
        ];
        for (i, (name, key)) in keys.iter().enumerate() {
            let y = 194. + i as f32 * 40.;
            p.body(name, 68., y, 19., CREAM);
            p.right(key, 553., y, 21., GOLD);
            p.block(r(65., y + 20., 490., 1.), PALE.a(0.17));
        }
        for (i, (symbol, head, caption, accent)) in [
            ("target", "Na mira", "Segure o botão direito para mirar. Menta cura, Dina se recolhe e Iara e Bóris erguem escudos.", LIME),
            ("sprout", "Use a cobertura", "Entre nas construções para escapar do fogo cruzado. O barulho dos passos e dos tiros pode atrair a horda.", LIME),
            ("bolt", "Antecipe a habilidade", "Toque para usar ou segure a tecla para ver o efeito. Solte para confirmar. O botão direito cancela sem gastar.", LIME),
            ("bolt", "Surto", if cfg!(target_arch = "wasm32") { "Carregue com dano, apoio e objetivos. Ative aos 100%." } else { "Carregue com dano, apoio e objetivos. Ative aos 100%. No treino, a carga retorna ao fim do efeito." }, rgb(0xd9abff)),
            ("flag", "Escolha seu lado", if cfg!(target_arch = "wasm32") { "Escolha plantas ou zumbis em Batalha e Escolta. Aliados são azuis e rivais são vermelhos no radar." } else { "Escolha plantas ou zumbis em Treino, Batalha, Escolta e Domínio. Aliados são azuis e rivais são vermelhos no radar." }, LIME),
        ].into_iter().enumerate() {
            let y = 194. + i as f32 * 85.;
            p.icon(symbol, 644., y, 29., accent);
            p.title(head, 677., y, 24., accent);
            p.para(caption, r(677., y + 29., 515., 60.), 17., CREAM);
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.button(
            p,
            r(671., 636., 345., 57.),
            "Campo de treino",
            Act::Training,
            "target",
            GOLD,
        );
        #[cfg(target_arch = "wasm32")]
        self.button(
            p,
            r(671., 636., 345., 57.),
            "Escolher modo",
            Act::Go(Page::Setup),
            "play",
            GOLD,
        );
    }

    pub(super) fn options(&mut self, p: &mut Paint, profile: &Profile) {
        self.panel(p, "Opções");
        let s = &profile.settings;
        for (i, (text, icon)) in [
            ("Imagem", "monitor"),
            ("Mira e som", "target"),
            ("Controles", "key"),
            ("Sobre", "sprout"),
        ]
        .iter()
        .enumerate()
        {
            let d = r(55., 194. + i as f32 * 57., 303., 52.);
            let t = self.hit(d, Act::Option(i));
            let active = i == self.option;
            if active {
                p.sprite("ribbon", d, GOLD);
            }
            let c = if active {
                INK
            } else if t > 0.15 {
                GOLD
            } else {
                CREAM
            };
            p.icon(icon, d.x + 37., d.cy(), 27., c);
            p.title(text, d.x + 64., d.cy(), 28., c);
        }
        // Always reachable, including from the pause menu and every tab.
        let selector = r(55., 470., 303., 56.);
        let focus = self.hit(selector, Act::Change(Change::Language));
        let ink = if focus > 0.1 { GOLD } else { CREAM };
        p.icon("translate", 92., 449., 26., LIME);
        p.body("Idioma", 119., 449., 19., PALE);
        p.slant(selector, 4., PALE.a(0.08 + 0.09 * focus));
        p.icon("left", 82., selector.cy(), 22., LIME);
        p.center(s.language.name(), selector.cx(), selector.cy(), 22., ink);
        p.icon("next", 331., selector.cy(), 22., LIME);
        self.plain(
            p,
            r(55., 615., 275., 55.),
            "Restaurar padrões",
            Act::Restore,
        );
        p.block(r(385., 192., 2., 480.), PALE.a(0.18));
        if self.option == 3 {
            p.sprite("title", r(576., 194., 450., 238.), WHITE);
            let version = format!("{} {}", p.language.text("Versão"), env!("CARGO_PKG_VERSION"));
            p.mid(&version, 801., 450., 21., PALE);
            self.button(
                p,
                r(588., 497., 426., 60.),
                "Site oficial",
                Act::OpenLink("https://brunoliratm.github.io/SproutLess/"),
                "",
                LIME,
            );
            self.button(
                p,
                r(588., 579., 426., 60.),
                "Repositório no GitHub",
                Act::OpenLink("https://github.com/brunoliratm/SproutLess"),
                "",
                GOLD,
            );
            return;
        }
        use Change::*;
        if self.option == 2 {
            for (i, (name, _)) in KEYS.iter().enumerate() {
                let x = 426. + (i / 7) as f32 * 409.;
                let y = 207. + (i % 7) as f32 * 59.;
                let t = self.hit(r(x - 4., y - 20., 376., 46.), Act::Bind(i));
                let active = self.bind == Some(i);
                let c = if active {
                    GOLD
                } else if t > 0.2 {
                    LIME
                } else {
                    CREAM
                };
                p.body(name, x, y, 19., c);
                p.slant(
                    r(x + 172., y - 17., 188., 36.),
                    3.,
                    if active {
                        GOLD
                    } else {
                        PALE.a(0.13 + 0.13 * t)
                    },
                );
                let key = if active { "Aperte uma tecla" } else { s.key(i) };
                let size = 21f32.min(178. / p.width(key, 1., true));
                p.center(key, x + 266., y, size, if active { DEEP } else { c });
            }
            p.para("Selecione uma ação e aperte a nova tecla. Esc cancela. Os botões do mouse continuam disponíveis para atirar e mirar.",r(426.,614.,724.,75.),18.,PALE);
            return;
        }
        let list: Vec<(Change, &str, String, bool)> = if self.option == 0 {
            vec![
                (
                    Quality,
                    "Qualidade gráfica",
                    ["Leve", "Automática", "Alta"][s.quality].into(),
                    true,
                ),
                (
                    Brightness,
                    "Brilho do cenário",
                    format!("{}%", s.brightness),
                    true,
                ),
                (
                    Fullscreen,
                    if cfg!(target_arch = "wasm32") {
                        "Tela cheia"
                    } else {
                        "Tela cheia  ·  F11"
                    },
                    String::new(),
                    s.fullscreen,
                ),
                #[cfg(not(target_arch = "wasm32"))]
                (Vsync, "Sincronização vertical", String::new(), s.vsync),
                (Motion, "Reduzir movimento", String::new(), s.reduced),
                (Damage, "Números de dano", String::new(), s.numbers),
                (Radar, "Radar", String::new(), s.radar),
                (Fps, "Exibir quadros por segundo", String::new(), s.show_fps),
            ]
        } else {
            vec![
                (
                    Sensitivity,
                    "Sensibilidade",
                    format!("{}%", s.sensitivity),
                    true,
                ),
                (Fov, "Campo de visão", format!("{}°", s.fov), true),
                (Invert, "Inverter eixo vertical", String::new(), s.inverted),
                (
                    Reticle,
                    "Formato da mira",
                    ["Cruz", "Ponto", "Círculo", "Cruz e ponto"][s.reticle].into(),
                    true,
                ),
                (Music, "Música", format!("{}%", s.music), true),
                (Effects, "Efeitos", format!("{}%", s.fx), true),
                (Mute, "Silenciar tudo", String::new(), s.muted),
            ]
        };
        for (i, (key, title, value, on)) in list.into_iter().enumerate() {
            let y = 211. + i as f32 * if self.option == 0 { 59. } else { 62. };
            let d = r(425., y - 25., 778., 53.);
            let hover = self.hit(d, Act::Change(key));
            if hover > 0.03 {
                p.slant(d, 3., PALE.a(0.09 * hover));
            }
            let c = if hover > 0.24 { GOLD } else { CREAM };
            p.body(title, 440., y, 20., c);
            if let Some((lo, hi)) = key.range() {
                let num = match key {
                    Music => s.music,
                    Effects => s.fx,
                    Fov => s.fov,
                    Brightness => s.brightness,
                    _ => s.sensitivity,
                };
                let rate = (num - lo) as f32 / (hi - lo) as f32;
                p.slant(r(743., y - 4., 320., 8.), 2., PALE.a(0.24));
                p.slant(r(743., y - 4., 320. * rate, 8.), 2., LIME);
                p.disc(743. + rate * 320., y, 10., c);
                p.right(&value, 1172., y, 22., c);
            } else if !value.is_empty() {
                p.icon("left", 943., y, 22., LIME);
                p.center(&value, 1062., y, 23., c);
                p.icon("next", 1174., y, 22., LIME);
            } else {
                p.right(
                    if on { "Sim" } else { "Não" },
                    1128.,
                    y,
                    22.,
                    if on { LIME } else { PALE },
                );
                p.slant(r(1153., y - 12., 25., 25.), 2., c);
                p.slant(r(1156., y - 9., 19., 19.), 2., if on { LIME } else { INK });
                if on {
                    p.icon("check", 1166., y, 22., INK);
                }
            }
            p.block(r(426., y + 30., 774., 1.), PALE.a(0.18));
        }
        if !self.audio && self.option == 1 {
            p.body("Dispositivo de áudio indisponível", 440., 665., 17., GOLD)
        }
    }

    pub(super) fn game_menu(&mut self, p: &mut Paint, g: &Game) {
        let frame = p.frame;
        p.block(frame, DEEP.a(0.54));
        match self.page {
            Page::Paused => {
                self.split(p, 453.);
                p.title(
                    if self.online {
                        "Partida em rede"
                    } else {
                        "Pausa"
                    },
                    64.,
                    129.,
                    if self.online { 47. } else { 62. },
                    CREAM,
                );
                if self.online {
                    p.body("A partida continua em andamento.", 67., 165., 19., GOLD);
                }
                p.body(&g.world.name, 67., 198., 21., PALE);
                p.title(&g.rules.name, 65., 235., 29., LIME);
                self.button(
                    p,
                    r(51., 299., 337., 66.),
                    "Continuar",
                    Act::Back,
                    "play",
                    GOLD,
                );
                self.plain(p, r(56., 389., 313., 48.), "Opções", Act::Go(Page::Options));
                if !self.online {
                    self.plain(p, r(56., 450., 313., 48.), "Reiniciar", Act::Restart);
                }
                self.plain(
                    p,
                    r(56., if self.online { 450. } else { 511. }, 313., 48.),
                    "Sair da partida",
                    Act::Leave,
                );
                let d = r(580., 152., 606., 378.);
                p.slant(d, 13., DEEP.a(0.91));
                p.title(&g.hero.name, 633., 218., 43., CREAM);
                p.title(g.weapon_name(), 633., 296., 26., GOLD);
                p.para(g.weapon_text(), r(633., 335., 490., 90.), 19., CREAM);
                p.title(g.power_name(), 633., 411., 26., LIME);
                p.para(g.power_text(), r(633., 453., 480., 78.), 19., CREAM);
            }
            Page::Confirm => {
                p.slant(r(280., 202., 720., 310.), 15., DEEP.a(0.98));
                p.center(
                    if self.restart {
                        "Reiniciar a partida?"
                    } else {
                        "Sair da partida?"
                    },
                    640.,
                    277.,
                    41.,
                    CREAM,
                );
                p.mid(
                    if self.online {
                        "Ao sair, você se desconecta da sala."
                    } else {
                        "O progresso desta partida será perdido."
                    },
                    640.,
                    336.,
                    21.,
                    PALE,
                );
                self.plain(p, r(360., 395., 217., 59.), "Cancelar", Act::Back);
                self.button(
                    p,
                    r(629., 395., 267., 59.),
                    if self.restart { "Reiniciar" } else { "Sair" },
                    Act::Accept,
                    "",
                    GOLD,
                );
            }
            Page::Perks => {
                p.block(frame, DEEP.a(0.49));
                p.center("Onda concluída!", 640., 125., 50., GOLD);
                p.mid(
                    "Escolha uma melhoria para a próxima rodada.",
                    640.,
                    184.,
                    23.,
                    CREAM,
                );
                for (i, perk) in g.choices.iter().flatten().enumerate() {
                    let d = r(82. + i as f32 * 379., 252., 354., 305.);
                    let t = self.hit(d, Act::Perk(i));
                    let d = d.offset(0., if self.reduced { 0. } else { -8. * t });
                    let c = hex(&perk.color);
                    let face = d.grow(-3.).offset(0., -1.);
                    p.slant(d, 12., c);
                    p.slant(face, 12., INK);
                    p.slant(face, 12., c.a(0.10 * t));
                    p.icon(&perk.icon, d.cx(), d.y + 76., 66., c);
                    let size = 30f32.min((d.w - 48.) / p.width(&perk.name, 1., true));
                    p.center(&perk.name, d.cx(), d.y + 149., size, CREAM);
                    p.para(&perk.text, r(d.x + 36., d.y + 202., d.w - 68., 82.), 18., PALE);
                    p.disc(d.x + 31., d.y + 30., 16., c);
                    p.center(&(i + 1).to_string(), d.x + 31., d.y + 30., 20., INK);
                }
            }
            Page::Results => {
                let result = g.over.as_ref().unwrap();
                p.block(frame, DEEP.a(0.69));
                if g.teams {
                    self.team_results(p, g);
                    return;
                }
                if matches!(g.mode.as_str(), "defesa" | "infinito") {
                    self.solo_results(p, g);
                    return;
                }
                let title = crate::hud::outcome_title(result, &g.mode);
                p.center(
                    title,
                    640.,
                    111.,
                    75.,
                    if result.won { GOLD } else { CREAM },
                );
                p.mid(&result.reason, 640., 188., 23., PALE);
                for (i, (name, value)) in [
                    ("Pontos", g.score),
                    ("Eliminações", g.stats.kills),
                    ("Na cabeça", g.stats.heads),
                    ("Maior série", g.stats.best_combo),
                ]
                .iter()
                .enumerate()
                {
                    let x = 259. + i as f32 * 253.;
                    p.center(&value.to_string(), x, 313., 49., CREAM);
                    p.mid(name, x, 365., 21., PALE);
                }
                let extra = if self.summary.record {
                    "    ·    Novo recorde"
                } else {
                    ""
                };
                p.center(
                    &format!("+{} XP{extra}", self.summary.xp),
                    640.,
                    449.,
                    32.,
                    LIME,
                );
                if !self.summary.medals.is_empty() {
                    p.center(
                        &self.summary.medals.join("      ·      "),
                        640.,
                        496.,
                        23.,
                        GOLD,
                    );
                }
                if self.online {
                    self.button(
                        p,
                        r(450., 577., 380., 63.),
                        "Voltar à sala",
                        Act::Go(Page::Lan),
                        "back",
                        GOLD,
                    );
                    return;
                }
                self.plain(
                    p,
                    r(258., 577., 324., 63.),
                    "Escolher outra partida",
                    Act::Back,
                );
                self.button(
                    p,
                    r(658., 574., 347., 65.),
                    "Jogar de novo",
                    Act::Start,
                    "reload",
                    GOLD,
                );
            }
            _ => {}
        }
    }
}
