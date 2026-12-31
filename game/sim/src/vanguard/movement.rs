use super::*;

const SLIDE_SPEED: f32 = SLIDE_REACH / SLIDE_TIME;
const MOVEMENT_STEP: f32 = 0.18;

impl Game {
    /// The forecast and the real drive use exactly the same swept ground
    /// steps, including stairs, base restrictions and a wall-induced stop.
    fn drive_step(&self, a: Target, from: Vec3, dir: Vec3, distance: f32) -> (Vec3, bool) {
        let (radius, height) = size(self, a);
        let mut to = from;
        if a == Target::Player || self.is_partner(a) {
            self.world.move_player_step(
                &mut to, dir * distance, self.base_index(!self.target_friendly(a)), true,
            );
        } else {
            self.world
                .move_ground_body(&mut to, dir * distance, radius, height);
        }
        if self.sheltered(to, !self.target_friendly(a)) || (to.y - from.y).abs() > 0.36 {
            return (from, true);
        }
        let movement = flat(to - from);
        let advance = movement.dot(dir).clamp(0., distance);
        let flank = (movement - dir * advance).length();
        // Sliding around an obstacle would change the committed heading.
        // Keep the component along the intended path, if it still fits.
        if flank > 0.018 {
            let direct = from + dir * advance + Vec3::Y * (to.y - from.y);
            if self.world.can_stand_height(direct, radius, height) {
                to = direct;
            } else {
                return (from, true);
            }
        }
        let stopped = advance < distance - 0.015 || flank > 0.018;
        (to, stopped)
    }

    fn drive_forecast(&self, a: Target, dir: Vec3, reach: f32) -> Vec<Vec3> {
        let mut path = vec![self.target_pos(a)];
        let count = (reach / MOVEMENT_STEP).ceil() as usize;
        for i in 0..count {
            let from = *path.last().unwrap();
            let (to, stop) = self.drive_step(
                a,
                from,
                dir,
                (reach - i as f32 * MOVEMENT_STEP).min(MOVEMENT_STEP),
            );
            if to.distance(from) > 0.001 {
                path.push(to);
            }
            if stop {
                break;
            }
        }
        path
    }

    pub(super) fn movement_preview(&self, forge: bool) -> PowerPreview {
        let a = Target::Player;
        let dir = facing(self, a);
        let (prepare, rush, recover, drive) = rush_timing(self, a);
        let reach = if forge { drive } else { SLIDE_REACH };
        let path = self.drive_forecast(a, dir, reach);
        let end = *path.last().unwrap();
        let radius = if forge { 0.85 } else { 1.25 };
        let mut p = PowerPreview::new(
            end,
            radius,
            if forge {
                prepare + rush + recover
            } else {
                SLUDGE_TIME
            },
            if forge { "investida" } else { "deslize" },
            true,
        );
        p.paths
            .push(path.iter().map(|p| *p + Vec3::Y * 0.12).collect());
        p.centers.push(end);
        if !self.player.grounded || self.player.dash > 0. || self.vanguard_locked(0) {
            return p.invalid("Volte ao chão para preparar a investida.");
        }
        if flat(end - self.player.pos).length() < 0.22 {
            return p.invalid("Não há espaço para avançar.");
        }
        p
    }

    fn drive_actor(&mut self, a: Target, to: Vec3, velocity: Vec3) {
        if a == Target::Player {
            self.player.pos = to;
            self.player.velocity = velocity;
        } else {
            let z = self.bot_mut(a);
            z.pos = to;
            z.velocity = velocity;
        }
    }

    pub(super) fn start_forge(&mut self, a: Target, dir: Vec3) {
        let owner = self.actor_id(a);
        let friendly = self.target_friendly(a);
        self.vanguard.rushes.retain(|r| r.owner != owner);
        self.vanguard.rushes.push(ForgeRush {
            owner,
            friendly,
            origin: self.target_pos(a),
            direction: dir,
            phase: ForgePhase::Prepare,
            elapsed: 0.,
            distance: 0.,
            wall: false,
            hits: vec![],
        });
    }

