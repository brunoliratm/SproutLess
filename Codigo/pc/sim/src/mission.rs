use crate::space::*;
use crate::*;

mod harvest;

const DECKS: [&[&str]; 5] = [
    &["marujo", "cuspidor", "sprinter", "marujo", "apicultor"],
    &[
        "marujo",
        "sprinter",
        "escudo",
        "cuspidor",
        "bomba",
        "medico",
        "apicultor",
        "zelador",
    ],
    &[
        "marujo",
        "morcego",
        "mergulhador",
        "roqueiro",
        "bruto",
        "arqueiro",
        "maquinista",
        "sprinter",
        "cuspidor",
    ],
    &[
        "ninja",
        "geada",
        "escudo",
        "bomba",
        "mineiro",
        "medico",
        "marujo",
        "sprinter",
        "ferreiro",
        "cartografo",
        "ilusionista",
    ],
    &[
        "marujo",
        "sprinter",
        "cuspidor",
        "bruto",
        "bomba",
        "escudo",
        "medico",
        "morcego",
        "mergulhador",
        "roqueiro",
        "ninja",
        "geada",
        "mineiro",
        "capitao",
        "apicultor",
        "maquinista",
        "ferreiro",
        "arqueiro",
        "cartografo",
        "ilusionista",
        "zelador",
    ],
];
pub(super) const BOSSES: [&str; 4] = ["almirante", "sucata", "matriarca", "faroleiro"];
fn letter(i: usize) -> char {
    (b'A' + i as u8) as char
}

