//! The stand-in drives the same controls as a guest.
use super::*;
use crate::targeting::{projectile_spec, projectile_weapon};

const REACTION: f32 = 0.18;

#[derive(Default)]
pub(super) struct Defender {
    observe_at: f32,
    fire_at: f32,
    scan_at: f32,
    watch: Vec3,
    post: Option<Vec3>,
    target: Option<u64>,
    goal: Vec3,
    nav: Option<Navigation>,
}

fn visible(g: &Game, z: &Enemy) -> bool {
    let delta = z.center() - g.eye();
    z.valid()
        && !z.hidden()
        && delta.length_squared() < 32. * 32.
        && g.forward().dot(delta.normalize_or_zero()) > 0.54
        && visible_segment(&g.world.obstacles, g.eye(), z.center(), 0.015)
}

impl Defender {
    pub(super) fn input(&mut self, g: &Game, dt: f32) -> Input {
        let p = &g.player;
        let host = g.allies.first().filter(|a| a.hp > 0.);
        let think = g.time >= self.observe_at;
        if think {
            self.observe_at = g.time + REACTION;
            let threat = |z: &Enemy| {
                let core = dist(z.pos, g.core.pos);
                let ally = host.map_or(f32::INFINITY, |a| dist(a.pos, z.pos));
                let gap = dist(z.pos, p.pos);
                core.min(ally + 1.).min(gap + 2.) + 0.3 * gap + 0.25 * core
                    - if self.target == Some(z.id) { 0.8 } else { 0. }
            };
            let chosen = g
                .alive()
                .filter(|z| visible(g, z))
                .min_by(|a, b| threat(a).total_cmp(&threat(b)));
            if chosen.map(|z| z.id) != self.target {
                self.fire_at = g.time + 0.12;
            }
            self.target = chosen.map(|z| z.id);
            if let Some(z) = chosen {
                self.watch = flat(z.pos - p.pos);
                self.scan_at = g.time + 0.45;
            } else {
                self.guard(g, host);
            }
            self.goal = self.position(g, chosen, host);
        }
        // A dead, concealed or occluded contact immediately loses the lock.
        let contact = self
            .target
            .and_then(|id| g.enemies.iter().find(|z| z.id == id && visible(g, z)));
        if contact.is_none() {
            self.target = None;
        }

        let mut i = Input::default();
        let close = melee(&g.hero.id);
        let gap = contact.map_or(f32::INFINITY, |z| dist(p.pos, z.pos));
        // With a clear lane the stand-in can face an injured ally or
        // the Sprout, even while its garden is recharging.
        let support = (g.hero.id == "hortela" && contact.is_none())
            .then(|| {
                let reachable = |pos| dist(p.pos, pos) <= 9.5
                    && visible_segment(&g.world.obstacles, g.eye(), pos, 0.025);
                if let Some(ally) = host.filter(|a| a.hp < a.hp_max * 0.88 && reachable(a.center())) {
                    Some(ally.center())
                } else if g.core.hp < g.core.hp_max - 12. && reachable(g.core.pos + Vec3::Y) {
                    Some(g.core.pos + Vec3::Y)
                } else {
                    None
                }
            }).flatten();
        let delta = if let Some(patient) = support {
            patient - g.eye()
        } else if let Some(z) = contact {
            let mut aim = z.center() - g.eye();
            if projectile_weapon(&g.hero.id) {
                let shot = projectile_spec(&g.hero.id);
                let flight = (aim.length() / shot.speed).min(0.75);
                aim += flat(z.velocity).clamp_length_max(8.) * flight;
                aim.y += (0.5 * shot.gravity * flight - shot.lift) * flight;
            }
            aim
        } else {
            self.watch
        };
        let angle = delta.x.atan2(-delta.z) - p.yaw;
        let yaw = angle.sin().atan2(angle.cos());
        let pitch = delta.y.atan2(flat(delta).length()) - p.pitch;
        let step = dt.max(0.001);
        let sensitivity = 1. - p.aim * 0.6;
        i.turn = (yaw / step).clamp(-7., 7.) / (2.65 * sensitivity);
        i.look = (pitch / step).clamp(-5., 5.) / (1.95 * sensitivity);

        if support.is_some() {
            i.aim = true;
        } else if let Some(z) = contact {
            if let Some(m) = close {
                let body = p.pos + Vec3::Y * 1.18;
                let height = z.center().y - body.y;
                i.jump = p.grounded && gap < m.reach && (1.5..3.5).contains(&height);
                i.fire = gap < m.reach * 0.95
                    && yaw.abs() < 0.3
                    && height.abs() < 1.75
                    && visible_segment(&g.world.obstacles, body, z.center(), 0.025);
            } else {
                i.aim = g.uses_zoom() && gap > 6. && p.reload <= 0.;
                i.fire = gap < ballistics::range(&g.hero.id).far
                    && p.reload <= 0.
                    && yaw.abs() < 0.08
                    && pitch.abs() < 0.08
                    && visible_segment(&g.world.obstacles, g.eye(), g.eye() + delta, 0.015);
            }
            i.fire &= g.time >= self.fire_at;
            if close.is_some() && !i.fire && yaw.abs() < 0.6 {
                i.aim = match g.hero.id.as_str() {
                    "vitoria" => gap < 12. && (z.wind > 0. || p.hurt > 0.
                        || g.hand_shield(0, true).is_some_and(|s| s.raised)),
                    "dioneia" => gap > 3. && (p.stance.active()
                        || (p.hurt > 0. && p.hp < p.hp_max * 0.6)),
                    _ => false,
                };
            }
        } else {
            i.reload = close.is_none() && p.reload <= 0. && p.ammo < p.clip / 2;
        }
        if think {
            Self::abilities(g, host, gap, &mut i);
        }
        // Player movement is relative to the heading *after* this tick's turn.
        let heading = p.yaw + i.turn * dt * 2.65 * sensitivity;
        let toward = flat(self.goal - p.pos);
        i.sprint = !i.fire && !i.aim && toward.length() > 2.;
        let movement = toward.clamp_length_max(if i.aim { 0.5 } else { 1. });
        i.forward = movement.dot(direction(heading, 0.));
        i.side = movement.dot(Vec3::new(heading.cos(), 0., heading.sin()));
        i
    }

