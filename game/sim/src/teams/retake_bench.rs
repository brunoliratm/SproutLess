use super::*;

// A scripted player defends the middle with aimed corn bursts. The other side starts
// with four staggered respawns and normal maps, stats, sights and weapons.
#[test]
#[ignore = "144 retomadas simuladas com renascimentos espaçados e Pipô no objetivo"]
fn retake_under_fire() {
    let mut cases = 0;
    let mut isolated = 0;
    for (base, step, delay) in [(39145, 37, 1.62), (8172, 57, 1.90)] {
        for map in &data().maps {
            for (mode, push) in [("dominio", false), ("escolta", false), ("escolta", true)] {
                for seed in 0..2 {
                    let mut g = Game::new(
                        Config {
                            mode: mode.into(),
                            map: map.id.clone(),
                            plant: "milho".into(),
                            difficulty: 2,
                            ..Default::default()
                        },
                        base + seed * step,
                    );
                    let anchor = |g: &Game| {
                        if g.mode == "escolta" {
                            g.mission.cart.pos
                        } else {
                            g.mission.zones[1].pos
                        }
                    };
                    if mode == "escolta" {
                        if g.mission.cart.attacking != push {
                            g.world.obstacles.pop();
                            g.start_escort(push, None);
                        }
                        let c = &mut g.mission.cart;
                        c.countdown = 0.;
                        c.travel = c.total * 0.5;
                        c.index = c.path.partition_point(|w| w.meters <= c.travel);
                        c.pos = c.at(c.travel);
                        *g.world.obstacles.last_mut().unwrap() = c.body();
                        g.mission.captured = 1;
                    } else {
                        let foe = 2 * g.base_index(false);
                        for (i, z) in g.mission.zones.iter_mut().enumerate() {
                            z.owner = if i == foe { -1 } else { 1 };
                            z.value = z.owner as f32;
                        }
                    }
                    g.time = 30.;
                    let obj = anchor(&g);
                    let offset = if mode == "escolta" {
                        -g.exit_direction(true) * 2.4
                    } else {
                        Vec3::ZERO
                    };
                    g.player.pos = g.nearest_open(obj + offset, PLAYER_RADIUS, 1.8);
                    g.player.aim = 1.;
                    g.player.spawn_protection = 0.;
                    for (i, z) in g.enemies.iter_mut().enumerate() {
                        z.hp = 0.;
                        z.death = 0.;
                        z.respawn_wait = 0.5 + ((i + seed as usize) % 4) as f32 * delay;
                    }
                    let mut fire = false;
                    let mut first = [None; 4];
                    let mut paired = 0;
                    let mut cluster = 0;
                    let mut band = 0;
                    let mut actor_samples = 0;
                    let mut damage = 0.;
                    let mut contested = false;
                    let mut retaken = false;
                    let mut at = 0.;
                    let mut faced = [false; 4];
                    for n in 0..45 * 35 {
                        if g.result_left > 0. {
                            break;
                        }
                        if n % 10 == 0 {
                            let origin = g.eye();
                            let target = g
                                .enemies
                                .iter()
                                .filter(|z| {
                                    z.valid()
                                        && !z.hidden()
                                        && !g.sheltered(z.pos, false)
                                        && dist(g.player.pos, z.pos) < 47.
                                        && visible_segment(
                                            &g.world.obstacles,
                                            origin,
                                            z.pos + Vec3::Y * 1.08,
                                            0.03,
                                        )
                                })
                                .min_by(|a, b| {
                                    dist(g.player.pos, a.pos).total_cmp(&dist(g.player.pos, b.pos))
                                });
                            fire = target.is_some();
                            if let Some(z) = target {
                                let delta = z.pos + Vec3::Y * 1.08 - origin;
                                g.player.yaw = delta.x.atan2(-delta.z);
                                g.player.pitch = delta.y.atan2(flat(delta).length());
                            }
                        }
                        let before = g.player.hp;
                        g.events.clear();
                        g.step(
                            1. / 45.,
                            &Input {
                                fire,
                                aim: true,
                                ..Default::default()
                            },
                        );
                        damage += (before - g.player.hp).max(0.);
                        contested |= if mode == "escolta" {
                            g.mission.blocked
                        } else {
                            g.mission.zones[1].blocked
                        };
                        retaken |= if mode == "escolta" {
                            if push {
                                g.mission.cart.defenders >= 2
                            } else {
                                g.mission.cart.travel > g.mission.cart.total * 0.5 + 1.
                            }
                        } else {
                            g.mission.zones[1].owner == -1
                        };
                        if n % 3 != 0 {
                            continue;
                        }
                        let goal = anchor(&g);
                        let t = n as f32 / 45.;
                        let mut engaged = 0;
                        let mut close = 0;
                        for (i, z) in g.enemies.iter().enumerate() {
                            if !z.valid() {
                                continue;
                            }
                            let d = dist(z.pos, goal);
                            let firing =
                                d < 21. && (z.attack > 0. || z.wind > 0.) && z.target.is_some();
                            if d < 9. || firing {
                                first[i].get_or_insert(n);
                                engaged += 1;
                                if z.target == Some(Target::Player) && z.attack > 0. {
                                    faced[i] = true;
                                }
                                if g.enemies
                                    .iter()
                                    .any(|b| b.id != z.id && b.valid() && dist(z.pos, b.pos) < 2.2)
                                {
                                    close += 1;
                                }
                            }
                        }
                        actor_samples += engaged;
                        if engaged >= 1 {
                            band += 1;
                            cluster += close;
                            if engaged >= 2 {
                                paired += 1;
                            }
                        }
                        if retaken && at == 0. {
                            at = t;
                        }
                    }
                    // Compare integer ticks so a gap of exactly two seconds counts as a pair.
                    let mut early: Vec<_> = first.into_iter().flatten().collect();
                    early.sort_unstable();
                    let tick = early.first().copied().unwrap_or(35 * 45);
                    let ticks = early.get(1).copied().unwrap_or(35 * 45) - tick;
                    let one = tick as f32 / 45.;
                    let interval = ticks as f32 / 45.;
                    cases += 1;
                    isolated += usize::from(early.len() < 2 || ticks > 90);
                    println!("RETAKE {} {} {push} {seed} {:.2} {:.2} {} {} {paired} {band} {cluster} {} {damage:.0} {} {at:.1} {} {actor_samples} {delay:.2}",
                  map.id,mode,one,interval,early.len(),faced.into_iter().filter(|v|*v).count(),g.stats.kills,contested as u8,retaken as u8);
                }
            }
        }
    }
    assert_eq!(cases, data().maps.len() * 12);
    println!("Isolados por mais de 2 s ou sem dupla: {isolated}/{cases}");
}
