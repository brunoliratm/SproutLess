//! An ability is simulated only on release. Its preview is immutable and
//! uses the ground, rays and collision boxes of the active match.
use crate::{controls::Ability, paint::*, profile::Settings, scene::Scene};
use broto_sim::{space, Game, Input};
use broto_stage::Instance;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::TAU;

pub struct Forecast {
    action: Ability,
    center: Vec3,
    range: f32,
    second: f32,
    duration: f32,
    extra: f32,
    paths: Vec<Vec<Vec3>>,
    centers: Vec<Vec3>,
    kind: &'static str,
    error: String,
}
fn units(x: f32) -> String {
    format!("{x:.1}").trim_end_matches(".0").replace('.', ",")
}
impl Forecast {
    pub fn new(g: &Game, action: Ability, input: &Input) -> Self {
        let hero = &g.player;
        let cooldown = |t: f32| {
            if t > 0. {
                format!("Disponível em {} s", units(t.max(0.1)))
            } else {
                String::new()
            }
        };
        let mut forecast = match action {
            Ability::Power => {
                let t = g.power_preview();
                Self {
                    action,
                    center: t.center,
                    range: t.radius,
                    second: t.secondary_radius,
                    duration: t.seconds,
                    extra: t.secondary_seconds,
                    paths: t.paths,
                    centers: t.centers,
                    kind: t.kind,
                    error: if t.valid {
                        cooldown(if g.buried() || g.return_window() > 0. || g.repeat_name().is_some() {
                            0.
                        } else {
                            hero.power_cd
                        })
                    } else {
                        t.reason.into()
                    },
                }
            }
            Ability::Dash => Self {
                action,
                center: g.dash_preview(input.forward, input.side),
                range: 0.,
                second: 0.,
                duration: 0.,
                extra: 0.,
                paths: vec![],
                centers: vec![],
                kind: "impulso",
                error: if g.buried() {
                    "Volte à superfície para usar o impulso.".into()
                } else if hero.stance.active() || hero.pop_prepare > 0. {
                    "Você está enraizado.".into()
                } else {
                    cooldown(hero.dash_cd)
                },
            },
            Ability::Surge => {
                let spec = broto_sim::surge(&g.hero.id);
                // Popcorn has a single delayed blast instead of a periodic aura.
                let range = if g.hero.id == "milho" { broto_sim::MILHO_RADIUS } else { spec.radius };
                Self {
                    action,
                    center: hero.pos,
                    range,
                    second: 0.,
                    duration: spec.seconds,
                    extra: 0.,
                    paths: vec![],
                    centers: vec![],
                    kind: if range > 0. { "surto" } else { "pessoal" },
                    error: if g.buried() {
                        "Volte à superfície para usar o surto.".into()
                    } else if hero.surge.remaining > 0. {
                        format!("Surto ativo por {} s", units(hero.surge.remaining.max(0.1)))
                    } else if hero.surge.charge < 100. {
                        format!(
                            "Carga de {}%   ·   Dano, apoio e objetivos",
                            hero.surge.charge.floor()
                        )
                    } else if !g.can_root_surge() {
                        "Volte ao chão para criar raízes.".into()
                    } else {
                        String::new()
                    },
                }
            }
        };
        if action != Ability::Dash && g.sheltered(hero.pos, true) {
            forecast.error = "Saia da base para usar esta habilidade.".into();
            forecast.kind = "pessoal";
        }
        forecast
    }
    pub fn draw(&self, p: &mut Paint, g: &Game, s: &Settings, scene: &Scene) {
        let ok = self.error.is_empty();
        let accent = if !ok {
            RED
        } else if self.action == Ability::Surge {
            rgb(0xd9abff)
        } else {
            LIME
        };
        let surge_name;
        let (name, text) = match self.action {
            Ability::Power => (g.power_name(), g.power_text()),
            Ability::Dash => (
                "Impulso",
                "Avance na direção do movimento. Sem se mover, você avança para a frente.",
            ),
            Ability::Surge => {
                let spec = broto_sim::surge(&g.hero.id);
                surge_name = format!("Surto  ·  {}", spec.name);
                (surge_name.as_str(), spec.description)
            }
        };
        let mut detail = match self.kind {
            "tracao" if self.center.y > g.player.pos.y + 0.2 => format!(
                "Avanço {} m  ·  Subida {} m",
                units(space::dist(g.player.pos, self.center)),
                units(self.center.y - g.player.pos.y)
            ),
            "tracao" => format!("Avanço de {} m", units(space::dist(g.player.pos, self.center))),
            "planagem" => format!("Segure {} para planar", s.key(4)),
            "brotos" if self.centers.len() == 2 => "Una os brotos com uma raiz".into(),
            "brotos" => format!("Primeiro broto  ·  Raio de {} m", units(self.range)),
            "fio de caça" => "Alerta ao cruzar o fio".into(),
            "sementes" => "Acenda o rastro com sua chama".into(),
            "botoes" => "3 botões de cura".into(),
            "camadas" => if self.center.distance(g.player.pos) < 0.8 { "Proteção pessoal" } else { "Proteção no aliado" }.into(),
            "favo" => if self.center.distance(g.player.pos) < 0.8 { "Guarda pessoal" } else { "Guarda no aliado" }.into(),
            "coroa" => "Espinhos de ida e volta".into(),
            "jardim" => "Cura em área".into(),
            "ressaca" => format!("Onda lateral  ·  {} m", units(broto_sim::vanguard::WAVE_REACH)),
            "investida" | "deslize" => format!("Avanço de {} m", units(space::dist(g.player.pos, self.center))),
            "calor" => format!("Rajada frontal  ·  {} m", units(g.player.gauge.reach())),
            "enraizamento" => "Disparo contínuo".into(),
            "túnel" => format!(
                "{} m em linha reta",
                units(space::dist(g.player.pos, self.center))
            ),
            "pessoal" => "Em você".to_string(),
            "impulso" => format!(
                "{} m até o destino",
                units(space::dist(g.player.pos, self.center))
            ),
            "puxao" => "Até 30 m".to_string(),
            "morteiro" => format!("6 frutos  ·  {} m por explosão", units(self.range)),
            "projeteis" => format!("Raio de {} m por fruto", units(self.range)),
            "paliçada" => "3,3 m de largura   ·   240 de vida".into(),
            _ => format!("Raio de {} m", units(self.range)),
        };
        if self.second > 0. {
            let effect = match g.hero.id.as_str() {
                "lavanda" => "cura",
                _ => "limite",
            };
            detail.push_str(&format!("   ·   {effect} {} m", units(self.second)));
        }
        if self.duration >= 1. || self.extra > 0. || self.kind == "enraizamento" {
            detail.push_str(&format!(
                "   ·   {} s",
                units(self.duration.max(self.extra))
            ));
        }
        let d = r(328., 449., 624., 135.);
        p.slant(d, 7., DEEP.a(0.94));
        p.slant(r(d.x + 2., d.y + 2., 5., d.h - 4.), 7., accent);
        p.fit_title(name, 357., 474., 25., 262., accent);
        let tsize = 17f32.min(280. * 17. / p.width(&detail, 17., true).max(1.));
        p.right(&detail, 927., 474., tsize, CREAM);
        p.para(text, r(357., 505., 563., 49.), 18., WHITE);
        let key = s.key(self.action.key());
        let instruction = if ok {
            format!("Solte {key} para usar     ·     Botão direito para cancelar")
        } else {
            self.error.clone()
        };
        p.fit_title(&instruction, 357., 560., 18., 566., accent);
        if !ok {
            for f in [-1., 1.] {
                p.line(
                    Vec2::new(634., 360. - 6. * f),
                    Vec2::new(646., 360. + 6. * f),
                    3.,
                    RED,
                );
            }
        }
        if matches!(self.kind, "pessoal" | "impulso") {
            return;
        }
        // Keep the label anchored to a visible landing point only.
        if space::dist(self.center, g.player.pos) > 1.3 {
            let target = self.center + Vec3::Y * 0.31;
            let (uv, z) = scene.camera.project(target);
            let q = p.point(uv);
            if z > 0.
                && q.x > 52.
                && q.x < 1226.
                && q.y > 133.
                && q.y < 446.
                && space::visible_segment(&g.world.obstacles, g.eye(), target, 0.)
            {
                let label = format!("{} m", units(space::dist(self.center, g.player.pos)));
                let y = (q.y - 37.).min(326.);
                p.slant(around(q.x, y, 86., 26.), 3., DEEP.a(0.91));
                p.center(&label, q.x, y, 17., accent);
            }
        }
    }
    pub fn geometry(&self, g: &Game, steady: bool, mesh: usize, draw: &mut Vec<Instance>) {
        let tone = if !self.error.is_empty() {
            Vec3::new(1., 0.112, 0.032)
        } else if self.action == Ability::Surge {
            Vec3::new(0.85, 0.67, 1.)
        } else {
            Vec3::new(0.33, 1., 0.096)
        };
        let mut ink = Ink { mesh, draw, tone };
        let t = if steady {
            0.25
        } else {
            (g.time * 1.19).fract()
        };
        let floor = Vec3::Y * 0.143;
        match self.kind {
            "pessoal" => return,
            "planagem" => {
                ink.circle(g.player.pos + floor, broto_sim::UPDRAFT_RADIUS, 0.055, 0.76);
            }
            "túnel" => {
                let a = g.player.pos + floor;
                let b = self.center + floor;
                let dir = space::flat(b - a).normalize_or_zero();
                let side = Vec3::Y.cross(dir);
                let distance = a.distance(b);
                for i in 0..(distance * 0.72) as usize {
                    let at = a + dir * (1.1 + (i as f32 + t) / 0.72).min(distance);
                    for sign in [-1., 1.] {
                        ink.strip(at + side * (sign * 0.26) - dir * 0.25, at, 0.085, 0.86);
                    }
                }
                ink.circle(b, 0.58, 0.07, 0.90);
                return;
            }
            "impulso" => {
                let a = g.player.pos + floor;
                let b = self.center + floor;
                let dir = space::flat(b - a).normalize_or_zero();
                let side = Vec3::Y.cross(dir);
                for k in [-0.32, 0.32] {
                    ink.strip(a + side * k, b + side * k, 0.031, 0.83);
                }
                for i in 0..6 {
                    let p = a.lerp(b, (i as f32 + t) / 6.);
                    for j in [-0.21, 0.21] {
                        ink.strip(p + side * j - dir * 0.2, p, 0.052, 0.9);
                    }
                }
                ink.circle(b, 0.40, 0.07, 1.);
                return;
            }
            "paliçada" => {
                let at = self.center + floor;
                let along = (self.paths[0][1] - self.paths[0][0]).length() > 1.;
                let axis = if along { Vec3::X } else { Vec3::Z };
                for i in -3..=3 {
                    let a = at + axis * (i as f32 * 0.468);
                    ink.upright(a, a + Vec3::Y * 1.88, 0.086, 0.46, g.eye());
                }
                ink.strip(at - axis * 1.65, at + axis * 1.65, 0.4, 0.6);
            }
            _ => {}
        }
        let paths = &self.paths;
        for path in paths {
            if self.kind == "coroa" && path.len() >= 2 {
                // A ray starting at the eye projects to a point. Show the
                // impact even against cover closer than the normal line clip.
                let at = if g.repeat_name().is_some() { path[0] } else { path[1] };
                let radius = Vec3::Y * (at.distance(g.eye()) * 0.005).clamp(0.002, 0.07);
                ink.upright(at - radius, at + radius, radius.y * 1.4, 0.96, g.eye());
            }
            for (i, pair) in path.windows(2).enumerate() {
                let a = pair[0];
                let b = pair[1];
                if b.distance(g.eye()) < 1.4 {
                    continue;
                }
                let a = if a.distance(g.eye()) < 1.4 {
                    g.eye() + (b - g.eye()).normalize_or_zero() * 1.4
                } else {
                    a
                };
                ink.upright(a, b, 0.019, 0.79, g.eye());
                if i % 2 == 0 {
                    let p = a.lerp(b, t);
                    let radius = (p.distance(g.eye()) * 0.005).clamp(0.008, 0.058);
                    ink.upright(
                        p - Vec3::Y * radius,
                        p + Vec3::Y * radius,
                        radius * 1.35,
                        0.98,
                        g.eye(),
                    );
                }
            }
        }
        if self.kind == "paliçada" {
            return;
        }
        let points = if self.centers.is_empty() {
            std::slice::from_ref(&self.center)
        } else {
            self.centers.as_slice()
        };
        for &center in points {
            let ground = space::floor_height(&g.world.obstacles, center, 0.);
            let a = space::flat(center)
                + floor
                + Vec3::Y
                    * if ground <= center.y + 0.002 {
                        ground
                    } else {
                        0.
                    };
            // Mark the four satellite impacts without stacking five opaque
            // discs over the floor or obscuring the central double hit.
            if self.kind == "morteiro" && space::dist(center, self.center) > 0.05 {
                ink.circle(a, 0.29, 0.07, 0.95);
                ink.area(g, a, self.range, center.y + 0.27, t, true);
                continue;
            }
            if self.kind == "brotos" {
                let top = a + Vec3::Y * 0.49;
                ink.upright(a, top, 0.058, 0.78, g.eye());
                for i in 0..5 {
                    let dir = radial(TAU * i as f32 / 5.);
                    ink.upright(top, top + dir * 0.23 + Vec3::Y * 0.19, 0.085, 0.96, g.eye());
                }
            }
            let explosive = self.kind == "morteiro"
                || (g.hero.id == "bomba" && self.action == Ability::Power);
            if self.range > 0. && !explosive {
                let y = if self.kind == "brotos" {
                    center.y + 0.66
                } else if center.y > 0. {
                    center.y + 0.004
                } else {
                    0.8
                };
                ink.area(g, a, self.range, y, t, false);
                if self.second > 0. {
                    let first = ink.tone;
                    ink.tone = Vec3::new(1., 0.64, 0.045);
                    ink.area(g, a, self.second, y, t, true);
                    ink.tone = first;
                }
            }
            if space::dist(center, g.player.pos) > 1.6 {
                if !explosive {
                    ink.circle(a, 0.37, 0.062, 0.94);
                    ink.circle(a, 0.48 + 0.32 * t, 0.033, 0.82 * (1. - t));
                }
                for i in 0..4 {
                    let v = radial(i as f32 * TAU * 0.25);
                    ink.strip(a + v * 0.22, a + v * 0.56, 0.045, 0.95);
                }
                if self.action == Ability::Power && !matches!(self.kind,"puxao"|"brotos") {
                    ink.upright(a, a + Vec3::Y * 0.69, 0.052, 0.87, g.eye());
                }
            }
        }
    }
}

