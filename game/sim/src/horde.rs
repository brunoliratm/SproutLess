use crate::space::*;
use crate::tactics::*;
use crate::*;

// The warning and the contact test share each boss's footprint. Timing
// and geometry remain stable across all three stages.
struct CloseStrike {
    windup: f32,
    radius: f32,
    reach: f32,
    offset: f32,
    height: f32,
    damage: f32,
    recovery: f32,
    color: &'static str,
}

// Each exchange is committed one blow at a time. The destination is
// immutable until that blow resolves, including while the boss advances.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct BossCombo {
    step: u8,
    recovering: bool,
    wait: f32,
    start: Vec3,
    destination: Vec3,
}

struct ComboStrike {
    strike: CloseStrike,
    advance: f32,
}

impl Enemy {
    fn close_strike(&self) -> Option<CloseStrike> {
        if !self.d.boss {
            return None;
        }
        Some(match self.kind.as_str() {
            "almirante" => CloseStrike {
                windup: BOSS_MELEE_WINDUP,
                radius: 2.65,
                reach: 4.25,
                offset: 1.75,
                height: 1.1,
                damage: 38.,
                recovery: 1.8,
                color: "#ffce59",
            },
            "sucata" => CloseStrike {
                windup: 1.05,
                radius: 3.65,
                reach: 3.6,
                offset: 0.,
                height: 0.65,
                damage: 46.,
                recovery: 1.95,
                color: "#ff7345",
            },
            "matriarca" => CloseStrike {
                windup: 0.88,
                radius: 1.65,
                reach: 4.6,
                offset: 0.,
                height: 1.1,
                damage: 32.,
                recovery: 1.65,
                color: "#d187ff",
            },
            "faroleiro" => CloseStrike {
                windup: 0.6,
                radius: 1.7,
                reach: 3.8,
                offset: 2.2,
                height: 1.4,
                damage: 28.,
                recovery: 1.4,
                color: "#58ffed",
            },
            _ => return None,
        })
    }

    // These blows deal less individual damage than the ordinary close
    // strike. Each has its own reaction window and escape route.
    fn combo_strike(&self, step: u8) -> Option<ComboStrike> {
        let base = self.close_strike()?;
        let (strike, advance) = match (self.kind.as_str(), step) {
            ("almirante", 1) => (
                CloseStrike {
                    windup: 1.25,
                    radius: 2.45,
                    reach: 8.8,
                    offset: 1.6,
                    damage: 20.,
                    ..base
                },
                6.5,
            ),
            ("almirante", 2) => (
                CloseStrike {
                    windup: 0.92,
                    radius: 2.85,
                    reach: 4.2,
                    offset: 1.45,
                    damage: 24.,
                    ..base
                },
                0.,
            ),
            ("sucata", 1) => (
                CloseStrike {
                    windup: 1.35,
                    radius: 2.65,
                    reach: 8.5,
                    damage: 18.,
                    ..base
                },
                6.3,
            ),
            ("sucata", 2) => (
                CloseStrike {
                    windup: 1.12,
                    radius: 3.85,
                    reach: 3.75,
                    damage: 28.,
                    ..base
                },
                0.,
            ),
            ("matriarca", 1) => (
                CloseStrike {
                    windup: 1.0,
                    radius: 1.85,
                    reach: 10.2,
                    damage: 16.,
                    ..base
                },
                0.,
            ),
            ("matriarca", 2) => (
                CloseStrike {
                    windup: 1.06,
                    radius: 2.3,
                    reach: 10.4,
                    damage: 24.,
                    ..base
                },
                0.,
            ),
            ("faroleiro", 1) => (
                CloseStrike {
                    windup: 1.1,
                    radius: 1.65,
                    reach: 8.4,
                    damage: 17.,
                    ..base
                },
                6.1,
            ),
            ("faroleiro", 2) => (
                CloseStrike {
                    windup: 0.76,
                    radius: 1.5,
                    reach: 5.8,
                    damage: 22.,
                    ..base
                },
                3.5,
            ),
            _ => return None,
        };
        Some(ComboStrike { strike, advance })
    }

    fn current_strike(&self) -> Option<CloseStrike> {
        if let Some(combo) = &self.boss_combo {
            self.combo_strike(combo.step).map(|attack| attack.strike)
        } else {
            self.close_strike()
        }
    }

    /// Zero outside a combo, one or two during its strikes, three during
    /// the final opening when the boss is vulnerable to counterattacks.
    pub fn combo_stage(&self) -> u8 {
        if self.hp <= 0. {
            return 0;
        }
        self.boss_combo
            .as_ref()
            .map_or(0, |combo| if combo.recovering { 3 } else { combo.step })
    }

    /// Step of the actual attack animation, including the last impact.
    pub fn combo_attack_step(&self) -> u8 {
        if self.strike_zone().is_some() {
            self.boss_combo.as_ref().map_or(0, |combo| combo.step)
        } else {
            0
        }
    }

    /// Seconds remaining in the final recovery. No new attack can begin
    /// until this time has elapsed.
    pub fn combo_recovery(&self) -> f32 {
        self.boss_combo
            .as_ref()
            .filter(|combo| combo.recovering && self.hp > 0.)
            .map_or(0., |combo| combo.wait)
    }

    /// Fixed world-space footprint for the warning and contact VFX.
    pub fn strike_zone(&self) -> Option<(Vec3, f32, &'static str)> {
        if !self.boss_melee
            || self.hp <= 0.
            || self.frozen > 0.
            || (self.wind <= 0. && self.attack <= 0.)
        {
            return None;
        }
        let strike = self.current_strike()?;
        Some((self.last_aim, strike.radius, strike.color))
    }

    /// Duration of the close-range windup, for the actor pose.
    pub fn melee_windup(&self) -> f32 {
        self.current_strike()
            .map_or(BOSS_MELEE_WINDUP, |strike| strike.windup)
    }
}

pub(crate) const HORDE_POSITION_REACH: f32 = 0.7;

// In a horde, assistance is reserved for an NPC which really heals or
// buffs other bodies. Summoners keep their reinforcement ability but
// have ordinary offensive/positioning priorities between casts.
pub(crate) fn horde_priorities(id: &str) -> Priorities {
    Priorities::new(match id {
        "marujo" => [0, 12, 55, 23, 10],
        "sprinter" => [0, 10, 45, 5, 40],
        "cuspidor" => [0, 30, 31, 28, 11],
        "escudo" => [0, 10, 48, 34, 8],
        "bruto" => [0, 7, 70, 18, 5],
        "bomba" => [0, 0, 78, 0, 22],
        "medico" => [56, 24, 8, 10, 2],
        "morcego" => [0, 0, 55, 20, 25],
        "mergulhador" => [0, 24, 22, 44, 10],
        "roqueiro" => [50, 12, 22, 8, 8],
        "ninja" => [0, 8, 40, 4, 48],
        "geada" => [0, 29, 25, 36, 10],
        "mineiro" => [0, 6, 42, 6, 46],
        "capitao" => [0, 20, 36, 35, 9],
        "almirante" => [0, 0, 55, 33, 12],
        "sucata" => [0, 0, 83, 17, 0],
        "matriarca" => [0, 0, 45, 42, 13],
        "apicultor" => [0, 28, 31, 30, 11],
        "maquinista" => [0, 10, 62, 18, 10],
        "ferreiro" => [0, 9, 55, 27, 9],
        "arqueiro" => [0, 35, 17, 39, 9],
        "cartografo" => [49, 12, 16, 8, 15],
        "ilusionista" => [0, 23, 28, 15, 34],
        "zelador" => [0, 13, 36, 37, 14],
        "faroleiro" => [0, 0, 47, 40, 13],
        _ => [0, 15, 55, 20, 10],
    })
}

fn horde_standoff(z: &Enemy, focus: Priorities) -> f32 {
    if z.d.shot.is_some() {
        z.d.range * (0.73 + 0.0028 * focus.defend as f32 - 0.001 * focus.push as f32)
    } else {
        z.d.range * 0.76
    }
}

fn horde_human(target: Target) -> bool {
    matches!(target, Target::Player | Target::Ally(0))
}

fn reacting_to_player(z: &Enemy, awareness: &Awareness, now: f32, reach: f32) -> bool {
    z.d.boss
        && awareness.has_visual
        && awareness.contact.is_some_and(horde_human)
        && now < awareness.react_at
        && awareness.last_seen.is_some_and(|p| dist(z.pos, p) < reach)
}

