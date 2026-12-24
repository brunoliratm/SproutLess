//! Ensaio de Guardiões em partidas normais, com controles e reação limitados.
//! cargo run -p broto_sim --example guardioes --release --offline --locked -- --samples 2
use broto_sim::{
    ballistics, data, melee,
    space::{clear_path_body, direction, dist, flat, visible_segment},
    Config, Defense, DefenseKind, Game, Input, Navigation, Support, Vec3, DEFENSE_BOSS_INTERVAL,
    DEFENSE_WAVES,
};
use std::{env, f32::consts::TAU, process::ExitCode};

const DT: f32 = 1. / 45.;
const REACTION: f32 = 0.20;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Profile {
    Passive,
    Defense,
    Tactical,
}
impl Profile {
    fn label(self) -> &'static str {
        match self {
            Self::Passive => "passivo",
            Self::Defense => "defesa",
            Self::Tactical => "tatico",
        }
    }
}

struct Options {
    map: Option<String>,
    hero: String,
    seed: u64,
    samples: usize,
    profiles: Vec<Profile>,
    gardens: Vec<bool>,
    surge: bool,
    limit: f32,
    wave_limit: Option<f32>,
    difficulty: usize,
}

impl Options {
    fn parse() -> Result<Self, String> {
        let mut o = Self {
            map: None,
            hero: "abacaxi".into(),
            seed: 19,
            samples: 1,
            profiles: vec![Profile::Passive, Profile::Defense],
            gardens: vec![false, true],
            surge: false,
            limit: DEFENSE_WAVES as f32 * 90.,
            wave_limit: None,
            difficulty: Config::default().difficulty,
        };
        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            let v = args
                .next()
                .ok_or_else(|| format!("Falta valor para {arg}"))?;
            match arg.as_str() {
                "--map" => o.map = Some(v),
                "--dificuldade" => {
                    o.difficulty = match v.as_str() {
                        "facil" => 0,
                        "normal" => 1,
                        "dificil" => 2,
                        _ => return Err("Use --dificuldade facil|normal|dificil".into()),
                    };
                }
                "--hero" => o.hero = v,
                "--seed" => o.seed = v.parse().map_err(|_| "Semente inválida")?,
                "--samples" => o.samples = v.parse().map_err(|_| "Número de amostras inválido")?,
                "--limit" => o.limit = v.parse().map_err(|_| "Limite inválido")?,
                "--limite-onda" => {
                    o.wave_limit = Some(v.parse().map_err(|_| "Limite por onda inválido")?)
                }
                "--perfil" => {
                    o.profiles = match v.as_str() {
                        "passivo" => vec![Profile::Passive],
                        "defesa" => vec![Profile::Defense],
                        "tatico" => vec![Profile::Tactical],
                        "ambos" => vec![Profile::Passive, Profile::Defense],
                        "todos" => vec![Profile::Passive, Profile::Defense, Profile::Tactical],
                        _ => return Err("Use --perfil passivo|defesa|tatico|ambos|todos".into()),
                    };
                }
                "--surto" => {
                    o.surge = match v.as_str() {
                        "sim" => true,
                        "nao" => false,
                        _ => return Err("Use --surto sim|nao".into()),
                    };
                }
                "--plantio" => {
                    o.gardens = match v.as_str() {
                        "sem" => vec![false],
                        "com" => vec![true],
                        "ambos" => vec![false, true],
                        _ => return Err("Use --plantio sem|com|ambos".into()),
                    };
                }
                _ => return Err(format!("Opção desconhecida: {arg}")),
            }
        }
        if o.samples == 0 || o.samples > 100 || !o.limit.is_finite() || o.limit <= 0. {
            return Err("Informe 1 a 100 amostras e limite positivo em segundos".into());
        }
        if o.wave_limit.is_some_and(|v| !v.is_finite() || v <= 0.) {
            return Err("Informe limite por onda positivo em segundos".into());
        }
        if !data().plants.iter().any(|h| h.id == o.hero) {
            return Err(format!("Personagem desconhecido: {}", o.hero));
        }
        if o.map
            .as_ref()
            .is_some_and(|m| !data().supports("defesa", m))
        {
            return Err(format!("Arena desconhecida: {}", o.map.unwrap()));
        }
        Ok(o)
    }
}

