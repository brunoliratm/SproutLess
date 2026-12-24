//! Otto's wall tether contracts while carrying him around its fixed contact.
//! Forecast and actual movement use the same bounded, collision-checked curve.
use super::*;
use crate::kits::{TOW_SECONDS, TOW_SPEED};
use crate::space::{clear_path_body, flat, visible_segment, wall_distance};

const REACH: f32 = 14.;
const MIN_TRAVEL: f32 = 2.5;
const BUDGET: f32 = 0.95 * TOW_SPEED * TOW_SECONDS;
const SAMPLES: usize = 40;
const MAX_LIFT: f32 = 3.;
const LIFT_MARGIN: f32 = 1.85;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Tide {
    start: Vec3,
    pivot: Vec3,
    approach: f32,
    sweep: f32,
    #[serde(default)]
    lift: f32,
    landing_y: f32,
}

impl Tide {
    fn at(&self, progress: f32) -> Vec3 {
        let initial = flat(self.start - self.pivot);
        let radius = initial.length();
        if radius < 0.001 {
            return self.start;
        }
        let u = progress.clamp(0., 1.);
        let (sin, cos) = (u * self.sweep).sin_cos();
        // Rotating the radial vector as the spool retracts makes a genuine
        // arc. The maximum |dP/du| is at the start, where the radius is largest.
        let direction = Vec3::new(
            initial.x * cos + initial.z * sin,
            0.,
            initial.z * cos - initial.x * sin,
        ) / radius;
        // Ease the rise as the cable approaches its full contraction.
        let y = self.start.y + self.lift * u * (1.5 - 0.5 * u);
        (self.pivot + direction * (radius - self.approach * u)).with_y(y)
    }

    pub(crate) fn anchor(&self) -> Vec3 {
        self.pivot
    }

    pub(crate) fn end(&self) -> Vec3 {
        self.at(1.).with_y(self.landing_y)
    }

    pub(crate) fn airborne(&self) -> bool {
        self.lift > 0.
    }

    /// Even after a displacement, the cable cannot snap its wearer ahead
    /// on the curve to catch up to the forecast.
    pub(crate) fn step(&self, from: Vec3, left: f32, dt: f32) -> Vec3 {
        if self.approach <= 0. || left <= 0. || dt <= 0. || !dt.is_finite() || !left.is_finite() {
            return Vec3::ZERO;
        }
        let elapsed = (TOW_SECONDS - left + dt.min(left)).clamp(0., TOW_SECONDS);
        let delta = self.at(elapsed / TOW_SECONDS) - from;
        let delta = if self.airborne() { delta } else { flat(delta) };
        delta.clamp_length_max(TOW_SPEED * dt.min(left))
    }

    /// Check the geometric and numerical limits for a received snapshot.
    /// A default, inactive tether has no position or angular commitment.
    pub(crate) fn sound(&self) -> bool {
        if !self.start.is_finite()
            || !self.pivot.is_finite()
            || !self.approach.is_finite()
            || !self.sweep.is_finite()
            || !self.lift.is_finite()
            || !self.landing_y.is_finite()
        {
            return false;
        }
        if self.approach == 0. && self.sweep == 0. {
            return self.start == Vec3::ZERO
                && self.pivot == Vec3::ZERO
                && self.landing_y == 0.
                && self.lift == 0.;
        }
        let radius = flat(self.start - self.pivot).length();
        self.start.abs().max_element() < 128.
            && self.pivot.abs().max_element() < 128.
            && (0. ..=64.).contains(&self.landing_y)
            && radius <= REACH + 0.01
            && self.approach > 0.2
            && radius - self.approach >= 0.6
            && self.sweep.abs() >= 0.20
            && self.sweep.abs() <= 0.95
            && (0. ..=MAX_LIFT).contains(&self.lift)
            && (!self.airborne()
                || ((self.landing_y - self.start.y - self.lift).abs() < 0.025
                    && self.lift <= (self.pivot.y - self.start.y - LIFT_MARGIN).max(0.) + 0.01
                    && self.pivot.distance(self.start + Vec3::Y * 1.6) <= REACH + 0.3))
            && self
                .approach
                .hypot(radius * self.sweep)
                .hypot(1.5 * self.lift)
                <= BUDGET + 0.01
            && (self.at(1.) - self.start).length() >= MIN_TRAVEL - 0.01
    }
}

