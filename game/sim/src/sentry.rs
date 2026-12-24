use crate::space::{direction, dist};
use crate::{DefenseKind, Event, Game, Target, Vec3};
use glam::Quat;
use serde::{Deserialize, Serialize};

pub const SENTRY_RANGE: f32 = 19.;
const SHOT_INTERVAL: f32 = 0.255;
const OPEN_TIME: f32 = 0.5;
const CLOSE_TIME: f32 = 0.3;
const YAW_SPEED: f32 = 5.2;
const YAW_ACCEL: f32 = 18.;
const PITCH_SPEED: f32 = 3.6;
const PITCH_ACCEL: f32 = 16.;
const AIM_YAW: f32 = 0.10;
const AIM_PITCH: f32 = 0.075;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Turret {
    pub id: u64,
    pub pos: Vec3,
    #[serde(with = "crate::snapshot::defense_time")]
    pub time: f32,
    pub cd: f32,
    pub angle: f32,
    pub pitch: f32,
    pub age: f32,
    pub turn_rate: f32,
    pub shot_age: f32,
    pub fired_side: f32,
    pub target: Option<u64>,
    pub(crate) pitch_rate: f32,
    pub(crate) scan_center: f32,
    pub(crate) scan_time: f32,
}

impl Default for Turret {
    fn default() -> Self {
        Self {
            id: 0,
            pos: Vec3::ZERO,
            time: 0.,
            cd: 0.,
            angle: 0.,
            pitch: 0.,
            age: 0.,
            turn_rate: 0.,
            shot_age: 10.,
            fired_side: 1.,
            target: None,
            pitch_rate: 0.,
            scan_center: 0.,
            scan_time: 0.,
        }
    }
}

fn wrap(angle: f32) -> f32 {
    angle.sin().atan2(angle.cos())
}

fn steer(error: f32, rate: &mut f32, speed: f32, accel: f32, dt: f32) -> f32 {
    // Brake early enough to arrive at the new heading. Near the goal, the
    // proportional limit avoids repeatedly accelerating past a fixed point.
    let desired = error.signum()
        * speed
            .min((2. * accel * error.abs()).sqrt())
            .min(error.abs() * 8.);
    *rate += (desired - *rate).clamp(-accel * dt, accel * dt);
    *rate * dt
}

impl Turret {
    pub fn plant(id: u64, pos: Vec3, life: f32, player_yaw: f32) -> Self {
        let forward = direction(player_yaw, 0.);
        let angle = forward.x.atan2(forward.z);
        Self {
            id,
            pos,
            time: life,
            angle,
            scan_center: angle,
            ..Default::default()
        }
    }

    pub fn pivot(&self) -> Vec3 {
        self.pos + Vec3::Y * 1.08
    }

    pub fn muzzle(&self, side: f32) -> Vec3 {
        self.muzzle_at(side, self.angle, self.pitch)
    }

    fn muzzle_at(&self, side: f32, yaw: f32, pitch: f32) -> Vec3 {
        let rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch);
        self.pivot() + rotation * Vec3::new(0.36 * side, -0.085, 0.43)
    }

    fn aim_at(&self, point: Vec3) -> (f32, f32) {
        let delta = point - self.pivot();
        let horizontal = delta.x.hypot(delta.z);
        let yaw = if horizontal > 0.015 {
            delta.x.atan2(delta.z)
        } else {
            self.angle
        };
        (yaw, delta.y.atan2(horizontal))
    }

    fn clear_muzzle(&self, game: &Game, muzzle: Vec3, point: Vec3) -> bool {
        game.clear_from_defense(self.id, self.pivot(), muzzle, 0.01)
            && game.clear_from_defense(self.id, muzzle, point, 0.01)
    }

    fn turn_to(&mut self, yaw: f32, pitch: f32, dt: f32) {
        self.angle = wrap(
            self.angle
                + steer(
                    wrap(yaw - self.angle),
                    &mut self.turn_rate,
                    YAW_SPEED,
                    YAW_ACCEL,
                    dt,
                ),
        );
        self.pitch += steer(
            pitch - self.pitch,
            &mut self.pitch_rate,
            PITCH_SPEED,
            PITCH_ACCEL,
            dt,
        );
    }
}

