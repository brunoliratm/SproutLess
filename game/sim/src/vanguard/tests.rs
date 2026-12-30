use super::*;

fn arena(fighter: &str) -> Game {
    let mut g = Game::new(
        Config {
            mode: "treino".into(),
            side: "zombie".into(),
            fighter: fighter.into(),
            ..Default::default()
        },
        42,
    );
    g.world.obstacles.clear();
    g.world.walkable.clear();
    g.world.bases = None;
    g.world.half = [32.; 2];
    g.allies.clear();
    g.enemies.clear();
    g.defenses.clear();
    g.fields.clear();
    g.player.pos = Vec3::ZERO;
    g.player.yaw = std::f32::consts::PI;
    g.player.pitch = 0.;
    g.player.grounded = true;
    g.player.spawn_protection = 0.;
    g.player.invulnerable = 0.;
    g.player.dash = 0.;
    g.time = 12.;
    g
}
fn enemy(g: &mut Game, p: Vec3) -> usize {
    let kind = data()
        .zombies
        .iter()
        .find(|z| !z.boss && !z.fly)
        .unwrap()
        .id
        .clone();
    let i = g.add_enemy(&kind, p);
    let z = &mut g.enemies[i];
    z.hp = 500.;
    z.hp_max = 500.;
    z.d.radius = 0.35;
    z.d.height = 1.8;
    z.spawn_protection = 0.;
    z.pos = p;
    i
}
fn wall(z: f32) -> Obstacle {
    Obstacle {
        shape: 0,
        x: 0.,
        z,
        w: 8.,
        d: 0.24,
        base: 0.,
        h: 3.,
    }
}

#[test]
fn forge_prepares_for_045_then_hits_each_target_once_and_stops_on_wall() {
    let mut g = arena("ferreiro");
    let a = enemy(&mut g, Vec3::new(-0.52, 0., 1.65));
    let b = enemy(&mut g, Vec3::new(0.52, 0., 1.75));
    g.world.obstacles.push(wall(4.86));
    let p = g.vanguard_preview();
    assert!(p.valid && p.center.z < 4.86);
    g.vanguard_cast(&p);
    g.tick_forge(0.44);
    assert_eq!(g.player.pos, Vec3::ZERO);
    assert_eq!(g.vanguard.rushes[0].phase, ForgePhase::Prepare);
    g.tick_forge(0.01);
    assert_eq!(g.vanguard.rushes[0].phase, ForgePhase::Advance);
    g.tick_forge(0.13);
    let (hp_a, hp_b) = (g.enemies[a].hp, g.enemies[b].hp);
    assert!(hp_a < 500. && hp_b < 500.);
    assert_eq!(g.vanguard.rushes[0].hits.len(), 2);
    g.tick_forge(0.16);
    assert_eq!((g.enemies[a].hp, g.enemies[b].hp), (hp_a, hp_b));
    g.tick_forge(0.10);
    assert!(g.player.pos.z < 4.86 && g.player.pos.z > 3.9);
    assert_eq!(g.vanguard.rushes[0].phase, ForgePhase::Recover);
    assert!(g.vanguard.rushes[0].wall);
    assert_eq!(g.player.invulnerable, 0.);
    assert!(g.vanguard_locked(0));
    g.tick_forge(0.36);
    assert!(!g.vanguard_locked(0));
}

#[test]
fn forge_manual_brake_keeps_position_and_has_a_recovery() {
    let mut g = arena("ferreiro");
    g.start_forge(Target::Player, Vec3::Z);
    g.tick_forge(0.55);
    let pos = g.player.pos;
    assert!(pos.z > 1.0);
    assert_eq!(g.vanguard_repeat(), Some("Frear"));
    g.repeat_vanguard();
    assert_eq!(g.vanguard_repeat(), None);
    assert!(g.vanguard_locked(0));
    g.tick_forge(0.20);
    assert_eq!(g.player.pos, pos);
    assert!(g.vanguard_locked(0));
    g.tick_forge(0.16);
    assert!(!g.vanguard_locked(0));
}

#[test]
fn riff_solo_can_convert_its_own_speed_and_only_a_hit_accent_amplifies() {
    let mut g = arena("roqueiro");
    g.player.hp = g.player.hp_max - 70.;
    let hp = g.player.hp;
    g.start_rhythm(Target::Player);
    assert_eq!(g.player.team_boost, RALLY_TIME);
    assert_eq!(g.vanguard.rhythms[0].recipients, vec![0]);
    g.vanguard_chord(Target::Player, true, false);
    assert!(!g.vanguard.rhythms[0].charged);
    g.vanguard_chord(Target::Player, true, true);
    assert!(g.vanguard.rhythms[0].charged);
    assert_eq!(g.vanguard_repeat(), Some("Curar"));
    g.repeat_vanguard();
    assert!((g.player.hp - hp - 44.).abs() < 0.02);
    assert_eq!(g.player.team_boost, 0.);
    assert!(g.vanguard.rhythms.is_empty() && g.vanguard.cures[0].charged);
    g.repeat_vanguard();
    assert!((g.player.hp - hp - 44.).abs() < 0.02);
}

