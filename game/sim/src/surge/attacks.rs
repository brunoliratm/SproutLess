//! Extra attacks are committed by the simulation. Replicas only draw their
//! clipped trajectories, even when a barrel lands after its owner's Surge.
use super::*;

#[derive(Clone, Copy)]
enum Round {
    Thorn,
    Splinter,
    Return(f32),
}

impl Game {
    pub(crate) fn crown_volley(&mut self, actor: Target, from: Vec3, dir: Vec3) {
        let surge = if actor == Target::Player {
            &mut self.player.surge
        } else {
            &mut self.bot_mut(actor).surge
        };
        if !surge.active() {
            return;
        }
        if surge.thorns_in > 0 {
            surge.thorns_in -= 1;
            return;
        }
        surge.thorns_in = 2;
        for sign in [-1., 1.] {
            let angle = sign * 3.5_f32.to_radians();
            self.surge_round(
                actor,
                from,
                glam::Quat::from_rotation_y(angle) * dir,
                Round::Thorn,
                &[],
            );
        }
    }

    pub(crate) fn keg_splinters(&mut self, actor: Target, pos: Vec3) {
        // A barrel can stick inside a hit capsule. Count that direct contact
        // once and let the rest of the splinters reach other opponents.
        let mut struck = Vec::with_capacity(8);
        for i in 0..8 {
            let pitch = if i % 2 == 0 { 0.06 } else { 0.16 };
            let dir = direction(i as f32 * std::f32::consts::FRAC_PI_4, pitch);
            if let Some(t) = self.surge_round(actor, pos, dir, Round::Splinter, &struck) {
                struck.push(t);
            }
        }
    }

    pub(crate) fn credit_block(&mut self, actor: Target, lost: f32, from: Option<Vec3>) {
        // Only actual HP loss counts, excluding shields, immunity and overkill.
        let blocked = lost * (1. - forms::SHELL_DAMAGE) / forms::SHELL_DAMAGE;
        self.earn_surge(actor, blocked * if self.teams { 0.068 } else { 0.022 });
        let Some(source) = from else { return };
        if blocked <= 0. || !self.target_alive(actor) {
            return;
        }
        let center = self.target_body(actor);
        let pos = self.target_pos(actor);
        let (state, facing) = if actor == Target::Player {
            (&mut self.player.surge, direction(self.player.yaw, 0.))
        } else {
            let z = self.bot_mut(actor);
            (&mut z.surge, Vec3::new(z.angle.sin(), 0., z.angle.cos()))
        };
        if !state.active() || state.return_in > 0. || !gauge::frontal(source, pos, facing) {
            return;
        }
        // Commit before dealing damage. A shotgun cannot trigger eight
        // returns, and the same shell cannot answer its own counterattack.
        state.return_in = 0.18;
        let dir = (source - center).normalize_or(facing);
        self.surge_round(actor, center, dir, Round::Return(blocked.min(18.)), &[]);
    }

    fn surge_round(
        &mut self,
        actor: Target,
        from: Vec3,
        dir: Vec3,
        round: Round,
        struck: &[Target],
    ) -> Option<Target> {
        if self.result_left > 0. || self.over.is_some() {
            return None;
        }
        let owner = self.actor_id(actor);
        let side = self.target_friendly(actor);
        let (style, color, reach, damage) = match round {
            Round::Thorn => ("crown_thorn", "#ffcd52", 18., 5.),
            Round::Splinter => ("keg_splinter", "#ff9550", 5., 10.),
            Round::Return(amount) => ("shell_return", "#ffb14c", 18., amount),
        };
        let limit = wall_distance(&self.world.obstacles, from, dir, reach, 0.).max(0.);
        let (distance, victim) = self.body_contact_except(actor, from, dir, limit, 0.04, struck);
        let block = self.shot_block(from, dir, distance, 0.03, side);
        let end = from + dir * block.map_or(distance, |(d, _)| d);
        let gun = matches!(round, Round::Thorn).then_some(owner);
        self.emit(
            "beam",
            Event {
                missed: block.is_none() && victim.is_none() && limit >= reach,
                ..Event::ray(from, end, style, color, gun)
            },
        );
        if let Some((_, object)) = block {
            self.hit_block(object, damage, side, from);
            return None;
        }
        let victim = victim?;
        if self.target_friendly(victim) == side || self.protected(victim) {
            return None;
        }
        if !matches!(round, Round::Splinter) && self.catch_round(victim, Some(owner), from, style) {
            return None;
        }
        self.skill_damage(owner, side, victim, damage, from);
        Some(victim)
    }
}
