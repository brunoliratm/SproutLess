//! Local combat positioning. The planner works with perceived contacts and
//! separates firing lanes before the short-range collision steering takes over.
use crate::{space::*, tactics::*, *};

#[derive(Clone, Copy)]
struct Contact {
    pos: Vec3,
    target: Option<Target>,
}

impl Contact {
    fn structure(self) -> bool {
        matches!(self.target, Some(Target::Core | Target::Defense(_)))
    }

    fn gap(self, game: &Game, from: Vec3) -> f32 {
        match self.target {
            Some(target @ Target::Defense(_)) => game.attack_gap(from, target),
            _ => dist(from, self.pos),
        }
    }

    fn clear(self, game: &Game, eye: Vec3) -> bool {
        match self.target {
            Some(Target::Defense(id)) => {
                if !game.defense_clear(eye, id) {
                    return false;
                }
                // A healing flower can be visible above the broto yet
                // unreachable by a shot. Leave room for the projectile.
                if game.mode == "defesa" {
                    let delta = game.target_body(Target::Defense(id)) - eye;
                    return !body_distance(
                        eye,
                        delta.normalize_or_zero(),
                        game.core.pos,
                        0.74 + 0.23,
                        1.45,
                        delta.length(),
                    )
                    .is_finite();
                }
                true
            }
            Some(Target::Core) => visible_segment(
                &game.world.obstacles,
                eye,
                game.target_body(Target::Core),
                0.025,
            ),
            Some(foe) => game.body_in_sight(eye, foe),
            None => line_of_sight(&game.world.obstacles, eye, self.pos + Vec3::Y * 1.6),
        }
    }
}

fn ranged(z: &Enemy) -> bool {
    (z.hero.is_some() && melee(&z.kind).is_none()) || z.d.shot.is_some()
}

fn firing_distance(z: &Enemy) -> f32 {
    // The outer flame still burns, but retreating to its edge would
    // prevent Brasa from bringing the four-metre surge into play.
    if z.kind == "pimenta" && (z.surge.charge >= 100. || z.surge.active()) {
        return 4.5;
    }
    let fraction = if role_front(&z.kind) || z.d.range <= 10. || z.kind == "pimenta" {
        0.56
    } else if matches!(z.kind.as_str(), "bambu" | "arqueiro" | "mergulhador") {
        0.79
    } else {
        0.68
    };
    (z.d.range * fraction).min(15.)
}

pub(crate) fn close_firing_distance(z: &Enemy) -> f32 {
    firing_distance(z) * 0.78
}

// Only nearby teammates in sight contribute to the tactical decision.
// Their movement towards a new position also marks that lane as in use.
fn crowd_cost(friends: &[&Enemy], z: &Enemy, p: Vec3) -> f32 {
    friends
        .iter()
        .map(|a| {
            let gap = dist(p, a.pos);
            let room = (a.d.radius + z.d.radius + 1.1).max(2.0);
            let body = (1. - gap / room).max(0.);
            let reserved = if matches!(
                a.tactic,
                Tactic::Cover | Tactic::Flank | Tactic::Support | Tactic::Retreat
            ) {
                a.plan
                    .map_or(0., |goal| (1. - dist(goal, p) / room).max(0.))
            } else {
                0.
            };
            body * 4.5 + reserved * 2.8
        })
        .sum()
}

// Area powers already look for enemies within 4.5 m of another target.
// Penalize this larger exposure separately from physical body congestion.
fn area_pressure(friends: &[&Enemy], player: Option<Vec3>, p: Vec3) -> f32 {
    let pressure = |q| (1. - dist(p, q) / 4.5).max(0.);
    friends
        .iter()
        .map(|a| {
            let planned = if matches!(
                a.tactic,
                Tactic::Flank
                    | Tactic::Support
                    | Tactic::Capture
                    | Tactic::Defend
                    | Tactic::Patrol
                    | Tactic::Investigate
            ) {
                a.plan.map_or(0., |goal| pressure(goal) * 0.7)
            } else {
                0.
            };
            pressure(a.pos).max(planned)
        })
        .sum::<f32>()
        + player.map_or(0., pressure)
}

