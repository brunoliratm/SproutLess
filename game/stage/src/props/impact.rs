//! Secondary effects stay on the incident side of the surface. Each fragment
//! starts at the actual contact and fades before it can obscure the sight.
use super::*;
use shots::clipped_end;

impl DrawList {
    pub(super) fn splinters(
        &mut self,
        game: &Game,
        e: &Effect,
        end: Vec3,
        axis: Vec3,
        tint: Vec3,
        f: f32,
    ) {
        let u = 1. - f;
        let frame = Quat::from_rotation_arc(Vec3::Y, axis);
        let count = match e.style.as_str() {
            "ice" | "geada" | "lirio" => 6,
            "abacaxi" => 4,
            _ => 3,
        };
        let fade = f * f * (3. - 2. * f);
        for i in 0..count {
            let angle = e.phase + i as f32 * TAU / count as f32;
            let radial = frame * v(angle.cos(), 0., angle.sin());
            let travel = if i % 2 == 0 { 0.47 } else { 0.32 };
            let direction = (radial - axis * 0.57).normalize();
            let offset = direction * (0.126 + travel * (1. - f * f)) - Vec3::Y * (u * u * 0.23);
            let tip = clipped_end(game, end, end + offset);
            if tip.distance_squared(end) < 0.006 {
                continue;
            }
            let orient =
                Quat::from_rotation_arc(Vec3::Y, direction) * Quat::from_rotation_x(u * 4. + angle);
            match e.style.as_str() {
                "ice" | "geada" | "lirio" => {
                    let c = if i % 2 == 0 { tint } else { color("#ebfeff") };
                    self.shot_line(end.lerp(tip, 0.37), tip, 0.016, c, fade);
                    self.add(
                        CHIP,
                        tip,
                        v(0.027, 0.072, 0.022) * f,
                        c,
                        orient,
                        0.93 * fade,
                    );
                }
                "milho" | "kernel" => {
                    // A popped grain opens into two lobes and a golden centre.
                    let radius = (0.020 + 0.019 * (u * 5.).min(1.)) * f.sqrt();
                    self.fade(LIGHT, tip, Vec3::splat(radius), tint, 0.95 * fade);
                    for side in [-1., 1.] {
                        let at = tip + orient * v(side * 0.66, 0.8, 0.) * radius;
                        self.fade(
                            LIGHT,
                            at,
                            Vec3::splat(radius * 0.87),
                            color("#fff1b6"),
                            0.94 * fade,
                        );
                    }
                }
                "honey" | "apicultor" => {
                    self.shot_line(end.lerp(tip, 0.30 + 0.7 * u), tip, 0.013, tint, fade);
                    self.add(
                        LIGHT,
                        tip,
                        v(0.032, 0.049, 0.032) * f,
                        tint,
                        orient,
                        0.93 * fade,
                    );
                }
                "lavanda" | "maracuja" | "hortela" => {
                    self.add(
                        CHIP,
                        tip,
                        v(0.046, 0.102, 0.014) * f,
                        tint,
                        orient,
                        0.89 * fade,
                    );
                    self.shot_line(end.lerp(tip, 0.60), tip, 0.012, Vec3::ONE, fade * 0.75);
                }
                "abacaxi" | "cacau" => {
                    let c = if i == 1 && e.style == "abacaxi" {
                        color("#a0f53b")
                    } else {
                        tint
                    };
                    self.add(
                        CHIP,
                        tip,
                        v(0.036, 0.055, 0.029) * f,
                        c,
                        orient,
                        0.96 * fade,
                    );
                    self.shot_line(
                        end.lerp(tip, 0.46),
                        tip,
                        0.015,
                        c.lerp(Vec3::ONE, 0.54),
                        fade,
                    );
                }
                _ => self.shot_line(end.lerp(tip, 0.5), tip, 0.016, tint, fade),
            }
        }
    }

