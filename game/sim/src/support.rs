//! F is individual to the selected fighter. Only physical reinforcements
//! occupy terrain. Bursts and temporary buffs cannot block another actor.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    Bloom,
    Scrap,
    Dew,
    Coil,
    Gale,
    Roots,
    Pollen,
    Rally,
    Repulse,
}

pub fn support(id: &str) -> Support {
    match id {
        "abacaxi" | "pimenta" | "milho" | "coco" => Support::Bloom,
        "maquinista" | "ferreiro" => Support::Scrap,
        "lirio" | "hortela" | "melancia" | "cacau" => Support::Dew,
        "apicultor" | "geada" => Support::Coil,
        "pitaya" | "bambu" | "ninja" => Support::Gale,
        "vitoria" | "lavanda" | "maracuja" | "dioneia" | "medico" => Support::Roots,
        "cebola" | "bananeira" | "orquidea" => Support::Pollen,
        "bomba" | "marujo" | "roqueiro" | "cartografo" => Support::Rally,
        "arqueiro" | "cuspidor" | "mergulhador" => Support::Repulse,
        _ => Support::Roots,
    }
}
impl Hero {
    pub fn support_name(&self) -> &'static str {
        if self.id == "medico" {
            "Primeiros socorros"
        } else {
            support(&self.id).name()
        }
    }
}

impl Support {
    pub fn name(self) -> &'static str {
        match self {
            Self::Bloom => "Broto sentinela",
            Self::Scrap => "Torre de sucata",
            Self::Dew => "Flor de orvalho",
            Self::Coil => "Bobina de choque",
            Self::Gale => "Vendaval",
            Self::Roots => "Raízes guardiãs",
            Self::Pollen => "Pólen dourado",
            Self::Rally => "Grito de guerra",
            Self::Repulse => "Pulso de fuga",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Bloom => "sprout",
            Self::Scrap => "skull",
            Self::Dew => "drop",
            Self::Coil => "bolt",
            Self::Gale => "wind",
            Self::Roots => "shield",
            Self::Pollen => "sun",
            Self::Rally => "duel",
            Self::Repulse => "burst",
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Self::Bloom=>"Uma muda da sua planta cria raízes e atira nos rivais à vista. Tem 140 de vida.",
            Self::Scrap=>"Uma torre de 155 de vida alterna dois canhões contra rivais à vista.",
            Self::Dew=>"Uma flor de 120 de vida cura aliados próximos e o broto a cada pulso.",
            Self::Coil=>"Uma bobina de 130 de vida atinge até três inimigos por pulso e reduz sua velocidade.",
            Self::Gale=>"Dissipa projéteis, empurra os rivais e acelera sua equipe na área.",
            Self::Roots=>"Cura, remove lentidão e concede um escudo a você e aliados próximos.",
            Self::Pollen=>"Marca rivais à vista. A equipe causa 22% a mais de dano a eles.",
            Self::Rally=>"Recarrega sua arma, dá escudo aos aliados e acelera os ataques da equipe.",
            Self::Repulse=>"Afasta e desacelera os rivais. Concede uma breve proteção para recuar."
        }
    }
    pub fn radius(self) -> f32 {
        match self {
            Self::Bloom | Self::Scrap => SENTRY_RANGE,
            Self::Dew => 6.5,
            Self::Coil => 6.,
            Self::Pollen => 13.,
            Self::Gale => 8.,
            Self::Roots => 8.5,
            Self::Rally => 10.,
            Self::Repulse => 7.,
        }
    }
    pub fn duration(self) -> f32 {
        match self {
            Self::Bloom | Self::Scrap => 13.,
            Self::Dew | Self::Coil => 10.,
            Self::Pollen => 6.,
            Self::Gale => 5.,
            Self::Roots => 8.,
            Self::Rally => 6.,
            Self::Repulse => 2.,
        }
    }
    pub fn device(self) -> Option<DefenseKind> {
        match self {
            Self::Bloom => Some(DefenseKind::Bloom),
            Self::Scrap => Some(DefenseKind::Scrap),
            Self::Dew => Some(DefenseKind::Dew),
            Self::Coil => Some(DefenseKind::Coil),
            _ => None,
        }
    }
    pub fn color(self) -> &'static str {
        match self {
            Self::Bloom => "#b9ff46",
            Self::Scrap => "#ffc050",
            Self::Dew => "#65fddd",
            Self::Coil => "#bf8aff",
            Self::Gale => "#7bffeb",
            Self::Pollen => "#ffdb4e",
            Self::Roots => "#82ff91",
            Self::Rally => "#ff934e",
            Self::Repulse => "#6aebff",
        }
    }
}

