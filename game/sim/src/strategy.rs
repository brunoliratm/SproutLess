//! Routes are public map knowledge. Habits come only from processed
//! observations. Neither a post nor a memory entry contains an aim target.
use crate::{space::*, *};

#[cfg(test)]
mod adaptation;
mod pace;
mod retake;

const REPORT_PERIOD: f32 = 1.65;
const HISTORY: f32 = 22.;
const SOUND: f32 = 0.46;
const MAX_SECTORS: usize = 20;
const CONFIDENT: f32 = 1.46;

#[derive(Debug, Clone, Copy)]
struct Sector {
    center: Vec3,
    at: f32,
    strength: f32,
    by_sound: bool,
    // Usual engagement distance in this sector, independent of which
    // side moved. Only confirmed movement contributes to personal pace.
    pressure: f32,
}

impl Sector {
    fn weight(&self, now: f32) -> f32 {
        let age = now - self.at;
        if !(0.0..HISTORY).contains(&age) {
            return 0.;
        }
        self.strength * (1. - age / HISTORY)
    }

    fn near(&self, p: Vec3) -> bool {
        (self.center.y - p.y).abs() < 1.8 && dist(self.center, p) < 5.2
    }
}

#[derive(Debug, Default)]
struct Reports(Vec<Sector>);

impl Reports {
    fn record(&mut self, p: Vec3, now: f32, seen_from: Option<Vec3>) {
        let center = Vec3::new(
            (p.x / 2.5).round() * 2.5,
            p.y.round(),
            (p.z / 2.5).round() * 2.5,
        );
        let strength = if seen_from.is_some() { 1. } else { SOUND };
        let pressure = seen_from.map_or(0., |from| ((9. - dist(from, p)) / 5.).clamp(-1., 1.));
        let next = Sector {
            center,
            at: now,
            strength,
            by_sound: seen_from.is_none(),
            pressure,
        };
        // A sound attenuated by a wall can be several metres off. Snap
        // it to the nearest compatible report without moving a known post.
        let radius = if seen_from.is_some() { 5.2 } else { 7.6 };
        if let Some(old) = self
            .0
            .iter_mut()
            .filter(|s| (s.center.y - center.y).abs() < 1.8 && dist(s.center, center) < radius)
            .min_by(|a, b| dist(a.center, center).total_cmp(&dist(b.center, center)))
        {
            let age = now - old.at;
            // Several witnesses (or the same burst heard repeatedly) count
            // once. A clear sighting may replace an uncertain first sound.
            if age < 0. {
                return;
            }
            let previous = if age < REPORT_PERIOD {
                if !old.by_sound || next.by_sound {
                    return;
                }
                // Confirm this visit by sight. Replace only its sound
                // contribution, retaining the history of earlier visits.
                (old.strength - SOUND).max(0.) * (1. - age / HISTORY)
            } else {
                old.weight(now)
            };
            let total = previous + strength;
            *old = Sector {
                center: if seen_from.is_some() || previous < 0.5 {
                    center
                } else {
                    old.center
                },
                strength: total.min(3.5),
                pressure: (old.pressure * previous + pressure * strength) / total,
                ..next
            };
            return;
        }
        if self.0.len() == MAX_SECTORS {
            let (weak, _) = self
                .0
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| a.weight(now).total_cmp(&b.weight(now)))
                .unwrap();
            self.0.swap_remove(weak);
        }
        self.0.push(next);
    }

    fn likely(&self, now: f32, anchor: Vec3, radius: f32) -> Option<Sector> {
        self.best(now, anchor, radius, |_| true)
    }

    fn best(
        &self,
        now: f32,
        anchor: Vec3,
        radius: f32,
        include: impl Fn(&Sector) -> bool,
    ) -> Option<Sector> {
        self.0
            .iter()
            .filter(|s| {
                s.weight(now) >= CONFIDENT && dist(s.center, anchor) <= radius && include(s)
            })
            .max_by(|a, b| {
                let rank = |s: &Sector| s.weight(now) - 0.015 * dist(anchor, s.center);
                rank(a).total_cmp(&rank(b))
            })
            .copied()
    }
}

