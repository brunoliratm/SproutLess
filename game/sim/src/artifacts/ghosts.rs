use super::*;

const HISTORY_STEP: f32 = 0.1;
const HISTORY_LEN: usize = 21;

impl Ghost {
    // The owner changes sides and IDs in a guest's view. Use the same
    // remapped identity as the replay, even when two players chose Pitaya.
    pub fn skin(&self, game: &Game) -> Skin {
        match game.source_actor(self.owner, self.friendly) {
            Some(Target::Player) => game.config.skin,
            Some(actor) => game.bot(actor).skin,
            None => Skin::Original,
        }
        .for_hero("pitaya")
    }
}

impl Game {
    pub(super) fn cast_ghost(&mut self, actor: Target) {
        let (owner, friendly, pose) = self.artifact_actor(actor);
        self.artifacts
            .ghosts
            .retain(|g| g.owner != owner || g.friendly != friendly);
        if self.artifacts.ghosts.len() >= MAX_DEVICES {
            self.artifacts.ghosts.remove(0);
        }
        let mut path = self
            .artifacts
            .history
            .iter()
            .find(|h| h.owner == owner && h.friendly == friendly)
            .map(|h| h.path.clone())
            .unwrap_or_default();
        // The last sample may precede the Q press by part of a sampling
        // interval. Include the actual cast location, preserving the limit.
        if path.len() >= HISTORY_LEN {
            path.remove(0);
        }
        path.push(pose);
        if path.len() == 1 {
            path.push(pose);
        }
        // Do not leave a duplicate inside cover added after the old sample.
        while path.len() > 1 && !self.world.can_stand_height(path[0].pos, 0.28, 1.55) {
            path.remove(0);
        }
        let duration = ((path.len() - 1) as f32 * HISTORY_STEP).clamp(0.35, 2.);
        let start = path[0];
        let id = self.id();
        self.artifacts.ghosts.push(Ghost {
            id,
            owner,
            friendly,
            pose: start,
            life: 2.,
            duration,
            path,
        });
        if actor == Target::Player {
            self.player.bonus_time = 5.;
        } else {
            self.bot_mut(actor).bonus_time = 5.;
        }
        self.lose_contact(actor);
        self.burst(pose.pos + Vec3::Y * 0.92, 10, "#f4a0df");
        self.world_sound(pose.pos, "whizz", 0.75);

        if let Some(h) = self
            .artifacts
            .history
            .iter_mut()
            .find(|h| h.owner == owner && h.friendly == friendly)
        {
            h.was_hidden = true;
        } else if self.artifacts.history.len() < MAX_DEVICES {
            self.artifacts.history.push(History {
                owner,
                friendly,
                since: 0.,
                path: vec![pose],
                was_hidden: true,
            });
        }
    }

    pub(super) fn reveal_ghost(&mut self, actor: Target) {
        let (owner, friendly, pose) = self.artifact_actor(actor);
        let hidden = if actor == Target::Player {
            std::mem::take(&mut self.player.bonus_time) > 0.
        } else {
            std::mem::take(&mut self.bot_mut(actor).bonus_time) > 0.
        };
        if !hidden {
            return;
        }
        if let Some(h) = self
            .artifacts
            .history
            .iter_mut()
            .find(|h| h.owner == owner && h.friendly == friendly)
        {
            h.was_hidden = false;
        }
        self.world_sound(pose.pos, "whizz", 0.82);
        self.burst(pose.pos + Vec3::Y, 10, "#f8d6fc");
        self.noise(pose.pos, 9., friendly);
    }

    pub(super) fn update_ghosts(&mut self, dt: f32) {
        let mut ghosts = std::mem::take(&mut self.artifacts.ghosts);
        for g in &mut ghosts {
            g.life = (g.life - dt).max(0.);
            if g.life == 0. || !self.artifact_owner_alive(g.owner, g.friendly) {
                continue;
            }
            let n = g.path.len() - 1;
            let along = ((2. - g.life) / g.duration).clamp(0., 1.) * n as f32;
            let from = g.path[along.floor() as usize];
            let to = g.path[(along.ceil() as usize).min(n)];
            let f = along.fract();
            let yaw_delta = (to.yaw - from.yaw + PI).rem_euclid(TAU) - PI;
            let next = Pose {
                pos: from.pos.lerp(to.pos, f),
                yaw: from.yaw + yaw_delta * f,
                moving: if along >= n as f32 {
                    0.
                } else {
                    from.moving + (to.moving - from.moving) * f
                },
                crouch: from.crouch + (to.crouch - from.crouch) * f,
            };
            if !self.world.can_stand_height(next.pos, 0.22, 1.48)
                || !visible_segment(
                    &self.world.obstacles,
                    g.pose.pos + Vec3::Y * 0.8,
                    next.pos + Vec3::Y * 0.8,
                    0.15,
                )
            {
                g.life = 0.;
            } else {
                g.pose = next;
            }
        }
        ghosts.retain(|g| g.life > 0. && self.artifact_owner_alive(g.owner, g.friendly));
        self.artifacts.ghosts = ghosts;

        let samples: Vec<_> = self
            .team_targets(true)
            .into_iter()
            .chain(self.team_targets(false))
            .filter(|&a| self.target_alive(a) && self.artifact_kind(a) == "pitaya")
            .map(|a| {
                let (owner, friendly, pose) = self.artifact_actor(a);
                let hidden = if a == Target::Player {
                    self.hidden()
                } else {
                    self.bot(a).hidden()
                };
                (owner, friendly, pose, hidden)
            })
            .take(MAX_DEVICES)
            .collect();
        self.artifacts
            .history
            .retain(|h| samples.iter().any(|s| s.0 == h.owner && s.1 == h.friendly));
        for (owner, friendly, pose, hidden) in samples {
            let mut reveal = false;
            if let Some(h) = self
                .artifacts
                .history
                .iter_mut()
                .find(|h| h.owner == owner && h.friendly == friendly)
            {
                h.since += dt;
                if h.since >= HISTORY_STEP {
                    h.since %= HISTORY_STEP;
                    if h.path
                        .last()
                        .is_some_and(|last| last.pos.distance(pose.pos) > 3.5)
                    {
                        // Forget a pre-respawn or teleported track. It is
                        // impossible to replay that displacement honestly.
                        h.path.clear();
                    }
                    if h.path.len() >= HISTORY_LEN {
                        h.path.remove(0);
                    }
                    h.path.push(pose);
                }
                reveal = h.was_hidden && !hidden;
                h.was_hidden = hidden;
            } else {
                self.artifacts.history.push(History {
                    owner,
                    friendly,
                    since: 0.,
                    path: vec![pose],
                    was_hidden: hidden,
                });
            }
            if reveal {
                self.world_sound(pose.pos, "whizz", 0.75);
                self.burst(pose.pos + Vec3::Y, 8, "#f8d6fc");
                self.noise(pose.pos, 9., friendly);
            }
        }
    }

