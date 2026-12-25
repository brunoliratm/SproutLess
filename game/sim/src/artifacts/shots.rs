use super::*;

fn sphere_contact(from: Vec3, dir: Vec3, center: Vec3, radius: f32, limit: f32) -> f32 {
    let delta = from - center;
    let b = delta.dot(dir);
    let c = delta.length_squared() - radius * radius;
    if c <= 0. {
        return 0.;
    }
    let disc = b * b - c;
    if disc < 0. {
        return f32::INFINITY;
    }
    let d = -b - disc.sqrt();
    if (0. ..=limit).contains(&d) {
        d
    } else {
        f32::INFINITY
    }
}

impl Game {
    pub(super) fn leaf_width(&self, pose: Pose) -> f32 {
        let forward = direction(pose.yaw, 0.);
        let side = direction(pose.yaw + PI * 0.5, 0.);
        let center = pose.pos + forward * 0.86 + Vec3::Y * 1.03;
        let from = pose.pos + Vec3::Y * 1.03;
        for width in [LEAF_WIDTH, 0.82, 0.56, 0.30] {
            if [
                Vec3::ZERO,
                Vec3::Y * 0.80,
                Vec3::NEG_Y * 0.80,
                side * width,
                -side * width,
                side * width * 0.65 + Vec3::Y * 0.60,
                -side * width * 0.65 + Vec3::Y * 0.60,
                side * width * 0.65 - Vec3::Y * 0.60,
                -side * width * 0.65 - Vec3::Y * 0.60,
            ]
            .into_iter()
            .all(|offset| visible_segment(&self.world.obstacles, from, center + offset, 0.03))
            {
                return width;
            }
        }
        0.
    }

    pub fn live_leaf(&self, leaf: &Leaf) -> Option<Leaf> {
        let actor = self.source_actor(leaf.owner, leaf.friendly)?;
        if !self.target_alive(actor) || leaf.hp <= 0. || leaf.life <= 0. {
            return None;
        }
        let (_, _, pose) = self.artifact_actor(actor);
        let width = self.leaf_width(pose);
        (width > 0.).then(|| Leaf {
            pose,
            width,
            ..leaf.clone()
        })
    }

    fn leaf_distance(&self, leaf: &Leaf, from: Vec3, dir: Vec3, limit: f32, radius: f32) -> f32 {
        let Some(leaf) = self.live_leaf(leaf) else {
            return f32::INFINITY;
        };
        let center = leaf.center();
        let normal = direction(leaf.pose.yaw, 0.);
        let denom = normal.dot(dir);
        if denom.abs() < 0.00001 {
            return f32::INFINITY;
        }
        let crossing = normal.dot(center - from) / denom;
        if !(0. ..=limit).contains(&crossing) {
            return f32::INFINITY;
        }
        let at = from + dir * crossing - center;
        let x = at.dot(leaf.side()) / (leaf.width + radius);
        let y = at.y / (LEAF_HEIGHT + radius);
        if x * x + y * y <= 1. {
            crossing
        } else {
            f32::INFINITY
        }
    }

    pub(crate) fn artifact_contact(
        &self,
        from: Vec3,
        dir: Vec3,
        limit: f32,
        radius: f32,
        friendly: bool,
    ) -> Option<(f32, ArtifactContact)> {
        let mut nearest = limit;
        let mut result = None;
        let mut consider = |d: f32, contact| {
            if d < nearest && d >= 0. {
                nearest = d;
                result = Some(contact);
            }
        };
        for w in &self.artifacts.wires {
            if w.friendly == friendly || !w.armed() {
                continue;
            }
            for (i, tip) in w.tips().into_iter().enumerate() {
                consider(
                    sphere_contact(from, dir, tip, 0.20 + radius, limit),
                    ArtifactContact::Wire(w.id, i),
                );
            }
        }
        for g in &self.artifacts.ghosts {
            if g.friendly != friendly && g.life > 0. {
                let d = body_distance(from, dir, g.pose.pos, 0.39 + radius, 1.72, limit);
                consider(d, ArtifactContact::Ghost(g.id));
            }
        }
        for leaf in &self.artifacts.shields {
            consider(
                self.leaf_distance(leaf, from, dir, limit, radius),
                ArtifactContact::Leaf(leaf.id),
            );
        }
        result.map(|c| (nearest, c))
    }

