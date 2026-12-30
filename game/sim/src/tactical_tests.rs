use crate::tactics::*;
use crate::*;

fn wall(x: f32, z: f32, w: f32, d: f32, base: f32, h: f32) -> Obstacle {
    Obstacle {
        shape: 0,
        x,
        z,
        w,
        d,
        base,
        h,
    }
}
fn arena(g: &mut Game, obstacles: Vec<Obstacle>) {
    // Mirror the shortened arena in the objectives and respawn rooms too.
    let bases = g.world.bases.clone().map(|mut rooms| {
        for r in &mut rooms {
            let x = 19. * r.x.signum();
            for p in &mut r.entries {
                p[0] += x - r.x;
            }
            r.x = x;
        }
        rooms
    });
    g.world = Map {
        half: [24.; 2],
        bases,
        id: "teste".into(),
        name: "Arena teste".into(),
        description: String::new(),
        accent: "#fff".into(),
        obstacles,
        walkable: vec![],
        spawns: vec![
            [0., 16.],
            [0., -16.],
            [15., 8.],
            [-15., 8.],
            [15., -8.],
            [-15., -8.],
        ],
        zones: vec![[-10., 10.], [0., 0.], [10., -10.]],
        pickups: vec![[8., 8.]],
        rooms: g.world.rooms.clone(),
    };
    g.nav = Navigation::default();
    for (zone, &pos) in g.mission.zones.iter_mut().zip(&g.world.zones) {
        zone.pos = point(pos);
    }
    g.enemies.clear();
    g.allies.clear();
    g.pickups.clear();
    g.fields.clear();
}
fn training() -> Game {
    Game::new(
        Config {
            mode: "treino".into(),
            ..Default::default()
        },
        7,
    )
}
#[test]
fn flanking_gunner_changes_sides_only_after_a_shared_sighting() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.player.pos = Vec3::ZERO;
    let mut z = bot("arqueiro", false, Vec3::Z * 5.5);
    z.d.range = 13.;
    z.awareness = Awareness {
        has_visual: true,
        last_seen: Some(g.player.pos),
        contact: Some(Target::Player),
        seen_at: g.time,
        ..Default::default()
    };
    let choose = |g: &Game| {
        g.tactical_position(&z, g.player.pos, Tactic::Flank)
            .unwrap()
    };
    let first = choose(&g);
    assert!(first.x.abs() > 2., "{first:?}");
    let mut other = z.clone();
    other.id += 1;
    other.pos = first.normalize() * 5.;
    other.awareness.react_at = g.time + 0.1;
    g.enemies.push(other);
    assert_eq!(choose(&g), first);
    g.time += 0.15;
    assert!(choose(&g).x * first.x < 0., "{first:?} -> {:?}", choose(&g));
    g.enemies[0].awareness.seen_at -= 1.;
    assert_eq!(choose(&g), first);
    g.enemies[0].awareness.seen_at = g.time;
    g.enemies[0].kind = "marujo".into();
    assert_eq!(choose(&g), first);
    g.enemies[0].kind = z.kind.clone();
    g.enemies[0].awareness.has_visual = false;
    assert_eq!(choose(&g), first);
}

#[test]
fn focus_cue_requires_zoom_and_does_not_repeat_while_held() {
    for (hero, expected) in [("abacaxi", 1), ("hortela", 0), ("milho", 0), ("vitoria", 0)] {
        let mut g = Game::new(Config {
            plant: hero.into(),
            mode: "treino".into(),
            ..Default::default()
        }, 7);
        let aim = Input { aim: true, ..Default::default() };
        g.player.reload = 0.5;
        for _ in 0..10 {
            g.move_player(1. / 60., &aim);
        }
        assert!(!g.events.iter().any(|e| e.name == "aim"));
        g.player.reload = 0.;
        for _ in 0..30 {
            g.move_player(1. / 60., &aim);
        }
        assert_eq!(g.events.iter().filter(|e| e.name == "aim").count(), expected, "{hero}");
    }
}

#[test]
fn footsteps_need_ground_travel_and_a_jump_has_one_landing() {
    let mut g = training();
    arena(&mut g, vec![wall(0., -1., 6., 0.5, 0., 4.)]);
    g.player.pos = Vec3::ZERO;
    g.player.yaw = 0.;
    g.player.grounded = true;
    let forward = Input { forward: 1., ..Default::default() };
    for _ in 0..90 {
        g.move_player(1. / 60., &forward);
    }
    assert!(!g.events.iter().any(|e| e.name == "step"));
    g.world.obstacles.clear();
    for _ in 0..60 {
        g.move_player(1. / 60., &forward);
    }
    assert!(g.events.iter().any(|e| e.name == "step"));
    g.events.clear();
    g.move_player(1. / 60., &Input { jump: true, ..Default::default() });
    for _ in 0..70 {
        g.move_player(1. / 60., &Input::default());
    }
    assert_eq!(g.events.iter().filter(|e| e.name == "land").count(), 1);
}

fn teams() -> Game {
    Game::new(
        Config {
            mode: "equipes".into(),
            ..Default::default()
        },
        13,
    )
}
fn bot(kind: &str, ally: bool, pos: Vec3) -> Enemy {
    let roster = if ally {
        &data().plants
    } else {
        &data().fighters
    };
    let hero = roster.iter().find(|h| h.id == kind).unwrap();
    Enemy {
        id: if ally { 21 } else { 22 },
        kind: kind.into(),
        ally,
        bot_plant: ally,
        hero: Some(hero),
        pos,
        d: EnemyDef {
            height: 1.9,
            radius: 0.48,
            range: 18.,
            speed: hero.speed,
            damage: 16.,
            hp: hero.hp,
            ..Default::default()
        },
        hp: hero.hp,
        hp_max: hero.hp,
        cadence: 0.4,
        scale: 1.,
        ability: 0.,
        damage_at: -100.,
        ..Default::default()
    }
}

#[test]
fn milho_surge_commits_to_one_telegraphed_burst_without_spending_q() {
    let mut g = teams();
    arena(&mut g, vec![wall(0., -1.6, 5., 0.3, 0., 3.)]);
    g.hero = data().plants.iter().find(|h| h.id == "milho").unwrap();
    g.player.pos = Vec3::ZERO;
    g.player.grounded = true;
    g.enemies.push(bot("marujo", false, Vec3::X * 2.));
    g.enemies.push(bot("marujo", false, Vec3::NEG_Z * 3.));
    g.allies.push(bot("abacaxi", true, Vec3::Z * 2.));
    let original = g.enemies[0].hp;
    let blocked = g.enemies[1].hp;
    let ally = g.allies[0].hp;
    g.player.surge.charge = 100.;
    g.player_surge();
    assert_eq!(g.player.pop_prepare, MILHO_PREPARE);
    g.move_player(
        0.12,
        &Input {
            forward: 1.,
            ..Default::default()
        },
    );
    assert_eq!(g.player.pos, Vec3::ZERO);
    g.events.clear();
    g.tick_player_pop(0.5);
    assert_eq!(g.enemies[0].hp, original);
    g.tick_player_pop(MILHO_PREPARE - 0.5);
    assert!(g.enemies[0].hp < original);
    assert_eq!(g.enemies[1].hp, blocked);
    assert_eq!(g.allies[0].hp, ally);
    assert_eq!(g.player.pop_prepare, 0.);
    assert!(g.player.bonus_time > 0. && g.player.power_cd == 0.);
    assert_eq!(g.player.ammo, g.player.clip);
    g.tick_player_pop(1.);
    assert_eq!(g.events.iter().filter(|e| e.kind == "explosion").count(), 1);

    g.player.power_cd = 0.;
    g.use_power();
    let hp = g.enemies[0].hp;
    g.move_player(0.05, &Input {
        sprint: true,
        ..Default::default()
    });
    assert_eq!(g.player.pos, Vec3::ZERO);
    assert_eq!(g.player.pop_prepare, 0.);
    assert!(g.player.stance.active());
    assert!(g.player.power_cd > 0.);
    g.tick_player_pop(1.);
    assert_eq!(g.enemies[0].hp, hp);
}

#[test]
fn chord_hits_both_flanks_but_not_cover_friends_or_the_rear() {
    for shooter in [Target::Player, Target::Ally(0)] {
        let mut g = teams();
        arena(&mut g, vec![wall(0., -4., 0.7, 0.4, 0., 3.)]);
        g.player.pos = Vec3::ZERO;
        g.player.spawn_protection = 0.;
        g.allies.push(bot("coco", true, Vec3::ZERO));
        g.allies.push(bot("bambu", true, Vec3::new(0.8, 0., -3.)));
        let friend = g.allies[1].hp;
        for (i, (x, z)) in [
            (-1.7, -6.),
            (1.7, -6.),
            (0., -7.),
            (3.9, -6.),
            (1., 3.),
            (5., -19.),
        ]
        .into_iter()
        .enumerate()
        {
            let mut enemy = bot("marujo", false, Vec3::new(x, 0., z));
            enemy.id += i as u64;
            g.enemies.push(enemy);
        }
        for beat in 1..=3 {
            g.chord(shooter, Vec3::Y, Vec3::NEG_Z, 10., beat == 3);
            for (i, z) in g.enemies.iter().enumerate() {
                let hit = i < 2;
                let expected = if hit { 10. * beat as f32 } else { 0. };
                assert!(
                    (z.hp_max - z.hp - expected).abs() < 0.001,
                    "target {i}, beat {beat}"
                );
                assert_eq!(z.impulse.moving(), hit && beat == 3);
            }
            assert_eq!(g.allies[1].hp, friend);
        }
        assert_eq!(g.events.iter().filter(|e| e.style == "chord").count(), 3);
    }
}