fn wrap(angle: f32) -> f32 {
    angle.sin().atan2(angle.cos())
}
fn yaw(delta: Vec3) -> f32 {
    delta.x.atan2(-delta.z)
}
fn look(g: &Game, i: &mut Input, heading: f32, pitch: f32) {
    let sensitivity = 1. - g.player.aim * 0.6;
    i.turn = (wrap(heading - g.player.yaw) / DT).clamp(-7., 7.) / (2.65 * sensitivity);
    i.look = ((pitch - g.player.pitch) / DT).clamp(-5., 5.) / (1.95 * sensitivity);
}
fn walk(g: &Game, i: &mut Input, toward: Vec3) {
    let effort = toward.length().min(1.);
    let movement = flat(toward).normalize_or_zero() * effort;
    i.forward = movement.dot(direction(g.player.yaw, 0.));
    i.side = movement.dot(Vec3::new(g.player.yaw.cos(), 0., g.player.yaw.sin()));
}
fn clear_walk(g: &Game, a: Vec3, b: Vec3) -> bool {
    clear_path_body(&g.world.obstacles, a, b, 0.33, 0., 1.8)
}

fn step(g: &mut Game, i: &Input) {
    g.events.clear();
    g.step(DT, i);
}
fn planted(g: &Game) -> usize {
    g.defenses
        .iter()
        .filter(|d| d.potted && d.kind != DefenseKind::Pot)
        .count()
}
// Prefer a gun to defend the lane and healing only where it can reach the
// broto. Fall back to thorns while the balance is below the preferred cost.
fn seed_for(g: &Game, pot: &Defense) -> Option<DefenseKind> {
    let has = |kind| g.defenses.iter().any(|d| d.potted && d.kind == kind);
    let can_heal = dist(pot.pos, g.core.pos) <= Support::Dew.radius() && !has(DefenseKind::Dew);
    let preferred = if can_heal && has(DefenseKind::Bloom) {
        [DefenseKind::Dew, DefenseKind::Bloom, DefenseKind::Thorn]
    } else {
        [DefenseKind::Bloom, DefenseKind::Thorn, DefenseKind::Dew]
    };
    preferred
        .into_iter()
        .find(|&kind| kind.cost() <= g.mission.funds && (kind != DefenseKind::Dew || can_heal))
}

// The simulation turns before processing movement. Resolve the controls in
// that direction, particularly when turning to face a pot or a radar mark.
fn walk_tactical(g: &Game, i: &mut Input, toward: Vec3, speed: f32) {
    let heading = g.player.yaw + i.turn * DT * 2.65 * (1. - g.player.aim * 0.6);
    let movement = flat(toward).clamp_length_max(speed);
    i.forward = movement.dot(direction(heading, 0.));
    i.side = movement.dot(Vec3::new(heading.cos(), 0., heading.sin()));
}

fn route(g: &Game, from: Vec3, to: Vec3, nav: &mut Navigation) -> Option<(Vec3, f32)> {
    let path = nav.route(&g.world.obstacles, from, to, 0.33);
    if !path.last().is_some_and(|&p| dist(p, to) < 0.1) {
        return None;
    }
    let mut last = from;
    let mut distance = 0.;
    for &p in &path {
        distance += dist(last, p);
        last = p;
    }
    let next = path
        .into_iter()
        .find(|&p| dist(p, from) > 0.12)
        .unwrap_or(to);
    Some((next, distance))
}

