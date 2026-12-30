//! Clothes and props are built once on the joints of the original rig.
//! A garment never becomes a hit volume, a muzzle or a new animation bone.
use super::{emission::linear, Kind, Mat4, Model, Part, Quat, Vec3};
use std::f32::consts::{PI, TAU};

#[cfg(test)]
mod fittings;
mod plants;
mod sprouts;
mod weapons;
mod zombies;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

// Original joints are in metres. All the cutting patterns below use millimetres.
fn p(x: i32, y: i32, z: i32) -> Vec3 {
    v(x as f32, y as f32, z as f32) * 0.001
}

// Main cloth, hardware, and accent shared between the actor and its viewmodel.
fn uniform(id: &str) -> [u32; 3] {
    match id {
        "marujo" => [0x28435a, 0xeabb65, 0x82e3fb],
        "cuspidor" => [0x32273e, 0xda9f56, 0x96fb82],
        "mergulhador" => [0xe6f4f3, 0xff672c, 0x79defa],
        "geada" => [0x1354a2, 0xf7be38, 0x36efda],
        "roqueiro" => [0xf9e7cc, 0xe83e77, 0xffe856],
        "bomba" => [0xb42027, 0xffe059, 0xceff90],
        "apicultor" => [0x182438, 0xe84625, 0xffcc46],
        "maquinista" => [0x491d33, 0xf3b64b, 0x67ebc0],
        "ferreiro" => [0x9a242b, 0xd68c3b, 0xffbd51],
        "arqueiro" => [0x993b21, 0xffc87d, 0x84ecbc],
        "medico" => [0xf6eddb, 0xc51a24, 0x75eedf],
        "cartografo" => [0x8a582f, 0xebc070, 0x8de8ff],
        "ninja" => [0x202039, 0xd63324, 0xffba58],
        _ => unreachable!("costume palette {id}"),
    }
}

impl Model {
    /// Fit this hero's costume to a fresh unpacked model, before its GPU upload.
    pub fn apply_costume(&mut self) {
        match self.rig.kind {
            Kind::Plant => plants::dress(self),
            Kind::Zombie => {
                zombies::dress(self);
                // Bind belt panels once. They react to the actual leg pose, even on
                // stairs where foot placement differs from the nominal walk cycle.
                for part in &mut self.parts {
                    if let Some(hinge) = &mut part.swing {
                        if hinge.style == Swing::Cloth {
                            let hips = ["legL", "legR"].map(|name| {
                                self.rig
                                    .nodes
                                    .iter()
                                    .position(|node| node.name == name)
                                    .expect("belt panel requires hip joints")
                            });
                            // The gladiator's centre panel is already swept forward
                            // at rest. A full opening would reach the hammer.
                            let max_lift = if self.id == "ferreiro" { 0.84 } else { 1.46 };
                            hinge.style = Swing::Hem { hips, max_lift };
                        }
                    }
                }
                // Follow backpacks and the new jacket without moving any firing socket.
                self.back = super::contacts::BackMount::find(self);
            }
            Kind::Weapon => sprouts::dress(self),
            Kind::Undead => weapons::dress(self),
        }
        if matches!(self.rig.kind, Kind::Zombie | Kind::Plant) {
            self.loose_clothing = self.parts.iter().any(|p| p.swing.is_some());
            self.display_height = self.costume_height();
        }
    }

    // Measure headwear once before discarding uploaded vertices. The radial
    // allowance covers the perspective at the top of the selection slot on
    // either side of a turn, so rotating does not make the camera breathe.
    fn costume_height(&self) -> f32 {
        let pose = self.pose(
            0.7,
            &super::State {
                ranged: matches!(self.id.as_str(), "medico" | "cartografo"),
                ..Default::default()
            },
        );
        let foot = self.center - Y * (0.5 * self.size.y);
        let mut height = self.size.y;
        for (part, matrix) in self.parts.iter().zip(&pose.matrices) {
            if matrix.x_axis.length_squared() < 0.000001 {
                continue;
            }
            for vertex in &part.vertices {
                let local = matrix.transform_point3(Vec3::from_slice(vertex)) - foot;
                if local.y > 0.60 * height {
                    let radius = local.x.hypot(local.z);
                    height = height.max(local.y + 0.24 * radius);
                }
            }
        }
        height
    }
}

