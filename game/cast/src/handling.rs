//! The foreground rig has its own grip and perspective. The sight ray stays
//! on the world camera regardless of where the hands or stalk are resting.

use super::{ease, gait_angle, matrix, rotation, smoothstep, Mat4, Quat, State, Vec3};

// Position, inward yaw, cant and pitch. Keep each stem on its natural side
// instead of reflecting finished geometry (which also reflects the normals).
pub(super) fn plant_grip(id: &str) -> [f32; 6] {
    match id {
        "abacaxi" => [0.384, -0.293, -0.742, 0.525, -0.114, 0.109],
        "pimenta" => [-0.482, -0.255, -0.693, -0.681, -0.265, 0.099],
        "bambu" => [0.265, -0.242, -0.766, 0.314, 0.019, 0.042],
        "melancia" => [0.365, -0.373, -0.797, 0.403, 0.167, 0.156],
        "lirio" => [0.486, -0.264, -0.757, 0.383, -0.425, 0.109],
        "orquidea" => [-0.430, -0.241, -0.777, -0.415, 0.219, 0.045],
        "cacau" => [0.307, -0.389, -0.802, 0.354, -0.081, 0.180],
        "hortela" => [0.366, -0.237, -0.685, 0.343, -0.259, 0.033],
        "milho" => [0.409, -0.297, -0.759, 0.555, 0.121, 0.116],
        "coco" => [0.408, -0.371, -0.817, 0.457, 0.063, 0.164],
        "lavanda" => [-0.473, -0.287, -0.741, -0.610, 0.318, 0.119],
        "bananeira" => [-0.375, -0.359, -0.794, -0.509, -0.163, 0.154],
        _ => [0.39, -0.254, -0.73, 0.52, 0.09, 0.085],
    }
}

pub fn weapon_side(id: &str) -> f32 {
    match id {
        "cebola" | "maracuja" | "ninja" | "pitaya" => 0.,
        _ => plant_grip(id)[0].signum(),
    }
}

// Downbeat, upstroke, accent. Each movement starts and ends at the
// reference pose. The slide trails the pick, so the neck and wrist don't
// move as a single rigid piece. All four joints inherit the same slide.
pub(super) fn stroke(s: &State) -> f32 {
    let t = 1. - s.pluck;
    let sweep = smoothstep(0., 0.19, t) * (1. - smoothstep(0.19, 0.74, t));
    let release = smoothstep(0.50, 0.75, t) * (1. - smoothstep(0.75, 1., t));
    (sweep - release * 0.23) * [0.87, -0.74, 1.][s.shot_index as usize % 3]
}

pub(super) fn fret(s: &State, joint: &str) -> (f32, f32) {
    let note = s.shot_index as usize % 3;
    let t = 1. - s.pluck;
    let slide = smoothstep(0.04, 0.42, t) * (1. - smoothstep(0.62, 1., t));
    let (amount, delay) = match joint {
        "fret-0" => ([0., 0.11, 0.05][note], 0.09),
        "fret-1" => ([0.16, 0., 0.22][note], 0.03),
        "fret-2" => ([0., 0.18, 0.08][note], 0.06),
        "fret-3" => ([0.24, 0.07, 0.][note], 0.),
        _ => (0., 0.),
    };
    let lift = smoothstep(0., 0.21, t - delay) * (1. - smoothstep(0.42, 0.84, t - delay));
    (slide * [-0.03945, 0.03945, -0.0789][note], -amount * lift)
}

// The strap holds the sound box below eye level. The fret hand stays on
// the neck when focusing or changing chords, without aiming down the strings.
pub(super) fn guitar(time: f32, s: &State) -> Mat4 {
    let aim = ease(s.aim);
    let rush = ease(s.sprint.max(s.running)) * (1. - aim);
    let pick = stroke(s);
    let chord = smoothstep(0., 0.35, s.reload) * (1. - smoothstep(0.69, 1., s.reload));
    let skill = ease(s.skill.max(s.special));
    let phase = gait_angle(time, s, 7.6 + 4. * rush);
    let sway = (phase - 0.38).sin() * s.movement;
    let step = (2. * phase - 0.80).cos() * s.movement;
    let breath = (time * 2.5 + s.phase).sin();
    let grip = Vec3::new(
        -0.225 + 0.017 * sway + 0.024 * s.sway_x + 0.022 * chord + 0.031 * aim,
        -0.499
            + 0.012 * step
            + 0.005 * breath
            + 0.014 * s.sway_y
            + 0.014 * pick
            + 0.029 * aim
            + 0.030 * chord
            - 0.025 * rush
            - 0.041 * s.landing
            - 0.56 * ease(s.dead),
        -0.605 - 0.019 * aim + 0.016 * pick - 0.026 * chord,
    );
    let sling =
        Quat::from_rotation_z(-0.309 - 0.016 * sway - 0.028 * pick - 0.068 * skill - 0.074 * rush);
    // Local +Y is the string bed. Keep it pointed away from the player.
    let wrist = rotation(
        0.045 + 0.017 * step,
        1.274 + 0.027 * aim - 0.042 * chord,
        -1.013 - 0.028 * pick + 0.094 * chord + 0.041 * skill,
    );
    matrix(grip, sling * wrist, Vec3::ONE)
}

