//! Personal abilities that have a preparation or movement phase.
use crate::{space::*, *};

pub const MILHO_PREPARE: f32 = 0.75;
const MILHO_RELEASE: f32 = MILHO_PREPARE - 0.35;
const MILHO_ROOTED_DAMAGE: f32 = 0.55;
pub const MILHO_RADIUS: f32 = 5.;
pub const MILHO_AFTER: f32 = 3.;
pub(crate) const MILHO_SPLASH: f32 = 2.45;
pub const ORCHID_WINDOW: f32 = 4.5;
pub(crate) const ORCHID_LAUNCH: f32 = 12.;
pub(crate) const ORCHID_FALL: f32 = 2.;
pub const TOW_SECONDS: f32 = 0.6;
pub(crate) const TOW_SPEED: f32 = 12.;

pub(crate) fn pop_received(kind: &str, prepare: f32) -> f32 {
    if kind == "milho" && prepare > 0. {
        MILHO_ROOTED_DAMAGE
    } else {
        1.
    }
}

impl Game {
    /// Active personal action, shared by the first/third-person transition.
    pub fn ability_camera(&self) -> bool {
        let p = &self.player;
        p.hp > 0.
            && p.down <= 0.
            && self.over.is_none()
            && match self.hero.id.as_str() {
                "orquidea" => p.glide > 0.,
                "milho" => p.stance.active() || p.pop_prepare > 0.,
                "dioneia" => p.stance.active(),
                "mergulhador" => self.cable_point().is_some(),
                "ferreiro" => self.vanguard.rushes.iter().any(|q| {
                    q.owner == 0 && q.phase != vanguard::ForgePhase::Recover
                }),
                _ => false,
            }
    }

    /// Cable identity is shared by the owner and its observers. A normal
    /// harpoon shot uses the same launcher but never starts a tether.
    pub(crate) fn cable_shot(
        &mut self,
        actor: Target,
        victim: Option<Target>,
        anchor: Vec3,
        seconds: f32,
        color: &str,
    ) {
        let from = if actor == Target::Player {
            self.eye()
        } else {
            self.bot(actor).center()
        };
        let style = if victim.is_some() { "tether_pull" } else { "tether_wall" };
        self.emit("beam", Event {
            duration: seconds,
            id: victim.map_or(0, |t| self.actor_id(t)),
            gun: actor == Target::Player && victim.is_some(),
            ..Event::ray(from, anchor, style, color, Some(self.actor_id(actor)))
        });
    }

    /// Both forms of the diver's cable end at a world-space contact.
    pub fn cable_point(&self) -> Option<Vec3> {
        let p = &self.player;
        if self.hero.id != "mergulhador" || p.hp <= 0. || p.down > 0. || self.over.is_some() {
            return None;
        }
        if p.tow_left > 0. && p.tow_target.is_some() {
            return p.tow_anchor;
        }
        if p.pull_left > 0. {
            return self
                .enemies
                .iter()
                .find(|z| Some(z.id) == p.pull_target && z.valid() && !z.hidden())
                .map(Enemy::center);
        }
        None
    }

    pub(crate) fn release_cable(&mut self, actor: Target) {
        if actor == Target::Player {
            self.player.clear_cable();
            self.player.next_shot = self.player.next_shot.max(0.12);
        } else {
            let z = self.bot_mut(actor);
            z.tow_target = None;
            z.tow_left = 0.;
            z.cd = z.cd.max(0.12);
            z.repath = 0.;
        }
    }

    pub fn cable_remaining(&self) -> f32 {
        if self.cable_point().is_some() {
            self.player.tow_left.max(self.player.pull_left)
        } else {
            0.
        }
    }

