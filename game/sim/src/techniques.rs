//! Effects shared by player casts and team AI. A field keeps the original
//! side, so a delayed hit or a pickup is credited even after a camera swap.
use super::*;
use std::f32::consts::TAU;

pub(crate) const WIND_WIDTH: f32 = 0.48;
pub(crate) const POLLEN_RADIUS: f32 = 4.;
pub(crate) const PEEL_RADIUS: f32 = 3.;
pub(crate) const HAIL_RADIUS: f32 = 3.5;
pub(crate) const BOT_HAIL_RADIUS: f32 = 2.8;
pub(crate) const UPDRAFT_LIFE: f32 = 3.2;
pub const UPDRAFT_RADIUS: f32 = 1.8;
pub(crate) const MORTAR_LIFE: f32 = 3.3;
pub(crate) const MORTAR_RADIUS: f32 = 2.5;
pub(crate) const PRIMARY_BARREL_RADIUS: f32 = 2.6;
pub(crate) const KEG_BLAST_RADIUS: f32 = 3.8;
const MORTAR_BEATS: [(f32, f32); 6] = [
    (0., 0.88),
    (0.17, 1.09),
    (0.36, 1.31),
    (0.88, 1.89),
    (1.47, 2.55),
    (2.16, MORTAR_LIFE),
];
const SHRAPNEL: [(f32, f32); 3] = [(0.38, 0.84), (0.49, 1.15), (0.54, 1.53)];

#[derive(Debug, Clone, Default)]
pub(super) struct Trail {
    foot: Option<Vec3>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Gift {
    pub jump: bool,
    pub lift: bool,
}
impl Player {
    pub(super) fn apply_gift(&mut self, gift: Gift) {
        if self.hp <= 0. || self.down > 0. {
            return;
        }
        if gift.lift {
            self.vy = self.vy.max(11.);
            self.grounded = false;
        }
    }
}

impl Field {
    /// The clock starts on casting. The secondary charges land and visibly
    /// wait for the fuse. Watermelons burst on contact with the ground.
    pub fn flight_position(&self, elapsed: f32) -> Option<Vec3> {
        let (start, end, height) = match self.kind.as_str() {
            "mortar" => {
                let (a, b) = *MORTAR_BEATS.get(self.sequence as usize)?;
                (a, b, 0.27)
            }
            "shard" => (0., SHRAPNEL.get(self.sequence as usize)?.0, 0.14),
            _ => return None,
        };
        if elapsed < start {
            return None;
        }
        let u = ((elapsed - start) / (end - start)).clamp(0., 1.);
        let aim = self.pos + Vec3::Y * height;
        let bounce = if self.kind == "shard" {
            let v = ((elapsed - end) / 0.19).clamp(0., 1.);
            0.52 * v * (1. - v)
        } else {
            0.
        };
        Some(self.thrown?.lerp(aim, u) + Vec3::Y * (4. * u * (1. - u) * self.keg_apex? + bounce))
    }
}

impl Game {
    /// Check each swept segment, including low beams over either endpoint.
    fn arc_height(&self, source: Vec3, floor: Vec3, mortar: bool) -> Option<f32> {
        let (radius, peak) = if mortar {
            (0.22, (source.distance(floor) * 0.32).clamp(2.3, 7.))
        } else {
            (0.10, 0.94)
        };
        let end = floor + Vec3::Y * if mortar { 0.27 } else { 0.14 };
        [peak, peak * 0.65, peak * 0.38, 0.45]
            .into_iter()
            .find(|apex| {
                let mut prev = source;
                (1..=ballistics::KEG_STEPS).all(|i| {
                    let t = i as f32 / ballistics::KEG_STEPS as f32;
                    let p = source.lerp(end, t) + Vec3::Y * (4. * t * (1. - t) * apex);
                    let clear = visible_segment(&self.world.obstacles, prev, p, radius);
                    prev = p;
                    clear
                })
            })
    }

    pub(crate) fn mortar_arc(&self, from: Vec3, center: Vec3) -> Option<f32> {
        self.arc_height(from, center, true)
    }