impl Game {
    pub(crate) fn init_mission(&mut self) {
        let m = &mut self.mission;
        m.limit = if self.mode == "colheita" { 180. } else { 0. };
        m.remaining = m.limit;
        m.zones = self
            .world
            .zones
            .iter()
            .enumerate()
            .map(|(i, &pos)| Zone {
                pos: point(pos),
                letter: letter(i),
                ..Default::default()
            })
            .collect();
        m.rounds = matches!(self.mode.as_str(), "defesa" | "infinito");
        if m.rounds {
            self.begin_wave()
        } else if self.mode == "treino" {
            self.player.charge = 100.;
            self.player.surge.charge = 100.;
            self.train(0)
        } else {
            if self.mode == "colheita" {
                self.start_harvest();
            }
            self.spawn("marujo", true);
            self.spawn("sprinter", false);
            self.mission.spawn_in = 1.3;
        }
    }
    fn spawn(&mut self, id: &str, first: bool) -> usize {
        let d = data().zombies.iter().find(|d| d.id == id).unwrap();
        let base: Vec<_> = self.world.spawns.iter().map(|&p| point(p)).collect();
        let candidates = self.spawn_candidates(&base, d.radius, d.height);
        let initial = first && self.mission.wave < 2 && self.time < 0.1 && !d.boss;
        let mut chosen = Vec3::new(0., 0., -10.);
        let mut best = f32::NEG_INFINITY;
        for pos in candidates {
            let gap = dist(self.player.pos, pos);
            let objective = self.core.pos;
            let distance_penalty = (gap - if d.boss { 16. } else { 14. }).abs() * 0.62;
            let weight = self.rand() * 3.
                - self.spawn_penalty(pos, false, d.radius, d.height)
                - distance_penalty
                - dist(objective, pos) * 0.13;
            if weight > best {
                best = weight;
                chosen = pos
            }
        }
        if initial
            && self
                .world
                .can_stand_height(Vec3::new(0., 0., -10.), d.radius, d.height)
        {
            chosen = Vec3::new(0., 0., -10.);
        }
        if !self.world.can_stand_height(chosen, d.radius, d.height) {
            chosen = self.nearest_open(chosen, d.radius, d.height);
        }
        self.spawn_at(id, chosen)
    }
    pub(crate) fn spawn_at(&mut self, id: &str, chosen: Vec3) -> usize {
        self.mission.spawned += 1;
        self.remember_spawn(chosen, false);
        self.add_enemy(id, chosen)
    }
    pub(super) fn begin_wave(&mut self) {
        self.mission.wave += 1;
        let w = self.mission.wave as usize;
        self.mission.started_at = self.time;
        self.mission.spawned = 0;
        if self.mode == "defesa" {
            self.prepare_defense();
            return;
        } else {
            let boss = w % 3 == 0;
            let count = (5 + w * 3).min(44);
            let pool = DECKS[(w - 1).min(4)];
            self.mission.queue = (0..count)
                .map(|i| pool[(i + w - 1) % pool.len()].into())
                .collect();
            if w > 1 {
                for i in (1..count).rev() {
                    let j = self.pick_index(i + 1);
                    self.mission.queue.swap(i, j)
                }
            }
            if boss {
                let idx = (w / 3 - 1) % BOSSES.len();
                self.mission.queue.insert(0, BOSSES[idx].into());
            }
            self.mission.total = self.mission.queue.len();
            let id = self.mission.queue.remove(0);
            let i = self.spawn(&id, true);
            if w == 1 {
                let lead = Vec3::new(0., 0., -5.7);
                let z = &self.enemies[i];
                if self.world.can_stand_height(lead, z.d.radius, z.d.height)
                    && visible_segment(&self.world.obstacles, self.eye(), lead + Vec3::Y, 0.015)
                {
                    self.enemies[i].pos = lead;
                    self.enemies[i].angle =
                        (self.player.pos.x - lead.x).atan2(self.player.pos.z - lead.z);
                }
                for pos in [Vec3::new(1.6, 0., -9.2), Vec3::new(-1.52, 0., -14.1)] {
                    let id = self.mission.queue.remove(0);
                    let d = data().zombies.iter().find(|z| z.id == id).unwrap();
                    if self.world.can_stand_height(pos, d.radius, d.height)
                        && visible_segment(&self.world.obstacles, self.eye(), pos + Vec3::Y, 0.015)
                    {
                        self.add_enemy(&id, pos);
                        self.mission.spawned += 1;
                        self.remember_spawn(pos, false);
                    } else {
                        self.spawn(&id, false);
                    }
                }
            }
            self.mission.spawn_in = 0.95;
            let title = format!("Onda {w}");
            self.notice(
                &title,
                if boss {
                    "Um chefe entrou na arena!"
                } else {
                    ""
                },
                1.65,
            );
        }
        self.sound(if self.hard_wave() { "rumble" } else { "wave" }, 1.);
    }
    pub fn train(&mut self, index: usize) {
        if self.mode != "treino" {
            return;
        }
        self.mission.training_index = index % data().zombies.len();
        let d = &data().zombies[self.mission.training_index];
        self.enemies.clear();
        self.bullets.clear();
        self.fields.clear();
        self.reset_specials();
        self.mission.spawn_in = 1.;
        let spots: &[[f32; 2]] = if d.boss {
            &[[0., -6.]]
        } else {
            &[[0., -5.], [-3., -11.], [3., -16.]]
        };
        self.mission.training_spots.clear();
        for &pos in spots {
            let ideal = point(pos);
            // Test the same body centre used by Enemy::center, even when
            // a low railing leaves the head visible.
            let altitude = if d.fly { 1.6 } else { 0. };
            let aim_height = altitude + d.height * 0.65;
            let unique = |p: Vec3| {
                self.mission
                    .training_spots
                    .iter()
                    .all(|&q| dist(p, q) > d.radius * 2. + 0.2)
            };
            let available = |p: Vec3| {
                self.world
                    .can_stand_height(p + Vec3::Y * altitude, d.radius, d.height)
                    && unique(p)
            };
            let visible = |p: Vec3| {
                visible_segment(
                    &self.world.obstacles,
                    self.eye(),
                    p + Vec3::Y * aim_height,
                    0.015,
                )
            };
            let mut candidates = vec![ideal];
            for distance in [4., 5., 8., 11., 15., 19., 23.] {
                for step in -12..12 {
                    let angle = step as f32 * std::f32::consts::PI / 12.;
                    candidates.push(
                        flat(self.player.pos) + direction(self.player.yaw + angle, 0.) * distance,
                    );
                }
            }
            let candidate = candidates
                .iter()
                .copied()
                .filter(|&p| available(p) && visible(p))
                .min_by(|a, b| dist(*a, ideal).total_cmp(&dist(*b, ideal)))
                .or_else(|| candidates.into_iter().find(|&p| available(p)))
                .unwrap_or_else(|| self.nearest_open(ideal, d.radius, d.height));
            self.mission.training_spots.push(candidate);
        }
        for i in 0..self.mission.training_spots.len() {
            self.add_enemy(&d.id, self.mission.training_spots[i]);
        }
        self.notice(
            &d.name,
            if self.mission.moving {
                "Alvos móveis"
            } else {
                "Alvos parados"
            },
            1.4,
        );
    }
    pub(crate) fn on_kill(&mut self, pos: Vec3) {
        self.mission.last_progress = self.time;
        if self.mode == "defesa" {
            self.mission.funds = self.mission.funds.saturating_add(PLANT_REWARD);
        }
        if self.teams {
            self.elimination(true)
        }
        if self.mode == "colheita" && !self.mission.harvest_sealing() && self.drops.len() < 45 {
            let id = self.id();
            let pos = self.nearest_open(flat(pos), PLAYER_RADIUS, 1.8);
            self.drops.push(Drop { id, pos });
        }
    }
    fn end_wave(&mut self) {
        self.mission.cleared = self.mission.wave;
        if self.mode == "defesa" {
            self.earn_surge(Target::Player, 5.);
        }
        self.player.surge.finish();
        if self.mode == "defesa" && self.mission.wave == DEFENSE_WAVES {
            self.finish(true, "O broto venceu a última onda!");
            return;
        }
        self.bullets.clear();
        self.fields.clear();
        self.reset_specials();
        self.enemies.clear();
        self.core.hp = (self.core.hp + 24.).min(self.core.hp_max);
        self.events.clear();
        self.offer_perks();
        if self.duo_garden() {
            self.offer_partner_perks();
        }
        self.sound("clear", 1.);
    }
    pub(super) fn offer_perks(&mut self) {
        if self.player.down > 0. {
            self.revive();
        }
        let p = &mut self.player;
        p.hp = (p.hp + p.hp_max * 0.34).min(p.hp_max);
        p.ammo = p.clip;
        p.reload = 0.;
        p.next_shot = 0.;
        p.power_cd = 0.;
        p.dash_cd = 0.;
        p.burst = 0;
        p.draw = 0.;
        p.swing = Swing::default();
        p.rhythm = 0;
        p.slow = 0.;
        p.conditions = Conditions::default();
        p.heard_slip = 0.;
        p.trace = forms::TunnelTrace::default();
        p.ice_guard = 0.;
        p.glide = 0.;
        p.support_time = 0.;
        p.marked = 0.;
        p.team_boost = 0.;
        p.bonus_time = 0.;
        p.pop_prepare = 0.;
        p.clear_cable();
        p.shield_time = 0.;
        p.shield = 0.;
        let mut pool: Vec<&Perk> = data()
            .perks
            .iter()
            .filter(|perk| {
                (perk.id != "repair" || self.mode == "defesa")
                    && (perk.id != "reload" || melee(&self.hero.id).is_none())
                    && {
                        let max = match perk.id.as_str() {
                            "power" | "boots" | "reload" => 3,
                            "damage" if self.mode == "defesa" => 6,
                            "health" | "repair" if self.mode == "defesa" => 5,
                            "steal" | "turret" if self.mode == "defesa" => 4,
                            _ => usize::MAX,
                        };
                        self.perks.iter().filter(|id| **id == perk.id).count() < max
                    }
            })
            .collect();
        let mut choices = Vec::new();
        for _ in 0..3 {
            let i = self.pick_index(pool.len());
            choices.push(pool.remove(i));
        }
        self.choices = Some(choices);
    }
    pub fn choose(&mut self, index: usize) -> bool {
        if !self.apply_perk(index) {
            return false;
        }
        self.advance_after_perks();
        true
    }
    pub(super) fn apply_perk(&mut self, index: usize) -> bool {
        let Some(perk) = self.choices.as_ref().and_then(|v| v.get(index)).copied() else {
            return false;
        };
        self.perks.push(perk.id.clone());
        let p = &mut self.player;
        match perk.id.as_str() {
            "damage" => p.damage += 0.22,
            "health" => {
                p.hp_max += 40.;
                p.hp = p.hp_max
            }
            "reload" => {
                p.reload_time *= 0.75;
                p.clip = (p.clip as f32 * 1.2).ceil() as u32;
                p.ammo = p.clip
            }
            "power" => p.cooldown *= 0.75,
            "steal" => p.siphon += 6.,
            "turret" => {
                p.gain += 0.35;
                p.turret_life += 4.
            }
            "boots" => {
                p.speed *= 1.15;
                p.wave_shield += 50.
            }
            "repair" => {
                self.core.hp_max += 80.;
                self.core.hp = (self.core.hp + 120.).min(self.core.hp_max)
            }
            _ => {}
        }
        p.shield = p.wave_shield;
        self.choices = None;
        true
    }
    pub(crate) fn update_mission(&mut self, dt: f32) {
        if self.mission.rounds {
            let change = if self.hard_wave() {
                dt / 3.4
            } else {
                -dt / 4.0
            };
            self.mission.dusk = (self.mission.dusk + change).clamp(0., 1.);
        }
        if self.mission.prep > 0. {
            let before = self.mission.prep.ceil();
            self.mission.prep -= dt;
            if self.mission.prep > 0. {
                if before <= 4. && self.mission.prep.ceil() < before {
                    self.sound("hover", 0.70);
                }
                return;
            }
            self.start_defense();
        }
        self.mission.spawn_in -= dt;
        let live = self.alive().count();
        if self.mode == "treino" {
            let p = &mut self.player;
            p.hp = p.hp_max;
            p.ammo = p.clip;
            p.charge = 100.;
            if !p.surge.active() {
                p.surge.charge = 100.;
            }
            p.power_cd = p.power_cd.min(2.);
            p.dash_cd = p.dash_cd.min(1.);
            if live < self.mission.training_spots.len() && self.mission.spawn_in <= 0. {
                let spot = self
                    .mission
                    .training_spots
                    .iter()
                    .find(|&&pos| !self.alive().any(|z| dist(z.pos, pos) < 1.))
                    .copied()
                    .unwrap_or(self.mission.training_spots[0]);
                let d = &data().zombies[self.mission.training_index];
                let free = self.nearest_open(spot, d.radius, d.height);
                if !self
                    .alive()
                    .any(|z| dist(z.pos, free) < z.d.radius + d.radius)
                {
                    self.add_enemy(&d.id, free);
                }
                self.mission.spawn_in = 1.;
            }
            return;
        }
        if self.mission.rounds {
            if live == 0 && self.mission.queue.is_empty() {
                self.end_wave();
                return;
            }
            if self.mode == "defesa" {
                self.send_attackers(dt, live);
                return;
            }
            if !self.mission.queue.is_empty()
                && live < 20
                && (self.mission.spawn_in <= 0. || live == 0)
            {
                let id = self.mission.queue.remove(0);
                self.spawn(&id, false);
                let interval = (1.52 - self.mission.wave as f32 * 0.145).max(0.48);
                self.mission.spawn_in = interval * self.d.pace;
            }
            return;
        }
        self.mission.remaining = (self.mission.remaining - dt).max(0.);
        if self.mode == "colheita" {
            self.update_harvest(dt, live);
        }
    }
    pub fn status(&self) -> String {
        let m = &self.mission;
        match self.mode.as_str() {
            "defesa" if m.prep > 0. => format!(
                "Onda {} de {}  ·  {} inimigos",
                m.wave, DEFENSE_WAVES, m.total
            ),
            "defesa" | "infinito" => {
                let total = if self.mode == "defesa" {
                    format!(" de {DEFENSE_WAVES}")
                } else {
                    String::new()
                };
                let count = m.queue.len() + self.alive().count();
                let suffix = if count == 1 { "" } else { "s" };
                format!("Onda {}{total}  ·  {count} restante{suffix}", m.wave)
            }
            "colheita" => m.harvest_status(),
            "escolta" => format!(
                "{}  ·  {}%  ·  {} / 3 paradas",
                if m.cart.attacking { "Ataque" } else { "Defesa" },
                (m.cart.progress * 100.) as u32,
                m.captured
            ),
            "treino" => format!(
                "{}  ·  {}",
                data().zombies[m.training_index].name,
                if m.moving { "Em movimento" } else { "Parado" }
            ),
            "equipes" | "dominio" => {
                format!("Seu time   {}   ×   {}   Rivais", m.friendly, m.hostile)
            }
            _ => String::new(),
        }
    }
    pub fn goal(&self) -> String {
        let m = &self.mission;
        if m.prep > 0. {
            return "Prepare a defesa".into();
        }
        match self.mode.as_str() {
            "escolta" => return m.cart.instruction().into(),
            "colheita" => return m.harvest_goal(),
            "equipes" if m.overtime => return "Eliminação decisiva".into(),
            "dominio" => return "Domínio  ·  150 pontos".into(),
            _ => {}
        }
        self.rules.goal.clone()
    }
}

