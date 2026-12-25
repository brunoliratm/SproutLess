//! First-person twin knives and world grips for playable undead.
use super::{
    archer_motion, gait_angle, matrix, rotation, smoothstep, Mat4, Model, Quat, State, Vec3,
};

// Both fists stay on guard. Only the lead knife sweeps through the centre,
// the other draws back and counterbalances the lunge.
pub(super) fn knives(time: f32, state: &State, left: bool) -> Mat4 {
    let t = match state.ability_pose {
        Some(("ninja_prepare", p)) => 0.60 * p,
        Some(("ninja_rush", p)) => 0.60 + 0.67 * p,
        Some(("ninja_recover", p)) => 1.27 + 0.73 * p,
        _ => state.swing,
    };
    let side = if left { -1. } else { 1. };
    let active = left == (state.attack_side < 0.);
    let draw = smoothstep(0., 0.6, t) * (1. - smoothstep(0.6, 0.94, t));
    let hit = smoothstep(0.53, 1., t) * (1. - smoothstep(1., 1.51, t));
    let follow = smoothstep(0.98, 1.31, t) * (1. - smoothstep(1.31, 2., t));
    let beat = gait_angle(time, state, 8. + 3. * state.sprint);
    let step = state.movement * beat.sin() * side;
    let breath = (2.7 * time + state.phase + side * 0.46).sin();
    let guard = state.aim * (1. - draw.max(hit).max(follow));
    let mut hand = Vec3::new(
        side * (0.341 + 0.017 * step - 0.025 * guard) + 0.05 * state.sway_x,
        -0.285 + 0.016 * step + 0.007 * breath + 0.010 * guard
            - 0.046 * state.sprint
            - 0.040 * state.landing
            + 0.035 * state.sway_y,
        -0.675 + 0.028 * step - 0.027 * guard,
    );
    let mut wrist = Vec3::new(
        0.065 + 0.011 * breath - 0.09 * state.sprint,
        0.19 + 0.025 * step,
        0.06 + 0.042 * step + 0.085 * guard,
    );
    if active {
        hand.x += side * (0.052 * draw - 0.15 * hit - 0.205 * follow);
        hand.y += 0.029 * draw - 0.027 * hit - 0.146 * follow;
        hand.z += 0.075 * draw - 0.22 * hit - 0.075 * follow;
        wrist += Vec3::new(
            0.14 * draw - 0.30 * hit - 0.08 * follow,
            -0.25 * draw + 0.29 * hit + 0.48 * follow,
            -0.42 * draw + 0.78 * hit + 0.34 * follow,
        );
    } else {
        hand += Vec3::new(
            side * (0.042 * hit - 0.016 * draw),
            0.008 * draw - 0.025 * hit,
            0.06 * hit,
        );
        wrist.z += 0.12 * draw - 0.15 * hit;
    }
    matrix(
        hand,
        rotation(wrist.x, side * wrist.y, side * wrist.z),
        Vec3::splat(0.83),
    )
}

#[derive(Clone, Debug)]
pub(super) struct Grip {
    pub(super) mount: usize,
    rig: usize,
    torso: usize,
    right: [usize; 3],
    left: Option<[usize; 3]>,
    trigger: Vec3,
    support: Vec3,
}

impl Grip {
    pub(super) fn find(model: &Model) -> Option<Self> {
        let nodes = &model.rig.nodes;
        let find = |name| nodes.iter().position(|n| n.name == name);
        let mount = find("npc-weapon")?;
        let index = |name| find(name).expect("complete gun rig");
        let left = find("leftGrip").map(|w| [index("left"), index("leftFore"), w]);
        Some(Self {
            mount,
            rig: index("rig"),
            torso: index("upper"),
            right: [index("right"), index("rightFore"), index("rightGrip")],
            left,
            trigger: nodes[index("trigger-wrist")].position,
            support: left.map_or(Vec3::ZERO, |_| nodes[index("support-wrist")].position),
        })
    }

