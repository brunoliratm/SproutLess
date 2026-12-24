//! A flowering bromeliad with two seed pods. Stationary roots, swaying
//! bracts and alternating launchers use the same poses in both shadow passes.
use super::*;
use broto_sim::Turret;
use glam::vec3;
use std::f32::consts::TAU;

type Vertex = [f32; 12];
#[derive(Default)]
struct Form {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}
fn swatch(hex: u32) -> Vec3 {
    let rgb = crate::paint::rgb(hex).0;
    Vec3::from_slice(&rgb).powf(2.2)
}

impl Form {
    // Parametric surface with shared smooth normals around its seam.
    fn skin(
        &mut self,
        slices: u32,
        rows: u32,
        shape: impl Fn(f32, f32) -> Vec3,
        palette: impl Fn(f32, f32) -> Vec3,
        glow: f32,
    ) {
        let first = self.vertices.len() as u32;
        let stride = slices + 1;
        for row in 0..=rows {
            let t = row as f32 / rows as f32;
            let y = t.clamp(0.002, 0.998);
            for i in 0..=slices {
                let a = i as f32 * TAU / slices as f32;
                let p = shape(a, t);
                let u = shape(a + 0.003, y) - shape(a - 0.003, y);
                let v = shape(a, y + 0.001) - shape(a, y - 0.001);
                let n = u.cross(v).try_normalize().unwrap_or(Vec3::Y);
                let color = palette(a, t);
                let mut vertex = [0.; 12];
                for (dest, part) in vertex.chunks_exact_mut(3).zip([p, n, color, color * glow]) {
                    dest.copy_from_slice(&part.to_array());
                }
                self.vertices.push(vertex);
                if i < slices && row < rows {
                    let k = first + row * stride + i;
                    self.indices.extend_from_slice(&[
                        k,
                        k + 1,
                        k + stride,
                        k + 1,
                        k + 1 + stride,
                        k + stride,
                    ]);
                }
            }
        }
    }
    fn globe(&mut self, center: Vec3, size: Vec3, low: u32, high: u32, light: f32) {
        let (bottom, top) = (swatch(low), swatch(high));
        let n = if size.max_element() > 0.18 { 28 } else { 14 };
        self.skin(
            n,
            n / 2,
            |a, t| {
                let (h, r) = ((t - 0.5) * PI).sin_cos();
                center + size * vec3(a.sin() * r, h, a.cos() * r)
            },
            |_, t| bottom.lerp(top, t),
            light,
        );
    }
    // The blade follows a quadratic arc. A folded ridge along the centre
    // picks up the sun even when seen from the rear of the plant.
    fn blade(
        &mut self,
        start: Vec3,
        mid: Vec3,
        end: Vec3,
        across: Vec3,
        width: f32,
        root: u32,
        tip: u32,
    ) {
        let (base, edge) = (swatch(root), swatch(tip));
        self.skin(
            16,
            12,
            |a, t| {
                let tangent = (mid - start).lerp(end - mid, t).normalize_or_zero();
                let front = across.cross(tangent).normalize_or_zero();
                let s = (t * PI).sin().max(0.).powf(0.69) * width;
                let ridge = (1. - a.sin().abs()).powi(3);
                start.lerp(mid, t).lerp(mid.lerp(end, t), t)
                    + across * (a.sin() * s)
                    + front * ((a.cos() * 0.24 + ridge * 0.12) * s)
            },
            |a, t| {
                let ridge = 0.25 * a.cos().powi(16);
                base.lerp(edge, (0.09 + 0.91 * t * t + ridge).min(1.))
            },
            0.,
        );
    }
    fn curve(&mut self, from: Vec3, via: Vec3, to: Vec3, radius: f32, ink: u32) {
        let tint = swatch(ink);
        self.skin(
            10,
            12,
            |a, t| {
                let tangent = (via - from).lerp(to - via, t).normalize_or_zero();
                let down = tangent.cross(Vec3::Z).normalize_or_zero();
                let r = radius * ((t * PI).sin().max(0.).sqrt() * 0.83 + 0.17);
                from.lerp(via, t).lerp(via.lerp(to, t), t)
                    + (down * a.sin() + Vec3::Z * a.cos()) * r
            },
            |_, _| tint,
            0.,
        );
    }
    fn upload(self, g: &Device) -> Mesh {
        Mesh::upload(g, &self.vertices, &self.indices, false)
    }
}

