//! Behavioural preferences, not probabilities per frame. A choice is
//! scored only if it can actually achieve something in the current fight.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Priorities {
    pub assist: u8,
    pub cover: u8,
    pub push: u8,
    pub defend: u8,
    pub flank: u8,
}

impl Priorities {
    pub const fn new(weights: [u8; 5]) -> Self {
        let [assist, cover, push, defend, flank] = weights;
        assert!(assist as u16 + cover as u16 + push as u16 + defend as u16 + flank as u16 == 100);
        Self {
            assist,
            cover,
            push,
            defend,
            flank,
        }
    }
    pub fn team(id: &str) -> Self {
        // Aid (heal, shield or boost), covering fire, advance, hold, flank.
        Self::new(match id {
            "abacaxi" => [0, 24, 40, 16, 20],
            "pimenta" => [0, 10, 44, 12, 34],
            "bambu" => [5, 40, 7, 35, 13],
            "melancia" => [9, 28, 16, 36, 11],
            "lirio" => [19, 32, 12, 30, 7],
            "orquidea" => [0, 29, 22, 15, 34],
            "cacau" => [10, 22, 24, 39, 5],
            "hortela" => [52, 26, 5, 13, 4],
            "pitaya" => [3, 6, 31, 4, 56],
            "cebola" => [0, 36, 16, 32, 16],
            "milho" => [0, 33, 31, 19, 17],
            "maracuja" => [20, 36, 9, 22, 13],
            "coco" => [0, 34, 13, 47, 6],
            "lavanda" => [44, 29, 6, 16, 5],
            "vitoria" => [31, 21, 18, 24, 6],
            "bananeira" => [0, 34, 12, 37, 17],
            "dioneia" => [5, 7, 28, 8, 52],
            "medico" => [58, 20, 8, 9, 5],
            "cartografo" => [40, 20, 13, 17, 10],
            "ninja" => [0, 11, 35, 5, 49],
            "marujo" => [9, 11, 42, 25, 13],
            "cuspidor" => [0, 14, 37, 16, 33],
            "mergulhador" => [0, 33, 9, 34, 24],
            "geada" => [0, 38, 11, 40, 11],
            "roqueiro" => [34, 24, 25, 9, 8],
            "bomba" => [9, 16, 26, 15, 34],
            "apicultor" => [46, 29, 6, 14, 5],
            "maquinista" => [0, 27, 26, 35, 12],
            "ferreiro" => [0, 16, 37, 39, 8],
            "arqueiro" => [0, 37, 6, 31, 26],
            _ => [0, 25, 25, 25, 25],
        })
    }
    pub fn horde(id: &str) -> Self {
        crate::horde::horde_priorities(id)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Focus {
    Aid,
    Screen,
    #[default]
    Advance,
    Hold,
    Flank,
}

impl Game {
    /// Reserve one guard and one raider by their preferences. An unavailable
    /// guard is replaced by someone nearby when the home point is lost.
    pub(crate) fn zone_order(&self, z: &Enemy) -> usize {
        let team = if z.ally { &self.allies } else { &self.enemies };
        let home = 2 * self.base_index(z.ally);
        let enemy = 2 - home;
        let sign = if z.ally { 1 } else { -1 };
        let zones = &self.mission.zones;
        // A ranged guard can also cover the approach from home. Keep
        // melee defenders available when the team lacks a good marksman.
        let eligible = |a: &&Enemy| {
            a.valid()
                && !self.is_human_id(a.id)
                && (a.frozen <= 0. || self.at_zone(a.pos, a.d.height, zones[home].pos))
        };
        let guard = team.iter().filter(eligible).max_by_key(|a| {
            let w = Priorities::team(&a.kind);
            let cover = if melee(&a.kind).is_none() {
                w.cover / 2
            } else {
                0
            };
            (w.defend + cover, a.squad)
        });
        let raider = team
            .iter()
            .filter(eligible)
            .filter(|a| guard.is_none_or(|g| a.id != g.id))
            .max_by_key(|a| (Priorities::team(&a.kind).flank, a.squad));
        let contested = zones[home].owner != sign || zones[home].blocked
            || self.rival_level(z.ally) > 0 && zones[home].value * (sign as f32) < 0.9;
        if guard.is_some_and(|g| g.id == z.id) {
            return if contested || zones[1].owner == sign || zones[enemy].owner == sign {
                home
            } else {
                1
            };
        }
        let available = |a: &Enemy| {
            a.valid() && (a.frozen <= 0. || self.at_zone(a.pos, a.d.height, zones[home].pos))
        };
        if contested
            && guard.is_none_or(|g| {
                !available(g)
                    || (dist(g.pos, zones[home].pos) > 14. && dist(z.pos, zones[home].pos) < 11.)
            })
            && team
                .iter()
                .filter(|a| available(a))
                .min_by(|a, b| {
                    dist(a.pos, zones[home].pos).total_cmp(&dist(b.pos, zones[home].pos))
                })
                .is_some_and(|a| a.id == z.id)
        {
            return home;
        }
        if raider.is_some_and(|a| a.id == z.id) {
            if self.rival_level(z.ally) > 0 {
                // Double up on an endangered home flag during rollout. Never
                // recall the flanker from the far side of the map to do it.
                let ready = team.iter().filter(eligible).count();
                if ready >= 3 && contested && dist(z.pos, zones[home].pos) <= dist(z.pos, zones[1].pos) {
                    return home;
                }
                // With only a pair left, hold the centre rather than cross
                // alone. Keep an attack already underway on the far flag.
                if ready <= 2 && zones[1].owner != sign && dist(z.pos, zones[enemy].pos) > 7. {
                    return 1;
                }
            }
            if zones[enemy].owner != sign || zones[enemy].blocked {
                return enemy;
            }
        }
        1
    }

    pub(crate) fn team_route(&self, z: &Enemy, focus: Focus) -> Vec3 {
        // If a patrol has drifted out of support range, bias the next
        // waypoint toward the nearest active lane. A lateral offset keeps
        // the two patrols from choosing the very same door.
        if self.mode == "equipes" {
            let team = if z.ally { &self.allies } else { &self.enemies };
            let mate = team
                .iter()
                .filter(|a| {
                    a.id != z.id && a.valid() && !a.hidden() && !self.sheltered(a.pos, a.ally)
                })
                .min_by(|a, b| dist(z.pos, a.pos).total_cmp(&dist(z.pos, b.pos)));
            if let Some(a) = mate.filter(|a| dist(z.pos, a.pos) > 12.) {
                let axis = flat(z.pos - a.pos).normalize_or_zero();
                let side = Vec3::Y.cross(axis) * if z.squad % 2 == 0 { 1. } else { -1. };
                return a.pos + axis * 4. + side * 5.;
            }
        }
        let forward = self.exit_direction(z.ally);
        let side = if z.pos.z.abs() > 3. {
            z.pos.z.signum()
        } else if z.squad % 2 == 0 {
            1.
        } else {
            -1.
        };
        let depth = match focus {
            Focus::Flank => 13.,
            Focus::Hold => -7.,
            Focus::Advance => 6.,
            _ => 0.,
        };
        let offset = match focus {
            Focus::Flank => 14.,
            Focus::Advance => 3.,
            _ => 8.,
        };
        forward * depth + Vec3::Z * side * offset
    }
    /// Do not choose an ally behind a wall or invent healing for a hero that
    /// cannot provide it. The overlap bonus keeps a good choice stable but
    /// never preserves an action after its requirements vanish.
    pub(crate) fn choose_focus(
        &self,
        actor: Target,
        threat: Option<Vec3>,
        clear: bool,
    ) -> (Focus, Option<Target>) {
        let z = self.bot(actor);
        let w = Priorities::team(&z.kind);
        let health = (z.hp / z.hp_max.max(1.)).clamp(0., 1.);
        let gap = threat.map_or(f32::INFINITY, |p| dist(z.pos, p));
        let contact = melee(&z.kind).is_some();
        let retreating = z.moving_to_cover() || z.evading(self.time);
        let taking_fire = self.time - z.damage_at < 1.2;
        let occupied = match self.mode.as_str() {
            "escolta" => dist(z.pos, self.mission.cart.pos) < 6.5,
            "dominio" => self
                .mission
                .zones
                .iter()
                .any(|zone| dist(z.pos, zone.pos) < 4.8),
            _ => false,
        };
        let mut result = (Focus::Advance, None);
        let mut best = f32::NEG_INFINITY;
        let mut score = |focus, weight: u8, value: f32, partner| {
            if weight == 0 || value <= 0. {
                return;
            }
            let score = weight as f32
                * value
                * if z.focus == focus && self.time < z.focus_until {
                    1.21
                } else {
                    1.
                };
            if score > best {
                best = score;
                result = (focus, partner);
            }
        };
        // A swing in reach is an opportunity, not an order to chase the
        // same opponent across the map. Keep the last defender on point.
        let swing = contact && gap <= z.d.range + 0.75;
        let settled = clear && gap < z.d.range * 0.76;
        let pinned = health < 0.34 || retreating && health < 0.60;
        let pressure = if swing {
            1.65
        } else if pinned || settled || occupied {
            0.24
        } else {
            0.55 + 0.57 * health
        };
        score(Focus::Advance, w.push, pressure, None);
        if !contact || occupied || taking_fire || pinned {
            let hold = if pinned || occupied {
                1.85
            } else if settled {
                1.65
            } else if clear || taking_fire {
                1.05
            } else {
                0.63
            };
            score(Focus::Hold, w.defend, hold, None);
        }
        if health > 0.34 && !retreating && !clear && !swing && gap > 3.4 {
            score(
                Focus::Flank,
                w.flank,
                if threat.is_some() { 1.36 } else { 1. },
                None,
            );
        }
        if !swing && gap > 3.8 && !retreating && !z.hidden() && health > 0.35 {
            let helping = match z.kind.as_str() {
                "hortela" | "medico" => Some((true, 0.)),
                "apicultor" => Some((false, 48.)),
                "lavanda" if z.ability <= 1. => Some((true, 0.)),
                "roqueiro" => self.vanguard_rhythm_aid(actor),
                _ => None,
            };
            for t in self.team_targets(z.ally) {
                if !self.visible_support_target(actor, t, 19.) {
                    continue;
                }
                let (hp, max) = self.target_health(t);
                let under_fire = self.recently_hurt(t, 1.8);
                let engaged = under_fire || t != Target::Player && self.bot(t).awareness.has_visual;
                if engaged {
                    // Cover a visible teammate under fire from a clear lane.
                    // Close the gap only if it costs no shot or close duel.
                    let regroup = self.mode == "equipes"
                        && (threat.is_none() || clear && gap > z.d.range * 0.55)
                        && under_fire
                        && dist(z.pos, self.target_pos(t)) > 12.;
                    let need = if under_fire {
                        1.15 + (1. - hp / max.max(1.))
                    } else {
                        0.86
                    };
                    // Intercept for an ally under fire. When someone is
                    // already closing along our lane, approach from a side.
                    let intercept = contact && under_fire && dist(z.pos, self.target_pos(t)) < 11.;
                    let urgency = if intercept {
                        2.65
                    } else if regroup {
                        2.
                    } else {
                        1.
                    };
                    score(Focus::Screen, w.cover, need * urgency, Some(t));
                    if !clear
                        && !occupied
                        && threat.is_some_and(|p| {
                            let mate = self.target_pos(t);
                            dist(z.pos, mate) < 10. && dist(p, mate) + 1.5 < gap
                        })
                    {
                        score(
                            Focus::Flank,
                            w.flank,
                            if contact { 3.65 } else { 2.15 },
                            None,
                        );
                    }
                }
                if let Some((heal, shield)) = helping {
                    let urgency = if !heal && shield == 0. && under_fire {
                        1. - hp / max.max(1.)
                    } else {
                        self.aid_priority(t, heal, shield)
                    };
                    if urgency > 0.10 {
                        score(Focus::Aid, w.assist, urgency * 2.1, Some(t));
                    }
                }
            }
        }
        result
    }

    /// The caller has already checked sight. Use the same ground and
    /// cover rules as capture itself, not the map icon or raw distance.
    pub(crate) fn on_objective(&self, target: Target) -> bool {
        let height = match target {
            Target::Player => 1.8,
            Target::Ally(_) | Target::Enemy(_) => self.bot(target).d.height,
            _ => return false,
        };
        let pos = self.target_pos(target);
        match self.mode.as_str() {
            "dominio" => self
                .mission
                .zones
                .iter()
                .any(|zone| self.at_zone(pos, height, zone.pos)),
            "escolta" => self.at_cart(pos, height),
            _ => false,
        }
    }

    /// A healing link can expose a second target to the shooter who sees
    /// both ends. The receiver can also be physically screening the healer.
    fn visible_patient(&self, z: &Enemy, foe: Target) -> Option<Target> {
        let owner = self.actor_id(foe);
        let link = self.orchard.mint.iter().find(|m| m.active && m.owner == owner && m.target.is_some())?;
        let orchard::Recipient::Actor(id) = link.target? else {
            return None;
        };
        let patient = self.source_actor(id, !z.ally)?;
        // Both endpoints are visible on first contact, even before the
        // observer has committed to one of them as a firing target.
        (self.exposed_target(patient) && self.sees(z, patient, z.d.range)).then_some(patient)
    }

    // A shield can be attacked when nothing else is exposed. Do not give a
    // blocked finishing shot the same bonus as a direct hit on the flank.
    fn open_shot(&self, z: &Enemy, foe: Target) -> bool {
        self.team_firing_point(z, z.pos, foe).is_some_and(|aim| {
            !self.friendly_in_lane(z, z.pos, aim)
                && self.shield_crossing(self.team_muzzle(z, z.pos, aim), aim, z.ally).is_none()
        })
    }

    fn covering_partner(&self, z: &Enemy, other: &Enemy, foe: Target, radius: f32) -> bool {
        other.id != z.id
            && other.valid()
            && other.frozen <= 0.
            && other.target == Some(foe)
            && other.awareness.contact == Some(foe)
            && other.awareness.observed(self.time).is_some()
            && self.time - other.awareness.seen_at <= 0.30
            && dist(z.pos, other.pos) <= radius
    }

    fn can_interrupt_healer(&self, z: &Enemy, foe: Target) -> bool {
        let Some(shooter) = self.source_actor(z.id, z.ally) else {
            return false;
        };
        let to = self.target_body(foe);
        let from = self.team_muzzle(z, z.pos, to);
        let ray = to - from;
        let dir = ray.normalize_or_zero();
        // A hidden body can still take a hit, but cannot inform the decision to fire.
        let mut hidden = Vec::new();
        if self.hidden() {
            hidden.push(Target::Player);
        }
        for (i, bot) in self.allies.iter().enumerate() {
            if bot.hidden() {
                hidden.push(Target::Ally(i));
            }
        }
        for (i, bot) in self.enemies.iter().enumerate() {
            if bot.hidden() {
                hidden.push(Target::Enemy(i));
            }
        }
        let (distance, hit) =
            self.body_contact_except(shooter, from, dir, ray.length(), 0., &hidden);
        hit == Some(foe) && self.shot_block(from, dir, distance, 0., z.ally).is_none()
    }

    /// Only take an opportunity from the current firing lane. A visible
    /// support beam or a nearly downed foe can outweigh a few metres,
    /// without making a whole squad run after a distant medic.
    pub(crate) fn shot_opportunity(&self, z: &Enemy, foe: Target, gap: f32) -> f32 {
        if !self.teams || gap > z.d.range || melee(&z.kind).is_some() {
            return 0.;
        }
        let (shield, flash) = match foe {
            Target::Player => (self.player.shield, self.player.aid_flash_until),
            Target::Ally(_) | Target::Enemy(_) => {
                let b = self.bot(foe);
                (b.shield, b.aid_flash_until)
            }
            _ => return 0.,
        };
        let (hp, max) = self.target_health(foe);
        let health = hp + shield;
        let bias = if health <= z.d.damage || health < 0.22 * max {
            6.
        } else if flash > self.time {
            4.8
        } else if health < 0.38 * max {
            3.5
        } else if self.on_objective(foe) {
            3.25
        } else {
            0.
        };
        if self.protected(foe) || !self.open_shot(z, foe) {
            return 0.;
        }
        // Around the payload a broad swing can hit the entire escort.
        // Use the attacker's actual reach and cover, not proximity alone.
        if self.mode == "escolta"
            && self.target_melee(foe).is_some_and(|m| gap <= m.reach)
            && self.source_actor(z.id, z.ally).is_some_and(|actor| {
                self.melee_path_clear(self.target_body(foe), actor, z.center())
            })
        {
            return 12.;
        }
        // A clear shot beats an equally useful target behind a teammate.
        // Preserve the higher priority of a visible threat to an ally.
        let cooperative_assist = self.partner_id.is_some()
            && !self.symmetric_bots()
            && self.config.difficulty > 0;
        let assist = z.ally
            && self.mode == "equipes"
            && (self.solo_team_level.unwrap_or(0) > 0 || cooperative_assist);
        let level = if assist { 1 } else { self.rival_level(z.ally) };
        let patient = if flash > self.time { self.visible_patient(z, foe) } else { None };
        let interrupt = patient.is_some() || (flash > self.time && z.focus == Focus::Flank);
        if interrupt && !self.can_interrupt_healer(z, foe) {
            return 0.;
        }
        if (level == 0 && !interrupt) || self.partner_focus(z, foe) {
            return 3. + bias;
        }
        // A second shooter can finish a duel, but never call the whole
        // squad off a point. Only compare targets the observer already sees.
        let radius = [10., 10., 16.][level];
        let squad = if z.ally { &self.allies } else { &self.enemies };
        let mut partners = squad.iter().filter(|o| self.covering_partner(z, o, foe, radius));
        let covered = partners.next().is_some();
        let paired = covered && partners.next().is_none();
        // Allies help finish an exposed, weakened rival. They need a real
        // witness nearby to coordinate unless a single hit suffices.
        if assist && flash <= self.time && health > z.d.damage
            && (!paired || health > (z.d.damage * 1.1).max(0.45 * max)) {
            return 3. + bias;
        }
        let extra = if interrupt && !covered {
            // Leave one teammate on the objective. The other can aim
            // past the guard, up to the length of the visible healing link.
            let split = patient.filter(|&t| {
                let (health, max) = self.target_health(t);
                health > z.d.damage.max(0.3 * max)
                    && self.on_objective(t)
                    && squad.iter().any(|o| {
                        self.covering_partner(z, o, t, radius)
                            && self.sees(o, t, crate::tactics::COMBAT_VISION_RANGE)
                            && self.team_engagement_lane(o, t)
                    })
            });
            let reach = split.map_or(0., |t| dist(self.target_pos(t), self.target_pos(foe)));
            [4., 5., 6.5][level] + reach
        } else if flash > self.time || health <= z.d.damage {
            [0., 3.0, 6.5][level]
        } else if paired {
            [0., 2.5, 5.5][level]
        } else if health < 0.33 * max {
            [0., 1.25, 2.5][level]
        } else {
            0.
        };
        3. + bias + extra
    }

    /// Read the attack pose, not a player's or another bot's internal target.
    pub(crate) fn attack_direction(&self, foe: Target) -> Option<Vec3> {
        match foe {
            Target::Player if self.player.kick > 0.05 || self.player.draw > 0.1 => {
                Some(flat(self.forward()).normalize_or_zero())
            }
            Target::Enemy(_) | Target::Ally(_) => {
                let shooter = self.bot(foe);
                (shooter.wind > 0. || shooter.attack >= 0.15)
                    .then(|| Vec3::new(shooter.angle.sin(), 0., shooter.angle.cos()))
            }
            _ => None,
        }
    }

    pub(crate) fn covering_fire(&self, z: &Enemy, foe: Target, gap: f32) -> f32 {
        if !self.teams || z.focus != Focus::Screen || gap > z.d.range || melee(&z.kind).is_some() {
            return 0.;
        }
        let Some(aim) = self.attack_direction(foe) else {
            return 0.;
        };
        let from = self.target_body(foe);
        if self.protected(foe) || !self.open_shot(z, foe) {
            return 0.;
        }
        let protects = self.team_targets(z.ally).into_iter().any(|t| {
            if t != Target::Player && self.bot(t).id == z.id
                || !self.recently_hurt(t, 1.8)
                || !self.exposed_target(t)
            {
                return false;
            }
            let ally = self.target_body(t);
            let delta = flat(ally - from);
            dist(z.pos, ally) <= 19.
                && delta.dot(aim) > delta.length() * 0.93
                && visible_segment(&self.world.obstacles, z.center(), ally, 0.025)
                && visible_segment(&self.world.obstacles, from, ally, 0.025)
        });
        if protects {
            4.5 + Priorities::team(&z.kind).cover as f32 * 0.12
        } else {
            0.
        }
    }

    /// A covering player takes a different angle, never the wounded player's
    /// exact position. If the lane already works, keep it and fire from there.
    pub(crate) fn screen_ally(
        &self,
        z: &Enemy,
        partner: Target,
        threat: Option<Vec3>,
    ) -> Option<Vec3> {
        let mate = flat(self.target_pos(partner));
        let gap = dist(z.pos, mate);
        // A nearby guard whose shot is obstructed still needs a different angle.
        if (4.2..=9.).contains(&gap) && threat.is_none() {
            return None;
        }
        let forward = threat
            .map_or(mate - z.pos, |p| flat(p) - mate)
            .normalize_or_zero();
        let side = Vec3::Y.cross(forward) * if z.squad % 2 == 0 { 1. } else { -1. };
        // Stay behind the patient if the weapon can cover that distance.
        // Short guns need the forward shoulder against a distant threat.
        let contact = melee(&z.kind).is_some();
        let lead = if contact {
            2.5
        } else {
            threat.map_or(-3., |p| (dist(mate, p) - z.d.range * 0.78).clamp(-3., 3.))
        };
        let mates = if z.ally { &self.allies } else { &self.enemies };
        [5.2, -5.2, 7., -7.]
            .into_iter()
            .map(|s| mate + side * s + forward * lead)
            .filter(|&p| {
                dist(z.pos, p) < 17.
                    && threat.is_none_or(|q| contact || dist(p, q) <= z.d.range)
                    && self
                        .world
                        .can_stand_height(p, z.d.radius + 0.07, z.d.height)
                    && !self.hazard_at(p, z.d.radius, z.ally)
                    && mates
                        .iter()
                        .all(|a| a.id == z.id || !a.valid() || dist(a.pos, p) > 3.3)
                    && clear_path_body(&self.world.obstacles, z.pos, p, z.d.radius, 0., z.d.height)
                    && visible_segment(
                        &self.world.obstacles,
                        p + Vec3::Y * 1.35,
                        self.target_body(partner),
                        0.04,
                    )
                    && threat.is_none_or(|q| {
                        visible_segment(
                            &self.world.obstacles,
                            p + Vec3::Y * 1.35,
                            flat(q) + Vec3::Y * 1.22,
                            0.05,
                        )
                    })
            })
            .min_by(|a, b| dist(z.pos, *a).total_cmp(&dist(z.pos, *b)))
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod matches;
