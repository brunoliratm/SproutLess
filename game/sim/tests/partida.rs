use broto_sim::{data, space::*, Config, Game, Input, Vec3, DEFENSE_BOSS_INTERVAL, DEFENSE_WAVES};

fn game(mode: &str) -> Game {
    Game::new(
        Config {
            mode: mode.into(),
            ..Default::default()
        },
        19,
    )
}

fn controller(g: &mut Game, nav: &mut broto_sim::Navigation) -> Input {
    nav.set_dynamic_count(g.defenses.len() + usize::from(g.mode == "escolta"));
    if g.player.down > 0. {
        return Input::default();
    }
    if let Some(choices) = &g.choices {
        let priority = [
            "damage", "steal", "reload", "health", "turret", "power", "boots", "repair",
        ];
        let index = choices
            .iter()
            .enumerate()
            .min_by_key(|(_, p)| priority.iter().position(|id| *id == p.id).unwrap_or(99))
            .unwrap()
            .0;
        g.choose(index);
    }
    let pos = g.player.pos;
    let close: Vec<_> = g
        .enemies
        .iter()
        .filter(|z| z.valid() && !z.hidden())
        .collect();
    let seen: Vec<_> = close
        .iter()
        .copied()
        .filter(|z| {
            visible_segment(
                &g.world.obstacles,
                g.eye(),
                z.pos + Vec3::Y * z.d.height * 0.80,
                0.01,
            )
        })
        .collect();
    let nearest = |v: Vec<Vec3>| {
        v.into_iter()
            .min_by(|a, b| dist(pos, *a).total_cmp(&dist(pos, *b)))
    };
    let target_pos = nearest(
        seen.iter()
            .filter(|z| dist(pos, z.pos) < 5.5)
            .map(|z| z.pos)
            .collect(),
    )
    .or_else(|| nearest(seen.iter().map(|z| z.pos).collect()))
    .or_else(|| nearest(close.iter().map(|z| z.pos).collect()));
    let target = target_pos.and_then(|p| close.iter().find(|z| z.pos == p).copied());
    let visible = target.is_some_and(|z| seen.iter().any(|a| a.id == z.id));
    let mut goal = target_pos;
    let mut stop = 5.;
    let range = if let Some(m) = broto_sim::melee(&g.hero.id) {
        m.reach
    } else if matches!(g.hero.id.as_str(), "pimenta" | "maquinista") {
        6.5
    } else {
        19.
    };
    match g.mode.as_str() {
        "dominio" => {
            goal = nearest(
                g.mission
                    .zones
                    .iter()
                    .filter(|z| z.owner != 1)
                    .map(|z| z.pos)
                    .collect(),
            );
            stop = 1.05;
            if goal.is_none() {
                goal = target_pos;
                stop = 6.
            }
        }
        "colheita" => {
            goal = if g.mission.harvest_ready() {
                Some(g.core.pos)
            } else {
                nearest(g.drops.iter().map(|d| d.pos).collect()).or(goal)
            };
            stop = 0.7;
        }
        "escolta" => {
            // Aim for a walkable spot beside the moving chassis, like a player.
            let c = g.mission.cart.pos;
            goal = nearest(
                (0..12)
                    .map(|k| c + direction(k as f32 * std::f32::consts::TAU / 12., 0.) * 1.95)
                    .filter(|&p| {
                        g.world.can_stand(p, 0.35)
                            && visible_segment(
                                &g.world.obstacles,
                                p + Vec3::Y * 1.45,
                                c + Vec3::Y * 1.28,
                                0.01,
                            )
                    })
                    .collect(),
            );
            stop = 0.4;
        }
        "defesa" if g.mission.prep > 0. && g.mission.funds >= g.garden_seed().cost() => {
            goal = nearest(
                g.defenses
                    .iter()
                    .filter(|d| d.kind == broto_sim::DefenseKind::Pot && d.time <= 0.)
                    .map(|d| d.pos)
                    .collect(),
            );
            stop = 2.25;
        }
        // If the last gunner can see the core from behind cover, get a
        // firing angle instead of turning back at the six-metre boundary.
        "defesa" if !visible && target.is_some() => stop = 0.8,
        "defesa" if dist(pos, g.core.pos) > 6. && range > 7. => {
            goal = Some(g.core.pos);
            stop = 1.2;
        }
        _ if visible => stop = range * 0.67,
        _ => {}
    }
    let gap = target.map_or(f32::INFINITY, |z| dist(pos, z.pos));
    if let Some(z) = target {
        g.player.yaw = (z.pos.x - pos.x).atan2(pos.z - z.pos.z);
        g.player.pitch = (z.pos.y + z.d.height * 0.807 - g.eye().y).atan2(gap);
        if matches!(g.hero.id.as_str(), "melancia" | "bomba") {
            g.player.pitch += gap * 0.007 - 0.093
        }
    }
    let mut i = Input {
        fire: visible && gap < range * 1.6,
        aim: gap.is_finite() && gap > 12.,
        power: gap < 11.,
        sentry: g.player.charge >= 100.,
        target_move: g.mode == "defesa"
            && g.nearby_pot()
                .is_some_and(|p| p.time <= 0. && g.pot_obstruction(p).is_none())
            && g.mission.funds >= g.garden_seed().cost(),
        reload: seen.is_empty() && (g.player.ammo as f32) < g.player.clip as f32 * 0.45,
        ..Default::default()
    };
    if let Some(goal) = goal {
        if dist(pos, goal) > stop {
            let pt = nav.route(&g.world.obstacles, pos, goal, 0.33)[0];
            let yaw = (pt.x - pos.x).atan2(pos.z - pt.z);
            i.forward = (yaw - g.player.yaw).cos();
            i.side = (yaw - g.player.yaw).sin();
        }
    }
    i
}

