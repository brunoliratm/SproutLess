//! Deterministic offline measurement of team combat.
//! cargo run -p broto_sim --example duelos --offline --locked -- --small
//! cargo run -p broto_sim --example duelos --offline --locked -- --large --detail
use broto_sim::{
    data,
    space::{dist, visible_segment},
    Config, Enemy, Game, Input, Map, Tactic, Vec3,
};
use std::{
    collections::{BTreeMap, VecDeque},
    env,
    process::ExitCode,
};

const DT: f32 = 1. / 45.;
const LIMIT: f32 = 420.;
const EARLY_DEATH: f32 = 5.;
const TRADE_WINDOW: f32 = 2.;

#[derive(Debug)]
struct Options {
    samples: usize,
    seed: u64,
    map: Option<String>,
    mode: &'static str,
    detail: bool,
    passive: bool,
    training: bool,
    vary: bool,
    no_powers: bool,
}
impl Options {
    fn parse() -> Result<Self, String> {
        let mut opts = Self {
            samples: 3,
            seed: 19,
            map: None,
            mode: "equipes",
            detail: false,
            passive: false,
            training: false,
            vary: false,
            no_powers: false,
        };
        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--small" | "--pequena" => opts.samples = 3,
                "--large" | "--grande" => opts.samples = 12,
                "--samples" | "--amostras" => {
                    opts.samples = args
                        .next()
                        .ok_or("Falta número de amostras.")?
                        .parse()
                        .map_err(|_| "Número de amostras inválido.")?;
                }
                "--seed" | "--semente" => {
                    opts.seed = args
                        .next()
                        .ok_or("Falta semente.")?
                        .parse()
                        .map_err(|_| "Semente inválida.")?;
                }
                "--map" | "--arena" => opts.map = Some(args.next().ok_or("Falta id da arena.")?),
                "--detail" | "--detalhe" => opts.detail = true,
                "--passivo" => opts.passive = true,
                "--dominio" => opts.mode = "dominio",
                "--alvos" => opts.training = true,
                "--variar" => opts.vary = true,
                "--sem-poderes" => opts.no_powers = true,
                _ => return Err(format!("Opção desconhecida: {arg}")),
            }
        }
        if opts.samples == 0 || opts.samples > 100 {
            return Err("Use 1 a 100 amostras.".into());
        }
        Ok(opts)
    }
}

fn config(map: &str, mode: &str, plants: bool) -> Config {
    Config {
        map: map.into(),
        mode: mode.into(),
        side: if plants { "plant" } else { "zombie" }.into(),
        difficulty: 1,
        ..Default::default()
    }
}

fn seed_at(base: u64, index: usize) -> u64 {
    base.wrapping_add((index as u64).wrapping_mul(0x9e3779b97f4a7c15))
}

/// Each faction is drawn via the game's own roster construction. A fixed
/// reference arena means the same paired line-ups are used in every arena.
fn rosters(seed: u64) -> (Vec<Enemy>, Vec<Enemy>) {
    let reference = &data().maps[0].id;
    let plant_game = Game::new_exhibition(config(reference, "equipes", true), seed);
    let zombie_game = Game::new_exhibition(config(reference, "equipes", false), seed);
    (zombie_game.enemies, plant_game.enemies)
}

/// Reuse the opening produced by the game itself. The spectator's slot
/// becomes the fourth eastern bot when both teams have four combatants.
fn initial_slots(game: &Game, east: bool) -> [Vec3; 4] {
    assert_eq!(game.base_index(east), usize::from(east));
    let actors = if east { &game.allies } else { &game.enemies };
    let mut points: Vec<_> = actors.iter().map(|actor| actor.pos).collect();
    if east {
        points.push(game.player.pos);
    }
    points.try_into().expect("Quatro posições iniciais")
}

fn validate_starts(game: &Game, east: bool) {
    let actors = if east { &game.allies } else { &game.enemies };
    for (i, actor) in actors.iter().enumerate() {
        assert!(
            game.sheltered(actor.pos, east)
                && game
                    .world
                    .can_stand_height(actor.pos, actor.d.radius, actor.d.height),
            "{}: {} fora da base ou em colisão em {:?}",
            game.world.id,
            actor.kind,
            actor.pos
        );
        assert!(
            actors[..i]
                .iter()
                .all(|other| { dist(actor.pos, other.pos) > actor.d.radius + other.d.radius }),
            "{}: sobreposição inicial na base {}",
            game.world.id,
            game.base_index(east)
        );
    }
}

