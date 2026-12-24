//! The rails are part of the arena, not an effect spawned by the moving cart.
//! Both the rails and its independently steered axles follow the same curve.
use super::{srgb, Mesh};
use broto_sim::Cart;
use glam::{Quat, Vec3};
use std::f32::consts::TAU;

pub(super) const GAUGE: f32 = 0.66;
pub(super) const TOP: f32 = 0.16;
pub(super) const WHEEL_RADIUS: f32 = 0.32;
pub(super) const AXLE_OFFSET: f32 = 0.54;
const EXTENSION: f32 = 0.84;

fn right(tangent: Vec3) -> Vec3 {
    Vec3::new(tangent.z, 0., -tangent.x)
}

pub(super) fn rail_frame(cart: &Cart, meters: f32) -> (Vec3, Quat) {
    let center = cart.rail_at(meters);
    let dir = cart.rail_at(meters + 0.045) - cart.rail_at(meters - 0.045);
    (center, Quat::from_rotation_y(dir.x.atan2(dir.z)))
}

struct Section {
    #[cfg(test)]
    meters: f32,
    pos: Vec3,
    lateral: Vec3,
}
impl Section {
    fn point(&self, x: f32, y: f32) -> Vec3 {
        self.pos + self.lateral * x + Vec3::Y * y
    }
}

fn sections(cart: &Cart) -> Vec<Section> {
    if cart.path.is_empty() || cart.total <= 0. {
        return Vec::new();
    }
    // Include every route knot, so a face ends exactly where the next one
    // starts. The sleepers sample distance separately from those knots.
    let mut meters = vec![-EXTENSION, 0.];
    meters.extend(cart.path.iter().map(|w| w.meters));
    meters.extend([cart.total, cart.total + EXTENSION]);
    meters.dedup_by(|a, b| (*a - *b).abs() < 0.0001);
    let mut centers = Vec::with_capacity(meters.len());
    for m in meters {
        let p = cart.rail_at(m);
        if centers
            .last()
            .is_none_or(|&(_, last): &(f32, Vec3)| last.distance_squared(p) > 0.00000001)
        {
            centers.push((m, p));
        }
    }
    let mut out = Vec::with_capacity(centers.len());
    for i in 0..centers.len() {
        let p = centers[i].1;
        let before = if i > 0 {
            (p - centers[i - 1].1).normalize_or_zero()
        } else {
            Vec3::ZERO
        };
        let after = if i + 1 < centers.len() {
            (centers[i + 1].1 - p).normalize_or_zero()
        } else {
            before
        };
        let before = if i == 0 { after } else { before };
        // The normal bisector is stretched just enough that the offset rail
        // remains parallel to both adjoining centerline segments.
        let tangent = (before + after).try_normalize().unwrap_or(after);
        let lateral = right(tangent).normalize_or_zero();
        let miter = 1. / lateral.dot(right(after)).abs().max(0.75);
        out.push(Section {
            #[cfg(test)]
            meters: centers[i].0,
            pos: p,
            lateral: lateral * miter,
        });
    }
    out
}

struct Palette {
    wood: Vec3,
    steel: Vec3,
    polish: Vec3,
    iron: Vec3,
}
fn rgb(c: u32) -> Vec3 {
    Vec3::new(srgb((c >> 16) as u8), srgb((c >> 8) as u8), srgb(c as u8))
}
fn palette(id: &str) -> Palette {
    let (wood, steel, polish) = match id {
        "deserto" => (0x986c42, 0x656365, 0xc9c4b7),
        "neve" => (0x624c42, 0x5c6976, 0xbdcfd9),
        "neon" => (0x5d4d57, 0x525f73, 0xb3c1cc),
        "farol" => (0x8d654d, 0x546d74, 0xb3c5c4),
        "ruinas" => (0x70543c, 0x696960, 0xb7c2b0),
        "vulcao" => (0x62483e, 0x59585e, 0xb8b6bf),
        "fungos" => (0x72515a, 0x5d6270, 0xc0c0d2),
        "fazenda" => (0x906741, 0x69685f, 0xcac8ba),
        "canais" => (0x81513a, 0x5e655b, 0xb9bab0),
        "porto" => (0x765b48, 0x54646a, 0xaabcc2),
        "outono" => (0x965c3b, 0x69645b, 0xcac4b5),
        _ => (0x825b42, 0x58656b, 0xbfc5c4),
    };
    Palette {
        wood: rgb(wood),
        steel: rgb(steel),
        polish: rgb(polish),
        iron: rgb(0x45474b),
    }
}

