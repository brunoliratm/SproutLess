//! Inflated leaf crown for the orchid's passive gliding stance. It shares a
//! rig socket with the stem, and the same dynamic surface drives both render
//! passes. All points are generated in metres in actor space.
use super::{flex::Fabric, *};

const SOCKET: &str = "orchid-canopy";
const LEAVES: usize = 9;
const ROWS: usize = 15;
const COLUMNS: usize = 9;

pub(super) fn prepare(model: &mut Model) {
    if model.id != "orquidea" || !matches!(model.rig.kind, Kind::Plant) {
        return;
    }
    let body = model
        .rig
        .nodes
        .iter()
        .position(|n| n.name == "plant-body")
        .unwrap();
    let node = model.rig.nodes.len();
    model.rig.nodes.push(Node {
        name: SOCKET.into(),
        parent: body as i32,
        position: Vec3::ZERO,
        data: NodeData::default(),
    });
    let shape = Shape::new(&State {
        glide: 1.,
        ..Default::default()
    });
    let (vertices, indices) = shape.mesh(true);
    model.parts.push(Part {
        vertices,
        indices,
        node,
        surface: 1,
        surge_root: None,
        surge_accent: false,
        swing: None,
    });
}

pub(super) fn socket(node: &Node) -> bool {
    node.name == SOCKET
}

pub(super) fn sample(model: &Model, state: &State) -> Option<Fabric> {
    if model.id != "orquidea"
        || !matches!(model.rig.kind, Kind::Plant)
        || state.glide <= 0.002
        || state.dead >= 0.99
    {
        return None;
    }
    // Wardrobe pieces may follow the canopy in the upload order.
    let index = model
        .parts
        .iter()
        .rposition(|part| socket(&model.rig.nodes[part.node]))?;
    let (vertices, _) = Shape::new(state).mesh(false);
    Some(Fabric { index, vertices })
}

fn swatch(rgb: u32) -> Vec3 {
    Vec3::from_array([16, 8, 0].map(|shift| {
        let s = ((rgb >> shift) & 0xff) as f32 / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }))
}

#[derive(Default)]
struct Mesh {
    vertices: Vec<[f32; 12]>,
    indices: Vec<u32>,
    topology: bool,
}

impl Mesh {
    fn surface(
        &mut self,
        rows: usize,
        columns: usize,
        point: impl Fn(f32, f32) -> Vec3,
        color: impl Fn(f32, f32) -> Vec3,
    ) {
        let start = self.vertices.len() as u32;
        let stride = columns as u32 + 1;
        for j in 0..=rows {
            let u = j as f32 / rows as f32;
            for k in 0..=columns {
                let s = k as f32 / columns as f32;
                let p = point(u, s);
                let tangent = point((u + 0.002).min(1.), s) - point((u - 0.002).max(0.), s);
                let side = point(u, (s + 0.002).min(1.)) - point(u, (s - 0.002).max(0.));
                let n = tangent.cross(side).normalize_or(Vec3::Y);
                let c = color(u, s);
                self.vertices
                    .push([p.x, p.y, p.z, n.x, n.y, n.z, c.x, c.y, c.z, 0., 0., 0.]);
                if self.topology && j > 0 && k > 0 {
                    let a = start + (j as u32 - 1) * stride + k as u32 - 1;
                    self.indices
                        .extend([a, a + stride, a + stride + 1, a, a + stride + 1, a + 1]);
                }
            }
        }
    }

    fn rib(
        &mut self,
        path: impl Fn(f32) -> Vec3,
        radius: impl Fn(f32) -> f32,
        color: Vec3,
        axis: Vec3,
    ) {
        self.surface(
            12,
            8,
            |u, s| {
                let tangent =
                    (path((u + 0.002).min(1.)) - path((u - 0.002).max(0.))).normalize_or(Vec3::Y);
                let side = (axis - tangent * axis.dot(tangent))
                    .normalize_or(tangent.any_orthonormal_vector());
                let up = side.cross(tangent);
                let a = 2. * PI * s;
                path(u) + radius(u) * (side * a.cos() + up * a.sin())
            },
            |u, _| color * (0.78 + 0.22 * u),
        );
    }
}

struct Shape {
    open: f32,
    air: Sway,
    quiet: f32,
}

impl Shape {
    fn new(state: &State) -> Self {
        Self {
            open: ease(state.glide) * (1. - ease(state.dead)),
            air: state.sway.unwrap_or_default(),
            quiet: if state.reduced_motion { 0.12 } else { 1. },
        }
    }