fn place(mut actor: Enemy, ally: bool, squad: usize, pos: Vec3, id: u64) -> Enemy {
    actor.id = id;
    actor.ally = ally;
    actor.squad = squad;
    actor.pos = pos;
    actor.angle = if ally {
        -std::f32::consts::FRAC_PI_2
    } else {
        std::f32::consts::FRAC_PI_2
    };
    actor.hp = actor.hp_max;
    actor.cd = 0.8;
    actor.spawn_protection = 0.8;
    actor.ability = 2.5 + squad as f32 * 0.6;
    actor
}

fn trial(
    map: &Map,
    seed: u64,
    mode: &str,
    plants_at_east: bool,
    passive: bool,
    plants: &[Enemy],
    zombies: &[Enemy],
) -> Game {
    // In the normal game, undead=true assigns the ally side to the eastern
    // base. Here the spectator never participates, so keep that assignment
    // and swap only the actual NPC factions in the paired trial. The real
    // base ownership, exits, respawns and random seed remain consistent.
    let mut g = Game::new_exhibition(config(&map.id, mode, false), seed);
    let plus = initial_slots(&g, true);
    let minus = initial_slots(&g, false);
    let (allies, enemies) = if plants_at_east {
        (plants, zombies)
    } else {
        (zombies, plants)
    };
    let east_count = if passive { 3 } else { 4 };
    let first_id = g.uid;
    g.allies = allies
        .iter()
        .take(east_count)
        .cloned()
        .enumerate()
        .map(|(i, a)| place(a, true, i, plus[i], first_id + i as u64))
        .collect();
    g.enemies = enemies
        .iter()
        .cloned()
        .enumerate()
        .map(|(i, a)| place(a, false, i, minus[i], first_id + 4 + i as u64))
        .collect();
    g.uid += 8;
    validate_starts(&g, true);
    validate_starts(&g, false);
    // Spectator neither gives points nor attracts shots/heals, occupies a
    // flag, consumes health kits or undergoes a subsequent respawn.
    g.player.pos = Vec3::new(99., 0., 99.);
    g.player.hp = 0.;
    g.player.down = f32::INFINITY;
    g.player.spawn_protection = f32::MAX;
    g.player.invulnerable = f32::MAX;
    g.events.clear();
    g
}

#[derive(Clone, Debug, Default)]
struct Metrics {
    deaths: u32,
    respawns: u32,
    early_deaths: u32,
    completed_life_seconds: f32,
    alive_seconds: f32,
    possible_seconds: f32,
    cover_seconds: f32,
    covered_seconds: f32,
    flank_seconds: f32,
    retreat_entries: u32,
    successful_retreats: u32,
    power_casts: u32,
    surges: u32,
    ending_charge: f32,
    attacks: u32,
    recovered_hp: f32,
    kits: u32,
    exposed_spawns: u32,
    close_spawns: u32,
    stationary_seconds: f32,
    ready_lane_seconds: f32,
    idle_lane_seconds: f32,
    delayed_lane_seconds: f32,
}
impl Metrics {
    fn add(&mut self, b: &Self) {
        self.deaths += b.deaths;
        self.respawns += b.respawns;
        self.early_deaths += b.early_deaths;
        self.completed_life_seconds += b.completed_life_seconds;
        self.alive_seconds += b.alive_seconds;
        self.possible_seconds += b.possible_seconds;
        self.cover_seconds += b.cover_seconds;
        self.covered_seconds += b.covered_seconds;
        self.flank_seconds += b.flank_seconds;
        self.retreat_entries += b.retreat_entries;
        self.successful_retreats += b.successful_retreats;
        self.power_casts += b.power_casts;
        self.surges += b.surges;
        self.attacks += b.attacks;
        self.recovered_hp += b.recovered_hp;
        self.kits += b.kits;
        self.exposed_spawns += b.exposed_spawns;
        self.close_spawns += b.close_spawns;
        self.stationary_seconds += b.stationary_seconds;
        self.ready_lane_seconds += b.ready_lane_seconds;
        self.idle_lane_seconds += b.idle_lane_seconds;
        self.delayed_lane_seconds += b.delayed_lane_seconds;
    }
}
#[derive(Clone, Copy)]
struct Life {
    hp: f32,
    attack: f32,
    special: f32,
    surged: bool,
    tactic: Tactic,
    born: f32,
    respawned: bool,
    retreat_succeeded: bool,
    idle_lane: f32,
}
impl Life {
    fn new(actor: &Enemy) -> Self {
        Self {
            hp: actor.hp,
            attack: actor.attack,
            special: actor.special,
            surged: actor.surge.active(),
            tactic: actor.tactic,
            born: 0.,
            respawned: false,
            retreat_succeeded: false,
            idle_lane: 0.,
        }
    }
}
#[derive(Debug)]
struct Match {
    time: f32,
    complete: bool,
    east: u32,
    west: u32,
    metrics: [Metrics; 2],
    trades: u32,
}

