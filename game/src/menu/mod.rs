mod lan;
mod room;
pub use lan::{LanAct, LanCmd, LanView, Lobby};
mod panels;
mod scoreboard;
mod setup;
use crate::app::Instant;
use crate::{
    audio::demonstration_shots,
    paint::*,
    profile::{hero, mode, side_choice, undead, world, Profile, Settings, Summary, KEYS},
    scene::{Backdrop, Figure},
};
use broto_sim::{ballistics, data, Game, Skin};
use glam::Vec2;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    Setup,
    Lan,
    Book,
    Career,
    Guide,
    Options,
    Play,
    Paused,
    Perks,
    Results,
    Confirm,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Mode,
    Character,
    Arena,
}
impl Tab {
    pub fn next(self, back: bool) -> Self {
        match (self, back) {
            (Self::Mode, false) | (Self::Arena, true) => Self::Character,
            (Self::Character, false) | (Self::Mode, true) => Self::Arena,
            _ => Self::Mode,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Change {
    Language,
    Music,
    Effects,
    Sensitivity,
    Fov,
    Brightness,
    Quality,
    Mute,
    Invert,
    Radar,
    Damage,
    Motion,
    Fullscreen,
    #[cfg(not(target_arch = "wasm32"))]
    Vsync,
    Fps,
    Reticle,
}
impl Change {
    pub fn range(self) -> Option<(i32, i32)> {
        match self {
            Self::Music | Self::Effects => Some((0, 100)),
            Self::Sensitivity => Some((12, 200)),
            Self::Fov => Some((52, 100)),
            Self::Brightness => Some((75, 125)),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Act {
    Go(Page),
    Lan(LanAct),
    Back,
    Quit,
    #[cfg(not(target_arch = "wasm32"))]
    Release,
    Start,
    Restart,
    Leave,
    Accept,
    Perk(usize),
    Tab(Tab),
    Modes,
    ToggleClip,
    Lineup(bool),
    Pick(usize),
    Looks(bool),
    Skin(Skin),
    Side(bool),
    #[cfg(not(target_arch = "wasm32"))]
    Try,
    Choose,
    #[cfg(not(target_arch = "wasm32"))]
    Training,
    Difficulty(usize),
    Option(usize),
    OpenLink(&'static str),
    Change(Change),
    Bind(usize),
    Restore,
    Random,
}
#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub rect: Rect,
    pub action: Act,
}

const BOOK_ANTICIPATION: f32 = 0.28;

struct BookDemo {
    elapsed: f32,
    updated_at: Instant,
    fired: bool,
}

fn book_windup(id: &str) -> f32 {
    if id == "arqueiro" {
        0.52
    } else if let Some(melee) = broto_sim::melee(id) {
        melee.wind.max(0.22)
    } else {
        0.25
    }
}

#[derive(Clone, Copy)]
pub struct ModePreview {
    pub index: usize,
    pub elapsed: f32,
    pub paused: bool,
}

pub struct Menu {
    pub page: Page,
    pub lan: Lobby,
    pub online: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub new_version: Option<String>,
    pub tab: Tab,
    pub mode_preview: Option<ModePreview>,
    pub show_rivals: bool,
    pub show_skins: bool,
    pub option: usize,
    pub bind: Option<usize>,
    pub book_zombie: bool,
    pub book_index: usize,
    book_demo: Option<BookDemo>,
    surge_held: bool,
    surge_progress: f32,
    room_focus: f32,
    hovered_bot: Option<usize>,
    pub restart: bool,
    pub mouse: Vec2,
    pub keyboard: bool,
    pub focus: Option<Act>,
    home_focus: Act,
    pub hits: Vec<Hit>,
    pub turn: f32,
    pub speed: f32,
    pub age: f32,
    pub changed: f32,
    pub time: f32,
    pub toast: String,
    pub toast_until: f32,
    pub audio: bool,
    pub save_error: bool,
    pub summary: Summary,
    active: HashMap<Act, f32>,
    reduced: bool,
}
impl Default for Menu {
    fn default() -> Self {
        Self {
            page: Page::Home,
            lan: Lobby::default(),
            online: false,
            #[cfg(not(target_arch = "wasm32"))]
            new_version: None,
            tab: Tab::Mode,
            mode_preview: None,
            show_rivals: false,
            show_skins: false,
            option: 0,
            bind: None,
            book_zombie: false,
            book_index: 0,
            book_demo: None,
            surge_held: false,
            surge_progress: 0.,
            room_focus: 0.,
            hovered_bot: None,
            restart: false,
            mouse: Vec2::new(640., 360.),
            keyboard: true,
            focus: Some(Act::Go(Page::Setup)),
            home_focus: Act::Go(Page::Setup),
            hits: Vec::new(),
            turn: 0.,
            speed: 0.,
            age: 0.,
            changed: 10.,
            time: 0.,
            toast: String::new(),
            toast_until: 0.,
            audio: true,
            save_error: false,
            summary: Summary::default(),
            active: HashMap::new(),
            reduced: false,
        }
    }
}
impl Menu {
    pub fn open(&mut self, page: Page) {
        if self.page == Page::Home {
            self.home_focus = self.focus.unwrap_or(self.home_focus);
        }
        if self.page == Page::Options && page != Page::Options {
            self.toast_until = 0.;
        }
        self.page = page;
        self.show_skins = false;
        self.mode_preview = None;
        self.show_rivals = false;
        self.bind = None;
        self.turn = 0.;
        self.speed = 0.;
        self.age = 0.;
        self.changed = 4.;
        self.book_demo = None;
        self.end_surge_preview();
        if page == Page::Book {
            self.begin_book_demo();
        }
        self.hits.clear();
        self.active.clear();
        self.focus = match page {
            Page::Home => Some(self.home_focus),
            Page::Results if self.online => Some(Act::Go(Page::Lan)),
            Page::Setup if self.tab != Tab::Mode => Some(Act::Tab(Tab::Mode)),
            Page::Setup | Page::Results => Some(Act::Start),
            Page::Paused => Some(Act::Back),
            Page::Perks => Some(Act::Perk(0)),
            Page::Confirm => Some(Act::Back),
            Page::Options => Some(Act::Option(self.option)),
            Page::Book => Some(Act::Pick(self.book_index)),
            _ => None,
        };
        if page == Page::Lan {
            self.lan_focus();
        }
    }
    pub fn begin_book_demo(&mut self) {
        self.book_demo = Some(BookDemo {
            elapsed: 0.,
            updated_at: Instant::now(),
            fired: false,
        });
    }

    // A cold browser load may take longer than the entire demonstration.
    // Start the clock only once the new model can actually be rendered.
    #[cfg(target_arch = "wasm32")]
    pub fn book_assets_loaded(&mut self) {
        if let Some(demo) = &mut self.book_demo {
            if demo.elapsed == 0. {
                demo.updated_at = Instant::now();
            }
        }
    }

    pub fn cancel_book_demo(&mut self) {
        self.book_demo = None;
    }

    fn book_id(&self) -> &'static str {
        if self.book_zombie {
            &data().zombies[self.book_index].id
        } else {
            &data().plants[self.book_index].id
        }
    }

    fn book_playable(&self) -> bool {
        !self.book_zombie || data().fighters.iter().any(|h| h.id == self.book_id())
    }

    pub fn end_surge_preview(&mut self) {
        self.surge_held = false;
        self.surge_progress = 0.;
    }

    pub fn surge_key(&mut self, s: &Settings, key: crate::controls::Scancode, down: bool) -> bool {
        if self.surge_panel().is_none() || Self::preview_key(s) != Some(key) {
            return false;
        }
        self.surge_held = down;
        true
    }

    pub fn advance_book_demo(&mut self, now: Instant) -> Option<&'static str> {
        if self.page != Page::Book || self.reduced {
            return None;
        }
        let id = self.book_id();
        let demo = self.book_demo.as_mut()?;
        // Unlike simulation and menu transitions, the scheduled audio follows
        // real time. Keep the pose on that same timeline after the first shot.
        demo.elapsed += now.saturating_duration_since(demo.updated_at).as_secs_f32();
        demo.updated_at = now;
        let contact = BOOK_ANTICIPATION + book_windup(id);
        if demo.elapsed > 1.8 || (!demo.fired && demo.elapsed > contact + 0.22) {
            // Do not play an old demonstration after the window stalls.
            self.book_demo = None;
            return None;
        }
        if demo.fired || demo.elapsed < contact {
            return None;
        }
        // Start both the contact pose and the scheduled burst in this frame.
        demo.elapsed = contact;
        demo.fired = true;
        self.book_playable().then_some(id)
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = text.into();
        self.toast_until = self.time + 2.8;
    }
    pub fn pick(&self, x: Vec2) -> Option<Hit> {
        self.hits.iter().rev().copied().find(|h| h.rect.contains(x))
    }
    pub fn pointer(&mut self, x: Vec2) -> bool {
        let old = self.focus;
        self.mouse = x;
        self.keyboard = false;
        let hover = self.pick(x).map(|h| h.action);
        if self.page != Page::Home || hover.is_some() {
            self.focus = hover;
        }
        self.preview_bot_focus();
        self.focus.is_some() && self.focus != old
    }
    pub fn focus_direction(&mut self, dir: Vec2) {
        self.keyboard = true;
        // The level badge below Exit also links to Career. Skip that
        // duplicate shortcut when wrapping through the preview's menu.
        #[cfg(target_arch = "wasm32")]
        if self.page == Page::Home {
            match self.focus {
                Some(Act::Go(Page::Setup)) if dir.y < 0. => {
                    self.focus = Some(Act::Quit);
                    return;
                }
                Some(Act::Quit) if dir.y > 0. => {
                    self.focus = Some(Act::Go(Page::Setup));
                    return;
                }
                _ => {}
            }
        }
        let Some(current) = self.hits.iter().find(|h| Some(h.action) == self.focus) else {
            self.focus = self.hits.first().map(|h| h.action);
            self.lan_sync_field();
            return;
        };
        let center = |hit: &Hit| Vec2::new(hit.rect.cx(), hit.rect.cy());
        let origin = center(current);
        let next = self
            .hits
            .iter()
            .filter_map(|h| {
                let v = center(h) - origin;
                let forward = dir.dot(v);
                let side = dir.perp_dot(v).abs();
                if forward <= 0.01 {
                    return None;
                }
                let score = forward + side * 2.65 + if side > forward * 1.7 { 300. } else { 0. };
                Some((h.action, score))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        self.focus = if let Some((act, _)) = next {
            Some(act)
        } else {
            self.hits
                .iter()
                .min_by(|a, b| {
                    let calc =
                        |h: &Hit| dir.dot(center(h)) + 3.8 * dir.perp_dot(center(h) - origin).abs();
                    calc(a).total_cmp(&calc(b))
                })
                .map(|h| h.action)
        };
        self.preview_bot_focus();
        self.lan_sync_field();
    }
    // Keep the last bot visible while moving to the surge description or
    // rotating it. Only input events may select another model. On the web,
    // the resource list is resolved before update() paints the frame.
    fn preview_bot_focus(&mut self) {
        if let Some(Act::Lan(LanAct::Bot(Some(index)))) = self.focus {
            self.hovered_bot = Some(index);
        }
    }
    pub fn viewing_hero(&self) -> bool {
        match self.page {
            _ if self.room_setup_enabled() => self.tab == Tab::Character || self.lan.is_editing(),
            Page::Lan => self.lan.view == LanView::Pick || self.lan.is_editing(),
            _ => false,
        }
    }

    fn room_zoom(&self) -> f32 {
        let v = self.room_focus;
        v * v * (3. - 2. * v)
    }

    pub fn update(&mut self, dt: f32, s: &Settings) {
        self.reduced = s.reduced;
        self.age += dt;
        self.time += dt;
        if let Some(preview) = &mut self.mode_preview {
            if !preview.paused {
                preview.elapsed = (preview.elapsed + dt) % 6.;
            }
        }
        self.changed += dt;
        // Changing the selected hero must not restart the camera movement.
        let close = self.viewing_hero();
        self.room_focus = if self.reduced {
            f32::from(close)
        } else if close {
            (self.room_focus + dt / 0.27).min(1.)
        } else {
            (self.room_focus - dt / 0.22).max(0.)
        };
        if let Some(panel) = self.surge_panel() {
            let held = self.surge_held || !self.keyboard && panel.contains(self.mouse);
            self.surge_progress = if self.reduced {
                f32::from(held)
            } else if held {
                (self.surge_progress + dt / 0.32).min(1.)
            } else {
                (self.surge_progress - dt / 0.38).max(0.)
            };
        } else {
            self.end_surge_preview();
        }
        if self.reduced {
            // A silent, still presentation is maintained in reduced-motion mode.
            self.book_demo = None;
        }
        self.turn += self.speed * dt;
        self.speed *= (-dt * 8.).exp();
        if !self.keyboard && !self.lan.is_editing() && !matches!(self.page, Page::Play | Page::Home)
        {
            self.focus = self.pick(self.mouse).map(|h| h.action);
        }
        for h in &self.hits {
            let goal = if Some(h.action) == self.focus { 1. } else { 0. };
            let a = self.active.entry(h.action).or_default();
            *a += (goal - *a)
                * if s.reduced {
                    1.
                } else {
                    1. - (-dt * 21.).exp()
                };
        }
    }
    fn hit(&mut self, d: Rect, action: Act) -> f32 {
        self.hits.push(Hit { rect: d, action });
        *self.active.get(&action).unwrap_or(&0.)
    }
    fn button(
        &mut self,
        p: &mut Paint,
        d: Rect,
        text: &str,
        action: Act,
        icon: &str,
        accent: Color,
    ) {
        let t = self.hit(d, action);
        let f = d.grow(if self.reduced { 0. } else { t * 3. });
        p.sprite("ribbon", f.offset(0., 5.), DEEP.a(0.78));
        p.sprite("ribbon", f, if t > 0.4 { CREAM } else { accent });
        let size = (d.h * 0.44).min(32.).min(
            d.w * 0.82 * 36. / (p.width(text, 36., true) + if icon.is_empty() { 0. } else { 46. }),
        );
        let x = d.cx() - p.width(text, size, true) * 0.5;
        if !icon.is_empty() {
            p.icon(icon, x - size * 0.78, d.cy(), size * 0.91, INK)
        }
        p.title(
            text,
            x + if icon.is_empty() { 0. } else { size * 0.33 },
            d.cy(),
            size,
            INK,
        );
    }
    fn plain(&mut self, p: &mut Paint, d: Rect, text: &str, action: Act) {
        let t = self.hit(d, action);
        let c = if t > 0.22 { GOLD } else { CREAM };
        p.center(text, d.cx(), d.cy(), 23., c);
        if t > 0.05 {
            let w = p.width(text, 23., true) * t;
            p.block(around(d.cx(), d.cy() + 18., w, 3.), c);
        }
    }
    fn back(&mut self, p: &mut Paint) {
        let t = self.hit(r(29., 21., 135., 46.), Act::Back);
        let c = if t > 0.25 { GOLD } else { CREAM };
        p.icon("back", 56. - t * 4., 44., 25., c);
        p.title("Voltar", 78., 44., 23., c);
    }
    fn side(&mut self, p: &mut Paint, x: f32, y: f32, zombie: bool) {
        for (i, (name, icon)) in [("Plantas", "sprout"), ("Zumbis", "skull")]
            .iter()
            .enumerate()
        {
            let z = i == 1;
            let d = r(x + i as f32 * 189., y, 181., 45.);
            let h = self.hit(d, self.setup_action(Act::Side(z)));
            let c = if z { VIOLET } else { LIME };
            let fg = if zombie == z {
                INK
            } else if h > 0.25 {
                c
            } else {
                CREAM
            };
            p.slant(d, 4., if zombie == z { c } else { DEEP.a(0.62) });
            p.icon(icon, d.x + 32., d.cy(), 24., fg);
            p.title(name, d.x + 57., d.cy(), 23., fg);
        }
    }
    fn split(&self, p: &mut Paint, width: f32) {
        let d = p.frame;
        p.gradient(d, DEEP.a(0.2), DEEP.a(0.08), true);
        p.poly(
            [
                [d.x, d.y],
                [width + 60., d.y],
                [width - 20., d.bottom()],
                [d.x, d.bottom()],
            ],
            DEEP.a(0.93),
        );
        p.poly(
            [
                [width + 60., d.y],
                [width + 67., d.y],
                [width - 13., d.bottom()],
                [width - 20., d.bottom()],
            ],
            LIME.a(0.8),
        );
        p.poly(
            [
                [width + 73., d.y],
                [width + 75., d.y],
                [width - 5., d.bottom()],
                [width - 7., d.bottom()],
            ],
            CREAM.a(0.56),
        );
        for i in 0..9 {
            for j in 0..12 - i {
                let x = width - 38. - j as f32 * 13. + (i % 2) as f32 * 6.5;
                p.disc(
                    x,
                    704. - i as f32 * 12.,
                    3.5 - (i + j) as f32 * 0.23,
                    LIME.a(0.14),
                );
            }
        }
    }
    pub fn backdrop(&self, p: &Profile) -> Backdrop<'static> {
        let c = if self.page == Page::Lan {
            &self.lan.config
        } else {
            &p.config
        };
        let h = hero(c);
        let t = if self.reduced { 0. } else { self.time };
        let age = if self.reduced {
            1.
        } else {
            (self.changed / 0.37).min(1.)
        };
        let pop = (1. - age).powi(3);
        let yaw = self.turn - pop * 0.8;
        let mut plan = Backdrop {
            map: if cfg!(target_arch = "wasm32") {
                "vila"
            } else {
                &world(c).id
            },
            rail: None,
            figures: vec![],
            blur: 4.3,
            tint: 0.16,
            pan: 0.08,
        };
        if self.mode_preview.is_some() {
            plan.map = "sala";
            plan.pan = 0.;
            return plan;
        }
        let featured = |id: &'static str, x: f32, y: f32, w: f32, height: f32, angle: f32| {
            let mut f = Figure::at(
                id,
                x + pop * 58.,
                y + pop * 24.,
                w,
                height * (1. - 0.13 * pop),
                yaw + angle,
            );
            if id == "medico" {
                // The medic floats above his coat. Keep the cap below the header.
                f.area = around(
                    f.area.cx(),
                    f.area.cy() + height * 0.065,
                    f.area.w,
                    f.area.h * 0.91,
                );
            }
            f.state.ranged = matches!(id, "medico" | "cartografo");
            f.state.landing = pop;
            if !self.reduced && self.surge_progress == 0. {
                // Brief acknowledgment on selection, relaxing before the demo.
                f.state.result =
                    (self.changed * 4.8).min(std::f32::consts::PI).sin().max(0.) * 0.62;
            }
            if self.surge_panel().is_some() {
                let v = self.surge_progress;
                f.state.surge = v * v * (3. - 2. * v);
            }
            f
        };
        match self.page {
            Page::Home => {
                plan.map = "vila";
                plan.blur = 3.1;
                plan.tint = 0.;
                plan.pan = 0.32;
                let mut foe = Figure::at(
                    if cfg!(target_arch = "wasm32") {
                        "ferreiro"
                    } else {
                        "capitao"
                    },
                    1103.,
                    366.,
                    302.,
                    364.,
                    -0.72,
                );
                foe.state.phase = 1.84;
                foe.state.movement = 0.18;
                foe.state.attack = ((t * 1.1).sin() - 0.77).max(0.) * 3.3;
                plan.figures.push(foe);
                let mut lead = featured(&p_plant(p).id, 783., 348., 642., 534., -0.42);
                lead.skin = p.skin_for(lead.id);
                lead.state.special = (t * 0.87).sin().max(0.) * 0.36;
                plan.figures.push(lead);
            }
            _ if self.viewing_hero() => {
                let id = self.bot_preview().unwrap_or(&h.id);
                plan.map = "sala";
                plan.pan = self.room_zoom();
                let scale = 0.78 + plan.pan * 0.22;
                let height = if id == "medico" { 384. } else { 419. };
                let mut model = featured(id, room::FOCUS_X, 0., 385., height, -0.18);
                if !self.lan.is_editing() {
                    model.skin = c.skin.for_hero(id);
                }
                // The same ground contact is used during selection, rotation
                // and Surge. Only the gallery needs the full sideways entrance.
                // Pan out with the transforming silhouette. Tall plumes and
                // wide petals need room below the tag and beside the roster.
                let margin = match id {
                    "vitoria" | "pitaya" | "milho" => 0.20,
                    "cebola" | "orquidea" | "melancia" | "bananeira" => 0.14,
                    "geada" | "roqueiro" | "apicultor" | "pimenta" | "dioneia" => 0.09,
                    _ => 0.058,
                };
                let floor = 558.;
                let size = scale * (1. - pop * 0.045 - model.state.surge * margin);
                model.area = r(
                    room::FOCUS_X - 190. * size,
                    floor - height * size,
                    380. * size,
                    height * size,
                );
                model.yaw = self.turn - 0.18 - pop * 0.34;
                plan.figures.push(model);
            }
            _ if self.room_setup_enabled() => match self.tab {
                Tab::Mode => self.stage_room(&mut plan, c, false),
                Tab::Character => unreachable!(),
                Tab::Arena => {
                    plan.blur = 0.;
                    plan.tint = 0.;
                    plan.pan = 0.54 + (t * 0.14).sin() * 0.46;
                    plan.map = &data().arena(world(c), mode(c)).id;
                    plan.rail = (c.mode == "escolta").then_some(&world(c).id);
                    if c.mode == "defesa" {
                        plan.pan = 0.43 + (t * 0.21).sin() * 0.19;
                    } else if mode(c).teams {
                        plan.pan = (t * 0.18).sin() * 0.18;
                    }
                }
            },
            Page::Lan if matches!(self.lan.view, LanView::Join | LanView::Connecting) => {
                plan.map = "sala";
                plan.pan = self.room_zoom();
                let mut model = Figure::at(&h.id, 897., 365., 404., 362., -0.29);
                model.skin = c.skin.for_hero(&h.id);
                model.state.ranged = matches!(h.id.as_str(), "medico" | "cartografo");
                plan.figures.push(model);
            }
            Page::Lan
                if matches!(
                    self.lan.view,
                    LanView::Ready | LanView::Hosting | LanView::Waiting
                ) =>
            {
                self.stage_room(&mut plan, c, true);
            }
            Page::Book => {
                let id = self.book_id();
                // Allow room for the raised bow, melee arcs and forward lean
                // above the text panel, including during a 3-D rotation.
                let mut f = if self.book_playable() {
                    featured(id, 897., 226., 390., 286., -0.29)
                } else {
                    featured(id, 897., 236., 410., 310., -0.29)
                };
                f.skin = p.skin_for(id);
                if !self.reduced {
                    if let Some(demo) = &self.book_demo {
                        let wind = book_windup(id);
                        let relative = demo.elapsed - BOOK_ANTICIPATION;
                        let impact = demo.elapsed - (BOOK_ANTICIPATION + wind);
                        f.state.windup = if impact < 0. {
                            (relative / wind).clamp(0., 1.)
                        } else {
                            0.
                        };
                        let duration = if broto_sim::melee(id).is_some() {
                            0.42
                        } else {
                            0.18
                        };
                        for &shot in demonstration_shots(id) {
                            let age = impact - shot;
                            if age >= 0. {
                                f.state.attack = f.state.attack.max((1. - age / duration).max(0.));
                            }
                        }
                        f.state.attack_side = 1.;
                        f.state.ranged = if self.book_playable() {
                            broto_sim::melee(id).is_none()
                        } else {
                            data().zombies[self.book_index].shot.is_some()
                        };
                        // Plant rigs express the anticipation through stem
                        // inertia and the contact through squash and lean.
                        if !self.book_zombie {
                            f.state.motion_lag.z = -1.3 * f.state.windup;
                        }
                    }
                }
                plan.figures.push(f);
            }
            _ => {
                plan.blur = 7.;
                plan.tint = 0.63;
            }
        }
        plan
    }
    pub fn render(&mut self, p: &mut Paint, profile: &Profile, game: Option<&Game>) {
        self.hits.clear();
        let alpha = p.alpha;
        if self.viewing_hero() && !self.reduced {
            p.alpha *= 0.42 + 0.58 * (self.room_zoom() * 1.6).min(1.);
        }
        // The room and dialog share Back and Invite. Keep highlights and
        // navigation inside the dialog while still drawing the live roster.
        let dialog = self.lan.has_invitation();
        let background = dialog.then(|| std::mem::take(&mut self.active));
        match self.page {
            Page::Home => self.home(p, profile),
            Page::Setup | Page::Lan if self.mode_preview.is_some() => {
                self.mode_list(p, self.mode_preview.unwrap());
            }
            Page::Setup => self.setup(p, profile),
            Page::Lan => self.lan_screen(p, profile),
            Page::Book => self.book(p, profile),
            Page::Guide => self.guide(p, profile),
            Page::Options => self.options(p, profile),
            Page::Career => self.career(p, profile),
            Page::Play => {}
            _ => {
                if let Some(g) = game {
                    self.game_menu(p, g)
                }
            }
        }
        p.alpha = alpha;
        if let Some(active) = background {
            self.active = active;
            self.hits.clear();
            self.invitation(p);
        }
        if !self.reduced && self.age < 0.15 && self.page != Page::Play {
            p.block(p.frame, DEEP.a(0.32 * (1. - self.age / 0.15)));
        }
        if self.toast_until > self.time {
            let w = p.width(&self.toast, 18., false) + 46.;
            p.slant(around(640., 83., w, 39.), 3., DEEP.a(0.97));
            p.mid(&self.toast, 640., 83., 18., GOLD);
        }
    }
    fn home(&mut self, p: &mut Paint, profile: &Profile) {
        let view = p.frame;
        let t = if self.reduced { 0. } else { self.time };
        p.gradient(
            r(view.x, view.y, 587. - view.x, view.h),
            DEEP.a(0.99),
            DEEP.a(0.),
            false,
        );
        p.gradient(
            r(view.x, view.y, 397. - view.x, view.h),
            INK.a(0.59),
            INK.a(0.),
            false,
        );
        p.gradient(
            r(view.x, 539., view.w, view.bottom() - 539.),
            DEEP.a(0.),
            DEEP.a(0.42),
            true,
        );
        let intro = if self.reduced {
            0.
        } else {
            (1. - self.age / 0.46).max(0.).powi(3)
        };
        p.sprite(
            "title",
            r(1. - 170. * intro, 23. + (t * 1.6).sin() * 2., 493., 261.),
            WHITE,
        );
        #[cfg(target_arch = "wasm32")]
        {
            // The loader may disappear quickly on a repeat visit.
            let stamp = r(819., 23., 423., 94.);
            p.slant(stamp, 4., DEEP.a(0.94));
            p.block(r(stamp.x + 9., stamp.y + 9., 3., stamp.h - 18.), LIME);
            p.title("Prévia limitada", stamp.x + 25., stamp.y + 22., 23., LIME);
            p.para(
                "Mais modos, mapas, personagens e partidas em rede local só na versão completa para PC.",
                r(stamp.x + 25., stamp.y + 49., stamp.w - 41., 43.),
                17.,
                CREAM,
            );
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.new_version.is_some() {
            let card = r(903., 30., 337., 77.);
            let hover = self.hit(card, Act::Release);
            let ink = if hover > 0.15 { GOLD } else { LIME };
            p.slant(card.offset(0., 4.), 5., DEEP.a(0.44));
            p.slant(card, 5., DEEP.a(0.95));
            p.slant(r(card.x, card.y, 5., card.h), 5., ink);
            p.ring(942., 68., 18., 2., 1., ink);
            p.line(Vec2::new(942., 77.), Vec2::new(942., 60.), 3., ink);
            for dx in [-7., 7.] {
                p.line(Vec2::new(942. + dx, 67.), Vec2::new(942., 60.), 3., ink);
            }
            p.fit_title("Atualização disponível", 974., 54., 22., 237., CREAM);
            let version = self.new_version.as_deref().unwrap();
            p.fit_title(version, 974., 82., 18., 85., ink);
            p.body("Ver no GitHub", 1070., 82., 16., PALE);
            p.icon("next", 1211., 80., 18., ink);
        }
        let rows = [
            ("JOGAR", Act::Go(Page::Setup)),
            ("Almanaque", Act::Go(Page::Book)),
            ("Carreira", Act::Go(Page::Career)),
            ("Como jogar", Act::Go(Page::Guide)),
            ("Opções", Act::Go(Page::Options)),
            #[cfg(not(target_arch = "wasm32"))]
            ("Sair", Act::Quit),
            #[cfg(target_arch = "wasm32")]
            ("Sair da prévia", Act::Quit),
        ];
        let focus = self
            .focus
            .filter(|a| {
                #[cfg(not(target_arch = "wasm32"))]
                if *a == Act::Release && self.new_version.is_some() {
                    return true;
                }
                rows.iter().any(|r| r.1 == *a)
            })
            .unwrap_or(self.home_focus);
        for (i, (title, action)) in rows.iter().enumerate() {
            let first = i == 0;
            let step = 52.;
            let y = if first { 334. } else { 356. + i as f32 * step };
            let active = focus == *action;
            let leaving_preview = cfg!(target_arch = "wasm32") && *action == Act::Quit;
            let hover = self.hit(
                r(
                    54.,
                    y - if first { 34. } else { 22. },
                    337.,
                    if first { 67. } else { 42. },
                ),
                *action,
            );
            let dx = if self.reduced {
                0.
            } else {
                hover * 10.
                    - (1. - (self.age - 0.034 * i as f32) / 0.32)
                        .clamp(0., 1.)
                        .powi(3)
                        * 129.
            };
            if active {
                let d = around(
                    219. + dx,
                    y,
                    if first { 351. } else { 325. },
                    if first { 71. } else { 49. },
                );
                p.sprite("ribbon", d.offset(0., 4.), DEEP.a(0.76));
                p.sprite("ribbon", d, GOLD);
                if !leaving_preview {
                    p.icon("next", d.end() - 48., y, 26., INK);
                }
            }
            let sz: f32 = if first { 39. } else { 30. };
            let sz = if leaving_preview {
                let size = sz.min(228. / p.width(title, 1., true));
                let x = 90. + dx + p.width(title, size, true) + 25.;
                p.icon("exit", x, y, 26., if active { INK } else { CREAM });
                size
            } else {
                sz
            };
            if !active {
                p.title(title, 90. + dx, y + 2., sz, DEEP.a(0.83));
            }
            p.title(title, 90. + dx, y, sz, if active { INK } else { CREAM });
        }
        let h = self.hit(r(52., 645., 316., 58.), Act::Go(Page::Career));
        p.icon("star", 88., 670., 25., GOLD);
        p.title(
            &format!("Nível {}", profile.level()),
            110.,
            669.,
            22.,
            if h > 0.3 { GOLD } else { CREAM },
        );
        p.slant(r(202., 664., 150., 10.), 1., DEEP);
        p.slant(
            r(202., 664., 150. * (profile.xp % 1000) as f32 / 1000., 10.),
            1.,
            LIME,
        );
        if self.save_error {
            p.body("Não foi possível gravar o perfil", 379., 669., 17., GOLD)
        }
    }
}
fn p_plant(p: &Profile) -> &'static broto_sim::Hero {
    data()
        .plants
        .iter()
        .find(|h| h.id == p.config.plant)
        .unwrap_or(&data().plants[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_does_not_change_the_selected_look_or_another_seats_choice() {
        let mut p = Profile::default();
        p.config.plant = "maracuja".into();
        p.config.mode = "equipes".into();
        p.equip("maracuja", Skin::Aurora);
        let mut menu = Menu::default();
        menu.open(Page::Setup);
        menu.tab = Tab::Character;
        menu.focus = Some(Act::Skin(Skin::Original));
        assert_eq!(menu.backdrop(&p).figures[0].skin, Skin::Aurora);
        menu.show_skins = true;
        assert_eq!(menu.backdrop(&p).figures[0].skin, Skin::Aurora);
        menu.focus = Some(Act::Skin(Skin::Aviator));
        assert_eq!(menu.backdrop(&p).figures[0].skin, Skin::Aurora);
        menu.focus = Some(Act::Skin(Skin::Cosmonaut));
        assert_eq!(menu.backdrop(&p).figures[0].skin, Skin::Aurora);
        menu.focus = None;
        assert_eq!(menu.backdrop(&p).figures[0].skin, Skin::Aurora);
        let mut other = p.config.clone();
        other.skin = Skin::Original;
        menu.open(Page::Lan);
        menu.lan = Lobby::new(&p.config);
        menu.lan.guests.push(Some(other.clone()));
        menu.lan.seats.push((0, 0));
        menu.lan.view = LanView::Ready;
        let choices = |m: &Menu| {
            m.backdrop(&p)
                .figures
                .iter()
                .map(|f| (f.id, f.skin))
                .collect::<Vec<_>>()
        };
        let expected = [("maracuja", Skin::Aurora), ("maracuja", Skin::Original)];
        assert_eq!(choices(&menu), expected);
        menu.lan.view = LanView::Waiting;
        menu.lan.friend = Some(p.config.clone());
        menu.lan.config = other;
        menu.lan.guest_index = Some(0);
        assert_eq!(choices(&menu), expected);
    }

    #[test]
    fn costume_card_and_surge_preview_have_distinct_hover_targets() {
        let mut menu = Menu::default();
        let p = Profile::default();
        menu.open(Page::Setup);
        menu.tab = Tab::Character;
        menu.show_skins = true;
        menu.pointer(Vec2::new(1090., 475.));
        menu.update(0.4, &p.settings);
        assert_eq!(menu.surge_progress, 0.);
        menu.pointer(Vec2::new(1090., 578.));
        menu.update(0.4, &p.settings);
        assert_eq!(menu.surge_progress, 1.);
    }

    #[test]
    fn surge_preview_follows_hover_rebinding_and_reduced_motion() {
        use crate::controls::Scancode as Key;
        let mut menu = Menu::default();
        let mut p = Profile::default();
        menu.open(Page::Setup);
        menu.tab = Tab::Character;
        let progress = |m: &Menu| m.backdrop(&p).figures[0].state.surge;
        let panel = menu.surge_panel().unwrap();
        menu.pointer(Vec2::new(panel.cx(), panel.cy()));
        menu.update(0.16, &p.settings);
        assert!((progress(&menu) - 0.5).abs() < 0.001);
        menu.pointer(Vec2::new(420., 560.));
        menu.update(0.25, &p.settings);
        assert_eq!(progress(&menu), 0.);
        let slot = crate::controls::Ability::Surge.key();
        p.settings.bindings[slot] = "V".into();
        p.settings.reduced = true;
        assert!(!menu.surge_key(&p.settings, Key::C, true));
        assert!(menu.surge_key(&p.settings, Key::V, true));
        menu.update(0.016, &p.settings);
        assert_eq!(menu.backdrop(&p).figures[0].state.surge, 1.);
        menu.open(Page::Book);
        assert_eq!(menu.backdrop(&p).figures[0].state.surge, 0.);
        p.settings.bindings[slot] = "Return".into();
        assert!(!menu.surge_key(&p.settings, Key::Return, true));
        menu.book_zombie = true;
        menu.book_index = data()
            .zombies
            .iter()
            .position(|z| z.id == "sucata")
            .unwrap();
        assert!(menu.surge_panel().is_none());
    }
    #[test]
    fn room_and_character_drawers_share_the_stage_and_hovered_bot() {
        let mut menu = Menu::default();
        let mut p = Profile::default();
        p.config.mode = "equipes".into();
        p.config.side = "plant".into();
        menu.lan.sync(&p.config);
        menu.open(Page::Setup);
        assert_eq!(menu.backdrop(&p).map, "sala");
        menu.tab = Tab::Character;
        menu.update(0.1, &p.settings);
        let first = menu.backdrop(&p);
        assert_eq!(first.map, "sala");
        assert!((0.0..1.0).contains(&first.pan));
        menu.update(0.3, &p.settings);
        let close = menu.backdrop(&p);
        assert_eq!(close.pan, 1.);
        assert_eq!(
            first.figures[0].area.bottom(),
            close.figures[0].area.bottom()
        );
        menu.tab = Tab::Mode;
        p.settings.reduced = true;
        menu.update(0.01, &p.settings);
        assert_eq!(menu.backdrop(&p).pan, 0.);

        menu.lan.act(LanAct::Slot(0, 0));
        menu.lan.act(LanAct::EditBot);
        menu.lan_focus();
        // A panel opening beneath a stationary pointer must not change
        // the actor after the web preview has resolved its assets.
        let point = Vec2::new(374., 200.);
        menu.pointer(point);
        let before = menu.bot_preview();
        menu.hit(
            around(point.x, point.y, 72., 84.),
            Act::Lan(LanAct::Bot(Some(1))),
        );
        menu.update(0.01, &p.settings);
        assert_eq!(menu.bot_preview(), before);
        menu.pointer(point);
        assert_eq!(menu.bot_preview(), Some(data().plants[1].id.as_str()));
        menu.update(0.01, &p.settings);
        let panel = menu.surge_panel().unwrap();
        menu.pointer(Vec2::new(panel.cx(), panel.cy()));
        menu.update(0.01, &p.settings);
        let bot = menu.backdrop(&p);
        assert_eq!(bot.map, "sala");
        assert_eq!(bot.figures[0].id, data().plants[1].id);
        assert_eq!(bot.figures[0].state.surge, 1.);
        assert_eq!(menu.lan.active_bots(), [Vec::<String>::new(), Vec::new()]);
        menu.lan.back();
        menu.lan_focus();
        menu.lan.act(LanAct::Slot(1, 0));
        menu.lan.act(LanAct::EditBot);
        assert_eq!(menu.bot_preview(), Some(data().fighters[0].id.as_str()));
        menu.lan.back();
        menu.lan.view = LanView::Pick;
        menu.open(Page::Lan);
        assert_eq!(menu.backdrop(&p).map, "sala");
    }

    #[test]
    fn book_burst_pose_uses_real_time_even_at_ten_fps() {
        use std::time::Duration;
        let mut menu = Menu::default();
        let profile = Profile::default();
        menu.open(Page::Book);
        menu.book_index = data().plants.iter().position(|h| h.id == "milho").unwrap();
        let start = menu.book_demo.as_ref().unwrap().updated_at;
        // At 10 FPS, ordinary menu updates still use the 80 ms cap.
        for frame in 1..=5 {
            menu.update(0.08, &profile.settings);
            assert_eq!(
                menu.advance_book_demo(start + Duration::from_millis(100 * frame)),
                None
            );
        }
        let contact = start + Duration::from_millis(600);
        menu.update(0.08, &profile.settings);
        assert_eq!(menu.advance_book_demo(contact), Some("milho"));
        assert_eq!(menu.backdrop(&profile).figures[0].state.attack, 1.);
        for (elapsed_ms, last_shot) in [(100, 0.069), (200, 0.138)] {
            menu.update(0.08, &profile.settings);
            assert_eq!(
                menu.advance_book_demo(contact + Duration::from_millis(elapsed_ms)),
                None
            );
            let attack = menu.backdrop(&profile).figures[0].state.attack;
            let expected = 1. - (elapsed_ms as f32 / 1000. - last_shot) / 0.18;
            assert!((attack - expected).abs() < 0.001, "{attack} vs {expected}");
        }
        assert_eq!(
            menu.advance_book_demo(contact + Duration::from_secs(2)),
            None
        );
        assert!(menu.book_demo.is_none());
    }

    #[test]
    fn book_does_not_replay_after_stall_or_lost_focus() {
        use std::time::Duration;
        let mut menu = Menu::default();
        menu.open(Page::Book);
        let start = menu.book_demo.as_ref().unwrap().updated_at;
        assert_eq!(menu.advance_book_demo(start + Duration::from_secs(1)), None);
        assert!(menu.book_demo.is_none());
        menu.begin_book_demo();
        menu.cancel_book_demo();
        assert_eq!(
            menu.advance_book_demo(Instant::now() + Duration::from_secs(1)),
            None
        );
    }

    #[test]
    fn o_espaco_entre_opcoes_mantem_o_ultimo_destaque() {
        let mut m = Menu::default();
        for (i, page) in [Page::Book, Page::Career, Page::Guide, Page::Options]
            .into_iter()
            .enumerate()
        {
            m.hit(r(54., 379. + i as f32 * 47., 337., 45.), Act::Go(page));
        }
        for (i, page) in [Page::Book, Page::Career, Page::Guide, Page::Options]
            .into_iter()
            .enumerate()
        {
            let y = 401. + i as f32 * 47.;
            m.pointer(Vec2::new(171., y));
            m.pointer(Vec2::new(176., y + 24.));
            m.update(0.04, &Settings::default());
            assert_eq!(m.focus, Some(Act::Go(page)));
            m.pointer(Vec2::new(700., y));
            assert_eq!(m.focus, Some(Act::Go(page)));
            assert!(m.pick(Vec2::new(700., y)).is_none());
        }
        m.open(Page::Options);
        m.open(Page::Home);
        assert_eq!(m.focus, Some(Act::Go(Page::Options)));
    }
}
