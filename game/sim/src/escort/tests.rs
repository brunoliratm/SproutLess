use super::*;

fn match_on(map: &str) -> Game {
    Game::new(
        Config {
            mode: "escolta".into(),
            map: map.into(),
            plant: "pitaya".into(),
            ..Default::default()
        },
        19,
    )
}

fn finish_first_leg(g: &mut Game) {
    g.finish_leg();
    assert!(g.over.is_none() && g.result_left > 0.);
    for _ in 0..(RESULT_TIME / 0.25) as usize {
        g.step(0.25, &Input::default());
    }
    assert!(g.mission.cart.first.is_some());
}

fn solo_push() -> Game {
    let mut g = match_on("vila");
    g.mission.cart.attacking = true;
    g.mission.cart.countdown = 0.;
    g.player.hp = 0.;
    for z in g.enemies.iter_mut().chain(&mut g.allies) {
        z.hp = 0.;
        z.spawn_protection = 0.;
    }
    let z = &mut g.allies[0];
    z.pos = g.mission.cart.pos + Vec3::Y * 1.06;
    z.hp = z.hp_max;
    g
}

#[test]
#[ignore = "release timing of the initial squads and their first paths"]
fn measure_departures() {
    use std::time::Instant;
    for map in &data().maps {
        let mut g = match_on(&map.id);
        g.mission.cart.countdown = 0.;
        let load = Instant::now();
        g.prepare_navigation();
        let setup = load.elapsed().as_micros();
        let mut steps = Vec::new();
        for _ in 0..(15 * 45) {
            g.events.clear();
            let t = Instant::now();
            g.step(1. / 45., &Input::default());
            steps.push(t.elapsed().as_micros());
        }
        steps.sort_unstable();
        println!(
            "SAIDA_US {} {setup} {} {} {} {} {:.2}",
            map.id,
            steps[steps.len() * 95 / 100],
            steps[steps.len() * 99 / 100],
            steps.last().unwrap(),
            steps.iter().sum::<u128>(),
            g.mission.cart.pos.x
        );
    }
}

#[test]
fn opposite_bases_reverse_the_same_track_and_keep_respawns_at_home() {
    for map in &data().maps {
        let mut g = match_on(&map.id);
        let first = g.mission.cart.clone();
        let base = g.player.pos;
        for lap in 0..2 {
            let c = &g.mission.cart;
            if lap == 1 {
                assert_eq!(first.total, c.total, "{}", map.id);
                assert!(dist(first.at(first.total), c.start) < 0.001);
                assert!(dist(first.start, c.at(c.total)) < 0.001);
                assert!(dist(g.player.pos, base) < 0.1);
                for i in 0..=36 {
                    let d = first.total * i as f32 / 36.;
                    assert!(dist(first.at(d), c.at(c.total - d)) < 0.002);
                }
            }
            let actors = std::iter::once((true, g.player.pos))
                .chain(g.allies.iter().chain(&g.enemies).map(|z| (z.ally, z.pos)));
            for (ally, p) in actors {
                let opposite = if ally { &g.enemies } else { &g.allies };
                assert!(
                    opposite.iter().all(|b| dist(p, b.pos) > 22.),
                    "{} {lap} {p:?}",
                    map.id
                );
                if ally != c.attacking {
                    assert!(dist(c.start, p) > 22.);
                }
            }
            if lap == 0 {
                finish_first_leg(&mut g);
            }
        }
    }
}

#[test]
fn both_starts_keep_eight_separate_bodies_and_clear_pickups() {
    for map in &data().maps {
        let mut g = match_on(&map.id);
        for round in 1..=2 {
            let c = &g.mission.cart;
            assert_eq!(c.first.is_some(), round == 2);
            assert_eq!(c.pos, c.start);
            assert_eq!(c.progress, 0.);
            assert_eq!(c.countdown, if round == 1 { 4. } else { 6. });
            assert_eq!(
                g.world.obstacles.len(),
                data()
                    .escorts
                    .get(&map.id)
                    .unwrap_or(&data().arenas_by_team[&map.id])
                    .obstacles
                    .len()
                    + 1
            );
            let mut used = vec![(g.player.pos, PLAYER_RADIUS)];
            assert!(dist(g.player.pos, c.pos) > 6.9);
            assert!(g.world.can_stand(g.player.pos, PLAYER_RADIUS));
            for z in g.allies.iter().chain(&g.enemies) {
                assert!(z.valid() && z.spawn_protection > 0.);
                assert!(dist(z.pos, c.pos) > 6.9, "{} {}", map.id, z.kind);
                assert!(g.world.can_stand_height(z.pos, z.d.radius, z.d.height));
                for &(p, r) in &used {
                    assert!(
                        dist(p, z.pos) >= z.d.radius + r,
                        "{} {} {:?} {:?}",
                        map.id,
                        z.kind,
                        p,
                        z.pos
                    );
                }
                used.push((z.pos, z.d.radius));
            }
            assert_eq!(used.len(), 8);
            for p in &g.pickups {
                let bounds = Obstacle {
                    x: p.pos.x,
                    z: p.pos.z,
                    w: 0.78,
                    d: 0.78,
                    h: 1.,
                    base: 0.,
                    shape: 0,
                };
                assert!(
                    c.clear_of_route(&bounds, ROUTE_CLEARANCE, false),
                    "{} {:?}",
                    map.id,
                    p.pos
                );
            }
            if round == 1 {
                finish_first_leg(&mut g);
            }
        }
    }
}

#[test]
fn every_base_has_a_walkable_central_exit_and_a_shield() {
    for id in data().arenas_by_team.keys() {
        let mut g = match_on(id);
        for lap in 0..2 {
            let c = &g.mission.cart;
            for ally in [true, false] {
                let room = g.base(ally).unwrap();
                assert_eq!(room.entries.len(), 3);
                let start = room.center();
                let end = if c.attacking == ally {
                    c.start
                } else {
                    c.at(c.total)
                };
                let approach = dist(start, end);
                if data().escorts.contains_key(id) {
                    assert!((10.5..=12.).contains(&approach), "{id}: {approach}");
                } else {
                    assert!((approach - 10.).abs() < 0.001);
                }
                let dir = (end - start).normalize();
                assert!(
                    clear_path_body(&g.world.obstacles, start, end - dir * 1.6, 0.56, 0., 1.98),
                    "{id} {lap} {ally}"
                );
                for &door in &room.entries {
                    let normal = (point(door) - start).normalize();
                    let outside = point(door) + normal * 2.3;
                    assert!(
                        clear_path_body(&g.world.obstacles, start, outside, 0.56, 0., 1.99),
                        "{id} {door:?}"
                    );
                    for (a, b) in [(start, outside), (outside, start)] {
                        assert!(
                            !visible_segment(
                                &g.world.obstacles,
                                a + Vec3::Y * 1.52,
                                b + Vec3::Y * 1.52,
                                0.
                            ),
                            "campo sem proteção {id} {door:?}"
                        );
                    }
                }
            }
            if lap == 0 {
                finish_first_leg(&mut g);
            }
        }
    }
}