fn measure(mut g: Game, no_powers: bool, roster: &mut BTreeMap<String, (usize, Metrics)>) -> Match {
    let mut metrics = [Metrics::default(), Metrics::default()];
    let mut lives = [
        g.allies.iter().map(Life::new).collect::<Vec<_>>(),
        g.enemies.iter().map(Life::new).collect::<Vec<_>>(),
    ];
    let mut actors_by_side = lives.each_ref().map(|s| vec![Metrics::default(); s.len()]);
    let mut death_events = Vec::<(f32, usize)>::new();
    let mut pickup_cool: Vec<_> = g.pickups.iter().map(|p| p.cool).collect();
    while g.over.is_none() && g.time < LIMIT {
        if no_powers {
            for actor in g.allies.iter_mut().chain(&mut g.enemies) {
                actor.ability = f32::INFINITY;
            }
        }
        g.step(DT, &Input::default());
        let groups = [&g.allies, &g.enemies];
        for (side, actors) in groups.iter().enumerate() {
            for (i, z) in actors.iter().enumerate() {
                let m = &mut actors_by_side[side][i];
                m.possible_seconds += DT;
                let prev = &mut lives[side][i];
                if g.team_ready_lane(z) {
                    m.ready_lane_seconds += DT;
                    if z.wind <= 0. {
                        m.idle_lane_seconds += DT;
                        prev.idle_lane += DT;
                        if prev.idle_lane > 0.45 {
                            m.delayed_lane_seconds += DT;
                        }
                    } else {
                        prev.idle_lane = 0.;
                    }
                } else {
                    prev.idle_lane = 0.;
                }
                if prev.hp > 0. && z.hp <= 0. {
                    m.deaths += 1;
                    m.completed_life_seconds += g.time - prev.born;
                    if prev.respawned && g.time - prev.born <= EARLY_DEATH {
                        m.early_deaths += 1;
                    }
                    death_events.push((g.time, side));
                } else if prev.hp <= 0. && z.hp > 0. {
                    m.respawns += 1;
                    prev.born = g.time;
                    prev.respawned = true;
                    prev.retreat_succeeded = false;
                    let opponents = groups[1 - side];
                    if opponents
                        .iter()
                        .any(|a| a.hp > 0. && dist(a.pos, z.pos) < 8.)
                    {
                        m.close_spawns += 1;
                    }
                    if opponents.iter().any(|a| {
                        a.hp > 0.
                            && dist(a.pos, z.pos) < 17.
                            && visible_segment(&g.world.obstacles, a.center(), z.center(), 0.015)
                    }) {
                        m.exposed_spawns += 1;
                    }
                } else if z.hp > 0. {
                    m.alive_seconds += DT;
                    if z.hp > prev.hp {
                        m.recovered_hp += z.hp - prev.hp;
                    }
                    if z.attack > prev.attack + 0.08 {
                        m.attacks += 1;
                    }
                    if z.special > prev.special + 0.08 {
                        m.power_casts += 1;
                    }
                    if z.tactic == Tactic::Retreat && prev.tactic != Tactic::Retreat {
                        m.retreat_entries += 1;
                        prev.retreat_succeeded = false;
                    }
                    if matches!(z.tactic, Tactic::Cover | Tactic::Retreat) {
                        m.cover_seconds += DT;
                        let threat = z.awareness.last_seen.or_else(|| z.awareness.memory(g.time));
                        if threat.is_some_and(|p| {
                            !visible_segment(
                                &g.world.obstacles,
                                p + Vec3::Y * 1.25,
                                z.center(),
                                0.015,
                            )
                        }) {
                            m.covered_seconds += DT;
                            if z.tactic == Tactic::Retreat && !prev.retreat_succeeded {
                                prev.retreat_succeeded = true;
                                m.successful_retreats += 1;
                            }
                        }
                    }
                    if z.tactic == Tactic::Flank {
                        m.flank_seconds += DT;
                    }
                    if z.velocity.length() < 0.2
                        && matches!(
                            z.tactic,
                            Tactic::Investigate | Tactic::Patrol | Tactic::Flank | Tactic::Retreat
                        )
                    {
                        m.stationary_seconds += DT;
                    }
                }
                if z.surge.active() && !prev.surged {
                    m.surges += 1;
                }
                prev.surged = z.surge.active();
                prev.hp = z.hp;
                prev.attack = z.attack;
                prev.special = z.special;
                prev.tactic = z.tactic;
            }
        }
        for (i, p) in g.pickups.iter().enumerate() {
            if pickup_cool[i] <= 0. && p.cool > 0. {
                if let Some((side, _)) = groups
                    .iter()
                    .enumerate()
                    .flat_map(|(side, list)| list.iter().map(move |a| (side, a)))
                    .filter(|(_, a)| a.hp > 0. && dist(a.pos, p.pos) < 1.55)
                    .min_by(|(_, a), (_, b)| dist(a.pos, p.pos).total_cmp(&dist(b.pos, p.pos)))
                {
                    metrics[side].kits += 1;
                }
            }
            pickup_cool[i] = p.cool;
        }
        g.events.clear();
    }
    for (side, actors) in [&g.allies, &g.enemies].into_iter().enumerate() {
        for (actor, sample) in actors.iter().zip(&actors_by_side[side]) {
            metrics[side].add(sample);
            let (games, results) = roster.entry(actor.kind.clone()).or_default();
            *games += 1;
            results.add(sample);
            results.ending_charge += actor.surge.charge;
        }
    }
    // A trade is two opposing deaths within the window. Pair each
    // elimination at most once, even if a group dies at the same instant.
    let mut pending: VecDeque<(f32, usize)> = VecDeque::new();
    let mut trades = 0;
    for (time, side) in death_events {
        while pending
            .front()
            .is_some_and(|&(t, _)| time - t > TRADE_WINDOW)
        {
            pending.pop_front();
        }
        if let Some(i) = pending.iter().position(|&(_, old)| old != side) {
            pending.remove(i);
            trades += 1;
        } else {
            pending.push_back((time, side));
        }
    }
    Match {
        time: g.time,
        complete: g.over.is_some(),
        east: g.mission.friendly,
        west: g.mission.hostile,
        metrics,
        trades,
    }
}

