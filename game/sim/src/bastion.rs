//! Grounded poses. The owner, LAN proxy, hit tests and renderer read the same
//! transition. Changing facing never rotates the planted base.
use crate::{space, Game, Input, Target, Vec3};
use serde::{Deserialize, Serialize};

pub const SENTRY_SECONDS: f32 = 7.;
pub const RETRACT_SECONDS: f32 = 1.6;
pub const RETRACT_COOLDOWN: f32 = 7.;
pub(crate) const KERNEL_INTERVAL: f32 = 0.078;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Stance {
    pub left: f32,
    pub recovery: f32,
    pub blend: f32,
    pub base_yaw: f32,
    // Only sentry players recovering from a wall need to send this value.
    #[serde(default, skip_serializing_if = "no_inset")]
    inset: f32,
}

fn no_inset(inset: &f32) -> bool {
    *inset == 0.
}

impl Stance {
    pub fn active(self) -> bool {
        self.left > 0.
    }

    pub(crate) fn valid(self, kind: &str) -> bool {
        let duration = match kind {
            "milho" => SENTRY_SECONDS,
            "dioneia" => RETRACT_SECONDS,
            _ => 0.,
        };
        (0. ..=duration).contains(&self.left)
            && (0. ..=RETRACT_COOLDOWN).contains(&self.recovery)
            && (kind == "dioneia" || self.recovery == 0.)
            && (0. ..=1.).contains(&self.blend)
            && (duration > 0. || self.blend == 0.)
            && (self.inset == 0. || kind == "milho" && (0. ..=1.).contains(&self.inset))
            && self.base_yaw.is_finite()
    }

    fn open(&mut self, seconds: f32, yaw: f32) {
        self.left = seconds;
        self.base_yaw = yaw;
    }

    fn tick(&mut self, dt: f32, retract: bool, cancel: bool) {
        self.recovery = (self.recovery - dt).max(0.);
        let active = self.active();
        self.left = if cancel { 0. } else { (self.left - dt).max(0.) };
        if active && !self.active() && retract {
            self.recovery = RETRACT_COOLDOWN;
        }
        self.blend = if self.active() {
            (self.blend + dt / if retract { 0.18 } else { 0.32 }).min(1.)
        } else {
            (self.blend - dt / 0.21).max(0.)
        };
    }

    pub fn amount(self) -> f32 {
        self.blend * self.blend * (3. - 2. * self.blend)
    }

    pub fn height(self, kind: &str, upright: f32) -> f32 {
        let low = match kind {
            "milho" => 1.04,
            "dioneia" => 0.7,
            _ => return upright,
        };
        upright + (low - upright) * self.amount()
    }

    pub(crate) fn received(self, kind: &str) -> f32 {
        match kind {
            "milho" if self.active() => 1.15,
            "dioneia" if self.active() => 0.3,
            _ => 1.,
        }
    }
}

impl Game {
    pub fn sentry_view(&self) -> bool {
        self.hero.id == "milho"
            && (self.player.stance.active() || self.player.stance.blend > 0.)
    }

    /// Tilt the barrel independently. Keep the lens above low cover and
    /// orbit at a fixed radius even when panning diagonally.
    pub fn sentry_boom(&self) -> Vec3 {
        let p = &self.player;
        let shoulder = Vec3::new(p.yaw.cos(), 0., p.yaw.sin());
        let back = -space::direction(p.yaw, p.pitch.clamp(-0.45, 0.08));
        (back * 4.12 + shoulder * 1.22 + Vec3::Y * 1.18).normalize() * 4.35
    }

    pub fn sentry_arm(&self) -> f32 {
        let stance = self.player.stance;
        self.shoulder_arm(self.sentry_boom(), stance.amount(), 1. - stance.inset, None)
    }

    pub fn sentry_direction(&self, lens: Vec3) -> Vec3 {
        (self.eye() + self.forward() * 12. - lens).normalize()
    }

    /// The sight chooses a point, never the origin of a shot. Ignore the
    /// section behind the muzzle, then let beam_shot check the physical path.
    pub(crate) fn sentry_bore(&self) -> Vec3 {
        let eye = self.eye();
        let forward = self.forward();
        let lens = eye + self.sentry_boom() * self.sentry_arm();
        let axis = self.sentry_direction(lens);
        let start = lens + axis * ((eye - lens).dot(forward) / axis.dot(forward)).max(0.);
        let aim = self.sight_contact(start, axis, 0.) - eye;
        if aim.dot(forward) > 0.1 {
            aim.normalize()
        } else {
            forward
        }
    }

