//! Two players, one simulation. The client sends controls only. Lobby
//! traffic, input and compressed game frames share the ordered connection.
#[cfg(test)]
mod tests;
mod transport;
use crate::menu::{LanCmd, LanView, Lobby};
use broto_sim::{Config, Game, Input};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use transport::{Joining, Peer, Room};

const SNAPSHOT: u8 = 1;
const INTERVAL: f32 = 1.0 / 45.;
const MISMATCH: &str = "A outra cópia do jogo enviou dados incompatíveis.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Message {
    Offer(Config),
    Ready(Config),
    Start {
        seed: u64,
        partner: u64,
    },
    Shown(u8),
    Countdown(u8),
    Play {
        keys: Input,
        yaw: f32,
        pitch: f32,
        life: u32,
    },
    Perk {
        index: usize,
        wave: u32,
    },
    Keep,
}

#[derive(Default)]
pub(crate) enum Network {
    #[default]
    Offline,
    Listening(Room),
    Joining(Joining),
    Linked(Box<Session>),
}

// The host advances only once both windows have drawn the current beat.
// Keep this out of Game: a pre-match clock must not consume match time.
#[derive(Clone, Copy, PartialEq)]
enum Opening {
    Loading,
    Count(u8),
    Playing,
}

impl Opening {
    fn number(self) -> u8 {
        match self {
            Self::Count(n) => n,
            _ => 0,
        }
    }
    fn next(self, g: &Game) -> u8 {
        match self {
            Self::Loading if matches!(g.mode.as_str(), "equipes" | "dominio") => 3,
            Self::Count(n) => n - 1,
            _ => 0,
        }
    }
}

pub(crate) struct Session {
    host: bool,
    peer: Peer,
    last_read: Instant,
    last_send: Instant,
    opening: Opening,
    drawn: bool,
    guest_shown: bool,
    beat_time: f32,
    start: Option<(u64, u64)>,
    // Separate one-shot controls from held controls across render frames.
    keys: Input,
    send_in: f32,
    next_frame: f32,
    picking: bool,
    last_command: Instant,
    saw_life: u32,
    was_down: bool,
}

impl Network {
    pub fn connected(&self) -> bool {
        !matches!(self, Self::Offline)
    }
    fn session(&mut self) -> Result<&mut Session, String> {
        match self {
            Self::Linked(s) => Ok(s),
            _ => Err("Você saiu da sala.".into()),
        }
    }
    fn listen(&mut self, l: &mut Lobby, room: Room) {
        l.address = room.address().to_string();
        l.code = room.code();
        l.friend = None;
        l.view = LanView::Hosting;
        *self = Self::Listening(room);
    }
    #[cfg(debug_assertions)]
    pub fn local_test_room(&mut self, l: &mut Lobby) -> Result<(), String> {
        self.listen(l, Room::host_at(std::net::Ipv4Addr::LOCALHOST, 0)?);
        Ok(())
    }
    pub fn command(
        &mut self,
        cmd: LanCmd,
        l: &mut Lobby,
        seed: u64,
    ) -> Result<Option<Game>, String> {
        match cmd {
            LanCmd::Host if l.view == LanView::Create && l.config.valid_for_lan() => {
                let room = Room::host()?;
                if room.address().ip().is_loopback() {
                    return Err("Conecte o PC a uma rede local antes de abrir a sala.".into());
                }
                self.listen(l, room);
            }
            LanCmd::Connect if l.view == LanView::Join => {
                *self = Self::Joining(Joining::new(&l.address, &l.code)?);
                l.view = LanView::Connecting;
            }
            LanCmd::Ready if l.view == LanView::Pick => {
                let s = self.session()?;
                if s.host || !l.friend.as_ref().is_some_and(|h| h.same_room(&l.config)) {
                    return Err(MISMATCH.into());
                }
                s.send(Message::Ready(l.config.clone()))?;
                l.view = LanView::Waiting;
            }
            LanCmd::Start if l.view == LanView::Ready => {
                let s = self.session()?;
                if !s.host {
                    return Err(MISMATCH.into());
                }
                let remote = l.friend.clone().ok_or("O amigo ainda não está pronto.")?;
                let mut g = Game::new_lan(l.config.clone(), remote, seed)?;
                g.prepare_navigation();
                s.send(Message::Start {
                    seed,
                    partner: g.partner_id().unwrap(),
                })?;
                s.send_frame(&mut g)?;
                return Ok(Some(g));
            }
            LanCmd::None => {}
            _ => return Err("Não foi possível abrir essa partida.".into()),
        }
        Ok(None)
    }

