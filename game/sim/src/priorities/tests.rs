use super::*;
use crate::aid::tests::{add_bot, team_arena};
use std::collections::BTreeSet;

fn weights(p: Priorities) -> [u8; 5] {
    [p.assist, p.cover, p.push, p.defend, p.flank]
}

#[test]
fn all_characters_have_individual_valid_preferences() {
    let db = data();
    let mut unique = BTreeSet::new();
    for h in db.plants.iter().chain(&db.fighters) {
        let w = weights(Priorities::team(&h.id));
        assert_ne!(w, [0, 25, 25, 25, 25], "{}", h.id);
        assert_eq!(w.into_iter().map(u16::from).sum::<u16>(), 100, "{}", h.id);
        assert!(unique.insert(w), "perfil repetido {}", h.id);
    }
    assert_eq!(unique.len(), db.plants.len() + db.fighters.len());
    unique.clear();
    for d in &db.zombies {
        let w = weights(Priorities::horde(&d.id));
        assert_ne!(w, [0, 15, 55, 20, 10], "{}", d.id);
        assert_eq!(w.into_iter().map(u16::from).sum::<u16>(), 100, "{}", d.id);
        assert!(unique.insert(w), "perfil repetido {}", d.id);
    }
    assert_eq!(unique.len(), 25);
}

#[test]
fn medic_interrupts_cover_for_a_critical_ally_then_rejoins_the_fight() {
    let mut g = team_arena();
    let h = add_bot(&mut g, "hortela", true, Vec3::ZERO);
    let mate = add_bot(&mut g, "bambu", true, Vec3::Z * 6.);
    let enemy = Vec3::Z * 13.;
    g.bot_mut(mate).awareness.has_visual = true;
    assert_eq!(
        g.choose_focus(h, Some(enemy), true),
        (Focus::Screen, Some(mate))
    );
    g.bot_mut(h).focus = Focus::Screen;
    g.bot_mut(h).focus_until = g.time + 1.;
    g.bot_mut(mate).hp = 18.;
    g.bot_mut(mate).damage_at = g.time;
    assert_eq!(
        g.choose_focus(h, Some(enemy), true),
        (Focus::Aid, Some(mate))
    );
    // Cover must override a distant good intention if line of sight is lost.
    g.world.obstacles.push(Obstacle {
        x: 0.,
        z: 3.,
        w: 5.,
        d: 0.4,
        h: 4.,
        base: 0.,
        shape: 0,
    });
    assert_eq!(g.choose_focus(h, Some(enemy), true).1, None);
    g.world.obstacles.clear();
    for _ in 0..48 {
        g.step(1. / 60., &Input::default());
    }
    assert!(g.bot(mate).hp > 18.);
    g.bot_mut(mate).hp = g.bot(mate).hp_max;
    g.bot_mut(mate).damage_at = -100.;
    g.bot_mut(mate).awareness = Awareness::default();
    assert_ne!(g.choose_focus(h, Some(enemy), true).0, Focus::Aid);
    g.bot_mut(mate).hp = 15.;
    assert_ne!(g.choose_focus(h, Some(Vec3::Z * 2.), true).0, Focus::Aid);
}

#[test]
fn a_shield_is_delivered_while_changing_the_route() {
    let mut g = team_arena();
    let a = add_bot(&mut g, "apicultor", false, Vec3::ZERO);
    let mate = add_bot(&mut g, "marujo", false, Vec3::X * 6.);
    g.bot_mut(a).tactic = Tactic::Investigate;
    g.bot_mut(a).repath = 1.6;
    g.bot_mut(a).plan = Some(-Vec3::Z * 12.);
    g.bot_mut(mate).hp = 16.;
    g.bot_mut(mate).damage_at = g.time;
    for _ in 0..60 {
        g.step(1. / 60., &Input::default());
    }
    assert!(g.bot(mate).shield > 0.);
    assert!(g
        .events
        .iter()
        .any(|e| e.id == g.bot(a).id && e.name == "heal"));
}

#[test]
fn domination_assigns_a_guard_and_a_flanker_by_ability_in_any_order() {
    let mut g = Game::new(
        Config {
            mode: "dominio".into(),
            ..Default::default()
        },
        4982,
    );
    g.allies.clear();
    for id in ["pitaya", "hortela", "coco"] {
        add_bot(&mut g, id, true, Vec3::ZERO);
    }
    for _ in 0..3 {
        for z in &g.allies {
            assert_eq!(
                g.zone_order(z),
                match z.kind.as_str() {
                    "pitaya" => 2,
                    "coco" => 0,
                    _ => 1,
                }
            );
        }
        g.allies.rotate_left(1);
    }
    g.allies.iter_mut().find(|a| a.kind == "coco").unwrap().hp = 0.;
    let mate = g.allies.iter_mut().find(|a| a.kind == "hortela").unwrap();
    mate.pos = g.mission.zones[0].pos + Vec3::X;
    assert_eq!(
        g.zone_order(g.allies.iter().find(|a| a.kind == "hortela").unwrap()),
        0
    );
}

