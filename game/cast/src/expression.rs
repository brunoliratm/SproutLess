//! Small facial motions in the local tangent plane of each sculpted feature.
use super::*;

/// Eyelids, brows and lips share a single reaction, sampled once per pose.
pub(super) struct Face {
    focus: f32,
    hurt: f32,
    wince: f32,
    shock: f32,
    closed: [f32; 2],
    dead: f32,
    joy: f32,
    down: f32,
    glance: Vec3,
    effort: f32,
    breath: f32,
}

impl Face {
    pub(super) fn sample(model: &Model, time: f32, state: &State) -> Self {
        let phase = model.idle_phase + state.phase;
        let cycle = 3.8 + (phase * 0.73).sin() * 0.65;
        // A slowly varying clock breaks the metronomic interval. Both eyes
        // share it, but the second lid follows the first by a few milliseconds.
        let clock = time + phase + (time * 0.61 + phase * 1.13).sin() * 0.30;
        let count = (clock / cycle).floor();
        let elapsed = clock.rem_euclid(cycle);
        let blink_at = |t: f32| smoothstep(-0.122, 0., t) * (1. - smoothstep(0., 0.176, t));
        let blink = |delay: f32| {
            let t = elapsed - cycle * 0.76 - delay;
            let first = blink_at(t);
            // An occasional second blink, with its own shorter pause.
            if (count + phase).rem_euclid(4.) < 1. {
                first.max(blink_at(t - 0.30) * 0.82)
            } else {
                first
            }
        };
        let dead = ease(state.dead);
        let alive = 1. - dead;
        let joy = ease(state.result) * alive;
        let down = ease(-state.result) * alive;
        let active = (1. - joy - down) * alive;
        let action = state
            .windup
            .max(state.aim)
            .max(state.attack)
            .max(state.special * 0.85)
            .max(state.surge * 0.80);
        let focus = smoothstep(0.03, 0.85, action) * active;
        let hurt = ease(state.hurt) * active;
        let wince = smoothstep(0.36, 0.94, state.hurt) * active;
        let shock = smoothstep(0.05, 0.28, state.hurt) * (1. - wince) * active;
        let closed = [-0.009, 0.009].map(|delay| blink(delay).max(wince * 0.90).max(dead));

        // Brief, held looks between blinks. Mid-glance the eyes keep their
        // direction. In combat their motion follows the smoothed sightline.
        let fraction = elapsed / cycle;
        let glance_weight = smoothstep(0.29, 0.34, fraction) - smoothstep(0.63, 0.74, fraction);
        let idle_target = Vec3::new(
            (count + phase * 1.39).sin(),
            (count * 1.87 + phase * 0.87).cos() * 0.45,
            0.,
        ) * glance_weight;
        let sight = Vec3::new(
            (state.aim_yaw / 0.45).clamp(-1., 1.),
            (state.aim_pitch / 0.65).clamp(-1., 1.),
            0.,
        );
        let attentive = focus.max(ease(state.movement) * 0.65);
        let glance = idle_target.lerp(sight, attentive)
            * active
            * (1. - hurt)
            * (1. - closed[0].max(closed[1]));
        let effort = ease(
            state
                .attack
                .max(state.special * 0.58)
                .max(state.landing * 0.55),
        ) * active
            * (1. - wince);
        let breath = (0.5 + 0.5 * (time * 2.3 + phase).sin()) * (1. - focus) * (1. - hurt) * active;
        Self {
            focus,
            hurt,
            wince,
            shock,
            closed,
            dead,
            joy,
            down,
            glance,
            effort,
            breath,
        }
    }

