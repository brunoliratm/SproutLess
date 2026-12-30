//! A healing taproot grows out of the soil and carries light in its bark.
//! All pieces use existing lit instances: there is no beam or floating glow.
use super::*;
use broto_sim::space::{clear_path_body, flat};
use std::f32::consts::PI;

const CLEARANCE: f32 = 0.078;

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[derive(Clone, Copy)]
struct RootPoint {
    u: f32,
    feet: Vec3,
}

// Sampling the last known floor preserves bridges/underpasses. Only
// authored, low terrain steps may raise a root onto another level.
fn support(g: &Game, p: Vec3, previous: f32) -> Option<Vec3> {
    let lower = g.world.support_below(p, CLEARANCE, previous + 0.003);
    let terrace = g.world.terrain_height(p, CLEARANCE);
    let floor = if terrace > previous && terrace - previous <= 0.264 {
        lower.max(terrace)
    } else {
        lower
    };
    let q = p.with_y(floor);
    ((floor - previous).abs() <= 0.264
        && g.world
            .can_stand_height(q + Vec3::Y * 0.014, CLEARANCE, 0.16))
    .then_some(q)
}

fn connected(g: &Game, a: Vec3, wanted: Vec3) -> Option<Vec3> {
    let b = support(g, wanted, a.y)?;
    // Clear the little horizontal sweep above the higher tread. A true
    // wall, even if narrow enough to lie between samples, truncates growth.
    let y = a.y.max(b.y) + 0.014;
    clear_path_body(
        &g.world.obstacles,
        a.with_y(y),
        b.with_y(y),
        CLEARANCE,
        y,
        0.16,
    )
    .then_some(b)
}

// Last valid point at a wall, instead of an entire root link vanishing.
fn trace(g: &Game, from: Vec3, to: Vec3, grown: f32, reduced: bool) -> Vec<RootPoint> {
    let offset = flat(to - from);
    let length = offset.length();
    if length < 0.16 || grown <= 0.001 {
        return Vec::new();
    }
    let side = offset.normalize().cross(Vec3::Y);
    let samples = if reduced {
        (length / 0.31).ceil().clamp(5., 40.)
    } else {
        (length / 0.17).ceil().clamp(8., 78.)
    } as usize;
    let width = (0.12 + length * 0.037).min(0.39).min(length * 0.20);
    let ground = g.world.support_below(from, 0.02, from.y + 0.003);
    let point = |u: f32| {
        let arch = (u * PI).sin();
        let flex =
            width * ((u * TAU * 1.23 - 0.42).sin() + 0.18 * (u * TAU * 2.72 + 0.31).sin()) * arch;
        from.lerp(to, u).with_y(ground) + side * flex
    };
    // A root emanating from a defense may emerge from beneath its foot.
    // Only this particular start footprint can conceal an initial segment.
    let hidden_start = g.defenses.iter().find(|d| {
        d.hp > 0. && flat(d.pos - from).length_squared() < 0.025 && (d.pos.y - from.y).abs() < 0.20
    });
    let emerge = hidden_start.map_or(0., |d| {
        let b = d.bounds();
        0.55 * v(b.w, 0., b.d).length() + 0.10
    });
    let mut points: Vec<RootPoint> = Vec::with_capacity(samples + 2);
    for i in 0..=samples {
        let u = (i as f32 / samples as f32).min(grown);
        let wanted = point(u);
        if let Some(last) = points.last().copied() {
            if u <= last.u + 0.0001 {
                break;
            }
            let Some(feet) = connected(g, last.feet, wanted) else {
                // Refine the cut using the real ground/support test.
                let mut low = last.u;
                let mut high = u;
                let mut end = last.feet;
                for _ in 0..5 {
                    let mid = (low + high) * 0.5;
                    if let Some(at) = connected(g, last.feet, point(mid)) {
                        low = mid;
                        end = at;
                    } else {
                        high = mid;
                    }
                }
                if end.distance_squared(last.feet) > 0.0009 {
                    points.push(RootPoint { u: low, feet: end });
                }
                break;
            };
            points.push(RootPoint { u, feet });
        } else if let Some(feet) = support(g, wanted, ground) {
            points.push(RootPoint { u, feet });
        } else if emerge <= 0. || u * length > emerge {
            break;
        }
        if u >= grown {
            break;
        }
    }
    points
}

// Match the small authored difference between the collision floor and the
// visible turf. The lower half of the taproot is deliberately buried.
fn root_center(p: Vec3, release: f32) -> Vec3 {
    let offset = if p.y > 0.003 { 0.029 } else { 0.111 };
    p + Vec3::Y * (offset - 0.085 * (1. - release))
}

fn pulse(age: f32, u: f32, reduced: bool) -> f32 {
    if reduced {
        return 0.14;
    }
    let travel = ((age * 1.26).fract() * 0.70 - 0.10).max(0.);
    let distance = ((u - 0.50).abs() - travel).abs();
    smooth(1. - distance / 0.13) * smooth(age / 0.22)
}

