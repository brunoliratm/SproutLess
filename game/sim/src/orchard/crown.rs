use super::*;
use glam::Quat;

const LIFE: f32 = 5.8;
pub(crate) const CROWN_REACH: f32 = 14.;
const HALF_ANGLE: f32 = 10.;
const SPEED: f32 = 22.;
const RADIUS: f32 = 0.045;
const COUNT: usize = 7;
const WINDUP: f32 = 0.11;
const ACID_PERIOD: f32 = 0.5;
const ACID_PULSES: u8 = 6;

#[derive(Clone, Debug)]
pub(super) struct CrownAcid {
    pub owner: u64,
    pub friendly: bool,
    pub target: Recipient,
    next: f32,
    pulses: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spine {
    pub from: Vec3,
    pub goal: Vec3,
    pub pos: Vec3,
    pub previous: Vec3,
    pub begin: f32,
    pub duration: f32,
    pub arc: f32,
    pub settled: bool,
    pub gone: bool,
}
impl Spine {
    fn recalled(&self, target: Vec3, begin: f32) -> Self {
        Self {
            from: self.pos,
            goal: target,
            begin,
            duration: (self.pos.distance(target) / 19.).clamp(0.28, 0.86),
            arc: 0.32,
            settled: false,
            ..*self
        }
    }

