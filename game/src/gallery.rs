use crate::{
    capture,
    gpu::Device,
    scene::{PortraitForm, Scene},
};
use broto_sim::{data, Skin};
use glam::{vec3, Vec3};
use glow::HasContext;
mod action;
pub use action::action;
pub fn maps(scene: &mut Scene, g: &Device, dir: &str) {
    scene.resize(1280, 720, 2, 0.016, false);
    if std::env::args().nth(2).as_deref() == Some("escolta") {
        escorts(scene, g, dir);
        return;
    }
    if std::env::args().nth(2).as_deref() == Some("entorno") {
        let dir = "/tmp/broto-bravo-verificacao/entorno";
        std::fs::create_dir_all(dir).unwrap();
        gardens(scene, g, dir, true);
        return;
    }
    for m in &data().maps {
        let mut positions = vec![
            (
                "vista".to_string(),
                vec3(10., 39., 31.),
                vec3(0., 0., 2.),
                61.,
            ),
            (
                "rua".to_string(),
                vec3(-0.6, 1.65, 6.15),
                vec3(-3.5, 1.88, -8.),
                71.,
            ),
        ];
        for (i, a) in m.rooms.iter().enumerate() {
            let center = vec3(a.x, 0., a.z);
            let candidate = [
                (1., 1.),
                (-1., 1.),
                (1., -1.),
                (-1., -1.),
                (0., 1.),
                (1., 0.),
            ];
            let start = candidate
                .into_iter()
                .map(|(x, z)| center + vec3(x * (a.w * 0.5 - 1.3), 0., z * (a.d * 0.5 - 1.15)))
                .filter(|&p| m.can_stand(p, 0.47))
                .max_by(|&a, &b| {
                    let score = |p: Vec3| {
                        let l = (center - p).normalize_or_zero();
                        let eye = p + Vec3::Y * 1.6;
                        [-0.58f32, -0.2, 0., 0.2, 0.58]
                            .into_iter()
                            .map(|angle| {
                                broto_sim::space::wall_distance(
                                    &m.obstacles,
                                    eye,
                                    glam::Quat::from_rotation_y(angle) * l,
                                    12.,
                                    0.,
                                )
                            })
                            .sum::<f32>()
                    };
                    score(a).total_cmp(&score(b))
                })
                .unwrap_or(center + Vec3::Z * 0.5);
            positions.push((
                format!("sala{}", i + 1),
                start + vec3(0., 1.56, 0.),
                center + vec3(0., 1.78, 0.),
                74.,
            ));
        }
        for (name, eye, to, angle) in positions {
            scene.still(&m.id, eye, to, angle);
            let error = unsafe { g.get_error() };
            assert_eq!(error, 0);
            capture::save(g, 1280, 720, format!("{dir}/{}-{name}.png", m.id)).unwrap();
        }
        println!("{} err 0x0", m.id);
    }
    escorts(scene, g, dir);
    light_samples(scene, g, dir);
    gardens(scene, g, dir, false);
}

