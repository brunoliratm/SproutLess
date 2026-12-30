use super::*;
use crate::controls::Scancode as Key;
use broto_sim::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LanView {
    Create,
    Join,
    Connecting,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Hosting,
    Pick,
    Waiting,
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LanAct {
    Join,
    Pick(usize),
    Ally(bool),
    Slot(usize, usize),
    InviteMenu(bool),
    EditBot,
    Bot(Option<usize>),
    Invite(bool),
    Address,
    Code,
    Connect,
    Ready,
    Start,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanCmd {
    None,
    Host,
    Connect,
    Ready,
    Start,
    Disconnect,
}

pub struct Lobby {
    pub view: LanView,
    pub config: Config,
    pub friend: Option<Config>,
    /// Shared by the room. Empty entries are guests still choosing a character.
    pub guests: Vec<Option<Config>>,
    /// One (host-relative side, seat) per connected guest, including pending picks.
    pub seats: Vec<(usize, usize)>,
    pub(super) invited_seat: Option<(usize, usize)>,
    pub guest_index: Option<usize>,
    /// Host-relative free slots. Empty strings let the squad draft fill gaps.
    pub bots: [Vec<String>; 2],
    pub garden_bot: Option<String>,
    local_bots: Option<[Vec<String>; 2]>,
    pub invitation_ally: bool,
    pub invite_open: bool,
    pub invite_choice: Option<(usize, usize)>,
    pub address: String,
    pub code: String,
    pub(super) editing: Option<(usize, usize)>,
    field: Option<LanAct>,
}

impl Default for Lobby {
    fn default() -> Self {
        Self::new(&Config::default())
    }
}

impl Lobby {
    pub fn new(config: &Config) -> Self {
        let config = crate::profile::match_config(config);
        Self {
            view: LanView::Create,
            config,
            friend: None,
            guests: Vec::new(),
            guest_index: None,
            invited_seat: None,
            local_bots: None,
            seats: Vec::new(),
            bots: Default::default(),
            garden_bot: None,
            invitation_ally: true,
            invite_open: false,
            invite_choice: None,
            address: String::new(),
            code: String::new(),
            editing: None,
            field: Some(LanAct::Address),
        }
    }

    pub fn reset(&mut self, config: &Config) {
        let bots = self
            .local_bots
            .take()
            .unwrap_or_else(|| std::mem::take(&mut self.bots));
        let garden_bot = self.garden_bot.take();
        *self = Self::new(config);
        self.garden_bot = garden_bot;
        self.bots = bots;
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn apply_roster(&mut self, bots: [Vec<String>; 2]) {
        if self.local_bots.is_none() {
            self.local_bots = Some(std::mem::take(&mut self.bots));
        }
        self.bots = bots;
    }
    pub fn act(&mut self, action: LanAct) -> LanCmd {
        match (self.view, action) {
            (LanView::Create, LanAct::Join) => {
                self.view = LanView::Join;
                self.field = Some(LanAct::Address);
            }
            (_, LanAct::InviteMenu(ally)) if self.can_invite() => {
                let side = usize::from(!ally && mode(&self.config).teams);
                self.invite_choice = Some(if self.config.mode == "defesa" {
                    (0, 0)
                } else {
                    self.invited_seat
                        .filter(|&(s, i)| s == side && self.free(s, i))
                        .unwrap_or_else(|| (side, self.next_seat(side)))
                });
            }
            (LanView::Create | LanView::Hosting | LanView::Ready, LanAct::Slot(side, i))
                if self.editable(side, i) =>
            {
                if self.can_invite() || self.bot(side, i).is_some() {
                    self.invite_choice = Some((side, i));
                } else {
                    self.editing = Some((side, i));
                }
            }
            (_, LanAct::EditBot) if self.invite_choice.is_some() => {
                self.editing = self.invite_choice.take();
            }
            (LanView::Create | LanView::Hosting | LanView::Ready, LanAct::Bot(choice)) => {
                let seat = match choice {
                    None => self.invite_choice.take().or_else(|| self.editing.take()),
                    Some(_) => self.editing.take(),
                };
                if let Some((side, i)) = seat {
                    self.set_bot(side, i, choice);
                }
            }
            (LanView::Create | LanView::Hosting | LanView::Ready, LanAct::Invite(ally))
                if self.can_invite() =>
            {
                self.invitation_ally = ally || self.config.mode == "defesa";
                if let Some(seat) = self.invite_choice.take().or_else(|| self.editing.take()) {
                    self.invited_seat = Some(seat);
                }
                self.invite_open = true;
                if self.view == LanView::Create {
                    return LanCmd::Host;
                }
            }
            (LanView::Join, LanAct::Address | LanAct::Code) => self.field = Some(action),
            (LanView::Join, LanAct::Connect) => return LanCmd::Connect,
            (LanView::Pick, LanAct::Ally(ally)) if mode(&self.config).teams => {
                if let Some(host) = &self.friend {
                    let zombie = undead(host) == ally;
                    self.config.side = if zombie { "zombie" } else { "plant" }.into();
                }
            }
            (LanView::Pick, LanAct::Pick(i)) => self.pick(i),
            (LanView::Pick, LanAct::Ready) => {
                if !mode(&self.config).teams {
                    self.config.side = "plant".into();
                }
                return LanCmd::Ready;
            }
            (LanView::Ready, LanAct::Start) if self.friend.is_some() => return LanCmd::Start,
            _ => {}
        }
        LanCmd::None
    }

    fn set_bot(&mut self, side: usize, i: usize, choice: Option<usize>) {
        if !self.editable(side, i) {
            return;
        }
        let id = match choice {
            Some(n) => match self.bot_roster(side).get(n) {
                Some(hero) => Some(hero.id.clone()),
                None => return,
            },
            None => None,
        };
        if self.config.mode == "defesa" {
            self.garden_bot = id;
        } else {
            let entries = &mut self.bots[side];
            if entries.len() <= i {
                entries.resize(i + 1, String::new());
            }
            entries[i] = id.unwrap_or_default();
        }
    }

    fn pick(&mut self, i: usize) {
        if undead(&self.config) {
            if let Some(hero) = data().fighters.get(i) {
                self.config.fighter = hero.id.clone();
            }
        } else if let Some(hero) = data().plants.get(i) {
            self.config.plant = hero.id.clone();
        }
    }

    pub fn has_invitation(&self) -> bool {
        self.invite_open || self.invite_choice.is_some()
    }

    pub fn is_editing(&self) -> bool {
        self.editing.is_some()
    }
    pub fn back(&mut self) -> LanCmd {
        if self.invite_open {
            self.invite_open = false;
            LanCmd::None
        } else if self.invite_choice.take().is_some() || self.editing.take().is_some() {
            LanCmd::None
        } else {
            LanCmd::Disconnect
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn type_text(&mut self, text: &str) {
        if self.view != LanView::Join {
            return;
        }
        match self.field {
            Some(LanAct::Address) => {
                for c in text
                    .chars()
                    .filter(|c| c.is_ascii_digit() || matches!(*c, '.' | ':'))
                {
                    if self.address.len() < 21 {
                        self.address.push(c);
                    }
                }
            }
            Some(LanAct::Code) => {
                for c in text.chars().filter(char::is_ascii_digit) {
                    if self.code.len() < 6 {
                        self.code.push(c);
                    }
                }
            }
            _ => {}
        }
    }

    pub fn edit_key(&mut self, k: Key) -> bool {
        if self.view != LanView::Join {
            return false;
        }
        if k == Key::Tab || matches!(k, Key::Return | Key::KpEnter) && self.field.is_some() {
            self.field = match self.field {
                Some(LanAct::Address) => Some(LanAct::Code),
                Some(LanAct::Code) => None,
                _ => Some(LanAct::Address),
            };
            return true;
        }
        let field = match self.field {
            Some(LanAct::Address) => &mut self.address,
            Some(LanAct::Code) => &mut self.code,
            _ => return false,
        };
        match k {
            Key::Backspace => {
                field.pop();
                true
            }
            Key::Delete => {
                field.clear();
                true
            }
            _ => false,
        }
    }
}

impl Menu {
    /// Refresh the controls when the network state changes.
    pub fn lan_focus(&mut self) {
        if self.mode_preview.is_some() {
            // A guest joining mid-read must not focus Start behind the drawer.
            return;
        }
        if !self.lan.is_editing() {
            self.hovered_bot = None;
        }
        self.hits.clear();
        self.active.clear();
        self.keyboard = true;
        if let Some((side, i)) = self.lan.invite_choice {
            self.focus = Some(Act::Lan(if self.lan.bot(side, i).is_some() {
                LanAct::EditBot
            } else {
                LanAct::Invite(side == 0)
            }));
            return;
        }
        self.focus = Some(match self.lan.view {
            _ if self.lan.invite_open => Act::Back,
            _ if self.lan.editing.is_some() => {
                let (side, i) = self.lan.editing.unwrap();
                let selected = self.lan.bot(side, i).and_then(|bot| {
                    self.lan.bot_roster(side).iter().position(|h| h.id == bot.id)
                });
                Act::Lan(LanAct::Bot(Some(selected.unwrap_or(0))))
            }
            _ if self.room_setup_enabled() => Act::Start,
            LanView::Join => {
                self.lan.field = Some(LanAct::Address);
                Act::Lan(LanAct::Address)
            }
            LanView::Pick => Act::Lan(LanAct::Ready),
            LanView::Ready => Act::Lan(LanAct::Start),
            _ => Act::Back,
        });
    }

    pub(super) fn lan_sync_field(&mut self) {
        if self.page == Page::Lan && self.lan.view == LanView::Join {
            self.lan.field = match self.focus {
                Some(Act::Lan(LanAct::Address)) => Some(LanAct::Address),
                Some(Act::Lan(LanAct::Code)) => Some(LanAct::Code),
                _ => None,
            };
        }
    }

    pub fn lan_edit_key(&mut self, k: Key) -> bool {
        if self.page == Page::Lan && self.lan.edit_key(k) {
            self.keyboard = true;
            self.focus = Some(Act::Lan(self.lan.field.unwrap_or(LanAct::Connect)));
            return true;
        }
        false
    }

    pub(super) fn setup_action(&self, action: Act) -> Act {
        match action {
            Act::Pick(i) if self.lan.editing.is_some() => Act::Lan(LanAct::Bot(Some(i))),
            Act::Pick(i) if self.page == Page::Lan && self.lan.view == LanView::Pick => {
                Act::Lan(LanAct::Pick(i))
            }
            _ => action,
        }
    }

    pub fn room_setup_enabled(&self) -> bool {
        self.page == Page::Setup
            || self.page == Page::Lan
                && self.lan.view == LanView::Hosting
                && self.lan.guests.is_empty()
    }

    pub(super) fn lan_screen(&mut self, p: &mut Paint, profile: &Profile) {
        match self.lan.view {
            _ if self.lan.editing.is_some() => self.bot_picker(p, &profile.settings),
            _ if self.room_setup_enabled() => self.setup(p, profile),
            LanView::Join | LanView::Connecting => self.lan_join(p),
            LanView::Pick => self.lan_pick(p, profile),
            _ => self.room_wait(p),
        }
    }

    fn lan_join(&mut self, p: &mut Paint) {
        self.room_drawer(p, 574., false);
        self.back(p);
        p.icon("monitor", 61., 130., 27., LIME);
        p.title("Rede local", 87., 130., 20., LIME);
        let connecting = self.lan.view == LanView::Connecting;
        p.title(
            if connecting {
                "Conectando…"
            } else {
                "Entrar na sala"
            },
            46.,
            173.,
            38.,
            CREAM,
        );
        p.para(
            "Peça o endereço e o código ao anfitrião.",
            r(47., 214., 511., 51.),
            19.,
            PALE,
        );
        let fields = [
            (
                "Endereço do anfitrião",
                "Ex. 192.168.0.12:39721",
                self.lan.address.clone(),
                LanAct::Address,
                "monitor",
            ),
            (
                "Código de 6 dígitos",
                "000000",
                self.lan.code.clone(),
                LanAct::Code,
                "key",
            ),
        ];
        for (i, (label, example, value, action, icon)) in fields.into_iter().enumerate() {
            let y = 289. + 108. * i as f32;
            let d = r(47., y + 20., 511., 58.);
            p.body(label, d.x, y, 20., CREAM);
            let t = if connecting {
                0.
            } else {
                self.hit(d, Act::Lan(action))
            };
            let active = !connecting && self.lan.field == Some(action);
            let color = if active {
                GOLD
            } else if t > 0.24 || self.focus == Some(Act::Lan(action)) {
                LIME
            } else {
                PALE.a(0.27)
            };
            p.slant(d, 4., color);
            p.slant(d.grow(-3.), 4., INK);
            p.icon(icon, d.x + 29., d.cy(), 27., color);
            let empty = value.is_empty();
            p.title(
                if empty { example } else { &value },
                d.x + 56.,
                d.cy(),
                28.,
                if empty { PALE.a(0.53) } else { CREAM },
            );
            if active && (self.reduced || self.time % 0.9 < 0.5) {
                let x = d.x + 56. + p.width(&value, 28., true) + 2.;
                p.block(r(x, d.cy() - 17., 2., 34.), GOLD);
            }
        }
        if connecting {
            p.icon("clock", 61., 554., 26., LIME);
            p.title("Aguarde a resposta", 88., 554., 25., CREAM);
        } else {
            self.button(
                p,
                r(45., 546., 299., 65.),
                "CONECTAR",
                Act::Lan(LanAct::Connect),
                "next",
                GOLD,
            );
            p.para(
                "Tab ou Enter alterna os campos. A porta é opcional.",
                r(47., 650., 520., 54.),
                17.,
                PALE,
            );
        }
    }

    pub(super) fn invitation_side(
        &mut self,
        p: &mut Paint,
        x: f32,
        y: f32,
        ally: bool,
        action: fn(bool) -> LanAct,
    ) {
        for (i, (label, icon, accent)) in [("Aliado", "shield", SKY), ("Rival", "duel", RED)]
            .into_iter()
            .enumerate()
        {
            let friendly = i == 0;
            let d = r(x + 190. * i as f32, y, 181., 45.);
            let t = self.hit(d, Act::Lan(action(friendly)));
            let picked = ally == friendly;
            let fg = if picked {
                INK
            } else if t > 0.24 {
                accent
            } else {
                CREAM
            };
            p.slant(d, 4., if picked { accent } else { DEEP.a(0.62) });
            p.icon(icon, d.x + 31., d.cy(), 25., fg);
            p.title(label, d.x + 57., d.cy(), 24., fg);
        }
    }

    fn lan_pick(&mut self, p: &mut Paint, profile: &Profile) {
        let config = self.lan.config.clone();
        let selected = hero(&config);
        self.room_drawer(p, 509., true);
        self.back(p);
        // Keep the host visible beside Back. The right drawer belongs to
        // the guest's Abilities and Skins tabs.
        if let Some(host) = &self.lan.friend {
            let h = hero(host);
            p.slant(r(190., 16., 282., 63.), 5., DEEP.a(0.70));
            p.sprite(host.skin.portrait(&h.id), r(200., 18., 59., 59.), WHITE);
            p.body("Anfitrião", 271., 34., 16., PALE);
            p.fit_title(&h.name, 270., 58., 23., 183., CREAM);
        } else {
            p.fit_title("Escolha seu personagem", 181., 44., 24., 338., CREAM);
        }
        let ally = self
            .lan
            .friend
            .as_ref()
            .is_none_or(|host| host.side == config.side);
        if mode(&config).teams {
            self.invitation_side(p, 43., 111., ally, LanAct::Ally);
        } else {
            p.icon("sprout", 58., 133., 29., LIME);
            p.title("Aliados · Plantas", 81., 133., 28., LIME);
        }
        let entries = if undead(&config) {
            &data().fighters
        } else {
            &data().plants
        };
        self.roster(
            p,
            Some(profile),
            entries.iter().map(|h| (h.id.as_str(), h.name.as_str())),
            &selected.id,
            165.,
            80.,
        );
        if mode(&config).teams {
            let (label, color) = if undead(&config) {
                ("Zumbis", VIOLET)
            } else {
                ("Plantas", LIME)
            };
            p.slant(r(425., 112., 90., 44.), 4., color);
            p.center(label, 470., 134., 21., INK);
        }
        self.room_hero(p, selected, &profile.settings, Some(config.skin));
        p.body("Partida escolhida pelo anfitrião", 45., 637., 17., PALE);
        p.fit_title(
            &format!(
                "{} · {} · {}",
                mode(&config).short,
                world(&config).name,
                if mode(&config).teams {
                    "4 × 4"
                } else {
                    &data().difficulties[config.difficulty].name
                }
            ),
            45.,
            669.,
            26.,
            464.,
            CREAM,
        );
        self.button(
            p,
            r(943., 631., 304., 67.),
            "ESTOU PRONTO",
            Act::Lan(LanAct::Ready),
            "check",
            GOLD,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_and_lan_share_the_mode_limits_without_overwriting_wave_difficulty() {
        for rule in &data().modes {
            let mut pref = Config {
                mode: rule.id.clone(),
                difficulty: 0,
                side: "zombie".into(),
                ..Config::default()
            };
            let mut room = Lobby::new(&pref);
            let limit = if rule.teams {
                4
            } else if rule.id == "defesa" {
                2
            } else {
                1
            };
            assert_eq!(room.config.player_limit(), limit);
            assert_eq!(room.config.difficulty, if rule.teams { 2 } else { 0 });
            assert_eq!(room.can_invite(), limit > 1);
            let mut count = 0;
            for map in &data().maps {
                pref.map.clone_from(&map.id);
                room.sync(&pref);
                let available = crate::profile::map_available(&pref, map) && limit > 1;
                assert_eq!(room.config.valid_for_lan(), available);
                count += usize::from(available);
            }
            if rule.id == "defesa" {
                assert_eq!(count, 6);
            }
            pref.mode = "infinito".into();
            room.sync(&pref);
            assert_eq!(room.config.difficulty, 0);
            assert_eq!(room.act(LanAct::Invite(true)), LanCmd::None);
            assert!(!room.can_invite());
        }
    }

    #[test]
    fn a_draft_survives_switching_teams_and_canceling_an_invitation() {
        let mut c = Config {
            mode: "equipes".into(),
            side: "plant".into(),
            ..Config::default()
        };
        let mut room = Lobby::new(&c);
        for (side, slot, hero) in [(0, 1, 3), (1, 3, 2)] {
            room.act(LanAct::Slot(side, slot));
            room.act(LanAct::EditBot);
            room.act(LanAct::Bot(Some(hero)));
        }
        let draft = room.bots.clone();
        assert_eq!(draft[1][3], data().fighters[2].id);
        assert_eq!(draft[0][1], data().plants[3].id);
        c.side = "zombie".into();
        room.sync(&c);
        assert_eq!(room.active_bots()[0].len(), 3);
        assert_eq!(room.bots_for_wire()[0].len(), 3);
        c.side = "plant".into();
        room.sync(&c);
        assert_eq!(room.active_bots(), draft);
        for invalid in [LanAct::Slot(2, 0), LanAct::Slot(0, 3), LanAct::Slot(1, 4)] {
            room.act(invalid);
            assert!(!room.is_editing());
        }
        room.act(LanAct::Slot(0, 1));
        assert_eq!(room.act(LanAct::Invite(true)), LanCmd::Host);
        room.reset(&c);
        assert_eq!(room.active_bots(), draft);
        room.apply_roster(Default::default());
        room.reset(&c);
        assert_eq!(room.active_bots(), draft);
    }

    #[test]
    fn removing_one_bot_reopens_only_its_seat_on_both_teams() {
        let c = Config { mode: "escolta".into(), ..Config::default() };
        let mut room = Lobby::new(&c);
        for side in 0..2 {
            for i in 0..3 {
                room.act(LanAct::Slot(side, i));
                room.act(LanAct::EditBot);
                room.act(LanAct::Bot(Some(i)));
            }
        }
        let mut expected = room.active_bots();
        for side in 0..2 {
            room.act(LanAct::Slot(side, 1));
            assert_eq!(room.invite_choice, Some((side, 1)));
            room.act(LanAct::Bot(None));
            expected[side][1].clear();
            assert_eq!(room.active_bots(), expected);
            assert_eq!(room.bots_for_wire(), expected);
            assert!(!room.is_editing() && room.bot(side, 1).is_none());
            room.act(LanAct::Slot(side, 1));
            assert_eq!(room.invite_choice, Some((side, 1)));
            assert_eq!(room.back(), LanCmd::None);
        }
    }

    #[test]
    fn invite_closes_and_reopens_without_losing_the_host_or_starting_a_match() {
        let mut menu = Menu::default();
        menu.lan = Lobby::new(&Config {
            mode: "equipes".into(),
            ..Config::default()
        });
        let room = &mut menu.lan;
        assert_eq!(room.act(LanAct::InviteMenu(false)), LanCmd::None);
        assert_eq!(room.invite_choice, Some((1, 0)));
        assert!(!room.invite_open);
        assert_eq!(room.back(), LanCmd::None);
        room.act(LanAct::Slot(1, 2));
        assert_eq!(room.act(LanAct::Invite(false)), LanCmd::Host);
        room.view = LanView::Hosting;
        room.address = "192.168.1.10:31788".into();
        room.code = "012345".into();
        assert!(room.invite_open);
        assert_eq!(room.act(LanAct::Invite(true)), LanCmd::None);
        assert_eq!(room.act(LanAct::Invite(false)), LanCmd::None);
        assert_eq!(room.back(), LanCmd::None);
        assert_eq!(room.invited_seat, Some((1, 2)));
        assert!(!room.invite_open);
        room.act(LanAct::InviteMenu(false));
        assert_eq!(room.act(LanAct::Invite(false)), LanCmd::None);
        room.place_guest(0, false);
        room.guests.push(Some(room.config.clone()));
        room.view = LanView::Ready;
        menu.open(Page::Lan);
        assert_eq!(menu.focus, Some(Act::Back));
        assert!(menu.lan.invite_open);
        assert_eq!(menu.lan.back(), LanCmd::None);
        assert_eq!(menu.lan.seats, [(1, 2)]);
        assert_eq!(menu.lan.guests.len(), 1);
        assert_eq!(menu.lan.address, "192.168.1.10:31788");
        assert_eq!(menu.lan.code, "012345");
        menu.lan_focus();
        assert_eq!(menu.focus, Some(Act::Lan(LanAct::Start)));
        assert_eq!(menu.lan.back(), LanCmd::Disconnect);
    }

    #[test]
    fn guardians_bot_uses_its_own_slot_without_hosting() {
        let mut c = Config {
            mode: "defesa".into(),
            ..Config::default()
        };
        let mut room = Lobby::new(&c);
        room.act(LanAct::Slot(0, 0));
        assert_eq!(room.invite_choice, Some((0, 0)));
        assert_eq!(room.act(LanAct::EditBot), LanCmd::None);
        assert!(room.is_editing());
        assert_eq!(room.act(LanAct::Bot(Some(1))), LanCmd::None);
        assert_eq!(room.view, LanView::Create);
        assert_eq!(room.garden_bot.as_ref(), Some(&data().plants[1].id));
        assert!(room.bots[0].is_empty());
        c.mode = "equipes".into();
        room.sync(&c);
        room.act(LanAct::Slot(0, 0));
        room.act(LanAct::EditBot);
        room.act(LanAct::Bot(Some(2)));
        c.mode = "defesa".into();
        room.reset(&c);
        assert_eq!(room.garden_bot.as_ref(), Some(&data().plants[1].id));
        room.act(LanAct::Slot(0, 0));
        assert_eq!(room.invite_choice, Some((0, 0)));
        room.act(LanAct::Bot(None));
        assert!(room.garden_bot.is_none());
        assert_eq!(room.bots[0][0], data().plants[2].id);
    }

    #[test]
    fn invited_player_changes_only_team_and_character() {
        let host = Config {
            mode: "equipes".into(),
            side: "zombie".into(),
            difficulty: 2,
            ..Config::default()
        };
        let mut lobby = Lobby::new(&host);
        lobby.friend = Some(host.clone());
        lobby.view = LanView::Pick;
        lobby.act(LanAct::Ally(false));
        assert_eq!(lobby.config.side, "plant");
        lobby.act(LanAct::Pick(1));
        assert_eq!(lobby.act(LanAct::Invite(true)), LanCmd::None);
        assert_eq!(lobby.config.plant, data().plants[1].id);
        assert_eq!(lobby.config.map, host.map);
        assert_eq!(lobby.config.mode, host.mode);
        assert_eq!(lobby.config.difficulty, host.difficulty);
        lobby.act(LanAct::Ally(true));
        assert_eq!(lobby.config.side, "zombie");
        assert_eq!(lobby.act(LanAct::Ready), LanCmd::Ready);
    }

    #[test]
    fn join_fields_accept_ipv4_port_and_six_digits() {
        let mut lobby = Lobby::default();
        lobby.act(LanAct::Join);
        lobby.type_text("192.168.0.12:39721xyz");
        assert_eq!(lobby.address, "192.168.0.12:39721");
        assert!(lobby.edit_key(Key::Tab));
        lobby.type_text("001234567");
        assert_eq!(lobby.code, "001234");
        lobby.edit_key(Key::Backspace);
        lobby.type_text("9");
        assert_eq!(lobby.code, "001239");
        assert_eq!(lobby.act(LanAct::Connect), LanCmd::Connect);
    }
}
