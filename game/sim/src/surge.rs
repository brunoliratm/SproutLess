//! An earned, short enhancement to a hero's play style. C is independent
//! from Q, the movement action and the two persistent stances.
use super::*;

mod attacks;

const COLOR: &str = "#d9abff";
const SECONDS: f32 = 7.;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Surge {
    pub charge: f32,
    #[serde(default)]
    pub(crate) gain_bonus: f32,
    pub remaining: f32,
    pulse_in: f32,
    retry: f32,
    // Only the authoritative simulation commits volleys and reflections.
    #[serde(skip)]
    thorns_in: u8,
    #[serde(skip)]
    return_in: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct SurgeSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub seconds: f32,
    pub radius: f32,
}

pub fn surge(id: &str) -> SurgeSpec {
    let (name, description, radius) = match id {
        "abacaxi" => (
            "Coroa cerrada",
            "Lance dois espinhos a cada três tiros. Dispare 35% mais rápido com 60% menos dispersão.",
            0.,
        ),
        "pimenta" => (
            "Brasa viva",
            "A cada segundo, queime rivais a até 4,5 m e cause 17 de dano.",
            4.5,
        ),
        "bambu" => (
            "Olho da mata",
            "Com metade da dispersão, marque alvos por 3 s. Eles recebem 22% mais dano.",
            0.,
        ),
        "melancia" => (
            "Polpa pegajosa",
            "Dispare 25% mais rápido. As explosões retardam rivais por 0,65 s.",
            0.,
        ),
        "lirio" => (
            "Orvalho gelado",
            "A cada segundo, livre aliados da lentidão e cause 5 de dano e lentidão a rivais em 7 m.",
            7.,
        ),
        "orquidea" => (
            "Estalo violeta",
            "A cada segundo, raios causam 19 de dano aos dois rivais visíveis mais próximos em 11 m.",
            11.,
        ),
        "cacau" => (
            "Torra dupla",
            "Feche a casca para devolver impactos frontais sem perder velocidade. Aberta, atire 35% mais rápido.",
            0.,
        ),
        "hortela" => (
            "Seiva nova",
            "Cure 16 de vida por segundo em você, aliados, defesas e no broto a até 7 m.",
            7.,
        ),
        "pitaya" => (
            "Garras de rubi",
            "Corte 20% mais rápido e recupere 30% do dano causado em vida.",
            0.,
        ),
        "cebola" => (
            "Choro forte",
            "A cada segundo, retire até 30 de escudo, cause 6 de dano e retarde rivais em 6 m.",
            6.,
        ),
        "milho" => (
            "Safra farta",
            "Após 0,75 s, a pipoca explode em 5 m. Dispare 25% mais rápido sem gastar grãos.",
            0.,
        ),
        "maracuja" => (
            "Vento doce",
            "A cada segundo, remova a lentidão e cure 12 de vida em você e nos aliados a até 9 m.",
            9.,
        ),
        "coco" => (
            "Fibra trançada",
            "Receba 30% menos dano e repare 30 de vida por segundo das defesas a até 8 m.",
            8.,
        ),
        "lavanda" => (
            "Perfume de calma",
            "A cada segundo, cure em 28 o aliado mais ferido a até 12 m, incluindo você.",
            12.,
        ),
        "vitoria" => (
            "Espelho d’água",
            "A cada 2 s, renove até 34 de escudo em você e nos aliados a até 7 m.",
            7.,
        ),
        "bananeira" => (
            "Casca solta",
            "Corra 20% mais rápido. O cacho deixa os alvos lentos por 0,72 s.",
            0.,
        ),
        "dioneia" => (
            "Fome selvagem",
            "Na superfície, avance 25% mais rápido. Morda 15% mais rápido e cure 30 de vida ao ferir.",
            0.,
        ),
        "marujo" => (
            "Maré brava",
            "Avance 25% mais rápido. A âncora golpeia 10% mais rápido e retarda a vítima por 0,85 s.",
            0.,
        ),
        "cuspidor" => (
            "Bile espessa",
            "Receba 20% menos dano e recupere 20% do dano dos tiros em vida.",
            0.,
        ),
        "mergulhador" => (
            "Caça abissal",
            "Dispare o arpão 20% mais rápido. Alvos atingidos recebem 22% mais dano por 2 s.",
            0.,
        ),
        "geada" => (
            "Gelo seco",
            "A cada segundo, cause 10 de dano e retarde rivais a até 5 m por 0,65 s.",
            5.,
        ),
        "roqueiro" => (
            "Bis",
            "A cada segundo, remova a lentidão e renove 16 de escudo em você e nos aliados a até 8 m.",
            8.,
        ),
        "bomba" => (
            "Pavio curto",
            "Seus tiros espalham estilhaços ao explodir. Atire 30% mais rápido e recarregue na metade do tempo.",
            0.,
        ),
        "apicultor" => (
            "Colmeia real",
            "Você e os aliados a até 7 m ganham 12 de escudo por segundo, até 48.",
            7.,
        ),
        "maquinista" => (
            "Vapor a pino",
            "Solte vapor que fere e retarda rivais em 4 m. A caldeira dispersa 50% menos e os rebites saem 35% mais rápido.",
            4.,
        ),
        "ferreiro" => (
            "Ferro em brasa",
            "Receba 25% menos dano. A forja causa 11 de dano por segundo aos rivais a até 3,5 m.",
            3.5,
        ),
        "medico" => (
            "Emergência",
            "A cada segundo, cure 18 de vida nos dois aliados mais feridos a até 9 m, incluindo você.",
            9.,
        ),
        "cartografo" => (
            "Rota segura",
            "Você e os aliados a até 8 m ganham 11 de escudo por segundo, até 55.",
            8.,
        ),
        "ninja" => (
            "Sombra veloz",
            "Cada golpe lança um corte de sombra de 4,6 m. Corra 10% mais rápido e reduza em 30% o intervalo entre golpes.",
            0.,
        ),
        "arqueiro" => (
            "Arco lunar",
            "Tensione o arco em 0,26 s. As flechas retardam o alvo por 0,55 s.",
            0.,
        ),
        _ => ("", "", 0.),
    };
    SurgeSpec {
        name,
        description,
        seconds: SECONDS,
        radius,
    }
}