struct Geometry(Mesh);
impl Geometry {
    fn new() -> Self {
        Self(Mesh {
            vertices: Vec::new(),
            indices: Vec::new(),
        })
    }
    fn vertex(&mut self, p: Vec3, n: Vec3, tone: Vec3) -> u32 {
        let index = self.0.vertices.len() as u32;
        self.0.vertices.push([
            p.x, p.y, p.z, n.x, n.y, n.z, tone.x, tone.y, tone.z, 0., 0., 0.,
        ]);
        index
    }
    fn quad(&mut self, p: [Vec3; 4], normal: Vec3, tone: Vec3) {
        let base = self.0.vertices.len() as u32;
        for point in p {
            self.vertex(point, normal, tone);
        }
        let order = if (p[1] - p[0]).cross(p[2] - p[0]).dot(normal) >= 0. {
            [0, 1, 2, 0, 2, 3]
        } else {
            [0, 2, 1, 0, 3, 2]
        };
        self.0.indices.extend(order.map(|i| base + i));
    }
    fn box_at(&mut self, p: Vec3, q: Quat, size: Vec3, top: Vec3, side: Vec3) {
        let get = |sign: Vec3| p + q * (size * sign * 0.5);
        for axis in 0..3 {
            let a = (axis + 1) % 3;
            let b = (axis + 2) % 3;
            for direction in [-1., 1.] {
                // Tie bottoms are buried in the floor. The plate rests on
                // the tie, so omit its bottom too instead of duplicating
                // the co-planar contact face.
                if axis == 1 && direction < 0. {
                    continue;
                }
                let mut normal = Vec3::ZERO;
                normal[axis] = direction;
                let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(u, v)| {
                    let mut sign = normal;
                    sign[a] = u;
                    sign[b] = v;
                    get(sign)
                });
                self.quad(corners, q * normal, if normal.y > 0. { top } else { side });
            }
        }
    }
    fn bolt(&mut self, p: Vec3, q: Quat, tone: Vec3) {
        let ring = |i: usize, y: f32| {
            let a = i as f32 * TAU / 6.;
            p + q * Vec3::new(a.sin() * 0.034, y, a.cos() * 0.034)
        };
        let top = p + Vec3::Y * 0.022;
        let center = self.vertex(top, Vec3::Y, tone);
        for i in 0..6 {
            self.vertex(ring(i, 0.022), Vec3::Y, tone);
        }
        for i in 0..6 {
            self.0
                .indices
                .extend([center, center + 1 + i, center + 1 + (i + 1) % 6]);
            let a = ring(i as usize, 0.);
            let b = ring((i + 1) as usize, 0.);
            let c = ring((i + 1) as usize, 0.022);
            let d = ring(i as usize, 0.022);
            let n = ((a + b) * 0.5 - p).normalize_or_zero();
            self.quad([a, b, c, d], n, tone * 0.76);
        }
    }
}

// Cross-section of the rolled steel rail, including the foot, recessed web,
// wider head and its two bright bevels. Counter-clockwise in local X/Y.
const PROFILE: [[f32; 2]; 14] = [
    [-0.100, 0.113],
    [0.100, 0.113],
    [0.100, 0.125],
    [0.034, 0.125],
    [0.034, 0.139],
    [0.079, 0.139],
    [0.079, 0.152],
    [0.061, TOP],
    [-0.061, TOP],
    [-0.079, 0.152],
    [-0.079, 0.139],
    [-0.034, 0.139],
    [-0.034, 0.125],
    [-0.100, 0.125],
];