impl Game {
    /// Reposition only when it extends useful support. Weapon healers already
    /// have long reach; standing in the same space as an ally wastes that
    /// reach and exposes both to the same attack.
    pub(crate) fn bot_support_goal(
        &self,
        actor: Target,
        ally: Target,
        threat: Option<Vec3>,
    ) -> Option<Vec3> {
        let z = self.bot(actor);
        let threat = threat.or_else(|| z.awareness.memory(self.time));
        if z.hp <= 0.
            || z.hidden()
            || z.evading(self.time)
            || z.moving_to_cover()
            || z.frozen > 0.
            || threat.is_some_and(|p| dist(z.pos, p) < 4.5 || z.hp < z.hp_max * 0.46)
        {
            return None;
        }
        let ability_ready = z.ability <= 1. || z.charge >= 100. || z.surge.charge >= 100.;
        let (heal, shield, reach, working_distance) = match z.kind.as_str() {
            "hortela" => (true, 0., 15., 8.),
            // Close enough for the field, leaving room for the movement
            // solver to stop a metre short. The beam still works on the way.
            "medico" if z.ability <= 1. => (true, 0., 7., 5.5),
            "medico" => (true, 0., 15., 8.),
            "apicultor" => (false, 48., 15., 8.),
            "lavanda" if ability_ready => (true, 0., 7.8, 5.8),
            "lavanda" => (true, 0., 12.5, 7.),
            "vitoria" if ability_ready => (false, 65., 7.8, 5.8),
            "roqueiro" => {
                let (heal, shield) = self.vanguard_rhythm_aid(actor)?;
                (heal, shield, vanguard::RALLY_RADIUS, 6.5)
            }
            _ if z.charge >= 100. => match support(&z.kind) {
                Support::Dew => (true, 0., Support::Dew.radius(), 5.),
                // Area protection is instantaneous. Only leave an existing
                // lane for a teammate taking hits, not for a missing buff.
                Support::Roots if self.recently_hurt(ally, 1.8) => {
                    (true, 44., Support::Roots.radius(), 6.)
                }
                Support::Rally if self.recently_hurt(ally, 1.8) => {
                    (false, 31., Support::Rally.radius(), 7.)
                }
                _ => return None,
            },
            _ => return None,
        };
        // Keep the ally chosen by the tactical decision. Ranking again
        // with a distance penalty can leave a critical partner out of reach
        // when a slightly healthier one is already standing beside us.
        if !self.visible_support_target(actor, ally, reach + 4.)
            || self.aid_priority(ally, heal, shield) <= 0.27
        {
            return None;
        }
        let focus = flat(self.target_pos(ally));
        let from = flat(z.pos);
        let gap = dist(from, focus);
        if (3.8..=reach).contains(&gap) {
            return None;
        }
        let friends = self.team_targets(z.ally);
        let away = threat
            .map_or(from - focus, |p| focus - flat(p))
            .normalize_or_zero();
        let away = if away.length_squared() < 0.001 {
            -Vec3::new(z.angle.sin(), 0., z.angle.cos())
        } else {
            away
        };
        let side = Vec3::Y.cross(away) * if z.squad % 2 == 0 { 1. } else { -1. };
        let boxes = &self.world.obstacles;
        let mut best = None;
        let mut cost = f32::INFINITY;
        for angle in [0.52_f32, -0.52, 0.95, -0.95, 0.] {
            let p = focus + (away * angle.cos() + side * angle.sin()) * working_distance;
            let travel = dist(from, p);
            let movement = p - from;
            let passes_near = |point: Vec3, radius: f32| {
                let k = ((flat(point) - from).dot(movement) / movement.length_squared().max(0.001))
                    .clamp(0., 1.);
                dist(from + movement * k, point) < radius
            };
            if !(1.1..=11.).contains(&travel)
                || !self
                    .world
                    .can_stand_height(p, z.d.radius + 0.12, z.d.height)
                || !clear_path_body(boxes, from, p, z.d.radius, 0., z.d.height)
                || self.hazard_at(p, z.d.radius, z.ally)
                || !visible_segment(
                    boxes,
                    p + Vec3::Y * z.d.height * 0.65,
                    self.target_body(ally),
                    0.025,
                )
                || (gap > 1.4 && passes_near(focus, 1.4))
                || friends.iter().any(|&t| {
                    t != actor && self.exposed_target(t) && dist(p, self.target_pos(t)) < 3.2
                })
            {
                continue;
            }
            let mut value = travel;
            if let Some(rival) = threat {
                let limit = dist(from, rival).min(8.5).max(5.);
                if passes_near(rival, limit - 0.3) {
                    continue;
                }
                // Preserve a firing lane when two equally safe locations can
                // support the ally. Retreat and cover still take precedence.
                let clear = visible_segment(
                    boxes,
                    p + Vec3::Y * z.d.height * 0.65,
                    flat(rival) + Vec3::Y * 1.2,
                    0.025,
                );
                if !clear {
                    value += 1.8;
                }
            }
            if value < cost {
                cost = value;
                best = Some(p);
            }
        }
        best
    }

