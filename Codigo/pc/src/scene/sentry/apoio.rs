//! The two support summons: a living cup of morning dew and a salvaged
//! induction coil. Each articulated solid uses the same rig in both passes.
use super::*;
use broto_sim::{Defense, DefenseKind};

const GREEN: u32 = 0x16624c;
const SEA: u32 = 0x31bda4;
const IVORY: u32 = 0xfff6d5;
const NIGHT: u32 = 0x182331;
const STEEL: u32 = 0x52677b;
const EDGE: u32 = 0xb5ced5;
const COPPER: u32 = 0xb65f37;
const BRASS: u32 = 0xffc47e;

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

// Revolved profiles are shared by all the rounded castings, ceramic
// bushings and fasteners of the induction coil.
fn lathe(
    f: &mut Form,
    center: Vec3,
    axis: Vec3,
    profile: &[(f32, f32)],
    colors: [u32; 2],
    sides: u32,
    glow: f32,
) {
    let tilt = Quat::from_rotation_arc(Vec3::Y, axis);
    let segments = profile.len() - 1;
    f.skin(
        sides,
        (segments * 2) as u32,
        |a, t| {
            let z = t * segments as f32;
            let i = (z.floor() as usize).min(segments - 1);
            let (y, r) = profile[i];
            let (next_y, next_r) = profile[i + 1];
            let k = z - i as f32;
            center + tilt * (radial(a) * (r + k * (next_r - r)) + Vec3::Y * (y + k * (next_y - y)))
        },
        |a, t| swatch(colors[0]).lerp(swatch(colors[1]), 0.20 + 0.46 * t + 0.22 * a.sin().powi(2)),
        glow,
    );
}

fn bearing(f: &mut Form, center: Vec3, axis: Vec3, r: f32, h: f32, colors: [u32; 2], sides: u32) {
    let b = (r * 0.14).min(h * 0.25);
    lathe(
        f,
        center,
        axis,
        &[
            (0., 0.001),
            (0., r - b),
            (b, r),
            (h - b, r),
            (h, r - b),
            (h, 0.001),
        ],
        colors,
        sides,
        0.,
    );
}

// Copper wire and the fork's curved steel bars follow an arbitrary 3-D
// path, including the visible kinked paths of an electrical discharge.
fn wire(
    f: &mut Form,
    path: impl Fn(f32) -> Vec3,
    reference: Vec3,
    radius: f32,
    rows: u32,
    colors: [u32; 2],
    glow: f32,
) {
    f.skin(
        10,
        rows,
        |a, t| {
            let tangent =
                (path((t + 0.001).min(1.)) - path((t - 0.001).max(0.))).normalize_or_zero();
            let side = tangent.cross(reference).normalize_or_zero();
            let normal = tangent.cross(side);
            path(t) + radius * (side * a.cos() + normal * a.sin())
        },
        |a, t| swatch(colors[0]).lerp(swatch(colors[1]), 0.26 + 0.22 * a.cos() + 0.42 * t),
        glow,
    );
}

