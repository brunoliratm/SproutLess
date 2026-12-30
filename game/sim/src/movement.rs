//! Short term decisions and character movement. Planning finds the destination.
//! Steering avoids other bodies as both groups move through the same door.
use crate::{space::*, tactics::*, *};

/// Normal locomotion only. Dashes, burrowing, pulls and scripted charges
/// keep their own speeds so their range and previews still match.
// Doca's 7.05 m/s base is the reference for the entire roster.
pub(crate) const WALK_PACE: f32 = 4.5 / 7.05;

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
pub(crate) struct Motion {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    #[serde(skip)]
    pub film: Option<crate::teams::film::Cue>,
    pub evade_until: f32,
    #[serde(skip)]
    pub passing: Option<Passing>,
    // Assigned once per departure. A respawn resets the motion state.
    #[serde(skip)]
    pub home_exit: Option<(Vec3, bool)>,
    /// Time and forward command when only the learned stopping distance
    /// flipped the go/stop decision. Not part of the playable build.
    #[cfg(test)]
    #[serde(skip)]
    pub spacing_change: Option<(f32, bool)>,
    #[cfg(test)]
    #[serde(skip)]
    pub changed_post: Option<f32>,
    react_after: f32,
    ground_stun_after: f32,
    pub sprint_until: f32,
    pub sprint_after: f32,
    jump_after: f32,
    #[serde(skip)]
    gait: Option<GroundGait>,
    #[serde(skip)]
    gait_start: Option<GroundSample>,
    #[serde(skip)]
    intent: Option<GroundIntent>,
    #[serde(skip)]
    turn_intent: Option<GroundTurn>,
    pub jump: Option<Jump>,
    ground_y: f32,
    fall_speed: f32,
}

#[derive(Clone, Copy, Debug)]
struct GroundIntent {
    from: Vec3,
    direction: Vec3,
}

#[derive(Clone, Copy, Debug)]
struct GroundTurn {
    heading: Vec3,
    reversed_at: f32,
    pending: Option<(Vec3, f32)>,
}

#[derive(Clone, Copy, Debug)]
struct GroundSample {
    position: Vec3,
    angle: f32,
    airborne: bool,
}