fn paint(u: f32, gleam: f32) -> Vec3 {
    let bark = color("#795236").lerp(color("#718443"), 0.47 + 0.26 * (u * TAU * 2.2 + 0.65).sin());
    bark.lerp(color("#75db9c"), gleam * 0.78)
}

impl DrawList {
    fn mint_piece(
        &mut self,
        mesh: usize,
        pos: Vec3,
        size: Vec3,
        tint: Vec3,
        turn: Quat,
        gleam: f32,
    ) {
        let before = self.0.len();
        self.add(mesh, pos, size, tint, turn, 1.);
        // Emission belongs to the same physical root material.
        if self.0.len() > before {
            self.0[before].emissive = tint * (0.045 + 0.48 * gleam);
        }
    }

    fn mint_stem(&mut self, a: Vec3, b: Vec3, radius: f32, tint: Vec3, gleam: f32) {
        let delta = b - a;
        let length = delta.length();
        if length < 0.002 || radius < 0.002 {
            return;
        }
        self.mint_piece(
            TUBE,
            (a + b) * 0.5,
            v(radius, length + radius * 0.48, radius * 0.92),
            tint,
            Quat::from_rotation_arc(Vec3::Y, delta / length),
            gleam,
        );
    }

    fn mint_sprig(
        &mut self,
        g: &Game,
        feet: Vec3,
        tangent: Vec3,
        side: f32,
        scale: f32,
        age: f32,
        gleam: f32,
        reduced: bool,
    ) {
        let out = tangent.cross(Vec3::Y) * side;
        let distance = 0.30 * scale;
        let Some(mid) = connected(g, feet, feet + out * (distance * 0.53)) else {
            return;
        };
        let Some(end) = connected(g, mid, feet + out * distance + tangent * (0.09 * scale)) else {
            return;
        };
        let base = root_center(feet, scale);
        let joint = root_center(mid, scale) + Vec3::Y * (0.012 * scale);
        let tip = root_center(end, scale) - Vec3::Y * (0.026 * scale);
        let bark = paint(0.55, gleam * 0.43);
        self.mint_stem(base, joint, 0.027 * scale, bark, gleam * 0.40);
        self.mint_stem(joint, tip, 0.014 * scale, bark, gleam * 0.30);

        // A small leaf pair grows from the same fork, just above the turf.
        let sway = if reduced {
            0.
        } else {
            (age * 3.1 + feet.x).sin() * 0.025
        };
        let stem = joint + Vec3::Y * (0.12 * scale) + out * ((0.024 + sway) * scale);
        if !g.world.can_stand_height(joint, 0.055 * scale, 0.21 * scale)
            || !clear_path_body(
                &g.world.obstacles,
                joint,
                stem,
                0.024,
                joint.y,
                0.17 * scale,
            )
        {
            return;
        }
        self.mint_stem(joint, stem, 0.012 * scale, color("#56874a"), gleam * 0.37);
        for direction in [-1., 1.] {
            let heading = (out * (0.60 + sway)
                + tangent * (direction * 0.72)
                + Vec3::Y * (0.30 + 0.09 * direction))
                .normalize();
            let length = (0.17 + 0.03 * direction) * scale;
            let center = stem + heading * (length * 0.49);
            if !clear_path_body(
                &g.world.obstacles,
                stem,
                stem + heading * length,
                0.051 * scale,
                stem.y,
                0.11 * scale,
            ) {
                continue;
            }
            let axis = Quat::from_rotation_arc(Vec3::Z, heading);
            let tint = color(if direction > 0. { "#89c25d" } else { "#49b97a" })
                .lerp(color("#b5ef9d"), gleam * 0.32);
            self.mint_piece(
                BALL,
                center,
                v(0.047, 0.014, length / scale * 0.53) * scale,
                tint,
                axis,
                gleam * 0.35,
            );
            if !reduced {
                let raised = axis * Vec3::Y * (0.013 * scale);
                self.mint_piece(
                    BALL,
                    center + raised,
                    v(0.006, 0.005, length / scale * 0.43) * scale,
                    color("#b4d782"),
                    axis,
                    gleam * 0.27,
                );
            }
        }
    }