// The artist's handle frame tilts +Y toward -Z. Undo that lean before
// rotating the wrist and aligning the striking face with the downswing.
pub(super) fn hammer(time: f32, s: &State, sleeve: bool) -> Mat4 {
    let phase = gait_angle(time, s, 8. + 3. * s.sprint);
    let carry = s.movement * (1. - 0.6 * s.aim);
    let step = phase.sin() * carry;
    let lag = (phase - 0.68).sin() * carry;
    let breath = (time * 2.43).sin();
    let t = s.swing;
    let backhand = if s.attack_side < 0. { 1. } else { 0. };
    // The forearm leads. Let the head hang back a beat, then carry its
    // weight through contact before the shoulder lifts it back to guard.
    let up = smoothstep(0., 0.46, t) * (1. - smoothstep(0.46, 0.98, t));
    let hit = smoothstep(0.42, 1., t) * (1. - smoothstep(1., 1.55, t));
    let follow = smoothstep(0.92, 1.30, t) * (1. - smoothstep(1.30, 1.96, t));
    let head = smoothstep(0.04, 0.52, t) * (1. - smoothstep(0.52, 1., t));
    let rest = 1. - smoothstep(0., 0.30, t) * (1. - smoothstep(1.5, 2., t));
    let guard = s.aim * rest;
    let origin = Vec3::new(
        0.413 + rest * (0.018 * lag + 0.029 * s.sway_x) + (0.054 - 0.078 * backhand) * up
            - 0.128 * hit
            - (0.190 - 0.048 * backhand) * follow
            - 0.048 * guard,
        -0.468
            + rest
                * (0.006 * breath - 0.012 * (2. * phase).cos() * carry + 0.026 * lag
                    - 0.056 * s.sprint
                    + 0.015 * s.sway_y)
            - 0.04 * s.landing
            + (0.133 + 0.018 * backhand) * up
            + 0.177 * hit
            - 0.054 * follow
            + 0.058 * guard
            - 0.046 * s.skill,
        -0.766 + rest * (0.059 * step) + 0.036 * up - 0.249 * hit - 0.113 * follow,
    );
    let undo = Quat::from_rotation_x(0.888f32.atan2(0.46));
    let tilt = 0.747 - (0.91 - 0.173 * backhand) * head
        + 0.358 * hit
        + 0.89 * follow
        + rest * (0.114 * lag + 0.095 * s.sprint - 0.012 * breath)
        - 0.30 * guard;
    let turn =
        0.396 + 0.039 * step * rest - (0.26 + 0.102 * backhand) * up + 0.124 * hit + 0.194 * follow;
    let cant = 0.132 + 0.048 * lag * rest - (0.15 - 0.126 * backhand) * up
        + 0.139 * hit
        + (0.223 - 0.147 * backhand) * follow;
    let axis = Quat::from_rotation_z(cant)
        * Quat::from_rotation_y(turn)
        * Quat::from_rotation_x(-tilt)
        * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let weapon = matrix(origin, axis * undo, Vec3::splat(0.804));
    if !sleeve {
        return weapon;
    }
    let wrist = origin + axis * Vec3::new(0.10, -0.049, -0.042) * 0.804;
    let elbow = Vec3::new(0.551, -0.642 + 0.047 * up, -0.304);
    let direction = elbow - wrist;
    let arm = matrix(
        wrist,
        Quat::from_rotation_arc(Vec3::Z, direction.normalize()),
        Vec3::new(0.82, 0.82, direction.length() / 0.41),
    );
    weapon.inverse() * arm
}

