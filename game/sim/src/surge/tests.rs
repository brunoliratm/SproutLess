use super::*;
use crate::aid::tests::{add_bot, team_arena};

#[test]
fn surge_medic_reassesses_the_two_largest_wounds_every_second() {
    let mut g = team_arena();
    let medic = add_bot(&mut g, "medico", false, Vec3::ZERO);
    let first = add_bot(&mut g, "marujo", false, Vec3::Z * 5.);
    let second = add_bot(&mut g, "ferreiro", false, Vec3::X * 2.);
    let outside = add_bot(&mut g, "arqueiro", false, Vec3::X * 10.);
    for (target, lost) in [(medic, 26.), (first, 48.), (second, 37.), (outside, 60.)] {
        g.bot_mut(target).hp -= lost;
    }
    let missing = |g: &Game, target| g.bot(target).hp_max - g.bot(target).hp;
    g.bot_mut(medic).surge.charge = 100.;
    g.start_surge(medic);
    assert_eq!(missing(&g, first), 30.);
    assert_eq!(missing(&g, second), 19.);
    assert_eq!(missing(&g, medic), 26.);
    g.tick_surge(medic, 1.);
    assert_eq!(missing(&g, first), 12.);
    assert_eq!(missing(&g, second), 19.);
    assert_eq!(missing(&g, medic), 8.);
    assert_eq!(missing(&g, outside), 60.);
    assert_eq!(g.bot(medic).surge.charge, 0.);
}

#[test]
fn support_surges_mark_only_the_visible_recipient_instead_of_firing_lightning() {
    for (plant, heroes) in [
        (true, ["maracuja", "hortela", "lavanda", "vitoria"]),
        (false, ["medico", "cartografo", "apicultor", "roqueiro"]),
    ] {
        for id in heroes {
            let mut g = team_arena();
            let caster = add_bot(&mut g, id, plant, Vec3::ZERO);
            let friend = add_bot(
                &mut g,
                if plant { "milho" } else { "marujo" },
                plant,
                Vec3::Z * 4.,
            );
            g.bot_mut(friend).hp -= 40.;
            g.surge_pulse(caster, id, surge(id).radius);
            assert!(
                g.bot(friend).hp > g.bot(friend).hp_max - 40. || g.bot(friend).shield > 0.,
                "{id}"
            );
            assert!(!g.events.iter().any(|e| e.style == "spark"), "{id}");
            let pulses: Vec<_> = g
                .events
                .iter()
                .filter(|e| e.kind == "support_pulse")
                .collect();
            assert_eq!(pulses.len(), 1, "{id}");
            assert_eq!(pulses[0].actor, Some(g.bot(caster).id));
            assert_eq!(pulses[0].pos, g.target_body(friend));
            assert_eq!(pulses[0].style, id);
        }
    }
}

#[test]
fn surge_orchid_strikes_only_the_two_nearest_exposed_rivals() {
    let mut g = team_arena();
    let orchid = add_bot(&mut g, "orquidea", true, Vec3::ZERO);
    let far = add_bot(&mut g, "marujo", false, Vec3::X * 8.);
    let near = add_bot(&mut g, "marujo", false, Vec3::X * 3.);
    let protected = add_bot(&mut g, "marujo", false, Vec3::X);
    let middle = add_bot(&mut g, "marujo", false, Vec3::X * 6.);
    g.bot_mut(protected).spawn_protection = 2.;
    g.bot_mut(orchid).surge.charge = 100.;
    g.start_surge(orchid);
    assert_eq!(g.events.iter().filter(|e| e.style == "spark").count(), 2);
    for (target, damage) in [(near, 19.), (middle, 19.), (far, 0.), (protected, 0.)] {
        assert_eq!(g.bot(target).hp, g.bot(target).hp_max - damage);
    }
}

fn arena() -> Game {
    let mut g = team_arena();
    // Use symmetric teams to measure base damage without the solo AI modifier.
    g.party_bots = true;
    g
}

fn wall(z: f32) -> Obstacle {
    Obstacle {
        shape: 0,
        x: 0.,
        z,
        w: 4.,
        d: 0.25,
        base: 0.,
        h: 3.,
    }
}

#[test]
fn surge_thorns_follow_the_shot_every_three_rounds_and_end_with_the_surge() {
    let mut g = arena();
    g.player.pos = Vec3::ZERO;
    g.player.yaw = 0.;
    g.player.pitch = 0.22;
    g.player.surge.charge = 100.;
    g.player_surge();
    g.world.obstacles.push(wall(-2.));
    for expected in [2, 0, 0, 2] {
        g.events.clear();
        g.shoot();
        g.player_surge();
        let thorns: Vec<_> = g
            .events
            .iter()
            .filter(|e| e.style == "crown_thorn")
            .collect();
        assert_eq!(thorns.len(), expected);
        for e in thorns {
            assert!(e.b.y > e.a.y + 0.2 && e.b.z > -2.01 && !e.missed);
            assert_eq!(e.actor, Some(0));
        }
    }
    g.tick_surge(Target::Player, 7.);
    g.events.clear();
    for _ in 0..3 {
        g.shoot();
    }
    assert!(!g.events.iter().any(|e| e.style == "crown_thorn"));
}

