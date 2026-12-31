use super::*;
use crate::tactics::{role_front, role_support};
use std::f32::consts::TAU;

fn bearing(angle: f32) -> Vec3 {
    Vec3::new(angle.sin(), 0., angle.cos())
}

impl Cart {
    /// Estimate where a returning guard can meet the moving cart. Follow
    /// the public rail around bends, never a hidden player's trajectory.
    fn interception(&self, z: &Enemy, screen: bool) -> Option<(Vec3, Vec3)> {
        let gap = dist(z.pos, self.pos);
        if gap <= 14. || !self.moving() {
            return None;
        }
        let pace = (z.hero?.speed * z.travel_pace()).max(1.);
        let finish = self
            .first
            .filter(|d| !d.complete)
            .map_or(self.total, |d| d.meters);
        let ahead = ((gap - 6.) * self.push_speed() / pace).min(18.);
        // A free gunner covers the exit from the bend. The lead and the
        // second guard still take the direct approach. Converge near it.
        let extra = if screen {
            ((gap - 14.) * 0.4).min(z.d.range * 0.5).min(10.)
        } else {
            0.
        };
        let m = (self.travel + ahead + extra).min(finish - 2.);
        let spot = self.at(m);
        let forward = (self.at(m + 1.) - self.at(m - 1.)).try_normalize()?;
        // Use the defender's right, matching the near-cart formation.
        Some((spot, Vec3::new(-forward.z, 0., forward.x)))
    }

    fn axis(&self) -> Vec3 {
        let ahead = self.at(self.travel + 5.);
        let behind = self.at(self.travel - 5.);
        (ahead - behind)
            .try_normalize()
            .unwrap_or_else(|| bearing(self.angle))
    }
}

impl Game {
    /// On the return leg an earlier time or a partial delivery can end play
    /// before the clock runs down or the cart reaches the end of the rail.
    pub(crate) fn cart_allows_regroup(&self) -> bool {
        let m = &self.mission;
        let c = &m.cart;
        let deadline = c
            .first
            .filter(|f| f.complete)
            .map_or(m.remaining, |f| f.seconds - c.elapsed);
        let finish = c
            .first
            .filter(|f| !f.complete)
            .map_or(c.total, |f| f.meters);
        !m.overtime && c.countdown <= 0. && m.remaining.min(deadline) > 12. && finish - c.travel > 8.
    }

    /// Screen the public rail from a terrace when the street squad can
    /// handle the cart. One member per team may reserve a firing position;
    /// healers with an active support order still take that order first.
    fn escort_vantage(&self, z: &Enemy, observed: Option<Vec3>) -> Option<Vec3> {
        let w = Priorities::team(&z.kind);
        if self.world.walkable.is_empty()
            || z.d.range < 15.
            || role_front(&z.kind)
            || melee(&z.kind).is_some()
            || w.cover + w.defend < w.push + w.flank + 10 && !role_support(&z.kind)
            || z.hp < z.hp_max * 0.46
            || z.evading(self.time)
            || z.stuck_time > 0.75
            || observed.is_some_and(|p| z.pos.distance(p) < 5.)
        {
            return None;
        }
        let mates = if z.ally { &self.allies } else { &self.enemies };
        if mates.iter().any(|a| {
            a.id != z.id && a.valid() && matches!(a.tactic, Tactic::Capture | Tactic::Defend)
                && a.plan.is_some_and(|p| p.y > 1.)
        }) {
            return None;
        }
        let c = &self.mission.cart;
        let reach = if matches!(z.kind.as_str(), "hortela" | "medico" | "apicultor") {
            // Supporting bodies around the cart needs room for the patient
            // to move as well as the nominal reach of the beam.
            15.
        } else {
            z.d.range - 1.
        };
        let max_travel = (reach + 1.).clamp(15., 27.);
        let samples = [(-4., 2.), (0., 5.), (5., 3.), (10., 2.), (16., 1.)]
            .map(|(ahead, weight)| (c.at(c.travel + ahead), weight));
        let lane = |p: Vec3, target: Vec3| {
            let aim = target + Vec3::Y * 1.25;
            dist(p, target) <= reach && self.team_lane_clear(z, p, aim)
        };
        let score = |p: Vec3| {
            if !self
                .world
                .can_stand_height(p, z.d.radius + 0.05, z.d.height)
                || self.hazard_at(p, z.d.radius, z.ally)
            {
                return None;
            }
            let mut value = 0.;
            // When the cart is stalled, a post that only covers a distant
            // turn would sit idle. Look a little further as it advances.
            let count = if c.moving() { samples.len() } else { 3 };
            for &(target, weight) in &samples[..count] {
                if lane(p, target) {
                    value += weight;
                }
            }
            if observed.is_some_and(|foe| dist(foe, c.pos) < 10. && lane(p, foe)) {
                value += 3.;
            }
            (value > 0.).then_some(value)
        };
        // Keep the exact same goal through the ascent and while it covers
        // the fight. Re-scoring every new sighting can otherwise strand the
        // bot at the foot of the stairs. No route search is performed here.
        if matches!(z.tactic, Tactic::Capture | Tactic::Defend) {
            if let Some(p) = z.plan.filter(|&p| {
                p.y > 1. && dist(z.pos, p) <= max_travel + 4.
                    && self.world.walkable.iter().any(|&i| {
                        self.world.obstacles.get(i).is_some_and(|o| {
                            o.firing_platform() && o.h == p.y && overlaps_horizontal(o, p, 0.)
                        })
                    })
                    && score(p).is_some()
            }) {
                return Some(p);
            }
        }
        let mut best = None;
        for &i in &self.world.walkable {
            let Some(o) = self.world.obstacles.get(i) else { continue };
            if !o.firing_platform() {
                continue;
            }
            let center = Vec3::new(o.x, o.h, o.z);
            if dist(center, z.pos) > max_travel || dist(center, c.pos) > reach + 8. {
                continue;
            }
            // Check both shoulders of the parapet as well. A tall pier
            // or a low angle down to the cart can block the central shot.
            let inset = (o.w.min(o.d) * 0.5 - z.d.radius - 0.1).clamp(0., 1.5);
            let offset = flat(samples[2].0 - center).normalize_or_zero() * inset;
            let sideways = Vec3::new(offset.z, 0., -offset.x);
            for p in [center, center + offset, center + sideways, center - sideways] {
                if let Some(value) = score(p) {
                    let value = value - dist(p, z.pos) * 0.15;
                    if value > 0. && best.is_none_or(|(old, _)| value > old) {
                        best = Some((value, p));
                    }
                }
            }
        }
        best.map(|(_, p)| p)
    }