#[test]
fn countdown_allows_looking_but_locks_the_whole_team_and_clock() {
    let mut g = match_on("outono");
    let start = g.player.pos;
    let yaw = g.player.yaw;
    let positions = |g: &Game| {
        g.enemies
            .iter()
            .chain(&g.allies)
            .map(|z| z.pos)
            .collect::<Vec<_>>()
    };
    let bots = positions(&g);
    let ammo = g.player.ammo;
    let keys = Input {
        turn: 0.5,
        fire: true,
        forward: 1.,
        jump: true,
        sprint: true,
        dash: true,
        power: true,
        ..Default::default()
    };
    for _ in 0..15 {
        g.step(0.25, &keys);
    }
    assert_ne!(g.player.yaw, yaw);
    assert_eq!(g.player.pos, start);
    assert_eq!(g.player.ammo, ammo);
    assert_eq!(g.mission.remaining, g.mission.cart.opening_time());
    assert_eq!(positions(&g), bots);
    assert!(g.bullets.is_empty() && g.defenses.is_empty() && g.fields.is_empty());
    g.step(0.25, &Input::default());
    g.step(0.25, &keys);
    assert!(g.mission.remaining < g.mission.cart.opening_time());
}

#[test]
fn squad_orders_replace_busy_escorts_without_sending_everyone_to_the_cart() {
    let mut g = solo_push();
    let cart = g.mission.cart.pos;
    let mut squad = Vec::new();
    for (i, id) in ["cacau", "abacaxi", "bambu"].into_iter().enumerate() {
        let hero = data().plants.iter().find(|h| h.id == id).unwrap();
        let mut z = g.squad_member(hero, true, i);
        z.pos = cart + Vec3::X * (4.3 + 2. * i as f32);
        z.hp = z.hp_max;
        squad.push(z);
    }
    g.allies = squad;
    for task in [
        Tactic::Cover,
        Tactic::Retreat,
        Tactic::Support,
        Tactic::Attack,
    ] {
        g.allies[0].tactic = task;
        g.allies[0].plan = Some(cart + Vec3::Z * 6.);
        let escorts: Vec<_> = g
            .allies
            .iter()
            .filter(|a| !matches!(a.tactic, Tactic::Cover | Tactic::Retreat | Tactic::Support))
            .filter(|a| {
                g.escort_order(a, None)
                    .is_some_and(|(_, p)| dist(p, cart) < ESCORT_RADIUS)
            })
            .map(|a| a.kind.as_str())
            .collect();
        let want = if task == Tactic::Attack {
            "cacau"
        } else {
            "abacaxi"
        };
        assert_eq!(escorts, [want], "{task:?}");
    }
}

#[test]
fn immobilized_lead_cannot_reserve_the_cart_from_outside_the_circle() {
    let mut g = solo_push();
    let cart = g.mission.cart.pos;
    g.world.obstacles.clear();
    for (i, z) in g.allies.iter_mut().enumerate() {
        z.pos = cart + Vec3::X * (4. + 10. * i as f32);
        z.hp = z.hp_max;
        z.tactic = Tactic::Capture;
        z.capture = true;
    }
    g.allies[0].frozen = 0.4;
    let takes_over = |g: &Game| {
        let z = &g.allies[1];
        g.escort_order(z, None)
            .is_some_and(|(_, p)| g.at_cart(p, z.d.height))
    };
    assert!(takes_over(&g));
    g.allies[0].pos = cart + Vec3::X * 2.;
    assert!(g.contesting_cart(&g.allies[0]));
    assert!(!takes_over(&g));
}

#[test]
fn wounded_guard_keeps_the_cart_in_view_from_cover_against_a_longer_gun() {
    let mut g = solo_push();
    g.world.walkable.clear();
    g.world.obstacles.clear();
    g.world.bases = None;
    g.mission.cart.pos = Vec3::ZERO;
    g.mission.cart.attacking = false;
    g.allies.clear();
    for (i, id) in ["cacau", "lirio"].into_iter().enumerate() {
        let hero = data().plants.iter().find(|h| h.id == id).unwrap();
        let mut a = g.squad_member(hero, true, i);
        a.spawn_protection = 0.;
        a.hp = a.hp_max;
        a.pos = Vec3::X * (1. + i as f32 * 7.);
        a.focus = Focus::Hold;
        a.tactic = Tactic::Defend;
        g.allies.push(a);
    }
    let mut guard = g.allies[1].clone();
    guard.hp *= 0.3;
    guard.d.range = 17.;
    let (order, post) = g.escort_order(&guard, None).unwrap();
    assert_eq!(order, Tactic::Defend);
    guard.pos = post;
    guard.plan = Some(post);
    let front = post.normalize();
    let flank = Vec3::new(front.z, 0., -front.x);
    let foe = post + front * 23.5;
    let wall = post + front * 2.4 + flank * 1.85;
    g.world.obstacles.push(Obstacle {
        x: wall.x,
        z: wall.z,
        w: 1.25,
        d: 1.25,
        base: 0.,
        h: 3.,
        shape: 0,
    });
    g.allies[1] = guard.clone();
    let clear = |a, b| visible_segment(&g.world.obstacles, a + Vec3::Y, b + Vec3::Y, 0.01);
    assert!(clear(foe, post));
    let (order, safe) = g.escort_order(&guard, Some(foe)).unwrap();
    assert_eq!(order, Tactic::Defend);
    assert!(
        !clear(foe, safe) && clear(safe, Vec3::ZERO),
        "stayed exposed: {safe:?}"
    );
    assert!(g
        .world
        .walk_segment(post, safe, guard.d.radius, guard.d.height));
    assert!(dist(post, safe) < 4.);
    // Do not pop straight back into view on losing sight. Nor leave the
    // cart uncontested if the other defender dies.
    guard.pos = safe;
    guard.plan = Some(safe);
    guard.awareness.last_seen = Some(foe);
    guard.awareness.seen_at = g.time;
    assert_eq!(g.escort_order(&guard, None), Some((Tactic::Defend, safe)));
    g.allies[0].hp = 0.;
    let (_, next) = g.escort_order(&guard, Some(foe)).unwrap();
    assert!(dist(next, Vec3::ZERO) < ESCORT_RADIUS);
}

#[test]
fn cart_speed_caps_at_two_without_hiding_extra_escorts_or_blockers() {
    for attacking in [true, false] {
        for (count, speed) in [0., 1.42, 1.60, 1.60, 1.60].into_iter().enumerate() {
            let mut g = solo_push();
            g.mission.cart.attacking = attacking;
            let pos = g.mission.cart.pos + Vec3::Y * 1.06;
            g.player.spawn_protection = 0.;
            g.player.pos = pos;
            g.player.hp = if attacking && count > 0 { 50. } else { 0. };
            for squad in [&mut g.allies, &mut g.enemies] {
                for (i, z) in squad.iter_mut().enumerate() {
                    z.pos = pos;
                    z.hp = if z.ally == attacking && i + usize::from(attacking) < count {
                        z.hp_max
                    } else {
                        0.
                    };
                }
            }
            g.update_escort(0.2);
            let c = &g.mission.cart;
            assert_eq!(c.attackers, count);
            assert!((c.travel - speed * 0.2).abs() < 0.0001, "{attacking} {count} {}", c.travel);
            if count == 4 {
                let before = c.travel;
                if attacking {
                    g.enemies[0].hp = 50.;
                } else {
                    g.player.hp = 50.;
                }
                g.update_escort(0.2);
                assert!(g.mission.cart.contested());
                assert_eq!(g.mission.cart.travel, before);
            }
        }
    }
}

