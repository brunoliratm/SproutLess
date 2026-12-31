use crate::space::*;
use crate::*;

pub(crate) const COMBAT_VISION_RANGE: f32 = 34.;

impl Obstacle {
    // Only used on walkable surfaces. The narrowest landing is 3 m
    // across in Neve. A stair tread must never count as a post.
    pub(crate) fn firing_platform(&self) -> bool {
        self.h > 1. && self.w.min(self.d) >= 3.
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tactic {
    #[default]
    Patrol,
    Investigate,
    Attack,
    Cover,
    Flank,
    Support,
    Capture,
    Defend,
    Retreat,
}

impl Tactic {
    pub(crate) fn can_escort(self) -> bool {
        !matches!(self, Self::Retreat | Self::Cover | Self::Support)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Awareness {
    pub last_seen: Option<Vec3>,
    pub last_heard: Option<Vec3>,
    pub(crate) heard_actor: bool,
    pub seen_at: f32,
    pub heard_at: f32,
    // A direct hit gives a bearing, never an actor or a live position.
    #[serde(skip)]
    pub(crate) incoming: Option<(Vec3, f32)>,
    pub has_visual: bool,
    pub(crate) contact: Option<Target>,
    pub(crate) react_at: f32,
    // The last *processed* visual sample, before a fresh target replaced it.
    pub(crate) previous: Option<(Vec3, f32)>,
}
impl Default for Awareness {
    fn default() -> Self {
        Self {
            last_seen: None,
            last_heard: None,
            heard_actor: false,
            seen_at: -100.,
            heard_at: -100.,
            incoming: None,
            has_visual: false,
            contact: None,
            react_at: 0.,
            previous: None,
        }
    }
}
impl Awareness {
    pub(crate) fn observed(&self, now: f32) -> Option<Vec3> {
        self.last_seen
            .filter(|_| self.has_visual && now >= self.react_at)
    }
    pub(crate) fn next_decision(&self, now: f32, interval: f32) -> f32 {
        if self.has_visual && self.react_at > now {
            interval.min(self.react_at - now)
        } else {
            interval
        }
    }
    pub(crate) fn processed_sighting(&self, time: f32) -> Option<(Vec3, f32)> {
        if self.has_visual && time < self.react_at {
            self.previous
        } else {
            self.last_seen.map(|p| (p, self.seen_at))
        }
    }
    pub(crate) fn incoming(&self, time: f32) -> Option<Vec3> {
        self.incoming
            .filter(|&(_, at)| time - at < 1.45)
            .map(|v| v.0)
    }
    /// A sighting is useful for a little longer than an uncertain sound.
    pub fn memory(&self, time: f32) -> Option<Vec3> {
        let sight = self.processed_sighting(time);
        if let Some((pos, at)) = self.incoming {
            if time - at < 2.1 && at >= self.heard_at && sight.is_none_or(|(_, seen)| at > seen) {
                return Some(pos);
            }
        }
        let sound = self.last_heard.filter(|_| time - self.heard_at < 3.9);
        match sight.filter(|&(_, at)| time - at < 5.5) {
            Some((pos, at)) if sound.is_none() || at >= self.heard_at => Some(pos),
            _ => sound,
        }
    }
    fn break_sight(&mut self, time: f32) {
        if self.has_visual && time < self.react_at {
            self.last_seen = self.previous.map(|(p, _)| p);
            self.seen_at = self.previous.map_or(-100., |(_, at)| at);
        }
        self.contact = None;
        self.has_visual = false;
        self.previous = None;
    }
    pub(crate) fn forget_reached(&mut self, pos: Vec3, time: f32) {
        if !self.has_visual
            && self.last_seen.is_some_and(|p| pos.distance(p) < 1.5)
            && time - self.seen_at > 0.4
        {
            self.last_seen = None;
        }
        if self.last_heard.is_some_and(|p| pos.distance(p) < 1.8) && time - self.heard_at > 0.5 {
            self.last_heard = None;
        }
    }
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct Noise {
    pub pos: Vec3,
    pub at: f32,
    pub radius: f32,
    pub friendly: bool,
    pub defense: Option<u64>,
    pub objective: bool,
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct SpawnRecord {
    pub pos: Vec3,
    pub at: f32,
    pub friendly: bool,
}

/// Enemy angles point toward +Z when zero, while the player's yaw points toward -Z.
pub fn in_view(from: Vec3, angle: f32, to: Vec3, range: f32) -> bool {
    let delta = flat(to - from);
    let gap = delta.length();
    gap <= range && (gap < 2.4 || delta.dot(Vec3::new(angle.sin(), 0., angle.cos())) >= gap * 0.36)
}
pub fn line_of_sight(boxes: &[Obstacle], eye: Vec3, body: Vec3) -> bool {
    visible_segment(boxes, eye, body, 0.015)
}
pub(crate) fn role_front(id: &str) -> bool {
    matches!(
        id,
        "cacau"
            | "vitoria"
            | "marujo"
            | "escudo"
            | "bruto"
            | "coco"
            | "ferreiro"
            | "maquinista"
    )
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct Passing {
    field: Option<u64>,
    mate: u64,
    spot: Vec3,
    until: f32,
}

impl Enemy {
    fn warning_delay(&self) -> f32 {
        0.09 + 0.06 * (1. + self.phase.sin())
    }
}

impl Field {
    pub(crate) fn primary_barrel(&self) -> bool {
        self.kind == "keg" && self.thrown.is_none()
    }

    pub(crate) fn reaches_floor(&self, feet: Vec3) -> bool {
        (feet.y - self.pos.y).abs() <= 0.55
    }

    fn threatens(&self, friendly: bool) -> bool {
        // Primary fire calls for a local step, not a squad-wide retreat.
        // The thrown barrel still reserves its whole warning area.
        if self.primary_barrel() || self.kind == "acid" {
            return false;
        }
        let side = self.bot_side.unwrap_or(!matches!(
            self.kind.as_str(),
            "danger" | "spires" | "warning"
        ));
        self.life > 0.
            && side != friendly
            && !matches!(self.kind.as_str(), "heal" | "updraft" | "furrow" | "plantao" | "baliza")
    }
}
pub(crate) fn role_flank(id: &str) -> bool {
    matches!(
        id,
        "pitaya" | "pimenta" | "dioneia" | "sprinter" | "ninja" | "mineiro" | "bomba"
    )
}
pub(crate) fn role_support(id: &str) -> bool {
    Category::of(id) == Category::Support || matches!(id, "medico" | "cartografo")
}
fn hash_noise(id: u64, time: f32) -> f32 {
    let mut n = (id as u32).wrapping_mul(0x9e3779b9) ^ time.to_bits();
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    ((n ^ (n >> 16)) as f64 / 4294967296.) as f32
}
impl Enemy {
    pub(crate) fn notice_impact(&mut self, from: Vec3, now: f32) {
        let delta = flat(from - self.pos);
        let gap = delta.length();
        if gap < 8.
            || self.hp <= 0.
            || self.hero.is_none()
            || gap <= self.d.range && self.awareness.observed(now).is_some()
        {
            return;
        }
        // A burst is one cue. Repeated pellets should not reverse an
        // ongoing dodge, restart reaction time or triangulate the shooter.
        if self
            .awareness
            .incoming
            .is_some_and(|(_, at)| now - at < 0.65)
        {
            return;
        }
        let toward = delta / gap;
        let side = Vec3::new(toward.z, 0., -toward.x);
        let err = hash_noise(self.id, now.floor());
        let range = (gap * 0.84).min(30.);
        let guess = flat(self.pos) + toward * range + side * ((err - 0.5) * 0.16 * range);
        self.awareness.incoming = Some((guess, now));
        if self.awareness.observed(now).is_none() || gap > self.d.range {
            self.repath = self.repath.min(0.05 + err * 0.04);
        }
    }
}
impl Game {
    pub(crate) fn noise(&mut self, pos: Vec3, radius: f32, friendly: bool) {
        if self.noises.len() >= 72 {
            self.noises.pop_front();
        }
        self.noises.push_back(Noise {
            pos,
            radius,
            at: self.time,
            friendly,
            defense: None,
            objective: false,
        });
    }
    pub(crate) fn player_noise(&mut self, radius: f32) {
        if !self.hidden() {
            self.noise(self.player.pos, radius, true);
        }
    }
    // Disappearing interrupts aim, not a projectile already in flight.
    // Only the last known spot remains, never the hidden target's new position.
    pub(crate) fn lose_contact(&mut self, who: Target) {
        let both = matches!(who, Target::Defense(_));
        let enemy = matches!(who, Target::Enemy(_));
        for z in self.enemies.iter_mut().chain(self.allies.iter_mut()) {
            if !both && z.ally != enemy {
                continue;
            }
            let lost = z.awareness.contact == Some(who);
            if lost {
                z.awareness.break_sight(self.time);
                z.awareness.seen_at = z.awareness.seen_at.min(self.time - 4.4);
            }
            if z.target == Some(who) || z.shot_target == Some(who) || lost {
                z.target = None;
                z.shot_target = None;
                z.wind = 0.;
                z.repath = 0.;
                z.via = None;
                z.plan = None;
            }
        }
    }
    pub(crate) fn expire_noise(&mut self) {
        while self.noises.front().is_some_and(|n| self.time - n.at > 1.65) {
            self.noises.pop_front();
        }
    }
    pub(crate) fn target_body(&self, target: Target) -> Vec3 {
        match target {
            Target::Player => self.player.pos + Vec3::Y * (1.18 * self.player.stance.height(&self.hero.id, 1.8) / 1.8),
            Target::Core => self.core.pos + Vec3::Y * 0.7,
            Target::Defense(id) => self.defense(id).map_or(Vec3::ZERO, Defense::center),
            Target::Ally(i) => self.allies[i].center(),
            Target::Enemy(i) => self.enemies[i].center(),
        }
    }
    pub(crate) fn target_melee(&self, target: Target) -> Option<Melee> {
        match target {
            Target::Player => melee(&self.hero.id),
            Target::Ally(_) | Target::Enemy(_) => melee(&self.bot(target).kind),
            Target::Core | Target::Defense(_) => None,
        }
    }
    pub(crate) fn target_velocity(&self, target: Target) -> Vec3 {
        match target {
            Target::Player => self.player.velocity,
            Target::Core | Target::Defense(_) => Vec3::ZERO,
            Target::Ally(i) => self.allies[i].velocity,
            Target::Enemy(i) => self.enemies[i].velocity,
        }
    }
    pub(crate) fn observer_eye(observer: &Enemy) -> Vec3 {
        observer.pos + Vec3::Y * observer.hit_height() * 0.81
    }
    pub(crate) fn target_eye(&self, target: Target) -> Option<Vec3> {
        match target {
            Target::Player => Some(self.eye()),
            Target::Ally(_) | Target::Enemy(_) => Some(Self::observer_eye(self.bot(target))),
            Target::Core | Target::Defense(_) => None,
        }
    }
    // Low cover can hide the torso while leaving both faces in sight.
    // The weapon still needs its own clear path from the muzzle.
    pub(crate) fn exposed_part(
        &self,
        target: Target,
        accepts: impl Fn(Vec3) -> bool,
    ) -> Option<Vec3> {
        let body = self.target_body(target);
        if accepts(body) {
            return Some(body);
        }
        self.target_eye(target).filter(|&head| accepts(head))
    }
    pub(crate) fn body_in_sight(&self, eye: Vec3, target: Target) -> bool {
        self.exposed_part(target, |point| {
            line_of_sight(&self.world.obstacles, eye, point)
        })
        .is_some()
    }
    pub(crate) fn sees(&self, observer: &Enemy, target: Target, range: f32) -> bool {
        if !self.target_alive(target)
            || (target == Target::Player
                && (self.hidden() || self.sheltered(self.player.pos, true)))
        {
            return false;
        }
        if let Target::Defense(id) = target {
            return self.defense(id).is_some_and(|d| {
                d.friendly != observer.ally
                    && in_view(
                        observer.pos,
                        observer.angle,
                        d.pos,
                        range.min(17.),
                    )
                    && self.defense_clear(Self::observer_eye(observer), id)
            });
        }
        if matches!(target, Target::Ally(_) | Target::Enemy(_)) {
            let bot = self.bot(target);
            if bot.hidden() || self.sheltered(bot.pos, bot.ally) {
                return false;
            }
        }
        in_view(observer.pos, observer.angle, self.target_pos(target), range)
            && self.body_in_sight(Self::observer_eye(observer), target)
    }
    /// All information in the returned awareness originated in a recent local
    /// visual contact, a localized sound or a teammate in audible range.
    pub(crate) fn perceive(&self, observer: &Enemy, foes: &[Target], range: f32) -> Awareness {
        let mut state = observer.awareness.clone();
        let eye = Self::observer_eye(observer);
        let visible = foes
            .iter()
            .copied()
            .chain(
                self.defenses
                    .iter()
                    .filter(|d| d.age >= 0.20 && d.hp > 0. && d.friendly != observer.ally)
                    .map(|d| Target::Defense(d.id)),
            )
            .filter(|&foe| self.sees(observer, foe, range))
            .min_by(|&a, &b| {
                let rate = |f| {
                    let gap = self.attack_gap(observer.pos, f);
                    let bias = match f {
                        Target::Defense(id) => match self.defense(id).unwrap().kind {
                            DefenseKind::Wall => 5.,
                            _ => {
                                let d = self.defense(id).unwrap();
                                let focus = self.defense_focus(id);
                                let pressure = match d.kind {
                                    DefenseKind::Bloom => {
                                        match d.turret.as_ref() {
                                            Some(t)
                                                if t.target == Some(observer.id)
                                                    && t.shot_age < 0.7 =>
                                            {
                                                -9.
                                            }
                                            Some(t) if t.shot_age < 0.7 => -4.,
                                            _ => 2.,
                                        }
                                    }
                                    DefenseKind::Dew | DefenseKind::Mint => {
                                        if d.pulse_age < 1.4 {
                                            -3.5
                                        } else {
                                            1.5
                                        }
                                    }
                                    DefenseKind::Thorn if gap < THORN_RADIUS => -5.5,
                                    DefenseKind::Pepper if gap < garden::PEPPER_RADIUS => -6.,
                                    DefenseKind::Bamboo if d.pulse_age < 0.9 => -4.5,
                                    DefenseKind::Icebud if gap < 6. && d.pulse_age < 1.7 => -4.,
                                    _ => 0.,
                                };
                                let crowded = focus >= 2 && state.contact != Some(f);
                                pressure + if crowded { 6. } else { 0. }
                                    - if d.hp < d.max_hp * 0.25 { 2. } else { 0. }
                            }
                        },
                        // A partner's call should not make a fighter pass
                        // up a clear swing to chase somebody out of reach.
                        _ if gap < 1.95
                            || self.mode == "escolta"
                                && melee(&observer.kind).is_some_and(|m| gap <= m.reach)
                                && self.melee_path_clear(
                                    observer.center(),
                                    f,
                                    self.target_body(f),
                                ) =>
                        {
                            -18.
                        }
                        _ => {
                            -self
                                .covering_fire(observer, f, gap)
                                .max(self.shot_opportunity(observer, f, gap))
                                - if self.partner_focus(observer, f) {
                                    7.5
                                } else {
                                    0.
                                }
                        }
                    };
                    gap + bias - if state.contact == Some(f) { 2.5 } else { 0. }
                };
                rate(a).total_cmp(&rate(b))
            });
        if let Some(victim) = visible {
            if state.contact != Some(victim) || self.time - state.seen_at > 0.45 {
                if !state.has_visual || self.time >= state.react_at {
                    state.previous = state.last_seen.map(|pos| (pos, state.seen_at));
                }
                // Fast pressure classes react faster than artillery and support.
                let delay = if observer.d.boss {
                    0.16
                } else if self.solo_team_level.is_some() || self.teams && (self.party_bots || self.partner_id.is_some()) {
                    [0.105, 0.096, 0.090][self.rival_level(observer.ally)]
                } else if self.teams {
                    match self.config.difficulty {
                        0 => 0.18,
                        1 => 0.13,
                        _ => 0.105,
                    }
                } else {
                    0.12
                };
                let pace = if role_flank(&observer.kind) {
                    -0.03
                } else if role_front(&observer.kind) && !observer.d.boss {
                    0.035
                } else {
                    0.
                };
                let variation = if self.teams { 0.075 } else { 0.12 };
                state.react_at =
                    self.time + delay + pace + hash_noise(observer.id, self.time) * variation;
            }
            state.contact = Some(victim);
            state.last_seen = Some(self.target_pos(victim));
            state.seen_at = self.time;
            state.has_visual = true;
        } else {
            state.break_sight(self.time);
        }
        // A noise retains its original position if the sound source moves away.
        // Estimated location error grows with distance and wall attenuation.
        let mut heard = None;
        let mut loudest = f32::NEG_INFINITY;
        for n in &self.noises {
            if n.friendly == observer.ally || n.at <= state.heard_at || self.time - n.at > 1.4 {
                continue;
            }
            let gap = dist(observer.pos, n.pos);
            let unobstructed = match n.defense.filter(|&id| self.defense(id).is_some()) {
                Some(id) => self.defense_clear(eye, id),
                None => line_of_sight(&self.world.obstacles, eye, n.pos + Vec3::Y),
            };
            let reach = n.radius * if unobstructed { 1. } else { 0.54 };
            if gap > reach {
                continue;
            }
            let value = (1. - gap / reach.max(0.01)) * 5. - (self.time - n.at) * 1.8;
            if value > loudest {
                let error = (1.3 + gap * 0.10) * if unobstructed { 0.56 } else { 1.45 };
                let angle = hash_noise(observer.id, n.at) * std::f32::consts::TAU;
                let estimate = flat(n.pos) + Vec3::new(angle.cos(), 0., angle.sin()) * error;
                heard = Some((
                    n.at,
                    self.nearest_open(estimate, observer.d.radius, observer.d.height),
                    n.defense.is_none() && !n.objective,
                ));
                loudest = value;
            }
        }
        // Teammates call out the last place they saw a foe, but this does
        // not grant an aiming lock on that foe to a bot behind a wall.
        let friends = if observer.ally {
            &self.allies
        } else {
            &self.enemies
        };
        for a in friends {
            if !a.valid()
                || a.id == observer.id
                || a.awareness.observed(self.time).is_none()
                || self.time - a.awareness.seen_at > 0.55
                || a.awareness.seen_at <= state.heard_at
            {
                continue;
            }
            let audible = dist(observer.pos, a.pos)
                < if line_of_sight(&self.world.obstacles, eye, a.center()) {
                    9.
                } else {
                    4.5
                };
            if !audible {
                continue;
            }
            if let Some(pos) = a.awareness.last_seen {
                let at = a.awareness.seen_at;
                if heard.as_ref().is_none_or(|(old, _, _)| at > *old) {
                    heard = Some((
                        at,
                        self.nearest_open(flat(pos), observer.d.radius, observer.d.height),
                        matches!(
                            a.awareness.contact,
                            Some(Target::Player | Target::Ally(_) | Target::Enemy(_))
                        ),
                    ));
                }
            }
        }
        if let Some((at, pos, actor)) = heard {
            state.heard_actor = actor;
            state.heard_at = at;
            state.last_heard = Some(pos);
        }
        state.forget_reached(observer.pos, self.time);
        state
    }
    pub(crate) fn nearest_open(&self, pos: Vec3, radius: f32, height: f32) -> Vec3 {
        let [x, z] = self.world.half.map(|m| m - radius - 0.1);
        let clamp = |p: Vec3| {
            self.world
                .ground_position(Vec3::new(p.x.clamp(-x, x), 0., p.z.clamp(-z, z)), radius)
        };
        let pos = clamp(pos);
        let open = |p| !self.in_base(p) && self.world.can_stand_height(p, radius, height);
        if open(pos) {
            return pos;
        }
        for gap in [0.8, 1.6, 2.5, 4., 6.] {
            for i in 0..12 {
                let a = i as f32 * std::f32::consts::TAU / 12.;
                let p = clamp(pos + Vec3::new(a.cos(), 0., a.sin()) * gap);
                if open(p) {
                    return p;
                }
            }
        }
        self.world
            .spawns
            .iter()
            .map(|&p| point(p))
            .filter(|&p| open(p))
            .min_by(|a, b| dist(pos, *a).total_cmp(&dist(pos, *b)))
            .unwrap_or(Vec3::ZERO)
    }
    pub(crate) fn hazard_at(&self, pos: Vec3, r: f32, friendly: bool) -> bool {
        self.fields
            .iter()
            .any(|f| f.threatens(friendly) && dist(f.pos, pos) < f.r + r)
    }
    /// React to the warning on the ground, never to the caster's location.
    /// Favour short, unobstructed exits, keeping momentum when possible.
    pub(crate) fn escape_field(&self, z: &Enemy) -> Option<Vec3> {
        if z.buried() {
            return None;
        }
        let boxes = &self.world.obstacles;
        let delay = z.warning_delay();
        let retreat = self.teams && z.tactic == Tactic::Retreat && z.stuck_time < 0.45;
        // Finish the last step of an outward escape before resuming the
        // objective. A field we are still inside always takes precedence.
        let mut finish = false;
        let field = self
            .fields
            .iter()
            .filter(|f| {
                if !f.threatens(z.ally) || f.max - f.life < delay {
                    return false;
                }
                let margin = dist(f.pos, z.pos) - f.r - z.d.radius;
                if margin > 0.58 || !line_of_sight(boxes, f.pos + Vec3::Y * 0.45, z.center()) {
                    return false;
                }
                if margin < 0. {
                    return true;
                }
                if retreat
                    && z.plan.is_some_and(|p| {
                        let remaining = flat(p - z.pos);
                        (0.45..1.8).contains(&remaining.length())
                            && flat(z.pos - f.pos).dot(remaining) > 0.
                    })
                {
                    finish = true;
                }
                false
            })
            .min_by(|a, b| a.life.total_cmp(&b.life));
        let p = flat(z.pos);
        let safe_exit = |goal: Vec3| {
            !self.hazard_at(goal, z.d.radius, z.ally)
                && !self.in_base(goal)
                && self
                    .world
                    .can_stand_height(goal, z.d.radius + 0.03, z.d.height)
                && if self.world.walkable.is_empty() {
                    clear_path_body(boxes, p, goal, z.d.radius - 0.01, 0., z.d.height)
                } else {
                    self.world.walk_segment(z.pos, goal, z.d.radius, z.d.height)
                }
        };
        let Some(field) = field else {
            return z.plan.filter(|&goal| finish && safe_exit(goal));
        };
        let center = flat(field.pos);
        let outward = p - center;
        let moving = flat(z.velocity).normalize_or_zero();
        let angle = if outward.length_squared() > 0.12 {
            outward.z.atan2(outward.x)
        } else if moving.length_squared() > 0.5 {
            moving.z.atan2(moving.x)
        } else {
            z.phase
        };
        let mut best = None;
        let mut score = f32::INFINITY;
        let exit_r = field.r + z.d.radius + 1.05;
        let exit_cost =
            |goal: Vec3| dist(goal, p) - 0.8 * moving.dot((goal - p).normalize_or_zero());
        for i in 0..16 {
            let theta = angle + (i as f32) * std::f32::consts::TAU / 16.;
            let dir = Vec3::new(theta.cos(), 0., theta.sin());
            let goal = self
                .world
                .ground_position(center + dir * exit_r, z.d.radius);
            let cost = exit_cost(goal);
            if cost < score && safe_exit(goal) {
                score = cost;
                best = Some(goal);
            }
        }
        // An overlapping warning may change the best point on the ring.
        // Finish the ongoing escape when it remains safe and comparably
        // short; give way immediately if a new danger obstructs its end.
        if retreat {
            if let Some(old) = z
                .plan
                .filter(|&p| dist(z.pos, p) > 0.45 && exit_cost(p) <= score + 0.8 && safe_exit(p))
            {
                return Some(old);
            }
        }
        best.or_else(|| self.break_line(z, center))
    }

    /// If the street graph leads inside a warning, try the other side
    /// of the corner on the next decision. Check both legs before leaving
    /// the safe edge. Never change the cart assignment to chase a detour.
    pub(crate) fn escort_approach(&self, z: &Enemy, tactic: Tactic, via: Vec3, goal: Vec3) -> Vec3 {
        if self.mode != "escolta"
            || !matches!(tactic, Tactic::Capture | Tactic::Defend)
            || z.buried()
            || z.evading(self.time)
            || dist(z.pos, via) > 4.5
        {
            return via;
        }
        let r = z.d.radius;
        let delay = z.warning_delay();
        let Some(field) = self.fields.iter().find(|f| {
            f.threatens(z.ally)
                && f.max - f.life >= delay
                && dist(via, f.pos) < f.r + r + 0.12
                && dist(z.pos, f.pos) >= f.r + r
                && dist(goal, f.pos) > f.r + r + 0.65
                && line_of_sight(&self.world.obstacles, f.pos + Vec3::Y * 0.45, z.center())
        }) else {
            return via;
        };
        let rooms = self.route_rooms(r);
        let clear = |a: Vec3, b: Vec3| {
            let line = flat(b - a);
            !self
                .fields
                .iter()
                .filter(|f| f.threatens(z.ally) && f.max - f.life >= delay)
                .any(|f| {
                    let t = (flat(f.pos - a).dot(line) / line.length_squared().max(0.001))
                        .clamp(0., 1.);
                    let closest = a.lerp(b, t);
                    dist(closest, f.pos) < f.r + r
                        && line_of_sight(
                            &self.world.obstacles,
                            f.pos + Vec3::Y * 0.45,
                            closest + Vec3::Y * z.d.height * 0.65,
                        )
                })
                && rooms
                    .as_ref()
                    .is_none_or(|walls| clear_path_body(walls, a, b, r, 0., z.d.height))
                && self.world.walk_segment(a, b, r, z.d.height)
        };
        let away = flat(z.pos - field.pos).normalize_or_zero();
        let side = Vec3::new(away.z, 0., -away.x);
        let lateral = side * side.dot(goal - z.pos).signum();
        for distance in [2.25, 3.6, 4.8] {
            for offset in [0., 1.25, -1.25] {
                let spot = self
                    .world
                    .ground_position(z.pos + away * distance + lateral * offset, r);
                if self.world.can_stand_height(spot, r, z.d.height)
                    && clear(z.pos, spot)
                    && clear(spot, goal)
                {
                    return spot;
                }
            }
        }
        via
    }

    // Only dodge a round if there is time to clear its edge. Keep aiming
    // and keep the current order, even when several rounds land in a row.
    fn dodge_round(&self, z: &Enemy, desired: Vec3) -> Option<Vec3> {
        let round = self
            .fields
            .iter()
            .filter(|f| {
                (f.primary_barrel() || f.kind == "acid" && f.reaches_floor(z.pos))
                    && f.bot_side.unwrap_or(true) != z.ally
                    && f.life > 0.
                    && f.max - f.life >= z.warning_delay()
                    && f.pos
                        .distance(z.pos + Vec3::Y * (f.pos.y - z.pos.y).clamp(0., z.d.height))
                        <= f.r + z.d.radius
            })
            .min_by(|a, b| a.life.total_cmp(&b.life))?;
        let away = flat(z.pos - round.pos);
        let step = round.r + z.d.radius + 0.08 - away.length();
        let pace = if z.slow > 0. { 0.25 } else { 0.5 };
        if step > round.life * z.d.speed * z.travel_pace() * pace
            || !self.between(round.pos, z.center())
        {
            return None;
        }
        let dir = away.try_normalize()?;
        // Never reverse a push for each puddle laid down by a rapid weapon.
        let acid = round.kind == "acid";
        if acid && dir.dot(desired) < -0.25 {
            return None;
        }
        let goal = self.world.ground_position(z.pos + dir * step, z.d.radius);
        let risk = if acid {
            round.damage * round.life
        } else {
            round.damage
        };
        if z.hp > risk {
            if self.mode == "escolta" && self.last_escort(z) && !self.at_cart(goal, z.d.height) {
                return None;
            }
            if self.mode == "dominio"
                && self.last_on_objective(z)
                && !self
                    .mission
                    .zones
                    .iter()
                    .any(|p| self.at_zone(goal, z.d.height, p.pos))
            {
                return None;
            }
        }
        (!self.in_base(goal)
            && !self.hazard_at(goal, z.d.radius, z.ally)
            && self.world.walk_segment(z.pos, goal, z.d.radius, z.d.height))
        .then_some(dir)
    }

    /// Reserve a short sidestep when allies cannot pass each other.
    /// A ground warning remains dangerous after its first evasion. Follow
    /// the outside of the field when the intended route would lead back in.
    /// If the destination itself is covered, approach its safe edge instead.
    pub(crate) fn adjust_team_step(&self, z: &mut Enemy, desired: Vec3, goal: Vec3) -> Vec3 {
        if !z.buried() && z.motion.jump.is_none() && z.tactic != Tactic::Retreat {
            if let Some(dir) = self.dodge_round(z, desired) {
                return dir;
            }
        }
        let effort = desired.length();
        if effort < 0.01 || z.buried() || z.motion.jump.is_some() {
            return desired;
        }
        let direction = desired / effort;
        let velocity = flat(z.velocity);
        // Leave enough room for the feet to brake or turn before the warning
        // boundary, including when an objective is approached at a sprint.
        let look = 1.10 + velocity.dot(direction).max(0.) * 0.27;
        let delay = z.warning_delay();
        let boxes = &self.world.obstacles;
        let previous_pass = z.motion.passing.take();
        let safe = |p: Vec3, stepping: bool| {
            !self.in_base(p)
                && !self.fields.iter().any(|f| {
                    f.threatens(z.ally)
                        && dist(p, f.pos) < f.r + z.d.radius
                        && line_of_sight(
                            boxes,
                            f.pos + Vec3::Y * 0.45,
                            p + Vec3::Y * z.d.height * 0.65,
                        )
                        // A second warning can block the direct escape.
                        // Accept intermediate steps strictly outward through
                        // an existing field, never a new exposure or a stop.
                        && !(stepping
                            && z.tactic == Tactic::Retreat
                            && flat(p - z.pos).dot(flat(z.pos - f.pos)) > 0.
                            && line_of_sight(boxes, f.pos + Vec3::Y * 0.45, z.center()))
                })
        };
        let fits = |dir: Vec3| {
            // Preview the real collision step. A diagonal toward a wall
            // can still slide safely along its face around the warning.
            let mut p = z.pos;
            if z.grounded() {
                self.world
                    .move_ground_body(&mut p, dir * 0.55, z.d.radius, z.d.height);
            } else {
                self.world
                    .move_body_height(&mut p, dir * 0.55, z.d.radius, z.pos.y, z.d.height);
            }
            flat(p - z.pos).dot(dir) >= dir.length_squared() * 0.18
                && safe(z.pos.lerp(p, 0.5), true)
                && safe(p, true)
        };
        let mates = if z.ally { &self.allies } else { &self.enemies };
        // An escape takes precedence over the stable ID tie-break.
        let escaping =
            |a: &Enemy| a.evading(self.time) || a.tactic == Tactic::Retreat || a.moving_to_cover();
        let can_yield = z.via.is_some() && !escaping(z);
        let open_spot = |spot| {
            safe(spot, false)
                && self.world.walk_segment(z.pos, spot, z.d.radius, z.d.height)
                && mates.iter().all(|a| {
                    !a.valid()
                        || a.id == z.id
                        || !z.overlaps_height(a)
                        || dist(a.pos, spot) >= a.d.radius + z.d.radius
                })
        };
        // Finish the lateral step before the next path waypoint can reverse it.
        // A new order, a second hazard or a departing ally cancels the wait.
        if let Some(pass) = previous_pass {
            let delta = flat(pass.spot - z.pos);
            let keep = self.time < pass.until
                && pass.field.map_or(can_yield, |id| {
                    self.fields.iter().any(|f| {
                        f.id == id
                            && f.threatens(z.ally)
                            && dist(goal, f.pos) <= f.r + z.d.radius + 0.65
                    })
                })
                && mates.iter().any(|a| {
                    a.id == pass.mate
                        && a.valid()
                        && dist(a.pos, z.pos) < a.d.radius + z.d.radius + 1.2
                })
                && safe(z.pos, false)
                && safe(pass.spot, false)
                && fits(delta.clamp_length_max(1.));
            if keep {
                z.motion.passing = Some(pass);
                return (delta * 1.7).clamp_length_max(effort);
            }
        }
        let warning = self
            .fields
            .iter()
            .filter(|f| {
                let outward = flat(z.pos - f.pos);
                let reach = f.r + z.d.radius;
                let advance = -outward.dot(direction);
                let projected = z.pos + direction * advance.min(look);
                f.threatens(z.ally)
                    && f.max - f.life >= delay
                    && outward.length() >= reach
                    && advance > 0.
                    // A route passing beside the warning already clears it.
                    // Reserve braking room only when the path would enter.
                    && (outward + direction * advance).length() < reach + 0.12
                    && (outward + direction * advance.min(look)).length() < reach + 0.55
                    && line_of_sight(boxes, f.pos + Vec3::Y * 0.45, z.center())
                    && line_of_sight(boxes, f.pos + Vec3::Y * 0.45, projected + Vec3::Y * z.d.height * 0.65)
            })
            .min_by(|a, b| {
                (dist(a.pos, z.pos) - a.r).total_cmp(&(dist(b.pos, z.pos) - b.r))
            });
        let Some(field) = warning else {
            // In a doorway both side steps can be blocked. Only one ally
            // gives way, backing diagonally into a clear pocket. The stable
            // ID tie-break prevents two teammates yielding in lockstep.
            if !can_yield || z.stuck_time < 0.28 || velocity.length() > 0.6 || !safe(z.pos, false) {
                return desired;
            }
            for mate in mates {
                let offset = flat(mate.pos - z.pos);
                let width = mate.d.radius + z.d.radius;
                if mate.id == z.id
                    || (mate.id > z.id && !escaping(mate))
                    || !mate.valid()
                    || !z.overlaps_height(mate)
                    || flat(mate.velocity).length() > 0.85
                    || offset.length() > width + 0.35
                    || offset.dot(direction) < width * 0.7
                    || !mate
                        .via
                        .or(mate.plan)
                        .is_some_and(|p| flat(p - mate.pos).dot(offset) < -0.15)
                {
                    continue;
                }
                let side = Vec3::new(direction.z, 0., -direction.x);
                for back in [0.42, 1.05, 1.75] {
                    for lane in [side, -side] {
                        let delta = lane * (width + 0.32) - direction * back;
                        let step = delta.normalize();
                        let spot = z.pos + delta;
                        if offset.dot(step) <= 0.
                            && fits(step)
                            && safe(z.pos + delta * 0.5, false)
                            && open_spot(spot)
                        {
                            z.motion.passing = Some(Passing {
                                field: None,
                                mate: mate.id,
                                spot,
                                until: self.time + 1.1,
                            });
                            return step * effort;
                        }
                    }
                }
            }
            return desired;
        };
        let outward = flat(z.pos - field.pos);
        let distance = outward.length();
        let away = outward / distance;
        let safe_radius = field.r + z.d.radius + 0.65;
        // A teammate leaving the field needs the last step of their exit.
        // The outer bot yields along the perimeter, keeping its aim free.
        let side = Vec3::new(away.z, 0., -away.x);
        // A moving cart can be safe while its approach is covered by an
        // active field. Do not alternate between a blocked shortcut to the
        // cart and the dangerous waypoint. Keep an open detour available.
        let blocked_corner = self.mode == "escolta"
            && matches!(z.tactic, Tactic::Capture | Tactic::Defend)
            && z.via.is_some_and(|p| {
                if dist(p, field.pos) > safe_radius
                    || !line_of_sight(
                        boxes,
                        field.pos + Vec3::Y * 0.45,
                        p + Vec3::Y * z.d.height * 0.65,
                    )
                {
                    return false;
                }
                let tangent = if side.dot(goal - z.pos) >= 0. {
                    side
                } else {
                    -side
                };
                let step = self
                    .world
                    .ground_position(z.pos + tangent * 1.3, z.d.radius);
                !self.world.walk_segment(z.pos, step, z.d.radius, z.d.height)
            });
        let covered_goal = dist(goal, field.pos) <= safe_radius || blocked_corner;
        if covered_goal {
            for mate in mates {
                if mate.id == z.id || !mate.valid() || !z.overlaps_height(mate) {
                    continue;
                }
                let offset = flat(mate.pos - z.pos);
                let width = mate.d.radius + z.d.radius;
                if offset.length_squared() > (width + 0.52).powi(2)
                    || offset.dot(direction) < 0.45
                    || offset.dot(away) > -0.22
                    || dist(mate.pos, field.pos) > field.r + mate.d.radius + 0.77
                    || !line_of_sight(boxes, field.pos + Vec3::Y * 0.45, mate.center())
                {
                    continue;
                }
                let turn = if side.dot(offset - velocity * 0.18) > 0. {
                    -side
                } else {
                    side
                };
                for lane in [turn, -turn, away] {
                    let step = (lane + away * 0.28).normalize();
                    let spot = z.pos + step * (width + 0.34 + offset.dot(lane)).clamp(0.54, 1.14);
                    if offset.dot(step) <= 0.05 && fits(step) && open_spot(spot) {
                        z.motion.passing = Some(Passing {
                            field: Some(field.id),
                            mate: mate.id,
                            spot,
                            until: self.time + 1.55,
                        });
                        return step * effort;
                    }
                }
            }
            // A flag or a rival can be behind persistent damage. Stop at
            // the perimeter and keep the usual aiming/attack decisions.
            let room = distance - safe_radius;
            let radial = if room.abs() <= 0.15 {
                Vec3::ZERO
            } else {
                -away * (room / look).clamp(-0.5, 1.) * effort
            };
            let forward = if blocked_corner {
                (flat(z.via.unwrap_or(goal) - z.pos) * 0.60).clamp_length_max(effort)
            } else {
                desired
            };
            let approach = radial + forward - away * forward.dot(away);
            if fits(approach) {
                return approach.clamp_length_max(effort);
            }
            if fits(radial) {
                return radial;
            }
        }
        let goal_dir = flat(goal - z.pos).normalize_or_zero();
        let momentum = velocity.normalize_or_zero();
        let preferred = if z.phase.sin() >= 0. { 1. } else { -1. };
        let radial = ((safe_radius - distance) * 0.72).clamp(-0.48, 0.85);
        // A wall or a crate can obstruct the immediate tangent. Try
        // wider outward approaches to the same side of the warning.
        let mut best = None;
        let mut score = f32::NEG_INFINITY;
        for sign in [1., -1.] {
            let tangent = side * sign;
            for offset in [radial, 0.75, 1.5] {
                let step = (tangent + away * offset).normalize();
                let value = tangent.dot(goal_dir + momentum * 0.65) + 0.12 * preferred * sign
                    - (offset - radial).abs() * 0.4;
                if value > score && fits(step) {
                    score = value;
                    best = Some(step * effort);
                }
            }
        }
        best.unwrap_or(Vec3::ZERO)
    }

    pub(crate) fn patrol(&mut self, z: &Enemy, preferred: Vec3) -> Vec3 {
        let mut points = Vec::new();
        points.extend(self.world.spawns.iter().map(|&p| point(p)));
        points.extend(self.world.zones.iter().map(|&p| point(p)));
        points.extend(
            self.world
                .rooms
                .iter()
                .flat_map(|room| room.entries.iter().map(|&p| point(p))),
        );
        points.extend([
            Vec3::ZERO,
            Vec3::new(8., 0., -4.),
            Vec3::new(-8., 0., 4.),
            Vec3::new(0., 0., 12.),
            Vec3::new(0., 0., -12.),
        ]);
        let mut best = None;
        let mut score = f32::NEG_INFINITY;
        for p in points {
            let p = self.world.ground_position(p, z.d.radius);
            let d = dist(z.pos, p);
            if d < 4.
                || self.world.bases.as_ref().is_some_and(|rooms| {
                    rooms.iter().any(|r| {
                        (p.x - r.x).abs() < r.w * 0.5 + 3. && (p.z - r.z).abs() < r.d * 0.5 + 3.
                    })
                })
                || !self
                    .world
                    .can_stand_height(p, z.d.radius + 0.05, z.d.height)
                || self.hazard_at(p, z.d.radius, z.ally)
            {
                continue;
            }
            if z.patrol_goal.is_some_and(|old| dist(old, p) < 2.) {
                continue;
            }
            let value = 4. - (d - 10.).abs() * 0.2 - dist(preferred, p) * 0.18 + self.rand() * 2.8
                - if if self.world.walkable.is_empty() {
                    clear_path_body(
                        &self.world.obstacles,
                        z.pos,
                        p,
                        z.d.radius - 0.02,
                        0.,
                        z.d.height,
                    )
                } else {
                    self.world.walk_segment(z.pos, p, z.d.radius, z.d.height)
                } {
                    0.
                } else {
                    0.8
                };
            if value > score {
                best = Some(p);
                score = value
            }
        }
        best.unwrap_or_else(|| self.nearest_open(preferred, z.d.radius, z.d.height))
    }
    pub(crate) fn healing_goal(&self, z: &Enemy, threat: Vec3) -> Option<Vec3> {
        self.pickups
            .iter()
            .filter(|p| {
                p.cool <= 0.
                    && !self.in_base(p.pos)
                    && z.pos.distance(p.pos) < 16.
                    && dist(threat, p.pos) > 4.
                    && !self.hazard_at(p.pos, z.d.radius, z.ally)
            })
            .min_by(|a, b| {
                let rate = |p: &Pickup| {
                    z.pos.distance(p.pos) - 0.35 * dist(threat, p.pos)
                        + if line_of_sight(
                            &self.world.obstacles,
                            threat + Vec3::Y * 1.3,
                            p.pos + Vec3::Y,
                        ) {
                            5.
                        } else {
                            0.
                        }
                };
                rate(a).total_cmp(&rate(b))
            })
            .map(|p| p.pos)
    }
    fn nearby_cover_points(&self, z: &Enemy, points: &mut Vec<Vec3>) {
        let r = z.d.radius;
        for o in &self.world.obstacles {
            if o.base > 0.
                || o.h < 0.8
                || dist(z.pos, Vec3::new(o.x, 0., o.z)) > 11. + o.w.max(o.d) * 0.5
            {
                continue;
            }
            for x in [-1., 0., 1.] {
                for y in [-1., 0., 1.] {
                    if x == 0. && y == 0. {
                        continue;
                    }
                    points.push(Vec3::new(
                        o.x + x * (o.w * 0.5 + r + 0.23),
                        0.,
                        o.z + y * (o.d * 0.5 + r + 0.23),
                    ));
                }
            }
        }
    }
    /// Approach a visible opponent whose weapons can reach us before ours
    /// can reach them. Use a nearby protected position or a forward side
    /// route; a lone opponent with no ranged advantage needs no such detour.
    pub(crate) fn prepare_team_approach(
        &self,
        z: &Enemy,
        foe: Vec3,
        candidates: &[Target],
    ) -> Option<Vec3> {
        let gap = dist(z.pos, foe);
        if gap <= z.d.range + 1. || gap < 8. {
            return None;
        }
        let threats: Vec<_> = candidates
            .iter()
            .copied()
            .filter(|&t| self.sees(z, t, COMBAT_VISION_RANGE))
            .map(|t| {
                let reach = match t {
                    Target::Player => {
                        ballistics::range(ballistics::profile(&self.hero.id, self.player.alternate))
                            .far
                    }
                    Target::Ally(_) | Target::Enemy(_) => self.bot(t).d.range,
                    _ => 0.,
                };
                (
                    self.target_pos(t),
                    self.target_body(t) + Vec3::Y * 0.2,
                    reach,
                )
            })
            .collect();
        let boxes = &self.world.obstacles;
        let exposure = |p: Vec3| {
            threats
                .iter()
                .filter(|&&(at, eye, reach)| {
                    dist(at, p) < reach + 1.5
                        && line_of_sight(boxes, eye, p + Vec3::Y * z.d.height * 0.65)
                })
                .count()
        };
        let exposed = exposure(z.pos);
        if exposed == 0 && threats.len() < 2 {
            return None;
        }
        let cautious = z.hp < z.hp_max * 0.55 || exposed > 1;
        let forward = flat(foe - z.pos).normalize_or_zero();
        let side = Vec3::new(forward.z, 0., -forward.x);
        let mut points = Vec::new();
        let old = z.plan.filter(|_| {
            z.tactic == Tactic::Flank && z.tactic_until > self.time && z.stuck_time < 0.45
        });
        points.extend(old);
        for length in [3.2, 5.5, 8.] {
            for sign in [1., -1.] {
                points.push(z.pos + (forward + side * sign * 0.7).normalize() * length);
                points.push(z.pos + (forward * 0.45 + side * sign).normalize() * length);
            }
        }
        self.nearby_cover_points(z, &mut points);
        let mates = if z.ally { &self.allies } else { &self.enemies };
        let mut best = None;
        let mut best_score = f32::NEG_INFINITY;
        for p in points {
            let p = self.world.ground_position(p, z.d.radius);
            let travel = dist(z.pos, p);
            let reach = dist(p, foe);
            let progress = gap - reach;
            if !(1.1..=9.).contains(&travel)
                || reach < z.d.range * 0.67
                || progress < -0.8
                || self.in_base(p)
                || self.hazard_at(p, z.d.radius, z.ally)
                || !self
                    .world
                    .can_stand_height(p, z.d.radius + 0.03, z.d.height)
                || !self.world.walk_segment(z.pos, p, z.d.radius, z.d.height)
            {
                continue;
            }
            let danger = exposure(p);
            let shelter = danger < exposed;
            let lateral = flat(p - z.pos).dot(side).abs();
            // Closing the gap stays the default. Only a real shelter for
            // an underdog justifies trading a little forward progress.
            if progress < 0.8 && !(cautious && shelter) || !shelter && lateral < 1.25 {
                continue;
            }
            if old.is_some_and(|old| dist(p, old) < 0.25) && danger <= exposed {
                return Some(p);
            }
            let density = mates
                .iter()
                .filter(|a| a.id != z.id && a.valid() && dist(p, a.pos) < 2.)
                .count() as f32;
            let score = progress * 0.65 - danger as f32 * if cautious { 4.5 } else { 3.1 }
                + if shelter { 2.8 } else { 0. }
                + lateral.min(5.) * 0.38
                - travel * 0.20
                - density * 1.3;
            if score > best_score {
                best_score = score;
                best = Some(p);
            }
        }
        best
    }

    /// Find a usable piece of cover or a different firing lane. Sample
    /// positions near obstacle corners, on either flank and around the bot.
    pub(crate) fn tactical_position(
        &self,
        z: &Enemy,
        threat: Vec3,
        tactic: Tactic,
    ) -> Option<Vec3> {
        let retreat = matches!(tactic, Tactic::Retreat | Tactic::Cover);
        let flank = tactic == Tactic::Flank;
        let r = z.d.radius;
        let mut points = Vec::with_capacity(64);
        let away = flat(z.pos - threat).normalize_or_zero();
        let side = Vec3::new(away.z, 0., -away.x);
        for d in [2.3, 4.5, 7.5] {
            points.extend([
                flat(z.pos) + away * d,
                flat(z.pos) + side * d,
                flat(z.pos) - side * d,
                flat(z.pos) + (away + side).normalize_or_zero() * d,
                flat(z.pos) + (away - side).normalize_or_zero() * d,
            ]);
        }
        self.nearby_cover_points(z, &mut points);
        // A broad landing on a raised firing position is a useful flank,
        // provided it sees the current threat. Do not nominate narrow treads
        // or send the melee fighters away from their intended approach.
        if !retreat && (z.hero.is_none() || melee(&z.kind).is_none()) {
            for &i in &self.world.walkable {
                if let Some(o) = self.world.obstacles.get(i) {
                    if o.firing_platform() {
                        points.push(Vec3::new(o.x, o.h, o.z));
                    }
                }
            }
        }
        // When several shelters block the immediate pursuer, prefer one
        // that is not exposed to another repeatedly occupied firing lane.
        let crossfire = if retreat {
            self.crossfire_lane(z, threat)
        } else {
            None
        };
        let friends = if z.ally { &self.allies } else { &self.enemies };
        // Compare firing angles only after both shooters have reacted to
        // the same contact. The target still comes from our own perception.
        let contact = z
            .awareness
            .contact
            .filter(|_| z.awareness.observed(self.time) == Some(threat));
        let covering = if self.teams
            && flank
            && melee(&z.kind).is_none()
            && self.time - z.awareness.seen_at <= 0.45
        {
            contact.and_then(|foe| {
                friends
                    .iter()
                    .find(|a| {
                        a.id != z.id
                            && a.valid()
                            && melee(&a.kind).is_none()
                            && a.awareness.contact == Some(foe)
                            && self.time - a.awareness.seen_at <= 0.45
                            && a.awareness
                                .observed(self.time)
                                .is_some_and(|p| dist(p, threat) < 1.2)
                            && self.team_engagement_lane(a, foe)
                    })
                    .map(|a| flat(a.pos - threat).normalize_or_zero())
            })
        } else {
            None
        };
        let threat_eye = contact
            .and_then(|t| self.target_eye(t))
            .unwrap_or(threat + Vec3::Y * 1.6);
        let our_height = Self::observer_eye(z).y - z.pos.y;
        let mut best = None;
        let mut highest = f32::NEG_INFINITY;
        for p in points {
            let p = self.world.ground_position(p, r);
            let travel = dist(z.pos, p);
            let gap = dist(threat, p);
            if !(1.1..=12.).contains(&travel)
                || gap < 2.3
                || !retreat && gap > z.d.range.max(5.) * 1.12
                || self.in_base(p)
                || !self.world.can_stand_height(p, r + 0.045, z.d.height)
                || self.hazard_at(p, r, z.ally)
            {
                continue;
            }
            let direct = if self.world.walkable.is_empty() {
                clear_path_body(
                    &self.world.obstacles,
                    z.pos,
                    p,
                    path_radius(r),
                    0.,
                    z.d.height,
                )
            } else {
                self.world.walk_segment(z.pos, p, r, z.d.height)
            };
            let vis = line_of_sight(&self.world.obstacles, p + Vec3::Y * our_height, threat_eye);
            if retreat && vis || !retreat && !vis {
                continue;
            }
            let nearby_cover = [
                Vec3::new(1.5, 0., 0.),
                Vec3::new(-1.5, 0., 0.),
                Vec3::new(0., 0., 1.5),
                Vec3::new(0., 0., -1.5),
            ]
            .iter()
            .any(|&step| {
                let q = self.world.ground_position(p + step, r);
                self.world.can_stand_height(q, r, z.d.height)
                    && !line_of_sight(&self.world.obstacles, q + Vec3::Y * our_height, threat_eye)
            });
            let density = friends
                .iter()
                .filter(|a| {
                    a.id != z.id
                        && a.hp > 0.
                        && (dist(a.pos, p) < 2. || a.plan.is_some_and(|goal| dist(goal, p) < 1.9))
                })
                .count() as f32;
            let direction = flat(p - threat).normalize_or_zero();
            let angle = direction.dot(away);
            let score = if retreat {
                gap.min(16.) * 0.24 + if nearby_cover { 0.4 } else { 0. }
            } else {
                -(gap - z.d.range * 0.70).abs() * 0.30
                    + if nearby_cover { 1.8 } else { 0. }
                    + if flank {
                        (1. - angle) * 4. - covering.map_or(0., |v| 2.25 * v.dot(direction).max(0.))
                    } else {
                        (1. - angle) * 0.6
                    }
            } - travel * 0.27
                - if direct { 0. } else { 2.2 }
                - density * 2.;
            let score = if score > highest
                && crossfire.is_some_and(|q| {
                    line_of_sight(
                        &self.world.obstacles,
                        p + Vec3::Y * our_height,
                        q + Vec3::Y * 1.25,
                    )
                }) {
                score - 1.7
            } else {
                score
            };
            if score > highest {
                highest = score;
                best = Some(p)
            }
        }
        best
    }
    pub(crate) fn spawn_candidates(&self, base: &[Vec3], radius: f32, height: f32) -> Vec<Vec3> {
        let mut candidates = Vec::new();
        for &p in base {
            for delta in [
                Vec3::ZERO,
                Vec3::X * 1.3,
                -Vec3::X * 1.3,
                Vec3::Z * 1.3,
                -Vec3::Z * 1.3,
            ] {
                let q = flat(p + delta);
                if self.world.can_stand_height(q, radius + 0.10, height)
                    && !candidates.iter().any(|&a| dist(a, q) < 0.75)
                {
                    candidates.push(q)
                }
            }
        }
        if candidates.is_empty() {
            for z in [-20., -14., -8., 0., 8., 14., 20.] {
                for x in [-20., -14., -8., 0., 8., 14., 20.] {
                    let p = Vec3::new(x, 0., z);
                    if self.world.can_stand_height(p, radius + 0.10, height) {
                        candidates.push(p)
                    }
                }
            }
        }
        candidates
    }
    pub(crate) fn spawn_penalty(&self, pos: Vec3, friendly: bool, radius: f32, height: f32) -> f32 {
        let mut penalty = 0.;
        let (friends, foes) = if friendly {
            (&self.allies, &self.enemies)
        } else {
            (&self.enemies, &self.allies)
        };
        let body = pos + Vec3::Y * height * 0.69;
        for a in friends {
            if a.hp <= 0. {
                continue;
            }
            let gap = dist(a.pos, pos);
            if gap < a.d.radius + radius + 0.35 {
                penalty += 80.
            } else if gap < 3.5 {
                penalty += (3.5 - gap) * 3.
            }
        }
        for a in foes {
            if a.hp <= 0. {
                continue;
            }
            let gap = dist(a.pos, pos);
            if gap < 10. {
                penalty += (10. - gap) * 3.3;
            }
            if line_of_sight(&self.world.obstacles, Self::observer_eye(a), body) {
                penalty += if gap < 16. { 15. } else { 6. };
            }
        }
        let player_gap = dist(self.player.pos, pos);
        if self.player.hp > 0. {
            if friendly {
                if player_gap < 2.5 {
                    penalty += 25.;
                }
            } else {
                if player_gap < 9. {
                    penalty += (9. - player_gap) * 5.0;
                }
                if line_of_sight(&self.world.obstacles, self.eye(), body) {
                    let facing = flat(pos - self.player.pos)
                        .normalize_or_zero()
                        .dot(flat(self.forward()).normalize_or_zero());
                    penalty += if facing > 0.3 { 22. } else { 9. };
                    if player_gap < 15. {
                        penalty += 7.;
                    }
                }
            }
        }
        if self.hazard_at(pos, radius, friendly) {
            penalty += 55.
        }
        for record in &self.spawn_history {
            if record.friendly == friendly && self.time - record.at < 35. {
                let d = dist(record.pos, pos);
                if d < 4. {
                    penalty += (4. - d) * 2.2 * (1. - (self.time - record.at) / 40.);
                }
            }
        }
        penalty
    }
    pub(crate) fn remember_spawn(&mut self, pos: Vec3, friendly: bool) {
        self.spawn_history.push_back(SpawnRecord {
            pos,
            at: self.time,
            friendly,
        });
        while self.spawn_history.len() > 18 {
            self.spawn_history.pop_front();
        }
    }
}
