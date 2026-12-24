//! Three persistent plants grown in the clay planters. The leaves, fruit
//! skin and facial features are baked once, with an articulated pulse above
//! the fixed root crown.
use super::*;
use broto_sim::{Defense, DefenseKind};

fn radial(a: f32) -> Vec3 {
    vec3(a.sin(), 0., a.cos())
}

fn eyes(spacing: f32, depth: f32, size: Vec3, iris_color: [u32; 2]) -> Form {
    let mut f = Form::default();
    for side in [-1., 1.] {
        let c = vec3(side * spacing, 0., depth);
        f.globe(c, size * vec3(1.12, 1.10, 0.77), 0x302e29, 0x454736, 0.);
        f.globe(c + Vec3::Z * 0.012, size, 0xc9d6ad, 0xfffbde, 0.);
        let iris = c + vec3(-0.004, -0.002, size.z + 0.012);
        f.globe(
            iris,
            size * vec3(0.72, 0.76, 0.56),
            iris_color[0],
            iris_color[1],
            0.012,
        );
        f.globe(
            iris + Vec3::Z * (size.z * 0.39),
            size * vec3(0.51, 0.57, 0.52),
            0x15202a,
            0x19252a,
            0.,
        );
        f.globe(
            iris + vec3(-size.x * 0.19, size.y * 0.32, size.z * 0.9),
            Vec3::splat(size.x * 0.24),
            0xe3fff3,
            0xffffff,
            0.2,
        );
        f.globe(
            iris + vec3(size.x * 0.24, -size.y * 0.22, size.z * 0.91),
            Vec3::splat(size.x * 0.10),
            0xb2dfda,
            0xffffff,
            0.12,
        );
    }
    f
}

fn pepper_skin(f: &mut Form, center: Vec3, size: Vec3) {
    f.skin(
        32,
        26,
        |a, t| {
            let r = (PI * t).sin().max(0.).powf(0.73) * (0.48 + 0.96 * t);
            let lobes = 1. + 0.065 * (a * 5.).cos() * smooth((t - 0.48) / 0.42);
            center
                + size
                    * vec3(
                        a.sin() * r * lobes + 0.30 * (1. - t).powi(3),
                        t * 2. - 1.,
                        a.cos() * r * lobes,
                    )
        },
        |a, t| {
            let gloss = (a + 0.62).cos().max(0.).powi(8) * (PI * t).sin();
            swatch(0xba2526)
                .lerp(swatch(0xff6535), 0.26 + t * 0.60)
                .lerp(swatch(0xffaa5c), gloss * 0.26)
        },
        0.008,
    );
}

fn pepper_roots() -> Form {
    let mut f = Form::default();
    f.globe(
        Vec3::Y * 0.07,
        vec3(0.19, 0.12, 0.19),
        0x31563a,
        0x7cab35,
        0.,
    );
    f.globe(
        Vec3::Y * 0.17,
        vec3(0.075, 0.19, 0.075),
        0x36582b,
        0x6eac38,
        0.,
    );
    for j in 0..6 {
        let a = (j as f32 + 0.40) * TAU / 6.;
        let n = radial(a);
        f.blade(
            Vec3::Y * 0.09,
            n * 0.24 + Vec3::Y * 0.34,
            n * 0.44 + Vec3::Y * 0.23,
            radial(a + PI * 0.5),
            0.11,
            0x255e36,
            0xa8d645,
        );
    }
    for side in [-1., 1.] {
        pepper_skin(
            &mut f,
            vec3(side * 0.29, 0.32, -0.09),
            vec3(0.13, 0.24, 0.14),
        );
        f.globe(
            vec3(side * 0.29, 0.53, -0.09),
            vec3(0.09, 0.047, 0.08),
            0x365f25,
            0x96c538,
            0.,
        );
    }
    f
}

fn pepper_body() -> Form {
    let mut f = Form::default();
    pepper_skin(&mut f, Vec3::ZERO, vec3(0.267, 0.36, 0.27));
    for side in [-1., 1.] {
        f.curve(
            vec3(side * 0.046, 0.13, 0.278),
            vec3(side * 0.108, 0.19, 0.273),
            vec3(side * 0.163, 0.18, 0.238),
            0.018,
            0x782e24,
        );
        f.globe(
            vec3(side * 0.183, -0.023, 0.197),
            vec3(0.034, 0.017, 0.023),
            0xee6432,
            0xffb66a,
            0.025,
        );
    }
    f.curve(
        vec3(-0.053, -0.12, 0.184),
        vec3(0., -0.18, 0.159),
        vec3(0.077, -0.108, 0.195),
        0.012,
        0x702327,
    );
    f
}