impl Game {
    fn tide_dimensions(&self, actor: Target) -> Option<(f32, f32)> {
        match actor {
            Target::Player => Some((PLAYER_RADIUS, 1.8)),
            Target::Ally(_) | Target::Enemy(_) => {
                let z = self.bot(actor);
                Some((z.d.radius, z.d.height))
            }
            _ => None,
        }
    }

    /// Ground arcs follow ordinary foot support. Lifted arcs check the whole
    /// swept body in the air. Neither slides around a blocking obstacle.
    pub(super) fn tide_move(
        &self,
        actor: Target,
        from: Vec3,
        step: Vec3,
        anchor: Vec3,
        airborne: bool,
    ) -> Option<Vec3> {
        let (radius, height) = self.tide_dimensions(actor)?;
        if !from.is_finite()
            || !step.is_finite()
            || !anchor.is_finite()
            || (!airborne && step.y != 0.)
        {
            return None;
        }
        let friendly = self.target_friendly(actor);
        let mut end = from;
        if airborne {
            end += step;
            if end.y < 0.
                || !clear_path_body(
                    &self.world.obstacles,
                    from,
                    end,
                    radius,
                    from.y.min(end.y),
                    height + (end.y - from.y).abs(),
                )
            {
                return None;
            }
            if let Some(room) = self.base(!friendly) {
                // The forbidden room footprint extends to the perimeter,
                // even above its roof, as in the ordinary player mover.
                let front = room.x - room.w * 0.5 * room.x.signum();
                let rear = self.world.half[0].copysign(room.x);
                let bounds = Obstacle {
                    x: (front + rear) * 0.5,
                    z: room.z,
                    w: (rear - front).abs(),
                    d: room.d,
                    base: 0.,
                    h: 1.,
                    shape: 0,
                };
                if !clear_path_body(&[bounds], from, end, radius, 0., 1.) {
                    return None;
                }
            }
        } else if actor == Target::Player {
            self.world
                .move_player_step(&mut end, step, self.base_index(!friendly), true);
        } else {
            self.world.move_ground_body(&mut end, step, radius, height);
            if let Some(room) = self.base(!friendly) {
                room.repel(&mut end, radius);
            }
        }
        if (!airborne
            && ((flat(end - from) - step).length() > 0.018
                || (end.y - from.y).abs() > 0.27
                || (end.y - self.world.support_below(end, radius, end.y)).abs() > 0.025
                || !self.world.walk_segment(from, end, radius, height)))
            || !self.world.can_stand_height(end, radius, height)
            || self.sheltered(end, !friendly)
        {
            return None;
        }
        // The swept solver above samples each axis. Check the whole body
        // chord too, so the path cannot round the edge of a solid pillar or
        // squeeze between somebody's legs at a stair transition.
        if !self.tow_clear(
            actor,
            from.with_y(from.y.min(end.y)),
            end,
            radius,
            height + (end.y - from.y).abs(),
        ) {
            return None;
        }
        let breast = end + Vec3::Y * height * 0.72;
        if !visible_segment(&self.world.obstacles, breast, anchor, 0.) {
            return None;
        }
        Some(end)
    }

    /// Recheck during the traversal. New bodies or moving cover can invalidate
    /// a forecast, in which case the caller releases the cable at this point.
    pub(crate) fn tide_step_clear(
        &self,
        actor: Target,
        from: Vec3,
        step: Vec3,
        anchor: Vec3,
    ) -> bool {
        self.tide_move(actor, from, step, anchor, false).is_some()
    }

    pub(crate) fn tide_player_minimum_range(&self, anchor: Vec3) -> f32 {
        if anchor.y - self.player.pos.y >= LIFT_MARGIN + 0.3 {
            1.4
        } else {
            3.25
        }
    }

