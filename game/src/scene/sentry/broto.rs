//! The frost lily grows directly from its planted crown. Each corolla blade
//! hinges at the receptacle, so the firing motion never shifts the face.
use super::*;
use broto_sim::Defense;

const HEAD_HEIGHT: f32 = 0.592;
const ROOT_HEIGHT: f32 = 0.068;
const EYE_HEIGHT: f32 = 0.023;

fn radial(a: f32) -> Vec3 {
    vec3(a.sin(), 0., a.cos())
}

fn roots() -> Form {
    let mut f = Form::default();
    f.globe(
        Vec3::Y * 0.035,
        vec3(0.115, 0.035, 0.115),
        0x235d65,
        0x69b5ae,
        0.,
    );
    // Alternating blue-green sepals cradle the stem, with pointed tips
    // resting just above the ground instead of floating around the bud.
    for j in 0..7 {
        let a = (j as f32 + 0.25) * TAU / 7.;
        let out = radial(a);
        let high = j % 2 == 0;
        f.blade(
            out * 0.025 + Vec3::Y * 0.048,
            out * 0.155 + Vec3::Y * if high { 0.215 } else { 0.112 },
            out * if high { 0.255 } else { 0.284 } + Vec3::Y * if high { 0.077 } else { 0.026 },
            radial(a + PI * 0.5),
            if high { 0.056 } else { 0.066 },
            0x29686f,
            if high { 0xa1e3df } else { 0x69b6bd },
        );
    }
    f
}

fn stalk_line(t: f32) -> Vec3 {
    vec3(
        -0.045 * (PI * t).sin(),
        HEAD_HEIGHT * t,
        -0.018 * (PI * t).sin(),
    )
}

fn stem() -> Form {
    let mut f = Form::default();
    f.skin(
        18,
        18,
        |a, t| {
            let r = 0.027 + 0.025 * (1. - t).powi(3) + 0.026 * t.powi(5);
            stalk_line(t) + radial(a) * r
        },
        |a, t| {
            let ridge = (a * 7.0 + t * 2.).cos().powi(12);
            swatch(0x296b7e).lerp(swatch(0x97d5dc), 0.23 + 0.55 * t + 0.13 * ridge)
        },
        0.,
    );
    for (side, at, tip) in [
        (-1., 0.39, vec3(-0.205, 0.315, -0.018)),
        (1., 0.57, vec3(0.18, 0.46, -0.04)),
    ] {
        let from = stalk_line(at);
        f.blade(
            from,
            from + vec3(side * 0.095, 0.045, -0.028),
            tip,
            Vec3::Z,
            0.037,
            0x31838f,
            0x9bdfe8,
        );
    }
    f
}

// Position facial details against the actual curved front of the receptacle.
fn cheek_surface(x: f32, y: f32) -> f32 {
    0.045
        + 0.095
            * (1. - (x / 0.128).powi(2) - ((y - 0.004) / 0.120).powi(2))
                .max(0.)
                .sqrt()
}