// The exact playable geometry, cart rails, shadows and heightfield. Aerial
// view, both exits, and eye-level pictures from both tactical terraces.
fn escorts(scene: &mut Scene, g: &Device, dir: &str) {
    let selected: Vec<_> = std::env::args().skip(3).collect();
    for theme in &data().maps {
        let id = &theme.id;
        if !selected.is_empty() && !selected.contains(id) {
            continue;
        }
        let match_ = broto_sim::Game::new(
            broto_sim::Config {
                map: theme.id.clone(),
                mode: "equipes".into(),
                ..Default::default()
            },
            19,
        );
        scene.start(&match_);
        scene.action_view(&match_, vec3(0., 54., 27.), vec3(0., 0., 2.4), 55., 0.);
        assert_eq!(unsafe { g.get_error() }, glow::NO_ERROR);
        capture::save(g, 1280, 720, format!("{dir}/{}-equipes.png", theme.id)).unwrap();
        let game = broto_sim::Game::new(broto_sim::Config {
            mode: "escolta".into(),
            map: id.clone(),
            ..Default::default()
        }, 19);
        let world = &game.world;
        let [x, z] = world.half;
        let bases = world.bases.as_ref().unwrap();
        scene.start(&game);
        let mut shot = |view:&str, eye:Vec3, target:Vec3, fov:f32| {
            scene.action_view(&game, eye, target, fov, 0.);
            assert_eq!(unsafe {g.get_error()},glow::NO_ERROR);
            capture::save(g,1280,720,format!("{dir}/{id}-escolta{view}.png")).unwrap();
        };
        let dim = z.max(x * 0.61);
        shot("",vec3(dim*0.135, dim*2.40, dim*1.15),vec3(0.,0.,dim*0.08),54.);
        for (i,room) in bases.iter().enumerate() {
            let sign = if i==0 {1.} else {-1.};
            let p = room.center() + Vec3::X * (sign*(room.w*0.5+0.95));
            let eye = p + Vec3::Y*1.62;
            shot(if i==0 {"-oeste"} else {"-leste"},eye,eye+vec3(sign*11.,0.25,0.),71.);
        }
        let mut n = 0;
        for &index in &world.walkable {
            let platform = &world.obstacles[index];
            if platform.w.min(platform.d) < 4. {continue;}
            let eye = vec3(platform.x, platform.h+1.62, platform.z);
            let target = game.mission.cart.path.iter().map(|w| w.pos + Vec3::Y*1.1)
                .filter(|q| broto_sim::space::visible_segment(&world.obstacles,eye,*q,0.))
                .min_by(|a,b| eye.distance_squared(*a).total_cmp(&eye.distance_squared(*b)))
                .unwrap_or_else(||panic!("{} sem visão da carga",id));
            n+=1;
            shot(&format!("-alto{n}"), eye, target, 73.);
        }
        assert_eq!(n, if data().escorts.contains_key(id) {2} else {0});
        println!("{id}  {:.1} m  {n} mirantes",game.mission.cart.total);
    }
}

fn gardens(scene: &mut Scene, g: &Device, dir: &str, survey: bool) {
    let selected: Vec<_> = std::env::args().skip(3).collect();
    for m in data().maps.iter().filter(|m| data().gardens.contains_key(&m.id)) {
        use broto_sim::{Config, Game};
        if survey && !selected.is_empty() && !selected.contains(&m.id) {
            continue;
        }
        let mut game = Game::new(
            Config {
                mode: "defesa".into(),
                map: m.id.clone(),
                ..Config::default()
            },
            19,
        );
        assert_eq!(game.world.id, format!("defesa-{}", m.id));
        assert_eq!(game.defenses.len(), 6);
        game.time = 1.7;
        let side = game.core.pos.x.signum();
        // Look into the wider arena from above the corner occupied by the broto.
        let eye = game.core.pos + vec3(side * 12., 49., 19.);
        let target = vec3(side * 5., 0., 5.);
        scene.reset_action();
        scene.action_view(&game, eye, target, 64., 0.);
        assert_eq!(unsafe { g.get_error() }, glow::NO_ERROR);
        capture::save(g, 1280, 720, format!("{dir}/{}-defesa.png", m.id)).unwrap();
        let eye = game.core.pos + vec3(-side, 1.64, 1.2);
        scene.action_view(&game, eye, vec3(side * 3., 2.7, 35.), 78., 0.);
        assert_eq!(unsafe { g.get_error() }, glow::NO_ERROR);
        capture::save(g, 1280, 720, format!("{dir}/{}-entorno.png", m.id)).unwrap();
        if survey {
            scene.action_view(&game, vec3(0., 61., 0.1), Vec3::ZERO, 84., 0.);
            assert_eq!(unsafe { g.get_error() }, glow::NO_ERROR);
            capture::save(g, 1280, 720, format!("{dir}/{}-planta.png", m.id)).unwrap();
        }
        println!("{} err 0x0", game.world.id);
    }
}

