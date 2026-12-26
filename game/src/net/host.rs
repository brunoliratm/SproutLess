//! Room membership and the single authoritative simulation.
use super::*;

pub(crate) struct Host {
    room: Option<Room>,
    pub(super) guests: Vec<Session>,
    bots: [Vec<String>; 2],
    pub(super) opening: Opening,
    pub(super) drawn: bool,
    beat_time: f32,
    // Slots become permanent at kickoff, even if a middle guest leaves.
    controls: Vec<Input>,
}

impl Host {
    pub(super) fn new(room: Room) -> Self {
        Self {
            room: Some(room),
            guests: Vec::new(),
            bots: Default::default(),
            opening: Opening::Loading,
            drawn: false,
            beat_time: 0.,
            controls: Vec::new(),
        }
    }

    pub(super) fn lobby(&mut self, l: &mut Lobby) -> Result<(), String> {
        let room = self.room.as_mut().ok_or(MISMATCH)?;
        let mut changed = self.bots != l.bots;
        for i in (0..self.guests.len()).rev() {
            let ready = &mut l.guests[i];
            match self.guests[i].choice(&l.config, ready.is_some()) {
                Ok(Some(config)) => {
                    let ally = config.side == l.config.side;
                    *ready = Some(config);
                    l.place_guest(i, ally);
                    changed = true;
                }
                Ok(None) => {}
                Err(_) => {
                    self.guests.remove(i);
                    l.guests.remove(i);
                    l.seats.remove(i);
                    changed = true;
                }
            }
        }
        if let Some(peer) = room.poll(self.guests.len() + 1 >= l.config.player_limit())? {
            let mut guest = Session::new(peer);
            if guest
                .send(Message::Offer {
                    host: l.config.clone(),
                    ally: l.invitation_ally || l.config.mode == "defesa",
                })
                .is_ok()
            {
                self.guests.push(guest);
                l.place_guest(
                    l.guests.len(),
                    l.invitation_ally || l.config.mode == "defesa",
                );
                l.guests.push(None);
                changed = true;
            }
        }
        if changed {
            self.publish(l);
        }
        Ok(())
    }

    /// The lobby runs on one thread. A join already processed has a pending
    /// pick and blocks a change. A later one receives the new rules in Offer.
    pub(super) fn change_mode(
        &mut self,
        l: &mut Lobby,
        target: &broto_sim::Mode,
        wave_level: usize,
    ) -> bool {
        if self.room.is_none() || l.mode_blocker(target).is_some() {
            return false;
        }
        if l.config.mode == target.id {
            return true;
        }
        let mut next = l.config.clone();
        next.mode.clone_from(&target.id);
        next.difficulty = if target.teams { 2 } else { wave_level };
        next.map = crate::profile::world(&next).id.clone();
        if !next.valid_for_lan() {
            return false;
        }
        for guest in l.guests.iter_mut().flatten() {
            guest.mode.clone_from(&next.mode);
            guest.map.clone_from(&next.map);
            guest.difficulty = next.difficulty;
        }
        l.config = next;
        self.publish(l);
        true
    }

    fn publish(&mut self, l: &mut Lobby) {
        self.bots.clone_from(&l.bots);
        // A broken connection during a broadcast changes the display indices.
        // At most three recipients, so a corrected list always converges.
        let mut index = 0;
        while index < self.guests.len() {
            let sent = self.guests[index].send(Message::Roster {
                host: l.config.clone(),
                guests: l.guests.clone(),
                seats: if l.config.mode == "defesa" {
                    vec![(0, 0)]
                } else {
                    l.seats.clone()
                },
                bots: l.bots_for_wire(),
                index,
            });
            if sent.is_ok() {
                index += 1;
            } else {
                self.guests.remove(index);
                l.guests.remove(index);
                l.seats.remove(index);
                index = 0;
            }
        }
        l.friend = l.guests.iter().flatten().next().cloned();
        l.view = if !l.guests.is_empty() && l.guests.iter().all(Option::is_some) {
            LanView::Ready
        } else {
            LanView::Hosting
        };
    }

