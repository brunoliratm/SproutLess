//! Persistent clay planters and the thorn plant. All decorative details are
//! baked into the meshes; only the plant's rig moves above the soil.
use super::*;
use broto_sim::{Defense, DefenseKind};

const SOIL: f32 = 0.318;
const CLAY: u32 = 0xc76c42;
const OCHRE: u32 = 0xf4ba80;

fn radial(a: f32) -> Vec3 {
    vec3(a.sin(), 0., a.cos())
}

fn wall_radius(y: f32) -> f32 {
    let t = (y / 0.326).clamp(0., 1.);
    0.348 + 0.092 * t + 0.012 * (t * PI).sin()
}

fn clay_band(f: &mut Form, y: f32, r: f32, width: f32, height: f32, colors: [u32; 2]) {
    f.skin(
        48,
        12,
        |a, t| {
            let (s, c) = (t * TAU).sin_cos();
            radial(a) * (r + width * c) + Vec3::Y * (y + height * s)
        },
        |a, t| {
            swatch(colors[0]).lerp(
                swatch(colors[1]),
                0.48 + 0.36 * (TAU * t).sin() + 0.06 * (a * 13.).sin(),
            )
        },
        0.,
    );
}

// Pressed ornament shaped to the curvature of the ceramic, so the gold
// slip remains flush with the clay on all sides of the planter.
fn slip(f: &mut Form, angle: f32, from: Vec2, via: Vec2, to: Vec2, width: f32) {
    let point = |p: Vec2| radial(angle + p.x) * (wall_radius(p.y) + 0.004) + Vec3::Y * p.y;
    f.skin(
        10,
        16,
        |a, t| {
            let p = from.lerp(via, t).lerp(via.lerp(to, t), t);
            let dir = (via - from).lerp(to - via, t).normalize_or_zero();
            let across = Vec2::new(-dir.y, dir.x);
            let w = width * (t * PI).sin().max(0.).powf(0.68);
            point(p + across * (a.sin() * w))
                + radial(angle + p.x) * (0.0035 * (a.cos() * (t * PI).sin()))
        },
        |a, t| swatch(0xd69150).lerp(swatch(0xffd59d), 0.30 + 0.38 * t + 0.21 * a.cos()),
        0.,
    );
}

fn planter() -> Form {
    let mut f = Form::default();
    // The turned vessel has a broad, gently rounded foot and a taper into
    // the rolled lip. The darkest ochre picks out the concentric clay grain.
    f.skin(
        72,
        44,
        |a, t| {
            let y = 0.326 * t;
            radial(a) * wall_radius(y) + Vec3::Y * y
        },
        |a, t| {
            let streaks = (a * 11. + 2.8 * t).cos() * (a * 23. - 5. * t).sin();
            let rings = (t * 12. * TAU + 0.16 * (a * 3.).sin()).cos().powi(12);
            let neck = smooth((t - 0.77) / 0.11);
            swatch(0xa44c32)
                .lerp(swatch(CLAY), 0.39 + 0.45 * t + 0.065 * streaks)
                .lerp(swatch(0xd68b59), 0.34 * neck)
                * (1. - 0.085 * rings)
        },
        0.,
    );
    clay_band(&mut f, 0.021, 0.345, 0.008, 0.021, [0x88432d, 0xd28657]);
    clay_band(
        &mut f,
        0.058,
        wall_radius(0.058),
        0.003,
        0.004,
        [0x955333, OCHRE],
    );
    clay_band(
        &mut f,
        0.272,
        wall_radius(0.272),
        0.005,
        0.004,
        [0x89462d, OCHRE],
    );
    clay_band(
        &mut f,
        0.298,
        wall_radius(0.298),
        0.008,
        0.010,
        [0x9d4e33, 0xe5a16c],
    );
    clay_band(&mut f, 0.347, 0.438, 0.032, 0.033, [0xb05a36, 0xeaa572]);

    // Four repeating botanical stamps give the vessel a front and back
    // equally legible at the low oblique camera angle.
    for j in 0..4 {
        let a = j as f32 * TAU / 4.;
        slip(
            &mut f,
            a,
            Vec2::new(0., 0.092),
            Vec2::new(-0.065, 0.159),
            Vec2::new(0., 0.239),
            0.0075,
        );
        for side in [-1., 1.] {
            slip(
                &mut f,
                a,
                Vec2::new(-0.027, 0.14),
                Vec2::new(side * 0.19, 0.155),
                Vec2::new(side * 0.235, 0.216),
                0.024,
            );
            let p = radial(a + side * 0.32) * (wall_radius(0.151) + 0.002) + Vec3::Y * 0.151;
            f.globe(p, Vec3::splat(0.012), 0xad5e3b, OCHRE, 0.);
        }
    }

    // The recessed soil meets the inside of the rolled lip; its uneven
    // surface and tiny clods show the vessel remains full when unplanted.
    f.skin(
        56,
        20,
        |a, t| {
            let r = 0.424 * (1. - t);
            let rough = (a * 9. + 7. * t).sin() * (a * 16. - 11. * t).cos();
            radial(a) * r + Vec3::Y * (SOIL + 0.010 * t + 0.006 * rough * (1. - t))
        },
        |a, t| {
            let grain = (a * 37. + 25. * t).sin() * (a * 29. + 66. * t).cos();
            swatch(0x513a2a).lerp(swatch(0x936644), 0.28 + 0.37 * t + 0.19 * grain)
        },
        0.,
    );
    for j in 0..23 {
        let a = j as f32 * 2.399963;
        let r = 0.37 * ((j as f32 + 0.57) / 23.).sqrt();
        let size = 0.015 + 0.009 * (j as f32 * 4.71).sin().abs();
        f.globe(
            radial(a) * r + Vec3::Y * (SOIL + 0.006),
            vec3(size, 0.010 + 0.002 * (j % 4) as f32, size * 0.6),
            0x544134,
            if j % 5 == 0 { 0xc29a65 } else { 0x9c7354 },
            0.,
        );
    }
    f
}