// Approaches on either shoulder of a doorway, corners with more than
// one usable exit, and the broad landings of raised routes. Static only.
// Dynamic barriers, crowds and the cart are checked at decision time.
#[derive(Debug, Clone, Copy)]
struct Post {
    p: Vec3,
    doorway: bool,
    cover: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Strategy {
    posts: Vec<Post>,
    reports: [Reports; 2],
    retakes: [retake::Orders; 2],
    pace: [Vec<pace::Pace>; 2],
}

impl Strategy {
    pub(crate) fn for_map(map: &Map) -> Self {
        let mut posts: Vec<Post> = Vec::new();
        let mut add = |p: Vec3, doorway| {
            let p = map.ground_position(p, 0.40);
            if map
                .bases
                .as_ref()
                .is_some_and(|bases| bases.iter().any(|r| r.inside(p)))
                || !map.can_stand_height(p, 0.43, 1.92)
                || posts.iter().any(|a| a.p.distance_squared(p) < 1.4)
            {
                return;
            }
            let exits = [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z]
                .into_iter()
                .filter(|&axis| {
                    let q = map.ground_position(p + axis * 1.65, 0.4);
                    (q.y - p.y).abs() < 0.6 && map.walk_segment(p, q, 0.4, 1.92)
                })
                .count();
            if exits >= 2 {
                posts.push(Post {
                    p,
                    doorway,
                    cover: exits < 4,
                });
            }
        };
        for room in &map.rooms {
            for &entry in &room.entries {
                let p = point(entry);
                let v = p - room.center();
                let out = if v.x.abs() * room.d > v.z.abs() * room.w {
                    Vec3::X * v.x.signum()
                } else {
                    Vec3::Z * v.z.signum()
                };
                let across = Vec3::new(out.z, 0., -out.x);
                for sign in [-1., 1.] {
                    add(p + out * 1.2 + across * sign * 1.65, true);
                    add(p - out * 1.3 + across * sign * 1.4, true);
                }
            }
        }
        for o in map.walkable.iter().filter_map(|&i| map.obstacles.get(i)) {
            if o.firing_platform() {
                add(Vec3::new(o.x, o.h, o.z), false);
            }
        }
        for o in &map.obstacles {
            if o.base > 0. || o.h < 1.15 || o.w.min(o.d) < 0.85 || o.w.max(o.d) > 7. {
                continue;
            }
            for sign in [-1., 1.] {
                add(Vec3::new(o.x + sign * (o.w * 0.5 + 0.92), 0., o.z), false);
                add(Vec3::new(o.x, 0., o.z + sign * (o.d * 0.5 + 0.92)), false);
            }
        }
        Self {
            posts,
            ..Self::default()
        }
    }
}

impl Game {
    pub(crate) fn report_contact(&mut self, z: &Enemy, a: &Awareness) {
        let reports = &mut self.strategy.reports[z.ally as usize];
        if let Some(p) = a.observed(self.time).filter(|_| {
            matches!(
                a.contact,
                Some(Target::Player | Target::Ally(_) | Target::Enemy(_))
            )
        }) {
            reports.record(p, a.seen_at, Some(z.pos));
            if let Some(actor) = a.contact.filter(|&t| self.target_alive(t)) {
                self.note_pace(z, a, actor, p);
            }
        } else if a.heard_actor && a.heard_at > z.awareness.heard_at {
            if let Some(p) = a.last_heard {
                reports.record(p, a.heard_at, None);
            }
        }
    }

    // A learned route can bias a patrol or a flank. It is never passed
    // to target selection or the firing code.
    pub(crate) fn known_route(&self, z: &Enemy, center: Vec3, radius: f32) -> Option<Vec3> {
        self.strategy.reports[z.ally as usize]
            .likely(self.time, center, radius)
            .map(|s| s.center)
    }

    pub(crate) fn crossfire_lane(&self, z: &Enemy, threat: Vec3) -> Option<Vec3> {
        self.strategy.reports[z.ally as usize]
            .best(self.time, z.pos, 21., |s| dist(s.center, threat) > 6.)
            .map(|s| s.center)
    }

    // While already changing lanes, leave a little more room in sectors
    // where close-range fights have been common.
    // This does not change attack reach or trigger a withdrawal.
    pub(crate) fn range_bias(&self, z: &Enemy, seen: Vec3) -> f32 {
        self.strategy.reports[z.ally as usize]
            .likely(self.time, seen, 5.2)
            .filter(|s| s.near(seen))
            .map_or(0., |s| s.pressure * (z.d.range * 0.065).min(1.25))
    }

    // A sentry without a shot sweeps an approach, rather than staring at
    // the last step of its path. A fresh heard cue can interrupt the sweep
    // even on the other side of the cart. Nothing here authorises a shot.
    pub(crate) fn guard_view(&self, z: &Enemy, goal: Vec3) -> Vec3 {
        let a = &z.awareness;
        if self.time - a.heard_at.max(a.seen_at) < 1.5 {
            if let Some(cue) = a.memory(self.time).filter(|&p| dist(z.pos, p) > 0.7) {
                return flat(cue - z.pos);
            }
        }
        let (look, arc) = if let Some(order) = z.watch {
            (order.lane, 0.45)
        } else if self.mode == "escolta" && matches!(z.tactic, Tactic::Capture | Tactic::Defend) {
            let c = &self.mission.cart;
            let step = if z.ally == c.attacking { 6. } else { -6. };
            (c.at((c.travel + step).clamp(0., c.total)), 1.22)
        } else if self.mode == "dominio" && matches!(z.tactic, Tactic::Capture | Tactic::Defend) {
            (self.known_route(z, goal, 18.).unwrap_or(goal), 1.3)
        } else {
            return flat(goal - z.pos);
        };
        let delta = flat(look - z.pos);
        let sweep = (self.time * 1.05 + z.phase).sin() * arc;
        let (x, z) = (delta.x.atan2(delta.z) + sweep).sin_cos();
        Vec3::new(x, 0., z)
    }

    pub(crate) fn may_watch(&self, z: &Enemy, awareness: &Awareness, focus: Focus) -> bool {
        if focus == Focus::Aid {
            return false;
        }
        if !awareness.has_visual && self.time - awareness.seen_at > 0.5 {
            return true;
        }
        // A sentry's sweep can notice a distant silhouette and lose it
        // again before reacting. Keep the assigned post through those
        // sightings; a confirmed target in weapon range takes priority.
        z.watch.is_some_and(|w| w.active(self.time))
            && awareness
                .observed(self.time)
                .is_none_or(|p| dist(z.pos, p) > z.d.range + 0.5)
    }

