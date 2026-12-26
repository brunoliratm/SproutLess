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
    pub(crate) fn control_shield(&mut self, input: &Input) {
        if !matches!(self.hero.id.as_str(), "vitoria" | "ferreiro") {
            return;
        }
        let p = &self.player;
        let raised = input.aim
            && !input.fire
            && !input.power
            && !input.cancel_fire
            && p.hp > 0.
            && p.down <= 0.
            && !p.swing.active()
            && p.dash <= 0.
            && !self.vanguard_locked(0)
            && !self.sheltered(p.pos, true);
        self.set_shield(Target::Player, raised);
    }

    pub(crate) fn set_shield(&mut self, actor: Target, raised: bool) {
        let (owner, friendly, pose) = self.artifact_actor(actor);
        if let Some(leaf) = self
            .artifacts
            .shields
            .iter_mut()
            .find(|l| l.owner == owner && l.friendly == friendly)
        {
            if leaf.raised == raised || leaf.lock > 0. || leaf.hp <= 0. {
                return;
            }
            leaf.raised = raised;
            leaf.age = 0.;
            leaf.hit = 0.;
            if !raised {
                return;
            }
        } else {
            if !raised || self.artifacts.shields.len() >= MAX_ACTORS {
                return;
            }
            let forge = self.artifact_kind(actor) == "ferreiro";
            let id = self.id();
            let width = self.shield_width(pose, forge);
            self.artifacts.shields.push(Leaf {
                id,
                owner,
                friendly,
                pose,
                hp: if forge { FORGE_HP } else { LEAF_HP },
                raised,
                forge,
                age: 0.,
                projection: 0.,
                lock: 0.,
                hit: 0.,
                width,
            });
        }
        self.world_sound(
            pose.pos,
            if self.artifact_kind(actor) == "ferreiro" {
                "projector"
            } else {
                "leaf"
            },
            0.65,
        );
    }

    fn shield_width(&self, pose: Pose, forge: bool) -> f32 {
        let side = direction(pose.yaw + PI * 0.5, 0.);
        let (from, center) = Leaf::origin(pose, forge);
        let max_width = if forge { FORGE_WIDTH } else { LEAF_WIDTH };
        let top = if forge { FORGE_HEIGHT - 0.10 } else { 0.80 };
        let corner = top * 0.75;
        for width in [max_width, 0.82, 0.56, 0.30] {
            if [
                Vec3::ZERO,
                Vec3::Y * top,
                Vec3::NEG_Y * top,
                side * width,
                -side * width,
                side * width * 0.65 + Vec3::Y * corner,
                -side * width * 0.65 + Vec3::Y * corner,
                side * width * 0.65 - Vec3::Y * corner,
                -side * width * 0.65 - Vec3::Y * corner,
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
        if !leaf.raised {
            return None;
        }
        let actor = self.source_actor(leaf.owner, leaf.friendly)?;
        if !self.target_alive(actor) || leaf.hp <= 0. {
            return None;
        }
        let (_, _, pose) = self.artifact_actor(actor);
        let width = self.shield_width(pose, leaf.forge);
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
        if denom >= -0.00001 {
            return f32::INFINITY;
        }
        let crossing = normal.dot(center - from) / denom;
        if !(0. ..=limit).contains(&crossing) {
            return f32::INFINITY;
        }
        let at = from + dir * crossing - center;
        let x = at.dot(leaf.side()) / (leaf.width + radius);
        let y = at.y / (leaf.half_height() + radius);
        if x * x + y * y <= 1. {
            crossing
        } else {
            f32::INFINITY
        }
    }

    /// Unlike the weapon contact budget, cover is determined along each
    /// target's own segment. A wide swing can still reach an exposed flank.
    pub(crate) fn shield_crossing(
        &self,
        from: Vec3,
        to: Vec3,
        friendly: bool,
    ) -> Option<ArtifactContact> {
        let delta = to - from;
        let reach = delta.length();
        let dir = delta.normalize_or_zero();
        self.artifacts
            .shields
            .iter()
            .filter(|l| l.raised && l.friendly != friendly)
            .filter_map(|l| {
                let range = self.leaf_distance(l, from, dir, reach, 0.);
                range
                    .is_finite()
                    .then_some((range, ArtifactContact::Leaf(l.id)))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, contact)| contact)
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
            if !leaf.raised || leaf.friendly == friendly {
                continue;
            }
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
                    if (from - center).dot(direction(leaf.pose.yaw, 0.)) < 0. {
                        continue;
                    }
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
                    .position(|l| l.id == id && l.raised && l.hp > 0.)
                {
                    let Some(current) = self.live_leaf(&self.artifacts.shields[i]) else {
                        return;
                    };
                    let leaf = &mut self.artifacts.shields[i];
                    if leaf.friendly == friendly {
                        return;
                    }
                    leaf.hp = (leaf.hp - amount).max(0.);
                    leaf.hit = 1.;
                    let destroyed = leaf.hp <= 0.;
                    if destroyed {
                        leaf.raised = false;
                        leaf.age = 0.;
                        leaf.projection = 0.;
                        leaf.lock = SHIELD_LOCK;
                    }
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
                        if current.forge { "#ffad42" } else { "#c7e98a" },
                    );
                    self.world_sound(pos, if destroyed { "snap" } else { "shield" }, 0.72);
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
                    if delta.dot(direction(leaf.pose.yaw, 0.)) < -0.001 {
                        continue;
                    }
                    let local = Vec2::new(
                        delta.dot(leaf.side()) / leaf.width,
                        delta.y / leaf.half_height(),
                    );
                    let local = local / local.length().max(1.);
                    let closest = leaf.center()
                        + leaf.side() * (local.x * leaf.width)
                        + Vec3::Y * (local.y * leaf.half_height());
                    add(ArtifactContact::Leaf(leaf.id), closest);
                }
            }
        }
        for (contact, damage) in targets {
            self.artifact_hit(contact, damage, friendly, center);
        }
    }

    /// Place Iara on the wounded ally's incoming firing lane. A visible
    /// hostile sighting and traversable floor are required to produce a goal.
    pub(crate) fn artifact_guard_goal(&self, actor: Target) -> Option<Vec3> {
        if actor == Target::Player || !matches!(self.artifact_kind(actor), "vitoria" | "ferreiro") {
            return None;
        }
        let z = self.bot(actor);
        self.hand_shield(z.id, z.ally)
            .filter(|l| l.raised && l.hp > 25.)?;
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
                    && self.shield_width(
                        Pose {
                            pos,
                            yaw: toward.x.atan2(-toward.z),
                            ..Default::default()
                        },
                        z.kind == "ferreiro",
                    ) >= 0.56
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
        self.hand_shield(z.id, z.ally)
            .is_some_and(|l| l.raised && l.width > 0.)
    }

    pub(super) fn update_shields(&mut self, dt: f32) {
        for actor in (0..self.allies.len())
            .map(Target::Ally)
            .chain((0..self.enemies.len()).map(Target::Enemy))
        {
            let z = self.bot(actor);
            if z.hero.is_none()
                || !matches!(z.kind.as_str(), "vitoria" | "ferreiro")
                || self.is_human_id(z.id)
            {
                continue;
            }
            let ready = z.hp > 0.
                && z.wind <= 0.
                && z.attack <= 0.
                && z.frozen <= 0.
                && z.special <= 0.
                && !self.vanguard_locked(z.id)
                && !self.sheltered(z.pos, z.ally);
            let raised = ready
                && self
                    .team_targets(!z.ally)
                    .into_iter()
                    .filter(|&t| self.exposed_target(t) && self.sees(z, t, 16.))
                    .map(|t| dist(z.pos, self.target_pos(t)))
                    .min_by(f32::total_cmp)
                    .is_some_and(|gap| gap > z.d.range);
            self.set_shield(actor, raised);
        }
        let mut leaves = std::mem::take(&mut self.artifacts.shields);
        leaves.retain_mut(|leaf| {
            let Some(actor) = self.source_actor(leaf.owner, leaf.friendly) else {
                return false;
            };
            let hero = self.artifact_kind(actor);
            let expected = if leaf.forge { "ferreiro" } else { "vitoria" };
            if !self.target_alive(actor) || hero != expected {
                return false;
            }
            leaf.age = (leaf.age + dt).min(10.);
            leaf.hit = (leaf.hit - dt * 4.).max(0.);
            leaf.lock = (leaf.lock - dt).max(0.);
            // Contact always ends on button release. Only the display retracts.
            let opening_time = if leaf.forge { 0.20 } else { 0.26 };
            let rate = if leaf.raised { 1. / opening_time } else { -1. / 0.14 };
            leaf.projection = (leaf.projection + dt * rate).clamp(0., 1.);
            if leaf.raised || leaf.projection > 0. {
                leaf.pose = self.artifact_actor(actor).2;
                leaf.width = self.shield_width(leaf.pose, leaf.forge);
            } else if leaf.age > 1. {
                let gain = dt.min(leaf.age - 1.) * leaf.max_hp() / 2.;
                leaf.hp = (leaf.hp + gain).min(leaf.max_hp());
            }
            leaf.raised || leaf.projection > 0. || leaf.lock > 0. || leaf.hp < leaf.max_hp()
        });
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

    fn shield_game(hero: &str) -> Game {
        let mut g = clean_game("vitoria");
        if hero == "ferreiro" {
            g.hero = data().fighters.iter().find(|h| h.id == hero).unwrap();
        }
        g
    }

    fn hold() -> Input {
        Input {
            aim: true,
            ..Default::default()
        }
    }

    #[test]
    fn hand_shields_follow_the_owner_and_only_stop_hostile_frontal_fire() {
        for hero in ["vitoria", "ferreiro"] {
            let mut g = shield_game(hero);
            g.control_shield(&hold());
            let contact = |g: &Game, from, dir, side| g.artifact_contact(from, dir, 8., 0., side);
            let front = Vec3::new(0., 1.3, -5.);
            assert!(matches!(
                contact(&g, front, Vec3::Z, false),
                Some((_, ArtifactContact::Leaf(_)))
            ));
            assert!(contact(&g, front, Vec3::Z, true).is_none());
            assert!(contact(&g, front + Vec3::X * 2., Vec3::Z, false).is_none());
            assert!(contact(&g, Vec3::Y, Vec3::NEG_Z, false).is_none());
            g.player.pos = Vec3::X * 4.;
            g.player.yaw = PI * 0.5;
            assert!(contact(&g, front, Vec3::Z, false).is_none());
            assert!(contact(&g, Vec3::Y + Vec3::X * 8., Vec3::NEG_X, false).is_some());
            g.control_shield(&Input {
                fire: true,
                ..hold()
            });
            assert!(contact(&g, Vec3::Y + Vec3::X * 8., Vec3::NEG_X, false).is_none());
            assert_eq!(g.player.shield, 0.);
        }
    }

    #[test]
    fn hand_shield_reverses_a_short_tap_without_blocking_while_retracting() {
        for hero in ["vitoria", "ferreiro"] {
            let mut g = shield_game(hero);
            g.control_shield(&hold());
            g.update_shields(0.07);
            let opening = g.hand_shield(0, true).unwrap().projection;
            assert!(opening > 0. && opening < 0.5);
            g.control_shield(&Input::default());
            g.update_shields(0.02);
            let leaf = g.hand_shield(0, true).unwrap();
            assert!(g.live_leaf(leaf).is_none());
            let closing = leaf.projection;
            assert!(closing > 0. && closing < opening);
            g.control_shield(&hold());
            g.update_shields(0.02);
            let leaf = g.hand_shield(0, true).unwrap();
            assert!(g.live_leaf(leaf).is_some());
            assert!(leaf.projection > closing && leaf.projection < 0.5);
            g.control_shield(&Input::default());
            g.update_shields(0.15);
            assert!(g.hand_shield(0, true).is_none());
        }
    }

    #[test]
    fn hand_shield_retains_damage_when_toggled_and_locks_on_break() {
        let mut g = shield_game("ferreiro");
        g.control_shield(&hold());
        let id = g.forge_shield(0, true).unwrap().id;
        let hit = ArtifactContact::Leaf(id);
        g.artifact_hit(hit, 20., false, Vec3::NEG_Z * 4.);
        g.control_shield(&Input::default());
        g.update_shields(0.75);
        g.control_shield(&hold());
        assert_eq!(g.forge_shield(0, true).unwrap().hp, FORGE_HP - 20.);
        g.artifact_hit(hit, FORGE_HP, false, Vec3::NEG_Z * 4.);
        g.update_shields(2.);
        g.control_shield(&hold());
        assert!(g.forge_shield(0, true).is_none());
        g.update_shields(1.);
        g.control_shield(&hold());
        assert_eq!(g.forge_shield(0, true).unwrap().hp, FORGE_HP);
        g.player.hp = 0.;
        g.update_shields(0.01);
        assert!(g.artifacts.shields.is_empty());
    }

    #[test]
    fn leaf_absorbs_a_real_round_and_release_exposes_the_body() {
        let mut g = shield_game("vitoria");
        let fire = |g: &mut Game| {
            let from = Vec3::new(0., 1.12, -2.6);
            g.bullets.push(Bullet {
                pos: from,
                source: from,
                enemy: true,
                v: Vec3::Z * 40.,
                damage: 30.,
                life: 1.,
                kind: "slime".into(),
                ..Default::default()
            });
            g.update_shots(0.1);
            assert!(g.bullets.is_empty());
        };
        let hp = g.player.hp;
        g.control_shield(&hold());
        fire(&mut g);
        assert_eq!(g.player.hp, hp);
        assert!(g.artifacts.shields[0].hp < LEAF_HP);
        g.control_shield(&Input::default());
        fire(&mut g);
        assert!(g.player.hp < hp);
    }

    #[test]
    fn both_bot_rosters_guard_the_approach_and_lower_to_swing() {
        let mut g = shield_game("vitoria");
        g.player.pos = Vec3::X * 24.;
        let plant = data().plants.iter().find(|h| h.id == "vitoria").unwrap();
        let fighter = data().fighters.iter().find(|h| h.id == "ferreiro").unwrap();
        let mut ally = g.squad_member(plant, true, 0);
        let mut enemy = g.squad_member(fighter, false, 0);
        for z in [&mut ally, &mut enemy] {
            z.hp = z.hp_max;
            z.spawn_protection = 0.;
        }
        ally.pos = Vec3::Z * 5.;
        enemy.pos = Vec3::NEG_Z * 5.;
        g.allies.push(ally);
        g.enemies.push(enemy);
        g.update_shields(0.02);
        for actor in [Target::Ally(0), Target::Enemy(0)] {
            assert!(g.artifacts_hold_fire(actor));
        }
        g.enemies[0].pos = Vec3::Z * 3.;
        g.update_shields(0.02);
        assert!(!g.artifacts_hold_fire(Target::Ally(0)));
        assert!(!g.artifacts_hold_fire(Target::Enemy(0)));
    }

    #[test]
    fn rival_lan_view_remaps_both_held_shields() {
        let host = Config {
            mode: "equipes".into(),
            plant: "vitoria".into(),
            ..Default::default()
        };
        let guest = Config {
            side: "zombie".into(),
            fighter: "ferreiro".into(),
            ..host.clone()
        };
        let mut g = Game::new_lan(host, guest.clone(), 15).unwrap();
        let owner = g.guest_id(0).unwrap();
        let mut client = Game::new_replica(guest, 15, owner).unwrap();
        g.player.pos = Vec3::X * 2.;
        let actor = g.source_actor(owner, false).unwrap();
        g.bot_mut(actor).pos = Vec3::ZERO;
        g.step_lan(1. / 60., &hold(), &hold());
        client
            .apply_snapshot(&g.partner_snapshot().unwrap())
            .unwrap();
        assert!(client.forge_shield(0, true).is_some());
        assert!(client.hand_shield(owner, false).unwrap().raised);
        assert!(g.forge_shield(owner, false).is_some());
        assert!(g.hand_shield(0, true).unwrap().raised);
    }
}