    pub(super) fn start(&mut self, l: &Lobby, seed: u64) -> Result<Game, String> {
        let players: Vec<_> = l.guests.iter().flatten().cloned().collect();
        if self.room.is_none() || players.is_empty() || players.len() != self.guests.len() {
            return Err(MISMATCH.into());
        }
        let mut game = Game::new_party(l.config.clone(), &players, seed)?;
        if l.config.mode != "defesa" {
            let [allies, rivals] = l.active_bots();
            game.set_party_bots(&allies, &rivals)?;
        }
        game.prepare_navigation();
        self.room = None;
        self.controls.resize(players.len(), Input::default());
        for (slot, s) in self.guests.iter_mut().enumerate() {
            s.slot = slot;
        }
        self.each(&mut game, |s, g| {
            s.send(Message::Start {
                seed,
                partner: g.guest_id(s.slot).ok_or(MISMATCH)?,
            })?;
            s.send_frame(g)
        })?;
        Ok(game)
    }

    // A timeout, malformed command or blocked write belongs to one socket.
    // Hand that body to a bot without renumbering the other connections.
    fn each(
        &mut self,
        g: &mut Game,
        mut update: impl FnMut(&mut Session, &mut Game) -> Result<(), String>,
    ) -> Result<(), String> {
        for index in (0..self.guests.len()).rev() {
            if let Err(error) = update(&mut self.guests[index], g) {
                if g.guest_id(self.guests[index].slot).is_none() {
                    return Err(error);
                }
                let slot = self.guests.remove(index).slot;
                self.controls[slot] = Input::default();
                g.drop_guest(slot);
            }
        }
        Ok(())
    }

    pub(super) fn advance(&mut self, g: &mut Game, input: &Input, dt: f32) -> Result<(), String> {
        let choosing = g.waiting_for_perk();
        let mut clicks = [false; 3];
        self.each(g, |s, g| {
            clicks[s.slot] = s.commands(g, choosing)?;
            Ok(())
        })?;
        if self.opening != Opening::Playing {
            g.player.turn_from_keys(input, dt);
            if !self.drawn || self.guests.iter().any(|s| !s.guest_shown) {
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
            self.each(g, |s, _| {
                s.send(Message::Countdown(n))?;
                s.start_beat(n);
                Ok(())
            })?;
            self.drawn = false;
            self.opening = if n == 0 {
                Opening::Playing
            } else {
                Opening::Count(n)
            };
            return Ok(());
        }

        // Keep a click followed by a release within one tick without latching it.
        for s in &mut self.guests {
            let keys = &mut self.controls[s.slot];
            keys.clone_from(&s.keys);
            keys.fire |= clicks[s.slot];
            s.keys.clear_edges();
        }
        let old_leg = g.mission.cart.first.is_some();
        g.step_party(dt, input, &self.controls);
        let reset = old_leg != g.mission.cart.first.is_some() || choosing != g.waiting_for_perk();
        self.each(g, |s, g| s.update_frame(g, dt, reset))
    }
}

impl Session {
    fn choice(&mut self, host: &Config, ready: bool) -> Result<Option<Config>, String> {
        let mut choice = None;
        for data in self.receive()? {
            match read(&data)? {
                Message::Keep => {}
                Message::Ready(config) if !ready && choice.is_none() && host.same_room(&config) => {
                    choice = Some(config);
                }
                _ => return Err(MISMATCH.into()),
            }
        }
        Ok(choice)
    }

    fn commands(&mut self, g: &mut Game, choosing: bool) -> Result<bool, String> {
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
                Message::Perk { index, wave }
                    if self.opening == Opening::Playing && g.mode == "defesa" =>
                {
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
                    g.guest_look(self.slot, yaw, pitch);
                    clicked |= keys.fire;
                    merge(&mut self.keys, &keys);
                    self.last_command = Instant::now();
                }
                _ => return Err(MISMATCH.into()),
            }
        }
        if self.last_command.elapsed() > Duration::from_millis(330) {
            self.keys = Input { cancel_fire: true, ..Default::default() };
        }
        Ok(clicked)
    }

    fn update_frame(&mut self, g: &mut Game, dt: f32, reset: bool) -> Result<(), String> {
        let down = g.guest_down(self.slot);
        if reset || (self.was_down && !down) {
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
}