impl Game {
    pub fn turret(&self) -> Option<&Turret> {
        self.support_device()?.turret.as_ref()
    }
    fn sentry_target(&self, turret: &Turret, friendly: bool) -> Option<Target> {
        let mut best = None;
        let mut nearest = SENTRY_RANGE;
        let mut retained = None;
        for i in self.team_targets(!friendly) {
            if !self.exposed_target(i) {
                continue;
            }
            let gap = dist(turret.pos, self.target_pos(i));
            let point = self.target_body(i);
            if gap >= SENTRY_RANGE
                || !self.clear_from_defense(turret.id, turret.pivot(), point, 0.01)
            {
                continue;
            }
            // Do not get stuck pursuing a target when a nearby wall would
            // obstruct both launchers even after turning to face it.
            let (yaw, pitch) = turret.aim_at(point);
            if ![-1., 1.]
                .into_iter()
                .any(|side| turret.clear_muzzle(self, turret.muzzle_at(side, yaw, pitch), point))
            {
                continue;
            }
            if Some(self.actor_id(i)) == turret.target {
                retained = Some((i, gap));
            }
            if gap < nearest {
                best = Some(i);
                nearest = gap;
            }
        }
        // Keep a lock if two threats are almost equally close. A significantly
        // closer enemy can still interrupt tracking immediately.
        if let Some((i, gap)) = retained {
            if gap <= nearest + (nearest * 0.18 + 0.12).min(1.25) {
                return Some(i);
            }
        }
        best
    }

