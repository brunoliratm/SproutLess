//! Rooted F summons reuse the actor rig. The earth and its exposed feeder
//! roots stay fixed while the plant scans and recoils above them.
use super::*;
use broto_sim::Defense;

fn bed_point(angle: f32, r: f32) -> Vec3 {
    let outline = 0.56 + 0.027 * (angle * 5. + 0.8).sin() + 0.017 * (angle * 9.).cos();
    let height = 0.13 * (1. - r * r).max(0.).powf(1.55) - 0.014;
    let roughness = 0.009 * (r * 17. + (angle * 7.).sin()).sin() * r * (1. - r);
    vec3(
        angle.sin() * outline * r,
        height + roughness,
        angle.cos() * outline * r,
    )
}

pub(super) fn bed() -> Form {
    let mut f = Form::default();
    let dark = swatch(0x65412b);
    let ochre = swatch(0xa27147);
    f.skin(
        56,
        20,
        |angle, t| bed_point(angle, 1. - t),
        |angle, t| {
            let grain = 0.26 * (angle * 12. + t * 30.).sin() * (angle * 17. - t * 22.).cos();
            dark.lerp(ochre, (0.3 + 0.28 * t + grain).clamp(0., 1.))
        },
        0.,
    );

    // Feeder roots emerge at the crown and run down the bank of loose soil.
    // Their tips thin and disappear into the terrain.
    for i in 0..8 {
        let bearing = i as f32 * TAU / 8. + 0.23 * (i as f32 * 2.17).sin();
        let length = 0.86 + 0.13 * (i as f32 * 2.16).cos();
        let root_path = |t: f32| {
            let r = 0.16 + (length - 0.16) * t;
            let angle = bearing + 0.18 * (t * 3. + i as f32).sin() * t;
            (angle, bed_point(angle, r))
        };
        f.skin(
            12,
            16,
            |a, t| {
                let (angle, point) = root_path(t);
                let across = vec3(angle.cos(), 0., -angle.sin());
                let width = 0.038 * (1. - t).powf(0.75) + 0.006;
                point + Vec3::Y * width * (0.24 + 0.72 * a.cos()) - across * width * a.sin()
            },
            |a, t| {
                swatch(0x745133).lerp(swatch(0xc7a46a), 0.25 + 0.45 * t + 0.25 * a.cos().max(0.))
            },
            0.,
        );

        // Small scattered clods interrupt the edge of the mound.
        let angle = bearing + 0.27;
        let r = 0.81 + 0.10 * (bearing * 2.7).sin();
        f.globe(
            bed_point(angle, r) + Vec3::Y * 0.008,
            vec3(0.048, 0.026, 0.037) * (0.85 + 0.24 * bearing.cos()),
            0x684731,
            0xa57a50,
            0.,
        );
    }
    f
}

pub(in crate::scene) struct PlantPose {
    pub(super) id: u64,
    bed: Mat4,
    transform: Mat4,
    pose: Pose,
}

impl PlantPose {
    pub(super) fn new(d: &Defense, t: &Turret, model: &Model) -> Self {
        let rise = smooth((t.age - 0.055) / 0.38);
        let retire = smooth(t.time / 0.30);
        let earth = (smooth(t.age / 0.25) * retire).max(0.003);
        let bounce = 0.065 * smooth((t.age - 0.18) / 0.12) * (1. - smooth((t.age - 0.30) / 0.18));
        let height = ((rise + bounce) * retire).max(0.003);
        let size = 1.32 / model.size.y;
        let scale = vec3(0.64 + 0.36 * rise, 1., 0.64 + 0.36 * rise) * size * height;
        let transform = Mat4::from_scale_rotation_translation(
            scale,
            Quat::from_rotation_y(t.angle),
            // Bury the root crown in the soil. The actor's thin root tips
            // then meet the sloping surface around the centre of the clump.
            t.pos + Vec3::Y * (0.06 * earth),
        );
        let state = State {
            ranged: true,
            windup: 0.68,
            attack: 1. - (t.shot_age / 0.205).clamp(0., 1.),
            attack_side: t.fired_side,
            aim_pitch: 1.65 * t.pitch,
            aim_yaw: 0.05 * t.turn_rate,
            turn: (t.turn_rate / 5.2).clamp(-1., 1.),
            hurt: d.hit.clamp(0., 1.),
            phase: (d.id % 97) as f32 * 0.73,
            ..State::default()
        };
        let pose = model.pose(t.age, &state);
        let bed = Mat4::from_scale_rotation_translation(
            Vec3::splat(earth),
            Quat::from_rotation_y((d.id % 31) as f32 * 0.7),
            t.pos,
        );
        Self {
            id: d.id,
            bed,
            transform,
            pose,
        }
    }

