use super::*;

fn room(mode: &str, sides: [bool; 3]) -> Game {
    let host = Config {
        mode: mode.into(),
        difficulty: 2,
        ..Default::default()
    };
    let guests = sides.map(|ally| Config {
        side: if ally { "plant" } else { "zombie" }.into(),
        plant: "milho".into(),
        fighter: "mergulhador".into(),
        ..host.clone()
    });
    Game::new_party(host, &guests, 58).unwrap()
}

fn row_stats(g: &Game, id: u64) -> MatchStats {
    g.match_rows()
        .into_iter()
        .find(|r| r.id == id)
        .unwrap()
        .stats
}

fn replica_for(g: &Game, i: usize) -> Game {
    let p = g.guests[i].as_ref().unwrap();
    Game::new_replica(p.config.clone(), 58, g.guest_id(i).unwrap()).unwrap()
}

#[test]
fn skins_follow_players_across_views_escort_legs_and_bot_handoffs() {
    let host = Config {
        mode: "escolta".into(),
        plant: "maracuja".into(),
        fighter: "mergulhador".into(),
        skin: Skin::Aurora,
        ..Default::default()
    };
    let plain = Config {
        skin: Skin::Original,
        ..host.clone()
    };
    let rival = Config {
        side: "zombie".into(),
        ..plain.clone()
    };
    let guests = [
        plain,
        Config {
            skin: Skin::Abyss,
            ..rival.clone()
        },
        rival,
    ];
    let mut game = Game::new_party(host.clone(), &guests, 58).unwrap();
    let mut clients = [0, 1, 2].map(|i| replica_for(&game, i));
    let ids = game.guest_ids;
    for leg in 0..2 {
        if leg == 1 {
            let cart = &game.mission.cart;
            game.start_escort(!cart.attacking, Some(cart.result()));
        }
        game.step_party(1. / 45., &Input::default(), &[]);
        for (i, client) in clients.iter_mut().enumerate() {
            let frame = game.guest_snapshot(i).unwrap();
            client.apply_snapshot(&frame).unwrap();
            assert_eq!(client.config.skin, guests[i].skin);
            for z in client.allies.iter().chain(&client.enemies) {
                let expected = match ids.iter().position(|&id| id == Some(z.id)) {
                    Some(j) if j == i => host.skin,
                    Some(j) => guests[j].skin,
                    None => Skin::Original,
                };
                assert_eq!(z.skin, expected);
            }
        }
        assert_eq!(game.config.skin, host.skin);
        for (i, config) in guests.iter().enumerate() {
            let slot = game.guests[i].as_ref().unwrap().slot;
            assert_eq!(game.bot(slot).skin, config.skin);
        }
    }
    game.drop_guest(1);
    let frame = game.guest_snapshot(2).unwrap();
    clients[2].apply_snapshot(&frame).unwrap();
    for view in [&game, &clients[2]] {
        let mut actors = view.enemies.iter().chain(&view.allies);
        let bot = actors.find(|z| Some(z.id) == ids[1]).unwrap();
        assert_eq!(bot.skin, Skin::Original);
    }
}

#[test]
fn skins_default_safely_and_incompatible_picks_cannot_join_a_room() {
    for json in [r#"{"map":"neve"}"#, r#"{"map":"neve","skin":"futura"}"#] {
        let saved: Config = serde_json::from_str(json).unwrap();
        assert_eq!(saved.map, "neve");
        assert_eq!(saved.skin, Skin::Original);
    }
    let plant = Config {
        mode: "equipes".into(),
        plant: "maracuja".into(),
        skin: Skin::Aurora,
        ..Default::default()
    };
    assert!(plant.valid_for_lan());
    let mut wrong = plant.clone();
    wrong.skin = Skin::Abyss;
    assert!(!wrong.valid_for_lan());
    assert!(Game::new_lan(plant, wrong.clone(), 11).is_err());
    assert_eq!(Game::new(wrong, 11).config.skin, Skin::Original);
}

