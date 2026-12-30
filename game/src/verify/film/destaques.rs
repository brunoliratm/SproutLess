//! Captures of two-hit boss combos, grounded poses and defenses and first-person attacks.
use super::*;
use crate::paint::{r, CREAM, DEEP};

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

// Keep the first-person shot at game speed. Step the simulation at 120 Hz
// for the side view instead of interpolating frames across the projection.
fn shields(a: &mut App, gl: &Device, mode: &str) -> io::Result<()> {
    let mut reel = Reel::new("escudos", mode)?;
    a.scene.resize(W, H, 2, DT, false);
    for id in ["vitoria", "ferreiro"] {
        let forge = id == "ferreiro";
        for (take, title, frames, held, rate) in [
            ("jogo", "Primeira pessoa", 84, 18..64, 1.),
            ("lado", "Conexão em câmera lenta   0,25×", 114, 12..84, 0.25),
            ("aberto", "Visão geral", 108, 20..85, 1.),
        ] {
            let mut game = stance_game(id);
            // Leave an open arc on the side of the projector for the dolly.
            game.player.pos = Vec3::new(2.35, 0., 4.55);
            game.enemies[0].pos = game.player.pos - Vec3::Z * 7.7;
            a.scene.start(&game);
            a.scene.reset_action();
            let name = format!("{id}-{take}");
            let dt = DT * rate;
            for n in 0..frames {
                let t = n as f32 / (frames-1) as f32;
                let ease = t*t*(3.-2.*t);
                let aim = held.contains(&n);
                game.events.clear();
                game.step(dt, &Input {aim, ..Default::default()});
                assert_eq!(game.hand_shield(0,true).is_some_and(|s| s.raised), aim);
                match take {
                    "lado" => {
                        let base = if forge {
                            Vec3::new(-0.52,1.11,-0.82)
                        } else {
                            Vec3::new(-0.37,0.86,-0.46)
                        };
                        let target = game.player.pos + base;
                        let eye = target + Vec3::new(-1.98,0.64,-0.83 + 1.22*ease);
                        a.scene.action_camera(&game,eye,target,37.,dt,true);
                    }
                    "aberto" => {
                        let target = game.player.pos + Vec3::new(0., if forge {1.21} else {1.04}, -0.47);
                        let angle = 1.33 - 1.05 * ease;
                        let distance = if forge {4.75} else {4.18};
                        let eye = target + Vec3::new(-angle.sin()*distance,0.76,-angle.cos()*distance);
                        a.scene.action_camera(&game,eye,target,41.,dt,true);
                    }
                    _ => a.scene.game(&game,dt,&game.events,&a.profile.settings,false,None),
                }
                let p = &mut a.paint;
                let label = if forge {"Bóris"} else {"Iara"};
                p.begin(W,H);
                let w = p.width(label, 28., true) + p.width(title, 20., true) + 66.;
                p.slant(r(32.,25.,w,46.),6.,DEEP.a(0.87));
                p.title(label,50.,48.,28.,crate::paint::hex(if forge {"#ffb559"} else {"#b9ef75"}));
                p.right(title,32.+w-16.,50.,20.,CREAM);
                p.finish();
                if matches!(n, 8|14|19|22|26|31|38|49|67|87|99) {
                    reel.still(gl,&name,n)?;
                }
                if let Some((frames,_)) = &mut reel.movie {
                    frames.write_all(&capture::rgb(gl,W,H))?;
                }
            }
            println!("{name} OK");
        }
    }
    reel.finish()
}

pub(super) fn stance_game(id: &str) -> Game {
    let plant = data().plants.iter().any(|h| h.id == id);
    let mut game = Game::new(Config {
        mode: "treino".into(),
        side: if plant { "plant" } else { "zombie" }.into(),
        plant: if plant { id } else { "abacaxi" }.into(),
        fighter: if plant { "marujo" } else { id }.into(),
        ..Default::default()
    }, 37);
    assert_eq!(game.hero.id, id);
    game.time = 16.;
    game.enemies.truncate(1);
    game.mission.spawn_in = 20.;
    game.player.pos = Vec3::new(0., 0., 7.2);
    game.player.yaw = 0.;
    game.player.spawn_protection = 0.;
    let dummy = &mut game.enemies[0];
    dummy.pos = Vec3::new(0., 0., -0.5);
    dummy.hp_max = 6000.;
    dummy.hp = dummy.hp_max;
    dummy.spawn_protection = 0.;
    game.events.clear();
    game
}

// Compare the same input from both views, including the transition frames.
// No free-camera interpolation is applied to the player's normal view.
pub(super) fn stances(a: &mut App, gl: &Device) -> io::Result<()> {
    let mode = std::env::args().nth(3).unwrap_or_default();
    if std::env::args().nth(4).as_deref() == Some("escudos") {
        return shields(a, gl, &mode);
    }
    let mut reel = Reel::new("posturas", &mode)?;
    let mut ids: Vec<_> = std::env::args().skip(4).collect();
    if ids.is_empty() {
        ids = ["milho", "dioneia", "ferreiro", "vitoria", "arqueiro"].map(String::from).to_vec();
    }
    a.scene.resize(W, H, 2, DT, false);
    for id in ids {
        for side in [false, true] {
            let mut game = stance_game(&id);
            a.scene.start(&game);
            a.scene.reset_action();
            let name = format!("{}-{}", id, if side { "perfil" } else { "jogo" });
            let mut active = false;
            for n in 0..84 {
                let mut keys = Input::default();
                match id.as_str() {
                    "milho" => {
                        keys.power = matches!(n, 9 | 66);
                        keys.fire = (24..61).contains(&n);
                        // Change azimuth while the roots are planted.
                        game.player.yaw = ((n as f32 - 41.) * 0.14).sin() * 0.08;
                    }
                    "dioneia" | "ferreiro" | "vitoria" => {
                        keys.aim = (9..51).contains(&n);
                        keys.power = n == 55 && id == "vitoria";
                    }
                    "arqueiro" => keys.fire = (9..62).contains(&n),
                    _ => return Err(io::Error::other("Postura desconhecida")),
                }
                let focus = game.enemies[0].center();
                let d = focus - game.eye();
                game.player.pitch = d.y.atan2(space::flat(d).length());
                game.events.clear();
                game.step(DT, &keys);
                active |= game.player.stance.active()
                    || game.hand_shield(0, true).is_some_and(|s| s.raised)
                    || game.player.draw >= 0.99;
                if side {
                    let focus = game.player.pos + Vec3::new(0., 1.06, -0.36);
                    let eye = focus + Vec3::new(2.45, 0.52, -2.66);
                    a.scene.action_camera(&game, eye, focus, 45., DT, true);
                } else {
                    a.scene.game(&game, DT, &game.events, &a.profile.settings, false, None);
                }
                if matches!(n, 6 | 10 | 12 | 14 | 17 | 25 | 39 | 54 | 63 | 80) {
                    reel.still(gl, &name, n)?;
                }
                if let Some((rgb, _)) = &mut reel.movie {
                    rgb.write_all(&capture::rgb(gl, W, H))?;
                }
                if id == "arqueiro" && n < 62 {
                    assert_eq!(game.stats.shots, 0);
                }
            }
            assert!(active, "{name} never activated");
            assert!(!game.player.stance.active());
            if id == "milho" {
                assert!(game.stats.shots >= 12 && game.stats.damage > 0.);
            }
            if id == "arqueiro" {
                assert_eq!(game.stats.shots, 1);
            }
            println!("{name} OK");
        }
    }
    reel.finish()
}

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
