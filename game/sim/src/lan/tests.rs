use super::*;
fn pair(mode: &str, ally: bool) -> Game {
    let host = Config {
        mode: mode.into(),
        ..Default::default()
    };
    let guest = Config {
        plant: "milho".into(),
        side: if ally { "plant" } else { "zombie" }.into(),
        fighter: "geada".into(),
        ..host.clone()
    };
    Game::new_lan(host, guest, 58).unwrap()
}
#[test]
fn lan_draft_keeps_both_close_combat_choices_and_picks_ranged_backup() {
    for side in ["plant", "zombie"] {
        for seed in [19, 42199, 20047, 70911] {
            let host = Config {
                mode: "escolta".into(),
                plant: "dioneia".into(),
                ..Default::default()
            };
            let guest = Config {
                side: side.into(),
                plant: "vitoria".into(),
                fighter: "ninja".into(),
                ..host.clone()
            };
            let g = Game::new_lan(host, guest, seed).unwrap();
            let partner = g.guests[0].as_ref().unwrap();
            assert_eq!(g.hero.id, "dioneia");
            assert_eq!(
                g.bot(partner.slot).kind,
                if side == "plant" { "vitoria" } else { "ninja" }
            );
            for (team, humans_chose_melee) in [(&g.allies, true), (&g.enemies, side == "zombie")] {
                if humans_chose_melee {
                    assert!(team
                        .iter()
                        .all(|z| Some(z.id) == g.partner_id || crate::melee(&z.kind).is_none()));
                }
            }
        }
    }
}

#[test]
fn lan_guest_takes_the_right_attack_slot_regardless_of_draft_order() {
    for (host_id, guest_id) in [("bambu", "ninja"), ("dioneia", "arqueiro")] {
        for seed in [5, 19, 42199, 70911] {
            let host = Config {
                mode: "escolta".into(),
                plant: host_id.into(),
                ..Default::default()
            };
            let guest = Config {
                side: "zombie".into(),
                fighter: guest_id.into(),
                ..host.clone()
            };
            let g = Game::new_lan(host, guest, seed).unwrap();
            assert_eq!(g.bot(g.guests[0].as_ref().unwrap().slot).kind, guest_id);
            assert!(host_id == "bambu" || g.allies.iter().any(|z| z.kind == "bambu"));
            assert!(
                crate::melee(host_id).is_some()
                    || g.allies.iter().any(|z| crate::melee(&z.kind).is_some())
            );
            assert!(g.enemies.iter().any(|z| crate::melee(&z.kind).is_some()));
            assert_eq!(
                g.enemies
                    .iter()
                    .filter(|z| matches!(z.kind.as_str(), "arqueiro" | "mergulhador"))
                    .count(),
                1,
                "{host_id} {guest_id} {seed}"
            );
        }
    }
}

#[test]
fn lan_friends_sharing_a_role_keep_support_defense_and_ranged_backup() {
    for (host, guest) in [
        ("hortela", "hortela"),
        ("hortela", "lavanda"),
        ("vitoria", "lirio"),
        ("milho", "pimenta"),
    ] {
        for seed in [5, 19, 42199, 70911] {
            let config = Config {
                mode: "escolta".into(),
                plant: host.into(),
                ..Default::default()
            };
            let partner = Config {
                plant: guest.into(),
                ..config.clone()
            };
            let g = Game::new_lan(config, partner, seed).unwrap();
            let ids: Vec<_> = std::iter::once(g.hero.id.as_str())
                .chain(g.allies.iter().map(|z| z.kind.as_str()))
                .collect();
            assert_eq!(ids[0], host);
            assert_eq!(g.bot(g.guests[0].as_ref().unwrap().slot).kind, guest);
            for role in [Category::Defense, Category::Support] {
                assert!(ids.iter().any(|id| Category::of(id) == role), "{ids:?}");
            }
            assert_eq!(
                ids.contains(&"bambu"),
                g.enemies
                    .iter()
                    .any(|z| matches!(z.kind.as_str(), "arqueiro" | "mergulhador")),
                "{ids:?}"
            );
        }
    }
}

#[test]
fn distinct_perspectives_have_eight_actors_on_the_same_map() {
    for mode in ["equipes", "dominio", "escolta", "defesa"] {
        for ally in [true, false] {
            if mode == "defesa" && !ally {
                continue;
            }
            let mut g = pair(mode, ally);
            let p = g.guests[0].as_ref().unwrap();
            let mut replica =
                Game::new_replica(p.config.clone(), 58, g.partner_id().unwrap()).unwrap();
            let host = g.player.pos;
            let guest = p.player.pos;
            assert!(dist(host, guest) > 0.8);
            let cart = g.mission.cart.attacking;
            for _ in 0..3 {
                let frame = g.partner_snapshot().unwrap();
                replica.apply_snapshot(&frame).unwrap();
                assert_eq!(g.player.pos, host);
                assert_eq!(replica.player.pos, guest);
                if mode == "escolta" {
                    assert_eq!(replica.mission.cart.attacking, cart == ally);
                }
                for v in [&g, &replica] {
                    if v.teams {
                        assert_eq!(v.enemies.len(), 4);
                        assert_eq!(v.allies.len(), 3);
                    }
                    let side = if ally { &v.allies } else { &v.enemies };
                    assert_eq!(
                        side.iter()
                            .find(|z| Some(z.id) == v.partner_id())
                            .unwrap()
                            .pos,
                        if v.hero.id == g.hero.id { guest } else { host }
                    );
                }
            }
        }
    }
}

fn replica(g: &Game) -> Game {
    let p = g.guests[0].as_ref().unwrap();
    Game::new_replica(p.config.clone(), 58, g.partner_id().unwrap()).unwrap()
}

fn check_frame(g: &mut Game, client: &mut Game) -> usize {
    let p = g.guests[0].as_ref().unwrap();
    let ally = matches!(p.slot, Target::Ally(_));
    let origin = g.player.pos;
    let other = g.bot(p.slot).pos;
    client.events.clear();
    let packet = g.partner_snapshot().unwrap();
    client.apply_snapshot(&packet).unwrap_or_else(|e| {
        panic!(
            "{} em {} aos {:.3}s, {} e {}: {e}",
            g.mode, g.config.map, g.time, g.hero.id, client.hero.id
        )
    });
    assert_eq!(origin, g.player.pos);
    assert!(client.player.pos.distance(other) < 0.001);
    assert_eq!(g.over.is_some(), client.over.is_some());
    if let Some(o) = &g.over {
        let their = client.over.as_ref().unwrap();
        assert_eq!(their.draw, o.draw);
        if !o.draw {
            assert_eq!(their.won, o.won == ally);
        }
    }
    if g.teams {
        assert_eq!(
            client.mission.friendly,
            if ally {
                g.mission.friendly
            } else {
                g.mission.hostile
            }
        );
        let us = g.match_rows();
        let them = client.match_rows();
        assert_eq!(them.len(), 8);
        for row in us {
            let id = if row.id == 0 {
                g.partner_id().unwrap()
            } else if Some(row.id) == g.partner_id() {
                0
            } else {
                row.id
            };
            let r = them.iter().find(|p| p.id == id).unwrap();
            assert_eq!(row.hero.id, r.hero.id);
            assert_eq!(row.friendly == ally, r.friendly);
            assert_eq!(row.stats, r.stats);
        }
    }
    packet.len()
}

#[test]
fn all_maps_open_with_distinct_players_and_a_consistent_perspective() {
    for map in &data().maps {
        for mode in ["defesa", "equipes", "dominio", "escolta"] {
            if !data().supports(mode, &map.id) {
                continue;
            }
            for ally in [true, false] {
                if !ally && mode == "defesa" {
                    continue;
                }
                let side = if mode == "defesa" { "plant" } else { "zombie" };
                let host = Config {
                    mode: mode.into(),
                    map: map.id.clone(),
                    side: side.into(),
                    ..Default::default()
                };
                let guest = Config {
                    plant: "milho".into(),
                    fighter: "geada".into(),
                    side: if ally { side } else { "plant" }.into(),
                    ..host.clone()
                };
                let mut game = Game::new_lan(host, guest, 58).unwrap();
                let mut client = replica(&game);
                check_frame(&mut game, &mut client);
                assert!(dist(game.player.pos, client.player.pos) > 0.9);
                assert_eq!(game.undead == client.undead, ally);
                if game.teams {
                    assert!(game.sheltered(game.player.pos, true));
                    assert!(game.sheltered(client.player.pos, ally));
                }
            }
        }
    }
}

#[test]
#[ignore = "sete partidas completas a 45 Hz com quadros de rede"]
fn full_matches() {
    let mut frames = 0usize;
    let mut bytes = 0usize;
    let mut peak = 0;
    for mode in ["equipes", "dominio", "escolta", "defesa"] {
        for ally in [true, false] {
            if !ally && mode == "defesa" {
                continue;
            }
            let mut g = pair(mode, ally);
            let mut client = replica(&g);
            let mut leg = false;
            let mut last_down = [false; 2];
            let mut falls = [0; 2];
            let budget = if mode == "defesa" {
                DEFENSE_WAVES * 120
            } else {
                1100
            };
            for i in 0..(45 * budget) {
                if g.waiting_for_perk() {
                    assert!(g.choose_partner(0));
                    assert!(g.choose(1));
                }
                let make = |j: u32| Input {
                    forward: if j % 340 < 280 { 1. } else { -1. },
                    side: if j % 170 < 85 { 0.48 } else { -0.48 },
                    fire: j % 210 < 196,
                    jump: j % 186 == 4,
                    dash: j % 360 == 74,
                    power: j % 290 == 0,
                    surge: j % 216 == 67,
                    ..Default::default()
                };
                g.events.clear();
                g.step_lan(1. / 45., &make(i), &make(i + 15));
                let down = [g.player.down > 0., g.partner_down()];
                for k in 0..2 {
                    if down[k] && !last_down[k] {
                        falls[k] += 1;
                    }
                }
                last_down = down;
                leg |= g.mission.cart.first.is_some();
                if i % 23 == 0 || g.waiting_for_perk() || g.result_left > 0. || g.over.is_some() {
                    let n = check_frame(&mut g, &mut client);
                    bytes += n;
                    frames += 1;
                    peak = peak.max(n);
                }
                if g.over.is_some() && g.result_left == 0. {
                    break;
                }
            }
            assert!(g.over.is_some(), "{mode}, ally={ally}");
            if mode == "escolta" {
                assert!(leg);
            }
            println!(
                "{} ally={} {:.2}s {:?}, tiros={} e {}, mortes={falls:?}",
                mode,
                ally,
                g.time,
                g.over.as_ref().unwrap().reason,
                g.stats.shots,
                client.stats.shots
            );
        }
    }
    println!("frames={frames} mean={} peak={peak}", bytes / frames);
}

fn expose(g: &mut Game) -> Target {
    let slot = g.guests[0].as_ref().unwrap().slot;
    g.player.pos = Vec3::X * 2.;
    g.player.spawn_protection = 0.;
    let guest = g.bot_mut(slot);
    guest.pos = Vec3::ZERO;
    guest.spawn_protection = 0.;
    g.guests[0].as_mut().unwrap().player.spawn_protection = 0.;
    slot
}

#[test]
fn remote_diver_holds_his_sightline_without_a_shot() {
    let host = Config {
        mode: "equipes".into(),
        plant: "maracuja".into(),
        fighter: "mergulhador".into(),
        side: "zombie".into(),
        skin: Skin::Abyss,
        ..Default::default()
    };
    let guest = Config {
        side: "plant".into(),
        skin: Skin::Aurora,
        ..host.clone()
    };
    let mut game = Game::new_lan(host, guest, 58).unwrap();
    let mut client = replica(&game);
    expose(&mut game);
    game.player.pitch = 0.28;
    for aim in [true, false] {
        let keys = Input {
            aim,
            ..Default::default()
        };
        for _ in 0..36 {
            game.step_lan(1. / 60., &keys, &Input::default());
        }
        check_frame(&mut game, &mut client);
        let body = client
            .enemies
            .iter()
            .find(|z| z.skin == Skin::Abyss)
            .unwrap();
        assert_eq!(body.wind, 0.);
        assert_eq!(body.attack, 0.);
        assert_eq!(game.stats.shots, 0);
        assert_eq!(body.scope.is_some(), aim);
        let pitch = if aim { game.player.pitch } else { 0. };
        assert!((body.aim_angles().0 - pitch).abs() < 0.001);
    }
}

