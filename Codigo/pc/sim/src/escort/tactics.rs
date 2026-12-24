use super::*;
use crate::tactics::{role_front, role_support};
use std::f32::consts::TAU;

fn bearing(angle: f32) -> Vec3 {
    Vec3::new(angle.sin(), 0., angle.cos())
}

impl Cart {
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
                && a.plan.is_some_and(|p| p.y > 2.)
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
            dist(p, target) <= reach
                && visible_segment(
                    &self.world.obstacles,
                    p + Vec3::Y * (z.d.height * 0.65 + 0.12),
                    target + Vec3::Y * 1.25,
                    0.015,
                )
        };
        let score = |p: Vec3| {
            if !self.world.can_stand_height(p, z.d.radius + 0.05, z.d.height)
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
                p.y > 2. && dist(z.pos, p) <= max_travel + 4.
                    && self.world.walkable.iter().any(|&i| {
                        self.world.obstacles.get(i).is_some_and(|o| {
                            o.w.min(o.d) >= 4. && o.h == p.y && overlaps_horizontal(o, p, 0.)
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
            if o.h < 2.5 || o.w.min(o.d) < 4. {
                continue;
            }
            let center = Vec3::new(o.x, o.h, o.z);
            if dist(center, z.pos) > max_travel || dist(center, c.pos) > reach + 8. {
                continue;
            }
            // Try the landing centre first and then a point toward the
            // approaching rail, clear of the edge and its breastworks.
            let offset = flat(samples[2].0 - center).normalize_or_zero() * 1.5;
            for p in [center, center + offset] {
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
                    || Some(a.id) != self.partner_id && a.frozen <= 0. && a.stuck_time < 0.6)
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
            || self.rival_level(z.ally) > 0 && c.countdown <= 0. && !self.cart_allows_regroup();
        let backup = self.rival_level(z.ally) == 2
            && !attack
            && c.attackers > 0
            && (c.attackers > 1 || leading.hp < leading.hp_max * 0.72);
        // If the designated escort is still off the cart, let a closer
        // teammate step in instead of waiting for the tank to get back.
        let uncovered = attack
            && c.attackers == 0
            && !self.contesting_cart(leading)
            && (leading.pos.y >= 2.4 || dist(leading.pos, c.pos) > dist(z.pos, c.pos) + 2.);
        let need_help = uncovered
            || leading.hp < leading.hp_max * 0.46
            || (attack && c.defenders > 1)
            || backup;
        let reserve = rank == 1 && !player_present && (need_help || urgent);
        let escort = rank == 0 && (!player_present || attack || urgent) || reserve;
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
            // Let a brawler close a short gap to an exposed foe. If it is
            // the last body in overtime it must still defend the cart.
            if contact
                && (within_reach
                    || !escort && dist(foe, c.pos) < 9.
                    || (covered || !urgent)
                        && gap <= 6.8
                        && dist(foe, c.pos) < 6.3
                        && z.hp > z.hp_max * 0.42)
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
        let fits = |p: Vec3| {
            self.world
                .can_stand_height(p, z.d.radius + 0.05, z.d.height)
                && self
                    .world
                    .bases
                    .as_ref()
                    .is_none_or(|rooms| rooms.iter().all(|r| !r.inside(p)))
                && !self.hazard_at(p, z.d.radius, z.ally)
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
        assert_eq!(g.escort_order(&g.allies[1], Some(g.mission.cart.pos)), Some((order, p)));
        assert!(g.escort_order(&g.allies[0], None).is_some_and(|(_, q)| q.y < 2.));
        assert!(g.escort_order(&g.allies[2], None).is_none_or(|(_, q)| q.y < 2.));

        // The support member can cover the same route with its own shorter
        // weapon whenever the first gunner is unavailable.
        g.allies[1].hp = 0.;
        assert!(g.escort_order(&g.allies[2], None).is_some_and(|(_, q)| q.y > 2.));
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
