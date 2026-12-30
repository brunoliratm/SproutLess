//! First-person edges of the corn's two front leaves. Render the actual
//! curved blades from the animated body, before the launcher and the HUD.
use super::*;

// Pitch is positive above the horizon. Move the leaf roots with the body
// and keep their animated tips below the weapon when looking at the ground.
pub(super) fn drop(pitch: f32, aim: f32, lowered: f32, third: f32) -> f32 {
    let ease = |value: f32| {
        let t = value.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    0.072 + 0.71 * ease(pitch / 0.25) - 0.165 * ease(-pitch / 0.49)
        + 0.76 * aim
        + 0.53 * lowered
        + 1.38 * third
}

fn framing(
    root: Vec3,
    tip: Vec3,
    joint: Mat4,
    aspect: f32,
    state: &State,
    lower: f32,
) -> (Mat4, Mat4) {
    let side = -tip.x.signum();
    let lift = (0.78 + 0.15 * state.gait.cos()) * 0.034 * state.movement;
    let mut edge = Vec3::new(
        (0.336 + 0.18 * (1.68 - aspect).max(0.)) * side - state.sway_x * 0.022,
        -0.698 + 0.045 * side - lower + lift + 0.022 * state.sway_y,
        0.,
    );
    // The sheriff's belt flares the husks almost horizontally. Turn the
    // fitted blade upright for this camera only, keeping its animated bend.
    let axis = tip - root;
    let radial = axis.with_y(0.);
    let raise = (40_f32.to_radians() - axis.y.atan2(radial.length())).max(0.);
    let upright = Mat4::from_axis_angle(radial.cross(Vec3::Y).normalize_or(Vec3::X), raise);
    let model = Mat4::from_translation(Vec3::NEG_Z * 0.93)
        * Mat4::from_scale(Vec3::new((aspect / 2.12).min(1.), 1., 1.))
        * Mat4::from_rotation_z(side * 0.10)
        * Mat4::from_rotation_y(side * 0.38)
        * Mat4::from_scale(Vec3::splat(0.76))
        * upright
        * Mat4::from_translation(-tip)
        * joint;
    let projection = Mat4::perspective_rh_gl(63f32.to_radians(), aspect, 0.04, 4.);
    // Keep the moving petiole just below the frame, even looking straight down.
    let root_y = projection.project_point3(model.transform_point3(root)).y;
    edge.y = edge.y.min(-1.06 - root_y);
    (Mat4::from_translation(edge) * projection, model)
}

impl Scene {
    pub(super) fn husks(&self, skin: Skin, pose: &Pose, state: &State, lower: f32) {
        let actor = &self.cast["milho"][&skin];
        self.solid.v3("tint", Vec3::new(0.96, 1.02, 0.85));
        self.solid.v3("flash", Vec3::ZERO);
        self.solid.int("surface", 1);
        for (part, root, tip) in actor.model.front_husks() {
            let (vp, model) = framing(root, tip, pose.matrices[part], self.aspect(), state, lower);
            self.solid.mat("vp", vp);
            self.solid.mat("model", model);
            actor.draw_part(part, pose, &self.solid);
        }
        self.solid.int("surface", 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn husks_stay_on_the_lower_edges_during_wind_recoil_and_aim() {
        for skin in Skin::choices("milho").unwrap() {
            check_husks(skin);
        }
    }

    fn check_husks(skin: Skin) {
        let mut model = broto_cast::actor("milho");
        fit_hero(&mut model, skin);
        let mut motion = broto_cast::FlexMotion::default();
        assert_eq!(model.front_husks().count(), 2);
        let mut highest = -1f32;
        let mut closest = 1f32;
        for i in 0..120 {
            let time = i as f32 / 30.;
            let mut state = State {
                gait: 10. * time,
                movement: f32::from(i >= 25),
                forward: (time * 2.).cos(),
                strafe: (time * 2.).sin(),
                attack: (time * 12.).sin().max(0.),
                sway_x: (time * 3.).cos(),
                sway_y: (time * 3.).sin(),
                surge: f32::from(i > 75),
                aim: f32::from(i > 95),
                ..Default::default()
            };
            state.sway = Some(motion.step(time, 1. / 30., time, &state, 1.));
            let pose = model.husk_pose(time, &state);
            for (part, root, tip) in model.front_husks() {
                let points = pose.points(&model, part);
                if i == 40 {
                    let body = model.pose(time, &state);
                    assert_eq!(pose.blade(part).unwrap(), body.blade(part).unwrap());
                }
                for aspect in [0.62, 1., 4. / 3., 16. / 9., 21. / 9., 32. / 9.] {
                    for pitch in [-1.1, -0.49, 0., 0.09, 0.25, 1.1] {
                        let (vp, base) = framing(
                            root,
                            tip,
                            pose.matrices[part],
                            aspect,
                            &state,
                            drop(pitch, state.aim, 0., 0.),
                        );
                        let matrix = vp * base;
                        let mut visible = false;
                        let mut bottom = f32::INFINITY;
                        for &v in &points {
                            let p = matrix.project_point3(v);
                            assert!(p.is_finite());
                            if p.x.abs() <= 1. {
                                bottom = bottom.min(p.y);
                            }
                            if p.y >= -1. && p.x.abs() <= 1. {
                                visible = true;
                                highest = highest.max(p.y);
                                closest = closest.min(p.x.abs());
                                assert!(p.x * tip.x < 0.);
                            }
                        }
                        assert!(
                            !visible || bottom <= -1.,
                            "{skin:?} floating husk {part} at frame {i}, pitch {pitch}, aspect {aspect}, bottom {bottom}"
                        );
                        if pitch >= 0.25 || state.aim == 1. {
                            assert!(
                                !visible,
                                "husk visible while looking up or aiming at frame {i}"
                            );
                        } else if i == 0 && pitch <= 0. {
                            assert!(visible, "husk missing at aspect {aspect}");
                        }
                    }
                }
            }
        }
        println!("husks highest {highest:.3} closest {closest:.3}");
        assert!(highest < -0.40 && closest > 0.16);
    }
}
