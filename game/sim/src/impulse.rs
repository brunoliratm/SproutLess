//! External motion is separate from walking, stun and aim. We integrate the
//! same distance curve at every physics rate and collide each slice in place.
use super::*;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Impulse {
    travel: Vec3,
    age: f32,
    duration: f32,
    pull: bool,
}

const SETTLE: f32 = 0.14;

impl Impulse {
    fn progress(self) -> f32 {
        if self.age >= self.duration {
            return 1.;
        }
        let t = self.age / self.duration;
        if self.pull {
            // The line takes up tension, then brakes as the target comes in.
            t * t * (3. - 2. * t)
        } else {
            // A blow reaches its peak speed earlier, with a longer skid.
            t * t * (6. + t * (3. * t - 8.))
        }
    }

    pub(crate) fn start(&mut self, displacement: Vec3, pull: bool) {
        let displacement = flat(displacement);
        if displacement.length_squared() < 0.0001 {
            return;
        }
        // Combine simultaneous impacts without replaying distance already
        // covered. Opposing hits can cancel one another.
        let travel = displacement + self.travel * (1. - self.progress());
        let distance = travel.length();
        if distance < 0.01 {
            *self = Self::default();
            return;
        }
        *self = Self {
            travel,
            age: 0.,
            duration: 0.17 + 0.043 * distance.min(4.) + 0.024 * (distance - 4.).max(0.),
            pull,
        };
    }

    pub(crate) fn advance(&mut self, dt: f32) -> Vec3 {
        if self.duration == 0. {
            return Vec3::ZERO;
        }
        let before = self.progress();
        self.age += dt;
        let shift = self.travel * (self.progress() - before);
        if self.age >= self.duration + SETTLE {
            *self = Self::default();
        }
        shift
    }

    /// Signed lean in world space. The small counter-movement at the end
    /// belongs to the pose only and must never pull a body back through cover.
    pub fn reaction(self) -> Vec3 {
        if self.duration == 0. {
            return Vec3::ZERO;
        }
        let lean = if self.age < self.duration {
            let t = self.age / self.duration;
            let peak = if self.pull { 0.45 } else { 0.30 };
            let x = if t < peak {
                t / peak
            } else {
                (1. - t) / (1. - peak)
            };
            x * (2. - x)
        } else {
            let t = ((self.age - self.duration) / SETTLE).min(1.);
            -0.18 * 4. * t * (1. - t)
        };
        self.travel.normalize_or_zero() * (self.travel.length() / 2.).sqrt().min(1.) * lean
    }

    pub fn pulling(self) -> bool {
        self.pull && self.moving()
    }

    pub fn remaining(self) -> f32 {
        (self.duration - self.age).max(0.)
    }

    pub fn moving(self) -> bool {
        self.age < self.duration
    }
}

impl Enemy {
    pub(crate) fn displace(&mut self, movement: Vec3, pull: bool) {
        if self.hp > 0. && !self.d.boss && self.leap.is_none() {
            self.impulse.start(movement, pull);
        }
    }
}

