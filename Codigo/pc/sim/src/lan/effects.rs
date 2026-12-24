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
            "step" | "jump" | "dash" | "surge" if rival && hidden => return None,
            "step" | "jump" | "dash" | "power" | "swipe" | "shell" | "pressure"
            | "dig" | "emerge" | "surge" | "danger" => {
                if e.name == "step" {
                    event.name = "npc_step".into();
                }
                event.id = id;
                event.pos = pos + Vec3::Y * 0.5;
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
        let Some(p) = self.partner.as_mut() else {
            return;
        };
        let id = self.partner_id.unwrap();
        let rival = matches!(p.slot, Target::Enemy(_));
        let from = if start <= self.events.len() { start } else { 0 };
        p.events.extend(
            self.events[from..]
                .iter()
                .filter_map(|e| across(e, id, self.player.pos, &self.hero.id, rival, hidden)),
        );
        self.events.append(&mut p.to_host);
        // Limit stale flashes if a machine stops reading snapshots.
        if p.events.len() > 384 {
            p.events.drain(..p.events.len() - 384);
        }
    }

    pub(in crate::lan) fn with_guest<R>(&mut self, run: impl FnOnce(&mut Self) -> R) -> R {
        let local = std::mem::take(&mut self.events);
        self.switch_view();
        let output = run(self);
        let mut generated = std::mem::replace(&mut self.events, local);
        let hidden = self.hidden();
        let p = self.partner.as_mut().unwrap();
        let id = self.partner_id.unwrap();
        let rival = matches!(p.slot, Target::Enemy(_));
        p.to_host.extend(
            generated
                .iter()
                .filter_map(|e| across(e, id, self.player.pos, &self.hero.id, rival, hidden)),
        );
        p.events.append(&mut generated);
        self.switch_view();
        output
    }

    /// Produce a frame in the recipient's perspective. Reading a frame never
    /// consumes the host's own audiovisual cues or advances gameplay.
    pub fn partner_snapshot(&mut self) -> Result<Vec<u8>, String> {
        if self.partner.is_none() {
            return Err("A sala não tem um segundo jogador.".into());
        }
        self.switch_view();
        swap(&mut self.events, &mut self.partner.as_mut().unwrap().events);
        let previous = self.mission.close;
        if self.mode == "escolta" {
            self.mission.close = self.player_at_cart();
        }
        let snapshot = self.snapshot();
        self.mission.close = previous;
        if snapshot.is_ok() {
            self.events.clear();
        }
        swap(&mut self.events, &mut self.partner.as_mut().unwrap().events);
        self.switch_view();
        snapshot
    }
}