#[test]
fn guard_assignment_keeps_melee_in_the_fight_and_replaces_a_frozen_guard() {
    let mut g = Game::new(
        Config {
            mode: "dominio".into(),
            difficulty: 0,
            ..Default::default()
        },
        4982,
    );
    g.enemies.clear();
    let home = g.mission.zones[2].pos;
    let hammer = add_bot(&mut g, "ferreiro", false, home + Vec3::X * 8.);
    let sailor = add_bot(&mut g, "marujo", false, home + Vec3::X * 10.);
    assert_eq!(g.zone_order(g.bot(hammer)), 2);
    let guard = add_bot(&mut g, "arqueiro", false, home + Vec3::X * 5.);
    assert_eq!(g.zone_order(g.bot(guard)), 2);
    assert_eq!(g.zone_order(g.bot(hammer)), 1);
    g.bot_mut(guard).frozen = 1.;
    assert_eq!(g.zone_order(g.bot(hammer)), 2);
    assert_eq!(g.zone_order(g.bot(sailor)), 0);
    g.solo_team_level = Some(1);
    assert_eq!(g.zone_order(g.bot(sailor)), 1);
    g.bot_mut(guard).pos = home;
    assert_eq!(g.zone_order(g.bot(hammer)), 1);
}

#[test]
fn a_flanker_can_help_at_home_without_abandoning_a_far_capture() {
    let mut g = Game::new(
        Config {
            mode: "dominio".into(),
            difficulty: 0,
            ..Default::default()
        },
        4982,
    );
    g.enemies.clear();
    let home = g.mission.zones[2].pos;
    for hero in ["arqueiro", "ferreiro", "marujo"] {
        add_bot(&mut g, hero, false, home + Vec3::X);
    }
    let raider = g.enemies.iter().position(|z| g.zone_order(z) == 0).unwrap();
    for level in [1, 2] {
        g.solo_team_level = Some(level);
        g.enemies[raider].pos = home + Vec3::X;
        g.mission.zones[2].owner = -1;
        g.mission.zones[2].value = -0.62;
        assert_eq!(g.zone_order(&g.enemies[raider]), 2);
        g.mission.zones[2].value = -1.;
        assert_eq!(g.zone_order(&g.enemies[raider]), 0);
        g.enemies[raider].pos = g.mission.zones[0].pos;
        g.mission.zones[2].blocked = true;
        assert_eq!(g.zone_order(&g.enemies[raider]), 0);
        g.mission.zones[2].blocked = false;
    }
}

#[test]
fn teams_can_leave_all_bases_and_do_not_fire_or_take_damage_inside() {
    for mode in ["equipes", "dominio", "escolta"] {
        for m in &data().maps {
            let mut g = Game::new(
                Config {
                    mode: mode.into(),
                    map: m.id.clone(),
                    ..Default::default()
                },
                77314,
            );
            g.mission.cart.countdown = 0.;
            for t in [Target::Ally(1), Target::Enemy(1)] {
                let ally = g.bot(t).ally;
                let hp = g.bot(t).hp;
                g.bot_mut(t).spawn_protection = 0.;
                g.bot_damage(t, 20., Vec3::ZERO, !ally);
                assert_eq!(g.bot(t).hp, hp);
            }
            let mut exits = [BTreeSet::new(), BTreeSet::new()];
            let mut left = BTreeSet::new();
            for _ in 0..45 * 5 {
                g.step(1. / 45., &Input::default());
                for z in g.allies.iter().chain(&g.enemies) {
                    if left.contains(&z.id) {
                        continue;
                    }
                    let r = g.base(z.ally).unwrap();
                    if r.inside(z.pos) {
                        assert!(z.attack == 0. && z.wind == 0.);
                    } else {
                        let dir = if (z.pos.z - r.z).abs() < r.d * 0.5 {
                            0
                        } else {
                            (z.pos.z - r.z).signum() as i8
                        };
                        exits[usize::from(z.ally)].insert(dir);
                        left.insert(z.id);
                    }
                }
                if left.len() == 7 {
                    break;
                }
            }
            assert_eq!(left.len(), 7, "{mode} {} {left:?}", m.id);
            for lanes in exits {
                assert_eq!(lanes.len(), 3, "{mode} {} {lanes:?}", m.id);
            }
        }
    }
}