fn run(g: &mut Game, seconds: u32, until: impl Fn(&Game) -> bool) {
    script(g, seconds, until, |_| {});
}

fn script(
    g: &mut Game,
    seconds: u32,
    until: impl Fn(&Game) -> bool,
    mut record: impl FnMut(&Game),
) {
    // The pilot walks through its own spawn. Bots avoid both bases after
    // leaving, so sharing a graph would invalidate the static cache each tick.
    let mut nav = broto_sim::Navigation::with_bounds(g.world.half);
    let mut i = Input::default();
    for step in 0..seconds * 45 {
        if g.over.is_some() || until(g) {
            break;
        }
        if step % 3 == 0 || g.choices.is_some() {
            i = controller(g, &mut nav)
        }
        if g.mode == "treino" {
            i.target_move = step == 45 * 7;
        }
        g.step(1. / 45., &i);
        i.target_move = false;
        record(g);
        assert!(g.player.pos.is_finite() && g.player.hp.is_finite());
        assert!(g
            .enemies
            .iter()
            .all(|z| z.pos.is_finite() && z.hp.is_finite()));
        g.events.clear();
    }
}

#[test]
fn modos_jogaveis() {
    for mode in &data().modes {
        let mut g = game(&mode.id);
        let seconds = match mode.id.as_str() {
            "treino" => 15,
            "escolta" => g.mission.cart.match_budget(),
            "defesa" => 420,
            _ => 270,
        };
        run(&mut g, seconds, |g| {
            g.mode == "infinito" && g.mission.cleared >= 7
                || g.mode == "defesa" && g.mission.cleared >= DEFENSE_BOSS_INTERVAL
        });
        eprintln!(
            "{}: {:?} {}s {} elim. {:.0} hp {}",
            mode.id,
            g.over,
            g.time.round(),
            g.stats.kills,
            g.player.hp,
            g.status()
        );
        match mode.id.as_str() {
            "treino" => {
                assert!(g.stats.kills > 0);
                assert!(g.over.is_none());
                assert_eq!(g.player.hp, g.player.hp_max);
            }
            "infinito" => assert!(g.mission.cleared >= 1),
            "defesa" => {
                assert_eq!(g.mission.cleared, DEFENSE_BOSS_INTERVAL);
                assert!(g.over.is_none());
                assert_eq!(g.stats.bosses, 1);
            }
            _ => assert!(g.over.is_some(), "{} não chegou ao fim", mode.id),
        }
        if !matches!(mode.id.as_str(), "treino" | "infinito" | "defesa") {
            assert!(g.over.as_ref().unwrap().won, "{} não vencido", mode.id)
        }
    }
}

