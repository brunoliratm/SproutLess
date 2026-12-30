//! Character-specific botanical growth. The additional meshes are small,
//! solid sculptures rooted inside the existing plant or attached to a moving
//! flower hinge. Their local pivot remains attached throughout the transition.
use super::*;
use std::f32::consts::{PI, TAU};

#[derive(Default)]
struct Sculpture {
    positions: Vec<Vec3>,
    colors: Vec<Vec3>,
    emissions: Vec<Vec3>,
    indices: Vec<u32>,
}

impl Sculpture {
    fn vertex(&mut self, p: Vec3, c: Vec3, e: Vec3) -> u32 {
        let i = self.positions.len() as u32;
        self.positions.push(p);
        self.colors.push(c);
        self.emissions.push(e);
        i
    }

    // A solid, smooth surface formed from cross sections. The ordered rings
    // run from the attachment to the tip; the small ends are capped.
    fn profile<F>(&mut self, bands: usize, sides: usize, sample: F)
    where
        F: Fn(f32, f32) -> (Vec3, Vec3, Vec3),
    {
        let first = self.positions.len() as u32;
        for row in 0..=bands {
            let t = row as f32 / bands as f32;
            for j in 0..sides {
                let a = TAU * j as f32 / sides as f32;
                let (p, c, e) = sample(t, a);
                self.vertex(p, c, e);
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
        for (row, front) in [(0, false), (bands, true)] {
            let center = (0..sides)
                .map(|j| self.positions[ring(row, j) as usize])
                .sum::<Vec3>()
                / sides as f32;
            let i = ring(row, 0) as usize;
            let cap = self.vertex(center, self.colors[i], self.emissions[i]);
            for j in 0..sides {
                if front {
                    self.indices
                        .extend_from_slice(&[cap, ring(row, j + 1), ring(row, j)]);
                } else {
                    self.indices
                        .extend_from_slice(&[cap, ring(row, j), ring(row, j + 1)]);
                }
            }
        }
    }

    fn finish(self, model: &mut Model, node: usize, root: Vec3) {
        // Area-weighted normals retain raised veins and bevels while keeping
        // the large petal and fruit surfaces softly sculpted.
        let mut normals = vec![Vec3::ZERO; self.positions.len()];
        for triangle in self.indices.chunks_exact(3) {
            let [a, b, c] = [
                triangle[0] as usize,
                triangle[1] as usize,
                triangle[2] as usize,
            ];
            let n = (self.positions[b] - self.positions[a])
                .cross(self.positions[c] - self.positions[a]);
            normals[a] += n;
            normals[b] += n;
            normals[c] += n;
        }
        let pivot = model.rig.nodes[node].position;
        let vertices = self
            .positions
            .into_iter()
            .zip(normals)
            .zip(self.colors.into_iter().zip(self.emissions))
            .map(|((p, n), (c, e))| {
                let p = p - pivot;
                let n = n.try_normalize().unwrap_or(Vec3::Y);
                [p.x, p.y, p.z, n.x, n.y, n.z, c.x, c.y, c.z, e.x, e.y, e.z]
            })
            .collect();
        model.parts.push(Part {
            vertices,
            indices: self.indices,
            surface: 1,
            node,
            surge_root: Some(root - pivot),
            surge_accent: false,
            swing: None,
        });
    }

    fn blade(
        &mut self,
        from: [f32; 3],
        bend: [f32; 3],
        to: [f32; 3],
        normal: [f32; 3],
        style: Blade,
    ) {
        let from = Vec3::from_array(from);
        let bend = Vec3::from_array(bend);
        let to = Vec3::from_array(to);
        let preferred = Vec3::from_array(normal).normalize();
        let base = color(style.base);
        let tip = color(style.tip);
        let inner = color(style.inner.unwrap_or(style.tip));
        let (bands, sides) = if style.width <= 0.12 { (7, 6) } else { (10, 8) };
        let surface = |t: f32, a: f32| {
            let center = from.lerp(bend, t).lerp(bend.lerp(to, t), t);
            let tangent = (bend - from).lerp(to - bend, t).normalize();
            let side = section_side(tangent, preferred);
            let ridge = side.cross(tangent);
            let scallop = 1. - style.serration * (1. - (t * TAU * 5.).cos()) * 0.5;
            let radius = ((PI * t).sin().max(0.).powf(style.shape) * scallop + 0.005) * style.width;
            let thickness = radius * style.depth;
            let p = center + side * (a.cos() * radius) + ridge * (a.sin() * thickness);
            let vein = a.sin().max(0.).powi(6) * 0.16;
            let outer = base.lerp(tip, 0.18 + 0.72 * t + vein.min(0.1));
            let mut c = outer;
            if style.inner.is_some() {
                let exposed = a.sin().max(0.).powf(0.45) * (0.58 + 0.30 * t);
                c = c.lerp(inner, exposed);
            }
            match style.pattern {
                BladePattern::Rind => {
                    let stripes = (t * TAU * 2. + a.sin() * 2.).sin() * 0.5 + 0.5;
                    c = color(0x306b4d).lerp(color(0x9bc564), stripes.powi(3));
                    let face = a.sin().max(0.);
                    c = c.lerp(color(0xe8dfad), smoothstep(0.10, 0.40, face));
                    c = c.lerp(inner, smoothstep(0.40, 0.76, face));
                }
                BladePattern::Ribs => {
                    c *= 0.69 + 0.31 * (a.cos() * PI * 2. + t * 1.0).cos().abs();
                }
                BladePattern::Water => {
                    let ripple = (t * PI * 3.).cos().max(0.).powi(2);
                    c = c.lerp(color(0x50bbcb), 0.64 * ripple);
                    c = c.lerp(color(0xe8ffff), a.cos().powi(6) * 0.85);
                }
                BladePattern::Plain => {}
            }
            (p, c, c * style.glow * (0.35 + 0.65 * t))
        };
        self.profile(bands, sides, &surface);
        if matches!(style.pattern, BladePattern::Rind) {
            // Embed the dark seeds in the cut face, keeping them attached to
            // the same growing rind surface even while it unfolds.
            for (t, a) in [(0.4, PI * 0.25), (0.6, PI * 0.75), (0.7, PI * 0.5)] {
                let (p, _, _) = surface(t, a);
                self.fruit(
                    p - preferred * 0.008,
                    Vec3::new(0.022, 0.034, 0.015),
                    (0x452b24, 0x715045),
                    0.,
                    0.,
                    0.,
                );
            }
        }
    }

    fn tube(
        &mut self,
        points: &[Vec3],
        radii: &[f32],
        preferred: Vec3,
        colors: (u32, u32),
        glow: f32,
    ) {
        debug_assert_eq!(points.len(), radii.len());
        let last = points.len() - 1;
        let base = color(colors.0);
        let tip = color(colors.1);
        let sides = if radii.iter().copied().fold(0., f32::max) <= 0.05 {
            6
        } else {
            8
        };
        self.profile(last, sides, |t, a| {
            let i = (t * last as f32).round() as usize;
            let tangent = (points[(i + 1).min(last)] - points[i.saturating_sub(1)]).normalize();
            let side = section_side(tangent, preferred);
            let front = side.cross(tangent);
            let p = points[i] + radii[i] * (side * a.cos() + front * a.sin());
            let c = base.lerp(tip, 0.15 + 0.75 * t);
            (p, c, c * glow)
        });
    }

    /// A fruit or popped kernel. The folds narrow towards the two poles.
    fn fruit(
        &mut self,
        center: Vec3,
        size: Vec3,
        palette: (u32, u32),
        lobes: f32,
        phase: f32,
        glow: f32,
    ) {
        let dark = color(palette.0);
        let light = color(palette.1);
        let (bands, sides) = if size.max_element() <= 0.08 {
            (5, 8)
        } else {
            (9, 12)
        };
        self.profile(bands, sides, |t, a| {
            let phi = PI * t;
            let d = Vec3::new(phi.sin() * a.cos(), -phi.cos(), phi.sin() * a.sin());
            let seam = (a * lobes + phase).cos();
            let fold = if lobes > 0. {
                (1. - seam) * 0.5 * phi.sin()
            } else {
                0.
            };
            let p = center + d * size * (1. - fold * 0.32);
            let c = dark.lerp(light, 0.34 + t * 0.58 - fold * 0.30);
            (p, c, c * glow * t)
        });
    }

    /// Beveled, visibly planar gemstone. The small ring at the base stays
    /// buried in the attachment, and alternating facets catch the light.
    fn gem(
        &mut self,
        from: Vec3,
        to: Vec3,
        width: f32,
        colors: (u32, u32),
        sides: usize,
        glow: f32,
    ) {
        let axis = (to - from).normalize();
        let side = section_side(axis, Vec3::Z);
        let front = side.cross(axis);
        let dark = color(colors.0);
        let light = color(colors.1);
        let ring = |j: usize, t: f32, r: f32| {
            let a = j as f32 * TAU / sides as f32;
            from.lerp(to, t) + r * width * (side * a.cos() + front * a.sin())
        };
        for j in 0..sides {
            let p = ring(j, 0., 0.57);
            let q = ring(j + 1, 0., 0.57);
            let r = ring(j, 0.37, 1.);
            let s = ring(j + 1, 0.37, 1.);
            let x = ring(j, 0.82, 0.68);
            let y = ring(j + 1, 0.82, 0.68);
            let c = dark.lerp(light, if j % 2 == 0 { 0.47 } else { 0.7 });
            for (points, tints) in [
                ([from, p, q], [dark; 3]),
                ([p, r, q], [dark, c, dark]),
                ([q, r, s], [dark, c, c]),
                ([r, x, s], [c, light, c]),
                ([s, x, y], [c, light, light]),
                ([x, to, y], [light; 3]),
            ] {
                for (pos, tint) in points.into_iter().zip(tints) {
                    let i = self.vertex(pos, tint, tint * glow);
                    self.indices.push(i);
                }
            }
        }
    }
}

fn section_side(tangent: Vec3, normal: Vec3) -> Vec3 {
    tangent.cross(normal).try_normalize().unwrap_or_else(|| {
        tangent
            .cross(if tangent.x.abs() < 0.8 {
                Vec3::X
            } else {
                Vec3::Y
            })
            .normalize()
    })
}

#[derive(Clone, Copy)]
enum BladePattern {
    Plain,
    Rind,
    Ribs,
    Water,
}

#[derive(Clone, Copy)]
struct Blade {
    width: f32,
    depth: f32,
    shape: f32,
    serration: f32,
    base: u32,
    tip: u32,
    inner: Option<u32>,
    glow: f32,
    pattern: BladePattern,
}
impl Blade {
    fn new(width: f32, base: u32, tip: u32) -> Self {
        Self {
            width,
            depth: 0.20,
            shape: 0.77,
            serration: 0.,
            base,
            tip,
            inner: None,
            glow: 0.,
            pattern: BladePattern::Plain,
        }
    }
    fn thick(self, depth: f32) -> Self {
        Self { depth, ..self }
    }
    fn rounded(self) -> Self {
        Self {
            shape: 0.49,
            ..self
        }
    }
    fn jagged(self, serration: f32) -> Self {
        Self { serration, ..self }
    }
    fn inner(self, inner: u32) -> Self {
        Self {
            inner: Some(inner),
            ..self
        }
    }
    fn lit(self, glow: f32) -> Self {
        Self { glow, ..self }
    }
    fn seeded(self) -> Self {
        Self {
            pattern: BladePattern::Rind,
            ..self
        }
    }
    fn ribbed(self) -> Self {
        Self {
            pattern: BladePattern::Ribs,
            ..self
        }
    }
    fn pointed(self) -> Self {
        Self { shape: 1.1, ..self }
    }
}

fn group<F>(model: &mut Model, name: &str, ordinal: usize, root: [f32; 3], build: F)
where
    F: FnOnce(&mut Sculpture),
{
    let node = model
        .rig
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.name == name)
        .nth(ordinal)
        .map(|(i, _)| i)
        .expect("authored botanical Surge socket");
    let mut mesh = Sculpture::default();
    build(&mut mesh);
    mesh.finish(model, node, Vec3::from_array(root));
}
fn body<F>(model: &mut Model, root: [f32; 3], build: F)
where
    F: FnOnce(&mut Sculpture),
{
    group(model, "plant-body", 0, root, build);
}

pub(super) fn plant_growth(model: &mut Model) {
    match model.id.as_str() {
        "abacaxi" => crown_closed(model),
        "pimenta" => live_embers(model),
        "bambu" => forest_eye(model),
        "melancia" => sticky_pulp(model),
        "lirio" => frozen_dew(model),
        "orquidea" => violet_crackle(model),
        "cacau" => double_roast(model),
        "hortela" => fresh_sap(model),
        "pitaya" => ruby_claws(model),
        "cebola" => strong_tears(model),
        "milho" => full_harvest(model),
        "maracuja" => sweet_wind(model),
        "coco" => braided_husk(model),
        "lavanda" => calm_blossoms(model),
        "vitoria" => water_mirror(model),
        "bananeira" => loose_peel(model),
        "dioneia" => wild_hunger(model),
        _ => {}
    }
}

fn crown_closed(model: &mut Model) {
    body(model, [0., 1.62, 0.], |mesh| {
        // An interleaved crown of hard gold-green bracts. Their outer tips
        // overlap the existing slender green crown without hiding the face.
        for i in 0..7 {
            let a = i as f32 * TAU / 7.;
            let (x, z) = a.sin_cos();
            let height = 2.32 + 0.10 * (i as f32 * 2.3).sin();
            mesh.blade(
                [x * 0.13, 1.65, z * 0.12],
                [x * 0.48, 1.99, z * 0.39],
                [x * 0.39, height, z * 0.31],
                [x, 0., z],
                Blade::new(0.145, 0x77832e, 0xfbd060)
                    .thick(0.32)
                    .inner(0xffe482)
                    .lit(0.04),
            );
            mesh.gem(
                Vec3::new(x * 0.415, height - 0.12, z * 0.33),
                Vec3::new(x * 0.36, height + 0.065, z * 0.29),
                0.049,
                (0xbc7422, 0xffed7d),
                5,
                0.08,
            );
        }
        for i in 0..5 {
            let a = (i as f32 + 0.5) * TAU / 5.;
            let (x, z) = a.sin_cos();
            mesh.blade(
                [x * 0.14, 1.64, z * 0.13],
                [x * 0.49, 1.78, z * 0.44],
                [x * 0.70, 2.09, z * 0.58],
                [x, 0.4, z],
                Blade::new(0.13, 0x617f38, 0xe9c553).thick(0.24),
            );
        }
    });
}

fn live_embers(model: &mut Model) {
    body(model, [0.61, 0.82, 0.27], |mesh| {
        // The curled pepper continues into a twisting tongue of flame.
        // Keep the hot core on both faces so the curl reads from behind.
        mesh.profile(15, 10, |t, a| {
            let center = Vec3::new(
                0.61 + 0.44 * (t * PI * 0.55).sin() + 0.095 * (t * TAU).sin(),
                0.82 + t * (0.35 + 0.45 * t),
                0.28 + 0.065 * (t * TAU).sin(),
            );
            let width = 0.18 * (PI * t).sin().max(0.).powf(0.72) * (1.43 - t);
            let p = center + width * Vec3::new(a.cos(), -0.36 * a.cos(), 0.57 * a.sin());
            let rind = color(0xb12620).lerp(color(0xff8732), t);
            let c = rind.lerp(color(0xffda59), a.sin().powi(4) * (1. - t * 0.6));
            (p, c, c * 0.23)
        });
        for (end, bend, width) in [
            ([1.26, 1.32, 0.24], [1.03, 0.76, 0.16], 0.115),
            ([0.84, 1.27, 0.63], [0.91, 0.86, 0.60], 0.125),
            ([0.93, 1.32, -0.10], [1.04, 0.82, -0.09], 0.12),
        ] {
            mesh.blade(
                [0.58, 0.79, 0.32],
                bend,
                end,
                [0., 0., 1.],
                Blade::new(width, 0xb1251c, 0xff8a24)
                    .thick(0.31)
                    .inner(0xffba38)
                    .lit(0.16),
            );
        }
        mesh.blade(
            [0.61, 0.84, 0.37],
            [0.80, 0.94, 0.46],
            [0.76, 1.43, 0.48],
            [0., 0., 1.],
            Blade::new(0.10, 0xf58018, 0xffec90).lit(0.21),
        );
    });
    body(model, [0.18, 1.64, 0.00], |mesh| {
        // Smaller orange bracts grow backwards from the real fruit calyx.
        for i in 0..4 {
            let a = 0.9 + i as f32 * 0.82;
            let (x, z) = a.sin_cos();
            mesh.blade(
                [0.17 + x * 0.05, 1.65, z * 0.06],
                [0.17 + x * 0.23, 1.81, z * 0.20],
                [0.17 + x * 0.36, 1.99, z * 0.32],
                [x, 0., z],
                Blade::new(0.075, 0xc26834, 0xffbc50).lit(0.08),
            );
        }
    });
}

fn forest_eye(model: &mut Model) {
    // Bamboo develops rigid, segmented young shoots on the three tallest
    // culms. Their leaf pairs form a pointed watchful canopy above the face.
    for (x, y, z, lean) in [
        (-0.55, 1.57, -0.17, -0.32),
        (0.02, 1.88, 0.06, 0.),
        (0.48, 2.01, -0.22, 0.27),
    ] {
        body(model, [x, y, z], |mesh| {
            let end = Vec3::new(x + lean, (y + 0.55).min(2.42), z - 0.03);
            let stem = [
                Vec3::new(x, y - 0.07, z),
                Vec3::new(x + lean * 0.2, y + 0.15, z),
                Vec3::new(x + lean * 0.5, y + 0.32, z - 0.02),
                end,
            ];
            mesh.tube(
                &stem,
                &[0.079, 0.071, 0.058, 0.03],
                Vec3::Z,
                (0x4a823b, 0xa5ca62),
                0.02,
            );
            for j in 1..=2 {
                let p = stem[j];
                mesh.tube(
                    &[p - Vec3::Y * 0.014, p + Vec3::Y * 0.014],
                    &[0.083 - j as f32 * 0.007, 0.080 - j as f32 * 0.007],
                    Vec3::Z,
                    (0x355a35, 0x749c4b),
                    0.,
                );
            }
            // Two arched leaves frame an amber seed above the central culm.
            // Position it ahead of the animated tuft, clear of the eyes.
            if lean == 0. {
                let bud = Vec3::new(x, 2.28, 0.22);
                mesh.tube(
                    &[stem[1], stem[2], bud],
                    &[0.055, 0.048, 0.035],
                    Vec3::X,
                    (0x467834, 0xd4ce57),
                    0.03,
                );
                mesh.fruit(
                    bud,
                    Vec3::new(0.117, 0.127, 0.094),
                    (0xbe7724, 0xffed76),
                    0.,
                    0.,
                    0.15,
                );
                for s in [-1., 1.] {
                    for h in [-1., 1.] {
                        mesh.blade(
                            (bud + Vec3::Y * h * 0.086).to_array(),
                            [x + s * 0.18, 2.28 + h * 0.18, 0.25],
                            [x + s * 0.41, 2.33, 0.19],
                            [0., 0., 1.],
                            Blade::new(0.063, 0x215638, 0xb9de5a).inner(0x7bb634),
                        );
                    }
                }
                return;
            }
            for s in [-1., 1.] {
                let p = stem[2];
                mesh.blade(
                    p.to_array(),
                    [p.x + s * 0.22, p.y + 0.23, p.z - 0.04],
                    [p.x + s * 0.40, p.y + 0.13, p.z - 0.12],
                    [0., 0., 1.],
                    Blade::new(0.073, 0x245d3a, 0x93cb65)
                        .pointed()
                        .ribbed()
                        .lit(0.025),
                );
            }
            mesh.blade(
                (stem[2] + Vec3::Y * 0.03).to_array(),
                [end.x + 0.02, end.y + 0.01, end.z + 0.03],
                [end.x + lean * 0.40, end.y + 0.12, end.z - 0.07],
                [0., 0., 1.],
                Blade::new(0.09, 0x377b43, 0xc5dc65).pointed().ribbed(),
            );
        });
    }
}

fn sticky_pulp(model: &mut Model) {
    // Split watermelon rind forms curved shields with pale pith and red pulp
    // showing on the inner faces. Their attachments avoid the seed cannon.
    for s in [-1., 1.] {
        body(model, [s * 0.49, 0.71, -0.09], |mesh| {
            mesh.blade(
                [s * 0.44, 0.56, -0.12],
                [s * 0.98, 0.70, -0.15],
                [s * 1.03, 1.43, -0.16],
                [0., 0., 1.],
                Blade::new(0.225, 0x285d42, 0xb2cf7c)
                    .thick(0.31)
                    .rounded()
                    .inner(0xe65e58)
                    .seeded(),
            );
            mesh.blade(
                [s * 0.43, 0.56, -0.24],
                [s * 0.83, 0.83, -0.46],
                [s * 0.68, 1.32, -0.50],
                [0., 0., 1.],
                Blade::new(0.17, 0x2d6d43, 0xadcf76)
                    .thick(0.26)
                    .inner(0xd95354)
                    .seeded(),
            );
        });
    }
    body(model, [0., 1.17, -0.33], |mesh| {
        mesh.blade(
            [0., 1.13, -0.38],
            [0.12, 1.48, -0.59],
            [0.08, 1.72, -0.83],
            [0., 1., 0.],
            Blade::new(0.23, 0x296c49, 0x83be70).inner(0xf29b86),
        );
    });
}

fn frozen_dew(model: &mut Model) {
    // Crystals are placed on the rear of the lily's actual rotating blossom.
    group(model, "flutter", 0, [0., 1.43, 0.01], |mesh| {
        for i in 0..6 {
            let a = i as f32 * TAU / 6. + 0.28;
            let (x, y) = a.sin_cos();
            let root = Vec3::new(x * 0.12, 1.43 + y * 0.12, -0.105);
            let tip = Vec3::new(x * 0.84, 1.43 + y * 0.84, -0.34);
            mesh.gem(root, tip, 0.092, (0x6fa6c4, 0xdbfaff), 6, 0.15);
            // Fork each ice needle into a snowflake beyond the petal rim.
            for s in [-1., 1.] {
                let branch = root.lerp(tip, 0.77) + Vec3::new(-y, x, 0.) * (s * 0.155);
                mesh.gem(
                    root.lerp(tip, 0.54),
                    branch,
                    0.048,
                    (0x488ebe, 0xcbfbff),
                    5,
                    0.13,
                );
            }
        }
    });
    body(model, [-0.10, 0.65, -0.02], |mesh| {
        for s in [-1., 1.] {
            mesh.gem(
                Vec3::new(-0.10, 0.66, -0.03),
                Vec3::new(s * 0.60, 1.04, -0.16),
                0.078,
                (0x61b0ba, 0xcfedff),
                6,
                0.10,
            );
        }
    });
}

fn violet_crackle(model: &mut Model) {
    // A second orchid corolla, with deeper violet, undulating petal edges and
    // a turquoise vein on the three largest sepals. Distinct from ice shards.
    group(model, "flutter", 0, [0., 1.45, 0.], |mesh| {
        for (a, radius, width) in [
            (0.0_f32, 0.86, 0.24),
            (1.05, 0.91, 0.24),
            (-1.05, 0.91, 0.24),
            (2.15, 0.78, 0.20),
            (-2.15, 0.78, 0.20),
        ] {
            let (x, y) = a.sin_cos();
            // The two lower sepals join farther along the thicker part of
            // the original petal, where their rear surface overlaps it.
            let start = if a.abs() > 2. {
                [x * 0.23, 1.45 + y * 0.23, -0.075]
            } else {
                [x * 0.12, 1.45 + y * 0.12, -0.12]
            };
            let bend = [x * radius * 0.73, 1.45 + y * radius * 0.73, -0.30];
            let end = [x * radius, 1.45 + y * radius, -0.11];
            mesh.blade(
                start,
                bend,
                end,
                [0., 0., 1.],
                Blade::new(width, 0x672d91, 0xa270e2)
                    .rounded()
                    .jagged(0.19)
                    .inner(0x8454bf)
                    .lit(0.065),
            );
            // A kinked turquoise vein follows the convex back of the sepal
            // to a bright fork projecting beyond the pink inner corolla.
            let vein = |t: f32, lateral: f32| {
                let base = Vec3::from_array(start);
                let control = Vec3::from_array(bend);
                let mid = base
                    .lerp(control, t)
                    .lerp(control.lerp(Vec3::from_array(end), t), t);
                let lift = width * 0.20 * (PI * t).sin().sqrt();
                mid + Vec3::new(y * lateral, -x * lateral, -lift)
            };
            let path = [
                vein(0.13, 0.),
                vein(0.4, -0.064),
                vein(0.5, 0.071),
                vein(0.8, -0.025),
                Vec3::from_array(end),
            ];
            mesh.tube(
                &path,
                &[0.032, 0.030, 0.025, 0.018, 0.004],
                Vec3::Z,
                (0x5b91d0, 0xbcffff),
                0.28,
            );
            mesh.gem(
                path[2],
                path[3] + Vec3::new(y * 0.205, -x * 0.205, 0.10),
                0.043,
                (0x648aec, 0xbefbff),
                4,
                0.28,
            );
        }
    });
}

fn double_roast(model: &mut Model) {
    // Branch backwards below the crown, then rise behind the fluttering
    // leaves. This keeps the whole growth path clear, even at partial scale.
    let root = Vec3::new(0.13, 1.56, -0.17);
    for s in [-1., 1.] {
        body(model, root.to_array(), |mesh| {
            let center = Vec3::new(0.10 + s * 0.49, 1.63, -0.61);
            let joint = center + Vec3::Y * 0.375;
            let path = [
                root,
                root + Vec3::new(s * 0.09, 0.022, -0.17),
                root + Vec3::new(s * 0.15, 0.09, -0.30),
                root + Vec3::new(s * 0.22, 0.26, -0.40),
                joint - Vec3::new(s * 0.20, 0.062, -0.02),
                joint - Vec3::new(s * 0.14, 0.025, 0.),
                joint - Vec3::new(s * 0.065, 0., 0.),
                joint,
                center + Vec3::Y * 0.29,
            ];
            mesh.tube(
                &path,
                &[
                    0.052, 0.049, 0.044, 0.038, 0.034, 0.030, 0.028, 0.025, 0.020,
                ],
                Vec3::Z,
                (0x65723d, 0xb39a56),
                0.,
            );
            // Longitudinal ribs change the girth only. All meridians meet
            // at the same smooth pole below the short stalk.
            let dark = color(0x8c412a);
            let light = color(0xe7a562);
            mesh.profile(12, 32, |t, a| {
                let (radius, y) = (PI * t).sin_cos();
                let rib = (a * 8. + s * 0.8).cos() * radius;
                let r = radius * (1. + 0.085 * rib);
                let p = center + Vec3::new(0.19 * r * a.cos(), -0.32 * y, 0.17 * r * a.sin());
                let c = dark.lerp(light, 0.22 + t * 0.56 + rib * 0.16);
                (p, c, c * 0.025 * t)
            });
            mesh.blade(
                joint.to_array(),
                [joint.x + s * 0.10, joint.y + 0.14, joint.z - 0.055],
                [joint.x + s * 0.33, joint.y + 0.14, joint.z - 0.13],
                [0., 0., 1.],
                Blade::new(0.085, 0x8f6c3e, 0xd0af5e).rounded(),
            );
        });
    }
}

fn fresh_sap(model: &mut Model) {
    // Two shoots emerge behind the face, inside the original stalk cluster.
    // Their leaves fan out above the rear leaves. Each petiole and its blade
    // grow from the same fixed socket, including during partial Surge.
    let parent = model
        .rig
        .nodes
        .iter()
        .position(|n| n.name == "plant-body")
        .expect("mint body");
    for s in [-1., 1.] {
        let origin = Vec3::new(s * 0.119, 0.62, -0.205);
        let stem = [
            origin,
            Vec3::new(s * 0.130, 0.93, -0.34),
            Vec3::new(s * 0.14, 1.61, -0.36),
            Vec3::new(s * 0.15, 1.86, -0.40),
        ];
        let leaves = [
            (
                stem[2],
                Vec3::new(s * 0.14, 1.67, -0.54),
                Vec3::new(s * 0.16, 1.80, -0.66),
                Vec3::new(s * 0.19, 1.94, -0.76),
            ),
            (
                stem[3],
                Vec3::new(s * 0.185, 1.91, -0.51),
                Vec3::new(s * 0.29, 2.02, -0.55),
                Vec3::new(s * 0.42, 2.11, -0.61),
            ),
        ];
        body(model, origin.to_array(), |mesh| {
            // The top petiole continues the main stem's bend with a smooth
            // taper. The lower one branches off tangentially before fanning out.
            let upper_socket = leaves[1].0;
            let upper_root = leaves[1].1;
            mesh.tube(
                &[
                    stem[0],
                    stem[1],
                    stem[2],
                    upper_socket,
                    Vec3::new(s * 0.155, 1.89, -0.435),
                    Vec3::new(s * 0.17, 1.905, -0.480),
                    upper_root,
                ],
                &[0.051, 0.039, 0.027, 0.020, 0.016, 0.012, 0.009],
                Vec3::Z,
                (0x348467, 0x89daa2),
                0.015,
            );
            let (socket, root, _, tip) = leaves[0];
            let tangent = (tip - root).normalize();
            let control = socket + Vec3::Y * 0.045;
            let end_control = root - tangent * 0.045;
            let branch: Vec<_> = (0..=5)
                .map(|i| {
                    let t = i as f32 / 5.;
                    let a = socket.lerp(control, t);
                    let b = control.lerp(end_control, t);
                    let c = end_control.lerp(root, t);
                    a.lerp(b, t).lerp(b.lerp(c, t), t)
                })
                .collect();
            mesh.tube(
                &branch,
                &[0.025, 0.022, 0.018, 0.015, 0.012, 0.009],
                Vec3::Z,
                (0x348467, 0x89daa2),
                0.015,
            );
        });
        for (_, root, bend, tip) in leaves {
            let node = model.rig.nodes.len();
            model.rig.nodes.push(Node {
                name: "mint-surge-leaf".into(),
                parent: parent as i32,
                position: root,
                data: crate::NodeData {
                    tip,
                    ..Default::default()
                },
            });
            let mut mesh = Sculpture::default();
            let style = Blade::new(0.111, 0x22986a, 0xb5f4bc)
                .jagged(0.23)
                .inner(0x6cdbaa)
                .lit(0.045);
            mesh.blade(
                root.to_array(),
                bend.to_array(),
                tip.to_array(),
                [0., 0., 1.],
                style,
            );
            // Follow the same curved centreline and raised surface as the blade.
            let midrib: Vec<_> = (1..10)
                .map(|i| {
                    let t = i as f32 / 10.;
                    let center = root.lerp(bend, t).lerp(bend.lerp(tip, t), t);
                    let tangent = (bend - root).lerp(tip - bend, t).normalize();
                    let ridge = section_side(tangent, Vec3::Z).cross(tangent);
                    let scallop = 1. - style.serration * (1. - (t * TAU * 5.).cos()) * 0.5;
                    let radius = ((PI * t).sin().powf(style.shape) * scallop + 0.005) * style.width;
                    center + ridge * (radius * style.depth + 0.002)
                })
                .collect();
            mesh.tube(
                &midrib,
                &[
                    0.005, 0.005, 0.004, 0.004, 0.003, 0.003, 0.002, 0.002, 0.001,
                ],
                Vec3::Z,
                (0x87cfa0, 0xc2fad1),
                0.025,
            );
            mesh.finish(model, node, origin);
        }
    }
}

fn ruby_claws(model: &mut Model) {
    // Ruby-colored curved claws emerge from the plant's existing two lateral
    // arms. The hooked profiles continue the visual motif of its melee weapon.
    for s in [-1., 1.] {
        body(model, [s * 0.61, 0.43, 0.28], |mesh| {
            for (z, x, h, width) in [
                (0.30, 1.12, 1.09, 0.155),
                (0.52, 0.98, 0.92, 0.115),
                (0.08, 1.11, 0.91, 0.112),
            ] {
                mesh.blade(
                    [s * 0.58, 0.40, 0.27],
                    [s * x, 0.55, z],
                    [s * (x - 0.10), h, z + 0.11],
                    [0., 0., 1.],
                    Blade::new(width, 0x721336, 0xfc4277)
                        .thick(0.38)
                        .inner(0xea2858)
                        .pointed()
                        .lit(0.095),
                );
                // Follow the hook's tangent with a cut, pale ruby edge.
                let tip = Vec3::new(s * (x - 0.10), h, z + 0.11);
                let tangent = (tip - Vec3::new(s * x, 0.55, z)).normalize();
                mesh.gem(
                    tip - tangent * 0.14,
                    tip + tangent * 0.08 - Vec3::X * s * 0.044,
                    width * 0.43,
                    (0xb01648, 0xffb49d),
                    5,
                    0.14,
                );
            }
            mesh.blade(
                [s * 0.53, 0.40, 0.22],
                [s * 0.79, 0.48, 0.15],
                [s * 0.81, 0.70, 0.10],
                [0., 1., 0.],
                Blade::new(0.15, 0x3c934c, 0xa8d270).thick(0.30),
            );
        });
    }
}

fn strong_tears(model: &mut Model) {
    // Pale purple onion skins peel away from the bulb in overlapping curved
    // valves. Sap beads cling to each peeled tip.
    for (i, a) in [1.20_f32, 2.10, 3.14, 4.18, 5.08].into_iter().enumerate() {
        let (x, z) = a.sin_cos();
        body(model, [x * 0.29, 0.51, z * 0.23], |mesh| {
            let tip = Vec3::new(x * (0.76 + 0.06 * (i % 2) as f32), 1.44, z * 0.68);
            mesh.blade(
                [x * 0.25, 0.40, z * 0.22],
                [x * 0.72, 0.72, z * 0.63],
                tip.to_array(),
                [x, 0., z],
                Blade::new(0.20, 0x864599, 0xd887cd)
                    .thick(0.19)
                    .rounded()
                    .inner(0xf0e6f4),
            );
            let drop = tip + Vec3::new(x * 0.037, -0.115, z * 0.037);
            mesh.profile(8, 8, |t, a| {
                let radius = 0.104 * (PI * t).sin().max(0.).sqrt() * (1.25 - t);
                let p = drop + Vec3::new(radius * a.cos(), 0.152 * t, radius * a.sin());
                let c = color(0x6989c9).lerp(color(0xc7ffff), 0.15 + t * 0.85);
                (p, c, c * 0.13)
            });
            let vein = [
                Vec3::new(x * 0.30, 0.45, z * 0.25),
                Vec3::new(x * 0.58, 0.82, z * 0.51),
                Vec3::new(x * 0.71, 1.24, z * 0.64),
            ];
            mesh.tube(
                &vein,
                &[0.021, 0.014, 0.004],
                Vec3::Y,
                (0xaf83c4, 0xf1d7e9),
                0.025,
            );
        });
    }
}

fn full_harvest(model: &mut Model) {
    // A large, tightly clustered crown of irregular popped kernels rather
    // than spherical puffs. Their toasted creases and yellow centers recall
    // the existing popcorn on the cob itself.
    group(model, "corn-head", 0, [0.06, 1.80, 0.], |mesh| {
        for i in 0..7 {
            let a = i as f32 * TAU / 7.;
            let (x, z) = a.sin_cos();
            let c = Vec3::new(
                0.06 + x * 0.24,
                1.97 + 0.075 * (i as f32 * 2.1).sin(),
                z * 0.20,
            );
            mesh.fruit(
                c,
                Vec3::new(0.17, 0.17, 0.16),
                (0xd18929, 0xfff8df),
                3.,
                i as f32 * 1.3,
                0.012,
            );
        }
        for i in 0..3 {
            let a = i as f32 * TAU / 3. + 0.8;
            mesh.fruit(
                Vec3::new(
                    0.06 + a.sin() * 0.10,
                    2.15 + a.cos() * 0.07,
                    a.cos() * 0.085,
                ),
                Vec3::new(0.17, 0.17, 0.16),
                (0xe2ac51, 0xfff9e1),
                4.,
                i as f32 * 1.8,
                0.008,
            );
        }
    });
}

fn sweet_wind(model: &mut Model) {
    // Rotate the sweeping passionflower filaments with the actual flower
    // hinge, like a larger pinwheel-shaped corona. The head remains clear.
    group(model, "flutter", 0, [0.177, 1.988, 0.099], |mesh| {
        for i in 0..12 {
            let a = i as f32 * TAU / 12.;
            let end = a + 0.45;
            let bend = a + 0.16;
            let root = [0.177 + a.sin() * 0.075, 1.988 + a.cos() * 0.075, 0.075];
            mesh.blade(
                root,
                [0.177 + bend.sin() * 0.31, 1.988 + bend.cos() * 0.31, 0.02],
                [0.177 + end.sin() * 0.43, 1.988 + end.cos() * 0.43, -0.035],
                [0., 0., 1.],
                Blade::new(0.043, 0x7051ae, 0xf0e6ff)
                    .inner(0xc0a4f1)
                    .lit(0.035),
            );
        }
    });
    // These longer tendrils grow ahead of the fan from the same moving
    // petiole as the short coils, even while the joint scales up.
    for (ordinal, s) in [(1, -1.), (2, 1.)] {
        let socket = [s * 0.36, 0.81, -0.27];
        group(model, "flutter", ordinal, socket, |mesh| {
            let points = (0..15)
                .map(|i| {
                    let t = i as f32 / 14.;
                    let a = PI * 0.25 + TAU * 0.95 * t;
                    let r = 0.24 * (1. - t * 0.65);
                    Vec3::new(
                        s * (0.64 + r * a.sin()),
                        1.10 + r * a.cos(),
                        -0.07 + 0.043 * t,
                    )
                })
                .collect::<Vec<_>>();
            let mut path = vec![
                Vec3::from_array(socket),
                Vec3::new(s * 0.485, 0.944, -0.115),
            ];
            path.extend(points);
            let widths = (0..path.len())
                .map(|i| 0.035 * (1. - 0.85 * i as f32 / (path.len() - 1) as f32))
                .collect::<Vec<_>>();
            mesh.tube(&path, &widths, Vec3::Z, (0x4b9451, 0xb0d36d), 0.01);
        });
    }
}

fn braided_husk(model: &mut Model) {
    // Broad fibers cross over the sides and back of the main coconut, leaving
    // the face uncovered. Three twisting strands create a genuine braided rib.
    body(model, [-0.12, 1.24, 0.24], |mesh| {
        for level in 0..3 {
            let y = 1.01 + level as f32 * 0.22;
            for strand in 0..3 {
                let phase = strand as f32 * TAU / 3.;
                let path = (0..=26)
                    .map(|j| {
                        let t = j as f32 / 26.;
                        let a = 1.12 + t * (TAU - 2.24);
                        let w = t * TAU * 3. + phase;
                        let r = 0.457 + 0.046 * w.cos() - 0.035 * (level as f32 - 1.).abs();
                        Vec3::new(
                            -0.12 + r * a.sin(),
                            y + 0.055 * w.sin(),
                            0.246 + r * 0.87 * a.cos(),
                        )
                    })
                    .collect::<Vec<_>>();
                let width = vec![0.045; path.len()];
                mesh.tube(
                    &path,
                    &width,
                    Vec3::Y,
                    (0x754329, [0xd6964b, 0xf2ca73, 0x9d6232][strand]),
                    0.,
                );
            }
        }
    });
    for s in [-1., 1.] {
        body(model, [-0.12 + s * 0.32, 1.12, 0.16], |mesh| {
            for j in 0..3 {
                let y = 0.90 + j as f32 * 0.21;
                mesh.blade(
                    [-0.12 + s * 0.30, y, 0.15],
                    [-0.12 + s * 0.56, y + 0.13, 0.04],
                    [-0.12 + s * 0.48, y + 0.47, -0.10],
                    [0., 0., 1.],
                    Blade::new(0.12, 0x825333, 0xd8ad75)
                        .thick(0.32)
                        .jagged(0.08),
                );
            }
        });
    }
}

fn calm_blossoms(model: &mut Model) {
    // New lateral sprays, each carrying small open lavender flowers in pale
    // violet and mauve. They widen the bouquet instead of merely scaling it.
    for s in [-1., 1.] {
        // Start inside the central stem, rather than between two fluttering
        // side stalks whose independent motion could expose a growing root.
        let root = [s * 0.025, 0.22, 0.];
        body(model, root, |mesh| {
            let path = [
                Vec3::from_array(root),
                Vec3::new(s * 0.47, 0.70, -0.17),
                Vec3::new(s * 0.72, 1.34, -0.12),
                Vec3::new(s * 0.89, 1.83, -0.19),
            ];
            mesh.tube(
                &path,
                &[0.041, 0.035, 0.025, 0.012],
                Vec3::Z,
                (0x5f8c7f, 0xb8cbba),
                0.,
            );
            for (j, center) in [
                path[1].lerp(path[2], 0.76),
                path[2].lerp(path[3], 0.38),
                path[3],
            ]
            .into_iter()
            .enumerate()
            {
                for i in 0..5 {
                    let a = i as f32 * TAU / 5. + j as f32 * 0.58;
                    let (dx, dy) = a.sin_cos();
                    let tip = center + Vec3::new(dx * 0.185, dy * 0.17, 0.10);
                    mesh.blade(
                        center.to_array(),
                        (center.lerp(tip, 0.55) - Vec3::Z * 0.035).to_array(),
                        tip.to_array(),
                        [0., 0., 1.],
                        Blade::new(0.074, 0x5c308d, 0xd69edc)
                            .rounded()
                            .inner(0xe7d4ff)
                            .lit(0.035),
                    );
                }
                mesh.fruit(
                    center + Vec3::Z * 0.04,
                    Vec3::splat(0.065),
                    (0xd19755, 0xffedac),
                    0.,
                    0.,
                    0.015,
                );
            }
        });
    }
}

fn water_mirror(model: &mut Model) {
    // Protective broad pond leaves rise from the actual low petiole, like a
    // cupped silvery shield around it. Their mint undersides read as reflected
    // water without a translucent bubble or a screen effect.
    for i in 0..5 {
        let a = 1.03 + i as f32 * (TAU - 2.06) / 4.;
        let (x, z) = a.sin_cos();
        // The petiole curves towards -X. Bury each hinge in the stem's
        // common core so it remains anchored throughout its emergence.
        let root = [x * 0.07 - 0.025, 0.24, z * 0.07];
        body(model, root, |mesh| {
            mesh.blade(
                root,
                [x * 0.91, 0.26, z * 0.79],
                [x * 1.025, 0.81, z * 0.94],
                [x, 0., z],
                Blade {
                    pattern: BladePattern::Water,
                    ..Blade::new(0.265, 0x2b8278, 0x89e0dd)
                        .rounded()
                        .thick(0.20)
                        .inner(0xd5f9f2)
                        .lit(0.065)
                },
            );
            let path = [
                Vec3::from_array(root),
                Vec3::new(x * 0.79, 0.46, z * 0.72),
                Vec3::new(x * 1.025, 0.81, z * 0.94),
            ];
            mesh.tube(
                &path,
                &[0.022, 0.016, 0.004],
                Vec3::Y,
                (0x68b69b, 0xddfff7),
                0.06,
            );
        });
    }
}

fn loose_peel(model: &mut Model) {
    // Unfurling peel ribbons follow the two original hanging banana branches.
    // The creamy inner skin folds outwards, away from the foreground face.
    for (ordinal, s) in [(5, -1.), (6, 1.)] {
        group(model, "flutter", ordinal, [-0.07, 1.74, 0.135], |mesh| {
            mesh.blade(
                [s * 0.40, 1.42, 0.09],
                [s * 1.24, 1.48, 0.11],
                [s * 0.96, 0.68, 0.20],
                [0., 0., 1.],
                Blade::new(0.18, 0xc88a21, 0xf8c843)
                    .rounded()
                    .thick(0.13)
                    .inner(0xffeec0),
            );
            mesh.blade(
                [s * 0.35, 1.48, 0.07],
                [s * 0.93, 1.40, -0.36],
                [s * 0.70, 0.85, -0.62],
                [0., 0., 1.],
                Blade::new(0.16, 0xd5a036, 0xf5d579)
                    .rounded()
                    .thick(0.12)
                    .inner(0xffebbc),
            );
        });
    }
}

fn wild_hunger(model: &mut Model) {
    // The trap's two hinged outer surfaces grow larger hooked leaves outside
    // the cilia row. Everything follows its own jaw through the bite cycle.
    for (ordinal, upper) in [(0, true), (1, false)] {
        let pivot = Vec3::new(0., 1.10, -0.22);
        let baked = Quat::from_rotation_x(if upper { -0.75 } else { 0.41 });
        let point = |p: [f32; 3]| (pivot + baked * Vec3::from_array(p)).to_array();
        let outside = if upper { 1. } else { -1. };
        for s in [-1., 1.] {
            group(
                model,
                "trap-jaw",
                ordinal,
                point([s * 0.32, outside * 0.085, 0.40]),
                |mesh| {
                    for (z, y, width) in
                        [(0.26, 0.31, 0.10), (0.47, 0.28, 0.105), (0.63, 0.23, 0.076)]
                    {
                        // The rear corner of each trap blade is narrower.
                        // Embed the first hook farther in the fleshy valve;
                        // the new root stays within it as the group grows.
                        let root = if z < 0.30 {
                            point([s * 0.28, outside * 0.085, z + 0.05])
                        } else {
                            point([s * 0.36, outside * 0.085, z])
                        };
                        let bend = point([s * 0.84, outside * 0.15, z + 0.025]);
                        let tip = point([s * 0.80, outside * y, z + 0.35]);
                        let normal = (baked * Vec3::Y * outside).to_array();
                        mesh.blade(
                            root,
                            bend,
                            tip,
                            normal,
                            Blade::new(width, 0x236848, 0xff9c49)
                                .pointed()
                                .thick(0.38)
                                .inner(0xf1cf61)
                                .lit(0.04),
                        );
                    }
                },
            );
        }
    }
}
