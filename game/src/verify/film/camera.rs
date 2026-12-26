//! Record the actual training powers, using ordinary input and the battle renderer.
use super::*;

fn look_at(game: &mut Game, target: Vec3) {
    let aim = target - game.eye();
    game.player.yaw = aim.x.atan2(-aim.z);
    game.player.pitch = aim.y.atan2(space::flat(aim).length());
}

fn camera_clearance(game: &Game) -> f32 {
    let p = &game.player;
    let forward = game.forward();
    let right = Vec3::new(p.yaw.cos(), 0., p.yaw.sin());
    let offset = if game.hero.id == "milho" {
        game.sentry_boom()
    } else {
        -forward * 4.2 + right * 1.10 + right.cross(forward) * 0.83
    };
    space::wall_distance(
        &game.world.obstacles,
        game.eye(),
        offset.normalize(),
        offset.length(),
        0.19,
    )
}

fn choose_position(game: &mut Game, case: &str) {
    // Place the demonstrator at a legal training position and face a real
    // target. From this initial fixture, Q and movement follow normal input.
    let targets: Vec<_> = game.alive().map(|z| z.center()).collect();
    if case == "ancora" {
        for x in -6..=6 {
            for z in -6..=6 {
                let p = Vec3::new(x as f32 * 2.5, 0., z as f32 * 2.5);
                if !game.world.can_stand(p, 0.44)
                    || game.alive().any(|a| space::dist(a.pos, p) < 1.8)
                {
                    continue;
                }
                game.player.pos = p;
                game.player.pitch = 0.;
                for i in 0..32 {
                    game.player.yaw = i as f32 * std::f32::consts::TAU / 32.;
                    let preview = game.power_preview();
                    if preview.valid && preview.kind == "tracao" && camera_clearance(game) > 3.8 {
                        return;
                    }
                }
            }
        }
    } else {
        let distances: &[f32] = if case == "puxao" {
            &[8., 10., 6.]
        } else {
            &[4.1, 3.6, 4.5]
        };
        let close_wall = case == "milho-parede";
        for target in targets {
            for &distance in distances {
                for step in 0..40 {
                    let angle = step as f32 * std::f32::consts::TAU / 40.;
                    let p = space::flat(target) - space::direction(angle, 0.) * distance;
                    if !game.world.can_stand(p, 0.44)
                        || game.alive().any(|a| space::dist(a.pos, p) < 1.8)
                    {
                        continue;
                    }
                    game.player.pos = p;
                    look_at(game, target);
                    if !space::visible_segment(&game.world.obstacles, game.eye(), target, 0.025)
                        || case == "milho"
                            && !space::visible_segment(
                                &game.world.obstacles,
                                p + Vec3::Y * 0.8,
                                target,
                                0.025,
                            )
                    {
                        continue;
                    }
                    let arm = camera_clearance(game);
                    if (close_wall && !(0.65..2.6).contains(&arm)) || (!close_wall && arm < 4.25) {
                        continue;
                    }
                    let preview = game.power_preview();
                    if !preview.valid {
                        continue;
                    }
                    if case == "puxao" {
                        // A valid cable may still strike a rival whose feet
                        // are behind a bench. Choose a forecast that allows
                        // the body to actually travel along the ground.
                        if preview.kind != "puxao" {
                            continue;
                        }
                        let Some(target) = game
                            .alive()
                            .find(|z| z.center().distance(preview.center) < 0.001)
                        else {
                            continue;
                        };
                        let Some(&destination) = preview.centers.first() else {
                            continue;
                        };
                        if space::dist(target.pos, destination) < 2.5
                            || !space::clear_path_body(
                                &game.world.obstacles,
                                target.pos,
                                destination,
                                target.d.radius,
                                target.pos.y,
                                target.d.height,
                            )
                        {
                            continue;
                        }
                    }
                    return;
                }
            }
        }
    }
    panic!("Sem posição de treino válida para {case}");
}