    fn forge_hits(&mut self, q: &mut ForgeRush, from: Vec3, to: Vec3, shadow: bool) {
        let lane = flat(to - from);
        let length = lane.length_squared().max(0.0001);
        let lateral = Vec3::new(q.direction.z, 0., -q.direction.x);
        for victim in self.team_targets(!q.friendly) {
            if !self.target_alive(victim) || self.protected(victim) {
                continue;
            }
            let id = self.actor_id(victim);
            if q.hits.contains(&id) {
                continue;
            }
            let p = self.target_pos(victim);
            let u = (flat(p - from).dot(lane) / length).clamp(0., 1.);
            let contact = from.lerp(to, u);
            let (radius, height) = size(self, victim);
            if (p.y - contact.y).abs() > height.min(1.3)
                || flat(p - contact).length() > 0.78 + radius
                || !clear(self, contact + Vec3::Y * 0.9, self.target_body(victim))
            {
                continue;
            }
            q.hits.push(id);
            self.skill_damage(
                q.owner,
                q.friendly,
                victim,
                if shadow { if self.teams { 52. } else { 72. } } else if self.teams { 60. } else { 78. },
                contact,
            );
            if !shadow && self.target_alive(victim) {
                let side = flat(p - contact).dot(lateral);
                let sign = if side.abs() > 0.035 {
                    side.signum()
                } else if id % 2 == 0 {
                    1.
                } else {
                    -1.
                };
                self.push_target(victim, p - lateral * sign, 2.9);
            }
            self.burst(self.target_body(victim), 9, if shadow { "#b4c4ff" } else { "#ffc366" });
        }
    }

    pub(super) fn tick_forge(&mut self, dt: f32) {
        let mut active = std::mem::take(&mut self.vanguard.rushes);
        for mut q in active.drain(..) {
            let Some(a) = owns(self, q.owner, q.friendly) else {
                continue;
            };
            let (prepare, rush, recover, reach) = rush_timing(self, a);
            let shadow = ninja(self, a);
            let speed = reach / rush;
            let mut remaining = dt;
            let mut finished = false;
            while remaining > 0.000001 {
                let duration = match q.phase {
                    ForgePhase::Prepare => prepare,
                    ForgePhase::Advance => rush,
                    ForgePhase::Recover => recover,
                };
                let step = remaining.min((duration - q.elapsed).max(0.));
                let mut stop = false;
                if q.phase == ForgePhase::Prepare {
                    // A human can turn during the wind-up. The current
                    // heading is frozen when the hammer starts moving.
                    q.origin = self.target_pos(a);
                    q.direction = facing(self, a);
                } else if q.phase == ForgePhase::Advance {
                    if !grounded(self, a) {
                        stop = true;
                    } else {
                        let mut travel = speed * step;
                        while travel > 0.000001 && !stop {
                            let stride = travel.min(MOVEMENT_STEP);
                            let from = self.target_pos(a);
                            let (to, blocked) = self.drive_step(a, from, q.direction, stride);
                            let progress = flat(to - from).length();
                            self.drive_actor(
                                a,
                                to,
                                if progress > 0.001 {
                                    (to - from) / (stride / speed)
                                } else {
                                    Vec3::ZERO
                                },
                            );
                            q.distance = (q.distance + progress).min(reach);
                            self.forge_hits(&mut q, from, to, shadow);
                            travel -= stride;
                            stop = blocked;
                        }
                    }
                }
                q.elapsed += step;
                remaining -= step;
                if q.phase == ForgePhase::Advance && stop {
                    q.wall = grounded(self, a);
                    q.phase = ForgePhase::Recover;
                    q.elapsed = 0.;
                    if q.wall {
                        self.burst(self.target_pos(a) + Vec3::Y * 0.30, 14, "#ffb552");
                    }
                } else if q.elapsed >= duration - 0.000001 {
                    q.elapsed = 0.;
                    q.phase = match q.phase {
                        ForgePhase::Prepare => {
                            self.world_sound(self.target_body(a), "dash", 0.92);
                            ForgePhase::Advance
                        }
                        ForgePhase::Advance => ForgePhase::Recover,
                        ForgePhase::Recover => {
                            finished = true;
                            break;
                        }
                    };
                } else if step <= 0. {
                    break;
                }
            }
            if !finished {
                self.vanguard.rushes.push(q);
            }
        }
    }