#[test]
fn armas_e_alvos() {
    for h in &data().plants {
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                plant: h.id.clone(),
                ..Default::default()
            },
            19,
        );
        run(&mut g, 8, |_| false);
        assert!(g.stats.shots > 0 && g.stats.damage > 0., "arma {}", h.id);
        assert_eq!(g.player.ammo, g.player.clip);
        assert_eq!(g.player.hp, g.player.hp_max);
    }
    let mut g = game("treino");
    for (i, z) in data().zombies.iter().enumerate() {
        g.train(i);
        assert_eq!(g.enemies[0].kind, z.id);
        assert_eq!(g.enemies.len(), if z.boss { 1 } else { 3 });
    }
    for h in &data().fighters {
        let mut g = Game::new(
            Config {
                mode: "equipes".into(),
                side: "zombie".into(),
                fighter: h.id.clone(),
                ..Default::default()
            },
            19,
        );
        assert_eq!(g.allies.len(), 3);
        assert_eq!(g.enemies.len(), 4);
        run(&mut g, 20, |_| false);
        assert!(g.stats.shots > 0 && g.stats.damage > 0., "arma {}", h.id);
        assert!(g.allies.iter().all(|z| !z.bot_plant) && g.enemies.iter().all(|z| z.bot_plant));
    }
}

#[test]
fn rotas_e_arenas() {
    for map in &data().maps {
        let g = Game::new(
            Config {
                mode: "escolta".into(),
                map: map.id.clone(),
                ..Default::default()
            },
            19,
        );
        assert_eq!(
            g.mission
                .cart
                .path
                .iter()
                .filter(|p| p.checkpoint.is_some())
                .count(),
            3
        );
        assert!(g.mission.cart.total > 0.);
        let mut prev = g.mission.cart.start;
        for step in &g.mission.cart.path {
            assert!(
                clear_path_body(
                    &g.world.obstacles[..g.world.obstacles.len() - 1],
                    prev,
                    step.pos,
                    1.30,
                    0.,
                    2.15
                ),
                "rota {} {:?} {:?}",
                map.id,
                prev,
                step.pos
            );
            prev = step.pos;
        }
        let g = Game::new(
            Config {
                mode: "dominio".into(),
                map: map.id.clone(),
                ..Default::default()
            },
            19,
        );
        assert_eq!(g.mission.zones.len(), 3);
        assert!(g.mission.zones[0].pos.x <= -27. && g.mission.zones[2].pos.x >= 27.);
        for z in &g.mission.zones {
            assert!(g.world.can_stand(z.pos, 2.7));
        }
    }
}

#[test]
fn colisoes_e_escolhas() {
    let mut g = game("defesa");
    for _ in 0..100 {
        g.step(
            1. / 45.,
            &Input {
                forward: 1.,
                fire: true,
                ..Default::default()
            },
        );
    }
    assert!(g.world.can_stand(g.player.pos, 0.329));
    run(&mut g, 60, |g| g.choices.is_some());
    assert!(g.choices.is_some());
    let saved = g.time;
    g.step(
        0.05,
        &Input {
            fire: true,
            ..Default::default()
        },
    );
    assert_eq!(g.time, saved);
    assert!(!g.choose(10));
    assert!(g.choose(0));
    assert_eq!(g.mission.wave, 2);
}

