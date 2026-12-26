use super::*;

fn lane(hero: &str) -> Game {
    let undead = matches!(hero, "geada" | "bomba");
    let mut g = Game::new(
        Config {
            mode: "equipes".into(),
            side: if undead { "zombie" } else { "plant" }.into(),
            plant: if undead { "milho" } else { hero }.into(),
            fighter: if undead { hero } else { "marujo" }.into(),
            ..Config::default()
        },
        412,
    );
    g.world.obstacles.clear();
    g.world.bases = None;
    g.world.walkable.clear();
    g.fields.clear();
    g.player.pos = Vec3::ZERO;
    g.player.yaw = 0.;
    g.player.pitch = 0.;
    g.player.spawn_protection = 0.;
    g.player.invulnerable = 0.;
    g.time = 20.;
    for (i, z) in g.allies.iter_mut().chain(&mut g.enemies).enumerate() {
        z.pos = Vec3::new(-17., 0., i as f32 * 2.);
        z.spawn_protection = 0.;
        z.hp = z.hp_max;
        z.shield = 0.;
    }
    g
}

#[test]
fn third_shot_widens_the_lane_but_cannot_reach_behind_a_corner() {
    let mut g = lane("bambu");
    g.enemies[0].pos = Vec3::new(0.85, 0., -5.);
    g.enemies[1].pos = Vec3::new(-0.85, 0., -5.);
    g.enemies[2].pos = Vec3::new(0., 0., -9.);
    g.world.obstacles.push(Obstacle {
        x: -0.65,
        z: -3.5,
        w: 0.77,
        d: 0.6,
        base: 0.,
        h: 3.,
        shape: 0,
    });
    g.player.aim = 1.;
    g.use_power();
    for _ in 0..2 {
        g.shoot();
    }
    assert_eq!(g.enemies[0].hp, g.enemies[0].hp_max);
    assert!(g.enemies[2].hp < g.enemies[2].hp_max);
    g.shoot();
    assert!(g.enemies[0].hp < g.enemies[0].hp_max);
    assert_eq!(g.enemies[1].hp, g.enemies[1].hp_max);
    assert_eq!(
        g.events
            .iter()
            .filter(|e| e.kind == "beam" && e.style == "windblade")
            .count(),
        1
    );
    assert_eq!(g.player.ammo, g.player.clip);
}

#[test]
fn the_glide_does_not_require_a_cast_and_the_current_requires_consent() {
    let mut g = lane("orquidea");
    g.player.grounded = false;
    g.player.pos.y = 3.;
    g.player.vy = -6.;
    g.update_player(
        0.04,
        &Input {
            jump_held: true,
            ..Input::default()
        },
    );
    assert!(g.player.glide > 0. && g.player.vy > -6.);
    assert_eq!(g.player.power_cd, 0.);
    let mut g = lane("milho");
    g.allies[0].pos = Vec3::X;
    g.field(
        "updraft",
        Vec3::ZERO,
        UPDRAFT_RADIUS,
        UPDRAFT_LIFE,
        "#ffffff",
        0.,
        g.allies[0].id,
    );
    g.fields[0].bot_side = Some(true);
    g.update_bot_fields(0.12);
    assert!(g.player.grounded && g.fields.len() == 1);
    g.player.jump_held = true;
    g.update_bot_fields(0.12);
    assert!(g.player.vy >= 11. && !g.player.grounded && g.fields.is_empty());
}

#[test]
fn main_barrel_ammunition_never_splits_and_the_q_fuses_are_distinct() {
    let mut g = lane("bomba");
    g.field("keg", Vec3::NEG_Z * 5., PRIMARY_BARREL_RADIUS, 0.5, "#eecc00", 18., 0);
    g.update_fields(0.51);
    assert!(g.fields.is_empty());
    g.use_power();
    let barrel = g.fields[0].clone();
    assert_eq!(barrel.r, 3.8);
    for (z, offset) in g.enemies.iter_mut().zip([-0.05, 0.05]) {
        z.pos = barrel.pos + Vec3::X * (barrel.r + z.d.radius + offset);
    }
    g.update_fields(barrel.life + 0.01);
    assert!(g.enemies[0].hp < g.enemies[0].hp_max);
    assert_eq!(g.enemies[1].hp, g.enemies[1].hp_max);
    assert_eq!(g.fields.len(), 3);
    for shard in &g.fields {
        assert_eq!(shard.r, 1.55);
        assert!((dist(shard.pos, barrel.pos) - 2.25).abs() < 0.001);
    }
    assert!(g.fields.windows(2).all(|p| p[0].life < p[1].life));
    assert!(g
        .fields
        .iter()
        .all(|f| f.kind == "shard" && f.flight_position(0.) == Some(barrel.pos + Vec3::Y * 0.46)));
    for _ in 0..100 {
        g.update_fields(1. / 60.);
    }
    assert!(g.fields.is_empty());
    assert_eq!(
        g.events
            .iter()
            .filter(|e| e.kind == "explosion" && e.style == "shard")
            .count(),
        3
    );
}

