use super::*;

impl Game {
    fn artifact_aim_point(&self, actor: Target, reach: f32) -> Vec3 {
        let (_, _, pose) = self.artifact_actor(actor);
        let eye = self.artifact_eye(actor);
        let dir = if actor == Target::Player {
            self.forward()
        } else {
            direction(pose.yaw, -0.18)
        };
        let stop = wall_distance(&self.world.obstacles, eye, dir, reach, 0.01);
        let raw = eye + dir * (stop - 0.2).max(0.);
        self.surface(raw)
    }

    fn artifact_ground(&self, raw: Vec3, height: f32, radius: f32) -> Option<Vec3> {
        let ground = self.surface(raw);
        if self.world.can_stand_height(ground, radius, height)
            && (self.world.terrain_height(ground, 0.) - ground.y).abs() < 0.18
            && [-1., 1.].into_iter().all(|sign| {
                [Vec3::X, Vec3::Z].into_iter().all(|axis| {
                    let p = ground + axis * radius * sign;
                    (self.world.terrain_height(p, 0.) - ground.y).abs() < 0.18
                })
            })
        {
            Some(ground)
        } else {
            None
        }
    }

    fn place_wire(&self, actor: Target, aim: Vec3, yaw: f32) -> Option<[Vec3; 2]> {
        let eye = self.artifact_eye(actor);
        let (_, _, pose) = self.artifact_actor(actor);
        let toward = direction(yaw, 0.);
        let side = direction(yaw + PI * 0.5, 0.);
        let depth = (flat(aim - pose.pos).dot(toward)).clamp(1.6, 8.);
        // Pull the two attachment stakes toward the caster and closer to one
        // another where the lane narrows. Never span through solid cover.
        for back in [0., 0.8, 1.6, 2.4, 3.2, 4.0, 5.0, 6.0] {
            let center = pose.pos + toward * (depth - back).max(1.25);
            for width in [2.15, 1.6, 1.15, 0.8, 0.65] {
                let a = self.artifact_ground(center - side * width, 0.68, 0.15);
                let b = self.artifact_ground(center + side * width, 0.68, 0.15);
                let (Some(a), Some(b)) = (a, b) else { continue };
                let tips = [a, b].map(|p| p + Vec3::Y * WIRE_HEIGHT);
                if (a.y - b.y).abs() <= 0.29
                    && tips
                        .into_iter()
                        .all(|p| visible_segment(&self.world.obstacles, eye, p, 0.035))
                    && visible_segment(&self.world.obstacles, tips[0], tips[1], 0.02)
                    && self.artifact_floor_line(a, b)
                {
                    return Some([a, b]);
                }
            }
        }
        None
    }

    fn place_bud(&self, actor: Target, aim: Vec3) -> Option<Vec3> {
        let (owner, friendly, pose) = self.artifact_actor(actor);
        let eye = self.artifact_eye(actor);
        let delta = flat(aim - pose.pos);
        if delta.length() < 1.1 {
            return None;
        }
        let ray = delta.normalize();
        let reach = delta.length().min(8.);
        for i in 0..=18 {
            let depth = reach - i as f32 * 0.22;
            if depth < 1.1 {
                break;
            }
            let Some(pos) = self.artifact_ground(
                (pose.pos + ray * depth).with_y(aim.y.max(pose.pos.y)),
                1.02,
                0.32,
            ) else {
                continue;
            };
            let d = Defense::new(DefenseKind::Icebud, pos, pose.yaw, friendly, owner);
            if self.placement_issue(&d).is_none()
                && visible_segment(&self.world.obstacles, eye, d.center(), 0.04)
            {
                return Some(pos);
            }
        }
        None
    }

