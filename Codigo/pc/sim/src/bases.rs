//! Team rooms use the same extents and doors as the authored buildings.
use super::*;

impl Room {
    pub fn center(&self) -> Vec3 {
        Vec3::new(self.x, 0., self.z)
    }

    pub fn inside(&self, p: Vec3) -> bool {
        (p.x - self.x).abs() < self.w * 0.5 && (p.z - self.z).abs() < self.d * 0.5
    }

    // The rear wall is backed by the perimeter. A rival can only enter across
    // the front or a wing, including when pushed, dashing or underground.
    pub(crate) fn repel(&self, p: &mut Vec3, r: f32) {
        let x = (p.x - self.x) * self.x.signum() + self.w * 0.5 + r;
        let z = self.d * 0.5 + r - (p.z - self.z).abs();
        if x <= 0. || z <= 0. {
            return;
        }
        if x <= z {
            p.x -= x * self.x.signum();
        } else {
            p.z += z * (p.z - self.z).signum();
        }
    }
}

impl Game {
    pub fn base_index(&self, ally: bool) -> usize {
        if self.mode == "escolta" {
            let c = &self.mission.cart;
            // Second leg reverses the route. Team colours and homes stay put.
            usize::from((c.attacking != ally) ^ c.first.is_some())
        } else {
            usize::from(self.undead == ally)
        }
    }
    pub fn base(&self, ally: bool) -> Option<&Room> {
        self.world
            .bases
            .as_ref()
            .map(|bases| &bases[self.base_index(ally)])
    }
    pub fn sheltered(&self, p: Vec3, ally: bool) -> bool {
        self.base(ally).is_some_and(|r| r.inside(p))
    }
    pub(crate) fn exit_direction(&self, ally: bool) -> Vec3 {
        if self.base_index(ally) == 0 {
            Vec3::X
        } else {
            -Vec3::X
        }
    }
    pub(crate) fn base_spawn(&self, ally: bool, opening: bool) -> Vec3 {
        let room = self.base(ally).expect("base de equipe");
        let origin = room.center();
        if opening {
            return origin;
        }
        let team = if ally { &self.allies } else { &self.enemies };
        // Nine positions on one floor, well away from the doors. Maximise the
        // distance from living teammates, including someone idling on our pad.
        let mut best = (origin, -1.);
        for z in [-3.3, 3.3, 0.] {
            for x in [-2.25, 0., 2.25] {
                let p = origin + Vec3::new(x, 0., z);
                let gap = team
                    .iter()
                    .filter(|z| z.hp > 0.)
                    .map(|z| dist(p, z.pos))
                    .chain((ally && self.player.hp > 0.).then(|| dist(p, self.player.pos)))
                    .fold(9., f32::min);
                if gap > best.1 {
                    best = (p, gap);
                }
            }
        }
        best.0
    }
    // Two central runners and a player for each wing. Keep the same exit
    // until past the threshold, even when a teammate respawns mid-run.
    pub(crate) fn leave_home(&mut self, actor: Target) -> bool {
        let z = self.bot(actor);
        let Some(r) = self.base(z.ally) else {
            return false;
        };
        let inside = r.inside(z.pos);
        if !inside && z.motion.home_exit.is_none() {
            return false;
        }
        let origin = r.center();
        let forward = self.exit_direction(z.ally);
        let team = if z.ally { &self.allies } else { &self.enemies };
        let wing = |a: &Enemy| {
            let w = Priorities::team(&a.kind);
            (w.flank + w.cover / 2, a.squad)
        };
        let rank = team.iter().filter(|a| wing(a) > wing(z)).count();
        let default_side = if z.squad % 2 == 0 { -1. } else { 1. };
        let (exit, side) = if let Some(assigned) = z.motion.home_exit {
            assigned
        } else if let Some((sign, flank)) = self.paired_exit(z) {
            if flank {
                let near = if z.pos.z < origin.z { -1. } else { 1. };
                (origin + Vec3::Z * near * (r.d * 0.5 + 1.35), true)
            } else {
                (
                    origin + forward * (r.w * 0.5 + 1.55) + Vec3::Z * sign,
                    false,
                )
            }
        } else if rank < 2 && team.len() >= 3 {
            // Use squad order to break ties so the two choices stay opposite.
            let partner = team
                .iter()
                .filter(|a| a.squad != z.squad)
                .max_by_key(|a| wing(a))
                .unwrap();
            let side = if z.squad < partner.squad { -1. } else { 1. };
            (origin + Vec3::Z * side * (r.d * 0.5 + 1.35), true)
        } else {
            (
                origin + forward * (r.w * 0.5 + 1.55) + Vec3::Z * default_side * 0.84,
                false,
            )
        };
        // Clear the threshold with the whole body before switching to a
        // combat path. Do not reuse an investigation point as an exit.
        let goal = exit;
        if !inside
            && (z.tactic != Tactic::Investigate
                || z.plan != Some(exit)
                || !(0.9..=1.8).contains(&dist(exit, z.pos)))
        {
            self.bot_mut(actor).motion.home_exit = None;
            return false;
        }
        let via = if clear_path_body(
            &self.world.obstacles,
            z.pos,
            goal,
            z.d.radius,
            0.,
            z.d.height,
        ) {
            None
        } else if side {
            Some(Vec3::new(
                r.x,
                0.,
                r.z + (goal.z - r.z).signum() * (r.d * 0.5 - 1.55),
            ))
        } else {
            Some(origin + forward * (r.w * 0.5 - 1.55))
        };
        let bot = self.bot_mut(actor);
        bot.motion.home_exit = Some((exit, side));
        bot.plan = Some(goal);
        bot.via = via;
        bot.tactic = Tactic::Investigate;
        bot.awareness = Awareness::default();
        bot.watch = None;
        bot.capture = false;
        bot.target = None;
        bot.wind = 0.;
        bot.shot_target = None;
        bot.repath = 0.12;
        true
    }
    /// A room is a spawn, never a shortcut to a neighbouring street. These
    /// two footprints belong only to the bot route planner after leaving.
    /// Put them before the geometry so the dynamic cart and defences remain
    /// the last obstacles, as required by the navigation cache.
    pub(crate) fn route_rooms(&self, radius: f32) -> Option<[Obstacle; 2]> {
        self.world.bases.as_ref().map(|bases| {
            bases.each_ref().map(|r| {
                let inset = 2. * (radius + 0.08);
                Obstacle {
                    x: r.x,
                    z: r.z,
                    w: r.w - inset,
                    d: r.d - inset,
                    h: 6.,
                    base: 0.,
                    shape: 0,
                }
            })
        })
    }