#[test]
fn attacking_bot_pushes_the_cart_and_an_exposed_defender_stops_it() {
    let mut g = solo_push();
    let start = g.mission.cart.pos;
    g.update_escort(0.2);
    let c = &g.mission.cart;
    assert_eq!((c.attackers, c.defenders), (1, 0));
    assert!(dist(start, c.pos) > 0.2);
    assert!(dist(c.pos, g.allies[0].pos) < 0.001);
    let pushed = g.allies[0].surge.charge;
    assert!((pushed - c.travel / c.total * SURGE_DELIVERY).abs() < 0.0001);
    let stop = c.pos;
    g.enemies[0].hp = 55.;
    g.enemies[0].pos = stop + Vec3::Y * 1.06;
    g.enemies[0].attack = 0.8;
    g.update_escort(0.2);
    assert!(g.mission.cart.contested());
    assert_eq!(g.mission.cart.pos, stop);
    assert_eq!(g.allies[0].surge.charge, pushed);
    assert!((g.enemies[0].surge.charge - 0.2 * SURGE_HOLD_PER_SECOND).abs() < 0.0001);
    let stopped = g.enemies[0].surge.charge;
    g.enemies[0].spawn_protection = 0.5;
    g.update_escort(0.1);
    assert!(g.mission.cart.moving());
    g.enemies[0].spawn_protection = 0.;
    g.enemies[0].burrow = 0.5;
    g.update_escort(0.1);
    assert!(g.mission.cart.moving());
    assert_eq!(g.enemies[0].surge.charge, stopped);
    g.enemies[0].hp = 0.;
    g.player.hp = 50.;
    g.player.spawn_protection = 0.;
    g.player.pos = g.mission.cart.pos + Vec3::Y * 1.06;
    g.player.bonus_time = 1.;
    g.update_escort(0.1);
    assert_eq!(g.mission.cart.attackers, 1);
    assert_eq!(g.player.surge.charge, 0.);
    g.player.bonus_time = 0.;
    g.update_escort(0.1);
    assert_eq!(g.mission.cart.attackers, 2);
    let p = g.mission.cart.pos;
    g.world.obstacles.insert(
        0,
        Obstacle {
            x: p.x + 1.5,
            z: p.z,
            w: 0.28,
            d: 3.,
            base: 0.,
            h: 3.,
            shape: 0,
        },
    );
    assert!(!g.at_cart(p + Vec3::X * 2.5, 1.8));
    assert!(!g.at_cart(p - Vec3::Z * 5., 1.8));
    g.player.pos = p + Vec3::X * 2.5;
    let charge = g.player.surge.charge;
    g.update_escort(0.1);
    assert_eq!(g.player.surge.charge, charge);
}

#[test]
fn solo_push_beats_respawn_from_the_last_15m_but_not_from_checkpoint_b() {
    for map in &data().maps {
        for reverse in [false, true] {
            let mut g = match_on(&map.id);
            let solo_budget = (g.mission.cart.total / 1.42).ceil() as u32 + 2;
            if reverse {
                let first = Delivery {
                    meters: g.mission.cart.total,
                    seconds: solo_budget as f32,
                    complete: true,
                };
                g.start_escort(true, Some(first));
            }
            g.mission.cart.attacking = true;
            g.mission.cart.countdown = 0.;
            g.player.spawn_protection = 0.;
            g.player.pos = g.mission.cart.pos + Vec3::Y * 1.06;
            // Keep the squads at home. Only the rider moves with the deck.
            let mut respawn_at_b = None;
            let mut respawn_at_15m = None;
            for _ in 0..solo_budget * 45 {
                g.update_escort(1. / 45.);
                let c = &g.mission.cart;
                assert_eq!((c.attackers, c.defenders), (1, 0));
                if g.mission.captured == 2 {
                    let back = c.elapsed + g.respawn_delay(false);
                    respawn_at_b.get_or_insert(back);
                    if c.total - c.travel <= 15. {
                        respawn_at_15m.get_or_insert(back);
                    }
                }
                if g.result_left > 0. {
                    break;
                }
            }
            let finish = g.mission.cart.result();
            assert!(finish.complete);
            let early = respawn_at_b.unwrap();
            let late = respawn_at_15m.unwrap();
            assert!(
                early < finish.seconds && finish.seconds < late,
                "{} reverse={reverse} expected {early} < {} < {late}",
                map.id,
                finish.seconds
            );
        }
    }
}

#[test]
fn riders_move_with_the_corners_of_the_deck() {
    let mut g = solo_push();
    let start = g.mission.cart.pos;
    for d in [
        Vec3::new(0.85, 1.06, 0.85),
        Vec3::new(-0.85, 1.06, 0.85),
        Vec3::new(-0.85, 1.06, -0.85),
        Vec3::new(0.85, 1.06, -0.85),
    ] {
        g.player.hp = 100.;
        g.player.pos = g.mission.cart.pos + d;
        assert_eq!(
            floor_height(&g.world.obstacles, g.player.pos, PLAYER_RADIUS),
            1.06
        );
        g.update_escort(0.1);
        assert!(
            (g.player.pos - g.mission.cart.pos - d).length() < 0.0001,
            "{d:?}"
        );
    }
    assert!(dist(start, g.mission.cart.pos) > 0.5);
}

#[test]
fn cart_progress_credits_the_active_escorts_on_either_team() {
    for attacking in [false, true] {
        let mut g = solo_push();
        g.mission.cart.attacking = attacking;
        if !attacking {
            g.allies[0].hp = 0.;
            g.enemies[0].hp = 100.;
            g.enemies[0].pos = g.allies[0].pos;
        }
        for _ in 0..200 {
            g.update_escort(0.1);
            if g.mission.captured > 0 {
                break;
            }
        }
        assert_eq!(g.mission.captured, 1);
        let bots = if attacking { &g.allies } else { &g.enemies };
        let c = &g.mission.cart;
        assert!((bots[0].surge.charge - c.travel / c.total * SURGE_DELIVERY).abs() < 0.001);
        assert_eq!(bots[1].surge.charge, 0.);
        assert_eq!(g.player.surge.charge, 0.);
    }
}

#[test]
fn objective_charge_is_shared_and_requires_actual_progress_or_a_block() {
    for attacking in [true, false] {
        let mut g = solo_push();
        g.mission.cart.attacking = attacking;
        let p = g.mission.cart.pos + Vec3::Y * 1.06;
        let (attackers, defenders) = if attacking {
            (&mut g.allies, &mut g.enemies)
        } else {
            (&mut g.enemies, &mut g.allies)
        };
        for z in &mut attackers[..2] {
            z.pos = p;
            z.hp = z.hp_max;
        }
        defenders[0].hp = 0.;
        g.update_escort(0.2);
        let c = &g.mission.cart;
        let share = c.travel / c.total * SURGE_DELIVERY / 2.;
        let attackers = if attacking { &g.allies } else { &g.enemies };
        assert!((attackers[0].surge.charge - share).abs() < 0.0001);
        assert!((attackers[1].surge.charge - share).abs() < 0.0001);
        let (attackers, defenders) = if attacking {
            (&mut g.allies, &mut g.enemies)
        } else {
            (&mut g.enemies, &mut g.allies)
        };
        for z in attackers {
            z.hp = 0.;
        }
        for z in &mut defenders[..2] {
            z.pos = p;
            z.hp = z.hp_max;
        }
        g.update_escort(0.2);
        let defenders = if attacking { &g.enemies } else { &g.allies };
        assert_eq!(defenders[0].surge.charge, 0.);
        assert_eq!(defenders[1].surge.charge, 0.);
        let attackers = if attacking {
            &mut g.allies
        } else {
            &mut g.enemies
        };
        attackers[0].hp = attackers[0].hp_max;
        g.update_escort(0.2);
        let defenders = if attacking { &g.enemies } else { &g.allies };
        let share = 0.2 * SURGE_HOLD_PER_SECOND / 2.;
        assert!((defenders[0].surge.charge - share).abs() < 0.0001);
        assert!((defenders[1].surge.charge - share).abs() < 0.0001);
    }
}

