use crate::kits::*;
use crate::space::*;
use crate::spacing::close_firing_distance;
use crate::tactics::*;
use crate::*;

#[cfg(test)]
mod retake_bench;
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
pub(crate) mod film;

const TEAM_LEAD_SECONDS: f32 = 0.075;
const SURGE_CAPTURE_PER_SECOND: f32 = 1.5;
const SURGE_CAPTURE: f32 = 10.;
const SURGE_HOLD_PER_SECOND: f32 = 0.75;

// Squad composition is rolled independently of the size of each catalogue.
// Count a player's own role before filling the remaining slots.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Defense,
    Support,
    Marksman,
    Assault,
}
fn role(id: &str) -> Role {
    // Match the roster shown at character selection. Precision takes
    // one attack slot, leaving room for a defender and actual support.
    match Category::of(id) {
        Category::Defense => Role::Defense,
        Category::Support => Role::Support,
        Category::Attack if matches!(id, "bambu" | "arqueiro" | "mergulhador") => Role::Marksman,
        _ => Role::Assault,
    }
}
fn weapon_sustain(id: &str) -> bool {
    matches!(id, "hortela" | "lavanda" | "medico" | "apicultor")
}
fn class(id: &str) -> (f32, f32, f32) {
    let reach = || melee(id).expect("arma de contato").reach;
    match id {
        "marujo" => (reach(), 43., 0.51),
        "ferreiro" => (reach(), 61., 0.66),
        "ninja" => (reach(), 38., 0.40),
        "vitoria" => (reach(), 50., 0.4),
        "dioneia" => (reach(), 45., 0.53),
        // Claw wind-up + recovery matches the 0.32 s opening swing.
        "pitaya" => (reach(), 25., 0.215),
        "bambu" => (28., 34., 1.02),
        "mergulhador" => (28., 32., 1.03),
        // Bow draw is already 0.42 s of the attack cycle.
        "arqueiro" => (28., 44., 0.66),
        // Fruit scores a full direct hit plus reduced splash on other bodies.
        "melancia" | "coco" => (17., 26., 0.8),
        "bananeira" => (16., 23., 0.67),
        "bomba" => (14., 24., 0.8),
        "pimenta" => (10.7, 14., 0.21),
        "abacaxi" => (20., 15., 0.33),
        // Three grains share the damage and recovery of one burst.
        "milho" => (19., 10., 0.39),
        "maquinista" => (9., 20., 0.49),
        "cacau" => (16., 8., 0.16),
        "lirio" => (17., 14., 0.34),
        "geada" | "maracuja" => (17., 14., 0.48),
        "apicultor" => (17., 16., 0.35),
        "orquidea" => (16., 17., 0.58),
        "roqueiro" => (16., 14., 0.61),
        "cebola" => (17., 20., 0.51),
        "lavanda" => (17., 13., 0.34),
        // Reserve part of the attack budget for the puddle left on hit.
        "cuspidor" => (16., 15., 0.64),
        "medico" => (18., 16., 0.48),
        "cartografo" => (19., 21., 0.57),
        _ => (17., 12., 0.4),
    }
}
impl Player {
    pub(super) fn enter_respawn(&mut self, wait: f32) {
        self.down = wait;
        self.impulse = Impulse::default();
        self.surge.finish();
        self.bonus_time = 0.;
        self.glide = 0.;
        self.ice_guard = 0.;
        self.frost = 0;
        self.pollen_hits = 0;
        self.conditions = Conditions::default();
        self.trace = Default::default();
        self.pop_prepare = 0.;
        self.stance = Stance::default();
        self.gauge = Default::default();
        self.clear_cable();
        self.alternate = false;
        self.team_boost = 0.;
        self.boost_owner = None;
        self.marked = 0.;
        self.streak = 0;
        self.combo = 0.;
        self.dash = 0.;
        self.aim = 0.;
        self.sprint = 0.;
        self.move_amount = 0.;
        self.kick = 0.;
        self.reload = 0.;
        self.burst = 0;
        self.draw = 0.;
        self.swing = Swing::default();
        self.rhythm = 0;
    }
}

const BOT_GESTURE_DECAY: f32 = 1.6;

impl Enemy {
    /// Bots use the same recovery timer for Q and C. A later Q resets
    /// it, so we can separate the two poses without adding a LAN field.
    pub fn bot_skill_pose(&self) -> f32 {
        if self.special > 0. && self.surge.active() {
            let age = surge(&self.kind).seconds - self.surge.remaining;
            if self.special + BOT_GESTURE_DECAY * age <= 1.001 {
                return 0.;
            }
        }
        self.special
    }

    pub(crate) fn set_equipment(&mut self, alternate: bool) {
        let (range, damage, cadence) = match (self.kind.as_str(), alternate) {
            ("maquinista", true) => (25., 29., 0.84),
            // Three grains per burst. Armor sacrifices sustained damage.
            ("cacau", true) => (15., 5., 0.70),
            _ => class(&self.kind),
        };
        self.form = u8::from(alternate);
        self.d.range = range;
        self.d.damage = damage;
        self.d.interval = cadence;
        self.cadence = cadence;
        self.wind = 0.;
        self.volley = 0;
        self.shot_target = None;
        self.cd = self.cd.max(0.29);
        self.repath = 0.;
    }
}
impl Game {
    // Custom rosters and opposing humans give both squads identical
    // combat stats and tactics. Legacy duos retain cooperative assistance.
    pub(crate) fn rival_level(&self, ally: bool) -> usize {
        if self.teams && (self.party_bots || self.partner_id.is_some()) {
            if !ally || self.symmetric_bots() {
                self.config.difficulty
            } else {
                0
            }
        } else if ally {
            0
        } else {
            self.solo_team_level.unwrap_or(0)
        }
    }

    pub(crate) fn team_bot_hp(&self, hero: &Hero, ally: bool) -> f32 {
        let scale = if ally && !self.symmetric_bots() { 1. } else { self.d.hp };
        (hero.hp * 1.22 * scale).round()
    }

    pub(crate) fn squad_member(&mut self, hero: &'static Hero, ally: bool, n: usize) -> Enemy {
        let plant = if ally { !self.undead } else { self.undead };
        let (range, damage, cadence) = class(&hero.id);
        let hp = self.team_bot_hp(hero, ally);
        let d = EnemyDef {
            id: hero.id.clone(),
            name: hero.name.clone(),
            identity: hero.identity.clone(),
            role: hero.role.clone(),
            height: if plant {
                1.94
            } else if hero.id == "bomba" {
                1.65
            } else {
                1.97
            },
            radius: 0.55,
            range,
            damage,
            speed: hero.speed,
            interval: cadence,
            windup: 0.15,
            hp,
            ..Default::default()
        };
        let id = self.id();
        let phase = self.rand() * std::f32::consts::TAU;
        Enemy {
            d,
            hero: Some(hero),
            id,
            kind: hero.id.clone(),
            ally,
            bot_plant: plant,
            hp_max: hp,
            squad: n,
            phase,
            scale: 1.,
            angle: if ally { std::f32::consts::PI } else { 0. },
            ability: 2.5 + n as f32 * 0.8,
            cadence,
            ..Default::default()
        }
    }
    pub(crate) fn init_teams(&mut self, guest: Option<&str>) {
        let m = &mut self.mission;
        m.limit = if self.mode == "equipes" { 300. } else { 0. };
        m.remaining = m.limit;
        m.goal_score = if self.mode == "equipes" { 40 } else { 150 };
        m.tick = 1.;
        if self.mode == "dominio" {
            m.zones = self
                .world
                .zones
                .iter()
                .enumerate()
                .map(|(i, &pos)| Zone {
                    pos: point(pos),
                    letter: (b'A' + i as u8) as char,
                    ..Default::default()
                })
                .collect();
        }
        if self.mode != "escolta" {
            self.player.pos = self.base_spawn(true, true);
            self.player.step_offset = 0.;
            let face = self.exit_direction(true);
            self.player.yaw = face.x.atan2(-face.z);
            self.player.pitch = -0.04;
            self.player.spawn_protection = 0.8;
        }
        // Both squads draw the same mix of range and support. Prefer
        // heals/shields from primary fire on both sides. Rumo's beacon and
        // Riff's secondary burst of healing both depend on a cooldown.
        // Human selections always take priority, including two supports.
        // One bit each for melee, primary healing and precision. Keep the
        // range mix independent of the faction picked by the host.
        let plan = self.pick_index(8);
        let mut want_melee = plan & 1 == 0
            || melee(&self.hero.id).is_some()
            || guest.is_some_and(|id| melee(id).is_some());
        let supports = [Some(self.hero.id.as_str()), guest]
            .into_iter()
            .flatten()
            .filter(|id| role(id) == Role::Support);
        let sustain = supports
            .map(weapon_sustain)
            .reduce(|a, b| a || b)
            .unwrap_or_else(|| {
                plan & 2 == 0
                    || !data()
                        .plants
                        .iter()
                        .any(|h| role(&h.id) == Role::Support && !weapon_sustain(&h.id))
            });
        // The limited catalogue has only melee assaults on one side.
        // Keep a ranged attacker on both teams even in that case.
        let mut precision = plan < 4
            || role(&self.hero.id) == Role::Marksman
            || guest.is_some_and(|id| role(id) == Role::Marksman)
            || !data()
                .fighters
                .iter()
                .any(|h| role(&h.id) == Role::Assault && melee(&h.id).is_none());
        for ally in [true, false] {
            let plant = if ally { !self.undead } else { self.undead };
            let roster = if plant {
                &data().plants
            } else {
                &data().fighters
            };
            // Reserve room for both human choices, including a LAN guest
            // who will take a bot's slot immediately after the draft.
            let guest = guest.filter(|&id| roster.iter().any(|h| h.id == id));
            let mut has_melee = ally && melee(&self.hero.id).is_some()
                || guest.is_some_and(|id| melee(id).is_some());
            let mut roster: Vec<_> = roster
                .iter()
                .filter(|h| h.id != self.hero.id || Some(h.id.as_str()) == guest)
                .collect();
            let mut slots = vec![
                Role::Defense,
                Role::Support,
                Role::Assault,
                if precision {
                    Role::Marksman
                } else {
                    Role::Assault
                },
            ];
            if ally {
                slots.remove(
                    slots
                        .iter()
                        .position(|&r| r == role(&self.hero.id))
                        .unwrap(),
                );
                // When friends share a role, spend a flexible attack slot.
                // Keep a defender and support, even if both picked one hero.
                if let Some(extra) = guest.map(role).filter(|r| !slots.contains(r)) {
                    let i = slots
                        .iter()
                        .position(|&r| r == Role::Assault)
                        .or_else(|| slots.iter().position(|&r| r == Role::Marksman))
                        .unwrap();
                    // Two assault players have used both attack slots. The
                    // rival squad should not get the only marksman.
                    if slots[i] == Role::Marksman {
                        precision = false;
                    }
                    slots[i] = extra;
                }
            }
            for n in 0..if ally { 3 } else { 4 } {
                let pick = self.pick_index(slots.len());
                let slot = slots.swap_remove(pick);
                let mut matching: Vec<_> = roster
                    .iter()
                    .enumerate()
                    .filter_map(|(i, h)| (role(&h.id) == slot).then_some(i))
                    .collect();
                // Reserve the exact hero before the bot filter. Otherwise a
                // guest brawler could replace the marksman on joining, since
                // both are displayed in the Attack category.
                if let Some(i) = matching
                    .iter()
                    .copied()
                    .find(|&i| Some(roster[i].id.as_str()) == guest)
                {
                    matching.clear();
                    matching.push(i);
                } else if slot == Role::Support {
                    let fits = |&i: &usize| weapon_sustain(&roster[i].id) == sustain;
                    if matching.iter().any(fits) {
                        matching.retain(fits);
                    }
                } else {
                    let close = want_melee && !has_melee;
                    let fits = |&i: &usize| melee(&roster[i].id).is_some() == close;
                    if matching.iter().any(fits) {
                        matching.retain(fits);
                    }
                }
                let i = matching[self.pick_index(matching.len())];
                let hero = roster.remove(i);
                has_melee |= melee(&hero.id).is_some();
                let bot = self.squad_member(hero, ally, n);
                if ally {
                    self.allies.push(bot)
                } else {
                    self.enemies.push(bot)
                }
                let target = if ally {
                    Target::Ally(n)
                } else {
                    Target::Enemy(n)
                };
                if self.mode != "escolta" {
                    self.place_bot(target, true);
                }
            }
            // Two allies may have filled all eligible slots themselves.
            want_melee = has_melee;
        }
        if self.mode == "escolta" {
            let attacking = self.rand() < 0.5;
            self.start_escort(attacking, None);
            return;
        }
        let title = |undead| {
            if undead {
                "Equipe dos zumbis"
            } else {
                "Equipe das plantas"
            }
        };
        self.objective_notice(
            title(self.undead),
            title(!self.undead),
            if self.mode == "equipes" {
                &self.rules.goal
            } else {
                "Controle as três bandeiras"
            },
            2.2,
        );
        self.sound("wave", 1.);
    }
    pub(crate) fn bot(&self, t: Target) -> &Enemy {
        match t {
            Target::Ally(i) => &self.allies[i],
            Target::Enemy(i) => &self.enemies[i],
            _ => unreachable!(),
        }
    }
    pub(crate) fn bot_mut(&mut self, t: Target) -> &mut Enemy {
        match t {
            Target::Ally(i) => &mut self.allies[i],
            Target::Enemy(i) => &mut self.enemies[i],
            _ => unreachable!(),
        }
    }
    /// The attackers walk farther after each stop. Slow the defenders' return
    /// as the cart nears their base so a won fight buys time to push.
    pub fn respawn_delay(&self, ally: bool) -> f32 {
        match self.mode.as_str() {
            "equipes" => 5.,
            "dominio" => 6.,
            "escolta" => {
                let stage = self.mission.captured.min(2) as usize;
                let attack = self.mission.cart.attacking == ally;
                // Long routes keep the same two physical bases. Offset the
                // longer walk to the far end, especially after checkpoint B.
                let waits = match (data().escorts.contains_key(&self.config.map), attack) {
                    (false, true) => [9., 7., 5.],
                    (false, false) => [6., 9., 12.],
                    (true, true) => [12., 7., 5.],
                    (true, false) => [5., 10., 16.],
                };
                waits[stage]
            }
            _ => 0.,
        }
    }
    pub(crate) fn place_bot(&mut self, target: Target, first: bool) {
        let ally = matches!(target, Target::Ally(_));
        let pos = self.base_spawn(ally, false);
        let focus = self.exit_direction(ally);
        let wait = self.respawn_delay(ally);
        let bot = self.bot_mut(target);
        bot.pos = pos;
        bot.hp = bot.hp_max;
        bot.death = 0.;
        bot.respawn_wait = wait;
        bot.wind = 0.;
        bot.combo_cd = 0.;
        bot.volley = 0;
        bot.cd = if first { 0.8 } else { 1.1 };
        bot.hit = 0.;
        bot.show_hp = 0.;
        bot.special = 0.;
        bot.attack = 0.;
        bot.moving = 0.;
        bot.burrow = 0.;
        bot.slow = 0.;
        bot.frozen = 0.;
        bot.poison = 0.;
        bot.burn = 0.;
        bot.dot = 0.;
        bot.acid_until = 0.;
        bot.frost = 0;
        bot.pollen_hits = 0;
        bot.polar_hits = 0;
        bot.speed_up = 0.;
        bot.boost_owner = None;
        bot.via = None;
        bot.repath = 0.;
        bot.target = None;
        bot.plan = None;
        bot.awareness = Awareness::default();
        bot.watch = None;
        bot.tactic = Tactic::Patrol;
        bot.tactic_until = 0.;
        bot.focus = Focus::Advance;
        bot.focus_until = 0.;
        bot.patrol_goal = None;
        bot.stuck_time = 0.;
        bot.velocity = Vec3::ZERO;
        bot.running = 0.;
        bot.spawn_protection = if first { 0.8 } else { 1.65 };
        bot.damage_at = -100.;
        bot.motion = Default::default();
        bot.impulse = Impulse::default();
        bot.shot_target = None;
        bot.shield = 0.;
        bot.shield_time = 0.;
        bot.marked = 0.;
        bot.surge.finish();
        bot.bonus_time = 0.;
        bot.ice_guard = 0.;
        bot.conditions = Conditions::default();
        bot.glide = 0.;
        bot.pop_prepare = 0.;
        bot.stance = Stance::default();
        bot.gauge = Default::default();
        bot.tow_target = None;
        bot.tow_left = 0.;
        bot.set_equipment(false);
        bot.ability = 2.5 + bot.squad as f32 * 0.6;
        bot.angle = focus.x.atan2(focus.z);
        if !first {
            self.retake_on_respawn(ally);
            self.burst(
                pos + Vec3::Y * 0.6,
                10,
                if ally { "#60f7d3" } else { "#ff7b66" },
            )
        }
    }
    pub(crate) fn down(&mut self) {
        if self.player.down > 0. {
            return;
        }
        self.elimination(false);
        let wait = if self.duo_garden() {
            7.
        } else {
            self.respawn_delay(true)
        };
        let p = &mut self.player;
        p.enter_respawn(wait);
        let pos = p.pos;
        self.burst(pos + Vec3::Y * 0.8, 12, &self.hero.color);
    }
    pub(super) fn revive(&mut self) {
        let point = if self.duo_garden() {
            self.duo_garden_spawn(self.allies[0].pos)
        } else {
            self.base_spawn(true, false)
        };
        let focus = if self.duo_garden() {
            self.core.pos - point
        } else if let Some(room) = self.base(true) {
            room.center() + self.exit_direction(true) * (room.w * 0.5) - point
        } else {
            self.exit_direction(true)
        };
        let p = &mut self.player;
        p.pos = point;
        p.step_offset = 0.;
        p.hp = p.hp_max;
        p.vy = 0.;
        p.grounded = true;
        p.ammo = p.clip;
        p.down = 0.;
        p.hit = 0.;
        p.hurt = 0.;
        p.slow = 0.;
        p.frost = 0;
        p.pollen_hits = 0;
        p.conditions = Conditions::default();
        p.heard_slip = 0.;
        p.invulnerable = 0.;
        p.spawn_protection = 1.8;
        p.impulse = Impulse::default();
        p.velocity = Vec3::ZERO;
        p.shield = 0.;
        p.shield_time = 0.;
        p.bonus_time = 0.;
        p.pop_prepare = 0.;
        p.stance = Stance::default();
        p.gauge = Default::default();
        p.clear_cable();
        p.alternate = false;
        p.team_boost = 0.;
        p.marked = 0.;
        p.reload = 0.;
        p.power_cd = 0.;
        p.dash_cd = 0.;
        p.yaw = focus.x.atan2(-focus.z);
        p.pitch = -0.015;
        self.sound("heal", 1.);
    }
    pub(crate) fn elimination(&mut self, ally: bool) {
        if self.mode == "equipes" {
            if ally {
                self.mission.friendly += 1
            } else {
                self.mission.hostile += 1
            }
            if self.mission.friendly >= self.mission.goal_score
                || self.mission.hostile >= self.mission.goal_score
            {
                self.end_teams()
            }
        }
    }
    fn end_teams(&mut self) {
        let (friendly, hostile) = (self.mission.friendly, self.mission.hostile);
        self.finish(friendly > hostile, Self::team_reason(friendly, hostile));
    }
    pub(super) fn team_reason(friendly: u32, hostile: u32) -> String {
        format!(
            "{} por {} a {}.",
            if friendly > hostile {
                "Sua equipe venceu"
            } else {
                "A equipe rival venceu"
            },
            friendly.max(hostile),
            friendly.min(hostile)
        )
    }
    pub(crate) fn at_zone(&self, pos: Vec3, height: f32, zone: Vec3) -> bool {
        dist(pos, zone) <= 3.25
            && pos.y < 2.4
            && visible_segment(
                &self.world.obstacles,
                pos + Vec3::Y * (height * 0.7),
                zone + Vec3::Y * 1.28,
                0.01,
            )
    }
    pub(crate) fn contesting_zone(&self, z: &Enemy, pos: Vec3) -> bool {
        self.objective_height(z)
            .is_some_and(|height| self.at_zone(z.pos, height, pos))
    }
    fn zone_members(&self, pos: Vec3, ally: bool) -> ([bool; 4], bool) {
        let squad = if ally { &self.allies } else { &self.enemies };
        let bots =
            std::array::from_fn(|i| squad.get(i).is_some_and(|z| self.contesting_zone(z, pos)));
        let player = ally
            && self.target_alive(Target::Player)
            && !self.hidden()
            && self.player.spawn_protection <= 0.
            && self.at_zone(self.player.pos, 1.8, pos);
        (bots, player)
    }
    // Stealth and burrowing both remove a fighter from objective counts.
    // Check actual occupants, including a LAN partner, not assigned orders.
    pub(crate) fn last_on_objective(&self, z: &Enemy) -> bool {
        self.abandons_objective(z, None)
    }

