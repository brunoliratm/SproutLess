use broto_sim::{Config, Enemy, Game, Input, Obstacle, Vec3};
use std::f32::consts::PI;

const TICK: f32 = 1. / 45.;
const SEED: u64 = 58;

fn actor(game: &Game, id: u64) -> &Enemy {
    game.allies
        .iter()
        .chain(&game.enemies)
        .find(|z| z.id == id)
        .unwrap()
}

fn actor_mut(game: &mut Game, id: u64) -> &mut Enemy {
    game.allies
        .iter_mut()
        .chain(&mut game.enemies)
        .find(|z| z.id == id)
        .unwrap()
}

fn step(game: &mut Game, ticks: usize, guest: &Input) {
    for _ in 0..ticks {
        game.step_lan(TICK, &Input::default(), guest);
        game.events.clear();
    }
}

fn frame(game: &mut Game, client: &mut Game) {
    client.events.clear();
    client
        .apply_snapshot(&game.partner_snapshot().unwrap())
        .unwrap();
}

fn near(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, found {actual}"
    );
}

fn arena(fighter: &str, together: bool) -> (Game, Game) {
    let host = Config {
        mode: "equipes".into(),
        side: if together { "zombie" } else { "plant" }.into(),
        fighter: "marujo".into(),
        plant: "abacaxi".into(),
        ..Default::default()
    };
    let guest = Config {
        side: "zombie".into(),
        fighter: fighter.into(),
        ..host.clone()
    };
    let mut game = Game::new_lan(host, guest.clone(), SEED).unwrap();
    let id = game.partner_id().unwrap();
    let mut client = Game::new_replica(guest, SEED, id).unwrap();

    // Keep the real LAN roster and its IDs. Isolate the human controls
    // from AI attacks in a level stretch of the arena.
    for view in [&mut game, &mut client] {
        view.world.obstacles.clear();
        view.world.walkable.clear();
        view.pickups.clear();
    }
    game.player.pos = Vec3::Z * 2.;
    game.player.spawn_protection = 0.;
    for (i, z) in game.allies.iter_mut().chain(&mut game.enemies).enumerate() {
        if z.id == id {
            z.pos = Vec3::ZERO;
        } else {
            z.pos = Vec3::new(-10. + i as f32 * 3., 0., -13.);
            z.frozen = 20.;
            z.spawn_protection = 0.;
        }
    }
    game.partner_look(PI, 0.);
    // The guest's actual controller has its own opening protection.
    step(&mut game, 45, &Input::default());
    frame(&mut game, &mut client);
    assert_eq!(client.hero.id, fighter);
    assert_eq!(client.player.pos, actor(&game, id).pos);
    assert_eq!(actor(&game, id).ally, together);
    assert_eq!(actor(&client, id).ally, together);
    assert_eq!(actor(&client, id).kind, game.hero.id);
    assert_eq!(client.player.spawn_protection, 0.);

    (game, client)
}

fn bot_id(game: &Game, plant: bool) -> u64 {
    game.allies
        .iter()
        .chain(&game.enemies)
        .find(|z| z.bot_plant == plant && Some(z.id) != game.partner_id())
        .unwrap()
        .id
}

fn injure_doctor_team(game: &mut Game) -> (u64, u64) {
    let id = game.partner_id().unwrap();
    let friend = bot_id(game, false);
    let rival = bot_id(game, true);
    game.player.hp -= 60.;
    game.player.since_damage = 0.;
    actor_mut(game, id).hp -= 60.;
    let ally = actor_mut(game, friend);
    ally.pos = Vec3::X * 2.;
    ally.hp -= 60.;
    let foe = actor_mut(game, rival);
    foe.pos = -Vec3::X * 2.;
    foe.hp -= 60.;
    (friend, rival)
}

