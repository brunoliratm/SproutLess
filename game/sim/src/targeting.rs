//! Shared forecasts for powers. A preview never modifies the encounter or
//! consumes ammunition/cooldown. The combat implementation uses the same data.
use crate::kits::*;
use crate::space::*;
use crate::*;

#[derive(Debug, Clone)]
pub struct PowerPreview {
    pub center: Vec3,
    pub radius: f32,
    pub seconds: f32,
    pub valid: bool,
    pub reason: &'static str,
    pub paths: Vec<Vec<Vec3>>,
    pub centers: Vec<Vec3>,
    pub affects_self: bool,
    pub kind: &'static str,
    /// A second concentric area, e.g. Lavanda's immediate group heal.
    pub secondary_radius: f32,
    /// Duration of a concurrent personal effect.
    pub secondary_seconds: f32,
    pub(crate) enemy: Option<usize>,
    pub(crate) deployment: Option<Defense>,
    pub(crate) keg_apex: Option<f32>,
    pub(crate) salvo: Vec<Field>,
    pub(crate) tide: tide::Tide,
}
impl PowerPreview {
    pub(crate) fn new(
        center: Vec3,
        radius: f32,
        seconds: f32,
        kind: &'static str,
        affects_self: bool,
    ) -> Self {
        Self {
            center,
            radius,
            seconds,
            valid: true,
            reason: "",
            paths: Vec::new(),
            centers: Vec::new(),
            affects_self,
            kind,
            secondary_radius: 0.,
            secondary_seconds: 0.,
            enemy: None,
            deployment: None,
            keg_apex: None,
            salvo: Vec::new(),
            tide: Default::default(),
        }
    }
    pub(crate) fn invalid(mut self, reason: &'static str) -> Self {
        self.valid = false;
        self.reason = reason;
        self
    }
}
#[derive(Clone, Copy)]
pub(crate) struct ProjectileSpec {
    pub speed: f32,
    pub lift: f32,
    pub gravity: f32,
    pub size: f32,
    pub life: f32,
}
pub(crate) fn projectile_weapon(id: &str) -> bool {
    matches!(
        id,
        "arqueiro" | "melancia" | "cebola" | "bomba" | "cuspidor" | "bananeira" | "coco"
    )
}

pub(crate) fn projectile_spec(id: &str) -> ProjectileSpec {
    let (speed, lift, gravity, size) = match id {
        "melancia" => (28., 2.6, 11.2, 0.20),
        "bomba" => (22.5, 3.7, 12.6, 0.215),
        "arqueiro" => (62., 0., 2.65, 0.05),
        "coco" => (31., 2.15, 10.2, 0.22),
        "bananeira" => (27., 3.5, 12.2, 0.16),
        _ => (34., 0.7, 3.1, 0.125),
    };
    ProjectileSpec {
        speed,
        lift,
        gravity,
        size,
        life: 3.3,
    }
}
pub(crate) const RAIN_BLAST: f32 = 3.65;
pub(crate) const ARROW_BLAST: f32 = 2.95;
pub(crate) const DASH_SPEED: f32 = 30.;
pub const DASH_SECONDS: f32 = 0.175;
pub(crate) fn dash_direction(yaw: f32, forward: f32, side: f32) -> Vec3 {
    let mag = side.hypot(forward);
    if mag > 0.1 {
        Vec3::new(
            yaw.cos() * side + yaw.sin() * forward,
            0.,
            yaw.sin() * side - yaw.cos() * forward,
        ) / mag.max(1.)
    } else {
        direction(yaw, 0.)
    }
}
impl Game {
    /// Collisions for player projectiles use the same swept ray in gameplay
    /// and forecast, including the volume of an enemy and the shot radius.
    pub(crate) fn projectile_contact(
        &self,
        pos: Vec3,
        dir: Vec3,
        distance: f32,
        size: f32,
    ) -> (f32, Option<usize>) {
        let wall = wall_distance(
            &self.world.obstacles,
            pos,
            dir,
            distance + 0.001,
            size * 0.55,
        );
        if let Some(&(i, t, _)) = self.body_hits(pos, dir, wall, size).first() {
            (t, Some(i))
        } else {
            (wall, None)
        }
    }
    fn aimed_ground(&self) -> Vec3 {
        let eye = self.eye();
        let dir = self.forward();
        let reach = if self.hero.id == "melancia" { 26. } else { 17. };
        let limit = wall_distance(&self.world.obstacles, eye, dir, reach, 0.);
        if let Some((i, _, _)) = self.body_hits(eye, dir, limit, 0.22).first() {
            return self.surface(self.enemies[*i].pos);
        }
        let pos = eye + dir * (limit - 0.45).max(0.2);
        let [x, z] = self.world.half.map(|m| m - 0.6);
        self.surface(Vec3::new(
            pos.x.clamp(-x, x),
            pos.y.max(0.),
            pos.z.clamp(-z, z),
        ))
    }
    pub(crate) fn open_sky(&self, center: Vec3) -> bool {
        wall_distance(
            &self.world.obstacles,
            center + Vec3::Y * 0.36,
            Vec3::Y,
            14.,
            0.,
        ) >= 13.99
    }

