//! Silent, continuous action for the landing page. Each cut uses the same
//! simulation from either an external camera or the actual player POV.
use super::*;
use std::{env, path::PathBuf};

const WIDTH: i32 = 1920;
const HEIGHT: i32 = 1080;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Take {
    Summit,
    Canopy,
    Convoy,
    Storm,
    Forge,
    Clash,
}
use Take::*;

const CUTS: [(Take, usize); 6] = [
    (Summit, 136),
    (Forge, 87),
    (Convoy, 145),
    (Canopy, 120),
    (Storm, 115),
    (Clash, 117),
];

fn frame_time(take: Take, n: usize) -> f32 {
    if take == Forge && (48..70).contains(&n) {
        DT / 2.
    } else {
        DT
    }
}

// Positions are in metres relative to the scene origin or the moving cart.
// Each supporting actor has a track, target, fire cue and optional jump.
struct Mark {
    start: (f32, f32),
    end: (f32, f32),
    target: usize,
    fire: usize,
    jump: usize,
}

fn mark(start: (f32, f32), end: (f32, f32), target: usize, fire: usize, jump: usize) -> Mark {
    Mark {
        start,
        end,
        target,
        fire,
        jump,
    }
}

fn tracks(take: Take) -> [Mark; 7] {
    match take {
        Summit => [
            mark((-6.2, -5.93), (-2.2, -5.28), 4, 19, 0),
            mark((-4.6, -3.4), (-0.9, -2.9), 5, 6, 46),
            mark((-6.8, -1.6), (-3.4, -1.3), 6, 38, 0),
            mark((7., -5.9), (2.6, -5.1), 1, 14, 0),
            mark((5.7, -3.7), (1.8, -2.7), 2, 34, 0),
            mark((8.5, -1.7), (4., -1.2), 3, 22, 77),
            mark((7.5, 0.7), (1.4, 0.5), 0, 53, 95),
        ],
        Canopy => [
            mark((-6.8, -1.98), (-4.2, -1.95), 4, 19, 0),
            mark((-5., 0.3), (-2.52, 0.05), 5, 15, 32),
            mark((-6.3, 2.5), (-4.35, 2.72), 6, 23, 0),
            mark((6.5, -1.7), (2.1, -2.03), 1, 17, 38),
            mark((4.7, 0.), (1.8, 0.2), 2, 21, 0),
            mark((3.9, 2.6), (1.2, 2.7), 0, 46, 0),
            mark((7.85, -0.22), (6.8, 1.3), 0, 30, 0),
        ],
        Convoy => [
            mark((10., -2.5), (5.2, -2.55), 4, 17, 61),
            mark((13., 0.2), (7.6, -0.45), 6, 30, 0),
            mark((9.5, 1.35), (4.55, 1.2), 5, 29, 0),
            mark((0.6, -2.1), (2.6, -2.2), 1, 20, 0),
            mark((2.7, 1.), (2.0, 1.15), 3, 51, 49),
            mark((-2.4, -1.3), (-1.4, -1.88), 2, 15, 0),
            mark((-1.8, 2.45), (0.75, 2.9), 0, 97, 0),
        ],
        Forge => [
            mark((-4.9, -5.0), (-1.2, -4.7), 4, 8, 13),
            mark((-8.5, -0.5), (-6.9, -0.5), 5, 3, 0),
            mark((-2.5, -6.6), (0.3, -6.55), 6, 13, 0),
            mark((3.65, -3.00), (2.05, -3.17), 1, 5, 24),
            mark((7.75, -1.06), (7.28, -1.1), 2, 4, 8),
            mark((4.05, -6.6), (4.3, -6.7), 3, 12, 0),
            mark((6.2, -2.1), (4.55, -2.1), 0, 1, 0),
        ],
        Clash => [
            mark((-3.7, -3.8), (-3.25, -2.99), 4, 4, 0),
            mark((-2.9, -1.3), (-1.87, -1.28), 5, 11, 0),
            mark((-3.2, 0.94), (-2.95, 2.0), 6, 7, 0),
            mark((5.1, -3.9), (3.1, -3.1), 1, 9, 45),
            mark((4.7, -1.9), (1.3, -0.92), 2, 26, 0),
            mark((3.2, 0.57), (2.45, 1.21), 3, 13, 0),
            mark((3.1, 3.03), (1.73, 3.45), 0, 46, 13),
        ],
        Storm => unreachable!(),
    }
}