    pub(crate) fn artifact_decoy(&self, actor: Target) -> Option<(u64, Vec3)> {
        if actor == Target::Player {
            return None;
        }
        let z = self.bot(actor);
        let eye = self.artifact_eye(actor);
        let visible_foe = self
            .team_targets(!z.ally)
            .into_iter()
            .filter(|&t| self.sees(z, t, z.d.range.max(13.)))
            .map(|t| eye.distance(self.target_body(t)))
            .min_by(f32::total_cmp)
            .unwrap_or(f32::INFINITY);
        self.artifacts
            .ghosts
            .iter()
            .filter(|g| g.friendly != z.ally && g.life > 0.)
            .map(|g| (g.id, g.pose.pos + Vec3::Y * 1.04))
            .filter(|&(_, at)| {
                eye.distance(at) < visible_foe + 1.5
                    && crate::tactics::in_view(z.pos, z.angle, at, z.d.range.max(13.))
                    && visible_segment(&self.world.obstacles, eye, at, 0.025)
            })
            .min_by(|&(_, a), &(_, b)| eye.distance(a).total_cmp(&eye.distance(b)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_decoy_keeps_its_own_players_outfit() {
        let host = Config {
            mode: "equipes".into(),
            plant: "pitaya".into(),
            skin: Skin::Nectarine,
            ..Default::default()
        };
        let guest = Config { skin: Skin::Original, ..host.clone() };
        let mut game = Game::new_lan(host, guest, 19).unwrap();
        let id = game.partner_id().unwrap();
        let ally = game.source_actor(id, true).unwrap();
        game.cast_ghost(Target::Player);
        game.cast_ghost(ally);
        let looks = |g: &Game| g.artifacts.ghosts.iter().map(|ghost| ghost.skin(g)).collect::<Vec<_>>();
        assert_eq!(looks(&game), [Skin::Nectarine, Skin::Original]);
        game.bot_mut(ally).skin = Skin::Nectarine;
        game.config.skin = Skin::Original;
        assert_eq!(looks(&game), [Skin::Original, Skin::Nectarine]);
    }

    #[test]
    fn ghost_replays_history_and_attack_reveals_the_real_actor() {
        let mut g = Game::new(
            Config {
                plant: "pitaya".into(),
                ..Default::default()
            },
            4,
        );
        g.world.obstacles.clear();
        g.player.pos = Vec3::ZERO;
        for i in 0..=20 {
            g.player.pos.z = -(i as f32) * 0.15;
            g.update_ghosts(0.1);
        }
        let actual = g.player.pos;
        g.cast_ghost(Target::Player);
        assert!(g.hidden());
        assert!(g.artifacts.ghosts[0].pose.pos.z > actual.z + 2.);
        let old = g.artifacts.ghosts[0].pose.pos;
        g.update_ghosts(0.25);
        assert!(g.artifacts.ghosts[0].pose.pos.z < old.z);
        g.artifact_attack(Target::Player);
        assert!(!g.hidden());
        assert_eq!(g.player.pos, actual);
        assert_eq!(g.artifacts.ghosts.len(), 1);
    }
    #[test]
    fn hostile_shot_destroys_only_the_copy_and_ally_shot_passes() {
        let mut g = Game::new(
            Config {
                plant: "pitaya".into(),
                ..Default::default()
            },
            45,
        );
        g.world.obstacles.clear();
        g.player.pos = Vec3::ZERO;
        g.cast_ghost(Target::Player);
        g.player.pos.x = 5.;
        let health = g.player.hp;
        let start = Vec3::new(0., 1., 3.);
        assert!(g
            .artifact_contact(start, Vec3::NEG_Z, 6., 0., true)
            .is_none());
        let (_, contact) = g
            .artifact_contact(start, Vec3::NEG_Z, 6., 0., false)
            .unwrap();
        assert_eq!(contact, ArtifactContact::Ghost(g.artifacts.ghosts[0].id));
        g.artifact_hit(contact, 10., false, start);
        assert!(g.artifacts.ghosts.is_empty());
        assert_eq!(g.player.hp, health);
        assert!(g.hidden());
    }
}