impl Game {
    /// Spread common destinations without changing the tactical assignment.
    /// A bot committed to a real flank, withdrawal or cover keeps that plan.
    pub(crate) fn disperse_team_goal(
        &self,
        z: &Enemy,
        awareness: &Awareness,
        tactic: Tactic,
        goal: Vec3,
    ) -> Option<(Tactic, Vec3)> {
        if !self.teams
            || !ranged(z)
            || !z.valid()
            || z.hp < z.hp_max * 0.4
            || z.evading(self.time)
            || z.motion.jump.is_some()
            || !matches!(
                tactic,
                Tactic::Capture
                    | Tactic::Defend
                    | Tactic::Support
                    | Tactic::Patrol
                    | Tactic::Investigate
            )
        {
            return None;
        }
        let boxes = &self.world.obstacles;
        let friends = if z.ally { &self.allies } else { &self.enemies };
        let local: Vec<_> = friends
            .iter()
            .filter(|a| {
                a.id != z.id
                    && a.valid()
                    && dist(z.pos, a.pos) < 11.
                    && line_of_sight(boxes, z.center(), a.center())
            })
            .collect();
        let player = (z.ally
            && self.player.hp > 0.
            && self.player.down <= 0.
            && dist(z.pos, self.player.pos) < 11.
            && line_of_sight(boxes, z.center(), self.player.pos + Vec3::Y))
        .then_some(self.player.pos);
        let pressure = |p| area_pressure(&local, player, p);
        let crowded = pressure(goal);

        let objective = matches!(tactic, Tactic::Capture | Tactic::Defend);
        let flag = if objective && self.mode == "dominio" {
            self.mission.zones.iter().find(|a| dist(goal, a.pos) < 3.25)
        } else {
            None
        };
        let cart = (objective
            && self.mode == "escolta"
            && dist(goal, self.mission.cart.pos) <= ESCORT_RADIUS)
            .then_some(self.mission.cart.pos);
        // The movement solver stops short of capture/defend destinations.
        // Approaching from outside requires leaving that stopping margin.
        let participating = flag.is_some_and(|zone| self.at_zone(z.pos, z.d.height, zone.pos))
            || cart.is_some() && self.at_cart(z.pos, z.d.height);
        let margin = if participating { 0.2 } else { 1.35 };
        let keep_shot = awareness.contact.filter(|&t| {
            awareness.observed(self.time).is_some()
                && self.sees(z, t, z.d.range)
                && self.team_engagement_lane(z, t)
        });
        let safe = |p: Vec3| {
            dist(p, goal) <= 3.
                && self
                    .world
                    .can_stand_height(p, z.d.radius + 0.03, z.d.height)
                && clear_path_body(boxes, z.pos, p, path_radius(z.d.radius), 0., z.d.height)
                && !self.hazard_at(p, z.d.radius, z.ally)
                && flag.is_none_or(|zone| {
                    dist(p, zone.pos) <= 3.25 - margin && self.at_zone(p, z.d.height, zone.pos)
                })
                && cart.is_none_or(|c| {
                    dist(p, c) <= ESCORT_RADIUS - margin && self.at_cart(p, z.d.height)
                })
                && (!objective
                    || self.mode != "escolta"
                    || cart.is_some()
                    || dist(p, self.mission.cart.pos) > ESCORT_RADIUS)
                && keep_shot.is_none_or(|t| {
                    dist(p, self.target_pos(t)) <= z.d.range
                        && self
                            .team_firing_point(z, p, t)
                            .is_some_and(|aim| !self.friendly_in_lane(z, p, aim))
                })
        };
        // A viable reserved offset persists for the existing tactical hold.
        // It doesn't follow a passing teammate back and forth every decision.
        if z.tactic == tactic && self.time < z.tactic_until && z.stuck_time < 0.45 {
            // Support and patrol already return their held plan as the goal.
            // Re-offsetting that same plan would move it a little each tick.
            if !objective && z.plan == Some(goal) {
                return None;
            }
            if let Some(old) = z
                .plan
                .filter(|&p| dist(p, goal) > 0.35 && safe(p) && pressure(p) <= crowded + 0.08)
            {
                return Some((tactic, old));
            }
        }
        if crowded < 0.3 {
            return None;
        }
        let mut best = None;
        let mut lowest = f32::INFINITY;
        for radius in [1.8, 2.8] {
            for i in 0..8 {
                let a = z.phase + i as f32 * std::f32::consts::FRAC_PI_4;
                let p = flat(goal) + Vec3::new(a.cos(), 0., a.sin()) * radius;
                let density = pressure(p);
                if density > crowded - 0.2 || !safe(p) {
                    continue;
                }
                let score = density * 5. + dist(z.pos, p) * 0.12 + dist(goal, p) * 0.08;
                if score < lowest {
                    best = Some(p);
                    lowest = score;
                }
            }
        }
        best.map(|p| (tactic, p))
    }