    pub(crate) fn plant_corn(&mut self, actor: Target) {
        if actor == Target::Player {
            let p = &mut self.player;
            p.stance.open(SENTRY_SECONDS, std::f32::consts::PI - p.yaw);
            p.burst = 0;
            p.sprint = 0.;
            p.next_shot = p.next_shot.max(0.25);
        } else {
            let z = self.bot_mut(actor);
            z.stance.open(SENTRY_SECONDS, z.angle);
            z.velocity = Vec3::ZERO;
            z.cd = z.cd.max(0.25);
        }
    }

    pub(crate) fn update_stance(&mut self, dt: f32, i: &Input) {
        let retract = self.hero.id == "dioneia";
        let underground = self.buried();
        let p = &mut self.player;
        let active = p.stance.active();
        let can_root = !underground && p.grounded && p.hp > 0. && p.down <= 0.
            && p.dash <= 0. && p.tow_target.is_none();
        let guarding = i.aim && !i.cancel_fire && !i.power && !i.surge;
        if retract && guarding && can_root && !p.stance.active()
            && p.stance.recovery <= 0. && !p.swing.active() {
            p.stance.open(RETRACT_SECONDS, std::f32::consts::PI - p.yaw);
        }
        p.stance.tick(dt, retract, !can_root || retract && !guarding);
        // Complete the emergence before another bite can start.
        if retract && p.stance.active() {
            p.next_shot = p.next_shot.max(0.18);
        }
        if self.hero.id == "milho" {
            // Ease out of corners on the simulation clock, including in LAN.
            // Never change the arm length when only the distant target changes.
            let inset = if p.stance.blend > 0. {
                let recover = (1. - p.stance.inset + dt * 5.5).min(1.);
                let arm = self.shoulder_arm(self.sentry_boom(), 1., recover, None);
                // The clear arm leaves a 2.5 cm safety gap. Only retain a
                // recovery cap for a real obstruction, not this small margin.
                if arm < 0.99 {
                    1. - arm
                } else {
                    0.
                }
            } else {
                0.
            };
            self.player.stance.inset = inset;
        }
        if retract && !active && self.player.stance.active() {
            self.world_sound(self.player.pos, "leaf", 0.53);
        } else if active && !self.player.stance.active() {
            self.world_sound(self.player.pos, "release", 0.44);
        }
    }

