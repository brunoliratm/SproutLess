use super::*;
use broto_sim::Defense;

const GREEN: u32 = 0x16624c;
const SEA: u32 = 0x31bda4;
const IVORY: u32 = 0xfff6d5;

fn radial(a: f32) -> Vec3 {
    vec3(a.sin(), 0., a.cos())
}

// A leaf with a raised midrib and fine, forked secondary veins. The broad
// surface cups upwards on both edges as it bends away from its attachment.
fn leaf(f: &mut Form, a: f32, start: Vec3, arc: Vec3, tip: Vec3, width: f32, bright: u32) {
    let out = radial(a);
    let side = radial(a + PI * 0.5);
    f.skin(
        20,
        20,
        |s, t| {
            let (x, y) = s.sin_cos();
            let w = width * (PI * t).sin().max(0.).powf(0.82);
            let tangent = (arc - start).lerp(tip - arc, t).normalize();
            let down = side.cross(tangent);
            start.lerp(arc, t).lerp(arc.lerp(tip, t), t)
                + side * (w * x)
                + down * (w * (0.12 * y - 0.18 * x * x - 0.13 * y.powi(8)))
                + out * (w * 0.017 * y * (t * 7. * PI).cos())
        },
        |s, t| {
            let cross = s.sin().abs();
            let rib = (1. - cross).powi(13);
            let veins = (0.5 + 0.5 * (t * 7. * TAU - 5.3 * cross).cos()).powi(13);
            let mint = swatch(0xbeeb91);
            swatch(GREEN)
                .lerp(swatch(bright), 0.30 + 0.54 * t)
                .lerp(mint, 0.33 * rib + 0.16 * veins * (1. - cross))
        },
        0.,
    );
}

fn dew_roots() -> Form {
    let mut f = Form::default();
    f.globe(
        vec3(0., 0.105, 0.),
        vec3(0.245, 0.105, 0.245),
        0x33503e,
        0x6aab55,
        0.,
    );
    for j in 0..7 {
        let a = j as f32 * TAU / 7.;
        let out = radial(a);
        let tall = j % 2 == 0;
        leaf(
            &mut f,
            a,
            out * 0.042 + Vec3::Y * 0.065,
            out * 0.35 + Vec3::Y * if tall { 0.31 } else { 0.18 },
            out * if tall { 0.49 } else { 0.535 } + Vec3::Y * if tall { 0.12 } else { 0.025 },
            0.142,
            if tall { 0x8bce64 } else { SEA },
        );
    }
    f
}

fn bud(f: &mut Form, center: Vec3, axis: Vec3) {
    let tilt = Quat::from_rotation_arc(Vec3::Y, axis);
    f.skin(
        30,
        18,
        |a, t| {
            let w = (PI * t).sin().max(0.).powf(0.8) * (1. - 0.31 * t);
            center
                + tilt
                    * vec3(
                        a.sin() * w * 0.096 * (1. + 0.12 * (a * 7.).cos()),
                        0.23 * t,
                        a.cos() * w * 0.096 * (1. + 0.12 * (a * 7.).cos()),
                    )
        },
        |a, t| {
            let seam = (0.5 + 0.5 * (7. * a).cos()).powi(10);
            swatch(GREEN).lerp(swatch(0xe1e4a4), (0.20 + 0.63 * t + 0.13 * seam).min(1.))
        },
        0.025,
    );
}