#[test]
fn skins_preserve_combat_damage_movement_and_hitboxes() {
    fn duel(side: &str, id: &str, skin: Skin) -> Game {
        let host = Config {
            mode: "equipes".into(),
            plant: if side == "plant" { id } else { "maracuja" }.into(),
            fighter: if side == "zombie" { id } else { "mergulhador" }.into(),
            side: side.into(),
            skin,
            ..Default::default()
        };
        let guest = Config {
            side: if side == "plant" { "zombie" } else { "plant" }.into(),
            skin: Skin::Original,
            ..host.clone()
        };
        let mut g = Game::new_lan(host, guest, 58).unwrap();
        let slot = expose(&mut g);
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.pickups.clear();
        g.player.pos = Vec3::Z * 2.;
        g.player.yaw = 0.;
        g.player.pitch = -0.06;
        // Compare the same first strike for every skin. Short weapons
        // need to start within reach before the first swing resolves.
        let gap = crate::melee(id).map_or(4., |weapon| weapon.reach);
        g.bot_mut(slot).pos = g.player.pos - Vec3::Z * gap;
        let start = g.player.pos;
        for i in 0..45 {
            let input = Input {
                fire: i < 20,
                forward: 1.,
                ..Default::default()
            };
            g.step_lan(1. / 45., &input, &Input::default());
        }
        assert_ne!(g.player.pos, start);
        assert!(g.stats.damage > 0., "no hits for {id}");
        g
    }
    let db = data();
    let plants = db.plants.iter().map(|h| ("plant", &h.id));
    let zombies = db.fighters.iter().map(|h| ("zombie", &h.id));
    for (side, id) in plants.chain(zombies) {
        let original = duel(side, id, Skin::Original);
        for skin in Skin::choices(id).unwrap().into_iter().skip(1) {
            let variant = duel(side, id, skin);
            assert_eq!(variant.config.skin, skin);
            assert_eq!(
                variant.target_hit_height(Target::Player),
                original.target_hit_height(Target::Player)
            );
            let body = variant.host_proxy.as_ref().unwrap();
            let base = original.host_proxy.as_ref().unwrap();
            assert_eq!(body.skin, skin);
            assert_eq!(body.d.radius, base.d.radius);
            assert_eq!(body.hit_height(), base.hit_height());
            assert_eq!(variant.player.pos, original.player.pos);
            assert_eq!(variant.stats.damage, original.stats.damage);
            assert_eq!(variant.snapshot().unwrap(), original.snapshot().unwrap());
        }
    }
}

#[test]
fn lan_impulse_and_freeze_affect_both_humans_once() {
    let mut g = pair("equipes", true);
    let slot = expose(&mut g);
    for actor in [Target::Player, slot] {
        g.status_target(actor, 0.2, 1.2);
        g.push_target(actor, g.target_pos(actor) - Vec3::Z, 2.);
    }
    let dt = 1. / 45.;
    g.advance_impulses(dt);
    g.update_humans(dt, &Default::default());
    let p = &g.player;
    let other = g.bot(slot);
    assert!(
        (p.impulse.remaining() - other.impulse.remaining()).abs() < 0.001,
        "impulso {} {}",
        p.impulse.remaining(),
        other.impulse.remaining()
    );
    assert!((p.slow - other.slow).abs() < 0.001 && other.frozen == 0.);
}

#[test]
fn forge_rush_moves_the_other_player_sideways_in_both_lan_views() {
    let boris = Config {
        mode: "equipes".into(),
        side: "zombie".into(),
        fighter: "ferreiro".into(),
        ..Default::default()
    };
    let plant = Config {
        side: "plant".into(),
        ..boris.clone()
    };
    for (host, guest, side) in [
        (boris.clone(), plant.clone(), 1.),
        (plant.clone(), boris.clone(), -1.),
    ] {
        let mut g = Game::new_lan(host, guest, 58).unwrap();
        let mut client = replica(&g);
        let target = expose(&mut g);
        g.world.obstacles.clear();
        g.world.walkable.clear();
        let host_charges = g.hero.id == "ferreiro";
        let from = Vec3::new(-0.4 * side, 0., 4.);
        let power = Input {
            power: true,
            ..Default::default()
        };
        let idle = Input::default();
        g.player.pos = if host_charges { from } else { Vec3::ZERO };
        g.player.yaw = 0.;
        g.bot_mut(target).pos = if host_charges { Vec3::ZERO } else { from };
        g.guests[0].as_mut().unwrap().player.yaw = 0.;
        for tick in 0..75 {
            let press = if tick == 0 { &power } else { &idle };
            let (local, remote) = if host_charges {
                (press, &idle)
            } else {
                (&idle, press)
            };
            g.step_lan(1. / 60., local, remote);
            if tick % 6 == 0 {
                check_frame(&mut g, &mut client);
            }
        }
        let victim = if host_charges {
            client.player.pos
        } else {
            g.player.pos
        };
        assert!(
            (side * victim.x - 2.9).abs() < 0.01,
            "{host_charges} {victim:?}"
        );
        assert!(victim.z.abs() < 0.01);
    }
}

#[test]
fn lan_bot_damage_follows_same_difficulty_and_guard_for_both_players() {
    for difficulty in 0..data().difficulties.len() {
        let host = Config {
            mode: "equipes".into(),
            plant: "vitoria".into(),
            difficulty,
            ..Default::default()
        };
        let mut g = Game::new_lan(host.clone(), host, 7).unwrap();
        let slot = expose(&mut g);
        g.player.aim = 1.;
        g.player.yaw = 0.;
        let p = g.guests[0].as_mut().unwrap();
        p.player.aim = 1.;
        p.player.yaw = 0.;
        for actor in [Target::Player, slot] {
            g.bot_damage(actor, 30., -Vec3::Z * 4., false);
        }
        assert_eq!(g.player.hp, g.bot(slot).hp);
        assert!(g.guests[0]
            .as_ref()
            .unwrap()
            .events
            .iter()
            .any(|e| e.kind == "hurt"));
    }
}

#[test]
fn lan_acid_pulse_survives_the_guest_view_without_double_damage() {
    for ally in [false, true] {
        let mut g = pair("equipes", ally);
        let mut client = replica(&g);
        let guest = expose(&mut g);
        g.world.obstacles.clear();
        g.player.pos = Vec3::X * 9.;
        let source = if ally {
            Target::Enemy(0)
        } else {
            Target::Ally(0)
        };
        let hero = if ally {
            data().fighters.iter().find(|h| h.id == "cuspidor")
        } else {
            data().plants.iter().find(|h| h.id == "cebola")
        };
        let mut shooter = g.squad_member(hero.unwrap(), !ally, 0);
        shooter.pos = Vec3::Z * 5.;
        let owner = shooter.id;
        *g.bot_mut(source) = shooter;
        let target = g.bot_mut(guest);
        target.shield = 24.;
        target.shield_time = 2.;
        for _ in 0..2 {
            g.field("acid", Vec3::ZERO, 2.45, 2.35, "#aaff3c", 5., owner);
            g.fields.last_mut().unwrap().bot_side = Some(!ally);
        }
        g.update_bot_fields(0.01);
        check_frame(&mut g, &mut client);
        assert!(client.player.conditions.acid_until > client.time);
        assert_eq!(client.player.slow > 0., ally);
        let strip = if ally { 0. } else { 11. };
        assert!((client.player.shield - (24. - strip - 2. * g.d.damage)).abs() < 0.01);
    }
}

#[test]
fn lan_bot_chill_and_fruit_impulse_reach_the_guest_without_stunning_them() {
    let cfg = Config {
        mode: "equipes".into(),
        side: "zombie".into(),
        fighter: "geada".into(),
        ..Default::default()
    };
    let mut g = Game::new_lan(cfg.clone(), cfg, 58).unwrap();
    let mut client = replica(&g);
    let guest = expose(&mut g);
    g.world.obstacles.clear();
    g.player.pos = Vec3::X * 9.;
    for (i, id) in ["lirio", "coco"].into_iter().enumerate() {
        let hero = data().plants.iter().find(|h| h.id == id).unwrap();
        let mut bot = g.squad_member(hero, false, i);
        bot.pos = Vec3::NEG_Z * (4. + i as f32);
        g.enemies[i] = bot;
    }
    for _ in 0..4 {
        g.weapon_damage(Target::Enemy(0), guest, 5., Vec3::NEG_Z);
    }
    assert_eq!(g.bot(guest).frozen, 0.);
    assert!(g.bot(guest).conditions.ice_until > g.time);
    let source = Vec3::Y - Vec3::Z * 2.;
    let id = g.id();
    g.bullets.push(Bullet {
        id,
        team_owner: Some(g.enemies[1].id),
        enemy: true,
        kind: "coco".into(),
        source,
        pos: source,
        v: Vec3::Z * 24.,
        life: 1.,
        damage: 12.,
        ..Default::default()
    });
    let hp = g.bot(guest).hp;
    g.update_projectiles(0.1);
    assert!(g.bullets.is_empty() && g.bot(guest).hp < hp);
    g.update_humans(1. / 45., &Input::default());
    check_frame(&mut g, &mut client);
    assert!(client.player.impulse.remaining() > 0.);
    assert!(client.player.conditions.ice_until > client.time && client.player.slow > 0.);
    assert_eq!(g.bot(guest).frozen, 0.);
}

#[test]
fn lan_device_kill_belongs_to_owner_in_garden_and_on_either_team() {
    for (mode, ally) in [("defesa", true), ("equipes", true), ("equipes", false)] {
        let mut g = pair(mode, ally);
        expose(&mut g);
        if mode == "defesa" {
            g.add_enemy("marujo", Vec3::Z);
        }
        let id = g.partner_id().unwrap();
        let victim = if ally {
            Target::Enemy(0)
        } else {
            Target::Player
        };
        if ally {
            g.enemies[0].pos = Vec3::Z;
            g.enemies[0].spawn_protection = 0.;
        }
        let funds = g.mission.funds;
        g.device_damage(id, ally, victim, 999., Vec3::X);
        assert_eq!(g.stats.kills, 0);
        let mut client = replica(&g);
        check_frame(&mut g, &mut client);
        assert_eq!(client.stats.kills, 1, "{mode} {ally}");
        assert!(client.score > 0);
        if mode == "defesa" {
            assert_eq!(g.mission.funds, funds + PLANT_REWARD);
        } else {
            assert_eq!(client.mission.friendly, 1);
        }
    }
}

#[test]
fn lan_guest_capture_and_cart_proximity_are_individual() {
    for ally in [true, false] {
        let mut g = pair("dominio", ally);
        let slot = expose(&mut g);
        g.player.pos = g.base(true).unwrap().center();
        g.bot_mut(slot).pos = g.mission.zones[0].pos;
        g.mission.zones[0].value = if ally { 0.995 } else { -0.995 };
        g.step_lan(1. / 30., &Default::default(), &Default::default());
        assert!(g.guests[0].as_ref().unwrap().score > 0);
        assert_eq!(g.score, 0);

        let mut g = pair("escolta", ally);
        g.mission.cart.countdown = 0.;
        let slot = expose(&mut g);
        g.player.pos = g.base(true).unwrap().center();
        g.bot_mut(slot).pos = g.mission.cart.pos + Vec3::Z * 2.;
        g.update_escort(1. / 45.);
        assert!(g.contesting_cart(g.bot(slot)));
        let mut client = replica(&g);
        check_frame(&mut g, &mut client);
        assert!(client.mission.close && !g.mission.close);
    }
}

