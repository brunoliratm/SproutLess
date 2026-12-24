//! Ability staging over the original articulated skeleton and equipment.
use super::*;

pub(super) struct AbilityFrame {
    pub frame: AttackFrame,
    pub weight: f32,
    pub crouch: f32,
}

fn envelope(progress: f32, arrive: f32, leave: f32) -> f32 {
    smoothstep(0., arrive, progress) * (1. - smoothstep(leave, 1., progress))
}

pub(super) fn ability_frame(id: &str, state: &State) -> Option<AbilityFrame> {
    let (phase, p) = state.ability_pose?;
    let p = p.clamp(0., 1.);
    let frame = AttackFrame::new;
    let (frame, weight, crouch) = match (id, phase) {
        ("ferreiro", "forge_prepare" | "forge_rush" | "forge_recover") => {
            // The helmet ducks behind the free right forearm. The left glove
            // is sculpted with the hammer: keep the hammer on that side and
            // let the entire lever follow the shoulder and elbow.
            let guard = frame(
                [0.10, -0.16, -0.06],
                [0.23, 0.12, 0.04],
                -0.045,
                [-0.87, -0.20, -0.23, -1.43],
                [-1.38, -0.15, -0.49, -0.60],
            );
            let drive = frame(
                [0.28, -0.08, -0.06],
                [0.10, 0.10, 0.035],
                -0.026,
                [-0.82, -0.16, -0.25, -1.24],
                [-0.93, -0.09, -0.44, -0.72],
            );
            let brake = frame(
                [-0.20, 0.14, 0.025],
                [-0.07, -0.09, -0.04],
                0.018,
                [-0.46, 0.08, 0.26, -0.70],
                [-0.90, 0.15, -0.42, -0.48],
            );
            match phase {
                "forge_prepare" => (guard, smoothstep(0., 0.88, p), 0.09),
                "forge_rush" => (guard.lerp(drive, smoothstep(0., 0.25, p)), 1., 0.09),
                _ => (
                    drive.lerp(brake, smoothstep(0., 0.30, p)),
                    1. - smoothstep(0.27, 1., p),
                    0.09 + 0.035 * envelope(p, 0.24, 0.42),
                ),
            }
        }
        ("cuspidor", "sludge_slide") => {
            // Lower the pelvis into the contact while the original leg IK
            // follows the shoes. Legs never inherit the upper body's tilt.
            let slide = frame(
                [-0.21, 0.06, -0.08],
                [0.10, -0.05, 0.045],
                0.015,
                [-0.31, 0.13, 0.23, -1.11],
                [-0.82, -0.12, -0.45, -0.61],
            );
            (slide, envelope(p, 0.18, 0.66), 0.18)
        }
        ("cuspidor", "sludge_drink") => {
            // The actual bottle is fixed to rightFore. Raise its cap towards
            // the mouth and tip the head back a little while the left hand
            // stays available for balance.
            let raise = frame(
                [-0.12, -0.14, -0.045],
                [-0.10, 0.23, -0.075],
                0.018,
                [-1.15, -0.22, -0.25, -1.25],
                [-0.30, 0.04, -0.34, -0.61],
            );
            let sip = frame(
                [-0.19, -0.18, -0.035],
                [-0.27, 0.23, -0.075],
                0.018,
                [-1.24, -0.24, -0.27, -1.43],
                [-0.30, 0.04, -0.34, -0.61],
            );
            (
                raise.lerp(sip, envelope(p, 0.43, 0.66)),
                envelope(p, 0.30, 0.70),
                0.025,
            )
        }
        ("marujo", "undertow" | "undertow_reverse") => {
            let side = if phase == "undertow_reverse" { -1. } else { 1. };
            let sweep = -side + 2. * side * smoothstep(0.22, 0.61, p);
            // Sweep the actual anchor with its right grip; the raised free
            // arm follows the angular momentum without swapping hands.
            let sweep = frame(
                [0.11, 0.36 * sweep, -0.07 * sweep],
                [0.025, -0.14 * sweep, 0.04],
                0.01,
                [-1.23, 0.36 * sweep, 0.33, -0.48],
                [-0.44, 0.18 * sweep, -0.35, -0.65],
            );
            (sweep, envelope(p, 0.20, 0.64), 0.045)
        }
        ("medico", "medic_inject") => {
            let inject = frame(
                [0.06, -0.13, 0.02],
                [0.06, 0.04, 0.0],
                0.0,
                [-0.84, 0.06, 0.29, -0.77],
                [-0.72, -0.10, -0.44, -1.12],
            );
            (inject, envelope(p, 0.22, 0.64), 0.015)
        }
        ("cartografo", "compass_beacon") => {
            let sight = frame(
                [0.035, -0.03, 0.02],
                [0.08, -0.07, 0.03],
                0.012,
                [-0.94, -0.05, 0.28, -0.88],
                [-0.78, 0.06, -0.35, -0.96],
            );
            (sight, envelope(p, 0.26, 0.67), 0.025)
        }
        ("ninja", "ninja_prepare" | "ninja_rush" | "ninja_recover") => {
            // Open the shoulders on the draw, close the forward cutting arm
            // through the dash and keep both blades outside the torso.
            let ready = frame(
                [0.14, 0.40, -0.09],
                [-0.08, -0.32, 0.02],
                0.008,
                [-0.56, 0.19, 0.69, -1.10],
                [-0.92, -0.09, -0.53, -0.64],
            );
            let slash = frame(
                [0.31, -0.42, 0.06],
                [-0.07, 0.29, -0.025],
                0.052,
                [-1.47, -0.16, 0.36, -0.28],
                [-0.36, 0.10, -0.45, -0.86],
            );
            match phase {
                "ninja_prepare" => (ready, smoothstep(0., 0.9, p), 0.08),
                "ninja_rush" => (ready.lerp(slash, smoothstep(0., 0.28, p)), 1., 0.085),
                _ => (slash, 1. - smoothstep(0.10, 1., p), 0.045),
            }
        }
        _ => return None,
    };
    Some(AbilityFrame {
        frame,
        // Reduce the amplitude of the gesture, retaining the readable pose.
        weight: weight * if state.reduced_motion { 0.6 } else { 1. },
        crouch,
    })
}

