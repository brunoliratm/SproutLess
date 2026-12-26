use flate2::read::GzDecoder;
use glam::{Mat4, Quat, Vec3};
use serde::Deserialize;
use std::io::Read;

mod props;
mod track;
pub use props::{EffectView, Instance, Props};
pub use track::track;

pub struct Mesh {
    pub vertices: Vec<[f32; 12]>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Copy, Default, Deserialize)]
pub struct Sky {
    pub zenith: Vec3,
    pub horizon: Vec3,
    pub solar: Vec3,
    pub sun_dir: Vec3,
    pub fog: Vec3,
    pub hemisphere: Vec3,
    pub ground: Vec3,
    pub sun_color: Vec3,
    pub fog_near: f32,
    pub fog_far: f32,
    pub glow: f32,
}

#[derive(Clone, Copy, Deserialize)]
pub struct PointLight {
    pub position: Vec3,
    pub color: Vec3,
    pub range: f32,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default)]
struct Motion {
    origin: Vec3,
    axis: Vec3,
    speed: f32,
    amplitude: f32,
    phase: f32,
    bob: f32,
    drift: Vec3,
    casts: bool,
    // 0 is unpainted. Odd tags select terrain, the next even tag its path.
    soil: u8,
}

impl Motion {
    fn moving(self) -> bool {
        self.speed != 0.0 || self.bob != 0.0 || self.drift != Vec3::ZERO
    }

    fn pose(self, time: f32) -> Mat4 {
        let wave = (time * self.speed + self.phase).sin();
        let angle = if self.amplitude != 0.0 {
            self.amplitude * wave
        } else {
            time * self.speed
        };
        let rotation =
            if self.axis.length_squared() > 0.5 && self.bob == 0.0 && self.drift == Vec3::ZERO {
                Quat::from_axis_angle(self.axis.normalize(), angle)
            } else {
                Quat::IDENTITY
            };
        Mat4::from_rotation_translation(
            rotation,
            self.origin + Vec3::Y * self.bob * wave + self.drift * wave,
        )
    }
}

#[derive(Deserialize)]
struct MeshHeader {
    vertices: usize,
    indices: usize,
    wide: bool,
    lit: bool,
    #[serde(flatten)]
    motion: Motion,
}

#[derive(Deserialize)]
struct Header {
    #[serde(default)]
    sky: Sky,
    #[serde(default)]
    lights: Vec<PointLight>,
    meshes: Vec<MeshHeader>,
}

pub struct World {
    pub meshes: Vec<Mesh>,
    pub sky: Sky,
    pub lights: Vec<PointLight>,
    motions: Vec<Motion>,
}

impl World {
    pub fn poses(&self, time: f32) -> Vec<Mat4> {
        self.motions
            .iter()
            .map(|motion| motion.pose(time))
            .collect()
    }

    // Only meshes tagged as shadow casters by the original scene contribute to
    // the cached static shadow map. Background silhouettes and surfaces do not.
    pub fn is_static(&self, i: usize) -> bool {
        self.motions[i].casts && self.stationary(i)
    }

    /// Emissive surfaces can light other objects without casting a shadow.
    pub fn stationary(&self, i: usize) -> bool {
        !self.motions[i].moving()
    }

    pub fn soil(&self, i: usize) -> u8 {
        self.motions[i].soil
    }

    pub fn casts_shadow(&self, i: usize) -> bool {
        self.motions[i].casts
    }
}