    pub(crate) fn update_sentry(&mut self, dt: f32) {
        for index in 0..self.defenses.len() {
            let d = &mut self.defenses[index];
            if d.hp <= 0. || d.time <= 0. {
                continue;
            }
            let Some(mut t) = d.turret.take() else {
                continue;
            };
            t.age = d.age;
            t.time = d.time;
            let (friendly, owner, scrap) = (d.friendly, d.owner, d.kind == DefenseKind::Scrap);
            let potted = d.potted;
            let hero = d.bloom_hero();
            self.track_sentry(&mut t, friendly, owner, scrap, potted, hero, dt);
            self.defenses[index].turret = Some(t);
        }
    }
    fn track_sentry(
        &mut self,
        t: &mut Turret,
        friendly: bool,
        owner: u64,
        scrap: bool,
        potted: bool,
        hero: Option<&'static str>,
        dt: f32,
    ) {
        t.shot_age += dt;
        // Retain at most a tick of cooldown overshoot to keep the average
        // cadence stable without accumulating shots while waiting for a lock.
        t.cd = if t.cd > 0. { t.cd - dt } else { 0. };
        let target = if t.time > CLOSE_TIME && self.over.is_none() {
            self.sentry_target(t, friendly)
        } else {
            None
        };
        t.target = target.map(|i| self.actor_id(i));
        if let Some(i) = target {
            let point = self.target_body(i);
            let (yaw, pitch) = t.aim_at(point);
            t.turn_to(yaw, pitch, dt);
            t.scan_center = t.angle;
            t.scan_time = 0.;
            if t.age >= OPEN_TIME
                && t.cd <= 0.
                && wrap(yaw - t.angle).abs() < AIM_YAW
                && (pitch - t.pitch).abs() < AIM_PITCH
            {
                // Recheck the actual pose, since a launcher may still be
                // behind cover while tracking a visible target.
                let shot = [-t.fired_side, t.fired_side]
                    .into_iter()
                    .map(|side| (side, t.muzzle(side)))
                    .find(|(_, from)| t.clear_muzzle(self, *from, point));
                if let Some((side, from)) = shot {
                    t.cd += if potted { 0.68 } else { SHOT_INTERVAL };
                    t.shot_age = 0.;
                    t.fired_side = side;
                    self.device_damage(
                        owner,
                        friendly,
                        i,
                        if potted {
                            12.
                        } else if self.teams {
                            13.
                        } else {
                            24.
                        },
                        from,
                    );
                    self.noise(t.pos, 16., friendly);
                    self.noises.back_mut().unwrap().defense = Some(t.id);
                    let (style, color, shot) = if scrap {
                        ("spark", "#ffaa47", "scrap_shot")
                    } else {
                        ("seed", "#baff4a", "sentry")
                    };
                    // Potted plants also start inside their own collider.
                    // A miniature can additionally use the model's animated emitter.
                    self.emit(
                        "beam",
                        Event {
                            name: hero.unwrap_or_default().into(),
                            id: t.id,
                            value: side,
                            ..Event::ray(from, point, style, color, None)
                        },
                    );
                    self.emit(
                        "sound",
                        Event {
                            name: shot.into(),
                            source: "world".into(),
                            style: "turret".into(),
                            id: t.id,
                            pos: from,
                            volume: 0.46,
                            ..Default::default()
                        },
                    );
                }
            }
        } else if t.time > CLOSE_TIME {
            t.scan_time += dt;
            let yaw = t.scan_center + (t.scan_time * 1.35).sin() * 0.84;
            let pitch = (t.scan_time * 0.9).sin() * 0.055;
            t.turn_to(yaw, pitch, dt);
        } else {
            t.turn_to(t.angle, 0., dt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, Defense, Map, Obstacle};
    use std::f32::consts::PI;

    const DT: f32 = 1. / 60.;

    fn arena(boxes: Vec<Obstacle>, yaw: f32) -> Game {
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                ..Default::default()
            },
            23,
        );
        let mut world: Map = g.world.clone();
        world.obstacles = boxes;
        g.world = world;
        g.enemies.clear();
        g.events.clear();
        g.deploy(Defense::new(DefenseKind::Bloom, Vec3::ZERO, yaw, true, 0));
        g.events.clear();
        g
    }

    fn enemy(g: &mut Game, pos: Vec3) -> usize {
        let i = g.add_enemy("marujo", pos);
        g.enemies[i].pos = pos;
        g.enemies[i].hp = 1000.;
        i
    }

    fn advance(g: &mut Game, ticks: u32) {
        for _ in 0..ticks {
            g.time += DT;
            g.update_defenses(DT);
            g.update_sentry(DT);
        }
    }

    fn beams(g: &Game) -> impl Iterator<Item = &Event> {
        g.events.iter().filter(|e| e.kind == "beam")
    }

    fn wall(x: f32, z: f32, w: f32, d: f32) -> Obstacle {
        Obstacle {
            shape: 0,
            x,
            z,
            w,
            d,
            base: 0.,
            h: 3.,
        }
    }

    #[test]
    fn planting_matches_player_heading_and_search_is_gradual() {
        let mut g = arena(vec![], 0.7);
        let t = g.turret().unwrap();
        let start = t.angle;
        assert!((Vec3::new(start.sin(), 0., start.cos()) - direction(0.7, 0.)).length() < 1e-6);
        assert!(t.shot_age > 1.);
        let mut last = start;
        for _ in 0..60 {
            advance(&mut g, 1);
            let t = g.turret().unwrap();
            assert!(wrap(t.angle - last).abs() <= YAW_SPEED * DT + 1e-5);
            last = t.angle;
        }
        assert!(wrap(last - start).abs() > 0.5);
        assert_eq!(beams(&g).count(), 0);
    }