#[test]
fn player_and_bot_share_escort_work_even_while_one_surge_is_active() {
    let mut g = solo_push();
    g.player.hp = g.player.hp_max;
    g.player.spawn_protection = 0.;
    g.player.pos = g.mission.cart.pos + Vec3::Y * 1.06;
    g.update_escort(0.2);
    let c = &g.mission.cart;
    let share = c.travel / c.total * SURGE_DELIVERY / 2.;
    assert!((g.player.surge.charge - share).abs() < 0.0001);
    assert!((g.allies[0].surge.charge - share).abs() < 0.0001);
    let before = c.travel;
    g.player.surge.remaining = 7.;
    g.player.surge.charge = 0.;
    g.update_escort(0.2);
    let c = &g.mission.cart;
    let added = (c.travel - before) / c.total * SURGE_DELIVERY / 2.;
    assert_eq!(g.player.surge.charge, 0.);
    assert!((g.allies[0].surge.charge - share - added).abs() < 0.0001);
}

#[test]
fn objective_charge_pauses_before_the_round_and_respects_overtime_and_deadlines() {
    let mut g = solo_push();
    g.mission.cart.countdown = 1.;
    g.step(0.25, &Input::default());
    assert_eq!(g.mission.cart.travel, 0.);
    assert_eq!(g.allies[0].surge.charge, 0.);
    g.mission.cart.countdown = 0.;
    g.mission.remaining = 0.;
    g.update_escort(0.2);
    assert!(g.mission.overtime);
    assert!(g.allies[0].surge.charge > 0.);
    let c = &mut g.mission.cart;
    c.first = Some(Delivery {
        meters: c.total,
        seconds: c.elapsed + 0.05,
        complete: true,
    });
    g.enemies[0].pos = c.pos + Vec3::Y * 1.06;
    g.enemies[0].hp = g.enemies[0].hp_max;
    g.update_escort(0.2);
    assert!(g.over.is_some());
    assert!((g.enemies[0].surge.charge - 0.05 * SURGE_HOLD_PER_SECOND).abs() < 0.0001);
}

#[test]
fn escort_replanning_at_a_stair_foot_moves_towards_the_next_corner() {
    // After the bend beyond B the path can leave a step along its wide side.
    // A fresh decision must not send the bot back to the step it just reached.
    let mut g = match_on("farol");
    let mut z = g.allies[0].clone();
    let goal = Vec3::new(20.499, 0., 7.946);
    for dz in [0., -0.004, 0.012] {
        z.pos = Vec3::new(12.7, 0.25, -0.8 + dz);
        let via = g.combat_waypoint(&z, goal).unwrap_or(goal);
        assert!(
            dist(z.pos, via) > space::WAYPOINT_REACH,
            "via {via:?} from {:?}",
            z.pos
        );
        assert!(g.world.walk_segment(z.pos, via, z.d.radius, z.d.height));
    }
}

#[test]
fn replan_between_the_rail_and_both_ends_and_decks_of_each_escort_stairway() {
    for (id, map) in &data().escorts {
        let mut game = match_on(id);
        let mut bot = game.allies[0].clone();
        for &i in &map.walkable {
            let o = &map.obstacles[i];
            // Include the 3.4 m ridge decks as well as the wide terraces
            // and first steps. A short tread alone is not a destination.
            if o.h > 0.28 && o.w.min(o.d) < 3. {
                continue;
            }
            let landing = map.ground_position(Vec3::new(o.x, o.h, o.z), bot.d.radius);
            let cart = &game.mission.cart;
            let rails = [0.33, 0.67].map(|fraction| cart.at(cart.total * fraction));
            for (from, goal) in rails.into_iter().flat_map(|p| [(landing, p), (p, landing)]) {
                bot.pos = from;
                // Replan at every corner as an actual bot does, not just once
                // on the deck. A local detour must eventually reach the rail.
                for _ in 0..48 {
                    let next = game.combat_waypoint(&bot, goal).unwrap_or(goal);
                    let last = bot.pos;
                    assert!(
                        dist(last, next) > space::WAYPOINT_REACH,
                        "{id}: {last:?} -> {next:?} on {from:?} to {goal:?}"
                    );
                    // Take the steps with the real body radius, including wall sliding.
                    for _ in 0..1000 {
                        let delta = flat(next - bot.pos);
                        if delta.length() <= space::WAYPOINT_REACH {
                            break;
                        }
                        game.world.move_ground_body(
                            &mut bot.pos,
                            delta.clamp_length_max(0.11),
                            bot.d.radius,
                            bot.d.height,
                        );
                    }
                    assert!(
                        dist(bot.pos, next) <= space::WAYPOINT_REACH,
                        "{id}: blocked at {:?} on {last:?} -> {next:?}",
                        bot.pos
                    );
                    if next == goal {
                        break;
                    }
                }
                assert!(
                    bot.pos.distance(goal) < 0.04,
                    "{id} from {from:?} ended at {:?}",
                    bot.pos
                );
            }
        }
    }
}

#[test]
fn round_result_keeps_the_finishing_view_before_sides_swap() {
    for attack in [false, true] {
        for delivered in [false, true] {
            let mut g = solo_push();
            let c = &mut g.mission.cart;
            c.attacking = attack;
            c.elapsed = 83.;
            c.index = if delivered { c.path.len() } else { 1 };
            c.travel = if delivered { c.total } else { 7.2 };
            c.pos = c.at(c.travel);
            let last = c.pos;
            g.player.down = 0.15;
            let eye = g.eye();
            let before = (g.time, g.player.yaw, g.mission.remaining, g.score);
            g.events.clear();
            g.finish_leg();
            assert!(g.mission.cart.first.is_none(), "troca imediata");
            let cue = if attack == delivered { "win" } else { "lose" };
            assert_eq!(g.events.iter().filter(|e| e.name == cue).count(), 1);
            g.events.clear();
            let noisy = Input {
                fire: true,
                turn: 1.,
                forward: 1.,
                ..Default::default()
            };
            for _ in 0..13 {
                g.step(0.25, &noisy);
                assert_eq!(g.mission.cart.pos, last);
                assert_eq!(g.eye(), eye);
                assert_eq!((g.time, g.player.yaw, g.mission.remaining, g.score), before);
                assert!(g.events.is_empty() && g.over.is_none());
                assert_eq!(g.player.down, 0.15);
            }
            g.step(0.25, &noisy);
            assert_eq!(g.events.iter().filter(|e| e.kind == "round").count(), 1);
            assert_eq!(g.mission.cart.first.unwrap().complete, delivered);
            assert_eq!(g.mission.cart.countdown, 6.);
            assert_eq!(g.mission.cart.attacking, !attack);
            assert_eq!(g.player.down, 0.);
            assert!(g.sheltered(g.player.pos, true) && g.over.is_none());
        }
    }
}

