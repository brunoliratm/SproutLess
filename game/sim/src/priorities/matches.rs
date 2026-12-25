//! Run with cargo test -p broto_sim --release --lib play_full_rosters -- --ignored --nocapture
//! Keep the line-ups explicit: a pair of random seeds can miss an entire class.
use super::*;
use serde_json::json;

const PLANTS: [[&str; 4]; 6] = [
    ["vitoria", "hortela", "abacaxi", "bambu"],
    ["cacau", "lavanda", "pimenta", "pitaya"],
    ["coco", "cebola", "melancia", "abacaxi"],
    ["vitoria", "maracuja", "orquidea", "dioneia"],
    ["cacau", "bananeira", "pimenta", "milho"],
    ["lirio", "hortela", "dioneia", "bambu"],
];
const UNDEAD: [[&str; 4]; 6] = [
    ["marujo", "apicultor", "cuspidor", "arqueiro"],
    ["ferreiro", "geada", "bomba", "mergulhador"],
    ["maquinista", "roqueiro", "cuspidor", "ninja"],
    ["marujo", "medico", "bomba", "mergulhador"],
    ["ferreiro", "cartografo", "cuspidor", "arqueiro"],
    ["maquinista", "geada", "cuspidor", "bomba"],
];
const RATE: u32 = 45;

#[test]
fn benchmark_lineups_cover_the_current_rosters() {
    for (lineups, roster) in [(&PLANTS, &data().plants), (&UNDEAD, &data().fighters)] {
        let ids: std::collections::BTreeSet<_> = lineups.iter().flatten().copied().collect();
        let expected: std::collections::BTreeSet<_> =
            roster.iter().map(|hero| hero.id.as_str()).collect();
        assert_eq!(ids, expected);
    }
}

fn bench(g: &mut Game) {
    g.player.hp = 0.;
    g.player.down = f32::INFINITY;
    g.player.pos = Vec3::splat(99.);
    g.player.spawn_protection = f32::MAX;
}
fn setup(map: &str, mode: &str, n: usize, repeat: usize) -> Game {
    let config = Config {
        map: map.into(),
        mode: mode.into(),
        ..Default::default()
    };
    // Both sides here have four bots and no human pilot.
    let g = Game::new_exhibition(config, 68219 + 839 * repeat as u64 + n as u64);
    lineups(g, mode, n, repeat)
}

fn lineups(mut g: Game, mode: &str, n: usize, repeat: usize) -> Game {
    g.allies.clear();
    g.enemies.clear();
    bench(&mut g);
    for (ally, ids) in [
        (true, PLANTS[(n + repeat * 3) % 6]),
        (false, UNDEAD[(n + n / 6 + 2 * repeat) % 6]),
    ] {
        for (i, id) in ids.into_iter().enumerate() {
            let pool = if ally {
                &data().plants
            } else {
                &data().fighters
            };
            let hero = pool.iter().find(|p| p.id == id).unwrap();
            let bot = g.squad_member(hero, ally, i);
            if ally {
                g.allies.push(bot)
            } else {
                g.enemies.push(bot)
            }
        }
    }
    if mode == "escolta" {
        g.world.obstacles.pop();
        g.start_escort((repeat + n) % 2 == 0, None);
        bench(&mut g);
    } else {
        for i in 0..4 {
            g.place_bot(Target::Ally(i), true);
            g.place_bot(Target::Enemy(i), true);
        }
    }
    g
}