impl Surge {
    pub(crate) fn earn(&mut self, points: f32) -> bool {
        if self.remaining > 0. || self.charge >= 100. || points <= 0. {
            return false;
        }
        self.charge = (self.charge + points * (1. + self.gain_bonus)).min(100.);
        self.charge >= 100.
    }
    pub fn active(self) -> bool {
        self.remaining > 0.
    }
    pub(crate) fn finish(&mut self) {
        self.remaining = 0.;
        self.pulse_in = 0.;
        self.retry = 0.;
        self.thorns_in = 0;
        self.return_in = 0.;
    }
    pub(crate) fn interval(self, id: &str, alternate: bool) -> f32 {
        if !self.active() {
            return 1.;
        }
        match id {
            "milho" => 0.8,
            "abacaxi" => 1. / 1.35,
            "cacau" if !alternate => 1. / 1.35,
            "maquinista" if alternate => 1. / 1.35,
            "melancia" => 1. / 1.25,
            "bomba" => 1. / 1.3,
            "pitaya" | "mergulhador" => 1. / 1.2,
            "dioneia" => 1. / 1.15,
            "marujo" => 1. / 1.1,
            "ninja" => 0.7,
            _ => 1.,
        }
    }
    pub(crate) fn bow_draw(self) -> f32 {
        if self.active() {
            0.26
        } else {
            0.49
        }
    }
    pub(crate) fn speed(self, id: &str, shell: bool) -> f32 {
        if !self.active() {
            return 1.;
        }
        match id {
            "dioneia" | "marujo" => 1.25,
            "bananeira" => 1.20,
            "ninja" => 1.1,
            "cacau" if shell => 1. / forms::SHELL_SPEED,
            _ => 1.,
        }
    }
    pub(crate) fn received(self, id: &str) -> f32 {
        if !self.active() {
            return 1.;
        }
        match id {
            "coco" => 0.7,
            "ferreiro" => 0.75,
            "cuspidor" => 0.8,
            _ => 1.,
        }
    }
    pub(crate) fn spread(self, id: &str, alternate: bool) -> f32 {
        if !self.active() {
            return 1.;
        }
        match id {
            "abacaxi" => 0.4,
            "bambu" => 0.5,
            "maquinista" if !alternate => 0.5,
            _ => 1.,
        }
    }
}

