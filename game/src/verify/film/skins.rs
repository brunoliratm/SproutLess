//! Reproduce the character picker and replay the same Training Ground input
//! from both cameras. BROTO_TAKES selects the output folder, as for "posturas".
use super::*;
use broto_sim::Skin;
use glam::Vec2;

const W: i32 = 1920;
const H: i32 = 1080;
const LOOKS: [(&str, Skin); 2] = [("maracuja", Skin::Aurora), ("mergulhador", Skin::Abyss)];

// A real near model, seven other players and a fixed camera. Feed the
// measured frame cost back to Auto instead of a synthetic 60 Hz delta.
fn adaptive(a: &mut App, gl: &Device, out: &Path) -> io::Result<()> {
    let (w, h) = (W * 2, H * 2);
    let mut g = Game::new(
        Config {
            mode: "equipes".into(),
            plant: "maracuja".into(),
            skin: Skin::Aurora,
            ..Default::default()
        },
        19,
    );
    g.player.pos = Vec3::new(0.96, 0., 6.3);
    g.player.yaw = 0.;
    g.player.pitch = -0.09;
    g.player.spawn_protection = 0.;
    g.pickups.clear();
    assert_eq!(g.allies.len() + g.enemies.len(), 7);
    for (i, actor) in g.allies.iter_mut().chain(&mut g.enemies).enumerate() {
        actor.pos = Vec3::new(g.player.pos.x + (i as f32 - 3.) * 1.45, 0., -1.);
        actor.angle = 0.;
        actor.spawn_protection = 0.;
        actor.surge.remaining = 3.;
    }
    a.profile.settings.quality = 1;
    a.scene.resize(w, h, 1, 0., false);
    a.scene.start(&g);
    let mut hud = crate::hud::Hud::default();
    let mut dt = 1. / 60.;
    let mut size = (0, 0, 0);
    let mut timings = Vec::new();
    for i in 0..480 {
        let start = Instant::now();
        g.time = 16. + i as f32 / 60.;
        a.scene.resize(w, h, 1, dt, true);
        let current = a.scene.render_size();
        if current != size {
            println!("Auto frame {i} | {current:?}");
            size = current;
        }
        a.scene.game(&g, dt, &[], &a.profile.settings, false, None);
        a.paint.begin(w, h);
        hud.update(&g, &[]);
        hud.draw(&mut a.paint, &g, &a.scene, &a.profile.settings, false);
        a.paint.finish();
        unsafe { gl.finish() };
        let elapsed = start.elapsed();
        // Match the game's frame clamp even when a cold shader or a slow
        // device stalls the first frames, with a simulated 60 Hz display.
        dt = elapsed.as_secs_f32().clamp(1. / 60., 0.08);
        if i >= 360 {
            timings.push(elapsed.as_micros());
        }
        assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
    }
    timings.sort_unstable();
    println!(
        "Auto last 120 frames | {size:?} | median={}us p95={}us",
        timings[60], timings[114]
    );
    capture::save(gl, w, h, out.join("auto-4k.png"))?;
    a.scene.resize(w, h, 1, 0., true);
    assert_eq!(
        a.scene.render_size(),
        size,
        "pause changed the render scale"
    );
    a.scene.resize(w, h, 1, 0., false);
    println!("Auto menu | {:?}", a.scene.render_size());
    Ok(())
}