    /// Pick at most one watcher and one flanker. Existing orders reserve
    /// their posts until a better task (combat, aid, objective) takes over.
    pub(crate) fn response(
        &self,
        z: &Enemy,
        awareness: &Awareness,
        task: Tactic,
        goal: Vec3,
    ) -> Option<Watch> {
        if z.evading(self.time)
            || z.hp < z.hp_max * 0.45
            || z.stuck_time > 0.32
            || z.buried()
            || z.hidden()
            || z.spawn_protection > 0.
            || !matches!(
                task,
                Tactic::Patrol | Tactic::Investigate | Tactic::Capture | Tactic::Defend
            )
            || matches!(z.focus, Focus::Aid)
        {
            return None;
        }
        let mates = if z.ally { &self.allies } else { &self.enemies };
        let active = |a: &&Enemy| a.id != z.id && a.valid() && !self.sheltered(a.pos, a.ally);
        let player = z.ally
            && self.target_alive(Target::Player)
            && !self.hidden()
            && self.player.spawn_protection <= 0.
            && !self.sheltered(self.player.pos, true);
        let teammates = mates.iter().filter(active).count() + usize::from(player);
        if teammates == 0 {
            return None;
        }
        let continuing = z.watch.is_some_and(|w| w.active(self.time));
        // A companion already assigned to contest a point or escort the
        // cart stays on it. Never pull the last body off during overtime.
        let objective = match self.mode.as_str() {
            "escolta" => {
                let c = &self.mission.cart;
                // On the return leg the first delivery can end the match
                // well before the HUD clock or the end of the track.
                if !self.cart_allows_regroup()
                    || dist(goal, c.pos) <= ESCORT_RADIUS
                    || !continuing && self.at_cart(z.pos, z.d.height)
                    || !(player && self.at_cart(self.player.pos, 1.8)
                        || mates.iter().filter(active).any(|a| self.contesting_cart(a)))
                {
                    return None;
                }
                Some(c.pos)
            }
            "dominio" => {
                let zone = self
                    .mission
                    .zones
                    .iter()
                    .min_by(|a, b| dist(a.pos, goal).total_cmp(&dist(b.pos, goal)))?;
                if zone.blocked
                    || !continuing && self.at_zone(z.pos, z.d.height, zone.pos)
                    || zone.owner != (if z.ally { 1 } else { -1 })
                    || !(player && self.at_zone(self.player.pos, 1.8, zone.pos)
                        || mates
                            .iter()
                            .filter(active)
                            .any(|a| self.contesting_zone(a, zone.pos)))
                {
                    return None;
                }
                Some(zone.pos)
            }
            "equipes" => None,
            _ => return None,
        };
        let (center, radius) = objective.map_or((z.pos, 23.), |p| (p, 18.));
        let reports = &self.strategy.reports[z.ally as usize];
        // A short detour can move the edge of the search radius over a
        // stronger report. Finish the current order while its own evidence
        // is still credible. Never renew the expiry just for crossing it.
        let habit = z
            .watch
            .filter(|w| w.active(self.time))
            .and_then(|w| reports.best(self.time, center, radius + 2., |s| s.near(w.lane)))
            .or_else(|| reports.likely(self.time, center, radius))?;
        // A learned route is only a preference. A fresh sighting in a
        // different lane, or a recent localized sound clearly outside the
        // remembered sector, needs to be investigated before resuming it.
        // Don't release a reserved post on a glimpse that hasn't made
        // it through the same reaction window as firing and target choice.
        if awareness
            .observed(self.time)
            .is_some_and(|p| !habit.near(p))
            || awareness.heard_actor
                && awareness.heard_at > awareness.seen_at
                && self.time - awareness.heard_at < 1.4
                && awareness
                    .last_heard
                    .is_some_and(|p| dist(p, habit.center) >= 7.6)
        {
            return None;
        }
        let occupied = |flank| {
            mates.iter().filter(active).any(|a| {
                a.watch
                    .is_some_and(|w| w.active(self.time) && w.flank == flank)
            })
        };
        let ranged = melee(&z.kind).is_none();
        let flank = if let Some(w) = z
            .watch
            .filter(|w| w.until > self.time && habit.near(w.lane))
        {
            w.flank
        } else {
            !ranged || occupied(false) || z.focus == Focus::Flank && !occupied(true)
        };
        if occupied(flank) || teammates < 3 && occupied(!flank) {
            return None;
        }
        let crowded = |p| {
            mates.iter().filter(active).any(|a| {
                dist(a.pos, p) < 2.45
                    || a.watch.is_none_or(|w| w.active(self.time))
                        && a.plan.is_some_and(|planned| dist(planned, p) < 3.6)
            }) || z.ally && self.player.hp > 0. && dist(self.player.pos, p) < 2.45
        };
        // A rounded report at a corner can lie *inside* a crate. Check
        // visibility against the nearest usable edge, keeping only a
        // coarse sector for the watch order.
        let rival = self.nearest_open(habit.center, 0.35, 1.72);
        if !habit.near(rival) {
            return None;
        }
        let sees_lane = |eye| {
            visible_segment(&self.world.obstacles, eye, rival + Vec3::Y * 1.25, 0.03)
        };
        let valid = |p: Vec3| {
            let eye = p + Vec3::Y * z.d.height * 0.68;
            !crowded(p)
                && !self.hazard_at(p, z.d.radius, z.ally)
                && self
                    .world
                    .can_stand_height(p, z.d.radius + 0.025, z.d.height)
                && !self.in_base(p)
                && objective.is_none_or(|c| dist(c, p) <= 10.5)
                && sees_lane(eye)
                && objective.is_none_or(|c| {
                    visible_segment(&self.world.obstacles, eye, c + Vec3::Y * 1.35, 0.02)
                })
        };
        if let Some(order) = z
            .watch
            .filter(|w| w.until > self.time && habit.near(w.lane) && valid(w.post))
        {
            return Some(order);
        }
        // A long detour can still end directly behind the other gunner.
        // Compare reserved lines at the reported lane, in either order.
        let reserved = |a: &Enemy| {
            let w = a.watch?;
            (w.active(self.time)
                && habit.near(w.lane)
                && melee(&a.kind).is_none()
                && dist(w.post, rival) <= a.d.range
                && sees_lane(w.post + Vec3::Y * a.d.height * 0.68))
            .then_some(w.post)
        };
        // The teammate holding the objective has no watch order. Cover a
        // second angle when they can already fire down this lane.
        let anchor = || {
            let point = objective?;
            let cart = self.mode == "escolta";
            let on_point = |pos, height| {
                if cart {
                    self.at_cart(pos, height)
                } else {
                    self.at_zone(pos, height, point)
                }
            };
            if player
                && melee(&self.hero.id).is_none()
                && on_point(self.player.pos, 1.8)
                && dist(self.player.pos, rival)
                    <= ballistics::range(ballistics::profile(&self.hero.id, self.player.alternate))
                        .far
                && sees_lane(self.eye())
            {
                return Some(self.player.pos);
            }
            mates.iter().filter(active).find_map(|a| {
                (melee(&a.kind).is_none()
                    && dist(a.pos, rival) <= a.d.range
                    && on_point(a.pos, self.objective_height(a)?)
                    && sees_lane(Self::observer_eye(a)))
                .then_some(a.pos)
            })
        };
        let supporting_line = if ranged {
            mates
                .iter()
                .filter(active)
                .find_map(reserved)
                .or_else(anchor)
                .map(|p| flat(p - rival).normalize_or_zero())
        } else {
            None
        };
        let approach = flat(z.pos - rival).normalize_or_zero();
        let ideal = if ranged {
            z.d.range * (0.63 + 0.12 * habit.pressure)
        } else {
            3.5
        };
        let mut best = None;
        let mut score = f32::NEG_INFINITY;
        let mut consider = |post: Post, best: &mut Option<Watch>| {
            let p = post.p;
            let distance = dist(p, rival);
            let walk = dist(p, z.pos);
            if walk > 17.
                || distance < if ranged { 4.2 } else { 1.8 }
                || distance > if ranged { z.d.range } else { 7. }
                || z.watch
                    .is_some_and(|w| w.until <= self.time && dist(w.post, p) < 2.)
            {
                return;
            }
            let direction = flat(p - rival).normalize_or_zero();
            let angle = approach.dot(direction);
            if flank && angle > 0.64 {
                return;
            }
            let overlap = supporting_line.map_or(0., |line| line.dot(direction).max(0.));
            let value = -0.35 * (distance - ideal).abs() - 0.21 * walk - 2.25 * overlap
                + if post.cover { 1.45 } else { 0. }
                + if post.doorway { 0.8 } else { 0. }
                + if p.y > 1. && ranged { 1.65 } else { 0. }
                + if flank { (1. - angle) * 1.55 } else { 0. };
            if value <= score || !valid(p) {
                return;
            }
            score = value;
            *best = Some(Watch {
                post: p,
                lane: habit.center,
                flank,
                until: self.time + 3.6 + 0.5 * z.phase.sin(),
            });
        };
        for &post in &self.strategy.posts {
            consider(post, &mut best);
        }
        // Corners can put every permanent post out of sight of a moving
        // cart. Look for a shoulder off the rails using the same checks.
        if best.is_none() && self.mode == "escolta" && ranged {
            let cart = &self.mission.cart;
            let radius = ESCORT_RADIUS + 2.15;
            let rail = [-radius, radius].map(|d| cart.rail_at(cart.travel + d));
            for i in 0..12 {
                let angle = std::f32::consts::TAU * i as f32 / 12.;
                let p = self.world.ground_position(
                    cart.pos + Vec3::new(angle.sin(), 0., angle.cos()) * radius,
                    z.d.radius,
                );
                if rail.iter().all(|&r| dist(p, r) > 1.4 + z.d.radius) {
                    consider(
                        Post {
                            p,
                            cover: false,
                            doorway: false,
                        },
                        &mut best,
                    );
                }
            }
        }
        best
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Watch {
    pub post: Vec3,
    pub lane: Vec3,
    pub flank: bool,
    until: f32,
}

impl Watch {
    pub(crate) fn active(self, now: f32) -> bool {
        self.until > now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn game(mode: &str) -> Game {
        let mut g = Game::new(
            Config {
                mode: mode.into(),
                plant: "pitaya".into(),
                ..Default::default()
            },
            47,
        );
        g.world.bases = None;
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.enemies.clear();
        g.allies.clear();
        g.pickups.clear();
        g.player.spawn_protection = 0.;
        g.player.pos = Vec3::Z * 10.;
        g.time = 10.;
        let hero = data().fighters.iter().find(|h| h.id == "arqueiro").unwrap();
        for (i, x) in [0., -4., 4., 8.].into_iter().enumerate() {
            let mut bot = g.squad_member(hero, false, i);
            bot.hp = bot.hp_max;
            bot.pos = Vec3::X * x;
            bot.damage_at = -10.;
            bot.focus = Focus::Hold;
            g.enemies.push(bot);
        }
        g
    }

    #[test]
    fn separate_witnesses_and_one_burst_do_not_count_as_repeated_visits() {
        let mut g = game("equipes");
        let p = g.player.pos;
        for z in g.enemies.clone() {
            let first = g.perceive(&z, &[Target::Player], 30.);
            assert!(first.observed(g.time).is_none());
            g.report_contact(&z, &first);
        }
        assert!(g.strategy.reports[0].0.is_empty());
        let sight = Awareness {
            has_visual: true,
            contact: Some(Target::Player),
            last_seen: Some(p),
            seen_at: g.time,
            ..Default::default()
        };
        for z in g.enemies.clone() {
            g.report_contact(&z, &sight);
        }
        assert!(g.known_route(&g.enemies[0], p, 10.).is_none());
        g.time += 2.;
        g.report_contact(
            &g.enemies[0].clone(),
            &Awareness {
                seen_at: g.time,
                ..sight
            },
        );
        assert_eq!(g.known_route(&g.enemies[2], p, 10.), Some(p));
        assert!(g.strategy.reports[1].0.is_empty());

        // Breaking sight must not turn historical knowledge into an aim lock.
        g.player.bonus_time = 3.;
        g.player.pos = Vec3::X * 8.;
        let z = g.enemies[0].clone();
        let a = g.perceive(&z, &[Target::Player], 30.);
        assert!(a.contact.is_none() && a.observed(g.time).is_none());
        g.report_contact(&z, &a);
        assert_eq!(g.known_route(&z, p, 15.), Some(p));
        assert!(game("equipes").strategy.reports[0].0.is_empty());
    }

    #[test]
    fn a_sound_before_each_sighting_does_not_mask_the_second_sighting() {
        let mut r = Reports::default();
        let p = Vec3::Z * 10.;
        for now in [1., 3.] {
            r.record(p + Vec3::X, now, None);
            r.record(p, now + 0.3, Some(Vec3::ZERO));
            r.record(p, now + 0.4, Some(Vec3::X));
            assert_eq!(r.likely(now + 0.5, p, 5.).is_some(), now > 1.);
        }
        assert_eq!(r.0.len(), 1);
        assert!(r.0[0].strength <= 2.);
    }

    #[test]
    fn only_repeated_close_sightings_adjust_the_next_firing_lane() {
        let mut g = game("equipes");
        let p = g.player.pos;
        let z = &g.enemies[0];
        assert_eq!(g.range_bias(z, p), 0.);
        for now in [6., 8., 10.] {
            g.strategy.reports[0].record(p, now, Some(p + Vec3::X * 3.));
        }
        assert!(g.range_bias(z, p) > 0.);
        assert_eq!(g.range_bias(z, p + Vec3::Y * 3.), 0.);
        assert_eq!(g.range_bias(z, p + Vec3::X * 8.), 0.);
        g.time += HISTORY;
        assert_eq!(g.range_bias(z, p), 0.);
    }

    #[test]
    fn changes_sides_after_switching_lanes_and_forgets_stale_reports() {
        let mut r = Reports::default();
        let a = Vec3::new(-10., 3., 5.);
        let b = Vec3::new(10., 0., 5.);
        for now in [1., 3., 5.] {
            r.record(a, now, Some(Vec3::Z * (-9.)));
        }
        assert!(r.likely(5., Vec3::ZERO, 18.).unwrap().pressure < 0.);
        for now in [9., 11., 13.] {
            r.record(b, now, Some(b - Vec3::Z * 3.));
        }
        let h = r.likely(13., Vec3::ZERO, 18.).unwrap();
        assert_eq!(h.center, b);
        assert!(h.pressure > 0.);
        assert!(r.likely(20., a, 6.).is_none());
        assert!(r.likely(36., Vec3::ZERO, 18.).is_none());
        for i in 0..120 {
            r.record(Vec3::X * i as f32 * 6., 40. + i as f32, None);
        }
        assert_eq!(r.0.len(), MAX_SECTORS);
    }

    #[test]
    fn hearing_behind_a_wall_informs_routes_without_identifying_a_target() {
        let mut g = game("equipes");
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 4.,
            w: 10.,
            d: 0.4,
            base: 0.,
            h: 4.,
            shape: 0,
        });
        let mut z = g.enemies[0].clone();
        for i in 0..6 {
            g.time += 2.;
            g.expire_noise();
            g.noise(g.player.pos, 30., true);
            let a = g.perceive(&z, &[Target::Player], 30.);
            assert!(a.heard_actor && a.contact.is_none() && a.observed(g.time).is_none());
            g.report_contact(&z, &a);
            z.awareness = a;
            if i == 1 {
                assert!(g.known_route(&z, g.player.pos, 10.).is_none());
            }
        }
        assert!(g.known_route(&z, g.player.pos, 10.).is_some());
        let n = g.strategy.reports[0].0.len();
        let bait = Awareness {
            last_heard: Some(-Vec3::Z * 10.),
            heard_at: g.time + 2.,
            ..Default::default()
        };
        g.report_contact(&z, &bait);
        assert_eq!(n, g.strategy.reports[0].0.len());
    }

    #[test]
    fn escort_reserves_cart_and_separates_watcher_and_flanker() {
        let mut g = game("escolta");
        g.mission.cart.pos = Vec3::ZERO;
        g.mission.cart.countdown = 0.;
        g.mission.remaining = 60.;
        let p = Vec3::Z * 10.;
        let drifting = Vec3::X * 8.;
        for now in [6., 8., 10.] {
            g.strategy.reports[0].record(p, now, Some(Vec3::ZERO));
        }
        g.strategy.posts = [Vec3::new(-6., 0., -5.), Vec3::new(-7., 0., 7.)]
            .map(|p| Post {
                p,
                cover: true,
                doorway: true,
            })
            .to_vec();
        let order = |g: &Game, i: usize, d| {
            g.response(&g.enemies[i], &g.enemies[i].awareness, Tactic::Defend, d)
        };
        assert!(order(&g, 0, Vec3::ZERO).is_none());
        // A teammate seen directly above the cart or under spawn
        // protection cannot contest it.
        g.enemies[0].pos.y = 3.;
        assert!(order(&g, 1, drifting).is_none());
        g.enemies[0].pos.y = 0.;
        g.enemies[0].spawn_protection = 0.8;
        assert!(order(&g, 1, drifting).is_none());
        g.enemies[0].spawn_protection = 0.;
        // Even if there are no permanent posts at this bend, defend from
        // the side without cutting through the escort or blocking the cart.
        let posts = std::mem::take(&mut g.strategy.posts);
        let shoulder = order(&g, 1, drifting).expect("an open angle beside the track");
        assert!(!shoulder.flank);
        assert!(dist(shoulder.post, g.mission.cart.pos) > ESCORT_RADIUS);
        assert!(dist(shoulder.post, p) >= 4.2);
        g.strategy.posts = posts;
        let guard = order(&g, 1, drifting).unwrap();
        assert!(!guard.flank);
        g.enemies[1].watch = Some(guard);
        g.enemies[1].plan = Some(guard.post);
        // Crossing the cart's radius en route to a reserved post doesn't
        // change the assignment while another member is escorting it.
        g.enemies[1].pos = -Vec3::X;
        assert_eq!(order(&g, 1, drifting).unwrap().post, guard.post);
        g.enemies[1].pos = -Vec3::X * 4.;
        // A different approach heard clearly can interrupt a post that
        // was chosen for the old lane.
        g.enemies[1].awareness.heard_actor = true;
        g.enemies[1].awareness.heard_at = g.time;
        g.enemies[1].awareness.last_heard = Some(-Vec3::Z * 10.);
        assert!(order(&g, 1, drifting).is_none());
        g.enemies[1].awareness = Awareness::default();
        let flank = order(&g, 2, drifting).unwrap();
        assert!(flank.flank && dist(guard.post, flank.post) > 4.);
        g.enemies[2].watch = Some(flank);
        assert!(order(&g, 3, drifting).is_none());
        // A frozen witness can retain its old order without refreshing it.
        // Once that order expires, free the slot, but keep its body solid.
        g.enemies[1].frozen = 2.;
        g.enemies[1].watch.as_mut().unwrap().until = g.time - 0.1;
        let replacement = order(&g, 3, drifting).expect("guard slot should reopen");
        assert!(!replacement.flank);
        assert_eq!(replacement.post, guard.post);
        g.mission.cart.first = Some(Delivery {
            complete: true,
            seconds: g.mission.cart.elapsed + 7.,
            ..Default::default()
        });
        assert!(order(&g, 3, drifting).is_none());
        g.mission.cart.first = None;
        g.mission.remaining = 7.;
        assert!(order(&g, 2, drifting).is_none());
    }

    #[test]
    fn crossfire_covers_the_point_without_displacing_the_anchor() {
        for mode in ["dominio", "escolta"] {
            let mut g = game(mode);
            let point = Vec3::X * 6.;
            g.mission.remaining = 60.;
            g.mission.cart.countdown = 0.;
            g.mission.cart.pos = point;
            if mode == "dominio" {
                g.mission.zones[0].owner = -1;
                g.mission.zones[0].pos = point;
            }
            for now in [6., 8., 10.] {
                g.strategy.reports[0].record(Vec3::ZERO, now, Some(Vec3::Z * 6.));
            }
            let behind = Vec3::X * 10.;
            let side = Vec3::new(8., 0., 6.);
            g.strategy.posts = [behind, side]
                .map(|p| Post {
                    p,
                    cover: true,
                    doorway: false,
                })
                .to_vec();
            g.enemies[0].pos = Vec3::Z * 6.;
            g.enemies[0].focus = Focus::Flank;
            g.enemies[1].pos = point;
            g.enemies[2].pos = -Vec3::X * 4.;
            g.enemies[3].pos = -Vec3::X * 8.;
            let goal = if mode == "dominio" {
                point
            } else {
                Vec3::Z * 6.
            };
            let order = |g: &Game, i: usize| {
                let z = &g.enemies[i];
                g.response(z, &z.awareness, Tactic::Defend, goal)
                    .map(|w| w.post)
            };
            assert_eq!(order(&g, 1), None, "{mode}");
            assert_eq!(order(&g, 0), Some(side), "{mode}");
            g.enemies[1].d.range = 5.;
            assert_eq!(order(&g, 0), Some(behind), "{mode}");
            g.enemies[1].hp = 0.;
            assert_eq!(order(&g, 0), None, "{mode}");
        }
    }

    #[test]
    fn crossfire_prefers_a_second_angle_only_for_a_shared_lane() {
        let mut g = game("equipes");
        for now in [6., 8., 10.] {
            g.strategy.reports[0].record(Vec3::ZERO, now, Some(Vec3::Z * 6.));
        }
        let behind = Vec3::X * 10.;
        let side = Vec3::new(8., 0., 6.);
        g.strategy.posts = [behind, side]
            .map(|p| Post {
                p,
                cover: true,
                doorway: false,
            })
            .to_vec();
        g.enemies[0].pos = Vec3::Z * 6.;
        g.enemies[0].focus = Focus::Flank;
        // The fourth bot starts at (8, 0, 0), within 2 m of the rear post.
        g.enemies[3].pos = -Vec3::X * 8.;
        g.enemies[1].watch = Some(Watch {
            post: Vec3::X * 6.,
            lane: -Vec3::Z * 10.,
            flank: false,
            until: g.time + 2.,
        });
        let decide = |g: &Game| {
            let bot = &g.enemies[0];
            g.response(bot, &bot.awareness, Tactic::Patrol, Vec3::ZERO)
                .unwrap()
                .post
        };
        assert_eq!(decide(&g), behind);
        g.enemies[1].watch.as_mut().unwrap().lane = Vec3::ZERO;
        assert_eq!(decide(&g), side);
        // A barrier across the side shot leaves the original post usable.
        g.world.obstacles.push(Obstacle {
            x: 4.,
            z: 3.,
            w: 2.,
            d: 0.4,
            base: 0.,
            h: 4.,
            shape: 0,
        });
        assert_eq!(decide(&g), behind);
    }

    #[test]
    fn crossing_the_cart_does_not_promote_a_watcher_over_its_escort() {
        let mut g = game("escolta");
        g.mission.remaining = 60.;
        g.mission.cart.attacking = false;
        g.mission.cart.pos = Vec3::ZERO;
        g.enemies[0].pos = Vec3::X * 2.4;
        g.enemies[1].pos = Vec3::ZERO;
        g.enemies[0].capture = true;
        g.enemies[1].capture = true;
        g.enemies[1].watch = Some(Watch {
            post: -Vec3::X * 8.,
            lane: Vec3::Z * 10.,
            flank: false,
            until: g.time + 3.,
        });
        let (_, guard) = g.escort_order(&g.enemies[0], None).unwrap();
        let (_, watcher) = g.escort_order(&g.enemies[1], None).unwrap();
        assert!(dist(guard, g.mission.cart.pos) <= ESCORT_RADIUS);
        assert!(dist(watcher, g.mission.cart.pos) > ESCORT_RADIUS);
    }

    #[test]
    fn crossing_the_edge_of_another_report_does_not_reverse_the_patrol() {
        let mut g = game("equipes");
        let lane = Vec3::Z * 10.;
        let far = Vec3::X * 20.;
        for at in [7., 9.] {
            g.strategy.reports[0].record(lane, at, Some(Vec3::ZERO));
        }
        for at in [4., 6., 8., 10.] {
            g.strategy.reports[0].record(far, at, Some(Vec3::ZERO));
        }
        g.strategy.posts = vec![Post {
            p: Vec3::new(-6., 0., -5.),
            cover: true,
            doorway: true,
        }];
        let mut z = g.enemies[1].clone();
        z.d.range = 18.;
        let decide = |g: &Game, z: &Enemy| g.response(z, &z.awareness, Tactic::Patrol, Vec3::ZERO);
        let guard = decide(&g, &z).unwrap();
        assert_eq!(guard.lane, lane);
        z.watch = Some(guard);
        z.plan = Some(guard.post);
        // A narrow detour puts the distant report within 23 m. The bot
        // hasn't seen or heard anything new and can still reach its post.
        z.pos.x = -2.8;
        assert_eq!(g.known_route(&z, z.pos, 23.), Some(far));
        let next = decide(&g, &z).expect("finish the detour");
        assert_eq!((next.lane, next.until), (lane, guard.until));
        g.time = guard.until + 0.01;
        assert!(decide(&g, &z).is_none_or(|w| w.lane != lane));
    }

    #[test]
    fn independent_watch_rechecks_the_sight_line_when_cover_goes_up() {
        let mut g = game("equipes");
        let lane = Vec3::Z * 10.;
        for now in [6., 8., 10.] {
            g.strategy.reports[0].record(lane, now, Some(Vec3::ZERO));
        }
        g.strategy.posts = vec![Post {
            p: Vec3::new(-6., 0., -5.),
            cover: true,
            doorway: true,
        }];
        let mut z = g.enemies[1].clone();
        let decide = |g: &Game, z: &Enemy| g.response(z, &z.awareness, Tactic::Patrol, Vec3::ZERO);
        let order = decide(&g, &z).unwrap();
        z.watch = Some(order);
        z.plan = Some(order.post);
        assert_eq!(decide(&g, &z).unwrap().post, order.post);
        g.world.obstacles.push(Obstacle {
            x: -3.,
            z: 2.5,
            w: 2.,
            d: 0.4,
            base: 0.,
            h: 4.,
            shape: 0,
        });
        assert!(decide(&g, &z).is_none(), "the only lookout is blind");
    }

    #[test]
    fn steady_order_keeps_post_through_an_unconfirmed_glimpse() {
        let mut g = game("equipes");
        let lane = Vec3::Z * 10.;
        for now in [6., 8., 10.] {
            g.strategy.reports[0].record(lane, now, Some(Vec3::ZERO));
        }
        g.strategy.posts = vec![Post {
            p: Vec3::new(-6., 0., -5.),
            cover: true,
            doorway: true,
        }];
        let mut z = g.enemies[1].clone();
        let mut a = Awareness::default();
        let response = |z: &Enemy, a: &Awareness| g.response(z, a, Tactic::Patrol, Vec3::ZERO);
        let order = response(&z, &a).unwrap();
        z.watch = Some(order);
        z.plan = Some(order.post);
        a.has_visual = true;
        a.contact = Some(Target::Player);
        a.last_seen = Some(-lane);
        a.seen_at = g.time;
        a.react_at = g.time + 0.2;
        assert!(g.may_watch(&z, &a, Focus::Hold));
        assert_eq!(response(&z, &a).unwrap().post, order.post);
        a.react_at = g.time;
        assert!(response(&z, &a).is_none());
    }

    #[test]
    fn sentry_can_notice_a_distant_rival_without_acquiring_a_firing_target() {
        let mut g = game("escolta");
        g.mission.cart.attacking = true;
        g.mission.cart.pos = Vec3::ZERO;
        g.mission.cart.countdown = 0.;
        g.mission.remaining = 60.;
        let lane = Vec3::Z * 10.;
        let post = Vec3::new(-6., 0., -5.);
        g.player.pos = lane + 2.8 * Vec3::Z;
        for now in [6., 8., 10.] {
            g.strategy.reports[0].record(lane, now, Some(Vec3::ZERO));
        }
        // One teammate on the payload, one watching the approach.
        g.enemies.truncate(2);
        g.enemies[0].capture = true;
        g.enemies[0].repath = 4.;
        let h = data().fighters.iter().find(|h| h.id == "geada").unwrap();
        let mut guard = g.squad_member(h, false, 1);
        guard.pos = post;
        guard.hp = guard.hp_max;
        guard.tactic = Tactic::Defend;
        guard.focus = Focus::Hold;
        guard.plan = Some(post);
        guard.watch = Some(Watch {
            post,
            lane,
            flank: false,
            until: g.time + 3.,
        });
        g.enemies[1] = guard;
        let mut noticed = false;
        for _ in 0..36 {
            g.time += 1. / 45.;
            g.update_teams(1. / 45.);
            let z = &g.enemies[1];
            if z.watch.is_some() {
                assert!(z.target.is_none() && z.shot_target.is_none());
                noticed |= z.awareness.contact == Some(Target::Player)
                    && z.awareness
                        .observed(g.time)
                        .is_some_and(|p| dist(z.pos, p) > z.d.range);
            }
        }
        assert!(
            noticed,
            "lookout at {:?} face {:?} saw {:?} order {:?}",
            g.enemies[1].pos, g.enemies[1].angle, g.enemies[1].awareness, g.enemies[1].watch
        );
        g.player.pos = post + Vec3::Z * 7.;
        for _ in 0..27 {
            g.time += 1. / 45.;
            g.update_teams(1. / 45.);
        }
        assert!(g.enemies[1].watch.is_none());
        assert_eq!(g.enemies[1].target, Some(Target::Player));
    }

    #[test]
    fn assigned_watcher_keeps_post_until_a_contact_requires_action() {
        let mut g = game("equipes");
        let near = Vec3::Z * 7.;
        let order = Watch {
            post: -Vec3::X * 8.,
            lane: near,
            flank: false,
            until: g.time + 3.,
        };
        let mut sight = Awareness {
            has_visual: true,
            contact: Some(Target::Player),
            last_seen: Some(near),
            seen_at: g.time,
            react_at: g.time + 0.2,
            ..Default::default()
        };
        assert!(!g.may_watch(&g.enemies[0], &sight, Focus::Hold));
        g.enemies[0].watch = Some(order);
        assert!(g.may_watch(&g.enemies[0], &sight, Focus::Hold));
        sight.has_visual = false;
        assert!(g.may_watch(&g.enemies[0], &sight, Focus::Hold));
        sight.has_visual = true;
        g.time += 0.25;
        assert!(!g.may_watch(&g.enemies[0], &sight, Focus::Hold));
        sight.last_seen = Some(Vec3::Z * (g.enemies[0].d.range + 2.));
        assert!(g.may_watch(&g.enemies[0], &sight, Focus::Hold));
        assert!(!g.may_watch(&g.enemies[0], &sight, Focus::Aid));
    }

    #[test]
    fn posts_match_each_layout_and_stay_out_of_spawn_rooms() {
        for m in &data().maps {
            for mode in ["defesa", "equipes", "escolta"] {
                if !data().supports(mode, &m.id) {
                    continue;
                }
                let g = Game::new(
                    Config {
                        mode: mode.into(),
                        map: m.id.clone(),
                        ..Default::default()
                    },
                    7,
                );
                let posts = &g.strategy.posts;
                assert!(posts.iter().any(|p| p.doorway), "{} {mode}", m.id);
                assert!(posts.iter().any(|p| p.cover));
                assert!(posts.iter().all(|p| !g.in_base(p.p)));
                let platforms = g.world.walkable.iter()
                    .filter_map(|&i| g.world.obstacles.get(i))
                    .filter(|o| o.h > 1. && o.w.min(o.d) >= 3.);
                let highest = platforms.map(|o| o.h).fold(0., f32::max);
                if highest > 1. {
                    // Guardiões includes broad lower landings as well as
                    // full-height terraces. Both should offer usable posts.
                    let threshold = if highest > 1.8 { 1.8 } else { 1. };
                    assert!(posts.iter().any(|p| p.p.y > threshold), "{} {mode}", m.id);
                }
            }
        }
    }
}