#[test]
fn lan_fire_field_credits_burn_to_caster_on_both_sides() {
    for ally in [false, true] {
        let host = Config {
            mode: "equipes".into(),
            side: if ally { "plant" } else { "zombie" }.into(),
            ..Default::default()
        };
        let guest = Config {
            side: "plant".into(),
            plant: "pimenta".into(),
            ..host.clone()
        };
        let mut g = Game::new_lan(host, guest, 58).unwrap();
        expose(&mut g);
        let victim = if ally {
            Target::Enemy(0)
        } else {
            Target::Player
        };
        if ally {
            g.enemies[0].pos = g.player.pos;
            g.enemies[0].spawn_protection = 0.;
        }
        let pos = g.player.pos;
        g.with_guest(|v| v.field("fire", pos, 2., 0.6, "#ff2828", 1., 0));
        g.update_areas(1. / 45.);
        g.fields.clear();
        let hp = g.target_health(victim).0;
        let before = g.guests[0].as_ref().unwrap().stats.damage;
        g.step_lan(1. / 45., &Default::default(), &Default::default());
        let loss = hp - g.target_health(victim).0;
        assert!(
            (loss - 3.6).abs() < 0.001,
            "aliado={ally} dano de fogo {loss}"
        );
        assert!((g.guests[0].as_ref().unwrap().stats.damage - before - loss).abs() < 0.001);
        assert_eq!(g.stats.damage, 0.);
    }
}

#[test]
fn lan_rival_difficulty_treats_both_bot_teams_equally() {
    for difficulty in 0..data().difficulties.len() {
        for mode in ["equipes", "escolta", "dominio"] {
            let host = Config {
                mode: mode.into(),
                difficulty,
                ..Default::default()
            };
            let guest = Config {
                side: "zombie".into(),
                ..host.clone()
            };
            let mut g = Game::new_lan(host, guest, 9).unwrap();
            for z in g
                .allies
                .iter()
                .chain(&g.enemies)
                .filter(|z| Some(z.id) != g.partner_id)
            {
                let wanted = (z.hero.unwrap().hp * 1.22 * g.d.hp).round();
                assert_eq!(z.hp_max, wanted, "{mode} {} {difficulty}", z.kind);
                assert_eq!(z.hp, wanted);
            }
            let mut losses = vec![];
            for ally in [false, true] {
                let i = if ally { &g.allies } else { &g.enemies }
                    .iter()
                    .position(|z| Some(z.id) != g.partner_id)
                    .unwrap();
                let actor = if ally {
                    Target::Ally(i)
                } else {
                    Target::Enemy(i)
                };
                let bot = g.bot_mut(actor);
                bot.pos = Vec3::ZERO;
                bot.spawn_protection = 0.;
                let hp = bot.hp;
                g.bot_damage(actor, 20., Vec3::Z * 8., !ally);
                losses.push(hp - g.bot(actor).hp);
            }
            assert_eq!(losses, vec![20., 20.]);
        }
    }
}

#[test]
fn lan_garden_keeps_the_warned_gate_away_from_either_human() {
    for map in data()
        .maps
        .iter()
        .filter(|m| data().supports("defesa", &m.id))
    {
        let c = Config {
            map: map.id.clone(),
            ..Default::default()
        };
        let mut g = Game::new_lan(c.clone(), c, 51).unwrap();
        g.mission.prep = 0.;
        let entry = g.next_entrance().unwrap();
        let slot = g.guests[0].as_ref().unwrap().slot;
        g.bot_mut(slot).pos = entry;
        let gate = g.next_entrance().unwrap();
        assert!(dist(entry, gate) > 14.3, "{}", map.id);
        g.player.pos = gate;
        let third = g.next_entrance().unwrap();
        assert!(dist(third, gate) > 14.3 && dist(third, entry) > 14.3);
        g.mission.spawn_in = 0.;
        g.send_attackers(1. / 45., 0);
        let pos = g.enemies[0].pos;
        assert!(dist(pos, entry) >= 13. && dist(pos, gate) >= 13.);
        assert!(dist(pos, third) <= 1.31, "{}", map.id);
    }
}

#[test]
fn lan_garden_announces_two_distinct_fronts_from_the_first_wave() {
    for map in data().maps.iter().filter(|m| data().supports("defesa", &m.id)) {
        let config = Config { map: map.id.clone(), ..Default::default() };
        let mut g = Game::new_lan(config.clone(), config.clone(), 51).unwrap();
        let mut solo = Game::new(config, 51);
        let mut client = replica(&g);
        assert_eq!(g.mission.prep, 30.);
        assert_eq!(g.mission.funds, solo.mission.funds);
        assert_eq!(g.defenses.len(), solo.defenses.len());
        assert_eq!(g.mission.total, solo.mission.total + 3);
        for wave in 1..=DEFENSE_WAVES {
            if wave > 1 {
                g.enemies.clear();
                solo.enemies.clear();
                g.begin_wave();
                solo.begin_wave();
            }
            assert_eq!(g.mission.total, solo.mission.total + 3, "{} onda {wave}", map.id);
            let first = g.announced_entrance().unwrap();
            let second = g.announced_secondary_entrance().unwrap();
            assert!(dist(first, second) > 5., "{} onda {wave}", map.id);
            assert!(solo.announced_secondary_entrance().is_none());
            assert_eq!(g.mission.prep, solo.mission.prep);
            // The guest uses the same authoritative route order and warns
            // the same two entries despite the reversed local controller.
            check_frame(&mut g, &mut client);
            assert_eq!(client.announced_entrance(), Some(first));
            assert_eq!(client.announced_secondary_entrance(), Some(second));
            g.start_defense();
            g.send_attackers(1. / 45., 0);
            assert!(dist(g.enemies[0].pos, first) <= 1.31);
            assert_eq!(g.mission.spawned, 1);
            g.mission.spawn_in = 1.;
            assert_eq!(g.announced_entrance(), Some(second));
            g.mission.spawn_in = 0.;
            g.send_attackers(1. / 45., 1);
            assert!(dist(g.enemies[1].pos, second) <= 1.31);
        }
    }
}

#[test]
fn lan_garden_bosses_gain_scaled_health_without_buffing_solo_or_horde_damage() {
    for difficulty in 0..3 {
        let config = Config {
            difficulty,
            ..Default::default()
        };
        let mut duo = Game::new_lan(config.clone(), config.clone(), 51).unwrap();
        let mut solo = Game::new(config, 51);
        for (block, boss) in mission::BOSSES.iter().enumerate() {
            let wave = DEFENSE_BOSS_INTERVAL * (block as u32 + 1);
            duo.mission.wave = wave;
            solo.mission.wave = wave;
            let position = Vec3::Z * 20.;
            let a = duo.add_enemy(boss, position);
            let b = solo.add_enemy(boss, position);
            let expected = [1.35, 1.45, 1.55][difficulty] * solo.enemies[b].hp_max;
            assert!((duo.enemies[a].hp_max - expected).abs() <= 1.5, "{boss}");
            assert_eq!(duo.enemies[a].d.damage, solo.enemies[b].d.damage);
            let a = duo.add_enemy("marujo", position);
            let b = solo.add_enemy("marujo", position);
            assert_eq!(duo.enemies[a].hp_max, solo.enemies[b].hp_max);
        }
    }
}

#[test]
fn lan_garden_waits_for_both_choices_in_either_order() {
    let mut g = pair("defesa", true);
    for wave in 1..=DEFENSE_WAVES {
        assert_eq!(g.mission.wave, wave);
        g.mission.prep = 0.;
        g.mission.queue.clear();
        g.step_lan(0.05, &Input::default(), &Input::default());
        if wave == DEFENSE_WAVES {
            assert!(g.result_left > 0.);
            assert_eq!(g.mission.cleared, DEFENSE_WAVES);
            assert_eq!(g.perks.len(), (DEFENSE_WAVES - 1) as usize);
            assert_eq!(
                g.guests[0].as_ref().unwrap().perks.len(),
                (DEFENSE_WAVES - 1) as usize
            );
            break;
        }
        assert!(g.waiting_for_perk() && g.choices.is_some());
        assert!(!g.choose_partner(usize::MAX));
        if wave % 2 == 1 {
            assert!(g.choose_partner(0));
            assert!(!g.choose_partner(0));
        } else {
            assert!(g.choose(1));
            assert!(!g.choose(1));
        }
        let now = g.time;
        g.step_lan(0.2, &Default::default(), &Default::default());
        assert_eq!(g.time, now);
        if wave % 2 == 1 {
            assert!(g.choose(1));
        } else {
            assert!(g.choose_partner(0));
        }
        assert!(!g.waiting_for_perk() && g.choices.is_none());
        assert_eq!(g.perks.len(), wave as usize);
        assert_eq!(g.guests[0].as_ref().unwrap().perks.len(), wave as usize);
    }
}

#[test]
fn garden_bot_finishes_only_outstanding_choices_and_keeps_the_host_in_control() {
    for first in ["neither", "host", "guest"] {
        let mut g = pair("defesa", true);
        for wave in 1..=DEFENSE_WAVES {
            assert_eq!(g.mission.wave, wave);
            g.mission.prep = 0.;
            g.mission.queue.clear();
            g.step_party(0.05, &Input::default(), &[]);
            if wave == DEFENSE_WAVES {
                assert!(g.result_left > 0.);
                assert_eq!(g.mission.cleared, DEFENSE_WAVES);
                break;
            }
            if wave == 1 {
                assert!(g.waiting_for_perk() && g.choices.is_some());
                if first == "host" {
                    assert!(g.choose(1));
                } else if first == "guest" {
                    assert!(g.choose_partner(0));
                }
                g.drop_guest(0);
                g.drop_guest(0);
            }
            let partner = g.guests[0].as_ref().unwrap();
            assert!(partner.choices.is_none());
            assert_eq!(partner.perks.len(), wave as usize);
            if wave != 1 || first != "host" {
                assert!(g.waiting_for_perk() && g.choices.is_some());
                assert_eq!(g.perks.len(), wave as usize - 1);
                assert!(g.choose(1));
            }
            assert!(!g.waiting_for_perk());
            assert_eq!(g.perks.len(), wave as usize);
        }
    }
}

#[test]
fn garden_bot_keeps_same_body_and_respawn_clock_without_stale_input() {
    let mut g = pair("defesa", true);
    let id = g.guest_id(0).unwrap();
    g.with_guest(|g| {
        g.player.hp = 36.;
        g.player.power_cd = 6.;
        g.player.ammo = 4;
        g.stats.shots = 7;
    });
    let before = g.allies[0].pos;
    g.guests[0].as_mut().unwrap().input.fire = true;
    g.drop_guest(0);
    assert!(g.garden_bot() && g.guest_id(0).is_none());
    assert_eq!(g.allies[0].id, id);
    assert_eq!(g.allies[0].pos, before);
    let p = g.guests[0].as_ref().unwrap();
    assert!(!p.input.fire);
    assert_eq!(p.player.hp, 36.);
    assert_eq!(p.player.power_cd, 6.);
    assert_eq!(p.player.ammo, 4);
    assert_eq!(p.stats.shots, 7);
    assert_eq!(p.hero.id, "milho");

    let mut g = pair("defesa", true);
    g.with_guest(|g| {
        g.player.hp = 0.;
        g.player.down = 0.18;
    });
    g.drop_guest(0);
    g.step_party(0.05, &Input::default(), &[]);
    assert!(g.partner_down());
    for _ in 0..5 {
        g.step_party(0.05, &Input::default(), &[]);
    }
    assert!(!g.partner_down());
    assert!(g.allies[0].hp > 0.);
}

#[test]
fn garden_bot_moves_and_damages_visible_attackers_with_every_plant() {
    for hero in &data().plants {
        let mut g = Game::new_garden_with_bot(Config::default(), &hero.id, 58).unwrap();
        assert!(g.garden_bot());
        g.mission.prep = 0.;
        g.mission.spawn_in = 100.;
        let start = g.allies[0].pos;
        let i = g.add_enemy("marujo", start + Vec3::X * 3.5);
        g.with_guest(|g| g.player.yaw = std::f32::consts::FRAC_PI_2);
        g.enemies[i].hp_max = 10000.;
        g.enemies[i].hp = 10000.;
        g.enemies[i].frozen = 20.;
        let mut moved: f32 = 0.;
        for _ in 0..120 {
            g.events.clear();
            g.step_party(1. / 30., &Input::default(), &[]);
            moved = moved.max(dist(start, g.allies[0].pos));
            assert!(g.guests[0].as_ref().unwrap().events.is_empty());
        }
        assert!(moved > 0.18, "{} stood still", hero.id);
        assert!(g.enemies[i].hp < 10000., "{} caused no damage", hero.id);
    }
}