    /// Both the simulation and renderer must account for the same wall,
    /// ceiling and arena limits when aiming over the sentry's shoulder.
    pub fn shoulder_arm(
        &self,
        ray: Vec3,
        blend: f32,
        recovery: f32,
        safe_shot: Option<Vec3>,
    ) -> f32 {
        let eye = self.eye();
        let mut limit = blend;
        for (value, velocity, half) in [
            (eye.x, ray.x, self.world.half[0]),
            (eye.z, ray.z, self.world.half[1]),
        ] {
            if velocity.abs() > 0.0001 {
                limit = limit.min((half - 0.19 - value * velocity.signum()) / velocity.abs());
            }
        }
        let boxes = &self.world.obstacles;
        let reach = space::wall_distance(
            boxes,
            eye,
            ray.normalize(),
            limit.max(0.) * ray.length(),
            0.19,
        );
        limit = limit.min((reach - 0.025).max(0.) / ray.length()).max(0.);
        let focus = self.player.pos + Vec3::Y * 1.03;
        let visible = |t: f32| {
            let at = eye + ray * t;
            space::visible_segment(boxes, focus, at, 0.055)
                && safe_shot.is_none_or(|shot| space::visible_segment(boxes, shot, at, 0.))
        };
        // Retraction must precede rendering. Recover the arm gently once
        // it clears, and check the actual intermediate position too.
        limit = limit.min(recovery);
        if !visible(limit) {
            let mut free = 0.;
            for _ in 0..9 {
                let mid = (free + limit) * 0.5;
                if visible(mid) {
                    free = mid;
                } else {
                    limit = mid;
                }
            }
            limit = free;
        }
        limit
    }

    /// Nominal, unscattered primary ray contact for the third-person reticle.
    /// Uses the same obstacle and body trace as these heroes' hitscan weapon.
    pub fn ability_aim_point(&self) -> Vec3 {
        let eye = self.eye();
        let dir = if self.sentry_view() {
            self.sentry_bore()
        } else {
            self.forward()
        };
        self.sight_contact(eye, dir, 0.012)
    }

    pub(crate) fn sight_contact(&self, eye: Vec3, dir: Vec3, wall_gap: f32) -> Vec3 {
        let max_range = ballistics::range(&self.hero.id).limit;
        let limit = wall_distance(&self.world.obstacles, eye, dir, max_range, 0.);
        let buffer = if self.hero.id == "mergulhador" {
            0.048
        } else {
            0.016
        };
        let block = self.shot_block(eye, dir, limit, buffer, true);
        let limit = block.map_or(limit, |(d, _)| d);
        let stop = if block.is_some() {
            limit
        } else {
            (limit - wall_gap).max(0.)
        };
        let hits = self.body_hits(eye, dir, limit, buffer);
        // The reticle must not give away an invisible adversary's position.
        let distance = hits
            .iter()
            .find(|h| !self.enemies[h.0].hidden())
            .map_or(stop, |h| h.1);
        eye + dir * distance
    }

    /// A cable shouldn't carry its owner straight through a body.
    pub(crate) fn tow_clear(
        &self,
        actor: Target,
        from: Vec3,
        to: Vec3,
        radius: f32,
        height: f32,
    ) -> bool {
        let delta = flat(to - from);
        self.team_targets(true)
            .into_iter()
            .chain(self.team_targets(false))
            .all(|t| {
                if t == actor || !self.target_alive(t) {
                    return true;
                }
                let body = self.target_pos(t);
                let (r, h) = if t == Target::Player {
                    (PLAYER_RADIUS, 1.8)
                } else {
                    let a = self.bot(t);
                    (a.d.radius, a.d.height)
                };
                if from.y >= body.y + h
                    || from.y + height <= body.y
                    || (t != Target::Player && !self.bot(t).valid())
                {
                    return true;
                }
                let t = if delta.length_squared() > 0.0001 {
                    (flat(body - from).dot(delta) / delta.length_squared()).clamp(0., 1.)
                } else {
                    0.
                };
                dist(body, from + delta * t) >= r + radius - 0.06
            })
    }

    /// Look for an actual wall within reach behind or beside the sniper.
    pub(crate) fn bot_cable(&self, actor: Target, threat: Vec3) -> Option<tide::Tide> {
        let z = self.bot(actor);
        if !z.grounded() {
            return None;
        }
        let away = flat(z.pos - threat).normalize_or_zero();
        let side = Vec3::new(away.z, 0., -away.x);
        let eye = z.pos + Vec3::Y * (z.d.height * 0.81);
        for direction in [
            away,
            (away + side).normalize_or_zero(),
            (away - side).normalize_or_zero(),
            side,
            -side,
        ] {
            if direction == Vec3::ZERO {
                continue;
            }
            let limit = wall_distance(&self.world.obstacles, eye, direction, 14., 0.);
            if limit >= 13.99 { continue; }
            let Some((plan,_)) = self.tide_path(actor, eye + direction * limit) else {
                continue;
            };
            let end = plan.end();
            if dist(end, threat) > dist(z.pos, threat) + 1.
                && !self.hazard_at(end, z.d.radius, z.ally) {
                return Some(plan);
            }
        }
        None
    }

