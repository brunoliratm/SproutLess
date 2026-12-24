//! Projectile contacts on the triangles of the visible cover. A flat bounding
//! volume tree keeps ray casts allocation-free. Only visited maps are decoded.
use flate2::read::GzDecoder;
use glam::Vec3;
use std::{io::Read, sync::OnceLock};

struct Record {
    gzip: &'static [u8],
    mesh: OnceLock<Mesh>,
}
#[cfg(not(target_arch = "wasm32"))]
static COVERS: OnceLock<Vec<Record>> = OnceLock::new();

fn records(mut bytes: &'static [u8]) -> Vec<Record> {
    let mut records = Vec::new();
    while !bytes.is_empty() {
        let len = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        let (gzip, next) = bytes[4..].split_at(len);
        records.push(Record {
            gzip,
            mesh: OnceLock::new(),
        });
        bytes = next;
    }
    records
}

#[cfg(not(target_arch = "wasm32"))]
fn mesh(id: u16) -> &'static Mesh {
    let records = COVERS.get_or_init(|| records(include_bytes!("../../assets/cover.bin")));
    let record = &records[usize::from(id) - 1];
    record.mesh.get_or_init(|| Mesh::read(record.gzip))
}

// Decode just this arena's collision meshes at load time. Otherwise a single
// sight or bullet query can end up building dozens of BVHs on the first tick.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn warm(boxes: &[crate::Obstacle]) {
    for o in boxes {
        if o.shape != 0 {
            mesh(o.shape);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn with_mesh<T>(id: u16, read: impl FnOnce(&Mesh) -> T) -> T {
    read(mesh(id))
}

#[cfg(target_arch = "wasm32")]
static COVER_BYTES: OnceLock<Vec<u8>> = OnceLock::new();

#[cfg(target_arch = "wasm32")]
thread_local! {
    static COVERS: std::cell::RefCell<(String, Vec<Record>)> = const {
        std::cell::RefCell::new((String::new(), Vec::new()))
    };
}

#[cfg(target_arch = "wasm32")]
pub fn cover_ready() -> bool {
    COVER_BYTES.get().is_some()
}

#[cfg(target_arch = "wasm32")]
pub fn supply_cover(bytes: Vec<u8>) -> Result<(), String> {
    if cover_ready() {
        return Ok(());
    }
    let mut remaining = bytes.as_slice();
    let mut count = 0;
    while !remaining.is_empty() {
        let length = remaining.get(..4).ok_or("Truncated cover record")?;
        let length = u32::from_le_bytes(length.try_into().unwrap()) as usize;
        if length < 18 || length > remaining.len() - 4 {
            return Err("Invalid cover record length".into());
        }
        if !remaining[4..].starts_with(&[0x1f, 0x8b]) {
            return Err("Invalid cover record gzip".into());
        }
        remaining = &remaining[4 + length..];
        count += 1;
    }
    let expected = crate::data()
        .arenas()
        .flat_map(|map| &map.obstacles)
        .map(|obstacle| usize::from(obstacle.shape))
        .max()
        .unwrap_or(0);
    if count != expected {
        return Err("Invalid cover record count".into());
    }
    COVER_BYTES
        .set(bytes)
        .map_err(|_| "Cover already supplied".into())
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn select_map(id: &str) {
    COVERS.with(|covers| {
        let mut covers = covers.borrow_mut();
        if covers.0 != id {
            covers.0 = id.to_owned();
            // Release decoded geometry from the previous map. Keep the
            // downloaded archive for later matches.
            covers.1 = records(
                COVER_BYTES
                    .get()
                    .expect("Cover archive supplied before play"),
            );
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn with_mesh<T>(id: u16, read: impl FnOnce(&Mesh) -> T) -> T {
    COVERS.with(|covers| {
        let covers = covers.borrow();
        let record = &covers.1[usize::from(id) - 1];
        read(record.mesh.get_or_init(|| Mesh::read(record.gzip)))
    })
}

#[derive(Clone, Copy)]
struct Triangle {
    a: Vec3,
    b: Vec3,
    c: Vec3,
    normal: Vec3,
}
impl Triangle {
    fn new(a: Vec3, b: Vec3, c: Vec3) -> Option<Self> {
        let normal = (b - a).cross(c - a).try_normalize()?;
        Some(Self { a, b, c, normal })
    }
    fn contains_projection(self, p: Vec3) -> bool {
        let n = self.normal;
        (self.b - self.a).cross(p - self.a).dot(n) >= -1e-7
            && (self.c - self.b).cross(p - self.b).dot(n) >= -1e-7
            && (self.a - self.c).cross(p - self.c).dot(n) >= -1e-7
    }
    fn contact(self, ray: &Ray, limit: f32) -> f32 {
        let signed = (ray.p - self.a).dot(self.normal);
        let vel = ray.d.dot(self.normal);
        // The part of the sweep that can touch this plane starts at t.
        let t = if signed.abs() <= ray.r {
            0.
        } else if vel * signed >= 0. {
            return limit;
        } else {
            (ray.r.copysign(signed) - signed) / vel
        };
        if t >= limit {
            return limit;
        }
        if self.contains_projection(ray.p + ray.d * t) {
            return t;
        }
        if ray.r == 0. {
            return limit;
        }
        // Rounding the edges (and vertices) matters for large projectiles
        // passing beside a narrow post or nearly parallel to a face.
        let mut closest = limit;
        for (a, b) in [(self.a, self.b), (self.b, self.c), (self.c, self.a)] {
            let p = ray.p - a;
            closest = closest.min(ball(p, ray.d, ray.r));
            let axis = b - a;
            let length2 = axis.length_squared();
            let u = axis.dot(p) / length2;
            let v = axis.dot(ray.d) / length2;
            let edge = ball(p - axis * u, ray.d - axis * v, ray.r);
            if edge < closest && (0.0..=1.0).contains(&(u + edge * v)) {
                closest = edge;
            }
        }
        closest
    }
}

// First contact of p + d*t with a sphere at the origin, also used on
// vectors projected onto the plane perpendicular to a triangle edge.
fn ball(p: Vec3, d: Vec3, r: f32) -> f32 {
    let c = p.length_squared() - r * r;
    if c <= 0. {
        return 0.;
    }
    let b = p.dot(d);
    if b >= 0. {
        return f32::INFINITY;
    }
    let det = b * b - c * d.length_squared();
    if det < 0. {
        f32::INFINITY
    } else {
        c / (-b + det.sqrt())
    }
}

struct Node {
    low: Vec3,
    high: Vec3,
    start: usize,
    end: usize,
    skip: usize,
}
struct Mesh {
    triangles: Vec<Triangle>,
    nodes: Vec<Node>,
}
impl Mesh {
    fn read(data: &[u8]) -> Self {
        let mut bytes = Vec::new();
        GzDecoder::new(data)
            .read_to_end(&mut bytes)
            .expect("Geometria interna das coberturas");
        assert_eq!(bytes.len() % 36, 0);
        let triangles = bytes
            .chunks_exact(36)
            .filter_map(|chunk| {
                let coord = |i: usize| f32::from_le_bytes(chunk[i..i + 4].try_into().unwrap());
                let vertex = |i: usize| Vec3::new(coord(i), coord(i + 4), coord(i + 8));
                Triangle::new(vertex(0), vertex(12), vertex(24))
            })
            .collect();
        let mut result = Self {
            triangles,
            nodes: Vec::new(),
        };
        result.partition(0, result.triangles.len());
        result
    }
    fn partition(&mut self, start: usize, end: usize) {
        let mut low = Vec3::splat(f32::INFINITY);
        let mut high = -low;
        let slice = &mut self.triangles[start..end];
        for t in &*slice {
            low = low.min(t.a).min(t.b).min(t.c);
            high = high.max(t.a).max(t.b).max(t.c);
        }
        let idx = self.nodes.len();
        self.nodes.push(Node {
            low,
            high,
            start,
            end,
            skip: idx + 1,
        });
        if slice.len() > 8 {
            let ext = high - low;
            let axis = if ext.x > ext.y && ext.x > ext.z {
                0
            } else if ext.y > ext.z {
                1
            } else {
                2
            };
            let mid = slice.len() / 2;
            let value = |t: &Triangle| t.a[axis] + t.b[axis] + t.c[axis];
            slice.select_nth_unstable_by(mid, |a, b| value(a).total_cmp(&value(b)));
            self.nodes[idx].end = start;
            self.partition(start, start + mid);
            self.partition(start + mid, end);
            self.nodes[idx].skip = self.nodes.len();
        }
    }
}

pub(crate) struct Ray {
    p: Vec3,
    d: Vec3,
    inv: Vec3,
    r: f32,
}
impl Ray {
    pub(crate) fn new(p: Vec3, d: Vec3, r: f32) -> Self {
        // A finite reciprocal keeps parallel rays on a face from producing NaNs.
        let inv = d.recip().clamp(Vec3::splat(-1e20), Vec3::splat(1e20));
        Self { p, d, inv, r }
    }
    pub(crate) fn hit(&self, shape: u16, mut limit: f32) -> f32 {
        with_mesh(shape, |mesh| {
            let expand = Vec3::splat(self.r + 0.00001);
            let mut index = 0;
            while let Some(node) = mesh.nodes.get(index) {
                let a = (node.low - self.p - expand) * self.inv;
                let b = (node.high - self.p + expand) * self.inv;
                if a.min(b).max_element().max(0.) > a.max(b).min_element().min(limit) {
                    index = node.skip;
                    continue;
                }
                for tri in &mesh.triangles[node.start..node.end] {
                    limit = tri.contact(self, limit);
                }
                index += 1;
            }
            limit
        })
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{data, space::*};
    #[test]
    fn alpine_window_shots_follow_the_pine_silhouette() {
        // North window of the Abrigo dos Alpinistas. Aim just to either
        // side of the crown, inside the square used for walking.
        for map in [
            &data().arenas_by_team["neve"],
            data().maps.iter().find(|m| m.id == "neve").unwrap(),
        ] {
            let boxes = &map.obstacles;
            let eye = Vec3::new(6.85, 1.54, 8.2);
            for offset in [-0.64, 0.67] {
                let dir = (Vec3::new(8. + offset, eye.y, 3.) - eye).normalize();
                for radius in [0., 0.015, 0.07] {
                    let hit = wall_distance(boxes, eye, dir, 7., radius);
                    assert_eq!(hit, 7., "{} lateral {offset}, raio {radius}", map.id);
                    assert!(visible_segment(boxes, eye, eye + dir * 7., radius));
                }
            }
            let center = Vec3::new(8., eye.y, 3.);
            let dir = (center - eye).normalize();
            let front = wall_distance(boxes, eye, dir, 7., 0.);
            assert!((4.8..5.1).contains(&front), "copa a {front} m");
            assert!(!visible_segment(boxes, eye, center, 0.));
            // The tip rises above the walking box. The narrow trunk is
            // solid but the gap underneath the lower branches stays clear.
            for (x, y, hit) in [(8., 2.68, true), (8., 0.3, true), (8.4, 0.3, false)] {
                let p = Vec3::new(x, y, 4.5);
                assert_eq!(wall_distance(boxes, p, Vec3::NEG_Z, 3., 0.) < 3., hit);
            }
        }
    }

    #[test]
    fn popcorn_shot_reaches_a_rival_beside_the_pine_but_not_through_it() {
        for (x, exposed) in [(7.36_f32, true), (8., false), (8.67, true)] {
            let mut game = crate::Game::new(
                crate::Config {
                    mode: "equipes".into(),
                    map: "neve".into(),
                    plant: "milho".into(),
                    ..Default::default()
                },
                13,
            );
            game.allies.clear();
            game.enemies.clear();
            game.player.pos = Vec3::new(6.85, 0., 8.2);
            let aim = Vec3::new(x, 1.54, 3.) - game.eye();
            game.player.aim = 1.;
            game.player.yaw = aim.x.atan2(-aim.z);
            game.player.pitch = aim.y.atan2(aim.x.hypot(aim.z));
            let target = game.player.pos + flat(aim).normalize() * 7.;
            let rival = game.add_enemy("marujo", target);
            let hp = game.enemies[rival].hp;
            game.shoot();
            assert_eq!(game.enemies[rival].hp < hp, exposed, "x={x}");
        }
    }

    #[test]
    fn sapphire_crystal_gap_and_post() {
        let boxes = &data()
            .maps
            .iter()
            .find(|m| m.id == "fungos")
            .unwrap()
            .obstacles;
        for radius in [0., 0.015, 0.07] {
            let gap = wall_distance(boxes, Vec3::new(-13.4, 1.6, 12.5), Vec3::NEG_Z, 7.5, radius);
            assert_eq!(gap, 7.5, "raio {radius}");
        }
        let solid = wall_distance(boxes, Vec3::new(-13.9, 1.6, 12.5), Vec3::NEG_Z, 7.5, 0.);
        assert!((solid - 2.3126).abs() < 0.005, "{solid}");
        let p = Vec3::new(-13.753, 1.6, 13.769);
        let through = wall_distance(boxes, p, direction(0.0533, 0.), 35., 0.);
        assert!(through > 15., "{through}");
        let standing = Vec3::new(-3.88146, 0., 17.232465);
        assert!(!can_stand(boxes, standing, 0.33));
        let mut actor = standing - Vec3::Z;
        assert!(can_stand(boxes, actor, 0.33));
        move_body(boxes, &mut actor, Vec3::Z * 3., 0.33, 0.);
        assert!(actor.z < 17.06 && actor.z > 17.0, "{actor}");
    }
    #[test]
    fn sphere_touches_face_edge_corner_and_parallel_sweep() {
        let tri = Triangle::new(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap();
        for sign in [-1., 1.] {
            let ray = |x, y, r| Ray::new(Vec3::new(x, y, sign), Vec3::Z * (-sign), r);
            for (x, y, dist) in [
                (0.25, 0.25, 0.9),
                (-0.06, 0.5, 0.92),
                (-0.048, -0.036, 0.92),
                (-0.09, -0.09, 2.),
            ] {
                assert!((tri.contact(&ray(x, y, 0.1), 2.) - dist).abs() < 0.0001);
            }
            assert_eq!(tri.contact(&ray(-0.001, 0.4, 0.), 2.), 2.);
        }
        let ray = Ray::new(Vec3::new(-0.5, 0.5, 0.06), Vec3::X, 0.1);
        assert!((tri.contact(&ray, 2.) - 0.42).abs() < 0.0001);
        assert_eq!(
            tri.contact(&Ray::new(Vec3::new(0.2, 0.2, 0.04), Vec3::Z, 0.1), 1.),
            0.
        );
    }
    #[test]
    fn all_cover_trees_agree_with_full_mesh() {
        let mut previous = 0;
        for o in data().maps.iter().flat_map(|m| &m.obstacles) {
            if o.shape == 0 || previous == o.shape {
                continue;
            }
            previous = o.shape;
            let m = mesh(o.shape);
            assert!(!m.triangles.is_empty());
            let center = (m.nodes[0].high + m.nodes[0].low) * 0.5;
            for axis in [
                Vec3::NEG_Y,
                Vec3::X,
                Vec3::Z,
                Vec3::new(1., 0.45, -0.63).normalize(),
            ] {
                for r in [0., 0.088] {
                    let ray = Ray::new(center - axis * 5., axis, r);
                    let reference = m.triangles.iter().fold(12., |d, t| t.contact(&ray, d));
                    let fast = ray.hit(o.shape, 12.);
                    assert!(
                        (fast - reference).abs() < 0.0005,
                        "{} {fast} / {reference}",
                        o.shape
                    );
                }
            }
        }
    }
}