#[test]
fn garden_bot_keeps_its_own_original_skin_even_on_the_same_hero() {
    let config = Config {
        plant: "maracuja".into(),
        skin: Skin::Aurora,
        ..Default::default()
    };
    let solo = Game::new_garden_with_bot(config.clone(), "maracuja", 11).unwrap();
    assert_eq!(solo.allies[0].skin, Skin::Original);
    let mut game = Game::new_lan(config.clone(), config, 11).unwrap();
    assert_eq!(game.allies[0].skin, Skin::Aurora);
    game.drop_guest(0);
    assert_eq!(game.config.skin, Skin::Aurora);
    assert_eq!(game.allies[0].skin, Skin::Original);
}

#[test]
fn party_validates_sizes_maps_and_names_before_changing_rosters() {
    let config = Config {
        mode: "equipes".into(),
        ..Default::default()
    };
    for (mode, n) in [("defesa", 2), ("equipes", 4), ("dominio", 0), ("treino", 1)] {
        let c = Config {
            mode: mode.into(),
            ..config.clone()
        };
        assert!(Game::new_party(c.clone(), &vec![c; n], 4).is_err());
    }
    let mut invalid = config.clone();
    invalid.map = "../".into();
    assert!(Game::new_party(config.clone(), &[config.clone(), invalid], 4).is_err());
    let mut g = room("equipes", [true, false, false]);
    let before = g
        .match_rows()
        .into_iter()
        .map(|r| r.hero.id.as_str())
        .collect::<Vec<_>>();
    assert!(g
        .set_party_bots(&["milho".into()], &["abacaxi".into()])
        .is_err());
    assert!(g.set_party_bots(&vec![String::new(); 3], &[]).is_err());
    assert_eq!(
        before,
        g.match_rows()
            .into_iter()
            .map(|r| r.hero.id.as_str())
            .collect::<Vec<_>>()
    );
    for mut g in [g, Game::new(config, 11)] {
        g.set_party_bots(&["milho".into(), "".into()], &["geada".into()])
            .unwrap();
        assert_eq!(
            g.allies.iter().find(|z| !g.is_human_id(z.id)).unwrap().kind,
            "milho"
        );
        assert_eq!(
            g.enemies
                .iter()
                .find(|z| !g.is_human_id(z.id))
                .unwrap()
                .kind,
            "geada"
        );
    }
}

