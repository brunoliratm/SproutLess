//! A small riveted scrap robot with a telescopic mast, three planted feet and
//! two independent launchers. Its moving parts are shared by both render passes.
use super::*;

const DARK: u32 = 0x263749;
const STEEL: u32 = 0x47647e;
const SKY: u32 = 0x8babbc;
const EDGE: u32 = 0xb5cbcc;
const BRASS: u32 = 0xf2b64d;
const COPPER: u32 = 0xc46f38;
const AMBER: u32 = 0xf3a136;
const NIGHT: u32 = 0x101e2a;
const AQUA: u32 = 0x52f2d5;

// A bevel with true flat faces and smoothly joined edge normals. Painting
// the shallower bevels a little lighter makes the plates read at a distance.
fn plate(f: &mut Form, c: Vec3, half: Vec3, radius: f32, low: u32, high: u32) {
    let r = radius.min(half.min_element() * 0.94);
    let inner = half - Vec3::splat(r);
    let (low, high) = (swatch(low), swatch(high));
    let grid = |h: f32| [-h, -h + r * 0.35, -h + r, 0., h - r, h - r * 0.35, h];
    for (n, u, v) in [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::NEG_Y, Vec3::Z, Vec3::NEG_X),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::X, Vec3::NEG_Y),
    ] {
        let first = f.vertices.len() as u32;
        let normal_distance = n.abs().dot(half);
        let us = grid(u.abs().dot(half));
        let vs = grid(v.abs().dot(half));
        for (j, y) in vs.into_iter().enumerate() {
            for (i, x) in us.into_iter().enumerate() {
                let p = n * normal_distance + u * x + v * y;
                let corner = p.clamp(-inner, inner);
                let normal = (p - corner).normalize();
                let p = corner + normal * r;
                let tint = low.lerp(high, (0.5 + 0.48 * p.y / half.y).clamp(0., 1.));
                let tint = tint * (1. + (1. - normal.dot(n).abs()) * 0.18);
                let mut vertex = [0.; 12];
                for (dest, part) in
                    vertex
                        .chunks_exact_mut(3)
                        .zip([p + c, normal, tint, Vec3::ZERO])
                {
                    dest.copy_from_slice(&part.to_array());
                }
                f.vertices.push(vertex);
                if i < 6 && j < 6 {
                    let k = first + (j * 7 + i) as u32;
                    f.indices
                        .extend_from_slice(&[k, k + 1, k + 7, k + 1, k + 8, k + 7]);
                }
            }
        }
    }
}

// Axisymmetric steel components can be rings as well as solid cylinders.
// Profiles follow the exterior from bottom to top, then the interior down.
fn spool(
    f: &mut Form,
    center: Vec3,
    axis: Vec3,
    profile: &[(f32, f32)],
    low: u32,
    high: u32,
    light: f32,
    sides: u32,
) {
    let rotate = Quat::from_rotation_arc(Vec3::Y, axis);
    let color = swatch(low);
    let highlight = swatch(high);
    let segments = profile.len() - 1;
    f.skin(
        sides,
        (segments * 3) as u32,
        |a, t| {
            let along = t * segments as f32;
            let i = (along.floor() as usize).min(segments - 1);
            let k = along - i as f32;
            let (y0, r0) = profile[i];
            let (y1, r1) = profile[i + 1];
            let y = y0 + (y1 - y0) * k;
            let r = r0 + (r1 - r0) * k;
            center + rotate * vec3(a.sin() * r, y, a.cos() * r)
        },
        |a, t| color.lerp(highlight, 0.18 + 0.45 * t + 0.28 * a.sin().powi(2)),
        light,
    );
}

fn cylinder(f: &mut Form, c: Vec3, axis: Vec3, radius: f32, length: f32, low: u32, high: u32) {
    let bevel = (radius * 0.14).min(length * 0.24);
    spool(
        f,
        c,
        axis,
        &[
            (0., 0.001),
            (0., radius - bevel),
            (bevel, radius),
            (length - bevel, radius),
            (length, radius - bevel),
            (length, 0.001),
        ],
        low,
        high,
        0.,
        24,
    );
}

