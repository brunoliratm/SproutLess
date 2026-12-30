//! Q activation, shared between the rooted body and the equipment camera.
//! Drive it from the replicated impulse so a dropped frame cannot restart a cast.
use super::{ease, rotation, smoothstep, Mat4, Node, State, Vec3};
use glam::Vec4;

#[derive(Clone, Copy, Default)]
pub(super) struct Gesture {
    pub turn: Vec3,
    pub reach: f32,
    pub weight: f32,
}

// Two accents in the short Q window. The first loads the joint, the second
// carries the motion through release. Each component has zero end velocity.
// Keys are pitch, yaw, roll (radians in actor space) and forward reach (metres).
fn keys(id: &str, form: f32, t: f32) -> Option<Vec4> {
    let arc = |peak: f32, load: [f32; 4], cast: [f32; 4]| {
        let ready = peak * 0.42;
        Vec4::from_array(load).lerp(Vec4::from_array(cast), smoothstep(ready, peak, t))
            * smoothstep(0., ready, t)
            * (1. - smoothstep(peak + 0.05, 1., t))
    };
    Some(match id {
        // Fan the crown, trail sparks behind the shoulder, snap two culms into line.
        "abacaxi" => arc(0.38, [0.08, -0.21, 0.07, 0.04], [-0.09, 0.29, -0.08, -0.09]),
        "pimenta" => arc(0.58, [-0.03, 0.18, -0.07, -0.03], [0.15, -0.32, 0.14, 0.04]),
        "bambu" => arc(0.34, [0.02, 0.11, 0.15, -0.04], [0.12, 0., -0.055, 0.10]),
        // Loft the salvo, plant the frost bud, spring into the updraft.
        "melancia" => arc(0.47, [0.13, 0., 0.04, 0.05], [-0.18, 0., -0.035, -0.08]),
        "lirio" => arc(0.50, [-0.11, 0.16, 0.04, -0.05], [0.17, -0.08, -0.10, 0.08]),
        "orquidea" => arc(0.41, [0.09, -0.08, -0.09, 0.05], [-0.14, 0.13, 0.19, -0.04]),
        // Brace behind the shell or turn out to vent the stored heat.
        "cacau" => {
            let close = arc(0.52, [-0.07, 0.08, 0.10, -0.03], [0.12, -0.14, -0.12, 0.04]);
            let vent = arc(0.36, [0.07, -0.15, -0.09, 0.04], [-0.16, 0.08, 0.09, -0.08]);
            vent.lerp(close, ease(form))
        }
        // Water in a semicircle, shed the phantom skin, fold both layers inward.
        "hortela" => arc(0.61, [0.04, -0.23, -0.10, -0.03], [0.14, 0.23, 0.09, 0.05]),
        "pitaya" => arc(0.42, [0.10, 0.15, 0.06, 0.04], [-0.05, -0.32, -0.13, -0.08]),
        "cebola" => arc(0.53, [-0.07, 0., 0.11, -0.06], [0.08, 0., -0.15, 0.09]),
        // Seat the turret, drop the gate, flick a bouquet across the front.
        "milho" => arc(0.36, [-0.13, 0.13, 0., -0.06], [0.12, 0., 0.02, 0.05]),
        "coco" => arc(0.55, [-0.11, -0.09, -0.05, -0.04], [0.19, 0.08, 0.07, 0.09]),
        "lavanda" => arc(0.44, [0.08, 0.19, 0.11, -0.04], [-0.11, -0.21, -0.16, 0.09]),
        // Spiral the paddle, scatter peels laterally, dip the jaws into the burrow.
        "vitoria" => arc(0.60, [-0.06, -0.34, 0.08, -0.03], [0.08, 0.39, -0.13, 0.07]),
        "bananeira" => arc(0.49, [0.05, -0.13, 0.18, -0.02], [0.10, 0.28, -0.17, 0.05]),
        "dioneia" => arc(0.35, [-0.07, -0.10, 0.03, -0.04], [0.18, 0.18, 0.05, 0.03]),
        // Trace the cold front, strike a power chord, heave the keg underhand.
        "geada" => arc(0.63, [-0.08, 0.19, -0.06, -0.05], [0.10, -0.23, 0.11, 0.06]),
        "roqueiro" => arc(0.40, [-0.09, 0.21, 0.12, -0.02], [0.15, -0.14, -0.16, 0.06]),
        "bomba" => arc(0.56, [-0.12, -0.14, 0.06, -0.07], [0.17, 0.10, -0.05, 0.10]),
        // Offer the hive, turn the valve, set the two ends of the tripwire.
        "apicultor" => arc(0.50, [0.06, 0.12, -0.10, -0.04], [-0.07, -0.18, 0.13, 0.08]),
        "maquinista" => arc(0.46, [0.03, 0.04, -0.16, -0.06], [-0.09, -0.04, 0.11, 0.03]),
        "arqueiro" => arc(0.61, [-0.04, -0.15, -0.07, -0.03], [0.05, 0.17, 0.08, 0.05]),
        // Remote snapshots can arrive without a named phase. Fall back to
        // a single beat instead of replaying a full rush or a second attack.
        "ninja" => arc(0.43, [0.06, 0.21, -0.07, -0.03], [0.13, -0.22, 0.07, 0.08]),
        "ferreiro" => arc(
            0.59,
            [0.08, -0.11, -0.06, -0.04],
            [0.16, -0.05, -0.04, 0.07],
        ),
        "marujo" => arc(0.55, [0.04, -0.24, -0.04, -0.03], [0.07, 0.25, 0.06, 0.04]),
        "cuspidor" => arc(
            0.38,
            [0.07, -0.03, -0.07, -0.03],
            [-0.13, 0.06, -0.08, 0.06],
        ),
        "medico" => arc(0.42, [-0.03, -0.06, 0.07, -0.06], [0.06, -0.12, 0.03, 0.10]),
        "cartografo" => arc(0.52, [-0.07, 0.10, 0.06, -0.03], [0.09, -0.09, -0.10, 0.06]),
        _ => return None,
    })
}