#[test]
fn party_all_factions_and_modes_restore_stable_rosters_and_distinct_inputs() {
    for mode in ["equipes", "dominio", "escolta"] {
        for sides in [
            [true; 3],
            [true, false, true],
            [false, true, false],
            [false; 3],
        ] {
            let mut g = room(mode, sides);
            let mut clients = [0, 1, 2].map(|i| replica_for(&g, i));
            let ids = g.guest_ids;
            let slots = [0, 1, 2].map(|i| g.guests[i].as_ref().unwrap().slot);
            let host = g.player.pos;
            for i in 0..3 {
                let pos = g.bot(slots[i]).pos;
                assert!(dist(host, pos) > 0.8);
                assert!(slots[..i].iter().all(|&t| dist(g.bot(t).pos, pos) > 0.8));
                g.guest_look(i, i as f32 + 0.4, -0.3);
            }
            g.mission.cart.countdown = 0.;
            g.step_party(1. / 60., &Input::default(), &[]);
            for (i, client) in clients.iter_mut().enumerate() {
                client
                    .apply_snapshot(&g.guest_snapshot(i).unwrap())
                    .unwrap();
                assert_eq!(client.partner_id(), ids[i]);
                assert_eq!(client.player.pos, g.bot(slots[i]).pos);
                assert!((client.player.yaw - i as f32 - 0.4).abs() < 0.001);
                assert_eq!(client.match_rows().len(), 8);
                assert_eq!(client.enemies.len(), 4);
                assert_eq!(client.allies.len(), 3);
                assert_eq!(client.guest_ids, ids);
                for (j, id) in ids.iter().enumerate() {
                    let roster = if (j == i || sides[j]) == sides[i] {
                        &client.allies
                    } else {
                        &client.enemies
                    };
                    let z = roster.iter().find(|z| Some(z.id) == *id).unwrap();
                    assert_eq!(
                        z.pos,
                        if i == j {
                            g.player.pos
                        } else {
                            g.bot(slots[j]).pos
                        }
                    );
                }
            }
            if mode == "escolta" {
                let attacker = g.mission.cart.attacking;
                let leg = g.mission.cart.result();
                g.start_escort(!attacker, Some(leg));
                for (i, client) in clients.iter_mut().enumerate() {
                    client
                        .apply_snapshot(&g.guest_snapshot(i).unwrap())
                        .unwrap();
                    assert_eq!(client.mission.cart.attacking, sides[i] != attacker);
                    assert_eq!(client.player.hp, client.player.hp_max);
                    assert_eq!(client.player.pos, g.bot(slots[i]).pos);
                    assert!(slots[..i]
                        .iter()
                        .all(|&t| dist(g.bot(t).pos, client.player.pos) > 0.8));
                }
            }
            g.drop_guest(0);
            g.drop_guest(0);
            assert_eq!(g.guest_id(0), None);
            assert!(g.guest_snapshot(0).is_err());
            assert!(g.guest_snapshot(usize::MAX).is_err());
            assert!(!g.is_partner(slots[0]));
            g.guest_look(2, 1.75, 0.);
            g.mission.cart.countdown = 0.;
            g.step_party(1. / 45., &Input::default(), &[]);
            for i in 1..3 {
                assert_eq!(g.guest_id(i), ids[i]);
                clients[i]
                    .apply_snapshot(&g.guest_snapshot(i).unwrap())
                    .unwrap();
                assert_eq!(clients[i].guest_ids, [None, ids[1], ids[2]]);
                assert!(g.is_partner(slots[i]));
            }
            assert!((clients[2].player.yaw - 1.75).abs() < 0.001);
            g.drop_guest(1);
            g.drop_guest(2);
            let before = g.time;
            g.step_party(1. / 45., &Default::default(), &[]);
            assert!(g.time > before && g.match_rows().len() == 8);
        }
    }
}

#[test]
fn party_every_starting_lane_leaves_the_base_and_allows_primary_attacks() {
    let input = Input {
        forward: 1.,
        fire: true,
        ..Default::default()
    };
    let guests = std::array::from_fn::<_, 3, _>(|_| input.clone());
    let check = |g: &mut Game| {
        g.mission.cart.countdown = 0.;
        let mut crossings = [None; 4];
        for _ in 0..72 {
            g.step_party(1. / 45., &input, &guests);
            let positions = std::iter::once(g.player.pos)
                .chain(g.guests.iter().flatten().map(|p| p.player.pos));
            for (crossing, pos) in crossings.iter_mut().zip(positions) {
                if crossing.is_none() && !g.sheltered(pos, true) {
                    *crossing = Some(pos.z);
                }
            }
        }
        for (i, z) in crossings.iter().enumerate() {
            let shots = if i == 0 {
                g.stats.shots
            } else {
                g.guests[i - 1].as_ref().unwrap().stats.shots
            };
            assert!(
                z.is_some() && shots > 0,
                "{} {} {} slot {i}: {crossings:?}, {shots} shots",
                g.mode,
                g.config.map,
                g.config.side
            );
            for other in crossings[..i].iter().flatten() {
                assert!(
                    (z.unwrap() - other).abs() > PLAYER_RADIUS * 2.,
                    "{crossings:?}"
                );
            }
        }
    };
    for mode in ["equipes", "dominio", "escolta"] {
        for map in &data().maps {
            for side in ["plant", "zombie"] {
                let host = Config {
                    mode: mode.into(),
                    map: map.id.clone(),
                    side: side.into(),
                    ..Default::default()
                };
                let guest = Config {
                    plant: "milho".into(),
                    fighter: "ninja".into(),
                    ..host.clone()
                };
                let mut g =
                    Game::new_party(host, &[guest.clone(), guest.clone(), guest], 58).unwrap();
                check(&mut g);
                if mode == "escolta" {
                    g.start_escort(!g.mission.cart.attacking, Some(g.mission.cart.result()));
                    check(&mut g);
                }
            }
        }
    }
}

