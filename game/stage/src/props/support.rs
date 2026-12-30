//! A short, local response to a real heal or shield gain. The particles
//! start at the recipient, so they never imply a weapon fired through them.
use super::*;

impl DrawList {
    pub(super) fn support_pulse(&mut self, g: &Game, e: &Effect, age: f32, view: EffectView) {
        let eye = g.eye();
        let fade = if view.first_person {
            ((e.pos.distance(eye) - 1.05) / 0.8).clamp(0., 1.)
        } else {
            1.
        };
        if fade <= 0. {
            return;
        }
        let (main, highlight) = match e.style.as_str() {
            "maracuja" => ("#c58afa", "#fff2af"),
            "lavanda" => ("#ad72ec", "#ffdbff"),
            "hortela" => ("#64edaa", "#cdff9b"),
            "vitoria" => ("#60edde", "#ffb6d9"),
            "medico" => ("#46e3a4", "#d3fff5"),
            "roqueiro" => ("#71ebff", "#efa9ff"),
            "cartografo" => ("#ffb94e", "#fff391"),
            "apicultor" => ("#f5a32f", "#ffdf75"),
            _ => return,
        };
        let main = color(main);
        let edge = color(highlight);
        let n = if view.simple() { 3 } else { 5 };
        let wind = e.style == "maracuja";
        let motion = if view.reduced_motion { 0.12 } else { 1. };
        for j in 0..n {
            // Separate wavelets rise at slightly different times and heights.
            let u = ((age - 0.037 * j as f32) / 0.85).clamp(0., 1.);
            let rise = (u * (2. - u) - 0.5) * motion;
            let alpha = (u * TAU * 0.5).sin().max(0.).sqrt() * fade;
            if alpha <= 0.01 {
                continue;
            }
            let angle = e.phase + j as f32 * 2.4 + rise * if wind { 2.35 } else { 0.62 };
            let normal = v(angle.sin(), 0., angle.cos());
            let at = e.pos
                + normal * (0.58 + 0.12 * rise)
                + Vec3::Y * (rise * 0.85 - 0.14 + (j as f32 * 2.2).cos() * 0.18);
            let q = Quat::from_rotation_y(angle);
            let s = 0.6 + 0.4 * alpha;
            match e.style.as_str() {
                "medico" => {
                    for size in [v(0.16, 0.05, 0.035), v(0.05, 0.16, 0.035)] {
                        self.add(PLUS, at, size * s, main, q, alpha * 0.87);
                    }
                }
                "roqueiro" => {
                    for k in -1i32..=1 {
                        let height = 0.14 + 0.065 * (k as f32 * 2. + rise * 9.).cos();
                        self.add(
                            LIGHT,
                            at + q * Vec3::X * (k as f32 * 0.063),
                            v(0.017, height * 0.55, 0.017) * s,
                            main.lerp(edge, (k + 1) as f32 * 0.5),
                            q,
                            alpha,
                        );
                    }
                }
                "apicultor" | "cartografo" => {
                    let honey = e.style == "apicultor";
                    let size = if honey {
                        v(0.086, 0.08, 0.037)
                    } else {
                        v(0.048, 0.14, 0.038)
                    };
                    self.add(CHIP, at, size * s, main, q, alpha * 0.8);
                    self.add(CHIP, at + normal * 0.03, size * (s * 0.55), edge, q, alpha);
                }
                _ => {
                    // Fan out a pair of mint leaves, a lily cup, lavender buds,
                    // or a tumbling petal carried by Serena's breeze.
                    let lean = match e.style.as_str() {
                        "hortela" => 0.87,
                        "vitoria" => 0.53,
                        "lavanda" => 0.26,
                        _ => 0.17,
                    };
                    let turn = q * Quat::from_rotation_z(if wind { 1.05 + rise } else { 0. });
                    for side in [-1., 1.] {
                        let blade = turn * Quat::from_rotation_z(lean * side);
                        let tip = at + blade * Vec3::Y * 0.085 * s;
                        self.add(
                            CHIP,
                            tip,
                            v(0.054, 0.112, 0.023) * s,
                            main.lerp(edge, if side > 0. { 0.46 } else { 0. }),
                            blade,
                            alpha * 0.84,
                        );
                    }
                    if wind && !view.simple() {
                        // Broken, tapering pollen trails follow each petal's curl.
                        for k in 1..=3 {
                            let d = 0.097 * k as f32;
                            let tail = at + q * v(-d, -d * (0.4 + 0.6 * d), -d * d);
                            self.fade(
                                LIGHT,
                                tail,
                                Vec3::splat(0.028 - d * 0.061),
                                edge,
                                alpha * (1. - 2. * d),
                            );
                        }
                    }
                }
            }
            self.fade(GLOW, at, Vec3::splat(0.106 * s), edge, 0.24 * alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn support_never_draws_an_arc_to_the_caster_or_across_the_camera() {
        let game = Game::new(broto_sim::Config::default(), 83);
        let mut props = Props::with_meshes(Vec::new());
        let mut draw = DrawList(Vec::new());
        for id in [
            "maracuja",
            "lavanda",
            "vitoria",
            "hortela",
            "medico",
            "roqueiro",
            "cartografo",
            "apicultor",
        ] {
            for near in [false, true] {
                let p = game.eye() + Vec3::Z * if near { 0.1 } else { 6. };
                let e = Event {
                    kind: "support_pulse".into(),
                    style: id.into(),
                    actor: Some(0),
                    pos: p,
                    ..Default::default()
                };
                props.event(&game, &e, game.eye());
                let mut pulse = props.effects.pop().unwrap();
                assert!(!pulse.weapon);
                pulse.life *= 0.5;
                for reduced in [false, true] {
                    draw.0.clear();
                    props.effects.push(pulse);
                    props.fx(
                        &mut draw,
                        &game,
                        0.,
                        EffectView {
                            first_person: true,
                            reduced_motion: reduced,
                            low_detail: false,
                        },
                    );
                    pulse = props.effects.pop().unwrap();
                    assert_eq!(draw.0.is_empty(), near, "{id}");
                    assert!(draw.0.iter().all(|i| i.mesh != LINE
                        && i.mesh != RING
                        && i.transform.w_axis.truncate().distance(p) < 1.2));
                }
            }
        }
    }
}