impl Game {
    pub(crate) fn credit_objective_surge(
        &mut self,
        ally: bool,
        bots: [bool; 4],
        player: bool,
        points: f32,
    ) {
        let player = ally && player;
        let count = bots.iter().filter(|&&present| present).count() + usize::from(player);
        if count == 0 || points <= 0. {
            return;
        }
        // Divide the objective's reward among all contributors. A ready or
        // active Surto cannot redirect its share to the other participants.
        let share = points / count as f32;
        if player {
            self.score_objective(Target::Player, share);
            self.earn_surge(Target::Player, share);
        }
        for (i, present) in bots.into_iter().enumerate() {
            if present {
                let actor = if ally {
                    Target::Ally(i)
                } else {
                    Target::Enemy(i)
                };
                self.score_objective(actor, share);
                self.earn_surge(actor, share);
            }
        }
    }

    pub(crate) fn earn_surge(&mut self, actor: Target, points: f32) {
        if self.mode == "treino" || self.over.is_some() || !self.target_alive(actor) {
            return;
        }
        if actor == Target::Player {
            if self.player.surge.earn(points) {
                self.sound("ready", 0.8);
                self.tip(&format!("Surto pronto · {}", surge(&self.hero.id).name));
            }
        } else if self.teams || self.is_partner(actor) {
            if self.bot_mut(actor).surge.earn(points) && self.is_partner(actor) {
                let name = surge(&self.bot(actor).kind).name;
                self.partner_feedback(
                    actor,
                    Event {
                        kind: "sound".into(),
                        name: "ready".into(),
                        volume: 0.8,
                        ..Default::default()
                    },
                );
                self.partner_feedback(
                    actor,
                    Event {
                        kind: "tip".into(),
                        text: format!("Surto pronto · {name}"),
                        ..Default::default()
                    },
                );
            }
        }
    }

    pub(crate) fn surge_hit(&mut self, actor: Target, victim: Target, loss: f32, weapon: bool) {
        let (id, active) = if actor == Target::Player {
            (self.hero.id.as_str(), self.player.surge.active())
        } else {
            let bot = self.bot(actor);
            let Some(hero) = bot.hero else { return };
            (hero.id.as_str(), bot.surge.active())
        };
        if loss <= 0. || !self.target_alive(actor) {
            return;
        }
        // Only the effective boost earns an assist, and only for weapon hits.
        if self.teams && weapon {
            let (time, owner) = if actor == Target::Player {
                (self.player.team_boost, self.player.boost_owner)
            } else {
                let a = self.bot(actor);
                (a.speed_up, a.boost_owner)
            };
            if let Some(caster) = owner
                .filter(|_| time > 0.)
                .and_then(|id| self.source_actor(id, self.target_friendly(actor)))
            {
                // A faster firing rate earns a modest share of a teammate's hit.
                self.score_support(caster, actor, loss * 0.22);
                self.earn_surge(caster, loss * 0.04);
            }
        }
        let killed = !self.target_alive(victim);
        if !active {
            // A boss is a large health pool, not a shortcut to a second cast.
            let points = if self.teams {
                // The larger team health pools should not grant an extra
                // Surge simply for eliminating the same opponent.
                loss * 0.063 + if killed { 2.5 } else { 0. }
            } else if matches!(victim, Target::Enemy(i) if self.enemies[i].d.boss) {
                loss * 0.013
            } else {
                loss * 0.023 + if killed { 0.85 } else { 0. }
            };
            self.earn_surge(actor, points);
            return;
        }
        if !weapon {
            return;
        }
        match id {
            "pitaya" => self.heal_target(actor, loss * 0.30),
            "cuspidor" => self.heal_target(actor, loss * 0.20),
            _ if killed => {}
            "bambu" => self.surge_mark(victim, 3.),
            "mergulhador" => self.surge_mark(victim, 2.),
            "marujo" => self.status_target(victim, 0.85, 0.),
            "bananeira" => self.status_target(victim, 0.72, 0.),
            "melancia" => self.status_target(victim, 0.65, 0.),
            "arqueiro" => self.status_target(victim, 0.55, 0.),
            _ => {}
        }
    }