#[test]
fn party_dual_attacks_show_the_same_hand_in_all_four_views() {
    let host = Config {
        mode: "equipes".into(),
        plant: "maracuja".into(),
        difficulty: 2,
        ..Default::default()
    };
    let guests = [
        Config { plant: "cebola".into(), ..host.clone() },
        Config { plant: "pitaya".into(), ..host.clone() },
        Config { side: "zombie".into(), fighter: "ninja".into(), ..host.clone() },
    ];
    let mut g = Game::new_party(host, &guests, 58).unwrap();
    let mut clients = [0, 1, 2].map(|i| replica_for(&g, i));
    let input = Input { forward: 1., fire: true, ..Default::default() };
    let inputs = [0; 3].map(|_| input.clone());
    let mut seen = [[false; 2]; 4];
    for frame in 0..144 {
        g.step_party(1. / 45., &input, &inputs);
        if frame % 3 != 0 {
            continue;
        }
        let mut sides = [false; 4];
        for (j, p) in std::iter::once(&g.player)
            .chain(g.guests.iter().flatten().map(|partner| &partner.player))
            .enumerate()
        {
            let blade = j >= 2;
            let side = if blade { p.swing.combo != 1 } else { p.releases % 2 == 1 };
            if (blade && p.swing.active()) || (!blade && p.releases != 0) {
                assert_eq!(p.primary_side(blade), side);
                seen[j][usize::from(side)] = true;
            }
            sides[j] = p.primary_side(blade);
            if j > 0 {
                assert_eq!(g.bot(g.guests[j - 1].as_ref().unwrap().slot).melee_side, sides[j]);
            }
        }
        for (i, client) in clients.iter_mut().enumerate() {
            // A client may skip several shots between two displayed frames.
            if i == 0 && (30..87).contains(&frame) {
                continue;
            }
            client.apply_snapshot(&g.guest_snapshot(i).unwrap()).unwrap();
            assert_eq!(client.player.primary_side(i >= 1), sides[i + 1]);
            // Each client uses its own network ID for the host proxy.
            for (j, id) in g.guest_ids.iter().enumerate() {
                let remote = client.allies.iter().chain(&client.enemies)
                    .find(|z| Some(z.id) == *id).unwrap();
                assert_eq!(remote.melee_side, sides[if i == j { 0 } else { j + 1 }]);
            }
        }
    }
    assert_eq!(seen, [[true; 2]; 4]);
}

#[test]
fn party_guest_shot_maps_damage_feedback_score_and_respawn_in_all_four_views() {
    let mut g = room("equipes", [false, true, false]);
    let ids = g.guest_ids;
    let slots = [0, 1, 2].map(|i| g.guests[i].as_ref().unwrap().slot);
    let mut clients = [0, 1, 2].map(|i| replica_for(&g, i));
    g.world.obstacles.clear();
    g.world.walkable.clear();
    g.pickups.clear();
    g.player.pos = Vec3::X * 10.;
    g.events.clear();
    for z in g.allies.iter_mut().chain(&mut g.enemies) {
        z.pos = Vec3::X * 18.;
        z.spawn_protection = 5.;
    }
    for i in 0..3 {
        let p = g.guests[i].as_mut().unwrap();
        p.player.spawn_protection = 0.;
        p.events.clear();
        let z = g.bot_mut(slots[i]);
        z.spawn_protection = 0.;
    }
    g.bot_mut(slots[0]).pos = Vec3::X * -9.;
    g.bot_mut(slots[1]).pos = Vec3::Z * -2.;
    g.bot_mut(slots[2]).pos = Vec3::Z * 2.;
    g.bot_mut(slots[1]).hp = 1.;
    g.guest_look(2, 0., -0.06);
    let mut inputs: [Input; 3] = Default::default();
    inputs[2].fire = true;
    inputs[2].aim = true;
    g.step_party(1. / 45., &Input::default(), &inputs);
    assert!(g.guest_down(1));
    assert_eq!(row_stats(&g, ids[2].unwrap()).kills, 1);
    for (i, client) in clients.iter_mut().enumerate() {
        client
            .apply_snapshot(&g.guest_snapshot(i).unwrap())
            .unwrap();
        assert_eq!(
            client.events.iter().filter(|e| e.kind == "hurt").count(),
            usize::from(i == 1)
        );
        assert_eq!(client.stats.kills, u32::from(i == 2));
        assert_eq!(client.mission.friendly, u32::from(i != 1));
        assert_eq!(row_stats(&client, 0).deaths, u32::from(i == 1));
    }
    assert_eq!(g.stats.kills, 0);
    assert_eq!(g.mission.hostile, 1);
    assert!(!g
        .events
        .iter()
        .any(|e| matches!(e.kind.as_str(), "hurt" | "kill")));
    g.guests[1].as_mut().unwrap().player.down = 0.01;
    g.step_party(1. / 45., &Default::default(), &[]);
    assert!(!g.guest_down(1));
    assert_eq!(g.bot(slots[1]).hp, g.bot(slots[1]).hp_max);
}

