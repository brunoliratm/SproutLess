//! Light shared by scenery, moving characters and the first-person view.
use super::*;
use crate::{gpu::Texture, paint::hex};
#[cfg(any(not(target_arch = "wasm32"), test))]
use broto_stage::decode_volume;
use broto_stage::{ambient_cell, ambient_size};
use glam::vec3;

// Coverage threshold, wind stretch and drift in sky space. Share the
// same weather between the small, long and defence layouts of a map.
pub(super) fn cloud_layer(level: &str, time: f32) -> Vec3 {
    let (threshold, stretch, speed) = match level.rsplit('-').next().unwrap_or(level) {
        "farol" | "porto" => (0.53, 0.68, 0.026),
        "neve" | "vulcao" => (0.48, 0.81, 0.016),
        "deserto" => (0.63, 0.47, 0.019),
        "neon" | "fungos" => (0.56, 0.60, 0.008),
        "fazenda" | "outono" => (0.54, 0.53, 0.015),
        _ => (0.55, 0.87, 0.013),
    };
    vec3(threshold, stretch, time * speed)
}

// Intact paving, moss and dry litter on the six grassy maps.
fn meadow(level: &str) -> Vec3 {
    match level.rsplit('-').next().unwrap_or(level) {
        "ruinas" => vec3(0.93, 1., 0.15),
        "canais" => vec3(0.86, 0.47, 0.09),
        "outono" => vec3(0.61, 0.17, 0.96),
        "farol" => vec3(0.15, 0.41, 0.34),
        "fazenda" => vec3(0., 0.03, 0.67),
        _ => vec3(0.54, 0.14, 0.08),
    }
}

// Two short, damped impacts. Time comes from the simulation, so a pause,
// an FPS change or a menu transition cannot restart the shake.
pub(super) fn tremor(age: f32) -> f32 {
    let impact = |t: f32| {
        if !(0.0..0.76).contains(&t) {
            return 0.;
        }
        ((t * 48.).sin() + 0.38 * (t * 72.).sin()) * (1. - t / 0.76).powi(3)
    };
    impact(age) + 0.62 * impact(age - 0.31)
}

#[cfg(any(not(target_arch = "wasm32"), test))]
fn baked(id: &str) -> &'static [u8] {
    // Keep the baked outputs out of the generator's dependencies.
    macro_rules! volumes {
        ($($id:literal),*; $($garden:literal),*) => {
            match id {
                $(
                    $id => include_bytes!(concat!("../../stage/assets/ambient/", $id, ".rg.gz")),
                    concat!("arena-", $id) => include_bytes!(concat!("../../stage/assets/ambient/arena-", $id, ".rg.gz")),
                )*
                $(
                    concat!("defesa-", $garden) => include_bytes!(concat!("../../stage/assets/ambient/defesa-", $garden, ".rg.gz")),
                )*
                "arena-longa-farol" => include_bytes!("../../stage/assets/ambient/arena-longa-farol.rg.gz"),
                "arena-longa-vulcao" => include_bytes!("../../stage/assets/ambient/arena-longa-vulcao.rg.gz"),
                "arena-longa-fungos" => include_bytes!("../../stage/assets/ambient/arena-longa-fungos.rg.gz"),
                "arena-longa-fazenda" => include_bytes!("../../stage/assets/ambient/arena-longa-fazenda.rg.gz"),
                "arena-longa-canais" => include_bytes!("../../stage/assets/ambient/arena-longa-canais.rg.gz"),
                "arena-longa-porto" => include_bytes!("../../stage/assets/ambient/arena-longa-porto.rg.gz"),
                "arena-longa-outono" => include_bytes!("../../stage/assets/ambient/arena-longa-outono.rg.gz"),
                _ => panic!("missing ambient volume for {id}"),
            }
        };
    }
    volumes!(
        "vila", "deserto", "neve", "neon", "farol", "ruinas", "vulcao", "fungos", "fazenda",
        "canais", "porto", "outono";
        "vila", "neve", "neon", "farol", "ruinas", "fungos"
    )
}