    pub(crate) fn artifact_melee_contact(
        &self,
        actor: Target,
        dir: Vec3,
        reach: f32,
        half_angle: f32,
    ) -> Option<(f32, ArtifactContact, Vec3)> {
        let from = self.target_body(actor);
        let (_, friendly, _) = self.artifact_actor(actor);
        let forward = flat(dir).normalize_or_zero();
        let mut result = None;
        let mut best = reach;
        let mut consider = |contact, pos: Vec3, radius: f32| {
            let delta = pos - from;
            let distance = (flat(delta).length() - radius).max(0.);
            if distance < best
                && delta.y.abs() <= 1.75
                && flat(delta).normalize_or_zero().dot(forward) >= half_angle.cos()
                && !(dir.y > 0.85 && delta.y < -0.3)
                && !(dir.y < -0.85 && delta.y > 0.3)
                && visible_segment(&self.world.obstacles, from, pos, 0.025)
            {
                best = distance;
                result = Some((distance, contact, pos));
            }
        };
        for w in &self.artifacts.wires {
            if w.armed() && w.friendly != friendly {
                for (i, tip) in w.tips().into_iter().enumerate() {
                    consider(ArtifactContact::Wire(w.id, i), tip, 0.2);
                }
            }
        }
        for ghost in &self.artifacts.ghosts {
            if ghost.life > 0. && ghost.friendly != friendly {
                consider(
                    ArtifactContact::Ghost(ghost.id),
                    ghost.pose.pos + Vec3::Y * 1.04,
                    0.39,
                );
            }
        }
        for leaf in &self.artifacts.shields {
            if leaf.friendly != friendly {
                if let Some(leaf) = self.live_leaf(leaf) {
                    let center = leaf.center();
                    let side = leaf.side();
                    let lateral = (from - center)
                        .dot(side)
                        .clamp(-leaf.width * 0.9, leaf.width * 0.9);
                    consider(ArtifactContact::Leaf(leaf.id), center + side * lateral, 0.1);
                }
            }
        }
        result
    }

    pub(crate) fn artifact_hit(
        &mut self,
        contact: ArtifactContact,
        amount: f32,
        friendly: bool,
        from: Vec3,
    ) {
        if !amount.is_finite() || amount <= 0. {
            return;
        }
        match contact {
            ArtifactContact::Wire(id, i) => {
                if let Some(w) = self
                    .artifacts
                    .wires
                    .iter_mut()
                    .find(|w| w.id == id && w.armed() && w.friendly != friendly)
                {
                    let Some(hp) = w.hp.get_mut(i) else { return };
                    *hp = (*hp - amount).max(0.);
                    let destroyed = *hp <= 0.;
                    let tip = w.tips()[i];
                    self.burst(tip, if destroyed { 8 } else { 3 }, "#d7b679");
                    if destroyed {
                        self.world_sound(tip, "snap", 0.76);
                        self.artifacts.wires.retain(|w| w.id != id);
                    }
                }
            }
            ArtifactContact::Ghost(id) => {
                if let Some(i) = self
                    .artifacts
                    .ghosts
                    .iter()
                    .position(|g| g.id == id && g.friendly != friendly && g.life > 0.)
                {
                    let g = self.artifacts.ghosts.remove(i);
                    let pos = g.pose.pos + Vec3::Y * 1.04;
                    self.burst(pos, 18, "#d8bafa");
                    self.world_sound(pos, "snap", 0.86);
                }
            }
            ArtifactContact::Leaf(id) => {
                if let Some(i) = self
                    .artifacts
                    .shields
                    .iter()
                    .position(|l| l.id == id && l.hp > 0. && l.life > 0.)
                {
                    let Some(current) = self.live_leaf(&self.artifacts.shields[i]) else {
                        return;
                    };
                    let leaf = &mut self.artifacts.shields[i];
                    if leaf.friendly != friendly {
                        leaf.hp = (leaf.hp - amount).max(0.);
                    }
                    leaf.hit = 1.;
                    let destroyed = leaf.hp <= 0.;
                    let pos = current.center();
                    let normal = direction(current.pose.yaw, 0.);
                    let outward = if (from - pos).dot(normal) >= 0. {
                        normal
                    } else {
                        -normal
                    };
                    self.burst(
                        pos + outward * 0.06,
                        if destroyed { 18 } else { 4 },
                        "#c7e98a",
                    );
                    self.world_sound(pos, if destroyed { "snap" } else { "shield" }, 0.72);
                    if destroyed {
                        self.artifacts.shields.retain(|l| l.id != id);
                    }
                }
            }
        }
    }

