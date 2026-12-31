use crate::space::*;
use crate::tactics::*;
use crate::*;

impl Game {
    pub(crate) fn team_targets(&self, friendly: bool) -> Vec<Target> {
        if friendly {
            (0..self.allies.len())
                .map(Target::Ally)
                .chain([Target::Player])
                .collect()
        } else {
            (0..self.enemies.len()).map(Target::Enemy).collect()
        }
    }
    pub(crate) fn target_health(&self, target: Target) -> (f32, f32) {
        match target {
            Target::Player => (self.player.hp, self.player.hp_max),
            Target::Core => (self.core.hp, self.core.hp_max),
            _ => {
                let a = self.bot(target);
                (a.hp, a.hp_max)
            }
        }
    }
    pub(crate) fn protected(&self, target: Target) -> bool {
        match target {
            Target::Player => {
                self.sheltered(self.player.pos, true)
                    || self.buried()
                    || self.player.spawn_protection > 0.
                    || self.player.invulnerable > 0.
            }
            Target::Core => false,
            Target::Defense(_) => false,
            _ => {
                self.bot(target).buried()
                    || self.bot(target).spawn_protection > 0.
                    || self.sheltered(self.bot(target).pos, self.bot(target).ally)
            }
        }
    }
    pub(crate) fn heal_target(&mut self, target: Target, amount: f32) {
        match target {
            Target::Player => self.player.hp = (self.player.hp + amount).min(self.player.hp_max),
            Target::Core => {}
            _ => {
                let a = self.bot_mut(target);
                a.hp = (a.hp + amount).min(a.hp_max)
            }
        }
    }
    pub(crate) fn shield_target(
        &mut self,
        caster: Target,
        target: Target,
        amount: f32,
        duration: f32,
    ) {
        let before = if target == Target::Player {
            let before = self.player.shield;
            self.player.shield = before.max(amount);
            self.player.shield_time = self.player.shield_time.max(duration);
            before
        } else if target != Target::Core {
            let a = self.bot_mut(target);
            let before = a.shield;
            a.shield = before.max(amount);
            a.shield_time = a.shield_time.max(duration);
            before
        } else {
            return;
        };
        self.score_shield_grant(caster, target, before, before.max(amount));
    }
    pub(crate) fn speed_target(&mut self, caster: Target, target: Target, duration: f32) {
        let source = (caster != target).then(|| self.actor_id(caster));
        if target == Target::Player && duration > self.player.team_boost {
            self.player.team_boost = duration;
            self.player.boost_owner = source;
        } else if matches!(target, Target::Ally(_) | Target::Enemy(_)) {
            let a = self.bot_mut(target);
            if duration > a.speed_up {
                a.speed_up = duration;
                a.boost_owner = source;
            }
        }
    }
    pub(crate) fn status_target(&mut self, target: Target, slow: f32, freeze: f32) {
        if !self.target_alive(target) || self.protected(target) {
            return;
        }
        if target == Target::Player {
            self.player.slow = self.player.slow.max(slow.max(freeze));
        } else if target != Target::Core {
            let a = self.bot_mut(target);
            a.slow = a.slow.max(slow);
            a.frozen = a.frozen.max(freeze);
        }
    }
    pub(crate) fn push_target(&mut self, target: Target, from: Vec3, distance: f32) {
        if self.protected(target) {
            return;
        }
        let movement = flat(self.target_pos(target) - from).normalize_or_zero() * distance;
        match target {
            Target::Player => self.player.impulse.start(movement, distance < 0.),
            Target::Ally(_) | Target::Enemy(_) => self.bot_mut(target).displace(movement, distance < 0.),
            _ => {}
        }
    }
    pub(crate) fn bot_pickup(&mut self, target: Target) {
        let z = self.bot(target);
        if z.hp <= 0. || z.hp >= z.hp_max - 9. {
            return;
        }
        let pos = z.pos;
        if let Some(i) = self
            .pickups
            .iter()
            .position(|p| p.reachable(pos, &self.world.obstacles))
        {
            self.pickups[i].cool = 24.;
            self.heal_target(target, 42.);
            self.burst(pos + Vec3::Y, 8, "#65ffab");
        }
    }
    fn bot_field(
        &mut self,
        z: &Enemy,
        kind: &str,
        pos: Vec3,
        r: f32,
        life: f32,
        damage: f32,
        color: &str,
    ) {
        let id = self.id();
        let ground = self.surface(pos);
        self.fields.push(Field {
            id,
            kind: kind.into(),
            thrown: None,
            keg_apex: None,
            pos: ground,
            r,
            life,
            max: life,
            color: color.into(),
            damage,
            owner: z.id,
            bot_side: Some(z.ally),
            sequence: 0,
            guard_earned: false,
            splinters: false,
            // Let opponents react to the visible field before its first pulse.
            tick: if matches!(kind, "hail" | "pollen") {
                0.5
            } else if matches!(kind, "peel" | "swarm" | "mist") {
                0.38
            } else {
                0.
            },
        });
    }
    /// Powers can outlive a caster. Apply the damage either way, attributing
    /// the health actually lost without applying weapon passives to a field.
    pub(crate) fn bot_power_damage(
        &mut self,
        owner: u64,
        side: bool,
        victim: Target,
        amount: f32,
        pos: Vec3,
    ) {
        let before = self.target_health(victim).0;
        self.scored_bot_damage(self.source_actor(owner, side), victim, amount, pos, side);
        let lost = before - self.target_health(victim).0;
        if lost > 0. {
            if let Some(caster) = self.source_actor(owner, side) {
                self.surge_hit(caster, victim, lost, false);
            }
        }
    }

    /// Low cover can hide the ground while leaving the rival in view.
    /// Try the feet first, then the two shoulders of the same firing lane.
    fn bot_field_aim(
        &self,
        z: &Enemy,
        victim: Target,
        from: Vec3,
        reach: f32,
    ) -> Option<(Vec3, Option<f32>)> {
        let feet = self.target_pos(victim);
        let dir = flat(feet - from).normalize_or_zero();
        let side = Vec3::new(dir.z, 0., -dir.x) * (techniques::BOT_HAIL_RADIUS * 0.5);
        let points = [feet, feet + side, feet - side];
        let count = if z.kind == "melancia" { 1 } else { points.len() };
        points[..count].iter().find_map(|&point| {
            let floor = self.surface(point);
            if dist(z.pos, floor) > reach
                || !self.world.can_stand_height(floor, 0.06, 0.35)
                || !visible_segment(&self.world.obstacles, from, floor + Vec3::Y * 0.36, 0.015)
            {
                return None;
            }
            if z.kind == "melancia" {
                return (self.open_sky(floor) && self.mortar_arc(from, floor).is_some())
                    .then_some((floor, None));
            }
            if z.kind == "bomba" {
                self.blast_distance(floor, techniques::KEG_BLAST_RADIUS, victim, z.ally)?;
                return self.keg_arc(from, floor).map(|apex| (floor, Some(apex)));
            }
            // Use the same path as the pulse. A clear throw to the near
            // side of a wall cannot affect someone on its far side.
            let height = if z.kind == "bananeira" { 0.45 } else { 0.42 };
            visible_segment(
                &self.world.obstacles,
                floor + Vec3::Y * height,
                self.target_body(victim),
                0.015,
            )
            .then_some((floor, None))
        })
    }