#[derive(Serialize, Default, Copy, Clone)]
struct Sample {
    frames: u32,
    focos: [u32; 5],
    attacks: u32,
    // Horizontal range to the opponent at release in one-metre bins. The
    // last bin also includes shots at 32+ metres. No melee, aid or devices.
    firing_range: [u32; 32],
    aid: u32,
    powers: u32,
    cluster: u32,
    group: u32,
    far: u32,
    under_fire: u32,
    stationary_hit: u32,
    alone_attack: u32,
    cover: u32,
    returning_fire: u32,
    paced_stop: u32,
    paced_step: u32,
    changed_post: u32,
    lookout: u32,
    interception: u32,
    flank: u32,
    pressure: u32,
    high_ground: u32,
    high_shots: u32,
    deaths: u32,
    at_base: u32,
    max_base: u32,
    sight: u32,
    blocked: u32,
    idle: u32,
    first_attack: u32,
    #[serde(skip)]
    base: u32,
    #[serde(skip)]
    lane: u32,
    #[serde(skip)]
    alive: bool,
    #[serde(skip)]
    fell: Option<(u32, u32, bool)>,
    #[serde(skip)]
    respawned: Option<u32>,
}
impl Sample {
    fn tick(&mut self, g: &Game, z: &Enemy, frame: u32) {
        if z.hp <= 0. {
            if self.alive {
                self.fell = Some((
                    frame,
                    g.mission.captured,
                    g.mission.cart.attacking == z.ally,
                ));
                self.respawned = None;
            }
            self.deaths += u32::from(self.alive);
            self.alive = false;
            self.base = 0;
            self.lane = 0;
            return;
        }
        if !self.alive && self.fell.is_some() {
            self.respawned = Some(frame);
        }
        self.alive = true;
        if g.sheltered(z.pos, z.ally) {
            self.base += 1;
            self.at_base += 1;
            self.max_base = self.max_base.max(self.base);
            return;
        }
        self.base = 0;
        self.frames += 1;
        self.changed_post += u32::from(z.motion.changed_post == Some(g.time));
        if let Some((at, advance)) = z.motion.spacing_change {
            if at == g.time {
                self.paced_stop += u32::from(!advance);
                self.paced_step += u32::from(advance);
            }
        }
        if z.pos.y > 1.
            && !g.world.walkable.is_empty()
            && (g.world.terrain_height(z.pos, z.d.radius) - z.pos.y).abs() < 0.01
        {
            self.high_ground += 1;
            self.high_shots += u32::from(z.attack == 1.);
        }
        // Time out of play includes the walk from the base. Only count a
        // completed return, never an automatic reset between escort legs.
        if let (Some((fell, stage, attack)), Some(back)) = (self.fell, self.respawned) {
            if z.attack == 1.
                || z.damage_at >= 0.
                || (z.valid()
                    && !z.hidden()
                    && z.spawn_protection <= 0.
                    && match g.mode.as_str() {
                        "escolta" => g.at_cart(z.pos, z.d.height),
                        "dominio" => g
                            .mission
                            .zones
                            .iter()
                            .any(|a| g.at_zone(z.pos, z.d.height, a.pos)),
                        _ => false,
                    })
            {
                println!(
                    "VOLTA {} {} {} {} {} {}",
                    g.mode,
                    stage,
                    u8::from(attack),
                    back - fell,
                    frame - back,
                    g.config.map
                );
                self.fell = None;
                self.respawned = None;
            }
        }
        self.focos[match z.focus {
            Focus::Aid => 0,
            Focus::Screen => 1,
            Focus::Advance => 2,
            Focus::Hold => 3,
            Focus::Flank => 4,
        }] += 1;
        if z.attack == 1. {
            if z.shot_target
                .is_some_and(|t| g.target_friendly(t) == z.ally)
                && matches!(z.kind.as_str(), "hortela" | "medico" | "apicultor")
            {
                self.aid += 1;
            } else {
                self.attacks += 1;
                if let Some(t @ (Target::Enemy(_) | Target::Ally(_))) = z.shot_target {
                    if melee(&z.kind).is_none() && g.target_friendly(t) != z.ally {
                        self.returning_fire += u32::from(
                            z.velocity.length() >= 1.
                                && matches!(z.tactic, Tactic::Cover | Tactic::Retreat),
                        );
                        let meters = dist(z.pos, g.target_pos(t)) as usize;
                        self.firing_range[meters.min(31)] += 1;
                    }
                }
                if self.first_attack == 0 {
                    self.first_attack = frame;
                }
            }
        }
        self.powers += u32::from(z.special == 1.);
        let mut close = 0;
        let mut nearest = 100_f32;
        let team = if z.ally { &g.allies } else { &g.enemies };
        for a in team
            .iter()
            .filter(|a| a.id != z.id && a.valid() && !g.sheltered(a.pos, a.ally))
        {
            let d = dist(z.pos, a.pos);
            nearest = nearest.min(d);
            close += u32::from(d < 4.5);
        }
        self.cluster += u32::from(nearest < 3.);
        self.group += u32::from(close >= 2);
        self.far += u32::from(nearest > 12.);
        if g.time - z.damage_at < 1. {
            self.under_fire += 1;
            self.stationary_hit += u32::from(flat(z.velocity).length_squared() < 0.25);
        }
        self.alone_attack += u32::from(
            nearest > 12.
                && z.attack == 1.
                && z.shot_target
                    .is_some_and(|t| g.target_friendly(t) != z.ally),
        );
        self.cover += u32::from(matches!(z.tactic, Tactic::Cover | Tactic::Retreat));
        if let Some(order) = z.watch {
            assert!(z.target.is_none(), "histórico não pode fornecer um alvo");
            self.lookout += u32::from(!order.flank);
            self.interception += u32::from(order.flank);
        }
        self.flank += u32::from(z.tactic == Tactic::Flank);
        self.pressure += u32::from(z.tactic == Tactic::Attack);
        self.sight += u32::from(z.awareness.has_visual);
        if g.team_ready_lane(z) {
            self.lane += 1;
            self.blocked += 1;
            self.idle += u32::from(self.lane > RATE);
        } else {
            self.lane = 0;
        }
    }
}

