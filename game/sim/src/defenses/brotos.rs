//! An isolated icebud retains one weak, local pulse after its root breaks.
use super::*;

impl Game {
    pub(super) fn icebud_pulse(&mut self, d: &Defense) -> bool {
        // An intact pair chills the crossing via the low root. Its two
        // pots never add independent damage on top of that effect.
        if self.icebud_linked(d.id) {
            return false;
        }
        let mut targets = self.team_targets(!d.friendly);
        let origin = d.center();
        let radius = 2.15;
        targets.retain(|&t| {
            let at = self.target_body(t);
            self.exposed_target(t)
                && origin.distance_squared(at) <= radius * radius
                && self.clear_from_defense(d.id, origin, at, 0.025)
                // A broken pair separated by new cover can have two isolated
                // pots. Assign each victim to its nearest visible pot.
                && !self.defenses.iter().any(|other| {
                    other.id != d.id && other.kind == DefenseKind::Icebud
                        && other.owner == d.owner && other.friendly == d.friendly
                        && other.hp > 0. && other.time > 0.
                        && !self.icebud_linked(other.id)
                        && self.clear_from_defense(other.id, other.center(), at, 0.025)
                        && (other.center().distance_squared(at), other.id)
                            < (origin.distance_squared(at), d.id)
                })
        });
        if targets.is_empty() {
            return false;
        }
        targets.sort_by(|&a, &b| {
            origin
                .distance_squared(self.target_body(a))
                .total_cmp(&origin.distance_squared(self.target_body(b)))
        });
        let tone = d.kind.color();
        for t in targets.into_iter().take(2) {
            let at = self.target_body(t);
            self.skill_damage(
                d.owner,
                d.friendly,
                t,
                if self.teams { 5. } else { 8. },
                origin,
            );
            self.status_target(t, 0.65, 0.);
            self.beam(origin, at, "spark", tone, false);
            self.burst(at, 4, tone);
        }
        self.ring(d.pos + Vec3::Y * 0.16, radius, tone);
        self.emit(
            "sound",
            Event {
                id: d.id,
                name: "npc_gun".into(),
                pos: origin,
                style: "lirio".into(),
                source: "world".into(),
                volume: 0.48,
                ..Default::default()
            },
        );
        true
    }
}
