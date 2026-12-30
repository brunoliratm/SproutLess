//! Deterministic debug capture. The SDL callback runs exactly once per
//! rendered frame, independently of GPU readback and the host's sound card.
use super::*;
use crate::capture;
use broto_sim::{data, space, Config, Game, Input, Vec3};
use std::{
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
    time::{Duration, Instant},
};

const W: i32 = 1280;
const H: i32 = 720;
const DT: f32 = 1. / 30.;
mod abilities;
mod arsenal;
mod camera;
mod chefes;
mod combate;
mod destaques;
mod disparos;
mod efeitos;
mod partidas;
mod escolta;
mod impactos;
mod modos;
mod placar;
mod site;
mod skins;
mod tecidos;

fn tap(a: &mut App, k: Key) {
    key(a, k, true);
    key(a, k, false);
}

fn third_wave(a: &mut App, id: &str) {
    // Skip the earlier kills, keep the real countdown, perk choices and
    // third-wave spawn sequence. No extra enemies in the video.
    let config = Config {
        plant: "milho".into(),
        // Both variants enter night on wave three. Requesting a missing
        // garden would silently photograph the default village instead.
        mode: if data().supports("defesa", id) {
            "defesa"
        } else {
            "infinito"
        }
        .into(),
        map: id.into(),
        ..Default::default()
    };
    a.profile.config = config.clone();
    a.act(Act::Start);
    a.game = Some(Game::new(config, 19));
    assert_eq!(a.game.as_ref().unwrap().config.map, id);
    for wave in 1..=2 {
        prepare_until(a.game.as_mut().unwrap(), 0.012);
        a.frame(W, H, DT);
        let game = a.game.as_mut().unwrap();
        assert_eq!(game.mission.wave, wave);
        game.enemies.clear();
        game.mission.queue.clear();
        a.frame(W, H, DT);
        a.act(Act::Perk(0));
    }
    assert_eq!(a.game.as_ref().unwrap().mission.wave, 3);
}