    /// A rush or guard can finish inside the objective. Vanishing has
    /// no destination that would still count towards the contest.
    pub(crate) fn abandons_objective(&self, z: &Enemy, destination: Option<Vec3>) -> bool {
        match self.mode.as_str() {
            "escolta" => {
                let cart = &self.mission.cart;
                // The counters on the HUD describe the preceding frame.
                // A player may already have stepped in since then.
                self.last_escort(z)
                    && (cart.attacking == z.ally || self.cart_occupied(!z.ally, None))
                    && destination.is_none_or(|p| !self.at_cart(p, z.d.height))
            }
            "dominio" => self.mission.zones.iter().any(|zone| {
                let owner = if z.ally { 1 } else { -1 };
                if !self.contesting_zone(z, zone.pos)
                    || destination.is_some_and(|p| self.at_zone(p, z.d.height, zone.pos))
                {
                    return false;
                }
                if zone.owner == owner {
                    let (rivals, player) = self.zone_members(zone.pos, !z.ally);
                    if !player && !rivals.contains(&true) {
                        return false;
                    }
                }
                let (bots, player) = self.zone_members(zone.pos, z.ally);
                !player && bots.into_iter().filter(|&here| here).count() == 1
            }),
            _ => false,
        }
    }
    fn occupy(&mut self, dt: f32) {
        // Both LAN players receive the same difficulty-dependent capture
        // weight. Exhibitions retain their original assist; on Hard a lone
        // player and a lone bot each take four seconds.
        let level = if self.party_bots || self.partner_id.is_some() {
            self.config.difficulty
        } else {
            self.solo_team_level.unwrap_or(0)
        };
        let player_weight = [1.65, 1.30, 1.][level];
        for i in 0..self.mission.zones.len() {
            let pos = self.mission.zones[i].pos;
            let (allies, player_in) = self.zone_members(pos, true);
            let (enemies, _) = self.zone_members(pos, false);
            let weight = |presence: &[bool], side: &[Enemy]| {
                presence
                    .iter()
                    .zip(side)
                    .filter(|(in_zone, _)| **in_zone)
                    .map(|(_, z)| {
                        if self.is_human_id(z.id) {
                            player_weight
                        } else {
                            1.
                        }
                    })
                    .sum::<f32>()
            };
            let ours = weight(&allies, &self.allies) + if player_in { player_weight } else { 0. };
            let theirs = weight(&enemies, &self.enemies);
            let zone = &mut self.mission.zones[i];
            zone.blocked = ours > 0. && theirs > 0.;
            let mut reward_ally = ours > 0.;
            let mut points = 0.;
            if !zone.blocked && (ours > 0. || theirs > 0.) {
                let before = zone.value;
                let rate = (ours - theirs) * 0.25;
                zone.value = (before + dt * rate).clamp(-1., 1.);
                // Capture time, limited to the portion in which the flag moved.
                // Faster captures never multiply the group's reward.
                points =
                    ((zone.value - before).abs() / rate.abs()).min(dt) * SURGE_CAPTURE_PER_SECOND;
                if zone.owner as f32 * zone.value <= 0. {
                    zone.owner = 0
                }
                if zone.value.abs() == 1. && zone.owner != zone.value as i32 {
                    zone.owner = zone.value as i32;
                    let ally = zone.owner == 1;
                    let letter = zone.letter;
                    points += SURGE_CAPTURE;
                    self.partner_objective(ally, if ally { &allies } else { &enemies }, 280.);
                    if ally && player_in {
                        self.award(280.);
                    }
                    let captured = format!("Ponto {letter} conquistado!");
                    let lost = format!("Ponto {letter} perdido!");
                    if ally {
                        self.objective_tip(&captured, &lost);
                        self.objective_sound("clear", "core", 0.72);
                    } else {
                        self.objective_tip(&lost, &captured);
                        self.objective_sound("core", "clear", 0.72);
                    }
                }
            } else if zone.blocked && zone.owner != 0 {
                // The owner continues to score while an opponent contests it.
                reward_ally = zone.owner == 1;
                points = dt * SURGE_HOLD_PER_SECOND;
            }
            if points > 0. {
                self.credit_objective_surge(
                    reward_ally,
                    if reward_ally { allies } else { enemies },
                    player_in,
                    points,
                );
            }
        }
        self.mission.tick -= dt;
        if self.mission.tick <= 0. {
            self.mission.tick += 1.;
            for zone in &self.mission.zones {
                if zone.owner == 1 {
                    self.mission.friendly += 1
                } else if zone.owner == -1 {
                    self.mission.hostile += 1
                }
            }
            if self.mission.friendly.max(self.mission.hostile) >= 150
                && self.mission.friendly != self.mission.hostile
            {
                self.end_teams()
            }
        }
    }
    /// With an enemy in sight, keep one healthy fighter on the circle.
    /// A teammate assigned here may actually be healing, frozen or fleeing.
    fn secure_zone(&self, z: &Enemy, point: Vec3) -> bool {
        let ready = |a: &Enemy| {
            a.valid()
                && !a.hidden()
                && a.spawn_protection <= 0.
                && a.frozen <= 0.
                && a.hp >= 0.45 * a.hp_max
                && !a.evading(self.time)
                && a.stuck_time <= 0.75
                && !self.hazard_at(a.pos, a.d.radius, a.ally)
        };
        if !ready(z) || self.hazard_at(point, z.d.radius, z.ally) {
            return false;
        }
        let (present, player) = self.zone_members(point, z.ally);
        if player {
            return false;
        }
        let squad = if z.ally { &self.allies } else { &self.enemies };
        let here = self.at_zone(z.pos, z.d.height, point);
        let key = |a: &Enemy, inside: bool| (!inside, dist(a.pos, point), a.id);
        !squad.iter().zip(present).any(|(other, inside)| {
            other.id != z.id
                && key(other, inside) < key(z, here)
                && (inside
                    || matches!(other.tactic, Tactic::Capture | Tactic::Defend)
                        && other.via.is_none()
                        && ready(other)
                        && other
                            .plan
                            .is_some_and(|p| self.at_zone(p, other.d.height, point)))
        })
    }
    fn decide_bot(&mut self, target: Target) {
        if self.leave_home(target) {
            return;
        }
        let mut z = self.bot(target).clone();
        let foes: Vec<_> = if z.ally {
            (0..self.enemies.len()).map(Target::Enemy).collect()
        } else {
            (0..self.allies.len())
                .map(Target::Ally)
                .chain([Target::Player])
                .collect()
        };
        let mut awareness = self.perceive(&z, &foes, COMBAT_VISION_RANGE);
        self.report_contact(&z, &awareness);
        // A remembered position can be inside solid cover or on a different
        // level. Reaching its navigable projection completes the search.
        if !awareness.has_visual
            && z.tactic == Tactic::Investigate
            && z.via.is_none()
            && z.plan.is_some_and(|p| dist(z.pos, p) <= 0.8)
        {
            let reached = |p: Vec3| {
                let goal = self.nearest_open(p, z.d.radius, z.d.height);
                dist(z.pos, goal) <= 0.8 && (z.pos.y - goal.y).abs() < 0.5
            };
            if self.time - awareness.seen_at > 0.4
                && awareness.last_seen.is_some_and(|p| reached(p))
            {
                awareness.last_seen = None;
            }
            if self.time - awareness.heard_at > 0.5
                && awareness.last_heard.is_some_and(|p| reached(p))
            {
                awareness.last_heard = None;
            }
        }
        // The decision below uses a local copy of the actor. Its firing
        // and cover checks must see this observation, including lost sight.
        z.awareness = awareness.clone();
        let observed = awareness.observed(self.time);
        let victim = awareness.contact.filter(|_| observed.is_some());
        let threat = observed.or_else(|| awareness.memory(self.time));
        let open_lane = melee(&z.kind).is_none()
            && victim.is_some_and(|foe| self.team_engagement_lane(&z, foe));
        let (mut focus, partner) = self.choose_focus(target, threat, open_lane);
        let backed = self.backed_approach(&z);
        let pressing = backed && (open_lane || melee(&z.kind).is_some());
        if pressing && z.evading(self.time) {
            // Trade from a usable lane while covered. Heavy damage or a
            // hazard still causes the normal withdrawal.
            z.motion.evade_until = self.time;
            self.bot_mut(target).motion.evade_until = self.time;
        }
        let mut tactic = if observed.is_some() {
            Tactic::Attack
        } else if threat.is_some() {
            Tactic::Investigate
        } else {
            Tactic::Patrol
        };
        let mut goal = threat;
        let mut objective = None;
        if self.mode == "dominio" {
            let sign = if z.ally { 1 } else { -1 };
            let chosen = &self.mission.zones[self.zone_order(&z)];
            objective = Some((
                chosen.pos,
                if chosen.owner == sign {
                    Tactic::Defend
                } else {
                    Tactic::Capture
                },
            ));
            let distance = dist(z.pos, chosen.pos);
            // A defender can follow motion beyond weapon range without
            // surrendering an occupied zone to chase each glimpse.
            let watch_approach = focus == Focus::Hold
                && observed.is_some_and(|p| dist(z.pos, p) > z.d.range)
                && self.at_zone(z.pos, z.d.height, chosen.pos);
            if observed.is_none()
                || watch_approach
                || distance > 7. && !role_front(&z.kind)
                || distance <= 7.
                    && (chosen.value != sign as f32 || chosen.blocked)
                    && self.secure_zone(&z, chosen.pos)
            {
                goal = Some(chosen.pos);
                tactic = if chosen.owner == sign {
                    Tactic::Defend
                } else {
                    Tactic::Capture
                };
            }
        }
        // Do not abandon a protected approach because of the shot taken
        // before digging. A critically hurt diver can still use it to flee.
        let closing = z.buried() && z.hp >= z.hp_max * 0.34;
        let low = z.hp < z.hp_max * if role_front(&z.kind) { 0.22 } else { 0.34 };
        // Low health alone isn't a reason to keep fleeing. Once pressure
        // subsides, resume firing from a useful range instead of chaining
        // several retreats to opposite ends of the map.
        let under_fire = z.evading(self.time) || self.time - z.damage_at < 1.25;
        let ambushed = !open_lane && awareness.incoming(self.time).is_some() && !backed;
        let anchor = ambushed && self.mode == "escolta" && self.last_escort(&z);
        let healing = z.plan.is_some_and(|p| {
            self.pickups
                .iter()
                .any(|item| item.cool <= 0. && dist(item.pos, p) < 0.8)
        });
        let safe_lane = open_lane
            && !under_fire
            && !healing
            && observed.is_some_and(|foe| dist(foe, z.pos) >= close_firing_distance(&z));
        let screened = |p: Vec3, foe: Vec3| {
            !line_of_sight(
                &self.world.obstacles,
                p + (Self::observer_eye(&z) - z.pos),
                foe + Vec3::Y * 1.6,
            )
        };
        let already_screened = observed.is_none()
            && threat.is_some_and(|foe| screened(z.pos, foe))
            && matches!(z.tactic, Tactic::Cover | Tactic::Retreat);
        // Turning to run towards shelter naturally loses visual contact.
        // Keep a still usable destination across that change in perception.
        let holding_withdrawal = !closing
            && !pressing
            && z.stuck_time < 0.45
            && !safe_lane
            && matches!(z.tactic, Tactic::Cover | Tactic::Retreat)
            && (self.time < z.tactic_until || low)
            && (low || z.evading(self.time) || !matches!(tactic, Tactic::Capture | Tactic::Defend))
            && z.plan.is_some_and(|p| {
                let moving = dist(z.pos, p) > 0.45;
                !self.hazard_at(p, z.d.radius, z.ally)
                    && !self.in_base(p)
                    && self.world.can_stand_height(p, z.d.radius, z.d.height)
                    && if moving {
                        (z.via.is_some()
                            || if self.world.walkable.is_empty() {
                                clear_path_body(
                                    &self.world.obstacles,
                                    z.pos,
                                    p,
                                    path_radius(z.d.radius),
                                    0.,
                                    z.d.height,
                                )
                            } else {
                                self.world.walk_segment(z.pos, p, z.d.radius, z.d.height)
                            })
                            && observed.is_none_or(|foe| {
                                dist(p, foe) > dist(z.pos, foe) + 0.35 || screened(p, foe)
                            })
                    } else {
                        self.time < z.tactic_until
                            && under_fire
                            && observed.is_none()
                            && threat.is_some_and(|foe| screened(z.pos, foe))
                            && !matches!(tactic, Tactic::Capture | Tactic::Defend)
                    }
            });
        if holding_withdrawal {
            goal = z.plan;
            tactic = z.tactic;
        } else if let Some(threat) = threat.filter(|_| !closing) {
            let near = dist(z.pos, threat) < z.d.range * 1.1;
            // A coarse bearing can point just behind the wall the shot
            // passed beside. A fresh impact itself proves exposure.
            let exposed = observed.is_some()
                || ambushed && self.time - z.damage_at < 0.25
                || !screened(z.pos, threat);
            let heal_at = if low {
                self.healing_goal(&z, threat)
            } else {
                None
            };
            if (z.evading(self.time) || ambushed) && !low && !anchor && !pressing {
                if exposed {
                    if let Some(p) = self
                        .tactical_position(&z, threat, Tactic::Cover)
                        .or_else(|| self.break_line(&z, threat))
                    {
                        tactic = Tactic::Cover;
                        goal = Some(p);
                    }
                }
            } else if low
                && (under_fire
                    || self.time - z.damage_at < 4. && heal_at.is_some()
                    || observed.is_some_and(|foe| {
                        dist(z.pos, foe)
                            < if melee(&z.kind).is_some() {
                                z.d.range + 1.
                            } else {
                                close_firing_distance(&z)
                            }
                    }))
            {
                let withdrawal = heal_at.or_else(|| {
                    if exposed {
                        self.tactical_position(&z, threat, Tactic::Retreat)
                            .or_else(|| self.break_line(&z, threat))
                    } else {
                        None
                    }
                });
                if let Some(p) = withdrawal {
                    goal = Some(p);
                    tactic = Tactic::Retreat;
                }
            } else if observed.is_some()
                && near
                && !matches!(tactic, Tactic::Capture | Tactic::Defend)
            {
                let hold = z.tactic_until > self.time
                    && z.stuck_time < 0.45
                    && !(z.tactic == Tactic::Flank && melee(&z.kind).is_some())
                    && !((pressing || safe_lane) && z.tactic == Tactic::Cover)
                    && matches!(z.tactic, Tactic::Cover | Tactic::Flank | Tactic::Support)
                    && z.plan.is_some_and(|p| dist(p, z.pos) > 0.7);
                if hold {
                    goal = z.plan;
                    tactic = z.tactic;
                } else if focus == Focus::Flank
                    && dist(z.pos, threat) > 3.4
                    && (melee(&z.kind).is_some() || !open_lane)
                {
                    if let Some(p) = self.tactical_position(&z, threat, Tactic::Flank) {
                        goal = Some(p);
                        tactic = Tactic::Flank;
                    }
                } else if !role_front(&z.kind)
                    && melee(&z.kind).is_none()
                    && !pressing
                    && self.time - z.damage_at < 0.7
                    && z.hp < z.hp_max * 0.75
                {
                    if let Some(p) = self.tactical_position(&z, threat, Tactic::Cover) {
                        goal = Some(p);
                        tactic = Tactic::Cover;
                    }
                }
            }
            // When a close target disappeared behind a corner, use a second
            // firing lane instead of crossing the same blocked angle repeatedly.
            if observed.is_none() && z.tactic == Tactic::Investigate && z.stuck_time > 0.35 {
                if let Some(p) = self.tactical_position(&z, threat, Tactic::Flank) {
                    goal = Some(p);
                    tactic = Tactic::Flank;
                }
            }
        }
        if !closing && !matches!(tactic, Tactic::Cover | Tactic::Retreat | Tactic::Flank) {
            let guard = matches!(tactic, Tactic::Capture | Tactic::Defend)
                && goal.is_some_and(|p| dist(p, z.pos) < 4.5);
            let contact = melee(&z.kind).is_some();
            let assist = match (focus, partner) {
                (Focus::Aid, Some(mate)) => self.bot_support_goal(target, mate, threat),
                (Focus::Screen, Some(mate))
                    if !guard
                        && !open_lane
                        && (self.mode == "equipes"
                            || contact && self.mode == "dominio" && tactic == Tactic::Attack) =>
                {
                    self.screen_ally(&z, mate, threat)
                }
                _ => None,
            };
            if let Some(p) = assist {
                goal = Some(p);
                tactic = Tactic::Support;
            } else if contact && tactic == Tactic::Attack && self.mode != "escolta" {
                if let Some(foe) = observed.filter(|p| dist(z.pos, *p) > z.d.range + 0.75) {
                    if focus == Focus::Hold && self.mode == "dominio" {
                        // Do not chase a distant shooter out of our zone.
                        if let Some((point, order)) =
                            objective.filter(|(p, _)| dist(z.pos, *p) < 4.8)
                        {
                            goal = Some(point);
                            tactic = order;
                        }
                    } else if focus == Focus::Flank && dist(z.pos, foe) <= 12. {
                        let approach = z.plan.filter(|&p| {
                            z.tactic == Tactic::Flank
                                && self.time < z.tactic_until
                                && z.stuck_time < 0.3
                                && dist(p, z.pos) > 0.85
                                && dist(p, foe) < 6.
                                && !self.hazard_at(p, z.d.radius, z.ally)
                        });
                        if let Some(p) =
                            approach.or_else(|| self.tactical_position(&z, foe, Tactic::Flank))
                        {
                            goal = Some(p);
                            tactic = Tactic::Flank;
                        }
                    }
                }
            }
        }
        // A confirmed opponent outside the weapon envelope is still a
        // tactical contact. Reposition before the first shot when the
        // visible opposition has the longer reach; a support job, objective
        // or urgent escape already selected above takes precedence.
        if !closing && tactic == Tactic::Attack {
            if let Some(seen) = observed.filter(|_| {
                victim.is_some_and(|t| {
                    matches!(t, Target::Player | Target::Ally(_) | Target::Enemy(_))
                })
            }) {
                if let Some(p) = self.prepare_team_approach(&z, seen, &foes) {
                    tactic = Tactic::Flank;
                    goal = Some(p);
                }
            }
        } else if !closing
            && tactic == Tactic::Investigate
            && z.tactic == Tactic::Flank
            && self.time < z.tactic_until
            && z.stuck_time < 0.45
            && awareness
                .processed_sighting(self.time)
                .is_some_and(|(p, at)| {
                    // A moment behind a pillar is not a reason to reverse a
                    // committed sidestep. A fresher sound can interrupt it.
                    if awareness.heard_at > at {
                        return false;
                    }
                    if dist(z.pos, p) > z.d.range + 1. {
                        self.time - at < 1.8
                    } else {
                        self.time - at < 0.75
                            && melee(&z.kind).is_none()
                            && z.plan.is_some_and(|angle| {
                                dist(z.pos, angle) > 0.8
                                    && flat(z.velocity).dot(flat(angle - z.pos).normalize_or_zero())
                                        > 0.45
                            })
                    }
                })
        {
            // Crossing behind the chosen shelter momentarily breaks sight.
            // Reach it using the existing visual memory, never the current
            // position of the now hidden opponent.
            if let Some(p) = z.plan.filter(|&p| {
                !self.hazard_at(p, z.d.radius, z.ally)
                    && !self.in_base(p)
                    && self.world.can_stand_height(p, z.d.radius, z.d.height)
                    && self.world.walk_segment(z.pos, p, z.d.radius, z.d.height)
            }) {
                tactic = Tactic::Flank;
                goal = Some(p);
            }
        }
        if goal.is_none() {
            let preferred = objective.map_or_else(|| self.team_route(&z, focus), |v| v.0);
            goal = if z.patrol_goal.is_some_and(|p| dist(z.pos, p) > 1.6) && z.stuck_time < 0.55 {
                z.patrol_goal
            } else {
                Some(self.patrol(&z, preferred))
            };
            tactic = Tactic::Patrol;
        }
        if z.stuck_time > 0.75 && goal.is_some_and(|p| dist(p, z.pos) > 1.8) {
            let preferred = goal.unwrap();
            goal = Some(self.patrol(&z, preferred));
            tactic = Tactic::Investigate;
        }
        if let Some(t @ Target::Defense(_)) = victim {
            if !matches!(
                tactic,
                Tactic::Cover | Tactic::Retreat | Tactic::Defend | Tactic::Capture
            ) {
                tactic = Tactic::Attack;
                goal = Some(self.approach_defense(&z, t));
            }
        }
        let spacing = if holding_withdrawal || already_screened {
            None
        } else {
            self.combat_spacing(&z, &awareness, victim)
        };
        if let Some((choice, spot)) = spacing {
            let heading_to_zone = matches!(tactic, Tactic::Capture | Tactic::Defend)
                && goal.is_some_and(|p| {
                    if self.mode == "dominio" {
                        !self.at_zone(z.pos, z.d.height, p)
                    } else {
                        dist(z.pos, p) > 3.3
                    }
                });
            if !heading_to_zone
                || choice == Tactic::Retreat
                || threat.is_some_and(|p| dist(z.pos, p) < 3.5)
            {
                tactic = choice;
                goal = Some(spot);
            }
        }
        if self.mode == "escolta" {
            if let Some((order, p)) = self.escort_assignment(&z, tactic, goal, observed, low) {
                tactic = order;
                goal = Some(p);
            }
        }
        let paired = self.retake_order(&z, tactic, observed);
        if let Some((order, p)) = paired {
            tactic = order;
            goal = Some(p);
        }
        if let Some((order, p)) = goal
            .filter(|p| {
                !(self.mode == "escolta"
                    && p.y > 1.
                    && matches!(tactic, Tactic::Capture | Tactic::Defend))
            })
            .and_then(|p| self.disperse_team_goal(&z, &awareness, tactic, p))
        {
            tactic = order;
            goal = Some(p);
        }
        if let Some(exit) = self.escape_field(&z) {
            goal = Some(exit);
            tactic = Tactic::Retreat;
        }
        let watch = goal
            .filter(|_| paired.is_none() && !ambushed && self.may_watch(&z, &awareness, focus))
            .and_then(|p| self.response(&z, &awareness, tactic, p));
        if let Some(order) = watch {
            tactic = if order.flank {
                Tactic::Flank
            } else {
                Tactic::Defend
            };
            focus = if order.flank {
                Focus::Flank
            } else {
                Focus::Hold
            };
            goal = Some(order.post);
        }
        #[cfg(test)]
        if let Some((action, spot)) = spacing {
            // Count a new position only if the objective, avoidance and
            // lookout orders kept the planner's choice.
            if tactic == action
                && goal == Some(spot)
                && self.pace_changed_post(&z, &awareness, victim, spot)
            {
                self.bot_mut(target).motion.changed_post = Some(self.time);
            }
        }
        // Give a deployed barrier a position to protect. A wounded spitter
        // may go back to its own pool, unless a last-second contest is due.
        if let Some(p) = self.artifact_guard_goal(target) {
            goal = Some(p);
            tactic = Tactic::Support;
        } else if !matches!(tactic, Tactic::Capture) && z.kind == "cuspidor" {
            if let Some(p) = self.vanguard_return_goal(target) {
                goal = Some(p);
                tactic = Tactic::Retreat;
            }
        }
        let goal = goal.map(|p| self.nearest_open(p, z.d.radius, z.d.height));
        let via = goal.and_then(|p| {
            let via = self.combat_waypoint(&z, p)?;
            Some(self.escort_approach(&z, tactic, via, p))
        });
        // Notice a flank or an interrupted heal promptly without changing
        // the movement commitment every time the senses are refreshed.
        let urgent = self.time - z.damage_at < 0.55 || tactic == Tactic::Support;
        let interval = if urgent {
            0.10
        } else if observed.is_some() {
            0.18
        } else {
            0.145
        };
        let repath = awareness.next_decision(self.time, interval + self.rand() * 0.07);
        let hold = 0.95 + self.rand() * 1.2;
        let now = self.time;
        let bot = self.bot_mut(target);
        if bot.focus != focus || now >= bot.focus_until {
            bot.focus = focus;
            bot.focus_until = now + 0.95;
        }
        if tactic == Tactic::Patrol {
            bot.patrol_goal = goal
        }
        if tactic != bot.tactic || bot.plan != goal {
            bot.tactic_until = now + hold;
        }
        bot.awareness = awareness;
        bot.watch = watch;
        // A watcher can recognise a distant opponent without engaging.
        // Keep that sighting in awareness for the sweep. Entering range
        // cancels the watch on the next decision, before we arm a shot.
        bot.target = victim.filter(|_| watch.is_none());
        bot.plan = goal;
        bot.tactic = tactic;
        bot.capture = matches!(tactic, Tactic::Capture | Tactic::Defend);
        bot.via = via;
        bot.repath = repath;
        if bot.stuck_time > 0.75 {
            bot.stuck_time = 0.
        }
    }
    pub(crate) fn team_muzzle(&self, z: &Enemy, pos: Vec3, aim: Vec3) -> Vec3 {
        let base = pos + Vec3::Y * (z.hit_height() * 0.65 + 0.12);
        self.shot_origin(z, pos, base, aim)
    }
    fn ranged_windup(z: &Enemy) -> f32 {
        if z.kind == "milho" && z.stance.active() {
            0.028
        } else if z.kind == "arqueiro" {
            z.surge.bow_draw() * (0.42 / 0.49)
        } else {
            0.13 + 0.1 * (z.phase.sin() * 0.5 + 0.5)
        }
    }
    pub(crate) fn team_lead(&self, foe: Target) -> Vec3 {
        self.target_body(foe) + self.target_velocity(foe).clamp_length_max(8.) * TEAM_LEAD_SECONDS
    }
    // Evaluate the same intercept for each candidate firing spot, for
    // facing and for commitment. A clear view of the target alone does
    // not guarantee the projectile will clear a moving teammate.
    pub(crate) fn team_aim(&self, z: &Enemy, pos: Vec3, foe: Target) -> Vec3 {
        let point = self.team_lead(foe);
        if !z.awareness.has_visual {
            return point;
        }
        // A gunner who has watched a crossing can allow for part of the
        // wind-up. Aim is still locked at commitment, so a dodge can work.
        let level = self.rival_level(z.ally);
        let bow = z.kind == "arqueiro";
        let anticipation = if (level > 0 || bow)
            && z.awareness.contact == Some(foe)
            && self.time - z.awareness.react_at >= 0.12
            && melee(&z.kind).is_none()
        {
            let remaining = (Self::ranged_windup(z) - TEAM_LEAD_SECONDS).max(0.);
            if bow {
                // Drawing takes longer than an ordinary wind-up. Even a
                // neutral archer can lead a steady crossing, never a dodge.
                remaining * [0.72, 0.82, 0.9][level]
            } else {
                remaining.min(0.16) * [0., 0.46, 0.85][level]
            }
        } else {
            0.
        };
        let flight = if targeting::projectile_weapon(&z.kind) {
            (point.distance(pos) / targeting::projectile_spec(&z.kind).speed).min(0.56)
        } else if anticipation > 0. {
            0.
        } else {
            return point;
        };
        let velocity = flat(self.target_velocity(foe)).clamp_length_max(8.);
        let predicted = point + velocity * (flight + anticipation);
        if !visible_segment(&self.world.obstacles, point, predicted, 0.03) {
            return point;
        }
        // A barrel stays at the impact point during its fuse. Against a
        // steady crossing, land it on the visible path, leaving room to dodge.
        if self.mode == "escolta"
            && z.kind == "bomba"
            && z.awareness.contact == Some(foe)
            && self.time - z.awareness.react_at >= 0.12
            && velocity
                .cross(flat(point - pos).normalize_or_zero())
                .length()
                > 3.
        {
            let ahead =
                predicted + (velocity * 0.35).clamp_length_max(techniques::PRIMARY_BARREL_RADIUS);
            let floor = self.surface(ahead) + Vec3::Y * targeting::projectile_spec(&z.kind).size;
            if (floor.y - self.target_pos(foe).y).abs() < 0.65
                && visible_segment(&self.world.obstacles, predicted, ahead, 0.03)
                && self.team_lane_clear(z, pos, floor)
                && !self.friendly_in_lane(z, pos, floor)
            {
                return floor;
            }
        }
        predicted
    }

    pub(crate) fn team_shot_clear(&self, z: &Enemy, pos: Vec3, foe: Target, aim: Vec3) -> bool {
        match foe {
            Target::Defense(id) => self.defense_clear(self.team_muzzle(z, pos, aim), id),
            _ => self.team_lane_clear(z, pos, aim),
        }
    }
    pub(crate) fn team_lane_clear(&self, z: &Enemy, pos: Vec3, aim: Vec3) -> bool {
        let clearance = if targeting::projectile_weapon(&z.kind) {
            targeting::projectile_spec(&z.kind).size * 0.55
        } else {
            0.025
        };
        visible_segment(
            &self.world.obstacles,
            self.team_muzzle(z, pos, aim),
            aim,
            clearance,
        )
    }
    pub(crate) fn team_firing_point(&self, z: &Enemy, pos: Vec3, foe: Target) -> Option<Vec3> {
        if melee(&z.kind).is_some() {
            let from = pos + (z.center() - z.pos);
            let body = self.target_body(foe);
            return self.melee_path_clear(from, foe, body).then_some(body);
        }
        let aim = self.team_aim(z, pos, foe);
        if self.team_shot_clear(z, pos, foe, aim) {
            return Some(aim);
        }
        // Keep the same lead. Only change elevation before committing to a shot.
        let head = aim + (self.target_eye(foe)? - self.target_body(foe));
        self.team_shot_clear(z, pos, foe, head).then_some(head)
    }
    // Preferred distance drives movement. Under fire a gunner can also
    // answer a *visible* attacker across the street, at its real falloff.
    // A sound or an impact alone never supplies a firing target.
    pub(crate) fn firing_reach(&self, z: &Enemy, foe: Target) -> f32 {
        let normal = z.d.range;
        if normal < 12.
            || melee(&z.kind).is_some()
            || matches!(z.kind.as_str(), "pimenta" | "roqueiro")
        {
            return normal;
        }
        let contesting = self.rival_level(z.ally) == 2
            && z.awareness.contact == Some(foe)
            && z.awareness.observed(self.time).is_some()
            && self.on_objective(foe);
        let returning_fire = z.awareness.incoming(self.time).is_some_and(|cue| {
            flat(cue - z.pos)
                .normalize_or_zero()
                .dot(flat(self.target_pos(foe) - z.pos).normalize_or_zero())
                >= 0.8
        });
        if !self.retaking(z) && !contesting && !returning_fire {
            return normal;
        }
        let id = ballistics::profile(&z.kind, z.form == 1);
        (normal + 10.)
            .min(COMBAT_VISION_RANGE)
            .min(ballistics::range(id).limit)
            .max(normal)
    }
    // The caller has already perceived the foe. A low obstacle can leave
    // the eye clear while blocking the weapon, so check the actual muzzle.
    pub(crate) fn team_engagement_lane(&self, z: &Enemy, foe: Target) -> bool {
        if dist(z.pos, self.target_pos(foe)) > self.firing_reach(z, foe) {
            return false;
        }
        self.team_firing_point(z, z.pos, foe)
            .is_some_and(|aim| !self.friendly_in_lane(z, z.pos, aim))
    }
    // A gunner can return fire until the muzzle passes behind the wall.
    // The destination is supposed to be out of sight of the pursuer.
    fn team_withdrawal_fire(&self, z: &Enemy, foe: Target) -> bool {
        if melee(&z.kind).is_some()
            || !matches!(z.tactic, Tactic::Cover | Tactic::Retreat)
            || self.hazard_at(z.pos, z.d.radius, z.ally)
            || !self.sees(z, foe, COMBAT_VISION_RANGE)
            || !self.team_engagement_lane(z, foe)
        {
            return false;
        }
        let Some(goal) = z.plan else { return false };
        let threat = self.target_pos(foe);
        let close = dist(z.pos, threat) < 3.0;
        let critical = z.hp < z.hp_max * 0.18;
        let turning_away = z.heading_error(threat - z.pos).abs() > 0.95;
        // Finish a prepared shot. At knife range, under critical pressure
        // or on a long sprint, only take shots that are already lined up.
        if z.wind > 0. {
            return true;
        }
        if close || critical || dist(z.pos, goal) > 7.5 {
            return z.cd <= 0.12 && !turning_away;
        }
        z.cd < 0.75 && (!turning_away || dist(z.pos, goal) < 2.4)
    }
    pub(crate) fn shot_spread(z: &Enemy, distance: f32, movement: f32) -> (f32, bool) {
        let profile = ballistics::profile(&z.kind, z.form == 1);
        let precision = matches!(profile, "bambu" | "mergulhador" | "arqueiro" | "rebite");
        let accuracy = if precision { 0.012 } else { 0.028 };
        let spread = accuracy + 0.0015 * distance + movement * 0.002 + z.velocity.length() * 0.0015;
        (spread * z.surge.spread(&z.kind, z.form == 1), precision)
    }
    // A teammate several metres ahead still blocks a shot even when there is
    // plenty of space around the shooter. Test from the candidate firing spot.
    pub(crate) fn friendly_in_lane(&self, z: &Enemy, pos: Vec3, aim: Vec3) -> bool {
        // Both cones test each opponent against cover at release. Neither
        // collides with teammates, even if one crosses during the wind-up.
        if matches!(z.kind.as_str(), "roqueiro" | "pimenta") {
            return false;
        }
        let start = self.team_muzzle(z, pos, aim);
        let delta = aim - start;
        let dir = delta.normalize_or_zero();
        let end = delta.length();
        let (spread, _) = Self::shot_spread(z, end, 0.);
        let blocks = |p: Vec3, r, h| {
            // Leave room for natural aim error. Bound the margin so distant
            // squadmates cannot veto a shot from metres outside the line.
            let margin = (start.distance(p) * spread).min(0.38);
            body_distance(start, dir, p, r + margin, h, end).is_finite()
        };
        let friends = if z.ally { &self.allies } else { &self.enemies };
        friends.iter().any(|other| {
            other.id != z.id && other.valid() && blocks(other.pos, other.d.radius, other.hit_height())
        }) || z.ally
            && self.target_alive(Target::Player)
            && blocks(self.player.pos, 0.38, self.target_hit_height(Target::Player))
    }
    /// Offline combat diagnostics reserve the same physical lane as a shot.
    /// Exclude recovery, support weapons, emergency movement and unknown foes.
    #[doc(hidden)]
    pub fn team_ready_lane(&self, z: &Enemy) -> bool {
        if !self.teams
            || !z.valid()
            || melee(&z.kind).is_some()
            || role(&z.kind) == Role::Support
            || (z.cd > 0. && z.wind <= 0.)
            || z.pop_prepare > 0.
            || z.tow_left > 0.
            || z.buried()
            || z.frozen > 0.
            || z.motion.jump.is_some()
            || self.hazard_at(z.pos, z.d.radius, z.ally)
        {
            return false;
        }
        let Some(foe) = z.target.filter(|&foe| {
            z.awareness.contact == Some(foe)
                && z.awareness.observed(self.time).is_some()
                && self.time - z.awareness.seen_at < 0.45
                && self.target_alive(foe)
                && self.target_friendly(foe) != z.ally
        }) else {
            return false;
        };
        if (z.evading(self.time) || z.moving_to_cover()) && !self.team_withdrawal_fire(z, foe) {
            return false;
        }
        let hidden = match foe {
            Target::Player => self.hidden(),
            Target::Ally(_) | Target::Enemy(_) => self.bot(foe).hidden(),
            _ => return false,
        };
        !hidden && self.team_engagement_lane(z, foe)
    }
    pub(crate) fn team_tracer(
        &mut self,
        z: &Enemy,
        a: Vec3,
        b: Vec3,
        precision: bool,
        contact: bool,
    ) {
        let style = match z.kind.as_str() {
            "pimenta" => "fire",
            "bambu" | "orquidea" => z.kind.as_str(),
            "maquinista" if z.form == 1 => "sniper",
            "maquinista" => "scatter",
            "arqueiro" => "arrow",
            "milho" => "kernel",
            "mergulhador" => "harpoon",
            "geada" | "lirio" => "ice",
            "apicultor" => "honey",
            "melancia" | "cebola" | "cuspidor" | "bananeira" | "coco" | "abacaxi" | "cacau"
            | "lavanda" | "maracuja" | "hortela" | "medico" | "cartografo" => z.kind.as_str(),
            "bomba" => "barrel",
            _ if precision => "sniper",
            _ => "seed",
        };
        let color = if z.ally { "#6dffdb" } else { "#ff946a" };
        self.emit(
            "beam",
            Event {
                missed: !contact,
                ..Event::ray(a, b, style, color, Some(z.id))
            },
        );
    }