impl Game {
    /// Move before measuring voluntary strides, including when the bot is
    /// stunned or the training target is standing still.
    pub(crate) fn advance_impulses(&mut self, dt: f32) {
        for z in self.enemies.iter_mut().chain(&mut self.allies) {
            // Humans integrate impulses in move_player.
            if self.guest_ids.contains(&Some(z.id)) {
                continue;
            }
            if z.hp <= 0. || z.spawn_protection > 0. || z.buried() || z.burrow > 0. {
                z.impulse = Impulse::default();
                continue;
            }
            let delta = z.impulse.advance(dt);
            if delta != Vec3::ZERO {
                z.knockback(&self.world, delta);
                if !z.impulse.moving() {
                    z.repath = 0.;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aid::tests::{add_bot, team_arena};

    #[test]
    fn impulse_resolves_identical_distances_and_releases_the_pose_at_all_frame_rates() {
        for rate in [24, 30, 45, 60, 120, 144, 240] {
            let dt = 1. / rate as f32;
            for (meters, pull) in [(1.1, false), (1.55, true), (4.2, false), (27., true)] {
                let mut impulse = Impulse::default();
                impulse.start(Vec3::X * meters, pull);
                let mut pos = 0.;
                let mut peak = 0_f32;
                let mut recover = false;
                for _ in 0..rate * 2 {
                    let dx = impulse.advance(dt).x;
                    pos += dx;
                    assert!(dx >= -0.00001 && dx < meters * 0.40);
                    let lean = impulse.reaction().x;
                    peak = peak.max(lean);
                    recover |= lean < 0.;
                }
                assert!((pos - meters).abs() < 0.0001);
                assert!(peak > 0.45 && recover);
                assert!(!impulse.moving());
                assert_eq!(impulse.reaction(), Vec3::ZERO);
            }
        }
    }

    #[test]
    fn anchor_pulls_the_player_and_bot_over_time_without_steering_the_camera() {
        let mut g = team_arena();
        let sailor = add_bot(&mut g, "marujo", false, Vec3::ZERO);
        g.bot_mut(sailor).d.damage = 34.;
        let start = Vec3::Z * 3.4;
        g.player.pos = start;
        g.player.spawn_protection = 0.;
        g.player.invulnerable = 0.;
        g.player.yaw = 0.36;
        g.bot_melee(sailor, melee("marujo").unwrap());
        assert!(g.player.impulse.moving());
        assert_eq!(g.player.pos, start);
        let bot = add_bot(&mut g, "lirio", true, start + 6. * Vec3::X);
        g.push_target(bot, 6. * Vec3::X, -1.55);
        for frame in 1..=36 {
            g.advance_impulses(1. / 60.);
            g.move_player(1. / 60., &Input::default());
            assert!((g.player.pos.z - g.bot(bot).pos.z).abs() < 0.0001);
            assert!((g.player.yaw - 0.36).abs() < 0.0001);
            if frame == 6 {
                assert!((2.0..3.3).contains(&g.player.pos.z));
                assert!(g.player.impulse.reaction().z < -0.4);
            }
        }
        assert!((g.player.pos.z - 1.85).abs() < 0.001);
        assert_eq!(g.player.impulse.reaction(), Vec3::ZERO);
    }

    #[test]
    fn digging_or_reaching_a_protected_spawn_ends_external_motion() {
        let mut g = Game::new(
            Config {
                plant: "dioneia".into(),
                mode: "equipes".into(),
                ..Default::default()
            },
            49,
        );
        g.player.pos = Vec3::ZERO;
        g.player.spawn_protection = 0.;
        g.player.impulse.start(Vec3::X, true);
        g.enter_tunnel();
        g.move_player(1. / 45., &Input::default());
        assert!(!g.player.impulse.moving());
        g.leave_tunnel();
        g.player.impulse.start(Vec3::X, false);
        g.player.spawn_protection = 0.15;
        g.move_player(1. / 45., &Input::default());
        assert!(!g.player.impulse.moving());
        assert_eq!(g.player.pos, Vec3::ZERO);
    }

    #[test]
    fn impulse_cannot_cross_cover_or_resume_after_a_respawn() {
        let mut g = team_arena();
        g.player.pos = Vec3::ZERO;
        g.player.spawn_protection = 0.;
        g.player.invulnerable = 0.;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 1.3,
            w: 12.,
            d: 0.2,
            base: 0.,
            h: 2.7,
            shape: 0,
        });
        let victim = add_bot(&mut g, "maquinista", false, Vec3::X * 2.);
        g.push_target(victim, Vec3::X * 2. - Vec3::Z, 4.2);
        g.push_target(Target::Player, -Vec3::Z, 4.2);
        for _ in 0..40 {
            g.advance_impulses(1. / 60.);
            g.move_player(1. / 60., &Input::default());
            assert!(g.player.pos.z < 0.9);
            assert!(g.bot(victim).pos.z < 0.7);
        }
        assert!(g.player.pos.z > 0.5 && g.bot(victim).pos.z > 0.3);
        g.push_target(Target::Player, Vec3::Z, 3.);
        assert!(g.player.impulse.moving());
        g.down();
        assert!(!g.player.impulse.moving());
        assert_eq!(g.player.impulse.reaction(), Vec3::ZERO);
    }
}
