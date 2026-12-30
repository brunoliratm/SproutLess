use super::*;
use broto_sim::{
    ballistics::{keg_path, KEG_RADIUS},
    space::{visible_segment, wall_distance},
    Bullet, Field,
};

/// Sample the weapon once. Keep the authoritative contact at the end of the
/// shot, and fall back to its physical origin if the cosmetic offset is blocked.
pub(super) fn safe_origin(game: &Game, physical: Vec3, candidate: Vec3, contact: Vec3) -> Vec3 {
    if candidate.is_finite()
        && visible_segment(&game.world.obstacles, physical, candidate, 0.)
        && visible_segment(&game.world.obstacles, candidate, contact, 0.)
    {
        candidate
    } else {
        physical
    }
}

pub(super) fn clipped_end(game: &Game, start: Vec3, end: Vec3) -> Vec3 {
    let delta = end - start;
    let length = delta.length();
    if length <= 0.001 {
        return start;
    }
    start + delta / length * wall_distance(&game.world.obstacles, start, delta / length, length, 0.)
}

pub(super) struct ProjectileVisual {
    physical: Vec3,
    origin: Vec3,
    shooter: Option<u64>,
    mouth: Vec3,
    external: bool,
    blend_distance: f32,
    pub(super) last: Vec3,
    contacted: bool,
    keg_rotation: Option<Quat>,
    color: Vec3,
    radius: f32,
}

impl ProjectileVisual {
    fn new(game: &Game, event: &Event, candidate: Vec3) -> Self {
        let physical = event.a;
        let origin = safe_origin(game, physical, candidate, physical);
        let external = event.actor.is_some_and(|id| id != 0);
        let blend_distance = if external {
            (event.b.length() * 0.105).clamp(2., 3.)
        } else {
            2.
        };
        Self {
            physical,
            origin,
            shooter: event.actor,
            mouth: origin,
            external,
            blend_distance,
            last: physical,
            contacted: false,
            keg_rotation: None,
            color: color(&event.color),
            radius: event.r,
        }
    }

    pub(super) fn primary_barrel(&self, b: &Bullet, bore: Quat, view: EffectView) -> (Quat, f32) {
        let travel = b.pos.distance(self.physical);
        let duration = travel / b.v.length().max(1.);
        if let Some(wrist) = self.keg_rotation {
            return (
                turning_keg(Some(wrist), b.v, duration / 0.54, view.simple()),
                keg_size(Some(wrist), b.size, duration / 0.21),
            );
        }

        // The foreground launcher is drawn through a separate projection.
        // Fit the round to its bore until it clears the rim, then match the
        // world shell. Spin starts at release, independent of the scene clock.
        let start = if view.first_person && self.shooter == Some(0) {
            0.058
        } else {
            0.118
        };
        let t = (travel / 2.8).min(1.);
        let radius = start + (b.size - start) * t * t * (3. - 2. * t);
        let spin = if view.simple() {
            0.
        } else {
            (duration - 0.035).max(0.) * 9.
        };
        (bore * Quat::from_rotation_x(spin), radius)
    }

    pub(super) fn position(&self, game: &Game, physical: Vec3, bounced: bool) -> Vec3 {
        if bounced || self.contacted {
            return physical;
        }
        let fraction = (physical.distance(self.physical) / self.blend_distance).clamp(0., 1.);
        let weight = if self.external {
            // Match the emitters for more than a single frame, especially
            // at high projectile speed. Smooth first and last derivatives.
            1. - fraction * fraction * (3. - 2. * fraction)
        } else {
            (1. - fraction).powi(2)
        };
        let candidate = physical + (self.origin - self.physical) * weight;
        if weight > 0.
            && self.origin != self.physical
            && visible_segment(&game.world.obstacles, self.origin, candidate, 0.)
        {
            safe_origin(game, physical, candidate, physical)
        } else {
            physical
        }
    }

    pub(super) fn direction(&self, game: &Game, bullet: &Bullet, pos: Vec3) -> Vec3 {
        let velocity = bullet.v.normalize_or(Vec3::Y);
        let distance = bullet.pos.distance(self.physical);
        if !self.external
            || bullet.bounced
            || self.contacted
            || self.origin == self.physical
            || distance > self.blend_distance + 0.055
        {
            return velocity;
        }
        let travel = distance.min(0.055);
        if travel < 0.001 {
            return velocity;
        }
        let prior = self.position(game, bullet.pos - velocity * travel, false);
        (pos - prior).normalize_or(velocity)
    }

    pub(super) fn external(&self) -> bool {
        self.external
    }

    /// A brief, faint exhaust link bridges the physical trail to the
    /// recoiling outlet. The projectile itself keeps its frozen trajectory.
    pub(super) fn launch_connection(
        &self,
        game: &Game,
        bullet: &Bullet,
        tail: Vec3,
    ) -> Option<(Vec3, f32)> {
        if !self.external || bullet.bounced || self.contacted {
            return None;
        }
        let elapsed = bullet.pos.distance(self.physical) / bullet.v.length().max(1.);
        let phase = ((elapsed - 0.048) / 0.083).clamp(0., 1.);
        let opacity = 1. - phase * phase * (3. - 2. * phase);
        if opacity < 0.015 {
            return None;
        }
        let mouth = safe_origin(game, self.origin, self.mouth, tail);
        let root = clipped_end(game, tail, mouth);
        (0.0001..=0.64)
            .contains(&root.distance_squared(tail))
            .then_some((root, opacity))
    }

    pub(super) fn tail(&self, game: &Game, bullet: &Bullet, pos: Vec3) -> Vec3 {
        // Preserve the release pose on the first sample, even when the
        // renderer missed several ticks. Never connect it across a long gap.
        if !bullet.bounced && !self.contacted && self.last == self.physical {
            return clipped_end(game, pos, pos + (self.origin - pos).clamp_length_max(1.2));
        }
        let distance = (bullet.v.length() * 0.034).min(1.2);
        let travel = if bullet.bounced || self.contacted {
            distance
        } else {
            bullet.pos.distance(self.physical).min(distance)
        };
        let physical = bullet.pos - bullet.v.normalize_or_zero() * travel;
        clipped_end(game, pos, self.position(game, physical, bullet.bounced))
    }
}

pub(super) struct KegFlight {
    from: Vec3,
    start: Option<Quat>,
    apex: f32,
    delay: f32,
    duration: f32,
    released: bool,
}

fn turning_keg(start: Option<Quat>, direction: Vec3, t: f32, reduced: bool) -> Quat {
    let yaw = direction.x.atan2(direction.z);
    let q = Quat::from_rotation_y(yaw);
    let spin = if reduced { 0. } else { TAU * t };
    // Ease the wrist angle into the arc, then settle upright on the ground.
    let carried = start.unwrap_or(q).slerp(q, (t * 2.).min(1.));
    carried * Quat::from_rotation_x(spin)
}

fn keg_size(start: Option<Quat>, full: f32, t: f32) -> f32 {
    let x = (t * 2.8).clamp(0., 1.);
    let r = if start.is_some() { 0.118 } else { 0.155 };
    r + (full - r) * x * x * (3. - 2. * x)
}

impl KegFlight {
    fn age(field: &Field) -> f32 {
        (field.max - field.life).max(0.)
    }

    fn new(field: &Field, from: Vec3, start: Option<Quat>) -> Self {
        let delay = if field.owner == 0 && start.is_none() {
            0.
        } else {
            broto_sim::KEG_RELEASE
        };
        Self {
            from,
            start,
            apex: 0.,
            delay,
            duration: ((field.max - delay) * 0.68).clamp(0.35, 0.83),
            released: false,
        }
    }

    fn release(&mut self, game: &Game, field: &Field, from: Vec3) {
        // Use the hand unless movement during wind-up took it behind
        // cover. The simulation saved a clear launch point at commitment.
        if let Some(apex) = game.keg_arc(from, field.pos) {
            self.from = from;
            self.apex = apex;
        } else if let Some(apex) = field
            .keg_apex
            .or_else(|| game.keg_arc(self.from, field.pos))
        {
            // A defence put up during the wind-up must not turn the
            // already committed barrel into an invisible explosion.
            self.apex = apex;
        } else {
            return;
        }
        self.released = true;
    }

    fn pose(&self, field: &Field, reduced: bool) -> Option<(Vec3, Quat, f32)> {
        let age = Self::age(field);
        if !self.released || age < self.delay {
            return None;
        }
        let u = ((age - self.delay) / self.duration).clamp(0., 1.);
        Some((
            keg_path(self.from, field.pos, self.apex, u),
            turning_keg(self.start, field.pos - self.from, u, reduced),
            keg_size(self.start, KEG_RADIUS, u),
        ))
    }
}

impl Props {
    pub fn begin_poses(&mut self) {
        std::mem::swap(&mut self.muzzles, &mut self.previous_muzzles);
        self.muzzles.clear();
        self.paired_muzzles.clear();
        self.keg_rotations.clear();
    }

    pub fn set_barrels(&mut self, id: u64, pair: [Vec3; 2]) {
        if pair.iter().all(|p| p.is_finite()) && pair[0].distance_squared(pair[1]) > 0.001 {
            self.paired_muzzles.insert(id, pair);
        }
    }

    pub fn set_keg_rotation(&mut self, id: u64, q: Quat) {
        self.keg_rotations.insert(id, q);
    }

    pub fn set_muzzle(&mut self, id: u64, at: Vec3) {
        if at.is_finite() {
            self.muzzles.insert(id, at);
        }
    }

    pub fn muzzle(&self, id: u64) -> Option<Vec3> {
        self.muzzles.get(&id).copied()
    }