    pub fn lobby(&mut self, l: &mut Lobby, preferred: &Config) -> Result<Option<Game>, String> {
        match self {
            Self::Offline => return Ok(None),
            Self::Listening(room) => {
                if let Some(peer) = room.poll()? {
                    let mut s = Session::new(peer, true);
                    s.send(Message::Offer(l.config.clone()))?;
                    *self = Self::Linked(Box::new(s));
                } else {
                    return Ok(None);
                }
            }
            Self::Joining(connection) => {
                if let Some(peer) = connection.poll()? {
                    *self = Self::Linked(Box::new(Session::new(peer, false)));
                } else {
                    return Ok(None);
                }
            }
            Self::Linked(_) => {}
        }
        let s = self.session()?;
        for bytes in s.receive()? {
            if let Some(frame) = bytes.strip_prefix(&[SNAPSHOT]) {
                if s.host || l.view != LanView::Waiting {
                    return Err(MISMATCH.into());
                }
                let (seed, id) = s.start.take().ok_or(MISMATCH)?;
                let mut game = Game::new_replica(l.config.clone(), seed, id)?;
                s.apply_frame(&mut game, frame, false)?;
                return Ok(Some(game));
            }
            match read(&bytes)? {
                Message::Keep => {}
                Message::Offer(config)
                    if !s.host && l.view == LanView::Connecting && config.valid_for_lan() =>
                {
                    l.config = config.clone();
                    l.config.plant = preferred.plant.clone();
                    l.config.fighter = preferred.fighter.clone();
                    l.friend = Some(config);
                    l.view = LanView::Pick;
                }
                Message::Ready(config)
                    if s.host && l.view == LanView::Hosting && config.same_room(&l.config) =>
                {
                    l.friend = Some(config);
                    l.view = LanView::Ready;
                }
                Message::Start { seed, partner }
                    if !s.host && l.view == LanView::Waiting && s.start.is_none() =>
                {
                    s.start = Some((seed, partner));
                }
                _ => return Err(MISMATCH.into()),
            }
        }
        Ok(None)
    }
    pub fn perk(&mut self, g: &mut Game, index: usize) -> Result<bool, String> {
        let s = self.session()?;
        if s.host {
            let waiting = g.waiting_for_perk();
            let selected = g.choose(index);
            if waiting && !g.waiting_for_perk() {
                s.reset_controls();
            }
            return Ok(selected);
        }
        if !s.picking && g.choices.as_ref().is_some_and(|v| index < v.len()) {
            s.send(Message::Perk {
                index,
                wave: g.mission.wave,
            })?;
            s.picking = true;
        }
        Ok(false)
    }

    // The background loop can keep a connection alive without rendering.
    pub fn scene_drawn(&mut self) {
        if let Self::Linked(s) = self {
            s.drawn = true;
        }
    }
    pub fn countdown(&self) -> u8 {
        match self {
            Self::Linked(s) => s.opening.number(),
            _ => 0,
        }
    }

