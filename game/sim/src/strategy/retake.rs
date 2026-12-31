//! A short appointment on the approach to a lost objective. Only the team's
//! own positions, clocks and the public objective participate in the plan.
use super::*;
use crate::tactics::{role_front, role_support};

const CHECK_INTERVAL: f32 = 0.18;

#[derive(Default, Debug)]
pub(super) struct Orders {
    push: Option<Push>,
    check_at: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Goal {
    Zone(usize),
    Cart,
}

#[derive(Debug, Clone, Copy)]
struct Push {
    goal: Goal,
    pair: [u64; 2],
    expected: f32,
    release: f32,
    until: f32,
    post: Option<Vec3>,
    wing: u64,
    zone_offset: Vec3,
    angle: Option<Vec3>,
}

impl Game {
    pub(crate) fn clear_retakes(&mut self) {
        self.strategy.retakes = Default::default();
    }

    fn retake_goal(&self, ally: bool, active: Option<Push>) -> Option<Goal> {
        let m = &self.mission;
        if m.overtime {
            return None;
        }
        if self.mode == "dominio" && m.zones.len() == 3 {
            let sign = if ally { 1 } else { -1 };
            // A team keeps scoring even on contested flags. Count scoring
            // ticks instead of treating three held flags as one.
            let no_time = |score: u32, owner| {
                let rate = m.zones.iter().filter(|z| z.owner == owner).count() as u32;
                score + 11 * rate.max(1) >= m.goal_score
            };
            if no_time(m.friendly, 1) || no_time(m.hostile, -1) {
                return None;
            }
            for i in [self.base_index(ally) * 2, 1] {
                let owner = m.zones[i].owner;
                // Stay through the neutral part of a recapture, but never
                // slow the opening race for a new point.
                if owner == -sign || owner == 0 && active.is_some_and(|a| a.goal == Goal::Zone(i)) {
                    return Some(Goal::Zone(i));
                }
            }
        } else if self.mode == "escolta" {
            let c = &m.cart;
            let held = if c.attacking == ally {
                c.defenders > 0
                    || self.rival_level(ally) == 2
                        && c.attackers == 0
                        && self.strategy.reports[ally as usize]
                            .best(self.time, c.pos, 19., |s| !s.by_sound && self.time - s.at <= 3.5)
                            .is_some()
            } else {
                c.attackers > 0
            };
            if self.cart_allows_regroup() && (held || active.is_some()) {
                return Some(Goal::Cart);
            }
        }
        None
    }

    fn rally_point(&self, goal: Goal) -> Vec3 {
        match goal {
            Goal::Zone(i) => self.mission.zones[i].pos,
            Goal::Cart => self.mission.cart.pos,
        }
    }

    fn lane_covered(&self, ally: bool, goal: Goal) -> bool {
        let at = self.rally_point(goal);
        let team = if ally { &self.allies } else { &self.enemies };
        let mut nearby = team.iter().filter(|z| z.valid() && !z.hidden() && dist(z.pos, at) < 7.);
        // On Hard, one survivor at the cart can cover a reinforcing pair.
        // Use the same threshold as the pair approaches and when it forms.
        if goal == Goal::Cart && self.rival_level(ally) == 2 {
            nearby.nth(1).is_some()
        } else {
            nearby.next().is_some()
                || ally && self.player.hp > 0. && !self.hidden() && dist(self.player.pos, at) < 7.
        }
    }

    fn cart_free(&self, ally: bool, goal: Goal) -> bool {
        let c = &self.mission.cart;
        goal == Goal::Cart && c.attacking == ally && c.defenders == 0
    }

    // The first arrival can change lanes while the second catches up. Prefer
    // screened steps. If there's no safe step the bot plays normally.
    fn approach_post(&self, z: &Enemy, point: Vec3, cover: bool) -> Option<Vec3> {
        let gap = dist(z.pos, point);
        let toward = flat(z.pos - point).normalize_or_zero();
        let side = Vec3::new(-toward.z, 0., toward.x);
        let team = if z.ally { &self.allies } else { &self.enemies };
        let mut best = None;
        let mut cost = f32::INFINITY;
        let mut consider = |p: Vec3| {
            let walk = dist(p, z.pos);
            let depth = dist(p, point);
            let lateral = flat(p - point).dot(side).abs();
            if walk > if cover { 6. } else { 11. }
                || depth < if cover { 10. } else { 5. }
                || depth > gap.min(16.) + 0.75
                || lateral < 2.1
                || p.y > 1.7
            {
                return;
            }
            // Separate the supporting angle from the approach of the lead.
            if !cover
                && team.iter().any(|a| {
                    a.id != z.id
                        && a.valid()
                        && (dist(a.pos, p) < 3.5 || a.plan.is_some_and(|q| dist(q, p) < 3.5))
                })
            {
                return;
            }
            let score = walk * 0.42 + (depth - if cover { 13. } else { 8. }).abs() - lateral * 0.65;
            if score >= cost
                || self.in_base(p)
                || self.hazard_at(p, z.d.radius, z.ally)
                || !self.world.can_stand_height(p, z.d.radius, z.d.height)
                || !self.world.walk_segment(z.pos, p, z.d.radius, z.d.height)
            {
                return;
            }
            let clear = visible_segment(
                &self.world.obstacles,
                p + Vec3::Y * z.d.height * 0.68,
                point + Vec3::Y * 1.22,
                0.04,
            );
            if clear == cover {
                return;
            }
            best = Some(p);
            cost = score;
        };
        for s in &self.strategy.posts {
            consider(s.p);
        }
        for sign in [-1., 1.] {
            for length in [3.4, 5.8, 7.] {
                let depth = if cover { gap.min(13.) } else { gap.min(6.) };
                consider(point + toward * depth + side * length * sign);
            }
        }
        best
    }

