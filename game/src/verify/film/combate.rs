//! Controlled first-person captures, using the desktop renderer and game clock.
use super::*;

pub(super) fn enter(a: &mut App, mut g: Game) {
    a.controls = Default::default();
    a.profile.config = g.config.clone();
    a.act(Act::Start);
    g.prepare_navigation();
    a.scene.start(&g);
    a.game = Some(g);
}

pub(super) fn barras(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let cfg = Config {
        mode: "equipes".into(),
        map: "vila".into(),
        plant: "abacaxi".into(),
        ..Default::default()
    };
    let mut g = Game::new(cfg, 29);
    g.player.pos = Vec3::new(0.65, 0., 6.1);
    g.player.yaw = 0.;
    g.player.pitch = -0.068;
    g.player.spawn_protection = 0.;
    g.time = 25.;
    g.allies.clear();
    g.pickups.clear();
    for (i, z) in g.enemies.iter_mut().enumerate() {
        z.pos = [
            Vec3::new(-1.92, 0., -1.15),
            Vec3::new(0.65, 0., -3.4),
            Vec3::new(3.75, 0., -2.6),
            Vec3::new(2.52, 0., -5.3),
        ][i];
        z.hp = z.hp_max * [1., 0.78, 0.25, 1.][i];
        z.angle = 0.03;
        z.spawn_protection = 0.;
        z.cd = 5.;
        z.ability = 8.;
    }

    enter(a, g);
    for _ in 0..6 {
        a.frame(W, H, DT);
    }
    capture::save(gl, W, H, path.join("barras-inicio.png"))?;
    let g = a.game.as_mut().unwrap();
    assert!(g.hit(1, 21., false, "gun") > 0.);
    for _ in 0..4 {
        a.frame(W, H, DT);
    }
    capture::save(gl, W, H, path.join("barras-acerto.png"))?;
    let g = a.game.as_mut().unwrap();
    g.enemies[1].show_hp = 0.;
    g.time += 2.4;
    a.frame(W, H, DT);
    capture::save(gl, W, H, path.join("barras-fim.png"))
}

