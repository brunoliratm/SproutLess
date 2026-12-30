use super::*;

const RALLY_HEAL: f32 = 24.;
const ACCENT_HEAL: f32 = 20.;
const HIVE_RANGE: f32 = 14.;
const SWARM_SPEED: f32 = 16.;
const SWARM_LIFE: f32 = 1.55;

impl Game {
    fn boost_remaining(&self, a: Target) -> f32 {
        if a == Target::Player {
            self.player.team_boost
        } else {
            self.bot(a).speed_up
        }
    }

    pub(crate) fn start_rhythm(&mut self, a: Target) {
        let owner = self.actor_id(a);
        let friendly = self.target_friendly(a);
        self.vanguard.rhythms.retain(|r| r.owner != owner);
        let mut recipients = vec![];
        for target in self.friends_in_area(a, RALLY_RADIUS) {
            if self.boost_remaining(target) < RALLY_TIME {
                self.speed_target(a, target, RALLY_TIME);
                recipients.push(self.actor_id(target));
            }
        }
        self.vanguard.rhythms.push(Rhythm {
            owner,
            friendly,
            age: 0.,
            beat: 0,
            charged: false,
            recipients,
        });
    }

    fn remove_rhythm_boost(&mut self, r: &Rhythm) {
        for &id in &r.recipients {
            let Some(t) = owns(self, id, r.friendly) else {
                continue;
            };
            let author = if id == r.owner { None } else { Some(r.owner) };
            // The speed can have been replaced by another, longer effect.
            // A conversion consumes only the grant this Riff still owns.
            if t == Target::Player {
                if self.player.boost_owner == author {
                    self.player.team_boost = 0.;
                    self.player.boost_owner = None;
                }
            } else {
                let z = self.bot_mut(t);
                if z.boost_owner == author {
                    z.speed_up = 0.;
                    z.boost_owner = None;
                }
            }
        }
    }

    pub(crate) fn end_rhythm(&mut self, owner: u64) {
        let Some(i) = self.vanguard.rhythms.iter().position(|r| r.owner == owner) else {
            return;
        };
        let r = self.vanguard.rhythms.remove(i);
        self.remove_rhythm_boost(&r);
        let Some(a) = owns(self, owner, r.friendly) else {
            return;
        };
        let amount = RALLY_HEAL + if r.charged { ACCENT_HEAL } else { 0. };
        let mut recipients = vec![];
        for friend in self.friends_in_area(a, RALLY_RADIUS) {
            if self.restore_by(Some(a), friend, amount) > 0. {
                recipients.push(self.actor_id(friend));
                self.burst(self.target_body(friend), 6, "#91ffae");
            }
        }
        self.vanguard.cures.push(RhythmCure {
            owner,
            friendly: r.friendly,
            center: self.target_pos(a),
            charged: r.charged,
            age: 0.,
            recipients,
        });
        if a == Target::Player {
            self.sound("heal", 0.88);
        }
    }

    pub(crate) fn vanguard_chord(&mut self, a: Target, accent: bool, hit: bool) {
        let owner = self.actor_id(a);
        if let Some(r) = self.vanguard.rhythms.iter_mut().find(|r| r.owner == owner) {
            if accent {
                if hit {
                    r.charged = true;
                    r.beat = 3;
                } else if !r.charged {
                    r.beat = 0;
                }
            } else if !r.charged {
                r.beat = (r.beat + 1).min(2);
            }
        }
    }

    fn rhythm_need(&self, a: Target, amount: f32) -> (bool, f32) {
        let mut total = 0.;
        let mut emergency = false;
        for t in self.friends_in_area(a, RALLY_RADIUS) {
            let (hp, max) = self.target_health(t);
            let help = (max - hp).clamp(0., amount);
            total += help;
            emergency |= hp < max * 0.42 && help >= RALLY_HEAL;
        }
        (emergency, total)
    }