#[derive(Clone, Copy, Debug)]
struct GroundGait {
    phase: f32,
    step_length: f32,
    running: f32,
    velocity: Vec3,
}
impl GroundGait {
    fn new(z: &Enemy) -> Self {
        Self {
            phase: z.phase.rem_euclid(std::f32::consts::TAU),
            step_length: z.step_length(0., Vec3::Z, 1.4),
            running: 0.,
            velocity: Vec3::ZERO,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Jump {
    from: Vec3,
    to: Vec3,
    duration: f32,
    elapsed: f32,
    height: f32,
}
impl Jump {
    fn at(&self, t: f32) -> Vec3 {
        self.from.lerp(self.to, t) + Vec3::Y * (4. * t * (1. - t) * self.height)
    }
    pub(crate) fn heading(&self) -> Vec3 {
        flat(self.to - self.from)
    }
    // Sweep the relative movement over the time both bots are airborne.
    // Crossing the same lane at different times is safe.
    fn crosses(&self, z: &Enemy, other: &Jump, b: &Enemy) -> bool {
        let until = self.duration.min(other.duration - other.elapsed);
        let relative =
            |t: f32| self.at(t / self.duration) - other.at((other.elapsed + t) / other.duration);
        let mut from = relative(0.);
        let bottom = Vec3::Y * (0.02 - z.d.height);
        let height = z.d.height + b.d.height - 0.04;
        for i in 1..=16 {
            let to = relative(until * i as f32 / 16.);
            if body_distance(from, to - from, bottom, z.d.radius + b.d.radius, height, 1.)
                .is_finite()
            {
                return true;
            }
            from = to;
        }
        false
    }
    // Test a swept body including the ceiling along each segment, not
    // just the two footprints. Both ends must rest on walkable floor.
    pub(crate) fn fits(&self, map: &Map, z: &Enemy) -> bool {
        if !map.can_stand_height(self.to, z.d.radius, z.d.height)
            || (!map.walkable.is_empty()
                && (self.to.y - map.support_below(self.to, z.d.radius, self.to.y)).abs() > 0.003)
        {
            return false;
        }
        self.remaining_clear(&map.obstacles, z)
    }
    // A new plant cannot obstruct the part of a jump that already happened.
    pub(crate) fn remaining_clear(&self, boxes: &[Obstacle], z: &Enemy) -> bool {
        let start = (self.elapsed / self.duration).clamp(0., 1.);
        let mut a = self.at(start);
        for i in 1..=16 {
            let b = self.at(start + (1. - start) * i as f32 / 16.);
            if !clear_path_body(
                boxes,
                a,
                b,
                z.d.radius - 0.002,
                a.y.min(b.y),
                z.d.height + (b.y - a.y).abs(),
            ) {
                return false;
            }
            a = b;
        }
        true
    }
}
/// Distance between successive footfalls. At fighting speed a sidestep
/// becomes a bound. Let its length grow instead of playing a short shuffle
/// up to eleven times a second. The renderer also uses this for LAN poses.
pub fn ground_step_length(height: f32, running: f32, direction: Vec3, speed: f32) -> f32 {
    let height = (height / 1.85).clamp(0.65, 2.2);
    let directional = 1. - 0.28 * (-direction.z).max(0.) - 0.20 * direction.x.abs();
    let walk = (0.64 + 0.83 * running) * height * directional * (speed / 1.4).clamp(0.3, 1.);
    let cadence = (2.6 + 0.17 * speed).min(4.1);
    walk.max(speed / cadence)
}

impl Enemy {
    pub(crate) fn travel_pace(&self) -> f32 {
        if self.buried() || self.rush > 0. {
            1.
        } else {
            WALK_PACE
        }
    }

    /// Actual solid support, independent of world altitude. The flag stays
    /// false for scripted jumps and for bodies falling from a terrace.
    pub fn grounded(&self) -> bool {
        !self.d.fly
            && self.motion.jump.is_none()
            && self.leap.is_none()
            && self.pos.y <= self.motion.ground_y + 0.012
    }

    /// Human motion uses the player step solver instead of settle_ground_bots.
    /// Preserve its contact (including a jump off a raised surface).
    pub(crate) fn sync_ground_contact(&mut self, grounded: bool) {
        self.motion.ground_y = if grounded {
            self.pos.y
        } else {
            self.motion.ground_y.min(self.pos.y - 0.02)
        };
    }

    pub fn ground_y(&self) -> f32 {
        self.motion.ground_y
    }

    /// Ground distance between steps, in metres. Use the same stride for
    /// audible contacts and the distance-driven character pose. Direction
    /// is in body space, with +Z forwards and +X to the right.
    pub fn step_length(&self, running: f32, direction: Vec3, speed: f32) -> f32 {
        ground_step_length(self.d.height, running, direction, speed)
    }
    /// The same absolute contact phase, distance and running blend used by
    /// the simulation's footsteps. Available as soon as a physics tick runs.
    pub fn gait(&self) -> Option<(f32, f32, f32)> {
        self.motion
            .gait
            .map(|gait| (gait.phase, gait.step_length, gait.running))
    }
    fn gait_sample(&self) -> GroundSample {
        GroundSample {
            position: self.pos,
            angle: self.angle,
            airborne: !self.d.fly && !self.grounded(),
        }
    }
    fn begin_gait(&mut self) {
        self.motion.intent = None;
        self.motion.gait_start = Some(self.gait_sample());
        if self.motion.gait.is_none() {
            self.motion.gait = Some(GroundGait::new(self));
        }
    }
    fn finish_travel(&mut self, dt: f32) {
        let Some(step) = self.motion.intent.take() else {
            return;
        };
        // Only keep the part of our own step that survived crowd separation.
        // Being pushed sideways or knocked back is not a voluntary sprint.
        let actual = flat(self.pos - step.from) / dt;
        let drive = flat(self.velocity);
        let retained = (actual.dot(drive) / drive.length_squared().max(1e-6)).clamp(0., 1.);
        self.velocity.x *= retained;
        self.velocity.z *= retained;
        self.running *= retained;
        self.moving *= retained;
        if step.direction != Vec3::ZERO && self.velocity.dot(step.direction) < 0.27 {
            self.stuck_time += dt;
            if self.stuck_time > 0.55 {
                self.repath = 0.;
            }
        } else {
            self.stuck_time = (self.stuck_time - 2. * dt).max(0.);
        }
    }
    fn finish_gait(&mut self, dt: f32) -> Option<f32> {
        use std::f32::consts::{PI, TAU};
        let mut gait = self.motion.gait.unwrap_or_else(|| GroundGait::new(self));
        let Some(before) = self.motion.gait_start.take() else {
            // A spawn or respawn within this tick has no previous position.
            self.motion.gait = Some(gait);
            return None;
        };
        let after = self.gait_sample();
        let distance = flat(after.position - before.position);
        let teleport = distance.length() >= 1.8;
        if before.airborne && !after.airborne && !teleport {
            // A landing already has its own distinct sound event. The next
            // walking cycle resumes at the same heel contact in the pose.
            gait.phase = ((gait.phase / PI).round() * PI).rem_euclid(TAU);
        }
        if teleport || !self.valid() || self.hidden() {
            gait.velocity = Vec3::ZERO;
            gait.running = 0.;
            self.motion.gait = Some(gait);
            return None;
        }
        if self.frozen > 0. {
            self.motion.gait = Some(gait);
            return None;
        }
        let weight = 1. - (-dt * 16.).exp();
        let speed = distance.length() / dt;
        gait.velocity = gait.velocity.lerp(distance / dt, weight);
        let forward = Vec3::new(after.angle.sin(), 0., after.angle.cos());
        let lateral = Vec3::new(forward.z, 0., -forward.x);
        let direction = Vec3::new(lateral.dot(gait.velocity), 0., forward.dot(gait.velocity))
            / gait.velocity.length().max(0.45);
        let run = self.running.max((speed - 3.8) / 3.4).clamp(0., 1.)
            * direction.z.max(0.)
            * (speed / 3.).min(1.);
        gait.running += (run - gait.running) * weight;
        let step = self.step_length(gait.running, direction, speed);
        gait.step_length += (step - gait.step_length) * weight;
        gait.step_length = gait.step_length.max(speed / 4.1);
        let mut contact = false;
        if !after.airborne && !before.airborne {
            let yaw = after.angle - before.angle;
            let turn = yaw.sin().atan2(yaw.cos()).abs();
            let pivot = (turn / (dt * 4.9)).min(1.) * (1. - speed / 0.7).max(0.);
            let travelled = distance.length() + pivot * turn * 0.22;
            if travelled > 0.00005 {
                let next = gait.phase + (travelled * PI / gait.step_length).min(36. * dt);
                contact = (next / PI).floor() > (gait.phase / PI).floor();
                gait.phase = next.rem_euclid(TAU);
            }
        }
        self.motion.gait = Some(gait);
        if contact && !self.d.fly {
            // Quiet support steps and louder sprinting contacts.
            let volume = (0.10 + 0.22 * gait.running) * (speed / 1.5).clamp(0.25, 1.);
            let heavy = self.d.boss || self.d.radius > 0.65;
            Some(volume * if heavy { 1.6 } else { 1.0 })
        } else {
            None
        }
    }
    pub(crate) fn heading_error(&self, direction: Vec3) -> f32 {
        if flat(direction).length_squared() < 0.0025 {
            return 0.;
        }
        let turn = direction.x.atan2(direction.z) - self.angle;
        turn.sin().atan2(turn.cos())
    }
    pub(crate) fn moving_to_cover(&self) -> bool {
        matches!(self.tactic, Tactic::Cover | Tactic::Retreat)
            && self
                .plan
                .or(self.via)
                .is_some_and(|p| dist(self.pos, p) > 0.95)
    }
    /// Repeated ground pulses still slow and damage. Do not let overlapping
    /// fields restart a full stun before a character can run out or shoot.
    pub(crate) fn ground_stun(&mut self, now: f32, duration: f32) {
        if now >= self.motion.ground_stun_after {
            self.frozen = self.frozen.max(duration);
            self.motion.ground_stun_after = now + duration + 2.6;
        }
    }
    /// Preserve an impulse during a jump. Move the remaining arc with the
    /// body only if its landing and overhead clearance are both still valid.
    pub(crate) fn knockback(&mut self, map: &Map, movement: Vec3) {
        if self.d.boss || self.leap.is_some() {
            return;
        }
        let mut end = self.pos;
        if self.grounded() {
            map.move_ground_body(&mut end, movement, self.d.radius, self.d.height);
        } else {
            map.move_body_height(&mut end, movement, self.d.radius, self.pos.y, self.d.height);
        }
        if let Some(jump) = self.motion.jump {
            for scale in [1., 0.75, 0.5, 0.25] {
                let shift = (end - self.pos) * scale;
                let next = Jump {
                    from: jump.from + shift,
                    to: jump.to + shift,
                    ..jump
                };
                if next.fits(map, self) {
                    self.motion.jump = Some(next);
                    self.pos += shift;
                    break;
                }
            }
        } else {
            self.pos = end;
        }
    }
    pub(crate) fn react_to_hit(&mut self, now: f32) {
        if self.hp <= 0. || (self.kind == "bomba" && self.hero.is_none()) || self.d.fly {
            return;
        }
        let fraction = self.hp / self.hp_max.max(1.);
        let threshold = if role_front(&self.kind) { 0.56 } else { 0.79 };
        if fraction > threshold || now < self.motion.react_after {
            return;
        }
        // A hit interrupts the old plan once. Bursts should not reset
        // the retreat every frame or change the chosen side repeatedly.
        self.motion.evade_until = now + 1.24 + 0.28 * self.phase.cos();
        self.motion.react_after = now + 2.46 + 0.36 * self.phase.sin();
        self.repath = 0.;
        if !matches!(self.tactic, Tactic::Cover | Tactic::Retreat) {
            self.tactic_until = now;
        }
        if self.hero.is_none() && self.d.shot.is_none() && !self.d.boss && fraction < 0.42 {
            self.wind = 0.;
            self.target = None;
        }
    }
    pub(crate) fn evading(&self, now: f32) -> bool {
        now < self.motion.evade_until
    }
    /// Brake before the end of a weapon's reach. A short recovery step
    /// leaves the victim room to dodge without turning the fighter away.
    pub(crate) fn close_approach(&self, target: Vec3, time: f32) -> Vec3 {
        let offset = flat(target - self.pos);
        let gap = offset.length();
        let toward = offset.normalize_or_zero();
        let range = self.d.range;
        let quick = role_flank(&self.kind);
        let mass = if self.d.boss {
            0.22
        } else if quick {
            1.
        } else {
            0.64
        };
        let recovery = if self.wind > 0. {
            0.
        } else {
            (self.cd / self.d.interval.max(0.1)).clamp(0., 1.)
        };
        let stride = self.velocity.dot(toward).max(0.) * 0.095;
        let reach = range * (0.92 + 0.024 * self.phase.cos());
        let room = (recovery * std::f32::consts::PI).sin() * mass;
        let approach = ((gap - stride - reach - 0.59 * room) * 1.55).clamp(-0.50, 1.);
        let side = Vec3::new(toward.z, 0., -toward.x);
        // Choose a side once at contact, holding it for the recovery.
        let sign = (self.phase + (time + self.cd) * 1.91).sin().signum();
        let lateral = (1. - (gap - range).max(0.) * 0.60).max(0.);
        toward * approach + side * (sign * room * lateral * 0.48)
    }
    fn anchored(&self) -> bool {
        self.frozen > 0.
            || self.leap.is_some()
            || self.motion.jump.is_some()
            || (self.boss_melee && self.wind > 0.)
            || (self.kind == "bomba" && self.hero.is_none() && self.wind > 0.)
    }
    pub(super) fn overlaps_height(&self, b: &Enemy) -> bool {
        self.pos.y < b.pos.y + b.d.height - 0.02 && b.pos.y < self.pos.y + self.d.height - 0.02
    }
    fn nudge(&mut self, map: &Map, dir: Vec3, amount: f32) -> f32 {
        if self.anchored() || amount <= 0.00001 {
            return 0.;
        }
        let old = self.pos;
        if self.grounded() {
            map.move_ground_body(&mut self.pos, dir * amount, self.d.radius, self.d.height);
        } else {
            map.move_body_height(
                &mut self.pos,
                dir * amount,
                self.d.radius,
                old.y,
                self.d.height,
            );
        }
        (self.pos - old).dot(dir).max(0.)
    }
}

// Forward running is faster than walking sideways or backwards. The ellipse
// also limits a diagonal step, which otherwise combines two fast components.
fn ground_velocity(velocity: Vec3, angle: f32, speed: f32, pace: f32) -> Vec3 {
    if speed <= 0. {
        return Vec3::ZERO;
    }
    let forward = Vec3::new(angle.sin(), 0., angle.cos());
    let right = Vec3::new(forward.z, 0., -forward.x);
    let along = velocity.dot(forward);
    let across = velocity.dot(right);
    let forward_limit = if along < 0. {
        (speed * 0.55).min(2.35 * pace)
    } else {
        speed
    };
    let side_limit = (speed * 0.72).min(3. * pace);
    let effort = (along / forward_limit).hypot(across / side_limit);
    velocity / effort.max(1.)
}

// A gunner can change its mind without instantly reversing the momentum
// of a moving body. Aligned motion keeps the usual time constant. Turns
// greater than 60 degrees use a bounded horizontal impulse (18 m/s²).
// When arriving at a destination, braking is stronger (30 m/s²) and ends
// at rest rather than approaching zero asymptotically.
fn ground_transition(current: Vec3, desired: Vec3, reaction: f32, dt: f32) -> Vec3 {
    if desired.length_squared() < 0.0025 {
        return current - current.clamp_length_max(30. * dt);
    }
    let change = (desired - current) * (1. - (-reaction * dt).exp());
    if current.dot(desired) < current.length() * desired.length() * 0.5 {
        current + change.clamp_length_max(18. * dt)
    } else {
        current + change
    }
}

// React immediately to the first reversal. If a second command points back
// very soon, give it time to persist before transferring weight again.
// Braking while that command is unresolved avoids walking down a discarded
// route or repeatedly pushing off in opposite directions.
fn commit_ground_direction(
    turn: &mut Option<GroundTurn>,
    current: Vec3,
    desired: Vec3,
    now: f32,
) -> Vec3 {
    if desired.length_squared() < 0.64 {
        if let Some(turn) = turn {
            turn.pending = None;
        }
        return desired;
    }
    let heading = desired.normalize();
    let turn = turn.get_or_insert_with(|| GroundTurn {
        heading: if current.length_squared() > 0.64 {
            current.normalize()
        } else {
            heading
        },
        reversed_at: -100.,
        pending: None,
    });
    let opposite = heading.dot(turn.heading) < -0.5;
    if opposite
        && now - turn.reversed_at < 0.7
        && (turn.pending.is_some() || current.dot(heading) < -0.5)
    {
        let (candidate, since) = turn.pending.get_or_insert((heading, now));
        if candidate.dot(heading) < 0.5 {
            *candidate = heading;
            *since = now;
        }
        if now - *since < 0.18 {
            return Vec3::ZERO;
        }
    }
    if opposite {
        turn.reversed_at = now;
    }
    turn.heading = heading;
    turn.pending = None;
    desired
}

fn separate(map: &Map, a: &mut Enemy, b: &mut Enemy) -> bool {
    if !a.valid()
        || !b.valid()
        || !a.overlaps_height(b)
        || (a.ally != b.ally && (a.hidden() || b.hidden()))
    {
        return false;
    }
    let size = a.d.radius + b.d.radius + 0.019;
    let diff = flat(a.pos - b.pos);
    if diff.length_squared() >= size * size {
        return false;
    }
    let d = diff.length();
    let direction = if d > 0.00001 {
        diff / d
    } else {
        let angle = a.phase + b.phase + (a.id ^ b.id) as f32 * 2.4;
        Vec3::new(angle.cos(), 0., angle.sin())
    };
    // If a wall or a heavy boss prevents one step, transfer the remaining
    // correction to the free body. Never push a character through a wall.
    let mut gap = size - d;
    gap -= a.nudge(map, direction, gap * b.d.radius / size);
    gap -= b.nudge(map, -direction, gap);
    a.nudge(map, direction, gap);
    gap < size - d - 0.0001
}
impl Game {
    pub(crate) fn freeze_movement(&mut self, who: Target, dt: f32) {
        // The stun cancels aiming and voluntary motion. Gravity and the
        // momentum of a jump keep carrying the body to its safe landing.
        if self.bot(who).motion.jump.is_some() {
            self.travel(who, Vec3::ZERO, 0., false, dt);
        }
        let a = self.bot_mut(who);
        a.wind = 0.;
        a.shot_target = None;
        a.motion.turn_intent = None;
        a.velocity = Vec3::ZERO;
        a.moving = 0.;
        a.running = 0.;
    }
    pub(crate) fn begin_gait_tick(&mut self) {
        for z in self.enemies.iter_mut().chain(&mut self.allies) {
            z.begin_gait();
        }
    }
    pub(crate) fn finish_gait_tick(&mut self, dt: f32) {
        let (now, teams) = (self.time, self.teams);
        for who in (0..self.enemies.len())
            .map(Target::Enemy)
            .chain((0..self.allies.len()).map(Target::Ally))
        {
            let human = self.is_partner(who);
            let z = self.bot_mut(who);
            z.finish_travel(dt);
            if let Some(volume) = z.finish_gait(dt) {
                // Keep the pose, but move_player already sent this footstep.
                if human {
                    continue;
                }
                let (pos, ally) = (z.pos, z.ally);
                let sprint = z.running > 0.1;
                if teams
                    && !z.hidden()
                    && flat(z.velocity).length() > 2.
                    && now - z.last_noise_at > if sprint { 0.35 } else { 0.55 }
                {
                    z.last_noise_at = now;
                    self.noise(pos, if sprint { 12. } else { 6.5 }, ally);
                }
                self.npc_sound(who, "npc_step", volume, Some(pos + Vec3::Y * 0.2));
            }
        }
    }
    pub(crate) fn resolve_crowd(&mut self) {
        let map = &self.world;
        // Also handles reinforcements that appear on a teammate, and
        // shots in preparation when there isn't any preferred velocity.
        for _ in 0..5 {
            let mut changed = false;
            for group in [&mut self.enemies, &mut self.allies] {
                for i in 1..group.len() {
                    let (previous, tail) = group.split_at_mut(i);
                    for a in previous {
                        changed |= separate(map, a, &mut tail[0]);
                    }
                }
            }
            for a in &mut self.allies {
                for b in &mut self.enemies {
                    changed |= separate(map, a, b);
                }
            }
            if !changed {
                break;
            }
        }
    }
    fn avoid_moving(&self, z: &Enemy, wish: Vec3) -> Vec3 {
        let speed = wish.length();
        if speed < 0.1 {
            return wish;
        }
        let mut goal = wish;
        let side = Vec3::new(wish.z, 0., -wish.x) / speed;
        let spread = self.teams
            && self.retaking(z)
            && z.tactic.can_escort()
            && !z.evading(self.time)
            && z.plan.is_some_and(|p| dist(z.pos, p) > 4.)
            && z.hp >= z.hp_max * 0.45;
        for other in self.allies.iter().chain(&self.enemies) {
            if !other.valid()
                || other.id == z.id
                || !z.overlaps_height(other)
                || (other.ally != z.ally && (other.hidden() || z.hidden()))
            {
                continue;
            }
            let offset = flat(other.pos - z.pos);
            // Leave a firing lane when possible. In a narrow doorway
            // only a real collision should slow down the second runner.
            let clearance = z.d.radius + other.d.radius + 0.22;
            let spacing = if spread && z.ally == other.ally {
                clearance + 1.25
            } else {
                clearance
            };
            if offset.length_squared() > 25. || offset.dot(wish) < 0. {
                continue;
            }
            let relative = goal - flat(other.velocity);
            let when =
                (offset.dot(relative) / relative.length_squared().max(0.001)).clamp(0., 0.34);
            let predicted = offset - relative * when;
            let gap = predicted.length();
            if gap >= spacing || relative.dot(offset) < 0. {
                continue;
            }
            let weight = (1. - gap / spacing) * (1. - when * 1.5);
            let conflict_side = predicted.dot(side);
            let drift = z.velocity.dot(side);
            // Once a gunner has started passing a teammate, small changes
            // in the predicted crossing no longer decide the side each tick.
            // Release that preference for a substantial conflict or urgent
            // withdrawal. Collision clearance still decides which way fits.
            let committed = self.teams
                && z.hero.is_some()
                && melee(&z.kind).is_none()
                && other.ally == z.ally
                && !z.evading(self.time)
                && !z.moving_to_cover()
                && conflict_side.abs() < spacing * 0.25
                && drift.abs() > speed * 0.15;
            let turn = if committed {
                side * drift.signum()
            } else if conflict_side > 0.04 {
                -side
            } else {
                side
            };
            let options = [turn, -turn];
            if let Some(free) = options.into_iter().find(|v| {
                let end = z.pos + *v * 0.66;
                self.world
                    .can_stand_height(end, z.d.radius - 0.006, z.d.height)
                    && clear_path_body(
                        &self.world.obstacles,
                        z.pos,
                        end,
                        z.d.radius - 0.006,
                        z.pos.y,
                        z.d.height,
                    )
            }) {
                goal += free * (weight * speed * 0.94);
            } else if gap < clearance {
                goal *= 1. - weight * 0.73;
            }
        }
        goal.clamp_length_max(speed)
    }
    // The same escape option is available when all solid cover is out of reach.
    pub(crate) fn break_line(&self, z: &Enemy, threat: Vec3) -> Option<Vec3> {
        let away = flat(z.pos - threat).normalize_or_zero();
        let sign = if z.phase.sin() > 0. { 1. } else { -1. };
        let right = Vec3::new(away.z, 0., -away.x) * sign;
        for d in [4.5, 2.8, 1.5] {
            for dir in [
                right + 0.61 * away,
                -right + 0.61 * away,
                away,
                right,
                -right,
            ] {
                let goal = self
                    .world
                    .ground_position(flat(z.pos) + dir.normalize_or_zero() * d, z.d.radius);
                if !self.in_base(goal)
                    && self
                        .world
                        .can_stand_height(goal, z.d.radius + 0.03, z.d.height)
                    && if self.world.walkable.is_empty() {
                        clear_path_body(
                            &self.world.obstacles,
                            z.pos,
                            goal,
                            z.d.radius - 0.01,
                            0.,
                            z.d.height,
                        )
                    } else {
                        self.world.walk_segment(z.pos, goal, z.d.radius, z.d.height)
                    }
                    && !self.hazard_at(goal, z.d.radius, z.ally)
                {
                    return Some(goal);
                }
            }
        }
        None
    }
    fn occupied_landing(&self, z: &Enemy, to: Vec3) -> bool {
        self.jump_blocked(z, to, |_, _| false)
    }
    fn jump_blocked(&self, z: &Enemy, to: Vec3, crosses: impl Fn(&Enemy, Target) -> bool) -> bool {
        // Teammates reserve space. A rival can change the chosen landing
        // only if the jumper could actually see them before taking off.
        let blocks = |b: &Enemy, target| {
            b.id != z.id
                && b.valid()
                && (dist(b.pos, to) < b.d.radius + z.d.radius + 0.12 || crosses(b, target))
                && (b.ally == z.ally || self.sees(z, target, COMBAT_VISION_RANGE))
        };
        self.enemies
            .iter()
            .enumerate()
            .any(|(i, b)| blocks(b, Target::Enemy(i)))
            || self
                .allies
                .iter()
                .enumerate()
                .any(|(i, b)| blocks(b, Target::Ally(i)))
    }
    fn jump_path(&self, who: Target, dir: Vec3, speed: f32, dt: f32) -> Option<Jump> {
        let z = self.bot(who);
        if self.time < z.motion.jump_after
            || z.d.boss
            || z.d.fly
            || z.wind > 0. && z.heading_error(dir).abs() > 0.8
            || !z.grounded()
            || z.slow > 0.
            || speed < 2.4 * z.travel_pace()
            || z.d.radius > 0.62
            || (z.kind == "bomba" && z.hero.is_none())
            || z.burrow > 0.
            || z.buried()
        {
            return None;
        }
        let gap = z.plan.map_or(0., |p| dist(z.pos, p));
        let agile = role_flank(&z.kind);
        let dodge = z.evading(self.time) && (agile || z.phase.cos() > -0.38) && gap > 1.5;
        let reacted = z.awareness.observed(self.time).is_some();
        let intercept = agile
            && reacted
            && z.tactic == Tactic::Attack
            && (3.4..7.6).contains(&gap)
            && z.wind <= 0.;
        let climbing = !self.world.walkable.is_empty()
            && (z.pos.y > 0.01 || z.plan.is_some_and(|p| p.y > 0.01));
        let vault = z.via.is_some() && gap > 3. && reacted && !climbing;
        if !dodge && !intercept && !vault {
            return None;
        }
        let intent = if vault {
            flat(z.plan? - z.pos).normalize_or_zero()
        } else {
            dir
        };
        // The feet must turn and brake first. The ground solver already
        // limits backpedalling, but a jump replaces that solver entirely.
        let approach = flat(z.velocity).dot(intent);
        if z.heading_error(intent).abs() > 1.15 || approach < -0.35 {
            return None;
        }
        let distance = if intercept || vault {
            let stand_off = if intercept && !vault && z.hero.is_some() && melee(&z.kind).is_none() {
                // Don't land inside the distance that immediately triggers
                // a retreat. Stay on foot when there's no room for a leap.
                let room = crate::spacing::close_firing_distance(z) + 0.36;
                if gap - room < 0.9 {
                    return None;
                }
                room
            } else if intercept {
                (z.d.range * 0.94).clamp(1.49, 2.5)
            } else {
                0.94
            };
            (gap - stand_off).clamp(0.9, 4.55)
        } else {
            gap.min(3.3)
        };
        let to = self
            .world
            .ground_position(flat(z.pos) + intent * distance, z.d.radius);
        if self.hazard_at(to, z.d.radius, z.ally) {
            return None;
        }
        let launch = (speed + 1.3)
            .min(approach.max(2.5) + 2.6)
            .min(if agile { 8.6 } else { 6.7 });
        let jump = Jump {
            from: z.pos,
            to,
            elapsed: 0.,
            duration: (distance / launch).clamp(0.41, 0.70),
            height: if vault {
                1.52
            } else if agile {
                1.14
            } else {
                0.78
            },
        };
        let blocked = self.jump_blocked(z, to, |b, target| {
            let Some(mut other) = b.motion.jump else {
                return false;
            };
            // Both update loops visit the squads in index order, allies
            // first. Compare arcs from the start of the same physics tick.
            let moved = match (target, who) {
                (Target::Ally(i), Target::Ally(j)) | (Target::Enemy(i), Target::Enemy(j)) => i < j,
                (Target::Ally(_), Target::Enemy(_)) => true,
                _ => false,
            };
            if moved {
                other.elapsed = (other.elapsed - dt).max(0.);
            }
            jump.crosses(z, &other, b)
        });
        (!blocked && jump.fits(&self.world, z)).then_some(jump)
    }
    /// Settle every grounded character after crowd displacement and before
    /// taking the gait sample. Frozen/idle bots must also obey gravity.
    pub(crate) fn settle_ground_bots(&mut self, dt: f32) {
        if self.world.walkable.is_empty() {
            return;
        }
        let mut landed = Vec::new();
        for (who, z) in self
            .enemies
            .iter_mut()
            .enumerate()
            .map(|(i, z)| (Target::Enemy(i), z))
            .chain(
                self.allies
                    .iter_mut()
                    .enumerate()
                    .map(|(i, z)| (Target::Ally(i), z)),
            )
        {
            if z.d.fly || self.guest_ids.contains(&Some(z.id)) {
                continue;
            }
            let floor = self.world.support_below(z.pos, z.d.radius, z.pos.y);
            z.motion.ground_y = floor;
            if z.motion.jump.is_some() || z.leap.is_some() {
                continue;
            }
            if z.pos.y > floor + 0.003 {
                z.motion.fall_speed -= 23. * dt;
                let old = z.pos.y;
                z.pos.y = (old + z.motion.fall_speed * dt).max(floor);
                z.velocity.y = (z.pos.y - old) / dt;
                if z.pos.y <= floor + 0.003 {
                    z.pos.y = floor;
                    z.motion.fall_speed = 0.;
                    z.via = None;
                    z.repath = 0.;
                    if z.hp > 0. {
                        landed.push((who, z.pos + Vec3::Y * 0.2));
                    }
                }
            } else {
                z.pos.y = floor;
                z.motion.fall_speed = 0.;
            }
        }
        for (who, foot) in landed {
            self.npc_sound(who, "npc_land", 0.5, Some(foot));
        }
    }

    /// An ally caught in an updraft keeps its real movement direction.
    /// Select the longest safe landing in that direction; no new movement
    /// order or forced turn is introduced by the current.
    pub(crate) fn ride_current(&self, z: &Enemy) -> Option<Jump> {
        if !z.valid()
            || !z.grounded()
            || self.is_human_id(z.id)
            || z.frozen > 0.
            || z.d.boss
            || z.d.fly
        {
            return None;
        }
        let velocity = flat(z.velocity).clamp_length_max(7.);
        let drift = velocity * 0.83;
        for scale in [1., 0.72, 0.42, 0.] {
            let to = self
                .world
                .ground_position(z.pos + drift * scale, z.d.radius);
            if self.hazard_at(to, z.d.radius, z.ally)
                || self.occupied_landing(z, to)
                || self
                    .world
                    .bases
                    .as_ref()
                    .is_some_and(|rooms| rooms.iter().any(|r| r.inside(to)))
                || self.player.hp > 0.
                    && dist(self.player.pos, to) < PLAYER_RADIUS + z.d.radius + 0.12
                    && (z.ally || self.sees(z, Target::Player, COMBAT_VISION_RANGE))
            {
                continue;
            }
            let jump = Jump {
                from: z.pos,
                to,
                elapsed: 0.,
                duration: 1.18,
                height: 2.05,
            };
            if jump.fits(&self.world, z) {
                return Some(jump);
            }
        }
        None
    }

    pub(crate) fn orchid_glide(&self, z: &Enemy, threat: Vec3) -> Option<Jump> {
        if !z.grounded() || z.frozen > 0. {
            return None;
        }
        let mut away = flat(z.pos - threat).normalize_or_zero();
        if away == Vec3::ZERO {
            away = Vec3::new(-z.angle.sin(), 0., -z.angle.cos());
        }
        let side = Vec3::new(away.z, 0., -away.x);
        for dir in [
            away,
            (away + side).normalize(),
            (away - side).normalize(),
            side,
            -side,
        ] {
            for distance in [5.8, 4.6, 3.8] {
                let to = self
                    .world
                    .ground_position(z.pos + dir * distance, z.d.radius);
                if self.hazard_at(to, z.d.radius, z.ally)
                    || self
                        .world
                        .bases
                        .as_ref()
                        .is_some_and(|rooms| rooms.iter().any(|r| r.inside(to)))
                    || self.occupied_landing(z, to)
                    || self.player.hp > 0.
                        && dist(self.player.pos, to) < crate::PLAYER_RADIUS + z.d.radius + 0.12
                        && (z.ally || self.sees(z, Target::Player, COMBAT_VISION_RANGE))
                {
                    continue;
                }
                let jump = Jump {
                    from: z.pos,
                    to,
                    elapsed: 0.,
                    duration: 2.3,
                    height: 3.0,
                };
                if jump.fits(&self.world, z) {
                    return Some(jump);
                }
            }
        }
        None
    }

    /// Pull at bounded speed, with the same clearance as a walking body.
    /// Returns whether the endpoint was reached or further travel is blocked.
    pub(crate) fn tow_bot(&mut self, who: Target, delta: Vec3, dt: f32) -> bool {
        let z = self.bot(who);
        if !z.grounded() || z.frozen > 0. {
            return true;
        }
        let from = z.pos;
        let mut pos = from;
        self.world.move_ground_body(
            &mut pos,
            delta.clamp_length_max(12. * dt),
            z.d.radius,
            z.d.height,
        );
        if let Some(room) = self.base(!z.ally) {
            room.repel(&mut pos, z.d.radius);
        }
        let ground = self.world.support_below(pos, z.d.radius, pos.y);
        let blocked = dist(pos, from) < dt * 0.20;
        let a = self.bot_mut(who);
        a.pos = pos;
        a.motion.ground_y = ground;
        a.motion.intent = None;
        a.motion.turn_intent = None;
        a.velocity = (pos - from) / dt.max(0.0001);
        a.moving = (flat(a.velocity).length() / 7.).min(1.);
        a.running = a.moving;
        a.via = None;
        a.repath = 0.;
        blocked || !a.grounded()
    }

    pub(crate) fn travel(&mut self, who: Target, wish: Vec3, speed: f32, running: bool, dt: f32) {
        let z = self.bot(who);
        let start = z.pos;
        let mut pos = start;
        let mut motion = z.motion;
        let mut landed = false;
        if motion.jump.is_none() {
            motion.jump = self.jump_path(who, wish.normalize_or_zero(), wish.length(), dt);
            if motion.jump.is_some() {
                motion.jump_after = self.time + 3.15 + z.phase * 0.25;
            }
        }
        if let Some(mut jump) = motion.jump {
            motion.intent = None;
            motion.turn_intent = None;
            jump.elapsed += dt;
            let t = (jump.elapsed / jump.duration).min(1.);
            pos = jump.at(t);
            landed = t >= 1.;
            motion.jump = (!landed).then_some(jump);
        } else {
            motion.intent = Some(GroundIntent {
                from: start,
                direction: if wish.length() > 0.4 * speed {
                    flat(wish).normalize_or_zero()
                } else {
                    Vec3::ZERO
                },
            });
            let mut desired = self.avoid_moving(z, wish);
            if !z.d.fly {
                desired = ground_velocity(desired, z.angle, speed, z.travel_pace());
            }
            let reaction = if z.evading(self.time) {
                18.
            } else if running {
                12.
            } else {
                9.
            };
            let ordinary_gunner = self.teams
                && z.hero.is_some()
                && melee(&z.kind).is_none()
                && !z.d.fly
                && !z.buried()
                && !z.evading(self.time)
                && !matches!(z.tactic, Tactic::Cover | Tactic::Retreat);
            let current = flat(z.velocity);
            let mut velocity = if ordinary_gunner {
                let committed =
                    commit_ground_direction(&mut motion.turn_intent, current, desired, self.time);
                if committed == Vec3::ZERO && desired != Vec3::ZERO {
                    // Deliberate braking is not a blocked path.
                    motion.intent = None;
                }
                desired = committed;
                ground_transition(current, desired, reaction, dt)
            } else {
                motion.turn_intent = None;
                current.lerp(desired, 1. - (-reaction * dt).exp())
            };
            if !z.d.fly {
                velocity = ground_velocity(velocity, z.angle, speed, z.travel_pace());
            }
            // Reserve clearance for the next downstroke. A flier should
            // never dip into a crate it crossed at the top of its arc.
            let base = if z.d.fly {
                z.pos.y.min(FLIGHT_FLOOR)
            } else {
                z.pos.y
            };
            if z.grounded() {
                self.world
                    .move_ground_body(&mut pos, velocity * dt, z.d.radius, z.d.height);
            } else {
                self.world.move_body_height(
                    &mut pos,
                    velocity * dt,
                    z.d.radius,
                    base,
                    z.d.height + (z.pos.y - base),
                );
            }
        }
        if !self.world.walkable.is_empty() {
            motion.ground_y = self.world.support_below(pos, z.d.radius, pos.y);
        }
        let a = self.bot_mut(who);
        a.motion = motion;
        a.pos = pos;
        a.velocity = (pos - start) / dt;
        let actual = flat(a.velocity).length();
        a.moving = (actual / speed.max(0.1)).min(1.);
        let forward = Vec3::new(a.angle.sin(), 0., a.angle.cos());
        let advancing = flat(a.velocity).dot(forward);
        a.running = if running {
            ((advancing / a.travel_pace() - 2.8) / 2.2).clamp(0., 1.) * a.moving
        } else {
            0.
        };
        if landed {
            a.motion.fall_speed = 0.;
            a.via = None;
        }
        if landed || a.via.is_some_and(|v| dist(pos, v) < 0.28) {
            a.repath = 0.;
        }
        if landed && !a.d.fly && !a.hidden() {
            let foot = pos + Vec3::Y * 0.2;
            let heavy = a.d.boss || a.d.radius > 0.65;
            self.npc_sound(who, "npc_land", if heavy { 0.8 } else { 0.5 }, Some(foot));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jump_crossing_checks_body_height_and_the_remaining_flight() {
        let mut g = Game::new(Config::default(), 31);
        let z = g.squad_member(
            data().plants.iter().find(|h| h.id == "bambu").unwrap(),
            true,
            1,
        );
        let forward = Jump {
            from: Vec3::NEG_Z * 2.,
            to: Vec3::Z * 2.,
            duration: 0.6,
            elapsed: 0.,
            height: 1.,
        };
        let across = Jump {
            from: Vec3::NEG_X * 2.,
            to: Vec3::X * 2.,
            ..forward
        };
        assert!(forward.crosses(&z, &across, &z));
        let late = Jump {
            elapsed: 0.48,
            ..across
        };
        assert!(!forward.crosses(&z, &late, &z));
        let rise = Vec3::Y * (z.d.height + 0.2);
        let upper = Jump {
            from: across.from + rise,
            to: across.to + rise,
            ..across
        };
        assert!(!forward.crosses(&z, &upper, &z));
        assert!(!upper.crosses(&z, &forward, &z));
    }

    #[test]
    fn updraft_uses_actual_travel_and_rejects_blocked_clearance_or_an_airborne_bot() {
        let mut g = Game::new(Config::default(), 31);
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.world.bases = None;
        g.player.pos = -Vec3::Z * 10.;
        g.enemies.clear();
        g.allies.clear();
        let herb = data().plants.iter().find(|h| h.id == "bambu").unwrap();
        let mut z = g.squad_member(herb, true, 1);
        z.hp = z.hp_max;
        z.pos = Vec3::ZERO;
        z.velocity = Vec3::X * 3.;
        z.angle = 0.;
        let jump = g.ride_current(&z).unwrap();
        assert!(jump.to.x > 1.9 && jump.to.z.abs() < 0.01);
        z.motion.jump = Some(jump);
        assert!(g.ride_current(&z).is_none());
        z.motion.jump = None;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.,
            w: 12.,
            d: 12.,
            h: 2.3,
            base: 2.1,
            shape: 0,
        });
        assert!(g.ride_current(&z).is_none());
    }

    #[test]
    fn orchid_landing_only_avoids_visible_foes_and_her_teammates() {
        let mut g = Game::new(
            Config {
                plant: "pitaya".into(),
                ..Default::default()
            },
            31,
        );
        g.world.obstacles.clear();
        g.world.bases = None;
        g.world.walkable.clear();
        g.enemies.clear();
        g.allies.clear();
        g.player.pos = Vec3::X * 12.;
        let orchid = data().plants.iter().find(|h| h.id == "orquidea").unwrap();
        let mut z = g.squad_member(orchid, false, 0);
        z.hp = z.hp_max;
        z.pos = Vec3::ZERO;
        z.angle = 0.;
        g.enemies.push(z.clone());
        let landing = |game: &Game| game.orchid_glide(&z, Vec3::NEG_Z).unwrap().to;
        let clear = landing(&g);
        g.player.pos = clear;
        assert_ne!(landing(&g), clear);
        let mut turned = z.clone();
        turned.angle = std::f32::consts::PI;
        assert_eq!(g.orchid_glide(&turned, Vec3::NEG_Z).unwrap().to, clear);
        g.player.bonus_time = 2.;
        assert!(g.hidden());
        assert_eq!(landing(&g), clear);

        let mut rival = z.clone();
        rival.id += 1;
        rival.ally = true;
        rival.kind = "pitaya".into();
        rival.pos = clear;
        g.allies.push(rival);
        assert_ne!(landing(&g), clear);
        assert_eq!(g.orchid_glide(&turned, Vec3::NEG_Z).unwrap().to, clear);
        g.allies[0].bonus_time = 2.;
        assert_eq!(landing(&g), clear);
        let mut mate = g.allies.remove(0);
        mate.ally = false;
        g.enemies.push(mate);
        assert_ne!(landing(&g), clear);
    }

    #[test]
    fn step_contacts_follow_the_same_phase_through_walking_turning_and_running() {
        use std::f32::consts::{PI, TAU};
        let mut game = Game::new(Config::default(), 19);
        game.enemies.clear();
        game.allies.clear();
        let i = game.add_enemy("marujo", Vec3::ZERO);
        game.enemies[i].phase = 1.17;
        game.enemies[i].angle = 0.;
        let dt = 1. / 60.;
        let mut quiet = Vec::new();
        let mut loud = Vec::new();
        for (forward, turn, run, frames) in [
            (1.8, 0., 0., 60),
            (0., 3., 0., 30),
            (6., 0., 1., 60),
            (-2.1, 0., 1., 30),
        ] {
            for _ in 0..frames {
                game.begin_gait_tick();
                let z = &mut game.enemies[i];
                let (before, _, _) = z.gait().unwrap();
                z.angle += turn * dt;
                z.pos += Vec3::new(z.angle.sin(), 0., z.angle.cos()) * (forward * dt);
                z.running = run;
                game.events.clear();
                game.finish_gait_tick(dt);
                let (after, _, _) = game.enemies[i].gait().unwrap();
                let next = before + (after - before).rem_euclid(TAU);
                let expected = (next / PI).floor() > (before / PI).floor();
                let mut events = game.events.iter().filter(|e| e.name == "npc_step");
                let contact = events.next();
                assert_eq!(contact.is_some(), expected, "{before} → {after}");
                assert!(events.next().is_none());
                if let Some(event) = contact {
                    assert_eq!(event.id, game.enemies[i].id);
                    if forward == 1.8 {
                        quiet.push(event.volume);
                    }
                    if forward == 6. {
                        loud.push(event.volume);
                    }
                }
            }
        }
        assert!(quiet.len() >= 2 && loud.len() >= 3);
        assert!(
            loud.iter().sum::<f32>() / loud.len() as f32
                > quiet.iter().sum::<f32>() / quiet.len() as f32
        );
    }

    #[test]
    fn gait_freezes_in_flight_teleport_and_stun_and_resumes_at_contact() {
        use std::f32::consts::PI;
        let mut z = Enemy::default();
        z.hp = 20.;
        z.d.height = 1.85;
        z.phase = PI * 0.82;
        let dt = 1. / 60.;
        z.begin_gait();
        let before = z.gait().unwrap().0;
        z.pos.y = 1.;
        z.pos.z += 0.2;
        assert_eq!(z.finish_gait(dt), None);
        assert_eq!(z.gait().unwrap().0, before);
        z.begin_gait();
        z.pos.z += 0.2;
        assert_eq!(z.finish_gait(dt), None);
        assert_eq!(z.gait().unwrap().0, before);
        z.begin_gait();
        z.pos.y = 0.;
        z.frozen = 1.;
        assert_eq!(z.finish_gait(dt), None);
        assert_eq!(z.gait().unwrap().0, PI);
        z.begin_gait();
        z.pos.z += 0.2;
        assert_eq!(z.finish_gait(dt), None);
        assert_eq!(z.gait().unwrap().0, PI);
        z.frozen = 0.;
        z.begin_gait();
        z.pos.z += 10.;
        assert_eq!(z.finish_gait(dt), None);
        assert_eq!(z.gait().unwrap().0, PI);
        z.begin_gait();
        z.pos.z += 0.05;
        z.finish_gait(dt);
        assert!(z.gait().unwrap().0 > PI);
        // Respawn resets the complete locomotion snapshot.
        z.motion = Motion::default();
        assert_eq!(z.finish_gait(dt), None);
        assert_eq!(z.gait().unwrap().0, before);
    }

    #[test]
    fn retreat_commits_to_the_destination_after_reaching_a_waypoint() {
        let mut z = Enemy::default();
        z.tactic = Tactic::Retreat;
        z.via = Some(Vec3::X * 0.4);
        z.plan = Some(Vec3::X * 8.);
        assert!(z.moving_to_cover());
        z.pos = Vec3::X * 7.8;
        assert!(!z.moving_to_cover());
    }

    #[test]
    fn ordinary_travel_scales_the_whole_roster_in_every_direction_but_not_dash() {
        let mut game = Game::new(Config::default(), 11);
        game.world.obstacles.clear();
        let dt = 1. / 60.;
        for hero in data().plants.iter().chain(&data().fighters) {
            game.hero = hero;
            for side in [-1_f32, 0., 1.] {
                for forward in [-1_f32, 0., 1.] {
                    if side == 0. && forward == 0. {
                        continue;
                    }
                    for sprint in [false, true] {
                        game.player = Player::new(hero);
                        game.player.pos = Vec3::ZERO;
                        game.player.sprint = if sprint { 1. } else { 0. };
                        let input = Input {
                            side,
                            forward,
                            sprint,
                            ..Default::default()
                        };
                        for _ in 0..30 {
                            game.move_player(dt, &input);
                        }
                        let speed = if hero.id == "marujo" {
                            4.5
                        } else {
                            hero.speed * WALK_PACE
                        };
                        let expected = speed * 0.5 * if sprint { 1.48 } else { 1. };
                        let walked = flat(game.player.pos).length();
                        assert!(
                            (walked - expected).abs() < 0.001,
                            "{} {side}/{forward} sprint {sprint} {walked} vs {expected}",
                            hero.id
                        );
                    }
                    game.player = Player::new(hero);
                    game.player.pos = Vec3::ZERO;
                    game.move_player(
                        dt,
                        &Input {
                            side,
                            forward,
                            dash: true,
                            ..Default::default()
                        },
                    );
                    assert!(
                        (flat(game.player.velocity).length() - targeting::DASH_SPEED).abs() < 0.001
                    );
                }
            }
        }
    }

    #[test]
    fn evasive_jump_keeps_its_takeoff_window_at_the_new_pace() {
        let mut g = Game::new(Config::default(), 31);
        g.world.obstacles.clear();
        g.world.bases = None;
        g.world.walkable.clear();
        g.enemies.clear();
        g.allies.clear();
        g.player.pos = Vec3::X * 12.;
        let i = g.add_enemy("sprinter", Vec3::ZERO);
        let z = &mut g.enemies[i];
        z.angle = 0.;
        z.plan = Some(Vec3::Z * 5.);
        z.tactic = Tactic::Retreat;
        z.motion.evade_until = g.time + 1.;
        let pace = z.travel_pace();
        assert_eq!(pace, WALK_PACE);
        let who = Target::Enemy(i);
        assert!(g.jump_path(who, Vec3::Z, 2.3 * pace, 1. / 60.).is_none());
        let speed = 2.7 * pace;
        g.travel(who, Vec3::Z * speed, speed, true, 1. / 60.);
        assert!(g.enemies[i].motion.jump.is_some());
        g.enemies[i].rush = 0.5;
        assert_eq!(g.enemies[i].travel_pace(), 1.);
    }

    #[test]
    fn ground_speed_depends_on_body_direction() {
        for angle in [0_f32, 1.2, -2.5] {
            let forward = Vec3::new(angle.sin(), 0., angle.cos());
            let side = Vec3::new(forward.z, 0., -forward.x);
            for speed in [2., 8.] {
                let velocity =
                    |dir, pace| ground_velocity(dir * speed * pace, angle, speed * pace, pace);
                for dir in [
                    forward,
                    side,
                    -side,
                    -forward,
                    side - forward,
                    side + forward,
                ] {
                    let expected = velocity(dir, 1.) * WALK_PACE;
                    assert!(expected.length() > 0.5);
                    assert!(velocity(dir, WALK_PACE).distance(expected) < 0.001);
                }
            }
            let top = |dir| ground_velocity(dir * 8., angle, 8., 1.).length();
            assert!((top(forward) - 8.).abs() < 0.001);
            assert!((top(-forward) - 2.35).abs() < 0.001);
            assert!((top(side) - 3.).abs() < 0.001);
        }
    }

    #[test]
    fn team_steering_keeps_its_passing_side_during_a_small_ally_crossing() {
        let mut g = Game::new(Config::default(), 31);
        g.teams = true;
        g.enemies.clear();
        g.allies.clear();
        g.world.obstacles.clear();
        g.time = 10.;
        let i = g.add_enemy("cuspidor", Vec3::ZERO);
        let j = g.add_enemy("cuspidor", Vec3::new(-0.08, 0., 2.));
        let mut z = g.enemies[i].clone();
        z.hero = data().fighters.iter().find(|h| h.id == "cuspidor");
        z.velocity = Vec3::new(0.8, 0., 3.8);
        let wish = Vec3::Z * 4.;
        assert!(g.avoid_moving(&z, wish).x > 0.);
        g.enemies[j].pos.x = 0.08;
        assert!(g.avoid_moving(&z, wish).x > 0.);

        // Physical clearance and urgent evasion can still change the side.
        z.motion.evade_until = g.time + 1.;
        assert!(g.avoid_moving(&z, wish).x < 0.);
        z.motion.evade_until = 0.;
        g.world.obstacles.push(Obstacle {
            x: 0.9,
            z: 0.,
            w: 0.1,
            d: 1.5,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        assert!(g.avoid_moving(&z, wish).x < 0.);
    }

    #[test]
    fn team_ground_turn_brakes_a_ranged_gunner_then_reaches_the_new_speed() {
        let mut g = Game::new(Config::default(), 31);
        g.teams = true;
        g.enemies.clear();
        g.allies.clear();
        g.world.obstacles.clear();
        g.time = 10.;
        let i = g.add_enemy("cuspidor", Vec3::ZERO);
        let t = Target::Enemy(i);
        let z = &mut g.enemies[i];
        z.hero = data().fighters.iter().find(|h| h.id == "cuspidor");
        z.angle = 0.;
        z.tactic = Tactic::Flank;
        let lateral = 3. * WALK_PACE;
        z.velocity = Vec3::X * lateral;
        let dt = 1. / 60.;
        // Before the braking impulse can spend the initial momentum,
        // reversing a command must not reverse the actual velocity.
        for _ in 0..(lateral / (18. * dt)).floor() as usize {
            let before = g.bot(t).velocity.x;
            g.travel(t, -Vec3::X * 3., 5., false, dt);
            let after = g.bot(t).velocity.x;
            assert!(after > 0.);
            assert!((before - after) / dt < 18.1, "{before} to {after}");
        }
        for _ in 0..40 {
            g.travel(t, -Vec3::X * 3., 5., false, dt);
        }
        let z = g.bot(t);
        assert!(z.velocity.x < -lateral + 0.1 && z.pos.x < -0.6);

        // Stopping should plant the feet, not extend the slower turn into
        // a long drift after the destination has been reached.
        let before = z.pos;
        for _ in 0..8 {
            g.travel(t, Vec3::ZERO, 5., false, dt);
        }
        assert!(g.bot(t).velocity.length() < 0.01);
        assert!(dist(g.bot(t).pos, before) < 0.16);
    }

    #[test]
    fn team_ground_turn_preserves_urgent_retreats_and_melee_response() {
        let mut g = Game::new(Config::default(), 31);
        g.teams = true;
        g.enemies.clear();
        g.allies.clear();
        g.world.obstacles.clear();
        g.time = 10.;
        let i = g.add_enemy("cuspidor", Vec3::ZERO);
        let t = Target::Enemy(i);
        let dt = 1. / 60.;
        for (id, tactic) in [("cuspidor", Tactic::Retreat), ("marujo", Tactic::Attack)] {
            let z = &mut g.enemies[i];
            z.kind = id.into();
            z.hero = data().fighters.iter().find(|h| h.id == id);
            z.angle = 0.;
            z.tactic = tactic;
            let lateral = 3. * WALK_PACE;
            z.velocity = Vec3::X * lateral;
            g.travel(t, -Vec3::X * lateral, 5., false, dt);
            let change = lateral - g.bot(t).velocity.x;
            assert!(change > 18. * dt + 0.1, "{id}: {change}");
        }
    }

    #[test]
    fn team_ground_turn_rejects_a_transient_second_reversal_but_accepts_a_committed_one() {
        let mut g = Game::new(Config::default(), 31);
        g.teams = true;
        g.enemies.clear();
        g.allies.clear();
        g.world.obstacles.clear();
        g.time = 10.;
        let i = g.add_enemy("cuspidor", Vec3::ZERO);
        let t = Target::Enemy(i);
        let z = &mut g.enemies[i];
        z.hero = data().fighters.iter().find(|h| h.id == "cuspidor");
        z.angle = 0.;
        z.tactic = Tactic::Flank;
        let lateral = 3. * WALK_PACE;
        z.velocity = Vec3::X * lateral;
        let dt = 1. / 60.;
        let step = |g: &mut Game, wish| {
            g.time += dt;
            g.travel(t, wish * lateral, 5., false, dt);
        };
        for _ in 0..20 {
            step(&mut g, -Vec3::X);
        }
        assert!(g.bot(t).velocity.x < -0.75 * lateral);
        for _ in 0..5 {
            step(&mut g, Vec3::X);
            assert!(g.bot(t).velocity.x <= 0., "reversed during a brief command");
        }
        for _ in 0..3 {
            step(&mut g, -Vec3::X);
        }
        assert!(g.bot(t).velocity.x < 0.);

        for _ in 0..20 {
            step(&mut g, Vec3::X);
        }
        assert!(
            g.bot(t).velocity.x > 0.60 * lateral,
            "persistent route was never accepted"
        );
    }

    #[test]
    fn rectangular_bounds_allow_bot_travel_crowd_separation_knockback_and_jumps() {
        let mut g = Game::new(Config::default(), 31);
        g.world.half = [45., 24.];
        g.world.obstacles.clear();
        g.enemies.clear();
        g.allies.clear();
        let i = g.add_enemy("cuspidor", Vec3::X * 32.);
        let t = Target::Enemy(i);
        g.enemies[i].angle = std::f32::consts::FRAC_PI_2;
        g.travel(t, Vec3::X * 4., 5., false, 0.2);
        assert!(g.bot(t).pos.x > 32.5);
        let p = g.bot(t).pos;
        let j = g.add_enemy("cuspidor", p + Vec3::X * 0.1);
        g.resolve_crowd();
        let a = &g.enemies[i];
        let b = &g.enemies[j];
        assert!(a.pos.x > 31. && b.pos.x > 31.);
        assert!(dist(a.pos, b.pos) >= a.d.radius + b.d.radius);

        let jump = Jump {
            from: a.pos,
            to: Vec3::X * 43.,
            duration: 0.5,
            elapsed: 0.,
            height: 0.9,
        };
        assert!(jump.fits(&g.world, a));
        assert!(!Jump {
            to: Vec3::X * 46.,
            ..jump
        }
        .fits(&g.world, a));
        g.enemies[i].knockback(&g.world, Vec3::X * 20.);
        let a = &g.enemies[i];
        assert!((a.pos.x - (45. - a.d.radius)).abs() < 0.001);
    }
}