    pub(crate) fn surge_mark(&mut self, victim: Target, seconds: f32) {
        let timer = if victim == Target::Player {
            &mut self.player.marked
        } else {
            &mut self.bot_mut(victim).marked
        };
        *timer = timer.max(seconds);
    }
    /// A corn burst needs a stable point on the ground. Check before
    /// consuming the meter, even for a guest or AI-controlled player.
    pub fn can_root_surge(&self) -> bool {
        self.hero.id != "milho" || (self.player.grounded && self.player.dash <= 0.)
    }

    fn start_surge(&mut self, actor: Target) {
        let player = actor == Target::Player;
        if player && !self.can_root_surge() {
            if self.player.surge.charge >= 100. {
                self.tip("Volte ao chão para criar raízes.");
            }
            return;
        }
        let (id, hidden, state) = if player {
            (self.hero.id.as_str(), self.hidden(), &mut self.player.surge)
        } else {
            let z = self.bot_mut(actor);
            let Some(hero) = z.hero else { return };
            (hero.id.as_str(), z.hidden(), &mut z.surge)
        };
        if state.active() || state.charge < 100. {
            return;
        }
        let spec = surge(id);
        *state = Surge {
            charge: 0.,
            gain_bonus: state.gain_bonus,
            remaining: spec.seconds,
            pulse_in: if id == "vitoria" { 2. } else { 1. },
            ..Surge::default()
        };
        let pos = self.target_pos(actor);
        let center = self.target_body(actor);
        if player {
            if id == "milho" {
                self.player.reload = 0.;
                self.player.ammo = self.player.clip;
            }
            self.player.spawn_protection = 0.;
            self.sound("surge", 0.91);
            self.tip(spec.name);
        } else {
            self.bot_mut(actor).special = 1.;
            self.npc_sound(actor, "surge", 0.57, Some(center));
        }
        if id == "milho" {
            self.start_pop(actor);
        }
        if !hidden {
            self.ring(pos, 1.55, COLOR);
            self.burst(center, 15, COLOR);
        }
        if spec.radius > 0. {
            self.surge_pulse(actor, id, spec.radius);
        }
    }

    pub(crate) fn tick_surge(&mut self, actor: Target, dt: f32) {
        let training = actor == Target::Player && self.mode == "treino";
        let (state, id) = if actor == Target::Player {
            (&mut self.player.surge, self.hero.id.as_str())
        } else {
            let z = self.bot_mut(actor);
            let Some(hero) = z.hero else { return };
            (&mut z.surge, hero.id.as_str())
        };
        state.retry = (state.retry - dt).max(0.);
        if !state.active() {
            return;
        }
        state.return_in = (state.return_in - dt).max(0.);
        state.remaining -= dt;
        if state.remaining <= 0.0001 {
            state.finish();
            if training {
                state.charge = 100.;
            }
            if actor == Target::Player {
                self.sound("surge_end", 0.52);
            }
            return;
        }
        state.pulse_in -= dt;
        if state.pulse_in <= 0.0001 {
            state.pulse_in += if id == "vitoria" { 2. } else { 1. };
            let radius = surge(id).radius;
            if radius > 0. {
                self.surge_pulse(actor, id, radius);
            }
        }
    }

