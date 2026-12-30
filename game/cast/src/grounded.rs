//! Hinges for rooted actions. The base is counter-rotated relative to the
//! actor's live facing so only the ear tracks the crosshair.
use super::{Mat4, Node, Quat, State, Vec3, PI};

const BURROW: f32 = 1.46;

// The crown leans back from the jaw hinge. Bring the same rosette around
// its oval footprint only after the folded spines have passed the sockets.
// The longer Surge spines need that clearance even when fully buried.
fn settle(t: f32, surge: f32) -> f32 {
    super::smoothstep(0.85, 1., t) * (1. - surge)
}

fn collar_scale(t: f32, surge: f32) -> Vec3 {
    // Open a path for the wider lobes before they reach ground level.
    let spread = super::smoothstep(0., 0.46, t);
    let open = super::smoothstep(0.16, 0.45, t) * (1. - super::smoothstep(0.80, 1., t));
    let claws = (0.50 * spread + 0.48 * open) * surge;
    let clearance = Vec3::new(
        1. + 1.40 * spread + 0.96 * open + claws,
        1.,
        1. + 1.62 * spread + 0.74 * open + claws,
    );
    clearance.lerp(Vec3::new(2.13, 1., 1.75), settle(t, surge))
}

pub(super) fn pose(node: &Node, state: &State, corn: bool, local: Mat4) -> Mat4 {
    let t = state.grounded_pose;
    match node.name.as_str() {
        "plant-base" | "plant-body" => {
            let delta = state.base_turn;
            let yaw = if t >= 1. { delta } else { delta.sin().atan2(delta.cos()) * t };
            let lock = Quat::from_rotation_y(yaw);
            if node.name == "plant-base" {
                return Mat4::from_quat(lock) * local;
            }
            let (s, r, p) = local.to_scale_rotation_translation();
            let sink = if corn { 0. } else { -BURROW };
            Mat4::from_scale_rotation_translation(
                s.lerp(Vec3::ONE, t),
                lock * r.slerp(Quat::IDENTITY, t),
                p.lerp(Vec3::Y * sink, t),
            )
        }
        "trap-jaw" => {
            // Fold the spines against the valves to slip through the leaf ring.
            let fold = super::smoothstep(0.15, 0.53, t);
            let width = 1. - (0.09 + 0.13 * state.surge) * fold;
            local * Mat4::from_scale(Vec3::new(width, 1., width))
        }
        "trap-collar" => {
            // Keep the sockets seated just above the roots as the head sinks.
            Mat4::from_translation(Vec3::new(0., (BURROW - 0.05) * t, -0.31 * settle(t, state.surge)))
                * Mat4::from_scale(collar_scale(t, state.surge))
                * local
        }
        "rosette-leaf" => {
            let hinge = node.position;
            let radial = hinge.with_y(0.).normalize_or_zero();
            // Lay the back blades over the roots and cup the sides of the face.
            let lift = if corn {
                -0.09 * t
            } else {
                (0.21 - 0.30 * radial.z) * settle(t, state.surge)
            };
            // Undo the stretch at the petiole tip to keep the blade's length.
            let scale = if corn { Vec3::ONE } else { collar_scale(t, state.surge).recip() };
            Mat4::from_translation(hinge)
                * Mat4::from_scale(scale)
                * Mat4::from_quat(Quat::from_axis_angle(radial.cross(Vec3::Y), lift))
                * Mat4::from_translation(-hinge)
                * local
        }
        "corn-head" => {
            let delta = state.base_turn;
            let yaw = if t >= 1. { delta } else { delta.sin().atan2(delta.cos()) * t };
            let pitch = state.aim_pitch.clamp(-0.31, 1.16);
            let pivot = Vec3::new(0.015, 0.65, 0.);
            let recoil = t * if state.reduced_motion { 0. } else { 0.065 * state.attack.powi(3) };
            let jack = 0.08 * state.surge + (-pitch).max(0.) * 0.27;
            let tip = Vec3::new(0., 0.73 + jack, -0.16 - recoil);
            // The ear is naturally tilted a little to its right.
            let roll = (0.09_f32 - pivot.x).atan2(1.95 - pivot.y);
            let turn = Quat::from_rotation_y(state.aim_yaw * t)
                * Quat::from_rotation_x((PI * 0.5 - pitch) * t)
                * Quat::from_rotation_z(roll * t);
            Mat4::from_rotation_y(-yaw)
                * Mat4::from_translation(pivot.lerp(tip, t))
                * Mat4::from_quat(turn)
                * Mat4::from_translation(-pivot)
                * local
        }
        "shot-nozzle-center" if corn => {
            // Rotate the opening up the ear as the cob pitches forward.
            let tip = Vec3::new(0.09, 1.95 + 0.25 * state.surge, 0.);
            let (scale, _, pos) = local.to_scale_rotation_translation();
            Mat4::from_scale_rotation_translation(
                scale.lerp(Vec3::splat(1.8), t),
                Quat::from_rotation_x(-PI * 0.5 * t),
                pos.lerp(tip, t),
            )
        }
        _ => local,
    }
}

#[test]
fn buried_trap_has_a_low_fan_at_the_back_of_the_crown() {
    let model = super::actor("dioneia");
    let nodes = &model.rig.nodes;
    let parent = |i: usize| usize::try_from(nodes[i].parent).ok();
    for surge in [0., 1.] {
        let state = State {
            grounded_pose: 1.,
            surge,
            ..Default::default()
        };
        let pose = model.pose(0., &state);
        let mut sides = [false; 2];
        for (i, part) in model.parts.iter().enumerate() {
            let Some(hinge) = parent(part.node).and_then(parent) else {
                continue;
            };
            if nodes[hinge].name != "rosette-leaf" {
                continue;
            }
            for p in pose.points(&model, i) {
                let p = pose.matrices[i].transform_point3(p);
                if p.z > 0.28 && p.y < 0.16 && p.x.abs() > 0.30 {
                    sides[usize::from(p.x > 0.)] = true;
                }
            }
        }
        assert_eq!(sides, [true, true], "bare rear edge in surge {surge}");
    }
}