impl Game {
    fn horde_players(&self) -> &'static [Target] {
        if self.duo_garden() {
            &[Target::Player, Target::Ally(0)]
        } else {
            &[Target::Player]
        }
    }

    fn horde_hidden(&self, target: Target) -> bool {
        match target {
            Target::Player => self.hidden(),
            Target::Ally(0) if self.duo_garden() => self.allies[0].hidden(),
            _ => false,
        }
    }

    pub(crate) fn horde_shot_clear(
        &self,
        z: &Enemy,
        from: Vec3,
        target: Target,
        point: Vec3,
    ) -> bool {
        self.horde_shot_aim(z, from, target, point).is_some()
    }

    fn horde_shot_aim(&self, z: &Enemy, from: Vec3, target: Target, point: Vec3) -> Option<Vec3> {
        let body = point + Vec3::Y * if target == Target::Core { 0.7 } else { 0.99 };
        let base = from + Vec3::Y * z.d.height * 0.64;
        let radius = if z.d.boss { 0.23 } else { 0.17 };
        let clear = |aim| {
            let muzzle = self.shot_origin(z, from, base, aim);
            match target {
                Target::Defense(id) => self.defense_clear(muzzle, id),
                _ => visible_segment(&self.world.obstacles, muzzle, aim, radius * 0.55),
            }
        };
        if clear(body) {
            return Some(body);
        }
        // Keep the committed position even if the target dodged during wind-up.
        let height = self.target_eye(target)?.y - self.target_pos(target).y;
        let head = point + Vec3::Y * height;
        clear(head).then_some(head)
    }

    // At melee range a boss can notice a plant circling its feet, while
    // retaining the normal visual checks and recognition delay.
    fn close_observer(&self, z: &Enemy, target: Target) -> Option<Enemy> {
        let strike = z.close_strike()?;
        let pos = self.target_pos(target);
        let offset = flat(pos - z.pos);
        if offset.length() > strike.reach
            || pos.y >= strike.height
            || in_view(z.pos, z.angle, pos, strike.reach)
        {
            return None;
        }
        let mut observer = z.clone();
        if offset.length_squared() > 0.001 {
            observer.angle = offset.x.atan2(offset.z);
        }
        self.sees(&observer, target, strike.reach)
            .then_some(observer)
    }

    fn target_of(&self, index: usize) -> Option<Target> {
        let z = &self.enemies[index];
        if let Some(t @ Target::Defense(_)) = z.awareness.contact {
            if z.awareness.has_visual && self.time >= z.awareness.react_at && self.sees(z, t, 18.) {
                return Some(t);
            }
        }
        let human = z.awareness.contact.filter(|&t| horde_human(t));
        let visible = z.awareness.has_visual
            && self.time >= z.awareness.react_at
            && human.is_some_and(|t| {
                self.sees(z, t, COMBAT_VISION_RANGE) || self.close_observer(z, t).is_some()
            });
        if self.mode == "defesa" && self.core.hp > 0. {
            if reacting_to_player(z, &z.awareness, self.time, 5.) {
                // Let a boss recognise a close threat before returning to
                // its usual siege target. Turning toward the core here
                // would immediately lose the nearby contact.
                return None;
            }
            let close = visible && dist(z.pos, z.awareness.last_seen.unwrap_or(z.pos)) < 5.;
            if !close
                && (z.id % 3 != 0
                    || !visible
                    || dist(z.pos, self.core.pos) + 3.
                        < dist(z.pos, z.awareness.last_seen.unwrap_or(z.pos)))
            {
                return Some(Target::Core);
            }
        }
        human.filter(|_| visible)
    }

    fn direct_horde_path(&self, z: &Enemy, point: Vec3) -> bool {
        if !z.d.fly && !self.world.walkable.is_empty() {
            return self.world.walk_segment(z.pos, point, z.d.radius, z.d.height);
        }
        clear_path_body(
            &self.world.obstacles,
            z.pos,
            point,
            path_radius(z.d.radius),
            if z.d.fly { FLIGHT_FLOOR } else { 0. },
            z.d.height,
        )
    }

    // A lateral runner aims for an interception point, not the same
    // footprint as the lead pursuer. Only a visible velocity is supplied.
    fn intercept(&self, z: &Enemy, threat: Vec3, velocity: Vec3) -> Option<Vec3> {
        let forward = flat(threat - z.pos).normalize_or_zero();
        let side = Vec3::new(forward.z, 0., -forward.x) * if z.id % 2 == 0 { 1. } else { -1. };
        let distance = dist(z.pos, threat);
        let lead = flat(velocity).clamp_length_max(8.) * (distance * 0.071).min(0.87);
        let mut detour = None;
        for shift in [1., -1., 0.46, -0.46, 0.] {
            let mut point =
                flat(threat) + lead + side * shift * (distance * 0.31).min(4.1) - forward * 0.65;
            if !z.d.fly {
                point = self.world.ground_position(point, z.d.radius);
            }
            if self
                .world
                .can_stand_height(point, z.d.radius + 0.05, z.d.height)
                && !self.hazard_at(point, z.d.radius, z.ally)
                && !self.enemies.iter().any(|other| {
                    other.id != z.id
                        && other.valid()
                        && other.tactic == Tactic::Flank
                        && other.plan.is_some_and(|p| dist(p, point) < 2.)
                })
            {
                // Prefer a clear run while the prediction is fresh. Keep the
                // preferred side for navigation if every lane needs a turn.
                if self.direct_horde_path(z, point) {
                    return Some(point);
                }
                detour.get_or_insert(point);
            }
        }
        detour
    }

    fn support_position(&self, z: &Enemy, focus: Priorities, threat: Option<Vec3>) -> Option<Vec3> {
        if focus.assist == 0 || z.ability > 2.6 {
            return None;
        }
        let boxes = &self.world.obstacles;
        let medic = z.kind == "medico";
        // A horde support casts on the move. If the ally is well inside
        // the shortest aura (8.5 m), don't wait behind it for the cooldown.
        let pressing = self.relentless(z) && threat.is_some();
        let need = |a: &Enemy| {
            if medic {
                (1. - a.hp / a.hp_max.max(1.)).max(0.)
            } else if a.speed_up < 1. && matches!(a.tactic, Tactic::Attack | Tactic::Flank) {
                0.5
            } else {
                0.
            }
        };
        let ally = self
            .enemies
            .iter()
            .filter(|a| {
                a.id != z.id
                    && a.valid()
                    && dist(a.pos, z.pos) < 10.
                    && (!pressing || dist(a.pos, z.pos) > 6.)
                    && need(a) > 0.1
                    && line_of_sight(boxes, z.center(), a.center())
            })
            .max_by(|a, b| {
                let rate = |a: &Enemy| need(a) * 8. - dist(a.pos, z.pos) * 0.18;
                rate(a).total_cmp(&rate(b))
            })?;
        let away = threat
            .map(|p| flat(ally.pos - p).normalize_or_zero())
            .filter(|p| p.length_squared() > 0.1)
            .unwrap_or_else(|| -Vec3::new(ally.angle.sin(), 0., ally.angle.cos()));
        let point = flat(ally.pos) + away * (1.7 + focus.assist as f32 * 0.022);
        (self.world.can_stand_height(point, z.d.radius, z.d.height)
            && !self.hazard_at(point, z.d.radius, z.ally)
            && line_of_sight(boxes, point + Vec3::Y, ally.center()))
        .then_some(point)
    }

    fn horde_recovery_point(
        &self,
        z: &Enemy,
        objective: Vec3,
        target: Option<Target>,
    ) -> Option<Vec3> {
        let forward = flat(objective - z.pos).normalize_or_zero();
        let side =
            Vec3::new(forward.z, 0., -forward.x) * if z.phase.sin() >= 0. { 1. } else { -1. };
        let mut best = None;
        let mut highest = f32::NEG_INFINITY;
        for distance in [3., 1.5] {
            for angle in [0.8_f32, -0.8, 1.57, -1.57, 2.35, -2.35, 0.] {
                let mut p = flat(z.pos) + (forward * angle.cos() + side * angle.sin()) * distance;
                if !z.d.fly {
                    p = self.world.ground_position(p, z.d.radius);
                }
                if !self
                    .world
                    .can_stand_height(p, z.d.radius + 0.05, z.d.height)
                    || !self.direct_horde_path(z, p)
                    || self.hazard_at(p, z.d.radius, z.ally)
                    || self.enemies.iter().any(|a| {
                        a.valid() && a.id != z.id && dist(a.pos, p) < a.d.radius + z.d.radius + 0.15
                    })
                {
                    continue;
                }
                let firing_lane = z.d.shot.is_some()
                    && target.is_some_and(|t| {
                        self.attack_gap(p, t) <= z.d.range
                            && self.horde_shot_clear(z, p, t, self.target_pos(t))
                    });
                let score =
                    -dist(p, objective) + distance * 0.3 + if firing_lane { 8. } else { 0. };
                if score > highest {
                    highest = score;
                    best = Some(p);
                }
            }
        }
        best
    }

    fn choose_horde_plan(&mut self, index: usize) {
        let mut z = self.enemies[index].clone();
        let withdrawing = matches!(z.tactic, Tactic::Cover | Tactic::Retreat);
        let finished_withdrawal = withdrawing
            && (z.stuck_time >= 0.45
                || self.time >= z.tactic_until
                || z.plan
                    .is_none_or(|p| dist(p, z.pos) <= HORDE_POSITION_REACH));
        if finished_withdrawal {
            // The next exchange can cause another reaction, but the previous
            // hit is no longer a reason to renew a completed retreat.
            z.motion.evade_until = self.time;
            self.enemies[index].motion.evade_until = self.time;
        }
        let focus = horde_priorities(&z.kind);
        // A nearby opponent circling behind a boss can demand its
        // attention, but should not override a nearer visible opponent.
        let players = self.horde_players();
        let gap = |t| dist(z.pos, self.target_pos(t));
        let close = if self.duo_garden() && z.d.boss {
            let direct = players
                .iter()
                .copied()
                .filter(|&t| self.sees(&z, t, COMBAT_VISION_RANGE))
                .map(gap)
                .fold(f32::INFINITY, f32::min);
            players
                .iter()
                .copied()
                .filter(|&t| gap(t) < direct)
                .filter_map(|t| self.close_observer(&z, t).map(|a| (gap(t), a)))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, a)| a)
        } else {
            self.close_observer(&z, Target::Player)
        };
        let awareness = self.perceive(close.as_ref().unwrap_or(&z), players, COMBAT_VISION_RANGE);
        self.report_contact(&z, &awareness);
        let observed = awareness.observed(self.time);
        let memory = awareness.memory(self.time);
        let recognition_range = if self.mode != "defesa" && z.combo_cd <= 0. && z.close_cd <= 0. {
            z.combo_strike(1)
                .map_or(5., |attack| attack.strike.reach.max(5.))
        } else {
            5.
        };
        if reacting_to_player(&z, &awareness, self.time, recognition_range) {
            // While recognising a new opponent, keep the current facing.
            // Starting a random patrol in this interval may turn the boss
            // away from the very contact it is about to react to.
            let a = &mut self.enemies[index];
            a.repath = awareness.react_at - self.time;
            a.awareness = awareness;
            a.plan = Some(z.pos);
            a.tactic = Tactic::Investigate;
            a.via = None;
            a.velocity = Vec3::ZERO;
            return;
        }
        self.enemies[index].awareness = awareness;
        let target = self.target_of(index);
        let mut goal = target.map(|a| self.target_pos(a)).or(memory);
        let mut tactic = if target.is_some() {
            Tactic::Attack
        } else if memory.is_some() {
            Tactic::Investigate
        } else {
            Tactic::Patrol
        };
        let threat = observed.or(memory);
        let ranged = z.d.shot.is_some();
        let mut sprint = false;
        if target == Some(Target::Core)
            && z.tactic == Tactic::Flank
            && self.time < z.tactic_until
            && z.stuck_time < 0.45
            && z.plan
                .is_some_and(|p| dist(z.pos, p) > HORDE_POSITION_REACH)
        {
            tactic = Tactic::Flank;
            goal = z.plan;
        }
        if let Some(threat) = threat {
            let gap = dist(threat, z.pos);
            let sight = observed.is_some();
            let committed = self.time < z.tactic_until
                && z.stuck_time < 0.45
                && z.plan
                    .is_some_and(|p| dist(p, z.pos) > HORDE_POSITION_REACH);
            let human = target.filter(|&t| horde_human(t));
            let visible_enemy = human.is_some();
            let velocity = human.map_or(Vec3::ZERO, |t| flat(self.target_velocity(t)));
            let backing = velocity.dot(flat(threat - z.pos).normalize_or_zero()) > 1.65;
            let contact = gap <= z.d.range + 0.16
                && !ranged
                && !(z.evading(self.time) && z.hp < z.hp_max * 0.42);
            let hurt = z.evading(self.time) && !contact;
            let needs_cover = sight
                && !contact
                && focus.cover >= 25
                && self.time - z.damage_at < 0.8
                && (z.evading(self.time) || z.motion.evade_until <= 0.)
                && z.hp < z.hp_max * (0.45 + focus.cover as f32 * 0.007);
            let retreat =
                if (hurt || needs_cover) && !self.relentless(&z) && !z.d.fly && !withdrawing {
                    self.tactical_position(&z, threat, Tactic::Cover)
                        .map(|p| (Tactic::Cover, p))
                        .or_else(|| self.break_line(&z, threat).map(|p| (Tactic::Retreat, p)))
                } else {
                    None
                };
            if withdrawing && !self.relentless(&z) && committed {
                tactic = z.tactic;
                goal = z.plan;
            } else if let Some((kind, place)) = retreat {
                tactic = kind;
                goal = Some(place);
            } else if target != Some(Target::Core) && !contact {
                if z.tactic == Tactic::Flank && committed && (gap > 3.4 || ranged) && !backing {
                    tactic = z.tactic;
                    goal = z.plan;
                } else if ranged && !z.d.fly {
                    // Re-open a firing line after taking cover. A hit should
                    // not permanently pin a gunner behind a crate.
                    let peek = !sight && (withdrawing || z.tactic == Tactic::Investigate);
                    let shift = sight && !self.relentless(&z) && gap < z.d.range * 0.38;
                    let blocked =
                        human.is_some_and(|t| !self.horde_shot_clear(&z, z.pos, t, threat));
                    if (peek || shift || blocked) && gap < z.d.range * 1.12 {
                        if let Some(p) =
                            self.tactical_position(&z, threat, Tactic::Flank)
                                .filter(|&p| {
                                    self.horde_shot_clear(
                                        &z,
                                        p,
                                        human.unwrap_or(Target::Player),
                                        threat,
                                    )
                                })
                        {
                            tactic = Tactic::Flank;
                            goal = Some(p);
                        }
                    }
                } else if let Some(point) = self.support_position(&z, focus, Some(threat)) {
                    tactic = Tactic::Support;
                    goal = Some(point);
                } else if visible_enemy && gap > 4. && !z.d.boss {
                    let crowded = self.enemies.iter().any(|a| {
                        a.id < z.id
                            && a.valid()
                            && dist(a.pos, z.pos) < 4.8
                            && a.tactic == Tactic::Attack
                            && line_of_sight(&self.world.obstacles, z.center(), a.center())
                    });
                    let cutting = focus.flank >= 30
                        || crowded && focus.flank >= 9
                        || backing && focus.flank >= 14 && z.id % 3 != 0;
                    let approach = (8. - focus.flank as f32 * 0.055).max(4.6);
                    if cutting && gap > approach {
                        if let Some(point) = self.intercept(&z, threat, velocity) {
                            tactic = Tactic::Flank;
                            goal = Some(point);
                        }
                    }
                }
            }
            sprint = matches!(tactic, Tactic::Retreat | Tactic::Cover)
                || !contact
                    && (backing
                        || tactic == Tactic::Flank
                        || gap
                            > (10.2 + focus.defend as f32 * 0.025 - focus.push as f32 * 0.045)
                                .max(7.)
                        || hurt)
                    && (sight || self.time - z.awareness.seen_at < 1.7)
                    && (!ranged || gap > z.d.range * 0.74 || hurt);
        }
        if goal.is_none() {
            if let Some(point) = self.support_position(&z, focus, memory) {
                goal = Some(point);
                tactic = Tactic::Support;
            }
        }
        if goal.is_none() {
            let preferred = self.known_route(&z, z.pos, 21.).unwrap_or(Vec3::ZERO);
            goal = if z.patrol_goal.is_some_and(|p| dist(z.pos, p) > 1.6) && z.stuck_time < 0.7 {
                z.patrol_goal
            } else {
                Some(self.patrol(&z, preferred))
            };
            tactic = Tactic::Patrol;
        }
        if z.stuck_time > 0.8 && goal.is_some_and(|p| dist(p, z.pos) > 2.) && target.is_none() {
            let preferred = goal.unwrap();
            goal = Some(self.patrol(&z, preferred));
            tactic = Tactic::Investigate;
        }
        if let Some(t @ Target::Defense(_)) = target {
            if !matches!(tactic, Tactic::Cover | Tactic::Retreat | Tactic::Flank) {
                tactic = Tactic::Attack;
                goal = Some(self.approach_defense(&z, t));
            }
        }
        if let Some((choice, spot)) =
            self.combat_spacing(&z, &self.enemies[index].awareness, target)
        {
            if tactic != Tactic::Support || matches!(choice, Tactic::Retreat | Tactic::Cover) {
                tactic = choice;
                goal = Some(spot);
                sprint |= matches!(choice, Tactic::Retreat | Tactic::Cover);
            }
        }
        if let Some(exit) = self.escape_field(&z) {
            goal = Some(exit);
            tactic = if self.relentless(&z) {
                Tactic::Flank
            } else {
                Tactic::Retreat
            };
            sprint = true;
        }
        // Preserve real combat plans, evasion and support. When the
        // attacker is simply marching to the core, use its authored lane
        // instead of taking the shortest route across the entire arena.
        let route = if target == Some(Target::Core) && tactic == Tactic::Attack {
            self.garden_route_goal(index)
        } else {
            None
        };
        let following = route.is_some();
        if following {
            goal = route;
        }
        let mut goal = goal.map(|p| self.nearest_open(p, z.d.radius, z.d.height));
        let repath = if observed.is_some() || z.evading(self.time) {
            0.12 + self.rand() * 0.10
        } else {
            0.24 + self.rand() * 0.15
        };
        let repath = self.enemies[index]
            .awareness
            .next_decision(self.time, repath);
        let firing_position = !following
            && ranged
            && tactic == Tactic::Attack
            && target.is_some_and(|t| {
                self.attack_gap(z.pos, t)
                    <= self
                        .siege_distance(&z)
                        .filter(|_| t == Target::Core)
                        .unwrap_or_else(|| {
                            horde_standoff(&z, focus)
                                + self.pace_bias(&z, &self.enemies[index].awareness, target)
                        })
                    && self.horde_shot_clear(&z, z.pos, t, self.target_pos(t))
            });
        let mut via = goal.filter(|_| !firing_position).and_then(|p| {
            if !self.direct_horde_path(&z, p) {
                // A path projected onto y=0 treats the stairs themselves as
                // a wall. Use the terrain graph when changing elevation.
                if !z.d.fly && (z.pos.y > 0. || p.y > 0.) && !self.world.walkable.is_empty() {
                    return self
                        .nav
                        .walk_route(&self.world, z.pos, p, z.d.radius, z.d.height)
                        .first()
                        .copied();
                }
                let y = if z.d.fly { FLIGHT_FLOOR } else { 0. };
                Some(
                    self.nav
                        .route_at(&self.world.obstacles, z.pos, p, z.d.radius, z.d.height, y)[0],
                )
            } else if following {
                // Retain even a directly reachable waypoint. Pursuit would
                // otherwise substitute the core position for the lane goal.
                Some(p)
            } else {
                None
            }
        });
        // A partial route may end at our feet. Choose another reachable
        // local approach instead of treating that waypoint as a successful trip.
        if !firing_position
            && (z.stuck_time > 0.8
                || via.is_some_and(|p| dist(z.pos, p) <= crate::space::WAYPOINT_REACH))
        {
            if let Some(p) = goal
                .filter(|p| dist(z.pos, *p) > HORDE_POSITION_REACH)
                .and_then(|p| self.horde_recovery_point(&z, p, target))
            {
                goal = Some(p);
                via = None;
                if !matches!(tactic, Tactic::Retreat | Tactic::Cover) {
                    tactic = Tactic::Flank;
                }
            }
        }
        let now = self.time;
        let a = &mut self.enemies[index];
        if tactic == Tactic::Patrol {
            a.patrol_goal = goal
        }
        if a.tactic != tactic || a.plan != goal {
            a.tactic_until = now
                + if matches!(tactic, Tactic::Cover | Tactic::Retreat) {
                    1.68
                } else {
                    0.95 + 0.29 * a.phase.sin()
                };
        }
        if sprint && now >= a.motion.sprint_after {
            a.motion.sprint_until = now + 1.22 + 0.32 * a.phase.sin();
            a.motion.sprint_after = a.motion.sprint_until + 1.26 + 0.44 * a.phase.cos();
        }
        a.tactic = tactic;
        a.plan = goal;
        a.via = via;
        if let Some(march) = &mut a.garden_march {
            march.following = following && tactic == Tactic::Attack && via.is_some();
        }
        a.repath = repath;
        if a.stuck_time > 0.8 {
            a.stuck_time = 0.
        }
    }
    fn reinforce(&mut self, index: usize, id: &str, count: usize) {
        if self.mode == "treino" {
            return;
        }
        let origin = self.enemies[index].pos;
        let d = data().zombies.iter().find(|z| z.id == id).unwrap();
        for _ in 0..count {
            if self.alive().count() >= 21 {
                break;
            }
            let mut best = None;
            let mut score = f32::NEG_INFINITY;
            for _ in 0..16 {
                let a = self.rand() * std::f32::consts::TAU;
                let gap = 2.7 + self.rand() * 3.0;
                let pos = flat(origin) + Vec3::new(a.cos() * gap, 0., a.sin() * gap);
                if self.world.can_stand_height(pos, d.radius + 0.1, d.height)
                    && self
                        .horde_players()
                        .iter()
                        .all(|&t| dist(self.target_pos(t), pos) > 4.5)
                {
                    let value = -self.spawn_penalty(pos, false, d.radius, d.height) + self.rand();
                    if value > score {
                        best = Some(pos);
                        score = value;
                    }
                }
            }
            if let Some(pos) = best {
                self.remember_spawn(pos, false);
                self.add_enemy(id, pos);
                self.burst(pos + Vec3::Y * 0.3, 9, "#c987fc");
            }
        }
    }
    fn use_ability(&mut self, index: usize, target: Target, distance: f32) {
        let z = &self.enemies[index];
        if z.d.boss {
            // Boss bombardments keep their own reach when their sight extends
            // across the arena. The core remains a known siege objective.
            let ability_range = (z.d.range + 12.).clamp(21., 34.);
            if horde_human(target) && (self.horde_hidden(target) || distance > ability_range) {
                return;
            }
            // A health transition may shorten the ability cooldown during its
            // previous bombardment. Let all committed warning circles resolve.
            let pending = self
                .fields
                .iter()
                .filter(|f| f.owner == z.id && matches!(f.kind.as_str(), "danger" | "spires"))
                .map(|f| f.life)
                .fold(0., f32::max);
            if pending > 0. {
                self.enemies[index].ability = pending + 0.2;
                return;
            }
        }
        let form = z.form;
        let kind = z.kind.clone();
        let pos = z.pos + Vec3::Y;
        let target_pos = self.target_pos(target);
        let radius = z.d.radius;
        self.enemies[index].ability = 1.;
        match kind.as_str() {
            "medico" => {
                let mut allies = 0;
                for i in 0..self.enemies.len() {
                    let a = &mut self.enemies[i];
                    if i != index
                        && a.hp > 0.
                        && a.hp < a.hp_max
                        && dist(a.pos, pos) < 8.5
                        && visible_segment(&self.world.obstacles, pos, a.center(), 0.01)
                    {
                        a.hp = (a.hp + 28.).min(a.hp_max);
                        if a.d.boss {
                            a.show_hp = a.show_hp.max(1.);
                        }
                        let b = a.pos + Vec3::Y;
                        self.beam(pos, b, "heal", "#5ff5a4", false);
                        allies += 1;
                    }
                }
                if allies > 0 {
                    self.enemies[index].ability = 3.6;
                    self.enemies[index].special = 1.;
                    self.ring(pos, 8.5, "#78ffb8");
                }
            }
            "roqueiro" => {
                let mut allies = 0;
                for (i, a) in self.enemies.iter_mut().enumerate() {
                    if i != index
                        && a.hp > 0.
                        && a.speed_up < 1.2
                        && dist(a.pos, pos) < 9.5
                        && visible_segment(&self.world.obstacles, pos, a.center(), 0.01)
                    {
                        a.speed_up = 3.7;
                        allies += 1;
                    }
                }
                if allies > 0 {
                    self.enemies[index].ability = 5.4;
                    self.enemies[index].special = 1.;
                    self.ring(pos, 9.5, "#ff64e1");
                }
            }
            "ninja" => {
                let z = &mut self.enemies[index];
                if distance > 3.
                    && distance < 11.
                    && clear_path(&self.world.obstacles, z.pos, target_pos, z.d.radius, 0.)
                {
                    z.rush = 0.41;
                    z.ability = 4.7;
                    z.special = 1.;
                    self.burst(pos, 12, "#bbaaff");
                }
            }
            "mineiro" => {
                if distance > 5.5 {
                    let z = &mut self.enemies[index];
                    z.special = 1.;
                    z.ability = 8.5;
                    z.burrow = 1.65;
                    self.burst(flat(pos) + Vec3::Y * 0.15, 12, "#d4a16b");
                }
            }
            "almirante" if form > 0 => {
                let escape = self.predict_exit(target, 0.75);
                let (forward, across) = Self::attack_axes(pos, target_pos);
                if form == 1 {
                    // Broadside: three separate explosions across the player's route.
                    for j in [-1_f32, 0., 1.] {
                        self.boss_field(
                            index,
                            "danger",
                            escape,
                            escape + across * j * 5.4,
                            2.5,
                            1.35 + j.abs() * 0.17,
                            "#ffad68",
                            32.,
                        );
                    }
                } else {
                    // The two arms of the barrage leave an opening toward the ship.
                    for (x, y, delay) in [
                        (0., 0., 1.4),
                        (-4.2, 3.4, 1.66),
                        (4.2, 3.4, 1.66),
                        (-8.4, 6.8, 1.92),
                        (8.4, 6.8, 1.92),
                    ] {
                        self.boss_field(
                            index,
                            "danger",
                            escape,
                            escape + across * x + forward * y,
                            2.5,
                            delay,
                            "#ff7345",
                            32.,
                        );
                    }
                }
                self.boss_telegraph(index, escape, 7., 2.15);
            }
            "capitao" | "almirante" => {
                let boss = self.enemies[index].d.boss;
                self.reinforce(index, "marujo", 1);
                if boss {
                    // Support must complement the boarders instead of
                    // sending a single-file queue at a retreating player.
                    let support = if self
                        .enemies
                        .iter()
                        .any(|a| a.valid() && a.d.shot.is_some() && !a.d.boss)
                    {
                        "sprinter"
                    } else {
                        "cuspidor"
                    };
                    self.reinforce(index, support, 1);
                }
                self.enemies[index].special = 1.;
                self.enemies[index].ability = if boss { 7. } else { 8.8 };
                self.ring(pos, 3.6, "#ba94ff");
            }
            "sucata" => {
                let z = &self.enemies[index];
                let origin = z.pos;
                let r = z.d.radius;
                let height = z.d.height;
                // The leap has a fixed flight time. A sightline across the
                // whole arena must not turn it into a cross-map dash.
                const LEAP_RANGE: f32 = 18.;
                if distance > LEAP_RANGE {
                    return;
                }
                let valid_arc = |landing: Vec3| {
                    if dist(origin, landing) > LEAP_RANGE
                        || self.mode == "defesa" && dist(landing, self.core.pos) < r + 0.55
                        || self.enemies.iter().any(|a| {
                            a.id != z.id && a.valid() && dist(landing, a.pos) < r + a.d.radius
                        })
                    {
                        return false;
                    }
                    (0..=18).all(|i| {
                        let t = i as f32 / 18.;
                        let p = origin.lerp(landing, t)
                            + Vec3::Y * (t * std::f32::consts::PI).sin().max(0.) * 6.4;
                        self.world.can_stand_height(p, r, height)
                    })
                };
                let predicted = self.predict_exit(target, 1.16);
                let (forward, across) = Self::attack_axes(origin, target_pos);
                let side = across * if z.id % 2 == 0 { 1. } else { -1. };
                let intended = match form {
                    1 => predicted + side * 6.5,
                    2 => predicted + forward * 2.6,
                    _ => predicted,
                };
                let mut candidates = vec![intended];
                for radius in [1.8, 3.6, 5.5] {
                    for i in 0..12 {
                        let a = i as f32 * std::f32::consts::TAU / 12.;
                        candidates
                            .push(intended + Vec3::new(a.cos() * radius, 0., a.sin() * radius));
                    }
                }
                candidates.push(predicted);
                candidates.push(flat(target_pos));
                if let Some(landing) = candidates.into_iter().find(|&p| valid_arc(p)) {
                    let z = &mut self.enemies[index];
                    z.leap = Some(Leap {
                        from: origin,
                        to: landing,
                        elapsed: 0.,
                    });
                    z.ability = 6.75;
                    z.special = 1.;
                    self.sucata_impact(index, landing, forward, side, 1.44, form);
                } else if distance < 5.5 {
                    // A low roof prevents a leap. The titan can still stomp
                    // the floor without clipping through the building.
                    self.enemies[index].ability = 5.8;
                    self.enemies[index].special = 1.;
                    self.sucata_impact(index, origin, forward, side, 0.95, form);
                    if form > 0 {
                        let z = &mut self.enemies[index];
                        z.cd = z.cd.max(1.85);
                    }
                }
            }
            "matriarca" if form > 0 => {
                let escape = self.predict_exit(target, 0.68);
                let (forward, across) = Self::attack_axes(pos, target_pos);
                if form == 1 {
                    // A hollow crown: the middle is a safe pocket.
                    for j in 0..6 {
                        let a = j as f32 * std::f32::consts::TAU / 6.;
                        let point = escape + (forward * a.cos() + across * a.sin()) * 5.8;
                        self.boss_field(index, "spires", escape, point, 2.35, 1.6, "#94e8ff", 29.);
                    }
                } else {
                    // The diagonal spokes rise before the crystal in the center.
                    for (x, y) in [(-4.2, -4.2), (4.2, -4.2), (-4.2, 4.2), (4.2, 4.2)] {
                        let point = escape + across * x + forward * y;
                        self.boss_field(index, "spires", escape, point, 2.55, 1.42, "#c78bff", 29.);
                    }
                    self.boss_field(index, "spires", escape, escape, 2.55, 1.96, "#f2a7ff", 29.);
                }
                self.boss_telegraph(index, escape, 6.75, 2.2);
            }
            "matriarca" => {
                let escape = self.predict_exit(target, 0.84);
                let offset = flat(escape - target_pos);
                let heading = offset.z.atan2(offset.x);
                for j in 0..5 {
                    let a = (j as f32 - 1.) * std::f32::consts::FRAC_PI_2 + heading;
                    let d = if j == 0 { 0. } else { 5.5 };
                    let pos = escape + Vec3::new(a.cos() * d, 0., a.sin() * d);
                    if !self.world.can_stand_height(pos, 0.1, 0.2)
                        || !visible_segment(
                            &self.world.obstacles,
                            escape + Vec3::Y,
                            pos + Vec3::Y,
                            0.05,
                        )
                    {
                        continue;
                    }
                    self.field(
                        "spires",
                        pos,
                        2.75,
                        1.48 + 0.08 * j as f32,
                        "#ec56e0",
                        29.,
                        self.enemies[index].id,
                    );
                }
                self.reinforce(index, "morcego", 1);
                self.enemies[index].special = 1.;
                self.enemies[index].ability = 6.75;
                self.npc_sound(Target::Enemy(index), "danger", 1., Some(escape));
            }
            "apicultor" => {
                if distance < 12.
                    && visible_segment(&self.world.obstacles, pos, self.target_body(target), 0.02)
                {
                    self.field("spires", target_pos, 3.1, 1.3, "#ffd452", 20., 0);
                    self.enemies[index].ability = 6.4;
                    self.enemies[index].special = 1.;
                    self.npc_sound(Target::Enemy(index), "danger", 0.7, Some(target_pos));
                }
            }
            "maquinista" => {
                if distance > 3.
                    && distance < 9.
                    && clear_path(&self.world.obstacles, pos, target_pos, radius, 0.)
                {
                    let z = &mut self.enemies[index];
                    z.rush = 0.65;
                    z.special = 1.;
                    z.ability = 6.2;
                    self.field("danger", target_pos, 2.8, 0.95, "#edc29a", 26., 0);
                    self.npc_sound(Target::Enemy(index), "danger", 0.6, Some(target_pos));
                }
            }
            "cartografo" => {
                let mut count = 0;
                for (i, a) in self.enemies.iter_mut().enumerate() {
                    if i != index
                        && a.valid()
                        && dist(a.pos, pos) < 10.
                        && visible_segment(&self.world.obstacles, pos, a.center(), 0.015)
                    {
                        a.speed_up = 3.8;
                        a.repath = 0.;
                        count += 1;
                    }
                }
                if count > 0 {
                    self.ring(pos, 9., "#fce17a");
                    self.enemies[index].special = 1.;
                    self.enemies[index].ability = 6.5;
                }
            }
            "ferreiro" => {
                if distance < 4.5
                    && visible_segment(&self.world.obstacles, pos, self.target_body(target), 0.01)
                {
                    self.field("danger", flat(pos), 4.2, 0.76, "#ffb047", 36., 0);
                    self.enemies[index].ability = 6.;
                    self.enemies[index].special = 1.;
                    self.npc_sound(Target::Enemy(index), "danger", 0.7, Some(pos));
                }
            }
            "arqueiro" => {
                if distance < 16.
                    && distance > 4.
                    && visible_segment(&self.world.obstacles, pos, self.target_body(target), 0.015)
                {
                    self.field("spires", target_pos, 2.4, 1.25, "#d0ff93", 22., 0);
                    self.enemies[index].ability = 7.;
                    self.enemies[index].special = 1.;
                    self.npc_sound(Target::Enemy(index), "danger", 0.55, Some(target_pos));
                }
            }
            "ilusionista" => {
                if distance < 13. {
                    if let Some(p) =
                        self.tactical_position(&self.enemies[index], target_pos, Tactic::Flank)
                    {
                        let z = &mut self.enemies[index];
                        z.plan = Some(p);
                        z.tactic = Tactic::Flank;
                        z.tactic_until = self.time + 2.0;
                        z.rush = 0.36;
                        z.special = 1.;
                        z.ability = 5.8;
                        z.repath = 0.1;
                        self.burst(pos, 14, "#d4a0ff");
                    }
                }
            }
            "zelador" => {
                if distance < 6. {
                    self.field("spires", flat(pos), 3.4, 1.1, "#7ed8ae", 21., 0);
                    self.enemies[index].ability = 5.4;
                    self.enemies[index].special = 1.;
                    self.npc_sound(Target::Enemy(index), "danger", 0.65, Some(pos));
                }
            }
            "faroleiro" if form > 0 => {
                let escape = self.predict_exit(target, 0.7);
                let (forward, across) = Self::attack_axes(pos, target_pos);
                if form == 1 {
                    // A column along the beam's direction: step out to either side.
                    for j in [-1_f32, 0., 1.] {
                        let point = escape + forward * j * 5.65;
                        self.boss_field(
                            index,
                            "danger",
                            escape,
                            point,
                            2.7,
                            1.5 + j * 0.18,
                            "#ebf8ff",
                            34.,
                        );
                    }
                } else {
                    // A curved row of lights goes off from left to right.
                    let sign = if self.enemies[index].id % 2 == 0 {
                        1.
                    } else {
                        -1.
                    };
                    for j in [-2., -1., 0., 1., 2.] {
                        let point = escape + across * j * sign * 5.6 + forward * j * j * 1.2;
                        self.boss_field(
                            index,
                            "danger",
                            escape,
                            point,
                            2.65,
                            1.22 + (j + 2.) * 0.22,
                            "#fff2a0",
                            34.,
                        );
                    }
                }
                self.boss_telegraph(index, escape, 6.4, 2.35);
            }
            "faroleiro" => {
                let escape = self.predict_exit(target, 0.99);
                for j in [-1_f32, 0., 1.] {
                    let side = flat(target_pos - pos).normalize_or_zero();
                    let across = Vec3::new(side.z, 0., -side.x);
                    self.field(
                        "danger",
                        escape + across * j * 5.8,
                        2.8,
                        1.25 + j.abs() * 0.15,
                        "#ffe680",
                        34.,
                        self.enemies[index].id,
                    );
                }
                self.reinforce(
                    index,
                    if self.enemies[index].id % 2 == 0 {
                        "apicultor"
                    } else {
                        "arqueiro"
                    },
                    1,
                );
                self.enemies[index].special = 1.;
                self.enemies[index].ability = 6.4;
                self.npc_sound(Target::Enemy(index), "danger", 0.9, Some(escape));
            }
            _ => self.enemies[index].ability = 120.,
        }
        if self.enemies[index].special >= 1.
            && matches!(
                kind.as_str(),
                "capitao"
                    | "almirante"
                    | "medico"
                    | "ninja"
                    | "roqueiro"
                    | "cartografo"
                    | "ilusionista"
                    | "mineiro"
            )
        {
            self.npc_sound(Target::Enemy(index), "npc_power", 0.67, Some(pos));
        }
    }
    fn attack_axes(origin: Vec3, target: Vec3) -> (Vec3, Vec3) {
        let forward = flat(target - origin).try_normalize().unwrap_or(Vec3::Z);
        (forward, Vec3::new(forward.z, 0., -forward.x))
    }

    // Keep the forecast fixed and skip invalid ground or positions across a wall.
    fn boss_field(
        &mut self,
        index: usize,
        kind: &str,
        anchor: Vec3,
        point: Vec3,
        radius: f32,
        delay: f32,
        color: &str,
        damage: f32,
    ) {
        if self.world.can_stand_height(point, 0.1, 0.2)
            && visible_segment(
                &self.world.obstacles,
                anchor + Vec3::Y,
                point + Vec3::Y,
                0.05,
            )
        {
            self.field(
                kind,
                point,
                radius,
                delay,
                color,
                damage,
                self.enemies[index].id,
            );
        }
    }

    fn boss_telegraph(&mut self, index: usize, place: Vec3, cooldown: f32, recovery: f32) {
        let z = &mut self.enemies[index];
        z.special = 1.;
        z.ability = cooldown;
        // The player deals with the marked pattern before the next normal shot.
        z.cd = z.cd.max(recovery);
        self.npc_sound(Target::Enemy(index), "danger", 1., Some(place));
    }

    fn sucata_impact(
        &mut self,
        index: usize,
        landing: Vec3,
        forward: Vec3,
        side: Vec3,
        delay: f32,
        form: u8,
    ) {
        match form {
            0 => self.field(
                "danger",
                landing,
                4.65,
                delay,
                "#ff663e",
                if delay >= 1.44 { 42. } else { 39. },
                self.enemies[index].id,
            ),
            1 => {
                self.field(
                    "danger",
                    landing,
                    3.85,
                    delay,
                    "#ff863e",
                    40.,
                    self.enemies[index].id,
                );
                // The second impact strikes the neighboring lane after landing.
                let echo = landing - side * 6.5;
                self.boss_field(
                    index,
                    "danger",
                    landing,
                    echo,
                    2.45,
                    delay + 0.7,
                    "#ffbe60",
                    33.,
                );
            }
            _ => {
                self.field(
                    "danger",
                    landing,
                    3.85,
                    delay,
                    "#ff4b35",
                    42.,
                    self.enemies[index].id,
                );
                // The reactor vents along the line of travel. Both sides remain open.
                for j in [-1., 1.] {
                    let vent = landing + forward * j * 6.6;
                    self.boss_field(
                        index,
                        "danger",
                        landing,
                        vent,
                        2.45,
                        delay + 0.54,
                        "#ffa43c",
                        35.,
                    );
                }
            }
        }
        self.npc_sound(Target::Enemy(index), "danger", 1., Some(landing));
    }

    // Telegraph one landing point, then leave it fixed even if the target dashes.
    fn predict_exit(&self, target: Target, seconds: f32) -> Vec3 {
        let mut destination = flat(self.target_pos(target));
        let lead = flat(self.target_velocity(target)).clamp_length_max(8.) * seconds;
        self.world.move_body(&mut destination, lead, 0.4, 0.);
        destination
    }
    // Forecast a short, *observed* velocity. The last part of the windup
    // is committed, so breaking sight or changing direction works.
    fn lead_point(&self, index: usize, target: Target, delay: f32) -> Vec3 {
        let p = self.target_pos(target);
        if !horde_human(target) {
            return p;
        }
        let z = &self.enemies[index];
        let velocity = flat(self.target_velocity(target)).clamp_length_max(8.3);
        let confidence = [0.54, 0.83, 0.96][self.config.difficulty] + 0.045 * z.phase.cos();
        let mut lead = velocity * delay;
        if let Some(shot) = z.d.shot.as_deref() {
            let speed = Self::enemy_projectile_speed(shot);
            for _ in 0..3 {
                let flight = dist(z.pos, p + lead) / speed;
                lead = velocity * ((delay + flight).min(1.61) * confidence);
            }
        } else {
            lead *= 0.55;
        }
        let mut predicted = p;
        self.world.move_body(&mut predicted, lead, 0.38, p.y);
        predicted
    }
    fn combo_path_clear(&self, z: &Enemy, destination: Vec3) -> bool {
        if dist(z.pos, destination) < 0.01 {
            return true;
        }
        let radius = z.d.radius + 0.025;
        if !self.world.can_stand_height(destination, radius, z.d.height)
            || !clear_path_body(
                &self.world.obstacles,
                z.pos,
                destination,
                radius,
                z.pos.y,
                z.d.height,
            )
            || self
                .base(!z.ally)
                .is_some_and(|room| room.inside(destination))
        {
            return false;
        }
        if self.mode == "defesa" && self.core.hp > 0. {
            let path = flat(destination - z.pos);
            let t = (flat(self.core.pos - z.pos).dot(path) / path.length_squared()).clamp(0., 1.);
            if dist(self.core.pos, z.pos + path * t) < radius + 0.6 {
                return false;
            }
        }
        true
    }

    fn try_boss_combo(&mut self, index: usize, target: Target) -> bool {
        let z = &self.enemies[index];
        let Some(close) = z.close_strike() else {
            return false;
        };
        if !horde_human(target)
            || z.boss_combo.is_some()
            || z.combo_cd > 0.
            || z.close_cd > 0.
            || dist(z.pos, self.target_pos(target)) <= close.reach
        {
            return false;
        }
        if !self.start_combo_step(index, 1, target) {
            return false;
        }
        self.enemies[index].combo_cd = 10.5;
        true
    }

    fn start_combo_step(&mut self, index: usize, step: u8, target: Target) -> bool {
        let z = &self.enemies[index];
        let Some(attack) = z.combo_strike(step) else {
            return false;
        };
        let strike = attack.strike;
        let pos = self.target_pos(target);
        let offset = flat(pos - z.pos);
        let gap = offset.length();
        if !self.target_alive(target)
            || self.horde_hidden(target)
            || self.protected(target)
            || z.wind > 0.
            || z.attack > 0.
            || z.frozen > 0.
            || !z.grounded()
            || z.pos.y > 0.05
            || pos.y >= strike.height
            || gap > strike.reach
            || !(self.sees(z, target, strike.reach) || self.close_observer(z, target).is_some())
            || !visible_segment(
                &self.world.obstacles,
                z.pos + Vec3::Y * 1.05,
                pos + Vec3::Y * 0.95,
                0.035,
            )
            || self.fields.iter().any(|f| {
                f.owner == z.id && f.life > 0. && matches!(f.kind.as_str(), "danger" | "spires")
            })
        {
            return false;
        }
        let direction =
            offset
                .try_normalize()
                .unwrap_or(Vec3::new(z.angle.sin(), 0., z.angle.cos()));
        let destination = z.pos + direction * (gap - 2.2).clamp(0., attack.advance);
        if !self.combo_path_clear(z, destination) {
            return false;
        }
        let center = if z.kind == "matriarca" {
            // The first crystals favour a player who keeps running in one
            // direction. The larger follow-up uses a shorter prediction.
            self.predict_exit(target, if step == 1 { 0.23 } else { 0.12 })
        } else {
            flat(destination) + direction * strike.offset.min(dist(destination, pos))
        };
        if !self.world.can_stand_height(center, 0.06, 0.35)
            || !visible_segment(
                &self.world.obstacles,
                destination + Vec3::Y * 0.55,
                center + Vec3::Y * 0.55,
                0.035,
            )
        {
            return false;
        }
        let z = &mut self.enemies[index];
        let owner = z.id;
        z.boss_combo = Some(BossCombo {
            step,
            recovering: false,
            wait: 0.,
            start: z.pos,
            destination,
        });
        z.boss_melee = true;
        z.target = Some(target);
        z.last_aim = center;
        z.wind = strike.windup;
        z.velocity = Vec3::ZERO;
        self.field(
            "warning",
            center,
            strike.radius,
            strike.windup,
            strike.color,
            0.,
            owner,
        );
        self.npc_sound(Target::Enemy(index), "danger", 0.92, Some(center));
        true
    }

    /// End a combo in a real counterattack window, including aborted
    /// advances. A previously announced strike can never migrate.
    fn recover_boss_combo(&mut self, index: usize, completed: bool) {
        let z = &mut self.enemies[index];
        let Some(combo) = &mut z.boss_combo else {
            return;
        };
        let recovery = match z.kind.as_str() {
            "sucata" => 2.15,
            "almirante" => 1.85,
            "matriarca" => 1.75,
            _ => 1.55,
        };
        combo.recovering = true;
        combo.wait = recovery;
        z.cd = z.cd.max(recovery);
        z.ability = z.ability.max(recovery);
        z.close_cd = z.close_cd.max(recovery + 0.15);
        z.wind = 0.;
        z.velocity = Vec3::ZERO;
        if !completed {
            z.boss_melee = false;
            z.attack = 0.;
            let owner = z.id;
            self.fields
                .retain(|f| f.owner != owner || f.kind != "warning");
        }
    }

    fn update_boss_combo(&mut self, index: usize, winding: bool, dt: f32) {
        let z = &self.enemies[index];
        let Some(combo) = z.boss_combo.clone() else {
            return;
        };
        if combo.recovering {
            let z = &mut self.enemies[index];
            z.velocity = Vec3::ZERO;
            if combo.wait <= dt {
                z.boss_combo = None;
                z.repath = 0.;
            } else if let Some(combo) = &mut z.boss_combo {
                combo.wait -= dt;
            }
            return;
        }
        if !winding {
            // An external action (for example concealment) may have
            // cleared the windup independently of the enemy update.
            if combo.wait <= 0. {
                self.recover_boss_combo(index, false);
                return;
            }
            let z = &mut self.enemies[index];
            z.velocity = Vec3::ZERO;
            if combo.wait > dt {
                if let Some(combo) = &mut z.boss_combo {
                    combo.wait -= dt;
                }
            } else {
                let target = z.target;
                if !target.is_some_and(|t| horde_human(t) && self.start_combo_step(index, 2, t)) {
                    self.recover_boss_combo(index, false);
                }
            }
            return;
        }
        // The initial pose announces the circle before the boss advances.
        // Smooth motion along a fixed path uses the normal body mover.
        // The attack has no collision damage en route.
        let progress = ((1. - z.wind / z.melee_windup() - 0.2) / 0.75).clamp(0., 1.);
        let eased = progress * progress * (3. - 2. * progress);
        let point = combo.start.lerp(combo.destination, eased);
        if !self.combo_path_clear(z, combo.destination) {
            self.recover_boss_combo(index, false);
            return;
        }
        let turn = z.heading_error(z.last_aim - z.pos);
        let turn_speed = std::f32::consts::PI * 1.15 / z.melee_windup();
        let from = z.pos;
        let movement = flat(point - from).clamp_length_max(12. * dt);
        let mut pos = from;
        self.world
            .move_body_height(&mut pos, movement, z.d.radius, from.y, z.d.height);
        if let Some(room) = self.base(!z.ally) {
            let mut outside = pos;
            room.repel(&mut outside, z.d.radius);
            if outside != pos {
                self.recover_boss_combo(index, false);
                return;
            }
        }
        let z = &mut self.enemies[index];
        z.angle += turn.clamp(-turn_speed * dt, turn_speed * dt);
        z.pos = pos;
        z.velocity = (pos - from) / dt.max(0.0001);
        z.moving = (flat(z.velocity).length() / 7.).min(1.);
        z.running = z.moving;
        let z = &self.enemies[index];
        if z.wind <= 0. {
            if dist(z.pos, combo.destination) > 0.22 {
                self.recover_boss_combo(index, false);
                return;
            }
            self.finish_boss_melee(index);
            if combo.step == 1 {
                let z = &mut self.enemies[index];
                let wait = match z.kind.as_str() {
                    "sucata" | "matriarca" => 0.68,
                    _ => 0.55,
                };
                if let Some(combo) = &mut z.boss_combo {
                    combo.wait = wait;
                }
            } else {
                self.recover_boss_combo(index, true);
            }
        }
    }

    /// A close opponent can force the boss to lower its ranged weapon,
    /// even during its ranged cooldown. The marked circle never tracks.
    fn try_boss_melee(&mut self, index: usize, target: Target) -> bool {
        let z = &self.enemies[index];
        let Some(strike) = z.close_strike() else {
            return false;
        };
        if !horde_human(target) {
            return false;
        }
        let pos = self.target_pos(target);
        let offset = flat(pos - z.pos);
        let gap = offset.length();
        if !self.target_alive(target)
            || self.horde_hidden(target)
            || self.protected(target)
            || z.boss_combo.is_some()
            || z.close_cd > 0.
            || z.wind > 0.
            || z.attack > 0.
            || z.frozen > 0.
            || z.leap.is_some()
            || z.motion.jump.is_some()
            || z.pos.y > 0.35
            || pos.y >= strike.height
            || gap > strike.reach
            || !visible_segment(
                &self.world.obstacles,
                z.pos + Vec3::Y * 1.05,
                pos + Vec3::Y * 0.95,
                0.035,
            )
            || self.fields.iter().any(|f| {
                f.owner == z.id && f.life > 0. && matches!(f.kind.as_str(), "danger" | "spires")
            })
        {
            return false;
        }
        let direction =
            offset
                .try_normalize()
                .unwrap_or(Vec3::new(z.angle.sin(), 0., z.angle.cos()));
        let origin = flat(z.pos);
        let center = if z.kind == "matriarca" {
            // A brief extrapolation punishes walking in a fixed circle,
            // while a change of direction evades the committed crystal.
            self.predict_exit(target, 0.16)
        } else {
            origin + direction * strike.offset.min(gap)
        };
        if !self.world.can_stand_height(center, 0.06, 0.35)
            || !visible_segment(
                &self.world.obstacles,
                origin + Vec3::Y * 0.55,
                center + Vec3::Y * 0.55,
                0.035,
            )
        {
            return false;
        }
        let owner = z.id;
        let z = &mut self.enemies[index];
        z.boss_melee = true;
        z.target = Some(target);
        z.last_aim = center;
        z.wind = strike.windup;
        z.close_cd = strike.windup + strike.recovery;
        z.velocity = Vec3::ZERO;
        self.field(
            "warning",
            center,
            strike.radius,
            strike.windup,
            strike.color,
            0.,
            owner,
        );
        self.npc_sound(Target::Enemy(index), "danger", 0.92, Some(center));
        true
    }

    // Used by both the warning under the health bar and the contact test.
    // A dodge, an obstacle or protection clears the prompt immediately.
    pub fn in_close_strike(&self, z: &Enemy) -> bool {
        self.close_strike_hits(z, Target::Player)
    }

    fn close_strike_hits(&self, z: &Enemy, target: Target) -> bool {
        let Some(strike) = z.current_strike() else {
            return false;
        };
        let origin = z.pos;
        let center = z.last_aim;
        let pos = self.target_pos(target);
        z.boss_melee
            && z.hp > 0.
            && z.frozen <= 0.
            && !self.horde_hidden(target)
            && self.target_alive(target)
            && !self.protected(target)
            && pos.y < strike.height
            && dist(pos, center) <= strike.radius
            && visible_segment(
                &self.world.obstacles,
                origin + Vec3::Y * 1.05,
                pos + Vec3::Y * 0.95,
                0.035,
            )
            && visible_segment(
                &self.world.obstacles,
                center + Vec3::Y * 0.45,
                pos + Vec3::Y * 0.45,
                0.035,
            )
    }

    fn finish_boss_melee(&mut self, index: usize) {
        let z = &self.enemies[index];
        let Some(strike) = z.current_strike() else {
            return;
        };
        let origin = z.pos;
        let center = z.last_aim;
        let step = z.boss_combo.as_ref().map_or(0, |combo| combo.step);
        let damage = strike.damage + z.form as f32 * if step == 0 { 3. } else { 2. };
        let push = z.kind == "almirante";
        let slow = z.kind == "matriarca";
        let hits: Vec<_> = self
            .horde_players()
            .iter()
            .copied()
            .filter(|&target| self.close_strike_hits(z, target))
            .collect();
        let z = &mut self.enemies[index];
        // Leave a window after contact without shortening a ranged reload.
        z.cd = z.cd.max(0.9);
        z.ability = z.ability.max(0.9);
        z.attack = 1.;
        z.wind = 0.;
        self.npc_sound(Target::Enemy(index), "swipe", 1., Some(center));
        self.ring(center + Vec3::Y * 0.24, strike.radius, strike.color);
        self.burst(center + Vec3::Y * 0.7, 15, strike.color);
        let mut blocked = None;
        for target in hits {
            let from = origin + Vec3::Y * 1.05;
            if let Some(shield) = self.shield_crossing(from, self.target_body(target), false) {
                if blocked != Some(shield) {
                    self.artifact_hit(shield, damage, false, from);
                    blocked = Some(shield);
                }
                continue;
            }
            self.harm(target, damage, origin, false);
            if self.target_alive(target) && self.mode != "treino" && self.over.is_none() {
                if push {
                    self.push_target(target, origin, if step == 1 { 1.4 } else { 2.8 });
                } else if slow {
                    let duration = match step {
                        1 => 0.45,
                        2 => 0.65,
                        _ => 0.8,
                    };
                    self.status_target(target, duration, 0.);
                }
            }
        }
    }

    fn start_attack(&mut self, index: usize, target: Target) {
        let z = &self.enemies[index];
        let windup = z.d.windup
            + if z.d.boss && z.d.shot.is_some() {
                0.1 * z.form as f32
            } else {
                0.
            };
        let last_aim = self.lead_point(index, target, windup);
        let z = &mut self.enemies[index];
        z.boss_melee = false;
        z.last_aim = last_aim;
        z.target = Some(target);
        z.wind = windup;
        if z.kind == "bomba" {
            let (pos, wind, id) = (z.pos, z.wind, z.id);
            self.field("warning", pos, 4.35, wind, "#ff4b3c", 0., id);
            self.npc_sound(Target::Enemy(index), "danger", 0.6, Some(pos));
        }
    }
    pub(crate) fn finish_attack(&mut self, index: usize) {
        if self.enemies[index].boss_melee {
            self.finish_boss_melee(index);
            return;
        }
        let z = &mut self.enemies[index];
        let Some(target) = z.target else { return };
        z.cd = z.d.interval * if z.speed_up > 0. { 0.77 } else { 1. };
        let (pos, damage, range, height, kind, boss, shot) = (
            z.pos,
            z.d.damage,
            z.d.range,
            z.d.height,
            z.kind.clone(),
            z.d.boss,
            z.d.shot.is_some(),
        );
        if !self.target_alive(target) || boss && self.horde_hidden(target) {
            return;
        }
        let shot_aim = if shot {
            let z = &self.enemies[index];
            let Some(aim) = self.horde_shot_aim(z, z.pos, target, z.last_aim) else {
                return;
            };
            if z.heading_error(aim - z.pos).abs() > 0.48 {
                return;
            }
            Some(aim)
        } else {
            None
        };
        self.enemies[index].attack = 1.;
        if kind != "bomba" && !shot {
            self.npc_sound(
                Target::Enemy(index),
                "swipe",
                if boss { 1. } else { 0.74 },
                Some(pos + Vec3::Y * height * 0.6),
            );
        }
        let obj = self.target_pos(target);
        if kind == "bomba" {
            self.enemies[index].hp = 0.;
            self.blast_cover(pos + Vec3::Y * 0.65, 4.35, damage, false);
            let core_gap = dist(self.core.pos, pos);
            self.blast(pos, 4.35, 108., "#ff673c", "power", Some(index));
            for &human in self.horde_players() {
                let body = self.target_pos(human);
                if dist(body, pos) <= 4.35
                    && visible_segment(
                        &self.world.obstacles,
                        pos + Vec3::Y * 0.65,
                        body + Vec3::Y,
                        0.015,
                    )
                {
                    if self.shield_crossing(pos + Vec3::Y * 0.65, body + Vec3::Y, false).is_none() {
                        self.harm(human, damage, pos, false);
                    }
                }
            }
            if core_gap <= 4.35
                && visible_segment(
                    &self.world.obstacles,
                    pos + Vec3::Y * 0.65,
                    self.core.pos + Vec3::Y * 0.7,
                    0.015,
                )
            {
                self.harm(Target::Core, damage, pos, false)
            }
        } else if let Some(aim) = shot_aim {
            self.noise(pos, 19., false);
            let offsets: &[f32] = match (kind.as_str(), self.enemies[index].form) {
                ("almirante", 0) => &[-0.316, -0.158, 0., 0.158, 0.316],
                ("almirante", 1) => &[-0.44, -0.20, 0., 0.20, 0.44],
                ("almirante", _) => &[-0.38, -0.23, 0.23, 0.38],
                ("matriarca", 0) => &[-0.474, -0.316, -0.158, 0., 0.158, 0.316, 0.474],
                ("matriarca", 1) => &[-0.52, -0.38, -0.24, 0.24, 0.38, 0.52],
                ("matriarca", _) => &[-0.43, -0.29, 0., 0.29, 0.43],
                ("faroleiro", 0) => &[-0.158, 0., 0.158],
                ("faroleiro", 1) => &[0.],
                ("faroleiro", _) => &[-0.30, 0., 0.30],
                _ => &[0.],
            };
            for &offset in offsets {
                self.enemy_shot(index, aim, offset);
            }
            self.npc_sound(
                Target::Enemy(index),
                if boss {
                    "cannon"
                } else if kind == "arqueiro" {
                    "bow"
                } else {
                    "spit"
                },
                if boss { 1. } else { 0.8 },
                None,
            );
        } else if self.attack_gap(pos, target) <= range + 0.36
            && flat(obj - pos).normalize_or_zero().dot(Vec3::new(
                self.enemies[index].angle.sin(),
                0.,
                self.enemies[index].angle.cos(),
            )) >= 0.35
            && match target {
                Target::Defense(id) => self.defense_clear(self.enemies[index].center(), id),
                _ => clear_path(&self.world.obstacles, pos, obj, 0.05, 1.07),
            }
            && (!horde_human(target) || obj.y < height * 0.78)
        {
            let from = pos + Vec3::Y * (height * 0.58);
            let body = self.target_body(target);
            if let Some(shield) = self.shield_crossing(from, body, false) {
                self.artifact_hit(shield, damage, false, from);
                return;
            }
            let dir = (body - from).normalize_or_zero();
            let (point, dir) = self
                .defense_melee_contact(self.enemies[index].center(), target)
                .unwrap_or((body - dir * 0.34, dir));
            self.emit(
                "clash",
                Event {
                    pos: point,
                    a: dir,
                    style: kind,
                    color: "#ff9154".into(),
                    actor: Some(self.enemies[index].id),
                    ..Default::default()
                },
            );
            self.harm(target, damage, pos, false)
        }
    }
    // Keep the body turned toward a visible pursuer on a short sidestep.
    // A long escape, ground hazard or lost contact still warrants a sprint.
    fn horde_return_fire(&self, z: &Enemy, foe: Target) -> bool {
        z.d.shot.is_some()
            && z.cd <= 0.45
            && z.moving_to_cover()
            && z.awareness.contact == Some(foe)
            && z.awareness.observed(self.time).is_some()
            && z.plan.is_some_and(|p| dist(p, z.pos) < 7.5)
            && dist(z.pos, self.target_pos(foe)) <= z.d.range
            && z.heading_error(self.target_pos(foe) - z.pos).abs() < 1.05
            && !self.hazard_at(z.pos, z.d.radius, z.ally)
    }

    fn pursue(&mut self, index: usize, dt: f32, attack_target: Option<Target>) {
        let z = self.enemies[index].clone();
        let focus = horde_priorities(&z.kind);
        let r = z.d.radius;
        let Some(goal) = z.plan else { return };
        // Visible opponents can move more than one body length between route
        // decisions. Keep the waypoint for blocked sight and flanking only.
        let toward = z
            .via
            .or_else(|| {
                attack_target
                    .filter(|_| z.tactic == Tactic::Attack)
                    .map(|a| self.target_pos(a))
            })
            .unwrap_or(goal);
        let gap = dist(z.pos, toward);
        let ranged = z.d.shot.is_some();
        let clear_shot = ranged
            && attack_target
                .is_some_and(|t| self.horde_shot_clear(&z, z.pos, t, self.target_pos(t)));
        let reached = if z.via.is_some() {
            crate::space::WAYPOINT_REACH
        } else if z.tactic == Tactic::Attack {
            let normal = horde_standoff(&z, focus)
                + if ranged {
                    self.pace_bias(&z, &z.awareness, attack_target)
                } else {
                    0.
                };
            if ranged && attack_target.is_some() && !clear_shot {
                // Never stop at weapon range while the weapon is obstructed.
                crate::space::WAYPOINT_REACH
            } else if attack_target == Some(Target::Core) {
                let standoff = self.siege_distance(&z).unwrap_or(normal);
                if gap <= standoff
                    && !visible_segment(
                        &self.world.obstacles,
                        z.center(),
                        self.target_body(Target::Core),
                        0.025,
                    )
                {
                    // Weapon range only matters once the core can be hit.
                    crate::space::WAYPOINT_REACH
                } else {
                    standoff
                }
            } else {
                normal
            }
        } else if self.mode == "defesa"
            && z.tactic == Tactic::Flank
            && z.d.shot.is_none()
            && matches!(attack_target, Some(Target::Core | Target::Defense(_)))
        {
            // Close the last step to a reserved striking position.
            0.12
        } else {
            HORDE_POSITION_REACH
        };
        let mut delta = if gap > reached {
            flat(toward - z.pos).normalize_or_zero()
        } else {
            Vec3::ZERO
        };
        if let Some(target) = attack_target
            .filter(|&target| z.tactic == Tactic::Attack && z.via.is_none() && horde_human(target))
        {
            let pos = self.target_pos(target);
            let to = flat(pos - z.pos).normalize_or_zero();
            let side = Vec3::new(to.z, 0., -to.x);
            if ranged && clear_shot {
                delta *= ((gap - reached) / 1.5).clamp(0., 1.);
            }
            // Hold the chosen lane while moving. If a wall or teammate
            // closes it, try the other side without throwing away a shot.
            let lateral = flat(z.velocity).dot(side);
            let sign = if !ranged {
                (self.time * (0.66 + z.phase * 0.061) + z.phase)
                    .sin()
                    .signum()
            } else if lateral.abs() > 0.35 {
                lateral.signum()
            } else if z.phase.sin() >= 0. {
                1.
            } else {
                -1.
            };
            let amount = if ranged && gap <= reached + 2. {
                (0.72 + focus.flank as f32 * 0.006 - focus.defend as f32 * 0.003).clamp(0.5, 0.92)
            } else if gap > 3. && z.rush <= 0. {
                0.27
            } else {
                0.
            };
            if amount > 0. {
                for dir in [side * sign, -side * sign] {
                    let shift = dir * amount;
                    let end = z.pos + shift * 1.5;
                    if self.world.can_stand_height(end, r, z.d.height)
                        && clear_path_body(
                            &self.world.obstacles,
                            z.pos,
                            end,
                            path_radius(r),
                            z.pos.y,
                            z.d.height,
                        )
                        && (!clear_shot || self.horde_shot_clear(&z, end, target, pos))
                    {
                        delta += shift;
                        break;
                    }
                }
            }
            if ranged && gap < z.d.range * 0.38 && !self.relentless(&z) {
                delta -= to * 0.78;
            }
            if !ranged && z.kind != "bomba" && gap < z.d.range + 1.85 {
                let focus = if z.wind > 0. { z.last_aim } else { toward };
                delta = z.close_approach(focus, self.time);
            }
        }
        for &target in self.horde_players() {
            let pos = self.target_pos(target);
            let gap = dist(pos, z.pos);
            if !self.horde_hidden(target)
                && (!self.duo_garden() || self.target_alive(target))
                && gap < r + 0.38
                && gap > 0.001
                && pos.y < 1.
            {
                delta += flat(z.pos - pos) / gap * (r + 0.38 - gap) * 2.5;
            }
        }
        let flee =
            z.evading(self.time) || matches!(z.tactic, Tactic::Cover | Tactic::Retreat) && gap > 1.;
        let counter = clear_shot && attack_target.is_some_and(|t| self.horde_return_fire(&z, t));
        let rushing = z.rush > 0. || !counter && (flee || self.time < z.motion.sprint_until);
        let running_to_goal = z.rush > 0.
            || rushing
                && (z.moving_to_cover()
                    || z.via.is_some()
                    || z.tactic == Tactic::Flank
                        && !(ranged && attack_target.is_some() && self.relentless(&z)));
        let face = if let Some(jump) = z.motion.jump {
            jump.heading()
        } else if z.wind > 0. {
            flat(z.last_aim - z.pos)
        } else if (running_to_goal
            || z.garden_march.is_some_and(|march| march.following)
                && attack_target == Some(Target::Core))
            && delta.length_squared() > 0.01
        {
            delta
        } else if let Some(target) = attack_target {
            flat(self.target_pos(target) - z.pos)
        } else if delta.length() > 0.06 {
            delta
        } else {
            flat(goal - z.pos)
        };
        let turn = z.heading_error(face);
        let turn_speed = 4.7 + z.phase.sin() * 0.7;
        let basic = if z.tactic == Tactic::Patrol {
            z.d.speed
        } else if ranged {
            z.d.speed * 1.2
        } else {
            z.d.speed * 1.33
        };
        let dash = match z.kind.as_str() {
            "sprinter" => 8.6,
            "ninja" | "bomba" | "mineiro" => 7.75,
            "bruto" | "escudo" | "ferreiro" => 4.95,
            "maquinista" => 6.5,
            _ if z.d.boss => 5.65,
            _ if ranged => 5.6,
            _ => 6.5,
        };
        let pace = if z.rush > 0. {
            (z.d.speed * 3.4).max(dash).min(12.)
        } else if counter {
            // Move briskly across the lane even during a long bow draw.
            // Travel still caps backward steps and brakes before a turn.
            basic.max(dash * 0.78)
        } else if rushing {
            dash * (1. + 0.06 * z.phase.sin())
        } else {
            basic
        };
        let mut speed = pace
            * self.d.speed
            * z.scale
            * (if z.speed_up > 0. { 1.23 } else { 1. })
            * (if z.slow > 0. { 0.52 } else { 1. });
        if z.wind > 0. {
            if ranged {
                speed *= if flee { 0.89 } else { 0.62 };
            } else {
                speed = speed.min(5.15);
            }
        }
        speed *= z.travel_pace();
        let desired = delta.clamp_length_max(1.) * speed;
        self.enemies[index].angle += turn.clamp(-turn_speed * dt, turn_speed * dt);
        self.travel(Target::Enemy(index), desired, speed, rushing, dt);
    }
    /// Continue a jump already committed, including in the result view.
    pub(crate) fn advance_air(&mut self, i: usize, dt: f32, time: f32) -> bool {
        let z = &mut self.enemies[i];
        if z.d.fly {
            let desired = FLIGHT_CENTER + FLIGHT_BOB * (time * 3.5 + z.phase).sin();
            let ceiling = ceiling_height(
                &self.world.obstacles,
                z.pos,
                z.d.radius + 0.17,
                z.d.height,
                0.,
            );
            z.pos.y = desired.min(ceiling.max(0.));
        }
        if let Some(l) = &mut z.leap {
            l.elapsed += dt;
            let t = ((l.elapsed - 0.32) / 1.12).clamp(0., 1.);
            z.pos = l.at(t);
            if t >= 1. {
                z.leap = None;
                z.pos.y = 0.;
                z.cd = 0.9;
                let at = z.pos;
                self.npc_sound(Target::Enemy(i), "npc_land", 1., Some(at));
            }
            return true;
        }
        false
    }

    pub(crate) fn update_enemies(&mut self, dt: f32) {
        let train = self.mode == "treino";
        let hidden = self.hidden();
        let n = self.enemies.len();
        for i in 0..n {
            let z = &mut self.enemies[i];
            if z.hp <= 0. {
                continue;
            }
            let winding = z.wind > 0.;
            countdown(
                &mut [
                    &mut z.hit,
                    &mut z.show_hp,
                    &mut z.wind,
                    &mut z.cd,
                    &mut z.close_cd,
                    &mut z.combo_cd,
                    &mut z.slow,
                    &mut z.speed_up,
                    &mut z.frozen,
                    &mut z.poison,
                    &mut z.rush,
                    &mut z.repath,
                    &mut z.ability,
                    &mut z.marked,
                ],
                dt,
            );
            z.special = (z.special - dt * 1.35).max(0.);
            z.attack = (z.attack - dt * 3.2).max(0.);
            if !winding && z.attack <= 0. {
                z.boss_melee = false;
            }
            self.tick_burn(i, dt);
            let z = &mut self.enemies[i];
            if z.hp <= 0. {
                continue;
            }
            z.moving = 0.;
            z.running = 0.;
            if self.advance_air(i, dt, self.time) {
                continue;
            }
            let z = &mut self.enemies[i];
            if z.burrow > 0. {
                let goal = self.enemies[i]
                    .plan
                    .or_else(|| self.enemies[i].awareness.memory(self.time))
                    .unwrap_or(self.enemies[i].pos);
                let z = &mut self.enemies[i];
                z.burrow = (z.burrow - dt).max(0.);
                let delta = flat(goal - z.pos);
                if delta.length() > 1.65 {
                    self.world.move_body(
                        &mut z.pos,
                        delta.normalize_or_zero() * dt * 8.,
                        z.d.radius,
                        0.,
                    )
                }
                if z.burrow <= 0. {
                    let pos = z.pos;
                    z.cd = 0.42;
                    self.burst(pos + Vec3::Y * 0.3, 20, "#c68238")
                }
                continue;
            }
            if z.frozen > 0. {
                if z.boss_combo.as_ref().is_some_and(|combo| !combo.recovering) {
                    self.recover_boss_combo(i, false);
                }
                let z = &mut self.enemies[i];
                if winding && z.boss_melee && z.wind <= 0. {
                    z.boss_melee = false;
                    z.cd = z.cd.max(0.6);
                }
                self.freeze_movement(Target::Enemy(i), dt);
                continue;
            }
            if train && !self.mission.moving {
                if !hidden {
                    let d = self.player.pos - z.pos;
                    z.angle = d.x.atan2(d.z);
                }
                z.velocity = Vec3::ZERO;
                continue;
            }
            if z.boss_combo.is_some() {
                self.update_boss_combo(i, winding, dt);
                continue;
            }
            if !winding && z.boss_melee && z.attack > 0. {
                // Finish the committed impact pose before turning again.
                z.velocity = Vec3::ZERO;
                continue;
            }
            if self.enemies[i].repath <= 0.
                || self.enemies[i].plan.is_none()
                || self.enemies[i]
                    .awareness
                    .contact
                    .is_some_and(|t| !self.target_alive(t))
            {
                self.choose_horde_plan(i);
            }
            if winding {
                let z = &self.enemies[i];
                if z.boss_melee {
                    // The circle and attack direction stay where the boss
                    // committed them, even if the player moves or vanishes.
                    if z.wind <= 0. {
                        self.finish_attack(i);
                    } else {
                        let z = &mut self.enemies[i];
                        let turn = z.heading_error(z.last_aim - z.pos);
                        let turn_speed = 1.15 * std::f32::consts::PI / z.melee_windup();
                        z.angle += turn.clamp(-turn_speed * dt, turn_speed * dt);
                        z.velocity = Vec3::ZERO;
                    }
                    continue;
                }
                if z.target.is_some_and(|t| self.horde_hidden(t)) {
                    self.enemies[i].wind = 0.;
                    self.enemies[i].target = None;
                    continue;
                }
                let live = self.target_of(i);
                let target = z.target;
                let remains = z.wind;
                if remains > 0.21 && live == target && target.is_some() {
                    self.enemies[i].last_aim = self.lead_point(i, target.unwrap(), remains);
                }
                if remains <= 0. {
                    self.finish_attack(i);
                    if self.enemies[i].valid() {
                        self.pursue(i, dt, live);
                    }
                } else if self.enemies[i].kind == "bomba" {
                    self.enemies[i].velocity = Vec3::ZERO;
                } else {
                    self.pursue(i, dt, live);
                }
                continue;
            }
            let target = self.target_of(i);
            let attack_target = target.filter(|&target| {
                target != Target::Core
                    || !self.enemies[i]
                        .garden_march
                        .is_some_and(|march| march.following)
            });
            if let Some(target) = attack_target {
                if self.try_boss_melee(i, target) || self.try_boss_combo(i, target) {
                    continue;
                }
                let target_pos = self.target_pos(target);
                let z = &self.enemies[i];
                let gap = self.attack_gap(z.pos, target);
                let body = self.target_body(target);
                let clear = if z.d.shot.is_some() {
                    self.horde_shot_clear(z, z.pos, target, target_pos)
                } else {
                    match target {
                        Target::Defense(id) => self.defense_clear(z.center(), id),
                        _ => visible_segment(&self.world.obstacles, z.center(), body, 0.025),
                    }
                };
                if z.ability <= 0.
                    && !(z.boss_melee && z.attack > 0.)
                    && (!matches!(target, Target::Defense(_))
                        || z.d.boss
                        || matches!(
                            z.kind.as_str(),
                            "medico" | "roqueiro" | "cartografo" | "capitao"
                        ))
                    && z.motion.jump.is_none()
                    && (clear
                        || matches!(
                            z.kind.as_str(),
                            "medico" | "roqueiro" | "cartografo" | "capitao"
                        ))
                {
                    self.use_ability(i, target, gap);
                }
                let z = &self.enemies[i];
                if z.leap.is_some() || z.burrow > 0. {
                    continue;
                }
                let delta = target_pos - z.pos;
                let turn = z.heading_error(delta);
                if gap <= z.d.range
                    && clear
                    && z.cd <= 0.
                    && turn.abs() < 0.45
                    && (!z.moving_to_cover() || self.horde_return_fire(z, target))
                    && (z.d.shot.is_some()
                        || z.motion.jump.is_none() && !z.evading(self.time)
                        || gap < z.d.range * 0.81)
                {
                    self.start_attack(i, target);
                }
            }
            // Buffing/healing nearby teammates needs no sight of the player.
            else if self.enemies[i].ability <= 0.
                && matches!(
                    self.enemies[i].kind.as_str(),
                    "medico" | "roqueiro" | "cartografo"
                )
            {
                let p = self.enemies[i].plan.unwrap_or(self.enemies[i].pos);
                self.use_ability(i, Target::Core, dist(p, self.enemies[i].pos));
            }
            if self.enemies[i].kind != "bomba" || self.enemies[i].wind <= 0. {
                self.pursue(i, dt, target);
            }
        }
    }
}