    pub fn tick(&mut self, g: &mut Game, input: &Input, dt: f32) -> Result<(), String> {
        let s = self.session()?;
        if s.host {
            s.advance(g, input, dt)
        } else {
            s.display(g, input, dt)
        }
    }
    // Finish a partial nonblocking write without advancing the simulation or
    // awarding XP a second time. A closed peer cannot revoke a decided match.
    pub fn flush_result(&mut self) {
        if let Self::Linked(s) = self {
            if s.host && s.peer.pending() {
                let _ = s.peer.poll();
            }
        }
    }
    pub fn waiting(&self, g: &Game) -> Option<&'static str> {
        if let Self::Linked(s) = self {
            if s.opening == Opening::Loading {
                return Some("Aguardando o outro PC…");
            }
            if g.choices.is_none() && between_waves(g) {
                return Some("Seu parceiro está escolhendo uma melhoria…");
            }
        }
        None
    }
}
// The guest's choices disappear as soon as its selection is accepted,
// even if the host is still deciding. The wave counter is shared.
fn between_waves(g: &Game) -> bool {
    g.mode == "defesa"
        && g.mission.wave > 0
        && g.mission.cleared == g.mission.wave
        && g.over.is_none()
}
fn read(data: &[u8]) -> Result<Message, String> {
    if data.len() > 4096 {
        return Err(MISMATCH.into());
    }
    serde_json::from_slice(data).map_err(|_| MISMATCH.into())
}
impl Session {
    fn new(peer: Peer, host: bool) -> Self {
        let now = Instant::now();
        Self {
            peer,
            host,
            last_read: now,
            last_send: now,
            opening: Opening::Loading,
            drawn: false,
            guest_shown: false,
            beat_time: 0.,
            start: None,
            keys: Input::default(),
            send_in: 0.,
            next_frame: 0.,
            picking: false,
            last_command: now,
            saw_life: 0,
            was_down: false,
        }
    }
    fn start_beat(&mut self, n: u8) {
        self.drawn = false;
        self.guest_shown = false;
        self.opening = if n == 0 {
            self.reset_controls();
            Opening::Playing
        } else {
            Opening::Count(n)
        };
    }
    fn send(&mut self, message: Message) -> Result<(), String> {
        let data = serde_json::to_vec(&message).map_err(|_| MISMATCH)?;
        self.peer.send(&data)?;
        self.last_send = Instant::now();
        Ok(())
    }
    fn receive(&mut self) -> Result<Vec<Vec<u8>>, String> {
        let data = self.peer.poll()?;
        if !data.is_empty() {
            self.last_read = Instant::now();
        }
        if self.last_read.elapsed() > Duration::from_secs(12) {
            return Err("A conexão com a sala caiu.".into());
        }
        if self.last_send.elapsed() > Duration::from_secs(1) && !self.peer.pending() {
            self.send(Message::Keep)?;
        }
        Ok(data)
    }
    fn send_frame(&mut self, g: &mut Game) -> Result<(), String> {
        let mut msg = vec![SNAPSHOT];
        msg.extend_from_slice(&self.saw_life.to_le_bytes());
        msg.extend(g.partner_snapshot()?);
        self.peer.send(&msg)?;
        self.last_send = Instant::now();
        Ok(())
    }
    fn apply_frame(
        &mut self,
        g: &mut Game,
        frame: &[u8],
        preserve_mouse: bool,
    ) -> Result<(), String> {
        let (life, body) = frame.split_at_checked(4).ok_or(MISMATCH)?;
        let life = u32::from_le_bytes(life.try_into().unwrap());
        let (yaw, pitch) = (g.player.yaw, g.player.pitch);
        let previous = g.mission.cart.first.is_some();
        g.apply_snapshot(body)?;
        if life == self.saw_life
            && preserve_mouse
            && g.player.down <= 0.
            && previous == g.mission.cart.first.is_some()
        {
            g.player.yaw = yaw;
            g.player.pitch = pitch;
        } else {
            self.keys = Input::default();
        }
        self.saw_life = life;
        if g.choices.is_none() {
            self.picking = false;
        }
        Ok(())
    }