    // Keep health kits reachable from the street without having to step
    // under a moving cart. This only changes the active match's pickups.
    pub(super) fn clear_escort_track(&mut self) {
        for i in 0..self.pickups.len() {
            let origin = self.pickups[i].pos;
            for step in 0..=8 {
                let mut found = None;
                for k in 0..12 {
                    let p = origin + bearing(TAU * k as f32 / 12.) * (step as f32 * 0.65);
                    let bounds = Obstacle {
                        x: p.x,
                        z: p.z,
                        w: 0.78,
                        d: 0.78,
                        h: 1.,
                        base: 0.,
                        shape: 0,
                    };
                    if self
                        .mission
                        .cart
                        .clear_of_route(&bounds, ROUTE_CLEARANCE, false)
                        && self.world.can_stand_height(p, 0.64, 1.95)
                        && self
                            .pickups
                            .iter()
                            .enumerate()
                            .all(|(j, other)| i == j || dist(p, other.pos) > 2.5)
                    {
                        found = Some(p);
                        break;
                    }
                }
                if let Some(p) = found {
                    self.pickups[i].pos = p;
                    break;
                }
            }
        }
    }

    /// A wounded second guard should not wait in a marksman's lane
    /// beyond their own reach. Keep sight of the cart and remember the
    /// post briefly when the wall hides the rival.
    fn screened_post(
        &self,
        z: &Enemy,
        post: Vec3,
        observed: Option<Vec3>,
        fits: impl Fn(Vec3) -> bool,
    ) -> Option<Vec3> {
        if z.hp >= z.hp_max * 0.52 || dist(z.pos, post) >= 4. || z.pos.y >= 0.4 {
            return None;
        }
        let foe = observed.or_else(|| {
            z.awareness
                .processed_sighting(self.time)
                .filter(|(_, at)| self.time - at < 2.4)
                .map(|(p, _)| p)
        })?;
        let exposed = |p| {
            visible_segment(
                &self.world.obstacles,
                p + Vec3::Y * z.d.height * 0.65,
                foe + Vec3::Y * 1.25,
                0.015,
            )
        };
        if dist(z.pos, foe) <= z.d.range + 0.6 || !exposed(post) {
            return None;
        }
        let safer = |p: Vec3| {
            dist(p, post) < 4.
                && !exposed(p)
                && fits(p)
                && self.world.walk_segment(z.pos, p, z.d.radius, z.d.height)
        };
        if let Some(p) = z.plan.filter(|&p| z.tactic == Tactic::Defend && safer(p)) {
            return Some(p);
        }
        observed?;
        [1.85, 3.25].into_iter().find_map(|r| {
            (0..12)
                .map(|i| post + bearing(i as f32 * TAU / 12.) * r)
                .filter(|&p| safer(p))
                .min_by(|&a, &b| dist(z.pos, a).total_cmp(&dist(z.pos, b)))
        })
    }

    pub(crate) fn cart_occupied(&self, ally: bool, except: Option<u64>) -> bool {
        let squad = if ally { &self.allies } else { &self.enemies };
        ally && self.player_at_cart()
            || squad
                .iter()
                .any(|a| Some(a.id) != except && self.contesting_cart(a))
    }
    pub(crate) fn last_escort(&self, z: &Enemy) -> bool {
        self.contesting_cart(z) && !self.cart_occupied(z.ally, Some(z.id))
    }

    pub(crate) fn escort_assignment(
        &self,
        z: &Enemy,
        tactic: Tactic,
        goal: Option<Vec3>,
        observed: Option<Vec3>,
        low: bool,
    ) -> Option<(Tactic, Vec3)> {
        if tactic.can_escort() {
            return self.escort_order(z, observed);
        }
        // Ordinary cover can break an otherwise uncontested delivery. Keep
        // the last guard inside while another fighter is still on the way.
        if tactic != Tactic::Cover
            || low
            || z.evading(self.time)
            || self.hazard_at(z.pos, z.d.radius, z.ally)
            || !self.abandons_objective(z, goal)
        {
            return None;
        }
        self.escort_order(z, observed)
            .filter(|&(_, p)| self.at_cart(p, z.d.height))
    }