    pub(super) fn pose(&self, node: &Node) -> Option<Mat4> {
        let name = node.name.strip_prefix("expression-")?;
        let Self {
            focus,
            hurt,
            wince,
            shock,
            closed,
            dead,
            joy,
            down,
            glance,
            effort,
            breath,
        } = *self;
        let side = if name.ends_with("-left") { -1.0 } else { 1.0 };
        let closed = closed[usize::from(side > 0.)];
        let mut crease = 0.;
        let (offset, turn, scale) = match name {
            "bite" => {
                let open =
                    0.13 * focus + 0.24 * joy + 0.16 * shock + 0.16 * effort + 0.035 * breath
                        - 0.24 * down
                        - 0.21 * wince
                        - 0.18 * dead;
                (
                    -Vec3::Y * (0.052 * open),
                    0.035 * (joy - down),
                    Vec3::new(1. + 0.055 * joy - 0.08 * down, 1. + open, 1.),
                )
            }
            "lid-left" | "lid-right" => (
                glance * Vec3::new(0.006, 0.004, 0.),
                side * (0.10 * focus - 0.11 * down) * (1. - closed),
                Vec3::new(
                    1.,
                    (1. - focus * 0.23 + shock * 0.08 - down * 0.18 - joy * 0.12)
                        * (1. - 0.94 * closed),
                    // Let the eye sink into the shaded socket as it closes.
                    1. - 0.57 * closed,
                ),
            ),
            "ridge-left" | "ridge-right" => (
                Vec3::Y
                    * (0.009 * joy + 0.008 * shock + 0.005 * glance.x * side + 0.003 * glance.y
                        - 0.012 * focus
                        - 0.005 * closed),
                side * (0.17 * focus - 0.21 * down - 0.11 * shock - 0.09 * joy),
                Vec3::ONE,
            ),
            "eye-left" | "eye-right" => (
                glance * Vec3::new(0.004, 0.003, 0.),
                side * (0.15 * focus - 0.16 * shock - 0.12 * down) * (1. - closed),
                Vec3::new(
                    1. - 0.05 * focus,
                    ((1. - focus * 0.36 + shock * 0.14 - joy * 0.16 - down * 0.18)
                        * (1. - 0.93 * closed))
                        .max(0.055),
                    1. - 0.40 * closed,
                ),
            ),
            "brow-left" | "brow-right" => (
                Vec3::Y
                    * (-0.009 * focus + 0.013 * shock - 0.006 * closed
                        + 0.008 * joy
                        + 0.006 * glance.x * side
                        + 0.003 * glance.y),
                side * (0.24 * focus - 0.25 * shock + 0.035 * wince - 0.28 * down - 0.08 * joy),
                Vec3::new(1. + 0.05 * focus, 1., 1.),
            ),
            "mouth-left" | "mouth-right" => {
                // Opposite slopes leave every vertex on the seam (x=0)
                // in place. Even a normally cheerful face tightens on impact.
                crease = side * (0.32 * joy - 0.24 * down - 0.17 * focus - 0.32 * hurt);
                (
                    Vec3::ZERO,
                    0.,
                    Vec3::new(
                        1. + focus * 0.035 - hurt * 0.28 + joy * 0.08,
                        (1. - focus * 0.28
                            + hurt * 1.8
                            + joy * 0.33
                            + effort * 0.55
                            + breath * 0.08)
                            * (1. - dead * 0.75),
                        1.,
                    ),
                )
            }
            _ => return None,
        };
        // Undo the local surface shear before shaping the feature, then
        // restore it. Negating the slopes inverts this shear exactly.
        let tangent = |k: f32| {
            Mat4::from_cols(
                Vec4::new(1., 0., k * node.data.tip.x, 0.),
                Vec4::new(0., 1., k * node.data.tip.y, 0.),
                Vec4::Z,
                Vec4::W,
            )
        };
        let mut local = matrix(offset, Quat::from_rotation_z(turn), scale);
        local.x_axis.y += crease;
        Some(Mat4::from_translation(node.position) * tangent(1.) * local * tangent(-1.))
    }
}
#[cfg(debug_assertions)]
impl Model {
    /// The studio follows the actual eye sockets, including the moving jaw.
    pub fn eye_line(&self, pose: &Pose) -> (Vec3, f32) {
        let socket = |name: &str| {
            let i = self
                .parts
                .iter()
                .position(|part| {
                    let node = &self.rig.nodes[part.node];
                    node.name == name
                        || node.parent >= 0 && self.rig.nodes[node.parent as usize].name == name
                })
                .expect("missing eye socket");
            pose.matrices[i].w_axis.truncate()
        };
        let (left, right) = if matches!(self.rig.kind, Kind::Zombie) {
            (
                socket("expression-lid-left"),
                socket("expression-lid-right"),
            )
        } else {
            (
                socket("expression-eye-left"),
                socket("expression-eye-right"),
            )
        };
        ((left + right) * 0.5, left.distance(right))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zombie_eyes_and_brows_follow_the_head_even_at_full_draw() {
        for id in ZOMBIE_IDS {
            let model = actor(id);
            let part = |name: &str| {
                model
                    .parts
                    .iter()
                    .position(|p| model.rig.nodes[p.node].name == name)
                    .unwrap_or_else(|| panic!("{id} missing {name}"))
            };
            let skull = part("head");
            for (pitch, yaw, hurt) in [(-0.6, -0.43, 0.), (0.6, 0.43, 0.), (0., 0., 1.)] {
                let state = State {
                    aim_pitch: pitch,
                    aim_yaw: yaw,
                    windup: 1.,
                    hurt,
                    ..Default::default()
                };
                let pose = model.pose(0.7, &state);
                let local = pose.matrices[skull].inverse();
                for joint in ["lid-left", "lid-right", "ridge-left", "ridge-right"] {
                    let i = part(&format!("expression-{joint}"));
                    let m = local * pose.matrices[i];
                    let origin = model.rig.nodes[model.parts[i].node].position;
                    assert!(m.w_axis.truncate().distance(origin) < 0.022, "{id} {joint}");
                    if joint.starts_with("lid") && hurt > 0. {
                        assert!(m.y_axis.length() < 0.2, "{id} {joint} failed to close");
                    }
                }
            }
        }
    }

    #[test]
    fn visible_zombie_mouth_keeps_the_bite_together_and_reacts_to_the_result() {
        for id in ZOMBIE_IDS {
            let model = actor(id);
            let jaw = model.rig.nodes.iter().find(|n| n.name == "expression-bite");
            if id == "ninja" {
                assert!(jaw.is_none());
                continue;
            }
            let joint = jaw.unwrap_or_else(|| panic!("{id} missing jaw"));
            let local = |result| {
                let state = State {
                    result,
                    ..Default::default()
                };
                let m = Face::sample(&model, 0.7, &state).pose(joint).unwrap();
                assert!(m.w_axis.truncate().distance(joint.position) < 0.02, "{id}");
                m.y_axis.length()
            };
            assert!(local(-1.) < local(0.) && local(0.) < local(1.), "{id}");
        }
    }

    #[test]
    fn botanical_faces_have_anchored_reactive_features() {
        let conditions = [
            State::default(),
            State {
                windup: 1.,
                ..State::default()
            },
            State {
                hurt: 0.6,
                ..State::default()
            },
            State {
                surge: 1.,
                ..State::default()
            },
            State {
                dead: 1.,
                ..State::default()
            },
        ];
        for id in PLANT_IDS {
            let model = actor(id);
            for name in [
                "eye-left",
                "eye-right",
                "brow-left",
                "brow-right",
                "mouth-left",
                "mouth-right",
            ] {
                let rig_name = format!("expression-{name}");
                let mut found = model.rig.nodes.iter().filter(|node| node.name == rig_name);
                if id == "dioneia" && name.starts_with("mouth-") {
                    assert!(found.next().is_none(), "the trap itself is the mouth");
                    continue;
                }
                let node = found
                    .next()
                    .unwrap_or_else(|| panic!("{id} missing {name}"));
                assert!(found.next().is_none(), "{id} duplicate {name}");
                let poses: Vec<_> = conditions
                    .iter()
                    .map(|state| Face::sample(&model, 0., state).pose(node).unwrap())
                    .collect();
                for matrix in &poses {
                    assert!(
                        matrix.is_finite() && matrix.determinant().abs() > 0.01,
                        "{id} {name}"
                    );
                    assert!(
                        matrix.transform_point3(Vec3::ZERO).distance(node.position) < 0.04,
                        "{id} {name} left its socket"
                    );
                }
                assert_ne!(poses[0], poses[1], "{id} {name} does not react to attack");
                assert_ne!(poses[1], poses[2], "{id} {name} does not react to hurt");
                assert_ne!(poses[0], poses[3], "{id} {name} does not react to Surge");
            }
        }
    }

    #[test]
    fn lips_share_the_seam_and_turn_with_the_match_result() {
        for id in PLANT_IDS.into_iter().filter(|id| *id != "dioneia") {
            let model = actor(id);
            let half = |name| model.rig.nodes.iter().find(|n| n.name == name).unwrap();
            let left = half("expression-mouth-left");
            let right = half("expression-mouth-right");
            for result in [-1., 0., 1.] {
                let face = Face::sample(
                    &model,
                    0.,
                    &State {
                        result,
                        ..State::default()
                    },
                );
                let l = face.pose(left).unwrap();
                let r = face.pose(right).unwrap();
                for y in [-0.025, 0., 0.025] {
                    let p = Vec3::new(0., y, 0.004);
                    assert!(
                        l.transform_point3(p).distance(r.transform_point3(p)) < 1e-6,
                        "{id}"
                    );
                }
                assert_eq!((-l.x_axis.y).signum() * result.abs(), result, "{id}");
                assert_eq!(r.x_axis.y.signum() * result.abs(), result, "{id}");
            }
        }
    }

    #[test]
    fn eyelids_close_and_reopen_smoothly() {
        let model = actor("bambu");
        let eye = model
            .rig
            .nodes
            .iter()
            .find(|node| node.name == "expression-eye-left")
            .unwrap();
        let state = State::default();
        let heights: Vec<_> = (0..=600)
            .map(|i| {
                Face::sample(&model, i as f32 / 100., &state)
                    .pose(eye)
                    .unwrap()
                    .y_axis
                    .y
            })
            .collect();
        assert!(heights.iter().any(|&h| h < 0.12));
        assert!(heights.iter().any(|&h| h > 0.99));
        assert!(heights
            .windows(2)
            .all(|pair| (pair[1] - pair[0]).abs() < 0.15));
    }

    #[test]
    fn eyes_follow_the_combat_sightline_without_leaving_the_face() {
        for (id, prefix) in [("bambu", "eye"), ("marujo", "lid")] {
            let model = actor(id);
            let state = State {
                windup: 1.,
                aim_pitch: 0.65,
                aim_yaw: 0.45,
                ..State::default()
            };
            let time = (0..60)
                .map(|i| i as f32 * 0.1)
                .find(|&time| Face::sample(&model, time, &state).closed == [0.; 2])
                .unwrap();
            let up = Face::sample(&model, time, &state);
            let down = Face::sample(
                &model,
                time,
                &State {
                    aim_yaw: -state.aim_yaw,
                    aim_pitch: -state.aim_pitch,
                    ..state
                },
            );
            for side in ["left", "right"] {
                let name = format!("expression-{prefix}-{side}");
                let node = model.rig.nodes.iter().find(|n| n.name == name).unwrap();
                let offset =
                    |face: &Face| face.pose(node).unwrap().w_axis.truncate() - node.position;
                let toward = offset(&up);
                let away = offset(&down);
                assert!(toward.x > 0.002 && toward.y > 0.001, "{id} {side}");
                assert!(away.x < -0.002 && away.y < -0.001, "{id} {side}");
                assert!(toward.length() < 0.022 && away.length() < 0.022);
            }
        }
    }

    #[test]
    fn attack_contact_opens_the_mouth_beyond_preparation() {
        for (id, name) in [
            ("bambu", "expression-mouth-left"),
            ("marujo", "expression-bite"),
        ] {
            let model = actor(id);
            let node = model.rig.nodes.iter().find(|n| n.name == name).unwrap();
            let opening = |state| {
                Face::sample(&model, 0.7, &state)
                    .pose(node)
                    .unwrap()
                    .y_axis
                    .length()
            };
            assert!(
                opening(State {
                    windup: 1.,
                    ..State::default()
                }) < opening(State {
                    attack: 1.,
                    ..State::default()
                }),
                "{id}"
            );
        }
    }
}