fn ring(
    f: &mut Form,
    center: Vec3,
    axis: Vec3,
    radius: f32,
    wire: f32,
    low: u32,
    high: u32,
    glow: f32,
) {
    let rotate = Quat::from_rotation_arc(Vec3::Y, axis);
    let (lo, hi) = (swatch(low), swatch(high));
    f.skin(
        28,
        10,
        |a, t| {
            let (y, dr) = (t * TAU).sin_cos();
            let r = radius + wire * dr;
            center + rotate * vec3(a.sin() * r, y * wire, a.cos() * r)
        },
        |a, t| {
            lo.lerp(
                hi,
                (0.42 + 0.26 * a.sin() + 0.2 * (t * TAU).sin()).clamp(0., 1.),
            )
        },
        glow,
    );
}

fn rivet(f: &mut Form, p: Vec3, axis: Vec3, radius: f32, color: u32) {
    spool(
        f,
        p,
        axis,
        &[
            (0., radius * 0.94),
            (0.006, radius),
            (0.015, radius * 0.82),
            (0.015, 0.001),
        ],
        color,
        EDGE,
        0.,
        6,
    );
}

fn spring(
    f: &mut Form,
    center: Vec3,
    height: f32,
    radius: f32,
    wire: f32,
    turns: f32,
    low: u32,
    high: u32,
) {
    let (lo, hi) = (swatch(low), swatch(high));
    f.skin(
        10,
        (turns * 20.) as u32,
        |a, t| {
            let (s, c) = (TAU * turns * t).sin_cos();
            let radial = vec3(s, 0., c);
            let tangent =
                vec3(c * radius * TAU * turns, height, -s * radius * TAU * turns).normalize();
            let side = tangent.cross(radial);
            center
                + radial * radius
                + Vec3::Y * (height * t)
                + (radial * a.cos() + side * a.sin()) * wire
        },
        |_, t| lo.lerp(hi, 0.35 + t * 0.55),
        0.,
    );
}

fn base() -> Form {
    let mut f = Form::default();
    cylinder(&mut f, Vec3::Y * 0.034, Vec3::Y, 0.258, 0.13, NIGHT, STEEL);
    cylinder(&mut f, Vec3::Y * 0.13, Vec3::Y, 0.231, 0.13, DARK, SKY);
    ring(
        &mut f,
        Vec3::Y * 0.127,
        Vec3::Y,
        0.228,
        0.018,
        COPPER,
        BRASS,
        0.,
    );
    cylinder(&mut f, Vec3::Y * 0.24, Vec3::Y, 0.143, 0.074, STEEL, EDGE);
    for i in 0..3 {
        let a = i as f32 * TAU / 3.;
        let outward = vec3(a.sin(), 0., a.cos());
        let side = Vec3::Y.cross(outward);
        let p = outward * 0.181 + Vec3::Y * 0.19;
        cylinder(&mut f, p - side * 0.111, side, 0.067, 0.222, DARK, SKY);
        rivet(&mut f, p + side * 0.113, side, 0.043, BRASS);
        rivet(&mut f, p - side * 0.113, -side, 0.043, BRASS);
        let cap = Vec3::Y * 0.257 + outward * 0.185;
        rivet(&mut f, cap, Vec3::Y, 0.026, STEEL);
    }
    f
}

fn leg() -> Form {
    let mut f = Form::default();
    plate(
        &mut f,
        vec3(0., 0., 0.164),
        vec3(0.08, 0.055, 0.17),
        0.025,
        DARK,
        SKY,
    );
    plate(
        &mut f,
        vec3(0., 0.034, 0.165),
        vec3(0.05, 0.039, 0.10),
        0.019,
        COPPER,
        BRASS,
    );
    plate(
        &mut f,
        vec3(0., 0.008, 0.326),
        vec3(0.05, 0.042, 0.094),
        0.018,
        STEEL,
        EDGE,
    );
    for d in [-1., 1.] {
        cylinder(
            &mut f,
            vec3(d * 0.079, -0.016, 0.075),
            Vec3::Z,
            0.018,
            0.267,
            STEEL,
            EDGE,
        );
        cylinder(
            &mut f,
            vec3(d * 0.08, -0.016, 0.082),
            Vec3::Z,
            0.03,
            0.117,
            NIGHT,
            STEEL,
        );
        rivet(
            &mut f,
            vec3(d * 0.076, 0.016, 0.216),
            Vec3::X * d,
            0.021,
            BRASS,
        );
    }
    cylinder(
        &mut f,
        vec3(-0.072, 0., 0.407),
        Vec3::X,
        0.047,
        0.144,
        DARK,
        SKY,
    );
    for d in [-1., 1.] {
        rivet(
            &mut f,
            vec3(d * 0.075, 0., 0.407),
            Vec3::X * d,
            0.031,
            BRASS,
        );
    }
    f
}