    pub(crate) fn update_bot_stance(&mut self, actor: Target, dt: f32) {
        let z = self.bot(actor);
        if !matches!(z.kind.as_str(), "milho" | "dioneia") {
            return;
        }
        let retract = z.kind == "dioneia";
        let can_root = z.grounded() && !z.buried() && z.frozen <= 0.
            && z.tow_target.is_none() && !self.hazard_at(z.pos, z.d.radius, z.ally);
        let threat = z.target.filter(|&t| self.target_alive(t) && z.awareness.has_visual);
        let close = threat.is_some_and(|t| z.pos.distance(self.target_pos(t)) < 3.1);
        let retreat = z.evading(self.time) || z.hp < z.hp_max * 0.32;
        let threatened = self.time - z.damage_at < 0.38;
        let active = z.stance.active();
        let z = self.bot_mut(actor);
        // Protect the vulnerable pause after a bite without abandoning a good
        // attack or replacing the tunnel as the normal escape route.
        if retract && can_root && threatened && !close && retreat && z.ability > 0.
            && z.wind <= 0. && z.attack <= 0. && !z.stance.active() && z.stance.recovery <= 0. {
            z.stance.open(RETRACT_SECONDS, z.angle);
        }
        let leave = if retract { close } else { retreat || threat.is_none() || close };
        z.stance.tick(dt, retract, !can_root || leave);
        if retract && !active && z.stance.active() {
            self.npc_sound(actor, "leaf", 0.53, None);
        } else if active && !z.stance.active() {
            self.npc_sound(actor, "release", 0.44, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;

    fn camp(id: &str) -> Game {
        let mut game = Game::new(Config {
            mode: "equipes".into(), plant: id.into(), ..Default::default()
        }, 37);
        game.player.pos = Vec3::new(0., 0., 7.2);
        game.player.grounded = true;
        game.player.spawn_protection = 0.;
        game.player.invulnerable = 0.;
        game.player.shield = 0.;
        game.player.next_shot = 0.;
        game
    }

    const STEP: f32 = 1. / 60.;
    fn damage(g: &mut Game) -> f32 {
        let before = g.player.hp;
        g.harm(Target::Player, 20., g.player.pos + Vec3::Z * 6., false);
        before - g.player.hp
    }

    #[test]
    fn retract_is_a_hold_with_a_cap_not_a_second_tunnel() {
        let mut g = camp("dioneia");
        let normal = damage(&mut g);
        assert!(normal > 0.);
        let pos = g.player.pos;
        let i = Input { aim: true, fire: true, jump: true, dash: true, forward: 1., ..Default::default() };
        for _ in 0..19 { g.update_player(STEP, &i); }
        assert_eq!(g.player.pos, pos);
        assert_eq!(g.player.aim, 0.);
        assert!(g.ability_camera() && !g.buried());
        assert!(g.eye().y < 0.48 && !g.player.swing.active());
        assert!((damage(&mut g) - normal * 0.30).abs() < 0.001);
        g.update_player(STEP, &Input::default());
        assert!(!g.player.stance.active() && g.player.stance.recovery > 6.9);
        assert!((damage(&mut g) - normal).abs() < 0.001);
        let hold = Input { aim: true, ..Default::default() };
        for _ in 0..60 { g.update_player(STEP, &hold); }
        assert!(!g.player.stance.active() && !g.ability_camera());
        assert!(g.eye().y > 1.);
        g.player.stance.recovery = 0.;
        for _ in 0..100 { g.update_player(STEP, &hold); }
        assert!(!g.player.stance.active() && g.player.stance.recovery > 6.);
        g.update_player(STEP, &Input { power:true, ..Default::default() });
        assert!(g.buried(), "Q is still the travelling tunnel");
    }

    #[test]
    fn sentry_keeps_its_player_trigger_and_trades_defense_for_cadence() {
        let mut g = camp("milho");
        let mut mobile = camp("milho");
        let normal = damage(&mut mobile);
        assert!(normal > 0.);
        let pos = g.player.pos;
        let q = Input { power: true, ..Default::default() };
        g.update_player(STEP, &q);
        let yaw = g.player.stance.base_yaw;
        let brace = Input { aim:true, dash:true, jump:true, forward:1., turn:1., ..Default::default() };
        for _ in 0..26 { g.update_player(STEP, &brace); }
        assert_eq!(g.stats.shots, 0);
        assert_eq!(g.player.aim, 0.);
        assert_eq!(g.player.pos, pos);
        assert_eq!(g.player.stance.base_yaw, yaw);
        assert!(g.player.yaw.abs() > 0.4 && g.ability_camera());
        assert!((damage(&mut g) - normal * 1.15).abs() < 0.001);
        let trigger = Input { fire:true, ..Default::default() };
        for _ in 0..90 {
            g.update_player(STEP, &trigger);
            mobile.update_player(STEP, &trigger);
        }
        let shots = g.stats.shots;
        assert!(shots > mobile.stats.shots && shots >= 18, "{shots} vs {}", mobile.stats.shots);
        for _ in 0..20 { g.update_player(STEP, &Input::default()); }
        assert_eq!(g.stats.shots, shots);
        assert_eq!(g.player.burst, 0);
        g.update_player(STEP, &q);
        assert!(!g.ability_camera() && g.player.power_cd > 0.);
        assert!((damage(&mut g) - normal).abs() < 0.001);
    }

    #[test]
    fn airborne_popcorn_does_not_spend_the_surge() {
        let mut g = camp("milho");
        g.player.surge.charge = 100.;
        g.player.grounded = false;
        g.player_surge();
        g.player.grounded = true;
        g.player.dash = 0.12;
        g.player_surge();
        assert_eq!(g.player.surge.charge, 100.);
        assert_eq!(g.player.pop_prepare, 0.);
        g.player.dash = 0.;
        g.player_surge();
        assert!(g.player.surge.active() && g.player.pop_prepare > 0.);
    }
}
