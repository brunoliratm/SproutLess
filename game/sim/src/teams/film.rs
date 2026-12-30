//! Debug-only direction for team footage. Actors keep the real attack,
//! projectile, damage, recoil, and objective ticks; only decisions are scripted.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cue {
    mark: Vec3,
    stride: Vec3,
    remaining: f32,
    focus: Target,
    fire: bool,
    initial: bool,
}

// Slot zero is the camera player's body. Other slots are in roster order.
fn slot(i: usize) -> Target {
    match i {
        0 => Target::Player,
        1..=3 => Target::Ally(i - 1),
        4..=7 => Target::Enemy(i - 4),
        _ => panic!("invalid film slot"),
    }
}

impl Game {
    // Give a training target a path past the trap. Normal movement
    // and the wire's swept crossing test determine when the alert fires.
    pub fn film_approach(&mut self, index: usize) {
        self.mission.moving = true;
        let actor = &mut self.enemies[index];
        actor.plan = Some(self.player.pos);
        actor.repath = 6.;
        actor.tactic = Tactic::Investigate;
    }

    // A training target normally holds fire. Give it a shot on cue so
    // shields and counters can be exercised through real projectile hits.
    pub fn film_countershot(&mut self, index: usize) {
        let foe = if self.allies.is_empty() { Target::Player } else { Target::Ally(0) };
        let aim = self.target_body(foe);
        let actor = &mut self.enemies[index];
        let heading = aim - actor.pos;
        actor.angle = heading.x.atan2(heading.z);
        actor.last_aim = aim;
        actor.shot_target = Some(foe);
        self.fire_bot(Target::Enemy(index));
    }

    pub fn film_cast(&mut self, cast: [&str; 7]) {
        for (i, id) in cast.into_iter().enumerate() {
            let ally = i < 3;
            let roster = if ally != self.undead {
                &data().plants
            } else {
                &data().fighters
            };
            let hero = roster.iter().find(|h| h.id == id).unwrap();
            let target = slot(i + 1);
            let mut actor = self.squad_member(hero, ally, self.bot(target).squad);
            actor.hp = actor.hp_max;
            actor.ability = 60.;
            actor.repath = 60.;
            *self.bot_mut(target) = actor;
        }
    }

    /// The first mark is a spawn. Later marks describe the scripted path,
    /// not the body position after knockback, pulls or slows.
    pub fn film_mark(&mut self, i: usize, goal: Vec3, dt: f32, target: usize, fire: bool) {
        let actor = self.bot_mut(slot(i));
        let previous = if dt == 0. {
            actor.pos = goal;
            actor.velocity = Vec3::ZERO;
            goal
        } else {
            actor.motion.film.map_or(actor.pos, |cue| cue.mark)
        };
        actor.motion.film = Some(Cue {
            mark: goal,
            stride: goal - previous,
            remaining: dt,
            focus: slot(target),
            fire,
            initial: dt == 0.,
        });
    }

    pub(super) fn advance_cast(&mut self, dt: f32) {
        // Solve all positions before acquiring targets. Each camera frame can
        // span several physics ticks, including different rates in slow motion.
        for z in self.allies.iter_mut().chain(&mut self.enemies) {
            let Some(cue) = &mut z.motion.film else {
                continue;
            };
            if z.hp <= 0. || z.frozen > 0. {
                continue;
            }
            // A mark specifies voluntary travel. Preserve any displacement
            // applied by the simulation between marking and walking.
            let delta = cue.stride * (dt / cue.remaining.max(dt));
            cue.stride -= delta;
            cue.remaining = (cue.remaining - dt).max(0.);
            let travel = delta * if z.slow > 0. { 0.49 } else { 1. };
            z.velocity = travel / dt;
            z.pos += travel;
            let speed = flat(z.velocity).length();
            z.moving = (speed / 1.6).min(1.);
            z.running = ((speed - 2.8) / 2.2).clamp(0., 1.);
        }
        for who in (0..self.allies.len())
            .map(Target::Ally)
            .chain((0..self.enemies.len()).map(Target::Enemy))
        {
            let actor = self.bot(who);
            let Some(cue) = actor.motion.film else {
                continue;
            };
            if actor.hp <= 0. || actor.frozen > 0. {
                continue;
            }
            let foe = cue.focus;
            let live = self.target_alive(foe);
            let body = self.target_body(foe);
            let mut aim = body;
            if targeting::projectile_weapon(&actor.kind) {
                let time = actor.pos.distance(body) / targeting::projectile_spec(&actor.kind).speed;
                aim += self.target_velocity(foe).clamp_length_max(7.) * time.min(0.4);
            }
            let angle = (aim.x - actor.pos.x).atan2(aim.z - actor.pos.z);
            let delta = angle - actor.angle;
            let turn = delta.sin().atan2(delta.cos());
            let swing = melee(&actor.kind);
            let ready = live
                && cue.fire
                && actor.cd <= 0.
                && actor.wind <= 0.
                && turn.abs() < 0.14
                && swing.is_none_or(|m| flat(body - actor.pos).length() <= m.reach)
                && self.team_shot_clear(actor, actor.pos, foe, aim)
                && !self.friendly_in_lane(actor, actor.pos, aim);
            let actor = self.bot_mut(who);
            actor.angle += if cue.initial {
                turn
            } else {
                turn.clamp(-9. * dt, 9. * dt)
            };
            if actor.wind > 0. && actor.shot_target == Some(foe) && live {
                actor.last_aim = aim;
            }
            if ready {
                actor.d.windup = match swing {
                    Some(m) => actor.begin_melee(m),
                    None => Self::ranged_windup(actor),
                };
                actor.wind = actor.d.windup;
                actor.last_aim = aim;
                actor.shot_target = Some(foe);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aid::tests::{add_bot, team_arena};

    #[test]
    fn slowed_cast_does_not_catch_up_after_the_mark() {
        let mut g = team_arena();
        let actor = add_bot(&mut g, "marujo", false, Vec3::ZERO);
        g.bot_mut(actor).slow = 1.;
        g.film_mark(4, Vec3::X, 0.25, 0, false);
        for _ in 0..2 {
            g.advance_cast(0.125);
        }
        g.bot_mut(actor).slow = 0.;
        g.film_mark(4, Vec3::X, 0.125, 0, false);
        g.advance_cast(0.125);
        assert!((g.bot(actor).pos.x - 0.49).abs() < 0.001);
    }

    #[test]
    fn cast_marks_preserve_external_push_and_pull_during_a_stride() {
        for distance in [-2.4, 2.9] {
            let mut g = team_arena();
            let actor = add_bot(&mut g, "marujo", false, Vec3::ZERO);
            g.player.pos = Vec3::Z * 5.;
            g.push_target(actor, -Vec3::X, distance);
            for frame in 1..=24 {
                let mark = Vec3::Z * (0.04 * frame as f32);
                g.film_mark(4, mark, 1. / 30., 0, false);
                for _ in 0..2 {
                    g.advance_impulses(1. / 60.);
                    g.advance_cast(1. / 60.);
                }
            }
            let expected = Vec3::new(distance, 0., 0.96);
            assert!(
                g.bot(actor).pos.distance(expected) < 0.002,
                "{:?}",
                g.bot(actor).pos
            );
        }
    }
}