    fn tongue(&mut self, a: Vec3, b: Vec3, radius: f32, roll: f32, fade: f32) {
        let delta = b - a;
        let length = delta.length();
        if length < 0.04 {
            return;
        }
        let rotation =
            Quat::from_rotation_arc(Vec3::Y, delta / length) * Quat::from_rotation_y(roll);
        let r = radius.min(length * 0.32);
        self.add(
            FLAME,
            (a + b) * 0.5,
            v(r, length, r),
            Vec3::ONE,
            rotation,
            fade,
        );
    }

    pub(super) fn flame(
        &mut self,
        game: &Game,
        e: &Effect,
        mouth: Vec3,
        end: Vec3,
        f: f32,
        reduced: bool,
    ) {
        let u = if reduced { 0. } else { 1. - f };
        let glow = f * (0.46 + 0.54 * f);
        let phase = if reduced { 0. } else { e.phase };
        let ember = color("#ff761e");
        let external = e.shooter.is_some_and(|id| id != 0);
        let root = if external {
            shots::safe_origin(game, e.a, mouth, e.a)
        } else {
            e.a
        };
        let shift = root - e.a;
        let neck = (1.05 + shift.length() * 0.75).min(1.65);
        let bend = |point: Vec3| {
            let u = (point.distance(e.a) / neck).clamp(0., 1.);
            point + shift * (1. - u * u * (3. - 2. * u))
        };
        // The eight outer streams are clipped separately at launch. A pillar
        // cutting off the central flame can still leave either flank open.
        let step = if reduced { 6 } else { 3 };
        for (i, &edge) in e.sweep.iter().enumerate().step_by(step) {
            let ray = edge - e.a;
            let length = ray.length();
            if length < 0.60 {
                continue;
            }
            let tick = phase + i as f32 * 1.92 + u * 4.3;
            let spread = (length / 8.).min(1.);
            let width = (0.060 + 0.102 * spread) * (0.66 + 0.34 * f);
            let pos = |t: f32| bend(e.a + ray * t);
            for j in 0..if reduced { 2 } else { 3 } {
                let t = 0.17
                    + j as f32 * if reduced { 0.57 } else { 0.295 }
                    + 0.09 * (tick + j as f32 * 2.2).sin();
                let a = pos(t - 0.065);
                let b = pos((t + 0.16).min(1.));
                let (a, b) = if shift.length_squared() > 1.0e-6 && (t - 0.065) * length < neck {
                    let a = clipped_end(game, root, a);
                    (a, clipped_end(game, a, b))
                } else {
                    (a, b)
                };
                self.tongue(a, b, width * (0.6 + t), tick + t, 0.55 * glow);
                if j > 0 && !reduced {
                    let (a, b) = if shift.length_squared() > 1.0e-6 && (t - 0.065) * length < neck {
                        (a.lerp(b, 0.29), a.lerp(b, 0.56))
                    } else {
                        (pos(t), pos(t + 0.063))
                    };
                    self.shot_line(a, b, 0.022, ember, 0.65 * glow);
                }
            }
        }
        // Stagger the core and its forked wisps. Recheck the short curved
        // segments, since a pillar can split the flame during its lifetime.
        let Some(axis) = (end - e.a).try_normalize() else {
            return;
        };
        let right = axis.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(axis);
        let n = if reduced { 5 } else { 8 };
        let length = end.distance(e.a);
        let hot = color("#ffe97b");
        if external {
            // A continuous hot throat follows the recoiling mouth throughout
            // the jet. Only its first metre bends; the cone and all of its
            // collision-clipped far contacts remain where the shot occurred.
            let throat = clipped_end(game, root, bend(e.a + axis * length.min(0.61)));
            let start = self.0.len();
            self.tongue(root, throat, 0.077, phase + u * 3., glow * 0.93);
            self.shot_line(root, throat, 0.036, hot, f * 0.92);
            self.mark_emitters(start, true);
        }
        for j in 0..n {
            let t = j as f32 / n as f32;
            let t2 = ((j as f32 + 1.72) / n as f32).min(1.);
            let roll = phase + 6.8 * t + u * 4.2;
            let radius =
                (0.091 + (length * t * 0.35).min(1.) * (0.183 + 0.093 * u)).min(length * 0.14);
            let sway = right * roll.cos() + up * (roll.sin() + u);
            let base = if external && j == 0 {
                root
            } else {
                clipped_end(game, root, bend(e.a.lerp(end, t) + sway * radius * 0.20))
            };
            let tip = clipped_end(game, base, bend(e.a.lerp(end, t2) + sway * radius * 0.69));
            let start = self.0.len();
            self.tongue(base, tip, radius, roll, glow * 0.89);
            self.mark_emitters(start, external && j == 0);
            let start = self.0.len();
            self.shot_line(base, base.lerp(tip, 0.62), radius * 0.23, hot, f * 0.73);
            self.mark_emitters(start, external);
            if !reduced {
                let dir = up * (0.68 + roll.cos() * 1.25) + right * roll.sin() * 1.3;
                let branch = base.lerp(tip, 0.28 + 0.12 * roll.sin());
                let fork = clipped_end(game, branch, tip + dir * radius);
                self.tongue(branch, fork, radius * 0.66, roll + 1.37, glow * 0.86);
                self.fade(GLOW, branch, Vec3::splat(1.3 * radius), ember, 0.29 * glow);
                if j % 2 == 0 {
                    let spark = clipped_end(game, fork, fork + up * radius * 0.55);
                    self.shot_line(fork.lerp(spark, 0.56), spark, 0.021, hot, 0.85 * glow);
                }
            }
        }
    }
}

