//! Reproducible balance range. Drive the same input, trajectory, gravity,
//! magazine and field code as a match. Targets have unlimited life so a
//! damage cap at death cannot hide overkill. The target does not retaliate.
use super::*;

const DT: f32 = 1. / 60.;
fn range(hero: &'static Hero, dist: f32, head: bool, teams: bool, seed: u64) -> Game {
    let mut g = Game::new(
        Config {
            mode: "infinito".into(),
            ..Config::default()
        },
        seed,
    );
    g.world.obstacles.clear();
    // Keep the arena boundary from moving the shooter closer on the
    // first step of a long-range trial.
    g.world.half = [80., 80.];
    g.enemies.clear();
    g.events.clear();
    g.pickups.clear();
    let pos = Vec3::NEG_Z * (dist * 0.5);
    let target = g.add_enemy("marujo", pos);
    let e = &mut g.enemies[target];
    e.d.height = 1.94;
    e.d.radius = 0.55;
    e.hp_max = 10000.;
    e.hp = e.hp_max;
    g.teams = teams;
    g.hero = hero;
    g.player.pos = -pos;
    g.player.hp_max = hero.hp;
    g.player.hp = hero.hp;
    g.player.clip = hero.ammo;
    g.player.ammo = hero.ammo;
    g.player.reload_time = hero.reload;
    g.player.aim = if g.uses_zoom() { 1. } else { 0. };
    let dy = (if head { 1.64 } else { 1.05 }) - g.eye().y;
    let mut pitch = dy.atan2(dist);
    if matches!(
        hero.id.as_str(),
        "bomba" | "melancia" | "coco" | "bananeira" | "cebola" | "cuspidor"
    ) {
        let spec = projectile_spec(&hero.id);
        for _ in 0..4 {
            let t = dist / (spec.speed * pitch.cos());
            pitch = (dy + 0.5 * spec.gravity * t * (t + DT) - spec.lift * t).atan2(dist)
        }
    }
    g.player.pitch = pitch;
    g
}
#[derive(Debug, Default)]
struct Reading {
    first: f32,
    ttk: f32,
    power: f32,
    max_tick: f32,
    head: f32,
    buff: f32,
}
fn trial(hero: &'static Hero, dist: f32, teams: bool, seed: u64) -> Reading {
    let mut r = Reading {
        ttk: 9.,
        ..Default::default()
    };
    // Trigger once (including all rounds of a burst), then measure sustained
    // fire against 150 HP. Finally test the power alone, including all ticks.
    for pass in 0..5 {
        let mut g = range(hero, dist, pass == 1, teams, seed);
        if pass == 3 || pass == 4 {
            g.player.pitch = (-g.eye().y).atan2(dist);
            if hero.id == "mergulhador" {
                g.player.pitch = (-0.56f32).atan2(dist);
            }
            g.use_power();
            if hero.id == "mergulhador" && dist > 30. {
                assert_eq!(g.player.power_cd, 0.);
                break;
            }
            assert!(g.player.power_cd > 0., "{} @ {dist}", hero.id);
            r.max_tick = r.max_tick.max(g.stats.damage);
            if pass == 4 {
                if g.player.bonus_time <= 0. {
                    break;
                }
                g.player.pitch = (1.64 - g.eye().y).atan2(dist);
            }
        }
        let duration = match pass {
            2 => 540,
            3 => 595,
            _ => 310,
        };
        for n in 0..duration {
            let last = g.stats.damage;
            g.events.clear();
            g.time += DT;
            if pass == 3 {
                g.update_player(DT, &Input::default());
            } else {
                g.update_player(
                    DT,
                    &Input {
                        aim: g.uses_zoom(),
                        fire: if hero.id == "arqueiro" {
                            g.player.draw < 1. && (pass == 2 || g.stats.shots == 0)
                        } else {
                            pass == 2 || n == 0
                        },
                        ..Input::default()
                    },
                );
            }
            g.update_defenses(DT);
            g.update_shots(DT);
            g.update_fields(DT);
            g.tick_burn(0, DT);
            assert!(g.stats.damage.is_finite());
            if pass == 2 && g.stats.damage >= 149.995 {
                r.ttk = n as f32 * DT;
                break;
            }
            if pass == 3 {
                r.max_tick = r.max_tick.max(g.stats.damage - last);
            }
            if pass != 2
                && !g.player.swing.active()
                && g.player.pop_prepare <= 0.
                && g.player.draw <= 0.
                && g.player.burst == 0
                && g.bullets.is_empty()
                && g.fields.is_empty()
                && g.defenses.is_empty()
                && g.enemies[0].burn <= 0.
            {
                break;
            }
        }
        match pass {
            0 => r.first = g.stats.damage,
            1 => r.head = g.stats.damage,
            3 => r.power = g.stats.damage,
            4 => r.buff = g.stats.damage,
            _ => {}
        }
    }
    r
}
#[test]
fn silvo_fires_once_on_release_and_never_when_a_draw_is_cancelled() {
    let hero = data().fighters.iter().find(|h| h.id == "arqueiro").unwrap();
    for held in [1, 30, 360] {
        let mut g = range(hero, 8., false, true, 1924);
        let ammo = g.player.ammo;
        for _ in 0..held {
            g.update_player(DT, &Input { fire: true, ..Default::default() });
        }
        assert_eq!(g.stats.shots, 0);
        assert_eq!(g.player.ammo, ammo);
        assert!(g.player.draw > 0.);
        if held == 360 {
            assert_eq!(g.player.draw, 1.);
            g.update_player(DT, &Input { cancel_fire: true, ..Default::default() });
            g.update_player(DT, &Input::default());
            assert_eq!(g.player.draw, 0.);
            assert_eq!(g.stats.shots, 0);
            for _ in 0..120 {
                g.update_player(DT, &Input { fire: true, ..Default::default() });
            }
        }
        g.update_player(DT, &Input::default());
        assert_eq!(g.stats.shots, 1);
        assert_eq!(g.player.ammo, ammo - 1);
        assert_eq!(g.player.draw, 0.);
        for _ in 0..90 {
            g.update_player(DT, &Input::default());
        }
        assert_eq!(g.stats.shots, 1);
    }
}

