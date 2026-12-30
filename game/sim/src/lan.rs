//! The host advances a single arena, including objectives, AI and the clock.
//! Only the player-specific phases temporarily change perspective. ID 0
//! always means "the player whose controls are being processed". All other
//! players keep a targetable slot. In Guardiões the same player body can
//! receive local bot input if the remote controller disconnects.
use super::*;
use std::mem::swap;

mod defender;
mod effects;
#[cfg(test)]
mod party_tests;
mod room;
#[cfg(test)]
mod tests;

pub(super) struct Partner {
    player: Player,
    hero: &'static Hero,
    config: Config,
    slot: Target,
    input: Input,
    defender: Option<Box<defender::Defender>>,
    stats: Stats,
    score: u32,
    perks: Vec<String>,
    choices: Option<Vec<&'static Perk>>,
    seed_index: usize,
    pub(super) events: Vec<Event>,
    to_host: Vec<Event>,
    // A player who has chosen a perk waits for the other, never advances
    // the wave twice or selects the same reward twice.
    pub(super) picking: bool,
}

/// Switch the vector indices exactly as the two rosters are swapped. Applying
/// the same function twice restores the original targets, including in PvP.
fn across_roster(slot: Target, target: Target) -> Target {
    match (slot, target) {
        (_, Target::Player) => slot,
        (s, t) if s == t => Target::Player,
        (Target::Enemy(i), Target::Ally(j)) => Target::Enemy(j + usize::from(j >= i)),
        (Target::Enemy(i), Target::Enemy(j)) => Target::Ally(j - usize::from(j > i)),
        _ => target,
    }
}

impl Config {
    /// Human players, including the host. Offline-only modes never open a room.
    pub fn player_limit(&self) -> usize {
        match self.mode.as_str() {
            "equipes" | "dominio" | "escolta" => 4,
            "defesa" => 2,
            _ => 1,
        }
    }
    pub fn valid_for_lan(&self) -> bool {
        let d = data();
        self.player_limit() > 1
            && d.supports(&self.mode, &self.map)
            && self.difficulty < d.difficulties.len()
            && (self.side == "plant" || (self.side == "zombie" && self.mode != "defesa"))
            && d.plants.iter().any(|h| h.id == self.plant)
            && d.fighters.iter().any(|h| h.id == self.fighter)
            && self.skin == self.skin.for_hero(self.hero_id())
    }

    pub fn same_room(&self, other: &Config) -> bool {
        self.valid_for_lan()
            && other.valid_for_lan()
            && self.mode == other.mode
            && self.map == other.map
            && self.difficulty == other.difficulty
    }
}

impl Game {
    pub fn partner_id(&self) -> Option<u64> {
        self.active_guest
            .map_or(self.partner_id, |i| self.guest_ids[i])
    }

    /// Replicas are presentation-only, without a second controller or a
    /// network listener. Their roster is filled from the first host frame.
    pub fn new_replica(config: Config, seed: u64, id: u64) -> Result<Self, String> {
        if !config.valid_for_lan() || id == 0 || id > 1024 {
            return Err("Sala inválida.".into());
        }
        let mut g = Self::with_players(config, seed, Players::Shared);
        #[cfg(not(target_arch = "wasm32"))]
        crate::cover::warm(&g.world.obstacles);
        g.partner_id = Some(id);
        if g.duo_garden() {
            g.prepare_duo_defense();
        }
        g.events.clear();
        Ok(g)
    }

    pub(super) fn rival_players(&self) -> bool {
        self.enemies.iter().any(|z| self.is_human_id(z.id))
    }

    // A guest's id denotes the host proxy while visiting that guest.
    // All other human IDs remain stable, even across opposing rosters.
    pub fn is_human_id(&self, id: u64) -> bool {
        self.partner_id == Some(id) || self.guest_ids.contains(&Some(id))
    }
    fn partner_index(&self, target: Target) -> Option<usize> {
        if self.partner_id.is_none() {
            return None;
        }
        let id = match target {
            Target::Ally(i) => self.allies.get(i)?.id,
            Target::Enemy(i) => self.enemies.get(i)?.id,
            _ => return None,
        };
        self.guest_ids.iter().position(|&entry| entry == Some(id))
    }
    pub(super) fn is_partner(&self, t: Target) -> bool {
        self.partner_index(t).is_some()
    }
    // The visible combat proxy uses a different height from the player's
    // camera. Returning projectiles must keep the same socket after a swap.
    pub(super) fn partner_eye(&self, target: Target) -> Option<Vec3> {
        let p = self.guests[self.partner_index(target)?].as_ref()?;
        Some(Self::player_eye(&p.player, &p.hero.id))
    }
    pub(super) fn local_caster(&self) -> u64 {
        self.active_guest.map_or(0, |i| self.guest_ids[i].unwrap())
    }