    fn new_push(&self, ally: bool, goal: Goal) -> Option<Push> {
        let team = if ally { &self.allies } else { &self.enemies };
        let at = self.rally_point(goal);
        let reinforce = self.rival_level(ally) == 2 && goal == Goal::Cart;
        if self.lane_covered(ally, goal) {
            return None;
        }
        let mut candidates = team
            .iter()
            .filter(|z| {
                !self.is_human_id(z.id)
                    && (!reinforce || dist(z.pos, at) >= 7.)
                    && z.valid()
                    && z.frozen <= 0.
                    && !z.hidden()
                    && z.hp >= z.hp_max * 0.45
                    && z.stuck_time < 0.72
                    && !z.evading(self.time)
                    && !z.moving_to_cover()
                    && z.tactic != Tactic::Support
            })
            .collect::<Vec<_>>();
        candidates.sort_by(|a, b| {
            dist(a.pos, at)
                .total_cmp(&dist(b.pos, at))
                .then(a.id.cmp(&b.id))
        });
        let a = *candidates.first()?;
        let waiting = |z: &&Enemy| {
            !self.is_human_id(z.id) && z.hp <= 0. && z.respawn_wait - z.death <= 2.45
        };
        let b = candidates.get(1).copied().or_else(|| {
            team.iter()
                .filter(waiting)
                .min_by(|x, y| (x.respawn_wait - x.death).total_cmp(&(y.respawn_wait - y.death)))
        })?;
        let gap = dist(a.pos, at);
        let expected = if b.hp <= 0. {
            (b.respawn_wait - b.death).max(0.)
        } else {
            0.
        };
        let rear = if b.hp <= 0. {
            self.base(ally)?.center()
        } else {
            b.pos
        };
        let behind = dist(rear, at) - gap;
        if behind > 25. {
            return None;
        }
        let post = if behind > 4. && gap > 10. && gap < 19. && self.time - a.damage_at > 1. {
            self.approach_post(a, at, true)
        } else {
            None
        };
        // Send the close-range teammate to the objective. Keep
        // the stronger ranged weapon on an independent firing angle.
        let screen = |z: &Enemy| {
            z.d.range + if role_support(&z.kind) { 5. } else { 0. }
                - if role_front(&z.kind) { 5. } else { 0. }
        };
        let wing = if screen(a) > screen(b) { a.id } else { b.id };
        // A remembered sighting may suggest an angle, but should never
        // delay the first runner when nobody is contesting the cart.
        let wait = if self.cart_free(ally, goal) {
            0.
        } else if gap > 19. {
            ((gap - 10.) / 4.6).min(10.) + expected
        } else if post.is_some() {
            ((behind - 2.5) / 4.8).clamp(0., 2.35)
        } else {
            0.
        };
        // Both runners need the same orientation. Mirroring each runner's
        // own heading would put them on the same spot after a wide split.
        let approach = flat(at - a.pos).normalize_or_zero();
        Some(Push {
            goal,
            zone_offset: Vec3::new(-approach.z, 0., approach.x) * 1.65,
            expected: self.time + expected + 0.3,
            pair: [a.id, b.id],
            wing,
            post,
            angle: None,
            release: self.time + wait,
            until: self.time + wait + 6.,
        })
    }

    // Respawns happen after the team decision. Give the new runner an order
    // before the first step, without cancelling a failed push's cooldown.
    pub(crate) fn retake_on_respawn(&mut self, ally: bool) {
        let orders = &mut self.strategy.retakes[ally as usize];
        if orders.push.is_none() && orders.check_at <= self.time + CHECK_INTERVAL {
            orders.check_at = self.time;
        }
    }

