//! Staged attack reel. The shooter uses the match AI, wind-up, weapon,
//! cooldown and contact logic. We hold the firing line and camera apart
//! from tactical navigation to see what actually leaves each weapon.
use super::*;
use crate::paint::{r, Paint, CREAM, DEEP, GOLD, LIME, RED, SKY, VIOLET};
use std::{env, f32::consts::FRAC_PI_2};

const WIDTH: i32 = 1920;
const HEIGHT: i32 = 1080;
const STEP: f32 = 1. / 60.;

struct Take {
    id: &'static str,
    name: &'static str,
    detail: &'static str,
    group: usize,
    index: usize,
    variant: Variant,
}

#[derive(Copy, Clone, PartialEq)]
enum Variant {
    Basic,
    Keg,
    Close,
}

fn roster() -> Vec<Take> {
    let mut list = Vec::new();
    for (group, heroes) in [&data().plants, &data().fighters].into_iter().enumerate() {
        for hero in heroes {
            list.push(Take {
                id: &hero.id,
                name: &hero.name,
                detail: &hero.weapon,
                group,
                index: list.len() + 1,
                variant: Variant::Basic,
            });
            if hero.id == "bomba" {
                list.push(Take {
                    id: &hero.id,
                    name: &hero.name,
                    detail: "Barril explosivo  ·  Habilidade",
                    group,
                    index: list.len() + 1,
                    variant: Variant::Keg,
                });
            }
        }
    }
    for boss in [false, true] {
        for enemy in data().zombies.iter().filter(|z| z.boss == boss) {
            let detail = match enemy.shot.as_deref() {
                Some("slime") => "Cuspe corrosivo",
                Some("bat") => "Projétil sônico",
                Some("harpoon") => "Arpão",
                Some("ice") => "Estaca de gelo",
                Some("honey") => "Rajada de mel",
                Some("arrow") => "Flecha",
                Some("spark") => "Faísca",
                Some("cannon") => "Salva de canhão",
                Some("crystal") => "Leque de cristais",
                Some("beacon") => "Rajada de luz",
                _ if enemy.id == "bomba" => "Detonação",

                _ => "Corpo a corpo",
            };
            if !boss || enemy.shot.is_some() {
                list.push(Take {
                    id: &enemy.id,
                    name: &enemy.name,
                    detail,
                    group: if boss { 3 } else { 2 },
                    index: list.len() + 1,
                    variant: Variant::Basic,
                });
            }
            if boss {
                let detail = match enemy.id.as_str() {
                    "almirante" => "Varredura de canhão",
                    "sucata" => "Onda de choque",
                    "matriarca" => "Cristais do subsolo",
                    "faroleiro" => "Estocada de luz",
                    _ => unreachable!(),
                };
                list.push(Take {
                    id: &enemy.id,
                    name: &enemy.name,
                    detail,
                    group: 3,
                    index: list.len() + 1,
                    variant: Variant::Close,
                });
            }
        }
    }
    list
}

impl Take {
    fn arena(&self) -> (&'static str, f32, f32) {
        match self.index {
            1..=5 => ("vila", 0., 3.4),
            6..=10 => ("farol", 0.5, 3.4),
            11..=16 => ("outono", 0., -1.5),
            17..=21 => ("canais", 0., -2.),
            22..=25 => ("neve", 0., -5.5),
            26 => ("neve", -0.5, -4.2),
            27..=32 => ("deserto", 1., -3.5),
            33..=37 => ("ruinas", 0.5, -1.5),
            38..=42 => ("vila", -0.5, -2.),
            43..=47 => ("deserto", 0.5, -3.5),
            48..=53 => ("outono", 0.5, -1.5),
            54 | 59 => ("ruinas", 0.8, 7.2),
            57 => ("fungos", -1.6, -7.2),
            _ if self.id == "matriarca" => ("fungos", 1., -2.),
            _ => ("ruinas", 0.5, -1.5),
        }
    }