#[test]
fn party_delayed_power_and_private_support_credit_keep_the_correct_owner() {
    let mut g = room("equipes", [false, true, false]);
    let caster = g.guest_id(2).unwrap();
    let target = g.guests[1].as_ref().unwrap().slot;
    let ally = g.guests[0].as_ref().unwrap().slot;
    g.bot_mut(target).pos = Vec3::ZERO;
    g.bot_mut(target).spawn_protection = 0.;
    g.guests[1].as_mut().unwrap().player.spawn_protection = 0.;
    let before = g.bot(target).hp;
    g.skill_damage(caster, false, target, 12., Vec3::Z);
    assert_eq!(g.bot(target).hp, before - 12.);
    g.with_member(0, |v| {
        let victim = v
            .enemies
            .iter()
            .position(|z| Some(z.id) == v.guest_id(1))
            .unwrap();
        v.skill_damage(caster, true, Target::Enemy(victim), 8., Vec3::Z);
    });
    assert_eq!(g.bot(target).hp, before - 20.);
    assert_eq!(g.guests[2].as_ref().unwrap().stats.damage, 20.);
    assert_eq!(g.stats.damage, 0.);
    g.credit_human_assistance(ally, 4.);
    assert_eq!(g.guests[0].as_ref().unwrap().stats.assistance, 4.);
    assert_eq!(g.guests[2].as_ref().unwrap().stats.assistance, 0.);
    assert_eq!(row_stats(&g, caster).damage, 20.);
    assert_eq!(row_stats(&g, 0).damage, 0.);
}

#[test]
fn party_surge_barrel_keeps_owner_and_fragments_once_after_the_surge_ends() {
    let host = Config {
        mode: "equipes".into(),
        plant: "abacaxi".into(),
        ..Default::default()
    };
    let guests = ["milho", "bambu", "bomba"].map(|id| {
        let mut config = host.clone();
        if id == "bomba" {
            config.side = "zombie".into();
            config.fighter = id.into();
        } else {
            config.plant = id.into();
        }
        config
    });
    let mut g = Game::new_party(host, &guests, 58).unwrap();
    let owner = g.guest_id(2).unwrap();
    let mut clients = [0, 1, 2].map(|i| replica_for(&g, i));
    g.world.obstacles.clear();
    g.world.walkable.clear();
    g.player.pos = Vec3::ZERO;
    g.player.spawn_protection = 0.;
    g.player.invulnerable = 0.;
    g.events.clear();
    for z in g.allies.iter_mut().chain(&mut g.enemies) {
        z.pos = Vec3::X * 18.;
    }
    for player in g.guests.iter_mut().flatten() {
        player.events.clear();
    }
    g.with_member(2, |v| {
        v.player.pos = Vec3::Z * 4.;
        v.player.yaw = 0.;
        v.player.pitch = -0.19;
        v.player.surge.charge = 100.;
        v.player_surge();
        v.tick_surge(Target::Player, 6.95);
        v.shoot();
        v.tick_surge(Target::Player, 0.06);
        assert!(!v.player.surge.active());
    });
    assert_eq!(g.bullets[0].team_owner, Some(owner));
    assert!(g.bullets[0].splinters);
    for _ in 0..30 {
        g.update_projectiles(1. / 60.);
        if g.bullets.is_empty() {
            break;
        }
    }
    assert!(g.fields.iter().any(|f| f.owner == owner && f.splinters));
    let hp = g.player.hp;
    g.update_areas(0.51);
    g.update_areas(0.51);
    g.relay_frame(0);
    assert!(g.player.hp < hp);
    assert!((row_stats(&g, owner).damage - (hp - g.player.hp)).abs() < 0.001);
    assert_eq!(row_stats(&g, 0).damage, 0.);
    let shards = |events: &[Event]| events.iter().filter(|e| e.style == "keg_splinter").count();
    assert_eq!(shards(&g.events), 8);
    for (i, client) in clients.iter_mut().enumerate() {
        client.apply_snapshot(&g.guest_snapshot(i).unwrap()).unwrap();
        assert_eq!(shards(&client.events), 8);
        assert_eq!(client.stats.damage > 0., i == 2);
    }
}