    /// A deterministic pattern, oriented relative to the line of fire. A
    /// blocked petal contracts toward the centre instead of crossing a wall.
    pub(crate) fn mortar_salvo(&self, from: Vec3, center: Vec3, color: &str) -> Vec<Field> {
        let direction = flat(center - from).normalize_or(Vec3::NEG_Z);
        let side = Vec3::new(direction.z, 0., -direction.x);
        let offsets = [
            (0., 0.),
            (2.55, 0.45),
            (-2.55, 0.45),
            (0., 3.28),
            (0., -3.28),
            (0., 0.),
        ];
        let mut shells = Vec::with_capacity(6);
        for (i, (x, z)) in offsets.into_iter().enumerate() {
            for scale in [1., 0.8, 0.56, 0.] {
                let at = self.surface(center + (side * x + direction * z) * scale);
                if !self.world.can_stand_height(at, 0.23, 0.48) || !self.open_sky(at) {
                    continue;
                }
                let Some(height) = self.mortar_arc(from, at) else {
                    continue;
                };
                let life = MORTAR_BEATS[i].1;
                shells.push(Field {
                    kind: "mortar".into(),
                    thrown: Some(from),
                    keg_apex: Some(height),
                    pos: at,
                    r: MORTAR_RADIUS,
                    life,
                    max: life,
                    sequence: i as u8,
                    damage: if self.teams { 27. } else { 57. },
                    color: color.to_owned(),
                    ..Default::default()
                });
                break;
            }
        }
        shells
    }

    pub(crate) fn launch_salvo(&mut self, mut fields: Vec<Field>, actor: Target) {
        let owner = self.actor_id(actor);
        let side = (actor != Target::Player).then(|| self.target_friendly(actor));
        for shell in &mut fields {
            shell.id = self.id();
            shell.owner = owner;
            shell.bot_side = side;
        }
        self.fields.extend(fields);
    }

    /// Only Q barrels carry submunitions. Primary ammunition has no throw.
    pub(crate) fn split_keg(&mut self, f: &Field) {
        let Some(origin) = f.thrown else { return };
        let forward = flat(f.pos - origin).normalize_or(Vec3::NEG_Z);
        let angle = forward.z.atan2(forward.x);
        let source = f.pos + Vec3::Y * 0.46;
        for (i, (_, fuse)) in SHRAPNEL.into_iter().enumerate() {
            let a = angle + i as f32 * TAU / 3.;
            for turn in [0., 0.43, -0.43] {
                let v = Vec3::new((a + turn).cos(), 0., (a + turn).sin());
                let floor = self.surface(f.pos + v * 2.25);
                if !self.world.can_stand_height(floor, 0.15, 0.4) {
                    continue;
                }
                let Some(apex) = self.arc_height(source, floor, false) else {
                    continue;
                };
                let id = self.id();
                self.fields.push(Field {
                    id,
                    kind: "shard".into(),
                    thrown: Some(source),
                    keg_apex: Some(apex),
                    pos: floor,
                    r: 1.55,
                    life: fuse,
                    max: fuse,
                    sequence: i as u8,
                    damage: f.damage * 0.36,
                    color: f.color.clone(),
                    owner: f.owner,
                    bot_side: f.bot_side,
                    ..Default::default()
                });
                break;
            }
        }
    }

    pub(crate) fn store_field(&mut self, index: usize, f: Field) {
        if f.life <= 0. {
            self.fields.remove(index);
        } else {
            self.fields[index] = f;
        }
    }

    // The wide edge may overlap the shield holder before the central ray
    // reaches the shield plane. Only an exposed body can take this graze.
    pub(crate) fn blade_edge_clear(&self, from: Vec3, body: Vec3, friendly: bool) -> bool {
        self.between(from, body) && self.shield_crossing(from, body, friendly).is_none()
    }

