use crate::kits::*;
use crate::space::*;
use crate::targeting::{projectile_spec, ARROW_BLAST, RAIN_BLAST};
use crate::*;
pub fn shot_color(kind: &str) -> &'static str {
    match kind {
        "slime" => "#aaff3c",
        "bat" => "#f189ff",
        "ice" => "#69ddff",
        "cannon" => "#ff8642",
        "crystal" => "#ff78ee",
        "harpoon" => "#ffcb55",
        "melancia" => "#ff5578",
        "cebola" => "#c08cff",
        "bomba" => "#ff9042",
        "cuspidor" => "#aaf544",
        "coco" => "#e1b56d",
        "bananeira" => "#ffda41",
        "honey" | "apicultor" => "#ffbd29",
        "arrow" | "arqueiro" => "#bcff66",
        "spark" => "#ef87ff",
        "beacon" => "#ffe982",
        "kernel" => "#ffcb42",
        "abacaxi" => "#ffd45c",
        "cacau" => "#cd854c",
        "hortela" => "#58f9bb",
        "maracuja" => "#f9dd69",
        "lavanda" => "#d19bff",
        "medico" => "#63f4c6",
        "cartografo" => "#ffd267",
        _ => "#ffffff",
    }
}
fn fruit_radius(kind: &str) -> Option<f32> {
    match kind {
        "coco" => Some(2.25),
        "bananeira" => Some(2.4),
        "melancia" => Some(3.),
        _ => None,
    }
}

fn acid_radius(kind: &str) -> f32 {
    if kind == "cuspidor" {
        1.05
    } else {
        1.25
    }
}

impl Enemy {
    pub(crate) fn polar_needle(&mut self, now: f32, slow: f32, freeze: f32) {
        self.slow = self.slow.max(slow);
        self.conditions.ice_until = self.conditions.ice_until.max(now + slow);
        self.polar_hits += 1;
        if self.polar_hits >= 4 {
            self.ground_stun(now, freeze);
            self.polar_hits = 0;
        }
    }
}

impl Game {
    /// Fields rest on a surface beneath the caster or the impact, including
    /// jumpable cover. A wall higher than the input cannot lift a field.
    pub(crate) fn surface(&self, pos: Vec3) -> Vec3 {
        pos.with_y(self.world.support_below(pos, 0., pos.y))
    }
    /// Rain impacts the first physical surface below the projectile,
    /// including terraces, instead of passing through an overhanging deck.
    pub(crate) fn rain_impact(&self, pos: Vec3) -> (Vec3, Vec3) {
        let start = pos + Vec3::Y * 14.;
        let height = wall_distance(
            &self.world.obstacles,
            start,
            -Vec3::Y,
            (start.y - 0.24).max(0.),
            0.,
        );
        (start, start - Vec3::Y * (height - 0.025))
    }
    pub(crate) fn field(
        &mut self,
        kind: &str,
        pos: Vec3,
        r: f32,
        life: f32,
        color: &str,
        damage: f32,
        owner: u64,
    ) {
        let id = self.id();
        self.fields.push(Field {
            id,
            kind: kind.into(),
            pos: self.surface(pos),
            r,
            life,
            max: life,
            color: color.into(),
            damage,
            owner,
            ..Default::default()
        })
    }
    pub(crate) fn between(&self, a: Vec3, b: Vec3) -> bool {
        let above = |v: Vec3| {
            if v.y == 0. {
                v + Vec3::Y * 0.8
            } else {
                v + Vec3::Y * 0.004
            }
        };
        visible_segment(&self.world.obstacles, above(a), above(b), 0.)
    }
    pub(crate) fn blast_distance(
        &self,
        pos: Vec3,
        r: f32,
        target: Target,
        friendly: bool,
    ) -> Option<f32> {
        let feet = self.target_pos(target);
        let height = self.target_hit_height(target);
        let radius = if target == Target::Player {
            PLAYER_RADIUS
        } else {
            self.bot(target).d.radius
        };
        let d = pos.distance(feet + Vec3::Y * (pos.y - feet.y).clamp(0., height));
        let center = self.target_body(target);
        (d <= r + radius
            && self.between(pos, center)
            && self.shield_crossing(pos, center, friendly).is_none())
        .then_some(d)
    }

    pub(crate) fn blast(
        &mut self,
        pos: Vec3,
        r: f32,
        damage: f32,
        color: &str,
        source: &str,
        except: Option<usize>,
    ) {
        self.emit(
            "explosion",
            Event {
                pos,
                r,
                color: color.into(),
                ..Default::default()
            },
        );
        if self.result_left > 0. {
            return;
        }
        if except.is_none() {
            self.blast_cover(pos, r, damage, true);
        }
        for i in 0..self.enemies.len() {
            let z = &self.enemies[i];
            if !z.valid() || except == Some(i) {
                continue;
            }
            if let Some(d) = self.blast_distance(pos, r, Target::Enemy(i), true) {
                self.hit_from(i, damage * ballistics::blast_scale(d, r), false, source, Some(pos));
            }
        }
    }
    /// Direct hits from bots and players share counters on the victim. A
    /// blocked round, a graze from a nearby burst or a shot at a prop cannot
    /// advance either effect.
    pub(crate) fn pollen_round(&mut self, t: Target) {
        if !self.target_alive(t) {
            return;
        }
        let hits = if t == Target::Player {
            &mut self.player.pollen_hits
        } else {
            &mut self.bot_mut(t).pollen_hits
        };
        *hits += 1;
        if *hits < 6 {
            return;
        }
        *hits = 0;
        let now = self.time;
        let duration = if self.teams { 0.58 } else { 1.1 };
        if t == Target::Player || self.is_human_id(self.actor_id(t)) {
            // As with the pollen garden, a human keeps aim and fire control.
            self.status_target(t, duration, 0.);
            let fx = if t == Target::Player {
                &mut self.player.conditions
            } else {
                &mut self.bot_mut(t).conditions
            };
            fx.pollen_until = fx.pollen_until.max(now + duration);
        } else {
            let z = self.bot_mut(t);
            z.ground_stun(now, if z.d.boss { 0.33 } else { duration });
            if z.frozen > 0. {
                z.conditions.pollen_until = z.conditions.pollen_until.max(now + z.frozen);
            }
        }
    }

    pub(crate) fn ice_round(&mut self, actor: Target, t: Target, damage: f32, color: &str) {
        let now = self.time;
        let (frost, slow, fx) = if t == Target::Player {
            let p = &mut self.player;
            (&mut p.frost, &mut p.slow, &mut p.conditions)
        } else {
            let z = self.bot_mut(t);
            (&mut z.frost, &mut z.slow, &mut z.conditions)
        };
        if *frost == 0 || *slow <= 0. || fx.frost_until <= now {
            *frost = 1;
            *slow = slow.max(1.2);
            fx.frost_until = now + 1.2;
            fx.ice_until = fx.ice_until.max(fx.frost_until);
            return;
        }
        *frost = 0;
        fx.frost_until = 0.;
        let pos = self.target_body(t);
        let r = 2.25;
        let side = self.target_friendly(actor);
        let owner = self.actor_id(actor);
        self.emit(
            "explosion",
            Event {
                pos,
                r,
                color: color.into(),
                ..Default::default()
            },
        );
        for other in self.team_targets(!side) {
            if other == t || !self.target_alive(other) {
                continue;
            }
            if let Some(d) = self.blast_distance(pos, r, other, side) {
                // Shards are secondary damage. Applying weapon_damage here
                // would recursively prime or detonate neighbouring targets.
                let amount = damage * 0.7 * ballistics::blast_scale(d, r);
                self.skill_damage(owner, side, other, amount, pos);
            }
        }
    }