// Four broad shoes on a fluted, cast iron base keep the equipment planted.
fn coil_base() -> Form {
    let mut f = Form::default();
    lathe(
        &mut f,
        Vec3::ZERO,
        Vec3::Y,
        &[
            (0., 0.001),
            (0., 0.36),
            (0.045, 0.422),
            (0.105, 0.422),
            (0.155, 0.37),
            (0.205, 0.32),
            (0.24, 0.26),
            (0.24, 0.001),
        ],
        [NIGHT, STEEL],
        32,
        0.,
    );
    bearing(
        &mut f,
        Vec3::Y * 0.108,
        Vec3::Y,
        0.393,
        0.045,
        [COPPER, BRASS],
        32,
    );
    bearing(
        &mut f,
        Vec3::Y * 0.228,
        Vec3::Y,
        0.265,
        0.065,
        [STEEL, EDGE],
        28,
    );
    for j in 0..4 {
        let a = (j as f32 + 0.5) * TAU / 4.;
        let out = radial(a);
        let twist = Quat::from_rotation_y(a);
        f.skin(
            16,
            12,
            |s, t| {
                let w = (t * PI).sin().max(0.).powf(0.55);
                twist
                    * vec3(
                        s.sin() * (0.08 + 0.035 * t) * w,
                        0.036 + 0.048 * (1. - t) - 0.036 * s.cos() * w,
                        0.25 + 0.285 * t,
                    )
            },
            |_, t| swatch(STEEL).lerp(swatch(EDGE), 0.56 * t),
            0.,
        );
        bearing(
            &mut f,
            out * 0.423 + Vec3::Y * 0.064,
            Vec3::Y,
            0.043,
            0.024,
            [COPPER, BRASS],
            6,
        );
        bearing(
            &mut f,
            out * 0.294 + Vec3::Y * 0.199,
            Vec3::Y,
            0.028,
            0.018,
            [STEEL, EDGE],
            6,
        );
    }
    f
}

fn coil_mast() -> Form {
    let mut f = Form::default();
    bearing(
        &mut f,
        Vec3::ZERO,
        Vec3::Y,
        0.227,
        0.075,
        [NIGHT, STEEL],
        28,
    );
    bearing(
        &mut f,
        Vec3::Y * 0.06,
        Vec3::Y,
        0.158,
        0.53,
        [0x48464c, 0xc7c8ba],
        24,
    );
    for y in [0.075, 0.20, 0.325, 0.45, 0.565] {
        lathe(
            &mut f,
            Vec3::Y * y,
            Vec3::Y,
            &[(0., 0.158), (0.006, 0.187), (0.017, 0.187), (0.03, 0.158)],
            [0x7e807a, 0xdbe3d7],
            24,
            0.,
        );
    }
    bearing(
        &mut f,
        Vec3::Y * 0.59,
        Vec3::Y,
        0.237,
        0.077,
        [STEEL, EDGE],
        28,
    );
    f
}

fn coil_rotor() -> Form {
    let mut f = Form::default();
    // Continuous five-turn copper winding, shaped around the ceramic core.
    wire(
        &mut f,
        |t| radial(t * TAU * 5.25) * 0.225 + Vec3::Y * (0.11 + 0.45 * t),
        Vec3::Y,
        0.029,
        110,
        [COPPER, BRASS],
        0.,
    );
    for y in [0.068, 0.571] {
        lathe(
            &mut f,
            Vec3::Y * y,
            Vec3::Y,
            &[
                (0., 0.167),
                (0., 0.232),
                (0.009, 0.247),
                (0.03, 0.247),
                (0.039, 0.232),
                (0.039, 0.167),
            ],
            [COPPER, BRASS],
            28,
            0.,
        );
        for j in 0..3 {
            let p = radial(TAU * j as f32 / 3.) * 0.216;
            bearing(
                &mut f,
                p + Vec3::Y * (y + 0.039),
                Vec3::Y,
                0.018,
                0.018,
                [STEEL, EDGE],
                6,
            );
        }
    }
    f
}