    pub(crate) fn coordinate_retakes(&mut self) {
        if !matches!(self.mode.as_str(), "dominio" | "escolta") {
            return;
        }
        for ally in [false, true] {
            let orders = &self.strategy.retakes[ally as usize];
            // Cancel a staging order on the very frame overtime starts,
            // even when the last tactical check was just a tick ago.
            if self.time < orders.check_at && !(self.mission.overtime && orders.push.is_some()) {
                continue;
            }
            let previous = orders.push;
            let level = self.rival_level(ally);
            let mut next = self.time + [CHECK_INTERVAL, 0.16, 0.12][level];
            let plan = self.retake_goal(ally, previous).and_then(|goal| {
                let Some(mut p) = previous.filter(|p| p.goal == goal) else {
                    return self.new_push(ally, goal);
                };
                let team = if ally { &self.allies } else { &self.enemies };
                let at = self.rally_point(goal);
                if self.time >= p.until
                    || p.pair.iter().any(|id| {
                        !team.iter().any(|z| {
                            z.id == *id
                                && (z.valid() && z.frozen <= 0.
                                    || *id == p.pair[1] && self.time < p.expected && z.hp <= 0.)
                        })
                    })
                {
                    next = self.time + [1.25, 0.98, 0.72][level];
                    return None;
                }
                if p.release > self.time
                    && (self.lane_covered(ally, goal)
                        || self.cart_free(ally, goal)
                        || team.iter().any(|z| {
                            if !p.pair.contains(&z.id) || !z.valid() {
                                return false;
                            }
                            let gap = dist(z.pos, at);
                            // Once the wing is actually covering the lane,
                            // the runner can leave cover before the meeting.
                            level == 2 && goal == Goal::Cart && gap < 7.
                                || self.time - z.damage_at < 0.5 && gap < 14.
                                || z.id == p.pair[1] && gap < 13.
                                || z.id == p.wing
                                    && gap < 19.
                                    && (z.wind > 0. || z.attack > 0.)
                                    && z.awareness.observed(self.time).is_some_and(|s| {
                                        dist(z.pos, s) <= z.d.range && dist(s, at) < 10.
                                    })
                        }))
                {
                    p.release = self.time;
                }
                if p.angle.is_none() && self.time + 0.8 >= p.release {
                    if let Some(z) = team.iter().find(|z| {
                        z.id == p.wing
                            && z.d.range > 9.
                            && dist(z.pos, at) < 19.
                            && dist(z.pos, at) > 6.
                    }) {
                        p.angle = self.approach_post(z, at, false);
                    }
                }
                Some(p)
            });
            self.strategy.retakes[ally as usize] = Orders {
                push: plan,
                check_at: next,
            };
        }
    }

    pub(crate) fn retaking(&self, z: &Enemy) -> bool {
        self.strategy.retakes[z.ally as usize]
            .push
            .is_some_and(|p| p.pair.contains(&z.id))
    }

    pub(crate) fn paired_lead(&self, z: &Enemy) -> bool {
        self.strategy.retakes[z.ally as usize]
            .push
            .is_some_and(|p| {
                p.goal == Goal::Cart
                    && p.pair.contains(&z.id)
                    && z.id != p.wing
                    && z.hp > z.hp_max * 0.52
            })
    }

    pub(crate) fn paired_exit(&self, z: &Enemy) -> Option<(f32, bool)> {
        let p = self.strategy.retakes[z.ally as usize].push?;
        let i = p.pair.iter().position(|&id| id == z.id)?;
        // A fixed flag can be covered from a flank. A moving cart needs
        // both runners to stay close enough to reach the next bend.
        let flank = matches!(p.goal, Goal::Zone(_)) && p.wing == z.id;
        Some((if i == 0 { -1. } else { 1. }, flank))
    }

    /// A leading bot jogs up to the fighting lane while its partner
    /// catches up. A distant glimpse outside weapon reach need not break
    /// formation. Damage, a close contact or the end of staging still do.
    pub(crate) fn approach_pace(&self, z: &Enemy) -> f32 {
        let Some(p) = self.strategy.retakes[z.ally as usize].push else {
            return 1.;
        };
        if self.time >= p.release
            || !p.pair.contains(&z.id)
            || z.awareness.has_visual
                && z.awareness.last_seen.is_none_or(|q| dist(z.pos, q) <= z.d.range)
            || self.time - z.damage_at < 1.
            || !z.tactic.can_escort()
            || z.evading(self.time)
            || self.hazard_at(z.pos, z.d.radius, z.ally)
        {
            return 1.;
        }
        let at = self.rally_point(p.goal);
        let squad = if z.ally { &self.allies } else { &self.enemies };
        let Some(mate) = squad
            .iter()
            .find(|a| a.id != z.id && p.pair.contains(&a.id))
        else {
            return 1.;
        };
        if !mate.valid() {
            return if self.time < p.expected { 0.38 } else { 1. };
        }
        let lead = dist(mate.pos, at) - dist(z.pos, at);
        (1. - (lead - 1.5) * 0.14).clamp(0.46, 1.)
    }