    fn preview_artifact_for(&self, actor: Target, aim: Vec3, yaw: f32) -> PowerPreview {
        let (owner, friendly, pose) = self.artifact_actor(actor);
        match self.artifact_kind(actor) {
            "arqueiro" => {
                let mut p = PowerPreview::new(pose.pos, 0., WIRE_LIFE, "fio de caça", false);
                if let Some(ends) = self.place_wire(actor, aim, yaw) {
                    p.center = (ends[0] + ends[1]) * 0.5;
                    p.centers.extend(ends);
                    p.paths
                        .push(ends.map(|p| p + Vec3::Y * WIRE_HEIGHT).to_vec());
                    p
                } else {
                    p.invalid("Mire em uma passagem livre para esticar o fio.")
                }
            }
            "lirio" => {
                let mut p = PowerPreview::new(pose.pos, 2.15, 8., "brotos", false);
                let Some(center) = self.place_bud(actor, aim) else {
                    return p.invalid("Mire no chão livre para plantar o broto.");
                };
                p.center = center;
                p.centers.push(center);
                if let Some(garden) = self
                    .artifacts
                    .gardens
                    .iter()
                    .find(|x| x.owner == owner && x.friendly == friendly && x.pending > 0.)
                {
                    let Some(first) = self.defense(garden.first) else {
                        return p.invalid("O primeiro broto caiu.");
                    };
                    if !self.garden_candidate(first, center) {
                        return p.invalid("Os brotos precisam ter chão e passagem livre entre si.");
                    }
                    p.paths.push(vec![
                        first.pos + Vec3::Y * ROOT_HEIGHT,
                        center + Vec3::Y * ROOT_HEIGHT,
                    ]);
                    p.centers.insert(0, first.pos);
                    p.radius = 0.;
                    p.seconds = first.time;
                }
                p
            }
            "pitaya" => PowerPreview::new(pose.pos, 0., 5., "pessoal", true),
            "vitoria" => {
                let mut p = PowerPreview::new(pose.pos, 0., LEAF_LIFE, "pessoal", true);
                let leaf = Leaf {
                    id: 0,
                    owner,
                    friendly,
                    pose,
                    hp: LEAF_HP,
                    life: LEAF_LIFE,
                    hit: 0.,
                    width: self.leaf_width(pose),
                };
                let center = leaf.center();
                p.center = pose.pos;
                if leaf.width < 0.24 {
                    return p.invalid("Afaste-se da parede para erguer a folha.");
                }
                p.paths.push(vec![
                    center - leaf.side() * leaf.width,
                    center + leaf.side() * leaf.width,
                ]);
                p
            }
            _ => PowerPreview::new(pose.pos, 0., 0., "pessoal", true)
                .invalid("Habilidade indisponível."),
        }
    }

    pub(crate) fn artifacts_preview(&self) -> PowerPreview {
        self.preview_artifact_for(
            Target::Player,
            self.artifact_aim_point(Target::Player, 8.),
            self.player.yaw,
        )
    }

    pub(crate) fn artifacts_cast(&mut self, p: &PowerPreview) {
        self.cast_artifact_for(Target::Player, p);
    }

    fn cast_artifact_for(&mut self, actor: Target, p: &PowerPreview) {
        if !p.valid {
            return;
        }
        let (owner, friendly, pose) = self.artifact_actor(actor);
        match self.artifact_kind(actor) {
            "arqueiro" => {
                if p.centers.len() != 2 {
                    return;
                }
                self.artifacts
                    .wires
                    .retain(|x| x.owner != owner || x.friendly != friendly);
                if self.artifacts.wires.len() >= MAX_DEVICES {
                    self.artifacts.wires.remove(0);
                }
                let id = self.id();
                let ends = [p.centers[0], p.centers[1]];
                self.artifacts.wires.push(Wire {
                    id,
                    owner,
                    friendly,
                    ends,
                    hp: [WIRE_HP; 2],
                    life: WIRE_LIFE,
                    ring: 0.,
                });
                for end in ends {
                    self.burst(end + Vec3::Y * WIRE_HEIGHT, 5, "#dab475");
                }
            }
            "lirio" => self.plant_first(actor, p.center),
            "pitaya" => self.cast_ghost(actor),
            "vitoria" => {
                self.artifacts
                    .shields
                    .retain(|x| x.owner != owner || x.friendly != friendly);
                if self.artifacts.shields.len() >= MAX_DEVICES {
                    self.artifacts.shields.remove(0);
                }
                let id = self.id();
                let width = self.leaf_width(pose);
                self.artifacts.shields.push(Leaf {
                    id,
                    owner,
                    friendly,
                    pose,
                    hp: LEAF_HP,
                    life: LEAF_LIFE,
                    hit: 0.,
                    width,
                });
                self.world_sound(pose.pos, "leaf", 0.8);
            }
            _ => {}
        }
    }