    pub fn support_device(&self) -> Option<&Defense> {
        self.defenses.iter().find(|d| {
            !d.potted && d.owner == 0 && d.kind.support().is_some() && d.hp > 0. && d.time > 0.
        })
    }
    pub(crate) fn actor_id(&self, t: Target) -> u64 {
        if t == Target::Player {
            0
        } else {
            self.bot(t).id
        }
    }
    pub(crate) fn source_actor(&self, owner: u64, friendly: bool) -> Option<Target> {
        if friendly && owner == 0 {
            Some(Target::Player)
        } else if friendly {
            self.allies
                .iter()
                .position(|a| a.id == owner)
                .map(Target::Ally)
        } else {
            self.enemies
                .iter()
                .position(|a| a.id == owner)
                .map(Target::Enemy)
        }
    }
    pub(crate) fn exposed_target(&self, t: Target) -> bool {
        if !self.target_alive(t) || self.protected(t) || self.target_pos(t).y < 0. {
            return false;
        }
        if t == Target::Player {
            !self.hidden()
        } else {
            let z = self.bot(t);
            z.valid() && !z.hidden()
        }
    }
    pub(crate) fn device_damage(
        &mut self,
        owner: u64,
        friendly: bool,
        victim: Target,
        damage: f32,
        from: Vec3,
    ) {
        if self.is_human_id(owner) {
            self.partner_device_damage(owner, victim, damage);
        } else if owner == 0 {
            if let Target::Enemy(i) = victim {
                self.hit(i, damage, false, "turret");
            }
        } else {
            self.scored_bot_damage(
                self.source_actor(owner, friendly),
                victim,
                damage,
                from,
                friendly,
            );
        }
    }
    pub(crate) fn weapon_damage(&mut self, actor: Target, victim: Target, damage: f32, from: Vec3) {
        let before = self.target_health(victim).0;
        self.scored_bot_damage(
            Some(actor),
            victim,
            damage,
            from,
            self.target_friendly(actor),
        );
        let after = self.target_health(victim).0;
        if after < before {
            if self.teams
                && matches!(victim, Target::Enemy(_) | Target::Ally(_))
                && !self.is_partner(victim)
            {
                let now = self.time;
                self.bot_mut(victim).notice_impact(from, now);
            }
            self.surge_hit(actor, victim, before - after, true);
            if self.bot(actor).kind == "hortela" && self.target_alive(actor) {
                self.heal_target(actor, (before - after) * MINT_DRAIN);
            }
            if self.bot(actor).kind == "lirio"
                && !matches!(victim, Target::Core | Target::Defense(_))
                && self.target_alive(victim)
            {
                let now = self.time;
                if victim == Target::Player || self.is_partner(victim) {
                    // Humans keep aiming and shooting, including the LAN guest.
                    self.status_target(victim, 1.1, 0.);
                    let conditions = if victim == Target::Player {
                        &mut self.player.conditions
                    } else {
                        &mut self.bot_mut(victim).conditions
                    };
                    conditions.ice_until = conditions.ice_until.max(now + 1.1);
                } else {
                    self.bot_mut(victim).polar_needle(now, 1.1, 0.48);
                }
            }
            if self.bot(actor).kind == "apicultor" {
                self.status_target(victim, 0.35, 0.);
            }
            if self.bot(actor).kind == "lavanda" {
                if let Some(friend) = self
                    .friends_in_area(actor, 15.)
                    .into_iter()
                    .filter(|&t| {
                        let (hp, max) = self.target_health(t);
                        t != actor && hp < max
                    })
                    .min_by(|&a, &b| {
                        from.distance(self.target_pos(a))
                            .total_cmp(&from.distance(self.target_pos(b)))
                    })
                {
                    self.restore_by(Some(actor), friend, 6.);
                    if self.exposed_target(friend) {
                        self.beam_from(
                            from,
                            self.target_body(friend),
                            "spark",
                            "#88efb7",
                            false,
                            Some(self.actor_id(actor)),
                        );
                    }
                } else {
                    self.heal_target(actor, 1.25);
                }
            }
            let z = self.bot_mut(actor);
            z.charge =
                (z.charge + (before - after) * 0.07 + if after == 0. { 4. } else { 0. }).min(100.);
        }
    }
    pub fn support_preview(&self) -> PowerPreview {
        let kind = support(&self.hero.id);
        let pos = self.player.pos;
        let duration = kind.duration() + (self.player.turret_life - 13.).max(0.);
        let mut preview = PowerPreview::new(pos, kind.radius(), duration, "area", true);
        if let Some(device) = kind.device() {
            let aim = pos + direction(self.player.yaw, 0.) * 1.6;
            let (mut d, ok) = self.placement(device, pos, aim, true, 0);
            d.time = duration;
            preview.center = d.pos;
            preview.kind = "sentinela";
            preview.affects_self = kind == Support::Dew;
            preview.deployment = Some(d);
            if !ok {
                return preview.invalid("Sem espaço. Aponte para um trecho de chão livre.");
            }
        } else if kind == Support::Pollen {
            preview.affects_self = false;
            if self
                .opponents_in_area(Target::Player, kind.radius())
                .is_empty()
            {
                return preview.invalid("Aproxime-se de um rival visível.");
            }
        }
        preview
    }
    pub(crate) fn use_support(&mut self) {
        let preview = self.support_preview();
        if !preview.valid {
            self.tip(preview.reason);
            return;
        }
        let kind = support(&self.hero.id);
        self.player.charge = 0.;
        self.player.spawn_protection = 0.;
        self.player.skill = 1.;
        if let Some(device) = preview.deployment {
            self.deploy(device);
        } else {
            self.player_noise(12.);
            self.player.support_time = preview.seconds;
            self.support_burst(Target::Player, kind, preview.seconds);
        }
    }
    pub(crate) fn opponents_in_area(&self, caster: Target, r: f32) -> Vec<Target> {
        self.team_targets(!self.target_friendly(caster))
            .into_iter()
            .filter(|&t| {
                self.exposed_target(t)
                    && dist(self.target_pos(caster), self.target_pos(t)) <= r
                    && visible_segment(
                        &self.world.obstacles,
                        self.target_body(caster),
                        self.target_body(t),
                        0.015,
                    )
            })
            .collect()
    }
    pub(crate) fn friends_in_area(&self, caster: Target, r: f32) -> Vec<Target> {
        self.team_targets(self.target_friendly(caster))
            .into_iter()
            .filter(|&t| {
                self.target_alive(t)
                    && dist(self.target_pos(caster), self.target_pos(t)) <= r
                    && visible_segment(
                        &self.world.obstacles,
                        self.target_body(caster),
                        self.target_body(t),
                        0.015,
                    )
            })
            .collect()
    }
    fn support_burst(&mut self, caster: Target, kind: Support, duration: f32) {
        let (pos, from) = (self.target_pos(caster), self.target_body(caster));
        let (r, tone) = (kind.radius(), kind.color());
        let friends = self.friends_in_area(caster, r);
        let foes = self.opponents_in_area(caster, r);
        self.ring(pos, r, tone);
        self.burst(from, 22, tone);
        if caster == Target::Player {
            self.sound(
                match kind {
                    Support::Roots => "heal",
                    Support::Repulse => "dash",
                    Support::Rally => "taunt",
                    _ => "power",
                },
                0.87,
            );
        } else {
            self.npc_sound(caster, "npc_power", 0.6, Some(from));
        }
        match kind {
            Support::Gale | Support::Repulse => {
                for t in foes {
                    let point = self.target_body(t);
                    self.burst(point, 7, tone);
                    if kind == Support::Repulse {
                        self.status_target(t, duration, 0.);
                    }
                    let heavy = t != Target::Player && self.bot(t).d.boss;
                    let distance = if heavy {
                        1.15
                    } else if kind == Support::Gale {
                        3.8
                    } else {
                        4.6
                    };
                    self.push_target(t, pos, distance);
                }
                if kind == Support::Gale {
                    let friendly = self.target_friendly(caster);
                    self.bullets.retain(|b| {
                        b.enemy != friendly
                            || b.pos.distance(from) > r
                            || !visible_segment(&self.world.obstacles, from, b.pos, 0.01)
                    });
                    for t in friends {
                        self.speed_target(caster, t, duration)
                    }
                } else {
                    self.shield_target(caster, caster, 55., duration);
                    self.speed_target(caster, caster, duration);
                }
            }
            Support::Roots | Support::Rally => {
                for t in friends {
                    self.burst(self.target_body(t), 8, tone);
                    if kind == Support::Roots {
                        self.restore_by(Some(caster), t, 28.);
                        self.shield_target(caster, t, 44., duration);
                        self.clear_slow(t);
                        if t != Target::Player {
                            let a = self.bot_mut(t);
                            a.frozen = 0.;
                            a.frost = 0;
                            a.polar_hits = 0;
                        }
                    } else {
                        self.shield_target(caster, t, 31., duration);
                        self.speed_target(caster, t, duration);
                    }
                }
                if kind == Support::Rally {
                    if caster == Target::Player {
                        self.player.reload = 0.;
                        self.player.ammo = self.player.clip;
                    } else {
                        self.bot_mut(caster).cd = 0.;
                    }
                }
            }
            Support::Pollen => {
                for t in foes {
                    if t == Target::Player {
                        self.player.marked = duration;
                    } else {
                        self.bot_mut(t).marked = duration;
                    }
                    self.burst(self.target_body(t), 10, tone);
                }
            }
            _ => unreachable!("devices have their own pulse timers"),
        }
    }
    pub(crate) fn pulse_support(&mut self, d: &Defense) -> bool {
        let kind = d.kind.support().unwrap();
        let healing = kind == Support::Dew;
        let mut targets = self.team_targets(d.friendly == healing);
        if healing && d.friendly && self.mode == "defesa" {
            targets.push(Target::Core);
        }
        targets.retain(|&t| {
            self.target_alive(t)
                && (healing || self.exposed_target(t))
                && dist(d.pos, self.target_pos(t)) <= kind.radius()
                && self.clear_from_defense(d.id, d.center(), self.target_body(t), 0.015)
        });
        targets.sort_by(|&a, &b| {
            dist(d.pos, self.target_pos(a)).total_cmp(&dist(d.pos, self.target_pos(b)))
        });
        let mut active = false;
        for t in targets
            .into_iter()
            .take(if healing { usize::MAX } else { 3 })
        {
            let point = self.target_body(t);
            if healing {
                let amount = match (d.potted, t == Target::Core) {
                    (true, true) => 4.,
                    (true, false) => 7.,
                    (false, true) => 9.,
                    (false, false) => 15.,
                };
                // Only personal abilities build C. Garden pots are passive helpers.
                let owner = self.source_actor(d.owner, d.friendly);
                let heal = self.restore_by(owner.filter(|_| !d.potted), t, amount);
                if heal <= 0. {
                    continue;
                }
                if let Some(actor) = owner.filter(|&actor| d.potted && actor != t) {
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
            } else {
                self.device_damage(d.owner, d.friendly, t, 17., d.center());
                self.status_target(t, 1., 0.);
            }
            active = true;
            self.beam(
                d.center() + Vec3::Y * 0.32,
                point,
                "spark",
                kind.color(),
                false,
            );
            self.burst(point, 5, kind.color());
        }
        if active {
            self.noise(d.pos, 12., d.friendly);
            self.noises.back_mut().unwrap().defense = Some(d.id);
            self.defense_sound(d, if healing { "heal" } else { "scrap_shot" }, 0.53);
        }
        active
    }
    pub(crate) fn maybe_bot_support(&mut self, actor: Target) {
        let z = self.bot(actor);
        if z.charge < 100.
            || z.hp <= 0.
            || z.frozen > 0.
            || z.special > 0.
            || z.wind > 0.
            || z.support_retry > 0.
            || z.spawn_protection > 0.
            || !z.ability.is_finite()
            || z.hidden()
            || self.over.is_some()
        {
            return;
        }
        let z = z.clone();
        self.bot_mut(actor).support_retry = 0.18;
        let kind = support(&z.kind);
        let reach = if kind == Support::Dew {
            kind.radius() + 1.65
        } else {
            kind.radius().min(9.)
        };
        let nearby = self
            .friends_in_area(actor, reach)
            .into_iter()
            .filter(|&t| t == actor || self.exposed_target(t))
            .collect::<Vec<_>>();
        let wounded = nearby
            .iter()
            .filter(|&&t| {
                let (hp, max) = self.target_health(t);
                max - hp >= 19.
            })
            .count();
        let rescue = nearby
            .iter()
            .any(|&t| self.aid_priority(t, true, 0.) >= 0.48);
        let protect = |shield| {
            nearby
                .iter()
                .any(|&t| self.aid_priority(t, false, shield) >= 0.50)
        };
        let foes = self
            .team_targets(!z.ally)
            .into_iter()
            .filter(|&t| self.exposed_target(t) && self.sees(&z, t, kind.radius().max(13.)))
            .collect::<Vec<_>>();
        let nearest = foes
            .iter()
            .map(|&t| self.target_pos(t))
            .min_by(|&a, &b| dist(z.pos, a).total_cmp(&dist(z.pos, b)));
        let gap = nearest.map_or(f32::INFINITY, |p| dist(z.pos, p));
        let hurt = z.hp < z.hp_max * 0.52;
        let retreat = matches!(z.tactic, Tactic::Retreat);
        let contested =
            matches!(z.tactic, Tactic::Capture | Tactic::Defend) && self.time - z.damage_at < 1.5;
        let use_it = match kind {
            Support::Bloom | Support::Scrap => gap < 16.5 && gap > 2. || contested,
            Support::Dew => rescue || wounded >= 2 || hurt || wounded > 0 && gap < 11.,
            Support::Coil => gap < 7.2 || contested,
            Support::Gale => gap < 6. && (hurt || retreat || foes.len() > 1) || gap < 3.,
            Support::Roots => {
                rescue || protect(44.) || hurt || wounded > 0 && (gap < 10. || contested)
            }
            Support::Pollen => gap < kind.radius() && (foes.len() > 1 || nearby.len() > 1 || hurt),
            Support::Rally => protect(31.) || gap < 11. && (nearby.len() > 1 || hurt || gap < 4.),
            Support::Repulse => gap < 4.7 || (retreat || hurt) && gap < kind.radius(),
        };
        if !use_it {
            return;
        }
        if kind == Support::Dew {
            // Place the flower where it can actually reach the wounded ally.
            // A protected location away from a rival is useful only if the
            // intervening cover also lets the healing beam through.
            let threat = nearest.or_else(|| z.awareness.memory(self.time));
            let focus = nearby
                .iter()
                .copied()
                .max_by(|&a, &b| {
                    self.aid_priority(a, true, 0.)
                        .total_cmp(&self.aid_priority(b, true, 0.))
                })
                .map_or(z.pos, |t| self.target_pos(t));
            let direction = threat.map_or(flat(focus - z.pos), |p| flat(z.pos - p));
            let dir =
                direction
                    .try_normalize()
                    .unwrap_or(-Vec3::new(z.angle.sin(), 0., z.angle.cos()));
            let side = Vec3::Y.cross(dir) * if z.squad % 2 == 0 { 1. } else { -1. };
            let toward_ally = flat(focus - z.pos).try_normalize().unwrap_or(dir);
            let plant = |offset: Vec3| {
                let (d, ok) = self.placement(DefenseKind::Dew, z.pos, z.pos + offset, z.ally, z.id);
                if !ok
                    || self.hazard_at(d.pos, 0.5, z.ally)
                    || threat.is_some_and(|p| dist(d.pos, p) + 0.3 < dist(z.pos, p).min(5.))
                {
                    return None;
                }
                let benefit: f32 = nearby
                    .iter()
                    .copied()
                    .filter(|&t| {
                        dist(d.pos, self.target_pos(t)) <= kind.radius()
                            && visible_segment(
                                &self.world.obstacles,
                                d.center(),
                                self.target_body(t),
                                0.015,
                            )
                    })
                    .map(|t| self.aid_priority(t, true, 0.))
                    .sum();
                (benefit > 0.05).then_some((d, benefit))
            };
            let Some((d, _)) = [
                dir * 1.65 + side * 1.35,
                dir * 1.65 - side * 1.35,
                side * 1.65,
                -side * 1.65,
                dir * 1.65,
                toward_ally * 1.8,
            ]
            .into_iter()
            .filter_map(plant)
            .max_by(|a, b| a.1.total_cmp(&b.1)) else {
                return;
            };
            self.deploy(d);
        } else if let Some(device) = kind.device() {
            // Cast to one side of the line of fire, backing up a medic.
            let dir = nearest.map_or(Vec3::new(z.angle.sin(), 0., z.angle.cos()), |p| {
                flat(p - z.pos).normalize_or_zero()
            });
            let side = Vec3::Y.cross(dir) * if z.squad % 2 == 0 { 1. } else { -1. };
            let Some(d) = [1.35, -1.35, 0.].into_iter().find_map(|x| {
                let aim = z.pos + dir * 1.65 + side * x;
                let (mut d, ok) = self.placement(device, z.pos, aim, z.ally, z.id);
                d.yaw = dir.x.atan2(-dir.z);
                ok.then_some(d)
            }) else {
                return;
            };
            self.deploy(d);
        } else {
            self.support_burst(actor, kind, kind.duration());
            self.noise(z.pos, 12., z.ally);
        }
        let a = self.bot_mut(actor);
        a.charge = 0.;
        a.special = 1.;
        a.ability = a.ability.max(0.9);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aid::tests::{add_bot, team_arena};

    #[test]
    fn polar_needles_count_four_damaging_hits_per_bot_and_respect_recovery() {
        let mut g = team_arena();
        let lily = add_bot(&mut g, "lirio", true, Vec3::ZERO);
        let one = add_bot(&mut g, "marujo", false, Vec3::Z * 5.);
        let two = add_bot(&mut g, "medico", false, Vec3::X * 5.);
        g.bot_mut(one).frost = 2; // A different weapon must not prime the needles.
        g.bot_mut(one).spawn_protection = 1.;
        g.weapon_damage(lily, one, 1., Vec3::ZERO);
        g.bot_mut(one).spawn_protection = 0.;
        for who in [one, one, two, one] {
            g.weapon_damage(lily, who, 3., Vec3::ZERO);
            assert_eq!(g.bot(who).frozen, 0.);
            assert!(g.bot(who).slow > 0.);
        }
        g.weapon_damage(lily, one, 3., Vec3::ZERO);
        assert!((g.bot(one).frozen - 0.48).abs() < 0.001);
        assert_eq!(g.bot(one).frost, 2);
        assert_eq!(g.bot(two).frozen, 0.);
        g.time += 0.6;
        g.bot_mut(one).frozen = 0.;
        for _ in 0..4 {
            g.weapon_damage(lily, one, 3., Vec3::ZERO);
        }
        assert_eq!(g.bot(one).frozen, 0.);
    }

    #[test]
    fn duty_field_closes_the_gap_only_while_ready_and_heals_on_arrival() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "medico", false, Vec3::ZERO);
        let patient = add_bot(&mut g, "marujo", false, Vec3::Z * 11.);
        g.bot_mut(patient).hp *= 0.2;
        let wounded = g.bot(patient).hp;
        assert_eq!(
            g.choose_focus(medic, None, false),
            (Focus::Aid, Some(patient))
        );
        assert_eq!(g.bot_support_goal(medic, patient, None), None);
        g.bot_mut(medic).ability = 0.;
        let goal = g.bot_support_goal(medic, patient, None).unwrap();
        assert!((3.8..6.).contains(&dist(goal, g.target_pos(patient))));
        g.bot_mut(medic).pos = goal;
        g.maybe_bot_power(medic);
        assert!(g.bot(medic).ability > 1.);
        assert!(g.fields.iter().any(|field| field.kind == "plantao"));
        g.update_bot_fields(1. / 45.);
        assert!(g.bot(patient).hp > wounded);
    }