    // Never carry a movement or fire command across kickoff, a life, a leg, or
    // either boundary of a perk selection. In-flight packets have the old id.
    fn reset_controls(&mut self) {
        self.saw_life = self.saw_life.wrapping_add(1);
        self.keys = Input::default();
        self.next_frame = 0.;
    }
    fn advance(&mut self, g: &mut Game, input: &Input, dt: f32) -> Result<(), String> {
        let choosing = g.waiting_for_perk();
        if choosing {
            self.keys = Input::default();
        }
        let mut clicked = false;
        for data in self.receive()? {
            match read(&data)? {
                Message::Keep => {}
                Message::Shown(n)
                    if self.opening != Opening::Playing
                        && !self.guest_shown
                        && n == self.opening.number() =>
                {
                    self.guest_shown = true;
                }
                Message::Perk { index, wave } if self.opening == Opening::Playing => {
                    if g.mission.wave == wave && g.choose_partner(index) {
                        self.next_frame = 0.;
                    }
                }
                Message::Play {
                    keys,
                    yaw,
                    pitch,
                    life,
                } if self.opening == Opening::Playing => {
                    if life != self.saw_life || self.was_down || choosing {
                        continue;
                    }
                    if !yaw.is_finite()
                        || !pitch.is_finite()
                        || yaw.abs() > 100.0
                        || pitch.abs() > 2.
                        || [keys.forward, keys.side, keys.turn, keys.look]
                            .iter()
                            .any(|v| !v.is_finite() || v.abs() > 1.01)
                        || keys.next_target.unsigned_abs() > 1
                    {
                        return Err(MISMATCH.into());
                    }
                    g.partner_look(yaw, pitch);
                    clicked |= keys.fire;
                    merge(&mut self.keys, &keys);
                    self.last_command = Instant::now();
                }
                _ => return Err(MISMATCH.into()),
            }
        }
        if self.opening != Opening::Playing {
            g.player.turn_from_keys(input, dt);
            if !self.drawn || !self.guest_shown {
                return Ok(());
            }
            if let Opening::Count(_) = self.opening {
                self.beat_time += dt.clamp(0., 0.1);
                if self.beat_time < 1. {
                    return Ok(());
                }
                self.beat_time -= 1.;
            }
            let n = self.opening.next(g);
            self.send(Message::Countdown(n))?;
            self.start_beat(n);
            return Ok(());
        }
        if self.last_command.elapsed() > Duration::from_millis(330) {
            self.keys = Input::default();
        }
        let old_leg = g.mission.cart.first.is_some();
        // A released click may be followed by another packet in this same
        // tick. Keep the pulse for this step, but never latch the button.
        let mut remote = self.keys.clone();
        remote.fire |= clicked;
        g.step_lan(dt, input, &remote);
        self.keys.clear_edges();
        let down = g.partner_down();
        if old_leg != g.mission.cart.first.is_some()
            || (self.was_down && !down)
            || choosing != g.waiting_for_perk()
        {
            self.reset_controls();
        }
        self.was_down = down;
        self.next_frame -= dt;
        if (self.next_frame <= 0. && !self.peer.pending())
            || (g.over.is_some() && g.result_left <= 0.)
        {
            self.send_frame(g)?;
            self.next_frame = (self.next_frame + INTERVAL).max(0.);
        }
        Ok(())
    }

    fn display(&mut self, g: &mut Game, input: &Input, dt: f32) -> Result<(), String> {
        let opening = self.opening != Opening::Playing;
        if opening && self.drawn && !self.guest_shown {
            self.send(Message::Shown(self.opening.number()))?;
            self.guest_shown = true;
        }
        for msg in self.receive()? {
            if let Some(frame) = msg.strip_prefix(&[SNAPSHOT]) {
                if self.opening != Opening::Playing {
                    return Err(MISMATCH.into());
                }
                self.apply_frame(g, frame, true)?;
            } else {
                match read(&msg)? {
                    Message::Keep => {}
                    Message::Countdown(n) if self.guest_shown && self.opening.next(g) == n => {
                        self.start_beat(n);
                    }
                    _ => return Err(MISMATCH.into()),
                }
            }
        }
        if g.over.is_some() && g.result_left <= 0. {
            return Ok(());
        }
        // Perk and heartbeat messages are independent of the input stream.
        if g.choices.is_some() || self.picking || between_waves(g) {
            self.keys = Input::default();
            return Ok(());
        }
        if g.player.down <= 0. {
            g.player.turn_from_keys(input, dt);
            g.player.yaw = g.player.yaw.rem_euclid(std::f32::consts::TAU);
        }
        // A click sampled before the start message must not reach play.
        if opening {
            return Ok(());
        }
        let clicked = self.keys.fire;
        merge(&mut self.keys, input);
        self.keys.fire |= clicked;
        // The mouse and keyboard look were applied locally above.
        self.keys.turn = 0.;
        self.keys.look = 0.;
        self.send_in -= dt;
        if self.send_in <= 0. && !self.peer.pending() {
            self.send(Message::Play {
                keys: self.keys.clone(),
                yaw: g.player.yaw,
                pitch: g.player.pitch,
                life: self.saw_life,
            })?;
            self.keys.clear_edges();
            self.keys.fire = false;
            self.send_in = (self.send_in + 1. / 90.).max(0.);
        }
        Ok(())
    }
}
fn merge(keys: &mut Input, new: &Input) {
    let old = std::mem::replace(keys, new.clone());
    if !keys.power && old.power {
        keys.power_alt = old.power_alt;
    }
    keys.jump |= old.jump;
    keys.power |= old.power;
    keys.dash |= old.dash;
    keys.reload |= old.reload;
    keys.surge |= old.surge;
    keys.sentry |= old.sentry;
    keys.target_move |= old.target_move;
    if keys.next_target == 0 {
        keys.next_target = old.next_target;
    }
}