    pub(crate) fn artifact_area(&mut self, center: Vec3, radius: f32, amount: f32, friendly: bool) {
        if radius <= 0. || amount <= 0. {
            return;
        }
        let mut targets = Vec::new();
        let mut add = |contact, at: Vec3| {
            let gap = at.distance(center);
            if gap < radius && visible_segment(&self.world.obstacles, center, at, 0.015) {
                targets.push((contact, amount * ballistics::blast_scale(gap, radius)));
            }
        };
        for w in &self.artifacts.wires {
            if w.armed() && w.friendly != friendly {
                let tips = w.tips();
                // The explosion is one impact on this wire. Prefer the
                // nearer exposed arrow, which can break the whole circuit.
                let near = if tips[0].distance_squared(center) < tips[1].distance_squared(center) {
                    0
                } else {
                    1
                };
                if visible_segment(&self.world.obstacles, center, tips[near], 0.015) {
                    add(ArtifactContact::Wire(w.id, near), tips[near]);
                } else {
                    add(ArtifactContact::Wire(w.id, 1 - near), tips[1 - near]);
                }
            }
        }
        for g in &self.artifacts.ghosts {
            if g.friendly != friendly && g.life > 0. {
                add(ArtifactContact::Ghost(g.id), g.pose.pos + Vec3::Y);
            }
        }
        for leaf in &self.artifacts.shields {
            if leaf.friendly != friendly {
                if let Some(leaf) = self.live_leaf(leaf) {
                    let delta = center - leaf.center();
                    let local =
                        Vec2::new(delta.dot(leaf.side()) / leaf.width, delta.y / LEAF_HEIGHT);
                    let local = local / local.length().max(1.);
                    let closest = leaf.center()
                        + leaf.side() * (local.x * leaf.width)
                        + Vec3::Y * (local.y * LEAF_HEIGHT);
                    add(ArtifactContact::Leaf(leaf.id), closest);
                }
            }
        }
        for (contact, damage) in targets {
            self.artifact_hit(contact, damage, friendly, center);
        }
    }

    pub(super) fn lower_leaf(&mut self, actor: Target) {
        let (owner, friendly, pose) = self.artifact_actor(actor);
        let Some(i) = self
            .artifacts
            .shields
            .iter()
            .position(|l| l.owner == owner && l.friendly == friendly && l.hp > 0.)
        else {
            return;
        };
        self.artifacts.shields.remove(i);
        let forward = direction(pose.yaw, 0.);
        let side = direction(pose.yaw + PI * 0.5, 0.);
        for friend in self.team_targets(friendly) {
            if !self.target_alive(friend) {
                continue;
            }
            let offset = flat(self.target_pos(friend) - pose.pos);
            if offset.dot(forward) <= 0.15
                && offset.dot(forward) >= -3.2
                && offset.dot(side).abs() < 1.55
                && visible_segment(
                    &self.world.obstacles,
                    pose.pos + Vec3::Y * 1.0,
                    self.target_body(friend),
                    0.025,
                )
            {
                self.shield_target(actor, friend, 24., 2.6);
                self.burst(self.target_body(friend), 5, "#c7e98a");
            }
        }
        self.world_sound(pose.pos, "leaf", 0.7);
    }

