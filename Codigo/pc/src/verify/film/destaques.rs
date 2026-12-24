//! Captures of two-hit boss combos, species-specific sentries and first-person attacks.
use super::*;
use crate::paint::{r, CREAM, DEEP, LIME};

const OUTPUT: &str = "/tmp/broto-bravo-verificacao";

struct Reel {
    dir: std::path::PathBuf,
    movie: Option<(BufWriter<File>, BufWriter<File>)>,
    render: bool,
}

impl Reel {
    fn new(name: &str, mode: &str) -> io::Result<Self> {
        let path = std::env::var_os("BROTO_TAKES")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| OUTPUT.into());
        let dir = path.join(name);
        let render = mode != "simular";
        if render {
            std::fs::create_dir_all(&dir)?;
        }
        let movie = if mode == "gravar" {
            Some((
                BufWriter::new(File::create(path.join(format!("{name}.rgb")))?),
                BufWriter::new(File::create(path.join(format!("{name}.pcm")))?),
            ))
        } else {
            None
        };
        Ok(Self { dir, movie, render })
    }

    fn still(&self, gl: &Device, id: &str, frame: usize) -> io::Result<()> {
        capture::save(gl, W, H, self.dir.join(format!("{id}-{frame:03}.png")))
    }

    fn finish(mut self) -> io::Result<()> {
        if let Some((rgb, pcm)) = &mut self.movie {
            rgb.flush()?;
            pcm.flush()?;
        }
        Ok(())
    }
}

fn clean_game(mode: &str, map: &str, plant: &str) -> Game {
    let mut game = Game::new(
        Config {
            mode: mode.into(),
            map: map.into(),
            plant: plant.into(),
            ..Default::default()
        },
        17,
    );
    game.time = 8.;
    game.mission.prep = 0.;
    game.mission.spawn_in = 60.;
    game.pickups.clear();
    game.enemies.clear();
    game.fields.clear();
    game.events.clear();
    game
}

// Find a genuine open lane close to the centre of the authored map, allowing
// room for both the boss's rush and the Almirante's knockback.
fn boss_game(id: &str, map: &str, wave: u32) -> io::Result<Game> {
    let mut game = clean_game("infinito", map, "milho");
    game.mission.wave = wave;
    let i = game.add_enemy(id, Vec3::ZERO);
    let d = &game.enemies[i].d;
    let mut lane = None;
    'find: for ring in 0i32..=9 {
        for z in -ring..=ring {
            for x in -ring..=ring {
                if x.abs().max(z.abs()) != ring {
                    continue;
                }
                let center = Vec3::new(x as f32 * 1.5, 0., z as f32 * 1.5 - 1.5);
                for direction in [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z] {
                    let from = center - direction * 3.5;
                    let player = center + direction * 3.5;
                    let exit = player + direction * if id == "matriarca" { 0.5 } else { 4.4 };
                    if !game.world.can_stand_height(from, d.radius + 0.10, d.height)
                        || !game
                            .world
                            .can_stand_height(player, d.radius + 0.10, d.height)
                        || !game.world.can_stand(exit, 0.44)
                        || !space::clear_path_body(
                            &game.world.obstacles,
                            from,
                            player,
                            d.radius + 0.10,
                            0.,
                            d.height,
                        )
                        || !space::clear_path_body(
                            &game.world.obstacles,
                            player,
                            exit,
                            0.44,
                            0.,
                            1.8,
                        )
                        || game.sheltered(player, true)
                    {
                        continue;
                    }
                    lane = Some((from, player, direction));
                    break 'find;
                }
            }
        }
    }
    let (from, player, direction) =
        lane.ok_or_else(|| io::Error::other(format!("Sem espaço para {id} em {map}")))?;
    let z = &mut game.enemies[i];
    z.pos = from;
    z.angle = direction.x.atan2(direction.z);
    z.cd = 8.;
    z.ability = 8.;
    game.player.pos = player;
    game.player.spawn_protection = 0.;
    game.player.yaw = (-direction.x).atan2(direction.z);
    game.player.pitch = -0.08;
    game.prepare_navigation();
    Ok(game)
}

