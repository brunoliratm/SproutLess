//! Collision constraints in the local space of an animated character.
use super::{Mat4, Model, Vec3};

// Cache the back of the jacket (or the backpack) before GPU upload
// discards its vertices. No mesh scans in the frame loop.
#[derive(Clone, Debug)]
pub(super) struct BackMount {
    part: usize,
    depth: f32,
    raised: f32,
}

impl BackMount {
    pub(super) fn find(model: &Model) -> Option<Self> {
        if !matches!(model.rig.kind, super::Kind::Zombie) {
            return None;
        }
        let body = model.rig.nodes.iter().position(|n| n.name == "body")?;
        let part = model
            .parts
            .iter()
            .position(|p| p.node == body && p.surge_root.is_none())?;
        let mut depth = 0_f32;
        let mut raised = 0_f32;
        for p in model.parts.iter().filter(|p| p.node == body) {
            for v in &p.vertices {
                if v[0].abs() > 0.155 || (v[1] - 1.06).abs() > 0.16 {
                    continue;
                }
                if p.surge_root.is_some() {
                    raised = raised.min(v[2]);
                } else {
                    depth = depth.min(v[2]);
                }
            }
        }
        (depth < 0.).then_some(Self {
            part,
            depth,
            raised: raised.min(depth),
        })
    }
}

impl Model {
    pub fn hive_mount(&self, pose: &super::Pose) -> Option<Mat4> {
        let b = self.back.as_ref()?;
        let z = b.depth + (b.raised - b.depth) * pose.surge;
        Some(pose.matrices[b.part] * Mat4::from_translation(Vec3::new(0., 1.06, z)))
    }
}

// Support planes of the jacket and headgear. These normals live in the
// corresponding bone's frame, so the clearance follows nods and torso twist.
const NORMALS: [Vec3; 27] = [
    Vec3::Z,
    Vec3::X,
    Vec3::NEG_X,
    Vec3::Y,
    Vec3::NEG_Y,
    Vec3::NEG_Z,
    Vec3::new(0.707, 0.707, 0.),
    Vec3::new(-0.707, 0.707, 0.),
    Vec3::new(0.707, -0.707, 0.),
    Vec3::new(-0.707, -0.707, 0.),
    Vec3::new(0.577, 0.577, 0.577),
    Vec3::new(-0.577, 0.577, 0.577),
    Vec3::new(0.408, 0.816, 0.408),
    Vec3::new(-0.408, 0.816, 0.408),
    Vec3::new(0.408, -0.816, 0.408),
    Vec3::new(-0.408, -0.816, 0.408),
    Vec3::new(0., 0.707, -0.707),
    Vec3::new(0.5, 0., 0.866),
    Vec3::new(-0.5, 0., 0.866),
    Vec3::new(0.866, 0., 0.5),
    Vec3::new(-0.866, 0., 0.5),
    Vec3::new(0., -0.707, 0.707),
    Vec3::new(0., 0.707, 0.707),
    Vec3::new(0.707, 0., -0.707),
    Vec3::new(-0.707, 0., -0.707),
    Vec3::new(0.577, -0.577, 0.577),
    Vec3::new(-0.577, -0.577, 0.577),
];

#[derive(Clone, Debug)]
struct Shell {
    node: usize,
    base: [f32; NORMALS.len()],
    extra: [f32; NORMALS.len()],
}

// Split long props into short local boxes. A single box spanning scope, grip
// and stock would leave a visible gap at the shoulder when the muzzle rises.
#[derive(Clone, Debug)]
pub(super) struct Bounds(Vec<(Vec3, Vec3)>);

impl Bounds {
    pub(super) fn new(model: &Model, node: usize) -> Self {
        let mut slices = [(Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)); 100];
        for part in model.parts.iter().filter(|p| p.node == node) {
            for v in &part.vertices {
                let p = Vec3::from_slice(v);
                let i = ((p.z + 0.29) * 9.) as usize;
                let j = ((p.y + 0.7) * 10.) as usize;
                let (min, max) = &mut slices[i.min(9) * 10 + j.min(9)];
                *min = min.min(p);
                *max = max.max(p);
            }
        }
        Self(
            slices
                .into_iter()
                .filter(|(lo, hi)| lo.x <= hi.x)
                .map(|(lo, hi)| ((lo + hi) * 0.5, (hi - lo) * 0.5))
                .collect(),
        )
    }
}

