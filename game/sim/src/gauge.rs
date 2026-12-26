//! The shell responds to incoming fire. The boiler rewards confirmed shots,
//! never individual fragments of a single round.
use super::*;
use crate::space::{direction, flat, visible_segment};

pub const SHELL_REACH: f32 = 5.25;
pub const SHELL_HALF_ANGLE: f32 = std::f32::consts::FRAC_PI_6;

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
pub struct Gauge {
    pub heat: f32,
    pub pressure: u8,
    pub steady: f32,
    cooling: f32,
    #[serde(skip)]
    charged_shot: bool,
}

pub(super) fn frontal(from: Vec3, pos: Vec3, front: Vec3) -> bool {
    flat(from - pos).normalize_or_zero().dot(front) >= 0.5
}

impl Gauge {
    pub fn reach(self) -> f32 {
        SHELL_REACH * (0.65 + self.heat * 0.35)
    }

    pub(crate) fn valid(self) -> bool {
        (0. ..=1.).contains(&self.heat)
            && self.pressure <= 2
            && (0. ..=1.5).contains(&self.steady)
            && (0. ..=1.5).contains(&self.cooling)
    }

    fn advance(&mut self, dt: f32) {
        self.steady = (self.steady - dt).max(0.);
        if self.heat > 0. {
            self.heat = (self.heat - (dt - self.cooling).max(0.) * 0.19).max(0.);
            self.cooling = (self.cooling - dt).max(0.);
        }
    }

    pub(crate) fn begin_round(&mut self) {
        self.charged_shot = false;
    }

    pub(crate) fn confirm_round(&mut self) {
        if !self.charged_shot {
            self.pressure = (self.pressure + 1).min(2);
            self.charged_shot = true;
        }
    }

    pub(crate) fn absorb(&mut self, from: Vec3, pos: Vec3, front: Vec3, damage: f32) {
        if damage > 0. && frontal(from, pos, front) {
            self.heat = (self.heat + (damage / 44.).min(0.50)).min(1.);
            self.cooling = 1.5;
        }
    }
}

impl Game {
    /// The preview and the emitted wave share one clipped front. Sample the
    /// arc once at release, so turning or stepping cannot bend the effect.
    pub fn shell_front(&self, source: Vec3, forward: Vec3, reach: f32) -> Vec<Vec3> {
        let axis = flat(forward).normalize_or(Vec3::NEG_Z);
        let side = Vec3::new(-axis.z, 0., axis.x);
        let reach = reach.clamp(0., SHELL_REACH);
        (-12..=12)
            .map(|i| {
                let (x, z) = (i as f32 / 12. * SHELL_HALF_ANGLE).sin_cos();
                let ray = axis * z + side * x;
                let d = space::wall_distance(&self.world.obstacles, source, ray, reach, 0.);
                source + ray * d.min(reach)
            })
            .collect()
    }

    pub(crate) fn advance_gauges(&mut self, dt: f32) {
        self.player.gauge.advance(dt);
        for z in self.allies.iter_mut().chain(&mut self.enemies) {
            z.gauge.advance(dt);
        }
    }