#[test]
fn riff_recovery_does_not_cancel_an_independent_friendly_speed_grant() {
    let mut g = arena("roqueiro");
    let i = enemy(&mut g, Vec3::Z * 2.);
    let mut friend = g.enemies.remove(i);
    friend.ally = true;
    friend.speed_up = 10.;
    friend.boost_owner = Some(93);
    g.allies.push(friend);
    g.start_rhythm(Target::Player);
    assert_eq!(g.vanguard.rhythms[0].recipients, vec![0]);
    g.end_rhythm(0);
    assert_eq!(g.allies[0].speed_up, 10.);
    assert_eq!(g.allies[0].boost_owner, Some(93));
}

#[test]
fn zito_holds_the_hive_on_an_empty_lane_and_covers_the_cart_under_fire() {
    use crate::aid::tests::{add_bot, team_arena};
    let mut g = team_arena();
    g.mode = "escolta".into();
    g.mission.cart.pos = Vec3::ZERO;
    let zito = add_bot(&mut g, "apicultor", false, Vec3::new(0., 0., -6.));
    let guard = add_bot(&mut g, "ferreiro", false, Vec3::new(0., 0., -1.9));
    assert!(g.on_objective(guard));
    assert!(!g.bot_hive(zito));
    assert!(g.vanguard.hives.is_empty());

    g.bot_mut(guard).damage_at = g.time - 0.2;
    assert!(g.bot_hive(zito));
    assert_eq!(g.vanguard.hives[0].recipient, g.actor_id(guard));

    g.vanguard.hives.clear();
    g.bot_mut(guard).damage_at = 0.;
    add_bot(&mut g, "abacaxi", true, Vec3::new(2., 0., 3.));
    g.bot_mut(zito).angle = 0.;
    assert!(g.bot_hive(zito));
    assert_eq!(g.vanguard.hives[0].recipient, g.actor_id(guard));
}

#[test]
fn zito_solo_filters_heavy_damage_and_consumes_exactly_one_light_shot() {
    let mut g = arena("apicultor");
    let i = enemy(&mut g, Vec3::Z * 6.);
    let attacker = g.enemies[i].id;
    let from = g.enemies[i].center();
    assert_eq!(g.hive_aim(), Target::Player);
    g.attach_hive(Target::Player, Target::Player);
    assert!(!g.vanguard_intercept(Target::Player, Some(attacker), from, false));
    assert_eq!(g.vanguard.hives.len(), 1);
    assert!(g.vanguard_intercept(Target::Player, Some(attacker), from, true));
    assert!(g.vanguard.hives.is_empty());
    assert!(!g.vanguard_intercept(Target::Player, Some(attacker), from, true));
    for _ in 0..40 {
        g.tick_hives(1. / 60.);
    }
    let hp = g.enemies[i].hp;
    assert!(hp < 500.);
    for _ in 0..45 {
        g.tick_hives(1. / 60.);
    }
    assert_eq!(g.enemies[i].hp, hp);
    assert!(g.vanguard.swarms.is_empty());
}

#[test]
fn bees_abandon_a_shooter_who_breaks_line_of_sight() {
    let mut g = arena("apicultor");
    let i = enemy(&mut g, Vec3::Z * 7.);
    let id = g.enemies[i].id;
    let from = g.enemies[i].center();
    g.attach_hive(Target::Player, Target::Player);
    assert!(g.vanguard_intercept(Target::Player, Some(id), from, true));
    g.world.obstacles.push(wall(2.));
    g.tick_hives(0.2);
    assert!(g.vanguard.swarms[0].fade > 0.);
    for _ in 0..40 {
        g.tick_hives(1. / 60.);
    }
    assert_eq!(g.enemies[i].hp, 500.);
    assert!(g.vanguard.swarms.is_empty());
}

#[test]
fn wave_displaces_each_target_once_and_does_not_stun() {
    let mut g = arena("marujo");
    let i = enemy(&mut g, Vec3::new(0., 0., 3.0));
    g.start_wave(Target::Player, Vec3::Z);
    for _ in 0..40 {
        g.tick_waves(1. / 60.);
    }
    let hp = g.enemies[i].hp;
    assert!(hp < 500.);
    assert_eq!(g.enemies[i].frozen, 0.);
    assert_eq!(g.vanguard.waves[0].hits, vec![g.enemies[i].id]);
    for _ in 0..40 {
        g.tick_waves(1. / 60.);
    }
    assert_eq!(g.enemies[i].hp, hp);
    assert!(g.vanguard.waves.is_empty());
    assert!(g.enemies[i].impulse.moving());
    assert!(!g.enemies[i].impulse.pulling());
}