#[test]
fn garden_bot_defends_real_routes_without_spending_shared_funds() {
    for map in data().maps.iter().filter(|m| data().supports("defesa", &m.id)) {
        let c = Config { map: map.id.clone(), ..Default::default() };
        for plant in ["milho", "dioneia"] {
            let mut g = Game::new_garden_with_bot(c.clone(), plant, 51).unwrap();
            g.prepare_navigation();
            g.mission.prep = 2.;
            let funds = g.mission.funds;
            for _ in 0..30 * 47 {
                g.step_party(1. / 30., &Input::default(), &[]);
                g.events.clear();
                assert!(g.mission.funds >= funds);
                if g.over.is_some() || g.waiting_for_perk() || g.result_left > 0. {
                    break;
                }
            }
            let p = g.guests[0].as_ref().unwrap();
            assert!(p.stats.damage > 0. && p.stats.kills > 0, "{} {plant}", map.id);
        }
    }
}

fn clear_feedback(g: &mut Game) {
    g.events.clear();
    let p = g.guests[0].as_mut().unwrap();
    p.events.clear();
    p.to_host.clear();
}

#[test]
fn lan_bite_preserves_the_contact_and_relabels_the_attacker_in_each_view() {
    for guest_bites in [false, true] {
        let config = |plant| Config {
            mode: "equipes".into(),
            side: if plant { "plant" } else { "zombie" }.into(),
            plant: "dioneia".into(),
            fighter: "marujo".into(),
            ..Default::default()
        };
        let mut g = Game::new_lan(config(!guest_bites), config(guest_bites), 58).unwrap();
        let mut client = replica(&g);
        let slot = expose(&mut g);
        let id = g.partner_id().unwrap();
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.player.pos = Vec3::Z * 1.1;
        g.bot_mut(slot).pos = Vec3::NEG_Z * 1.1;
        for z in g.allies.iter_mut().chain(&mut g.enemies) {
            if z.id != id {
                z.pos = Vec3::X * 18.;
                z.spawn_protection = 5.;
            }
        }
        g.player.yaw = 0.;
        g.partner_look(std::f32::consts::PI, 0.);
        clear_feedback(&mut g);
        let mut bites = 0;
        for frame in 0..18 {
            let input = |guest| Input {
                fire: frame == 0 && guest == guest_bites,
                ..Default::default()
            };
            g.events.clear();
            g.step_lan(1. / 60., &input(false), &input(true));
            check_frame(&mut g, &mut client);
            let (attacker, victim) = if guest_bites {
                (&client, &g)
            } else {
                (&g, &client)
            };
            let contact = attacker.events.iter().any(|e| e.kind == "sound" && e.name == "bite");
            let audible = victim.events.iter().filter(|e| {
                e.kind == "sound" && e.source == "world" && e.id == id
                    && e.style == "dioneia" && matches!(e.name.as_str(), "bite" | "npc_gun")
            });
            assert_eq!(audible.count(), usize::from(contact), "frame {frame}");
            let mut seen = victim.events.iter().filter(|e| e.kind == "bite");
            for hit in attacker.events.iter().filter(|e| e.kind == "bite") {
                let other = seen.next().unwrap();
                assert_eq!((hit.actor, other.actor), (Some(0), Some(id)));
                assert!(hit.b.distance(other.b) < 0.001);
                assert!(hit.b.distance(victim.player.pos + Vec3::Y * 1.25) < 0.2);
                bites += 1;
            }
            assert!(seen.next().is_none());
        }
        assert_eq!(bites, 1);
    }
}

#[test]
fn lan_primary_visuals_survive_snapshots_in_both_directions() {
    for (roster, plant) in [(&data().plants, true), (&data().fighters, false)] {
        for hero in roster {
            let mut shooter = Config {
                mode: "equipes".into(),
                ..Default::default()
            };
            if plant {
                shooter.plant.clone_from(&hero.id);
            } else {
                shooter.side = "zombie".into();
                shooter.fighter.clone_from(&hero.id);
            }
            let rival = Config {
                side: if plant { "zombie" } else { "plant" }.into(),
                ..shooter.clone()
            };
            for guest in [false, true] {
                let (a, b) = if guest {
                    (&rival, &shooter)
                } else {
                    (&shooter, &rival)
                };
                let mut g = Game::new_lan(a.clone(), b.clone(), 58).unwrap();
                let mut client = replica(&g);
                let slot = expose(&mut g);
                g.world.obstacles.clear();
                g.world.walkable.clear();
                g.player.pos = Vec3::Z;
                g.bot_mut(slot).pos = Vec3::NEG_Z;
                g.player.yaw = 0.;
                g.partner_look(std::f32::consts::PI, 0.);
                clear_feedback(&mut g);
                let mut seen = false;
                for tick in 0..25 {
                    let input = |other| Input {
                        fire: other == guest && tick < 7,
                        ..Default::default()
                    };
                    g.events.clear();
                    g.step_lan(1. / 45., &input(false), &input(true));
                    check_frame(&mut g, &mut client);
                    let (src, dst) = if guest { (&client, &g) } else { (&g, &client) };
                    assert_eq!(src.hero.id, hero.id);
                    let visual = |e: &&Event| {
                        matches!(e.kind.as_str(), "beam" | "launch" | "slash" | "bite")
                    };
                    let mut remote = dst
                        .events
                        .iter()
                        .filter(visual)
                        .filter(|e| e.actor == dst.partner_id());
                    for e in src
                        .events
                        .iter()
                        .filter(visual)
                        .filter(|e| e.actor == Some(0) || e.gun)
                    {
                        let copy = remote
                            .next()
                            .unwrap_or_else(|| panic!("missing {} in {}", e.kind, hero.id));
                        let style = match hero.id.as_str() {
                            "bambu" => "bambu",
                            "mergulhador" => "harpoon",
                            _ if e.style == "seed" => hero.id.as_str(),
                            _ => e.style.as_str(),
                        };
                        assert_eq!(copy.kind, e.kind, "{}", hero.id);
                        assert_eq!(copy.name, e.name, "{}", hero.id);
                        assert_eq!(copy.style, style, "{}", hero.id);
                        assert!(
                            !copy.gun
                                && copy.a.distance(e.a) < 0.001
                                && copy.b.distance(e.b) < 0.001
                        );
                        seen = true;
                    }
                    assert!(remote.next().is_none(), "duplicate {}", hero.id);
                    if seen {
                        break;
                    }
                }
                assert!(seen, "{} guest={guest}", hero.id);
            }
        }
    }
}

#[test]
fn lan_orchid_primary_and_chain_keep_distinct_styles_in_both_views() {
    for guest_fires in [false, true] {
        let mut host = Config {
            mode: "dominio".into(),
            ..Default::default()
        };
        let mut guest = host.clone();
        if guest_fires {
            guest.plant = "orquidea".into();
        } else {
            host.plant = "orquidea".into();
        }
        let mut g = Game::new_lan(host, guest, 58).unwrap();
        clear_feedback(&mut g);
        let fire = |game: &mut Game| {
            game.shoot();
            // A chain starts at the previous victim, independent of the gun.
            game.beam(Vec3::Y, Vec3::Z, "spark", "#e8a3ff", false);
        };
        if guest_fires {
            g.with_guest(fire);
        } else {
            fire(&mut g);
        }
        g.relay_frame(0);
        let partner = g.guests[0].as_ref().unwrap();
        for (events, local) in [(&g.events, !guest_fires), (&partner.events, guest_fires)] {
            let actor = if local { Some(0) } else { g.partner_id() };
            assert!(events.iter().any(|e| e.kind == "beam"
                && e.style == "orquidea"
                && e.actor == actor
                && e.gun == local));
            assert!(events
                .iter()
                .any(|e| e.kind == "beam" && e.style == "spark" && e.actor.is_none() && !e.gun));
        }
    }
}

#[test]
fn lan_feedback_stays_local_in_both_directions_but_world_effects_cross() {
    for ally in [true, false] {
        for guest_casts in [true, false] {
            let mut g = pair("dominio", ally);
            clear_feedback(&mut g);
            let player_events = |g: &mut Game| {
                for kind in [
                    "cast", "seed", "planted", "aid", "heal", "healed", "tip", "notice",
                ] {
                    g.emit(kind, Event::default());
                }
                g.sound("heal", 1.);
                g.sound("ready", 1.);
                for name in [
                    "power", "shell", "pressure", "dig", "emerge", "surge", "danger",
                ] {
                    g.sound(name, 1.);
                }
                g.emit(
                    "burst",
                    Event {
                        source: "viewmodel".into(),
                        ..Default::default()
                    },
                );
                g.emit(
                    "beam",
                    Event {
                        actor: Some(0),
                        gun: true,
                        style: "seed".into(),
                        ..Default::default()
                    },
                );
                g.emit(
                    "sound",
                    Event {
                        source: "world".into(),
                        name: "heal".into(),
                        ..Default::default()
                    },
                );
                g.emit(
                    "tip",
                    Event {
                        text: "Conquistado".into(),
                        line: "Perdido".into(),
                        source: "objective".into(),
                        ..Default::default()
                    },
                );
                g.emit(
                    "notice",
                    Event {
                        title: "Plantas".into(),
                        text: "Zumbis".into(),
                        line: "Objetivo".into(),
                        source: "objective".into(),
                        ..Default::default()
                    },
                );
                g.emit(
                    "sound",
                    Event {
                        name: "clear".into(),
                        text: "core".into(),
                        source: "objective".into(),
                        ..Default::default()
                    },
                );
            };
            if guest_casts {
                g.with_guest(player_events);
            } else {
                player_events(&mut g);
            }
            g.relay_frame(0);
            let p = g.guests[0].as_ref().unwrap();
            let (sender, receiver) = if guest_casts {
                (&p.events, &g.events)
            } else {
                (&g.events, &p.events)
            };
            for kind in ["cast", "seed", "planted", "aid", "heal", "healed"] {
                assert!(sender.iter().any(|e| e.kind == kind));
                assert!(!receiver.iter().any(|e| e.kind == kind), "{kind}");
            }
            assert!(receiver
                .iter()
                .any(|e| e.kind == "beam" && e.actor == g.partner_id() && !e.gun));
            for cue in [
                "power", "shell", "pressure", "dig", "emerge", "surge", "danger",
            ] {
                let sound = receiver
                    .iter()
                    .find(|e| e.kind == "sound" && e.name == cue)
                    .unwrap();
                assert_eq!(sound.source, "world");
                assert!(!sound.style.is_empty());
                assert!(sound.pos.is_finite());
            }
            assert_eq!(
                receiver
                    .iter()
                    .filter(|e| e.kind == "sound" && e.name == "heal")
                    .count(),
                1
            );
            assert!(receiver
                .iter()
                .any(|e| e.kind == "sound" && e.name == "heal" && e.source == "world"));
            assert!(!receiver.iter().any(|e| e.name == "ready"));
            let source = if guest_casts { p.hero } else { g.hero };
            assert!(receiver
                .iter()
                .any(|e| e.kind == "beam" && e.style == source.id));
            assert!(sender.iter().any(|e| e.source == "viewmodel"));
            assert!(!receiver.iter().any(|e| e.source == "viewmodel"));
            assert_eq!(receiver.iter().filter(|e| e.kind == "tip").count(), 1);
            assert_eq!(
                receiver.iter().find(|e| e.kind == "tip").unwrap().text,
                if ally { "Conquistado" } else { "Perdido" }
            );
            assert_eq!(receiver.iter().filter(|e| e.kind == "notice").count(), 1);
            let notice = receiver.iter().find(|e| e.kind == "notice").unwrap();
            assert_eq!(notice.title, if ally { "Plantas" } else { "Zumbis" });
            assert_eq!(notice.line, "Objetivo");
            assert!(receiver.iter().any(|e| e.kind == "sound"
                && e.source != "world"
                && e.name == if ally { "clear" } else { "core" }));
        }
    }
}