// Approach from a safe distance. Nearby pots may be empty but still cooling
// down, and a valid interaction also needs a clear view of the actual pot.
fn planting_spot(g: &Game, pot: &Defense, nav: &mut Navigation) -> Option<Vec3> {
    if g.nearby_pot().is_some_and(|p| p.id == pot.id) && dist(g.player.pos, pot.pos) >= 1.35 {
        return Some(g.player.pos);
    }
    let mut spots = Vec::new();
    for radius in [1.6, 2.4] {
        for n in 0..12 {
            let p = pot.pos + direction(TAU * n as f32 / 12., 0.) * radius;
            if g.world.can_stand(p, 0.38) && g.defense_clear(p + Vec3::Y * g.player.eye, pot.id) {
                spots.push(p);
            }
        }
    }
    spots.sort_by(|a, b| dist(g.player.pos, *a).total_cmp(&dist(g.player.pos, *b)));
    spots
        .iter()
        .copied()
        .find(|&p| clear_walk(g, g.player.pos, p))
        .or_else(|| {
            spots
                .into_iter()
                .find(|&p| route(g, g.player.pos, p, nav).is_some())
        })
}

fn plan_plant(
    g: &Game,
    home: Vec3,
    skipped: &[u64],
    speed: f32,
    nav: &mut Navigation,
) -> Option<(u64, DefenseKind, Vec3)> {
    let mut pots: Vec<_> = g
        .defenses
        .iter()
        .filter(|p| p.kind == DefenseKind::Pot && p.time <= 0. && !skipped.contains(&p.id))
        .collect();
    pots.sort_by(|a, b| dist(a.pos, g.player.pos).total_cmp(&dist(b.pos, g.player.pos)));
    for pot in pots {
        let Some(kind) = seed_for(g, pot) else {
            continue;
        };
        // Ignore a bed if a round trip would take most of the countdown.
        // Use walk speed even for the tactical profile, which may sprint.
        let lower_bound = (dist(g.player.pos, pot.pos) + dist(pot.pos, home) - 6.).max(0.);
        if lower_bound / speed + 2. > g.mission.prep {
            continue;
        }
        let Some(spot) = planting_spot(g, pot, nav) else {
            continue;
        };
        let Some((_, outbound)) = route(g, g.player.pos, spot, nav) else {
            continue;
        };
        let Some((_, back)) = route(g, spot, home, nav) else {
            continue;
        };
        if (outbound + back) / speed + 2. <= g.mission.prep {
            return Some((pot.id, kind, spot));
        }
    }
    None
}

fn prepare(
    g: &mut Game,
    gardening: bool,
    home: Vec3,
    profile: Profile,
    nav: &mut Navigation,
) -> (usize, u32) {
    let mut total = 0;
    let mut spent = 0;
    let mut waypoint_at = g.player.pos;
    let mut react_at = 0.;
    let mut skipped = Vec::new();
    let mut plan = None;
    let mut plan_since = g.time;
    let mut last_distance = 0.;
    let mut returning = !gardening;
    while g.mission.prep > 0. && g.over.is_none() {
        let mut i = Input::default();
        let mut attempted = None;
        let tactical = profile == Profile::Tactical;
        if g.time >= react_at {
            react_at = g.time + REACTION;
            let speed = g.player.speed;
            let back = route(g, g.player.pos, home, nav);
            // Keep enough of the actual countdown to return to the guard
            // position. A detour around a wall may be longer than it looks.
            if g.mission.prep <= back.map_or(0., |(_, d)| d / speed) + 1.5 {
                returning = true;
                plan = None;
            }
            if !returning && plan.is_none() {
                plan = plan_plant(g, home, &skipped, speed, nav);
                if let Some((_, _, spot)) = plan {
                    last_distance = dist(g.player.pos, spot);
                    plan_since = g.time;
                }
            }
            if let Some((id, _, spot)) = plan {
                if let Some((next, remaining)) = route(g, g.player.pos, spot, nav) {
                    if remaining + 0.15 < last_distance {
                        plan_since = g.time;
                    }
                    last_distance = remaining;
                    waypoint_at = next;
                } else {
                    skipped.push(id);
                    plan = None;
                }
                // A blocked route or a pot that the interaction cannot
                // reach must not consume the rest of the preparation.
                if g.time - plan_since > 2. {
                    skipped.push(id);
                    plan = None;
                }
            }
            if plan.is_none() {
                waypoint_at = back.map_or(g.player.pos, |(next, _)| next);
            }
            if let Some((id, kind, _)) = plan {
                if g.nearby_pot().is_some_and(|p| {
                    p.id == id && p.time <= 0. && dist(g.player.pos, p.pos) >= 1.35
                }) {
                    if g.garden_seed() == kind && kind.cost() <= g.mission.funds {
                        i.target_move = true;
                        attempted = Some((id, kind));
                    } else if kind.cost() <= g.mission.funds {
                        i.next_target = 1;
                    } else {
                        plan = None;
                    }
                }
            }
        }
        if let Some(pot) = plan.and_then(|(id, _, _)| g.defenses.iter().find(|p| p.id == id)) {
            look(g, &mut i, yaw(pot.pos - g.player.pos), -0.27);
            if !g
                .nearby_pot()
                .is_some_and(|p| p.id == pot.id && dist(g.player.pos, p.pos) >= 1.35)
            {
                walk_tactical(g, &mut i, waypoint_at - g.player.pos, 1.);
                i.sprint = tactical && dist(g.player.pos, waypoint_at) > 2.;
            }
        } else {
            look(g, &mut i, yaw(g.core.pos - g.player.pos), -0.165);
            walk_tactical(g, &mut i, waypoint_at - g.player.pos, 1.);
            i.sprint = tactical && dist(g.player.pos, waypoint_at) > 2.;
        }
        i.reload = tactical && g.player.ammo < g.player.clip;
        let before = planted(g);
        step(g, &i);
        let n = planted(g).saturating_sub(before);
        total += n;
        if let Some((id, kind)) = attempted {
            if n > 0 {
                spent += kind.cost();
            } else {
                skipped.push(id);
            }
            plan = None;
            react_at = g.time;
        }
    }
    (total, spent)
}