fn radial(angle: f32) -> Vec3 {
    Vec3::new(angle.sin(), 0., angle.cos())
}
struct Ink<'a> {
    mesh: usize,
    draw: &'a mut Vec<Instance>,
    tone: Vec3,
}
impl Ink<'_> {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, alpha: f32) {
        let u = b - a;
        let v = c - a;
        if u.cross(v).length_squared() < 1e-12 {
            return;
        }
        let m = Mat4::from_cols(u.extend(0.), Vec3::Y.extend(0.), v.extend(0.), a.extend(1.));
        self.draw.push(Instance {
            mesh: self.mesh,
            transform: m,
            color: self.tone,
            emissive: self.tone,
            opacity: alpha.min(0.995),
            tracer: false,
            emitter: false,
        });
    }
    fn sheet(&mut self, a: Vec3, b: Vec3, w: Vec3, alpha: f32) {
        let u = w * 0.5;
        self.tri(a - u, a + u, b + u, alpha);
        self.tri(a - u, b + u, b - u, alpha);
    }
    fn strip(&mut self, a: Vec3, b: Vec3, width: f32, alpha: f32) {
        self.sheet(
            a,
            b,
            Vec3::Y.cross(b - a).normalize_or_zero() * width,
            alpha,
        );
    }
    fn upright(&mut self, a: Vec3, b: Vec3, width: f32, alpha: f32, eye: Vec3) {
        self.sheet(
            a,
            b,
            (eye - a).cross(b - a).normalize_or_zero() * width,
            alpha,
        );
    }
    fn circle(&mut self, p: Vec3, r: f32, width: f32, alpha: f32) {
        for i in 0..36 {
            let at = |i: f32| p + radial(i * TAU / 36.) * r;
            self.strip(at(i as f32), at(i as f32 + 1.), width, alpha);
        }
    }
    fn area(&mut self, g: &Game, p: Vec3, r: f32, y: f32, t: f32, second: bool) {
        // A radial fan clips to solid obstacles. Depth testing also hides
        // markings on the far side of the wall the player is standing behind.
        let origin = space::flat(p) + Vec3::Y * y;
        let at = |i: usize| {
            let d = radial(i as f32 * TAU / 144.);
            let hit = space::wall_distance(&g.world.obstacles, origin, d, r, 0.0);
            p + d * (hit - 0.037).max(0.)
        };
        let mut a = at(0);
        for i in 1..=144 {
            let b = at(i);
            if !second {
                self.tri(p, a, b, 0.16);
            }
            if !second || i % 4 < 2 {
                self.strip(a, b, if second { 0.066 } else { 0.105 }, 0.96);
                if !second {
                    self.sheet(
                        a + Vec3::Y * 0.064,
                        b + Vec3::Y * 0.064,
                        Vec3::Y * 0.125,
                        0.33,
                    );
                    self.strip(p.lerp(a, t), p.lerp(b, t), 0.069, 0.65 * (1. - t));
                }
            }
            a = b;
        }
    }
}

