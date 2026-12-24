//! Six-second, silent takes of the seven modes. The game handles combat and
//! objectives. Camera, player inputs and selected approach lanes are scripted.
use super::*;
use std::{env, f32::consts::FRAC_PI_2, path::PathBuf};

const FRAMES: usize = 180;

fn at(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, 0., z)
}

// Use the normal planting input to get both the rig and its firing behavior.
fn plant(g: &mut Game, index: usize, seed: i32) {
    let pot = g.defenses[index].pos;
    for dir in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
        let p = pot - dir * 1.6;
        if !g.world.can_stand(p, 0.4) {
            continue;
        }
        g.player.pos = p;
        g.player.yaw = dir.x.atan2(-dir.z);
        if g.nearby_pot().is_some_and(|d| d.id == g.defenses[index].id) {
            g.step(
                DT,
                &Input {
                    next_target: seed,
                    target_move: true,
                    ..Default::default()
                },
            );
            return;
        }
    }
}

// Give each attacker its own approach to the garden. Keep the usual
// movement, aim and windup. Units that reach their mark can attack from there.
fn garden(g: &mut Game, frame: usize) {
    let core = g.core.pos;
    for (enter, kind, start, goal) in [
        (0, "escudo", at(4.1, 1.65), at(0.75, 1.15)),
        (0, "bruto", at(6.55, -0.85), at(2.1, -0.6)),
        (0, "marujo", at(4.85, -4.6), at(1.45, -3.05)),
        (32, "cuspidor", at(8.45, -4.1), at(5.4, -3.9)),
        (87, "sprinter", at(9.45, 2.9), at(3.2, 2.8)),
    ] {
        if frame == 0 {
            g.add_enemy(kind, core + start);
        } else if let Some(z) = g.enemies.iter_mut().find(|z| z.kind == kind && z.hp > 0.) {
            z.via = Some(core + if frame < enter { start } else { goal });
            z.repath = 7.;
        }
    }
}

// The escorts follow the moving payload in separate lanes. Defenders
// approach from fixed marks on the street, contesting the ring at the end.
fn convoy(g: &mut Game, frame: usize) {
    let c = &g.mission.cart;
    let tracks = [
        (at(-4.45, -0.55), at(-3.65, -0.9), 5, 14),
        (at(-1.65, -2.5), at(-0.7, -2.55), 4, 27),
        (at(1.5, 2.1), at(1.8, 1.85), 6, 43),
        (at(10.6, -2.25), at(8.45, -2.25), 2, 9),
        (at(14., -0.1), at(11.4, -0.2), 1, 42),
        (at(13.25, 2.25), at(10.3, 2.3), 3, 19),
        (at(16., 4.55), at(12.4, 4.1), 0, 69),
    ];
    let (cart, start) = (c.pos, c.start);
    for (i, (from, to, target, fire)) in tracks.into_iter().enumerate() {
        let t = (frame.saturating_sub(i * 6) as f32 / 137.).min(1.);
        let anchor = if i < 3 { cart } else { start };
        let pos = g.world.ground_position(anchor + from.lerp(to, t), 0.4);
        let dt = if frame == 0 { 0. } else { DT };
        g.film_mark(i + 1, pos, dt, target, (fire..fire + 98).contains(&frame));
    }
}

fn teams(g: &mut Game, zone: usize) {
    let center = if g.mode == "dominio" {
        // Start on the home flag and cut to the contested centre.
        g.mission.zones[0].owner = 1;
        g.mission.zones[0].value = 1.;
        g.mission.zones[2].owner = -1;
        g.mission.zones[2].value = -1.;
        g.mission.zones[zone].pos
    } else {
        at(0., -0.75)
    };
    // Keep the near lane open for the player. Stagger the two firing
    // lines in depth so their silhouettes separate as the camera tracks.
    let battle = g.mode == "equipes";
    g.player.pos = center
        + if battle {
            at(-1.1, 3.25)
        } else {
            at(-2.6, 1.35)
        };
    g.player.yaw = FRAC_PI_2;
    for (squad, sign) in [(&mut g.allies, -1.), (&mut g.enemies, 1.)] {
        let positions = if battle {
            [(3.4, -2.9), (1.6, -1.15), (3.55, 0.75), (2.6, 2.45)]
        } else {
            [(3.5, -1.9), (1.65, -0.45), (3.8, 0.68), (2., 1.15)]
        };
        for (bot, (x, z)) in squad.iter_mut().zip(positions) {
            bot.pos = center + at(sign * x, z);
            bot.angle = -sign * FRAC_PI_2;
            bot.spawn_protection = 0.;
        }
    }
}