#[derive(Default)]
struct Summary {
    games: u32,
    complete: u32,
    wins_plant: u32,
    wins_zombie: u32,
    wins_east: u32,
    ties: u32,
    scores: [u32; 2],
    base_scores: [u32; 2],
    seconds: f32,
    trades: u32,
    factions: [Metrics; 2],
}
impl Summary {
    fn record(&mut self, m: &Match, plants_at_east: bool) {
        let (pl, zu) = if plants_at_east { (0, 1) } else { (1, 0) };
        let score = [m.east, m.west];
        self.games += 1;
        self.complete += m.complete as u32;
        self.seconds += m.time;
        self.trades += m.trades;
        self.scores[0] += score[pl];
        self.scores[1] += score[zu];
        self.base_scores[0] += m.east;
        self.base_scores[1] += m.west;
        if m.complete {
            if score[pl] > score[zu] {
                self.wins_plant += 1
            } else if score[zu] > score[pl] {
                self.wins_zombie += 1
            } else {
                self.ties += 1
            }
            if m.east > m.west {
                self.wins_east += 1
            }
        }
        self.factions[0].add(&m.metrics[pl]);
        self.factions[1].add(&m.metrics[zu]);
    }
    fn add(&mut self, m: &Self) {
        self.games += m.games;
        self.complete += m.complete;
        self.wins_plant += m.wins_plant;
        self.wins_zombie += m.wins_zombie;
        self.wins_east += m.wins_east;
        self.ties += m.ties;
        self.seconds += m.seconds;
        self.trades += m.trades;
        for i in 0..2 {
            self.scores[i] += m.scores[i];
            self.base_scores[i] += m.base_scores[i];
            self.factions[i].add(&m.factions[i]);
        }
    }
    fn report(&self, label: &str) {
        let n = self.games.max(1) as f32;
        let completed = self.complete.max(1) as f32;
        let deaths = self.factions.iter().map(|a| a.deaths).sum::<u32>().max(1) as f32;
        println!("{label:<9} {:>3}/{:<3} {:>3}–{:<3} {:>5.1}% {:>5.1}–{:<5.1} {:>+5.1} {:>+5.1} {:>6.1}s {:>5.1}%",
            self.complete,self.games,self.wins_plant,self.wins_zombie,self.wins_east as f32*100./completed,
            self.scores[0] as f32/n,self.scores[1] as f32/n,
            (self.scores[0] as f32-self.scores[1] as f32)/n,
            (self.base_scores[0] as f32-self.base_scores[1] as f32)/n,self.seconds/n,
            self.trades as f32*200./deaths);
    }
    fn report_metrics(&self) {
        for (i, s) in self.factions.iter().enumerate() {
            let alive = s.alive_seconds.max(0.001);
            let deaths = s.deaths.max(1) as f32;
            let respawns = s.respawns.max(1) as f32;
            println!("  {}: {:3} mortes, vida média {:.1}s ({:.1}% vivos), cobertura {:.1}% (oculta {:.1}%), flanco {:.1}%, recuos cobertos {}/{}, cura {:.0} HP/{} kits, poderes {:.1}/min, tiros {:.1}/min, respawn ≤5s {}/{} ({:.1}%), exposto {:.1}%, próximo {:.1}%, busca parada {:.1}%",
                if i==0{"Plantas"}else{"Zumbis "},s.deaths,s.completed_life_seconds/deaths,s.alive_seconds*100./s.possible_seconds.max(0.001),
                s.cover_seconds*100./alive,s.covered_seconds*100./alive,s.flank_seconds*100./alive,
                s.successful_retreats,s.retreat_entries,s.recovered_hp,s.kits,
                s.power_casts as f32*60./alive,s.attacks as f32*60./alive,s.early_deaths,s.respawns,
                s.early_deaths as f32*100./respawns,s.exposed_spawns as f32*100./respawns,s.close_spawns as f32*100./respawns,
                s.stationary_seconds*100./alive);
            let ready = s.ready_lane_seconds.max(DT);
            println!(
                "    linha livre, arma pronta/armando {:.1}s/min vivo; pronta ociosa {:.1}% (atraso contínuo >0.45s: {:.1}%)",
                ready * 60. / alive,
                s.idle_lane_seconds * 100. / ready,
                s.delayed_lane_seconds * 100. / ready,
            );
        }
    }
}