fn kit(model: &mut Model, name: &str, ordinal: usize, sew: impl FnOnce(&mut Mesh)) {
    let node = model
        .rig
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, joint)| joint.name == name)
        .nth(ordinal)
        .map(|(i, _)| i);
    attach(model, name, node, sew);
}

/// A name can occur several times (e.g. two gloves on a paired weapon).
/// Resolve it in bind pose, never as a function of camera or aim.
fn socket(model: &mut Model, name: &str, hint: Vec3, sew: impl FnOnce(&mut Mesh)) {
    let distance = |mut i: usize| {
        let mut p = Vec3::ZERO;
        loop {
            let joint = &model.rig.nodes[i];
            p += joint.position;
            if joint.parent < 0 {
                return p.distance_squared(hint);
            }
            i = joint.parent as usize;
        }
    };
    let node = model
        .rig
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, joint)| joint.name == name)
        .map(|(i, _)| i)
        .min_by(|&a, &b| distance(a).total_cmp(&distance(b)));
    attach(model, name, node, sew);
}

fn attach(model: &mut Model, name: &str, node: Option<usize>, sew: impl FnOnce(&mut Mesh)) {
    let Some(node) = node else {
        debug_assert!(false, "missing costume socket {name} on {}", model.id);
        return;
    };
    let mut mesh = Mesh {
        node,
        parts: Vec::new(),
        transform: Mat4::IDENTITY,
        swing: None,
        surface: 0,
        light: 0.,
    };
    sew(&mut mesh);
    model
        .parts
        .extend(mesh.parts.into_iter().filter(|p| !p.indices.is_empty()));
}