#[test]
fn previa_base_rival_stops_dash_at_the_same_point_as_actual_movement() {
    for side in ["plant", "zombie"] {
        let mut g = Game::new(
            Config {
                mode: "equipes".into(),
                side: side.into(),
                plant: "dioneia".into(),
                ..Default::default()
            },
            8,
        );
        let room = g.base(false).unwrap();
        let dir = Vec3::X * room.x.signum();
        let front = room.center() - dir * (room.w * 0.5);
        g.player.pos = front - dir * 2.;
        g.player.yaw = dir.x * std::f32::consts::FRAC_PI_2;
        let forecast = g.dash_preview(0., 0.);
        if !g.undead {
            g.player.grounded = true;
            let tunnel = g.power_preview();
            assert!(tunnel.valid && dist(tunnel.center, forecast) < 0.001);
        }
        for frame in 0..10 {
            g.update_player(
                1. / 45.,
                &Input {
                    dash: frame == 0,
                    ..Default::default()
                },
            );
        }
        assert!(dist(g.player.pos, front - dir * PLAYER_RADIUS) < 0.001);
        assert!(
            dist(forecast, g.player.pos) < 0.001,
            "{side}: {forecast:?} vs {:?}",
            g.player.pos
        );
    }
}

#[test]
fn previa_base_suppresses_active_surge_pulses_but_does_not_pause_the_clock() {
    let mut g = Game::new(
        Config {
            mode: "equipes".into(),
            plant: "pimenta".into(),
            ..Default::default()
        },
        8,
    );
    g.player.surge.remaining = 4.;
    g.events.clear();
    for _ in 0..46 {
        g.tick_surge(Target::Player, 1. / 45.);
    }
    assert!(g.player.surge.remaining < 3.);
    assert!(!g.events.iter().any(|e| e.kind == "ring"));
    g.player.pos = Vec3::ZERO;
    for _ in 0..46 {
        g.tick_surge(Target::Player, 1. / 45.);
    }
    assert!(g.events.iter().any(|e| e.kind == "ring"));
}

#[test]
fn cover_fire_prefers_the_visible_enemy_firing_at_a_wounded_teammate() {
    for mode in ["equipes", "dominio", "escolta"] {
        let mut g = team_arena();
        g.mode = mode.into();
        let guard = add_bot(&mut g, "bambu", true, Vec3::ZERO);
        let mate = add_bot(&mut g, "cacau", true, Vec3::new(5., 0., 4.));
        let nearer = add_bot(&mut g, "cuspidor", false, Vec3::new(-2., 0., 8.));
        let attacker = add_bot(&mut g, "arqueiro", false, Vec3::new(5., 0., 10.));
        let foes = [nearer, attacker];
        g.bot_mut(guard).focus = Focus::Screen;
        g.bot_mut(mate).hp = 25.;
        g.bot_mut(mate).damage_at = g.time;
        g.bot_mut(attacker).angle = std::f32::consts::PI;
        g.bot_mut(attacker).wind = 0.18;
        let watch = |g: &Game| g.perceive(g.bot(guard), &foes, 25.).contact;
        assert_eq!(watch(&g), Some(attacker), "{mode}");
        g.bot_mut(attacker).angle = 0.;
        assert_eq!(watch(&g), Some(nearer));
        g.bot_mut(attacker).angle = std::f32::consts::PI;
        g.bot_mut(nearer).pos = Vec3::Z * 1.6;
        assert_eq!(watch(&g), Some(nearer));
        g.bot_mut(nearer).pos = Vec3::new(-2., 0., 8.);
        g.world.obstacles.push(Obstacle {
            x: 2.5,
            z: 5.,
            w: 1.,
            d: 0.4,
            h: 4.,
            base: 0.,
            shape: 0,
        });
        assert_eq!(watch(&g), Some(nearer));
    }
}

#[test]
fn practical_lane_avoids_a_blocked_shot_but_still_answers_a_close_threat() {
    let mut g = team_arena();
    let gun = add_bot(&mut g, "geada", false, Vec3::ZERO);
    let close = add_bot(&mut g, "cacau", true, Vec3::Z * 8.);
    let free = add_bot(&mut g, "abacaxi", true, Vec3::new(4., 0., 9.));
    let watch = |g: &Game| g.perceive(g.bot(gun), &[close, free], 20.).contact;
    assert_eq!(watch(&g), Some(close));
    add_bot(&mut g, "marujo", false, Vec3::Z * 4.);
    assert!(!g.team_engagement_lane(g.bot(gun), close));
    assert_eq!(watch(&g), Some(free));
    g.bot_mut(close).pos = Vec3::Z;
    assert_eq!(watch(&g), Some(close));
}