fn coil_head() -> Form {
    let mut f = Form::default();
    lathe(
        &mut f,
        Vec3::ZERO,
        Vec3::Y,
        &[
            (0., 0.001),
            (0., 0.24),
            (0.04, 0.33),
            (0.135, 0.33),
            (0.18, 0.26),
            (0.185, 0.001),
        ],
        [NIGHT, STEEL],
        32,
        0.,
    );
    bearing(
        &mut f,
        Vec3::Y * 0.135,
        Vec3::Y,
        0.328,
        0.029,
        [COPPER, BRASS],
        28,
    );
    for d in [-1., 1.] {
        let eye = vec3(0.103 * d, 0.081, 0.287);
        let r = if d < 0. { 0.074 } else { 0.060 };
        bearing(&mut f, eye, Vec3::Z, r, 0.059, [COPPER, BRASS], 20);
        f.globe(
            eye + Vec3::Z * 0.059,
            vec3(r * 0.83, r * 0.83, 0.017),
            NIGHT,
            0x3f4566,
            0.,
        );
        bearing(
            &mut f,
            vec3(d * 0.26, 0.169, 0.),
            Vec3::Y,
            0.112,
            0.043,
            [COPPER, BRASS],
            24,
        );
        // Insulator skirts beneath the upward curved terminal.
        for y in [0.211, 0.269, 0.327] {
            lathe(
                &mut f,
                vec3(d * 0.29, y, 0.),
                Vec3::Y,
                &[(0., 0.046), (0.007, 0.103), (0.021, 0.099), (0.047, 0.051)],
                [0x747e83, 0xf2dfc6],
                24,
                0.,
            );
        }
        bearing(
            &mut f,
            vec3(d * 0.29, 0.189, 0.),
            Vec3::Y,
            0.049,
            0.21,
            [NIGHT, STEEL],
            18,
        );
        wire(
            &mut f,
            |t| {
                vec3(
                    d * (0.29 + 0.056 * (PI * t).sin() - 0.075 * t * t),
                    0.369 + 0.13 * t,
                    0.,
                )
            },
            Vec3::Z,
            0.038,
            20,
            [COPPER, BRASS],
            0.,
        );
        f.globe(
            vec3(d * 0.215, 0.474, 0.),
            Vec3::splat(0.048),
            STEEL,
            EDGE,
            0.,
        );
        // Rear feed-through and the visible braided lead for each arm.
        wire(
            &mut f,
            |t| {
                vec3(
                    d * (0.17 + 0.14 * (PI * t).sin() + 0.12 * t),
                    0.023 + 0.20 * t,
                    -0.26 + 0.21 * t * t,
                )
            },
            Vec3::Z,
            0.018,
            16,
            [0x744133, COPPER],
            0.,
        );
    }
    for j in -2..=2 {
        let x = j as f32 * 0.041;
        f.globe(
            vec3(x, 0.035, -0.316 + 0.05 * x.abs()),
            vec3(0.009, 0.035, 0.018),
            NIGHT,
            STEEL,
            0.,
        );
    }
    f
}

fn coil_lamps() -> Form {
    let mut f = Form::default();
    for d in [-1., 1.] {
        let eye = vec3(0.103 * d, 0.081, 0.359);
        let r = if d < 0. { 0.045 } else { 0.034 };
        f.globe(eye, vec3(r, r, 0.018), 0x7656b3, 0xe1b7ff, 0.38);
        f.globe(
            eye + vec3(-r * 0.18, r * 0.22, 0.016),
            Vec3::splat(r * 0.30),
            0xd6c1ff,
            0xfff9ff,
            0.46,
        );
        f.globe(
            vec3(d * 0.215, 0.510, 0.),
            Vec3::splat(0.044),
            0x9e7bda,
            0xf8d9ff,
            0.58,
        );
    }
    f
}

fn coil_team() -> Form {
    let mut f = Form::default();
    for j in 0..4 {
        let out = radial(j as f32 * TAU / 4.);
        f.globe(
            out * 0.308 + Vec3::Y * 0.17,
            vec3(0.028, 0.025, 0.028),
            0xbacac7,
            0xffffff,
            0.04,
        );
    }
    f
}