#[test]
fn lan_surge_ready_only_alerts_the_human_who_earned_it() {
    for (mode, ally) in [("defesa", true), ("dominio", true), ("dominio", false)] {
        for guest_view in [true, false] {
            let mut g = pair(mode, ally);
            clear_feedback(&mut g);
            let charge_proxy = |g: &mut Game| {
                let slot = g.guests[0].as_ref().unwrap().slot;
                g.bot_mut(slot).surge.charge = 99.;
                let actor_name = surge(&g.bot(slot).kind).name;
                if g.teams {
                    let mut present = [false; 4];
                    let (friendly, index) = match slot {
                        Target::Ally(i) => (true, i),
                        Target::Enemy(i) => (false, i),
                        _ => unreachable!(),
                    };
                    present[index] = true;
                    g.credit_objective_surge(friendly, present, false, 2.);
                } else {
                    g.earn_surge(slot, 2.);
                }
                g.earn_surge(slot, 2.);
                assert_eq!(g.bot(slot).surge.charge, 100.);
                actor_name
            };
            let name = if guest_view {
                g.with_guest(charge_proxy)
            } else {
                charge_proxy(&mut g)
            };
            g.relay_frame(0);
            let p = g.guests[0].as_ref().unwrap();
            let (recipient, other) = if guest_view {
                (&g.events, &p.events)
            } else {
                (&p.events, &g.events)
            };
            assert_eq!(recipient.iter().filter(|e| e.name == "ready").count(), 1);
            assert_eq!(
                recipient
                    .iter()
                    .filter(|e| e.kind == "tip" && e.text == format!("Surto pronto · {name}"))
                    .count(),
                1
            );
            assert!(!other.iter().any(|e| e.name == "ready" || e.kind == "tip"));
            let mut client = replica(&g);
            check_frame(&mut g, &mut client);
            assert_eq!(
                if guest_view {
                    g.player.surge.charge
                } else {
                    client.player.surge.charge
                },
                100.
            );
        }
    }
}

#[test]
fn lan_escort_new_leg_clears_both_combat_bodies() {
    for ally in [true, false] {
        let mut g = pair("escolta", ally);
        let p = g.guests[0].as_mut().unwrap();
        let slot = p.slot;
        let id = g.host_proxy.as_ref().unwrap().id;
        let poison = |z: &mut Enemy| {
            z.burn = 5.;
            z.burn_owner = id;
            z.dot = 2.;
            z.frost = 3;
            z.polar_hits = 3;
            z.acid_until = 50.;
            z.poison = 4.;
            z.aid_flash_until = 30.;
            z.hit = 0.8;
            z.slow = 2.;
            z.shield = 18.;
            z.surge.charge = 72.;
        };
        poison(g.host_proxy.as_mut().unwrap());
        poison(g.bot_mut(slot));
        g.player.slow = 2.;
        g.player.hp -= 40.;
        g.guests[0].as_mut().unwrap().player.hp -= 25.;
        let attacking = g.mission.cart.attacking;
        let result = g.mission.cart.result();
        g.start_escort(!attacking, Some(result));

        let clean = |z: &Enemy| {
            assert_eq!(z.id, id);
            assert_eq!((z.burn, z.dot, z.frost, z.acid_until), (0., 0., 0, 0.));
            assert_eq!(z.polar_hits, 0);
            assert_eq!(z.burn_owner, 0);
            assert_eq!(
                (
                    z.poison,
                    z.aid_flash_until,
                    z.hit,
                    z.slow,
                    z.shield,
                    z.surge.charge
                ),
                (0., 0., 0., 0., 0., 0.)
            );
            assert_eq!(z.hp, z.hp_max);
        };
        clean(g.bot(slot));
        clean(g.host_proxy.as_ref().unwrap());
        g.with_guest(|g| {
            clean(g.bot(slot));
            assert_eq!(g.player.hp, g.player.hp_max);
            assert_eq!(g.player.slow, 0.);
        });
        assert_eq!(g.player.hp, g.player.hp_max);
        let mut client = replica(&g);
        check_frame(&mut g, &mut client);
        clean(client.bot(slot));
        assert_eq!(client.player.hp, client.player.hp_max);
        assert_eq!(client.player.slow, 0.);
    }
}

#[test]
fn lan_dew_credits_the_owner_and_notifies_each_wounded_human_once() {
    for guest_owns in [true, false] {
        let mut g = pair("defesa", true);
        clear_feedback(&mut g);
        let slot = expose(&mut g);
        g.world.obstacles.clear();
        g.defenses.clear();
        g.player.pos = Vec3::X * 2.;
        g.bot_mut(slot).pos = Vec3::NEG_X * 2.;
        g.core.pos = Vec3::Z * 2.;
        g.player.hp -= 3.;
        g.bot_mut(slot).hp -= 30.;
        g.core.hp -= 30.;
        let owner = if guest_owns {
            g.partner_id().unwrap()
        } else {
            0
        };
        let mut dew = Defense::new(DefenseKind::Dew, Vec3::ZERO, 0., true, owner);
        dew.id = g.id();
        dew.potted = true;
        g.world.obstacles.push(dew.bounds());
        g.defenses.push(dew.clone());
        let heal = 7.;
        let core_heal = 4.;
        assert!(g.dew_pulse(&dew));
        g.relay_frame(0);
        assert_eq!(g.player.hp, g.player.hp_max);
        assert_eq!(g.bot(slot).hp, g.bot(slot).hp_max - 30. + heal);
        assert_eq!(g.core.hp, g.core.hp_max - 30. + core_heal);
        let mut client = replica(&g);
        check_frame(&mut g, &mut client);
        let expected = (if guest_owns { 3. } else { heal }) + core_heal;
        let (owner, other) = if guest_owns {
            (&client, &g)
        } else {
            (&g, &client)
        };
        assert_eq!(owner.stats.assistance, expected);
        assert_eq!(other.stats.assistance, 0.);
        assert_eq!(owner.player.surge.charge, 0.);
        assert_eq!(other.player.surge.charge, 0.);
        for (v, amount) in [(&g, 3.), (&client, heal)] {
            let amounts: Vec<_> = v
                .events
                .iter()
                .filter(|e| e.kind == "heal")
                .map(|e| e.value)
                .collect();
            assert_eq!(amounts, vec![amount]);
            assert!(v
                .events
                .iter()
                .any(|e| e.kind == "sound" && e.name == "heal" && e.source == "world"));
        }
    }
}

#[test]
fn lan_dew_on_opposing_teams_only_heals_the_owners_team() {
    for guest_owns in [true, false] {
        let mut g = pair("equipes", false);
        clear_feedback(&mut g);
        let slot = expose(&mut g);
        g.world.obstacles.clear();
        g.defenses.clear();
        g.player.pos = Vec3::X * 2.;
        g.player.hp -= 30.;
        for z in g.allies.iter_mut().chain(&mut g.enemies) {
            z.pos = Vec3::X * 15.;
        }
        g.bot_mut(slot).pos = Vec3::NEG_X * 2.;
        g.bot_mut(slot).hp -= 30.;
        let friendly = !guest_owns;
        let owner = if guest_owns {
            g.partner_id().unwrap()
        } else {
            0
        };
        let teammate = if friendly {
            Target::Ally(0)
        } else if slot == Target::Enemy(0) {
            Target::Enemy(1)
        } else {
            Target::Enemy(0)
        };
        g.bot_mut(teammate).pos = Vec3::Z * 2.;
        g.bot_mut(teammate).hp -= 6.;
        let mut dew = Defense::new(DefenseKind::Dew, Vec3::ZERO, 0., friendly, owner);
        dew.potted = true;
        dew.id = g.id();
        g.world.obstacles.push(dew.bounds());
        g.defenses.push(dew.clone());
        assert!(g.dew_pulse(&dew));
        g.relay_frame(0);
        assert_eq!(g.bot(teammate).hp, g.bot(teammate).hp_max);
        let mut client = replica(&g);
        check_frame(&mut g, &mut client);
        let (owner, rival) = if guest_owns {
            (&client, &g)
        } else {
            (&g, &client)
        };
        assert_eq!(owner.player.hp, owner.player.hp_max - 23.);
        assert_eq!(rival.player.hp, rival.player.hp_max - 30.);
        assert_eq!(owner.stats.assistance, 6.);
        assert_eq!(rival.stats.assistance, 0.);
        assert_eq!(
            owner
                .events
                .iter()
                .filter(|e| e.kind == "heal" && e.value == 7.)
                .count(),
            1
        );
        assert!(!rival.events.iter().any(|e| e.kind == "heal"));
    }
}

#[test]
fn lan_domination_announces_the_team_and_actual_captures_once() {
    for ally in [true, false] {
        for guest_captures in [true, false] {
            let mut g = pair("dominio", ally);
            let mut client = replica(&g);
            check_frame(&mut g, &mut client);
            for v in [&g, &client] {
                let notices: Vec<_> = v.events.iter().filter(|e| e.kind == "notice").collect();
                assert_eq!(notices.len(), 1);
                assert_eq!(
                    notices[0].title,
                    if v.undead {
                        "Equipe dos zumbis"
                    } else {
                        "Equipe das plantas"
                    }
                );
                assert_eq!(notices[0].line, "Controle as três bandeiras");
                assert_eq!(v.events.iter().filter(|e| e.name == "wave").count(), 1);
            }
            g.events.clear();
            check_frame(&mut g, &mut client);
            assert!(client.events.is_empty());

            let slot = expose(&mut g);
            let position = g.mission.zones[0].pos;
            let letter = g.mission.zones[0].letter;
            let friendly = !guest_captures || ally;
            for z in g.allies.iter_mut().chain(&mut g.enemies) {
                if Some(z.id) != g.partner_id {
                    z.spawn_protection = 5.;
                }
            }
            g.player.pos = if guest_captures {
                g.base(true).unwrap().center()
            } else {
                position
            };
            g.bot_mut(slot).pos = if guest_captures {
                position
            } else {
                g.base(ally).unwrap().center()
            };
            g.mission.zones[0].value = if friendly { 0.995 } else { -0.995 };
            g.step_lan(1. / 45., &Input::default(), &Input::default());
            check_frame(&mut g, &mut client);
            for (v, won) in [(&g, friendly), (&client, friendly == ally)] {
                let label = if won { "conquistado" } else { "perdido" };
                assert_eq!(v.mission.zones[0].owner, if won { 1 } else { -1 });
                assert_eq!(v.mission.zones[0].value, if won { 1. } else { -1. });
                assert_eq!(
                    v.events
                        .iter()
                        .filter(|e| e.kind == "tip" && e.text == format!("Ponto {letter} {label}!"))
                        .count(),
                    1
                );
                assert_eq!(
                    v.events
                        .iter()
                        .filter(
                            |e| e.kind == "sound" && e.name == if won { "clear" } else { "core" }
                        )
                        .count(),
                    1
                );
            }
            g.events.clear();
            g.step_lan(1. / 45., &Input::default(), &Input::default());
            check_frame(&mut g, &mut client);
            for v in [&g, &client] {
                assert!(!v
                    .events
                    .iter()
                    .any(|e| e.kind == "tip" && e.text.starts_with(&format!("Ponto {letter}"))));
                assert!(!v
                    .events
                    .iter()
                    .any(|e| e.kind == "sound" && matches!(e.name.as_str(), "clear" | "core")));
            }
        }
    }
}