fn rosette() -> Form {
    let mut f = Form::default();
    for j in 0..8 {
        let a = j as f32 * TAU / 8.;
        let r = vec3(a.sin(), 0., a.cos());
        let side = vec3(a.cos(), 0., -a.sin());
        let tall = j % 2 == 1;
        let tip = r * if tall { 0.6 } else { 0.71 } + Vec3::Y * if tall { 0.39 } else { 0.17 };
        f.blade(
            Vec3::ZERO,
            r * 0.38 + Vec3::Y * if tall { 0.59 } else { 0.31 },
            tip,
            side,
            if tall { 0.138 } else { 0.16 },
            if tall { 0x077450 } else { 0x095749 },
            if tall { 0xc1ed42 } else { 0x57ca64 },
        );
    }
    f.globe(
        Vec3::Y * 0.075,
        vec3(0.26, 0.105, 0.26),
        0x0f4231,
        0x73c833,
        0.,
    );
    f
}
fn stem() -> Form {
    let mut f = Form::default();
    f.skin(
        16,
        13,
        |a, t| {
            let r = 0.072 + 0.079 * (t * PI).cos().powi(4);
            vec3(
                r * a.sin() + 0.061 * (t * TAU).sin(),
                t,
                r * a.cos() - 0.048 * (t * PI).sin(),
            )
        },
        |a, t| swatch(0x07604c).lerp(swatch(0x93db38), 0.6 * t + 0.18 * (a * 6.).cos().abs()),
        0.,
    );
    for d in [-1., 1.] {
        let h = 0.3 + 0.066 * d;
        let center = vec3(0., h, -0.025);
        f.blade(
            center,
            center + vec3(0.23 * d, 0.03, 0.),
            center + vec3(0.32 * d, 0.3, 0.11),
            vec3(0., 0., d),
            0.116,
            0x066c41,
            0xccec35,
        );
    }
    f
}
fn face() -> Form {
    let mut f = Form::default();
    f.globe(
        Vec3::ZERO,
        vec3(0.346, 0.308, 0.309),
        0xf07317,
        0xffe448,
        0.017,
    );
    // Leaf collar and the warm reverse of the flower.
    for j in 0..7 {
        let a = (j as f32 + 0.5) * TAU / 7.;
        let r = vec3(a.sin(), 0., a.cos());
        let side = vec3(a.cos(), 0., -a.sin());
        f.blade(
            Vec3::NEG_Y * 0.31,
            r * 0.292 - Vec3::Y * 0.292,
            r * 0.373 - Vec3::Y * 0.157,
            side,
            0.114,
            0x12683c,
            0xa5df2b,
        );
    }
    for d in [-1., 1.] {
        let p = vec3(d * 0.197, -0.058, 0.239);
        f.globe(p, vec3(0.043, 0.022, 0.019), 0xf04529, 0xff8847, 0.03);
        f.globe(
            vec3(0.244 * d, 0.066, 0.212),
            Vec3::splat(0.015),
            0xffd448,
            0xfffabe,
            0.12,
        );
        f.globe(
            vec3(0.256 * d, 0.025, 0.203),
            Vec3::splat(0.009),
            0xffd448,
            0xfffabe,
            0.14,
        );
        f.curve(
            vec3(d * 0.062, 0.119, 0.284),
            vec3(d * 0.117, 0.184, 0.25),
            vec3(d * 0.188, 0.145, 0.211),
            0.019,
            0x812830,
        );
    }
    f.curve(
        vec3(-0.071, -0.052, 0.301),
        vec3(0., -0.143, 0.301),
        vec3(0.071, -0.052, 0.301),
        0.0125,
        0x571932,
    );
    f
}
fn eyes() -> Form {
    let mut f = Form::default();
    for d in [-1., 1.] {
        let c = vec3(d * 0.118, 0., 0.282);
        f.globe(c, vec3(0.066, 0.084, 0.038), 0x301d33, 0x1b1831, 0.);
        f.globe(
            c + vec3(0., -0.025, 0.014),
            vec3(0.052, 0.047, 0.02),
            0x2bb1aa,
            0x17243c,
            0.045,
        );
        f.globe(
            c + vec3(0., 0.008, 0.022),
            vec3(0.049, 0.060, 0.025),
            0x180f27,
            0x152237,
            0.,
        );
        f.globe(
            c + vec3(-0.017, 0.036, 0.043),
            Vec3::splat(0.019),
            0xf2ffea,
            0xffffff,
            0.54,
        );
        f.globe(
            c + vec3(0.021, -0.013, 0.044),
            Vec3::splat(0.008),
            0x95fff5,
            0xffffff,
            0.39,
        );
    }
    f
}
fn crown() -> Form {
    let mut f = Form::default();
    for j in -3i32..=3 {
        let a = j as f32 * 0.475;
        let dir = vec3(a.sin(), a.cos(), 0.);
        let side = vec3(a.cos(), -a.sin(), 0.);
        let length = if j % 2 == 0 { 0.52 } else { 0.477 };
        f.blade(
            vec3(0., -0.082, -0.218),
            dir * 0.245 + Vec3::NEG_Z * 0.361,
            dir * length + Vec3::Z * (-0.088 - 0.036 * j.abs() as f32),
            side,
            0.133,
            0xae124b,
            if j % 2 == 0 { 0xff7127 } else { 0xff4f52 },
        );
    }
    for j in -2i32..=2 {
        let a = j as f32 * 0.44;
        let dir = vec3(a.sin(), a.cos(), 0.);
        let side = vec3(a.cos(), -a.sin(), 0.);
        f.blade(
            vec3(0., 0., -0.115),
            dir * 0.255 - Vec3::Z * 0.11,
            dir * 0.414 + Vec3::Z * (0.106 - 0.017 * j.abs() as f32),
            side,
            0.098,
            0xe5271b,
            0xffc635,
        );
    }
    // Two overlapping leaves make the back as recognisable as the face.
    for d in [-1., 1.] {
        f.blade(
            vec3(0., -0.25, -0.125),
            vec3(0.072 * d, 0.03, -0.403),
            vec3(0.235 * d, 0.146, -0.332),
            vec3(0.78, -0.625 * d, 0.),
            0.115,
            0x11673b,
            0xb4e345,
        );
    }
    f
}