fn dew_radius(t: f32) -> f32 {
    let belly = (-20. * (t - 0.75).powi(2)).exp();
    0.073 + 0.123 * belly + 0.065 * (1. - t).powi(5)
}
// Place facial features on the actual taper of the stem, also in profile.
fn dew_surface(x: f32, y: f32) -> f32 {
    let r = dew_radius(y / 0.89);
    (r * r - x * x).max(0.).sqrt()
}
fn dew_stem() -> Form {
    let mut f = Form::default();
    f.skin(
        28,
        22,
        |a, t| {
            let r = dew_radius(t);
            vec3(a.sin() * r, 0.89 * t, a.cos() * r)
        },
        |a, t| {
            let stripe = (a * 9. + 2. * t).cos().powi(12);
            swatch(0x117564).lerp(swatch(0xb8d78a), 0.15 + t * 0.58 + 0.17 * stripe)
        },
        0.,
    );
    // The smaller buds rise from forked, fleshy stalks below the corolla.
    for j in 0..3 {
        let a = 0.6 + j as f32 * TAU / 3.;
        let out = radial(a);
        let h = 0.10 + 0.064 * j as f32;
        let p = out * 0.31 + Vec3::Y * (h + 0.28);
        // The tube follows a local plane with its own normal along the bend.
        let side = radial(a + PI * 0.5);
        let start = out * 0.05 + Vec3::Y * h;
        let mid = out * 0.34 + Vec3::Y * (h + 0.12);
        f.skin(
            10,
            12,
            |s, t| {
                let tang = (mid - start).lerp(p - mid, t).normalize();
                start.lerp(mid, t).lerp(mid.lerp(p, t), t)
                    + (side * s.cos() + tang.cross(side) * s.sin()) * (0.039 - 0.018 * t)
            },
            |_, t| swatch(GREEN).lerp(swatch(0x75c499), t),
            0.,
        );
        bud(&mut f, p, (Vec3::Y + out * 0.42).normalize());
        leaf(
            &mut f,
            a,
            out * 0.09 + Vec3::Y * (h + 0.07),
            out * 0.34 + Vec3::Y * (h + 0.07),
            out * 0.43 + Vec3::Y * (h + 0.24),
            0.088,
            0x8cce85,
        );
    }
    for side in [-1., 1.] {
        f.skin(
            20,
            5,
            |a, t| {
                let x = side * 0.117 + 0.027 * t * a.cos();
                let y = 0.613 - 0.014 * t * a.sin();
                vec3(x, y, dew_surface(x, y) + 0.004 * (1. - t * t))
            },
            |_, t| swatch(0xc7ffad).lerp(swatch(0x50c794), t),
            0.03,
        );
    }
    f.curve(
        vec3(-0.047, 0.635, 0.190),
        vec3(0., 0.587, 0.189),
        vec3(0.047, 0.635, 0.190),
        0.009,
        0x184b47,
    );
    f
}

fn dew_eyes() -> Form {
    let mut f = Form::default();
    for side in [-1., 1.] {
        let x0 = side * 0.079;
        // Iris, pupil and glints are shallow layers on a continuous lens.
        let lens = |x: f32, y: f32| {
            let q = ((x - x0) / 0.052).powi(2) + (y / 0.063).powi(2);
            dew_surface(x, y + 0.708) + 0.002 + 0.015 * (1. - q).max(0.)
        };
        for (cx, cy, w, h, z, low, high) in [
            (x0, 0., 0.052, 0.063, 0., 0x154d43, 0x264e49),
            (x0, 0., 0.046, 0.057, 0.0014, 0x6cdbb5, 0xfaffec),
            (x0 + 0.002, -0.003, 0.034, 0.045, 0.0028, 0x147870, 0x14373e),
            (x0 + 0.003, 0., 0.023, 0.032, 0.0042, 0x142638, 0x172e35),
        ] {
            f.skin(
                24,
                8,
                |a, t| {
                    let x = cx + w * t * a.cos();
                    let y = cy - h * t * a.sin();
                    vec3(x, y, lens(x, y) + z)
                },
                |a, t| swatch(low).lerp(swatch(high), 0.5 - 0.5 * t * a.sin()),
                0.01,
            );
        }
        for (x, y, r) in [(x0 - 0.008, 0.020, 0.010), (x0 + 0.015, -0.017, 0.0045)] {
            f.globe(
                vec3(x, y, lens(x, y) + 0.005),
                Vec3::splat(r),
                IVORY,
                0xffffff,
                0.23,
            );
        }
    }
    f
}