#[test]
fn offensive_previews_show_the_field_radius_that_will_be_cast() {
    for (hero, radius) in [
        ("maracuja", 4.),
        ("geada", 3.5),
        ("bananeira", 3.),
        ("melancia", 2.5),
    ] {
        let mut g = lane(hero);
        let preview = g.power_preview();
        assert!(preview.valid, "{hero}");
        assert_eq!(preview.radius, radius, "{hero}");
        g.use_power();
        assert!(!g.fields.is_empty(), "{hero}");
        assert!(g.fields.iter().all(|f| f.r == preview.radius), "{hero}");
    }
}

#[test]
fn serena_reaches_the_edge_but_not_through_cover() {
    let mut g = lane("maracuja");
    g.enemies[0].pos = Vec3::X * (POLLEN_RADIUS - 0.1);
    g.enemies[1].pos = Vec3::X * (POLLEN_RADIUS + 0.1);
    g.enemies[2].pos = Vec3::NEG_X * 3.;
    g.world.obstacles.push(Obstacle {
        x: -2.,
        z: 0.,
        h: 3.,
        w: 0.5,
        d: 4.,
        base: 0.,
        shape: 0,
    });
    g.field("pollen", Vec3::ZERO, POLLEN_RADIUS, 4.8, "#eed478", 12., 0);
    g.update_fields(0.04);
    assert!(g.enemies[0].frozen > 0. && g.enemies[0].conditions.pollen_until > g.time);
    assert!(g.enemies[1..]
        .iter()
        .all(|z| z.slow == 0. && z.hp == z.hp_max));
    assert_eq!(g.player.shield, 0.);
}

#[test]
fn nival_needs_a_target_and_earns_only_one_shield_per_storm() {
    let mut g = lane("geada");
    g.field("hail", Vec3::NEG_Z * 5., HAIL_RADIUS, 5., "#88deff", 21., 0);
    g.update_fields(0.04);
    assert_eq!(g.player.shield, 0.);
    g.enemies[0].pos = Vec3::NEG_Z * 5.;
    g.enemies[0].slow = 1.;
    g.update_fields(0.35);
    assert_eq!((g.player.shield, g.player.ice_guard), (42., 3.));
    g.player.shield = 2.;
    g.enemies[1].pos = Vec3::NEG_Z * 4.;
    g.update_fields(0.35);
    assert_eq!(g.player.shield, 2.);
}

#[test]
fn fresh_freeze_rewards_nival_without_shortening_an_earlier_chill() {
    let mut g = lane("geada");
    let pos = Vec3::NEG_Z * 5.;
    g.enemies[0].pos = pos;
    g.enemies[0].slow = 2.4;
    let prior = g.time + 2.4;
    g.enemies[0].conditions.ice_until = prior;
    g.field("hail", pos, HAIL_RADIUS, 5., "#88deff", 21., 0);
    g.update_fields(0.04);
    assert!(g.enemies[0].frozen > 0.);
    assert_eq!(g.enemies[0].conditions.ice_until, prior);
    assert_eq!(g.enemies[0].slow, 2.4);
    assert_eq!(g.player.shield, 42.);
}

#[test]
fn mortar_finishes_airborne_fruit_only_and_new_walls_intercept_it() {
    let mut g = lane("melancia");
    g.use_power();
    assert_eq!(g.fields.len(), 6);
    let at = g.fields[0].pos;
    assert_eq!(g.fields[5].pos, at);
    g.player.hp = 0.;
    for _ in 0..230 {
        g.update_fields(1. / 60.);
    }
    assert!(g.fields.is_empty());
    assert_eq!(
        g.events
            .iter()
            .filter(|e| e.kind == "explosion" && e.style == "mortar")
            .count(),
        1
    );
    let mut g = lane("melancia");
    g.use_power();
    g.world.obstacles.push(Obstacle {
        x: 0.,
        z: -4.,
        h: 12.,
        w: 15.,
        d: 0.5,
        base: 0.,
        shape: 0,
    });
    for _ in 0..230 {
        g.update_fields(1. / 60.);
    }
    let pops: Vec<_> = g
        .events
        .iter()
        .filter(|e| e.kind == "explosion" && e.style == "mortar")
        .collect();
    assert_eq!(pops.len(), 6);
    assert!(pops.iter().all(|e| e.pos.z > -3.8));
}