    /// Siege waves, survival and bosses keep attacking even when injured.
    /// Sight, path finding, attack recovery and flanking still apply.
    pub(crate) fn relentless(&self, z: &Enemy) -> bool {
        matches!(self.mode.as_str(), "infinito" | "defesa") || z.d.boss
    }
    pub(crate) fn combat_spacing(
        &self,
        z: &Enemy,
        awareness: &Awareness,
        target: Option<Target>,
    ) -> Option<(Tactic, Vec3)> {
        if z.d.fly
            || (z.kind == "bomba" && z.hero.is_none())
            || z.leap.is_some()
            || z.motion.jump.is_some()
        {
            return None;
        }
        let is_ranged = ranged(z);
        let preferred = if target == Some(Target::Core) && !z.evading(self.time) {
            self.siege_distance(z).unwrap_or_else(|| firing_distance(z))
        } else {
            firing_distance(z)
        };
        let relentless = self.relentless(z);
        let low = !relentless
            && z.hp / z.hp_max.max(1.)
                < if role_front(&z.kind) {
                    0.24
                } else {
                    0.34 + z.phase.sin() * 0.04
                };
        let recent_pressure = z.evading(self.time)
            || low
                && if self.teams {
                    self.time - z.damage_at < 1.25
                } else {
                    z.motion.evade_until <= 0. && self.time - z.damage_at < 0.8
                };

        let seen = awareness
            .observed(self.time)
            .filter(|_| awareness.contact.is_some() && self.time - awareness.seen_at < 0.4);
        let observed = seen.map(|pos| Contact {
            pos,
            target: awareness.contact,
        });
        // Core is a known objective, independent of the observer's sight.
        // An actor closing in on the bot has priority over formation spacing.
        let threat = if target == Some(Target::Core) {
            observed
                .filter(|contact| {
                    !contact.structure() && dist(contact.pos, z.pos) < preferred.max(4.5)
                })
                .or_else(|| {
                    Some(Contact {
                        pos: self.core.pos,
                        target,
                    })
                })
        } else {
            observed.or_else(|| {
                if recent_pressure {
                    let memory = awareness.memory(self.time);
                    memory.map(|pos| Contact { pos, target: None })
                } else {
                    None
                }
            })
        }?;
        let gap = threat.gap(self, z.pos);
        let siege = self.mode == "defesa" && threat.structure();
        // The allowance for moving targets must not strand a guard just
        // outside the actual start_attack range of a stationary objective.
        let contact = z.d.range + if siege { 0. } else { 0.08 };
        let close_limit = preferred * 0.78;
        // A relentless gunner already at point blank can still step out to a
        // clear firing lane. Taking damage alone never makes it turn back.
        let point_blank = (!self.teams || self.mode == "defesa") && !z.d.boss && gap < 4.;
        let too_close = (!relentless || point_blank) && is_ranged && gap < close_limit;
        let hurt = !relentless
            && (!z.buried() || low)
            && !threat.structure()
            && recent_pressure
            && (is_ranged || low || gap > z.d.range + 0.15);

        // The preferred range still controls approach and retreat. For a
        // blocked shot, a sidestep may use the same reach as the trigger.
        let lane_reach = threat
            .target
            .filter(|&foe| self.teams && is_ranged && !hurt && target == Some(foe))
            .map_or(z.d.range, |foe| self.firing_reach(z, foe));
        let blocked_swing = threat.target.filter(|&foe| {
            !is_ranged
                && z.hero.is_some()
                && !threat.structure()
                && gap <= z.d.range + 0.85
                && self.team_firing_point(z, z.pos, foe).is_none()
        });
        if !hurt
            && !too_close
            && blocked_swing.is_none()
            && (is_ranged && gap > (z.d.range * 1.12).max(lane_reach)
                || !is_ranged && (gap <= contact || z.d.boss || gap > 8.5))
        {
            return None;
        }

        let boxes = &self.world.obstacles;
        let friends = if z.ally { &self.allies } else { &self.enemies };
        let local: Vec<_> = friends
            .iter()
            .filter(|a| {
                a.id != z.id
                    && a.valid()
                    && dist(z.pos, a.pos) < 11.
                    && line_of_sight(boxes, z.center(), a.center())
            })
            .collect();
        // An allied player is also a local body competing for space.
        let allied_player = z.ally
            && self.player.hp > 0.
            && self.player.down <= 0.
            && dist(z.pos, self.player.pos) < 8.
            && line_of_sight(boxes, z.center(), self.player.pos + Vec3::Y);
        let density = |p: Vec3| {
            crowd_cost(&local, z, p)
                + if allied_player {
                    (1. - dist(p, self.player.pos) / 2.).max(0.) * 4.5
                } else {
                    0.
                }
        };
        let current_crowd = density(z.pos);
        let area = |p: Vec3| area_pressure(&local, allied_player.then_some(self.player.pos), p);
        let current_area = if self.teams
            && is_ranged
            && !low
            && !hurt
            && !matches!(z.tactic, Tactic::Cover | Tactic::Retreat)
        {
            area(z.pos)
        } else {
            0.
        };
        let exposed_group = current_area > 0.35 && gap <= z.d.range;

        // Keep a healthy front line in contact instead of wasting its melee
        // cooldown. Later arrivals approach a different arc of the target.
        // Quick melee fighters can choose a side before entering striking
        // distance. Use the same unoccupied slots as a crowded front line.
        let side_entry = !is_ranged
            && z.hero.is_some()
            && !threat.structure()
            && role_flank(&z.kind)
            && (z.squad % 2 == 0 || z.hidden())
            && gap > z.d.range + 0.85
            && !low;
        // A single ally can close the entire last step to a pot. Look only
        // as far as the step needed to attack, not through to the far side.
        let obstructed = siege
            && !is_ranged
            && gap > contact
            && local.iter().any(|a| {
                let dir = flat(threat.pos - z.pos).normalize_or_zero();
                flat(a.pos - z.pos).dot(dir) > 0.
                    && body_distance(
                        z.center(),
                        dir,
                        a.pos,
                        z.d.radius + a.d.radius,
                        a.d.height,
                        gap - contact + 0.12,
                    )
                    .is_finite()
            });
        let melee_slot = blocked_swing.is_some()
            || side_entry
            || obstructed
            || !is_ranged
                && !z.d.boss
                && gap > contact
                && gap < 8.5
                && local
                    .iter()
                    .filter(|a| {
                        !ranged(a)
                            && threat.gap(self, a.pos) < (a.d.range + 1.0).max(2.6)
                            && threat.gap(self, a.pos) < gap + 0.1
                    })
                    .count()
                    >= 2;
        let crowded_ranged = is_ranged && current_crowd > 0.9 && gap < z.d.range * 1.12;
        let eye = |p: Vec3| {
            if threat.structure() {
                p + Vec3::Y * z.d.height * 0.64
            } else {
                p + (Self::observer_eye(z) - z.pos)
            }
        };
        let held_aim = threat
            .target
            .filter(|_| self.teams && is_ranged && gap <= lane_reach);
        let horde_aim = threat
            .target
            .filter(|_| !self.teams && is_ranged && gap <= z.d.range);
        let blocked = |p, check_mates| {
            held_aim.is_some_and(|t| {
                self.team_firing_point(z, p, t)
                    .is_none_or(|aim| check_mates && self.friendly_in_lane(z, p, aim))
            }) || horde_aim.is_some_and(|t| !self.horde_shot_clear(z, p, t, threat.pos))
        };
        let lane_blocked = |p| blocked(p, true);
        let needs_lane = lane_blocked(z.pos)
            || is_ranged
                && self.mode == "defesa"
                && threat.structure()
                && gap <= z.d.range
                && !threat.clear(self, eye(z.pos));
        let remembered = threat.target.is_none();
        if remembered && !hurt {
            return None;
        }

        // Keep a healthy combatant contesting a point it has already reached.
        let point = if self.mode == "dominio" && !hurt {
            self.mission
                .zones
                .iter()
                .find(|zone| self.at_zone(z.pos, z.d.height, zone.pos))
                .map(|zone| zone.pos)
        } else {
            None
        };
        let safe_goal = |p: Vec3| {
            point
                .is_none_or(|anchor| dist(p, anchor) <= 3.15 && self.at_zone(p, z.d.height, anchor))
                && self
                    .world
                    .can_stand_height(p, z.d.radius + 0.03, z.d.height)
                && !self.hazard_at(p, z.d.radius, z.ally)
                && !self.in_base(p)
        };
        let direct =
            |p: Vec3| clear_path_body(boxes, z.pos, p, path_radius(z.d.radius), 0., z.d.height);

        // A previously selected lane stays useful until reached or exposed
        // to a new close contact. Knockbacks and solid cover can invalidate it.
        if self.time < z.tactic_until
            && z.stuck_time < 0.45
            && matches!(z.tactic, Tactic::Cover | Tactic::Retreat | Tactic::Flank)
        {
            if let Some(old) = z.plan.filter(|p| {
                let reach = if self.teams {
                    0.78
                } else {
                    crate::horde::HORDE_POSITION_REACH
                };
                dist(*p, z.pos) > reach && safe_goal(*p) && (direct(*p) || z.via.is_some())
            }) {
                let old_gap = threat.gap(self, old);
                let old_crowd = density(old);
                let withdrawal = matches!(z.tactic, Tactic::Cover | Tactic::Retreat);
                // While on the way to a selected firing lane, a crossing
                // squadmate can briefly obscure its end. Keep advancing
                // within the existing tactical hold if the endpoint is
                // still reachable, uncrowded and clear of solid cover.
                let progressing = self.teams
                    && is_ranged
                    && z.tactic == Tactic::Flank
                    && !low
                    && !hurt
                    && !too_close
                    && (close_limit..=lane_reach).contains(&old_gap)
                    && old_crowd < 1.8
                    && !blocked(old, false)
                    && threat.clear(self, eye(old))
                    && flat(z.velocity).dot(flat(old - z.pos).normalize_or_zero()) > 0.45;
                if (!too_close
                    || old_gap > gap + 0.35
                    || withdrawal && !threat.clear(self, eye(old)))
                    && (!hurt || withdrawal)
                    && (withdrawal || !self.teams || !is_ranged || old_gap <= lane_reach)
                    && (!needs_lane
                        || hurt
                        || progressing
                        || threat.clear(self, eye(old)) && !lane_blocked(old))
                    && (!crowded_ranged || old_crowd < current_crowd + 0.1)
                    && (!exposed_group || hurt || progressing || area(old) <= current_area + 0.08)
                    && (!melee_slot
                        || old_crowd < 1.8
                            && (!side_entry || old_gap <= z.d.range)
                            && blocked_swing
                                .is_none_or(|foe| self.team_firing_point(z, old, foe).is_some()))
                    && (hurt
                        || too_close
                        || needs_lane
                        || crowded_ranged
                        || exposed_group
                        || melee_slot
                        || is_ranged
                            && z.tactic == Tactic::Flank
                            && old_gap >= close_limit
                            && old_gap <= lane_reach)
                {
                    return Some((z.tactic, old));
                }
            }
        }

        if !hurt && !too_close && !crowded_ranged && !exposed_group && !melee_slot && !needs_lane {
            return None;
        }

        let lane_bias = if is_ranged && !hurt && !threat.structure() && !z.d.boss {
            let pace = self.pace_bias(z, awareness, threat.target);
            if pace.abs() > 0.1 {
                pace
            } else {
                self.range_bias(z, threat.pos)
            }
        } else {
            0.
        };
        let mut away = flat(z.pos - threat.pos).normalize_or_zero();
        if away.length_squared() < 0.1 {
            away = Vec3::new(z.phase.cos(), 0., z.phase.sin());
        }
        let right = Vec3::new(away.z, 0., -away.x) * if z.phase.sin() >= 0. { 1. } else { -1. };
        // At the limit a purely lateral step can move the target out of
        // range. Lean just far enough forward to keep the firing angle.
        let advance = if gap > z.d.range { away * 0.45 } else { away };
        let mut best = None;
        let mut highest = f32::NEG_INFINITY;
        let lane_limit = if needs_lane && lane_reach > z.d.range {
            lane_reach
        } else {
            z.d.range * 0.98
        };
        let mut consider = |p: Vec3, healing: bool| {
            let travel = dist(z.pos, p);
            if travel < 1.05 || travel > 12. || !safe_goal(p) || !direct(p) {
                return;
            }
            let distance = threat.gap(self, p);
            // Discard unusable ranges before tracing sight and weapon paths.
            if !hurt && !melee_slot && distance > lane_limit {
                return;
            }
            if !hurt && (!too_close || !self.teams && needs_lane) && lane_blocked(p) {
                return;
            }
            let visible = threat.clear(self, eye(p));
            if relentless
                && (!self.teams && !visible
                    || !needs_lane && (!visible || !too_close && distance > gap + 0.65))
            {
                return;
            }
            let density = density(p);
            if melee_slot && !hurt {
                // A free attack slot beats a stronger-looking flank that is
                // already occupied. Reserve other arrivals by their approach.
                if !visible
                    || distance > z.d.range + 3.5
                    || density > 2.2
                    || blocked_swing.is_some_and(|foe| self.team_firing_point(z, p, foe).is_none())
                    || (side_entry || siege) && distance > z.d.range
                {
                    return;
                }
                let ready = distance <= contact;
                let toward = flat(p - threat.pos).normalize_or_zero();
                let score =
                    if ready { 5. } else { 0. } - distance * 0.5 - density * 2.0 - travel * 0.24
                        + (1. - toward.dot(away)) * 2.6;
                if score > highest {
                    highest = score;
                    best = Some((Tactic::Flank, p));
                }
                return;
            }

            if too_close && distance < gap + 0.55 && (visible || threat.structure()) {
                return;
            }
            if !hurt && !visible && (threat.structure() || !too_close) {
                return;
            }
            if crowded_ranged && !hurt && !too_close && density >= current_crowd {
                return;
            }
            // Ordinary dispersion should gain real room while keeping the
            // weapon effective; a tiny improvement isn't worth a new plan.
            if exposed_group
                && !too_close
                && !crowded_ranged
                && !needs_lane
                && area(p) > current_area - 0.2
            {
                return;
            }
            if hurt
                && !healing
                && visible
                && (distance < gap + 0.45 || is_ranged && !low && gap > z.d.range)
            {
                return;
            }
            // A gunner in a clear lane can still use adjacent solid cover
            // without sacrificing its next shot. A wounded bot favours cover
            // that actually breaks the line of fire.
            let adjacent_cover = visible
                && !threat.structure()
                && [right, -right].iter().any(|&side| {
                    let edge = p + side * 1.3;
                    safe_goal(edge) && !threat.clear(self, eye(edge))
                });
            let ideal = if hurt {
                (preferred + 2.).max(gap + 1.5).max(4.8).min(17.)
            } else {
                preferred + lane_bias
            };
            let spread_cost = if exposed_group { area(p) * 2.8 } else { 0. };
            let score =
                -(distance - ideal).abs() * 0.62 - density * 1.7 - travel * 0.25 - spread_cost
                    + if hurt {
                        if visible {
                            0.
                        } else {
                            6.
                        }
                    } else if visible {
                        2. + if adjacent_cover { 2. } else { 0. }
                    } else {
                        1.3
                    }
                    + if healing { 8. } else { 0. }
                    + flat(z.velocity)
                        .normalize_or_zero()
                        .dot(flat(p - z.pos).normalize_or_zero())
                        * 0.22;
            if score > highest {
                highest = score;
                let tactic = if hurt && low {
                    Tactic::Retreat
                } else if !visible {
                    Tactic::Cover
                } else if hurt {
                    Tactic::Retreat
                } else {
                    Tactic::Flank
                };
                best = Some((tactic, p));
            }
        };

        if melee_slot && !hurt {
            // Reserving an outer ring around a stationary objective made
            // later arrivals orbit it indefinitely. Look for a reachable
            // striking position on this side, or keep closing directly.
            let radius = (z.d.range * if siege { 0.93 } else { 0.83 }).max(z.d.radius + 0.52);
            let offsets: &[f32] = if siege {
                &[0., 0.64, -0.64, 1.02, -1.02, 1.36, -1.36]
            } else {
                &[0., 0.78, -0.78, 1.57, -1.57, 2.35, -2.35]
            };
            for &offset in offsets {
                let dir = away * offset.cos() + right * offset.sin();
                for r in [radius, radius + 2.1] {
                    if siege && r > z.d.range {
                        continue;
                    }
                    // Never choose an attack spot reached by running directly
                    // through the target to the opposite side.
                    let p = flat(threat.pos) + dir * r;
                    if flat(p - z.pos).dot(away) >= -gap * 0.9 {
                        consider(p, false);
                    }
                }
            }
        } else {
            for length in [2.2, 4.2, 6.5] {
                for dir in [away + right, away - right, away, right, -right] {
                    consider(flat(z.pos) + dir.normalize_or_zero() * length, false);
                }
                if needs_lane {
                    for dir in [right - advance, -right - advance] {
                        consider(flat(z.pos) + dir.normalize_or_zero() * length, false);
                    }
                }
            }
            if hurt {
                if low && self.teams {
                    if let Some(p) = self.healing_goal(z, threat.pos) {
                        consider(p, true);
                    }
                }
                if let Some(p) = self.tactical_position(z, threat.pos, Tactic::Cover) {
                    consider(p, false);
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arena() -> Game {
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                ..Default::default()
            },
            31,
        );
        g.world.obstacles.clear();
        g.enemies.clear();
        g.allies.clear();
        g.fields.clear();
        g.pickups.clear();
        g.time = 10.;
        g.player.pos = Vec3::ZERO;
        g
    }

    fn add(g: &mut Game, kind: &str, x: f32, z: f32) -> Enemy {
        let index = g.add_enemy(kind, Vec3::new(x, 0., z));
        g.enemies[index].clone()
    }

    fn observed(g: &Game) -> Awareness {
        Awareness {
            last_seen: Some(g.player.pos),
            has_visual: true,
            seen_at: g.time,
            contact: Some(Target::Player),
            react_at: g.time - 0.1,
            ..Default::default()
        }
    }

    #[test]
    fn healthy_gunners_move_out_of_point_blank_range_and_hold_a_safe_lane() {
        let mut g = arena();
        let mut z = add(&mut g, "cuspidor", 0., 2.5);
        let awareness = observed(&g);
        let (kind, goal) = g
            .combat_spacing(&z, &awareness, Some(Target::Player))
            .unwrap();
        assert_eq!(kind, Tactic::Flank);
        assert!(dist(goal, g.player.pos) > 6.);
        assert!(dist(goal, g.player.pos) < z.d.range);

        z.tactic = kind;
        z.tactic_until = g.time + 0.8;
        z.plan = Some(goal);
        z.pos = z.pos.lerp(goal, 0.4);
        assert_eq!(
            g.combat_spacing(&z, &awareness, Some(Target::Player)),
            Some((kind, goal))
        );
    }

    #[test]
    fn melee_in_reach_keeps_attacking_and_later_arrivals_take_separate_lanes() {
        let mut g = arena();
        let front = add(&mut g, "marujo", 0.45, 1.25);
        add(&mut g, "marujo", -0.45, 1.25);
        let rear = add(&mut g, "marujo", 0., 4.5);
        let awareness = observed(&g);
        assert!(g
            .combat_spacing(&front, &awareness, Some(Target::Player))
            .is_none());
        let (kind, goal) = g
            .combat_spacing(&rear, &awareness, Some(Target::Player))
            .unwrap();
        assert_eq!(kind, Tactic::Flank);
        assert!(goal.x.abs() > 0.8);
        assert!(g.enemies.iter().take(2).all(|a| dist(a.pos, goal) > 1.3));
    }

    #[test]
    fn second_guard_goes_around_a_single_attacker_at_a_pot() {
        let mut g = arena();
        g.mode = "defesa".into();
        g.core.pos = Vec3::Z * -6.;
        let pot = Defense::new(DefenseKind::Thorn, Vec3::ZERO, 0., true, 0);
        let target = Target::Defense(pot.id);
        g.world.obstacles.push(pot.bounds());
        g.defenses.push(pot);
        let sight = Awareness {
            contact: Some(target),
            ..observed(&g)
        };
        let front = add(&mut g, "marujo", 0., 1.);
        let rear = add(&mut g, "escudo", 0., 2.02);
        assert!(g.attack_gap(rear.pos, target) > rear.d.range);
        assert!(g.combat_spacing(&front, &sight, Some(target)).is_none());
        let (kind, goal) = g.combat_spacing(&rear, &sight, Some(target)).unwrap();
        assert_eq!(kind, Tactic::Flank);
        assert!(dist(goal, front.pos) > front.d.radius + rear.d.radius);
        assert!(g.attack_gap(goal, target) <= rear.d.range);
        assert!(g.defense_clear(goal + Vec3::Y, g.defenses[0].id));
    }

    #[test]
    fn injured_melee_reacts_but_rejoins_when_the_immediate_pressure_passes() {
        let mut g = arena();
        let mut z = add(&mut g, "marujo", 0., 1.3);
        z.hp = z.hp_max * 0.14;
        z.damage_at = g.time;
        let awareness = observed(&g);
        let (kind, goal) = g
            .combat_spacing(&z, &awareness, Some(Target::Player))
            .unwrap();
        assert_eq!(kind, Tactic::Retreat);
        assert!(dist(goal, g.player.pos) > 3.);
        g.time += 4.;
        assert!(g
            .combat_spacing(&z, &observed(&g), Some(Target::Player))
            .is_none());
    }

    #[test]
    fn wounded_gunners_prefer_solid_cover_when_they_can_move_to_it() {
        let mut g = arena();
        g.world.obstacles.push(Obstacle {
            shape: 0,
            x: 2.6,
            z: 2.55,
            w: 0.8,
            d: 2.2,
            h: 3.,
            base: 0.,
        });
        let mut z = add(&mut g, "cuspidor", 0., 2.5);
        z.hp = z.hp_max * 0.2;
        z.damage_at = g.time;
        let (kind, goal) = g
            .combat_spacing(&z, &observed(&g), Some(Target::Player))
            .unwrap();
        assert_eq!(kind, Tactic::Retreat);
        assert!(clear_path_body(
            &g.world.obstacles,
            z.pos,
            goal,
            path_radius(z.d.radius),
            0.,
            z.d.height
        ));
        let eye = goal + (Game::observer_eye(&z) - z.pos);
        assert!(!g.body_in_sight(eye, Target::Player));
    }

    #[test]
    fn sensed_but_unreacted_or_lost_contacts_do_not_provide_live_position() {
        let mut g = arena();
        let mut z = add(&mut g, "cuspidor", 0., 2.5);
        let mut attention = observed(&g);
        attention.react_at = g.time + 0.15;
        assert!(g.combat_spacing(&z, &attention, None).is_none());
        z.hp = z.hp_max * 0.15;
        z.damage_at = g.time;
        assert!(g.combat_spacing(&z, &attention, None).is_none());
        attention.has_visual = false;
        attention.contact = None;
        let prior = g.combat_spacing(&z, &attention, None).unwrap();
        g.player.pos = Vec3::new(17., 0., 17.);
        assert_eq!(g.combat_spacing(&z, &attention, None), Some(prior));
    }

    #[test]
    fn team_heroes_use_their_weapon_range_even_without_a_horde_projectile() {
        let mut g = arena();
        let mut z = add(&mut g, "marujo", 0., 2.);
        // Marujo now wields an anchor. Use the other short-range frontliner.
        z.kind = "maquinista".into();
        z.hero = data().fighters.iter().find(|h| h.id == z.kind);
        z.d.range = 9.;
        assert!(z.hero.is_some() && z.d.shot.is_none());
        let (kind, goal) = g
            .combat_spacing(&z, &observed(&g), Some(Target::Player))
            .unwrap();
        assert_eq!(kind, Tactic::Flank);
        assert!((3.5..9.).contains(&dist(goal, g.player.pos)));
    }

    #[test]
    fn core_attackers_can_use_space_without_a_player_sighting() {
        let mut g = arena();
        g.mode = "defesa".into();
        g.core.pos = Vec3::ZERO;
        let z = add(&mut g, "cuspidor", 0., 3.);
        let (kind, goal) = g
            .combat_spacing(&z, &Awareness::default(), Some(Target::Core))
            .unwrap();
        assert_eq!(kind, Tactic::Flank);
        assert!(dist(goal, g.core.pos) > 6. && dist(goal, g.core.pos) < z.d.range);
    }

    #[test]
    fn last_gunner_keeps_the_lane_when_a_distant_player_is_idle() {
        let mut g = arena();
        g.mode = "defesa".into();
        g.core.pos = Vec3::ZERO;
        g.mission.wave = 2;
        g.mission.spawned = 9;
        g.mission.total = 9;
        g.player.pos = Vec3::Z * 5.65;
        // At the west corner of Vila the player was visible but the core
        // had just come into view. Flanking here cancelled every windup.
        let mut z = add(&mut g, "apicultor", -7.02, 4.08);
        z.hp = 36.;
        z.wind = 0.54;
        assert!(g.siege_distance(&z).is_some());
        assert!(g
            .combat_spacing(&z, &observed(&g), Some(Target::Core))
            .is_none());
        g.player.pos = z.pos + Vec3::X * 2.5;
        assert!(g
            .combat_spacing(&z, &observed(&g), Some(Target::Player))
            .is_some());
    }

    #[test]
    fn healthy_gunners_keep_their_capture_point_when_repositioning() {
        let mut g = arena();
        g.mode = "dominio".into();
        g.mission.zones = vec![Zone {
            pos: Vec3::ZERO,
            ..Default::default()
        }];
        g.player.pos = Vec3::new(0., 0., 0.8);
        let z = add(&mut g, "cuspidor", 0., -0.5);
        let (_, goal) = g
            .combat_spacing(&z, &observed(&g), Some(Target::Player))
            .unwrap();
        assert!(dist(goal, Vec3::ZERO) < 3.25);
    }

    #[test]
    fn team_steering_keeps_a_reachable_flank_during_transient_ally_occlusion() {
        let mut g = arena();
        g.teams = true;
        let mut z = add(&mut g, "cuspidor", 0., 10.);
        z.hero = data().fighters.iter().find(|h| h.id == "cuspidor");
        let passer = add(&mut g, "cuspidor", 2., 5.);
        g.enemies.last_mut().unwrap().velocity = Vec3::X * 2.;
        add(&mut g, "cuspidor", 0., 5.);
        let old = Vec3::new(4., 0., 10.);
        z.plan = Some(old);
        z.tactic = Tactic::Flank;
        z.tactic_until = g.time + 0.8;
        z.velocity = Vec3::X * 2.;
        let aim = g.team_lead(Target::Player);
        assert!(g.friendly_in_lane(&z, old, aim));
        let state = observed(&g);
        assert_eq!(
            g.combat_spacing(&z, &state, Some(Target::Player)),
            Some((Tactic::Flank, old))
        );

        // A wall is a persistent occlusion, unlike the ally in transit.
        g.enemies.retain(|a| a.id != passer.id);
        g.world.obstacles.push(Obstacle {
            x: 2.,
            z: 5.,
            w: 1.5,
            d: 0.5,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        assert_ne!(
            g.combat_spacing(&z, &state, Some(Target::Player)),
            Some((Tactic::Flank, old))
        );
    }

    #[test]
    fn team_dispersion_gives_support_its_own_clear_firing_lane() {
        let mut g = arena();
        g.teams = true;
        let mut z = add(&mut g, "cuspidor", 0., 10.);
        z.kind = "roqueiro".into();
        z.hero = data().fighters.iter().find(|h| h.id == "roqueiro");
        let mate = add(&mut g, "cuspidor", 2.5, 10.);
        let state = observed(&g);
        let (tactic, lane) = g.combat_spacing(&z, &state, Some(Target::Player)).unwrap();
        assert_eq!(tactic, Tactic::Flank);
        assert!(
            dist(mate.pos, lane) >= 4.5,
            "support still shares the blast radius: {lane:?}"
        );
        let aim = g.team_lead(Target::Player);
        assert!(dist(lane, g.player.pos) < z.d.range);
        assert!(g.team_shot_clear(&z, lane, Target::Player, aim));
        z.tactic = tactic;
        z.plan = Some(lane);
        z.tactic_until = g.time + 1.;
        z.pos = z.pos.lerp(lane, 0.2);
        assert_eq!(
            g.combat_spacing(&z, &state, Some(Target::Player)),
            Some((tactic, lane))
        );
    }

    #[test]
    fn team_dispersion_separates_common_objective_goals_without_leaving_them() {
        for (mode, radius) in [("dominio", 3.25), ("escolta", ESCORT_RADIUS)] {
            let mut g = arena();
            g.teams = true;
            g.mode = mode.into();
            g.mission.zones = vec![Zone {
                pos: Vec3::ZERO,
                ..Default::default()
            }];
            g.mission.cart.pos = Vec3::ZERO;
            let mut z = add(&mut g, "cuspidor", -8., 0.);
            z.hero = data().fighters.iter().find(|h| h.id == "cuspidor");
            let mate = add(&mut g, "cuspidor", 0.8, 0.);
            let state = Awareness::default();
            let (tactic, lane) = g
                .disperse_team_goal(&z, &state, Tactic::Capture, Vec3::ZERO)
                .unwrap();
            assert_eq!(tactic, Tactic::Capture);
            assert!(dist(lane, Vec3::ZERO) <= radius - 1.35);
            assert!(dist(lane, mate.pos) > 2.);
            z.tactic = tactic;
            z.plan = Some(lane);
            z.tactic_until = g.time + 1.;
            assert_eq!(
                g.disperse_team_goal(&z, &state, Tactic::Capture, Vec3::ZERO),
                Some((tactic, lane))
            );
        }
    }

    #[test]
    fn team_dispersion_respects_cover_and_melee_goals() {
        let mut g = arena();
        g.teams = true;
        let mut z = add(&mut g, "cuspidor", 0., 8.);
        z.hero = data().fighters.iter().find(|h| h.id == "cuspidor");
        let mate = add(&mut g, "cuspidor", 1., 8.);
        let goal = mate.pos;
        for tactic in [Tactic::Cover, Tactic::Retreat, Tactic::Flank] {
            assert_eq!(
                g.disperse_team_goal(&z, &Awareness::default(), tactic, goal),
                None
            );
        }
        z.kind = "marujo".into();
        z.hero = data().fighters.iter().find(|h| h.id == "marujo");
        z.d.shot = None;
        assert_eq!(
            g.disperse_team_goal(&z, &Awareness::default(), Tactic::Capture, goal),
            None
        );
    }
}