fn seed_marker() -> Form {
    let mut f = Form::default();
    // The raised mint seed is a small pictogram hovering above the soil.
    f.globe(
        Vec3::Y * 0.055,
        vec3(0.036, 0.053, 0.036),
        0x55b470,
        0xdaf5a1,
        0.50,
    );
    for side in [-1., 1.] {
        f.blade(
            Vec3::Y * 0.088,
            vec3(side * 0.045, 0.19, 0.),
            vec3(side * 0.125, 0.15, 0.),
            Vec3::Z,
            0.039,
            0x82d17f,
            0xeaffcd,
        );
    }
    f.skin(
        44,
        8,
        |a, t| {
            let (s, c) = (TAU * t).sin_cos();
            radial(a) * (0.13 + 0.010 * c) + Vec3::Y * (0.009 * s)
        },
        |a, _| swatch(0x75d5a7).lerp(swatch(0xd8ffd2), 0.4 + 0.4 * a.cos().powi(2)),
        0.50,
    );
    f
}

// The serrated margins widen and taper five times along a fleshy leaf.
// Olive edges catch the light independently of the smooth bottle-green
// middle and its raised vein.
fn serrated(f: &mut Form, start: Vec3, arc: Vec3, tip: Vec3, across: Vec3, width: f32) {
    f.skin(
        16,
        48,
        |a, t| {
            let (s, c) = a.sin_cos();
            let scallops = ((t * 5.5).rem_euclid(1.) * TAU).cos();
            let w = width * (PI * t).sin().max(0.).powf(0.72) * (1. + 0.21 * scallops);
            let tangent = (arc - start).lerp(tip - arc, t).normalize_or_zero();
            let normal = across.cross(tangent).normalize_or_zero();
            let fold = c * 0.18 + 0.22 * (1. - s.abs()).powi(9) - 0.13 * s * s;
            start.lerp(arc, t).lerp(arc.lerp(tip, t), t) + across * (s * w) + normal * (w * fold)
        },
        |a, t| {
            let edge = a.sin().abs().powi(16);
            let rib = (1. - a.sin().abs()).powi(16) * a.cos().max(0.);
            let vein = (0.5 + 0.5 * (t * 7. * TAU - a.sin().abs() * 3.1).cos()).powi(12);
            swatch(0x165749)
                .lerp(swatch(0x75a945), 0.15 + 0.60 * t)
                .lerp(swatch(0xc0de69), 0.74 * edge + 0.30 * rib + 0.13 * vein)
                .lerp(swatch(0xe3aa55), t.powi(12) * 0.84)
        },
        0.,
    );
}