#[test]
fn escort_gunner_answers_an_exposed_brawler_only_inside_striking_range() {
    let mut g = team_arena();
    g.mode = "escolta".into();
    g.mission.cart.pos = Vec3::ZERO;
    let gun = add_bot(&mut g, "geada", false, Vec3::ZERO);
    let brawler = add_bot(&mut g, "vitoria", true, Vec3::Z * 3.3);
    let other = add_bot(&mut g, "abacaxi", true, Vec3::new(1.6, 0., 2.));
    g.bot_mut(other).hp = 1.;
    let watch = |g: &Game| g.perceive(g.bot(gun), &[other, brawler], 20.).contact;
    // A closer one-shot elimination still wins the tie on Normal.
    assert_eq!(watch(&g), Some(other));
    g.solo_team_level = None;
    assert_eq!(watch(&g), Some(brawler));
    g.solo_team_level = Some(1);
    g.bot_mut(other).hp = g.bot(other).hp_max;
    assert_eq!(watch(&g), Some(brawler));
    g.bot_mut(brawler).pos.z = 3.6;
    assert_eq!(watch(&g), Some(other));
    g.bot_mut(brawler).pos.z = 3.3;
    add_bot(&mut g, "marujo", false, Vec3::Z * 1.8);
    assert_eq!(watch(&g), Some(other));
}

#[test]
fn practical_lane_prioritizes_a_visible_contester_not_a_target_behind_cover() {
    for mode in ["dominio", "escolta"] {
        let mut g = team_arena();
        let point = Vec3::new(4., 0., 10.);
        g.mode = mode.into();
        g.mission.zones = vec![Zone {
            pos: point,
            ..Default::default()
        }];
        g.mission.cart.pos = point;
        let gun = add_bot(&mut g, "arqueiro", false, Vec3::ZERO);
        let nearby = add_bot(&mut g, "lirio", true, Vec3::new(-3., 0., 8.));
        let taking = add_bot(&mut g, "pitaya", true, point);
        let watch = |g: &Game| g.perceive(g.bot(gun), &[nearby, taking], 20.).contact;
        assert_eq!(watch(&g), Some(taking));
        g.bot_mut(taking).bonus_time = 2.;
        assert_eq!(watch(&g), Some(nearby));
        g.bot_mut(taking).bonus_time = 0.;
        g.world.obstacles.push(Obstacle {
            x: 2.,
            z: 5.,
            w: 1.,
            d: 0.4,
            h: 4.,
            base: 0.,
            shape: 0,
        });
        assert_eq!(watch(&g), Some(nearby));
    }
}

#[test]
fn open_shot_prefers_a_wounded_foe_but_respects_shields_and_blockers() {
    for mode in ["equipes", "escolta", "dominio"] {
        let mut g = team_arena();
        g.mode = mode.into();
        let gun = add_bot(&mut g, "mergulhador", false, Vec3::ZERO);
        let close = add_bot(&mut g, "cacau", true, Vec3::new(-2., 0., 8.));
        let weak = add_bot(&mut g, "orquidea", true, Vec3::new(3., 0., 11.));
        let watch = |g: &Game| g.perceive(g.bot(gun), &[close, weak], 26.).contact;
        assert_eq!(watch(&g), Some(close));
        g.bot_mut(weak).hp = 12.;
        assert_eq!(watch(&g), Some(weak), "{mode}");
        g.bot_mut(weak).shield = 60.;
        assert_eq!(watch(&g), Some(close));
        g.bot_mut(weak).shield = 0.;
        g.bot_mut(close).pos = Vec3::Z;
        assert_eq!(watch(&g), Some(close));
        g.bot_mut(close).pos = Vec3::new(-2., 0., 8.);
        add_bot(&mut g, "roqueiro", false, Vec3::new(1.5, 0., 5.5));
        assert_eq!(watch(&g), Some(close));
    }
}

#[test]
fn open_shot_responds_to_a_visible_healing_beam_without_hunting_idle_medics() {
    let mut g = team_arena();
    let gun = add_bot(&mut g, "mergulhador", false, Vec3::ZERO);
    let fighter = add_bot(&mut g, "cacau", true, Vec3::new(-2., 0., 8.));
    let medic = add_bot(&mut g, "hortela", true, Vec3::new(3., 0., 10.));
    let watch = |g: &Game| g.perceive(g.bot(gun), &[fighter, medic], 26.).contact;
    g.bot_mut(fighter).hp -= 20.;
    assert_eq!(watch(&g), Some(fighter));
    assert!(g.give_aid(medic, fighter));
    assert_eq!(watch(&g), Some(medic));
    g.world.obstacles.push(Obstacle {
        x: 1.5,
        z: 5.,
        w: 1.,
        d: 0.6,
        h: 3.,
        base: 0.,
        shape: 0,
    });
    assert_eq!(watch(&g), Some(fighter));
    g.world.obstacles.clear();
    g.time += 1.;
    assert_eq!(watch(&g), Some(fighter));
}

