//! Collision-limited third-person camera. The simulation's yaw and pitch
//! stay untouched while the lens follows the underground route.
use super::*;
use broto_sim::space;

// Fraction of a camera boom that fits inside the arena and clears solid geometry.
pub(super) fn camera_reach(g: &Game, eye: Vec3, ray: Vec3) -> f32 {
    let mut limit = 1.;
    for (value, velocity, half) in [
        (eye.x, ray.x, g.world.half[0]),
        (eye.z, ray.z, g.world.half[1]),
    ] {
        if velocity.abs() > 0.0001 {
            limit = f32::min(
                limit,
                (half - 0.14 - value * velocity.signum()) / velocity.abs(),
            );
        }
    }
    let reach = space::wall_distance(
        &g.world.obstacles,
        eye,
        ray.normalize(),
        limit.max(0.) * ray.length(),
        0.18,
    );
    (reach - 0.034).max(0.) / ray.length()
}

#[derive(Default, Copy, Clone)]
pub(super) struct Chase {
    arm: f32,
    travel: f32,
}

impl Chase {
    pub(super) fn step(&mut self, g: &Game, dt: f32) {
        let delta = if g.buried() {
            dt / 0.34
        } else {
            -dt / broto_sim::TUNNEL_EXIT_SECONDS
        };
        self.travel = (self.travel + delta).clamp(0., 1.);
        if self.travel == 0. {
            self.arm = 0.;
            return;
        }
        let player = &g.player;
        let eye = g.eye();
        let ray = Self::offset(player.yaw, player.pitch);
        let mut limit = camera_reach(g, eye, ray);
        let boxes = &g.world.obstacles;
        // A waist-high prop may leave the arm clear while hiding the mound.
        // Find the longest visible segment, including in a retreat to a wall.
        let focus = player.pos + Vec3::Y * 0.27;
        let visible = |t| space::visible_segment(boxes, focus, eye + ray * t, 0.082);
        if !visible(limit) {
            let mut free = 0.;
            for _ in 0..7 {
                let mid = (free + limit) * 0.5;
                if visible(mid) {
                    free = mid;
                } else {
                    limit = mid;
                }
            }
            limit = free;
        }
        // Retract instantly at a wall. Extend gently when it clears.
        self.arm = if self.arm == 0. && self.travel <= dt / 0.34 + 0.001 {
            limit
        } else {
            (self.arm + dt * 2.6).min(limit)
        };
    }

    fn offset(yaw: f32, pitch: f32) -> Vec3 {
        let rise = (1.02 - pitch * 1.85).clamp(0.10, 3.25);
        -space::direction(yaw, 0.) * 3.65 + Vec3::Y * rise
    }

    pub(super) fn blend(&self) -> f32 {
        self.travel * self.travel * (3. - 2. * self.travel)
    }

    pub(super) fn view(&self, g: &Game, origin: Vec3, fov: f32) -> (Vec3, Vec3) {
        let p = &g.player;
        let blend = self.blend();
        if blend <= 0. {
            return (origin, g.forward());
        }
        let eye = origin.lerp(g.eye() + Self::offset(p.yaw, p.pitch) * self.arm, blend);
        let to_mound = p.pos + Vec3::Y * 0.27 - eye;
        // Holding the mound below center keeps the route ahead visible at any FOV.
        let horizon =
            to_mound.y.atan2(space::flat(to_mound).length()) + (0.20 * fov.to_radians()).min(0.32);
        let pitch = p.pitch + blend * (horizon - p.pitch);
        (eye, space::direction(p.yaw, pitch))
    }
}

/// Shoulder camera for abilities with an exposed player body. The camera
/// and the simulation share the shoulder position for the sentry.
#[derive(Default, Copy, Clone)]
pub(super) struct AbilityChase {
    travel: f32,
    arm: f32,
}

impl AbilityChase {
    fn high_hook(g: &Game) -> f32 {
        if g.hero.id == "mergulhador" {
            ((g.player.pitch - 0.14) * 2.).clamp(0., 1.)
        } else {
            0.
        }
    }