fn setup(take: Take) -> Game {
    let (mode, map, hero, side) = match take {
        Summit => ("dominio", "neve", "milho", "plant"),
        Canopy => ("equipes", "ruinas", "orquidea", "plant"),
        Convoy => ("escolta", "outono", "arqueiro", "zombie"),
        Storm => ("infinito", "fungos", "pimenta", "plant"),
        Forge => ("equipes", "neon", "ferreiro", "zombie"),
        Clash => ("equipes", "vila", "pitaya", "plant"),
    };
    let cfg = Config {
        mode: mode.into(),
        map: map.into(),
        side: side.into(),
        plant: hero.into(),
        fighter: hero.into(),
        ..Config::default()
    };
    let mut g = (1..40)
        .map(|seed| Game::new(cfg.clone(), seed))
        .find(|g| take != Convoy || !g.mission.cart.attacking)
        .unwrap();
    g.time = 12.;
    g.pickups.clear();
    g.player.spawn_protection = 0.;
    g.player.grounded = true;
    g.player.surge.charge = 100.;
    g.player.pos = match take {
        Summit => {
            g.film_cast([
                "bambu",
                "abacaxi",
                "lavanda",
                "maquinista",
                "cuspidor",
                "roqueiro",
                "geada",
            ]);
            g.mission.zones[0].owner = 1;
            g.mission.zones[2].owner = -1;
            Vec3::new(-6.8, 0., 0.6)
        }
        Canopy => {
            g.film_cast([
                "coco",
                "cacau",
                "maracuja",
                "apicultor",
                "bomba",
                "mergulhador",
                "medico",
            ]);
            Vec3::new(-0.98, 0., 2.8)
        }
        Convoy => {
            g.film_cast([
                "ninja",
                "cartografo",
                "cuspidor",
                "melancia",
                "vitoria",
                "hortela",
                "bananeira",
            ]);
            g.mission.cart.countdown = 0.;
            g.mission.cart.start + Vec3::new(14., 0., 3.36)
        }
        Storm => {
            g.enemies.clear();
            g.mission.wave = 9;
            g.mission.spawn_in = 12.;
            let boss = g.add_enemy("matriarca", Vec3::new(0., 0., -3.7));
            g.enemies[boss].ability = 1.05;
            g.enemies[boss].angle = 0.;
            Vec3::new(-0.65, 0., 4.)
        }
        Forge => {
            g.film_cast([
                "maquinista",
                "geada",
                "cartografo",
                "bambu",
                "lavanda",
                "abacaxi",
                "cacau",
            ]);
            Vec3::new(-6.7, 0., -2.1)
        }
        Clash => {
            g.film_cast([
                "cebola", "dioneia", "lirio", "roqueiro", "marujo", "geada", "ferreiro",
            ]);
            Vec3::new(-3.45, 0., 3.)
        }
    };
    g
}