    pub(crate) fn player_surge(&mut self) {
        if !self.buried() && self.player.hp > 0. && self.player.down <= 0. {
            self.start_surge(Target::Player);
        }
    }

    pub(crate) fn maybe_bot_surge(&mut self, actor: Target) {
        let z = self.bot(actor);
        if z.surge.charge < 100.
            || z.surge.active()
            || z.surge.retry > 0.
            || z.hp <= 0.
            || z.hero.is_none()
            || z.frozen > 0.
            || z.wind > 0.
            || z.spawn_protection > 0.
            || z.special > 0.
            || z.hidden()
            || self.over.is_some()
        {
            return;
        }
        if !z.ability.is_finite() {
            return;
        }
        let radius = surge(&z.kind).radius;
        let distance = z
            .awareness
            .observed(self.time)
            .filter(|_| {
                z.awareness
                    .contact
                    .is_some_and(|t| self.sees(z, t, z.d.range.max(radius).max(12.) + 2.))
            })
            .map_or(f32::INFINITY, |p| dist(z.pos, p));
        let danger = self.time - z.damage_at < 1.5;
        let hurt = z.hp < z.hp_max * 0.65;
        let use_it = match z.kind.as_str() {
            "hortela" | "lavanda" | "maracuja" | "medico" => {
                self.friends_in_area(actor, radius).into_iter().any(|t| {
                    let (hp, max) = self.target_health(t);
                    max - hp >= 38.
                })
            }
            "apicultor" | "vitoria" | "roqueiro" | "cartografo" => {
                (danger || distance < 13.)
                    && (hurt || self.friends_in_area(actor, radius).len() >= 2)
            }
            "coco" | "ferreiro" | "cuspidor" => {
                danger && hurt || distance < z.d.range * 0.84
            }
            "dioneia" | "marujo" | "pitaya" | "ninja" => distance < 6.5,
            // Keep the ranged activation window. Steam also deters a flank.
            "maquinista" => distance <= radius || distance <= z.d.range && (danger || distance <= z.d.range * 0.82),
            "milho" => z.grounded() && distance < MILHO_RADIUS && z.tow_target.is_none(),
            _ if radius > 0. => distance <= radius,
            _ => distance <= z.d.range && (danger || distance <= z.d.range * 0.82),
        };
        self.bot_mut(actor).surge.retry = 0.24;
        if use_it {
            self.start_surge(actor);
        }
    }

