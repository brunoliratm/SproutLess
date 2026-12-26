//! Iara's petal vortex. The server commits a ground point once, then
//! samples the occupants at the end of the warning, not at cast time.
use crate::space::*;
use crate::*;

const REACH: f32 = 8.;
const RADIUS: f32 = 3.6;
const MAX_PULL: f32 = 2.4;
const DELAY: f32 = 0.45;
const FADE: f32 = 0.32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Whirlpool {
    pub owner: u64,
    pub friendly: bool,
    pub center: Vec3,
    pub age: f32,
}

impl Whirlpool {
    pub fn radius(&self) -> f32 {
        RADIUS
    }

    pub fn warning(&self) -> f32 {
        (self.age / DELAY).clamp(0., 1.)
    }

    pub fn fade(&self) -> f32 {
        (1. - (self.age - DELAY) / FADE).clamp(0., 1.)
    }

    pub(crate) fn valid(&self) -> bool {
        self.center.is_finite()
            && self.center.abs().max_element() <= 1000.
            && (0. ..=DELAY + FADE).contains(&self.age)
    }
}

impl Game {
    pub(crate) fn whirlpool_preview(&self, actor: Target, eye: Vec3, aim: Vec3) -> PowerPreview {
        let from = self.target_pos(actor);
        let to = flat(aim - from).clamp_length_max(REACH);
        let center = self.surface((from + to).with_y(aim.y));
        let p = PowerPreview::new(center, RADIUS, DELAY, "area", false);
        if !self.world.can_stand_height(center, 0.12, 0.4)
            || self.sheltered(center, !self.target_friendly(actor))
        {
            return p.invalid("Mire em uma área livre.");
        }
        if !visible_segment(&self.world.obstacles, eye, center + Vec3::Y * 0.32, 0.015) {
            return p.invalid("O caminho da habilidade está bloqueado.");
        }
        p
    }

    pub(crate) fn cast_whirlpool(&mut self, actor: Target, center: Vec3) {
        self.set_shield(actor, false);
        let owner = self.actor_id(actor);
        let friendly = self.target_friendly(actor);
        self.artifacts.whirlpools.push(Whirlpool {
            owner,
            friendly,
            center,
            age: 0.,
        });
        self.world_sound(center, "whizz", 0.58);
    }

    pub(crate) fn tick_whirlpools(&mut self, dt: f32) {
        let mut pools = std::mem::take(&mut self.artifacts.whirlpools);
        pools.retain_mut(|pool| {
            let previous = pool.age;
            pool.age += dt;
            if previous < DELAY && pool.age >= DELAY {
                self.resolve_whirlpool(pool);
            }
            pool.age < DELAY + FADE
        });
        self.artifacts.whirlpools = pools;
    }