    pub(crate) fn maybe_bot_power(&mut self, target: Target) {
        let z = self.bot(target).clone();
        if z.ability > 0.
            || z.frozen > 0.
            || z.hp <= 0.
            || z.pop_prepare > 0.
            || z.tow_target.is_some()
            || z.kind == "bomba" && (z.wind > 0. || z.attack > 0.)
            || self.mode == "escolta" && z.kind == "maquinista" && z.wind > 0.
            || matches!(z.kind.as_str(), "pitaya" | "dioneia") && self.last_on_objective(&z)
        {
            return;
        }
        let h = z.hero.unwrap();
        let id = h.id.as_str();
        let color = h.color.as_str();
        let pos = z.pos;

        let used = match id {
            "hortela" | "pimenta" | "abacaxi" | "cebola" | "lavanda" => Some(self.orchard_bot(target)),
            "ferreiro" | "roqueiro" | "apicultor" | "marujo" | "cuspidor" | "ninja" => Some(self.vanguard_bot(target)),
            "arqueiro" | "lirio" | "pitaya" | "vitoria" => Some(self.artifacts_bot(target)),
            _ => None,
        };
        if let Some(cast) = used {
            if cast {
                self.commit_bot_power(target, &z);
            } else {
                self.bot_mut(target).ability = 0.28 + z.phase.sin().abs() * 0.18;
            }
            return;
        }
        if id == "medico" {
            let need = self.friends_in_area(target, 7.).into_iter().any(|t| {
                let (hp, max) = self.target_health(t);
                max - hp >= 24.
            });
            if need {
                self.commit_bot_power(target, &z);
                self.bot_field(&z, "plantao", pos, 7., 4., 0., color);
            }
            return;
        }
        if id == "cartografo" {
            let anchor = self.friends_in_area(target, 10.).into_iter()
                .filter(|&t| t != Target::Core)
                .max_by(|&a, &b| self.aid_priority(a, false, 32.).total_cmp(&self.aid_priority(b, false, 32.)));
            if let Some(ally) = anchor {
                let center = self.target_pos(ally);
                if self.recently_hurt(ally, 3.) || z.awareness.observed(self.time).is_some() {
                    self.commit_bot_power(target, &z);
                    self.bot_field(&z, "baliza", center, 6., 6., 0., color);
                }
            }
            return;
        }
        let sight = if id == "maquinista" {
            // Prepare the rifle on a confirmed long lane, still respecting
            // the field of view and the rifle's independent firing limit.
            [24., 28., COMBAT_VISION_RANGE][self.rival_level(z.ally)]
        } else if id == "melancia" {
            23.
        } else {
            z.d.range.max(14.)
        };
        let field = matches!(
            id,
            "geada"
                | "bomba"
                | "maracuja"
                | "bananeira"
                | "melancia"
        );
        // Validate before ranking. If a wall or a roof protects the
        // objective, a clear second target should still be usable.
        let from = z.pos + Vec3::Y * (z.d.height * 0.81);
        let seen: Vec<_> = self
            .team_targets(!z.ally)
            .into_iter()
            .filter(|&t| self.sees(&z, t, sight) && (!field || self.exposed_target(t)))
            .filter_map(|t| {
                if !field {
                    return Some((t, (self.target_pos(t), None)));
                }
                self.bot_field_aim(&z, t, from, sight).map(|aim| (t, aim))
            })
            .collect();
        let nearest = seen.iter().map(|&(t, _)| t).min_by(|&a, &b| {
            dist(pos, self.target_pos(a)).total_cmp(&dist(pos, self.target_pos(b)))
        });
        // Use a ranged field on a visible occupier even if the caster
        // is covering from outside. Never acquire a new target through a wall.
        let contester = z.awareness.contact.filter(|&t| {
            field
                && z.awareness.observed(self.time).is_some()
                && seen.iter().any(|&(candidate, _)| candidate == t)
                && self.on_objective(t)
                && dist(pos, self.target_pos(t)) < 17.
                && nearest.is_none_or(|other| t == other || dist(pos, self.target_pos(other)) > 4.)
        });
        let selected = contester.or(nearest);
        let gap = selected.map_or(f32::INFINITY, |t| dist(pos, self.target_pos(t)));
        let aim = selected.map(|t| self.target_pos(t));
        let clustered = seen
            .iter()
            .filter(|&&(t, _)| aim.is_some_and(|p| dist(self.target_pos(t), p) < 4.5))
            .count()
            >= 2;
        let allies: Vec<_> = self
            .team_targets(z.ally)
            .into_iter()
            .filter(|&a| {
                self.target_alive(a)
                    && dist(pos, self.target_pos(a)) <= 8.5
                    && visible_segment(
                        &self.world.obstacles,
                        z.center(),
                        self.target_body(a),
                        0.015,
                    )
            })
            .collect();
        let wounded: Vec<_> = allies
            .iter()
            .copied()
            .filter(|&a| {
                let (h, m) = self.target_health(a);
                m - h > 25.
            })
            .collect();
        let danger = gap < 9. || self.time - z.damage_at < 0.75;
        let objective = matches!(z.tactic, Tactic::Capture | Tactic::Defend)
            && self.mission.zones.iter().any(|p| dist(p.pos, pos) < 4.);
        let at_cart = self.mode == "escolta" && self.at_cart(pos, z.d.height) && z.capture;
        let local_threat = aim.or_else(|| z.awareness.memory(self.time));
        let glide = if id == "orquidea"
            && z.wind <= 0.
            && z.bonus_time <= 0.
            && (gap < 7. || z.evading(self.time) || z.hp < z.hp_max * 0.66)
            && (!(objective || at_cart) || z.hp < z.hp_max * 0.56)
        {
            local_threat.and_then(|p| self.orchid_glide(&z, p))
        } else {
            None
        };
        let cable = if id == "mergulhador"
            && z.wind <= 0.
            && (gap < 6.5 || z.evading(self.time) || z.hp < z.hp_max * 0.55)
            && (!(objective || at_cart) || z.hp < z.hp_max * 0.50)
        {
            local_threat.and_then(|p| self.bot_cable(target, p))
        } else {
            None
        };
        let pull = gap.min(7.) * 0.5;
        let ready = match id {
            "coco" => {
                gap < 15.
                    && gap > 2.5
                    && (z.hp < z.hp_max * 0.70 || wounded.len() >= 2 || clustered)
            }
            "dioneia" => {
                z.grounded()
                    && z.pos.y <= self.world.terrain_height(z.pos, z.d.radius) + 0.01
                    && z.wind <= 0.
                    && (4.2..14.).contains(&gap)
            }
            "cacau" if z.armored() => (gap > 11. && self.time - z.damage_at > 1.2)
                || (z.gauge.heat > 0.44 && gap < 4.1 && selected.is_some_and(|t|
                    z.heading_error(self.target_pos(t)-pos).abs() < gauge::SHELL_HALF_ANGLE)),
            "maquinista" if z.form == 1 => gap < 5.8,
            "maquinista" => (8.2..=sight).contains(&gap),
            "cacau" => {
                danger && (z.hp < z.hp_max * 0.82 || gap < 6. || wounded.len() >= 2)
            }
            "bambu" => gap < z.d.range * 0.80,
            "milho" => {
                (3.5..=z.d.range).contains(&gap)
                    && z.grounded()
                    && z.wind <= 0.
                    && z.hp > z.hp_max * 0.4
                    && !z.evading(self.time)
            }
            "bananeira" => {
                gap < 5.5
                    || gap < 10. && (objective || clustered)
                    || gap < 9. && z.tactic == Tactic::Retreat
            }
            "bomba" => gap < 12. && (clustered || gap < 8.),
            "melancia" => gap < 23. && (clustered || objective || (5. ..16.).contains(&gap)),
            "maracuja" | "geada" => gap < 10. && (clustered || danger),
            "orquidea" => glide.is_some(),
            "mergulhador" => {
                // Don't give a brawler a free approach. Even a wounded
                // target may have enough protection to survive the cable.
                cable.is_some()
                    || gap > 3.
                        && gap < 16.
                        && (self.mode != "escolta"
                            || nearest
                                .and_then(|t| self.target_melee(t))
                                .is_none_or(|m| gap <= m.reach || gap - pull > m.reach))
            }
            _ => false,
        };
        let needs_aim = matches!(
            id,
            "melancia"
                | "dioneia"
                | "maquinista"
                | "bomba"
                | "bananeira"
                | "mergulhador"
                | "geada"
                | "maracuja"
                | "orquidea"
                | "coco"
        );
        let reacted = z.awareness.has_visual && self.time >= z.awareness.react_at || gap < 3.;
        if !(ready || contester.is_some())
            || (needs_aim && !reacted && cable.is_none() && glide.is_none())
        {
            self.bot_mut(target).ability = 0.35 + (z.phase.cos() * 0.5 + 0.5) * 0.4;
            return;
        }
        // Powers are telegraphed via the same special poses and palette as
        // their playable counterparts. Effects apply only to the other team.
        let (at, apex) = seen.iter()
            .find(|(t, _)| Some(*t) == selected)
            .map_or((pos, None), |&(_, cast)| cast);
        if let Some(kind) = DefenseKind::for_hero(id) {
            let dir = flat(at - pos).normalize_or_zero();
            let mut placements = Vec::with_capacity(3);
            if kind == DefenseKind::Wall {
                placements.push(pos + dir * (gap * 0.42).clamp(1.6, 3.5));
            } else {
                placements.push(at - dir * 1.35);
            }
            let side = Vec3::new(dir.z, 0., -dir.x);
            for s in [1., -1.] {
                placements.push(placements[0] + side * 1.5 * s);
            }
            let spot = placements.into_iter().find_map(|spot| {
                let (d, ok) = self.placement(kind, pos, spot, z.ally, z.id);
                ok.then_some(d)
            });
            let Some(d) = spot else {
                self.bot_mut(target).ability = 0.55;
                return;
            };
            self.deploy(d);
        }
        self.commit_bot_power(target, &z);
        match id {
            "bambu" => {
                self.bot_mut(target).bonus_time = 7.;
                self.bot_mut(target).wind_shots = 0;
                self.ring(pos + Vec3::Y * 0.3, 1.7, color);
            }
            "milho" => self.plant_corn(target),
            "melancia" => {
                let shells = self.mortar_salvo(from, self.surface(at), color);
                self.launch_salvo(shells, target);
            }
            "coco" => {} // Already placed, after checking clearance.
            "orquidea" => {
                let a = self.bot_mut(target);
                a.motion.jump = glide;
                a.bonus_time = ORCHID_WINDOW;
                a.repath = 0.;
                self.bot_field(
                    &z,
                    "updraft",
                    pos,
                    techniques::UPDRAFT_RADIUS,
                    techniques::UPDRAFT_LIFE,
                    0.,
                    color,
                );
                self.ring(pos + Vec3::Y * 0.2, 1.8, color);
            }
            "cacau" | "maquinista" => {
                self.bot_mut(target).set_equipment(z.form == 0);
                self.finish_switch(target);
            }
            "dioneia" => {
                let a = self.bot_mut(target);
                a.bonus_time = TUNNEL_SECONDS;
                a.repath = 0.;
                a.slow = 0.;
                a.conditions.clear_movement();
                a.shot_target = None;
                self.lose_contact(target);
                self.tunnel_dirt(pos);
            }
            "mergulhador" => {
                if let Some(tide) = cable {
                    let end = tide.end();
                    let anchor = tide.anchor();
                    let a = self.bot_mut(target);
                    a.tide = tide;
                    a.tow_target = Some(end);
                    a.tow_left = TOW_SECONDS;
                    a.wind = 0.;
                    a.shot_target = None;
                    self.cable_shot(target, None, anchor, TOW_SECONDS, color);
                } else if let Some(t) = nearest {
                    self.cable_shot(target, Some(t), self.target_body(t), 0.48, color);
                    self.bot_power_damage(z.id, z.ally, t, 31., pos);
                    self.status_target(t, 1.15, 0.48);
                    if self.target_alive(t) {
                        self.push_target(t, pos, -pull);
                    }
                }
            }
            "geada" => self.bot_field(&z, "hail", at, techniques::BOT_HAIL_RADIUS, 4., 21., color),
            "maracuja" => {
                self.bot_field(&z, "pollen", at, techniques::POLLEN_RADIUS, 4.8, 12., color)
            }
            "bomba" => {
                let a = self.bot_mut(target);
                a.cd = a.cd.max(KEG_RELEASE + 0.42);
                self.bot_field(&z, "keg", at, techniques::KEG_BLAST_RADIUS, 1.4, 74., color);
                let barrel = self.fields.last_mut().unwrap();
                barrel.thrown = Some(from);
                barrel.keg_apex = apex;
            }
            "bananeira" => self.bot_field(&z, "peel", at, techniques::PEEL_RADIUS, 5.4, 13., color),
            _ => {}
        }
    }