#[derive(Clone, Debug)]
pub(super) struct Torso(Vec<Shell>);

impl Torso {
    pub(super) fn new(model: &Model) -> Self {
        let mut shells = Vec::new();
        for name in ["body", "head"] {
            let node = model.rig.nodes.iter().position(|n| n.name == name).unwrap();
            // Fit the belt, the jacket, the shoulder pads, the chin and the
            // headgear separately. A wide brim is not a wide chin.
            let cuts: &[f32] = if name == "head" {
                &[0.06]
            } else {
                &[0.77, 1.24]
            };
            let start = shells.len();
            shells.resize(
                start + cuts.len() + 1,
                Shell {
                    node,
                    base: [f32::MIN; NORMALS.len()],
                    extra: [f32::MIN; NORMALS.len()],
                },
            );
            for part in model.parts.iter().filter(|p| p.node == node) {
                for vertex in &part.vertices {
                    let p = Vec3::from_slice(vertex);
                    for i in cuts.partition_point(|y| *y < p.y - 0.025)
                        ..=cuts.partition_point(|y| *y < p.y + 0.025)
                    {
                        let shell = &mut shells[start + i];
                        let shape = if part.surge_root.is_some() {
                            &mut shell.extra
                        } else {
                            &mut shell.base
                        };
                        for (support, normal) in shape.iter_mut().zip(NORMALS) {
                            *support = support.max(p.dot(normal));
                        }
                    }
                }
            }
        }
        for shell in &mut shells {
            for i in 0..NORMALS.len() {
                shell.extra[i] = (shell.extra[i] - shell.base[i]).max(0.);
            }
        }
        Self(shells)
    }

    // Position-based unilateral contact. Translate the whole prop, including
    // its sockets, just enough for a separating plane on each body segment.
    pub(super) fn clearance(
        &self,
        globals: &[Mat4],
        prop: Mat4,
        bounds: &Bounds,
        axis: Vec3,
        surge: f32,
    ) -> f32 {
        let mut offset: f32 = 0.;
        let mut node = usize::MAX;
        let mut local = Mat4::IDENTITY;
        let mut displacement = Vec3::ZERO;
        for shell in &self.0 {
            if shell.node != node {
                node = shell.node;
                let inv = globals[node].inverse();
                local = inv * prop;
                displacement = inv.transform_vector3(axis);
            }
            let scale = local.transpose();
            for (center, radius) in &bounds.0 {
                let p = local.transform_point3(*center);
                let mut correction = f32::MAX;
                for (i, normal) in NORMALS.iter().enumerate() {
                    let projected = scale.transform_vector3(*normal);
                    let front = shell.base[i] + shell.extra[i] * surge;
                    let gap = front + 0.008 - normal.dot(p) + projected.abs().dot(*radius);
                    if gap <= 0. {
                        correction = 0.;
                        break;
                    }
                    let speed = normal.dot(displacement);
                    if speed >= 0.001 {
                        correction = correction.min(gap / speed);
                        if correction <= offset {
                            break;
                        }
                    }
                }
                if correction < f32::MAX {
                    offset = offset.max(correction);
                }
            }
        }
        offset
    }
}

#[derive(Clone, Debug)]
struct Arm {
    upper: usize,
    fore: usize,
    wrist: Option<usize>,
    children: std::ops::Range<usize>,
    outward: Vec3,
    bounds: Bounds,
}

#[derive(Clone, Debug)]
pub(super) struct Contacts {
    pub(super) body: Torso,
    upper: usize,
    arms: [Arm; 2],
}