    // Hold a position instead of walking circles between targets. Only turn
    // toward public warnings and check the other sectors in short glances.
    fn guard(&mut self, g: &Game, host: Option<&Enemy>) {
        let p = &g.player;
        let core = g.core.pos;
        let close = melee(&g.hero.id).is_some();
        if g.core.hit > 0. && dist(p.pos, core) > 0.5 {
            self.watch = flat(core - p.pos);
            self.post = Some(core);
            self.scan_at = g.time + 0.55;
        } else if g.time >= self.scan_at {
            if let Some(mut lane) = g.announced_entrance() {
                if let (Some(a), Some(other)) = (host, g.announced_secondary_entrance()) {
                    // Split the lanes: stand on the side farther from our partner.
                    let ally = flat(a.pos - core);
                    if ally.dot(flat(lane - core).normalize_or_zero())
                        > ally.dot(flat(other - core).normalize_or_zero()) {
                        lane = other;
                    }
                }
                self.watch = flat(lane - p.pos);
                let side = flat(lane - core).normalize_or_zero();
                self.post = Some(core + side * if close { 2.7 } else { 4.8 });
            } else {
                self.watch = direction(p.yaw + 1.75, -0.08);
            }
            self.scan_at = g.time + 1.05;
        }
    }

    fn abilities(g: &Game, host: Option<&Enemy>, gap: f32, i: &mut Input) {
        let p = &g.player;
        let hurt = p.hp < p.hp_max * 0.72
            || host.is_some_and(|a| a.hp < a.hp_max * 0.72 && dist(p.pos, a.pos) < 7.);
        let radius = surge(&g.hero.id).radius;
        i.surge = p.surge.charge >= 100.
            && !p.surge.active()
            && match g.hero.id.as_str() {
                "hortela" => {
                    hurt || (g.core.hp_max - g.core.hp >= 36. && dist(p.pos, g.core.pos) < radius)
                }
                "lavanda" | "maracuja" => hurt,
                "coco" => hurt || i.fire,
                "dioneia" => gap < 6.,
                "milho" => g.can_root_surge() && gap < MILHO_RADIUS,
                _ if radius > 0. => gap < radius,
                _ => i.fire,
            };
        if g.repeat_name().is_some() {
            i.power = match g.hero.id.as_str() {
                "lirio" => i.fire && g.power_preview().valid,
                "abacaxi" => i.fire,
                "milho" => gap < 3. || gap > 18. || p.hp < p.hp_max * 0.3,
                _ => false,
            };
            return;
        }
        if p.power_cd > 0. || g.return_window() > 0. {
            return;
        }
        let use_power = match g.hero.id.as_str() {
            "hortela" => {
                let radius = crate::orchard::MINT_GARDEN_RADIUS;
                p.hp < p.hp_max * 0.72
                    || host.is_some_and(|a| a.hp < a.hp_max * 0.8 && dist(p.pos, a.pos) < radius)
                    || (g.core.hp_max - g.core.hp > 30. && dist(p.pos, g.core.pos) < radius)
            }
            "lavanda" => hurt,
            "abacaxi" => gap <= crate::orchard::CROWN_REACH && i.fire,
            "pimenta" | "cebola" | "orquidea" => gap < 8.,
            "milho" => (4.5..16.).contains(&gap) && i.fire && !hurt,
            "vitoria" => gap < 8. && !i.aim,
            "pitaya" => (3.5..10.).contains(&gap),
            "cacau" => {
                if g.armored() {
                    gap > 7.
                } else {
                    gap < 4. && hurt
                }
            }
            "bambu" | "melancia" | "maracuja" | "bananeira" | "lirio" => i.fire,
            // Avoid blocking a lane with a wall or committing the
            // inherited hero to a tunnel, stance or planted position.
            _ => false,
        };
        i.power = use_power && g.power_preview().valid;
    }