    pub(crate) fn tide_path(&self, actor: Target, anchor: Vec3) -> Option<(Tide, Vec<Vec3>)> {
        let (body, height) = self.tide_dimensions(actor)?;
        let start = self.target_pos(actor);
        let grounded = match actor {
            Target::Player => self.player.grounded && self.player.dash <= 0.,
            _ => self.bot(actor).grounded(),
        };
        if !grounded || !start.is_finite() || !anchor.is_finite() {
            return None;
        }
        let eye = if actor == Target::Player {
            self.eye()
        } else {
            start + Vec3::Y * height * 0.81
        };
        // High wall contacts lift Otto toward the attachment. Bots still
        // cast horizontally at eye height and follow the original ground arc.
        let rise = (anchor.y - start.y - LIFT_MARGIN).clamp(0., MAX_LIFT);
        let lift = if actor == Target::Player && rise >= 0.3 {
            rise
        } else {
            0.
        };
        let radial = flat(anchor - start);
        let radius = radial.length();
        let minimum = if actor == Target::Player {
            self.tide_player_minimum_range(anchor)
        } else {
            MIN_TRAVEL + body
        };
        if radius < minimum || anchor.distance(eye) > REACH + 0.01 {
            return None;
        }
        // An impact on the top of a box or on the ground can't hold the
        // cable. Both the upper and lower probes must hit the
        // contacted face, and the sightline must reach the contact itself.
        let horizontal = radial / radius;
        if !visible_segment(&self.world.obstacles, eye, anchor, 0.)
            || [-0.08, 0.08].into_iter().any(|y| {
                let from = anchor - horizontal * 0.14 + Vec3::Y * y;
                wall_distance(&self.world.obstacles, from, horizontal, 0.28, 0.) >= 0.279
            })
        {
            return None;
        }
        let horizontal_budget = (BUDGET * BUDGET - (1.5 * lift).powi(2)).sqrt();
        let approach = (radius - (body + 0.72).max(1.10)).min(horizontal_budget * 0.68);
        let angle = ((horizontal_budget * horizontal_budget - approach * approach).sqrt() / radius)
            .min(0.95);
        let mut plan = Tide {
            start,
            pivot: anchor,
            approach,
            sweep: angle,
            lift,
            landing_y: start.y + lift,
        };
        // Prefer the full arc, trying the other direction around the same
        // anchor if a column or body blocks the first. A tighter commitment
        // can still work in a room with less open space on either side.
        for scale in [1., 0.78] {
            for direction in [1., -1.] {
                plan.approach = approach * scale;
                plan.sweep = angle * direction * scale;
                plan.lift = lift * scale;
                plan.landing_y = start.y + plan.lift;
                if !plan.sound() {
                    continue;
                }
                let mut path = Vec::with_capacity(SAMPLES + 1);
                path.push(start);
                let mut position = start;
                for i in 1..=SAMPLES {
                    let desired = plan.at(i as f32 / SAMPLES as f32);
                    let step = if plan.airborne() {
                        desired - position
                    } else {
                        flat(desired - position)
                    };
                    let Some(next) = self.tide_move(actor, position, step, anchor, plan.airborne())
                    else {
                        break;
                    };
                    position = next;
                    path.push(position);
                }
                if path.len() == SAMPLES + 1 {
                    plan.landing_y = position.y;
                    return Some((plan, path));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall() -> Obstacle {
        Obstacle {
            x: 0.,
            z: -8.,
            w: 8.,
            d: 0.5,
            base: 0.,
            h: 3.5,
            shape: 0,
        }
    }

    fn arena() -> Game {
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                side: "zombie".into(),
                fighter: "mergulhador".into(),
                ..Default::default()
            },
            42,
        );
        g.world.obstacles = vec![wall()];
        g.world.walkable.clear();
        g.world.bases = None;
        g.world.half = [24.; 2];
        g.enemies.clear();
        g.allies.clear();
        g.fields.clear();
        g.player.pos = Vec3::ZERO;
        g.player.grounded = true;
        g.player.dash = 0.;
        g
    }

    fn contact(g: &Game) -> Vec3 {
        Vec3::new(0., g.eye().y, -7.75)
    }

    fn obstruction(center: Vec3) -> Obstacle {
        Obstacle {
            x: center.x,
            z: center.z,
            w: 0.48,
            d: 0.48,
            base: 0.,
            h: 2.4,
            shape: 0,
        }
    }

    #[test]
    fn early_release_recovers_from_the_actual_stop_without_skipping_an_existing_cooldown() {
        for cooldown in [0., 0.85] {
            let mut g = arena();
            g.player.yaw = 0.;
            g.player.pitch = 0.;
            g.player.next_shot = cooldown;
            let press = Input { power: true, ..Default::default() };
            g.step(0.016, &press);
            assert!(g.player.tow_target.is_some());
            g.step(0.12, &Input::default());
            g.step(0.016, &press);
            assert!(g.player.tow_target.is_none());
            let expected = (cooldown - 0.152f32).max(0.12);
            assert!((g.player.next_shot - expected).abs() < 0.01);
        }
    }

    #[test]
    fn tide_preview_is_curved_and_matches_bounded_motion_at_variable_timesteps() {
        let g = arena();
        let anchor = contact(&g);
        let (plan, path) = g.tide_path(Target::Player, anchor).unwrap();
        assert!(plan.sound());
        assert_eq!(anchor, plan.anchor());
        assert_eq!(path.len(), SAMPLES + 1);
        assert!(plan.end().distance(*path.last().unwrap()) < 0.02);
        assert!(plan.end().x.abs() > 1.);
        let chord_mid = path[0].lerp(plan.end(), 0.5);
        assert!(path[SAMPLES / 2].distance(chord_mid) > 0.5);
        let mut pos = path[0];
        let mut left = TOW_SECONDS;
        for dt in [1. / 60., 1. / 24., 0.027].into_iter().cycle() {
            if left <= 0.000001 {
                break;
            }
            let dt = f32::min(dt, left);
            let step = plan.step(pos, left, dt);
            assert!(step.length() <= TOW_SPEED * dt + 0.0001);
            pos = g
                .tide_move(Target::Player, pos, step, anchor, false)
                .unwrap();
            left -= dt;
        }
        assert!(pos.distance(plan.end()) < 0.025);
        // Being shoved from the path cannot grant a free catch-up movement.
        assert!(
            plan.step(pos + Vec3::X * 4., TOW_SECONDS * 0.5, 0.025)
                .length()
                <= TOW_SPEED * 0.025 + 0.0001
        );
    }

    #[test]
    fn tide_chooses_the_other_arc_and_rejects_two_blocked_sides() {
        let mut g = arena();
        let anchor = contact(&g);
        let (first, route) = g.tide_path(Target::Player, anchor).unwrap();
        let block = route[SAMPLES / 2];
        g.world.obstacles.push(obstruction(block));
        let (second, _) = g.tide_path(Target::Player, anchor).unwrap();
        assert!(first.sweep * second.sweep < 0.);
        g.world
            .obstacles
            .push(obstruction(Vec3::new(-block.x, 0., block.z)));
        assert!(g.tide_path(Target::Player, anchor).is_none());
    }

    #[test]
    fn tide_respects_base_clearance_and_a_body_entering_the_arc() {
        let mut g = arena();
        let anchor = contact(&g);
        let (_, route) = g.tide_path(Target::Player, anchor).unwrap();
        let index = g.add_enemy("marujo", route[SAMPLES / 2]);
        assert!(!g.tide_step_clear(
            Target::Player,
            route[13],
            flat(route[25] - route[13]),
            anchor
        ));
        g.enemies[index].hp = 0.;
        assert!(g.tide_step_clear(
            Target::Player,
            route[13],
            flat(route[25] - route[13]),
            anchor
        ));
        let room = |x| Room {
            name: "Teste".into(),
            x,
            z: -3.5,
            w: 9.,
            d: 7.,
            entries: Vec::new(),
        };
        let hostile = g.base_index(false);
        let mut rooms = [room(-19.), room(-19.)];
        rooms[hostile] = room(6.);
        g.world.bases = Some(rooms);
        let (_, safe) = g.tide_path(Target::Player, anchor).unwrap();
        assert!(safe.last().unwrap().x < -1.);
        assert!(safe.iter().all(|p| !g.sheltered(*p, false)));
    }

    #[test]
    fn tide_rejects_a_floor_contact_and_an_unsupported_drop() {
        let mut g = arena();
        assert!(g
            .tide_path(Target::Player, Vec3::new(0., 0., -5.))
            .is_none());
        g.player.pos.y = 1.1;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.,
            w: 2.,
            d: 2.,
            h: 1.1,
            base: 0.,
            shape: 0,
        });
        assert!(g.tide_path(Target::Player, contact(&g)).is_none());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn high_pillar_tether_in_snow_rises_along_its_preview_and_lands_by_gravity() {
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                map: "neve".into(),
                side: "zombie".into(),
                fighter: "mergulhador".into(),
                ..Default::default()
            },
            42,
        );
        assert_eq!(g.world.id, "neve");
        g.enemies.clear();
        g.allies.clear();
        g.player.pos = Vec3::new(3.85, 0., -3.5);
        g.player.grounded = true;
        g.player.yaw = std::f32::consts::PI;
        g.player.pitch = (4.9 - g.eye().y).atan2(5.65);
        let preview = g.power_preview();
        assert!(preview.valid, "{}", preview.reason);
        assert!(preview.center.y > 2.2);
        assert!(preview.paths[1][SAMPLES / 2].y > 1.5);
        g.use_power();
        assert!(g.player.tide.airborne());
        let mut left = TOW_SECONDS;
        while left > 0.000001 {
            let dt = left.min(1. / 60.);
            let previous = g.player.pos;
            g.move_player(dt, &Input::default());
            left -= dt;
            assert!(g.world.can_stand(g.player.pos, PLAYER_RADIUS));
            assert!(g.player.pos.distance(previous) <= TOW_SPEED * dt + 0.001);
            assert!(g.player.pos.y >= previous.y);
            if left > 0.000001 {
                assert!(g.player.tow_target.is_some());
                assert!(!g.player.grounded);
            }
        }
        assert!(g.player.tow_target.is_none());
        assert!(g.player.pos.distance(preview.center) < 0.03);
        let release_height = g.player.pos.y;
        for _ in 0..90 {
            g.move_player(1. / 60., &Input::default());
            assert!(g.world.can_stand(g.player.pos, PLAYER_RADIUS));
        }
        assert!(g.player.grounded);
        assert!(g.player.pos.y < release_height - 0.5);
    }

    #[test]
    fn high_anchor_can_land_on_a_ledge_at_different_frame_rates() {
        for hz in [30, 60, 120] {
            let mut g = arena();
            g.world.obstacles[0].h = 6.;
            g.player.yaw = 0.;
            g.player.pitch = (4.9 - g.eye().y).atan2(7.75);
            let preview = g.power_preview();
            assert!(preview.valid, "{}", preview.reason);
            let end = preview.center;
            g.world.obstacles.push(Obstacle {
                x: end.x,
                z: end.z,
                w: 1.8,
                d: 1.8,
                h: 1.35,
                base: 0.,
                shape: 0,
            });
            g.world.walkable.push(1);
            let preview = g.power_preview();
            assert!(preview.valid, "{}", preview.reason);
            assert!(preview.center.distance(end) < 0.01);
            g.use_power();
            for _ in 0..2 * hz {
                g.move_player(1. / hz as f32, &Input::default());
                assert!(g.world.can_stand(g.player.pos, PLAYER_RADIUS));
            }
            assert!(g.player.grounded, "{hz} Hz");
            assert!((g.player.pos.y - 1.35).abs() < 0.02, "{hz} Hz");
        }
    }

    #[test]
    fn nearby_high_anchor_can_lift_even_when_ground_curve_would_be_too_short() {
        let mut g = arena();
        g.world.obstacles[0].h = 6.;
        g.player.pos = Vec3::new(0., 0., -5.75);
        g.player.pitch = (4.9 - g.eye().y).atan2(2.);
        let forecast = g.power_preview();
        assert!(forecast.valid, "{}", forecast.reason);
        assert!(forecast.center.y > 2.5);
        assert!(g.player.pos.distance(forecast.center) >= MIN_TRAVEL);
        assert!(
            forecast.center.distance(forecast.tide.anchor())
                < g.player.pos.distance(forecast.tide.anchor())
        );
    }

    #[test]
    fn high_cable_releases_early_with_momentum_but_stops_for_new_cover_or_bodies() {
        let mut g = arena();
        g.world.obstacles[0].h = 6.;
        g.player.pitch = (4.9 - g.eye().y).atan2(7.75);
        let preview = g.power_preview();
        assert!(preview.valid, "{}", preview.reason);
        let press = Input {
            power: true,
            ..Default::default()
        };
        g.step(0.016, &press);
        g.step(0.12, &Input::default());
        assert!(g.player.tow_target.is_some() && g.player.pos.y > 0.5);
        g.step(0.016, &press);
        assert!(g.player.tow_target.is_none() && !g.player.grounded);
        let vy = g.player.vy;
        assert!(vy > 0.);
        g.move_player(0.016, &Input::default());
        assert!((g.player.vy - (vy - 23. * 0.016)).abs() < 0.001);
        for _ in 0..90 {
            g.move_player(1. / 60., &Input::default());
        }
        assert!(g.player.grounded);

        let mut g = arena();
        g.world.obstacles[0].h = 6.;
        g.player.pitch = (4.9 - g.eye().y).atan2(7.75);
        g.use_power();
        assert!(g.player.tow_target.is_some());
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.,
            w: 4.,
            d: 4.,
            base: 2.,
            h: 2.25,
            shape: 0,
        });
        g.move_player(0.05, &Input::default());
        assert_eq!(g.player.pos, Vec3::ZERO);
        assert!(g.player.tow_target.is_none());

        g.world.obstacles.pop();
        let i = g.add_enemy("marujo", Vec3::ZERO);
        g.enemies[i].pos = Vec3::Y * 2.;
        assert!(g
            .tide_move(
                Target::Player,
                Vec3::ZERO,
                Vec3::Y * 0.5,
                Vec3::new(0., 4.9, -7.75),
                true,
            )
            .is_none());
    }

    #[test]
    fn airborne_cable_cannot_cross_hostile_base_or_world_edge() {
        let mut g = arena();
        let room = |x| Room {
            name: "Teste".into(),
            x,
            z: 0.,
            w: 4.,
            d: 6.,
            entries: Vec::new(),
        };
        let mut rooms = [room(-19.), room(-19.)];
        rooms[g.base_index(false)] = room(7.);
        g.world.bases = Some(rooms);
        let anchor = Vec3::new(0., 3., -7.75);
        assert!(g
            .tide_move(
                Target::Player,
                Vec3::new(2., 4., 0.),
                Vec3::X * 6.,
                anchor,
                true,
            )
            .is_none());
        assert!(g
            .tide_move(
                Target::Player,
                Vec3::new(23., 4., -5.),
                Vec3::X,
                anchor,
                true,
            )
            .is_none());
    }

    #[test]
    fn tide_serialization_limits_reject_invalid_curves() {
        let g = arena();
        let (plan, _) = g.tide_path(Target::Player, contact(&g)).unwrap();
        assert!(Tide::default().sound());
        assert!(
            serde_json::from_str::<Tide>(&serde_json::to_string(&plan).unwrap())
                .unwrap()
                .sound()
        );
        assert!(!Tide {
            sweep: f32::NAN,
            ..plan
        }
        .sound());
        assert!(!Tide { sweep: 2., ..plan }.sound());
        assert!(!Tide {
            approach: 20.,
            ..plan
        }
        .sound());
        assert!(!Tide {
            pivot: Vec3::X * 1e6,
            ..plan
        }
        .sound());
        assert!(!Tide { lift: -1., ..plan }.sound());
        assert!(!Tide { lift: 3.1, ..plan }.sound());
        assert!(!Tide { lift: 1., ..plan }.sound());
        let mut old = serde_json::to_value(plan).unwrap();
        old.as_object_mut().unwrap().remove("lift");
        assert!(serde_json::from_value::<Tide>(old).unwrap().sound());
    }
}