fn shoe() -> Form {
    let mut f = Form::default();
    plate(
        &mut f,
        vec3(0., -0.023, 0.025),
        vec3(0.107, 0.032, 0.11),
        0.024,
        NIGHT,
        DARK,
    );
    plate(
        &mut f,
        vec3(0., 0.013, 0.022),
        vec3(0.105, 0.032, 0.103),
        0.025,
        DARK,
        SKY,
    );
    plate(
        &mut f,
        vec3(0., 0.031, 0.075),
        vec3(0.079, 0.019, 0.044),
        0.014,
        COPPER,
        BRASS,
    );
    for d in [-1., 1.] {
        rivet(
            &mut f,
            vec3(d * 0.072, 0.046, -0.023),
            Vec3::Y,
            0.017,
            BRASS,
        );
        plate(
            &mut f,
            vec3(d * 0.071, -0.045, 0.025),
            vec3(0.02, 0.014, 0.073),
            0.007,
            NIGHT,
            STEEL,
        );
    }
    f
}

// The mast's coordinates are normalized in height. The body telescopes by
// scaling this mesh, including the coiled copper spring, up from the hub.
fn mast() -> Form {
    let mut f = Form::default();
    cylinder(&mut f, Vec3::ZERO, Vec3::Y, 0.115, 0.29, DARK, SKY);
    cylinder(&mut f, Vec3::Y * 0.22, Vec3::Y, 0.079, 0.55, STEEL, EDGE);
    spring(
        &mut f,
        Vec3::Y * 0.27,
        0.50,
        0.095,
        0.017,
        4.,
        COPPER,
        BRASS,
    );
    for y in [0.25, 0.77] {
        ring(
            &mut f,
            Vec3::Y * y,
            Vec3::Y,
            0.105,
            0.019,
            COPPER,
            BRASS,
            0.,
        );
    }
    cylinder(&mut f, Vec3::Y * 0.71, Vec3::Y, 0.13, 0.29, DARK, SKY);
    ring(
        &mut f,
        Vec3::Y * 0.92,
        Vec3::Y,
        0.127,
        0.014,
        0x268f8c,
        AQUA,
        0.22,
    );
    f
}