/// Measure the same moving-character material under the sun and under a
/// roof. Subtract an empty frame to exclude the lightness of the backdrop.
fn light_samples(scene: &mut Scene, g: &Device, dir: &str) {
    use broto_sim::{Config, Game};
    use glow::{PixelPackData, RGBA, UNSIGNED_BYTE};
    let read = || {
        let mut frame = vec![0; 1280 * 720 * 4];
        unsafe {
            g.read_pixels(
                0,
                0,
                1280,
                720,
                RGBA,
                UNSIGNED_BYTE,
                PixelPackData::Slice(Some(&mut frame)),
            )
        };
        frame
    };
    let mut game = Game::new(
        Config {
            mode: "infinito".into(),
            ..Config::default()
        },
        19,
    );
    game.pickups.clear();
    game.events.clear();
    game.time = 1.7;
    let mut levels = Vec::new();
    for (name, location) in [
        ("sol", vec3(2.5, 0., -2.6)),
        ("sombra", vec3(-11., 0., -6.3)),
    ] {
        let eye = location + vec3(-0.65, 1.33, 3.3);
        let focus = location + Vec3::Y * 0.99;
        game.enemies.clear();
        scene.cast_still(&game, eye, focus);
        let bg = read();
        let i = game.add_enemy("marujo", location);
        game.enemies[i].angle = 0.12;
        game.enemies[i].phase = 0.12;
        scene.cast_still(&game, eye, focus);
        let image = read();
        let mut sum = 0.;
        let mut count = 0;
        for (a, b) in image.chunks_exact(4).zip(bg.chunks_exact(4)) {
            if (0..3).any(|i| a[i].abs_diff(b[i]) > 10) {
                sum += a[0] as f64 * 0.213 + a[1] as f64 * 0.715 + a[2] as f64 * 0.072;
                count += 1;
            }
        }
        assert!(count > 10000);
        let mean = sum / count as f64;
        levels.push(mean);
        println!("Marujo, {name}: luma {mean:.1} ({count} pixels de diferença)");
        assert_eq!(unsafe { g.get_error() }, 0);
        capture::save(g, 1280, 720, format!("{dir}/marujo-{name}.png")).unwrap();
    }
    assert!(levels[1] < levels[0] * 0.9 && levels[1] > 28.0);
}
#[derive(Clone, Copy, PartialEq)]
pub enum Portrait {
    Icon,
    Active(PortraitForm, bool, Skin, i32),
    Turntable(Skin, f32),
    Angles,
    Forms,
    Surge,
    Combat,
    Expressions,
}

