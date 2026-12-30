//! Ejected parts from zombie weapons. Plant shots only emit the projectile
//! and its own firing effects. One release per shot, even for multiple pellets.
use super::*;
use broto_sim::space::wall_distance;

const MAX_SHELLS: usize = 48;

#[derive(Clone, Copy)]
enum Material {
    Brass,
    Ice,
    Hull(Vec3, Vec3),
}

fn material(weapon: &str) -> Option<Material> {
    let tones = match weapon {
        "maquinista" | "mergulhador" | "cartografo" | "almirante" | "faroleiro" => return Some(Material::Brass),
        "geada" | "matriarca" => return Some(Material::Ice),
        "medico" => ("#19bc9b", "#bcffec"),
        "apicultor" => ("#ffad26", "#fff697"),
        _ => return None,
    };
    Some(Material::Hull(color(tones.0), color(tones.1)))
}

pub(super) struct Shell {
    pos: Vec3,
    velocity: Vec3,
    material: Material,
    size: f32,
    roll: f32,
    age: f32,
    bounced: bool,
    settled: bool,
}

impl Shell {
    fn step(&mut self, game: &Game, dt: f32) {
        self.age += dt;
        if self.settled || dt <= 0. {
            return;
        }
        self.roll += dt * if self.bounced { 5. } else { 13. };
        let before = self.pos;
        let gravity = Vec3::NEG_Y * 11.8;
        let displacement = (self.velocity + 0.5 * dt * gravity) * dt;
        self.velocity += dt * gravity;
        let direction = displacement.normalize_or_zero();
        let distance = displacement.length();
        let stop = wall_distance(
            &game.world.obstacles,
            before,
            direction,
            distance,
            self.size * 0.54,
        );
        self.pos += direction * stop.max(0.);
        if stop < distance {
            // One small bounce on the floor, also on raised platforms.
            // Dropping out on a side impact keeps shells out of walls.
            let floor = game.world.support_below(self.pos, self.size, before.y);
            if (self.pos.y - floor).abs() > self.size * 1.4 || direction.y >= 0. {
                self.age = 1.;
            } else if self.bounced {
                self.settled = true;
            } else {
                self.pos.y = floor + self.size;
                self.bounced = true;
                self.velocity *= v(0.46, -0.27, 0.46);
            }
        }
    }

    fn draw(&self, draw: &mut DrawList) {
        let alpha = ((0.94 - self.age) / 0.26).clamp(0., 0.99);
        let r = self.size;
        let q = rot(self.roll, self.roll * 0.47, self.roll * 0.31);
        let axis = q * Vec3::Y * r;
        match self.material {
            Material::Hull(shell, rim) => {
                draw.add(BALL, self.pos, r * v(0.78, 1.20, 0.54), shell, q, alpha);
                draw.add(
                    LIGHT,
                    self.pos + axis * 0.74,
                    r * v(0.64, 0.59, 0.42),
                    rim,
                    q,
                    alpha * 0.92,
                );
            }
            Material::Brass => {
                draw.add(
                    TUBE,
                    self.pos,
                    r * v(0.58, 2.63, 0.58),
                    color("#d6943d"),
                    q,
                    alpha,
                );
                draw.add(
                    TUBE,
                    self.pos - axis * 1.18,
                    r * v(0.70, 0.37, 0.7),
                    color("#ffe391"),
                    q,
                    alpha,
                );
                draw.add(
                    TUBE,
                    self.pos + axis * 1.32,
                    r * v(0.44, 0.05, 0.44),
                    color("#553425"),
                    q,
                    alpha,
                );
            }
            Material::Ice => {
                draw.add(
                    CHIP,
                    self.pos,
                    r * v(0.72, 1.64, 0.78),
                    color("#65cbff"),
                    q,
                    alpha,
                );
                draw.add(
                    CHIP,
                    self.pos + axis * 0.81,
                    r * v(0.39, 0.81, 0.45),
                    color("#d7fbff"),
                    q,
                    alpha,
                );
            }
        }
    }
}

