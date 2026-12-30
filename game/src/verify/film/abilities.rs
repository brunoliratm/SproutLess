//! Exercise the actual input, simulation and effect pass for each playable hero.
//! Keep the first person and exterior takes on the same deterministic timeline.
use super::*;

const PRESS: usize = 10;
const CAST_FRAMES: usize = 126;
const SURGE_FRAMES: usize = 234;

fn take(id: &str, surge: bool) -> Game {
    let mut g = destaques::stance_game(id);
    // Use a training dummy from the opposing roster. A wounded teammate
    // makes the direction and reach of support powers visible in both takes.
    let mut team = Game::new_exhibition(
        Config {
            mode: "equipes".into(),
            side: g.config.side.clone(),
            ..Default::default()
        },
        37,
    );
    // Keep a passive target. A raised hand shield would hide the pull,
    // frost and projectile impact we are measuring here.
    team.enemies
        .retain(|e| !matches!(e.kind.as_str(), "ferreiro" | "vitoria"));
    team.enemies
        .sort_by_key(|e| broto_sim::melee(&e.kind).is_some());
    let mut dummy = team.enemies.remove(0);
    dummy.pos = g.enemies[0].pos;
    dummy.id = g.enemies[0].id;
    dummy.hp = 6000.;
    dummy.hp_max = dummy.hp;
    dummy.spawn_protection = 0.;
    dummy.angle = 0.;
    g.enemies[0] = dummy;
    if matches!(
        id,
        "hortela" | "lavanda" | "medico" | "cartografo" | "apicultor" | "roqueiro" | "cebola"
    ) || surge && matches!(id, "vitoria" | "maracuja")
    {
        let mut partner = team
            .allies
            .into_iter()
            .find(|other| other.kind != id)
            .unwrap();
        partner.id = 4001;
        partner.pos = g.player.pos + Vec3::new(-1.35, 0., -1.64);
        partner.angle = 2.9;
        partner.hp = partner.hp_max * 0.36;
        partner.spawn_protection = 0.;
        g.allies.push(partner);
    }
    if !surge
        && matches!(
            id,
            "vitoria" | "marujo" | "ferreiro" | "maracuja" | "melancia" | "geada"
        )
    {
        let mut second = team.enemies.remove(0);
        second.id = 4002;
        second.angle = 0.;
        second.hp_max = 6000.;
        second.hp = second.hp_max;
        second.pos = if id == "ferreiro" {
            Vec3::new(-0.74, 0., 4.3)
        } else {
            Vec3::new(-1.55, 0., 1.75)
        };
        second.spawn_protection = 0.;
        g.enemies.push(second);
    }
    if surge {
        g.player.surge.charge = 100.;
    }
    if matches!(id, "hortela" | "medico" | "cuspidor" | "lavanda") {
        g.player.hp *= 0.58;
    }
    if surge
        && (broto_sim::melee(id).is_some()
            || matches!(id, "pimenta" | "geada" | "maquinista" | "milho" | "cebola"))
    {
        g.player.pos.z = 2.1;
        for ally in &mut g.allies {
            ally.pos = g.player.pos + Vec3::new(-1.78, 0., -1.26);
        }
    } else if !surge && id == "maracuja" {
        g.player.pos.z = 2.65;
    }
    if !surge {
        // Leave room beyond the opponent for the end of the dash.
        if matches!(id, "ninja" | "ferreiro" | "cuspidor") {
            g.enemies[0].pos.z = 1.36;
            g.enemies[0].pos.x = 0.42;
        }
        match id {
            "pimenta" => {
                g.player.pos.z = 4.6;
                g.enemies[0].pos.z = 2.45;
            }
            "cuspidor" => g.enemies[0].pos = Vec3::new(-1.05, 0., 3.9),
            "apicultor" => g.enemies[0].pos.x = -3.1,
            "cebola" => g.enemies[0].pos.z = 3.,
            "medico" | "roqueiro" | "hortela" => g.enemies[0].pos.z = -3.,
            _ => {}
        }
        // The rear quarter of the original firing lane is between two
        // market stalls. Translate the entire setup into the open square.
        g.player.pos.z -= 2.3;
        for other in g.allies.iter_mut().chain(&mut g.enemies) {
            other.pos.z -= 2.3;
        }
    }
    g.player.pitch = match id {
        "vitoria" | "melancia" | "lirio" | "bananeira" if !surge => -0.235,
        "coco" | "geada" | "cartografo" if !surge => -0.195,
        "arqueiro" if !surge => -0.36,
        _ => {
            let d = g.enemies[0].center() - g.eye();
            d.y.atan2(space::flat(d).length())
        }
    };
    if !surge && matches!(id, "apicultor" | "cebola") {
        let d = g.allies[0].center() - g.eye();
        g.player.yaw = d.x.atan2(-d.z);
        g.player.pitch = d.y.atan2(space::flat(d).length());
    }
    g
}