    // Both rooms are excluded from the navigation graph once a bot
    // leaves home. Don't choose a firing or healing spot inside either one.
    pub(crate) fn in_base(&self, p: Vec3) -> bool {
        self.teams
            && self
                .world
                .bases
                .as_ref()
                .is_some_and(|rooms| rooms.iter().any(|r| r.inside(p)))
    }

    /// Build the routes for the starting squads before the first frame.
    /// The cart and new defences only refresh the overlay.
    pub fn prepare_navigation(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        crate::cover::warm(&self.world.obstacles);
        if !self.teams {
            return;
        }
        let mut prepared = Vec::new();
        for bot in self.allies.iter().chain(&self.enemies) {
            let size = (bot.d.radius, bot.d.height);
            if prepared.contains(&size) {
                continue;
            }
            prepared.push(size);
            let (radius, height) = size;
            let mut course = Vec::new();
            if let Some(rooms) = self.route_rooms(radius) {
                course.extend(rooms);
            }
            course.extend_from_slice(&self.world.obstacles);
            self.nav.prepare(&self.world, &course, radius, height);
        }
    }

    pub(crate) fn combat_waypoint(&mut self, z: &Enemy, goal: Vec3) -> Option<Vec3> {
        let clear = |boxes: &[Obstacle]| {
            clear_path_body(boxes, z.pos, goal, path_radius(z.d.radius), 0., z.d.height)
        };
        let rooms = self.route_rooms(z.d.radius);
        let elevated = !self.world.walkable.is_empty();
        if rooms.as_ref().is_none_or(|r| clear(r)) {
            let direct = if elevated {
                let destination = self.world.ground_position(goal, z.d.radius);
                self.world
                    .walk_segment(z.pos, destination, z.d.radius, z.d.height)
            } else {
                clear(&self.world.obstacles)
            };
            if direct {
                return None;
            }
        }
        let mut course = Vec::new();
        let boxes = if let Some(rooms) = rooms {
            course.reserve(2 + self.world.obstacles.len());
            course.extend(rooms);
            course.extend_from_slice(&self.world.obstacles);
            &course
        } else {
            &self.world.obstacles
        };
        let path = if elevated {
            self.nav
                .walk_route_in(&self.world, boxes, z.pos, goal, z.d.radius, z.d.height)
        } else {
            self.nav
                .route_height(boxes, z.pos, goal, z.d.radius, z.d.height)
        };
        path.first().copied()
    }
    /// Apply after crowd separation too, so a nudge cannot push someone
    /// into the opposing spawn or leave them open to damage on their own pad.
    pub(crate) fn keep_bases(&mut self) {
        let Some(rooms) = &self.world.bases else {
            return;
        };
        let home = self.base_index(true);
        if self.player.hp > 0. && self.player.down <= 0. {
            rooms[1 - home].repel(&mut self.player.pos, PLAYER_RADIUS);
        }
        for z in self
            .allies
            .iter_mut()
            .chain(&mut self.enemies)
            .filter(|z| z.hp > 0.)
        {
            let own = if z.ally { home } else { 1 - home };
            rooms[1 - own].repel(&mut z.pos, z.d.radius);
            if rooms[own].inside(z.pos) {
                z.spawn_protection = z.spawn_protection.max(0.12);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_contacts_at_the_edges_of_every_map_never_lift_or_teleport_the_player() {
        let dt = 1. / 45.;
        for mode in ["equipes", "escolta", "dominio"] {
            for map in &data().maps {
                for side in ["plant", "zombie"] {
                    let mut g = Game::new(
                        Config {
                            mode: mode.into(),
                            side: side.into(),
                            map: map.id.clone(),
                            ..Default::default()
                        },
                        49,
                    );
                    if mode == "escolta" {
                        // The opening role is drawn separately from the team.
                        g.mission.cart.attacking = side == "plant";
                    }
                    let start = g.base(true).unwrap().center();
                    assert_eq!(start.x > 0., side == "zombie");
                    let initial = g.player.clone();
                    for ray in 0..32 {
                        let phi = std::f32::consts::TAU * ray as f32 / 32.;
                        g.player = initial.clone();
                        g.player.pos = start;
                        g.player.grounded = true;
                        g.player.yaw = phi;
                        for tick in 0..64 {
                            let before = g.player.pos;
                            let input = Input {
                                forward: 1.,
                                sprint: true,
                                jump: ray % 3 == 1 && tick == 12,
                                dash: ray % 3 == 2 && tick == 20,
                                ..Default::default()
                            };
                            g.player.dash = (g.player.dash - dt).max(0.);
                            g.move_player(dt, &input);
                            let p = g.player.pos;
                            let limit = if input.dash || g.player.dash > 0. {
                                targeting::DASH_SPEED
                            } else {
                                initial.speed * 1.5
                            };
                            assert!(
                                p.y < 1.8 && dist(before, p) <= limit * dt + 0.001,
                                "{mode} {} {side} ray={ray} tick={tick}: {before:?} -> {p:?}",
                                map.id
                            );
                        }
                    }
                }
            }
        }
    }
}