fn head() -> Form {
    let mut f = Form::default();
    // Six sepals remain visible in rear profile and attach to the stem.
    f.globe(
        vec3(0., -0.057, -0.038),
        vec3(0.092, 0.095, 0.077),
        0x226d89,
        0x80bad8,
        0.005,
    );
    for j in 0..6 {
        let a = j as f32 * TAU / 6. + 0.08;
        let out = vec3(a.sin(), a.cos(), 0.);
        f.blade(
            Vec3::Z * -0.047,
            out * 0.073 + Vec3::Z * -0.105,
            out * 0.143 + Vec3::Z * -0.079,
            vec3(a.cos(), -a.sin(), 0.),
            0.038,
            0x307e96,
            0x9cdbdc,
        );
    }
    f.globe(
        vec3(0., 0., -0.018),
        vec3(0.141, 0.140, 0.102),
        0x418ab6,
        0x8bcae4,
        0.008,
    );
    f.globe(
        vec3(0., 0.004, 0.045),
        vec3(0.128, 0.120, 0.095),
        0x64add4,
        0xabdfef,
        0.008,
    );
    let feature = |x, y| vec3(x, y, cheek_surface(x, y) + 0.002);
    f.curve(
        feature(-0.030, -0.045),
        feature(0., -0.070),
        feature(0.030, -0.045),
        0.006,
        0x375284,
    );
    for side in [-1., 1.] {
        // The little curved brow follows the skin and the colour of the
        // original sleepy-eyed lily, as do its frosted lavender freckles.
        f.curve(
            feature(side * 0.031, 0.081),
            feature(side * 0.058, 0.09),
            feature(side * 0.082, 0.078),
            0.0065,
            0x486695,
        );
        for (x, y, r) in [
            (0.088, -0.030, 0.009),
            (0.101, -0.019, 0.0055),
            (0.079, -0.038, 0.004),
        ] {
            f.globe(
                feature(side * x, y),
                vec3(r, r * 0.68, 0.004),
                0x7399ca,
                0xc2e7ff,
                0.016,
            );
        }
    }
    f
}

fn eye() -> Form {
    let mut f = Form::default();
    f.globe(
        vec3(0., 0., -0.002),
        vec3(0.040, 0.044, 0.016),
        0x334662,
        0x3d577d,
        0.,
    );
    f.globe(
        vec3(0., -0.007, 0.008),
        vec3(0.032, 0.034, 0.014),
        0x337eae,
        0x78c9e5,
        0.012,
    );
    f.globe(
        vec3(0., 0.004, 0.016),
        vec3(0.026, 0.029, 0.013),
        0x1a2d49,
        0x263f61,
        0.,
    );
    f.globe(
        vec3(-0.010, 0.015, 0.025),
        vec3(0.009, 0.010, 0.005),
        0xbbeaff,
        0xf1ffff,
        0.25,
    );
    f.globe(
        vec3(0.012, -0.009, 0.027),
        Vec3::splat(0.004),
        0x9ed9ff,
        0xffffff,
        0.16,
    );
    f
}

// One pointed corolla blade built in its hinge plane. The translucent-looking
// highlight is part of the lit surface, so it also reads under a roof.
fn petal(inner: bool) -> Form {
    let mut f = Form::default();
    let width = if inner { 0.056 } else { 0.066 };
    f.skin(
        20,
        24,
        |a, t| {
            let (s, c) = a.sin_cos();
            let w = width * (PI * t).sin().max(0.).powf(0.72) * (1. - 0.21 * t);
            let ridge = c.max(0.).powi(9);
            vec3(
                s * w,
                t * if inner { 0.217 } else { 0.232 },
                -0.033 * (PI * t).sin()
                    + 0.014 * t * t
                    + w * (c * 0.19 + ridge * 0.12 + 0.14 * s * s),
            )
        },
        |a, t| {
            let vein = a.cos().max(0.).powi(18);
            let frost = (0.5 + 0.5 * (t * 10. * PI - a.sin().abs() * 5.).cos()).powi(14);
            let dark = if inner { 0x6d93ca } else { 0x4b8bb7 };
            let bright = if inner { 0xb7deff } else { 0xd6f6fa };
            swatch(dark)
                .lerp(swatch(bright), 0.21 + 0.74 * t)
                .lerp(swatch(0xe9ffff), (0.31 * vein + 0.09 * frost).min(0.40))
        },
        0.012,
    );
    // Speckles of frost lie in the blade's ridge, not in empty space.
    for (t, r) in [(0.31f32, 0.005), (0.43, 0.004), (0.55, 0.0035)] {
        let w = width * (PI * t).sin().powf(0.72) * (1. - 0.21 * t);
        let z = -0.033 * (PI * t).sin() + 0.014 * t * t + w * 0.31;
        f.globe(
            vec3(0., t * if inner { 0.217 } else { 0.232 }, z),
            Vec3::splat(r),
            0x6799c3,
            0xc8efff,
            0.021,
        );
    }
    f
}