    // Return a planting socket only once the root reaches its destination.
    // A short root cut by a step or a wall must never flower on the far side.
    pub(super) fn mint_root(
        &mut self,
        g: &Game,
        from: Vec3,
        to: Vec3,
        age: f32,
        life: f32,
        reduced: bool,
    ) -> Option<Vec3> {
        if life <= 0.
            || age < 0.
            || !from.is_finite()
            || !to.is_finite()
            || !age.is_finite()
            || !life.is_finite()
        {
            return None;
        }
        let length = flat(to - from).length();
        let growth = smooth(age / (0.24 + 0.07 * length.min(7.)));
        let release = smooth(life / 0.35);
        if release < 0.005 {
            return None;
        }
        let points = trace(g, from, to, growth, reduced);
        let spacing = if reduced { 2.7 } else { 1.45 };
        let mut next_sprig = 0.66;
        let mut sprigs = 0;
        let max_sprigs = if reduced { 2 } else { 6 };
        for pair in points.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let u = (a.u + b.u) * 0.5;
            let gleam = pulse(age, u, reduced);
            let taper = if growth < 0.999 {
                0.36 + 0.64 * (1. - smooth((u - growth + 0.09) / 0.09))
            } else {
                1.
            };
            let radius =
                (0.056 + 0.014 * (u * PI).cos().powi(2) + 0.009 * (u * TAU * 2.4).sin().powi(2))
                    * taper
                    * release.sqrt()
                    * (1. + gleam * 0.07);
            let start = root_center(a.feet, release);
            let end = root_center(b.feet, release);
            let tint = paint(u, gleam);
            self.mint_stem(start, end, radius, tint, gleam);
            // Small rounded joints prevent daylight between curved cylinders.
            self.mint_piece(
                BALL,
                end,
                v(radius * 0.98, radius * 0.92, radius * 0.98),
                tint,
                Quat::IDENTITY,
                gleam,
            );
            if b.u * length >= next_sprig && sprigs < max_sprigs && b.u < 0.92 {
                let direction = flat(b.feet - a.feet).normalize_or(Vec3::X);
                let sprout = smooth((growth - b.u) / 0.12) * release;
                if sprout > 0.04 {
                    self.mint_sprig(
                        g,
                        b.feet,
                        direction,
                        if sprigs % 2 == 0 { 1. } else { -1. },
                        sprout,
                        age,
                        gleam,
                        reduced,
                    );
                    sprigs += 1;
                    next_sprig += spacing;
                }
            }
        }
        let tip = points.last()?;
        (points.len() > 1 && tip.u >= 1.).then(|| root_center(tip.feet, release))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broto_sim::Obstacle;

    fn arena() -> Game {
        let mut g = Game::new(Default::default(), 42);
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.defenses.clear();
        g
    }

    fn draw(g: &Game, age: f32, reduced: bool) -> DrawList {
        let mut list = DrawList(Vec::new());
        let _ = list.mint_root(g, -Vec3::X * 3., Vec3::X * 3., age, 2., reduced);
        list
    }

    #[test]
    fn root_grows_along_ground_and_is_cheaper_with_reduced_motion() {
        let g = arena();
        let young = draw(&g, 0.10, false);
        let mature = draw(&g, 0.80, false);
        let still = draw(&g, 0.80, true);
        assert!(!young.0.is_empty() && young.0.len() < mature.0.len());
        assert!(mature.0.iter().any(|i| i.transform.w_axis.x > 2.8));
        assert!(still.0.len() < mature.0.len());
        assert!(mature.0.iter().all(|i| {
            matches!(i.mesh, BALL | TUBE)
                && i.transform.is_finite()
                && i.transform.w_axis.y < 0.55
                && i.opacity == 1.
        }));
        assert!(mature.0.iter().any(|i| i.emissive.length() > 0.04));
    }

    #[test]
    fn flower_socket_requires_a_fully_grown_unobstructed_root() {
        let mut g = arena();
        let from = -Vec3::X;
        let to = Vec3::X;
        let tip = |g: &Game, age, reduced| {
            DrawList(Vec::new()).mint_root(g, from, to, age, 1., reduced)
        };
        for reduced in [true, false] {
            assert!(tip(&g, 0.12, reduced).is_none());
            assert!(flat(tip(&g, 0.9, reduced).unwrap() - to).length() < 0.01);
        }
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.,
            w: 0.2,
            d: 5.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        assert!(tip(&g, 0.9, false).is_none());
        assert!(tip(&g, 0.9, true).is_none());
    }

    #[test]
    fn root_stops_at_wall_and_follows_only_continuous_terrain() {
        let mut g = arena();
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.,
            w: 0.26,
            d: 7.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        let blocked = draw(&g, 0.9, false);
        assert!(!blocked.0.is_empty());
        assert!(blocked.0.iter().all(|i| i.transform.w_axis.x < -0.10));
        // The root can climb an authored riser, but a wall of the same
        // width at the next level does not admit a floating connection.
        g.world.obstacles[0] = Obstacle {
            x: 1.5,
            z: 0.,
            w: 3.,
            d: 7.,
            h: 0.20,
            base: 0.,
            shape: 0,
        };
        g.world.walkable.push(0);
        let path = trace(&g, -Vec3::X * 2., v(2., 0.20, 0.), 1., false);
        assert!(path.first().unwrap().feet.y.abs() < 0.003);
        assert!((path.last().unwrap().feet.y - 0.20).abs() < 0.003);
        assert!((path.last().unwrap().u - 1.).abs() < 0.003);
        g.world.obstacles[0].h = 1.2;
        let cut = trace(&g, -Vec3::X * 2., v(2., 1.2, 0.), 1., false);
        assert!(cut.last().unwrap().u < 0.60);
        assert!(cut.iter().all(|p| p.feet.y.abs() < 0.003));
    }
}