// Measure a fixed render scale. Leave adaptive changes to the independent
// budget tests. Include the near layer, HUD and GPU completion, not readback.
fn resolutions(a: &mut App, gl: &Device, out: &Path) -> io::Result<()> {
    for (w, h) in [(W, H), (W * 2, H * 2)] {
        for quality in [1, 2] {
            a.profile.settings.quality = quality;
            a.scene.resize(w, h, quality, 0., true);
            let (rw, rh, samples) = a.scene.render_size();
            for (id, skin) in LOOKS {
                let mut g = destaques::stance_game(id);
                g.config.skin = skin;
                a.scene.start(&g);
                let mut hud = crate::hud::Hud::default();
                let mut timings = Vec::new();
                for i in 0..100 {
                    g.step(1. / 60., &Input::default());
                    let start = Instant::now();
                    a.scene
                        .game(&g, 1. / 60., &g.events, &a.profile.settings, false, None);
                    a.paint.begin(w, h);
                    hud.update(&g, &g.events);
                    hud.draw(&mut a.paint, &g, &a.scene, &a.profile.settings, false);
                    a.paint.finish();
                    unsafe { gl.finish() };
                    if i >= 20 {
                        timings.push(start.elapsed().as_micros());
                    }
                    assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
                }
                timings.sort_unstable();
                let name = format!("{id}-{w}x{h}-q{quality}");
                println!(
                    "{name} render={rw}x{rh} samples={samples} median={}us p95={}us",
                    timings[timings.len() / 2],
                    timings[timings.len() * 95 / 100]
                );
                capture::save(gl, w, h, out.join(format!("{name}.png")))?;
            }
        }
        println!("8 personagens | {w}x{h} | Auto");
        a.scene
            .benchmark(w, h, &out.join(format!("elenco-{w}x{h}")));
    }
    adaptive(a, gl, out)
}

// The wrist sockets can be aligned while the sleeve hides the entire hand.
// Check the actual trigger, stock and finger silhouettes on both sides.
fn grips(a: &mut App, gl: &Device, out: &Path) -> io::Result<()> {
    a.profile.settings.quality = 2;
    a.scene.resize(W, H, 2, DT, false);
    let (id, skin, switch) = match std::env::args().nth(4).as_deref() {
        Some("maquinista") => ("maquinista", Skin::Original, false),
        Some("pressao") => ("maquinista", Skin::Original, true),
        _ => ("mergulhador", Skin::Abyss, false),
    };
    for (view, offset) in [
        ("first", Vec3::ZERO),
        ("front", Vec3::new(0., -0.02, -1.9)),
        ("left", Vec3::new(-1.46, -0.09, -0.94)),
        ("right", Vec3::new(1.24, -0.09, -1.19)),
    ] {
        // Training has unlimited ammo. Use Battle for the real reload.
        let mut g = Game::new(
            Config {
                mode: "equipes".into(),
                side: "zombie".into(),
                fighter: id.into(),
                skin,
                ..Default::default()
            },
            37,
        );
        g.allies.clear();
        g.enemies.clear();
        g.player.pos = Vec3::new(0., 0., 7.2);
        g.player.yaw = 0.;
        g.player.spawn_protection = 0.;
        a.scene.start(&g);
        let mut reloaded = false;
        for n in 0..145 {
            g.events.clear();
            g.step(
                DT,
                &Input {
                    power: switch && n == 0,
                    aim: (12..32).contains(&n),
                    fire: n == 29 || n == 42,
                    reload: n == 52,
                    ..Default::default()
                },
            );
            reloaded |= g.player.reload > 0.;
            let capture = matches!(n, 10 | 26 | 30 | 43 | 69 | 135);
            if view == "first" {
                a.scene
                    .game(&g, DT, &g.events, &a.profile.settings, false, None);
            } else if capture {
                let center = g.player.pos + Vec3::new(0., 1.05, -0.48);
                a.scene
                    .action_camera(&g, center + offset, center, 27., DT, true);
            }
            if capture {
                capture::save(gl, W, H, out.join(format!("glove-{view}-{n:03}.png")))?;
                assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
            }
        }
        assert_eq!(g.player.alternate, switch, "{id} stance");
        assert!(
            g.stats.shots > 0 && reloaded && g.player.reload == 0.,
            "{view} shots {} reload {reloaded} left {}",
            g.stats.shots,
            g.player.reload
        );
    }
    Ok(())
}

fn pods(a: &mut App, gl: &Device, out: &Path) -> io::Result<()> {
    let mut g = destaques::stance_game("cacau");
    g.player.surge.charge = 100.;
    a.scene.resize(W, H, 2, DT, false);
    a.scene.start(&g);
    let mut movie = BufWriter::new(File::create(out.join("cacau.rgb"))?);
    for n in 0..144 {
        g.events.clear();
        g.step(
            DT,
            &Input {
                surge: n == 17,
                ..Default::default()
            },
        );
        let t = n as f32 / 143.;
        let angle = -0.72 + t * 3.98;
        let focus = g.player.pos + Vec3::Y * (1.64 - t * 0.54);
        let eye = focus + Vec3::new(angle.sin(), 0.22, angle.cos()) * (2.25 + t * 1.48);
        a.scene.action_camera(&g, eye, focus, 41., DT, true);
        movie.write_all(&capture::rgb(gl, W, H))?;
    }
    assert!(g.player.surge.active());
    movie.flush()
}

