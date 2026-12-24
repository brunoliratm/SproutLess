use super::*;

impl Wave {
    pub fn sideways(&self) -> Vec3 {
        Vec3::new(self.direction.z, 0., -self.direction.x)
    }
    pub fn front(&self) -> f32 {
        let u = ((self.age - WAVE_WARN) / WAVE_TIME).clamp(0., 1.);
        (-WAVE_HALF + 2. * WAVE_HALF * u) * if self.reverse { -1. } else { 1. }
    }
}

impl Game {
    fn wave_reverse(&self, a: Target, dir: Vec3) -> bool {
        let origin = self.target_pos(a);
        let side = Vec3::new(dir.z, 0., -dir.x);
        self.team_targets(!self.target_friendly(a))
            .into_iter()
            .filter(|&t| {
                self.exposed_target(t) && clear(self, self.target_body(a), self.target_body(t))
            })
            .filter_map(|t| {
                let delta = flat(self.target_pos(t) - origin);
                let ahead = delta.dot(dir);
                let lateral = delta.dot(side);
                (ahead >= 0. && ahead <= WAVE_REACH + 0.6 && lateral.abs() <= WAVE_HALF + 0.6)
                    .then_some((lateral, lateral.abs() + 0.04 * ahead))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .is_some_and(|(lateral, _)| lateral > 0.05)
    }

    pub(super) fn wave_preview(&self) -> PowerPreview {
        let a = Target::Player;
        let origin = self.player.pos;
        let dir = facing(self, a);
        let side = Vec3::new(dir.z, 0., -dir.x);
        let reverse = self.wave_reverse(a, dir);
        let sign = if reverse { -1. } else { 1. };
        let mut p = PowerPreview::new(
            origin + dir * WAVE_REACH * 0.54,
            WAVE_HALF,
            WAVE_WARN + WAVE_TIME,
            "ressaca",
            false,
        );
        // Three lateral arrows show the selected sweep direction before Q.
        for along in [1.2, 3.7, 6.3] {
            let start = origin + dir * along - side * (WAVE_HALF * sign) + Vec3::Y * 0.12;
            let end = origin + dir * along + side * (WAVE_HALF * sign) + Vec3::Y * 0.12;
            let ray = end - start;
            let extent = space::wall_distance(
                &self.world.obstacles,
                start,
                ray.normalize(),
                ray.length(),
                0.,
            );
            p.paths.push(vec![start, start + ray.normalize() * extent]);
        }
        p
    }

    pub(super) fn start_wave(&mut self, a: Target, dir: Vec3) {
        let owner = self.actor_id(a);
        let friendly = self.target_friendly(a);
        let reverse = self.wave_reverse(a, dir);
        self.vanguard.waves.push(Wave {
            owner,
            friendly,
            origin: self.target_pos(a),
            direction: dir,
            reverse,
            age: 0.,
            hits: vec![],
        });
    }

    pub(super) fn tick_waves(&mut self, dt: f32) {
        let waves = std::mem::take(&mut self.vanguard.waves);
        for mut w in waves {
            let previous = w.age;
            let old = w.front();
            w.age += dt;
            if w.age >= WAVE_WARN && previous < WAVE_WARN + WAVE_TIME {
                let front = w.front();
                let side = w.sideways();
                let direction = side * if w.reverse { -1. } else { 1. };
                for t in self.team_targets(!w.friendly) {
                    if !self.target_alive(t) || self.protected(t) {
                        continue;
                    }
                    let id = self.actor_id(t);
                    if w.hits.contains(&id) {
                        continue;
                    }
                    let pos = self.target_pos(t);
                    let offset = flat(pos - w.origin);
                    let along = offset.dot(w.direction);
                    let lateral = offset.dot(side);
                    let radius = size(self, t).0;
                    if along < -radius
                        || along > WAVE_REACH + radius
                        || (pos.y - w.origin.y).abs() > 1.6
                        || lateral < old.min(front) - 0.56 - radius
                        || lateral > old.max(front) + 0.56 + radius
                    {
                        continue;
                    }
                    let start = w.origin + w.direction * along.clamp(0., WAVE_REACH)
                        - direction * WAVE_HALF
                        + Vec3::Y * 0.55;
                    let body = self.target_body(t);
                    // Columns can divide the wave. The water can't appear
                    // behind the cover or hit through its obscured flank.
                    if !clear(self, w.origin + Vec3::Y * 0.85, body) || !clear(self, start, body) {
                        continue;
                    }
                    w.hits.push(id);
                    self.skill_damage(
                        w.owner,
                        w.friendly,
                        t,
                        if self.teams { 48. } else { 69. },
                        w.origin,
                    );
                    if self.target_alive(t) {
                        self.push_target(t, pos - direction, 3.9);
                    }
                    self.burst(body, 7, "#b4eef3");
                }
            }
            if w.age < WAVE_WARN + WAVE_TIME + 0.18 {
                self.vanguard.waves.push(w);
            }
        }
    }

    pub(super) fn bot_wave(&mut self, a: Target) -> bool {
        let z = self.bot(a).clone();
        let origin = z.pos;
        let targets: Vec<_> = self
            .team_targets(!z.ally)
            .into_iter()
            .filter(|&t| self.exposed_target(t) && self.sees(&z, t, WAVE_REACH + 1.))
            .collect();
        let mut best = None;
        for &t in &targets {
            let dir = flat(self.target_pos(t) - origin).normalize_or_zero();
            if dir == Vec3::ZERO {
                continue;
            }
            let side = Vec3::new(dir.z, 0., -dir.x);
            let count = targets
                .iter()
                .filter(|&&other| {
                    let d = flat(self.target_pos(other) - origin);
                    d.dot(dir) >= 0. && d.dot(dir) <= WAVE_REACH && d.dot(side).abs() <= WAVE_HALF
                })
                .count();
            let gap = flat(self.target_pos(t) - origin).length();
            if count >= 2 || gap < 5.5 || self.on_objective(t) || self.on_objective(a) {
                let score = count as f32 * 10. - gap * 0.2;
                if best.is_none_or(|(old, _)| score > old) {
                    best = Some((score, dir));
                }
            }
        }
        if let Some((_, dir)) = best {
            self.bot_mut(a).angle = dir.x.atan2(dir.z);
            self.start_wave(a, dir);
            true
        } else {
            false
        }
    }
}
