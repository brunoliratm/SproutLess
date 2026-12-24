//! One collidable, retracting panel shared by movement, shots, and snapshots.
use super::*;

const STACK_WIDTH: f32 = 0.62;
const ALLY_APPROACH: f32 = 1.8;
const OPEN_SPEED: f32 = 4.8;
const CLOSE_SPEED: f32 = 3.0;

impl Defense {
    pub const GATE_SPAN: f32 = 3.30;
    pub const GATE_DEPTH: f32 = 0.62;
    pub const GATE_HEIGHT: f32 = 2.04;

    fn gate_width_at(open: f32) -> f32 {
        let open = if open.is_finite() {
            open.clamp(0., 1.)
        } else {
            0.
        };
        Self::GATE_SPAN - (Self::GATE_SPAN - STACK_WIDTH) * open
    }

    pub fn gate_width(&self) -> f32 {
        Self::gate_width_at(self.gate_open)
    }

    pub(super) fn gate_bounds(&self, open: f32) -> Obstacle {
        let width = Self::gate_width_at(open);
        let shift = (width - Self::GATE_SPAN) * 0.5;
        let (x, z, w, d) = if self.yaw.sin().abs() > 0.5 {
            (
                self.pos.x,
                self.pos.z - shift * self.yaw.sin().signum(),
                Self::GATE_DEPTH,
                width,
            )
        } else {
            (
                self.pos.x + shift * self.yaw.cos().signum(),
                self.pos.z,
                width,
                Self::GATE_DEPTH,
            )
        };
        Obstacle {
            x,
            z,
            w,
            d,
            base: self.pos.y,
            h: self.pos.y + Self::GATE_HEIGHT,
            shape: 0,
        }
    }

    fn gate_approach(&self) -> Obstacle {
        let mut bounds = self.gate_bounds(0.);
        // Widen the sensor across the wall, not along its tangent. An
        // approaching fighter from either face can use the same passage.
        if self.yaw.sin().abs() > 0.5 {
            bounds.w += 2. * ALLY_APPROACH;
        } else {
            bounds.d += 2. * ALLY_APPROACH;
        }
        bounds
    }
}

impl Game {
    fn gate_friendly_near(&self, d: &Defense) -> bool {
        let approach = d.gate_approach();
        if d.friendly
            && self.target_alive(Target::Player)
            && body_overlaps(&approach, self.player.pos, PLAYER_RADIUS, 1.8)
        {
            return true;
        }
        self.allies.iter().chain(&self.enemies).any(|a| {
            a.ally == d.friendly
                && a.valid()
                && body_overlaps(&approach, a.pos, a.d.radius, a.d.height)
        })
    }

    fn gate_occupied(&self, bounds: &Obstacle) -> bool {
        // Occupants from either team have priority over a closing panel.
        // This is only a veto on closing; an enemy cannot trigger opening.
        if self.target_alive(Target::Player)
            && body_overlaps(bounds, self.player.pos, PLAYER_RADIUS + 0.03, 1.8)
        {
            return true;
        }
        self.allies.iter().chain(&self.enemies).any(|a| {
            a.valid()
                && (body_overlaps(bounds, a.pos, a.d.radius + 0.03, a.d.height)
                    || a.motion
                        .jump
                        .as_ref()
                        .is_some_and(|jump| !jump.remaining_clear(&[*bounds], a))
                    || a.leap.as_ref().is_some_and(|leap| {
                        let start = ((leap.elapsed - 0.32) / 1.12).clamp(0., 1.);
                        (0..=18).any(|i| {
                            let u = start + (1. - start) * i as f32 / 18.;
                            body_overlaps(bounds, leap.at(u), a.d.radius, a.d.height)
                        })
                    }))
        })
    }