fn pepper_top() -> Form {
    let mut f = Form::default();
    f.globe(
        Vec3::Y * 0.30,
        vec3(0.126, 0.064, 0.127),
        0x32652e,
        0x9ace42,
        0.,
    );
    for j in 0..5 {
        let a = (j as f32 + 0.5) * TAU / 5.;
        let n = radial(a);
        f.blade(
            Vec3::Y * 0.32,
            n * 0.16 + Vec3::Y * 0.29,
            n * 0.205 + Vec3::Y * 0.22,
            radial(a + PI * 0.5),
            0.072,
            0x30642c,
            0xb0d63c,
        );
    }
    f.globe(
        vec3(-0.025, 0.373, 0.),
        vec3(0.041, 0.087, 0.043),
        0x376a2d,
        0x9ed03a,
        0.,
    );
    f.blade(
        vec3(-0.025, 0.41, 0.),
        vec3(-0.13, 0.52, -0.016),
        vec3(-0.24, 0.50, 0.014),
        Vec3::Z,
        0.044,
        0x347431,
        0xb6db4e,
    );
    f
}

fn bamboo_roots() -> Form {
    let mut f = Form::default();
    for i in 0..5 {
        let a = i as f32 * TAU / 5. + 0.5;
        let n = radial(a);
        f.blade(
            Vec3::Y * 0.04,
            n * 0.22 + Vec3::Y * 0.15,
            n * 0.40 + Vec3::Y * 0.11,
            radial(a + PI * 0.5),
            0.053,
            0x246d3e,
            0xbddc59,
        );
    }
    f
}

fn bamboo_body() -> Form {
    let mut f = Form::default();
    // The thick upper chamber sits atop three ridged internodes. Each node
    // is a raised annulus, rather than a painted horizontal stripe.
    f.skin(
        36,
        80,
        |a, t| {
            let y = -0.91 + t * 1.22;
            let nodes = [0.06f32, 0.33, 0.59, 0.97]
                .iter()
                .map(|at| (1. - ((t - at).abs() / 0.033)).max(0.).powi(2))
                .sum::<f32>();
            let radius = 0.123 + 0.078 * smooth((t - 0.51) / 0.19) + 0.019 * nodes;
            radial(a) * radius + Vec3::Y * y
        },
        |a, t| {
            let node = [0.06f32, 0.33, 0.59, 0.97]
                .iter()
                .map(|at| (1. - ((t - at).abs() / 0.030)).max(0.))
                .sum::<f32>();
            let grain = (a * 13.).sin().powi(8);
            swatch(0x35844d)
                .lerp(swatch(0xa4d863), 0.47 + 0.38 * t)
                .lerp(swatch(0xe7d98a), node * 0.84)
                * (1. - grain * 0.065)
        },
        0.,
    );
    // A cut, hollow crown and a side-facing seed opening in the living cane.
    f.skin(
        32,
        10,
        |a, t| radial(a) * (0.203 - 0.065 * t) + Vec3::Y * (0.31 - 0.018 * t),
        |_, t| swatch(0xa6d671).lerp(swatch(0x497c42), t),
        0.,
    );
    f.globe(
        Vec3::Y * 0.267,
        vec3(0.139, 0.024, 0.139),
        0x26493a,
        0x37654a,
        0.,
    );
    f.globe(
        vec3(0., -0.153, 0.182),
        vec3(0.098, 0.086, 0.061),
        0x477b3d,
        0xc7e071,
        0.,
    );
    f.globe(
        vec3(0., -0.153, 0.230),
        vec3(0.070, 0.056, 0.021),
        0x203f31,
        0x244b37,
        0.015,
    );
    for side in [-1., 1.] {
        f.curve(
            vec3(side * 0.031, 0.093, 0.211),
            vec3(side * 0.083, 0.13, 0.206),
            vec3(side * 0.127, 0.117, 0.181),
            0.013,
            0x2d6540,
        );
    }
    f
}

fn bamboo_top() -> Form {
    let mut f = Form::default();
    for (i, a) in [0.88f32, 1.65, 2.52, 3.78, 4.69, 5.48]
        .into_iter()
        .enumerate()
    {
        let n = radial(a);
        let y = if i % 2 == 0 { 0.05 } else { -0.35 };
        let reach = if i % 2 == 0 { 0.43 } else { 0.39 };
        f.blade(
            n * 0.145 + Vec3::Y * y,
            n * 0.32 + Vec3::Y * (y + 0.35),
            n * reach + Vec3::Y * (y + 0.31),
            radial(a + PI * 0.5),
            0.067,
            0x256f46,
            0xb7df64,
        );
    }
    f
}

