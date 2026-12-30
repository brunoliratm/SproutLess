//! A flexible midrib carries the blade, ridges and veins as one surface.
use super::*;

// The lily's upper whorls and the basal leaves share an articulated rig.
pub(super) const BASAL_HEIGHT: f32 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Blade {
    Skirt,
    Sheath,
    Crown,
    Mint,
    MintGround,
}

#[derive(Debug, Clone)]
pub(super) struct Leaf {
    part: usize,
    root: Vec3,
    tip: Vec3,
    kind: Blade,
    clearance: Option<BladeClearance>,
    contacts: Vec<Contact>,
}

#[derive(Debug, Clone)]
struct Contact {
    other: usize,
    normal: Vec3,
    gap: f32,
    own: [f32; flex::LINKS + 1],
    neighbour: [f32; flex::LINKS + 1],
}

impl Model {
    pub(super) fn leaves(&self) -> Vec<Leaf> {
        if !matches!(self.rig.kind, Kind::Plant) {
            return Vec::new();
        }
        let mut leaves: Vec<Leaf> = self
            .parts
            .iter()
            .enumerate()
            .filter_map(|(part, p)| {
                let mut n = &self.rig.nodes[p.node];
                let mut local = Vec3::ZERO;
                let kind = loop {
                    match n.name.as_str() {
                        "rosette-leaf" => break Blade::Skirt,
                        "cob-leaf" => break Blade::Sheath,
                        "wind-leaf" => break Blade::Crown,
                        "mint-leaf" | "mint-surge-leaf" => break Blade::Mint,
                        "mint-floor-leaf" => break Blade::MintGround,
                        _ if n.parent < 0 => return None,
                        _ => {
                            local += n.position;
                            n = &self.rig.nodes[n.parent as usize];
                        }
                    }
                };
                let root = -local;
                let tip = root + n.data.tip - n.position;
                (root.distance_squared(tip) > 0.002).then(|| Leaf {
                    part,
                    root,
                    tip,
                    kind,
                    contacts: Vec::new(),
                    clearance: (kind != Blade::Sheath).then(|| {
                        let ceiling = match kind {
                            Blade::MintGround => Some(0.41),
                            Blade::Skirt if n.position.y < BASAL_HEIGHT => Some(0.34),
                            _ => None,
                        };
                        BladeClearance::new(p, root, tip, ceiling.map(|y| y - n.position.y))
                    }),
                })
            })
            .collect();
        // A fan shares one animated joint, so its contact normals travel
        // with the branch, including during non-uniform Surge growth.
        for i in 0..leaves.len() {
            let (previous, rest) = leaves.split_at_mut(i);
            let a = &mut rest[0];
            if a.kind != Blade::Crown {
                continue;
            }
            let joint = a.branch(self);
            let axis = |l: &Leaf| (l.tip - l.root).normalize();
            for (j, b) in previous.iter().enumerate() {
                if b.kind != Blade::Crown || b.branch(self) != joint {
                    continue;
                }
                let Some(normal) = (axis(a) - axis(b)).try_normalize() else {
                    continue;
                };
                let (left, own) = a.support(self, normal);
                let (right, neighbour) = b.support(self, -normal);
                let gap = left + right;
                if gap > 0.001
                    && gap < 0.4 * (a.tip - a.root).length().max((b.tip - b.root).length())
                {
                    // Cache separation planes only for distinct neighbouring
                    // blades. Some layered petals intentionally share a seam.
                    a.contacts.push(Contact {
                        other: j,
                        normal,
                        gap,
                        own,
                        neighbour,
                    });
                }
            }
        }
        leaves
    }

    /// Mesh index, root and tip of each forward husk in fitted part coordinates.
    pub fn front_husks(&self) -> impl Iterator<Item = (usize, Vec3, Vec3)> + '_ {
        self.leaves
            .iter()
            .filter(|l| l.front_husk())
            .map(|l| (l.part, l.root, l.tip))
    }
}

// Blades grow beyond their stalks on separate petioles. Hold their
// entire surface (including the vascular ridges) outside that inner boundary.
// Each link bounds the vertices that can receive any weight from it. A linear
// blend of points lying in a half-space remains in that half-space.
#[derive(Debug, Clone, Copy)]
struct LinkBounds {
    min: Vec3,
    max: Vec3,
}

impl LinkBounds {
    fn include(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }

    fn support_min(&self, direction: Vec3) -> f32 {
        self.min.dot(direction.max(Vec3::ZERO)) + self.max.dot(direction.min(Vec3::ZERO))
    }
}