#[test]
fn lan_real_weapon_eliminates_and_respawns_either_rival_human() {
    for guest_shoots in [true, false] {
        let host = Config {
            mode: "equipes".into(),
            plant: "bambu".into(),
            ..Default::default()
        };
        let guest = Config {
            side: "zombie".into(),
            fighter: "mergulhador".into(),
            ..host.clone()
        };
        let mut g = Game::new_lan(host, guest, 58).unwrap();
        let mut client = replica(&g);
        let slot = expose(&mut g);
        let id = g.partner_id().unwrap();
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.pickups.clear();
        g.player.pos = Vec3::Z * 2.;
        g.bot_mut(slot).pos = Vec3::NEG_Z * 2.;
        for z in g.allies.iter_mut().chain(&mut g.enemies) {
            if z.id != id {
                z.pos = Vec3::X * 18.;
                z.spawn_protection = 5.;
            }
        }
        g.player.yaw = 0.;
        g.player.pitch = -0.06;
        g.partner_look(std::f32::consts::PI, -0.06);
        if guest_shoots {
            g.player.hp = 1.;
        } else {
            g.bot_mut(slot).hp = 1.;
        }
        clear_feedback(&mut g);
        let idle = Input::default();
        let fire = Input {
            fire: true,
            aim: true,
            ..Default::default()
        };
        let (a, b) = if guest_shoots {
            (&idle, &fire)
        } else {
            (&fire, &idle)
        };
        g.step_lan(1. / 45., a, b);
        check_frame(&mut g, &mut client);
        let (shooter, victim) = if guest_shoots {
            (&client, &g)
        } else {
            (&g, &client)
        };
        assert_eq!(shooter.stats.shots, 1);
        assert_eq!(shooter.stats.kills, 1);
        assert_eq!(shooter.stats.damage, 1.);
        assert_eq!(shooter.mission.friendly, 1);
        assert_eq!(shooter.mission.hostile, 0);
        assert_eq!(victim.stats.kills, 0);
        assert_eq!(victim.player.hp, 0.);
        assert!(victim.player.down > 0.);
        assert_eq!(victim.events.iter().filter(|e| e.kind == "hurt").count(), 1);
        assert_eq!(
            shooter.events.iter().filter(|e| e.kind == "kill").count(),
            1
        );
        assert!(!shooter.events.iter().any(|e| e.kind == "hurt"));
        assert!(!victim.events.iter().any(|e| e.kind == "kill"));
        assert_eq!(
            shooter
                .match_rows()
                .iter()
                .find(|r| r.id == 0)
                .unwrap()
                .stats
                .kills,
            1
        );
        assert_eq!(
            victim
                .match_rows()
                .iter()
                .find(|r| r.id == 0)
                .unwrap()
                .stats
                .deaths,
            1
        );

        // Still use the normal respawn path, without waiting through its full timer.
        if guest_shoots {
            g.player.down = 0.01;
        } else {
            g.guests[0].as_mut().unwrap().player.down = 0.01;
        }
        g.step_lan(1. / 45., &idle, &idle);
        check_frame(&mut g, &mut client);
        let victim = if guest_shoots { &g } else { &client };
        assert_eq!(victim.player.down, 0.);
        assert_eq!(victim.player.hp, victim.player.hp_max);
        assert_eq!(victim.player.ammo, victim.player.clip);
        assert!(victim.sheltered(victim.player.pos, true));
        assert!(victim.player.spawn_protection > 0.);
        assert_eq!(victim.mission.hostile, 1);
        assert_eq!(
            victim
                .match_rows()
                .iter()
                .find(|r| r.id == 0)
                .unwrap()
                .stats
                .deaths,
            1
        );
    }
}

#[test]
fn lan_guest_surge_and_forms_survive_snapshots_and_reset_on_new_escort_leg() {
    for (side, hero) in [
        ("plant", "cacau"),
        ("zombie", "maquinista"),
        ("plant", "dioneia"),
        ("plant", "pitaya"),
    ] {
        let host = Config {
            mode: "escolta".into(),
            ..Default::default()
        };
        let guest = Config {
            side: side.into(),
            plant: if side == "plant" {
                hero.into()
            } else {
                host.plant.clone()
            },
            fighter: if side == "zombie" {
                hero.into()
            } else {
                host.fighter.clone()
            },
            ..host.clone()
        };
        let mut g = Game::new_lan(host, guest, 58).unwrap();
        let mut client = replica(&g);
        check_frame(&mut g, &mut client);
        let first_role = client.mission.cart.attacking;
        let slot = expose(&mut g);
        let id = g.partner_id().unwrap();
        let position = g.mission.zones[0].pos;
        g.player.pos = g.base(true).unwrap().center();
        g.bot_mut(slot).pos = position;
        g.bot_mut(slot).surge.charge = 100.;
        for z in g.allies.iter_mut().chain(&mut g.enemies) {
            if z.id != id {
                z.spawn_protection = 5.;
            }
        }
        g.mission.cart.countdown = 0.;
        clear_feedback(&mut g);
        let idle = Input::default();
        g.step_lan(
            1. / 45.,
            &idle,
            &Input {
                surge: true,
                ..Default::default()
            },
        );
        check_frame(&mut g, &mut client);
        assert!(client.player.surge.active(), "{hero}");
        assert!(g.bot(slot).surge.active());
        assert_eq!(client.player.surge.charge, 0.);
        assert_eq!(g.player.surge.charge, 0.);
        assert!(!g.player.surge.active());
        assert_eq!(
            client.events.iter().filter(|e| e.name == "surge").count(),
            1
        );
        assert!(!g
            .events
            .iter()
            .any(|e| e.kind == "tip" && e.text == surge(hero).name));
        let remaining = client.player.surge.remaining;
        g.events.clear();
        g.step_lan(
            1. / 45.,
            &idle,
            &Input {
                power: true,
                ..Default::default()
            },
        );
        check_frame(&mut g, &mut client);
        assert!(client.player.surge.remaining < remaining);
        assert!(client.player.surge.active());
        assert_eq!(g.bot(slot).surge.remaining, client.player.surge.remaining);
        if matches!(hero, "cacau" | "maquinista") {
            assert!(client.player.alternate, "{hero}");
            assert_eq!(g.bot(slot).form, 1);
            assert_ne!(client.weapon_name(), client.hero.weapon);
            if hero == "cacau" {
                assert!(g.bot(slot).armored() && client.armored());
            }
        } else {
            assert!(client.hidden() && g.bot(slot).hidden(), "{hero}");
        }
        assert_eq!(
            client
                .events
                .iter()
                .filter(|e| e.kind == "cast" && e.name == hero)
                .count(),
            1
        );

        // Complete the result beat via the regular game loop. Both player
        // bodies and the spectator snapshot must start a fresh second leg.
        g.result_left = 0.01;
        clear_feedback(&mut g);
        g.step_lan(1. / 45., &idle, &idle);
        check_frame(&mut g, &mut client);
        assert!(client.mission.cart.first.is_some());
        assert_ne!(client.mission.cart.attacking, first_role);
        assert!(client.mission.cart.countdown > 0.);
        assert!(!client.player.alternate && !client.hidden());
        assert_eq!(client.player.bonus_time, 0.);
        assert!(!client.player.surge.active() && !g.bot(slot).surge.active());
        assert_eq!(client.player.surge.charge, 0.);
        assert_eq!(client.player.power_cd, 0.);
        assert_eq!(client.player.hp, client.player.hp_max);
        assert_eq!(client.weapon_name(), client.hero.weapon);
        for v in [&g, &client] {
            assert_eq!(v.events.iter().filter(|e| e.kind == "round").count(), 1);
            assert_eq!(v.events.iter().filter(|e| e.name == "clear").count(), 1);
        }
    }
}

#[test]
fn lan_parity_dashing_contests_but_spawn_protection_does_not() {
    for ally in [true, false] {
        for mode in ["dominio", "escolta"] {
            let mut g = pair(mode, ally);
            let slot = expose(&mut g);
            let center = if mode == "escolta" {
                g.mission.cart.pos
            } else {
                g.mission.zones[0].pos
            };
            g.world.obstacles.clear();
            for protection in [0., 0.5] {
                g.with_guest(|v| {
                    v.player.pos = center + Vec3::X;
                    v.player.spawn_protection = protection;
                    v.player.invulnerable = 0.27;
                });
                let z = g.bot(slot);
                let present = if mode == "escolta" {
                    g.contesting_cart(z)
                } else {
                    g.contesting_zone(z, center)
                };
                assert_eq!(present, protection <= 0., "{mode} aliado={ally}");
                if !ally {
                    let Target::Enemy(i) = slot else {
                        unreachable!()
                    };
                    let hp = g.enemies[i].hp;
                    g.hit(i, 50., false, "gun");
                    assert_eq!(g.enemies[i].hp, hp);
                }
            }
        }
    }
}

#[test]
fn lan_parity_raised_platform_and_jump_in_both_views() {
    for ally in [true, false] {
        let mut g = pair("equipes", ally);
        let mut remote = replica(&g);
        let slot = expose(&mut g);
        for on_floor in [true, false, true] {
            g.player.pos.y = if on_floor { 2.1 } else { 2.9 };
            g.player.grounded = on_floor;
            g.with_guest(|v| {
                v.player.pos.y = if on_floor { 1.6 } else { 2.3 };
                v.player.grounded = on_floor;
            });
            check_frame(&mut g, &mut remote);
            assert_eq!(g.bot(slot).grounded(), remote.player.grounded);
            assert_eq!(remote.bot(slot).grounded(), g.player.grounded);
        }
    }
}

#[test]
fn legacy_guest_cannot_sprint_in_a_new_session() {
    let travel = |sprint| {
        let mut g = pair("defesa", true);
        let mut client = replica(&g);
        let slot = expose(&mut g);
        let input = Input {
            forward: 1.,
            sprint,
            ..Default::default()
        };
        for _ in 0..30 {
            g.step_lan(1. / 60., &Input::default(), &input);
        }
        check_frame(&mut g, &mut client);
        assert_eq!(client.player.sprint, 0.);
        assert_eq!(g.bot(slot).running, 0.);
        client.player.pos
    };
    let regular = travel(false);
    assert!(flat(regular).length() > 0.5);
    assert_eq!(travel(true), regular);
}

#[test]
fn lan_parity_remote_steps_have_one_source() {
    let mut g = pair("defesa", true);
    let slot = expose(&mut g);
    clear_feedback(&mut g);
    for _ in 0..100 {
        g.step_lan(
            1. / 60.,
            &Input::default(),
            &Input {
                forward: 1.,
                ..Default::default()
            },
        );
    }
    let sent = &g.guests[0].as_ref().unwrap().events;
    let steps = sent.iter().filter(|e| e.name == "step").count();
    assert!(steps > 0);
    let other = |e: &&Event| e.name == "npc_step" && e.id == g.bot(slot).id;
    assert_eq!(sent.iter().filter(other).count(), 0);
    assert_eq!(g.events.iter().filter(other).count(), steps);
}

#[test]
fn garden_replica_accepts_final_wave_and_rejects_out_of_range_wave() {
    let mut g = pair("defesa", true);
    let mut client = replica(&g);
    g.mission.wave = DEFENSE_WAVES;
    g.prepare_defense();
    check_frame(&mut g, &mut client);
    assert_eq!(client.mission.wave, DEFENSE_WAVES);
    for invalid in [0, DEFENSE_WAVES + 1] {
        g.mission.wave = invalid;
        let packet = g.partner_snapshot().unwrap();
        assert!(client.apply_snapshot(&packet).is_err());
        assert_eq!(client.mission.wave, DEFENSE_WAVES);
    }
    g.mission.wave = DEFENSE_WAVES;
    g.mission.cleared = DEFENSE_WAVES + 1;
    assert!(client
        .apply_snapshot(&g.partner_snapshot().unwrap())
        .is_err());
}