fn pod() -> Form {
    let mut f = Form::default();
    f.skin(
        36,
        18,
        |a, t| {
            let radius = (0.053 + 0.063 * (t * PI).sin() + 0.075 * t.powi(5))
                * (1. + 0.055 * (6. * a).cos());
            vec3(radius * a.cos(), radius * a.sin(), -0.154 + 0.488 * t)
        },
        |a, t| {
            let stripe = (0.5 + 0.5 * (6. * a).sin()).powi(4);
            swatch(0x095851).lerp(swatch(0x69df52), 0.24 * t + 0.43 * stripe)
        },
        0.,
    );
    f.globe(
        Vec3::NEG_Z * 0.149,
        vec3(0.062, 0.062, 0.049),
        0x10734f,
        0x58b739,
        0.,
    );
    for j in 0..6 {
        let a = j as f32 * TAU / 6.;
        let normal = vec3(a.cos(), a.sin(), 0.);
        let side = vec3(-a.sin(), a.cos(), 0.);
        f.blade(
            Vec3::NEG_Z * 0.15,
            normal * 0.193 - Vec3::Z * 0.043,
            normal * 0.138 + Vec3::Z * 0.189,
            side,
            0.065,
            0x047765,
            if j % 2 == 0 { 0xb7e737 } else { 0x59e677 },
        );
        f.blade(
            normal * 0.093 + Vec3::Z * 0.183,
            normal * 0.141 + Vec3::Z * 0.323,
            normal * 0.16 + Vec3::Z * 0.346,
            side,
            0.051,
            0xa9d32f,
            0xffda4a,
        );
    }
    f.globe(
        Vec3::Z * 0.321,
        vec3(0.119, 0.119, 0.018),
        0x392038,
        0x173442,
        0.02,
    );
    f.skin(
        30,
        10,
        |a, t| {
            let (s, c) = (t * TAU).sin_cos();
            let r = 0.12 + 0.022 * c;
            vec3(a.cos() * r, a.sin() * r, 0.334 + 0.022 * s)
        },
        |_, t| swatch(0xec7718).lerp(swatch(0xffda50), 0.6 + 0.4 * (t * TAU).sin()),
        0.04,
    );
    f
}