#[test]
fn side_swap_resets_combat_and_cover_preserving_the_roster_and_score() {
    let mut g = solo_push();
    let roster = |g: &Game| {
        g.allies
            .iter()
            .chain(&g.enemies)
            .map(|z| (z.id, z.kind.clone(), z.ally))
            .collect::<Vec<_>>()
    };
    let ids = roster(&g);
    let n = g.world.obstacles.len();
    let start = g.mission.cart.start;
    let end = g.mission.cart.at(g.mission.cart.total);
    g.update_escort(0.2);
    let meters = g.mission.cart.travel;
    let wall = Defense::new(DefenseKind::Wall, start, 0., true, 0);
    assert!(g.placement_issue(&wall).is_some());
    let path = &g.mission.cart.path;
    let future = Defense::new(DefenseKind::Wall, path.last().unwrap().pos, 0., true, 0);
    assert!(!g
        .mission
        .cart
        .clear_of_route(&future.bounds(), ROUTE_CLEARANCE, true));
    assert!(g.placement_issue(&future).is_some());
    g.deploy(future);
    g.player.surge.charge = 78.;
    g.allies[0].surge.charge = 90.;
    g.enemies[0].surge.charge = 100.;
    g.stats.kills = 4;
    g.score = 420;
    g.bullets.push(Bullet::default());
    g.fields.push(Field::default());
    finish_first_leg(&mut g);
    assert!(!g.mission.cart.attacking);
    assert_eq!(g.mission.cart.first.unwrap().meters, meters);
    assert!(dist(g.mission.cart.pos, end) < 0.001);
    assert_eq!(roster(&g), ids);
    assert_eq!((g.stats.kills, g.score), (4, 420));
    assert_eq!(g.player.hp, g.player.hp_max);
    assert!(g.allies.iter().chain(&g.enemies).all(|z| z.hp == z.hp_max));
    assert!(g.defenses.is_empty() && g.bullets.is_empty() && g.fields.is_empty());
    assert_eq!(g.world.obstacles.len(), n);
    assert_eq!(g.player.surge.charge, 0.);
    assert!(g
        .allies
        .iter()
        .chain(&g.enemies)
        .all(|z| z.surge.charge == 0.));
    assert!(g.over.is_none());
}

#[test]
fn stops_add_time_overtime_requires_presence_and_a_deadline_is_final() {
    let mut g = solo_push();
    for _ in 0..200 {
        g.update_escort(0.1);
        if g.mission.captured == 1 {
            break;
        }
    }
    assert!(g.mission.zones[0].done);
    assert!((g.mission.limit - ROUND_TIME - BONUS).abs() < 0.01);
    g.mission.remaining = 0.05;
    g.update_escort(0.1);
    assert!(g.mission.overtime);
    g.allies[0].hp = 0.;
    for _ in 0..24 {
        g.update_escort(0.1);
    }
    assert!(g.mission.cart.first.is_none());
    for _ in 0..2 {
        if g.result_left == 0. {
            g.update_escort(0.1);
        }
    }
    assert_eq!(g.result_left, RESULT_TIME);
    assert!(g.mission.cart.first.is_none());
    g = solo_push();
    g.mission.cart.first = Some(Delivery {
        meters: g.mission.cart.total,
        seconds: 18.,
        complete: true,
    });
    g.mission.remaining = 18.;
    for _ in 0..200 {
        g.update_escort(0.1);
        assert!(g.mission.remaining + g.mission.cart.elapsed <= 18.01);
        if g.over.is_some() {
            break;
        }
    }
    assert!(g.mission.captured > 0);
    let end = g.over.unwrap();
    assert!(!end.won && !end.draw);
}

#[test]
fn only_one_delivery_names_the_team_that_finished() {
    for (attacking, win, expected) in [
        (
            false,
            true,
            "Vocês entregaram em 61,65 s   ·   Rivais avançaram 37,8 m",
        ),
        (
            true,
            false,
            "Vocês avançaram 37,8 m   ·   Rivais entregaram em 61,65 s",
        ),
    ] {
        let mut g = solo_push();
        let c = &mut g.mission.cart;
        c.attacking = attacking;
        c.first = Some(Delivery {
            meters: c.total,
            seconds: 61.65,
            complete: true,
        });
        c.travel = 37.8;
        g.finish_leg();
        let end = g.over.unwrap();
        assert_eq!((end.won, end.draw), (win, false));
        assert_eq!(end.reason, expected);
    }
}

#[test]
fn results_use_shown_precision_and_correct_team_after_switch() {
    for (attacking, first, second, win, draw) in [
        (true, 12.31, 12.34, false, true),
        (true, 12.31, 12.36, true, false),
        (false, 12.31, 12.36, false, false),
        (false, 12.31, 12.2, true, false),
    ] {
        let mut g = solo_push();
        let c = &mut g.mission.cart;
        c.attacking = attacking;
        c.first = Some(Delivery {
            meters: first,
            ..Default::default()
        });
        c.travel = second;
        g.finish_leg();
        let end = g.over.unwrap();
        assert_eq!((end.won, end.draw), (win, draw));
    }
    for (first, win, draw) in [(80.01, true, false), (80.002, false, true)] {
        let mut g = solo_push();
        let c = &mut g.mission.cart;
        c.first = Some(Delivery {
            meters: c.total,
            seconds: first,
            complete: true,
        });
        c.elapsed = 80.;
        c.index = c.path.len();
        c.travel = c.total;
        g.finish_leg();
        let end = g.over.unwrap();
        assert_eq!((end.won, end.draw), (win, draw));
    }
}

// Repeatable balance experiment. Replace the human slot with a fourth
// AI-controlled plant, preserving the game's roster selection and respawns.
#[test]
#[ignore = "72 full-length matches at 45 Hz"]
fn measure_two_legs_with_eight_bots() {
    measure_escort(false);
}

#[test]
#[ignore = "36 pares de escalações diferentes, com as duas ordens de ataque"]
fn measure_varied_escort_lineups() {
    measure_escort(true);
}