    fn ground_preview(
        &self,
        radius: f32,
        seconds: f32,
        kind: &'static str,
        open_sky: bool,
    ) -> PowerPreview {
        let center = self.aimed_ground();
        let mut p = PowerPreview::new(center, radius, seconds, kind, false);
        if !self.world.can_stand_height(center, 0.06, 0.35) {
            return p.invalid("Mire em uma área livre.");
        }
        if !visible_segment(
            &self.world.obstacles,
            self.eye(),
            center + Vec3::Y * 0.36,
            0.015,
        ) {
            return p.invalid("O caminho da habilidade está bloqueado.");
        }
        if open_sky {
            if !self.open_sky(center) {
                return p.invalid("Área coberta. Mire a céu aberto.");
            }
            p.secondary_radius = radius * 0.82
                + if self.hero.id == "arqueiro" {
                    ARROW_BLAST
                } else {
                    RAIN_BLAST
                };
        }
        p
    }
    pub(crate) fn tether_motion(&self, enemy: usize) -> Vec3 {
        let z = &self.enemies[enemy];
        let n = (1. - 3. / dist(z.pos, self.player.pos).max(0.01)).max(0.);
        flat(self.player.pos - z.pos) * n
    }
    fn tether_preview(&self) -> PowerPreview {
        let eye = self.eye();
        let dir = self.forward();
        let limit = wall_distance(&self.world.obstacles, eye, dir, 30., 0.);
        let mut p = PowerPreview::new(
            eye + dir * limit,
            0.,
            if self.teams { 0.48 } else { 1.25 },
            "puxao",
            false,
        );
        let Some(&(i, _, _)) = self.body_hits(eye, dir, limit, 1.25).first() else {
            return self.surface_tow_preview(eye, dir);
        };
        let center = self.enemies[i].center();
        if !visible_segment(&self.world.obstacles, eye, center, 0.015) {
            p.paths.push(vec![eye, eye + dir * limit]);
            return p.invalid("Adversário atrás da cobertura.");
        }
        p.center = center;
        p.enemy = Some(i);
        p.paths.push(vec![eye, center]);
        let from = self.enemies[i].pos;
        if self.enemies[i].spawn_protection > 0. {
            return p.invalid("O alvo está protegido.");
        }
        let mut moved = self.enemies[i].clone();
        let motion = self.tether_motion(i);
        moved.displace(motion, true);
        // Long pulls can outlast the short team stun. Both participants
        // recover relative to the end of the travel, not a point mid-air.
        p.seconds = p.seconds.max(moved.impulse.remaining());
        moved.knockback(&self.world, motion);
        let to = moved.pos;
        p.paths.push(vec![from + Vec3::Y * 0.3, to + Vec3::Y * 0.3]);
        p.centers.push(to);
        p
    }

    fn surface_tow_preview(&self, eye: Vec3, ray: Vec3) -> PowerPreview {
        let pos = self.player.pos;
        let limit = wall_distance(&self.world.obstacles, eye, ray, 14., 0.);
        let anchor = eye + ray * limit;
        let mut p = PowerPreview::new(pos, 0., TOW_SECONDS, "tracao", true);
        p.paths.push(vec![eye, anchor]);
        if !self.player.grounded || self.player.dash > 0. {
            return p.invalid("Volte ao chão para se ancorar.");
        }
        if limit >= 13.99 {
            return p.invalid("Mire em uma superfície sólida ou em um adversário.");
        }
        // wall_distance also hits the open ground and a terrace's top.
        // An anchor must contact a face that spans both sides of the
        // impact height. A floor, sky or ceiling cannot tow the actor.
        let horizontal = flat(ray).normalize_or_zero();
        if horizontal == Vec3::ZERO
            || [-0.08, 0.08].into_iter().any(|y| {
                let probe = anchor - horizontal * 0.14 + Vec3::Y * y;
                wall_distance(&self.world.obstacles, probe, horizontal, 0.28, 0.) >= 0.279
            })
        {
            return p.invalid("Mire em uma parede ou em um adversário.");
        }
        if flat(anchor - pos).length() < self.tide_player_minimum_range(anchor) {
            return p.invalid("Ponto de ancoragem próximo demais.");
        }
        let Some((plan, path)) = self.tide_path(Target::Player, anchor) else {
            return p.invalid("O caminho do cabo está bloqueado.");
        };
        p.tide = plan;
        p.paths.push(path.into_iter().map(|p|p+Vec3::Y * 0.3).collect());
        p.center = plan.end();
        p.centers.push(p.center);
        p
    }