#[test]
fn party_disconnect_extinguishes_only_the_departing_casters_burns() {
    let mut g = room("equipes", [false, true, false]);
    let departed = g.guest_id(0).unwrap();
    let remaining = g.guest_id(2).unwrap();
    let teammate = g.guests[1].as_ref().unwrap().slot;
    let mut replica = replica_for(&g, 1);
    g.world.obstacles.clear();
    g.player.pos = Vec3::ZERO;
    g.player.spawn_protection = 0.;
    g.guests[1].as_mut().unwrap().player.spawn_protection = 0.;
    for z in g.allies.iter_mut().chain(&mut g.enemies) {
        z.frozen = 5.;
        z.spawn_protection = 0.;
    }
    // A rival's field reaches the host, an allied human and an allied bot.
    // A separate field belongs to a rival whose controller stays connected.
    g.bot_mut(teammate).pos = Vec3::Z;
    let mut bots = g
        .allies
        .iter_mut()
        .filter(|z| z.id != g.guest_ids[1].unwrap());
    let a = bots.next().unwrap();
    a.pos = -Vec3::Z;
    let b = bots.next().unwrap();
    b.pos = Vec3::X * 6.;
    for (i, pos) in [(0, Vec3::ZERO), (2, Vec3::X * 6.)] {
        g.with_member(i, |v| v.field("fire", pos, 2., 0.6, "#ff2828", 1., 0));
    }
    g.update_areas(1. / 45.);
    g.fields.clear();
    let still_lit = |g: &Game| {
        g.allies
            .iter()
            .find(|z| z.burn_owner == remaining)
            .unwrap()
            .burn
    };
    let duration = still_lit(&g);
    assert!(duration > 0. && g.player.conditions.burn_until > g.time);
    assert_eq!(
        g.allies.iter().filter(|z| z.burn_owner == departed).count(),
        2
    );
    g.drop_guest(0);
    assert_eq!(g.player.conditions.burn_until, 0.);
    assert_eq!(still_lit(&g), duration);
    let damage = row_stats(&g, remaining).damage;
    for _ in 0..90 {
        g.step_party(1. / 45., &Input::default(), &[]);
    }
    assert!((g.time - 2.).abs() < 0.001);
    assert!(row_stats(&g, remaining).damage > damage);
    assert!(g
        .allies
        .iter()
        .all(|z| z.burn == 0. && z.burn_owner != departed));
    assert_eq!(g.host_proxy.as_ref().unwrap().burn, 0.);
    assert_eq!(g.player.conditions.burn_until, 0.);
    replica
        .apply_snapshot(&g.guest_snapshot(1).unwrap())
        .unwrap();
    assert_eq!(replica.player.conditions.burn_until, 0.);
}