#[test]
fn charged_arrow_leaves_a_full_health_bamboo_alive_on_normal() {
    // Use the actual minimum HP in a Normal team match. A mark can amplify
    // one arrow once, even when it also scores a critical hit.
    let team = Game::new(
        Config {
            mode: "equipes".into(),
            side: "zombie".into(),
            fighter: "arqueiro".into(),
            ..Config::default()
        },
        5183,
    );
    let bamboo = team.enemies.iter().find(|z| z.kind == "bambu").unwrap();
    for (head, draw, marked, damage) in [
        (false, 0.5, false, 45.40),
        (false, 1., false, 63.5),
        (true, 1., false, 98.425),
        (true, 1., true, 120.0785),
    ] {
        let mut g = range(team.hero, 8., head, true, 5183);
        g.enemies[0].hp_max = bamboo.hp_max;
        g.enemies[0].hp = bamboo.hp_max;
        g.enemies[0].marked = if marked { 1. } else { 0. };
        g.player.draw = draw;
        g.shoot();
        for _ in 0..30 {
            g.update_shots(DT);
        }
        assert!((g.stats.damage - damage).abs() < 0.01, "{}", g.stats.damage);
        assert!(g.enemies[0].hp > 0.);
    }
}

#[test]
fn corn_burst_is_consistent_up_close_but_loses_power_across_the_street() {
    let h = data().plants.iter().find(|p| p.id == "milho").unwrap();
    let read = |d| trial(h, d, true, 5183);
    let close = read(10.);
    let middle = read(36.);
    let far = read(50.);
    assert_eq!(read(18.).first, close.first);
    assert!(close.first > 45. && middle.first < 25. && far.first > 12. && far.first < 19.);
    assert!(close.ttk < middle.ttk && middle.ttk < far.ttk);
    assert_eq!(read(53.).first, 0.);
}