#[test]
fn column_stops_wave_damage_on_the_far_side() {
    let mut g = arena("marujo");
    let i = enemy(&mut g, Vec3::Z * 4.);
    g.world.obstacles.push(wall(2.0));
    g.start_wave(Target::Player, Vec3::Z);
    for _ in 0..80 {
        g.tick_waves(1. / 60.);
    }
    assert_eq!(g.enemies[i].hp, 500.);
    assert_eq!(g.enemies[i].impulse.remaining(), 0.);
}

#[test]
fn sludge_slows_on_contact_between_damage_ticks_and_respects_cover() {
    let mut g = arena("cuspidor");
    g.start_sludge(Target::Player, Vec3::Z);
    let s = &mut g.vanguard.sludges[0];
    s.sliding = false;
    s.tick = 0.18;
    let crossing = enemy(&mut g, Vec3::X * 0.95);
    let jumping = enemy(&mut g, Vec3::Y * 0.9);
    let covered = enemy(&mut g, Vec3::Z * 0.95);
    g.world.obstacles.push(wall(0.5));
    g.tick_sludge(0.01);
    assert_eq!(g.enemies[crossing].slow, 0.65);
    assert_eq!(g.enemies[crossing].hp, 500.);
    assert_eq!(g.player.slow, 0.);
    assert_eq!(g.enemies[jumping].slow, 0.);
    assert_eq!(g.enemies[covered].slow, 0.);
    g.tick_sludge(0.18);
    let hp = g.enemies[crossing].hp;
    assert!(hp < 500.);
    g.tick_sludge(0.1);
    assert_eq!(g.enemies[crossing].hp, hp);
    assert_eq!(g.enemies[covered].hp, 500.);
}

#[test]
fn gosmo_slides_lays_a_single_pool_and_recovers_only_the_remaining_volume() {
    let mut g = arena("cuspidor");
    g.player.hp = g.player.hp_max - 100.;
    let hp = g.player.hp;
    let p = g.vanguard_preview();
    assert!(p.valid);
    g.vanguard_cast(&p);
    assert!(g.vanguard_locked(0));
    for _ in 0..30 {
        g.tick_sludge(1. / 60.);
    }
    assert!(!g.vanguard_locked(0));
    assert!(g.player.pos.z > 4.0);
    assert_eq!(g.vanguard.sludges.len(), 1);
    assert!(g.vanguard.sludges[0].points.len() > 3);
    // Return to the original lobe after the simulated slide.
    g.player.pos = g.vanguard.sludges[0].points[0];
    let estimate = SLUDGE_HEAL * g.vanguard.sludges[0].fraction();
    assert_eq!(g.vanguard_repeat(), Some("Beber"));
    g.repeat_vanguard();
    assert!((g.player.hp - hp - estimate).abs() < 0.02);
    assert!(g.vanguard.sludges.is_empty());
    assert_eq!(g.vanguard.drinks.len(), 1);
    g.repeat_vanguard();
    assert!((g.player.hp - hp - estimate).abs() < 0.02);
}

#[test]
fn lan_swap_roundtrip_keeps_casters_recipients_and_victims() {
    let mut g = arena("ferreiro");
    g.start_forge(Target::Player, Vec3::Z);
    g.vanguard.rushes[0].hits = vec![7, 91];
    g.vanguard.rhythms.push(Rhythm {
        owner: 7,
        friendly: false,
        age: 1.,
        beat: 2,
        charged: false,
        recipients: vec![7, 0],
    });
    g.vanguard.hives.push(Hive {
        owner: 91,
        friendly: true,
        recipient: 0,
        age: 0.5,
    });
    g.vanguard.swarms.push(Swarm {
        owner: 0,
        friendly: true,
        target: Some(7),
        origin: Vec3::ZERO,
        pos: Vec3::Z,
        age: 0.5,
        fade: 0.,
    });
    let mut v = g.vanguard.clone();
    assert!(v.valid());
    let original = serde_json::to_vec(&v).unwrap();
    v.swap(7, true);
    assert_eq!(v.rushes[0].owner, 7);
    assert_eq!(v.rushes[0].hits, vec![0, 91]);
    assert!(!v.rushes[0].friendly);
    assert_eq!(v.rhythms[0].owner, 0);
    assert_eq!(v.rhythms[0].recipients, vec![0, 7]);
    assert_eq!(v.hives[0].recipient, 7);
    assert_eq!(v.swarms[0].target, Some(0));
    v.swap(7, true);
    assert_eq!(serde_json::to_vec(&v).unwrap(), original);
    v.rushes[0].direction = Vec3::splat(f32::NAN);
    assert!(!v.valid());
}