fn verify_training(maps: &[&Map]) -> bool {
    let mut total = 0;
    let mut failed = 0;
    for map in maps {
        let mut g = Game::new(config(&map.id, "treino", true), 19);
        for (i, z) in data().zombies.iter().enumerate() {
            g.train(i);
            total += g.enemies.len();
            for target in &g.enemies {
                let stand = g
                    .world
                    .can_stand_height(target.pos, target.d.radius, target.d.height);
                let visible = visible_segment(&map.obstacles, g.eye(), target.center(), 0.015);
                let spaced = g.enemies.iter().all(|other| {
                    other.id == target.id
                        || dist(other.pos, target.pos) > target.d.radius + other.d.radius
                });
                if !(stand && visible && spaced) {
                    failed += 1;
                    println!(
                        "{} / {} em {:?}: colisão={}, visível={}, separado={}",
                        map.id, z.id, target.pos, !stand, visible, spaced
                    );
                }
            }
        }
    }
    println!("{total} posições de treino avaliadas, {failed} problemas.");
    if failed > 0 {
        println!("Revisar pontos de mira: preferir as faixas abertas a partir da posição inicial, rejeitar oclusão até o tronco e manter distância mínima entre alvos.");
    } else {
        println!("Manter posições da faixa central com fallback para pontos visíveis e separados; repetir este teste depois de cada geração de arenas.");
    }
    failed == 0
}

