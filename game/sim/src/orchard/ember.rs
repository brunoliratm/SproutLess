use super::*;

pub(super) const LIFE: f32 = 8.;
const LAY_TIME: f32 = 3.4;
const GAP: f32 = 0.70;
const MAX_SEEDS: usize = 40;
pub const EMBER_BURN: f32 = 2.55;
pub const EMBER_RADIUS: f32 = 0.80;
const PERIOD: f32 = 0.42;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmberSeed {
    pub pos: Vec3,
    pub laid: f32,
    pub ignite: Option<f32>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmberTrail {
    pub owner: u64,
    pub friendly: bool,
    pub age: f32,
    pub life: f32,
    pub seeds: Vec<EmberSeed>,
    pub tracking: bool,
    last: Vec3,
    next: f32,
}
impl EmberTrail {
    pub(super) fn valid(&self) -> bool {
        sane_pos(self.last)
            && sane_time(self.age)
            && sane_time(self.life)
            && sane_time(self.next)
            && self.seeds.len() <= MAX_SEEDS
            && self
                .seeds
                .iter()
                .all(|s| sane_pos(s.pos) && sane_time(s.laid) && s.ignite.is_none_or(sane_time))
    }
}

impl Game {
    pub(super) fn cast_ember(&mut self, actor: Target) {
        let owner = self.actor_id(actor);
        let friendly = self.target_friendly(actor);
        let pos = self.surface(self.target_pos(actor));
        self.orchard.embers.retain(|t| t.owner != owner);
        if self.orchard.embers.len() >= MAX_GROUPS {
            return;
        }
        let mut seeds = Vec::new();
        if self.world.can_stand_height(pos, 0.16, 0.24) {
            seeds.push(EmberSeed {
                pos,
                laid: 0.,
                ignite: None,
            });
        }
        self.orchard.embers.push(EmberTrail {
            owner,
            friendly,
            age: 0.,
            life: LIFE,
            seeds,
            tracking: true,
            last: pos,
            next: PERIOD,
        });
    }

    /// Fire propagates only from a seed touched by this owner's actual
    /// weapon cone. Newly blocked sections cannot transmit the ignition.
    pub(crate) fn orchard_ignite(
        &mut self,
        actor: Target,
        eye: Vec3,
        dir: Vec3,
        reach: f32,
        half_angle: f32,
    ) {
        let owner = self.actor_id(actor);
        let friendly = self.target_friendly(actor);
        let Some(index) = self.orchard.embers.iter().position(|t| {
            t.owner == owner
                && t.friendly == friendly
                && t.life > 0.
                && !t.seeds.iter().any(|s| s.ignite.is_some())
        }) else {
            return;
        };
        let trail = &self.orchard.embers[index];
        let direction = dir.normalize_or_zero();
        let touched = trail
            .seeds
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let at = s.pos + Vec3::Y * 0.13;
                let delta = at - eye;
                let gap = delta.length();
                (gap > 0.03
                    && gap <= reach
                    && delta.dot(direction) / gap >= (half_angle + (0.20 / gap).min(0.7)).cos()
                    && visible_segment(&self.world.obstacles, eye, at, 0.014))
                .then_some((i, gap))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        let Some(touch) = touched else { return };
        let mut spread = vec![(touch, 0.)];
        for side in [-1_i32, 1] {
            let mut current = touch;
            let mut elapsed = 0.;
            loop {
                let next = current as i32 + side;
                if next < 0 || next as usize >= trail.seeds.len() {
                    break;
                }
                let next = next as usize;
                let a = trail.seeds[current].pos + Vec3::Y * 0.16;
                let b = trail.seeds[next].pos + Vec3::Y * 0.16;
                if a.distance(b) > 1.45 || !visible_segment(&self.world.obstacles, a, b, 0.035) {
                    break;
                }
                elapsed += 0.10 + 0.065 * dist(a, b);
                spread.push((next, elapsed));
                current = next;
            }
        }
        let trail = &mut self.orchard.embers[index];
        trail.tracking = false;
        let mut last = 0.0_f32;
        for (i, delay) in spread {
            let ignition = trail.age + 0.14 + delay;
            trail.seeds[i].ignite = Some(ignition);
            last = last.max(delay);
        }
        trail.life = trail.life.max(last + 0.14 + EMBER_BURN + 0.38);
        let pos = trail.seeds[touch].pos;
        self.burst(pos + Vec3::Y * 0.15, 6, "#ffc85a");
    }

    pub(super) fn tick_embers(&mut self, dt: f32) {
        let trails = std::mem::take(&mut self.orchard.embers);
        for mut trail in trails {
            trail.age += dt;
            trail.life = (trail.life - dt).max(0.);
            trail.next = (trail.next - dt).max(0.);
            if trail.life <= 0. {
                continue;
            }
            let owner = self.orchard_actor(trail.owner, trail.friendly);
            if trail.tracking && trail.age <= LAY_TIME {
                if let Some(actor) = owner {
                    let pos = self.surface(self.target_pos(actor));
                    let in_air = self.target_pos(actor).y - pos.y > 0.42;
                    let delta = flat(pos - trail.last);
                    let length = delta.length();
                    // A teleport or long fall creates no fictional trail.
                    if length > 3.0 || in_air {
                        trail.last = pos;
                    } else if length >= GAP {
                        let steps = (length / GAP).floor().min(5.) as usize;
                        let direction = delta / length;
                        for _ in 0..steps {
                            let candidate = self.surface(trail.last + direction * GAP);
                            let from = trail.last + Vec3::Y * 0.16;
                            let to = candidate + Vec3::Y * 0.16;
                            if trail.seeds.len() >= MAX_SEEDS {
                                trail.tracking = false;
                                break;
                            }
                            if self.world.can_stand_height(candidate, 0.13, 0.24)
                                && (candidate.y - pos.y).abs() < 0.38
                                && visible_segment(&self.world.obstacles, from, to, 0.08)
                            {
                                trail.seeds.push(EmberSeed {
                                    pos: candidate,
                                    laid: trail.age,
                                    ignite: None,
                                });
                            }
                            trail.last = candidate;
                        }
                    }
                } else {
                    trail.tracking = false;
                }
            } else {
                trail.tracking = false;
            }
            // Once a seed's warning ends, animate the first burst exactly
            // once. No damage is applied during the warning.
            for seed in &trail.seeds {
                if seed
                    .ignite
                    .is_some_and(|at| trail.age >= at && trail.age - dt < at)
                {
                    self.burst(seed.pos + Vec3::Y * 0.24, 5, "#ff9a38");
                }
            }
            if trail.next <= 0. {
                trail.next = PERIOD;
                let burning: Vec<_> = trail
                    .seeds
                    .iter()
                    .filter(|s| {
                        s.ignite
                            .is_some_and(|at| trail.age >= at && trail.age < at + EMBER_BURN)
                    })
                    .collect();
                if !burning.is_empty() {
                    // Each victim is handled once per pulse regardless of how
                    // many adjacent patches overlap its footprint.
                    for victim in self.team_targets(!trail.friendly) {
                        if !self.target_alive(victim) || self.protected(victim) {
                            continue;
                        }
                        let pos = self.target_pos(victim);
                        let hit = burning.iter().find(|s| {
                            dist(pos, s.pos) <= EMBER_RADIUS
                                && (pos.y - s.pos.y).abs() <= 0.76
                                && self.orchard_visible(s.pos + Vec3::Y * 0.20, victim)
                        });
                        if let Some(s) = hit {
                            let amount = if self.teams { 8. } else { 13. };
                            self.skill_damage(trail.owner, trail.friendly, victim, amount, s.pos);
                            self.burst(pos + Vec3::Y * 0.20, 3, "#ff8b30");
                        }
                    }
                }
            }
            self.orchard.embers.push(trail);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchard::tests::{arena, hostile};

    #[test]
    fn only_a_real_visible_flame_ignites_and_overlapping_seeds_hit_once() {
        let mut g = arena("pimenta");
        let foe = hostile(&mut g, "marujo", Vec3::X * 1.05);
        let p = g.orchard_preview();
        g.orchard_cast(&p);
        g.player.pos = Vec3::X * 2.1;
        g.tick_orchard(0.25);
        assert!(g.orchard.embers[0].seeds.len() >= 3);
        let hp = g.bot(foe).hp;
        g.orchard_ignite(Target::Player, Vec3::Y, Vec3::Y, 12., 0.22);
        assert!(g.orchard.embers[0].seeds.iter().all(|s| s.ignite.is_none()));
        g.tick_orchard(0.5);
        assert_eq!(g.bot(foe).hp, hp);
        let eye = Vec3::new(2.1, 1.1, 0.);
        let dir = (Vec3::new(1.05, 0.12, 0.) - eye).normalize();
        g.orchard_ignite(Target::Player, eye, dir, 12., 0.22);
        assert!(g.orchard.embers[0].seeds.iter().any(|s| s.ignite.is_some()));
        g.tick_orchard(0.45);
        assert!(g.bot(foe).hp < hp && g.bot(foe).hp >= hp - 14.0);
    }
}