pub(super) fn camera(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let mut rgb = BufWriter::new(File::create(path.join("cameras.rgb"))?);
    let mut pcm = BufWriter::new(File::create(path.join("cameras.pcm"))?);
    let dir = path.join("cameras");
    std::fs::create_dir_all(&dir)?;
    let reduced = a.profile.settings.reduced;
    a.sound.record_frame(&mut io::sink())?;
    for (case, hero, frames) in [
        ("orquidea", "orquidea", 114),
        ("milho", "milho", 69),
        ("milho-parede", "milho", 47),
        ("puxao", "mergulhador", 64),
        ("ancora", "mergulhador", 47),
    ] {
        let config = Config {
            mode: "treino".into(),
            plant: hero.into(),
            fighter: hero.into(),
            side: if hero == "mergulhador" {
                "zombie"
            } else {
                "plant"
            }
            .into(),
            map: "outono".into(),
            ..Default::default()
        };
        a.controls = Default::default();
        a.profile.config = config.clone();
        a.profile.settings.reduced = case == "milho-parede";
        a.act(Act::Start);
        let mut game = Game::new(config, 57);
        let kind = if case == "puxao" { "marujo" } else { "bruto" };
        let target = data().zombies.iter().position(|z| z.id == kind).unwrap();
        game.train(target);
        choose_position(&mut game, case);
        game.prepare_navigation();
        a.scene.start(&game);
        a.game = Some(game);
        let mut active = false;
        let mut visible = false;
        let mut displaced = 0.0f32;
        let mut pull = 0.0f32;
        let mut cable_start = None;
        for i in 0..frames {
            if i == 9 {
                tap(a, Key::Q);
            }
            match (case, i) {
                ("orquidea", 13) => key(a, Key::Space, true),
                ("orquidea", 45) => key(a, Key::Space, false),
                ("orquidea", 22) => a.controls.mouse(MouseButton::Left, true),
                ("orquidea", 38) => a.controls.mouse(MouseButton::Left, false),
                ("milho", 23) => a.controls.mouse(MouseButton::Left, true),
                ("milho", 47) => a.controls.mouse(MouseButton::Left, false),
                ("milho", 53) | ("milho-parede", 25) => tap(a, Key::Q),
                _ => {}
            }
            a.frame(W, H, DT);
            let g = a.game.as_ref().unwrap();
            active |= g.ability_camera();
            visible |= a.scene.in_ability_view();
            displaced = displaced.max(a.scene.camera.eye.distance(g.eye()));
            if g.ability_camera() {
                if case == "puxao" {
                    if let Some(at) = g.cable_point() {
                        let start = *cable_start.get_or_insert(at);
                        pull = pull.max(start.distance(at));
                    }
                }
                assert!(space::visible_segment(
                    &g.world.obstacles,
                    g.eye(),
                    a.scene.camera.eye,
                    0.06
                ));
                let (uv, depth) = a.scene.camera.project(g.ability_aim_point());
                if g.sentry_view() {
                    assert_eq!(a.scene.reticle, broto_sim::Vec2::splat(0.5));
                    let lens = g.eye() + g.sentry_boom() * g.sentry_arm();
                    assert!(lens.distance(a.scene.camera.eye) < 0.001);
                } else if depth > 0.045 && a.scene.in_ability_view() {
                    assert!((a.scene.reticle - uv).length() < 0.0001);
                }
            }
            if matches!(i, 5 | 18 | 25)
                || (case == "milho" && i == 50)
                || (case == "orquidea" && i == 37)
                || i + 1 == frames
            {
                capture::save(gl, W, H, dir.join(format!("{case}-{i:03}.png")))?;
            }
            rgb.write_all(&capture::rgb(gl, W, H))?;
            a.sound.record_frame(&mut pcm)?;
        }
        let g = a.game.as_ref().unwrap();
        assert!(active && visible, "{case} não acionou a câmera");
        assert!(
            displaced > if case == "milho-parede" { 0.35 } else { 2.0 },
            "{case}: {displaced}"
        );
        assert!(
            !g.ability_camera() && !a.scene.in_ability_view(),
            "{case} não retornou à primeira pessoa"
        );
        if case == "milho" {
            assert!(g.stats.shots >= 7 && !g.player.stance.active() && g.player.pop_prepare == 0.);
        } else if case == "milho-parede" {
            assert!(g.player.bonus_time == 0. && g.stats.damage == 0.);
        } else if case == "orquidea" {
            assert!(g.stats.shots > 0 && g.player.grounded);
        } else if case == "puxao" {
            assert!(
                pull > 1.0 && g.stats.damage > 0.,
                "puxão de {pull:.2} m; dano {:.0}",
                g.stats.damage
            );
        }
        println!("{case}: câmera afastou {:.2} m e retornou", displaced);
        assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
    }
    a.profile.settings.reduced = reduced;
    rgb.flush()?;
    pcm.flush()
}