    #[test]
    fn deployment_cadence_damage_and_spatial_shots_match_alternating_muzzles() {
        let mut g = arena(vec![], PI);
        let i = enemy(&mut g, Vec3::Z * 7.);
        advance(&mut g, 29);
        assert_eq!(beams(&g).count(), 0);
        let mut shot_times = Vec::new();
        let mut last_side = g.turret().unwrap().fired_side;
        for _ in 0..90 {
            g.events.clear();
            advance(&mut g, 1);
            if let Some(beam) = beams(&g).next() {
                let t = g.turret().unwrap();
                assert!(t.age >= OPEN_TIME);
                assert_eq!(t.shot_age, 0.);
                assert_eq!(t.fired_side, -last_side);
                last_side = t.fired_side;
                assert_eq!(beam.name, "abacaxi");
                assert_eq!(beam.id, t.id);
                assert_eq!(beam.value, last_side);
                assert!(beam.actor.is_none());
                assert_eq!(beam.a, t.muzzle(last_side));
                assert_eq!(beam.b, g.enemies[i].center());
                let sound = g.events.iter().find(|e| e.name == "sentry").unwrap();
                assert_eq!(sound.pos, beam.a);
                assert_eq!(sound.id, t.id);
                assert_eq!(sound.source, "world");
                assert_eq!(sound.style, "turret");
                shot_times.push(t.age);
            }
        }
        assert!(shot_times.len() >= 6);
        for pair in shot_times.windows(2) {
            assert!((pair[1] - pair[0] - SHOT_INTERVAL).abs() <= DT + 0.0001);
        }
        assert_eq!(g.enemies[i].hp, 1000. - shot_times.len() as f32 * 24.);
    }

    #[test]
    fn reversing_target_requires_a_bounded_turn_before_firing() {
        let mut g = arena(vec![], PI);
        let front = enemy(&mut g, Vec3::Z * 6.);
        advance(&mut g, 50);
        assert!(beams(&g).count() > 0);
        g.enemies[front].hp = 0.;
        let rear = enemy(&mut g, -Vec3::Z * 4.);
        g.events.clear();
        let mut previous = g.turret().unwrap().angle;
        let mut rate = g.turret().unwrap().turn_rate;
        for _ in 0..27 {
            advance(&mut g, 1);
            let t = g.turret().unwrap();
            assert!(wrap(t.angle - previous).abs() <= YAW_SPEED * DT + 1e-5);
            assert!((t.turn_rate - rate).abs() <= YAW_ACCEL * DT + 1e-5);
            previous = t.angle;
            rate = t.turn_rate;
        }
        assert_eq!(beams(&g).count(), 0);
        assert_eq!(g.turret().unwrap().target, Some(g.enemies[rear].id));
        advance(&mut g, 85);
        assert!(beams(&g).count() > 0);
        assert!(g.enemies[rear].hp < 1000.);
        assert!(wrap(g.turret().unwrap().angle - PI).abs() < AIM_YAW);
    }

    #[test]
    fn tracking_takes_short_path_across_pi_and_follows_elevation() {
        let mut g = arena(vec![], 0.08);
        let yaw = -PI + 0.18;
        let i = enemy(&mut g, Vec3::new(yaw.sin() * 5., 3., yaw.cos() * 5.));
        let start = g.turret().unwrap().angle;
        advance(&mut g, 12);
        let t = g.turret().unwrap();
        assert!(wrap(t.angle - start) > 0.);
        assert!(t.angle < 0.);
        assert!(t.pitch > 0.);
        advance(&mut g, 30);
        assert!(beams(&g).count() > 0);
        assert!(g.turret().unwrap().pitch > 0.3);
        let previous = g.turret().unwrap().pitch;
        g.enemies[i].pos.y = 0.;
        advance(&mut g, 1);
        assert!((g.turret().unwrap().pitch - previous).abs() <= PITCH_SPEED * DT + 1e-5);
        advance(&mut g, 45);
        assert!(g.turret().unwrap().pitch.abs() < 0.12);
    }