    pub(crate) fn artifacts_bot(&mut self, actor: Target) -> bool {
        let z = self.bot(actor);
        let (owner, friendly, pose) = self.artifact_actor(actor);
        let foe = self
            .team_targets(!friendly)
            .into_iter()
            .filter(|&t| self.sees(z, t, 24.))
            .min_by(|&a, &b| {
                dist(pose.pos, self.target_pos(a)).total_cmp(&dist(pose.pos, self.target_pos(b)))
            });
        // Taya can vanish while leaving the last known corner even if she
        // has just lost the sight line. The old sighting is sufficient for
        // this evasive choice, which doesn't aim or damage a hidden opponent.
        let Some(target) = foe.map(|t| self.target_pos(t)).or_else(|| {
            (z.kind == "pitaya" && self.time - z.awareness.seen_at < 1.3)
                .then(|| z.awareness.memory(self.time))
                .flatten()
        }) else {
            return false;
        };
        let gap = dist(pose.pos, target);
        let to = flat(target - pose.pos).normalize_or_zero();
        let toward = to.x.atan2(-to.z);
        let mut yaw = toward;
        let aim = match self.artifact_kind(actor) {
            "arqueiro" if (4. ..21.).contains(&gap) => {
                let healer = self
                    .team_targets(friendly)
                    .into_iter()
                    .filter(|&a| {
                        a != actor
                            && self.target_alive(a)
                            && crate::tactics::role_support(self.artifact_kind(a))
                            && dist(pose.pos, self.target_pos(a)) < 7.
                    })
                    .min_by(|&a, &b| {
                        dist(pose.pos, self.target_pos(a))
                            .total_cmp(&dist(pose.pos, self.target_pos(b)))
                    });
                let rear = healer.map(|a| self.target_pos(a) - to * 2.3);
                if let Some(rear) = rear.filter(|&p| {
                    dist(pose.pos, p) > 1.4
                        && visible_segment(
                            &self.world.obstacles,
                            self.artifact_eye(actor),
                            p + Vec3::Y * 0.6,
                            0.03,
                        )
                }) {
                    let delta = flat(rear - pose.pos);
                    yaw = delta.x.atan2(-delta.z);
                    rear
                } else {
                    pose.pos + to * (gap * 0.55).clamp(2.8, 6.4)
                }
            }
            "lirio" if gap < 12. => {
                let side = direction(yaw + PI * 0.5, 0.);
                pose.pos + to * (gap * 0.55).clamp(2.5, 4.5) - side * 1.65
            }
            "pitaya" if gap < 10. && (gap > 2.8 || z.hp < z.hp_max * 0.65) => pose.pos,
            "vitoria" if gap < 16. && (gap > 2.9 || z.hp < z.hp_max * 0.8) => {
                // Bring the leaf up facing the active lane. The regular bot
                // movement and aim then continue to turn it with the owner.
                self.bot_mut(actor).angle = PI - yaw;
                pose.pos
            }
            _ => return false,
        };
        let p = self.preview_artifact_for(actor, aim, yaw);
        if !p.valid {
            return false;
        }
        self.cast_artifact_for(actor, &p);

        if self.artifact_kind(actor) == "lirio" {
            // Store the other side of this exact lane. The next tick may
            // move the owner, so placement is checked again at activation.
            let other =
                pose.pos + to * (gap * 0.55).clamp(2.5, 4.5) + direction(yaw + PI * 0.5, 0.) * 1.65;
            if let Some(garden) = self
                .artifacts
                .gardens
                .iter_mut()
                .find(|x| x.owner == owner && x.friendly == friendly)
            {
                garden.planned = Some(other);
            }
        }
        true
    }