    pub(super) fn update_gate(&mut self, index: usize, dt: f32) -> bool {
        let d = &self.defenses[index];
        let old = d.gate_open;
        let open = if self.gate_friendly_near(d) {
            (old + OPEN_SPEED * dt).min(1.)
        } else if old > 0. && self.gate_occupied(&d.gate_bounds(0.)) {
            old
        } else {
            (old - CLOSE_SPEED * dt).max(0.)
        };
        if open == old {
            return false;
        }
        let base = self.world.obstacles.len() - self.defenses.len();
        self.defenses[index].gate_open = open;
        self.world.obstacles[base + index] = self.defenses[index].bounds();

        // Navigation detects changed dynamic boxes at route queries. Clear
        // cached waypoints when the passage becomes usable or ceases to be.
        (old < 0.55) != (open < 0.55) || (old == 0. || old == 1.) || (open == 0. || open == 1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aid::tests::{add_bot, team_arena};

    fn gate(yaw: f32, friendly: bool, y: f32) -> Game {
        let mut g = team_arena();
        g.world.walkable.clear();
        g.nav = Navigation::default();
        g.deploy(Defense::new(
            DefenseKind::Wall,
            Vec3::Y * y,
            yaw,
            friendly,
            0,
        ));
        g
    }

    fn tick(g: &mut Game, count: usize) {
        for _ in 0..count {
            g.update_defenses(1. / 60.);
        }
    }

    #[test]
    fn allies_cross_from_both_faces_of_both_gate_axes_and_routes_reopen() {
        for yaw in [0., PI, FRAC_PI_2, -FRAC_PI_2] {
            let normal = if yaw.sin().abs() > 0.5 {
                Vec3::X
            } else {
                Vec3::Z
            };
            for side in [-1., 1.] {
                let mut g = gate(yaw, true, 0.);
                let start = normal * side * 3.;
                let end = -start;
                let route = |g: &mut Game| {
                    g.nav
                        .route_height(&g.world.obstacles, start, end, PLAYER_RADIUS, 1.8)
                };
                assert!(route(&mut g).len() > 1);
                g.player.pos = normal * side * 1.65;
                tick(&mut g, 18);
                assert_eq!(g.defenses[0].gate_open, 1.);
                assert_eq!(g.world.obstacles.len(), 1);
                assert_eq!(route(&mut g), vec![end]);
                let mut p = start;
                g.world.move_body(&mut p, end - start, PLAYER_RADIUS, 0.);
                assert!(p.distance(end) < 0.001, "yaw={yaw} side={side}");
                g.player.pos = p;
                tick(&mut g, 26);
                assert_eq!(g.defenses[0].gate_open, 0.);
                assert!(route(&mut g).len() > 1);
            }
        }
    }

    #[test]
    fn bots_of_the_defending_team_only_trigger_the_gate_and_dead_bots_do_not() {
        for friendly in [true, false] {
            let mut g = gate(0., friendly, 0.);
            add_bot(
                &mut g,
                if friendly { "marujo" } else { "milho" },
                !friendly,
                Vec3::Z * 1.1,
            );
            tick(&mut g, 20);
            assert_eq!(g.defenses[0].gate_open, 0.);
            let actor = add_bot(
                &mut g,
                if friendly { "milho" } else { "marujo" },
                friendly,
                -Vec3::Z * 1.5,
            );
            tick(&mut g, 20);
            assert_eq!(g.defenses[0].gate_open, 1.);
            g.bot_mut(actor).hp = 0.;
            tick(&mut g, 25);
            assert_eq!(g.defenses[0].gate_open, 0.);
        }
    }

    #[test]
    fn an_enemy_in_the_aperture_is_not_crushed_and_cannot_reopen_a_closed_gate() {
        let mut g = gate(0., true, 0.);
        g.player.pos = Vec3::Z * 1.5;
        tick(&mut g, 20);
        g.player.pos = Vec3::Z * 4.;
        let enemy = add_bot(&mut g, "marujo", false, Vec3::ZERO);
        let hp = g.bot(enemy).hp;
        tick(&mut g, 25);
        assert_eq!(g.defenses[0].gate_open, 1.);
        assert_eq!(g.bot(enemy).hp, hp);
        assert_eq!(g.bot(enemy).pos, Vec3::ZERO);
        assert!(g
            .world
            .can_stand_height(Vec3::ZERO, g.bot(enemy).d.radius, g.bot(enemy).d.height));
        g.bot_mut(enemy).pos = Vec3::Z * 1.2;
        tick(&mut g, 25);
        assert_eq!(g.defenses[0].gate_open, 0.);
        tick(&mut g, 20);
        assert_eq!(g.defenses[0].gate_open, 0.);
    }

    #[test]
    fn shots_hit_closed_leaf_and_folded_stack_but_pass_through_the_opening() {
        let mut g = gate(0., true, 0.);
        let start = Vec3::new(0., 1., 4.);
        let direction = Vec3::NEG_Z;
        let contact = wall_distance(&g.world.obstacles, start, direction, 8., 0.);
        assert!(contact < 4.);
        assert!(!g.hit_cover(start + direction * contact, 0., 80., true));
        assert!(g.hit_cover(start + direction * contact, 0.02, 80., false));
        assert_eq!(g.defenses[0].hp, 160.);
        g.player.pos = Vec3::Z * 1.5;
        tick(&mut g, 20);
        assert_eq!(g.defenses[0].gate_open, 1.);
        assert_eq!(
            wall_distance(&g.world.obstacles, start, direction, 8., 0.),
            8.
        );
        let stack = start.with_x(g.defenses[0].center().x);
        let contact = wall_distance(&g.world.obstacles, stack, direction, 8., 0.);
        assert!(contact < 4.);
        assert!(g.hit_cover(stack + direction * contact, 0.02, 170., false));
        g.remove_spent_defenses();
        assert!(g.world.obstacles.is_empty() && g.defenses.is_empty());
    }

    #[test]
    fn the_opening_is_reserved_and_a_fighter_below_the_gate_cannot_trigger_it() {
        let mut g = gate(0., true, 2.5);
        g.player.pos = Vec3::Z * 1.;
        tick(&mut g, 20);
        assert_eq!(g.defenses[0].gate_open, 0.);
        assert!(g.world.can_stand_height(Vec3::ZERO, PLAYER_RADIUS, 1.8));
        g.player.pos.y = 2.5;
        tick(&mut g, 20);
        assert_eq!(g.defenses[0].gate_open, 1.);
        let b = g.defenses[0].bounds();
        assert_eq!(b.base, 2.5);
        assert!((b.h - (2.5 + Defense::GATE_HEIGHT)).abs() < 0.001);
        let deployment = Defense::new(DefenseKind::Bloom, Vec3::new(0.9, 2.5, 0.), 0., true, 99);
        assert!(g.placement_issue(&deployment).is_some());
    }
}