#[derive(Debug, Clone)]
struct BladeClearance {
    links: [LinkBounds; flex::LINKS + 1],
    ceiling: Option<f32>,
}

impl BladeClearance {
    fn new(part: &Part, root: Vec3, tip: Vec3, ceiling: Option<f32>) -> Self {
        let axis = tip - root;
        let outward = Vec3::new(axis.x, 0., axis.z).normalize_or(Vec3::Z);
        let tangent = Vec3::Y.cross(outward);
        let mut links = [LinkBounds {
            min: Vec3::splat(f32::MAX),
            max: Vec3::splat(f32::MIN),
        }; flex::LINKS + 1];
        for vertex in &part.vertices {
            let p = Vec3::from_slice(vertex) - root;
            let row = (p.dot(axis) * flex::LINKS as f32 / axis.length_squared())
                .clamp(0., flex::LINKS as f32);
            let j = (row as usize).min(flex::LINKS - 1);
            let coords = Vec3::new(p.dot(outward), p.y, p.dot(tangent));
            links[j].include(coords);
            links[j + 1].include(coords);
        }
        Self { links, ceiling }
    }

    fn constrain(&self, transforms: &mut [Mat4], root: Vec3, outward: Vec3) {
        let basis = [outward, Vec3::Y, Vec3::Y.cross(outward)];
        let mut fraction = 1.0f32;
        for (matrix, bounds) in transforms.iter().zip(&self.links) {
            if bounds.min.x > bounds.max.x {
                continue;
            }
            let shifted = matrix.transform_point3(root) - root;
            // The rest shape and petiole lie on the safe side of each plane.
            // Preserve the wind deformation up to the first touching link.
            let mut constrain_plane = |normal: Vec3, limit: f32, rest: f32| {
                let projected =
                    Vec3::from_array(basis.map(|axis| matrix.transform_vector3(axis).dot(normal)));
                let bent = bounds.support_min(projected) + shifted.dot(normal);
                if bent < limit && bent < rest {
                    fraction = fraction.min(((rest - limit) / (rest - bent)).clamp(0., 1.));
                }
            };
            // A broad blade may already wrap around its cup in the bind pose.
            // Keep that fitted recess, leaving a small margin for sway.
            let inner = (-0.027f32).min(bounds.min.x - 0.006);
            constrain_plane(outward, inner, bounds.min.x);
            if let Some(ceiling) = self.ceiling {
                constrain_plane(-Vec3::Y, -ceiling.max(bounds.max.y + 0.006), -bounds.max.y);
            }
        }
        if fraction < 1. {
            for transform in transforms {
                *transform = Mat4::IDENTITY * (1. - fraction) + *transform * fraction;
            }
        }
    }

    // The root crown has independent gait animation. Give moving basal leaves
    // a conservative clearance above those roots, while retaining their exact
    // petiole at link zero. Lifting in the stem's frame preserves the radial
    // separation already enforced by the wind constraint.
    fn clear_roots(
        &self,
        transforms: &mut [Mat4],
        root: Vec3,
        outward: Vec3,
        world: Mat4,
        floor: f32,
    ) {
        let basis = [outward, Vec3::Y, Vec3::Y.cross(outward)];
        let Some(ceiling) = self.ceiling else { return };
        let vertical = world.y_axis.y.max(0.05);
        for (i, (matrix, bounds)) in transforms.iter_mut().zip(&self.links).enumerate().skip(1) {
            if bounds.min.x > bounds.max.x {
                continue;
            }
            let posed = world * *matrix;
            let projected = Vec3::from_array(basis.map(|axis| posed.transform_vector3(axis).y));
            let minimum = posed.transform_point3(root).y + bounds.support_min(projected);
            let target = floor * smoothstep(0., 0.20, i as f32 / flex::LINKS as f32);
            let lift = ((target - minimum) / vertical).clamp(0., 0.35);
            let projected = Vec3::from_array(basis.map(|axis| -matrix.transform_vector3(axis).y));
            let maximum = matrix.transform_point3(root).y - root.y - bounds.support_min(projected);
            let lift = lift.min((ceiling - maximum).max(0.));
            matrix.w_axis.y += lift;
        }
    }
}

// The first matrix stores the blade's bind axis and the floor constraint.
// The other seven are the root and successive midrib transforms. The same
// small palette can drive the color pass, shadows and the offline checks.
pub(super) struct BladePose {
    part: usize,
    matrices: [Mat4; flex::LINKS + 2],
}