fn setup(mode: &str, zone: usize) -> Game {
    let (map, hero) = match mode {
        "defesa" => ("ruinas", "milho"),
        "escolta" => ("outono", "bambu"),
        "equipes" => ("vila", "abacaxi"),
        "dominio" => ("neve", "melancia"),
        "infinito" => ("fungos", "milho"),
        "colheita" => ("fazenda", "pimenta"),
        "treino" => ("deserto", "abacaxi"),
        _ => unreachable!(),
    };
    let cfg = Config {
        mode: mode.into(),
        map: map.into(),
        plant: hero.into(),
        ..Config::default()
    };
    let mut g = (1..40)
        .map(|seed| Game::new(cfg.clone(), seed))
        .find(|g| match mode {
            "escolta" => g.mission.cart.attacking,
            "colheita" => g.core.pos.x < 0.,
            _ => true,
        })
        .unwrap();
    g.time = 12.;
    g.pickups.clear();
    g.player.spawn_protection = 0.;
    g.player.grounded = true;
    match mode {
        "defesa" => {
            // Last two pots in the approach to the sprout.
            g.mission.funds = 220;
            plant(&mut g, 0, 0);
            plant(&mut g, 5, 2);
            g.mission.prep = 0.01;
            g.step(DT, &Input::default());
            g.mission.spawn_in = 8.;
            g.player.pos = g.core.pos + at(0., -2.6);
            g.player.yaw = FRAC_PI_2;
        }
        "escolta" => {
            g.film_cast([
                "abacaxi",
                "lavanda",
                "melancia",
                "maquinista",
                "cartografo",
                "cuspidor",
                "geada",
            ]);
            g.mission.cart.countdown = 0.;
            g.player.pos = g.mission.cart.pos + at(-1.35, 2.15);
            g.player.yaw = FRAC_PI_2;
        }
        "equipes" | "dominio" => teams(&mut g, zone),
        "infinito" => {
            g.enemies.clear();
            g.mission.wave = 9;
            g.mission.spawn_in = 8.;
            g.player.pos = at(-0.8, 4.3);
            let boss = g.add_enemy("matriarca", at(-0.8, -2.5));
            g.enemies[boss].angle = 0.;
            g.enemies[boss].ability = 1.4;
            for (kind, x, z) in [
                ("marujo", -2.75, 0.),
                ("escudo", 1.7, -1.4),
                ("cuspidor", -2.3, -3.8),
            ] {
                g.add_enemy(kind, at(x, z));
            }
        }
        "colheita" => {
            let basket = g.core.pos;
            g.player.pos = basket + at(4.8, 0.8);
            g.player.yaw = -FRAC_PI_2;
            g.mission.delivered = 2;
            for (i, (x, z)) in [(2.5, 0.65), (1.5, 1.4), (0.5, 1.)].into_iter().enumerate() {
                g.drops.push(broto_sim::Drop {
                    id: 1000 + i as u64,
                    pos: basket + at(x, z),
                });
            }
            g.enemies.clear();
            for (kind, x, z) in [
                ("marujo", -6., -2.),
                ("escudo", -7., 1.4),
                ("sprinter", -9., -2.),
            ] {
                g.add_enemy(kind, basket + at(x, z));
            }
        }
        "treino" => {
            g.player.pos = at(-1.6, 2.85);
            for (bot, spot) in g
                .enemies
                .iter_mut()
                .zip([at(-3., -1.5), at(0., -3.6), at(3., -1.)])
            {
                bot.pos = spot;
                bot.angle = 0.;
            }
        }
        _ => unreachable!(),
    }
    g
}

fn controls(g: &mut Game, frame: usize) -> Input {
    let mut input = Input::default();
    if g.mode == "colheita" && g.mission.delivered < 5 {
        input.forward = 0.48;
        return input;
    }
    if g.mode == "escolta" {
        let d = g.mission.cart.pos + at(-1.35, 2.15) - g.player.pos;
        let front = space::direction(g.player.yaw, 0.);
        input.forward = (d.dot(front) * 0.9).clamp(-1., 1.);
        input.side = (d.dot(front.cross(Vec3::Y)) * 0.6).clamp(-1., 1.);
    }
    let eye = g.eye();
    let aim = g
        .alive()
        .filter(|z| z.valid() && !z.hidden())
        .filter(|z| space::visible_segment(&g.world.obstacles, eye, z.center(), 0.02))
        .min_by(|a, b| a.pos.distance(eye).total_cmp(&b.pos.distance(eye)))
        .map(|z| z.center() - eye);
    if let Some(d) = aim {
        let diff = d.x.atan2(-d.z) - g.player.yaw;
        let turn = diff.sin().atan2(diff.cos());
        g.player.yaw += (turn * 0.22).clamp(-0.14, 0.14);
        g.player.pitch += (d.y.atan2(space::flat(d).length()) - g.player.pitch) * 0.22;
        input.fire = turn.abs() < 0.29;
        input.power = frame == 48;
    }
    match g.mode.as_str() {
        "escolta" => {
            input.fire &= (24..68).contains(&frame) || frame >= 108;
            input.power = false;
        }
        "treino" => {
            // Short bursts keep multiple targets on the range. Keep the
            // lateral walk inside the camera's foreground for the full take.
            input.fire &= frame % 27 < 9;
            input.power = false;
            input.side = if frame < 96 { 0.11 } else { -0.075 };
        }
        "infinito" => {
            input.side = if frame < 45 {
                -0.21
            } else if frame < 95 {
                0.25
            } else {
                0.
            }
        }
        "equipes" => {
            input.forward = if frame < 32 { 0.2 } else { 0. };
        }
        "dominio" => {
            input.forward = if frame < 24 { 0.38 } else { 0. };
            input.jump = frame == 34;
        }
        _ => {}
    }
    input
}