// A few pre-tessellated paths let the discharge jump between shapes with
// no dynamic mesh allocation. Each bolt starts and ends at the terminals.
fn arc_variant(seed: usize) -> Form {
    let mut f = Form::default();
    for branch in 0..2 {
        let points: [Vec3; 8] = std::array::from_fn(|i| {
            let t = i as f32 / 7.;
            let s = (t * PI).sin().max(0.);
            let phase = i as f32 * 3.71 + seed as f32 * 5.3 + branch as f32 * 2.57;
            vec3(
                -0.215 + 0.43 * t,
                s * 0.062 * phase.sin(),
                s * 0.062 * (phase * 1.33).cos(),
            )
        });
        wire(
            &mut f,
            |t| {
                let t = t * 7.;
                let i = (t.floor() as usize).min(6);
                points[i].lerp(points[i + 1], t - i as f32)
            },
            Vec3::Y,
            if branch == 0 { 0.012 } else { 0.006 },
            28,
            if branch == 0 {
                [0xb383ff, 0xf6eaff]
            } else {
                [0x7856ca, 0xd9adff]
            },
            0.92,
        );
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
    base: Mesh,
    mast: Mesh,
    rotor: Mesh,
    head: Mesh,
    lamps: Mesh,
    coil_team: Mesh,
    arcs: [Mesh; 5],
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
            base: coil_base().upload(g),
            mast: coil_mast().upload(g),
            rotor: coil_rotor().upload(g),
            head: coil_head().upload(g),
            lamps: coil_lamps().upload(g),
            coil_team: coil_team().upload(g),
            arcs: std::array::from_fn(|i| arc_variant(i).upload(g)),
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
        let root = Mat4::from_translation(d.pos + Vec3::Y * if d.potted { 0.29 } else { 0. })
            * Mat4::from_rotation_y(d.yaw)
            * Mat4::from_scale(vec3(grow.sqrt(), grow, grow.sqrt()));
        let team = if d.friendly {
            vec3(0.32, 0.81, 1.)
        } else {
            vec3(1., 0.26, 0.22)
        };
        let injury = vec3(0.14, 0.05, 0.016) * hit.powi(2);
        tone(Vec3::ONE, injury);
        match d.kind {
            DefenseKind::Dew => {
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
                        * Mat4::from_scale(vec3(
                            1.,
                            (1. - 0.90 * blink - 0.49 * hit).max(0.08),
                            1.,
                        )),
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
            }
            DefenseKind::Coil => {
                let pulse = 1. - smooth(d.pulse_age / 0.27);
                let charge =
                    smooth(d.pulse_age / 1.17) * (1. - smooth((d.pulse_age - 1.16) / 0.19));
                part(&self.base, root);
                let mast = root * Mat4::from_translation(Vec3::Y * 0.282);
                part(&self.mast, mast);
                part(
                    &self.rotor,
                    mast * Mat4::from_rotation_y(d.age * 2.8 + 0.75 * charge),
                );
                let head = mast
                    * Mat4::from_translation(Vec3::Y * 0.65)
                    * Mat4::from_rotation_y(0.12 * (d.age * 1.9).sin())
                    * Mat4::from_rotation_z(
                        0.018 * (d.age * 9.).sin()
                            + 0.065 * pulse
                            + 0.10 * hit * (d.age * 48.).cos(),
                    );
                part(&self.head, head);
                tone(team, injury);
                part(&self.coil_team, head);
                tone(
                    Vec3::ONE,
                    injury + vec3(0.14, 0.06, 0.25) * (pulse + 0.22 * charge),
                );
                part(&self.lamps, head);
                // Electricity is confined to the physical spark gap. The
                // body and terminals above always cast their actual shadows.
                let flicker = ((d.age * 29.) as usize) % self.arcs.len();
                if light.is_none()
                    && (pulse > 0.02 || charge > 0.83 || d.age.rem_euclid(0.21) < 0.055)
                {
                    tone(Vec3::ONE, vec3(0.12, 0.04, 0.25) * pulse);
                    part(
                        &self.arcs[flicker],
                        head * Mat4::from_translation(Vec3::Y * 0.499)
                            * Mat4::from_rotation_x(d.age * 6.)
                            * Mat4::from_scale(vec3(1., 0.46 + pulse * 0.70, 0.46 + pulse * 0.70)),
                    );
                }
            }
            _ => {}
        }
        tone(Vec3::ONE, Vec3::ZERO);
    }
}