    fn offset(g: &Game) -> Vec3 {
        let p = &g.player;
        // Tilt the sight independently of Otto's boom. Following the
        // harpoon pitch all the way down buries the lens under his feet.
        let direction = if g.hero.id == "mergulhador" {
            space::direction(p.yaw, p.pitch.min(0.14))
        } else {
            g.forward()
        };
        let shoulder = Vec3::new(p.yaw.cos(), 0., p.yaw.sin());
        let up = shoulder.cross(direction);
        if g.hero.id == "orquidea" {
            // A low, wider shoulder keeps the deployed crown above the
            // aim line. The camera position remains stable at steep pitches.
            -space::direction(p.yaw, 0.) * 4.35 + shoulder * 1.48 + Vec3::Y * 0.14
        } else if g.hero.id == "milho" {
            g.sentry_boom()
        } else if g.hero.id == "dioneia" {
            -space::direction(p.yaw, p.pitch.clamp(-0.45, 0.30)) * 4.12
                + shoulder * 1.22 + Vec3::Y * 1.18
        } else {
            // Leave extra room for the anchor at the narrowest field of view.
            let lift = Self::high_hook(g);
            -direction * (4.2 + 0.9 * lift) + shoulder * (1.10 + 0.6 * lift) + up * 0.83
        }
    }

    pub(super) fn blend(self) -> f32 {
        self.travel * self.travel * (3. - 2. * self.travel)
    }

    pub(super) fn step(&mut self, g: &Game, dt: f32) {
        if g.player.hp <= 0. || g.player.down > 0. {
            *self = Self::default();
            return;
        }
        if g.sentry_view() {
            self.travel = g.player.stance.blend;
            self.arm = g.sentry_arm();
            return;
        }
        let delta = if g.ability_camera() {
            dt / 0.27
        } else {
            -dt / 0.25
        };
        self.travel = (self.travel + delta).clamp(0., 1.);
        if self.travel <= 0. {
            self.arm = 0.;
            return;
        }
        // Popcorn shares the sentry boom, including when used on its own.
        // A far obstacle by the target must not pull this camera forward.
        let safe_shot = (g.hero.id != "milho").then(|| {
            let eye = g.eye();
            let shot = g.ability_aim_point();
            eye.lerp(shot, (1. - 0.035 / shot.distance(eye).max(0.035)).max(0.))
        });
        self.arm = g.shoulder_arm(
            Self::offset(g),
            self.blend(),
            self.arm + dt * 5.5,
            safe_shot,
        );
    }

    pub(super) fn view(self, g: &Game, origin: Vec3) -> (Vec3, Vec3) {
        if self.travel <= 0. || self.arm <= 0.0001 {
            return (origin, g.forward());
        }
        let eye = g.eye() + Self::offset(g) * self.arm;
        if g.sentry_view() {
            return (eye, g.sentry_direction(eye));
        }
        // Converge gently on the simulation ray at a fixed distance. The
        // HUD projects the true contact, compensating near-range parallax
        // without camera jumps when an actor crosses the line of fire.
        // A high hook needs a shorter framing distance to keep the body
        // and the cable visible together. Ease out with the shoulder arm.
        let rise = Self::high_hook(g) * self.arm;
        // Keep the cable clear of the reticle and the release hint.
        let shoulder = Vec3::new(g.player.yaw.cos(), 0., g.player.yaw.sin());
        let aim = g.eye() + g.forward() * (12. - 10. * rise) + shoulder * (1.48 * rise);
        (eye, (aim - eye).normalize())
    }

    pub(super) fn body_mix(self, g: &Game) -> f32 {
        (self.arm * Self::offset(g).length() / 1.65).clamp(0., 1.)
    }

    pub(super) fn body_visible(self, g: &Game) -> bool {
        !g.buried() && self.body_mix(g) >= 1.
    }
}