fn srgb(n: u8) -> f32 {
    let value = n as f32 / 255.0;
    if value < 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

pub fn decode(bytes: &[u8]) -> World {
    let mut reader = GzDecoder::new(bytes);
    let mut length = [0; 4];
    reader.read_exact(&mut length).expect("asset header length");
    let mut header = vec![0; u32::from_le_bytes(length) as usize];
    reader.read_exact(&mut header).expect("asset header");
    let header: Header = serde_json::from_slice(&header).expect("asset metadata");
    let mut meshes = Vec::with_capacity(header.meshes.len());
    let mut motions = Vec::with_capacity(header.meshes.len());
    let palette = std::array::from_fn::<_, 256, _>(|i| srgb(i as u8));
    for m in header.meshes {
        let mut vertices = Vec::with_capacity(m.vertices);
        let mut indices = Vec::with_capacity(m.indices);
        let mut raw = vec![0u8; m.vertices * 21];
        reader.read_exact(&mut raw).expect("asset vertices");
        for row in raw.chunks_exact(21) {
            let p = |i| f32::from_le_bytes(row[i..i + 4].try_into().unwrap());
            let n = |i| i16::from_le_bytes(row[i..i + 2].try_into().unwrap()) as f32 / 32767.0;
            let mut v = [0.0; 12];
            v[0..6].copy_from_slice(&[p(0), p(4), p(8), n(12), n(14), n(16)]);
            let k = if m.lit { 6 } else { 9 };
            v[k..k + 3].copy_from_slice(&[
                palette[row[18] as usize],
                palette[row[19] as usize],
                palette[row[20] as usize],
            ]);
            vertices.push(v);
        }
        let step = if m.wide { 4 } else { 2 };
        raw.resize(m.indices * step, 0);
        reader.read_exact(&mut raw).expect("asset indices");
        for row in raw.chunks_exact(step) {
            indices.push(if m.wide {
                u32::from_le_bytes(row.try_into().unwrap())
            } else {
                u16::from_le_bytes(row.try_into().unwrap()) as u32
            });
        }
        meshes.push(Mesh { vertices, indices });
        motions.push(m.motion);
    }
    World {
        meshes,
        sky: header.sky,
        lights: header.lights,
        motions,
    }
}

#[cfg(any(not(target_arch = "wasm32"), test))]
pub fn world(id: &str) -> World {
    macro_rules! maps {
        ($($name:literal),*; $($garden:literal),*) => {
            match id {
                $(
                    $name => include_bytes!(concat!("../assets/", $name, ".gz")),
                    concat!("arena-", $name) => include_bytes!(concat!("../assets/arena-", $name, ".gz")),
                )*
                $(
                    concat!("defesa-", $garden) => include_bytes!(concat!("../assets/defesa-", $garden, ".gz")),
                )*
                "sala" => include_bytes!("../assets/sala.gz"),
                "arena-longa-farol" => include_bytes!("../assets/arena-longa-farol.gz"),
                "arena-longa-vulcao" => include_bytes!("../assets/arena-longa-vulcao.gz"),
                "arena-longa-fungos" => include_bytes!("../assets/arena-longa-fungos.gz"),
                "arena-longa-fazenda" => include_bytes!("../assets/arena-longa-fazenda.gz"),
                "arena-longa-canais" => include_bytes!("../assets/arena-longa-canais.gz"),
                "arena-longa-porto" => include_bytes!("../assets/arena-longa-porto.gz"),
                "arena-longa-outono" => include_bytes!("../assets/arena-longa-outono.gz"),
                _ => include_bytes!("../assets/vila.gz"),
            }
        };
    }
    let bytes: &[u8] = maps!(
        "vila", "deserto", "neve", "neon", "farol", "ruinas", "vulcao", "fungos", "fazenda",
        "canais", "porto", "outono";
        "vila", "neve", "neon", "farol", "ruinas", "fungos"
    );
    decode(bytes)
}

/// X, Z, Y. RG stores sky visibility and nearby ambient visibility respectively.
pub const AMBIENT_SIZE: [i32; 3] = [288, 224, 48];
pub const ARENA_AMBIENT_SIZE: [i32; 3] = [400, 224, 48];
// A coarser voxel keeps the working set close to the compact arenas, with
// enough margin for both end rooms and the tallest accessible rooftops.
pub fn ambient_cell(id: &str) -> f32 {
    if id.starts_with("arena-longa-") { 0.375 } else { 0.25 }
}

pub fn ambient_size(id: &str) -> [i32; 3] {
    if id.starts_with("arena-longa-") {
        [416, 256, 48]
    } else if id.starts_with("arena-") {
        ARENA_AMBIENT_SIZE
    } else {
        AMBIENT_SIZE
    }
}
pub fn decode_volume(bytes: &[u8], size: [i32; 3], channels: usize) -> Vec<u8> {
    let mut voxels = vec![0; channels * size.iter().product::<i32>() as usize];
    GzDecoder::new(bytes)
        .read_exact(&mut voxels)
        .expect("ambient volume");
    voxels
}

#[cfg(test)]
mod tests {
    use super::*;
    use broto_sim::{data, Config, Event, Game};

    // Sample the scenery beyond each fence in four equal stretches. Ignore
    // flat ground, the fence itself and clouds high above the horizon.
    fn check_surroundings(w: &World, map: &broto_sim::Map) {
        let id = &map.id;
        let mut stretches = [[false; 4]; 4];
        for (i, mesh) in w.meshes.iter().enumerate() {
            if !w.stationary(i) {
                continue;
            }
            for &[x, y, z, ..] in &mesh.vertices {
                if !(1.6..16.).contains(&y) {
                    continue;
                }
                for (side, (out, along)) in
                    [(z, x), (-z, x), (x, z), (-x, z)].into_iter().enumerate()
                {
                    let far = map.half[usize::from(side < 2)];
                    let span = map.half[usize::from(side >= 2)];
                    if (far + 2.0..far + 26.).contains(&out) && (-span..span).contains(&along) {
                        stretches[side][(((along / span + 1.) * 2.) as usize).min(3)] = true;
                    }
                }
            }
        }
        for (side, seen) in ["sul", "norte", "leste", "oeste"].iter().zip(stretches) {
            assert!(
                seen.iter().all(|&v| v),
                "{id} com entorno vazio a {side}: {seen:?}"
            );
        }
    }

    // The former side strips at x=±25 now run through playable ground.
    // Check the baked materials and their animated sparks/ripples together.
    fn check_banks(w: &World, map: &broto_sim::Map) {
        if let Some(id) = map.id.strip_prefix("arena-longa-") {
            // In these districts an ocean or lava sheet extends under the
            // whole island. Wave crests run along the north and south edges.
            let (start, color) = match id {
                "vulcao" => (9, [0xd7, 0x58, 0x34]),
                "canais" => (6, [0x45, 0x9d, 0x96]),
                "farol" | "porto" => (6, [0x39, 0x7f, 0x9c]),
                _ => return,
            };
            let material = color.map(srgb);
            let mut corners = [false; 4];
            let mut waves = [0; 2];
            for (mesh, motion) in w.meshes.iter().zip(&w.motions) {
                if motion.origin.y < -0.9 && motion.drift.z != 0. {
                    let z = motion.origin.z;
                    assert!(z.abs() - motion.drift.z.abs() > map.half[1], "{id}");
                    waves[usize::from(z > 0.)] += 1;
                }
                for v in &mesh.vertices {
                    if v[start..start+3] == material && v[1] < -1.
                        && v[0].abs() > map.half[0] && v[2].abs() > map.half[1] {
                        corners[usize::from(v[0] > 0.) + 2 * usize::from(v[2] > 0.)] = true;
                    }
                }
            }
            assert_eq!(corners, [true; 4], "{id}");
            assert!(waves.iter().all(|&count| count >= 4), "{id} {waves:?}");
            return;
        }
        let (start, color) = if map.id.ends_with("vulcao") {
            (9, [0xd9, 0x6e, 0x40])
        } else if map.id.ends_with("canais") {
            (6, [0x66, 0xa7, 0xa8])
        } else {
            return;
        };
        let material = color.map(srgb);
        let mut banks = [false; 2];
        let mut effects = [false; 2];
        for (mesh, motion) in w.meshes.iter().zip(&w.motions) {
            let bank_fx = if map.id.ends_with("canais") {
                motion.drift.x != 0.
            } else {
                motion.bob != 0.
            };
            if bank_fx && motion.origin.y < 0.3 {
                let x = motion.origin.x;
                assert!(x.abs() - motion.drift.x.abs() > map.half[0], "{}", map.id);
                effects[usize::from(x > 0.)] = true;
            }
            for v in &mesh.vertices {
                if v[start..start + 3] == material && v[2].abs() < map.half[1] {
                    assert!(v[0].abs() > map.half[0], "{}: {:?}", map.id, &v[..3]);
                    banks[usize::from(v[0] > 0.)] = true;
                }
            }
        }
        assert_eq!(banks, [true; 2], "{}", map.id);
        assert_eq!(effects, [true; 2], "{}", map.id);
    }

    // Sample the exported triangles, including rotated paving stones.
    fn check_paving(w: &World, map: &broto_sim::Map) {
        let check = |point: glam::Vec2, band: std::ops::Range<f32>, count: usize| {
            let mut layers = Vec::new();
            for mesh in &w.meshes {
                for tri in mesh.indices.chunks_exact(3) {
                    let a = &mesh.vertices[tri[0] as usize];
                    if a[4] < 0.999 || !band.contains(&a[1]) {
                        continue;
                    }
                    let offset = |i: u32| {
                        let v = &mesh.vertices[i as usize];
                        glam::vec2(v[0], v[2]) - point
                    };
                    let (u, v, t) = (offset(tri[0]), offset(tri[1]), offset(tri[2]));
                    if u.perp_dot(v) < 0. && v.perp_dot(t) < 0. && t.perp_dot(u) < 0. {
                        layers.push(a[1]);
                    }
                }
            }
            layers.sort_by(f32::total_cmp);
            assert!(
                layers.len() == count && layers.windows(2).all(|y| y[1] - y[0] > 0.002),
                "{} at {point:?}: {layers:?}",
                map.id
            );
        };
        if let Some(id) = map.id.strip_prefix("arena-longa-") {
            // Sample both markings at each station, even on diagonal approaches.
            let cart = data().routes[id].preview_cart();
            for meters in [-0.35, cart.total + 0.35] {
                let center = cart.rail_at(meters);
                let dir = (cart.rail_at(meters + 0.1) - center).normalize();
                for offset in [-1.65, -1.31, 1.31, 1.65] {
                    let point = center + Vec3::new(-dir.z, 0., dir.x) * offset;
                    check(glam::vec2(point.x, point.z), 0.04..0.06, 3);
                }
            }
        } else if map.id == "outono" {
            // Foundation, rotated tile, plinth and trim in the shrine.
            check(glam::vec2(-5.4, -15.2), 0.12..0.15, 4);
        }
    }

    fn check_soil(w: &World, id: &str) {
        let soil = match id.rsplit('-').next().unwrap() {
            "vila" | "fazenda" | "ruinas" | "farol" | "canais" | "outono" => 1,
            "fungos" => 3,
            "neve" => 5,
            "vulcao" => 7,
            "neon" => 9,
            "deserto" => 11,
            "porto" => 13,
            _ => panic!("{id}: missing soil profile"),
        };
        let mut ground = 0;
        let mut path = false;
        for (i, mesh) in w.meshes.iter().enumerate() {
            match w.soil(i) {
                0 => continue,
                tag if tag == soil => ground += 1,
                tag if tag == soil + 1 => {
                    // Guardiões replaces the original paths with raised lanes.
                    // On the long maps only the bed, below the paint, may wear.
                    if id.starts_with("arena-longa-") {
                        assert!(
                            mesh.vertices.iter().all(|v| (v[1] - 0.045).abs() < 0.0001),
                            "{id}"
                        );
                    } else {
                        assert!(mesh.vertices.iter().all(|v| v[1].abs() < 0.15), "{id}");
                    }
                    path |= !id.starts_with("defesa-") || mesh.vertices.iter().any(|v| v[1] > 0.06);
                }
                tag => panic!("{id}: unexpected soil {tag}"),
            }
            assert!(w.stationary(i) && !w.casts_shadow(i), "{id}");
        }
        assert_eq!(ground, 1, "{id}");
        assert!(path, "{id}: no worn paths");
    }

    #[test]
    fn baked_maps_have_valid_triangles_and_animated_scenery() {
        for map in data().arenas() {
            let w = world(&map.id);
            check_soil(&w, &map.id);
            check_surroundings(&w, map);
            check_banks(&w, map);
            check_paving(&w, map);
            assert!(
                w.meshes.iter().all(|mesh| {
                    mesh.indices.len() % 3 == 0
                        && mesh
                            .indices
                            .iter()
                            .all(|&i| (i as usize) < mesh.vertices.len())
                        && mesh.vertices.iter().flatten().all(|v| v.is_finite())
                }),
                "Malha inválida de {}",
                map.id
            );
            assert!(
                w.motions.iter().any(|m| m.moving()),
                "Cenário imóvel de {}",
                map.id
            );
            assert!(w.poses(0.0).iter().all(|m| m.is_finite()));
            assert!(w.poses(1.7).iter().all(|m| m.is_finite()));
            assert_ne!(w.poses(0.0), w.poses(1.7));
            assert!(w.is_static(0) || (1..w.meshes.len()).any(|i| w.is_static(i)));
        }
    }

    #[test]
    fn props_generate_finite_instances_in_each_mode() {
        for mode in &data().modes {
            let config = Config {
                mode: mode.id.clone(),
                ..Config::default()
            };
            let game = Game::new(config, 9);
            let mut props = Props::new();
            let events = [
                Event {
                    kind: "explosion".into(),
                    r: 3.0,
                    pos: Vec3::Y,
                    ..Default::default()
                },
                Event {
                    kind: "beam".into(),
                    style: "spark".into(),
                    a: Vec3::Y,
                    b: Vec3::X,
                    ..Default::default()
                },
            ];
            for e in props.frame(&game, 0.016, &events, Vec3::Y, false) {
                assert!(e.mesh < props.meshes.len());
                assert!(e.transform.is_finite());
                assert!(e.color.is_finite() && e.emissive.is_finite());
                assert!((0.0..=1.0).contains(&e.opacity));
            }
        }
    }
}