#[test]
#[ignore = "90 s por mapa em Batalha, com escalações e sementes fixas"]
fn battle_sample() {
    // BROTO_BENCH_PARTY=1 exercises the symmetric lobby rules with
    // the very same fighters, maps, level and seeds as the solo test.
    let party = std::env::var("BROTO_BENCH_PARTY").as_deref() == Ok("1");
    for (n, map) in data().maps.iter().enumerate().take(6) {
        // Solo rules must be selected before spawn. Exhibitions always
        // use neutral tactics even with difficulty set to 2.
        let config = Config {
            mode: "equipes".into(),
            map: map.id.clone(),
            difficulty: 2,
            ..Default::default()
        };
        let mut g = Game::new(config, 68219 + n as u64);
        if party {
            g.set_party_bots(&[], &[]).unwrap();
        }
        let mut g = lineups(g, "equipes", n, 0);
        g.prepare_navigation();
        let mut sample = [Sample::default(); 8];
        let mut steps = Vec::new();
        for frame in 1..=90 * RATE {
            if g.over.is_some() {
                break;
            }
            g.events.clear();
            let start = std::time::Instant::now();
            g.step(1. / RATE as f32, &Input::default());
            steps.push(start.elapsed().as_nanos() as u64);
            for (z, r) in g.allies.iter().chain(&g.enemies).zip(&mut sample) {
                r.tick(&g, z, frame);
            }
        }
        let support: f32 = g.match_rows().iter().map(|r| r.stats.support).sum();
        let sum = |f: fn(&Sample) -> u32| sample.iter().map(f).sum::<u32>();
        steps.sort_unstable();
        println!(
            "BATALHA {}",
            json!({
                "sala": party,
                "mapa": map.id, "frames": sum(|r| r.frames), "sob_fogo": sum(|r| r.under_fire),
                "parado_sob_fogo": sum(|r| r.stationary_hit), "agrupado": sum(|r| r.cluster),
                "ataques_isolados": sum(|r| r.alone_attack), "ataques": sum(|r| r.attacks),
                "apoio": support, "mortes": sum(|r| r.deaths), "tiros_recuando": sum(|r| r.returning_fire),
                "passos": steps.len(), "total_ns": steps.iter().sum::<u64>(),
                "p99_ns": steps[steps.len() * 99 / 100]
            })
        );
    }
}

