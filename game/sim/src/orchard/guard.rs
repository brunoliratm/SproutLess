use super::*;

const DURATION: f32 = 8.;
const REACH: f32 = 11.;
pub const CLOUD_RADIUS: f32 = 2.25;
const CLOUD_LIFE: f32 = 2.5;
const ABSORB_MAX: f32 = 40.;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OnionGuard {
    pub owner: u64,
    pub friendly: bool,
    pub target: Recipient,
    pub pos: Vec3,
    pub radius: f32,
    pub height: f32,
    pub age: f32,
    pub life: f32,
    pub layers: u8,
    pub flash: f32,
}
impl OnionGuard {
    pub(super) fn valid(&self) -> bool {
        sane_pos(self.pos)
            && sane_time(self.age)
            && sane_time(self.life)
            && sane_time(self.flash)
            && self.layers <= 2
            && self.radius.is_finite()
            && (0.1..=3.).contains(&self.radius)
            && self.height.is_finite()
            && (0.3..=5.).contains(&self.height)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WeakCloud {
    pub owner: u64,
    pub friendly: bool,
    pub pos: Vec3,
    pub age: f32,
    pub life: f32,
    pub(super) affected: Vec<Recipient>,
}
impl WeakCloud {
    pub(super) fn valid(&self) -> bool {
        sane_pos(self.pos)
            && sane_time(self.age)
            && sane_time(self.life)
            && self.affected.len() <= 128
    }
}

impl Game {
    pub(super) fn guard_recipient(&self, actor: Target) -> Target {
        let friendly = self.target_friendly(actor);
        let pos = self.target_pos(actor);
        let from = self.target_body(actor);
        let mut best = None;
        for t in self.team_targets(friendly) {
            if t == actor
                || !self.target_alive(t)
                || dist(pos, self.target_pos(t)) > REACH
                || !self.orchard_visible(from, t)
                || self
                    .orchard
                    .guards
                    .iter()
                    .any(|g| g.target == self.orchard_key(t) && g.layers > 0)
            {
                continue;
            }
            let score = if actor == Target::Player {
                let delta = self.target_body(t) - self.eye();
                let aim = self.forward().dot(delta.normalize_or_zero());
                let radius = self.bot(t).d.radius + 0.21;
                if aim < 0. || delta.length() * (1. - aim * aim).max(0.).sqrt() > radius {
                    continue;
                }
                // A targeted teammate is enough even before it takes damage.
                2.0 - dist(pos, self.target_pos(t)) * 0.025
            } else {
                let (hp, max) = self.target_health(t);
                let advancing = if t == Target::Player {
                    self.player.velocity.length() > 2.
                } else {
                    let z = self.bot(t);
                    matches!(z.tactic, Tactic::Attack | Tactic::Capture) || z.running > 0.25
                };
                let danger = f32::from(self.recently_hurt(t, 1.5)) * 0.28;
                (1. - hp / max.max(1.)).max(0.) + f32::from(advancing) * 0.40 + danger
                    - dist(pos, self.target_pos(t)) * 0.026
            };
            if score > best.map_or(0.15, |(_, best)| best) {
                best = Some((t, score));
            }
        }
        best.map_or(actor, |(t, _)| t)
    }

    pub(super) fn guard_preview(&self) -> PowerPreview {
        let target = self.guard_recipient(Target::Player);
        let mut p = PowerPreview::new(
            self.target_pos(target),
            0.,
            DURATION,
            "camadas",
            target == Target::Player,
        );
        p.secondary_radius = CLOUD_RADIUS;
        p.centers.push(self.target_pos(target));
        p
    }

    pub(super) fn cast_guard(&mut self, actor: Target) {
        let owner = self.actor_id(actor);
        let friendly = self.target_friendly(actor);
        let target = self.guard_recipient(actor);
        let key = self.orchard_key(target);
        let pos = self.target_pos(target);
        let (radius, height) = if target == Target::Player {
            (0.57, 1.8)
        } else {
            let z = self.bot(target);
            (z.d.radius.max(0.48), z.d.height)
        };
        self.orchard
            .guards
            .retain(|g| g.owner != owner && g.target != key);
        if self.orchard.guards.len() >= MAX_GROUPS {
            return;
        }
        self.orchard.guards.push(OnionGuard {
            owner,
            friendly,
            target: key,
            pos,
            radius,
            height,
            age: 0.,
            life: DURATION,
            layers: 2,
            flash: 0.,
        });
    }

    pub(super) fn guard_ready(&self, owner: u64) -> bool {
        self.orchard
            .guards
            .iter()
            .any(|g| g.owner == owner && g.life > 0. && g.layers == 1)
    }

    /// Two independent impacts, each mitigating only a capped share.
    /// Applies before the normal shield pool and never consumes a layer
    /// for a rejected/zero-damage hit.
    pub(crate) fn orchard_absorb(&mut self, victim: Target, damage: f32) -> f32 {
        if !damage.is_finite() || damage <= 0.001 {
            return damage.max(0.);
        }
        let target = self.orchard_key(victim);
        let Some(index) = self
            .orchard
            .guards
            .iter()
            .position(|g| g.target == target && g.life > 0. && g.layers > 0)
        else {
            return damage;
        };
        let guard = &mut self.orchard.guards[index];
        guard.layers -= 1;
        guard.flash = 0.27;
        if guard.layers == 0 {
            guard.life = guard.life.min(0.27);
        }
        let owner = guard.owner;
        let friendly = guard.friendly;
        let absorbed = (damage * 0.66).min(ABSORB_MAX);
        if let Some(caster) = self.orchard_actor(owner, friendly) {
            self.score_support(caster, victim, absorbed);
            if caster != victim {
                self.credit_human_assistance(caster, absorbed);
            }
        }
        self.burst(self.target_body(victim), 7, "#e0b2f4");
        damage - absorbed
    }

    pub(super) fn release_guard(&mut self, actor: Target) {
        let owner = self.actor_id(actor);
        let Some(index) = self
            .orchard
            .guards
            .iter()
            .position(|g| g.owner == owner && g.layers == 1 && g.life > 0.)
        else {
            return;
        };
        let guard = self.orchard.guards[index].clone();
        let Some(target) = self.orchard_target(guard.target, guard.friendly) else {
            return;
        };
        let pos = self.target_pos(target);
        self.world_sound(pos + Vec3::Y * 0.7, "snap", 0.77);
        self.orchard.guards[index].layers = 0;
        self.orchard.guards[index].life = 0.25;
        self.orchard.guards[index].flash = 0.25;
        if self.orchard.clouds.len() < MAX_GROUPS {
            self.orchard.clouds.push(WeakCloud {
                owner,
                friendly: guard.friendly,
                pos,
                age: 0.,
                life: CLOUD_LIFE,
                affected: Vec::new(),
            });
        }
        self.burst(pos + Vec3::Y * 0.75, 14, "#c8a0e7");
        self.orchard_commit_pose(actor);
    }

    fn shield_value(&self, victim: Target) -> f32 {
        if victim == Target::Player {
            self.player.shield
        } else {
            self.bot(victim).shield
        }
    }

    pub(super) fn tick_guards(&mut self, dt: f32) {
        let mut release = Vec::new();
        for i in 0..self.orchard.guards.len() {
            let g = self.orchard.guards[i].clone();
            let Some(target) = self.orchard_target(g.target, g.friendly) else {
                self.orchard.guards[i].life = 0.;
                continue;
            };
            let pos = self.target_pos(target);
            let guard = &mut self.orchard.guards[i];
            guard.pos = pos;
            guard.age += dt;
            guard.life = (guard.life - dt).max(0.);
            guard.flash = (guard.flash - dt).max(0.);
            if g.layers == 1 && g.age > 0.65 {
                if let Some(actor) = self.orchard_actor(g.owner, g.friendly) {
                    if actor != Target::Player && !self.is_partner(actor) {
                        let opportunity = self.team_targets(!g.friendly).into_iter().any(|t| {
                            self.target_alive(t)
                                && dist(pos, self.target_pos(t)) <= CLOUD_RADIUS + 0.2
                                && self.shield_value(t) > 9.
                                && self.orchard_visible(pos + Vec3::Y * 0.65, t)
                        });
                        if opportunity {
                            release.push(actor);
                        }
                    }
                }
            }
        }
        for actor in release {
            self.release_guard(actor);
        }
        self.orchard.guards.retain(|g| g.life > 0.);

        let clouds = std::mem::take(&mut self.orchard.clouds);
        for mut c in clouds {
            c.age += dt;
            c.life = (c.life - dt).max(0.);
            if c.life <= 0. {
                continue;
            }
            let reach = CLOUD_RADIUS * (c.age / 0.30).clamp(0., 1.);
            for victim in self.team_targets(!c.friendly) {
                if !self.target_alive(victim) || self.protected(victim) || c.affected.len() >= 128 {
                    continue;
                }
                let key = self.orchard_key(victim);
                if c.affected.contains(&key)
                    || dist(c.pos, self.target_pos(victim)) > reach
                    || (c.pos.y - self.target_pos(victim).y).abs() > 1.4
                    || !self.orchard_visible(c.pos + Vec3::Y * 0.6, victim)
                {
                    continue;
                }
                let shield = self.shield_value(victim);
                if shield <= 0. {
                    continue;
                }
                let loss = shield.min(32. + shield * 0.20);
                if victim == Target::Player {
                    self.player.shield = (shield - loss).max(0.);
                } else {
                    self.bot_mut(victim).shield = (shield - loss).max(0.);
                }
                c.affected.push(key);
                self.burst(self.target_body(victim), 9, "#cdaeef");
            }
            self.orchard.clouds.push(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchard::tests::{arena, hostile};

    #[test]
    fn capped_layers_consume_separately_and_last_one_breaks_nearby_shield() {
        let mut g = arena("cebola");
        let foe = hostile(&mut g, "marujo", Vec3::NEG_Z * 1.4);
        g.bot_mut(foe).shield = 50.;
        let p = g.orchard_preview();
        g.orchard_cast(&p);
        assert_eq!(g.orchard.guards[0].layers, 2);
        assert!(g.orchard_repeat().is_none());
        assert_eq!(g.orchard_absorb(Target::Player, 100.), 60.);
        assert_eq!(g.orchard.guards[0].layers, 1);
        assert_eq!(g.orchard_repeat(), Some("Estourar última camada"));
        g.repeat_orchard();
        g.tick_orchard(0.32);
        assert!(g.bot(foe).shield < 50.);
        assert_eq!(g.orchard_absorb(Target::Player, 10.), 10.);
        assert!(g.orchard_repeat().is_none());
    }
}
