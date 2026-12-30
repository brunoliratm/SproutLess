//! Recreate a close view of the boundary and a shot that heals an ally.
//! Debug capture only. Use the same gun, simulation and camera as a match.
use super::*;
use broto_sim::Event;

// Compare frames at the same instant, with and without the shot. Use a
// screen-height radius so the protected area doesn't depend on aspect ratio.
fn obscured(base: &[u8], frame: &[u8], uv: broto_sim::Vec2) -> f32 {
    let x = (uv.x * W as f32).round() as i32;
    let y = (uv.y * H as f32).round() as i32;
    let r = (H as f32 * 0.06) as i32;
    let mut changed = 0;
    let mut pixels = 0;
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy > r * r {
                continue;
            }
            if !(0..W).contains(&(x + dx)) || !(0..H).contains(&(y + dy)) {
                continue;
            }
            let i = (((y + dy) * W + x + dx) * 3) as usize;
            pixels += 1;
            if (i..i + 3).any(|k| base[k].abs_diff(frame[k]) > 60) {
                changed += 1;
            }
        }
    }
    assert!(pixels > 0);
    changed as f32 / pixels as f32
}

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let dir = path.join("impactos");
    std::fs::create_dir_all(&dir)?;
    a.scene.resize(W, H, 2, DT, false);
    for (index, x) in [3.23, 3.25, 4.5].into_iter().enumerate() {
        a.scene.still(
            "outono",
            Vec3::new(x, 1.6, 22.25),
            Vec3::new(x, 1.35, 24.),
            71.,
        );
        capture::save(gl, W, H, dir.join(format!("pilar-{index}.png")))?;
    }
    for (label, distance, offset) in [("perto", 1.3, 1.5), ("cura", 4., 0.88), ("longe", 6., -2.)] {
        let mut game = Game::new(
            Config {
                mode: "equipes".into(),
                plant: "lavanda".into(),
                map: "outono".into(),
                ..Config::default()
            },
            5183,
        );
        game.player.pos = Vec3::Z * 4.;
        game.player.yaw = 0.;
        game.player.pitch = 0.;
        game.player.spawn_protection = 0.;
        game.allies.truncate(1);
        game.enemies.truncate(1);
        for z in game.allies.iter_mut().chain(&mut game.enemies) {
            z.spawn_protection = 0.;
            z.cd = 10.;
        }
        game.enemies[0].pos = Vec3::Z * (4. - distance);
        game.allies[0].pos = Vec3::new(offset, 0., 0.);
        game.allies[0].hp -= 40.;
        game.events.clear();
        game.step(
            1. / 60.,
            &Input {
                fire: true,
                ..Input::default()
            },
        );
        assert!(game.stats.damage > 0. && game.stats.assistance > 0.);
        let events = std::mem::take(&mut game.events);
        let beam = events
            .iter()
            .find(|e| e.kind == "beam" && e.style == "lavender_aid")
            .unwrap();
        assert!(beam.gun, "The secondary heal must originate at the muzzle");
        let mut base = Vec::new();
        let hit = Event {
            kind: "explosion".into(),
            color: "#7edbff".into(),
            r: 3.,
            pos: game.eye() + game.forward() * 1.1,
            ..Event::default()
        };
        for (kind, fx) in [
            ("base", &[][..]),
            ("tiro", events.as_slice()),
            ("cura", std::slice::from_ref(beam)),
            ("onda", std::slice::from_ref(&hit)),
        ] {
            a.scene.start(&game);
            for i in 0..6 {
                a.scene.game(
                    &game,
                    DT,
                    if i == 0 { fx } else { &[] },
                    &a.profile.settings,
                    false,
                    None,
                );
                if matches!(i, 0 | 2 | 5) {
                    capture::save(gl, W, H, dir.join(format!("{label}-{kind}-{i}.png")))?;
                    let rgb = capture::rgb(gl, W, H);
                    if kind == "base" {
                        base.push(rgb);
                    } else {
                        let cover = obscured(&base[i / 2], &rgb, a.scene.reticle);
                        println!("{label} {kind} {i} {:.1}%", cover * 100.);
                        assert!(cover < 0.10, "{kind} covers the crosshair area");
                    }
                }
            }
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        }
    }
    // From over the shoulder the aiming point can fall well outside the
    // middle of the viewport. Compare the same pose at impact time.
    let mut game = Game::new(
        Config {
            mode: "treino".into(),
            map: "outono".into(),
            plant: "milho".into(),
            ..Config::default()
        },
        5183,
    );
    game.player.pos = Vec3::Z * 4.;
    game.player.yaw = 0.;
    game.player.pitch = 0.;
    game.player.pop_prepare = 0.65;
    game.enemies.truncate(1);
    game.enemies[0].pos = game.player.pos + game.forward() * 1.6;
    game.enemies[0].spawn_protection = 0.;
    game.world.obstacles.clear();
    let hit = Event {
        kind: "explosion".into(),
        color: "#7edbff".into(),
        r: 3.,
        pos: game.ability_aim_point(),
        ..Event::default()
    };
    let mut base = Vec::new();
    for active in [false, true] {
        a.scene.start(&game);
        for frame in 0..15 {
            let events = if active && frame == 12 {
                std::slice::from_ref(&hit)
            } else {
                &[]
            };
            a.scene
                .game(&game, DT, events, &a.profile.settings, false, None);
        }
        let at = a.scene.reticle;
        assert!(at.distance(broto_sim::Vec2::splat(0.5)) > 0.045, "{at:?}");
        let pixels = capture::rgb(gl, W, H);
        if active {
            let cover = obscured(&base, &pixels, at);
            println!("ombro {at:?} {:.1}%", cover * 100.);
            capture::save(gl, W, H, dir.join("ombro.png"))?;
            assert!(
                cover < 0.10,
                "crosshair displaced, mask stayed in the middle"
            );
        } else {
            base = pixels;
        }
    }
    for mode in ["equipes", "dominio"] {
        a.profile.config = Config {
            mode: mode.into(),
            plant: "lavanda".into(),
            map: "outono".into(),
            ..Config::default()
        };
        a.act(Act::Start);
        for (name, time) in [("inicio", 0.), ("jogo", 3.5), ("meio", 90.)] {
            let g = a.game.as_mut().unwrap();
            g.time = time;
            if time > 20. {
                g.mission.friendly = 15;
                g.mission.hostile = 9;
                if mode == "equipes" {
                    g.mission.remaining = 137.;
                }
            }
            a.frame(W, H, DT);
            capture::save(gl, W, H, dir.join(format!("{mode}-{name}.png")))?;
        }
        a.act(Act::Back);
        a.act(Act::Leave);
        a.act(Act::Accept);
    }
    Ok(())
}