    #[test]
    fn a_nearby_minor_wound_does_not_cancel_the_field_for_the_critical_partner() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "medico", false, Vec3::ZERO);
        let near = add_bot(&mut g, "marujo", false, Vec3::X * 5.);
        let critical = add_bot(&mut g, "bomba", false, Vec3::Z * 10.);
        g.bot_mut(medic).ability = 0.;
        g.bot_mut(near).hp *= 0.36;
        g.bot_mut(critical).hp *= 0.30;
        let (focus, mate) = g.choose_focus(medic, None, false);
        assert_eq!((focus, mate), (Focus::Aid, Some(critical)));
        let goal = g.bot_support_goal(medic, mate.unwrap(), None).unwrap();
        assert!(dist(goal, g.target_pos(critical)) < 7.);
        assert!(dist(goal, g.target_pos(near)) > 3.);
    }

    #[test]
    fn a_charged_guard_gets_close_enough_to_protect_the_wounded_partner() {
        let mut g = team_arena();
        let guard = add_bot(&mut g, "cartografo", false, Vec3::ZERO);
        let patient = add_bot(&mut g, "marujo", false, Vec3::Z * 13.);
        g.bot_mut(patient).hp *= 0.2;
        g.bot_mut(patient).damage_at = g.time;
        g.bot_mut(guard).charge = 100.;
        assert_eq!(g.choose_focus(guard, None, false).0, Focus::Aid);
        let goal = g.bot_support_goal(guard, patient, None).unwrap();
        g.bot_mut(guard).pos = goal;
        g.maybe_bot_support(guard);
        assert_eq!(g.bot(patient).shield, 31.);
        assert_eq!(g.bot(guard).charge, 0.);
    }

    #[test]
    fn charged_dew_reaches_a_wounded_ally_from_outside_the_placement_radius() {
        let mut g = team_arena();
        let lily = add_bot(&mut g, "lirio", true, Vec3::ZERO);
        let patient = add_bot(&mut g, "coco", true, Vec3::Z * 10.);
        g.bot_mut(patient).hp *= 0.2;
        assert_eq!(g.bot_support_goal(lily, patient, None), None);
        g.bot_mut(lily).charge = 100.;
        assert_eq!(
            g.choose_focus(lily, None, false),
            (Focus::Aid, Some(patient))
        );
        let goal = g.bot_support_goal(lily, patient, None).unwrap();
        g.bot_mut(lily).pos = goal;
        g.maybe_bot_support(lily);
        assert!(g.defenses.iter().any(|d| d.kind == DefenseKind::Dew
            && dist(d.pos, g.target_pos(patient)) <= Support::Dew.radius()));
    }

    #[test]
    fn rocker_positions_for_a_recovery_beat_before_shields_are_charged() {
        let mut g = team_arena();
        let rocker = add_bot(&mut g, "roqueiro", false, Vec3::ZERO);
        let patient = add_bot(&mut g, "mergulhador", false, Vec3::Z * 11.);
        g.bot_mut(patient).hp *= 0.2;
        let before = g.bot(patient).hp;
        g.bot_mut(rocker).ability = 3.;
        assert_eq!(g.bot_support_goal(rocker, patient, None), None);
        g.bot_mut(rocker).ability = 0.;
        assert_eq!(
            g.choose_focus(rocker, None, false),
            (Focus::Aid, Some(patient))
        );
        let position = g.bot_support_goal(rocker, patient, None).unwrap();
        assert!((3.8..=vanguard::RALLY_RADIUS).contains(&dist(position, g.target_pos(patient))));
        g.bot_mut(rocker).pos = position;
        g.maybe_bot_power(rocker);
        assert_eq!(g.bot(patient).hp, before);
        assert!(g.bot(patient).speed_up > 0.);
        assert!(g.bot(rocker).ability > 1.);
        assert_eq!(g.vanguard_rhythm_aid(rocker), Some((true, 0.)));
        g.tick_vanguard(1. / 60.);
        assert_eq!(g.bot(patient).hp, before + 24.);
        assert_eq!(g.bot(patient).speed_up, 0.);
        g.bot_mut(rocker).charge = 100.;
        assert_eq!(g.vanguard_rhythm_aid(rocker), Some((false, 31.)));
        g.bot_mut(rocker).ability = 0.;
        assert_eq!(g.vanguard_rhythm_aid(rocker), Some((true, 31.)));
    }

    #[test]
    fn medic_keeps_working_distance_and_does_not_join_another_ally_in_the_same_space() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "hortela", true, Vec3::ZERO);
        let patient = add_bot(&mut g, "coco", true, Vec3::Z * 2.);
        let other = add_bot(&mut g, "milho", true, Vec3::new(-4., 0., -5.));
        let rival = Vec3::Z * 14.;
        g.bot_mut(patient).hp *= 0.25;
        let p = g.bot_support_goal(medic, patient, Some(rival)).unwrap();
        assert!(dist(p, g.target_pos(patient)) >= 5.5);
        assert!(dist(p, g.target_pos(other)) >= 3.2);
        assert!(dist(p, rival) >= dist(g.target_pos(medic), rival) - 0.3);
        g.bot_mut(medic).pos = p;
        assert_eq!(g.bot_support_goal(medic, patient, Some(rival)), None);
        // A healthy team does not cause the healer to crowd the tank again.
        g.bot_mut(patient).hp = g.bot(patient).hp_max;
        g.bot_mut(medic).pos = Vec3::ZERO;
        assert_eq!(g.bot_support_goal(medic, patient, None), None);
    }

    #[test]
    fn support_repositioning_does_not_chase_a_hidden_wounded_ally() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "hortela", true, Vec3::ZERO);
        let patient = add_bot(&mut g, "coco", true, Vec3::Z * 16.);
        g.bot_mut(patient).hp *= 0.20;
        assert!(g.bot_support_goal(medic, patient, None).is_some());
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 8.,
            w: 8.,
            d: 1.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        assert_eq!(g.bot_support_goal(medic, patient, None), None);
    }

    #[test]
    fn dew_is_placed_in_healing_reach_of_a_critical_ally_even_without_a_foe() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "hortela", true, Vec3::ZERO);
        let patient = add_bot(&mut g, "coco", true, Vec3::Z * 7.5);
        g.bot_mut(patient).hp *= 0.32;
        g.bot_mut(medic).charge = 100.;
        let old_health = g.bot(patient).hp;
        g.maybe_bot_support(medic);
        let flower = g
            .defenses
            .iter()
            .find(|d| d.kind == DefenseKind::Dew)
            .unwrap()
            .clone();
        assert_eq!(g.bot(medic).charge, 0.);
        assert!(dist(flower.pos, g.target_pos(patient)) <= Support::Dew.radius());
        assert!(g.pulse_support(&flower));
        assert!(g.bot(patient).hp > old_health);
    }

    #[test]
    fn roots_rescue_a_single_critical_teammate_before_contact() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "lavanda", true, Vec3::ZERO);
        let patient = add_bot(&mut g, "milho", true, Vec3::Z * 4.);
        let foe = add_bot(&mut g, "marujo", false, Vec3::NEG_Z * 18.);
        g.bot_mut(patient).hp *= 0.25;
        g.bot_mut(patient).slow = 0.7;
        g.bot_mut(patient).polar_hits = 3;
        let now = g.time;
        g.bot_mut(patient).conditions.peel(now, 0.7, true);
        g.bot_mut(medic).charge = 100.;
        let old_health = g.bot(patient).hp;
        let enemy_health = g.bot(foe).hp;
        g.maybe_bot_support(medic);
        assert_eq!(g.bot(medic).charge, 0.);
        assert!(g.bot(patient).hp > old_health);
        assert_eq!(g.bot(patient).shield, 44.);
        assert_eq!(g.bot(patient).conditions.slip_until, 0.);
        assert_eq!(g.bot(patient).slow, 0.);
        assert_eq!(g.bot(patient).polar_hits, 0);
        assert_eq!(g.bot(foe).hp, enemy_health);
    }
}