    /// The combat proxy combines spawn immunity and dash immunity. Only
    /// the former prevents capture. Both humans use the same sight height
    /// even when their character models are different sizes.
    pub(super) fn objective_height(&self, z: &Enemy) -> Option<f32> {
        if !z.valid() || z.hidden() {
            return None;
        }
        if let Some(p) = self
            .guest_ids
            .iter()
            .position(|&id| id == Some(z.id))
            .and_then(|i| self.guests[i].as_ref())
        {
            return (p.player.spawn_protection <= 0.).then_some(1.8);
        }
        (z.spawn_protection <= 0.).then_some(z.d.height)
    }
    pub(super) fn duo_garden(&self) -> bool {
        self.mode == "defesa" && self.partner_id.is_some()
    }

    pub(super) fn duo_garden_spawn(&self, other: Vec3) -> Vec3 {
        let base = point(data().gardens[&self.config.map].spawn);
        let dir = flat(self.core.pos - base).normalize_or_zero();
        let side = Vec3::new(-dir.z, 0., dir.x);
        for pos in [
            base,
            base + side * 1.65,
            base - side * 1.65,
            base + dir * 1.8,
            base - dir * 1.8,
        ] {
            let free = self.nearest_open(pos, PLAYER_RADIUS, 1.8);
            if dist(free, other) > 1.2 && dist(free, self.core.pos) > 1.2 {
                return free;
            }
        }
        base
    }

    // This is an involution for all persistent world data. Bot indices are
    // restored before AI processing. Never advance the shared clock in here.
    fn switch_view(&mut self, index: usize) {
        let mut p = self.guests[index].take().unwrap();
        let mut proxy = self.host_proxy.take().unwrap();
        let id = self.guest_ids[index].unwrap();
        let rival = matches!(p.slot, Target::Enemy(_));
        let incoming = self.bot(p.slot);
        p.player.receive_world(incoming, self.time);
        if self.active_guest.is_none() {
            // One parked host body retains all effects applied by any guest.
            proxy.id = id;
            proxy.ally = !rival;
        }
        proxy.write_player(&self.player);
        match p.slot {
            Target::Ally(i) => swap(&mut self.allies[i], &mut *proxy),
            Target::Enemy(i) => {
                let old = self.enemies.remove(i);
                swap(&mut self.allies, &mut self.enemies);
                self.enemies.insert(i, std::mem::replace(&mut *proxy, old));
                for z in &mut self.enemies {
                    z.ally = false;
                }
                for z in &mut self.allies {
                    z.ally = true;
                }
            }
            _ => unreachable!(),
        }
        swap(&mut p.player, &mut self.player);
        swap(&mut p.hero, &mut self.hero);
        swap(&mut p.config, &mut self.config);
        swap(&mut p.stats, &mut self.stats);
        swap(&mut p.score, &mut self.score);
        swap(&mut p.perks, &mut self.perks);
        swap(&mut p.choices, &mut self.choices);
        swap(&mut p.seed_index, &mut self.mission.seed_index);
        self.undead = self.config.side == "zombie";
        self.scoreboard.swap_players(id);
        self.orchard.swap(id, rival);
        self.vanguard.swap(id, rival);
        self.artifacts.swap(id, rival);
        let remap = |owner: u64| {
            if owner == 0 {
                id
            } else if owner == id {
                0
            } else {
                owner
            }
        };
        for z in self.allies.iter_mut().chain(&mut self.enemies) {
            z.boost_owner = z.boost_owner.map(remap);
            let across = |target| across_roster(p.slot, target);
            z.target = z.target.map(across);
            z.shot_target = z.shot_target.map(across);
            z.awareness.contact = z.awareness.contact.map(across);
        }
        self.player.boost_owner = self.player.boost_owner.map(remap);
        self.player.pull_target = self.player.pull_target.map(remap);
        p.player.boost_owner = p.player.boost_owner.map(remap);
        p.player.pull_target = p.player.pull_target.map(remap);
        for d in &mut self.defenses {
            d.owner = remap(d.owner);
            if let Some(t) = &mut d.turret {
                t.target = t.target.map(remap);
            }
            d.friendly ^= rival;
        }
        for f in &mut self.fields {
            f.owner = remap(f.owner);
            f.bot_side = f.bot_side.map(|b| b ^ rival);
        }
        for b in &mut self.bullets {
            b.shooter = b.shooter.map(remap);
            // None on a hostile horde projectile never denotes a player.
            if b.team_owner == Some(id) {
                b.team_owner = None;
            } else if b.team_owner.is_none() && !b.enemy {
                b.team_owner = Some(id);
            }
            b.enemy ^= rival;
        }
        if rival {
            for n in &mut self.noises {
                n.friendly = !n.friendly;
            }
            for s in &mut self.spawn_history {
                s.friendly = !s.friendly;
            }
            let m = &mut self.mission;
            swap(&mut m.friendly, &mut m.hostile);
            if self.mode == "dominio" {
                for z in &mut m.zones {
                    z.value = -z.value;
                    z.owner = -z.owner;
                }
            }
            if self.mode == "escolta" {
                m.cart.attacking = !m.cart.attacking;
            }
            if let Some(o) = &mut self.over {
                if !o.draw {
                    o.won = !o.won;
                }
                o.reason = if self.mode == "escolta" {
                    Self::delivery_message(&m.cart)
                } else {
                    Self::team_reason(m.friendly, m.hostile)
                };
            }
        }
        self.active_guest = self.active_guest.is_none().then_some(index);
        self.guests[index] = Some(p);
        self.host_proxy = Some(proxy);
    }
}