fn thorn_roots() -> Form {
    let mut f = Form::default();
    f.globe(
        Vec3::Y * 0.085,
        vec3(0.23, 0.17, 0.23),
        0x254f36,
        0x629540,
        0.,
    );
    for j in 0..6 {
        let a = (j as f32 + 0.45) * TAU / 6.;
        let dir = radial(a);
        let side = radial(a + PI * 0.5);
        let taller = j % 2 == 0;
        serrated(
            &mut f,
            Vec3::Y * 0.075 + dir * 0.045,
            dir * 0.28 + Vec3::Y * if taller { 0.35 } else { 0.22 },
            dir * if taller { 0.44 } else { 0.48 } + Vec3::Y * if taller { 0.28 } else { 0.12 },
            side,
            0.107,
        );
    }
    f
}

fn thorn_body() -> Form {
    let mut f = Form::default();
    f.skin(
        40,
        32,
        |a, t| {
            let (h, r) = ((t - 0.5) * PI).sin_cos();
            let pleats = 0.015 * (a * 8.).cos().powi(2) * (1. - a.cos().max(0.).powi(4));
            let shoulder = 1.08 - 0.13 * h;
            vec3(
                a.sin() * r * (0.287 + pleats) * shoulder,
                h * 0.375,
                a.cos() * r * (0.265 + pleats) - 0.014 * h,
            )
        },
        |a, t| {
            let groove = (a * 8.).cos().powi(14) * (1. - a.cos().max(0.));
            let face = a.cos().max(0.).powi(7) * (t * PI).sin();
            swatch(0x2d7247)
                .lerp(swatch(0x91cd55), 0.22 + 0.67 * t)
                .lerp(swatch(0xb7d969), 0.36 * face)
                * (1. - 0.17 * groove)
        },
        0.,
    );
    for side in [-1., 1.] {
        f.globe(
            vec3(side * 0.198, -0.077, 0.189),
            vec3(0.046, 0.029, 0.019),
            0xa77e39,
            0xe0ac6b,
            0.,
        );
        for j in 0..2 {
            f.globe(
                vec3(
                    side * (0.215 + 0.018 * j as f32),
                    -0.032 - 0.021 * j as f32,
                    0.186 - 0.027 * j as f32,
                ),
                Vec3::splat(0.011),
                0xcba350,
                0xf2d78c,
                0.05,
            );
        }
        f.curve(
            vec3(side * 0.062, 0.159, 0.24),
            vec3(side * 0.119, 0.182, 0.231),
            vec3(side * 0.173, 0.153, 0.211),
            0.012,
            0x37663d,
        );
    }
    f.curve(
        vec3(-0.065, -0.087, 0.262),
        vec3(0., -0.162, 0.256),
        vec3(0.065, -0.087, 0.262),
        0.013,
        0x294334,
    );
    f
}

fn thorn_eyes() -> Form {
    let mut f = Form::default();
    for side in [-1., 1.] {
        let c = vec3(side * 0.107, 0., 0.246);
        f.globe(c, vec3(0.075, 0.092, 0.030), 0x255333, 0x486e39, 0.);
        f.globe(
            c + Vec3::Z * 0.014,
            vec3(0.062, 0.077, 0.030),
            0xbdd19b,
            0xfff7d2,
            0.,
        );
        let iris = c + vec3(0.006, -0.003, 0.041);
        f.globe(iris, vec3(0.048, 0.062, 0.018), 0x116450, 0x4c9083, 0.);
        f.globe(
            iris + vec3(0.002, 0.008, 0.011),
            vec3(0.034, 0.047, 0.017),
            0x202532,
            0x192b31,
            0.,
        );
        f.globe(
            iris + vec3(-0.014, 0.028, 0.024),
            Vec3::splat(0.016),
            0xe4fff6,
            0xffffff,
            0.36,
        );
        f.globe(
            iris + vec3(0.017, -0.020, 0.026),
            Vec3::splat(0.007),
            0xabefd8,
            0xffffff,
            0.18,
        );
    }
    f
}