fn head() -> Form {
    let mut f = Form::default();
    // The rear shell, helmet lip and lower jaw have different joins and
    // silhouettes, with a bolted mask across the front of the robot.
    plate(
        &mut f,
        vec3(0., 0.019, -0.026),
        vec3(0.273, 0.229, 0.225),
        0.096,
        DARK,
        SKY,
    );
    plate(
        &mut f,
        vec3(0., 0.199, -0.041),
        vec3(0.275, 0.079, 0.231),
        0.041,
        STEEL,
        SKY,
    );
    plate(
        &mut f,
        vec3(0., 0.218, 0.128),
        vec3(0.239, 0.039, 0.122),
        0.026,
        COPPER,
        BRASS,
    );
    plate(
        &mut f,
        vec3(0., -0.143, 0.027),
        vec3(0.224, 0.105, 0.183),
        0.045,
        DARK,
        STEEL,
    );
    plate(
        &mut f,
        vec3(0., 0.017, 0.184),
        vec3(0.229, 0.153, 0.052),
        0.041,
        NIGHT,
        STEEL,
    );
    plate(
        &mut f,
        vec3(0., -0.121, 0.203),
        vec3(0.136, 0.047, 0.047),
        0.023,
        COPPER,
        BRASS,
    );
    plate(
        &mut f,
        vec3(0., -0.121, 0.237),
        vec3(0.104, 0.028, 0.017),
        0.012,
        NIGHT,
        DARK,
    );
    // A tooth-like grille forms an expressive little mechanical grin.
    for i in -2i32..=2 {
        let x = i as f32 * 0.036;
        plate(
            &mut f,
            vec3(x, -0.118 - 0.004 * i.abs() as f32, 0.253),
            vec3(0.009, 0.019, 0.007),
            0.004,
            STEEL,
            EDGE,
        );
    }
    for (d, r) in [(-1., 0.108), (1., 0.083)] {
        let eye = vec3(d * 0.116, 0.067 + 0.009 * d, 0.219);
        cylinder(
            &mut f,
            eye - Vec3::Z * 0.011,
            Vec3::Z,
            r + 0.012,
            0.056,
            DARK,
            STEEL,
        );
        f.globe(
            eye + Vec3::Z * 0.044,
            vec3(r * 0.86, r * 0.86, 0.027),
            NIGHT,
            0x244b5a,
            0.,
        );
        ring(
            &mut f,
            eye + Vec3::Z * 0.043,
            Vec3::Z,
            r,
            0.014,
            COPPER,
            BRASS,
            0.,
        );
        // Raised brows follow the eyes at different heights and angles.
        f.curve(
            eye + vec3(-r * 0.96, r * 0.89, 0.029),
            eye + vec3(0.0, r * 1.16, 0.042),
            eye + vec3(r * 0.91, r * 0.83 + d * 0.016, 0.028),
            0.018,
            SKY,
        );
        rivet(&mut f, vec3(d * 0.202, -0.101, 0.213), Vec3::Z, 0.02, BRASS);
        // Chassis cheeks and exposed trunnions support the launchers.
        plate(
            &mut f,
            vec3(d * 0.244, -0.066, -0.025),
            vec3(0.075, 0.108, 0.161),
            0.039,
            DARK,
            SKY,
        );
        cylinder(
            &mut f,
            vec3(d * 0.271, -0.085, -0.053),
            Vec3::X * d,
            0.087,
            0.068,
            COPPER,
            BRASS,
        );
        plate(
            &mut f,
            vec3(d * 0.244, 0.119, -0.097),
            vec3(0.041, 0.046, 0.085),
            0.016,
            COPPER,
            AMBER,
        );
        for z in [-0.158, 0.011] {
            rivet(&mut f, vec3(d * 0.28, 0.118, z), Vec3::X * d, 0.014, STEEL);
        }
        f.curve(
            vec3(d * 0.195, 0.163, -0.228),
            vec3(d * 0.336, 0.077, -0.244),
            vec3(d * 0.335, -0.095, -0.215),
            0.024,
            COPPER,
        );
    }
    // Rear recharge housing and a pair of vent patches make the back read
    // as a complete machine even while the robot faces away from the player.
    plate(
        &mut f,
        vec3(0., 0.028, -0.248),
        vec3(0.179, 0.145, 0.059),
        0.037,
        NIGHT,
        SKY,
    );
    ring(
        &mut f,
        vec3(0., 0.029, -0.299),
        Vec3::NEG_Z,
        0.092,
        0.016,
        COPPER,
        BRASS,
        0.,
    );
    for d in [-1., 1.] {
        plate(
            &mut f,
            vec3(d * 0.166, 0.025, -0.255),
            vec3(0.048, 0.103, 0.044),
            0.019,
            COPPER,
            BRASS,
        );
        for y in [-0.04, 0.0, 0.04] {
            plate(
                &mut f,
                vec3(d * 0.166, y, -0.298),
                vec3(0.027, 0.008, 0.007),
                0.005,
                NIGHT,
                DARK,
            );
        }
        for y in [-0.085, 0.15] {
            rivet(&mut f, vec3(d * 0.117, y, -0.285), Vec3::NEG_Z, 0.017, EDGE);
        }
    }
    f
}