fn ramp(n: usize, from: usize, to: usize) -> f32 {
    (n.saturating_sub(from) as f32 / (to - from) as f32).min(1.)
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// An initial sprint, a short planting step to shoot, then a second push.
// The timing is per lane so the whole squad never stops or turns together.
fn footwork(path: &Mark, i: usize, frame: f32) -> (Vec3, f32) {
    let start = Vec3::new(path.start.0, 0., path.start.1);
    let end = Vec3::new(path.end.0, 0., path.end.1);
    let delay = [0., 6., 12., 3., 1., 10., 0.][i];
    let attack = [0.62, 0.47, 0.78, 0.68, 0.82, 0.6, 0.55][i];
    let length = start.distance(end);
    let first = (length * attack * 8.7).max(14.);
    let second = (length * (1. - attack) * 10.5).max(16.);
    let turn = delay + first + [16., 32., 7., 22., 12., 27., 6.][i];
    let t = attack * ease((frame - delay) / first) + (1. - attack) * ease((frame - turn) / second);
    let mut mark = start.lerp(end, t);
    // Move off the firing line as the other team returns fire.
    let juke = ease((frame - delay - first) / 13.) - ease((frame - turn - 1.) / 17.);
    let flank = ease((frame - turn - second) / 22.) - ease((frame - turn - second - 29.) / 19.);
    mark.z += [0.26, -0.24, 0.49, -0.26, 0.19, -0.28, 0.47][i] * (juke - flank);
    mark.x += if i < 3 { -0.52 } else { 0.52 } * flank;
    (mark, t)
}

fn direct(g: &mut Game, take: Take, n: usize, dt: f32) {
    let c = g.mission.cart.pos;
    let mut input = Input::default();
    if take != Storm {
        let paths = tracks(take);
        let mut frame = n as f32;
        if take == Forge {
            frame -= n.saturating_sub(47).min(22) as f32 * 0.5;
        }
        for (i, path) in paths.iter().enumerate() {
            let (mut pos, t) = footwork(path, i, frame);
            if take == Convoy {
                pos += if i < 3 {
                    g.mission.cart.start + (c - g.mission.cart.start) * t
                } else {
                    c
                };
            }
            pos = g.world.ground_position(pos, 0.38);
            if path.jump > 0 {
                let jump = ((frame - path.jump as f32) / 26.).clamp(0., 1.);
                pos.y += 5.3 * jump * (1. - jump);
            }
            let stop = match (take, i) {
                (Clash, 6) => 58,
                // The back row holds fire as Bóris crosses for the impact.
                (Forge, 1 | 4) => 41,
                _ => usize::MAX,
            };
            let burst = (n.saturating_sub(path.fire) % (38 + i * 2)) < 28;
            let fire = (path.fire..stop).contains(&n) && burst;
            g.film_mark(i + 1, pos, if n == 0 { 0. } else { dt }, path.target, fire);
        }
    }
    let order = match take {
        Storm => [0, 0, 0, 0],
        Summit if n >= 70 => [3, 1, 2, 0],
        Summit | Canopy => [2, 1, 0, 3],
        Convoy => [1, 3, 0, 2],
        _ => [3, 2, 1, 0],
    };
    let target = order.iter().filter_map(|&i| g.enemies.get(i)).find(|bot| {
        bot.valid() && space::visible_segment(&g.world.obstacles, g.eye(), bot.center(), 0.03)
    });
    let mut aim = target.map_or_else(|| g.forward(), |bot| bot.center() - g.eye());
    if let Some(bot) = target.filter(|_| take == Convoy) {
        aim += bot.velocity.clamp_length_max(6.) * (aim.length() / 62.);
    }
    let acquired = target.is_some();
    let yaw = aim.x.atan2(-aim.z);
    let pitch = aim.y.atan2(space::flat(aim).length());
    let p = &mut g.player;
    let turn = yaw - p.yaw;
    p.yaw += turn.sin().atan2(turn.cos()) * if n == 0 { 1. } else { 1. - (-23. * dt).exp() };
    p.pitch = if n == 0 {
        pitch
    } else {
        p.pitch + (pitch - p.pitch) * (1. - (-23. * dt).exp())
    };
    match take {
        Summit => {
            input.forward = 0.48 * (1. - ramp(n, 15, 35));
            input.fire = (36..49).contains(&n) || (86..99).contains(&n) || n > 116;
            input.side = 0.26 * (1. - ramp(n, 11, 31))
                - 0.22 * (ease(ramp(n, 92, 98)) - ease(ramp(n, 111, 119)));
            input.surge = n == 52;
        }
        Canopy => {
            input.power = n == 18;
            input.jump_held = n >= 22;
            input.side = if (30..75).contains(&n) { 0.03 } else { 0. };
            input.fire = n >= 26;
        }
        Convoy => {
            input.fire = (23..50).contains(&n) || n > 75;
            input.side = if (70..104).contains(&n) { 0.13 } else { 0. };
            input.forward = if (24..53).contains(&n) { 0.1 } else { 0. };
        }
        Storm => {
            // Give the boss the middle lane and time the counterattack.
            input.side = if n < 26 {
                0.31
            } else if n < 53 {
                -0.21
            } else {
                0.
            };
            input.forward = if (51..71).contains(&n) { 0.45 } else { 0. };
            input.fire = (38..67).contains(&n) || n >= 83;
            input.surge = n == 79;
            if n >= 80 {
                input.side = -0.22;
            }
        }
        Forge => {
            input.power = n == 4;
            input.fire = (44..76).contains(&n);
        }
        Clash => {
            input.surge = n == 13;
            // Brake before the last opponent steps into the firing lane.
            input.forward = 1. - ramp(n, 5, 14);
            input.fire = n > 30;
        }
    }
    let aligned = g.forward().dot(aim.normalize_or_zero()) > 0.998;
    input.fire &= acquired && aligned;
    g.step(dt, &input);
    // Suppress the player-only health vignette on the HUD-free recording.
    g.player.hurt = 0.;
}

fn shoot(a: &mut App, g: &Game, take: Take, n: usize, dt: f32) {
    let v = Vec3::new;
    let p = g.player.pos + Vec3::Y * 1.1;
    let c = g.mission.cart.pos;
    let (eye, target, fov) = match take {
        Summit if n < 88 => {
            let t = ramp(n, 0, 88);
            let u = (1. - t).powi(2);
            (
                v(-2.25 + 6.0 * u, 4.5 + 8.0 * u, -5.98 + 1.25 * u),
                v(0.7 - 1.1 * t, 0.74, -1.65 + 0.22 * t),
                56. + 4. * u,
            )
        }
        Canopy if n < 64 => {
            let t = ramp(n, 0, 64);
            (
                v(1.22 + 1.68 * t, 1.5 + p.y * 0.59, 6.3 + 0.2 * t),
                v(-0.75 + 1.65 * t, 0.40 + p.y * 0.75, 1.57),
                51.,
            )
        }
        Canopy => {
            let t = ramp(n, 64, 120);
            (
                v(3.4 + 3.2 * t, 8.9 - 1.2 * t, 5.8 - 4.4 * t),
                v(0.2, 1.6, 0.5),
                58.,
            )
        }
        Convoy if n < 54 => {
            let t = ramp(n, 0, 56);
            (
                c + v(4.7 - 3.8 * t, 5.7 - 2.9 * t, 6.32 + 0.35 * t),
                c + v(2.9 - 1.2 * t, 0.96, 0.2),
                54.,
            )
        }
        Convoy if n < 89 => {
            let t = ramp(n, 54, 89);
            (
                p + v(-0.75 + 2.48 * t, 0.07 + 0.64 * t, 3.86 - 0.56 * t),
                p + v(-1.58 - 0.66 * t, 0., -0.18 - 0.26 * t),
                49.,
            )
        }
        Storm if n < 70 => {
            let t = ramp(n, 0, 70);
            let boss = g.enemies[0].pos;
            (
                v(3.82 + 0.69 * t, 2.4 - 1.24 * t, 7.27 - 1.62 * t),
                boss.lerp(p, 0.56 + 0.09 * t) + v(0., 1.21, 0.),
                54.,
            )
        }
        Forge if n < 27 => {
            let t = ramp(n, 0, 27);
            (
                v(-2.95 + 2.8 * t, 0.99 + 0.48 * t, 1.35 + 0.35 * t),
                v(-5.02 + 4.17 * t * t, 1.19, -2.51),
                51. + 10. * t,
            )
        }
        Forge => {
            let t = ramp(n, 27, 87);
            let close = ramp(n, 29, 59);
            let lift = ramp(n, 37, 53) * (1. - ramp(n, 56, 68));
            (
                v(
                    0.23 + 2.84 * close + 0.6 * t,
                    2.2 - 1.09 * close,
                    2.44 - 1.31 * close,
                ),
                v(2.35 + 1.13 * close, 1.29 + 0.47 * lift, -2.18),
                58. - 4. * close + 9. * lift + 2. * ramp(n, 65, 87),
            )
        }
        Clash if n < 55 => {
            let t = ramp(n, 0, 55);
            let lift = g.enemies[3].pos.y;
            (
                v(
                    1.26 - 1.38 * t,
                    3.21 - 1.45 * t + lift * 0.4,
                    8.42 - 1.64 * t + lift * 0.38,
                ),
                v(0.23 + 0.54 * t, 1.36 + lift * 0.41, 2.57),
                52.,
            )
        }
        Clash => {
            let t = ramp(n, 55, 117);
            (
                v(-2.5 - 2.2 * t, 5. + 10. * t, 6.8 + 3.6 * t),
                v(0., 0.82, 0.55),
                51. + 6. * t,
            )
        }
        _ => {
            a.scene
                .game(g, dt, &g.events, &a.profile.settings, false, None);
            return;
        }
    };
    a.scene.action_camera(g, eye, target, fov, dt, true);
}

// Record the closest approach and any wall penetrations while filming. This
// also catches a future layout change even between two storyboard frames.
fn survey(g: &Game, n: usize, closest: &mut (f32, usize, usize, usize), walls: &mut Vec<usize>) {
    let bodies: Vec<_> = std::iter::once((g.player.pos, g.player.down <= 0.))
        .chain(
            g.allies
                .iter()
                .chain(&g.enemies)
                .map(|b| (b.pos, b.hp > 0.)),
        )
        .collect();
    for (i, &(pos, live)) in bodies.iter().enumerate() {
        if !live {
            continue;
        }
        if !g.world.can_stand(pos, 0.4) && !walls.contains(&i) {
            println!("frame {n}: actor {i} near prop at {pos}");
            walls.push(i)
        }
        for (j, &(q, active)) in bodies.iter().enumerate().skip(i + 1) {
            let d = pos.distance(q);
            if active && d < closest.0 {
                *closest = (d, n, i, j);
            }
        }
    }
}

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let dir = env::var_os("BROTO_TAKES")
        .map(PathBuf::from)
        .unwrap_or_else(|| path.join("site"));
    std::fs::create_dir_all(&dir)?;
    let stills = env::args().nth(3).as_deref() == Some("stills");
    let (w, h) = if stills { (960, 540) } else { (WIDTH, HEIGHT) };
    a.scene.resize(w, h, 2, DT, false);
    for (i, (take, frames)) in CUTS.into_iter().enumerate() {
        let mut g = setup(take);
        a.scene.start(&g);
        a.scene.reset_action();
        let mut movie = if stills {
            None
        } else {
            Some(BufWriter::new(File::create(dir.join(format!("{i}.rgb")))?))
        };
        let mut closest = (100., 0, 0, 0);
        let mut walls = vec![];
        for n in 0..frames {
            g.events.clear();
            // Sample the upswing and impact at 60 Hz for a brief half-speed beat.
            let dt = frame_time(take, n);
            direct(&mut g, take, n, dt);
            survey(&g, n, &mut closest, &mut walls);
            shoot(a, &g, take, n, dt);
            if let Some(writer) = &mut movie {
                writer.write_all(&capture::rgb(gl, w, h))?;
            } else if n % 12 == 0
                || n == frames - 1
                || (take == Forge && matches!(n, 56 | 64))
                || (take == Convoy && n == 88)
            {
                capture::save(gl, w, h, dir.join(format!("{i}-{n:03}.png")))?;
            }
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        }
        if !walls.is_empty() || closest.0 < 1.6 || g.player.hp <= 0. {
            return Err(io::Error::other(format!(
                "{take:?}: check cast blocking. Props {walls:?}, closest {closest:?}, player HP {}",
                g.player.hp
            )));
        }
        if let Some(writer) = &mut movie {
            writer.flush()?;
        }
        println!(
            "{take:?} · {} · {frames} frames · closest {closest:?} · hp {:.0} · cargo {:.1}",
            g.world.id, g.player.hp, g.mission.cart.travel
        );
    }
    Ok(())
}

