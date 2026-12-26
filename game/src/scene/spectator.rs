//! Presentation only. Each LAN snapshot already contains the local team's
//! roster, including the host's proxy when viewed from a guest.
use super::*;
use broto_sim::Enemy;

#[derive(Clone, Copy)]
pub(super) struct Spectator {
    ally: Option<u64>,
    pivot: Vec3,
    yaw: f32,
    arm: f32,
}

impl Spectator {
    pub(super) fn follow(previous: Option<Self>, g: &Game, dt: f32) -> Self {
        let last = previous.and_then(|s| s.ally);
        let ally = g.allies.iter().filter(|z| z.valid()).min_by_key(|z| {
            // Keep the same body through roster changes. Prefer a nearby
            // human on a new cut, then use the stable slot ID to break ties.
            (
                Some(z.id) != last,
                !g.is_human_id(z.id),
                z.pos.distance_squared(g.player.pos).to_bits(),
                z.id,
            )
        });
        let id = ally.map(|z| z.id);
        let same = previous.filter(|s| s.ally == id);
        // Cut on a change of actor, never travel through the map. If
        // nobody is up, hold a level view at the site of the elimination.
        let (pivot, yaw) = match (ally, same) {
            (Some(z), _) => (z.pos + Vec3::Y * (z.d.height * 0.84), z.angle),
            (None, Some(old)) => (old.pivot, old.yaw),
            (None, None) => (g.eye(), PI - g.player.yaw),
        };
        let mut view = Self {
            ally: id,
            pivot,
            yaw,
            arm: 1.,
        };
        if let Some(old) = same {
            // Bots can turn across the angle seam in a single tick.
            let turn = yaw - old.yaw;
            let delta = turn.sin().atan2(turn.cos()) * (1. - (-8. * dt).exp());
            view.yaw = old.yaw + delta.clamp(-4. * dt, 4. * dt);
            view.arm = old.arm + dt * 1.85;
        }
        let reach = tunnel::camera_reach(g, view.pivot, view.offset());
        view.arm = view.arm.min(reach);
        view
    }

    fn offset(self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::new(-0.98, 1.68, -4.65)
    }

    pub(super) fn view(self) -> (Vec3, Vec3) {
        let eye = self.pivot + self.offset() * self.arm;
        let forward = Quat::from_rotation_y(self.yaw) * Vec3::Z;
        let look = self.pivot + forward * 1.9 + Vec3::Y * 0.33 * self.arm;
        (eye, (look - eye).normalize())
    }

    pub(super) fn inside_body(self, z: &Enemy) -> bool {
        self.ally == Some(z.id) && self.arm < 0.24
    }
}

impl Scene {
    pub fn watching<'a>(&self, g: &'a Game) -> Option<&'a Enemy> {
        let id = self.motion.spectator?.ally?;
        g.allies.iter().find(|z| z.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broto_sim::{space, Config, Obstacle};

    fn waiting(side: &str) -> Game {
        let mut g = Game::new(
            Config {
                mode: "equipes".into(),
                side: side.into(),
                ..Default::default()
            },
            29,
        );
        g.world.obstacles.clear();
        g.player.pos = Vec3::ZERO;
        g.player.hp = 0.;
        g.player.down = 5.;
        for (index, ally) in g.allies.iter_mut().enumerate() {
            ally.pos = Vec3::X * (index + 1) as f32;
            ally.angle = 0.;
        }
        g
    }

    #[test]
    fn spectator_keeps_the_same_living_ally_then_resets_on_respawn() {
        for side in ["plant", "zombie"] {
            let mut g = waiting(side);
            let mut motion = Motion::default();
            let id = g.allies[0].id;
            motion.step(&g, 0.02);
            let first = motion.spectator.unwrap();
            assert_eq!(first.ally, Some(id));
            g.allies.swap(0, 1);
            g.allies[1].pos += Vec3::X * 4.;
            g.allies[1].angle = PI;
            motion.step(&g, 0.02);
            let next = motion.spectator.unwrap();
            assert_eq!(next.ally, Some(id));
            assert!((next.pivot.x - 5.).abs() < 0.001 && next.yaw.abs() < 0.09);
            g.allies[1].hp = 0.;
            motion.step(&g, 0.02);
            assert_eq!(motion.spectator.unwrap().ally, Some(g.allies[0].id));
            g.player.down = 0.;
            g.player.hp = g.player.hp_max;
            motion.step(&g, 0.02);
            assert!(motion.spectator.is_none());
        }
    }

    #[test]
    fn spectator_has_a_fixed_fallback_and_yields_to_the_result() {
        let mut g = waiting("plant");
        g.allies.clear();
        let mut motion = Motion::default();
        motion.step(&g, 0.02);
        let first = motion.spectator.unwrap();
        assert!(first.ally.is_none());
        g.player.yaw += 2.;
        g.player.pitch = 1.;
        motion.step(&g, 0.02);
        assert_eq!(first.view(), motion.spectator.unwrap().view());
        g.result_left = broto_sim::RESULT_TIME;
        motion.step(&g, 0.02);
        assert!(motion.spectator.is_none());
    }

    #[test]
    fn spectator_retracts_at_walls_and_extends_gently() {
        let mut g = waiting("plant");
        let open = Spectator::follow(None, &g, 0.016);
        assert!(open.view().0.z < -4.);
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -2.,
            w: 7.,
            d: 0.2,
            h: 5.,
            base: 0.,
            shape: 0,
        });
        let closed = Spectator::follow(Some(open), &g, 0.016);
        assert!(closed.view().0.z > -1.8);
        assert!(space::visible_segment(
            &g.world.obstacles,
            closed.pivot,
            closed.view().0,
            0.1
        ));
        g.world.obstacles.clear();
        let release = Spectator::follow(Some(closed), &g, 0.016);
        assert!(release.arm > closed.arm && release.arm < closed.arm + 0.04);
    }

    #[test]
    fn spectator_uses_the_local_roster_on_both_sides_of_a_lan_match() {
        for mode in ["equipes", "defesa"] {
            let host = Config {
                mode: mode.into(),
                ..Default::default()
            };
            let guest = Config {
                plant: "milho".into(),
                ..host.clone()
            };
            let mut g = Game::new_lan(host, guest.clone(), 58).unwrap();
            let id = g.partner_id().unwrap();
            let mut replica = Game::new_replica(guest, 58, id).unwrap();
            replica
                .apply_snapshot(&g.partner_snapshot().unwrap())
                .unwrap();
            for local in [&g, &replica] {
                let selected = Spectator::follow(None, local, 0.016);
                assert_eq!(selected.ally, Some(id));
            }
        }
    }
}