fn aim(game: &mut Game, counter: bool) {
    let boss = &game.enemies[0];
    // Show the marked ground as well as the enemy. Lift the crosshair to
    // its body when the opening for the player's actual response arrives.
    let gap = space::dist(boss.pos, game.player.pos);
    let height = if counter || gap < 4.2 { 0.65 } else { 0.43 };
    let focus = boss.pos + Vec3::Y * boss.d.height * height;
    let delta = focus - game.eye();
    let error = delta.x.atan2(-delta.z) - game.player.yaw;
    game.player.yaw += error.sin().atan2(error.cos()) * 0.30;
    game.player.pitch += (delta.y.atan2(space::flat(delta).length()) - game.player.pitch) * 0.22;
}

pub(super) fn combos(a: &mut App, gl: &Device, mode: &str) -> io::Result<()> {
    let mut reel = Reel::new("combos", mode)?;
    if reel.movie.is_some() {
        a.sound.record_frame(&mut io::sink())?;
    }
    let mut problems = Vec::new();
    for (wave, (id, map)) in [
        ("almirante", "ruinas"),
        ("sucata", "outono"),
        ("matriarca", "fungos"),
        ("faroleiro", "deserto"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut game = boss_game(id, map, wave as u32 + 1)?;
        let mut marks = [None; 2];
        let mut warnings = [0; 2];
        let mut impacts = [None; 2];
        let mut damaged = [0.; 2];
        let mut recovery = None;
        let mut recovery_frames = 0;
        let mut opening = None;
        let mut counter_damage = 0.;
        let mut consistent = true;
        let mut before = game.player.hp;
        let b0 = game.enemies[0].hp;
        let mut photos = [false; 2];
        // In render mode the entire encounter runs through App, including
        // input, HUD, image and sound. Simulation only skips this presentation.
        if reel.render {
            combate::enter(a, game);
            game = a.game.take().unwrap();
        }
        for frame in 0usize..150 {
            let counter = recovery.is_some_and(|r| (r + 9..r + 30).contains(&frame));
            // Recoil from the attack's committed mark without stepping out of
            // it entirely. The second warning still has to land in both cases.
            let boss = &game.enemies[0];
            let gap = space::dist(boss.pos, game.player.pos);
            let retreat = match id {
                "sucata" => {
                    impacts[0].is_some() && gap < if recovery.is_some() { 4.7 } else { 3.42 }
                }
                "faroleiro" if recovery.is_some() => gap < 4.7,
                "faroleiro" => {
                    boss.wind > 0.
                        && boss.wind < 0.36
                        && boss
                            .strike_zone()
                            .is_some_and(|(p, _, _)| space::dist(p, game.player.pos) < 1.05)
                }
                _ => false,
            };
            aim(&mut game, counter);
            if reel.render {
                a.game = Some(game);
                key(a, Key::S, retreat);
                a.controls.mouse(MouseButton::Left, counter);
                a.frame(W, H, DT);
                game = a.game.take().unwrap();
            } else {
                game.events.clear();
                game.step(
                    DT,
                    &Input {
                        fire: counter,
                        forward: if retreat { -1. } else { 0. },
                        ..Default::default()
                    },
                );
            }
            let boss = &game.enemies[0];
            let step = boss.combo_attack_step();
            let mut photo = frame == 5;
            if step > 0 && boss.wind > 0. {
                let k = step as usize - 1;
                warnings[k] += 1;
                if let Some((center, radius, _)) = boss.strike_zone() {
                    let warning = (center, radius);
                    consistent &= *marks[k].get_or_insert(warning) == warning;
                } else {
                    consistent = false;
                }
                if !photos[k] && boss.wind < boss.melee_windup() * 0.50 {
                    photo = true;
                    photos[k] = true;
                }
            }
            if before > game.player.hp {
                if step > 0 {
                    let k = step as usize - 1;
                    damaged[k] += before - game.player.hp;
                    consistent &= impacts[k].replace(frame).is_none();
                    photo = true;
                } else {
                    consistent = false;
                }
            }
            before = game.player.hp;
            if boss.combo_stage() == 3 {
                recovery_frames += 1;
                if recovery.is_none() {
                    recovery = Some(frame);
                    opening = Some(boss.combo_recovery());
                }
                counter_damage = b0 - boss.hp;
                consistent &= boss.wind <= 0. && game.bullets.iter().all(|b| !b.enemy);
            }
            if impacts.contains(&Some(frame.saturating_sub(3)))
                || recovery.is_some_and(|r| frame == r + 8 || frame == r + 16)
            {
                photo = true;
            }
            if reel.render {
                if photo {
                    reel.still(gl, id, frame)?;
                }
                if let Some((movie, pcm)) = &mut reel.movie {
                    movie.write_all(&capture::rgb(gl, W, H))?;
                    a.sound.record_frame(pcm)?;
                }
            }
        }
        if reel.render {
            a.controls.mouse(MouseButton::Left, false);
            a.game = Some(game);
            key(a, Key::S, false);
        }
        println!("{id}: avisos {warnings:?}, impactos {impacts:?}, dano {damaged:?}, recuperação {recovery:?} ({opening:?} s), contra-ataque {counter_damage:.1}, {recovery_frames} quadros de descanso");
        if !consistent
            || warnings.iter().any(|&n| n < 12)
            || damaged.iter().any(|&d| d <= 0.)
            || opening.is_none_or(|s| s < 1.5)
            || recovery_frames < 28
            || counter_damage <= 0.
        {
            problems.push(id);
        }
    }
    reel.finish()?;
    if problems.is_empty() {
        Ok(())
    } else {
        Err(io::Error::other(format!("Revisar combos: {problems:?}")))
    }
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Start with the owner, dolly into the emerging roots and pull out just
// enough to place the miniature's full salvo and the victim in the frame.
fn sentry_view(origin: Vec3, t: f32) -> (Vec3, Vec3, f32) {
    let close = ease((t - 0.15) / 0.72);
    let wide = ease((t - 1.60) / 1.45);
    let eye = Vec3::new(4.3, 2.15, -2.2)
        .lerp(Vec3::new(2.85, 1.48, 2.60), close)
        .lerp(Vec3::new(3.35, 1.95, 5.2), wide);
    let focus = Vec3::new(0.45, 1., 0.42)
        .lerp(Vec3::new(0.14, 0.78, 0.0), close)
        .lerp(Vec3::new(2.1, 1.05, -0.12), wide);
    (origin + eye, origin + focus, 48. - 5. * close + 9. * wide)
}

fn sentry_game(plant: &str, map: &str) -> io::Result<(Game, Vec3)> {
    let mut game = clean_game("treino", map, plant);
    let target = game.add_enemy("bruto", Vec3::ZERO);
    game.enemies[target].hp = 2000.;
    game.enemies[target].hp_max = 2000.;
    game.player.yaw = 0.;
    game.player.pitch = -0.08;
    let mut position = None;
    'find: for ring in 0i32..=9 {
        for z in -ring..=ring {
            for x in -ring..=ring {
                if x.abs().max(z.abs()) != ring {
                    continue;
                }
                let origin = Vec3::new(x as f32 * 1.5, 0., z as f32 * 1.5 - 2.5);
                game.player.pos = origin + Vec3::Z * 1.6;
                let victim = origin + Vec3::new(5.5, 0., -0.90);
                game.enemies[target].pos = victim;
                let e = &game.enemies[target];
                let world = &game.world;
                if !world.can_stand(game.player.pos, 0.44)
                    || !world.can_stand_height(victim, e.d.radius, e.d.height)
                    || !space::clear_path_body(&world.obstacles, origin, victim, 0.52, 0., 1.6)
                    || !space::visible_segment(
                        &world.obstacles,
                        origin + Vec3::Y * 1.08,
                        e.center(),
                        0.30,
                    )
                    || game.sheltered(game.player.pos, true)
                {
                    continue;
                }
                let preview = game.support_preview();
                if !preview.valid || preview.center.distance(origin) > 0.02 {
                    continue;
                }
                let clear = (0..=45).all(|frame| {
                    let (eye, _, _) = sentry_view(origin, frame as f32 / 10.);
                    (0..=8).all(|point| {
                        let line = (origin + Vec3::Y * 1.08).lerp(e.center(), point as f32 / 8.);
                        space::visible_segment(&world.obstacles, eye, line, 0.16)
                    }) && space::visible_segment(
                        &world.obstacles,
                        eye,
                        origin + Vec3::Y * 0.15,
                        0.12,
                    ) && space::visible_segment(
                        &world.obstacles,
                        eye,
                        origin + Vec3::Y * 1.30,
                        0.12,
                    ) && space::visible_segment(&world.obstacles, eye, e.center(), 0.12)
                        && space::visible_segment(
                            &world.obstacles,
                            eye,
                            game.player.pos + Vec3::Y * 1.1,
                            0.12,
                        )
                });
                if clear {
                    position = Some(origin);
                    break 'find;
                }
            }
        }
    }
    let origin = position
        .ok_or_else(|| io::Error::other(format!("Sem espaço para o broto de {plant} em {map}")))?;
    game.prepare_navigation();
    Ok((game, origin))
}

fn sentry_caption(a: &mut App, game: &Game, frame: usize) {
    let p = &mut a.paint;
    p.begin(W, H);
    let alpha = ease(frame as f32 / 8.);
    p.gradient(
        r(0., 550., 1280., 170.),
        DEEP.a(0.),
        DEEP.a(0.84 * alpha),
        true,
    );
    p.slant(r(40., 608., 6., 63.), 4., LIME.a(alpha));
    p.title(&game.hero.name, 63., 630., 36., CREAM.a(alpha));
    p.body("F · Broto sentinela", 63., 665., 22., LIME.a(alpha));
    p.finish();
}

pub(super) fn sentinelas(a: &mut App, gl: &Device, mode: &str) -> io::Result<()> {
    let mut reel = Reel::new("sentinelas", mode)?;
    let mut problems = Vec::new();
    for (plant, map) in [
        ("milho", "fazenda"),
        ("coco", "farol"),
        ("abacaxi", "outono"),
        ("pimenta", "deserto"),
    ] {
        let (mut game, origin) = sentry_game(plant, map)?;
        let hp = game.enemies[0].hp;
        let victim = game.enemies[0].id;
        let mut track = crate::audio::Track::new();
        let mut planted = false;
        let mut turned = false;
        let mut fired = 0;
        let mut sides = [false; 2];
        let mut acquired = false;
        let mut valid = true;
        if reel.render {
            a.scene.start(&game);
            a.scene.reset_action();
            a.scene.resize(W, H, 2, DT, false);
        }
        for frame in 0..138 {
            game.events.clear();
            game.step(
                DT,
                &Input {
                    sentry: frame == 15,
                    ..Default::default()
                },
            );
            let mut first_shot = false;
            if let Some(d) = game.support_device() {
                planted = true;
                valid &= d.bloom_hero() == Some(plant) && !d.potted;
                let turret = d.turret.as_ref().unwrap();
                turned |= turret.turn_rate.abs() > 0.6;
                acquired |= turret.target == Some(victim);
                for event in game
                    .events
                    .iter()
                    .filter(|e| e.kind == "beam" && e.id == d.id)
                {
                    first_shot |= fired == 0;
                    fired += 1;
                    sides[usize::from(event.value > 0.)] = true;
                    valid &= event.name == plant && turret.age >= 0.5;
                }
            }
            if reel.render {
                let (eye, focus, fov) = sentry_view(origin, frame as f32 * DT);
                a.scene.action_camera(&game, eye, focus, fov, DT, true);
                sentry_caption(a, &game, frame);
                if matches!(frame, 12 | 23 | 31 | 54 | 83 | 121) || first_shot {
                    reel.still(gl, plant, frame)?;
                }
                if let Some((movie, pcm)) = &mut reel.movie {
                    movie.write_all(&capture::rgb(gl, W, H))?;
                    track.frame(&game, pcm)?;
                }
            }
        }
        let damage = hp - game.enemies[0].hp;
        println!("{plant}: plantou {planted}, girou {turned}, alvo {acquired}, {fired} tiros {sides:?}, {damage:.1} de dano");
        if !valid
            || !planted
            || !turned
            || !acquired
            || fired < 3
            || sides != [true; 2]
            || damage <= 0.
        {
            problems.push(plant);
        }
    }
    reel.finish()?;
    if problems.is_empty() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Revisar sentinelas: {problems:?}"
        )))
    }
}