fn eyes() -> Form {
    let mut f = Form::default();
    for (d, r) in [(-1., 0.086), (1., 0.065)] {
        let eye = vec3(d * 0.116, 0.067 + 0.009 * d, 0.263);
        f.globe(eye, vec3(r, r, 0.035), 0x146f86, AQUA, 0.26);
        f.globe(
            eye + vec3(0.013, -0.005, 0.026),
            vec3(r * 0.51, r * 0.55, 0.017),
            0x14566c,
            0x15364a,
            0.035,
        );
        ring(
            &mut f,
            eye + Vec3::Z * 0.029,
            Vec3::Z,
            r * 0.74,
            0.0055,
            0x04aeaa,
            0x92ffde,
            0.65,
        );
        f.globe(
            eye + vec3(-r * 0.31, r * 0.34, 0.037),
            Vec3::splat(r * 0.22),
            0x98ffed,
            0xecfff1,
            0.55,
        );
        f.globe(
            eye + vec3(r * 0.29, -r * 0.34, 0.037),
            Vec3::splat(r * 0.105),
            0x3ce8cf,
            0xd7fff1,
            0.55,
        );
    }
    f
}

fn cannon() -> Form {
    let mut f = Form::default();
    plate(
        &mut f,
        vec3(0., 0., -0.057),
        vec3(0.114, 0.098, 0.172),
        0.036,
        DARK,
        SKY,
    );
    plate(
        &mut f,
        vec3(0., 0.076, -0.068),
        vec3(0.083, 0.044, 0.143),
        0.023,
        COPPER,
        BRASS,
    );
    cylinder(&mut f, Vec3::Z * -0.234, Vec3::Z, 0.074, 0.085, NIGHT, SKY);
    cylinder(&mut f, Vec3::Z * 0.074, Vec3::Z, 0.069, 0.298, NIGHT, EDGE);
    cylinder(&mut f, Vec3::Z * 0.117, Vec3::Z, 0.088, 0.068, STEEL, SKY);
    ring(
        &mut f,
        Vec3::Z * 0.19,
        Vec3::Z,
        0.073,
        0.014,
        COPPER,
        BRASS,
        0.,
    );
    for d in [-1., 1.] {
        plate(
            &mut f,
            vec3(d * 0.108, 0.001, 0.006),
            vec3(0.025, 0.038, 0.074),
            0.012,
            DARK,
            SKY,
        );
        rivet(
            &mut f,
            vec3(d * 0.133, 0.001, -0.04),
            Vec3::X * d,
            0.016,
            BRASS,
        );
        cylinder(
            &mut f,
            vec3(d * 0.066, -0.069, 0.035),
            Vec3::Z,
            0.022,
            0.195,
            DARK,
            SKY,
        );
        cylinder(
            &mut f,
            vec3(d * 0.066, -0.069, 0.041),
            Vec3::Z,
            0.032,
            0.10,
            COPPER,
            BRASS,
        );
    }
    // Dark interior and beveled brass rim. The front of the lip is exactly
    // +0.43 on the local Z axis, the simulation's beam and sound origin.
    spool(
        &mut f,
        Vec3::ZERO,
        Vec3::Z,
        &[
            (0.294, 0.071),
            (0.315, 0.102),
            (0.406, 0.102),
            (0.43, 0.087),
            (0.43, 0.056),
            (0.366, 0.052),
            (0.366, 0.001),
        ],
        COPPER,
        BRASS,
        0.,
        32,
    );
    f.globe(
        vec3(0., 0., 0.369),
        vec3(0.049, 0.049, 0.006),
        NIGHT,
        0x193845,
        0.,
    );
    ring(
        &mut f,
        vec3(0., 0., 0.418),
        Vec3::Z,
        0.064,
        0.006,
        0x178c86,
        AQUA,
        0.32,
    );
    f
}

fn antenna() -> Form {
    let mut f = Form::default();
    cylinder(&mut f, Vec3::ZERO, Vec3::Y, 0.049, 0.043, DARK, BRASS);
    cylinder(&mut f, Vec3::Y * 0.031, Vec3::Y, 0.012, 0.142, STEEL, EDGE);
    spring(
        &mut f,
        Vec3::Y * 0.043,
        0.107,
        0.025,
        0.007,
        3.,
        COPPER,
        BRASS,
    );
    f.globe(
        Vec3::Y * 0.179,
        vec3(0.029, 0.032, 0.029),
        0x239b8c,
        AQUA,
        0.52,
    );
    f
}