pub(super) fn volume(g: &Device, id: &str) -> Texture {
    // The open party clearing needs only the unoccluded sky sample.
    if id == "sala" {
        return Texture::volume(g, [2, 1, 1], &[255; 4], false);
    }
    let size = ambient_size(id);
    #[cfg(not(target_arch = "wasm32"))]
    let pixels = decode_volume(baked(id), size, 2);
    #[cfg(target_arch = "wasm32")]
    let pixels = crate::web::assets::ambient(id, size);
    Texture::volume(g, size, &pixels, false)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn bounce(g: &Device, id: &str) -> Option<Texture> {
    let bytes: &[u8] = match id {
        "neon" => include_bytes!("../../stage/assets/ambient/neon.rgb.gz"),
        "fungos" => include_bytes!("../../stage/assets/ambient/fungos.rgb.gz"),
        "vulcao" => include_bytes!("../../stage/assets/ambient/vulcao.rgb.gz"),
        "defesa-neon" => include_bytes!("../../stage/assets/ambient/defesa-neon.rgb.gz"),
        "defesa-fungos" => include_bytes!("../../stage/assets/ambient/defesa-fungos.rgb.gz"),
        "arena-neon" => include_bytes!("../../stage/assets/ambient/arena-neon.rgb.gz"),
        "arena-fungos" => include_bytes!("../../stage/assets/ambient/arena-fungos.rgb.gz"),
        "arena-vulcao" => include_bytes!("../../stage/assets/ambient/arena-vulcao.rgb.gz"),
        "arena-longa-vulcao" => {
            include_bytes!("../../stage/assets/ambient/arena-longa-vulcao.rgb.gz")
        }
        "arena-longa-fungos" => {
            include_bytes!("../../stage/assets/ambient/arena-longa-fungos.rgb.gz")
        }
        _ => return None,
    };
    let size = ambient_size(id).map(|n| n / 2);
    Some(Texture::volume(
        g,
        size,
        &decode_volume(bytes, size, 3),
        true,
    ))
}

#[cfg(target_arch = "wasm32")]
pub(super) fn bounce(g: &Device, id: &str) -> Option<Texture> {
    let size = ambient_size(id).map(|n| n / 2);
    let pixels = crate::web::assets::bounce(id, size)?;
    Some(Texture::volume(g, size, &pixels, true))
}

pub(super) struct Flash {
    at: Vec3,
    color: Vec3,
    radius: f32,
    time: f32,
    duration: f32,
}
impl Scene {
    pub(super) fn pulses(
        &mut self,
        game: &Game,
        events: &[Event],
        dt: f32,
        quiet: bool,
        muzzle: Vec3,
    ) {
        if quiet {
            self.flashes.clear();
            return;
        }
        self.flashes.retain_mut(|f| {
            f.time -= dt;
            f.time > 0.
        });
        for e in events {
            let (at, color, radius, power, duration) = match e.kind.as_str() {
                "shot" if broto_sim::melee(&e.name).is_none() && e.name != "arqueiro" => {
                    (muzzle, game.hero.color.as_str(), 2.5, 1.6, 0.085)
                }
                "slash" => (e.pos + e.a * 0.85, e.color.as_str(), 1.95, 0.65, 0.13),
                "cast" if !matches!(e.name.as_str(), "pitaya" | "dioneia") => {
                    (muzzle, e.color.as_str(), 3.3, 2.5, 0.24)
                }
                "explosion" => (
                    e.pos + Vec3::Y * 0.25,
                    e.color.as_str(),
                    e.r.clamp(2., 5.),
                    // Close impacts should light the surface without washing
                    // out the target that fills the view.
                    1.6 + 5.4 * ((e.pos.distance(game.eye()) - 1.25) / 2.75).clamp(0., 1.),
                    0.28,
                ),
                "sound" if e.source == "world" => match e.name.as_str() {
                    "npc_gun" if broto_sim::melee(&e.style).is_none() && e.style != "arqueiro" => (
                        self.effects.props.muzzle(e.id).unwrap_or(e.pos),
                        broto_sim::shot_color(&e.style),
                        2.2,
                        1.3,
                        0.09,
                    ),
                    "scrap_shot" => (e.pos, "#ffaa47", 2.25, 1.45, 0.102),
                    "sentry" => (
                        e.pos,
                        if e.style == "turret" {
                            "#caff65"
                        } else {
                            "#ffe39f"
                        },
                        2.2,
                        1.3,
                        0.09,
                    ),
                    "cannon" => (
                        self.effects.props.muzzle(e.id).unwrap_or(e.pos),
                        "#ff9546",
                        3.8,
                        4.0,
                        0.15,
                    ),
                    "spit" => (
                        self.effects.props.muzzle(e.id).unwrap_or(e.pos),
                        "#bafa67",
                        2.1,
                        1.4,
                        0.11,
                    ),
                    _ => continue,
                },
                _ => continue,
            };
            if self.flashes.len() == 6 {
                self.flashes.remove(0);
            }
            let rgb = Vec3::from_slice(&hex(color).0);
            self.flashes.push(Flash {
                at,
                color: rgb * rgb * power,
                radius,
                time: duration,
                duration,
            });
        }
    }

    pub(super) fn light_scene(&self, env: &Environment, night: f32, core: Option<Vec3>) {
        let sky = env.world.sky;
        // Cool light from the open sky contrasts with the sun and warm lamps.
        // Tint the air independently so distant landmarks keep their own hue.
        let (shade, mist, distance) = match env
            .id
            .trim_start_matches("defesa-")
            .trim_start_matches("arena-")
            .trim_start_matches("longa-")
        {
            "sala" => (vec3(0.88, 0.95, 1.09), vec3(0.38, 0.19, 0.22), 41.),
        "deserto" => (vec3(0.94, 0.87, 1.28), vec3(0.78, 0.50, 0.32), 67.),
            "neve" => (vec3(0.77, 0.90, 1.13), vec3(0.42, 0.61, 0.86), 68.),
            "neon" => (vec3(0.98, 1.10, 1.19), vec3(0.08, 0.08, 0.28), 56.),
            "farol" => (vec3(0.75, 0.96, 1.25), vec3(0.33, 0.57, 0.69), 60.),
            "ruinas" => (vec3(0.78, 0.96, 1.06), vec3(0.23, 0.51, 0.44), 56.),
            "vulcao" => (vec3(0.92, 0.92, 1.27), vec3(0.45, 0.14, 0.12), 50.),
            "fungos" => (vec3(0.90, 1.16, 1.24), vec3(0.18, 0.22, 0.49), 48.),
            "fazenda" => (vec3(0.78, 0.86, 1.32), vec3(0.63, 0.44, 0.34), 72.),
            "canais" => (vec3(0.76, 0.94, 1.13), vec3(0.32, 0.59, 0.57), 62.),
            "porto" => (vec3(0.77, 0.89, 1.06), vec3(0.29, 0.49, 0.61), 64.),
            "outono" => (vec3(0.84, 0.88, 1.28), vec3(0.59, 0.37, 0.32), 61.),
            _ => (vec3(0.78, 0.90, 1.12), vec3(0.39, 0.55, 0.77), 72.),
        };
        let s = &self.solid;
        let moon = sky.sun_color * vec3(0.052, 0.102, 0.25) + vec3(0.24, 0.39, 0.62);
        let hemi = sky.hemisphere * shade;
        let soil = sky.ground.lerp(sky.hemisphere, 0.27) * shade;
        let air = mist.lerp(sky.fog, 0.16);
        // Map tint survives nightfall. Local lamps, bounce, gun flashes
        // and the emissive channels of enemies are unaffected.
        s.v3("keyLight", sky.sun_color.lerp(moon, night));
        s.v3("meadow", meadow(&env.id));
        s.v3(
            "hemi",
            hemi.lerp(
                hemi * vec3(0.12, 0.21, 0.36) + vec3(0.07, 0.11, 0.16),
                night,
            ),
        );
        s.v3(
            "soil",
            soil.lerp(
                soil * vec3(0.15, 0.23, 0.43) + vec3(0.03, 0.05, 0.07),
                night,
            ),
        );
        s.v3(
            "fog",
            air.lerp(air * 0.116 + vec3(0.025, 0.035, 0.097), night),
        );
        // The aerial map should not look through an extra 40 metres of
        // ground-level haze. Combat cameras retain the level's atmosphere.
        let altitude = ((self.camera.eye.y - 8.) / 20.).clamp(0., 1.);
        let extent = if env.id.starts_with("arena-longa-") {
            1.33 + 2.2 * altitude
        } else if env.id.starts_with("defesa-") {
            1.23
        } else {
            1.
        };
        s.v2(
            "fogRange",
            Vec2::new(
                sky.fog_near * 0.11 + 16. * altitude,
                distance * (extent + 2.5 * altitude) * (1. - 0.115 * night),
            ),
        );
        s.float("exposure", self.exposure);
        let mut lights = [[0.; 4]; 32];
        let mut slots = lights.chunks_exact_mut(2);
        if let Some(pos) = core.filter(|_| night > 0.) {
            let pair = slots.next().unwrap();
            pair[0] = (pos + Vec3::Y * 1.55).extend(7.7).to_array();
            pair[1] = (vec3(7.5, 7.8, 2.2) * night).extend(0.).to_array();
        }
        let mut lamps: Vec<_> = env.world.lights.iter().collect();
        // Across the wider maps, prefer local fixtures while leaving room
        // for nearby combat effects.
        let limit = slots.len().saturating_sub(self.flashes.len().min(4));
        if lamps.len() > limit {
            let distance = |light: &broto_stage::PointLight| {
                (light.position.distance(self.camera.eye) - light.range).max(0.)
            };
            lamps.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
            lamps.truncate(limit);
        }
        for light in lamps {
            let Some(pair) = slots.next() else { break };
            pair[0] = light.position.extend(light.range).to_array();
            pair[1] = light.color.extend(1.).to_array();
        }
        for (pair, light) in slots.zip(self.flashes.iter().rev()) {
            let t = light.time / light.duration;
            pair[0] = light.at.extend(light.radius).to_array();
            pair[1] = (light.color * t * t).extend(0.).to_array();
        }
        s.list("lights", &lights);
        let ambient_extent =
            Vec3::from_array(ambient_size(&env.id).map(|n| n as f32 * ambient_cell(&env.id)));
        s.v3("ambientExtent", ambient_extent);
        env.ambient.bind(3);
        s.int("bounce", env.bounce.is_some() as i32);
        if let Some(texture) = &env.bounce {
            texture.bind(4);
        } else {
            #[cfg(target_arch = "wasm32")]
            env.ambient.bind(4);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn impacto_termina_sem_deslocamento() {
        assert_eq!(tremor(0.), 0.);
        assert!(tremor(0.03) > 0.8);
        assert_eq!(tremor(1.08), 0.);
        for frame in 0..300 {
            assert!(tremor(frame as f32 / 240.).abs() < 1.4);
        }
    }
    #[test]
    fn volume_cobre_cada_mapa_com_sombra_e_ceu() {
        for m in broto_sim::data().arenas() {
            let size = ambient_size(&m.id);
            let volume = decode_volume(baked(&m.id), size, 2);
            let slice = size[0] as usize * size[1] as usize * 2;
            let y = 5 * slice;
            let mut sky = (255, 0);
            let mut ambient = (255, 0);
            for sample in volume[y..y + slice].chunks_exact(2) {
                sky = (sky.0.min(sample[0]), sky.1.max(sample[0]));
                ambient = (ambient.0.min(sample[1]), ambient.1.max(sample[1]));
            }
            assert!(sky.0 < 45 && sky.1 > 132, "{} {sky:?}", m.id);
            assert!(ambient.0 < 140 && ambient.1 > 229, "{} {ambient:?}", m.id);
        }
    }
}