#[test]
fn roqueiro_can_end_the_rhythm_to_heal_only_visible_teammates() {
    let mut g = teams();
    arena(&mut g, vec![wall(0., -1.6, 5., 0.3, 0., 3.)]);
    g.hero = data().fighters.iter().find(|h| h.id == "roqueiro").unwrap();
    g.player.pos = Vec3::ZERO;
    g.player.hp -= 30.;
    g.allies.push(bot("abacaxi", true, Vec3::Z * 3.));
    g.allies.push(bot("pimenta", true, Vec3::NEG_Z * 3.));
    g.enemies.push(bot("marujo", false, Vec3::X * 2.));
    for a in g.allies.iter_mut().chain(&mut g.enemies) {
        a.hp -= 40.;
    }
    let self_hp = g.player.hp;
    let a_hp = g.allies[0].hp;
    let hidden_hp = g.allies[1].hp;
    let rival_hp = g.enemies[0].hp;
    g.use_power();
    assert_eq!(g.allies[0].hp, a_hp);
    assert_eq!(g.player.team_boost, 6.5);
    assert_eq!(g.allies[0].speed_up, 6.5);
    assert_eq!(g.allies[1].speed_up, 0.);
    assert_eq!(g.enemies[0].speed_up, 0.);
    assert_eq!(g.repeat_name(), Some("Curar"));
    g.repeat_power();
    assert_eq!(g.repeat_name(), None);
    assert_eq!(g.player.hp, self_hp + 24.);
    assert_eq!(g.allies[0].hp, a_hp + 24.);
    assert_eq!(g.allies[1].hp, hidden_hp);
    assert_eq!(g.enemies[0].hp, rival_hp);
    assert_eq!(g.player.team_boost, 0.);
    assert_eq!(g.allies[0].speed_up, 0.);
    assert!(g.player.power_cd > 0.);

    assert_eq!(g.player.bonus_time, 0.);
}
#[test]
fn reaction_absorbed_damage_and_front_line_decisions_are_side_independent() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.time = 8.;
    let mut defender = bot("vitoria", true, Vec3::ZERO);
    defender.hp = defender.hp_max * 0.62;
    defender.shield = 15.;
    defender.shield_time = 4.;
    g.allies.push(defender.clone());
    defender.ally = false;
    defender.id += 1;
    g.enemies.push(defender);
    for who in [Target::Ally(0), Target::Enemy(0)] {
        let hostile = !g.bot(who).ally;
        g.bot_damage(who, 12., Vec3::Z, hostile);
        assert!(!g.bot(who).evading(g.time), "impacto absorvido {who:?}");
        g.bot_damage(who, 6., Vec3::Z, hostile);
        assert!(
            !g.bot(who).evading(g.time),
            "defensora ainda saudável {who:?}"
        );
        g.bot_damage(who, 35., Vec3::Z, hostile);
        assert!(g.bot(who).evading(g.time));
    }
}

#[test]
fn reaction_shielded_flankers_keep_their_plan_on_both_teams() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.time = 10.;
    g.allies.push(bot("pimenta", true, Vec3::ZERO));
    g.enemies.push(bot("bomba", false, Vec3::Z * 10.));
    for who in [Target::Ally(0), Target::Enemy(0)] {
        let z = g.bot_mut(who);
        z.hp = z.hp_max * 0.65;
        z.shield = 15.;
        let hostile = !z.ally;
        // Both sides take the same effective hits. Only the second breaks the shield.
        let hit = if hostile { 12. } else { 12. / g.d.damage };
        g.bot_damage(who, hit, Vec3::Z, hostile);
        assert!((g.bot(who).shield - 3.).abs() < 0.001);
        assert!(!g.bot(who).evading(g.time));
        g.bot_damage(who, hit, Vec3::Z, hostile);
        assert_eq!(g.bot(who).shield, 0.);
        assert!(g.bot(who).evading(g.time));
    }
}

#[test]
fn roofs_are_solid_above_open_interiors() {
    let boxes = [
        wall(0., 0., 8., 8., 3.6, 4.1),
        wall(-4., 0., 0.3, 8., 0., 3.6),
        wall(4., 0., 0.3, 8., 0., 3.6),
        wall(0., 4., 8., 0.3, 0., 3.6),
    ];
    let p = Vec3::new(0., 0., -7.);
    assert!(clear_path(&boxes, p, Vec3::ZERO, 0.5, 0.));
    assert!(can_stand(&boxes, Vec3::ZERO, 0.5));
    assert_eq!(floor_height(&boxes, Vec3::ZERO, 0.5), 0.);
    assert_eq!(
        floor_height_from(&boxes, Vec3::new(0., 4.05, 0.), 0.5, 4.3),
        4.1
    );
    assert!((ceiling_height(&boxes, Vec3::ZERO, 0.5, 1.8, 0.) - 1.8).abs() < 0.001);
    let eye = Vec3::Y * 1.5;
    assert!((wall_distance(&boxes, eye, Vec3::Y, 20., 0.) - 2.1).abs() < 0.001);
    assert!(visible_segment(&boxes, eye, Vec3::new(0., 1.5, -7.), 0.));
    assert!(!visible_segment(&boxes, eye, Vec3::new(0., 1.5, 7.), 0.));
    assert!(!visible_segment(&boxes, eye, Vec3::new(0., 6., 0.), 0.));
    let mut nav = Navigation::default();
    let route = nav.route(&boxes, p, Vec3::ZERO, 0.4);
    assert_eq!(route, vec![Vec3::ZERO]);
    let mut actor = p;
    move_body(&boxes, &mut actor, Vec3::Z * 7., 0.4, 0.);
    assert!(dist(actor, Vec3::ZERO) < 0.01);
}

#[test]
fn visual_contact_does_not_see_behind_or_through_walls() {
    let mut g = training();
    arena(&mut g, vec![wall(0., 4., 5., 0.6, 0., 3.4)]);
    g.player.pos = Vec3::new(0., 0., 8.);
    let observer = bot("abacaxi", true, Vec3::ZERO);
    assert!(in_view(Vec3::ZERO, 0., g.player.pos, 20.));
    assert!(!g.sees(&observer, Target::Player, 20.));
    g.player.pos = Vec3::new(0., 0., -8.);
    assert!(!g.sees(&observer, Target::Player, 20.));
    g.player.pos = Vec3::new(8., 0., 10.);
    assert!(g.sees(&observer, Target::Player, 20.));
    let attention = g.perceive(&observer, &[Target::Player], 20.);
    assert_eq!(attention.last_seen, Some(g.player.pos));
    assert!(attention.has_visual && attention.react_at > g.time);
}

#[test]
fn low_cover_exposes_only_the_head_and_requires_a_clear_muzzle() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.player.pos = Vec3::Z * 10.;
    let observer = bot("cuspidor", false, Vec3::ZERO);
    let foe = Target::Player;
    assert!(g.sees(&observer, foe, 20.));
    let aim = |g: &Game| g.team_firing_point(&observer, observer.pos, foe);
    assert_eq!(aim(&g), Some(g.target_body(foe)));

    g.world.obstacles.push(wall(0., 8., 2., 0.4, 0., 1.35));
    assert!(!line_of_sight(
        &g.world.obstacles,
        Game::observer_eye(&observer),
        g.target_body(foe)
    ));
    assert!(g.perceive(&observer, &[foe], 20.).has_visual);
    assert_eq!(aim(&g), Some(g.eye()));

    g.world.obstacles[0].h = 3.;
    assert!(!g.sees(&observer, foe, 20.));
    assert!(aim(&g).is_none());
}

#[test]
fn low_cover_cones_hit_one_exposed_part_per_victim_for_humans() {
    for kind in ["pimenta", "roqueiro"] {
        let mut g = teams();
        arena(&mut g, vec![wall(0., -8., 3., 0.4, 0., 1.35)]);
        g.hero = data()
            .plants
            .iter()
            .chain(&data().fighters)
            .find(|h| h.id == kind)
            .unwrap();
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        g.enemies.push(bot("marujo", false, Vec3::NEG_Z * 10.));
        let hp = g.enemies[0].hp;
        assert!(!g.between(g.eye(), g.enemies[0].center()));
        g.shoot();
        assert!(g.enemies[0].hp < hp, "{kind} missed an exposed target");
        g.world.obstacles[0].h = 3.;
        let hp = g.enemies[0].hp;
        g.shoot();
        assert_eq!(g.enemies[0].hp, hp);
    }
}

#[test]
fn low_cover_near_the_gunner_prompts_a_reachable_firing_position() {
    let mut g = teams();
    arena(&mut g, vec![wall(0., 2., 1.5, 0.4, 0., 1.48)]);
    g.time = 10.;
    g.player.pos = Vec3::Z * 10.;
    let mut gunner = bot("cuspidor", false, Vec3::ZERO);
    let foe = Target::Player;
    gunner.awareness = g.perceive(&gunner, &[foe], 20.);
    assert!(gunner.awareness.has_visual);
    g.time = gunner.awareness.react_at;
    assert!(g.team_firing_point(&gunner, gunner.pos, foe).is_none());
    let (order, flank) = g
        .combat_spacing(&gunner, &gunner.awareness, Some(foe))
        .unwrap();
    assert_eq!(order, Tactic::Flank);
    assert!(g
        .world
        .walk_segment(gunner.pos, flank, gunner.d.radius, gunner.d.height));
    assert!(g.team_firing_point(&gunner, flank, foe).is_some());
}

#[test]
fn eye_contact_respects_both_bots_heights_and_elevation() {
    let mut g = teams();
    arena(&mut g, vec![wall(0., 8., 2., 0.4, 0., 1.43)]);
    let mut observer = bot("marujo", false, Vec3::ZERO);
    g.allies.push(bot("abacaxi", true, Vec3::Z * 10.));
    assert!(g.sees(&observer, Target::Ally(0), 20.));
    g.allies[0].d.height = 1.45;
    assert!(!g.sees(&observer, Target::Ally(0), 20.));
    g.allies[0].pos.y = 0.4;
    assert!(g.sees(&observer, Target::Ally(0), 20.));
    observer.d.height = 1.1;
    assert!(!g.sees(&observer, Target::Ally(0), 20.));
}