impl DrawList {
    fn bite(&mut self, game: &Game, e: &Effect, f: f32, reduced: bool) {
        let radius = e.radius.clamp(0.34, 0.74);
        let size = radius + 0.055;
        let toward = -e.a;
        let frame = Quat::from_rotation_y(toward.x.atan2(toward.z));
        let opening = if reduced {
            0.
        } else {
            ((f - 0.72) / 0.28).max(0.).powi(2)
        };
        // The two leaves hinge at the flanks. The tips reach the near
        // surface first, then the rows of cilia mesh across the chest.
        // Pull the thicker outer margin clear as it rotates into the body.
        let center = e.pos + e.a * (e.radius.min(radius) - 0.24 * size * opening);
        let depth = if e.radius < 0.1 { 0.10 } else { 1. };
        for sign in [-1., 1.] {
            let origin = center + Vec3::Y * (size * 0.36 * opening * sign);
            let turn = frame
                * Quat::from_rotation_x(-0.34 * sign * opening)
                * Quat::from_rotation_z(if sign < 0. { TAU * 0.5 } else { 0. });
            let scale = v(size, size, size * depth);
            // Keep each continuous blade on the incident side of nearby
            // cover. Scale about the original hit, including the hinge.
            let mut clear = 1_f32;
            for x in [-1., -0.5, 0., 0.5, 1.] {
                let (sin, cos) = (x * trap::SPAN).sin_cos();
                let tip = origin + turn * (scale * v(sin, 0.56, cos));
                let ray = tip - e.pos;
                let end = clipped_end(game, e.pos, tip);
                clear = clear.min(end.distance(e.pos) / ray.length().max(0.001));
            }
            self.add(
                TRAP_LEAF,
                e.pos.lerp(origin, clear),
                scale * clear,
                Vec3::ONE,
                turn,
                0.96 * (f * 1.65).min(1.),
            );
        }
    }

    fn shadow_cut(&mut self, game: &Game, e: &Effect, f: f32, reduced: bool) {
        // The steel swing already marks contact. Its echo travels out to
        // full reach, losing blocked sections instead of bending around cover.
        let front = if reduced { 1. } else { (1. - f) * 1.55 };
        let alpha = (f * 2.4).min(1.);
        let mut previous = None;
        for (i, stop) in e.sweep.iter().enumerate() {
            let s = 2. * i as f32 / (e.sweep.len() - 1) as f32 - 1.;
            let crest = 1. - s * s;
            let distance = e.radius * (0.44 + 0.56 * front.min(1.) - 0.085 * s * s);
            let ray = *stop - e.pos;
            if ray.length() + 0.05 < distance {
                previous = None;
                continue;
            }
            let point = e.pos + ray.normalize_or_zero() * (distance - 0.045).max(0.);
            if let Some(a) = previous {
                if broto_sim::space::visible_segment(&game.world.obstacles, a, point, 0.018) {
                    let width = 0.016 + 0.042 * crest;
                    self.shot_line(a, point, width, e.color, alpha * 0.79);
                    if !reduced {
                        self.shot_line(a, point, width * 0.32, color("#f1dcff"), alpha);
                    }
                }
            }
            previous = Some(point);
        }
    }

