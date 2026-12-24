//! Exercise the real round transition and a rim-side purchase from the FPS camera.
use super::*;
use broto_sim::DefenseKind;

// Replay camera only. Keep the human, both teams and the moving obstacle in
// their simulated positions, including when the point is being contested.
fn track_view(a: &mut App, gl: &Device, dir: &Path, name: &str, wide: bool) -> io::Result<()> {
    let g = a.game.as_ref().unwrap();
    let c = &g.mission.cart;
    let center = c.pos + Vec3::Y * 1.30;
    let forward = (c.rail_at(c.travel + 1.) - c.rail_at(c.travel - 1.)).normalize_or_zero();
    let side = forward.cross(Vec3::Y);
    let mut shot = None;
    for turn in [
        0.48_f32, -0.48, 0.91, -0.91, 1.50, -1.50, 2.15, -2.15, 2.72, -2.72,
    ] {
        let facing = forward * turn.cos() + side * turn.sin();
        let (distance, h) = if wide { (7.4, 4.0) } else { (4.9, 2.05) };
        let eye = c.pos - facing * distance + Vec3::Y * h;
        if g.world.can_stand_height(eye, 0.17, 0.18)
            && [center, center + side * 0.7, center - side * 0.7]
                .iter()
                .all(|&p| space::visible_segment(&g.world.obstacles, eye, p, 0.025))
            && g.allies
                .iter()
                .chain(&g.enemies)
                .filter(|z| z.valid())
                .all(|z| z.center().distance(eye) > 1.6)
        {
            shot = Some(eye);
            break;
        }
    }
    let Some(eye) = shot else {
        return Ok(());
    };
    a.scene
        .action_view(g, eye, center - Vec3::Y * 0.34, 57., 0.);
    assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
    capture::save(gl, W, H, dir.join(format!("{name}.png")))
}

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let dir = path.join("escolta");
    std::fs::create_dir_all(&dir)?;
    let shot = |a: &mut App, name: &str| -> io::Result<()> {
        a.frame(W, H, DT);
        assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        capture::save(gl, W, H, dir.join(format!("{name}.png")))
    };
    let launch = |a: &mut App, config: Config, seed: u64| {
        a.profile.config = config.clone();
        a.act(Act::Start);
        let g = Game::new(config, seed);
        a.scene.start(&g);
        a.game = Some(g);
    };
    let leave = |a: &mut App| {
        a.act(Act::Back);
        a.act(Act::Leave);
        a.act(Act::Accept);
    };
    for map in ["outono", "vila", "neon"] {
        launch(
            a,
            Config {
                mode: "escolta".into(),
                map: map.into(),
                plant: "lavanda".into(),
                ..Default::default()
            },
            70911,
        );
        let g = a.game.as_mut().unwrap();
        let attack = g.mission.cart.attacking;
        shot(a, &format!("{map}-inicio"))?;
        a.controls.map = true;
        shot(a, &format!("{map}-mapa"))?;
        a.controls.map = false;
        track_view(a, gl, &dir, &format!("{map}-trilhos"), false)?;
        let mut moving = false;
        let mut contested = false;
        // Skip rendering between highlights. There are no scripted kills,
        // damage or progress edits and no movement from the player.
        let mut banner = false;
        for _ in 0..845 {
            let g = a.game.as_mut().unwrap();
            g.events.clear();
            g.step(0.2, &Input::default());
            let c = &g.mission.cart;
            if c.first.is_some() {
                assert_ne!(c.attacking, attack);
                assert!(g.events.iter().any(|e| e.kind == "round"));
                break;
            }
            if g.result_left > 0. {
                if !banner && g.result_left < 3. {
                    shot(a, &format!("{map}-rodada"))?;
                    banner = true;
                }
                continue;
            }
            if g.player.down > 0. {
                continue;
            }
            let delta = c.pos - g.player.pos;
            g.player.yaw = delta.x.atan2(-delta.z);
            g.player.pitch = (-0.9f32).atan2(space::flat(delta).length());
            if c.moving() && !moving && c.travel > 0.6 {
                moving = true;
                track_view(a, gl, &dir, &format!("{map}-carro"), false)?;
                shot(a, &format!("{map}-avanco"))?;
            } else if c.contested() && !contested {
                contested = true;
                track_view(a, gl, &dir, &format!("{map}-equipe"), true)?;
                shot(a, &format!("{map}-disputa"))?;
            }
        }
        assert!(banner);
        let g = a.game.as_mut().unwrap();
        let mark = g.mission.cart.first.expect("troca de lados");
        println!("{map} · first attack {attack} · {}", mark.label());
        shot(a, &format!("{map}-troca"))?;
        leave(a);
    }
    launch(
        a,
        Config {
            mode: "defesa".into(),
            plant: "hortela".into(),
            map: "outono".into(),
            ..Default::default()
        },
        19,
    );
    let g = a.game.as_mut().unwrap();
    g.mission.funds = 130;
    let pot = g.defenses[1].pos;
    g.player.pos = pot + Vec3::Z * 0.84;
    g.player.yaw = 0.;
    g.player.pitch = -0.90;
    assert!(g.world.can_stand(g.player.pos, 0.33));
    assert_eq!(g.garden_seed(), DefenseKind::Bloom);
    shot(a, "borda")?;
    key(a, Key::G, true);
    shot(a, "plantio")?;
    key(a, Key::G, false);
    let g = a.game.as_ref().unwrap();
    assert_eq!(g.defenses[1].kind, DefenseKind::Bloom);
    assert_eq!(g.mission.funds, 40);
    let g = a.game.as_mut().unwrap();
    g.player.pos = pot + Vec3::Z * 2.5;
    g.player.pitch = -0.26;
    for _ in 0..24 {
        a.frame(W, H, DT);
    }
    shot(a, "bromelia")?;
    leave(a);
    Ok(())
}