#[test]
fn hearing_estimates_old_location_and_expires_without_visual_tracking() {
    let mut g = training();
    arena(&mut g, vec![wall(0., 4., 6., 0.6, 0., 4.)]);
    let mut observer = bot("marujo", false, Vec3::ZERO);
    g.player.pos = Vec3::new(0., 0., 8.);
    g.noise(g.player.pos, 23., true);
    observer.awareness = g.perceive(&observer, &[Target::Player], 24.);
    assert!(!observer.awareness.has_visual);
    let sound = observer.awareness.last_heard.unwrap();
    assert!(dist(sound, g.player.pos) > 0.05 && dist(sound, g.player.pos) < 5.);
    g.player.pos = Vec3::new(0., 0., 14.);
    g.time += 1.;
    observer.awareness = g.perceive(&observer, &[Target::Player], 24.);
    assert_eq!(observer.awareness.memory(g.time), Some(sound));
    assert!(!observer.awareness.has_visual);
    g.time += 6.;
    g.expire_noise();
    observer.awareness = g.perceive(&observer, &[Target::Player], 24.);
    assert_eq!(observer.awareness.memory(g.time), None);
}

#[test]
fn cover_breaks_line_of_fire_and_spawns_avoid_enemy_view() {
    let mut g = teams();
    arena(&mut g, vec![wall(0., 2., 4., 0.5, 0., 3.)]);
    g.player.pos = Vec3::new(0., 0., -7.);
    g.player.yaw = std::f32::consts::PI;
    let observer = bot("marujo", false, Vec3::new(3., 0., 0.));
    let cover = g
        .tactical_position(&observer, g.player.pos, Tactic::Cover)
        .unwrap();
    assert!(g.world.can_stand(cover, observer.d.radius));
    assert!(!visible_segment(
        &g.world.obstacles,
        g.eye(),
        cover + Vec3::Y,
        0.01
    ));
    let safe = Vec3::new(0., 0., 8.);
    let visible = Vec3::new(5., 0., 7.);
    assert!(g.spawn_penalty(safe, false, 0.5, 1.8) < g.spawn_penalty(visible, false, 0.5, 1.8));
    let prior = g.spawn_penalty(safe, false, 0.5, 1.8);
    g.remember_spawn(safe, false);
    assert!(g.spawn_penalty(safe, false, 0.5, 1.8) > prior);
}

#[test]
fn npc_heals_and_uses_field_against_correct_side() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.player.pos = Vec3::new(0., 0., -2.);
    g.player.hp = 45.;
    g.allies.push(bot("lavanda", true, Vec3::ZERO));
    g.allies[0].hp = 40.;
    g.enemies.push(bot("marujo", false, Vec3::new(0., 0., 5.)));
    let hostile_hp = g.enemies[0].hp;
    g.maybe_bot_power(Target::Ally(0));
    assert_eq!(g.orchard.buds.len(), 3);
    assert!(g.allies[0].ability > 5.);
    assert!(g.orchard.buds.iter().all(|b| b.friendly && b.owner == g.allies[0].id));
    g.player.pos = g.orchard.buds[0].pos;
    g.allies[0].pos = g.orchard.buds[2].pos;
    for _ in 0..54 { g.tick_orchard(1. / 45.); }
    assert!(g.allies[0].hp > 40. && g.player.hp > 45.);
    assert_eq!(g.enemies[0].hp, hostile_hp);
    g.allies[0] = bot("bananeira", true, Vec3::ZERO);
    g.enemies[0].pos = Vec3::Z * 2.;
    let owner = g.allies[0].id;
    g.field("peel", Vec3::Z, 4.6, 5.4, "#f8d85a", 13., owner);
    g.fields.last_mut().unwrap().bot_side = Some(true);
    let ally_hp = g.allies[0].hp;
    g.update_bot_fields(0.4);
    assert!(g.enemies[0].hp < hostile_hp);
    assert!(g.allies[0].hp >= ally_hp);
}

#[test]
fn hostile_npc_cannot_shoot_through_wall() {
    let mut g = teams();
    arena(&mut g, vec![wall(0., 0., 40., 1., 0., 5.)]);
    g.player.pos = Vec3::new(0., 0., -5.);
    let mut hostile = bot("marujo", false, Vec3::new(0., 0., 5.));
    hostile.angle = std::f32::consts::PI;
    hostile.ability = 999.;
    g.enemies.push(hostile);
    let health = g.player.hp;
    for _ in 0..180 {
        g.step(1. / 45., &Input::default());
    }
    assert_eq!(g.player.hp, health);
    assert!(g.enemies[0].awareness.last_seen.is_none());
}

#[test]
fn protected_respawn_cancels_on_attack() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.player.pos = Vec3::new(0., 0., -3.);
    let mut hostile = bot("marujo", false, Vec3::new(0., 0., 6.));
    hostile.spawn_protection = 1.5;
    g.enemies.push(hostile);
    let hp = g.enemies[0].hp;
    assert_eq!(g.hit(0, 40., false, "gun"), 0.);
    assert_eq!(g.enemies[0].hp, hp);
    g.player.spawn_protection = 1.6;
    g.step(
        1. / 45.,
        &Input {
            fire: true,
            ..Default::default()
        },
    );
    assert_eq!(g.player.spawn_protection, 0.);
}

#[test]
fn pickup_clock_keeps_running_even_when_the_player_is_down() {
    for down in [0., 1.5, f32::INFINITY] {
        let mut g = teams();
        arena(&mut g, vec![]);
        let pos = Vec3::new(8., 0., 8.);
        g.player.pos = Vec3::ZERO;
        g.player.down = down;
        g.pickups.push(Pickup {
            id: 31,
            pos,
            cool: 0.,
        });
        let mut ally = bot("abacaxi", true, pos);
        ally.hp = 16.;
        g.allies.push(ally);
        g.bot_pickup(Target::Ally(0));
        assert_eq!(g.allies[0].hp, 58.);
        g.allies.clear();
        for _ in 0..23 * 45 {
            g.step(1. / 45., &Input::default());
        }
        assert!(
            (g.pickups[0].cool - 1.).abs() < 0.01,
            "down={down}, restam {}s",
            g.pickups[0].cool
        );
        for _ in 0..46 {
            g.step(1. / 45., &Input::default());
        }
        assert_eq!(g.pickups[0].cool, 0.);
        let mut enemy = bot("marujo", false, pos);
        enemy.hp = 20.;
        g.enemies.push(enemy);
        g.bot_pickup(Target::Enemy(0));
        assert_eq!(g.enemies[0].hp, 62.);
    }
}

#[test]
fn terrace_keeps_health_kits_on_their_floor_for_both_sides() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.pickups.push(Pickup::default());
    let mut z = bot("marujo", false, Vec3::ZERO);
    z.hp = 20.;
    g.enemies.push(z);
    g.player.hp = 20.;
    for pos in [Vec3::new(0.8, 3.25, 0.), Vec3::X * 1.2] {
        if pos.y == 0. {
            g.world.obstacles.push(wall(0.6, 0., 0.15, 2., 0., 2.));
        }
        g.enemies[0].pos = pos;
        g.player.pos = pos;
        g.collect_pickups();
        g.bot_pickup(Target::Enemy(0));
        assert_eq!(g.player.hp, 20.);
        assert_eq!(g.enemies[0].hp, 20.);
        assert_eq!(g.pickups[0].cool, 0.);
    }
    g.world.obstacles.clear();
    g.collect_pickups();
    assert!(g.player.hp > 20.);
    g.pickups[0].cool = 0.;
    g.bot_pickup(Target::Enemy(0));
    assert!(g.enemies[0].hp > 20.);
}

#[test]
fn terrace_clues_are_only_reached_on_the_correct_floor() {
    let clue = Vec3::Y * 3.25;
    let mut memory = Awareness {
        last_seen: Some(clue),
        last_heard: Some(clue),
        seen_at: 0.,
        heard_at: 0.,
        ..Default::default()
    };
    memory.forget_reached(Vec3::X, 1.);
    assert_eq!(memory.last_seen, Some(clue));
    assert_eq!(memory.last_heard, Some(clue));
    memory.forget_reached(clue + Vec3::X, 1.1);
    assert!(memory.last_seen.is_none() && memory.last_heard.is_none());
}

#[test]
fn injured_npc_retreats_to_cover_and_uses_health_pickup() {
    let mut g = teams();
    arena(&mut g, vec![wall(0., 2., 4., 0.5, 0., 3.0)]);
    g.player.pos = Vec3::new(20., 0., 20.);
    let start = Vec3::new(3., 0., 0.);
    let foe = Vec3::new(0., 0., -7.);
    let pickup = Vec3::new(0., 0., 6.);
    let mut injured = bot("abacaxi", true, start);
    injured.hp = 24.;
    injured.angle = (foe.x - start.x).atan2(foe.z - start.z);
    injured.damage_at = 0.;
    injured.ability = 999.;
    let mut opponent = bot("marujo", false, foe);
    opponent.frozen = 999.;
    opponent.ability = 999.;
    g.allies.push(injured);
    g.enemies.push(opponent);
    g.pickups.push(Pickup {
        id: 17,
        pos: pickup,
        cool: 0.,
    });
    let mut retreated = false;
    let mut reached_cover = false;
    for _ in 0..45 * 7 {
        g.step(1. / 45., &Input::default());
        let bot = &g.allies[0];
        retreated |= bot.tactic == Tactic::Retreat;
        reached_cover |= !visible_segment(
            &g.world.obstacles,
            g.enemies[0].center(),
            bot.center(),
            0.015,
        ) && dist(bot.pos, start) > 2.;
        if g.pickups[0].cool > 0. {
            break;
        }
    }
    assert!(retreated, "bot não escolheu recuar");
    assert!(reached_cover, "bot não chegou à cobertura");
    assert!(g.pickups[0].cool > 0., "bot não recolheu cura");
    assert!(
        g.allies[0].hp >= 64.,
        "a vida deve refletir o efeito da cura"
    );
}