    #[test]
    fn pivot_cover_blocks_shots_even_when_the_barrels_extend_past_it() {
        let mut g = arena(vec![wall(0., 0.32, 2., 0.08)], PI);
        let i = enemy(&mut g, Vec3::Z * 5.);
        advance(&mut g, 100);
        assert_eq!(g.enemies[i].hp, 1000.);
        assert_eq!(beams(&g).count(), 0);
        assert_eq!(g.turret().unwrap().target, None);
    }

    #[test]
    fn launcher_obstacles_force_the_other_side() {
        for z in [0.40, 0.67] {
            let mut g = arena(vec![wall(-0.35, z, 0.19, 0.18)], PI);
            let i = enemy(&mut g, Vec3::Z * 7.);
            advance(&mut g, 100);
            assert!(g.enemies[i].hp < 1000.);
            assert!(beams(&g).count() >= 3);
            assert_eq!(g.turret().unwrap().fired_side, 1.);
            assert!(beams(&g).all(|b| b.a.x > 0.));
        }
    }

    #[test]
    fn invalid_and_hidden_enemies_do_not_take_the_lock() {
        let mut g = arena(vec![], PI);
        let dead = enemy(&mut g, Vec3::Z * 1.);
        g.enemies[dead].hp = 0.;
        let hidden = enemy(&mut g, Vec3::Z * 2.);
        g.enemies[hidden].kind = "pitaya".into();
        g.enemies[hidden].bonus_time = 7.;
        let burrowed = enemy(&mut g, Vec3::Z * 3.);
        g.enemies[burrowed].burrow = 4.;
        let protected = enemy(&mut g, Vec3::Z * 4.);
        g.enemies[protected].spawn_protection = 4.;
        let below = enemy(&mut g, Vec3::new(0., -0.5, 4.5));
        let visible = enemy(&mut g, Vec3::Z * 6.);
        advance(&mut g, 80);
        assert_eq!(g.turret().unwrap().target, Some(g.enemies[visible].id));
        assert!(g.enemies[visible].hp < 1000.);
        for i in [hidden, burrowed, protected, below] {
            assert_eq!(g.enemies[i].hp, 1000.);
        }
        g.enemies[visible].hp = 0.;
        g.events.clear();
        advance(&mut g, 60);
        assert_eq!(g.turret().unwrap().target, None);
        assert_eq!(beams(&g).count(), 0);
    }

    #[test]
    fn nearly_equal_threats_preserve_lock_but_close_threats_interrupt() {
        let mut g = arena(vec![], PI);
        let a = enemy(&mut g, Vec3::Z * 6.);
        let b = enemy(&mut g, Vec3::X * 6.1);
        advance(&mut g, 40);
        assert_eq!(g.turret().unwrap().target, Some(g.enemies[a].id));
        for n in 0..10 {
            g.enemies[b].pos.x = if n % 2 == 0 { 5.9 } else { 6.1 };
            advance(&mut g, 1);
            assert_eq!(g.turret().unwrap().target, Some(g.enemies[a].id));
        }
        g.enemies[b].pos.x = 1.1;
        g.events.clear();
        advance(&mut g, 1);
        assert_eq!(g.turret().unwrap().target, Some(g.enemies[b].id));
        advance(&mut g, 85);
        assert!(g.enemies[b].hp < 1000.);
    }

    #[test]
    fn closing_and_expiration_do_not_fire() {
        let mut g = arena(vec![], PI);
        let i = enemy(&mut g, Vec3::Z * 7.);
        advance(&mut g, 50);
        g.events.clear();
        g.defenses[0].time = CLOSE_TIME + DT * 0.5;
        g.defenses[0].turret.as_mut().unwrap().cd = 0.;
        let hp = g.enemies[i].hp;
        advance(&mut g, 30);
        assert!(g.turret().is_none());
        assert_eq!(g.enemies[i].hp, hp);
        assert_eq!(beams(&g).count(), 0);
    }
}