#[test]
fn party_beam_tether_and_hurt_route_between_guests_and_host_without_echo() {
    let mut g = room("equipes", [false, true, false]);
    g.events.clear();
    for p in g.guests.iter_mut().flatten() {
        p.events.clear();
        p.to_host.clear();
    }
    let guest = g.guest_id(0).unwrap();
    let victim = g.guest_id(1).unwrap();
    g.with_member(0, |v| {
        v.emit(
            "beam",
            Event {
                actor: Some(0),
                id: victim,
                style: "tether_pull".into(),
                ..Default::default()
            },
        );
        v.emit("damage", Event::default());
        let index = v.enemies.iter().position(|z| z.id == victim).unwrap();
        v.partner_hurt(Target::Enemy(index), Vec3::Z, 8.);
    });
    g.relay_frame(0);
    let verify = |events: &[Event], shooter: u64, pulled: u64, hurt: bool| {
        let mut beams = events.iter().filter(|e| e.kind == "beam");
        let beam = beams.next().unwrap();
        assert_eq!((beam.actor, beam.id), (Some(shooter), pulled));
        assert!(beams.next().is_none());
        assert_eq!(events.iter().any(|e| e.kind == "hurt"), hurt);
        assert_eq!(events.iter().any(|e| e.kind == "damage"), shooter == 0);
    };
    verify(&g.events, guest, victim, false);
    for i in 0..3 {
        let mut v = replica_for(&g, i);
        v.apply_snapshot(&g.guest_snapshot(i).unwrap()).unwrap();
        verify(
            &v.events,
            if i == 0 { 0 } else { guest },
            if i == 1 { 0 } else { victim },
            i == 1,
        );
        v.events.clear();
        v.apply_snapshot(&g.guest_snapshot(i).unwrap()).unwrap();
        assert!(v.events.is_empty());
    }
}

#[test]
fn party_capture_rewards_only_humans_on_the_correct_zone() {
    let mut g = room("dominio", [true, false, true]);
    let slots = [0, 1, 2].map(|i| g.guests[i].as_ref().unwrap().slot);
    let inside = g.mission.zones[0].pos;
    g.world.obstacles.clear();
    g.player.pos = inside + Vec3::X * 10.;
    for z in g.allies.iter_mut().chain(&mut g.enemies) {
        z.pos = inside + Vec3::X * 16.;
        z.spawn_protection = 0.;
    }
    for i in [0, 2] {
        g.bot_mut(slots[i]).pos = inside;
        g.guests[i].as_mut().unwrap().player.spawn_protection = 0.;
    }
    g.mission.zones[0].value = 0.999;
    g.step_party(1. / 45., &Input::default(), &[]);
    assert_eq!(
        g.guests[0].as_ref().unwrap().score,
        g.guests[2].as_ref().unwrap().score
    );
    assert!(g.guests[0].as_ref().unwrap().score > 0);
    assert_eq!(g.guests[1].as_ref().unwrap().score, 0);
    assert_eq!(g.score, 0);
}

#[test]
fn party_auto_bots_use_hard_ai_on_both_sides_and_in_guest_frames() {
    for mode in ["equipes", "dominio", "escolta"] {
        let host = Config {
            mode: mode.into(),
            difficulty: 2,
            ..Default::default()
        };
        let mut g = Game::new_lan(host.clone(), host.clone(), 15).unwrap();
        let mut v = replica_for(&g, 0);
        let mut solo = Game::new(host, 15);
        for party in [&mut solo, &mut g] {
            party.set_party_bots(&[], &[]).unwrap();
            assert_eq!(party.rival_level(true), 2);
            assert_eq!(party.rival_level(false), 2);
            for z in party
                .allies
                .iter()
                .chain(&party.enemies)
                .filter(|z| !party.is_human_id(z.id))
            {
                assert_eq!(
                    z.hp_max,
                    (z.hero.unwrap().hp * 1.22 * data().difficulties[2].hp).round()
                );
            }
        }
        v.apply_snapshot(&g.guest_snapshot(0).unwrap()).unwrap();
        assert_eq!(v.rival_level(true), 2);
        g.drop_guest(0);
        assert_eq!(g.rival_level(true), 2);
        assert_eq!(g.rival_level(false), 2);
    }
}