    fn mesh(&self, topology: bool) -> (Vec<[f32; 12]>, Vec<u32>) {
        let mut m = Mesh {
            topology,
            ..Default::default()
        };
        let open = self.open;
        let air = self.air.direction(0.55) * self.quiet;
        // The bent stalk unfurls from the back of the flowering stem,
        // terminating above the topmost petal. The face remains underneath.
        let root = Vec3::new(0.08, 1.03, -0.075);
        let hub = root.lerp(Vec3::new(-0.03, 2.44, -0.47), open)
            + Vec3::new(air.x, air.y * 0.4, air.z) * (0.11 * open);
        let mast = |u: f32| {
            root.lerp(hub, u) - Vec3::Z * (0.13 * open * (u * PI).sin())
                + Vec3::X * (air.x * 0.065 * open * (u * PI).sin())
        };
        m.rib(
            mast,
            |u| (0.046 - 0.020 * u) * open.sqrt(),
            swatch(0x6a9b55),
            Vec3::X,
        );
        // Petioles and both faces of each fleshy blade are generated as one
        // closed profile. The changing section gives the dome a rolled edge,
        // relief along the veins and a pointed, curled tip.
        for j in 0..LEAVES {
            let a = j as f32 * PI * 2. / LEAVES as f32 + 0.18;
            let out = Vec3::new(a.sin(), 0., a.cos());
            let side = Vec3::Y.cross(out);
            let gust = self.air.leaf(out) * self.quiet;
            let len = 1.08 + 0.076 * (j as f32 * 2.83).sin();
            let bloom = open * (0.94 + 0.06 * j as f32 / (LEAVES - 1) as f32);
            let blade = |u: f32, phi: f32| {
                let angle = 2. * PI * phi;
                let w = angle.sin();
                let arch = (u * PI).sin().max(0.);
                let radius = u * len * bloom;
                let width = 0.42 * bloom * arch.powf(0.72) * (1.03 - 0.18 * u);
                let edge = width * w.abs();
                let curl = -0.46 * u * u + 0.08 * arch + 0.15 * smoothstep(0.82, 1., u);
                let folded = -0.58 * u * (1. - open);
                let lift = 0.055 * gust * u * u * open;
                let forward_lift = 0.19 * out.z * u * bloom;
                let thickness = (0.012 + 0.026 * arch) * bloom * angle.cos();
                let secondary = ((u * 7.7 - w.abs() * 1.65).rem_euclid(1.) - 0.5).abs();
                let raised_vein = (1. - 8. * secondary).max(0.).powi(2) * (1. - w.abs() * 0.6);
                let vein = ((1. - w.abs()).powi(8) * 0.09 + 0.038 * raised_vein)
                    * width
                    * angle.cos().signum();
                hub + out * radius
                    + side * (width * w)
                    + Vec3::Y
                        * ((curl + folded) * open - edge * 0.31
                            + lift
                            + forward_lift
                            + thickness
                            + vein)
            };
            let green = swatch([0x66a253, 0x78b257, 0x59915a][j % 3]);
            let gold = swatch(0xbcd882);
            m.surface(ROWS, COLUMNS * 2, blade, |u, s| {
                let a = 2. * PI * s;
                let across = a.sin().abs();
                let midrib = (1. - across).powi(12);
                let veins = ((u * 7.7 - across * 1.65).rem_euclid(1.) - 0.5).abs();
                let rib = (1. - 9. * veins).max(0.) * (1. - across * 0.30);
                green.lerp(gold, (0.10 + 0.13 * u + 0.59 * midrib + 0.13 * rib).min(1.))
                    * (0.86 + 0.14 * a.cos().abs())
            });
            // Real raised ribs follow the same bending surface, so they
            // remain embedded during opening and folding instead of floating.
            m.rib(
                |u| blade(u, 0.) + Vec3::Y * (0.004 * bloom),
                |u| (0.018 - 0.014 * u) * bloom,
                gold,
                side,
            );
        }
        (m.vertices, m.indices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outfit_does_not_receive_the_gliding_leaf_vertices() {
        let mut model = actor("orquidea");
        let index = model.parts.len() - 1;
        model.apply_costume();
        assert!(model.parts.len() > index + 1);
        let state = State {
            glide: 1.,
            ..Default::default()
        };
        let canopy = sample(&model, &state).unwrap();
        assert_eq!(canopy.index, index);
        assert_eq!(canopy.vertices.len(), model.parts[index].vertices.len());
    }

    #[test]
    fn crown_opens_from_the_stem_with_finite_normals_and_a_clear_face() {
        let model = actor("orquidea");
        let i = model.parts.len() - 1;
        let mut state = State {
            airborne: 1.,
            ..Default::default()
        };
        let closed = model.pose(0.0, &state);
        assert!(closed.matrices[i].x_axis.length_squared() < 0.000001);
        assert!(closed.matrices[i].determinant().abs() > 0.);
        assert!(closed.fabric(i).is_none());
        let collapsed = model.pose(
            0.,
            &State {
                glide: 1.,
                dead: 1.,
                ..state
            },
        );
        assert!(collapsed.matrices[i].determinant().abs() > 0.);
        assert!(collapsed.matrices[i].x_axis.length_squared() < 0.000001);
        assert!(collapsed.fabric(i).is_none());
        for amount in [0.18, 0.50, 1.] {
            state.glide = amount;
            let pose = model.pose(0.8, &state);
            assert!(pose.matrices[i].determinant().abs() > 0.);
            let points = pose.points(&model, i);
            let p = &model.parts[i];
            assert_eq!(points.len(), p.vertices.len());
            assert!(p.indices.iter().all(|i| (*i as usize) < points.len()));
            assert!(pose
                .fabric(i)
                .unwrap()
                .iter()
                .all(|v| v.iter().all(|x| x.is_finite())));
            if amount == 1. {
                let world: Vec<_> = points
                    .iter()
                    .map(|p| pose.matrices[i].transform_point3(*p))
                    .collect();
                let bounds = world
                    .iter()
                    .map(|p| p.x)
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), x| {
                        (min.min(x), max.max(x))
                    });
                assert!(bounds.1 - bounds.0 > 1.85);
                assert!(world.iter().filter(|p| p.z > 0.20).all(|p| p.y > 1.73));
            }
        }
    }
}
