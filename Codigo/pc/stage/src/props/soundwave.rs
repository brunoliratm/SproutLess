//! Sound and fire both strike in a cone. Sample the rim at release to keep
//! its original bearing as the shooter turns.
use super::*;
use broto_sim::space::visible_segment;

const SAMPLES: usize = 24;

pub(super) fn cone_rim(game: &Game, origin: Vec3, e: &Event) -> Vec<Vec3> {
    let Some(axis) = (e.b - e.a).try_normalize() else {
        return vec![];
    };
    let side = axis.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = side.cross(axis);
    let (width, depth) = e.value.sin_cos();
    (0..SAMPLES)
        .map(|i| {
            let (y, x) = (i as f32 * TAU / SAMPLES as f32).sin_cos();
            let ray = axis * depth + (side * x + up * y) * width;
            // Clip both the gameplay cone and the offset to the weapon.
            let end = shots::clipped_end(game, e.a, e.a + ray * e.r);
            shots::clipped_end(game, origin, end)
        })
        .collect()
}

impl DrawList {
    pub(super) fn soundwave(&mut self, game: &Game, e: &Effect, f: f32, reduced: bool) {
        if e.sweep.is_empty() {
            return;
        }
        let time = if reduced { 0. } else { 1. - f };
        let tint = e.color.lerp(Vec3::ONE, 0.19);
        let fade = f * (0.52 + 0.48 * f);
        // A small pick flash, then interrupted arcs. Leave the centre and
        // the gaps between the arcs empty even at point blank.
        if e.shooter != Some(0) {
            let start = self.0.len();
            self.fade(LIGHT, e.a, Vec3::splat(0.057 * f), tint, f * fade);
            self.mark_emitters(start, e.shooter.is_some_and(|id| id != 0));
        }
        // Keep both the near and far edges readable without animating them.
        let fronts: &[f32] = if reduced {
            &[0.19, 0.94]
        } else {
            &[0.016, 0.139, 0.302]
        };
        // A nearby wall may truncate the whole cone before either static
        // front. Scale both to the open part, still testing each arc below.
        let length = if reduced {
            e.sweep
                .iter()
                .map(|p| p.distance_squared(e.a))
                .fold(0_f32, f32::max)
                .sqrt()
                .min(e.radius)
        } else {
            e.radius
        };
        for (n, start) in fronts.iter().enumerate() {
            let d = length * (start + time * (0.52 + 0.47 * time));
            if d >= e.radius {
                continue;
            }
            let width = (0.019 + d * 0.009).min(0.073);
            let point = |i: usize| {
                let v = e.sweep[i % SAMPLES] - e.a;
                (v.length_squared() > d * d).then(|| e.a + v.normalize() * d)
            };
            // A picked note rides the opening in the first two wavefronts.
            // The stem, flag and head stay on the outer edge of the cone.
            if !reduced && n < 2 && d > 0.52 {
                let index = if n == 1 { 3 } else { 9 };
                if let Some(base) = point(index) {
                    let scale = (d * 0.27).min(1.);
                    let forward = (e.b - e.a).normalize_or(Vec3::Z);
                    let across = forward.cross(Vec3::Y).normalize_or(Vec3::X);
                    let dir = (forward + across * 0.66).normalize();
                    let root = base + dir * (0.055 * scale);
                    let stem = root + (Vec3::Y * 0.22 + dir * 0.029) * scale;
                    let flag = stem + (dir * 0.084 - Vec3::Y * 0.065) * scale;
                    if visible_segment(&game.world.obstacles, base, stem, 0.055 * scale)
                        && visible_segment(&game.world.obstacles, stem, flag, 0.04 * scale)
                    {
                        let ink = tint.lerp(Vec3::ONE, 0.16);
                        self.fade(LIGHT, base, v(0.075, 0.052, 0.075) * scale, ink, fade);
                        self.shot_line(root, stem, 0.018 * scale, ink, fade);
                        self.shot_line(stem, flag, 0.024 * scale, ink, fade);
                    }
                }
            }
            // Gaps at the diagonals read from both the side and the front.
            for i in 0..SAMPLES {
                if i % 6 == 2 || i % 6 == 3 {
                    continue;
                }
                let (Some(a), Some(b)) = (point(i), point(i + 1)) else {
                    continue;
                };
                if !visible_segment(&game.world.obstacles, a, b, 0.) {
                    continue;
                }
                let edge = if i % 6 == 1 || i % 6 == 4 { 0.61 } else { 1. };
                let strength = (fade * (1.15 - 0.09 * n as f32) * edge).min(1.);
                let start = self.0.len();
                self.shot_line(a, b, width * edge, e.color, strength);
                if n <= 1 && !reduced {
                    self.shot_line(
                        a,
                        b,
                        width * 0.53 * edge,
                        tint.lerp(Vec3::ONE, 0.56),
                        strength,
                    );
                }
                self.mark_emitters(start, e.shooter.is_some_and(|id| id != 0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broto_sim::Obstacle;

    #[test]
    fn reduced_chord_remains_visible_in_front_of_a_close_wall() {
        let mut game = Game::new(Default::default(), 5);
        game.world.obstacles.clear();
        game.world.obstacles.push(Obstacle {
            shape: 0,
            x: 0.,
            z: -2.5,
            w: 10.,
            d: 0.2,
            base: 0.,
            h: 4.,
        });
        let e = Event {
            kind: "beam".into(),
            style: "chord".into(),
            a: Vec3::Y,
            b: Vec3::Y - Vec3::Z * 17.,
            value: 0.30,
            r: 17.,
            gun: true,
            actor: Some(0),
            color: "#d993ff".into(),
            ..Default::default()
        };
        let mut props = Props::new();
        props.set_muzzle(0, e.a);
        props.event(&game, &e, Vec3::ZERO);
        let mut still = DrawList(Vec::new());
        still.soundwave(&game, &props.effects[0], 0.85, true);
        assert!(still
            .0
            .iter()
            .any(|p| p.tracer && p.transform.w_axis.z < -0.6));
        assert!(still.0.iter().all(|p| p.transform.w_axis.z > -2.4));
    }

    #[test]
    fn chord_matches_the_cone_and_clips_covered_sections_independently() {
        let mut game = Game::new(Default::default(), 5);
        game.world.obstacles.clear();
        let e = Event {
            kind: "beam".into(),
            style: "chord".into(),
            a: Vec3::Y,
            b: Vec3::Y - Vec3::Z * 17.,
            value: 0.30,
            r: 17.,
            actor: Some(21),
            color: "#d993ff".into(),
            ..Default::default()
        };
        let ring = cone_rim(&game, e.a, &e);
        assert_eq!(ring.len(), SAMPLES);
        for p in ring {
            assert!(((p - e.a).angle_between(Vec3::NEG_Z) - e.value).abs() < 0.001);
        }
        game.world.obstacles.push(Obstacle {
            shape: 0,
            x: 1.4,
            z: -4.,
            w: 1.4,
            d: 0.20,
            base: 0.,
            h: 3.,
        });
        let mut props = Props::new();
        let bridge = e.a + Vec3::Y * 0.16;
        props.set_muzzle(21, bridge);
        props.event(&game, &e, Vec3::ZERO);
        let wave = &props.effects[0];
        assert_eq!(wave.a, bridge);
        assert!(wave.sweep[0].z > -4.);
        assert!(wave.sweep[SAMPLES / 2].z < -15.);
        let mut draw = DrawList(Vec::new());
        draw.soundwave(&game, wave, 0.85, false);
        assert!(draw.0.iter().any(|p| p.tracer));
        assert!(!draw.0.iter().any(|p| p.mesh == GLOW));
        assert!(draw.0.iter().all(|p| p.transform.is_finite()));
        let mut still = DrawList(Vec::new());
        still.soundwave(&game, wave, 0.85, true);
        assert!(still
            .0
            .iter()
            .any(|p| p.tracer && p.transform.w_axis.z < -15.));
        assert!(!still
            .0
            .iter()
            .any(|p| p.transform.w_axis.x > 4. && p.transform.w_axis.z < -5.));
    }
}