#[test]
fn lan_parity_wave_notice_plays_once_after_preparation() {
    let mut g = pair("defesa", true);
    let mut client = replica(&g);
    for w in 2..=DEFENSE_WAVES {
        // Skip the fight, preserving the actual preparation/choice flow.
        g.enemies.clear();
        g.mission.prep = 0.;
        g.mission.queue.clear();
        g.step_lan(0.03, &Input::default(), &Input::default());
        clear_feedback(&mut g);
        if w % 2 == 0 {
            assert!(g.choose(0));
            assert!(g.choose_partner(1));
        } else {
            assert!(g.choose_partner(0));
            assert!(g.choose(1));
        }
        assert!(g.mission.prep > 0.);
        g.mission.prep = 0.01;
        g.step_lan(0.03, &Input::default(), &Input::default());
        check_frame(&mut g, &mut client);
        for ev in [&g.events, &client.events] {
            let title = format!("Onda {w} de {DEFENSE_WAVES}");
            let cue = if matches!((w - 1) % DEFENSE_BOSS_INTERVAL, 2 | 4) {
                "rumble"
            } else {
                "wave"
            };
            assert_eq!(
                ev.iter()
                    .filter(|e| e.kind == "notice" && e.title == title)
                    .count(),
                1
            );
            assert_eq!(
                ev.iter()
                    .filter(|e| e.kind == "sound" && e.name == cue)
                    .count(),
                1
            );
        }
    }
}

#[test]
fn solo_team_combat_keeps_the_selected_rewards_and_old_hard_stats() {
    for mode in &data().modes {
        for difficulty in 0..3 {
            for side in ["plant", "zombie"] {
                if !mode.teams && side == "zombie" {
                    continue;
                }
                let config = Config {
                    mode: mode.id.clone(),
                    side: side.into(),
                    difficulty,
                    ..Default::default()
                };
                let mut g = Game::new(config, 23);
                let selected =
                    &data().difficulties[if mode.id == "treino" { 1 } else { difficulty }];
                let base = if matches!(mode.id.as_str(), "equipes" | "dominio" | "escolta") {
                    &data().difficulties[2]
                } else {
                    selected
                };
                assert_eq!(g.config.difficulty, difficulty);
                assert_eq!(g.solo_team_level, mode.teams.then_some(difficulty));
                assert_eq!(
                    g.rival_level(false),
                    if mode.teams { difficulty } else { 0 }
                );
                assert_eq!(g.rival_level(true), 0);
                assert_eq!(g.d.name, selected.name);
                assert_eq!(g.d.pace, selected.pace);
                assert_eq!(
                    (g.d.hp, g.d.speed, g.d.damage),
                    (base.hp, base.speed, base.damage),
                    "{}",
                    mode.id
                );
                if mode.teams {
                    for z in g.enemies.iter().chain(&g.allies) {
                        let scale = if z.ally { 1. } else { base.hp };
                        assert_eq!(z.hp_max, (z.hero.unwrap().hp * 1.22 * scale).round());
                    }
                }
                let before = g.score;
                g.award(100.);
                assert_eq!(g.score - before, (100. * selected.score).round() as u32);
            }
        }
    }
}

#[test]
fn room_combat_uses_cooperative_stats_and_symmetric_versus_tactics() {
    for mode in ["equipes", "dominio", "escolta", "defesa"] {
        for difficulty in 0..3 {
            for side in ["plant", "zombie"] {
                for ally in [true, false] {
                    if mode == "defesa" && (!ally || side == "zombie") {
                        continue;
                    }
                    let host = Config {
                        mode: mode.into(),
                        side: side.into(),
                        difficulty,
                        ..Default::default()
                    };
                    let mut guest = host.clone();
                    if !ally {
                        guest.side = if side == "plant" { "zombie" } else { "plant" }.into();
                    }
                    let mut g = Game::new_lan(host, guest.clone(), 41).unwrap();
                    let mut replica =
                        Game::new_replica(guest, 41, g.partner_id().unwrap()).unwrap();
                    let expected = if g.teams && ally {
                        content::solo_team_difficulty(difficulty)
                    } else {
                        &data().difficulties[difficulty]
                    };
                    assert!(std::ptr::eq(g.d, expected));
                    assert_eq!(g.d.score, data().difficulties[difficulty].score);
                    assert_eq!(g.d.pace, data().difficulties[difficulty].pace);
                    if g.teams {
                        assert_eq!(g.rival_level(false), difficulty);
                        assert_eq!(g.rival_level(true), if ally { 0 } else { difficulty });
                        for z in g
                            .enemies
                            .iter()
                            .chain(&g.allies)
                            .filter(|z| Some(z.id) != g.partner_id())
                        {
                            let scale = if ally && z.ally { 1. } else { expected.hp };
                            assert_eq!(z.hp_max, (z.hero.unwrap().hp * 1.22 * scale).round());
                        }
                    }
                    replica
                        .apply_snapshot(&g.partner_snapshot().unwrap())
                        .unwrap();
                    assert!(std::ptr::eq(replica.d, expected));
                    assert!(std::ptr::eq(g.d, expected));
                    if g.teams {
                        assert_eq!(replica.rival_level(false), difficulty);
                        assert_eq!(replica.rival_level(true), if ally { 0 } else { difficulty });
                    }
                    let pilot = Game::new_exhibition(g.config.clone(), 41);
                    assert!(pilot.partner_id().is_none());
                    assert_eq!(pilot.rival_level(false), 0);
                    if g.teams {
                        assert!(std::ptr::eq(pilot.d, &data().difficulties[difficulty]));
                    }
                }
            }
        }
    }
}

#[test]
fn co_op_uses_solo_combat_pressure_against_both_humans_and_allies() {
    for mode in ["equipes", "dominio", "escolta"] {
        let host = Config {
            mode: mode.into(),
            difficulty: 0,
            ..Default::default()
        };
        let mut g = Game::new_lan(host.clone(), host, 19).unwrap();
        g.mission.cart.countdown = 0.;
        let guest = expose(&mut g);
        let ai = (0..g.allies.len())
            .map(Target::Ally)
            .find(|&t| t != guest)
            .unwrap();
        g.bot_mut(ai).pos = Vec3::X;
        g.bot_mut(ai).spawn_protection = 0.;
        for target in [Target::Player, guest, ai] {
            let before = g.target_health(target).0;
            g.bot_damage(target, 50., Vec3::Z, false);
            let expected = 50. * data().difficulties[2].damage;
            assert!(
                (before - g.target_health(target).0 - expected).abs() < 0.01,
                "{mode} {target:?}"
            );
        }
    }
}

#[test]
fn lan_lift_applies_once_to_the_remote_player() {
    let mut g = pair("equipes", true);
    expose(&mut g);
    let mut client = replica(&g);
    g.field("updraft", Vec3::ZERO, 1.1, 3.2, "#f8c1ff", 0., 0);
    g.update_fields(0.1);
    check_frame(&mut g, &mut client);
    assert!(client.player.grounded);
    g.with_guest(|v| v.player.jump_held = true);
    g.update_fields(0.1);
    check_frame(&mut g, &mut client);
    assert!(!client.player.grounded && client.player.vy >= 11.);
    assert!(!g.fields.iter().any(|f| f.kind == "updraft"));
    assert!(g.player.grounded);
}

#[test]
fn serena_tracks_hits_through_guest_view_changes_without_locking_human_aim() {
    let mut g = pair("equipes", false);
    let slot = expose(&mut g);
    let mut client = replica(&g);
    let actor = Target::Ally(0);
    g.bot_mut(actor).kind = "maracuja".into();
    for _ in 0..5 {
        g.weapon_damage(actor, slot, 2., Vec3::Z * 4.);
        g.with_guest(|v| assert_eq!(v.player.slow, 0.));
    }
    g.weapon_damage(actor, slot, 2., Vec3::Z * 4.);
    assert_eq!(g.bot(slot).frozen, 0.);
    check_frame(&mut g, &mut client);
    assert_eq!(client.player.slow, 0.58);
    assert!(client.player.conditions.pollen_until > client.time);
    assert_eq!(g.player.conditions.pollen_until, 0.);
}

#[test]
fn lan_slip_and_pollen_cues_follow_the_victim_and_not_the_caster() {
    let mut g = pair("equipes", false);
    let slot = expose(&mut g);
    let mut client = replica(&g);
    clear_feedback(&mut g);
    let z = g.bot_mut(slot);
    z.moving = 1.;
    z.sync_ground_contact(true);
    g.bot_peel_hit(slot);
    g.field("pollen", Vec3::ZERO, 1.1, 4.8, "#eed478", 12., 0);
    g.update_fields(0.07);
    for _ in 0..2 {
        g.with_guest(|v| v.slip_cue());
    }
    check_frame(&mut g, &mut client);
    assert!(client.player.conditions.pollen_until > client.time);
    assert!(client.player.conditions.slip_until > client.time);
    assert_eq!(client.events.iter().filter(|e| e.name == "slip").count(), 1);
    assert_eq!(g.player.conditions.pollen_until, 0.);
    assert_eq!(g.player.conditions.slip_until, 0.);
    assert!(!g.events.iter().any(|e| e.name == "slip"));
    g.with_guest(|v| v.slip_cue());
    check_frame(&mut g, &mut client);
    assert!(!client.events.iter().any(|e| e.name == "slip"));
}

#[test]
fn lan_polar_front_rewards_the_remote_caster_on_the_first_chill() {
    let mut g = pair("equipes", false);
    let slot = expose(&mut g);
    let mut client = replica(&g);
    let pos = g.player.pos;
    g.with_guest(|v| {
        v.field("hail", pos, 0.6, 5., "#88deff", 21., 0);
        v.update_fields(0.08);
    });
    check_frame(&mut g, &mut client);
    assert_eq!(client.player.shield, 42.);
    assert_eq!(client.player.ice_guard, 3.);
    assert_eq!(g.bot(slot).shield, 42.);
    assert!(g.player.slow > 0. && g.player.conditions.ice_until > g.time);
    assert_eq!(g.player.shield, 0.);
}

#[test]
fn lan_movement_cleanse_cancels_the_fall_on_both_cameras() {
    let host = Config {
        mode: "equipes".into(),
        plant: "maracuja".into(),
        ..Config::default()
    };
    let guest = Config {
        plant: "milho".into(),
        ..host.clone()
    };
    let mut g = Game::new_lan(host, guest, 58).unwrap();
    let slot = expose(&mut g);
    let mut client = replica(&g);
    g.time = 3.;
    g.player.grounded = true;
    g.player.move_amount = 1.;
    let z = g.bot_mut(slot);
    z.sync_ground_contact(true);
    z.moving = 1.;
    // A player proxy must ignore bot-only stun immunity.
    z.ground_stun(2., 0.2);
    z.frozen = 0.;
    g.bot_peel_hit(Target::Player);
    g.bot_peel_hit(slot);
    check_frame(&mut g, &mut client);
    assert!(g.player.conditions.slip_until > g.time);
    assert_eq!(
        g.player.conditions.slip_until,
        client.player.conditions.slip_until
    );
    assert_eq!(g.player.slow, client.player.slow);
    g.player.surge.charge = 100.;
    g.player_surge();
    check_frame(&mut g, &mut client);
    for state in [&g, &client] {
        assert_eq!(state.player.slow, 0.);
        assert_eq!(state.player.conditions.slip_until, 0.);
    }
}

#[test]
fn lan_persistent_power_credits_both_humans_without_bot_scaling() {
    for level in 0..3 {
        let host = Config {
            mode: "equipes".into(),
            plant: "abacaxi".into(),
            difficulty: level,
            ..Default::default()
        };
        let guest = Config {
            side: "zombie".into(),
            fighter: "ferreiro".into(),
            ..host.clone()
        };
        let mut g = Game::new_lan(host, guest, 58).unwrap();
        let slot = expose(&mut g);
        let mut client = replica(&g);
        let id = g.partner_id().unwrap();
        let h = g.player.hp;
        let v = g.bot(slot).hp;
        let host_charge = g.player.surge.charge;
        let other_charge = g.bot(slot).surge.charge;
        g.skill_damage(id, false, Target::Player, 11., g.bot(slot).pos);
        assert_eq!(g.player.hp, h - 11., "guest Q, level {level}");
        assert_eq!(g.stats.damage, 0.);
        assert_eq!(g.guests[0].as_ref().unwrap().stats.damage, 11.);
        g.skill_damage(0, true, slot, 11., g.player.pos);
        assert_eq!(g.bot(slot).hp, v - 11.);
        assert_eq!(g.stats.damage, 11.);
        assert!(g.player.surge.charge > host_charge && g.bot(slot).surge.charge > other_charge);
        check_frame(&mut g, &mut client);
        assert_eq!(client.player.hp, v - 11.);
    }
}