#[test]
fn an_exposed_target_beats_a_finisher_behind_a_hand_shield() {
    for (gunner, guard, flank, plants) in [
        ("bambu", "ferreiro", "marujo", true),
        ("mergulhador", "vitoria", "abacaxi", false),
    ] {
        let mut g = team_arena();
        let gun = add_bot(&mut g, gunner, plants, Vec3::ZERO);
        let cover = add_bot(&mut g, guard, !plants, Vec3::Z * 8.);
        let enemy = add_bot(&mut g, flank, !plants, Vec3::new(4., 0., 7.5));
        let watch = |g: &Game, foes: &[Target]| g.perceive(g.bot(gun), foes, 26.).contact;
        g.bot_mut(cover).angle = std::f32::consts::PI;
        g.bot_mut(cover).hp = 5.;
        let foes = [cover, enemy];
        assert_eq!(watch(&g, &foes), Some(cover));
        g.set_shield(cover, true);
        assert_eq!(watch(&g, &foes), Some(enemy), "{guard}");
        assert_eq!(watch(&g, &[cover]), Some(cover), "can still break a shield");
        g.set_shield(cover, false);
        assert_eq!(watch(&g, &foes), Some(cover));
    }
}

#[test]
fn split_fire_reaches_an_exposed_healer_only_while_a_partner_has_the_cart() {
    let mut g = team_arena();
    g.mode = "escolta".into();
    g.mission.cart.pos = Vec3::new(-1.5, 0., 8.);
    let gun = add_bot(&mut g, "mergulhador", false, Vec3::ZERO);
    let front = add_bot(&mut g, "coco", true, Vec3::new(-1.5, 0., 8.));
    let buddy = add_bot(&mut g, "marujo", false, Vec3::new(-4., 0., 5.));
    let medic = add_bot(&mut g, "hortela", true, Vec3::new(2.5, 0., 15.));
    let watch = |g: &Game| g.perceive(g.bot(gun), &[front, medic], 26.).contact;
    g.bot_mut(gun).focus = Focus::Hold;
    g.bot_mut(gun).awareness.contact = Some(front);
    g.bot_mut(front).hp -= 40.;
    for _ in 0..32 {
        g.time += 1. / 45.;
        g.tick_orchard(1. / 45.);
    }
    assert!(g.bot(front).hp > g.bot(front).hp_max - 40.);
    assert_eq!(watch(&g), Some(front), "alone");
    g.bot_mut(buddy).target = Some(front);
    g.bot_mut(buddy).awareness = Awareness {
        contact: Some(front),
        last_seen: Some(g.bot(front).pos),
        seen_at: g.time,
        has_visual: true,
        ..Default::default()
    };
    assert_eq!(watch(&g), Some(medic), "two independent shooting lanes");
    // On arrival a teammate already covers the patient. The gunner
    // can see both ends without first aiming at the guard.
    g.bot_mut(gun).awareness.contact = None;
    assert_eq!(watch(&g), Some(medic), "first sight of both ends");
    let facing = g.bot(buddy).angle;
    g.bot_mut(buddy).angle = std::f32::consts::PI;
    assert_eq!(watch(&g), Some(front), "the partner has turned away");
    g.bot_mut(buddy).angle = facing;
    g.bot_mut(gun).awareness.contact = Some(front);
    // A garden planted before the root is represented by the same caster
    // with no recipient. It must not obscure the visible root.
    let mut garden = g.orchard.mint[0].clone();
    garden.target = None;
    g.orchard.mint.insert(0, garden);
    assert_eq!(watch(&g), Some(medic), "root and garden coexist");
    g.bot_mut(gun).awareness.contact = Some(medic);
    assert_eq!(watch(&g), Some(medic), "stay on the exposed healer");
    g.bot_mut(gun).awareness.contact = Some(front);
    g.bot_mut(buddy).frozen = 0.5;
    assert_eq!(watch(&g), Some(front), "partner cannot shoot");
    g.bot_mut(buddy).frozen = 0.;
    g.bot_mut(buddy).awareness.seen_at -= 0.5;
    assert_eq!(watch(&g), Some(front), "stale sighting");
    g.bot_mut(buddy).awareness.seen_at = g.time;
    g.bot_mut(front).hp = 4.;
    assert_eq!(watch(&g), Some(front), "finish a duel in one hit");
}