pub(super) fn weapon_adjust(id: &str, state: &State, local: Mat4) -> Mat4 {
    let Some(action) = ability_frame(id, state) else {
        return local;
    };
    let a = action.weight * (1. - ease(state.dead));
    // Adjust the root on the screen's lower edge. A hammer's arm uses the
    // very same root, so its wrist remains attached to the held handle.
    let (shift, cant) = match id {
        "ferreiro" => (
            Vec3::new(0.035, -0.045, -0.06),
            Vec3::new(0.10, -0.06, 0.05),
        ),
        "cuspidor" => (
            Vec3::new(0.045, -0.035, -0.055),
            Vec3::new(-0.04, 0.07, 0.10),
        ),
        "marujo" => (
            Vec3::new(0.035, -0.025, -0.04),
            Vec3::new(0.10, action.frame.torso.y * 0.24, 0.06),
        ),
        "medico" => (
            Vec3::new(0.038, -0.026, -0.045),
            Vec3::new(-0.04, 0.06, 0.035),
        ),
        "cartografo" => (
            Vec3::new(0.025, 0.028, -0.055),
            Vec3::new(0.035, 0.05, -0.08),
        ),
        _ => return local,
    };
    Mat4::from_translation(shift * a)
        * local
        * Mat4::from_quat(rotation(cant.x * a, cant.y * a, cant.z * a))
}

// The receiver of the world model has its spear welded into the same
// rightFore material as the guide. The separation plane follows the actual
// sculpture at the brass collar, as in the studio's detachable diver.
fn used_vertices(part: &Part, indices: Vec<u32>) -> Part {
    let mut map = vec![u32::MAX; part.vertices.len()];
    let mut result = Part {
        vertices: Vec::new(),
        indices: Vec::with_capacity(indices.len()),
        surface: part.surface,
        node: part.node,
        surge_root: None,
        surge_accent: part.surge_accent,
    };
    for old in indices {
        let slot = &mut map[old as usize];
        if *slot == u32::MAX {
            *slot = result.vertices.len() as u32;
            result.vertices.push(part.vertices[old as usize]);
        }
        result.indices.push(*slot);
    }
    result
}

