//! Timestamps describe the cause of an existing combat effect. They are
//! presentation state, not another source of damage or movement penalties.
use super::*;

pub const SLIP_TIME: f32 = 0.76;

#[derive(Debug, Copy, Clone, Default, Serialize, Deserialize)]
pub struct Conditions {
    pub pollen_until: f32,
    pub ice_until: f32,
    // Only the host resolves Nival's second hit. Other ice effects can
    // extend the movement cue without extending this mark.
    #[serde(skip)]
    pub(super) frost_until: f32,
    pub peel_until: f32,
    pub slip_until: f32,
    pub burn_until: f32,
    pub acid_until: f32,
    pub crown_acid_until: f32,
}

impl Conditions {
    pub(super) fn valid(&self, now: f32) -> bool {
        [
            self.pollen_until,
            self.ice_until,
            self.peel_until,
            self.slip_until,
            self.burn_until,
            self.acid_until,
            self.crown_acid_until,
        ]
        .into_iter()
        .all(|t| (0. ..=now + 8.).contains(&t))
    }

    pub(super) fn clear_movement(&mut self) {
        self.pollen_until = 0.;
        self.ice_until = 0.;
        self.frost_until = 0.;
        self.peel_until = 0.;
        self.slip_until = 0.;
    }

    pub(super) fn peel(&mut self, now: f32, duration: f32, stumble: bool) {
        self.peel_until = self.peel_until.max(now + duration);
        // Repeated damage ticks and overlapping banana patches must not
        // replay the fall while someone is getting back up.
        if stumble && (self.slip_until == 0. || now >= self.slip_until + 2.14) {
            self.slip_until = now + SLIP_TIME;
        }
    }

    /// Hit the ground on the soft thump at 250 ms, then push back up.
    pub fn slip(&self, now: f32) -> f32 {
        let left = self.slip_until - now;
        if left <= 0. {
            return 0.;
        }
        let t = ((SLIP_TIME - left) / 0.25).min(left / 0.42).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }
}

impl Enemy {
    pub(super) fn step_on_peel(&mut self, now: f32, duration: f32, stun: f32, human: bool) {
        self.slow = self.slow.max(duration);
        let moving = self.moving > 0.05 && self.grounded();
        // Only AI loses control. Player falls use the same presentation
        // timer on both PCs, regardless of the proxy's previous stun.
        if moving && !human && self.frozen <= 0. {
            self.ground_stun(now, stun);
        }
        self.conditions
            .peel(now, duration, moving && (human || self.frozen > 0.));
    }
}

impl Game {
    pub(super) fn clear_slow(&mut self, t: Target) {
        if t == Target::Player {
            self.player.slow = 0.;
            self.player.frost = 0;
            self.player.conditions.clear_movement();
        } else {
            let z = self.bot_mut(t);
            z.slow = 0.;
            z.frost = 0;
            z.conditions.clear_movement();
        }
    }

    /// A human hit through their LAN body receives the cue on their own
    /// perspective update. A retransmitted snapshot cannot replay the sound.
    pub(super) fn slip_cue(&mut self) {
        let until = self.player.conditions.slip_until;
        if until > self.time && until != self.player.heard_slip {
            self.player.heard_slip = until;
            self.sound("slip", 0.85);
        }
    }

    pub(super) fn bot_peel_hit(&mut self, target: Target) {
        if !self.target_alive(target) || self.protected(target) {
            return;
        }
        let now = self.time;
        if target == Target::Player {
            let p = &mut self.player;
            p.slow = p.slow.max(0.30);
            p.conditions
                .peel(now, 0.30, p.grounded && p.move_amount > 0.05);
        } else if matches!(target, Target::Ally(_) | Target::Enemy(_)) {
            let human = self.is_partner(target);
            self.bot_mut(target).step_on_peel(now, 0.30, 0.28, human);
        }
    }
}