    // Both palms were sculpted around the same grip as in the viewmodel. Move
    // the receiver first, then solve the original jacket bones to both cuffs.
    pub(super) fn pose(&self, model: &Model, s: &State, globals: &mut [Mat4]) {
        let upper = globals[self.torso];
        let inv = upper.inverse();
        let (charge, raise, recoil) = archer_motion(s);
        let lean = (inv * globals[self.right[1]])
            .transform_point3(model.rig.nodes[self.right[2]].position);
        let idle = if self.left.is_some() { 0.072 } else { 0.265 };
        let mut anchor = Vec3::new(
            idle + 0.025 * (lean.x - 0.32),
            -0.190 + 0.060 * (lean.y + 0.36) + 0.093 * raise,
            0.232 + 0.060 * (lean.z - 0.36) + 0.030 * charge - 0.016 * recoil,
        );
        let kick = smoothstep(0.12, 0.80, s.attack) * (1. - smoothstep(0.8, 1., s.attack));
        let carry = rotation(0.24, -0.25, -0.12);
        let aimed = Quat::from_rotation_y(s.aim_yaw.clamp(-0.45, 0.45))
            * Quat::from_rotation_x(-s.aim_pitch.clamp(-0.65, 0.65) - 0.09 * kick);
        let chest = (globals[self.rig].inverse() * upper)
            .to_scale_rotation_translation()
            .1
            .normalize();
        let mut turn = carry.slerp(chest.inverse() * aimed, raise);
        if let Some(("sludge_drink", progress)) = s.ability_pose {
            let drink = smoothstep(0., 0.30, progress) * (1. - smoothstep(0.70, 1., progress));
            // The valve sits on the rear collar of the tank. Lift it to
            // chin height before clamping the wrists to their reach.
            anchor = anchor.lerp(Vec3::new(0.038, 0.515, 0.357), drink);
            turn = turn.slerp(rotation(0.42, -0.12, 0.12), drink);
        }
        let origin = |i: usize| inv.transform_point3(globals[i].w_axis.truncate());
        let reach = |[_, e, w]: [usize; 3]| {
            model.rig.nodes[e].position.length() + model.rig.nodes[w].position.length() - 0.006
        };
        // A short stock shifts inside the shoulder triangle at high or low
        // elevations. Limit the whole weapon, keeping both palms in contact.
        for _ in 0..2 {
            for (arm, point) in [(Some(self.right), self.trigger), (self.left, self.support)] {
                if let Some(arm) = arm {
                    let delta = anchor + turn * point - origin(arm[0]);
                    anchor += delta.clamp_length_max(reach(arm)) - delta;
                }
            }
        }
        let local = matrix(anchor, turn, Vec3::ONE);
        globals[self.mount] = upper * local;
        for (i, node) in model.rig.nodes.iter().enumerate().skip(self.mount + 1) {
            if node.parent < self.mount as i32 {
                break;
            }
            let scaled = if node.name == "held-keg" && s.ranged {
                (1. - smoothstep(0.06, 0.38, s.attack)).max(0.0001)
            } else {
                1.
            };
            globals[i] = globals[node.parent as usize]
                * matrix(node.position, Quat::IDENTITY, Vec3::splat(scaled));
        }
        model.archer_arm(
            globals,
            upper,
            self.right,
            local.transform_point3(self.trigger),
            turn,
            Vec3::new(0.89, -1., -0.72),
        );
        if let Some(left) = self.left {
            model.archer_arm(
                globals,
                upper,
                left,
                local.transform_point3(self.support),
                turn,
                Vec3::new(-0.8, -1., -0.28),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{actor, weapon};

    #[test]
    fn paired_blades_guard_both_flanks_and_alternate_the_lunge() {
        for id in ["ninja", "pitaya"] {
            let model = weapon(id).unwrap();
            let blade = |parent| {
                model
                    .parts
                    .iter()
                    .position(|part| {
                        model.rig.nodes[part.node].parent == parent && part.surge_root.is_none()
                    })
                    .unwrap()
            };
            let left = model
                .rig
                .nodes
                .iter()
                .position(|node| node.name == format!("{id}-left"))
                .unwrap();
            let blades = [(blade(0), 1.), (blade(left as i32), -1.)];
            let tip = model.rig.nodes[model.rig.muzzle.unwrap()].position;
            for side in [-1., 1.] {
                let pose = |swing| {
                    model.pose(
                        0.,
                        &State {
                            attack_side: side,
                            swing,
                            ..Default::default()
                        },
                    )
                };
                let guard = pose(0.);
                let impact = pose(1.);
                for (i, sign) in blades {
                    let point = Vec3::new(sign * tip.x, tip.y, tip.z);
                    let ready = guard.matrices[i].transform_point3(point);
                    assert!(
                        ready.x * sign > 0.16 && ready.y.abs() < 0.35,
                        "{id} {ready:?}"
                    );
                    let reach = impact.matrices[i].transform_point3(point);
                    assert_eq!(reach.z < ready.z - 0.075, side == sign);
                    assert!(pose(2.).matrices[i].abs_diff_eq(guard.matrices[i], 0.0001));
                }
            }
        }
    }

    #[test]
    fn wrists_follow_the_grips_and_muzzles_follow_the_sightline() {
        for id in [
            "cuspidor",
            "mergulhador",
            "geada",
            "bomba",
            "apicultor",
            "medico",
            "cartografo",
        ] {
            let model = actor(id);
            let grip = model.grip.as_ref().unwrap();
            let joint = |name| {
                model
                    .parts
                    .iter()
                    .position(|p| model.rig.nodes[p.node].name == name)
                    .unwrap()
            };
            for (pitch, yaw) in [(0., 0.), (-0.5, 0.3), (0.5, -0.3)] {
                let pose = model.pose(
                    0.43,
                    &State {
                        ranged: true,
                        windup: 1.,
                        aim_pitch: pitch,
                        aim_yaw: yaw,
                        movement: 0.7,
                        ..Default::default()
                    },
                );
                let body = pose.matrices[joint("npc-receiver")];
                for (arm, point, name) in [
                    (Some(grip.right), grip.trigger, "rightFore"),
                    (grip.left, grip.support, "leftFore"),
                ] {
                    let Some(arm) = arm else { continue };
                    let end = pose.matrices[joint(name)]
                        .transform_point3(model.rig.nodes[arm[2]].position);
                    let gap = body.transform_point3(point).distance(end);
                    assert!(gap < 0.01, "{id} {name} {pitch}/{yaw}: {gap}");
                }
                let aim = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch);
                let axis = body.z_axis.truncate().normalize();
                assert!(axis.dot(aim * Vec3::Z) > 0.999, "{id} {axis:?}");
                for emitter in pose.emitters {
                    let local = body.inverse().transform_point3(emitter);
                    assert!((local.z - model.rig.nodes[grip.mount].data.tip.z).abs() < 0.001);
                }
            }
        }
    }
}