#[test]
fn flanker_can_break_a_visible_healing_link_while_a_teammate_holds_the_cart() {
    let mut g = team_arena();
    g.mode = "escolta".into();
    g.mission.cart.pos = Vec3::new(-2., 0., 8.);
    let gun = add_bot(&mut g, "mergulhador", false, Vec3::ZERO);
    g.bot_mut(gun).focus = Focus::Flank;
    let front = add_bot(&mut g, "coco", true, Vec3::new(-2., 0., 8.));
    let buddy = add_bot(&mut g, "marujo", false, Vec3::new(-3., 0., 7.));
    let medic = add_bot(&mut g, "hortela", true, Vec3::new(3., 0., 10.));
    let watch = |g: &Game| g.perceive(g.bot(gun), &[front, medic], 26.).contact;
    g.bot_mut(front).hp -= 40.;
    g.bot_mut(gun).awareness.contact = Some(front);
    assert_eq!(watch(&g), Some(front));
    for _ in 0..32 {
        g.time += 1. / 45.;
        g.tick_orchard(1. / 45.);
    }
    assert!(g.bot(front).hp > g.bot(front).hp_max - 40.);
    assert_eq!(watch(&g), Some(medic));
    // The shooter can trace a root from the current target, regardless of role.
    g.bot_mut(gun).focus = Focus::Hold;
    assert_eq!(watch(&g), Some(medic));
    g.bot_mut(front).pos = Vec3::new(2.4, 0., 8.);
    assert_eq!(watch(&g), Some(front), "the tank blocks the shot");
    g.bot_mut(front).pos = g.mission.cart.pos;
    let cue = Awareness {
        contact: Some(medic),
        last_seen: Some(g.bot(medic).pos),
        seen_at: g.time,
        has_visual: true,
        ..Default::default()
    };
    g.bot_mut(buddy).target = Some(medic);
    g.bot_mut(buddy).awareness = cue;
    assert_eq!(watch(&g), Some(front));
    g.bot_mut(buddy).target = None;
    assert_eq!(watch(&g), Some(medic));
    g.bot_mut(front).hp = 4.;
    assert_eq!(watch(&g), Some(front));
    g.bot_mut(front).hp = g.bot(front).hp_max;
    g.world.obstacles.push(Obstacle {
        x: 1.5,
        z: 5.,
        w: 1.,
        d: 0.6,
        h: 3.,
        base: 0.,
        shape: 0,
    });
    assert_eq!(watch(&g), Some(front));
    g.world.obstacles.clear();
    g.time += 1.;
    assert_eq!(watch(&g), Some(front));
}

fn watch_healing_link_with_pitaya(clone_in_lane: bool) {
    let mut g = team_arena();
    g.mode = "escolta".into();
    g.mission.cart.pos = Vec3::new(-2., 0., 8.);
    let gun = add_bot(&mut g, "mergulhador", false, Vec3::ZERO);
    let front = add_bot(&mut g, "coco", true, Vec3::new(-2., 0., 8.));
    add_bot(&mut g, "marujo", false, Vec3::new(-3., 0., 7.));
    let medic = add_bot(&mut g, "hortela", true, Vec3::new(3., 0., 10.));
    g.bot_mut(front).hp -= 40.;
    g.bot_mut(gun).focus = Focus::Hold;
    g.bot_mut(gun).awareness.contact = Some(front);
    for _ in 0..32 {
        g.time += 1. / 45.;
        g.tick_orchard(1. / 45.);
    }
    let watch = |g: &Game| g.perceive(g.bot(gun), &[front, medic], 26.).contact;
    assert_eq!(watch(&g), Some(medic));
    let lane = Vec3::new(1.5, 0., 5.);
    let away = Vec3::new(3., 0., 4.);
    let pitaya = add_bot(
        &mut g,
        "pitaya",
        true,
        if clone_in_lane { lane } else { away },
    );
    assert!(g.artifacts_bot(pitaya));
    g.bot_mut(pitaya).pos = if clone_in_lane { away } else { lane };
    assert!(g.bot(pitaya).hidden());
    assert_eq!(watch(&g), Some(if clone_in_lane { front } else { medic }));
}

#[test]
fn healing_link_ignores_the_hidden_pitaya() {
    watch_healing_link_with_pitaya(false);
}

#[test]
fn healing_link_is_screened_by_a_hostile_clone() {
    watch_healing_link_with_pitaya(true);
}