    fn plant_first(&mut self, actor: Target, pos: Vec3) {
        let (owner, friendly, pose) = self.artifact_actor(actor);
        for d in &mut self.defenses {
            if d.kind == DefenseKind::Icebud && d.owner == owner && d.friendly == friendly {
                d.time = 0.;
            }
        }
        self.remove_spent_defenses();
        self.artifacts
            .gardens
            .retain(|x| x.owner != owner || x.friendly != friendly);
        if self.artifacts.gardens.len() >= MAX_DEVICES {
            self.artifacts.gardens.remove(0);
        }
        self.deploy(Defense::new(
            DefenseKind::Icebud,
            pos,
            pose.yaw,
            friendly,
            owner,
        ));
        let first = self.defenses.last().unwrap().id;
        self.artifacts.gardens.push(Garden {
            owner,
            friendly,
            first,
            second: None,
            pending: GARDEN_WINDOW,
            planned: None,
        });
    }

    pub(super) fn plant_second(&mut self, actor: Target, pos: Vec3) {
        let (owner, friendly, pose) = self.artifact_actor(actor);
        let Some(i) = self.artifacts.gardens.iter().position(|g| {
            g.owner == owner && g.friendly == friendly && g.pending > 0. && g.second.is_none()
        }) else {
            return;
        };
        let first = self.artifacts.gardens[i].first;
        let Some(d) = self.defense(first).filter(|d| d.hp > 0. && d.time > 0.) else {
            return;
        };
        if !self.garden_candidate(d, pos) {
            return;
        }
        let mut second = Defense::new(DefenseKind::Icebud, pos, pose.yaw, friendly, owner);
        if self.placement_issue(&second).is_some()
            || !visible_segment(
                &self.world.obstacles,
                self.artifact_eye(actor),
                second.center(),
                0.04,
            )
        {
            return;
        }
        // Both ends wither at the end of the original cast window.
        second.time = d.time;
        self.deploy(second);
        let g = &mut self.artifacts.gardens[i];
        g.second = Some(self.defenses.last().unwrap().id);
        g.pending = 0.;
        g.planned = None;
    }