// Each support interval bounds a whole skinning link, including the portions
// of adjacent links which blend into it. Solve in the moving fan's frame.
impl Leaf {
    fn branch(&self, model: &Model) -> usize {
        let nodes = &model.rig.nodes;
        let mut index = model.parts[self.part].node;
        while nodes[index].parent >= 0 && nodes[index].name != "flutter" {
            index = nodes[index].parent as usize;
        }
        index
    }

    fn support(&self, model: &Model, normal: Vec3) -> (f32, [f32; flex::LINKS + 1]) {
        let axis = self.tip - self.root;
        let mut bounds = [f32::INFINITY; flex::LINKS + 1];
        for vertex in &model.parts[self.part].vertices {
            let point = Vec3::from_slice(vertex);
            let row = (point - self.root).dot(axis) * flex::LINKS as f32 / axis.length_squared();
            let j = (row as usize).min(flex::LINKS - 1);
            for bound in &mut bounds[j..=j + 1] {
                *bound = bound.min(normal.dot(point));
            }
        }
        let low = bounds.into_iter().fold(f32::INFINITY, f32::min);
        (low, bounds.map(|h| h - low))
    }

    fn travel(&self, pose: &BladePose, normal: Vec3, setback: &[f32]) -> f32 {
        let d = self.tip - self.root;
        let outward = Vec3::new(d.x, 0., d.z).normalize_or(Vec3::Z);
        let axes = [outward, Vec3::Y, Vec3::Y.cross(outward)];
        let mut travel = 0.0f32;
        for ((link, m), extra) in self
            .clearance
            .iter()
            .flat_map(|c| &c.links)
            .zip(&pose.matrices[1..])
            .zip(setback)
        {
            if link.min.x > link.max.x {
                continue;
            }
            let delta = *m - Mat4::IDENTITY;
            let projection = Vec3::from_array(axes.map(|v| delta.transform_vector3(v).dot(normal)));
            let shift = (m.transform_point3(self.root) - self.root).dot(normal);
            // The narrow petiole sets the closest rest distance. The outer
            // links have more room and can keep their full swing until then.
            travel = travel.max(-shift - link.support_min(projection) - extra);
        }
        travel
    }
}

fn absorb(pose: &mut BladePose, fraction: f32) {
    for matrix in &mut pose.matrices[2..] {
        *matrix = Mat4::IDENTITY * (1. - fraction) + *matrix * fraction;
    }
}

pub(super) fn resolve_contacts(model: &Model, globals: &[Mat4], poses: &mut [BladePose]) {
    for (i, a) in model.leaves.iter().enumerate() {
        if a.kind != Blade::Crown {
            continue;
        }
        for c in &a.contacts {
            let b = &model.leaves[c.other];
            let closing = a.travel(&poses[i], c.normal, &c.own)
                + b.travel(&poses[c.other], -c.normal, &c.neighbour);
            // Project both predicted bends up to first contact. Later pairs
            // can only shrink their inward travel, so one sweep suffices.
            let room = c.gap - 0.001;
            if closing > room {
                let fraction = room / closing;
                absorb(&mut poses[i], fraction);
                absorb(&mut poses[c.other], fraction);
            }
        }

        if model.id == "maracuja" && a.root.y < 1. {
            let joint = a.branch(model);
            let branch = &model.rig.nodes[joint];
            let body = globals[branch.parent as usize].inverse()
                * globals[joint]
                * Mat4::from_translation(-branch.position);
            // A tangent to the large fruit also encloses the lateral buds
            // and stalk. The coil rides the joint in front of the fan.
            let normal = Vec3::new(a.root.x.signum() * 0.6, 0., -1.);
            let local = body.transpose().mul_vec4(normal.extend(0.)).truncate();
            let clearance = body.transform_point3(a.root).dot(normal) - 0.451;
            for (direction, gap) in [(local, clearance), (-Vec3::Z, -a.root.z - 0.245)] {
                let travel = a.travel(&poses[i], direction, &[0.; flex::LINKS + 1]);
                if travel > gap {
                    absorb(&mut poses[i], gap.max(0.) / travel);
                }
            }
        }
    }
}

// The face and stalk share one exported surface. Keep the root collar
// planted and the whole crown rigid past the last petiole joint.
const TRAP_ROOT: f32 = 0.21;
const TRAP_NECK: f32 = 0.89;

pub(super) fn trap_section(bend: Mat4, height: f32) -> Mat4 {
    let w = smoothstep(TRAP_ROOT, TRAP_NECK, height);
    Mat4::IDENTITY * (1. - w) + bend * w
}

