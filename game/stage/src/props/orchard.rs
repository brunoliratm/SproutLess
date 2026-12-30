//! The physical botanical props for the five stateful Q abilities.
use super::*;
use broto_sim::{
    orchard::{
        Crown, EmberTrail, LavenderBud, MintLink, OnionGuard, Spine, WeakCloud, BLOOM_AT, BLOOM_RADIUS,
        BUD_HEALTH, CLOUD_RADIUS, EMBER_BURN, EMBER_RADIUS, MINT_GARDEN_RADIUS,
    },
    space::visible_segment,
};
use std::f32::consts::PI;

fn ease(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn floor_offset(p: Vec3) -> f32 {
    if p.y > 0.003 {
        0.036
    } else {
        0.114
    }
}

fn floor(g: &Game, p: Vec3) -> Option<Vec3> {
    let q = p.with_y(g.world.support_below(p, 0.02, p.y + 0.003));
    g.world.can_stand_height(q, 0.06, 0.08).then_some(q)
}

fn side_tint(friendly: bool) -> Vec3 {
    color(if friendly { "#8be7b4" } else { "#e6a17d" })
}

// The simulation traces each spine to the owner's current eye. Only the
// last metres bend to the animated muzzle, in both camera perspectives.
fn crown_pose(
    g: &Game,
    s: &Spine,
    returning: bool,
    age: f32,
    muzzle: Vec3,
    first_person: bool,
) -> (Vec3, Vec3, f32) {
    let end = if returning { s.goal } else { s.from };
    let distance = s.from.distance(s.goal);
    let progress = ((age - s.begin) / s.duration.max(0.001)).clamp(0., 1.);
    let to_barrel = if returning { progress } else { 1. - progress };
    let mut tip = s.pos;
    let mut axis = (tip - s.previous).normalize_or((s.goal - s.from).normalize_or(Vec3::Y));
    let mut scale: f32 = 1.;
    // A settled contact or a spine dropping to the ground stays in the world.
    if !s.settled && (returning || s.arc == 0.) && end.distance_squared(muzzle) < 4. {
        let near = 1. - ease(tip.distance(end) / 4.);
        let lift = (s.arc - 0.06 * distance).max(0.) * 4. * (1. - to_barrel);
        let offset = muzzle - end - Vec3::Y * lift;
        let mut approach = tip + offset * (to_barrel * near);
        if returning {
            // Align the point with the socket, not with lateral player motion.
            axis = (muzzle - approach).normalize_or(axis);
            // Seat the tip for one visible frame before the simulation removes it.
            let remaining = (1. - progress) * s.duration;
            let catch = ease((0.10 - remaining) / 0.067);
            approach = approach.lerp(muzzle, catch);
            scale -= 0.65 * catch;
        }
        if near > 0. {
            tip = shots::safe_origin(g, s.pos, approach, muzzle);
            if first_person {
                scale = scale.min(1. - 0.86 * to_barrel * near);
            }
        }
    }
    if first_person {
        scale = scale.min(tip.distance(g.eye()) / 2.5);
    }
    (tip, axis, scale)
}

impl DrawList {
    fn orchard_lit(
        &mut self,
        mesh: usize,
        pos: Vec3,
        size: Vec3,
        tint: Vec3,
        rotation: Quat,
        glow: f32,
        alpha: f32,
    ) {
        let before = self.0.len();
        self.add(mesh, pos, size, tint, rotation, alpha);
        if self.0.len() != before {
            self.0[before].emissive = tint * glow;
        }
    }

    fn orchard_stem(&mut self, a: Vec3, b: Vec3, radius: f32, tint: Vec3, alpha: f32) {
        let delta = b - a;
        let length = delta.length();
        if length <= 0.002 || radius <= 0.002 {
            return;
        }
        self.orchard_lit(
            TUBE,
            (a + b) * 0.5,
            v(radius, length + radius * 0.13, radius),
            tint,
            Quat::from_rotation_arc(Vec3::Y, delta / length),
            0.035,
            alpha,
        );
    }

    // Small interrupted segments follow terrain and never extend through a
    // wall. They describe gameplay footprints without a floating solid disc.
    fn orchard_rim(
        &mut self,
        g: &Game,
        center: Vec3,
        radius: f32,
        tint: Vec3,
        alpha: f32,
        reduced: bool,
    ) {
        if radius <= 0.05 || alpha <= 0.005 {
            return;
        }
        let n = if reduced { 12 } else { 22 };
        for k in 0..n {
            let a = TAU * k as f32 / n as f32;
            let Some(p) = floor(g, center + v(a.cos() * radius, 0., a.sin() * radius)) else {
                continue;
            };
            if !visible_segment(
                &g.world.obstacles,
                center + Vec3::Y * 0.15,
                p + Vec3::Y * 0.12,
                0.02,
            ) {
                continue;
            }
            let turn = Quat::from_rotation_y(a);
            self.add(
                PLUS,
                p + Vec3::Y * (floor_offset(p) + 0.006),
                v(0.044, 0.015, radius * TAU / n as f32 * 0.38),
                tint,
                turn,
                alpha,
            );
        }
    }

    fn mint_spike(&mut self, base: Vec3, angle: f32, size: f32, active: bool, reduced: bool) {
        // Paired leaves on successive nodes turn a quarter turn. A short
        // lavender spike at the tip distinguishes Menta from Vanda's buds.
        let stem = Vec3::Y * (0.46 * size);
        self.orchard_stem(base, base + stem, 0.022 * size, color("#499269"), 1.);
        let glow = if active { 0.29 } else { 0.06 };
        for i in 0..if reduced { 1 } else { 2 } {
            let upper = i as f32;
            let joint = base + stem * (0.17 + upper * 0.27);
            let length = (0.31 - upper * 0.09) * size;
            for turn in [0., PI] {
                let rotation = Quat::from_rotation_y(angle + turn + upper * FRAC_PI_2)
                    * Quat::from_rotation_x(-0.34 - 0.30 * upper);
                let center = joint + rotation * Vec3::Z * (length * 0.47);
                self.orchard_lit(
                    BALL, center, v(0.26, 0.084, 0.54) * length,
                    color(if i == 0 { "#55c184" } else { "#9be683" }), rotation, glow, 1.,
                );
                if !reduced {
                    self.orchard_lit(
                        BALL, center + rotation * Vec3::Y * (0.078 * length),
                        v(0.032, 0.017, 0.45) * length, color("#d1f8b3"), rotation, glow, 1.,
                    );
                }
            }
        }
        for (j, tint) in ["#a98bfa", "#d2b6ff", "#fff0fb"].into_iter().enumerate() {
            let height = j as f32;
            let r = size * (0.078 - height * 0.014);
            self.orchard_lit(
                BALL, base + stem * (0.79 + height * 0.16), v(r, 0.070 * size, r),
                color(tint), Quat::IDENTITY, glow, 1.,
            );
        }
    }

    fn mint_field(&mut self, g: &Game, m: &MintLink, reduced: bool) {
        if m.target.is_some() {
            if m.active {
                let _ = self.mint_root(g, m.from, m.to, m.age, m.life, reduced);
            }
            return;
        }
        let visible = ease(m.age / 0.30) * ease(m.life / 0.36);
        // A modest rooted garden remains visibly planted while Menta
        // leaves the healing radius, rather than following her body.
        let count = if reduced { 3 } else { 5 };
        for j in 0..count {
            let a = j as f32 * TAU / count as f32 + 0.35;
            let radius = MINT_GARDEN_RADIUS * (0.75 + 0.15 * (a * 2.5).sin());
            let foot = m.center + v(a.cos() * 0.28, 0., a.sin() * 0.28);
            let end = m.center + v(a.cos() * radius, 0., a.sin() * radius);
            if let Some(base) = self.mint_root(g, foot, end, m.age, m.life, reduced || !m.active) {
                // The leaves open in sequence around the garden. The healing
                // tether on the secondary button has no flowers.
                let size = ease((m.age - 0.37 - j as f32 * 0.042) / 0.28) * visible;
                if size > 0.01 && g.world.can_stand_height(base, 0.35, 0.61) {
                    self.mint_spike(base, a, size, m.active, reduced);
                }
            }
        }
        self.orchard_rim(
            g,
            m.center,
            MINT_GARDEN_RADIUS,
            side_tint(m.friendly),
            visible * 0.64,
            reduced,
        );
    }

    fn ember_field(&mut self, g: &Game, trail: &EmberTrail, reduced: bool) {
        let tail = ease(trail.life / 0.33);
        for (j, seed) in trail.seeds.iter().enumerate() {
            let growth = ease((trail.age - seed.laid) / 0.12) * tail;
            if growth <= 0.005 {
                continue;
            }
            let elapsed = seed.ignite.map(|at| trail.age - at);
            if elapsed.is_some_and(|age| age > EMBER_BURN + 0.40) {
                continue;
            }
            let foot = seed.pos + Vec3::Y * floor_offset(seed.pos);
            let warning = elapsed.map_or(0., |age| ease((age + 0.18) / 0.18));
            let flame =
                elapsed.map_or(0., |age| ease(age / 0.11) * ease((EMBER_BURN - age) / 0.27));
            let char = elapsed.map_or(0., |age| ease((age - EMBER_BURN + 0.2) / 0.30));
            let rot = Quat::from_rotation_y(j as f32 * 2.399);
            let tone = color("#c49a49")
                .lerp(color("#ffb042"), warning)
                .lerp(color("#5d3b2a"), char);
            self.orchard_lit(
                BALL,
                foot + Vec3::Y * 0.028,
                v(0.090, 0.051, 0.137) * growth,
                tone,
                rot,
                0.06 + warning * 0.45,
                1.,
            );
            if !reduced {
                self.orchard_lit(
                    BALL,
                    foot + Vec3::Y * 0.072,
                    v(0.017, 0.010, 0.090) * growth,
                    color("#663e2f"),
                    rot,
                    0.035,
                    1.,
                );
            }
            if flame <= 0.01 {
                continue;
            }
            let patch = EMBER_RADIUS * 0.70;
            if g.world.can_stand_height(seed.pos, patch, 0.06) {
                self.fade(
                    DISC,
                    foot + Vec3::Y * 0.008,
                    v(patch, 1., patch * 0.92),
                    side_tint(trail.friendly).lerp(color("#9d6438"), 0.70),
                    flame * 0.15,
                );
            }
            // Short tongues stay attached to the ignited seed and illuminate
            // adjacent patches along the chain. No fire above jumping height.
            for k in 0..if reduced { 1 } else { 3 } {
                let a = j as f32 * 2.399 + k as f32 * 2.10;
                let sw = if reduced {
                    0.
                } else {
                    0.05 * (trail.age * 12. + a).sin()
                };
                let offset = v(a.cos() * k as f32 * 0.13, 0., a.sin() * k as f32 * 0.13);
                let p = foot + offset;
                if !g.world.can_stand_height(p, 0.12, 0.8)
                    || !visible_segment(&g.world.obstacles, foot, p, 0.08)
                {
                    continue;
                }
                let height = (0.64 - 0.14 * k as f32 + sw) * flame;
                let q = Quat::from_rotation_y(a) * Quat::from_rotation_z(sw * 2.6);
                self.add(
                    FLAME,
                    p + Vec3::Y * height * 0.5,
                    v(0.20, height, 0.20) * v(flame, 1., flame),
                    Vec3::ONE,
                    q,
                    flame * 0.94,
                );
            }
            if !reduced {
                let lift = (trail.age * 2.30 + j as f32 * 0.17).fract();
                self.fade(
                    LIGHT,
                    foot + v(
                        0.03 * (j as f32).sin(),
                        0.35 + 0.42 * lift,
                        0.04 * (j as f32).cos(),
                    ),
                    Vec3::splat(0.045 * (1. - lift * 0.5)),
                    color("#ffce6a"),
                    flame * (1. - lift) * 0.65,
                );
            }
        }
    }

    fn pineapple_crown(&mut self, g: &Game, c: &Crown, view: EffectView, muzzle: Option<Vec3>) {
        let reduced = view.simple();
        let local = view.first_person && c.owner == 0;
        let fade = ease(c.life / 0.25);
        for (i, s) in c.pins.iter().enumerate() {
            if s.gone || c.age < s.begin {
                continue;
            }
            let delta = s.pos - s.previous;
            let (tip, axis, scale) = match muzzle {
                Some(at) => crown_pose(g, s, c.returning, c.age, at, local),
                None => (
                    s.pos,
                    delta.normalize_or((s.goal - s.from).normalize_or(Vec3::Y)),
                    1.,
                ),
            };
            let turn = Quat::from_rotation_arc(Vec3::Y, axis);
            let along = axis * scale;
            let base = tip - along * 0.37;
            let size = fade * scale;
            // Pointed golden scales share a tapered, green collar.
            self.orchard_lit(
                CONE,
                tip - along * 0.185,
                v(0.145, 0.37, 0.145) * size,
                color("#e6b049"),
                turn,
                0.10,
                fade,
            );
            self.orchard_lit(
                TUBE,
                base + along * 0.048,
                v(0.059, 0.115, 0.059) * size,
                color("#769d41"),
                turn,
                0.04,
                fade,
            );
            if !reduced {
                for side in [-1., 1.] {
                    let wing = turn * v(side * 0.058, -0.017, 0.) * scale;
                    self.orchard_lit(
                        CHIP,
                        base + along * 0.092 + wing,
                        v(0.056, 0.093, 0.029) * size,
                        color("#f2ce71"),
                        turn,
                        0.06,
                        fade,
                    );
                }
            }
            if s.settled {
                let marker = s.pos + Vec3::Y * 0.022;
                self.fade(
                    RING,
                    marker,
                    v(0.16, 1., 0.16) * scale,
                    color("#d8c45c"),
                    fade * 0.58,
                );
            } else if !reduced && delta.length_squared() > 0.002 {
                self.line(
                    tip - along * 0.395,
                    tip - along * 0.62,
                    0.025 * scale,
                    color("#e5d478"),
                    fade * (if c.returning { 0.58 } else { 0.35 }),
                );
                self.fade(
                    LIGHT,
                    tip - along * 0.475,
                    Vec3::splat(0.032 * scale),
                    color("#dec278"),
                    fade * (0.64 + 0.09 * (i as f32).sin()),
                );
            }
        }
    }

    fn onion_shell(&mut self, g: &Game, shell: &OnionGuard, t: f32, reduced: bool) {
        let visible = ease(shell.age / 0.23) * ease(shell.life / 0.25);
        let count = if reduced { 6 } else { 10 };
        for layer in 0..shell.layers {
            let radius = shell.radius + 0.26 + layer as f32 * 0.19;
            let tint = color(if layer == 0 { "#a8cc8a" } else { "#dcb6eb" });
            for i in 0..count {
                let a = i as f32 * TAU / count as f32
                    + layer as f32 * 0.25
                    + if reduced { 0. } else { t * 0.23 };
                let q = Quat::from_rotation_y(a);
                let p = shell.pos + q * v(0., shell.height * 0.47, radius);
                if !visible_segment(
                    &g.world.obstacles,
                    shell.pos + Vec3::Y * (shell.height * 0.45),
                    p,
                    0.03,
                ) || !g.world.can_stand_height(
                    p - Vec3::Y * (shell.height * 0.38),
                    0.05,
                    shell.height * 0.76,
                ) {
                    continue;
                }
                let height = shell.height * if layer == 0 { 0.37 } else { 0.42 };
                let width = radius * (if reduced { 0.30 } else { 0.21 });
                self.orchard_lit(
                    BALL,
                    p,
                    v(width, height, 0.050),
                    tint,
                    q,
                    0.09,
                    visible * if layer == 0 { 0.24 } else { 0.20 },
                );
                if !reduced {
                    // Each raised, curved vein is part of the onion skin.
                    self.orchard_lit(
                        BALL,
                        p + q * v(0., 0., 0.048),
                        v(0.012, height * 0.78, 0.006),
                        tint.lerp(Vec3::ONE, 0.14),
                        q,
                        0.16,
                        visible * 0.48,
                    );
                }
            }
            self.orchard_rim(g, shell.pos, radius, tint, visible * 0.76, reduced);
        }
        if shell.flash > 0. && !reduced {
            let u = 1. - shell.flash / 0.27;
            for i in 0..7 {
                let a = i as f32 * TAU / 7.;
                let radius = shell.radius + 0.37 + 0.33 * u;
                let p = shell.pos
                    + v(
                        a.cos() * radius,
                        0.72 + 0.2 * (u * PI).sin(),
                        a.sin() * radius,
                    );
                if visible_segment(&g.world.obstacles, shell.pos + Vec3::Y * 0.70, p, 0.03) {
                    self.add(
                        CHIP,
                        p,
                        v(0.07, 0.12, 0.035),
                        color("#dfc2ef"),
                        rot(a, a, u * 3.1),
                        (1. - u).clamp(0., 1.) * 0.76,
                    );
                }
            }
        }
    }

    fn onion_cloud(&mut self, g: &Game, cloud: &WeakCloud, reduced: bool) {
        let fade = ease(cloud.age / 0.16) * ease(cloud.life / 0.42);
        let radius = CLOUD_RADIUS * ease(cloud.age / 0.30);
        self.orchard_rim(
            g,
            cloud.pos,
            radius,
            side_tint(cloud.friendly),
            fade * 0.68,
            reduced,
        );
        for i in 0..if reduced { 8 } else { 18 } {
            let age = cloud.age * if reduced { 0. } else { 0.35 };
            let a = i as f32 * 2.399 + age;
            let r = radius * (0.23 + (i as f32 * 1.63).sin().abs() * 0.68);
            let Some(p) = floor(g, cloud.pos + v(a.cos() * r, 0., a.sin() * r)) else {
                continue;
            };
            if !visible_segment(
                &g.world.obstacles,
                cloud.pos + Vec3::Y * 0.30,
                p + Vec3::Y * 0.30,
                0.08,
            ) {
                continue;
            }
            let q = p + Vec3::Y * (0.25 + 0.20 * (a * 1.08).sin().abs());
            self.fade(
                CLOUD,
                q,
                v(0.43, 0.31, 0.42) * (radius / CLOUD_RADIUS).max(0.24),
                color(if i % 3 == 0 { "#9ec18b" } else { "#bc90c8" }),
                fade * 0.22,
            );
        }
    }

    fn lavender_flower(&mut self, g: &Game, bud: &LavenderBud, t: f32, reduced: bool) {
        if let Some(pos) = bud.flight_position() {
            let p = pos;
            let turn = Quat::from_rotation_x(if reduced { 0. } else { bud.age * 5.0 });
            self.orchard_lit(
                BALL,
                p,
                v(0.105, 0.15, 0.105),
                color("#b989d8"),
                turn,
                0.09,
                1.,
            );
            self.orchard_lit(
                CONE,
                p + turn * Vec3::Y * -0.11,
                v(0.095, 0.11, 0.095),
                color("#77a452"),
                turn * Quat::from_rotation_z(PI),
                0.04,
                1.,
            );
            let support = g.world.support_below(p, 0.02, p.y);
            self.shadow_on(p, 0.18, support);
            return;
        }
        if bud.flying() {
            return;
        }
        let growth = ease((bud.age - bud.delay - bud.flight) / 0.21) * ease(bud.life / 0.33);
        if growth <= 0.005 {
            return;
        }
        let bloom = if bud.bloomed {
            ease((bud.age - BLOOM_AT) / 0.32)
        } else {
            0.
        };
        let health = bud.hp / BUD_HEALTH;
        let base = bud.pos + Vec3::Y * floor_offset(bud.pos);
        let tip = base + Vec3::Y * (0.34 * growth);
        let green = color("#6e9c52");
        self.orchard_stem(base, tip, 0.026 * growth, green, 1.);
        for side in [-1., 1.] {
            let heading = v(side, 0.42, 0.18).normalize();
            let q = Quat::from_rotation_arc(Vec3::Z, heading);
            self.orchard_lit(
                BALL,
                base + Vec3::Y * (0.10 * growth) + heading * (0.09 * growth),
                v(0.048, 0.018, 0.12) * growth,
                color("#8db55d"),
                q,
                0.035,
                1.,
            );
        }
        for i in 0..if reduced { 5 } else { 7 } {
            let n = if reduced { 5. } else { 7. };
            let a = TAU * i as f32 / n + bud.id as f32 * 0.002;
            let out = v(a.cos(), 0., a.sin());
            let lift = if reduced {
                0.
            } else {
                (t * 3.0 + a).sin() * 0.018 * bloom
            };
            let direction =
                (out * (0.15 + 0.85 * bloom) + Vec3::Y * (0.96 - 0.63 * bloom + lift)).normalize();
            let p =
                tip + (out * (0.058 + bloom * 0.12) + Vec3::Y * (0.11 - bloom * 0.065)) * growth;
            let q = Quat::from_rotation_arc(Vec3::Y, direction);
            let tint = color("#956ab2")
                .lerp(color("#dec0f6"), health.clamp(0., 1.) * 0.85)
                .lerp(color("#eee0fd"), bloom * 0.28);
            self.orchard_lit(
                BALL,
                p,
                v(0.064 + 0.025 * bloom, 0.143 + 0.045 * bloom, 0.047) * growth,
                tint,
                q,
                0.05 + bloom * 0.18,
                1.,
            );
        }
        if bloom > 0.01 {
            self.orchard_lit(
                BALL,
                tip + Vec3::Y * 0.035,
                v(0.08, 0.055, 0.08) * growth,
                color("#e1df99"),
                Quat::IDENTITY,
                0.29,
                1.,
            );
            self.orchard_rim(
                g,
                bud.pos,
                BLOOM_RADIUS * (0.3 + 0.7 * bloom),
                side_tint(bud.friendly),
                growth * (1. - bloom * 0.4),
                reduced,
            );
        } else {
            self.orchard_rim(
                g,
                bud.pos,
                0.43,
                side_tint(bud.friendly),
                growth * 0.68,
                true,
            );
        }
        // Missing segments show the remaining bud health around its base.
        for j in 0..6 {
            if (j as f32 + 0.5) / 6. > health {
                continue;
            }
            let a = j as f32 * TAU / 6.;
            let p = base + v(a.cos() * 0.21, 0.009, a.sin() * 0.21);
            self.fade(
                LIGHT,
                p,
                v(0.025, 0.022, 0.025) * growth,
                color("#e3d4f5"),
                0.72 * growth,
            );
        }
    }

    pub(super) fn orchard(
        &mut self,
        g: &Game,
        t: f32,
        view: EffectView,
        muzzles: &HashMap<u64, Vec3>,
    ) {
        let reduced = view.simple();
        for link in &g.orchard.mint {
            self.mint_field(g, link, reduced);
        }
        for trail in &g.orchard.embers {
            self.ember_field(g, trail, reduced);
        }
        for crown in &g.orchard.crowns {
            let muzzle = muzzles.get(&crown.owner).copied().map(|muzzle| {
                if !view.first_person || crown.owner != 0 {
                    return muzzle;
                }
                // The view model can overlap a nearby wall. Keep its screen
                // direction but stop the visible return on our side of cover.
                let eye = g.eye();
                let clear = shots::clipped_end(g, eye, muzzle);
                if clear.distance_squared(muzzle) > 0.000001 {
                    eye.lerp(clear, 0.80)
                } else {
                    muzzle
                }
            });
            self.pineapple_crown(g, crown, view, muzzle);
        }
        for guard in &g.orchard.guards {
            self.onion_shell(g, guard, t, reduced);
        }
        for cloud in &g.orchard.clouds {
            self.onion_cloud(g, cloud, reduced);
        }
        for bud in &g.orchard.buds {
            self.lavender_flower(g, bud, t, reduced);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broto_sim::{Config, Input};

    #[test]
    fn local_crown_returns_to_the_barrel_without_filling_the_lens() {
        let mut g = Game::new(
            Config {
                plant: "abacaxi".into(),
                mode: "treino".into(),
                ..Default::default()
            },
            19,
        );
        g.world.obstacles.clear();
        g.player.grounded = true;
        g.step(
            1. / 60.,
            &Input {
                power: true,
                ..Default::default()
            },
        );
        let eye = g.eye();
        let muzzle = eye + v(0.28, -0.22, -0.90);
        let mut spine = g.orchard.crowns[0].pins[0].clone();
        spine.from = eye - Vec3::Z * 14.;
        spine.goal = eye;
        let mut last_scale = 1.;
        for distance in [4., 3., 2., 1., 0.5, 0.1, 0.] {
            spine.pos = eye - Vec3::Z * distance;
            let age = spine.begin + spine.duration * (1. - distance / 14.);
            let (tip, axis, scale) = crown_pose(&g, &spine, true, age, muzzle, true);
            if tip.distance(muzzle) > 0.001 {
                assert!(axis.dot((muzzle - tip).normalize()) > 0.999);
            }
            assert!(scale > 0. && scale <= last_scale);
            assert!(tip.distance(eye) > 0.62 * scale + 0.05);
            if distance == 4. {
                assert_eq!((tip, scale), (spine.pos, 1.));
            } else if distance == 0. {
                assert!(tip.distance(muzzle) < 0.001 && scale < 0.2);
            }
            last_scale = scale;
        }
        std::mem::swap(&mut spine.from, &mut spine.goal);
        assert!(
            crown_pose(&g, &spine, false, spine.begin, muzzle, true)
                .0
                .distance(muzzle)
                < 0.001
        );
    }

    #[test]
    fn close_wall_keeps_crown_contacts_but_not_full_size_spines_in_the_lens() {
        let mut g = Game::new(
            Config {
                plant: "abacaxi".into(),
                mode: "treino".into(),
                ..Default::default()
            },
            19,
        );
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        g.player.grounded = true;
        g.world.walkable.clear();
        g.world.bases = None;
        g.world.obstacles.clear();
        g.world.obstacles.push(broto_sim::Obstacle {
            x: 0.,
            z: -0.6,
            w: 6.,
            d: 0.2,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        for i in 0..30 {
            g.step(
                1. / 60.,
                &Input {
                    power: i == 0,
                    ..Default::default()
                },
            );
        }
        let pins = &g.orchard.crowns[0].pins;
        assert!(pins
            .iter()
            .all(|s| s.settled && s.pos.distance(g.eye()) < 0.6));
        for reduced in [true, false] {
            for first_person in [true, false] {
                let mut draw = DrawList(Vec::new());
                let view = EffectView {
                    first_person,
                    ..EffectView::external(reduced)
                };
                draw.orchard(
                    &g,
                    g.time,
                    view,
                    &HashMap::from([(0, g.eye() + v(0.28, -0.22, -0.9))]),
                );
                let cones = draw.0.iter().filter(|i| i.mesh == CONE);
                assert_eq!(cones.clone().count(), pins.len());
                for (item, pin) in cones.zip(pins) {
                    let tip = item.transform.transform_point3(Vec3::Y * 0.5);
                    assert!(tip.distance(pin.pos) < 0.001);
                    let length = item.transform.y_axis.truncate().length();
                    if first_person {
                        assert!(length <= tip.distance(g.eye()) * 0.16, "{length}");
                    } else {
                        assert!((length - 0.37).abs() < 0.001);
                    }
                }
                for mark in draw.0.iter().filter(|i| i.mesh == RING) {
                    assert_eq!(mark.transform.x_axis.x < 0.05, first_person);
                }
            }
        }
        // A short recall must travel down to the visible barrel even
        // when the view model would put its muzzle behind the wall.
        for i in 0..9 {
            g.step(
                1. / 60.,
                &Input {
                    power: i == 0,
                    ..Default::default()
                },
            );
        }
        assert!(g.orchard.crowns[0].returning);
        let mut draw = DrawList(Vec::new());
        let view = EffectView {
            first_person: true,
            ..Default::default()
        };
        draw.orchard(
            &g,
            g.time,
            view,
            &HashMap::from([(0, g.eye() + v(0.28, -0.22, -0.9))]),
        );
        let pin = draw.0.iter().find(|i| i.mesh == CONE).unwrap();
        let toward = pin.transform.transform_point3(Vec3::Y * 0.5) - g.eye();
        assert!(
            toward.y < 0. && toward.x > 0. && toward.z > -0.50,
            "{toward:?}"
        );
    }

    #[test]
    fn orchard_props_are_finite_and_reduced_mode_bounds_instance_count() {
        for id in ["hortela", "pimenta", "abacaxi", "cebola", "lavanda"] {
            let mut g = Game::new(
                Config {
                    plant: id.into(),
                    mode: "treino".into(),
                    ..Default::default()
                },
                19,
            );
            g.world.obstacles.clear();
            g.world.walkable.clear();
            g.world.bases = None;
            g.player.pos = Vec3::ZERO;
            g.player.yaw = 0.;
            g.player.grounded = true;
            g.step(
                1. / 60.,
                &Input {
                    power: true,
                    ..Default::default()
                },
            );
            for _ in 0..45 {
                g.step(
                    1. / 60.,
                    &Input {
                        forward: if id == "pimenta" { 0.8 } else { 0. },
                        ..Default::default()
                    },
                );
            }
            let mut draw = DrawList(Vec::new());
            let mut still = DrawList(Vec::new());
            draw.orchard(&g, g.time, EffectView::external(false), &HashMap::new());
            still.orchard(&g, g.time, EffectView::external(true), &HashMap::new());
            assert!(!draw.0.is_empty(), "{id}");
            assert!(still.0.len() <= draw.0.len() && draw.0.len() < 600, "{id}");
            assert!(
                draw.0.iter().all(|i| i.transform.is_finite()
                    && i.color.is_finite()
                    && i.emissive.is_finite()
                    && (0. ..=1.).contains(&i.opacity)),
                "{id}"
            );
        }
    }
}
