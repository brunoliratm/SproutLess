use broto_sim::{data, space::visible_segment, Config, Game, Vec3};

#[test]
fn cross_every_ridge_and_use_its_cover() {
    let maps = data()
        .gardens
        .keys()
        .map(|id| ("defesa", id))
        .chain(data().escorts.keys().map(|id| ("escolta", id)));
    for (mode, name) in maps {
        let g = Game::new(
            Config {
                mode: mode.into(),
                map: name.clone(),
                ..Config::default()
            },
            19,
        );
        let world = &g.world;
        let steps: Vec<_> = world
            .walkable
            .iter()
            .map(|&i| &world.obstacles[i])
            .collect();
        let mut count = 0;
        for (i, trio) in steps.windows(3).enumerate() {
            let (prev, top, next) = (trio[0], trio[1], trio[2]);
            if top.w.min(top.d) < 2. || prev.h >= top.h || next.h >= top.h {
                continue;
            }
            let axis = if prev.w < prev.d { Vec3::X } else { Vec3::Z };
            let side = axis.cross(Vec3::Y);
            let center = Vec3::new(top.x, top.h, top.z);
            let near_top =
                |x: f32, z: f32| (x - top.x).abs() < top.w * 0.5 && (z - top.z).abs() < top.d * 0.5;
            let wall = world
                .obstacles
                .iter()
                .find(|o| {
                    o.base == top.h && (o.h - o.base - 0.92).abs() < 0.001 && near_top(o.x, o.z)
                })
                .unwrap_or_else(|| panic!("{mode} {name}: missing wall at {center:?}"));
            let pier = world
                .obstacles
                .iter()
                .find(|o| {
                    o.base == wall.h && (o.h - top.h - 1.94).abs() < 0.001 && near_top(o.x, o.z)
                })
                .unwrap_or_else(|| panic!("{mode} {name}: missing post at {center:?}"));
            let clear = |x, z, h| {
                let p = Vec3::new(x, top.h + h, z);
                visible_segment(&world.obstacles, p - side, p + side, 0.015)
            };
            assert!(!clear(wall.x, wall.z, 0.6), "{name}: low cover");
            assert!(clear(wall.x, wall.z, 1.4), "{name}: sightline");
            assert!(!clear(pier.x, pier.z, 1.4), "{name}: full cover");

            let exit = |o: &broto_sim::Obstacle| {
                let offset = (Vec3::new(o.x, o.h, o.z) - center).dot(axis);
                center.with_y(0.) + axis * (offset + offset.signum() * (o.w.min(o.d) * 0.5 + 0.9))
            };
            let a = exit(steps[..=i].iter().rev().find(|o| o.h <= 0.24).unwrap());
            let b = exit(steps[i + 2..].iter().find(|o| o.h <= 0.24).unwrap());
            for (mut p, target) in [(a, b), (b, a)] {
                let direction = (target - p).normalize();
                let mut reached = false;
                for _ in 0..(p.distance(target) * 10.).round() as usize {
                    let y = p.y;
                    world.move_player_step(&mut p, direction * 0.1, 0, true);
                    assert!((p.y - y).abs() <= 0.263, "{mode} {name}: {p:?}");
                    reached |= (p.y - top.h).abs() < 0.001;
                }
                assert!(
                    reached && p.distance(target) < 0.06,
                    "{mode} {name}: {p:?} vs {target:?}"
                );
            }
            count += 1;
        }
        assert_eq!(count, if mode == "defesa" { 1 } else { 2 }, "{name}");
    }
}

#[test]
fn approach_and_leave_every_garden_overlook_without_jumping() {
    for name in data().gardens.keys() {
        let g = Game::new(
            Config {
                mode: "defesa".into(),
                map: name.clone(),
                ..Config::default()
            },
            19,
        );
        let world = &g.world;
        let surfaces = || world.walkable.iter().map(|&i| &world.obstacles[i]);
        // Each garden has an open staircase and a hill accessible from both sides.
        let mut entries = 0;
        for step in surfaces().filter(|o| o.h <= 0.24) {
            let center = Vec3::new(step.x, 0., step.z);
            let axis = if step.w < step.d { Vec3::X } else { Vec3::Z };
            let direction = [axis, -axis]
                .into_iter()
                .find(|&dir| world.terrain_height(center + dir * step.w.min(step.d), 0.) > step.h)
                .expect("bottom step must connect to a higher step");
            let start = center - direction * (1.15 + step.w.min(step.d) * 0.5);
            let mut pos = start;
            let mut ticks = 0;
            let mut plateau = 0;
            // Walk at 4.5 m/s, including the last metre onto the landing.
            while ticks < 120 && plateau < 10 {
                let before = pos.y;
                world.move_player_step(&mut pos, direction * 0.1, 0, true);
                let rise = pos.y - before;
                assert!(
                    (-0.001..=0.263).contains(&rise),
                    "{name}: {pos:?}, rise {rise}"
                );
                if rise > 0.001 {
                    plateau = 0;
                } else if pos.y > 1.35 {
                    plateau += 1;
                }
                ticks += 1;
            }
            assert_eq!(
                plateau, 10,
                "{name}: could not climb from {start:?} to {pos:?}"
            );
            assert!((pos - start).dot(direction) > 4., "{name}: {pos:?}");
            assert!(world.can_stand_height(pos, 0.33, 1.8), "{name}: {pos:?}");
            for _ in 0..ticks {
                let before = pos.y;
                world.move_player_step(&mut pos, -direction * 0.1, 0, true);
                let drop = before - pos.y;
                assert!(
                    (-0.001..=0.263).contains(&drop),
                    "{name}: {pos:?}, drop {drop}"
                );
            }
            assert!(pos.distance(start) < 0.01, "{name}: {pos:?} vs {start:?}");
            entries += 1;
        }
        assert_eq!(entries, 3, "{name}");
    }
}