// The petal is a shallow, closed cup. Its swept rim catches highlights on
// either side and the striations fan out from the turquoise at its root.
fn petal(f: &mut Form, a: f32, length: f32, width: f32, lift: f32, inner: bool) {
    let twist = Quat::from_rotation_y(a);
    f.skin(
        22,
        22,
        |s, t| {
            let (x, y) = s.sin_cos();
            let w = width * (PI * t).sin().max(0.).powf(0.68);
            twist
                * vec3(
                    x * w,
                    lift * t.powi(3) - 0.06 * (PI * t).sin()
                        + w * (0.35 * x * x - 0.075 * y)
                        + 0.012 * x.powi(4) * (t * 14.).sin(),
                    0.065 + t * length,
                )
        },
        |s, t| {
            let edge = s.sin().abs();
            let veined = (0.5 + 0.5 * (s.sin() * 16. - t * 4.).cos()).powi(9);
            let tint = swatch(if inner { 0x62d9ac } else { 0x1caeaa });
            tint.lerp(
                swatch(IVORY),
                (0.12 + 0.50 * t + 0.33 * edge.powi(4) + 0.05 * veined).clamp(0., 1.),
            )
            .lerp(swatch(0x299c91), 0.15 * s.cos().max(0.))
        },
        0.015,
    );
}

fn dew_collar() -> Form {
    let mut f = Form::default();
    f.globe(
        Vec3::NEG_Y * 0.027,
        vec3(0.185, 0.09, 0.185),
        GREEN,
        0x96cc74,
        0.,
    );
    for j in 0..5 {
        let a = (j as f32 + 0.5) * TAU / 5.;
        let r = radial(a);
        leaf(
            &mut f,
            a,
            Vec3::NEG_Y * 0.105,
            r * 0.17 - Vec3::Y * 0.071,
            r * 0.265 + Vec3::Y * 0.027,
            0.068,
            SEA,
        );
    }
    f
}

fn dew_cup() -> Form {
    let mut f = Form::default();
    f.globe(
        Vec3::Y * 0.025,
        vec3(0.152, 0.062, 0.152),
        0x16867b,
        0xa4e9aa,
        0.04,
    );
    for j in 0..6 {
        let a = (j as f32 + 0.27) * TAU / 6.;
        petal(&mut f, a, 0.255, 0.111, 0.19, true);
        let out = radial(a + 0.14);
        let p = out * 0.137 + Vec3::Y * 0.124;
        f.globe(p, vec3(0.017, 0.029, 0.017), 0xd4a944, 0xfff2aa, 0.08);
    }
    f
}

fn dew_drop() -> Form {
    let mut f = Form::default();
    // Flat triangular facets brighten independently as the suspended drop
    // turns. A round bottom, a narrowing shoulder and a single sharp tip.
    let rings = [
        (-0.112, 0.),
        (-0.079, 0.088),
        (0.002, 0.112),
        (0.073, 0.069),
        (0.178, 0.),
    ];
    let point = |ring: usize, j: usize| {
        let (y, r) = rings[ring];
        let a = (j as f32 + 0.5 * (ring % 2) as f32) * TAU / 10.;
        radial(a) * r + Vec3::Y * y
    };
    for row in 0..rings.len() - 1 {
        for j in 0..10 {
            let p = point(row, j);
            let q = point(row, j + 1);
            let r = point(row + 1, j);
            let s = point(row + 1, j + 1);
            for [a, b, c] in [[p, q, r], [q, s, r]] {
                let n = (b - a).cross(c - a);
                if n.length_squared() < 1e-10 {
                    continue;
                }
                let n = n.normalize();
                let glint = (n.dot(vec3(-0.71, 0.38, 0.59)).max(0.)).powi(3);
                let color = swatch(0x36cbd4).lerp(swatch(0xf1fff6), 0.12 + 0.86 * glint);
                let first = f.vertices.len() as u32;
                for p in [a, b, c] {
                    let mut v = [0.; 12];
                    for (dest, part) in v.chunks_exact_mut(3).zip([p, n, color, color * 0.17]) {
                        dest.copy_from_slice(&part.to_array());
                    }
                    f.vertices.push(v);
                }
                f.indices.extend_from_slice(&[first, first + 1, first + 2]);
            }
        }
    }
    f
}

fn dew_team() -> Form {
    let mut f = Form::default();
    for j in 0..5 {
        let p = radial(j as f32 * TAU / 5.) * 0.172 + Vec3::Y * 0.192;
        f.globe(p, vec3(0.031, 0.038, 0.031), 0x7f928d, 0xe2eee4, 0.05);
    }
    f
}

pub(super) struct AidForms {
    roots: Mesh,
    stem: Mesh,
    eyes: Mesh,
    collar: Mesh,
    petal: Mesh,
    cup: Mesh,
    drop: Mesh,
    dew_team: Mesh,
}