fn rail(g: &mut Geometry, sections: &[Section], gauge: f32, palette: &Palette) {
    for (j, a) in PROFILE.iter().enumerate() {
        let b = PROFILE[(j + 1) % PROFILE.len()];
        let bright = a[1] >= 0.152 && b[1] >= 0.152;
        let tone = if bright {
            palette.polish
        } else {
            palette.steel
        };
        let face = g.0.vertices.len() as u32;
        for section in sections {
            let n = (section.lateral.normalize_or_zero() * (b[1] - a[1]) - Vec3::Y * (b[0] - a[0]))
                .normalize_or_zero();
            g.vertex(section.point(gauge + a[0], a[1]), n, tone);
            g.vertex(section.point(gauge + b[0], b[1]), n, tone);
        }
        // A given surface shares the same cross-section vertices on both
        // sides of each joint; only sharp profile edges have separate normals.
        for i in 0..sections.len() as u32 - 1 {
            let v = face + i * 2;
            g.0.indices.extend([v, v + 1, v + 3, v, v + 3, v + 2]);
        }
    }
    for (s, other) in [
        (&sections[0], &sections[1]),
        (&sections[sections.len() - 1], &sections[sections.len() - 2]),
    ] {
        let n = (s.pos - other.pos).normalize_or_zero();
        // The I-shaped concave profile is closed with four bands rather than
        // a triangle fan that would bridge the recesses of the web.
        for (low, high, low_width, high_width) in [
            (0.113, 0.125, 0.100, 0.100),
            (0.125, 0.139, 0.034, 0.034),
            (0.139, 0.152, 0.079, 0.079),
            (0.152, TOP, 0.079, 0.061),
        ] {
            g.quad(
                [
                    s.point(gauge - low_width, low),
                    s.point(gauge + low_width, low),
                    s.point(gauge + high_width, high),
                    s.point(gauge - high_width, high),
                ],
                n,
                palette.iron,
            );
        }
    }
}

fn sleeper(
    g: &mut Geometry,
    cart: &Cart,
    meters: f32,
    index: usize,
    terminal: bool,
    palette: &Palette,
) {
    let (p, q) = rail_frame(cart, meters);
    let before = rail_frame(cart, meters - 0.30).1 * Vec3::Z;
    let after = rail_frame(cart, meters + 0.30).1 * Vec3::Z;
    // The inside ends of ties need a little more space in a tight bend.
    let curved = before.dot(after) < 0.98;
    let width = if terminal {
        2.08
    } else if curved {
        1.78
    } else {
        2.02
    };
    let depth = if terminal {
        0.25
    } else if curved {
        0.14
    } else {
        0.19
    };
    let tone = palette.wood * (0.82 + (index as f32 * 2.39996).sin().abs() * 0.30);
    g.box_at(
        p + Vec3::Y * 0.086,
        q,
        Vec3::new(width, 0.056, depth),
        tone,
        tone * 0.72,
    );
    if terminal {
        // Raised, reinforced end brackets on the outside of the rails leave
        // the last axle's overhang and wheel flanges free.
        for sign in [-1., 1.] {
            g.box_at(
                p + q * Vec3::X * (sign * 0.96) + Vec3::Y * 0.156,
                q,
                Vec3::new(0.13, 0.084, 0.19),
                palette.polish,
                palette.iron,
            );
        }
    }
    for sign in [-1., 1.] {
        let at = p + q * Vec3::X * (sign * GAUGE);
        g.box_at(
            at + Vec3::Y * 0.120,
            q,
            Vec3::new(0.34, 0.012, depth * 0.90),
            palette.iron,
            palette.iron * 0.76,
        );
        for side in [-1., 1.] {
            g.bolt(
                at + q * Vec3::X * (side * 0.129) + Vec3::Y * 0.126,
                q,
                palette.steel,
            );
        }
    }
}

