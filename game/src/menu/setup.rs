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
    /// Keep the horizon and the floor visible between the controls.
    pub(super) fn room_drawer(&self, p: &mut Paint, edge: f32, cast: bool) {
        let f = p.frame;
        p.gradient(
            r(f.x, f.y, edge - f.x, f.h),
            DEEP.a(0.95),
            DEEP.a(0.73),
            false,
        );
        p.gradient(r(edge, f.y, 126., f.h), DEEP.a(0.73), DEEP.a(0.), false);
        if cast {
            p.gradient(r(822., f.y, 125., f.h), DEEP.a(0.), DEEP.a(0.83), false);
            p.gradient(
                r(947., f.y, f.end() - 947., f.h),
                DEEP.a(0.83),
                DEEP.a(0.94),
                false,
            );
        }
        p.gradient(r(f.x, f.y, f.w, 155. - f.y), DEEP.a(0.79), DEEP.a(0.), true);
        let floor = if cast { 471. } else { 292. };
        p.gradient(
            r(f.x, floor, f.w, f.bottom() - floor),
            DEEP.a(0.),
            DEEP.a(0.98),
            true,
        );
    }

    pub(super) fn room_back(&mut self, p: &mut Paint) {
        let back = self.hit(r(27., 20., 183., 48.), Act::Back);
        let ink = if back > 0.22 { GOLD } else { CREAM };
        p.icon("back", 56. - back * 4., 44., 25., ink);
        p.fit_title("Sua sala", 78., 44., 23., 131., ink);
    }

    pub(super) fn setup(&mut self, p: &mut Paint, profile: &Profile) {
        let c = &profile.config;
        if self.lan.editing.is_some() {
            self.bot_picker(p, &profile.settings);
            return;
        }
        if self.tab == Tab::Mode {
            self.room_setup(p, c, profile);
            return;
        }

        let cast = self.tab == Tab::Character;
        let arena = world(c);
        let player = hero(c);
        self.room_drawer(p, if cast { 509. } else { 610. }, cast);
        self.room_back(p);

        // A single shortcut to the other drawer, in the same place as Join.
        let (target, icon, value) = if cast {
            (Tab::Arena, "map", &arena.name)
        } else {
            (
                Tab::Character,
                if undead(c) { "skull" } else { "sprout" },
                &player.name,
            )
        };
        let d = r(if cast { 211. } else { 937. }, 23., 305., 47.);
        let t = self.hit(d, Act::Tab(target));
        p.slant(d, 5., DEEP.a(0.58));
        p.icon(icon, d.x + 28., d.cy(), 24., LIME);
        p.fit_title(
            value,
            d.x + 53.,
            d.cy(),
            21.,
            d.w - 90.,
            if t > 0.16 { GOLD } else { CREAM },
        );
        p.icon("next", d.end() - 21., d.cy(), 18., CREAM);

        if cast {
            let zombie = undead(c);
            if side_choice(c) {
                self.side(p, 43., 103., zombie);
            } else {
                p.icon("sprout", 58., 126., 28., LIME);
                p.title("Plantas", 83., 126., 29., LIME);
            }
            let roster = if zombie {
                &data().fighters
            } else {
                &data().plants
            };
            self.roster(
                p,
                Some(profile),
                roster.iter().map(|h| (h.id.as_str(), h.name.as_str())),
                &player.id,
                165.,
                80.,
            );
            self.room_hero(p, player, &profile.settings, Some(c.skin));
        } else {
            self.maps(p, c);
        }

        let fixed = !cast
            && data()
                .maps
                .iter()
                .filter(|map| crate::profile::map_available(c, map))
                .nth(1)
                .is_none();
        if fixed {
            p.icon("map", 59., 661., 25., PALE);
            p.body("Mapa deste modo", 87., 661., 19., CREAM);
        } else {
            let label = if cast {
                "Sortear personagem"
            } else {
                "Mapa aleatório"
            };
            let t = self.hit(r(30., 634., 265., 55.), Act::Random);
            p.icon("dice", 59., 661., 26., LIME);
            p.fit_title(
                label,
                87.,
                661.,
                21.,
                209.,
                if t > 0.19 { GOLD } else { CREAM },
            );
        }
        self.button(
            p,
            r(956., 626., 280., 66.),
            "SELECIONAR",
            Act::Tab(Tab::Mode),
            "check",
            GOLD,
        );
    }

    fn look_tabs(&mut self, p: &mut Paint) {
        for (is_skin, x, label, icon) in [
            (false, 936., "Habilidades", "bolt"),
            (true, 1095., "Visuais", "star"),
        ] {
            let d = r(x, 23., 151., 47.);
            let hover = self.hit(d, Act::Looks(is_skin));
            let active = self.show_skins == is_skin;
            let ink = if active {
                INK
            } else if hover > 0.15 {
                GOLD
            } else {
                CREAM
            };
            p.slant(d, 5., if active { LIME } else { DEEP.a(0.82) });
            p.icon(icon, x + 21., d.cy(), 20., ink);
            p.fit_title(label, x + 39., d.cy(), 21., 106., ink);
        }
    }

    fn skin_picker(&mut self, p: &mut Paint, id: &str, selected: Skin, settings: &Settings) {
        let Some(choices) = Skin::choices(id) else {
            return;
        };
        for (i, skin) in choices.into_iter().enumerate() {
            let d = r(940., 102. + 152. * i as f32, 300., 138.);
            let act = Act::Skin(skin);
            let hover = self.hit(d, act);
            let focused = self.focus == Some(act);
            let picked = skin == selected;
            let ink = if picked {
                GOLD
            } else if focused {
                LIME
            } else {
                PALE
            };
            let lift = if self.reduced { 0. } else { hover * 5. };
            let d = d.offset(-lift, 0.);
            let tint = [PALE, SKY, VIOLET][i];
            p.slant(d, 8., ink.a(if picked || focused { 1. } else { 0.21 }));
            p.slant(
                d.grow(-2.),
                8.,
                if picked { rgb(0x304034) } else { rgb(0x102e30) },
            );
            // A tilted colour field separates each silhouette from its label.
            p.slant(r(d.x + 5., d.y + 2., 114., d.h - 4.), 8., tint.a(0.18));
            p.slant(r(d.x + 122., d.y + 2., 3., d.h - 4.), 8., tint.a(0.46));
            let portrait = around(d.x + 63., d.cy(), 128., 128.);
            p.sprite(skin.portrait(id), portrait.offset(0., 4.), DEEP.a(0.59));
            p.sprite(skin.portrait(id), portrait, WHITE);
            let tx = d.x + 140.;
            p.fit_title(
                skin.name(),
                tx,
                d.cy(),
                27.,
                149.,
                if picked || focused { ink } else { CREAM },
            );
            if picked {
                p.disc(d.end() - 18., d.y + 18., 13., GOLD);
                p.icon("check", d.end() - 18., d.y + 18., 18., INK);
            }
        }
        let hint = Self::surge_hint(settings);
        let hint_width = p.width(&hint, 17., true).min(160.);
        if self.surge_progress > 0. {
            p.slant(
                r(940., 554., 300., 48.),
                6.,
                VIOLET.a(self.surge_progress * 0.17),
            );
        }
        p.icon("bolt", 954., 578., 20., VIOLET);
        p.fit_title("Surto", 974., 578., 20., 252. - hint_width, VIOLET);
        p.fit_title(&hint, 1236. - hint_width, 578., 17., hint_width, PALE);
        p.mid(
            "Arraste o personagem para girar.",
            super::room::FOCUS_X,
            585.,
            16.,
            PALE,
        );
    }

    pub(super) fn room_hero(
        &mut self,
        p: &mut Paint,
        h: &broto_sim::Hero,
        s: &Settings,
        equipped: Option<Skin>,
    ) {
        use crate::controls::Ability;
        let x = super::room::FOCUS_X;
        let color = hex(&h.color);
        let w = (p.width(&h.name, 34., true) + p.width(&h.identity, 20., true) + 52.).min(376.);
        let panel = around(x, 82., w, 47.);
        p.slant(panel, 5., DEEP.a(0.89));
        p.slant(r(panel.x - 4., panel.bottom() - 3., w, 3.), 0.35, color);
        let role = (p.width(&h.role, 17., true) + 36.).min(361.);
        p.slant(around(x, 46., role, 25.), 2.5, color);
        p.center(&h.role, x, 46., 17., INK);
        let name = p.width(&h.name, 34., true);
        p.title(&h.name, panel.x + 19., 80., 34., CREAM);
        p.fit_title(
            &h.identity,
            panel.x + 33. + name,
            84.,
            20.,
            w - name - 51.,
            PALE,
        );

        let melee = broto_sim::melee(&h.id).is_some();
        let stats = [
            ("heart", RED, h.hp.to_string(), "Vida"),
            if melee {
                (
                    "duel",
                    LIME,
                    format!("{:.2} s", h.rate).replace('.', ","),
                    "Por golpe",
                )
            } else {
                ("reload", LIME, h.ammo.to_string(), "Munição")
            },
            (
                "target",
                GOLD,
                format!("{} m", ballistics::range(&h.id).full).replace('.', ","),
                if melee { "Alcance" } else { "Dano pleno" },
            ),
        ];
        for (i, (icon, ink, value, label)) in stats.into_iter().enumerate() {
            let center = x + (i as f32 - 1.) * 131.;
            let width = p.width(&value, 25., true).min(92.) + 32.;
            p.icon(icon, center - width / 2. + 12., 636., 23., ink);
            p.fit_title(&value, center - width / 2. + 32., 636., 25., 92., CREAM);
            p.mid(label, center, 665., 16., PALE);
        }

        if let Some(skin) = equipped {
            self.look_tabs(p);
            if self.show_skins {
                self.skin_picker(p, &h.id, skin, s);
                return;
            }
        }

        let left = 941.;
        let width = 304.;
        let heading = |p: &mut Paint,
                       y: f32,
                       icon: &str,
                       name: &str,
                       ink: Color,
                       binding: Option<Ability>| {
            p.icon(icon, left + 12., y, 23., ink);
            let mut end = left + width;
            if let Some(key) = binding {
                let label = s.key(key.key());
                let w = (p.width(label, 16., true) + 15.).clamp(26., 80.);
                p.slant(r(end - w, y - 11., w, 22.), 2., ink);
                p.fit_title(label, end - w + 7., y, 16., w - 14., INK);
                end -= w + 12.;
            }
            p.fit_title(name, left + 32., y, 22., end - left - 32., ink);
        };
        heading(
            p,
            118.,
            if melee { "duel" } else { "target" },
            &h.weapon,
            GOLD,
            None,
        );
        p.para(&h.text, r(left, 148., width, 80.), 17., CREAM);
        heading(
            p,
            246.,
            &h.icon,
            &format!("{}  ·  {} s", h.skill, h.cool),
            LIME,
            Some(Ability::Power),
        );
        p.para(&h.power, r(left, 276., width, 87.), 17., CREAM);
        heading(
            p,
            385.,
            "dash",
            "Impulso",
            LIME,
            Some(Ability::Dash),
        );

        let spec = broto_sim::surge(&h.id);
        let ink = if self.surge_progress > 0. {
            GOLD
        } else {
            VIOLET
        };
        p.block(r(left, 418., width, 1.), PALE.a(0.2));
        p.fit_title("Surto", left, 444., 17., width * 0.45, ink);
        let hint = Self::surge_hint(s);
        let hint_width = p.width(&hint, 16., true).min(width * 0.54);
        p.fit_title(
            &hint,
            left + width - hint_width,
            444.,
            16.,
            hint_width,
            PALE,
        );
        heading(
            p,
            478.,
            "bolt",
            &format!("{}  ·  {} s", spec.name, spec.seconds),
            ink,
            None,
        );
        p.para(spec.description, r(left, 508., width, 99.), 17., CREAM);
    }

    fn maps(&mut self, p: &mut Paint, c: &broto_sim::Config) {
        let arena = world(c);
        let rule = mode(c);
        let f = p.frame;
        // Even snow and sand must leave the whole description legible.
        p.gradient(
            r(f.x, 313., f.w, f.bottom() - 313.),
            DEEP.a(0.),
            DEEP.a(0.85),
            true,
        );
        p.icon(&rule.icon, 345., 44., 25., LIME);
        p.fit_title(&rule.short, 370., 44., 22., 240., CREAM);
        let choices = data()
            .maps
            .iter()
            .enumerate()
            .filter(|(_, m)| crate::profile::map_available(c, m));
        let garden = rule.id == "defesa" && !cfg!(target_arch = "wasm32");
        for (slot, (i, map)) in choices.enumerate() {
            let d = if garden {
                r(
                    33. + (slot % 2) as f32 * 295.,
                    114. + (slot / 2) as f32 * 159.,
                    280.,
                    145.,
                )
            } else {
                r(
                    33. + (slot % 3) as f32 * 197.,
                    112. + (slot / 3) as f32 * 122.,
                    184.,
                    108.,
                )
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
            let sz = (if garden { 20.5f32 } else { 17.8 })
                .min((d.w - 11.) / p.width(&map.name, 1., true));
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
    fn surge_hint(s: &Settings) -> String {
        if Self::preview_key(s).is_some() {
            format!(
                "Segure {} para ver",
                s.key(crate::controls::Ability::Surge.key())
            )
        } else {
            "Passe o mouse para ver".to_owned()
        }
    }

    pub(super) fn roster<'a>(
        &mut self,
        p: &mut Paint,
        profile: Option<&Profile>,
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
                let skin = profile.map_or(Skin::Original, |player| player.skin_for(id));
                self.portrait(p, d, i, (id, name), skin, selected == id);
            }
            y += group.len().div_ceil(columns) as f32 * (card_height + 6.) + 6.;
        }
    }
    fn portrait(
        &mut self,
        p: &mut Paint,
        d: Rect,
        i: usize,
        (id, name): (&str, &str),
        skin: Skin,
        picked: bool,
    ) {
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
            skin.portrait(id),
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
            _ if self.viewing_hero() && self.show_skins && !self.lan.is_editing() => {
                Some(r(940., 554., 300., 48.))
            }
            _ if self.viewing_hero() => Some(r(929., 421., 326., 187.)),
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
        let hint = Self::surge_hint(s);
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
                Some(profile),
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
                Some(profile),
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
            p.icon("target", 596., 678., 22., GOLD);
            let label = format!("{} m de alcance", ballistics::range(&h.id).full).replace('.', ",");
            p.fit_title(&label, 621., 678., 20., 238., GOLD);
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
