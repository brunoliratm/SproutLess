use super::*;
use glam::Quat;

const LIFE: f32 = 5.8;
const REACH: f32 = 8.0;
const COUNT: usize = 7;
const WINDUP: f32 = 0.11;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spine {
    pub from: Vec3,
    pub goal: Vec3,
    pub pos: Vec3,
    pub previous: Vec3,
    pub begin: f32,
    pub duration: f32,
    pub arc: f32,
    pub settled: bool,
    pub gone: bool,
}
impl Spine {
    fn at(&self, age: f32) -> Vec3 {
        let u = ((age - self.begin) / self.duration.max(0.001)).clamp(0., 1.);
        self.from.lerp(self.goal, u) + Vec3::Y * (4. * u * (1. - u) * self.arc)
    }
    fn valid(&self) -> bool {
        [self.from, self.goal, self.pos, self.previous]
            .into_iter()
            .all(sane_pos)
            && [self.begin, self.duration, self.arc]
                .into_iter()
                .all(sane_time)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Crown {
    pub owner: u64,
    pub friendly: bool,
    pub origin: Vec3,
    pub age: f32,
    pub life: f32,
    pub returning: bool,
    pub pins: Vec<Spine>,
    pub(super) hit_out: Vec<Recipient>,
    pub(super) hit_back: Vec<Recipient>,
}
impl Crown {
    pub(super) fn valid(&self) -> bool {
        sane_pos(self.origin)
            && sane_time(self.age)
            && sane_time(self.life)
            && self.pins.len() <= COUNT
            && self.pins.iter().all(Spine::valid)
            && self.hit_out.len() <= 128
            && self.hit_back.len() <= 128
    }
    fn ready(&self) -> bool {
        !self.returning && self.life > 0. && self.pins.iter().all(|s| s.settled)
    }
    fn recall(&mut self, target: Vec3) {
        self.returning = true;
        for s in &mut self.pins {
            s.from = s.pos;
            s.goal = target;
            s.begin = self.age;
            s.duration = (s.pos.distance(target) / 14.).clamp(0.28, 0.75);
            s.arc = 0.32;
            s.settled = false;
        }
        self.life = self.life.max(1.0);
    }
}

impl Game {
    fn crown_spines(&self, origin: Vec3, heading: Vec3) -> Vec<Spine> {
        let from = origin + Vec3::Y * 0.88 + heading * 0.28;
        (0..COUNT)
            .map(|i| {
                let angle = (i as f32 - 3.) * 0.18;
                let d = Quat::from_rotation_y(angle) * heading;
                let length = REACH * (0.84 + 0.15 * (i as f32 * 1.49).cos().abs());
                let mut destination = (origin + d * length).with_y(origin.y);
                destination.x = destination
                    .x
                    .clamp(-self.world.half[0] + 0.10, self.world.half[0] - 0.10);
                destination.z = destination
                    .z
                    .clamp(-self.world.half[1] + 0.10, self.world.half[1] - 0.10);
                let ground = self.surface(destination);
                let goal = ground + Vec3::Y * 0.14;
                Spine {
                    from,
                    goal,
                    pos: from,
                    previous: from,
                    begin: WINDUP + i as f32 * 0.025,
                    duration: 0.56 + i as f32 * 0.012,
                    arc: 0.37 + 0.09 * angle.abs(),
                    settled: false,
                    gone: false,
                }
            })
            .collect()
    }

    pub(super) fn crown_preview(&self) -> PowerPreview {
        let pos = self.player.pos;
        let heading = flat(self.forward()).normalize_or(Vec3::NEG_Z);
        let mut p = PowerPreview::new(pos, 0., LIFE, "coroa", false);
        for spine in self.crown_spines(pos, heading) {
            let mut path = vec![spine.from];
            for i in 1..=14 {
                let a = *path.last().unwrap();
                let wanted = spine.at(spine.begin + spine.duration * i as f32 / 14.);
                let delta = wanted - a;
                let length = delta.length();
                if length <= 0.001 {
                    continue;
                }
                let hit = wall_distance(&self.world.obstacles, a, delta / length, length, 0.045);
                path.push(a + delta.normalize() * hit.min(length));
                if hit < length - 0.001 {
                    break;
                }
            }
            p.paths.push(path);
        }
        p
    }

    pub(super) fn cast_crown(&mut self, actor: Target, heading: Vec3) {
        let owner = self.actor_id(actor);
        let friendly = self.target_friendly(actor);
        let origin = self.target_pos(actor);
        let pins = self.crown_spines(origin, heading);
        self.orchard.crowns.retain(|c| c.owner != owner);
        if self.orchard.crowns.len() < MAX_GROUPS {
            self.orchard.crowns.push(Crown {
                owner,
                friendly,
                origin,
                age: 0.,
                life: LIFE,
                returning: false,
                pins,
                hit_out: vec![],
                hit_back: vec![],
            });
        }
    }

    pub(super) fn crown_ready(&self, owner: u64) -> bool {
        self.orchard
            .crowns
            .iter()
            .any(|c| c.owner == owner && c.ready())
    }

    pub(super) fn recall_crown(&mut self, actor: Target) {
        let owner = self.actor_id(actor);
        let pos = self.target_pos(actor) + Vec3::Y * 0.88;
        if let Some(c) = self
            .orchard
            .crowns
            .iter_mut()
            .find(|c| c.owner == owner && c.ready())
        {
            c.recall(pos);
            self.orchard_commit_pose(actor);
            self.world_sound(pos, "whizz", 0.74);
            self.burst(pos, 5, "#e8cc55");
        }
    }

    /// A flank order is real movement through the existing path solver,
    /// not a scripted teleport before the return.
    pub(super) fn crown_flank(&mut self, actor: Target, heading: Vec3) {
        let z = self.bot(actor);
        let side = heading.cross(Vec3::Y);
        for sign in [1., -1.] {
            let destination = self
                .world
                .ground_position(z.pos + side * (sign * 2.5), z.d.radius);
            if self
                .world
                .walk_segment(z.pos, destination, z.d.radius, z.d.height)
                && !self.hazard_at(destination, z.d.radius, z.ally)
            {
                let until = self.time + 1.45;
                let z = self.bot_mut(actor);
                z.tactic = Tactic::Flank;
                z.plan = Some(destination);
                z.via = Some(destination);
                z.repath = 0.95;
                z.tactic_until = until;
                return;
            }
        }
    }

    fn crown_hit_segment(
        &mut self,
        owner: u64,
        friendly: bool,
        a: Vec3,
        b: Vec3,
        hit: &mut Vec<Recipient>,
        back: bool,
    ) {
        let delta = b - a;
        let length = delta.length();
        if length < 0.002 {
            return;
        }
        let direction = delta / length;
        for victim in self.team_targets(!friendly) {
            if !self.target_alive(victim) || self.protected(victim) {
                continue;
            }
            let key = self.orchard_key(victim);
            if hit.contains(&key) || hit.len() >= 128 {
                continue;
            }
            let (radius, height) = if victim == Target::Player {
                (PLAYER_RADIUS, 1.8)
            } else {
                let z = self.bot(victim);
                (z.d.radius, z.d.height)
            };
            let pos = self.target_pos(victim);
            let at = body_distance(a, direction, pos, radius + 0.10, height + 0.08, length);
            if !at.is_finite() || at > length {
                continue;
            }
            let contact = a + direction * at;
            hit.push(key);
            let amount = if self.teams {
                if back {
                    44.
                } else {
                    35.
                }
            } else if back {
                64.
            } else {
                53.
            };
            self.skill_damage(owner, friendly, victim, amount, contact);
            self.burst(contact, 5, "#f3d76a");
        }
    }

    pub(super) fn tick_crowns(&mut self, dt: f32) {
        let crowns = std::mem::take(&mut self.orchard.crowns);
        for mut c in crowns {
            c.age += dt;
            c.life = (c.life - dt).max(0.);
            if c.life <= 0. {
                continue;
            }
            if let Some(actor) = self.orchard_actor(c.owner, c.friendly) {
                if actor != Target::Player && !self.is_partner(actor) && c.ready() {
                    let moved = dist(c.origin, self.target_pos(actor));
                    if c.age > 1.25 && moved > 1.1 || c.age > 2.9 {
                        c.recall(self.target_pos(actor) + Vec3::Y * 0.88);
                        self.orchard_commit_pose(actor);
                    }
                }
            }
            for s in &mut c.pins {
                s.previous = s.pos;
                if s.gone || s.settled || c.age < s.begin {
                    continue;
                }
                let wanted = s.at(c.age);
                let delta = wanted - s.pos;
                let length = delta.length();
                if length < 0.001 {
                    continue;
                }
                let dir = delta / length;
                let limit = wall_distance(&self.world.obstacles, s.pos, dir, length, 0.045);
                let stopped = limit < length - 0.001;
                let a = s.pos;
                let b = s.pos
                    + dir
                        * if stopped {
                            (limit - 0.034).max(0.)
                        } else {
                            length
                        };
                self.crown_hit_segment(
                    c.owner,
                    c.friendly,
                    a,
                    b,
                    if c.returning {
                        &mut c.hit_back
                    } else {
                        &mut c.hit_out
                    },
                    c.returning,
                );
                s.pos = b;
                if stopped || c.age >= s.begin + s.duration {
                    s.settled = true;
                    if c.returning {
                        s.gone = true;
                    }
                    self.burst(b, 3, "#dfb54d");
                }
            }
            if !c.pins.iter().all(|s| s.gone) {
                self.orchard.crowns.push(c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchard::tests::{arena, hostile};

    #[test]
    fn each_fan_phase_hits_once_and_recall_targets_current_position() {
        let mut g = arena("abacaxi");
        let foe = hostile(&mut g, "bruto", Vec3::NEG_Z * 3.4);
        let hp = g.bot(foe).hp;
        let p = g.orchard_preview();
        g.orchard_cast(&p);
        for _ in 0..60 {
            g.tick_orchard(1. / 60.);
        }
        let after = g.bot(foe).hp;
        assert!(after < hp);
        assert_eq!(g.orchard.crowns[0].hit_out.len(), 1);
        g.player.pos = Vec3::X * 0.9;
        assert_eq!(g.orchard_repeat(), Some("Chamar espinhos"));
        g.repeat_orchard();
        assert!(g.orchard.crowns[0]
            .pins
            .iter()
            .all(|s| s.goal.distance(g.player.pos + Vec3::Y * 0.88) < 0.001));
        for _ in 0..70 {
            g.tick_orchard(1. / 60.);
        }
        assert!(g.orchard.crowns.is_empty());
        assert!(g.bot(foe).hp <= after);
    }

    #[test]
    fn spine_contacts_stop_on_walls_before_enemy() {
        let mut g = arena("abacaxi");
        let foe = hostile(&mut g, "bruto", Vec3::NEG_Z * 3.);
        let hp = g.bot(foe).hp;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -1.6,
            w: 10.,
            d: 0.2,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        let p = g.orchard_preview();
        g.orchard_cast(&p);
        for _ in 0..60 {
            g.tick_orchard(1. / 60.);
        }
        assert_eq!(g.bot(foe).hp, hp);
        assert!(g.orchard.crowns[0].pins.iter().all(|s| s.pos.z > -1.63));
    }
}
