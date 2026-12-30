//! First-person twin knives and world grips for playable undead.
use super::contacts::{Bounds, Torso};
use super::{
    archer_motion, ease, gait_angle, matrix, rotation, smoothstep, Mat4, Model, Quat, State, Vec3,
};

// Keep the lead knife below the reticle as the arm extends. The other
// hand draws back to counterbalance the lunge.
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
        -0.352 + 0.016 * step + 0.007 * breath + 0.010 * guard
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
        // Drive the fist along the blade. The follow-through pulls the
        // elbow back without dropping the tip below the other wrist.
        hand.x += side * (0.042 * draw - 0.106 * hit - 0.115 * follow);
        hand.y += -0.018 * draw - 0.033 * hit - 0.043 * follow;
        hand.z += 0.089 * draw - 0.307 * hit - 0.142 * follow;
        wrist += Vec3::new(
            0.055 * draw - 0.154 * hit - 0.102 * follow,
            -0.172 * draw + 0.12 * hit + 0.31 * follow,
            -0.20 * draw + 0.53 * hit + 0.28 * follow,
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
    receiver: Bounds,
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
            receiver: Bounds::new(model, index("npc-receiver")),
            rig: index("rig"),
            torso: index("upper"),
            right: [index("right"), index("rightFore"), index("rightGrip")],
            left,
            trigger: nodes[index("trigger-wrist")].position,
            support: left.map_or(Vec3::ZERO, |_| nodes[index("support-wrist")].position),
        })
    }

    pub(super) fn two_handed(&self) -> bool {
        self.left.is_some()
    }

    pub(super) fn trigger_side(&self) -> f32 {
        self.trigger.x.signum()
    }

    // Both palms were sculpted around the same grip as in the viewmodel. Move
    // the receiver first, then solve the original jacket bones to both cuffs.
    pub(super) fn pose(&self, model: &Model, s: &State, globals: &mut [Mat4], body: &Torso) {
        let upper = globals[self.torso];
        let inv = upper.inverse();
        let (charge, mut raise, recoil) = archer_motion(s);
        let diver = model.id == "mergulhador";
        if diver {
            // The scope is held up between shots while the player aims.
            raise = raise.max(s.aim * (1. - s.dead));
        }
        // The original rig names its arms by their side of the portrait.
        // On a +Z actor the trigger of a right-handed rifle is on local -X.
        let side = self.trigger_side();
        let (main, off) = if side < 0. {
            (self.left.expect("two-handed rifle"), Some(self.right))
        } else {
            (self.right, self.left)
        };
        let lean = (inv * globals[main[1]]).transform_point3(model.rig.nodes[main[2]].position);
        let shoulder = model.rig.nodes[main[0]].position;
        let two_handed = self.left.is_some();
        let mut anchor = shoulder + Vec3::new(
            if two_handed { -shoulder.x + 0.015 * side } else { 0.052 },
            -0.171 + 0.080 * (lean.y - shoulder.y + 0.36) + 0.103 * raise,
            0.332 + 0.060 * (lean.z - 0.36) + 0.032 * charge - 0.016 * recoil,
        );
        let kick = smoothstep(0.12, 0.80, s.attack) * (1. - smoothstep(0.8, 1., s.attack));
        let carry = if two_handed {
            rotation(0.20, -0.79 * side, -0.08 * side)
        } else {
            rotation(0.24, -0.15, -0.08)
        };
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
            // chin height before fitting the sleeves to both wrists.
            anchor = anchor.lerp(Vec3::new(0.038, 0.561, 0.412), drink);
            turn = turn.slerp(rotation(0.42, -0.12, 0.12), drink);
        }
        // Keep the same proportions and grasp as the first-person weapon.
        // The two-handed models were sculpted for a much closer camera.
        let size = Vec3::splat(if two_handed {0.69} else {0.85});
        let mut local = matrix(anchor,turn,size);
        local.w_axis.z += body.clearance(globals,upper*local,&self.receiver,upper.z_axis.truncate(),s.surge);
        // Leave room for the trigger hand behind the long sleeve cuffs.
        local.w_axis.z += match model.id.as_str() {
            "medico" => 0.036,
            "bomba" => 0.016,
            "cuspidor" => 0.023,
            _ => 0.,
        };
        globals[self.mount] = upper * local;
        for (i, node) in model.rig.nodes.iter().enumerate().skip(self.mount + 1) {
            if node.parent < self.mount as i32 {
                break;
            }
            let scaled = match node.name.as_str() {
                "held-keg" if s.ranged => 1. - smoothstep(0.06, 0.38, s.attack),
                "form-base" => 1. - ease(s.form),
                "form-1" => ease(s.form),
                _ => 1.,
            }
            .max(0.0001);
            globals[i] = globals[node.parent as usize]
                * matrix(node.position, Quat::IDENTITY, Vec3::splat(scaled));
        }
        model.archer_arm(
            globals,
            upper,
            main,
            local.transform_point3(self.trigger),
            turn,
            Vec3::new(1.23 * side, -0.76, -0.40),
        );
        if let Some(arm) = off {
            model.archer_arm(
                globals,
                upper,
                arm,
                local.transform_point3(self.support),
                turn,
                Vec3::new(-1.13 * side, -0.82, -0.18),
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
                if id == "ninja" && side == sign {
                    let drawn = pose(0.6).matrices[i].transform_point3(point);
                    assert!(drawn.z - reach.z > 0.25, "{drawn:?} → {reach:?}");
                    for t in 0..=20 {
                        let tip = pose(t as f32 * 0.1).matrices[i].transform_point3(point);
                        assert!((tip.y - ready.y).abs() < 0.15, "{t} {ready:?} → {tip:?}");
                    }
                }
                    assert!(pose(2.).matrices[i].abs_diff_eq(guard.matrices[i], 0.0001));
                }
            }
        }
    }

    #[test]
    fn kuro_thrusts_forward_with_the_leading_knife() {
        let model = actor("ninja");
        for (name, side) in [("rightFore", 1.), ("leftFore", -1.)] {
            // The point is the furthest part along the forearm in bind space.
            let (i, tip) = model.parts.iter().enumerate()
                .filter(|(_, p)| model.rig.nodes[p.node].name == name && p.surge_root.is_none())
                .flat_map(|(i, p)| p.vertices.iter().map(move |v| (i, Vec3::from_slice(v))))
                .min_by(|a, b| a.1.y.total_cmp(&b.1.y)).unwrap();
            for ranged in [true, false] {
                for surge in [0., 1.] {
                    let point = |attack_side, windup, attack| {
                        model.pose(0., &State {
                            attack_side, windup, attack, ranged, surge, ..Default::default()
                        }).matrices[i].transform_point3(tip)
                    };
                    let guard = point(side, 0., 0.);
                    let ready = point(side, 0.43, 0.);
                    let hit = point(side, 0., 1.);
                    let backup = point(-side, 0., 1.);
                    assert!(hit.z > ready.z + 0.45 && hit.z > guard.z + 0.20, "{name} {ready:?} {hit:?}");
                    assert!(hit.z > backup.z + 0.25 && hit.x.abs() < 0.25, "{name} {backup:?} {hit:?}");
                    assert!((ready.y - hit.y).abs() < 0.22 && hit.y > 0.88, "{name} {hit:?}");
                    for k in 1..=10 {
                        let t = k as f32 / 10.;
                        assert!((point(side, t, 0.).y - guard.y).abs() < 0.24);
                        assert!((point(side, 0., t).y - guard.y).abs() < 0.24);
                    }
                }
            }
        }
    }

    #[test]
    fn steam_grip_stays_under_the_hand_and_the_muzzles_are_separate() {
        for (model, world) in [
            (weapon("maquinista").unwrap(), false),
            (actor("maquinista"), true),
        ] {
            let mut sides = [false; 2];
            let mut fingers = [false; 4];
            let mut saddle = false;
            for part in &model.parts {
                let node = &model.rig.nodes[part.node];
                let joint = if world {
                    node
                } else {
                    &model.rig.nodes[node.parent as usize]
                };
                if part.surge_root.is_some() {
                    continue;
                }
                let barrels = matches!(joint.name.as_str(), "steam-barrels" | "npc-steam");
                if !barrels && !matches!(joint.name.as_str(), "support" | "npc-receiver") {
                    continue;
                }
                for v in &part.vertices {
                    let mut p = Vec3::from_slice(v) + joint.position;
                    if world {
                        p.x = -p.x;
                        p.z = -p.z;
                    }
                    if barrels && p.z < -0.613 {
                        assert!(p.x.abs() > 0.004, "muzzle rims overlap at {p:?}");
                        sides[usize::from(p.x > 0.)] = true;
                    }
                    // A contact at the bottom of the palm alone still lets
                    // the fingertips hang clear of the narrower pressure gun.
                    if !barrels && (-0.365..-0.2).contains(&p.z) {
                        let radius = p.x.hypot(p.y + 0.032);
                        if part.surface == 5 && p.y < -0.104 && (0.077..0.085).contains(&radius) {
                            saddle = true;
                        }
                        if part.surface == 3
                            && p.x > 0.065
                            && p.y > -0.071
                            && (0.076..0.086).contains(&radius)
                        {
                            for (i, touch) in fingers.iter_mut().enumerate() {
                                *touch |= (p.z - (-0.346 + 0.036 * i as f32)).abs() < 0.013;
                            }
                        }
                    }
                }
            }
            assert_eq!(sides, [true; 2]);
            assert!(saddle, "fore-end must stay outside both folding assemblies");
            assert_eq!(fingers, [true; 4], "world = {world}");
        }
    }

    #[test]
    fn fitted_hands_stay_on_their_grips_during_reload_and_aim() {
        for (id, receiver, form) in [
            ("mergulhador", "body", 0.),
            ("arqueiro", "body", 0.),
            ("bomba", "body", 0.),
            ("cuspidor", "body", 0.),
            ("medico", "body", 0.),
            ("maquinista", "steam-barrels", 0.),
            ("maquinista", "form-1", 1.),
        ] {
            let model = weapon(id).unwrap();
            let part = |name| {
                model
                    .parts
                    .iter()
                    .position(|p| {
                        let parent = model.rig.nodes[p.node].parent;
                        parent >= 0
                            && model.rig.nodes[parent as usize].name == name
                            && p.surge_root.is_none()
                    })
                    .unwrap_or_else(|| panic!("{id} missing {name}"))
            };
            let (stock, support) = (part(receiver), part("support"));
            let offset = |s: &State| {
                let pose = model.pose(0.43, s);
                pose.matrices[stock].inverse() * pose.matrices[support]
            };
            let rest = offset(&State {
                form,
                ..Default::default()
            });
            if id == "mergulhador" {
                assert!(rest.w_axis.z < -0.40, "hand should rest ahead of the reel");
            }
            for n in 0..=20 {
                let t = n as f32 / 20.;
                let actual = offset(&State {
                    form,
                    reload: t,
                    kick: 1. - t,
                    aim: t,
                    movement: 0.7,
                    surge: t,
                    ..Default::default()
                });
                assert!(
                    actual.abs_diff_eq(rest, 0.0001),
                    "{id} {receiver} support slid at {t}: {actual:?}"
                );
            }
        }
    }

    #[test]
    fn wrists_follow_the_grips_and_muzzles_follow_the_sightline() {
        for id in [
            "cuspidor",
            "mergulhador",
            "maquinista",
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
                let aiming = id == "mergulhador" && pitch < 0.;
                let pose = model.pose(
                    0.43,
                    &State {
                        ranged: true,
                        windup: if aiming { 0. } else { 1. },
                        aim: if aiming { 1. } else { 0. },
                        aim_pitch: pitch,
                        aim_yaw: yaw,
                        movement: 0.7,
                        ..Default::default()
                    },
                );
                let body = pose.matrices[joint("npc-receiver")];
                let (right, left) = if matches!(id, "mergulhador" | "maquinista") {
                    assert!(grip.trigger.x < 0. && grip.support.x > 0.);
                    (grip.support, grip.trigger)
                } else {
                    (grip.trigger, grip.support)
                };
                for (arm, point, name) in [
                    (Some(grip.right), right, "rightFore"),
                    (grip.left, left, "leftFore"),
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