// An uncut first-person match. Aim and keyboard commands are the only inputs.
pub(super) fn follow(a: &mut App, frame: usize) {
    let g = a.game.as_mut().unwrap();
    if g.player.down > 0. || g.player.hp <= 0. || (g.over.is_some() && g.result_left == 0.) {
        a.controls = Default::default();
        return;
    }
    if g.result_left > 0. {
        a.controls = Default::default();
        a.controls.mouse(MouseButton::Left, true);
        a.controls.key(&a.profile.settings, Key::D, true);
        return;
    }
    let cart = &g.mission.cart;
    a.controls.map = (27..76).contains(&frame);
    let eye = g.eye();
    let dir = (cart.rail_at(cart.travel + 2.) - cart.rail_at(cart.travel - 2.)).normalize_or_zero();
    let lateral = if g.sheltered(g.player.pos, true) {
        0.
    } else {
        1.75
    };
    let walk = cart.pos - dir * 1.85 + dir.cross(Vec3::Y) * lateral - g.player.pos;
    let aim = (frame > 231)
        .then(|| {
            g.allies
                .iter()
                .filter(|b| b.hp < b.hp_max - 12.)
                .chain(&g.enemies)
                .filter(|b| b.valid() && !b.hidden())
                .map(|b| b.center() - eye)
                .find(|d| {
                    d.length() < 19.
                        && d.normalize_or_zero().dot(g.forward()) > 0.52
                        && space::visible_segment(&g.world.obstacles, eye, eye + *d, 0.025)
                })
        })
        .flatten();
    let d = aim.unwrap_or(cart.pos + Vec3::Y * 1.15 + dir * 1.1 - eye);
    let yaw = d.x.atan2(-d.z) - g.player.yaw;
    let pitch = d.y.atan2(space::flat(d).length()) - g.player.pitch;
    g.player.yaw += (yaw.sin().atan2(yaw.cos()) * 0.18).clamp(-0.058, 0.058);
    g.player.pitch += (pitch * 0.16).clamp(-0.032, 0.032);
    let front = space::direction(g.player.yaw, 0.);
    let right = front.cross(Vec3::Y);
    for (key, v) in [
        (Key::W, front),
        (Key::A, -right),
        (Key::D, right),
        (Key::S, -front),
    ] {
        a.controls.key(&a.profile.settings, key, walk.dot(v) > 0.63);
    }
    a.controls.mouse(
        MouseButton::Left,
        aim.is_some() && d.normalize_or_zero().dot(g.forward()) > 0.994,
    );
}