    pub(super) fn muzzles(&self) -> [Vec3; 2] {
        self.pose
            .emitters
            .map(|p| self.transform.transform_point3(p))
    }

    pub(super) fn draw(
        &self,
        shader: &Shader,
        d: &Defense,
        light: Option<Mat4>,
        bed: &Mesh,
        asset: &Asset,
    ) {
        if let Some(light) = light {
            shader.mat("mvp", light * self.bed);
            bed.draw();
            let transform = light * self.transform;
            for (i, local) in self.pose.matrices.iter().enumerate() {
                if local.x_axis.length_squared() >= 0.000001 {
                    shader.mat("mvp", transform * *local);
                    asset.draw_part(i, &self.pose, shader);
                }
            }
        } else {
            shader.int("actor", 0);
            shader.v3("flash", Vec3::ZERO);
            shader.v3("tint", Vec3::ONE);
            shader.mat("model", self.bed);
            bed.draw();

            shader.int("actor", 1);
            let damage = 1. - (d.hp / d.max_hp.max(1.)).clamp(0., 1.);
            let tint = Vec3::ONE.lerp(vec3(0.85, 0.78, 0.62), damage * 0.45);
            let flash = vec3(0.25, 0.10, 0.045) * d.hit.powi(2);
            asset.draw_palette(shader, self.transform, &self.pose, tint, flash);
            shader.v3("tint", Vec3::ONE);
            shader.v3("flash", Vec3::ZERO);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broto_sim::{Config, Input};

    #[test]
    fn animated_sockets_rotate_with_every_rooted_caster_and_recoil() {
        for id in ["abacaxi", "pimenta", "milho", "coco"] {
            let mut game = Game::new(
                Config {
                    plant: id.into(),
                    mode: "treino".into(),
                    ..Default::default()
                },
                41,
            );
            game.world.obstacles.clear();
            game.world.walkable.clear();
            game.enemies.clear();
            game.allies.clear();
            game.pickups.clear();
            game.player.pos = Vec3::ZERO;
            game.player.charge = 100.;
            game.step(
                1. / 60.,
                &Input {
                    sentry: true,
                    ..Input::default()
                },
            );
            let d = game.support_device().unwrap();
            let model = broto_cast::actor(id);
            let mut t = Turret::plant(d.id, vec3(2.1, 1.7, -1.2), d.time, PI);
            t.age = 2.;
            t.shot_age = 0.;
            let release = PlantPose::new(&d, &t, &model);
            let muzzle = release.muzzles();
            for p in muzzle {
                assert!(p.is_finite());
                assert!((0.1..1.6).contains(&(p.y - t.pos.y)), "{id}: {p:?}");
                assert!(p.distance(t.pos) < 1.7);
            }
            if id == "abacaxi" {
                assert!(muzzle[0].distance(muzzle[1]) > 0.4);
            } else {
                assert_eq!(muzzle[0], muzzle[1]);
            }

            t.angle += PI / 2.;
            let turned = PlantPose::new(&d, &t, &model);
            assert_eq!(turned.bed, release.bed);
            for (from, to) in muzzle.into_iter().zip(turned.muzzles()) {
                let expected = t.pos + Quat::from_rotation_y(PI / 2.) * (from - t.pos);
                assert!(expected.distance(to) < 1e-5);
            }

            t.pitch = 0.45;
            let raised = PlantPose::new(&d, &t, &model);
            assert_eq!(raised.bed, release.bed);
            assert!(raised.muzzles()[0].distance(turned.muzzles()[0]) > 0.01);

            t.shot_age = 0.070;
            let recoil = PlantPose::new(&d, &t, &model);
            assert_eq!(recoil.bed, release.bed);
            assert!(recoil.muzzles()[0].distance(raised.muzzles()[0]) > 0.01);
            t.shot_age = 0.25;
            let settled = PlantPose::new(&d, &t, &model);
            t.shot_age = 10.;
            assert_eq!(settled.muzzles(), PlantPose::new(&d, &t, &model).muzzles());

            t.age = 0.02;
            let planted = PlantPose::new(&d, &t, &model);
            assert!(planted.muzzles()[0].distance(t.pos) < 0.05);
            t.age = 2.;
            t.time = 0.01;
            let closed = PlantPose::new(&d, &t, &model);
            assert!(closed.muzzles()[0].distance(t.pos) < 0.05);
        }
    }
}