    /// Called exactly once on the equipment edge, after setting the new form.
    pub(crate) fn finish_switch(&mut self, actor: Target) {
        let (shell, alternate, forward, pos, gauge, impulse) = if actor == Target::Player {
            let p = &mut self.player;
            (
                self.hero.id == "cacau",
                p.alternate,
                direction(p.yaw, 0.),
                p.pos,
                &mut p.gauge,
                &mut p.impulse,
            )
        } else {
            let z = self.bot_mut(actor);
            (
                z.kind == "cacau",
                z.form == 1,
                Vec3::new(z.angle.sin(), 0., z.angle.cos()),
                z.pos,
                &mut z.gauge,
                &mut z.impulse,
            )
        };
        let source = pos + Vec3::Y * 0.87;
        if !shell {
            gauge.steady = 0.;
            if gauge.pressure == 2 {
                gauge.pressure = 0;
                if alternate {
                    gauge.steady = 1.5;
                }
                // Use the normal impulse solver, which collides on every step.
                impulse.start(forward * if alternate { -1.8 } else { 1.55 }, false);
                let nozzle = source + forward * if alternate { 0.44 } else { -0.40 };
                self.burst(nozzle, 16, "#d5faff");
                self.ring(nozzle, 0.72, "#ace6ea");
            }
            return;
        }
        if alternate || gauge.heat <= 0. {
            return;
        }
        let heat = gauge.heat;
        let reach = gauge.reach();
        *gauge = Gauge::default();
        let friendly = self.target_friendly(actor);
        let id = self.actor_id(actor);
        // A bounded reward even when several full volleys hit together.
        let damage = (8. + 16. * heat) * if self.teams { 1. } else { 1.4 };
        self.burst(source + forward * 0.52, 15, "#ffb361");
        self.emit(
            "ring",
            Event {
                pos: source,
                r: reach,
                ..Event::ray(
                    source,
                    source + forward * reach,
                    "shell_heat",
                    "#ff9d37",
                    Some(id),
                )
            },
        );
        for target in self.team_targets(!friendly) {
            if !self.target_alive(target) || self.protected(target) {
                continue;
            }
            let body = self.target_body(target);
            let delta = body - source;
            if delta.length() > reach
                || flat(delta).normalize_or_zero().dot(forward) < SHELL_HALF_ANGLE.cos()
                || !visible_segment(&self.world.obstacles, source, body, 0.02)
            {
                continue;
            }
            self.skill_damage(id, friendly, target, damage, source);
            if self.target_alive(target) && self.result_left <= 0. {
                self.push_target(target, pos, 0.85 + 1.9 * heat);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn arena(hero: &str) -> Game {
        let mut g = Game::new(
            Config {
                mode: "equipes".into(),
                side: if hero == "maquinista" {
                    "zombie"
                } else {
                    "plant"
                }
                .into(),
                fighter: "maquinista".into(),
                plant: "cacau".into(),
                ..Default::default()
            },
            6,
        );
        g.world.obstacles.clear();
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = -0.10;
        g.player.grounded = true;
        g.player.invulnerable = 0.;
        g.player.spawn_protection = 0.;
        g.enemies.truncate(1);
        g.allies.clear();
        let z = &mut g.enemies[0];
        z.pos = -Vec3::Z * 3.;
        z.spawn_protection = 0.;
        z.hp_max = 900.;
        z.hp = z.hp_max;
        z.shield = 0.;
        g
    }
    #[test]
    fn gauge_confirmed_rounds_count_once_and_a_switch_cannot_reload() {
        let mut g = arena("maquinista");
        g.shoot();
        assert_eq!(g.player.gauge.pressure, 1, "one scatter volley");
        g.player.next_shot = 0.;
        g.shoot();
        assert_eq!(g.player.gauge.pressure, 2);
        let ammo = g.player.ammo;
        g.toggle_equipment();
        assert_eq!(g.player.ammo, ammo);
        assert_eq!(g.player.gauge.pressure, 0);
        assert!(g.player.gauge.steady > 1.);
        assert!(g.player.impulse.moving());
        let stable = ballistics::spread(g.hero, &g.player);
        g.advance_gauges(2.);
        assert!(ballistics::spread(g.hero, &g.player) > stable);
        assert!(g.player.impulse.advance(0.6).z > 1.);
        g.player.gauge.pressure = 2;
        g.toggle_equipment();
        assert!(g.player.impulse.advance(0.6).z < -1.);
        assert_eq!(g.player.ammo, ammo);
    }

    #[test]
    fn gauge_front_only_cools_and_releases_one_bounded_cone() {
        let mut g = arena("cacau");
        g.toggle_equipment();
        g.harm(Target::Player, 10., Vec3::Z, false);
        assert_eq!(g.player.gauge.heat, 0.);
        for _ in 0..3 {
            g.harm(Target::Player, 30., -Vec3::Z, false);
        }
        assert_eq!(g.player.gauge.heat, 1.);
        g.advance_gauges(1.);
        assert_eq!(g.player.gauge.heat, 1.);
        g.advance_gauges(1.);
        assert!(g.player.gauge.heat < 1.);
        let before = g.enemies[0].hp;
        g.toggle_equipment();
        let dealt = before - g.enemies[0].hp;
        assert!((8. ..=24.).contains(&dealt), "{dealt}");
        assert!(g.enemies[0].impulse.moving());
        assert_eq!(g.player.gauge.heat, 0.);
        g.toggle_equipment();
        g.toggle_equipment();
        assert_eq!(before - g.enemies[0].hp, dealt);
    }

    #[test]
    fn gauge_walls_block_cone_and_dry_fire_does_not_charge_the_boiler() {
        for id in ["cacau", "maquinista"] {
            let mut g = arena(id);
            g.world.obstacles.push(Obstacle {
                x: 0.,
                z: -1.5,
                base: 0.,
                h: 3.,
                w: 4.,
                d: 0.35,
                shape: 0,
            });
            if id == "cacau" {
                g.toggle_equipment();
                g.player.gauge.heat = 1.;
                g.toggle_equipment();
            } else {
                g.shoot();
            }
            assert_eq!(g.player.gauge.pressure, 0);
            assert_eq!(g.enemies[0].hp, g.enemies[0].hp_max);
            assert!(!g.enemies[0].impulse.moving());
        }
    }

    #[test]
    fn gauge_the_two_edges_of_the_warning_match_the_hit_and_push() {
        for degrees in [-50_f32, -31., -29., 0., 29., 31., 50.] {
            let mut g = arena("cacau");
            g.toggle_equipment();
            g.player.gauge.heat = 1.;
            g.enemies[0].pos = direction(degrees.to_radians(), 0.) * 3.;
            let old = g.enemies[0].hp;
            let forecast = g.power_preview();
            let arc = forecast.paths.last().unwrap();
            let origin = g.player.pos + Vec3::Y * 0.87;
            for end in [arc[0], *arc.last().unwrap()] {
                assert!(((end - origin).angle_between(-Vec3::Z).to_degrees() - 30.).abs() < 0.01);
            }
            g.events.clear();
            g.toggle_equipment();
            assert_eq!(g.enemies[0].hp < old, degrees.abs() < 30.);
            assert_eq!(g.enemies[0].impulse.moving(), degrees.abs() < 30.);
            assert!(!g.events.iter().any(|e| e.kind == "beam"));
            let mut waves = g.events.iter().filter(|e| e.style == "shell_heat");
            let wave = waves.next().unwrap();
            assert!(waves.next().is_none());
            assert_eq!(g.shell_front(wave.a, wave.b - wave.a, wave.r), *arc);
        }
    }
}