impl Scene {
    pub fn in_ability_view(&self) -> bool {
        self.motion.ability.blend() > 0.
    }

    pub fn in_tunnel_view(&self) -> bool {
        self.motion.chase.blend() > 0.
    }

    pub(super) fn diving(&self, g: &Game, surge: f32) {
        let blend = self.motion.chase.blend();
        let p = &g.player;
        // Hide the actor when the lens has almost reached its head.
        if !(0.20..0.95).contains(&blend) || space::dist(self.camera.eye, p.pos) < 0.90 {
            return;
        }
        let depth = ((blend - 0.32) / 0.62).clamp(0., 1.);
        let scale = ((blend - 0.20) / 0.17).clamp(0.001, 1.);
        let rotation =
            Quat::from_rotation_y(PI - p.yaw) * Quat::from_rotation_x(0.28 + 0.44 * depth);
        let root = Mat4::from_scale_rotation_translation(
            Vec3::splat(scale * 0.83),
            rotation,
            p.pos - Vec3::Y * (1.96 * depth),
        );
        let actor = &self.cast["dioneia"][&g.config.skin];
        let pose = actor.model.pose(
            g.time,
            &State {
                attack: 0.86,
                special: 0.3,
                surge,
                ..Default::default()
            },
        );
        self.solid.v3("flash", Vec3::ZERO);
        self.solid.v3("tint", Vec3::ONE);
        actor.draw(&self.solid, root, &pose);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broto_sim::{data, Config, Obstacle};

    fn game() -> Game {
        let mut g = Game::new(
            Config {
                plant: "dioneia".into(),
                mode: "treino".into(),
                ..Default::default()
            },
            81,
        );
        g.player.pos = Vec3::ZERO;
        g.player.bonus_time = 3.;
        g
    }

    #[test]
    fn hiding_in_the_tunnel_overrides_a_lingering_shoulder_camera() {
        let mut g = game();
        let camera = AbilityChase { arm: 1., ..Default::default() };
        assert!(g.buried() && !camera.body_visible(&g));
        g.player.bonus_time = 0.;
        assert!(!g.buried() && camera.body_visible(&g));
    }

    #[test]
    fn tunnel_pullback_tracks_walls_and_ceiling_then_restores_pitch() {
        let mut g = game();
        let mut cam = Chase::default();
        g.player.pitch = -0.39;
        g.world.obstacles.clear();
        cam.step(&g, 0.38);
        let (open, _) = cam.view(&g, g.eye(), 70.);
        assert!(open.z > 3.4 && open.y > 2.);
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 2.,
            w: 7.,
            d: 0.2,
            h: 4.2,
            base: 0.,
            shape: 0,
        });
        cam.step(&g, 1. / 120.);
        let (closed, _) = cam.view(&g, g.eye(), 70.);
        assert!(closed.z < 1.75);
        g.world.obstacles[0] = Obstacle {
            x: 0.,
            z: 1.,
            w: 8.,
            d: 8.,
            h: 2.6,
            base: 2.2,
            shape: 0,
        };
        for _ in 0..18 {
            cam.step(&g, 1. / 30.);
        }
        let (low, _) = cam.view(&g, g.eye(), 70.);
        assert!(low.y < 2.05 && low.z > 0.4);
        g.world.obstacles.clear();
        cam.step(&g, 1. / 60.);
        assert!((cam.view(&g, g.eye(), 70.).0 - low).length() < 0.23);
        g.player.bonus_time = 0.;
        cam.step(&g, 0.24);
        let (eye, dir) = cam.view(&g, g.eye(), 70.);
        assert_eq!((eye, dir), (g.eye(), g.forward()));
    }

    #[test]
    fn tunnel_camera_uses_the_rectangular_bounds_independently() {
        let mut g = game();
        g.world.half = [45., 24.];
        g.world.obstacles.clear();
        g.player.pos = Vec3::new(42., 0., 0.);
        g.player.yaw = -PI * 0.5;
        let mut cam = Chase::default();
        cam.step(&g, 0.38);
        let (eye, _) = cam.view(&g, g.eye(), 70.);
        assert!((44.7..44.86).contains(&eye.x), "{eye:?}");

        g.player.pos = Vec3::new(42., 0., 23.4);
        g.player.yaw = 0.;
        cam.step(&g, 0.38);
        let (eye, _) = cam.view(&g, g.eye(), 70.);
        assert!((23.65..23.86).contains(&eye.z), "{eye:?}");
        assert!((eye.x - 42.).abs() < 0.001);
    }

    #[test]
    fn tunnel_lens_stays_inside_the_arena_and_sees_the_mound() {
        let mut g = game();
        let mut views = 0;
        for map in &data().maps {
            g.world = map.clone();
            let boxes = &g.world.obstacles;
            for x in [-23.65, -16., -8., -3., 0., 5., 11., 19., 23.65] {
                for z in [-23.65, -18., -9., -5., 0., 6., 10., 15., 23.65] {
                    let p = Vec3::new(
                        x / 23.65 * (map.half[0] - 0.35),
                        0.,
                        z / 23.65 * (map.half[1] - 0.35),
                    );
                    if !map.can_stand(p, 0.33) {
                        continue;
                    }
                    g.player.pos = p;
                    for i in 0..8 {
                        g.player.yaw = i as f32 * PI * 0.25;
                        g.player.pitch = [-1.31, 0., 1.31][i % 3];
                        let mut cam = Chase::default();
                        cam.step(&g, 0.38);
                        let (eye, dir) = cam.view(&g, g.eye(), 56.);
                        let focus = p + Vec3::Y * 0.27;
                        assert!(
                            eye.x.abs() < map.half[0] - 0.12 && eye.z.abs() < map.half[1] - 0.12
                        );
                        assert!(
                            space::visible_segment(boxes, g.eye(), eye, 0.09),
                            "{} {p:?} → {eye:?}",
                            map.id
                        );
                        assert!(
                            space::visible_segment(boxes, focus, eye, 0.055),
                            "{} {p:?} → {eye:?}",
                            map.id
                        );
                        for aspect in [0.8, 1.6, 3.55] {
                            let (uv, d) =
                                Camera::from(eye, eye + dir, Vec3::Y, aspect, 56.).project(focus);
                            assert!(
                                d > 0.
                                    && (uv.x - 0.5).abs() < 0.001
                                    && (0.56..0.76).contains(&uv.y)
                            );
                            views += 1;
                        }
                    }
                }
            }
        }
        println!(
            "{views} projeções da Dioneia em {} mapas",
            data().maps.len()
        );
        assert!(views > 6000);
    }
}