impl Enemy {
    // The proxy is a combat body, not a bot: it retains status/impulse
    // effects applied by the world but cannot pick a target or auto-fire.
    fn write_player(&mut self, p: &Player) {
        self.pos = p.pos;
        self.sync_ground_contact(p.grounded);
        self.angle = std::f32::consts::PI - p.yaw;
        self.hp = p.hp;
        self.hp_max = p.hp_max;
        self.d.hp = p.hp_max;
        self.d.radius = PLAYER_RADIUS;
        self.velocity = p.velocity;
        self.impulse = p.impulse;
        self.moving = p.move_amount;
        self.running = p.sprint;
        self.spawn_protection = p.spawn_protection.max(p.invulnerable);
        self.shield = p.shield;
        self.shield_time = p.shield_time;
        self.marked = p.marked;
        self.slow = p.slow;
        self.aid_flash_until = p.aid_flash_until;
        self.frost = p.frost;
        self.pollen_hits = p.pollen_hits;
        self.frozen = 0.;
        if p.hp <= 0. {
            self.dot = 0.;
            self.burn = 0.;
            self.burn_owner = 0;
            self.poison = 0.;
        }
        self.surge = p.surge;
        self.bonus_time = p.bonus_time;
        self.glide = p.glide;
        self.ice_guard = p.ice_guard;
        self.conditions = p.conditions;
        self.gift = techniques::Gift {
            jump: p.jump_held,
            ..Default::default()
        };
        self.speed_up = p.team_boost;
        self.boost_owner = p.boost_owner;
        self.pop_prepare = p.pop_prepare;
        self.pop_origin = p.pop_origin;
        self.stance = p.stance;
        self.gauge = p.gauge;
        self.tide = p.tide;
        self.tow_target = p.tow_target;
        self.tow_left = p.tow_left;
        self.form = u8::from(p.alternate);
        self.ability = p.power_cd;
        self.special = p.skill;
        self.last_aim = self.center() + direction(p.yaw, p.pitch) * 16.;
        let scope = (p.aim.clamp(0., 1.) * 255.).round() as u8;
        self.scope = (self.kind == "mergulhador" && p.hp > 0. && scope > 0).then_some(scope);
        self.melee_side = p.primary_side(melee(&self.kind).is_some());
        self.wind = if p.swing.active() {
            self.d.windup = p.swing.impact;
            (p.swing.impact - p.swing.elapsed).max(0.)
        } else if p.draw > 0. {
            (0.42 - p.draw).max(0.01)
        } else {
            0.
        };
        self.attack = if self.kind == "ninja" {
            p.swing.recovery()
        } else if p.swing.active() && p.swing.elapsed >= p.swing.impact {
            (1. - (p.swing.elapsed - p.swing.impact) * 4.).max(0.)
        } else {
            p.kick.min(1.)
        };
        if p.hp > 0. {
            self.death = 0.;
            self.respawn_wait = 0.;
        } else if p.down > 0. {
            self.respawn_wait = self.respawn_wait.max(p.down);
            self.death = (self.respawn_wait - p.down).max(0.);
        }
    }
}
impl Player {
    fn receive_world(&mut self, z: &Enemy, now: f32) {
        if z.hp < self.hp || z.shield < self.shield {
            self.since_damage = 0.;
            self.hurt = 0.48;
        }
        self.pos = z.pos;
        self.velocity = z.velocity;
        self.hp = z.hp;
        self.impulse = z.impulse;
        self.apply_gift(z.gift);
        self.shield = z.shield;
        self.shield_time = z.shield_time;
        // Human characters retain control when chilled, on either PC.
        self.marked = z.marked;
        self.slow = z.slow.max(z.frozen);
        self.frost = z.frost;
        self.pollen_hits = z.pollen_hits;
        self.conditions = z.conditions;
        self.gauge = z.gauge;
        self.conditions.burn_until = if z.burn > 0. { now + z.burn } else { 0. };
        self.surge = z.surge;
        self.team_boost = z.speed_up;
        self.boost_owner = z.boost_owner;
        self.aid_flash_until = self.aid_flash_until.max(z.aid_flash_until.min(now + 1.));
        if self.hp <= 0. && self.down <= 0. {
            self.enter_respawn(if z.respawn_wait > 0. {
                z.respawn_wait
            } else {
                7.
            });
        }
    }
}