#[test]
fn a_lone_gunner_regroups_with_a_visible_partner_under_fire_before_patrolling() {
    let mut g = team_arena();
    let gun = add_bot(&mut g, "abacaxi", true, Vec3::ZERO);
    let mate = add_bot(&mut g, "coco", true, Vec3::Z * 15.);
    let route = g.team_route(g.bot(gun), Focus::Advance);
    assert!((4.5..9.).contains(&dist(route, g.target_pos(mate))));
    g.bot_mut(mate).damage_at = g.time;
    assert_eq!(
        g.choose_focus(gun, None, false),
        (Focus::Screen, Some(mate))
    );
    let angle = g.screen_ally(g.bot(gun), mate, None).unwrap();
    assert!((4.2..9.).contains(&dist(angle, g.target_pos(mate))));
    assert!(dist(angle, g.target_pos(gun)) < 17.);
    let threat = Vec3::new(8., 0., 13.);
    let flank = g.screen_ally(g.bot(gun), mate, Some(threat)).unwrap();
    assert!(dist(flank, threat) <= g.bot(gun).d.range);
    assert!(dist(flank, g.target_pos(mate)) < 9.);
    g.time += 2.;
    assert_ne!(g.choose_focus(gun, None, false).1, Some(mate));
}

#[test]
fn guard_steps_around_a_blocked_angle_without_losing_weapon_reach() {
    let mut g = team_arena();
    let guard = add_bot(&mut g, "milho", true, Vec3::X * 6.);
    let mate = add_bot(&mut g, "coco", true, Vec3::ZERO);
    let threat = Vec3::Z * 12.;
    g.bot_mut(guard).d.range = 14.;
    g.world.obstacles.push(Obstacle {
        x: 3.,
        z: 6.,
        w: 1.,
        d: 0.4,
        h: 4.,
        base: 0.,
        shape: 0,
    });
    let z = g.bot(guard);
    assert_eq!(g.screen_ally(z, mate, None), None);
    let angle = g.screen_ally(z, mate, Some(threat)).unwrap();
    assert!(dist(angle, threat) <= z.d.range);
    assert!(dist(angle, g.target_pos(mate)) >= 4.);
    assert!(visible_segment(
        &g.world.obstacles,
        angle + Vec3::Y * 1.35,
        threat + Vec3::Y * 1.22,
        0.05,
    ));
}

#[test]
fn contact_guards_protect_an_exposed_ally_but_finish_a_close_swing() {
    for id in ["marujo", "ferreiro"] {
        let mut game = team_arena();
        let hero = add_bot(&mut game, id, false, Vec3::ZERO);
        game.bot_mut(hero).d.range = melee(id).unwrap().reach;
        let mate = add_bot(&mut game, "apicultor", false, Vec3::new(4., 0., 2.));
        game.bot_mut(mate).hp = 27.;
        game.bot_mut(mate).damage_at = game.time;
        let target = Vec3::Z * 12.;
        assert_eq!(
            game.choose_focus(hero, Some(target), false),
            (Focus::Screen, Some(mate)),
            "{id}"
        );
        assert_eq!(
            game.choose_focus(hero, Some(Vec3::Z * 2.), false),
            (Focus::Advance, None),
            "{id}"
        );
        game.bot_mut(mate).hp = 0.;
        assert_ne!(game.choose_focus(hero, Some(target), false).1, Some(mate));
    }
}

#[test]
fn close_gunners_use_their_lane_instead_of_closing_to_melee() {
    for id in ["cacau", "abacaxi", "cuspidor", "milho"] {
        let mut game = team_arena();
        let hero = add_bot(&mut game, id, id != "cuspidor", Vec3::ZERO);
        game.bot_mut(hero).focus_until = game.time + 1.;
        let near = game.bot(hero).d.range * 0.54;
        assert_eq!(
            game.choose_focus(hero, Some(Vec3::Z * near), true).0,
            Focus::Hold,
            "{id}"
        );
        let beyond = game.bot(hero).d.range * 1.1;
        assert_ne!(
            game.choose_focus(hero, Some(Vec3::Z * beyond), false).0,
            Focus::Hold,
            "{id}"
        );
    }
}