    /// Place Iara on the wounded ally's incoming firing lane. A visible
    /// hostile sighting and traversable floor are required to produce a goal.
    pub(crate) fn artifact_guard_goal(&self, actor: Target) -> Option<Vec3> {
        if actor == Target::Player || self.artifact_kind(actor) != "vitoria" {
            return None;
        }
        let z = self.bot(actor);
        self.artifacts.shields.iter().find(|leaf| {
            leaf.owner == z.id
                && leaf.friendly == z.ally
                && leaf.hp > 25.
                && leaf.life > LEAF_LIFE - 4.2
        })?;
        let threat = self
            .team_targets(!z.ally)
            .into_iter()
            .filter(|&t| self.sees(z, t, 17.))
            .min_by(|&a, &b| {
                dist(z.pos, self.target_pos(a)).total_cmp(&dist(z.pos, self.target_pos(b)))
            })?;
        let hostile = self.target_pos(threat);
        // Once the enemy is inside the leaf, intercept with a sweep instead
        // of keeping the guard between a distant ally and a melee attacker.
        if dist(z.pos, hostile) <= z.d.range {
            return None;
        }
        self.team_targets(z.ally)
            .into_iter()
            .filter(|&a| a != actor && self.target_alive(a) && dist(z.pos, self.target_pos(a)) < 7.)
            .filter_map(|a| {
                let (hp, max) = self.target_health(a);
                if max - hp < 22.
                    || !visible_segment(
                        &self.world.obstacles,
                        z.center(),
                        self.target_body(a),
                        0.025,
                    )
                    || !visible_segment(
                        &self.world.obstacles,
                        self.target_body(threat),
                        self.target_body(a),
                        0.02,
                    )
                {
                    return None;
                }
                let friend = self.target_pos(a);
                let toward = flat(hostile - friend).normalize_or_zero();
                let raw = friend + toward * 1.25;
                let pos = self.surface(raw);
                if dist(pos, hostile) > 2.5
                    && self.world.can_stand_height(pos, z.d.radius, z.d.height)
                    && self.leaf_width(Pose {
                        pos,
                        yaw: toward.x.atan2(-toward.z),
                        ..Default::default()
                    }) >= 0.56
                {
                    Some((max - hp, pos))
                } else {
                    None
                }
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, pos)| pos)
    }

    pub(crate) fn artifacts_hold_fire(&self, actor: Target) -> bool {
        if actor == Target::Player {
            return false;
        }
        let z = self.bot(actor);
        if self.artifact_guard_goal(actor).is_some() {
            return true;
        }
        self.artifacts.shields.iter().any(|l| {
            l.owner == z.id
                && l.friendly == z.ally
                && l.hp > 0.
                && l.life > LEAF_LIFE - 2.2
                && l.width > 0.
                && (l.life > LEAF_LIFE - 0.5
                    || !self
                        .team_targets(!z.ally)
                        .into_iter()
                        .any(|t| self.target_alive(t) && self.sees(z, t, z.d.range)))
        })
    }

    pub(super) fn update_shields(&mut self, dt: f32) {
        let mut leaves = std::mem::take(&mut self.artifacts.shields);
        for leaf in &mut leaves {
            leaf.life = (leaf.life - dt).max(0.);
            leaf.hit = (leaf.hit - dt * 4.).max(0.);
            if let Some(actor) = self
                .source_actor(leaf.owner, leaf.friendly)
                .filter(|&a| self.target_alive(a))
            {
                leaf.pose = self.artifact_actor(actor).2;
                leaf.width = self.leaf_width(leaf.pose);
            } else {
                leaf.life = 0.;
            }
        }
        leaves.retain(|l| l.hp > 0. && l.life > 0.);
        self.artifacts.shields = leaves;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean_game(hero: &str) -> Game {
        let mut g = Game::new(
            Config {
                plant: hero.into(),
                mode: "infinito".into(),
                ..Config::default()
            },
            99,
        );
        g.world.obstacles.clear();
        g.enemies.clear();
        g.allies.clear();
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.spawn_protection = 0.;
        g
    }

    #[test]
    fn leaf_stops_both_sides_and_lowering_protects_caster() {
        let mut g = clean_game("vitoria");
        let p = g.artifacts_preview();
        assert!(p.valid);
        g.artifacts_cast(&p);
        for side in [false, true] {
            let contact = g.artifact_contact(Vec3::new(0., 1., -4.), Vec3::Z, 5., 0., side);
            assert!(matches!(contact, Some((_, ArtifactContact::Leaf(_)))));
        }
        let id = g.artifacts.shields[0].id;
        g.artifact_hit(ArtifactContact::Leaf(id), 20., true, Vec3::NEG_Z * 4.);
        assert_eq!(g.artifacts.shields[0].hp, LEAF_HP);
        g.artifact_hit(ArtifactContact::Leaf(id), 20., false, Vec3::NEG_Z * 4.);
        assert_eq!(g.artifacts.shields[0].hp, LEAF_HP - 20.);
        let rear = g.artifact_contact(Vec3::new(0., 1., 2.), Vec3::NEG_Z, 2., 0., false);
        assert!(rear.is_none());
        g.artifact_attack(Target::Player);
        assert!(g.artifacts.shields.is_empty());
        assert!(g.player.shield > 0.);
    }
}