fn camera(g: &Game, zone: usize, t: f32) -> (Vec3, Vec3, f32) {
    let v = Vec3::new;
    let center = g.core.pos;
    match g.mode.as_str() {
        "defesa" => (
            center + v(-2.3 + 5.4 * t, 5.15 - 2.1 * t, 7.4),
            center + v(3.15 + 0.45 * t, 0.95, -0.75),
            51.,
        ),
        "escolta" => {
            let c = &g.mission.cart;
            (
                c.pos + v(2.3 - 3.1 * t, 5.45 - 2.15 * t, 8.35 - 1.95 * t),
                c.pos + v(1.1 + 0.55 * t, 1., 0.15),
                54.,
            )
        }
        "equipes" => (
            v(2.45 - 4.25 * t, 6.15 - 1.9 * t, 8.6 - 1.2 * t),
            v(0., 0.95, -0.45),
            50.,
        ),
        "dominio" => {
            let p = g.mission.zones[zone].pos;
            let offset = if zone == 0 {
                v(-2.9 + 2.6 * t, 3.8 - 1.3 * t, 5.25)
            } else {
                v(3. - 5. * t, 4.9 - 2.8 * t, -6.35)
            };
            (p + offset, p + Vec3::Y * 1.55, 52.)
        }
        "infinito" => {
            let boss = g.enemies.first().map_or(Vec3::ZERO, |z| z.pos);
            let aim = boss.lerp(g.player.pos, 0.36) + Vec3::Y * 1.42;
            (v(3.93, 3.7 - 2. * t, 5.8 - 3.1 * t), aim, 53.)
        }
        "colheita" => (
            center + v(3.9 - 6.7 * t, 3.55 - 1.9 * t, -5.2),
            center + v(1.7 - 2.6 * t, 0.93, 0.),
            51.,
        ),
        "treino" => (
            v(1.85 - 2.45 * t, 3.7 - 0.85 * t, 6.65),
            v(0., 0.86, 0.35 - 0.6 * t),
            55.,
        ),
        _ => unreachable!(),
    }
}

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let dir = env::var_os("BROTO_TAKES")
        .map(PathBuf::from)
        .unwrap_or_else(|| path.join("modos"));
    std::fs::create_dir_all(&dir)?;
    let only = env::args().nth(3);
    let modes = [
        "defesa", "escolta", "equipes", "dominio", "infinito", "colheita", "treino",
    ];
    if only.as_deref().is_some_and(|id| !modes.contains(&id)) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Modo desconhecido",
        ));
    }
    a.scene.resize(W, H, 2, DT, false);
    for mode in modes {
        if only.as_deref().is_some_and(|id| id != mode) {
            continue;
        }
        let mut movie = BufWriter::new(File::create(dir.join(format!("{mode}.rgb")))?);
        let cuts: &[usize] = if mode == "dominio" {
            &[65, FRAMES - 65]
        } else {
            &[FRAMES]
        };
        for (zone, &frames) in cuts.iter().enumerate() {
            let mut g = setup(mode, zone);
            a.scene.start(&g);
            a.scene.reset_action();
            for n in 0..frames {
                g.events.clear();
                match mode {
                    "defesa" => garden(&mut g, n),
                    "escolta" => convoy(&mut g, n),
                    _ => {}
                }
                let input = controls(&mut g, n);
                g.step(DT, &input);
                let t = n as f32 / (frames - 1) as f32;
                let (eye, target, fov) = camera(&g, zone, t);
                a.scene.action_camera(&g, eye, target, fov, DT, true);
                movie.write_all(&capture::rgb(gl, W, H))?;
                assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
            }
        }
        movie.flush()?;
        println!("{mode}: {FRAMES} frames");
    }
    Ok(())
}