    pub(super) fn weapon_origin(
        &self,
        game: &Game,
        actor: Option<u64>,
        physical: Vec3,
        contact: Vec3,
        player_muzzle: Vec3,
    ) -> Vec3 {
        let candidate = match actor {
            Some(0) => player_muzzle,
            Some(id) => self
                .muzzle(id)
                .or_else(|| {
                    // An actor can disappear on the very tick its shot is
                    // released. Reuse at most the immediately preceding pose,
                    // and only if its device is still near the physical shot.
                    self.previous_muzzles
                        .get(&id)
                        .copied()
                        .filter(|p| p.distance_squared(physical) < 2.25)
                })
                .unwrap_or(physical),
            None => physical,
        };
        safe_origin(game, physical, candidate, contact)
    }

    fn projectile_origin(
        &self,
        game: &Game,
        actor: Option<u64>,
        physical: Vec3,
        direction: Vec3,
        contact: Vec3,
        muzzle: Vec3,
    ) -> Vec3 {
        if let Some([left, right]) = actor.and_then(|id| self.paired_muzzles.get(&id)).copied() {
            // On twin weapons prefer the side of the physical release. A
            // centred salvo may specify the side only in its firing angle.
            let side = right - left;
            let span = side.length();
            let offset = (physical - (left + right) * 0.5).dot(side / span);
            let right_side = if offset.abs() > span * 0.15 {
                offset > 0.
            } else {
                direction.dot(side) > 0.
            };
            safe_origin(
                game,
                physical,
                if right_side { right } else { left },
                contact,
            )
        } else {
            self.weapon_origin(game, actor, physical, contact, muzzle)
        }
    }

    pub(super) fn projectile_event(&mut self, game: &Game, event: &Event, muzzle: Vec3) -> bool {
        if event.kind == "launch" {
            // A late or repeated cue must not re-anchor an already visible
            // projectile to a later pose of the shooter.
            if self.projectiles.contains_key(&event.id) {
                return true;
            }
            let origin =
                self.projectile_origin(game, event.actor, event.a, event.b, event.a, muzzle);
            let mut flight = ProjectileVisual::new(game, event, origin);
            if event.name == "bomba" {
                flight.keg_rotation = event
                    .actor
                    .and_then(|id| self.keg_rotations.get(&id))
                    .copied();
            }
            self.projectiles.insert(event.id, flight);
            if !matches!(event.name.as_str(), "arrow" | "arqueiro" | "bomba") {
                self.effects.push(Effect {
                    kind: "beam".into(),
                    style: "launch".into(),
                    pos: origin,
                    a: origin,
                    b: origin + event.b.normalize_or_zero() * 0.25,
                    shot_direction: event.b.normalize_or_zero(),
                    color: color(&event.color),
                    radius: event.r,
                    life: 0.15,
                    ttl: 0.15,
                    phase: 0.,
                    sweep: Vec::new(),
                    weapon: true,
                    device: false,
                    missed: false,
                    shooter: event.actor,
                    keg_rotation: None,
                });
            }
            return true;
        }
        if event.kind == "contact" {
            if let Some(shot) = self.projectiles.get_mut(&event.id) {
                let from = shot.position(game, shot.last, shot.contacted);
                let from = safe_origin(game, shot.last, from, event.pos);
                let end = clipped_end(game, from, event.pos);
                self.effects.push(Effect {
                    kind: "beam".into(),
                    style: "contact".into(),
                    pos: event.pos,
                    a: from,
                    b: end,
                    shot_direction: (event.pos - from).normalize_or_zero(),
                    color: shot.color,
                    radius: shot.radius,
                    life: 0.18,
                    ttl: 0.18,
                    phase: 0.,
                    sweep: Vec::new(),
                    weapon: true,
                    device: false,
                    missed: event.missed,
                    shooter: event.actor,
                    keg_rotation: None,
                });
                shot.last = event.pos;
                shot.contacted = true;
            }
            return true;
        }
        false
    }

    /// Remote snapshots can contain a newly born bullet before its launch
    /// cue has reached this viewer. A recent bullet already carries the
    /// truthful physical source and owner; recover that launch once.
    pub(super) fn track_visible_projectiles(&mut self, game: &Game, muzzle: Vec3) {
        for b in &game.bullets {
            if let Some(shot) = self.projectiles.get(&b.id) {
                if matches!(
                    b.kind.as_str(),
                    "coco" | "bananeira" | "melancia" | "cebola" | "cuspidor"
                ) && !b.bounced
                    && b.pos.distance(shot.physical) / b.v.length().max(1.) < 0.14
                {
                    if let Some(owner) = shot.shooter.filter(|&id| id != 0) {
                        let origin = shot.origin;
                        let current = self
                            .paired_muzzles
                            .get(&owner)
                            .map(|pair| {
                                pair[usize::from(
                                    pair[1].distance_squared(origin)
                                        < pair[0].distance_squared(origin),
                                )]
                            })
                            .or_else(|| self.muzzle(owner))
                            .filter(|p| p.distance_squared(origin) < 0.81)
                            .unwrap_or(origin);
                        self.projectiles.get_mut(&b.id).unwrap().mouth = current;
                    }
                }
                continue;
            }
            let Some(owner) = b.team_owner.filter(|&id| id != 0) else {
                continue;
            };
            if b.bounced || b.pos.distance(b.source) > (b.v.length() * 0.10).clamp(1., 2.6) {
                continue;
            }
            let origin = self.projectile_origin(game, Some(owner), b.source, b.v, b.pos, muzzle);
            let event = Event {
                actor: Some(owner),
                id: b.id,
                a: b.source,
                b: b.v,
                r: b.size,
                color: broto_sim::shot_color(&b.kind).into(),
                ..Default::default()
            };
            let mut shot = ProjectileVisual::new(game, &event, origin);
            if b.kind == "bomba" {
                shot.keg_rotation = self.keg_rotations.get(&owner).copied();
            }
            self.projectiles.insert(b.id, shot);
        }
    }

    pub(super) fn track_kegs(&mut self, game: &Game, muzzle: Vec3) {
        self.kegs
            .retain(|id, _| game.fields.iter().any(|f| f.id == *id && f.kind == "keg"));
        for field in game.fields.iter().filter(|f| f.kind == "keg") {
            let Some(physical) = field.thrown else {
                continue;
            };
            let start = self.keg_rotations.get(&field.owner).copied();
            let candidate = if field.owner == 0 {
                muzzle
            } else {
                self.muzzle(field.owner).unwrap_or(physical)
            };
            let flight = self
                .kegs
                .entry(field.id)
                .or_insert_with(|| KegFlight::new(field, physical, start));
            if !flight.released && KegFlight::age(field) >= flight.delay {
                flight.start = start.or(flight.start);
                let from = safe_origin(game, physical, candidate, physical);
                flight.release(game, field, from);
            }
        }
    }
}

fn external_shot(e: &Effect) -> bool {
    e.shooter.is_some_and(|id| id != 0)
}