    pub(crate) fn body_hits(
        &self,
        eye: Vec3,
        dir: Vec3,
        limit: f32,
        buffer: f32,
    ) -> Vec<(usize, f32, bool)> {
        let mut hits = Vec::new();
        for (i, z) in self.enemies.iter().enumerate() {
            if !z.valid() {
                continue;
            }
            let h = z.hit_height();
            let t = body_distance(
                eye,
                dir,
                z.pos,
                z.d.radius * 1.055 + buffer,
                h * 1.035,
                limit,
            );
            if !t.is_finite() {
                continue;
            }
            // Test an ellipsoid around the face. A ray grazing the hair or
            // a wide shoulder still counts as a body hit, never a critical.
            let center = z.pos + Vec3::Y * h * 0.835;
            let axes = Vec3::new(z.d.radius * 0.72, h * 0.126, z.d.radius * 0.74);
            let delta = (center - eye) / axes;
            let ray = dir / axes;
            let along = (delta.dot(ray) / ray.length_squared().max(0.0001)).clamp(0., limit);
            let critical = (delta - ray * along).length_squared() <= 1.;
            hits.push((i, t, critical));
        }
        hits.sort_by(|a, b| a.1.total_cmp(&b.1));
        hits
    }
    pub(crate) fn arc(&mut self, actor: Target, start: Target, mut damage: f32) {
        let foes = self.team_targets(!self.target_friendly(actor));
        let mut from = start;
        for _ in 0..2 {
            let origin = self.target_body(from);
            let mut best = None;
            let mut gap = 6.8;
            for &t in &foes {
                if t == start || t == from {
                    continue;
                }
                let available = match (actor, t) {
                    (Target::Player, Target::Enemy(i)) => self.enemies[i].valid(),
                    _ => self.exposed_target(t),
                };
                if !available {
                    continue;
                }
                let d = dist(self.target_pos(t), origin);
                if d < gap && self.between(self.target_body(t), origin) {
                    gap = d;
                    best = Some(t);
                }
            }
            let Some(next) = best else { break };
            damage *= 0.74;
            self.beam(origin, self.target_body(next), "spark", "#e8a3ff", false);
            if let (Target::Player, Target::Enemy(i)) = (actor, next) {
                self.hit(i, damage, false, "power");
            } else {
                self.weapon_damage(actor, next, damage, origin);
            }
            from = next;
        }
    }
    fn beam_shot(&mut self, eye: Vec3, dir: Vec3, damage: f32, style: &str) {
        let id = self.hero.id.as_str();
        let color = &self.hero.color;
        let profile = ballistics::profile(id, self.player.alternate);
        let max_range = ballistics::range(profile).limit;
        let limit = wall_distance(&self.world.obstacles, eye, dir, max_range, 0.);
        let precision = matches!(id, "bambu" | "mergulhador");
        let blade = id == "bambu" && self.player.bonus_time > 0. && self.player.rhythm == 0;
        let style = if blade { "windblade" } else { style };
        let buffer = match id {
            "bambu" if blade => techniques::WIND_WIDTH,
            "bambu" | "mergulhador" => 0.048,
            _ => 0.016,
        };
        let block = self.shot_block(eye, dir, limit, buffer, true);
        let limit = block.map_or(limit, |(d,_)| d);
        let mut hits = self.body_hits(eye, dir, limit, buffer);
        if blade {
            // The wider edge must not reach around cover. A normal hit
            // through a slit (e.g. the exposed head) still counts.
            hits.retain(|&(i, _, _)| {
                let z = &self.enemies[i];
                body_distance(
                    eye,
                    dir,
                    z.pos,
                    z.d.radius * 1.055 + 0.048,
                    z.hit_height() * 1.035,
                    limit,
                )
                .is_finite()
                    || self.blade_edge_clear(eye, z.center(), true)
            });
        }
        if !precision {
            hits.truncate(1)
        }
        let block = block.filter(|_| hits.is_empty() || precision);
        let stop = if block.is_some() { limit } else { hits.last().map_or((limit - 0.012).max(0.), |h| h.1) };
        let end = eye + dir * stop;
        let contact = !hits.is_empty() || limit < max_range - 0.001;
        self.emit(
            "beam",
            Event {
                missed: !contact,
                ..Event::ray(eye, end, style, color, Some(0))
            },
        );
        if self.result_left > 0. {
            if contact {
                self.burst(end, 3, color);
            }
            return;
        }
        for (layer, &(i, distance, head)) in hits.iter().enumerate() {
            let actual =
                damage * ballistics::falloff(profile, distance) * 0.84f32.powi(layer as i32);
            if self.catch_round(Target::Enemy(i), Some(0), eye, if blade {style} else {id})
                || self.hit_from(i, actual, head, "gun", Some(eye)) <= 0. {
                continue;
            }
            if id == "maquinista" {
                self.player.gauge.confirm_round();
            }
            if id == "apicultor" {
                self.enemies[i].slow = 1.5;
            }
            if id == "lavanda" {
                let origin = self.eye();
                if let Some(j) = self
                    .allies
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| {
                        a.valid()
                            && a.hp < a.hp_max
                            && a.pos.distance(origin) < 15.
                            && self.between(origin, a.center())
                    })
                    .min_by(|(_, a), (_, b)| {
                        a.pos.distance(origin).total_cmp(&b.pos.distance(origin))
                    })
                    .map(|x| x.0)
                {
                    self.restore_by(Some(Target::Player), Target::Ally(j), 6.);
                    let focus = self.allies[j].center();
                    // The eye determines visibility, but the healing strand
                    // must leave the bouquet, not the centre of the lens.
                    self.beam(origin, focus, "lavender_aid", "#88efb7", true);
                } else if self.mode == "defesa"
                    && dist(self.player.pos, self.core.pos) < 9.
                    && self.between(origin, self.target_body(Target::Core))
                {
                    self.restore_by(Some(Target::Player), Target::Core, 1.5);
                } else {
                    self.player.hp = (self.player.hp + 1.25).min(self.player.hp_max);
                }
            }
            if id == "maracuja" {
                self.pollen_round(Target::Enemy(i));
            }
            if id == "geada" {
                self.ice_round(Target::Player, Target::Enemy(i), actual, color);
            }
            if id == "lirio" {
                let z = &mut self.enemies[i];
                let freeze = if z.d.boss {
                    0.45
                } else if self.teams {
                    0.6
                } else {
                    1.8
                };
                z.polar_needle(self.time, 2.3, freeze);
            }
            if id == "orquidea" {
                self.arc(Target::Player, Target::Enemy(i), actual)
            }
        }
        if let Some((d, prop)) = block {
            let amount = damage * ballistics::falloff(profile, d) * 0.84f32.powi(hits.len() as i32);
            self.hit_block(prop, amount, true, eye);
        } else if hits.is_empty()
            && limit < max_range - 0.001
            && self.hit_cover(
                eye + dir * limit,
                0.,
                damage * ballistics::falloff(id, limit),
                true,
            )
        {
            self.player.hit = 0.16;
            self.player.hit_head = false;
            self.player.hit_kill = false;
        }
        if contact {
            self.burst(end, 5, color)
        }
        if id == "milho" && contact && self.player.burst == 1 {
            self.blast(
                end,
                MILHO_SPLASH
                    * if self.player.bonus_time > 0. {
                        1.15
                    } else {
                        1.
                    },
                damage * 0.67 * ballistics::falloff(id, end.distance(eye)),
                color,
                "blast",
                hits.first().map(|a| a.0),
            );
        }
    }
    pub(crate) fn tick_burn(&mut self, i: usize, dt: f32) {
        let caster = self.local_caster();
        let z = &mut self.enemies[i];
        if z.burn <= 0. || z.hp <= 0. || z.burn_owner != caster {
            return;
        }
        z.burn = (z.burn - dt).max(0.);
        z.dot = (z.dot - dt).max(0.);
        if z.burn > 0. && z.dot <= 0. {
            z.dot = 0.33;
            self.hit(i, if self.teams { 3.6 } else { 6. }, false, "dot");
        }
    }
    fn spray(&mut self, eye: Vec3, forward: Vec3, damage: f32) {
        let end = eye + forward * wall_distance(&self.world.obstacles, eye, forward, 11.5, 0.);
        let angle = ballistics::spread(self.hero, &self.player);
        let reach = 12.1;
        self.emit(
            "beam",
            Event {
                r: reach,
                value: angle,
                ..Event::ray(eye, end, "fire", "#ff8b26", Some(0))
            },
        );
        if self.result_left > 0. {
            return;
        }
        self.orchard_ignite(Target::Player, eye, forward, reach, angle);
        for i in 0..self.enemies.len() {
            let z = &self.enemies[i];
            if !z.valid() {
                continue;
            }
            let Some(point) = self.exposed_part(Target::Enemy(i), |point| {
                let delta = point - eye;
                let d = delta.length();
                (0.01..=reach).contains(&d)
                    && delta.dot(forward) / d >= (angle + (z.d.radius / d).min(1.)).cos()
                    && self.between(eye, point)
            }) else {
                continue;
            };
            let d = point.distance(eye);
            if self.hit(i, damage * ballistics::falloff("pimenta", d), false, "gun") > 0. {
                self.enemies[i].burn_owner = self.local_caster();
                self.enemies[i].burn =
                    self.enemies[i]
                        .burn
                        .max(if self.teams { 1.1 } else { 1.65 });
            }
        }
        let reach = eye.distance(end);
        if reach < 11.499 && self.result_left <= 0. {
            self.hit_cover(
                end,
                0.,
                damage * ballistics::falloff("pimenta", reach),
                true,
            );
        }
    }
    fn projectile(&mut self, eye: Vec3, dir: Vec3, damage: f32) {
        let spec = projectile_spec(&self.hero.id);
        let v = dir * spec.speed + Vec3::Y * spec.lift;
        let id = self.id();
        self.launch_projectile(
            Bullet {
                id,
                pos: eye,
                v,
                gravity: spec.gravity,
                kind: self.hero.id.clone(),
                splinters: self.hero.id == "bomba" && self.player.surge.active(),
                damage,
                life: spec.life,
                enemy: false,
                size: spec.size,
                source: eye,
                ..Default::default()
            },
            0,
        );
        // The hand camera's extra motes belong only to its owner. Remote
        // observers get the launch flash on the animated plant instead.
        self.emit(
            "burst",
            Event {
                source: "viewmodel".into(),
                pos: eye + dir * 0.95,
                n: 4,
                color: self.hero.color.clone(),
                ..Default::default()
            },
        );
    }
    pub(crate) fn launch_projectile(&mut self, mut bullet: Bullet, actor: u64) {
        bullet.shooter = Some(actor);
        self.emit(
            "launch",
            Event {
                id: bullet.id,
                actor: Some(actor),
                a: bullet.pos,
                b: bullet.v,
                r: bullet.size,
                name: bullet.kind.clone(),
                color: shot_color(&bullet.kind).into(),
                ..Default::default()
            },
        );
        self.bullets.push(bullet);
    }
    fn shot_ray(&mut self, spread: f32, offset: f32) -> Vec3 {
        let a = self.rand() * std::f32::consts::TAU;
        let r = self.rand().sqrt() * spread;
        // A replacement bot already aims from the muzzle, without a camera.
        let (yaw, pitch) =
            if self.sentry_view() && !(self.active_guest == Some(0) && self.garden_bot()) {
                let aim = self.sentry_bore();
                (aim.x.atan2(-aim.z), aim.y.clamp(-1., 1.).asin())
            } else {
                (self.player.yaw, self.player.pitch)
            };
        let yaw = yaw + offset + r * a.cos();
        let pitch = pitch + r * a.sin();
        direction(yaw, pitch)
    }
    pub(crate) fn chord(&mut self, actor: Target, eye: Vec3, dir: Vec3, damage: f32, accent: bool) {
        let friendly = self.target_friendly(actor);
        let reach = ballistics::range("roqueiro").limit;
        let color = if accent { "#ffcb60" } else { "#d993ff" };
        let end = eye + dir * wall_distance(&self.world.obstacles, eye, dir, reach, 0.);
        // The beam is only the aim axis. Send the actual cone to the renderer.
        const HALF_ANGLE: f32 = 0.30;
        self.emit(
            "beam",
            Event {
                value: HALF_ANGLE,
                r: reach,
                ..Event::ray(eye, end, "chord", color, Some(self.actor_id(actor)))
            },
        );
        if self.result_left > 0. {
            return;
        }
        self.hit_cover(
            end,
            0.,
            damage * ballistics::falloff("roqueiro", end.distance(eye)),
            friendly,
        );
        let mut hit = false;
        for victim in self.team_targets(!friendly) {
            if !self.target_alive(victim) || self.protected(victim) {
                continue;
            }
            let radius = if victim == Target::Player {
                0.38
            } else {
                let z = self.bot(victim);
                if !z.valid() {
                    continue;
                }
                z.d.radius
            };
            let Some(body) = self.exposed_part(victim, |point| {
                let delta = point - eye;
                let d = delta.length().max(0.01);
                d <= reach
                    && delta.dot(dir) / d >= (HALF_ANGLE + (radius / d).min(0.6)).cos()
                    && self.between(eye, point)
            }) else {
                continue;
            };
            hit = true;
            let amount = damage * ballistics::falloff("roqueiro", body.distance(eye));
            if let (Target::Player, Target::Enemy(i)) = (actor, victim) {
                self.hit(i, amount, false, "gun");
            } else {
                self.weapon_damage(actor, victim, amount, eye);
            }
            if accent && self.target_alive(victim) {
                self.push_target(victim, eye, 1.75);
            }
            self.burst(body, 6, color);
        }
        self.vanguard_chord(actor, accent, hit);
    }
    pub(crate) fn shoot(&mut self) {
        if self.vanguard_locked(0) { return; }
        self.artifact_attack(Target::Player);
        let h = self.hero;
        let id = h.id.as_str();
        let eye = self.eye();
        let forward = self.forward();
        let p = &mut self.player;
        let bonus = p.bonus_time > 0.;
        if self.mode != "treino" && !(id == "bambu" && bonus || id == "milho" && p.surge.active()) {
            p.ammo = p.ammo.saturating_sub(1)
        }
        let shell = id == "cacau" && p.alternate;
        let rifle = id == "maquinista" && p.alternate;
        let mut interval = if shell {
            0.52
        } else if rifle {
            0.68
        } else {
            h.rate
        };
        if id == "bambu" && bonus {
            interval *= 0.5
        }
        if id == "cacau" && !shell {
            interval *= 1.95 - 0.95 * p.spin
        }
        if id == "milho" && p.stance.active() {
            interval = bastion::KERNEL_INTERVAL;
        } else if let Some((count, pause)) = match id {
            "cacau" if shell => Some((3, 0.088)),
            "milho" => Some((3, 0.069)),
            "maracuja" => Some((2, 0.158)),
            _ => None,
        } {
            if p.burst == 0 {
                p.burst = count;
            }
            interval = if p.burst == 1 {
                interval - pause * (count - 1) as f32
            } else {
                pause
            };
        }
        p.gauge.begin_round();
        p.releases = p.releases.wrapping_add(1);
        p.rhythm = (p.rhythm + 1) % 3;
        let accent = p.rhythm == 0;
        if p.team_boost > 0. {
            interval *= TEAM_BOOST_INTERVAL;
        }
        interval *= p.surge.interval(id, p.alternate);
        p.next_shot = (p.next_shot + interval).max(0.02);
        p.kick = 1.;
        if self.result_left <= 0. {
            self.stats.shots += 1;
        }
        let damage = (if shell {
            28.
        } else if rifle {
            81.
        } else {
            h.damage
        }) * p.damage
            * ballistics::primary_scale(id, self.teams)
            * if id == "arqueiro" {
                0.43 + 0.57 * p.draw
            } else if accent && id == "maquinista" && !rifle {
                1.27
            } else {
                1.
            };
        let spread = ballistics::spread(h, p)
            * if accent && id == "maquinista" && !rifle {
                0.28
            } else {
                1.
            };
        self.emit(
            "shot",
            Event {
                name: id.into(),
                value: if rifle {
                    1.4
                } else if shell {
                    0.78
                } else {
                    h.kick
                },
                ..Default::default()
            },
        );
        if self.result_left <= 0. && self.help_shot() {
            return;
        }
        match id {
            "roqueiro" => self.chord(Target::Player, eye, forward, damage, accent),
            id if targeting::projectile_weapon(id) => {
                let ray = self.shot_ray(spread, 0.);
                self.projectile(eye, ray, damage)
            }
            "pimenta" => self.spray(eye, forward, damage),
            "maquinista" if rifle => {
                let ray = self.shot_ray(spread, 0.);
                self.beam_shot(eye, ray, damage, "sniper");
            }
            "maquinista" => {
                self.beam_shot(eye, forward, damage, "pellet");
                for _ in 0..7 {
                    let ray = self.shot_ray(spread, 0.);
                    self.beam_shot(eye, ray, damage, "pellet")
                }
            }
            _ => {
                let ray = self.shot_ray(spread, 0.);
                self.beam_shot(
                    eye,
                    ray,
                    damage,
                    match id {
                        "mergulhador" => "harpoon",
                        "bambu" | "medico" | "cartografo" | "orquidea" => id,
                        _ => "seed",
                    },
                );
                if id == "abacaxi" {
                    self.crown_volley(Target::Player, eye, ray);
                }
            }
        }
        self.player.burst = self.player.burst.saturating_sub(1);
    }
    fn pulse(&mut self, pos: Vec3, radius: f32) {
        for i in 0..self.enemies.len() {
            let z = &self.enemies[i];
            if z.valid()
                && z.spawn_protection <= 0.
                && dist(z.pos, pos) < radius
                && self.between(pos, z.center())
            {
                self.hit(
                    i,
                    if self.teams {
                        46.
                    } else {
                        78.
                    } * self.player.damage,
                    false,
                    "power",
                );
            }
        }
        self.ring(pos + Vec3::Y * 0.65, radius, "#ffe055");
        for j in 0..20 {
            let start = pos + Vec3::Y * 0.98;
            let dir = direction(
                j as f32 * std::f32::consts::PI / 10. + self.rand() * 0.13,
                0.,
            );
            let end = start + dir * wall_distance(&self.world.obstacles, start, dir, radius, 0.);
            self.beam(start, end, "spike", "#ffdb33", false);
        }
    }
    pub(crate) fn use_power(&mut self) {
        let h = self.hero;
        let c = &h.color;
        let pos = self.player.pos;
        let preview = self.power_preview();
        if !preview.valid {
            self.tip(preview.reason);
            return;
        }
        self.player.spawn_protection = 0.;
        if !matches!(h.id.as_str(), "pitaya" | "dioneia") {
            self.noise(self.player.pos, 18., true);
        }
        self.player.skill = 1.;
        self.emit(
            "cast",
            Event {
                name: h.id.clone(),
                pos: self.eye(),
                a: self.forward(),
                color: c.clone(),
                duration: 0.72,
                ..Default::default()
            },
        );
        self.player.power_cd = h.cool * self.player.cooldown;
        if !matches!(h.id.as_str(), "cacau" | "maquinista" | "dioneia") {
            self.tip(&h.skill);
            self.sound("power", 1.);
        }
        match h.id.as_str() {
            "hortela" | "pimenta" | "abacaxi" | "cebola" | "lavanda" => self.orchard_cast(&preview),
            "ferreiro" | "roqueiro" | "apicultor" | "marujo" | "cuspidor" | "ninja" => self.vanguard_cast(&preview),
            "arqueiro" | "lirio" | "pitaya" | "vitoria" => self.artifacts_cast(&preview),
            "maracuja" => self.field(
                "pollen",
                preview.center,
                preview.radius,
                preview.seconds,
                c,
                12.,
                0,
            ),
            "coco" => {
                self.deploy(preview.deployment.unwrap());
            }
            "medico" | "cartografo" => self.field(
                if h.id == "medico" { "plantao" } else { "baliza" },
                preview.center,
                preview.radius,
                preview.seconds,
                c,
                0.,
                0,
            ),
            "bananeira" => self.field(
                "peel",
                preview.center,
                preview.radius,
                preview.seconds,
                c,
                15.,
                0,
            ),
            "bambu" => {
                self.player.rhythm = 0;
                self.player.bonus_time = preview.seconds;
                self.player.ammo = self.player.clip;
                self.player.reload = 0.
            }
            "melancia" => {
                self.launch_salvo(preview.salvo, Target::Player);
            }
            "orquidea" => {
                self.player.bonus_time = ORCHID_WINDOW;
                self.player.vy = ORCHID_LAUNCH;
                self.player.grounded = false;
                self.field(
                    "updraft",
                    pos,
                    techniques::UPDRAFT_RADIUS,
                    techniques::UPDRAFT_LIFE,
                    c,
                    0.,
                    0,
                );
                self.ring(pos + Vec3::Y * 0.2, 1.8, c);
                self.burst(pos + Vec3::Y * 0.45, 14, c);
            }
            "cacau" | "maquinista" => self.toggle_equipment(),
            "dioneia" => self.enter_tunnel(),
            "milho" => self.plant_corn(Target::Player),
            "mergulhador" => {
                if let Some(i) = preview.enemy {
                    let movement = self.tether_motion(i);
                    self.cable_shot(
                        Target::Player,
                        Some(Target::Enemy(i)),
                        self.enemies[i].center(),
                        preview.seconds,
                        c,
                    );
                    self.enemies[i].displace(movement, true);
                    self.enemies[i].frozen = preview.seconds;
                    self.hit(i, if self.teams { 32. } else { 58. }, false, "power");
                    self.player.pull_target = Some(self.enemies[i].id);
                    self.player.pull_left = preview.seconds;
                    self.player.next_shot = self.player.next_shot.max(preview.seconds + 0.12);
                } else {
                    self.player.tide = preview.tide;
                    self.player.tow_target = Some(preview.tide.end());
                    self.player.tow_anchor = Some(preview.tide.anchor());
                    self.player.tow_left = TOW_SECONDS;
                    // The tether already blocks the trigger until release.
                    // Start its recovery there, including on an early Q.
                    self.cable_shot(Target::Player, None, preview.tide.anchor(), TOW_SECONDS, c);
                }
            }
            "geada" => self.field(
                "hail",
                preview.center,
                preview.radius,
                preview.seconds,
                c,
                21.,
                0,
            ),
            "bomba" => {
                let from = self.eye();
                self.field(
                    "keg",
                    preview.center,
                    preview.radius,
                    preview.seconds,
                    c,
                    if self.teams { 95. } else { 210. },
                    0,
                );
                let barrel = self.fields.last_mut().unwrap();
                barrel.thrown = Some(from);
                barrel.keg_apex = preview.keg_apex;
            }
            _ => {}
        }
    }
    pub(crate) fn enemy_projectile_speed(shot: &str) -> f32 {
        match shot {
            "slime" => 14.5,
            "bat" => 15.,
            "harpoon" => 25.,
            "arrow" => 28.,
            "honey" => 15.5,
            "beacon" => 20.,
            "spark" => 16.,
            "ice" => 14.,
            "cannon" => 16.8,
            "crystal" => 17.2,
            _ => 14.,
        }
    }
    pub(crate) fn shot_origin(&self, z: &Enemy, pos: Vec3, base: Vec3, to: Vec3) -> Vec3 {
        if z.kind != "arqueiro" || (to - base).length() < 1.75 {
            return base;
        }
        let forward = (to - base).normalize_or_zero();
        let right = Vec3::Y.cross(forward).normalize_or_zero();
        let grip = pos + Vec3::Y * (z.d.height * 0.727) + right * 0.30;
        let muzzle = grip + (to - grip).normalize_or_zero() * 1.07;
        if visible_segment(&self.world.obstacles, base, muzzle, 0.10) {
            muzzle
        } else {
            base
        }
    }
    pub(crate) fn enemy_shot(&mut self, index: usize, aim: Vec3, yaw_offset: f32) {
        let difficulty = [0.032, 0.021, 0.014][self.config.difficulty.min(2)];
        let deviation = (self.rand() * 2. - 1.) * difficulty;
        let elevation = (self.rand() * 2. - 1.) * difficulty * 0.52;
        let z = &self.enemies[index];
        let shot = z.d.shot.as_deref().unwrap_or("slime");
        let speed = Self::enemy_projectile_speed(shot);
        let a = z.pos + Vec3::Y * z.d.height * 0.64;
        let source = z.pos;
        let a = self.shot_origin(z, z.pos, a, aim);
        let dir = direction(
            (aim.x - a.x).atan2(a.z - aim.z) + yaw_offset + deviation,
            (aim.y - a.y).atan2(dist(a, aim).max(0.1)) + elevation,
        );
        let size = if z.d.boss { 0.23 } else { 0.17 };
        // A boss fires a fan with one central projectile. The lighter
        // fragments overlap near the muzzle, including on a direct hit.
        let damage = z.d.damage
            * if yaw_offset.abs() > 0.001 && z.d.boss {
                0.28
            } else {
                1.
            };
        let kind = shot.to_string();
        let actor = z.id;
        let id = self.id();
        self.launch_projectile(
            Bullet {
                id,
                pos: a,
                kind,
                size,
                life: 4.6,
                damage,
                enemy: true,
                v: dir * speed,
                gravity: 0.,
                source,
                team_owner: None,
                shooter: Some(actor),
                bounced: false,
                splinters: false,
            },
            actor,
        );
    }
    pub(crate) fn update_shots(&mut self, dt: f32) {
        for i in (0..self.bullets.len()).rev() {
            let mut b = self.bullets[i].clone();
            if self.active_guest.is_some() {
                if b.team_owner.is_some() || b.enemy {
                    continue;
                }
            } else if b.team_owner.is_some_and(|id| self.is_human_id(id)) {
                continue;
            }
            let step = dt.min(b.life.max(0.));
            b.v.y -= step * b.gravity;
            b.life -= step;
            let length = b.v.length();
            let d = length * step;
            let dir = b.v.normalize_or_zero();
            let mut nearest =
                wall_distance(&self.world.obstacles, b.pos, dir, d + 0.001, b.size * 0.55);
            let mut target = None;
            let mut enemy = None;
            if let Some(owner) = b.team_owner {
                if let Some(actor) = self.source_actor(owner, !b.enemy) {
                    (nearest, target) =
                        self.team_body_contact(actor, b.pos, dir, nearest, b.size * 0.55);
                }
            } else if b.enemy {
                let targets: &[Target] = if self.duo_garden() {
                    &[Target::Player, Target::Ally(0), Target::Core]
                } else if self.mode == "defesa" {
                    &[Target::Player, Target::Core]
                } else {
                    &[Target::Player]
                };
                for &obj in targets {
                    let p = obj != Target::Core;
                    if p && !self.target_alive(obj) {
                        continue;
                    }
                    let n = body_distance(
                        b.pos,
                        dir,
                        self.target_pos(obj),
                        (if p { 0.38 } else { 0.74 }) + b.size,
                        self.target_hit_height(obj) + if p { 0.08 } else { 0. },
                        nearest,
                    );
                    if n < nearest {
                        target = Some(obj);
                        nearest = n
                    }
                }
            } else {
                (nearest, enemy) = self.projectile_contact(b.pos, dir, d, b.size);
            }
            let block = self.shot_block(b.pos, dir, nearest.min(d + 0.00001), b.size * 0.55, !b.enemy)
                .filter(|(range,_)| *range <= d);
            if let Some((range, _)) = block {
                nearest = range;
                target = None;
                enemy = None;
            }
            if nearest > d {
                target = None;
                enemy = None;
            }
            let start = b.pos;
            let point = b.pos + dir * nearest.min(d);
            b.pos = point;
            if b.kind == "bananeira"
                && block.is_none()
                && !b.bounced
                && target.is_none()
                && enemy.is_none()
                && nearest <= d
                && b.v.y < 0.
                && point.y <= b.size * 0.56 + 0.008
                && b.life > 0.
            {
                self.emit(
                    "contact",
                    Event {
                        id: b.id,
                        pos: point,
                        ..Default::default()
                    },
                );
                b.bounced = true;
                b.pos.y = b.size * 0.56 + 0.012;
                b.v = flat(b.v) * 0.52 + Vec3::Y * (-b.v.y * 0.52).clamp(2.2, 4.6);
                self.bullets[i] = b;
                self.burst(point, 4, "#fcee69");
                continue;
            }
            if nearest > d && b.life > 0. && self.world.inside_projectile_bounds(point) {
                self.bullets[i] = b;
                continue;
            }
            self.bullets.remove(i);
            // The renderer still needs the final segment when a projectile
            // expires in air. Only a real collision or a live fuse has an
            // impact. Team shots and horde shots require physical contact.
            let missed = nearest > d
                && (b.team_owner.is_some()
                    || b.enemy
                    || b.kind == "arqueiro"
                    || ballistics::falloff(&b.kind, b.source.distance(point)) <= 0.);
            self.emit(
                "contact",
                Event {
                    id: b.id,
                    pos: point,
                    missed,
                    ..Default::default()
                },
            );
            if missed {
                continue;
            }
            let color = shot_color(&b.kind);
            if self.result_left > 0. {
                let radius = match b.kind.as_str() {
                    "cebola" | "cuspidor" => Some(acid_radius(&b.kind)),
                    "bomba" => Some(techniques::PRIMARY_BARREL_RADIUS),
                    kind => fruit_radius(kind),
                };
                if let Some(radius) = radius {
                    self.blast(point, radius, 0., color, "blast", None);
                } else {
                    self.burst(point, 5, color);
                }
                continue;
            }
            // A barrier absorbs the round, including the explosive payload.
            // Explosives hitting other devices still resolve their blast below.
            if let Some((_, object)) = block {
                let shield = matches!(
                    object,
                    special::ShotBlock::Device(artifacts::ArtifactContact::Leaf(_))
                );
                if shield || b.enemy || b.team_owner.is_some() || b.kind == "arqueiro" {
                    let scale = if b.enemy && b.team_owner.is_none() {
                        self.d.damage
                    } else {
                        ballistics::falloff(&b.kind, b.source.distance(point))
                    };
                    self.hit_block(object, b.damage * scale, !b.enemy, b.source);
                    self.burst(point, 5, color);
                    continue;
                }
            }
            let struck = target.or_else(|| enemy.map(Target::Enemy));
            if let Some(victim) = struck {
                let attacker = b.shooter.or(b.team_owner).or_else(|| (!b.enemy).then_some(0));
                if self.target_friendly(victim) == b.enemy && self.catch_round(victim, attacker, b.source, &b.kind) {
                    self.burst(point, 4, "#ffd369");
                    continue;
                }
            }
            if let Some(owner) = b.team_owner {
                // The first body or piece of cover stops the shot. Retain
                // team damage, friendly fire rules and credit at impact.
                let damage = b.damage * ballistics::falloff(&b.kind, b.source.distance(point));
                if let Some(actor) = self.source_actor(owner, !b.enemy) {
                    // A friendly body still intercepts a round in flight. It
                    // must not become a trigger for splash behind that body.
                    let blocked = target.is_some_and(|t| self.target_friendly(t) != b.enemy);
                    if !blocked && damage > 0. {
                        if b.kind == "bomba" {
                            self.stick_barrel(point, damage, owner, Some(!b.enemy), b.splinters);
                            continue;
                        }
                        if let Some(victim) = target {
                            self.weapon_damage(actor, victim, damage, b.source);
                            if b.kind == "coco" && self.target_alive(victim) {
                                self.push_target(victim, b.source, 1.1);
                            }
                        }
                        if matches!(b.kind.as_str(), "cebola" | "cuspidor") {
                            self.acid_pool(&b, point, color);
                        }
                        if let Some(radius) = fruit_radius(&b.kind) {
                            self.bot_splash(actor, point, damage * 0.75, target, radius, color);
                        } else if target.is_none() {
                            self.hit_cover(point, b.size * 0.55, damage, !b.enemy);
                        }
                    }
                }
                self.burst(point, 7, color);
                continue;
            }
            if !b.enemy {
                let mult = ballistics::falloff(&b.kind, b.source.distance(point));
                if mult <= 0. {
                    self.burst(point, 5, color);
                    continue;
                }
                b.damage *= mult;
            }
            if b.enemy && target.is_none() && nearest <= d {
                self.hit_cover(point, b.size * 0.55, b.damage * self.d.damage, false);
            }
            if b.enemy {
                if let Some(obj) = target {
                    self.harm(
                        obj,
                        b.damage,
                        b.source,
                        matches!(b.kind.as_str(), "ice" | "crystal" | "honey"),
                    )
                }
                self.burst(point, 8, color);
            } else if b.kind == "arqueiro" {
                if let Some(j) = enemy {
                    let head = self
                        .body_hits(start, dir, d + 1.3, b.size)
                        .iter()
                        .any(|&(i, _, head)| i == j && head);
                    self.hit_from(j, b.damage, head, "gun", Some(b.source));
                } else if nearest <= d {
                    self.hit_cover(point, b.size, b.damage, true);
                }
                self.burst(point, 5, color);
            } else if b.kind == "bomba" {
                self.stick_barrel(point, b.damage, 0, None, b.splinters);
            } else if let Some(radius) = fruit_radius(&b.kind) {
                self.blast(point, radius, b.damage, color, "blast", None);
                if let Some(j) = enemy {
                    if b.kind == "coco" && self.enemies[j].spawn_protection <= 0. {
                        self.enemies[j].displace(flat(dir).normalize_or_zero() * 1.1, false);
                    }
                    self.hit_from(
                        j,
                        b.damage * if self.teams { 0.2 } else { 0.35 },
                        false,
                        "gun",
                        Some(b.source),
                    );
                }
            } else {
                self.acid_pool(&b, point, color);
            }
        }
    }
    fn acid_pool(&mut self, b: &Bullet, point: Vec3, color: &str) {
        let radius = acid_radius(&b.kind);
        // Team AI already dealt its direct hit before laying down the pool.
        if b.team_owner.is_none() {
            self.blast(point, radius, b.damage, color, "blast", None);
        }
        let (life, dps) = if b.kind == "cuspidor" {
            (2.35, 15.)
        } else {
            (1.65, 12.)
        };
        let scale = if b.team_owner.is_some() {
            0.4
        } else if self.teams {
            1.
        } else {
            1.42
        };
        let dps = dps * scale * ballistics::falloff(&b.kind, b.source.distance(point));
        self.field(
            "acid",
            point,
            radius,
            life,
            color,
            dps,
            b.team_owner.unwrap_or(0),
        );
        if b.team_owner.is_some() {
            let pool = self.fields.last_mut().unwrap();
            pool.bot_side = Some(!b.enemy);
            pool.tick = 0.38;
        }
    }

    // One pulse per victim even if multiple players and bots cover the same ground.
    pub(crate) fn acid_contact(&mut self, victim: Target, pool: &Field, onion: bool) -> bool {
        if self.protected(victim) || !pool.reaches_floor(self.target_pos(victim)) {
            return false;
        }
        let now = self.time;
        let until = now + 0.325;
        let (conditions, shield, slow) = if victim == Target::Player {
            let p = &mut self.player;
            if now < p.conditions.acid_until {
                return false;
            }
            (&mut p.conditions, &mut p.shield, &mut p.slow)
        } else {
            let z = self.bot_mut(victim);
            if now < z.acid_until.max(z.conditions.acid_until) {
                return false;
            }
            z.acid_until = until;
            z.poison = 1.25;
            (&mut z.conditions, &mut z.shield, &mut z.slow)
        };
        conditions.acid_until = until;
        if onion {
            *shield = (*shield - 11.).max(0.);
        } else {
            // Bot fields pulse every 0.4 s. Like mist and swarm, leave
            // a window to move at full speed between pulses.
            *slow = slow.max(if pool.bot_side.is_some() { 0.18 } else { 0.58 });
        }
        true
    }

    fn stick_barrel(&mut self, point: Vec3, damage: f32, owner: u64, side: Option<bool>, splinters: bool) {
        self.field(
            "keg",
            point,
            techniques::PRIMARY_BARREL_RADIUS,
            0.50,
            shot_color("bomba"),
            damage * 1.1,
            owner,
        );
        let barrel = self.fields.last_mut().unwrap();
        // Keep the impact height even on a roof. Only a thrown Q barrel
        // carries submunitions, so primary ammo leaves 'thrown' empty.
        barrel.pos = point;
        barrel.splinters = splinters;
        barrel.bot_side = side;
    }

    pub(crate) fn update_fields(&mut self, dt: f32) {
        for i in (0..self.fields.len()).rev() {
            if self.result_left > 0. {
                break;
            }
            let area = &self.fields[i];
            if area.bot_side.is_some()
                || self.is_human_id(area.owner)
                || (self.active_guest.is_some() && area.owner != 0)
            {
                continue;
            }
            let mut f = self.fields[i].clone();
            f.life -= dt;
            f.tick -= dt;
            if self.tick_technique(&mut f, dt) {
                self.store_field(i, f);
                continue;
            }
            match f.kind.as_str() {
                "warning" => {
                    if !self
                        .enemies
                        .iter()
                        .any(|z| z.id == f.owner && z.hp > 0. && z.wind > 0.)
                    {
                        f.life = 0.
                    }
                }
                "keg" => {
                    if f.life <= 0. {
                        self.blast(f.pos, f.r, f.damage, &f.color, "blast", None);
                        if self.result_left <= 0. {
                            if f.primary_barrel() && f.splinters {
                                self.keg_splinters(Target::Player, f.pos);
                            } else {
                                self.split_keg(&f);
                            }
                        }
                    }
                }
                "pulse" => {
                    if f.life <= 0. {
                        self.pulse(f.pos, f.r)
                    }
                }
                "mine" => {
                    if f.life < f.max - 0.28
                        && self.enemies.iter().any(|z| {
                            z.valid()
                                && dist(z.pos, f.pos) < 2.65
                                && self.between(f.pos, z.center())
                        })
                    {
                        self.blast(f.pos, f.r, f.damage, &f.color, "blast", None);
                        f.life = 0.;
                    }
                }
                "danger" | "spires" => {
                    if f.life <= 0. {
                        self.blast_cover(f.pos + Vec3::Y * 0.8, f.r, f.damage, false);
                        if dist(self.player.pos, f.pos) < f.r
                            && self.player.pos.y < 1.1
                            && self.between(f.pos, self.eye())
                        {
                            self.harm(Target::Player, f.damage, f.pos, f.kind == "spires")
                        }
                        if self.duo_garden() && self.target_alive(Target::Ally(0)) {
                            let other = self.allies[0].pos;
                            if dist(other, f.pos) < f.r
                                && other.y < 1.1
                                && self.between(f.pos, other + Vec3::Y * 1.6)
                            {
                                self.harm(Target::Ally(0), f.damage, f.pos, f.kind == "spires");
                            }
                        }
                        if self.mode == "defesa"
                            && dist(self.core.pos, f.pos) < f.r
                            && self.between(f.pos, self.core.pos)
                        {
                            self.harm(Target::Core, f.damage * 0.6, f.pos, false)
                        }
                        self.emit(
                            "explosion",
                            Event {
                                pos: f.pos + Vec3::Y * 0.31,
                                r: f.r,
                                color: f.color.clone(),
                                ..Default::default()
                            },
                        );
                    }
                }
                _ if f.tick <= 0. => {
                    f.tick = 0.34;
                    match f.kind.as_str() {
                        "rain" | "arrows" => {
                            let a = self.rand() * std::f32::consts::TAU;
                            let s = self.rand().sqrt() * f.r * 0.82;
                            let pos = f.pos + Vec3::new(a.cos() * s, 0., a.sin() * s);
                            let (start, impact) = self.rain_impact(pos);
                            self.beam(start, impact, "sniper", &f.color, false);
                            self.blast(
                                impact,
                                if f.kind == "arrows" {
                                    ARROW_BLAST
                                } else {
                                    RAIN_BLAST
                                },
                                f.damage,
                                &f.color,
                                "blast",
                                None,
                            );
                        }
                        "heal" => {
                            if self.target_alive(Target::Player)
                                && dist(self.player.pos, f.pos) <= f.r
                                && self.between(f.pos, self.eye())
                            {
                                self.player.hp = (self.player.hp + 9.).min(self.player.hp_max)
                            }
                            for j in 0..self.allies.len() {
                                let a = &self.allies[j];
                                if a.valid()
                                    && dist(a.pos, f.pos) <= f.r
                                    && visible_segment(
                                        &self.world.obstacles,
                                        f.pos + Vec3::Y * 0.5,
                                        a.center(),
                                        0.,
                                    )
                                {
                                    self.restore_by(Some(Target::Player), Target::Ally(j), 9.);
                                }
                            }
                            if self.mode == "defesa"
                                && dist(self.core.pos, f.pos) <= f.r
                                && self.between(f.pos, self.target_body(Target::Core))
                            {
                                self.restore_by(Some(Target::Player), Target::Core, 7.);
                            }
                            self.burst(f.pos + Vec3::Y * 0.24, 5, &f.color);
                        }
                        _ => {
                            for j in 0..self.enemies.len() {
                                let z = &self.enemies[j];
                                if !z.valid()
                                    || z.spawn_protection > 0.
                                    || dist(z.pos, f.pos) >= f.r
                                    || !self.between(f.pos, z.center())
                                {
                                    continue;
                                }
                                let caster = self.local_caster();
                                let human = self.is_partner(Target::Enemy(j));
                                let z = &mut self.enemies[j];
                                match f.kind.as_str() {
                                    "fire" => {
                                        z.burn_owner = caster;
                                        z.burn = if self.teams { 1.36 } else { 1.85 };
                                    }
                                    "acid" => {
                                        if !self.acid_contact(
                                            Target::Enemy(j),
                                            &f,
                                            self.hero.id == "cebola",
                                        ) {
                                            continue;
                                        }
                                    }
                                    "peel" => {
                                        z.step_on_peel(self.time, 1.25, 0.46, human);
                                    }
                                    "steam" | "swarm" => z.slow = 0.76,
                                    _ => {
                                        z.slow = 0.95;
                                        z.poison = 1.7
                                    }
                                }
                                self.hit(j, f.damage * f.tick, false, "dot");
                            }
                        }
                    }
                }
                _ => {}
            }
            self.store_field(i, f);
        }
    }
}

