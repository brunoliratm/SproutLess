use super::*;

/// Translate first-person events into effects at the other actor's muzzle.
/// Damage numbers, hit markers, seed prompts and first-person effects stay private.
fn across(e: &Event, id: u64, pos: Vec3, kind: &str, rival: bool, hidden: bool) -> Option<Event> {
    let mut event = e.clone();
    match e.kind.as_str() {
        "burst" if e.source == "viewmodel" => return None,
        "tip" if e.source == "objective" => {
            if rival && !e.line.is_empty() {
                event.text = e.line.clone();
            }
        }
        "notice" if e.source == "objective" => {
            if rival && !e.text.is_empty() {
                event.title = e.text.clone();
            }
        }
        "sound" if e.source == "objective" => {
            if rival && !e.text.is_empty() {
                event.name = e.text.clone();
            }
            event.source.clear();
        }
        "damage" | "hurt" | "kill" | "tip" | "notice" | "pickup" | "healed" | "cast" | "seed"
        | "planted" | "aid" | "heal" => return None,
        // The bite can be cancelled during wind-up. Broadcast its contact
        // sound at the same instant as the attacker's local feedback.
        "shot" if e.name == "dioneia" => return None,
        "shot" => {
            event = Event {
                kind: "sound".into(),
                name: "npc_gun".into(),
                source: "world".into(),
                style: kind.into(),
                pos: pos + Vec3::Y * 1.25,
                id,
                volume: 0.86,
                ..Default::default()
            };
        }
        "sound" if e.source != "world" => match e.name.as_str() {
            "win" | "lose" if rival => {
                event.name = if e.name == "win" { "lose" } else { "win" }.into()
            }
            // Entry/exit cues mark the ends of stealth. Do not broadcast
            // movement or a Surge from an invisible rival's current location.
            "step" | "land" | "jump" | "dash" | "surge" if rival && hidden => return None,
            "step" | "land" | "jump" | "dash" | "power" | "swipe" | "shell" | "pressure" | "dig"
            | "emerge" | "surge" | "danger" | "bite" => {
                match e.name.as_str() {
                    "step" => event.name = "npc_step".into(),
                    "land" => event.name = "npc_land".into(),
                    "bite" => event.volume *= 0.86,
                    _ => {}
                }
                event.id = id;
                event.pos = pos + Vec3::Y * if e.name == "bite" { 1.25 } else { 0.5 };
                event.source = "world".into();
                event.style = kind.into();
            }
            "wave" | "clear" | "hover" | "win" | "lose" | "core" => {}
            _ => return None,
        },
        _ => {}
    }
    // A tether stores the pulled character separately from its owner.
    if event.kind == "beam" && event.style == "tether_pull" {
        if event.id == 0 {
            event.id = id;
        } else if event.id == id {
            event.id = 0;
        }
    }
    if event.actor == Some(0) || event.gun {
        // The renderer infers a local seed's material from the current
        // character. Preserve that material before the actor ID changes.
        if event.kind == "beam" && event.style == "seed" {
            event.style = kind.into();
        }
        event.actor = Some(id);
        event.gun = false;
    } else if event.actor == Some(id) {
        event.actor = Some(0);
    }
    Some(event)
}

impl Game {
    pub(super) fn relay_initial(&mut self) {
        self.relay_frame(0);
    }
    pub(super) fn relay_frame(&mut self, start: usize) {
        let hidden = self.hidden();
        let end = self.events.len();
        let from = if start <= end { start } else { 0 };
        for (i, p) in self.guests.iter_mut().enumerate() {
            let Some(p) = p else { continue };
            if p.defender.is_some() {
                // Only the host watches this game now. Keep world effects
                // from the bot, discard its private first-person feedback.
                self.events.append(&mut p.to_host);
                p.events.clear();
                continue;
            }
            let id = self.guest_ids[i].unwrap();
            let rival = matches!(p.slot, Target::Enemy(_));
            p.events.extend(
                self.events[from..end]
                    .iter()
                    .filter_map(|e| across(e, id, self.player.pos, &self.hero.id, rival, hidden)),
            );
            // Events forwarded by a guest already went to all other guests.
            self.events.append(&mut p.to_host);
            if p.events.len() > 384 {
                p.events.drain(..p.events.len() - 384);
            }
        }
    }