    pub(super) fn bot_forge(&mut self, a: Target) -> bool {
        if !grounded(self, a) {
            return false;
        }
        let z = self.bot(a).clone();
        let origin = z.pos;
        let (_, _, _, reach) = rush_timing(self, a);
        let targets: Vec<_> = self
            .team_targets(!z.ally)
            .into_iter()
            .filter(|&t| self.exposed_target(t) && self.sees(&z, t, reach + 1.))
            .collect();
        let ally_ready = self
            .friends_in_area(a, 6.)
            .into_iter()
            .any(|t| t != a && self.target_alive(t) && self.exposed_target(t));
        let alone = !self
            .team_targets(z.ally)
            .into_iter()
            .any(|t| t != a && self.target_alive(t));
        let mut best = None;
        for &target in &targets {
            let dir = flat(self.target_pos(target) - origin).normalize_or_zero();
            if dir == Vec3::ZERO {
                continue;
            }
            let path = self.drive_forecast(a, dir, reach);
            let end = *path.last().unwrap();
            let span = flat(end - origin).dot(dir);
            if span < 2.0 || self.abandons_objective(&z, Some(end)) {
                continue;
            }
            let count = targets
                .iter()
                .filter(|&&t| {
                    let offset = flat(self.target_pos(t) - origin);
                    let along = offset.dot(dir);
                    along >= 0.
                        && along <= span + 0.65
                        && (offset - dir * along).length() < 0.78 + size(self, t).0
                })
                .count();
            if count >= 2 || count == 1 && (ally_ready || alone || ninja(self, a)) {
                if best.is_none_or(|(n, _, _)| count > n) {
                    best = Some((count, dir, span));
                }
            }
        }
        if let Some((_, dir, _)) = best {
            self.bot_mut(a).angle = dir.x.atan2(dir.z);
            self.start_forge(a, dir);
            true
        } else {
            false
        }
    }

    pub(super) fn start_sludge(&mut self, a: Target, dir: Vec3) {
        let owner = self.actor_id(a);
        let friendly = self.target_friendly(a);
        self.vanguard.sludges.retain(|s| s.owner != owner);
        self.vanguard.sludges.push(Sludge {
            owner,
            friendly,
            points: vec![self.target_pos(a)],
            direction: dir,
            age: 0.,
            sliding: true,
            tick: 0.20,
        });
    }

    pub(super) fn can_drink(&self, a: Target, s: &Sludge) -> bool {
        !s.sliding
            && s.fraction() > 0.
            && self.target_alive(a)
            && s.points.iter().any(|&p| {
                flat(self.target_pos(a) - p).length() <= s.radius() + 0.60
                    && (self.target_pos(a).y - p.y).abs() < 0.55
                    && clear(self, p + Vec3::Y * 0.22, self.target_body(a))
            })
    }

    pub(super) fn drink_sludge(&mut self, owner: u64) {
        let Some(i) = self.vanguard.sludges.iter().position(|s| {
            s.owner == owner && owns(self, owner, s.friendly).is_some_and(|a| self.can_drink(a, s))
        }) else {
            return;
        };
        let s = self.vanguard.sludges.remove(i);
        let Some(a) = owns(self, owner, s.friendly) else {
            return;
        };
        let fraction = s.fraction();
        let heal = SLUDGE_HEAL * fraction;
        self.restore_by(Some(a), a, heal);
        self.vanguard.drinks.push(Drink {
            owner,
            friendly: s.friendly,
            points: s.points,
            fraction,
            age: 0.,
        });
        self.burst(self.target_body(a), 9, "#92ed85");
        self.world_sound(self.target_body(a), "heal", 0.75);
    }

