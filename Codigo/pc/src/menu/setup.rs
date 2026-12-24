use super::*;

use broto_sim::Category;

const CATEGORIES: [(Category, &str, &str, Color); 4] = [
    (Category::Attack, "Ataque", "target", RED),
    (Category::Defense, "Defesa", "shield", SKY),
    (Category::Support, "Suporte", "heart", LIME),
    (Category::Opponents, "Zumbis não jogáveis", "skull", VIOLET),
];

fn cast_name(p: &mut Paint, name: &str, identity: &str, x: f32, y: f32, width: f32) {
    let size = 39.;
    p.title(name, x, y, size, WHITE);
    let inset = p.width(name, size, true) + 15.;
    p.fit_title(identity, x + inset, y + 4., 22., width - inset, PALE);
}

impl Menu {
    pub(super) fn setup(&mut self, p: &mut Paint, profile: &Profile) {
        let online = self.page == Page::Lan;
        let config = online.then(|| self.lan.config.clone());
        let c = config.as_ref().unwrap_or(&profile.config);
        let tab = if online { self.lan.tab } else { self.tab };
        let rule = mode(c);
        let player = hero(c);
        let arena = world(c);
        let frame = p.frame;
        let side_width = match tab {
            Tab::Mode => 462.,
            Tab::Character => 565.,
            Tab::Arena => 649.,
        };
        self.split(p, side_width);
        p.block(r(frame.x, frame.y, frame.w, 91. - frame.y), DEEP.a(0.96));
        self.back(p);
        for (i, (tab, label, value, icon)) in [
            (Tab::Mode, "Modo", rule.short.as_str(), rule.icon.as_str()),
            (
                Tab::Character,
                if undead(c) { "Zumbi" } else { "Planta" },
                player.name.as_str(),
                if undead(c) { "skull" } else { "sprout" },
            ),
            (Tab::Arena, "Mapa", arena.name.as_str(), "map"),
        ]
        .into_iter()
        .enumerate()
        {
            let d = r(180. + i as f32 * 349., 5., 332., 80.);
            let t = self.hit(d, self.setup_action(Act::Tab(tab)));
            let selected = tab == if online { self.lan.tab } else { self.tab };
            let ink = if selected {
                GOLD
            } else if t > 0.25 {
                LIME
            } else {
                CREAM
            };
            if selected || t > 0.05 {
                p.slant(
                    r(d.x, 86., d.w * if selected { 1. } else { t }, 5.),
                    2.,
                    ink,
                );
                p.gradient(d, ink.a(0.), ink.a(0.07), true);
            }
            p.icon(icon, d.x + 34., 44., 31., ink);
            p.body(label, d.x + 65., 28., 16., PALE);
            p.fit_title(value, d.x + 65., 56., 25., d.w - 67., ink);
        }
        match tab {
            Tab::Mode => {
                let modes: Vec<_> = if online {
                    lan::MODES
                        .iter()
                        .filter_map(|id| data().modes.iter().find(|m| m.id == *id))
                        .collect()
                } else {
                    data().modes.iter().collect()
                };
                let stride: f32 = if online || cfg!(target_arch = "wasm32") { 48.5 } else { 68. };
                let height = stride.min(56.);
                for (i, mode) in modes.into_iter().enumerate() {
                    let picked = rule.id == mode.id;
                    let y = 107. + (i as f32 + 0.5) * stride;
                    let h = self.hit(
                        r(36., y - height * 0.5, 393., height),
                        self.setup_action(Act::Pick(i)),
                    );
                    let ink = if picked {
                        INK
                    } else if h > 0.23 {
                        GOLD
                    } else {
                        CREAM
                    };
                    let x = 63. + if self.reduced { 0. } else { h * 7. };
                    let ribbon = r(29., y - height * 0.5, 415., height);
                    if picked {
                        p.sprite("ribbon", ribbon, GOLD)
                    }
                    // The torn end is transparent. Keep the team size anchored
                    // in the solid area even while the title slides on hover.
                    let mut end = ribbon.end() - 46.;
                    if mode.teams {
                        p.right("4×4", end, y, 16., ink.a(0.87));
                        let icon = end - p.width("4×4", 16., true) - 15.;
                        p.icon("person", icon, y, 20., ink.a(0.87));
                        end = icon - 22.;
                    }
                    p.icon(&mode.icon, x, y, 25., if picked { INK } else { LIME });
                    p.fit_title(
                        &mode.name,
                        x + 32.,
                        y,
                        if mode.teams { 23. } else { 24. },
                        end - (x + 32.),
                        ink,
                    );
                }
                p.gradient(
                    r(454., 369., frame.end() - 454., 244.),
                    DEEP.a(0.),
                    DEEP.a(0.95),
                    true,
                );
                p.fit_title(&rule.name, 518., 503., 41., 660., CREAM);
                p.para(&rule.text, r(520., 546., 675., 72.), 20., WHITE);
                if online {
                    p.icon("monitor", 62., 362., 28., LIME);
                    p.title("Criar sala em rede", 86., 362., 28., CREAM);
                    p.para("Escolha um modo para dois jogadores. Selecione o personagem e a arena acima antes de abrir a sala.", r(45., 403., 376., 92.), 20., PALE);
                }
                if side_choice(c) {
                    self.side(p, 507., 106., undead(c));
                }
            }
            Tab::Character => {
                let zombie = undead(c);
                if side_choice(c) {
                    self.side(p, 47., 111., zombie)
                } else {
                    p.title("Plantas", 49., 133., 32., LIME);
                }
                let options = if zombie {
                    &data().fighters
                } else {
                    &data().plants
                };
                self.roster(
                    p,
                    options.iter().map(|h| (h.id.as_str(), h.name.as_str())),
                    &player.id,
                    165.,
                    80.,
                );
                if zombie {
                    p.title("Zumbis jogáveis", 43., 532., 23., VIOLET);
                    p.para(
                        if online {
                            "Seu amigo poderá jogar ao seu lado ou na equipe rival."
                        } else {
                            if cfg!(target_arch = "wasm32") {
                                "Escolha plantas ou zumbis em Batalha e Escolta."
                            } else {
                                "Escolha plantas ou zumbis em Treino, Batalha, Escolta e Domínio."
                            }
                        },
                        r(43., 556., 472., 52.),
                        17.,
                        CREAM,
                    );
                }
                p.gradient(
                    r(573., 307., frame.end() - 573., 310.),
                    DEEP.a(0.),
                    DEEP.a(0.95),
                    true,
                );
                self.hero_text(p, player, 601., 416., 614.);
                self.surge_text(p, &player.id, &profile.settings);
                let power = ballistics::range(&player.id);
                let d = r(1077., 135., 181., 260.);
                p.gradient(d, DEEP.a(0.82), DEEP.a(0.43), false);
                p.icon("heart", d.x + 30., 162., 25., RED);
                p.title(&format!("{}", &player.hp), d.x + 53., 161., 27., WHITE);
                p.body("Vida", d.x + 55., 184., 16., CREAM);
                let melee = broto_sim::melee(&player.id).is_some();
                if melee {
                    p.icon("duel", d.x + 30., 223., 25., LIME);
                    p.fit_title(
                        &format!("{:.2} s", player.rate).replace('.', ","),
                        d.x + 53.,
                        223.,
                        25.,
                        118.,
                        WHITE,
                    );
                    p.body("Por golpe", d.x + 55., 246., 16., CREAM);
                } else {
                    p.icon("reload", d.x + 30., 223., 25., LIME);
                    p.title(&player.ammo.to_string(), d.x + 53., 223., 27., WHITE);
                    p.body("Munição", d.x + 55., 246., 16., CREAM);
                }
                p.icon("target", d.x + 30., 284., 25., GOLD);
                p.title(
                    &format!("{} m", power.full).replace('.', ","),
                    d.x + 53.,
                    283.,
                    27.,
                    WHITE,
                );
                p.body(
                    if melee { "Alcance" } else { "Dano pleno" },
                    d.x + 55.,
                    307.,
                    16.,
                    CREAM,
                );
                let f = broto_sim::support(&player.id);
                p.icon(f.icon(), d.x + 30., 345., 25., GOLD);
                p.fit_title(
                    &format!("{}  ·  Apoio", profile.settings.key(9)),
                    d.x + 52.,
                    344.,
                    20.,
                    118.,
                    GOLD,
                );
                p.fit_title(player.support_name(), d.x + 16., 370., 17., d.w - 24., WHITE);
            }
            Tab::Arena => {
                let choices = data().maps.iter().enumerate()
                    .filter(|(_, m)| crate::profile::map_available(c, m));
                let garden = rule.id == "defesa" && !cfg!(target_arch = "wasm32");
                for (slot, (i, map)) in choices.enumerate() {
                    let d = if garden {
                        r(33. + (slot % 2) as f32 * 295., 114. + (slot / 2) as f32 * 159., 280., 145.)
                    } else {
                        r(33. + (slot % 3) as f32 * 197., 112. + (slot / 3) as f32 * 122., 184., 108.)
                    };
                    let picked = arena.id == map.id;
                    let t = self.hit(d, self.setup_action(Act::Pick(i)));
                    let ink = if picked { GOLD } else { LIME };
                    if picked || t > 0.12 {
                        p.block(d.grow(4.), ink)
                    }
                    let scene = data().arena(map, rule);
                    p.crop(
                        &scene.id,
                        d,
                        WHITE.a(if picked { 1. } else { 0.81 + t * 0.19 }),
                    );
                    p.gradient(r(d.x, d.bottom() - 64., d.w, 64.), DEEP.a(0.), DEEP, true);
                    if rule.id == "escolta" {
                        let long = data().escorts.contains_key(&map.id);
                        let label = if long { "Longa" } else { "Curta" };
                        p.slant(r(d.x + 5., d.y + 5., 55., 21.), 2., DEEP.a(0.94));
                        p.center(
                            label,
                            d.x + 32.,
                            d.y + 15.,
                            15.,
                            if long { GOLD } else { CREAM },
                        );
                    }
                    if garden {
                        let entrances = format!("{} entradas", scene.spawns.len());
                        p.slant(r(d.x + 6., d.y + 6., 89., 22.), 2., DEEP.a(0.9));
                        p.center(&entrances, d.x + 50., d.y + 17., 15., CREAM);
                    }
                    let sz = (if garden { 20.5f32 } else { 17.8 }).min((d.w - 11.) / p.width(&map.name, 1., true));
                    p.center(
                        &map.name,
                        d.cx(),
                        d.bottom() - 17.,
                        sz,
                        if picked { GOLD } else { WHITE },
                    );
                    if picked {
                        p.disc(d.end() - 14., d.y + 14., 13., GOLD);
                        p.icon("check", d.end() - 14., d.y + 14., 18., INK);
                    }
                }
                p.gradient(
                    r(644., 337., frame.end() - 644., 280.),
                    DEEP.a(0.),
                    DEEP.a(0.98),
                    true,
                );
                p.fit_title(&arena.name, 698., 481., 40., 535., CREAM);
                let current = data().arena(arena, rule);
                let [x, z] = current.half;
                let mut size = format!("{} × {} m", 2. * x, 2. * z);
                if rule.id == "escolta" {
                    let meters = data().routes[&arena.id].meters();
                    size.push_str(&format!("    ·    {:.0} m de trilho", meters));
                }
                p.title(&size, 700., 436., 21., LIME);
                if rule.id == "defesa" {
                    let offset = p.width(&size, 21., true) + 30.;
                    p.title("6 vasos", 700. + offset, 436., 21., GOLD);
                }
                p.para(&current.description, r(700., 527., 490., 40.), 18., CREAM);
                let names = current
                    .rooms
                    .iter()
                    .take(3)
                    .map(|room| room.name.as_str())
                    .collect::<Vec<_>>()
                    .join("   ·   ");
                if !names.is_empty() {
                    p.fit_title(&names, 698., 582., 18., 537., GOLD);
                }
            }
        }
        p.block(
            r(frame.x, 613., frame.w, frame.bottom() - 613.),
            DEEP.a(0.98),
        );
        p.block(r(frame.x, 612., frame.w, 2.), CREAM.a(0.14));
        if c.mode != "treino" {
            p.body("Dificuldade", 47., 645., 17., PALE);
            for (i, diff) in data().difficulties.iter().enumerate() {
                let d = r(43. + i as f32 * 110., 663., 106., 37.);
                let foc = self.hit(d, self.setup_action(Act::Difficulty(i)));
                let ink = if i == c.difficulty {
                    INK
                } else if foc > 0.2 {
                    GOLD
                } else {
                    CREAM
                };
                if c.difficulty == i {
                    p.slant(d, 3., LIME);
                }
                p.center(&diff.name, d.cx(), d.cy(), 21., ink);
            }
            let record = profile.best();
            if !online && record.score > 0 {
                p.body("Recorde", 441., 647., 17., PALE);
                p.title(&format!("{} pontos", record.score), 441., 678., 23., GOLD);
            }
        } else {
            p.body("Treino livre", 45., 646., 18., PALE);
            p.title(
                "Vida e munição infinitas   ·   Surto se recarrega",
                45.,
                680.,
                23.,
                CREAM,
            );
        }
        if online {
            p.icon("person", 673., 666., 24., LIME);
            p.body("Sala para 2 jogadores", 699., 666., 19., PALE);
            self.button(
                p,
                r(956., 631., 287., 70.),
                "ABRIR SALA",
                Act::Lan(LanAct::Host),
                "next",
                GOLD,
            );
            return;
        }
        let label = match tab {
            Tab::Mode => "Modo aleatório",
            Tab::Character => "Sortear personagem",
            Tab::Arena => "Mapa aleatório",
        };
        let fixed = self.tab == Tab::Arena
            && data()
                .maps
                .iter()
                .filter(|map| crate::profile::map_available(c, map))
                .count()
                < 2;
        if fixed {
            p.icon("map", 692., 666., 25., PALE);
            p.body("Mapa deste modo", 715., 666., 18., CREAM);
        } else {
            let t = self.hit(r(652., 639., 270., 55.), Act::Random);
            let ink = if t > 0.22 { GOLD } else { CREAM };
            p.icon("dice", 692., 666., 26., ink);
            p.body(label, 715., 666., 18., ink);
        }
        self.button(
            p,
            r(956., 631., 287., 70.),
            "INICIAR",
            Act::Start,
            "play",
            GOLD,
        );
    }
    pub(super) fn roster<'a>(
        &mut self,
        p: &mut Paint,
        entries: impl Iterator<Item = (&'a str, &'a str)> + Clone,
        selected: &str,
        mut y: f32,
        card_height: f32,
    ) {
        for (category, label, icon, accent) in CATEGORIES {
            // Enumerate before grouping so Pick always addresses the original
            // catalog, including training targets in the almanac.
            let mut group: Vec<_> = entries
                .clone()
                .enumerate()
                .filter(|(_, (id, _))| Category::of(id) == category)
                .collect();
            if group.is_empty() {
                continue;
            }
            if self.page == Page::Book && self.book_zombie && category != Category::Opponents {
                group.sort_by_key(|(_, (id, _))| data().fighters.iter().position(|h| h.id == *id));
            }
            p.icon(icon, 54., y + 11., 20., accent);
            p.title(label, 72., y + 11., 20., accent);
            let line = 86. + p.width(label, 20., true);
            p.block(r(line, y + 10., 515. - line, 2.), accent.a(0.28));
            y += 26.;
            let columns = match group.len() {
                6 | 12 => 6,
                8 => 4,
                _ => 5,
            };
            let card_width = (472. - (columns - 1) as f32 * 8.) / columns as f32;
            for (slot, &(i, (id, name))) in group.iter().enumerate() {
                let d = r(
                    43. + (slot % columns) as f32 * (card_width + 8.),
                    y + (slot / columns) as f32 * (card_height + 6.),
                    card_width,
                    card_height,
                );
                self.portrait(p, d, i, id, name, selected == id);
            }
            y += group.len().div_ceil(columns) as f32 * (card_height + 6.) + 6.;
        }
    }
    fn portrait(&mut self, p: &mut Paint, d: Rect, i: usize, id: &str, name: &str, picked: bool) {
        let t = self.hit(d, self.setup_action(Act::Pick(i)));
        let c = if picked {
            GOLD
        } else if t > 0.16 {
            LIME
        } else {
            PALE.a(0.13)
        };
        let frame = d.grow(if self.reduced { 0. } else { t * 2. });
        p.slant(frame, 3., c);
        if !picked {
            p.slant(frame.grow(-2.), 3., rgb(0x234739))
        }
        let image = (frame.h - 17.).min(frame.w);
        p.sprite(
            id,
            around(frame.cx(), frame.y + image / 2. + 1., image, image),
            WHITE,
        );
        let label = if picked { INK } else { CREAM };
        let size = 14f32.min((frame.w - 8.) / p.width(name, 1., true));
        p.center(name, frame.cx(), frame.bottom() - 9., size, label);
        if picked {
            p.disc(frame.end() - 10., frame.y + 10., 9., INK);
            p.icon("check", frame.end() - 10., frame.y + 10., 13., GOLD);
        }
    }
    pub(super) fn hero_text(&self, p: &mut Paint, h: &broto_sim::Hero, x: f32, y: f32, width: f32) {
        cast_name(
            p,
            &h.name,
            &h.identity,
            x,
            y,
            width - p.width(&h.role, 23., true) - 16.,
        );
        p.right(&h.role, x + width, y, 23., hex(&h.color));
        let gap = width * 0.49;
        p.icon(
            if broto_sim::melee(&h.id).is_some() {
                "duel"
            } else {
                "target"
            },
            x + 13.,
            y + 42.,
            21.,
            GOLD,
        );
        p.fit_title(&h.weapon, x + 34., y + 42., 22., gap - 36., GOLD);
        p.para(&h.text, r(x, y + 69., gap - 12., 60.), 16., CREAM);
        let x = x + gap + 12.;
        p.icon(&h.icon, x + 12., y + 42., 22., LIME);
        p.fit_title(
            &format!("{}  ·  {} s", h.skill, h.cool),
            x + 33.,
            y + 42.,
            22.,
            gap - 34.,
            LIME,
        );
        p.para(&h.power, r(x, y + 69., gap + 2., 60.), 16., CREAM);
    }
    pub(super) fn surge_panel(&self) -> Option<Rect> {
        match self.page {
            Page::Setup if self.tab == Tab::Character => Some(r(601., 540., 614., 70.)),
            Page::Lan if self.lan.view == LanView::Create && self.lan.tab == Tab::Character => {
                Some(r(601., 540., 614., 70.))
            }
            Page::Book if !self.book_zombie => Some(r(578., 541., 643., 70.)),
            Page::Book if self.book_playable() => Some(r(589., 518., 632., 70.)),
            _ => None,
        }
    }

    pub(super) fn preview_key(s: &Settings) -> Option<crate::controls::Scancode> {
        use crate::controls::Scancode as Key;
        let key = Key::from_name(&s.bindings[crate::controls::Ability::Surge.key()])?;
        // Preserve menu navigation if Surto was remapped to a menu key.
        match key {
            Key::Return
            | Key::KpEnter
            | Key::Space
            | Key::Tab
            | Key::Escape
            | Key::F11
            | Key::Up
            | Key::Down
            | Key::Left
            | Key::Right => None,
            _ => Some(key),
        }
    }

    fn surge_text(&self, p: &mut Paint, id: &str, s: &Settings) {
        let Some(panel) = self.surge_panel() else {
            return;
        };
        let (x, y, width) = (panel.x, panel.y + 14., panel.w);
        let spec = broto_sim::surge(id);
        let accent = rgb(0xd9abff);
        let hint = if Self::preview_key(s).is_some() {
            format!(
                "Segure {} para ver",
                s.key(crate::controls::Ability::Surge.key())
            )
        } else {
            "Passe o mouse para ver".to_owned()
        };
        let hint_width = p.width(&hint, 16., true).min(223.);
        p.fit_title(
            &hint,
            panel.end() - hint_width,
            y,
            16.,
            hint_width,
            if self.surge_progress > 0. { GOLD } else { PALE },
        );
        p.icon("bolt", x + 13., y, 21., accent);
        p.fit_title(
            &format!("Surto  ·  {}  ·  {} s", spec.name, spec.seconds),
            x + 34.,
            y,
            22.,
            width - 52. - hint_width,
            accent,
        );
        p.para(spec.description, r(x, y + 26., width, 42.), 16., CREAM);
    }
    pub(super) fn book(&mut self, p: &mut Paint, profile: &Profile) {
        self.split(p, 533.);
        self.back(p);
        p.title("Almanaque", 203., 45., 36., CREAM);
        self.side(p, 46., 91., self.book_zombie);
        let zombie = self.book_zombie;
        if zombie {
            self.roster(
                p,
                data()
                    .zombies
                    .iter()
                    .map(|z| (z.id.as_str(), z.name.as_str())),
                &data().zombies[self.book_index].id,
                145.,
                if cfg!(target_arch = "wasm32") {
                    46.
                } else {
                    58.
                },
            );
        } else {
            self.roster(
                p,
                data()
                    .plants
                    .iter()
                    .map(|h| (h.id.as_str(), h.name.as_str())),
                &data().plants[self.book_index].id,
                145.,
                91.,
            );
        }
        p.body("Arraste o personagem para girar.", 46., 667., 18., PALE);
        let d = p.frame;
        p.gradient(
            r(538., 321., d.end() - 538., d.bottom() - 321.),
            DEEP.a(0.),
            DEEP.a(0.99),
            true,
        );
        let text_top = if self.book_playable() { 395. } else { 453. };
        p.block(
            r(538., text_top, d.end() - 538., d.bottom() - text_top),
            DEEP.a(0.53),
        );
        if zombie {
            let z = &data().zombies[self.book_index];
            let y = if self.book_playable() { 418. } else { 476. };
            cast_name(
                p,
                &z.name,
                &z.identity,
                589.,
                y,
                614. - p.width(&z.role, 22., true),
            );
            p.right(&z.role, 1220., y, 22., VIOLET);
            p.para(&z.info, r(590., y + 42., 601., 69.), 20., CREAM);
            if self.book_playable() {
                self.surge_text(p, &z.id, &profile.settings);
            }
            p.icon("heart", 605., 601., 26., RED);
            p.title(&format!("{} de vida", z.hp), 631., 601., 23., WHITE);
            p.icon("target", 860., 601., 26., GOLD);
            p.title(&format!("{} m de alcance", z.range), 884., 601., 23., WHITE);
            #[cfg(not(target_arch = "wasm32"))]
            self.button(
                p,
                r(822., 636., 397., 57.),
                "Enfrentar no treino",
                Act::Try,
                "target",
                GOLD,
            );
            #[cfg(target_arch = "wasm32")]
            if self.book_playable() {
                self.button(
                    p,
                    r(822., 636., 397., 57.),
                    "Escolher zumbi",
                    Act::Choose,
                    "skull",
                    GOLD,
                );
            }
        } else {
            let h = &data().plants[self.book_index];
            self.hero_text(p, h, 578., 418., 643.);
            self.surge_text(p, &h.id, &profile.settings);
            p.icon("heart", 596., 645., 23., RED);
            p.title(&format!("{} de vida", h.hp), 621., 645., 21., WHITE);
            let f = broto_sim::support(&h.id);
            p.icon(f.icon(), 596., 678., 22., GOLD);
            p.fit_title(h.support_name(), 621., 678., 20., 238., GOLD);
            self.button(
                p,
                r(869., 634., 358., 60.),
                "Escolher planta",
                Act::Choose,
                "sprout",
                GOLD,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_playable_character_has_a_category() {
        assert_eq!(
            data().categories.len(),
            data().plants.len() + data().fighters.len()
        );
        for (roster, expected) in [
            (&data().plants, [8, 4, 5, 0]),
            (&data().fighters, [6, 3, 4, 0]),
        ] {
            let counts = CATEGORIES.map(|(category, _, _, _)| {
                roster
                    .iter()
                    .filter(|h| Category::of(&h.id) == category)
                    .count()
            });
            assert_eq!(counts, expected);
        }
    }

    #[test]
    fn almanac_distinguishes_playable_zombies_from_other_opponents() {
        for z in &data().zombies {
            let playable = data().fighters.iter().any(|h| h.id == z.id);
            assert_eq!(
                Category::of(&z.id) != Category::Opponents,
                playable,
                "{}",
                z.id
            );
        }
    }
}
