use super::*;
use std::collections::HashMap;

fn cross_xz(a: Vec3, b: Vec3) -> f32 {
    a.x * b.z - a.z * b.x
}

/// Intersect the actual movement sweep with a finite wire, retaining feet
/// elevation for jump counterplay. A teleport (e.g. respawn) can't trip it.
fn crossing(a: Vec3, b: Vec3, ends: [Vec3; 2]) -> Option<(Vec3, Vec3)> {
    let movement = b - a;
    if movement.length_squared() > 9. || flat(movement).length_squared() < 0.000001 {
        return None;
    }
    let line = ends[1] - ends[0];
    let div = cross_xz(movement, line);
    if div.abs() < 0.00001 {
        return None;
    }
    let delta = ends[0] - a;
    let time = cross_xz(delta, line) / div;
    let along = cross_xz(delta, movement) / div;
    if time > 0. && time <= 1. && (0. ..=1.).contains(&along) {
        Some((a.lerp(b, time), ends[0].lerp(ends[1], along)))
    } else {
        None
    }
}

impl Game {
    pub(super) fn artifact_floor_line(&self, a: Vec3, b: Vec3) -> bool {
        let steps = (a.distance(b) / 0.22).ceil().max(1.) as usize;
        (0..=steps).all(|i| {
            let p = a.lerp(b, i as f32 / steps as f32);
            (self.world.terrain_height(p, 0.) - p.y).abs() < 0.2
        })
    }

    pub fn wire_open(&self, wire: &Wire) -> bool {
        let [a, b] = wire.tips();
        wire.armed()
            && visible_segment(&self.world.obstacles, a, b, 0.02)
            && self.artifact_floor_line(wire.ends[0], wire.ends[1])
    }

    pub(super) fn garden_candidate(&self, first: &Defense, second: Vec3) -> bool {
        let a = first.pos;
        let gap = dist(a, second);
        (1.45..=6.5).contains(&gap)
            && (a.y - second.y).abs() < 0.28
            && self.artifact_floor_line(a, second)
            && self.clear_from_defense(
                first.id,
                a + Vec3::Y * ROOT_HEIGHT,
                second + Vec3::Y * ROOT_HEIGHT,
                0.025,
            )
    }

    pub fn garden_link(&self, garden: &Garden) -> Option<[Vec3; 2]> {
        Some(
            self.garden_buds(garden)?
                .map(|d| d.pos + Vec3::Y * ROOT_HEIGHT),
        )
    }

    pub fn garden_buds(&self, garden: &Garden) -> Option<[&Defense; 2]> {
        let a = self.defense(garden.first)?;
        let b = self.defense(garden.second?)?;
        if a.hp <= 0. || b.hp <= 0. || a.time <= 0. || b.time <= 0. {
            return None;
        }
        let [first, second] = [a.pos, b.pos];
        let delta = second - first;
        let dir = flat(delta).normalize_or_zero();
        // Start and end outside the two pots, whose own boxes must not
        // prevent the root from forming between their edges.
        let ends = [
            first + dir * 0.46 + Vec3::Y * ROOT_HEIGHT,
            second - dir * 0.46 + Vec3::Y * ROOT_HEIGHT,
        ];
        (dir != Vec3::ZERO
            && self.artifact_floor_line(first, second)
            && visible_segment(&self.world.obstacles, ends[0], ends[1], 0.025))
        .then_some([a, b])
    }