#[test]
fn damage_range_all_classes() {
    for hero in data().plants.iter().chain(&data().fighters) {
        let mut peak = 0f32;
        for distance in [2.5, 5., 10., 17., 26., 36.] {
            let mut body = 0.;
            let mut head = 0.;
            let mut times = [0.; 8];
            let mut power = 0.;
            let mut max_tick = 0f32;
            let mut buff = 0f32;
            for (i, slot) in times.iter_mut().enumerate() {
                let r = trial(hero, distance, true, 5183 + i as u64);
                *slot = r.ttk;
                assert!(r.max_tick <= 100.01, "{} power {distance}: {r:?}", hero.id);
                assert!(r.ttk >= 0.49, "{} rapid kill {distance}: {r:?}", hero.id);
                body += r.first / 8.;
                head += r.head / 8.;
                peak = peak.max(r.first).max(r.head);
                power += r.power / 8.;
                max_tick = max_tick.max(r.max_tick);
                buff = buff.max(r.buff);
            }
            times.sort_by(f32::total_cmp);
            println!("CAL {} {distance:.1} {body:.1} {head:.1} {:.2} {power:.1} {max_tick:.1} {buff:.1} {peak:.1}",hero.id,(times[3]+times[4])*0.5);
        }
        assert!(peak > 0. && peak < 100., "{} {peak}", hero.id);
    }
}
#[test]
fn damage_range_all_horde_enemies() {
    for d in &data().zombies {
        let mut g = range(&data().plants[0], d.range.min(6.) * 0.68, false, false, 503);
        let pos = g.enemies[0].pos;
        g.enemies.clear();
        let i = g.add_enemy(&d.id, pos);
        g.enemies[i].ability = 100.;
        g.enemies[i].angle = 0.;
        g.enemies[i].cd = 0.2;
        g.mission.spawn_in = 100.;
        g.player.hp_max = 1000.;
        g.player.hp = g.player.hp_max;
        let mut largest = 0f32;
        let mut first = 0.;
        for n in 0..(5 * 60) {
            let hp = g.player.hp;
            g.events.clear();
            g.step(DT, &Input::default());
            largest = largest.max(hp - g.player.hp);
            if first == 0. && g.player.hp < hp {
                first = (n + 1) as f32 * DT;
            }
        }
        println!(
            "HOR {} {:.1} {:.2} {:.1} {:.2} {:.1}",
            d.id,
            d.damage,
            d.interval,
            largest,
            first,
            g.player.hp_max - g.player.hp
        );
        assert!(largest.is_finite() && largest <= 100., "{}", d.id);
    }
}

#[test]
fn damage_per_horde_volley_at_three_difficulties() {
    for d in &data().zombies {
        for level in 0..3 {
            let mut g = range(
                &data().plants[0],
                if d.shot.is_some() { 2.4 } else { 1.15 },
                false,
                false,
                137,
            );
            g.d = &data().difficulties[level];
            g.config.difficulty = level;
            g.enemies.clear();
            let i = g.add_enemy(&d.id, Vec3::ZERO);
            g.enemies[i].pos = Vec3::ZERO;
            g.player.pos = Vec3::Z * if d.shot.is_some() { 2.45 } else { 1.14 };
            g.player.spawn_protection = 0.;
            g.player.shield = 0.;
            g.player.hp = 1000.;
            g.enemies[i].angle = 0.;
            g.enemies[i].target = Some(Target::Player);
            g.enemies[i].last_aim = g.player.pos;
            g.finish_attack(i);
            let budget = g.bullets.iter().map(|b| b.damage).sum::<f32>() * g.d.damage;
            for _ in 0..90 {
                g.update_shots(DT);
            }
            let lost = 1000. - g.player.hp;
            println!("SALVO {} {level} {lost:.1} {budget:.1}", d.id);
            assert!(
                lost > 0. && lost < 80. && budget < 80.,
                "{} {level} {lost} {budget}",
                d.id
            );
        }
    }
}