#[cfg(test)]
#[test]
fn exibe_raio_e_tempo() {
    assert_eq!(units(10.), "10");
    assert_eq!(units(0.), "0");
    assert_eq!(units(12.5), "12,5");
    assert_eq!(units(19.), "19");
}

#[cfg(test)]
#[test]
fn coroa_marca_o_impacto_na_parede_a_um_metro() {
    let mut g = Game::new(
        broto_sim::Config { plant: "abacaxi".into(), ..Default::default() },
        42,
    );
    g.player.pos = Vec3::ZERO;
    g.player.yaw = 0.;
    g.player.pitch = 0.;
    g.world.obstacles = vec![broto_sim::Obstacle {
        x: 0., z: -1., w: 5., h: 4., d: 0.1, base: 0., shape: 0,
    }];
    let preview = Forecast::new(&g, Ability::Power, &Input::default());
    assert_eq!(preview.paths.len(), 7);
    assert!(preview.paths.iter().all(|path| path[1].distance(g.eye()) < 1.));
    let mut geometry = vec![];
    preview.geometry(&g, true, 0, &mut geometry);
    assert!(geometry.len() >= 14);
}

#[cfg(test)]
#[test]
fn pipoca_usa_a_area_do_surto_e_bloqueia_impulso_enraizado() {
    let mut g = Game::new(
        broto_sim::Config { plant: "milho".into(), ..Default::default() },
        42,
    );
    let input = Input::default();
    g.player.surge.charge = 100.;
    g.player.grounded = false;
    let c = Forecast::new(&g, Ability::Surge, &input);
    assert!(c.error.contains("chão"));
    g.player.grounded = true;
    let c = Forecast::new(&g, Ability::Surge, &input);
    assert!(c.error.is_empty());
    assert_eq!(c.range, broto_sim::MILHO_RADIUS);
    g.player.stance.left = 2.;
    let dash = Forecast::new(&g, Ability::Dash, &input);
    assert!(!dash.error.is_empty());
    assert_eq!(g.repeat_name(), Some("Sair da sentinela"));
    assert!(g.power_text().contains("rajadas"));
}