fn measure_escort(vary: bool) {
    let mut wins = [0; 2];
    let mut reached = 0;
    let mut first_deliveries = 0;
    let mut partial_chases = 0;
    let mut contested = 0;
    let mut games = 0;
    let mut stalled = 0;
    for (n, map) in data().maps.iter().enumerate() {
        for base in [42199, 20047, 70911] {
            let seed = if vary {
                base + 0x9e3779b9 * (n as u64 + 1)
            } else {
                base
            };
            // Compare both attack orders with symmetric eight-bot rules.
            let lineup = Game::new_exhibition(
                Config {
                    mode: "equipes".into(),
                    side: "zombie".into(),
                    ..Default::default()
                },
                seed,
            )
            .enemies;
            for attacking in [true, false] {
                let mut g = Game::new_exhibition(
                    Config {
                        mode: "escolta".into(),
                        map: map.id.clone(),
                        ..Default::default()
                    },
                    seed,
                );
                let first_side = if attacking { 'P' } else { 'Z' };
                g.allies.clear();
                for z in &lineup {
                    let mut a = z.clone();
                    a.id = g.id();
                    a.ally = true;
                    g.allies.push(a);
                }
                if attacking {
                    let roster = |bots: &[Enemy]| {
                        bots.iter()
                            .map(|z| z.kind.as_str())
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    eprintln!(
                        "TIMES {} {seed} {} {}",
                        map.id,
                        roster(&g.allies),
                        roster(&g.enemies)
                    );
                }
                // Force each roster to attack first and second with normal spawns.
                // Remove the previous chassis before reconstructing the opening.
                g.world.obstacles.pop();
                g.start_escort(attacking, None);
                let observer = |g: &mut Game| {
                    g.player.hp = 0.;
                    g.player.down = f32::INFINITY;
                    g.player.pos = Vec3::new(99., 0., 99.);
                    g.player.spawn_protection = f32::MAX;
                };
                observer(&mut g);
                let mut second = false;
                let mut fight = [0u32; 2];
                let mut vacant = [0u32; 2];
                let mut peak = [0u32; 2];
                let mut gap = 0;
                let dt = 1. / 45.;
                for _ in 0..g.mission.cart.match_budget() * 45 {
                    if g.over.is_some() {
                        break;
                    }
                    g.step(dt, &Input::default());
                    g.events.clear();
                    if !second && g.mission.cart.first.is_some() {
                        second = true;
                        gap = 0;
                        observer(&mut g);
                    }
                    let c = &g.mission.cart;
                    if c.countdown > 0. || g.result_left > 0. {
                        continue;
                    }
                    let i = usize::from(second);
                    fight[i] += u32::from(c.contested());
                    if c.attackers == 0 {
                        vacant[i] += 1;
                        gap += 1;
                        peak[i] = gap.max(peak[i]);
                    } else {
                        gap = 0;
                    }
                }
                let end = g
                    .over
                    .as_ref()
                    .expect("a partida excedeu o tempo das duas rodadas e prorrogações");
                let c = &g.mission.cart;
                let a = c.first.unwrap();
                let b = c.result();
                let winner = if end.draw {
                    '='
                } else if end.won {
                    wins[0] += 1;
                    'P'
                } else {
                    wins[1] += 1;
                    'Z'
                };
                eprintln!("ESC {} {seed} {first_side} {winner} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",map.id,a.meters/c.total*100.,b.meters/c.total*100.,a.seconds,b.seconds,fight[0] as f32*dt,fight[1] as f32*dt,vacant[0] as f32*dt,vacant[1] as f32*dt,peak[0] as f32*dt,peak[1] as f32*dt);
                games += 1;
                // Only the first attack always gets the full course and time limit.
                // Overtaking a partial mark ends the return leg immediately.
                first_deliveries += u32::from(a.complete);
                partial_chases += u32::from(!a.complete && b.decimeters() > a.decimeters());
                reached += u32::from(a.complete) + u32::from(b.complete);
                contested += u32::from(fight.iter().sum::<u32>() > 0);
                stalled += u32::from(a.meters == 0.) + u32::from(b.meters == 0.);
            }
        }
    }
    eprintln!(
        "matches {games} contested {contested} completed legs {reached} stuck legs {stalled}"
    );
    eprintln!(
        "first deliveries {first_deliveries}/{games}, partial marks beaten on return {partial_chases}"
    );
    assert_eq!(games, 72);
    // The three fixed counters are a stress test. The broader draw should
    // give both factions a fighting chance, independent of who starts.
    let floor = if vary { games / 3 } else { games / 6 };
    assert!(
        wins[0].min(wins[1]) >= floor,
        "vitórias por facção {wins:?}"
    );
    assert!(contested >= games * 3 / 4);
    assert!(stalled < games / 4);
}

#[test]
fn districts_have_real_cover_between_exits_and_usable_high_ground() {
    assert_eq!(data().escorts.len(), 7);
    for (id, world) in &data().escorts {
        let game = match_on(id);
        let cart = &game.mission.cart;
        assert_eq!(game.world.id, format!("arena-longa-{id}"));
        assert!(cart.total > 150. && cart.total > cart.start.distance(cart.at(cart.total)) * 1.25);
        assert!(cart.opening_time() > ROUND_TIME && cart.stop_bonus() > BONUS);
        let mut decks = 0;
        for &index in &world.walkable {
            let o = world.obstacles[index];
            if o.w.min(o.d) < 4. {
                continue;
            }
            let foot = Vec3::new(o.x, o.h, o.z);
            assert!(o.h >= 2. && world.can_stand_height(foot, 0.5, 1.92));
            let eye = foot + Vec3::Y * 1.52;
            let shots = (0..cart.total as u32)
                .filter(|&d| {
                    let target = cart.at(d as f32) + Vec3::Y * 1.28;
                    eye.distance(target) < 22. && visible_segment(&world.obstacles, eye, target, 0.)
                })
                .count();
            assert!(
                shots >= 4,
                "{id} {foot:?} sem campo de visão útil para o trilho"
            );
            decks += 1;
        }
        assert_eq!(decks, 2);
    }
}

#[test]
fn opposing_base_exits_do_not_have_clear_firing_lines() {
    let mut exposed = Vec::new();
    for (id, world) in data().arenas_by_team.iter().chain(data().escorts.iter()) {
        let bases = world.bases.as_ref().unwrap();
        let outside = |room: &Room| {
            let mut points = Vec::new();
            for &entry in &room.entries {
                let dir = (point(entry) - room.center()).normalize();
                let side = Vec3::new(-dir.z, 0., dir.x);
                for shift in [-1., -0.5, 0., 0.5, 1.] {
                    for depth in [0.95, 1.5, 2.1] {
                        let foot = point(entry) + dir * depth + side * shift;
                        assert!(
                            world.can_stand_height(foot, 0.45, 1.89),
                            "{id} saída bloqueada: {foot:?}"
                        );
                        points.push(foot);
                    }
                }
            }
            for x in [-2.25, 0., 2.25] {
                for z in [-3.3, 0., 3.3] {
                    points.push(room.center() + Vec3::new(x, 0., z));
                }
            }
            points
        };
        let east = outside(&bases[1]);
        let west = outside(&bases[0]);
        assert_eq!((west.len(), east.len()), (54, 54), "{id}");
        // Check the real meshes, not an opaque approximation of an open
        // doorway or an invisible spawn curtain.
        let solid = world
            .obstacles
            .iter()
            .filter(|o| o.h > 0.)
            .copied()
            .collect::<Vec<_>>();
        let mut leaks = Vec::new();
        for &a in &west {
            for &b in &east {
                for h in [1.12, 1.65, 2.15] {
                    if visible_segment(&solid, a + Vec3::Y * h, b + Vec3::Y * h, 0.) {
                        leaks.push((a, b, h));
                    }
                }
            }
        }
        if !leaks.is_empty() {
            exposed.push(format!(
                "{id}: {} lines, e.g. {:?} and {:?}",
                leaks.len(),
                leaks.first(),
                leaks.last()
            ));
        }
    }
    assert!(exposed.is_empty(), "{exposed:#?}");
}

#[test]
fn embankments_are_two_way_flanks_with_smooth_camera_steps() {
    for id in data().escorts.keys() {
        let mut g = match_on(id);
        let crests: Vec<_> = g
            .world
            .walkable
            .iter()
            .map(|&i| g.world.obstacles[i])
            .filter(|o| (o.w.min(o.d) - 3.4).abs() < 0.001)
            .collect();
        assert_eq!(crests.len(), 2, "{id}");
        for crest in crests {
            let mid = Vec3::new(crest.x, crest.h, crest.z);
            let axis = if crest.w < crest.d { Vec3::X } else { Vec3::Z };
            for dir in [axis, -axis] {
                let foot = |direction: Vec3| {
                    (1..=48)
                        .map(|n| flat(mid) + direction * (n as f32 * 0.25))
                        .find(|&p| g.world.terrain_height(p, 0.55) == 0.)
                        .expect("abertura para a rua")
                };
                let (start, end) = (foot(-dir), foot(dir));
                assert!(
                    g.world.walk_segment(start, end, 0.55, 1.95),
                    "{id}: {start:?} → {end:?}"
                );
                g.player.pos = start;
                g.player.yaw = dir.x.atan2(-dir.z);
                g.player.step_offset = 0.;
                let input = Input {
                    forward: 1.,
                    ..Default::default()
                };
                let mut highest: f32 = 0.;
                for _ in 0..300 {
                    let old = g.eye();
                    g.move_player(1. / 45., &input);
                    assert!(
                        (g.eye().y - old.y).abs() < 0.13,
                        "{id}: salto de câmera em {old:?}"
                    );
                    assert!(g.player.grounded);
                    highest = highest.max(g.player.pos.y);
                    if (g.player.pos - end).dot(dir) >= 0. {
                        break;
                    }
                }
                assert!(
                    dist(g.player.pos, end) < 0.35
                        && g.player.pos.y == 0.
                        && (highest - crest.h).abs() < 0.002,
                    "{id}: {start:?} → {:?} / {end:?}",
                    g.player.pos
                );
            }
        }
    }
}

#[test]
fn the_long_return_journey_is_offset_after_each_stop() {
    for id in data().escorts.keys() {
        let mut g = match_on(id);
        for _ in 0..2 {
            let attacking = g.mission.cart.attacking;
            let mut waits = Vec::new();
            for stage in 0..=2 {
                g.mission.captured = stage;
                waits.push([g.respawn_delay(attacking), g.respawn_delay(!attacking)]);
            }
            assert_eq!(waits, [[12., 5.], [7., 10.], [5., 16.]], "{id}");
            if g.mission.cart.first.is_none() {
                finish_first_leg(&mut g);
            }
        }
    }
}

// Script the player's entrances, but run the real senses, routing, clock,
// collision, squad orders and objective on the long lighthouse layout.
#[test]
fn defenders_learn_a_terrace_then_switch_to_the_opposite_lane() {
    let mut g = match_on("farol");
    g.mission.cart.attacking = true;
    g.mission.cart.countdown = 0.;
    g.mission.cart.travel = 31.;
    let cart = g.mission.cart.at(31.);
    g.mission.cart.pos = cart;
    *g.world.obstacles.last_mut().unwrap() = g.mission.cart.body();
    g.allies.clear();
    g.enemies.clear();
    let terrace = Vec3::new(-18., 3.25, -26.4);
    let opposite = Vec3::new(-24., 0., -16.);
    g.player.spawn_protection = 0.;
    g.player.hp = 20000.;
    g.player.hp_max = g.player.hp;
    for (i, id) in ["marujo", "arqueiro", "cuspidor", "mergulhador"]
        .into_iter()
        .enumerate()
    {
        let mut a = g.squad_member(
            data().fighters.iter().find(|h| h.id == id).unwrap(),
            false,
            i,
        );
        a.hp = a.hp_max;
        a.pos = cart + Vec3::new([1.8, 7., -6., 11.][i], 0., 1.4);
        a.angle = (terrace.x - a.pos.x).atan2(terrace.z - a.pos.z);
        a.damage_at = -50.;
        g.enemies.push(a);
    }
    let expected = |g: &Game| g.known_route(&g.enemies[0], cart, 18.);
    // Optional offline replay. Never feed the spectator view back to a bot.
    let replay = std::env::var_os("BROTO_REPLAY").is_some();
    let point = |p: Vec3| [p.x, p.z].map(|x| (x * 100.).round() / 100.);
    if replay {
        let c = &g.mission.cart;
        let rail: Vec<_> = (0..=c.total.ceil() as usize)
            .map(|i| point(c.at((i as f32).min(c.total))))
            .collect();
        let walls: Vec<_> = g
            .world
            .obstacles
            .iter()
            .take(g.world.obstacles.len() - 1)
            .filter(|o| {
                o.base < 3.5
                    && o.h > 0.65
                    && (o.x - cart.x).abs() < 18. + o.w * 0.5
                    && (o.z - cart.z).abs() < 18. + o.d * 0.5
            })
            .map(|o| [o.x, o.z, o.w, o.d, o.h, o.base])
            .collect();
        println!(
            "FAROL {}",
            serde_json::json!({
                "cart":point(cart),"rail":rail,"radius":ESCORT_RADIUS,"walls":walls,
                "routes":[point(terrace),point(opposite)],
                "defenders":g.enemies.iter().map(|a| &a.kind).collect::<Vec<_>>()
            })
        );
    }
    let mut frame = 0;
    let mut observe = |g: &Game, firing: bool| {
        frame += 1;
        if !replay || frame % 3 != 0 {
            return;
        }
        let bots: Vec<_> = g
            .enemies
            .iter()
            .map(|z| {
                serde_json::json!({
                    "p":point(z.pos), "a":(z.angle*100.).round()/100.,
                    "goal":z.plan.map(point),"on":g.contesting_cart(z),
                    "tactic":format!("{:?}",z.tactic),
                    "target":z.target==Some(Target::Player),
                    "watch":z.watch.map(|w|[point(w.post),point(w.lane)]),
                    "flank":z.watch.is_some_and(|w|w.flank)
                })
            })
            .collect();
        println!(
            "LEITURA {}",
            serde_json::json!({
                "frame":frame, "player":point(g.player.pos), "hidden":g.hidden(),
                "fire":firing, "route":expected(g).map(point), "bots":bots
            })
        );
    };
    for (turn, p) in [terrace, opposite].into_iter().enumerate() {
        let mut watched = false;
        assert!(
            g.world.can_stand_height(p, PLAYER_RADIUS, 1.8),
            "entry {p:?}"
        );
        g.player.pos = p;
        // A flank behind solid cover can take more than one noisy visit
        // to be visible. Give defenders time to investigate before reacting.
        let visits = if turn == 0 { 3 } else { 6 };
        for visit in 0..visits {
            g.player.bonus_time = 0.;
            for _ in 0..45 {
                // On the far side a noisy attack draws attention to the
                // gap between the crates, outside the old sightline.
                g.step(
                    1. / 45.,
                    &Input {
                        fire: turn == 1,
                        ..Default::default()
                    },
                );
                observe(&g, turn == 1);
            }

            if visit == 0 && turn == 0 {
                assert_eq!(expected(&g), None);
            }
            g.player.bonus_time = 3.;
            g.lose_contact(Target::Player);
            for _ in 0..67 {
                g.step(1. / 45., &Input::default());
                observe(&g, false);
                assert!(g
                    .enemies
                    .iter()
                    .all(|z| z.target != Some(Target::Player)
                        && z.shot_target != Some(Target::Player)));
                let assigned = g.enemies.iter().filter(|a| a.watch.is_some()).count();
                assert!(assigned <= 2);
                watched |= g
                    .enemies
                    .iter()
                    .any(|a| a.watch.is_some_and(|o| o.lane.distance(p) < 3.));
            }
        }

        assert!(
            expected(&g).is_some_and(|spot| spot.distance(p) < 3.),
            "route for {p:?}: {:?}",
            expected(&g)
        );
        assert!(watched, "no guard assigned for {p:?}");
    }

    assert!(g.enemies.iter().any(|a| g.contesting_cart(a)));
    // No further sightings or shots: the route should expire in this very
    // match, not just on constructing a fresh one. The cart stays covered.
    g.player.bonus_time = 27.;
    for _ in 0..(24 * 45) {
        g.step(1. / 45., &Input::default());
        observe(&g, false);
        assert!(g
            .enemies
            .iter()
            .all(|a| a.target != Some(Target::Player) && a.shot_target != Some(Target::Player)));
    }
    assert!(g.over.is_none() && expected(&g).is_none());
    assert!(g.enemies.iter().all(|a| a.watch.is_none()));
    assert!(g.enemies.iter().any(|a| g.contesting_cart(a)));
    assert!(match_on("farol")
        .known_route(&g.enemies[0], cart, 18.)
        .is_none());
}

// Search the actual lanes for a clean shot from behind. Put a second fighter
// by the payload, so the team can answer pressure without abandoning it.
fn distant_burst(map: &str, attack: bool, gap: f32) -> Game {
    let mut g = Game::new(
        Config {
            mode: "escolta".into(),
            map: map.into(),
            plant: "milho".into(),
            ..Default::default()
        },
        63,
    );
    if g.mission.cart.attacking != attack {
        finish_first_leg(&mut g);
    }
    if let Some(prev) = &mut g.mission.cart.first {
        prev.meters = g.mission.cart.total;
    }
    g.mission.cart.countdown = 0.;
    g.time = 10.;
    g.allies.clear();
    g.enemies.clear();
    let guard = data().fighters.iter().find(|h| h.id == "geada").unwrap();
    let lead = data().fighters.iter().find(|h| h.id == "marujo").unwrap();
    for step in [5, 4, 6, 3, 7, 2, 8, 1, 9] {
        let cart = &mut g.mission.cart;
        cart.travel = cart.total * step as f32 / 10.;
        cart.index = cart.path.partition_point(|w| w.meters <= cart.travel);
        cart.pos = cart.at(cart.travel);
        let center = cart.pos;
        *g.world.obstacles.last_mut().unwrap() = cart.body();
        let free = |p| !g.in_base(p) && g.world.can_stand_height(p, 0.6, 2.);
        for j in 0..16 {
            let to = direction(j as f32 * std::f32::consts::TAU / 16., 0.);
            let pos = center + to * 5.;
            let keep = center - to * 2.;
            if !free(pos) || !free(keep) {
                continue;
            }
            for k in 0..72 {
                let away = direction(k as f32 * std::f32::consts::TAU / 72., 0.);
                let from = pos + away * gap;
                if !free(from)
                    || dist(from, keep) < gap
                    || !visible_segment(
                        &g.world.obstacles,
                        from + Vec3::Y * 1.60,
                        pos + Vec3::Y * 1.05,
                        0.04,
                    )
                {
                    continue;
                }
                g.player.pos = from;
                g.player.aim = 1.;
                g.player.yaw = (-away.x).atan2(away.z);
                g.player.pitch = (-0.55f32).atan2(gap);
                g.player.spawn_protection = 0.;
                for (i, (hero, spot)) in [(guard, pos), (lead, keep)].into_iter().enumerate() {
                    let mut z = g.squad_member(hero, false, i);
                    z.pos = spot;
                    z.hp = z.hp_max;
                    z.angle = (-away.x).atan2(-away.z);
                    z.capture = i == 1;
                    z.ability = 10.;
                    z.repath = 0.10;
                    g.enemies.push(z);
                }
                return g;
            }
        }
    }
    panic!("Sem corredor em {map} ataque={attack}");
}

#[test]
fn escorts_react_to_a_distant_hit_without_seeing_through_walls() {
    let mut hits = 0;
    let mut aware = 0;
    let mut protected = 0;
    let mut cart = 0;
    for map in &data().maps {
        for attack in [true, false] {
            let mut g = distant_burst(&map.id, attack, 36.);
            let mut changed = false;
            let mut warned = false;
            for frame in 0..54 {
                g.events.clear();
                g.step(
                    1. / 45.,
                    &Input {
                        fire: frame == 0,
                        aim: true,
                        ..Default::default()
                    },
                );
                let z = &g.enemies[0];
                if frame == 0 {
                    assert!(z.hp < z.hp_max, "{} {attack}", map.id);
                    assert!(!z.awareness.has_visual && z.target.is_none());
                    hits += 1;
                }
                if frame < 12 && z.awareness.memory(g.time).is_some() {
                    warned = true;
                }
                if matches!(
                    z.tactic,
                    Tactic::Cover | Tactic::Retreat | Tactic::Investigate | Tactic::Flank
                ) {
                    changed = true;
                }
                assert!(z.shot_target.is_none());
            }
            aware += usize::from(warned);
            protected += usize::from(changed);
            cart += usize::from(g.enemies.iter().any(|z| g.contesting_cart(z)));
        }
    }
    println!("MILHO_ESCOLTA hits={hits} aware={aware} maneuvers={protected} cart={cart}");
    assert_eq!(aware, hits);
    assert!(protected >= hits * 3 / 4 && cart >= hits * 3 / 4);
}

#[test]
fn a_blocked_shot_never_reports_a_bearing_or_tracks_the_player() {
    let mut g = distant_burst("vila", true, 36.);
    let pos = (g.enemies[0].pos + g.player.pos) * 0.5;
    // Cart occupies the last entry in the live obstacle list.
    let slot = g.world.obstacles.len() - 1;
    g.world.obstacles.insert(
        slot,
        Obstacle {
            x: pos.x,
            z: pos.z,
            w: 6.,
            d: 6.,
            h: 8.,
            base: 0.,
            shape: 0,
        },
    );
    for frame in 0..12 {
        g.step(
            1. / 45.,
            &Input {
                fire: frame == 0,
                aim: true,
                ..Default::default()
            },
        );
        let guard = &g.enemies[0];
        assert_eq!(guard.hp, guard.hp_max);
        assert!(guard.awareness.incoming(g.time).is_none());
        assert!(guard.target.is_none());
    }
}

#[test]
fn volley_reports_one_imprecise_bearing_then_the_memory_expires() {
    let mut g = distant_burst("vila", false, 36.);
    let fire = Input {
        fire: true,
        aim: true,
        ..Default::default()
    };
    g.step(1. / 45., &fire);
    let z = &mut g.enemies[0];
    let clue = z.awareness.incoming(g.time).unwrap();
    assert!(dist(clue, g.player.pos) > 3. && dist(z.pos, clue) < 31.);
    z.notice_impact(z.pos + Vec3::Z * 38., g.time + 0.18);
    assert_eq!(z.awareness.incoming(g.time + 0.2), Some(clue));
    assert!(z.awareness.incoming(g.time + 1.5).is_none());
    assert_eq!(z.awareness.memory(g.time + 1.5), Some(clue));
    assert_ne!(z.awareness.memory(g.time + 2.2), Some(clue));
    assert!(z.awareness.observed(g.time).is_none());
}