    pub(super) fn finish_bot_gardens(&mut self, dt: f32) {
        let planned: Vec<_> = self
            .artifacts
            .gardens
            .iter_mut()
            .filter_map(|g| {
                g.pending = (g.pending - dt).max(0.);
                if g.pending <= GARDEN_WINDOW - 0.6 && g.pending > 0. {
                    g.planned.map(|p| (g.owner, g.friendly, p))
                } else {
                    None
                }
            })
            .collect();
        for (owner, friendly, p) in planned {
            if let Some(actor) = self
                .source_actor(owner, friendly)
                .filter(|&a| self.target_alive(a))
            {
                if !self.is_partner(actor) && actor != Target::Player {
                    if let Some(pos) = self.place_bud(actor, p) {
                        self.plant_second(actor, pos);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane(plant: &str) -> Game {
        let mut g = Game::new(
            Config {
                plant: plant.into(),
                mode: "colheita".into(),
                ..Default::default()
            },
            13,
        );
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.spawn_protection = 0.;
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.enemies.clear();
        g.allies.clear();
        g.pickups.clear();
        g
    }

    #[test]
    fn garden_two_placements_create_one_root_and_break_on_destroyed_endpoint() {
        let mut g = lane("lirio");
        let a = Vec3::new(-1.8, 0., -2.8);
        let b = Vec3::new(1.8, 0., -2.8);
        g.plant_first(Target::Player, a);
        assert_eq!(g.defenses.len(), 1);
        assert_eq!(g.artifacts_repeat(), Some("Plantar segundo broto"));
        g.plant_second(Target::Player, b);
        assert_eq!(g.defenses.len(), 2);
        assert_eq!(g.artifacts_repeat(), None);
        assert!(g.garden_link(&g.artifacts.gardens[0]).is_some());
        let i = g.add_enemy("marujo", Vec3::new(0., 0., -2.1));
        let hp = g.enemies[i].hp;
        g.tick_artifacts(0.03);
        g.enemies[i].pos.z = -3.3;
        g.tick_artifacts(0.03);
        assert!(g.enemies[i].slow > 0.);
        assert_eq!(g.enemies[i].hp, hp);
        let second = g.artifacts.gardens[0].second.unwrap();
        g.damage_defense(second, 999.);
        g.remove_spent_defenses();
        assert!(g.garden_link(&g.artifacts.gardens[0]).is_none());
        g.enemies[i].pos = a + Vec3::Z * 1.1;
        g.update_defenses(0.92);
        assert!(g.enemies[i].hp < hp);
    }

    #[test]
    fn wire_triggers_once_on_ground_and_keeps_the_crossing_position() {
        let mut g = lane("lirio");
        let i = g.add_enemy("marujo", Vec3::new(0., 0., -2.));
        g.enemies[i].pos.y = 1.;
        let id = g.id();
        g.artifacts.wires.push(Wire {
            id,
            owner: 0,
            friendly: true,
            ends: [Vec3::new(-1.8, 0., -2.8), Vec3::new(1.8, 0., -2.8)],
            hp: [WIRE_HP; 2],
            life: WIRE_LIFE,
            ring: 0.,
        });
        g.tick_artifacts(0.03);
        g.enemies[i].pos.z = -3.4;
        g.tick_artifacts(0.03);
        assert!(g.artifacts.marks.is_empty(), "jump must clear the wire");
        g.enemies[i].pos = Vec3::new(0., 0., -3.4);
        g.tick_artifacts(0.03);
        g.enemies[i].pos.z = -2.;
        g.tick_artifacts(0.03);
        assert!(!g.artifacts.wires[0].armed());
        assert_eq!(g.artifacts.marks.len(), 1);
        let mark = g.artifacts.marks[0].pos;
        assert!((mark.z + 2.8).abs() < 0.001);
        g.enemies[i].pos.x = 1.5;
        g.enemies[i].pos.z = -3.6;
        g.tick_artifacts(0.03);
        assert_eq!(g.artifacts.marks.len(), 1);
        assert_eq!(g.artifacts.marks[0].pos, mark);
    }

    #[test]
    fn destroyed_arrow_disarms_only_its_wires_owner() {
        let mut g = lane("lirio");
        for i in 0..2 {
            let id = g.id();
            let base = Vec3::NEG_Z * (3. + i as f32 * 3.);
            g.artifacts.wires.push(Wire {
                id,
                owner: i,
                friendly: true,
                ends: [base - Vec3::X, base + Vec3::X],
                hp: [WIRE_HP; 2],
                life: WIRE_LIFE,
                ring: 0.,
            });
        }
        let id = g.artifacts.wires[0].id;
        let second = g.artifacts.wires[1].id;
        g.artifact_hit(ArtifactContact::Wire(id, 0), WIRE_HP, false, Vec3::ZERO);
        assert_eq!(g.artifacts.wires.len(), 1);
        assert_eq!(g.artifacts.wires[0].id, second);
        assert!(g.artifacts.wires[0].armed());
        assert!(g.artifacts.valid());
        g.artifacts.swap(1, true);
        assert_eq!(g.artifacts.wires[0].owner, 0);
        assert!(!g.artifacts.wires[0].friendly);
        g.artifacts.swap(1, true);
        assert_eq!(g.artifacts.wires[0].owner, 1);
        assert!(g.artifacts.wires[0].friendly);
    }
}
