#[cfg(not(target_arch = "wasm32"))]
use crate::net::Network;
#[cfg(target_arch = "wasm32")]
pub(crate) use crate::web::Instant;
#[cfg(target_arch = "wasm32")]
use crate::web::{seed, Loading};
use crate::{
    audio::Sound,
    controls::{Controls, MouseButton, Scancode as Key},
    gpu::Device,
    hud::Hud,
    menu::{Act, Change, LanAct, LanCmd, LanView, Menu, Page, Tab},
    paint::{r, Paint, DEEP, WHITE},
    preview::Forecast,
    profile::{undead, Profile, Settings, Storage},
    scene::Scene,
};
use broto_sim::{data, Game};
use glam::Vec2;
#[cfg(not(target_arch = "wasm32"))]
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::Mod,
};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use std::time::Instant;
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(not(target_arch = "wasm32"))]
fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

pub struct App {
    pub menu: Menu,
    pub profile: Profile,
    pub scene: Scene,
    pub paint: Paint,
    pub game: Option<Game>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) network: Network,
    #[cfg(target_arch = "wasm32")]
    pub(crate) loading: Loading,
    pub done: bool,
    pub controls: Controls,
    hud: Hud,
    pub(crate) sound: Sound,
    storage: Storage,
    sliding: Option<Change>,
    dragging: bool,
    elapsed: f32,
    frames: u32,
    fps: f32,
    dirty: bool,
    save_timer: f32,
}