#[test]
fn only_one_recent_visible_partner_draws_another_gunner_to_the_same_target() {
    let mut g = team_arena();
    g.solo_team_level = Some(2);
    g.player.pos = Vec3::Z * 12.;
    g.player.spawn_protection = 0.;
    let gun = add_bot(&mut g, "arqueiro", false, Vec3::ZERO);
    let wing = add_bot(&mut g, "geada", false, Vec3::X * 6.);
    let third = add_bot(&mut g, "apicultor", false, -Vec3::X * 5.);
    let opportunity = |game: &Game| game.shot_opportunity(game.bot(gun), Target::Player, 12.);
    let base = opportunity(&g);
    let sight = Awareness {
        contact: Some(Target::Player),
        last_seen: Some(g.player.pos),
        seen_at: g.time,
        has_visual: true,
        ..Default::default()
    };
    g.bot_mut(wing).target = Some(Target::Player);
    g.bot_mut(wing).awareness = sight.clone();
    let pair = opportunity(&g);
    assert!(pair > base && pair - base < 7.5);
    g.bot_mut(wing).awareness.seen_at -= 0.5;
    assert_eq!(opportunity(&g), base);
    g.bot_mut(wing).awareness = sight.clone();
    g.bot_mut(wing).awareness.contact = None;
    assert_eq!(opportunity(&g), base);
    g.bot_mut(wing).awareness = sight.clone();
    g.bot_mut(third).target = Some(Target::Player);
    g.bot_mut(third).awareness = sight;
    assert_eq!(opportunity(&g), base);
    g.bot_mut(third).target = None;
    g.solo_team_level = Some(1);
    assert!(opportunity(&g) > base && opportunity(&g) < pair);
    for level in [Some(0), None] {
        g.solo_team_level = level;
        assert_eq!(opportunity(&g), base);
    }
    g.solo_team_level = Some(2);
    g.player.aid_flash_until = g.time + 1.;
    let urgent = add_bot(&mut g, "milho", true, Vec3::new(0.5, 0., 1.5));
    let choices = [Target::Player, urgent];
    assert_eq!(g.perceive(g.bot(gun), &choices, 34.).contact, Some(urgent));
    g.world.obstacles.push(Obstacle {
        x: 0.,
        z: 6.,
        w: 3.,
        d: 0.35,
        base: 0.,
        h: 4.,
        shape: 0,
    });
    assert_eq!(opportunity(&g), 0.);
    assert_eq!(g.perceive(g.bot(gun), &[Target::Player], 34.).contact, None);
}

#[test]
fn lan_cooperative_allies_assist_and_versus_squads_have_equal_finishing_priority() {
    for difficulty in 0..3 {
        for cooperative in [false, true] {
            for friendly in [false, true] {
                let host = Config { mode: "equipes".into(), difficulty, ..Default::default() };
                let guest = Config {
                    side: if cooperative { "plant" } else { "zombie" }.into(),
                    ..host.clone()
                };
                let mut g = Game::new_lan(host, guest, 19).unwrap();
                g.world.bases = None;
                g.world.obstacles.clear();
                g.player.pos = Vec3::X * 20.;
                for z in g.allies.iter_mut().chain(&mut g.enemies) {
                    z.hp = 0.;
                }
                let gun = add_bot(&mut g, if friendly { "abacaxi" } else { "cuspidor" }, friendly, Vec3::ZERO);
                let foe = add_bot(&mut g, if friendly { "cuspidor" } else { "abacaxi" }, !friendly, Vec3::Z * 7.);
                g.bot_mut(foe).hp = 5.;
                let expected = 9. + if cooperative && friendly && difficulty > 0 {
                    3.
                } else {
                    [0., 3.0, 6.5][difficulty]
                };
                assert_eq!(
                    g.shot_opportunity(g.bot(gun), foe, 7.),
                    expected,
                    "level {difficulty}, coop {cooperative}, friendly {friendly}"
                );
            }
        }
    }
}

#[test]
fn solo_gunner_changes_weapons_only_when_the_lane_is_visible() {
    for (level, distance, blocked, expected) in [
        (None, 26., false, 0),
        (Some(0), 26., false, 0),
        (Some(1), 26., false, 1),
        (Some(1), 31., false, 0),
        (Some(2), 31., false, 1),
        (Some(2), 31., true, 0),
        (Some(2), 36., false, 0),
    ] {
        let mut g = team_arena();
        g.solo_team_level = level;
        g.world.bases = None;
        g.player.pos = Vec3::Z * (distance * 0.5);
        g.player.spawn_protection = 0.;
        let bot = add_bot(&mut g, "maquinista", false, -Vec3::Z * (distance * 0.5));
        if blocked {
            g.world.obstacles.push(Obstacle {
                x: 0.,
                z: 0.,
                w: 2.,
                d: 0.25,
                base: 0.,
                h: 3.,
                shape: 0,
            });
        }
        g.bot_mut(bot).ability = 0.;
        let mut sight = g.perceive(g.bot(bot), &[Target::Player], 34.);
        sight.react_at = g.time;
        g.bot_mut(bot).awareness = sight;
        g.maybe_bot_power(bot);
        assert_eq!(g.bot(bot).form, expected, "{level:?} {distance} {blocked}");
        if expected == 1 {
            assert_eq!(g.bot(bot).d.range, 25.);
        }
    }
}
