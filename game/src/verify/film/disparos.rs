//! Staged duels use real teams, AI and weapon events. The idle player is
//! cloaked behind the camera so each side must actually acquire the other.
use super::*;
use std::f32::consts::FRAC_PI_2;

fn duel(plant: &str, zombie: &str, gap: f32) -> Game {
    let cfg = Config {
        mode: "equipes".into(),
        map: "vila".into(),
        plant: "pitaya".into(),
        ..Default::default()
    };
    // Consecutive small seeds sample only a few of the opening team plans.
    // Spread them out so both support styles can appear in these duels.
    let mut g = (1u32..=1024)
        .map(|seed| Game::new(cfg.clone(), seed.wrapping_mul(0x9e37_79b9).into()))
        .find(|g| {
            g.allies.iter().any(|z| z.kind == plant) && g.enemies.iter().any(|z| z.kind == zombie)
        })
        .unwrap_or_else(|| panic!("missing duel {plant} / {zombie}"));
    g.allies.retain(|z| z.kind == plant);
    g.enemies.retain(|z| z.kind == zombie);
    g.allies.truncate(1);
    g.enemies.truncate(1);
    g.pickups.clear();
    g.time = 12.;
    g.player.pos = Vec3::new(0.96, 0., 6.3);
    g.player.yaw = 0.;
    g.player.bonus_time = 9.;
    for (z, side) in [(&mut g.allies[0], -1.), (&mut g.enemies[0], 1.)] {
        z.pos = Vec3::new(0.96 + gap * 0.5 * side, 0., -1.);
        z.angle = -FRAC_PI_2 * side;
        z.spawn_protection = 0.;
        z.ability = if z.kind == "bomba" { 0.4 } else { 10. };
        z.cd = if z.ally { 0.52 } else { 0.70 };
    }
    g.prepare_navigation();
    g
}

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let dir = path.join("disparos");
    std::fs::create_dir_all(&dir)?;
    let mut movie = BufWriter::new(File::create(dir.with_extension("rgb"))?);
    let mut pcm = BufWriter::new(File::create(dir.with_extension("pcm"))?);
    a.sound.record_frame(&mut io::sink())?;
    let mut track = crate::audio::Track::new();
    a.scene.resize(W, H, 2, DT, false);
    for (plant, zombie, gap) in [
        ("milho", "maquinista", 7.1),
        ("bambu", "arqueiro", 8.1),
        ("orquidea", "roqueiro", 6.4),
        ("cacau", "bomba", 6.0),
    ] {
        let mut g = duel(plant, zombie, gap);
        a.scene.start(&g);
        a.scene.reset_action();
        let mut shots = [0; 2];
        let mut throws = 0;
        let mut center = Vec3::new(0.96, 1., -1.);
        let mut back = (gap + 2.9) / 1.37;
        for frame in 0..70 {
            g.events.clear();
            g.step(DT, &Input::default());
            let (l, r) = (&g.allies[0], &g.enemies[0]);
            let target = (l.center() + r.center()) * 0.5;
            center = center.lerp(target, 0.20);
            let span = (r.pos - l.pos).abs();
            let fit = (span.x + 2.9) / 1.37 + 0.5 * span.z;
            back += (fit.clamp(5., 13.) - back) * 0.23;
            let eye = center + Vec3::new(0.05, 0.56, back);
            a.scene.action_view(&g, eye, center, 46., DT);
            let mut save = matches!(frame, 1 | 31 | 51 | 67);
            for e in &g.events {
                if !matches!(e.kind.as_str(), "beam" | "launch") {
                    continue;
                }
                for (i, z) in [l, r].into_iter().enumerate() {
                    if e.actor == Some(z.id) {
                        shots[i] += 1;
                        if shots[i] <= 2 {
                            println!("{} {} {} at {frame}", z.kind, e.kind, e.style);
                            save = true;
                        }
                    }
                }
            }
            if g.fields.iter().any(|f| f.thrown.is_some()) {
                if throws == 0 {
                    println!("throw {frame}");
                }
                save |= matches!(throws, 0 | 2 | 3 | 4 | 5 | 8 | 12 | 18 | 22 | 27);
                throws += 1;
            }
            if save {
                capture::save(gl, W, H, dir.join(format!("{plant}-{frame:03}.png")))?;
            }
            movie.write_all(&capture::rgb(gl, W, H))?;
            track.frame(&g, &mut pcm)?;
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        }
        println!("{plant}/{zombie} shots {shots:?}, keg frames {throws}");
        assert!(
            shots.iter().all(|&n| n > 0),
            "{plant}/{zombie} missing shot"
        );
        if zombie == "bomba" {
            assert!(throws > 34);
        }
    }
    pcm.flush()?;
    movie.flush()
}