fn external_progress(e: &Effect, f: f32, length: f32) -> f32 {
    if length < 0.85 {
        return 0.;
    }
    // Keep the very first part of the stroke on the mouth for several
    // frames. Only the fading tail retracts after the release is readable.
    let hold = 0.078_f32.min(e.ttl * 0.48);
    let u = (((1. - f) * e.ttl - hold) / (e.ttl - hold)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

/// A cosmetic pulse on an already resolved ray. Its impact cue is independent
/// of the flight, so even a renderer that skips the flight still shows the hit.
struct Pulse {
    tail: Vec3,
    tip: Vec3,
    opacity: f32,
}

impl Pulse {
    fn new(from: Vec3, end: Vec3, age: f32, reach: f32, reduced: bool) -> Option<Self> {
        let distance = end.distance(from);
        if distance < 0.08 {
            return None;
        }
        // The muzzle flash covers release. Move a detached stroke for just
        // a few frames, then consume its tail at the exact clipped contact.
        let flight = if reduced {
            0.
        } else {
            // Keep the head visible on the next 60 Hz frame at close range,
            // but arrive during the initial recoil of a short shot.
            (distance * 0.004).clamp(0.030, 0.074)
        };
        let fade = ((age - flight) / 0.062).clamp(0., 1.);
        if fade >= 1. {
            return None;
        }
        let run = if reduced {
            1.
        } else {
            (age / flight).clamp(0., 1.)
        };
        // The first stroke starts inside the muzzle flash, even for a short
        // kernel or pellet. Its tail only detaches on the following frames.
        let span = reach.min(distance * 0.31);
        let launch = (distance * 0.08).min(0.075);
        let first = span.min(1.7) + launch;
        let front = first + (distance - first) * run;
        let length = span.min(front - launch) * (1. - fade);
        let axis = (end - from) / distance;
        Some(Self {
            tail: from + axis * (front - length),
            tip: from.lerp(end, front / distance),
            opacity: 1. - fade * fade * (3. - 2. * fade),
        })
    }
}

impl DrawList {
    fn muzzle_release(&mut self, game: &Game, e: &Effect, anchor: Vec3, end: Vec3, f: f32) {
        let visible = (f - 0.42).clamp(0., 0.58) / 0.58;
        if visible <= 0. {
            return;
        }
        let axis = e.shot_direction.normalize_or(Vec3::Y);
        let length = (end - anchor).dot(axis).clamp(0., 0.20);
        let reach = clipped_end(
            game,
            anchor,
            anchor + axis * length * (0.55 + visible * 0.45),
        );
        let tint = e.color.lerp(Vec3::ONE, 0.5);
        let core = (e.radius * 0.38).clamp(0.035, 0.072);
        let start = self.0.len();
        self.fade(GLOW, anchor, Vec3::splat(core * 2.1), tint, visible * 0.72);
        self.fade(LIGHT, anchor, Vec3::splat(core), tint, visible * 0.90);
        self.shot_line(anchor, reach, core * 0.61, e.color, visible * 0.54);
        self.shot_line(anchor, reach, core * 0.23, tint, visible * 0.91);
        self.mark_emitters(start, true);
    }

    pub(super) fn shot_line(&mut self, a: Vec3, b: Vec3, width: f32, tone: Vec3, opacity: f32) {
        let start = self.0.len();
        self.line(a, b, width, tone, opacity);
        if self.0.len() > start {
            self.0[start].tracer = true;
        }
    }

    // Thinner, dimmer segments towards the tail. The team colour stays
    // visible behind the hot leading edge even on a crossing shot.
    pub(super) fn shot_wake(
        &mut self,
        tail: Vec3,
        tip: Vec3,
        width: f32,
        team: Vec3,
        tint: Vec3,
        opacity: f32,
    ) {
        let middle = tail.lerp(tip, 0.45);
        self.shot_line(tail, middle, width * 0.43, team, opacity * 0.43);
        self.shot_line(middle, tip, width, team, opacity * 0.78);
        self.shot_line(
            tail.lerp(tip, 0.72),
            tip,
            width * 1.26,
            tint,
            opacity * 0.95,
        );
    }

    pub(super) fn arrow(&mut self, pos: Vec3, q: Quat, c: Vec3) {
        let axis = q * Vec3::Y;
        let shaft_end = pos - axis * 0.77;
        self.add(CONE, pos - axis * 0.077, v(0.053, 0.155, 0.053), c, q, 1.);
        self.add(
            TUBE,
            pos - axis * 0.434,
            v(0.018, 0.66, 0.018),
            color("#9b6428"),
            q,
            1.,
        );
        for j in 0..3 {
            let spin = q * Quat::from_rotation_y(j as f32 * TAU / 3.);
            self.add(
                CHIP,
                shaft_end + spin * v(0.032, 0.076, 0.),
                v(0.034, 0.105, 0.009),
                c,
                spin * Quat::from_rotation_z(0.20),
                1.,
            );
        }
    }

    fn windblade(
        &mut self,
        game: &Game,
        e: &Effect,
        origin: Vec3,
        end: Vec3,
        f: f32,
        reduced: bool,
    ) {
        let ray = end - origin;
        let length = ray.length();
        if length < 0.04 {
            return;
        }
        let axis = ray / length;
        let right = axis.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(axis);
        let opacity = f * f * (3. - 2. * f);
        let width = (length * 0.105).clamp(0.23, 0.78);
        let depth = (length * 0.14).clamp(0.22, 1.12).min(length * 0.78);
        let outer = color("#c5fcec");
        let inner = color("#80dfd7");
        // The leading point reaches the actual contact immediately. A thin
        // inner curve meets the outer edge at the tips, leaving the crescent
        // open and the central aiming direction unobscured.
        let profile = |s: f32, inset: bool| {
            let back = s * s + if inset { 0.31 * (1. - s * s) } else { 0. };
            end - axis * (depth * back) + right * (s * width) + up * (s * 0.18 * width)
        };
        let count = if reduced { 8 } else { 12 };
        for inset in [false, true] {
            let mut previous = clipped_end(game, origin, profile(-1., inset));
            for j in 1..=count {
                let s = j as f32 / count as f32 * 2. - 1.;
                let point = clipped_end(game, origin, profile(s, inset));
                let stop = clipped_end(game, previous, point);
                if !inset {
                    self.shot_line(previous, stop, 0.031 * opacity, e.color, opacity * 0.34);
                }
                self.shot_line(
                    previous,
                    stop,
                    if inset { 0.013 } else { 0.021 },
                    if inset { inner } else { outer },
                    opacity * if inset { 0.76 } else { 0.96 },
                );
                previous = point;
            }
        }
        // Two separated filaments begin exactly at the solved muzzle. The
        // complete contact silhouette already exists on the release frame;
        // only the trailing wisps shorten during the following 220 ms.
        let begin = if reduced {
            0.
        } else if external_shot(e) {
            external_progress(e, f, length) * 0.86
        } else {
            (1. - f) * 0.86
        };
        let start = self.0.len();
        for s in [-1., 1.] {
            let destination = profile(s * 0.62, true);
            let trail = |u: f32| {
                origin.lerp(destination, u)
                    + right * (s * width * 0.18 * (u * std::f32::consts::PI).sin())
            };
            let mut previous = clipped_end(game, origin, trail(begin));
            for j in 1..=5 {
                let u = begin + (1. - begin) * j as f32 / 5.;
                let point = clipped_end(game, origin, trail(u));
                let stop = clipped_end(game, previous, point);
                self.shot_line(previous, stop, 0.012 + 0.005 * u, inner, opacity * 0.50);
                previous = point;
            }
        }
        self.mark_emitters(start, external_shot(e));
        if !e.missed {
            self.fade(GLOW, end, Vec3::splat(0.19 * f), outer, opacity * 0.37);
            if !reduced {
                for s in [-1., 1.] {
                    let corner = clipped_end(
                        game,
                        end,
                        end + right * (s * width * (0.44 + 0.55 * (1. - f))) - axis * 0.12,
                    );
                    self.shot_line(
                        corner - right * (s * width * 0.18),
                        corner,
                        0.014,
                        outer,
                        opacity * 0.68,
                    );
                }
            }
        }
    }

    // Short secondary rounds share the primary shot's contact and lens fade.
    // The wood, shell and thorn each keep a different outline in flight.
    fn surge_fragment(&mut self, e: &Effect, origin: Vec3, end: Vec3, f: f32, reduced: bool) {
        let (length, tint) = match e.style.as_str() {
            "crown_thorn" => (0.72, color("#fff4a2")),
            "shell_return" => (0.54, color("#ffe0a5")),
            _ => (0.43, color("#ffcb73")),
        };
        let age = (1. - f) * e.ttl;
        if let Some(pulse) = Pulse::new(origin, end, age, length, reduced) {
            let first = self.0.len();
            let axis = (end - origin).normalize_or(Vec3::Z);
            let frame = Quat::from_rotation_arc(Vec3::Y, axis);
            let size = pulse.tip.distance(pulse.tail).min(0.32);
            let at = pulse.tip - axis * (size * 0.5);
            let alpha = pulse.opacity * 0.98;
            self.shot_line(pulse.tail, at, 0.021, e.color, alpha * 0.68);
            match e.style.as_str() {
                "crown_thorn" => {
                    self.add(CONE, at, v(0.045, size, 0.045), e.color, frame, alpha);
                    self.add(
                        CHIP,
                        at - axis * size * 0.42,
                        v(0.046, size * 0.23, 0.034),
                        color("#99d943"),
                        frame,
                        alpha,
                    );
                }
                "shell_return" => {
                    self.add(
                        CHIP,
                        at,
                        v(0.073, size * 0.50, 0.065),
                        e.color,
                        frame,
                        alpha,
                    );
                    self.add(
                        LIGHT,
                        at + axis * size * 0.24,
                        v(0.051, size * 0.21, 0.047),
                        tint,
                        frame,
                        alpha,
                    );
                }
                _ => {
                    let twist = if reduced { 0. } else { e.phase + age * 31. };
                    self.add(
                        CHIP,
                        at,
                        v(0.066, size * 0.49, 0.033),
                        color("#c26a32"),
                        frame * Quat::from_rotation_y(twist),
                        alpha,
                    );
                    self.shot_line(at, pulse.tip, 0.027, tint, alpha);
                }
            }
            self.mark_emitters(first, external_shot(e));
        }
        if !e.missed {
            self.fade(GLOW, end, Vec3::splat(0.085 * f), tint, f * 0.45);
        }
    }

    pub(super) fn weapon_effect(
        &mut self,
        game: &Game,
        e: &Effect,
        f: f32,
        view: EffectView,
        muzzle: Option<Vec3>,
    ) {
        let reduced = view.simple();
        let u = 1. - f;
        if e.style == "chord" {
            self.soundwave(game, e, f, reduced);
            return;
        }
        if e.style == "launch" {
            if external_shot(e) {
                let anchor = muzzle.unwrap_or(e.a);
                self.muzzle_release(game, e, anchor, anchor + e.shot_direction * 0.25, f);
            } else {
                self.fade(
                    GLOW,
                    muzzle.unwrap_or(e.a),
                    Vec3::splat(0.086 + 0.06 * f),
                    e.color,
                    f * f * 0.77,
                );
            }
            return;
        }
        if e.style == "barrel" {
            let end = clipped_end(game, e.a, e.b);
            let p = e.a.lerp(end, u);
            if u < 0.93 {
                self.barrel(
                    p,
                    turning_keg(e.keg_rotation, end - e.a, u, reduced),
                    keg_size(e.keg_rotation, 0.215, u),
                    game.scene_time(),
                    reduced,
                    None,
                );
            }
            let tail = e.a.lerp(end, (u - 0.13).max(0.));
            let start = self.0.len();
            self.shot_line(tail, p, 0.026, e.color, f * 0.8);
            self.mark_emitters(start, external_shot(e));
            return;
        }
        let end = if e.device {
            e.b
        } else {
            clipped_end(game, e.a, e.b)
        };
        let external = external_shot(e) && e.style != "contact";
        let origin = if external && e.style != "fire" {
            // Follow the small recoil and locomotion of the visible outlet
            // during release, keeping the contact fixed as the barrel moves.
            let age = (1. - f) * e.ttl;
            let phase = ((age - 0.035) / 0.055).clamp(0., 1.);
            let weight = 1. - phase * phase * (3. - 2. * phase);
            let candidate = e.a.lerp(muzzle.unwrap_or(e.a), weight);
            if candidate.distance_squared(e.a) > 1.0e-6 {
                safe_origin(game, e.a, candidate, end)
            } else {
                e.a
            }
        } else {
            e.a
        };
        let ray = end - origin;
        let axis = ray.normalize_or(Vec3::Z);
        if external {
            if e.style != "crown_thorn" {
                self.muzzle_release(game, e, muzzle.unwrap_or(e.a), end, f);
            }
            // A target overlapping the model can be struck before the
            // visual barrel tip. Show its actual contact and the muzzle
            // flash, without a misleading beam travelling backwards.
            if ray.dot(e.shot_direction) <= 0. && e.shot_direction != Vec3::ZERO {
                if !e.missed {
                    self.fade(GLOW, end, Vec3::splat(0.09 * f), e.color, 0.56 * f);
                }
                return;
            }
        }
        match e.style.as_str() {
            "crown_thorn" | "shell_return" | "keg_splinter" => {
                self.surge_fragment(e, origin, end, f, reduced);
                return;
            }
            "windblade" => {
                self.windblade(game, e, origin, end, f, reduced);
                return;
            }
            "fire" => {
                self.flame(game, e, muzzle.unwrap_or(e.a), end, f, reduced);
                return;
            }
            "scatter" | "fan" => {
                // Preserve the authoritative central ray. The surrounding
                // streaks are decorative, clipped independently to cover.
                let fan = e.style == "fan";
                let tint = match e.style.as_str() {
                    "fan" => color("#ffe95a"),
                    _ => color("#a8e9ff"),
                };
                let right = axis.cross(Vec3::Y).normalize_or(Vec3::X);
                let up = right.cross(axis);
                let width = ray.length().min(6.) * 0.057;
                let first = self.0.len();
                for i in 0..if fan { 5 } else { 7 } {
                    let angle = i as f32 * TAU / 6. + e.phase;
                    let offset = if fan {
                        right * (i as f32 - 2.)
                    } else if i == 6 {
                        Vec3::ZERO
                    } else {
                        right * angle.cos() + up * angle.sin()
                    };
                    let stop = clipped_end(game, origin, end + width * offset);
                    let reach = if fan { 0.95 } else { 0.58 };
                    if let Some(pulse) =
                        Pulse::new(origin, stop, u * e.ttl, reach, view.reduced_motion)
                    {
                        self.shot_wake(pulse.tail, pulse.tip, 0.018, e.color, tint, pulse.opacity);
                    }
                }
                self.mark_emitters(first, external);
                if !e.missed {
                    self.fade(GLOW, end, Vec3::splat(0.104 * f), tint, 0.55 * f);
                }
                if !external {
                    self.fade(GLOW, e.a, Vec3::splat(0.122), e.color, 0.74 * f);
                }
                return;
            }
            "spark" | "contact" => {}
            _ => {
                let (tint, width) = match e.style.as_str() {
                    "ice" | "geada" | "lirio" => (color("#8af4ff"), 0.031),
                    "milho" | "kernel" => (color("#ffbf32"), 0.026),
                    "abacaxi" => (color("#ffd458"), 0.029),
                    "medico" | "healing" => (color("#63f4c6"), 0.024),
                    "cartografo" => (color("#ffd267"), 0.035),
                    "arrow" | "seed" => (e.color, 0.028),
                    "sniper" => (e.color, 0.052),
                    "bambu" => (color("#bcf26c"), 0.040),
                    "pellet" => (e.color, 0.018),
                    "orquidea" => (color("#ec81ff"), 0.032),
                    "harpoon" => (color("#ffdc85"), 0.043),
                    "cacau" => (color("#ffb771"), 0.032),
                    "melancia" | "cebola" | "cuspidor" | "coco" | "bananeira" | "honey"
                    | "apicultor" | "lavanda" | "maracuja" | "hortela" => {
                        (color(broto_sim::shot_color(&e.style)), 0.026)
                    }
                    _ => (e.color, 0.028),
                };
                let decay = f * f * (3. - 2. * f);
                if e.style == "healing" {
                    // Preserve the medic's uninterrupted support link.
                    let progress = if reduced {
                        0.
                    } else if external {
                        external_progress(e, f, ray.length())
                    } else {
                        u * (1.45 - u * 0.45)
                    };
                    let start = origin.lerp(end, progress);
                    let radius = width * (0.65 + 0.42 * decay);
                    let first = self.0.len();
                    self.shot_line(start, end, radius * 1.65, e.color, decay * 0.46);
                    self.shot_line(start, end, radius, tint, decay * 0.96);
                    self.shot_line(
                        start,
                        end,
                        radius * 0.43,
                        tint.lerp(Vec3::ONE, 0.8),
                        decay * 0.96,
                    );
                    self.mark_emitters(first, external);
                } else if ray.dot(e.shot_direction) >= 0. {
                    let reach = match e.style.as_str() {
                        "sniper" | "harpoon" | "bambu" | "arrow" => 2.35,
                        "kernel" | "milho" | "honey" | "apicultor" => 0.83,
                        "pellet" => 0.56,
                        _ => 1.38,
                    };
                    let age = u * e.ttl;
                    if let Some(pulse) = Pulse::new(origin, end, age, reach, view.reduced_motion) {
                        let first = self.0.len();
                        self.shot_wake(pulse.tail, pulse.tip, width, e.color, tint, pulse.opacity);
                        self.mark_emitters(first, external);

                        // Use the same silhouettes as live rounds. Retire
                        // the head on contact and leave only the fading wake.
                        if pulse.tip.distance(end) > 0.82 && pulse.tip.distance(origin) > 0.82 {
                            let radius = (width * 2.6).min(0.09);
                            let kind = match e.style.as_str() {
                                "ice" | "geada" | "lirio" => "ice",
                                "orquidea" => "spark",
                                "lavender_aid" => "lavanda",
                                "mint_aid" => "hortela",
                                "honey_aid" => "honey",
                                "sniper" => "beacon",
                                _ => &e.style,
                            };
                            self.shot_head(
                                kind,
                                pulse.tip,
                                Quat::from_rotation_arc(Vec3::Y, axis),
                                tint,
                                radius,
                                age * 14.,
                            );
                        }
                    }
                }
                if f > 0.55 && !external && e.style != "pellet" {
                    let anchor = muzzle.unwrap_or(e.a);
                    let k = ((f - 0.55) / 0.45).clamp(0., 1.);
                    self.fade(GLOW, anchor, Vec3::splat(0.11 + 0.10 * k), tint, k * 0.77);
                    self.fade(LIGHT, anchor, Vec3::splat(0.046 * k), Vec3::ONE, k * 0.90);
                }
                if !e.missed {
                    let pellet = e.style == "pellet";
                    if !pellet && !reduced && ray.length_squared() > 0.018 {
                        self.splinters(game, e, end, axis, tint, f);
                    }
                    let flash = if pellet { 0.055 } else { 0.126 };
                    self.fade(GLOW, end, Vec3::splat(flash * f), tint, 0.41 * decay);
                }
                return;
            }
        }
        let r = if e.style == "contact" { 0.038 } else { 0.032 };
        let a = if e.style == "contact" {
            // A skipped render may have left the last sample far behind.
            end - axis * ray.length().min(1.1) * f
        } else if reduced {
            origin
        } else if external {
            origin.lerp(end, external_progress(e, f, ray.length()) * 0.70)
        } else {
            e.a.lerp(end, ((u - 0.26).max(0.) * 0.93).clamp(0., 0.70))
        };
        let first = self.0.len();
        if e.style == "contact" {
            self.shot_wake(a, end, r, e.color, e.color.lerp(Vec3::ONE, 0.7), f * f);
        } else if e.style == "spark" {
            let mut last = a;
            for j in 1..=8 {
                let along = j as f32 / 8.;
                let wave = (along * TAU * 0.5).sin() * 0.09 * if reduced { 0. } else { 1. };
                let angle = e.phase + j as f32 * 2.4 + u * 12.;
                let base = a.lerp(end, along);
                let next = base + v(angle.sin(), angle.cos(), (angle * 1.3).sin()) * wave;
                let next = if visible_segment(&game.world.obstacles, last, next, 0.) {
                    next
                } else {
                    clipped_end(game, last, base)
                };
                self.shot_line(last, next, r * f, e.color, f * 0.93);
                self.shot_line(last, next, 0.010, Vec3::ONE, f * 0.96);
                last = next;
            }
        } else {
            self.shot_line(a, end, r * (f + 0.13), e.color, f * 0.97);
            self.shot_line(a, end, r * 0.36, e.color.lerp(Vec3::ONE, 0.85), f * 0.95);
        }
        self.mark_emitters(first, external);
        if !e.missed {
            self.fade(GLOW, end, Vec3::splat(r * 2.8), e.color, 0.55 * f);
        }
        if f > 0.48 && e.style != "contact" && !external {
            self.fade(
                GLOW,
                muzzle.unwrap_or(e.a),
                Vec3::splat(0.075 + f * 0.085),
                e.color,
                0.85 * f,
            );
        }
    }

    pub(super) fn burning_fuse(
        &mut self,
        tip: Vec3,
        size: f32,
        time: f32,
        reduced: bool,
        field: Option<&Field>,
    ) {
        let heat = field.map_or(0., |f| {
            (1. - f.life / f.max.clamp(0.01, 0.8)).clamp(0., 1.)
        });
        let tint = field.map_or_else(|| color("#ff9327"), powers::edge);
        let hot = color("#fff6a3");
        let radius = size * (0.78 + heat * 0.65);
        self.fade(GLOW, tip, Vec3::splat(radius), tint, 0.66 + heat * 0.24);
        self.fade(LIGHT, tip, Vec3::splat(radius * 0.26), hot, 0.98);
        if reduced {
            return;
        }
        // Embers rise from the moving wick. Their short arcs stay local to
        // the charge even while it tumbles or sticks to a wall.
        for i in 0..3 {
            let cycle = time * 3.2 + i as f32 / 3.;
            let age = cycle.fract();
            let a = i as f32 * 2.4 + cycle.floor() * 1.7;
            let step = v(a.cos(), 1.8 - 0.82 * age, a.sin()) * radius;
            let end = tip + step * age;
            self.line(end - step * 0.21, end, radius * 0.069, hot, 1. - age);
        }
    }

    pub(super) fn barrel(
        &mut self,
        p: Vec3,
        q: Quat,
        size: f32,
        time: f32,
        reduced: bool,
        field: Option<&Field>,
    ) {
        let scale = size / 0.118;
        let stretch = ((size - 0.118) / 0.097).clamp(0., 1.);
        let dimensions = v(scale, scale * (1. - 0.14 * stretch), scale);
        for part in [KEG_WOOD, KEG_STEEL, KEG_FUSE] {
            self.add(part, p, dimensions, Vec3::ONE, q, 1.);
        }
        let fuse = p + q * (dimensions * v(0.051, 0.174, -0.060));
        self.burning_fuse(fuse, size, time, reduced, field);
    }

    pub(super) fn keg(
        &mut self,
        field: &Field,
        time: f32,
        reduced: bool,
        flight: Option<&KegFlight>,
    ) {
        if let Some(flight) = flight {
            if let Some((p, q, size)) = flight.pose(field, reduced) {
                self.barrel(p, q, size, time, reduced, Some(field));
            }
        } else if field.thrown.is_none() {
            // Primary barrels stay on the actual contact, including a roof.
            self.barrel(field.pos, Quat::IDENTITY, 0.215, time, reduced, Some(field));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broto_sim::Obstacle;

    fn arena() -> Game {
        let mut game = Game::new(broto_sim::Config::default(), 15);
        game.world.obstacles.clear();
        game.world.walkable.clear();
        game.enemies.clear();
        game.allies.clear();
        game.fields.clear();
        game
    }

    fn beam(id: u64) -> Event {
        Event {
            kind: "beam".into(),
            style: "seed".into(),
            actor: Some(id),
            a: Vec3::Y,
            b: Vec3::Y + Vec3::Z * 4.,
            color: "#ff946a".into(),
            ..Default::default()
        }
    }

    #[test]
    fn surge_fragments_leave_the_correct_source_and_never_span_the_ray() {
        let game = arena();
        let mut props = Props::new();
        let muzzle = v(0.13, 1.22, 0.12);
        props.set_muzzle(27, muzzle);
        for (style, actor, mesh) in [
            ("crown_thorn", Some(0), CONE),
            ("crown_thorn", Some(27), CONE),
            ("shell_return", None, CHIP),
            ("keg_splinter", None, CHIP),
        ] {
            let event = Event {
                style: style.into(),
                actor,
                missed: true,
                ..beam(0)
            };
            props.event(&game, &event, muzzle);
            let effect = props.effects.last().unwrap();
            let origin = if actor.is_some() { muzzle } else { event.a };
            assert!(effect.weapon && effect.a == origin);
            for reduced_motion in [false, true] {
                let view = EffectView {
                    first_person: actor == Some(0),
                    reduced_motion,
                    ..Default::default()
                };
                let mut draw = DrawList(Vec::new());
                draw.weapon_effect(&game, effect, 1., view, None);
                assert!(draw.0.iter().any(|p| p.mesh == mesh));
                for p in &draw.0 {
                    assert_ne!(p.mesh, GLOW);
                    assert!(p.transform.y_axis.length() < 0.75);
                    let anchor = if reduced_motion { event.b } else { origin };
                    assert!(p.transform.w_axis.truncate().distance(anchor) < 0.81);
                }
            }
        }
    }

    #[test]
    fn windblade_reaches_the_contact_from_the_real_muzzle_on_the_release_frame() {
        let game = arena();
        let muzzle = Vec3::new(0.18, 1.25, 0.1);
        let contact = Vec3::new(0., 1.2, 6.);
        let event = Event {
            kind: "beam".into(),
            style: "windblade".into(),
            actor: Some(0),
            a: Vec3::Y,
            b: contact,
            color: "#9ef9dd".into(),
            ..Default::default()
        };
        let mut props = Props::new();
        props.event(&game, &event, muzzle);
        assert_eq!(props.effects[0].a, muzzle);
        let mut draw = DrawList(Vec::new());
        draw.weapon_effect(&game, &props.effects[0], 1., EffectView::default(), None);
        let endpoints = draw
            .0
            .iter()
            .filter(|item| item.mesh == LINE)
            .flat_map(|item| {
                [
                    item.transform.transform_point3(Vec3::Y * 0.5),
                    item.transform.transform_point3(Vec3::NEG_Y * 0.5),
                ]
            })
            .collect::<Vec<_>>();
        assert!(endpoints.iter().any(|p| p.distance(muzzle) < 0.002));
        assert!(endpoints.iter().any(|p| p.distance(contact) < 0.002));
        assert!(endpoints.iter().any(|p| p.x < -0.4) && endpoints.iter().any(|p| p.x > 0.4));
        assert!(draw.0.iter().all(|item| !matches!(item.mesh, DISC | CLOUD)));
    }

    #[test]
    fn each_pulse_advances_without_ever_spanning_the_lane() {
        for distance in [0.13, 4., 18., 65.] {
            let end = Vec3::Z * distance;
            for reach in [0.56, 0.83, 1.38, 2.35] {
                let release = Pulse::new(Vec3::ZERO, end, 0., reach, false).unwrap();
                assert!(release.tail.distance(Vec3::ZERO) < 0.08);
            }
            let mut last = 0.;
            for age in [0., 0.016, 0.033, 0.075] {
                let pulse = Pulse::new(Vec3::ZERO, end, age, 1.38, false).unwrap();
                assert!(pulse.tail.z > 0. && pulse.tail.z < pulse.tip.z);
                assert!(pulse.tip.z >= last && pulse.tip.z <= distance + 0.001);
                assert!(pulse.tip.distance(pulse.tail) <= 1.381_f32.min(distance * 0.311));
                last = pulse.tip.z;
            }
            assert!((last - distance).abs() < 0.001);
            assert!(Pulse::new(Vec3::ZERO, end, 0.14, 1.38, false).is_none());
            let still = Pulse::new(Vec3::ZERO, end, 0., 1.38, true).unwrap();
            assert_eq!(still.tip, end);
            assert!(still.tail.z > distance * 0.68);
        }
    }

    #[test]
    fn short_shot_is_still_in_flight_on_the_next_frame() {
        let end = Vec3::Z * 4.;
        let pulse = Pulse::new(Vec3::ZERO, end, 1. / 60., 1.38, false).unwrap();
        assert!(pulse.tail.z > 0.);
        assert!(pulse.tip.distance(end) > 0.82);
    }

    #[test]
    fn light_quality_preserves_flight_unless_motion_is_reduced() {
        let game = arena();
        let mut props = Props::new();
        let event = Event {
            style: "kernel".into(),
            b: Vec3::Y + Vec3::Z * 32.,
            ..beam(41)
        };
        props.event(&game, &event, event.a);
        let crosses_midfield = |reduced_motion| {
            let view = EffectView {
                low_detail: true,
                reduced_motion,
                first_person: true,
            };
            let mut draw = DrawList(Vec::new());
            let e = &props.effects[0];
            draw.weapon_effect(&game, e, 1. - 0.037 / e.ttl, view, None);
            draw.0
                .iter()
                .any(|i| i.tracer && (12.0..20.0).contains(&i.transform.w_axis.z))
        };
        assert!(crosses_midfield(false));
        assert!(!crosses_midfield(true));
    }

    #[test]
    fn crossing_shots_leave_a_gap_between_release_and_impact_on_both_teams() {
        let game = arena();
        for actor in [0, 41] {
            for style in [
                "abacaxi", "kernel", "sniper", "bambu", "harpoon", "pellet", "scatter", "fan",
            ] {
                let mut props = Props::new();
                let event = Event {
                    style: style.into(),
                    b: Vec3::Y + Vec3::Z * 32.,
                    ..beam(actor)
                };
                props.event(&game, &event, event.a);
                let e = &props.effects[0];
                let mut draw = DrawList(Vec::new());
                draw.weapon_effect(&game, e, 1., EffectView::default(), None);
                assert!(draw
                    .0
                    .iter()
                    .any(|i| i.tracer && i.transform.w_axis.z > 0.5));
                assert!(
                    draw.0.iter().filter(|i| i.tracer).all(|i| {
                        // Impact fragments are short tracers at the opposite end.
                        let z = i.transform.w_axis.z;
                        i.transform.y_axis.length() < 2.4 && (z < 2.5 || z > event.b.z - 0.6)
                    }),
                    "{style}"
                );
                assert!(
                    draw.0.iter().any(|i| i.mesh == GLOW
                        && i.transform.w_axis.truncate().distance(event.b) < 0.002),
                    "{style}"
                );
            }
        }
    }

    #[test]
    fn only_contacts_emit_splinters_and_a_terminal_flash() {
        let game = arena();
        for missed in [false, true] {
            let mut props = Props::new();
            let event = Event {
                missed,
                style: "abacaxi".into(),
                ..beam(32)
            };
            props.event(&game, &event, game.eye());
            let mut draw = DrawList(Vec::new());
            draw.weapon_effect(&game, &props.effects[0], 0.8, EffectView::default(), None);
            assert!(draw.0.iter().any(|p| p.tracer));
            let beyond = |p: &Instance| p.transform.w_axis.z > 3.5;
            assert_eq!(draw.0.iter().any(|p| beyond(p) && p.mesh == GLOW), !missed);
            assert_eq!(draw.0.iter().any(|p| beyond(p) && p.mesh == CHIP), !missed);
        }
    }

    #[test]
    fn flame_opens_beside_cover_for_player_and_opponent() {
        let mut game = arena();
        game.world.obstacles.push(Obstacle {
            shape: 0,
            x: 0.,
            z: 3.,
            w: 0.48,
            d: 0.35,
            base: 0.,
            h: 4.,
        });
        for actor in [0, 32] {
            let mut props = Props::new();
            let eye = Vec3::Y;
            let event = Event {
                style: "fire".into(),
                r: 12.,
                value: 0.226,
                b: eye + Vec3::Z * 2.825,
                ..beam(actor)
            };
            props.event(&game, &event, eye);
            for reduced in [false, true] {
                let mut draw = DrawList(Vec::new());
                draw.weapon_effect(
                    &game,
                    &props.effects[0],
                    0.72,
                    EffectView::external(reduced),
                    None,
                );
                let mut sides = [false; 2];
                for p in &draw.0 {
                    let pos = p.transform.w_axis.truncate();
                    if pos.z > 5. {
                        assert!(pos.x.abs() > 0.4, "fire crosses pillar at {pos:?}");
                        sides[usize::from(pos.x > 0.)] = true;
                    }
                }
                assert_eq!(sides, [true, true]);
            }
        }
    }

    #[test]
    fn external_flame_keeps_its_hot_throat_at_the_recoiling_mouth() {
        let game = arena();
        let mut props = Props::new();
        let mouth = v(0.24, 1.28, 0.05);
        let receded = mouth - v(0.14, -0.12, 0.32);
        props.set_muzzle(41, mouth);
        let event = Event {
            kind: "beam".into(),
            style: "fire".into(),
            actor: Some(41),
            a: Vec3::Y,
            b: v(0., 1., 8.),
            r: 8.,
            value: 0.25,
            color: "#ff8b26".into(),
            ..Default::default()
        };
        props.event(&game, &event, game.eye());
        let e = &props.effects[0];
        for reduced in [false, true] {
            let mut draw = DrawList(Vec::new());
            draw.weapon_effect(&game, e, 0.35, EffectView::external(reduced), Some(receded));
            assert!(draw.0.iter().filter(|i| i.mesh == FLAME).any(|i| {
                [Vec3::Y * 0.5, Vec3::NEG_Y * 0.5]
                    .into_iter()
                    .any(|p| i.transform.transform_point3(p).distance(receded) < 0.003)
            }));
        }
        assert_eq!(e.a, mouth);
    }

    #[test]
    fn potted_tracer_escapes_its_own_leaves_but_respects_the_next_wall() {
        let mut game = Game::new(
            broto_sim::Config {
                mode: "defesa".into(),
                ..Default::default()
            },
            15,
        );
        game.defenses.truncate(1);
        game.world.obstacles.clear();
        let plant = &mut game.defenses[0];
        plant.kind = broto_sim::DefenseKind::Thorn;
        plant.pos = Vec3::ZERO;
        let event = Event {
            actor: None,
            id: plant.id,
            a: plant.center(),
            ..beam(0)
        };
        game.world.obstacles.push(plant.bounds());
        for blocked in [false, true] {
            if blocked {
                game.world.obstacles.insert(
                    0,
                    Obstacle {
                        shape: 0,
                        x: 0.,
                        z: 1.5,
                        w: 4.,
                        d: 0.2,
                        base: 0.,
                        h: 3.,
                    },
                );
            }
            let mut props = Props::new();
            props.event(&game, &event, Vec3::ZERO);
            let mut draw = DrawList(Vec::new());
            draw.weapon_effect(&game, &props.effects[0], 1., EffectView::default(), None);
            assert_eq!(
                draw.0
                    .iter()
                    .any(|o| o.tracer && o.transform.w_axis.z > 1.5),
                !blocked
            );
        }
    }

    #[test]
    fn two_distinct_shooters_keep_their_initial_muzzles_even_under_effect_pressure() {
        let game = arena();
        let mut props = Props::new();
        let left = Vec3::new(-0.4, 1., 0.3);
        let right = Vec3::new(0.4, 1., 0.3);
        props.begin_poses();
        props.set_muzzle(41, left);
        props.set_muzzle(42, right);
        let ring = Event {
            kind: "ring".into(),
            ..Default::default()
        };
        for _ in 0..96 {
            props.event(&game, &ring, game.eye());
        }
        props.event(&game, &beam(41), game.eye());
        props.event(&game, &beam(42), game.eye());
        assert_eq!(props.effects.len(), 98);
        assert_eq!(props.effects[96].a, left);
        assert_eq!(props.effects[97].a, right);
        props.begin_poses();
        props.set_muzzle(41, Vec3::X * 3.);
        assert_eq!(props.effects[96].a, left);
        assert_eq!(props.muzzle(42), None);
        let mut draw = DrawList(Vec::new());
        props.fx(&mut draw, &game, 0.10, EffectView::external(true));
        assert!(draw.0.iter().any(|item| item.tracer && item.mesh == LINE));
        assert!(draw
            .0
            .iter()
            .filter(|item| item.tracer)
            .all(|item| item.mesh == LINE));
        assert_eq!(props.effects.iter().filter(|e| e.weapon).count(), 2);
    }

    #[test]
    fn first_frame_emitter_flag_belongs_to_remote_release_and_trail_only() {
        for actor in [0, 41] {
            let mut game = arena();
            let mut props = Props::new();
            let source = Vec3::Y;
            let mouth = source + v(0.28, 0.06, 0.16);
            props.set_muzzle(actor, mouth);
            let event = Event {
                kind: "launch".into(),
                actor: Some(actor),
                id: 45,
                a: source,
                b: Vec3::Z * 18.,
                r: 0.14,
                name: "bananeira".into(),
                color: "#fede72".into(),
                ..Default::default()
            };
            game.bullets.push(Bullet {
                id: event.id,
                team_owner: (actor != 0).then_some(actor),
                enemy: actor != 0,
                pos: source + Vec3::Z * 0.30,
                source,
                v: event.b,
                size: event.r,
                kind: event.name.clone(),
                ..Default::default()
            });
            let draw = props.frame(&game, 1. / 60., &[event], mouth, true);
            assert_eq!(
                draw.iter().any(|i| i.emitter
                    && matches!(i.mesh, LIGHT | GLOW)
                    && i.transform.w_axis.truncate().distance(mouth) < 0.002),
                actor != 0
            );
            assert_eq!(draw.iter().any(|i| i.emitter && i.tracer), actor != 0);
            assert!(draw
                .iter()
                .all(|i| !i.emitter || matches!(i.mesh, LINE | LIGHT | GLOW)));
        }
    }

    #[test]
    fn remote_beam_marks_the_outgoing_trace_but_not_the_contact_particles() {
        let game = arena();
        let mut props = Props::new();
        let event = beam(41);
        props.set_muzzle(41, v(0.2, 1.1, 0.12));
        props.event(&game, &event, game.eye());
        let e = &props.effects[0];
        let mut draw = DrawList(Vec::new());
        draw.weapon_effect(&game, e, 1., EffectView::default(), None);
        assert!(draw.0.iter().any(|i| i.emitter && i.tracer));
        assert!(draw.0.iter().any(|i| i.emitter
            && i.mesh == LIGHT
            && i.transform.w_axis.truncate().distance(e.a) < 0.002));
        assert!(draw.0.iter().any(|i| !i.emitter
            && i.mesh == GLOW
            && i.transform.w_axis.truncate().distance(event.b) < 0.002));
        assert!(draw
            .0
            .iter()
            .all(|i| !i.emitter || !matches!(i.mesh, CHIP | CLOUD)));
    }

    #[test]
    fn only_the_short_remote_release_stays_attached_during_the_first_frames() {
        let game = arena();
        let mouth = v(0.38, 1.18, 0.12);
        for actor in [0, 41] {
            let mut props = Props::new();
            props.set_muzzle(actor, mouth);
            let mut event = beam(actor);
            event.style = "abacaxi".into();
            event.b = v(0., 1.2, 10.);
            props.event(&game, &event, mouth);
            let effect = &props.effects[0];
            let mut draw = DrawList(Vec::new());
            draw.weapon_effect(
                &game,
                effect,
                1. - 0.055 / effect.ttl,
                EffectView::default(),
                Some(mouth),
            );
            let attached = draw
                .0
                .iter()
                .filter(|item| {
                    item.tracer && item.emitter && item.transform.y_axis.length() <= 0.21
                })
                .any(|item| {
                    [Vec3::Y * 0.5, Vec3::NEG_Y * 0.5]
                        .into_iter()
                        .any(|p| item.transform.transform_point3(p).distance(mouth) < 0.002)
                });
            assert_eq!(attached, actor != 0);
        }
    }

    #[test]
    fn external_trace_follows_small_recoil_without_changing_contact() {
        let game = arena();
        let mut props = Props::new();
        let mouth = v(0.2, 1.18, 0.15);
        let moved = mouth + v(0.18, 0.03, -0.04);
        props.set_muzzle(41, mouth);
        let mut event = beam(41);
        event.style = "abacaxi".into();
        event.b = v(0., 1.12, 7.);
        props.event(&game, &event, game.eye());
        let e = &props.effects[0];
        let mut draw = DrawList(Vec::new());
        // The pulse has just reached the contact while the outlet is still recoiling.
        draw.weapon_effect(
            &game,
            e,
            1. - 0.030 / e.ttl,
            EffectView::default(),
            Some(moved),
        );
        let points = draw
            .0
            .iter()
            .filter(|item| item.tracer)
            .flat_map(|item| {
                [
                    item.transform.transform_point3(Vec3::Y * 0.5),
                    item.transform.transform_point3(Vec3::NEG_Y * 0.5),
                ]
            })
            .collect::<Vec<_>>();
        assert!(points.iter().any(|p| p.distance(moved) < 0.002));
        assert!(points.iter().any(|p| p.distance(event.b) < 0.002));
        assert!(points
            .iter()
            .all(|p| p.distance(moved) < 0.21 || p.distance(event.b) < 2.));
        assert_eq!(e.a, mouth);
    }

    #[test]
    fn missing_release_pose_uses_only_a_near_preceding_socket() {
        let game = arena();
        let mouth = v(-0.31, 1.20, 0.18);
        let mut props = Props::new();
        props.set_muzzle(41, mouth);
        props.begin_poses();
        let event = beam(41);
        props.event(&game, &event, game.eye());
        assert_eq!(props.effects.last().unwrap().a, mouth);
        props.begin_poses();
        props.event(&game, &event, game.eye());
        assert_eq!(props.effects.last().unwrap().a, event.a);
        props.set_muzzle(41, Vec3::X * 12.);
        props.begin_poses();
        props.event(&game, &event, game.eye());
        assert_eq!(props.effects.last().unwrap().a, event.a);
    }

    #[test]
    fn recent_external_bullet_recovers_its_launch_with_a_smooth_visual_offset() {
        let mut game = arena();
        let mut props = Props::new();
        let source = Vec3::Y;
        let mouth = source + v(0.36, -0.22, 0.15);
        let bullet = Bullet {
            id: 87,
            team_owner: Some(41),
            pos: source + Vec3::Z * 0.94,
            source,
            v: Vec3::Z * 34.,
            kind: "cebola".into(),
            size: 0.14,
            ..Default::default()
        };
        game.bullets.push(bullet.clone());
        props.set_muzzle(41, mouth);
        props.track_visible_projectiles(&game, game.eye());
        let shot = &props.projectiles[&bullet.id];
        assert_eq!(shot.position(&game, source, false), mouth);
        let pos = shot.position(&game, bullet.pos, false);
        assert!(pos.distance(bullet.pos) > 0.65 * mouth.distance(source));
        assert!(shot.tail(&game, &bullet, pos).distance(mouth) < 0.001);
        assert!(shot.direction(&game, &bullet, pos).is_normalized());
        props.set_muzzle(41, Vec3::X);
        props.track_visible_projectiles(&game, game.eye());
        assert_eq!(props.projectiles[&bullet.id].origin, mouth);
        props.event(
            &game,
            &Event {
                kind: "launch".into(),
                id: bullet.id,
                actor: bullet.team_owner,
                a: source,
                b: bullet.v,
                name: bullet.kind.clone(),
                ..Default::default()
            },
            game.eye(),
        );
        assert_eq!(props.projectiles[&bullet.id].origin, mouth);
        game.bullets.push(Bullet {
            id: 88,
            pos: source + Vec3::Z * 8.,
            ..bullet
        });
        props.track_visible_projectiles(&game, game.eye());
        assert!(!props.projectiles.contains_key(&88));
    }

    #[test]
    fn lobbed_fruit_exhaust_stays_at_the_recoiling_mouth_only_during_release() {
        let mut game = arena();
        let mut props = Props::new();
        let source = Vec3::Y;
        let mouth = source + v(0.29, 0.04, 0.25);
        let receded = mouth - v(0.11, -0.08, 0.32);
        for (i, kind) in ["coco", "bananeira"].into_iter().enumerate() {
            let id = 71 + i as u64;
            let event = Event {
                kind: "launch".into(),
                actor: Some(41),
                id,
                a: source,
                b: Vec3::Z * 20.,
                name: kind.into(),
                color: "#e7bc70".into(),
                ..Default::default()
            };
            props.set_muzzle(41, mouth);
            props.event(&game, &event, game.eye());
            game.bullets = vec![Bullet {
                id,
                pos: source + Vec3::Z * 1.05,
                source,
                v: event.b,
                kind: kind.into(),
                team_owner: Some(41),
                size: 0.12,
                ..Default::default()
            }];
            props.set_muzzle(41, receded);
            props.track_visible_projectiles(&game, game.eye());
            let b = &game.bullets[0];
            let shot = &props.projectiles[&id];
            let tail = shot.tail(&game, b, shot.position(&game, b.pos, false));
            let (root, opacity) = shot.launch_connection(&game, b, tail).unwrap();
            assert!(root.distance(receded) < 0.001 && opacity > 0.9);
            let late = Bullet {
                pos: source + Vec3::Z * 4.,
                ..b.clone()
            };
            assert!(shot.launch_connection(&game, &late, tail).is_none());
        }
    }

    #[test]
    fn point_blank_hit_behind_the_visual_tip_flashes_without_a_backward_beam() {
        let game = arena();
        let mouth = Vec3::Y + Vec3::Z * 0.35;
        let mut e = beam(41);
        e.style = "abacaxi".into();
        e.b = Vec3::Y + Vec3::Z * 0.12;
        let mut props = Props::new();
        props.set_muzzle(41, mouth);
        props.event(&game, &e, game.eye());
        assert_eq!(props.effects[0].a, mouth);
        let mut draw = DrawList(Vec::new());
        draw.weapon_effect(&game, &props.effects[0], 1., EffectView::default(), None);
        assert!(!draw.0.iter().any(|item| item.tracer));
        assert!(draw
            .0
            .iter()
            .any(|item| item.mesh == GLOW
                && item.transform.w_axis.truncate().distance(mouth) < 0.001));
        assert!(draw.0.iter().any(
            |item| item.mesh == GLOW && item.transform.w_axis.truncate().distance(e.b) < 0.001
        ));
    }

    #[test]
    fn cosmetic_shot_cannot_create_a_path_through_a_wall() {
        let mut game = arena();
        let e = beam(41);
        let candidate = Vec3::new(2., 1., 0.);
        game.world.obstacles.push(Obstacle {
            x: 1.,
            z: 2.,
            w: 0.5,
            d: 0.5,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        assert!(visible_segment(&game.world.obstacles, e.a, e.b, 0.));
        assert!(visible_segment(&game.world.obstacles, e.a, candidate, 0.));
        assert_eq!(safe_origin(&game, e.a, candidate, e.b), e.a);
        game.world.obstacles[0].z = 0.;
        assert_eq!(safe_origin(&game, e.a, candidate, e.b), e.a);
    }

    #[test]
    fn launch_and_contact_before_the_first_render_keep_the_muzzle_and_impact() {
        let game = arena();
        let mut props = Props::new();
        let muzzle = Vec3::new(0.3, 1., 0.1);
        let contact = Vec3::new(0., 1., 0.5);
        props.set_muzzle(73, muzzle);
        let launch = Event {
            kind: "launch".into(),
            id: 91,
            actor: Some(73),
            a: Vec3::Y,
            b: Vec3::Z * 34.,
            r: 0.12,
            name: "slime".into(),
            color: "#aaff3c".into(),
            ..Default::default()
        };
        props.event(&game, &launch, game.eye());
        let shot = &props.projectiles[&91];
        assert_eq!(shot.position(&game, launch.a, false), muzzle);
        let distant = launch.a + Vec3::Z * 3.;
        assert_eq!(shot.position(&game, distant, false), distant);
        props.begin_poses();
        props.set_muzzle(73, Vec3::X * 3.);
        assert_eq!(
            props.projectiles[&91].position(&game, launch.a, false),
            muzzle
        );
        let impact = Event {
            kind: "contact".into(),
            id: 91,
            pos: contact,
            ..Default::default()
        };
        let draw = props.frame(&game, 0.016, &[impact], game.eye(), true);
        assert!(!props.projectiles.contains_key(&91));
        let effect = props.effects.iter().find(|e| e.style == "contact").unwrap();
        assert_eq!(effect.a, muzzle);
        assert!(effect.b.distance(contact) < 0.00001);
        assert!(draw.iter().any(|i| i.tracer));
    }

    #[test]
    fn spent_shot_leaves_a_trail_without_a_fake_impact() {
        let game = arena();
        let mut props = Props::new();
        let launch = Event {
            kind: "launch".into(),
            id: 841,
            actor: Some(1),
            a: Vec3::Y,
            b: Vec3::Z * 36.,
            r: 0.08,
            name: "arqueiro".into(),
            color: "#efff7c".into(),
            ..Default::default()
        };
        props.event(&game, &launch, game.eye());
        let spent = Event {
            kind: "contact".into(),
            id: 841,
            pos: Vec3::Y + Vec3::Z * 1.5,
            missed: true,
            ..Default::default()
        };
        let draw = props.frame(&game, 0.016, &[spent], game.eye(), true);
        assert!(!props.projectiles.contains_key(&841));
        assert!(props
            .effects
            .iter()
            .any(|e| e.style == "contact" && e.missed));
        assert!(draw.iter().any(|i| i.tracer));
        // Include muzzle and ambient lights in the actual frame, only
        // reject a flare at the shot endpoint.
        assert!(!draw.iter().any(|i| i
            .transform
            .w_axis
            .truncate()
            .distance(Vec3::Y + Vec3::Z * 1.5)
            < 0.12
            && matches!(i.mesh, GLOW | CHIP)));
        let trail = props
            .effects
            .iter_mut()
            .find(|e| e.style == "contact")
            .unwrap();
        for reduced in [false, true] {
            for missed in [true, false] {
                trail.missed = missed;
                let mut only = DrawList(Vec::new());
                only.weapon_effect(&game, trail, 0.85, EffectView::external(reduced), None);
                assert!(only.0.iter().any(|i| i.tracer));
                assert_eq!(only.0.iter().any(|i| i.mesh == GLOW), !missed);
            }
        }
    }

    #[test]
    fn cable_anchor_is_assigned_by_identity_when_two_divers_overlap() {
        let mut game = arena();
        let mut props = Props::new();
        for id in [21, 22] {
            let i = game.add_enemy("mergulhador", Vec3::ZERO);
            let diver = &mut game.enemies[i];
            diver.id = id;
            diver.hp = 100.;
            diver.tow_left = 0.7;
            diver.tow_target = Some(Vec3::Z * 3.);
        }
        let mut event = beam(22);
        event.style = "sniper".into();
        props.event(&game, &event, game.eye());
        assert!(!props.harpoons.contains_key(&21));
        assert_eq!(props.harpoons[&22].anchor, event.b);
        assert!(props.effects.is_empty());
    }

    #[test]
    fn first_person_keg_leaves_the_bore_before_expanding() {
        let mut game = arena();
        let mut props = Props::new();
        let muzzle = Vec3::new(0.23, 1.14, 0.7);
        let event = Event {
            kind: "launch".into(),
            name: "bomba".into(),
            id: 33,
            b: Vec3::Z * 22.5,
            ..beam(0)
        };
        game.bullets.push(Bullet {
            id: event.id,
            kind: event.name.clone(),
            v: event.b,
            pos: event.a,
            size: 0.215,
            ..Default::default()
        });
        let view = EffectView {
            first_person: true,
            ..Default::default()
        };
        let mut previous = 0.;
        for distance in [0., 0.4, 1., 2., 3.] {
            game.bullets[0].pos = event.a + Vec3::Z * distance;
            let events = if distance == 0. {
                std::slice::from_ref(&event)
            } else {
                &[]
            };
            let draw = props.frame_in_view(&game, 0.016, events, muzzle, view);
            let keg = draw.iter().find(|p| p.mesh == KEG_WOOD).unwrap();
            let radius = 0.118 * keg.transform.x_axis.truncate().length();
            if distance == 0. {
                assert!(keg.transform.w_axis.truncate().distance(muzzle) < 0.001);
                assert!((0.04..0.08).contains(&radius), "launch radius {radius}");
                assert!(keg.transform.y_axis.truncate().normalize().dot(Vec3::Z) > 0.999);
            }
            assert!(radius > previous);
            previous = radius;
        }
        assert!((previous - game.bullets[0].size).abs() < 0.0001);
    }

    #[test]
    fn primary_keg_inherits_the_grip_on_the_release_frame() {
        let game = arena();
        let mut props = Props::new();
        let hand = Vec3::new(0.25, 1.42, 0.61);
        let wrist = rot(0.25, 0.64, 0.22);
        props.set_muzzle(71, hand);
        props.set_keg_rotation(71, wrist);
        let mut event = beam(71);
        event.kind = "launch".into();
        event.id = 33;
        event.name = "bomba".into();
        assert!(props.projectile_event(&game, &event, Vec3::ZERO));
        props.begin_poses();
        let shot = &props.projectiles[&33];
        let b = Bullet {
            pos: event.a,
            v: Vec3::Z * 22.5,
            size: 0.215,
            ..Default::default()
        };
        let (q, r) = shot.primary_barrel(&b, Quat::IDENTITY, EffectView::default());
        assert!(q.angle_between(wrist) < 0.001);
        assert_eq!(r, 0.118);
        assert!(shot.position(&game, event.a, false).distance(hand) < 0.001);
        let later = Bullet {
            pos: event.a + Vec3::Z * 3.,
            ..b
        };
        assert_eq!(
            shot.primary_barrel(&later, Quat::IDENTITY, EffectView::default())
                .1,
            b.size
        );
    }

    #[test]
    fn raised_keg_releases_from_the_hand_after_preparation_and_lands() {
        let mut game = arena();
        let mut props = Props::new();
        let field = Field {
            id: 5,
            kind: "keg".into(),
            owner: 73,
            pos: Vec3::Z * 5.,
            max: 1.4,
            life: 1.4,
            r: 5.,
            thrown: Some(Vec3::Y),
            ..Default::default()
        };
        let i = game.add_enemy("bomba", Vec3::ZERO);
        let bomber = &mut game.enemies[i];
        bomber.id = 73;
        bomber.hp = 100.;
        bomber.d.height = 1.9;
        game.fields.push(field);
        props.set_muzzle(73, Vec3::Y);
        props.track_kegs(&game, game.eye());
        assert!(props.kegs[&5].pose(&game.fields[0], false).is_none());
        // Only the lower flight fits under this ceiling.
        game.world.obstacles.push(Obstacle {
            x: 0.,
            z: 2.5,
            w: 4.,
            d: 4.8,
            h: 2.3,
            base: 1.65,
            shape: 0,
        });
        let raised = Vec3::new(0., 1.25, 0.);
        props.set_muzzle(73, raised);
        let wrist = Quat::from_rotation_x(1.13) * Quat::from_rotation_y(-0.66);
        props.set_keg_rotation(73, wrist);
        game.fields[0].life = game.fields[0].max - broto_sim::KEG_RELEASE - 0.000001;
        props.track_kegs(&game, game.eye());
        let flight = &props.kegs[&5];
        assert!(flight.released);
        assert_eq!(flight.from, raised);
        let (pos, rotation, size) = flight.pose(&game.fields[0], false).unwrap();
        assert!(pos.distance(raised) < 0.0001);
        assert!(rotation.angle_between(wrist) < 0.002);
        assert!((size - 0.118).abs() < 0.00001);
        assert!(flight.apex < 0.75);
        assert!(
            flight
                .pose(&game.fields[0], false)
                .unwrap()
                .0
                .distance(raised)
                < 0.10
        );
        game.fields[0].life = 0.12;
        let landing = props.kegs[&5].pose(&game.fields[0], false).unwrap().0;
        assert_eq!(landing, keg_path(raised, game.fields[0].pos, 0., 1.));
    }

    #[test]
    fn parallel_twin_shots_use_their_physical_barrel_sides() {
        let game = arena();
        let mut props = Props::new();
        let sockets = [Vec3::Y - Vec3::X * 0.65, Vec3::Y + Vec3::X * 0.65];
        props.set_barrels(17, sockets);
        for (i, point) in sockets.into_iter().enumerate() {
            let event = Event {
                kind: "launch".into(),
                id: 120 + i as u64,
                actor: Some(17),
                a: point - Vec3::Z * 0.15,
                b: Vec3::Z * 16.,
                name: "cannon".into(),
                ..Default::default()
            };
            props.event(&game, &event, game.eye());
            assert_eq!(props.projectiles[&event.id].origin, point);
        }
    }

    #[test]
    fn salvo_uses_both_barrels_and_respects_intervening_cover() {
        let mut game = arena();
        let mut props = Props::new();
        let origin = Vec3::Y;
        let sockets = [origin - Vec3::X * 0.66, origin + Vec3::X * 0.66];
        props.set_barrels(17, sockets);
        for (i, x) in [-1., 1.].into_iter().enumerate() {
            let id = i as u64 + 60;
            let launch = Event {
                kind: "launch".into(),
                name: "cannon".into(),
                actor: Some(17),
                id,
                a: origin,
                b: Vec3::new(x, 0., 5.),
                ..Default::default()
            };
            props.event(&game, &launch, game.eye());
            assert_eq!(
                props.projectiles[&id].position(&game, origin, false),
                sockets[i]
            );
        }
        game.world.obstacles.push(Obstacle {
            x: 0.34,
            z: 0.,
            w: 0.08,
            d: 1.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        let launch = Event {
            kind: "launch".into(),
            name: "cannon".into(),
            actor: Some(17),
            id: 62,
            a: origin,
            b: Vec3::new(1., 0., 5.),
            ..Default::default()
        };
        props.event(&game, &launch, game.eye());
        assert_eq!(
            props.projectiles[&62].position(&game, origin, false),
            origin
        );
        props.begin_poses();
        assert!(props.paired_muzzles.is_empty());
    }

    #[test]
    fn lifting_the_keg_behind_cover_keeps_the_committed_origin() {
        let mut game = arena();
        let mut props = Props::new();
        let field = Field {
            kind: "keg".into(),
            id: 61,
            owner: 19,
            pos: Vec3::Z * 5.,
            max: 1.4,
            life: 1.4,
            thrown: Some(Vec3::Y),
            ..Default::default()
        };
        game.fields.push(field);
        props.track_kegs(&game, game.eye());
        game.world.obstacles.push(Obstacle {
            x: 0.85,
            z: 2.5,
            w: 0.5,
            d: 1.,
            h: 4.,
            base: 0.,
            shape: 0,
        });
        let moved = Vec3::new(1.7, 1., 0.);
        assert!(game.keg_arc(moved, game.fields[0].pos).is_none());
        props.set_muzzle(19, moved);
        game.fields[0].life = 1.16;
        props.track_kegs(&game, game.eye());
        assert_eq!(props.kegs[&61].from, Vec3::Y);
        assert!(props.kegs[&61].pose(&game.fields[0], false).is_some());
        // A ray fits between this post and the centreline, a barrel cannot.
        game.world.obstacles[0].x = 0.45;
        let end = keg_path(Vec3::Y, game.fields[0].pos, 0., 1.);
        assert!(visible_segment(&game.world.obstacles, Vec3::Y, end, 0.015));
        assert!(game.keg_arc(Vec3::Y, game.fields[0].pos).is_none());
        props.kegs.clear();
        game.fields[0].keg_apex = Some(0.75);
        props.track_kegs(&game, game.eye());
        let saved = &props.kegs[&61];
        assert_eq!(saved.from, Vec3::Y);
        assert_eq!(saved.apex, 0.75);
        assert!(saved.pose(&game.fields[0], false).is_some());
    }

    #[test]
    fn charges_warn_at_the_fuse_in_both_motion_modes() {
        let mut g = arena();
        let i = g.add_enemy("bomba", Vec3::ZERO);
        g.enemies[i].id = 27;
        g.enemies[i].wind = 0.32;
        for kind in ["keg", "mine", "warning", "shard"] {
            g.fields = vec![Field {
                kind: kind.into(),
                owner: 27,
                pos: Vec3::ZERO,
                thrown: (kind == "shard").then_some(Vec3::Y),
                keg_apex: Some(0.58),
                r: 4.2,
                life: 0.15,
                max: 0.84,
                color: "#ff4b3c".into(),
                ..Default::default()
            }];
            for reduced in [false, true] {
                let mut list = DrawList(Vec::new());
                list.fields(&g, 1., reduced, &HashMap::new());
                list.power_fields(&g, 1., reduced, &HashMap::new());
                assert!(list.0.iter().all(|i| !matches!(i.mesh, RING | DISC | PLUS)), "{kind}");
                assert!(list.0.iter().any(|i| i.mesh == GLOW), "{kind}");
                assert_eq!(list.0.iter().any(|i| i.mesh == LINE), !reduced, "{kind}");
            }
        }
    }

    #[test]
    fn stuck_barrel_stays_on_its_original_contact_until_the_fuse_runs_out() {
        let mut field = Field {
            kind: "keg".into(),
            pos: Vec3::new(1., 1.5, 2.),
            life: 0.5,
            max: 0.5,
            ..Default::default()
        };
        let mut list = DrawList(Vec::new());
        list.keg(&field, 0., false, None);
        let center = list.0[0].transform.transform_point3(Vec3::ZERO);
        field.life = 0.1;
        list.0.clear();
        list.keg(&field, 0.4, false, None);
        assert_eq!(center, field.pos);
        assert_eq!(center, list.0[0].transform.transform_point3(Vec3::ZERO));
    }
}