pub(super) fn sample(id: &str, state: &State) -> Option<Gesture> {
    let pulse = state.skill.max(state.special);
    // Existing rushes and staged poses already carry both rigs through
    // their own recovery, which can outlast the replicated cast pulse.
    if pulse <= 0. || state.dead > 0. || state.ability_pose.is_some() {
        return None;
    }
    let t = (1. - pulse).clamp(0., 1.);
    let motion = keys(id, state.form, t)?;
    let strike = smoothstep(0., 0.4, state.swing) * (1. - smoothstep(1.6, 2., state.swing));
    let attack = state
        .windup
        .max(state.attack)
        .max(state.kick)
        .max(state.aim)
        .max(state.draw);
    let priority = attack
        .max(state.shield_lift)
        .max(state.tow)
        .max(strike)
        .max(state.reload);
    // A snapshot without a phase can follow the final frame of a slide
    // or injection. Settle its fallback before the shortest phase ends.
    let finish = match id {
        "medico" | "cartografo" | "cuspidor" => 1. - smoothstep(0.32, 0.51, t),
        _ => 1.,
    };
    let strength = if state.reduced_motion { 0.4 } else { 1. };
    let weight = strength * (1. - ease(priority)) * finish;
    let motion = motion * weight;
    Some(Gesture {
        turn: motion.truncate(),
        reach: motion.w,
        weight: weight * smoothstep(0., 0.21, t),
    })
}

impl Gesture {
    pub(super) fn torso(self) -> Mat4 {
        let a = self.turn * 0.72;
        Mat4::from_quat(rotation(a.x, a.y, a.z))
    }

    pub(super) fn weapon(self, node: &Node, local: Mat4) -> Mat4 {
        // Keep both palms, supports, charges, sight and emitters on the same
        // root transform. Counterpose the paired pods and the mirrored claws.
        let side = if matches!(node.name.as_str(), "pod-b" | "pitaya-left" | "ninja-left") {
            -1.
        } else {
            1.
        };
        let a = self.turn;
        let shift = Vec3::new(
            side * (0.14 * a.y - 0.10 * a.z),
            -0.20 * a.x + 0.06 * self.reach,
            -self.reach,
        );
        Mat4::from_translation(shift)
            * local
            * Mat4::from_quat(rotation(-0.40 * a.x, side * 0.25 * a.y, side * 0.91 * a.z))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{actor, weapon, PLANT_IDS, UNDEAD_WEAPON_IDS};

    fn world(pulse: f32) -> State {
        State {
            special: pulse,
            ..Default::default()
        }
    }

    #[test]
    fn activation_reaches_both_rigs_and_yields_to_the_sightline() {
        for id in PLANT_IDS.into_iter().chain(UNDEAD_WEAPON_IDS) {
            let active = world(0.60);
            let Some(body) = sample(id, &active) else {
                assert!(matches!(id, "maracuja" | "mergulhador"), "{id}");
                continue;
            };
            let hand = State {
                skill: 0.60,
                ..Default::default()
            };
            let wrist = sample(id, &hand).unwrap();
            assert_eq!(body.turn, wrist.turn, "{id}");
            assert_eq!(body.reach, wrist.reach, "{id}");
            let actor = actor(id);
            let idle = actor.pose(0.3, &State::default());
            let action = actor.pose(0.3, &active);
            assert!(idle.matrices != action.matrices, "{id}");
            assert!(action.matrices.iter().all(|m| m.is_finite()), "{id}");
            let Some(weapon) = weapon(id) else { continue };
            let relaxed = weapon.pose(0.3, &State::default());
            let cast = weapon.pose(0.3, &hand);
            assert!(relaxed.matrices != cast.matrices, "{id}");
            assert!(cast.emitters.iter().all(|m| m.is_finite()), "{id}");
            let focused = State {
                aim: 1.,
                ..Default::default()
            };
            let sight = weapon.pose(0.3, &focused);
            let cast = weapon.pose(0.3, &State { aim: 1., ..hand });
            for (a, b) in sight.emitters.into_iter().zip(cast.emitters) {
                assert!(a.distance(b) < 0.0001, "{id}: {a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn cast_has_soft_endpoints_and_yields_to_gameplay() {
        for id in PLANT_IDS.into_iter().chain(UNDEAD_WEAPON_IDS) {
            let active = world(0.6);
            let Some(full) = sample(id, &active) else {
                continue;
            };
            for pulse in [1., 0.999, 0.001, 0.] {
                let pose = sample(id, &world(pulse)).unwrap_or_default();
                assert!(
                    pose.turn.length() < 0.0001 && pose.reach.abs() < 0.0001,
                    "{id}"
                );
            }
            let gentle = State {
                reduced_motion: true,
                ..active
            };
            assert!(
                sample(id, &gentle).unwrap().turn.length() < full.turn.length(),
                "{id}"
            );
            let dead = State {
                dead: 0.01,
                ..active
            };
            assert!(sample(id, &dead).is_none());
            for state in [
                State { kick: 1., ..active },
                State {
                    windup: 1.,
                    ..active
                },
                State {
                    shield_lift: 1.,
                    ..active
                },
                State {
                    swing: 1.,
                    ..active
                },
            ] {
                let quiet = sample(id, &state).unwrap();
                assert_eq!(quiet.turn, Vec3::ZERO, "{id}");
                assert_eq!(quiet.reach, 0., "{id}");
            }
        }
    }
}