mod apoio;
mod broto;
mod cultivares;
pub(super) mod defenses;
mod miniatura;
mod scrap;
mod vaso;
pub(super) use miniatura::PlantPose;
pub(super) struct Sentry {
    root: Mesh,
    stem: Mesh,
    face: Mesh,
    eyes: Mesh,
    crown: Mesh,
    pod: Mesh,
    seed: Mesh,
    bed: Mesh,
    scrap: scrap::Scrap,
    defenses: defenses::Defenses,
    aid: apoio::AidForms,
    icebud: broto::Icebud,
    planters: vaso::Planters,
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
struct Rig {
    base: Mat4,
    stem: Mat4,
    head: Mat4,
    mask: Mat4,
    eyes: Mat4,
    bracts: Mat4,
}
impl Rig {
    fn new(t: &Turret) -> Self {
        let a = t.age;
        let close = smooth(t.time / 0.30);
        let unfurl = smooth(a / 0.28) * (0.25 + 0.75 * close);
        let rise = smooth((a - 0.06) / 0.35) * close;
        let spring = (1. - smooth((a - 0.26) / 0.23)) * smooth((a - 0.17) / 0.09) * 0.12;
        let full = (rise + spring).max(0.003);
        let root = Mat4::from_translation(t.pos);
        let base = root
            * Mat4::from_rotation_y(0.61 * (unfurl - 1.))
            * Mat4::from_scale(vec3(unfurl, unfurl + spring, unfurl).max(Vec3::splat(0.003)));
        let rotation = Mat4::from_rotation_y(t.angle);
        let stem = root
            * rotation
            * Mat4::from_scale(vec3(unfurl.max(0.01), 1.08 * full, unfurl.max(0.01)));
        // Barrel axes stay on the same pivot and yaw/pitch as the simulation.
        let tilt = Mat4::from_rotation_x(-t.pitch);
        let head = root
            * Mat4::from_translation(Vec3::Y * (1.08 * full))
            * rotation
            * tilt
            * Mat4::from_scale(Vec3::splat((rise + spring).max(0.003)));
        let recoil = Self::kick(t);
        let lean = t.turn_rate * 0.022;
        let breath = (a * 3.3).sin();
        let mask = head
            * Mat4::from_translation(vec3(0., breath * 0.016, -recoil * 0.028))
            * Mat4::from_rotation_z(lean + 0.018 * (a * 2.).sin())
            * Mat4::from_rotation_x(-0.076 * recoil + 0.24 * (1. - full));
        let blink = 1. - 0.965 * (1. - ((a + 0.63).rem_euclid(3.25) - 0.078).abs() / 0.078).max(0.);
        let eyes =
            mask * Mat4::from_translation(Vec3::Y * 0.037) * Mat4::from_scale(vec3(1., blink, 1.));
        let bracts = mask
            * Mat4::from_rotation_z(lean * 0.75)
            * Mat4::from_rotation_x(0.058 * (a * 3.3 - 0.94).sin() - recoil * 0.16)
            * Mat4::from_scale(vec3(0.26 + 0.74 * rise, 1. + spring, 1.));
        Self {
            base,
            stem,
            head,
            mask,
            eyes,
            bracts,
        }
    }
    fn kick(t: &Turret) -> f32 {
        smooth(t.shot_age / 0.034) * (1. - smooth((t.shot_age - 0.034) / 0.173))
    }
    fn barrel(&self, t: &Turret, side: f32) -> (Mat4, Mat4) {
        let fired = side == t.fired_side;
        let kick = if fired { Self::kick(t) } else { 0. };
        let pod = self.head
            * Mat4::from_translation(vec3(0.36 * side, -0.085, -0.112 * kick))
            * Mat4::from_scale(vec3(1. + 0.14 * kick, 1. + 0.14 * kick, 1.));
        let seed_size = if fired {
            smooth((t.shot_age - 0.074) / 0.20).max(0.003)
        } else {
            1.
        };
        let seed = pod
            * Mat4::from_translation(Vec3::Z * (0.342 + 0.013 * seed_size))
            * Mat4::from_scale(Vec3::splat(seed_size));
        (pod, seed)
    }
}
impl Sentry {
    pub(super) fn new(g: &Device) -> Self {
        let mut seed = Form::default();
        seed.globe(
            Vec3::ZERO,
            vec3(0.082, 0.082, 0.075),
            0x88c936,
            0xfaff9f,
            0.34,
        );
        Self {
            root: rosette().upload(g),
            stem: stem().upload(g),
            face: face().upload(g),
            eyes: eyes().upload(g),
            crown: crown().upload(g),
            pod: pod().upload(g),
            seed: seed.upload(g),
            bed: miniatura::bed().upload(g),
            scrap: scrap::Scrap::new(g),
            defenses: defenses::Defenses::new(g),
            aid: apoio::AidForms::new(g),
            icebud: broto::Icebud::new(g),
            planters: vaso::Planters::new(g),
        }
    }
    /// The miniature rig is evaluated once per frame, shared by the lit
    /// body, mobile shadow and the exact animated shooting sockets.
    pub(super) fn poses(
        &self,
        game: &Game,
        cast: &HashMap<String, Asset>,
        props: &mut Props,
    ) -> Vec<PlantPose> {
        game.defenses
            .iter()
            .filter_map(|d| {
                let hero = d.bloom_hero()?;
                let t = d.turret.as_ref()?;
                let pose = PlantPose::new(d, t, &cast.get(hero)?.model);
                props.set_sentry_muzzles(d.id, pose.muzzles());
                Some(pose)
            })
            .collect()
    }