#[test]
fn every_npc_hero_uses_a_situational_power() {
    for (friendly, roster) in [(true, &data().plants), (false, &data().fighters)] {
        for hero in roster {
            let mut g = teams();
            arena(&mut g, vec![]);
            let target = if friendly {
                Target::Ally(0)
            } else {
                Target::Enemy(0)
            };
            let mut main = bot(&hero.id, friendly, Vec3::ZERO);
            main.id = 31;
            main.hp = main.hp_max * 0.45;
            main.angle = 0.;
            main.tactic = if hero.id == "pimenta" { Tactic::Retreat } else { Tactic::Defend };
            let mut teammate = bot(
                if friendly { "cacau" } else { "marujo" },
                friendly,
                Vec3::new(-1.5, 0., 0.5),
            );
            teammate.id = 32;
            teammate.hp = teammate.hp_max * 0.35;
            let mut foe1 = bot(
                if friendly { "cuspidor" } else { "pimenta" },
                !friendly,
                Vec3::new(0., 0., 4.5),
            );
            foe1.id = 41;
            let mut foe2 = bot(
                if friendly { "marujo" } else { "bambu" },
                !friendly,
                Vec3::new(1.5, 0., 5.9),
            );
            foe2.id = 42;
            if friendly {
                g.allies = vec![main, teammate];
                g.enemies = vec![foe1, foe2];
                g.player.pos = Vec3::new(-1., 0., -2.);
            } else {
                g.enemies = vec![main, teammate];
                g.allies = vec![foe1, foe2];
                g.player.pos = Vec3::new(0., 0., 6.2);
            }
            let foes = if friendly {
                vec![Target::Enemy(0), Target::Enemy(1)]
            } else {
                vec![Target::Ally(0), Target::Ally(1), Target::Player]
            };
            if hero.id == "maquinista" {
                // A rifle is a waste of the cooldown at point-blank range.
                g.player.pos.z = 12.;
                for z in &mut g.allies {
                    z.pos.z += 6.;
                }
            }
            let awareness = g.perceive(g.bot(target), &foes, 24.);
            assert!(awareness.has_visual);
            g.bot_mut(target).awareness = awareness;
            g.time = 1.;
            let before = g.events.len();
            g.maybe_bot_power(target);
            assert!(
                g.bot(target).special > 0. && g.bot(target).ability >= hero.cool * 0.85,
                "poder não ativado: {}",
                hero.id
            );
            assert!(g.events.len() > before, "sem efeito visual: {}", hero.id);
            let actor = g.bot(target);
            let changed = if hero.id == "milho" {
                actor.stance.active() && actor.stance.left == SENTRY_SECONDS
            } else if hero.id == "vitoria" {
                g.artifacts.whirlpools.iter().any(|w| w.owner == actor.id && w.friendly == friendly)
            } else if let Some(kind) = DefenseKind::for_hero(&hero.id) {
                g.defenses.iter().any(|d| {
                    d.kind == kind
                        && d.owner == actor.id
                        && d.friendly == friendly
                        && d.hp == kind.health()
                })
            } else {
                actor.shield > 0.
                    || g.orchard.embers.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.orchard.mint.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.orchard.crowns.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.orchard.guards.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.orchard.buds.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.vanguard.hives.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.vanguard.rushes.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.vanguard.waves.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.vanguard.rhythms.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.vanguard.sludges.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.artifacts.wires.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.artifacts.ghosts.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || g.artifacts.shields.iter().any(|entry| entry.owner == actor.id && entry.friendly == friendly)
                    || actor.form == 1
                    || actor.bonus_time > 0.
                    || actor.pop_prepare > 0.
                    || actor.tow_target.is_some()
                    || actor.speed_up > 0.
                    || actor.hp > actor.hp_max * 0.45
                    || g.fields.iter().any(|f| f.bot_side == Some(friendly))
                    || g.defenses.iter().any(|d| {
                        d.kind == DefenseKind::Icebud
                            && d.owner == actor.id
                            && d.friendly == friendly
                    })
                    || g.allies.iter().chain(&g.enemies).any(|b| {
                        (b.ally != friendly && b.hp < b.hp_max)
                            || (b.id == 32 && b.hp > b.hp_max * 0.35)
                            || b.shield > 0.
                            || b.slow > 0.
                            || b.frozen > 0.
                            || b.speed_up > 0.
                    })
            };
            assert!(changed, "poder não alterou estado: {}", hero.id);
        }
    }
}
#[test]
fn pitaya_breaks_pursuit_without_feeding_sound_or_aim() {
    for mode in ["infinito", "equipes", "treino"] {
        let mut g = Game::new(
            Config {
                mode: mode.into(),
                plant: "pitaya".into(),
                ..Default::default()
            },
            19,
        );
        arena(&mut g, vec![]);
        g.time = 8.;
        g.player.pos = Vec3::Z * 5.;
        g.player.grounded = true;
        if g.teams {
            g.enemies.push(bot("marujo", false, Vec3::ZERO));
        } else {
            g.add_enemy("marujo", Vec3::ZERO);
        }
        g.enemies[0].angle = 0.;
        g.enemies[0].ability = 30.;
        let state = g.perceive(&g.enemies[0], &[Target::Player], 28.);
        assert!(state.has_visual);
        let z = &mut g.enemies[0];
        z.awareness = state;
        z.tactic = Tactic::Attack;
        z.target = Some(Target::Player);
        z.shot_target = Some(Target::Player);
        z.last_aim = g.player.pos;
        z.wind = 0.17;
        z.plan = Some(g.player.pos);
        let old = g.player.pos;
        g.use_power();
        assert!(g.hidden());
        for i in 0..55 {
            let controls = Input {
                side: if i < 38 { 1. } else { -1. },
                sprint: true,
                jump: i == 23,
                dash: i == 14,
                fire: false,
                ..Default::default()
            };
            g.update_player(1. / 45., &controls);
            g.time += 1. / 45.;
            if g.teams {
                g.update_teams(1. / 45.)
            } else {
                g.update_enemies(1. / 45.)
            }
            assert!(g.hidden());
            let z = &g.enemies[0];
            assert!(!z.awareness.has_visual, "{mode} perdeu contato tarde");
            assert_ne!(z.target, Some(Target::Player), "{mode}");
            assert!(z.awareness.last_seen.is_none_or(|v| v == old));
            assert!(
                z.awareness.last_heard.is_none_or(|v| dist(v, old) < 1.65),
                "{mode} som móvel revelado"
            );
            if mode == "treino" {
                assert_eq!(z.angle, 0.);
            }
        }
        assert!(
            g.noises.iter().all(|n| !n.friendly || n.pos == old),
            "{mode} passos, tiro ou impulso revelaram a Pitaya"
        );
        assert_eq!(g.player.hp, g.player.hp_max);
        g.update_player(1. / 45., &Input { fire: true, ..Default::default() });
        assert!(!g.hidden(), "o corte deve revelar Taya em {mode}");
        g.player.pos = g.enemies[0].pos + Vec3::Z * 6.;
        g.enemies[0].angle = 0.;
        assert!(g.sees(&g.enemies[0], Target::Player, 28.));
    }
}

fn horde_lane(obstacles: Vec<Obstacle>) -> Game {
    // Mobile training targets make tactical retreats, while the two wave
    // modes deliberately keep their pressure even at low health.
    let mut g = training();
    g.mission.moving = true;
    arena(&mut g, obstacles);
    g.core.pos = Vec3::ZERO;
    g.time = 8.;
    g.player.pos = Vec3::Z * 8.;
    g.mission.spawn_in = 900.;
    g.events.clear();
    g
}
fn alert(g: &mut Game, kind: &str, pos: Vec3) -> usize {
    let i = g.add_enemy(kind, pos);
    g.enemies[i].angle = 0.;
    let mut state = g.perceive(&g.enemies[i], &[Target::Player], 25.);
    state.react_at = 0.;
    let z = &mut g.enemies[i];
    z.awareness = state;
    z.phase = 0.;
    z.tactic = Tactic::Attack;
    z.plan = Some(g.player.pos);
    z.repath = 0.4;
    z.ability = 10.;
    z.cd = 0.;
    i
}
#[test]
fn mobility_low_hp_interrupts_planning_and_fires_on_the_move() {
    let mut g = horde_lane(vec![]);
    let i = alert(&mut g, "cuspidor", Vec3::ZERO);
    g.step(1. / 60., &Input::default());
    assert!(g.enemies[i].wind > 0.);
    g.hit(i, 51., false, "gun");
    let before = g.enemies[i].pos;
    g.step(1. / 60., &Input::default());
    let z = &g.enemies[i];
    assert!(matches!(z.tactic, Tactic::Cover | Tactic::Retreat));
    assert!(
        dist(z.pos, before) > 0.005,
        "ficou parado até a próxima decisão"
    );
    let mut moving_shot = false;
    for _ in 0..55 {
        let before = g.enemies[i].pos;
        let shots = g.bullets.len();
        g.step(1. / 60., &Input::default());
        if g.bullets.len() > shots {
            moving_shot = dist(g.enemies[i].pos, before) > 0.001;
        }
    }
    assert!(moving_shot, "atirador travou no disparo");
}
#[test]
fn mobility_retreat_uses_solid_cover_for_melee_and_shooters() {
    for kind in ["marujo", "cuspidor", "sprinter", "arqueiro"] {
        let mut g = horde_lane(vec![wall(2.7, 2.1, 2.6, 1.1, 0., 2.65)]);
        let i = alert(&mut g, kind, Vec3::ZERO);
        g.hit(i, g.enemies[i].hp_max * 0.72, false, "gun");
        let mut concealed = false;
        // Allow the same travel distance to the fixed wall at the new pace.
        for _ in 0..(76. / movement::WALK_PACE).ceil() as usize {
            g.step(1. / 60., &Input::default());
            let z = &g.enemies[i];
            concealed |= !visible_segment(&g.world.obstacles, g.eye(), z.center(), 0.01);
        }
        assert!(concealed, "{kind} não chegou atrás da cobertura");
    }
}
#[test]
fn mobility_yields_a_crossing_jump_then_tries_again_without_a_cooldown() {
    let mut g = horde_lane(vec![]);
    let step = 1. / 45.;
    let speed = 6.;
    let x = alert(&mut g, "sprinter", Vec3::NEG_X * 1.65);
    let z = alert(&mut g, "sprinter", Vec3::NEG_Z * 1.65);
    for (i, dir) in [(x, Vec3::X), (z, Vec3::Z)] {
        let a = &mut g.enemies[i];
        a.angle = dir.x.atan2(dir.z);
        a.plan = Some(a.pos + dir * 5.);
        a.tactic = Tactic::Retreat;
        a.motion.evade_until = g.time + 1.;
        a.velocity = dir * speed;
    }
    let advance = |game: &mut Game, i, dir: Vec3| {
        game.travel(Target::Enemy(i), dir * speed, speed, true, step);
    };
    advance(&mut g, x, Vec3::X);
    advance(&mut g, z, Vec3::Z);
    assert!(g.enemies[x].motion.jump.is_some());
    assert!(g.enemies[z].motion.jump.is_none());
    assert!(
        g.enemies[z].pos.z > -1.65,
        "the second runner must keep moving"
    );

    // The paths still intersect on the map, but the first runner has
    // already crossed the intersection when the second can get there.
    for _ in 0..12 {
        advance(&mut g, x, Vec3::X);
    }
    advance(&mut g, z, Vec3::Z);
    assert!(g.enemies[x].motion.jump.is_some());
    assert!(g.enemies[z].motion.jump.is_some());
}
#[test]
fn mobility_evasive_jump_requires_turn_and_respects_takeoff_speed() {
    let mut g = horde_lane(vec![]);
    let i = alert(&mut g, "sprinter", Vec3::ZERO);
    let who = Target::Enemy(i);
    let away = -Vec3::Z;
    let z = &mut g.enemies[i];
    z.plan = Some(away * 5.);
    z.tactic = Tactic::Retreat;
    z.motion.evade_until = g.time + 1.;
    z.velocity = Vec3::Z * 3.5;
    g.travel(who, away * 8.6, 8.6, true, 1. / 60.);
    let z = &g.enemies[i];
    assert!(z.motion.jump.is_none(), "saltou de costas antes de virar");
    assert!(z.velocity.z > -2.36);
    let z = &mut g.enemies[i];
    z.angle = std::f32::consts::PI;
    z.velocity = away * 3.;
    g.travel(who, away * 8.6, 8.6, true, 1. / 60.);
    let z = &g.enemies[i];
    assert!(
        z.motion.jump.is_some(),
        "não conseguiu saltar após a virada"
    );
    assert!(flat(z.velocity).length() < 6.5, "impulso {:?}", z.velocity);
}