    pub(super) fn tick_sludge(&mut self, dt: f32) {
        let active = std::mem::take(&mut self.vanguard.sludges);
        let mut drink = vec![];
        for mut s in active {
            let owner = owns(self, s.owner, s.friendly);
            if s.sliding {
                if let Some(a) = owner.filter(|&a| grounded(self, a)) {
                    let mut travel = SLIDE_SPEED * dt.min((SLIDE_TIME - s.age).max(0.));
                    while travel > 0.000001 && s.sliding {
                        let step = travel.min(MOVEMENT_STEP);
                        let from = self.target_pos(a);
                        let (to, stop) = self.drive_step(a, from, s.direction, step);
                        self.drive_actor(a, to, (to - from) / (step / SLIDE_SPEED));
                        if s.points.len() < 12 && s.points.last().unwrap().distance(to) >= 0.70 {
                            s.points.push(to);
                        }
                        travel -= step;
                        if stop {
                            s.sliding = false;
                        }
                    }
                    if s.age + dt >= SLIDE_TIME {
                        s.sliding = false;
                    }
                    if !s.sliding
                        && s.points.len() < 12
                        && s.points.last().unwrap().distance(self.target_pos(a)) > 0.22
                    {
                        s.points.push(self.target_pos(a));
                    }
                } else {
                    s.sliding = false;
                }
            }
            s.age += dt;
            if s.age >= SLUDGE_TIME {
                continue;
            }
            s.tick -= dt;
            let damage_tick = s.tick <= 0.;
            if damage_tick {
                s.tick = (s.tick + 0.35).max(0.001);
            }
            // Contact slows immediately, even if a rival crosses a narrow
            // edge of the trail between damage ticks.
            let radius_sq = s.radius().powi(2);
            for foe in self.team_targets(!s.friendly) {
                if !self.target_alive(foe) || self.protected(foe) {
                    continue;
                }
                let p = self.target_pos(foe);
                let mut contacts = s
                    .points
                    .iter()
                    .copied()
                    .filter(|&x| {
                        flat(p - x).length_squared() <= radius_sq
                            && (p.y - x.y).abs() < 0.65
                            && clear(self, x + Vec3::Y * 0.24, self.target_body(foe))
                    });
                if damage_tick {
                    let Some(point) = contacts
                        .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
                    else {
                        continue;
                    };
                    self.skill_damage(
                        s.owner,
                        s.friendly,
                        foe,
                        if self.teams { 7.5 } else { 8.4 },
                        point,
                    );
                } else if contacts.next().is_none() {
                    continue;
                }
                self.status_target(foe, 0.65, 0.);
            }
            if let Some(a) = owner.filter(|&t| t != Target::Player) {
                if !self.is_human_id(s.owner) && self.can_drink(a, &s) {
                    let (hp, max) = self.target_health(a);
                    if hp < max * 0.62 && (max - hp).min(SLUDGE_HEAL * s.fraction()) >= 22. {
                        drink.push(s.owner);
                    }
                }
            }
            self.vanguard.sludges.push(s);
        }
        for id in drink {
            self.drink_sludge(id)
        }
    }

    pub(crate) fn vanguard_return_goal(&self, a: Target) -> Option<Vec3> {
        let id = self.actor_id(a);
        let s = self
            .vanguard
            .sludges
            .iter()
            .find(|s| s.owner == id && !s.sliding)?;
        let (hp, max) = self.target_health(a);
        if hp > max * 0.64 || SLUDGE_HEAL * s.fraction() < 22. || self.can_drink(a, s) {
            return None;
        }
        let p = self.target_pos(a);
        let (r, h) = size(self, a);
        s.points
            .iter()
            .copied()
            .filter(|&x| {
                self.world.can_stand_height(x, r, h)
                    && clear(self, self.target_body(a), x + Vec3::Y * 0.8)
            })
            .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
    }

    pub(super) fn bot_sludge(&mut self, a: Target) -> bool {
        if !grounded(self, a) {
            return false;
        }
        let z = self.bot(a).clone();
        let foe = self
            .team_targets(!z.ally)
            .into_iter()
            .filter(|&t| self.exposed_target(t) && self.sees(&z, t, 11.))
            .min_by(|&a, &b| {
                self.target_pos(a)
                    .distance_squared(z.pos)
                    .total_cmp(&self.target_pos(b).distance_squared(z.pos))
            });
        let Some(foe) = foe else { return false };
        let gap = flat(self.target_pos(foe) - z.pos).length();
        if z.hp > z.hp_max * 0.66 && gap > 5.2 && !self.on_objective(a) {
            return false;
        }
        let away = flat(z.pos - self.target_pos(foe)).normalize_or(facing(self, a));
        let side = Vec3::new(away.z, 0., -away.x);
        let stay = self.mode == "escolta" && self.last_on_objective(&z);
        let direction = [
            away,
            (away + side).normalize_or_zero(),
            (away - side).normalize_or_zero(),
            side,
            -side,
        ]
        .into_iter()
        .filter_map(|dir| {
            let path = self.drive_forecast(a, dir, SLIDE_REACH);
            let end = *path.last().unwrap();
            if stay && !self.at_cart(end, z.d.height) {
                return None;
            }
            let length = end.distance(z.pos);
            (length > 2.2).then_some((dir, end.distance(self.target_pos(foe)) + 0.4 * length))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(dir, _)| dir);
        if let Some(dir) = direction {
            self.bot_mut(a).angle = dir.x.atan2(dir.z);
            self.start_sludge(a, dir);
            true
        } else {
            false
        }
    }
}