// Locate the decisive instants with the same pilot and controls as the
// film. The replay renders only the seven seconds around each result.
pub(super) fn endings(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    // Both teams deliver in sight of the pilot. At the second delivery
    // the match result must take precedence over the respawn countdown.
    const SEED: u64 = 70929;
    let config = Config {
        mode: "escolta".into(),
        map: "vila".into(),
        plant: "hortela".into(),
        ..Default::default()
    };
    let mut ends = [0; 2];
    let mut rgb = BufWriter::new(File::create(path.join("resultado.rgb"))?);
    let mut pcm = BufWriter::new(File::create(path.join("resultado.pcm"))?);
    a.sound.record_frame(&mut io::sink())?;
    a.profile.config = config.clone();
    a.act(Act::Start);
    let games = a.profile.games;
    for replay in [false, true] {
        a.controls = Default::default();
        let game = Game::new(config.clone(), SEED);
        a.scene.start(&game);
        a.game = Some(game);
        let mut shown = [0; 2];
        let mut frame_count = 0;
        for i in 0..340 * 30 {
            follow(a, i);
            let show = replay && ends.iter().any(|&at| i + 60 >= at && i < at + 150);
            if show {
                a.frame(W, H, DT);
                let g = a.game.as_ref().unwrap();
                let final_leg = usize::from(i + 60 >= ends[1]);
                if g.result_left > 0. {
                    shown[final_leg] += 1;
                    assert!(a.playing());
                    assert_eq!(g.over.is_some(), final_leg == 1);
                    assert_eq!(a.profile.games, games + final_leg as u32);
                    if shown[final_leg] == 30 {
                        capture::save(
                            gl,
                            W,
                            H,
                            path.join(if final_leg == 0 {
                                "rodada.png"
                            } else {
                                "resultado.png"
                            }),
                        )?;
                    }
                }
                if i == ends[0] + 120 {
                    assert!(g.mission.cart.first.is_some() && g.mission.cart.countdown > 0.);
                    assert_eq!(a.profile.games, games);
                }
                if i == ends[1] + 120 {
                    assert!(a.menu.page == Page::Results && a.profile.games == games + 1);
                }
                rgb.write_all(&capture::rgb(gl, W, H))?;
                a.sound.record_frame(&mut pcm)?;
                frame_count += 1;
                if frame_count == 420 {
                    break;
                }
            } else {
                let g = a.game.as_mut().unwrap();
                let before = g.result_left;
                g.step(DT, &a.controls.step(DT));
                g.events.clear();
                if !replay && before == 0. && g.result_left > 0. {
                    let end = usize::from(g.over.is_some());
                    println!(
                        "Fim {} no quadro {i}, {} · espera {:.2} · {:?}",
                        end + 1,
                        g.mission.cart.result().label(),
                        g.player.down,
                        g.over
                    );
                    ends[end] = i;
                    if end == 1 {
                        break;
                    }
                }
            }
        }
        if replay {
            println!("Faixas a 30 fps {shown:?}, {frame_count} quadros");
            assert!(shown.into_iter().all(|n| (105..=106).contains(&n)));
            assert_eq!(frame_count, 420);
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        } else {
            assert!(ends[0] > 60 && ends[1] > ends[0] + 210);
        }
    }
    rgb.flush()?;
    pcm.flush()
}