#[test]
#[ignore = "72 partidas completas a 45 Hz, sem controle humano"]
fn play_full_rosters() {
    let mut wins = [0; 2];
    let mut all = BTreeMap::new();
    let mut worst = 0;
    for mode in ["equipes", "escolta", "dominio"] {
        let mut actions = BTreeMap::new();
        for repeat in 0..2 {
            for (n, map) in data().maps.iter().enumerate() {
                let mut g = setup(&map.id, mode, n, repeat);
                g.prepare_navigation();
                let mut results = [Sample::default(); 8];
                let mut second = false;
                let mut time = 0;
                let mut contact = 0;
                let mut contested = 0;
                let mut entered_rival_base = false;
                let mut steps_us = Vec::new();
                let seconds = if mode == "escolta" {
                    g.mission.cart.match_budget()
                } else {
                    350
                };
                for _ in 0..seconds * RATE {
                    if g.over.is_some() {
                        break;
                    }
                    g.events.clear();
                    let start = std::time::Instant::now();
                    g.step(1. / RATE as f32, &Input::default());
                    steps_us.push(start.elapsed().as_micros() as u64);
                    if !second && g.mission.cart.first.is_some() {
                        second = true;
                        bench(&mut g);
                        for e in &mut results {
                            e.base = 0;
                            e.alive = false;
                            e.lane = 0;
                            e.fell = None;
                            e.respawned = None;
                        }
                    }
                    if g.mission.cart.countdown > 0. || g.result_left > 0. {
                        continue;
                    }
                    time += 1;
                    contested += u32::from(g.mission.cart.contested());
                    if contact == 0
                        && g.allies
                            .iter()
                            .chain(&g.enemies)
                            .any(|a| a.awareness.has_visual)
                    {
                        contact = time;
                    }
                    for (z, r) in g.allies.iter().chain(&g.enemies).zip(&mut results) {
                        r.tick(&g, z, time);
                        entered_rival_base |= z.hp > 0. && g.sheltered(z.pos, !z.ally);
                    }
                }
                steps_us.sort_unstable();
                let count = steps_us.len();
                println!(
                    "PASSO_US {mode} {} {repeat} {} {} {} {} {}",
                    map.id,
                    steps_us[count / 2],
                    steps_us[count * 95 / 100],
                    steps_us[count * 99 / 100],
                    steps_us[count - 1],
                    steps_us.iter().filter(|&&us| us > 16_667).count()
                );
                let end = g.over.as_ref().expect("tempo excedido");
                assert!(!entered_rival_base, "invasão {mode} {}", map.id);
                let mut samples = BTreeMap::new();
                for (z, r) in g.allies.iter().chain(&g.enemies).zip(&results) {
                    let id = &z.hero.unwrap().id;
                    *actions.entry(id).or_insert(0) += r.attacks;
                    samples.insert(id, r);
                    worst = worst.max(r.max_base);
                    all.insert(id.clone(), true);
                }
                let winner = if end.draw {
                    "empate"
                } else if end.won {
                    wins[0] += 1;
                    "plantas"
                } else {
                    wins[1] += 1;
                    "zumbis"
                };
                println!(
                    "JOGO {}",
                    json!({"modo":mode,"mapa":map.id,"amostra":repeat,"frames":time,"contato":contact,"disputa":contested,"placar":[g.mission.friendly,g.mission.hostile],"vencedor":winner,"npcs":samples})
                );
            }
        }
        assert_eq!(actions.len(), data().plants.len() + data().fighters.len());
        for (id, count) in actions {
            assert!(count > 0, "{id} sem ataques em {mode}");
        }
    }
    for (pool, roster) in [("plantas", &data().plants), ("zumbis", &data().fighters)] {
        for h in roster {
            let p = Priorities::team(&h.id);
            println!(
                "PERFIL {}",
                json!([
                    pool,
                    h.id,
                    h.name,
                    h.role,
                    [p.assist, p.cover, p.push, p.defend, p.flank]
                ])
            );
        }
    }
    for h in &data().zombies {
        let p = Priorities::horde(&h.id);
        println!(
            "PERFIL {}",
            json!([
                "hordas",
                h.id,
                h.name,
                h.role,
                [p.assist, p.cover, p.push, p.defend, p.flank]
            ])
        );
    }
    // Allow natural variation per map. Flag a two-to-one imbalance over
    // the entire roster, including the line-ups that are weaker counters.
    let [plants, zombies] = wins;
    assert!(
        plants.min(zombies) * 3 >= 6 * data().maps.len(),
        "vitórias por facção {wins:?}"
    );
    assert_eq!(all.len(), data().plants.len() + data().fighters.len());
    assert!(
        worst < 8 * RATE,
        "permanência máxima na base {} s",
        worst as f32 / RATE as f32
    );
}

/// Reaching the threshold was not enough: a shortcut from a side door
/// used to send the whole patrol back through the front of its own base.
#[test]
fn patrol_never_ping_pongs_between_the_same_two_doors() {
    for (i, name, sample, kind) in [
        (0, "vila", 0, "bambu"),
        (1, "deserto", 1, "bomba"),
        (3, "neon", 1, "bambu"),
        (7, "fungos", 0, "pimenta"),
    ] {
        let mut g = setup(name, "equipes", i, sample);
        let mut crossed = false;
        let mut reached = false;
        for _ in 0..RATE * 12 {
            g.step(1. / RATE as f32, &Input::default());
            g.events.clear();
            let z = g
                .allies
                .iter()
                .chain(&g.enemies)
                .find(|z| z.kind == kind)
                .unwrap();
            let home = g.base(z.ally).unwrap();
            if !home.inside(z.pos) {
                crossed = true;
            }
            if dist(z.pos, home.center()) >= 13. || z.attack > 0. {
                reached = true;
                break;
            }
            assert!(
                !crossed || !home.inside(z.pos),
                "{name} {kind} returned to base before contact"
            );
        }
        assert!(reached, "{name} {kind} failed to join combat");
    }
}

// Keep exercising live assignments. The timing of a particular distant
// contact depends on who survives the fight, so stage that sighting below
// in the strategy tests with a fixed lane and a moving rival.
#[test]
fn a_village_lookout_never_arms_a_shot_while_on_watch() {
    let mut g = setup("vila", "escolta", 0, 0);
    let mut assigned = false;
    for _ in 0..40 * RATE {
        g.events.clear();
        g.step(1. / RATE as f32, &Input::default());
        for z in g
            .allies
            .iter()
            .chain(&g.enemies)
            .filter(|z| z.valid() && z.watch.is_some())
        {
            assigned = true;
            assert!(z.target.is_none(), "watcher {} at {}", z.kind, g.time);
        }
    }
    assert!(
        assigned,
        "the opening must exercise a real watch assignment"
    );
}