// Loose details use the same delayed wind and inertia as the original cape.
// Travel is specified in the pattern's own axes. The pivot is a sewn point,
// so swinging a charm never translates its fastening or its parent joint.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Swing {
    Dangle,
    Plume,
    Tail,
    Cloth,
    Hem { hips: [usize; 2], max_lift: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hinge {
    origin: Vec3,
    basis: Quat,
    limits: Vec3,
    style: Swing,
}

impl Hinge {
    fn tilt(self, state: &super::State) -> Vec3 {
        if state.reduced_motion || state.dead >= 1. {
            return Vec3::ZERO;
        }
        let Some(sway) = state.sway else {
            return Vec3::ZERO;
        };
        let side = self.origin.x.clamp(-0.5, 0.5);
        let force = self.basis.conjugate() * sway.direction(0.69 + 0.28 * side);
        // Neighbouring strips receive the same gust slightly out of phase.
        let ripple = sway.blade(v(side * 2., 0., 1.), self.origin);
        let lift = 0.54 * ripple[3] + 0.46 * ripple[5];
        let drag = -force.z + lift * 0.32;
        let cross = force.x + 0.28 * ripple[4];
        let twist = 0.54 * lift + 0.46 * cross;
        let angles = match self.style {
            Swing::Dangle => v(drag, twist, cross),
            Swing::Plume => v(-drag, twist, -cross),
            // Trailing fabric can rise or turn, but has little travel below
            // its rest angle. A front flap may only lift away from the chest.
            Swing::Tail => v((drag + force.y * 0.64).max(-0.12), -cross, twist),
            Swing::Cloth | Swing::Hem { .. } => {
                v(-(drag.abs() * 0.74 + 0.4 * force.y.abs()), twist, cross)
            }
        };
        angles.clamp(-Vec3::ONE, Vec3::ONE) * self.limits * (1. - super::ease(state.dead))
    }

    pub(super) fn pose(self, parent: Mat4, state: &super::State, globals: &[Mat4]) -> Mat4 {
        let mut angles = self.tilt(state);
        if let Swing::Hem { hips, max_lift } = self.style {
            // Fold away from the advancing knee. Apply this separately from
            // cosmetic sway so reduced motion still clears the trousers.
            let local = parent.inverse();
            for hip in hips {
                let leg = local.transform_vector3(globals[hip].transform_vector3(-Y));
                let bend = leg.z.atan2(-leg.y);
                let lift = ((bend - 0.48) * 1.30).clamp(0., max_lift);
                angles.x = angles.x.min(-lift);
            }
        }
        if angles == Vec3::ZERO {
            return parent;
        }
        let q = self.basis
            * Quat::from_euler(glam::EulerRot::XYZ, angles.x, angles.y, angles.z)
            * self.basis.conjugate();
        parent * Mat4::from_rotation_translation(q, self.origin - q * self.origin)
    }
}

/// Batch details by material and joint, even when the trim alternates with cloth.
struct Mesh {
    node: usize,
    parts: Vec<Part>,
    transform: Mat4,
    swing: Option<Hinge>,
    surface: u8,
    light: f32,
}

impl Mesh {
    fn swing(&mut self, anchor: Vec3, limits: Vec3, style: Swing, sew: impl FnOnce(&mut Self)) {
        let hinge = Hinge {
            origin: self.transform.transform_point3(anchor),
            basis: Quat::from_mat4(&self.transform).normalize(),
            limits,
            style,
        };
        let old = self.swing.replace(hinge);
        sew(self);
        self.swing = old;
    }

    fn local(&mut self, offset: Vec3, rotation: Quat, build: impl FnOnce(&mut Self)) {
        let before = self.transform;
        self.transform *= Mat4::from_rotation_translation(rotation, offset);
        build(self);
        self.transform = before;
    }

    fn material(&mut self, surface: u8, build: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.surface, surface);
        build(self);
        self.surface = before;
    }

    fn glow(&mut self, intensity: f32, build: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.light, intensity);
        build(self);
        self.light = before;
    }

    fn part(&mut self) -> &mut Part {
        if let Some(i) = self
            .parts
            .iter()
            .position(|p| p.surface == self.surface && p.swing.as_deref() == self.swing.as_ref())
        {
            return &mut self.parts[i];
        }
        self.parts.push(Part {
            node: self.node,
            surface: self.surface,
            vertices: Vec::new(),
            indices: Vec::new(),
            surge_root: None,
            surge_accent: false,
            swing: self.swing.map(Box::new),
        });
        self.parts.last_mut().unwrap()
    }

    fn vertex(&mut self, p: Vec3, n: Vec3, color: Vec3) -> u32 {
        let p = self.transform.transform_point3(p);
        let n = self.transform.transform_vector3(n);
        let e = color * self.light;
        let part = self.part();
        let i = part.vertices.len() as u32;
        part.vertices.push([
            p.x, p.y, p.z, n.x, n.y, n.z, color.x, color.y, color.z, e.x, e.y, e.z,
        ]);
        i
    }

    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: u32) {
        let Some(n) = (b - a).cross(c - a).try_normalize() else {
            return;
        };
        let rgb = linear(color);
        let i = self.vertex(a, n, rgb);
        self.vertex(b, n, rgb);
        self.vertex(c, n, rgb);
        self.part().indices.extend_from_slice(&[i, i + 1, i + 2]);
    }

    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: u32) {
        self.tri(a, b, c, color);
        self.tri(a, c, d, color);
    }

    fn plate(&mut self, points: &[Vec3], extrusion: Vec3, color: u32) {
        if points.len() < 3 {
            return;
        }
        let area = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(&a, &b)| a.cross(b))
            .sum::<Vec3>();
        let len = points.len();
        let point = |i: usize| {
            points[if area.dot(extrusion) > 0. {
                len - 1 - i
            } else {
                i
            }]
        };
        for i in 1..len - 1 {
            let (a, b, c) = (point(0), point(i), point(i + 1));
            self.tri(a, b, c, color);
            self.tri(c + extrusion, b + extrusion, a + extrusion, color);
        }
        for i in 0..len {
            let (a, b) = (point(i), point((i + 1) % len));
            self.quad(b, a, a + extrusion, b + extrusion, color);
        }
    }

    // Connect adjacent counterclockwise rings. The first vertex of a row
    // follows the last of the preceding row in the same material batch.
    fn join(&mut self, start: u32, sides: usize, lower_point: bool, upper_point: bool) {
        let indices = &mut self.part().indices;
        let n = sides as u32;
        for j in 0..n {
            let a = start + j;
            let b = start + (j + 1) % n;
            if !lower_point {
                indices.extend_from_slice(&[a, b, a + n]);
            }
            if !upper_point {
                indices.extend_from_slice(&[b, b + n, a + n]);
            }
        }
    }

    fn ball(&mut self, center: Vec3, radii: Vec3, color: u32) {
        let rgb = linear(color);
        let radii = radii.abs().max(Vec3::splat(0.00001));
        let sides = if radii.max_element() > 0.085 {
            20
        } else if radii.max_element() > 0.035 {
            14
        } else {
            10
        };
        let bands = sides / 2;
        let start = self.part().vertices.len() as u32;
        for row in 0..=bands {
            let (h, r) = ((row as f32 / bands as f32 - 0.5) * PI).sin_cos();
            for i in 0..sides {
                let (x, z) = (TAU * i as f32 / sides as f32).sin_cos();
                let dir = v(x * r, h, z * r);
                self.vertex(center + dir * radii, (dir / radii).normalize(), rgb);
            }
            if row > 0 {
                self.join(
                    start + ((row - 1) * sides) as u32,
                    sides,
                    row == 1,
                    row == bands,
                );
            }
        }
    }

    fn block(&mut self, center: Vec3, size: Vec3, bevel: f32, color: u32) {
        let rgb = linear(color);
        let h = size.abs() * 0.5;
        let b = bevel.clamp(0., h.min_element() * 0.98);
        let core = h - Vec3::splat(b);
        for (normal, u, w) in [(X, Y, Z), (Y, Z, X), (Z, X, Y)] {
            for sign in [-1., 1.] {
                let n = normal * sign;
                let u = u * sign;
                let base = h * n;
                if b < 1e-6 {
                    let a = h * u;
                    let d = h * w;
                    self.quad(
                        center + base - a - d,
                        center + base + a - d,
                        center + base + a + d,
                        center + base - a + d,
                        color,
                    );
                    continue;
                }
                let cuts = |e: f32| [-e, -e + b * 0.5, -e + b, e - b, e - b * 0.5, e];
                let start = self.part().vertices.len() as u32;
                let width = cuts(h.dot(u.abs()));
                let height = cuts(h.dot(w.abs()));
                for (j, y) in height.into_iter().enumerate() {
                    for (i, x) in width.into_iter().enumerate() {
                        let outer = base + u * x + w * y;
                        let inner = outer.clamp(-core, core);
                        let normal = (outer - inner).normalize();
                        self.vertex(center + inner + normal * b, normal, rgb);
                        if i > 0 && j > 0 {
                            let k = start + ((j - 1) * 6 + i - 1) as u32;
                            self.part().indices.extend_from_slice(&[
                                k,
                                k + 1,
                                k + 6,
                                k + 1,
                                k + 7,
                                k + 6,
                            ]);
                        }
                    }
                }
            }
        }
    }

    fn rod(&mut self, a: Vec3, b: Vec3, radius: f32, color: u32) {
        self.cone(a, b, radius, radius, 10, color);
    }

    fn cone(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, sides: usize, color: u32) {
        let length = (b - a).length();
        if length < 1e-6 {
            return;
        }
        self.local(a, Quat::from_rotation_arc(Y, (b - a) / length), |mesh| {
            mesh.lath(
                Vec3::ZERO,
                &[(0., r0, r0, color), (length, r1, r1, color)],
                sides,
            );
        });
    }

    /// Surface of revolution about Y. Each section has its own elliptical
    /// radii and colour. Keep seams sharp across steps and blend around yaw.
    fn lath(&mut self, center: Vec3, rings: &[(f32, f32, f32, u32)], sides: usize) {
        if rings.len() < 2 || sides < 3 {
            return;
        }
        let angle = |k: usize| (k as f32 * TAU / sides as f32).sin_cos();
        for pair in rings.windows(2) {
            let [(y0, x0, z0, c0), (y1, x1, z1, c1)] = [pair[0], pair[1]];
            if (y0 - y1).abs() + (x0 - x1).abs() + (z0 - z1).abs() < 1e-7 {
                continue;
            }
            let start = self.part().vertices.len() as u32;
            for (y, rx, rz, color) in [(y0, x0, z0, c0), (y1, x1, z1, c1)] {
                let rgb = linear(color);
                for i in 0..sides {
                    let (x, z) = angle(i);
                    let tangent = v((x0 + x1) * z, 0., -(z0 + z1) * x);
                    let slope = v(x * (x1 - x0), y1 - y0, z * (z1 - z0));
                    let normal = tangent.cross(slope).try_normalize().unwrap_or(v(x, 0., z));
                    self.vertex(center + v(x * rx, y, z * rz), normal, rgb);
                }
            }
            self.join(start, sides, x0 == 0. && z0 == 0., x1 == 0. && z1 == 0.);
        }
        for (i, sign) in [(0, -1.), (rings.len() - 1, 1.)] {
            let (y, rx, rz, color) = rings[i];
            if rx * rz <= 0. {
                continue;
            }
            let rgb = linear(color);
            let base = center + Y * y;
            let hub = self.vertex(base, Y * sign, rgb);
            for k in 0..sides {
                let (x, z) = angle(k);
                self.vertex(base + v(rx * x, 0., rz * z), Y * sign, rgb);
            }
            for k in 0..sides as u32 {
                let a = hub + 1 + k;
                let b = hub + 1 + (k + 1) % sides as u32;
                self.part().indices.extend_from_slice(&if sign > 0. {
                    [hub, a, b]
                } else {
                    [hub, b, a]
                });
            }
        }
    }

    fn ring(&mut self, center: Vec3, rx: f32, rz: f32, radius: f32, color: u32) {
        let count = if rx.max(rz) > 0.1 { 36 } else { 22 };
        let mut loop_points = Vec::with_capacity(count + 1);
        for i in 0..count {
            let (x, z) = (TAU * i as f32 / count as f32).sin_cos();
            loop_points.push(center + v(x * rx, 0., z * rz));
        }
        loop_points.push(loop_points[0]);
        self.tube(&loop_points, radius, color)
    }

    /// Parallel-transport the cross section through the knots of a piping
    /// seam. Caps are recessed underneath the garment or hidden by a clasp.
    fn tube(&mut self, path: &[Vec3], radius: f32, color: u32) {
        if path.len() < 2 || radius <= 0. {
            return;
        }
        let closed = path.len() > 3 && path[0].distance_squared(path[path.len() - 1]) < 1e-11;
        let n = if closed { path.len() - 1 } else { path.len() };
        let sides = if radius < 0.018 { 7 } else { 10 };
        let rgb = linear(color);
        let start = self.part().vertices.len() as u32;
        let mut axis = Vec3::ZERO;
        for (i, &p) in path[..n].iter().enumerate() {
            let a = if i == 0 && !closed {
                p
            } else {
                path[(i + n - 1) % n]
            };
            let b = if i + 1 == n && !closed {
                p
            } else {
                path[(i + 1) % n]
            };
            let tangent = ((p - a).normalize_or_zero() + (b - p).normalize_or_zero())
                .try_normalize()
                .unwrap_or(Y);
            axis = (axis - tangent * axis.dot(tangent))
                .try_normalize()
                .unwrap_or_else(|| tangent.any_orthonormal_vector());
            let across = tangent.cross(axis);
            for j in 0..sides {
                let (sin, cos) = (j as f32 * TAU / sides as f32).sin_cos();
                let normal = axis * cos + across * sin;
                self.vertex(p + normal * radius, normal, rgb);
            }
            if i > 0 {
                self.join(start + ((i - 1) * sides) as u32, sides, false, false);
            }
        }
        let last = start + ((n - 1) * sides) as u32;
        let count = sides as u32;
        for j in 0..count {
            let k = (j + 1) % count;
            if closed {
                self.part().indices.extend_from_slice(&[
                    last + j,
                    last + k,
                    start + j,
                    last + k,
                    start + k,
                    start + j,
                ]);
            } else if j > 0 && k != 0 {
                self.part().indices.extend_from_slice(&[
                    start,
                    start + k,
                    start + j,
                    last,
                    last + j,
                    last + k,
                ]);
            }
        }
    }
}