// At low health the sprinter turns towards the escape route before
// takeoff. Observe the rising arc instead of freezing him mid-turn.
fn advance_to_takeoff(g: &mut Game, i: usize) -> bool {
    for _ in 0..24 {
        g.step(1. / 60., &Input::default());
        let z = &g.enemies[i];
        if z.pos.y > 0.25 {
            assert!(z.heading_error(z.velocity).abs() < 1.15);
            assert!(z.velocity.y > 0.);
            return true;
        }
    }
    false
}

#[test]
fn mobility_frozen_jump_lands_and_never_crosses_a_low_ceiling() {
    for ceiling in [false, true] {
        let mut g = horde_lane(if ceiling {
            vec![wall(0., 0., 18., 19., 2.04, 2.6)]
        } else {
            vec![]
        });
        let i = alert(&mut g, "sprinter", Vec3::ZERO);
        g.hit(i, 37., false, "gun");
        let airborne = advance_to_takeoff(&mut g, i);
        assert_eq!(airborne, !ceiling);
        g.enemies[i].frozen = 1.5;
        for _ in 0..48 {
            g.step(1. / 60., &Input::default());
            let z = &g.enemies[i];
            assert!(g.world.can_stand_height(z.pos, z.d.radius, z.d.height));
        }
        let z = &g.enemies[i];
        assert_eq!(z.pos.y, 0., "congelado flutuando");
        assert_eq!(z.velocity, Vec3::ZERO);
        assert_eq!(z.running, 0.);
    }
}
#[test]
fn mobility_six_bodies_disentangle_in_doors_without_crossing_walls() {
    let mut g = horde_lane(vec![
        wall(2.3, 0., 2.9, 6., 0., 5.),
        wall(-2.3, 0., 2.9, 6., 0., 5.),
    ]);
    for i in 0..6 {
        let k = alert(&mut g, "marujo", Vec3::Z * 0.04 * i as f32);
        g.enemies[k].phase = i as f32;
        g.enemies[k].cd = 10.;
    }
    for i in 0..165 {
        g.step(1. / 60., &Input::default());
        if i < 12 {
            continue;
        }
        for (n, z) in g.enemies.iter().enumerate() {
            assert!(g.world.can_stand_height(z.pos, z.d.radius, z.d.height));
            for other in &g.enemies[..n] {
                let overlap = z.d.radius + other.d.radius - dist(z.pos, other.pos);
                assert!(
                    overlap < 0.035,
                    "sobreposição {overlap} no quadro {i} entre {} e {}",
                    z.id,
                    other.id
                );
            }
        }
    }
}

#[test]
fn mobility_field_exit_ignores_friendly_healing_and_walls() {
    let mut g = teams();
    arena(&mut g, vec![wall(0., 1., 8., 0.4, 0., 3.)]);
    let z = bot("bambu", true, Vec3::ZERO);
    g.field("mist", Vec3::Z * 2., 4., 5., "#f00", 15., 23);
    g.fields[0].bot_side = Some(false);
    g.fields[0].life = 4.6;
    assert!(
        g.escape_field(&z).is_none(),
        "o teto e as paredes protegem do campo"
    );
    g.fields[0].pos = Vec3::ZERO;
    g.fields[0].life = 5.;
    assert!(g.escape_field(&z).is_none(), "não antecipar o aviso");
    g.fields[0].life = 4.6;
    let exit = g.escape_field(&z).expect("saída transitável");
    assert!(clear_path_body(
        &g.world.obstacles,
        z.pos,
        exit,
        z.d.radius,
        0.,
        z.d.height
    ));
    assert!(!g.hazard_at(exit, z.d.radius, z.ally));
    g.fields[0].bot_side = Some(true);
    assert!(g.escape_field(&z).is_none());
    g.fields[0].bot_side = Some(false);
    g.fields[0].kind = "heal".into();
    assert!(g.escape_field(&z).is_none());
}

#[test]
fn mobility_granizo_permite_reagir_entre_pulsos() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.player.pos = Vec3::Z * 14.;
    g.allies.push(bot("abacaxi", true, Vec3::ZERO));
    g.enemies.push(bot("geada", false, Vec3::Z * 12.));
    for bot in g.allies.iter_mut().chain(&mut g.enemies) {
        bot.ability = 10.;
        bot.cd = 10.;
    }
    g.field("hail", Vec3::ZERO, 5., 4.5, "#becffa", 21., 21);
    g.fields[0].bot_side = Some(false);
    let mut froze = false;
    let mut escaped = false;
    for _ in 0..210 {
        g.step(1. / 60., &Input::default());
        let b = &g.allies[0];
        froze |= b.frozen > 0.;
        escaped |= dist(b.pos, Vec3::ZERO) > 5.;
    }
    assert!(
        froze && escaped,
        "foi congelado={froze}, saiu do campo={escaped}, pos={:?}",
        g.allies[0].pos
    );
}

#[test]
fn mobility_knockback_preserves_jump_and_landing() {
    let mut g = horde_lane(vec![]);
    let i = alert(&mut g, "sprinter", Vec3::ZERO);
    g.hit(i, 37., false, "gun");
    assert!(advance_to_takeoff(&mut g, i));
    let z = &mut g.enemies[i];
    z.displace(Vec3::X * 2.1, false);
    assert!(z.impulse.moving());
    let mut last = z.pos;
    for _ in 0..44 {
        g.step(1. / 60., &Input::default());
        let now = g.enemies[i].pos;
        assert!(
            last.distance(now) < 0.45,
            "teleporte após empurrão {last:?} => {now:?}"
        );
        last = now;
    }
    assert_eq!(last.y, 0.);
}

#[test]
fn som_da_torre_sai_do_cano_e_respeita_a_invisibilidade() {
    let mut g = horde_lane(vec![]);
    let i = alert(&mut g, "sprinter", Vec3::ZERO);
    let pos = Vec3::X * 5.;
    let mut plant = Defense::new(DefenseKind::Bloom, pos, 0., true, 0);
    plant.potted = true;
    g.deploy(plant);
    let d = &mut g.defenses[0];
    d.turret = Some(Turret::plant(d.id, d.pos + Vec3::Y * 0.29, d.time, 0.));
    g.events.clear();
    for _ in 0..120 {
        g.update_defenses(1. / 60.);
        g.update_sentry(1. / 60.);
        if g.events.iter().any(|e| e.name == "sentry") {
            break;
        }
    }
    let e = g
        .events
        .iter()
        .find(|e| e.kind == "sound" && e.name == "sentry")
        .unwrap();
    assert_eq!(e.source, "world");
    let turret = g.defenses[0].turret.as_ref().unwrap();
    assert_eq!(e.pos, turret.muzzle(turret.fired_side));
    assert!(g
        .events
        .iter()
        .any(|v| v.kind == "beam" && v.a.distance(e.pos) < 0.001));
    assert_eq!(e.id, turret.id);
    g.enemies[i] = bot("pitaya", true, Vec3::ZERO);
    g.enemies[i].bonus_time = 4.;
    g.events.clear();
    g.npc_sound(Target::Enemy(i), "npc_step", 0.4, None);
    for _ in 0..30 {
        g.update_defenses(1. / 60.);
        g.update_sentry(1. / 60.)
    }
    assert!(!g
        .events
        .iter()
        .any(|e| e.kind == "beam" || e.name == "sentry" || e.name == "npc_step"));
}