    /// A rocker can reposition for a recovery while the first rhythm is
    /// still running, even though its initial ability is on cooldown.
    pub(crate) fn vanguard_rhythm_aid(&self, a: Target) -> Option<(bool, f32)> {
        let z = self.bot(a);
        let heal = z.ability <= 1. || self.vanguard.rhythms.iter().any(|r| r.owner == z.id);
        let shield = if z.surge.charge >= 100. { 10. } else { 0. };
        (heal || shield > 0.).then_some((heal, shield))
    }

    pub(super) fn tick_rhythm(&mut self, dt: f32) {
        let active = std::mem::take(&mut self.vanguard.rhythms);
        let mut recover = vec![];
        for mut r in active {
            r.age += dt;
            let caster = owns(self, r.owner, r.friendly);
            if r.age >= RALLY_TIME || caster.is_none() {
                self.remove_rhythm_boost(&r);
                continue;
            }
            let a = caster.unwrap();
            if a != Target::Player && !self.is_human_id(r.owner) {
                let amount = RALLY_HEAL + if r.charged { ACCENT_HEAL } else { 0. };
                let (emergency, total) = self.rhythm_need(a, amount);
                if emergency || total >= 40. || r.age > RALLY_TIME - 0.35 && total >= 18. {
                    recover.push(r.owner);
                }
            }
            self.vanguard.rhythms.push(r);
        }
        for id in recover {
            self.end_rhythm(id)
        }
    }

    pub(super) fn bot_rhythm(&mut self, a: Target) -> bool {
        let z = self.bot(a);
        let owner = z.id;
        if self.vanguard.rhythms.iter().any(|r| r.owner == owner) {
            return false;
        }
        let danger = self
            .team_targets(!z.ally)
            .into_iter()
            .any(|foe| self.exposed_target(foe) && self.sees(z, foe, 13.));
        let entering = self
            .friends_in_area(a, RALLY_RADIUS)
            .into_iter()
            .any(|t| t != a && (self.on_objective(t) || self.recently_hurt(t, 1.8)));
        let (emergency, total) = self.rhythm_need(a, RALLY_HEAL);
        if danger || entering || emergency || total >= 40. || z.hp < z.hp_max * 0.72 {
            self.start_rhythm(a);
            true
        } else {
            false
        }
    }

    fn hive_available(&self, target: Target) -> bool {
        let id = self.actor_id(target);
        !self.vanguard.hives.iter().any(|h| h.recipient == id)
    }