struct Rig {
    base: Mat4,
    stem: Mat4,
    head: Mat4,
    eyes: [Mat4; 2],
    petals: [Mat4; 6],
    pulse: f32,
    flare: f32,
}

impl Rig {
    fn new(age: f32, left: f32, pulse_age: f32, hit: f32, id: u64) -> Self {
        let phase = (id % 127) as f32 * 0.37;
        let retire = smooth(left / 0.24);
        let grow = smooth(age / 0.85) * retire;
        let root_size = (smooth(age / 0.32) * retire).max(0.005);
        let rise = (smooth((age - 0.07) / 0.78) * retire).max(0.005);
        let width = (grow.sqrt() * 0.86 + 0.14) * retire.max(0.005);
        let bloom = (smooth((age - 0.15) / 0.70) * retire).max(0.005);
        let pulse = smooth(pulse_age / 0.075) * (1. - smooth((pulse_age - 0.075) / 0.48));
        let flare = 1. - smooth(pulse_age / 0.34);
        let tremble = age * 2.7 + phase;
        let base = Mat4::from_scale(vec3(root_size, root_size, root_size));
        let attachment = Mat4::from_translation(Vec3::Y * (ROOT_HEIGHT * root_size))
            * Mat4::from_rotation_z(
                0.020 * tremble.sin() + 0.038 * hit * (age * 40. + phase).sin(),
            )
            * Mat4::from_rotation_x(0.018 * (tremble * 0.71).cos() - pulse * 0.07 + 0.036 * hit);
        let stem = attachment * Mat4::from_scale(vec3(width, rise, width));
        let head = attachment
            * Mat4::from_translation(Vec3::Y * (HEAD_HEIGHT * rise))
            * Mat4::from_rotation_x(0.038 * (tremble - 0.5).sin() - pulse * 0.05)
            * Mat4::from_scale(Vec3::splat(bloom));
        let eyes = std::array::from_fn(|i| {
            let side = if i == 0 { -1. } else { 1. };
            let x = 0.057 * side;
            let y = EYE_HEIGHT;
            let z = cheek_surface(x, y);
            let normal = vec3(
                x / 0.128f32.powi(2),
                (y - 0.004) / 0.12f32.powi(2),
                (z - 0.045) / 0.095f32.powi(2),
            )
            .normalize();
            let blink_clock = (age + phase + side * 0.009).rem_euclid(3.4);
            let blink =
                smooth((blink_clock - 2.69) / 0.12) * (1. - smooth((blink_clock - 2.81) / 0.17));
            let open = (0.83 - 0.76 * blink - 0.38 * hit - 0.13 * pulse).max(0.075);
            head * Mat4::from_translation(vec3(x, y, z) - normal * 0.004)
                * Mat4::from_quat(Quat::from_rotation_arc(Vec3::Z, normal))
                * Mat4::from_scale(vec3(1., open, 1. - 0.18 * blink))
        });
        let petals = std::array::from_fn(|i| {
            let a = i as f32 * TAU / 6. + 0.08;
            let out = vec3(a.sin(), a.cos(), 0.);
            let cup = 0.67 - 0.57 * pulse
                + 0.18 * (1. - bloom)
                + 0.025 * (tremble + i as f32 * 1.1).sin();
            head * Mat4::from_translation(out * 0.084 - Vec3::Z * 0.064)
                * Mat4::from_rotation_z(-a)
                * Mat4::from_rotation_x(cup)
        });
        Self {
            base,
            stem,
            head,
            eyes,
            petals,
            pulse,
            flare,
        }
    }
}

pub(super) struct Icebud {
    base: Mesh,
    stem: Mesh,
    head: Mesh,
    eye: Mesh,
    petals: [Mesh; 2],
}