    /// A downed escort or an injured frontliner leaves the next healthy
    /// character in charge. Others screen the advance or hold a firing lane.
    pub(crate) fn escort_order(&self, z: &Enemy, observed: Option<Vec3>) -> Option<(Tactic, Vec3)> {
        let c = &self.mission.cart;
        let attack = c.attacking == z.ally;
        let mates = if z.ally { &self.allies } else { &self.enemies };
        let contact = melee(&z.kind).is_some();
        let priority = |a: &Enemy| {
            let w = Priorities::team(&a.kind);
            let distance = dist(a.pos, c.pos);
            let fit = if attack { w.push } else { w.defend };
            // A healthy fighter already at the cart stays on it. A distant
            // tank returning from spawn cannot call a nearby escort away.
            let service = if a.capture
                && self.contesting_cart(a)
                && a.watch.is_none_or(|w| !w.active(self.time))
            {
                36
            } else {
                0
            };
            let front = if role_front(&a.kind) || melee(&a.kind).is_some() {
                21
            } else {
                0
            };
            let urgency = if self.mission.remaining < 12. { 6. } else { 3. };
            let score = fit as i32 + front + service + if self.paired_lead(a) { 32 } else { 0 }
                - (distance * urgency).round() as i32
                - i32::from(a.hp < a.hp_max * 0.32) * 55
                - i32::from(a.evading(self.time)) * 43;
            (-score, a.squad)
        };
        // The caller has checked this actor's new tactic. Teammates
        // keep their last order until their own next decision. Someone
        // healing or seeking cover cannot reserve the cart in the meantime.
        let eligible = |a: &&Enemy| {
            a.valid()
                && !a.hidden()
                && a.spawn_protection <= 0.
                && (self.contesting_cart(a)
                    || !self.is_human_id(a.id) && a.frozen <= 0. && a.stuck_time < 0.6)
                && (a.id == z.id || a.tactic.can_escort())
        };
        let leading = mates
            .iter()
            .filter(eligible)
            .min_by_key(|a| priority(a))
            .unwrap_or(z);
        let rank = mates
            .iter()
            .filter(eligible)
            .filter(|a| priority(a) < priority(z))
            .count();
        let player_present = z.ally && self.player_at_cart();
        let urgent = self.mission.remaining < 12.
            || c.total - c.travel < 5.
            || c.countdown <= 0. && !self.cart_allows_regroup();
        let backup = self.rival_level(z.ally) == 2
            && !attack
            && c.attackers > 0
            && (c.attackers > 1 || leading.hp < leading.hp_max * 0.72);
        // A runner already on the approach can beat both designated
        // guards to an empty ring. Give just one teammate the second slot.
        let vacant = (attack || c.attackers > 0 || urgent) && !self.cart_occupied(z.ally, None);
        let closer = if vacant && rank > 0 {
            mates
                .iter()
                .filter(eligible)
                .filter(|a| a.pos.y < 2.4 && !a.evading(self.time))
                .filter(|a| {
                    leading.pos.y >= 2.4 || dist(leading.pos, c.pos) > dist(a.pos, c.pos) + 2.
                })
                .min_by_key(|a| ((dist(a.pos, c.pos) * 10.).round() as i32, a.squad))
        } else {
            None
        };
        // Bring a second zombie into the ring before a lone pusher falls
        // or gets tied up in a duel. Leave the other firing lanes staffed.
        let relief = attack
            && !z.bot_plant
            && c.attackers == 1
            && (c.defenders > 0 || leading.hp < leading.hp_max * 0.72);
        let need_help = leading.hp < leading.hp_max * 0.46
            || (attack && c.defenders > 1)
            || backup
            || relief;
        let reserve = closer.map_or(rank == 1 && !player_present && (need_help || urgent), |a| {
            a.id == z.id
        });
        // A replacement can win the next assignment before arriving.
        // Keep the last occupant on the cart until the handoff is real.
        let escort = rank == 0 && (!player_present || attack || urgent)
            || reserve
            || self.last_on_objective(z);
        if rank > 0 && !escort && !urgent && dist(leading.pos, c.pos) <= 18. {
            if let Some(p) = self.escort_vantage(z, observed) {
                return Some((if attack { Tactic::Capture } else { Tactic::Defend }, p));
            }
        }
        // A melee fighter can step off to land its swing. The back line
        // keeps shooting whenever it already covers the current fight.
        if let Some(foe) = observed {
            let gap = dist(z.pos, foe);
            let within_reach = gap <= z.d.range + 0.8;
            let covered = if attack {
                c.attackers > 1
            } else {
                c.defenders > 1
            };
            // A swing still works under a cart order. Leave the formation
            // to chase only if that won't surrender the last occupied spot.
            if contact
                && (within_reach
                    || !escort && dist(foe, c.pos) < 9.
                    || (covered || !urgent)
                        && gap <= 6.8
                        && dist(foe, c.pos) < 6.3
                        && z.hp > z.hp_max * 0.42)
                && !(escort
                    && vacant
                    && (urgent || dist(z.pos, c.pos) < 7.)
                    && !self.at_cart(foe, z.d.height))
                && !self.abandons_objective(z, Some(foe))
                || !escort
                    && !contact
                    && gap < z.d.range
                    && dist(z.pos, c.pos) < (z.d.range * 0.68).clamp(6., 15.)
            {
                return None;
            }
        }
        let front = c.axis() * if attack { 1. } else { -1. };
        let across = Vec3::new(front.z, 0., -front.x);
        let side = if z.squad % 2 == 0 { 1. } else { -1. };
        let mut wish = if escort {
            if reserve {
                let opposite = if leading.squad % 2 == 0 { -1. } else { 1. };
                front * 0.52 + across * opposite * 2.32
            } else {
                -front * 1.75 + across * side * 1.30
            }
        } else if z.focus == Focus::Flank
            || Priorities::team(&z.kind).flank >= 35 && observed.is_none()
        {
            front * 4.85 + across * side * 6.3
        } else if contact || role_front(&z.kind) {
            front * 4.25 + across * side * 2.7
        } else if role_support(&z.kind) {
            -front * 5.75 + across * side * 3.65
        } else {
            -front * (z.d.range * 0.38).clamp(3.5, 9.) + across * side * 4.2
        };
        let level = self.rival_level(z.ally);
        // Only free gunners shift into a firing lane. Retain their side
        // through brief occlusion and small changes in the leader's heading.
        if level > 0
            && self.cart_allows_regroup()
            && !escort
            && (!contact || level == 2 && rank == 2)
            && z.hp > z.hp_max * 0.52
            && dist(leading.pos, c.pos) < 11.
        {
            let seen = observed.or_else(|| {
                z.awareness
                    .processed_sighting(self.time)
                    .filter(|(_, at)| self.time - at <= 0.65)
                    .map(|(p, _)| p)
            });
            if let Some(foe) =
                seen.filter(|&p| !contact && dist(p, z.pos) > z.d.range && dist(p, c.pos) < z.d.range + 11.)
            {
                let toward = flat(foe - c.pos).normalize_or_zero();
                let cross = Vec3::new(toward.z, 0., -toward.x);
                let step = (dist(foe, c.pos) - z.d.range * 0.76)
                    .clamp(2.5, if level == 2 { 9. } else { 6.5 });
                wish = toward * step + cross * side * 4.3;
            } else if seen.is_none() && level == 2 && rank == 2 && !role_support(&z.kind) {
                // Use a learned route to cover a second angle. The report
                // has no actor ID and is never used as a firing solution.
                if let Some(watch) = self
                    .known_route(z, c.pos, 17.)
                    .filter(|&p| dist(p, c.pos) > 4.)
                {
                    let toward = flat(watch - c.pos).normalize_or_zero();
                    wish = toward * (if contact { 6. } else { 2.8 }) + Vec3::new(-toward.z, 0., toward.x) * side * 6.8;
                }
            }
        }
        let pos = c.pos + wish;
        let desired = if attack || escort {
            Tactic::Capture
        } else {
            Tactic::Defend
        };
        let open = |p: Vec3| {
            self.world
                .can_stand_height(p, z.d.radius + 0.05, z.d.height)
                && self
                    .world
                    .bases
                    .as_ref()
                    .is_none_or(|rooms| rooms.iter().all(|r| !r.inside(p)))
                && !self.hazard_at(p, z.d.radius, z.ally)
        };
        if !attack
            && self.cart_allows_regroup()
            && observed.is_none_or(|p| dist(z.pos, p) > z.d.range)
        {
            let screen = !escort && !contact && level > 0;
            if let Some((at, normal)) = c.interception(z, screen) {
                // Leave one shoulder free for the other guard. Once the cart
                // stops or comes close, resume the normal contest formation.
                let offset = wish.dot(across).signum() * if escort { 1.55 } else { 4.2 };
                let usable = |p: &Vec3| {
                    open(*p)
                        && visible_segment(
                            &self.world.obstacles,
                            *p + Vec3::Y * 1.3,
                            at + Vec3::Y * 1.28,
                            0.01,
                        )
                };
                // The lower squad slot keeps its lane, so both gunners
                // don't swap sides on the same decision. In a narrow cut
                // an occupied post is still better than abandoning the rail.
                let reserved = |p: Vec3| {
                    screen
                        && mates.iter().filter(eligible).any(|a| {
                            a.squad < z.squad
                                && a.tactic == Tactic::Defend
                                && a.plan.is_some_and(|post| dist(p, post) < 2.5)
                        })
                };
                let mut spots = [offset, -offset, 0., offset * 0.65, -offset * 0.65]
                    .into_iter()
                    .take(if screen { 5 } else { 3 })
                    .map(|d| at + normal * d)
                    .filter(usable);
                if let Some(first) = spots.next() {
                    let chosen = if reserved(first) {
                        spots.find(|&p| !reserved(p)).unwrap_or(first)
                    } else {
                        first
                    };
                    // Track smooth motion along the rail. When a corner
                    // would flip the gunner to a new lane, keep a safe
                    // post that still covers this section of the track.
                    if screen && z.tactic == Tactic::Defend && z.stuck_time < 0.6 {
                        if let Some(p) = z.plan.filter(|&p| {
                            p.y == 0.
                                && (p - chosen).dot(normal).abs() >= 2.5
                                && dist(p, at) < 5.
                                && (p - at).cross(normal).y.abs() < 1.6
                                && !reserved(p)
                                && usable(&p)
                        }) {
                            return Some((desired, p));
                        }
                    }
                    return Some((desired, chosen));
                }
            }
        }
        let fits = |p: Vec3| {
            open(p)
                && if escort {
                    self.at_cart(p, z.d.height)
                } else {
                    visible_segment(
                        &self.world.obstacles,
                        p + Vec3::Y * 1.3,
                        c.pos + Vec3::Y * 1.28,
                        0.01,
                    )
                }
        };
        // Step into reach from inside the ring. Keep the direct approach
        // on our side of the chassis, never path around it to chase bait.
        if let Some(foe) = observed.filter(|_| contact && self.last_escort(z)) {
            let gap = dist(z.pos, foe);
            let reach = z.d.range;
            if gap <= reach + 2. * ESCORT_RADIUS {
                let toward = flat(foe - z.pos).normalize_or_zero();
                let mut p = flat(z.pos) + toward * (gap - reach + 0.25).max(0.);
                // The preferred follow-through can cross the boundary even
                // when a short step is enough to land the swing from inside.
                if dist(p, c.pos) > ESCORT_RADIUS {
                    p = flat(z.pos) + toward * (gap - reach + 0.05).max(0.);
                }
                if self.at_cart(p, z.d.height)
                    && open(p)
                    && self.world.walk_segment(z.pos, p, z.d.radius, z.d.height)
                    && visible_segment(
                        &self.world.obstacles,
                        p + Vec3::Y * z.d.height * 0.7,
                        foe + Vec3::Y,
                        0.03,
                    )
                {
                    return Some((desired, p));
                }
            }
        }
        // The last guard can change shoulders on the cart without leaving
        // its capture radius or running directly into a distant gun.
        if let Some(source) = z.awareness.incoming(self.time).filter(|_| {
            self.last_escort(z) && observed.is_none_or(|foe| dist(foe, z.pos) > z.d.range)
        }) {
            let away = flat(c.pos - source).normalize_or_zero();
            let across = Vec3::new(-away.z, 0., away.x);
            for s in [side, -side] {
                let p = c.pos + away * 1.65 + across * s * 1.85;
                if fits(p) && self.world.walk_segment(z.pos, p, z.d.radius, z.d.height) {
                    return Some((desired, p));
                }
            }
        }
        if desired == Tactic::Defend && !urgent && !contact {
            if let Some(spot) = self.screened_post(z, pos, observed, fits) {
                return Some((desired, spot));
            }
        }
        if fits(pos) {
            return Some((desired, pos));
        }
        let mut best = None;
        for r in if escort {
            [2.1, 2.85]
        } else {
            [wish.length(), 3.7]
        } {
            for k in 0..12 {
                let p = c.pos + bearing(TAU * k as f32 / 12.) * r;
                let cost = dist(p, pos) + dist(p, z.pos) * 0.32;
                if best.is_none_or(|(n, _)| cost < n) && fits(p) {
                    best = Some((cost, p));
                }
            }
        }
        best.map(|(_, p)| (desired, p))
    }