fn rotor() -> Form {
    let mut f = Form::default();
    cylinder(&mut f, Vec3::ZERO, Vec3::NEG_Z, 0.082, 0.032, DARK, SKY);
    for j in 0..3 {
        let a = j as f32 * TAU / 3.;
        let p = vec3(a.sin() * 0.045, a.cos() * 0.045, -0.032);
        f.globe(p, vec3(0.019, 0.019, 0.008), 0x159c99, AQUA, 0.42);
    }
    f.globe(Vec3::NEG_Z * 0.031, Vec3::splat(0.023), COPPER, BRASS, 0.);
    f
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

pub(super) struct Scrap {
    base: Mesh,
    leg: Mesh,
    shoe: Mesh,
    mast: Mesh,
    head: Mesh,
    eyes: Mesh,
    cannon: Mesh,
    antenna: Mesh,
    rotor: Mesh,
}

impl Scrap {
    pub(super) fn new(g: &Device) -> Self {
        Self {
            base: base().upload(g),
            leg: leg().upload(g),
            shoe: shoe().upload(g),
            mast: mast().upload(g),
            head: head().upload(g),
            eyes: eyes().upload(g),
            cannon: cannon().upload(g),
            antenna: antenna().upload(g),
            rotor: rotor().upload(g),
        }
    }

    pub(super) fn draw(&self, shader: &Shader, t: &Turret, light: Option<Mat4>) {
        let place = |mesh: &Mesh, pose: Mat4| {
            if let Some(matrix) = light {
                shader.mat("mvp", matrix * pose);
            } else {
                shader.mat("model", pose);
            }
            mesh.draw();
        };
        let tr = Mat4::from_translation;
        let root = tr(t.pos);
        let open = smooth(t.age / 0.5) * smooth(t.time / 0.30);
        let feet = smooth(t.age / 0.32) * smooth(t.time / 0.22);
        let swing = -1.16 + 1.39 * feet;
        let recoil = (PI * (t.shot_age / 0.18).clamp(0., 1.)).sin().max(0.);
        place(&self.base, root);
        for j in 0..3 {
            let hinge =
                root * Mat4::from_rotation_y(j as f32 * TAU / 3.) * tr(vec3(0., 0.19, 0.181));
            let limb = hinge * Mat4::from_rotation_x(swing);
            place(&self.leg, limb);
            place(
                &self.shoe,
                limb * tr(vec3(0., -0.028, 0.407)) * Mat4::from_rotation_x(-swing * feet),
            );
        }
        let height = 0.43 + 0.65 * open;
        place(
            &self.mast,
            root * tr(Vec3::Y * 0.24) * Mat4::from_scale(vec3(1., height - 0.35, 1.)),
        );
        // Once fully deployed, this transform is exactly the simulation's
        // pivot and aim rotation, including elevated targets and wraparound.
        let head = root
            * tr(Vec3::Y * height)
            * Mat4::from_rotation_y(t.angle)
            * Mat4::from_rotation_x(-t.pitch + (1. - open) * 0.29);
        place(&self.head, head);
        // Lenses come online and briefly dim after a discharge. Their frame
        // remains fixed on the face, while the optical glass contracts inside.
        let lens = (0.42 + 0.58 * open) * (1. - 0.09 * recoil);
        let eye_center = vec3(0., 0.067, 0.269);
        place(
            &self.eyes,
            head * tr(eye_center) * Mat4::from_scale(vec3(1., lens, lens)) * tr(-eye_center),
        );
        for side in [-1., 1.] {
            let kick = if side == t.fired_side {
                0.075 * recoil
            } else {
                0.
            };
            place(
                &self.cannon,
                head * tr(vec3(side * 0.36, -0.085, -kick))
                    * Mat4::from_rotation_z(side * (1. - open) * 0.27),
            );
        }
        let bend = -t.turn_rate * 0.027 + (t.age * 6.1).sin() * 0.03;
        place(
            &self.antenna,
            head * tr(vec3(0.115, 0.256, -0.128))
                * Mat4::from_rotation_z(bend - (1. - open) * 0.72)
                * Mat4::from_rotation_x(0.19 * recoil),
        );
        place(
            &self.rotor,
            head * tr(vec3(0., 0.029, -0.30)) * Mat4::from_rotation_z(t.age * 3.1),
        );
    }
}
