//! A lane is shared map knowledge. Movement belongs to a particular rival.
//! No target position is stored here. This can only bias the distance an
//! observer chooses after recognizing the same rival again.
use super::*;

const SEPARATION: f32 = 0.55;
const DECAY: f32 = 12.;

#[derive(Debug)]
pub(super) struct Pace {
    observer: u64,
    id: u64,
    at: f32,
    evidence: f32,
}

impl Pace {
    fn recent(&self, now: f32) -> f32 {
        self.evidence * (1. - (now - self.at) / DECAY).clamp(0., 1.)
    }
}

impl Game {
    pub(super) fn note_pace(&mut self, z: &Enemy, sight: &Awareness, actor: Target, p: Vec3) {
        let old = &z.awareness;
        let dt = sight.seen_at - old.seen_at;
        if old.contact != Some(actor) || !(0.035..=0.45).contains(&dt) {
            return;
        }
        let Some(from) = old.observed(old.seen_at) else {
            return;
        };
        let step = flat(p - from);
        // Reject teleports and very fast launches. Measure both sightings
        // from the same observer position, even if the observer sprinted.
        if step.length() > 9.5 * dt || (p.y - from.y).abs() > 1.2 {
            return;
        }
        let closing = step.dot(flat(z.pos - from).normalize_or_zero()) / dt;
        let sample = if closing.abs() >= 1.55 {
            closing.signum()
        } else {
            0.
        };
        let id = self.actor_id(actor);
        let now = sight.seen_at;
        let known = &mut self.strategy.pace[z.ally as usize];
        known.retain(|x| (0.0..DECAY).contains(&(now - x.at)));
        if let Some(entry) = known.iter_mut().find(|x| x.observer == z.id && x.id == id) {
            // A dash gives each witness one sample. Its direction can be
            // opposite for teammates on either side of the same rival.
            if now - entry.at < SEPARATION {
                return;
            }
            entry.evidence = (entry.recent(now) * 0.78 + sample).clamp(-3., 3.);
            entry.at = now;
        } else if sample != 0. {
            known.push(Pace {
                observer: z.id,
                id,
                at: now,
                evidence: sample,
            });
        }
    }

    pub(crate) fn pace_bias(&self, z: &Enemy, sight: &Awareness, target: Option<Target>) -> f32 {
        let Some(actor @ (Target::Player | Target::Ally(_) | Target::Enemy(_))) = target else {
            return 0.;
        };
        if z.d.boss
            || sight.contact != target
            || sight.observed(self.time).is_none()
            || self.time - sight.seen_at > 0.4
            || !self.target_alive(actor)
        {
            return 0.;
        }
        let id = self.actor_id(actor);
        let Some(entry) = self.strategy.pace[z.ally as usize]
            .iter()
            .find(|e| e.observer == z.id && e.id == id)
        else {
            return 0.;
        };
        let signal = entry.recent(self.time);
        // A single dash cannot change the next engagement. Keep the
        // adjustment inside the kit's useful band, even for short weapons.
        let confidence = (signal.abs() - 1.05).clamp(0., 1.);
        signal.signum() * confidence * (z.d.range * 0.09).min(1.60)
    }
}