#[cfg(test)]
mod ability_tests {
    use super::*;
    use broto_sim::{Config, Input, Obstacle};

    fn arena(hero: &str) -> Game {
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                plant: hero.into(),
                fighter: hero.into(),
                side: if matches!(hero, "mergulhador" | "ferreiro") {
                    "zombie"
                } else {
                    "plant"
                }
                .into(),
                ..Default::default()
            },
            57,
        );
        g.world.obstacles.clear();
        g.enemies.clear();
        g.player.pos = Vec3::ZERO;
        g.player.pitch = 0.;
        g.player.yaw = 0.;
        g
    }

    fn activate(g: &mut Game) {
        g.step(
            1. / 60.,
            &Input {
                power: true,
                ..Default::default()
            },
        );
        assert!(
            g.ability_camera(),
            "{}: camera should follow the active Q",
            g.hero.id
        );
    }

    #[test]
    fn sentry_pan_across_distant_pillars_keeps_the_camera_at_arm_length() {
        let mut g = Game::new(
            Config {
                mode: "equipes".into(),
                map: "outono".into(),
                plant: "milho".into(),
                ..Default::default()
            },
            58,
        );
        g.enemies.clear();
        g.allies.clear();
        g.time = 12.;
        g.player.pos = Vec3::new(-3.45, 0., 1.2);
        g.player.grounded = true;
        g.player.yaw = 90_f32.to_radians();
        g.player.pitch = 0.095;
        activate(&mut g);
        g.player.stance.blend = 1.;
        let mut chase = AbilityChase::default();
        chase.step(&g, 0.35);
        let radius = chase.view(&g, g.eye()).0.distance(g.eye());
        assert!(radius > 4.2);
        // The aim crosses multiple edges on both sides of the lane. There
        // is room for a full orbit behind the player throughout this arc.
        // Return over the bench with the barrel pointed up.
        let pan = (102..=260).map(|i| (i as f32 * 0.5, 0.095));
        let back = (102..260).rev().map(|i| {
            let yaw = i as f32 * 0.5;
            (yaw, (0.095 + (130. - yaw) * 0.013).min(0.56))
        });
        for (yaw, pitch) in pan.chain(back) {
            if pitch > 0.095 {
                g.player.stance = Default::default();
                g.player.pop_prepare = 0.65;
            }
            g.player.yaw = yaw.to_radians();
            g.player.pitch = pitch;
            chase.step(&g, 1. / 60.);
            let (lens, _) = chase.view(&g, g.eye());
            let d = lens.distance(g.eye());
            assert!(chase.body_visible(&g));
            assert!((d - radius).abs() < 0.001, "yaw {yaw}°, radius {d}");
            assert!(space::visible_segment(
                &g.world.obstacles,
                g.eye(),
                lens,
                0.1
            ));
        }
    }

    #[test]
    fn sentry_sight_stays_centered_when_the_depth_changes() {
        let mut g = arena("milho");
        activate(&mut g);
        g.player.stance.blend = 1.;
        let mut chase = AbilityChase::default();
        g.player.pitch = 0.06; // Clear the ground at the far edge.
        for depth in [3., 21., 4., 38.] {
            // Priming the Surge on top of Q must keep the centred sight.
            g.player.pop_prepare = if depth > 20. { 0.65 } else { 0. };
            assert!(g.sentry_view());
            g.world.obstacles.clear();
            g.world.obstacles.push(Obstacle {
                x: 0.,
                z: -depth,
                w: 12.,
                d: 0.2,
                h: 4.,
                base: 0.,
                shape: 0,
            });
            chase.step(&g, 0.3);
            let (lens, look) = chase.view(&g, g.eye());
            let contact = g.ability_aim_point();
            assert!((contact.z + depth).abs() < 0.15, "{depth} m, {contact:?}");
            for fov in [52., 71., 96.] {
                let cam = Camera::from(lens, lens + look, Vec3::Y, 16. / 9., fov);
                let (uv, _) = cam.project(contact);
                assert!(uv.distance(Vec2::splat(0.5)) < 0.001, "{depth} m, {uv:?}");
            }
        }
    }

    #[test]
    fn exposed_ability_camera_retracts_at_walls_and_returns_after_cancellation() {
        let mut g = arena("milho");
        activate(&mut g);
        let mut chase = AbilityChase::default();
        for _ in 0..22 {
            g.step(1. / 60., &Input::default());
            chase.step(&g, 1. / 60.);
        }
        let (open, _) = chase.view(&g, g.eye());
        assert!(chase.body_visible(&g) && open.z > 3.9);
        let original_ray = g.forward();
        // Solid wall immediately behind the body, followed by a low roof.
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 1.4,
            w: 10.,
            d: 0.2,
            h: 4.,
            base: 0.,
            shape: 0,
        });
        chase.step(&g, 1. / 60.);
        let (closed, _) = chase.view(&g, g.eye());
        assert!(closed.z < 1.2 && !chase.body_visible(&g));
        assert!(space::visible_segment(
            &g.world.obstacles,
            g.eye(),
            closed,
            0.10
        ));
        g.world.obstacles[0] = Obstacle {
            x: 0.,
            z: 1.4,
            w: 10.,
            d: 10.,
            h: 3.,
            base: 2.1,
            shape: 0,
        };
        for _ in 0..30 {
            g.step(1. / 60., &Input::default());
            chase.step(&g, 1. / 60.);
        }
        let (low, _) = chase.view(&g, g.eye());
        assert!(low.y < 2.0 && space::visible_segment(&g.world.obstacles, g.eye(), low, 0.10));
        g.world.obstacles.clear();
        g.step(1. / 60., &Input::default());
        chase.step(&g, 1. / 60.);
        assert!(chase.view(&g, g.eye()).0.distance(low) < 0.45);
        g.step(
            1. / 60.,
            &Input {
                power: true,
                ..Default::default()
            },
        );
        assert!(!g.ability_camera());
        for _ in 0..16 {
            g.step(1. / 60., &Input::default());
            chase.step(&g, 1. / 60.);
        }
        assert_eq!(chase.view(&g, g.eye()), (g.eye(), original_ray));
    }

    #[test]
    fn orchid_shoulder_view_projects_the_actual_ray_contact_and_ends_on_dash() {
        let mut g = arena("orquidea");
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -8.,
            w: 12.,
            d: 0.4,
            h: 8.,
            base: 0.,
            shape: 0,
        });
        g.step(
            1. / 60.,
            &Input {
                jump: true,
                jump_held: true,
                ..Default::default()
            },
        );
        assert!(!g.ability_camera());
        for _ in 0..60 {
            g.step(
                1. / 60.,
                &Input {
                    jump_held: true,
                    ..Default::default()
                },
            );
            if g.ability_camera() {
                break;
            }
        }
        assert!(g.ability_camera());
        let mut chase = AbilityChase::default();
        chase.step(&g, 0.30);
        assert!(chase.body_visible(&g));
        let (eye, direction) = chase.view(&g, g.eye());
        let shot = g.ability_aim_point();
        assert!((shot - g.eye()).normalize().dot(g.forward()) > 0.9999);
        let camera = Camera::from(eye, eye + direction, Vec3::Y, 16. / 9., 71.);
        let (uv, depth) = camera.project(shot);
        assert!(depth > 0. && (0.44..0.56).contains(&uv.x) && (0.40..0.60).contains(&uv.y));
        // A closer wall exposes the parallax the HUD needs to compensate.
        g.world.obstacles[0].z = -0.9;
        let (near, _) = camera.project(g.ability_aim_point());
        assert!((near - uv).length() > 0.06);
        g.step(
            1. / 60.,
            &Input {
                dash: true,
                ..Default::default()
            },
        );
        assert!(!g.ability_camera());
        chase.step(&g, 0.26);
        assert_eq!(chase.view(&g, g.eye()), (g.eye(), g.forward()));
    }

    #[test]
    fn hammer_charge_follows_the_windup_and_returns_on_brake() {
        let mut g = arena("ferreiro");
        activate(&mut g);
        let mut chase = AbilityChase::default();
        chase.step(&g, 0.30);
        assert!(chase.body_visible(&g));
        for _ in 0..32 {
            g.step(1. / 60., &Input::default());
        }
        assert!(g.ability_camera() && g.player.pos.z < -0.5);
        g.step(1. / 60., &Input { power: true, ..Default::default() });
        assert!(!g.ability_camera());
        assert!(g.vanguard_locked(0));
        chase.step(&g, 0.26);
        assert_eq!(chase.view(&g, g.eye()), (g.eye(), g.forward()));
    }

    #[test]
    fn diver_high_tether_keeps_otto_and_the_anchor_in_frame() {
        for (pitch, distance) in [(0.55, 5.8), (0.83, 5.8), (1.03, 2.), (1.20, 1.5)] {
            let mut g = arena("mergulhador");
            g.world.obstacles.push(Obstacle {
                x: 0.,
                z: -distance - 0.2,
                w: 12.,
                d: 0.4,
                h: 10.,
                base: 0.,
                shape: 0,
            });
            g.player.pitch = pitch;
            let aim = g.forward();
            activate(&mut g);
            let anchor = g.cable_point().unwrap();
            let mut chase = AbilityChase::default();
            let mut peak = 0.0_f32;
            let mut framed = 0;
            for _ in 0..90 {
                chase.step(&g, 1. / 60.);
                peak = peak.max(g.player.pos.y);
                if g.player.tow_left > 0. && chase.blend() >= 0.99 {
                    let (eye, look) = chase.view(&g, g.eye());
                    assert!(chase.body_visible(&g) && eye.y >= g.eye().y, "{eye:?}");
                    let camera = Camera::from(eye, eye + look, Vec3::Y, 4. / 3., 52.);
                    framed += 1;
                    for point in [anchor, g.player.pos + Vec3::Y * 1.3] {
                        let (uv, depth) = camera.project(point);
                        assert!(
                            depth > 0. && (0. ..=1.).contains(&uv.x) && (0. ..=1.).contains(&uv.y),
                            "{pitch}: {point:?} -> {uv:?}"
                        );
                    }
                }
                assert_eq!(g.forward(), aim);
                g.step(1. / 60., &Input::default());
            }
            assert!(peak > 2.5 && framed >= 18);
            assert_eq!(chase.view(&g, g.eye()), (g.eye(), g.forward()));
        }
    }

    #[test]
    fn both_diver_actions_drive_the_same_camera_and_finish_independently() {
        let mut g = arena("mergulhador");
        let i = g.add_enemy("bruto", Vec3::NEG_Z * 8.);
        let start = g.enemies[i].pos;
        assert_eq!(g.power_preview().kind, "puxao");
        activate(&mut g);
        let mut chase = AbilityChase::default();
        chase.step(&g, 0.30);
        assert!(chase.body_visible(&g));
        g.step(0.2, &Input::default());
        assert!(g.enemies[i].pos.distance(start) > 0.1);
        assert_eq!(g.cable_point(), Some(g.enemies[i].center()));
        for _ in 0..8 {
            g.step(0.25, &Input::default());
        }
        chase.step(&g, 0.26);
        assert!(!g.ability_camera());
        assert_eq!(chase.view(&g, g.eye()), (g.eye(), g.forward()));

        let mut g = arena("mergulhador");
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -8.,
            w: 12.,
            d: 0.4,
            h: 4.,
            base: 0.,
            shape: 0,
        });
        let preview = g.power_preview();
        assert_eq!(preview.kind, "tracao");
        activate(&mut g);
        let anchor = g.cable_point().unwrap();
        let mut chase = AbilityChase::default();
        chase.step(&g, 0.30);
        assert!(chase.body_visible(&g));
        // Motion now swings sideways as well as toward the pivot.
        assert_eq!(preview.paths[0], [g.eye(), anchor]);
        let path = &preview.paths[1];
        g.step(broto_sim::TOW_SECONDS / 3., &Input::default());
        assert_eq!(g.cable_point(), Some(anchor));
        let here = g.player.pos + 0.3 * Vec3::Y;
        assert!(g.player.pos.x.abs() > 1. && g.player.pos.length() > 2.);
        let elapsed = broto_sim::TOW_SECONDS - g.player.tow_left;
        assert!((0.199..0.217).contains(&elapsed));
        let f = (path.len() - 1) as f32 * elapsed / broto_sim::TOW_SECONDS;
        let k = f as usize;
        let forecast = path[k].lerp(path[k + 1], f.fract());
        assert!(here.distance(forecast) < 0.025, "{here:?} vs {forecast:?}");
        for _ in 0..4 {
            g.step(0.25, &Input::default());
        }
        chase.step(&g, 0.26);
        assert!(!g.ability_camera());
        assert!(g.player.pos.distance(preview.center) < 0.13);
        assert_eq!(chase.view(&g, g.eye()), (g.eye(), g.forward()));
    }
}