    pub(super) fn close_attack(&mut self, game: &Game, e: &Effect, f: f32, reduced: bool) {
        let u = 1. - f;
        let right = e.a.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = Vec3::Y;
        let white = e.color.lerp(Vec3::ONE, 0.73);
        if e.kind == "bite" {
            self.bite(game, e, f, reduced);
        } else if e.style == "shadow_cut" {
            self.shadow_cut(game, e, f, reduced);
        } else if e.kind == "clash" {
            // Contact marks belong to hits, never to empty swings.
            let heavy = matches!(e.style.as_str(), "ferreiro" | "bruto" | "mineiro");
            let pull = e.style == "marujo";
            let marks = if reduced {
                3
            } else if heavy {
                8
            } else {
                5
            };
            let c = if heavy {
                color("#ffb13e")
            } else if pull {
                color("#88f1ff")
            } else {
                e.color
            };
            for i in 0..marks {
                let angle = e.phase + TAU * i as f32 / marks as f32;
                let dir = right * angle.cos() + up * angle.sin();
                let radius = if heavy { 0.58 } else { 0.38 };
                let reach = if i % 2 == 0 { radius } else { radius * 0.66 };
                let offset = dir * (reach * (1. - 0.61 * f * f))
                    - e.a * (0.08 + if pull { 0.61 * u } else { 0.24 * u });
                let tip = clipped_end(game, e.pos, e.pos + offset - up * u * u * 0.19);
                let a = e.pos.lerp(tip, 0.26 + 0.51 * u);
                self.shot_line(a, tip, 0.047 * f, c, 0.96 * f);
                if !reduced {
                    self.shot_line(a, tip, 0.018 * f, Vec3::ONE, f);
                }
            }
        } else {
            // Freeze the sampled arc at release, then draw only the crest.
            // The different silhouettes also read from a side view.
            let blades: &[f32] = match e.style.as_str() {
                "pitaya" => &[-0.118, 0., 0.118],
                "vitoria" => &[0., 0.086],
                _ => &[0.],
            };
            for (i, pair) in e.sweep.windows(2).enumerate() {
                let t = (i as f32 + 0.5) / (e.sweep.len() - 1) as f32;
                let edge = (t * TAU * 0.5).sin();
                let alpha = (1. - (t - 0.35 - u * 0.77).abs() * 1.88).clamp(0., 1.) * f;
                if alpha < 0.04 || pair[0].distance_squared(pair[1]) > 0.5 {
                    continue;
                }
                for &dy in blades {
                    let offset = match e.style.as_str() {
                        "ferreiro" => 0.26 - 0.51 * t,
                        "pitaya" => dy + 0.37 * (t - 0.5),
                        "marujo" => 0.16 * edge - 0.11,
                        _ => dy,
                    };
                    let shift = |p: Vec3| clipped_end(game, e.pos, p + up * offset);
                    let a = shift(pair[0]);
                    let b = shift(pair[1]);
                    if a.distance_squared(b) > 0.5 {
                        continue;
                    }
                    let width = match e.style.as_str() {
                        "ferreiro" => 0.097,
                        "pitaya" => 0.032,
                        "vitoria" if dy != 0. => 0.021,
                        _ => 0.058,
                    } * edge;
                    self.shot_line(a, b, width, e.color, alpha * 0.86);
                    if dy == 0. && !reduced {
                        self.shot_line(a, b, width * 0.35, white, alpha);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_cut_advances_to_full_range_on_the_swing_side_and_breaks_at_cover() {
        let mut g = Game::new(broto_sim::Config::default(), 15);
        g.world.obstacles.clear();
        let mut props = Props::new();
        for n in [0, 1] {
            let event = Event {
                kind: "slash".into(),
                name: "shadow_cut".into(),
                pos: Vec3::Y,
                a: Vec3::NEG_Z,
                color: "#bd89ff".into(),
                r: 4.6,
                value: 0.44,
                n,
                ..Default::default()
            };
            props.event(&g, &event, Vec3::ZERO);
            let e = props.effects.last().unwrap();
            assert_eq!(e.sweep[0].x > 0., n == 0);
            let reach = |life, reduced| {
                let mut draw = DrawList(Vec::new());
                draw.close_attack(&g, e, life, reduced);
                draw.0
                    .iter()
                    .map(|i| -i.transform.w_axis.z)
                    .fold(0., f32::max)
            };
            assert!(reach(1., false) < 2.1);
            assert!(reach(0.3, false) > 4.5);
            assert_eq!(reach(1., true), reach(0.3, true));
            g.world.obstacles.push(broto_sim::Obstacle {
                shape: 0,
                x: 0.,
                z: -2.5,
                w: 6.,
                d: 0.16,
                base: 0.,
                h: 3.,
            });
            props.event(&g, &event, Vec3::ZERO);
            let mut draw = DrawList(Vec::new());
            draw.close_attack(&g, props.effects.last().unwrap(), 0.3, false);
            assert!(draw.0.is_empty());
            g.world.obstacles.clear();
        }
    }

    #[test]
    fn bite_effect_only_replaces_the_hidden_local_mouth() {
        let mut game = Game::new(broto_sim::Config::default(), 15);
        game.world.obstacles.clear();
        let mut props = Props::new();
        let hits = [0, 23].map(|id| Event {
            kind: "bite".into(),
            a: Vec3::X,
            pos: v(1., 1., 0.),
            r: 0.48,
            actor: Some(id),
            ..Default::default()
        });
        let jaws = |draw: Vec<Instance>| {
            draw.into_iter()
                .filter(|item| item.mesh == TRAP_LEAF)
                .collect::<Vec<_>>()
        };
        // Both hits are visible, but the external camera already sees the bodies.
        assert!(jaws(props.frame(&game, 0., &hits, game.eye(), false)).is_empty());
        let view = EffectView {
            first_person: true,
            low_detail: true,
            reduced_motion: false,
        };
        let open = jaws(props.frame_in_view(&game, 0.07, &[], game.eye(), view));
        let shut = jaws(props.frame_in_view(&game, 0., &[], game.eye(), view));
        assert_eq!((open.len(), shut.len()), (2, 2));
        assert_ne!(open[0].transform, shut[0].transform);
        assert!(jaws(props.frame(&game, 0., &[], game.eye(), true)).is_empty());
    }

    #[test]
    fn bite_wraps_the_flank_and_closes_without_crossing_the_body() {
        let mut game = Game::new(broto_sim::Config::default(), 15);
        game.world.obstacles.clear();
        let mut props = Props::new();
        let center = v(2.2, 1., 0.);
        let radius = 0.48;
        let event = Event {
            kind: "bite".into(),
            a: Vec3::X,
            pos: center - Vec3::X * radius,
            b: center,
            r: radius,
            ..Default::default()
        };
        props.event(&game, &event, game.eye());
        let gap = |life, reduced| {
            let mut draw = DrawList(Vec::new());
            draw.close_attack(&game, &props.effects[0], life, reduced);
            let mut height = 0_f32;
            let mut wrapped = false;
            assert_eq!(draw.0.len(), 2);
            for item in draw.0 {
                assert_eq!(item.mesh, TRAP_LEAF);
                let mesh = &props.meshes[item.mesh];
                for vertex in &mesh.vertices {
                    let p = item.transform.transform_point3(Vec3::from_slice(vertex)) - center;
                    assert!(p.is_finite() && p.x.hypot(p.z) >= radius, "{p:?}");
                    wrapped |= p.x > 0.;
                    height = height.max(p.y.abs());
                }
            }
            assert!(wrapped);
            height
        };
        assert!(gap(1., false) > gap(0.66, false) + 0.2);
        assert_eq!(gap(1., true), gap(0.66, true));
    }
}