impl Input {
    pub fn clear_edges(&mut self) {
        self.cancel_fire = false;
        self.next_target = 0;
        self.target_move = false;
        self.jump = false;
        self.surge = false;
        self.power = false;
        self.dash = false;
        self.reload = false;
    }
}

impl Game {
    /// Angles from the other mouse. Position and hit results never come from input.
    pub fn partner_look(&mut self, yaw: f32, pitch: f32) {
        self.guest_look(0, yaw, pitch);
    }
    pub fn guest_look(&mut self, index: usize, yaw: f32, pitch: f32) {
        if let Some(p) = self.guests.get_mut(index).and_then(Option::as_mut) {
            if yaw.is_finite() && pitch.is_finite() && p.player.down <= 0. {
                p.player.yaw = yaw.rem_euclid(std::f32::consts::TAU);
                p.player.pitch = pitch.clamp(-1.31, 1.31);
            }
        }
    }

    pub fn step_lan(&mut self, dt: f32, local: &Input, other: &Input) {
        self.step_party(dt, local, std::slice::from_ref(other));
    }

    pub fn step_party(&mut self, dt: f32, local: &Input, others: &[Input]) {
        if self.waiting_for_perk() {
            return;
        }
        for (i, p) in self.guests.iter_mut().enumerate() {
            if let Some(p) = p {
                p.input = others.get(i).cloned().unwrap_or_default();
            }
        }
        let previous = self.events.len();
        let first_leg = self.mission.cart.first.is_none();
        self.step(dt, local);
        let new_leg = first_leg && self.mission.cart.first.is_some();
        self.relay_frame(if new_leg { 0 } else { previous });
    }

    pub fn waiting_for_perk(&self) -> bool {
        self.guests[0].as_ref().is_some_and(|p| p.picking)
    }

    pub(super) fn update_humans(&mut self, dt: f32, input: &Input) {
        if self.duo_garden() {
            self.respawn_player(dt);
        }
        // Rotate the first input among connected humans. The room clock,
        // AI and objectives advance only after all inputs have been resolved.
        let mut order = [None; 4];
        let mut count = 1;
        for (i, p) in self.guests.iter().enumerate() {
            if p.is_some() {
                order[count] = Some(i);
                count += 1;
            }
        }
        self.first_human = (self.first_human + 1) % count;
        for offset in 0..count {
            if self.result_left > 0. {
                break;
            }
            if let Some(index) = order[(self.first_human + offset) % count] {
                self.update_partner(index, dt);
            } else if self.player.down <= 0. {
                self.update_player(dt, input);
            }
        }
    }