impl AidForms {
    pub(super) fn new(g: &Device) -> Self {
        let mut blade = Form::default();
        petal(&mut blade, 0., 0.515, 0.19, 0.22, false);
        Self {
            roots: dew_roots().upload(g),
            stem: dew_stem().upload(g),
            eyes: dew_eyes().upload(g),
            collar: dew_collar().upload(g),
            petal: blade.upload(g),
            cup: dew_cup().upload(g),
            drop: dew_drop().upload(g),
            dew_team: dew_team().upload(g),
        }
    }

    pub(super) fn draw(&self, shader: &Shader, d: &Defense, light: Option<Mat4>) {
        let part = |mesh: &Mesh, model: Mat4| {
            if let Some(matrix) = light {
                shader.mat("mvp", matrix * model);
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
        let hit = d.hit.clamp(0., 1.);
        let opening = smooth(d.age / 0.48);
        let closing = smooth(d.time / 0.48);
        let grow = (opening * closing).max(0.006);
        let root = Mat4::from_translation(d.pos + Vec3::Y * 0.29)
            * Mat4::from_rotation_y(d.yaw)
            * Mat4::from_scale(vec3(grow.sqrt(), grow, grow.sqrt()));
        let team = if d.friendly {
            vec3(0.32, 0.81, 1.)
        } else {
            vec3(1., 0.26, 0.22)
        };
        let injury = vec3(0.14, 0.05, 0.016) * hit.powi(2);
        tone(Vec3::ONE, injury);
        let pulse = 1. - smooth(d.pulse_age / 0.42);
        let breath = (d.age * 3.1).sin();
        part(&self.roots, root);
        tone(team, injury);
        part(&self.dew_team, root);
        tone(Vec3::ONE, injury);
        let stem = root
            * Mat4::from_translation(Vec3::Y * 0.14)
            * Mat4::from_rotation_z(0.035 * breath + hit * 0.090 * (d.age * 37.).sin())
            * Mat4::from_rotation_x(0.028 * (d.age * 2.7).cos())
            * Mat4::from_scale(vec3(
                1. - 0.035 * pulse,
                1. + 0.033 * pulse,
                1. - 0.035 * pulse,
            ));
        part(&self.stem, stem);
        let blink = (1. - ((d.age + 0.4).rem_euclid(3.55) - 0.15).abs() / 0.11).max(0.);
        part(
            &self.eyes,
            stem * Mat4::from_translation(Vec3::Y * 0.708)
                * Mat4::from_scale(vec3(1., (1. - 0.90 * blink - 0.49 * hit).max(0.08), 1.)),
        );
        let flower = stem * Mat4::from_translation(Vec3::Y * 0.87);
        part(&self.collar, flower);
        tone(Vec3::ONE, injury + vec3(0.018, 0.10, 0.075) * pulse);
        for j in 0..8 {
            let a = j as f32 * TAU / 8.;
            let sway = 0.065 * (d.age * 3.4 + 1.35 * j as f32).sin();
            let tilt = sway + 0.22 * pulse - 0.84 * (1. - opening * closing);
            part(
                &self.petal,
                flower
                    * Mat4::from_rotation_y(a)
                    * Mat4::from_rotation_x(tilt)
                    * Mat4::from_scale(vec3(1., 1., 0.91 + 0.09 * (j % 2) as f32)),
            );
        }
        part(
            &self.cup,
            flower
                * Mat4::from_rotation_y(0.08 * breath)
                * Mat4::from_scale(vec3(
                    1. + 0.06 * pulse,
                    1. - 0.10 * pulse,
                    1. + 0.06 * pulse,
                )),
        );
        tone(Vec3::ONE, vec3(0.025, 0.15, 0.18) * pulse);
        part(
            &self.drop,
            flower
                * Mat4::from_translation(Vec3::Y * (0.29 + 0.025 * breath + 0.042 * pulse))
                * Mat4::from_rotation_y(d.age * 1.75)
                * Mat4::from_scale(Vec3::splat(1. + 0.09 * pulse)),
        );
        tone(Vec3::ONE, Vec3::ZERO);
    }
}
