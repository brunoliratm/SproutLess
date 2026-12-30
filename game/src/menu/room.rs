//! One match setup for offline squads and private LAN rooms.
//! A seat is indexed relative to the host, independently of the guest's camera.
use super::*;
use broto_sim::{Config, Hero};

pub(super) const FOCUS_X: f32 = 725.;

impl Lobby {
    pub fn sync(&mut self, c: &Config) {
        if self.view != LanView::Create
            && !(self.view == LanView::Hosting && self.guests.is_empty())
        {
            return;
        }
        if undead(c) != undead(&self.config) {
            self.bots.swap(0, 1);
        }
        self.config = crate::profile::match_config(c);
    }

    // Browsing is unrestricted. Only a compatible confirmation may affect a party.
    pub fn mode_blocker(&self, target: &broto_sim::Mode) -> Option<&'static str> {
        if self.view == LanView::Create {
            return None;
        }
        if !matches!(self.view, LanView::Hosting | LanView::Ready) {
            return Some("Só o anfitrião pode trocar o modo.");
        }
        if target.id == self.config.mode {
            return None;
        }
        if !target.teams && target.id != "defesa" {
            return Some("Modo solo. Volte à sala para escolher outro modo.");
        }
        if target.id == "defesa" && self.guests.len() > 1 {
            return Some("Guardiões aceita até dois jogadores.");
        }
        if self.guests.iter().any(Option::is_none) {
            return Some("Aguarde a escolha de personagem dos convidados.");
        }
        if target.id == "defesa"
            && (undead(&self.config) || self.guests.iter().flatten().any(undead))
        {
            return Some("Guardiões exige que todos joguem como plantas.");
        }
        None
    }

    fn host(&self) -> &Config {
        if matches!(self.view, LanView::Waiting | LanView::Pick) {
            self.friend.as_ref().unwrap_or(&self.config)
        } else {
            &self.config
        }
    }

    pub(super) fn can_invite(&self) -> bool {
        !cfg!(target_arch = "wasm32")
            && self.guests.len() + 1 < self.config.player_limit()
            && matches!(
                self.view,
                LanView::Create | LanView::Hosting | LanView::Ready
            )
    }

    pub(super) fn free(&self, side: usize, i: usize) -> bool {
        side < 2 && i < 3 + side && !self.seats.contains(&(side, i))
    }
    pub(super) fn editable(&self, side: usize, i: usize) -> bool {
        if self.config.mode == "defesa" {
            return (side, i) == (0, 0) && self.can_invite();
        }
        mode(&self.config).teams && self.free(side, i)
    }

    // At most three guests. Prefer an automatic seat, then the last
    // manually picked bot, keeping the rest in their own slots.
    pub(super) fn next_seat(&self, side: usize) -> usize {
        (0..3 + side)
            .filter(|&i| self.free(side, i))
            .min_by_key(|&i| {
                let manual = self.bot(side, i).is_some();
                (manual, if manual { 3 - i } else { i })
            })
            .expect("each team has space for three guests")
    }
    /// Joining players hide a bot in that seat for the duration of their stay.
    /// Only the visible picks are passed to the match, in displayed order.
    pub fn active_bots(&self) -> [Vec<String>; 2] {
        std::array::from_fn(|side| {
            self.bots[side]
                .iter()
                .enumerate()
                .filter(|(i, _)| self.free(side, *i))
                .map(|(_, id)| id.clone())
                .collect()
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn bots_for_wire(&self) -> [Vec<String>; 2] {
        let mut bots = self.bots.clone();
        // A fourth rival pick remains in reserve if the host changes faction.
        bots[0].truncate(3);
        bots
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn place_guest(&mut self, index: usize, ally: bool) {
        let side = usize::from(!ally);
        if let Some(&(old, _)) = self.seats.get(index) {
            if side == old {
                return;
            }
        }
        let requested = if self.config.mode == "defesa" {
            Some((0, 0))
        } else if index == self.seats.len() {
            self.invited_seat
                .take()
                .filter(|&(s, i)| s == side && self.free(s, i))
        } else {
            None
        };
        let seat = requested.unwrap_or_else(|| (side, self.next_seat(side)));
        if self.editing == Some(seat) || self.config.mode == "defesa" {
            self.editing = None;
        }
        if index == self.seats.len() {
            self.seats.push(seat);
        } else {
            self.seats[index] = seat;
        }
        if self.invite_choice == Some(seat) || self.seats.len() + 1 >= self.config.player_limit() {
            self.invite_choice = None;
        }
    }
    pub(super) fn bot_roster(&self, side: usize) -> &'static [Hero] {
        if undead(self.host()) == (side == 0) {
            &data().fighters
        } else {
            &data().plants
        }
    }
    pub(super) fn bot(&self, side: usize, index: usize) -> Option<&'static Hero> {
        let id = if self.config.mode == "defesa" {
            self.garden_bot.as_ref()?
        } else {
            self.bots[side].get(index)?
        };
        self.bot_roster(side).iter().find(|h| h.id == *id)
    }
}

// The same slot drives the world transform, floating name and hit target.
struct Spot {
    area: Rect,
    actor: Option<&'static Hero>,
    skin: Skin,
    role: &'static str,
    color: Color,
    action: Option<Act>,
}

impl Menu {
    fn slot_area(cap: usize, n: usize) -> Rect {
        let (x, y, w, h) = match (cap, n) {
            (1, _) => (742., 539., 505., 360.),
            (2, 0) => (586., 538., 421., 334.),
            (2, _) => (941., 503., 355., 284.),
            (_, 0) => (628., 543., 266., 313.),
            (_, 1) => (872., 509., 234., 264.),
            (_, 2) => (407., 495., 212., 246.),
            _ => (1099., 490., 217., 236.),
        };
        r(x - w * 0.5, y - h, w, h)
    }

    fn places(&self, c: &Config, linked: bool) -> Vec<Spot> {
        let host = if linked { self.lan.host() } else { c };
        let teams = mode(c).teams;
        let side = usize::from(teams && ((undead(c) != undead(host)) ^ self.show_rivals));
        let zombie = undead(host) == (side == 0);
        let color = if zombie { VIOLET } else { LIME };
        let cap = if teams {
            4
        } else if cfg!(target_arch = "wasm32") {
            1
        } else {
            c.player_limit()
        };
        let mut spots = Vec::with_capacity(cap);
        for n in 0..cap {
            let area = Self::slot_area(cap, n);
            let (actor, skin, role, accent, action) = if side == 0 && n == 0 {
                let own = self.lan.guest_index.is_none();
                (
                    Some(hero(host)),
                    host.skin,
                    if own { "Você" } else { "Anfitrião" },
                    if own { GOLD } else { SKY },
                    (!linked).then_some(Act::Tab(Tab::Character)),
                )
            } else {
                let i = n - usize::from(side == 0);
                // In co-op the single partner stands beside the host. Remember
                // their original squad slot for the return to a 4v4 mode.
                if let Some(j) = self
                    .lan
                    .seats
                    .iter()
                    .position(|s| *s == (side, i) || c.mode == "defesa")
                {
                    let actor = self.lan.guests[j].as_ref().map(hero);
                    let me = self.lan.guest_index == Some(j);
                    (
                        actor,
                        self.lan.guests[j]
                            .as_ref()
                            .map_or(Skin::Original, |guest| guest.skin),
                        if actor.is_none() {
                            "Escolhendo…"
                        } else if me {
                            "Você"
                        } else {
                            "Jogador"
                        },
                        if me { GOLD } else { SKY },
                        None,
                    )
                } else {
                    let bot = self.lan.bot(side, i);
                    let edit = !linked || self.lan.view != LanView::Waiting;
                    (
                        bot,
                        Skin::Original,
                        if bot.is_some() {
                            "Bot"
                        } else if !teams {
                            "Convidar"
                        } else if edit {
                            "Adicionar"
                        } else {
                            "Bot automático"
                        },
                        color,
                        edit.then_some(Act::Lan(LanAct::Slot(side, i))),
                    )
                }
            };
            spots.push(Spot {
                area,
                actor,
                skin,
                role,
                color: accent,
                action,
            });
        }
        spots
    }

    pub(super) fn stage_room(&self, plan: &mut Backdrop<'static>, c: &Config, linked: bool) {
        plan.map = "sala";
        plan.pan = self.room_zoom();
        for (slot, spot) in self.places(c, linked).into_iter().enumerate() {
            let Some(actor) = spot.actor else { continue };
            let d = spot.area;
            let turn = if spot.role == "Você" { self.turn } else { 0. };
            let mut f = Figure::at(
                &actor.id,
                d.cx(),
                d.cy(),
                d.w,
                d.h,
                turn + if d.cx() < 760. { 0.21 } else { -0.19 },
            );
            f.skin = spot.skin.for_hero(&actor.id);
            f.state.phase = slot as f32 * 1.84;
            f.state.ranged = matches!(actor.id.as_str(), "medico" | "cartografo");
            if !self.reduced && spot.action.is_some() && spot.action == self.focus {
                f.state.result = self
                    .active
                    .get(&spot.action.unwrap())
                    .copied()
                    .unwrap_or(0.)
                    * 0.4;
            }
            plan.figures.push(f);
        }
    }

    fn room_spot(&mut self, p: &mut Paint, spot: Spot) {
        let d = spot.area;
        let x = d.cx();
        let active = spot.action.map_or(0., |a| {
            self.hit(
                r(x - d.w.min(205.) * 0.5, d.y - 75., d.w.min(205.), d.h + 81.),
                a,
            )
        });
        let open = self
            .lan
            .invite_choice
            .is_some_and(|(side, i)| spot.action == Some(Act::Lan(LanAct::Slot(side, i))));
        let active = if open { 1. } else { active };
        let ink = if active > 0.18 { GOLD } else { spot.color };
        let pulse = if self.reduced || open {
            0.
        } else {
            (self.time * 1.65 + x).sin()
        };
        if let Some(h) = spot.actor {
            let y = d.y - 51.;
            let size = if spot.role == "Você" { 27. } else { 23. };
            let w = p.width(&h.name, size, true) + 61.;
            p.slant(around(x, y, w, 35.), 4., DEEP.a(0.86));
            p.slant(around(x - 1., y + 17., w, 3.), 0.35, ink);
            p.icon(
                if spot.role == "Bot" {
                    "target"
                } else if spot.role == "Anfitrião" {
                    "star"
                } else {
                    "person"
                },
                x - w * 0.5 + 20.,
                y,
                20.,
                ink,
            );
            p.center(&h.name, x + 12., y - 1., size, CREAM);
            let label = spot.role;
            let tw = p.width(label, 15., true) + 24.;
            p.slant(around(x, y - 26., tw, 19.), 2., ink);
            p.center(label, x, y - 26., 15., INK);
            p.poly(
                [
                    [x - 7., y + 19.],
                    [x + 7., y + 19.],
                    [x, y + 26.],
                    [x, y + 26.],
                ],
                ink,
            );
        } else {
            let y = d.cy() + 6. + pulse * 3.;
            let r = 26. + active * 4.;
            for j in 1..=7 {
                let f = j as f32;
                p.sprite(
                    "disc",
                    around(x, d.bottom(), 65. + f * 15., 9. + f * 2.8),
                    ink.a(0.052 + active * 0.023),
                );
            }
            p.disc(x, y, r + 2., DEEP.a(0.74));
            p.ring(
                x,
                y,
                r,
                2.,
                1.,
                if active > 0.1 { GOLD } else { CREAM.a(0.87) },
            );
            if spot.action.is_some() {
                p.block(around(x, y, 23., 4.), CREAM);
                p.block(around(x, y, 4., 23.), CREAM);
            } else {
                p.icon(
                    if spot.role == "Bot automático" {
                        "dice"
                    } else {
                        "clock"
                    },
                    x,
                    y,
                    24.,
                    ink,
                );
            }
            if open {
                return;
            }
            let width = p.width(spot.role, 18., true) + 23.;
            p.slant(around(x, y + 45., width, 25.), 3., DEEP.a(0.8));
            p.center(
                spot.role,
                x,
                y + 45.,
                18.,
                if active > 0.1 { GOLD } else { CREAM },
            );
        }
    }

    fn room_link(
        &mut self,
        p: &mut Paint,
        y: f32,
        icon: &str,
        label: &str,
        value: &str,
        act: Option<Act>,
    ) {
        let t = act.map_or(0., |a| self.hit(r(28., y - 35., 273., 73.), a));
        let dx = if self.reduced { 0. } else { t * 6. };
        let ink = if t > 0.18 { GOLD } else { LIME };
        p.gradient(
            r(28., y - 32., 282., 65.),
            DEEP.a(0.74),
            DEEP.a(0.32),
            false,
        );
        p.slant(r(29., y - 26., 3., 53.), 0.4, ink);
        p.icon(icon, 62. + dx, y, 30., ink);
        p.body(label, 92. + dx, y - 13., 15., PALE);
        p.fit_title(
            value,
            92. + dx,
            y + 11.,
            24.,
            178.,
            if t > 0.15 { GOLD } else { CREAM },
        );
        if act.is_some() {
            p.icon("next", 284. + dx, y, 20., CREAM);
        }
    }

    fn room_scene(&mut self, p: &mut Paint, c: &Config, linked: bool) {
        let f = p.frame;
        p.gradient(
            r(f.x, f.y, 390. - f.x, f.h),
            DEEP.a(0.94),
            DEEP.a(0.),
            false,
        );
        p.gradient(r(f.x, f.y, f.w, 155. - f.y), DEEP.a(0.93), DEEP.a(0.), true);
        p.gradient(
            r(f.x, 485., f.w, f.bottom() - 485.),
            DEEP.a(0.),
            DEEP.a(0.98),
            true,
        );
        if !self.reduced {
            // Small warm glints at the edges of the clearing, below the faces.
            for (i, (x, y)) in [
                (326., 457.),
                (483., 527.),
                (537., 560.),
                (781., 484.),
                (985., 535.),
                (1182., 482.),
                (352., 537.),
                (1217., 402.),
            ]
            .into_iter()
            .enumerate()
            {
                let t = self.time * (0.67 + 0.04 * i as f32) + i as f32 * 9.21;
                let light = (0.46 + 0.52 * (t * 1.89).cos()).max(0.);
                let (x, y) = (x + 15. * t.sin(), y + 10. * (t * 1.4).cos());
                p.sprite("disc", around(x, y, 9., 9.), GOLD.a(light * 0.16));
                p.disc(x, y, 1.6, GOLD.a(light));
            }
        }
        self.back(p);
        if mode(c).teams {
            for (rival, label, x) in [(false, "Seu time", 554.), (true, "Rivais", 728.)] {
                let z = undead(c) != rival;
                let accent = if z { VIOLET } else { LIME };
                let d = around(x, 48., 165., 43.);
                let t = self.hit(d, Act::Lineup(rival));
                let selected = self.show_rivals == rival;
                let ink = if selected {
                    INK
                } else if t > 0.18 {
                    GOLD
                } else {
                    CREAM
                };
                p.slant(d, 5., if selected { accent } else { DEEP.a(0.73) });
                p.icon(if z { "skull" } else { "sprout" }, x - 53., 48., 24., ink);
                p.center(label, x + 13., 48., 22., ink);
            }
        }
        let limit = if cfg!(target_arch = "wasm32") {
            1
        } else {
            c.player_limit()
        };
        let count = self.lan.guests.len() + 1;
        if self.page == Page::Setup && !cfg!(target_arch = "wasm32") {
            let d = r(1012., 24., 224., 46.);
            let hover = self.hit(d, Act::Lan(LanAct::Join));
            let ink = if hover > 0.2 { GOLD } else { CREAM };
            p.slant(d, 5., DEEP.a(0.79));
            p.icon("monitor", 1046., 47., 24., SKY);
            p.center("Entrar na sala", 1140., 47., 21., ink);
        }
        let right = if self.page == Page::Lan || cfg!(target_arch = "wasm32") {
            1228.
        } else {
            990.
        };
        if limit > 1 {
            p.icon("person", right - 72., 47., 22., LIME);
            p.right(&format!("{} / {}", count, limit), right, 47., 22., CREAM);
        } else {
            p.right(
                if cfg!(target_arch = "wasm32") {
                    "Prévia limitada"
                } else {
                    "Solo"
                },
                right,
                47.,
                20.,
                LIME,
            );
        }
        for spot in self.places(c, linked) {
            self.room_spot(p, spot);
        }
    }

    fn room_options(&mut self, p: &mut Paint, c: &Config) {
        let rule = mode(c);
        let host = self.lan.view != LanView::Waiting;
        let edit = self.room_setup_enabled();
        self.room_link(
            p,
            241.,
            &rule.icon,
            "Modo",
            &rule.name,
            host.then_some(Act::Modes),
        );
        self.room_link(
            p,
            323.,
            "map",
            "Mapa",
            &world(c).name,
            edit.then_some(Act::Tab(Tab::Arena)),
        );
        self.room_link(
            p,
            405.,
            if undead(c) { "skull" } else { "sprout" },
            "Personagem",
            &hero(c).name,
            edit.then_some(Act::Tab(Tab::Character)),
        );
        if rule.teams && self.lan.can_invite() {
            let ally = !self.show_rivals;
            let d = r(992., 561., 230., 45.);
            let t = self.hit(d, Act::Lan(LanAct::InviteMenu(ally)));
            p.slant(d, 5., DEEP.a(0.82));
            p.icon("person", 1021., 583., 23., SKY);
            p.center(
                "Convidar",
                1123.,
                583.,
                21.,
                if t > 0.17 { GOLD } else { CREAM },
            );
        }
    }

    pub(super) fn room_setup(&mut self, p: &mut Paint, c: &Config, profile: &Profile) {
        let rule = mode(c);
        self.room_scene(p, c, false);
        self.room_options(p, c);
        self.mode_footer(p, c);
        let record = profile.best();
        if record.score > 0 && c.mode != "treino" {
            p.body("Recorde", 46., 489., 16., PALE);
            p.fit_title(
                &format!("{} pontos", record.score),
                46.,
                514.,
                22.,
                220.,
                GOLD,
            );
        }
        if !rule.teams && c.mode != "treino" {
            p.fit_title(&rule.goal, 423., 639., 24., 491., GOLD);
            let label = if c.mode == "defesa" && !cfg!(target_arch = "wasm32") {
                if self.lan.garden_bot.is_some() {
                    "Seu bot ajuda a defender o broto nas 20 hordas."
                } else {
                    "Jogue solo, com um bot ou com um amigo na rede local."
                }
            } else {
                &rule.text
            };
            p.para(label, r(424., 663., 480., 47.), 17., CREAM);
        }
        self.button(
            p,
            r(950., 624., 290., 72.),
            "INICIAR",
            Act::Start,
            "play",
            GOLD,
        );
    }
    pub(super) fn mode_list(&mut self, p: &mut Paint, preview: ModePreview) {
        let modes = &data().modes;
        let detail = &modes[preview.index];
        let f = p.frame;
        self.room_drawer(p, 405., false);
        p.gradient(
            r(410., 415., f.end() - 410., f.bottom() - 415.),
            DEEP.a(0.),
            DEEP.a(0.96),
            true,
        );
        self.room_back(p);
        p.title("Modo de jogo", 44., 104., 36., CREAM);
        let step = if modes.len() <= 3 { 88. } else { 73. };
        for (i, choice) in modes.iter().enumerate() {
            let rect = r(34., 149. + step * i as f32, 364., 59.);
            let t = self.hit(rect, Act::Pick(i));
            let selected = preview.index == i;
            let ink = if selected {
                INK
            } else if t > 0.15 {
                GOLD
            } else {
                CREAM
            };
            if selected {
                if self.keyboard && self.focus == Some(Act::Pick(i)) {
                    p.sprite("ribbon", rect.grow(9.), CREAM);
                }
                p.sprite("ribbon", rect.grow(5.), GOLD);
            } else {
                p.slant(rect, 5., LIME.a(0.10 * t));
                p.block(r(44., rect.bottom() + 6., 340., 1.), PALE.a(0.2));
            }
            let x = if selected { 0. } else { 4. * t };
            p.icon(
                &choice.icon,
                64. + x,
                rect.cy(),
                27.,
                if selected { INK } else { LIME },
            );
            p.fit_title(&choice.name, 91. + x, rect.cy(), 26., 272., ink);
            if selected {
                p.icon("check", 368., rect.cy(), 23., INK);
            }
        }

        let t = self.hit(r(30., 634., 265., 55.), Act::Random);
        p.icon("dice", 59., 661., 26., LIME);
        p.fit_title(
            "Modo aleatório",
            87.,
            661.,
            21.,
            209.,
            if t > 0.19 { GOLD } else { CREAM },
        );

        let film = r(464., 82., 768., 432.);
        let group = if cfg!(target_arch = "wasm32") {
            "Solo"
        } else if detail.teams {
            "Até 4 jogadores"
        } else if detail.id == "defesa" {
            "Solo ou em dupla"
        } else {
            "Solo"
        };
        p.icon(&detail.icon, 480., 44., 33., LIME);
        p.fit_title(&detail.name, 513., 44., 36., 466., CREAM);
        p.icon(
            "person",
            film.end() - p.width(group, 20., true) - 25.,
            44.,
            23.,
            LIME,
        );
        p.right(group, film.end(), 44., 20., PALE);
        p.slant(
            r(film.x + 11., film.bottom() - 6., film.w - 3., 12.),
            4.,
            LIME,
        );
        p.block(film.grow(3.), DEEP);
        p.mode_clip(&detail.id, film, preview.elapsed, preview.paused);
        p.fit_title(&detail.goal, film.x, 550., 28., film.w, GOLD);
        p.para(&detail.text, r(film.x, 583., film.w, 56.), 21., CREAM);

        let t = self.hit(r(451., 634., 225., 53.), Act::ToggleClip);
        let (icon, label) = if preview.paused {
            ("play", "Reproduzir vídeo")
        } else {
            ("pause", "Pausar vídeo")
        };
        p.icon(icon, 478., 661., 22., LIME);
        p.fit_title(
            label,
            501.,
            661.,
            20.,
            176.,
            if t > 0.17 { GOLD } else { CREAM },
        );
        if let Some(reason) = self.lan.mode_blocker(detail) {
            if self.focus == Some(Act::Tab(Tab::Mode)) {
                self.focus = Some(Act::Pick(preview.index));
            }
            p.icon("person", 717., 661., 23., GOLD);
            p.fit_title(reason, 742., 661., 21., 490., GOLD);
            return;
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

    pub(super) fn mode_footer(&mut self, p: &mut Paint, c: &Config) {
        let rule = mode(c);
        if rule.teams {
            p.icon(&rule.icon, 60., 663., 32., LIME);
            p.fit_title(&rule.goal, 92., 648., 24., 322., GOLD);
            p.body("4 × 4", 92., 679., 17., PALE);
            p.block(r(145., 670., 2., 18.), PALE.a(0.4));
            p.body("Os bots completam as equipes.", 159., 679., 17., CREAM);
        } else if c.mode != "treino" {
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
    }
    pub(super) fn bot_preview(&self) -> Option<&'static str> {
        let (side, i) = self.lan.editing?;
        let roster = self.lan.bot_roster(side);
        self.hovered_bot
            .and_then(|index| roster.get(index))
            .or_else(|| self.lan.bot(side, i))
            .or_else(|| roster.first())
            .map(|h| h.id.as_str())
    }

    pub(super) fn bot_picker(&mut self, p: &mut Paint, s: &Settings) {
        let Some((side, i)) = self.lan.editing else {
            return;
        };
        let roster = self.lan.bot_roster(side);
        self.room_drawer(p, 509., true);
        self.back(p);
        p.icon(
            if side == 0 { "shield" } else { "duel" },
            211.,
            45.,
            34.,
            if side == 0 { SKY } else { RED },
        );
        p.title(
            if side == 0 { "Bot aliado" } else { "Bot rival" },
            245.,
            45.,
            34.,
            CREAM,
        );

        let selected = self.lan.bot(side, i).map_or("", |h| h.id.as_str());
        self.roster(
            p,
            None,
            roster.iter().map(|h| (h.id.as_str(), h.name.as_str())),
            selected,
            116.,
            83.,
        );
        let preview = roster
            .iter()
            .find(|h| Some(h.id.as_str()) == self.bot_preview())
            .unwrap_or(&roster[0]);
        self.room_hero(p, preview, s, None);
        if !selected.is_empty() {
            self.button(
                p,
                r(35., 633., 299., 62.),
                "Remover bot",
                Act::Lan(LanAct::Bot(None)),
                "",
                RED,
            );
        }
        if self.lan.can_invite() {
            let label = if side == 0 {
                "Convidar aliado"
            } else {
                "Convidar rival"
            };
            self.button(
                p,
                r(944., 628., 297., 62.),
                label,
                Act::Lan(LanAct::Invite(side == 0)),
                "person",
                GOLD,
            );
        }
    }

    fn slot_menu(&mut self, p: &mut Paint, side: usize, i: usize) {
        let cap = if mode(&self.lan.config).teams { 4 } else { 2 };
        let slot = Self::slot_area(cap, i + usize::from(side == 0));
        let occupied = self.lan.bot(side, i).is_some();
        let invite = self.lan.can_invite();
        let count = 1 + usize::from(occupied) + usize::from(invite);
        let x = slot.cx();
        let y = slot.cy() + if occupied { 15. } else { 50. };
        let panel = r((x - 119.).max(317.), y, 238., 44. * count as f32 + 8.);
        p.slant(panel.offset(0., 5.), 4., DEEP.a(0.55));
        p.slant(panel, 4., DEEP);
        p.slant(r(panel.x + 4., y, panel.w, 3.), 0.2, GOLD);
        p.poly([[x - 8., y], [x, y - 8.], [x, y - 8.], [x + 8., y]], GOLD);
        let mut top = y + 5.;
        let mut row = |label: &str, icon: &str, action: LanAct, color: Color| {
            let d = r(panel.x + 5., top, panel.w - 10., 44.);
            let t = self.hit(d, Act::Lan(action));
            if top > y + 5. {
                p.block(r(d.x + 9., top, d.w - 18., 1.), PALE.a(0.18));
            }
            p.slant(d.grow(-1.), 2., color.a(t * 0.17));
            let remove = action == LanAct::Bot(None);
            if remove {
                p.ring(d.x + 22., d.cy(), 9., 2., 1., color);
                p.block(around(d.x + 22., d.cy(), 10., 2.), color);
            } else {
                p.icon(icon, d.x + 22., d.cy(), 22., color);
            }
            let ink = if t > 0.14 || remove { color } else { CREAM };
            p.fit_title(label, d.x + 44., d.cy(), 20., d.w - 55., ink);
            top += d.h;
        };
        if occupied {
            row("Trocar bot", "target", LanAct::EditBot, LIME);
        }
        if invite {
            row("Convidar jogador", "person", LanAct::Invite(side == 0), SKY);
        }
        if occupied {
            row("Remover bot", "", LanAct::Bot(None), RED);
        } else {
            row("Adicionar bot", "target", LanAct::EditBot, LIME);
        }
    }

    pub(super) fn invitation(&mut self, p: &mut Paint) {
        if let Some((side, i)) = self.lan.invite_choice {
            return self.slot_menu(p, side, i);
        }
        p.block(p.frame, DEEP.a(0.72));
        let teams = mode(&self.lan.config).teams && self.lan.can_invite();
        let height = if teams { 418. } else { 346. };
        let panel = around(640., 360., 682., height);
        p.slant(panel.offset(0., 9.), 13., DEEP.a(0.77));
        p.slant(panel, 13., LIME);
        p.slant(panel.grow(-3.), 13., INK);
        let y = panel.y + 48.;
        p.icon("person", 367., y, 35., LIME);
        p.title("Convidar", 397., y, 38., CREAM);
        p.fit_title(
            "Compartilhe o endereço e o código com quem está na sua rede.",
            351.,
            y + 46.,
            19.,
            578.,
            PALE,
        );
        p.slant(r(346., y + 76., 588., 107.), 6., DEEP);
        p.body("Endereço da sala", 367., y + 104., 18., PALE);
        p.fit_title(&self.lan.address, 367., y + 145., 32., 324., CREAM);
        p.block(r(706., y + 94., 2., 70.), PALE.a(0.23));
        p.body("Código de acesso", 730., y + 104., 18., PALE);
        p.fit_title(&self.lan.code, 728., y + 145., 43., 187., GOLD);
        if teams {
            p.title("Próximo convite", 351., y + 227., 22., CREAM);
            self.invitation_side(p, 559., y + 205., self.lan.invitation_ally, LanAct::Invite);
        }
        self.button(
            p,
            around(640., panel.bottom() - 62., 290., 59.),
            "Voltar à sala",
            Act::Back,
            "check",
            GOLD,
        );
        let close = around(937., y, 44., 44.);
        self.hit(close, Act::Back);
        let color = if !self.keyboard && close.contains(self.mouse) {
            GOLD
        } else {
            CREAM
        };
        for dx in [-9., 9.] {
            p.line(
                Vec2::new(close.cx() - dx, y - 9.),
                Vec2::new(close.cx() + dx, y + 9.),
                4.,
                color,
            );
        }
    }

    pub(super) fn room_wait(&mut self, p: &mut Paint) {
        let guest = self.lan.view == LanView::Waiting;
        let ready = self.lan.view == LanView::Ready;
        let c = self.lan.config.clone();
        self.room_scene(p, &c, true);
        self.room_options(p, &c);
        if c.mode == "defesa" {
            p.body("Dificuldade", 44., 489., 16., PALE);
            p.title(
                &data().difficulties[c.difficulty].name,
                44.,
                514.,
                22.,
                LIME,
            );
        }
        p.icon(
            if ready { "check" } else { "clock" },
            66.,
            665.,
            34.,
            if ready { LIME } else { GOLD },
        );
        p.fit_title(
            if guest {
                "Aguardando o anfitrião iniciar"
            } else if ready {
                "Tudo pronto!"
            } else {
                "Escolhendo personagem…"
            },
            99.,
            648.,
            25.,
            750.,
            CREAM,
        );
        p.body(
            if guest {
                "Seu personagem está confirmado."
            } else {
                &mode(&c).goal
            },
            100.,
            680.,
            18.,
            PALE,
        );
        if ready {
            self.button(
                p,
                r(935., 633., 308., 64.),
                "INICIAR",
                Act::Lan(LanAct::Start),
                "play",
                GOLD,
            );
        }
    }
}