    /// Both sides commit to the same fixed, visible circle. Mark the exact
    /// ground point explicitly, because the NPC windup belongs to its gun.
    pub(crate) fn start_pop(&mut self, actor: Target) {
        let origin = self.target_pos(actor);
        if actor == Target::Player {
            self.player.pop_prepare = MILHO_PREPARE;
            self.player.pop_origin = origin;
            self.player.burst = 0;
            self.player.sprint = 0.;
            self.sound("danger", 0.8);
        } else {
            let a = self.bot_mut(actor);
            a.pop_prepare = MILHO_PREPARE;
            a.pop_origin = origin;
            a.wind = 0.;
            a.volley = 0;
            a.shot_target = None;
            a.velocity = Vec3::ZERO;
            self.npc_sound(actor, "danger", 0.8, Some(origin));
        }
        self.ring(origin + Vec3::Y * 0.08, MILHO_RADIUS, "#ffd25e");
    }

    fn first_pop(&mut self, actor: Target, origin: Vec3) {
        self.burst(origin + Vec3::Y * 0.88, 6, "#ffef95");
        if actor == Target::Player {
            self.sound("ready", 0.42);
        } else {
            self.npc_sound(actor, "danger", 0.46, Some(origin));
        }
    }

    fn pop_burst(&mut self, caster: Target, origin: Vec3) {
        let radius = MILHO_RADIUS;
        let friendly = self.target_friendly(caster);
        let damage = (if self.teams { 84. } else { 120. })
            * if caster == Target::Player {
                self.player.damage
            } else {
                1.
            };
        let center = origin + Vec3::Y * 0.8;
        self.emit(
            "explosion",
            Event {
                pos: center,
                r: radius,
                color: "#ffdf65".into(),
                ..Default::default()
            },
        );
        self.burst(center, 28, "#ffe153");
        if caster == Target::Player {
            self.player.bonus_time = MILHO_AFTER;
            self.sound("power", 1.);
        } else {
            self.bot_mut(caster).bonus_time = MILHO_AFTER;
            self.npc_sound(caster, "npc_power", 0.95, Some(center));
        }
        for foe in self.team_targets(!friendly) {
            if !self.target_alive(foe) || self.protected(foe) {
                continue;
            }
            let body = self.target_pos(foe);
            let height = self.target_hit_height(foe);
            let distance = center.distance(body + Vec3::Y * (center.y - body.y).clamp(0., height));
            if distance > radius
                || !visible_segment(&self.world.obstacles, center, self.target_body(foe), 0.025)
            {
                continue;
            }
            let amount = damage * (1. - 0.62 * distance / radius);
            self.skill_damage(self.actor_id(caster), friendly, foe, amount, center);
            if self.target_alive(foe) && self.result_left <= 0. {
                self.push_target(foe, origin, 2.75);
            }
        }
        // Trace attacks before damaging destructible cover: a broken wall
        // cannot retroactively expose a rival to this same explosion.
        self.blast_cover(center, radius, damage, friendly);
    }

    pub(crate) fn tick_player_pop(&mut self, dt: f32) {
        if self.player.pop_prepare <= 0. {
            return;
        }
        let origin = self.player.pop_origin;
        if !self.player.grounded
            || self.player.hp <= 0.
            || self.player.pos.distance(origin) > 0.30
            || self.sheltered(self.player.pos, true)
        {
            self.player.pop_prepare = 0.;
            self.tip("Enraizamento cancelado.");
            return;
        }
        let left = self.player.pop_prepare;
        self.player.pop_prepare = (left - dt).max(0.);
        if left > MILHO_RELEASE && self.player.pop_prepare <= MILHO_RELEASE {
            self.first_pop(Target::Player, origin);
        }
        if self.player.pop_prepare == 0. {
            self.pop_burst(Target::Player, origin);
        }
    }