    pub(crate) fn team_body_contact(
        &self,
        target: Target,
        a: Vec3,
        dir: Vec3,
        limit: f32,
        margin: f32,
    ) -> (f32, Option<Target>) {
        self.body_contact_except(target, a, dir, limit, margin, &[])
    }

    pub(crate) fn body_contact_except(
        &self,
        target: Target,
        a: Vec3,
        dir: Vec3,
        limit: f32,
        margin: f32,
        struck: &[Target],
    ) -> (f32, Option<Target>) {
        let mut nearest = limit;
        let mut hit = None;
        let targets = (0..self.allies.len())
            .map(Target::Ally)
            .chain((0..self.enemies.len()).map(Target::Enemy))
            .chain([Target::Player]);
        for candidate in targets {
            if candidate == target || !self.target_alive(candidate) || struck.contains(&candidate) {
                continue;
            }
            let height = self.target_hit_height(candidate);
            let radius = if candidate == Target::Player {
                0.38
            } else {
                self.bot(candidate).d.radius
            };
            let t = body_distance(
                a,
                dir,
                self.target_pos(candidate),
                radius + margin,
                height,
                nearest,
            );
            if t < nearest {
                nearest = t;
                hit = Some(candidate);
            }
        }
        (nearest, hit)
    }

    fn fire_bot(&mut self, target: Target) {
        let z = self.bot(target).clone();
        if self.sheltered(z.pos, z.ally) || self.artifacts_hold_fire(target) || self.vanguard_locked(z.id) {
            return;
        }
        let Some(foe) = z.shot_target else { return };
        // A swing already in motion lands on whoever is inside its arc
        // at contact, including when the original victim just fell.
        if let Some(m) = melee(&z.kind) {
            self.bot_melee(target, m);
            return;
        }
        if self.target_alive(foe) && self.target_friendly(foe) == z.ally {
            if z.heading_error(self.target_pos(foe) - z.pos).abs() > 0.48
                || !self.give_aid(target, foe)
            {
                let medic = self.bot_mut(target);
                medic.cd = medic.cd.min(0.16);
                medic.shot_target = None;
                medic.repath = 0.;
            }
            return;
        }
        // Resolve a physical shot towards the position acquired when the
        // wind-up began, with imperfect aim. The victim can move or hide.
        let a = self.team_muzzle(&z, z.pos, z.last_aim);
        let delta = z.last_aim - a;
        if !self.target_alive(foe)
            || z.heading_error(z.last_aim - z.pos).abs() > 0.48
            || self.friendly_in_lane(&z, z.pos, z.last_aim)
            || delta.length() < 0.01
            || !self.team_shot_clear(&z, z.pos, foe, z.last_aim)
        {
            // The shot was interrupted before release. Lower the weapon
            // and re-plan instead of consuming a full shot cooldown.
            let bot = self.bot_mut(target);
            bot.repath = 0.;
            bot.cd = bot.cd.min(0.16);
            bot.volley = 0;
            bot.shot_target = None;
            return;
        }
        let distance = delta.length();
        // Once released, finish the shot even if the cue expired during
        // wind-up. Only use the point saved at the start of the animation.
        let reach = (z.d.range * 1.12).max(distance + 0.6);
        let movement = if self.target_alive(foe) && self.sees(&z, foe, COMBAT_VISION_RANGE) {
            self.target_velocity(foe).length()
        } else {
            0.
        };
        let profile = ballistics::profile(&z.kind, z.form == 1);
        let (spread, precision) = Self::shot_spread(&z, distance, movement);
        // Keep the full cone for the friendly-fire safety check.
        let spread = spread * [1., 0.87, 0.75][self.rival_level(z.ally)]
            * if z.gauge.steady > 0. { 0.45 } else { 1. };
        let yaw = delta.x.atan2(-delta.z) + (self.rand() - 0.5) * 2. * spread;
        let pitch = delta.y.atan2(flat(delta).length()) + (self.rand() - 0.5) * 2. * spread;
        let dir = direction(yaw, pitch);
        self.npc_sound(target, "npc_gun", 0.46, Some(a));
        if !z.hidden() {
            self.noise(z.pos, 21., z.ally);
        }
        let bot = self.bot_mut(target);
        bot.attack = 1.;
        bot.spawn_protection = 0.;
        if targeting::projectile_weapon(&z.kind) {
            // Follow the same flight model as the playable weapon. The
            // launch velocity accounts for gravity, never retargets in air.
            let spec = targeting::projectile_spec(&z.kind);
            let flight = distance / spec.speed;
            let v = dir * spec.speed + Vec3::Y * (0.5 * spec.gravity * flight);
            let id = self.id();
            self.launch_projectile(
                Bullet {
                    id,
                    team_owner: Some(z.id),
                    pos: a,
                    source: a,
                    v,
                    kind: z.kind.clone(),
                    splinters: z.kind == "bomba" && z.surge.active(),
                    gravity: spec.gravity,
                    size: spec.size,
                    life: (reach / spec.speed).min(spec.life),
                    damage: z.d.damage,
                    enemy: !z.ally,
                    ..Default::default()
                },
                z.id,
            );
            return;
        }
        if z.kind == "bambu" && z.bonus_time > 0. {
            bot.wind_shots = (bot.wind_shots + 1) % 3;
            if bot.wind_shots == 0 {
                self.bot_windblade(target, &z, a, dir, reach);
                return;
            }
        }
        if z.kind == "roqueiro" {
            bot.volley = (bot.volley + 1) % 3;
            let accent = bot.volley == 0;
            self.chord(target, a, dir, z.d.damage, accent);
            return;
        }
        if z.kind == "pimenta" {
            self.bot_flame(target, a, dir, z.d.range * 1.12, z.d.damage);
            return;
        }
        let limit = wall_distance(&self.world.obstacles, a, dir, reach, 0.);
        let (nearest, hit) = self.team_body_contact(target, a, dir, limit, 0.);
        let block = self.shot_block(a, dir, nearest, 0., z.ally);
        let (nearest, hit) = block.map_or((nearest, hit), |(d,_)|(d, None));
        let b = a + dir * nearest;
        let hit_wall = hit.is_none() && nearest < reach - 0.001;
        self.team_tracer(&z, a, b, precision, hit.is_some() || hit_wall);
        let popcorn = z.kind == "milho" && !z.stance.active();
        let bot = self.bot_mut(target);
        if (bot.armored() || popcorn) && bot.volley < 2 {
            // Continue the burst along the original aim. Each grain still
            // checks the wall and the target's actual position at release.
            bot.volley += 1;
            bot.wind = if popcorn {
                0.069 * z.surge.interval(&z.kind, false)
            } else {
                0.088
            };
        }
        if let Some((d, object)) = block {
            self.hit_block(object, z.d.damage * ballistics::falloff(profile,d), z.ally, a);
        } else if hit_wall {
            self.hit_cover(
                b,
                0.,
                z.d.damage * ballistics::falloff(profile, nearest),
                z.ally,
            );
        }
        let hit = hit.filter(|&victim| {
            self.target_friendly(victim) != z.ally && !self.catch_round(victim, Some(z.id), a, &z.kind)
        });
        if let Some(hit) = hit {
            let damage = z.d.damage * ballistics::falloff(profile, nearest);
            let boiler = z.kind == "maquinista" && !matches!(hit, Target::Core | Target::Defense(_));
            let before = self.target_health(hit).0;
            self.weapon_damage(target, hit, damage, z.pos);
            if z.kind == "orquidea" && self.target_health(hit).0 < before {
                self.arc(target, hit, damage);
            }
            if boiler && self.target_health(hit).0 < before {
                let gauge = &mut self.bot_mut(target).gauge;
                gauge.begin_round();
                gauge.confirm_round();
            }
        }
        // Match the player's contact order, even if the hive took the seed.
        if z.kind == "abacaxi" {
            self.crown_volley(target, a, dir);
        }
        if popcorn && z.volley == 2 && (hit.is_some() || hit_wall) {
            let damage = z.d.damage * 0.67 * ballistics::falloff(profile, nearest);
            self.bot_popcorn(target, b - dir * 0.02, damage, hit);
        }
    }
    fn bot_popcorn(&mut self, actor: Target, pos: Vec3, damage: f32, direct_hit: Option<Target>) {
        let radius = MILHO_SPLASH
            * if self.bot(actor).bonus_time > 0. {
                1.15
            } else {
                1.
            };
        self.bot_splash(actor, pos, damage, direct_hit, radius, "#ffe153");
    }

    // Only a real impact can splash. An opponent already hit by the
    // projectile is excluded, and every other body needs a clear segment.
    pub(crate) fn bot_splash(
        &mut self,
        actor: Target,
        pos: Vec3,
        damage: f32,
        direct_hit: Option<Target>,
        radius: f32,
        color: &str,
    ) {
        let ally = self.target_friendly(actor);
        self.emit(
            "explosion",
            Event {
                pos,
                r: radius,
                color: color.into(),
                ..Default::default()
            },
        );
        if self.result_left > 0. {
            return;
        }
        if direct_hit.is_none() {
            self.blast_cover(pos, radius, damage, ally);
        }
        for victim in self.team_targets(!ally) {
            if self.result_left > 0. {
                break;
            }
            if direct_hit == Some(victim) || !self.target_alive(victim) || self.protected(victim) {
                continue;
            }
            let body = self.target_pos(victim);
            let height = self.target_hit_height(victim);
            let width = if victim == Target::Player {
                0.38
            } else {
                self.bot(victim).d.radius
            };
            let distance = pos.distance(body + Vec3::Y * (pos.y - body.y).clamp(0., height));
            if distance <= radius + width
                && self.between(pos, self.target_body(victim))
                && self.shield_crossing(pos, self.target_body(victim), ally).is_none()
            {
                self.weapon_damage(
                    actor,
                    victim,
                    damage * ballistics::blast_scale(distance, radius),
                    pos,
                );
            }
        }
    }
    fn bot_flame(&mut self, actor: Target, eye: Vec3, dir: Vec3, reach: f32, damage: f32) {
        let ally = self.target_friendly(actor);
        let distance = wall_distance(&self.world.obstacles, eye, dir, reach, 0.);
        let end = eye + dir * distance;
        const HALF_ANGLE: f32 = 0.226;
        self.orchard_ignite(actor, eye, dir, reach, HALF_ANGLE);
        self.emit(
            "beam",
            Event {
                value: HALF_ANGLE,
                r: reach,
                ..Event::ray(eye, end, "fire", "#ff8b26", Some(self.actor_id(actor)))
            },
        );
        if distance < reach - 0.001 {
            self.hit_cover(
                end,
                0.,
                damage * ballistics::falloff("pimenta", distance),
                ally,
            );
        }
        for victim in self.team_targets(!ally) {
            if !self.target_alive(victim) || self.protected(victim) {
                continue;
            }
            let radius = if victim == Target::Player {
                0.38
            } else {
                self.bot(victim).d.radius
            };
            let Some(point) = self.exposed_part(victim, |point| {
                let offset = point - eye;
                let gap = offset.length();
                (0.01..=reach).contains(&gap)
                    && offset.dot(dir) / gap >= (HALF_ANGLE + (radius / gap).min(1.)).cos()
                    && visible_segment(&self.world.obstacles, eye, point, 0.015)
            }) else {
                continue;
            };
            self.weapon_damage(
                actor,
                victim,
                damage * ballistics::falloff("pimenta", point.distance(eye)),
                eye,
            );
        }
    }
    pub(crate) fn target_friendly(&self, target: Target) -> bool {
        if let Target::Defense(id) = target {
            return self.defense(id).is_some_and(|d| d.friendly);
        }
        matches!(target, Target::Player | Target::Ally(_) | Target::Core)
    }
    pub(crate) fn bot_damage(&mut self, foe: Target, damage: f32, pos: Vec3, ally: bool) {
        if self.over.is_some()
            || self.result_left > 0.
            || !self.target_alive(foe)
            || self.target_friendly(foe) == ally
        {
            return;
        }
        if self.is_partner(foe) {
            self.harm_partner(foe, damage, pos, false);
            return;
        }
        match foe {
            Target::Player => self.harm(foe, damage, pos, false),
            Target::Enemy(i) => {
                self.hit_from(i, damage, false, "bot", Some(pos));
            }
            Target::Ally(i) => {
                if self.sheltered(self.allies[i].pos, true) {
                    return;
                }
                let scale = if self.symmetric_bots() {
                    1.
                } else {
                    self.d.damage.max(1.)
                };
                let a = &mut self.allies[i];
                if a.spawn_protection > 0. {
                    return;
                }
                let armored = a.armored();
                if armored {
                    a.gauge.absorb(pos, a.pos, Vec3::new(a.angle.sin(), 0., a.angle.cos()), damage * scale);
                }
                // In co-op on Easy, only human players get the extra damage reduction.
                let damage = damage
                    * a.surge.received(&a.kind)
                    * a.stance.received(&a.kind)
                    * pop_received(&a.kind, a.pop_prepare)
                    * (if armored { forms::SHELL_DAMAGE } else { 1. })
                    * scale
                    * if a.marked > 0. { 1.22 } else { 1. };
                let damage = self.orchard_absorb(foe, damage);
                let a = &mut self.allies[i];
                let shield_before = a.shield;
                let absorb = a.shield.min(damage);
                a.shield -= absorb;
                a.hp = (a.hp - damage + absorb).max(0.);
                a.hit = 0.145;
                a.show_hp = 1.35;
                a.damage_at = self.time;
                if damage > absorb {
                    a.react_to_hit(self.time);
                }
                if a.hp <= 0. {
                    let color = &a.hero.unwrap().color;
                    let b = a.center();
                    self.allies[i].respawn_wait = self.respawn_delay(true);
                    self.elimination(false);
                    self.burst(b, 9, color);
                } else if armored {
                    self.credit_block(foe, damage - absorb, Some(pos));
                }
                self.score_shield_absorbed(foe, shield_before, absorb);
            }
            Target::Defense(id) => self.damage_defense(id, damage),
            Target::Core => {}
        }
    }
    fn move_bot(&mut self, target: Target, dt: f32) {
        let mut z = self.bot(target).clone();
        let Some(goal) = z.plan else { return };
        if z.frozen > 0. {
            return;
        }
        let contact = z.target.filter(|&foe| {
            self.time >= z.awareness.react_at && self.sees(&z, foe, COMBAT_VISION_RANGE)
        });
        // Visibility already checked the eye, field of view and the
        // obstacle segment. The weapon's reach is a separate distance gate.
        let aim =
            contact.filter(|&foe| dist(z.pos, self.target_pos(foe)) <= self.firing_reach(&z, foe));
        // A slow swing can turn with the same visible opponent during
        // preparation. Commit the final 100 ms so a late sidestep works.
        let tracking = contact.filter(|&foe| {
            self.mode == "escolta"
                && z.wind > 0.10
                && melee(&z.kind).is_some()
                && Some(foe) == z.shot_target
                && !matches!(foe, Target::Defense(_) | Target::Core)
                // A decoy stores the owner as the shot target. Keep the
                // committed point instead of turning toward the real hero.
                && !self.artifacts.ghosts.iter().any(|g| g.life > 0. && g.owner == self.actor_id(foe))
                && self.melee_path_clear(z.center(), foe, self.target_body(foe))
        });
        if let Some(foe) = tracking {
            z.last_aim = self.target_body(foe);
            self.bot_mut(target).last_aim = z.last_aim;
        }
        let flame_pressure = z.kind == "pimenta"
            && z.tactic == Tactic::Attack
            && z.via.is_none()
            && aim.is_some()
            && z.hp >= z.hp_max * 0.50
            && !z.evading(self.time)
            && (z.surge.charge >= 100. || z.surge.active());
        // Track a crossing target between plans, without cutting a waypoint,
        // abandoning a flank or tracking it through cover.
        let toward = match (z.via, z.tactic, contact) {
            (Some(via), _, _) => via,
            (
                None,
                Tactic::Attack,
                Some(foe @ (Target::Player | Target::Enemy(_) | Target::Ally(_))),
            ) => self.target_pos(foe),
            _ => goal,
        };
        let gap = dist(z.pos, toward);
        let stop = if z.via.is_some() {
            crate::space::WAYPOINT_REACH
        } else {
            match z.tactic {
                Tactic::Attack if melee(&z.kind).is_some() => z.d.range * 0.90,
                Tactic::Attack if flame_pressure => {
                    // Close into Brasa viva's radius without initiating a
                    // needless withdrawal at our usual point-blank limit.
                    (surge("pimenta").radius - 0.24).max(close_firing_distance(&z) + 0.18)
                }
                Tactic::Attack => {
                    let usual = z.d.range
                        * if z.focus == Focus::Hold {
                            0.78
                        } else if role_front(&z.kind) {
                            0.50
                        } else if z.focus == Focus::Advance {
                            0.57
                        } else if role_flank(&z.kind) {
                            0.47
                        } else {
                            0.70
                        };
                    // Leave braking room before the spacing planner would
                    // choose a withdrawal. Both decisions share its limit.
                    let spacing = self.pace_bias(&z, &z.awareness, contact);
                    let floor = close_firing_distance(&z) + 0.65;
                    let adjusted = (usual + spacing).max(floor);
                    #[cfg(test)]
                    if (gap > adjusted) != (gap > usual.max(floor)) {
                        self.bot_mut(target).motion.spacing_change =
                            Some((self.time, gap > adjusted));
                    }
                    adjusted
                }
                Tactic::Capture | Tactic::Defend if self.mode == "escolta" => {
                    // The final step toward a swing is shorter than normal
                    // braking distance. Stop as soon as the swing can land.
                    if melee(&z.kind).is_some()
                        && self.contesting_cart(&z)
                        && contact.is_some_and(|t| {
                            aim.is_none() && dist(goal, self.target_pos(t)) <= z.d.range
                        })
                    {
                        0.03
                    } else {
                        0.63
                    }
                }
                Tactic::Capture | Tactic::Defend
                    if self.mode == "dominio"
                        && gap <= 1.35
                        && self.mission.zones.iter().any(|zone| {
                            dist(goal, zone.pos) <= 3.25
                                && !self.at_zone(z.pos, z.d.height, zone.pos)
                        }) =>
                {
                    0.1
                }
                Tactic::Capture | Tactic::Defend => 1.35,
                // A clear shot from the end of a sidestep may still be
                // blocked at the usual braking distance.
                Tactic::Flank
                    if gap < 1.1
                        && melee(&z.kind).is_none()
                        && aim.is_some_and(|foe| !self.team_engagement_lane(&z, foe)) =>
                {
                    0.10
                }
                Tactic::Support => 1.1,
                Tactic::Cover | Tactic::Retreat => 0.45,
                _ => 0.75,
            }
        };
        let mut delta = if gap > stop {
            flat(toward - z.pos).normalize_or_zero()
        } else {
            Vec3::ZERO
        };
        // At the edge of the ring, leave room to brake before the blow
        // lands. Stopping on the first frame in reach is already too late.
        if self.mode == "escolta"
            && matches!(z.tactic, Tactic::Capture | Tactic::Defend)
            && melee(&z.kind).is_some()
            && z.via.is_none()
            && gap < 1.5
            && dist(goal, self.mission.cart.pos) > ESCORT_RADIUS - 0.3
            && self.last_escort(&z)
        {
            let coast = z.velocity.dot(delta).max(0.) * 0.09;
            delta *= ((gap - coast) * 1.8).clamp(0., 1.);
        }
        if z.via.is_none() && z.tactic == Tactic::Attack {
            if let Some(foe) = aim {
                let threat = self.target_pos(foe);
                if melee(&z.kind).is_some() && !matches!(foe, Target::Defense(_)) {
                    let mut point = if z.wind > 0. { z.last_aim } else { threat };
                    if tracking == Some(foe) {
                        // Brake against the closing distance. A target running
                        // away should not trigger a backwards recovery step.
                        let toward = flat(point - z.pos).normalize_or_zero();
                        let retreat = self.target_velocity(foe).dot(toward).max(0.);
                        point += toward * (retreat * z.wind).min(0.75);
                    }
                    delta = z.close_approach(point, self.time);
                } else {
                    delta *= ((gap - stop) / 0.65).clamp(0., 1.);
                    let vec = flat(threat - z.pos).normalize_or_zero();
                    let side = Vec3::new(vec.z, 0., -vec.x);
                    let dodge = (self.time * 1.28 + z.phase).sin();
                    // At firing distance the normal sway pauses on every
                    // reversal. Under fire keep stepping, using the free
                    // shoulder when a wall blocks the preferred side.
                    let pressed = self.time - z.damage_at < 1. && gap <= stop;
                    let step = side * dodge.signum();
                    if pressed || dodge.abs() > 0.35 {
                        let open = |dir| self.world.can_stand(z.pos + dir * 1.25, z.d.radius);
                        if open(step) {
                            let effort = if pressed { dodge.abs().max(0.6) } else { dodge.abs() };
                            delta += step * effort * 0.7;
                        } else if pressed && open(-step) {
                            delta -= step * 0.48;
                        }
                    }
                    if dist(z.pos, threat) < stop * 0.56 && !role_front(&z.kind) {
                        delta -= vec * 0.85;
                    }
                }
            }
        }
        delta = self.adjust_team_step(&mut z, delta, goal);
        self.bot_mut(target).motion.passing = z.motion.passing;
        let open_lane = (z.via.is_some() || z.tactic == Tactic::Investigate)
            && matches!(
                z.tactic,
                Tactic::Flank | Tactic::Capture | Tactic::Investigate
            )
            && melee(&z.kind).is_none()
            && aim.is_some_and(|foe| self.team_engagement_lane(&z, foe));
        let treating = z
            .shot_target
            .filter(|&t| z.wind > 0. && self.target_alive(t) && self.target_friendly(t) == z.ally);
        let aid = treating.or_else(|| self.bot_aid_target(target, aim));
        let retreat_fire =
            aid.is_none() && aim.is_some_and(|foe| self.team_withdrawal_fire(&z, foe));
        let aim = aid.or(aim);
        // Only remember the shell's visible point. Never steer to the hidden
        // owner. Resolve the shot against the live world after the wind-up.
        let prop = if aid.is_some() || z.buried() || z.wind > 0. { None }
            else if !self.artifacts.ghosts.is_empty() {
                self.artifact_decoy(target).and_then(|(id, at)| {
                    if dist(z.pos, at) > z.d.range { return None; }
                    let g = self.artifacts.ghosts.iter().find(|g| g.id == id)?;
                    self.source_actor(g.owner, g.friendly).map(|owner| (owner, at))
                })
            } else { None };
        // A brawler can strike on the way to shelter if the pursuer is
        // already in its forward arc. Never turn around or give chase here.
        let counter = melee(&z.kind).is_some()
            && z.cd <= 0.
            && z.hp > z.hp_max * 0.32
            && aim.is_some_and(|t| z.heading_error(self.target_pos(t) - z.pos).abs() < 0.49);
        let effort = delta.length().min(1.);
        let strafe = aim.is_some()
            && (z.via.is_none() || open_lane)
            && (matches!(z.tactic, Tactic::Flank | Tactic::Capture)
                || open_lane && z.tactic == Tactic::Investigate)
            && !z.evading(self.time);
        let traveling = aim.is_none()
            && gap > 2.5
            && (z.tactic == Tactic::Patrol && z.pos.x.abs() > 15.
                || matches!(z.tactic, Tactic::Defend | Tactic::Support));
        let glance = z.awareness.incoming(self.time).filter(|_| {
            z.hp > z.hp_max * 0.35
                && melee(&z.kind).is_none()
                && !self.hazard_at(z.pos, z.d.radius, z.ally)
                && (aim.is_some() || self.time - z.damage_at < 0.85)
        });
        let screening = self.retaking(&z)
            && aim.is_some()
            && melee(&z.kind).is_none()
            && (!z.moving_to_cover() || retreat_fire)
            && !z.evading(self.time);
        let rushing = aid.is_none()
            && !screening
            && glance.is_none()
            && !counter
            && !retreat_fire
            && (z.evading(self.time)
                || traveling
                || !strafe
                    && matches!(
                        z.tactic,
                        Tactic::Retreat
                            | Tactic::Cover
                            | Tactic::Flank
                            | Tactic::Capture
                            | Tactic::Investigate
                    )
                    && gap > 1.1);
        let gliding = z.kind == "orquidea" && z.bonus_time > 0. && z.motion.jump.is_some();
        let face = if let Some(jump) = z.motion.jump.filter(|_| !gliding) {
            jump.heading()
        } else if let Some(patient) = treating {
            flat(self.target_pos(patient) - z.pos)
        } else if z.wind > 0. {
            flat(z.last_aim - z.pos)
        } else if let Some((_, point)) = prop {
            flat(point - z.pos)
        } else if rushing && !gliding && z.tactic != Tactic::Attack && effort > 0.1 {
            delta
        } else if let Some(foe) = aim {
            if aid.is_none()
                && (targeting::projectile_weapon(&z.kind)
                    || self.rival_level(z.ally) > 0 && melee(&z.kind).is_none())
            {
                flat(self.team_aim(&z, z.pos, foe) - z.pos)
            } else {
                flat(self.target_pos(foe) - z.pos)
            }
        } else if let Some(foe) = contact.filter(|_| effort <= 0.1) {
            flat(self.target_pos(foe) - z.pos)
        } else if let Some(source) =
            glance.or_else(|| z.awareness.incoming(self.time).filter(|_| effort <= 0.1))
        {
            flat(source - z.pos)
        } else if effort > 0.1 {
            delta
        } else {
            self.guard_view(&z, goal)
        };
        let turn = z.heading_error(face);
        let turn_speed = 5.2 + z.phase.sin() * 0.8;
        let angle = z.angle + turn.clamp(-turn_speed * dt, turn_speed * dt);
        let boost = if z.speed_up > 0. || z.kind == "pitaya" && z.bonus_time > 0. {
            1.35
        } else {
            1.
        };
        // Cross open ground and leave hazards at normal travel speed.
        // The tactical window lets a fighter stop strafing, not outrun a player.
        let escaping =
            rushing && z.tactic == Tactic::Retreat && self.hazard_at(z.pos, z.d.radius, z.ally);
        let run = escaping || (aim.is_none() && aid.is_none() && self.crossing_run(&z, delta));
        if run && self.time >= z.motion.sprint_after {
            let now = self.time;
            let motion = &mut self.bot_mut(target).motion;
            motion.sprint_until = now + 1.12;
            motion.sprint_after = now + 3.8;
        }
        let sprint = run && self.bot(target).motion.sprint_until > self.time;
        // Cross the last exposed metres at a forward run instead of
        // walking at firing pace. Brake before the first swing.
        let closing = z.tactic == Tactic::Attack
            && contact.is_some()
            && aim.is_none()
            && z.via.is_none()
            && melee(&z.kind).is_some()
            && gap <= z.d.range + 7.
            && z.wind <= 0.
            && z.hp >= z.hp_max * 0.4
            && !z.evading(self.time)
            && z.heading_error(delta).abs() < 0.55;
        let speed = if z.buried() {
            z.hero.unwrap().speed * forms::TUNNEL_SPEED * 0.84
        } else {
            z.hero.unwrap().speed
                * z.travel_pace()
                * z.surge.speed(&z.kind, z.armored())
                * (if z.armored() { forms::SHELL_SPEED } else { 1. })
                * (if rushing || sprint || closing {
                    0.84
                } else {
                    0.60
                })
                * self.approach_pace(&z)
                * boost
                * (if z.slow > 0. { 0.49 } else { 1. })
                * (if z.ally && !self.symmetric_bots() {
                    1.
                } else {
                    self.d.speed
                })
                * (if z.wind > 0. { 0.7 } else { 1. })
        };
        let desired_velocity = if delta.length() > 0.01 {
            delta.normalize_or_zero() * speed * effort
        } else {
            Vec3::ZERO
        };
        self.bot_mut(target).angle = angle;
        if z.stance.active() {
            self.bot_mut(target).velocity = Vec3::ZERO;
        } else {
            self.travel(target, desired_velocity, speed, rushing || sprint || closing, dt);
        }
        let new_pos = self.bot(target).pos;
        if z.wind > 0.
            || z.cd > 0.
            || self.sheltered(new_pos, z.ally)
            || self.artifacts_hold_fire(target)
            || self.sharing_mint_root(&z, aid, contact)
        {
            return;
        }
        let aim = prop.map(|(who,_)| who).or(aim);
        let last_aim = aim.and_then(|a| {
            if let Some((_, point)) = prop {
                self.team_shot_clear(&z, new_pos, a, point).then_some(point)
            } else if aid.is_some() {
                Some(self.target_body(a))
            } else {
                self.team_firing_point(&z, new_pos, a)
            }
        });
        let blocked = aim.zip(last_aim).is_some_and(|(foe, point)| {
            self.target_friendly(foe) != z.ally
                && melee(&z.kind).is_none()
                && self.friendly_in_lane(&z, new_pos, point)
        });
        {
            let bot = self.bot_mut(target);
            if let (Some(foe), Some(last_aim)) = (aim, last_aim) {
                if !bot.buried()
                    && !blocked
                    && bot.cd <= 0.
                    && bot.wind <= 0.
                    && (!bot.moving_to_cover() || counter || retreat_fire)
                    && (bot.motion.jump.is_none() || gliding)
                    && bot.heading_error(last_aim - bot.pos).abs() < 0.35
                {
                    bot.d.windup = if let Some(m) = melee(&bot.kind) {
                        bot.begin_melee(m)
                    } else {
                        if bot.kind != "roqueiro" {
                            bot.volley = 0;
                        }
                        Self::ranged_windup(bot)
                    };
                    bot.wind = bot.d.windup;
                    bot.last_aim = last_aim;
                    bot.shot_target = Some(foe);
                }
            }
        }
    }
    pub(crate) fn advance_tow(&mut self, target: Target, dt: f32) -> bool {
        let a = self.bot(target);
        if let Some(end) = a.tow_target {
            let from = a.pos;
            let step = a.tide.step(from, a.tow_left, dt);
            let blocked = !self.tide_step_clear(target, from, step, a.tide.anchor());
            let done = blocked || self.tow_bot(target, step, dt)
                || dist(self.bot(target).pos, end) < 0.06;
            let a = self.bot_mut(target);
            a.tow_left = (a.tow_left - dt).max(0.);
            if done || a.tow_left <= 0. {
                a.tow_target = None;
                a.tow_left = 0.;
                a.cd = a.cd.max(0.12);
                a.repath = 0.;
            }
            return a.frozen <= 0.;
        }
        false
    }