#[test]
fn entre_ondas_cancela_preparo_e_tracao() {
    let mut g = Game::new(
        Config {
            mode: "defesa".into(),
            plant: "milho".into(),
            ..Default::default()
        },
        34,
    );
    g.mission.wave = 1;
    g.player.pop_prepare = 0.42;
    g.player.tow_target = Some(Vec3::X);
    g.player.tow_left = 0.18;
    g.end_wave();
    assert_eq!(g.player.pop_prepare, 0.);
    assert_eq!(g.player.tow_left, 0.);
    assert!(g.player.tow_target.is_none());
}

#[test]
fn survival_still_rotates_all_bosses_on_every_third_wave() {
    let mut g = Game::new(
        Config {
            mode: "infinito".into(),
            ..Default::default()
        },
        19,
    );
    for (index, boss) in BOSSES.iter().cycle().take(BOSSES.len() + 1).enumerate() {
        g.enemies.clear();
        g.mission.wave = (index as u32 + 1) * 3 - 1;
        g.begin_wave();
        assert!(g.hard_wave());
        assert!(g.enemies.iter().any(|z| z.kind == *boss && z.d.boss));
        assert!(!g.mission.queue.is_empty());
    }
}

#[test]
fn defense_perks_keep_three_options_after_eighteen_selections_even_for_melee() {
    let mut g = Game::new(
        Config {
            mode: "defesa".into(),
            plant: "dioneia".into(),
            ..Default::default()
        },
        19,
    );
    g.perks = [
        ("power", 3),
        ("boots", 3),
        ("steal", 4),
        ("turret", 4),
        ("health", 4),
    ]
    .into_iter()
    .flat_map(|(id, count)| std::iter::repeat(id.to_string()).take(count))
    .collect();
    g.offer_perks();
    let choices = g.choices.as_ref().unwrap();
    assert_eq!(choices.len(), 3);
    assert!(choices
        .iter()
        .all(|p| matches!(p.id.as_str(), "damage" | "health" | "repair")));
}