    pub(crate) fn retake_order(
        &self,
        z: &Enemy,
        tactic: Tactic,
        seen: Option<Vec3>,
    ) -> Option<(Tactic, Vec3)> {
        let p = self.strategy.retakes[z.ally as usize].push?;
        if !p.pair.contains(&z.id)
            || !tactic.can_escort()
            || z.evading(self.time)
            || z.hp < z.hp_max * 0.4
            || z.stuck_time > 0.55
            || z.hidden()
            || z.buried()
            || self.hazard_at(z.pos, z.d.radius, z.ally)
        {
            return None;
        }
        let at = self.rally_point(p.goal);
        let gap = dist(z.pos, at);
        // Once a runner reaches the empty ring's approach, keep the
        // escort assignment instead of recalling it to a firing angle.
        if gap < 4.
            || p.goal == Goal::Cart && gap < 7. && !self.cart_occupied(z.ally, None)
            || seen.is_some_and(|s| {
                dist(z.pos, s) <= z.d.range
                    && (gap < 6.
                        || z.d.range < 10.
                        || z.id != p.wing && p.goal != Goal::Cart && !self.backed_approach(z))
            })
        {
            return None;
        }
        let squad = if z.ally { &self.allies } else { &self.enemies };
        if let Some(mate) = squad
            .iter()
            .find(|a| a.id != z.id && p.pair.contains(&a.id) && a.valid())
        {
            if gap > 15.
                && dist(mate.pos, at) + 3. < gap
                && dist(z.pos, mate.pos) > 8.
                && !self.sheltered(mate.pos, z.ally)
                && seen.is_none()
            {
                let axis = flat(at - mate.pos).normalize_or_zero();
                let side = Vec3::new(-axis.z, 0., axis.x) * 4.25;
                let forward = mate.pos + axis * 2.;
                if let Some(pos) = [forward + side, forward - side].into_iter().find(|&s| {
                    !self.in_base(s)
                        && !self.hazard_at(s, z.d.radius, z.ally)
                        && self.world.can_stand_height(s, z.d.radius, z.d.height)
                        && self.world.walk_segment(mate.pos, s, z.d.radius, z.d.height)
                }) {
                    return Some((Tactic::Capture, pos));
                }
            }
        }
        if self.time < p.release
            && z.id == p.pair[0]
            && seen.is_none()
            && self.time - z.damage_at > 0.55
        {
            if let Some(post) = p.post.filter(|&q| !self.hazard_at(q, z.d.radius, z.ally)) {
                return Some((Tactic::Defend, post));
            }
        }
        if z.id == p.wing
            && self.time >= p.release
            && (p.goal != Goal::Cart || !self.last_escort(z))
            && (gap > 7. || seen.is_none())
        {
            if let Some(post) = p
                .angle
                .filter(|&q| dist(q, at) < 12. && !self.hazard_at(q, z.d.radius, z.ally))
            {
                return Some((Tactic::Defend, post));
            }
        }
        // Keep normal final escort slots and their height/track checks.
        if p.goal == Goal::Cart {
            return None;
        }
        let offset = if z.id == p.wing { p.zone_offset } else { -p.zone_offset };
        let lane = at + offset;
        let goal = if self.world.can_stand_height(lane, z.d.radius, z.d.height)
            && self.at_zone(lane, z.d.height, at)
            && !self.hazard_at(lane, z.d.radius, z.ally)
        {
            lane
        } else {
            at
        };
        Some((Tactic::Capture, goal))
    }

    /// A healthy frontliner under fire can keep closing the last gap while a
    /// partner is covering it. A lone or exposed supporter still takes cover.
    pub(crate) fn backed_approach(&self, z: &Enemy) -> bool {
        let Some(p) = self.strategy.retakes[z.ally as usize].push else {
            return false;
        };
        let cart = p.goal == Goal::Cart;
        if !cart && !p.pair.contains(&z.id)
            || z.hp < z.hp_max * if cart { 0.46 } else { 0.58 }
            || z.hidden()
            || self.hazard_at(z.pos, z.d.radius, z.ally)
        {
            return false;
        }
        let at = self.rally_point(p.goal);
        if dist(z.pos, at) > if cart { 27. } else { 19. } {
            return false;
        }
        let team = if z.ally { &self.allies } else { &self.enemies };
        team.iter().any(|a| {
            a.id != z.id
                && (cart || p.pair.contains(&a.id))
                && a.valid()
                && !a.hidden()
                && a.frozen <= 0.
                && dist(a.pos, z.pos) < if cart { 15. } else { 11. }
                && !a.evading(self.time)
                && a.hp >= a.hp_max * 0.4
                && (a.awareness.observed(self.time).is_some()
                    || dist(a.pos, at) < 9.
                    || cart && (a.attack > 0. || a.wind > 0.) && dist(a.pos, at) < 27.)
        })
    }

    // A covered crossing is a short run straight ahead. Respect the lead
    // that is still waiting, the weapon wind-up and any defensive orders.
    pub(crate) fn crossing_run(&self, z: &Enemy, movement: Vec3) -> bool {
        let push = self.strategy.retakes[z.ally as usize].push;
        if push.is_none() && (self.mode != "escolta" || self.rival_level(z.ally) != 2) {
            return false;
        }
        if !z.tactic.can_escort()
            || z.hp < z.hp_max * 0.48
            || z.hidden()
            || !z.grounded()
            || z.wind > 0.
            || z.attack > 0.
            || z.evading(self.time)
            || z.armored()
            || z.slow > 0.
            || z.speed_up > 0.
            || z.stuck_time > 0.35
            || z.heading_error(movement).abs() > 0.55
            || movement.length_squared() < 0.36
        {
            return false;
        }
        // An open objective merits a brief, forward sprint. A firefight,
        // a nearby teammate in the way or an active pair order takes priority.
        let Some(p) = push else {
            let team = if z.ally { &self.allies } else { &self.enemies };
            if !matches!(z.tactic, Tactic::Capture | Tactic::Defend)
                || z.hp < z.hp_max * 0.6
                || z.spawn_protection > 0.
                || z.awareness.incoming(self.time).is_some()
                || z.awareness.observed(self.time).is_some()
                || team.iter().any(|a| {
                    a.id != z.id && a.valid() && dist(a.pos, z.pos) < 2.25
                        && flat(a.pos - z.pos).dot(movement) > 0.
                })
            {
                return false;
            }
            let cart = self.mission.cart.pos;
            return z.plan.is_some_and(|spot| dist(spot, cart) < ESCORT_RADIUS)
                && (6.0..=34.).contains(&dist(z.pos, cart))
                && flat(cart - z.pos).normalize_or_zero().dot(movement.normalize_or_zero()) > 0.72;
        };
        if p.goal != Goal::Cart && !p.pair.contains(&z.id) {
            return false;
        }
        let at = self.rally_point(p.goal);
        let gap = dist(z.pos, at);
        if !(5.0..=28.).contains(&gap)
            || flat(at - z.pos)
                .normalize_or_zero()
                .dot(movement.normalize_or_zero())
                < 0.62
        {
            return false;
        }
        let squad = if z.ally { &self.allies } else { &self.enemies };
        let Some(mate) = squad
            .iter()
            .find(|a| a.id != z.id && p.pair.contains(&a.id) && a.valid())
        else {
            return false;
        };
        let trailing = dist(mate.pos, at) + 3. < gap
            && (p.pair.contains(&z.id) || dist(mate.pos, z.pos) < 15.);
        // Close a gap with the runner, or cross while the shooter has a
        // sighting. A gunner who can engage already should keep firing.
        trailing
            || z.id != p.wing
                && (self.backed_approach(z)
                    || p.goal == Goal::Cart && z.awareness.incoming(self.time).is_some())
    }

