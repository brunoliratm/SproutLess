use super::*;
use crate::controls::Scancode as Key;
use broto_sim::Config;

pub(super) const MODES: [&str; 4] = ["defesa", "equipes", "dominio", "escolta"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LanView {
    Main,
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
    Create,
    Join,
    Tab(Tab),
    Pick(usize),
    Side(bool),
    Ally(bool),
    Difficulty(usize),
    Address,
    Code,
    Host,
    Connect,
    Ready,
    Start,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanCmd {
    None,
    Home,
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
    pub address: String,
    pub code: String,
    pub(super) tab: Tab,
    field: Option<LanAct>,
}

impl Default for Lobby {
    fn default() -> Self {
        Self::new(&Config::default())
    }
}

impl Lobby {
    pub fn new(config: &Config) -> Self {
        let mut config = config.clone();
        if !MODES.contains(&config.mode.as_str()) {
            config.mode = "defesa".into();
        }
        config.map = world(&config).id.clone();
        if !mode(&config).teams || config.side != "zombie" {
            config.side = "plant".into();
        }
        Self {
            view: LanView::Main,
            config,
            friend: None,
            address: String::new(),
            code: String::new(),
            tab: Tab::Mode,
            field: Some(LanAct::Address),
        }
    }

    pub fn act(&mut self, action: LanAct) -> LanCmd {
        match (self.view, action) {
            (LanView::Main, LanAct::Create) => {
                self.view = LanView::Create;
                self.tab = Tab::Mode;
            }
            (LanView::Main, LanAct::Join) => {
                self.view = LanView::Join;
                self.field = Some(LanAct::Address);
            }
            (LanView::Create, LanAct::Tab(tab)) => self.tab = tab,
            (LanView::Create, LanAct::Pick(i)) => match self.tab {
                Tab::Mode => {
                    if let Some(id) = MODES.get(i) {
                        self.config.mode = (*id).into();
                        self.config.map = world(&self.config).id.clone();
                        if *id == "defesa" {
                            self.config.side = "plant".into();
                        }
                    }
                }
                Tab::Character => self.pick(i),
                Tab::Arena => {
                    if let Some(map) = data()
                        .maps
                        .get(i)
                        .filter(|m| crate::profile::map_available(&self.config, m))
                    {
                        self.config.map = map.id.clone();
                    }
                }
            },
            (LanView::Create, LanAct::Side(zombie)) if mode(&self.config).teams => {
                self.config.side = if zombie { "zombie" } else { "plant" }.into();
            }
            (LanView::Create, LanAct::Difficulty(i)) if i < data().difficulties.len() => {
                self.config.difficulty = i;
            }
            (LanView::Create, LanAct::Host) => return LanCmd::Host,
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

    fn pick(&mut self, i: usize) {
        if undead(&self.config) {
            if let Some(hero) = data().fighters.get(i) {
                self.config.fighter = hero.id.clone();
            }
        } else if let Some(hero) = data().plants.get(i) {
            self.config.plant = hero.id.clone();
        }
    }

    pub fn back(&mut self) -> LanCmd {
        match self.view {
            LanView::Main => LanCmd::Home,
            LanView::Create | LanView::Join => {
                self.view = LanView::Main;
                LanCmd::None
            }
            _ => LanCmd::Disconnect,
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
        self.hits.clear();
        self.active.clear();
        self.keyboard = true;
        self.focus = Some(match self.lan.view {
            LanView::Main => Act::Lan(LanAct::Create),
            LanView::Create => Act::Lan(LanAct::Host),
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
        if self.page != Page::Lan {
            return action;
        }
        Act::Lan(match action {
            Act::Tab(tab) => LanAct::Tab(tab),
            Act::Pick(i) => LanAct::Pick(i),
            Act::Side(zombie) => LanAct::Side(zombie),
            Act::Difficulty(i) => LanAct::Difficulty(i),
            _ => return action,
        })
    }

    fn lan_header(&mut self, p: &mut Paint, label: &str) {
        p.block(
            r(p.frame.x, p.frame.y, p.frame.w, 91. - p.frame.y),
            DEEP.a(0.96),
        );
        self.back(p);
        p.icon("monitor", 205., 44., 34., LIME);
        p.title(label, 236., 45., 37., CREAM);
        p.right("REDE LOCAL  /  2 JOGADORES", 1233., 44., 20., LIME);
        p.block(r(p.frame.x, 90., p.frame.w, 2.), CREAM.a(0.16));
    }

    pub(super) fn lan_screen(&mut self, p: &mut Paint, profile: &Profile) {
        match self.lan.view {
            LanView::Create => self.setup(p, profile),
            LanView::Main => self.lan_main(p),
            LanView::Join | LanView::Connecting => self.lan_join(p),
            LanView::Pick => self.lan_pick(p),
            _ => self.lan_wait(p),
        }
    }

    fn lan_card(index: usize) -> Rect {
        r(144. + index as f32 * 509., 270., 482., 355.)
    }

    pub(super) fn lan_backdrop(&self, plan: &mut Backdrop<'static>) {
        plan.blur = 7.;
        plan.tint = 0.88;
        for (i, (id, action, yaw)) in [
            ("abacaxi", LanAct::Create, 0.32),
            ("marujo", LanAct::Join, -0.39),
        ]
        .into_iter()
        .enumerate()
        {
            let d = Self::lan_card(i);
            let focus = if self.reduced {
                0.
            } else {
                self.active.get(&Act::Lan(action)).copied().unwrap_or(0.)
            };
            let mut figure = Figure::at(
                id,
                d.cx(),
                d.y + 108. - focus * 4.,
                220.,
                175. + focus * 8.,
                yaw * (1. - focus * 0.55),
            );
            figure.state.phase = i as f32 * 2.4;
            plan.figures.push(figure);
        }
    }

    fn lan_main(&mut self, p: &mut Paint) {
        let frame = p.frame;
        p.gradient(
            r(frame.x, frame.y, frame.w, 270. - frame.y),
            DEEP.a(0.96),
            DEEP.a(0.),
            true,
        );
        self.lan_header(p, "Jogar em rede");
        p.center("Uma partida, dois jogadores", 640., 162., 42., CREAM);
        p.mid(
            "Conecte dois computadores na mesma rede Wi-Fi ou cabeada.",
            640.,
            211.,
            21.,
            PALE,
        );
        for (i, (name, text, action, accent, icon)) in [
            (
                "CRIAR SALA",
                "Escolha o modo, o mapa e seu personagem. Depois, convide um amigo.",
                LanAct::Create,
                LIME,
                "crown",
            ),
            (
                "ENTRAR NA SALA",
                "Use o endereço e o código de uma sala criada por seu amigo.",
                LanAct::Join,
                SKY,
                "key",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let d = Self::lan_card(i);
            let hover = self.hit(d, Act::Lan(action));
            let selected = self.focus == Some(Act::Lan(action));
            let border = if selected || hover > 0.24 {
                GOLD
            } else {
                accent.a(0.46)
            };
            // Keep the upper panel open for the 3D character in the backdrop.
            let top = d.y + 207.;
            p.slant(r(d.x - 4.5, top, d.w, d.bottom() - top), 3.5, INK);
            p.gradient(
                r(d.x + 6., d.y, d.w - 9., 207.),
                accent.a(0.09),
                accent.a(0.),
                true,
            );
            let corners = [
                Vec2::new(d.x + 8., d.y),
                Vec2::new(d.end() + 8., d.y),
                Vec2::new(d.end() - 8., d.bottom()),
                Vec2::new(d.x - 8., d.bottom()),
            ];
            for j in 0..4 {
                p.line(corners[j], corners[(j + 1) % 4], 3., border);
            }
            p.icon(icon, d.x + 41., d.y + 36., 29., accent);
            p.para(text, r(d.x + 50., d.y + 223., d.w - 100., 57.), 20., CREAM);
            p.sprite(
                "ribbon",
                r(d.x + 19., d.bottom() - 64., d.w - 38., 55.),
                if selected { GOLD } else { accent },
            );
            p.center(name, d.cx(), d.bottom() - 37., 28., INK);
        }
    }

    fn lan_join(&mut self, p: &mut Paint) {
        p.block(p.frame, DEEP.a(0.78));
        self.lan_header(p, "Entrar na sala");
        let connecting = self.lan.view == LanView::Connecting;
        p.slant(r(319., 132., 642., 470.), 12., DEEP.a(0.97));
        p.title(
            if connecting {
                "Conectando…"
            } else {
                "Dados da sala"
            },
            362.,
            183.,
            38.,
            CREAM,
        );
        p.para(
            "Peça os dados que aparecem na tela de quem criou a sala.",
            r(362., 221., 552., 48.),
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
            let d = r(360., y + 20., 560., 58.);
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
            p.icon("clock", 501., 553., 26., LIME);
            p.center("Aguarde a resposta", 640., 553., 25., CREAM);
        } else {
            self.button(
                p,
                r(492., 519., 296., 64.),
                "CONECTAR",
                Act::Lan(LanAct::Connect),
                "next",
                GOLD,
            );
            p.mid(
                "Tab ou Enter alterna os campos. A porta é opcional.",
                640.,
                633.,
                19.,
                PALE,
            );
        }
    }

    fn lan_pick(&mut self, p: &mut Paint) {
        let config = self.lan.config.clone();
        let selected = hero(&config);
        self.split(p, 565.);
        self.lan_header(p, "Escolha seu personagem");
        let ally = self
            .lan
            .friend
            .as_ref()
            .is_none_or(|host| host.side == config.side);
        if mode(&config).teams {
            for (i, (label, icon, accent)) in [("Aliado", "shield", SKY), ("Rival", "duel", RED)]
                .into_iter()
                .enumerate()
            {
                let friendly = i == 0;
                let d = r(43. + 190. * i as f32, 111., 181., 45.);
                let action = Act::Lan(LanAct::Ally(friendly));
                let t = self.hit(d, action);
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
        p.gradient(
            r(568., 306., p.frame.end() - 568., 311.),
            DEEP.a(0.),
            DEEP.a(0.97),
            true,
        );
        self.hero_text(p, selected, 601., 415., 614.);
        p.icon("heart", 618., 571., 25., RED);
        p.title(&format!("{} de vida", selected.hp), 642., 571., 22., CREAM);
        p.block(
            r(p.frame.x, 612., p.frame.w, p.frame.bottom() - 612.),
            DEEP.a(0.98),
        );
        p.block(r(p.frame.x, 612., p.frame.w, 2.), CREAM.a(0.16));
        p.body("Partida escolhida pelo anfitrião", 45., 637., 17., PALE);
        p.fit_title(
            &format!(
                "{} · {} · {}",
                mode(&config).short,
                world(&config).name,
                data().difficulties[config.difficulty].name
            ),
            45.,
            669.,
            26.,
            825.,
            CREAM,
        );
        if let Some(host) = &self.lan.friend {
            p.slant(r(1010., 109., 246., 94.), 5., DEEP.a(0.88));
            p.sprite(&hero(host).id, r(1019., 117., 76., 76.), WHITE);
            p.body("Anfitrião", 1102., 140., 17., PALE);
            p.fit_title(&hero(host).name, 1102., 170., 23., 145., CREAM);
        }
        self.button(
            p,
            r(943., 631., 304., 67.),
            "ESTOU PRONTO",
            Act::Lan(LanAct::Ready),
            "check",
            GOLD,
        );
    }

    fn lan_wait(&mut self, p: &mut Paint) {
        let config = self.lan.config.clone();
        let host_local = matches!(self.lan.view, LanView::Hosting | LanView::Ready);
        let ready = self.lan.view == LanView::Ready;
        let guest_wait = self.lan.view == LanView::Waiting;
        p.block(p.frame, DEEP.a(0.72));
        self.lan_header(
            p,
            if host_local {
                "Sua sala"
            } else {
                "Sala do amigo"
            },
        );
        let map = world(&config);
        let rule = mode(&config);
        let d = r(54., 124., 477., 202.);
        p.crop(&data().arena(map, rule).id, d, WHITE);
        p.gradient(r(d.x, d.y + 106., d.w, 96.), DEEP.a(0.), DEEP, true);
        p.icon(&rule.icon, d.x + 29., d.bottom() - 48., 29., GOLD);
        p.fit_title(
            &rule.name,
            d.x + 55.,
            d.bottom() - 48.,
            29.,
            d.w - 65.,
            CREAM,
        );
        p.body(
            &format!(
                "{}  ·  {}",
                map.name,
                data().difficulties[config.difficulty].name
            ),
            d.x + 55.,
            d.bottom() - 19.,
            19.,
            LIME,
        );
        p.slant(r(54., 349., 477., 212.), 6., DEEP.a(0.95));
        p.body("Endereço da sala", 78., 374., 19., PALE);
        p.fit_title(&self.lan.address, 78., 409., 35., 431., CREAM);
        p.block(r(78., 443., 429., 1.), PALE.a(0.24));
        p.body("Código de acesso", 78., 468., 19., PALE);
        p.title(&self.lan.code, 78., 513., 46., GOLD);
        let you = Some(&config);
        let other = self.lan.friend.as_ref();
        for (i, (player, label, accent)) in [
            (
                you,
                if host_local {
                    "Você · Anfitrião"
                } else {
                    "Você · Convidado"
                },
                SKY,
            ),
            (
                other,
                if host_local {
                    "Amigo · Convidado"
                } else {
                    "Amigo · Anfitrião"
                },
                LIME,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let card = r(573., 124. + i as f32 * 224., 650., 213.);
            p.slant(
                card,
                9.,
                accent.a(if player.is_some() { 0.63 } else { 0.23 }),
            );
            p.slant(card.grow(-3.), 8., DEEP.a(0.98));
            if let Some(player) = player {
                let h = hero(player);
                p.sprite(&h.id, r(card.x + 15., card.y + 8., 194., 194.), WHITE);
                p.title(label, card.x + 219., card.y + 39., 25., accent);
                p.fit_title(&h.name, card.x + 219., card.y + 92., 42., 398., CREAM);
                let faction = if undead(player) { "Zumbis" } else { "Plantas" };
                let relation = if i == 0 {
                    h.role.as_str()
                } else if player.side == config.side {
                    "Aliado"
                } else {
                    "Rival"
                };
                p.body(
                    &format!("{faction}  ·  {relation}"),
                    card.x + 219.,
                    card.y + 131.,
                    20.,
                    CREAM,
                );
                p.icon("check", card.x + 234., card.y + 169., 24., LIME);
                p.title("Pronto", card.x + 257., card.y + 169., 23., LIME);
            } else {
                p.disc(card.x + 110., card.cy(), 73., PALE.a(0.08));
                p.icon("person", card.x + 110., card.cy(), 63., PALE.a(0.42));
                p.title("Convidado", card.x + 219., card.y + 73., 35., PALE);
                p.body(
                    "Aguardando conexão e seleção…",
                    card.x + 219.,
                    card.y + 126.,
                    21.,
                    PALE,
                );
            }
        }
        p.block(
            r(p.frame.x, 597., p.frame.w, p.frame.bottom() - 597.),
            DEEP.a(0.98),
        );
        p.block(r(p.frame.x, 596., p.frame.w, 2.), LIME.a(0.19));
        if ready {
            p.icon("check", 76., 650., 35., LIME);
            p.title("Amigo pronto para jogar!", 111., 649., 29., CREAM);
            self.button(
                p,
                r(942., 622., 279., 69.),
                "INICIAR",
                Act::Lan(LanAct::Start),
                "play",
                GOLD,
            );
        } else {
            p.icon("clock", 76., 651., 34., LIME);
            p.title(
                if guest_wait {
                    "Aguardando o anfitrião iniciar"
                } else {
                    "Aguardando seu amigo"
                },
                111.,
                635.,
                28.,
                CREAM,
            );
            p.body(
                if guest_wait {
                    "Seu personagem está confirmado."
                } else {
                    "Compartilhe o endereço e o código com seu amigo."
                },
                111.,
                673.,
                20.,
                PALE,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lobby_keeps_offline_config_and_locks_after_opening() {
        let offline = Config {
            mode: "treino".into(),
            side: "zombie".into(),
            ..Config::default()
        };
        let mut lobby = Lobby::new(&offline);
        assert_eq!(lobby.config.mode, "defesa");
        assert_eq!(lobby.config.side, "plant");
        assert_eq!(lobby.act(LanAct::Create), LanCmd::None);
        lobby.act(LanAct::Pick(1));
        lobby.act(LanAct::Side(true));
        assert_eq!(lobby.config.mode, "equipes");
        assert_eq!(lobby.config.side, "zombie");
        assert_eq!(lobby.act(LanAct::Host), LanCmd::Host);
        lobby.view = LanView::Hosting;
        lobby.act(LanAct::Side(false));
        lobby.act(LanAct::Pick(0));
        assert_eq!(lobby.act(LanAct::Start), LanCmd::None);
        assert_eq!(lobby.config.mode, "equipes");
        assert_eq!(lobby.config.side, "zombie");
        assert_eq!(offline.mode, "treino");
        assert_eq!(offline.side, "zombie");
    }

    #[test]
    fn gardens_use_the_same_six_maps_online_and_solo() {
        let initial = Config {
            mode: "equipes".into(),
            map: "porto".into(),
            ..Config::default()
        };
        let mut lobby = Lobby::new(&initial);
        lobby.act(LanAct::Create);
        lobby.act(LanAct::Pick(0));
        assert_eq!(lobby.config.mode, "defesa");
        assert!(data().gardens.contains_key(&lobby.config.map));
        lobby.act(LanAct::Tab(Tab::Arena));
        let mut choices = 0;
        for (i, map) in data().maps.iter().enumerate() {
            let old = lobby.config.map.clone();
            lobby.act(LanAct::Pick(i));
            if data().gardens.contains_key(&map.id) {
                choices += 1;
                assert_eq!(lobby.config.map, map.id);
            } else {
                assert_eq!(lobby.config.map, old);
            }
        }
        assert_eq!(choices, 6);
    }

    #[test]
    fn invited_player_changes_only_team_and_character() {
        let host = Config {
            mode: "equipes".into(),
            side: "zombie".into(),
            ..Config::default()
        };
        let mut lobby = Lobby::new(&host);
        lobby.friend = Some(host.clone());
        lobby.view = LanView::Pick;
        lobby.act(LanAct::Ally(false));
        assert_eq!(lobby.config.side, "plant");
        lobby.act(LanAct::Pick(1));
        lobby.act(LanAct::Difficulty(0));
        lobby.act(LanAct::Tab(Tab::Arena));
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