    pub(in crate::lan) fn with_guest<R>(&mut self, run: impl FnOnce(&mut Self) -> R) -> R {
        self.with_member(0, run)
    }

    pub(in crate::lan) fn with_member<R>(
        &mut self,
        index: usize,
        run: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.with_view(Some(index), run)
    }

    // A delayed hit can occur in a different guest's action. Always return
    // to the host before changing controller, then resume the interrupted view.
    pub(in crate::lan) fn with_view<R>(
        &mut self,
        index: Option<usize>,
        run: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let previous = self.active_guest;
        if index == previous {
            return run(self);
        }
        let local = std::mem::take(&mut self.events);
        if let Some(i) = previous {
            self.switch_view(i);
        }
        if let Some(i) = index {
            self.switch_view(i);
        }
        let output = run(self);
        let mut generated = std::mem::replace(&mut self.events, local);
        if let Some(sender) = index {
            let hidden = self.hidden();
            let p = self.guests[sender].as_ref().unwrap();
            let id = self.guest_ids[sender].unwrap();
            let rival = matches!(p.slot, Target::Enemy(_));
            let pos = self.player.pos;
            let kind = &self.hero.id;
            for (i, recipient) in self.guests.iter_mut().enumerate() {
                let Some(recipient) = recipient else { continue };
                if i == sender {
                    recipient.to_host.extend(
                        generated
                            .iter()
                            .filter_map(|e| across(e, id, pos, kind, rival, hidden)),
                    );
                } else {
                    let other = self.guest_ids[i].unwrap();
                    let enemy = matches!(recipient.slot, Target::Enemy(_)) != rival;
                    // Translate through host IDs. Privacy and team-specific
                    // sounds are evaluated only once, for the actual recipient.
                    recipient.events.extend(generated.iter().filter_map(|e| {
                        let remote = across(e, id, pos, kind, enemy, hidden)?;
                        across(&remote, other, pos, kind, false, false)
                    }));
                }
            }
            self.guests[sender]
                .as_mut()
                .unwrap()
                .events
                .append(&mut generated);
            self.switch_view(sender);
        } else if let Some(i) = previous {
            // The host was hit during a guest action. Queue private host
            // feedback outside that guest's first-person event stream.
            let hidden = self.hidden();
            for (j, p) in self.guests.iter_mut().enumerate() {
                let Some(p) = p else { continue };
                let id = self.guest_ids[j].unwrap();
                let rival = matches!(p.slot, Target::Enemy(_));
                p.events.extend(
                    generated.iter().filter_map(|e| {
                        across(e, id, self.player.pos, &self.hero.id, rival, hidden)
                    }),
                );
            }
            self.guests[i]
                .as_mut()
                .unwrap()
                .to_host
                .append(&mut generated);
        }
        if let Some(i) = previous {
            self.switch_view(i);
        }
        output
    }

    pub fn partner_snapshot(&mut self) -> Result<Vec<u8>, String> {
        self.guest_snapshot(0)
    }

    /// Produce a frame in the recipient's perspective. Reading a frame never
    /// consumes another player's audiovisual cues or advances gameplay.
    pub fn guest_snapshot(&mut self, index: usize) -> Result<Vec<u8>, String> {
        if self.guest_id(index).is_none() || self.guests[index].is_none() {
            return Err("A vaga não tem um convidado.".into());
        }
        self.switch_view(index);
        swap(
            &mut self.events,
            &mut self.guests[index].as_mut().unwrap().events,
        );
        let previous = self.mission.close;
        if self.mode == "escolta" {
            self.mission.close = self.player_at_cart();
        }
        let snapshot = self.snapshot();
        self.mission.close = previous;
        if snapshot.is_ok() {
            self.events.clear();
        }
        swap(
            &mut self.events,
            &mut self.guests[index].as_mut().unwrap().events,
        );
        self.switch_view(index);
        snapshot
    }
}