fn sharp_thorn(f: &mut Form, start: Vec3, end: Vec3, r: f32, glow: f32) {
    let direction = (end - start).normalize_or_zero();
    let across = direction.cross(Vec3::Y).normalize_or_zero();
    let normal = across.cross(direction);
    f.skin(
        10,
        8,
        |a, t| {
            let width = r * (1. - t).powf(0.75);
            start.lerp(end, t) + (across * a.sin() + normal * a.cos()) * width
        },
        |a, t| swatch(0x9da84f).lerp(swatch(0xf8dd93), 0.16 + 0.68 * t + 0.12 * a.cos()),
        glow,
    );
}

fn thorn_crown() -> Form {
    let mut f = Form::default();
    // The long, slightly curved blades are arranged around the side and
    // back of the bud, leaving an unobstructed opening for the little face.
    for j in 0..7 {
        let a = 0.88 + j as f32 * (TAU - 1.76) / 6.;
        let dir = radial(a);
        let side = radial(a + PI * 0.5);
        let reach = if j % 2 == 0 { 0.47 } else { 0.41 };
        serrated(
            &mut f,
            dir * 0.12 - Vec3::Y * 0.14,
            dir * 0.37 + Vec3::Y * 0.12,
            dir * reach + Vec3::Y * (0.30 + 0.09 * (j % 2) as f32),
            side,
            0.11,
        );
        sharp_thorn(
            &mut f,
            dir * 0.263 - Vec3::Y * 0.10,
            dir * 0.42 - Vec3::Y * 0.05,
            0.032,
            0.,
        );
    }
    for j in 0..3 {
        let a = 1.07 + j as f32 * 2.07;
        let dir = radial(a);
        serrated(
            &mut f,
            dir * 0.06 + Vec3::Y * 0.23,
            dir * 0.14 + Vec3::Y * 0.37,
            dir * 0.25 + Vec3::Y * if j == 1 { 0.54 } else { 0.47 },
            radial(a + PI * 0.5),
            0.079,
        );
    }
    f
}

fn ejected_thorns() -> Form {
    let mut f = Form::default();
    for j in 0..14 {
        let a = j as f32 * TAU / 14.;
        let dir = radial(a);
        let y = if j % 2 == 0 { 0.04 } else { -0.03 };
        sharp_thorn(
            &mut f,
            dir * 0.89 + Vec3::Y * y,
            dir * 1.08 + Vec3::Y * (y + 0.028),
            0.022,
            0.43,
        );
    }
    f
}

pub(super) struct Planters {
    pot: Mesh,
    marker: Mesh,
    roots: Mesh,
    bud: Mesh,
    eyes: Mesh,
    crown: Mesh,
    thorns: Mesh,
    cultivars: super::cultivares::Cultivars,
}

impl Planters {
    pub(super) fn new(g: &Device) -> Self {
        Self {
            pot: planter().upload(g),
            marker: seed_marker().upload(g),
            roots: thorn_roots().upload(g),
            bud: thorn_body().upload(g),
            eyes: thorn_eyes().upload(g),
            crown: thorn_crown().upload(g),
            thorns: ejected_thorns().upload(g),
            cultivars: super::cultivares::Cultivars::new(g),
        }
    }