    pub(crate) fn bot_windblade(
        &mut self,
        actor: Target,
        z: &Enemy,
        start: Vec3,
        dir: Vec3,
        reach: f32,
    ) {
        let limit = wall_distance(&self.world.obstacles, start, dir, reach, 0.);
        let block = self.shot_block(start, dir, limit, WIND_WIDTH, z.ally);
        let limit = block.map_or(limit, |(d, _)| d);
        let mut hits = Vec::new();
        for foe in self.team_targets(!z.ally) {
            if !self.target_alive(foe) {
                continue;
            }
            let height = self.target_hit_height(foe);
            let radius = if foe == Target::Player {
                0.38
            } else {
                self.bot(foe).d.radius
            };
            let t = body_distance(
                start,
                dir,
                self.target_pos(foe),
                radius + WIND_WIDTH,
                height,
                limit,
            );
            if t.is_finite()
                && (body_distance(start, dir, self.target_pos(foe), radius, height, limit)
                    .is_finite()
                    || self.blade_edge_clear(start, self.target_body(foe), z.ally))
            {
                hits.push((t, foe));
            }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        let stop = if block.is_some() {
            limit
        } else {
            hits.last().map_or(limit, |h| h.0)
        };
        let end = start + dir * stop;
        let color = if z.ally { "#6dffdb" } else { "#ff946a" };
        self.emit(
            "beam",
            Event {
                missed: hits.is_empty() && block.is_none() && limit >= reach - 0.001,
                ..Event::ray(start, end, "windblade", color, Some(z.id))
            },
        );
        if let Some((distance, object)) = block {
            let damage = z.d.damage
                * ballistics::falloff("bambu", distance)
                * 0.84f32.powi(hits.len() as i32);
            self.hit_block(object, damage, z.ally, start);
        } else if hits.is_empty() && limit < reach - 0.001 {
            self.hit_cover(
                end,
                0.,
                z.d.damage * ballistics::falloff("bambu", limit),
                z.ally,
            );
        }
        for (n, (t, foe)) in hits.into_iter().enumerate() {
            if self.result_left > 0. {
                break;
            }
            let amount = z.d.damage * ballistics::falloff("bambu", t) * 0.84f32.powi(n as i32);
            self.weapon_damage(actor, foe, amount, start);
        }
    }
    fn trail_mut(&mut self, actor: Target) -> &mut Trail {
        if actor == Target::Player {
            &mut self.player.trail
        } else {
            &mut self.bot_mut(actor).trail
        }
    }

    // Space the marks by distance, so stopping or rendering at a high
    // framerate never piles up decals or collects a second ammo pickup.
    pub(crate) fn lay_trail(&mut self, actor: Target) {
        let (id, active, feet) = if actor == Target::Player {
            (
                &self.hero.id,
                self.player.bonus_time > 0. && self.player.hp > 0.,
                self.player.pos,
            )
        } else {
            let bot = self.bot(actor);
            (&bot.kind, bot.hp > 0. && bot.bonus_time > 0., bot.pos)
        };
        if id != "dioneia" {
            return;
        }
        if !active {
            self.trail_mut(actor).foot = None;
            return;
        }
        let (kind, spacing, r, life, color) = ("furrow", 0.45, 0.38, 1.6, "#ab692e");
        let floor = self.surface(feet);
        if feet.y - floor.y > 0.25 {
            return;
        }
        let trail = self.trail_mut(actor);
        let prev = trail.foot.unwrap_or(floor);
        if trail.foot.is_some() && dist(prev, floor) < spacing {
            return;
        }
        trail.foot = Some(floor);
        let owner = self.actor_id(actor);
        self.field(kind, floor, r, life, color, 0., owner);
        if actor != Target::Player {
            let side = self.target_friendly(actor);
            self.fields.last_mut().unwrap().bot_side = Some(side);
        }
    }

    fn current_lift(&mut self, target: Target) -> bool {
        let feet = self.target_pos(target);
        if ceiling_height(&self.world.obstacles, feet, PLAYER_RADIUS, 1.8, feet.y) - feet.y < 1.2 {
            return false;
        }
        if target == Target::Player {
            if !self.player.jump_held
                || self.player.pop_prepare > 0.
                || self.player.tow_target.is_some()
            {
                return false;
            }
            self.player.apply_gift(Gift {
                lift: true,
                ..Default::default()
            });
            self.sound("jump", 0.74);
        } else if self.is_partner(target) {
            let z = self.bot_mut(target);
            if !z.gift.jump || z.pop_prepare > 0. || z.tow_target.is_some() {
                return false;
            }
            z.gift.lift = true;
        } else {
            let z = self.bot(target);
            if z.pop_prepare > 0. || z.tow_target.is_some() || z.velocity.length_squared() < 0.5 {
                return false;
            }
            let Some(jump) = self.ride_current(z) else {
                return false;
            };
            self.bot_mut(target).motion.jump = Some(jump);
        }
        self.ring(feet + Vec3::Y * 0.2, 1.2, "#f8c1ff");
        true
    }

    fn share_route(&mut self, f: &mut Field) {
        let side = f.bot_side.unwrap_or(true);
        let Some(actor) = self.source_actor(f.owner, side) else {
            return;
        };
        for t in self.team_targets(side) {
            if t == actor || !self.target_alive(t) || self.protected(t) {
                continue;
            }
            let feet = self.target_pos(t);
            if (feet.y - f.pos.y).abs() > 0.86
                || dist(feet, f.pos) > f.r
                || !visible_segment(
                    &self.world.obstacles,
                    f.pos + Vec3::Y * 0.33,
                    self.target_body(t),
                    0.02,
                )
            {
                continue;
            }
            if self.current_lift(t) {
                // One ally per current. The caster already received the jump.
                f.life = 0.;
                break;
            }
        }
    }

    fn winter_garden(&mut self, f: &mut Field) {
        let side = f.bot_side.unwrap_or(true);
        let ice = f.kind == "hail";
        let mut froze = false;
        for victim in self.team_targets(!side) {
            if self.result_left > 0. {
                break;
            }
            if !self.target_alive(victim) || self.protected(victim) {
                continue;
            }
            let feet = self.target_pos(victim);
            if dist(feet, f.pos) >= f.r
                || (feet.y - f.pos.y).abs() > 3.5
                || !visible_segment(
                    &self.world.obstacles,
                    f.pos + Vec3::Y * 0.42,
                    self.target_body(victim),
                    0.015,
                )
            {
                continue;
            }
            let time = self.time;
            let duration = if ice { 0.7 } else { 1. };
            let (slow, effects) = if victim == Target::Player {
                (&mut self.player.slow, &mut self.player.conditions)
            } else {
                let z = self.bot_mut(victim);
                (&mut z.slow, &mut z.conditions)
            };
            *slow = slow.max(duration);
            if ice {
                // An unrelated slow is not immunity to the first chill.
                froze |= effects.ice_until <= time;
                effects.ice_until = effects.ice_until.max(time + duration);
            } else {
                effects.pollen_until = effects.pollen_until.max(time + duration);
            }
            // Both humans keep full aim and fire control.
            if victim != Target::Player && !self.is_partner(victim) {
                let z = self.bot_mut(victim);
                if ice {
                    let frozen = z.frozen;
                    // A bot centres the field on an observed rival. Give the
                    // victim a way out and avoid a second lock from the same cast.
                    if f.bot_side.is_none() {
                        z.ground_stun(time, if z.d.boss { 0.32 } else { 0.93 });
                    } else if f.max - f.life < 2.4 {
                        z.ground_stun(time, 0.48);
                    }
                    froze |= z.frozen > frozen;
                } else if f.max - f.life < 2.4 {
                    let sleep = if z.d.boss {
                        0.42
                    } else if f.bot_side.is_some() {
                        0.9
                    } else {
                        1.65
                    };
                    z.ground_stun(time, sleep);
                }
            }
            let amount = f.damage * f.tick;
            if let (None, Target::Enemy(index)) = (f.bot_side, victim) {
                self.hit(index, amount, false, "dot");
            } else {
                self.bot_power_damage(f.owner, side, victim, amount, f.pos);
            }
        }
        if froze && !f.guard_earned && self.result_left <= 0. {
            f.guard_earned = true;
            if let Some(caster) = self
                .source_actor(f.owner, side)
                .filter(|&a| self.target_alive(a))
            {
                self.shield_target(caster, caster, 42., 3.);
                if caster == Target::Player {
                    self.player.ice_guard = 3.;
                } else {
                    self.bot_mut(caster).ice_guard = 3.;
                }
                self.ring(self.target_pos(caster) + Vec3::Y * 0.78, 1.15, "#97e9ff");
            }
        }
    }

    fn detonate_shell(&mut self, f: &Field, impact: Vec3) {
        let side = f.bot_side.unwrap_or(true);
        self.emit(
            "explosion",
            Event {
                style: f.kind.clone(),
                pos: impact,
                r: f.r,
                color: f.color.clone(),
                actor: Some(f.owner),
                ..Default::default()
            },
        );
        if self.result_left > 0. {
            return;
        }
        self.blast_cover(impact, f.r, f.damage, side);
        for t in self.team_targets(!side) {
            if self.result_left > 0. {
                break;
            }
            if !self.target_alive(t) || self.protected(t) {
                continue;
            }
            let p = self.target_pos(t);
            let height = self.target_hit_height(t);
            let radius = if t == Target::Player {
                PLAYER_RADIUS
            } else {
                self.bot(t).d.radius
            };
            let gap = impact.distance(p + Vec3::Y * (impact.y - p.y).clamp(0., height));
            if gap > f.r + radius
                || !visible_segment(&self.world.obstacles, impact, self.target_body(t), 0.)
            {
                continue;
            }
            let damage = f.damage * ballistics::blast_scale(gap, f.r);
            if let (None, Target::Enemy(i)) = (f.bot_side, t) {
                self.hit(i, damage, false, "blast");
            } else {
                self.bot_power_damage(f.owner, side, t, damage, impact);
            }
        }
    }

    fn tick_shell(&mut self, f: &mut Field, dt: f32) {
        let age = f.max - f.life;
        let launch = if f.kind == "mortar" {
            MORTAR_BEATS[f.sequence as usize].0
        } else {
            0.
        };
        if age < launch {
            return;
        }
        if launch > 0. && age - dt < launch {
            // The player can strafe while the salvo is firing. Keep the
            // original target, and recheck the arc from the new muzzle.
            let Some(t) = self
                .source_actor(f.owner, f.bot_side.unwrap_or(true))
                .filter(|&t| self.target_alive(t))
            else {
                // Rounds already in flight finish their arcs. No new fruit
                // should appear in mid-air after the caster goes down.
                f.life = 0.;
                return;
            };
            let origin = if t == Target::Player {
                self.eye()
            } else {
                self.team_muzzle(self.bot(t), self.target_pos(t), f.pos)
            };
            f.thrown = Some(origin);
            // A newly blocked arc will hit the obstruction in the sweep below.
            if let Some(height) = self.mortar_arc(origin, f.pos) {
                f.keg_apex = Some(height);
            }
        }
        let Some(to) = f.flight_position(age) else {
            return;
        };
        let from = f
            .flight_position((age - dt).max(launch))
            .or(f.thrown)
            .unwrap_or(to);
        let path = to - from;
        let len = path.length();
        let radius = if f.kind == "mortar" { 0.22 } else { 0.1 };
        if len > 0.0001 {
            let dir = path / len;
            let limit = wall_distance(&self.world.obstacles, from, dir, len, radius);
            if limit < len - 0.00001 {
                self.detonate_shell(f, from + dir * (limit - 0.015).max(0.));
                f.life = 0.;
                return;
            }
        }
        if f.life <= 0. {
            self.detonate_shell(f, to);
        }
    }

    fn support_station(&mut self, f: &mut Field) {
        let side = f.bot_side.unwrap_or(true);
        let Some(caster) = self.source_actor(f.owner, side) else {
            f.life = 0.;
            return;
        };
        if !self.target_alive(caster) {
            f.life = 0.;
            return;
        }
        let mobile = f.kind == "plantao";
        if mobile {
            f.pos = self.surface(self.target_pos(caster));
        }
        if f.tick > 0. || f.life <= 0. {
            return;
        }
        f.tick += 1.;
        let origin = f.pos + Vec3::Y * 0.65;
        for t in self.team_targets(side) {
            if !self.target_alive(t)
                || self.target_pos(t).distance(f.pos) > f.r
                || !visible_segment(&self.world.obstacles, origin, self.target_body(t), 0.015)
            {
                continue;
            }
            if mobile {
                let healed = self.restore_by(Some(caster), t, 18.);
                if healed > 0. && caster != t && self.exposed_target(t) {
                    self.support_pulse(caster, t, "medico");
                }
            } else {
                let shield = if t == Target::Player { self.player.shield } else { self.bot(t).shield };
                if shield <= 32. {
                    self.shield_target(caster, t, 32., 1.25);
                }
                self.speed_target(caster, t, 1.25);
            }
        }
        if !mobile {
            for t in self.team_targets(!side) {
                if self.exposed_target(t)
                    && dist(self.target_pos(t), f.pos) <= f.r
                    && visible_segment(&self.world.obstacles, origin, self.target_body(t), 0.015)
                {
                    self.surge_mark(t, 1.2);
                }
            }
        }
        self.ring(f.pos, f.r, &f.color);
    }

    pub(crate) fn tick_technique(&mut self, f: &mut Field, dt: f32) -> bool {
        match f.kind.as_str() {
            "mortar" | "shard" => self.tick_shell(f, dt),
            "plantao" | "baliza" => self.support_station(f),
            "updraft" => {
                if f.tick <= 0. {
                    f.tick = 0.06;
                    self.share_route(f);
                }
            }
            "furrow" => {}
            "hail" | "pollen" => {
                if f.tick <= 0. {
                    f.tick = 0.34;
                    self.winter_garden(f);
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests;
