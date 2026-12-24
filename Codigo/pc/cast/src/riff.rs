// Riff wears his bass against his waist. Both arms solve toward the same
// instrument coordinates as the frets and strings, including while running.
use super::{ease, matrix, smoothstep, Mat4, Model, Quat, State, Vec3};

impl Model {
    pub(super) fn riff_pose(&self, time: f32, state: &State, globals: &mut [Mat4]) {
        let index = |name| {
            self.rig
                .nodes
                .iter()
                .position(|node| node.name == name)
                .expect("complete Riff rig")
        };
        let upper = globals[index("upper")];
        let guitar = index("npc-guitar");
        let wind = ease(state.windup);
        let attack = state.attack.clamp(0., 1.);
        let special = ease(state.special);
        let alive = 1. - ease(state.dead);
        let beat = (time * 17. + state.phase).sin();
        let tilt = 0.30 + 0.025 * wind * alive;
        let guitar_rotation = Quat::from_rotation_z(tilt);
        let guitar_pose = matrix(self.rig.nodes[guitar].position, guitar_rotation, Vec3::ONE);
        globals[guitar] = upper * guitar_pose;

        // Actors face +Z, so their physical left shoulder is the +X joint
        // named "right" in the original rig. Keep that technical name.
        // Press a chord and keep the palm behind the neck.
        let fret = 0.445 + 0.035 * wind * alive - 0.020 * beat * special * alive;
        let fret_wrist = guitar_pose.transform_point3(Vec3::new(fret, -0.075, -0.112));
        self.riff_arm(
            globals,
            upper,
            [index("right"), index("rightFore"), index("rightHand")],
            fret_wrist,
            guitar_rotation,
            Vec3::new(0.70, -1.0, -0.2),
        );

        // Raise the pick on wind-up, cross the strings as the note leaves
        // the bridge, then release the downstroke and return to rest.
        let stroke = if attack > 0. {
            let progress = 1. - attack;
            0.018 - 0.067 * smoothstep(0., 0.25, progress)
                + 0.069 * smoothstep(0.35, 0.96, progress)
        } else {
            0.02 + 0.038 * wind
        };
        let stroke = (stroke + 0.032 * beat * special * (1. - wind.max(attack))) * alive;
        let pick = Vec3::new(0.075, stroke, 0.004);
        let hand_rotation = guitar_rotation * Quat::from_rotation_z(-0.15 * stroke);
        let pick_wrist =
            guitar_pose.transform_point3(pick) - hand_rotation * Vec3::new(0.027, -0.190, -0.024);
        self.riff_arm(
            globals,
            upper,
            [index("left"), index("leftFore"), index("leftHand")],
            pick_wrist,
            hand_rotation,
            Vec3::new(-0.85, -0.45, -0.4),
        );
    }

    // Two rigid bones preserve the elbow and wrist pivots from the sculpture.
    fn riff_arm(
        &self,
        globals: &mut [Mat4],
        upper: Mat4,
        arm: [usize; 3],
        wrist_target: Vec3,
        hand: Quat,
        pole: Vec3,
    ) {
        let [shoulder, elbow, wrist] = arm;
        let start = self.rig.nodes[shoulder].position;
        let upper_bone = self.rig.nodes[elbow].position;
        let lower_bone = self.rig.nodes[wrist].position;
        let a = upper_bone.length();
        let b = lower_bone.length();
        let delta = wrist_target - start;
        let axis = delta.normalize();
        let length = delta.length().clamp((a - b).abs() + 0.005, a + b - 0.003);
        let bend = (pole - axis * pole.dot(axis)).normalize();
        let along = (a * a - b * b + length * length) / (2. * length);
        let joint = start + axis * along + bend * (a * a - along * along).max(0.).sqrt();
        let end = start + axis * length;
        let shoulder_rotation =
            Quat::from_rotation_arc(upper_bone.normalize(), (joint - start).normalize());
        let elbow_rotation =
            Quat::from_rotation_arc(lower_bone.normalize(), (end - joint).normalize());
        globals[shoulder] = upper * matrix(start, shoulder_rotation, Vec3::ONE);
        globals[elbow] = upper * matrix(joint, elbow_rotation, Vec3::ONE);
        globals[wrist] = upper * matrix(end, hand, Vec3::ONE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riff_keeps_frets_and_pick_at_the_instrument_during_a_downstroke() {
        let model = crate::actor("roqueiro");
        let part = |name| {
            model
                .parts
                .iter()
                .position(|part| model.rig.nodes[part.node].name == name)
                .unwrap()
        };
        let mut strum_heights = Vec::new();
        for state in [
            State::default(),
            State {
                windup: 1.,
                movement: 1.,
                running: 1.,
                ..State::default()
            },
            State {
                attack: 1.,
                ..State::default()
            },
            State {
                attack: 0.7,
                special: 1.,
                ..State::default()
            },
            State {
                attack: 0.2,
                movement: 1.,
                landing: 1.,
                ..State::default()
            },
        ] {
            let pose = model.pose(0.17, &state);
            let guitar = pose.matrices[part("npc-guitar")];
            let local = guitar.inverse();
            let pick = local.transform_point3(
                pose.matrices[part("leftHand")].transform_point3(Vec3::new(0.027, -0.190, -0.024)),
            );
            let finger = local.transform_point3(
                pose.matrices[part("rightHand")].transform_point3(Vec3::new(0., 0.084, 0.112)),
            );
            assert!(
                (pick.x - 0.075).abs() < 0.005 && (pick.z - 0.004).abs() < 0.005,
                "{pick:?}"
            );
            assert!(
                (0.40..=0.51).contains(&finger.x)
                    && finger.y.abs() < 0.02
                    && finger.z.abs() < 0.005,
                "{finger:?}"
            );
            assert!(pose.emitters[0].distance(guitar.transform_point3(Vec3::ZERO)) < 0.001);
            strum_heights.push(pick.y);
        }
        assert!(strum_heights[1] - strum_heights[3] > 0.08);
    }
}