impl Contacts {
    pub(super) fn find(model: &Model) -> Option<Self> {
        // The archer already solves the bowstring and both hands together
        // with a dedicated chin/shoulder clearance and fixed bone lengths.
        if !matches!(model.rig.kind, super::Kind::Zombie) || model.id == "arqueiro" {
            return None;
        }
        let nodes = &model.rig.nodes;
        let index = |name: &str| nodes.iter().position(|n| n.name == name);
        let arms =
            [("left", "leftFore", -1.), ("right", "rightFore", 1.)].map(|(arm, name, sign)| {
                let fore = index(name).unwrap();
                let wrist = nodes.iter().position(|n| {
                    n.parent == fore as i32
                        && matches!(
                            n.name.as_str(),
                            "rightGrip" | "leftGrip" | "rightHand" | "leftHand"
                        )
                });
                let end = (fore + 1..nodes.len())
                    .find(|&i| nodes[i].parent < fore as i32)
                    .unwrap_or(nodes.len());
                let forward = match (model.id.as_str(), arm) {
                    ("escudo", "left") => 2.4,
                    ("almirante" | "faroleiro", _) => 0.68,
                    ("matriarca", _) => 1.1,
                    _ if wrist.is_some() => 1.28,
                    ("ferreiro", "right") => 0.82,
                    _ => 0.48,
                };
                Arm {
                    upper: index(arm).unwrap(),
                    fore,
                    wrist,
                    children: fore + 1..end,
                    bounds: Bounds::new(model, fore),
                    outward: Vec3::new(sign, 0., forward).normalize(),
                }
            });
        Some(Self {
            arms,
            body: Torso::new(model),
            upper: index("upper").unwrap(),
        })
    }

    // Project the elbow away from the animated jacket and face, and refit
    // the sleeve along its length. A locked hand stays attached to its grip.
    pub(super) fn solve(&self, globals: &mut [Mat4], surge: f32) {
        let upper = globals[self.upper];
        for arm in &self.arms {
            let axis = upper.transform_vector3(arm.outward);
            let hand = arm.wrist.map(|w| globals[w].w_axis.truncate());
            let initial = globals[arm.fore].w_axis.truncate();
            let socket = globals[arm.upper].w_axis.truncate();
            let rest = socket.distance(initial);
            let mut joint = initial;
            for _ in 0..if hand.is_some() { 3 } else { 1 } {
                let dist =
                    self.body
                        .clearance(globals, globals[arm.fore], &arm.bounds, axis, surge);
                if dist <= 0.0001 {
                    break;
                }
                // Project the elbow into the reach of the shoulder. Never
                // extend the arm straight out just to clear a wide brim.
                let reach = if hand.is_some() { 1.32 } else { 1.37 };
                let mut next =
                    socket + (joint + axis * dist - socket).clamp_length_max(rest * reach);
                if let Some(end) = hand {
                    next = end + (next - end).clamp_length_max(end.distance(initial) * 1.3);
                }
                if let Some(end) = hand {
                    retarget(&mut globals[arm.fore], joint, end, next, end);
                } else {
                    globals[arm.fore].w_axis = next.extend(1.);
                }
                joint = next;
            }
            if initial == joint {
                continue;
            }
            // Follow long reaches with a small clavicle rotation.
            let reach = joint - socket;
            let advance = (reach.length() - rest).clamp(0., rest * 0.24);
            let shoulder = socket + reach.normalize_or_zero() * advance;
            retarget(&mut globals[arm.upper], socket, initial, shoulder, joint);
            if hand.is_none() {
                for i in arm.children.clone() {
                    globals[i].w_axis += (joint - initial).extend(0.);
                }
            }
        }
    }
}

