//! Debug-only direction for team footage. Actors keep the real attack,
//! projectile, damage, recoil, and objective ticks; only decisions are scripted.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cue {
    goal: Vec3,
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

    /// The first mark is a spawn. Subsequent marks are destinations for the
    /// *next* frame. Placing the body before step() loses the whole stride.
    pub fn film_mark(&mut self, i: usize, goal: Vec3, dt: f32, target: usize, fire: bool) {
        let actor = self.bot_mut(slot(i));
        if dt == 0. {
            actor.pos = goal;
            actor.velocity = Vec3::ZERO;
        }
        actor.motion.film = Some(Cue {
            goal,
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
            let delta = (cue.goal - z.pos) * (dt / cue.remaining.max(dt));
            cue.remaining = (cue.remaining - dt).max(0.);
            z.velocity = delta / dt;
            z.pos += delta;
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