#[test]
fn pressure_melee_releases_personal_space_between_swings() {
    let mut near = 0usize;
    let mut total = 0usize;
    let mut contacts = 0usize;
    let mut minima = vec![];
    for kind in [
        "marujo", "sprinter", "ninja", "escudo", "bruto", "mineiro", "ferreiro", "zelador",
    ] {
        let mut g = horde_lane(vec![]);
        g.mode = "infinito".into();
        g.mission.rounds = true;
        g.player.hp_max = 3000.;
        g.player.hp = g.player.hp_max;
        let i = alert(&mut g, kind, Vec3::Z * 3.);
        let mut closest = 10_f32;
        let mut hits = 0;
        for tick in 0..45 * 8 {
            let hp = g.player.hp;
            g.step(1. / 45., &Input::default());
            let z = &g.enemies[i];
            if g.player.hp < hp {
                hits += 1
            }
            let gap = dist(g.player.pos, z.pos);
            closest = closest.min(gap);
            if tick >= 90 {
                total += 1;
                near += usize::from(gap < 1.2);
            }
            g.events.clear();
        }
        contacts += hits;
        minima.push((kind, closest, hits));
    }
    eprintln!("Distância <1,20 m: {near}/{total} frames, golpes {contacts}, menores distâncias e golpes por tipo {minima:?}");
    assert!(near * 20 < total);
    assert!(minima.iter().all(|(_, gap, n)| *n >= 2 && *gap >= 1.08));
}

#[test]
fn pressure_survival_attacks_at_low_health_and_bosses_never_flee() {
    let mut retreats = vec![];
    for def in &data().zombies {
        if def.id == "bomba" {
            continue;
        }
        for mode in if def.boss {
            &["infinito", "defesa"][..]
        } else {
            &["infinito"][..]
        } {
            let mut g = horde_lane(vec![]);
            g.mode = mode.to_string();
            g.mission.rounds = matches!(*mode, "infinito" | "defesa");
            g.core.pos = g.player.pos;
            let i = alert(&mut g, &def.id, Vec3::ZERO);
            g.hit(i, g.enemies[i].hp * 0.85, false, "power");
            for _ in 0..90 {
                g.step(1. / 45., &Input::default());
                let z = &g.enemies[i];
                if z.evading(g.time) || matches!(z.tactic, Tactic::Cover | Tactic::Retreat) {
                    retreats.push((mode, &def.id));
                    break;
                }
            }
        }
    }
    assert!(retreats.is_empty(), "{retreats:?}");
}

#[test]
fn tunnel_requires_soil_cancels_the_attack_and_stops_at_walls() {
    let mut g = teams();
    arena(&mut g, vec![wall(0., -5., 20., 0.3, 0., 2.7)]);
    g.hero = data().plants.iter().find(|h| h.id == "dioneia").unwrap();
    g.player.pos = Vec3::ZERO;
    g.player.yaw = 0.;
    g.player.speed = g.hero.speed;
    g.player.power_cd = 0.;
    g.player.surge.charge = 100.;
    g.player.spawn_protection = 0.;
    let q = Input {
        power: true,
        ..Default::default()
    };
    g.player.grounded = false;
    g.player.pos.y = 1.4;
    g.update_player(0.02, &q);
    assert!(!g.buried() && g.player.power_cd == 0.);
    g.player.pos = Vec3::ZERO;
    g.player.grounded = true;
    g.enemies.push(bot("marujo", false, Vec3::NEG_Z * 2.));
    g.enemies[0].target = Some(Target::Player);
    g.enemies[0].wind = 0.21;
    g.enemies[0].shot_target = Some(Target::Player);
    let end = g.power_preview().center;
    g.update_player(
        0.02,
        &Input {
            fire: true,
            ..Default::default()
        },
    );
    assert!(g.player.swing.active());
    g.update_player(0.02, &q);
    assert!(g.buried() && g.hidden());
    assert!(!g.player.swing.active());
    assert!(g.enemies[0].target.is_none() && g.enemies[0].wind == 0.);
    let hp = g.player.hp;
    for _ in 0..45 {
        g.update_player(
            0.02,
            &Input {
                forward: 1.,
                fire: true,
                dash: true,
                jump: true,
                aim: true,
                sprint: true,
                surge: true,
                ..Default::default()
            },
        );
        g.harm(Target::Player, 8., Vec3::Z, true);
    }
    assert_eq!(g.player.hp, hp);
    assert_eq!(g.player.surge.charge, 100.);
    assert_eq!(g.player.dash, 0.);
    assert_eq!(g.stats.shots, 1);
    assert!(g.player.pos.distance(end) < 0.002 && g.player.pos.z > -4.6);
    assert!(!g.events.iter().any(|e| e.name == "bite"));
    let before = g.player.power_cd;
    g.update_player(0.02, &q);
    assert!(!g.buried() && !g.hidden() && g.player.power_cd > 0.);
    assert!(g.player.power_cd < before);
    assert!(g.return_window() > 0.);
    g.update_player(0.02, &q);
    assert!(g.returning() && g.buried());
    for _ in 0..50 {
        g.update_player(0.02, &Input::default());
    }
    assert!(!g.buried() && !g.returning());
    assert!(g.player.pos.distance(Vec3::ZERO) < 0.01);
    g.update_player(0.02, &q);
    assert!(!g.buried());
    g.harm(Target::Player, 8., Vec3::Z, true);
    assert!(g.player.hp < hp);
}

#[test]
fn tunnel_speed_and_duration_are_independent_of_sprint_and_framerate() {
    for fps in [20, 45, 60, 144] {
        let mut g = Game::new(
            Config {
                plant: "dioneia".into(),
                mode: "treino".into(),
                ..Default::default()
            },
            29,
        );
        arena(&mut g, vec![]);
        g.player.pos = Vec3::Z * 17.;
        g.player.yaw = 0.;
        g.step(
            0.01,
            &Input {
                power: true,
                ..Default::default()
            },
        );
        let input = Input {
            forward: 1.,
            sprint: true,
            ..Default::default()
        };
        let dt = 1. / fps as f32;
        for _ in 0..fps {
            g.step(dt, &input);
        }
        assert!((17. - g.player.pos.z - g.hero.speed * 1.8).abs() < 0.01);
        for _ in 0..(fps * 3 - 1) {
            g.step(dt, &input);
        }
        assert!(
            g.buried() && g.player.pos.z >= -23.68,
            "{fps} {:?}",
            g.player.pos
        );
        g.step(2. * dt, &Input::default());
        assert!(!g.buried());
        assert_eq!(g.events.iter().filter(|e| e.name == "emerge").count(), 1);
    }
}

#[test]
fn tunnel_cannot_capture_or_collect_and_all_melee_roles_can_heal_above_ground() {
    for id in ["pitaya", "vitoria", "marujo", "ferreiro", "dioneia"] {
        let mut g = Game::new(
            Config {
                plant: id.into(),
                mode: "dominio".into(),
                fighter: id.into(),
                side: if matches!(id, "marujo" | "ferreiro") {
                    "zombie"
                } else {
                    "plant"
                }
                .into(),
                ..Default::default()
            },
            31,
        );
        arena(&mut g, vec![]);
        assert_eq!(g.hero.id, id);
        g.player.hp = g.player.hp_max - 55.;
        g.player.spawn_protection = 0.;
        g.player.pos = g.mission.zones[0].pos;
        let pos = g.player.pos;
        g.pickups.push(Pickup {
            pos,
            ..Default::default()
        });
        if id == "dioneia" {
            g.step(
                0.1,
                &Input {
                    power: true,
                    ..Default::default()
                },
            );
            assert!(g.buried());
            assert_eq!(g.mission.zones[0].value, 0.);
            assert_eq!(g.player.hp, g.player.hp_max - 55.);
            g.step(
                0.1,
                &Input {
                    power: true,
                    ..Default::default()
                },
            );
        }
        g.step(0.1, &Input::default());
        assert!(g.mission.zones[0].value > 0.);
        assert_eq!(g.player.hp, g.player.hp_max - 5., "{id}");
        assert!(g.pickups[0].cool > 23.);
    }
}

#[test]
fn bite_and_sound_land_once_on_contact_and_do_not_heal_through_protection() {
    let mut g = Game::new(
        Config {
            plant: "dioneia".into(),
            mode: "equipes".into(),
            ..Default::default()
        },
        3,
    );
    arena(&mut g, vec![]);
    g.enemies.push(bot("marujo", false, Vec3::NEG_Z * 2.));
    g.player.pos = Vec3::ZERO;
    g.player.yaw = 0.;
    g.player.hp = 80.;
    let hp = g.enemies[0].hp;
    for _ in 0..8 {
        g.update_player(
            0.02,
            &Input {
                fire: true,
                ..Default::default()
            },
        );
    }
    assert_eq!(g.player.hp, 80.);
    assert_eq!(g.enemies[0].hp, hp);
    assert!(!g.events.iter().any(|e| e.name == "bite"));
    for _ in 0..3 {
        g.update_player(0.02, &Input::default());
    }
    assert_eq!(g.player.hp, 92.);
    assert_eq!(g.enemies[0].hp, hp - 68.);
    assert_eq!(
        g.events
            .iter()
            .filter(|e| e.name == "bite" && e.kind == "sound")
            .count(),
        1
    );
    g.enemies[0].shield = 100.;
    for _ in 0..32 {
        g.update_player(
            0.02,
            &Input {
                fire: true,
                ..Default::default()
            },
        );
    }
    assert_eq!(g.player.hp, 92.);
    assert_eq!(g.enemies[0].shield, 32.);
}