    pub(crate) fn respawn_player(&mut self, dt: f32) {
        if self.player.down > 0. {
            // update_player is suspended here. Let the hit and frost overlays
            // dissipate instead of painting the entire waiting period red.
            countdown(&mut [&mut self.player.hurt, &mut self.player.slow], dt);
            self.player.down -= dt;
            if self.player.down <= 0. {
                self.revive()
            }
        }
    }
    pub(crate) fn update_teams(&mut self, dt: f32) {
        self.respawn_player(dt);
        self.coordinate_retakes();
        #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
        self.advance_cast(dt);
        let targets: Vec<_> = (0..self.allies.len())
            .map(Target::Ally)
            .chain((0..self.enemies.len()).map(Target::Enemy))
            .collect();
        for target in targets {
            if self.over.is_some() {
                return;
            }
            if self.is_partner(target) {
                // No AI decisions, passive healing, extra cooldown ticks or bot respawns.
                if let Target::Enemy(i) = target {
                    if self.enemies[i].hp > 0. {
                        self.tick_burn(i, dt);
                    }
                }
                continue;
            }
            let now = self.time;
            let a = self.bot_mut(target);
            if a.hp <= 0. {
                a.pop_prepare = 0.;
                a.stance = Stance::default();
                a.tow_target = None;
                a.tow_left = 0.;
                a.death += dt;
                if a.death >= a.respawn_wait {
                    self.place_bot(target, false)
                }
                continue;
            }
            self.tick_surge(target, dt);
            if self.over.is_some() {
                return;
            }
            let a = self.bot_mut(target);
            let underground = a.buried();
            countdown(
                &mut [
                    &mut a.cd,
                    &mut a.combo_cd,
                    &mut a.repath,
                    &mut a.frozen,
                    &mut a.slow,
                    &mut a.poison,
                    &mut a.speed_up,
                    &mut a.hit,
                    &mut a.show_hp,
                    &mut a.spawn_protection,
                    &mut a.shield_time,
                    &mut a.bonus_time,
                    &mut a.ice_guard,
                    &mut a.ability,
                    &mut a.marked,
                ],
                dt,
            );
            a.attack = (a.attack - dt * 4.).max(0.);
            a.special = (a.special - dt * BOT_GESTURE_DECAY).max(0.);
            if a.shield_time <= 0. {
                a.shield = 0.;
            }
            if now - a.damage_at > 7. && a.hp < a.hp_max {
                a.hp = (a.hp + 2.6 * dt).min(a.hp_max);
            }
            if let Target::Enemy(i) = target {
                self.tick_burn(i, dt);
            }
            let a = self.bot_mut(target);
            if a.hp <= 0. {
                continue;
            }
            if self.vanguard_locked(self.bot(target).id) {
                self.freeze_movement(target, dt);
                continue;
            }
            self.update_bot_stance(target, dt);
            if self.bot(target).kind == "dioneia" && self.bot(target).stance.active() {
                self.freeze_movement(target, dt);
                continue;
            }
            if self.tick_bot_pop(target, dt) {
                self.freeze_movement(target, dt);
                continue;
            }
            if self.advance_tow(target, dt) {
                continue;
            }
            let a = self.bot_mut(target);
            if a.frozen > 0. {
                self.freeze_movement(target, dt);
                continue;
            }
            if a.wind > 0. {
                a.wind -= dt;
                if a.wind <= 0. {
                    a.wind = 0.;
                    // Reload downtime is folded into bot cadence. Bow draw is a wind-up.
                    let recovery = match a.kind.as_str() {
                        "bomba" if a.surge.active() => 0.91,
                        _ => 1.,
                    };
                    let interval = if a.kind == "milho" && a.stance.active() {
                        bastion::KERNEL_INTERVAL
                    } else {
                        a.cadence
                    };
                    a.cd = interval
                        * recovery
                        * a.surge.interval(&a.kind, a.form == 1)
                        * if a.bonus_time > 0. && a.kind == "bambu" {
                            0.5
                        } else if a.speed_up > 0. {
                            TEAM_BOOST_INTERVAL
                        } else {
                            1.
                        };
                    self.fire_bot(target);
                    if self.over.is_some() {
                        return;
                    }
                }
            }
            let a = self.bot(target);
            // A directed take owns movement and triggers. Cooldowns, impacts,
            // attack timing, collisions and scoring still run on real ticks.
            #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
            if a.motion.film.is_some() {
                continue;
            }
            if a.repath <= 0. || a.target.is_some_and(|t| !self.target_alive(t)) {
                self.decide_bot(target)
            }
            let a = self.bot(target);
            // Give Pavio Curto's ready special a chance before movement
            // starts another primary attack. A pending shot always finishes.
            if a.kind == "bomba"
                && a.ability <= 0.
                && a.cd <= 0.
                && a.wind <= 0.
                && a.attack <= 0.
                && !self.sheltered(a.pos, a.ally)
            {
                self.maybe_bot_power(target);
            }
            self.move_bot(target, dt);
            self.lay_trail(target);
            if self.bot(target).kind == "orquidea" {
                let a = self.bot_mut(target);
                if a.grounded() {
                    a.bonus_time = 0.;
                    a.glide = 0.;
                } else if a.velocity.y <= 0. && a.motion.jump.is_some() {
                    a.glide = (a.glide + dt * 5.).min(1.);
                } else {
                    a.glide = (a.glide - dt * 6.).max(0.);
                }
            }
            if underground {
                let z = self.bot(target);
                let close = z
                    .target
                    .is_some_and(|foe| self.sees(z, foe, z.d.range * 0.94));
                if z.bonus_time <= 0. || close || z.stuck_time > 0.55 {
                    let z = self.bot_mut(target);
                    let pos = z.pos;
                    z.bonus_time = 0.;
                    z.repath = 0.;
                    z.cd = z.cd.max(0.16);
                    self.tunnel_dirt(pos);
                    self.npc_sound(target, "emerge", 0.65, None);
                }
                continue;
            }
            if self.sheltered(self.bot(target).pos, self.bot(target).ally) {
                continue;
            }
            self.bot_pickup(target);
            self.maybe_bot_surge(target);
            let z = self.bot(target);
            if !(z.kind == "milho" && z.wind > 0. && z.volley > 0) {
                self.maybe_bot_power(target);
            }
            if self.over.is_some() {
                return;
            }
        }
        self.update_bot_fields(dt);
        if self.over.is_some() {
            return;
        }
        if self.mode == "escolta" {
            self.update_escort(dt)
        } else if self.mode == "dominio" {
            self.occupy(dt)
        } else {
            self.mission.remaining = (self.mission.remaining - dt).max(0.);
            if self.mission.remaining <= 0. {
                if self.mission.hostile == self.mission.friendly {
                    self.mission.overtime = true
                } else {
                    self.end_teams()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battle_ends_at_forty_eliminations_or_five_minutes() {
        let battle = || {
            Game::new(
                Config {
                    mode: "equipes".into(),
                    ..Default::default()
                },
                13,
            )
        };
        let mut g = battle();
        assert_eq!(g.mission.remaining, 300.);
        for _ in 0..39 {
            g.elimination(true);
        }
        assert!(g.over.is_none());
        g.elimination(true);
        assert!(g.over.unwrap().won);

        let mut g = battle();
        g.elimination(false);
        g.mission.remaining = 0.01;
        g.update_teams(0.01);
        assert!(!g.over.unwrap().won);

        let mut g = battle();
        g.mission.remaining = 0.01;
        g.update_teams(0.01);
        assert!(g.mission.overtime && g.over.is_none());
        g.elimination(true);
        g.update_teams(0.01);
        assert!(g.over.unwrap().won);
    }

    #[test]
    fn surge_bot_fires_the_primary_round_before_its_thorns() {
        use crate::aid::tests::{add_bot, team_arena};
        let mut g = team_arena();
        let actor = add_bot(&mut g, "abacaxi", true, Vec3::ZERO);
        let rival = add_bot(&mut g, "bomba", false, Vec3::Z * 2.);
        let aim = g.target_body(rival);
        let bot = g.bot_mut(actor);
        bot.shot_target = Some(rival);
        bot.angle = 0.;
        bot.last_aim = aim;
        bot.surge.remaining = 7.;
        let owner = bot.id;
        g.events.clear();
        g.fire_bot(actor);
        let rays: Vec<_> = g.events.iter()
            .filter(|e| e.kind == "beam" && e.actor == Some(owner))
            .map(|e| e.style.as_str())
            .collect();
        assert_eq!(rays.len(), 3);
        assert_ne!(rays[0], "crown_thorn");
        assert_eq!(rays[1..], ["crown_thorn"; 2]);
    }

    #[test]
    fn team_tracers_distinguish_two_gunners_of_the_same_class() {
        let mut g = Game::new(Config::default(), 13);
        g.events.clear();
        let gunner = Enemy {
            id: 41,
            kind: "bomba".into(),
            ally: true,
            ..Default::default()
        };
        let rival = Enemy {
            id: 42,
            ally: false,
            ..gunner.clone()
        };
        g.team_tracer(&gunner, Vec3::X, Vec3::Z, false, true);
        g.team_tracer(&rival, -Vec3::X, Vec3::Z, false, false);
        for (event, shooter) in g.events.iter().zip([&gunner, &rival]) {
            assert_eq!(event.actor, Some(shooter.id));
            assert_eq!(event.style, "barrel");
            assert_eq!(event.missed, !shooter.ally);
            assert!(!event.gun);
        }
        assert_eq!(g.events.len(), 2);
    }

    fn single_control_point() -> Game {
        let mut g = Game::new(
            Config {
                mode: "dominio".into(),
                plant: "pitaya".into(),
                ..Default::default()
            },
            19,
        );
        g.world.obstacles.clear();
        g.mission.zones = vec![Zone::default()];
        g.player.hp = 0.;
        g.player.pos = Vec3::ZERO;
        g.player.spawn_protection = 0.;
        for z in g.allies.iter_mut().chain(&mut g.enemies) {
            z.hp = 0.;
            z.pos = Vec3::ZERO;
            z.spawn_protection = 0.;
        }
        g
    }

    #[test]
    fn secure_zone_moves_onto_the_point_without_losing_a_clear_shot() {
        let mut g = pressure_bot("abacaxi", 13.);
        g.mode = "dominio".into();
        let home = 2 * g.base_index(false);
        g.mission.zones = vec![
            Zone {
                pos: Vec3::X * -20.,
                ..Default::default()
            };
            3
        ];
        g.mission.zones[home].pos = Vec3::new(5., 0., 1.);
        let who = Target::Enemy(0);
        g.decide_bot(who);
        assert_eq!(g.bot(who).target, Some(Target::Player));
        assert_eq!(g.bot(who).tactic, Tactic::Capture);
        let mut fired = false;
        for _ in 0..90 {
            g.time += 1. / 60.;
            g.update_teams(1. / 60.);
            fired |= g.bot(who).attack > 0.;
        }
        assert!(fired);
        assert!(g.mission.zones[home].value < 0.);
    }

    #[test]
    fn steady_order_holds_the_zone_between_distant_sightings() {
        let mut g = pressure_bot("melancia", 28.);
        g.mode = "dominio".into();
        let home = 2 * g.base_index(false);
        g.mission.zones = vec![Zone::default(); 3];
        for i in [home, 1] {
            g.mission.zones[i].value = -1.;
            g.mission.zones[i].owner = -1;
        }
        let who = Target::Enemy(0);
        g.enemies[0].focus = Focus::Hold;
        g.enemies[0].hp *= 0.29;
        g.enemies[0].damage_at = -100.;
        assert!(g.bot(who).d.range < 28.);
        for visible in [true, false, true] {
            g.time += 0.4;
            g.player.spawn_protection = if visible { 0. } else { 1. };
            g.enemies[0].awareness.react_at = 0.;
            g.decide_bot(who);
            let z = g.bot(who);
            assert_eq!(z.focus, Focus::Hold);
            assert_eq!(z.tactic, Tactic::Defend);
            assert!(dist(z.plan.unwrap(), Vec3::ZERO) < 3.26);
        }
    }

    #[test]
    fn secure_zone_repairs_a_weakened_flag_and_releases_a_safe_one() {
        let mut g = pressure_bot("abacaxi", 13.);
        g.mode = "dominio".into();
        let home = 2 * g.base_index(false);
        g.mission.zones = vec![Zone::default(); 3];
        // Hold a second flag. With only its home flag, the guard is
        // reassigned to B as soon as the opponent leaves.
        g.mission.zones[1] = Zone {
            pos: -Vec3::X * 20.,
            owner: -1,
            value: -1.,
            ..Default::default()
        };
        g.mission.zones[home] = Zone {
            pos: Vec3::X * 5.,
            owner: -1,
            value: -0.4,
            ..Default::default()
        };
        let who = Target::Enemy(0);
        assert_eq!(g.zone_order(g.bot(who)), home);
        g.decide_bot(who);
        assert_eq!(g.bot(who).tactic, Tactic::Defend);
        g.mission.zones[home].value = -1.;
        g.decide_bot(who);
        assert_eq!(g.bot(who).tactic, Tactic::Attack);
        g.mission.zones[home].blocked = true;
        g.decide_bot(who);
        assert_eq!(g.bot(who).tactic, Tactic::Defend);
    }

    #[test]
    fn secure_zone_respects_the_player_and_actual_occupants() {
        let mut g = single_control_point();
        let point = Vec3::ZERO;
        let z = &mut g.allies[0];
        z.pos = Vec3::X * 5.;
        z.hp = z.hp_max;
        assert!(g.secure_zone(&g.allies[0], point));
        g.player.hp = 100.;
        assert!(!g.secure_zone(&g.allies[0], point));
        g.player.spawn_protection = 1.;
        assert!(g.secure_zone(&g.allies[0], point));
        g.allies[1].hp = g.allies[1].hp_max;
        assert!(!g.secure_zone(&g.allies[0], point));
        g.allies[1].pos = Vec3::X;
        g.allies[0].pos = -Vec3::X;
        let winner = g.allies[..2]
            .iter()
            .filter(|a| g.secure_zone(a, point))
            .collect::<Vec<_>>();
        assert_eq!(winner.len(), 1);
        assert_eq!(winner[0].id, g.allies[0].id.min(g.allies[1].id));
    }

    #[test]
    fn secure_zone_replaces_an_unavailable_capturer_and_avoids_danger() {
        let mut g = single_control_point();
        let point = Vec3::ZERO;
        for i in 0..2 {
            let z = &mut g.enemies[i];
            z.pos = Vec3::X * (4. + i as f32);
            z.hp = z.hp_max;
            z.plan = Some(point);
            z.tactic = Tactic::Capture;
        }
        assert!(g.secure_zone(&g.enemies[0], point));
        assert!(!g.secure_zone(&g.enemies[1], point));
        g.enemies[0].frozen = 1.;
        assert!(!g.secure_zone(&g.enemies[0], point));
        assert!(g.secure_zone(&g.enemies[1], point));
        g.enemies[0].frozen = 0.;
        g.enemies[0].tactic = Tactic::Support;
        assert!(g.secure_zone(&g.enemies[1], point));
        g.enemies[0].tactic = Tactic::Capture;
        g.enemies[0].hp = 1.;
        assert!(!g.secure_zone(&g.enemies[0], point));
        assert!(g.secure_zone(&g.enemies[1], point));
        g.fields.push(Field {
            pos: point,
            r: 2.,
            life: 1.,
            bot_side: Some(true),
            ..Default::default()
        });
        assert!(!g.secure_zone(&g.enemies[1], point));
    }

    #[test]
    fn capture_follows_the_last_meter_around_a_corner() {
        let mut g = single_control_point();
        g.world.obstacles.push(Obstacle {
            x: 0.61,
            z: 1.4,
            w: 0.8,
            d: 0.26,
            h: 2.5,
            base: 0.,
            shape: 0,
        });
        let goal = Vec3::new(-0.24, 0., 2.8);
        let z = &mut g.enemies[0];
        z.hp = z.hp_max;
        z.pos = Vec3::new(0.9, 0., 2.8);
        z.plan = Some(goal);
        z.target = None;
        z.via = None;
        z.tactic = Tactic::Capture;
        let (from, height) = (z.pos, z.d.height);
        assert!(!g.at_zone(from, height, Vec3::ZERO));
        assert!(g.at_zone(goal, height, Vec3::ZERO));
        for _ in 0..90 {
            g.move_bot(Target::Enemy(0), 1. / 60.);
        }
        assert!(g.at_zone(g.enemies[0].pos, height, Vec3::ZERO));
        g.occupy(0.25);
        assert!(g.mission.zones[0].value < 0.);
    }

    #[test]
    fn solo_capture_scales_only_the_player_assist_and_never_overrides_a_contest() {
        for (level, weight) in [(None, 1.65), (Some(0), 1.65), (Some(1), 1.30), (Some(2), 1.)] {
            let mut g = single_control_point();
            g.solo_team_level = level;
            g.player.hp = g.player.hp_max;
            g.occupy(1.);
            assert!((g.mission.zones[0].value - weight * 0.25).abs() < 0.0001);
            g.enemies[0].hp = g.enemies[0].hp_max;
            g.occupy(1.);
            assert!(g.mission.zones[0].blocked);
            assert!((g.mission.zones[0].value - weight * 0.25).abs() < 0.0001);
            g.player.hp = 0.;
            g.occupy(1.);
            assert!((g.mission.zones[0].value - (weight - 1.) * 0.25).abs() < 0.0001);
        }
    }

    #[test]
    fn lan_capture_gives_both_humans_the_same_weight_in_every_difficulty() {
        for difficulty in 0..3 {
            for cooperative in [false, true] {
                let host = Config { mode: "dominio".into(), difficulty, ..Default::default() };
                let guest = Config {
                    side: if cooperative { "plant" } else { "zombie" }.into(),
                    ..host.clone()
                };
                let mut g = Game::new_lan(host, guest, 19).unwrap();
                let id = g.partner_id().unwrap();
                g.world.obstacles.clear();
                // Both humans must leave their sheltered spawn rooms before
                // the temporary capture immunity can actually expire.
                g.player.pos = Vec3::X * 2.;
                for z in g.enemies.iter_mut().chain(&mut g.allies) {
                    if z.id == id {
                        z.pos = Vec3::ZERO;
                    } else {
                        z.hp = 0.;
                    }
                }
                for _ in 0..54 {
                    g.step_lan(1. / 45., &Input::default(), &Input::default());
                }
                let proxy = g.enemies.iter().chain(&g.allies).find(|z| z.id == id).unwrap();
                assert_eq!(g.objective_height(proxy), Some(1.8));
                g.mission.zones = vec![Zone::default()];
                g.player.pos = Vec3::ZERO;
                g.player.spawn_protection = 0.;
                for z in g.enemies.iter_mut().chain(&mut g.allies) {
                    z.hp = 0.;
                    z.spawn_protection = 0.;
                    z.pos = Vec3::ZERO;
                }
                g.occupy(1.);
                let expected = [1.65, 1.30, 1.][difficulty] * 0.25;
                assert!((g.mission.zones[0].value - expected).abs() < 0.0001);
                g.player.pos = Vec3::X * 10.;
                g.mission.zones[0] = Zone::default();
                let proxy = g.enemies.iter_mut().chain(&mut g.allies).find(|z| z.id == id).unwrap();
                proxy.hp = proxy.hp_max;
                g.occupy(1.);
                let expected = if cooperative { expected } else { -expected };
                assert!((g.mission.zones[0].value - expected).abs() < 0.0001,
                    "level {difficulty}, coop {cooperative}, guest value {}",
                    g.mission.zones[0].value);
            }
        }
    }

    #[test]
    fn objective_charge_follows_capture_progress_and_is_shared_by_equal_participants() {
        let mut g = single_control_point();
        g.player.hp = g.player.hp_max;
        g.allies[0].hp = g.allies[0].hp_max;
        g.occupy(0.5);
        let share = 0.5 * SURGE_CAPTURE_PER_SECOND / 2.;
        assert!((g.player.surge.charge - share).abs() < 0.0001);
        assert!((g.allies[0].surge.charge - share).abs() < 0.0001);
        assert!((g.mission.zones[0].value - 0.5 * (1. + 1.30) * 0.25).abs() < 0.0001);
        assert_eq!(g.mission.zones[0].owner, 0);
        g.player.pos = Vec3::X * 8.;
        g.mission.zones[0].value = 0.99;
        g.occupy(0.5);
        assert_eq!(g.mission.zones[0].owner, 1);
        assert_eq!(g.player.surge.charge, share);
        let capture = g.allies[0].surge.charge;
        assert!((capture - share - SURGE_CAPTURE - 0.04 * SURGE_CAPTURE_PER_SECOND).abs() < 0.0001);
        g.occupy(1.);
        assert_eq!(g.allies[0].surge.charge, capture);

        let mut g = single_control_point();
        g.enemies[0].hp = g.enemies[0].hp_max;
        g.enemies[1].hp = g.enemies[1].hp_max;
        g.occupy(0.5);
        assert!((g.enemies[0].surge.charge - share).abs() < 0.0001);
        assert!((g.enemies[1].surge.charge - share).abs() < 0.0001);
        assert_eq!(g.player.surge.charge, 0.);
        assert_eq!(g.allies[0].surge.charge, 0.);
    }

    #[test]
    fn objective_charge_rewards_only_owners_who_preserve_points_under_a_real_dispute() {
        for owner in [-1, 1] {
            let mut g = single_control_point();
            g.mission.zones[0].owner = owner;
            g.mission.zones[0].value = owner as f32;
            let owners = if owner == 1 {
                &mut g.allies
            } else {
                &mut g.enemies
            };
            owners[0].hp = owners[0].hp_max;
            owners[1].hp = owners[1].hp_max;
            g.occupy(1.);
            let owners = if owner == 1 { &g.allies } else { &g.enemies };
            assert_eq!(owners[0].surge.charge, 0.);
            assert_eq!(owners[1].surge.charge, 0.);
            let foes = if owner == 1 {
                &mut g.enemies
            } else {
                &mut g.allies
            };
            foes[0].hp = foes[0].hp_max;
            g.occupy(1.);
            let (owners, foes) = if owner == 1 {
                (&g.allies, &g.enemies)
            } else {
                (&g.enemies, &g.allies)
            };
            let share = SURGE_HOLD_PER_SECOND / 2.;
            assert_eq!(owners[0].surge.charge, share);
            assert_eq!(owners[1].surge.charge, share);
            assert_eq!(foes[0].surge.charge, 0.);
            g.mission.zones[0].owner = 0;
            g.mission.zones[0].value = 0.;
            g.occupy(1.);
            assert_eq!(g.mission.zones[0].value, 0.);
            let owners = if owner == 1 { &g.allies } else { &g.enemies };
            assert_eq!(owners[0].surge.charge, share);
            assert_eq!(owners[1].surge.charge, share);
        }
    }

    #[test]
    fn objective_control_and_charge_require_an_exposed_participant_with_no_spawn_protection() {
        let mut g = single_control_point();
        g.player.hp = g.player.hp_max;
        g.player.bonus_time = 1.;
        g.occupy(0.1);
        assert_eq!(g.player.surge.charge, 0.);
        assert_eq!(g.mission.zones[0].value, 0.);
        g.player.bonus_time = 0.;
        g.player.spawn_protection = 1.;
        g.occupy(0.1);
        assert_eq!(g.player.surge.charge, 0.);
        assert_eq!(g.mission.zones[0].value, 0.);
        g.player.spawn_protection = 0.;
        g.player.pos = Vec3::Y * 2.5;
        g.occupy(0.1);
        assert_eq!(g.player.surge.charge, 0.);
        assert_eq!(g.mission.zones[0].value, 0.);
        g.player.pos = Vec3::X * 2.5;
        assert!(g.at_zone(g.player.pos, 1.8, Vec3::ZERO));
        g.world.obstacles.push(Obstacle {
            x: 1.25,
            z: 0.,
            w: 0.4,
            d: 3.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        assert!(!g.at_zone(g.player.pos, 1.8, Vec3::ZERO));
        g.occupy(0.1);
        assert_eq!(g.player.surge.charge, 0.);
        assert_eq!(g.mission.zones[0].value, 0.);
        g.player.hp = 0.;
        g.allies[0].hp = g.allies[0].hp_max;
        g.enemies[0].hp = g.enemies[0].hp_max;
        g.enemies[0].pos = Vec3::X * 2.5;
        g.mission.zones[0].owner = 1;
        g.mission.zones[0].value = 1.;
        g.occupy(0.1);
        assert_eq!(g.allies[0].surge.charge, 0.);
        assert_eq!(g.enemies[0].surge.charge, 0.);
        assert!(!g.mission.zones[0].blocked);
        g.world.obstacles.clear();
        g.enemies[0].spawn_protection = 1.;
        g.occupy(0.1);
        assert_eq!(g.allies[0].surge.charge, 0.);
        assert!(!g.mission.zones[0].blocked);
        g.enemies[0].spawn_protection = 0.;
        g.occupy(0.1);
        assert!(g.mission.zones[0].blocked);
        assert!((g.allies[0].surge.charge - 0.1 * SURGE_HOLD_PER_SECOND).abs() < 0.0001);
    }

    #[test]
    fn four_bot_team_has_the_same_eligibility_for_capture_and_surge_without_a_player() {
        let mut g = single_control_point();
        let hero = data().plants.iter().find(|h| h.id == "dioneia").unwrap();
        let fourth = g.squad_member(hero, true, 3);
        g.allies.push(fourth);
        g.player.down = f32::INFINITY;
        for z in &mut g.allies {
            z.hp = z.hp_max;
            z.pos = Vec3::ZERO;
        }
        g.occupy(0.25);
        let share = 0.25 * SURGE_CAPTURE_PER_SECOND / 4.;
        assert_eq!(g.mission.zones[0].value, 0.25);
        assert!(g
            .allies
            .iter()
            .all(|z| (z.surge.charge - share).abs() < 0.0001));

        g.allies[3].bonus_time = 1.;
        g.enemies[0].hp = g.enemies[0].hp_max;
        g.enemies[0].spawn_protection = 1.;
        g.occupy(0.25);
        assert_eq!(g.mission.zones[0].value, 0.4375);
        assert!(!g.mission.zones[0].blocked);
        assert_eq!(g.allies[3].surge.charge, share);
        let added = 0.25 * SURGE_CAPTURE_PER_SECOND / 3.;
        assert!(g.allies[..3]
            .iter()
            .all(|z| (z.surge.charge - share - added).abs() < 0.0001));

        g.enemies[0].spawn_protection = 0.;
        g.occupy(0.25);
        assert!(g.mission.zones[0].blocked);
        assert_eq!(g.mission.zones[0].value, 0.4375);
        assert_eq!(g.enemies[0].surge.charge, 0.);
        g.enemies[0].hp = 0.;
        g.allies[3].bonus_time = 0.;
        g.mission.tick = 0.1;
        g.occupy(1.);
        assert_eq!(g.mission.zones[0].owner, 1);
        assert_eq!(g.mission.friendly, 1);
        assert!(g.allies[3].surge.charge > share);
        assert_eq!(g.player.surge.charge, 0.);
        assert_eq!(g.score, 0);
    }

    #[test]
    fn solo_difficulty_does_not_stack_additional_damage_on_players_or_allies() {
        for mode in ["equipes", "dominio", "escolta"] {
            for difficulty in 0..3 {
                let mut g = Game::new(
                    Config {
                        mode: mode.into(),
                        difficulty,
                        ..Default::default()
                    },
                    19,
                );
                g.mission.cart.countdown = 0.;
                g.player.pos = Vec3::ZERO;
                g.player.spawn_protection = 0.;
                g.allies[0].pos = Vec3::X;
                g.allies[0].spawn_protection = 0.;
                let player_hp = g.player.hp;
                let ally_hp = g.allies[0].hp;
                g.bot_damage(Target::Player, 50., Vec3::Z, false);
                g.bot_damage(Target::Ally(0), 50., Vec3::Z, false);
                let expected = 50. * data().difficulties[2].damage;
                assert!((player_hp - g.player.hp - expected).abs() < 0.01);
                assert!((ally_hp - g.allies[0].hp - expected).abs() < 0.01);
            }
        }
    }

    #[test]
    fn respawn_wait_does_not_freeze_the_last_hit_on_screen() {
        let mut g = Game::new(
            Config {
                mode: "equipes".into(),
                ..Default::default()
            },
            19,
        );
        g.player.pos = Vec3::ZERO;
        g.player.spawn_protection = 0.;
        g.harm(Target::Player, 9999., Vec3::X, true);
        assert!(g.player.hurt > 0. && g.player.slow > 0.);
        for _ in 0..11 {
            g.step(0.25, &Input::default());
        }
        assert!(g.player.down > 2.);
        assert_eq!((g.player.hurt, g.player.slow), (0., 0.));
    }

    #[test]
    fn respawn_clock_belongs_to_the_fallen_team_and_does_not_change_at_a_stop() {
        for (mode, stage, attack, ours, theirs) in [
            ("equipes", 0, true, 5., 5.),
            ("dominio", 0, true, 6., 6.),
            ("escolta", 0, true, 9., 6.),
            ("escolta", 1, true, 7., 9.),
            ("escolta", 2, true, 5., 12.),
            ("escolta", 0, false, 6., 9.),
            ("escolta", 1, false, 9., 7.),
            ("escolta", 2, false, 12., 5.),
        ] {
            let mut g = Game::new(
                Config {
                    mode: mode.into(),
                    ..Default::default()
                },
                19,
            );
            g.mission.cart.countdown = 0.;
            g.mission.cart.attacking = attack;
            g.mission.captured = stage;
            g.allies.truncate(1);
            g.enemies.truncate(1);
            for z in g.allies.iter_mut().chain(&mut g.enemies) {
                z.spawn_protection = 0.;
                z.pos = Vec3::ZERO;
            }
            g.player.pos = Vec3::ZERO;
            g.player.spawn_protection = 0.;
            g.harm(Target::Player, 9999., Vec3::X, false);
            g.bot_damage(Target::Ally(0), 9999., Vec3::X, false);
            g.hit(0, 9999., false, "bot");
            assert_eq!(g.player.down, ours, "{mode} {stage} {attack}");
            assert_eq!((g.allies[0].hp, g.enemies[0].hp), (0., 0.));
            // Advance the objective between the lethal hit and the next AI tick.
            g.mission.captured = (stage + 1) % 3;
            let last_tick = (ours.max(theirs) * 50.) as usize + 1;
            for n in 1..=last_tick {
                g.step(0.02, &Input::default());
                for (name, due, hp, pos, ally) in [
                    ("player", ours, g.player.hp, g.player.pos, true),
                    ("ally", ours, g.allies[0].hp, g.allies[0].pos, true),
                    ("enemy", theirs, g.enemies[0].hp, g.enemies[0].pos, false),
                ] {
                    let tick = (due * 50.) as usize;
                    if n < tick {
                        assert_eq!(hp, 0., "early {mode} {stage} {attack} {name} {n}");
                    } else if n == tick + 1 {
                        assert!(
                            hp > 0. && g.sheltered(pos, ally),
                            "{mode} {stage} {attack} {name}"
                        );
                    }
                }
            }
            assert!(g.player.hp > 0. && g.allies[0].hp > 0. && g.enemies[0].hp > 0.);
        }
    }

    #[test]
    fn squad_support_matches_actual_primary_fire_with_powers_on_cooldown() {
        use crate::aid::tests::{add_bot, team_arena};
        for (plant, heroes) in [(true, &data().plants), (false, &data().fighters)] {
            for h in heroes.iter().filter(|h| role(&h.id) == Role::Support) {
                let mut g = team_arena();
                let actor = add_bot(&mut g, &h.id, plant, Vec3::ZERO);
                let ally = add_bot(
                    &mut g,
                    if plant { "milho" } else { "bomba" },
                    plant,
                    Vec3::Z * 5.,
                );
                let foe = add_bot(
                    &mut g,
                    if plant { "bomba" } else { "milho" },
                    !plant,
                    Vec3::X * 8.,
                );
                g.bot_mut(ally).hp = 50.;
                g.bot_mut(ally).damage_at = g.time - 0.1;
                if let Some(t) = g.bot_aid_target(actor, None) {
                    assert_eq!(t, ally);
                    assert!(g.give_aid(actor, t));
                } else {
                    // Some attacks restore health indirectly when hitting a rival.
                    g.weapon_damage(actor, foe, 10., Vec3::ZERO);
                }
                let helped = g.bot(ally).hp > 50. || g.bot(ally).shield > 0.;
                assert_eq!(weapon_sustain(&h.id), helped, "{}", h.id);
            }
        }
    }

    #[test]
    fn squad_orders_balance_primary_healing_and_shields() {
        for (side, hero) in [
            ("plant", "abacaxi"),
            ("plant", "hortela"),
            ("plant", "maracuja"),
            ("zombie", "bomba"),
            ("zombie", "apicultor"),
            ("zombie", "roqueiro"),
            ("zombie", "cartografo"),
        ] {
            let mut styles = [false; 2];
            for seed in 0..24 {
                let g = Game::new(
                    Config {
                        mode: "escolta".into(),
                        side: side.into(),
                        plant: hero.into(),
                        fighter: hero.into(),
                        ..Default::default()
                    },
                    seed * 8527 + 11,
                );
                let ours = weapon_sustain(hero) || g.allies.iter().any(|z| weapon_sustain(&z.kind));
                let theirs = g.enemies.iter().any(|z| weapon_sustain(&z.kind));
                assert_eq!(ours, theirs, "{hero} seed {seed}");
                styles[ours as usize] = true;
            }
            if role(hero) != Role::Support {
                assert_eq!(styles, [true, true], "{hero}");
            }
        }
    }

    #[test]
    fn squad_orders_match_selection_roles_for_every_player() {
        use std::collections::BTreeSet;
        for (side, heroes) in [("plant", &data().plants), ("zombie", &data().fighters)] {
            for hero in heroes {
                for mode in ["equipes", "escolta", "dominio"] {
                    for seed in [19, 42199, 70911] {
                        let g = Game::new(
                            Config {
                                mode: mode.into(),
                                side: side.into(),
                                plant: hero.id.clone(),
                                fighter: hero.id.clone(),
                                ..Default::default()
                            },
                            seed,
                        );
                        assert_eq!(g.hero.id, hero.id);
                        if !cfg!(target_arch = "wasm32") {
                            let close = melee(&hero.id).is_some()
                                || g.allies.iter().any(|z| melee(&z.kind).is_some());
                            assert_eq!(
                                close,
                                g.enemies.iter().any(|z| melee(&z.kind).is_some()),
                                "{} {mode} {seed}",
                                hero.id,
                            );
                        }
                        for (bots, own) in [(&g.allies, true), (&g.enemies, false)] {
                            let ids: BTreeSet<_> = bots
                                .iter()
                                .map(|z| z.kind.as_str())
                                .chain(own.then_some(hero.id.as_str()))
                                .collect();
                            assert_eq!(ids.len(), 4);
                            let counts = [Category::Attack, Category::Defense, Category::Support]
                                .map(|category| {
                                    ids.iter().filter(|id| Category::of(id) == category).count()
                                });
                            assert_eq!(counts, [2, 1, 1], "{side} {mode} {seed}: {ids:?}");
                            let brawlers = ids.iter().filter(|id| melee(id).is_some()).count();
                            if cfg!(target_arch = "wasm32") && ids.contains("marujo") {
                                // The preview has one defender and two regular
                                // attackers available, all three melee.
                                assert_eq!(brawlers, 2, "{ids:?}");
                                assert!(ids.contains("mergulhador"));
                            } else {
                                assert!(brawlers <= 1, "{ids:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    fn combat_bot() -> Game {
        let mut g = Game::new(
            Config {
                mode: "equipes".into(),
                ..Default::default()
            },
            13,
        );
        let i = g
            .enemies
            .iter()
            .position(|z| melee(&z.kind).is_none())
            .unwrap();
        g.enemies.swap(0, i);
        g.enemies.truncate(1);
        g.allies.clear();
        g.world.obstacles.clear();
        g.player.pos = Vec3::Z * 8.;
        g.time = 10.;
        let bot = &mut g.enemies[0];
        bot.pos = Vec3::ZERO;
        bot.angle = 0.;
        bot.velocity = Vec3::ZERO;
        bot.phase = 0.;
        bot.last_aim = g.player.pos + Vec3::Y * 1.2;
        bot.spawn_protection = 0.;
        bot.target = Some(Target::Player);
        bot.shot_target = Some(Target::Player);
        g
    }

    #[test]
    fn team_rays_follow_the_stance_of_host_guest_and_bot() {
        let host = Config {
            mode: "equipes".into(),
            plant: "dioneia".into(),
            ..Default::default()
        };
        let guest = Config {
            plant: "milho".into(),
            ..host.clone()
        };
        let mut g = Game::new_lan(host, guest, 13).unwrap();
        let partner = g.allies.iter().position(|z| g.is_human_id(z.id)).unwrap();
        for z in g.allies.iter_mut().chain(&mut g.enemies) {
            z.pos = Vec3::X * 5.;
        }
        g.player.pos = Vec3::Z * 2.;
        g.allies[partner].pos = Vec3::Z * 4.;
        g.enemies[0].pos = Vec3::Z * 6.;
        g.enemies[0].kind = "dioneia".into();
        let ray = |g: &Game, y| {
            g.team_body_contact(Target::Enemy(1), Vec3::Y * y, Vec3::Z, 8., 0.).1
        };
        assert_eq!(ray(&g, 1.45), Some(Target::Player));
        g.player.stance.blend = 1.;
        assert_eq!(ray(&g, 1.45), Some(Target::Ally(partner)));
        g.allies[partner].stance.blend = 1.;
        assert_eq!(ray(&g, 1.45), Some(Target::Enemy(0)));
        g.enemies[0].stance.blend = 1.;
        assert_eq!(ray(&g, 1.45), None);
        assert_eq!(ray(&g, 0.5), Some(Target::Player));
    }

    #[test]
    fn rapid_guns_keep_their_instant_response() {
        for id in [
            "abacaxi",
            "milho",
            "lirio",
            "geada",
            "lavanda",
            "apicultor",
            "cacau",
            "hortela",
            "maracuja",
        ] {
            let mut g = combat_bot();
            g.player.spawn_protection = 0.;
            g.player.invulnerable = 0.;
            g.player.hp = 200.;
            g.player.hp_max = 200.;
            let bot = &mut g.enemies[0];
            bot.kind = id.into();
            bot.hero = data()
                .fighters
                .iter()
                .chain(&data().plants)
                .find(|h| h.id == id);
            bot.set_equipment(false);
            bot.shot_target = Some(Target::Player);
            let actor = bot.id;
            g.events.clear();
            g.fire_bot(Target::Enemy(0));
            assert!(g.player.hp < 200., "{id} should hit on release");
            assert!(g.bullets.is_empty(), "{id}");
            assert!(g
                .events
                .iter()
                .any(|e| e.kind == "beam" && e.actor == Some(actor)));
        }
    }

    #[test]
    fn team_projectiles_do_not_damage_before_contact_and_can_be_dodged() {
        for id in [
            "bomba",
            "melancia",
            "cebola",
            "cuspidor",
            "coco",
            "bananeira",
            "arqueiro",
        ] {
            for dodge in [false, true] {
                let mut g = combat_bot();
                g.player.spawn_protection = 0.;
                g.player.invulnerable = 0.;
                g.player.hp = 200.;
                g.player.hp_max = 200.;
                let bot = &mut g.enemies[0];
                bot.kind = id.into();
                bot.hero = data()
                    .fighters
                    .iter()
                    .chain(&data().plants)
                    .find(|h| h.id == id);
                bot.set_equipment(false);
                bot.shot_target = Some(Target::Player);
                let actor = bot.id;
                g.events.clear();
                g.fire_bot(Target::Enemy(0));
                assert_eq!(g.player.hp, 200., "{id} damaged on release");
                assert_eq!(g.bullets.len(), 1, "{id}");
                let shot = g.bullets[0].id;
                assert!(g
                    .events
                    .iter()
                    .any(|e| e.kind == "launch" && e.actor == Some(actor) && e.id == shot));
                for _ in 0..4 {
                    g.update_shots(1. / 60.);
                }
                assert_eq!(g.player.hp, 200., "{id} before contact");
                if dodge {
                    g.player.pos.x = 3.;
                }
                for _ in 0..180 {
                    if g.bullets.is_empty() {
                        break;
                    }
                    g.update_shots(1. / 60.);
                    if !g.bullets.is_empty() {
                        assert_eq!(g.player.hp, 200.);
                    }
                }
                assert!(g.bullets.is_empty());
                if id == "bomba" && !dodge {
                    assert_eq!(g.player.hp, 200., "the barrel must wait for the fuse");
                    assert_eq!(g.fields.len(), 1);
                    assert_eq!(g.fields[0].owner, actor);
                    assert_eq!(g.fields[0].r, 2.6);
                    g.update_bot_fields(0.46);
                    assert_eq!(g.player.hp, 200.);
                    g.update_bot_fields(0.05);
                    assert!(g.fields.is_empty(), "primary ammo has no submunitions");
                }
                assert_eq!(g.player.hp == 200., dodge, "{id}");
                if matches!(id, "cebola" | "cuspidor") && !dodge {
                    let puddle = g
                        .fields
                        .iter()
                        .find(|f| f.kind == "acid")
                        .expect(id)
                        .clone();
                    assert_eq!((puddle.owner, puddle.bot_side), (actor, Some(false)));
                    let hp = g.player.hp;
                    g.update_bot_fields(0.1);
                    assert_eq!(g.player.hp, hp, "leave time to dodge the puddle");
                    g.player.shield = 24.;
                    let mut second = puddle.clone();
                    second.id = g.id();
                    g.fields.push(second);
                    g.update_bot_fields(0.39);
                    let strip = if id == "cebola" { 11. } else { 0. };
                    assert!(
                        (24. - g.player.shield - strip - puddle.damage * 0.4 * g.d.damage).abs()
                            < 0.01
                    );
                    assert_eq!(g.player.slow > 0., id == "cuspidor");
                    if id == "cuspidor" {
                        // Enough time to run at full speed before the next tick.
                        assert!(
                            g.player.slow
                                < g.fields.iter().find(|f| f.id == puddle.id).unwrap().tick
                        );
                    }
                    assert!(g.player.conditions.acid_until > g.time);
                }
                // A missed banana crosses the floor and bounces once.
                let contacts = if dodge && id == "bananeira" { 2 } else { 1 };
                assert_eq!(
                    g.events
                        .iter()
                        .filter(|e| e.kind == "contact" && e.id == shot)
                        .count(),
                    contacts,
                    "{id}, dodge {dodge}"
                );
            }
        }
    }

    #[test]
    fn explosive_fruit_and_arcs_respect_walls_and_credit_only_distinct_opponents() {
        for id in ["melancia", "coco", "bananeira", "orquidea"] {
            let mut g = pressure_bot(id, 6.);
            g.player.hp = 200.;
            g.player.hp_max = 200.;
            g.world.bases = None;
            let actor = Target::Enemy(0);
            g.bot_mut(actor).shot_target = Some(Target::Player);
            let shooter = g.bot(actor).id;
            let mut other = g.bot(actor).clone();
            other.ally = true;
            other.hp = 200.;
            other.hp_max = 200.;
            for x in [1.65, 2.85, -1.7, 11.] {
                other.id = g.id();
                other.pos = g.player.pos + Vec3::X * x;
                g.allies.push(other.clone());
            }
            g.world.obstacles.push(Obstacle {
                x: -0.95,
                z: 6.,
                w: 0.1,
                d: 5.,
                h: 4.,
                base: 0.,
                shape: 0,
            });
            let mut friend = g.bot(actor).clone();
            friend.pos = g.player.pos + Vec3::Z * 1.2;
            friend.id = g.id();
            let hp = friend.hp;
            g.enemies.push(friend);
            g.fire_bot(actor);
            for _ in 0..60 {
                g.update_shots(1. / 60.);
            }
            let direct = 200. - g.player.hp;
            let expected = g.bot(actor).d.damage * g.d.damage;
            assert!((direct - expected).abs() < 0.01, "{id} {direct} {expected}");
            assert!(
                g.allies[0].hp < 200. && g.allies[0].hp > g.player.hp,
                "{id}"
            );
            if id == "orquidea" {
                assert!(g.allies[1].hp < 200. && g.allies[1].hp > g.allies[0].hp);
            }
            assert_eq!(g.allies[2].hp, 200., "{id} through cover");
            assert_eq!(g.allies[3].hp, 200., "{id} outside reach");
            assert_eq!(g.enemies[1].hp, hp);
            let total = direct + g.allies.iter().map(|z| 200. - z.hp).sum::<f32>();
            let row = g
                .match_rows()
                .into_iter()
                .find(|r| r.id == shooter)
                .unwrap();
            assert!((row.stats.damage - total).abs() < 0.01, "{id}");
        }
    }

    #[test]
    fn short_fuse_allows_a_step_but_does_not_send_the_squad_on_a_detour() {
        let mut g = pressure_bot("milho", 10.);
        g.world.walkable.clear();
        g.world.bases = None;
        let mut z = g.enemies[0].clone();
        z.tactic = Tactic::Capture;
        let goal = Vec3::Z * 9.;
        let step = |g: &Game, z: &mut Enemy| g.adjust_team_step(z, Vec3::Z, goal);
        // Already near the edge. There is just enough time for a sidestep.
        let radius = techniques::PRIMARY_BARREL_RADIUS;
        let edge = Vec3::NEG_X * (radius + 0.15);
        g.field("keg", edge, radius, 0.5, "#abc", 26., 0);
        assert_eq!(step(&g, &mut z), Vec3::Z, "instant reaction");
        g.fields[0].life = 0.27;
        assert_eq!(step(&g, &mut z), Vec3::X);
        assert_eq!(z.tactic, Tactic::Capture);
        assert!(g.escape_field(&z).is_none());
        g.fields[0].bot_side = Some(false);
        assert_eq!(step(&g, &mut z), Vec3::Z, "friendly");
        g.fields[0].bot_side = Some(true);
        g.fields[0].pos = edge + Vec3::Y * 4.;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.,
            w: 12.,
            d: 12.,
            base: 2.75,
            h: 0.3,
            shape: 0,
        });
        assert_eq!(step(&g, &mut z), Vec3::Z, "upper deck");
        g.world.obstacles.clear();
        g.fields[0].pos = Vec3::NEG_X * 1.2;
        assert_eq!(step(&g, &mut z), Vec3::Z, "too late");
        g.fields[0].thrown = Some(Vec3::NEG_X * 8.);
        g.fields[0].r = techniques::KEG_BLAST_RADIUS;
        assert!(
            g.escape_field(&z).is_some(),
            "the big barrel still needs a detour"
        );
    }

    #[test]
    fn acid_puddles_allow_a_local_step_without_reversing_or_abandoning_the_cart() {
        let mut g = pressure_bot("milho", 10.);
        g.world.walkable.clear();
        g.world.bases = None;
        let mut z = g.enemies[0].clone();
        z.tactic = Tactic::Capture;
        let step = |g: &Game, z: &mut Enemy| g.adjust_team_step(z, Vec3::Z, Vec3::Z * 9.);
        g.field("acid", -Vec3::X * 2.8, 3., 1.65, "#abc", 5., 0);
        g.fields[0].life -= 0.4;
        assert!(g.escape_field(&z).is_none());
        assert_eq!(step(&g, &mut z), Vec3::X);
        g.fields[0].pos.y = 2.;
        assert_eq!(step(&g, &mut z), Vec3::Z, "another floor");
        g.fields[0].pos = Vec3::Z * 2.8;
        assert_eq!(step(&g, &mut z), Vec3::Z, "keep advancing");
        g.fields[0].pos = Vec3::NEG_X * 2.8;
        g.mode = "escolta".into();
        g.mission.cart.pos = Vec3::NEG_X * 3.;
        assert!(g.last_escort(&z));
        assert_eq!(step(&g, &mut z), Vec3::Z, "last occupant");
    }

    #[test]
    fn short_barrel_resolves_the_group_at_detonation_in_three_dimensions() {
        let mut g = pressure_bot("bomba", 5.);
        g.enemies[0].hero = data().fighters.iter().find(|h| h.id == "bomba");
        g.player.hp = 150.;
        g.player.hp_max = 150.;
        g.world.bases = None;
        let source = g.enemies[0].id;
        let impact = Vec3::Z * 5. + Vec3::Y;
        let mut other = g.enemies[0].clone();
        other.ally = true;
        for pos in [
            impact + Vec3::X,
            impact - Vec3::X * 2.,
            impact + Vec3::Y * 6.,
        ] {
            other.id = g.id();
            other.pos = pos;
            g.allies.push(other.clone());
        }
        let hp = other.hp;
        g.world.obstacles.push(Obstacle {
            x: -1.,
            z: 5.,
            w: 0.2,
            d: 5.,
            base: 0.,
            h: 4.,
            shape: 0,
        });
        g.field("keg", impact, techniques::PRIMARY_BARREL_RADIUS, 0.5, "#abc", 26., source);
        g.fields[0].pos = impact;
        g.fields[0].bot_side = Some(false);
        g.update_bot_fields(0.38);
        assert_eq!(g.allies[0].hp, hp);
        g.player.pos.x = 6.;
        g.update_bot_fields(0.13);
        assert_eq!(g.player.hp, 150.);
        assert!(g.allies[0].hp < hp);
        assert_eq!(g.allies[1].hp, hp);
        assert_eq!(g.allies[2].hp, hp);
        let row = g.match_rows().into_iter().find(|r| r.id == source).unwrap();
        assert!((row.stats.damage - (hp - g.allies[0].hp)).abs() < 0.001);
        assert!(g.fields.is_empty());
    }

    #[test]
    fn mint_drain_uses_only_lost_health_and_does_not_revive_a_fallen_bot() {
        let mut g = pressure_bot("hortela", 5.);
        let actor = Target::Enemy(0);
        g.bot_mut(actor).hp = 40.;
        g.shield_target(Target::Player, Target::Player, 40., 2.);
        let hp = g.player.hp;
        g.weapon_damage(actor, Target::Player, 10., Vec3::ZERO);
        assert_eq!(g.bot(actor).hp, 40.);
        assert_eq!(g.player.hp, hp);
        g.weapon_damage(actor, Target::Player, 40., Vec3::ZERO);
        let lost = hp - g.player.hp;
        assert!(lost > 0. && lost < 40.);
        assert!((g.bot(actor).hp - (40. + lost * MINT_DRAIN)).abs() < 0.001);
        g.bot_mut(actor).hp = 0.;
        g.weapon_damage(actor, Target::Player, 10., Vec3::ZERO);
        assert_eq!(g.bot(actor).hp, 0.);
    }

    #[test]
    fn friendly_fruit_resolves_its_first_real_contact_and_credits_the_shooter() {
        for block in [false, true] {
            let mut g = combat_bot();
            let mut bot = g.squad_member(
                data().plants.iter().find(|h| h.id == "melancia").unwrap(),
                true,
                0,
            );
            bot.pos = Vec3::ZERO;
            bot.angle = 0.;
            bot.hp = bot.hp_max;
            bot.shot_target = Some(Target::Enemy(0));
            bot.last_aim = Vec3::new(0., 1.2, 6.);
            let owner = bot.id;
            g.player.pos = Vec3::X * 5.;
            g.enemies[0].pos = Vec3::Z * 6.;
            g.enemies[0].hp = 200.;
            g.enemies[0].spawn_protection = 0.;
            g.allies.push(bot);
            g.fire_bot(Target::Ally(0));
            assert_eq!(g.enemies[0].hp, 200.);
            assert_eq!(g.bullets[0].team_owner, Some(owner));
            if block {
                // A teammate crosses the trajectory *after* release.
                g.player.pos = Vec3::Z * 3.;
            }
            let hp = g.player.hp;
            for _ in 0..48 {
                g.update_shots(1. / 60.);
            }
            assert_eq!(g.player.hp, hp);
            assert_eq!(g.enemies[0].hp == 200., block);
            let row = g.match_rows().into_iter().find(|r| r.id == owner).unwrap();
            assert!((row.stats.damage - (200. - g.enemies[0].hp)).abs() < 0.001);
            assert!(g.bullets.is_empty());
        }
    }

    #[test]
    fn bomba_team_attack_and_special_use_distinct_action_windows() {
        let mut g = combat_bot();
        g.player.pos = Vec3::Z * 6.;
        g.player.spawn_protection = 0.;
        g.player.invulnerable = 0.;
        g.pickups.clear();
        let bot = &mut g.enemies[0];
        bot.kind = "bomba".into();
        bot.hero = data().fighters.iter().find(|h| h.id == "bomba");
        bot.set_equipment(false);
        bot.cd = 0.;
        bot.ability = 0.;
        bot.repath = 100.;
        bot.tactic = Tactic::Attack;
        bot.plan = Some(g.player.pos);
        bot.via = None;
        bot.shot_target = Some(Target::Player);
        bot.last_aim = g.player.pos + Vec3::Y * 1.18;
        bot.awareness = Awareness {
            last_seen: Some(g.player.pos),
            has_visual: true,
            contact: Some(Target::Player),
            seen_at: g.time,
            ..Default::default()
        };
        let actor = Target::Enemy(0);
        let dt = 1. / 60.;

        // A committed primary shot still releases when Q is ready.
        g.bot_mut(actor).wind = 0.001;
        assert!(g.team_engagement_lane(g.bot(actor), Target::Player));
        g.events.clear();
        g.update_teams(dt);
        assert!(g
            .events
            .iter()
            .any(|e| e.kind == "launch" && e.name == "bomba"));
        assert!(g.fields.is_empty());
        assert!(g.bot(actor).attack > 0.);
        assert_eq!(g.bot(actor).ability, 0.);

        // When the recovery ends and both actions are eligible, take Q
        // before a new wind-up can consume this opportunity.
        let a = g.bot_mut(actor);
        a.cd = 0.;
        a.attack = 0.;
        g.events.clear();
        g.update_teams(dt);
        assert_eq!(g.bot(actor).wind, 0.);
        assert_eq!(g.bot(actor).cd, KEG_RELEASE + 0.42);
        assert_eq!(g.fields.len(), 1);
        assert_eq!(g.fields[0].kind, "keg");
        assert!(!g
            .events
            .iter()
            .any(|e| e.kind == "launch" && e.name == "bomba"));

        for _ in 0..30 {
            g.time += dt;
            g.update_teams(dt);
            assert_eq!(g.bot(actor).wind, 0.);
        }
        assert!(!g
            .events
            .iter()
            .any(|e| e.kind == "launch" && e.name == "bomba"));
    }

    fn milho_burst_fixture() -> Game {
        let mut g = combat_bot();
        g.player.hp = 0.;
        g.player.down = f32::INFINITY;
        g.pickups.clear();
        let shooter = &mut g.enemies[0];
        shooter.kind = "milho".into();
        shooter.hero = data().plants.iter().find(|h| h.id == "milho");
        shooter.set_equipment(false);
        shooter.plan = None;
        shooter.repath = 100.;
        shooter.ability = f32::INFINITY;
        shooter.wind = 0.001;
        shooter.target = Some(Target::Ally(0));
        shooter.shot_target = shooter.target;
        let mut bystander = shooter.clone();
        bystander.hp = 150.;
        bystander.hp_max = 150.;
        bystander.frozen = 100.;
        bystander.ally = true;
        for (i, pos) in [
            Vec3::Z * 4.,
            Vec3::new(1.6, 0., 4.),
            Vec3::new(-1.8, 0., 4.),
            Vec3::new(2.4, 0., 4.),
        ]
        .into_iter()
        .enumerate()
        {
            bystander.id = 900 + i as u64;
            bystander.pos = pos;
            bystander.spawn_protection = if i == 3 { 5. } else { 0. };
            g.allies.push(bystander.clone());
        }
        bystander.id = 904;
        bystander.ally = false;
        bystander.pos = Vec3::new(1.4, 0., 5.);
        bystander.spawn_protection = 0.;
        g.enemies.push(bystander);
        g.enemies[0].last_aim = g.target_body(Target::Ally(0));
        g.world.obstacles.push(Obstacle {
            x: -0.9,
            z: 3.8,
            w: 0.3,
            d: 1.6,
            base: 0.,
            h: 3.,
            shape: 0,
        });
        g.events.clear();
        g
    }

    #[test]
    fn milho_bot_fires_three_grains_with_safe_splash_and_surge_cadence() {
        for (surge, bonus) in [(false, false), (true, false), (false, true)] {
            let mut g = milho_burst_fixture();
            g.enemies[0].surge.remaining = if surge { 6. } else { 0. };
            g.enemies[0].bonus_time = if bonus { 6. } else { 0. };
            let gap = 0.069 * if surge { 0.8 } else { 1. };
            for grain in 1..=3 {
                g.update_teams(if grain == 1 { 0.01 } else { gap + 0.001 });
                let count = |kind| g.events.iter().filter(|e| e.kind == kind).count();
                assert_eq!(count("beam"), grain);
                assert_eq!(count("explosion"), usize::from(grain == 3));
                let shooter = &g.enemies[0];
                assert!(g
                    .events
                    .iter()
                    .filter(|e| e.kind == "beam")
                    .all(|e| e.actor == Some(shooter.id)));
                if grain == 3 {
                    assert_eq!(shooter.wind, 0.);
                    let cadence = 0.39 * if surge { 0.8 } else { 1. };
                    assert!((shooter.cd - cadence).abs() < 0.0001);
                } else {
                    assert!((shooter.wind - gap).abs() < 0.0001);
                }
            }
            let expected_loss = 30. * g.d.damage.max(1.);
            assert!((150. - g.allies[0].hp - expected_loss).abs() < 0.001);
            assert!(g.allies[1].hp < 150.);
            assert_eq!(g.allies[2].hp, 150., "explosão atravessou a parede");
            assert_eq!(g.allies[3].hp, 150., "explosão atingiu proteção");
            assert_eq!(g.enemies[1].hp, 150., "fogo amigo");
            let loss = expected_loss + 150. - g.allies[1].hp;
            let expected_charge = if surge { 0. } else { loss * 0.063 };
            assert!((g.enemies[0].surge.charge - expected_charge).abs() < 0.001);
        }
    }

    #[test]
    fn milho_bot_waits_until_burst_finishes_to_use_ability() {
        let mut g = milho_burst_fixture();
        g.enemies[0].ability = 0.;
        for grain in 1..=3 {
            g.update_teams(0.07);
            assert_eq!(g.enemies[0].stance.active(), grain == 3);
        }
        assert_eq!(g.events.iter().filter(|e| e.kind == "explosion").count(), 1);
    }

    #[test]
    fn milho_bot_interrupts_a_burst_when_a_friend_or_a_wall_blocks_the_next_grain() {
        for friend in [true, false] {
            let mut g = milho_burst_fixture();
            g.update_teams(0.01);
            let hp = g.allies[0].hp;
            if friend {
                g.enemies[1].pos = Vec3::Z * 2.;
            } else {
                g.world.obstacles.push(Obstacle {
                    x: 0.,
                    z: 2.,
                    w: 2.,
                    d: 0.4,
                    base: 0.,
                    h: 3.,
                    shape: 0,
                });
            }
            // The burst cannot continue or damage either actor through the block.
            g.events.clear();
            g.update_teams(0.07);
            assert_eq!(g.enemies[0].wind, 0.);
            assert_eq!(g.allies[0].hp, hp);
            assert_eq!(g.enemies[1].hp, 150.);
            assert!(!g
                .events
                .iter()
                .any(|e| e.kind == "beam" || e.kind == "explosion"));
        }
    }

    fn pressure_bot(kind: &str, distance: f32) -> Game {
        let mut g = combat_bot();
        let pos = Vec3::Z * distance;
        g.player.pos = pos;
        g.player.spawn_protection = 0.;
        g.player.invulnerable = 0.;
        let z = &mut g.enemies[0];
        z.kind = kind.into();
        z.hero = data().plants.iter().find(|h| h.id == kind);
        z.set_equipment(false);
        z.hp = z.hp_max;
        z.last_aim = pos + Vec3::Y * 1.18;
        z.plan = Some(pos);
        z.via = None;
        z.tactic = Tactic::Attack;
        z.focus = Focus::Advance;
        z.awareness = Awareness {
            last_seen: Some(pos),
            has_visual: true,
            seen_at: g.time,
            contact: Some(Target::Player),
            ..Default::default()
        };
        z.ability = 10.;
        z.cd = 0.;
        g
    }

    #[test]
    fn escort_swing_tracks_the_same_visible_foe_then_commits() {
        let actor = Target::Enemy(0);
        let mut g = pressure_bot("marujo", 3.);
        g.mode = "escolta".into();
        let z = g.bot_mut(actor);
        z.hero = data().fighters.iter().find(|h| h.id == "marujo");
        z.set_equipment(false);
        z.shot_target = Some(Target::Player);
        z.wind = 0.2;
        g.player.pos.x = 0.9;
        g.move_bot(actor, 1. / 45.);
        let tracked = g.target_body(Target::Player);
        assert_eq!(g.bot(actor).last_aim, tracked);
        assert!(g.bot(actor).angle > 0. && g.bot(actor).angle < 0.14);
        g.player.pos.x = -1.;
        g.bot_mut(actor).wind = 0.08;
        g.move_bot(actor, 1. / 45.);
        assert_eq!(g.bot(actor).last_aim, tracked);
        g.bot_mut(actor).wind = 0.2;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 1.5,
            w: 3.,
            d: 0.3,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        g.move_bot(actor, 1. / 45.);
        assert_eq!(g.bot(actor).last_aim, tracked);
    }

    #[test]
    fn escort_swing_does_not_switch_from_a_decoy_to_its_owner() {
        let mut g = pressure_bot("ferreiro", 2.5);
        g.mode = "escolta".into();
        g.hero = data().plants.iter().find(|h| h.id == "pitaya").unwrap();
        g.artifacts_cast(&g.artifacts_preview());
        g.artifact_attack(Target::Player);
        let actor = Target::Enemy(0);
        let z = g.bot_mut(actor);
        z.hero = data().fighters.iter().find(|h| h.id == "ferreiro");
        z.set_equipment(false);
        z.target = Some(Target::Player);
        z.shot_target = Some(Target::Player);
        z.wind = 0.2;
        g.player.pos.x = 1.;
        let (_, decoy) = g.artifact_decoy(actor).unwrap();
        g.bot_mut(actor).last_aim = decoy;
        assert!(g.sees(g.bot(actor), Target::Player, COMBAT_VISION_RANGE));
        g.move_bot(actor, 1. / 45.);
        assert_eq!(g.bot(actor).last_aim, decoy);
    }

    #[test]
    fn escort_swing_keeps_pace_with_a_retreating_target() {
        let approach = |velocity: Vec3| {
            let mut g = pressure_bot("ferreiro", 3.58);
            g.mode = "escolta".into();
            g.player.velocity = velocity;
            let actor = Target::Enemy(0);
            let z = g.bot_mut(actor);
            z.hero = data().fighters.iter().find(|h| h.id == "ferreiro");
            z.set_equipment(false);
            z.shot_target = Some(Target::Player);
            z.wind = 0.2;
            z.phase = 0.;
            z.velocity = Vec3::Z * 4.;
            for _ in 0..4 {
                g.move_bot(actor, 1. / 45.);
                g.bot_mut(actor).wind -= 1. / 45.;
            }
            g.bot(actor).velocity.z
        };
        let still = approach(Vec3::ZERO);
        assert_eq!(approach(Vec3::X * 2.35), still);
        let following = approach(Vec3::Z * 2.35);
        assert!(following > still, "{following} vs {still}");
    }

    #[test]
    fn escort_guard_actually_steps_into_melee_reach() {
        for extra in [0.25, 1.35] {
            check_guard_swing(extra);
        }
    }

    fn check_guard_swing(extra: f32) {
        let mut g = combat_bot();
        g.mode = "escolta".into();
        g.mission.cart.attacking = false;
        g.mission.cart.countdown = 0.;
        g.mission.cart.pos = -Vec3::Z * 2.2;
        g.mission.cart.attackers = 1;
        let hero = data().fighters.iter().find(|h| h.id == "ferreiro").unwrap();
        let actor = Target::Enemy(0);
        let mut guard = g.squad_member(hero, false, 0);
        guard.spawn_protection = 0.;
        guard.pos = Vec3::ZERO;
        guard.angle = 0.;
        guard.target = Some(Target::Player);
        guard.cd = 0.;
        guard.ability = 8.;
        guard.hp = guard.hp_max;
        g.player.pos = Vec3::Z * (guard.d.range + extra);
        g.player.spawn_protection = 0.;
        g.enemies[0] = guard;
        let (order, pos) = g.escort_order(g.bot(actor), Some(g.player.pos)).unwrap();
        assert_eq!(order, Tactic::Capture);
        g.bot_mut(actor).plan = Some(pos);
        g.bot_mut(actor).tactic = order;
        let hp = g.player.hp;
        for _ in 0..90 {
            g.move_bot(actor, 1. / 45.);
            assert!(
                g.contesting_cart(g.bot(actor)),
                "{extra}: {:?}",
                g.bot(actor).pos
            );
            if g.bot(actor).wind > 0. {
                assert_eq!(g.bot(actor).shot_target, Some(Target::Player));
                g.bot_mut(actor).wind -= 1. / 45.;
                if g.bot(actor).wind <= 0. {
                    g.fire_bot(actor);
                    assert!(g.player.hp < hp);
                    return;
                }
            }
        }
        panic!("guard stopped before striking at {:?}", g.bot(actor).pos);
    }

    #[test]
    fn mint_bot_can_complete_a_shared_pulse_with_a_visible_heal_target() {
        use crate::aid::tests::{add_bot, team_arena};
        let mut g = team_arena();
        let mint = add_bot(&mut g, "hortela", true, Vec3::ZERO);
        let mate = add_bot(&mut g, "bambu", true, Vec3::Z * 5.);
        g.bot_mut(mint).hp -= 25.;
        g.bot_mut(mate).hp -= 28.;
        g.bot_mut(mint).plan = Some(Vec3::ZERO);
        let pair = |g: &Game| (g.bot(mint).hp, g.bot(mate).hp);
        let (own, other) = pair(&g);
        assert_eq!(g.bot_aid_target(mint, None), Some(mate));
        for _ in 0..30 {
            g.time += 1. / 45.;
            g.tick_orchard(1. / 45.);
            g.move_bot(mint, 1. / 45.);
        }
        assert_eq!(pair(&g), (own + 6., other + 6.));
        // Prioritize a direct emergency heal over another shared pulse.
        g.bot_mut(mate).hp = 10.;
        g.move_bot(mint, 1. / 45.);
        assert!(g.bot(mint).wind > 0.);
        assert_eq!(g.bot(mint).shot_target, Some(mate));
    }

    #[test]
    fn third_bamboo_shot_pierces_the_front_target_and_stops_at_the_shield() {
        let mut g = pressure_bot("bambu", 8.);
        g.hero = data().plants.iter().find(|h| h.id == "vitoria").unwrap();
        g.player.yaw = 0.;
        g.set_shield(Target::Player, true);
        let shield_hp = g.hand_shield(0, true).unwrap().hp;
        let player_hp = g.player.hp;
        let mut front = g.squad_member(g.hero, true, 0);
        front.pos = Vec3::Z * 4.;
        front.hp = front.hp_max;
        g.allies.push(front);

        let bot = &mut g.enemies[0];
        bot.shot_target = Some(Target::Player);
        bot.bonus_time = 2.;
        bot.wind_shots = 2;
        g.fire_bot(Target::Enemy(0));

        assert_eq!(g.enemies[0].wind_shots, 0);
        assert!(g.allies[0].hp < g.allies[0].hp_max);
        assert!(g.hand_shield(0, true).unwrap().hp < shield_hp);
        assert_eq!(g.player.hp, player_hp);

        g.set_shield(Target::Player, false);
        g.enemies[0].wind_shots = 2;
        g.fire_bot(Target::Enemy(0));
        assert!(g.player.hp < player_hp);

        let front_hp = g.allies[0].hp;
        g.set_shield(Target::Ally(0), true);
        g.enemies[0].wind_shots = 2;
        g.fire_bot(Target::Enemy(0));
        assert_eq!(g.enemies[0].wind_shots, 0);
        assert_eq!(g.allies[0].hp, front_hp);
    }

    #[test]
    fn low_cover_cone_gunners_aim_at_the_exposed_part_and_deal_damage() {
        let actor = Target::Enemy(0);
        for kind in ["pimenta", "roqueiro"] {
            let mut g = pressure_bot(kind, 10.);
            let z = &mut g.enemies[0];
            z.hero = data().fighters.iter().find(|h| h.id == kind).or(z.hero);
            z.d.height = 1.94;
            g.world.obstacles.push(Obstacle {
                x: 0.,
                z: 8.,
                w: 2.,
                d: 0.4,
                base: 0.,
                h: 1.35,
                shape: 0,
            });
            let body = g.target_body(Target::Player);
            assert!(!g.team_shot_clear(g.bot(actor), Vec3::ZERO, Target::Player, body));
            g.move_bot(actor, 1. / 60.);
            assert!(g.bot(actor).wind > 0., "{kind}");
            assert_eq!(g.bot(actor).last_aim, g.eye());
            let hp = g.player.hp;
            g.fire_bot(actor);
            assert!(g.player.hp < hp, "{kind} failed to hit the exposed head");
        }
    }

    #[test]
    fn low_cover_does_not_pin_a_gunner_returning_distant_fire() {
        let mut g = pressure_bot("abacaxi", 26.);
        g.world.walkable.clear();
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 2.,
            w: 1.6,
            d: 0.9,
            base: 0.,
            h: 1.48,
            shape: 0,
        });
        let foe = Target::Player;
        let z = &mut g.enemies[0];
        z.d.height = 1.96;
        z.awareness.incoming = Some((Vec3::Z * 18., g.time));
        let z = &g.enemies[0];
        assert!(g.sees(z, foe, COMBAT_VISION_RANGE));
        assert!(z.d.range < 26. && g.firing_reach(z, foe) >= 26.);
        assert!(g.team_firing_point(z, z.pos, foe).is_none());
        let mut quiet = z.clone();
        quiet.awareness.incoming = None;
        assert!(g
            .combat_spacing(&quiet, &quiet.awareness, Some(foe))
            .is_none());
        let mut memory = z.awareness.clone();
        memory.has_visual = false;
        assert!(g.combat_spacing(z, &memory, None).is_none());

        // An earlier flank may still clear the bale, but the attacker has
        // moved beyond the actual weapon limit from that destination.
        let mut moving = z.clone();
        let old = Vec3::new(6.5, 0., -4.);
        moving.plan = Some(old);
        moving.tactic = Tactic::Flank;
        moving.tactic_until = g.time + 1.;
        assert!(dist(old, g.player.pos) > g.firing_reach(z, foe));
        assert!(g.team_firing_point(z, old, foe).is_some());
        let (order, flank) = g
            .combat_spacing(&moving, &moving.awareness, Some(foe))
            .unwrap();
        assert_eq!(order, Tactic::Flank);
        assert!(g.world.walk_segment(z.pos, flank, z.d.radius, z.d.height));
        assert!(dist(flank, g.player.pos) <= g.firing_reach(z, foe));
        assert!(g.team_firing_point(z, flank, foe).is_some());

        let actor = Target::Enemy(0);
        g.decide_bot(actor);
        assert_eq!(g.bot(actor).tactic, Tactic::Flank);
        for tick in 0..85 {
            g.time += 1. / 60.;
            if tick % 9 == 8 {
                g.decide_bot(actor);
            }
            g.move_bot(actor, 1. / 60.);
            if g.bot(actor).wind > 0. {
                break;
            }
        }
        let z = g.bot(actor);
        assert!(
            z.pos.x.abs() > 0.8 && z.wind > 0.,
            "{:?} at {:?}",
            z.tactic,
            z.pos
        );
        assert_eq!(z.shot_target, Some(foe));
        assert!(g.team_engagement_lane(z, foe));
        g.fire_bot(actor);
        assert!(g.bot(actor).attack > 0.);
    }

    #[test]
    fn low_cover_blocks_the_hammer_until_the_bot_reaches_a_clear_flank() {
        let mut g = pressure_bot("ferreiro", 3.3);
        let actor = Target::Enemy(0);
        let foe = Target::Player;
        let z = &mut g.enemies[0];
        z.hero = data().fighters.iter().find(|h| h.id == z.kind);
        z.d.height = 1.97;
        g.world.walkable.clear();
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 1.65,
            w: 1.4,
            d: 0.4,
            base: 0.,
            h: 1.35,
            shape: 0,
        });
        let hp = g.player.hp;
        assert!(g.sees(g.bot(actor), foe, 5.));
        g.move_bot(actor, 1. / 60.);
        assert_eq!(g.bot(actor).wind, 0.);
        g.fire_bot(actor);
        assert_eq!(g.player.hp, hp);
        g.decide_bot(actor);
        let z = g.bot(actor);
        assert_eq!(z.tactic, Tactic::Flank);
        assert!(g.team_firing_point(z, z.plan.unwrap(), foe).is_some());
        for _ in 0..100 {
            g.time += 1. / 60.;
            g.move_bot(actor, 1. / 60.);
            if g.bot(actor).wind > 0. {
                break;
            }
        }
        assert!(g.bot(actor).pos.x.abs() > 0.7 && g.bot(actor).wind > 0.);
        g.fire_bot(actor);
        assert!(g.player.hp < hp);
    }

    #[test]
    fn claws_finish_a_three_hit_chain_and_restart_after_a_pause() {
        let mut g = pressure_bot("pitaya", 1.8);
        let actor = Target::Enemy(0);
        let m = melee("pitaya").unwrap();
        g.player.hp = 500.;
        let mut first = 0.;
        for (i, rhythm) in [1., 0.84, 1.5, 1., 1.].into_iter().enumerate() {
            let bot = g.bot_mut(actor);
            bot.cd = 0.;
            bot.wind = 0.;
            bot.pos = Vec3::ZERO;
            bot.angle = 0.;
            if i == 4 {
                bot.combo_cd = 0.;
            }
            g.move_bot(actor, 1. / 60.);
            let bot = g.bot_mut(actor);
            assert!((bot.wind - m.wind * rhythm).abs() < 0.001, "swing {i}");
            bot.cd = bot.cadence;
            let recovery = bot.cd;
            let before = g.player.hp;
            g.fire_bot(actor);
            let loss = before - g.player.hp;
            assert!(loss > 0.);
            if i == 0 {
                first = loss;
            }
            let factor = if i == 2 { 1.6 } else { 1. };
            assert!((loss - first * factor).abs() < 0.01, "damage {i}");
            assert!(
                (g.bot(actor).cd - recovery * rhythm).abs() < 0.001,
                "recovery {i}"
            );
        }
    }

    #[test]
    fn melee_closes_a_visible_gap_without_speeding_up_the_swing_or_the_wounded() {
        for kind in ["dioneia", "ferreiro"] {
            let pace = |distance, health| {
                let mut g = pressure_bot(kind, distance);
                g.world.walkable.clear();
                g.world.bases = None;
                let z = &mut g.enemies[0];
                z.hero = data()
                    .plants
                    .iter()
                    .chain(&data().fighters)
                    .find(|h| h.id == kind);
                z.set_equipment(false);
                z.hp = z.hp_max * health;
                z.cd = 2.;
                for _ in 0..15 {
                    g.move_bot(Target::Enemy(0), 1. / 60.);
                }
                assert!(g.enemies[0].motion.jump.is_none());
                g.enemies[0].velocity.z
            };
            // Stay outside Dina's interception leap to measure ground speed.
            let close = pace(9.5, 1.);
            assert!(close > pace(9.5, 0.3) + 0.4, "{kind} wounded");
            assert!(close > pace(15., 1.) + 0.4, "{kind} distant");
            assert!(pace(2.45, 1.) < close * 0.5, "{kind} in reach");
        }
    }

    #[test]
    fn distant_contact_is_visible_to_a_short_weapon_and_prompts_a_protected_approach() {
        let mut g = pressure_bot("pimenta", 26.);
        g.hero = data().plants.iter().find(|h| h.id == "bambu").unwrap();
        g.world.half = [42., 42.];
        g.world.bases = None;
        g.world.walkable.clear();
        g.world.obstacles.push(Obstacle {
            x: 3.,
            z: 4.,
            w: 2.8,
            d: 2.,
            base: 0.,
            h: 3.5,
            shape: 0,
        });
        let who = Target::Enemy(0);
        g.bot_mut(who).awareness = Awareness::default();
        g.bot_mut(who).target = None;
        g.decide_bot(who);
        assert!(g.bot(who).awareness.has_visual);
        assert!(g.bot(who).target.is_none(), "reagiu antes do aviso");
        g.time += 0.4;
        g.decide_bot(who);
        let bot = g.bot(who);
        assert_eq!(bot.target, Some(Target::Player));
        assert_eq!(bot.tactic, Tactic::Flank);
        let goal = bot.plan.unwrap();
        assert!(dist(goal, g.player.pos) < dist(bot.pos, g.player.pos));
        assert!(
            !line_of_sight(
                &g.world.obstacles,
                goal + Vec3::Y * (bot.d.height * 0.65),
                g.target_body(Target::Player) + Vec3::Y * 0.2,
            ),
            "plano exposto: {goal:?}"
        );
        assert!(!g.team_ready_lane(bot));
        g.bot_mut(who).cd = 0.;
        g.move_bot(who, 1. / 60.);
        assert_eq!(g.bot(who).wind, 0.);
        assert_eq!(g.bot(who).shot_target, None);

        // A new position behind the wall is unknown until actually seen.
        let remembered = g.player.pos;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 12.,
            w: 24.,
            d: 0.5,
            base: 0.,
            h: 4.,
            shape: 0,
        });
        g.player.pos += Vec3::X * 5.;
        g.time += 0.25;
        g.decide_bot(who);
        assert!(g.bot(who).target.is_none());
        assert_eq!(g.bot(who).awareness.last_seen, Some(remembered));
        assert_eq!(g.bot(who).wind, 0.);
    }

    #[test]
    fn independent_noise_behind_a_flanker_can_overrule_a_distant_memory() {
        let mut g = pressure_bot("pimenta", 26.);
        let who = Target::Enemy(0);
        g.world.bases = None;
        g.world.walkable.clear();
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 4.,
            w: 3.,
            d: 0.5,
            base: 0.,
            h: 4.,
            shape: 0,
        });
        let angle = Vec3::X * 4.;
        let z = &mut g.enemies[0];
        assert!(z.d.range + 1. < 26.);
        z.tactic = Tactic::Flank;
        z.tactic_until = g.time + 1.5;
        z.plan = Some(angle);
        z.velocity = Vec3::X * 2.;
        g.time += 0.20;
        g.noise(-Vec3::X * 7., 18., true);
        g.decide_bot(who);
        let z = g.bot(who);
        assert!(z.target.is_none() && !z.awareness.has_visual);
        assert!(z.awareness.last_heard.is_some_and(|p| p.x < -4.));
        assert_ne!(z.plan, Some(angle));
        assert!(
            z.plan.is_some_and(|p| p.x < 0.),
            "{:?} {:?}",
            z.plan,
            z.tactic
        );
    }

    #[test]
    fn brief_occlusion_does_not_reverse_a_gunner_already_moving_to_a_side_angle() {
        let mut g = pressure_bot("melancia", 9.);
        let who = Target::Enemy(0);
        g.world.bases = None;
        g.world.walkable.clear();
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 4.,
            w: 1.6,
            d: 0.5,
            base: 0.,
            h: 4.,
            shape: 0,
        });
        let angle = Vec3::X * 4.;
        let z = &mut g.enemies[0];
        assert!(z.d.range > 9.);
        z.tactic = Tactic::Flank;
        z.tactic_until = g.time + 1.5;
        z.plan = Some(angle);
        z.velocity = Vec3::X * 2.;
        g.player.pos.x = -1.;
        g.time += 0.20;
        g.decide_bot(who);
        let z = g.bot(who);
        assert!(z.target.is_none() && !z.awareness.has_visual);
        assert_eq!(z.awareness.last_seen, Some(Vec3::Z * 9.));
        assert_eq!(z.tactic, Tactic::Flank);
        assert_eq!(z.plan, Some(angle));
        g.move_bot(who, 1. / 60.);
        assert!(g.bot(who).velocity.x > 0. && g.bot(who).wind == 0.);
        // Move on if the opponent doesn't return. Don't extend the order
        // with every refresh or acquire them through the wall.
        g.time += 0.85;
        g.decide_bot(who);
        assert!(g.bot(who).target.is_none());
        assert_ne!(g.bot(who).plan, Some(angle));
    }

    #[test]
    fn distant_contact_with_no_weapon_advantage_allows_direct_advance() {
        let mut g = pressure_bot("pimenta", 26.);
        g.hero = data().fighters.iter().find(|h| h.id == "marujo").unwrap();
        g.world.half = [42., 42.];
        g.world.bases = None;
        g.world.walkable.clear();
        let who = Target::Enemy(0);
        g.decide_bot(who);
        let bot = g.bot(who);
        assert_eq!(bot.target, Some(Target::Player));
        assert_eq!(bot.tactic, Tactic::Attack);
        assert_eq!(bot.plan, Some(g.player.pos));
        assert!(!g.team_ready_lane(bot));
    }

    #[test]
    fn distant_contact_guides_the_allied_squad_and_uses_only_visible_threats() {
        let mut g = combat_bot();
        g.world.half = [42., 42.];
        g.world.bases = None;
        g.world.walkable.clear();
        g.allies.clear();
        g.enemies.clear();
        let hero = data().plants.iter().find(|h| h.id == "pimenta").unwrap();
        let mut allied = g.squad_member(hero, true, 0);
        allied.hp = allied.hp_max;
        allied.angle = 0.;
        allied.damage_at = -100.;
        g.allies.push(allied);
        let hero = data().fighters.iter().find(|h| h.id == "marujo").unwrap();
        for p in [Vec3::Z * 26., Vec3::new(10., 0., 24.)] {
            let mut rival = g.squad_member(hero, false, g.enemies.len());
            rival.hp = rival.hp_max;
            rival.pos = p;
            g.enemies.push(rival);
        }
        let who = Target::Ally(0);
        let target = Target::Enemy(0);
        let foes = [target, Target::Enemy(1)];
        g.world.obstacles.push(Obstacle {
            x: 5.,
            z: 12.,
            w: 2.,
            d: 1.,
            base: 0.,
            h: 4.,
            shape: 0,
        });
        assert!(g.sees(g.bot(who), target, COMBAT_VISION_RANGE));
        assert!(!g.sees(g.bot(who), foes[1], COMBAT_VISION_RANGE));
        assert!(g
            .prepare_team_approach(g.bot(who), g.target_pos(target), &foes)
            .is_none());
        g.world.obstacles.clear();
        assert!(g
            .prepare_team_approach(g.bot(who), g.target_pos(target), &foes)
            .is_some());
        g.decide_bot(who);
        assert!(g.bot(who).awareness.has_visual);
        g.time += 0.4;
        g.decide_bot(who);
        assert_eq!(g.bot(who).tactic, Tactic::Flank);
        assert!(g.bot(who).target.is_some());
        assert!(!g.team_ready_lane(g.bot(who)));
    }

    #[test]
    fn exposed_corner_on_the_way_to_a_clear_cart_never_sends_a_gunner_into_the_wall() {
        let mut g = pressure_bot("abacaxi", 13.);
        g.mode = "escolta".into();
        g.world.walkable.clear();
        g.world.bases = None;
        g.world.obstacles.clear();
        let mut z = g.enemies[0].clone();
        z.tactic = Tactic::Capture;
        z.pos = Vec3::Z * (4. + z.d.radius + 0.65);
        z.via = Some(Vec3::Z * 3.5);
        let goal = z.pos + Vec3::X * 8.;
        g.field("hail", Vec3::ZERO, 4., 5., "#f00", 15., 13);
        g.fields[0].bot_side = Some(true);
        g.fields[0].life = 4.;
        let toward = Vec3::NEG_Z;
        let around = g.adjust_team_step(&mut z, toward, goal);
        assert!(
            around.x > 0.6,
            "free detour should remain available: {around:?}"
        );
        // The cart is outside the hail. Its approach is at the foot of a
        // wall, inside the hail, and the route to the right is now closed.
        g.world.obstacles.push(Obstacle {
            x: z.d.radius + 0.4,
            z: z.pos.z,
            w: 0.7,
            d: 2.2,
            base: 0.,
            h: 4.,
            shape: 0,
        });
        for approach_speed in [0., 1.8, 3.5] {
            z.velocity = toward * approach_speed;
            let step = g.adjust_team_step(&mut z, toward, goal);
            assert!(step.length() < 0.1, "hold at the safe edge: {step:?}");
        }
        // Before the next decision, braking is safer than hitting the
        // wall. On replanning, take the open path around its outer edge.
        z.velocity = Vec3::ZERO;
        z.plan = Some(goal);
        z.target = None;
        z.shot_target = None;
        g.player.hp = 0.;
        let mut runner = z.clone();
        for i in 0..180 {
            if i % 10 == 0 {
                let via = if i == 0 {
                    z.via
                } else {
                    g.combat_waypoint(&runner, goal)
                };
                runner.via = via.map(|p| g.escort_approach(&runner, runner.tactic, p, goal));
                if i == 0 {
                    assert!(runner.via.unwrap().z > z.pos.z);
                }
            }
            g.enemies[0] = runner;
            g.time += 1. / 60.;
            g.move_bot(Target::Enemy(0), 1. / 60.);
            runner = g.enemies[0].clone();
            assert!(!g.hazard_at(runner.pos, runner.d.radius, runner.ally));
            if dist(runner.pos, goal) < 1.2 {
                break;
            }
        }
        assert!(
            dist(runner.pos, goal) < 1.2,
            "still waiting at {:?}",
            runner.pos
        );
        let via = z.via.unwrap();
        // The far leg of the detour must not run through another hazard.
        g.field(
            "mist",
            z.pos + Vec3::X * 4. + Vec3::Z * 1.6,
            2.,
            4.,
            "#f00",
            15.,
            14,
        );
        g.fields[1].bot_side = Some(true);
        g.fields[1].life = 3.;
        assert_eq!(g.escort_approach(&z, z.tactic, via, goal), via);
        // A second field entirely screened by a wall cannot hurt the
        // runner on the open side of the wall.
        g.fields[1].pos = z.pos + Vec3::X * 4. + Vec3::Z * 4.4;
        g.fields[1].r = 3.3;
        assert_eq!(g.escort_approach(&z, z.tactic, via, goal), via);
        g.world.obstacles.push(Obstacle {
            x: 4.,
            z: z.pos.z + 3.3,
            w: 6.,
            d: 0.3,
            base: 0.,
            h: 4.,
            shape: 0,
        });
        let screened = g.escort_approach(&z, z.tactic, via, goal);
        assert!(
            screened.z > z.pos.z && screened.z < z.pos.z + 2.4,
            "{screened:?}"
        );
        g.fields[1].life = 0.;
        assert_eq!(g.escort_approach(&z, z.tactic, via, goal), screened);
        g.fields[0].life = 0.;
        assert_eq!(g.escort_approach(&z, z.tactic, via, goal), via);
        assert_eq!(g.adjust_team_step(&mut z, toward, goal), toward);
    }

    #[test]
    fn team_gunner_does_not_return_to_a_live_field_over_the_capture_point() {
        let mut g = pressure_bot("abacaxi", 13.);
        g.mode = "dominio".into();
        g.mission.zones = vec![Zone::default(); 3];
        g.world.walkable.clear();
        g.player.hp = 0.;
        let who = Target::Enemy(0);
        let z = g.bot_mut(who);
        z.pos = Vec3::X * 3.;
        z.angle = std::f32::consts::FRAC_PI_2;
        z.target = None;
        z.awareness = Awareness::default();
        z.tactic = Tactic::Capture;
        z.plan = Some(Vec3::ZERO);
        g.field("mist", Vec3::ZERO, 4., 5., "#f00", 15., 23);
        g.fields[0].bot_side = Some(true);
        g.fields[0].life = 4.6;
        let reach = 4. + g.bot(who).d.radius;
        let dt = 1. / 60.;
        let mut escaped = false;
        for i in 0..240 {
            g.time += dt;
            if i % 12 == 0 {
                g.decide_bot(who);
            }
            g.move_bot(who, dt);
            let distance = dist(g.bot(who).pos, Vec3::ZERO);
            escaped |= distance > reach + 0.15;
            if escaped {
                assert!(distance >= reach, "voltou ao campo no quadro {i}");
            }
        }
        assert!(escaped);

        g.fields.clear();
        for i in 0..120 {
            g.time += dt;
            if i % 12 == 0 {
                g.decide_bot(who);
            }
            g.move_bot(who, dt);
        }
        assert!(g.at_zone(g.bot(who).pos, g.bot(who).d.height, Vec3::ZERO));
    }

    #[test]
    fn two_allies_meeting_at_the_ruins_corner_leave_each_other_room() {
        let mut g = Game::new(
            Config {
                map: "ruinas".into(),
                mode: "escolta".into(),
                ..Default::default()
            },
            61,
        );
        g.time = 80.;
        g.enemies.clear();
        g.allies.clear();
        for (id, x, z, wx, wz) in [
            ("ferreiro", -3.286, 9.340, -3.70, 8.70),
            ("bomba", -3.987, 8.468, -3.61, 9.055),
        ] {
            let mut a = g.squad_member(
                data().fighters.iter().find(|h| h.id == id).unwrap(),
                false,
                g.enemies.len(),
            );
            a.hp = a.hp_max;
            a.pos = Vec3::new(x, 0., z);
            assert!(
                a.valid()
                    && g.world
                        .can_stand_height(a.pos, a.d.radius - 0.001, a.d.height)
            );
            a.via = Some(Vec3::new(wx, 0., wz));
            a.plan = Some(a.pos + (a.via.unwrap() - a.pos) * 8.);
            a.tactic = Tactic::Defend;
            a.stuck_time = 0.32;
            a.spawn_protection = 0.;
            g.enemies.push(a);
        }
        let mut yielding = g.enemies[1].clone();
        let mut first = g.enemies[0].clone();
        let through = (first.pos - yielding.pos).normalize();
        let goal = yielding.plan.unwrap();
        let opposite = first.plan.unwrap();
        assert_eq!(g.adjust_team_step(&mut first, -through, opposite), -through);
        // A teammate already clearing the gap needs no extra detour.
        g.enemies[0].velocity = -through * 2.;
        assert_eq!(g.adjust_team_step(&mut yielding, through, goal), through);
        g.enemies[0].velocity = Vec3::ZERO;
        let step = g.adjust_team_step(&mut yielding, through, goal);
        assert!(
            step.dot(through) < 0.,
            "pushing into the teammate: {step:?}"
        );
        yielding.pos += step * 0.1;
        yielding.stuck_time = 0.;
        assert!(g.adjust_team_step(&mut yielding, through, goal).dot(step) > 0.7);
        // A wounded teammate has priority even with a higher ID.
        g.enemies[1].tactic = Tactic::Retreat;
        g.enemies[1].hp *= 0.2;
        let mut escaping = g.enemies[1].clone();
        assert_eq!(g.adjust_team_step(&mut escaping, through, goal), through);
        let step = g.adjust_team_step(&mut first, -through, opposite);
        assert!(step.dot(through) > 0., "blocking the exit: {step:?}");

        g.enemies[0].pos = Vec3::X * 8.;
        assert_eq!(g.adjust_team_step(&mut yielding, through, goal), through);
    }

    #[test]
    fn steady_order_opens_a_lane_for_a_teammate_leaving_damage() {
        let mut g = pressure_bot("bambu", 13.);
        g.world.walkable.clear();
        g.field("mist", Vec3::ZERO, 4., 5., "#f00", 15., 23);
        g.fields[0].bot_side = Some(true);
        g.fields[0].life = 4.5;
        let mut rear = g.enemies[0].clone();
        rear.id += 20;
        let front = &mut g.enemies[0];
        front.pos = Vec3::Z * (4. + front.d.radius + 0.2);
        front.velocity = Vec3::Z * 0.3;
        rear.pos = front.pos + Vec3::Z * (front.d.radius + rear.d.radius + 0.12);
        let approach = -Vec3::Z;
        let pass = g.adjust_team_step(&mut rear, approach, Vec3::ZERO);
        assert!(pass.x.abs() > 0.65 && pass.z >= 0., "pass={pass:?}");
        rear.pos += pass * 0.16;
        rear.velocity = pass;
        let follow = g.adjust_team_step(&mut rear, approach, Vec3::ZERO);
        assert!(pass.dot(follow) > 0.8);
        assert_eq!(
            g.adjust_team_step(&mut rear, Vec3::Z, Vec3::Z * 10.),
            Vec3::Z
        );
        g.fields[0].life = 0.;
        assert_eq!(
            g.adjust_team_step(&mut rear, approach, Vec3::ZERO),
            approach
        );
    }

    #[test]
    fn steady_order_finishes_a_safe_exit_just_beyond_a_live_field() {
        let mut g = pressure_bot("abacaxi", 13.);
        g.world.walkable.clear();
        g.field("mist", Vec3::ZERO, 4., 5., "#f00", 15., 23);
        g.fields[0].bot_side = Some(true);
        g.fields[0].life = 4.5;
        let mut z = g.enemies[0].clone();
        z.pos = Vec3::X * (4. + z.d.radius - 0.30);
        let end = g.escape_field(&z).unwrap();
        z.pos.x += 0.36;
        z.tactic = Tactic::Retreat;
        z.plan = Some(end);
        assert_eq!(g.escape_field(&z), Some(end));
        z.plan = Some(-end);
        assert_eq!(g.escape_field(&z), None);
        z.plan = Some(end);
        g.fields.clear();
        assert_eq!(g.escape_field(&z), None);
    }

    #[test]
    fn team_gunner_walks_around_a_live_field_to_a_clear_objective() {
        let mut g = pressure_bot("abacaxi", 13.);
        g.world.walkable.clear();
        g.player.hp = 0.;
        let who = Target::Enemy(0);
        let z = g.bot_mut(who);
        let goal = Vec3::X * 8.;
        z.pos = Vec3::X * -8.;
        z.angle = std::f32::consts::FRAC_PI_2;
        z.target = None;
        z.tactic = Tactic::Capture;
        z.plan = Some(goal);
        g.field("mist", Vec3::ZERO, 4., 5., "#f00", 15., 23);
        g.fields[0].bot_side = Some(true);
        g.fields[0].life = 4.6;
        let reach = 4. + g.bot(who).d.radius;
        let dt = 1. / 60.;
        for i in 0..480 {
            g.time += dt;
            g.move_bot(who, dt);
            assert!(
                dist(g.bot(who).pos, Vec3::ZERO) >= reach,
                "entrou no campo ao contorná-lo no quadro {i}: {:?}",
                g.bot(who).pos
            );
        }
        assert!(dist(g.bot(who).pos, goal) < 1.6, "{:?}", g.bot(who).pos);
    }

    #[test]
    fn leaving_mist_can_take_several_steps_around_nearby_hail() {
        // Recorded at the crossroads in the buried gardens. No single
        // collision step can clear the mist, but a path around the hail
        // leads out without exposing the defender to the second attack.
        let mut g = pressure_bot("abacaxi", 8.);
        g.world.bases = None;
        g.world.walkable.clear();
        g.world.obstacles.clear();
        let mut z = g.enemies[0].clone();
        z.d.radius = 0.55;
        z.pos = Vec3::new(2.41, 0., -0.49);
        z.tactic = Tactic::Retreat;
        z.plan = Some(Vec3::new(-1.66, 0., -0.16));
        let mist = Vec3::new(4.906, 0., -2.855);
        let hail = Vec3::new(-0.114, 0., 5.268);
        g.field("hail", hail, 5., 3., "#f00", 15., 23);
        g.field("mist", mist, 5.5, 5., "#f00", 15., 24);
        for f in &mut g.fields {
            f.bot_side = Some(true);
            f.life -= 0.5;
        }
        for _ in 0..21 {
            let goal = z.plan.unwrap();
            let desired = flat(goal - z.pos).normalize_or_zero();
            let step = g.adjust_team_step(&mut z, desired, goal);
            let before = dist(z.pos, mist);
            z.pos += step * 0.22;
            assert!(dist(z.pos, hail) >= 5. + z.d.radius);
            assert!(
                dist(z.pos, mist) > before,
                "trapped at {:?}, step {:?}",
                z.pos,
                step
            );
            if !g.hazard_at(z.pos, z.d.radius, z.ally) {
                return;
            }
        }
        panic!("did not leave the mist");
    }

    #[test]
    fn team_gunner_keeps_a_safe_exit_until_a_new_warning_obstructs_it() {
        let mut g = pressure_bot("abacaxi", 13.);
        g.world.walkable.clear();
        let who = Target::Enemy(0);
        let z = g.bot_mut(who);
        z.pos = Vec3::X * 2.;
        let exit = Vec3::X * (5. + z.d.radius) + Vec3::Z * 0.3;
        z.tactic = Tactic::Retreat;
        z.plan = Some(exit);
        g.field("mist", Vec3::ZERO, 4., 5., "#f00", 15., 23);
        g.fields[0].bot_side = Some(true);
        g.fields[0].life = 4.6;
        assert_eq!(g.escape_field(g.bot(who)), Some(exit));
        g.field("mist", exit, 1.2, 5., "#f00", 15., 24);
        g.fields[1].bot_side = Some(true);
        g.fields[1].life = 4.6;
        let next = g.escape_field(g.bot(who)).expect("saída livre dos campos");
        assert_ne!(next, exit);
        assert!(!g.hazard_at(next, g.bot(who).d.radius, false));
    }

    #[test]
    fn pimenta_bot_flame_hits_each_visible_rival_once_but_not_friends() {
        let mut g = pressure_bot("pimenta", 5.);
        g.player.hp = 0.;
        g.player.down = f32::INFINITY;
        let target = Target::Enemy(0);
        let mut other = g.bot(target).clone();
        other.hp = 150.;
        other.hp_max = 150.;
        other.ally = true;
        for (i, pos) in [
            Vec3::Z * 5.,
            Vec3::new(1.2, 0., 5.),
            Vec3::new(-1.2, 0., 5.),
            Vec3::new(3.2, 0., 5.),
            Vec3::Z * 13.,
            Vec3::new(1.5, 0., 5.),
        ]
        .into_iter()
        .enumerate()
        {
            other.pos = pos;
            other.id = 920 + i as u64;
            other.spawn_protection = if i == 5 { 3. } else { 0. };
            g.allies.push(other.clone());
        }
        other.ally = false;
        other.id = 926;
        other.pos = Vec3::Z * 3.; // Right across the flame axis.
        other.spawn_protection = 0.;
        g.enemies.push(other);
        g.world.obstacles.push(Obstacle {
            x: -0.75,
            z: 3.3,
            w: 0.26,
            d: 1.6,
            base: 0.,
            h: 3.,
            shape: 0,
        });
        g.enemies[0].shot_target = Some(Target::Ally(0));
        g.enemies[0].last_aim = g.target_body(Target::Ally(0));
        g.events.clear();
        g.fire_bot(target);
        let damage = 14. * g.d.damage.max(1.);
        assert!((150. - g.allies[0].hp - damage).abs() < 0.001);
        assert!((150. - g.allies[1].hp - damage).abs() < 0.001);
        assert!(g.allies[2..].iter().all(|a| a.hp == 150.));
        assert_eq!(g.enemies[1].hp, 150.);
        assert!((g.enemies[0].surge.charge - 2. * damage * 0.063).abs() < 0.001);
        let flame = g.events.iter().find(|e| e.kind == "beam").unwrap();
        assert_eq!(flame.style, "fire");
        assert_eq!(flame.value, 0.226);
        assert_eq!(flame.r, g.enemies[0].d.range * 1.12);
        assert_eq!(g.events.iter().filter(|e| e.kind == "beam").count(), 1);
    }

    #[test]
    fn brasa_reaches_the_outer_cone_with_falloff_but_cannot_shoot_past_it() {
        let mut hits = Vec::new();
        for gap in [5., 10., 13.] {
            let mut g = pressure_bot("pimenta", gap);
            g.enemies[0].shot_target = Some(Target::Player);
            let hp = g.player.hp;
            g.fire_bot(Target::Enemy(0));
            hits.push(hp - g.player.hp);
        }
        assert!(hits[0] > hits[1] && hits[1] > 0.);
        assert_eq!(hits[2], 0.);
    }

    #[test]
    fn flankers_land_at_a_usable_distance_for_their_weapon() {
        let who = Target::Enemy(0);
        for kind in ["pimenta", "pitaya", "dioneia"] {
            let mut g = pressure_bot(kind, 6.);
            for _ in 0..45 {
                g.travel(who, Vec3::Z * 4., 4., true, 1. / 60.);
                if g.bot(who).pos.y <= 0.01 {
                    break;
                }
            }
            let z = g.bot(who);
            let gap = dist(z.pos, g.player.pos);
            if let Some(melee) = melee(kind) {
                assert!(gap <= melee.reach, "{kind} landed at {gap}");
            } else {
                assert!(gap >= close_firing_distance(z), "{kind} landed at {gap}");
            }
        }
    }

    #[test]
    fn pimenta_bot_closes_to_the_radius_of_a_ready_surge() {
        let target = Target::Enemy(0);
        let mut g = pressure_bot("pimenta", 6.);
        g.enemies[0].surge.charge = 100.;
        g.enemies[0].cd = 10.;
        g.enemies[0].phase = -g.time * 1.28;
        for _ in 0..120 {
            g.move_bot(target, 1. / 60.);
        }
        let gap = dist(g.bot(target).pos, g.player.pos);
        assert!(
            (close_firing_distance(g.bot(target))..=surge("pimenta").radius).contains(&gap),
            "{gap}"
        );
        g.maybe_bot_surge(target);
        assert!(g.bot(target).surge.active());
    }

    #[test]
    fn surge_does_not_mime_a_skill_or_hide_a_later_cast() {
        let mut z = Enemy::default();
        z.kind = "lirio".into();
        z.special = 1.;
        assert_eq!(z.bot_skill_pose(), 1.);
        z.surge.remaining = surge(&z.kind).seconds;
        assert_eq!(z.bot_skill_pose(), 0.);
        z.special -= BOT_GESTURE_DECAY * 0.1;
        z.surge.remaining -= 0.1;
        assert_eq!(z.bot_skill_pose(), 0.);
        z.special = 1.;
        assert_eq!(z.bot_skill_pose(), 1.);
    }

    #[test]
    fn reaction_sweep_resolves_current_contacts_after_the_first_target_falls() {
        let mut g = combat_bot();
        let mut first = g.enemies[0].clone();
        first.ally = true;
        first.hp = 0.;
        g.allies.push(first);
        g.player.pos = Vec3::Z * 2.;
        g.player.spawn_protection = 0.;
        g.player.invulnerable = 0.;
        let attacker = &mut g.enemies[0];
        attacker.hero = data().plants.iter().find(|h| h.id == "vitoria");
        attacker.kind = "vitoria".into();
        attacker.set_equipment(false);
        attacker.shot_target = Some(Target::Ally(0));
        let hp = g.player.hp;
        g.fire_bot(Target::Enemy(0));
        assert!(g.player.hp < hp);
    }

    #[test]
    fn reaction_flankers_take_a_reachable_side_before_melee_range() {
        for id in ["pitaya", "dioneia"] {
            let mut g = combat_bot();
            let who = Target::Enemy(0);
            g.player.pos = Vec3::Z * 6.;
            g.player.spawn_protection = 0.;
            let attacker = g.bot_mut(who);
            attacker.hero = data().plants.iter().find(|h| h.id == id);
            attacker.kind = id.into();
            attacker.squad = 0;
            attacker.set_equipment(false);
            let mut seen = g.perceive(g.bot(who), &[Target::Player], 20.);
            seen.react_at = 0.;
            g.bot_mut(who).awareness = seen;
            g.decide_bot(who);
            let z = g.bot(who);
            assert_eq!(z.tactic, Tactic::Flank, "{id}");
            let end = z.plan.unwrap();
            assert!(end.x.abs() > 1. && dist(end, g.player.pos) <= z.d.range);
            g.player.pos = Vec3::Z * 2.;
            g.decide_bot(who);
            assert_eq!(g.bot(who).tactic, Tactic::Attack);
        }
    }

    #[test]
    fn reaction_lost_before_confirmation_gives_no_live_target_or_firing_order() {
        let mut g = combat_bot();
        let t = Target::Enemy(0);
        g.player.spawn_protection = 0.;
        g.bot_mut(t).awareness = Awareness::default();
        g.decide_bot(t);
        let a = &g.bot(t).awareness;
        assert!(a.has_visual && a.react_at > g.time);
        g.time = a.react_at + 0.001;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 4.,
            w: 10.,
            d: 0.5,
            h: 5.,
            base: 0.,
            shape: 0,
        });
        g.player.pos.x = 4.;
        g.decide_bot(t);
        let z = g.bot(t);
        assert!(!z.awareness.has_visual);
        assert_eq!(z.target, None);
        assert_ne!(z.plan, Some(g.player.pos));
        assert!(!matches!(z.tactic, Tactic::Attack | Tactic::Flank));
    }

    #[test]
    fn reaction_turn_and_callout_wait_for_the_same_sighting() {
        let mut g = combat_bot();
        g.player.pos = Vec3::new(7., 0., 8.);
        let t = Target::Enemy(0);
        let z = &mut g.enemies[0];
        z.target = None;
        z.shot_target = None;
        z.plan = Some(Vec3::Z * 7.);
        z.tactic = Tactic::Patrol;
        z.patrol_goal = z.plan;
        z.awareness = Awareness::default();
        let mut listener = z.clone();
        listener.id += 100;
        listener.pos.x = -3.;
        g.decide_bot(t);
        let react = g.bot(t).awareness.react_at;
        assert!(react > g.time && g.bot(t).awareness.has_visual);
        assert_eq!(g.bot(t).tactic, Tactic::Patrol);
        assert_eq!(g.bot(t).plan, Some(Vec3::Z * 7.));
        assert_eq!(g.bot(t).awareness.memory(g.time), None);
        assert!(g.perceive(&listener, &[], 0.).last_heard.is_none());
        g.time = react + 0.001;
        g.decide_bot(t);
        assert_eq!(g.bot(t).target, Some(Target::Player));
        assert_eq!(g.bot(t).awareness.memory(g.time), Some(g.player.pos));
        assert_eq!(
            g.perceive(&listener, &[], 0.).last_heard,
            Some(g.player.pos)
        );
    }

    #[test]
    fn reaction_chord_crosses_friends_and_pushes_visible_rivals_on_the_third_beat() {
        let mut g = combat_bot();
        let t = Target::Enemy(0);
        g.player.spawn_protection = 0.;
        g.player.invulnerable = 0.;
        let z = &mut g.enemies[0];
        z.kind = "roqueiro".into();
        z.hero = data().fighters.iter().find(|h| h.id == z.kind);
        z.set_equipment(false);
        z.shot_target = Some(Target::Player);
        let mut friend = z.clone();
        friend.id = 881;
        friend.pos = Vec3::Z * 4.;
        g.enemies.push(friend.clone());
        for (i, x) in [1.43, -1.6, 6.2, 0.9].into_iter().enumerate() {
            let mut plant = friend.clone();
            plant.id = 900 + i as u64;
            plant.hp = 150.;
            plant.ally = true;
            plant.pos = Vec3::new(x, 0., 8.);
            if i == 3 {
                plant.spawn_protection = 2.;
            }
            g.allies.push(plant);
        }
        g.world.obstacles.push(Obstacle {
            x: -0.86,
            z: 4.,
            w: 0.78,
            d: 1.3,
            base: 0.,
            h: 3.,
            shape: 0,
        });
        let player_hp = g.player.hp;
        assert!(!g.friendly_in_lane(&g.enemies[0], Vec3::ZERO, g.player.pos + Vec3::Y));
        for beat in 1..=3 {
            let hp = g.allies[0].hp;
            g.fire_bot(t);
            assert!(g.allies[0].hp < hp, "alvo lateral, acorde {beat}");
            assert_eq!(g.enemies[1].hp, friend.hp);
            assert!(g.allies[1..].iter().all(|a| a.hp == 150. && a.pos.z == 8.));
            assert_eq!(g.player.pos.z, 8.);
            assert_eq!(g.allies[0].pos.z, 8.);
            assert_eq!(g.player.impulse.moving(), beat == 3);
            assert_eq!(g.allies[0].impulse.moving(), beat == 3);
        }
        for _ in 0..6 {
            g.advance_impulses(1. / 60.);
            g.move_player(1. / 60., &Input::default());
        }
        assert!((8.1..9.74).contains(&g.player.pos.z));
        assert!((8.1..9.74).contains(&g.allies[0].pos.z));
        assert!(g.allies[1..].iter().all(|a| a.pos.z == 8.));
        assert!(g.player.hp < player_hp);
        assert!(g.enemies[0].surge.charge > 0.);
    }

    #[test]
    fn surge_archer_shortens_the_actual_draw() {
        let mut draws = Vec::new();
        for seconds in [0., 6.] {
            let mut g = combat_bot();
            g.player.spawn_protection = 0.;
            let z = &mut g.enemies[0];
            z.kind = "arqueiro".into();
            z.hero = data().fighters.iter().find(|h| h.id == z.kind);
            z.set_equipment(false);
            z.cd = 0.;
            z.surge.remaining = seconds;
            z.plan = Some(g.player.pos);
            z.tactic = Tactic::Attack;
            z.awareness = Awareness {
                last_seen: Some(g.player.pos),
                seen_at: g.time,
                has_visual: true,
                contact: Some(Target::Player),
                ..Default::default()
            };
            g.move_bot(Target::Enemy(0), 1. / 60.);
            draws.push(g.enemies[0].wind);
        }
        assert!(draws[1] > 0. && draws[1] < draws[0], "{draws:?}");
    }

    #[test]
    fn reaction_shooter_steps_past_a_teammate_blocking_its_line() {
        let mut g = combat_bot();
        let t = Target::Enemy(0);
        g.player.pos = Vec3::Z * 12.;
        g.player.spawn_protection = 0.;
        let z = &mut g.enemies[0];
        z.kind = "cuspidor".into();
        z.hero = data().fighters.iter().find(|h| h.id == z.kind);
        z.set_equipment(false);
        z.cd = 0.;
        z.ability = 90.;
        z.plan = Some(g.player.pos);
        z.tactic = Tactic::Attack;
        z.awareness = Awareness {
            last_seen: Some(g.player.pos),
            seen_at: g.time,
            has_visual: true,
            contact: Some(Target::Player),
            ..Default::default()
        };
        let mut friend = z.clone();
        friend.pos = Vec3::Z * 4.8;
        friend.id += 100;
        friend.d.radius = 0.58;
        friend.d.height = 2.1;
        g.enemies.push(friend);
        g.move_bot(t, 1. / 60.);
        assert_eq!(g.bot(t).wind, 0., "wound up directly behind a teammate");
        g.decide_bot(t);
        let lane = g.bot(t).plan.unwrap();
        assert!(lane.x.abs() > 1., "no lateral lane chosen: {lane:?}");
        for _ in 0..100 {
            g.time += 1. / 60.;
            g.move_bot(t, 1. / 60.);
            if g.bot(t).wind > 0. {
                break;
            }
        }
        let z = g.bot(t);
        assert!(
            z.pos.x.abs() > 0.75 && z.wind > 0.,
            "no shot after moving: {:?}",
            z.pos
        );
        g.events.clear();
        g.fire_bot(t);
        let shot = g
            .events
            .iter()
            .find(|e| e.kind == "launch" && e.name == "cuspidor")
            .unwrap()
            .id;
        for _ in 0..45 {
            g.update_shots(1. / 60.);
        }
        let end = g
            .events
            .iter()
            .find(|e| e.kind == "contact" && e.id == shot)
            .unwrap()
            .pos;
        assert!(end.z > g.enemies[1].pos.z + 2., "shot stopped at {end:?}");
    }

    #[test]
    fn reaction_ranged_pursuit_updates_visible_target_between_plans() {
        let mut g = combat_bot();
        g.player.pos = Vec3::new(5., 0., 12.);
        let z = &mut g.enemies[0];
        z.kind = "cuspidor".into();
        z.d.range = 14.;
        z.tactic = Tactic::Attack;
        z.plan = Some(Vec3::new(-4., 0., 11.));
        z.via = None;
        z.cd = 10.;
        z.phase = -g.time * 1.28;
        g.move_bot(Target::Enemy(0), 1. / 60.);
        assert!(
            g.enemies[0].velocity.x > 0.,
            "bot walked toward the previous position"
        );
    }

    #[test]
    fn reaction_cacau_armor_trades_sustained_fire_for_protection() {
        let mut g = combat_bot();
        let z = &mut g.enemies[0];
        z.kind = "cacau".into();
        z.set_equipment(false);
        let base = z.d.damage / (z.cadence + 0.18);
        z.volley = 1;
        z.wind = 0.11;
        z.set_equipment(true);
        assert!(z.armored() && z.volley == 0 && z.wind == 0.);
        let armored = 3. * z.d.damage / (z.cadence + 0.18 + 2. * 0.088);
        assert!(
            (0.60..0.9).contains(&(armored / base)),
            "{armored} vs {base}"
        );
        assert!((g.hit(0, 100., false, "gun") - 65.).abs() < 0.01);
    }

    #[test]
    fn pressure_flanking_shooter_can_aim_during_visible_lateral_move() {
        let mut g = combat_bot();
        let t = Target::Enemy(0);
        g.player.spawn_protection = 0.;
        let bot = &mut g.enemies[0];
        bot.tactic = Tactic::Flank;
        bot.plan = Some(Vec3::X * 7.);
        bot.via = None;
        bot.cd = 0.45;
        bot.d.range = 18.;
        bot.awareness.react_at = 0.;
        for _ in 0..30 {
            g.move_bot(t, 1. / 60.);
        }
        g.enemies[0].cd = 0.;
        g.move_bot(t, 1. / 60.);
        let bot = &g.enemies[0];
        assert!(
            bot.pos.x > 0.5 && bot.wind > 0.,
            "{:?} {}",
            bot.pos,
            bot.angle
        );
        g.events.clear();
        g.fire_bot(t);
        assert!(g.events.iter().any(|e| e.kind == "beam"));
    }

    #[test]
    fn team_gunner_keeps_spacing_in_its_own_firing_lane() {
        let mut g = combat_bot();
        let t = Target::Enemy(0);
        g.player.pos = Vec3::Z * 8.;
        let z = &mut g.enemies[0];
        z.kind = "bomba".into();
        z.hero = data().fighters.iter().find(|h| h.id == "bomba");
        z.set_equipment(false);
        z.cd = 10.;
        z.phase = -g.time * 1.28;
        z.squad = 1;
        z.tactic = Tactic::Attack;
        z.plan = Some(g.player.pos);
        z.via = None;
        for _ in 0..20 {
            g.move_bot(t, 1. / 60.);
        }
        let gap = dist(g.bot(t).pos, g.player.pos);
        assert!(
            gap > 7.5,
            "approached far enough to trigger needless retreat: {gap}"
        );
    }

    #[test]
    fn team_gunner_does_not_abandon_a_clear_lane_for_a_fresh_flank() {
        let mut g = combat_bot();
        let t = Target::Enemy(0);
        let p = Vec3::Z * 9.5;
        g.player.pos = p;
        let z = &mut g.enemies[0];
        z.kind = "bomba".into();
        z.hero = data().fighters.iter().find(|h| h.id == "bomba");
        z.set_equipment(false);
        z.squad = 0;
        z.tactic = Tactic::Flank;
        z.plan = Some(z.pos);
        z.tactic_until = g.time + 1.;
        z.awareness = Awareness {
            last_seen: Some(p),
            has_visual: true,
            seen_at: g.time,
            contact: Some(Target::Player),
            ..Default::default()
        };
        g.decide_bot(t);
        assert_eq!(g.bot(t).tactic, Tactic::Attack);
    }

    #[test]
    fn team_gunner_aims_while_following_a_flank_waypoint_with_a_clear_lane() {
        let mut g = combat_bot();
        let t = Target::Enemy(0);
        let z = &mut g.enemies[0];
        z.kind = "cuspidor".into();
        z.hero = data().fighters.iter().find(|h| h.id == "cuspidor");
        z.set_equipment(false);
        z.tactic = Tactic::Flank;
        z.plan = Some(Vec3::new(8., 0., 7.));
        z.via = Some(Vec3::X * 5.);
        z.cd = 0.5;
        for _ in 0..30 {
            g.move_bot(t, 1. / 60.);
        }
        g.bot_mut(t).cd = 0.;
        g.move_bot(t, 1. / 60.);
        let z = g.bot(t);
        assert!(z.wind > 0. && z.running == 0., "{:?}, {}", z.pos, z.angle);
    }

    #[test]
    fn a_crossing_at_close_range_does_not_prevent_the_first_shot() {
        let mut g = pressure_bot("abacaxi", 3.);
        g.solo_team_level = Some(2);
        g.enemies[0].phase = std::f32::consts::FRAC_PI_2;
        g.player.velocity = Vec3::X * 8.;
        // Hold the crossing geometry fixed to isolate the turn limit.
        for _ in 0..8 {
            g.move_bot(Target::Enemy(0), 1. / 60.);
            if g.enemies[0].wind > 0. {
                return;
            }
        }
        panic!("clear lateral shot never started");
    }

    #[test]
    fn a_visible_crossing_allows_for_the_draw_as_well_as_arrow_flight() {
        let mut g = pressure_bot("arqueiro", 12.);
        g.enemies[0].hero = data().fighters.iter().find(|h| h.id == "arqueiro");
        g.player.velocity = Vec3::X * 5.;
        let aim = |g: &Game| g.team_aim(&g.enemies[0], Vec3::ZERO, Target::Player).x;
        g.solo_team_level = None;
        g.enemies[0].awareness.react_at = g.time;
        let flight = aim(&g);
        g.enemies[0].awareness.react_at = g.time - 1.;
        let observed = aim(&g);
        assert!(observed > flight + 0.8);
        g.solo_team_level = Some(2);
        assert!(aim(&g) > observed);
        assert!(aim(&g) < 5. * Game::ranged_windup(&g.enemies[0]) + flight);
        g.enemies[0].surge.remaining = 3.;
        assert!(aim(&g) < observed, "a faster draw needs less lead");
        g.enemies[0].awareness.has_visual = false;
        assert_eq!(aim(&g), g.team_lead(Target::Player).x);
    }

    #[test]
    fn sustained_sight_can_compensate_windup_without_following_a_dodge() {
        let mut g = pressure_bot("abacaxi", 12.);
        let aim = |g: &Game| g.team_aim(&g.enemies[0], Vec3::ZERO, Target::Player);
        g.enemies[0].phase = 0.;
        g.player.velocity = Vec3::X * 6.;
        let quick = g.team_lead(Target::Player);
        for level in [None, Some(0)] {
            g.solo_team_level = level;
            assert_eq!(aim(&g), quick);
        }
        g.solo_team_level = Some(1);
        let normal = aim(&g);
        g.solo_team_level = Some(2);
        let hard = aim(&g);
        assert!(hard.x > normal.x && normal.x > quick.x);
        assert!(hard.x < 6. * Game::ranged_windup(&g.enemies[0]));
        g.enemies[0].awareness.react_at = g.time;
        assert_eq!(aim(&g), quick);
        g.enemies[0].awareness.react_at = g.time - 1.;
        g.enemies[0].awareness.has_visual = false;
        assert_eq!(aim(&g), quick);
        g.enemies[0].awareness.has_visual = true;
        g.world.obstacles.push(Obstacle {
            x: (hard.x + quick.x) * 0.5,
            z: 12.,
            w: 0.1,
            d: 1.,
            base: 0.,
            h: 3.,
            shape: 0,
        });
        assert_eq!(aim(&g), quick);
        g.world.obstacles.clear();
        // The shot is committed. Even a perfect correction before release
        // would be unfair if it retargeted in mid-animation.
        g.move_bot(Target::Enemy(0), 1. / 60.);
        assert!(g.enemies[0].wind > 0.);
        let locked = g.enemies[0].last_aim;
        g.player.velocity = -Vec3::X * 6.;
        g.move_bot(Target::Enemy(0), 1. / 60.);
        assert_eq!(g.enemies[0].last_aim, locked);
    }

    #[test]
    fn a_visible_capturer_draws_counterfire_only_within_real_weapon_limits() {
        let mut g = pressure_bot("abacaxi", 22.);
        g.mode = "dominio".into();
        g.mission.zones = vec![Zone { pos: g.player.pos, ..Default::default() }];
        g.solo_team_level = Some(2);
        let reach = |g: &Game| g.firing_reach(&g.enemies[0], Target::Player);
        assert!(reach(&g) >= 22.);
        assert!(reach(&g) <= COMBAT_VISION_RANGE);
        assert!(reach(&g) <= ballistics::range("abacaxi").limit);
        for level in [None, Some(0), Some(1)] {
            g.solo_team_level = level;
            assert_eq!(reach(&g), g.enemies[0].d.range);
        }
        g.solo_team_level = Some(2);
        g.enemies[0].awareness.has_visual = false;
        assert_eq!(reach(&g), g.enemies[0].d.range);
        g.enemies[0].awareness.has_visual = true;
        g.mission.zones[0].pos += Vec3::X * 4.;
        assert_eq!(reach(&g), g.enemies[0].d.range);
    }

    #[test]
    fn escort_barrel_lands_ahead_of_a_crossing_but_does_not_track_a_dodge() {
        for dodge in [false, true] {
            let mut g = pressure_bot("bomba", 10.);
            g.mode = "escolta".into();
            g.world.bases = None;
            g.world.walkable.clear();
            g.solo_team_level = None;
            let actor = Target::Enemy(0);
            let foe = Target::Player;
            let z = g.bot_mut(actor);
            z.hero = data().fighters.iter().find(|h| h.id == "bomba");
            z.set_equipment(false);
            z.shot_target = Some(foe);
            assert_eq!(
                g.team_aim(g.bot(actor), Vec3::ZERO, foe),
                g.target_body(foe)
            );
            g.player.velocity = Vec3::X * 6.;
            let aim = g.team_firing_point(g.bot(actor), Vec3::ZERO, foe).unwrap();
            assert!(aim.y < 0.3 && aim.x > 4.);
            g.bot_mut(actor).last_aim = aim;
            g.bot_mut(actor).angle = aim.x.atan2(aim.z);
            g.player.pos += g.player.velocity * Game::ranged_windup(g.bot(actor));
            let hp = g.player.hp;
            g.fire_bot(actor);
            assert_eq!(g.bullets.len(), 1);
            if dodge {
                g.player.velocity = -g.player.velocity;
            }
            let mut landed = false;
            for _ in 0..65 {
                g.player.pos += g.player.velocity / 45.;
                g.update_shots(1. / 45.);
                landed |= g.fields.iter().any(|f| f.primary_barrel());
                g.update_bot_fields(1. / 45.);
            }
            assert!(landed && g.fields.is_empty());
            assert_eq!(g.player.hp < hp, !dodge);
        }
    }

    #[test]
    fn moving_target_requires_room_for_projectile_lead_before_committing() {
        for friendly in [true, false] {
            let mut g = pressure_bot("bomba", 10.);
            g.world.walkable.clear();
            g.player.velocity = Vec3::X * 7.;
            let actor = Target::Enemy(0);
            let z = g.bot_mut(actor);
            z.hero = data().fighters.iter().find(|h| h.id == "bomba");
            z.set_equipment(false);
            z.cd = 0.;
            z.angle = 0.2;
            let p = Vec3::new(2.18, 0., 6.);
            if friendly {
                let mut mate = z.clone();
                mate.id += 10;
                mate.pos = p;
                g.enemies.push(mate);
            } else {
                g.world.obstacles.push(Obstacle {
                    x: p.x,
                    z: p.z,
                    w: 0.64,
                    d: 0.5,
                    base: 0.,
                    h: 3.,
                    shape: 0,
                });
            }
            let z = g.bot(actor);
            let direct = g.team_lead(Target::Player);
            assert!(g.sees(z, Target::Player, z.d.range));
            assert!(g.team_shot_clear(z, z.pos, Target::Player, direct));
            assert!(!g.friendly_in_lane(z, z.pos, direct));
            assert!(
                !g.team_engagement_lane(z, Target::Player),
                "friendly={friendly}"
            );
            g.move_bot(actor, 1. / 60.);
            assert_eq!(g.bot(actor).wind, 0.);
            g.decide_bot(actor);
            let z = g.bot(actor);
            assert_eq!(z.tactic, Tactic::Flank, "friendly={friendly}");
            assert!(z.plan.is_some_and(|p| dist(z.pos, p) > 0.5));
        }
    }

    #[test]
    fn team_gunner_moves_when_the_eye_can_see_over_a_wall_but_the_weapon_cannot() {
        let mut g = combat_bot();
        let t = Target::Enemy(0);
        let p = Vec3::Z * 10.;
        g.player.pos = p;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 2.,
            w: 1.5,
            d: 0.4,
            base: 0.,
            h: 1.41,
            shape: 0,
        });
        let z = &mut g.enemies[0];
        z.kind = "cuspidor".into();
        z.hero = data().fighters.iter().find(|h| h.id == "cuspidor");
        z.set_equipment(false);
        z.d.height = 1.97;
        z.tactic = Tactic::Attack;
        z.plan = Some(p);
        z.via = None;
        z.cd = 0.;
        z.awareness = Awareness {
            last_seen: Some(p),
            has_visual: true,
            seen_at: g.time,
            contact: Some(Target::Player),
            ..Default::default()
        };
        let aim = g.team_lead(Target::Player);
        assert!(g.sees(g.bot(t), Target::Player, g.bot(t).d.range));
        assert!(!g.team_shot_clear(g.bot(t), g.bot(t).pos, Target::Player, aim));
        g.move_bot(t, 1. / 60.);
        assert_eq!(g.bot(t).wind, 0.);
        g.decide_bot(t);
        let z = g.bot(t);
        assert_eq!(z.tactic, Tactic::Flank);
        assert!(g.team_shot_clear(z, z.plan.unwrap(), Target::Player, aim));
    }

    #[test]
    fn team_retreat_limits_backpedalling_and_then_runs_forward() {
        let mut g = combat_bot();
        let target = Target::Enemy(0);
        let bot = &mut g.enemies[0];
        bot.tactic = Tactic::Retreat;
        bot.plan = Some(-Vec3::Z * 12.);
        bot.via = None;
        bot.hp = bot.hp_max * 0.25;
        bot.cd = 10.;
        bot.wind = 0.3;
        for _ in 0..15 {
            g.move_bot(target, 1. / 60.);
            let bot = &g.enemies[0];
            assert!(bot.velocity.z >= -2.36 * movement::WALK_PACE && bot.running == 0.);
            assert!(bot.pos.z < 0. && bot.angle.abs() < 0.01);
        }
        g.enemies[0].wind = 0.;
        for _ in 0..50 {
            g.move_bot(target, 1. / 60.);
        }
        let bot = &g.enemies[0];
        assert!(bot.angle.cos() < -0.95 && bot.velocity.z < -3.6);
        assert!(bot.running > 0.5);
    }

    #[test]
    fn wounded_gunner_keeps_a_reachable_retreat_after_losing_contact() {
        let mut g = pressure_bot("abacaxi", 8.);
        let target = Target::Enemy(0);
        let goal = -Vec3::Z * 5.;
        let now = g.time;
        let bot = g.bot_mut(target);
        bot.hp = bot.hp_max * 0.25;
        bot.angle = std::f32::consts::PI;
        bot.tactic = Tactic::Retreat;
        bot.plan = Some(goal);
        bot.via = None;
        bot.tactic_until = now - 1.;
        bot.awareness = Awareness {
            last_seen: Some(Vec3::Z * 8.),
            seen_at: now - 6.,
            ..Default::default()
        };
        g.decide_bot(target);
        let bot = g.bot(target);
        assert_eq!(bot.target, None);
        assert_eq!(bot.tactic, Tactic::Retreat);
        assert_eq!(bot.plan, Some(goal));
    }

    #[test]
    fn gunner_under_fire_uses_the_open_side_of_a_wall_between_dodges() {
        let mut g = pressure_bot("abacaxi", 11.);
        let actor = Target::Enemy(0);
        g.world.obstacles.push(Obstacle {
            x: 1.25,
            z: 0.,
            w: 0.5,
            d: 2.,
            base: 0.,
            h: 3.,
            shape: 0,
        });
        let now = g.time;
        let z = g.bot_mut(actor);
        z.phase = 0.1 - now * 1.28;
        z.damage_at = now;
        g.move_bot(actor, 1. / 45.);
        let z = g.bot(actor);
        assert!(z.velocity.x < 0. && z.wind > 0.);
        assert_eq!(z.shot_target, Some(Target::Player));
    }

    #[test]
    fn wounded_gunner_fires_while_backpedalling_in_an_open_lane() {
        let mut g = pressure_bot("abacaxi", 8.);
        g.pickups.clear();
        let target = Target::Enemy(0);
        let now = g.time;
        let bot = g.bot_mut(target);
        bot.hp = bot.hp_max * 0.25;
        bot.tactic = Tactic::Retreat;
        bot.plan = Some(-Vec3::Z * 4.);
        bot.motion.evade_until = now + 1.;
        g.move_bot(target, 1. / 60.);
        let bot = g.bot(target);
        assert!(bot.wind > 0. && bot.angle.abs() < 0.01);
        assert!(bot.pos.z < 0. && bot.velocity.z >= -2.36);
        assert_eq!(bot.running, 0.);
        g.events.clear();
        g.fire_bot(target);
        assert!(g.events.iter().any(|e| e.kind == "beam"));
    }

    #[test]
    fn gunner_returns_fire_on_the_way_to_real_cover_including_a_waypoint() {
        let mut g = pressure_bot("abacaxi", 9.);
        g.pickups.clear();
        let t = Target::Enemy(0);
        let goal = Vec3::new(4., 0., -2.);
        g.world.obstacles.push(Obstacle {
            x: 3.5,
            z: 0.,
            w: 2.5,
            d: 0.45,
            base: 0.,
            h: 3.,
            shape: 0,
        });
        let now = g.time;
        let z = g.bot_mut(t);
        z.tactic = Tactic::Retreat;
        z.hp = z.hp_max * 0.27;
        z.motion.evade_until = now + 1.;
        z.plan = Some(goal);
        z.via = Some(Vec3::new(1.8, 0., -1.6));
        let foe = Target::Player;
        assert!(g.team_engagement_lane(g.bot(t), foe));
        assert!(!g.team_shot_clear(g.bot(t), goal, foe, g.team_lead(foe)));
        g.move_bot(t, 1. / 60.);
        assert!(g.bot(t).wind > 0. && g.bot(t).velocity.x > 0.);
        g.events.clear();
        g.fire_bot(t);
        assert!(g.events.iter().any(|e| e.kind == "beam"));
    }

    #[test]
    fn wounded_shooter_keeps_a_safe_firing_distance_after_pressure_ends() {
        let mut g = pressure_bot("abacaxi", 10.);
        g.pickups.clear();
        let t = Target::Enemy(0);
        let now = g.time;
        let z = g.bot_mut(t);
        z.hp = z.hp_max * 0.27;
        z.damage_at = now - 4.;
        z.motion.evade_until = now - 3.;
        g.decide_bot(t);
        assert!(!matches!(g.bot(t).tactic, Tactic::Retreat | Tactic::Cover));
        g.move_bot(t, 1. / 60.);
        assert!(g.bot(t).wind > 0.);
    }

    #[test]
    fn investigating_gunner_moves_on_from_a_reached_memory_projection() {
        let mut g = pressure_bot("abacaxi", 8.);
        let target = Target::Enemy(0);
        let now = g.time;
        let bot = g.bot_mut(target);
        bot.angle = std::f32::consts::PI;
        bot.tactic = Tactic::Investigate;
        bot.plan = Some(Vec3::ZERO);
        bot.via = None;
        bot.awareness = Awareness {
            last_seen: Some(Vec3::Y * 3.),
            seen_at: now - 2.,
            ..Default::default()
        };
        g.decide_bot(target);
        let bot = g.bot(target);
        assert!(bot.awareness.memory(now).is_none());
        assert_eq!(bot.tactic, Tactic::Patrol);
        assert!(bot.plan.is_some_and(|p| dist(bot.pos, p) > 0.75));
    }

    #[test]
    fn gunner_retries_an_attack_aborted_by_solid_cover() {
        let mut g = pressure_bot("abacaxi", 8.);
        let target = Target::Enemy(0);
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 4.,
            w: 3.,
            d: 0.4,
            base: 0.,
            h: 3.,
            shape: 0,
        });
        let bot = g.bot_mut(target);
        bot.cd = 1.;
        bot.repath = 1.;
        bot.shot_target = Some(Target::Player);
        g.fire_bot(target);
        let bot = g.bot(target);
        assert!(bot.cd <= 0.16);
        assert_eq!(bot.repath, 0.);
        assert_eq!(bot.shot_target, None);
        assert!(!g.events.iter().any(|e| e.kind == "beam"));
    }

    #[test]
    fn gunshot_sound_identifies_hero_and_respects_facing() {
        let mut g = combat_bot();
        let target = Target::Enemy(0);
        g.enemies[0].angle = std::f32::consts::PI;
        g.events.clear();
        g.fire_bot(target);
        assert!(!g.events.iter().any(|e| e.kind == "beam"));

        g.enemies[0].angle = 0.;
        g.enemies[0].shot_target = Some(Target::Player);
        g.fire_bot(target);
        let mut sounds = g
            .events
            .iter()
            .filter(|e| e.kind == "sound" && e.name == "npc_gun");
        let sound = sounds.next().expect("som da arma");
        assert_eq!(sound.style, g.enemies[0].kind);
        assert_eq!(sound.id, g.enemies[0].id);
        assert_eq!(sound.source, "world");
        assert_eq!(sound.volume, 0.46);
        assert!(sounds.next().is_none());
    }
}