impl App {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(sdl: &sdl2::Sdl, g: &Device, temporary: bool) -> Result<Self, String> {
        Self::build(Sound::new(sdl), g, temporary)
    }
    pub(crate) fn build(mut sound: Sound, g: &Device, temporary: bool) -> Result<Self, String> {
        let (mut profile, storage) = Storage::open(temporary);
        if profile
            .settings
            .bindings
            .iter()
            .any(|k| Key::from_name(k).is_none())
        {
            profile.settings.bindings = Settings::default().bindings;
        }
        sound.configure(&profile.settings);
        sound.mode("menu");
        let mut menu = Menu::default();
        menu.audio = sound.available();
        menu.save_error = storage.error;
        Ok(Self {
            paint: Paint::new(g)?,
            scene: Scene::new(g)?,
            menu,
            profile,
            sound,
            storage,
            game: None,
            #[cfg(not(target_arch = "wasm32"))]
            network: Network::default(),
            #[cfg(target_arch = "wasm32")]
            loading: Loading::Ready,
            done: false,
            controls: Controls::default(),
            hud: Hud::default(),
            sliding: None,
            dragging: false,
            elapsed: 0.,
            frames: 0,
            fps: 0.,
            dirty: false,
            save_timer: 0.,
        })
    }
    pub fn playing(&self) -> bool {
        self.menu.page == Page::Play
    }
    fn announcing(&self) -> bool {
        self.playing() && self.game.as_ref().is_some_and(|g| g.result_left > 0.)
    }
    pub fn save(&mut self) {
        if self.dirty {
            self.storage.save(&self.profile);
            self.menu.save_error = self.storage.error;
            self.dirty = self.storage.error;
            self.save_timer = 5.;
        }
    }
    fn modified(&mut self) {
        self.profile.sync_skin();
        if self.menu.room_setup_enabled() {
            self.menu.lan.sync(&self.profile.config);
        }
        self.dirty = true;
        self.save_timer = 0.45;
    }
    fn go(&mut self, page: Page) {
        if self.menu.page == Page::Book {
            self.sound.stop_preview();
        }
        self.controls = Controls::default();
        if self.menu.page == Page::Paused && page == Page::Play {
            // An offline pause can leave a bow drawn until the next tick,
            // including when focus is lost and restored between two frames.
            self.controls.cancel_fire();
        }
        self.dragging = false;
        self.sliding = None;
        if page == Page::Setup {
            self.menu.lan.sync(&self.profile.config);
        }
        self.menu.open(page);
        if page == Page::Play {
            self.scene.resume();
        }
        self.sound.mode(if page == Page::Play {
            "play"
        } else if self.game.is_some() {
            "pause"
        } else {
            "menu"
        });
    }
    fn leave_lan(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.network = Network::default();
        }
        self.game = None;
        self.menu.online = false;
        self.menu.lan.reset(&self.profile.config);
        self.menu.tab = Tab::Mode;
        self.go(Page::Setup);
    }
    fn lan_error(&mut self, message: String) {
        let old = self.menu.lan.view;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.network = Network::default();
        }
        if self.menu.online {
            if self.game.as_ref().is_some_and(|g| g.over.is_some()) {
                self.go(Page::Results);
                return;
            }
            self.leave_lan();
        } else {
            if matches!(old, LanView::Join | LanView::Connecting) {
                self.menu.lan.view = LanView::Join;
                self.menu.lan.guests.clear();
                self.menu.lan.guest_index = None;
                self.menu.lan.friend = None;
                self.menu.lan_focus();
            } else {
                self.leave_lan();
            }
        }
        self.menu.toast(message);
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn enter_match(&mut self, game: Game) {
        self.menu.online = true;
        if game.garden_bot() {
            self.menu.toast("Seu parceiro saiu. Um bot assumiu a planta.");
        }
        self.scene.start(&game);
        self.hud = Hud::default();
        self.game = Some(game);
        self.go(Page::Play);
    }
    fn lan_command(&mut self, cmd: LanCmd, previous: LanView) {
        match cmd {
            LanCmd::Disconnect => self.leave_lan(),
            LanCmd::None if self.menu.page == Page::Setup => self.menu.lan_focus(),
            #[cfg(target_arch = "wasm32")]
            _ => {
                let _ = previous;
                self.go(Page::Home);
            }
            #[cfg(not(target_arch = "wasm32"))]
            _ => match self.network.command(cmd, &mut self.menu.lan, seed()) {
                Ok(Some(game)) => self.enter_match(game),
                Err(err) => self.lan_error(err),
                Ok(None) if previous != self.menu.lan.view => self.menu.lan_focus(),
                Ok(None) => {}
            },
        }
    }
    fn start(&mut self, training: Option<usize>) {
        if self.menu.online {
            self.leave_lan();
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.loading = Loading::Start(training);
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.prepare_match(training);
    }
    pub(crate) fn prepare_match(&mut self, training: Option<usize>) {
        #[cfg(target_arch = "wasm32")]
        let training = {
            let _ = training;
            None
        };
        let mut config = self.profile.config.clone();
        if training.is_some() {
            config.mode = "treino".into();
            // The almanac's "Enfrentar no treino" selects a zombie target.
            if self.menu.page == Page::Book {
                config.side = "plant".into();
            }
        }
        if self.menu.page == Page::Confirm || self.menu.page == Page::Results {
            if let Some(prev) = &self.game {
                config = prev.config.clone();
            }
        }
        let mut config = crate::profile::match_config(&config);
        config.skin = self.profile.skin_for(config.hero_id());
        let mut game = match self.menu.lan.garden_bot.as_deref() {
            Some(plant) if config.mode == "defesa" && !cfg!(target_arch = "wasm32") => {
                match Game::new_garden_with_bot(config.clone(), plant, seed()) {
                    Ok(game) => game,
                    Err(message) => {
                        self.menu.toast(message);
                        return;
                    }
                }
            }
            _ => Game::new(config.clone(), seed()),
        };
        if game.teams {
            self.menu.lan.sync(&config);
            let [allies, rivals] = self.menu.lan.active_bots();
            if let Err(message) = game.set_party_bots(&allies, &rivals) {
                self.menu.toast(message);
                return;
            }
        }
        if let Some(i) = training {
            game.train(i);
        } else if let Some(prev) = &self.game {
            if prev.mode == "treino" {
                game.mission.moving = prev.mission.moving;
                game.train(prev.mission.training_index);
            }
        }
        game.prepare_navigation();
        #[cfg(not(target_arch = "wasm32"))]
        self.scene.start(&game);
        #[cfg(target_arch = "wasm32")]
        {
            self.loading = Loading::Scene;
        }
        self.hud = Hud::default();
        self.game = Some(game);
        self.go(Page::Play);
        self.save();
    }
    fn back(&mut self) {
        if self.menu.bind.take().is_some() {
            return;
        }
        if self.menu.lan.has_invitation() || self.menu.lan.is_editing() {
            self.menu.lan.back();
            self.menu.lan_focus();
            return;
        }
        if self.menu.mode_preview.take().is_some() {
            self.menu.hits.clear();
            self.menu.focus = Some(Act::Modes);
            return;
        }
        match self.menu.page {
            Page::Play => self.go(Page::Paused),
            Page::Paused => self.go(Page::Play),
            Page::Perks if self.menu.online => self.act(Act::Leave),
            Page::Confirm
                if self.menu.online && self.game.as_ref().is_some_and(|g| g.choices.is_some()) =>
            {
                self.go(Page::Perks)
            }
            Page::Confirm => self.go(Page::Paused),
            _ if self.menu.room_setup_enabled() && self.menu.tab != Tab::Mode => {
                self.menu.tab = Tab::Mode;
                self.menu.end_surge_preview();
                self.menu.turn = 0.;
                self.menu.speed = 0.;
                self.menu.lan_focus();
            }
            Page::Lan => self.leave_lan(),
            Page::Results if self.menu.online => self.leave_lan(),
            Page::Results => {
                self.game = None;
                self.go(Page::Setup);
            }
            Page::Home | Page::Perks => {}
            Page::Options if self.game.is_some() => self.go(Page::Paused),
            _ => self.go(Page::Home),
        }
    }
    fn select(&mut self, i: usize) {
        let c = &mut self.profile.config;
        let d = data();
        if self.menu.page == Page::Book {
            if self.menu.book_index == i {
                return;
            }
            self.sound.stop_preview();
            self.menu.book_index = i;
            self.menu.begin_book_demo();
        } else {
            match self.menu.tab {
                Tab::Mode => {
                    if let Some(preview) = &mut self.menu.mode_preview {
                        if let Some(target) = d.modes.get(i) {
                            if i != preview.index {
                                preview.index = i;
                                preview.elapsed = 0.;
                            }
                            if self.menu.keyboard && self.menu.lan.mode_blocker(target).is_none() {
                                self.menu.focus = Some(Act::Tab(Tab::Mode));
                            }
                        }
                    }
                    return;
                }
                Tab::Character if undead(c) => c.fighter = d.fighters[i].id.clone(),
                Tab::Character => c.plant = d.plants[i].id.clone(),
                Tab::Arena => {
                    if let Some(map) = d
                        .maps
                        .get(i)
                        .filter(|m| crate::profile::map_available(c, m))
                    {
                        c.map = map.id.clone();
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            broto_sim::demo::normalize(c);
            self.modified();
        }
        self.menu.changed = 0.;
        self.menu.turn = 0.;
        self.menu.speed = 0.;
    }
    fn change(&mut self, c: Change, dir: i32, x: Option<f32>) {
        use Change::*;
        let s = &mut self.profile.settings;
        if let Some((lo, hi)) = c.range() {
            let v = match c {
                Music => &mut s.music,
                Effects => &mut s.fx,
                Sensitivity => &mut s.sensitivity,
                Brightness => &mut s.brightness,
                _ => &mut s.fov,
            };
            let step = if c == Fov { 2 } else { 5 };
            *v = if let Some(x) = x {
                lo + ((hi - lo) as f32 * ((x - 743.) / 320.).clamp(0., 1.)).round() as i32
            } else {
                (*v + step * dir).clamp(lo, hi)
            };
        } else {
            match c {
                Language => s.language = s.language.cycle(dir),
                Quality => s.quality = (s.quality as i32 + dir).rem_euclid(3) as usize,
                Reticle => s.reticle = (s.reticle as i32 + dir).rem_euclid(4) as usize,
                Mute => s.muted = !s.muted,
                Invert => s.inverted = !s.inverted,
                Radar => s.radar = !s.radar,
                Damage => s.numbers = !s.numbers,
                Motion => s.reduced = !s.reduced,
                Fullscreen => s.fullscreen = !s.fullscreen,
                #[cfg(not(target_arch = "wasm32"))]
                Vsync => s.vsync = !s.vsync,
                Fps => s.show_fps = !s.show_fps,
                _ => unreachable!(),
            }
        }
        self.sound.configure(s);
        self.modified();
    }
    fn confirm_mode(&mut self, index: usize) -> bool {
        let target = &data().modes[index];
        if let Some(reason) = self.menu.lan.mode_blocker(target) {
            self.menu.toast(reason);
            return false;
        }
        let c = &mut self.profile.config;
        #[cfg(not(target_arch = "wasm32"))]
        if self.menu.page == Page::Lan {
            if !self
                .network
                .change_mode(&mut self.menu.lan, target, c.difficulty)
            {
                return false;
            }
            c.side.clone_from(&self.menu.lan.config.side);
        }
        c.mode.clone_from(&target.id);
        c.map = crate::profile::world(c).id.clone();
        #[cfg(target_arch = "wasm32")]
        broto_sim::demo::normalize(c);
        self.modified();
        self.menu.mode_preview = None;
        true
    }

    pub fn act(&mut self, act: Act) {
        // Keyboard shortcuts, controller input and stale mouse events must
        // respect the same modal boundary as the painted hit targets.
        if self.menu.lan.has_invitation()
            && !matches!(act, Act::Back | Act::Lan(LanAct::Invite(_)))
            && !(self.menu.lan.invite_choice.is_some()
                && matches!(act, Act::Lan(LanAct::EditBot | LanAct::Bot(None))))
        {
            return;
        }
        if self.menu.mode_preview.is_some()
            && !matches!(
                act,
                Act::Back | Act::Pick(_) | Act::ToggleClip | Act::Tab(Tab::Mode) | Act::Random
            )
        {
            return;
        }
        self.sound.play(match act {
            Act::Pick(_) | Act::Skin(_) | Act::Tab(_) | Act::Perk(_) => "select",
            Act::Back => "back",
            _ => "click",
        });
        self.menu.bind = None;
        match act {
            Act::Lan(action) => {
                if self.menu.room_setup_enabled() {
                    self.menu.lan.sync(&self.profile.config);
                }
                let prev = self.menu.lan.view;
                let cmd = self.menu.lan.act(action);
                if self.menu.lan.view == LanView::Pick {
                    let config = &mut self.menu.lan.config;
                    config.skin = self.profile.skin_for(config.hero_id());
                }
                self.menu.changed = 0.;
                self.menu.speed = 0.;
                self.menu.turn = 0.;
                self.menu.hits.clear();
                if self.menu.page == Page::Setup
                    && (cmd == LanCmd::Host || self.menu.lan.view == LanView::Join)
                {
                    let rivals = self.menu.show_rivals;
                    self.go(Page::Lan);
                    self.menu.show_rivals = cmd == LanCmd::Host && rivals;
                }
                if cmd == LanCmd::None {
                    if matches!(
                        action,
                        LanAct::Slot(..) | LanAct::Bot(_) | LanAct::Invite(_) | LanAct::InviteMenu(_) | LanAct::EditBot
                    ) {
                        self.menu.lan_focus();
                    }
                } else {
                    self.lan_command(cmd, prev);
                }
            }
            Act::Go(Page::Lan) => self.leave_lan(),
            Act::Go(page) => {
                if page == Page::Setup {
                    self.menu.tab = Tab::Mode;
                }
                self.go(page)
            }
            Act::Back => self.back(),
            Act::Quit => self.done = true,
            #[cfg(not(target_arch = "wasm32"))]
            Act::Release => {
                if self.menu.page == Page::Home && self.menu.new_version.is_some()
                    && sdl2::url::open_url(crate::updates::RELEASES).is_err()
                {
                    self.menu.toast("Não foi possível abrir o GitHub no navegador.");
                }
            }
            Act::Start
                if self.menu.lan.is_editing()
                    || self.menu.room_setup_enabled() && self.menu.tab != Tab::Mode => {}
            Act::Start if self.menu.page == Page::Lan => {
                if self.menu.room_setup_enabled() {
                    // A guest can finish connecting between the last draw and this click.
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Err(reason) = self.network.lobby(&mut self.menu.lan, &self.profile.config) {
                        self.lan_error(reason);
                        return;
                    }
                    if !self.menu.lan.guests.is_empty() {
                        self.menu.lan_focus();
                        return;
                    }
                    self.leave_lan();
                    self.start(None);
                }
            }
            Act::Start => self.start(None),
            #[cfg(not(target_arch = "wasm32"))]
            Act::Training => self.start(Some(0)),
            #[cfg(not(target_arch = "wasm32"))]
            Act::Try => self.start(Some(self.menu.book_index)),
            Act::Choose => {
                let c = &mut self.profile.config;
                #[cfg(target_arch = "wasm32")]
                if self.menu.book_zombie {
                    let id = &data().zombies[self.menu.book_index].id;
                    if !data().fighters.iter().any(|h| h.id == *id) {
                        return;
                    }
                    c.fighter = id.clone();
                    c.side = "zombie".into();
                    if c.mode == "defesa" {
                        c.mode = "equipes".into();
                    }
                } else {
                    c.plant = data().plants[self.menu.book_index].id.clone();
                    c.side = "plant".into();
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    c.plant = data().plants[self.menu.book_index].id.clone();
                    c.side = "plant".into();
                }
                self.menu.tab = Tab::Character;
                self.go(Page::Setup);
                self.modified();
            }
            Act::Restart if self.menu.online => {}
            Act::Restart | Act::Leave => {
                self.menu.restart = act == Act::Restart;
                self.go(Page::Confirm);
            }
            Act::Accept if self.menu.online => self.leave_lan(),
            Act::Accept => {
                if self.menu.restart {
                    self.start(None)
                } else {
                    self.game = None;
                    self.go(Page::Setup)
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            Act::Perk(i) if self.menu.online => {
                if let Some(g) = self.game.as_mut() {
                    match self.network.perk(g, i) {
                        Ok(true) => self.go(Page::Play),
                        Ok(false) => {}
                        Err(e) => self.lan_error(e),
                    }
                }
            }
            Act::Perk(i) => {
                if self.game.as_mut().is_some_and(|g| g.choose(i)) {
                    self.go(Page::Play)
                }
            }
            Act::Modes => {
                if !(self.menu.page == Page::Setup
                    || self.menu.page == Page::Lan
                        && matches!(self.menu.lan.view, LanView::Ready | LanView::Hosting))
                    || self.menu.lan.is_editing()
                    || self.menu.tab != Tab::Mode
                {
                    return;
                }
                let index = data()
                    .modes
                    .iter()
                    .position(|m| m.id == self.profile.config.mode)
                    .unwrap_or(0);
                self.menu.mode_preview = Some(crate::menu::ModePreview {
                    index,
                    elapsed: 0.,
                    paused: self.profile.settings.reduced,
                });
                self.menu.hits.clear();
                self.menu.focus = Some(Act::Pick(index));
            }
            Act::ToggleClip => {
                if let Some(preview) = &mut self.menu.mode_preview {
                    preview.paused = !preview.paused;
                }
            }
            Act::Lineup(rivals) => {
                self.menu.show_rivals = rivals;
                self.menu.hits.clear();
                self.menu.focus = Some(Act::Lineup(rivals));
                self.menu.turn = 0.;
                self.menu.speed = 0.;
                self.menu.changed = 0.;
            }
            Act::Tab(tab) => {
                if let Some(preview) = self.menu.mode_preview {
                    if !self.confirm_mode(preview.index) {
                        return;
                    }
                }
                self.menu.show_rivals = false;
                self.menu.tab = tab;
                self.menu.show_skins = false;
                self.menu.end_surge_preview();
                self.menu.changed = 0.;
                self.menu.turn = 0.;
                self.menu.speed = 0.;
                self.menu.hits.clear();
                self.menu.focus = Some(match tab {
                    Tab::Mode => Act::Modes,
                    Tab::Character => {
                        let c = &self.profile.config;
                        let cast = if undead(c) {
                            &data().fighters
                        } else {
                            &data().plants
                        };
                        Act::Pick(
                            cast.iter()
                                .position(|h| h.id == crate::profile::hero(c).id)
                                .unwrap_or(0),
                        )
                    }
                    Tab::Arena => Act::Pick(
                        data()
                            .maps
                            .iter()
                            .position(|map| {
                                map.id == crate::profile::world(&self.profile.config).id
                            })
                            .unwrap_or(0),
                    ),
                });
            }
            Act::Looks(show) => {
                if self.menu.viewing_hero() && !self.menu.lan.is_editing() {
                    self.menu.show_skins = show;
                    self.menu.focus = Some(act);
                    self.menu.hits.clear();
                }
            }
            Act::Skin(skin) => {
                if !self.menu.show_skins || !self.menu.viewing_hero() || self.menu.lan.is_editing()
                {
                    return;
                }
                let guest = self.menu.page == Page::Lan && self.menu.lan.view == LanView::Pick;
                let config = if guest {
                    &self.menu.lan.config
                } else {
                    &self.profile.config
                };
                let id = &crate::profile::hero(config).id;
                if skin.for_hero(id) != skin {
                    return;
                }
                self.profile.equip(id, skin);
                if guest {
                    self.menu.lan.config.skin = skin;
                }
                self.modified();
            }
            Act::Pick(i) => self.select(i),
            Act::Side(z) => {
                if self.menu.page == Page::Book {
                    if self.menu.book_zombie == z {
                        return;
                    }
                    self.sound.stop_preview();
                    self.menu.book_zombie = z;
                    self.menu.book_index = 0;
                    self.menu.begin_book_demo();
                } else {
                    self.profile.config.side = if z { "zombie" } else { "plant" }.into();
                    #[cfg(target_arch = "wasm32")]
                    broto_sim::demo::normalize(&mut self.profile.config);
                    self.modified();
                }
                self.menu.hits.clear();
                self.menu.changed = 0.;
                self.menu.turn = 0.;
            }
            Act::Difficulty(i) => {
                if !matches!(self.profile.config.mode.as_str(), "defesa" | "infinito")
                    || i >= data().difficulties.len()
                {
                    return;
                }
                self.profile.config.difficulty = i;
                self.modified();
            }
            Act::Option(i) => {
                self.menu.option = i;
                self.menu.hits.clear();
                self.menu.focus = Some(Act::Option(i));
            }
            Act::OpenLink(url) => {
                #[cfg(not(target_arch = "wasm32"))]
                let failed = sdl2::url::open_url(url).is_err();
                #[cfg(target_arch = "wasm32")]
                let failed = web_sys::window().is_none_or(|window| {
                    window
                        .open_with_url_and_target_and_features(url, "_blank", "noopener")
                        .is_err()
                });
                if failed {
                    self.menu.toast("Não foi possível abrir o link no navegador.");
                }
            }
            Act::Change(c) => {
                let x = (!self.menu.keyboard).then_some(self.menu.mouse.x);
                if x.is_some() && c.range().is_some() {
                    self.sliding = Some(c);
                }
                let middle = if c == Change::Language { 206. } else { 1060. };
                self.change(c, if x.is_some_and(|x| x < middle) { -1 } else { 1 }, x);
            }
            Act::Bind(i) => self.menu.bind = Some(i),
            Act::Restore => {
                let language = self.profile.settings.language;
                self.profile.settings = Settings::default();
                self.profile.settings.language = language;
                self.sound.configure(&self.profile.settings);
                self.menu.toast("Controles e opções restaurados");
                self.modified();
            }
            Act::Random => {
                let d = data();
                let c = &self.profile.config;
                if let Some(preview) = self.menu.mode_preview {
                    let choices: Vec<_> = d
                        .modes
                        .iter()
                        .enumerate()
                        .filter(|(i, m)| {
                            *i != preview.index && self.menu.lan.mode_blocker(m).is_none()
                        })
                        .map(|(i, _)| i)
                        .collect();
                    if !choices.is_empty() {
                        self.select(choices[seed() as usize % choices.len()]);
                    }
                    return;
                }
                if self.menu.tab == Tab::Arena {
                    let choices: Vec<_> = d
                        .maps
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| crate::profile::map_available(c, m))
                        .filter(|(_, m)| m.id != c.map)
                        .map(|(i, _)| i)
                        .collect();
                    if !choices.is_empty() {
                        self.select(choices[seed() as usize % choices.len()]);
                    } else {
                        self.menu
                            .toast("Este modo está disponível na Vila dos Ventos.");
                    }
                    return;
                }
                let (n, cur) = match self.menu.tab {
                    Tab::Mode => return,
                    Tab::Character if undead(c) => (
                        d.fighters.len(),
                        d.fighters.iter().position(|h| h.id == c.fighter),
                    ),
                    Tab::Character => (
                        d.plants.len(),
                        d.plants.iter().position(|h| h.id == c.plant),
                    ),
                    Tab::Arena => unreachable!(),
                };
                self.select((cur.unwrap_or(0) + 1 + seed() as usize % (n - 1)) % n);
            }
        }
    }
    pub(crate) fn key_event(&mut self, k: Key, down: bool, alt: bool, shift: bool) {
        if self.menu.surge_key(&self.profile.settings, k, down) {
            return;
        }
        if !down {
            if self.playing() {
                self.controls.key(&self.profile.settings, k, false);
            }
            return;
        }
        if let Some(i) = self.menu.bind.take() {
            if k == Key::Escape {
                return;
            }
            if matches!(k, Key::F11 | Key::P | Key::Tab) || k.name().is_empty() {
                self.menu.toast("Essa tecla já tem uma função fixa.");
                return;
            }
            self.profile.settings.assign(i, k.name());
            self.modified();
            self.sound.play("select");
            return;
        }
        if k == Key::F11 || (k == Key::Return && alt) {
            self.change(Change::Fullscreen, 1, None);
            return;
        }
        if self.playing() {
            if self.announcing() && matches!(k, Key::Escape | Key::P) {
                return;
            }
            if k == Key::Escape || k == Key::P {
                if k == Key::Escape && self.controls.cancel() {
                    return;
                }
                self.go(Page::Paused);
            } else {
                self.controls.key(&self.profile.settings, k, true);
            }
            return;
        }
        self.menu.keyboard = true;
        if self.menu.lan_edit_key(k) {
            return;
        }
        match k {
            Key::Escape => self.act(Act::Back),
            Key::P if self.menu.page == Page::Paused => self.act(Act::Back),
            Key::Return | Key::KpEnter | Key::Space => {
                let default = match self.menu.page {
                    Page::Results if self.menu.online => Some(Act::Go(Page::Lan)),
                    _ if self.menu.mode_preview.is_some() => Some(Act::Tab(Tab::Mode)),
                    _ if self.menu.room_setup_enabled() && self.menu.tab != Tab::Mode => Some(Act::Tab(Tab::Mode)),
                    Page::Setup | Page::Results => Some(Act::Start),
                    Page::Home => Some(Act::Go(Page::Setup)),
                    Page::Paused => Some(Act::Back),
                    _ => None,
                };
                if let Some(a) = self.menu.focus.or(default) {
                    self.act(a);
                }
            }
            Key::Tab if self.menu.mode_preview.is_some() || self.menu.lan.has_invitation() => {
                // The close icon and the Back button are two mouse targets,
                // but a single keyboard stop.
                let mut actions = Vec::with_capacity(self.menu.hits.len());
                for h in &self.menu.hits {
                    if !actions.contains(&h.action) {
                        actions.push(h.action);
                    }
                }
                if !actions.is_empty() {
                    let n = actions.len();
                    let current = actions.iter().position(|&a| Some(a) == self.menu.focus);
                    let next = match (current, shift) {
                        (Some(i), true) => (i + n - 1) % n,
                        (Some(i), false) => (i + 1) % n,
                        (None, true) => n - 1,
                        (None, false) => 0,
                    };
                    self.menu.focus = Some(actions[next]);
                }
            }
            Key::Tab if self.menu.room_setup_enabled() && !self.menu.lan.is_editing() => {
                self.act(Act::Tab(self.menu.tab.next(shift)))
            }
            Key::Num1 | Key::Num2 | Key::Num3 if self.menu.page == Page::Perks => {
                self.act(Act::Perk(if k == Key::Num1 {
                    0
                } else if k == Key::Num2 {
                    1
                } else {
                    2
                }))
            }
            Key::Up | Key::Left | Key::Down | Key::Right | Key::Tab => {
                let dir = match k {
                    Key::Up => Vec2::NEG_Y,
                    #[cfg(target_arch = "wasm32")]
                    Key::Tab if shift && self.menu.page == Page::Home => Vec2::NEG_Y,
                    Key::Left => Vec2::NEG_X,
                    Key::Right => Vec2::X,
                    _ => Vec2::Y,
                };
                if let Some(Act::Change(c)) = self.menu.focus {
                    if dir.x != 0.
                        && (c.range().is_some()
                            || matches!(c, Change::Reticle | Change::Quality | Change::Language))
                    {
                        self.change(c, dir.x as i32, None);
                        return;
                    }
                }
                self.menu.focus_direction(dir);
                self.sound.play("hover");
            }
            _ => {}
        }
    }
    pub(crate) fn focus_lost(&mut self) {
        self.dragging = false;
        self.sliding = None;
        self.menu.bind = None;
        self.menu.end_surge_preview();
        if self.menu.page == Page::Book {
            self.menu.cancel_book_demo();
            self.sound.stop_preview();
        }
        if self.playing()
            && !self.announcing()
            && self.game.as_ref().is_some_and(|g| g.over.is_none())
        {
            self.go(Page::Paused);
        }
        self.save();
    }
    pub(crate) fn motion(&mut self, position: Vec2, xrel: i32, yrel: i32) {
        let (dx, dy) = (xrel as f32, yrel as f32);
        if self.playing() {
            let game = self.game.as_mut().unwrap();
            let s = &self.profile.settings;
            let p = &mut game.player;
            if p.down <= 0. && p.hp > 0. {
                let zoom = matches!(game.hero.id.as_str(), "bambu" | "mergulhador" | "arqueiro");
                let sensitivity = 0.00248 * s.sensitivity as f32 / 82.
                    * (1. - p.aim * if zoom { 0.69 } else { 0.36 });
                p.yaw = (p.yaw + dx * sensitivity).rem_euclid(std::f32::consts::TAU);
                p.pitch = (p.pitch - dy * sensitivity * if s.inverted { -1. } else { 1. })
                    .clamp(-1.31, 1.31);
                self.scene.motion.mouse(dx, dy);
            }
        } else {
            let pt = self.paint.point(position);
            if let Some(c) = self.sliding {
                self.change(c, 1, Some(pt.x));
            } else if self.dragging {
                self.menu.turn += dx * 0.009;
                self.menu.speed = dx.clamp(-25., 25.) * 0.13;
            } else if self.menu.pointer(pt) {
                self.sound.play("hover");
            }
        }
    }
    pub(crate) fn mouse_down(&mut self, position: Vec2, mouse_btn: MouseButton, clicks: u8) {
        // A double click on Select or Back must not also trigger Start or
        // disconnect the host in the room revealed underneath.
        if clicks > 1
            && matches!(self.menu.page, Page::Setup | Page::Lan)
            && (mouse_btn == MouseButton::Right
                || self.menu.pick(self.paint.point(position)).is_some_and(|h| {
                    matches!(h.action, Act::Back | Act::Start | Act::Lan(LanAct::Start))
                }))
        {
            return;
        }
        if self.playing() {
            self.controls.mouse(mouse_btn, true);
        } else if mouse_btn == MouseButton::Left {
            let pt = self.paint.point(position);
            self.menu.pointer(pt);
            if let Some(hit) = self.menu.pick(pt) {
                self.act(hit.action);
            } else if self.menu.lan.invite_choice.is_some() {
                // Consume the click, even if it was over Start or another control.
                self.act(Act::Back);
            } else if !self.menu.lan.has_invitation() && pt.x > 500.
                && (self.menu.page == Page::Book
                    || self.menu.viewing_hero() && pt.x < 930.
                    || self.menu.room_setup_enabled()
                        && self.menu.tab == Tab::Mode
                        && self.menu.mode_preview.is_none()
                        && !self.menu.lan.is_editing())
            {
                self.dragging = true;
            }
        } else if mouse_btn == MouseButton::Right {
            if self.menu.bind.take().is_none() {
                self.act(Act::Back);
            }
        }
    }
    pub(crate) fn mouse_up(&mut self, mouse_btn: MouseButton) {
        self.dragging = false;
        self.sliding = None;
        if self.playing() {
            self.controls.mouse(mouse_btn, false);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn event(&mut self, e: Event, (w, h): (u32, u32)) {
        let xy = |x: i32, y: i32| Vec2::new(x as f32 / w.max(1) as f32, y as f32 / h.max(1) as f32);
        let alt = Mod::LALTMOD | Mod::RALTMOD;
        let shift = Mod::LSHIFTMOD | Mod::RSHIFTMOD;
        match e {
            Event::Quit { .. }
            | Event::Window {
                win_event: WindowEvent::Close,
                ..
            } => self.done = true,
            Event::Window {
                win_event: WindowEvent::FocusLost | WindowEvent::Minimized,
                ..
            } => self.focus_lost(),
            Event::TextInput { text, .. } if self.menu.page == Page::Lan => {
                self.menu.lan.type_text(&text)
            }
            Event::KeyDown {
                scancode: Some(k),
                repeat: false,
                keymod,
                ..
            } => self.key_event(k, true, keymod.intersects(alt), keymod.intersects(shift)),
            Event::KeyUp {
                scancode: Some(k),
                keymod,
                ..
            } => self.key_event(k, false, keymod.intersects(alt), keymod.intersects(shift)),
            Event::MouseMotion {
                xrel, yrel, x, y, ..
            } => self.motion(xy(x, y), xrel, yrel),
            Event::MouseButtonDown {
                mouse_btn,
                x,
                y,
                clicks,
                ..
            } => self.mouse_down(xy(x, y), mouse_btn, clicks),
            Event::MouseButtonUp { mouse_btn, .. } => self.mouse_up(mouse_btn),
            _ => {}
        }
    }
    fn advance(
        &mut self,
        dt: f32,
    ) -> Result<(Vec<broto_sim::Event>, Option<Forecast>, f32), String> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.menu.page == Page::Lan && self.network.connected() {
            let old = self.menu.lan.view;
            let setup = self.menu.room_setup_enabled();
            let editing = self.menu.lan.is_editing();
            let dialog = self.menu.lan.has_invitation();
            if let Some(game) = self
                .network
                .lobby(&mut self.menu.lan, &self.profile.config)?
            {
                self.enter_match(game);
            } else if old != self.menu.lan.view
                || setup != self.menu.room_setup_enabled()
                || editing != self.menu.lan.is_editing()
                || dialog != self.menu.lan.has_invitation()
            {
                if self.menu.lan.view == LanView::Pick {
                    let config = &mut self.menu.lan.config;
                    config.skin = self.profile.skin_for(config.hero_id());
                }
                if setup && !self.menu.room_setup_enabled() && self.menu.tab != Tab::Mode {
                    self.menu.tab = Tab::Mode;
                    self.menu.end_surge_preview();
                }
                self.menu.lan_focus();
            }
        }
        let playing = self.playing();
        let mut preview = None;
        let mut scene_dt = dt;
        let mut events = Vec::new();
        #[cfg(not(target_arch = "wasm32"))]
        if self.menu.online && self.menu.page == Page::Results {
            self.network.flush_result();
        }
        if playing || self.menu.online && self.menu.page != Page::Results {
            let game = self.game.as_mut().unwrap();
            let was_over = game.over.is_some();
            scene_dt = game.scene_delta(dt);
            if game.result_left > 0. {
                self.controls.cancel();
                self.controls.map = false;
            }
            let spectating = game.player.down > 0.;
            let input = if playing && !spectating {
                self.controls.step(dt)
            } else {
                // The LAN host keeps simulating while a menu is open.
                broto_sim::Input {
                    cancel_fire: true,
                    ..Default::default()
                }
            };
            #[cfg(target_arch = "wasm32")]
            game.step(dt, &input);
            #[cfg(not(target_arch = "wasm32"))]
            if self.menu.online {
                let had_bot = game.garden_bot();
                let before = self.network.countdown();
                if let Err(error) = self.network.tick(game, &input, dt) {
                    // The last write can fail after the match has been decided.
                    // Persist that decision exactly once before leaving the room.
                    if !was_over && game.over.is_some() {
                        self.menu.summary = self.profile.record_lan(game);
                        self.modified();
                        self.save();
                    }
                    return Err(error);
                }
                if !had_bot && game.garden_bot() && game.over.is_none() {
                    self.menu.toast("Seu parceiro saiu. Um bot assumiu a planta.");
                }
                let count = self.network.countdown();
                if before != count {
                    self.sound.play(if count == 0 { "wave" } else { "hover" });
                }
                if before > 0 || count > 0 || self.network.waiting(game).is_some() {
                    self.controls.cancel();
                }
            } else if game.garden_bot() {
                game.step_party(dt, &input, &[]);
            } else {
                game.step(dt, &input);
            }
            if game.events.iter().any(|e| e.kind == "round") {
                self.controls = Controls::default();
                self.hud = Hud::default();
                self.scene.start(game);
                self.sound.mode("play");
            }
            if game.result_left > 0. {
                self.controls.map = false;
                self.controls.cancel();
            } else if spectating || game.player.down > 0. {
                self.controls.spectate();
            } else if game.mission.cart.countdown > 0. {
                self.controls.cancel();
            }
            if let Some(action) = self.controls.preview() {
                preview = Some(Forecast::new(game, action, &input));
            }
            events = std::mem::take(&mut game.events);
            self.sound.tick(game, &events, dt);
            self.hud.update(game, &events);
            if game.over.is_some() {
                // Persist at the decisive frame, even if the window is
                // closed during the announcement. Never award twice.
                let show_summary = game.result_left <= 0.;
                if !was_over {
                    // A two-plant run has its own respawns and wave budget.
                    // It earns XP without competing for solo records.
                    self.menu.summary = if self.menu.online || game.garden_bot() {
                        self.profile.record_lan(game)
                    } else {
                        self.profile.record(game)
                    };
                    self.modified();
                    self.save();
                }
                if show_summary {
                    self.go(Page::Results);
                } else if self.menu.online && !playing {
                    self.go(Page::Play);
                }
            } else if game.choices.is_some()
                && !matches!(self.menu.page, Page::Perks | Page::Confirm)
            {
                self.go(Page::Perks);
            } else if self.menu.online && game.choices.is_none() && self.menu.page == Page::Perks {
                self.go(Page::Play);
            }
        }
        Ok((events, preview, scene_dt))
    }
    // A minimized host still needs to tick the authoritative match and pump
    // the connection. Avoid rendering or touching the window in that case.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn background(&mut self, dt: f32) {
        if self.network.connected() {
            if let Err(e) = self.advance(dt.clamp(0.0001, 0.08)) {
                self.lan_error(e);
            }
        }
    }
    pub fn frame(&mut self, w: i32, h: i32, dt: f32) {
        self.frame_at(w, h, dt, Instant::now());
    }
    pub(crate) fn frame_at(&mut self, w: i32, h: i32, dt: f32, now: Instant) {
        self.elapsed += dt;
        self.frames += 1;
        if self.elapsed > 0.5 {
            self.fps = self.frames as f32 / self.elapsed;
            self.elapsed = 0.;
            self.frames = 0;
        }
        // Let the result clock stay in sync with the audio at low frame rates.
        let max_dt = if self.announcing() { 0.25 } else { 0.08 };
        let dt = dt.clamp(0.0001, max_dt);
        if self.dirty {
            self.save_timer -= dt;
            if self.save_timer <= 0. && self.sliding.is_none() {
                self.save();
            }
        }
        self.menu.update(dt, &self.profile.settings);
        if let Some(id) = self.menu.advance_book_demo(now) {
            self.sound.preview_weapon(id);
        }
        self.scene.exposure = (self.profile.settings.brightness as f32 / 100.).powi(2);
        // A paused game is still drawn behind the menu, including live LAN
        // matches. Keep its scale without sampling the pause as gameplay.
        let sample_dt = if self.playing() { dt } else { 0. };
        self.scene.resize(
            w,
            h,
            self.profile.settings.quality,
            sample_dt,
            self.game.is_some(),
        );
        self.paint.language = self.profile.settings.language;
        self.paint.begin(w, h);
        let (events, preview, scene_dt) = match self.advance(dt) {
            Ok(frame) => frame,
            Err(error) => {
                self.lan_error(error);
                (Vec::new(), None, dt)
            }
        };
        let s = &self.profile.settings;
        let playing = self.playing();
        if let Some(g) = &self.game {
            self.scene.game(
                g,
                if playing { scene_dt } else { 0. },
                &events,
                s,
                !playing,
                preview.as_ref(),
            );
            if playing {
                self.hud.draw(
                    &mut self.paint,
                    g,
                    &self.scene,
                    s,
                    self.controls.map && preview.is_none(),
                );
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(label) = self.network.waiting(g) {
                    let width = self.paint.width(label, 21., false) + 80.;
                    let y = if g.teams { 216. } else { 142. };
                    self.paint
                        .block(r(640. - width * 0.5, y - 21., width, 42.), DEEP.a(0.9));
                    self.paint.mid(label, 640., y, 21., WHITE);
                } else if self.network.countdown() > 0 {
                    crate::hud::countdown(&mut self.paint, self.network.countdown());
                }
                if let Some(f) = preview {
                    f.draw(&mut self.paint, g, s, &self.scene);
                }
            }
        } else {
            self.scene.menu(
                &self.menu.backdrop(&self.profile),
                self.menu.time,
                self.paint.frame,
                self.menu.mouse,
                s.reduced,
            );
        }
        self.menu
            .render(&mut self.paint, &self.profile, self.game.as_ref());
        if s.show_fps {
            let v = self.paint.frame;
            self.paint
                .block(r(v.end() - 93., v.y, 93., 19.), DEEP.a(0.75));
            self.paint.mid(
                &format!("{:0.0} FPS", self.fps),
                v.end() - 46.,
                v.y + 9.,
                14.,
                WHITE,
            );
        }
        self.paint.finish();
        #[cfg(not(target_arch = "wasm32"))]
        if playing && self.menu.online {
            self.network.scene_drawn();
        }
    }
}