    fn orchid_preview(&self) -> PowerPreview {
        let pos = self.player.pos;
        let mut p = PowerPreview::new(pos, 0., techniques::UPDRAFT_LIFE, "planagem", true);
        if !self.player.grounded || self.player.dash > 0. {
            return p.invalid("Volte ao chão para decolar.");
        }
        let ceiling = ceiling_height(&self.world.obstacles, pos, PLAYER_RADIUS, 1.8, pos.y);
        if ceiling - pos.y < 1.2 {
            return p.invalid("Pouco espaço acima de você.");
        }
        let mut top = pos;
        let mut velocity = ORCHID_LAUNCH;
        let mut path = vec![pos];
        while velocity > 0. {
            let dt = 1. / 45.;
            velocity -= 23. * dt;
            if velocity <= 0. {
                break;
            }
            top.y = (top.y + velocity * dt).min(ceiling);
            path.push(top);
            if top.y >= ceiling {
                break;
            }
        }
        p.center = top;
        p.paths.push(path);
        p
    }
    /// Describes the actual power footprint at the current aim. The caller
    /// checks cooldown separately. Secondary effects have their own bounds
    /// or duration; projectile trajectories are predicted at current poses.
    pub fn power_preview(&self) -> PowerPreview {
        let pos = self.player.pos;
        let area = |r, t, buff| PowerPreview::new(pos, r, t, "area", buff);
        let personal = |t| PowerPreview::new(pos, 0., t, "pessoal", true);
        if self.repeat_name().is_some() {
            match self.hero.id.as_str() {
                "milho" => return area(MILHO_SMALL, self.player.pop_prepare, false),
                "mergulhador" | "ferreiro" | "cuspidor" | "vitoria" => return personal(0.),
                _ => {}
            }
        }
        match self.hero.id.as_str() {
            "hortela" | "pimenta" | "abacaxi" | "cebola" | "lavanda" => self.orchard_preview(),
            "ferreiro" | "roqueiro" | "apicultor" | "marujo" | "cuspidor" | "ninja" => self.vanguard_preview(),
            "arqueiro" | "lirio" | "pitaya" | "vitoria" => self.artifacts_preview(),
            "bambu" => personal(7.),
            "medico" => PowerPreview::new(pos, 7., 4., "plantao", true),
            "cartografo" => self.ground_preview(6., 6., "baliza", false),
            "melancia" => {
                let mut p = self.ground_preview(
                    techniques::MORTAR_RADIUS,
                    techniques::MORTAR_LIFE,
                    "morteiro",
                    true,
                );
                p.secondary_radius = 0.;
                if p.valid {
                    p.salvo = self.mortar_salvo(self.eye(), p.center, &self.hero.color);
                    let Some(first) = p.salvo.first().filter(|f| f.sequence == 0) else {
                        return p.invalid("O arco do morteiro está bloqueado.");
                    };
                    let path = (0..=ballistics::KEG_STEPS)
                        .filter_map(|i| {
                            first.flight_position(
                                first.max * i as f32 / ballistics::KEG_STEPS as f32,
                            )
                        })
                        .collect();
                    p.paths.push(path);
                    p.centers
                        .extend(p.salvo.iter().filter(|f| f.sequence < 5).map(|f| f.pos));
                }
                p
            }
            "coco" => {
                let (d, ok) = self.placement(DefenseKind::Wall, pos, self.aimed_ground(), true, 0);
                let b = d.bounds();
                let mut p = PowerPreview::new(d.pos, 0., d.time, "paliçada", false);
                for y in [0.04, b.h - d.pos.y] {
                    let points = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.), (-1., -1.)]
                        .map(|(x, z)| d.pos + Vec3::new(b.w * x * 0.5, y, b.d * z * 0.5));
                    p.paths.push(points.to_vec());
                }
                for i in 0..4 {
                    p.paths.push(vec![p.paths[0][i], p.paths[1][i]]);
                }
                p.deployment = Some(d);
                if !ok {
                    p = p.invalid("Sem espaço. Aponte para um trecho de chão livre.");
                }
                p
            }
            "orquidea" => self.orchid_preview(),
            "cacau" if self.armored() && self.player.gauge.heat > 0. => {
                let mut p = PowerPreview::new(pos, 0., 0., "calor", false);
                let start = pos + Vec3::Y * 0.87;
                let arc = self.shell_front(start, direction(self.player.yaw,0.), self.player.gauge.reach());
                p.paths.push(vec![start,arc[0]]);
                p.paths.push(vec![start,*arc.last().unwrap()]);
                p.paths.push(arc);
                p
            }
            "cacau" | "maquinista" => personal(0.),
            "dioneia" if self.buried() => personal(0.),
            "dioneia" if self.return_window() > 0. => {
                let p = personal(self.return_window());
                if self.player.grounded {
                    p
                } else {
                    p.invalid("Pouse para voltar pelo túnel.")
                }
            }
            "dioneia" => {
                let mut tunnel = PowerPreview::new(pos, 0., TUNNEL_SECONDS, "túnel", true);
                if !self.player.grounded
                    || pos.y > self.world.terrain_height(pos, PLAYER_RADIUS) + 0.01
                    || self.player.dash > 0.
                {
                    return tunnel.invalid("Volte ao chão para cavar.");
                }
                // Illustrate a straight path using the same footprint and solid
                // obstacles as the player. Steering is free once underground.
                let mut end = pos;
                let step = direction(self.player.yaw, 0.)
                    * self.player.speed
                    * forms::TUNNEL_SPEED
                    * TUNNEL_SECONDS
                    / 64.;
                let mut path = vec![pos + Vec3::Y * 0.09];
                for _ in 0..64 {
                    let next = end + step;
                    self.world
                        .move_player_step(&mut end, step, self.base_index(false), true);
                    end.y = self.world.support_below(end, PLAYER_RADIUS, end.y);
                    path.push(end + Vec3::Y * 0.09);
                    if flat(next - end).length_squared() > 0.0001 {
                        break;
                    }
                }
                tunnel.paths.push(path);
                tunnel.center = end;
                tunnel
            }
            "milho" => {
                let p = area(MILHO_RADIUS, MILHO_PREPARE, true);
                if !self.player.grounded || self.player.dash > 0. {
                    p.invalid("Volte ao chão para criar raízes.")
                } else {
                    PowerPreview {
                        kind: "enraizamento",
                        ..p
                    }
                }
            }
            "maracuja" => self.ground_preview(techniques::POLLEN_RADIUS, 4.8, "campo", false),
            "bananeira" => self.ground_preview(4.6, 8., "campo", false),
            "mergulhador" => self.tether_preview(),
            "geada" => self.ground_preview(5.5, 5., "campo", false),
            "bomba" => {
                let mut p = self.ground_preview(6., 1.05, "campo", false);
                if p.valid {
                    use ballistics::{keg_path, KEG_STEPS};
                    let from = self.eye();
                    let Some(apex) = self.keg_arc(from, p.center) else {
                        return p.invalid("Pouco espaço para o barril.");
                    };
                    p.keg_apex = Some(apex);
                    p.paths.push(
                        (0..=KEG_STEPS)
                            .map(|i| keg_path(from, p.center, apex, i as f32 / KEG_STEPS as f32))
                            .collect(),
                    );
                }
                p
            }
            _ => personal(0.).invalid("Habilidade indisponível."),
        }
    }
    pub fn dash_preview(&self, forward: f32, side: f32) -> Vec3 {
        let mut pos = self.player.pos;
        let mut vy = self.player.vy;
        let d = dash_direction(self.player.yaw, forward, side);
        let mut remaining = DASH_SECONDS;
        while remaining > 0.00001 {
            let dt = remaining.min(1. / 45.);
            remaining -= dt;
            let grounded =
                vy <= 0. && pos.y <= self.world.support_below(pos, PLAYER_RADIUS, pos.y) + 0.003;
            self.world.move_player_step(
                &mut pos,
                d * DASH_SPEED * dt,
                self.base_index(false),
                grounded,
            );
            let old_y = pos.y;
            vy -= 23. * dt;
            pos.y += dt * vy;
            if vy > 0. {
                let ceiling = ceiling_height(&self.world.obstacles, pos, PLAYER_RADIUS, 1.8, old_y);
                if pos.y > ceiling {
                    pos.y = ceiling;
                    vy = 0.;
                }
            }
            let floor = self.world.support_below(pos, PLAYER_RADIUS, old_y);
            if pos.y <= floor {
                pos.y = floor;
                vy = 0.
            }
        }
        pos
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arena(hero: &str, zombie: bool, obstacles: Vec<Obstacle>) -> Game {
        let mut g = Game::new(
            Config {
                mode: if zombie { "equipes" } else { "treino" }.into(),
                side: if zombie { "zombie" } else { "plant" }.into(),
                fighter: if zombie { hero } else { "marujo" }.into(),
                plant: if zombie { "abacaxi" } else { hero }.into(),
                ..Default::default()
            },
            22,
        );
        g.world = Map {
            half: [24.; 2],
            bases: None,
            id: "test".into(),
            name: "Teste".into(),
            description: String::new(),
            accent: String::new(),
            obstacles,
            walkable: vec![],
            spawns: vec![[0., -15.]],
            pickups: vec![],
            zones: vec![],
            rooms: vec![],
        };
        g.enemies.clear();
        g.allies.clear();
        g.bullets.clear();
        g.fields.clear();
        g.events.clear();
        g.pickups.clear();
        g.nav = Navigation::default();
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = -0.18;
        g.player.power_cd = 0.;
        g
    }
    #[test]
    fn all_powers_forecast_without_modifying_state() {
        for (zombie, roster) in [(false, &data().plants), (true, &data().fighters)] {
            for hero in roster {
                let mut g = arena(&hero.id, zombie, vec![]);
                if hero.id == "mergulhador" {
                    g.add_enemy("marujo", Vec3::new(0., 0., -8.));
                }
                let before = (
                    g.player.ammo,
                    g.player.hp,
                    g.player.power_cd,
                    g.events.len(),
                );
                let preview = g.power_preview();
                assert!(preview.valid, "{}: {}", hero.id, preview.reason);
                assert!(
                    preview.center.is_finite() && preview.radius >= 0. && preview.seconds >= 0.
                );
                assert_eq!(
                    (
                        g.player.ammo,
                        g.player.hp,
                        g.player.power_cd,
                        g.events.len()
                    ),
                    before
                );
                g.player.power_cd = 9.;
                assert!(g.power_preview().valid, "cooldown fora da previsão");
            }
        }
    }
    #[test]
    fn campo_sobre_uma_caixa_mantem_a_altura_ao_ativar() {
        let crate_top = Obstacle {
            shape: 0,
            x: 0.,
            z: 0.,
            w: 2.,
            d: 2.,
            base: 0.,
            h: 1.25,
        };
        for hero in ["pimenta", "hortela", "lavanda"] {
            let mut g = arena(hero, false, vec![crate_top.clone()]);
            g.player.pos.y = 1.25;
            let f = g.power_preview();
            assert_eq!(f.center.y, 1.25);
            g.use_power();
            assert!(f.valid, "{hero} {}", f.reason);
            match hero {
                "pimenta" => assert_eq!(g.orchard.embers[0].seeds[0].pos, f.center),
                "hortela" => assert_eq!(g.orchard.mint[0].center, f.center),
                _ => {
                    assert_eq!(g.orchard.buds.len(), 3);
                    for (bud, p) in g.orchard.buds.iter().zip(&f.centers) {
                        assert_eq!(bud.pos, *p);
                        assert!((bud.source.y - 1.25 - 0.91).abs() < 1e-4);
                    }
                }
            }
            assert!(g.between(f.center, g.eye()));
        }
    }
    #[test]
    fn projected_field_matches_cast_and_roof_failure_is_free() {
        let mut g = arena("melancia", false, vec![]);
        let p = g.power_preview();
        assert!(p.valid);
        g.use_power();
        assert_eq!(g.fields.len(), 6);
        assert_eq!(p.centers.len(), 5);
        let field = &g.fields[0];
        assert_eq!(field.pos, p.center);
        assert_eq!(field.r, p.radius);
        assert_eq!(g.fields.last().unwrap().life, p.seconds);
        for (shell, point) in g.fields.iter().zip(&p.centers) {
            assert_eq!(shell.pos, *point);
        }
        assert_eq!(field.flight_position(field.max), p.paths[0].last().copied());
        let roof = Obstacle {
            shape: 0,
            x: 0.,
            z: -6.,
            w: 10.,
            d: 14.,
            base: 3.8,
            h: 4.2,
        };
        let mut g = arena("melancia", false, vec![roof]);
        g.player.spawn_protection = 1.5;
        let p = g.power_preview();
        assert!(!p.valid);
        assert_eq!(p.reason, "Área coberta. Mire a céu aberto.");
        g.use_power();
        assert!(g.fields.is_empty());
        assert_eq!(g.player.power_cd, 0.);
        assert_eq!(g.player.spawn_protection, 1.5);
    }

    #[test]
    fn keg_commitment_preserves_the_projected_arc_after_cover_is_placed() {
        let mut g = arena("bomba", true, vec![]);
        let preview = g.power_preview();
        assert!(preview.valid, "{}", preview.reason);
        let from = g.eye();
        g.use_power();
        let barrel = g.fields[0].clone();
        assert_eq!(barrel.thrown, Some(from));
        assert_eq!(barrel.pos, preview.center);
        assert_eq!(barrel.keg_apex, preview.keg_apex);
        let apex = barrel.keg_apex.unwrap();
        for (i, point) in preview.paths[0].iter().enumerate() {
            let t = i as f32 / ballistics::KEG_STEPS as f32;
            assert_eq!(*point, ballistics::keg_path(from, barrel.pos, apex, t));
        }

        // The new wall blocks every possible fresh throw just before release.
        let wall = barrel.pos + Vec3::Z;
        g.deploy(Defense::new(DefenseKind::Wall, wall, 0., false, 42));
        assert!(g.keg_arc(from, barrel.pos).is_none());
        g.update_fields(KEG_RELEASE);
        assert_eq!(g.fields[0].thrown, Some(from));
        assert_eq!(g.fields[0].keg_apex, Some(apex));
        g.update_fields(barrel.max);
        assert!(g.fields.len() <= 3);
        assert!(g
            .fields
            .iter()
            .all(|f| f.kind == "shard" && f.bot_side.is_none()));
        for _ in 0..100 {
            g.update_fields(1. / 60.);
        }
        assert!(g.fields.is_empty());
        assert!(g
            .events
            .iter()
            .any(|e| e.kind == "explosion" && e.pos == barrel.pos));
    }
    #[test]
    fn terrace_wall_preview_matches_the_actual_top() {
        let deck = Obstacle {
            shape: 0, x: 0., z: -2., w: 18., d: 18., base: 0., h: 3.25,
        };
        let mut g = arena("coco", false, vec![deck]);
        g.world.walkable = vec![0];
        g.player.pos.y = deck.h;
        g.player.pitch = -0.32;
        let p = g.power_preview();
        assert!(p.valid, "{}", p.reason);
        let bounds = p.deployment.unwrap().bounds();
        assert_eq!(bounds.base, deck.h);
        assert!(p.paths[1].iter().all(|pt| (pt.y - bounds.h).abs() < 0.001));
    }

    #[test]
    fn projected_fields_target_the_support_height_with_or_without_a_rival() {
        let deck = Obstacle {
            shape: 0,
            x: 0.,
            z: -2.,
            w: 18.,
            d: 18.,
            base: 0.,
            h: 2.3,
        };
        for aimed_at_enemy in [false, true] {
            let mut g = arena("melancia", false, vec![deck]);
            g.world.walkable = vec![0];
            g.player.pos.y = 2.3;
            g.player.pitch = -0.32;
            if aimed_at_enemy {
                let i = g.add_enemy("marujo", Vec3::NEG_Z * 4.);
                // add_enemy spawns at base height before terrain settling.
                g.enemies[i].pos.y = 2.3;
            }
            let p = g.power_preview();
            assert!(p.valid, "{}", p.reason);
            assert_eq!(p.center.y, 2.3);
            g.use_power();
            assert_eq!(g.fields[0].pos, p.center);
            g.events.clear();
            g.update_fields(0.01);
            assert!(!g.events.iter().any(|e| e.kind == "explosion"));
            for _ in 0..41 {
                g.update_fields(1. / 45.);
            }
            assert!(g.events.iter().any(|e| e.kind == "explosion"
                && e.style == "mortar"
                && (e.pos.y - (2.3 + 0.27)).abs() < 0.015));
        }
    }
    #[test]
    fn projectiles_use_the_expanded_map_in_preview_and_combat() {
        for (half, x) in [(32., 30.5), (42., 38.)] {
            for sign in [-1., 1.] {
                let mut g = arena("melancia", false, vec![]);
                g.world.half = [half, 24.];
                g.player.pos.x = sign * x;
                let forecast = g.power_preview();
                assert!(forecast.valid, "{}", forecast.reason);
                assert!(forecast.center.x.abs() > 24.);
                g.use_power();
                assert_eq!(g.fields[0].pos, forecast.center);
                g.fields.clear();
                g.events.clear();
                g.shoot();
                g.update_shots(1. / 45.);
                assert_eq!(g.bullets.len(), 1, "x={}", g.player.pos.x);
                for _ in 0..160 {
                    if g.bullets.is_empty() {
                        break;
                    }
                    g.update_shots(1. / 45.);
                }
                assert!(g.events.iter().any(|e| e.kind == "explosion" && e.pos.x.abs() > 24.));
            }
        }
    }
    #[test]
    fn tether_checks_for_target_before_spending_charge() {
        let mut g = arena("mergulhador", true, vec![]);
        let missing = g.power_preview();
        assert!(!missing.valid);
        g.use_power();
        assert_eq!(g.player.power_cd, 0.);
        let index = g.add_enemy("marujo", Vec3::new(0., 0., -8.));
        let forecast = g.power_preview();
        assert!(forecast.valid);
        assert_eq!(forecast.paths.len(), 2);
        let destination = forecast.centers[0];
        let start = g.enemies[index].pos;
        g.use_power();
        assert!(g.player.power_cd > 0.);
        assert_eq!(g.enemies[index].pos, start);
        let shot = g.events.iter().find(|e| e.style == "tether_pull").unwrap();
        assert_eq!(shot.actor, Some(0));
        assert_eq!(shot.id, g.enemies[index].id);
        assert_eq!(shot.duration, forecast.seconds);
        assert_eq!(shot.b, g.enemies[index].center());
        g.advance_impulses(0.12);
        let mid = g.enemies[index].pos;
        assert!(mid.distance(start) > 0.1 && mid.distance(destination) > 0.1);
        for _ in 0..32 {
            g.advance_impulses(1. / 60.);
        }
        assert!(g.enemies[index].pos.distance(destination) < 0.001);
    }
    #[test]
    fn long_team_pull_keeps_recovery_and_preview_in_sync() {
        let mut g = arena("mergulhador", true, vec![]);
        g.teams = true;
        g.player.pitch = 0.;
        let index = g.add_enemy("marujo", Vec3::NEG_Z * 21.);
        let forecast = g.power_preview();
        assert!(forecast.valid && forecast.seconds > 0.48);
        g.use_power();
        let target = &g.enemies[index];
        assert!(target.frozen >= target.impulse.remaining());
        assert!(g.player.next_shot > target.frozen);
        for _ in 0..46 {
            g.advance_impulses(1. / 60.);
        }
        assert!(g.enemies[index].pos.distance(forecast.centers[0]) < 0.001);
    }

    #[test]
    fn surface_tether_needs_a_wall_not_open_sky_or_flat_ground() {
        let deck = Obstacle {
            shape: 0,
            x: 0.,
            z: 0.,
            w: 18.,
            d: 18.,
            base: 0.,
            h: 2.3,
        };
        for elevated in [false, true] {
            let mut g = arena(
                "mergulhador",
                true,
                if elevated { vec![deck] } else { vec![] },
            );
            if elevated {
                g.world.walkable = vec![0];
                g.player.pos.y = 2.3;
            }
            for pitch in [-0.35, 0., 0.65] {
                g.player.pitch = pitch;
                assert!(
                    !g.power_preview().valid,
                    "elevated={elevated}, pitch={pitch}"
                );
                g.use_power();
                assert_eq!(g.player.power_cd, 0.);
            }
        }
        let wall = Obstacle {
            shape: 0,
            x: 0.,
            z: -8.,
            w: 7.,
            d: 0.5,
            base: 2.3,
            h: 5.7,
        };
        let mut g = arena("mergulhador", true, vec![deck, wall]);
        g.world.walkable = vec![0];
        g.player.pos.y = 2.3;
        g.player.pitch = 0.;
        let p = g.power_preview();
        assert!(p.valid, "{}", p.reason);
        assert_eq!(p.center.y, 2.3);
        g.use_power();
        for _ in 0..40 {
            g.move_player(1. / 45., &Input::default());
        }
        assert!(g.player.pos.distance(p.center) < 0.16);
        assert_eq!(g.player.pos.y, 2.3);
    }
    #[test]
    fn surface_tether_predicts_safe_personal_movement_and_uses_the_same_cooldown() {
        let wall = Obstacle {
            shape: 0,
            x: 0.,
            z: -8.,
            w: 7.,
            d: 0.5,
            base: 0.,
            h: 3.5,
        };
        let mut g = arena("mergulhador", true, vec![wall]);
        let start = g.player.pos;
        let preview = g.power_preview();
        assert!(preview.valid, "{}", preview.reason);
        assert_eq!(preview.kind, "tracao");
        assert!(dist(start, preview.center) >= 2.5);
        g.use_power();
        assert_eq!(g.player.tow_target, Some(preview.center));
        let shot = g.events.iter().find(|e| e.style == "tether_wall").unwrap();
        assert_eq!((shot.actor, shot.duration), (Some(0), TOW_SECONDS));
        assert_eq!(Some(shot.b), g.player.tow_anchor);
        assert!(g.player.power_cd > 0.);
        for _ in 0..40 {
            g.move_player(1. / 45., &Input::default());
        }
        assert!(g.player.tow_target.is_none());
        assert!(g.player.pos.distance(preview.center) < 0.16);
        assert!(g.world.can_stand(g.player.pos, PLAYER_RADIUS));
    }

    #[test]
    fn orchid_forecast_requires_headroom_and_held_jump_extends_the_descent() {
        let roof = Obstacle {
            shape: 0,
            x: 0.,
            z: 0.,
            w: 5.,
            d: 5.,
            base: 2.5,
            h: 3.2,
        };
        let mut g = arena("orquidea", false, vec![roof]);
        assert!(!g.power_preview().valid);
        g.use_power();
        assert_eq!(g.player.power_cd, 0.);
        g.world.obstacles.clear();
        let forecast = g.power_preview();
        assert!(forecast.valid && forecast.center.y > 2.8);
        g.use_power();
        assert!(!g.player.grounded && g.player.vy > 10.);
        let mut maximum: f32 = 0.;
        let dt = 1. / 45.;
        for _ in 0..45 {
            g.move_player(
                dt,
                &Input {
                    jump_held: true,
                    ..Default::default()
                },
            );
            maximum = maximum.max(g.player.pos.y);
        }
        assert!((maximum - forecast.center.y).abs() < 0.03);
        assert!(!g.player.grounded);
        assert!(g.player.vy >= -ORCHID_FALL - 0.001);
        for _ in 0..45 {
            g.move_player(dt, &Input::default());
        }
        assert!(g.player.grounded);
        assert_eq!(g.player.bonus_time, 0.);
    }

    #[test]
    fn orchid_launches_and_lands_on_an_elevated_walkable_surface() {
        let deck = Obstacle {
            shape: 0,
            x: 0.,
            z: 0.,
            w: 18.,
            d: 18.,
            base: 0.,
            h: 2.3,
        };
        let mut g = arena("orquidea", false, vec![deck]);
        g.world.walkable = vec![0];
        g.player.pos.y = 2.3;
        let forecast = g.power_preview();
        assert!(forecast.valid && forecast.center.y > 5.1);
        g.use_power();
        for _ in 0..45 {
            g.move_player(
                1. / 45.,
                &Input {
                    jump_held: true,
                    ..Default::default()
                },
            );
        }
        assert!(g.player.pos.y > 2.3 && !g.player.grounded);
        for _ in 0..60 {
            g.move_player(1. / 45., &Input::default());
        }
        assert_eq!(g.player.pos.y, 2.3);
        assert!(g.player.grounded);
    }
    #[test]
    fn sentry_and_dash_forecast_follow_collision() {
        let wall = Obstacle {
            shape: 0,
            x: 0.,
            z: -3.,
            w: 8.,
            d: 0.6,
            base: 0.,
            h: 3.,
        };
        let mut g = arena("abacaxi", false, vec![wall]);
        g.player.charge = 100.;
        let sentry = g.support_preview().center;
        g.step(
            1. / 45.,
            &Input {
                sentry: true,
                ..Default::default()
            },
        );
        assert_eq!(g.turret().unwrap().pos, sentry);
        let goal = g.dash_preview(1., 0.);
        for i in 0..8 {
            g.step(
                1. / 45.,
                &Input {
                    forward: 1.,
                    dash: i == 0,
                    ..Default::default()
                },
            );
        }
        assert!(goal.distance(g.player.pos) < 0.05);
        assert!(goal.z > -3.);
    }
}