    fn commit_bot_power(&mut self, target: Target, z: &Enemy) {
        let h = z.hero.unwrap();
        if h.id != "pitaya" {
            self.npc_sound(target, "npc_power", 0.74, None);
            self.noise(z.pos, 18., z.ally);
        }
        self.burst(z.pos + Vec3::Y * 1.05, 12, &h.color);
        let a = self.bot_mut(target);
        a.special = 1.;
        a.ability = h.cool * (0.86 + 0.22 * (z.phase.sin() * 0.5 + 0.5));
        a.spawn_protection = 0.;
    }

    pub(crate) fn update_bot_fields(&mut self, dt: f32) {
        for i in (0..self.fields.len()).rev() {
            let Some(side) = self.fields[i].bot_side else {
                continue;
            };
            let mut f = self.fields[i].clone();
            f.life -= dt;
            f.tick -= dt;
            if self.tick_technique(&mut f, dt) {
                self.store_field(i, f);
                continue;
            }
            // Primary barrels use the same 3D impact and weapon credit
            // as fruit. A thrown ability has its own arc and fragments.
            if f.primary_barrel() {
                if f.life <= 0. {
                    if let Some(actor) = self.source_actor(f.owner, side) {
                        self.bot_splash(actor, f.pos, f.damage, None, f.r, &f.color);
                        if f.splinters {
                            self.keg_splinters(actor, f.pos);
                        }
                    }
                }
                self.store_field(i, f);
                continue;
            }
            let foes = self.team_targets(!side);
            let targets_in = |this: &Game, r: f32| {
                foes.iter()
                    .copied()
                    .filter_map(|t| {
                        if !this.target_alive(t) {
                            return None;
                        }
                        if f.kind == "keg" {
                            return this.blast_distance(f.pos, r, t, side).map(|d| (t, d));
                        }
                        let distance = dist(this.target_pos(t), f.pos);
                        (distance < r
                            && visible_segment(
                                &this.world.obstacles,
                                f.pos + Vec3::Y * 0.45,
                                this.target_body(t),
                                0.015,
                            ))
                        .then_some((t, distance))
                    })
                    .collect::<Vec<_>>()
            };
            let detonate = match f.kind.as_str() {
                "mine" => f.max - f.life > 0.4 && !targets_in(self, 2.6).is_empty(),
                "keg" | "pulse" => f.life <= 0.,
                _ => false,
            };
            if detonate {
                self.emit(
                    "explosion",
                    Event {
                        pos: f.pos + Vec3::Y * 0.35,
                        r: f.r,
                        color: f.color.clone(),
                        ..Default::default()
                    },
                );
                for (t, distance) in targets_in(self, f.r) {
                    let factor = if f.kind == "pulse" {
                        1.
                    } else {
                        ballistics::blast_scale(distance, f.r)
                    };
                    self.bot_power_damage(f.owner, side, t, f.damage * factor, f.pos);
                }
                if f.kind == "keg" && self.result_left <= 0. {
                    self.split_keg(&f);
                }
                f.life = 0.;
            } else if f.tick <= 0. && !matches!(f.kind.as_str(), "mine" | "keg" | "pulse") {
                f.tick = 0.40;
                if f.kind == "heal" {
                    for a in self.team_targets(side) {
                        if self.target_alive(a)
                            && dist(self.target_pos(a), f.pos) < f.r
                            && visible_segment(
                                &self.world.obstacles,
                                f.pos + Vec3::Y * 0.45,
                                self.target_body(a),
                                0.015,
                            )
                        {
                            self.restore_by(self.source_actor(f.owner, side), a, f.damage * f.tick);
                            self.burst(self.target_body(a), 3, &f.color);
                        }
                    }
                } else if f.kind == "rain" {
                    let theta = self.rand() * std::f32::consts::TAU;
                    let r = self.rand().sqrt() * f.r * 0.8;
                    let sample = f.pos + Vec3::new(theta.sin() * r, 0., theta.cos() * r);
                    let (top, impact) = self.rain_impact(sample);
                    self.beam(top, impact, "sniper", &f.color, false);
                    self.emit(
                        "explosion",
                        Event {
                            pos: impact,
                            r: 3.,
                            color: f.color.clone(),
                            ..Default::default()
                        },
                    );
                    for &t in &foes {
                        if !self.target_alive(t) {
                            continue;
                        }
                        let body = self.target_pos(t);
                        let height = if t == Target::Player {
                            1.8
                        } else {
                            self.bot(t).d.height
                        };
                        let distance =
                            impact.distance(body + Vec3::Y * (impact.y - body.y).clamp(0., height));
                        if distance < 3.
                            && visible_segment(
                                &self.world.obstacles,
                                impact,
                                self.target_body(t),
                                0.,
                            )
                        {
                            let falloff = ballistics::blast_scale(distance, 3.);
                            self.bot_power_damage(f.owner, side, t, f.damage * falloff, impact);
                        }
                    }
                } else {
                    let onion = f.kind == "acid"
                        && self
                            .source_actor(f.owner, side)
                            .is_some_and(|a| a != Target::Player && self.bot(a).kind == "cebola");
                    for (t, _) in targets_in(self, f.r) {
                        if f.kind == "acid" && !self.acid_contact(t, &f, onion) {
                            continue;
                        }
                        self.bot_power_damage(f.owner, side, t, f.damage * f.tick, f.pos);
                        match f.kind.as_str() {
                            "peel" => self.bot_peel_hit(t),
                            // Each pulse leaves time to move at full speed.
                            "swarm" | "mist" => self.status_target(t, 0.18, 0.),
                            _ => {}
                        }
                    }
                }
            }
            self.store_field(i, f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fighter(id: &str, ally: bool, pos: Vec3) -> Enemy {
        let hero = data()
            .plants
            .iter()
            .chain(&data().fighters)
            .find(|h| h.id == id)
            .unwrap();
        Enemy {
            id: if ally { 31 } else { 41 },
            kind: id.into(),
            ally,
            bot_plant: ally,
            hero: Some(hero),
            pos,
            d: EnemyDef {
                height: 1.9,
                radius: 0.5,
                range: 17.,
                hp: 200.,
                ..Default::default()
            },
            hp: 200.,
            hp_max: 200.,
            scale: 1.,
            damage_at: -100.,
            ..Default::default()
        }
    }

    fn arena(id: &str, ally: bool, gap: f32) -> (Game, Target) {
        let mut g = Game::new(
            Config {
                mode: "equipes".into(),
                ..Default::default()
            },
            13,
        );
        g.world.obstacles.clear();
        g.fields.clear();
        g.player.pos = Vec3::X * -20.;
        let actor = fighter(id, ally, Vec3::ZERO);
        let victim = fighter(if ally { "marujo" } else { "bambu" }, !ally, Vec3::Z * gap);
        let target = if ally {
            g.allies = vec![actor];
            g.enemies = vec![victim];
            Target::Ally(0)
        } else {
            g.enemies = vec![actor];
            g.allies = vec![victim];
            Target::Enemy(0)
        };
        let awareness = g.perceive(g.bot(target), &g.team_targets(!ally), 17.);
        assert!(awareness.has_visual);
        g.bot_mut(target).awareness = awareness;
        g.time += 1.;
        (g, target)
    }

    #[test]
    fn sole_occupant_keeps_the_point_instead_of_rushing_out() {
        for id in ["ferreiro", "ninja"] {
            for mode in ["escolta", "dominio"] {
                let (mut g, actor) = arena(id, false, 6.);
                g.mode = mode.into();
                g.mission.cart.attacking = false;
                g.mission.cart.pos = Vec3::ZERO;
                g.mission.zones = vec![Zone::default()];
                let mut mate = fighter("geada", false, Vec3::X * 5.);
                mate.id = 55;
                g.enemies.push(mate);
                assert!(g.last_on_objective(g.bot(actor)));
                assert!(!g.vanguard_bot(actor), "{id} {mode}");
                g.enemies[1].pos = Vec3::X;
                assert!(g.vanguard_bot(actor), "{id} {mode} with backup");
            }
        }
    }

    #[test]
    fn sole_occupant_can_guard_without_abandoning_the_cart() {
        for (id, ally) in [("vitoria", true), ("ferreiro", false)] {
            let (mut g, actor) = arena(id, ally, 10.);
            g.mode = "escolta".into();
            g.mission.cart.attacking = ally;
            g.mission.cart.pos = Vec3::ZERO;
            g.bot_mut(actor).d.range = 3.45;
            let mut friend = fighter(
                if ally { "milho" } else { "geada" },
                ally,
                Vec3::NEG_Z * 5.5,
            );
            friend.id = 61;
            friend.hp = 110.;
            if ally {
                g.allies.push(friend)
            } else {
                g.enemies.push(friend)
            }
            let patient = if ally {
                Target::Ally(1)
            } else {
                Target::Enemy(1)
            };
            g.set_shield(actor, true);
            assert!(g.last_on_objective(g.bot(actor)));
            assert!(g.artifact_guard_goal(actor).is_none(), "{id}");
            g.bot_mut(patient).pos = Vec3::NEG_Z * 4.;
            let p = g.artifact_guard_goal(actor).unwrap();
            assert!(g.at_cart(p, g.bot(actor).d.height));
        }
    }

    #[test]
    fn lone_capture_waits_for_a_replacement_before_vanishing() {
        for id in ["pitaya", "dioneia"] {
            for mode in ["escolta", "dominio"] {
                let (mut g, actor) = arena(id, true, 6.);
                g.mode = mode.into();
                g.mission.cart.attacking = true;
                g.mission.cart.pos = Vec3::ZERO;
                g.mission.zones = vec![Zone::default()];
                g.player.pos = Vec3::X;
                g.player.spawn_protection = 0.4;
                g.maybe_bot_power(actor);
                assert!(
                    !g.bot(actor).hidden(),
                    "{mode} {id} left the objective alone"
                );
                g.player.spawn_protection = 0.;
                g.maybe_bot_power(actor);
                assert!(
                    g.bot(actor).hidden(),
                    "{mode} {id} did not flank after relief"
                );
            }
        }
    }

    #[test]
    fn lone_defender_reacts_to_an_arrival_before_the_next_score_update() {
        for ally in [true, false] {
            for mode in ["escolta", "dominio"] {
                let (mut g, actor) = arena("pitaya", ally, 6.);
                g.mode = mode.into();
                g.mission.cart.attacking = !ally;
                g.mission.cart.pos = Vec3::ZERO;
                g.mission.zones = vec![Zone {
                    owner: if ally { 1 } else { -1 },
                    ..Default::default()
                }];
                assert!(!g.last_on_objective(g.bot(actor)));
                if ally {
                    g.enemies[0].pos = Vec3::X;
                } else {
                    g.player.pos = Vec3::X;
                    g.player.spawn_protection = 0.;
                }
                assert!(g.last_on_objective(g.bot(actor)), "{mode} ally={ally}");
            }
        }
    }

    #[test]
    fn bot_orchid_uses_a_collision_checked_glide_against_close_pressure() {
        let (mut g, actor) = arena("orquidea", true, 5.);
        g.maybe_bot_power(actor);
        assert!(g.bot(actor).motion.jump.is_some());
        assert_eq!(g.bot(actor).bonus_time, ORCHID_WINDOW);
        assert!(g.bot(actor).ability > 1.);

        let (mut g, actor) = arena("orquidea", true, 5.);
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.,
            w: 20.,
            d: 20.,
            h: 4.,
            base: 2.3,
            shape: 0,
        });
        g.maybe_bot_power(actor);
        assert!(g.bot(actor).motion.jump.is_none());
        assert_eq!(g.bot(actor).bonus_time, 0.);
        assert!(g.bot(actor).ability < 1.);

        let (mut g, actor) = arena("orquidea", true, 5.);
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.,
            w: 20.,
            d: 20.,
            h: 2.3,
            base: 0.,
            shape: 0,
        });
        g.world.walkable = vec![0];
        g.bot_mut(actor).pos.y = 2.3;
        g.enemies[0].pos.y = 2.3;
        g.settle_ground_bots(1. / 45.);
        assert!(g.bot(actor).grounded());
        g.bot_mut(actor).awareness = g.perceive(g.bot(actor), &[Target::Enemy(0)], 17.);
        g.time += 1.;
        g.maybe_bot_power(actor);
        assert!(g.bot(actor).motion.jump.is_some());
        for _ in 0..125 {
            g.travel(actor, Vec3::ZERO, 0., false, 1. / 45.);
            g.settle_ground_bots(1. / 45.);
        }
        assert_eq!(g.bot(actor).pos.y, 2.3);
        assert!(g.bot(actor).grounded());
    }

    #[test]
    fn sole_spitter_keeps_the_cart_until_another_escort_arrives() {
        let (mut g, actor) = arena("cuspidor", false, 4.5);
        g.mode = "escolta".into();
        g.mission.cart.pos = Vec3::ZERO;
        g.mission.cart.attacking = false;
        assert!(g.last_escort(g.bot(actor)));
        assert!(!g.vanguard_bot(actor));
        let mut mate = fighter("geada", false, Vec3::X);
        mate.id = 55;
        g.enemies.push(mate);
        assert!(g.vanguard_bot(actor));
    }

    #[test]
    fn sole_spitter_can_leave_an_uncontested_defense() {
        let (mut g, actor) = arena("cuspidor", false, 4.5);
        g.mode = "escolta".into();
        g.mission.cart.pos = Vec3::ZERO;
        g.mission.cart.attacking = true;
        assert!(g.last_escort(g.bot(actor)));
        assert!(g.vanguard_bot(actor));
    }

    #[test]
    fn sole_spitter_can_slide_back_across_the_cart() {
        let (mut g, actor) = arena("cuspidor", false, 4.5);
        g.mode = "escolta".into();
        g.mission.cart.pos = Vec3::NEG_Z * 2.;
        g.mission.cart.attacking = false;
        assert!(g.last_escort(g.bot(actor)));
        assert!(g.vanguard_bot(actor));
        for _ in 0..25 {
            g.tick_vanguard(1. / 45.);
        }
        assert!(g.bot(actor).pos.z < -4.);
        assert!(g.last_escort(g.bot(actor)));
    }

    #[test]
    fn escort_diver_checks_melee_reach_after_the_pull() {
        for (id, gap, hp, cast) in [
            ("vitoria", 6., 200., false),
            ("dioneia", 6., 200., true),
            ("vitoria", 8., 200., true),
            ("vitoria", 6., 20., false),
            ("bambu", 6., 200., true),
        ] {
            let (mut g, actor) = arena("mergulhador", false, gap);
            g.mode = "escolta".into();
            g.mission.cart.pos = Vec3::ZERO;
            g.allies[0] = fighter(id, true, Vec3::Z * gap);
            g.allies[0].hp = hp;
            g.maybe_bot_power(actor);
            assert_eq!(g.allies[0].hp < hp, cast, "{id} at {gap}");
        }
    }

    #[test]
    fn escort_diver_waits_for_relief_before_towing_away() {
        let (mut g, actor) = arena("mergulhador", false, 5.);
        g.mode = "escolta".into();
        g.mission.cart.pos = Vec3::ZERO;
        g.mission.cart.attacking = false;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -8.,
            w: 8.,
            d: 0.5,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        let threat = g.allies[0].pos;
        assert!(g.bot_cable(actor, threat).is_none());
        let mut relief = fighter("geada", false, Vec3::X * 2.);
        relief.id = 55;
        g.enemies.push(relief);
        assert!(g.bot_cable(actor, threat).is_some());
    }

    #[test]
    fn bot_mergulhador_anchors_to_a_wall_to_escape_short_range() {
        let (mut g, actor) = arena("mergulhador", false, 5.);
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -8.,
            w: 8.,
            d: 0.5,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        let before = g.allies[0].hp;
        g.maybe_bot_power(actor);
        let end = g.bot(actor).tow_target.unwrap();
        assert!(end.z < -2.5);
        assert_eq!(g.bot(actor).tow_left, TOW_SECONDS);
        assert_eq!(g.allies[0].hp, before);
        let expected = g.bot(actor).tide.step(Vec3::ZERO, TOW_SECONDS, 0.05);
        g.update_teams(0.05);
        let moved = g.bot(actor).pos;
        assert!(moved.z < 0. && moved.x.abs() > 0.10 && moved.distance(expected) < 0.02,
            "first curved step {moved:?}, expected {expected:?}");
        assert!(g.bot(actor).tow_left < TOW_SECONDS);
        for _ in 0..27 {
            if g.bot(actor).tow_target.is_none() { break; }
            assert!(g.advance_tow(actor, 1. / 45.));
        }
        assert!(g.bot(actor).tow_target.is_none());
        assert!(g.bot(actor).pos.distance(end) < 0.13);
    }

    #[test]
    fn bot_roqueiro_rescues_its_wounded_team_without_buffing_the_opponent() {
        let (mut g, actor) = arena("roqueiro", false, 10.);
        let mut mate = fighter("ferreiro", false, Vec3::X * 3.);
        mate.id += 1;
        mate.hp = 50.;
        g.enemies.push(mate);
        g.enemies[0].hp = 165.;
        g.allies[0].hp = 70.;
        g.maybe_bot_power(actor);
        assert_eq!(g.enemies[0].hp, 165.);
        assert!(g.enemies[1].speed_up > 0.);
        assert_eq!(g.allies[0].speed_up, 0.);
        g.tick_vanguard(1. / 45.);
        assert_eq!(g.enemies[0].hp, 189.);
        assert_eq!(g.enemies[1].hp, 74.);
        assert_eq!(g.allies[0].hp, 70.);
        assert_eq!(g.enemies[0].speed_up, 0.);
        assert_eq!(g.enemies[1].speed_up, 0.);
    }

    #[test]
    fn practical_area_power_answers_a_capture_but_respects_cover() {
        for (id, ally) in [
            ("geada", false),
            ("maracuja", true),
            ("bananeira", true),
            ("bomba", false),
        ] {
            for blocked in [true, false] {
                let (mut g, actor) = arena(id, ally, 13.);
                g.mode = "dominio".into();
                g.mission.zones = vec![Zone {
                    pos: Vec3::Z * 13.,
                    ..Default::default()
                }];
                if blocked {
                    g.world.obstacles.push(Obstacle {
                        x: 0.,
                        z: 10.,
                        w: 4.,
                        d: 0.4,
                        h: 1.,
                        base: 0.,
                        shape: 0,
                    });
                }
                g.maybe_bot_power(actor);
                assert_eq!(!g.fields.is_empty(), !blocked, "{id} blocked={blocked}");
            }
        }
    }

    #[test]
    fn bot_fields_warn_before_damage_and_do_not_repeat_the_lock() {
        for (kind, field, limit, shield) in
            [("geada", "hail", 0.5, 42.), ("maracuja", "pollen", 0.9, 0.)]
        {
            for friendly in [true, false] {
                let (mut g, actor) = arena(kind, friendly, 7.);
                let victim = if friendly {
                    Target::Enemy(0)
                } else {
                    Target::Ally(0)
                };
                let hp = g.bot(victim).hp;
                g.maybe_bot_power(actor);
                assert_eq!(g.fields[0].kind, field);
                assert!(g.escape_field(g.bot(victim)).is_none());
                g.time += 0.35;
                g.update_bot_fields(0.35);
                assert!(g.escape_field(g.bot(victim)).is_some());
                assert_eq!(g.bot(victim).hp, hp);
                assert_eq!(g.bot(victim).frozen, 0.);
                g.time += 0.17;
                g.update_bot_fields(0.17);
                assert!(g.bot(victim).hp < hp);
                assert!(g.bot(victim).frozen > 0. && g.bot(victim).frozen <= limit);
                assert_eq!(g.bot(actor).shield, shield);
                g.bot_mut(victim).frozen = 0.;
                g.bot_mut(actor).shield = 0.;
                for _ in 0..14 {
                    g.time += 0.35;
                    g.update_bot_fields(0.35);
                    assert_eq!(g.bot(victim).frozen, 0.);
                    assert_eq!(g.bot(actor).shield, 0.);
                }
            }
        }
    }

    #[test]
    fn acid_occupants_must_be_on_the_same_floor_and_outside_spawn() {
        for npc in [true, false] {
            for safe in [false, true] {
                let (mut g, _) = arena("cebola", true, 6.);
                let pos = if safe {
                    g.base(false).unwrap().center()
                } else {
                    g.enemies[0].pos
                };
                g.enemies[0].pos = pos + if safe { Vec3::ZERO } else { Vec3::Y * 1.5 };
                g.enemies[0].shield = 24.;
                g.field("acid", pos, 3., 1.65, "#c08cff", 12., 0);
                let field = g.fields.last_mut().unwrap();
                field.life -= 0.4;
                if npc {
                    field.owner = g.allies[0].id;
                    field.bot_side = Some(true);
                    g.update_bot_fields(0.01);
                } else {
                    g.update_fields(0.01);
                }
                let victim = &g.enemies[0];
                assert_eq!(victim.shield, 24., "npc={npc} safe={safe}");
                assert_eq!(victim.conditions.acid_until, 0.);
                if !safe {
                    assert!(!g.hazard_at(victim.pos, victim.d.radius, false));
                    assert!(g.escape_field(victim).is_none());
                }
            }
        }
    }

    #[test]
    fn acid_occupants_share_one_timer_with_player_shots_and_can_take_cover() {
        for bot_first in [false, true] {
            let (mut g, actor) = arena("cebola", true, 6.);
            let victim = Target::Enemy(0);
            let hp = g.bot(victim).hp;
            let pool = g.target_pos(victim);
            g.field("acid", pool, 3., 1.65, "#c08cff", 12., 0);
            g.bot_field(&g.bot(actor).clone(), "acid", pool, 3., 1.65, 5., "#c08cff");
            if bot_first {
                g.update_bot_fields(0.01);
            } else {
                g.update_fields(0.01);
            }
            let after = g.bot(victim).hp;
            assert!(after < hp);
            if bot_first {
                g.update_fields(0.01);
            } else {
                g.update_bot_fields(0.01);
            }
            assert_eq!(after, g.bot(victim).hp);
            g.bot_mut(victim).pos.x += 2.;
            g.world.obstacles.push(Obstacle {
                x: 1.,
                z: pool.z,
                w: 0.4,
                d: 4.,
                h: 3.,
                base: 0.,
                shape: 0,
            });
            g.time += 0.5;
            g.update_bot_fields(0.5);
            assert_eq!(after, g.bot(victim).hp);
        }
    }

    #[test]
    fn bot_fields_use_terrace_height_and_rain_impacts_its_top() {
        let (mut g, actor) = arena("geada", false, 7.);
        let deck = Obstacle {
            x: 0.,
            z: 3.5,
            w: 30.,
            d: 30.,
            h: 2.3,
            base: 0.,
            shape: 0,
        };
        g.world.obstacles.push(deck);
        g.world.walkable = vec![0];
        g.bot_mut(actor).pos.y = 2.3;
        g.allies[0].pos.y = 2.3;
        g.bot_mut(actor).awareness = g.perceive(g.bot(actor), &[Target::Ally(0)], 17.);
        g.time += 1.;
        g.maybe_bot_power(actor);
        assert_eq!(g.fields[0].pos.y, 2.3);
        assert_eq!(g.fields[0].kind, "hail");

        // A roof has the same physical height as a terrace but leaves room
        // underneath. Rain must burst on top, not strike someone downstairs.
        g.fields.clear();
        g.world.obstacles[0].base = 2.;
        g.world.walkable.clear();
        g.allies[0].pos.y = 0.;
        let below = g.allies[0].hp;
        let z = g.bot(actor).clone();
        g.bot_field(&z, "rain", Vec3::new(0., 2.3, 7.), 4., 2.8, 30., "#ffffff");
        assert_eq!(g.fields[0].pos.y, 2.3);
        g.events.clear();
        g.update_bot_fields(0.01);
        assert!(g
            .events
            .iter()
            .any(|e| e.kind == "explosion" && (e.pos.y - 2.325).abs() < 0.015));
        assert_eq!(g.allies[0].hp, below);
    }

    #[test]
    fn fields_reach_a_visible_escort_beyond_the_cart_without_crossing_cover() {
        for id in ["geada", "bomba"] {
            let (mut g, actor) = arena(id, false, 7.);
            g.mode = "escolta".into();
            g.mission.cart.pos = Vec3::Z * 5.6;
            g.world.obstacles.push(g.mission.cart.body());
            let victim = Target::Ally(0);
            let from = Game::observer_eye(g.bot(actor));
            let floor = g.target_pos(victim);
            assert!(g.sees(g.bot(actor), victim, 17.));
            assert!(!visible_segment(&g.world.obstacles, from, floor + Vec3::Y * 0.36, 0.015));
            g.maybe_bot_power(actor);
            assert_eq!(g.fields.len(), 1, "{id}");
            let field = &g.fields[0];
            assert!(dist(field.pos, floor) < field.r);
            if id == "bomba" {
                assert!(field.keg_apex.is_some());
                assert_eq!(field.keg_apex, g.keg_arc(from, field.pos));
                assert!(g.blast_distance(field.pos, field.r, victim, false).is_some());
            } else {
                assert!(visible_segment(&g.world.obstacles, from, field.pos + Vec3::Y * 0.36, 0.015));
                assert!(visible_segment(
                    &g.world.obstacles,
                    field.pos + Vec3::Y * 0.42,
                    g.target_body(victim),
                    0.015,
                ));
            }

            // A past sighting behind a tall wall cannot justify a fresh cast.
            g.fields.clear();
            g.bot_mut(actor).ability = 0.;
            g.world.obstacles[0].h = 5.;
            g.maybe_bot_power(actor);
            assert!(g.fields.is_empty(), "{id}");
        }
    }

    #[test]
    fn practical_area_power_alternates_when_the_capture_is_sheltered() {
        for (id, base, height) in [("geada", 0., 1.), ("melancia", 3., 3.4)] {
            let (mut g, actor) = arena(id, false, 13.);
            g.mode = "dominio".into();
            g.mission.zones = vec![Zone {
                pos: Vec3::Z * 13.,
                ..Default::default()
            }];
            g.world.obstacles.push(Obstacle {
                x: 0.,
                z: if base > 0. { 13. } else { 10. },
                w: 4.,
                d: 1.,
                h: height,
                base,
                shape: 0,
            });
            let side = Vec3::new(4., 0., 6.);
            let mut other = fighter("cacau", true, side);
            other.id = 52;
            g.allies.push(other);
            g.maybe_bot_power(actor);
            assert!(!g.fields.is_empty(), "{id}");
            assert!(dist(g.fields[0].pos, side) < 0.1);
        }
    }

    #[test]
    fn practical_support_boosts_a_visible_ally_under_fire_without_seeing_the_attacker() {
        let (mut g, actor) = arena("roqueiro", false, 13.);
        g.allies.clear();
        let mut mate = fighter("ferreiro", false, Vec3::Z * 6.);
        mate.id = 51;
        g.enemies.push(mate);
        g.maybe_bot_power(actor);
        assert_eq!(g.enemies[1].speed_up, 0.);
        g.enemies[1].damage_at = g.time;
        g.bot_mut(actor).ability = 0.;
        g.maybe_bot_power(actor);
        assert!(g.enemies[1].speed_up > 0.);
    }

    #[test]
    fn surge_from_a_field_goes_to_the_caster_after_real_damage() {
        for ally in [true, false] {
            let (mut g, actor) = arena("pimenta", ally, 3.);
            let victim = if ally {
                Target::Enemy(0)
            } else {
                Target::Ally(0)
            };
            let z = g.bot(actor).clone();
            g.bot_field(&z, "fire", z.pos, 5., 5., 20., "#ffff00");
            g.bot_mut(victim).spawn_protection = 1.;
            g.update_bot_fields(0.01);
            assert_eq!(g.bot(actor).surge.charge, 0.);
            g.bot_mut(victim).spawn_protection = 0.;
            g.update_bot_fields(0.41);
            assert!(g.bot(actor).surge.charge > 0.);
            assert_eq!(g.player.surge.charge, 0.);
            assert_eq!(g.bot(victim).surge.charge, 0.);
        }
    }

    #[test]
    fn rain_and_mortar_check_the_roof_while_wire_traps_use_the_floor() {
        {
            let (mut g, actor) = arena("melancia", true, 6.);
            g.world.obstacles.push(Obstacle {
                x: 0.,
                z: 6.,
                w: 10.,
                d: 10.,
                h: 3.7,
                base: 3.,
                shape: 0,
            });
            g.maybe_bot_power(actor);
            assert!(g.fields.is_empty(), "Melô gastou a chuva debaixo do teto");
        }
        let (mut g, actor) = arena("arqueiro", false, 15.);
        g.world.obstacles.push(Obstacle {
            x: 0., z: 6., w: 10., d: 10., h: 3.7, base: 3., shape: 0,
        });
        g.maybe_bot_power(actor);
        assert!(g.fields.is_empty());
        assert_eq!(g.artifacts.wires.len(), 1);
        assert!(g.artifacts.wires[0].ends.iter().all(|p| p.z > 3. && p.z < 9. && p.y < 1.));
    }

    #[test]
    fn bot_mortar_reaches_a_visible_group_outside_the_primary_range() {
        let (mut g, actor) = arena("melancia", true, 12.);
        g.enemies[0].pos.z = 18.5;
        let mut extra = fighter("ferreiro", false, Vec3::new(1.5, 0., 18.5));
        extra.id = 38;
        g.enemies.push(extra);
        g.bot_mut(actor).awareness = g.perceive(g.bot(actor), &g.team_targets(false), 23.);
        g.time += 1.; // Allow the reaction time after changing the sensed targets.
        g.maybe_bot_power(actor);
        let hits: Vec<_> = g.fields.iter().filter(|f| f.kind == "mortar").collect();
        assert_eq!(hits.len(), 6);
        assert!(hits[0].pos.z > 18.);
    }

    #[test]
    fn bananeira_aims_peels_at_a_tactical_target() {
        let (mut g, actor) = arena("bananeira", true, 7.5);
        g.maybe_bot_power(actor);
        assert!(g.fields.is_empty(), "isolated opponent out of close range");

        let bot = g.bot_mut(actor);
        bot.tactic = Tactic::Retreat;
        bot.ability = 0.;
        bot.awareness.has_visual = false;
        g.maybe_bot_power(actor);
        assert!(g.fields.is_empty(), "aim is still unconfirmed");

        let bot = g.bot_mut(actor);
        bot.ability = 0.;
        bot.awareness.has_visual = true;
        g.maybe_bot_power(actor);
        let f = &g.fields[0];
        assert_eq!(f.kind, "peel");
        assert_eq!(f.pos, g.enemies[0].pos);
        assert_eq!(f.bot_side, Some(true));
        g.enemies[0].moving = 1.;
        let before = g.enemies[0].hp;
        g.update_bot_fields(0.2);
        assert_eq!(g.enemies[0].hp, before);
        g.update_bot_fields(0.2);
        assert!(g.enemies[0].hp < before);
        assert!(g.enemies[0].frozen > 0.);
        assert_eq!(g.allies[0].hp, g.allies[0].hp_max);

        // The next pulse arrives after the slip, during the stun immunity.
        g.time += 0.41;
        g.enemies[0].frozen = 0.;
        g.update_bot_fields(0.41);
        assert_eq!(g.enemies[0].frozen, 0.);
    }

    #[test]
    fn hive_waits_for_an_actual_light_shot_before_retaliating() {
        let (mut g, actor) = arena("apicultor", false, 4.5);
        g.enemies[0].hp = 100.;
        g.maybe_bot_power(actor);
        assert_eq!(g.vanguard.hives.len(), 1);
        let before = g.allies[0].hp;
        g.tick_vanguard(0.2);
        assert_eq!(g.allies[0].hp, before);
        assert_eq!(g.allies[0].slow, 0.);
        let at = g.allies[0].pos;
        let attacker = Some(g.allies[0].id);
        assert!(!g.catch_round(actor, attacker, at, "melancia"));
        assert!(g.catch_round(actor, attacker, at, "milho"));
        assert!(!g.catch_round(actor, attacker, at, "milho"));
        assert_eq!(g.allies[0].hp, before);
    }

    #[test]
    fn spitter_moves_before_its_sludge_can_hurt_anyone() {
        let (mut g, actor) = arena("cuspidor", false, 4.5);
        g.enemies[0].hp = 80.;
        let hp = g.allies[0].hp;
        g.maybe_bot_power(actor);
        assert_eq!(g.vanguard.sludges.len(), 1);
        assert!(g.vanguard_locked(g.enemies[0].id));
        assert_eq!(g.enemies[0].hp, 80.);
        g.allies[0].pos = Vec3::Z * 12.;
        for _ in 0..35 { g.tick_vanguard(1. / 45.); }
        assert!(dist(g.enemies[0].pos, Vec3::ZERO)>0.4);
        assert_eq!(g.allies[0].hp, hp);
        assert_eq!(g.allies[0].slow, 0.);
    }

    #[test]
    fn cebola_layers_take_real_damage_and_do_not_protect_the_opponent() {
        let (mut g, actor) = arena("cebola", true, 4.5);
        g.maybe_bot_power(actor);
        assert_eq!(g.orchard.guards[0].layers, 2);
        assert_eq!(g.orchard_absorb(Target::Enemy(0), 20.), 20.);
        let old = g.bot(actor).hp;
        g.bot_damage(actor, 20., g.enemies[0].pos, false);
        assert!(g.bot(actor).hp < old && g.bot(actor).hp > old - 20.);
        assert_eq!(g.orchard.guards[0].layers, 1);
    }

    #[test]
    fn bomba_special_waits_for_primary_preparation_and_recovery() {
        let (mut g, actor) = arena("bomba", false, 5.);
        for (wind, attack) in [(0.1, 0.), (0., 0.5)] {
            let a = g.bot_mut(actor);
            a.wind = wind;
            a.attack = attack;
            a.cd = 0.2;
            g.maybe_bot_power(actor);
            let a = g.bot(actor);
            assert!(g.fields.is_empty());
            assert_eq!(a.ability, 0.);
            assert_eq!(a.cd, 0.2);
            assert_eq!(a.wind, wind);
            assert_eq!(a.attack, attack);
        }
        g.bot_mut(actor).attack = 0.;
        let a = g.bot(actor);
        let origin = a.pos + Vec3::Y * (a.d.height * 0.81);
        g.maybe_bot_power(actor);
        assert_eq!(g.bot(actor).cd, KEG_RELEASE + 0.42);
        assert_eq!(g.fields.len(), 1);
        assert_eq!(g.fields[0].thrown, Some(origin));
        assert_eq!(g.fields[0].life, 1.4);
    }

    #[test]
    fn thrown_bot_keg_uses_the_body_edge_and_height() {
        let (mut g, actor) = arena("bomba", false, 5.);
        g.maybe_bot_power(actor);
        let f = &g.fields[0];
        assert_eq!(f.r, 3.8);
        let center = f.pos;
        let edge = center + Vec3::X * (f.r + g.allies[0].d.radius);
        g.allies[0].pos = edge - Vec3::X * 0.05;
        let mut outside = g.allies[0].clone();
        outside.id = g.id();
        outside.pos = edge + Vec3::X * 0.05;
        g.allies.push(outside);
        let mut above = g.allies[0].clone();
        above.id = g.id();
        above.pos = center + Vec3::Y * 5.;
        g.allies.push(above);
        g.update_bot_fields(1.41);
        assert!(g.allies[0].hp < 200.);
        assert_eq!(g.allies[1].hp, 200.);
        assert_eq!(g.allies[2].hp, 200.);
    }

    #[test]
    fn escort_engineer_finishes_the_committed_shot_before_switching() {
        for (rifle, gap, style) in [(false, 8.5, "scatter"), (true, 5., "sniper")] {
            let (mut g, actor) = arena("maquinista", false, gap);
            g.mode = "escolta".into();
            g.mission.cart.countdown = 2.;
            let foe = Target::Ally(0);
            g.bot_mut(foe).frozen = 1.;
            let aim = g.target_body(foe);
            let bot = g.bot_mut(actor);
            bot.set_equipment(rifle);
            bot.wind = 0.03;
            bot.cd = 0.;
            bot.shot_target = Some(foe);
            bot.last_aim = aim;
            bot.repath = 1.;
            bot.plan = Some(Vec3::ZERO);
            g.maybe_bot_power(actor);
            assert_eq!(g.bot(actor).shot_target, Some(foe));
            assert_eq!(g.bot(actor).wind, 0.03);
            assert_eq!(g.bot(actor).ability, 0.);
            g.update_teams(0.04);
            assert!(g
                .events
                .iter()
                .any(|e| e.kind == "beam" && e.style == style));
            assert_eq!(g.bot(actor).form, u8::from(!rifle));
            assert!(g.bot(actor).ability > 0.);
        }

        let (mut g, actor) = arena("maquinista", false, 8.5);
        g.bot_mut(actor).wind = 0.03;
        g.maybe_bot_power(actor);
        assert_eq!(g.bot(actor).form, 1, "equipes");
    }

    #[test]
    fn bomba_warning_allows_time_to_leave_the_barrel() {
        let (mut g, actor) = arena("bomba", false, 5.);
        g.maybe_bot_power(actor);
        let f = &g.fields[0];
        assert_eq!(f.kind, "keg");
        assert_eq!(f.damage, 74.);
        assert_eq!(f.life, 1.4);
        let before = g.allies[0].hp;
        g.update_bot_fields(1.39);
        assert_eq!(g.allies[0].hp, before);
        g.allies[0].pos = Vec3::Z * 12.;
        g.player.pos = Vec3::Z * 5.;
        g.player.spawn_protection = 0.;
        g.player.invulnerable = 0.;
        let player_hp = g.player.hp;
        g.update_bot_fields(0.02);
        assert_eq!(g.fields.len(), 3);
        assert!(g.fields.iter().all(|f| f.kind == "shard"
            && f.bot_side == Some(false)
            && f.owner == g.actor_id(actor)
            && f.life > 0.8));
        assert_eq!(g.allies[0].hp, before);
        assert!(g.player.hp < player_hp);
        for _ in 0..100 {
            g.update_bot_fields(1. / 60.);
        }
        assert!(g.fields.is_empty());
        assert_eq!(g.allies[0].hp, before);
    }

    #[test]
    fn bot_keg_retains_its_validated_arc_during_windup() {
        let (mut g, actor) = arena("bomba", false, 5.);
        g.maybe_bot_power(actor);
        let barrel = g.fields[0].clone();
        let from = barrel.thrown.unwrap();
        let apex = barrel.keg_apex.unwrap();
        assert_eq!(g.keg_arc(from, barrel.pos), Some(apex));

        g.deploy(Defense::new(
            DefenseKind::Wall,
            barrel.pos - Vec3::Z,
            0.,
            true,
            42,
        ));
        assert!(g.keg_arc(from, barrel.pos).is_none());
        g.update_bot_fields(KEG_RELEASE);
        assert_eq!(g.fields[0].thrown, Some(from));
        assert_eq!(g.fields[0].keg_apex, Some(apex));
        g.update_bot_fields(barrel.max);
        assert!(g.fields.len() <= 3);
        assert!(g
            .fields
            .iter()
            .all(|f| f.kind == "shard" && f.owner == barrel.owner));
        assert!(g
            .events
            .iter()
            .any(|e| e.kind == "explosion" && e.pos == barrel.pos + Vec3::Y * 0.35));
    }
}
