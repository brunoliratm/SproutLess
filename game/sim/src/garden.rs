//! Guardiões do broto. The six pots persist between waves. Only the plant
//! has HP and draws aggro; a destroyed plant leaves its own soil to recover.
use super::*;

pub const DEW_RADIUS: f32 = 6.5;
pub const THORN_RADIUS: f32 = 3.8;
pub(crate) const PEPPER_RADIUS: f32 = 4.6;
const BAMBOO_RADIUS: f32 = 22.;
const MINT_RADIUS: f32 = 16.;
pub(crate) const SEEDS: [DefenseKind; 6] = [
    DefenseKind::Bloom,
    DefenseKind::Dew,
    DefenseKind::Thorn,
    DefenseKind::Pepper,
    DefenseKind::Bamboo,
    DefenseKind::Mint,
];
const PLANT_RANGE: f32 = 3.25;
const REGROW: f32 = 5.;
pub const PLANT_REWARD: u32 = 10;
pub const DEFENSE_WAVES: u32 = 20;
pub const DEFENSE_BOSS_INTERVAL: u32 = 5;
const STARTING_FUNDS: u32 = 120;

// Four blocks of five waves reuse the opening patterns with an increasing
// number of reinforcements. Bound the original pressure and timing formulas.
fn defense_stage(wave: u32) -> u32 {
    wave.saturating_sub(1) % DEFENSE_BOSS_INTERVAL + 1
}

pub(super) fn defense_block(wave: u32) -> u32 {
    wave.saturating_sub(1).min(DEFENSE_WAVES - 1) / DEFENSE_BOSS_INTERVAL
}

pub(super) fn defense_boss_wave(wave: u32) -> bool {
    wave > 0 && wave % DEFENSE_BOSS_INTERVAL == 0
}

pub(super) fn defense_night(wave: u32) -> bool {
    matches!(defense_stage(wave), 3 | 5)
}

/// Follow the authored lane between fights. The host advances this state;
/// replicas receive the usual position, tactical plan and movement waypoint.
#[derive(Debug, Clone, Copy)]
pub(crate) struct March {
    lane: usize,
    next: usize,
    pub(crate) following: bool,
}

#[derive(Clone, Copy)]
struct SpawnSite {
    lane: usize,
    anchor: Vec3,
    pos: Vec3,
    next: usize,
}

impl Mission {
    // Each boss wave opens with a lone boss, then the usual trios.
    fn reinforcements(&self) -> u32 {
        self.spawned
            .saturating_sub(u32::from(defense_boss_wave(self.wave)))
    }
}

impl DefenseKind {
    /// Planting prices for the six species available in the garden.
    pub fn cost(self) -> u32 {
        match self {
            Self::Bloom => 90,
            Self::Dew => 70,
            Self::Thorn => 50,
            Self::Pepper => 80,
            Self::Bamboo => 105,
            Self::Mint => 85,
            _ => 0,
        }
    }
}