impl Props {
    pub(super) fn release_shells(&mut self, game: &Game, events: &[Event], reduced: bool) {
        if reduced {
            return;
        }
        for e in events {
            if self.shells.len() >= MAX_SHELLS {
                break;
            }
            let (kind, origin, dir, local) = match e.kind.as_str() {
                "shot" => (&e.name, self.muzzle(0), game.forward(), true),
                "sound"
                    if e.source == "world"
                        && matches!(e.name.as_str(), "npc_gun" | "cannon" | "spit") =>
                {
                    let Some(z) = game
                        .enemies
                        .iter()
                        .chain(&game.allies)
                        .find(|z| z.id == e.id)
                    else {
                        continue;
                    };
                    (
                        &z.kind,
                        self.muzzle(z.id),
                        Quat::from_rotation_y(z.angle) * Vec3::Z,
                        false,
                    )
                }
                _ => continue,
            };
            let (Some(material), Some(origin)) = (material(kind), origin) else {
                continue;
            };
            let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
            let side = if local {
                1.
            } else if e.id % 2 == 0 {
                1.
            } else {
                -1.
            };
            let noise = rand(&mut self.rng);
            let size = if local { 0.018 } else { 0.042 };
            let pos = origin - dir * (size * 3.) + right * (size * 1.55 * side);
            if !broto_sim::space::visible_segment(&game.world.obstacles, origin, pos, 0.) {
                continue;
            }
            self.shells.push(Shell {
                material,
                pos,
                size,
                velocity: (right * (1.26 + noise * 0.66) * side + Vec3::Y * (1.25 + 0.54 * noise)
                    - dir * 0.38)
                    * if local { 0.87 } else { 1.29 },
                age: 0.,
                roll: noise * TAU,
                bounced: false,
                settled: false,
            });
        }
    }

    pub(super) fn draw_shells(&mut self, draw: &mut DrawList, game: &Game, dt: f32, reduced: bool) {
        if reduced {
            self.shells.clear();
            return;
        }
        self.shells.retain_mut(|s| {
            s.step(game, dt);
            if s.age >= 0.94 {
                return false;
            }
            s.draw(draw);
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plant_shots_never_eject_shells_locally_or_on_another_actor() {
        let mut g = Game::new(Default::default(), 18);
        g.world.obstacles.clear();
        let origin = Vec3::Y * 1.6;
        let mut props = Props::new();
        let actor = g.add_enemy("marujo", origin);
        let id = g.enemies[actor].id;
        props.set_muzzle(0, origin);
        props.set_muzzle(id, origin);
        let remote = Event {
            kind: "sound".into(),
            source: "world".into(),
            name: "npc_gun".into(),
            id,
            ..Default::default()
        };
        for h in &broto_sim::data().plants {
            let shot = Event {
                kind: "shot".into(),
                name: h.id.clone(),
                ..Default::default()
            };
            g.enemies[actor].kind = h.id.clone();
            props.release_shells(&g, &[shot, remote.clone()], false);
            assert!(props.shells.is_empty(), "{}", h.id);
        }
        g.enemies[actor].kind = "maquinista".into();
        props.release_shells(&g, &[remote], false);
        assert_eq!(props.shells.len(), 1);
        assert!(matches!(props.shells[0].material, Material::Brass));
    }

    #[test]
    fn brass_rises_drops_bounces_and_expires_without_changing_the_game() {
        let mut g = Game::new(Default::default(), 18);
        g.world.obstacles.clear();
        g.world.walkable.clear();
        let mut props = Props::new();
        let fired = Event {
            kind: "shot".into(),
            name: "maquinista".into(),
            ..Default::default()
        };
        let origin = Vec3::Y * 1.6;
        props.frame(&g, 0., &[fired.clone()], origin, false);
        assert_eq!(props.shells.len(), 1);
        let y = props.shells[0].pos.y;
        let mut apex = y;
        let mut bounce = false;
        for _ in 0..60 {
            props.draw_shells(&mut DrawList(Vec::new()), &g, 1. / 60., false);
            if let Some(s) = props.shells.first() {
                apex = apex.max(s.pos.y);
                assert!(s.pos.y >= 0.);
                bounce |= s.bounced;
            }
        }
        assert!(apex > y + 0.035 && bounce && props.shells.is_empty());
        props.frame(&g, 1. / 30., &[fired.clone()], origin, true);
        assert!(props.shells.is_empty());
        props.frame(&g, 0., &vec![fired; 100], origin, false);
        assert_eq!(props.shells.len(), MAX_SHELLS);
        assert!(g.bullets.is_empty());
    }
}