pub(super) fn prepare_harpoon(model: &mut Model) {
    if model.id != "mergulhador" {
        return;
    }
    if matches!(model.rig.kind, Kind::Undead) {
        // The FPS spear already has its own bone; its muzzle jewel must go
        // with it, leaving the complete launcher and both gripping hands.
        for (i, part) in model.parts.iter().enumerate() {
            let node = &model.rig.nodes[part.node];
            if node.parent >= 0
                && matches!(
                    model.rig.nodes[node.parent as usize].name.as_str(),
                    "harpoon" | "weapon-charge"
                )
            {
                model.detachable_harpoon.push(i);
            }
        }
        return;
    }
    if !matches!(model.rig.kind, Kind::Zombie) {
        return;
    }
    let mut detached = Vec::new();
    for part in &mut model.parts {
        if part.surge_root.is_some() || model.rig.nodes[part.node].name != "rightFore" {
            continue;
        }
        let (mut rail, mut spear) = (Vec::new(), Vec::new());
        for tri in part.indices.chunks_exact(3) {
            if tri.iter().any(|&i| part.vertices[i as usize][2] >= 0.54) {
                spear.extend_from_slice(tri);
            } else {
                rail.extend_from_slice(tri);
            }
        }
        if !spear.is_empty() {
            detached.push(used_vertices(part, spear));
            *part = used_vertices(part, rail);
        }
    }
    model.detachable_harpoon = (model.parts.len()..model.parts.len() + detached.len()).collect();
    model.parts.extend(detached);
}

pub(super) fn detached_emitter(
    model: &Model,
    globals: &[Mat4],
    state: &State,
) -> Option<[Vec3; 2]> {
    if model.id != "mergulhador" || !state.detached_harpoon {
        return None;
    }
    let (mount, point) = match model.rig.kind {
        Kind::Zombie => ("rightFore", Vec3::new(-0.003, -0.16, 0.524)),
        Kind::Undead => ("body", Vec3::new(0., 0.094, -0.625)),
        _ => return None,
    };
    let i = model.rig.nodes.iter().position(|n| n.name == mount)?;
    Some([globals[i].transform_point3(point); 2])
}

pub(super) fn popcorn_glow(id: &str, time: f32, state: &State) -> f32 {
    if id != "milho" || state.dead > 0. {
        return 0.;
    }
    let load = ease(state.pop_load);
    let release = ease(state.pop_burst);
    let beat = if state.reduced_motion {
        1.
    } else {
        1. - 0.12 * (time * 8.).sin().powi(2) * load
    };
    (load * beat).max(release)
}

