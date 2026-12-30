//! Brief local feedback for Q powers whose result appears at the target,
//! underfoot or on a teammate. The simulation keeps cast events private.
use super::*;
use broto_sim::space::visible_segment;

pub(super) const DURATION: f32 = 0.36;

impl DrawList {
    pub(super) fn cast(&mut self, game: &Game, muzzle: Vec3, left: f32, view: EffectView) {
        if game.player.hp <= 0. || game.hidden() || !muzzle.is_finite() {
            return;
        }
        let eye = game.eye();
        // First person passes the projected hand socket at ~0.90 m depth.
        // Keep the same silhouette on that ray without filling the lens.
        let scale = if view.first_person { 0.113 } else { 0.235 };
        let reach = 1.56 * scale;
        let distance = eye.distance(muzzle);
        if !(0.25..2.65).contains(&distance)
            || !visible_segment(&game.world.obstacles, eye, muzzle, 0.)
            || !game
                .world
                .can_stand_height(muzzle - Vec3::Y * reach, reach, 2. * reach)
        {
            return;
        }

        let age = 1. - left / DURATION;
        let fade = (left * 5.).min(1.);
        let u = if view.reduced_motion { 0.36 } else { age };
        let open = 1. - (1. - u).powi(3);
        let frame =
            Quat::from_rotation_y(-game.player.yaw) * Quat::from_rotation_x(game.player.pitch);
        let at = |p: Vec3| muzzle + frame * (p * scale);
        let tint = color(&game.hero.color);
        let ivory = color("#fff5cf");
        let mut blade = |a: Vec3, b: Vec3, width: f32, tone: Vec3| {
            let d = b - a;
            let q = Quat::from_rotation_arc(Vec3::Y, d.normalize());
            self.add(
                CHIP,
                at((a + b) * 0.5),
                v(width, d.length() * 0.5, width * 0.62) * scale,
                tone,
                frame * q,
                0.87 * fade,
            );
        };
        let root = v(0., 0., -0.08);
        let simple = view.simple();
        match game.hero.id.as_str() {
            "bambu" => {
                // Two short leaves part to expose the longer cutting edge.
                for side in [-1., 1.] {
                    let tip = v(side * (0.24 + 0.52 * open), 0.55, -0.36);
                    blade(root, tip, 0.14, tint);
                    if !simple {
                        blade(root, tip * 0.85 + Vec3::Z * 0.035, 0.032, ivory);
                    }
                }
                blade(
                    root,
                    v(0., 0.6 + 0.48 * open, -0.48),
                    0.072,
                    color("#e4ff89"),
                );
            }
            "pimenta" => {
                // Unlit seed kernels lift off the snout. Fire only starts on contact.
                for i in 0..if simple { 2 } else { 5 } {
                    let x = (i as f32 * 2.4).cos();
                    let p = v(
                        x * (0.18 + 0.46 * u),
                        0.10 + u * (1.1 - 0.13 * i as f32),
                        -0.18,
                    );
                    blade(
                        p,
                        p + v(0.09 * x, 0.28, -0.06),
                        0.076,
                        if i % 2 == 0 { ivory } else { tint },
                    );
                }
            }
            "lirio" | "vitoria" => {
                // The frozen bud grows vertically. The water lily folds flat.
                let frost = game.hero.id == "lirio";
                let count = if simple { 3 } else { 5 };
                for i in 0..count {
                    let a = i as f32 * TAU / count as f32;
                    let axis = v(a.cos(), 0., a.sin());
                    let spread = if frost { 0.38 } else { 0.82 } * open;
                    let lift = if frost {
                        0.56 + 0.46 * open
                    } else {
                        0.70 - 0.42 * open
                    };
                    let end = root + axis * spread + Vec3::Y * lift;
                    blade(
                        root,
                        end,
                        if frost { 0.10 } else { 0.19 },
                        if i % 2 == 0 { tint } else { ivory },
                    );
                }
                blade(
                    root,
                    v(0., if frost { 1.29 } else { 0.53 }, -0.12),
                    0.13,
                    color(if frost { "#e9ffff" } else { "#ff9fcf" }),
                );
            }
            "cebola" => {
                // Two layers close, outside first, with the seam at the tip.
                for side in [-1., 1.] {
                    for i in 0..2 {
                        let r = 1. - 0.35 * i as f32;
                        let joint = root + v(side * (0.91 - 0.31 * open), 0.42, 0.) * r;
                        let tip = root + v(side * 0.51 * (1. - open), 1.05, 0.) * r;
                        let c = if i == 0 { tint } else { color("#ffe4ff") };
                        blade(root, joint, 0.10, c);
                        blade(joint, tip, 0.09, c);
                    }
                }
            }
            "bananeira" => {
                for i in [-1., 0., 1.] {
                    let seam = v(i * 0.17, 0.36, -0.26);
                    let tip = seam + v(i * (0.14 + open * 0.57), 0.47 - open * 0.82, -0.29);
                    blade(root, seam, 0.12, ivory);
                    blade(seam, tip, 0.129, tint);
                }
            }
            "coco" => {
                // The two gate panels snap shut around a fibre latch.
                for side in [-1., 1.] {
                    let hinge = v(side * 0.58, 0.42, -0.2);
                    let latch = v(side * (0.05 + 0.26 * (1. - open)), 0.42, -0.24);
                    blade(hinge - Vec3::Y * 0.40, hinge + Vec3::Y * 0.40, 0.13, tint);
                    blade(hinge + Vec3::Y * 0.28, latch, 0.09, ivory);
                    blade(hinge - Vec3::Y * 0.28, latch, 0.09, ivory);
                }
            }
            "geada" => {
                let bud = root + Vec3::Y * (0.33 + 0.32 * open);
                for i in 0..6 {
                    let turn = Quat::from_rotation_z(i as f32 * TAU / 6.);
                    let arm = turn * Vec3::Y * (0.35 + 0.29 * open);
                    blade(bud, bud + arm, 0.067, tint);
                    if !simple {
                        for side in [-1., 1.] {
                            let branch = turn * v(side * 0.16, 0.18, 0.);
                            blade(
                                bud + arm * 0.53,
                                bud + arm * 0.53 + branch,
                                0.036,
                                color("#e0ffff"),
                            );
                        }
                    }
                }
            }
            "apicultor" => {
                let cells = if simple { 1 } else { 3 };
                for i in 0..cells {
                    let center =
                        root + v((i as f32 - 1.) * 0.47 * open, 0.38 + i as f32 * 0.28, 0.);
                    let corner = |j: i32| {
                        let a = TAU * j as f32 / 6.;
                        center + v(a.cos(), a.sin(), 0.) * 0.306
                    };
                    for j in 0..6 {
                        blade(
                            corner(j),
                            corner(j + 1),
                            0.052,
                            if j < 3 { ivory } else { tint },
                        );
                    }
                }
            }
            "arqueiro" => {
                // A taut length of cord between two brass arrowheads.
                let span = 0.30 + 0.61 * open;
                let end = v(0., 0.35, -0.25);
                blade(end - Vec3::X * span, end + Vec3::X * span, 0.032, ivory);
                for side in [-1., 1.] {
                    let p = end + Vec3::X * span * side;
                    blade(
                        p - Vec3::Y * 0.21,
                        p + Vec3::Y * 0.38,
                        0.088,
                        color("#ffca68"),
                    );
                }
            }
            "medico" => {
                let p = root + Vec3::Y * (0.33 + 0.47 * open);
                for axis in [Vec3::X, Vec3::Y] {
                    blade(p - axis * 0.46, p + axis * 0.46, 0.16, tint);
                    if !simple {
                        let front = p + Vec3::Z * 0.09;
                        blade(
                            front - axis * 0.35,
                            front + axis * 0.35,
                            0.069,
                            color("#edfffa"),
                        );
                    }
                }
            }
            "cartografo" => {
                let center = root + Vec3::Y * 0.48;
                let needle = Quat::from_rotation_z(1.1 * (1. - open) + 0.27);
                for axis in [Vec3::X, Vec3::Y] {
                    let edge = needle * axis * if axis == Vec3::X { 0.43 } else { 0.84 };
                    blade(center - edge, center, 0.135, color("#ff955b"));
                    blade(center, center + edge, 0.135, tint);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broto_sim::{data, Input, Obstacle};

    fn arena() -> Game {
        let mut g = Game::new(
            broto_sim::Config {
                mode: "treino".into(),
                plant: "bambu".into(),
                ..Default::default()
            },
            15,
        );
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.world.bases = None;
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.grounded = true;
        g
    }

    #[test]
    fn local_q_tracks_the_animated_socket_then_expires() {
        let mut g = arena();
        g.step(
            1. / 60.,
            &Input {
                power: true,
                ..Default::default()
            },
        );
        let cast = g.events.iter().find(|e| e.kind == "cast").unwrap();
        let mut props = Props::with_meshes(Vec::new());
        let muzzle = g.eye() - Vec3::Z;
        let mut remote = cast.clone();
        remote.actor = Some(23);
        props.event(&g, &remote, muzzle);
        assert_eq!(props.cast_left, 0.);
        props.event(&g, cast, muzzle);
        assert_eq!(props.cast_left, DURATION);

        let mut draw = DrawList(Vec::new());
        let view = EffectView::external(true);
        draw.cast(&g, muzzle, props.cast_left, view);
        assert!(!draw.0.is_empty());
        let first = draw.0[0].transform;
        draw.0.clear();
        draw.cast(&g, muzzle + Vec3::X, DURATION * 0.3, view);
        let last = draw.0[0].transform;
        assert_eq!(first.y_axis, last.y_axis);
        assert!((last.w_axis - first.w_axis - Vec3::X.extend(0.)).length() < 0.0001);
        assert!(draw.0[0].opacity < 0.87);

        for _ in 0..5 {
            props.frame(&g, 0.1, &[], muzzle, true);
        }
        assert!(props.cast_left <= 0.);
    }

    #[test]
    fn cast_particles_keep_a_small_footprint_and_clear_cover_in_both_views() {
        let mut g = arena();
        let content = data();
        let mut draw = DrawList(Vec::new());
        for id in [
            "pimenta",
            "bambu",
            "lirio",
            "cebola",
            "coco",
            "vitoria",
            "bananeira",
            "geada",
            "apicultor",
            "arqueiro",
            "medico",
            "cartografo",
        ] {
            g.hero = content
                .plants
                .iter()
                .chain(&content.fighters)
                .find(|h| h.id == id)
                .unwrap();
            for first_person in [false, true] {
                let muzzle = g.eye() + v(0.28, -0.22, -0.90);
                let limit = if first_person { 0.18 } else { 0.37 };
                for reduced_motion in [false, true] {
                    let view = EffectView {
                        first_person,
                        reduced_motion,
                        low_detail: false,
                    };
                    for left in [DURATION, 0.19, 0.01] {
                        draw.0.clear();
                        draw.cast(&g, muzzle, left, view);
                        assert!((1..=18).contains(&draw.0.len()), "{id}");
                        for part in &draw.0 {
                            assert!(part.is_particle() && part.transform.is_finite(), "{id}");
                            assert!(
                                part.transform.w_axis.truncate().distance(muzzle) < limit,
                                "{id}"
                            );
                        }
                    }
                }
            }
        }
        draw.0.clear();
        let eye = g.eye();
        g.world.obstacles.push(Obstacle {
            x: eye.x,
            z: eye.z - 0.5,
            w: 2.,
            d: 0.1,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        for depth in [0.40, 1., 0.] {
            draw.cast(&g, eye - Vec3::Z * depth, DURATION, EffectView::default());
        }
        assert!(draw.0.is_empty());
    }
}