// Explicit magazine states keep visibility tests independent of fire rate.
pub(super) fn ammo(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    for (map, hero, reticle, count) in [
        ("vila", "melancia", 0, 6),
        ("neon", "lavanda", 1, 13),
        ("deserto", "pimenta", 2, 5),
        ("outono", "milho", 3, 23),
        ("farol", "bambu", 0, 2),
        ("ruinas", "dioneia", 0, 0),
        ("vila", "arqueiro", 0, 4),
        ("neon", "hortela", 3, 1),
    ] {
        let cfg = Config {
            mode: "equipes".into(),
            map: map.into(),
            plant: if hero == "arqueiro" { "milho" } else { hero }.into(),
            fighter: "arqueiro".into(),
            side: if hero == "arqueiro" {
                "zombie"
            } else {
                "plant"
            }
            .into(),
            ..Default::default()
        };
        let mut g = Game::new(cfg, 49);
        g.time = 11.;
        g.enemies.clear();
        g.allies.truncate(1);
        g.allies[0].pos = Vec3::new(if hero == "hortela" { 0. } else { -3. }, 0., -1.);
        g.allies[0].hp -= 35.;
        if hero != "hortela" {
            g.allies.clear();
        }
        g.player.pos = Vec3::Z * 4.;
        g.player.yaw = if matches!(hero, "arqueiro" | "melancia") {
            0.43
        } else {
            0.
        };
        g.player.pitch = -0.065;
        g.player.spawn_protection = 0.;
        g.player.ammo = count;
        g.player.aim = if hero == "bambu" { 1. } else { 0. };
        enter(a, g);
        a.profile.settings.reticle = reticle;
        a.controls.mouse(MouseButton::Right, hero == "bambu");
        a.controls.mouse(MouseButton::Left, hero == "arqueiro");
        for (w, h) in [(W, H), (800, 450), (960, 720), (1280, 540)] {
            a.frame(w, h, DT);
            let g = a.game.as_ref().unwrap();
            assert_eq!(g.player.ammo, count);
            capture::save(gl, w, h, path.join(format!("municao-{hero}-{w}x{h}.png")))?;
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        }
        if hero == "arqueiro" {
            for _ in 0..15 {
                a.frame(W, H, DT);
                if a.game.as_ref().unwrap().player.draw > 0.86 {
                    break;
                }
            }
            let g = a.game.as_ref().unwrap();
            assert!(g.player.draw > 0.8 && g.player.reload <= 0.);
            capture::save(gl, W, H, path.join("municao-tensao.png"))?;
        }
        if hero == "milho" || hero == "arqueiro" {
            a.controls.mouse(MouseButton::Left, false);
            tap(a, Key::R);
            a.frame(W, H, DT);
            assert!(a.game.as_ref().unwrap().player.reload > 0.);
            capture::save(gl, W, H, path.join(format!("municao-recarga-{hero}.png")))?;
            for _ in 0..100 {
                a.frame(W, H, DT);
                if a.game.as_ref().unwrap().player.reload <= 0. {
                    break;
                }
            }
            let g = a.game.as_ref().unwrap();
            assert_eq!(g.player.ammo, g.player.clip);
            capture::save(gl, W, H, path.join(format!("municao-pronto-{hero}.png")))?;
            if hero == "milho" {
                let previous = g.player.pitch;
                for (name, pitch) in [
                    ("baixo", -0.49),
                    ("centro", 0.),
                    ("subindo", 0.1),
                    ("cima", 0.32),
                ] {
                    a.game.as_mut().unwrap().player.pitch = pitch;
                    a.frame(W, H, DT);
                    capture::save(gl, W, H, path.join(format!("milho-folhas-{name}.png")))?;
                }
                a.game.as_mut().unwrap().player.pitch = previous;
            }
        }
    }
    Ok(())
}

pub(super) fn allies(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    for (mode, map, side) in [
        ("equipes", "vila", "plant"),
        ("dominio", "neon", "zombie"),
        ("escolta", "farol", "plant"),
    ] {
        let cfg = Config {
            mode: mode.into(),
            map: map.into(),
            side: side.into(),
            ..Default::default()
        };
        let mut g = Game::new(cfg, 49);
        g.time = 11.;
        g.mission.cart.countdown = 0.;
        g.enemies.clear();
        if mode == "dominio" {
            let room = g
                .world
                .rooms
                .iter()
                .find(|r| {
                    g.world.can_stand(Vec3::new(r.x, 0., r.z), 0.33)
                        && !g.sheltered(Vec3::new(r.x, 0., r.z), false)
                })
                .unwrap();
            g.player.pos = Vec3::new(room.x, 0., room.z);
        }
        let wait = g.respawn_delay(true);
        for (z, elapsed) in g.allies.iter_mut().zip([0.1, wait - 2.7, wait - 0.85]) {
            z.hp = 0.;
            z.respawn_wait = wait;
            z.death = elapsed;
        }
        enter(a, g);
        for (w, h) in [(W, H), (960, 720), (1280, 540), (800, 450)] {
            a.frame(w, h, DT);
            capture::save(gl, w, h, path.join(format!("aliados-{map}-{w}x{h}.png")))?;
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        }
        for left in (0..3).rev() {
            for _ in 0..(wait * 60.) as i32 {
                a.frame(W, H, DT);
                let g = a.game.as_ref().unwrap();
                if g.allies.iter().filter(|z| z.hp <= 0.).count() == left {
                    break;
                }
            }
            let g = a.game.as_ref().unwrap();
            assert_eq!(g.allies.iter().filter(|z| z.hp <= 0.).count(), left);
            capture::save(gl, W, H, path.join(format!("aliados-{map}-{left}.png")))?;
        }
        println!("{map}: {side}, {wait}s, 3/2/1/0");
    }
    Ok(())
}