    pub(super) fn draw(&self, shader: &Shader, d: &Defense, light: Option<Mat4>) {
        let part = |mesh: &Mesh, model: Mat4| {
            if let Some(l) = light {
                shader.mat("mvp", l * model);
            } else {
                shader.mat("model", model);
            }
            mesh.draw();
        };
        let tone = |tint: Vec3, flash: Vec3| {
            if light.is_none() {
                shader.v3("tint", tint);
                shader.v3("flash", flash);
            }
        };
        let root = Mat4::from_translation(d.pos) * Mat4::from_rotation_y(d.yaw);
        tone(Vec3::ONE, Vec3::ZERO);
        part(&self.pot, root);
        if d.kind == DefenseKind::Pot && d.time <= 0. && light.is_none() {
            let hover = 0.018 * (3.1 * d.age).sin();
            part(
                &self.marker,
                root * Mat4::from_translation(Vec3::Y * (0.43 + hover))
                    * Mat4::from_rotation_y(0.46 * (d.age * 1.3).sin()),
            );
        }
        if matches!(
            d.kind,
            DefenseKind::Pepper | DefenseKind::Bamboo | DefenseKind::Mint
        ) {
            self.cultivars.draw(shader, d, root, light);
            return;
        }
        if d.kind != DefenseKind::Thorn {
            return;
        }

        let hit = d.hit.clamp(0., 1.);
        let life = (d.hp / d.max_hp.max(1.)).clamp(0., 1.);
        let opening = smooth(d.age / 0.52);
        let spring = smooth((d.age - 0.23) / 0.15) * (1. - smooth((d.age - 0.38) / 0.25));
        let rise = (opening + 0.065 * spring).max(0.006);
        // Brief recoil after a real volley, then settle back to the idle pose.
        let recoil = smooth(d.pulse_age / 0.14) * (1. - smooth((d.pulse_age - 0.14) / 0.23));
        let pulse = 1. - smooth(d.pulse_age / 0.24);
        let breath = (d.age * 2.1).sin();
        let hurt = vec3(0.17, 0.045, 0.018) * hit.powi(2);
        let tint = Vec3::ONE.lerp(vec3(0.85, 0.79, 0.65), (1. - life) * 0.35);
        tone(tint, hurt);
        let plant = root
            * Mat4::from_translation(Vec3::Y * (SOIL - 0.010))
            * Mat4::from_scale(vec3(rise.sqrt(), rise, rise.sqrt()));
        part(
            &self.roots,
            plant
                * Mat4::from_scale(vec3(
                    1. + 0.055 * pulse,
                    1. - 0.055 * pulse,
                    1. + 0.055 * pulse,
                )),
        );
        let head = plant
            * Mat4::from_translation(Vec3::Y * (0.59 + 0.010 * breath - 0.018 * recoil))
            * Mat4::from_rotation_z(0.028 * breath + 0.08 * hit * (d.age * 39.).sin())
            * Mat4::from_rotation_x(0.016 * (d.age * 2.6).cos() - 0.045 * pulse)
            * Mat4::from_scale(vec3(
                1. + 0.025 * pulse + 0.003 * breath,
                1. + 0.042 * pulse - 0.045 * recoil - 0.004 * breath,
                1. + 0.025 * pulse + 0.003 * breath,
            ));
        part(&self.bud, head);
        let blink = (1. - ((d.age + 0.51).rem_euclid(3.6) - 0.10).abs() / 0.09).max(0.);
        let eye_open = (1. - 0.95 * blink - 0.68 * hit - 0.20 * recoil).max(0.08);
        part(
            &self.eyes,
            head * Mat4::from_translation(Vec3::Y * 0.056)
                * Mat4::from_scale(vec3(1., eye_open, 1.)),
        );
        tone(tint, hurt + vec3(0.09, 0.15, 0.025) * pulse);
        let flare = (0.80 + opening * 0.20 + pulse * 0.13 - recoil * 0.045).max(0.1);
        part(
            &self.crown,
            head * Mat4::from_rotation_y(0.025 * breath)
                * Mat4::from_scale(vec3(flare, 1. - 0.09 * pulse + 0.05 * recoil, flare)),
        );
        // A volley of short physical spines flies out as the leaves snap.
        // Longer range combat effects are rendered through the game events.
        if light.is_none() && opening > 0.95 && d.pulse_age < 0.23 {
            let t = (d.pulse_age / 0.23).clamp(0., 1.);
            let expansion = 0.39 + 0.96 * t;
            tone(Vec3::ONE, vec3(0.08, 0.13, 0.06) * (1. - t));
            part(
                &self.thorns,
                root * Mat4::from_translation(Vec3::Y * (0.90 - t * 0.32))
                    * Mat4::from_scale(vec3(expansion, 1. - 0.6 * t, expansion)),
            );
        }
        tone(Vec3::ONE, Vec3::ZERO);
    }
}