#[test]
fn medico_convidado_cura_o_proprio_time_e_leva_o_plantao_consigo() {
    for together in [true, false] {
        let (mut game, mut client) = arena("medico", together);
        let (mut control, _) = arena("medico", together);
        let id = game.partner_id().unwrap();
        let (friend, rival) = injure_doctor_team(&mut game);
        assert_eq!(injure_doctor_team(&mut control), (friend, rival));
        // These bots have been idle since the opening. Their ordinary
        // regeneration continues even while frozen, so compare the same
        // tick of an identical match without the guest's healing power.
        step(
            &mut game,
            1,
            &Input {
                power: true,
                ..Default::default()
            },
        );
        step(&mut control, 1, &Input::default());
        frame(&mut game, &mut client);
        let field = game.fields.iter().find(|f| f.kind == "plantao").unwrap();
        assert_eq!(field.owner, id);
        assert_eq!(field.max, 4.);
        assert_eq!(client.fields[0].owner, 0);
        assert_eq!(client.fields[0].id, field.id);
        near(client.player.hp, actor(&control, id).hp + 18., 0.01);
        near(
            actor(&game, friend).hp,
            actor(&control, friend).hp + 18.,
            0.01,
        );
        near(actor(&game, rival).hp, actor(&control, rival).hp, 0.01);
        near(
            game.player.hp,
            control.player.hp + if together { 18. } else { 0. },
            0.01,
        );
        assert_eq!(game.stats.assistance, 0.);
        near(
            client.stats.assistance,
            if together { 36. } else { 18. },
            0.01,
        );

        // Walk sideways for the second healing pulse. The field's center
        // follows the guest in both perspectives, instead of the host.
        let start = client.player.pos;
        let movement = Input {
            side: 1.,
            ..Default::default()
        };
        for view in [&mut game, &mut control] {
            step(view, 15, &movement);
            step(view, 31, &Input::default());
        }
        frame(&mut game, &mut client);
        assert!(client.player.pos.distance(start) > 0.7);
        let field = game.fields.iter().find(|f| f.kind == "plantao").unwrap();
        assert!(field.pos.distance(client.player.pos) < 0.08);
        assert_eq!(client.fields[0].pos, field.pos);
        near(client.player.hp, actor(&control, id).hp + 36., 0.01);
        step(&mut game, 140, &Input::default());
        step(&mut control, 140, &Input::default());
        frame(&mut game, &mut client);
        assert!(game.fields.is_empty() && client.fields.is_empty());
        near(actor(&game, rival).hp, actor(&control, rival).hp, 0.01);
        assert!(client.player.power_cd > 0.);
    }
}

#[test]
fn cartografo_convidado_baliza_fixa_protege_aliados_e_marca_rivais_visiveis() {
    let (mut game, mut client) = arena("cartografo", false);
    let id = game.partner_id().unwrap();
    let friend = bot_id(&game, false);
    let blocked = bot_id(&game, true);
    actor_mut(&mut game, friend).pos = Vec3::X * 2.;
    actor_mut(&mut game, blocked).pos = -Vec3::X * 3.;
    let wall = Obstacle {
        shape: 0,
        x: -1.5,
        z: 0.,
        w: 0.24,
        d: 8.,
        base: 0.,
        h: 3.,
    };
    game.world.obstacles.push(wall);
    client.world.obstacles.push(wall);

    // Aim close to the feet; the host lies within the radius but the
    // second opponent has solid cover between it and the beacon.
    game.partner_look(PI, -1.25);
    step(
        &mut game,
        1,
        &Input {
            power: true,
            ..Default::default()
        },
    );
    frame(&mut game, &mut client);
    let field = game.fields.iter().find(|f| f.kind == "baliza").unwrap();
    assert_eq!(field.owner, id);
    assert_eq!(field.r, 6.);
    assert_eq!(field.max, 6.);
    let center = field.pos;
    assert_eq!(client.fields[0].owner, 0);
    assert_eq!(client.fields[0].pos, center);
    assert_eq!(client.player.shield, 32.);
    assert!(client.player.team_boost > 1.);
    assert_eq!(actor(&game, friend).shield, 32.);
    assert!(actor(&game, friend).speed_up > 1.);
    assert_eq!(actor(&game, friend).boost_owner, Some(id));
    assert_eq!(actor(&client, friend).boost_owner, Some(0));
    assert_eq!(game.player.shield, 0.);
    assert_eq!(game.player.team_boost, 0.);
    assert!(game.player.marked > 1.);
    assert!(actor(&client, id).marked > 1.);
    let covered = actor(&game, blocked);
    assert!(covered.pos.distance(center) < 6.);
    assert!(!broto_sim::space::visible_segment(
        &game.world.obstacles,
        center + Vec3::Y * 0.65,
        covered.center(),
        0.015,
    ));
    assert_eq!(covered.marked, 0.);

    // The mark amplifies a shot from the guest by 22 percent.
    let hp = game.player.hp;
    let ammo = client.player.ammo;
    let damage = client.hero.damage * broto_sim::ballistics::primary_scale("cartografo", true);
    game.partner_look(PI, -0.34);
    let start = client.player.pos;
    step(
        &mut game,
        1,
        &Input {
            fire: true,
            ..Default::default()
        },
    );
    frame(&mut game, &mut client);
    assert_eq!(client.player.ammo, ammo - 1);
    near(hp - game.player.hp, damage * 1.22, 0.05);
    near(client.stats.damage, damage * 1.22, 0.05);

    step(
        &mut game,
        20,
        &Input {
            forward: -1.,
            ..Default::default()
        },
    );
    frame(&mut game, &mut client);
    assert!(client.player.pos.distance(start) > 1.);
    assert_eq!(client.fields[0].pos, center);
    assert_eq!(game.fields[0].pos, center);
    step(&mut game, 320, &Input::default());
    frame(&mut game, &mut client);
    assert!(game.fields.is_empty() && client.fields.is_empty());
    assert_eq!(game.player.marked, 0.);
    assert_eq!(client.player.shield, 0.);
    assert_eq!(client.player.team_boost, 0.);
}