fn mint_leaf(f: &mut Form, start: Vec3, middle: Vec3, end: Vec3, across: Vec3, width: f32) {
    f.skin(
        16,
        34,
        |a, t| {
            let (s, c) = a.sin_cos();
            let r = width * (PI * t).sin().max(0.).powf(0.57) * (1. + 0.11 * (t * TAU * 7.).cos());
            let tangent = (middle - start).lerp(end - middle, t).normalize_or_zero();
            let norm = across.cross(tangent).normalize_or_zero();
            start.lerp(middle, t).lerp(middle.lerp(end, t), t)
                + across * (r * s)
                + norm * (r * (0.16 * c + 0.14 * (1. - s.abs()).powi(6)))
        },
        |a, t| {
            let vein = (0.5 + 0.5 * (t * TAU * 7. - a.sin().abs() * 4.).cos()).powi(14);
            swatch(0x167b64)
                .lerp(swatch(0x80dca8), 0.23 + 0.65 * t)
                .lerp(
                    swatch(0xd2f1be),
                    0.38 * a.cos().powi(18) + 0.13 * vein + 0.21 * a.sin().powi(18),
                )
        },
        0.,
    );
}

fn mint_roots() -> Form {
    let mut f = Form::default();
    f.globe(
        Vec3::Y * 0.14,
        vec3(0.092, 0.18, 0.092),
        0x286c52,
        0x75c68b,
        0.,
    );
    for j in 0..7 {
        let a = (j as f32 + 0.4) * TAU / 7.;
        let n = radial(a);
        mint_leaf(
            &mut f,
            Vec3::Y * 0.055,
            n * 0.25 + Vec3::Y * 0.28,
            n * 0.46 + Vec3::Y * 0.20,
            radial(a + PI * 0.5),
            0.145,
        );
    }
    f
}

fn mint_body() -> Form {
    let mut f = Form::default();
    f.globe(
        Vec3::ZERO,
        vec3(0.257, 0.252, 0.235),
        0x287b66,
        0x8fdfad,
        0.,
    );
    f.globe(
        vec3(0., -0.10, 0.19),
        vec3(0.135, 0.094, 0.043),
        0x75c69d,
        0xbfe8b3,
        0.,
    );
    for side in [-1., 1.] {
        f.curve(
            vec3(side * 0.041, 0.117, 0.216),
            vec3(side * 0.106, 0.156, 0.205),
            vec3(side * 0.164, 0.108, 0.168),
            0.011,
            0x226e63,
        );
        f.globe(
            vec3(side * 0.177, -0.066, 0.172),
            vec3(0.042, 0.023, 0.020),
            0xc58282,
            0xf6af9d,
            0.025,
        );
    }
    f.curve(
        vec3(-0.043, -0.109, 0.23),
        vec3(0., -0.174, 0.23),
        vec3(0.043, -0.109, 0.23),
        0.011,
        0x265c49,
    );
    f
}

fn mint_top() -> Form {
    let mut f = Form::default();
    for j in 0..5 {
        let a = 0.87 + j as f32 * (TAU - 1.74) / 4.;
        let n = radial(a);
        mint_leaf(
            &mut f,
            n * 0.10 - Vec3::Y * 0.15,
            n * 0.37 + Vec3::Y * 0.04,
            n * 0.42 + Vec3::Y * (0.18 + 0.12 * (j % 2) as f32),
            radial(a + PI * 0.5),
            0.12,
        );
    }
    // Mint's pale lilac flower spike is behind the eyes, above the leaf fan.
    f.globe(
        vec3(0.01, 0.25, -0.12),
        vec3(0.027, 0.20, 0.028),
        0x37785d,
        0x86c58b,
        0.,
    );
    for j in 0..3 {
        let y = 0.30 + j as f32 * 0.061;
        for i in 0..5 {
            let a = i as f32 * TAU / 5. + j as f32 * 0.6;
            let p = vec3(0.01, y, -0.12) + radial(a) * (0.073 - 0.013 * j as f32);
            f.globe(p, vec3(0.029, 0.026, 0.029), 0xba91cc, 0xf1d8f6, 0.04);
        }
    }
    f
}

struct Cultivar {
    roots: Mesh,
    body: Mesh,
    eyes: Mesh,
    top: Mesh,
}
impl Cultivar {
    fn new(g: &Device, roots: Form, body: Form, eyes: Form, top: Form) -> Self {
        Self {
            roots: roots.upload(g),
            body: body.upload(g),
            eyes: eyes.upload(g),
            top: top.upload(g),
        }
    }
}