    fn update_partner(&mut self, index: usize, dt: f32) {
        let p = self.guests[index].as_mut().unwrap();
        let mut other = p.input.clone();
        p.input.clear_edges();
        let slot = p.slot;
        let z = self.bot_mut(slot);
        z.hit = (z.hit - dt).max(0.);
        z.show_hp = (z.show_hp - dt).max(0.);
        z.poison = (z.poison - dt).max(0.);
        self.with_member(index, |g| {
            if g.player.down > 0. {
                g.respawn_player(dt);
            } else {
                // We are now in the partner's view. The bot sees and drives
                // its own plant through the same controls as the human.
                if let Some(mut bot) = g.guests[index].as_mut().unwrap().defender.take() {
                    other = bot.input(g, dt);
                    g.guests[index].as_mut().unwrap().defender = Some(bot);
                }
                let core_hit = g.core.hit;
                g.update_player(dt, &other);
                // Damage feedback on the shared sprout decays only once.
                g.core.hit = core_hit;
            }
        });
    }

    pub(super) fn update_projectiles(&mut self, dt: f32) {
        self.update_shots(dt);
        for (index, id) in self.guest_ids.into_iter().enumerate() {
            if id.is_some()
                && (self.result_left <= 0. || self.over.is_some())
                && self.bullets.iter().any(|b| b.team_owner == id)
            {
                self.with_member(index, |g| g.update_shots(dt));
            }
        }
    }

    pub(super) fn tick_partner_burn(&mut self, dt: f32) {
        for (index, id) in self.guest_ids.into_iter().enumerate() {
            let Some(id) = id else { continue };
            let lit = |z: &Enemy| z.burn_owner == id && z.burn > 0. && z.hp > 0.;
            if self.host_proxy.as_deref().is_some_and(lit)
                || self.allies.iter().chain(&self.enemies).any(lit)
            {
                self.with_member(index, |g| {
                    for i in 0..g.enemies.len() {
                        g.tick_burn(i, dt);
                        if g.result_left > 0. {
                            break;
                        }
                    }
                });
            }
            if self.result_left > 0. {
                break;
            }
        }
    }

    pub(super) fn update_areas(&mut self, dt: f32) {
        self.update_fields(dt);
        for (index, id) in self.guest_ids.into_iter().enumerate() {
            if id.is_some()
                && self.result_left <= 0.
                && self
                    .fields
                    .iter()
                    .any(|f| Some(f.owner) == id && f.bot_side.is_none())
            {
                self.with_member(index, |g| g.update_fields(dt));
            }
        }
    }

    pub(super) fn update_partner_result(&mut self, dt: f32) {
        for index in 0..self.guests.len() {
            if let Some(p) = self.guests[index].as_mut() {
                let input = p.input.clone();
                p.input.clear_edges();
                self.with_member(index, |g| g.result_human(dt, &input));
            }
        }
    }

    pub(super) fn partner_reward(&mut self, won: bool, points: f32) {
        let won = won
            ^ self
                .active_guest
                .is_some_and(|i| matches!(self.guests[i].as_ref().unwrap().slot, Target::Enemy(_)));
        for p in self.guests.iter_mut().flatten() {
            if won == matches!(p.slot, Target::Ally(_)) {
                p.score = p
                    .score
                    .saturating_add((points * self.d.score).round() as u32);
            }
        }
    }

    pub(super) fn partner_hurt(&mut self, target: Target, from: Vec3, actual: f32) {
        self.partner_feedback(
            target,
            Event {
                kind: "hurt".into(),
                pos: from,
                value: actual,
                absorbed: actual == 0.,
                ..Default::default()
            },
        );
    }
    pub(super) fn partner_feedback(&mut self, target: Target, event: Event) {
        let Some(i) = self.partner_index(target) else {
            return;
        };
        let p = self.guests[i].as_mut().unwrap();
        if Some(i) == self.active_guest {
            p.to_host.push(event);
        } else {
            p.events.push(event);
        }
    }