pub(super) fn trap_stem(model: &Model, body: usize, bend: Mat4, poses: &mut Vec<BladePose>) {
    let step = (TRAP_NECK - TRAP_ROOT) / flex::LINKS as f32;
    let mut matrices = [Mat4::IDENTITY; flex::LINKS + 2];
    matrices[0] = Mat4::from_cols(
        (Vec3::Y * TRAP_ROOT).extend(0.),
        (Vec3::Y / step).extend(0.),
        Vec4::ZERO,
        Vec4::W,
    );
    for (i, section) in matrices[1..].iter_mut().enumerate() {
        *section = trap_section(bend, TRAP_ROOT + i as f32 * step);
    }
    for (part, p) in model.parts.iter().enumerate() {
        let node = &model.rig.nodes[p.node];
        if node.parent == body as i32 && node.name.is_empty() {
            poses.push(BladePose { part, matrices });
        }
    }
    poses.sort_unstable_by_key(|pose| pose.part);
}

impl Pose {
    pub fn blade(&self, part: usize) -> Option<&[Mat4; flex::LINKS + 2]> {
        let i = self.blades.binary_search_by_key(&part, |b| b.part).ok()?;
        Some(&self.blades[i].matrices)
    }

    /// Reference positions for the geometry audit, without a GL context.
    pub fn points(&self, model: &Model, i: usize) -> Vec<Vec3> {
        let leaf = self.blade(i);
        self.fabric(i)
            .unwrap_or(&model.parts[i].vertices)
            .iter()
            .map(|v| {
                let point = Vec3::from_slice(v);
                let Some(palette) = leaf else { return point };
                let info = palette[0];
                let row = ((point - info.x_axis.truncate()).dot(info.y_axis.truncate()))
                    .clamp(0., flex::LINKS as f32);
                let j = (row as usize).min(flex::LINKS - 1);
                let p = palette[j + 1]
                    .transform_point3(point)
                    .lerp(palette[j + 2].transform_point3(point), row - j as f32);
                let seam = point.distance(info.x_axis.truncate());
                let floor = 0.014 + info.z_axis.w * smoothstep(0., 0.033, seam);
                p + info.z_axis.truncate() * (floor - info.w_axis.dot(p.extend(1.))).max(0.)
            })
            .collect()
    }
}

impl Leaf {
    pub(super) fn front_husk(&self) -> bool {
        self.kind == Blade::Sheath && self.tip.z > 0.2
    }

    // The returning toe can reach a neighbouring blade. Use its current
    // height under the blade, fading the contact out at either side.
    fn root_contact(&self, model: &Model, globals: &[Mat4], world: Mat4) -> f32 {
        let socket = world.transform_point3(self.root);
        let span = world.transform_vector3(self.tip - self.root);
        let edge = Vec3::new(span.x, 0., span.z);
        let axis = edge / edge.length_squared().max(1e-6);
        let mut floor = 0.014f32;
        for (node, matrix) in model.rig.nodes.iter().zip(globals) {
            if node.name != "root-fibre" {
                continue;
            }
            let toe = matrix.transform_point3(node.data.tip - node.position);
            let d = Vec3::new(toe.x - socket.x, 0., toe.z - socket.z);
            let side = (d - edge * d.dot(axis).clamp(0., 1.)).length();
            // Cover the wide middle and the thin edge of the leaf.
            let weight = 1. - smoothstep(0.24, 0.40, side);
            let support =
                toe.y.max(matrix.w_axis.y) + 0.018 * matrix.y_axis.truncate().length().min(1.);
            floor = floor.max(support * weight);
        }
        floor
    }