#[test]
fn lan_invisible_guest_only_breaks_locks_on_the_guest() {
    for ally in [true, false] {
        let mut g = pair("equipes", ally);
        let slot = expose(&mut g);
        let watching_guest = if ally {
            Target::Enemy(0)
        } else {
            Target::Ally(0)
        };
        let watching_host = (0..4)
            .map(Target::Enemy)
            .find(|&t| t != slot && t != watching_guest)
            .unwrap();
        for (bot, victim) in [(watching_guest, slot), (watching_host, Target::Player)] {
            let z = g.bot_mut(bot);
            z.target = Some(victim);
            z.shot_target = Some(victim);
            z.awareness.contact = Some(victim);
            z.wind = 0.18;
        }
        g.with_guest(|q| q.lose_contact(Target::Player));
        let z = g.bot(watching_guest);
        assert_eq!(z.target, None);
        assert_eq!(z.shot_target, None);
        assert_eq!(z.awareness.contact, None);
        assert_eq!(z.wind, 0.);
        let z = g.bot(watching_host);
        assert_eq!(z.target, Some(Target::Player));
        assert_eq!(z.shot_target, Some(Target::Player));
        assert_eq!(z.awareness.contact, Some(Target::Player));
        assert_eq!(z.wind, 0.18);
    }
}

#[test]
fn new_fighters_are_selectable_and_replicated_in_lan() {
    for id in ["medico", "cartografo", "ninja"] {
        let host = Config {
            mode: "equipes".into(),
            side: "zombie".into(),
            fighter: id.into(),
            ..Default::default()
        };
        assert!(host.valid_for_lan());
        let guest = Config {
            side: "plant".into(),
            ..host.clone()
        };
        let mut game = Game::new_lan(host, guest, 19).unwrap();
        assert_eq!(game.hero.id, id);
        let mut client = replica(&game);
        check_frame(&mut game, &mut client);
        assert!(client
            .enemies
            .iter()
            .any(|z| z.kind == id && z.hero.is_some()));
    }
}

#[test]
fn lan_guest_otto_rises_toward_the_snow_pillar_and_releases_with_gravity() {
    let host = Config {
        mode: "equipes".into(),
        map: "neve".into(),
        ..Default::default()
    };
    let guest = Config {
        side: "zombie".into(),
        fighter: "mergulhador".into(),
        ..host.clone()
    };
    let mut g = Game::new_lan(host, guest, 58).unwrap();
    let mut client = replica(&g);
    let slot = g.guests[0].as_ref().unwrap().slot;
    let start = Vec3::new(3.85, 0., -3.5);
    g.bot_mut(slot).pos = start;
    g.with_guest(|v| {
        v.player.grounded = true;
        v.player.vy = 0.;
        v.player.spawn_protection = 0.;
        v.player.yaw = std::f32::consts::PI;
        v.player.pitch = (4.9 - v.eye().y).atan2(5.65);
    });
    g.guests[0].as_mut().unwrap().input = Input {
        power: true,
        ..Default::default()
    };
    g.update_humans(1. / 60., &Input::default());
    check_frame(&mut g, &mut client);
    assert!(client.player.tide.airborne());
    assert!(client.player.tow_target.unwrap().y > 2.2);
    for _ in 0..18 {
        g.update_humans(1. / 60., &Input::default());
    }
    check_frame(&mut g, &mut client);
    assert!(client.player.pos.y > 1.5);
    assert!(client.player.tow_target.is_some() && !client.player.grounded);
    assert_eq!(g.player.pos.y, 0.);
    g.guests[0].as_mut().unwrap().input = Input {
        power: true,
        ..Default::default()
    };
    g.update_humans(1. / 60., &Input::default());
    check_frame(&mut g, &mut client);
    assert!(client.player.tow_target.is_none());
    let vy = client.player.vy;
    g.update_humans(1. / 60., &Input::default());
    check_frame(&mut g, &mut client);
    assert!(vy > 0. && client.player.vy < vy);
}

#[test]
fn sentry_shoulder_recovers_at_the_same_rate_on_the_host_and_guest() {
    let mut g = pair("equipes", true);
    expose(&mut g);
    let mut client = replica(&g);
    g.world.obstacles.clear();
    g.world.obstacles.push(Obstacle {
        x: 0.,
        z: 1.55,
        w: 6.,
        d: 0.2,
        h: 5.,
        base: 0.,
        shape: 0,
    });
    client.world.obstacles = g.world.obstacles.clone();
    g.with_guest(|v| {
        v.player.yaw = 0.;
        v.player.pitch = 0.;
        v.player.grounded = true;
        v.plant_corn(Target::Player);
    });
    for _ in 0..24 {
        g.step_lan(1. / 60., &Input::default(), &Input::default());
    }
    check_frame(&mut g, &mut client);
    assert!(client.sentry_view() && client.sentry_arm() < 0.4);
    g.world.obstacles.clear();
    client.world.obstacles.clear();
    for _ in 0..10 {
        g.step_lan(1. / 60., &Input::default(), &Input::default());
        let (arm, ray) = g.with_guest(|v| (v.sentry_arm(), v.sentry_bore()));
        check_frame(&mut g, &mut client);
        assert!((client.sentry_arm() - arm).abs() < 0.0001);
        assert!(client.sentry_bore().distance(ray) < 0.001);
    }
    assert!(client.sentry_arm() > 0.99);
}

#[test]
fn lan_replicates_the_guest_stance_and_release() {
    for id in ["milho", "dioneia"] {
        let host = Config { mode:"equipes".into(), ..Default::default() };
        let guest = Config { plant:id.into(), ..host.clone() };
        let mut g = Game::new_lan(host, guest, 58).unwrap();
        let slot = expose(&mut g);
        let mut client = replica(&g);
        let mut keys = Input { aim:id=="dioneia", power:id=="milho", ..Default::default() };
        for _ in 0..24 {
            g.step_lan(1. / 60., &Input::default(), &keys);
            keys.power = false;
        }
        check_frame(&mut g, &mut client);
        assert!(g.bot(slot).stance.active() && client.ability_camera(), "{id}");
        assert_eq!(g.bot(slot).stance.blend, client.player.stance.blend);
        assert!(client.eye().y - client.player.pos.y < 0.8);
        keys.aim = false;
        keys.power = id == "milho";
        g.step_lan(1. / 60., &Input::default(), &keys);
        check_frame(&mut g, &mut client);
        assert!(!g.bot(slot).stance.active() && !client.ability_camera());
    }
}

#[test]
fn lan_guest_crown_acid_survives_view_changes_and_credits_the_kill() {
    let host = Config {
        mode: "equipes".into(),
        side: "zombie".into(),
        fighter: "ferreiro".into(),
        ..Default::default()
    };
    let guest = Config {
        side: "plant".into(),
        plant: "abacaxi".into(),
        ..host.clone()
    };
    let mut g = Game::new_lan(host, guest, 58).unwrap();
    expose(&mut g);
    let mut client = replica(&g);
    g.world.obstacles.clear();
    g.player.hp = 39.;
    g.with_guest(|v| {
        v.player.yaw = std::f32::consts::FRAC_PI_2;
        v.player.pitch = 0.;
        v.orchard_cast(&v.orchard_preview());
    });
    g.tick_orchard(0.4);
    assert_eq!(g.player.hp, 4.);
    check_frame(&mut g, &mut client);
    let host_body = client.enemies.iter().find(|e| Some(e.id) == g.partner_id()).unwrap();
    assert_eq!(host_body.conditions.crown_acid_until, g.time + 3.);
    g.tick_orchard(0.5);
    assert_eq!(g.player.hp, 0.);
    assert_eq!(g.stats.damage, 0.);
    let stats = &g.guests[0].as_ref().unwrap().stats;
    assert_eq!((stats.damage, stats.kills), (39., 1));
}

#[test]
fn lan_guest_crown_keeps_aim_and_recall_in_the_owners_view() {
    let host = Config { mode: "equipes".into(), plant: "milho".into(), ..Default::default() };
    let guest = Config { plant: "abacaxi".into(), ..host.clone() };
    let mut g = Game::new_lan(host, guest, 58).unwrap();
    expose(&mut g);
    let id = g.partner_id().unwrap();
    let mut client = replica(&g);
    for game in [&mut g, &mut client] {
        game.world.obstacles.clear();
        game.world.walkable.clear();
    }
    let aim = g.with_guest(|g| {
        g.player.yaw = 0.15;
        g.player.pitch = 0.21;
        g.forward()
    });
    let dt = 1. / 60.;
    let idle = Input::default();
    let q = Input { power: true, ..Default::default() };
    g.step_lan(dt, &idle, &q);
    check_frame(&mut g, &mut client);
    let crown = |g: &Game, owner| {
        g.orchard.crowns.iter().find(|c| c.owner == owner).unwrap().clone()
    };
    let observed = crown(&client, 0);
    assert_eq!(observed.pins.len(), 7);
    let tip = &observed.pins[3];
    assert!((tip.goal - tip.from).distance(aim * 14.) < 0.001);
    assert_eq!(tip.goal, crown(&g, id).pins[3].goal);
    for _ in 0..78 {
        g.step_lan(dt, &idle, &idle);
    }
    check_frame(&mut g, &mut client);
    assert_eq!(client.repeat_name(), Some("Chamar espinhos"));
    let pin = crown(&client, 0).pins[3].pos;
    assert_eq!(client.power_preview().paths[3][0], pin);
    g.step_lan(dt, &idle, &q);
    check_frame(&mut g, &mut client);
    let back = crown(&client, 0);
    assert!(back.returning && crown(&g, id).returning);
    assert_eq!(back.pins[3].from, pin);
    assert!(back.pins[3].goal.distance(client.eye()) < 0.001);
    let sideways = Input { side: 1., ..Default::default() };
    let stationary = client.eye();
    for _ in 0..14 {
        g.step_lan(dt, &idle, &sideways);
    }
    check_frame(&mut g, &mut client);
    let moving = crown(&client, 0);
    assert!(stationary.distance(client.eye()) > 0.4);
    assert_eq!(moving.pins[3].goal, crown(&g, id).pins[3].goal);
    assert!(moving.pins[3].goal.distance(client.eye()) < 0.001);
}

#[test]
fn lan_mint_preview_keeps_a_live_root_and_release_keeps_only_the_garden() {
    let host = Config { mode: "equipes".into(), ..Default::default() };
    let guest = Config { plant: "hortela".into(), ..host.clone() };
    let mut g = Game::new_lan(host, guest, 58).unwrap();
    expose(&mut g);
    g.player.hp -= 55.;
    g.player.since_damage = 0.;
    let before = g.player.hp;
    g.with_guest(|g| g.player.yaw = std::f32::consts::FRAC_PI_2);
    let mut client = replica(&g);
    let mut keys = Input { aim: true, power_alt: true, ..Default::default() };
    for frame in 0..47 {
        // Face away and preview Q just before the first healing pulse.
        if frame == 22 {
            g.with_guest(|g| g.player.yaw = 0.);
            keys.aim = false;
            keys.cancel_fire = true;
        }
        if frame == 42 {
            keys.aim = true;
            keys.cancel_fire = false;
            keys.power = true;
        }
        g.step_lan(1. / 60., &Input::default(), &keys);
        keys.power = false;
    }
    check_frame(&mut g, &mut client);
    assert!(g.player.hp > before);
    assert_eq!(client.player.aim, 0.);
    assert!(client.player.power_cd > 0.);
    let present = |g: &Game, root: bool| g.orchard.mint.iter().any(|m| {
        m.owner == 0 && m.active && m.target.is_some() == root
    });
    assert!(present(&client, true) && present(&client, false));
    g.step_lan(1. / 60., &Input::default(), &Input::default());
    check_frame(&mut g, &mut client);
    assert!(!present(&client, true) && present(&client, false));
}