// Three short, controlled end-of-round situations. The normal clock decides
// each outcome; aim, keys and trigger go through the desktop event handler.
pub(super) fn announcements(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let mut rgb = BufWriter::new(File::create(path.join("desfechos.rgb"))?);
    let mut pcm = BufWriter::new(File::create(path.join("desfechos.pcm"))?);
    a.sound.record_frame(&mut io::sink())?;
    for (map, plant, attacking, tie, deck) in [
        ("farol", "milho", false, false, 0),
        ("fungos", "lavanda", true, false, 0),
        ("outono", "abacaxi", true, true, 1),
    ] {
        let cfg = Config {
            mode: "escolta".into(),
            map: map.into(),
            plant: plant.into(),
            ..Default::default()
        };
        a.profile.config = cfg.clone();
        a.act(Act::Start);
        let mut g = (1..40)
            .map(|s| Game::new(cfg.clone(), s))
            .find(|g| g.mission.cart.attacking == attacking)
            .unwrap();
        g.allies.clear();
        g.enemies.truncate(2);
        let platform = g
            .world
            .walkable
            .iter()
            .map(|&i| g.world.obstacles[i])
            .filter(|o| o.w.min(o.d) >= 4.)
            .nth(deck)
            .unwrap();
        let pos = Vec3::new(platform.x, platform.h, platform.z);
        g.player.pos = pos;
        g.player.spawn_protection = 0.;
        let eye = g.eye();
        let c = &mut g.mission.cart;
        c.countdown = 0.;
        g.mission.remaining = 1.48;
        c.elapsed = c.opening_time() - g.mission.remaining;
        c.travel = 21.7;
        c.progress = c.travel / c.total;
        c.pos = c.at(c.travel);
        let tangent = c.at(c.travel + 0.5) - c.at(c.travel - 0.5);
        c.angle = tangent.x.atan2(tangent.z);
        c.index = c.path.partition_point(|w| w.meters <= c.travel);
        let body = g.world.obstacles.last_mut().unwrap();
        body.x = c.pos.x;
        body.z = c.pos.z;
        if tie {
            c.first = Some(c.result());
        }
        let mut last = Vec3::splat(100.);
        for z in &mut g.enemies {
            let p = (0..c.total as usize)
                .map(|n| c.at(n as f32))
                .filter(|&p| {
                    p.distance(c.pos) > 9.
                        && p.distance(last) > 3.
                        && g.world.can_stand_height(p, 0.55, 2.)
                        && space::visible_segment(
                            &g.world.obstacles,
                            eye,
                            p + Vec3::Y * 1.24,
                            0.025,
                        )
                })
                .min_by(|p, q| {
                    (p.distance(eye) - 12.)
                        .abs()
                        .total_cmp(&(q.distance(eye) - 12.).abs())
                })
                .expect("exposed portion of the track");
            last = p;
            z.pos = p;
            z.spawn_protection = 0.;
            z.ability = 9.;
            z.angle = (pos.x - p.x).atan2(pos.z - p.z);
        }
        let look = g.enemies[0].center() - eye;
        g.player.yaw = look.x.atan2(-look.z);
        g.player.pitch = look.y.atan2(space::flat(look).length());
        g.prepare_navigation();
        a.scene.start(&g);
        a.game = Some(g);
        let mut locked = None;
        let mut count = 0;
        let mut fired = false;
        for i in 0..150 {
            if matches!(i, 16 | 41 | 48 | 72 | 108 | 136) {
                key(
                    a,
                    if i < 72 { Key::D } else { Key::A },
                    matches!(i, 16 | 48 | 108),
                );
                if i == 72 {
                    key(a, Key::D, false);
                }
            }
            if matches!(i, 32 | 70 | 87 | 135) {
                let mouse = MouseButton::Left;
                let e = if matches!(i, 32 | 87) {
                    Event::MouseButtonDown {
                        timestamp: 0,
                        window_id: 0,
                        which: 0,
                        mouse_btn: mouse,
                        clicks: 1,
                        x: 640,
                        y: 360,
                    }
                } else {
                    Event::MouseButtonUp {
                        timestamp: 0,
                        window_id: 0,
                        which: 0,
                        mouse_btn: mouse,
                        clicks: 1,
                        x: 640,
                        y: 360,
                    }
                };
                a.event(e, (W as u32, H as u32));
            }
            let g = a.game.as_ref().unwrap();
            let d = g.enemies[0].center() - g.eye();
            let yaw = d.x.atan2(-d.z) - g.player.yaw;
            let pitch = d.y.atan2(space::flat(d).length()) - g.player.pitch;
            a.event(
                Event::MouseMotion {
                    timestamp: 0,
                    window_id: 0,
                    which: 0,
                    mousestate: sdl2::mouse::MouseState::from_sdl_state(1),
                    x: 640,
                    y: 360,
                    xrel: (yaw.sin().atan2(yaw.cos()) * 82.).clamp(-12., 12.).round() as i32,
                    yrel: (-pitch * 82.).clamp(-8., 8.).round() as i32,
                },
                (W as u32, H as u32),
            );
            a.frame(W, H, DT);
            let g = a.game.as_ref().unwrap();
            if g.result_left > 0. {
                let snapshot = (
                    g.player.hp,
                    g.enemies[0].hp,
                    g.score,
                    g.stats.clone(),
                    g.mission.cart.travel,
                );
                let (original, start, yaw, ammo) = locked.get_or_insert((
                    snapshot.clone(),
                    g.player.pos,
                    g.player.yaw,
                    g.player.ammo,
                ));
                assert_eq!(&snapshot, original);
                assert_eq!(g.over.as_ref().is_some_and(|o| o.draw), tie);
                fired |= g.player.ammo < *ammo;
                count += 1;
                if count == 26 {
                    assert!(
                        g.player.pos.distance(*start) > 0.2 && g.player.yaw != *yaw && fired,
                        "{map}: camera, walk, fire"
                    );
                }
            }
            if matches!(i, 28 | 88) {
                capture::save(gl, W, H, path.join(format!("desfecho-{map}-{i}.png")))?;
            }
            rgb.write_all(&capture::rgb(gl, W, H))?;
            a.sound.record_frame(&mut pcm)?;
        }
        assert!((105..=106).contains(&count), "{map} {count}");
        assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        println!("{map} {count} quadros com resultado e estatísticas preservadas");
    }
    Ok(())
}