    pub(crate) fn partner_focus(&self, z: &Enemy, foe: Target) -> bool {
        let Some(p) = self.strategy.retakes[z.ally as usize].push else {
            return false;
        };
        if !p.pair.contains(&z.id) {
            return false;
        }
        let team = if z.ally { &self.allies } else { &self.enemies };
        team.iter().any(|a| {
            a.id != z.id
                && p.pair.contains(&a.id)
                && a.valid()
                && a.target == Some(foe)
                && a.awareness.observed(self.time).is_some()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strategy::tests::game;

    fn lost_middle() -> Game {
        let mut g = game("dominio");
        g.enemies.truncate(2);
        g.mission.zones[1].pos = Vec3::ZERO;
        g.mission.zones[1].owner = 1;
        g.mission.zones[2].owner = -1;
        g.enemies[0].pos = Vec3::Z * 20.;
        g.enemies[1].pos = Vec3::Z * 26.;
        for a in &mut g.enemies {
            a.angle = std::f32::consts::PI;
        }
        g
    }

    #[test]
    fn neutral_starts_and_lone_gunners_have_no_wait_order() {
        let mut g = lost_middle();
        g.mission.zones[1].owner = 0;
        g.coordinate_retakes();
        assert!(!g.retaking(&g.enemies[0]));
        g.mission.zones[1].owner = 1;
        g.time += 0.2;
        g.partner_id = Some(g.enemies[1].id);
        g.coordinate_retakes();
        assert!(!g.retaking(&g.enemies[0]));
        assert_eq!(g.approach_pace(&g.enemies[0]), 1.);
        g.time += 0.2;
        g.partner_id = None;
        g.enemies[1].hp = 0.;
        g.enemies[1].respawn_wait = 9.;
        g.coordinate_retakes();
        assert!(!g.retaking(&g.enemies[0]));
    }

    #[test]
    fn a_returning_pair_gets_its_order_before_committing_to_a_door() {
        let mut g = Game::new(
            Config {
                mode: "dominio".into(),
                ..Default::default()
            },
            91,
        );
        g.time = 30.;
        g.mission.zones[1].owner = 1;
        for (i, z) in g.enemies.iter_mut().enumerate() {
            z.hp = 0.;
            z.death = 0.;
            z.respawn_wait = 1.62 * i as f32;
        }
        let runner = Target::Enemy(0);
        g.coordinate_retakes();
        assert!(!g.retaking(g.bot(runner)));
        g.place_bot(runner, false);
        g.time += 1. / 45.;
        g.coordinate_retakes();
        assert!(g.retaking(g.bot(runner)));
        assert!(g.leave_home(runner));
        let goal = g.bot(runner).plan.unwrap();
        let room = g.base(false).unwrap();
        let (_, flank) = g.paired_exit(g.bot(runner)).unwrap();
        assert_eq!((goal.z - room.z).abs() > room.d * 0.5, flank);
        assert_eq!((goal.x - room.x).abs() > room.w * 0.5, !flank);
        // With the point recovered, keep walking to the same door.
        g.mission.zones[1].owner = -1;
        g.time += 0.25;
        g.coordinate_retakes();
        assert!(!g.retaking(g.bot(runner)));
        assert!(g.leave_home(runner));
        assert_eq!(g.bot(runner).plan, Some(goal));
        g.place_bot(runner, false);
        assert!(g.bot(runner).motion.home_exit.is_none());
    }

    #[test]
    fn a_covered_runner_keeps_the_flag_in_reach_when_a_defender_appears() {
        let mut g = lost_middle();
        g.enemies[0].pos = Vec3::Z * 10.;
        g.enemies[1].pos = Vec3::new(4., 0., 11.);
        g.coordinate_retakes();
        let lead = &g.enemies[0];
        assert!(!g.backed_approach(lead));
        assert!(g
            .retake_order(lead, Tactic::Attack, Some(Vec3::ZERO))
            .is_none());
        g.enemies[1].awareness.has_visual = true;
        g.enemies[1].awareness.last_seen = Some(Vec3::ZERO);
        let lead = &g.enemies[0];
        assert!(g.backed_approach(lead));
        let (order, point) = g
            .retake_order(lead, Tactic::Attack, Some(Vec3::ZERO))
            .unwrap();
        assert_eq!(order, Tactic::Capture);
        assert!(g.at_zone(point, lead.d.height, Vec3::ZERO));
        g.enemies[1].hp = 0.;
        assert!(!g.backed_approach(&g.enemies[0]));
    }

    #[test]
    fn wing_has_a_separate_angle_and_can_return_fire() {
        let mut g = lost_middle();
        g.coordinate_retakes();
        let a = &g.enemies[0];
        let b = &g.enemies[1];
        assert!(g.retaking(a) && g.retaking(b));
        let (a_side, a_flank) = g.paired_exit(a).unwrap();
        let (b_side, b_flank) = g.paired_exit(b).unwrap();
        assert_ne!(a_side, b_side);
        assert_ne!(a_flank, b_flank);
        assert!((0.45..0.96).contains(&g.approach_pace(a)));
        assert_eq!(g.approach_pace(b), 1.);
        // A hit ends the jog immediately. It never supplies a target.
        g.enemies[0].damage_at = g.time;
        assert_eq!(g.approach_pace(&g.enemies[0]), 1.);
        assert!(!g.partner_focus(&g.enemies[0], Target::Player));
        g.enemies[1].target = Some(Target::Player);
        g.enemies[1].awareness.has_visual = true;
        g.enemies[1].awareness.last_seen = Some(g.player.pos);
        assert!(g.partner_focus(&g.enemies[0], Target::Player));
        g.enemies[1].awareness.has_visual = false;
        assert!(!g.partner_focus(&g.enemies[0], Target::Player));
        g.enemies[0].pos = Vec3::Z * 11.;
        g.enemies[1].pos = Vec3::Z * 12.;
        g.time += 0.2;
        g.coordinate_retakes();
        let (t, a) = g
            .retake_order(&g.enemies[0], Tactic::Capture, None)
            .unwrap();
        let (u, b) = g
            .retake_order(&g.enemies[1], Tactic::Capture, None)
            .unwrap();
        assert!(t != u && dist(a, b) > 3.);
        assert!(g
            .retake_order(&g.enemies[0], Tactic::Retreat, None)
            .is_none());
        assert!(g
            .retake_order(&g.enemies[1], Tactic::Support, None)
            .is_none());
    }

    #[test]
    fn a_distant_sighting_keeps_the_pair_together_until_the_wing_can_cover() {
        let mut g = lost_middle();
        g.coordinate_retakes();
        let start = g.strategy.retakes[0].push.unwrap();
        let lead = &mut g.enemies[0];
        lead.d.range = 10.;
        lead.awareness.has_visual = true;
        lead.awareness.last_seen = Some(Vec3::ZERO);
        assert!(g.approach_pace(&g.enemies[0]) < 1.);
        let wing = g.enemies.iter_mut().find(|z| z.id == start.wing).unwrap();
        wing.pos = Vec3::Z * 17.;
        wing.d.range = 22.;
        wing.wind = 0.15;
        wing.awareness.has_visual = true;
        wing.awareness.last_seen = Some(Vec3::ZERO);
        g.time += 0.2;
        g.coordinate_retakes();
        assert!(g.retaking(&g.enemies[0]));
        assert_eq!(g.strategy.retakes[0].push.unwrap().release, g.time);
    }

    #[test]
    fn opposite_approaches_keep_separate_capture_lanes_after_rounding_a_corner() {
        let mut g = lost_middle();
        g.coordinate_retakes();
        g.enemies[0].pos = Vec3::Z * 5.;
        g.enemies[1].pos = Vec3::NEG_Z * 5.;
        let lane = |z| g.retake_order(z, Tactic::Capture, None).unwrap().1;
        let a = lane(&g.enemies[0]);
        let b = lane(&g.enemies[1]);
        assert!(dist(a, b) > 3.);
        for (z, p) in g.enemies.iter().zip([a, b]) {
            assert!(g.at_zone(p, z.d.height, g.mission.zones[1].pos));
        }
    }

    #[test]
    fn two_scoring_zones_leave_no_time_to_wait_for_reinforcements() {
        let mut g = lost_middle();
        g.mission.hostile = 130;
        g.mission.zones[0].owner = 0;
        g.coordinate_retakes();
        assert!(g.retaking(&g.enemies[0]));
        g.mission.zones[0].owner = -1;
        g.mission.zones[0].blocked = true;
        g.time += 0.2;
        g.coordinate_retakes();
        assert!(!g.retaking(&g.enemies[0]));
        assert_eq!(g.approach_pace(&g.enemies[0]), 1.);
    }

    #[test]
    fn a_failed_or_frozen_partner_cannot_hold_up_the_survivor() {
        let mut g = lost_middle();
        g.coordinate_retakes();
        assert!(g.retaking(&g.enemies[0]));
        g.enemies[1].frozen = 1.;
        g.time += 0.2;
        g.coordinate_retakes();
        assert_eq!(g.approach_pace(&g.enemies[0]), 1.);
        g.enemies[1].frozen = 0.;
        g.time += 0.2;
        g.coordinate_retakes();
        assert!(!g.retaking(&g.enemies[0]));
        g.time += 1.3;
        g.coordinate_retakes();
        assert!(g.retaking(&g.enemies[0]));
        g.mission.overtime = true;
        g.coordinate_retakes();
        assert!(!g.retaking(&g.enemies[0]));
    }

    #[test]
    fn losing_home_takes_priority_and_capturing_ends_the_order() {
        let mut g = lost_middle();
        g.mission.zones[2].owner = 1;
        g.mission.zones[2].pos = Vec3::X * 15.;
        g.coordinate_retakes();
        assert_eq!(g.strategy.retakes[0].push.unwrap().goal, Goal::Zone(2));
        g.mission.zones[2].owner = -1;
        g.time += 0.2;
        g.coordinate_retakes();
        assert_eq!(g.strategy.retakes[0].push.unwrap().goal, Goal::Zone(1));
        g.mission.zones[1].owner = -1;
        g.time += 0.2;
        g.coordinate_retakes();
        assert!(g.strategy.retakes[0].push.is_none());
    }

    #[test]
    fn crossing_run_needs_a_forward_opening_and_a_fit_runner() {
        let mut g = Game::new(
            Config {
                mode: "escolta".into(),
                ..Default::default()
            },
            71,
        );
        g.time = 30.;
        let c = &mut g.mission.cart;
        c.pos = Vec3::ZERO;
        c.countdown = 0.;
        c.defenders = 1;
        c.attackers = 1;
        g.mission.remaining = 70.;
        g.enemies.truncate(2);
        for (i, z) in g.enemies.iter_mut().enumerate() {
            z.pos = Vec3::Z * (13. + i as f32 * 7.);
            z.angle = std::f32::consts::PI;
            z.damage_at = -5.;
            z.spawn_protection = 0.;
        }
        g.coordinate_retakes();
        let mut runner = g.enemies[1].clone();
        assert!(g.crossing_run(&runner, -Vec3::Z));
        assert!(!g.crossing_run(&runner, Vec3::Z));
        runner.wind = 0.3;
        assert!(!g.crossing_run(&runner, -Vec3::Z));
        runner.wind = 0.;
        runner.slow = 0.3;
        assert!(!g.crossing_run(&runner, -Vec3::Z));
        runner.slow = 0.;
        runner.tactic = Tactic::Cover;
        assert!(!g.crossing_run(&runner, -Vec3::Z));
        runner.tactic = g.enemies[1].tactic;
        runner.hp = runner.hp_max * 0.25;
        assert!(!g.crossing_run(&runner, -Vec3::Z));
    }

    #[test]
    fn escort_fighter_strikes_within_reach_before_following_a_distant_call() {
        let mut g = game("escolta");
        g.mission.cart.attacking = false;
        g.mission.cart.pos = Vec3::ZERO;
        g.enemies.truncate(2);
        let hammer = data().fighters.iter().find(|h| h.id == "ferreiro").unwrap();
        g.enemies[0] = g.squad_member(hammer, false, 0);
        for (i, z) in g.enemies.iter_mut().enumerate() {
            z.pos = Vec3::Z * (12. + i as f32 * 4.);
            z.angle = std::f32::consts::PI;
            z.hp = z.hp_max;
            z.spawn_protection = 0.;
        }
        let mut foe = g.squad_member(g.hero, true, 0);
        foe.hp = foe.hp_max;
        foe.pos = Vec3::Z * 9.2;
        foe.spawn_protection = 0.;
        g.allies.push(foe);
        g.player.pos = Vec3::Z * 4.;
        g.strategy.retakes[0].push = Some(g.new_push(false, Goal::Cart).unwrap());
        g.enemies[1].target = Some(Target::Player);
        g.enemies[1].awareness.has_visual = true;
        g.enemies[1].awareness.last_seen = Some(g.player.pos);
        assert!(g.partner_focus(&g.enemies[0], Target::Player));
        let pick = |g: &Game| {
            g.perceive(&g.enemies[0], &[Target::Player, Target::Ally(0)], 20.)
                .contact
        };
        assert_eq!(pick(&g), Some(Target::Ally(0)));
        g.allies[0].pos.z = 8.;
        assert_eq!(pick(&g), Some(Target::Player));
    }

    #[test]
    fn wing_releases_the_firing_post_on_arrival_at_an_empty_cart() {
        let mut g = game("escolta");
        g.mission.cart.attacking = false;
        g.mission.cart.pos = Vec3::ZERO;
        g.enemies.truncate(2);
        for (i, z) in g.enemies.iter_mut().enumerate() {
            z.pos = Vec3::Z * (12. + i as f32 * 4.);
            z.spawn_protection = 0.;
        }
        let mut pair = g.new_push(false, Goal::Cart).unwrap();
        pair.angle = Some(Vec3::X * 8.);
        g.strategy.retakes[0].push = Some(pair);
        let wing = g.enemies.iter().find(|a| a.id == pair.wing).unwrap();
        let mut runner = wing.clone();
        runner.pos = Vec3::Z * 6.;
        assert!(g.retake_order(&runner, Tactic::Capture, None).is_none());
        runner.pos = Vec3::Z * 9.;
        assert_eq!(
            g.retake_order(&runner, Tactic::Capture, None),
            Some((Tactic::Defend, Vec3::X * 8.))
        );
    }

    #[test]
    fn hard_runners_cross_to_the_cart_without_delaying_an_open_lane() {
        let mut g = game("escolta");
        g.solo_team_level = Some(2);
        g.mission.remaining = 80.;
        g.mission.cart.countdown = 0.;
        g.mission.cart.attacking = false;
        g.mission.cart.pos = Vec3::ZERO;
        g.enemies.truncate(2);
        for (i, z) in g.enemies.iter_mut().enumerate() {
            z.pos = Vec3::Z * (21. + i as f32 * 6.);
            z.angle = std::f32::consts::PI;
            z.tactic = Tactic::Capture;
            z.plan = Some(Vec3::ZERO);
            z.spawn_protection = 0.;
        }
        // Even if a recent report suggested a threat, don't march slowly
        // to an empty cart. Only a confirmed contest justifies waiting.
        let pair = g.new_push(false, Goal::Cart).unwrap();
        assert_eq!(pair.release, g.time);
        assert!(g.crossing_run(&g.enemies[0], -Vec3::Z));
        g.mission.cart.defenders = 1;
        g.coordinate_retakes();
        assert!(g.approach_pace(&g.enemies[0]) < 1.);
        g.mission.cart.defenders = 0;
        g.time += 0.15;
        g.coordinate_retakes();
        assert_eq!(g.approach_pace(&g.enemies[0]), 1.);
        g.clear_retakes();
        g.enemies[1].pos = g.enemies[0].pos - Vec3::Z;
        assert!(!g.crossing_run(&g.enemies[0], -Vec3::Z));
        g.enemies.pop();
        g.enemies[0].plan = Some(Vec3::X * 8.);
        assert!(!g.crossing_run(&g.enemies[0], -Vec3::Z));
        g.enemies[0].plan = Some(Vec3::ZERO);
        for level in [None, Some(0), Some(1)] {
            g.solo_team_level = level;
            assert!(!g.crossing_run(&g.enemies[0], -Vec3::Z));
        }
    }

    #[test]
    fn one_escort_can_cover_a_reinforcing_pair_without_being_recalled() {
        let mut g = Game::new(
            Config {
                mode: "escolta".into(),
                difficulty: 2,
                ..Default::default()
            },
            71,
        );
        g.time = 30.;
        let cart = &mut g.mission.cart;
        cart.countdown = 0.;
        cart.travel = cart.total * 0.5;
        cart.pos = cart.at(cart.travel);
        cart.defenders = 1;
        cart.attackers = 1;
        let here = cart.pos;
        for (z, gap) in g.enemies.iter_mut().zip([0., 21., 27., 32.]) {
            z.pos = here + Vec3::Z * gap;
            z.damage_at = -5.;
        }
        let goal = g.retake_goal(false, None).unwrap();
        let push = g.new_push(false, goal).unwrap();
        assert_eq!(push.pair, [g.enemies[1].id, g.enemies[2].id]);
        g.solo_team_level = Some(1);
        assert!(g.new_push(false, goal).is_none());
        g.solo_team_level = Some(2);
        g.coordinate_retakes();
        g.time += 0.2;
        g.coordinate_retakes();
        assert!(!g.retaking(&g.enemies[0]));
        assert!(g.retaking(&g.enemies[1]));
        assert!(g.approach_pace(&g.enemies[1]) < 1.);
        assert_eq!(g.approach_pace(&g.enemies[2]), 1.);
        g.enemies[1].pos = here + Vec3::X * 3.;
        g.time += 0.2;
        g.coordinate_retakes();
        assert_eq!(g.approach_pace(&g.enemies[1]), 1.);
        assert!(g.new_push(false, goal).is_none());

        // The first leg ended short. The second side is already close to winning.
        g.mission.cart.first = Some(Delivery {
            meters: g.mission.cart.travel + 6.,
            ..Default::default()
        });
        assert!(!g.cart_allows_regroup());
        assert!(g.retake_goal(false, Some(push)).is_none());
        g.mission.cart.first = Some(Delivery {
            seconds: g.mission.cart.elapsed + 9.,
            complete: true,
            ..Default::default()
        });
        assert!(!g.cart_allows_regroup());
        g.mission.cart.first = None;
        g.mission.overtime = true;
        assert!(!g.cart_allows_regroup());
    }

    #[test]
    fn escort_synchronizes_with_an_imminent_respawn_but_never_through_overtime() {
        let mut g = Game::new(
            Config {
                mode: "escolta".into(),
                ..Default::default()
            },
            71,
        );
        g.time = 30.;
        let room = g.base(false).unwrap().center();
        let cart = &mut g.mission.cart;
        cart.countdown = 0.;
        cart.pos = cart.at(cart.total * 0.5);
        cart.travel = cart.total * 0.5;
        cart.defenders = 1;
        cart.attackers = 1;
        for (i, z) in g.enemies.iter_mut().enumerate() {
            z.pos = room;
            z.hp = if i == 0 { z.hp_max } else { 0. };
            z.respawn_wait = if i == 1 { 1.6 } else { 5. };
            z.death = 0.;
            z.damage_at = -5.;
        }
        g.coordinate_retakes();
        let a = &g.enemies[0];
        assert!(g.retaking(a));
        assert!((0.3..1.).contains(&g.approach_pace(a)));
        // If the second bot cannot actually respawn, release the first.
        g.time += 2.1;
        g.coordinate_retakes();
        assert_eq!(g.approach_pace(&g.enemies[0]), 1.);
        assert!(!g.retaking(&g.enemies[0]));
        g.time += 1.5;
        g.mission.remaining = 8.;
        g.coordinate_retakes();
        assert!(!g.retaking(&g.enemies[0]));
    }
}
