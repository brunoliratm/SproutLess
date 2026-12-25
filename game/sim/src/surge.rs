//! An earned, short enhancement to a hero's play style. C is independent
//! from Q, the movement action, support, and the two persistent stances.
use super::*;

const COLOR: &str = "#d9abff";
const SECONDS: f32 = 7.;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Surge {
    pub charge: f32,
    pub remaining: f32,
    pulse_in: f32,
    retry: f32,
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
            "Atire 25% mais rápido com metade da dispersão.",
            0.,
        ),
        "pimenta" => (
            "Brasa viva",
            "Uma roda de brasas queima os rivais a até 4 m a cada segundo.",
            4.,
        ),
        "bambu" => (
            "Olho da mata",
            "Seus tiros marcam o alvo por 2 s. Ele recebe 22% mais dano de todos.",
            0.,
        ),
        "melancia" => (
            "Polpa pegajosa",
            "As explosões dos tiros deixam os rivais lentos. Você dispara 20% mais rápido.",
            0.,
        ),
        "lirio" => (
            "Orvalho gelado",
            "A cada segundo, retarde rivais a até 7 m e livre aliados da lentidão.",
            7.,
        ),
        "orquidea" => (
            "Estalo violeta",
            "A cada segundo, um raio atinge o rival visível mais próximo a até 11 m.",
            11.,
        ),
        "cacau" => (
            "Torra dupla",
            "Ande sem a penalidade da carapaça fechada. Aberta, ela dispara 25% mais rápido.",
            0.,
        ),
        "hortela" => (
            "Seiva nova",
            "Cure 12 de vida por segundo em você, aliados, defesas e no broto a até 7 m.",
            7.,
        ),
        "pitaya" => (
            "Garras de rubi",
            "Os cortes ficam 15% mais rápidos e recuperam 25% do dano causado em vida.",
            0.,
        ),
        "cebola" => (
            "Choro forte",
            "A cada segundo, retire até 18 de escudo e retarde os rivais a até 6 m.",
            6.,
        ),
        "milho" => (
            "Safra farta",
            "Encha a Pipoqueira. As rajadas ficam 25% mais rápidas e não gastam grãos.",
            0.,
        ),
        "maracuja" => (
            "Vento doce",
            "Remova a lentidão e dê 8 de vida por segundo a você e aos aliados a até 9 m.",
            9.,
        ),
        "coco" => (
            "Fibra trançada",
            "Receba 20% menos dano e repare 20 de vida por segundo das defesas a até 8 m.",
            8.,
        ),
        "lavanda" => (
            "Perfume de calma",
            "A cada segundo, cure em 20 o aliado mais ferido a até 12 m, incluindo você.",
            12.,
        ),
        "vitoria" => (
            "Espelho d’água",
            "Renove até 24 de escudo em você e nos aliados a até 6 m a cada 2 s.",
            6.,
        ),
        "bananeira" => (
            "Casca solta",
            "Corra 15% mais rápido e deixe lentos os alvos atingidos pelo cacho.",
            0.,
        ),
        "dioneia" => (
            "Fome selvagem",
            "Avance 18% mais rápido na superfície. Cada mordida que fere recupera 30 de vida.",
            0.,
        ),
        "marujo" => (
            "Maré brava",
            "Avance 15% mais rápido. A âncora retarda a vítima depois de puxá-la.",
            0.,
        ),
        "cuspidor" => (
            "Bile espessa",
            "Receba 15% menos dano e recupere 15% do dano dos tiros em vida.",
            0.,
        ),
        "mergulhador" => (
            "Caça abissal",
            "Seu arpão marca por 1,5 s o alvo atingido e dispara 15% mais rápido.",
            0.,
        ),
        "geada" => (
            "Gelo seco",
            "Pulsos de frio ferem e retardam os rivais a até 5 m a cada segundo.",
            5.,
        ),
        "roqueiro" => (
            "Bis",
            "A cada segundo, remova a lentidão e renove 10 de escudo nos aliados a até 8 m.",
            8.,
        ),
        "bomba" => (
            "Pavio curto",
            "Dispare barris 20% mais rápido e recarregue na metade do tempo.",
            0.,
        ),
        "apicultor" => (
            "Colmeia real",
            "A cada segundo, some 9 de escudo a você e aos aliados a até 7 m, até 36.",
            7.,
        ),
        "maquinista" => (
            "Vapor a pino",
            "Concentre a rajada da caldeira ou dispare os rebites do rifle 25% mais rápido.",
            0.,
        ),
        "ferreiro" => (
            "Ferro em brasa",
            "Receba 20% menos dano e queime rivais a até 3,5 m com o calor da forja.",
            3.5,
        ),
        "medico" => (
            "Emergência",
            "A cada segundo, cure em 16 o aliado mais ferido a até 9 m, incluindo você.",
            9.,
        ),
        "cartografo" => (
            "Rota segura",
            "A cada segundo, some 8 de escudo a você e aliados a até 8 m, até 40.",
            8.,
        ),
        "ninja" => (
            "Sombra veloz",
            "Reduz em 25% o intervalo entre os golpes da lâmina.",
            0.,
        ),
        "arqueiro" => (
            "Arco lunar",
            "Tensione a corda em menos tempo. As flechas retardam brevemente o alvo.",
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
        self.charge = (self.charge + points).min(100.);
        self.charge >= 100.
    }
    pub fn active(self) -> bool {
        self.remaining > 0.
    }
    pub(crate) fn finish(&mut self) {
        self.remaining = 0.;
        self.pulse_in = 0.;
        self.retry = 0.;
    }
    pub(crate) fn interval(self, id: &str, alternate: bool) -> f32 {
        if !self.active() {
            return 1.;
        }
        match id {
            "abacaxi" | "milho" => 0.8,
            "cacau" if !alternate => 0.8,
            "maquinista" if alternate => 0.8,
            "melancia" | "bomba" => 1. / 1.2,
            "pitaya" | "mergulhador" => 1. / 1.15,
            "ninja" => 0.75,
            _ => 1.,
        }
    }
    pub(crate) fn bow_draw(self) -> f32 {
        if self.active() {
            0.31
        } else {
            0.49
        }
    }
    pub(crate) fn speed(self, id: &str, shell: bool) -> f32 {
        if !self.active() {
            return 1.;
        }
        match id {
            "dioneia" => 1.18,
            "bananeira" | "marujo" => 1.15,
            "cacau" if shell => 1. / forms::SHELL_SPEED,
            _ => 1.,
        }
    }
    pub(crate) fn received(self, id: &str) -> f32 {
        if !self.active() {
            return 1.;
        }
        match id {
            "coco" | "ferreiro" => 0.8,
            "cuspidor" => 0.85,
            _ => 1.,
        }
    }
    pub(crate) fn spread(self, id: &str, alternate: bool) -> f32 {
        if !self.active() {
            return 1.;
        }
        match id {
            "abacaxi" => 0.5,
            "maquinista" if !alternate => 0.56,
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

    pub(crate) fn credit_block(&mut self, actor: Target, lost: f32, fraction: f32) {
        // Base this on actual HP loss, excluding shields, immunity and overkill.
        let blocked = lost * (1. - fraction) / fraction;
        self.earn_surge(actor, blocked * if self.teams { 0.068 } else { 0.022 });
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
            "pitaya" => self.heal_target(actor, loss * 0.25),
            "cuspidor" => self.heal_target(actor, loss * 0.15),
            _ if killed => {}
            "bambu" => self.surge_mark(victim, 2.),
            "mergulhador" => self.surge_mark(victim, 1.5),
            "marujo" => self.status_target(victim, 0.68, 0.),
            "bananeira" => self.status_target(victim, 0.52, 0.),
            "melancia" | "arqueiro" => self.status_target(victim, 0.40, 0.),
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
    fn start_surge(&mut self, actor: Target) {
        let player = actor == Target::Player;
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
            remaining: spec.seconds,
            pulse_in: if id == "vitoria" { 2. } else { 1. },
            retry: 0.,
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
        state.remaining -= dt;
        if state.remaining <= 0.0001 {
            state.finish();
            if training {
                state.charge = 100.;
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
            "dioneia" | "marujo" | "pitaya" => distance < 6.5,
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
        self.ring(pos, radius, COLOR);
        if matches!(id, "hortela" | "coco") {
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
                d.hp = (d.hp + if id == "coco" { 20. } else { 12. }).min(d.max_hp);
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
                self.core.hp = (self.core.hp + 12.).min(self.core.hp_max);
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
                friends.truncate(1);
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
                    "hortela" => (12., 0.),
                    "maracuja" => (8., 0.),
                    "lavanda" => (20., 0.),
                    "medico" => (16., 0.),
                    "cartografo" => (0., (shield + 8.).min(40.)),
                    "vitoria" => (0., 24.),
                    "apicultor" => (0., (shield + 9.).min(36.)),
                    "roqueiro" => (0., 10.),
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
        ) {
            return;
        }
        let mut enemies = self.opponents_in_area(caster, radius);
        enemies.retain(|&t| !self.protected(t));
        if id == "orquidea" {
            let distance = |t| dist(pos, self.target_pos(t));
            enemies.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
            enemies.truncate(1);
        }
        for target in enemies {
            if self.over.is_some() {
                break;
            }
            let damage = match id {
                "pimenta" => 12.,
                "ferreiro" => 8.,
                "geada" => {
                    self.status_target(target, 0.47, 0.);
                    6.
                }
                "cebola" => {
                    let shield = if target == Target::Player {
                        &mut self.player.shield
                    } else {
                        &mut self.bot_mut(target).shield
                    };
                    *shield = (*shield - 18.).max(0.);
                    self.status_target(target, 0.43, 0.);
                    0.
                }
                "lirio" => {
                    self.status_target(target, 0.62, 0.);
                    0.
                }
                "orquidea" => {
                    self.beam(origin, self.target_body(target), "spark", COLOR, false);
                    17.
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
