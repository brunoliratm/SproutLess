//! World-space choreography for coordinated zombie techniques.
use super::*;
use broto_sim::space::{flat, visible_segment, wall_distance};
use broto_sim::vanguard::*;

#[derive(Clone, Copy)]
struct Body {
    pos: Vec3,
    forward: Vec3,
    height: f32,
    radius: f32,
    shadow: bool,
}
impl Body {
    fn side(self) -> Vec3 {
        Vec3::new(self.forward.z, 0., -self.forward.x)
    }
    fn at(self, x: f32, y: f32, z: f32) -> Vec3 {
        self.pos + self.side() * x + Vec3::Y * y + self.forward * z
    }

    // A culled model has no pose. Approximate the jacket in rig units
    // (two units tall) until the next visible frame.
    fn hive_mount(self) -> Mat4 {
        let scale = self.height * 0.5;
        Mat4::from_scale_rotation_translation(
            Vec3::splat(scale),
            Quat::from_rotation_y(self.forward.x.atan2(self.forward.z)),
            self.at(0., 1.05 * scale, -0.24 * scale),
        )
    }
}
fn body(g: &Game, id: u64) -> Option<Body> {
    if id == 0 {
        return (g.player.hp > 0. && g.player.down <= 0.).then_some(Body {
            pos: g.player.pos,
            forward: flat(g.forward()).normalize_or(Vec3::NEG_Z),
            height: 1.8,
            radius: 0.33,
            shadow: g.hero.id == "ninja",
        });
    }
    g.allies
        .iter()
        .chain(&g.enemies)
        .find(|z| z.id == id && z.valid() && (z.ally || !z.hidden()))
        .map(|z| Body {
            pos: z.pos,
            forward: v(z.angle.sin(), 0., z.angle.cos()),
            height: z.d.height * z.scale,
            radius: z.d.radius * z.scale.max(0.65),
            shadow: z.kind == "ninja",
        })
}
fn floor(g: &Game, p: Vec3) -> Option<Vec3> {
    let at = p.with_y(g.world.support_below(p, 0., p.y));
    g.world
        .can_stand_height(at, 0.025, 0.025)
        .then_some(at + Vec3::Y * if at.y > 0.003 { 0.035 } else { 0.121 })
}
fn smooth(x: f32) -> f32 {
    let u = x.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn edge(friendly: bool) -> Vec3 {
    color(if friendly { "#8ceacb" } else { "#ff986a" })
}

impl Props {
    /// World-space back surface of the recipient, with +Z facing forward.
    pub fn set_hive_mount(&mut self, id: u64, mount: Mat4) {
        if mount.is_finite() {
            self.hive_mounts.insert(id, mount);
        }
    }
}

impl DrawList {
    pub(super) fn vanguard(
        &mut self,
        g: &Game,
        t: f32,
        reduced: bool,
        hive_mounts: &HashMap<u64, Mat4>,
    ) {
        for q in &g.vanguard.rushes {
            if let Some(actor) = body(g, q.owner) {
                self.forge_rush(g, q, actor, t, reduced)
            }
        }
        for r in &g.vanguard.rhythms {
            if let Some(actor) = body(g, r.owner) {
                self.rally(g, r, actor, t, reduced)
            }
        }
        for cure in &g.vanguard.cures {
            self.rally_cure(g, cure, reduced)
        }
        for hive in &g.vanguard.hives {
            if let Some(actor) = body(g, hive.recipient) {
                let mount = hive_mounts
                    .get(&hive.recipient)
                    .copied()
                    .unwrap_or_else(|| actor.hive_mount());
                self.hive(g, hive, mount, t, reduced)
            }
        }
        for swarm in &g.vanguard.swarms {
            self.swarm(g, swarm, t, reduced)
        }
        for wave in &g.vanguard.waves {
            self.undertow(g, wave, t, reduced)
        }
        for s in &g.vanguard.sludges {
            self.sludge_pool(g, s, t, reduced)
        }
        for s in &g.vanguard.drinks {
            self.drink(g, s, t, reduced)
        }
    }

    fn forge_rush(&mut self, g: &Game, q: &ForgeRush, actor: Body, t: f32, reduced: bool) {
        let dir = q.direction;
        let side = v(dir.z, 0., -dir.x);
        let accent = color(if actor.shadow { "#c695ff" } else { "#ffc36a" });
        if q.phase == ForgePhase::Prepare {
            let warn = smooth(q.elapsed / if actor.shadow { 0.055 } else { 0.16 });
            let reach = wall_distance(
                &g.world.obstacles,
                actor.pos + Vec3::Y * 0.85,
                dir,
                if actor.shadow { NINJA_REACH } else { FORGE_REACH },
                actor.radius,
            );
            // Two separated edges and repeated directional sparks read as
            // a lane, rather than a solid stripe hidden under the feet.
            for j in 0..(reach / 0.55).ceil().clamp(1., 18.) as usize {
                let distance = (j as f32 * 0.55 + 0.28).min(reach);
                let length = (reach - distance).min(0.28);
                if length < 0.01 {
                    break;
                }
                for s in [-1., 1.] {
                    let Some(p) = floor(g, actor.pos + dir * distance + side * s * 0.69) else {
                        continue;
                    };
                    let end = p + dir * length;
                    self.line(p, end, 0.031, edge(q.friendly), warn * 0.70);
                    self.line(p, end + side * (-s * 0.18), 0.022, accent, warn * 0.83);
                }
            }
            let p = actor.pos + dir * 0.45;
            for j in 0..if reduced { 5 } else { 11 } {
                let a = j as f32 * 2.399;
                let u = (t * 2.1 + j as f32 * 0.18).fract();
                let tip = p
                    + side * (a.cos() * 0.50)
                    + dir * a.sin() * 0.34
                    + Vec3::Y * (0.17 + 0.54 * u * (1. - u));
                self.add(
                    CHIP,
                    tip,
                    v(0.033, 0.051, 0.024),
                    accent,
                    rot(a, t, a),
                    warn * (1. - u) * 0.88,
                );
            }
        } else if q.phase == ForgePhase::Advance {
            let power = smooth(q.elapsed / 0.08);
            for j in 0..if reduced { 7 } else { 15 } {
                let n = j as f32;
                let a = n * 2.4;
                let u = (t * 6.2 + n * 0.31).fract();
                // A slashing trail follows the blade. A hammer charge kicks up dirt.
                let height = if actor.shadow {
                    0.92 + 0.36 * (a + u * 1.4).cos()
                } else {
                    0.13 + 0.36 * u * (1. - u)
                };
                let p = actor.pos - dir * (0.18 + 1.45 * u)
                    + side * a.sin() * 0.46
                    + Vec3::Y * height;
                if !visible_segment(&g.world.obstacles, actor.pos + Vec3::Y * 0.35, p, 0.) {
                    continue;
                }
                self.line(
                    p - dir * (0.10 + 0.19 * u),
                    p,
                    0.020,
                    accent,
                    (1. - u) * power * 0.84,
                );
                if !actor.shadow && j % 3 == 0 {
                    self.fade(
                        CLOUD,
                        p,
                        Vec3::splat(0.18 + u * 0.16),
                        color("#ba9776"),
                        (1. - u) * power * 0.19,
                    );
                }
            }
        } else if q.wall {
            let recover = if actor.shadow { NINJA_RECOVER } else { FORGE_RECOVER };
            let u = (q.elapsed / recover).clamp(0., 1.);
            let alpha = (1. - u).powi(2);
            let origin = actor.pos + dir * actor.radius * 0.90 + Vec3::Y * 0.22;
            for j in 0..if reduced { 6 } else { 12 } {
                let a = j as f32 * 2.4;
                let vec = side * a.sin() - dir * (0.3 + 0.7 * a.cos().abs());
                let p = shots::clipped_end(
                    g,
                    origin,
                    origin + vec * (0.8 * u) + Vec3::Y * (1.2 * u * (1. - u)),
                );
                self.add(
                    CHIP,
                    p,
                    v(0.052, 0.033, 0.083) * (1. - u * 0.5),
                    if actor.shadow { accent } else { color("#bb955f") },
                    rot(a + t * 7., a, a),
                    alpha,
                );
            }
        }
    }

    fn rally(&mut self, g: &Game, r: &Rhythm, actor: Body, t: f32, reduced: bool) {
        let age = r.age;
        let fade = smooth((RALLY_TIME - age) / 0.24);
        if age < 0.64 {
            let u = smooth(age / 0.64);
            let radius = RALLY_RADIUS * u;
            self.fade(
                RING,
                actor.pos + Vec3::Y * 0.12,
                v(radius, 1., radius),
                color("#ffd479"),
                (1. - u) * 0.76,
            );
            self.fade(
                RING,
                actor.pos + Vec3::Y * 0.32,
                v(radius * 0.87, 1., radius * 0.87),
                color("#eeb359"),
                (1. - u) * 0.47,
            );
        }
        // Lamps at the near side of the guitar mirror the three-note cycle.
        for i in 0..3 {
            let p = actor.at(
                -0.18 + i as f32 * 0.19,
                actor.height * 0.69,
                actor.radius * 1.05,
            );
            let active = r.charged || i < r.beat;
            self.add(
                LIGHT,
                p,
                Vec3::splat(0.047),
                color(if active { "#ffcf68" } else { "#785632" }),
                Quat::IDENTITY,
                fade * if active { 0.94 } else { 0.65 },
            );
            if active {
                self.fade(GLOW, p, Vec3::splat(0.085), color("#ffb94a"), fade * 0.31);
            }
        }
        for &id in &r.recipients {
            let Some(friend) = body(g, id) else { continue };
            let count = if reduced { 3 } else { 6 };
            for j in 0..count {
                let f = j as f32;
                let u = (t * 2.7 + f * 0.27).fract();
                let p = friend.at(
                    (f * 2.4).sin() * friend.radius,
                    0.13 + 0.17 * (1. - u),
                    -0.25 - u * 0.72,
                );
                self.line(
                    p - friend.forward * 0.20,
                    p,
                    0.019,
                    color("#f5ba55"),
                    fade * (1. - u) * 0.61,
                );
            }
        }
    }

    fn rally_cure(&mut self, g: &Game, r: &RhythmCure, reduced: bool) {
        let u = (r.age / 0.73).clamp(0., 1.);
        let a = (1. - u).powi(2);
        let size = RALLY_RADIUS * smooth(u * 1.6);
        self.fade(
            RING,
            r.center + Vec3::Y * 0.13,
            v(size, 1., size),
            color("#a4ffd2"),
            a * 0.83,
        );
        if r.charged {
            let second = RALLY_RADIUS * smooth((u - 0.16) * 1.7);
            self.fade(
                RING,
                r.center + Vec3::Y * 0.34,
                v(second, 1., second),
                color("#d1ffe0"),
                a * 0.77,
            );
        }
        for &id in &r.recipients {
            let Some(actor) = body(g, id) else { continue };
            for j in 0..if reduced { 3 } else { 6 } {
                let f = j as f32;
                let angle = f * 2.4 + u * 2.3;
                let p = actor.pos + v(angle.cos() * 0.42, 0.46 + 1.26 * u, angle.sin() * 0.42);
                for shape in [v(0.17, 0.052, 0.052), v(0.052, 0.17, 0.052)] {
                    self.add(PLUS, p, shape, color("#8dffb2"), Quat::IDENTITY, a * 0.83);
                }
            }
        }
    }

    fn bee(&mut self, p: Vec3, forward: Vec3, t: f32, phase: f32, alpha: f32) {
        let axis = forward.normalize_or(Vec3::Z);
        let side = axis.cross(Vec3::Y).normalize_or(Vec3::X);
        let q = Quat::from_rotation_arc(Vec3::Z, axis);
        self.add(BALL, p, v(0.043, 0.045, 0.078), color("#bc7d2e"), q, alpha);
        self.add(
            BALL,
            p - axis * 0.014,
            v(0.047, 0.048, 0.018),
            color("#593924"),
            q,
            alpha,
        );
        self.add(
            BALL,
            p + axis * 0.043,
            Vec3::splat(0.030),
            color("#5b3927"),
            q,
            alpha,
        );
        let flap = (t * 88. + phase).sin();
        for s in [-1., 1.] {
            self.add(
                BALL,
                p + side * s * 0.044 + Vec3::Y * (0.035 + 0.011 * flap),
                v(0.065, 0.009, 0.043),
                color("#f7d4a0"),
                q * Quat::from_rotation_z(s * 0.7 * flap),
                alpha * 0.76,
            );
        }
    }

    fn hive(&mut self, g: &Game, h: &Hive, mount: Mat4, t: f32, reduced: bool) {
        let fade = smooth(h.age / 0.18) * smooth((HIVE_TIME - h.age) / 0.28);
        let side = mount.x_axis.truncate().normalize();
        let up = mount.y_axis.truncate().normalize();
        let back = -mount.z_axis.truncate().normalize();
        let u = if h.owner == h.recipient {
            1.
        } else {
            smooth(h.age / 0.21)
        };
        let scale = mount.y_axis.length() * (0.72 + 0.28 * u);
        // Seat the inner face of each tube on the animated jacket.
        let depth = 0.096 * scale;
        let mut center = mount.w_axis.truncate() + back * (depth * 0.5);
        if u < 1. {
            if let Some(owner) = body(g, h.owner) {
                let from = owner.at(
                    owner.radius * 0.76,
                    owner.height * 0.62,
                    owner.radius * 0.72,
                );
                center = from.lerp(center, u) + Vec3::Y * (4. * u * (1. - u) * 0.16);
            }
        }
        let q = Quat::from_rotation_arc(Vec3::Y, back);
        for (x, y) in [
            (0., 0.),
            (-0.105, 0.057),
            (-0.105, -0.057),
            (0., 0.114),
            (0., -0.114),
            (0.105, 0.057),
            (0.105, -0.057),
        ] {
            let p = center + (side * x + up * y) * scale;
            self.add(
                TUBE,
                p,
                v(0.064 * scale, depth, 0.064 * scale),
                color("#ba7b39"),
                q,
                fade,
            );
            self.add(
                RING,
                p + back * 0.050 * scale,
                v(0.049, 1., 0.049) * scale,
                color("#ffd183"),
                q,
                fade * 0.82,
            );
            self.add(
                DISC,
                p + back * 0.048 * scale,
                v(0.043, 1., 0.043) * scale,
                color("#744826"),
                q,
                fade * 0.92,
            );
        }
        for j in 0..if reduced { 3 } else { 5 } {
            let angle = t * 4.7 + j as f32 * TAU / 5.;
            let (sin, cos) = angle.sin_cos();
            let p = center
                + (side * cos * 0.16 + up * sin * 0.14) * scale
                + back * (0.050 * scale + 0.076 + 0.014 * (angle * 2.).sin());
            self.bee(
                p,
                -side * sin + up * (0.65 * cos) + back * 0.14,
                t,
                j as f32 * 2.1,
                fade,
            );
        }
    }

    fn swarm(&mut self, g: &Game, s: &Swarm, t: f32, reduced: bool) {
        let fade = if s.fade > 0. {
            (1. - s.fade / 0.35).clamp(0., 1.)
        } else {
            1.
        };
        let axis = (s.pos - s.origin).normalize_or(Vec3::Z);
        let side = axis.cross(Vec3::Y).normalize_or(Vec3::X);
        for j in 0..if reduced { 4 } else { 8 } {
            let a = t * 13. + j as f32 * TAU / 8.;
            let spread = 0.21 + 0.19 * (s.fade / 0.35).clamp(0., 1.);
            let p = shots::clipped_end(
                g,
                s.pos,
                s.pos
                    + side * a.sin() * spread
                    + Vec3::Y * a.cos() * spread
                    + axis * (0.17 * (a * 1.4).cos()),
            );
            self.bee(p, axis, t, j as f32 * 3.2, fade);
        }
        if s.age < 0.15 {
            self.fade(
                GLOW,
                s.origin,
                Vec3::splat(0.25),
                color("#ffd68d"),
                (1. - s.age / 0.15) * 0.40,
            );
        }
    }

    fn undertow(&mut self, g: &Game, w: &Wave, t: f32, reduced: bool) {
        let dir = w.direction;
        let side = w.sideways();
        let sign = if w.reverse { -1. } else { 1. };
        let tint = edge(w.friendly);
        if w.age < WAVE_WARN {
            let fade = smooth(w.age / 0.07) * (1. - smooth((w.age - WAVE_WARN + 0.06) / 0.06));
            for j in 0..10 {
                let along = 0.6 + j as f32 * 0.72;
                for k in 0..3 {
                    let lateral = (-WAVE_HALF + 0.55 + k as f32 * 1.9) * sign;
                    let Some(p) = floor(g, w.origin + dir * along + side * lateral) else {
                        continue;
                    };
                    let tip = p + side * (0.25 * sign);
                    self.line(p - dir * 0.14, tip, 0.027, tint, fade * 0.78);
                    self.line(p + dir * 0.14, tip, 0.027, color("#d9fbfb"), fade * 0.78);
                }
            }
            return;
        }
        let fade = smooth((w.age - WAVE_WARN) / 0.08)
            * (1. - smooth((w.age - WAVE_WARN - WAVE_TIME) / 0.18));
        let front = w.front();
        let count = if reduced { 14 } else { 23 };
        for j in 0..count {
            let along = (j as f32 + 0.5) / count as f32 * WAVE_REACH;
            let sample = w.origin + dir * along + side * front;
            let start = w.origin + dir * along - side * WAVE_HALF * sign + Vec3::Y * 0.55;
            if !visible_segment(&g.world.obstacles, start, sample + Vec3::Y * 0.55, 0.015)
                || !visible_segment(
                    &g.world.obstacles,
                    w.origin + Vec3::Y * 0.85,
                    sample + Vec3::Y * 0.55,
                    0.015,
                )
            {
                continue;
            }
            let Some(p) = floor(g, sample) else { continue };
            // Keep the crest continuous even when reduced motion uses fewer samples.
            let cell = WAVE_REACH / count as f32;
            let phase = along * 2.2 - t * 6.8;
            let height = 0.32 + 0.065 * phase.sin() + 0.025 * (phase * 2.7).cos();
            let q = Quat::from_rotation_y(dir.x.atan2(dir.z)) * Quat::from_rotation_z(0.23 * sign);
            let crest = p + side * sign * (0.09 + 0.04 * phase.cos());
            self.add(
                BALL,
                p + Vec3::Y * height * 0.55,
                v(0.56, height * 0.89, cell * 1.32),
                color("#26a9bf"),
                q,
                fade * 0.72,
            );
            self.add(
                BALL,
                crest + Vec3::Y * (height * 1.39),
                v(0.16 + 0.04 * phase.sin(), 0.055, cell * 1.18),
                color("#d1f8f3"),
                q,
                fade * 0.84,
            );
            self.add(
                BALL,
                p - side * sign * 0.38 + Vec3::Y * 0.043,
                v(0.54 + 0.13 * phase.cos(), 0.059, cell * 1.23),
                color("#76d9df"),
                Quat::from_rotation_y(dir.x.atan2(dir.z)),
                fade * 0.45,
            );
            if !reduced && j % 2 == 0 {
                let u = (t * 4.2 + j as f32 * 0.37).fract();
                let spray =
                    crest + side * sign * (0.09 + 0.29 * u)
                        + Vec3::Y * (height * 1.4 + 0.81 * u * (1. - u));
                self.fade(
                    LIGHT,
                    spray,
                    Vec3::splat(0.030),
                    color("#c6f6ef"),
                    fade * (1. - u) * 0.72,
                );
            }
        }
    }

    fn sludge_lobes(
        &mut self,
        g: &Game,
        points: &[Vec3],
        radius: f32,
        fade: f32,
        seed: u64,
        t: f32,
        reduced: bool,
    ) {
        let mut rng = seed as u32 ^ 0x8643d;
        let height = radius * 0.045;
        for (index, &p) in points.iter().enumerate() {
            let Some(at) = floor(g, p) else { continue };
            let roll = rand(&mut rng) * TAU;
            self.add(
                POOL,
                at,
                v(radius, height * (0.94 + 0.15 * roll.sin()), radius),
                color("#73a62e"),
                Quat::from_rotation_y(roll),
                fade,
            );
            // Only decorate the exposed banks. The middle joins adjacent
            // samples with a continuous surface, including as the pool dries.
            let forward = points
                .get(index + 1)
                .map(|next| *next - p)
                .or_else(|| index.checked_sub(1).map(|j| p - points[j]))
                .unwrap_or(Vec3::Z);
            let side = v(forward.z, 0., -forward.x).normalize_or(Vec3::X);
            for sign in [-1., 1.] {
                let u = (t * if reduced { 0.46 } else { 1.34 } + rand(&mut rng)).fract();
                let offset = radius * (0.39 + 0.48 * rand(&mut rng)) * sign;
                let size = radius * (0.071 + 0.06 * rand(&mut rng));
                let Some(mark) = floor(g, p + side * offset) else {
                    continue;
                };
                if (mark.y - at.y).abs() > 0.18 {
                    continue;
                }
                let foot = mark + Vec3::Y * height * 0.82;
                let bubble = size * smooth(u * 3.) * smooth((1. - u) * 7.);
                self.fade(
                    BALL,
                    foot,
                    v(bubble, bubble * 0.88, bubble),
                    color("#a7ce45"),
                    fade,
                );
                self.fade(
                    LIGHT,
                    foot + v(-0.3, 0.69, 0.37) * bubble,
                    Vec3::splat(bubble * 0.27),
                    color("#e3f780"),
                    fade * 0.93,
                );
                if !reduced && u > 0.78 {
                    let pop = (u - 0.78) / 0.22;
                    let splash = foot
                        + side * sign * pop * 0.11
                        + Vec3::Y * (0.11 + pop * (1. - pop) * 0.52);
                    self.fade(
                        BALL,
                        splash,
                        Vec3::splat(size * 0.46 * (1. - pop)),
                        color("#b1df45"),
                        fade,
                    );
                }
            }
        }
    }

    fn sludge_pool(&mut self, g: &Game, s: &Sludge, t: f32, reduced: bool) {
        let fraction = s.fraction();
        self.sludge_lobes(
            g,
            &s.points,
            s.radius(),
            smooth(fraction / 0.13),
            s.owner,
            t,
            reduced,
        );
        if s.sliding {
            if let Some(actor) = body(g, s.owner) {
                let side = actor.side();
                for j in 0..if reduced { 4 } else { 9 } {
                    let u = (t * 4.2 + j as f32 * 0.24).fract();
                    let p = actor.pos - s.direction * (0.08 + 0.83 * u)
                        + side * (j as f32 * 2.4).sin() * 0.38
                        + Vec3::Y * (0.13 + 0.46 * u * (1. - u));
                    self.add(
                        BALL,
                        p,
                        v(0.055, 0.044, 0.075),
                        color("#849f50"),
                        Quat::IDENTITY,
                        (1. - u) * 0.85,
                    );
                }
            }
        }
    }

    fn drink(&mut self, g: &Game, s: &Drink, t: f32, reduced: bool) {
        let u = (s.age / 0.54).clamp(0., 1.);
        let fade = (1. - u).powi(2);
        self.sludge_lobes(
            g,
            &s.points,
            1.25 * (0.55 + 0.45 * s.fraction) * (1. - 0.85 * smooth(u)),
            fade,
            s.owner,
            t,
            reduced,
        );
        let Some(actor) = body(g, s.owner) else {
            return;
        };
        let mouth = actor.at(actor.radius * 0.5, actor.height * 0.58, actor.radius * 0.55);
        for (j, &p) in s.points.iter().enumerate() {
            let phase = (u * 1.36 - j as f32 * 0.047).clamp(0., 1.);
            let origin = p + Vec3::Y * 0.12;
            let mid = origin.lerp(mouth, phase) + Vec3::Y * (0.43 * 4. * phase * (1. - phase));
            let droplet = shots::clipped_end(g, origin, mid);
            self.add(
                BALL,
                droplet,
                v(0.08, 0.058, 0.076),
                color("#97b65b"),
                Quat::IDENTITY,
                fade * 0.85,
            );
        }
        for j in 0..3 {
            let a = j as f32 * 2.4;
            let p = actor.pos + v(a.cos() * 0.37, 0.5 + 1.15 * u, a.sin() * 0.37);
            self.add(
                PLUS,
                p,
                v(0.14, 0.047, 0.042),
                color("#92f6a6"),
                Quat::IDENTITY,
                fade * 0.76,
            );
            self.add(
                PLUS,
                p,
                v(0.047, 0.14, 0.042),
                color("#92f6a6"),
                Quat::IDENTITY,
                fade * 0.76,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hive_and_bees_follow_the_animated_back() {
        let mut g = Game::new(
            broto_sim::Config {
                mode: "treino".into(),
                side: "zombie".into(),
                fighter: "apicultor".into(),
                ..Default::default()
            },
            42,
        );
        g.vanguard.hives.push(Hive {
            owner: 0,
            recipient: 0,
            friendly: true,
            age: 0.1,
        });
        for (yaw, scale, reduced) in [(0., 0.82, true), (1.2, 0.975, false), (3., 1.35, false)] {
            let mount = Mat4::from_scale_rotation_translation(
                Vec3::splat(scale),
                Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.36),
                v(4., 1., -2.),
            );
            let mut list = DrawList(Vec::new());
            list.vanguard(&g, 1.4, reduced, &HashMap::from([(0, mount)]));
            let local = mount.inverse();
            let cell = local * list.0[0].transform;
            assert_eq!(list.0[0].mesh, TUBE);
            assert!(cell.transform_point3(Vec3::NEG_Y * 0.5).length() < 0.001);
            let bees = list
                .0
                .iter()
                .filter(|i| i.mesh == BALL && i.transform.z_axis.length() > 0.07);
            let mut count = 0;
            for bee in bees {
                let p = local.transform_point3(bee.transform.w_axis.truncate());
                assert!((0.13..0.22).contains(&-p.z), "{p:?}");
                assert!(p.truncate().length() <= 0.17, "{p:?}");
                count += 1;
            }
            assert_eq!(count, if reduced { 3 } else { 5 });
        }
    }

    #[test]
    fn drive_telegraph_matches_both_ranges() {
        for (id, reach) in [("ninja", NINJA_REACH), ("ferreiro", FORGE_REACH)] {
            let mut g = Game::new(
                broto_sim::Config {
                    mode: "treino".into(),
                    side: "zombie".into(),
                    fighter: id.into(),
                    ..Default::default()
                },
                42,
            );
            g.world.obstacles.clear();
            g.world.walkable.clear();
            g.player.pos = Vec3::ZERO;
            g.vanguard.rushes.push(ForgeRush {
                owner: 0,
                friendly: true,
                origin: Vec3::ZERO,
                direction: Vec3::Z,
                phase: ForgePhase::Prepare,
                elapsed: 0.09,
                distance: 0.,
                wall: false,
                hits: vec![],
            });
            for reduced in [false, true] {
                let mut list = DrawList(Vec::new());
                list.vanguard(&g, 0.09, reduced, &HashMap::new());
                let tip = list.0.iter().map(|i| i.transform.w_axis.z).fold(0., f32::max);
                assert!((reach - 0.55..=reach).contains(&tip), "{id} limite {tip}");
            }
        }
    }
}