pub(super) fn popcorn_surface(model: &Model, part: usize, amount: f32) -> Option<(Vec3, Vec3)> {
    if model.id != "milho" || amount <= 0. {
        return None;
    }
    let p = model.parts.get(part)?;
    if p.surface != 2 || p.vertices.len() < 5000 || p.surge_root.is_some() {
        return None;
    }
    let parent = usize::try_from(model.rig.nodes[p.node].parent).ok()?;
    if !matches!(
        model.rig.nodes[parent].name.as_str(),
        "plant-body" | "weapon-body"
    ) {
        return None;
    }
    let a = amount.clamp(0., 1.);
    Some((
        Vec3::ONE.lerp(Vec3::new(1.16, 1.1, 0.98), a),
        Vec3::new(0.32, 0.13, 0.022) * a,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joint(model: &Model, name: &str) -> usize {
        model
            .parts
            .iter()
            .position(|p| model.rig.nodes[p.node].name == name)
            .unwrap()
    }

    #[test]
    fn forge_lifts_the_free_guard_and_blends_continuously_into_recovery() {
        let model = actor("ferreiro");
        let base = State::default();
        let sample = |phase, progress, reduced_motion| {
            model.pose(
                0.3,
                &State {
                    ability_pose: Some((phase, progress)),
                    reduced_motion,
                    ..base
                },
            )
        };
        let idle = model.pose(0.3, &base);
        let prepared = sample("forge_prepare", 1., false);
        let drive = sample("forge_rush", 0.55, false);
        let brake = sample("forge_recover", 0.30, false);
        let gentle = sample("forge_prepare", 1., true);
        assert_eq!(prepared.matrices, sample("forge_rush", 0., false).matrices);
        assert_eq!(idle.matrices, sample("forge_recover", 1., false).matrices);
        let hand = |p: &Pose| {
            p.matrices[joint(&model, "rightFore")].transform_point3(Vec3::new(0., -0.25, 0.08))
        };
        assert!(hand(&prepared).y > hand(&idle).y + 0.16);
        assert!(hand(&gentle).distance(hand(&idle)) < hand(&prepared).distance(hand(&idle)));
        assert_ne!(prepared.matrices, drive.matrices);
        assert_ne!(drive.matrices, brake.matrices);
        assert!(brake.matrices.iter().all(|m| m.is_finite()));
    }

    #[test]
    fn sludge_pose_crouches_without_moving_anchored_shoes_and_lifts_the_bottle() {
        let model = actor("cuspidor");
        let base = State::default();
        let contacts = model.ground_feet(0.0, &base).unwrap();
        let base = State {
            ankles: contacts.map(|foot| Some(foot.position)),
            ..base
        };
        let idle = model.pose(0.0, &base);
        let slide = model.pose(
            0.,
            &State {
                ability_pose: Some(("sludge_slide", 0.5)),
                ..base
            },
        );
        let drink = model.pose(
            0.,
            &State {
                ability_pose: Some(("sludge_drink", 0.5)),
                ..base
            },
        );
        let origin = |p: &Pose, name| p.matrices[joint(&model, name)].transform_point3(Vec3::ZERO);
        assert!(origin(&slide, "body").y < origin(&idle, "body").y - 0.10);
        for foot in ["legRFoot", "legLFoot"] {
            assert!(origin(&idle, foot).distance(origin(&slide, foot)) < 0.025);
        }
        let bottle = |p: &Pose| {
            p.matrices[joint(&model, "rightFore")].transform_point3(Vec3::new(0.028, -0.08, 0.24))
        };
        assert!(bottle(&drink).y > bottle(&idle).y + 0.15);
        assert!(drink.matrices.iter().all(|m| m.is_finite()));
    }

    #[test]
    fn sailor_uses_the_same_anchor_hand_in_either_sweep_direction() {
        let model = actor("marujo");
        let sample = |phase| {
            model.pose(
                0.2,
                &State {
                    ability_pose: Some((phase, 0.59)),
                    ..Default::default()
                },
            )
        };
        let left = sample("undertow");
        let right = sample("undertow_reverse");
        let forearm = joint(&model, "rightFore");
        assert_ne!(left.matrices[forearm], right.matrices[forearm]);
        assert!(
            (left.matrices[forearm].x_axis.length() - right.matrices[forearm].x_axis.length())
                .abs()
                < 0.0001
        );
    }

    #[test]
    fn tether_detaches_the_loaded_spear_while_the_launcher_and_emitter_remain() {
        for model in [actor("mergulhador"), weapon("mergulhador").unwrap()] {
            let state = State {
                skill: 0.72,
                ..Default::default()
            };
            let loaded = model.pose(0., &state);
            let detached = State {
                detached_harpoon: true,
                ..state
            };
            let firing = model.pose(0., &detached);
            assert!(!model.detachable_harpoon.is_empty());
            for (i, m) in firing.matrices.iter().enumerate() {
                if model.detachable_harpoon.contains(&i) {
                    assert!(m.x_axis.length_squared() < 0.000001);
                    assert!(loaded.matrices[i].x_axis.length_squared() > 0.001);
                } else {
                    assert_eq!(*m, loaded.matrices[i]);
                }
            }
            let rail = match model.rig.kind {
                Kind::Zombie => joint(&model, "rightFore"),
                Kind::Undead => model
                    .parts
                    .iter()
                    .position(|p| {
                        let n = &model.rig.nodes[p.node];
                        n.parent >= 0 && model.rig.nodes[n.parent as usize].name == "body"
                    })
                    .unwrap(),
                _ => unreachable!(),
            };
            let mount = match model.rig.kind {
                Kind::Zombie => Vec3::new(-0.003, -0.16, 0.524),
                _ => Vec3::new(0., 0.094, -0.625),
            };
            assert!(
                firing
                    .muzzle
                    .distance(firing.matrices[rail].transform_point3(mount))
                    < 0.0001
            );
            assert!(firing.muzzle.distance(loaded.muzzle) > 0.10);
            assert_eq!(model.pose(0., &state).matrices, loaded.matrices);
        }
    }

    #[test]
    fn popcorn_glow_stays_on_the_existing_kernel_meshes() {
        for model in [actor("milho"), weapon("milho").unwrap()] {
            let idle = model.pose(0., &State::default());
            assert_eq!(idle.popcorn_glow, 0.);
            let loaded = model.pose(
                0.,
                &State {
                    pop_load: 1.,
                    ..Default::default()
                },
            );
            let burst = model.pose(
                0.,
                &State {
                    pop_burst: 1.,
                    ..Default::default()
                },
            );
            assert!(loaded.popcorn_glow > 0.9 && burst.popcorn_glow > 0.9);
            let kernels: Vec<_> = model
                .parts
                .iter()
                .enumerate()
                .filter(|(i, _)| model.popcorn_surface(*i, loaded.popcorn_glow).is_some())
                .collect();
            assert_eq!(kernels.len(), 1);
            assert_eq!(kernels[0].1.surface, 2);
        }
        assert_eq!(
            actor("cacau")
                .pose(
                    0.,
                    &State {
                        pop_load: 1.,
                        ..Default::default()
                    }
                )
                .popcorn_glow,
            0.
        );
    }
}