#[cfg(test)]
mod shot_events {
    use super::*;

    fn arena(plant: &str) -> Game {
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                plant: plant.into(),
                ..Default::default()
            },
            13,
        );
        g.events.clear();
        g.enemies.clear();
        g.bullets.clear();
        g.world.obstacles.clear();
        g
    }

    #[test]
    fn sentry_fires_from_the_plant_even_when_the_shoulder_can_see_over_cover() {
        let mut g = arena("milho");
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        g.plant_corn(Target::Player);
        g.player.stance.blend = 1.;
        let eye = g.eye();
        let lens = eye + g.sentry_boom() * g.sentry_arm();
        let sight = g.sentry_direction(lens);
        let center = lens + sight * ((-3. - lens.z) / sight.z);
        let target = g.add_enemy("marujo", flat(center));
        g.enemies[target].spawn_protection = 0.;
        let hp = g.enemies[target].hp;
        // The old uncorrected trajectory would miss this close target.
        assert!(g.body_hits(eye, g.forward(), 10., 0.016).is_empty());
        let bore = g.shot_ray(0., 0.);
        let point = g.ability_aim_point();
        assert!(point.z > -3. && point.z < -2.);
        assert!(bore.dot((point - eye).normalize()) > 0.99999);
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -1.,
            w: 3.,
            d: 0.14,
            h: 1.03,
            base: 0.,
            shape: 0,
        });
        assert!(visible_segment(&g.world.obstacles, lens, center, 0.));
        assert!(g.ability_aim_point().z > -1.);
        g.shoot();
        assert_eq!(g.enemies[target].hp, hp);
        let beam = g.events.iter().find(|e| e.kind == "beam").unwrap();
        assert_eq!(beam.a, eye);
        assert!(beam.b.z > -1. && beam.b.z < -0.8);
        g.world.obstacles.clear();
        g.shoot();
        assert!(g.enemies[target].hp < hp);
    }

    #[test]
    fn sentry_ignores_foes_behind_the_barrel() {
        let mut g = arena("milho");
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        g.plant_corn(Target::Player);
        g.player.stance.blend = 1.;
        let aim = g.sentry_bore();
        let lens = g.eye() + g.sentry_boom() * g.sentry_arm();
        let i = g.add_enemy("marujo", flat(lens + g.sentry_direction(lens) * 1.8));
        assert!(g.enemies[i].pos.z > 1.);
        assert_eq!(g.sentry_bore(), aim);
        assert!(aim.dot(g.forward()) > 0.98);
    }

    #[test]
    fn horde_rounds_clear_a_lowered_stance_but_still_hit_the_base() {
        for plant in ["dioneia", "milho"] {
            let mut g = arena(plant);
            g.player.pos = Vec3::ZERO;
            g.player.stance.blend = 1.;
            for (y, missed) in [(1.45, true), (0.5, false)] {
                let from = Vec3::new(0., y, -1.);
                g.bullets.push(Bullet {
                    pos: from,
                    source: from,
                    enemy: true,
                    v: Vec3::Z * 20.,
                    life: 0.1,
                    kind: "slime".into(),
                    damage: 10.,
                    size: 0.1,
                    ..Default::default()
                });
                g.events.clear();
                g.update_shots(0.1);
                let contact = g.events.iter().find(|e| e.kind == "contact").unwrap();
                assert_eq!(contact.missed, missed, "{plant} at {y}");
            }
        }
    }

    #[test]
    fn projectile_events_preserve_a_shot_that_hits_cover_in_its_first_tick() {
        let mut g = arena("melancia");
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.40,
            w: 2.,
            d: 0.1,
            base: 0.,
            h: 3.,
            shape: 0,
        });
        let origin = Vec3::Y * 1.5;
        g.projectile(origin, Vec3::Z, 20.);
        let bullet = g.bullets[0].clone();
        let launch = g.events.iter().find(|e| e.kind == "launch").unwrap();
        assert_eq!(launch.actor, Some(0));
        assert_eq!(launch.id, bullet.id);
        assert_eq!(launch.a, origin);
        assert_eq!(launch.b, bullet.v);
        assert_eq!(launch.r, bullet.size);
        assert_eq!(launch.name, bullet.kind);
        assert_eq!(launch.color, shot_color(&bullet.kind));

        let dt = 1. / 45.;
        let v = bullet.v - Vec3::Y * bullet.gravity * dt;
        let (distance, target) =
            g.projectile_contact(origin, v.normalize(), v.length() * dt, bullet.size);
        assert!(target.is_none() && distance < v.length() * dt);
        g.update_shots(dt);
        assert!(g.bullets.is_empty());
        let contact = g.events.iter().find(|e| e.kind == "contact").unwrap();
        assert_eq!(contact.id, bullet.id);
        assert!(contact.pos.distance(origin + v.normalize() * distance) < 1e-5);
    }

    #[test]
    fn acid_impact_and_residue_share_a_small_radius() {
        for (kind, radius) in [("cebola", 1.25), ("cuspidor", 1.05)] {
            let mut g = arena("cebola");
            let outside = g.add_enemy("marujo", Vec3::X * 2.);
            g.enemies[outside].spawn_protection = 0.;
            let hp = g.enemies[outside].hp;
            g.projectile(Vec3::Y * 0.24, Vec3::NEG_Y, 20.);
            g.bullets[0].kind = kind.into();
            g.update_shots(1. / 45.);
            let impact = g.events.iter().find(|e| e.kind == "explosion").unwrap();
            let pool = g.fields.iter().find(|f| f.kind == "acid").unwrap();
            assert_eq!((impact.r, pool.r), (radius, radius), "{kind}");
            assert_eq!(g.enemies[outside].hp, hp);
            let pos = pool.pos;
            g.enemies[outside].pos = pos + Vec3::X * (radius + 0.01);
            let inside = g.add_enemy("marujo", pos - Vec3::X * (radius - 0.01));
            g.enemies[inside].spawn_protection = 0.;
            let before = g.enemies[inside].hp;
            g.update_fields(0.04);
            assert!(g.enemies[inside].hp < before, "{kind}");
            assert_eq!(g.enemies[outside].hp, hp, "{kind}");
        }
    }

    #[test]
    fn bouncing_projectile_reports_its_contact_without_relaunching() {
        let mut g = arena("bananeira");
        g.projectile(Vec3::Y * 0.24, Vec3::NEG_Y, 20.);
        let id = g.bullets[0].id;
        let dt = 1. / 45.;
        g.update_shots(dt);
        assert_eq!(g.bullets.len(), 1);
        assert!(g.bullets[0].bounced && g.bullets[0].v.y > 0.);
        let contact = g.events.iter().find(|e| e.kind == "contact").unwrap();
        assert_eq!(contact.id, id);
        assert!(contact.pos.y < 0.1);
        g.update_shots(dt);
        assert_eq!(g.events.iter().filter(|e| e.kind == "launch").count(), 1);
        assert_eq!(g.events.iter().filter(|e| e.kind == "contact").count(), 1);
    }

    #[test]
    fn expiring_projectile_uses_only_its_remaining_flight_time() {
        for life in [0.01_f32, 0., -0.01] {
            let mut g = arena("arqueiro");
            let origin = Vec3::Y * 1.5;
            let velocity = Vec3::Z * 20.;
            let gravity = 12.;
            g.bullets.push(Bullet {
                pos: origin,
                source: origin,
                v: velocity,
                gravity,
                life,
                kind: "arqueiro".into(),
                ..Default::default()
            });
            g.update_shots(1. / 45.);
            assert!(g.bullets.is_empty());
            let step = life.max(0.);
            let expected = origin + (velocity - Vec3::Y * gravity * step) * step;
            let contact = g.events.iter().find(|e| e.kind == "contact").unwrap();
            assert!(contact.pos.distance(expected) < 1e-5);
        }
    }

    #[test]
    fn expiring_projectiles_only_flash_on_contact_or_real_detonation() {
        for (kind, enemy, owner, explodes) in [
            ("arqueiro", false, None, false),
            ("ice", true, None, false),
            ("bomba", true, Some(42), false),
            ("melancia", false, Some(42), false),
            ("melancia", false, None, true),
        ] {
            let mut g = arena("melancia");
            let origin = Vec3::Y * 4.;
            g.events.clear();
            g.bullets.push(Bullet {
                id: 3,
                pos: origin,
                source: origin,
                v: Vec3::Z * 16.,
                life: 0.01,
                kind: kind.into(),
                team_owner: owner,
                damage: 24.,
                size: 0.07,
                enemy,
                ..Default::default()
            });
            g.update_shots(1. / 45.);
            assert!(g.bullets.is_empty());
            let end = g.events.iter().find(|e| e.kind == "contact").unwrap();
            assert_eq!(end.missed, !explodes, "{kind} owner {owner:?}");
            assert_eq!(g.events.iter().any(|e| e.kind == "explosion"), explodes);
            if !explodes {
                assert!(!g
                    .events
                    .iter()
                    .any(|e| matches!(e.kind.as_str(), "ring" | "burst")));
            }
        }
    }

    #[test]
    fn arrow_cannot_hit_a_body_beyond_its_remaining_flight_distance() {
        for offset in [-0.01_f32, 0.0005, 0.12] {
            let mut g = arena("arqueiro");
            let origin = Vec3::Y;
            let target = g.add_enemy("marujo", Vec3::ZERO);
            let hp = g.enemies[target].hp;
            let size = 0.05;
            let reach = 0.25;
            let radius = g.enemies[target].d.radius * 1.055 + size;
            g.enemies[target].pos = Vec3::Z * (reach + radius + offset);
            g.bullets.push(Bullet {
                pos: origin,
                source: origin,
                v: Vec3::Z * 25.,
                life: 0.01,
                kind: "arqueiro".into(),
                damage: 20.,
                size,
                ..Default::default()
            });
            g.update_shots(1. / 45.);
            assert!(g.bullets.is_empty());
            assert_eq!(g.enemies[target].hp < hp, offset < 0.);
            assert_eq!(
                g.events
                    .iter()
                    .find(|e| e.kind == "contact")
                    .unwrap()
                    .missed,
                offset >= 0.
            );
        }
    }

    #[test]
    fn empty_range_is_not_an_impact_and_a_flame_can_reach_past_a_central_pillar() {
        let mut g = arena("abacaxi");
        g.beam_shot(Vec3::Y, Vec3::Z, 10., "seed");
        assert!(g.events.iter().find(|e| e.kind == "beam").unwrap().missed);
        g.events.clear();
        let pillar = Obstacle {
            x: 0.,
            z: 3.,
            w: 0.48,
            d: 0.35,
            h: 4.,
            base: 0.,
            shape: 0,
        };
        g.world.obstacles.push(pillar.clone());
        g.beam_shot(Vec3::Y, Vec3::Z, 10., "seed");
        assert!(!g.events.iter().find(|e| e.kind == "beam").unwrap().missed);
        g.world.obstacles.clear();
        g.events.clear();
        let hit = g.add_enemy("marujo", Vec3::Z * 7.);
        let before = g.enemies[hit].hp;
        g.beam_shot(Vec3::Y, Vec3::Z, 10., "seed");
        assert!(g.enemies[hit].hp < before);
        assert!(!g.events.iter().find(|e| e.kind == "beam").unwrap().missed);

        let mut g = arena("pimenta");
        g.world.obstacles.push(pillar);
        let direct = g.add_enemy("marujo", Vec3::Z * 7.);
        let side = g.add_enemy("marujo", Vec3::new(1.42, 0., 7.));
        let before = [g.enemies[direct].hp, g.enemies[side].hp];
        g.spray(Vec3::Y, Vec3::Z, 12.);
        let flame = g
            .events
            .iter()
            .find(|e| e.style == "fire" && e.kind == "beam")
            .unwrap();
        assert!(flame.b.z < 3. && flame.r > 11. && flame.value > 0.20);
        assert_eq!(g.enemies[direct].hp, before[0]);
        assert!(g.enemies[side].hp < before[1]);
    }

    #[test]
    fn player_weapon_beam_keeps_its_identity_and_world_effects_do_not() {
        let mut g = arena("abacaxi");
        g.beam(Vec3::Y, Vec3::Z, "seed", "#ffffff", true);
        g.beam(Vec3::Y, Vec3::Z, "spark", "#ffffff", false);
        assert_eq!(g.events[0].actor, Some(0));
        assert!(g.events[0].gun);
        assert_eq!(g.events[1].actor, None);
        assert!(!g.events[1].gun);
    }
}