    pub(crate) fn move_cart_cover(&mut self, previous: Vec3) {
        // The cart is the first dynamic box, before any deployables.
        let o = self.mission.cart.body();
        let i = self.world.obstacles.len() - self.defenses.len() - 1;
        let old = self.world.obstacles[i];
        self.world.obstacles[i] = o;
        let carry = |point: &mut Vec3, r: f32, height: f32| {
            let delta = self.mission.cart.pos - previous;
            if (point.y - old.h).abs() < 0.002 && overlaps_horizontal(&old, *point, r) {
                self.world
                    .move_body_height(point, delta, r, point.y, height);
                return;
            }
            if !body_overlaps(&o, *point, r, height) {
                return;
            }
            // Only the near edge is moving into the actor. Slide along it
            // rather than snapping across the chassis or through a wall.
            let mut options = [*point; 4];
            options[0].x = o.x + r + o.w * 0.5;
            options[1].x = o.x - r - o.w * 0.5;
            options[2].z = o.z + r + o.d * 0.5;
            options[3].z = o.z - r - o.d * 0.5;
            let best = options
                .into_iter()
                .filter(|&p| {
                    self.world.can_stand_height(p, r, height)
                        && clear_path_body(
                            &self.world.obstacles[..i],
                            *point,
                            p,
                            r - 0.003,
                            point.y,
                            height,
                        )
                })
                .min_by(|&a, &b| dist(a, *point).total_cmp(&dist(b, *point)));
            if let Some(p) = best {
                *point = p;
            }
        };
        if self.player.hp > 0. {
            carry(&mut self.player.pos, PLAYER_RADIUS, 1.8);
        }
        for z in self.enemies.iter_mut().chain(&mut self.allies) {
            if z.hp > 0. {
                carry(&mut z.pos, z.d.radius, z.d.height);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn farol_terrace() -> Game {
        let mut g = Game::new(Config {
            mode: "escolta".into(),
            map: "farol".into(),
            ..Default::default()
        }, 19);
        g.player.hp = 0.;
        g.player.down = f32::INFINITY;
        g.allies.clear();
        g.enemies.clear();
        g.mission.cart.attacking = true;
        g.mission.remaining = 60.;
        g.mission.cart.travel = 24.;
        g.mission.cart.pos = g.mission.cart.at(24.);
        *g.world.obstacles.last_mut().unwrap() = g.mission.cart.body();
        let cart = g.mission.cart.pos;
        for (i, kind) in ["cacau", "bambu", "hortela"].into_iter().enumerate() {
            let hero = data().plants.iter().find(|h| h.id == kind).unwrap();
            let mut z = g.squad_member(hero, true, i);
            z.hp = z.hp_max;
            z.pos = if i == 0 {
                z.capture = true;
                z.tactic = Tactic::Capture;
                cart + Vec3::Y * 1.06
            } else {
                // Foot of the real western stair on the Mirante da Enseada.
                g.world.ground_position(Vec3::new(-32., 0., -29.4), z.d.radius)
            };
            g.allies.push(z);
        }
        g
    }

    #[test]
    fn last_gunner_uses_cart_cover_until_relieved_but_can_still_escape() {
        let mut g = farol_terrace();
        g.mission.cart.countdown = 0.;
        let cart = g.mission.cart.pos;
        let guard = &mut g.allies[1];
        guard.pos = cart + Vec3::Z * 2.5;
        guard.spawn_protection = 0.;
        guard.hp = guard.hp_max * 0.65;
        let outside = cart + Vec3::Z * 7.;
        let assign = |g: &Game, tactic, goal, low| {
            g.escort_assignment(&g.allies[1], tactic, Some(goal), Some(outside), low)
        };
        g.allies[0].spawn_protection = 0.;
        assert!(assign(&g, Tactic::Cover, outside, false).is_none());
        g.allies[0].hp = 0.;
        let (order, post) = assign(&g, Tactic::Cover, outside, false).unwrap();
        assert_eq!(order, Tactic::Capture);
        assert!(g.at_cart(post, g.allies[1].d.height));
        assert!(assign(&g, Tactic::Cover, post, false).is_none());
        assert!(assign(&g, Tactic::Cover, outside, true).is_none());
        assert!(assign(&g, Tactic::Retreat, outside, false).is_none());
        assert!(assign(&g, Tactic::Support, outside, false).is_none());
        g.field("danger", g.allies[1].pos, 1., 2., "#abc", 5., 0);
        assert!(assign(&g, Tactic::Cover, outside, false).is_none());
    }

    #[test]
    fn lone_zombie_gets_relief_when_contested_or_wounded() {
        let mut g = farol_terrace();
        let cart = g.mission.cart.pos;
        g.mission.cart.attacking = false;
        g.mission.cart.countdown = 0.;
        g.mission.cart.attackers = 1;
        g.enemies.clear();
        for (i, id) in ["marujo", "arqueiro"].into_iter().enumerate() {
            let hero = data().fighters.iter().find(|h| h.id == id).unwrap();
            let mut z = g.squad_member(hero, false, i);
            z.pos = cart + Vec3::Z * (2. + 6. * i as f32);
            z.hp = z.hp_max;
            z.spawn_protection = 0.;
            z.tactic = Tactic::Capture;
            g.enemies.push(z);
        }
        let assists = |g: &Game| {
            let runner = &g.enemies[1];
            let (_, post) = g.escort_order(runner, None).unwrap();
            g.at_cart(post, runner.d.height)
        };
        assert!(!assists(&g));
        g.mission.cart.defenders = 1;
        assert!(assists(&g));
        g.mission.cart.defenders = 0;
        g.enemies[0].hp *= 0.6;
        assert!(assists(&g));
    }

    #[test]
    fn nearest_runner_can_fill_an_empty_cart_ahead_of_two_frontliners() {
        let mut g = farol_terrace();
        let cart = g.mission.cart.pos;
        g.mission.cart.countdown = 0.;
        let front = data().plants.iter().find(|h| h.id == "cacau").unwrap();
        g.allies[1] = g.squad_member(front, true, 1);
        for (z, gap) in g.allies.iter_mut().zip([9., 10., 4.]) {
            z.pos = cart + Vec3::Z * gap;
            z.hp = z.hp_max;
            z.spawn_protection = 0.;
            z.tactic = Tactic::Capture;
        }
        let runner = &g.allies[2];
        let (_, post) = g.escort_order(runner, None).unwrap();
        assert!(g.at_cart(post, runner.d.height));
        g.allies[2].tactic = Tactic::Retreat;
        let (_, post) = g.escort_order(&g.allies[1], None).unwrap();
        assert!(!g.at_cart(post, g.allies[1].d.height));
    }

    #[test]
    fn runner_enters_the_empty_ring_before_chasing_bait() {
        let mut g = farol_terrace();
        g.mission.cart.countdown = 0.;
        let cart = g.mission.cart.pos;
        let hero = data().fighters.iter().find(|h| h.id == "marujo").unwrap();
        let mut guard = g.squad_member(hero, true, 0);
        guard.hp = guard.hp_max;
        guard.pos = cart + Vec3::Z * (ESCORT_RADIUS + 0.5);
        guard.spawn_protection = 0.;
        let bait = guard.pos + Vec3::Z * 2.;
        g.allies = vec![guard];
        for overtime in [false, true] {
            g.mission.overtime = overtime;
            let (order, post) = g.escort_order(&g.allies[0], Some(bait)).unwrap();
            assert_eq!(order, Tactic::Capture);
            assert!(g.at_cart(post, g.allies[0].d.height));
        }
    }

    #[test]
    fn last_cart_fighter_keeps_swinging_without_chasing_outside_in_overtime() {
        let mut g = farol_terrace();
        g.mission.overtime = true;
        g.mission.cart.countdown = 0.;
        let cart = g.mission.cart.pos;
        let hero = data().fighters.iter().find(|h| h.id == "marujo").unwrap();
        let mut guard = g.squad_member(hero, true, 0);
        guard.hp = guard.hp_max;
        guard.pos = cart + Vec3::Z * (ESCORT_RADIUS - 0.25);
        guard.spawn_protection = 0.;
        let bait = guard.pos + Vec3::Z * (guard.d.range + 0.35);
        g.allies = vec![guard];
        let guard = &g.allies[0];
        assert!(g.last_escort(guard));
        let (order, pos) = g.escort_order(guard, Some(bait)).expect("hold the cart");
        assert_eq!(order, Tactic::Capture);
        assert!(g.at_cart(pos, guard.d.height));
        // The player steps in before the next HUD count.
        g.player.down = 0.;
        g.player.hp = 100.;
        g.player.spawn_protection = 0.;
        g.player.pos = cart + Vec3::X * 2.;
        assert!(!g.last_escort(guard));
        assert!(g.escort_order(guard, Some(bait)).is_none());
    }

    #[test]
    fn injured_guard_hands_off_only_to_an_actual_occupant() {
        let mut g = farol_terrace();
        let cart = g.mission.cart.pos;
        g.mission.cart.countdown = 0.;
        g.mission.cart.attackers = 1;
        let hero = data().fighters.iter().find(|h| h.id == "marujo").unwrap();
        let mut guard = g.squad_member(hero, true, 0);
        guard.pos = cart + Vec3::Z * 2.6;
        guard.hp = guard.hp_max * 0.3;
        guard.capture = true;
        guard.tactic = Tactic::Capture;
        guard.spawn_protection = 0.;
        let mut partner = guard.clone();
        partner.id = g.id();
        partner.squad = 1;
        partner.pos = cart - Vec3::Z * 5.;
        partner.hp = partner.hp_max;
        g.allies = vec![guard, partner];
        let assignment = |g: &Game| g.escort_order(&g.allies[0], None);
        assert!(g.last_escort(&g.allies[0]));
        let (_, handoff) = assignment(&g).unwrap();
        assert!(
            g.at_cart(handoff, g.allies[0].d.height),
            "partner is still on the way"
        );
        g.allies[1].pos = cart - Vec3::Z * 2.6;
        assert!(!g.last_escort(&g.allies[0]));
        assert!(assignment(&g).is_none_or(|(_, p)| !g.at_cart(p, g.allies[0].d.height)));
    }

    #[test]
    fn guard_closes_the_gap_within_the_cart_radius() {
        let mut g = farol_terrace();
        g.mission.overtime = true;
        g.mission.cart.countdown = 0.;
        let cart = g.mission.cart.pos;
        let hero = data().fighters.iter().find(|h| h.id == "ferreiro").unwrap();
        let mut guard = g.squad_member(hero, true, 0);
        guard.pos = cart + Vec3::Z * 2.2;
        guard.spawn_protection = 0.;
        guard.hp = guard.hp_max;
        g.allies = vec![guard];
        let guard = &g.allies[0];
        let foe = guard.pos + Vec3::Z * (guard.d.range + 0.65);
        assert!(g.last_escort(guard));
        let (_, p) = g.escort_order(guard, Some(foe)).expect("stay on the cart");
        assert!(g.at_cart(p, guard.d.height));
        assert!(dist(p, foe) <= guard.d.range, "move into striking range");
        assert!(g
            .world
            .walk_segment(guard.pos, p, guard.d.radius, guard.d.height));
    }

    #[test]
    fn escort_intercept_keeps_the_two_guards_on_opposite_shoulders() {
        let mut g = farol_terrace();
        g.party_bots = true;
        g.config.difficulty = 2;
        g.allies.remove(1); // both remaining squad indices are even
        let c = &mut g.mission.cart;
        c.attacking = false;
        c.countdown = 0.;
        c.attackers = 2;
        c.travel = 1.;
        c.pos = c.at(c.travel);
        *g.world.obstacles.last_mut().unwrap() = c.body();
        for z in &mut g.allies {
            z.pos = c.at(23.);
            z.spawn_protection = 0.;
            z.tactic = Tactic::Capture;
        }
        // The first stretch runs east. Keep the guard and their backup on
        // separate sides of this straight even as the payload stops.
        let sides = |g: &Game| {
            [0, 1].map(|i| {
                let (order, p) = g.escort_order(&g.allies[i], None).unwrap();
                assert_eq!(order, Tactic::Capture);
                (p.z - g.mission.cart.pos.z).signum()
            })
        };
        let moving = sides(&g);
        assert_ne!(moving[0], moving[1]);
        g.mission.cart.defenders = 1;
        assert_eq!(sides(&g), moving);
    }

    #[test]
    fn escort_intercept_splits_free_gunners_but_releases_a_vacated_post() {
        let mut g = farol_terrace();
        g.party_bots = true;
        g.config.difficulty = 2;
        let c = &mut g.mission.cart;
        c.attacking = false;
        c.countdown = 0.;
        c.attackers = 1;
        c.travel = 1.;
        c.pos = c.at(c.travel);
        *g.world.obstacles.last_mut().unwrap() = c.body();
        for (i, z) in g.allies.iter_mut().enumerate() {
            z.pos = c.at(if i == 0 { 23. } else { 63. });
            z.spawn_protection = 0.;
            z.tactic = if i == 0 {
                Tactic::Capture
            } else {
                Tactic::Defend
            };
        }
        let goal = |g: &Game| {
            let (tactic, p) = g.escort_order(&g.allies[2], None).unwrap();
            assert_eq!(tactic, Tactic::Defend);
            p
        };
        let first = goal(&g);
        g.allies[1].plan = Some(first);
        let other = goal(&g);
        assert!(dist(first, other) >= 2.5, "both gunners chose {first:?}");
        g.allies[1].tactic = Tactic::Retreat;
        assert_eq!(goal(&g), first);
        g.allies[1].tactic = Tactic::Defend;
        g.allies[1].hp = 0.;
        assert_eq!(goal(&g), first);

        // A small shift along an open lane should follow the cart.
        // Keep the post only if picking a new one would switch sides.
        let (_, normal) = g.mission.cart.interception(&g.allies[2], true).unwrap();
        let along = Vec3::new(normal.z, 0., -normal.x);
        g.allies[2].plan = Some(first - along * 0.25);
        assert_eq!(goal(&g), first);

        // Returning to the preferred side every time a reservation lapses
        // makes a gunner zigzag when the predicted spot brushes a corner.
        g.allies[2].plan = Some(other);
        assert_eq!(goal(&g), other);
        g.allies[2].plan = Some(other + Vec3::X * 25.);
        assert_eq!(goal(&g), first);
    }

    #[test]
    fn escort_intercept_limits_the_extra_lead_to_a_gunners_reach_and_delivery() {
        let mut g = farol_terrace();
        let c = &mut g.mission.cart;
        c.attacking = false;
        c.countdown = 0.;
        c.attackers = 2;
        c.travel = 5.;
        c.pos = c.at(c.travel);
        let gunner = &mut g.allies[1];
        gunner.pos = c.at(c.travel + 60.);
        let guard = c.interception(gunner, false).unwrap().0;
        let screen = c.interception(gunner, true).unwrap().0;
        let lead = dist(guard, screen);
        assert!(lead > 1. && lead <= (gunner.d.range * 0.5).min(10.) + 0.01);

        c.first = Some(Delivery {
            meters: c.travel + 9.,
            ..Default::default()
        });
        assert!(dist(c.interception(gunner, true).unwrap().0, c.at(c.travel + 7.)) < 0.01);
    }

    #[test]
    fn escort_intercept_aims_along_the_rail_only_while_returning_to_a_moving_cart() {
        let mut g = farol_terrace();
        g.allies.truncate(1);
        let c = &mut g.mission.cart;
        c.attacking = false;
        c.countdown = 0.;
        c.attackers = 2;
        c.travel = 5.;
        c.pos = c.at(c.travel);
        let cart = c.pos;
        let approach = c.at(c.travel + 60.);
        *g.world.obstacles.last_mut().unwrap() = c.body();
        g.allies[0].pos = approach;
        let goal = |g: &Game| {
            let (order, p) = g.escort_order(&g.allies[0], None).unwrap();
            assert_eq!(order, Tactic::Capture);
            p
        };
        let p = goal(&g);
        assert!(dist(p, cart) > ESCORT_RADIUS, "still chasing {p:?}");
        assert!((5..=24).any(|m| dist(p, g.mission.cart.at(m as f32)) < ESCORT_RADIUS));
        assert!(g
            .world
            .can_stand_height(p, g.allies[0].d.radius, g.allies[0].d.height));

        g.mission.cart.defenders = 1;
        assert!(dist(goal(&g), cart) < ESCORT_RADIUS);
        g.mission.cart.defenders = 0;
        g.mission.overtime = true;
        assert!(dist(goal(&g), cart) < ESCORT_RADIUS);
        g.mission.overtime = false;
        g.mission.cart.first = Some(Delivery {
            meters: 11.,
            ..Default::default()
        });
        assert!(dist(goal(&g), cart) < ESCORT_RADIUS);
        g.mission.cart.first = None;
        g.allies[0].pos = cart + Vec3::X * 7.;
        assert!(dist(goal(&g), cart) < ESCORT_RADIUS);
        g.allies[0].pos = approach;
        g.mission.cart.attacking = true;
        assert!(dist(goal(&g), cart) < ESCORT_RADIUS);
    }

    #[test]
    fn escort_terrace_uses_a_lower_ridge_that_covers_the_active_track() {
        let mut g = farol_terrace();
        g.mission.cart.travel = 1.;
        g.mission.cart.pos = g.mission.cart.at(1.);
        *g.world.obstacles.last_mut().unwrap() = g.mission.cart.body();
        g.allies[0].pos = g.mission.cart.pos + Vec3::Y * 1.06;
        g.allies[1].pos = Vec3::new(-54., 0., -8.);
        let (order, p) = g.escort_order(&g.allies[1], None).unwrap();
        assert_eq!(order, Tactic::Capture);
        assert!(p.y > 1. && p.y < 2., "{p:?}");
        let z = &g.allies[1];
        assert!(g.world.walk_segment(z.pos, p, z.d.radius, z.d.height));
        g.allies[1].plan = Some(p);
        g.allies[1].tactic = order;
        assert_eq!(g.escort_vantage(&g.allies[2], None), None);
        assert_eq!(g.escort_order(&g.allies[1], None), Some((order, p)));
        g.mission.remaining = 5.;
        assert!(g
            .escort_order(&g.allies[1], None)
            .is_none_or(|(_, q)| q.y <= 1.));
    }

    #[test]
    fn escort_terrace_keeps_the_ascent_and_one_gunner_per_team() {
        let mut g = farol_terrace();
        let (order, p) = g.escort_order(&g.allies[1], None).unwrap();
        assert_eq!(order, Tactic::Capture);
        assert!(p.y > 2. && g.world.terrain_height(p, g.allies[1].d.radius) == p.y);
        // There is a traversable staircase from the starting street.
        let center = Vec3::new(-18.1, 3.25, -29.4);
        let z = &g.allies[1];
        assert!(g.world.walk_segment(z.pos, center, z.d.radius, z.d.height));
        assert!(g.world.walk_segment(center, p, z.d.radius, z.d.height));
        g.allies[1].plan = Some(p);
        g.allies[1].tactic = order;
        // A sighting around the public objective should not cancel the climb.
        assert_eq!(
            g.escort_order(&g.allies[1], Some(g.mission.cart.pos)),
            Some((order, p))
        );
        assert!(g
            .escort_order(&g.allies[0], None)
            .is_some_and(|(_, q)| q.y < 2.));
        assert!(g
            .escort_order(&g.allies[2], None)
            .is_none_or(|(_, q)| q.y < 2.));

        // The support member can cover the same route with its own shorter
        // weapon whenever the first gunner is unavailable.
        g.allies[1].hp = 0.;
        assert!(g
            .escort_order(&g.allies[2], None)
            .is_some_and(|(_, q)| q.y > 2.));
    }

    #[test]
    fn escort_terrace_yields_to_a_partial_delivery_or_a_faster_return() {
        let mut g = farol_terrace();
        g.party_bots = false;
        assert_eq!(g.rival_level(true), 0);
        g.mission.cart.attacking = false;
        g.mission.cart.countdown = 0.;
        let high = |g: &Game| {
            g.escort_order(&g.allies[1], None)
                .is_some_and(|(_, p)| p.y > 1.)
        };
        assert!(high(&g));
        g.mission.cart.first = Some(Delivery {
            meters: g.mission.cart.travel + 6.,
            ..Default::default()
        });
        assert!(!high(&g), "six metres to beat the first delivery");
        g.mission.cart.first = Some(Delivery {
            complete: true,
            seconds: g.mission.cart.elapsed + 7.,
            ..Default::default()
        });
        assert!(!high(&g), "seven seconds to beat the first delivery");
    }

    #[test]
    fn escort_terrace_yields_to_the_cart_and_danger() {
        let mut g = farol_terrace();
        let (order, p) = g.escort_order(&g.allies[1], None).unwrap();
        g.allies[1].plan = Some(p);
        g.allies[1].tactic = order;
        g.fields.push(Field {
            pos: p,
            r: 3.,
            life: 2.,
            bot_side: Some(false),
            ..Default::default()
        });
        assert!(g.escort_order(&g.allies[1], None).is_none_or(|(_, q)| q.y < 2.));
        g.fields.clear();
        g.mission.remaining = 10.;
        assert!(g.escort_order(&g.allies[1], None).is_none_or(|(_, q)| q.y < 2.));
        g.mission.remaining = 60.;
        g.allies[0].hp = 0.;
        g.allies[2].hp = 0.;
        assert!(g.escort_order(&g.allies[1], None).is_some_and(|(_, q)| q.y < 2.));
    }
}