#[derive(Clone, Copy)]
struct Contact {
    body: Vec3,
    feet: Vec3,
}
struct Defender {
    react_at: f32,
    contact: Option<Contact>,
    movement: Vec3,
    side: f32,
    phase: f32,
}
impl Defender {
    fn new(seed: u64) -> Self {
        Self {
            react_at: 0.,
            contact: None,
            movement: Vec3::ZERO,
            side: if seed & 1 == 0 { 1. } else { -1. },
            phase: (seed % 101) as f32 * 0.09,
        }
    }
    fn observe(&mut self, g: &Game) {
        let eye = g.eye();
        self.contact = g
            .alive()
            .filter(|z| {
                let delta = z.center() - eye;
                z.valid()
                    && !z.hidden()
                    && delta.length() < 32.
                    && g.forward().dot(delta.normalize_or_zero()) > 0.54
                    && visible_segment(&g.world.obstacles, eye, z.center(), 0.015)
            })
            .min_by(|a, b| {
                let threat = |p| 0.60 * dist(g.player.pos, p) + 0.40 * dist(g.core.pos, p);
                threat(a.pos).total_cmp(&threat(b.pos))
            })
            .map(|z| Contact {
                body: z.center(),
                feet: z.pos,
            });
        let pos = g.player.pos;
        let melee = melee(&g.hero.id);
        let ideal = melee.map_or_else(
            || (ballistics::range(&g.hero.id).full * 0.65).clamp(4., 9.),
            |m| m.reach * 0.8,
        );
        let away = flat(pos - g.core.pos).normalize_or_zero();
        let tangent = Vec3::new(away.z, 0., -away.x) * self.side;
        let mut best = (f32::NEG_INFINITY, Vec3::ZERO);
        for n in 0..9 {
            let v = if n == 8 {
                Vec3::ZERO
            } else {
                direction(n as f32 * TAU / 8., 0.)
            };
            let mut next = pos;
            g.world.move_body(&mut next, v * 1.1, 0.33, pos.y);
            let blocked = (v.length() * 1.1 - dist(next, pos)).max(0.);
            let core_gap = dist(g.core.pos, next);
            let mut score = -(core_gap - 5.5).abs() * 0.24 - (core_gap - 8.).max(0.) * 1.7
                + v.dot(tangent) * 0.30
                + v.dot(self.movement) * 0.12
                - blocked * 2.;
            if let Some(c) = self.contact {
                score -= (dist(next, c.feet) - ideal).abs() * 1.1;
                if visible_segment(
                    &g.world.obstacles,
                    next + Vec3::Y * g.player.eye,
                    c.body,
                    0.015,
                ) {
                    score += 2.;
                }
                if dist(pos, c.feet) < 4. && melee.is_none() {
                    score += (dist(next, c.feet) - dist(pos, c.feet)) * 2.;
                }
            } else {
                score += v.dot(tangent) * 0.7;
            }
            if score > best.0 {
                best = (score, v);
            }
        }
        self.movement = best.1;
    }
    fn input(&mut self, g: &Game) -> Input {
        if g.time >= self.react_at {
            self.observe(g);
            self.react_at = g.time + REACTION;
        }
        let mut i = Input::default();
        walk(g, &mut i, self.movement);
        if let Some(c) = self.contact {
            let delta = c.body - g.eye();
            // Small tracking errors and a stale observation between reactions.
            let heading = yaw(delta) + 0.018 * (g.time * 4.7 + self.phase).sin();
            let pitch =
                delta.y.atan2(flat(delta).length()) + 0.015 * (g.time * 5.9 + self.phase).cos();
            look(g, &mut i, heading, pitch);
            let gap = dist(g.player.pos, c.feet);
            let weapon = ballistics::range(&g.hero.id);
            i.aim = melee(&g.hero.id).is_none() && gap > 10.;
            i.fire = gap < weapon.far
                && wrap(heading - g.player.yaw).abs() < 0.11
                && (pitch - g.player.pitch).abs() < 0.10
                && g.player.reload <= 0.
                && visible_segment(&g.world.obstacles, g.eye(), c.body, 0.015);
        } else {
            look(g, &mut i, g.player.yaw + self.side * 2.6 * DT, -0.10);
            i.reload = g.player.ammo < g.player.clip / 2;
        }
        i
    }
}