#[test]
fn arenas_com_interiores_e_objetivos() {
    for map in &data().maps {
        for room in &map.rooms {
            assert!(!room.entries.is_empty(), "{}: {}", map.id, room.name);
            let mut nav = broto_sim::Navigation::with_bounds(map.half);
            let inside = (0..=6)
                .flat_map(|i| {
                    (0..=6).map(move |j| {
                        Vec3::new(
                            room.x + (i as f32 / 6. - 0.5) * room.w * 0.72,
                            0.,
                            room.z + (j as f32 / 6. - 0.5) * room.d * 0.72,
                        )
                    })
                })
                .filter(|&p| map.can_stand(p, 0.41))
                .min_by(|a, b| {
                    dist(*a, Vec3::new(room.x, 0., room.z))
                        .total_cmp(&dist(*b, Vec3::new(room.x, 0., room.z)))
                })
                .expect("interior navegável");
            let mut accessible = 0;
            for &entry in &room.entries {
                let start = point(entry);
                if !map.can_stand(start, 0.41) {
                    continue;
                }
                let path = nav.route(&map.obstacles, start, inside, 0.40);
                if path.last().is_some_and(|&p| dist(p, inside) < 0.05) {
                    let mut from = start;
                    for p in path {
                        assert!(clear_path_body(&map.obstacles, from, p, 0.385, 0., 1.8));
                        from = p;
                    }
                    accessible += 1;
                }
            }
            assert!(
                accessible >= 1,
                "{}: {} sem entrada praticável",
                map.id,
                room.name
            );
        }
        for mode in ["escolta", "dominio"] {
            let mut g = Game::new(
                Config {
                    mode: mode.into(),
                    map: map.id.clone(),
                    ..Default::default()
                },
                19,
            );
            let first_attack = g.mission.cart.attacking;
            let seconds = if mode == "escolta" {
                g.mission.cart.match_budget()
            } else {
                270
            };
            run(&mut g, seconds, |_| false);
            eprintln!(
                "{} {} {:?} {}s {}",
                map.id,
                mode,
                g.over,
                g.time.round(),
                g.status()
            );
            assert!(g.over.is_some(), "{} {}", map.id, mode);
            if mode == "escolta" {
                // Both sides play the objective now. Compare the displayed
                // totals instead of requiring a scripted player to win every map.
                let end = g.over.as_ref().unwrap();
                let c = &g.mission.cart;
                let a = c.first.expect("first attack");
                let b = c.result();
                assert_ne!(c.attacking, first_attack);
                assert!(a.seconds > 0. && b.seconds > 0. && a.meters.max(b.meters) > 0.);
                assert!(a.meters.max(b.meters) <= c.total);
                let rank = |d: broto_sim::Delivery| {
                    if d.complete {
                        1_000_000 - (d.seconds * 100.).round() as i32
                    } else {
                        (d.meters * 10.).round() as i32
                    }
                };
                let ours = if first_attack { a } else { b };
                let theirs = if first_attack { b } else { a };
                assert_eq!(end.won, rank(ours) > rank(theirs));
                assert_eq!(end.draw, rank(ours) == rank(theirs));
            } else {
                assert!(g.mission.friendly + g.mission.hostile >= 150);
            }
        }
    }
}

#[test]
fn equipes_disputam_mesmo_com_jogador_inativo() {
    for mode in ["equipes", "dominio"] {
        for side in ["plant", "zombie"] {
            let mut g = Game::new(
                Config {
                    mode: mode.into(),
                    side: side.into(),
                    ..Default::default()
                },
                49,
            );
            let mut damage = [false; 2];
            let mut seen = [false; 2];
            for _ in 0..45 * 100 {
                if g.over.is_some() {
                    break;
                }
                g.step(1. / 45., &Input::default());
                assert!(g.sheltered(g.player.pos, true));
                assert_eq!(g.player.hp, g.player.hp_max);
                for (i, squad) in [&g.allies, &g.enemies].iter().enumerate() {
                    damage[i] |= squad.iter().any(|z| z.hp < z.hp_max);
                    seen[i] |= squad.iter().any(|z| z.awareness.has_visual);
                }
                g.events.clear();
            }
            eprintln!(
                "inativo {} {} {} × {}",
                mode, side, g.mission.friendly, g.mission.hostile
            );
            assert_eq!(seen, [true; 2]);
            assert_eq!(damage, [true; 2]);
            assert!(g.mission.friendly > 0 && g.mission.hostile > 0);
        }
    }
}

#[test]
fn escolta_aceita_os_dois_lados_com_duas_equipes_de_quatro() {
    for side in ["plant", "zombie"] {
        let g = Game::new(
            Config {
                mode: "escolta".into(),
                side: side.into(),
                ..Default::default()
            },
            39,
        );
        assert!(g.teams);
        assert_eq!(g.undead, side == "zombie");
        assert_eq!(g.allies.len(), 3);
        assert_eq!(g.enemies.len(), 4);
        assert!(g
            .allies
            .iter()
            .all(|z| z.bot_plant != g.undead && z.hero.is_some()));
        assert!(g
            .enemies
            .iter()
            .all(|z| z.bot_plant == g.undead && z.hero.is_some()));
        assert_eq!(g.mission.zones.len(), 3);
    }
}