#[test]
fn bite_reaches_a_crossing_target_but_not_its_back_or_a_wall() {
    let mut g = training();
    arena(&mut g, vec![]);
    g.hero = data().plants.iter().find(|h| h.id == "dioneia").unwrap();
    g.player.pos = Vec3::ZERO;
    g.player.yaw = 0.;
    let i = g.add_enemy("bruto", Vec3::NEG_Z * 3.7);
    for (angle, gap, ready) in [
        (74_f32, 2.4, true),
        (-74., 2.4, true),
        (0., 2.81, false),
        (0., 2.79, true),
        (77., 2.75, true),
        (-77., 2.75, true),
        (79., 2., false),
        (178., 1.5, false),
    ] {
        g.enemies[i].pos = direction(angle.to_radians(), 0.) * gap;
        assert_eq!(g.bite_in_reach(), ready, "{angle}° / {gap} m");
    }
    g.enemies[i].pos = direction(73_f32.to_radians(), 0.) * 2.65;
    let hp = g.enemies[i].hp;
    g.update_player(
        0.03,
        &Input {
            fire: true,
            ..Default::default()
        },
    );
    for _ in 0..7 {
        g.update_player(0.03, &Input::default());
    }
    assert!(g.enemies[i].hp < hp);
    let snap = g.events.iter().find(|e| e.kind == "bite").unwrap();
    assert!(snap.a.dot(direction(73_f32.to_radians(), 0.)) > 0.999);
    g.world
        .obstacles
        .push(wall(1.25, -0.38, 0.12, 1.25, 0., 2.7));
    assert!(!g.bite_in_reach());
}

#[test]
fn bite_prefers_one_faced_target_and_falls_back_to_the_flank() {
    let mut g = training();
    arena(&mut g, vec![]);
    g.hero = data().plants.iter().find(|h| h.id == "dioneia").unwrap();
    g.player.pos = Vec3::ZERO;
    g.player.yaw = 0.;
    let side = g.add_enemy("bruto", direction(-72_f32.to_radians(), 0.) * 1.55);
    let front = g.add_enemy("bruto", Vec3::NEG_Z * 2.51);
    let bite = melee("dioneia").unwrap();
    let hp = g.enemies[side].hp;
    assert_eq!(g.bite_focus(), Some(g.enemies[front].center()));
    g.swing_step(0.2, true, bite);
    assert_eq!(g.enemies[side].hp, hp);
    assert!(g.enemies[front].hp < hp);
    g.enemies[front].pos = Vec3::NEG_Z * 2.87;
    assert_eq!(g.bite_focus(), Some(g.enemies[side].center()));
}

#[test]
fn bite_reticle_matches_contact_and_does_not_lock_through_cover() {
    let mut g = Game::new(
        Config {
            plant: "dioneia".into(),
            mode: "treino".into(),
            ..Default::default()
        },
        29,
    );
    arena(&mut g, vec![]);
    g.player.pos = Vec3::ZERO;
    g.player.yaw = 0.;
    g.player.hp = 85.;
    let j = g.add_enemy("bruto", Vec3::NEG_Z * 4.);
    assert!(!g.bite_in_reach());
    g.enemies[j].pos = Vec3::X * 2.;
    assert!(!g.bite_in_reach());
    g.enemies[j].pos = Vec3::NEG_Z * 2.;
    g.enemies[j].spawn_protection = 0.5;
    assert!(!g.bite_in_reach());
    g.enemies[j].spawn_protection = 0.;
    g.enemies[j].burrow = 1.;
    assert!(!g.bite_in_reach());
    g.enemies[j].burrow = 0.;
    assert!(g.bite_in_reach());
    let hp = g.enemies[j].hp;
    let press = Input {
        fire: true,
        ..Default::default()
    };
    g.update_player(0.06, &press);
    assert!(g.player.swing.active());
    g.world.obstacles.push(wall(0., -1., 3., 0.12, 0., 2.7));
    assert!(!g.bite_in_reach());
    for _ in 0..18 {
        g.update_player(0.04, &Input::default());
    }
    assert_eq!(g.enemies[j].hp, hp);
    assert_eq!(g.player.hp, 85.);
    g.world.obstacles.clear();
    assert!(g.bite_in_reach());
    g.update_player(0.04, &press);
    for _ in 0..5 {
        g.update_player(0.04, &Input::default());
    }
    assert!(g.enemies[j].hp < hp);
    assert_eq!(g.player.hp, 97.);
}

#[test]
fn mobility_progress_tracks_a_blocked_queue_after_separation() {
    let mut g = horde_lane(vec![
        wall(1.5, 0., 1.75, 9., 0., 4.),
        wall(-1.5, 0., 1.75, 9., 0., 4.),
    ]);
    let back = alert(&mut g, "marujo", Vec3::ZERO);
    let front = alert(&mut g, "marujo", Vec3::Z);
    let spacing = g.enemies[back].d.radius + g.enemies[front].d.radius + 0.019;
    g.enemies[front].pos.z = spacing;
    g.enemies[front].frozen = 1.;
    g.enemies[back].repath = 5.;
    let dt = 1. / 60.;
    for _ in 0..42 {
        g.begin_gait_tick();
        g.travel(Target::Enemy(back), Vec3::Z * 4., 4., true, dt);
        g.resolve_crowd();
        g.finish_gait_tick(dt);
    }
    let z = &g.enemies[back];
    assert!(z.pos.length() < 0.01);
    assert!(
        z.velocity.length() < 0.03 && z.running < 0.01,
        "phantom motion {:?}",
        z.velocity
    );
    assert!(
        z.stuck_time > 0.55 && z.repath == 0.,
        "queue not detected: {}",
        z.stuck_time
    );
    // Opening the passage must release the queue, not leave it permanently stuck.
    g.enemies[front].frozen = 0.;
    for _ in 0..80 {
        g.begin_gait_tick();
        for j in [front, back] {
            g.travel(Target::Enemy(j), Vec3::Z * 4., 4., true, dt);
        }
        g.resolve_crowd();
        g.finish_gait_tick(dt);
    }
    assert!(g.enemies[back].pos.z > 3. && g.enemies[back].stuck_time <= 0.01);
    assert!(g.enemies[front].pos.z - g.enemies[back].pos.z >= spacing - 0.005);
}

#[test]
fn reaction_a_new_sighting_respects_hearing_and_previous_known_position() {
    let mut g = horde_lane(vec![]);
    let mut z = bot("marujo", false, Vec3::ZERO);
    z.awareness.last_seen = Some(Vec3::Z * 4.);
    z.awareness.seen_at = g.time - 1.;
    let pending = g.perceive(&z, &[Target::Player], 20.);
    assert!(pending.has_visual && pending.react_at > g.time);
    assert_eq!(pending.memory(g.time), Some(Vec3::Z * 4.));
    z.awareness = pending;
    g.noise(Vec3::X * 7., 20., true);
    let heard = g.perceive(&z, &[Target::Player], 20.);
    assert!(heard.last_heard.is_some());
    assert_eq!(heard.memory(g.time), heard.last_heard);
    z.awareness = heard;
    g.player.pos = -Vec3::Z * 9.;
    let lost = g.perceive(&z, &[Target::Player], 20.);
    assert!(!lost.has_visual);
    assert_eq!(lost.last_seen, Some(Vec3::Z * 4.));
    assert_eq!(lost.memory(g.time), z.awareness.last_heard);
}

#[test]
fn boss_forms_cross_thresholds_once_even_after_healing_or_overkill() {
    for id in ["almirante", "sucata", "matriarca", "faroleiro"] {
        let mut g = horde_lane(vec![]);
        let k = g.add_enemy(id, Vec3::ZERO);
        let hp = g.enemies[k].hp_max;
        let stage_sounds = |g: &Game| g.events.iter().filter(|e| e.name == "boss_phase").count();
        assert_eq!(g.enemies[k].form, 0);
        let first = g.enemies[k].stage_name();
        g.hit(k, hp * 0.35, false, "gun");
        assert_eq!(g.enemies[k].form, 1, "{id}");
        let second = g.enemies[k].stage_name();
        assert_ne!(first, second);
        g.enemies[k].hp = hp * 0.92;
        g.hit(k, 1., false, "dot");
        assert_eq!(g.enemies[k].form, 1);
        assert_eq!(stage_sounds(&g), 1);
        g.hit(k, hp * 0.62, false, "gun");
        assert_eq!(g.enemies[k].form, 2);
        assert_ne!(g.enemies[k].stage_name(), second);
        g.hit(k, hp, false, "gun");
        assert_eq!(g.enemies[k].hp, 0.);
        assert_eq!(stage_sounds(&g), 2);
        let k = g.add_enemy(id, Vec3::Z * 4.);
        g.hit(k, g.enemies[k].hp_max * 0.83, false, "gun");
        assert_eq!(g.enemies[k].form, 2);
        assert_eq!(stage_sounds(&g), 3);
    }
}

#[test]
fn surge_every_playable_hero_can_preview_and_reuse_it_in_training() {
    let mut names = std::collections::BTreeSet::new();
    for (side, heroes) in [("plant", &data().plants), ("zombie", &data().fighters)] {
        for h in heroes {
            let mut g = Game::new(
                Config {
                    mode: "treino".into(),
                    side: side.into(),
                    plant: h.id.clone(),
                    fighter: h.id.clone(),
                    ..Default::default()
                },
                713,
            );
            let spec = surge(&h.id);
            assert!(
                names.insert(spec.name) && !spec.name.is_empty() && !spec.description.is_empty(),
                "{}",
                h.id
            );
            assert_eq!(g.hero.id, h.id);
            assert_eq!(g.player.surge.charge, 100.);
            g.events.clear();
            g.step(
                0.24,
                &Input {
                    surge: true,
                    ..Default::default()
                },
            );
            assert!(g.player.surge.active(), "{}", h.id);
            assert_eq!(g.player.surge.charge, 0.);
            assert_eq!(g.events.iter().filter(|e| e.name == "surge").count(), 1);
            g.step(
                0.25,
                &Input {
                    surge: true,
                    ..Default::default()
                },
            );
            assert!(g.player.surge.remaining < spec.seconds - 0.4);
            for _ in 0..27 {
                g.step(0.25, &Input::default());
            }
            assert!(!g.player.surge.active());
            assert_eq!(g.player.surge.charge, 100.);
        }
    }
}