struct Tactical {
    react_at: f32,
    contact: Option<Contact>,
    heading: Option<Vec3>,
    goal: Vec3,
    strafe: f32,
    phase: f32,
    patrol: f32,
}

impl Tactical {
    fn new(seed: u64) -> Self {
        Self {
            react_at: 0.,
            contact: None,
            heading: None,
            goal: Vec3::ZERO,
            strafe: if seed & 1 == 0 { 1. } else { -1. },
            phase: (seed % 101) as f32 * 0.09,
            patrol: (seed % 8) as f32 * TAU / 8.,
        }
    }

    fn observe(&mut self, g: &Game, nav: &mut Navigation) {
        let pos = g.player.pos;
        let eye = g.eye();
        let threat = |p| 0.75 * dist(g.core.pos, p) + 0.5 * dist(pos, p);
        self.contact = g
            .alive()
            .filter(|z| {
                let delta = z.center() - eye;
                z.valid()
                    && !z.hidden()
                    && delta.length() < 32.
                    && g.forward().dot(delta.normalize_or_zero()) > 0.54
                    && visible_segment(&g.world.obstacles, eye, z.center(), 0.015)
            })
            .min_by(|a, b| threat(a.pos).total_cmp(&threat(b.pos)))
            .map(|z| Contact {
                feet: z.pos,
                body: z.center(),
            });
        self.heading = None;
        let destination = if let Some(c) = self.contact {
            self.combat_position(g, c, nav)
        } else {
            // Match the small radar in the HUD (including its 21 m radius
            // and suppression while scoped). It supplies only a coarse map
            // mark; never use a radar position as a firing solution.
            let scoped = matches!(g.hero.id.as_str(), "bambu" | "mergulhador" | "arqueiro")
                && g.player.aim > 0.77
                && g.player.reload <= 0.;
            let mark = if scoped {
                None
            } else {
                g.alive()
                    .filter(|z| z.valid() && !z.hidden() && dist(pos, z.pos) <= 21.)
                    .map(|z| Vec3::new(z.pos.x.round(), 0., z.pos.z.round()))
                    .min_by(|a, b| threat(*a).total_cmp(&threat(*b)))
            };
            self.heading = mark.or_else(|| g.next_entrance());
            if let Some(target) = mark {
                // A radar dot adjacent to a wall may lie inside it after
                // rounding. Seek a place near the dot from which to look.
                let radius = if melee(&g.hero.id).is_some() { 1.8 } else { 4. };
                search_position(g, target, radius, Some(target + Vec3::Y), nav)
            } else {
                let lane = self.heading.unwrap_or_else(|| {
                    self.patrol += self.strafe * 0.35;
                    g.core.pos + direction(self.patrol, 0.) * 10.
                });
                let patrol = g.core.pos + flat(lane - g.core.pos).normalize_or_zero() * 7.;
                search_position(g, patrol, 1.6, None, nav)
            }
        };
        self.goal = destination;
    }