// Exercise the actual mouse/keyboard path, so the reticle, flashes, shells,
// movement and soundtrack use precisely the same clock as the first-person rig.
pub(super) fn hands(a: &mut App, gl: &Device, mode: &str) -> io::Result<()> {
    let mut reel = Reel::new("empunhaduras", mode)?;
    let mut ids: Vec<_> = std::env::args().skip(4).collect();
    if ids.is_empty() {
        ids = vec!["roqueiro".into(), "ferreiro".into()];
    }
    if ids.len() > 8 && reel.movie.is_some() {
        return Err(io::Error::other("Grave até oito personagens por bloco"));
    }
    a.sound.record_frame(&mut io::sink())?;
    let mut missed = Vec::new();
    for id in ids {
        let plant = data().plants.iter().any(|h| h.id == id);
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                side: if plant { "plant" } else { "zombie" }.into(),
                plant: if plant { &id } else { "abacaxi" }.into(),
                fighter: if plant { "marujo" } else { &id }.into(),
                ..Default::default()
            },
            37,
        );
        assert_eq!(g.hero.id, id);
        g.time = 16.;
        g.events.clear();
        g.enemies.truncate(1);
        g.mission.spawn_in = 20.;
        g.player.pos = Vec3::new(0., 0., 6.45);
        g.player.yaw = 0.;
        g.player.pitch = -0.055;
        g.player.spawn_protection = 0.;
        let close = broto_sim::melee(&id).is_some();
        let dummy = &mut g.enemies[0];
        dummy.pos = Vec3::new(0., 0., -1.50);
        if !close {
            g.player.pos.z += 3.5;
        }
        assert!(space::visible_segment(
            &g.world.obstacles,
            g.player.pos + Vec3::Y,
            dummy.center(),
            0.25
        ));
        dummy.angle = 0.;
        dummy.hp_max = 1500.;
        dummy.hp = dummy.hp_max;
        dummy.spawn_protection = 0.;
        combate::enter(a, g);
        let mut walked = false;
        let mut attacked = false;
        for n in 0..126 {
            let game = a.game.as_mut().unwrap();
            let gap = space::dist(game.player.pos, game.enemies[0].pos);
            let walk = (13..47).contains(&n) && gap > if close { 2.28 } else { 6.4 };
            aim(game, true);
            key(a, Key::W, walk);
            let draw = id == "arqueiro";
            a.controls.mouse(
                MouseButton::Left,
                (50..if draw { 82 } else { 93 }).contains(&n),
            );
            a.controls
                .mouse(MouseButton::Right, !close && (73..99).contains(&n));
            a.frame(W, H, DT);
            let g = a.game.as_ref().unwrap();
            walked |= g.player.move_amount > 0.55;
            attacked |= g.stats.damage > 0.;
            let h = &g.hero;
            let p = &mut a.paint;
            p.begin(W, H);
            let color = crate::paint::hex(&h.color);
            let width = p.width(&h.name, 26., true) + p.width(&h.identity, 20., true) + 53.;
            let left = 640. - width * 0.5;
            p.slant(r(left, 25., width, 42.), 6., DEEP.a(0.82));
            p.title(&h.name, left + 18., 46., 26., color);
            p.right(&h.identity, left + width - 18., 48., 20., CREAM);
            p.finish();
            if matches!(n, 7 | 26 | 42 | 53 | 60 | 68 | 78 | 94 | 119) {
                reel.still(gl, &id, n)?;
            }
            if let Some((frames, pcm)) = &mut reel.movie {
                frames.write_all(&capture::rgb(gl, W, H))?;
                a.sound.record_frame(pcm)?;
            }
        }
        let g = a.game.as_ref().unwrap();
        println!(
            "{id} · deslocamento {walked} · dano {} · distância final {:.2}",
            g.stats.damage,
            space::dist(g.player.pos, g.enemies[0].pos)
        );
        if !walked || !attacked {
            missed.push(id);
        }
    }
    reel.finish()?;
    if !missed.is_empty() {
        return Err(io::Error::other(format!(
            "Sem deslocamento ou acerto: {missed:?}"
        )));
    }
    Ok(())
}