#[test]
fn ninja_convidado_avanca_oito_metros_corta_uma_vez_e_respeita_paredes() {
    for wall in [false, true] {
        let (mut game, mut client) = arena("ninja", false);
        let id = game.partner_id().unwrap();
        game.player.pos = Vec3::new(0.95, 0., 1.8);
        let far = bot_id(&game, true);
        actor_mut(&mut game, far).pos = Vec3::new(0.95, 0., 6.);
        let friend = bot_id(&game, false);
        actor_mut(&mut game, friend).pos = Vec3::new(1.7, 0., 2.8);
        if wall {
            let barrier = Obstacle {
                shape: 0,
                x: 0.,
                z: 4.7,
                w: 8.,
                d: 0.24,
                base: 0.,
                h: 3.,
            };
            game.world.obstacles.push(barrier);
            client.world.obstacles.push(barrier);
        }
        frame(&mut game, &mut client);
        let preview = client.power_preview();
        assert!(preview.valid);
        let host_hp = game.player.hp;
        let far_hp = actor(&game, far).hp;
        let friend_hp = actor(&game, friend).hp;
        step(
            &mut game,
            1,
            &Input {
                power: true,
                ..Default::default()
            },
        );
        frame(&mut game, &mut client);
        assert_eq!(client.vanguard_action(0).unwrap().0, "ninja_prepare");
        assert_eq!(game.vanguard_action(id).unwrap().0, "ninja_prepare");

        step(&mut game, 14, &Input::default());
        frame(&mut game, &mut client);
        near(game.player.hp, host_hp - 52., 0.01);
        near(client.stats.damage, 52., 0.01);
        step(&mut game, 23, &Input::default());
        frame(&mut game, &mut client);
        near(game.player.hp, host_hp - 52., 0.01);
        near(actor(&game, friend).hp, friend_hp, 0.01);
        assert!(!game.vanguard_locked(id) && !client.vanguard_locked(0));
        assert!(client.player.pos.distance(preview.center) < 0.12);
        if wall {
            assert!((3.9..4.7).contains(&client.player.pos.z));
            near(actor(&game, far).hp, far_hp, 0.01);
            near(client.stats.damage, 52., 0.01);
        } else {
            near(client.player.pos.z, 8., 0.12);
            near(actor(&game, far).hp, far_hp - 52., 0.01);
            near(client.stats.damage, 104., 0.01);
        }
        assert_eq!(game.stats.damage, 0.);
        assert_eq!(client.player.pos, actor(&game, id).pos);
    }
}