    fn combat_position(&mut self, g: &Game, c: Contact, nav: &mut Navigation) -> Vec3 {
        let pos = g.player.pos;
        let close = melee(&g.hero.id);
        let range = ballistics::range(&g.hero.id);
        let ideal = close.map_or((range.full * 0.65).clamp(3., 11.), |m| m.reach * 0.62);
        let away = flat(pos - c.feet).normalize_or_zero();
        let gap = dist(pos, c.feet);
        let origin = if close.is_some() {
            pos + Vec3::Y * 1.18
        } else {
            g.eye()
        };
        if gap > ideal * 1.35
            || gap < ideal * 0.65
            || !visible_segment(&g.world.obstacles, origin, c.body, 0.025)
        {
            return search_position(g, c.feet, ideal, Some(c.body), nav);
        }
        // Maintain a useful range while moving across the target. During a
        // reload, nearby cover can provide a short break in the line of fire.
        let tangent = Vec3::new(away.z, 0., -away.x) * self.strafe;
        let taking_cover = close.is_none() && g.player.reload > 0.;
        let mut best = (f32::NEG_INFINITY, pos);
        for n in 0..9 {
            let v = if n == 8 {
                Vec3::ZERO
            } else {
                direction(TAU * n as f32 / 8., 0.)
            };
            let mut next = pos;
            g.world.move_body(&mut next, v * 0.9, 0.33, pos.y);
            let clear = visible_segment(&g.world.obstacles, next + (origin - pos), c.body, 0.025);
            let score = -(dist(next, c.feet) - ideal).abs()
                - (v.length() * 0.9 - dist(next, pos)).max(0.) * 3.
                - dist(g.core.pos, next) * 0.12
                + v.dot(tangent) * 0.65
                + if clear != taking_cover { 2. } else { 0. };
            if score > best.0 {
                best = (score, next);
            }
        }
        best.1
    }

    fn input(&mut self, g: &Game, nav: &mut Navigation) -> Input {
        if g.time >= self.react_at {
            self.observe(g, nav);
            self.react_at = g.time + REACTION;
        }
        let mut i = Input::default();
        let close = melee(&g.hero.id);
        if let Some(c) = self.contact {
            let delta = c.body - g.eye();
            let heading = yaw(delta) + 0.018 * (g.time * 4.7 + self.phase).sin();
            let pitch =
                delta.y.atan2(flat(delta).length()) + 0.015 * (g.time * 5.9 + self.phase).cos();
            look(g, &mut i, heading, pitch);
            let gap = dist(g.player.pos, c.feet);
            i.aim = close.is_none() && gap > 6.;
            if let Some(m) = close {
                let body = g.player.pos + Vec3::Y * 1.18;
                // The strike is a sector, resolves after wind-up, and uses
                // the player's torso. Close the gap instead of orbiting at
                // the limit of reach. Jump only toward a seen aerial target.
                i.jump = g.player.grounded
                    && gap < m.reach
                    && c.body.y - body.y > 1.5
                    && c.body.y - body.y < 3.5;
                i.fire = gap < m.reach * 0.95
                    && wrap(heading - g.player.yaw).abs() < 0.30
                    && (c.body.y - body.y).abs() <= 1.75
                    && visible_segment(&g.world.obstacles, body, c.body, 0.025);
            } else {
                i.fire = gap < ballistics::range(&g.hero.id).far
                    && wrap(heading - g.player.yaw).abs() < 0.08
                    && (pitch - g.player.pitch).abs() < 0.08
                    && g.player.reload <= 0.
                    && visible_segment(&g.world.obstacles, g.eye(), c.body, 0.015);
            }
        } else if let Some(mark) = self.heading.filter(|&p| dist(g.player.pos, p) > 2.) {
            look(g, &mut i, yaw(mark - g.player.pos), -0.10);
        } else {
            look(g, &mut i, g.player.yaw + self.strafe * 2.6 * DT, -0.10);
        }
        i.reload = close.is_none() && self.contact.is_none() && g.player.ammo < g.player.clip / 2;
        let movement = self.goal - g.player.pos;
        i.sprint = !i.fire && !i.aim && dist(g.player.pos, self.goal) > 2.;
        // Don't sacrifice accuracy to full-speed strafing during aimed fire.
        let speed = if i.fire && close.is_none() { 0.5 } else { 1. };
        walk_tactical(g, &mut i, movement, speed);
        i
    }
}