#[test]
fn surge_charge_counts_only_real_contributions_and_no_self_recharge() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.player.spawn_protection = 0.;
    g.enemies.push(bot("marujo", false, Vec3::NEG_Z * 4.));
    g.enemies[0].spawn_protection = 0.2;
    g.hit(0, 500., false, "gun");
    g.enemies[0].spawn_protection = 0.;
    g.enemies[0].shield = 40.;
    g.hit(0, 40., false, "gun");
    g.hit(0, 5., false, "turret");
    g.hit(0, 5., false, "bot");
    assert_eq!(g.player.surge.charge, 0.);
    g.player_surge();
    assert!(!g.player.surge.active());
    g.hit(0, 15000., false, "gun");
    assert!((12.0..14.).contains(&g.player.surge.charge));
    let partial = g.player.surge.charge;
    g.down();
    assert_eq!(g.player.surge.charge, partial);
    g.player.down = 0.;
    g.earn_surge(Target::Player, 200.);
    g.player_surge();
    assert_eq!(g.player.surge.charge, 0.);
    g.earn_surge(Target::Player, 200.);
    assert_eq!(g.player.surge.charge, 0.);
    g.down();
    assert!(!g.player.surge.active());
}

#[test]
fn surge_jaws_do_not_extend_reach_or_cast_from_underground() {
    let mut g = training();
    arena(&mut g, vec![]);
    g.hero = data().plants.iter().find(|h| h.id == "dioneia").unwrap();
    g.player.bonus_time = 3.;
    g.player_surge();
    assert!(!g.player.surge.active());
    assert_eq!(g.player.surge.charge, 100.);
    g.player.bonus_time = 0.;
    g.player.hp = 51.;
    g.player.pos = Vec3::ZERO;
    g.player.yaw = 0.;
    g.player_surge();
    let i = g.add_enemy("bruto", Vec3::NEG_Z * 2.81);
    assert!(!g.bite_in_reach());
    g.enemies[i].pos = direction(70_f32.to_radians(), 0.) * 2.73;
    g.swing_step(0.21, true, melee("dioneia").unwrap());
    assert_eq!(g.player.hp, 81.);
}

#[test]
fn surge_heals_or_hurts_only_through_an_open_path() {
    let mut g = teams();
    arena(&mut g, vec![wall(0., -1.5, 6., 0.2, 0., 3.)]);
    g.player.pos = Vec3::ZERO;
    g.player.hp = g.player.hp_max - 51.;
    g.hero = data().plants.iter().find(|h| h.id == "hortela").unwrap();
    g.allies.push(bot("abacaxi", true, Vec3::NEG_Z * 3.));
    g.allies.push(bot("pimenta", true, Vec3::X * 4.));
    for z in &mut g.allies {
        z.hp = 50.;
    }
    g.player.surge.charge = 100.;
    g.player_surge();
    assert_eq!(g.allies[0].hp, 50.);
    assert_eq!(g.allies[1].hp, 66.);
    assert_eq!(g.player.hp, g.player.hp_max - 35.);
    g.player.surge.finish();
    g.hero = data().plants.iter().find(|h| h.id == "orquidea").unwrap();
    g.enemies.push(bot("marujo", false, Vec3::NEG_Z * 3.));
    g.enemies.push(bot("marujo", false, Vec3::X * 6.));
    g.player.surge.charge = 100.;
    g.player_surge();
    assert_eq!(g.enemies[0].hp, g.enemies[0].hp_max);
    assert_eq!(g.enemies[1].hp, g.enemies[1].hp_max - 19.);
    assert_eq!(g.player.surge.charge, 0.);
}

#[test]
fn surge_bot_waits_for_information_and_may_rescue_wounded_allies() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.time = 9.;
    g.player.pos = Vec3::Z * 2.;
    g.allies.push(bot("lavanda", true, Vec3::ZERO));
    g.allies[0].surge.charge = 100.;
    g.maybe_bot_surge(Target::Ally(0));
    assert!(!g.allies[0].surge.active());
    g.player.hp -= 50.;
    g.tick_surge(Target::Ally(0), 0.25);
    g.maybe_bot_surge(Target::Ally(0));
    assert!(g.allies[0].surge.active());
    assert_eq!(g.player.hp, g.player.hp_max - 22.);
    g.enemies.push(bot("arqueiro", false, Vec3::NEG_Z * 6.));
    g.enemies[0].surge.charge = 100.;
    g.maybe_bot_surge(Target::Enemy(0));
    assert!(!g.enemies[0].surge.active());
    g.enemies[0].awareness = Awareness {
        contact: Some(Target::Player),
        has_visual: true,
        last_seen: Some(g.player.pos),
        seen_at: g.time,
        ..Default::default()
    };
    g.tick_surge(Target::Enemy(0), 0.25);
    g.maybe_bot_surge(Target::Enemy(0));
    assert!(g.enemies[0].surge.active());
}

#[test]
fn surge_credits_real_support_to_its_owner_only() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.player.pos = Vec3::ZERO;
    g.hero = data().plants.iter().find(|h| h.id == "lavanda").unwrap();
    g.allies.push(bot("hortela", true, Vec3::Z * 3.));
    g.allies[0].hp -= 7.;
    g.restore_by(Some(Target::Player), Target::Ally(0), 28.);
    assert_eq!(g.allies[0].hp, g.allies[0].hp_max);
    let first = g.player.surge.charge;
    assert!((first - 7. * 0.082).abs() < 0.0001);
    g.restore_by(Some(Target::Player), Target::Ally(0), 28.);
    assert_eq!(g.player.surge.charge, first);
    g.player.hp -= 30.;
    let mut flower = Defense::new(DefenseKind::Dew, Vec3::X * 2., 0., true, g.allies[0].id);
    flower.potted = true;
    g.deploy(flower);
    let d = g.defenses.last().unwrap().clone();
    assert!(g.dew_pulse(&d));
    assert_eq!(g.allies[0].surge.charge, 0.);
    assert_eq!(g.player.surge.charge, first);
    g.allies[0].hp -= 12.;
    g.use_power();
    assert_eq!(g.player.surge.charge, first);
    g.allies[0].pos = g.orchard.buds[0].pos;
    for _ in 0..54 { g.tick_orchard(1. / 45.); }
    assert!(g.player.surge.charge > first);
}

#[test]
fn surge_shields_refresh_without_farming_assistance_or_extending_stronger_shields() {
    for (id, amount, period) in [
        ("vitoria", 34., 2.),
        ("roqueiro", 16., 1.),
        ("apicultor", 48., 1.),
    ] {
        let mut g = teams();
        arena(&mut g, vec![]);
        g.player.pos = Vec3::ZERO;
        g.hero = data()
            .plants
            .iter()
            .chain(&data().fighters)
            .find(|h| h.id == id)
            .unwrap();
        g.allies.push(bot("hortela", true, Vec3::Z));
        g.allies[0].shield = amount;
        g.allies[0].shield_time = 2.25;
        g.player.shield = 90.;
        g.player.shield_time = 0.9;
        g.player.surge.charge = 100.;
        g.player_surge();
        g.allies[0].shield_time -= period;
        g.tick_surge(Target::Player, period);
        assert!(
            g.allies[0].shield_time >= period,
            "{id} deixou lacuna entre pulsos"
        );
        assert_eq!(g.player.shield_time, 0.9);
        assert_eq!(g.player.shield, 90.);
        assert_eq!(g.stats.assistance, 0.);
        assert_eq!(g.player.surge.charge, 0.);
    }
}

#[test]
fn surge_boost_rewards_only_an_allied_weapon_hit_during_the_buff() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.hero = data().fighters.iter().find(|h| h.id == "roqueiro").unwrap();
    g.player.pos = Vec3::ZERO;
    g.allies.push(bot("bambu", true, Vec3::X));
    g.enemies.push(bot("marujo", false, Vec3::NEG_Z * 5.));
    g.use_power();
    assert!(g.allies[0].speed_up > 0.);
    assert_eq!(g.player.surge.charge, 0.);
    let hit = |g: &mut Game| g.weapon_damage(Target::Ally(0), Target::Enemy(0), 20., Vec3::X);
    g.enemies[0].shield = 20.;
    hit(&mut g);
    assert_eq!(g.player.surge.charge, 0.);
    hit(&mut g);
    let assist = g.player.surge.charge;
    assert!(assist > 0. && assist < g.allies[0].surge.charge, "{assist}");
    g.allies[0].speed_up = 0.;
    hit(&mut g);
    assert_eq!(g.player.surge.charge, assist);
}
#[test]
fn surge_cacau_rewards_only_a_real_armored_trade_on_either_team() {
    let mut g = teams();
    arena(&mut g, vec![]);
    g.hero = data().plants.iter().find(|h| h.id == "cacau").unwrap();
    g.enemies.push(bot("cacau", true, Vec3::NEG_Z * 5.));
    g.enemies[0].ally = false;
    g.allies.push(bot("cacau", true, Vec3::X));
    g.player.spawn_protection = 0.;
    g.player.invulnerable = 0.;
    let strike = |g: &mut Game| {
        g.harm(Target::Player, 40., Vec3::NEG_Z, false);
        g.bot_damage(Target::Ally(0), 40., Vec3::NEG_Z, false);
        g.hit(0, 40., false, "bot");
    };
    strike(&mut g);
    assert_eq!(
        g.enemies[0].surge.charge + g.allies[0].surge.charge + g.player.surge.charge,
        0.
    );
    g.player.alternate = true;
    g.enemies[0].form = 1;
    g.allies[0].form = 1;
    strike(&mut g);
    for actor in [g.player.surge, g.enemies[0].surge, g.allies[0].surge] {
        assert!(actor.charge > 0. && actor.charge < 2., "{actor:?}");
    }
}