    pub(super) fn draw(
        &self,
        shader: &Shader,
        game: &Game,
        light: Option<Mat4>,
        cast: &HashMap<String, Asset>,
        poses: &[PlantPose],
    ) {
        use broto_sim::DefenseKind;
        for d in &game.defenses {
            if d.potted {
                self.planters.draw(shader, d, light);
                if matches!(
                    d.kind,
                    DefenseKind::Pot
                        | DefenseKind::Thorn
                        | DefenseKind::Pepper
                        | DefenseKind::Bamboo
                        | DefenseKind::Mint
                ) {
                    continue;
                }
            }
            if let Some(t) = d.turret.as_ref() {
                if let Some(hero) = d.bloom_hero() {
                    if let Some(pose) = poses.iter().find(|p| p.id == d.id) {
                        pose.draw(shader, d, light, &self.bed, &cast[hero]);
                        continue;
                    }
                }
                if light.is_none() {
                    shader.v3("flash", vec3(0.25, 0.10, 0.045) * d.hit.powi(2));
                }
                if d.kind == DefenseKind::Scrap {
                    self.scrap.draw(shader, t, light)
                } else {
                    self.bloom(shader, t, light)
                }
                if light.is_none() {
                    shader.v3("flash", Vec3::ZERO);
                }
            } else if d.kind == DefenseKind::Icebud {
                self.icebud.draw(shader, d, light);
            } else if matches!(d.kind, DefenseKind::Dew | DefenseKind::Coil) {
                self.aid.draw(shader, d, light);
            } else {
                self.defenses.draw(shader, d, light);
            }
        }
    }
    fn bloom(&self, shader: &Shader, t: &Turret, light: Option<Mat4>) {
        let piece = |mesh: &Mesh, m: Mat4| {
            if let Some(l) = light {
                shader.mat("mvp", l * m)
            } else {
                shader.mat("model", m)
            }
            mesh.draw();
        };
        let rig = Rig::new(t);
        piece(&self.root, rig.base);
        piece(&self.stem, rig.stem);
        piece(&self.crown, rig.bracts);
        piece(&self.face, rig.mask);
        piece(&self.eyes, rig.eyes);
        for side in [-1., 1.] {
            let (pod, seed) = rig.barrel(t, side);
            piece(&self.pod, pod);
            piece(&self.seed, seed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projectiles_start_at_animated_tips_and_recoil_returns() {
        let mut t = Turret::plant(10, Vec3::new(0.7, 0., 1.4), 13., 0.);
        t.age = 2.0;
        for turn in [-PI, -1.3, 0., 1.9, PI] {
            t.angle = turn;
            for pitch in [-0.75, 0., 0.58] {
                t.pitch = pitch;
                for side in [-1., 1.] {
                    t.fired_side = side;
                    let tip = |t: &Turret| {
                        Rig::new(t)
                            .barrel(t, side)
                            .0
                            .transform_point3(Vec3::Z * 0.43)
                    };
                    t.shot_age = 0.;
                    let start = tip(&t);
                    assert!(t.muzzle(side).distance(start) < 1e-5);
                    t.shot_age = 0.04;
                    assert!(tip(&t).distance(start) > 0.1);
                    t.shot_age = 0.25;
                    assert!(tip(&t).distance(start) < 1e-5);
                }
            }
        }
    }
}