pub fn track(cart: &Cart, id: &str) -> Mesh {
    let sections = sections(cart);
    let mut g = Geometry::new();
    if sections.len() < 2 {
        return g.0;
    }
    let colors = palette(id);
    rail(&mut g, &sections, -GAUGE, &colors);
    rail(&mut g, &sections, GAUGE, &colors);
    // A reinforced tie near each steel end cap supports the terminal; the
    // remaining ties are evenly spaced, independent of route subdivision.
    let span = cart.total + 1.2;
    let count = (span / 0.70).ceil().max(1.) as usize;
    for i in 0..=count {
        let m = -0.60 + span * i as f32 / count as f32;
        sleeper(&mut g, cart, m, i, i == 0 || i == count, &colors);
    }
    g.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use broto_sim::{data, Config, Game};

    #[test]
    fn rails_share_joints_and_remain_under_the_wheelsets() {
        for map in &data().maps {
            let game = Game::new(
                Config {
                    mode: "escolta".into(),
                    map: map.id.clone(),
                    ..Default::default()
                },
                13,
            );
            let cart = &game.mission.cart;
            let nodes = sections(cart);
            assert!(nodes.len() >= 3, "{}", map.id);
            for (i, s) in nodes.iter().enumerate() {
                assert!(s.pos.is_finite() && s.lateral.is_finite(), "{}", map.id);
                if i > 0 {
                    let tangent = (s.pos - nodes[i - 1].pos).normalize();
                    assert!(
                        s.meters > nodes[i - 1].meters
                            && (right(tangent).dot(s.lateral) - 1.).abs() < 0.025,
                        "{}",
                        map.id
                    );
                }
                let (pos, q) = rail_frame(cart, s.meters);
                for sign in [-1., 1.] {
                    let contact = pos + q * Vec3::X * (sign * GAUGE) + Vec3::Y * TOP;
                    assert!(
                        contact.distance(s.point(sign * GAUGE, TOP)) < 0.055,
                        "{} em {:.2} m",
                        map.id,
                        s.meters
                    );
                    assert!(s.point(sign * GAUGE, TOP).distance(s.pos) < 1.30);
                }
            }
            let samples = (cart.total / 0.25).ceil() as usize;
            for i in 0..=samples {
                let travel = cart.total * i as f32 / samples as f32;
                for end in [-1., 1.] {
                    let (pos, q) = rail_frame(cart, travel + end * AXLE_OFFSET);
                    for sign in [-1., 1.] {
                        let contact = pos + q * Vec3::X * (sign * GAUGE) + Vec3::Y * TOP;
                        let separation = nodes
                            .windows(2)
                            .map(|s| {
                                let a = s[0].point(sign * GAUGE, TOP);
                                let b = s[1].point(sign * GAUGE, TOP);
                                let delta = b - a;
                                let t = ((contact - a).dot(delta) / delta.length_squared())
                                    .clamp(0., 1.);
                                contact.distance(a + delta * t)
                            })
                            .fold(f32::INFINITY, f32::min);
                        assert!(
                            separation < 0.055,
                            "{}: roda fora do trilho em {travel:.2}m",
                            map.id
                        );
                    }
                }
            }
            let mesh = track(cart, &map.id);
            assert!(!mesh.indices.is_empty() && mesh.indices.len() % 3 == 0);
            assert!(mesh.vertices.iter().flatten().all(|x| x.is_finite()));
            assert!(mesh
                .indices
                .iter()
                .all(|&i| (i as usize) < mesh.vertices.len()));
            assert!(mesh.indices.len() < 300_000, "{}", map.id);
        }
    }
}