    fn position(&mut self, g: &Game, enemy: Option<&Enemy>, host: Option<&Enemy>) -> Vec3 {
        let p = &g.player;
        let core = g.core.pos;
        let close = melee(&g.hero.id);
        let range = ballistics::range(&g.hero.id);
        let retreat = p.reload > 0. || p.hp < 0.30 * p.hp_max;
        let ideal = close.map_or_else(
            || (range.full * 0.6).clamp(4., 9.) + if retreat { 3. } else { 0. },
            |m| m.reach * 0.65,
        );
        let mut best = (f32::INFINITY, p.pos);
        for n in 0..9 {
            let step = if n == 8 {
                Vec3::ZERO
            } else {
                direction(n as f32 * std::f32::consts::FRAC_PI_4, 0.)
            };
            let mut next = p.pos;
            g.world.move_player_step(&mut next, step, 0, p.grounded);
            let gap = dist(core, next);
            let mut cost = (gap - 5.).abs() * 0.25
                + (gap - 9.).max(0.) * 1.7
                + (step.length() - dist(p.pos, next)).max(0.) * 2.;
            if let Some(a) = host {
                cost += (2. - dist(next, a.pos)).max(0.) * 2.;
            }
            if let Some(z) = enemy {
                cost += (dist(next, z.pos) - ideal).abs();
                if !visible_segment(
                    &g.world.obstacles,
                    next + Vec3::Y * p.eye,
                    z.center(),
                    0.025,
                ) {
                    cost += 2.;
                }
            } else if let Some(post) = self.post {
                cost += dist(next, post) * 0.75;
            }
            if cost < best.0 {
                best = (cost, next);
            }
        }
        // Route around cover on the way back or when the eye clears a
        // barrier that prevents a close-range plant from reaching its prey.
        let goal = if dist(p.pos, core) > 10. {
            core
        } else if let Some(z) = enemy.filter(|z| close.is_some() && dist(p.pos, z.pos) > ideal) {
            z.pos
        } else {
            return best.1;
        };
        if !g.world.walk_segment(p.pos, goal, PLAYER_RADIUS, 1.8) {
            let nav = self
                .nav
                .get_or_insert_with(|| Navigation::with_bounds(g.world.half));
            let route = nav.walk_route(&g.world, p.pos, goal, PLAYER_RADIUS, 1.8);
            if let Some(next) = route.into_iter().find(|&v| dist(v, p.pos) > 0.15) {
                return next;
            }
        }
        best.1
    }
}
