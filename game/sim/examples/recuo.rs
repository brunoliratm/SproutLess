//! Reproduce a simple backpedal-and-shoot tactic against the survival waves.
//! Ordinary movement and fire use Input. Mouse look uses the public yaw/pitch
//! that the desktop client updates, and only targets exposed enemies.
//! cargo run -p broto_sim --example recuo --offline --locked -- --small
use broto_sim::{
    data,
    space::{direction, dist, flat, visible_segment},
    Config, Enemy, Game, Input, Tactic, Vec3,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    process::ExitCode,
};

const DT: f32 = 1. / 45.;
const LIMIT: f32 = 320.;
const SIGHT_RANGE: f32 = 36.;
const NEAR: f32 = 3.;

#[derive(Debug)]
struct Options {
    samples: usize,
    seed: u64,
    map: String,
    hero: Option<String>,
    detail: bool,
    archetypes: bool,
    road: bool,
}
impl Options {
    fn parse() -> Result<Self, String> {
        let mut o = Self {
            samples: 3,
            seed: 19,
            map: "vila".into(),
            hero: None,
            detail: false,
            archetypes: false,
            road: false,
        };
        let mut args = env::args().skip(1);
        while let Some(a) = args.next() {
            match a.as_str() {
                "--small" | "--pequena" => o.samples = 3,
                "--seed" | "--semente" => {
                    o.seed = args
                        .next()
                        .ok_or("Falta semente.")?
                        .parse()
                        .map_err(|_| "Semente inválida.")?
                }
                "--samples" | "--amostras" => {
                    o.samples = args
                        .next()
                        .ok_or("Falta número de amostras.")?
                        .parse()
                        .map_err(|_| "Número de amostras inválido.")?
                }
                "--map" | "--arena" => o.map = args.next().ok_or("Falta arena.")?,
                "--hero" | "--heroi" => o.hero = Some(args.next().ok_or("Falta herói.")?),
                "--detail" | "--detalhe" => o.detail = true,
                "--arquetipos" => o.archetypes = true,
                "--rua" => o.road = true,
                _ => return Err(format!("Opção desconhecida: {a}")),
            }
        }
        if o.samples == 0 || o.samples > 100 {
            return Err("Use 1 a 100 amostras.".into());
        }
        if !data().maps.iter().any(|m| m.id == o.map) {
            return Err("Arena inválida.".into());
        }
        if o.hero
            .as_deref()
            .is_some_and(|h| !data().plants.iter().any(|p| p.id == h))
        {
            return Err("Use o identificador de uma planta jogável em --hero.".into());
        }
        Ok(o)
    }
}
fn wrap(a: f32) -> f32 {
    a.sin().atan2(a.cos())
}
fn round_seed(base: u64, i: usize) -> u64 {
    base.wrapping_add((i as u64).wrapping_mul(0x9e3779b97f4a7c15))
}
fn exposed(g: &Game, z: &Enemy) -> bool {
    if !z.valid() {
        return false;
    }
    let eye = g.eye();
    let delta = z.center() - eye;
    let horizontal = flat(delta);
    // Roughly a 118° horizontal view. No detection through walls, floors or
    // roofs, and no knowledge of target positions outside this cone.
    delta.length() <= SIGHT_RANGE
        && horizontal.length() > 0.001
        && horizontal
            .normalize()
            .dot(flat(g.forward()).normalize_or_zero())
            > 0.515
        && g.forward().dot(delta.normalize()) > 0.34
        && visible_segment(&g.world.obstacles, eye, z.center(), 0.015)
}
#[derive(Clone, Copy)]
struct Contact {
    id: u64,
    seen: Vec3,
    at: f32,
}
struct Backpedal {
    memory: Option<Contact>,
    impact: Option<(Vec3, f32)>,
    side: f32,
    phase: f32,
}
impl Backpedal {
    fn new(seed: u64) -> Self {
        Self {
            memory: None,
            impact: None,
            side: if seed & 1 == 0 { 1. } else { -1. },
            phase: (seed % 113) as f32 * 0.113,
        }
    }
    fn choose(&self, g: &mut Game) {
        if let Some(choices) = &g.choices {
            // Use the ordinary campaign choices a competent player would
            // take for primary fire and survival, with no ability spam.
            let priority = [
                "damage", "reload", "health", "steal", "boots", "turret", "power", "repair",
            ];
            let index = choices
                .iter()
                .enumerate()
                .min_by_key(|(_, p)| priority.iter().position(|id| *id == p.id).unwrap_or(99))
                .map(|(i, _)| i)
                .unwrap_or(0);
            g.choose(index);
        }
    }
    fn observe_hurt(&mut self, g: &Game) {
        // Directional damage indicator, not knowledge about the assailant's
        // present position. A hit can justify turning toward the old origin.
        if let Some(event) = g.events.iter().rev().find(|e| e.kind == "hurt") {
            self.impact = Some((event.pos, g.time));
        }
    }
    fn input(&mut self, g: &mut Game, strict_road: bool) -> Input {
        let player_pos = g.player.pos;
        let weapon = broto_sim::ballistics::range(&g.hero.id);
        let (ideal, far) = if let Some(m) = broto_sim::melee(&g.hero.id) {
            (m.reach * 0.73, m.reach)
        } else if g.hero.id == "abacaxi" {
            (13., 30.)
        } else {
            (weapon.full * 0.70, weapon.far)
        };
        let target = g
            .enemies
            .iter()
            .filter(|z| exposed(g, z))
            .min_by(|a, b| {
                let rate = |z: &Enemy| {
                    let gap = dist(player_pos, z.pos);
                    gap * 0.60 + (gap - far).max(0.) * 2.
                        - if z.d.boss && gap < far + 2. { 8. } else { 0. }
                        - if gap < 4.5 && !z.d.boss { 12. } else { 0. }
                        - if self.memory.is_some_and(|m| m.id == z.id) {
                            2.5
                        } else {
                            0.
                        }
                };
                rate(a).total_cmp(&rate(b))
            })
            .map(|z| {
                let torso = z.pos + Vec3::Y * z.d.height * 0.57;
                let body = if visible_segment(&g.world.obstacles, g.eye(), torso, 0.015) {
                    torso
                } else {
                    z.center()
                };
                (z.id, z.pos, body, z.d.boss)
            });
        let mut result = Input::default();
        let eye = g.eye();
        // Mouse look is a normal control in the desktop game. Simulate a
        // brisk continuous correction rather than a slow virtual stick;
        // never lock onto enemies that the current camera cannot see.
        if let Some((id, pos, body, _boss)) = target {
            let delta = body - eye;
            let yaw = delta.x.atan2(-delta.z) + 0.005 * (g.time * 4.7 + self.phase).sin();
            let pitch =
                delta.y.atan2(flat(delta).length()) + 0.004 * (g.time * 5.9 + self.phase).cos();
            g.player.yaw += wrap(yaw - g.player.yaw).clamp(-12. * DT, 12. * DT);
            g.player.pitch += (pitch - g.player.pitch).clamp(-9. * DT, 9. * DT);
            self.memory = Some(Contact {
                id,
                seen: body,
                at: g.time,
            });
            let gap = dist(player_pos, pos);
            result.aim = gap > 11.5;
            result.fire = gap < far
                && wrap(yaw - g.player.yaw).abs() < 0.16
                && (pitch - g.player.pitch).abs() < 0.14;
        } else {
            let impact = self
                .impact
                .filter(|(_, at)| g.time - *at < 0.7)
                .map(|(pos, _)| pos + Vec3::Y * 1.);
            let memory = self.memory.filter(|m| g.time - m.at < 0.55).map(|m| m.seen);
            if let Some(at) = impact.or(memory) {
                let delta = at - eye;
                let error = wrap(delta.x.atan2(-delta.z) - g.player.yaw);
                g.player.yaw += error.clamp(-14. * DT, 14. * DT);
                if impact.is_some() && error.abs() < 0.14 {
                    self.impact = None;
                }
                let pitch = delta.y.atan2(flat(delta).length()).clamp(-0.55, 0.7);
                g.player.pitch += (pitch - g.player.pitch).clamp(-7. * DT, 7. * DT);
            } else {
                // Fast scan with the mouse, including a little pitch return.
                // This can discover a foe coming from behind without leaking
                // any hidden opponent coordinates.
                g.player.yaw += self.side * 3.6 * DT;
                g.player.pitch += (-0.04 - g.player.pitch).clamp(-3. * DT, 3. * DT);
                if self.memory.is_some_and(|m| g.time - m.at > 2.) {
                    self.memory = None
                }
            }
            if g.player.ammo as f32 <= g.player.clip as f32 * 0.55 {
                result.reload = true;
            }
        }
        if strict_road {
            result.forward = -1.;
            result.fire = true;
            result.aim = false;
            result.reload = false;
            return result;
        }
        let pos = g.player.pos;
        let front = direction(g.player.yaw, 0.);
        let right = Vec3::new(g.player.yaw.cos(), 0., g.player.yaw.sin());
        let contact = target.map(|(_, p, b, _)| (p, b, true)).or_else(|| {
            self.memory
                .filter(|m| g.time - m.at < 1.4)
                .map(|m| (flat(m.seen), m.seen, false))
        });
        let candidates: [(f32, f32); 9] = [
            (-1., 0.),
            (-1., self.side),
            (-1., -self.side),
            (0., self.side),
            (0., -self.side),
            (1., self.side),
            (1., -self.side),
            (1., 0.),
            (0., 0.),
        ];
        // Predict the next short step against local collision, choosing
        // whether to circle a wall or regain weapon range. No navigation
        // path to hidden enemies and no teleported player movement.
        let mut best = (f32::NEG_INFINITY, 0., 0.);
        for (forward, side) in candidates {
            let effort = forward.hypot(side);
            let movement = (front * forward + right * side) / effort.max(1.);
            let horizon = 2.3;
            let mut next = pos;
            g.world
                .move_body(&mut next, movement * horizon, 0.33, pos.y);
            let traveled = dist(next, pos);
            let mut score = traveled * 1.35
                - if effort > 0.1 {
                    (horizon - traveled).max(0.) * 1.6
                } else {
                    2.5
                };
            let margin = (g.world.half[0] - next.x.abs()).min(g.world.half[1] - next.z.abs());
            score -= (4.5 - margin).max(0.) * 0.45;
            score += side * self.side * 0.32;
            if let Some((at, body, visible)) = contact {
                let gap = dist(pos, at);
                let after = dist(next, at);
                if visible {
                    // Prefer backpedaling when pressured, strafe in weapon
                    // range, and approach if the rifle has lost its useful
                    // range. Keep an exposed line of fire around corners.
                    score -= (after - ideal).abs() * 1.15;
                    if gap < ideal + 2. {
                        score += (-forward).max(0.) * 1.6;
                    } else if gap > ideal + 3. {
                        score += forward.max(0.) * 0.9;
                    }
                    if gap < 6. && broto_sim::melee(&g.hero.id).is_none() {
                        score += (after - gap) * 2.4;
                    }
                    if side.abs() > 0.2 {
                        score += 0.8;
                    }
                    if visible_segment(
                        &g.world.obstacles,
                        next + Vec3::Y * g.player.eye,
                        body,
                        0.01,
                    ) {
                        score += 4.0;
                    } else {
                        score -= 5.5;
                    }
                    if after > far - 1.0 {
                        score -= (after - (far - 1.0)) * 2.5;
                    }
                } else {
                    // The previous sighting is allowed as a search clue,
                    // but is not used to aim or fire through the wall.
                    score -= (after - ideal).abs() * 0.36;
                    score += side.abs() * 0.6;
                }
            } else {
                // Leave blind corners while scanning, without retreating
                // monotonically into the boundary.
                score += forward.max(0.) * 0.45 + side.abs() * 0.8;
            }
            if score > best.0 {
                best = (score, forward, side);
            }
        }
        result.forward = best.1;
        result.side = best.2;
        if result.side.abs() > 0.5 {
            self.side = result.side.signum();
        }
        result
    }
}
#[derive(Default, Clone, Debug)]
struct EnemyMetrics {
    spawned: u32,
    alive_seconds: f32,
    jumps: u32,
    runs: u32,
    run_seconds: f32,
    cover_entries: u32,
    cover_seconds: f32,
    occluded_cover_seconds: f32,
    flank_entries: u32,
    flank_seconds: f32,
    projectiles: u32,
    powers: u32,
}
impl EnemyMetrics {
    fn add(&mut self, x: &Self) {
        self.spawned += x.spawned;
        self.alive_seconds += x.alive_seconds;
        self.jumps += x.jumps;
        self.runs += x.runs;
        self.run_seconds += x.run_seconds;
        self.cover_entries += x.cover_entries;
        self.cover_seconds += x.cover_seconds;
        self.occluded_cover_seconds += x.occluded_cover_seconds;
        self.flank_entries += x.flank_entries;
        self.flank_seconds += x.flank_seconds;
        self.projectiles += x.projectiles;
        self.powers += x.powers;
    }
}
#[derive(Default, Clone, Copy)]
struct Previous {
    y: f32,
    running: bool,
    cover: bool,
    flank: bool,
    special: f32,
}
#[derive(Default)]
struct Telemetry {
    actors: BTreeMap<String, EnemyMetrics>,
    previous: BTreeMap<u64, Previous>,
    shots_seen: BTreeSet<u64>,
    hp_near: f32,
    hp_far: f32,
    hits_near: u32,
    hits_far: u32,
    absorbed: u32,
    ambiguous_ticks: u32,
    lost_hp_without_event: f32,
    min_hp: f32,
    player_visible_seconds: f32,
    backpedal_seconds: f32,
    side_seconds: f32,
    idle_seconds: f32,
}
impl Telemetry {
    fn new(g: &Game) -> Self {
        Self {
            min_hp: g.player.hp,
            ..Default::default()
        }
    }
    fn observe(&mut self, g: &Game, before_hp: f32, input: &Input) {
        self.min_hp = self.min_hp.min(g.player.hp);
        if g.enemies.iter().any(|z| exposed(g, z)) {
            self.player_visible_seconds += DT
        }
        if input.forward < -0.6 {
            self.backpedal_seconds += DT
        }
        if input.side.abs() > 0.5 {
            self.side_seconds += DT
        }
        if input.forward.abs() + input.side.abs() < 0.1 {
            self.idle_seconds += DT
        }
        let hits: Vec<_> = g.events.iter().filter(|e| e.kind == "hurt").collect();
        let unknown = hits.iter().filter(|e| e.value <= 0. && !e.absorbed).count();
        let known_loss = hits.iter().map(|e| e.value.max(0.)).sum::<f32>();
        let fallback = (before_hp - g.player.hp - known_loss).max(0.);
        if unknown > 0 && fallback > 0. {
            // Old builds lack the value field. Attribution is exact when
            // one hit occurred and estimated when several happened together.
            if unknown > 1 {
                self.ambiguous_ticks += 1
            }
        } else if unknown == 0 && hits.is_empty() && fallback > 0. {
            self.lost_hp_without_event += fallback;
        }
        for e in hits {
            if e.absorbed {
                self.absorbed += 1;
            }
            let hp = if e.value > 0. {
                e.value
            } else if !e.absorbed && unknown > 0 {
                fallback / unknown as f32
            } else {
                0.
            };
            // Source is the actual attack origin (projectiles preserve the
            // launch position). Distance is measured at impact, in XZ.
            if dist(e.pos, g.player.pos) > NEAR {
                self.hp_far += hp;
                self.hits_far += 1;
            } else {
                self.hp_near += hp;
                self.hits_near += 1;
            }
        }
        for z in &g.enemies {
            let fresh = !self.previous.contains_key(&z.id);
            let old = self.previous.entry(z.id).or_default();
            let m = self.actors.entry(z.kind.clone()).or_default();
            if fresh {
                m.spawned += 1;
            }
            if z.hp > 0. {
                m.alive_seconds += DT;
                // Flyers are not jumps. The measurement detects actual
                // elevation, so a ledge hop and a boss leap both count.
                if !z.d.fly && z.pos.y > 0.45 && (fresh || old.y < 0.25) {
                    m.jumps += 1;
                }
                let running = z.running > 0.40 || z.rush > 0.;
                if running {
                    m.run_seconds += DT;
                    if !old.running {
                        m.runs += 1;
                    }
                }
                let cover = matches!(z.tactic, Tactic::Cover | Tactic::Retreat);
                if cover {
                    m.cover_seconds += DT;
                    if !old.cover {
                        m.cover_entries += 1;
                    }
                    if !visible_segment(&g.world.obstacles, g.eye(), z.center(), 0.015) {
                        m.occluded_cover_seconds += DT;
                    }
                }
                let flank = z.tactic == Tactic::Flank;
                if flank {
                    m.flank_seconds += DT;
                    if !old.flank {
                        m.flank_entries += 1;
                    }
                }
                if z.special > old.special + 0.08 {
                    m.powers += 1;
                }
                *old = Previous {
                    y: z.pos.y,
                    running,
                    cover,
                    flank,
                    special: z.special,
                };
            }
        }
        self.previous
            .retain(|id, _| g.enemies.iter().any(|z| z.id == *id));
        for bullet in &g.bullets {
            if !bullet.enemy || !self.shots_seen.insert(bullet.id) {
                continue;
            }
            let source = g
                .enemies
                .iter()
                .filter(|z| z.d.shot.as_deref() == Some(bullet.kind.as_str()))
                .min_by(|a, b| dist(a.pos, bullet.source).total_cmp(&dist(b.pos, bullet.source)));
            let by = source
                .map(|z| z.kind.clone())
                .unwrap_or_else(|| format!("projétil/{}", bullet.kind));
            self.actors.entry(by).or_default().projectiles += 1;
        }
    }
}
struct ResultRun {
    time: f32,
    complete: bool,
    wave: u32,
    cleared: u32,
    bosses: u32,
    kills: u32,
    shoots: u32,
    damage: f32,
    final_hp: f32,
    max_hp: f32,
    metrics: Telemetry,
}
fn play(mut g: Game, seed: u64, limit: f32, shoot: bool, road: bool) -> ResultRun {
    let mut controller = Backpedal::new(seed);
    let mut metrics = Telemetry::new(&g);
    while g.over.is_none() && g.time < limit {
        // Stop before collision with the map border confounds the test.
        if road
            && (g.world.half[0] - g.player.pos.x.abs()).min(g.world.half[1] - g.player.pos.z.abs())
                <= 0.9
        {
            break;
        }
        if g.choices.is_some() {
            if road {
                break;
            }
            controller.choose(&mut g);
            controller.memory = None;
        }
        let mut input = controller.input(&mut g, road);
        if !shoot {
            input.fire = false;
        }
        let hp = g.player.hp;
        g.step(DT, &input);
        metrics.observe(&g, hp, &input);
        controller.observe_hurt(&g);
        g.events.clear();
    }
    ResultRun {
        time: g.time,
        complete: g.over.is_some(),
        wave: g.mission.wave,
        cleared: g.mission.cleared,
        bosses: g.stats.bosses,
        kills: g.stats.kills,
        shoots: g.stats.shots,
        damage: g.stats.damage,
        final_hp: g.player.hp,
        max_hp: g.player.hp_max,
        metrics,
    }
}
fn config(map: &str, hero: &str, mode: &str) -> Config {
    Config {
        map: map.into(),
        mode: mode.into(),
        plant: hero.into(),
        difficulty: 1,
        ..Default::default()
    }
}
#[derive(Default)]
struct Summary {
    games: u32,
    complete: u32,
    time: f32,
    max_time: f32,
    max_wave: u32,
    waves: u32,
    bosses: u32,
    kills: u32,
    max_kills: u32,
    shots: u32,
    damage: f32,
    final_hp: f32,
    near: f32,
    far: f32,
    max_loss: f32,
    max_far: f32,
    min_hp: f32,
    hits_near: u32,
    hits_far: u32,
    absorbed: u32,
    ambiguous: u32,
    unmeasured: f32,
    visible: f32,
    backpedal: f32,
    side: f32,
    idle: f32,
    actors: BTreeMap<String, EnemyMetrics>,
}
impl Summary {
    fn record(&mut self, r: &ResultRun) {
        let m = &r.metrics;
        self.min_hp = if self.games == 0 {
            m.min_hp
        } else {
            self.min_hp.min(m.min_hp)
        };
        self.games += 1;
        self.complete += r.complete as u32;
        self.time += r.time;
        self.max_time = self.max_time.max(r.time);
        self.max_wave = self.max_wave.max(r.wave);
        self.waves += r.cleared;
        self.bosses += r.bosses;
        self.kills += r.kills;
        self.max_kills = self.max_kills.max(r.kills);
        self.shots += r.shoots;
        self.damage += r.damage;
        self.final_hp += r.final_hp;
        self.near += m.hp_near;
        self.far += m.hp_far;
        self.max_loss = self.max_loss.max(m.hp_near + m.hp_far);
        self.max_far = self.max_far.max(m.hp_far);
        self.hits_near += m.hits_near;
        self.hits_far += m.hits_far;
        self.absorbed += m.absorbed;
        self.ambiguous += m.ambiguous_ticks;
        self.unmeasured += m.lost_hp_without_event;
        self.visible += m.player_visible_seconds;
        self.backpedal += m.backpedal_seconds;
        self.side += m.side_seconds;
        self.idle += m.idle_seconds;
        for (kind, stats) in &m.actors {
            self.actors.entry(kind.clone()).or_default().add(stats);
        }
    }
    fn report(&self, hero: &str) {
        let n = self.games.max(1) as f32;
        let time = self.time.max(0.001);
        let lost = self.near + self.far;
        println!("{}: partidas encerradas {}/{}, chefes {:.1}/jogo, ondas vencidas {:.1}/jogo, onda máxima {}, tempo médio {:.1}s (máx {:.1}), elim. média {:.1} (máx {}), tiros {:.1}/jogo, rendimento {:.1} dano/tiro, {:.1} elim./min",
            hero,self.complete,self.games,self.bosses as f32/n,self.waves as f32/n,self.max_wave,self.time/n,self.max_time,self.kills as f32/n,self.max_kills,self.shots as f32/n,
            self.damage/self.shots.max(1) as f32,self.kills as f32*60./time);
        println!("  HP perdido {:.1}/jogo (máx {:.1}) | origem ≤3m {:.1} ({:.1} acertos/jogo) | origem >3m {:.1} ({:.1}%, máx {:.1}, {:.1} acertos/jogo) | escudo {} acertos absorvidos, HP final médio {:.1}, mínimo {:.1}",
            lost/n,self.max_loss,self.near/n,self.hits_near as f32/n,self.far/n,if lost>0.{self.far/lost*100.}else{0.},self.max_far,self.hits_far as f32/n,
            self.absorbed,self.final_hp/n,self.min_hp);
        println!("  Cadência observada: {:.2} disparos/s de partida, {:.2} disparos/s com inimigo visível.",self.shots as f32/time,self.shots as f32/self.visible.max(0.001));
        println!("  Movimento: ré {:.0}% | lateral {:.0}% | parado {:.0}% | inimigo à vista {:.0}%; poderes/impulso/sentinela do jogador: nenhum.",self.backpedal*100./time,self.side*100./time,self.idle*100./time,self.visible*100./time);
        if self.ambiguous > 0 || self.unmeasured > 0. {
            println!("  Medição antiga: {} ticks com múltiplos impactos atribuídos pelo delta de HP; {:.1} HP sem evento.",self.ambiguous,self.unmeasured);
        }
        print_actors(&self.actors);
    }
}
fn print_actors(kinds: &BTreeMap<String, EnemyMetrics>) {
    println!("  Inimigo          nº saltos corridas corrida%  prot. cobert% (oculta%)  flancos (tempo%) tiros poderes");
    for (kind, m) in kinds {
        let t = m.alive_seconds.max(0.001);
        println!(
            "  {:<16} {:>3} {:>6} {:>8} {:>8.1} {:>6} {:>7.1} ({:>5.1}) {:>7} ({:>5.1}) {:>5} {:>7}",
            kind,
            m.spawned,
            m.jumps,
            m.runs,
            m.run_seconds * 100. / t,
            m.cover_entries,
            m.cover_seconds * 100. / t,
            m.occluded_cover_seconds * 100. / t,
            m.flank_entries,
            m.flank_seconds*100./t,
            m.projectiles,
            m.powers
        );
    }
}
fn probe_archetypes(map: &str, hero: &str, seed: u64) {
    println!("Até 16 s por arquétipo. O jogador recua e desvia de obstáculos sem atirar.");
    for id in [
        "sprinter",
        "ninja",
        "mineiro",
        "maquinista",
        "escudo",
        "bruto",
        "ferreiro",
        "mergulhador",
        "arqueiro",
        "ilusionista",
        "sucata",
        "faroleiro",
    ] {
        let mut g = Game::new(config(map, hero, "colheita"), seed);
        g.enemies.clear();
        g.bullets.clear();
        g.fields.clear();
        g.events.clear();
        g.mission.spawn_in = 1000.;
        let d = data().zombies.iter().find(|z| z.id == id).unwrap();
        let p = g.player.pos;
        let candidate = [7., 9., 11., 13., 16.]
            .into_iter()
            .flat_map(|r| {
                [0., -0.35, 0.35, -0.7, 0.7].map(move |yaw| flat(p) + direction(yaw, 0.) * r)
            })
            .find(|&v| {
                g.world.can_stand_height(v, d.radius, d.height)
                    && visible_segment(
                        &g.world.obstacles,
                        g.eye(),
                        v + Vec3::Y * d.height * 0.65,
                        0.015,
                    )
            });
        if let Some(pos) = candidate {
            g.add_enemy(id, pos);
            let r = play(g, seed, 16., false, false);
            let m = r.metrics.actors.get(id).cloned().unwrap_or_default();
            println!("  {:<14} {:.1}s HP≤3 {:.0} HP>3 {:.0}, saltos {}, corridas {}, flancos {}, cobert. {}, tiros {}, poderes {}",
                id,r.time,r.metrics.hp_near,r.metrics.hp_far,m.jumps,m.runs,m.flank_entries,m.cover_entries,m.projectiles,m.powers);
        } else {
            println!("  {:<14} sem posição inicial exposta e livre.", id);
        }
    }
}
fn open_road(map: &str, hero: &str, seed: u64) {
    println!("Pista livre. Tecla S e disparo por até 10 s ou até a margem da arena. A mira acompanha apenas alvos visíveis.");
    for boss in data().zombies.iter().filter(|z| z.boss) {
        let mut g = Game::new(config(map, hero, "infinito"), seed);
        let mut lane = g.world.clone();
        lane.obstacles.clear();
        lane.rooms.clear();
        lane.pickups.clear();
        g.world = lane;
        g.nav = broto_sim::Navigation::with_bounds(g.world.half);
        g.enemies.clear();
        g.bullets.clear();
        g.fields.clear();
        g.events.clear();
        g.pickups.clear();
        g.player.pos = Vec3::new(0., 0., -g.world.half[1] + 10.);
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        g.mission.spawn_in = 1000.;
        g.mission.queue.clear();
        g.add_enemy(&boss.id, Vec3::new(0., 0., -g.world.half[1] + 1.5));
        let r = play(g, seed, 10., true, true);
        let m = &r.metrics;
        let boss_metrics = m.actors.get(&boss.id).cloned().unwrap_or_default();
        println!("  {hero:<8} {:<11} {:.1}s: tiros {}, dano {:.0}, HP final {:.0}, perda {:.0} (≤3m {:.0} / >3m {:.0}), chefe vencido={}, projéteis {}, saltos {}, corridas {}",
            boss.id,r.time,r.shoots,r.damage,r.final_hp,m.hp_near+m.hp_far,m.hp_near,m.hp_far,r.bosses>0,boss_metrics.projectiles,boss_metrics.jumps,boss_metrics.runs);
    }
}
fn main() -> ExitCode {
    let opts = match Options::parse() {
        Ok(o) => o,
        Err(err) => {
            eprintln!("{err}\nUso: recuo [--small] [--samples N] [--seed N] [--map ID] [--hero ID] [--detail] [--arquetipos] [--rua]");
            return ExitCode::FAILURE;
        }
    };
    let heroes = opts
        .hero
        .as_deref()
        .map_or(vec!["abacaxi", "milho"], |id| vec![id]);
    println!(
        "Sobrevivência Normal / {} | {} sementes × {} heróis | recuo simples, mira no tronco.",
        opts.map,
        opts.samples,
        heroes.len()
    );
    for hero in heroes {
        if opts.archetypes {
            probe_archetypes(&opts.map, hero, opts.seed);
            continue;
        }
        if opts.road {
            for i in 0..opts.samples {
                let seed = round_seed(opts.seed, i);
                println!("  Semente {seed}");
                open_road(&opts.map, hero, seed);
            }
            continue;
        }
        let mut s = Summary::default();
        for i in 0..opts.samples {
            let seed = round_seed(opts.seed, i);
            let g = Game::new(config(&opts.map, hero, "infinito"), seed);
            let r = play(g, seed, LIMIT, true, false);
            if opts.detail {
                let m = &r.metrics;
                println!("  {hero} s={seed} {} {:.1}s onda {}, {} chefes, {} elim., {} tiros, HP {:.0}/{:.0}, perda {:.0} (≤3m {:.0}, >3m {:.0})",
                    if r.complete{"DERROTA"}else{"LIMITE"},r.time,r.wave,r.bosses,r.kills,r.shoots,r.final_hp,r.max_hp,
                    m.hp_near+m.hp_far,m.hp_near,m.hp_far);
            }
            s.record(&r);
        }
        s.report(hero);
    }
    println!("O dano por distância usa o ponto de origem do ataque no instante do impacto, e não uma classificação exata de corpo a corpo versus projétil. Saltos são elevações observadas de não voadores; tiros são projéteis inimigos, atribuídos ao atirador compatível mais próximo da origem. Cobertura oculta usa a visada real do jogador. Perks obrigatórios priorizam dano/recarga e sobrevivência sem poderes. Limite de observação {LIMIT:.0}s.");
    ExitCode::SUCCESS
}