impl Icebud {
    pub(super) fn new(g: &Device) -> Self {
        Self {
            base: roots().upload(g),
            stem: stem().upload(g),
            head: head().upload(g),
            eye: eye().upload(g),
            petals: [petal(false).upload(g), petal(true).upload(g)],
        }
    }
    pub(super) fn draw(&self, shader: &Shader, d: &Defense, light: Option<Mat4>) {
        let pose = Rig::new(d.age, d.time, d.pulse_age, d.hit, d.id);
        // Simulation yaw zero faces -Z; the sculpted flower faces local +Z.
        let root = Mat4::from_translation(d.pos) * Mat4::from_rotation_y(PI - d.yaw);
        let piece = |mesh: &Mesh, matrix: Mat4| {
            let model = root * matrix;
            if let Some(l) = light {
                shader.mat("mvp", l * model);
            } else {
                shader.mat("model", model);
            }
            mesh.draw();
        };
        let hurt = vec3(0.19, 0.045, 0.022) * d.hit.powi(2);
        let tone = |flash| {
            if light.is_none() {
                shader.v3("flash", flash);
            }
        };
        if light.is_none() {
            let strength = (d.hp / d.max_hp.max(1.)).clamp(0., 1.);
            shader.v3("tint", vec3(0.78, 0.91, 0.98).lerp(Vec3::ONE, strength));
        }
        tone(hurt);
        piece(&self.base, pose.base);
        piece(&self.stem, pose.stem);
        tone(hurt + vec3(0.069, 0.22, 0.30) * (0.6 * pose.flare + 0.4 * pose.pulse));
        for (i, hinge) in pose.petals.into_iter().enumerate() {
            piece(&self.petals[i % 2], hinge);
        }
        tone(hurt + vec3(0.038, 0.09, 0.14) * pose.flare);
        piece(&self.head, pose.head);
        tone(hurt);
        for eye in pose.eyes {
            piece(&self.eye, eye);
        }
        if light.is_none() {
            shader.v3("flash", Vec3::ZERO);
            shader.v3("tint", Vec3::ONE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frost_lily_grows_with_anchored_base_and_stays_inside_its_footprint() {
        let parts = [roots(), stem(), head(), eye(), petal(false), petal(true)];
        for part in &parts {
            assert!(part.vertices.iter().flatten().all(|x| x.is_finite()));
            assert!(part
                .indices
                .iter()
                .all(|&i| (i as usize) < part.vertices.len()));
        }
        for age in [0., 0.1, 0.35, 0.85, 2.4, 7.5] {
            for pulse in [0., 0.08, 0.26, 1.5] {
                let rig = Rig::new(age, 8. - age, pulse, 0., 3);
                assert!(rig.base.transform_point3(Vec3::ZERO).length() < 1e-6);
                assert!(
                    rig.stem
                        .transform_point3(Vec3::Y * HEAD_HEIGHT)
                        .distance(rig.head.w_axis.truncate())
                        < 1e-5
                );
                for (form, transform) in parts[..3]
                    .iter()
                    .zip([rig.base, rig.stem, rig.head])
                    .chain(rig.eyes.into_iter().map(|m| (&parts[3], m)))
                    .chain(
                        rig.petals
                            .into_iter()
                            .enumerate()
                            .map(|(i, m)| (&parts[4 + i % 2], m)),
                    )
                {
                    assert!(transform.is_finite());
                    for v in &form.vertices {
                        let point = transform.transform_point3(Vec3::from_slice(v));
                        assert!(
                            point.x.hypot(point.z) <= 0.33 && point.y <= 1.035 && point.y >= -0.01,
                            "{point:?}"
                        );
                    }
                }
            }
        }
        let closed = Rig::new(1., 7., 1.5, 0., 3).petals[0].transform_point3(Vec3::Y * 0.232);
        let open = Rig::new(1., 7., 0.08, 0., 3).petals[0].transform_point3(Vec3::Y * 0.232);
        assert!(open.y > closed.y + 0.025);
    }
}