#[test]
#[ignore = "Uma partida completa com o mesmo piloto nos 12 mapas de cada modo"]
fn medir_cada_mapa_e_modo() {
    use std::collections::{BTreeMap, BTreeSet};
    let mut errors = Vec::new();
    let mut all = BTreeSet::new();
    for mode in &data().modes {
        for (k, map) in data().maps.iter().enumerate() {
            if !data().supports(&mode.id, &map.id) {
                continue;
            }
            let mut g = Game::new(
                Config {
                    mode: mode.id.clone(),
                    map: map.id.clone(),
                    ..Default::default()
                },
                19 + k as u64,
            );
            let mut signals = BTreeMap::<u64, (bool, bool)>::new();
            let mut plants = 0;
            let mut npcs = BTreeMap::<String, [u32; 4]>::new();
            let mut horde_spacing = [[0_u32; 4]; 2];
            let mut moving = false;
            let duration = match mode.id.as_str() {
                "treino" => 18,
                "escolta" => g.mission.cart.match_budget(),
                "defesa" => DEFENSE_WAVES * 120,
                _ => 420,
            };
            script(
                &mut g,
                duration,
                |g| g.mode == "infinito" && g.mission.cleared >= 7,
                |g| {
                    plants += g.events.iter().filter(|e| e.kind == "planted").count();
                    for z in &g.enemies {
                        // Burrowed enemies still act, even while temporarily untargetable.
                        // A self-destruct can coincide with death. Attack and cast timers
                        // freeze on a corpse, so count only the rising edge of each one.
                        let now = (z.attack == 1., z.special == 1.);
                        let old = signals.insert(z.id, now);
                        let (attacking, casting) = old.unwrap_or_default();
                        let attack = now.0 && !attacking;
                        let cast = now.1 && !casting;
                        if z.hp <= 0. && !attack && !cast {
                            continue;
                        }
                        if !npcs.contains_key(&z.kind) {
                            npcs.insert(z.kind.clone(), [0; 4]);
                        }
                        let counts = npcs.get_mut(&z.kind).unwrap();
                        counts[0] += u32::from(old.is_none());
                        counts[1] += u32::from(z.hp > 0.);
                        counts[2] += u32::from(attack);
                        counts[3] += u32::from(cast);
                        // Match the team spacing thresholds. Separate close attackers
                        // from shooters, excluding bosses with mixed attack patterns.
                        if !mode.teams
                            && mode.id != "treino"
                            && z.valid()
                            && !z.d.boss
                            && g.result_left <= 0.
                        {
                            let sample = &mut horde_spacing[usize::from(z.d.shot.is_some())];
                            sample[0] += 1;
                            let mut nearby = 0;
                            let mut close = false;
                            for ally in g.enemies.iter().filter(|a| a.id != z.id && a.valid()) {
                                let gap = dist(ally.pos, z.pos);
                                nearby += usize::from(gap < 4.5);
                                close |= gap < 3.;
                            }
                            sample[1] += u32::from(close);
                            sample[2] += u32::from(nearby >= 2);
                            sample[3] += u32::from(dist(z.pos, g.player.pos) < 3.);
                        }
                        if g.mode == "treino" && g.time > 7. && z.moving > 0.1 {
                            moving = true;
                        }
                    }
                },
            );
            let ok = match mode.id.as_str() {
                "treino" => g.over.is_none() && g.stats.kills > 0 && moving,
                "infinito" => g.mission.cleared >= 7 || g.over.is_some(),
                "defesa" => g.over.is_some() && plants > 0,
                _ => g.over.is_some(),
            };
            if !ok {
                errors.push((map.id.clone(), mode.id.clone(), g.status()));
            }
            if !mode.teams && mode.id != "treino" {
                all.extend(npcs.keys().cloned());
            }
            println!(
                "MODO {}",
                serde_json::json!({
                    "mapa":map.id,"modo":mode.id,"nome":mode.name,"equipe":mode.teams,
                    "ok":ok,"tempo":g.time.round(),"fim":g.over.as_ref().map(|o| &o.reason),
                    "vitoria":g.over.as_ref().map(|o| o.won),"plantios":plants,"ondas":g.mission.cleared,
                    "alvo_movel":moving,"eliminacoes":g.stats.kills,"npcs":npcs,"espaco_horda":horde_spacing
                })
            );
        }
    }
    eprintln!("Tipos de horda em partida: {} {all:?}", all.len());
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn aproximacao_de_cada_tipo_de_horda() {
    // Give short-range enemies time to reach a backpedalling player. An
    // auto-aim pilot kills many before they can ever use their melee attack.
    for def in &data().zombies {
        let mut attacks = 0;
        let mut powers = 0;
        let mut damage = 0;
        let mut first_ranges = Vec::new();
        for (k, map) in data().maps.iter().enumerate() {
            let mut g = Game::new(
                Config {
                    mode: "colheita".into(),
                    map: map.id.clone(),
                    ..Default::default()
                },
                678 + k as u64,
            );
            g.enemies.clear();
            g.mission.spawn_in = 30.;
            let radius = def.radius.max(0.45);
            let height = def.height.max(1.8);
            let (start, dir) = (-19..=19)
                .flat_map(|z| (-27..=27).map(move |x| Vec3::new(x as f32, 0., z as f32)))
                .flat_map(|p| [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z].map(|dir| (p, dir)))
                .find(|&(p, d)| {
                    let end = p + d * 16.;
                    g.world.can_stand_height(p, radius, height)
                        && g.world.can_stand_height(end, radius, height)
                        && clear_path_body(&g.world.obstacles, p, end, radius, 0., height)
                })
                .expect("raia de aproximação");
            g.player.pos = start + dir * 11.;
            g.player.yaw = (-dir.x).atan2(dir.z);
            let i = g.add_enemy(&def.id, start);
            let id = g.enemies[i].id;
            g.enemies[i].angle = dir.x.atan2(dir.z);
            let mut attack = false;
            let mut power = false;
            for t in 0..(45 * 12) {
                if g.over.is_some() {
                    break;
                }
                g.step(
                    1. / 45.,
                    &Input {
                        forward: if t < 45 { -0.65 } else { 0. },
                        ..Default::default()
                    },
                );
                g.events.clear();
                let Some(z) = g.enemies.iter().find(|z| z.id == id) else {
                    break;
                };
                if !attack && z.attack == 1. {
                    first_ranges.push((dist(z.pos, g.player.pos) * 10.).round() as u32);
                }
                attack |= z.attack == 1.;
                power |= z.special == 1.;
                if attack && g.player.hp < g.player.hp_max {
                    break;
                }
            }
            assert!(
                attack && g.player.hp < g.player.hp_max,
                "{} em {} não completou a aproximação",
                def.id,
                map.id
            );
            attacks += u32::from(attack);
            powers += u32::from(power);
            damage += u32::from(g.player.hp < g.player.hp_max);
        }
        println!(
            "RAIA {}",
            serde_json::json!({"id":def.id,"ataques":attacks,"poderes":powers,"dano":damage,"primeiro_ataque_dm":first_ranges})
        );
    }
}

#[test]
#[ignore = "Colheita nos 12 mapas e nas três dificuldades, com o mesmo piloto"]
fn medir_colheita() {
    for difficulty in [1, 0, 2] {
        for (i, map) in data().maps.iter().enumerate() {
            let mut g = Game::new(
                Config {
                    mode: "colheita".into(),
                    map: map.id.clone(),
                    difficulty,
                    ..Default::default()
                },
                19 + i as u64,
            );
            let mut blocked = 0;
            let mut low = g.player.hp_max;
            script(
                &mut g,
                185,
                |_| false,
                |g| {
                    blocked += u32::from(g.mission.blocked);
                    low = low.min(g.player.hp);
                    assert!(g.mission.delivered + g.mission.carry <= 15);
                    assert!(g.mission.carry <= 5);
                },
            );
            let result = g.over.as_ref().expect("a colheita tem limite de tempo");
            assert_eq!(result.won, g.mission.captured == 3);
            eprintln!(
                "COLHEITA {} {} {} {:.1} {} {} {:.1} {:.0} {}",
                difficulty,
                map.id,
                result.won,
                g.time,
                g.stats.kills,
                g.mission.captured,
                blocked as f32 / 45.,
                low,
                g.status()
            );
        }
    }
}