pub(super) struct Cultivars {
    pepper: Cultivar,
    bamboo: Cultivar,
    mint: Cultivar,
}
impl Cultivars {
    pub(super) fn new(g: &Device) -> Self {
        Self {
            pepper: Cultivar::new(
                g,
                pepper_roots(),
                pepper_body(),
                eyes(
                    0.102,
                    0.245,
                    vec3(0.067, 0.077, 0.033),
                    [0xad591e, 0xe6bb52],
                ),
                pepper_top(),
            ),
            bamboo: Cultivar::new(
                g,
                bamboo_roots(),
                bamboo_body(),
                eyes(
                    0.080,
                    0.185,
                    vec3(0.049, 0.066, 0.026),
                    [0x316646, 0x91b854],
                ),
                bamboo_top(),
            ),
            mint: Cultivar::new(
                g,
                mint_roots(),
                mint_body(),
                eyes(
                    0.105,
                    0.212,
                    vec3(0.071, 0.082, 0.036),
                    [0x257b85, 0x78d8c4],
                ),
                mint_top(),
            ),
        }
    }

    pub(super) fn draw(&self, shader: &Shader, d: &Defense, root: Mat4, light: Option<Mat4>) {
        let (form, height, eye_height, duration, pulse_color) = match d.kind {
            DefenseKind::Pepper => (&self.pepper, 0.57, 0.045, 0.48, vec3(0.22, 0.06, 0.015)),
            DefenseKind::Bamboo => (&self.bamboo, 0.91, 0.015, 0.30, vec3(0.10, 0.16, 0.025)),
            DefenseKind::Mint => (&self.mint, 0.47, 0.022, 0.65, vec3(0.035, 0.16, 0.10)),
            _ => return,
        };
        let part = |mesh: &Mesh, m: Mat4| {
            if let Some(l) = light {
                shader.mat("mvp", l * m)
            } else {
                shader.mat("model", m)
            }
            mesh.draw();
        };
        let tone = |tint: Vec3, flash: Vec3| {
            if light.is_none() {
                shader.v3("tint", tint);
                shader.v3("flash", flash);
            }
        };
        let opening = smooth(d.age / 0.52);
        let rise = (opening
            + 0.065 * smooth((d.age - 0.22) / 0.13) * (1. - smooth((d.age - 0.35) / 0.28)))
        .max(0.006);
        let pulse = 1. - smooth(d.pulse_age / duration);
        let recoil = smooth(d.pulse_age / 0.045) * (1. - smooth((d.pulse_age - 0.045) / duration));
        let breathe = (d.age * 2.8 + height * 5.).sin();
        let hit = d.hit.clamp(0., 1.);
        let life = (d.hp / d.max_hp.max(1.)).clamp(0., 1.);
        let tint = Vec3::ONE.lerp(vec3(0.85, 0.79, 0.68), (1. - life) * 0.35);
        let hurt = vec3(0.17, 0.045, 0.018) * hit.powi(2);
        let plant = root
            * Mat4::from_translation(Vec3::Y * 0.308)
            * Mat4::from_scale(vec3(rise.sqrt(), rise, rise.sqrt()));
        tone(tint, hurt);
        part(
            &form.roots,
            plant
                * Mat4::from_scale(vec3(
                    1. + 0.055 * pulse,
                    1. - 0.05 * pulse,
                    1. + 0.055 * pulse,
                )),
        );
        let (pitch, squash, flare) = match d.kind {
            DefenseKind::Pepper => (
                0.10 * pulse - 0.08 * recoil,
                -0.075 * pulse + 0.065 * recoil,
                1. + 0.12 * pulse,
            ),
            DefenseKind::Bamboo => (
                -0.13 * recoil + 0.02 * pulse,
                -0.028 * recoil,
                1. + 0.048 * pulse,
            ),
            DefenseKind::Mint => (0.026 * pulse, 0.06 * pulse, 1. + 0.12 * pulse),
            _ => unreachable!(),
        };
        let stalk = plant
            * Mat4::from_rotation_z(0.026 * breathe + 0.07 * hit * (d.age * 37.).sin())
            * Mat4::from_rotation_x(pitch + 0.018 * (d.age * 1.9).cos())
            * Mat4::from_scale(vec3(1. - squash * 0.45, 1. + squash, 1. - squash * 0.45));
        let head = stalk * Mat4::from_translation(Vec3::Y * height);
        tone(tint, hurt + pulse_color * (0.40 * pulse));
        part(&form.body, head);
        tone(tint, hurt);
        let blink = (1. - ((d.age + 0.35 + height).rem_euclid(3.65) - 0.11).abs() / 0.10).max(0.);
        let open = (1. - 0.94 * blink - 0.55 * hit - 0.24 * recoil).max(0.08);
        part(
            &form.eyes,
            head * Mat4::from_translation(Vec3::Y * eye_height)
                * Mat4::from_scale(vec3(1., open, 1.)),
        );
        tone(tint, hurt + pulse_color * pulse);
        part(
            &form.top,
            head * Mat4::from_rotation_z(0.023 * breathe - 0.035 * recoil)
                * Mat4::from_scale(vec3(flare, 1. + 0.028 * pulse, flare)),
        );
        tone(Vec3::ONE, Vec3::ZERO);
    }
}