// Find a reachable observation or attack position near a known location.
// Favor the broto side when similarly accessible, but allow pursuit around
// corners. Radar investigation uses an estimated point above the mark;
// only a visual contact supplies the actual height used for firing.
fn search_position(
    g: &Game,
    center: Vec3,
    radius: f32,
    body: Option<Vec3>,
    nav: &mut Navigation,
) -> Vec3 {
    let mut spots = Vec::new();
    for r in [radius, radius * 0.65] {
        for n in 0..12 {
            let p = flat(center) + direction(TAU * n as f32 / 12., 0.) * r;
            if g.world.can_stand(p, 0.38) {
                let height = if melee(&g.hero.id).is_some() {
                    1.18
                } else {
                    g.player.eye
                };
                let open = body.is_none_or(|b| {
                    visible_segment(&g.world.obstacles, p + Vec3::Y * height, b, 0.025)
                });
                let score = dist(g.player.pos, p)
                    + dist(g.core.pos, p) * 0.25
                    + (radius - r)
                    + if open { 0. } else { 8. };
                spots.push((score, p));
            }
        }
    }
    spots.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, p) in spots.into_iter().take(6) {
        let route = nav.route(&g.world.obstacles, g.player.pos, p, 0.33);
        if route.last().is_some_and(|&last| dist(last, p) < 0.1) {
            if let Some(next) = route.into_iter().find(|&w| dist(w, g.player.pos) > 0.12) {
                return next;
            }
        }
    }
    g.player.pos
}

fn choose(g: &mut Game) {
    let priority = [
        "damage", "repair", "reload", "health", "steal", "boots", "turret", "power",
    ];
    if let Some(choices) = &g.choices {
        let index = choices
            .iter()
            .enumerate()
            .min_by_key(|(_, p)| priority.iter().position(|id| *id == p.id).unwrap_or(99))
            .map(|(i, _)| i)
            .unwrap_or(0);
        g.choose(index);
    }
}

