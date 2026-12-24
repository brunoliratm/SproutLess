//! Reproducible rendering workload. No player profile, AI, audio or vsync.
//! Compare CPU submission time and completion separately on the same device.
use super::*;
use broto_sim::Config;
use std::time::Instant;

impl Scene {
    pub fn benchmark(&mut self) {
        let path = "/tmp/broto-bravo-verificacao";
        std::fs::create_dir_all(path).unwrap();
        self.resize(1280, 720, 1, 0., false);
        let mut game = Game::new(
            Config {
                mode: "equipes".into(),
                ..Default::default()
            },
            19,
        );
        game.events.clear();
        game.pickups.clear();
        game.add_enemy("arqueiro", Vec3::ZERO);
        let roster = [
            "abacaxi",
            "pitaya",
            "coco",
            "milho",
            "arqueiro",
            "apicultor",
            "marujo",
            "geada",
        ];
        assert_eq!(roster.len(), game.allies.len() + game.enemies.len());
        // Center the line on the courtyard, clear of the left building.
        let eye = Vec3::new(0.96, 1.7, 6.3);
        let aim = Vec3::new(eye.x, 1., -1.);
        for (i, z) in game.allies.iter_mut().chain(&mut game.enemies).enumerate() {
            z.kind = roster[i].into();
            z.pos = Vec3::new(eye.x + (i as f32 - 3.5) * 1.39, 0., aim.z);
            assert!(
                broto_sim::space::visible_segment(
                    &game.world.obstacles,
                    eye,
                    z.pos + Vec3::Y,
                    0.13
                ),
                "occluded {}",
                z.kind
            );
            z.angle = 0.;
            z.spawn_protection = 0.;
            z.phase = i as f32;
        }
        for (tag, surge) in [("normal", 0.), ("surto", 3.), ("mapa", 0.)] {
            if tag == "mapa" {
                game.allies.clear();
                game.enemies.clear();
            }
            self.reset_action();
            for z in game.allies.iter_mut().chain(&mut game.enemies) {
                z.surge.remaining = surge;
            }
            let mut cpu = Vec::new();
            let mut total = Vec::new();
            for i in 0..132 {
                game.time = i as f32 / 60.;
                let start = Instant::now();
                self.action_view(&game, eye, aim, 53., 1. / 60.);
                let submitted = start.elapsed().as_micros();
                unsafe { self.g.finish() }
                if i >= 32 {
                    cpu.push(submitted);
                    total.push(start.elapsed().as_micros());
                }
            }
            assert_eq!(unsafe { self.g.get_error() }, gl::NO_ERROR);
            cpu.sort_unstable();
            total.sort_unstable();
            println!(
                "{tag} p50 CPU={} us p50 total={} us p95 total={} us",
                cpu[50], total[50], total[95]
            );
            crate::capture::save(&self.g, 1280, 720, format!("{path}/bench-{tag}.png")).unwrap();
        }
    }
}
