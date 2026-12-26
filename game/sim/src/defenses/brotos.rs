//! Lira's first planting bursts immediately. A root expands the existing
//! pulse along the segment without granting the second pot a second attack.
use super::*;

impl Game {
    pub(crate) fn icebud_impact(&mut self, bud: &Defense) {
        self.burst(bud.center(), 18, bud.kind.color());
        self.defense_sound(bud, "ice", 0.8);
        let damage = if self.teams { 18. } else { 26. };
        self.chill_area(bud, None, ICEBUD_RADIUS, damage, 1.2);
    }

    // Deployment appends the second pot after the first. Copy the clock
    // after the first has acted, preserving the second's own growth age and
    // its remaining cooldown if the root breaks between two pulses.
    pub(super) fn follow_icebud(&mut self, i: usize) -> bool {
        let id = self.defenses[i].id;
        let Some([first, _]) = self
            .artifacts
            .gardens
            .iter()
            .find(|g| g.second == Some(id))
            .and_then(|g| self.garden_buds(g))
        else {
            return false;
        };
        let remaining = first.next_pulse - first.age;
        let since = first.pulse_age;
        let second = &mut self.defenses[i];
        second.next_pulse = second.age + remaining;
        second.pulse_age = since;
        true
    }

    pub(super) fn icebud_pulse(&mut self, d: &Defense) -> bool {
        let end = self
            .artifacts
            .gardens
            .iter()
            .find(|g| g.first == d.id)
            .and_then(|g| self.garden_buds(g))
            .map(|[_, second]| (second.id, second.pos));
        let damage = match (end.is_some(), self.teams) {
            (true, true) => 10.,
            (true, false) => 14.,
            (false, true) => 5.,
            (false, false) => 8.,
        };
        if !self.chill_area(d, end, ICEBUD_PULSE_RADIUS, damage, 0.65) {
            return false;
        }
        self.defense_sound(d, "ice", 0.48);
        true
    }

    fn chill_area(
        &mut self,
        d: &Defense,
        end: Option<(u64, Vec3)>,
        radius: f32,
        damage: f32,
        slow: f32,
    ) -> bool {
        let mut hit = false;
        for t in self.team_targets(!d.friendly) {
            if !self.exposed_target(t) {
                continue;
            }
            let feet = self.target_pos(t);
            // A segment has a single closest point, even in the overlap of
            // the two end caps. Ignore only the box of the emitting end.
            let (id, source) = if let Some((other, pos)) = end {
                let line = flat(pos - d.pos);
                let along = (flat(feet - d.pos).dot(line) / line.length_squared()).clamp(0., 1.);
                let emitter = if along > 0.5 { other } else { d.id };
                (emitter, d.pos.lerp(pos, along))
            } else {
                (d.id, d.pos)
            };
            let gap = source.distance_squared(feet);
            let origin = source + (d.center() - d.pos);
            if gap > radius * radius || !self.icebud_clear(id, origin, t, d.friendly) {
                continue;
            }
            // New cover can cut the root while both plants are still alive.
            // Give a shared target to the nearest visible pot in that case.
            if end.is_none()
                && self.defenses.iter().any(|other| {
                    other.kind == DefenseKind::Icebud
                        && other.id != d.id
                        && other.owner == d.owner
                        && other.friendly == d.friendly
                        && other.hp > 0.
                        && other.time > 0.
                        && (other.pos.distance_squared(feet), other.id) < (gap, d.id)
                        && self.icebud_clear(other.id, other.center(), t, other.friendly)
                })
            {
                continue;
            }
            let body = self.target_body(t);
            self.skill_damage(d.owner, d.friendly, t, damage, origin);
            self.garden_chill(t, slow);
            self.burst(body, 4, d.kind.color());
            hit = true;
        }
        hit
    }

    pub(crate) fn garden_chill(&mut self, t: Target, slow: f32) {
        if !self.exposed_target(t) {
            return;
        }
        let until = self.time + slow;
        let (speed, effects) = if t == Target::Player {
            (&mut self.player.slow, &mut self.player.conditions)
        } else {
            let z = self.bot_mut(t);
            (&mut z.slow, &mut z.conditions)
        };
        *speed = speed.max(slow);
        effects.ice_until = effects.ice_until.max(until);
    }

    fn icebud_clear(&self, id: u64, origin: Vec3, t: Target, friendly: bool) -> bool {
        let body = self.target_body(t);
        let low = Vec3::Y * 0.3;
        self.clear_from_defense(id, origin, body, 0.025)
            && self.clear_from_defense(id, origin, self.target_pos(t) + low, 0.025)
            && self.shield_crossing(origin, body, friendly).is_none()
    }
}
