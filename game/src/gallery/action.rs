//! Reproducible in-engine shots for checking anticipation, impact, cover and
//! shadow contact. The observer camera never feeds the AI. No profile I/O.
use super::*;
use broto_sim::{Config, Game, Input};
use std::{
    f32::consts::PI,
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
};
const W: i32 = 960;
const H: i32 = 540;
const DT: f32 = 1. / 30.;

pub fn action(scene: &mut Scene, g: &Device) -> io::Result<()> {
    let path = Path::new("/tmp/broto-bravo-verificacao");
    std::fs::create_dir_all(path)?;
    scene.resize(W, H, 2, DT, false);
    let record = std::env::args().any(|s| s == "video");
    let mut audio = crate::audio::Track::new();
    let mut video = if record {
        Some((
            BufWriter::new(File::create(path.join("cenas.rgb"))?),
            BufWriter::new(File::create(path.join("cenas.pcm"))?),
        ))
    } else {
        None
    };
    for (subject, count) in [
        ("corrida", 78),
        ("recuo", 101),
        ("pitaya", 92),
        ("marujo", 72),
        ("ferreiro", 81),
        ("arqueiro", 81),
        ("cuspidor", 78),
        ("bromelia", 96),
        ("sucata", 96),
        ("coco", 117),
    ] {
        let scrap = subject == "sucata";
        let plant = subject == "pitaya";
        let run = matches!(subject, "corrida" | "recuo" | "pitaya");
        let tower = matches!(subject, "bromelia" | "sucata");
        let fort = subject == "coco";
        let config = Config {
            mode: if scrap || plant { "equipes" } else { "infinito" }.into(),
            plant: if fort { subject } else { "pimenta" }.into(),
            fighter: "maquinista".into(),
            side: if scrap || plant { "zombie" } else { "plant" }.into(),
            ..Default::default()
        };
        let mut game = (19..100)
            .map(|seed| Game::new(config.clone(), seed))
            .find(|g| !plant || g.enemies.iter().any(|z| z.kind == subject))
            .unwrap();
        let center = if run {
            vec3(2.35, 0., if subject == "recuo" { -1.5 } else { -5.65 })
        } else if fort {
            vec3(2.15, 0., -0.38)
        } else {
            vec3(2.65, 0., -2.05)
        };
        game.mission.spawn_in = 999.;
        game.pickups.clear();
        let mut opponents = std::mem::take(&mut game.enemies);
        game.allies.clear();
        game.player.yaw = PI;
        game.player.charge = 100.;
        game.player.pos = center - Vec3::Z * if tower { 1.6 } else { 2.65 };
        game.player.pitch = -0.477;
        game.player.spawn_protection = 0.;
        game.events.clear();
        scene.reset_action();
        if run {
            game.player.pos = vec3(2.25, 0., 5.08);
            if plant {
                game.player.pos = vec3(2.1, 0., 2.7);
                let pos = opponents.iter().position(|z| z.kind == subject).unwrap();
                let mut bot = opponents.swap_remove(pos);
                bot.pos = center;
                bot.spawn_protection = 0.;
                game.enemies.push(bot);
            } else {
                game.add_enemy(
                    if subject == "recuo" {
                        "marujo"
                    } else {
                        "sprinter"
                    },
                    center,
                );
            }
            let z = &mut game.enemies[0];
            z.angle = 0.;
            z.ability = if subject == "corrida" { 0.42 } else { 99. };
        } else if !tower && !fort {
            game.player.pos = center
                + Vec3::Z
                    * if subject == "cuspidor" || subject == "arqueiro" {
                        8.4
                    } else {
                        1.31
                    };
            let i = game.add_enemy(subject, center);
            let z = &mut game.enemies[i];
            z.ability = 99.;
            z.angle = 0.;
            z.cd = 0.58;
        }
        let mut shots = 0;
        let mut travel = 0.;
        let mut peak = 0_f32;
        let mut camera = center;
        for index in 0..count {
            let f = index as f32 / count as f32;
            game.events.clear();
            if tower && (index == 26 || index == 59) {
                game.enemies.clear();
                let pos = center + vec3(if index == 26 { 2.65 } else { -4.2 }, 0., 3.15);
                if scrap {
                    let mut bot = opponents.pop().unwrap();
                    bot.pos = pos;
                    bot.spawn_protection = 0.;
                    bot.ability = 99.;
                    bot.angle = PI;
                    game.enemies.push(bot);
                } else {
                    game.add_enemy("bruto", pos);
                }
            }
            if fort && index == 36 {
                for (kind, x) in if subject == "coco" {
                    [("bruto", -0.62), ("ferreiro", 0.96)]
                } else {
                    [("marujo", 0.2), ("sprinter", -1.3)]
                } {
                    let i = game.add_enemy(kind, center + vec3(x, 0., 3.76));
                    game.enemies[i].angle = PI;
                    game.enemies[i].ability = 99.;
                }
            }
            let trigger = index == 3;
            let previous = game.enemies.first().map(|z| z.pos);
            if subject == "recuo" && index == 21 {
                game.hit(0, game.enemies[0].hp * 0.76, false, "gun");
            }
            for step in 0..2 {
                game.step(
                    DT * 0.5,
                    &Input {
                        power: fort && trigger && step == 0,
                        sentry: tower && trigger && step == 0,
                        ..Input::default()
                    },
                );
            }
            let mut striking = false;
            for event in &game.events {
                if (event.kind == "sound"
                    && matches!(
                        event.name.as_str(),
                        "scrap_shot" | "sentry" | "swipe" | "spit" | "bow" | "npc_gun"
                    ))
                    || event.kind == "explosion"
                {
                    shots += 1;
                    striking = true;
                    println!("{subject} frame {index} {} {}", event.name, event.kind);
                }
            }
            let (eye, focus, fov) = if run {
                let z = &game.enemies[0];
                travel += broto_sim::space::dist(z.pos, previous.unwrap());
                peak = peak.max(broto_sim::space::flat(z.velocity).length());
                camera = camera.lerp(z.pos.with_y(0.), 0.45);
                // Track along the open side of the street. Cut behind the
                // retreating sailor as he reaches the corner of the shed.
                let offset = if subject == "recuo" {
                    vec3(-3.65, 1.47, 2.55 - f * 4.75)
                } else if plant {
                    vec3(2.28 - 1.36 * f, 1.62, 2.67 + 0.25 * f)
                } else {
                    vec3(3.85, 1.51, 2.20 - f * 3.76)
                };
                (
                    camera + offset,
                    camera + vec3(0., 1.14 + z.pos.y * 0.57, 0.16),
                    45.,
                )
            } else if tower {
                (
                    center + vec3(-0.90 + f * 1.49, 1.12 + 0.12 * f, 2.68 + 0.17 * f),
                    center + Vec3::Y * 0.86,
                    45.,
                )
            } else if fort {
                let pull = ((f - 0.18) / 0.30).clamp(0., 1.);
                let pull = pull * pull * (3. - 2. * pull);
                let (r, h) = if subject == "coco" {
                    (3.8, 1.35)
                } else {
                    (2.32, 0.77)
                };
                let side = -0.32 - pull * 1.05;
                (
                    center
                        + vec3(
                            side.sin() * (r + pull * 1.54),
                            h + 0.54 + pull * 0.74,
                            -side.cos() * r,
                        ),
                    center + vec3(0., h, 0.84 * pull),
                    47.,
                )
            } else {
                let actor = &game.enemies[0];
                let size = actor.d.height;
                let offset = if actor.d.shot.is_some() {
                    vec3(-2.85 + f * 1.49, 1.39, 3.43)
                } else {
                    vec3(-2.33 - f, 1.33, 2.55 - 1.3 * f)
                };
                (
                    actor.pos + offset * size / 1.95,
                    actor.pos + vec3(0., size * 0.54, 0.24),
                    48.,
                )
            };
            let save = matches!(index, 20 | 38 | 58 | 71)
                || striking && shots <= 3
                || run && matches!(index, 1 | 25 | 49 | 90);
            if run {
                assert!(
                    broto_sim::space::visible_segment(&game.world.obstacles, focus, eye, 0.12),
                    "{subject} {index} câmera {eye:.2} bloqueada ao mirar {focus:.2}"
                );
            }
            if save || record || run {
                scene.action_view(&game, eye, focus, fov, DT);
                if save {
                    capture::save(g, W, H, path.join(format!("cena-{subject}-{index:03}.png")))?;
                }
                if let Some((rgb, pcm)) = &mut video {
                    rgb.write_all(&capture::rgb(g, W, H))?;
                    audio.frame(&game, pcm)?;
                }
            }
        }
        if run {
            println!("{subject} trajeto {travel:.2} m, pico {peak:.2} m/s");
        }
        println!(
            "{subject} final: disparos/impactos {shots}, proteção {} vida {:.0}, desvio {}",
            game.defenses.len(),
            game.defenses.first().map_or(0., |d| d.hp),
            game.defenses
                .first()
                .map_or(0, |d| game.defense_focus(d.id))
        );
        assert_eq!(unsafe { g.get_error() }, glow::NO_ERROR);
    }
    if let Some((rgb, pcm)) = &mut video {
        rgb.flush()?;
        pcm.flush()?;
    }
    Ok(())
}