    fn game(&self) -> Game {
        let (map, x, z) = self.arena();
        let cfg = Config {
            mode: if self.group < 2 {
                "equipes"
            } else {
                "colheita"
            }
            .into(),
            map: map.into(),
            side: if self.group == 0 { "zombie" } else { "plant" }.into(),
            plant: "pitaya".into(),
            fighter: "marujo".into(),
            ..Default::default()
        };
        let mut g = if self.group < 2 {
            (1..=500)
                .map(|seed| Game::new(cfg.clone(), seed))
                .find(|g| g.enemies.iter().any(|z| z.kind == self.id))
                .unwrap_or_else(|| panic!("missing enemy {}", self.id))
        } else {
            Game::new(cfg, 67)
        };
        g.events.clear();
        g.allies.clear();
        g.pickups.clear();
        g.fields.clear();
        g.time = 14.;
        if self.group >= 2 {
            g.enemies.clear();
            g.mission.spawn_in = 60.;
            g.add_enemy(self.id, Vec3::ZERO);
        } else {
            g.enemies.retain(|e| e.kind == self.id);
            g.enemies.truncate(1);
        }
        let e = &mut g.enemies[0];
        let gap = match self.id {
            "ferreiro" => 2.08,
            "marujo" if self.group < 2 => 1.60,
            "pitaya" => 1.48,
            "vitoria" => 1.68,
            "dioneia" => 1.43,
            "bruto" => 1.84,
            _ if self.variant == Variant::Close => 2.85,
            _ if self.group >= 2 && e.d.shot.is_none() => (e.d.range - 0.12).clamp(1.43, 1.59),
            // Keep ranged demonstrations beyond the opener of a melee combo.
            _ if e.d.boss => 10.9,
            _ => 4.85,
        };
        e.pos = Vec3::new(x - gap * 0.5, 0., z);
        e.angle = FRAC_PI_2;
        e.cd = match self.variant {
            Variant::Keg => 10.,
            Variant::Close => 3.6,
            Variant::Basic => 0.52,
        };
        e.hp = e.hp_max;
        e.ability = if self.variant == Variant::Keg {
            0.53
        } else {
            90.
        };
        e.spawn_protection = 0.;
        e.burrow = 0.;
        g.player.pos = Vec3::new(x + gap * 0.5, 0., z);
        g.player.hp = 2000.;
        g.player.hp_max = g.player.hp;
        g.player.yaw = -FRAC_PI_2;
        g.player.spawn_protection = if self.variant == Variant::Close {
            0.48
        } else {
            0.
        };
        assert!(
            g.world.can_stand(e.pos, e.d.radius) && g.world.can_stand(g.player.pos, 0.40),
            "{} / {}",
            map,
            self.id
        );
        assert!(space::visible_segment(
            &g.world.obstacles,
            e.center(),
            g.eye(),
            0.08
        ));
        g.prepare_navigation();
        g
    }
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn view(
    origin: Vec3,
    tgt: Vec3,
    h: f32,
    fly: bool,
    t: f32,
    side: f32,
    music: bool,
) -> (Vec3, Vec3, f32) {
    // Keep the target in frame on contact. Ranged attacks start with a
    // closer view of the barrel and widen to reveal the impact.
    let gap = origin.distance(tgt);
    let close = gap < 3.3;
    let spread = ease((t - 0.03) / 0.62);
    let arc = ease(t / 3.);
    let height = h.max(2.04);
    let lift = if fly { 0.74 } else { 0. };
    // The edge of each acoustic arc disappears when seen in profile.
    let angle = if music {
        0.68 - 0.32 * arc
    } else if close {
        0.32 - 0.49 * arc
    } else if gap > 8. {
        0.205 - 0.31 * arc
    } else {
        0.48 - 0.57 * arc
    };
    let pan = if music {
        gap * (0.47 + 0.117 * spread)
    } else if close {
        0.46 * gap
    } else if gap > 8. {
        gap * (0.405 + 0.095 * spread)
    } else {
        gap * (0.38 + spread * 0.11)
    };
    let focus = origin + Vec3::new(pan, height * 0.406 + lift * (1. - 0.55 * spread), 0.);
    let distance = (height * (2.26 + 0.33 * arc)).min(6.7);
    let eye = focus
        + Vec3::new(
            angle.sin() * distance,
            height * (0.14 + 0.07 * spread),
            side * angle.cos() * distance,
        );
    let wide =
        (gap + if gap > 8. {
            4.8
        } else if music {
            2.91
        } else {
            2.59
        }) * 0.5625;
    let span =
        height * 1.54 + (0.50 + 0.50 * spread) * (wide - height * 1.54).max(0.) + lift * 0.64;
    let fov = 2. * (0.5 * span / distance).atan().to_degrees();
    (eye, focus, fov)
}

fn legend(p: &mut Paint, take: &Take, count: usize, step: f32, duration: f32) {
    let tint = [LIME, SKY, RED, VIOLET][take.group];
    let group = ["Plantas", "Zumbis", "Horda", "Chefes"][take.group];
    p.begin(WIDTH, HEIGHT);
    let alpha = ease(step / 0.24) * ease((duration - step) / 0.16);
    let x = 52. - 24. * (1. - alpha);
    p.gradient(r(0., 490., 1280., 231.), DEEP.a(0.), DEEP.a(0.88), true);
    p.slant(r(x, 585., 6., 74.), 6., tint.a(alpha));
    p.title(take.name, x + 22., 605., 45., CREAM.a(alpha));
    p.body(take.detail, x + 22., 650., 23., tint.a(alpha));
    p.right(group, 1219., 615., 24., tint.a(alpha));
    p.right(
        &format!("{:02} / {count}", take.index),
        1219.,
        650.,
        26.,
        CREAM.a(alpha),
    );
    p.block(r(53., 683., 1166., 3.), CREAM.a(0.23));
    p.block(r(53., 683., 1166. * step / duration, 3.), GOLD);
    p.finish();
}

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let output = env::var_os("BROTO_TAKES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| path.join("arsenal"));
    std::fs::create_dir_all(&output)?;
    let mode = env::args().nth(3).unwrap_or_else(|| "fotos".into());
    let first = env::args().nth(4).and_then(|s| s.parse().ok()).unwrap_or(1);
    let last = env::args()
        .nth(5)
        .and_then(|s| s.parse().ok())
        .unwrap_or(usize::MAX);
    let record = mode == "gravar";
    let render = mode != "simular";
    let mut missed = Vec::new();
    let mut rgb = if record {
        Some(BufWriter::new(File::create(output.join("arsenal.rgb"))?))
    } else {
        None
    };
    let mut audio = if record {
        Some(BufWriter::new(File::create(output.join("arsenal.pcm"))?))
    } else {
        None
    };
    let mut total = 0;
    let list = roster();
    let mut chapters = BufWriter::new(File::create(output.join("elenco.tsv"))?);
    for take in list.iter().filter(|t| (first..=last).contains(&t.index)) {
        let mut g = take.game();
        if render {
            a.scene.start(&g);
            a.scene.reset_action();
            a.scene.resize(WIDTH, HEIGHT, 2, STEP, false);
        }
        let mut track = crate::audio::Track::new();
        let origin = g.enemies[0].pos;
        let tgt = g.player.pos;
        let id = g.enemies[0].id;
        let height = if render {
            a.scene.actor_height(take.id)
        } else {
            g.enemies[0].d.height
        };
        let fly = g.enemies[0].d.fly;
        // Stay on the throwing / weapon side where the level allows it.
        let music = take.id == "roqueiro" && take.group == 1;
        let other_side = take.group != 0 && !matches!(take.id, "ferreiro" | "arqueiro");
        let visible = |eye, point| space::visible_segment(&g.world.obstacles, eye, point, 0.16);
        let reverse = other_side
            && (0..=30).all(|i| {
                let (eye, _, _) = view(origin, tgt, height, fly, i as f32 / 10., -1., music);
                visible(eye, origin + Vec3::Y * height * 0.55) && visible(eye, tgt + Vec3::Y)
            });
        let side = if reverse { -1. } else { 1. };
        let mut blocked = 0;
        let frames = match take.variant {
            Variant::Close if take.id == "faroleiro" => 138,
            Variant::Close => 168,
            _ if take.group == 3 => 216,
            _ if take.id == "bomba" && take.group == 2 => 144,
            _ => 180,
        };
        writeln!(
            chapters,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            take.index, take.group, take.id, take.name, take.detail, total, frames
        )?;
        let mut keg = false;
        let close = take.variant == Variant::Close;
        let mut cues = Vec::new();
        let mut shots = Vec::new();
        let mut hit = 0;
        let mut released = None;
        for frame in 0..frames {
            let t = frame as f32 * STEP;
            g.events.clear();
            let hp = g.player.hp;
            if frame > frames - 38 {
                // Do not cut away midway through the next wind-up.
                for enemy in &mut g.enemies {
                    enemy.cd = 10.;
                }
            }
            g.step(STEP, &Input::default());
            if let Some(enemy) = g.enemies.iter_mut().find(|z| z.id == id) {
                let air = if enemy.d.fly { enemy.pos.y } else { 0. };
                enemy.pos = origin + Vec3::Y * air;
                enemy.velocity = Vec3::ZERO;
                enemy.angle = FRAC_PI_2;
                if released.is_none() && (enemy.attack > 0. || enemy.hp <= 0.) {
                    released = Some(frame);
                }
            }
            if let Some(field) = g.fields.iter().find(|f| f.kind == "keg" && f.owner == id) {
                keg = true;
                if released.is_none() && field.max - field.life >= broto_sim::KEG_RELEASE {
                    released = Some(frame);
                }
            }
            let events = &g.events;
            for e in events {
                if e.kind == "sound" && e.id == id && !e.name.contains("step") {
                    cues.push((frame, e.name.clone()));
                }
                if matches!(e.kind.as_str(), "beam" | "launch" | "slash" | "bite") {
                    shots.push(frame);
                }
            }
            if g.player.hp < hp {
                hit += 1;
            }
            if render {
                let target = if close || music { g.player.pos } else { tgt };
                let (eye, focus, fov) = view(origin, target, height, fly, t, side, music);
                if !space::visible_segment(
                    &g.world.obstacles,
                    eye,
                    origin + Vec3::Y * (0.55 * height),
                    0.12,
                ) || !space::visible_segment(&g.world.obstacles, eye, target + Vec3::Y, 0.12)
                {
                    blocked += 1;
                }
                let ready = (take.variant == Variant::Keg && frame == 36)
                    || g.enemies
                        .iter()
                        .any(|e| e.wind > 0. && (e.wind - 0.15).abs() < STEP * 0.5)
                        && released.is_none();
                let check = frame == 15
                    || ready
                    || released.is_some_and(|r| frame == r || frame == r + 3 || frame == r + 18)
                    || frame == frames - 25;
                if record || check || frame % 3 == 0 {
                    a.scene.action_camera(
                        &g,
                        eye,
                        focus,
                        fov,
                        if record { STEP } else { 3. * STEP },
                        true,
                    );
                    legend(&mut a.paint, take, list.len(), t, frames as f32 * STEP);
                }
                if check {
                    let phase = match released {
                        _ if frame == 15 => "pose",
                        _ if ready => "pronto",
                        Some(r) if frame == r => "soltar",
                        Some(r) if frame == r + 3 => "voo",
                        Some(r) if frame == r + 18 => "fim",
                        _ => "aberto",
                    };
                    capture::save(
                        gl,
                        WIDTH,
                        HEIGHT,
                        output.join(format!("{:02}-{}.png", take.index, phase)),
                    )?;
                }
                if let (Some(movie), Some(pcm)) = (&mut rgb, &mut audio) {
                    movie.write_all(&capture::rgb(gl, WIDTH, HEIGHT))?;
                    track.demonstration(&g, pcm)?;
                }
                assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
            }
            total += 1;
        }
        println!("{:02} {} {:?} {:?} hits {hit} blocked {blocked} cues {cues:?} frames {total} side {side}",take.index,take.id,released,shots);
        let saw_cue = |s: &str| cues.iter().any(|(_, name)| name == s);
        let ok = match take.variant {
            Variant::Close => saw_cue("danger") && saw_cue("swipe"),
            Variant::Keg => keg && saw_cue("npc_power"),
            Variant::Basic if take.group < 2 => saw_cue("npc_gun") && !shots.is_empty(),
            Variant::Basic if take.id == "bomba" => saw_cue("danger"),
            Variant::Basic if g.enemies[0].d.shot.is_some() => {
                (saw_cue("cannon") || saw_cue("spit") || saw_cue("bow")) && !shots.is_empty()
            }
            _ => saw_cue("swipe"),
        };
        if released.is_none() || !ok || hit == 0 || blocked > 0 {
            missed.push(take.index);
        }
    }
    chapters.flush()?;
    assert!(total > 0);
    if let Some(movie) = rgb.as_mut() {
        movie.flush()?;
    }
    if let Some(pcm) = audio.as_mut() {
        pcm.flush()?;
    }
    assert!(missed.is_empty(), "review {missed:?}");
    Ok(())
}