    fn surge_pulse(&mut self, caster: Target, id: &str, radius: f32) {
        let origin = self.target_body(caster);
        let pos = self.target_pos(caster);
        let friendly = self.target_friendly(caster);
        // The timer still runs in spawn. An invulnerable caster cannot affect
        // the fight through the doors while waiting to leave.
        if self.sheltered(pos, friendly) {
            return;
        }
        if id == "maquinista" {
            self.emit("ring", Event {
                pos, r: radius, style: "boiler_vent".into(), color: "#b6efff".into(),
                ..Default::default()
            });
        } else {
            self.ring(pos, radius, COLOR);
        }
        let repair = match id {
            "hortela" => 16.,
            "coco" => 30.,
            _ => 0.,
        };
        if repair > 0. {
            for i in 0..self.defenses.len() {
                let d = &self.defenses[i];
                if d.friendly != friendly
                    || d.kind == DefenseKind::Pot
                    || d.hp <= 0.
                    || d.hp >= d.max_hp
                    || d.time <= 0.
                    || dist(d.pos, pos) > radius
                    || !self.defense_clear(origin, d.id)
                {
                    continue;
                }
                let d = &mut self.defenses[i];
                d.hp = (d.hp + repair).min(d.max_hp);
                let point = d.center();
                self.burst(point, 4, "#8cffae");
            }
            if id == "hortela"
                && friendly
                && self.mode == "defesa"
                && self.core.hp > 0.
                && dist(self.core.pos, pos) <= radius
                && visible_segment(
                    &self.world.obstacles,
                    origin,
                    self.target_body(Target::Core),
                    0.015,
                )
            {
                self.core.hp = (self.core.hp + repair).min(self.core.hp_max);
            }
        }
        if matches!(
            id,
            "hortela" | "lavanda" | "medico" | "cartografo" | "maracuja" | "lirio" | "roqueiro" | "apicultor" | "vitoria"
        ) {
            let mut friends = self.friends_in_area(caster, radius);
            if matches!(id, "lavanda" | "medico") {
                let missing = |t| {
                    let (hp, max) = self.target_health(t);
                    max - hp
                };
                friends.sort_by(|&a, &b| missing(b).total_cmp(&missing(a)));
                friends.truncate(if id == "medico" { 2 } else { 1 });
            }
            for friend in friends {
                if matches!(id, "maracuja" | "lirio" | "roqueiro") {
                    self.clear_slow(friend);
                }
                let hp = self.target_health(friend).0;
                let shield = if friend == Target::Player {
                    self.player.shield
                } else {
                    self.bot(friend).shield
                };
                let (heal, target_shield) = match id {
                    "hortela" => (repair, 0.),
                    "maracuja" => (12., 0.),
                    "lavanda" => (28., 0.),
                    "medico" => (18., 0.),
                    "cartografo" => (0., (shield + 11.).min(55.)),
                    "vitoria" => (0., 34.),
                    "apicultor" => (0., (shield + 12.).min(48.)),
                    "roqueiro" => (0., 16.),
                    _ => (0., 0.),
                };
                if heal > 0. {
                    self.heal_target(friend, heal);
                }
                // Refresh our own shield between pulses, never extend a stronger one.
                if target_shield > 0. && target_shield >= shield {
                    self.shield_target(caster, friend, target_shield, 2.25);
                }
                let restored = self.target_health(friend).0 - hp;
                self.score_support(caster, friend, restored);
                let gain = restored + (target_shield - shield).max(0.);
                if gain > 0. && friend != caster {
                    self.credit_human_assistance(caster, gain);
                    if self.exposed_target(friend) {
                        self.beam(origin, self.target_body(friend), "spark", "#97ffd6", false);
                    }
                }
            }
        }
        if !matches!(
            id,
            "pimenta"
                | "geada"
                | "ferreiro"
                | "cebola"
                | "lirio"
                | "orquidea"
                | "maquinista"
        ) {
            return;
        }
        let mut enemies = self.opponents_in_area(caster, radius);
        enemies.retain(|&t| !self.protected(t));
        if id == "orquidea" {
            let distance = |t| dist(pos, self.target_pos(t));
            enemies.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
            enemies.truncate(2);
        }
        for target in enemies {
            if self.over.is_some() {
                break;
            }
            let damage = match id {
                "maquinista" => {
                    if self.shield_crossing(origin, self.target_body(target), friendly).is_some() {
                        continue;
                    }
                    self.status_target(target, 0.48, 0.);
                    8.
                }
                "pimenta" => 17.,
                "ferreiro" => 11.,
                "geada" => {
                    self.status_target(target, 0.65, 0.);
                    10.
                }
                "cebola" => {
                    let shield = if target == Target::Player {
                        &mut self.player.shield
                    } else {
                        &mut self.bot_mut(target).shield
                    };
                    *shield = (*shield - 30.).max(0.);
                    self.status_target(target, 0.58, 0.);
                    6.
                }
                "lirio" => {
                    self.status_target(target, 0.75, 0.);
                    5.
                }
                "orquidea" => {
                    self.beam(origin, self.target_body(target), "spark", COLOR, false);
                    19.
                }
                _ => 0.,
            };
            self.burst(self.target_body(target), 4, COLOR);
            if damage > 0. {
                if caster == Target::Player {
                    if let Target::Enemy(i) = target {
                        self.hit(i, damage, false, "surge");
                    }
                } else {
                    self.scored_bot_damage(Some(caster), target, damage, origin, friendly);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