fn fighter_ally(g: &mut Game, id: &str, pos: Vec3) -> Target {
    let hero = data().fighters.iter().find(|h| h.id == id).unwrap();
    let mut z = g.squad_member(hero, true, 0);
    z.pos = pos;
    z.hp = z.hp_max - 42.;
    z.spawn_protection = 0.;
    z.ability = 0.;
    g.allies.push(z);
    Target::Ally(g.allies.len() - 1)
}

#[test]
fn doctor_darts_heal_allies_and_damage_enemies() {
    let mut g = arena("medico");
    let ally = fighter_ally(&mut g, "cartografo", Vec3::Z * 4.);
    let foe = enemy(&mut g, Vec3::Z * 8.);
    let ally_hp = g.target_health(ally).0;
    assert_eq!(g.aiding(), Some("Curar aliado"));
    g.shoot();
    assert_eq!(g.target_health(ally).0, ally_hp + 12.);
    assert_eq!(g.enemies[foe].hp, 500.);
    g.bot_mut(ally).pos = Vec3::X * 6.;
    g.player.next_shot = 0.;
    g.player.ammo = g.player.clip;
    g.shoot();
    assert!(g.enemies[foe].hp < 500.);
}

#[test]
fn doctor_field_follows_its_caster_and_heals_both_sides_of_the_team_pair() {
    let mut g = arena("medico");
    let ally = fighter_ally(&mut g, "cartografo", Vec3::Z * 2.);
    g.player.hp = g.player.hp_max - 54.;
    let initial = g.player.hp;
    let ally_hp = g.target_health(ally).0;
    let hostile = enemy(&mut g, Vec3::Z * 3.);
    g.use_power();
    assert_eq!(g.fields[0].kind, "plantao");
    g.update_fields(0.01);
    assert_eq!(g.player.hp, initial + 18.);
    assert_eq!(g.target_health(ally).0, ally_hp + 18.);
    g.player.pos.x = 0.75;
    g.update_fields(1.);
    assert_eq!(g.fields[0].pos.x, 0.75);
    assert_eq!(g.player.hp, initial + 36.);
    assert_eq!(g.enemies[hostile].hp, 500.);
}

#[test]
fn support_bots_cast_healing_or_beacons_for_themselves_and_their_allies() {
    for id in ["medico", "cartografo"] {
        let mut g = arena("ninja");
        let actor = fighter_ally(&mut g, id, Vec3::Z * 2.);
        g.player.hp = g.player.hp_max - 42.;
        g.player.since_damage = 0.;
        let own_hp = g.target_health(actor).0;
        let ally_hp = g.player.hp;
        let now = g.time;
        g.bot_mut(actor).damage_at = now;
        let foe = enemy(&mut g, Vec3::Z * 4.);
        g.maybe_bot_power(actor);
        assert_eq!(g.fields.len(), 1, "{id}");
        g.update_bot_fields(0.01);
        if id == "medico" {
            assert_eq!(g.target_health(actor).0, own_hp + 18.);
            assert_eq!(g.player.hp, ally_hp + 18.);
        } else {
            assert_eq!(g.bot(actor).shield, 32.);
            assert_eq!(g.player.shield, 32.);
            assert!(g.enemies[foe].marked > 0.);
        }
        assert_eq!(g.enemies[foe].hp, 500.);
    }
}

#[test]
fn ninja_dash_uses_the_preview_stops_on_walls_and_hits_only_once() {
    let mut g = arena("ninja");
    assert_eq!(melee("ninja").unwrap().reach, 3.);
    let near = enemy(&mut g, Vec3::Z * 1.5);
    let far = enemy(&mut g, Vec3::Z * 6.);
    g.world.obstacles.push(wall(4.7));
    let p = g.vanguard_preview();
    assert!(p.valid && p.center.z < 4.7);
    g.vanguard_cast(&p);
    assert_eq!(g.vanguard_action(0).unwrap().0, "ninja_prepare");
    g.tick_forge(NINJA_PREPARE);
    assert_eq!(g.vanguard_action(0).unwrap().0, "ninja_rush");
    g.tick_forge(0.15);
    let hp = g.enemies[near].hp;
    assert!(hp < 500.);
    g.tick_forge(0.16);
    assert_eq!(g.enemies[near].hp, hp);
    assert_eq!(g.enemies[far].hp, 500.);
    assert!(g.player.pos.distance(p.center) < 0.10);
    assert!(g.player.pos.z < 4.7);
    g.tick_forge(NINJA_RECOVER + 0.06);
    assert!(!g.vanguard_locked(0));
}
