//! Small physical surges on the receiver, moving petal or blade of each
//! viewmodel. Coordinates are measured on the packed weapon in its rest pose.
use super::*;
use std::f32::consts::{PI, TAU};

#[derive(Default)]
struct Growth {
    positions: Vec<Vec3>,
    colors: Vec<Vec3>,
    emissions: Vec<Vec3>,
    indices: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Material {
    base: u32,
    tip: u32,
    glow: f32,
}

const fn material(base: u32, tip: u32, glow: f32) -> Material {
    Material { base, tip, glow }
}

#[derive(Clone, Copy)]
enum Section {
    Leaf(f32),
    Pod,
    Crystal,
    Fibre,
}

impl Growth {
    fn vertex(&mut self, position: Vec3, color: Vec3, emission: Vec3) -> u32 {
        let index = self.positions.len() as u32;
        self.positions.push(position);
        self.colors.push(color);
        self.emissions.push(emission);
        index
    }

    /// A closed curve with a solid, tapered cross-section and a buried root.
    fn shoot(
        &mut self,
        root: Vec3,
        bend: Vec3,
        tip: Vec3,
        radius: f32,
        section: Section,
        surface: Material,
    ) {
        let first = self.positions.len() as u32;
        let (bands, sides, depth) = match section {
            Section::Leaf(_) => (8, 8, 0.32),
            Section::Pod => (7, 10, 0.83),
            Section::Crystal => (3, 6, 0.78),
            Section::Fibre => (8, 6, 1.),
        };
        let dark = color(surface.base);
        let light = color(surface.tip);
        for row in 0..=bands {
            let t = row as f32 / bands as f32;
            let center = root
                .lerp(root + bend, t)
                .lerp((root + bend).lerp(root + tip, t), t);
            let tangent = bend.lerp(tip - bend, t).normalize_or_zero();
            let mut side = tangent.cross(Vec3::NEG_X).normalize_or_zero();
            if side.length_squared() < 0.5 {
                side = tangent.cross(Vec3::Y).normalize_or_zero();
            }
            let ridge = side.cross(tangent).normalize_or_zero();
            let s = (PI * t).sin().max(0.);
            let envelope = match section {
                Section::Leaf(teeth) => {
                    (0.06 + 0.94 * s.powf(0.7)) * (1. - teeth * (0.5 + 0.5 * (t * TAU * 4.).cos()))
                }
                Section::Pod => 0.08 + 0.92 * s.powf(0.58),
                Section::Crystal => [0.28, 1.0, 0.84, 0.015][row],
                Section::Fibre => 0.94 * (1. - t).powf(0.62) + 0.06,
            };
            for j in 0..sides {
                let angle = TAU * j as f32 / sides as f32;
                let r = radius * envelope;
                let position =
                    center + side * (r * angle.cos()) + ridge * (r * depth * angle.sin());
                let hue = match section {
                    Section::Leaf(_) => 0.18 + 0.52 * t + 0.24 * angle.sin().abs().powi(5),
                    Section::Crystal => 0.38 + 0.45 * t + 0.12 * (j % 2) as f32,
                    Section::Pod => 0.18 + 0.67 * s + 0.12 * angle.sin(),
                    Section::Fibre => 0.25 + 0.66 * t,
                };
                let c = dark.lerp(light, hue.clamp(0., 1.));
                self.vertex(position, c, c * surface.glow * (0.38 + 0.62 * t));
            }
        }
        let ring = |row: usize, j: usize| first + (row * sides + j % sides) as u32;
        for row in 0..bands {
            for j in 0..sides {
                let a = ring(row, j);
                let b = ring(row, j + 1);
                let c = ring(row + 1, j);
                let d = ring(row + 1, j + 1);
                self.indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        for (row, top) in [(0, false), (bands, true)] {
            let center = if top { root + tip } else { root };
            let cap = self.vertex(center, if top { light } else { dark }, Vec3::ZERO);
            for j in 0..sides {
                if top {
                    self.indices
                        .extend_from_slice(&[cap, ring(row, j + 1), ring(row, j)]);
                } else {
                    self.indices
                        .extend_from_slice(&[cap, ring(row, j), ring(row, j + 1)]);
                }
            }
        }
    }

    /// A raised side seal. A closed torus with a polygonal outline also
    /// works for hexagonal wax cells and the stone settings on old equipment.
    fn seal(&mut self, center: Vec3, radius: f32, thickness: f32, sides: usize, surface: Material) {
        let first = self.positions.len() as u32;
        let segments = 6;
        for i in 0..sides {
            let a = TAU * i as f32 / sides as f32;
            let radial = Vec3::new(0., a.cos(), a.sin());
            for j in 0..segments {
                let b = TAU * j as f32 / segments as f32;
                let p = center
                    + radial * (radius + thickness * b.cos())
                    + Vec3::NEG_X * (thickness * b.sin());
                let c = color(surface.base).lerp(color(surface.tip), 0.5 + 0.43 * b.sin());
                self.vertex(p, c, c * surface.glow);
            }
        }
        for i in 0..sides {
            for j in 0..segments {
                let index =
                    |i: usize, j: usize| first + ((i % sides) * segments + j % segments) as u32;
                let (a, b, c, d) = (
                    index(i, j),
                    index(i + 1, j),
                    index(i, j + 1),
                    index(i + 1, j + 1),
                );
                self.indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }

    fn finish(self, model: &mut Model, node: usize, root: Vec3) {
        let pivot = rest_origin(model, node);
        let mut normals = vec![Vec3::ZERO; self.positions.len()];
        for tri in self.indices.chunks_exact(3) {
            let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            let normal = (self.positions[b] - self.positions[a])
                .cross(self.positions[c] - self.positions[a]);
            normals[a] += normal;
            normals[b] += normal;
            normals[c] += normal;
        }
        let vertices = self
            .positions
            .into_iter()
            .zip(normals)
            .zip(self.colors.into_iter().zip(self.emissions))
            .map(|((p, n), (c, e))| {
                let p = p - pivot;
                let n = n.try_normalize().unwrap_or(Vec3::NEG_X);
                [p.x, p.y, p.z, n.x, n.y, n.z, c.x, c.y, c.z, e.x, e.y, e.z]
            })
            .collect();
        model.parts.push(Part {
            vertices,
            indices: self.indices,
            surface: 2,
            node,
            surge_root: Some(root - pivot),
            surge_accent: false,
            swing: None,
        });
    }
}

fn rest_origin(model: &Model, node: usize) -> Vec3 {
    let mut origin = Vec3::ZERO;
    let mut current = node as i32;
    while current >= 0 {
        let n = &model.rig.nodes[current as usize];
        origin += n.position;
        current = n.parent;
    }
    origin
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The authored sockets are a few millimetres inside the original surface.
/// Multiple petals and limbs share a name, so the hint picks the physical
/// hinge on the visible side while the coordinates locate the root itself.
fn mount(
    model: &mut Model,
    name: &str,
    hint: Vec3,
    root: Vec3,
    build: impl FnOnce(&mut Growth, Vec3),
) {
    let node = model
        .rig
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.name == name)
        .min_by(|(a, _), (b, _)| {
            rest_origin(model, *a)
                .distance_squared(hint)
                .total_cmp(&rest_origin(model, *b).distance_squared(hint))
        })
        .map(|(node, _)| node);
    if let Some(node) = node {
        let mut growth = Growth::default();
        build(&mut growth, root);
        growth.finish(model, node, root);
    }
}

/// A few differently angled facets rooted in a common piece of ice, gemstone
/// or heated metal. Short lateral profiles leave the central sightline open.
fn facets(g: &mut Growth, p: Vec3, reach: f32, surface: Material) {
    for (y, z, scale) in [
        (0.013, -0.045, 1.),
        (-0.034, -0.012, 0.70),
        (0.031, 0.027, 0.65),
    ] {
        let tip = v(-reach * scale, y, z);
        g.shoot(p, tip * 0.54, tip, 0.021 * scale, Section::Crystal, surface);
    }
}

fn berries(g: &mut Growth, p: Vec3, surface: Material, stem: Material) {
    let branch = v(-0.030, 0.006, -0.019);
    g.shoot(p, branch * 0.55, branch, 0.018, Section::Fibre, stem);
    for (y, z, width) in [
        (0.025, -0.031, 0.023),
        (-0.024, -0.023, 0.024),
        (-0.004, 0.028, 0.025),
    ] {
        let tip = v(-0.058, y, z);
        g.shoot(
            p,
            branch + v(0., y * 0.5, z * 0.25),
            tip,
            width,
            Section::Pod,
            surface,
        );
    }
}

pub(super) fn weapon_growth(model: &mut Model) {
    let receiver = if matches!(model.rig.kind, Kind::Weapon) {
        "weapon-body"
    } else {
        "body"
    };
    let hint = Vec3::ZERO;
    match model.id.as_str() {
        "abacaxi" => mount(model, receiver, hint, v(-0.105, 0.045, -0.16), |g, p| {
            // New pineapple scales flare from a crown of overlapping plates.
            for (y, z, w) in [
                (0.022, -0.066, 0.027),
                (-0.028, -0.040, 0.032),
                (0.014, 0.044, 0.027),
            ] {
                g.shoot(
                    p,
                    v(-0.046, y * 0.4, z * 0.36),
                    v(-0.061, y, z),
                    w,
                    Section::Leaf(0.06),
                    material(0xa66d2b, 0xffd96b, 0.045),
                );
            }
        }),
        "pimenta" => mount(model, receiver, hint, v(-0.109, 0.01, -0.10), |g, p| {
            for (y, z, width) in [(0.025, -0.125, 0.027), (-0.038, -0.081, 0.022)] {
                g.shoot(
                    p,
                    v(-0.085, y * 0.65, -0.035),
                    v(-0.015, y, z),
                    width,
                    Section::Pod,
                    material(0xb72b24, 0xff9848, 0.10),
                );
            }
        }),
        "bambu" => mount(model, receiver, hint, v(-0.039, 0.045, -0.28), |g, p| {
            g.shoot(
                p,
                v(-0.024, 0.010, -0.033),
                v(-0.068, 0.018, -0.051),
                0.017,
                Section::Fibre,
                material(0x507c3b, 0xb7d774, 0.02),
            );
            for (y, z) in [(0.017, -0.097), (-0.026, -0.06), (0.033, 0.028)] {
                g.shoot(
                    p,
                    v(-0.053, y * 0.5, -0.010),
                    v(-0.078, y, z),
                    0.021,
                    Section::Leaf(0.02),
                    material(0x477836, 0xb8e065, 0.025),
                );
            }
        }),
        "melancia" => mount(model, receiver, hint, v(-0.112, -0.04, -0.16), |g, p| {
            g.shoot(
                p,
                v(-0.080, 0.023, -0.022),
                v(-0.028, 0.015, -0.108),
                0.049,
                Section::Leaf(0.0),
                material(0x366d3f, 0xa8d477, 0.02),
            );
            g.shoot(
                p,
                v(-0.086, 0.024, -0.023),
                v(-0.033, 0.015, -0.091),
                0.035,
                Section::Leaf(0.0),
                material(0xb26155, 0xf9a18f, 0.035),
            );
            g.shoot(
                p + v(-0.046, 0.019, -0.047),
                v(-0.003, 0., -0.012),
                v(-0.004, 0., -0.024),
                0.008,
                Section::Pod,
                material(0x343125, 0x7a5240, 0.),
            );
        }),
        "lirio" => mount(model, receiver, hint, v(-0.071, 0.045, -0.04), |g, p| {
            facets(g, p, 0.077, material(0x4d97b5, 0xd5f4ec, 0.075));
        }),
        "orquidea" => mount(model, receiver, hint, v(-0.043, 0.045, -0.28), |g, p| {
            for (y, z, w) in [
                (0.046, 0.026, 0.035),
                (-0.03, 0.027, 0.030),
                (0.003, -0.061, 0.027),
            ] {
                g.shoot(
                    p,
                    v(-0.065, y * 0.15, z * 0.32),
                    v(-0.065, y, z),
                    w,
                    Section::Leaf(0.12),
                    material(0x9b389a, 0xefa6dc, 0.045),
                );
            }
            g.shoot(
                p,
                v(-0.045, 0.003, 0.001),
                v(-0.076, 0.005, 0.),
                0.019,
                Section::Pod,
                material(0x70a9a2, 0xa9f1db, 0.075),
            );
        }),
        "cacau" => mount(model, receiver, hint, v(-0.113, 0.045, -0.16), |g, p| {
            // Grown onto the shared receiver, outside both the rotor and the
            // alternate shell arrangement.
            for (y, z) in [(0.041, 0.068), (-0.018, 0.084), (0.009, -0.065)] {
                g.shoot(
                    p,
                    v(-0.060, y * 0.55, z * 0.20),
                    v(-0.051, y, z),
                    0.025,
                    Section::Pod,
                    material(0x814b35, 0xd89c58, 0.035),
                );
            }
        }),
        "hortela" => mount(model, receiver, hint, v(-0.055, 0.01, -0.10), |g, p| {
            for (y, z, w) in [(0.031, -0.081, 0.037), (-0.045, -0.061, 0.030)] {
                g.shoot(
                    p,
                    v(-0.107, y * 0.35, -0.025),
                    v(-0.112, y, z),
                    w,
                    Section::Leaf(0.24),
                    material(0x227c5a, 0xa0e6af, 0.045),
                );
            }
        }),
        "pitaya" => {
            for (root, side) in [("fps", -1.), ("pitaya-left", 1.)] {
                mount(model, root, hint, v(0.169 * side, 0.12, -0.28), |g, p| {
                    for (y, z, w) in [(0.04, -0.065, 0.027), (-0.025, 0.057, 0.022)] {
                        g.shoot(
                            p,
                            v(0.048 * side, y * 0.50, z * 0.4),
                            v(0.046 * side, y, z),
                            w,
                            Section::Leaf(0.05),
                            material(0x2d7854, 0xc1e785, 0.025),
                        );
                    }
                });
            }
        }
        "cebola" | "maracuja" => {
            let onion = model.id == "cebola";
            for (pod, direction) in [("pod-a", -1.), ("pod-b", 1.)] {
                let x = direction * if onion { 0.076 } else { 0.119 };
                mount(model, pod, hint, v(x, 0.037, -0.082), |g, p| {
                    for (y, z, w) in [
                        (0.046, -0.085, 0.036),
                        (-0.014, -0.064, 0.025),
                        (0.049, 0.044, 0.021),
                    ] {
                        g.shoot(
                            p,
                            v(direction * 0.07, y * 0.24, z * 0.21),
                            v(direction * 0.041, y, z),
                            if onion { w } else { 0.011 },
                            if onion {
                                Section::Leaf(0.)
                            } else {
                                Section::Fibre
                            },
                            if onion {
                                material(0x785897, 0xdac0ef, 0.04)
                            } else {
                                material(0x7543a8, 0xe3bef2, 0.055)
                            },
                        );
                    }
                });
            }
        }
        "milho" => mount(
            model,
            "weapon-body",
            hint,
            v(-0.089, 0.01, -0.40),
            |g, p| {
                berries(
                    g,
                    p,
                    material(0xbe9031, 0xffe29a, 0.045),
                    material(0x9b7432, 0xd3b75b, 0.02),
                );
            },
        ),
        "coco" => mount(model, receiver, hint, v(-0.153, 0.01, -0.10), |g, p| {
            for (y, z, w) in [
                (0.038, -0.075, 0.028),
                (-0.040, -0.058, 0.032),
                (0.013, 0.072, 0.026),
            ] {
                g.shoot(
                    p,
                    v(-0.065, y * 0.45, z * 0.52),
                    v(-0.056, y, z),
                    w,
                    Section::Leaf(0.10),
                    material(0x785c40, 0xd9bd85, 0.0),
                );
            }
            g.shoot(
                p,
                v(-0.061, 0., 0.003),
                v(-0.070, 0., -0.038),
                0.017,
                Section::Pod,
                material(0xb8a27e, 0xf3e5c5, 0.025),
            );
        }),
        "lavanda" => mount(
            model,
            "weapon-petal",
            v(-0.043, 0.065, -0.01),
            v(-0.096, 0.08, -0.28),
            |g, p| {
                let stem = material(0x738d7a, 0xbbc2a6, 0.0);
                let flower = material(0x7853b5, 0xe1a9e8, 0.045);
                g.shoot(
                    p,
                    v(-0.046, 0.018, 0.027),
                    v(-0.075, 0.02, -0.080),
                    0.012,
                    Section::Fibre,
                    stem,
                );
                for (y, z, width) in [
                    (0.02, 0.021, 0.020),
                    (-0.016, -0.022, 0.023),
                    (0.021, -0.063, 0.018),
                ] {
                    g.shoot(
                        p,
                        v(-0.039, y * 0.45, z * 0.35),
                        v(-0.082, y, z),
                        width,
                        Section::Pod,
                        flower,
                    );
                }
            },
        ),
        "vitoria" => mount(model, "fps", hint, v(-0.193, 0.24, -0.4), |g, p| {
            g.shoot(
                p,
                v(-0.025, 0.005, 0.042),
                v(-0.018, -0.027, 0.089),
                0.029,
                Section::Leaf(0.04),
                material(0x408b62, 0xa1dab4, 0.025),
            );
            g.shoot(
                p,
                v(-0.032, 0.003, -0.013),
                v(-0.038, 0.012, -0.022),
                0.020,
                Section::Pod,
                material(0x358e91, 0xa4efe5, 0.06),
            );
        }),
        // The fruit follows the receiver. The shorter husk at the base opens independently.
        "bananeira" => mount(
            model,
            receiver,
            hint,
            v(-0.156, 0.045, -0.28),
            |g, p| {
                for (y, z) in [(0.031, -0.068), (-0.029, -0.055)] {
                    g.shoot(
                        p,
                        v(-0.085, y * 0.4, 0.018),
                        v(-0.062, y, z),
                        0.024,
                        Section::Pod,
                        material(0xb79d40, 0xf8e48b, 0.025),
                    );
                }
            },
        ),
        "marujo" => mount(model, "fps", hint, v(-0.175, 0.18, -0.28), |g, p| {
            // Corroded brass and marine encrustation on the cutlass shoulder.
            let bronze = material(0x53776f, 0xb9c6a1, 0.025);
            g.shoot(
                p,
                v(-0.050, 0.039, -0.02),
                v(-0.036, 0.058, -0.065),
                0.030,
                Section::Crystal,
                bronze,
            );
            g.shoot(
                p,
                v(-0.043, -0.006, 0.02),
                v(-0.031, -0.022, 0.064),
                0.023,
                Section::Crystal,
                bronze,
            );
            g.seal(
                p + v(-0.026, 0.012, 0.011),
                0.024,
                0.009,
                8,
                material(0x746349, 0xd7be84, 0.01),
            );
        }),
        "cuspidor" => mount(model, receiver, hint, v(-0.143, 0.045, -0.22), |g, p| {
            // Swollen poison reservoir and the bronze valve around its stem.
            let acid = material(0x528036, 0xb9df69, 0.07);
            g.shoot(
                p,
                v(-0.053, 0.01, -0.026),
                v(-0.072, 0.012, -0.063),
                0.033,
                Section::Pod,
                acid,
            );
            g.seal(
                p + v(-0.021, 0.0, 0.0),
                0.023,
                0.009,
                10,
                material(0x685338, 0xb69c61, 0.0),
            );
        }),
        "mergulhador" => {
            mount(model, receiver, hint, v(-0.059, 0.045, -0.4), |g, p| {
                let metal = material(0x567b7b, 0xacd3c9, 0.025);
                g.shoot(
                    p,
                    v(-0.068, 0.009, -0.026),
                    v(-0.057, 0.03, -0.108),
                    0.025,
                    Section::Crystal,
                    metal,
                );
                g.shoot(
                    p,
                    v(-0.051, -0.014, 0.025),
                    v(-0.039, -0.032, 0.087),
                    0.021,
                    Section::Crystal,
                    material(0x526d6c, 0xc1a570, 0.015),
                );
            });
            // A sea-glass setting on the brass pressure plate of the stock.
            mount(model, receiver, hint, v(-0.061, -0.04, -0.10), |g, p| {
                g.shoot(
                    p,
                    v(-0.018, 0., 0.),
                    v(-0.041, 0., 0.),
                    0.039,
                    Section::Pod,
                    material(0x6d6652, 0xbb9b58, 0.0),
                );
                g.seal(
                    p + v(-0.028, 0., 0.),
                    0.029,
                    0.008,
                    12,
                    material(0x80774d, 0xe1ca94, 0.015),
                );
                g.shoot(
                    p + v(-0.026, 0., 0.),
                    v(-0.009, 0., 0.),
                    v(-0.019, 0., 0.),
                    0.022,
                    Section::Pod,
                    material(0x40787d, 0x9de5dd, 0.055),
                );
            });
        }
        "geada" => {
            let ice = material(0x4997b8, 0xc7f5fa, 0.095);
            mount(model, "crystal", hint, v(-0.103, -0.04, -0.48), |g, p| {
                facets(g, p, 0.073, ice);
            });
            mount(model, receiver, hint, v(-0.049, -0.04, 0.02), |g, p| {
                g.shoot(
                    p,
                    v(-0.028, 0.009, -0.012),
                    v(-0.049, 0.025, -0.041),
                    0.017,
                    Section::Crystal,
                    ice,
                );
                g.shoot(
                    p,
                    v(-0.030, -0.012, 0.009),
                    v(-0.035, -0.024, 0.051),
                    0.014,
                    Section::Crystal,
                    ice,
                );
            });
        }
        "roqueiro" => mount(model, receiver, hint, v(-0.143, 0.045, -0.10), |g, p| {
            // The guitar's resonator grows a lacquered, jagged bridge of metal.
            for (y, z, w) in [
                (0.027, -0.059, 0.024),
                (-0.033, -0.027, 0.033),
                (-0.013, 0.058, 0.021),
            ] {
                g.shoot(
                    p,
                    v(-0.053, y * 0.35, z * 0.4),
                    v(-0.059, y, z),
                    w,
                    Section::Crystal,
                    material(0x754475, 0xe7a0dc, 0.065),
                );
            }
        }),
        "bomba" => mount(model, receiver, hint, v(-0.130, 0.045, -0.40), |g, p| {
            let metal = material(0x674b39, 0xd69648, 0.02);
            let hot = material(0xbd5b30, 0xf9c76d, 0.08);
            g.shoot(
                p,
                v(-0.042, -0.014, -0.029),
                v(-0.062, -0.02, -0.071),
                0.029,
                Section::Crystal,
                metal,
            );
            g.seal(p + v(-0.029, 0.0, 0.), 0.030, 0.008, 9, hot);
            g.shoot(
                p,
                v(-0.04, 0.013, 0.032),
                v(-0.039, 0.022, 0.073),
                0.018,
                Section::Crystal,
                metal,
            );
        }),
        "apicultor" => mount(model, receiver, hint, v(-0.130, 0.045, -0.16), |g, p| {
            // Three honeycomb cells share the exposed wax backing.
            let wax = material(0xa76e32, 0xefc369, 0.025);
            g.shoot(
                p,
                v(-0.030, 0.0, 0.0),
                v(-0.061, 0.005, -0.007),
                0.045,
                Section::Pod,
                wax,
            );
            for (y, z) in [(0.017, -0.024), (-0.018, -0.020), (0., 0.016)] {
                g.seal(
                    p + v(-0.044, y, z),
                    0.022,
                    0.006,
                    6,
                    material(0xc78d3c, 0xffd681, 0.045),
                );
            }
        }),
        "maquinista" => {
            // The receiver remains with the stock as its two barrel forms
            // change. The compact manifold leaves the loading hinge clear.
            mount(model, receiver, hint, v(-0.094, 0.045, -0.10), |g, p| {
                let pipe = material(0x675a43, 0xd9b570, 0.015);
                g.shoot(
                    p,
                    v(-0.061, 0.048, 0.015),
                    v(-0.034, 0.051, 0.065),
                    0.019,
                    Section::Fibre,
                    pipe,
                );
                g.shoot(
                    p,
                    v(-0.048, -0.022, 0.008),
                    v(-0.030, -0.018, 0.075),
                    0.024,
                    Section::Crystal,
                    material(0x596d71, 0xb4bdad, 0.025),
                );
                g.seal(
                    p + v(-0.033, 0.021, 0.015),
                    0.025,
                    0.008,
                    10,
                    material(0xb0783e, 0xffd18b, 0.045),
                );
            });
        }
        "ferreiro" => mount(model, "fps", hint, v(-0.211, 0.18, -0.34), |g, p| {
            // Glowing temper between the solid hammer-head reinforcement ribs.
            for (y, z) in [(0.033, -0.053), (-0.037, -0.042), (0.0, 0.05)] {
                g.shoot(
                    p,
                    v(-0.028, y * 0.65, z * 0.5),
                    v(-0.037, y, z),
                    0.022,
                    Section::Crystal,
                    material(0x753d33, 0xf49a4f, 0.085),
                );
            }
        }),
        "arqueiro" => {
            // Each growth belongs to its own bow limb and keeps the nock,
            // string and arrow unobstructed during a complete draw.
            let stone = material(0x476c70, 0xb7d6ce, 0.04);
            let gold = material(0x94794f, 0xe3c993, 0.02);
            // The upper crest projects to the outside of the viewmodel,
            // following the curve of the limb above and beside the sight.
            mount(model, "bow-upper", hint, v(0.024, 0.31, -0.34), |g, p| {
                g.shoot(
                    p,
                    v(0.039, 0.032, -0.008),
                    v(0.042, 0.064, 0.006),
                    0.018,
                    Section::Crystal,
                    stone,
                );
                g.shoot(
                    p,
                    v(0.032, -0.012, 0.005),
                    v(0.030, -0.035, 0.024),
                    0.013,
                    Section::Crystal,
                    gold,
                );
            });
            mount(model, "bow-lower", hint, v(-0.030, -0.31, -0.34), |g, p| {
                g.shoot(
                    p,
                    v(-0.055, -0.037, -0.008),
                    v(-0.047, -0.094, 0.006),
                    0.023,
                    Section::Crystal,
                    stone,
                );
                g.shoot(
                    p,
                    v(-0.050, 0.020, 0.0),
                    v(-0.039, 0.065, 0.037),
                    0.016,
                    Section::Crystal,
                    gold,
                );
            });
        }
        "medico" => {
            let jade = material(0x427f75, 0x63f4c6, 0.24);
            // Outer reinforcement on each fixed reagent guide leaves both
            // openings, the plungers and the central aiming line clear.
            for side in [-1., 1.] {
                mount(
                    model,
                    receiver,
                    hint,
                    v(side * 0.101, 0.039, -0.19),
                    |g, p| {
                        for (y, z) in [(0.030, -0.054), (-0.024, 0.021)] {
                            let tip = v(side * 0.061, y, z);
                            g.shoot(p, tip * 0.45, tip, 0.017, Section::Crystal, jade);
                        }
                    },
                );
            }
        }
        "cartografo" => {
            let gold = material(0x917a42, 0xffd267, 0.13);
            mount(model, receiver, hint, v(-0.124, 0.067, -0.104), |g, p| {
                facets(g, p, 0.079, gold);
            });
        }
        "ninja" => {
            let edge = material(0x655586, 0xc695ff, 0.19);
            // Growth runs along the back of the curved blade, away from the
            // glove and the physical cutting edge.
            for (part, side) in [("escultura", 1.), ("knife-left", -1.)] {
                mount(model, part, hint, v(-0.043 * side, 0.19, -0.37), |g, p| {
                    g.shoot(
                        p,
                        v(-0.042 * side, 0.048, -0.088),
                        v(-0.020 * side, 0.107, -0.20),
                        0.019,
                        Section::Crystal,
                        edge,
                    );
                    g.shoot(
                        p,
                        v(-0.047 * side, -0.017, 0.018),
                        v(-0.068 * side, -0.042, 0.039),
                        0.012,
                        Section::Crystal,
                        edge,
                    );
                });
            }
        }
        _ => {}
    }
}

/// Check the actual receiver cross-section, including posed petals and
/// duplicated weapons. A stable pivot can still be in empty space.
#[test]
fn surge_sockets_stay_between_the_sides_of_the_weapon() {
    use crate::{State, PLANT_IDS, UNDEAD_WEAPON_IDS};
    for id in PLANT_IDS.into_iter().chain(UNDEAD_WEAPON_IDS) {
        let Some(model) = crate::weapon(id) else {
            continue;
        };
        for (aim, reload, kick) in [(0., 0., 0.), (1., 0., 0.7), (0., 0.5, 0.)] {
            let pose = model.pose(
                0.8,
                &State {
                    surge: 1.,
                    aim,
                    reload,
                    kick,
                    ..Default::default()
                },
            );
            for (index, detail) in model.parts.iter().enumerate() {
                let Some(root) = detail.surge_root else {
                    continue;
                };
                let local = pose.matrices[index].inverse();
                let mut sides = [false; 2];
                // Cast a line through the pivot along the local X axis.
                for (mesh, &mat) in model.parts.iter().zip(&pose.matrices) {
                    if mesh.surge_root.is_some() || mat.x_axis.length_squared() < 1e-6 {
                        continue;
                    }
                    let transform = local * mat;
                    let point = |j: u32| {
                        transform.transform_point3(Vec3::from_slice(&mesh.vertices[j as usize]))
                            - root
                    };
                    for tri in mesh.indices.chunks_exact(3) {
                        let triangle = [point(tri[0]), point(tri[1]), point(tri[2])];
                        if let Some(hit) =
                            crate::intersects_edge(-2. * Vec3::X, 2. * Vec3::X, triangle)
                        {
                            sides[usize::from(hit.x > 0.)] = true;
                            if sides == [true; 2] {
                                break;
                            }
                        }
                    }
                    if sides == [true; 2] {
                        break;
                    }
                }
                assert_eq!(
                    sides, [true; 2],
                    "{id} socket {root:?}, aim={aim} reload={reload}"
                );
            }
        }
    }
}