// The wrist follows the grip through either sweep. The elbow stays below
// the view. Stretch along the sleeve or petiole only, never across the cuff.
pub(super) fn blade_arm(blade: Mat4, wrist: Vec3, tip: Vec3, side: f32) -> Mat4 {
    let joint = blade.transform_point3(wrist);
    let elbow = Vec3::new(side * 0.54, -0.64, -0.285);
    let axis = elbow - joint;
    let arm = matrix(
        joint,
        Quat::from_rotation_arc(Vec3::Z, axis.normalize()),
        Vec3::new(0.91, 0.91, axis.length() / tip.z),
    );
    blade.inverse() * arm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fretting_keeps_the_neck_low_and_fingers_attached_to_the_palm() {
        for shot_index in 0..3 {
            let mut moving_fingers = [false; 4];
            for n in 0..=60 {
                let t = n as f32 / 60.;
                let s = State {
                    shot_index,
                    pluck: 1. - t,
                    movement: 1.,
                    aim: t,
                    reload: t,
                    surge: t,
                    ..State::default()
                };
                let m = guitar(t, &s);
                // Strings point away, headstock left. Never point the
                // instrument up like a rifle while reloading or aiming.
                assert!(m.transform_vector3(Vec3::Y).z < -0.69);
                assert!(m.transform_vector3(Vec3::Z).x > 0.82);
                let hand = fret(&s, "support").0;
                for (i, part) in ["fret-0", "fret-1", "fret-2", "fret-3"].iter().enumerate() {
                    let (shift, curl) = fret(&s, part);
                    assert_eq!(shift, hand);
                    moving_fingers[i] |= curl.abs() > 0.08;
                }
                if n == 0 || n == 60 {
                    assert!(stroke(&s).abs() < 0.0001 && hand.abs() < 0.0001);
                }
            }
            assert!(moving_fingers.iter().any(|moves| *moves));
        }
    }

    #[test]
    fn lily_and_knives_keep_their_sockets_and_hide_the_arm_ends() {
        for (id, joint, expected) in [("vitoria", "lily-arm", 1), ("ninja", "knife-arm", 2)] {
            let model = super::super::weapon(id).unwrap();
            let mut count = 0;
            for (index, node) in model.rig.nodes.iter().enumerate() {
                if node.name == joint {
                    check_arm(&model, index);
                    count += 1;
                }
            }
            assert_eq!(count, expected);
        }
    }

    fn check_arm(model: &super::super::Model, arm: usize) {
        let joint = &model.rig.nodes[arm];
        let parts: Vec<_> = model
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| model.rig.nodes[part.node].parent == arm as i32)
            .collect();
        // Check the exported end ring, including its full radius.
        let ring: Vec<_> = parts
            .iter()
            .flat_map(|(i, part)| part.vertices.iter().map(|v| (*i, Vec3::from_slice(v))))
            .filter(|(_, v)| v.z > joint.data.tip.z - 0.01)
            .collect();
        assert!(ring.len() >= 8);
        for attack_side in [-1., 1.] {
            for aim in [0., 1.] {
                let mut last: Option<Vec3> = None;
                for n in 0..=120 {
                    let time = n as f32 / 60.;
                    let state = State {
                        swing: time,
                        melee: true,
                        attack_side,
                        aim,
                        movement: 1.,
                        sprint: 1. - aim,
                        ..State::default()
                    };
                    let pose = model.pose(time, &state);
                    let hand = if model.id == "ninja" {
                        super::super::armamento::knives(time, &state, joint.position.x < 0.)
                    } else {
                        model.blade_pose(time, &state)
                    };
                    let wrist = hand.transform_point3(joint.position);
                    let arm = pose.matrices[parts[0].0];
                    assert!(wrist.distance(arm.transform_point3(Vec3::ZERO)) < 0.0001);
                    if let Some(p) = last {
                        assert!(
                            wrist.distance(p) < 0.055,
                            "swing {time}, side {attack_side}"
                        );
                    }
                    last = Some(wrist);
                    // weapon_view uses 76 degrees independently of world FOV.
                    // Check even the widest setting with no downward HUD offset.
                    for fov in [52f32, 76., 100.] {
                        for &(i, p) in &ring {
                            let end = pose.matrices[i].transform_point3(p);
                            assert!(
                                end.y < (end.z - 0.05) * (0.5 * fov.to_radians()).tan(),
                                "end {end:?} at {time}, side {attack_side}, fov {fov}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn hammer_pivots_on_the_glove_and_strikes_with_the_face() {
        let local = Quat::from_rotation_x(-0.888f32.atan2(0.46));
        for side in [-1., 1.] {
            let mut previous: Option<Vec3> = None;
            for n in 0..=120 {
                let t = n as f32 / 60.;
                let s = State {
                    swing: t,
                    attack_side: side,
                    surge: 1.,
                    movement: 0.7,
                    ..State::default()
                };
                let m = hammer(t, &s, false);
                let sleeve = m * hammer(t, &s, true);
                let joint = m.transform_point3(local * Vec3::new(0.10, -0.049, -0.042));
                assert!(joint.distance(sleeve.transform_point3(Vec3::ZERO)) < 0.0001);
                let face = m.transform_point3(local * Vec3::new(-0.209, 0.452, 0.));
                if let Some(p) = previous {
                    assert!(face.distance(p) < 0.065, "phase {t}");
                }
                if n == 60 {
                    let strike = m.transform_vector3(-Vec3::X).normalize();
                    assert!(strike.y < -0.65 && strike.z < -0.30, "{strike:?}");
                }
                if n == 0 || n == 120 {
                    assert!(face.x > 0.12 && face.y < -0.21, "{face:?}");
                }
                previous = Some(face);
            }
        }
    }
}
