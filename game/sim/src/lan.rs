//! The host advances a single arena, including objectives, AI and the clock.
//! Only the player-specific phases temporarily change perspective. ID 0
//! always means "the player whose controls are being processed". The other
//! person occupies one stable, targetable slot with no AI controller.
use super::*;
use std::mem::swap;

mod effects;
#[cfg(test)]
mod tests;

pub(super) struct Partner {
    player: Player,
    hero: &'static Hero,
    config: Config,
    slot: Target,
    proxy: Enemy,
    visiting: bool,
    input: Input,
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
    guest_first: bool,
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

impl Game {
    /// A delayed skill resolves during the host's world tick. Re-enter the
    /// caster perspective for player damage, assists, support and surge credit.
    pub(super) fn guest_power_damage(&mut self, victim: Target, damage: f32, from: Vec3) {
        let slot = self.partner.as_ref().unwrap().slot;
        let target = across_roster(slot, victim);
        self.with_guest(|game| game.skill_damage(0, true, target, damage, from));
    }
}

impl Config {
    pub fn valid_for_lan(&self) -> bool {
        let d = data();
        matches!(
            self.mode.as_str(),
            "defesa" | "equipes" | "dominio" | "escolta"
        ) && d.supports(&self.mode, &self.map)
            && self.difficulty < d.difficulties.len()
            && (self.side == "plant" || (self.side == "zombie" && self.mode != "defesa"))
            && d.plants.iter().any(|h| h.id == self.plant)
            && d.fighters.iter().any(|h| h.id == self.fighter)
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
    /// Local setup before opening the arena. The connection never supplies
    /// hit points, spawn coordinates, team size or a map file.
    pub fn new_lan(config: Config, guest: Config, seed: u64) -> Result<Self, String> {
        if !config.same_room(&guest) {
            return Err("As escolhas da sala não coincidem.".into());
        }
        let hero = if guest.side == "zombie" {
            data().fighters.iter().find(|h| h.id == guest.fighter)
        } else {
            data().plants.iter().find(|h| h.id == guest.plant)
        }
        .ok_or("Personagem indisponível.")?;
        let mut g = Self::with_players(config, seed, Players::WithGuest(&hero.id));
        let ally = g.config.side == guest.side;
        if ally && g.teams {
            g.d = content::solo_team_difficulty(g.config.difficulty);
            for z in &mut g.enemies {
                let hp = (z.hero.unwrap().hp * 1.22 * g.d.hp).round();
                z.hp_max = hp;
                z.d.hp = hp;
                z.hp = hp;
            }
        }
        // In a versus room both teams have a human. Apply the selected
        // bot difficulty equally, irrespective of which player opened it.
        if !ally {
            for z in &mut g.allies {
                let hp = (z.hero.unwrap().hp * 1.22 * g.d.hp).round();
                z.hp_max = hp;
                z.d.hp = hp;
                z.hp = hp;
            }
        }
        let mut player = Player::new(hero);
        let slot = if g.teams {
            let lineup = if ally { &g.allies } else { &g.enemies };
            let index = lineup
                .iter()
                .position(|z| z.kind == hero.id)
                .ok_or("A formação não reservou a vaga do convidado.")?;
            // Both humans start facing a traversable doorway, never a bot's
            // lateral lane behind a solid strip of the spawn room.
            player.pos = g.base(ally).unwrap().center() + Vec3::Z * if ally { 1.12 } else { 0. };
            player.spawn_protection = 0.8;
            let face = g.exit_direction(ally);
            player.yaw = face.x.atan2(-face.z);
            player.pitch = -0.04;
            if ally {
                Target::Ally(index)
            } else {
                Target::Enemy(index)
            }
        } else {
            player.pos = g.duo_garden_spawn(g.player.pos);
            let face = g.core.pos - player.pos;
            player.yaw = face.x.atan2(-face.z);
            player.pitch = -0.18;
            g.allies.push(Enemy::default());
            Target::Ally(0)
        };
        let index = match slot {
            Target::Ally(i) | Target::Enemy(i) => i,
            _ => unreachable!(),
        };
        let mut proxy = g.squad_member(hero, ally, index);
        if g.teams {
            proxy.id = g.bot(slot).id;
        }
        let id = proxy.id;
        proxy.write_player(&player);
        *g.bot_mut(slot) = proxy;
        let mut host_proxy = g.squad_member(g.hero, true, index);
        host_proxy.id = id;
        host_proxy.ally = ally;
        host_proxy.write_player(&g.player);
        g.partner_id = Some(id);
        g.partner = Some(Box::new(Partner {
            player,
            hero,
            config: guest,
            slot,
            proxy: host_proxy,
            visiting: false,
            input: Input::default(),
            stats: Stats::default(),
            score: 0,
            perks: vec![],
            choices: None,
            seed_index: 0,
            events: vec![],
            to_host: vec![],
            picking: false,
            guest_first: false,
        }));
        if g.duo_garden() {
            g.prepare_duo_defense();
        }
        g.relay_initial();
        Ok(g)
    }

    pub fn partner_id(&self) -> Option<u64> {
        self.partner_id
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
        self.partner.as_ref().map_or_else(
            || self.partner_id.is_some_and(|id| self.enemies.iter().any(|z| z.id == id)),
            |p| matches!(p.slot, Target::Enemy(_)),
        )
    }

    pub(super) fn guest_phase(&self) -> bool {
        self.partner.as_ref().is_some_and(|p| p.visiting)
    }
    pub(super) fn is_partner(&self, t: Target) -> bool {
        self.partner.as_ref().is_some_and(|p| p.slot == t)
    }
    /// The combat proxy combines spawn immunity and dash immunity. Only
    /// the former prevents capture. Both humans use the same sight height
    /// even when their character models are different sizes.
    pub(super) fn objective_height(&self, z: &Enemy) -> Option<f32> {
        if !z.valid() || z.hidden() {
            return None;
        }
        if Some(z.id) == self.partner_id {
            if let Some(p) = &self.partner {
                return (p.player.spawn_protection <= 0.).then_some(1.8);
            }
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
    fn switch_view(&mut self) {
        let mut p = self.partner.take().unwrap();
        let id = self.partner_id.unwrap();
        let rival = matches!(p.slot, Target::Enemy(_));
        let incoming = self.bot(p.slot);
        p.player.receive_world(incoming, self.time);
        p.proxy.write_player(&self.player);
        match p.slot {
            Target::Ally(i) => swap(&mut self.allies[i], &mut p.proxy),
            Target::Enemy(i) => {
                let old = self.enemies.remove(i);
                swap(&mut self.allies, &mut self.enemies);
                self.enemies.insert(i, std::mem::replace(&mut p.proxy, old));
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
        p.visiting = !p.visiting;
        self.partner = Some(p);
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
        self.frozen = 0.;
        if p.hp <= 0. {
            self.dot = 0.;
            self.burn = 0.;
            self.poison = 0.;
        }
        self.surge = p.surge;
        self.charge = p.charge;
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
        self.gauge = p.gauge;
        self.tide = p.tide;
        self.tow_target = p.tow_target;
        self.tow_left = p.tow_left;
        self.form = u8::from(p.alternate);
        self.ability = p.power_cd;
        self.special = p.skill;
        self.last_aim = self.center() + direction(p.yaw, p.pitch) * 16.;
        self.melee_side = p.swing.combo % 2 == 1;
        self.wind = if p.swing.active() {
            (p.swing.impact - p.swing.elapsed).max(0.)
        } else if p.draw > 0. {
            (0.42 - p.draw).max(0.01)
        } else {
            0.
        };
        self.attack = if p.swing.active() && p.swing.elapsed >= p.swing.impact {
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
        self.conditions = z.conditions;
        self.gauge = z.gauge;
        self.conditions.burn_until = if z.burn > 0. { now + z.burn } else { 0. };
        self.surge = z.surge;
        self.charge = z.charge;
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

impl Game {
    pub(super) fn partner_new_leg(&mut self) {
        let Some(slot) = self.partner.as_ref().map(|p| p.slot) else {
            return;
        };
        let z = self.bot(slot);
        let pos = self.base(z.ally).unwrap().center() + Vec3::Z * if z.ally { 1.12 } else { 0. };
        let face = self.exit_direction(z.ally);
        let p = self.partner.as_mut().unwrap();
        p.player = Player::new(p.hero);
        p.player.pos = pos;
        p.player.yaw = face.x.atan2(-face.z);
        p.player.pitch = -0.05;
        p.player.spawn_protection = 0.8;
        p.input = Input::default();
        p.events.clear();
        p.to_host.clear();
        // The host's combat body was outside the roster while start_escort
        // reset its bots. Discard its old combat state before the next swap.
        p.proxy = Enemy {
            id: p.proxy.id,
            kind: p.proxy.kind.clone(),
            hero: p.proxy.hero,
            d: p.proxy.d.clone(),
            hp_max: p.proxy.hp_max,
            ally: p.proxy.ally,
            bot_plant: p.proxy.bot_plant,
            squad: p.proxy.squad,
            phase: p.proxy.phase,
            scale: 1.,
            ..Default::default()
        };
        p.proxy.write_player(&self.player);
        let player = p.player.clone();
        self.bot_mut(slot).write_player(&player);
    }

    /// Angles from the other mouse. Position and hit results never come from input.
    pub fn partner_look(&mut self, yaw: f32, pitch: f32) {
        if let Some(p) = self.partner.as_mut() {
            if yaw.is_finite() && pitch.is_finite() && p.player.down <= 0. {
                p.player.yaw = yaw.rem_euclid(std::f32::consts::TAU);
                p.player.pitch = pitch.clamp(-1.31, 1.31);
            }
        }
    }

    pub fn step_lan(&mut self, dt: f32, local: &Input, other: &Input) {
        let Some(p) = self.partner.as_mut() else {
            return;
        };
        if p.picking {
            return;
        }
        p.input = other.clone();
        let previous = self.events.len();
        let first_leg = self.mission.cart.first.is_none();
        self.step(dt, local);
        let new_leg = first_leg && self.mission.cart.first.is_some();
        self.relay_frame(if new_leg { 0 } else { previous });
    }

    pub fn waiting_for_perk(&self) -> bool {
        self.partner.as_ref().is_some_and(|p| p.picking)
    }

    pub(super) fn update_humans(&mut self, dt: f32, input: &Input) {
        if self.duo_garden() {
            self.respawn_player(dt);
        }
        // Alternate who resolves first, so a simultaneous lethal shot or
        // purchase of the last plant cannot always favour the host.
        let first = self.partner.as_mut().is_some_and(|p| {
            p.guest_first = !p.guest_first;
            p.guest_first
        });
        if first {
            self.update_partner(dt);
        }
        if self.player.down <= 0. && self.result_left <= 0. {
            self.update_player(dt, input);
        }
        if !first && self.partner.is_some() && self.result_left <= 0. {
            self.update_partner(dt);
        }
    }

    fn update_partner(&mut self, dt: f32) {
        let p = self.partner.as_mut().unwrap();
        let other = p.input.clone();
        p.input.clear_edges();
        let slot = p.slot;
        let z = self.bot_mut(slot);
        z.hit = (z.hit - dt).max(0.);
        z.show_hp = (z.show_hp - dt).max(0.);
        z.poison = (z.poison - dt).max(0.);
        self.with_guest(|g| {
            if g.player.down > 0. {
                g.respawn_player(dt);
            } else {
                let core_hit = g.core.hit;
                g.update_player(dt, &other);
                // Damage feedback on the shared sprout decays only once.
                g.core.hit = core_hit;
            }
        });
    }

    pub(super) fn update_projectiles(&mut self, dt: f32) {
        self.update_shots(dt);
        if self.partner.is_some()
            && (self.result_left <= 0. || self.over.is_some())
            && self.bullets.iter().any(|b| b.team_owner == self.partner_id)
        {
            self.with_guest(|g| g.update_shots(dt));
        }
    }
    // A flame keeps its caster even after the field expires. For opposing
    // humans the host's combat body is parked outside the two AI lists.
    pub(super) fn tick_partner_burn(&mut self, dt: f32) {
        let Some(p) = &self.partner else { return };
        let lit = |z: &Enemy| z.guest_burn && z.burn > 0. && z.hp > 0.;
        if lit(&p.proxy) || self.allies.iter().chain(&self.enemies).any(lit) {
            self.with_guest(|g| {
                for i in 0..g.enemies.len() {
                    g.tick_burn(i, dt);
                    if g.result_left > 0. {
                        break;
                    }
                }
            });
        }
    }
    pub(super) fn update_areas(&mut self, dt: f32) {
        self.update_fields(dt);
        if self.partner.is_some()
            && self.result_left <= 0.
            && self
                .fields
                .iter()
                .any(|f| Some(f.owner) == self.partner_id && f.bot_side.is_none())
        {
            self.with_guest(|g| g.update_fields(dt));
        }
    }

    pub(super) fn update_partner_result(&mut self, dt: f32) {
        if let Some(p) = self.partner.as_mut() {
            let input = p.input.clone();
            p.input.clear_edges();
            self.with_guest(|g| g.result_human(dt, &input));
        }
    }
}
impl Input {
    pub fn clear_edges(&mut self) {
        self.next_target = 0;
        self.target_move = false;
        self.jump = false;
        self.sentry = false;
        self.surge = false;
        self.power = false;
        self.dash = false;
        self.reload = false;
    }
}

impl Game {
    pub(super) fn partner_reward(&mut self, won: bool, points: f32) {
        if let Some(p) = &mut self.partner {
            if won == matches!(p.slot, Target::Ally(_)) {
                p.score = p
                    .score
                    .saturating_add((points * self.d.score).round() as u32);
            }
        }
    }
    pub(super) fn partner_guards(&self, from: Vec3) -> bool {
        self.partner
            .as_ref()
            .is_some_and(|p| p.player.guards(&p.hero.id, from))
    }
    pub(super) fn partner_hurt(&mut self, from: Vec3, actual: f32) {
        self.partner_feedback(Event {
            kind: "hurt".into(),
            pos: from,
            value: actual,
            absorbed: actual == 0.,
            ..Default::default()
        });
    }
    pub(super) fn partner_feedback(&mut self, event: Event) {
        let Some(p) = &mut self.partner else { return };
        let events = if p.visiting {
            &mut p.to_host
        } else {
            &mut p.events
        };
        events.push(event);
    }
    pub(super) fn credit_human_assistance(&mut self, actor: Target, amount: f32) {
        if actor == Target::Player {
            self.stats.assistance += amount;
        } else if self.is_partner(actor) {
            self.partner.as_mut().unwrap().stats.assistance += amount;
        }
    }
    pub(super) fn partner_objective(&mut self, friendly: bool, present: &[bool], points: f32) {
        let Some(p) = &self.partner else { return };
        let index = match p.slot {
            Target::Ally(i) if friendly => i,
            Target::Enemy(i) if !friendly => i,
            _ => return,
        };
        if present.get(index) == Some(&true) {
            self.partner_reward(friendly, points);
        }
    }
    pub(super) fn partner_device_damage(&mut self, victim: Target, damage: f32) {
        let id = if victim == Target::Player {
            self.partner_id.unwrap()
        } else {
            self.actor_id(victim)
        };
        self.with_guest(|g| {
            if let Some(i) = g.enemies.iter().position(|z| z.id == id) {
                g.hit(i, damage, false, "turret");
            }
        });
    }
    pub(super) fn harm_partner(&mut self, amount: f32, from: Vec3, ice: bool) {
        self.with_guest(|g| g.harm(Target::Player, amount, from, ice));
    }
    pub(super) fn offer_partner_perks(&mut self) {
        self.with_guest(|g| {
            g.earn_surge(Target::Player, 5.);
            g.player.surge.finish();
            g.offer_perks();
        });
        self.partner.as_mut().unwrap().picking = true;
    }
    pub fn choose_partner(&mut self, index: usize) -> bool {
        if !self.waiting_for_perk() || !self.with_guest(|g| g.apply_perk(index)) {
            return false;
        }
        self.advance_after_perks();
        true
    }
    pub(super) fn advance_after_perks(&mut self) {
        if let Some(p) = self.partner.as_mut() {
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
        self.partner
            .as_ref()
            .is_some_and(|p| self.bot(p.slot).hp <= 0.)
    }
}
