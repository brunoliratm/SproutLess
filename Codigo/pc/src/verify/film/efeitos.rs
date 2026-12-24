//! Two local controllers, real impacts and the normal cameras. Keep the
//! other slots inactive so the same collision can be seen from both sides.
use super::*;
use crate::hud::Hud;
use std::f32::consts::FRAC_PI_2;

fn setup(id: &str, status: bool) -> Game {
    let host = Config {
        mode: "equipes".into(),
        side: "zombie".into(),
        fighter: "maquinista".into(),
        map: "vila".into(),
        ..Default::default()
    };
    let rival = Config {
        side: "plant".into(),
        plant: id.into(),
        ..host.clone()
    };
    let mut g = Game::new_lan(host, rival, 37).unwrap();
    let other = g.partner_id().unwrap();
    g.time = 12.;
    g.pickups.clear();
    g.player.pos = Vec3::new(4.02, 0., -1.);
    g.player.yaw = -FRAC_PI_2;
    g.player.pitch = -0.085;
    g.player.spawn_protection = 0.;
    g.player.grounded = true;
    for z in g.allies.iter_mut().chain(&mut g.enemies) {
        if z.id == other {
            z.pos = Vec3::new(-2.09, 0., -1.);
            z.angle = FRAC_PI_2;
            z.spawn_protection = 0.;
        } else {
            z.death = 1.;
            z.hp = 0.;
            z.respawn_wait = 35.;
        }
    }
    g.partner_look(FRAC_PI_2, if status { -0.18 } else { -0.05 });
    g.events.clear();
    g
}

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let out = std::env::var_os("OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| path.join("efeitos"));
    std::fs::create_dir_all(&out)?;
    let proof = std::env::var_os("STILL").is_some();
    let shots = std::env::var("DISPAROS").unwrap_or_default();
    let mut scenes = vec![
        ("bananeira", "vitima"),
        ("bananeira", "lateral"),
        ("maracuja", "vitima"),
        ("bananeira", "reduzido"),
    ];
    let detail = !shots.is_empty() && std::env::var_os("DETALHE").is_some();
    if !shots.is_empty() {
        let view = if detail { "detalhe" } else { "tiro" };
        scenes = shots.split(',').map(|id| (id, view)).collect();
    }
    let dt = if detail { 1. / 120. } else { 1. / 60. };
    a.scene.resize(W, H, 2, dt, false);
    a.sound.record_frame(&mut io::sink())?;
    for (id, view) in scenes {
        let hud_view = matches!(view, "vitima" | "reduzido")
            || (view == "tiro" && std::env::var_os("ALVO").is_some());
        let status = shots.is_empty();
        let mut g = setup(id, status);
        let mut hud = Hud::default();
        a.profile.settings.reduced = view == "reduzido";
        a.scene.start(&g);
        a.scene.reset_action();
        let mut track = crate::audio::Track::new();
        let base = out.join(format!("{id}-{view}"));
        let mut movie: Box<dyn Write> = if proof {
            Box::new(io::sink())
        } else {
            Box::new(BufWriter::new(File::create(base.with_extension("rgb"))?))
        };
        // The half-speed take reuses the normal sound, resampled in editing.
        let mut pcm = if detail {
            None
        } else {
            Some(BufWriter::new(File::create(base.with_extension("pcm"))?))
        };
        let mut first = None;
        let mut slips = 0;
        let count = if status {
            204
        } else if detail {
            112
        } else {
            108
        };
        for n in 0..count {
            g.events.clear();
            let local = Input {
                forward: if status && (43..93).contains(&n) {
                    0.68
                } else {
                    0.
                },
                side: if status && (104..192).contains(&n) {
                    0.98
                } else {
                    0.
                },
                ..Default::default()
            };
            let other = Input {
                power: status && n == 58,
                fire: !status && (28..88).contains(&(if detail { n / 2 } else { n })),
                ..Default::default()
            };
            g.step_lan(dt, &local, &other);
            let update = if status {
                let c = g.player.conditions;
                c.slip_until > g.time || c.pollen_until > g.time
            } else {
                g.events.iter().any(|e| {
                    matches!(e.kind.as_str(), "beam" | "launch" | "chord")
                        && e.actor == g.partner_id()
                })
            };
            if update && first.is_none() {
                first = Some(n);
                println!(
                    "{id} {view} f{n} {:?} {:?}",
                    g.player.pos, g.player.conditions
                );
            }
            slips += g
                .events
                .iter()
                .filter(|e| e.kind == "sound" && e.name == "slip")
                .count();
            if let Some(audio) = &mut pcm {
                track.demonstration(&g, audio)?;
            }
            let key = n == 24
                || n == 52
                || n == 130
                || n == count - 1
                || first.is_some_and(|f| matches!(n - f, 0 | 1 | 2 | 5 | 9 | 15 | 28 | 42));
            if proof && !key {
                continue;
            }
            if hud_view {
                let s = &a.profile.settings;
                a.paint.begin(W, H);
                hud.update(&g, &g.events);
                a.scene.game(&g, dt, &g.events, s, false, None);
                // Empty seats have no respawn badges. LAN needs its slots back before stepping.
                let empty_slots = std::mem::take(&mut g.allies);
                hud.draw(&mut a.paint, &g, &a.scene, s, false);
                g.allies = empty_slots;
                a.paint.finish();
            } else if status {
                let center = Vec3::new(0.9, 1., -1.);
                a.scene.action_camera(
                    &g,
                    center + Vec3::new(0.0, 0.52, 5.71),
                    center,
                    47.,
                    dt,
                    true,
                );
            } else {
                let pos = Vec3::new(-2.09, 1., -1.);
                let t = n as f32 / count as f32;
                let (angle, distance, height) = if detail {
                    let y = match id {
                        "milho" | "lavanda" => 0.34,
                        "cebola" | "hortela" | "medico" | "cartografo" => -0.16,
                        _ => 0.,
                    };
                    (1.01 - 0.25 * t, 3.1, y)
                } else {
                    (0.47 + 0.23 * t, 3.85, 0.)
                };
                let focus = pos + Vec3::new(0.80, height, 0.);
                let eye = pos
                    + Vec3::new(
                        distance * angle.sin(),
                        0.28 + height,
                        distance * angle.cos(),
                    );
                a.scene.action_view(&g, eye, focus, 42., dt);
            }
            if key {
                capture::save(gl, W, H, out.join(format!("{id}-{view}-{n:03}.png")))?;
            }
            if !proof {
                movie.write_all(&capture::rgb(gl, W, H))?;
            }
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        }
        if let Some(mut audio) = pcm {
            audio.flush()?;
        }
        movie.flush()?;
        eprintln!(
            "{id} {view} start={first:?} slips={slips} hp={}",
            g.player.hp
        );
        assert_eq!(
            first,
            Some(if status {
                58
            } else if detail {
                56
            } else {
                28
            }),
            "{id} release timing"
        );
        if status && id == "bananeira" {
            assert_eq!(slips, 1);
        }
    }
    Ok(())
}