#[cfg(test)]
mod duo_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn focus_case(kind: &str, mode: &str, gap: f32) -> (Game, usize) {
        let mut g = Game::new(
            Config {
                mode: mode.into(),
                ..Default::default()
            },
            41,
        );
        g.world.obstacles.clear();
        g.enemies.clear();
        g.allies.clear();
        g.fields.clear();
        g.defenses.clear();
        g.time = 10.;
        g.mission.moving = true;
        g.player.pos = Vec3::Z * (gap * 0.5);
        let index = g.add_enemy(kind, -Vec3::Z * (gap * 0.5));
        let z = &mut g.enemies[index];
        z.angle = 0.;
        z.ability = 100.;
        z.cd = 0.;
        z.awareness = Awareness {
            last_seen: Some(g.player.pos),
            contact: Some(Target::Player),
            has_visual: true,
            seen_at: g.time,
            react_at: 0.,
            ..Default::default()
        };
        (g, index)
    }

    #[test]
    fn horde_melee_defense_clash_starts_outside_the_wide_face() {
        for (side, yaw) in [(Vec3::X, 0.), (Vec3::Z, std::f32::consts::FRAC_PI_2)] {
            let (mut g, i) = focus_case("bruto", "treino", 8.);
            let dir = -side;
            g.enemies[i].pos = side * 2.7;
            g.enemies[i].angle = dir.x.atan2(dir.z);
            g.deploy(Defense::new(DefenseKind::Wall, Vec3::ZERO, yaw, true, 0));
            g.events.clear();
            g.enemies[i].target = Some(Target::Defense(g.defenses[0].id));
            let hp = g.defenses[0].hp;
            let expected = g.enemies[i].d.damage * g.d.damage;
            g.finish_attack(i);
            assert!((g.defenses[0].hp - (hp - expected)).abs() < 0.001);
            let clash = g.events.iter().find(|e| e.kind == "clash").unwrap();
            assert!((1.65..1.72).contains(&clash.pos.dot(side)));
            assert!(wall_distance(&g.world.obstacles, clash.pos, side, 0.4, 0.) > 0.39);
        }
    }

    #[test]
    fn wounded_gunner_finishes_withdrawal_at_the_actual_movement_margin() {
        let (mut g, i) = focus_case("cuspidor", "treino", 10.);
        let z = &mut g.enemies[i];
        z.hp *= 0.2;
        z.damage_at = g.time;
        z.motion.evade_until = g.time + 1.2;
        z.tactic = Tactic::Retreat;
        z.tactic_until = g.time + 1.2;
        z.plan = Some(z.pos + Vec3::X * 0.65);
        g.choose_horde_plan(i);
        let z = &g.enemies[i];
        assert_ne!(z.tactic, Tactic::Retreat);
        assert_ne!(z.tactic, Tactic::Cover);
        assert!(!z.evading(g.time));
        g.update_enemies(1. / 45.);
        assert!(g.enemies[i].wind > 0.);
    }

    #[test]
    fn horde_gunner_can_shoot_while_moving_sideways_to_cover() {
        let (mut g, i) = focus_case("cuspidor", "treino", 10.);
        let z = &mut g.enemies[i];
        z.hp *= 0.27;
        z.damage_at = g.time;
        z.motion.evade_until = g.time + 1.2;
        z.repath = 0.6;
        z.tactic = Tactic::Retreat;
        z.tactic_until = g.time + 1.;
        z.plan = Some(z.pos + Vec3::X * 4.);
        g.update_enemies(1. / 45.);
        assert!(g.enemies[i].wind > 0.);
        assert!(g.enemies[i].velocity.x > 0.);
    }

    #[test]
    fn horde_gunner_aims_over_low_cover_and_checks_the_wall_again_at_release() {
        let (mut g, i) = focus_case("cuspidor", "infinito", 10.);
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 3.,
            w: 2.5,
            d: 0.5,
            h: 1.32,
            base: 0.,
            shape: 0,
        });
        let z = &g.enemies[i];
        assert!(g.sees(z, Target::Player, 25.));
        assert_eq!(
            g.horde_shot_aim(z, z.pos, Target::Player, g.player.pos),
            Some(g.eye())
        );
        g.start_attack(i, Target::Player);
        g.finish_attack(i);
        assert!(g.bullets[0].v.y > 0.);
        g.player.invulnerable = 0.;
        g.player.shield = 0.;
        let hp = g.player.hp;
        for _ in 0..90 {
            g.update_shots(1. / 45.);
            if g.bullets.is_empty() {
                break;
            }
        }
        assert!(g.bullets.is_empty() && g.player.hp < hp);
        g.start_attack(i, Target::Player);
        g.world.obstacles[0].h = 3.;
        assert!(!g.sees(&g.enemies[i], Target::Player, 25.));
        g.finish_attack(i);
        assert!(g.bullets.is_empty());
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn farm_gunner_moves_out_from_low_cover_and_returns_fire() {
        let (mut g, i) = focus_case("cuspidor", "infinito", 14.);
        g.world = data()
            .maps
            .iter()
            .find(|m| m.id == "fazenda")
            .unwrap()
            .clone();
        // West lane. The bale at (-4.55, 2.90) screens the muzzle, not the eyes.
        g.player.pos = Vec3::new(-4.7, 0., 15.2);
        let start = Vec3::new(-4.7, 0., 1.2);
        g.enemies[i].pos = start;
        g.enemies[i].awareness = Awareness::default();
        let z = &g.enemies[i];
        assert!(g.world.can_stand_height(start, z.d.radius, z.d.height));
        assert!(g.world.can_stand_height(g.player.pos, 0.38, 1.93));
        assert!(line_of_sight(
            &g.world.obstacles,
            g.eye(),
            Game::observer_eye(z)
        ));
        assert!(g.sees(z, Target::Player, 25.));
        assert!(!g.horde_shot_clear(z, start, Target::Player, g.player.pos));
        for _ in 0..45 * 6 {
            g.time += 1. / 45.;
            g.update_enemies(1. / 45.);
            if !g.bullets.is_empty() {
                break;
            }
        }
        assert!(!g.bullets.is_empty());
        assert!(dist(g.enemies[i].pos, start) > 0.4);
    }

    #[test]
    fn horde_gunner_reopens_a_muzzle_lane_behind_low_cover() {
        let (mut g, i) = focus_case("cuspidor", "infinito", 10.);
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -3.4,
            w: 2.5,
            d: 0.5,
            h: 1.32,
            base: 0.,
            shape: 0,
        });
        let z = &g.enemies[i];
        assert!(g.sees(z, Target::Player, 25.));
        assert!(!g.horde_shot_clear(z, z.pos, Target::Player, g.player.pos));
        g.choose_horde_plan(i);
        let z = &g.enemies[i];
        assert_eq!(z.tactic, Tactic::Flank);
        assert!(g.horde_shot_clear(z, z.plan.unwrap(), Target::Player, g.player.pos));
        for _ in 0..45 * 6 {
            g.time += 1. / 45.;
            g.update_enemies(1. / 45.);
            assert!(!matches!(
                g.enemies[i].tactic,
                Tactic::Cover | Tactic::Retreat
            ));
            if !g.bullets.is_empty() {
                break;
            }
        }
        assert!(
            !g.bullets.is_empty(),
            "gunner never regained its firing lane"
        );
    }

    #[test]
    fn guard_uses_an_alternate_approach_when_the_direct_route_stalls() {
        let (mut g, i) = focus_case("marujo", "defesa", 10.);
        g.core.pos = g.player.pos;
        g.player.hp = 0.;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -3.7,
            w: 2.5,
            d: 0.5,
            h: 4.,
            base: 0.,
            shape: 0,
        });
        g.enemies[i].stuck_time = 0.9;
        let start = g.enemies[i].pos;
        g.choose_horde_plan(i);
        let z = &g.enemies[i];
        assert_eq!(g.target_of(i), Some(Target::Core));
        assert_eq!(z.tactic, Tactic::Flank);
        let alternate = z.plan.unwrap();
        assert!(dist(alternate, start) > HORDE_POSITION_REACH);
        assert!(clear_path_body(
            &g.world.obstacles,
            start,
            alternate,
            path_radius(z.d.radius),
            0.,
            z.d.height
        ));
        g.time += 0.25;
        g.choose_horde_plan(i);
        assert_eq!(g.enemies[i].plan, Some(alternate));
    }

    #[test]
    fn wounded_horde_does_not_seek_a_pickup_it_cannot_collect() {
        let (mut g, i) = focus_case("cuspidor", "treino", 8.);
        g.enemies[i].hp *= 0.2;
        g.enemies[i].damage_at = g.time;
        let z = &g.enemies[i];
        let before = g.combat_spacing(z, &z.awareness, Some(Target::Player));
        assert!(before.is_some());
        g.pickups.clear();
        g.pickups.push(Pickup {
            id: 1,
            pos: z.pos - Vec3::Z * 4.,
            cool: 0.,
        });
        let z = &g.enemies[i];
        assert_eq!(
            g.combat_spacing(z, &z.awareness, Some(Target::Player)),
            before
        );
    }

    #[test]
    fn horde_focus_all_catalogue_types_pressure_player_and_core_without_abandoning_their_attacks() {
        for def in &data().zombies {
            let focus = horde_priorities(&def.id);
            assert_eq!(
                [
                    focus.assist,
                    focus.cover,
                    focus.push,
                    focus.defend,
                    focus.flank
                ]
                .into_iter()
                .map(u16::from)
                .sum::<u16>(),
                100,
                "{}",
                def.id
            );
            assert_eq!(
                focus.assist > 0,
                matches!(def.id.as_str(), "medico" | "roqueiro" | "cartografo")
            );

            let (mut g, i) = focus_case(&def.id, "infinito", def.range * 0.8);
            g.player.spawn_protection = 0.;
            g.player.invulnerable = 0.;
            g.player.shield = 0.;
            let hp = g.player.hp;
            g.update_enemies(1. / 60.);
            assert!(g.enemies[i].wind > 0., "{} did not attack in reach", def.id);
            let release = (g.enemies[i].wind * 60.).ceil() as usize + 2;
            for _ in 0..release {
                g.time += 1. / 60.;
                g.update_enemies(1. / 60.);
            }
            if def.shot.is_some() {
                assert!(
                    !g.bullets.is_empty(),
                    "{} prepared but never released a shot",
                    def.id
                );
            } else {
                assert!(
                    g.player.hp < hp,
                    "{} prepared but never dealt contact damage",
                    def.id
                );
            }

            let (mut g, i) = focus_case(
                &def.id,
                "treino",
                (def.range + 4.).max(if def.boss { 11. } else { 8. }),
            );
            g.update_enemies(1. / 60.);
            let z = &g.enemies[i];
            assert_eq!(z.wind, 0., "{} attacked outside reach", def.id);
            assert!(
                z.plan.is_some()
                    && z.velocity.length() > 0.01
                    && !matches!(z.tactic, Tactic::Retreat | Tactic::Cover),
                "{} did not approach the contact",
                def.id
            );

            let (mut g, i) = focus_case(&def.id, "defesa", def.range * 0.7);
            g.core.pos = g.player.pos;
            g.player.hp = 0.;
            g.enemies[i].awareness = Awareness::default();
            g.update_enemies(1. / 60.);
            assert!(g.enemies[i].wind > 0., "{} ignored the core", def.id);
            assert_eq!(g.enemies[i].target, Some(Target::Core));
        }
    }

    #[test]
    fn horde_support_does_not_wait_for_a_cooldown_with_an_ally_already_in_range() {
        for kind in ["medico", "roqueiro", "cartografo"] {
            let (mut g, i) = focus_case(kind, "defesa", 3.9);
            let mate = g.add_enemy("marujo", Vec3::new(2., 0., -0.6));
            g.enemies[mate].hp *= 0.5;
            g.enemies[mate].tactic = Tactic::Attack;
            g.enemies[i].ability = 2.;
            let focus = horde_priorities(kind);
            assert!(
                g.support_position(&g.enemies[i], focus, Some(g.player.pos))
                    .is_none(),
                "{kind}"
            );
            g.enemies[i].ability = 0.;
            let hp = g.enemies[mate].hp;
            g.use_ability(i, Target::Player, 3.9);
            assert!(
                g.enemies[mate].hp > hp || g.enemies[mate].speed_up > 0.,
                "{kind}"
            );
        }
    }

    #[test]
    fn horde_focus_support_follows_actual_need_and_then_rejoins_pressure() {
        for kind in ["medico", "roqueiro", "cartografo"] {
            let (mut g, i) = focus_case(kind, "treino", 10.);
            let mate = g.add_enemy("marujo", Vec3::new(2., 0., -3.));
            g.enemies[mate].hp *= 0.5;
            g.enemies[mate].tactic = Tactic::Attack;
            g.enemies[i].ability = 0.5;
            g.choose_horde_plan(i);
            let z = &g.enemies[i];
            assert_eq!(z.tactic, Tactic::Support, "{kind}");
            let p = z.plan.unwrap();
            assert!(dist(p, g.enemies[mate].pos) < 4.);
            assert!(dist(p, g.player.pos) > dist(g.enemies[mate].pos, g.player.pos));
            g.enemies[mate].hp = g.enemies[mate].hp_max;
            g.enemies[mate].speed_up = 4.;
            g.choose_horde_plan(i);
            assert_ne!(g.enemies[i].tactic, Tactic::Support, "{kind}");
        }
    }

    #[test]
    fn horde_focus_distinguishes_firing_range_and_keeps_relentless_enemies_advancing() {
        let (g, i) = focus_case("arqueiro", "treino", 20.);
        let sniper = &g.enemies[i];
        let (g2, j) = focus_case("cuspidor", "treino", 20.);
        let rifle = &g2.enemies[j];
        assert!(
            horde_standoff(sniper, horde_priorities(&sniper.kind)) / sniper.d.range
                > horde_standoff(rifle, horde_priorities(&rifle.kind)) / rifle.d.range
        );
        for kind in ["cuspidor", "almirante", "sucata", "matriarca", "faroleiro"] {
            let (mut g, i) = focus_case(kind, "infinito", 8.);
            let z = &mut g.enemies[i];
            z.damage_at = g.time;
            z.hp *= 0.2;
            z.motion.evade_until = g.time + 1.;
            g.choose_horde_plan(i);
            assert!(
                !matches!(g.enemies[i].tactic, Tactic::Cover | Tactic::Retreat),
                "{kind} fled despite relentless mode"
            );
        }
    }

    #[test]
    fn distant_horde_contact_prompts_advance_or_interception_before_attack_range() {
        for mode in ["infinito", "defesa"] {
            for (kind, expected) in [
                ("marujo", Tactic::Attack),
                ("ninja", Tactic::Flank),
                ("cuspidor", Tactic::Attack),
            ] {
                let (mut g, i) = focus_case(kind, mode, 26.);
                // One of the guards assigned to engage the player, rather
                // than the more distant core.
                g.core.pos = Vec3::Z * 20.;
                let z = &mut g.enemies[i];
                z.id = 3;
                z.awareness = Awareness::default();
                z.hp *= 0.2;
                z.damage_at = g.time;
                z.motion.evade_until = g.time + 1.;
                let start = z.pos;
                let z = &g.enemies[i];
                assert!(!g.sees(z, Target::Player, z.d.range));
                g.choose_horde_plan(i);
                assert!(g.enemies[i].awareness.has_visual, "{kind} in {mode}");
                assert!(g.enemies[i].awareness.react_at > g.time);
                g.time = g.enemies[i].awareness.react_at + 0.001;
                g.choose_horde_plan(i);
                assert_eq!(g.target_of(i), Some(Target::Player));
                assert_eq!(g.enemies[i].tactic, expected, "{kind} in {mode}");
                let goal = g.enemies[i].plan.unwrap();
                assert!(dist(goal, g.player.pos) < dist(start, g.player.pos));
                assert!(g.enemies[i].motion.sprint_until > g.time);
                for _ in 0..30 {
                    g.time += 1. / 60.;
                    g.update_enemies(1. / 60.);
                    let z = &g.enemies[i];
                    assert!(dist(z.pos, g.player.pos) > z.d.range);
                    assert_eq!(z.wind, 0.);
                    assert!(g.bullets.is_empty());
                    assert!(!matches!(z.tactic, Tactic::Cover | Tactic::Retreat));
                }
                assert!(dist(g.enemies[i].pos, g.player.pos) < 24.);
            }
        }
    }

    #[test]
    fn distant_horde_cannot_observe_a_concealed_player() {
        for hidden_plant in [None, Some("pitaya"), Some("dioneia")] {
            let (mut g, i) = focus_case("marujo", "infinito", 26.);
            assert_eq!(g.target_of(i), Some(Target::Player));
            g.noises.clear();
            if let Some(plant) = hidden_plant {
                g.hero = data().plants.iter().find(|p| p.id == plant).unwrap();
                g.player.bonus_time = 2.;
                assert!(g.hidden());
            } else {
                g.world.obstacles.push(Obstacle {
                    x: 0.,
                    z: 0.,
                    w: 10.,
                    d: 1.,
                    h: 4.,
                    base: 0.,
                    shape: 0,
                });
            }
            assert_eq!(g.target_of(i), None);
            g.enemies[i].awareness = Awareness::default();
            g.choose_horde_plan(i);
            let a = &g.enemies[i].awareness;
            assert!(!a.has_visual);
            assert!(a.last_seen.is_none());
            assert_eq!(g.target_of(i), None);
        }
    }

    #[test]
    fn horde_interception_can_climb_an_open_stair_without_a_jump() {
        let (mut g, i) = focus_case("bruto", "defesa", 8.);
        g.world.walkable.clear();
        for n in 0..7 {
            g.world.walkable.push(g.world.obstacles.len());
            g.world.obstacles.push(Obstacle {
                x: 0.,
                z: if n == 6 { 3.125 } else { n as f32 * 0.75 - 3. },
                w: 4.,
                d: if n == 6 { 4. } else { 0.75 },
                h: 0.22 * (n + 1) as f32,
                base: 0.,
                shape: 0,
            });
        }
        // Every third attacker may pursue a visible player more than 5 m
        // away. The rest are deliberately sent toward the sprout.
        g.enemies[i].id = 3;
        g.enemies[i].pos = -Vec3::Z * 4.75;
        g.core.pos = Vec3::X * 22.;
        g.player.pos = Vec3::new(0., 1.54, 4.);
        g.player.spawn_protection = 0.;
        g.enemies[i].awareness.last_seen = Some(g.player.pos);
        assert_eq!(g.target_of(i), Some(Target::Player));
        let start = g.enemies[i].pos;
        assert_eq!(g.world.terrain_height(start, g.enemies[i].d.radius), 0.);
        assert!(g.direct_horde_path(&g.enemies[i], g.player.pos));
        assert!(
            g.horde_recovery_point(&g.enemies[i], g.player.pos, None)
                .unwrap()
                .y
                > 0.
        );
        for tick in 0..180 {
            if tick % 8 == 0 {
                g.choose_horde_plan(i);
            }
            g.pursue(i, 1. / 45., g.target_of(i));
            g.time += 1. / 45.;
            let z = &g.enemies[i];
            if z.pos.y >= 1.53 && z.grounded() {
                assert!(g.direct_horde_path(z, start));
                return;
            }
        }
        let z = &g.enemies[i];
        panic!("pursuer at {:?}, {:?} via {:?} to {:?}", z.pos, z.tactic, z.via, z.plan);
    }

    #[test]
    fn horde_interception_takes_the_open_flank_when_a_wall_cuts_the_preferred_lane() {
        let (mut g, i) = focus_case("ninja", "infinito", 12.);
        let z = &g.enemies[i];
        let preferred = g.intercept(z, g.player.pos, Vec3::ZERO).unwrap();
        let halfway = z.pos.lerp(preferred, 0.5);
        g.world.obstacles.push(Obstacle {
            x: halfway.x,
            z: halfway.z,
            w: 0.8,
            d: 0.8,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        assert!(g.world.can_stand_height(preferred, z.d.radius, z.d.height));

        g.choose_horde_plan(i);
        let runner = &g.enemies[i];
        assert_eq!(runner.tactic, Tactic::Flank);
        assert!(runner.plan.unwrap().x * preferred.x < 0.);
        assert!(runner.via.is_none());
    }

    #[test]
    fn horde_interception_keeps_a_detour_when_all_direct_lanes_are_blocked() {
        let (mut g, i) = focus_case("ninja", "infinito", 12.);
        let z = &g.enemies[i];
        let preferred = g.intercept(z, g.player.pos, Vec3::ZERO).unwrap();
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.,
            w: 8.,
            d: 0.8,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        assert_eq!(g.intercept(z, g.player.pos, Vec3::ZERO), Some(preferred));
    }

    #[test]
    fn horde_focus_prefers_an_interception_for_ninja_and_cover_for_a_wounded_gunner() {
        for (kind, expected) in [("ninja", Tactic::Flank), ("bruto", Tactic::Attack)] {
            let (mut g, i) = focus_case(kind, "treino", 8.);
            g.choose_horde_plan(i);
            assert_eq!(g.enemies[i].tactic, expected, "{kind}");
        }
        let (mut g, i) = focus_case("cuspidor", "treino", 10.);
        let z = &mut g.enemies[i];
        z.damage_at = g.time;
        z.hp *= 0.60;
        g.choose_horde_plan(i);
        assert!(matches!(
            g.enemies[i].tactic,
            Tactic::Cover | Tactic::Retreat
        ));
    }

    fn boss_case(kind: &str, form: u8, plant: &str) -> (Game, usize) {
        let mut g = Game::new(
            Config {
                mode: "infinito".into(),
                plant: plant.into(),
                ..Default::default()
            },
            19,
        );
        g.world.obstacles.clear();
        g.enemies.clear();
        g.fields.clear();
        g.bullets.clear();
        g.events.clear();
        g.player.pos = Vec3::Z * 8.;
        g.player.velocity = Vec3::ZERO;
        let index = g.add_enemy(kind, Vec3::ZERO);
        g.enemies[index].form = form;
        g.enemies[index].angle = 0.;
        (g, index)
    }

    fn assert_boss_pattern(g: &Game, index: usize, count: usize) {
        assert_eq!(g.fields.len(), count);
        let z = &g.enemies[index];
        for (i, f) in g.fields.iter().enumerate() {
            assert_eq!(f.owner, z.id);
            assert!(f.life >= 0.95 && f.damage > 0.);
            for other in &g.fields[..i] {
                assert!(
                    dist(f.pos, other.pos) + 0.001 >= f.r + other.r,
                    "{} circles overlap: {:?} and {:?}",
                    z.kind,
                    f.pos,
                    other.pos,
                );
            }
        }
    }

    #[test]
    fn admiral_switches_reinforcements_to_broadside_then_v_barrage() {
        for (form, count) in [(0, 0), (1, 3), (2, 5)] {
            let (mut g, i) = boss_case("almirante", form, "abacaxi");
            g.use_ability(i, Target::Player, 8.);
            assert_boss_pattern(&g, i, count);
            if form == 0 {
                assert!(g.enemies.iter().any(|z| z.kind == "marujo"));
            } else {
                assert_eq!(g.enemies.len(), 1);
                assert!(g.fields.iter().any(|f| dist(f.pos, g.player.pos) < 0.01));
                assert!(g.enemies[i].cd > g.fields.iter().map(|f| f.life).fold(0., f32::max));
                if form == 1 {
                    assert!(g.fields.iter().all(|f| (f.pos.z - 8.).abs() < 0.01));
                } else {
                    assert!(g.fields.iter().any(|f| f.pos.z > 12.));
                }
            }
        }
    }

    #[test]
    fn sucata_approaches_before_jumping_and_leaves_a_free_side_of_the_sprout() {
        let (mut g, i) = boss_case("sucata", 0, "abacaxi");
        g.mode = "defesa".into();
        g.core.pos = Vec3::Z * 15.;
        g.enemies[i].pos = -Vec3::Z * 16.;
        g.use_ability(i, Target::Core, 31.);
        assert!(g.enemies[i].leap.is_none());
        assert!(g.fields.is_empty());
        g.enemies[i].pos = Vec3::ZERO;
        g.enemies[i].ability = 0.;
        g.use_ability(i, Target::Core, 15.);
        let boss = &g.enemies[i];
        let landing = boss.leap.as_ref().unwrap().to;
        let offset = dist(landing, g.core.pos);
        assert!(offset >= boss.d.radius + 0.55 && offset <= boss.d.range);
        assert_eq!(g.fields[0].pos, landing);
        assert!(offset < g.fields[0].r);
        assert!(dist(landing, boss.pos) <= 18.);
    }

    #[test]
    fn sucata_changes_landing_and_telegraphs_its_secondary_impacts() {
        for (form, count) in [(0, 1), (1, 2), (2, 3)] {
            let (mut g, i) = boss_case("sucata", form, "abacaxi");
            g.use_ability(i, Target::Player, 8.);
            assert_boss_pattern(&g, i, count);
            let landing = g.enemies[i].leap.as_ref().unwrap().to;
            assert_eq!(landing, g.fields[0].pos);
            assert_eq!(g.fields[0].life, 1.44);
            assert!(g.fields[1..].iter().all(|f| f.life > 1.44));
            match form {
                0 => assert_eq!(landing, g.player.pos),
                1 => {
                    assert!(landing.x.abs() > 6.);
                    assert!(dist(g.fields[1].pos, g.player.pos) < 0.01);
                }
                _ => {
                    assert!(landing.z > g.player.pos.z);
                    assert!(g.fields.iter().all(|f| f.pos.x.abs() < 0.01));
                }
            }
        }
    }

    #[test]
    fn sucata_stays_below_a_roof_and_marks_the_reactor_vents() {
        let (mut g, i) = boss_case("sucata", 2, "abacaxi");
        g.player.pos = Vec3::Z * 4.;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 4.,
            w: 14.,
            d: 20.,
            h: 6.,
            base: 4.3,
            shape: 0,
        });
        g.use_ability(i, Target::Player, 4.);
        assert!(g.enemies[i].leap.is_none());
        assert_boss_pattern(&g, i, 3);
        assert_eq!(g.fields[0].pos, Vec3::ZERO);
        assert!(g.enemies[i].cd > g.fields[2].life);
    }

    #[test]
    fn matriarch_has_cross_hollow_crown_and_delayed_diagonal_spires() {
        for (form, count) in [(0, 5), (1, 6), (2, 5)] {
            let (mut g, i) = boss_case("matriarca", form, "abacaxi");
            g.use_ability(i, Target::Player, 8.);
            assert_boss_pattern(&g, i, count);
            assert!(g.fields.iter().all(|f| f.kind == "spires"));
            let center = g.fields.iter().find(|f| dist(f.pos, g.player.pos) < 0.01);
            match form {
                0 => assert!(center.is_some()),
                1 => {
                    assert!(center.is_none());
                    assert!(g
                        .fields
                        .iter()
                        .all(|f| dist(f.pos, g.player.pos) > f.r + 3.));
                }
                _ => {
                    let center = center.unwrap();
                    assert!(g.fields.iter().filter(|f| f.id != center.id).all(|f| {
                        let offset = f.pos - center.pos;
                        offset.x.abs() > 4. && offset.z.abs() > 4. && f.life < center.life
                    }));
                }
            }
        }
    }

    #[test]
    fn lighthouse_rotates_the_line_and_then_sweeps_the_arc() {
        for (form, count) in [(0, 3), (1, 3), (2, 5)] {
            let (mut g, i) = boss_case("faroleiro", form, "abacaxi");
            g.use_ability(i, Target::Player, 8.);
            assert_boss_pattern(&g, i, count);
            match form {
                0 => assert!(g.fields.iter().all(|f| (f.pos.z - 8.).abs() < 0.01)),
                1 => assert!(g.fields.iter().all(|f| f.pos.x.abs() < 0.01)),
                _ => {
                    assert!(g.fields.windows(2).all(|pair| pair[0].life < pair[1].life));
                    assert!(g.fields[0].pos.z > g.fields[2].pos.z);
                    assert!(g.fields[4].pos.z > g.fields[2].pos.z);
                }
            }
        }
    }

    #[test]
    fn boss_barrage_respects_cover_and_waits_for_previous_warning_circles() {
        let (mut g, i) = boss_case("almirante", 1, "abacaxi");
        g.world.obstacles.push(Obstacle {
            x: 4.2,
            z: 8.,
            w: 0.5,
            d: 8.,
            h: 4.,
            base: 0.,
            shape: 0,
        });
        g.use_ability(i, Target::Player, 8.);
        assert_boss_pattern(&g, i, 2);
        assert!(g.fields.iter().all(|f| f.pos.x <= 0.));

        // Simulate a health transition while its earlier munitions are in flight.
        g.enemies[i].form = 2;
        g.enemies[i].ability = 0.;
        g.use_ability(i, Target::Player, 8.);
        assert_boss_pattern(&g, i, 2);
        assert!(g.enemies[i].ability > 1.5);
    }

    #[test]
    fn distant_boss_contact_does_not_extend_bombardment_reach() {
        for kind in ["almirante", "matriarca", "faroleiro"] {
            let (mut g, i) = focus_case(kind, "infinito", 33.8);
            let z = &mut g.enemies[i];
            z.form = 2;
            z.ability = 0.;
            let start = z.pos;
            g.update_enemies(1. / 60.);
            let z = &g.enemies[i];
            assert_eq!(g.target_of(i), Some(Target::Player), "{kind}");
            assert_eq!(z.ability, 0.);
            assert_eq!(z.wind, 0.);
            assert!(g.fields.is_empty());
            assert!(dist(z.pos, g.player.pos) < dist(start, g.player.pos));
        }
    }

    #[test]
    fn boss_projectile_patterns_change_without_increasing_the_damage_budget() {
        for (kind, counts, spreads) in [
            ("almirante", [5, 5, 4], [0.316, 0.44, 0.38]),
            ("matriarca", [7, 6, 5], [0.474, 0.52, 0.43]),
            ("faroleiro", [3, 1, 3], [0.158, 0., 0.30]),
        ] {
            let mut baseline = 0.;
            for form in 0..=2 {
                let (mut g, i) = boss_case(kind, form, "abacaxi");
                g.start_attack(i, Target::Player);
                assert!(g.enemies[i].wind >= g.enemies[i].d.windup);
                g.finish_attack(i);
                assert_eq!(g.bullets.len(), counts[form as usize]);
                let launches: Vec<_> = g.events.iter().filter(|e| e.kind == "launch").collect();
                assert_eq!(launches.len(), g.bullets.len());
                for (launch, bullet) in launches.into_iter().zip(&g.bullets) {
                    assert_eq!(launch.actor, Some(g.enemies[i].id));
                    assert_eq!(launch.id, bullet.id);
                    assert_eq!(launch.a, bullet.pos);
                    assert_eq!(launch.b, bullet.v);
                    assert_eq!(launch.r, bullet.size);
                    assert_eq!(launch.name, bullet.kind);
                }
                let total = g.bullets.iter().map(|b| b.damage).sum::<f32>();
                let spread = g
                    .bullets
                    .iter()
                    .map(|b| b.v.x.atan2(b.v.z).abs())
                    .fold(0., f32::max);
                assert!(
                    (spread - spreads[form as usize]).abs() < 0.04,
                    "{kind} phase {form}"
                );
                if form == 0 {
                    baseline = total;
                } else {
                    assert!(total <= baseline + 0.001);
                }
            }
        }
    }

    #[test]
    fn bosses_do_not_target_hidden_or_buried_plants() {
        for plant in ["pitaya", "dioneia"] {
            let (mut g, i) = boss_case("almirante", 2, plant);
            g.start_attack(i, Target::Player);
            g.player.bonus_time = 2.;
            assert!(g.hidden());
            g.use_ability(i, Target::Player, 8.);
            g.finish_attack(i);
            assert!(g.fields.is_empty() && g.bullets.is_empty());
        }
    }

    #[test]
    fn siege_boss_finishes_recognising_a_close_player_but_keeps_its_distant_objective() {
        for gap in [2.5, 8.] {
            let (mut g, i) = boss_case("almirante", 1, "abacaxi");
            g.mode = "defesa".into();
            g.core.pos = Vec3::X * 15.;
            g.player.pos = Vec3::Z * gap;
            g.time = 1.;
            g.choose_horde_plan(i);
            assert!(g.enemies[i].awareness.react_at > g.time);
            assert_eq!(
                g.target_of(i),
                if gap < 5. { None } else { Some(Target::Core) }
            );
            if gap < 5. {
                g.time = g.enemies[i].awareness.react_at + 0.001;
                g.choose_horde_plan(i);
                assert_eq!(g.target_of(i), Some(Target::Player));
                g.player.pos = Vec3::NEG_Z * 8.;
                assert_eq!(g.target_of(i), Some(Target::Core));
            }
        }
    }

    #[test]
    fn every_boss_recognises_a_close_flank_during_cooldown_and_marks_its_own_strike() {
        let dt = 1. / 45.;
        for mode in ["infinito", "defesa"] {
            for (kind, windup, radius, color, damage) in [
                ("almirante", 0.78, 2.65, "#ffce59", 41.),
                ("matriarca", 0.88, 1.65, "#d187ff", 35.),
                ("faroleiro", 0.60, 1.7, "#58ffed", 31.),
                ("sucata", 1.05, 3.65, "#ff7345", 49.),
            ] {
                let (mut g, i) = boss_case(kind, 1, "abacaxi");
                g.mode = mode.into();
                g.core.pos = Vec3::X * 15.;
                g.player.pos = Vec3::NEG_Z * 2.5;
                g.enemies[i].cd = 3.;
                let before = g.player.hp;
                let core_before = g.core.hp;
                // Start from a real perception and attack cooldown rather
                // than assuming an already visible target.
                for _ in 0..36 {
                    g.time += dt;
                    g.update_fields(dt);
                    g.update_enemies(dt);
                    if g.enemies[i].boss_melee {
                        break;
                    }
                }
                assert!(g.enemies[i].boss_melee, "{mode}/{kind}: {:?}", g.enemies[i]);
                assert!(g.time < 0.8, "{mode}/{kind}");
                assert_eq!(g.enemies[i].wind, windup);
                assert_eq!(g.enemies[i].melee_windup(), windup);
                assert!(g.enemies[i].cd > 2.);
                assert_eq!(g.fields.len(), 1);
                let p = g.fields[0].pos;
                assert_eq!(g.fields[0].kind, "warning");
                assert_eq!(g.fields[0].owner, g.enemies[i].id);
                assert_eq!(g.fields[0].life, windup);
                assert_eq!(g.fields[0].color, color);
                assert_eq!(g.fields[0].r, radius);
                assert_eq!(p, g.enemies[i].last_aim);
                let origin = flat(g.enemies[i].pos);
                let offset = flat(g.player.pos - origin);
                let expected_center = match kind {
                    "almirante" => origin + offset.normalize_or_zero() * 1.75,
                    "faroleiro" => origin + offset.normalize_or_zero() * 2.2,
                    "sucata" => origin,
                    _ => flat(g.player.pos),
                };
                assert!(dist(p, expected_center) < 0.001, "{mode}/{kind}");
                assert!(dist(p, g.player.pos) < radius);
                g.enemies[i].ability = 0.;
                while g.enemies[i].wind > dt + 0.0001 {
                    g.time += dt;
                    g.update_fields(dt);
                    g.update_enemies(dt);
                    assert_eq!(g.player.hp, before);
                    assert_eq!(g.fields.len(), 1);
                    assert_eq!(g.fields[0].pos, p);
                    assert!(g.bullets.is_empty());
                }
                for _ in 0..2 {
                    g.time += dt;
                    g.update_fields(dt);
                    g.update_enemies(dt);
                }
                assert!(
                    (before - g.player.hp - damage).abs() < 0.001,
                    "{mode}/{kind}"
                );
                assert_eq!(g.core.hp, core_before);
                assert!(g.enemies[i].cd > 0.9);
                assert!(g.enemies[i].close_cd > 0.);
                assert_eq!(g.player.impulse.moving(), kind == "almirante");
                assert_eq!(g.player.slow > 0., kind == "matriarca");
                assert!(
                    g.enemies[i].boss_melee && g.enemies[i].attack > 0.,
                    "{mode}/{kind} perdeu a pose de impacto"
                );
                assert!(g.bullets.is_empty());
                assert!(g.fields.is_empty());
                g.enemies[i].attack = 0.;
                assert!(!g.try_boss_melee(i, Target::Player));
            }
        }
    }

    #[test]
    fn close_boss_strike_can_be_dodged_blocked_or_evaded_by_concealment() {
        let dt = 1. / 45.;
        for (plant, dodge) in [
            ("abacaxi", Vec3::NEG_Z * 2.),
            ("abacaxi", Vec3::Z * 2.5 + Vec3::Y * 1.4),
            ("abacaxi", Vec3::Z * 2.5),
            ("pitaya", Vec3::Z * 2.5),
            ("dioneia", Vec3::Z * 2.5),
        ] {
            let (mut g, i) = boss_case("almirante", 2, plant);
            g.player.pos = Vec3::Z * 2.5;
            g.enemies[i].cd = 0.;
            assert!(g.try_boss_melee(i, Target::Player));
            let p = g.fields[0].pos;
            g.player.pos = dodge;
            if plant != "abacaxi" {
                g.player.bonus_time = 2.;
            } else if dodge == Vec3::Z * 2.5 {
                g.world.obstacles.push(Obstacle {
                    x: 0.,
                    z: 1.2,
                    w: 5.,
                    d: 0.4,
                    h: 1.8,
                    base: 0.,
                    shape: 0,
                });
            }
            let before = g.player.hp;
            for _ in 0..40 {
                g.time += dt;
                g.update_fields(dt);
                g.update_enemies(dt);
                assert!(g.fields.iter().all(|f| f.pos == p));
            }
            assert_eq!(g.player.hp, before, "{plant} {dodge:?}");
            assert!(g.bullets.is_empty());
        }
    }

    #[test]
    fn close_warnings_disappear_and_never_land_after_an_interruption() {
        for kind in ["almirante", "sucata", "matriarca", "faroleiro"] {
            for lethal in [false, true] {
                let (mut g, i) = boss_case(kind, 0, "milho");
                g.player.pos = Vec3::Z * 2.9;
                g.enemies[i].cd = 4.;
                g.enemies[i].ability = 4.;
                assert!(g.try_boss_melee(i, Target::Player));
                assert!(g.in_close_strike(&g.enemies[i]));
                let hp = g.player.hp;
                for n in 0..72 {
                    if n == 18 {
                        if lethal {
                            g.enemies[i].hp = 0.;
                        } else {
                            g.enemies[i].frozen = 0.30;
                        }
                    }
                    let dt = 1. / 60.;
                    g.time += dt;
                    g.update_enemies(dt);
                    g.update_fields(dt);
                    if n >= 18 {
                        assert!(g.enemies[i].strike_zone().is_none(), "{kind}/{lethal}");
                        assert!(!g.in_close_strike(&g.enemies[i]));
                        assert!(!g.fields.iter().any(|f| f.kind == "warning"));
                    }
                }
                assert_eq!(g.player.hp, hp);
                assert!(!g.events.iter().any(|e| e.name == "swipe"));
            }
        }
    }

    #[test]
    fn close_boss_strike_waits_for_the_previous_bombardment() {
        let (mut g, i) = boss_case("almirante", 2, "abacaxi");
        g.player.pos = Vec3::Z * 2.5;
        g.enemies[i].cd = 0.;
        let owner = g.enemies[i].id;
        g.field("danger", Vec3::Z * 12., 2., 1.3, "#ff944b", 20., owner);
        assert!(!g.try_boss_melee(i, Target::Player));
        assert_eq!(g.fields.len(), 1);
        g.fields.clear();
        g.start_attack(i, Target::Player);
        assert!(!g.try_boss_melee(i, Target::Player));
        assert!(!g.enemies[i].boss_melee);
        g.enemies[i].wind = 0.;
        assert!(g.try_boss_melee(i, Target::Player));
    }

    #[test]
    fn sucata_hits_behind_but_the_ground_wave_can_be_jumped() {
        for height in [0., 0.8] {
            let (mut g, i) = boss_case("sucata", 2, "abacaxi");
            g.player.pos = Vec3::NEG_Z * 2.9;
            assert!(g.try_boss_melee(i, Target::Player));
            let before = g.player.hp;
            g.player.pos.y = height;
            g.finish_boss_melee(i);
            assert_eq!(g.player.hp < before, height == 0.);
        }
    }

    #[test]
    fn matriarca_locks_a_predicted_footprint_and_faroleiro_can_be_sidestep_dodged() {
        for kind in ["matriarca", "faroleiro"] {
            let (mut g, i) = boss_case(kind, 2, "abacaxi");
            g.player.pos = Vec3::Z * 2.5;
            g.player.velocity = Vec3::X * 5.;
            assert!(g.try_boss_melee(i, Target::Player));
            let marked = g.fields[0].pos;
            if kind == "matriarca" {
                assert!(marked.x > 0.5);
            }
            g.player.pos.x = -2.1;
            let before = g.player.hp;
            g.finish_boss_melee(i);
            assert_eq!(g.enemies[i].last_aim, marked);
            assert_eq!(g.player.hp, before);
        }
    }

    fn combo_tick(g: &mut Game, dt: f32) {
        g.time += dt;
        g.update_fields(dt);
        g.update_enemies(dt);
    }

    #[test]
    fn bosses_initiate_two_distinct_marked_blows_at_medium_range_and_then_rest() {
        let dt = 1. / 45.;
        for (kind, times, radii, damage) in [
            ("almirante", [1.25, 0.92], [2.45, 2.85], [24., 28.]),
            ("sucata", [1.35, 1.12], [2.65, 3.85], [22., 32.]),
            ("matriarca", [1.0, 1.06], [1.85, 2.3], [20., 28.]),
            ("faroleiro", [1.1, 0.76], [1.65, 1.5], [21., 26.]),
        ] {
            let (mut g, i) = boss_case(kind, 2, "abacaxi");
            g.player.pos = Vec3::Z * 7.;
            g.enemies[i].cd = 4.;
            g.enemies[i].ability = 4.;
            let before = g.player.hp;
            // Exercise acquisition and the normal AI entry point even
            // while its ranged attack and special are recharging.
            for _ in 0..30 {
                combo_tick(&mut g, dt);
                if g.enemies[i].combo_stage() == 1 {
                    break;
                }
            }
            assert_eq!(g.enemies[i].combo_stage(), 1, "{kind}");
            let origin = g.enemies[i].pos;
            let mut warning = [None; 2];
            let mut impacts = [None; 2];
            let mut hp = before;
            for _ in 0..220 {
                let z = &g.enemies[i];
                let step = z.combo_attack_step();
                if z.wind > 0. && step > 0 {
                    let k = step as usize - 1;
                    let f = g
                        .fields
                        .iter()
                        .find(|f| f.owner == z.id && f.kind == "warning")
                        .unwrap();
                    assert_eq!(z.strike_zone().unwrap().0, f.pos);
                    assert_eq!(z.melee_windup(), times[k]);
                    assert_eq!(f.r, radii[k]);
                    assert_eq!(f.max, times[k]);
                    if let Some(mark) = warning[k] {
                        assert_eq!(f.pos, mark, "{kind} changed aim after commitment");
                    } else {
                        warning[k] = Some(f.pos);
                        if k == 1 {
                            assert!(g.time - impacts[0].unwrap() >= 0.5);
                        }
                    }
                }
                let from = z.pos;
                combo_tick(&mut g, dt);
                assert!(
                    dist(from, g.enemies[i].pos) <= 12.01 * dt,
                    "{kind} teleported"
                );
                if g.player.hp < hp {
                    let k = usize::from(impacts[0].is_some());
                    assert!(impacts[k].is_none());
                    assert!((hp - g.player.hp - damage[k]).abs() < 0.001, "{kind}/{k}");
                    impacts[k] = Some(g.time);
                    hp = g.player.hp;
                }
                assert!(g.bullets.is_empty());
                if g.enemies[i].combo_stage() == 3 {
                    break;
                }
            }
            assert!(warning.iter().all(Option::is_some), "{kind}");
            assert!(impacts.iter().all(Option::is_some), "{kind}");
            assert_eq!(g.enemies[i].combo_stage(), 3);
            assert_eq!(g.enemies[i].combo_attack_step(), 2);
            assert_eq!(g.enemies[i].wind, 0.);
            assert_eq!(dist(origin, g.enemies[i].pos) > 3., kind != "matriarca");
            let rest = g.enemies[i].combo_recovery();
            assert!(rest >= 1.5);
            let from = g.enemies[i].pos;
            for _ in 0..(rest * 45.).floor() as usize - 1 {
                combo_tick(&mut g, dt);
                assert_eq!(g.enemies[i].combo_stage(), 3);
                assert_eq!(g.enemies[i].pos, from);
                assert_eq!(g.player.hp, hp);
                assert_eq!(g.enemies[i].wind, 0.);
                assert!(g.bullets.is_empty());
            }
            for _ in 0..3 {
                combo_tick(&mut g, dt);
            }
            assert_eq!(g.enemies[i].combo_stage(), 0);
            assert!(g.enemies[i].combo_cd > 0.);
        }
    }

    #[test]
    fn combos_commit_to_one_area_and_abandon_the_followup_if_the_player_escapes() {
        let dt = 1. / 45.;
        for kind in ["almirante", "sucata", "matriarca", "faroleiro"] {
            let (mut g, i) = boss_case(kind, 2, "abacaxi");
            g.player.pos = Vec3::Z * 7.;
            assert!(g.try_boss_combo(i, Target::Player));
            let warning = g.fields[0].pos;
            g.player.pos = Vec3::X * 15.;
            let hp = g.player.hp;
            for _ in 0..150 {
                combo_tick(&mut g, dt);
                assert!(g.fields.iter().all(|f| f.pos == warning));
                assert_eq!(g.player.hp, hp);
                assert_ne!(g.enemies[i].combo_stage(), 2);
                if g.enemies[i].combo_stage() == 3 {
                    break;
                }
            }
            assert_eq!(g.enemies[i].combo_stage(), 3);
            assert!(g.enemies[i].combo_recovery() >= 1.5);
        }
    }

    #[test]
    fn both_combo_warnings_allow_a_walking_player_to_evade_while_staying_in_range() {
        let dt = 1. / 45.;
        for (kind, first_shift) in [
            ("almirante", 2.6),
            ("sucata", 1.8),
            ("matriarca", 2.1),
            ("faroleiro", 1.9),
        ] {
            let (mut g, i) = boss_case(kind, 2, "abacaxi");
            g.player.pos = Vec3::Z * 7.;
            let hp = g.player.hp;
            assert!(g.try_boss_combo(i, Target::Player));
            for step in 1..=2 {
                assert_eq!(g.enemies[i].combo_stage(), step, "{kind}");
                let goal = first_shift + if step == 2 { 2.8 } else { 0. };
                // Four metres per second, without a dash, jump or
                // invulnerability, and with no movement in the link.
                while g.enemies[i].wind > 0. {
                    let shift = (goal - g.player.pos.x).clamp(0., 4. * dt);
                    g.player.pos.x += shift;
                    g.player.velocity = Vec3::X * (shift / dt);
                    combo_tick(&mut g, dt);
                    assert_eq!(g.player.hp, hp, "{kind}/{step}");
                }
                g.player.velocity = Vec3::ZERO;
                if step == 1 {
                    for _ in 0..35 {
                        if g.enemies[i].combo_stage() != 1 {
                            break;
                        }
                        combo_tick(&mut g, dt);
                    }
                }
            }
            assert_eq!(g.enemies[i].combo_stage(), 3);
            assert_eq!(g.player.hp, hp);
        }
    }

    #[test]
    fn combo_followup_rechecks_concealment_and_freeze_cancels_the_active_warning() {
        let dt = 1. / 45.;
        for kind in ["almirante", "sucata", "matriarca", "faroleiro"] {
            let (mut g, i) = boss_case(kind, 0, "pitaya");
            g.player.pos = Vec3::Z * 7.;
            assert!(g.try_boss_combo(i, Target::Player));
            while g.enemies[i].wind > 0. {
                combo_tick(&mut g, dt);
            }
            g.player.bonus_time = 4.;
            let hp = g.player.hp;
            for _ in 0..40 {
                combo_tick(&mut g, dt);
                assert_ne!(g.enemies[i].combo_stage(), 2);
                assert_eq!(g.player.hp, hp);
            }
            assert_eq!(g.enemies[i].combo_stage(), 3);

            let (mut g, i) = boss_case(kind, 0, "abacaxi");
            g.player.pos = Vec3::Z * 7.;
            assert!(g.try_boss_combo(i, Target::Player));
            let hp = g.player.hp;
            for _ in 0..18 {
                combo_tick(&mut g, dt);
            }
            g.enemies[i].frozen = 0.3;
            combo_tick(&mut g, dt);
            assert_eq!(g.enemies[i].combo_stage(), 3);
            assert!(g.enemies[i].strike_zone().is_none());
            assert!(g.fields.is_empty());
            assert_eq!(g.player.hp, hp);
            assert!(g.events.iter().all(|event| event.name != "swipe"));
        }
    }

    #[test]
    fn moving_combos_check_the_full_body_path_and_cancel_if_cover_is_added() {
        let dt = 1. / 45.;
        for kind in ["almirante", "sucata", "faroleiro"] {
            let (mut g, i) = boss_case(kind, 0, "abacaxi");
            g.player.pos = Vec3::Z * 7.;
            // This obstacle misses the sight ray, but blocks the boss's
            // shoulder and must prevent the charge from being committed.
            g.world.obstacles.push(Obstacle {
                x: 0.9,
                z: 3.,
                w: 0.4,
                d: 0.4,
                h: 1.8,
                base: 0.,
                shape: 0,
            });
            assert!(g.sees(&g.enemies[i], Target::Player, 10.));
            assert!(!g.try_boss_combo(i, Target::Player));
            assert!(g.fields.is_empty());
            g.world.obstacles.clear();
            assert!(g.try_boss_combo(i, Target::Player));
            for _ in 0..18 {
                combo_tick(&mut g, dt);
            }
            let pos = g.enemies[i].pos;
            let hp = g.player.hp;
            g.world.obstacles.push(Obstacle {
                x: 0.,
                z: 3.,
                w: 5.,
                d: 0.4,
                h: 1.8,
                base: 0.,
                shape: 0,
            });
            combo_tick(&mut g, dt);
            assert_eq!(g.enemies[i].combo_stage(), 3);
            assert_eq!(g.enemies[i].pos, pos);
            assert!(g.enemies[i].pos.z < 2.8 - g.enemies[i].d.radius);
            assert!(g.fields.is_empty());
            assert_eq!(g.player.hp, hp);
        }
    }

    #[test]
    fn combo_cannot_interrupt_a_barrage_or_replace_a_core_attack() {
        let (mut g, i) = boss_case("almirante", 2, "abacaxi");
        g.player.pos = Vec3::Z * 7.;
        let owner = g.enemies[i].id;
        g.field("danger", Vec3::Z * 12., 2., 1.3, "#ff944b", 20., owner);
        assert!(!g.try_boss_combo(i, Target::Player));
        g.fields.clear();
        g.mode = "defesa".into();
        assert!(!g.try_boss_combo(i, Target::Core));
        g.start_attack(i, Target::Core);
        assert!(!g.try_boss_combo(i, Target::Player));
        assert_eq!(g.enemies[i].target, Some(Target::Core));
        assert_eq!(g.enemies[i].combo_stage(), 0);
    }

    #[test]
    fn retreat_turns_forward_when_the_pending_shot_is_over() {
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                ..Default::default()
            },
            19,
        );
        g.world.obstacles.clear();
        g.enemies.clear();
        g.player.pos = Vec3::Z * 8.;
        let i = g.add_enemy("cuspidor", Vec3::ZERO);
        let z = &mut g.enemies[i];
        z.angle = 0.;
        z.phase = 0.;
        z.hp = z.hp_max * 0.25;
        z.tactic = Tactic::Retreat;
        z.plan = Some(-Vec3::Z * 12.);
        z.wind = 0.3;
        z.last_aim = g.player.pos;

        for _ in 0..15 {
            g.pursue(i, 1. / 60., Some(Target::Player));
            let z = &g.enemies[i];
            assert!(z.velocity.z >= -2.36 * movement::WALK_PACE && z.running == 0.);
            assert!(z.pos.z < 0. && z.angle.abs() < 0.01);
        }
        g.enemies[i].wind = 0.;
        for _ in 0..50 {
            g.pursue(i, 1. / 60., Some(Target::Player));
        }
        let z = &g.enemies[i];
        assert!(z.angle.cos() < -0.95 && z.velocity.z < -4.3 * movement::WALK_PACE);
        assert!(z.running > 0.5);
    }

    #[test]
    fn archer_only_releases_a_forward_arrow_and_uses_bow_sound() {
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                ..Default::default()
            },
            19,
        );
        g.world.obstacles.clear();
        g.enemies.clear();
        g.player.pos = Vec3::Z * 8.;
        let i = g.add_enemy("arqueiro", Vec3::ZERO);
        let z = &mut g.enemies[i];
        z.target = Some(Target::Player);
        z.last_aim = g.player.pos;
        z.angle = std::f32::consts::PI;
        g.bullets.clear();
        g.events.clear();
        g.finish_attack(i);
        assert!(g.bullets.is_empty());

        g.enemies[i].angle = 0.;
        g.finish_attack(i);
        assert_eq!(g.bullets.len(), 1);
        assert_eq!(
            g.events
                .iter()
                .filter(|e| e.kind == "sound" && e.name == "bow")
                .count(),
            1
        );
        assert!(!g
            .events
            .iter()
            .any(|e| e.kind == "sound" && e.name == "spit"));
    }
}
