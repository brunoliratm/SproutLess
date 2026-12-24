use super::*;

fn arena(kind: &str, guest_hero: &str) -> (Game, usize) {
    let mut g = Game::new_lan(
        Config::default(),
        Config {
            plant: guest_hero.into(),
            ..Config::default()
        },
        52,
    )
    .unwrap();
    g.world.obstacles.clear();
    g.defenses.clear();
    g.fields.clear();
    g.enemies.clear();
    g.time = 15.;
    g.core.pos = Vec3::X * 18.;
    g.player.pos = Vec3::NEG_Z * 15.;
    g.player.spawn_protection = 0.;
    g.allies[0].pos = Vec3::Z * 2.;
    g.allies[0].spawn_protection = 0.;
    let i = g.add_enemy(kind, Vec3::ZERO);
    g.enemies[i].angle = 0.;
    (g, i)
}

#[test]
fn nearby_guest_is_recognised_and_lost_when_concealed() {
    let (mut g, i) = arena("bruto", "pitaya");
    g.choose_horde_plan(i);
    assert_eq!(g.enemies[i].awareness.contact, Some(Target::Ally(0)));
    g.time = g.enemies[i].awareness.react_at + 0.001;
    g.choose_horde_plan(i);
    assert_eq!(g.target_of(i), Some(Target::Ally(0)));

    g.allies[0].bonus_time = 3.;
    assert!(g.allies[0].hidden());
    assert_eq!(g.target_of(i), Some(Target::Core));
    g.choose_horde_plan(i);
    assert!(!g.enemies[i].awareness.has_visual);
}

#[test]
fn horde_melee_can_hurt_the_guest_directly() {
    let (mut g, i) = arena("bruto", "abacaxi");
    g.allies[0].pos = Vec3::Z;
    let hp = g.allies[0].hp;
    let host_hp = g.player.hp;
    g.start_attack(i, Target::Ally(0));
    g.finish_attack(i);
    assert!(g.allies[0].hp < hp);
    assert_eq!(g.player.hp, host_hp);
}

#[test]
fn committed_boss_strike_can_hit_both_humans() {
    let (mut g, i) = arena("sucata", "abacaxi");
    g.player.pos = Vec3::X * 1.5;
    let host_hp = g.player.hp;
    let guest_hp = g.allies[0].hp;
    assert!(g.try_boss_melee(i, Target::Ally(0)));
    assert_eq!(g.enemies[i].target, Some(Target::Ally(0)));
    assert!(g.in_close_strike(&g.enemies[i]));
    assert!(g.close_strike_hits(&g.enemies[i], Target::Ally(0)));
    g.finish_attack(i);
    assert!(g.player.hp < host_hp);
    assert!(g.allies[0].hp < guest_hp);
}

#[test]
fn boss_combo_follows_its_guest_target_and_aborts_if_concealed() {
    let (mut g, i) = arena("matriarca", "pitaya");
    g.allies[0].pos = Vec3::Z * 6.;
    assert!(g.try_boss_combo(i, Target::Ally(0)));
    let mark = g.enemies[i].last_aim;
    assert_eq!(g.enemies[i].target, Some(Target::Ally(0)));
    assert!(dist(mark, g.allies[0].pos) < 1.);

    // A completed first swing can only commit a follow-up against a target
    // it can still observe.
    g.enemies[i].wind = 0.;
    g.enemies[i].boss_combo.as_mut().unwrap().wait = 0.01;
    g.allies[0].bonus_time = 3.;
    g.update_boss_combo(i, false, 0.02);
    assert_eq!(g.enemies[i].combo_stage(), 3);
}