    fn at(&self, age: f32) -> Vec3 {
        let u = ((age - self.begin) / self.duration.max(0.001)).clamp(0., 1.);
        self.from.lerp(self.goal, u) + Vec3::Y * (4. * u * (1. - u) * self.arc)
    }
    fn valid(&self) -> bool {
        [self.from, self.goal, self.pos, self.previous]
            .into_iter()
            .all(sane_pos)
            && [self.begin, self.duration, self.arc]
                .into_iter()
                .all(sane_time)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Crown {
    pub owner: u64,
    pub friendly: bool,
    pub origin: Vec3,
    pub age: f32,
    pub life: f32,
    pub returning: bool,
    pub pins: Vec<Spine>,
    pub(super) hit_out: Vec<Recipient>,
    pub(super) hit_back: Vec<Recipient>,
}
impl Crown {
    pub(super) fn valid(&self) -> bool {
        sane_pos(self.origin)
            && sane_time(self.age)
            && sane_time(self.life)
            && self.pins.len() <= COUNT
            && self.pins.iter().all(Spine::valid)
            && self.hit_out.len() <= 128
            && self.hit_back.len() <= 128
    }
    fn ready(&self) -> bool {
        !self.returning && self.life > 0. && self.pins.iter().all(|s| s.settled)
    }
    fn recall(&mut self, target: Vec3) {
        self.returning = true;
        for s in &mut self.pins {
            *s = s.recalled(target, self.age);
        }
        self.life = self.life.max(1.0);
    }
}

impl Game {
    fn crown_segment(&self, a: Vec3, b: Vec3) -> (Vec3, bool) {
        let delta = b - a;
        let length = delta.length();
        if length < 0.0001 {
            return (a, false);
        }
        let dir = delta / length;
        let limit = wall_distance(&self.world.obstacles, a, dir, length, RADIUS);
        if limit < length - 0.0001 {
            (a + dir * (limit - 0.034).max(0.), true)
        } else {
            (b, false)
        }
    }

    fn crown_spines(&self, from: Vec3, heading: Vec3) -> Vec<Spine> {
        // Rotate the entire view ray about the vertical. Even the outer
        // spines keep the shooter's pitch, and the centre follows the reticle.
        let half = (COUNT / 2) as f32;
        (0..COUNT)
            .map(|i| {
                let angle = (i as f32 - half) / half * HALF_ANGLE.to_radians();
                let ray = Quat::from_rotation_y(angle) * heading;
                let mut distance = CROWN_REACH;
                for (pos, dir, bound) in [
                    (from.x, ray.x, self.world.half[0]),
                    (from.z, ray.z, self.world.half[1]),
                ] {
                    if dir.abs() > 0.0001 {
                        distance = distance.min(((bound - 0.10) * dir.signum() - pos) / dir);
                    }
                }
                let (goal, _) = self.crown_segment(from, from + ray * distance.max(0.));
                Spine {
                    from,
                    goal,
                    pos: from,
                    previous: from,
                    begin: WINDUP + i as f32 * 0.015,
                    duration: (goal.distance(from) / SPEED).max(0.001),
                    arc: 0.,
                    settled: false,
                    gone: false,
                }
            })
            .collect()
    }

    // Only a spine which flew the full distance drops. One that hit cover
    // stays embedded there, so recall cannot carry it through the wall.
    fn crown_landing(&self, spine: &Spine) -> Option<Vec3> {
        let p = spine.goal;
        if spine.arc != 0. || spine.from.distance(p) < CROWN_REACH - 0.001 || p.y <= 0.14 {
            return None;
        }
        let fall = wall_distance(&self.world.obstacles, p, Vec3::NEG_Y, p.y, RADIUS) - 0.095;
        (fall > 0.001).then_some(p - Vec3::Y * fall)
    }

    pub(super) fn crown_preview(&self) -> PowerPreview {
        let mut p = PowerPreview::new(self.player.pos, 0., LIFE, "coroa", false);
        if let Some(c) = self
            .orchard
            .crowns
            .iter()
            .find(|c| c.owner == 0 && c.ready())
        {
            p.seconds = 0.;
            for pin in &c.pins {
                let s = pin.recalled(self.eye(), 0.);
                p.seconds = p.seconds.max(s.duration);
                let mut path = vec![s.from];
                for i in 1..=16 {
                    let next = s.at(s.duration * i as f32 / 16.);
                    let (end, blocked) = self.crown_segment(*path.last().unwrap(), next);
                    path.push(end);
                    if blocked {
                        break;
                    }
                }
                p.paths.push(path);
            }
            return p;
        }
        for spine in self.crown_spines(self.eye(), self.forward()) {
            let mut path = vec![spine.from, spine.goal];
            path.extend(self.crown_landing(&spine));
            p.paths.push(path);
        }
        p
    }

    pub(super) fn cast_crown(&mut self, actor: Target, heading: Vec3) {
        let owner = self.actor_id(actor);
        let friendly = self.target_friendly(actor);
        let origin = self.target_pos(actor);
        let pins = self.crown_spines(self.target_eye(actor).unwrap_or(origin), heading);
        self.orchard.crowns.retain(|c| c.owner != owner);
        if self.orchard.crowns.len() < MAX_GROUPS {
            self.orchard.crowns.push(Crown {
                owner,
                friendly,
                origin,
                age: 0.,
                life: LIFE,
                returning: false,
                pins,
                hit_out: vec![],
                hit_back: vec![],
            });
        }
    }

    pub(super) fn crown_ready(&self, owner: u64) -> bool {
        self.orchard
            .crowns
            .iter()
            .any(|c| c.owner == owner && c.ready())
    }

    pub(super) fn recall_crown(&mut self, actor: Target) {
        let owner = self.actor_id(actor);
        let pos = self.target_eye(actor).unwrap_or(self.target_pos(actor));
        if let Some(c) = self
            .orchard
            .crowns
            .iter_mut()
            .find(|c| c.owner == owner && c.ready())
        {
            c.recall(pos);
            self.orchard_commit_pose(actor);
            self.world_sound(pos, "whizz", 0.74);
            self.burst(pos, 5, "#e8cc55");
        }
    }

    /// A flank order is real movement through the existing path solver,
    /// not a scripted teleport before the return.
    pub(super) fn crown_flank(&mut self, actor: Target, heading: Vec3) {
        let z = self.bot(actor);
        let side = heading.cross(Vec3::Y);
        for sign in [1., -1.] {
            let destination = self
                .world
                .ground_position(z.pos + side * (sign * 2.5), z.d.radius);
            if self
                .world
                .walk_segment(z.pos, destination, z.d.radius, z.d.height)
                && !self.hazard_at(destination, z.d.radius, z.ally)
            {
                let until = self.time + 1.45;
                let z = self.bot_mut(actor);
                z.tactic = Tactic::Flank;
                z.plan = Some(destination);
                z.via = Some(destination);
                z.repath = 0.95;
                z.tactic_until = until;
                return;
            }
        }
    }

    fn crown_hit_segment(
        &mut self,
        owner: u64,
        friendly: bool,
        a: Vec3,
        b: Vec3,
        hit: &mut Vec<Recipient>,
        back: bool,
    ) {
        let delta = b - a;
        let length = delta.length();
        if length < 0.002 {
            return;
        }
        let direction = delta / length;
        for victim in self.team_targets(!friendly) {
            if !self.target_alive(victim) || self.protected(victim) {
                continue;
            }
            let key = self.orchard_key(victim);
            if hit.contains(&key) || hit.len() >= 128 {
                continue;
            }
            let radius = if victim == Target::Player {
                PLAYER_RADIUS
            } else {
                self.bot(victim).d.radius
            };
            let height = self.target_hit_height(victim);
            let pos = self.target_pos(victim);
            let at = body_distance(a, direction, pos, radius + 0.10, height + 0.08, length);
            if !at.is_finite() || at > length {
                continue;
            }
            let contact = a + direction * at;
            hit.push(key);
            let amount = if self.teams {
                if back {
                    44.
                } else {
                    35.
                }
            } else if back {
                64.
            } else {
                53.
            };
            let before = self.target_health(victim).0;
            self.skill_damage(owner, friendly, victim, amount, contact);
            let hp = self.target_health(victim).0;
            if hp > 0. && hp < before {
                self.apply_crown_acid(owner, friendly, victim);
            }
            self.burst(contact, 5, "#f3d76a");
        }
    }

    fn apply_crown_acid(&mut self, owner: u64, friendly: bool, victim: Target) {
        let target = self.orchard_key(victim);
        // Refresh the duration and credit without postponing a pending pulse.
        if let Some(acid) = self.orchard.acid.iter_mut().find(|a| a.target == target) {
            acid.owner = owner;
            acid.friendly = friendly;
            acid.pulses = ACID_PULSES;
        } else {
            self.orchard.acid.push(CrownAcid {
                owner,
                friendly,
                target,
                next: ACID_PERIOD,
                pulses: ACID_PULSES,
            });
        }
        let until = self.time + ACID_PERIOD * f32::from(ACID_PULSES);
        if victim == Target::Player {
            self.player.conditions.crown_acid_until = until;
        } else {
            self.bot_mut(victim).conditions.crown_acid_until = until;
        }
    }

    fn tick_crown_acid(&mut self, dt: f32) {
        let mut acid = std::mem::take(&mut self.orchard.acid);
        acid.retain_mut(|a| {
            let Some(victim) = self.orchard_target(a.target, !a.friendly) else {
                return false;
            };
            // Respawn clears conditions even when the combat ID is reused.
            let conditions = if victim == Target::Player {
                &self.player.conditions
            } else {
                &self.bot(victim).conditions
            };
            if conditions.crown_acid_until == 0. {
                return false;
            }
            a.next -= dt;
            while a.next <= 0.00001 {
                a.next += ACID_PERIOD;
                a.pulses -= 1;
                self.skill_damage(a.owner, a.friendly, victim, 4., self.target_body(victim));
                if a.pulses == 0 || !self.target_alive(victim) {
                    return false;
                }
            }
            true
        });
        self.orchard.acid = acid;
    }

    pub(super) fn tick_crowns(&mut self, dt: f32) {
        self.tick_crown_acid(dt);
        let crowns = std::mem::take(&mut self.orchard.crowns);
        for mut c in crowns {
            c.age += dt;
            c.life = (c.life - dt).max(0.);
            if c.life <= 0. {
                continue;
            }
            if let Some(actor) = self.orchard_actor(c.owner, c.friendly) {
                if c.returning {
                    // Keep the original flight time and trace each new segment
                    // against cover even when the owner strafes during recall.
                    if let Some(eye) = self.partner_eye(actor).or_else(|| self.target_eye(actor)) {
                        for s in &mut c.pins {
                            if !s.gone {
                                s.goal = eye;
                            }
                        }
                    }
                } else if actor != Target::Player && !self.is_partner(actor) && c.ready() {
                    let moved = dist(c.origin, self.target_pos(actor));
                    if c.age > 1.25 && moved > 1.1 || c.age > 2.9 {
                        c.recall(Self::observer_eye(self.bot(actor)));
                        self.orchard_commit_pose(actor);
                    }
                }
            }
            for s in &mut c.pins {
                s.previous = s.pos;
                if s.gone || s.settled || c.age < s.begin {
                    continue;
                }
                let wanted = s.at(c.age);
                let a = s.pos;
                let (b, stopped) = self.crown_segment(a, wanted);
                self.crown_hit_segment(
                    c.owner,
                    c.friendly,
                    a,
                    b,
                    if c.returning {
                        &mut c.hit_back
                    } else {
                        &mut c.hit_out
                    },
                    c.returning,
                );
                s.pos = b;
                if !stopped && !c.returning && c.age >= s.begin + s.duration {
                    if let Some(landing) = self.crown_landing(s) {
                        let fall = (s.pos.y - landing.y).max(0.);
                        s.from = s.pos;
                        s.goal = landing;
                        s.begin = c.age;
                        s.duration = (fall.sqrt() * 0.115).min(0.45);
                        s.arc = fall * 0.25;
                        continue;
                    }
                }
                if stopped || c.age >= s.begin + s.duration {
                    s.settled = true;
                    if c.returning {
                        s.gone = true;
                    }
                    self.burst(b, 3, "#dfb54d");
                }
            }
            if !c.pins.iter().all(|s| s.gone) {
                self.orchard.crowns.push(c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchard::tests::{arena, hostile};

    #[test]
    fn fan_follows_pitch_and_preview_at_the_full_fourteen_metres() {
        for pitch in [-0.62, 0., 0.38, 1.25] {
            let mut g = arena("abacaxi");
            g.player.yaw = 0.73;
            g.player.pitch = pitch;
            let p = g.orchard_preview();
            g.orchard_cast(&p);
            let pins = &g.orchard.crowns[0].pins;
            assert_eq!(pins.len(), 7);
            assert_eq!(p.paths.len(), pins.len());
            let centre = &pins[3];
            let ray = (centre.goal - centre.from).normalize();
            assert!(ray.distance(g.forward()) < 0.0001);
            if pitch < 0. {
                assert!(centre.goal.y < 0.10);
            } else {
                assert!((centre.goal.distance(g.eye()) - 14.).abs() < 0.001);
            }
            for (s, path) in pins.iter().zip(&p.paths) {
                assert_eq!(&path[..2], &[s.from, s.goal]);
                let d = (s.goal - s.from).normalize();
                assert!((d.y - ray.y).abs() < 0.0001);
                assert!(d.angle_between(ray) <= 10.01_f32.to_radians());
            }
            for _ in 0..95 {
                g.tick_orchard(1. / 60.);
            }
            for (s, path) in g.orchard.crowns[0].pins.iter().zip(&p.paths) {
                assert!(s.settled && s.pos.distance(*path.last().unwrap()) < 0.001);
            }
        }
    }

    #[test]
    fn level_fan_hits_a_distant_enemy_but_spares_the_flank() {
        let mut g = arena("abacaxi");
        let foe = hostile(&mut g, "bruto", Vec3::NEG_Z * 11.5);
        let flank = hostile(&mut g, "bruto", Vec3::new(4., 0., -11.5));
        let hp = g.bot(foe).hp;
        let side_hp = g.bot(flank).hp;
        g.orchard_cast(&g.orchard_preview());
        for _ in 0..80 {
            g.tick_orchard(1. / 60.);
        }
        assert!(g.bot(foe).hp < hp);
        assert_eq!(g.bot(flank).hp, side_hp);
        assert_eq!(g.orchard.crowns[0].hit_out.len(), 1);
    }

    #[test]
    fn only_a_raised_aim_can_hit_an_elevated_enemy() {
        for raised in [false, true] {
            let mut g = arena("abacaxi");
            let foe = hostile(&mut g, "bruto", Vec3::NEG_Z * 9.);
            g.bot_mut(foe).pos.y = 3.;
            let hp = g.bot(foe).hp;
            g.player.pitch = if raised { 0.29 } else { 0. };
            g.orchard_cast(&g.orchard_preview());
            for _ in 0..80 {
                g.tick_orchard(1. / 60.);
            }
            assert_eq!(g.bot(foe).hp < hp, raised);
        }
    }

    #[test]
    fn crown_acid_follows_one_victim_for_six_half_second_pulses() {
        let mut g = arena("abacaxi");
        let foe = hostile(&mut g, "bruto", Vec3::NEG_Z * 3.);
        let hp = g.bot(foe).hp;
        g.orchard_cast(&g.orchard_preview());
        g.tick_orchard(0.45);
        assert_eq!(g.bot(foe).hp, hp - 53.);
        assert_eq!(g.bot(foe).conditions.acid_until, 0.);
        g.bot_mut(foe).pos = Vec3::X * 9.;
        g.tick_orchard(0.49);
        assert_eq!(g.bot(foe).hp, hp - 53.);
        g.apply_crown_acid(0, true, foe);
        g.tick_orchard(0.01);
        assert_eq!(g.bot(foe).hp, hp - 57.);
        g.tick_orchard(3.);
        assert_eq!(g.bot(foe).hp, hp - 53. - 24.);
        assert!(g.orchard.acid.is_empty());
        assert_eq!(g.stats.damage, 77.);
    }

    #[test]
    fn crown_acid_respects_protection_shield_and_respawn() {
        let mut g = arena("abacaxi");
        let foe = hostile(&mut g, "bruto", Vec3::NEG_Z * 3.);
        let hp = g.bot(foe).hp;
        g.bot_mut(foe).spawn_protection = 1.;
        g.orchard_cast(&g.orchard_preview());
        g.tick_orchard(0.45);
        assert_eq!(g.bot(foe).hp, hp);
        assert!(g.orchard.acid.is_empty());
        g.bot_mut(foe).spawn_protection = 0.;
        g.bot_mut(foe).shield = 53.;
        g.orchard_cast(&g.orchard_preview());
        g.tick_orchard(0.45);
        assert_eq!(g.bot(foe).shield, 0.);
        assert!(g.orchard.acid.is_empty());
        g.orchard_cast(&g.orchard_preview());
        g.tick_orchard(0.45);
        g.bot_mut(foe).shield = 4.;
        g.tick_orchard(0.5);
        assert_eq!(g.bot(foe).shield, 0.);
        g.bot_mut(foe).spawn_protection = 1.;
        g.tick_orchard(0.5);
        g.bot_mut(foe).spawn_protection = 0.;
        g.bot_mut(foe).conditions = Conditions::default();
        g.tick_orchard(2.);
        assert!(g.orchard.acid.is_empty());
        assert_eq!(g.bot(foe).hp, hp - 53.);
    }

    #[test]
    fn each_fan_phase_hits_once_and_recall_targets_current_position() {
        let mut g = arena("abacaxi");
        let foe = hostile(&mut g, "bruto", Vec3::NEG_Z * 3.4);
        let hp = g.bot(foe).hp;
        let p = g.orchard_preview();
        g.orchard_cast(&p);
        for _ in 0..60 {
            g.tick_orchard(1. / 60.);
        }
        let after = g.bot(foe).hp;
        assert_eq!(after, hp - 53. - 4.);
        assert_eq!(g.orchard.crowns[0].hit_out.len(), 1);
        g.player.pos = Vec3::X * 0.9;
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = 0.6;
        assert_eq!(g.orchard_repeat(), Some("Chamar espinhos"));
        let back = g.power_preview();
        assert_eq!(back.paths.len(), COUNT);
        for (path, s) in back.paths.iter().zip(&g.orchard.crowns[0].pins) {
            assert_eq!(path[0], s.pos);
            assert!(path.last().unwrap().distance(g.eye()) < 0.001);
        }
        g.repeat_orchard();
        assert!(g.orchard.crowns[0]
            .pins
            .iter()
            .all(|s| s.goal.distance(g.eye()) < 0.001));
        for _ in 0..70 {
            g.tick_orchard(1. / 60.);
        }
        assert!(g.orchard.crowns.is_empty());
        assert_eq!(g.orchard.acid.len(), 1);
        g.tick_orchard(3.);
        assert_eq!(g.bot(foe).hp, after - 4. - 64. - 24.);
    }

    #[test]
    fn recall_follows_a_strafing_owner_but_cannot_cut_through_new_cover() {
        let mut g = arena("abacaxi");
        g.orchard_cast(&g.orchard_preview());
        for _ in 0..85 {
            g.tick_orchard(1. / 60.);
        }
        g.repeat_orchard();
        let launch = g.orchard.crowns[0].pins[3].from;
        for i in 1..=20 {
            g.player.pos.x = i as f32 * 0.09;
            g.tick_orchard(1. / 60.);
            let s = &g.orchard.crowns[0].pins[3];
            assert_eq!(s.from, launch);
            assert!(s.goal.distance(g.eye()) < 0.001);
            assert!(s.pos.x > s.previous.x);
        }
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -3.,
            w: 20.,
            d: 0.2,
            h: 5.,
            base: 0.,
            shape: 0,
        });
        let foe = hostile(&mut g, "bruto", Vec3::new(2.5, 0., -1.5));
        let hp = g.bot(foe).hp;
        for _ in 0..40 {
            g.player.pos.x += 0.04;
            g.tick_orchard(1. / 60.);
        }
        assert_eq!(hp, g.bot(foe).hp);
        assert!(g.orchard.crowns.is_empty());
    }

    #[test]
    fn bot_aims_at_the_lowered_body_instead_of_the_usual_torso() {
        let mut g = arena("abacaxi");
        let actor = crate::orchard::tests::ally(&mut g, "abacaxi", Vec3::ZERO);
        let z = g.bot_mut(actor);
        z.sync_ground_contact(true);
        z.angle = 0.;
        z.ability = 0.;
        let low = hostile(&mut g, "bruto", Vec3::Z * 6.);
        let enemy = g.bot_mut(low);
        enemy.kind = "dioneia".into();
        enemy.stance.left = 1.;
        enemy.stance.blend = 1.;
        let hp = enemy.hp;
        assert!(g.orchard_bot(actor));
        for _ in 0..50 {
            g.tick_orchard(1. / 60.);
        }
        assert!(g.bot(low).hp < hp);
        assert_eq!(g.orchard.acid[0].owner, g.actor_id(actor));
        let after = g.bot(low).hp;
        g.tick_orchard(0.5);
        // Diná takes only 30% damage while crouching, including each pulse.
        assert!((after - g.bot(low).hp - 1.2).abs() < 0.001);
        assert_eq!(g.stats.damage, 0.);
    }

    #[test]
    fn spine_contacts_stop_on_walls_before_enemy() {
        let mut g = arena("abacaxi");
        let foe = hostile(&mut g, "bruto", Vec3::NEG_Z * 3.);
        let hp = g.bot(foe).hp;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -1.6,
            w: 10.,
            d: 0.2,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        let p = g.orchard_preview();
        g.orchard_cast(&p);
        for _ in 0..60 {
            g.tick_orchard(1. / 60.);
        }
        assert_eq!(g.bot(foe).hp, hp);
        assert!(g.orchard.acid.is_empty());
        for (s, path) in g.orchard.crowns[0].pins.iter().zip(&p.paths) {
            assert!(s.pos.z > -1.63 && s.settled);
            assert!(s.pos.distance(*path.last().unwrap()) < 0.001);
        }
    }
}