    pub(super) fn skin(&self, model: &Model, globals: &[Mat4], s: &State) -> BladePose {
        const N: usize = flex::LINKS;
        let part = &model.parts[self.part];
        let axis = self.tip - self.root;
        let length = axis.length();
        let dir = axis / length;
        let outward = Vec3::new(dir.x, 0., dir.z).normalize_or(Vec3::Z);
        let transverse = Vec3::Y.cross(outward);
        let air = s.sway.unwrap_or_default();
        let column = air.blade(outward, self.root);
        let mut matrices = [Mat4::IDENTITY; N + 2];
        let transforms = &mut matrices[1..];
        let mut pivot = self.root;
        let ground = self.kind == Blade::Skirt && self.root.y < BASAL_HEIGHT;
        let quiet = 1. - ease(s.dead);
        for i in 1..=N {
            let t = i as f32 / N as f32;
            let gust = column[i - 1];
            let force = air.direction(t);
            let pressure = force.dot(outward);
            let cross = force.dot(transverse);
            let bend = match self.kind {
                // The first section hugs the corn. Keep the entire bend
                // outward, including during a sudden change in travel.
                Blade::Sheath => (0.22 + 0.29 * gust + 0.20 * pressure).clamp(0., 0.59) * t * t,
                Blade::Skirt if ground => {
                    -(0.11 + 0.32 * gust + 0.17 * pressure + 0.15 * force.y).clamp(-0.14, 0.56) * t
                }
                Blade::Skirt => (0.16 * gust + 0.08 * pressure) * t * t,
                Blade::Crown | Blade::Mint => (0.25 * gust + 0.27 * pressure) * t,
                Blade::MintGround => {
                    -(0.11 + 0.32 * gust + 0.17 * pressure + 0.15 * force.y).clamp(-0.14, 0.56) * t
                }
            };
            let twist = (0.25 * gust + 0.12 * cross) * t * t;
            let lateral = match self.kind {
                Blade::Crown | Blade::Mint => 0.28,
                Blade::Skirt | Blade::MintGround => 0.13,
                Blade::Sheath => 0.09,
            } * (cross + 0.6 * gust)
                * t;
            let orientation = Quat::from_axis_angle(transverse, bend * quiet)
                * Quat::from_axis_angle(dir.cross(transverse).normalize(), lateral * quiet)
                * Quat::from_axis_angle(dir, twist * quiet);
            let tangent = orientation * dir;
            let prev = transforms[i - 1].transform_vector3(dir);
            pivot += (prev + tangent).normalize_or(dir) * (length / N as f32);
            let offset = pivot - orientation * (self.root + axis * t);
            transforms[i] = Mat4::from_rotation_translation(orientation, offset);
        }
        let world = globals[part.node];
        let floor = if ground {
            self.root_contact(model, globals, world)
        } else {
            0.014
        };
        if let Some(clearance) = &self.clearance {
            clearance.constrain(transforms, self.root, outward);
            if self.kind == Blade::MintGround || ground {
                clearance.clear_roots(
                    transforms,
                    self.root,
                    outward,
                    world,
                    if ground { floor } else { 0.17 },
                );
            }
        }
        let lift_axis = if ground {
            world.inverse().transform_vector3(Vec3::Y)
        } else {
            Vec3::ZERO
        };
        matrices[0] = Mat4::from_cols(
            self.root.extend(0.),
            (dir * (N as f32 / length)).extend(0.),
            lift_axis.extend(floor - 0.014),
            world.row(1),
        );
        BladePose {
            part: self.part,
            matrices,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The packed cast contains the actual rendered teeth, blade surfaces,
    // petioles and ridges. Audit triangle intersections with the posed rigid
    // anatomy; the tiny seam at the attachment is intentionally shared.
    #[test]
    fn mint_blades_clear_stalks_and_keep_their_petioles() {
        check_blades("hortela", 0..66, false);
        // The nurse's stalks curve around the apron. The tips must still
        // meet the same flexible leaves through gusts and Surge transitions.
        let mut nurse = actor("hortela");
        nurse.apply_costume();
        audit_blades(nurse, 0..66, false, false);
    }

    #[test]
    fn passionfruit_fans_clear_each_other_the_fruit_and_both_coils() {
        check_blades("maracuja", 0..40, true);
    }

    #[test]
    fn opposing_gusts_are_absorbed_only_at_contact() {
        let model = actor("maracuja");
        let (i, c) = model
            .leaves
            .iter()
            .enumerate()
            .filter(|(_, a)| a.root.y < 1.)
            .flat_map(|(i, a)| a.contacts.iter().map(move |c| (i, c)))
            .min_by(|(_, a), (_, b)| a.gap.total_cmp(&b.gap))
            .expect("fan has contacting blades");
        let rest: Vec<_> = model
            .rig
            .nodes
            .iter()
            .map(|n| Mat4::from_translation(n.position))
            .collect();
        let state = State {
            sway: Some(Sway::default()),
            ..State::default()
        };
        for strength in [0.002, 0.36] {
            let mut pose = model.pose(0., &state);
            let pair = [(i, c.normal), (c.other, -c.normal)];
            for (j, n) in pair {
                for (k, m) in pose.blades[j].matrices[1..].iter_mut().enumerate() {
                    *m = Mat4::from_translation(
                        -n * strength * (k as f32 / flex::LINKS as f32).powi(2),
                    );
                }
            }
            let separation = |p: &Pose| {
                pair.map(|(j, n)| {
                    p.points(&model, model.leaves[j].part)
                        .into_iter()
                        .map(|v| n.dot(v))
                        .fold(f32::INFINITY, f32::min)
                })
                .into_iter()
                .sum::<f32>()
            };
            let before = separation(&pose);
            resolve_contacts(&model, &rest, &mut pose.blades);
            if strength > 0.1 {
                assert!(before < 0. && separation(&pose) > 0.);
            } else {
                assert_eq!(before, separation(&pose));
            }
        }
    }

    #[test]
    fn lily_petals_clear_their_neighbours_in_wind_and_surge() {
        check_blades("lirio", [0, 1, 4, 9, 13, 19, 24, 27, 34, 37], true);
    }

    #[test]
    fn low_rosettes_clear_stalks_roots_and_neighbouring_blades() {
        for id in PLANT_IDS {
            // Mint has its own full audit. The bulb and the water lily
            // have fitted whorls around a fruit instead of ground leaves.
            if !matches!(id, "hortela" | "cebola" | "vitoria") {
                check_blades(id, [0, 2, 9, 13, 15, 22, 27, 32, 39, 44], false);
            }
        }
    }

    #[test]
    fn rooted_heads_clear_their_collars_during_retraction_and_aiming() {
        for id in ["dioneia", "milho"] {
            audit_blades(actor(id), 0..50, false, true);
        }
        // The trap's crown settles as Surge wears off, even while buried.
        audit_blades(
            actor("dioneia"),
            (50..125).filter(|frame| frame % 25 >= 20),
            false,
            true,
        );
    }

    fn check_blades(id: &str, frames: impl IntoIterator<Item = usize>, crown: bool) {
        audit_blades(actor(id), frames, crown, false)
    }

    fn audit_blades(
        model: Model,
        frames: impl IntoIterator<Item = usize>,
        crown: bool,
        rooted: bool,
    ) {
        use std::collections::HashMap;
        type Triangle = [Vec3; 3];
        fn cells(triangle: Triangle) -> impl Iterator<Item = (i32, i32, i32)> {
            let low = (triangle[0].min(triangle[1]).min(triangle[2]) / 0.10).floor();
            let high = (triangle[0].max(triangle[1]).max(triangle[2]) / 0.10).floor();
            (low.x as i32..=high.x as i32).flat_map(move |x| {
                (low.y as i32..=high.y as i32)
                    .flat_map(move |y| (low.z as i32..=high.z as i32).map(move |z| (x, y, z)))
            })
        }
        fn intersects(a: Triangle, b: Triangle, socket: Vec3, seam: f32) -> Option<f32> {
            let min = |t: Triangle| t[0].min(t[1]).min(t[2]);
            let max = |t: Triangle| t[0].max(t[1]).max(t[2]);
            if min(a).cmpgt(max(b)).any() || min(b).cmpgt(max(a)).any() {
                return None;
            }
            (0..3)
                .flat_map(|i| {
                    [
                        intersects_edge(a[i], a[(i + 1) % 3], b),
                        intersects_edge(b[i], b[(i + 1) % 3], a),
                    ]
                    .into_iter()
                    .flatten()
                })
                .map(|point| point.distance(socket))
                .find(|distance| *distance > seam)
        }

        let id = model.id.as_str();
        let protected = |leaf: &Leaf| {
            if crown {
                leaf.kind == Blade::Crown
                    && model.parts[leaf.part].surface == 1
                    && (id == "lirio" || leaf.root.y < 1.)
            } else {
                id == "hortela" || (leaf.kind == Blade::Skirt && leaf.root.y < BASAL_HEIGHT)
            }
        };
        assert!(
            model.leaves.iter().any(protected),
            "{id} missing protected blades"
        );
        let mut flex = FlexMotion::default();
        let mut minimum_clearance = f32::INFINITY;
        let mut furthest_tip_motion = 0.0f32;
        let mut resting_tips = vec![Vec3::ZERO; model.leaves.len()];
        for frame in frames {
            let time = frame as f32 * 0.117;
            let direction = Vec3::new((time * 2.1).sin(), 0., (time * 2.1).cos());
            let mut state = if rooted {
                State {
                    grounded_pose: (frame % 25) as f32 / 24.,
                    base_turn: time.sin() * 2.7,
                    turn: direction.x,
                    aim_pitch: direction.z * 0.7,
                    surge: [0., 1., 0.25, 0.50, 0.75][frame / 25],
                    ..Default::default()
                }
            } else if frame < 8 {
                State::default()
            } else {
                State {
                    movement: 1.,
                    running: 1.,
                    turn: direction.x,
                    strafe: direction.x,
                    forward: direction.z,
                    motion_lag: -direction * 0.8,
                    impulse: direction * 0.85,
                    windup: if frame % 2 == 0 { 1. } else { 0. },
                    attack: if frame % 2 == 1 { 0.7 } else { 0. },
                    aim_pitch: direction.z * 0.45,
                    aim_yaw: direction.x * 0.45,
                    phase: 2.3,
                    surge: if frame < 40 {
                        [0., 0.20, 0.55, 0.85, 1.][frame % 5]
                    } else {
                        [
                            0.075, 0.10, 0.125, 0.30, 0.325, 0.375, 0.40, 0.425, 0.50, 0.60, 0.65,
                            0.70, 0.75,
                        ][(frame - 40) % 13]
                    },
                    ..Default::default()
                }
            };
            if frame != 0 {
                state.sway = Some(flex.step(time, 0.117, time * 1.8, &state, 1.));
            } else {
                state.sway = Some(Sway::default());
            }
            let pose = model.pose(time, &state);
            let mut rigid = Vec::new();
            let mut grid: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
            let triangles = |part: usize| {
                let points = pose.points(&model, part);
                let matrix = pose.matrices[part];
                model.parts[part]
                    .indices
                    .chunks_exact(3)
                    .map(|t| {
                        [t[0], t[1], t[2]].map(|i| matrix.transform_point3(points[i as usize]))
                    })
                    .collect::<Vec<_>>()
            };
            for (i, part) in model.parts.iter().enumerate() {
                if (pose.blade(i).is_some()
                    && model.leaves.iter().any(|l| l.part == i && protected(l)))
                    || part.surge_root.is_some() && state.surge < 0.05
                    || pose.matrices[i].determinant().abs() < 1e-9
                {
                    continue;
                }
                for triangle in triangles(i) {
                    for cell in cells(triangle) {
                        grid.entry(cell).or_default().push(rigid.len());
                    }
                    rigid.push((i, triangle));
                }
            }
            for (index, leaf) in model.leaves.iter().enumerate() {
                let part = &model.parts[leaf.part];
                if !protected(leaf) || part.surge_root.is_some() && state.surge < 0.05 {
                    continue;
                }
                let points = pose.points(&model, leaf.part);
                let matrix = pose.matrices[leaf.part];
                let socket = matrix.transform_point3(leaf.root);
                let corolla = id == "lirio" && leaf.kind == Blade::Crown;
                assert!(
                    corolla
                        || rigid
                            .iter()
                            .any(|(part, triangle)| pose.blade(*part).is_none()
                                && triangle.iter().any(|p| p.distance(socket) < 0.006)),
                    "{id} petiole has no supporting stem at frame {frame}, blade {index}"
                );
                // The corolla radiates in XY. A horizontal cut would reject
                // the intentional curl of the upper petals behind the face.
                let span = leaf.tip - leaf.root;
                let outward = if corolla {
                    span.normalize()
                } else {
                    Vec3::new(span.x, 0., span.z).normalize()
                };
                let skin = pose.blade(leaf.part).unwrap();
                for (base, p) in part.vertices.iter().zip(&points) {
                    if Vec3::from_slice(base).distance(leaf.root) < 0.001 {
                        assert!(
                            p.distance(leaf.root) < 0.006,
                            "{id} petiole detached at frame {frame}, blade {index}"
                        );
                    }
                    // The guard is in the stalk's frame before the final
                    // ground projection. Check every vertex, not only tips.
                    let p = Vec3::from_slice(base);
                    let row = ((p - skin[0].x_axis.truncate()).dot(skin[0].y_axis.truncate()))
                        .clamp(0., flex::LINKS as f32);
                    let j = (row as usize).min(flex::LINKS - 1);
                    let bent = skin[j + 1]
                        .transform_point3(p)
                        .lerp(skin[j + 2].transform_point3(p), row - j as f32);
                    let clearance = outward.dot(bent - leaf.root) + 0.027;
                    minimum_clearance = minimum_clearance.min(clearance);
                    assert!(
                        clearance >= -0.002,
                        "{id} guard breached at frame {frame}, blade {index}: {clearance:.4}"
                    );
                }
                let tip = part
                    .vertices
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| {
                        (Vec3::from_slice(*v).distance_squared(leaf.tip) * 1e8) as u32
                    })
                    .unwrap()
                    .0;
                if part.surge_root.is_none() {
                    if frame == 0 {
                        resting_tips[index] = points[tip];
                    }
                    furthest_tip_motion =
                        furthest_tip_motion.max(points[tip].distance(resting_tips[index]));
                }
                let seam = if corolla {
                    // The broad petal starts inside the central corolla.
                    0.185
                } else if leaf.kind == Blade::Crown {
                    0.013
                } else if part.surge_root.is_some() {
                    0.025 * state.surge
                } else {
                    0.025
                };
                let blade_triangles = triangles(leaf.part);
                let mut seated = false;
                for &triangle in &blade_triangles {
                    for cell in cells(triangle) {
                        if let Some(candidates) = grid.get(&cell) {
                            for &i in candidates {
                                let pair = pose.blade(rigid[i].0).is_some();
                                let decoration = model.parts[rigid[i].0].node == part.node;
                                if corolla
                                    && !pair
                                    && intersects(triangle, rigid[i].1, socket, 0.).is_some()
                                {
                                    seated = true;
                                }
                                if decoration {
                                    continue;
                                }
                                let junction = if pair { 0. } else { seam };
                                if let Some(distance) =
                                    intersects(triangle, rigid[i].1, socket, junction)
                                {
                                    let bind = pose.matrices[rigid[i].0].inverse();
                                    let origin = rigid[i].1.map(|p| bind.transform_point3(p));
                                    panic!(
                                        "{id} blade {index} crosses geometry at frame {frame}, surge {:.2}, intersection {:.3}m from petiole (part {}, {origin:?})",
                                        state.surge, distance, rigid[i].0,
                                    );
                                }
                            }
                        }
                    }
                }
                assert!(
                    !corolla || seated,
                    "petal {index} detached at frame {frame}"
                );
                // Earlier blades now participate in the same narrow-phase
                // test. Their separate petioles never share a seam.
                for triangle in blade_triangles {
                    for cell in cells(triangle) {
                        grid.entry(cell).or_default().push(rigid.len());
                    }
                    rigid.push((leaf.part, triangle));
                }
            }
        }
        println!("{id} half-space reserve {minimum_clearance:.4} m; leaf-tip excursion {furthest_tip_motion:.4} m");
        assert!(
            furthest_tip_motion > 0.045,
            "{id} motion {furthest_tip_motion}"
        );
    }

    #[test]
    fn each_plant_has_blades_that_flex_in_a_standing_breeze() {
        for id in PLANT_IDS {
            let model = actor(id);
            // The ear of corn uses outward-only hinges on its husks.
            assert!(
                model.leaves.iter().all(|leaf| leaf.clearance.is_some()
                    || (id == "milho" && leaf.kind == Blade::Sheath)),
                "{id} missing leaf constraint"
            );
            let mut flex = FlexMotion::default();
            let mut lo = vec![Vec3::splat(f32::MAX); model.leaves.len()];
            let mut hi = vec![Vec3::splat(f32::MIN); model.leaves.len()];
            let mut motion = 0f32;
            for i in 1..=75 {
                let t = i as f32 / 30.;
                let mut s = State::default();
                s.sway = Some(flex.step(t, 1. / 30., 0., &s, 1.));
                // Lock the main pose to exclude stepping, turns and breathing.
                let pose = model.pose(0., &s);
                for (j, leaf) in model.leaves.iter().enumerate() {
                    let p = &model.parts[leaf.part];
                    let cloth = pose.points(&model, leaf.part);
                    let tip = p
                        .vertices
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, v)| {
                            (Vec3::from_slice(*v).distance_squared(leaf.tip) * 1e7) as u32
                        })
                        .unwrap()
                        .0;
                    let point = cloth[tip];
                    lo[j] = lo[j].min(point);
                    hi[j] = hi[j].max(point);
                    motion = motion.max((hi[j] - lo[j]).length());
                    if i == 75 {
                        for (base, v) in p.vertices.iter().zip(cloth) {
                            if Vec3::from_slice(base).distance(leaf.root) < 0.001 {
                                assert!(v.distance(leaf.root) < 0.002, "{id} detached");
                            }
                        }
                    }
                }
            }
            println!("{id} tip travel {motion:.4}");
            assert!(motion > 0.018, "{id} has no independent tip movement");
        }
    }
}