fn trial(o: &Options, map: &str, seed: u64, profile: Profile, gardening: bool) {
    let mut g = Game::new(
        Config {
            mode: "defesa".into(),
            map: map.into(),
            plant: o.hero.clone(),
            difficulty: o.difficulty,
            ..Default::default()
        },
        seed,
    );
    let home = g.player.pos;
    let mut nav = Navigation::with_bounds(g.world.half);
    let mut defender = Defender::new(seed);
    let mut tactical = Tactical::new(seed);
    let mut combat_time = 0.;
    let mut wave_time = 0.;
    let wave_limit = o
        .wave_limit
        .unwrap_or_else(|| {
            if profile == Profile::Tactical {
                120.
            } else {
                o.limit
            }
        })
        .min(o.limit);
    let mut planted_total = 0;
    let mut spent_total = 0;
    let mut lost = 0;
    let mut first = 0;
    let mut min_core = g.core.hp;
    let mut surges = 0;
    while g.over.is_none() && combat_time < o.limit {
        if g.mission.prep <= 0. && wave_time >= wave_limit {
            break;
        }
        if g.choices.is_some() {
            choose(&mut g);
        }
        if g.mission.prep > 0. {
            let (n, spent) = prepare(&mut g, gardening, home, profile, &mut nav);
            planted_total += n;
            spent_total += spent;
            if g.mission.wave == 1 {
                first = n;
            }
            defender = Defender::new(seed);
            tactical = Tactical::new(seed);
            wave_time = 0.;
            if g.over.is_some() {
                break;
            }
        }
        let before = planted(&g);
        let mut i = match profile {
            Profile::Passive => Input::default(),
            Profile::Defense => defender.input(&g),
            Profile::Tactical => tactical.input(&g, &mut nav),
        };
        // Save the charge for a visible fight or several wounded defenders.
        let p = &g.player;
        let support = matches!(g.hero.id.as_str(), "hortela" | "lavanda" | "maracuja");
        let hurt = p.hp_max - p.hp >= 34.
            || g.hero.id == "hortela"
                && dist(p.pos, g.core.pos) < 7.
                && g.core.hp_max - g.core.hp >= 54.;
        i.surge = o.surge
            && profile != Profile::Passive
            && p.surge.charge >= 100.
            && if support {
                hurt
            } else {
                i.fire
                    && (g.mission.queue.len() + g.alive().count() >= 3
                        || hurt
                        || g.mission.wave % DEFENSE_BOSS_INTERVAL == 0)
            };
        step(&mut g, &i);
        if i.surge && g.player.surge.active() {
            surges += 1;
        }
        lost += before.saturating_sub(planted(&g));
        min_core = min_core.min(g.core.hp);
        combat_time += DT;
        wave_time += DT;
    }
    if g.over.is_none() {
        eprintln!(
            "{map} #{seed} {}, limite: combate {combat_time:.1}s, onda {} {wave_time:.1}s",
            profile.label(),
            g.mission.wave
        );
        for z in g.alive() {
            eprintln!("{map} #{seed}, onda {} após {combat_time:.1}s, {} com {:.0} HP, {:?}, posição {:?}, via {:?}, velocidade {:?}, visão {}, distância ao broto {:.2}",
                g.mission.wave, z.kind,z.hp,z.tactic,z.pos,z.via,z.velocity,
                visible_segment(&g.world.obstacles,z.center(),g.core.pos+Vec3::Y*0.7,0.025),dist(z.pos,g.core.pos));
        }
    }
    let outcome = g
        .over
        .as_ref()
        .map_or("limite", |o| if o.won { "vitoria" } else { "derrota" });
    println!("{map},{},{seed},{},{},{outcome},{},{},{combat_time:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{min_core:.1},{},{},{first},{planted_total},{lost},{},{spent_total},{},{:.1},{surges}",
        g.hero.id, profile.label(), if gardening { "com" } else { "sem" },
        g.mission.wave, g.mission.cleared, g.time, g.player.hp, g.player.hp_max, g.core.hp, g.core.hp_max,
        g.stats.kills, g.stats.shots, planted(&g), g.mission.funds, g.player.surge.charge);
}
fn main() -> ExitCode {
    let o = match Options::parse() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}\nUso: guardioes [--map ID] [--hero ID] [--seed N] [--samples N] [--limit S] [--limite-onda S] [--perfil passivo|defesa|tatico|ambos|todos] [--plantio sem|com|ambos] [--surto sim|nao] [--dificuldade facil|normal|dificil]");
            return ExitCode::FAILURE;
        }
    };
    println!("mapa,heroi,semente,perfil,plantio,resultado,onda,ondas_vencidas,combate_s,partida_s,hp_jogador,max_jogador,hp_broto,max_broto,min_broto,eliminacoes,tiros,plantas_onda1,plantios,vasos_perdidos,plantas_vivas,gastos,saldo,carga,surtos");
    for map in data()
        .maps
        .iter()
        .filter(|m| data().supports("defesa", &m.id))
    {
        if o.map.as_ref().is_some_and(|m| *m != map.id) {
            continue;
        }
        for n in 0..o.samples {
            let seed = o.seed.wrapping_add(n as u64);
            for &profile in &o.profiles {
                for &gardening in &o.gardens {
                    trial(&o, &map.id, seed, profile, gardening);
                }
            }
        }
    }
    ExitCode::SUCCESS
}