// Rotate about the socket, stretching only along the bone, never across
// the cuff. Keep the artist's authored twist and both endpoint positions.
fn retarget(bone: &mut Mat4, start: Vec3, end: Vec3, a: Vec3, b: Vec3) {
    let from = end - start;
    let to = b - a;
    let Some(src) = from.try_normalize() else {
        return;
    };
    let Some(dst) = to.try_normalize() else {
        return;
    };
    let rot = super::Quat::from_rotation_arc(src, dst);
    let stretch = dst * (to.length() / from.length() - 1.);
    for axis in [&mut bone.x_axis, &mut bone.y_axis, &mut bone.z_axis] {
        let v = axis.truncate();
        *axis = (rot * v + stretch * src.dot(v)).extend(0.);
    }
    bone.w_axis = a.extend(1.);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{actor, intersects_edge, Pose, State};
    use std::collections::HashMap;

    type Triangle = [Vec3; 3];

    fn cells([a, b, c]: Triangle) -> impl Iterator<Item = (i32, i32, i32)> {
        let cell = |p: Vec3| (p * 12.).floor().as_ivec3();
        let min = cell(a.min(b).min(c));
        let max = cell(a.max(b).max(c));
        (min.x..=max.x).flat_map(move |x| {
            (min.y..=max.y).flat_map(move |y| (min.z..=max.z).map(move |z| (x, y, z)))
        })
    }

    // Independent of the runtime proxies. Check the actual skinned prop against
    // the jacket, headgear and face, including exposed triangles of the surge.
    fn interference<'a>(
        model: &'a Model,
        pose: &Pose,
        targets: &[&str],
    ) -> Option<(&'a str, Vec3)> {
        let mut grid = HashMap::<_, Vec<(&str, Triangle)>>::new();
        for check in [false, true] {
            for (index, part) in model.parts.iter().enumerate() {
                let name = model.rig.nodes[part.node].name.as_str();
                if if check {
                    !targets.contains(&name)
                } else {
                    !matches!(name, "head" | "body")
                } {
                    continue;
                }
                let mat = pose.matrices[index];
                if mat.determinant().abs() < 1e-8 {
                    continue;
                }
                let points = part
                    .vertices
                    .iter()
                    .map(|v| mat.transform_point3(Vec3::from_slice(v)))
                    .collect::<Vec<_>>();
                for tri in part.indices.chunks_exact(3) {
                    let a = [tri[0], tri[1], tri[2]].map(|i| points[i as usize]);
                    for key in cells(a) {
                        if !check {
                            grid.entry(key).or_default().push((name, a));
                        } else if let Some(tris) = grid.get(&key) {
                            for &(node, b) in tris {
                                for k in 0..3 {
                                    if let Some(hit) = intersects_edge(a[k], a[(k + 1) % 3], b)
                                        .or_else(|| intersects_edge(b[k], b[(k + 1) % 3], a))
                                    {
                                        return Some((node, hit));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        None
    }

    fn outfits(
        ids: impl IntoIterator<Item = &'static str>,
    ) -> impl Iterator<Item = (&'static str, Model)> {
        ids.into_iter().flat_map(|id| {
            let original = actor(id);
            let dressed = crate::UNDEAD_WEAPON_IDS.contains(&id).then(|| {
                let mut model = original.clone();
                model.apply_costume();
                (id, model)
            });
            std::iter::once((id, original)).chain(dressed)
        })
    }

    #[test]
    fn bow_limbs_and_string_clear_the_costume() {
        for (_, model) in outfits(["arqueiro"]) {
            check_bow(model);
        }
    }

    fn check_bow(model: Model) {
        let mut errors = std::collections::BTreeMap::new();
        for pitch in [-0.65, 0., 0.65] {
            for yaw in [-0.45, 0., 0.45] {
                for i in 0..=21 {
                    let windup = if i <= 12 {
                        i as f32 / 28.
                    } else if i == 13 {
                        1.
                    } else {
                        0.
                    };
                    let attack = if i > 13 {
                        1. - (i - 14) as f32 / 8.
                    } else {
                        0.
                    };
                    let state = State {
                        windup,
                        attack,
                        aim_pitch: pitch,
                        aim_yaw: yaw,
                        gait: i as f32 * 0.45,
                        movement: 0.8,
                        running: 0.5,
                        surge: if i % 2 == 0 { 0. } else { 1. },
                        ..Default::default()
                    };
                    let pose = model.pose(0.23, &state);
                    if let Some((node, p)) = interference(
                        &model,
                        &pose,
                        &[
                            "npc-bow",
                            "npc-bow-upper",
                            "npc-bow-lower",
                            "npc-string-upper",
                            "npc-string-lower",
                            "npc-arrow",
                        ],
                    ) {
                        let e = errors
                            .entry((node, (pitch * 100.) as i32, (yaw * 100.) as i32))
                            .or_insert((Vec::new(), p));
                        e.0.push(i);
                    }
                }
            }
        }
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn all_zombie_forearms_clear_face_and_jacket_across_actions() {
        for (id, model) in outfits(crate::ZOMBIE_IDS) {
            for i in 0..32 {
                let state = State {
                    movement: if (1..=4).contains(&i) { 1. } else { 0. },
                    running: if i >= 3 && i <= 4 { 1. } else { 0. },
                    gait: if i == 2 || i == 4 { 3.16 } else { 0.29 },
                    ranged: model.grip.is_some()
                        || matches!(
                            id,
                            "faroleiro"
                                | "maquinista"
                                | "almirante"
                                | "arqueiro"
                                | "roqueiro"
                                | "mineiro"
                                | "matriarca"
                                | "ilusionista"
                        ),
                    windup: match i {
                        5 | 10 => 0.15,
                        6 | 9 | 11 | 12 => 1.,
                        _ => 0.,
                    },
                    attack: match i {
                        7 | 13 => 0.85,
                        8 | 14 => 0.4,
                        _ => 0.,
                    },
                    attack_side: if i > 9 { -1. } else { 1. },
                    aim_pitch: if i == 11 {
                        -0.65
                    } else if i == 12 {
                        0.65
                    } else {
                        0.
                    },
                    aim_yaw: if i == 11 {
                        0.45
                    } else if i == 12 {
                        -0.45
                    } else {
                        0.
                    },
                    surge: if i > 8 { 1. } else { 0. },
                    ..Default::default()
                };
                let run = |phase: f32| State {
                    movement: 1.,
                    running: 1.,
                    gait: phase,
                    forward: 1.,
                    step_length: 0.76,
                    ..state
                };
                let state = match i {
                    15..=18 => State {
                        special: (i as f32 - 14.) / 4.,
                        ..run(i as f32)
                    },
                    19..=20 => State {
                        boss_melee: true,
                        combo_step: 1,
                        ranged: false,
                        attack: if i == 19 { 0.84 } else { 0.42 },
                        ..run(1.4)
                    },
                    21..=22 => State {
                        shield_lift: if id == "ferreiro" {
                            if i == 21 {
                                0.5
                            } else {
                                1.
                            }
                        } else {
                            0.
                        },
                        strafe: -0.8,
                        turn: 0.7,
                        ..run(0.8)
                    },
                    23 => State {
                        jump: 0.85,
                        ..run(0.)
                    },
                    24 => State {
                        landing: 1.,
                        ..run(1.25)
                    },
                    25 => State {
                        attack: 0.85,
                        strafe: 0.8,
                        aim_pitch: 0.53,
                        aim_yaw: -0.41,
                        ..run(1.2)
                    },
                    26 => State {
                        windup: 0.82,
                        strafe: -0.8,
                        aim_pitch: -0.53,
                        aim_yaw: 0.41,
                        ..run(3.9)
                    },
                    27 => State {
                        windup: 1.,
                        forward: -1.,
                        aim_pitch: 0.62,
                        aim_yaw: 0.44,
                        ..run(2.)
                    },
                    28 => State {
                        windup: 0.9,
                        forward: -1.,
                        aim_pitch: -0.62,
                        aim_yaw: -0.44,
                        ..run(5.2)
                    },
                    29 => State {
                        hurt: 1.,
                        impulse: Vec3::new(-0.6, 0., -0.7),
                        ..run(4.7)
                    },
                    30 => State {
                        hurt: 0.6,
                        impulse: Vec3::new(0.6, 0., 0.7),
                        ..run(0.2)
                    },
                    31 => State {
                        surge: 0.,
                        ..run(5.3)
                    },
                    _ => state,
                };
                let pose = model.pose(0.427 + i as f32 * 0.8, &state);
                for (j, k) in ["leftFore", "rightFore"].into_iter().enumerate() {
                    let joint = |s: &str| {
                        model
                            .parts
                            .iter()
                            .position(|p| {
                                model.rig.nodes[p.node].name == s && p.surge_root.is_none()
                            })
                            .unwrap()
                    };
                    let m = pose.matrices[joint(k)];
                    let scale = pose.matrices[joint("body")].x_axis.truncate().length();
                    let shoulder = pose.matrices[joint(if j == 0 { "left" } else { "right" })];
                    let high = shoulder.y_axis.truncate().length() / scale;
                    let low = m.y_axis.truncate().length() / scale;
                    assert!(
                        high < 1.70 && low < 1.70,
                        "{id} {k} stretched {high:.2}/{low:.2} at {i}"
                    );
                    if let Some((node, hit)) = interference(&model, &pose, &[k]) {
                        panic!("{id} {k} crosses {node} at {hit:?}, frame {i}");
                    }
                }
            }
        }
    }

    #[test]
    fn hive_mount_rests_on_the_animated_costume_after_upload() {
        for (id, mut model) in outfits(crate::UNDEAD_WEAPON_IDS) {
            let b = model.back.clone().unwrap();
            let node = model.parts[b.part].node;
            let jacket = model
                .parts
                .iter()
                .filter(|p| p.node == node && p.surge_root.is_none())
                .flat_map(|p| p.vertices.iter().map(|v| Vec3::from_slice(v)))
                .collect::<Vec<_>>();
            for part in &mut model.parts {
                part.vertices.clear();
            }
            for k in 0..5 {
                let pose = model.pose(
                    0.21,
                    &State {
                        movement: 1.,
                        gait: k as f32,
                        windup: k as f32 / 4.,
                        ..Default::default()
                    },
                );
                let local = pose.matrices[b.part].inverse() * model.hive_mount(&pose).unwrap();
                let contact = local.w_axis.truncate();
                assert!(local.z_axis.truncate().dot(Vec3::Z) > 0.999);
                assert!(
                    jacket.iter().all(|p| (p.x - contact.x).abs() > 0.155
                        || (p.y - contact.y).abs() > 0.16
                        || p.z + 0.001 >= contact.z),
                    "{id}: hive embedded in the back of the jacket at {contact:?}"
                );
                assert!(
                    jacket.iter().any(|p| (p.z - contact.z).abs() < 0.001
                        && (p.x - contact.x).abs() < 0.16
                        && (p.y - contact.y).abs() < 0.17),
                    "{id}: {contact:?}"
                );
            }
        }
    }

    #[test]
    fn guns_clear_both_jacket_and_face() {
        for (id, model) in outfits([
            "mergulhador",
            "bomba",
            "medico",
            "cuspidor",
            "geada",
            "apicultor",
            "cartografo",
        ]) {
            for (i, (raise, pitch, yaw)) in [
                (0., 0., 0.),
                (0.16, 0.32, 0.),
                (1., 0., 0.),
                (1., 0.65, -0.45),
                (1., -0.65, 0.45),
                (1., 0.65, 0.45),
                (1., -0.65, -0.45),
                (0., 0., 0.),
            ]
            .into_iter()
            .enumerate()
            {
                let state = State {
                    movement: if i == 0 { 0. } else { 0.9 },
                    ranged: true,
                    windup: raise,
                    aim_pitch: pitch,
                    aim_yaw: yaw,
                    surge: if i >= 4 { 1. } else { 0. },
                    ability_pose: if i == 7 && id == "cuspidor" {
                        Some(("sludge_drink", 0.5))
                    } else {
                        None
                    },
                    ..Default::default()
                };
                let pose = model.pose(i as f32 * 0.52, &state);
                if let Some((part, hit)) =
                    interference(&model, &pose, &["npc-receiver", "npc-harpoon", "held-keg"])
                {
                    panic!("{id} gun crosses {part} at {hit:?}, frame {i}");
                }
            }
        }
    }
}