    pub(super) fn hive_aim(&self) -> Target {
        let eye = self.eye();
        let dir = self.forward();
        self.team_targets(true)
            .into_iter()
            .filter(|&t| t != Target::Player && self.target_alive(t) && self.hive_available(t))
            .filter_map(|t| {
                let delta = self.target_body(t) - eye;
                let distance = delta.length();
                let alignment = delta.normalize_or_zero().dot(dir);
                (distance <= HIVE_RANGE
                    && alignment >= 0.89
                    && clear(self, eye, self.target_body(t)))
                .then_some((t, (1. - alignment) * 20. + distance * 0.025))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(Target::Player, |(t, _)| t)
    }

    pub(super) fn hive_preview(&self) -> PowerPreview {
        let target = self.hive_aim();
        let center = self.target_body(target);
        let mut p = PowerPreview::new(center, 0.60, HIVE_TIME, "favo", target == Target::Player);
        if target != Target::Player {
            p.paths.push(vec![self.eye(), center]);
        }
        if !self.hive_available(target) {
            p = p.invalid("O alvo já tem uma proteção de favo.");
        }
        p
    }

    pub(super) fn attach_hive(&mut self, caster: Target, target: Target) {
        if !self.target_alive(target) || !self.hive_available(target) {
            return;
        }
        let owner = self.actor_id(caster);
        let recipient = self.actor_id(target);
        let friendly = self.target_friendly(caster);
        if self.target_friendly(target) != friendly {
            return;
        }
        self.vanguard.hives.retain(|h| h.owner != owner);
        self.vanguard.hives.push(Hive {
            owner,
            friendly,
            recipient,
            age: 0.,
        });
    }

    pub(super) fn bot_hive(&mut self, a: Target) -> bool {
        let z = self.bot(a);
        let owner = z.id;
        if self.vanguard.hives.iter().any(|h| h.owner == owner) {
            return false;
        }
        let threat = self
            .team_targets(!z.ally)
            .into_iter()
            .any(|t| self.exposed_target(t) && self.sees(z, t, 15.));
        let candidate = self
            .friends_in_area(a, HIVE_RANGE)
            .into_iter()
            .filter(|&t| t != a && self.hive_available(t) && self.exposed_target(t))
            // Holding an uncontested position is not a reason to spend
            // the hive. Prefer the objective once there is an actual threat.
            .filter(|&t| threat || self.recently_hurt(t, 1.8))
            .max_by(|&a, &b| {
                let score = |t| {
                    f32::from(self.on_objective(t)) * 2.
                        + f32::from(self.recently_hurt(t, 1.8)) * 1.2
                        + self.aid_priority(t, false, 48.)
                };
                score(a).total_cmp(&score(b))
            });
        if let Some(target) = candidate {
            self.attach_hive(a, target);
            true
        } else if self.hive_available(a) && (threat || self.recently_hurt(a, 1.8)) {
            self.attach_hive(a, a);
            true
        } else {
            false
        }
    }

    /// Called only by the primary shot resolver, before damage. A single
    /// favo is consumed; explosions, heavy shots and non-weapon damage do
    /// not invoke this path. Identity survives the LAN perspective switch.
    pub(crate) fn vanguard_intercept(
        &mut self,
        victim: Target,
        attacker: Option<u64>,
        from: Vec3,
        light: bool,
    ) -> bool {
        if !light || self.protected(victim) || !self.target_alive(victim) {
            return false;
        }
        let id = self.actor_id(victim);
        let side = self.target_friendly(victim);
        let Some(i) = self
            .vanguard
            .hives
            .iter()
            .position(|h| h.recipient == id && h.friendly == side)
        else {
            return false;
        };
        if attacker
            .and_then(|id| live(self, id))
            .is_some_and(|a| self.target_friendly(a) == side)
        {
            return false;
        }
        let hive = self.vanguard.hives.remove(i);
        let at = self.target_body(victim);
        let origin = at + (from - at).normalize_or_zero() * 0.42;
        let target = attacker.filter(|&id| {
            live(self, id).is_some_and(|a| {
                self.target_friendly(a) != side
                    && self.exposed_target(a)
                    && clear(self, origin, self.target_body(a))
            })
        });
        self.vanguard.swarms.push(Swarm {
            owner: hive.owner,
            friendly: side,
            target,
            origin,
            pos: origin,
            age: 0.,
            fade: if target.is_none() { 0.001 } else { 0. },
        });
        self.burst(origin, 7, "#ffd68b");
        true
    }

    pub(super) fn tick_hives(&mut self, dt: f32) {
        let mut hives = std::mem::take(&mut self.vanguard.hives);
        hives.retain_mut(|h| {
            h.age += dt;
            h.age < HIVE_TIME && owns(self, h.recipient, h.friendly).is_some()
        });
        self.vanguard.hives = hives;
        let active = std::mem::take(&mut self.vanguard.swarms);
        for mut s in active {
            s.age += dt;
            if s.fade > 0. {
                s.fade += dt;
                if s.fade < 0.35 {
                    self.vanguard.swarms.push(s);
                }
                continue;
            }
            let target = s
                .target
                .and_then(|id| live(self, id))
                .filter(|&a| self.target_friendly(a) != s.friendly && self.exposed_target(a));
            if let Some(t) =
                target.filter(|&t| s.age <= SWARM_LIFE && clear(self, s.pos, self.target_body(t)))
            {
                let end = self.target_body(t);
                s.pos += (end - s.pos).clamp_length_max(SWARM_SPEED * dt);
                if s.pos.distance(end) <= 0.58 {
                    self.skill_damage(
                        s.owner,
                        s.friendly,
                        t,
                        if self.teams { 28. } else { 42. },
                        s.origin,
                    );
                    self.burst(end, 7, "#eec65e");
                    s.fade = 0.001;
                }
            } else {
                s.fade = 0.001;
            }
            self.vanguard.swarms.push(s);
        }
    }
}