    fn resolve_whirlpool(&mut self, pool: &Whirlpool) {
        let source = pool.center + Vec3::Y * 0.32;
        self.burst(source, 18, "#a3efff");
        self.world_sound(source, "vortex", 0.8);
        let mut victims = self.team_targets(!pool.friendly);
        victims.retain(|&victim| {
            if !self.exposed_target(victim) {
                return false;
            }
            let feet = self.target_pos(victim);
            let gap = dist(feet, pool.center);
            if gap > RADIUS || (feet.y - pool.center.y).abs() > 1.5 {
                return false;
            }
            // Check both the damage ray and the low water line, so even
            // short cover blocks suction. Actual movement is swept in Impulse.
            visible_segment(
                &self.world.obstacles,
                source,
                self.target_body(victim),
                0.025,
            ) && visible_segment(&self.world.obstacles, source, feet + Vec3::Y * 0.30, 0.025)
        });
        let grouped = victims.len() > 1;
        for victim in victims {
            let feet = self.target_pos(victim);
            self.skill_damage(pool.owner, pool.friendly, victim, 30., pool.center);
            if self.target_alive(victim) {
                // Opposing bodies meet at the center instead of stacking there.
                // Crowd collision handles neighbors approaching from the same side.
                let stop = match victim {
                    _ if !grouped => 0.,
                    Target::Player => PLAYER_RADIUS,
                    _ => self.bot(victim).d.radius,
                };
                let pull = (dist(feet, pool.center) - stop).clamp(0., MAX_PULL);
                self.push_target(victim, pool.center, -pull);
                self.status_target(victim, 1.2, 0.);
                self.burst(feet + Vec3::Y * 0.65, 5, "#ffb7e9");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aid::tests::add_bot;

    fn arena() -> Game {
        let mut g = Game::new(
            Config {
                plant: "vitoria".into(),
                mode: "infinito".into(),
                ..Default::default()
            },
            72,
        );
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.allies.clear();
        g.enemies.clear();
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        g.player.spawn_protection = 0.;
        g.player.power_cd = 0.;
        g
    }

    fn wall(z: f32) -> Obstacle {
        Obstacle {
            x: 0.,
            z,
            w: 4.,
            d: 0.3,
            h: 4.,
            base: 0.,
            shape: 0,
        }
    }

    #[test]
    fn preview_and_burst_use_one_point_and_one_visible_hostile_sample() {
        let mut g = arena();
        let p = g.power_preview();
        assert!(p.valid, "{}", p.reason);
        assert!(p.center.distance(Vec3::ZERO) <= REACH);
        assert_eq!(p.radius, RADIUS);
        g.use_power();
        let center = g.artifacts.whirlpools[0].center;
        assert_eq!(center, p.center);
        assert!(g.player.power_cd > 0.);
        let friend = add_bot(&mut g, "lirio", true, center + Vec3::X * 1.8);
        let caught = add_bot(&mut g, "ferreiro", false, center + Vec3::X * 3.2);
        let near = add_bot(&mut g, "marujo", false, center - Vec3::X * 0.8);
        let covered = add_bot(&mut g, "marujo", false, center + Vec3::Z * 2.5);
        let outside = add_bot(&mut g, "marujo", false, center + Vec3::X * 4.1);
        g.world.obstacles.push(wall(center.z + 1.3));
        let hp = g.bot(caught).hp;
        g.tick_artifacts(DELAY - 0.01);
        assert_eq!(g.bot(caught).hp, hp);
        assert!(!g.bot(caught).impulse.moving());
        assert!(!g.events.iter().any(|e| e.name == "vortex"));
        g.tick_artifacts(0.02);
        let sound = g.events.iter().find(|e| e.name == "vortex").unwrap();
        assert_eq!(sound.source, "world");
        assert_eq!(sound.pos, center + Vec3::Y * 0.32);
        assert_eq!(g.bot(caught).hp, hp - 30.);
        assert_eq!(g.bot(caught).slow, 1.2);
        for safe in [friend, covered, outside] {
            let z = g.bot(safe);
            assert_eq!(z.hp, z.hp_max);
            assert_eq!(z.slow, 0.);
            assert!(!z.impulse.moving());
        }
        g.advance_impulses(0.5);
        assert!((dist(g.target_pos(caught), center) - 0.8).abs() < 0.001);
        assert!((dist(g.target_pos(near), center) - g.bot(near).d.radius).abs() < 0.001);
        g.tick_artifacts(0.6);
        assert_eq!(g.events.iter().filter(|e| e.name == "vortex").count(), 1);
        assert_eq!(g.bot(caught).hp, hp - 30.);
        assert!(g.artifacts.whirlpools.is_empty());
    }

    #[test]
    fn opposing_rivals_are_drawn_together_over_time_without_crossing() {
        let mut g = arena();
        let center = Vec3::NEG_Z * 7.;
        let left = add_bot(&mut g, "marujo", false, center - Vec3::X * 2.8);
        let right = add_bot(&mut g, "mergulhador", false, center + Vec3::X * 2.6);
        let clearance = g.bot(left).d.radius + g.bot(right).d.radius;
        g.cast_whirlpool(Target::Player, center);
        g.tick_artifacts(DELAY);
        assert!(g.bot(left).impulse.pulling() && g.bot(right).impulse.pulling());
        for frame in 1..=24 {
            g.advance_impulses(1. / 60.);
            let gap = g.target_pos(right).x - g.target_pos(left).x;
            assert!(gap >= clearance - 0.001);
            if frame == 8 {
                assert!((2. ..4.).contains(&gap));
            }
        }
        assert!((dist(g.target_pos(left), g.target_pos(right)) - clearance).abs() < 0.001);
    }

    #[test]
    fn a_single_rival_reaches_center_and_a_group_never_pushes_anyone_out() {
        let mut g = arena();
        let center = Vec3::NEG_Z * 6.;
        let near = add_bot(&mut g, "marujo", false, center - Vec3::X * 0.2);
        let far = add_bot(&mut g, "ferreiro", false, center + Vec3::X * 2.4);
        g.cast_whirlpool(Target::Player, center);
        g.tick_artifacts(DELAY);
        assert!(!g.bot(near).impulse.moving());
        g.advance_impulses(0.5);
        g.bot_mut(far).pos = center + Vec3::X * 5.;
        g.cast_whirlpool(Target::Player, center);
        g.tick_artifacts(DELAY);
        g.advance_impulses(0.5);
        assert!(dist(g.target_pos(near), center) < 0.001);
    }

    #[test]
    fn hidden_ground_is_invalid_and_bots_can_cast_with_a_clear_lane() {
        let mut g = arena();
        let eye = g.eye();
        let ground = Vec3::NEG_Z * 6.;
        g.world.obstacles.push(wall(-3.));
        assert!(!g.whirlpool_preview(Target::Player, eye, ground).valid);
        g.world.obstacles.clear();
        let actor = add_bot(&mut g, "vitoria", true, Vec3::ZERO);
        let foe = add_bot(&mut g, "ferreiro", false, ground);
        let hp = g.bot(foe).hp;
        g.bot_mut(actor).angle = std::f32::consts::PI;
        g.bot_mut(actor).ability = 0.;
        g.maybe_bot_power(actor);
        assert_eq!(g.artifacts.whirlpools.len(), 1);
        g.tick_artifacts(DELAY);
        assert!(g.bot(foe).hp < hp);
    }

    #[test]
    fn lan_replica_sees_the_host_warning_and_a_rival_can_evade_before_contact() {
        let host = Config {
            mode: "equipes".into(),
            plant: "vitoria".into(),
            ..Default::default()
        };
        let guest = Config {
            side: "zombie".into(),
            fighter: "ferreiro".into(),
            ..host.clone()
        };
        let mut g = Game::new_lan(host, guest.clone(), 15).unwrap();
        let owner = g.guest_id(0).unwrap();
        let mut client = Game::new_replica(guest, 15, owner).unwrap();
        let actor = g.source_actor(owner, false).unwrap();
        g.player.pos = Vec3::X * 3.;
        g.bot_mut(actor).pos = Vec3::X;
        g.bot_mut(actor).spawn_protection = 0.;
        g.cast_whirlpool(Target::Player, Vec3::ZERO);
        g.tick_artifacts(0.12);
        client
            .apply_snapshot(&g.partner_snapshot().unwrap())
            .unwrap();
        let replica = &client.artifacts.whirlpools[0];
        assert_eq!(replica.owner, owner);
        assert!(!replica.friendly);
        assert_eq!(replica.center, Vec3::ZERO);
        let hp = g.bot(actor).hp;
        g.bot_mut(actor).pos = Vec3::X * 6.;
        g.tick_artifacts(0.4);
        assert_eq!(g.bot(actor).hp, hp);
        assert!(!g.bot(actor).impulse.moving());
    }
}