impl Game {
    pub fn garden_seed(&self) -> DefenseKind {
        SEEDS[self.mission.seed_index]
    }
    pub fn nearby_pot(&self) -> Option<&Defense> {
        self.defenses
            .iter()
            .filter(|d| d.kind == DefenseKind::Pot && self.reachable_pot(d))
            .min_by(|a, b| {
                (a.time > 0.)
                    .cmp(&(b.time > 0.))
                    .then_with(|| self.pot_score(a).total_cmp(&self.pot_score(b)))
            })
    }
    fn reachable_pot(&self, d: &Defense) -> bool {
        (d.pos - self.player.pos).length() <= PLANT_RANGE && self.defense_clear(self.eye(), d.id)
    }
    fn pot_score(&self, d: &Defense) -> f32 {
        let p = self.player.pos;
        let v = flat(d.pos - p);
        v.length() - v.normalize_or_zero().dot(self.forward()) * 0.55
    }
    /// A ready empty vase takes priority. Recovering soil does not prevent
    /// tending to a different living plant in reach.
    pub fn repairable_pot(&self) -> Option<&Defense> {
        if self.mode != "defesa" || self.buried() || self.nearby_pot().is_some_and(|d| d.time <= 0.)
        {
            return None;
        }
        self.defenses
            .iter()
            .filter(|d| self.repair_cost(d) > 0 && self.reachable_pot(d))
            .min_by(|a, b| self.pot_score(a).total_cmp(&self.pot_score(b)))
    }
    pub fn repair_cost(&self, d: &Defense) -> u32 {
        if !d.potted || d.time <= 0. || d.hp <= 0. || d.hp >= d.max_hp {
            return 0;
        }
        let missing = 1. - d.hp / d.max_hp;
        (d.kind.cost() as f32 * 0.60 * missing).ceil() as u32
    }
    pub(crate) fn setup_garden(&mut self) {
        // All six soil rings and pots share the very same exported anchors.
        let plan = &data().gardens[&self.config.map];
        self.player.pos = point(plan.spawn);
        let facing = self.core.pos - self.player.pos;
        self.player.yaw = facing.x.atan2(-facing.z);
        self.player.pitch = -0.18;
        for pos in std::iter::once(point(plan.home)).chain(plan.beds.map(point)) {
            let axis = pos - self.core.pos;
            let mut pot = Defense::new(DefenseKind::Pot, pos, axis.x.atan2(axis.z), true, 0);
            pot.id = self.id();
            self.world.obstacles.push(pot.bounds());
            self.defenses.push(pot);
        }
        self.refresh_routes();
    }
    fn plant_in(&self, pot: &Defense) -> Defense {
        let view = self.player.pos - pot.pos;
        let mut plant = Defense::new(self.garden_seed(), pot.pos, view.x.atan2(view.z), true, 0);
        plant.potted = true;
        plant.id = pot.id;
        plant.time = f32::INFINITY;
        plant
    }
    pub fn pot_obstruction(&self, pot: &Defense) -> Option<&'static str> {
        if pot.kind == DefenseKind::Pot {
            self.placement_issue(&self.plant_in(pot))
        } else {
            self.placement_issue(pot)
        }
    }
    pub(crate) fn garden_input(&mut self, i: &Input) {
        if i.next_target != 0 {
            self.mission.seed_index = (self.mission.seed_index as i64 + i64::from(i.next_target))
                .rem_euclid(SEEDS.len() as i64) as usize;
            self.sound("select", 0.5);
            self.emit("seed", Event::default());
        }
        if i.target_move {
            if let Some(d) = self.repairable_pot().cloned() {
                let cost = self.repair_cost(&d);
                if cost > self.mission.funds {
                    self.tip(&format!(
                        "Faltam {} pontos para recuperar o vaso.",
                        cost - self.mission.funds
                    ));
                } else if let Some(issue) = self.pot_obstruction(&d) {
                    self.tip(issue);
                } else {
                    let plant = self.defenses.iter_mut().find(|p| p.id == d.id).unwrap();
                    plant.hp = plant.max_hp;
                    self.mission.funds -= cost;
                    self.burst(d.center(), 15, "#75eec1");
                    self.defense_sound(&d, "heal", 0.75);
                    let healed = d.max_hp - d.hp;
                    self.tip(&format!(
                        "Vaso recuperado  ·  +{} de vida",
                        healed.ceil() as u32
                    ));
                    self.emit(
                        "repaired",
                        Event {
                            id: d.id,
                            pos: d.center(),
                            value: healed,
                            n: cost,
                            ..Default::default()
                        },
                    );
                }
            } else if let Some(old) = self.nearby_pot() {
                let kind = self.garden_seed();
                let mut plant = self.plant_in(old);
                if old.time > 0. {
                    self.tip("A terra ainda está se recuperando.");
                } else if kind.cost() > self.mission.funds {
                    self.tip(&format!(
                        "Faltam {} pontos de plantio.",
                        kind.cost() - self.mission.funds
                    ));
                } else if let Some(issue) = self.placement_issue(&plant) {
                    self.tip(issue);
                } else {
                    let index = self.defenses.iter().position(|d| d.id == plant.id).unwrap();
                    plant.id = self.id();
                    if kind == DefenseKind::Bloom {
                        let view = self.player.pos - plant.pos;
                        let yaw = view.x.atan2(-view.z);
                        plant.turret = Some(Turret::plant(
                            plant.id,
                            plant.pos + Vec3::Y * 0.29,
                            plant.time,
                            yaw,
                        ));
                    }
                    self.burst(plant.pos + Vec3::Y * 0.55, 18, kind.color());
                    self.defense_sound(&plant, "plant", 0.8);
                    self.replace_in_pot(index, plant);
                    self.mission.funds -= kind.cost();
                    self.emit("planted", Event::default());
                }
            } else {
                self.tip("Aproxime-se de um vaso vazio ou ferido.");
            }
        }
    }
    fn replace_in_pot(&mut self, i: usize, d: Defense) {
        let base = self.world.obstacles.len() - self.defenses.len();
        self.world.obstacles[base + i] = d.bounds();
        self.defenses[i] = d;
        self.refresh_routes();
    }
    pub(crate) fn empty_pot(&mut self, i: usize) {
        let d = self.defenses[i].clone();
        self.lose_contact(Target::Defense(d.id));
        self.burst(d.center(), 18, d.kind.color());
        self.defense_sound(&d, "timber", 0.7);
        let mut pot = Defense::new(DefenseKind::Pot, d.pos, d.yaw, true, 0);
        pot.id = self.id();
        pot.time = REGROW;
        self.replace_in_pot(i, pot);
    }
    pub(crate) fn dew_pulse(&mut self, d: &Defense) -> bool {
        let mut targets = self.team_targets(d.friendly);
        if d.friendly && self.mode == "defesa" {
            targets.push(Target::Core);
        }
        let owner = self.source_actor(d.owner, d.friendly);
        let mut active = false;
        for t in targets {
            if !self.target_alive(t)
                || dist(d.pos, self.target_pos(t)) > DEW_RADIUS
                || !self.clear_from_defense(d.id, d.center(), self.target_body(t), 0.015)
            {
                continue;
            }
            // Pots count toward the planter's assistance, but cannot build Surto.
            let amount = if t == Target::Core { 4. } else { 7. };
            let heal = self.restore_by(None, t, amount);
            if heal <= 0. {
                continue;
            }
            if let Some(actor) = owner.filter(|&actor| actor != t) {
                self.credit_human_assistance(actor, heal);
            }
            if t == Target::Player {
                self.emit(
                    "heal",
                    Event {
                        value: heal,
                        ..Default::default()
                    },
                )
            } else if self.is_partner(t) {
                self.partner_feedback(
                    t,
                    Event {
                        kind: "heal".into(),
                        value: heal,
                        ..Default::default()
                    },
                );
            }
            active = true;
            let point = self.target_body(t);
            self.beam(
                d.center() + Vec3::Y * 0.32,
                point,
                "spark",
                d.kind.color(),
                false,
            );
            self.burst(point, 5, d.kind.color());
        }
        if active {
            self.garden_pulse_sound(d, "heal", 12.);
        }
        active
    }

    pub(crate) fn thorn_pulse(&mut self, d: &Defense) -> bool {
        let mut hit = false;
        for i in 0..self.enemies.len() {
            let target = Target::Enemy(i);
            if !self.exposed_target(target) || dist(self.enemies[i].pos, d.pos) > THORN_RADIUS {
                continue;
            }
            let p = self.target_body(target);
            if !self.clear_from_defense(d.id, d.center(), p, 0.015) {
                continue;
            }
            self.device_damage(d.owner, true, target, 16., d.center());
            self.status_target(target, 1.25, 0.);
            self.emit(
                "beam",
                Event {
                    id: d.id,
                    ..Event::ray(d.center(), p, "seed", d.kind.color(), None)
                },
            );
            hit = true;
        }
        if hit {
            self.noise(d.pos, 8., true);
            self.noises.back_mut().unwrap().defense = Some(d.id);
            self.defense_sound(d, "swipe", 0.6);
        }
        hit
    }
    fn garden_targets(
        &self,
        d: &Defense,
        from: Vec3,
        range: f32,
    ) -> impl Iterator<Item = usize> + '_ {
        // Copy the origin so the iterator borrows only the game.
        let (id, pos) = (d.id, d.pos);
        (0..self.enemies.len()).filter(move |&i| {
            let target = Target::Enemy(i);
            self.exposed_target(target)
                && dist(self.enemies[i].pos, pos) <= range
                && self.clear_from_defense(id, from, self.target_body(target), 0.015)
        })
    }
    fn face_garden_target(&mut self, d: &Defense, point: Vec3) {
        let delta = flat(point - d.pos);
        if delta.length_squared() > 0.001 {
            let plant = self.defenses.iter_mut().find(|p| p.id == d.id).unwrap();
            plant.yaw = delta.x.atan2(delta.z);
        }
    }
    fn garden_pulse_sound(&mut self, d: &Defense, name: &str, range: f32) {
        self.noise(d.pos, range, true);
        self.noises.back_mut().unwrap().defense = Some(d.id);
        self.defense_sound(d, name, 0.65);
    }
    pub(crate) fn pepper_pulse(&mut self, d: &Defense) -> bool {
        let from = d.pos + Vec3::Y * 0.73;
        let targets = self
            .garden_targets(d, from, PEPPER_RADIUS)
            .collect::<Vec<_>>();
        let Some(&first) = targets.iter().min_by(|&&a, &&b| {
            dist(self.enemies[a].pos, d.pos).total_cmp(&dist(self.enemies[b].pos, d.pos))
        }) else {
            return false;
        };
        self.face_garden_target(d, self.enemies[first].pos);
        for i in targets {
            let target = Target::Enemy(i);
            let point = self.target_body(target);
            self.device_damage(d.owner, true, target, 24., from);
            self.beam(from, point, "fire", d.kind.color(), false);
            self.burst(point, 5, d.kind.color());
        }
        self.garden_pulse_sound(d, "swipe", 10.);
        true
    }
    pub(crate) fn bamboo_pulse(&mut self, d: &Defense) -> bool {
        let from = d.pos + Vec3::Y * 1.065;
        let priority = |i: usize| {
            let z = &self.enemies[i];
            dist(z.pos, self.core.pos) + 0.25 * dist(z.pos, d.pos)
                - if z.kind == "medico" || z.d.boss {
                    10.
                } else {
                    0.
                }
        };
        let Some(i) = self
            .garden_targets(d, from, BAMBOO_RADIUS)
            .min_by(|&a, &b| priority(a).total_cmp(&priority(b)))
        else {
            return false;
        };
        self.face_garden_target(d, self.enemies[i].pos);
        let target = Target::Enemy(i);
        let point = self.target_body(target);
        let mouth = from + flat(point - from).normalize_or_zero() * 0.23;
        let from = if self.clear_from_defense(d.id, from, mouth, 0.015)
            && self.clear_from_defense(d.id, mouth, point, 0.015)
        {
            mouth
        } else {
            from
        };
        self.device_damage(d.owner, true, target, 62., from);
        self.emit(
            "beam",
            Event {
                id: d.id,
                ..Event::ray(from, point, "seed", d.kind.color(), None)
            },
        );
        self.burst(point, 8, d.kind.color());
        self.garden_pulse_sound(d, "scrap_shot", 14.);
        true
    }
    pub(crate) fn mint_pulse(&mut self, d: &Defense) -> bool {
        let mut targets = self
            .defenses
            .iter()
            .enumerate()
            .filter(|(_, plant)| {
                plant.id != d.id
                    && plant.potted
                    && plant.friendly == d.friendly
                    && plant.time > 0.
                    && plant.hp > 0.
                    && plant.hp < plant.max_hp
                    && dist(d.pos, plant.pos) <= MINT_RADIUS
                    && self.clear_between_defenses(d, plant)
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let health = |i: usize| self.defenses[i].hp / self.defenses[i].max_hp;
        targets.sort_by(|&a, &b| health(a).total_cmp(&health(b)));
        if targets.is_empty() {
            return false;
        }
        for i in targets.into_iter().take(2) {
            let plant = &mut self.defenses[i];
            plant.hp = (plant.hp + 9.).min(plant.max_hp);
            let point = plant.center();
            self.beam(d.center(), point, "spark", d.kind.color(), false);
            self.burst(point, 5, d.kind.color());
        }
        self.garden_pulse_sound(d, "heal", 8.);
        true
    }
    pub(crate) fn prepare_defense(&mut self) {
        // The first encounter teaches the lane. Each later group keeps its
        // character even after shuffling the order of the three attackers.
        let w = self.mission.wave;
        let duo = self.duo_garden();
        let stage = defense_stage(w);
        let block = defense_block(w);
        let (squads, fronts): (&[[&str; 3]], usize) = match stage {
            1 => (
                &[
                    ["marujo", "cuspidor", "marujo"],
                    ["marujo", "cuspidor", "sprinter"],
                ],
                1,
            ),
            2 => (
                &[
                    ["escudo", "cuspidor", "zelador"],
                    ["sprinter", "bomba", "apicultor"],
                    ["escudo", "medico", "cuspidor"],
                ],
                2,
            ),
            3 => (
                &[
                    ["morcego", "sprinter", "marujo"],
                    ["morcego", "ninja", "arqueiro"],
                    ["sprinter", "ilusionista", "morcego"],
                    ["mergulhador", "morcego", "maquinista"],
                ],
                2,
            ),
            4 => (
                &[
                    ["bruto", "escudo", "medico"],
                    ["roqueiro", "bomba", "mineiro"],
                    ["geada", "capitao", "marujo"],
                    ["ferreiro", "medico", "cartografo"],
                    ["escudo", "sprinter", "apicultor"],
                ],
                4,
            ),
            _ => (
                &[
                    ["marujo", "sprinter", "cuspidor"],
                    ["ferreiro", "bomba", "geada"],
                    ["capitao", "marujo", "morcego"],
                    ["medico", "ninja", "escudo"],
                    ["apicultor", "zelador", "maquinista"],
                    ["cartografo", "arqueiro", "sprinter"],
                ],
                4,
            ),
        };
        // Later blocks add mixed groups rather than inflate the original
        // wave indefinitely. Keep a breather after every boss fight.
        const REINFORCEMENTS: [[&str; 3]; 10] = [
            ["escudo", "marujo", "apicultor"],
            ["zelador", "sprinter", "cuspidor"],
            ["morcego", "maquinista", "arqueiro"],
            ["bruto", "medico", "ninja"],
            ["roqueiro", "ferreiro", "geada"],
            ["capitao", "morcego", "apicultor"],
            ["cartografo", "escudo", "ilusionista"],
            ["mineiro", "mergulhador", "bomba"],
            ["ferreiro", "medico", "cuspidor"],
            ["bruto", "maquinista", "sprinter"],
        ];
        let extra_groups = [0, 2, 3, 4][block as usize].min(9 - squads.len());
        // Two trios per stage wrap the ten groups exactly. Offset each solo
        // block so bosses get different escorts and the heavier trios do
        // not cluster in the second wave just after a boss.
        let rotation = if duo { 0 } else { [0, 5, 4, 3][block as usize] };
        let extra_start = (stage as usize - 1) * 2 + rotation;
        let mut queue: Vec<String> = squads
            .iter()
            .copied()
            .chain(
                (0..extra_groups).map(|i| REINFORCEMENTS[(extra_start + i) % REINFORCEMENTS.len()]),
            )
            .flatten()
            .map(str::to_string)
            .collect();
        if w > 1 {
            for group in queue.chunks_mut(3) {
                for i in (1..group.len()).rev() {
                    group.swap(i, self.pick_index(i + 1));
                }
                // A shield or heavy draws fire before its escort. Keep
                // healers and buffers behind an ally on the same approach.
                if !duo {
                    if let Some(lead) = group
                        .iter()
                        .position(|id| matches!(id.as_str(), "escudo" | "bruto" | "ferreiro"))
                    {
                        group.swap(0, lead);
                    } else if matches!(group[0].as_str(), "medico" | "roqueiro" | "cartografo") {
                        group.swap(0, 1);
                    }
                }
            }
        }
        if defense_boss_wave(w) {
            queue.insert(0, mission::BOSSES[block as usize].into());
        }
        self.mission.queue = queue;
        self.mission.total = self.mission.queue.len();
        let gate_count = self.world.spawns.len();
        let reverse = w > 1 && self.rand() < 0.5;
        let first = if defense_boss_wave(w) {
            (1 + block as usize) % gate_count
        } else if w == 1 {
            0
        } else {
            self.pick_index(gate_count)
        };
        let fronts = if block > 0 {
            gate_count
        } else {
            fronts.min(gate_count)
        };
        self.mission.entrances = (0..fronts)
            .map(|i| {
                let offset = if reverse { gate_count - i } else { i };
                point(self.world.spawns[(first + offset) % gate_count])
            })
            .collect();
        if duo {
            self.prepare_duo_defense();
        } else if defense_night(w) && gate_count > 2 {
            // On night raids split the opening attack across the widest pair.
            // The boss keeps its announced gate and the first escort flanks it.
            let gates = &self.world.spawns;
            let gap = |i: usize| (point(gates[i]) - point(gates[first])).length_squared();
            let far = (0..gate_count)
                .max_by(|&a, &b| gap(a).total_cmp(&gap(b)))
                .unwrap();
            let flank = point(gates[far]);
            let order = &mut self.mission.entrances;
            if let Some(i) = order.iter().position(|&gate| gate == flank) {
                order.swap(1, i);
            } else {
                order[1] = flank;
            }
        }
        if w == 1 {
            self.setup_garden();
            self.mission.funds = STARTING_FUNDS;
            self.mission.prep = 30.;
        } else {
            self.mission.prep = if defense_boss_wave(w) && block > 0 {
                24.
            } else {
                18.
            };
            for pot in &mut self.defenses {
                if pot.kind == DefenseKind::Pot {
                    pot.time = 0.;
                }
            }
        }
        self.mission.pressure = 0.;
        self.mission.spawn_in = 0.;
    }
    /// The first preparation precedes the LAN partner's creation. This
    /// also runs for all later waves after the regular solo pattern.
    pub(super) fn prepare_duo_defense(&mut self) {
        let wave = self.mission.wave;
        let squad = match defense_stage(wave) {
            1 => ["marujo", "sprinter", "cuspidor"],
            2 => ["escudo", "zelador", "cuspidor"],
            3 => ["morcego", "ninja", "arqueiro"],
            4 => ["ferreiro", "sprinter", "medico"],
            _ => ["escudo", "medico", "capitao"],
        };
        if defense_boss_wave(wave) {
            drop(self.mission.queue.splice(1..1, squad.map(str::to_string)));
        } else {
            self.mission.queue.extend(squad.map(str::to_string));
        }
        self.mission.total = self.mission.queue.len();
        // Start at the authored opening gate; extend the order to all
        // physical fronts so a second player can defend a distinct route.
        let gates = &self.world.spawns;
        let first = self.mission.entrances[0];
        let start = gates
            .iter()
            .position(|&gate| point(gate) == first)
            .unwrap_or(0);
        let reverse = self.mission.entrances.get(1).is_some_and(|&next| {
            next == point(gates[(start + gates.len() - 1) % gates.len()])
        });
        self.mission.entrances = (0..gates.len())
            .map(|i| {
                let offset = if reverse { gates.len() - i } else { i };
                point(gates[(start + offset) % gates.len()])
            })
            .collect();
    }

    pub fn garden_hint(&self) -> &'static str {
        let wave = self.mission.wave;
        if wave == DEFENSE_WAVES {
            return "Última noite. O chefe vem com reforços.";
        }
        if defense_boss_wave(wave) {
            return "O chefe vem com reforços.";
        }
        if defense_block(wave) > 0 && defense_stage(wave) < 3 {
            return "Ataque por várias frentes. Proteja os vasos.";
        }
        match defense_stage(wave) {
            1 if self.duo_garden() => "Ataque por várias frentes. Proteja os vasos.",
            1 => "Vigie a primeira entrada.",
            2 => "Contorne os escudos e proteja as entradas.",
            3 => "Ataque noturno. Vigie os céus.",
            _ => "Cerco. Derrube os médicos primeiro.",
        }
    }
    pub fn hard_wave(&self) -> bool {
        self.mission.prep <= 0.
            && match self.mode.as_str() {
                "defesa" => defense_night(self.mission.wave),
                "infinito" => self.mission.wave > 0 && self.mission.wave % 3 == 0,
                _ => false,
            }
    }
    pub fn night(&self) -> f32 {
        let t = self.mission.dusk;
        t * t * (3. - 2. * t)
    }
    fn entrance_warning_active(&self) -> bool {
        let m = &self.mission;
        m.prep > 0.
            || (m.spawn_in > 0.
                && m.spawn_in <= 1.75
                && (self.duo_garden() || m.reinforcements() % 3 == 0))
    }

    /// World marker for an approaching squad. The radar keeps the full route.
    pub fn announced_entrance(&self) -> Option<Vec3> {
        if self.entrance_warning_active() {
            self.next_entrance()
        } else {
            None
        }
    }

    /// Next distinct front in a LAN wave. Replicas have the same entrance
    /// order and defender positions, so no extra network field is needed.
    pub fn announced_secondary_entrance(&self) -> Option<Vec3> {
        if !self.duo_garden() || !self.entrance_warning_active() {
            return None;
        }
        let first = self.next_spawn_site()?;
        let id = self.mission.queue.get(1)?;
        let d = data().zombies.iter().find(|d| d.id == *id)?;
        let order = self.duo_order_after(first.lane);
        self.find_spawn_site(&order, d).map(|site| site.anchor)
    }

    fn defender_distance(&self, point: Vec3) -> f32 {
        if !self.duo_garden() {
            return dist(point, self.player.pos);
        }
        self.allies
            .iter()
            .filter(|z| Some(z.id) == self.partner_id && z.hp > 0.)
            .map(|z| dist(point, z.pos))
            .chain((self.player.hp > 0.).then(|| dist(point, self.player.pos)))
            .fold(f32::INFINITY, f32::min)
    }

    /// Ordered physical attack routes, including gate and core endpoints.
    pub fn defense_lanes(&self) -> &'static [Vec<[f32; 2]>] {
        if self.mode == "defesa" {
            data().gardens[&self.config.map].lanes.as_slice()
        } else {
            &[]
        }
    }

    // Choose the advertised approach and a spawn near it together. A local
    // search cannot silently pick a different entrance or cross a wall.
    fn spawn_site(
        &self,
        lane: usize,
        anchor: Vec3,
        next: usize,
        d: &EnemyDef,
    ) -> Option<SpawnSite> {
        if self.defender_distance(anchor) <= 14.3 || dist(self.core.pos, anchor) < 15. {
            return None;
        }
        let r = path_radius(d.radius);
        let pos = [
            Vec3::ZERO,
            Vec3::X * 1.3,
            -Vec3::X * 1.3,
            Vec3::Z * 1.3,
            -Vec3::Z * 1.3,
        ]
        .into_iter()
        .map(|offset| anchor + offset)
        .filter(|&p| {
            self.world.can_stand_height(p, d.radius + 0.1, d.height)
                && clear_path_body(&self.world.obstacles, p, anchor, r, 0., d.height)
                && self.defender_distance(p) >= 13.
                && dist(self.core.pos, p) >= 15.
                && !self
                    .alive()
                    .any(|z| dist(z.pos, p) < z.d.radius + d.radius + 0.35)
        })
        .min_by(|&a, &b| {
            let weight =
                |p| dist(p, anchor) * 2.55 + self.spawn_penalty(p, false, d.radius, d.height);
            weight(a).total_cmp(&weight(b))
        })?;
        Some(SpawnSite {
            lane,
            anchor,
            pos,
            next,
        })
    }

    fn duo_order_after(&self, last: usize) -> Vec<usize> {
        let gates = &self.world.spawns;
        let entrances = &self.mission.entrances;
        let index = entrances
            .iter()
            .position(|&gate| gate == point(gates[last]))
            .unwrap_or(0);
        (1..entrances.len())
            .filter_map(|offset| {
                let gate = entrances[(index + offset) % entrances.len()];
                gates.iter().position(|&p| point(p) == gate)
            })
            .collect()
    }

    fn next_spawn_site(&self) -> Option<SpawnSite> {
        let m = &self.mission;
        let id = m.queue.first()?;
        let d = data().zombies.iter().find(|d| d.id == *id)?;
        if m.entrances.is_empty() {
            return None;
        }
        let gates = &self.world.spawns;
        let squad = m.reinforcements() / 3;
        // Solo keeps trios together. In a LAN room the order rotates after
        // every actual spawn so consecutive attackers approach two fronts.
        let boss_sent = defense_boss_wave(m.wave) && m.spawned > 0;
        let start = if self.duo_garden() {
            0
        } else {
            (squad as usize + usize::from(boss_sent)) % m.entrances.len()
        };
        let mut order = Vec::with_capacity(gates.len());
        for offset in 0..m.entrances.len() {
            let gate = m.entrances[(start + offset) % m.entrances.len()];
            if let Some(i) = gates.iter().position(|&p| point(p) == gate) {
                order.push(i);
            }
        }
        for i in 0..gates.len() {
            if !order.contains(&i) {
                order.push(i);
            }
        }
        self.find_spawn_site(&order, d)
    }

    fn find_spawn_site(&self, order: &[usize], d: &EnemyDef) -> Option<SpawnSite> {
        let gates = &self.world.spawns;
        // A free alternate gate beats the interior of a camped gate.
        // In a room, however, a safe point on a distinct route takes
        // precedence over reusing the previous spawn's lane.
        let distinct = if self.duo_garden() && self.mission.spawned > 0 && order.len() == gates.len() {
            order.len().saturating_sub(1)
        } else {
            order.len()
        };
        let (fronts, last) = order.split_at(distinct);
        for lanes in [fronts, last] {
            for &lane in lanes {
                if let Some(site) = self.spawn_site(lane, point(gates[lane]), 1, d) {
                    return Some(site);
                }
            }
            for &lane in lanes {
                let Some(site) = self.spawn_along_lane(lane, d) else {
                    continue;
                };
                return Some(site);
            }
        }
        None
    }

    // If every entrance is covered, advance the warned entrance along its
    // authored route, still outside weapon contact range and clear of the core.
    fn spawn_along_lane(&self, lane: usize, d: &EnemyDef) -> Option<SpawnSite> {
        let points = self.defense_lanes().get(lane)?;
        for (segment, pair) in points.windows(2).enumerate() {
            let from = point(pair[0]);
            let to = point(pair[1]);
            let steps = (dist(from, to) / 2.).ceil().max(1.) as usize;
            for step in 1..=steps {
                let anchor = from.lerp(to, step as f32 / steps as f32);
                if let Some(site) = self.spawn_site(lane, anchor, segment + 1, d) {
                    return Some(site);
                }
            }
        }
        None
    }

    pub fn next_entrance(&self) -> Option<Vec3> {
        self.next_spawn_site().map(|site| site.anchor)
    }

    pub(crate) fn garden_route_goal(&mut self, index: usize) -> Option<Vec3> {
        let z = &self.enemies[index];
        let mut march = z.garden_march?;
        let was_following = march.following;
        march.following = false;
        let points = self.defense_lanes().get(march.lane)?;
        let reach = (z.d.radius + 0.35).max(1.15);
        let pos = flat(z.pos);
        let mut covered = 0.;
        let mut closest = f32::INFINITY;
        let mut advanced = march.next;
        let mut rejoin = None;
        let y = if z.d.fly { space::FLIGHT_FLOOR } else { 0. };
        // Sampled curves contain very short segments. Project the actor
        // onto the nearby forward part of the route instead of requiring
        // it to stop at every sampled coordinate. After combat it can
        // rejoin farther ahead, but never move its cursor backward.
        for i in march.next..points.len() {
            let a = point(points[i - 1]);
            let b = point(points[i]);
            let line = b - a;
            let length = line.length();
            let t = ((pos - a).dot(line) / line.length_squared().max(0.001)).clamp(0., 1.);
            let gap = dist(pos, a + line * t);
            if gap <= reach && gap <= closest {
                closest = gap;
                advanced = if dist(pos, b) <= reach { i + 1 } else { i };
            } else if !was_following
                && !closest.is_finite()
                && gap <= 5.
                && rejoin.is_none_or(|(_, best)| gap < best)
                && clear_path_body(
                    &self.world.obstacles,
                    z.pos,
                    a + line * t,
                    path_radius(z.d.radius),
                    y,
                    z.d.height,
                )
            {
                rejoin = Some((i, gap));
            }
            covered += length;
            if was_following && covered > 8. {
                break;
            }
        }
        if !closest.is_finite() {
            if let Some((next, _)) = rejoin {
                advanced = next;
            } else if !was_following
                && dist(pos, self.core.pos) < dist(point(points[march.next]), self.core.pos)
            {
                // A pursuit ended beyond the lane's rejoin corridor. Let
                // navigation finish the siege instead of backtracking to
                // a distant bend and picking up the same distraction again.
                self.enemies[index].garden_march = None;
                return None;
            }
        }
        march.next = march.next.max(advanced);
        // The final straight segment approaches the core normally: ranged
        // attackers choose a firing position and melee enemies reserve
        // an available striking slot.
        if march.next + 1 >= points.len() {
            self.enemies[index].garden_march = None;
            return None;
        }
        let first = point(points[march.next]);
        let mut goal = first;
        let mut length = 0.;
        for i in march.next + 1..points.len() - 1 {
            let next = point(points[i]);
            length += dist(point(points[i - 1]), next);
            if length > 4. {
                break;
            }
            let chord = next - pos;
            // Follow the curve instead of cutting a wide corner. A small
            // deviation is enough for smooth movement and crowd separation.
            let stays_on_route = points[march.next..i].iter().all(|&p| {
                let p = point(p);
                let t = ((p - pos).dot(chord) / chord.length_squared().max(0.001)).clamp(0., 1.);
                dist(p, pos + chord * t) < 0.9
            });
            if !stays_on_route
                || !clear_path_body(
                    &self.world.obstacles,
                    z.pos,
                    next,
                    path_radius(z.d.radius),
                    y,
                    z.d.height,
                )
            {
                break;
            }
            goal = next;
        }
        self.enemies[index].garden_march = Some(march);
        Some(goal)
    }

    // Movement and spacing must agree on the same firing lane. Otherwise
    // the last gunner backs out of the doorway before releasing every shot.
    pub(crate) fn siege_distance(&self, z: &Enemy) -> Option<f32> {
        let m = &self.mission;
        (self.mode == "defesa"
            && z.d.shot.is_some()
            && !z.d.boss
            && m.prep <= 0.
            && m.spawned > 0
            && m.queue.is_empty()
            && self.time - m.last_progress > 6.
            && self.alive().take(3).count() <= 2)
            .then_some((z.d.range * 0.42).min(6.))
    }
    pub(crate) fn send_attackers(&mut self, dt: f32, live: usize) {
        let duo = self.duo_garden();
        let m = &mut self.mission;
        if m.queue.is_empty() {
            return;
        }
        // A burst of actual damage buys a short respite. It never removes
        // an opponent or changes their health, sight or accuracy.
        m.pressure = (m.pressure - dt * 0.055).max(0.);
        if live > 0 && m.pressure >= 0.29 && self.time >= m.rest_until {
            m.rest_until = self.time + 10.;
            m.pressure = 0.;
            m.spawn_in = m.spawn_in.max(3.6);
        }
        let stage = defense_stage(m.wave);
        let block = defense_block(m.wave);
        let live_limit = (stage + 2 + block).min(10) as usize + if duo { 2 } else { 0 };
        if m.spawn_in > 0. || live >= live_limit {
            return;
        }
        let Some(site) = self.next_spawn_site() else {
            self.mission.spawn_in = 0.3;
            return;
        };
        let id = self.mission.queue.remove(0);
        let i = self.spawn_at(&id, site.pos);
        if self
            .defense_lanes()
            .get(site.lane)
            .is_some_and(|points| site.next + 1 < points.len())
        {
            self.enemies[i].garden_march = Some(March {
                lane: site.lane,
                next: site.next,
                following: false,
            });
        }
        if duo {
            let gate = point(self.world.spawns[site.lane]);
            let i = self
                .mission
                .entrances
                .iter()
                .position(|&p| p == gate)
                .unwrap_or(0);
            let len = self.mission.entrances.len();
            self.mission.entrances.rotate_left((i + 1) % len);
        }
        let m = &mut self.mission;
        m.last_progress = self.time;
        let in_group = m.reinforcements() % 3;
        let interval = if in_group == 0 {
            3.55 - 0.15 * block as f32
        } else {
            let gap = (2.59 - 0.30 * stage as f32 - 0.08 * block as f32).max(1.0);
            // Let the escort close up behind the lead. Return those seconds
            // before the third attacker so the next warning stays on time.
            let shift = if duo || m.wave == 1 {
                0.
            } else {
                (gap - 1.).min(0.45)
            };
            if in_group == 1 {
                gap - shift
            } else {
                gap + shift
            }
        };
        let pace = if duo { 0.85 } else { 1. };
        m.spawn_in = interval * self.d.pace * pace;
    }
    pub(crate) fn start_defense(&mut self) {
        self.mission.prep = 0.;
        self.mission.started_at = self.time;
        self.mission.spawn_in = 0.;
        self.mission.rest_until = self.time;
        self.mission.pressure = 0.;
        self.objective_notice(
            &format!("Onda {} de {}", self.mission.wave, DEFENSE_WAVES),
            "",
            self.garden_hint(),
            1.85,
        );
        self.objective_sound(if self.hard_wave() { "rumble" } else { "wave" }, "", 0.86);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn garden(map: &str) -> Game {
        Game::new(
            Config {
                map: map.into(),
                mode: "defesa".into(),
                ..Default::default()
            },
            848,
        )
    }
    // Fixed historical positions from the regular streets exercise their
    // original door jamb, truck and healing-plant regression cases.
    fn street_fixture(map: &str) -> Game {
        let mut g = garden(map);
        g.core.pos = Vec3::ZERO;
        g.world = data().maps.iter().find(|m| m.id == map).unwrap().clone();
        g.player.pos = Vec3::Z * 5.65;
        g.nav = Navigation::default();
        g.world
            .obstacles
            .extend(g.defenses.iter().map(Defense::bounds));
        g.refresh_routes();
        g
    }
    fn approach(g: &mut Game, i: usize) {
        let p = g.defenses[i].pos;
        let start = g.player.pos;
        for a in 0..12 {
            let delta = direction(a as f32 * std::f32::consts::TAU / 12., 0.) * 1.6;
            let end = p - delta;
            if !g.world.can_stand(end, 0.33) {
                continue;
            }
            if !g
                .nav
                .route(&g.world.obstacles, start, end, 0.36)
                .last()
                .is_some_and(|q| dist(*q, end) < 0.01)
            {
                continue;
            }
            g.player.pos = end;
            g.player.yaw = delta.x.atan2(-delta.z);
            if g.nearby_pot().is_some_and(|d| d.id == g.defenses[i].id) {
                return;
            }
        }
        panic!("{} vaso {i} inacessível em {p:?}", g.world.id)
    }
    fn fill(g: &mut Game, i: usize, kind: DefenseKind) {
        approach(g, i);
        g.mission.seed_index = SEEDS.iter().position(|&v| v == kind).unwrap();
        g.garden_input(&Input {
            target_move: true,
            ..Default::default()
        });
        assert_eq!(g.defenses[i].kind, kind, "{} / {i}", g.world.id);
    }
    #[test]
    fn solo_squads_send_armor_before_support_and_rotate_reinforcements() {
        let mut g = garden("vila");
        let mut previous = Vec::new();
        for wave in 2..=DEFENSE_WAVES {
            g.mission.wave = wave;
            g.prepare_defense();
            let offset = usize::from(defense_boss_wave(wave));
            let squads = &g.mission.queue[offset..];
            for group in squads.chunks_exact(3) {
                let armored = |id: &String| matches!(id.as_str(), "escudo" | "bruto" | "ferreiro");
                if group.iter().any(armored) {
                    assert!(armored(&group[0]), "{wave}: {group:?}");
                }
                assert!(!matches!(
                    group[0].as_str(),
                    "medico" | "roqueiro" | "cartografo"
                ));
            }
            if defense_stage(wave) == 1 {
                let mut escort = squads[6..9].to_vec();
                escort.sort();
                assert_ne!(escort, previous);
                previous = escort;
            }
        }
    }

    #[test]
    fn escort_closes_the_gap_without_shortening_the_trio_cycle() {
        let mut g = garden("vila");
        g.mission.wave = 2;
        g.prepare_defense();
        g.start_defense();
        g.send_attackers(0., 0);
        let first = g.mission.spawn_in;
        g.mission.spawn_in = 0.;
        g.send_attackers(0., 1);
        let second = g.mission.spawn_in;
        assert_eq!(g.mission.spawned, 2);
        assert!(first < second);
        assert!((first + second - 2. * 1.99 * g.d.pace).abs() < 0.001);
        assert!(g.announced_entrance().is_none());
    }

    #[test]
    fn defense_progression_increases_bounded_pressure_and_rotates_the_bosses() {
        let mut g = garden("vila");
        let mut totals = [0; DEFENSE_BOSS_INTERVAL as usize];
        let mut previous_hp = 0.;
        let mut previous_damage = 0.;
        let marujo = data().zombies.iter().find(|z| z.id == "marujo").unwrap();
        for wave in 1..=DEFENSE_WAVES {
            if wave > 1 {
                g.mission.wave = wave;
                g.prepare_defense();
            }
            let stage = defense_stage(wave) as usize - 1;
            let boss = wave % DEFENSE_BOSS_INTERVAL == 0;
            let block = defense_block(wave);
            let total = g.mission.queue.len();
            assert_eq!(total, g.mission.total);
            assert!(total >= totals[stage] && total <= 28, "{wave}");
            totals[stage] = total;
            assert_eq!((total - usize::from(boss)) % 3, 0);
            let bosses: Vec<_> = g
                .mission
                .queue
                .iter()
                .filter(|id| data().zombies.iter().any(|z| z.id == **id && z.boss))
                .collect();
            assert_eq!(bosses.len(), usize::from(boss));
            if boss {
                assert_eq!(g.mission.queue[0], mission::BOSSES[block as usize]);
                assert_eq!(
                    g.mission.entrances[0],
                    point(g.world.spawns[(1 + block as usize) % g.world.spawns.len()])
                );
            }
            if stage == 0 {
                g.enemies.clear();
                let i = g.add_enemy("marujo", Vec3::ZERO);
                let z = &g.enemies[i];
                assert!(z.hp > previous_hp && z.d.damage > previous_damage);
                previous_hp = z.hp;
                previous_damage = z.d.damage;
                assert!(z.hp <= marujo.hp * g.d.hp * 1.55 + 1.);
                g.enemies.clear();
            }
        }
        assert_eq!(g.mission.funds, STARTING_FUNDS);
    }

    #[test]
    fn heavy_waves_warn_in_advance_and_daylight_returns_in_preparation() {
        let mut g = garden("vila");
        for wave in 1..=DEFENSE_WAVES {
            assert!(!g.hard_wave());
            assert!(g.next_entrance().is_some());
            if wave > 1 {
                for _ in 0..20 {
                    g.step(0.25, &Input::default());
                }
                assert!(g.mission.prep > 0. && g.night() == 0.);
            }
            let gate = g.next_entrance().unwrap();
            g.events.clear();
            g.update_mission(g.mission.prep);
            let hard = matches!((wave - 1) % DEFENSE_BOSS_INTERVAL, 2 | 4);
            assert_eq!(g.hard_wave(), hard);
            assert_eq!(
                g.events.iter().filter(|e| e.name == "rumble").count(),
                usize::from(hard)
            );
            assert!(
                dist(g.enemies[0].pos, gate) < 4.,
                "{wave} {:?} {gate:?}",
                g.enemies[0].pos
            );
            for _ in 0..15 {
                g.step(0.25, &Input::default());
            }
            assert_eq!(g.night(), if hard { 1. } else { 0. });
            g.mission.queue.clear();
            g.enemies.clear();
            g.update_mission(0.02);
            if wave < DEFENSE_WAVES {
                assert!(g.choose(0));
            }
        }
    }
    #[test]
    fn gate_warning_leads_each_trio_and_respects_every_boss() {
        let mut g = garden("vila");
        assert_eq!(g.announced_entrance(), g.next_entrance());
        g.update_mission(g.mission.prep);
        g.mission.spawn_in = 1.;
        assert_eq!(g.announced_entrance(), None);
        g.mission.spawned = 3;
        assert_eq!(g.announced_entrance(), g.next_entrance());
        for wave in (DEFENSE_BOSS_INTERVAL..=DEFENSE_WAVES).step_by(DEFENSE_BOSS_INTERVAL as usize)
        {
            g.mission.wave = wave;
            g.mission.spawned = 3;
            assert_eq!(g.announced_entrance(), None);
            g.mission.spawned = 4;
            assert_eq!(g.announced_entrance(), g.next_entrance());
        }
        g.mission.queue.clear();
        assert_eq!(g.announced_entrance(), None);
        assert!(g.status().ends_with("1 restante"));
        g.mode = "infinito".into();
        assert!(g.status().ends_with("1 restante"));
    }
    #[test]
    fn damage_delays_but_never_skips_attackers() {
        let mut g = garden("vila");
        g.update_mission(g.mission.prep);
        let total = g.mission.queue.len();
        g.mission.spawn_in = 0.1;
        g.harm(Target::Core, 110., Vec3::X, false);
        g.update_mission(0.12);
        assert!(g.mission.spawn_in > 3.);
        assert_eq!(g.mission.queue.len(), total);
        g.update_mission(3.8);
        assert_eq!(g.mission.queue.len(), total - 1);
    }
    #[test]
    fn late_guard_reaches_the_core_behind_the_first_two_attackers() {
        // In the second wave on this lane the guard used to swap between
        // two outer positions, 3 m from the core and outside melee reach.
        let mut g = Game::new(
            Config {
                map: "vila".into(),
                plant: "pitaya".into(),
                mode: "defesa".into(),
                ..Default::default()
            },
            19,
        );
        g.player.bonus_time = 60.;
        g.mission.wave = 2;
        g.prepare_defense();
        g.mission.prep = 0.001;
        for _ in 0..45 * 75 {
            let before = g.core.hp;
            g.step(1. / 45., &Input::default());
            if g.enemies
                .iter()
                .any(|z| z.kind == "escudo" && z.target == Some(Target::Core) && z.attack == 1.)
            {
                assert!(g.core.hp < before);
                return;
            }
        }
        panic!("O Barricada não chegou ao alcance de ataque do broto");
    }

    #[test]
    fn wounded_siege_attacker_finishes_its_swing_under_fire() {
        let mut g = garden("neon");
        g.start_defense();
        g.mission.queue.clear();
        g.mission.spawned = g.mission.total as u32;
        g.player.pos = Vec3::ZERO;
        let i = g.add_enemy("marujo", g.core.pos + Vec3::X * 1.15);
        g.enemies[i].angle = -std::f32::consts::FRAC_PI_2;
        g.enemies[i].cd = 0.;
        let hp = g.core.hp;
        g.step(1. / 45., &Input::default());
        assert!(g.enemies[i].wind > 0.);
        g.hit(i, g.enemies[i].hp * 0.79, false, "gun");
        assert!(g.enemies[i].wind > 0.);
        for _ in 0..45 {
            g.step(1. / 45., &Input::default());
            assert!(!g.enemies[i].moving_to_cover());
        }
        assert!(g.core.hp < hp);
    }

    #[test]
    fn garden_flyer_rounds_the_north_east_jamb_in_ruins() {
        let mut g = street_fixture("ruinas");
        // This spawn is 15 cm from the first waypoint. Stopping there
        // before clearing the corner used to stall the entire wave.
        let start = Vec3::new(10., 0., -19.7);
        let i = g.add_enemy("morcego", start);
        for _ in 0..180 {
            g.step(1. / 45., &Input::default());
        }
        assert!(
            dist(g.enemies[i].pos, g.core.pos) < 17.,
            "{:?}",
            g.enemies[i].pos
        );
    }
    #[test]
    fn flyer_over_the_truck_routes_around_its_cab() {
        let mut g = street_fixture("ruinas");
        let start = Vec3::new(15.526_999, 1.42, -17.545);
        let i = g.add_enemy("morcego", start);
        let z = &g.enemies[i];
        assert!(!g
            .world
            .can_stand_height(flat(start), z.d.radius, z.d.height));
        assert!(g.world.can_stand_height(start, z.d.radius, z.d.height));
        for _ in 0..225 {
            g.step(1. / 45., &Input::default());
        }
        assert!(
            dist(g.enemies[i].pos, g.core.pos) < 17.,
            "{:?}",
            g.enemies[i].pos
        );
    }
    #[test]
    fn gunner_changes_lane_when_the_broto_intercepts_shots_at_a_healer() {
        let mut g = street_fixture("vila");
        // This alignment exercises the narrow lane on the far side of the
        // broto, independently of the chosen garden layout.
        let mut pot = g.defenses[3].clone();
        pot.pos = Vec3::new(-2.92857, 0., -3.01056);
        g.replace_in_pot(3, pot);
        fill(&mut g, 3, DefenseKind::Dew);
        g.player.pos = Vec3::Z * 18.;
        g.start_defense();
        g.mission.queue.clear();
        g.mission.spawned = g.mission.total as u32;
        g.time = 25.;
        g.core.hp -= 75.;
        g.defenses[3].age = 8.;
        g.defenses[3].pulse_age = 0.;
        g.defenses[3].hp = 2.;
        let i = g.add_enemy("apicultor", Vec3::new(3.99, 0., 3.38));
        let z = &mut g.enemies[i];
        z.hp = 36.;
        z.awareness.contact = Some(Target::Defense(g.defenses[3].id));
        z.awareness.last_seen = Some(g.defenses[3].pos);
        z.awareness.seen_at = g.time;
        z.awareness.has_visual = true;
        z.ability = 100.;
        for _ in 0..(45 * 15) {
            g.step(1. / 45., &Input::default());
            if g.defenses[3].kind == DefenseKind::Pot {
                return;
            }
        }
        panic!(
            "A flor ainda está de pé, atirador em {:?}",
            g.enemies[i].pos
        );
    }
    #[test]
    fn garden_has_distinct_authored_approaches() {
        let mut counts = std::collections::BTreeSet::new();
        for base in data()
            .maps
            .iter()
            .filter(|m| data().supports("defesa", &m.id))
        {
            let mut g = garden(&base.id);
            assert_eq!(g.world.id, format!("defesa-{}", base.id));
            let gate_count = g.world.spawns.len();
            assert!((2..=4).contains(&gate_count), "{}", base.id);
            counts.insert(gate_count);
            assert_eq!(g.defense_lanes().len(), gate_count);
            for (i, lane) in g.defense_lanes().iter().enumerate() {
                let gate = lane[0];
                assert_eq!(gate, g.world.spawns[i]);
                assert_eq!(point(*lane.last().unwrap()), g.core.pos);
                assert!(lane.len() >= 2);
                assert!(dist(point(gate), g.core.pos) > 28., "{} {gate:?}", base.id);
                assert!(g.world.can_stand_height(point(gate), 1.12, 4.));
                assert!(!g.world.spawns[..i].contains(&gate));
                assert!(lane
                    .windows(2)
                    .all(|pair| dist(point(pair[0]), point(pair[1])) > 0.001));
            }
            for wave in 2..=DEFENSE_WAVES {
                g.mission.wave = wave;
                g.prepare_defense();
                let entrants = &g.mission.entrances;
                let expected = if wave < 4 { 2 } else { gate_count };
                assert_eq!(entrants.len(), expected);
                if defense_night(wave) {
                    let flank = dist(entrants[0], entrants[1]);
                    assert!(g
                        .world
                        .spawns
                        .iter()
                        .all(|&gate| dist(entrants[0], point(gate)) <= flank));
                }
                for (index, lane) in entrants.iter().enumerate() {
                    assert!(!entrants[..index].contains(lane));
                    assert!(g.world.spawns.iter().any(|&p| point(p) == *lane));
                }
            }
        }
        assert_eq!(
            counts,
            [2, 3, 4]
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
        );
    }

    #[test]
    fn defense_routes_fit_attackers_after_all_pots_are_filled() {
        let mut curved = 0;
        for map in data()
            .maps
            .iter()
            .filter(|m| data().supports("defesa", &m.id))
        {
            let mut g = garden(&map.id);
            g.mission.funds = 6 * DefenseKind::Thorn.cost();
            for i in 0..6 {
                fill(&mut g, i, DefenseKind::Thorn);
            }
            for (i, lane) in g.defense_lanes().iter().enumerate() {
                let mut distance = 0.;
                for pair in lane.windows(2) {
                    let from = point(pair[0]);
                    let to = point(pair[1]);
                    distance += dist(from, to);
                    let to = if dist(to, g.core.pos) < 2. {
                        let outward = flat(from - g.core.pos).normalize_or_zero();
                        g.core.pos + outward * 2.
                    } else {
                        to
                    };
                    if dist(from, g.core.pos) < 2. {
                        continue;
                    }
                    assert!(
                        clear_path_body(&g.world.obstacles, from, to, path_radius(1.02), 0., 4.),
                        "{} rota {i} obstruída {from:?} -> {to:?}",
                        map.id
                    );
                }
                curved += usize::from(distance > dist(point(lane[0]), g.core.pos) + 1.);
            }
        }
        assert!(curved >= 6, "há poucas rotas com desvio real: {curved}");
    }

    #[test]
    fn a_pursuit_beyond_the_lane_resumes_the_siege_without_backtracking() {
        let mut g = garden("vila");
        let start = point(g.defense_lanes()[0][0]);
        let i = g.add_enemy("marujo", start);
        g.enemies[i].garden_march = Some(March {
            lane: 0,
            next: 1,
            following: false,
        });
        assert!(g.garden_route_goal(i).is_some());
        // The player drew the attacker off its assigned approach, then
        // disappeared close to the core, out of the lane's rejoin radius.
        g.enemies[i].pos = g.core.pos - Vec3::Z * 8.;
        assert!(g.garden_route_goal(i).is_none());
        assert!(g.enemies[i].garden_march.is_none());
    }

    #[test]
    fn zombies_follow_curved_routes_until_the_final_approach() {
        for map in data()
            .maps
            .iter()
            .filter(|m| data().supports("defesa", &m.id))
        {
            let mut g = Game::new(
                Config {
                    map: map.id.clone(),
                    mode: "defesa".into(),
                    plant: "pitaya".into(),
                    ..Default::default()
                },
                19,
            );
            let (lane, points) = g
                .defense_lanes()
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| {
                    let length = |route: &Vec<[f32; 2]>| {
                        route
                            .windows(2)
                            .map(|pair| dist(point(pair[0]), point(pair[1])))
                            .sum::<f32>()
                    };
                    length(a).total_cmp(&length(b))
                })
                .unwrap();
            assert!(points.len() >= 3, "{}", map.id);
            g.player.bonus_time = 120.;
            g.mission.prep = 0.;
            g.mission.queue.clear();
            let i = g.add_enemy("marujo", point(points[0]));
            g.enemies[i].garden_march = Some(March {
                lane,
                next: 1,
                following: false,
            });
            let mut previous = 1;
            let mut following = false;
            for _ in 0..45 * 90 {
                g.step(1. / 45., &Input::default());
                g.events.clear();
                let z = &g.enemies[i];
                if let Some(march) = z.garden_march {
                    assert!(march.next >= previous);
                    previous = march.next;
                    following |= march.following;
                } else {
                    break;
                }
            }
            assert!(following, "{} ignorou a rota", map.id);
            assert!(
                g.enemies[i].garden_march.is_none(),
                "{} não chegou ao trecho final, {:?} / {previous}",
                map.id,
                g.enemies[i].pos
            );
        }
    }

    #[test]
    fn six_distributed_beds_and_automatic_safe_spawn_on_each_map() {
        for map in data()
            .maps
            .iter()
            .filter(|m| data().supports("defesa", &m.id))
        {
            let mut g = garden(&map.id);
            assert_eq!(g.defenses.len(), 6, "{}", map.id);
            assert!(g.defenses.iter().any(|d| dist(d.pos, g.core.pos) < 8.5));
            assert_eq!(
                g.defenses
                    .iter()
                    .filter(|d| dist(d.pos, g.player.pos) <= PLANT_RANGE)
                    .count(),
                1
            );
            for (i, d) in g.defenses.iter().enumerate() {
                assert!(g.defenses[..i]
                    .iter()
                    .all(|other| dist(d.pos, other.pos) >= 6.49));
            }
            assert!(
                g.nearby_pot().is_some(),
                "no pot in reach at spawn {}",
                map.id
            );
            assert!(g.world.can_stand(g.player.pos, 0.33));
            assert!(visible_segment(
                &g.world.obstacles,
                g.eye(),
                g.core.pos + Vec3::Y,
                0.01
            ));
            assert_eq!(g.mission.prep, 30.);
            assert_eq!(g.mission.funds, STARTING_FUNDS);
            assert_eq!(g.mission.total, 6);
            assert_eq!(g.mission.spawned, 0);
            let spawn = g.player.pos;
            for i in 0..6 {
                g.mission.funds = STARTING_FUNDS;
                fill(&mut g, i, SEEDS[i % 3]);
            }
            g.player.pos = spawn;
            assert!(g.defenses.iter().all(|d| d.potted));
            for _ in 0..119 {
                g.step(0.25, &Input::default());
                assert!(g.enemies.is_empty() && g.mission.prep > 0.);
            }
            g.step(0.20, &Input::default());
            assert!(g.enemies.is_empty());
            g.step(0.10, &Input::default());
            assert_eq!(g.enemies.len(), 1);
            assert_eq!(g.events.iter().filter(|e| e.name == "hover").count(), 3);
            assert_eq!(g.core.hp, g.core.hp_max);
            assert_eq!(g.player.hp, g.player.hp_max);
            assert!(g.defenses.iter().all(|d| d.hp > 0. && d.time > 0.));
            let z = &g.enemies[0];
            assert!(dist(z.pos, g.core.pos) > 14.5 && dist(z.pos, g.player.pos) > 12.5);
            assert_eq!(g.mission.prep, 0.);
        }
    }
    #[test]
    fn countdown_starts_all_waves_and_limits_spacing_and_boss_hold() {
        for map in data()
            .maps
            .iter()
            .filter(|m| data().supports("defesa", &m.id))
        {
            let mut g = garden(&map.id);
            fill(&mut g, 0, DefenseKind::Thorn);
            let previous = g.defenses[0].id;
            for w in 1..=DEFENSE_WAVES {
                let boss = w % DEFENSE_BOSS_INTERVAL == 0;
                let prep = if w == 1 {
                    30.
                } else if boss && w > DEFENSE_BOSS_INTERVAL {
                    24.
                } else {
                    18.
                };
                assert_eq!(g.mission.prep, prep);
                assert_eq!(g.mission.wave, w);
                assert_eq!(g.mission.spawned, 0);
                assert!(g.enemies.is_empty());
                assert_eq!(g.defenses[0].id, previous);
                let count = g.mission.total;
                g.player.pos = g.mission.entrances[0];
                assert!(dist(g.next_entrance().unwrap(), g.player.pos) > 14.3);
                g.update_mission(g.mission.prep);
                assert_eq!(g.mission.spawned, 1);
                assert_eq!(g.enemies[0].d.boss, boss);
                if boss {
                    assert_eq!(
                        g.enemies[0].kind,
                        mission::BOSSES[(w / DEFENSE_BOSS_INTERVAL - 1) as usize]
                    );
                }
                for i in 0..count {
                    let z = g.enemies.last().unwrap();
                    assert!(
                        dist(z.pos, g.core.pos) >= 15. && dist(z.pos, g.player.pos) >= 13.,
                        "{} {w} {}",
                        map.id,
                        z.kind
                    );
                    g.enemies.clear();
                    if i + 1 < count {
                        let delay = g.mission.spawn_in;
                        assert!(delay.is_finite() && delay >= 1. && delay <= 3.6);
                        g.update_mission(delay * 0.5);
                        assert!(g.enemies.is_empty());
                        g.update_mission(delay * 0.5 + 0.02);
                    }
                }
                assert!(g.mission.queue.is_empty());
                g.update_mission(0.016);
                if w < DEFENSE_WAVES {
                    assert!(g.choose(0));
                }
            }
            assert!(g.over.as_ref().unwrap().won);
            assert_eq!(g.mission.cleared, DEFENSE_WAVES);
        }
    }
    #[test]
    fn dead_plant_clears_aggro_then_replants_alongside_the_gate() {
        let mut g = garden("vila");
        let size = g.world.obstacles.len();
        fill(&mut g, 0, DefenseKind::Bloom);
        let id = g.defenses[0].id;
        let z = g.add_enemy("marujo", g.core.pos);
        g.enemies[z].awareness.contact = Some(Target::Defense(id));
        g.deploy(Defense::new(
            DefenseKind::Wall,
            Vec3::NEG_Z * 6.,
            0.,
            true,
            0,
        ));
        assert!(g.defenses[0].turret.is_some());
        assert_eq!(g.defenses[0].id, id);
        assert_eq!(g.defenses.len(), 7);
        g.damage_defense(id, 500.);
        g.remove_spent_defenses();
        assert!(g.enemies[z].awareness.contact.is_none());
        assert_eq!(g.defenses[0].kind, DefenseKind::Pot);
        assert!(!g.target_alive(Target::Defense(id)));
        g.garden_input(&Input {
            target_move: true,
            ..Default::default()
        });
        assert_eq!(g.defenses[0].kind, DefenseKind::Pot);
        assert_eq!(g.mission.funds, STARTING_FUNDS - DefenseKind::Bloom.cost());
        g.update_defenses(REGROW + 0.1);
        g.mission.funds = DefenseKind::Dew.cost();
        fill(&mut g, 0, DefenseKind::Dew);
        assert!(g.defenses[0].hp > 0. && g.defenses[0].id != id);
        assert_eq!(g.mission.funds, 0);
        g.update_defenses(26.);
        assert!(g.defenses[0].turret.is_none());
        assert_eq!(g.world.obstacles.len(), size);
        for (d, o) in g.defenses.iter().zip(&g.world.obstacles[size - 6..]) {
            assert_eq!(d.bounds().h, o.h);
        }
    }
    #[test]
    fn planting_is_paid_only_on_success_and_kills_refill_the_wallet_once() {
        let mut g = garden("vila");
        let plant = Input {
            target_move: true,
            ..Default::default()
        };
        g.step(0.15, &plant);
        assert_eq!(g.defenses[0].kind, DefenseKind::Bloom);
        let change = STARTING_FUNDS - DefenseKind::Bloom.cost();
        assert_eq!(g.mission.funds, change);
        g.step(0.15, &plant); // No other reachable pot.
        assert_eq!(g.mission.funds, change);
        approach(&mut g, 1);
        let uid = g.defenses[1].id;
        g.step(0.05, &plant);
        assert_eq!(g.mission.funds, change);
        assert_eq!(g.defenses[1].id, uid);
        for (n, source) in ["gun", "turret", "gun", "turret", "gun", "turret"]
            .into_iter()
            .enumerate()
        {
            let i = g.add_enemy("marujo", Vec3::NEG_Z * 17.);
            g.hit(i, 1., false, source);
            assert_eq!(g.mission.funds, change + n as u32 * PLANT_REWARD);
            g.hit(i, 5000., false, source);
            g.hit(i, 5000., false, source);
            assert_eq!(g.mission.funds, change + (n as u32 + 1) * PLANT_REWARD);
        }
        let score = g.score;
        assert!(score > 0);
        // Standing on the actual pot still prevents a purchase.
        g.player.pos = g.defenses[1].pos + Vec3::Y * 0.38;
        g.garden_input(&plant);
        assert_eq!(g.defenses[1].id, uid);
        assert_eq!(g.mission.funds, DefenseKind::Bloom.cost());
        // Touching the rim is a legal standing position.
        g.player.pos = g.defenses[1].pos + Vec3::X * 0.84;
        assert!(g.world.can_stand(g.player.pos, 0.33));
        g.step(0.2, &plant);
        assert_eq!(g.mission.funds, 0);
        assert_eq!(g.score, score);
        assert_eq!(g.defenses[1].kind, DefenseKind::Bloom);
        let mut other = Game::new(
            Config {
                mode: "infinito".into(),
                ..Default::default()
            },
            849,
        );
        other.on_kill();
        assert_eq!(other.mission.funds, 0);
    }
    #[test]
    fn occupied_soil_blocks_only_the_affected_pot() {
        let mut g = garden("ruinas");
        approach(&mut g, 1);
        let rim = g.defenses[1].pos + Vec3::Y * 0.38;
        let z = g.add_enemy("marujo", rim);
        let seed = g.garden_seed();
        let plant = Input {
            target_move: true,
            ..Default::default()
        };
        g.mission.funds = 130;
        assert_eq!(
            g.pot_obstruction(&g.defenses[1]),
            Some("Um zumbi está sobre o vaso.")
        );
        g.garden_input(&plant);
        assert_eq!(g.mission.funds, 130);
        // An actor entering the map from the outside isn't standing here.
        g.enemies[z].pos = Vec3::new(24., 0., 0.);
        assert!(g.pot_obstruction(&g.defenses[1]).is_none());
        g.garden_input(&plant);
        assert_eq!(g.mission.funds, 130 - seed.cost());
        assert_eq!(g.defenses[1].kind, seed);
    }
    #[test]
    fn planting_from_the_rim_uses_the_same_bounds_as_walking() {
        for map in data()
            .maps
            .iter()
            .filter(|m| data().supports("defesa", &m.id))
        {
            let mut g = garden(&map.id);
            for i in 0..6 {
                let pot = g.defenses[i].clone();
                for dir in [Vec3::Z, Vec3::NEG_Z, Vec3::X, Vec3::NEG_X] {
                    g.player.pos = pot.pos + dir * 1.3;
                    if !g.world.can_stand(g.player.pos, 0.33) {
                        continue;
                    }
                    g.world.move_body(&mut g.player.pos, -dir, 0.33, 0.);
                    assert!(g.world.can_stand(g.player.pos, 0.33));
                    if g.nearby_pot().is_none_or(|d| d.id != pot.id) {
                        continue;
                    }
                    for (index, kind) in SEEDS.iter().copied().enumerate() {
                        g.mission.seed_index = index;
                        g.mission.funds = kind.cost();
                        g.garden_input(&Input {
                            target_move: true,
                            ..Default::default()
                        });
                        assert_eq!(g.defenses[i].kind, kind, "{} vaso {i} {dir:?}", map.id);
                        assert_eq!(g.mission.funds, 0);
                        assert!(g.world.can_stand(g.player.pos, 0.33));
                        g.replace_in_pot(i, pot.clone());
                    }
                }
            }
        }
    }
    #[test]
    fn thorn_search_does_not_replay_the_attack_animation() {
        let mut g = garden("vila");
        fill(&mut g, 0, DefenseKind::Thorn);
        let step = 1. / 60.;
        let idle = |g: &mut Game| {
            for _ in 0..240 {
                let since_hit = g.defenses[0].pulse_age;
                g.update_defenses(step);
                assert!(g.defenses[0].pulse_age >= since_hit);
            }
        };
        idle(&mut g);
        let edge = g.defenses[0].pos.lerp(g.core.pos, 0.65);
        let z = g.add_enemy("marujo", edge);
        let before = g.enemies[z].hp;
        for _ in 0..15 {
            g.update_defenses(step);
        }
        assert!(g.enemies[z].hp < before && g.defenses[0].pulse_age < 0.25);
        let after = g.enemies[z].hp;
        for _ in 0..84 {
            g.update_defenses(step);
        }
        assert_eq!(g.enemies[z].hp, after);
        for _ in 0..20 {
            g.update_defenses(step);
        }
        assert!(g.enemies[z].hp < after);
        g.enemies.clear();
        idle(&mut g);
    }

    #[test]
    fn seeds_have_separate_combat_effects() {
        for kind in [DefenseKind::Bloom, DefenseKind::Dew, DefenseKind::Thorn] {
            let mut g = garden("vila");
            fill(&mut g, 0, kind);
            g.player.hp -= 23.;
            g.core.hp -= 45.;
            let edge = g.defenses[0].pos.lerp(g.core.pos, 0.65);
            let z = g.add_enemy("marujo", edge);
            let before = g.enemies[z].hp;
            for _ in 0..150 {
                g.update_defenses(1. / 60.);
                g.update_sentry(1. / 60.);
            }
            if kind == DefenseKind::Dew {
                assert!(g.player.hp > g.player.hp_max - 23. && g.core.hp > g.core.hp_max - 45.);
                assert_eq!(g.enemies[z].hp, before);
            } else {
                assert!(g.enemies[z].hp < before, "{kind:?}");
                assert_eq!(g.enemies[z].slow > 0., kind == DefenseKind::Thorn);
                assert!(g
                    .events
                    .iter()
                    .any(|e| e.kind == "beam" && e.id == g.defenses[0].id));
                assert_eq!(g.core.hp, g.core.hp_max - 45.);
            }
        }
    }

    fn isolated_pots(specs: &[(DefenseKind, Vec3)]) -> Game {
        let mut g = garden("vila");
        g.defenses.clear();
        g.world.obstacles.clear();
        g.enemies.clear();
        g.pickups.clear();
        g.core.pos = Vec3::Z * 20.;
        g.player.pos = Vec3::X * 1.6;
        for &(kind, pos) in specs {
            let mut d = Defense::new(kind, pos, 0., true, 0);
            d.id = g.id();
            d.potted = true;
            if kind != DefenseKind::Pot {
                d.time = f32::INFINITY;
            }
            g.world.obstacles.push(d.bounds());
            g.defenses.push(d);
        }
        g.refresh_routes();
        g
    }

    fn garden_test_wall(g: &mut Game, x: f32, z: f32) {
        g.world.obstacles.insert(
            0,
            Obstacle {
                x,
                z,
                w: 0.3,
                d: 2.5,
                h: 2.7,
                shape: 0,
                base: 0.,
            },
        );
    }

    #[test]
    fn pepper_hits_only_visible_enemies_in_its_short_radius() {
        let mut g = isolated_pots(&[(DefenseKind::Pepper, Vec3::ZERO)]);
        garden_test_wall(&mut g, 1.6, 0.);
        let a = g.add_enemy("marujo", -2. * Vec3::X);
        let b = g.add_enemy("marujo", -3. * Vec3::Z);
        let blocked = g.add_enemy("marujo", 3. * Vec3::X);
        let far = g.add_enemy("marujo", 6. * Vec3::Z);
        let before = g.enemies.iter().map(|z| z.hp).collect::<Vec<_>>();
        g.update_defenses(0.5);
        assert!(g.enemies[a].hp < before[a] && g.enemies[b].hp < before[b]);
        assert_eq!(g.enemies[blocked].hp, before[blocked]);
        assert_eq!(g.enemies[far].hp, before[far]);
        assert!(g.defenses[0].yaw.sin() < -0.99);
        let after = g.enemies[a].hp;
        g.update_defenses(1.);
        assert_eq!(g.enemies[a].hp, after);
        g.update_defenses(0.5);
        assert!(g.enemies[a].hp < after);
    }

    #[test]
    fn bamboo_prioritizes_the_visible_medic_at_long_range() {
        let mut g = isolated_pots(&[(DefenseKind::Bamboo, Vec3::ZERO)]);
        garden_test_wall(&mut g, 4., 0.);
        let regular = g.add_enemy("marujo", Vec3::Z * 4.);
        let medic = g.add_enemy("medico", -Vec3::X * 10.);
        let blocked = g.add_enemy("medico", Vec3::X * 7.);
        let before = g.enemies.iter().map(|z| z.hp).collect::<Vec<_>>();
        g.update_defenses(0.5);
        assert!(g.enemies[medic].hp <= before[medic] - 50.);
        assert!(g
            .events
            .iter()
            .any(|e| e.kind == "beam" && e.id == g.defenses[0].id));
        assert_eq!(g.enemies[regular].hp, before[regular]);
        assert_eq!(g.enemies[blocked].hp, before[blocked]);
        assert!(g.defenses[0].yaw.sin() < -0.99);
        let after = g.enemies[medic].hp;
        g.update_defenses(2.5);
        assert_eq!(g.enemies[medic].hp, after);
        assert_eq!(g.enemies[regular].hp, before[regular]);
    }

    #[test]
    fn mint_heals_other_visible_pots_without_overhealing_or_reviving() {
        let mut g = isolated_pots(&[
            (DefenseKind::Mint, Vec3::ZERO),
            (DefenseKind::Thorn, -Vec3::X * 10.),
            (DefenseKind::Dew, Vec3::Z * 8.),
            (DefenseKind::Pepper, Vec3::X * 10.),
            (DefenseKind::Bamboo, -Vec3::Z * 8.),
        ]);
        garden_test_wall(&mut g, 5., 0.);
        for (i, missing) in [(0, 20.), (1, 24.), (2, 3.), (3, 30.)] {
            g.defenses[i].hp -= missing;
        }
        g.defenses[4].hp = 0.;
        let before = g.defenses.iter().map(|d| d.hp).collect::<Vec<_>>();
        g.update_defenses(0.5);
        assert_eq!(g.defenses[0].hp, before[0]);
        assert_eq!(g.defenses[1].hp, before[1] + 9.);
        assert_eq!(g.defenses[2].hp, g.defenses[2].max_hp);
        assert_eq!(g.defenses[3].hp, before[3]);
        assert_eq!(g.defenses[4].kind, DefenseKind::Pot);
        assert_eq!(g.defenses[0].pulse_age, 0.);
        g.defenses[1].hp = g.defenses[1].max_hp;
        g.update_defenses(2.);
        assert!(g.defenses[0].pulse_age >= 2.);
    }

    #[test]
    fn repairing_each_living_species_charges_only_for_missing_health() {
        let input = Input {
            target_move: true,
            ..Default::default()
        };
        for kind in SEEDS {
            let mut g = isolated_pots(&[(kind, Vec3::ZERO)]);
            let id = g.defenses[0].id;
            g.defenses[0].hp *= 0.5;
            let cost = g.repair_cost(&g.defenses[0]);
            assert!(cost > 0 && cost < kind.cost());
            assert_eq!(g.repairable_pot().unwrap().id, id);
            g.mission.funds = cost - 1;
            let damaged = g.defenses[0].hp;
            g.garden_input(&input);
            assert_eq!(g.defenses[0].hp, damaged);
            assert_eq!(g.mission.funds, cost - 1);
            g.mission.funds = cost;
            g.garden_input(&input);
            assert_eq!(g.defenses[0].id, id);
            assert_eq!(g.defenses[0].hp, g.defenses[0].max_hp);
            assert_eq!(g.mission.funds, 0);
            assert!(g
                .events
                .iter()
                .any(|e| e.kind == "repaired" && e.id == id && e.n == cost));
            g.mission.funds = 100;
            g.garden_input(&input);
            assert_eq!(g.mission.funds, 100);
        }
    }

    #[test]
    fn repairs_require_a_reachable_plant_and_ready_empty_soil_takes_priority() {
        let mut g = isolated_pots(&[
            (DefenseKind::Pepper, Vec3::ZERO),
            (DefenseKind::Pot, Vec3::X * 2.8),
        ]);
        g.defenses[0].hp -= 40.;
        assert!(g.repairable_pot().is_none());
        g.defenses[1].time = REGROW;
        assert_eq!(g.repairable_pot().unwrap().id, g.defenses[0].id);
        g.mission.funds = 100;
        let input = Input {
            target_move: true,
            ..Default::default()
        };
        let before = g.defenses[0].hp;
        g.player.pos = Vec3::Z * 5.;
        g.garden_input(&input);
        assert_eq!(g.defenses[0].hp, before);
        g.player.pos = Vec3::X * 1.6;
        garden_test_wall(&mut g, 0.8, 0.);
        g.garden_input(&input);
        assert_eq!(g.defenses[0].hp, before);
        assert_eq!(g.mission.funds, 100);
        g.defenses[0].hp = 0.;
        g.world.obstacles.remove(0);
        g.garden_input(&input);
        assert_eq!(g.defenses[0].hp, 0.);
        assert_eq!(g.mission.funds, 100);
    }
}