// A repeatable fitting run in the Training Ground. Only the camera follows
// a scripted arc. Gait, wind, braking, landing and Surge use gameplay input.
fn movement(a: &mut App, gl: &Device, out: &Path, take: &str) -> io::Result<()> {
    let id = std::env::args().nth(4).unwrap_or_else(|| "hortela".into());
    let skin = Skin::costume(&id).ok_or_else(|| io::Error::other("Figurino desconhecido"))?;
    let mut g = destaques::stance_game(&id);
    // Keep the tracking shot clear of the firing lane's target and crates.
    g.enemies.clear();
    g.config.skin = skin;
    g.player.surge.charge = 100.;
    let start = g.player.pos;
    a.scene.resize(W, H, 2, DT, false);
    a.scene.start(&g);
    a.scene.reset_action();
    let height = a.scene.costume_height(&id, skin).max(2.15);
    let lateral = take == "lateral";
    let mut movie = BufWriter::new(File::create(out.join(format!("{id}-{take}.rgb")))?);
    let mut jumped = false;
    let mut distance = 0_f32;
    let dt = 1. / 60.;
    for n in 0..420 {
        let run = !lateral && (24..56).contains(&n);
        let side = if lateral {
            // Both directions at half and full input. A stationary camera
            // keeps the floor joints visible under the supporting foot.
            match n {
                30..66 | 138..174 => -0.5,
                66..138 => 0.5,
                216..235 | 273..311 => -1.,
                235..273 | 311..330 => 1.,
                _ => 0.,
            }
        } else {
            match n {
                56..98 => 0.86,
                98..140 => -0.86,
                174..214 => 0.64,
                214..254 => -0.64,
                _ => 0.,
            }
        };
        g.events.clear();
        g.step(
            dt,
            &Input {
                forward: if run { 1. } else { 0. },
                sprint: run,
                side,
                jump: !lateral && n == 176,
                surge: !lateral && n == 310,
                ..Default::default()
            },
        );
        let pos = g.player.pos;
        jumped |= !g.player.grounded && pos.y > start.y + 0.3;
        distance = distance.max(space::flat(pos - start).length());
        let arc = |from: f32, to: f32| {
            let t = ((n as f32 - from) / (to - from)).clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let yaw = -0.22 + 1.57 * arc(57., 151.) - 2.10 * arc(155., 290.) + 0.9 * arc(300., 408.);
        // Frame the whole costume, including tall hats during a jump.
        let (eye, focus) = if lateral {
            let center = start + Vec3::Y * (height * 0.48);
            (center + Vec3::new(0., 0.72, -5.9), center)
        } else {
            let center = pos + Vec3::Y * (height * 0.49);
            (
                center + Vec3::new(yaw.sin(), 0.09, -yaw.cos()) * (height * 1.57),
                center,
            )
        };
        a.scene.action_camera(&g, eye, focus, 44., dt, true);
        movie.write_all(&capture::rgb(gl, W, H))?;
    }
    assert!(
        distance > 1.3 && g.player.grounded && (lateral || (jumped && g.player.surge.active())),
        "{id}"
    );
    movie.flush()
}

// Drive the regular room controls, including a short drag on the live model.
fn picker_demo(a: &mut App, gl: &Device, out: &Path) -> io::Result<()> {
    let mut movie = BufWriter::new(File::create(out.join("seletor.rgb"))?);
    let click = |a: &mut App, act| button(a, act).map_err(io::Error::other);
    let center = Vec2::new(725. / 1280., 0.5);
    for (zombie, id) in [
        (false, "abacaxi"),
        (false, "hortela"),
        (true, "mergulhador"),
    ] {
        let roster = if zombie {
            &data().fighters
        } else {
            &data().plants
        };
        click(a, Act::Side(zombie))?;
        click(
            a,
            Act::Pick(roster.iter().position(|h| h.id == id).unwrap()),
        )?;
        let [_, paint, costume] = Skin::choices(id).unwrap();
        a.menu.pointer(Vec2::ZERO);
        for frame in 0..245 {
            match frame {
                32 if !a.menu.show_skins => click(a, Act::Looks(true))?,
                55 | 83 => {
                    let look = if frame == 55 { paint } else { costume };
                    let rect = a
                        .menu
                        .hits
                        .iter()
                        .find(|h| h.action == Act::Skin(look))
                        .unwrap()
                        .rect;
                    a.menu.pointer(Vec2::new(rect.cx(), rect.cy()));
                }
                62 => click(a, Act::Skin(paint))?,
                93 => click(a, Act::Skin(costume))?,
                130 => a.mouse_down(center, MouseButton::Left, 1),
                131..=179 => {
                    let d = (frame - 130) as f32 * std::f32::consts::TAU / 49.;
                    a.motion(center, (12. * d.sin()).round() as i32, 0);
                }
                180 => a.mouse_up(MouseButton::Left),
                187 => key(a, Key::C, true),
                223 => key(a, Key::C, false),
                _ => {}
            }
            a.frame(W, H, DT);
            if matches!(frame, 55 | 62 | 83 | 93) {
                let expected = match frame {
                    55 => Skin::Original,
                    62 | 83 => paint,
                    _ => costume,
                };
                assert_eq!(a.menu.backdrop(&a.profile).figures[0].skin, expected);
                assert_eq!(a.profile.config.skin, expected);
            }
            if frame == 154 {
                assert!(a.menu.turn.abs() > 1.);
            }
            if frame == 204 {
                assert_eq!(a.profile.config.skin, costume);
                assert!(a.menu.backdrop(&a.profile).figures[0].state.surge > 0.95);
            }
            movie.write_all(&capture::rgb(gl, W, H))?;
        }
    }
    click(a, Act::Tab(Tab::Mode))?;
    a.menu.pointer(Vec2::ZERO);
    for _ in 0..50 {
        a.frame(W, H, DT);
        movie.write_all(&capture::rgb(gl, W, H))?;
    }
    movie.flush()
}

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let out = std::env::var_os("BROTO_TAKES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| path.into())
        .join("visuais");
    std::fs::create_dir_all(&out)?;
    let record = match std::env::args().nth(3).as_deref() {
        Some("4k") => return resolutions(a, gl, &out),
        Some("auto") => return adaptive(a, gl, &out),
        Some("luvas") => return grips(a, gl, &out),
        Some("cacau") => return pods(a, gl, &out),
        Some(take @ ("movimento" | "lateral")) => return movement(a, gl, &out, take),
        Some("gravar") => true,
        _ => false,
    };
    let costumes = std::env::args().nth(3).as_deref() == Some("figurinos");
    let catalog = costumes || std::env::args().nth(3).as_deref() == Some("vitrine");
    let filter: Vec<_> = std::env::args().skip(4).collect();
    let select = |a: &mut App, act| button(a, act).map_err(io::Error::other);
    a.profile.settings.quality = 2;
    a.profile.config.mode = "treino".into();
    select(a, Act::Go(Page::Setup))?;
    select(a, Act::Tab(Tab::Character))?;
    if std::env::args().nth(3).as_deref() == Some("seletor") {
        return picker_demo(a, gl, &out);
    }
    let plants = data().plants.iter().enumerate().map(|(i, h)| (false, i, h));
    let zombies = data()
        .fighters
        .iter()
        .enumerate()
        .map(|(i, h)| (true, i, h));
    for (zombie, index, hero) in plants.chain(zombies) {
        let id = hero.id.as_str();
        if !catalog && !LOOKS.iter().any(|(name, _)| *name == id)
            || !filter.is_empty() && !filter.contains(&hero.id)
        {
            continue;
        }
        let skin = if costumes {
            Skin::costume(id)
        } else {
            Skin::alternate(id)
        }
        .expect("visual do elenco");
        select(a, Act::Side(zombie))?;
        select(a, Act::Pick(index))?;
        let settle = |a: &mut App| {
            a.menu.pointer(Vec2::ZERO);
            a.menu.update(0.55, &a.profile.settings);
            // Pick a still between blinks for both sides of the comparison.
            a.menu.time = if catalog && matches!(id, "milho" | "medico") {
                2.1
            } else {
                1.4
            };
            a.frame(W, H, DT);
        };
        settle(a);
        assert!(!a.menu.hits.iter().any(|h| matches!(h.action, Act::Skin(_))));
        select(a, Act::Looks(true))?;
        settle(a);
        let alt = Act::Skin(skin);
        let rect = a.menu.hits.iter().find(|h| h.action == alt).unwrap().rect;
        a.menu.pointer(Vec2::new(rect.cx(), rect.cy()));
        a.menu.update(0.4, &a.profile.settings);
        a.frame(W, H, DT);
        assert_eq!(a.menu.backdrop(&a.profile).figures[0].state.surge, 0.);
        assert_eq!(a.menu.backdrop(&a.profile).figures[0].skin, Skin::Original);
        assert_eq!(a.profile.config.skin, Skin::Original);
        if costumes {
            capture::save(gl, W, H, out.join(format!("{id}-preview.png")))?;
        }
        if costumes {
            // Navigate from the tab itself, keeping a different outfit equipped
            // until Enter. Don't rely on pointer motion between keyboard events.
            a.menu.focus = Some(Act::Looks(true));
            for choice in Skin::choices(id).unwrap() {
                tap(a, Key::Down);
                a.frame(W, H, DT);
                assert_eq!(a.menu.focus, Some(Act::Skin(choice)), "{id}");
                assert_eq!(a.menu.backdrop(&a.profile).figures[0].skin, Skin::Original);
                assert_eq!(a.profile.config.skin, Skin::Original);
            }
            tap(a, Key::Return);
        } else {
            select(a, alt)?;
        }
        settle(a);
        assert_eq!(a.profile.config.skin, skin);
        capture::save(gl, W, H, out.join(format!("{id}-menu.png")))?;
        if costumes {
            assert!(a
                .menu
                .surge_key(&a.profile.settings, crate::controls::Scancode::C, true));
            settle(a);
            capture::save(gl, W, H, out.join(format!("{id}-menu-surto.png")))?;
            a.menu.end_surge_preview();
            if matches!(id, "abacaxi" | "mergulhador") {
                use crate::lang::Language::{English, Spanish};
                let language = a.profile.settings.language;
                for (name, lang) in [("en", English), ("es", Spanish)] {
                    a.profile.settings.language = lang;
                    settle(a);
                    capture::save(gl, W, H, out.join(format!("{id}-{name}.png")))?;
                }
                a.profile.settings.language = language;
            }
            select(a, Act::Looks(false))?;
            settle(a);
            assert_eq!(a.profile.config.skin, skin);
            capture::save(gl, W, H, out.join(format!("{id}-abilities.png")))?;
            select(a, Act::Looks(true))?;
        }
        select(a, Act::Skin(Skin::Original))?;
        settle(a);
        assert_eq!(a.profile.config.skin, Skin::Original);
        capture::save(gl, W, H, out.join(format!("{id}-original.png")))?;
        select(a, alt)?;
        // A single click must apply the look before confirming the character.
        assert_eq!(a.profile.skin_for(id), skin);
        assert_eq!(a.menu.backdrop(&a.profile).figures[0].skin, skin);
        select(a, Act::Tab(Tab::Mode))?;
        settle(a);
        assert_eq!(a.menu.backdrop(&a.profile).figures[0].skin, skin);
        capture::save(gl, W, H, out.join(format!("{id}-room.png")))?;
        select(a, Act::Tab(Tab::Character))?;

        a.scene.resize(W, H, 2, DT, false);
        for variant in [Skin::Original, skin] {
            let mut g = destaques::stance_game(id);
            g.config.skin = variant;
            a.scene.start(&g);
            let focus = g.player.pos + Vec3::Y * 1.1;
            a.scene
                .action_camera(&g, focus + Vec3::new(4., 0.9, -13.), focus, 48., DT, true);
            capture::save(gl, W, H, out.join(format!("{id}-far-{}.png", variant.id())))?;
        }
        if catalog {
            let mut g = destaques::stance_game(id);
            if id == "abacaxi" {
                g.time += 0.7;
            }
            g.config.skin = skin;
            a.scene.start(&g);
            let mut hud = crate::hud::Hud::default();
            let focus = g.player.pos + Vec3::Y * 1.08;
            for frame in 0..=55 {
                if frame != 0 {
                    g.events.clear();
                    g.step(DT, &Input::default());
                }
                let (name, w, h) = match frame {
                    5 => ("first-005", W, H),
                    35 => ("third-035", W, H),
                    55 => ("3840x2160-q2", W * 2, H * 2),
                    _ => continue,
                };
                a.scene.resize(w, h, 2, DT, false);
                if frame == 35 {
                    a.scene.action_camera(
                        &g,
                        focus + Vec3::new(2.45, 0.64, -3.58),
                        focus,
                        42.,
                        DT,
                        true,
                    );
                } else {
                    a.scene
                        .game(&g, DT, &g.events, &a.profile.settings, false, None);
                    a.paint.begin(w, h);
                    hud.update(&g, &g.events);
                    hud.draw(&mut a.paint, &g, &a.scene, &a.profile.settings, false);
                    a.paint.finish();
                }
                capture::save(gl, w, h, out.join(format!("{id}-{name}.png")))?;
                assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
            }
            println!("OK {id} {}", skin.id());
            continue;
        }
        for view in ["first", "third"] {
            let mut g = destaques::stance_game(id);
            g.config.skin = skin;
            // Leave enough space for the external camera to orbit in the street.
            g.player.pos.x = -1.65;
            g.enemies[0].pos.x = -1.;
            g.player.surge.charge = 100.;
            let mut hud = crate::hud::Hud::default();
            a.scene.start(&g);
            let mut movie = if record {
                Some(BufWriter::new(File::create(
                    out.join(format!("{id}-{view}.rgb")),
                )?))
            } else {
                None
            };
            let mut power = false;
            for n in 0..180 {
                let d = g.enemies[0].center() - g.eye();
                g.player.pitch = d.y.atan2(space::flat(d).length());
                g.player.yaw = d.x.atan2(-d.z);
                g.events.clear();
                g.step(
                    DT,
                    &Input {
                        aim: (15..57).contains(&n),
                        fire: (32..55).contains(&n) || n >= 138,
                        power: n == 73,
                        surge: n == 116,
                        side: if n < 14 { 0.48 } else { 0. },
                        ..Default::default()
                    },
                );
                power |= if zombie {
                    g.cable_point().is_some()
                } else {
                    g.player.power_cd > 0.
                };
                if view == "first" {
                    a.scene
                        .game(&g, DT, &g.events, &a.profile.settings, false, None);
                    a.paint.begin(W, H);
                    hud.update(&g, &g.events);
                    hud.draw(&mut a.paint, &g, &a.scene, &a.profile.settings, false);
                    a.paint.finish();
                } else {
                    let focus = g.player.pos + Vec3::new(0., 1.12, -0.3);
                    // Stay on the shooter's side of the line of fire: the
                    // hooked target travels towards Otto in the second half.
                    let t = n as f32 / 180.;
                    let angle = if zombie {
                        0.84 + 0.22 * t
                    } else {
                        0.93 - 1.52 * t * t
                    };
                    let eye = focus + Vec3::new(3.8 * angle.sin(), 0.56, -3.8 * angle.cos());
                    a.scene.action_camera(&g, eye, focus, 43., DT, true);
                }
                if matches!(n, 5 | 27 | 35 | 61 | 75 | 81 | 95 | 119 | 144 | 173) {
                    capture::save(gl, W, H, out.join(format!("{id}-{view}-{n:03}.png")))?;
                }
                if let Some(writer) = &mut movie {
                    writer.write_all(&capture::rgb(gl, W, H))?;
                }
                assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
            }
            if let Some(mut writer) = movie {
                writer.flush()?;
            }
            println!(
                "{id} {view} | {} tiros | Q {power} | C {}",
                g.stats.shots,
                g.player.surge.active()
            );
            assert!(g.stats.shots > 0 && power && g.player.surge.active());
        }
    }
    Ok(())
}