#[cfg(test)]
#[test]
fn surto_mostra_carga_duracao_e_bloqueios() {
    let mut g = Game::new(
        broto_sim::Config {
            plant: "dioneia".into(),
            ..Default::default()
        },
        42,
    );
    let input = Input::default();
    let spec = broto_sim::surge(&g.hero.id);
    g.player.surge.charge = 99.9;
    let f = Forecast::new(&g, Ability::Surge, &input);
    assert!(f.error.contains("99%"));
    assert_eq!(f.center, g.player.pos);
    assert_eq!(f.duration, spec.seconds);
    assert_eq!(f.range, spec.radius);
    g.player.surge.charge = 100.;
    assert!(Forecast::new(&g, Ability::Surge, &input).error.is_empty());
    g.player.surge.remaining = 1.;
    assert!(Forecast::new(&g, Ability::Surge, &input)
        .error
        .contains("ativo"));
    g.player.surge.remaining = 0.;
    g.player.bonus_time = 1.;
    assert!(Forecast::new(&g, Ability::Surge, &input)
        .error
        .contains("superfície"));
}

#[cfg(test)]
#[test]
fn previa_base_protegida_bloqueia_ataques_mas_permite_impulso() {
    let mut g = Game::new(
        broto_sim::Config {
            mode: "equipes".into(),
            ..Default::default()
        },
        7,
    );
    g.player.surge.charge = 100.;
    let input = Input::default();
    assert!(g.sheltered(g.player.pos, true));
    for action in [Ability::Power, Ability::Surge] {
        assert!(Forecast::new(&g, action, &input).error.contains("base"));
    }
    assert!(Forecast::new(&g, Ability::Dash, &input).error.is_empty());
    g.player.pos = Vec3::ZERO;
    assert!(Forecast::new(&g, Ability::Surge, &input).error.is_empty());
}