    pub(super) fn credit_human_assistance(&mut self, actor: Target, amount: f32) {
        if actor == Target::Player {
            self.stats.assistance += amount;
        } else if let Some(i) = self.partner_index(actor) {
            self.guests[i].as_mut().unwrap().stats.assistance += amount;
        }
    }
    pub(super) fn partner_objective(&mut self, friendly: bool, present: &[bool], points: f32) {
        for p in self.guests.iter_mut().flatten() {
            let index = match p.slot {
                Target::Ally(i) if friendly => i,
                Target::Enemy(i) if !friendly => i,
                _ => continue,
            };
            if present.get(index) == Some(&true) {
                p.score = p
                    .score
                    .saturating_add((points * self.d.score).round() as u32);
            }
        }
    }

    /// A delayed skill resolves in its caster's perspective. Translate the
    /// target through host coordinates, including when another guest triggered it.
    pub(super) fn guest_power_damage(
        &mut self,
        owner: u64,
        victim: Target,
        damage: f32,
        from: Vec3,
    ) {
        self.as_owner(owner, victim, |g, target| {
            g.skill_damage(0, true, target, damage, from)
        });
    }

    pub(super) fn partner_device_damage(&mut self, owner: u64, victim: Target, damage: f32) {
        self.as_owner(owner, victim, |g, target| {
            if let Target::Enemy(i) = target {
                g.hit(i, damage, false, "turret");
            }
        });
    }

    fn as_owner(&mut self, owner: u64, victim: Target, run: impl FnOnce(&mut Self, Target)) {
        let Some(i) = self.guest_ids.iter().position(|&id| id == Some(owner)) else {
            return;
        };
        let mut target = victim;
        if let Some(current) = self.active_guest {
            target = across_roster(self.guests[current].as_ref().unwrap().slot, target);
        }
        let actor = (Some(i) != self.active_guest).then_some(i);
        if let Some(index) = actor {
            target = across_roster(self.guests[index].as_ref().unwrap().slot, target);
        }
        self.with_view(actor, |g| run(g, target));
    }

    pub(super) fn harm_partner(&mut self, target: Target, amount: f32, from: Vec3, ice: bool) {
        let i = self.partner_index(target).unwrap();
        self.with_view((self.active_guest != Some(i)).then_some(i), |g| {
            g.harm(Target::Player, amount, from, ice)
        });
    }
    pub(super) fn offer_partner_perks(&mut self) {
        self.with_guest(|g| {
            g.earn_surge(Target::Player, 5.);
            g.player.surge.finish();
            g.offer_perks();
        });
        self.guests[0].as_mut().unwrap().picking = true;
        self.choose_defender_perk();
    }

    // A disconnect may also happen after one player has already chosen.
    // Only consume the partner's outstanding choice. The regular perk
    // handshake starts the next wave once both choices have been made.
    fn choose_defender_perk(&mut self) {
        let Some(p) = self.guests[0].as_ref().filter(|p| p.defender.is_some()) else {
            return;
        };
        let Some(choices) = &p.choices else { return };
        let best = choices.iter().enumerate().min_by_key(|(_, perk)| match perk.id.as_str() {
            "repair" if self.core.hp < self.core.hp_max * 0.8 => 0,
            "damage" => 1,
            "health" | "steal" => 2,
            "repair" | "boots" => 3,
            "reload" | "power" => 4,
            _ => 5,
        });
        if let Some((index, _)) = best {
            self.choose_partner(index);
        }
    }
    pub fn choose_partner(&mut self, index: usize) -> bool {
        if !self.waiting_for_perk() || !self.with_guest(|g| g.apply_perk(index)) {
            return false;
        }
        self.advance_after_perks();
        true
    }
    pub(super) fn advance_after_perks(&mut self) {
        if let Some(p) = self.guests[0].as_mut() {
            if self.choices.is_some() || p.choices.is_some() {
                return;
            }
            p.picking = false;
        }
        self.begin_wave();
    }
}

impl Game {
    pub fn partner_down(&self) -> bool {
        self.guest_down(0)
    }

    pub fn guest_down(&self, index: usize) -> bool {
        self.guests
            .get(index)
            .and_then(Option::as_ref)
            .is_some_and(|p| self.bot(p.slot).hp <= 0.)
    }
}