pub(super) fn impulses(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let mut rgb = BufWriter::new(File::create(path.join("impulsos.rgb"))?);
    let mut pcm = BufWriter::new(File::create(path.join("impulsos.pcm"))?);
    a.sound.record_frame(&mut io::sink())?;
    for (map, x, hero, rival, gap, receive) in [
        ("vila", -2., "marujo", "vitoria", 3.40, false),
        ("neon", 0., "coco", "maquinista", 5.6, false),
        ("outono", 2., "mergulhador", "abacaxi", 9.4, false),
        ("deserto", -1., "coco", "marujo", 3.25, true),
        ("ruinas", 1., "hortela", "roqueiro", 6.9, true),
    ] {
        let zombie = data().fighters.iter().any(|r| r.id == hero);
        let cfg = Config {
            mode: "equipes".into(),
            map: map.into(),
            side: if zombie { "zombie" } else { "plant" }.into(),
            fighter: if zombie { hero } else { "marujo" }.into(),
            plant: if zombie { "abacaxi" } else { hero }.into(),
            ..Default::default()
        };
        let mut g = (1..180)
            .map(|n| Game::new(cfg.clone(), n))
            .find(|g| g.enemies.iter().any(|z| z.kind == rival))
            .unwrap();
        g.time = 10.;
        g.events.clear();
        g.allies.clear();
        g.enemies.retain(|z| z.kind == rival);
        g.enemies.truncate(1);
        g.player.pos = Vec3::new(x, 0., 3.6);
        g.player.power_cd = 0.;
        g.player.spawn_protection = 0.;
        g.player.invulnerable = 0.;
        let z = &mut g.enemies[0];
        z.pos = g.player.pos - Vec3::Z * gap;
        z.angle = 0.;
        z.spawn_protection = 0.;
        z.ability = 9.;
        z.cd = if receive { 0.42 } else { 1.25 };
        let look = z.center() - g.eye();
        g.player.yaw = if receive { 0.13 } else { 0. };
        g.player.pitch = look.y.atan2(space::flat(look).length());
        enter(a, g);
        let mut frames = 0;
        let mut strength = 0_f32;
        for frame in 0..84 {
            if !receive {
                let g = a.game.as_mut().unwrap();
                let aim = g.enemies[0].center() - g.eye();
                let yaw = aim.x.atan2(-aim.z) - g.player.yaw;
                g.player.yaw += (yaw.sin().atan2(yaw.cos()) * 0.58).clamp(-0.06, 0.06);
                let pitch = aim.y.atan2(space::flat(aim).length());
                g.player.pitch += ((pitch - g.player.pitch) * 0.35).clamp(-0.025, 0.025);
                a.controls.key(
                    &a.profile.settings,
                    Key::W,
                    hero == "marujo" && frame < 21 && space::flat(aim).length() > 3.85,
                );
            }
            if !receive && frame == 21 {
                if hero == "mergulhador" {
                    tap(a, Key::Q);
                } else {
                    a.controls.mouse(MouseButton::Left, true);
                }
            }
            if frame == 25 {
                a.controls.mouse(MouseButton::Left, false);
            }
            a.frame(W, H, DT);
            let g = a.game.as_ref().unwrap();
            let motion = if receive {
                g.player.impulse
            } else {
                g.enemies[0].impulse
            };
            frames += usize::from(motion.moving());
            strength = strength.max(motion.reaction().length());
            rgb.write_all(&capture::rgb(gl, W, H))?;
            a.sound.record_frame(&mut pcm)?;
        }
        println!("{map} {hero} x {rival}: {frames} quadros, pico {strength:.2}");
        assert!(frames >= 5 && strength > 0.3, "impacto ausente em {map}");
        assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
    }
    Ok(())
}