fn compare(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let record = std::env::args().nth(3).as_deref() == Some("gravar");
    let out = std::env::var_os("BROTO_TAKES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| path.into())
        .join("clima");
    if record {
        std::fs::create_dir_all(&out)?;
    }
    for m in &data().maps {
        third_wave(a, &m.id);
        let game = a.game.as_mut().unwrap();
        // Isolate lighting: match distance, character, camera and pose.
        let forward = (game.core.pos - game.player.pos).normalize();
        let lateral = Vec3::new(-forward.z, 0., forward.x);
        let p = [3.2, 1.5, 0., -1.5]
            .into_iter()
            .flat_map(|distance| {
                [1.75, -1.75, 0.]
                    .map(|offset| game.core.pos + forward * distance + lateral * offset)
            })
            .find(|p| {
                game.world.can_stand(*p, 0.44)
                    && space::clear_path(&game.world.obstacles, game.player.pos, *p, 0.1, 1.2)
            })
            .unwrap_or_else(|| panic!("No room for the lighting target on {}", m.id));
        for phase in ["dia", "noite"] {
            if phase == "noite" {
                game.enemies.clear();
                prepare_until(game, 0.005);
                game.step(0.01, &Input::default());
                game.enemies.clear();
                game.mission.spawn_in = 10.;
                for _ in 0..15 {
                    game.step(0.25, &Input::default());
                }
                assert!(game.night() > 0.99);
            }
            let i = game.add_enemy("marujo", p);
            game.enemies[i].angle = (-forward.x).atan2(-forward.z);
            game.enemies[i].phase = 1.;
            game.events.clear();
            a.scene.resize(W, H, 2, DT, false);
            a.scene
                .game(game, 0., &[], &a.profile.settings, false, None);
            capture::save(gl, W, H, path.join(format!("{phase}-{}.png", m.id)))?;
            if record && phase == "dia" {
                // Keep the simulation still so the ambient motion is easy to inspect.
                let mut rgb = BufWriter::new(File::create(out.join(format!("{}.rgb", m.id)))?);
                let start = game.time;
                let eye = game.eye();
                a.scene.reset_action();
                for frame in 0..90 {
                    let t = frame as f32 * DT;
                    game.time = start + t;
                    let target = eye + forward * 8. + lateral * (t - 1.5);
                    a.scene.action_view(game, eye, target, 59., DT);
                    rgb.write_all(&capture::rgb(gl, W, H))?;
                }
                rgb.flush()?;
                game.time = start;
            }
        }
        assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        println!("{} OK", m.name);
        a.act(Act::Leave);
        a.act(Act::Accept);
    }
    Ok(())
}

// Compare the two approaches and the sight line from every ridge, using
// the actual collision steps instead of a second list of map coordinates.
fn overlooks(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let out = std::env::var_os("BROTO_TAKES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| path.into())
        .join("mirantes");
    std::fs::create_dir_all(&out)?;
    a.scene.resize(W, H, 2, DT, false);
    for (mode, map) in data()
        .gardens
        .keys()
        .map(|id| ("defesa", id))
        .chain(data().escorts.keys().map(|id| ("escolta", id)))
    {
        let g = Game::new(
            Config {
                mode: mode.into(),
                map: map.clone(),
                ..Default::default()
            },
            19,
        );
        a.scene.start(&g);
        if mode == "defesa" && map == "vila" {
            let centre = Vec3::new(1.2, 0., 12.);
            for (name, offset) in [
                ("estrada", Vec3::new(4., 5., -5.8)),
                ("montante", Vec3::new(0.4, 0.93, -4.1)),
                ("jusante", Vec3::new(1.45, 0.66, 3.02)),
            ] {
                a.scene.reset_action();
                a.scene.action_view(&g, centre + offset, centre, 53., DT);
                capture::save(gl, W, H, out.join(format!("vila-{name}.png")))?;
            }
        }
        let steps: Vec<_> = g
            .world
            .walkable
            .iter()
            .map(|&i| &g.world.obstacles[i])
            .collect();
        let mut count = 0;
        for trio in steps.windows(3) {
            let (prev, top, next) = (trio[0], trio[1], trio[2]);
            if top.w.min(top.d) < 2. || prev.h >= top.h || next.h >= top.h {
                continue;
            }
            let axis = if prev.w < prev.d { Vec3::X } else { Vec3::Z };
            let side = axis.cross(Vec3::Y);
            let p = Vec3::new(top.x, top.h, top.z);
            // Some approaches end at a door. Keep the lens on the hill's
            // side of it. In Escort the terraces run between tall roofs.
            let approach =
                space::wall_distance(&g.world.obstacles, p + Vec3::Y, axis, 9.2, 0.) - 0.8;
            let (above, overview) = if mode == "escolta" {
                (
                    axis * 1.65 - side * 2.2 + Vec3::Y * 11.,
                    -axis * 1.8 + side * 2.8 + Vec3::Y * 18.,
                )
            } else {
                (
                    axis * 4.0 - side * 5.4 + Vec3::Y * 7.5,
                    axis * 4.5 - side * 10.5 + Vec3::Y * 12.0,
                )
            };
            for (view, offset) in [
                ("frente", axis * approach + Vec3::Y),
                ("volta", -axis * 7.0 + Vec3::Y * 2.0),
                ("alto", above),
                ("contexto", overview),
                ("rotas", -axis * 3.5 - side * 7. + Vec3::Y * if mode == "escolta" { 32. } else { 22. }),
            ] {
                a.scene.reset_action();
                a.scene
                    .action_view(&g, p + offset, p - Vec3::Y * 0.4, 52., DT);
                capture::save(
                    gl,
                    W,
                    H,
                    out.join(format!("{mode}-{map}-{count}-{view}.png")),
                )?;
            }
            count += 1;
        }
        assert_eq!(count, if mode == "defesa" { 1 } else { 2 }, "{mode}/{map}");
        assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
    }
    Ok(())
}

pub fn run(a: &mut App, gl: &Device) -> io::Result<()> {
    const CAST: [&str; 6] = [
        "melancia", "milho", "dioneia", "arqueiro", "roqueiro", "geada",
    ];
    const HOLD: usize = 90;
    let path = Path::new("/tmp/broto-bravo-verificacao");
    std::fs::create_dir_all(path)?;
    let clip = std::env::args().nth(2).unwrap_or_default();
    let frames = match clip.as_str() {
        "site" => return site::run(a, gl, path),
        "modos" => return modos::run(a, gl, path),
        "habilidades" => return abilities::run(a, gl, path),
        "arsenal" => return arsenal::run(a,gl,path),
        "tecidos" => return tecidos::run(a, gl, path),
        "visuais" => return skins::run(a, gl, path),
        "disparos" => return disparos::run(a,gl,path),
        "efeitos" => return efeitos::run(a,gl,path),
        "partidas" => return partidas::run(a, gl, path),
        "cameras" => return camera::camera(a, gl, path),
        "chefes" => return chefes::run(a, gl, path),
        "posturas" => return destaques::stances(a, gl),
        "empunhaduras" => return destaques::hands(a, gl, &std::env::args().nth(3).unwrap_or_default()),
        "combos" => return destaques::combos(a, gl, &std::env::args().nth(3).unwrap_or_default()),
        "placar" => return placar::placar(a, gl, path),
        "barras" => return combate::barras(a, gl, path),
        "municao" => return combate::ammo(a, gl, path),
        "aliados" => return combate::allies(a, gl, path),
        "impulsos" => return combate::impulses(a, gl, path),
        "desfechos" => return escolta::announcements(a, gl, path),
        "resultado" => return escolta::endings(a, gl, path),
        "impactos" => return impactos::run(a, gl, path),
        "escolta" => return escolta::run(a, gl, path),
        "mapas" => return compare(a, gl, path),
        "mirantes" => return overlooks(a, gl, path),
        "livro" => 300,
        "formas" => CAST.len() * HOLD,
        "surto" => 273,
        "dioneia" => 228,
        "ondas" => 360,
        "trilhos" => 540,
        _ => {
            return Err(io::Error::other(
                "Use filme site, modos, habilidades, arsenal, chefes, combos, empunhaduras, posturas, mapas, mirantes, placar, tecidos, visuais, disparos, cameras, livro, formas, surto, dioneia, impactos, impulsos, aliados, barras, municao, escolta, trilhos, resultado, desfechos ou ondas",
            ))
        }
    };
    let mut rgb = BufWriter::new(File::create(path.join(format!("{clip}.rgb")))?);
    let mut pcm = BufWriter::new(File::create(path.join(format!("{clip}.pcm")))?);
    a.sound.record_frame(&mut io::sink())?;
    if clip == "trilhos" {
        let config = Config {
            mode: "escolta".into(),
            map: "vila".into(),
            plant: "hortela".into(),
            ..Default::default()
        };
        a.profile.config = config.clone();
        a.act(Act::Start);
        let g = Game::new(config, 70911);
        assert!(g.mission.cart.attacking && g.sheltered(g.player.pos, true));
        a.scene.start(&g);
        a.game = Some(g);
    } else if matches!(clip.as_str(), "livro" | "formas") {
        a.act(Act::Go(Page::Book));
        a.menu.age = 1.;
    } else if clip == "surto" {
        // Charge is freely available in Treino. The actual shots, without
        // simulated damage, drive the transitions on a stationary boss.
        a.profile.config = Config {
            plant: "milho".into(),
            mode: "treino".into(),
            map: "outono".into(),
            ..Default::default()
        };
        a.act(Act::Start);
        let g = a.game.as_mut().unwrap();
        g.events.clear();
        g.enemies.clear();
        g.mission.spawn_in = 60.;
        g.player.pos = Vec3::new(-2., 0., 9.);
        let target = Vec3::new(-2., 0., 0.5);
        let j = g.add_enemy("faroleiro", target);
        g.enemies[j].angle = 0.;
        g.mission.training_index = data()
            .zombies
            .iter()
            .position(|z| z.id == "faroleiro")
            .unwrap();
        let to = g.enemies[j].center() - g.eye();
        g.player.pitch = to.y.atan2(space::flat(to).length());
        assert!(space::visible_segment(
            &g.world.obstacles,
            g.eye(),
            g.enemies[j].center(),
            0.05
        ));
    } else if clip == "dioneia" {
        // One stationary practice target, no changes to movement, damage or input.
        a.profile.config = Config {
            plant: "dioneia".into(),
            mode: "treino".into(),
            map: "outono".into(),
            ..Default::default()
        };
        a.act(Act::Start);
        let g = a.game.as_mut().unwrap();
        g.events.clear();
        g.enemies.clear();
        g.mission.spawn_in = 60.;
        g.player.pos = Vec3::new(-2., 0., 17.);
        g.player.pitch = -0.085;
        let target = Vec3::new(-2., 0., -13.7);
        assert!(space::clear_path_body(
            &g.world.obstacles,
            g.player.pos,
            target,
            0.60,
            0.,
            1.9
        ));
        let j = g.add_enemy("bruto", target);
        g.enemies[j].angle = 0.;
        g.enemies[j].phase = 2.;
        g.mission.training_index = data().zombies.iter().position(|z| z.id == "bruto").unwrap();
    } else {
        third_wave(a, "vila");
        prepare_until(a.game.as_mut().unwrap(), 6.63);
        for _ in 0..49 {
            a.frame(W, H, DT);
            a.sound.record_frame(&mut io::sink())?;
        }
    }
    let mut start = Instant::now();
    let mut phases = [false; 3];
    for i in 0..frames {
        if clip == "trilhos" {
            escolta::follow(a, i);
        }
        if clip == "surto" {
            match i {
                8 => key(a, Key::C, true),
                62 => key(a, Key::C, false),
                72 => a.controls.mouse(MouseButton::Left, true),
                245 => a.controls.mouse(MouseButton::Left, false),
                _ => {}
            }
        }
        if clip == "livro" && i % 60 == 0 {
            let id = ["milho", "bambu", "pitaya", "dioneia", "arqueiro"][i / 60];
            let index = if id == "arqueiro" {
                a.act(Act::Side(true));
                data().zombies.iter().position(|z| z.id == id).unwrap()
            } else {
                data().plants.iter().position(|p| p.id == id).unwrap()
            };
            a.act(Act::Pick(index));
            start = Instant::now();
        }
        if clip == "formas" {
            let id = CAST[i / HOLD];
            let frame = i % HOLD;
            if frame == 0 {
                let pick = if let Some(p) = data().plants.iter().position(|p| p.id == id) {
                    p
                } else {
                    if !a.menu.book_zombie {
                        a.act(Act::Side(true));
                    }
                    data().zombies.iter().position(|z| z.id == id).unwrap()
                };
                a.act(Act::Pick(pick));
                start = Instant::now();
            }
            // Use the book's own attack timeline and mapped input. Turn to
            // the archer's flank during the draw so both hands stay in view.
            let t = ((frame as f32 - 22.) / 52.).clamp(0., 1.);
            let pan = t * t * (3. - 2. * t);
            a.menu.turn = if id == "arqueiro" {
                1.14 - 1.23 * pan
            } else {
                -0.23 + 1.14 * pan
            };
            if frame == 32 || frame == 75 {
                key(a, Key::C, frame == 32);
            }
        }
        if clip == "dioneia" {
            // Sweep the camera away from the target after emerging. The
            // second bite lands even beyond the original 50-degree half angle.
            if i >= 150 {
                let blend = |first: i32, last: i32| {
                    let t = ((i as f32 - first as f32) / (last - first) as f32).clamp(0., 1.);
                    t * t * (3. - 2. * t)
                };
                let degrees = 38. * blend(150, 163) + 26. * blend(164, 176) - 64. * blend(181, 198);
                a.game.as_mut().unwrap().player.yaw = degrees.to_radians();
            }
            match i {
                22 => key(a, Key::Q, true),
                59 => key(a, Key::Q, false),
                64 => key(a, Key::W, true),
                136 => key(a, Key::W, false),
                140 => tap(a, Key::Q),
                156 | 175 | 194 => click(a, MouseButton::Left, 640, 360),
                _ => {}
            }
        }
        if clip == "ondas" {
            match i {
                15 | 31 | 47 | 63 | 79 | 95 => tap(a, Key::T),
                107 => tap(a, Key::G),
                279 | 296 | 312 => click(a, MouseButton::Left, 640, 360),
                326 => tap(a, Key::R),
                _ => {}
            }
            if i >= 220 {
                let game = a.game.as_mut().unwrap();
                let eye = game.eye();
                if let Some(aim) = game
                    .alive()
                    .filter(|z| {
                        z.valid()
                            && !z.hidden()
                            && space::visible_segment(&game.world.obstacles, eye, z.center(), 0.025)
                    })
                    .min_by(|a, b| a.pos.distance(eye).total_cmp(&b.pos.distance(eye)))
                    .map(|z| z.center() - eye)
                {
                    let yaw = aim.x.atan2(-aim.z) - game.player.yaw;
                    let x = yaw.sin().atan2(yaw.cos());
                    let y = aim.y.atan2(space::flat(aim).length()) - game.player.pitch;
                    game.player.yaw += (x * 0.14).clamp(-0.047, 0.047);
                    game.player.pitch += (y * 0.14).clamp(-0.025, 0.025);
                }
            }
        }
        let step = if clip == "formas" { i % HOLD } else { i % 60 };
        let now = start + Duration::from_secs_f64(step as f64 / 30.);
        a.frame_at(W, H, DT, now);
        if clip == "formas" && matches!(step, 28 | 49 | 89) {
            let state = a.menu.backdrop(&a.profile).figures[0].state;
            assert_eq!(state.surge, f32::from(step == 49));
        }
        if clip == "surto" {
            let game = a.game.as_ref().unwrap();
            if i == 63 {
                assert!(game.player.surge.active());
            }
            if let Some(z) = game.alive().next() {
                if !phases[z.form as usize] {
                    phases[z.form as usize] = true;
                    println!("{} no quadro {i} com {:.0} de vida", z.stage_name(), z.hp);
                }
            }
            if i + 1 == frames {
                println!(
                    "{} disparos · {:.0} de dano",
                    game.stats.shots, game.stats.damage
                );
                assert_eq!(phases, [true; 3]);
            }
        }
        if clip == "dioneia" {
            let g = a.game.as_ref().unwrap();
            assert_eq!(g.buried(), (59..140).contains(&i));
            if matches!(i, 8 | 94 | 149) {
                assert_eq!(g.bite_in_reach(), i == 149);
            }
            if (70..138).contains(&i) {
                assert!(a.scene.in_tunnel_view());
                assert!(space::visible_segment(
                    &g.world.obstacles,
                    g.eye(),
                    a.scene.camera.eye,
                    0.10
                ));
            }
            if i >= 150 {
                assert!(!a.scene.in_tunnel_view());
                assert!((a.scene.camera.eye - g.eye()).length() < 0.035);
            }
            if i == 181 {
                assert!(g.player.yaw.to_degrees() > 60. && g.stats.damage >= 200.);
            }
            if matches!(
                i,
                8 | 49 | 63 | 94 | 127 | 149 | 160 | 161 | 162 | 164 | 172 | 181
            ) {
                capture::save(gl, W, H, path.join(format!("mordida-{i:03}.png")))?;
            }
            if i + 1 == frames {
                println!(
                    "Túnel {:.2} m, {} mordidas, {:.0} de dano",
                    17. - g.player.pos.z,
                    g.stats.shots,
                    g.stats.damage
                );
                assert!(g.stats.damage >= 250. && g.stats.shots == 3);
            }
        }
        rgb.write_all(&capture::rgb(gl, W, H))?;
        a.sound.record_frame(&mut pcm)?;
    }
    assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
    if clip == "trilhos" {
        let g = a.game.as_ref().unwrap();
        println!(
            "{:.1} m de avanço, {} tiros, {:.1} de apoio, {:.1} de dano",
            g.mission.cart.travel, g.stats.shots, g.stats.assistance, g.stats.damage
        );
        assert!(g.mission.cart.travel > 2. && g.stats.shots > 0);
    }
    if clip == "ondas" {
        let game = a.game.as_ref().unwrap();
        assert!(game.night() > 0.99 && game.stats.shots > 0);
    }
    rgb.flush()?;
    pcm.flush()
}
