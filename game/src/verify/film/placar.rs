//! Capture team and solo summaries from real simulation counters.
//! Clocks are shortened to keep the visual fixture inexpensive.
use super::*;
use broto_sim::MatchStats;
use std::collections::BTreeMap;

fn totals(g: &Game) -> BTreeMap<u64, MatchStats> {
    g.match_rows()
        .into_iter()
        .map(|row| (row.id, row.stats))
        .collect()
}

fn capture_summary(a: &mut App, gl: &Device, dir: &Path, name: &str) -> io::Result<()> {
    // The fast-forward simulation reaches the result outside frame(), so the
    // ordinary profile record is invoked once here, still on the test profile.
    let g = a.game.as_mut().unwrap();
    let score = totals(g);
    let games = a.profile.games;
    a.menu.summary = a.profile.record(g);
    while g.result_left > 0. {
        g.step(0.2, &Input::default());
    }
    assert_eq!(totals(g), score, "placar congelado no anúncio");
    a.controls = Default::default();
    a.frame(W, H, DT);
    assert_eq!(a.menu.page, Page::Results);
    for (w, h) in [
        (1280, 720),
        (1152, 720),
        (960, 720),
        (1280, 540),
        (800, 450),
    ] {
        a.frame(w, h, 0.06);
        assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        assert_eq!(a.profile.games, games + 1);
        assert!(a.menu.hits.iter().any(|hit| hit.action == Act::Start));
        assert!(a.menu.hits.iter().any(|hit| hit.action == Act::Back));
        capture::save(gl, w, h, dir.join(format!("{name}-{w}x{h}.png")))?;
    }
    a.act(Act::Back);
    assert!(a.game.is_none() && a.menu.page == Page::Setup);
    Ok(())
}

fn launch(a: &mut App, mode: &str, undead: bool) {
    let cfg = Config {
        mode: mode.into(),
        side: if undead { "zombie" } else { "plant" }.into(),
        plant: "hortela".into(),
        fighter: "roqueiro".into(),
        map: "vila".into(),
        ..Default::default()
    };
    a.profile.config = cfg.clone();
    a.act(Act::Start);
    let mut g = Game::new(cfg, 70929);
    g.prepare_navigation();
    a.scene.start(&g);
    a.game = Some(g);
}

fn pilot(g: &mut Game) -> Input {
    if g.player.down > 0. || g.result_left > 0. {
        return Input::default();
    }
    let eye = g.eye();
    let target = g
        .enemies
        .iter()
        .filter(|e| {
            e.valid()
                && !e.hidden()
                && eye.distance(e.center()) < 26.
                && space::visible_segment(&g.world.obstacles, eye, e.center(), 0.025)
        })
        .min_by(|a, b| {
            eye.distance(a.center())
                .total_cmp(&eye.distance(b.center()))
        });
    let aim = target.map(|e| e.center() - eye);
    let advance = g
        .allies
        .iter()
        .filter(|a| a.valid())
        .max_by(|a, b| {
            eye.distance(a.center())
                .total_cmp(&eye.distance(b.center()))
        })
        .map_or(Vec3::NEG_Z, |a| a.center() - eye);

    let direction = aim.unwrap_or(advance);
    if space::flat(direction).length() > 0.01 {
        g.player.yaw = direction.x.atan2(-direction.z);
        g.player.pitch = direction.y.atan2(space::flat(direction).length());
    }
    Input {
        fire: aim.is_some(),
        forward: if space::flat(direction).length() > 8. {
            1.
        } else {
            0.
        },
        ..Default::default()
    }
}

pub(super) fn placar(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let dir = path.join("placar");
    std::fs::create_dir_all(&dir)?;
    for (mode, undead) in [("equipes", false), ("escolta", true), ("dominio", false)] {
        launch(a, mode, undead);
        let mut first = None;
        let mut swapped = false;
        let mut shortened = false;
        let g = a.game.as_mut().unwrap();
        if mode == "equipes" {
            g.mission.remaining = 42.;
        } else if mode == "escolta" {
            g.mission.remaining = 35.;
        }
        for tick in 0..1000 {
            let input = if mode == "escolta" {
                escolta::follow(a, tick * 6);
                a.controls.step(0.2)
            } else {
                pilot(a.game.as_mut().unwrap())
            };
            let g = a.game.as_mut().unwrap();
            g.events.clear();
            g.step(0.2, &input);
            if g.over.is_some() {
                break;
            }
            if mode == "escolta" {
                if g.result_left > 0. && g.mission.cart.first.is_none() && first.is_none() {
                    first = Some(totals(g));
                    a.frame(W, H, DT);
                    capture::save(gl, W, H, dir.join("escolta-primeira-rodada.png"))?;
                } else if g.mission.cart.first.is_some() && !swapped {
                    assert_eq!(totals(g), first.clone().expect("primeira rodada"));
                    swapped = true;
                    g.mission.remaining = g.mission.remaining.min(35.);
                    a.frame(W, H, DT);
                    capture::save(gl, W, H, dir.join("escolta-troca.png"))?;
                }
            } else if mode == "dominio" && tick >= 250 && !shortened {
                // Approach the usual 150-point finish using the team already
                // ahead. The next real zone tick determines the final result.
                if g.mission.friendly != g.mission.hostile {
                    if g.mission.friendly > g.mission.hostile {
                        g.mission.friendly = 149;
                    } else {
                        g.mission.hostile = 149;
                    }
                    shortened = true;
                }
            }
        }
        let g = a.game.as_ref().unwrap();
        assert!(g.over.is_some(), "{mode} não terminou");
        if let Some(first) = first {
            assert!(swapped);
            for (id, final_score) in totals(g) {
                let earlier = first[&id];
                assert!(final_score.kills >= earlier.kills);
                assert!(final_score.deaths >= earlier.deaths);
                assert!(final_score.damage >= earlier.damage);
                assert!(final_score.support >= earlier.support);
                assert!(final_score.objective >= earlier.objective);
            }
        }
        let rows = g.match_rows();
        assert_eq!(rows.len(), 8);
        assert_eq!(rows.iter().filter(|r| r.friendly).count(), 4);
        assert_eq!(
            rows.iter().map(|r| r.stats.kills).sum::<u32>(),
            rows.iter().map(|r| r.stats.deaths).sum::<u32>()
        );
        if mode == "equipes" {
            for (friendly, expected) in [(true, g.mission.friendly), (false, g.mission.hostile)] {
                assert_eq!(
                    rows.iter()
                        .filter(|r| r.friendly == friendly)
                        .map(|r| r.stats.kills)
                        .sum::<u32>(),
                    expected
                );
            }
        }
        println!(
            "{mode}: {:?}",
            rows.iter()
                .map(|r| (&r.hero.name, r.stats))
                .collect::<Vec<_>>()
        );
        capture_summary(a, gl, &dir, mode)?;
    }

    // A separate solo encounter exercises the grouped opponent list without
    // fabricated teammates or team rows.
    launch(a, "defesa", false);
    let g = a.game.as_mut().unwrap();
    for kind in ["marujo", "marujo", "arqueiro", "roqueiro", "roqueiro"] {
        let i = g.add_enemy(kind, g.player.pos + Vec3::Z * 4.);
        g.enemies[i].spawn_protection = 0.;
        g.hit(i, 10000., false, "gun");
    }
    g.finish(false, "O broto foi destruído.");
    assert!(g.match_rows().is_empty());
    capture_summary(a, gl, &dir, "guardioes")?;
    Ok(())
}
