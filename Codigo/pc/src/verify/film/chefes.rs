//! Paired first-person tests. Start within reach while the cannon reloads.
//! From that point the game controls the enemy, the player and collisions.
use super::*;
use crate::paint::{r, CREAM, DEEP, LIME, RED};
use std::f32::consts::FRAC_PI_2;

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let dir = path.join("chefes");
    std::fs::create_dir_all(&dir)?;
    let record = std::env::args().nth(3).as_deref() == Some("gravar");
    let mut rgb = if record {
        Some(BufWriter::new(File::create(dir.join("chefes.rgb"))?))
    } else {
        None
    };
    let mut pcm = if record {
        Some(BufWriter::new(File::create(dir.join("chefes.pcm"))?))
    } else {
        None
    };
    a.sound.record_frame(&mut io::sink())?;
    let mut problems = Vec::new();
    for (stage, (id, escape, lead, map)) in [
        ("almirante", Key::S, 0.48, "ruinas"),
        ("sucata", Key::Space, 0.29, "outono"),
        ("matriarca", Key::D, 0.42, "fungos"),
        ("faroleiro", Key::A, 0.40, "deserto"),
    ]
    .into_iter()
    .enumerate()
    {
        for avoid in [false, true] {
            let mut g = Game::new(
                Config {
                    mode: "infinito".into(),
                    map: map.into(),
                    plant: "milho".into(),
                    ..Default::default()
                },
                17,
            );
            g.time = 8.;
            g.mission.prep = 0.;
            g.mission.wave = stage as u32 + 1;
            g.mission.spawn_in = 10.;
            g.pickups.clear();
            g.enemies.clear();
            g.events.clear();
            let i = g.add_enemy(id, Vec3::new(-1., 0., -1.5));
            let z = &mut g.enemies[i];
            z.angle = FRAC_PI_2;
            z.ability = 7.;
            z.cd = 3.6;
            g.player.pos = Vec3::new(if id == "sucata" { 3.70 } else { 2.69 }, 0., -1.5);
            assert!(g.world.can_stand(z.pos, z.d.radius) && g.world.can_stand(g.player.pos, 0.41));
            g.player.yaw = -FRAC_PI_2;
            g.player.pitch = 0.21;
            g.player.spawn_protection = 0.55;
            let hp = g.player.hp;
            combate::enter(a, g);
            let tag = if avoid { "esquiva" } else { "impacto" };
            let mut start = None;
            let mut hit = None;
            let mut mark = None;
            let mut warned = 0;
            for n in 0..75 {
                let z = &a.game.as_ref().unwrap().enemies[0];
                if avoid && start.is_none() && z.boss_melee && z.wind > 0. && z.wind <= lead {
                    start = Some(n);
                    key(a, escape, true);
                } else if let Some(at) = start {
                    if n == at + 14 {
                        key(a, escape, false);
                    }
                }
                // Follow with the mouse while sidestepping. Don't alter
                // either character's speed or position after the start.
                let g = a.game.as_mut().unwrap();
                let z = &g.enemies[0];
                let aim = z.pos + Vec3::Y * (z.d.height * 0.585) - g.eye();
                let error = aim.x.atan2(-aim.z) - g.player.yaw;
                g.player.yaw += error.sin().atan2(error.cos()) * 0.28;
                g.player.pitch += (aim.y.atan2(space::flat(aim).length()) - g.player.pitch) * 0.28;
                a.frame(W, H, DT);
                let g = a.game.as_ref().unwrap();
                let z = &g.enemies[0];
                if z.wind > 0. && z.boss_melee {
                    if g.in_close_strike(z) {
                        warned += 1;
                    }
                    assert_eq!(
                        *mark.get_or_insert(z.strike_zone().unwrap().0),
                        z.strike_zone().unwrap().0
                    );
                }
                if z.boss_melee && z.attack > 0. && hit.is_none() {
                    hit = Some(n);
                }
                let p = &mut a.paint;
                p.begin(W, H);
                let tint = if avoid { LIME } else { RED };
                let action = if !avoid {
                    "Sem esquiva"
                } else {
                    match escape {
                        Key::S => "Recuo",
                        Key::Space => "Salto",
                        _ => "Passo lateral",
                    }
                };
                let outcome = if hp > g.player.hp {
                    format!("{} de dano", (hp - g.player.hp).round())
                } else {
                    "Sem dano".into()
                };
                let alpha = (((75 - n) as f32) * 0.17).min(1.);
                p.slant(
                    r(31., 116., 202., if hit.is_some() { 68. } else { 37. }),
                    5.,
                    DEEP.a(0.82 * alpha),
                );
                p.title(action, 46., 134., 22., tint.a(alpha));
                if hit.is_some() {
                    p.body(&outcome, 46., 165., 20., CREAM.a(alpha));
                }
                p.finish();
                if n == 24 || hit == Some(n) || hit == Some(n - 6) {
                    capture::save(gl, W, H, dir.join(format!("{id}-{tag}-{n:02}.png")))?;
                }
                if let (Some(frames), Some(sound)) = (&mut rgb, &mut pcm) {
                    frames.write_all(&capture::rgb(gl, W, H))?;
                    a.sound.record_frame(sound)?;
                }
            }
            let damage = hp - a.game.as_ref().unwrap().player.hp;
            println!("{id} {tag} alarm {warned} frames, input {start:?}, contact {hit:?}, damage {damage:.1}");
            if warned == 0 || hit.is_none() || (damage > 0.) == avoid || (avoid && start.is_none())
            {
                problems.push((id, tag));
            }
        }
    }
    if let Some(out) = &mut rgb {
        out.flush()?;
    }
    if let Some(out) = &mut pcm {
        out.flush()?;
    }
    assert!(problems.is_empty(), "Review: {problems:?}");
    Ok(())
}