#[test]
fn damage_does_not_stack_on_overlapping_puddles() {
    let mut g = range(&data().plants[0], 2.5, false, true, 133);
    let pos = g.enemies[0].pos;
    for _ in 0..10 {
        g.field("acid", pos, 2.7, 2.35, "#bbff00", 15., 0);
    }
    for _ in 0..180 {
        g.time += DT;
        g.update_fields(DT);
    }
    assert!((34.0..37.0).contains(&g.stats.damage), "{}", g.stats.damage);
}

#[test]
fn damage_spawn_protection_blocks_stuns_and_pull() {
    for hero in data().plants.iter().chain(&data().fighters).filter(|h| {
        matches!(
            h.id.as_str(),
            "mergulhador" | "marujo" | "ferreiro" | "lirio" | "orquidea"
        )
    }) {
        let mut g = range(hero, 4., false, true, 937);
        let from = g.enemies[0].pos;
        g.enemies[0].spawn_protection = 3.;
        g.use_power();
        assert_eq!(
            (g.stats.damage, g.enemies[0].frozen, g.enemies[0].pos),
            (0., 0., from),
            "{}",
            hero.id
        );
        if hero.id == "mergulhador" {
            assert_eq!(g.player.power_cd, 0.);
        }
    }
}

#[test]
fn equipment_switch_cost_and_actual_fire_are_consistent_on_both_sides() {
    for hero in data()
        .plants
        .iter()
        .chain(&data().fighters)
        .filter(|h| matches!(h.id.as_str(), "cacau" | "maquinista"))
    {
        let shell = hero.id == "cacau";
        let mut g = range(hero, if shell { 7. } else { 24. }, false, true, 556);
        let toggle = Input {
            power: true,
            ..Default::default()
        };
        g.player.ammo -= 2;
        let ammo = g.player.ammo;
        g.update_player(DT, &toggle);
        assert!(g.player.alternate && g.player.power_cd > 1.5);
        assert_eq!(g.player.ammo, ammo);
        assert_ne!(g.weapon_name(), hero.weapon);
        assert_ne!(g.power_name(), hero.skill);
        assert_ne!(g.power_text(), hero.power);
        assert_ne!(g.weapon_text(), hero.text);
        g.update_player(DT, &toggle);
        assert!(g.player.alternate);
        let initial = g.player.hp;
        g.player.invulnerable = 0.;
        g.harm(Target::Player, 50., Vec3::ZERO, false);
        let expected = 50. * g.d.damage * if shell { 0.65 } else { 1. };
        assert!((initial - g.player.hp - expected).abs() < 0.01);
        for i in 0..140 {
            g.time += DT;
            g.update_player(
                DT,
                &Input {
                    fire: i == 22,
                    aim: true,
                    ..Default::default()
                },
            );
        }
        let n = if shell { 3 } else { 1 };
        assert_eq!(g.stats.shots, n, "{}", hero.id);
        assert_eq!(g.player.ammo, ammo - n);
        assert!(g.player.alternate);
        let raw = if shell { 84. } else { 81. };
        let damage = raw * ballistics::primary_scale(&hero.id, true);
        assert!(
            (g.stats.damage - damage).abs() < 0.01,
            "{} did {} vs {damage}",
            hero.id,
            g.stats.damage
        );
        g.player.reload = 0.5;
        g.update_player(DT, &toggle);
        assert!(!g.player.alternate && g.player.reload > 0.4);
        assert_eq!(g.player.ammo, ammo - n);
        assert_eq!(g.weapon_name(), hero.weapon);
    }
}