pub fn cast(scene: &mut Scene) {
    let ids: Vec<_> = std::env::args().skip(2).collect();
    if ids.first().is_some_and(|s| s == "desempenho") {
        return scene.benchmark(1280, 720, "/tmp/broto-bravo-verificacao".as_ref());
    }
    // The UI atlas only needs new icons. The comparison gallery needs
    // both finishes with the same camera, scale and larger source pixels.
    let turntable = match ids.first().map(String::as_str) {
        Some("prova") => 4,
        Some("giro") => 48,
        _ => 0,
    };
    let costumes = turntable > 0 || ids.first().is_some_and(|s| s == "figurinos");
    let catalog = costumes || ids.first().is_some_and(|s| s == "catalogo");
    if catalog || ids.first().is_some_and(|s| s == "retratos-ativos") {
        let size = if catalog { 1024 } else { 384 };
        let path = std::env::var_os("BROTO_TAKES")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "/tmp/broto-bravo-verificacao".into())
            .join("retratos");
        std::fs::create_dir_all(&path).unwrap();
        for (hero, zombie) in data()
            .plants
            .iter()
            .map(|h| (h, false))
            .chain(data().fighters.iter().map(|h| (h, true)))
        {
            if ids.len() > 1 && !ids[1..].contains(&hero.id) {
                continue;
            }
            if turntable > 0 {
                let skin = Skin::costume(&hero.id).expect("figurino");
                for frame in 0..turntable {
                    let yaw = std::f32::consts::TAU * frame as f32 / turntable as f32;
                    let name = format!("{}-{frame:02}.png", skin.portrait(&hero.id));
                    scene.portrait(
                        &hero.id,
                        zombie,
                        path.join(name).to_str().unwrap(),
                        Portrait::Turntable(skin, yaw),
                    );
                }
                continue;
            }
            for &form in PortraitForm::variants(&hero.id) {
                for surge in [false, true] {
                    let suffix = form.suffix(surge);
                    for skin in Skin::choices(&hero.id).expect("visuais do elenco") {
                        if costumes && skin != Skin::costume(&hero.id).unwrap() {
                            continue;
                        }
                        if !catalog && suffix.is_empty() && skin == Skin::Original {
                            continue;
                        }
                        let key = skin.portrait(&hero.id);
                        scene.portrait(
                            &hero.id,
                            zombie,
                            &format!("{}/{key}{suffix}.png", path.display()),
                            Portrait::Active(form, surge, skin, size),
                        );
                    }
                }
            }
        }
        return;
    }
    let (view, path) = match ids.first().map(String::as_str) {
        Some("formas") => (Portrait::Forms, "/tmp/broto-bravo-verificacao/formas"),
        Some("perfis") => (Portrait::Angles, "/tmp/broto-bravo-verificacao/perfis"),
        Some("surtos") => (Portrait::Surge, "/tmp/broto-bravo-verificacao/surtos"),
        Some("combate") => (Portrait::Combat, "/tmp/broto-bravo-verificacao/combate"),
        Some("expressoes") => (
            Portrait::Expressions,
            "/tmp/broto-bravo-verificacao/expressoes",
        ),
        _ => (Portrait::Icon, "/tmp/broto-bravo-verificacao/retratos"),
    };
    let profiles = view != Portrait::Icon;
    std::fs::create_dir_all(path).unwrap();
    if view == Portrait::Surge && ids.len() == 1 {
        let specs: std::collections::BTreeMap<_, _> = data()
            .plants
            .iter()
            .chain(&data().fighters)
            .map(|h| {
                let s = broto_sim::surge(&h.id);
                (
                    &h.id,
                    serde_json::json!({"name":s.name, "seconds":s.seconds, "text":s.description}),
                )
            })
            .collect();
        std::fs::write(
            format!("{path}/dados.json"),
            serde_json::to_vec(&specs).unwrap(),
        )
        .unwrap();
    }
    if !profiles && (ids.is_empty() || ids[0] == "sementes") {
        use broto_sim::{DefenseKind, Game, Input};
        for (next, species, id) in [
            (0, DefenseKind::Bloom, "bromelia"),
            (1, DefenseKind::Dew, "orvalho"),
            (2, DefenseKind::Thorn, "espinheira"),
            (3, DefenseKind::Pepper, "pimenta"),
            (4, DefenseKind::Bamboo, "bambu"),
            (5, DefenseKind::Mint, "hortela"),
        ] {
            let mut game = Game::new(Default::default(), 19);
            game.step(
                0.05,
                &Input {
                    next_target: next,
                    target_move: true,
                    ..Default::default()
                },
            );
            for _ in 0..4 {
                game.step(0.25, &Input::default());
            }
            assert_eq!(game.defenses[0].kind, species);
            game.defenses.truncate(1);
            scene.seed_portrait(&game, &format!("{path}/vaso-{id}.png"));
        }
    }
    for id in data()
        .plants
        .iter()
        .map(|p| (&p.id, false))
        .chain(data().zombies.iter().map(|z| (&z.id, true)))
    {
        if view == Portrait::Surge && id.1 && !data().fighters.iter().any(|h| h.id == *id.0) {
            continue;
        }
        if ids.len() <= profiles as usize || ids.contains(id.0) {
            scene.portrait(id.0, id.1, &format!("{path}/{}.png", id.0), view);
        }
    }
}