    /// Returns whether the bot's action was consumed by preparation. An
    /// interrupt ends the charge immediately, without refunding the ability.
    pub(crate) fn tick_bot_pop(&mut self, actor: Target, dt: f32) -> bool {
        let z = self.bot(actor);
        if z.pop_prepare <= 0. {
            return false;
        }
        let origin = z.pop_origin;
        if z.hp <= 0.
            || z.frozen > 0.
            || !z.grounded()
            || z.pos.distance(origin) > 0.30
        {
            self.bot_mut(actor).pop_prepare = 0.;
            self.bot_mut(actor).repath = 0.;
            return false;
        }
        if z.pop_prepare > MILHO_RELEASE && z.pop_prepare - dt <= MILHO_RELEASE {
            self.first_pop(actor, origin);
        }
        let a = self.bot_mut(actor);
        a.pop_prepare = (a.pop_prepare - dt).max(0.);
        a.velocity = Vec3::ZERO;
        if a.pop_prepare == 0. {
            self.pop_burst(actor, origin);
            self.bot_mut(actor).repath = 0.;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aid::tests::{add_bot, team_arena};

    #[test]
    fn corn_reticle_stops_at_a_raised_enemy_shield() {
        let mut g = team_arena();
        g.hero = data().plants.iter().find(|h| h.id == "milho").unwrap();
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        g.plant_corn(Target::Player);
        g.player.stance.blend = 1.;
        let guard = add_bot(&mut g, "ferreiro", false, Vec3::NEG_Z * 6.);
        let body = g.ability_aim_point();
        g.set_shield(guard, true);
        let shield = g.hand_shield(g.bot(guard).id, false).unwrap().center();
        let aim = g.ability_aim_point();
        assert!((aim.z - shield.z).abs() < 0.001);
        assert!(aim.z > body.z);
        g.set_shield(guard, false);
        assert_eq!(g.ability_aim_point(), body);
    }

    #[test]
    fn rooted_corn_reduces_damage_on_all_three_paths_only_until_release() {
        let mut g = team_arena();
        g.hero = data().plants.iter().find(|h| h.id == "milho").unwrap();
        g.player.pos = Vec3::ZERO;
        g.player.spawn_protection = 0.;
        g.player.invulnerable = 0.;
        g.player.hp = g.hero.hp;
        g.player.hp_max = g.hero.hp;
        let source = Vec3::Z * 8.;
        let full = |g: &mut Game| {
            let before = g.player.hp;
            g.harm(Target::Player, 20., source, false);
            before - g.player.hp
        };
        let normal = full(&mut g);
        g.player.hp = g.player.hp_max;
        g.player.surge.charge = 100.;
        g.player_surge();
        assert_eq!(g.player.pop_prepare, MILHO_PREPARE);
        assert!(g.ability_camera());
        assert!((full(&mut g) - normal * MILHO_ROOTED_DAMAGE).abs() < 0.001);
        g.player.hp = g.player.hp_max;
        g.tick_player_pop(MILHO_PREPARE);
        assert!(!g.ability_camera());
        assert_eq!(g.player.power_cd, 0.);
        assert!((full(&mut g) - normal).abs() < 0.001);

        let ally = add_bot(&mut g, "milho", true, Vec3::X * 3.);
        let allied_damage = |g: &mut Game| {
            let before = g.bot(ally).hp;
            g.bot_damage(ally, 20., source, false);
            before - g.bot(ally).hp
        };
        let normal = allied_damage(&mut g);
        g.start_pop(ally);
        assert!((allied_damage(&mut g) - normal * MILHO_ROOTED_DAMAGE).abs() < 0.001);
        g.bot_mut(ally).frozen = 0.4;
        assert!(!g.tick_bot_pop(ally, 0.02));
        assert!((allied_damage(&mut g) - normal).abs() < 0.001);

        // The opposing corn is available as a plant when the human plays a zombie.
        let _ = add_bot(&mut g, "milho", true, Vec3::NEG_X * 6.);
        let mut corn = g.allies.pop().unwrap();
        corn.ally = false;
        g.enemies.push(corn);
        let i = g.enemies.len() - 1;
        let normal = g.hit(i, 20., false, "gun");
        let enemy = Target::Enemy(i);
        g.start_pop(enemy);
        assert!((g.hit(i, 20., false, "gun") - normal * MILHO_ROOTED_DAMAGE).abs() < 0.001);
        assert!(g.tick_bot_pop(enemy, MILHO_PREPARE));
        assert_eq!(g.bot(enemy).pop_prepare, 0.);
        assert!(g.bot(enemy).bonus_time > 0.);
        assert!((g.hit(i, 20., false, "gun") - normal).abs() < 0.001);
    }
}