#[test]
fn opening_uses_grounded_strides_and_clear_lanes() {
    let mut failed = vec![];
    for (take, frames) in CUTS {
        let mut g = setup(take);
        let mut closest = (100., 0, 0, 0);
        let mut walls = vec![];
        let (mut strides, mut frozen, mut shots, mut misses) = (0, 0, 0, 0);
        for n in 0..frames {
            let before: Vec<_> = g
                .allies
                .iter()
                .chain(&g.enemies)
                .map(|b| (b.pos, b.grounded(), b.gait()))
                .collect();
            g.events.clear();
            direct(&mut g, take, n, frame_time(take, n));
            survey(&g, n, &mut closest, &mut walls);
            if take == Forge && n == 44 {
                let target = &g.enemies[0];
                assert!(g
                    .vanguard
                    .rushes
                    .iter()
                    .any(|rush| rush.hits.contains(&target.id)));
                assert!(target.pos.z < -5.9, "charge missed the side lane");
            }
            for (bot, (pos, ground, step)) in g.allies.iter().chain(&g.enemies).zip(before) {
                if !ground
                    || !bot.grounded()
                    || bot.hp <= 0.
                    || bot.frozen > 0.
                    // Knockback plays a recoil pose instead of a walking stride.
                    || (bot.impulse.reaction() != Vec3::ZERO && bot.moving < 0.02)
                    || space::flat(bot.pos - pos).length() < 0.016
                {
                    continue;
                }
                if let (Some((phase, ..)), Some((now, ..))) = (step, bot.gait()) {
                    strides += 1;
                    if (phase - now).abs() < 0.0001 {
                        frozen += 1;
                    }
                }
            }
            for e in g.events.iter().filter(|e| e.kind == "beam") {
                shots += 1;
                misses += usize::from(e.missed);
            }
        }
        if take == Forge {
            // A later movement cue must not undo the charge's knockback.
            assert!(g.enemies[0].pos.z < -5.45);
        }
        println!("{take:?} · {strides} moving samples, {frozen} frozen · {shots} rays, {misses} misses · hp {:.0}, damage {:.0}, shots {} · walls {walls:?}, nearest {closest:?}", g.player.hp, g.stats.damage, g.stats.shots);
        if (take != Storm && strides == 0)
            || frozen > 0
            || shots == 0
            || misses > 0
            || !walls.is_empty()
            || closest.0 < 1.6
            || g.player.hp <= 0.
            || g.stats.damage <= 0.
        {
            failed.push(take);
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}