fn main() -> ExitCode {
    let opts = match Options::parse() {
        Ok(o) => o,
        Err(err) => {
            eprintln!("{err}\nUso: duelos [--small|--large|--samples N] [--seed N] [--map ID] [--detail] [--passivo] [--dominio] [--alvos] [--variar] [--sem-poderes]");
            return ExitCode::FAILURE;
        }
    };
    let maps: Vec<_> = data()
        .maps
        .iter()
        .filter(|map| {
            opts.map.as_ref().is_none_or(|id| {
                id == &map.id
                    || !opts.training && id.strip_prefix("arena-") == Some(map.id.as_str())
            })
        })
        .collect();
    if maps.is_empty() {
        eprintln!("Arena inexistente.");
        return ExitCode::FAILURE;
    }
    if opts.training {
        return if verify_training(&maps) {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    println!(
        "{}: {} sementes × {} arenas × 2 bases, {} | seeding={}",
        opts.mode,
        opts.samples,
        maps.len(),
        if opts.passive {
            "3 x 4 espectador (desvantagem numérica)"
        } else {
            "4 x 4 espelhado"
        },
        opts.seed
    );
    println!("Arena   completos  P–Z venc.  Leste% média P–Z    Δfac  Δbase  duração   trocas");
    if opts.no_powers {
        println!("Experimento sem habilidades especiais de NPCs.");
    }
    let mut total = Summary::default();
    let mut roster = BTreeMap::new();
    let mode = data().modes.iter().find(|m| m.id == opts.mode).unwrap();
    for map in maps {
        // The base catalogue key selects the same physical arena used by
        // Game::new. Only the training path above uses the original layout.
        let arena = data().arena(map, mode);
        let mut summary = Summary::default();
        // Keep both sides of each pair identical, optionally drawing a new
        // line-up for every arena. --map then reproduces the same sub-sample.
        let offset = if opts.vary {
            100 * data().maps.iter().position(|m| m.id == map.id).unwrap()
        } else {
            0
        };
        for i in 0..opts.samples {
            let seed = seed_at(opts.seed, offset + i);
            let (plants, zombies) = &rosters(seed);
            for plants_at_east in [true, false] {
                let g = trial(
                    map,
                    seed,
                    opts.mode,
                    plants_at_east,
                    opts.passive,
                    plants,
                    zombies,
                );
                let result = measure(g, opts.no_powers, &mut roster);
                if opts.detail {
                    let heroes = |v: &[Enemy]| {
                        v.iter()
                            .map(|a| a.kind.as_str())
                            .collect::<Vec<_>>()
                            .join("/")
                    };
                    let (east, west) = if plants_at_east {
                        (plants, zombies)
                    } else {
                        (zombies, plants)
                    };
                    println!(
                        "  {} s={} Leste={} {:.1}s {}×{} trocas={} concluído={} [{}] × [{}]",
                        arena.id,
                        seed,
                        if plants_at_east { "P" } else { "Z" },
                        result.time,
                        result.east,
                        result.west,
                        result.trades,
                        result.complete,
                        heroes(east),
                        heroes(west)
                    );
                }
                summary.record(&result, plants_at_east);
            }
        }
        summary.report(&arena.id);
        summary.report_metrics();
        total.add(&summary);
    }
    total.report("TOTAL");
    total.report_metrics();
    if opts.detail {
        // Count animations started, including missed strikes and healing.
        println!(
            "Personagem    jogos   vida   ataques/min  poderes/min  cura/min   cobertura   flanco  surtos/jogo   carga final"
        );
        for (name, (games, m)) in roster {
            let alive = m.alive_seconds.max(DT);
            let per_minute = 60. / alive;
            println!(
                "{name:<13} {games:>4} {:>6.1}s {:>10.1} {:>12.1} {:>10.1} {:>10.1}% {:>8.1}% {:>9.2} {:>10.1}%",
                m.completed_life_seconds / m.deaths.max(1) as f32,
                m.attacks as f32 * per_minute,
                m.power_casts as f32 * per_minute,
                m.recovered_hp * per_minute,
                m.cover_seconds * 100. / alive,
                m.flank_seconds * 100. / alive,
                m.surges as f32 / games.max(1) as f32,
                m.ending_charge / games.max(1) as f32,
            );
        }
    }
    println!("Δfac = média de pontos P−Z após trocar bases. Δbase = média da base leste−oeste, independente da facção.");
    println!("Trocas = mortes pareadas de lados distintos em até {TRADE_WINDOW:.0}s, como fração de todas as mortes. Respawn exposto = rival visível a <17m; próximo = rival a <8m; precoce = morte até {EARLY_DEATH:.0}s após reaparecer.");
    println!("Cobertura oculta = fora da visada desde a última posição conhecida do rival; cura inclui regeneração e habilidades. Kits atribuídos pelo bot vivo mais próximo. Vida média usa vidas terminadas; percentual vivo inclui as incompletas.");
    println!("Linha livre = alvo conhecido recente, no alcance, visada de tiro sem parede/aliado. Métrica de arma pronta/armando exclui recarga, contato, suporte, salto, atordoamento e fuga; a ociosidade pode incluir o tempo de alinhar a arma.");
    println!("Vieses: espectador fora do jogo, dificuldade Normal, elencos idênticos por semente, posições iniciais da abertura real e respawns normais. As fases aleatórias e a ordem de decisão podem acentuar efeitos da base. A amostra mede bots entre si, e não representa jogadores humanos ou todas as combinações de heróis. Jogos >{LIMIT:.0}s são censurados.");
    if total.complete == total.games {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paired_trials_swap_factions_across_real_east_and_west_bases() {
        for seed in [19, 42199] {
            let (plants, zombies) = rosters(seed);
            for mode in ["equipes", "dominio"] {
                let rules = data().modes.iter().find(|m| m.id == mode).unwrap();
                for map in &data().maps {
                    let plant_east = trial(map, seed, mode, true, false, &plants, &zombies);
                    let zombie_east = trial(map, seed, mode, false, false, &plants, &zombies);
                    for (game, east_plant) in [(&plant_east, true), (&zombie_east, false)] {
                        assert_eq!(game.world.id, data().arena(map, rules).id);
                        assert_eq!(game.base_index(true), 1);
                        assert_eq!(game.base_index(false), 0);
                        assert!(game
                            .allies
                            .iter()
                            .all(|z| z.pos.x > 0. && z.bot_plant == east_plant));
                        assert!(game
                            .enemies
                            .iter()
                            .all(|z| z.pos.x < 0. && z.bot_plant != east_plant));
                    }
                    let positions = |game: &Game| {
                        game.allies
                            .iter()
                            .chain(&game.enemies)
                            .map(|z| z.pos)
                            .collect::<Vec<_>>()
                    };
                    assert_eq!(positions(&plant_east), positions(&zombie_east));
                }
            }
        }
    }

    #[test]
    fn paired_trials_reappear_in_their_assigned_base_after_swapping_factions() {
        let (plants, zombies) = rosters(19);
        let mut game = trial(
            &data().maps[0],
            19,
            "equipes",
            true,
            false,
            &plants,
            &zombies,
        );
        assert!(game.allies[0].bot_plant && !game.enemies[0].bot_plant);
        game.allies[0].hp = 0.;
        game.enemies[0].hp = 0.;
        let wait = game.respawn_delay(true);
        for step in 1..=(wait / DT).ceil() as usize + 2 {
            game.step(DT, &Input::default());
            if game.allies[0].hp > 0. && game.enemies[0].hp > 0. {
                assert!((step as f32 * DT - wait).abs() <= DT + 0.0001);
                assert!(game.sheltered(game.allies[0].pos, true));
                assert!(game.sheltered(game.enemies[0].pos, false));
                return;
            }
        }
        panic!("Reaparecimento não aconteceu no tempo normal");
    }
}
