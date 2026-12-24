use broto_sim::{data, Config, Game, Vec3};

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
