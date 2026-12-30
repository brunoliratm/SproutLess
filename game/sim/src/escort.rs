//! Escolta is a pair of attacks on the same route. Team membership and
//! match statistics survive the change of ends. Combat state does not.
use super::*;

mod tactics;
#[cfg(test)]
mod tests;
pub const ESCORT_RADIUS: f32 = 3.65;
pub(crate) const ROUTE_CLEARANCE: f32 = 1.30;
const ROUND_TIME: f32 = 85.;
const BONUS: f32 = 20.;
const GRACE: f32 = 2.5;
const MAX_EXTRA: f32 = 30.;
const SURGE_DELIVERY: f32 = 60.;
const SURGE_HOLD_PER_SECOND: f32 = 0.75;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Delivery {
    pub meters: f32,
    pub seconds: f32,
    pub complete: bool,
}
impl Delivery {
    // Compare the exact units printed on the results screen. In particular,
    // don't decide a close round on a millimetre the players can't see.
    fn decimeters(self) -> u32 {
        (self.meters * 10.).round() as u32
    }
    fn centiseconds(self) -> u32 {
        (self.seconds * 100.).round() as u32
    }
    pub fn label(self) -> String {
        if self.complete {
            let t = self.centiseconds();
            format!("{},{:02} s", t / 100, t % 100)
        } else {
            let d = self.decimeters();
            format!("{},{} m", d / 10, d % 10)
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Cart {
    pub start: Vec3,
    pub pos: Vec3,
    pub angle: f32,
    pub travel: f32,
    pub total: f32,
    pub index: usize,
    pub path: Vec<Waypoint>,
    pub progress: f32,
    pub first: Option<Delivery>,
    pub attacking: bool,
    pub countdown: f32,
    pub attackers: usize,
    pub defenders: usize,
    pub elapsed: f32,
    pub extra: f32,
    pub grace: f32,
}

impl Route {
    pub fn preview_cart(&self) -> Cart {
        Cart::new(self, true, None)
    }

    pub fn meters(&self) -> f32 {
        let mut previous = point(self.start);
        let mut length = 0_f64;
        for &at in self.legs.iter().flatten() {
            let next = point(at);
            length += f64::from(dist(previous, next));
            previous = next;
        }
        length as f32
    }
}

impl Cart {
    pub const PUSH_LIMIT: usize = 2;

    /// Count every participant for contests and credit. Only the first
    /// two contribute to the speed shown on the HUD.
    pub fn pushers(&self) -> usize {
        self.attackers.min(Self::PUSH_LIMIT)
    }

    pub(crate) fn new(route: &Route, attacking: bool, first: Option<Delivery>) -> Self {
        let mut points = vec![(point(route.start), true)];
        for leg in &route.legs {
            for (i, &v) in leg.iter().enumerate() {
                points.push((point(v), i + 1 == leg.len()));
            }
        }
        if first.is_some() {
            points.reverse();
        }
        let start = points[0].0;
        let mut c = Self {
            start,
            pos: start,
            attacking,
            first,
            countdown: if first.is_some() { 6. } else { 4. },
            grace: GRACE,
            ..Default::default()
        };
        // Sum segment lengths before rounding to game units. Reversing the
        // same rail must give both teams exactly the same finish distance.
        let (mut last, mut stop, mut meters) = (start, 0, 0.0_f64);
        for &(pos, is_stop) in &points[1..] {
            meters += f64::from(dist(last, pos));
            c.path.push(Waypoint {
                pos,
                meters: meters as f32,
                checkpoint: is_stop.then_some(stop),
            });
            stop += usize::from(is_stop);
            last = pos;
        }
        c.total = meters as f32;
        let delta = c.rail_at(0.54) - c.rail_at(-0.54);
        c.angle = delta.x.atan2(delta.z);
        c
    }
    // Preserve the compact pace. Extra rail includes both travel and time
    // for one more fight at each stop. Round the clocks to five seconds.
    pub fn opening_time(&self) -> f32 {
        ROUND_TIME + ((self.total - 80.).max(0.) / 8.).round() * 5.
    }

    pub fn stop_bonus(&self) -> f32 {
        BONUS + ((self.total - 80.).max(0.) / 16.).round() * 5.
    }

    // Both attacks, including countdowns, result beats and overtime. Used
    // by the full-match pilot to distinguish a broken clock from a long run.
    pub fn match_budget(&self) -> u32 {
        let half = self.opening_time() + 2. * self.stop_bonus() + MAX_EXTRA + RESULT_TIME;
        (2. * half + 14.).ceil() as u32
    }

    pub fn extra_fraction(&self) -> f32 {
        (self.grace / GRACE)
            .min(1. - self.extra / MAX_EXTRA)
            .clamp(0., 1.)
    }
    pub fn instruction(&self) -> &'static str {
        if self.attacking {
            "Escolte o carrinho"
        } else {
            "Impeça a entrega"
        }
    }
    pub fn result(&self) -> Delivery {
        Delivery {
            meters: self.travel,
            seconds: self.elapsed,
            complete: self.index == self.path.len(),
        }
    }
    pub fn contested(&self) -> bool {
        self.defenders > 0 && self.attackers > 0
    }
    pub fn moving(&self) -> bool {
        self.attackers > 0 && self.defenders == 0
    }
    /// Interpolate along the actual route, including the turn before a stop.
    pub fn at(&self, meters: f32) -> Vec3 {
        if meters <= 0. {
            return self.start;
        }
        let i = self.path.partition_point(|w| w.meters < meters);
        let Some(to) = self.path.get(i) else {
            return self.path.last().map_or(self.start, |w| w.pos);
        };
        let (p, m) = if i == 0 {
            (self.start, 0.)
        } else {
            (self.path[i - 1].pos, self.path[i - 1].meters)
        };
        p.lerp(to.pos, (meters - m) / (to.meters - m))
    }
    /// Extend the centre line past the stops so both wheelsets stay on the rails.
    pub fn rail_at(&self, meters: f32) -> Vec3 {
        if meters < 0. {
            if let Some(w) = self.path.first() {
                return self.start + (w.pos - self.start).normalize_or_zero() * meters;
            }
        } else if meters > self.total {
            if let Some(end) = self.path.last() {
                let before = self.path.iter().rev().nth(1).map_or(self.start, |w| w.pos);
                return end.pos + (end.pos - before).normalize_or_zero() * (meters - self.total);
            }
        }
        self.at(meters)
    }
    fn push_speed(&self) -> f32 {
        if self.pushers() == Self::PUSH_LIMIT {
            1.60
        } else {
            1.42
        }
    }
    fn advance(&mut self, dt: f32) -> Option<usize> {
        self.travel = (self.travel + self.push_speed() * dt).min(self.total);
        let mut reached = None;
        while let Some(way) = self.path.get(self.index) {
            if way.meters > self.travel {
                break;
            }
            self.index += 1;
            if let Some(stop) = way.checkpoint {
                reached = Some(stop);
            }
        }
        self.progress = self.travel / self.total;
        self.pos = self.at(self.travel);
        let axle = self.rail_at(self.travel + 0.54) - self.rail_at(self.travel - 0.54);
        self.angle = axle.x.atan2(axle.z);
        reached
    }
    pub(crate) fn clear_of_route(&self, b: &Obstacle, radius: f32, ahead: bool) -> bool {
        let (mut from, index) = if ahead {
            (self.pos, self.index)
        } else {
            (self.start, 0)
        };
        self.path.iter().skip(index).all(|way| {
            let clear = clear_path_body(std::slice::from_ref(b), from, way.pos, radius, 0., 2.15);
            from = way.pos;
            clear
        })
    }
    pub(crate) fn body(&self) -> Obstacle {
        // Low moving cover. Keep the wheels and the swaying leaves outside
        // the solid chassis so they cannot block a shot over the cart.
        Obstacle {
            x: self.pos.x,
            z: self.pos.z,
            w: 1.28,
            d: 1.28,
            base: 0.,
            h: 1.06,
            shape: 0,
        }
    }
}

impl Game {
    pub(crate) fn start_escort(&mut self, attacking: bool, first: Option<Delivery>) {
        self.clear_retakes();
        let cart = Cart::new(&data().routes[&self.config.map], attacking, first);
        let mut zones = Vec::new();
        for way in &cart.path {
            if let Some(i) = way.checkpoint {
                zones.push(Zone {
                    pos: way.pos,
                    letter: (b'A' + i as u8) as char,
                    progress: way.meters / cart.total,
                    ..Default::default()
                });
            }
        }
        let limit = first
            .filter(|d| d.complete)
            .map_or(cart.opening_time(), |d| d.seconds.min(cart.opening_time()));
        self.mission = Mission {
            cart,
            zones,
            limit,
            remaining: limit,
            ..Default::default()
        };
        if first.is_none() {
            self.clear_escort_track();
        }
        if first.is_some() {
            self.world
                .obstacles
                .truncate(self.world.obstacles.len() - self.defenses.len() - 1);
        }
        self.world.obstacles.push(self.mission.cart.body());
        self.defenses.clear();
        self.scoreboard.clear_shields();
        self.nav.set_dynamic_count(1);
        self.spawn_history.clear();
        self.noises.clear();
        self.bullets.clear();
        self.fields.clear();
        self.reset_specials();
        self.events.clear();
        for pickup in &mut self.pickups {
            pickup.cool = 0.;
        }
        for bot in self.allies.iter_mut().chain(&mut self.enemies) {
            *bot = Enemy {
                id: bot.id,
                kind: bot.kind.clone(),
                skin: bot.skin,
                hero: bot.hero,
                d: bot.d.clone(),
                hp_max: bot.hp_max,
                ally: bot.ally,
                bot_plant: bot.bot_plant,
                squad: bot.squad,
                phase: bot.phase,
                scale: 1.,
                ..Default::default()
            };
        }
        self.player = Player::new(self.hero);
        self.player.hp = 0.;
        self.player.pos = self.base_spawn(true, true);
        self.player.hp = self.player.hp_max;
        self.player.spawn_protection = 0.8;
        let face = self.exit_direction(true);
        self.player.yaw = face.x.atan2(-face.z);
        self.player.pitch = -0.05;
        for i in 0..self.allies.len() {
            self.place_bot(Target::Ally(i), true);
        }
        for i in 0..self.enemies.len() {
            self.place_bot(Target::Enemy(i), true);
        }
        if first.is_some() {
            self.partner_new_leg();
            self.emit("round", Event::default());
        }
        self.sound(if first.is_some() { "clear" } else { "wave" }, 0.95);
    }

    pub(crate) fn escort_countdown(&mut self, dt: f32, i: &Input) {
        // Mouse look is handled directly in the client; allow keyboard look too.
        self.player.yaw += i.turn * dt * 2.65;
        self.player.pitch = (self.player.pitch + i.look * dt * 1.95).clamp(-1.31, 1.31);
        let c = &mut self.mission.cart;
        let before = c.countdown.ceil();
        c.countdown = (c.countdown - dt).max(0.);
        if c.countdown <= 0. {
            self.sound("wave", 0.83);
        } else if c.countdown.ceil() < before && c.countdown <= 3. {
            self.sound("hover", 0.65);
        }
    }

    fn finish_leg(&mut self) {
        let c = &self.mission.cart;
        let result = c.result();
        let Some(first) = c.first else {
            self.result_left = RESULT_TIME;
            self.sound(
                if c.attacking == result.complete {
                    "win"
                } else {
                    "lose"
                },
                0.84,
            );
            return;
        };
        let (lead, reason) = Self::leg_comparison(c.attacking, result, first);
        if lead == 0 {
            self.result_left = RESULT_TIME;
            self.over = Some(Outcome {
                won: false,
                draw: true,
                reason,
            });
            self.sound("clear", 0.8);
        } else {
            self.finish(lead > 0, reason);
        }
    }
    pub(super) fn delivery_message(c: &Cart) -> String {
        c.first
            .map(|first| Self::leg_comparison(c.attacking, c.result(), first).1)
            .unwrap_or_default()
    }
    fn leg_comparison(attacking: bool, result: Delivery, first: Delivery) -> (i32, String) {
        let (us, them) = if attacking {
            (result, first)
        } else {
            (first, result)
        };
        let ours = us.label();
        let theirs = them.label();
        let compare =
            |unit: &str| format!("{unit}   ·   Seu time  {ours}     ×     Rivais  {theirs}");
        match (us.complete, them.complete) {
            (true, true) => (
                them.centiseconds() as i32 - us.centiseconds() as i32,
                compare("Tempo"),
            ),
            (true, false) => (
                1,
                format!("Vocês entregaram em {ours}   ·   Rivais avançaram {theirs}"),
            ),
            (false, true) => (
                -1,
                format!("Vocês avançaram {ours}   ·   Rivais entregaram em {theirs}"),
            ),
            (false, false) => (
                us.decimeters() as i32 - them.decimeters() as i32,
                compare("Distância"),
            ),
        }
    }
    pub(crate) fn at_cart(&self, pos: Vec3, height: f32) -> bool {
        let c = self.mission.cart.pos;
        dist(pos, c) <= ESCORT_RADIUS
            && pos.y < 2.4
            && visible_segment(
                &self.world.obstacles,
                pos + Vec3::Y * (height * 0.7),
                c + Vec3::Y * 1.28,
                0.01,
            )
    }

    pub(crate) fn player_at_cart(&self) -> bool {
        self.player.hp > 0.
            && self.player.down <= 0.
            && !self.hidden()
            && self.player.spawn_protection <= 0.
            && self.at_cart(self.player.pos, 1.8)
    }
    pub(crate) fn contesting_cart(&self, z: &Enemy) -> bool {
        self.objective_height(z)
            .is_some_and(|height| self.at_cart(z.pos, height))
    }

    pub(crate) fn update_escort(&mut self, dt: f32) {
        // Keep the exact participants from before the cart moved so that
        // the reward goes to the participants responsible for its movement.
        let present = |squad: &[Enemy]| -> [bool; 4] {
            std::array::from_fn(|i| squad.get(i).is_some_and(|z| self.contesting_cart(z)))
        };
        let allies = present(&self.allies);
        let enemies = present(&self.enemies);
        let near = self.player_at_cart();
        let ours = allies.into_iter().filter(|&p| p).count() + usize::from(near);
        let theirs = enemies.into_iter().filter(|&p| p).count();
        let m = &mut self.mission;
        let c = &mut m.cart;
        (c.attackers, c.defenders) = if c.attacking {
            (ours, theirs)
        } else {
            (theirs, ours)
        };
        m.blocked = c.contested();
        m.close = near;
        let deadline = c
            .first
            .filter(|d| d.complete)
            .map_or(f32::INFINITY, |d| d.seconds);
        let tick = dt.min((deadline - c.elapsed).max(0.));
        c.elapsed += tick;
        m.remaining = (m.remaining - tick).max(0.);
        let before = c.pos;
        let travel_before = c.travel;
        let checkpoint = if c.moving() { c.advance(tick) } else { None };
        let (reward_ally, reward) = if c.countdown > 0. {
            (c.attacking, 0.)
        } else if c.contested() {
            (!c.attacking, tick * SURGE_HOLD_PER_SECOND)
        } else {
            (
                c.attacking,
                (c.travel - travel_before) / c.total * SURGE_DELIVERY,
            )
        };
        if c.pos != before {
            self.move_cart_cover(before);
        }
        if let Some(i) = checkpoint {
            let m = &mut self.mission;
            m.zones[i].done = true;
            m.captured += 1;
            let complete = i + 1 == m.zones.len();
            if !complete {
                let left = m.remaining;
                m.remaining = (left + m.cart.stop_bonus()).min((deadline - m.cart.elapsed).max(0.));
                m.limit += m.remaining - left;
                m.overtime = false;
                m.cart.grace = GRACE;
                let bonus = (m.remaining - left).round() as u32;
                let label = if bonus > 0 {
                    format!("Parada {}   +{bonus} s", m.zones[i].letter)
                } else {
                    format!("Parada {}", m.zones[i].letter)
                };
                self.objective_tip(&label, "");
                self.objective_sound("clear", "", 0.73);
            }
            let attack = self.mission.cart.attacking;
            self.partner_objective(attack, if attack { &allies } else { &enemies }, 300.);
            if attack && near {
                self.award(300.);
            }
        }
        self.credit_objective_surge(
            reward_ally,
            if reward_ally { allies } else { enemies },
            near,
            reward,
        );
        let m = &mut self.mission;
        let c = &mut m.cart;
        if c.index == c.path.len()
            || c.elapsed >= deadline
            || c.first
                .is_some_and(|d| !d.complete && c.result().decimeters() > d.decimeters())
        {
            self.finish_leg();
            return;
        }
        if m.remaining <= 0. {
            if !m.overtime && c.attackers == 0 {
                self.finish_leg();
                return;
            }
            m.overtime = true;
            c.extra += dt;
            if c.attackers == 0 {
                c.grace -= dt;
            } else {
                c.grace = GRACE;
            }
            if c.grace <= 0. || c.extra >= MAX_EXTRA {
                self.finish_leg();
            }
        }
    }
}