#[test]
fn surge_shell_returns_front_damage_once_per_volley_and_respects_cover() {
    let mut g = arena();
    let shell = add_bot(&mut g, "cacau", true, Vec3::ZERO);
    let front = add_bot(&mut g, "marujo", false, Vec3::Z * 4.);
    let back = add_bot(&mut g, "bomba", false, Vec3::NEG_Z * 4.);
    g.bot_mut(shell).form = 1;
    g.bot_mut(shell).surge.charge = 100.;
    g.start_surge(shell);
    let hp = g.bot(front).hp;
    let origin = g.target_body(front);
    g.bot_damage(shell, 25., g.target_body(back), false);
    g.bot_mut(shell).shield = 20.;
    g.bot_damage(shell, 20., origin, false);
    assert!(!g.events.iter().any(|e| e.style == "shell_return"));
    g.bot_mut(shell).shield = 0.;
    g.bot_damage(shell, 40., origin, false);
    g.bot_damage(shell, 10., origin, false);
    assert!((hp - g.bot(front).hp - 14.).abs() < 0.001);
    g.tick_surge(shell, 0.2);
    g.world.obstacles.push(wall(2.));
    g.bot_damage(shell, 10., origin, false);
    assert!((hp - g.bot(front).hp - 14.).abs() < 0.001);
    g.tick_surge(shell, 0.2);
    g.world.obstacles.clear();
    g.bot_damage(shell, 70., origin, false);
    assert!((hp - g.bot(front).hp - 32.).abs() < 0.001);
}

#[test]
fn surge_shell_responds_to_the_blast_point_not_the_current_shooter_position() {
    let mut g = arena();
    add_bot(&mut g, "cacau", true, Vec3::ZERO);
    let mut enemy = g.allies.pop().unwrap();
    enemy.ally = false;
    enemy.form = 1;
    enemy.angle = 0.;
    enemy.surge.remaining = 7.;
    g.enemies.push(enemy);
    g.player.pos = Vec3::Z * 4.;
    g.blast(-Vec3::Z, 2., 30., "#fff", "blast", None);
    assert!(!g.events.iter().any(|e| e.style == "shell_return"));
    g.player.pos = -Vec3::Z * 4.;
    g.blast(Vec3::Z, 2., 30., "#fff", "blast", None);
    assert!(g
        .events
        .iter()
        .any(|e| e.style == "shell_return" && e.b.z > 0.));
}

#[test]
fn surge_barrel_shards_are_radial_and_cannot_hit_twice_or_through_a_wall() {
    let mut g = arena();
    let owner = add_bot(&mut g, "bomba", false, Vec3::X * 3.);
    let direct = add_bot(&mut g, "abacaxi", true, Vec3::ZERO);
    let near = add_bot(&mut g, "bambu", true, Vec3::Z * 3.);
    let behind = add_bot(&mut g, "milho", true, -Vec3::Z * 3.);
    g.world.obstacles.push(wall(-1.5));
    g.keg_splinters(owner, Vec3::Y * 0.9);
    assert_eq!(
        g.events
            .iter()
            .filter(|e| e.style == "keg_splinter")
            .count(),
        8
    );
    for (target, lost) in [(direct, 10.), (near, 10.), (behind, 0.), (owner, 0.)] {
        assert_eq!(g.bot(target).hp_max - g.bot(target).hp, lost);
    }
}

#[test]
fn surge_steam_pulses_once_each_second_only_on_exposed_rivals_in_range() {
    let mut g = arena();
    let caster = add_bot(&mut g, "maquinista", false, Vec3::ZERO);
    let open = add_bot(&mut g, "bambu", true, Vec3::Z * 3.95);
    let far = add_bot(&mut g, "abacaxi", true, Vec3::X * 4.1);
    let hidden = add_bot(&mut g, "milho", true, -Vec3::Z * 3.);
    g.world.obstacles.push(wall(-1.5));
    g.bot_mut(caster).surge.charge = 100.;
    g.start_surge(caster);
    assert_eq!(g.bot(open).slow, 0.48);
    assert_eq!(g.bot(hidden).slow, 0.);
    assert_eq!(g.bot(far).slow, 0.);
    for _ in 0..420 {
        g.tick_surge(caster, 1. / 60.);
    }
    assert_eq!(
        g.events.iter().filter(|e| e.style == "boiler_vent").count(),
        7
    );
    assert_eq!(g.bot(open).hp_max - g.bot(open).hp, 56.);
    assert_eq!(g.bot(hidden).hp_max, g.bot(hidden).hp);
    assert_eq!(g.bot(far).hp_max, g.bot(far).hp);
}

#[test]
fn surge_shadow_cut_reaches_beyond_the_blades_but_respects_walls_and_facing() {
    let mut g = arena();
    let actor = add_bot(&mut g, "ninja", false, Vec3::ZERO);
    let front = add_bot(&mut g, "abacaxi", true, Vec3::Z * 4.15);
    let flank = add_bot(&mut g, "bambu", true, Vec3::X * 3.85);
    let m = melee("ninja").unwrap();
    g.bot_melee(actor, m);
    assert_eq!(g.bot(front).hp, g.bot(front).hp_max);
    g.bot_mut(actor).surge.charge = 100.;
    g.start_surge(actor);
    g.bot_melee(actor, m);
    g.world.obstacles.push(wall(2.));
    g.bot_melee(actor, m);
    assert_eq!(
        g.events.iter().filter(|e| e.name == "shadow_cut").count(),
        2
    );
    assert_eq!(g.bot(front).hp_max - g.bot(front).hp, 10.);
    assert_eq!(g.bot(flank).hp_max, g.bot(flank).hp);
}