    pub(crate) fn tick_artifacts(&mut self, dt: f32) {
        if self.result_left > 0. {
            return;
        }
        self.finish_bot_gardens(dt);
        self.update_ghosts(dt);
        self.update_shields(dt);
        self.tick_whirlpools(dt);

        let actors: Vec<_> = self
            .team_targets(true)
            .into_iter()
            .chain(self.team_targets(false))
            .filter(|&t| self.target_alive(t))
            .take(MAX_ACTORS)
            .map(|t| {
                let (id, friendly, pose) = self.artifact_actor(t);
                (t, ActorFrame { id, friendly, pose })
            })
            .collect();
        let old = std::mem::take(&mut self.artifacts.frames);
        let old: HashMap<_, _> = old
            .iter()
            .map(|x| ((x.id, x.friendly), x.pose.pos))
            .collect();
        let wires = std::mem::take(&mut self.artifacts.wires);
        for mut wire in wires {
            wire.life = (wire.life - dt).max(0.);
            if wire.ring > 0. {
                wire.ring = (wire.ring - dt).max(0.);
                if wire.life > 0. && wire.ring > 0. {
                    self.artifacts.wires.push(wire);
                }
                continue;
            }
            if !wire.armed() {
                continue;
            }
            let mut triggered = false;
            if self.wire_open(&wire) {
                for (target, frame) in &actors {
                    if frame.friendly == wire.friendly || self.protected(*target) {
                        continue;
                    }
                    let Some(&before) = old.get(&(frame.id, frame.friendly)) else {
                        continue;
                    };
                    let Some((foot, tip)) = crossing(before, frame.pose.pos, wire.tips()) else {
                        continue;
                    };
                    if foot.y <= tip.y + 0.075
                        && foot.y + 0.95 >= tip.y
                        && self.artifact_movement_clear(before, frame.pose.pos)
                    {
                        // Ground mark is a fixed observation at the location
                        // of the crossing, never the actor's current position.
                        let mark = tip - Vec3::Y * WIRE_HEIGHT;
                        self.alert_wire(&wire, mark);
                        triggered = true;
                        break;
                    }
                }
            }
            if triggered {
                wire.life = 0.8;
                wire.ring = 0.8;
            }
            self.artifacts.wires.push(wire);
        }
        let links: Vec<_> = self
            .artifacts
            .gardens
            .iter()
            .filter_map(|g| self.garden_link(g).map(|ends| (g.friendly, ends)))
            .collect();
        for (friendly, ends) in links {
            for (target, frame) in &actors {
                if frame.friendly == friendly || !self.exposed_target(*target) {
                    continue;
                }
                let Some(&before) = old.get(&(frame.id, frame.friendly)) else {
                    continue;
                };
                let Some((foot, root)) = crossing(before, frame.pose.pos, ends) else {
                    continue;
                };
                if foot.y <= root.y + 0.07
                    && foot.y + 0.9 >= root.y
                    && self.artifact_movement_clear(before, frame.pose.pos)
                    && self
                        .shield_crossing(root, self.target_body(*target), friendly)
                        .is_none()
                {
                    self.garden_chill(*target, 1.75);
                    self.burst(foot + Vec3::Y * 0.14, 6, "#8ce7ff");
                    self.world_sound(root, "ice", 0.66);
                }
            }
        }

        self.artifacts.frames = actors.into_iter().map(|(_, f)| f).collect();
        let live_buds: Vec<_> = self
            .defenses
            .iter()
            .filter(|d| d.kind == DefenseKind::Icebud && d.hp > 0. && d.time > 0.)
            .map(|d| d.id)
            .collect();
        self.artifacts.gardens.retain_mut(|g| {
            let first_live = live_buds.contains(&g.first);
            let second_live = g.second.is_some_and(|id| live_buds.contains(&id));
            if !first_live || !second_live && g.second.is_some() {
                g.pending = 0.;
            }
            first_live || second_live
        });
        for mark in &mut self.artifacts.marks {
            mark.life -= dt;
        }
        self.artifacts.marks.retain(|m| m.life > 0.);
    }

    fn artifact_movement_clear(&self, a: Vec3, b: Vec3) -> bool {
        visible_segment(
            &self.world.obstacles,
            a + Vec3::Y * 0.65,
            b + Vec3::Y * 0.65,
            0.01,
        )
    }

    fn alert_wire(&mut self, wire: &Wire, pos: Vec3) {
        self.artifacts
            .marks
            .retain(|m| m.owner != wire.owner || m.friendly != wire.friendly);
        if self.artifacts.marks.len() >= MAX_DEVICES {
            self.artifacts.marks.remove(0);
        }
        self.artifacts.marks.push(Mark {
            owner: wire.owner,
            friendly: wire.friendly,
            pos,
            life: 2.7,
        });
        let bell = wire.tips()[1];
        self.world_sound(bell, "bell", 1.);
        self.burst(bell, 8, "#f0ca75");
        self.noise(bell, 16., wire.friendly);

        // Report a location to the owning squad through its existing
        // investigation memory rather than granting a visual actor lock.
        for z in self.allies.iter_mut().chain(&mut self.enemies) {
            if z.hp > 0. && z.ally == wire.friendly && !z.awareness.has_visual {
                z.awareness.last_heard = Some(pos);
                z.awareness.heard_at = self.time;
                z.awareness.heard_actor = false;
                z.repath = 0.;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_sweep_tracks_height_and_rejects_teleports_or_outside_ends() {
        let ends = [Vec3::new(-2., 0.52, 0.), Vec3::new(2., 0.52, 0.)];
        let a = Vec3::new(0., 0., 0.8);
        let b = Vec3::new(0., 0., -0.8);
        let (foot, tip) = crossing(a, b, ends).unwrap();
        assert_eq!(foot, Vec3::ZERO);
        assert!((tip.y - 0.52).abs() < 0.001);
        let (foot, _) = crossing(a + Vec3::Y, b + Vec3::Y, ends).unwrap();
        assert!(foot.y > tip.y);
        assert!(crossing(a, b - Vec3::Z * 10., ends).is_none());
        assert!(crossing(a + Vec3::X * 3., b + Vec3::X * 3., ends).is_none());
    }
}