fn input(id: &str, n: usize, surge: bool) -> Input {
    let mut keys = Input {
        surge: n == PRESS && surge,
        power: n == PRESS && !surge,
        ..Default::default()
    };
    if surge {
        keys.fire = (29..83).contains(&n) || (103..155).contains(&n) || (175..203).contains(&n);
        if id == "cacau" {
            keys.power = matches!(n, 29 | 88);
            keys.fire &= n > 92;
        }
    } else if matches!(id, "milho" | "bambu" | "maquinista") {
        keys.fire = (29..106).contains(&n);
        keys.power |= id == "milho" && n == 108;
    } else {
        match id {
            "cuspidor" | "cebola" => keys.power |= n == 74,
            "pimenta" => {
                keys.forward = -f32::from((13..31).contains(&n));
                keys.fire = (49..74).contains(&n);
            }
            "pitaya" => {
                keys.side = if n < PRESS {
                    -0.7
                } else {
                    0.56 * f32::from(n < 21)
                };
                keys.forward = f32::from((12..29).contains(&n));
                keys.fire = n == 67;
            }
            "dioneia" => {
                keys.forward = f32::from((14..27).contains(&n));
                keys.power |= matches!(n, 55 | 81);
            }
            "orquidea" => keys.jump_held = (16..70).contains(&n),
            "abacaxi" | "lirio" | "marujo" | "cacau" | "roqueiro" => keys.power |= n == 58,
            _ => {}
        }
    }
    keys
}

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let mode = std::env::args().nth(3).unwrap_or_default();
    let costume = matches!(mode.as_str(), "figurinos" | "gravar-figurinos");
    let dressed = costume || matches!(mode.as_str(), "visuais" | "gravar-visuais");
    let record = matches!(
        mode.as_str(),
        "gravar" | "gravar-visuais" | "gravar-figurinos"
    );
    let ids: Vec<_> = std::env::args().skip(4).collect();
    let output = std::env::var_os("BROTO_TAKES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| path.into());
    std::fs::create_dir_all(&output)?;
    a.scene.resize(W, H, 2, DT, false);
    for hero in data().plants.iter().chain(&data().fighters) {
        let id = hero.id.as_str();
        if !ids.is_empty() && !ids.contains(&hero.id) {
            continue;
        }
        let spec = broto_sim::surge(id);
        println!("{id}\t{}\t{}\t{}", hero.skill, spec.name, spec.description);
        for surge in [false, true] {
            for first in [false, true] {
                if first && mode == "simular" {
                    continue;
                }
                let mut g = take(id, surge);
                if dressed {
                    g.config.skin = if costume {
                        broto_sim::Skin::costume(id)
                    } else {
                        broto_sim::Skin::alternate(id)
                    }
                    .expect("visual do elenco");
                }
                let button = if surge { "c" } else { "q" };
                let view = if first { "jogo" } else { "lado" };
                let label = format!("{id}-{button}-{view}");
                let mut reel = record
                    .then(|| File::create(output.join(format!("{label}.rgb"))).map(BufWriter::new))
                    .transpose()?;
                a.scene.start(&g);
                a.scene.reset_action();
                let start = g.player.pos;
                let mut activated = false;
                let mut intercepted = false;
                let mut absorbed = false;
                let mut tripped = false;
                let frames = if surge { SURGE_FRAMES } else { CAST_FRAMES };
                for n in 0..frames {
                    g.events.clear();
                    if id == "pimenta" && !surge {
                        g.player.pitch = -0.48 * ((n as f32 - 34.) / 14.).clamp(0., 1.);
                    }
                    if !surge && matches!(id, "ninja" | "ferreiro") {
                        let progress = ((n as f32 - 46.) / 35.).clamp(0., 1.);
                        g.player.yaw = 2.86 * progress * progress * (3. - 2. * progress);
                    }
                    if (id == "cacau" && n == if surge { 48 } else { 22 })
                        || (!surge && matches!(id, "apicultor" | "cebola" | "coco") && n == 35)
                    {
                        g.film_countershot(0);
                    }
                    if !surge && id == "cuspidor" {
                        let t = ((n as f32 - 41.) / 22.).clamp(0., 1.);
                        g.player.yaw = -2.7 * t * t * (3. - 2. * t);
                        g.player.pitch = -0.43 * t;
                    }
                    if id == "milho" && !surge {
                        g.player.yaw = 0.34 * ((n.saturating_sub(26) as f32 * 0.086).sin());
                    }
                    if id == "arqueiro" && !surge && n == 37 {
                        g.film_approach(0);
                    }
                    g.step(DT, &input(id, n, surge));
                    if !surge && id == "arqueiro" && !g.artifacts.marks.is_empty() {
                        tripped = true;
                        g.mission.moving = false;
                    }
                    intercepted |= !g.vanguard.swarms.is_empty();
                    absorbed |= g.orchard.guards.iter().any(|guard| guard.layers == 1);
                    activated |= if surge {
                        g.player.surge.active()
                    } else {
                        g.events.iter().any(|e| e.kind == "cast" && e.name == id)
                    };
                    if mode == "simular" {
                        continue;
                    }
                    if first {
                        a.scene
                            .game(&g, DT, &g.events, &a.profile.settings, false, None);
                    } else {
                        let (eye, aim, fov) = if surge || matches!(id, "cacau" | "bambu") {
                            let aim = g.player.pos + Vec3::Y * 1.14;
                            (aim + Vec3::new(2.9, 0.68, -2.9), aim, 46.)
                        } else if matches!(id, "ferreiro" | "ninja") {
                            let aim = start + Vec3::new(0., 0.72, -4.4);
                            (aim + Vec3::new(1.42, 9.85, 4.25), aim, 64.)
                        } else if id == "arqueiro" {
                            let aim = start + Vec3::new(0., 0.83, -4.);
                            (aim + Vec3::new(1.75, 5.38, 5.04), aim, 68.)
                        } else if id == "pitaya" {
                            let aim = start + Vec3::new(0.6, 0.94, -2.9);
                            (aim + Vec3::new(5.65, 4.42, 0.62), aim, 66.)
                        } else if id == "apicultor" {
                            let aim = start + Vec3::new(-1.56, 0.89, -3.71);
                            (aim + Vec3::new(4.96, 1.63, -1.78), aim, 60.)
                        } else {
                            // Look across the open stretch between the stalls,
                            // with the approach, target and impact all in shot.
                            let mut aim = start + Vec3::new(0., 1.05, -3.65);
                            if id == "pimenta" {
                                aim.z += 4.15;
                            }
                            if matches!(
                                id,
                                "maracuja" | "cebola" | "medico" | "hortela" | "roqueiro"
                            ) {
                                aim.z += 2.22;
                            }
                            if matches!(id, "hortela" | "medico" | "roqueiro") {
                                aim += Vec3::new(-0.54, -0.21, 0.65);
                                (aim + Vec3::new(3.62, 2.25, 0.45), aim, 58.)
                            } else if id == "orquidea" {
                                aim += Vec3::new(0., 1.95, 0.7);
                                (aim + Vec3::new(5.9, 1.17, 0.23), aim, 66.)
                            } else {
                                (aim + Vec3::new(4.65, 2.83, 0.23), aim, 60.)
                            }
                        };
                        if !space::visible_segment(&g.world.obstacles, aim, eye, 0.1) {
                            return Err(io::Error::other(format!("{label}: câmera obstruída {n}")));
                        }
                        a.scene.action_camera(&g, eye, aim, fov, DT, true);
                    }
                    if let Some(out) = &mut reel {
                        out.write_all(&capture::rgb(gl, W, H))?;
                    } else if matches!(n, 7 | 11 | 15 | 21 | 32 | 48 | 67 | 90 | 115 | 214 | 230) {
                        capture::save(gl, W, H, output.join(format!("{label}-{n:02}.png")))?;
                    }
                }
                if let Some(out) = &mut reel {
                    out.flush()?;
                }
                if !surge && id == "cebola" && !absorbed {
                    return Err(io::Error::other(format!(
                        "{label}: a proteção não recebeu o disparo"
                    )));
                }
                if !surge && id == "apicultor" && !intercepted {
                    return Err(io::Error::other(format!(
                        "{label}: a colmeia não interceptou o disparo de {}",
                        g.enemies[0].kind
                    )));
                }
                if !surge && id == "arqueiro" && !tripped {
                    return Err(io::Error::other(format!(
                        "{label}: fio sem alerta, alvo em {:?}, fio {:?}",
                        g.enemies[0].pos, g.artifacts.wires
                    )));
                }
                if !surge && id == "dioneia" && (g.buried() || g.player.pos.distance(start) > 0.25)
                {
                    return Err(io::Error::other(format!("{label}: volta incompleta")));
                }
                if !activated {
                    return Err(io::Error::other(format!("{label}: ação não ativada")));
                }
                if surge && g.player.surge.active() {
                    return Err(io::Error::other(format!("{label}: Surto ainda ativo")));
                }
            }
        }
    }
    Ok(())
}
