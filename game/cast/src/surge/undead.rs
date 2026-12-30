use super::*;

#[derive(Clone, Copy)]
struct Paint {
    rgb: Vec3,
    glow: Vec3,
}

fn metal(rgb: u32) -> Paint {
    lamp(rgb, 0.)
}

fn lamp(rgb: u32, intensity: f32) -> Paint {
    let rgb = color(rgb);
    Paint {
        rgb,
        glow: rgb * intensity,
    }
}

/// A mesh belongs to a single articulated socket. The small decorative
/// surfaces share a mesh and a growth origin with the equipment they adorn.
#[derive(Default)]
struct Kit {
    vertices: Vec<[f32; 12]>,
    indices: Vec<u32>,
}

impl Kit {
    fn triangle(&mut self, points: [Vec3; 3], paints: [Paint; 3]) {
        let normal = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize_or_zero();
        if normal == Vec3::ZERO {
            return;
        }
        for (p, paint) in points.into_iter().zip(paints) {
            self.indices.push(self.vertices.len() as u32);
            self.vertices.push([
                p.x,
                p.y,
                p.z,
                normal.x,
                normal.y,
                normal.z,
                paint.rgb.x,
                paint.rgb.y,
                paint.rgb.z,
                paint.glow.x,
                paint.glow.y,
                paint.glow.z,
            ]);
        }
    }

    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, first: Paint, second: Paint) {
        self.triangle([a, b, c], [first, first, second]);
        self.triangle([a, c, d], [first, second, second]);
    }

    /// Closed elliptical sections, in ascending order along the axis.
    /// Each row is (axial coordinate, major radius, minor radius, color).
    fn profile(
        &mut self,
        center: Vec3,
        axis: Vec3,
        right: Vec3,
        sides: usize,
        rows: &[(f32, f32, f32, Paint)],
    ) {
        let up = axis.cross(right);
        let ring = |row: usize, i: usize| {
            let (height, a, b, _) = rows[row];
            let angle = std::f32::consts::TAU * i as f32 / sides as f32;
            center + axis * height + right * (a * angle.cos()) + up * (b * angle.sin())
        };
        let last = rows.len() - 1;
        for i in 0..sides {
            let j = (i + 1) % sides;
            for r in 0..last {
                self.quad(
                    ring(r, i),
                    ring(r, j),
                    ring(r + 1, j),
                    ring(r + 1, i),
                    rows[r].3,
                    rows[r + 1].3,
                );
            }
            self.triangle(
                [center + axis * rows[0].0, ring(0, j), ring(0, i)],
                [rows[0].3; 3],
            );
            self.triangle(
                [center + axis * rows[last].0, ring(last, i), ring(last, j)],
                [rows[last].3; 3],
            );
        }
    }

    fn cylinder(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, sides: usize, paint: Paint) {
        let axis = (b - a).normalize();
        let reference = if axis.x.abs() < 0.8 { Vec3::X } else { Vec3::Z };
        let right = (reference - axis * axis.dot(reference)).normalize();
        self.profile(
            a,
            axis,
            right,
            sides,
            &[(0., ra, ra, paint), (a.distance(b), rb, rb, paint)],
        );
    }

    fn rod(&mut self, a: [f32; 3], b: [f32; 3], radius: f32, paint: Paint) {
        self.cylinder(
            Vec3::from_array(a),
            Vec3::from_array(b),
            radius,
            radius,
            8,
            paint,
        );
    }

    /// A beveled panel. The origin lies within the polygon. Right and up
    /// define the plane, with a positive extrusion toward their cross product.
    fn plate(
        &mut self,
        center: Vec3,
        right: Vec3,
        up: Vec3,
        points: &[[f32; 2]],
        depth: f32,
        rim: Paint,
        face: Paint,
    ) {
        let normal = right.cross(up);
        let count = points.len();
        let point = |i: usize, scale: f32, height: f32| {
            let [x, y] = points[i];
            center + scale * (x * right + y * up) + height * normal
        };
        let ccw = points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let q = points[(i + 1) % count];
                p[0] * q[1] - p[1] * q[0]
            })
            .sum::<f32>()
            > 0.;
        for i in 0..count {
            let j = (i + 1) % count;
            let (i, j) = if ccw { (i, j) } else { (j, i) };
            let a = point(i, 0.93, -depth * 0.5);
            let b = point(j, 0.93, -depth * 0.5);
            let c = point(j, 1., 0.);
            let d = point(i, 1., 0.);
            let e = point(j, 0.84, depth * 0.5);
            let f = point(i, 0.84, depth * 0.5);
            self.triangle([center - normal * depth * 0.5, b, a], [rim; 3]);
            self.quad(a, b, c, d, rim, rim);
            self.quad(d, c, e, f, rim, face);
            self.triangle([center + normal * depth * 0.5, f, e], [face; 3]);
        }
    }

    fn badge(
        &mut self,
        center: [f32; 3],
        radius: f32,
        sides: usize,
        back: bool,
        rim: Paint,
        face: Paint,
    ) {
        let outward = if back { -Vec3::Z } else { Vec3::Z };
        self.profile(
            Vec3::from_array(center),
            outward,
            Vec3::X,
            sides,
            &[
                (-0.02, radius * 0.82, radius * 0.82, rim),
                (0., radius, radius, rim),
                (0.025, radius * 0.84, radius * 0.84, rim),
                (0.035, radius * 0.76, radius * 0.76, face),
            ],
        );
    }

    /// A raised, capped circular sector. The inner and outer radii remain
    /// hollow between the end faces so a medallion or lens can show through.
    fn arc(
        &mut self,
        center: Vec3,
        x: Vec3,
        y: Vec3,
        radius: (f32, f32),
        depth: f32,
        angles: (f32, f32),
        n: usize,
        paint: Paint,
    ) {
        let outward = x.cross(y);
        let point = |i: usize, r: f32, z: f32| {
            let angle = angles.0 + (angles.1 - angles.0) * i as f32 / n as f32;
            center + r * (angle.cos() * x + angle.sin() * y) + z * outward
        };
        for i in 0..n {
            let j = i + 1;
            let (a, b) = (radius.0, radius.1);
            let (lo, hi) = (-depth * 0.5, depth * 0.5);
            let (p, q, r, s) = (
                point(i, a, lo),
                point(j, a, lo),
                point(j, b, lo),
                point(i, b, lo),
            );
            let (t, u, v, w) = (
                point(i, a, hi),
                point(j, a, hi),
                point(j, b, hi),
                point(i, b, hi),
            );
            self.quad(p, q, r, s, paint, paint);
            self.quad(t, w, v, u, paint, paint);
            self.quad(q, p, t, u, paint, paint);
            self.quad(s, r, v, w, paint, paint);
            if i == 0 {
                self.quad(p, s, w, t, paint, paint);
            }
            if j == n {
                self.quad(r, q, u, v, paint, paint);
            }
        }
    }

    fn crescent(
        &mut self,
        center: Vec3,
        right: Vec3,
        up: Vec3,
        radius: f32,
        depth: f32,
        paint: Paint,
    ) {
        let outward = right.cross(up);
        let n = 20;
        let ring = |i: usize, outer: bool, front: bool| {
            let t = i as f32 / n as f32;
            let angle = PI * (0.32 + 1.46 * t);
            let thickness = 0.53 * radius * (PI * t).sin().max(0.);
            let r = if outer { radius } else { radius - thickness };
            let z = if front { depth } else { -depth } * 0.5;
            center + r * (right * angle.cos() + up * angle.sin()) + z * outward
        };
        for i in 0..n {
            let j = i + 1;
            let a = ring(i, false, false);
            let b = ring(j, false, false);
            let c = ring(j, true, false);
            let d = ring(i, true, false);
            let e = ring(i, false, true);
            let f = ring(j, false, true);
            let g = ring(j, true, true);
            let h = ring(i, true, true);
            self.quad(a, b, c, d, paint, paint);
            self.quad(e, h, g, f, paint, paint);
            self.quad(b, a, e, f, paint, paint);
            self.quad(d, c, g, h, paint, paint);
        }
    }

    fn attach(self, model: &mut Model, socket: &str, origin: [f32; 3]) {
        let node = model
            .rig
            .nodes
            .iter()
            .position(|node| node.name == socket)
            .expect("Surge equipment socket in embedded rig");
        model.parts.push(Part {
            vertices: self.vertices,
            indices: self.indices,
            surface: 5,
            node,
            surge_root: Some(Vec3::from_array(origin)),
            surge_accent: false,
            swing: None,
        });
    }
}

const TAU: f32 = std::f32::consts::TAU;
const PI: f32 = std::f32::consts::PI;
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn shoulders(model: &mut Model, design: impl Fn(&mut Kit, f32)) {
    for side in [-1., 1.] {
        let mut kit = Kit::default();
        design(&mut kit, side);
        kit.attach(
            model,
            if side > 0. { "right" } else { "left" },
            [side * 0.04, 0., 0.],
        );
    }
}

fn marujo(model: &mut Model) {
    // Storm-watch uniform: a broad peaked cap with a brass compass and gold
    // epaulettes, and a float attached to the back of the sailor collar.
    let navy = metal(0x273c65);
    let ivory = metal(0xf4ead0);
    let blue = metal(0x355e83);
    let gold = lamp(0xe1b554, 0.04);
    let turquoise = lamp(0x65e8df, 0.18);
    let mut cap = Kit::default();
    cap.profile(
        v(0., 0., -0.015),
        Y,
        X,
        18,
        &[
            (0.355, 0.35, 0.311, navy),
            (0.40, 0.375, 0.322, navy),
            (0.425, 0.41, 0.34, navy),
            (0.45, 0.405, 0.335, gold),
            (0.475, 0.384, 0.32, ivory),
            (0.56, 0.352, 0.289, ivory),
            (0.62, 0.23, 0.198, ivory),
        ],
    );
    cap.badge([0., 0.484, 0.309], 0.087, 12, false, gold, navy);
    cap.plate(
        v(0., 0.484, 0.35),
        X,
        Y,
        &[
            [0., 0.075],
            [0.028, 0.024],
            [0.065, 0.],
            [0.023, -0.022],
            [0., -0.065],
            [-0.022, -0.022],
            [-0.065, 0.],
            [-0.02, 0.024],
        ],
        0.014,
        gold,
        turquoise,
    );
    cap.attach(model, "head", [0., 0.42, 0.]);

    shoulders(model, |kit, side| {
        kit.profile(
            v(side * 0.042, 0., 0.),
            Y,
            X,
            10,
            &[
                (-0.114, 0.174, 0.15, gold),
                (-0.09, 0.205, 0.17, gold),
                (-0.045, 0.21, 0.18, navy),
                (0.07, 0.182, 0.15, blue),
                (0.115, 0.12, 0.116, ivory),
            ],
        );
        for i in 0..4 {
            let x = side * (0.01 + 0.045 * i as f32);
            kit.rod(
                [x, -0.065, 0.143],
                [x + side * 0.024, -0.177, 0.119],
                0.013,
                gold,
            );
        }
    });

    let mut gear = Kit::default();
    gear.plate(
        v(0., 1.23, -0.212),
        -X,
        Y,
        &[
            [-0.31, 0.16],
            [0.31, 0.16],
            [0.26, -0.09],
            [0., -0.28],
            [-0.26, -0.09],
        ],
        0.07,
        gold,
        navy,
    );
    for i in 0..12 {
        gear.arc(
            v(0., 1.19, -0.285),
            -X,
            Y,
            (0.17, 0.245),
            0.076,
            (TAU * i as f32 / 12., TAU * (i + 1) as f32 / 12.),
            2,
            if (i / 3) % 2 == 0 {
                ivory
            } else {
                metal(0xc85d50)
            },
        );
    }
    gear.badge([0., 1.19, -0.26], 0.145, 12, true, navy, blue);
    gear.arc(
        v(0., 1.18, -0.31),
        -X,
        Y,
        (0.073, 0.09),
        0.025,
        (0., TAU),
        12,
        turquoise,
    );
    gear.attach(model, "body", [0., 1.25, -0.16]);
}

fn cuspidor(model: &mut Model) {
    let graphite = metal(0x365052);
    let steel = metal(0x9bb6aa);
    let lime = lamp(0xb7f343, 0.28);
    let pale = lamp(0xf3ff98, 0.31);
    let mut tanks = Kit::default();
    for side in [-1., 1.] {
        let x = side * 0.25;
        tanks.profile(
            v(x, 1.16, -0.263),
            Y,
            X,
            12,
            &[
                (-0.25, 0.14, 0.13, graphite),
                (-0.21, 0.16, 0.15, steel),
                (-0.17, 0.153, 0.142, graphite),
                (-0.12, 0.132, 0.127, lime),
                (0.15, 0.132, 0.127, pale),
                (0.19, 0.161, 0.15, graphite),
                (0.235, 0.161, 0.15, steel),
                (0.265, 0.102, 0.099, graphite),
                (0.32, 0.093, 0.089, lime),
            ],
        );
        for offset in [-0.105, 0.105] {
            tanks.rod(
                [x + offset, 0.99, -0.372],
                [x + offset, 1.34, -0.372],
                0.022,
                graphite,
            );
        }
        tanks.rod(
            [x, 1.43, -0.26],
            [side * 0.41, 1.57, -0.21],
            0.043,
            graphite,
        );
        tanks.rod(
            [side * 0.41, 1.57, -0.21],
            [side * 0.32, 1.40, 0.01],
            0.043,
            steel,
        );
        tanks.profile(
            v(side * 0.415, 1.49, -0.21),
            Y,
            X,
            8,
            &[
                (0.03, 0.063, 0.057, graphite),
                (0.07, 0.071, 0.07, lime),
                (0.12, 0.052, 0.052, pale),
            ],
        );
    }
    tanks.attach(model, "body", [0., 1.15, -0.17]);

    let mut apron = Kit::default();
    apron.plate(
        v(0., 1.133, 0.236),
        X,
        Y,
        &[
            [-0.22, 0.15],
            [0.22, 0.15],
            [0.19, -0.16],
            [0., -0.21],
            [-0.19, -0.16],
        ],
        0.075,
        graphite,
        metal(0x64876c),
    );
    apron.badge([0., 1.137, 0.29], 0.126, 6, false, graphite, lime);
    // Simple three-lobed contamination symbol, legible in the small preview.
    for i in 0..3 {
        let a = TAU * i as f32 / 3. - PI * 0.5;
        let center = v(0.048 * a.cos(), 1.137 + 0.048 * a.sin(), 0.333);
        apron.arc(
            center,
            X,
            Y,
            (0.026, 0.043),
            0.014,
            (a - 1.25, a + 1.25),
            8,
            graphite,
        );
    }
    apron.attach(model, "body", [0., 1.14, 0.19]);

    let mut hood = Kit::default();
    hood.profile(
        v(0., 0., -0.09),
        Y,
        X,
        12,
        &[
            (0.35, 0.28, 0.205, graphite),
            (0.40, 0.30, 0.22, steel),
            (0.47, 0.27, 0.206, graphite),
            (0.50, 0.205, 0.155, lime),
            (0.55, 0.16, 0.123, pale),
            (0.585, 0.075, 0.075, lime),
        ],
    );
    hood.attach(model, "head", [0., 0.37, -0.07]);
}

fn mergulhador(model: &mut Model) {
    let brass = metal(0xc18a48);
    let yellow = metal(0xf5db91);
    let copper = metal(0x6c4f3c);
    let dark = metal(0x315963);
    let light = lamp(0x7cf9e6, 0.34);
    let mut helmet = Kit::default();
    // Twin pressure valves outside the face opening and a raised diving lamp.
    for side in [-1., 1.] {
        helmet.profile(
            v(side * 0.345, 0.17, -0.076),
            side * X,
            Y,
            24,
            &[
                (-0.01, 0.16, 0.15, copper),
                (0.03, 0.195, 0.175, brass),
                (0.10, 0.18, 0.17, yellow),
                (0.15, 0.145, 0.135, dark),
                (0.159, 0.14, 0.13, brass),
                (0.16, 0.124, 0.114, yellow),
                (0.153, 0.118, 0.108, dark),
                (0.155, 0.093, 0.083, light),
                (0.17, 0.064, 0.056, light),
            ],
        );
        for i in 0..6 {
            let angle = TAU * i as f32 / 6.;
            let offset = v(
                side * 0.345,
                0.17 + 0.131 * angle.cos(),
                -0.076 + 0.121 * angle.sin(),
            );
            helmet.cylinder(
                offset + side * X * 0.154,
                offset + side * X * 0.166,
                0.009,
                0.008,
                6,
                copper,
            );
        }
        // Broad, round-backed stabilizers rather than a naked fin.
        helmet.plate(
            v(side * 0.365, 0.26, -0.17),
            -side * Z,
            Y,
            &[
                [-0.22, -0.10],
                [-0.17, 0.18],
                [0.09, 0.22],
                [0.14, 0.07],
                [0.06, -0.12],
            ],
            0.07,
            copper,
            brass,
        );
    }
    helmet.profile(
        v(0., 0.48, 0.017),
        Y,
        X,
        20,
        &[
            (0., 0.13, 0.13, copper),
            (0.10, 0.16, 0.149, brass),
            (0.20, 0.117, 0.10, yellow),
        ],
    );
    helmet.profile(
        v(0., 0.604, 0.055),
        Z,
        X,
        24,
        &[
            (0., 0.115, 0.105, copper),
            (0.092, 0.143, 0.12, brass),
            (0.119, 0.128, 0.109, yellow),
            (0.12, 0.111, 0.096, dark),
            (0.115, 0.105, 0.091, light),
            (0.132, 0.058, 0.052, light),
        ],
    );
    helmet.attach(model, "head", [0., 0.18, -0.025]);

    let mut gear = Kit::default();
    for s in [-1., 1.] {
        gear.profile(
            v(s * 0.215, 1.17, -0.265),
            Y,
            X,
            12,
            &[
                (-0.28, 0.12, 0.12, dark),
                (-0.235, 0.155, 0.155, copper),
                (-0.19, 0.16, 0.16, brass),
                (-0.15, 0.146, 0.146, dark),
                (0.16, 0.146, 0.146, metal(0x4ba8ae)),
                (0.195, 0.157, 0.157, brass),
                (0.265, 0.15, 0.15, yellow),
                (0.33, 0.092, 0.092, brass),
            ],
        );
        gear.rod(
            [s * 0.215, 1.5, -0.265],
            [s * 0.26, 1.57, -0.248],
            0.041,
            dark,
        );
        gear.arc(
            v(s * 0.215, 1.16, -0.414),
            -X,
            Y,
            (0.06, 0.085),
            0.025,
            (0., TAU),
            12,
            light,
        );
    }
    gear.attach(model, "body", [0., 1.18, -0.19]);

    shoulders(model, |kit, s| {
        kit.profile(
            v(s * 0.045, 0., 0.),
            Y,
            X,
            20,
            &[
                (-0.145, 0.152, 0.14, dark),
                (-0.125, 0.191, 0.176, dark),
                (-0.116, 0.202, 0.186, yellow),
                (-0.10, 0.2, 0.184, brass),
                (-0.086, 0.196, 0.18, copper),
                (-0.02, 0.2, 0.184, copper),
                (-0.01, 0.199, 0.183, yellow),
                (0.075, 0.16, 0.15, brass),
                (0.114, 0.10, 0.09, yellow),
            ],
        );
        kit.badge([s * 0.07, -0.04, 0.172], 0.06, 8, false, brass, light);
    });
}

fn geada(model: &mut Model) {
    let night = metal(0x324b8b);
    let ice = metal(0x6abbd5);
    let white = lamp(0xcbfff7, 0.28);
    let silver = metal(0x9ddde7);
    let mut crown = Kit::default();
    // A cut-crystal diadem following the tall existing hood.
    crown.profile(
        v(0., 0., -0.055),
        Y,
        X,
        12,
        &[
            (0.33, 0.313, 0.235, night),
            (0.39, 0.352, 0.249, ice),
            (0.45, 0.27, 0.221, silver),
            (0.57, 0.19, 0.15, night),
        ],
    );
    crown.plate(
        v(0., 0.59, 0.154),
        X,
        Y,
        &[
            [-0.19, -0.13],
            [-0.14, 0.035],
            [0., 0.26],
            [0.14, 0.035],
            [0.19, -0.13],
            [0., -0.09],
        ],
        0.10,
        ice,
        white,
    );
    for s in [-1., 1.] {
        crown.plate(
            v(s * 0.245, 0.46, -0.015),
            X,
            Y,
            &[
                [s * -0.105, -0.085],
                [s * 0.13, -0.076],
                [s * 0.14, 0.24],
                [s * 0.025, 0.13],
            ],
            0.13,
            silver,
            ice,
        );
    }
    crown.attach(model, "head", [0., 0.40, 0.]);

    let mut mantle = Kit::default();
    for s in [-1., 1.] {
        mantle.plate(
            v(s * 0.31, 1.35, -0.085),
            X,
            Y,
            &[
                [s * -0.12, -0.15],
                [s * 0.14, -0.18],
                [s * 0.255, 0.01],
                [s * 0.16, 0.25],
                [s * 0.02, 0.16],
                [s * -0.08, 0.01],
            ],
            0.20,
            ice,
            white,
        );
        mantle.plate(
            v(s * 0.28, 1.21, -0.04),
            X,
            Y,
            &[
                [s * -0.08, -0.10],
                [s * 0.12, -0.12],
                [s * 0.22, 0.05],
                [s * 0.10, 0.15],
                [s * -0.085, 0.10],
            ],
            0.14,
            night,
            ice,
        );
    }
    mantle.attach(model, "body", [0., 1.32, -0.05]);

    let mut robes = Kit::default();
    // The articulated cape carries a fan of broad icy lamellae from the
    // shoulders almost to its hem, separated by the existing blue fabric.
    for s in [-1., 1.] {
        for i in 0..3 {
            let i = i as f32;
            robes.plate(
                v(s * (0.14 + i * 0.08), -0.28 - i * 0.115, -0.063),
                -X,
                Y,
                &[
                    [-0.095, 0.19],
                    [0.076, 0.18],
                    [0.108, -0.085],
                    [0.026, -0.22],
                    [-0.085, -0.15],
                ],
                0.065,
                ice,
                if i == 1. { white } else { silver },
            );
        }
    }
    robes.badge([0., -0.31, -0.109], 0.135, 6, true, night, ice);
    for i in 0..6 {
        let a = TAU * i as f32 / 6.;
        let end = [a.cos() * 0.104, -0.31 + a.sin() * 0.104, -0.15];
        robes.rod([0., -0.31, -0.15], end, 0.015, white);
    }
    for v in &mut robes.vertices {
        v[2] -= 0.058;
    }
    robes.attach(model, "cape", [0., -0.26, -0.085]);
    let mut clasp = Kit::default();
    clasp.badge([0., 1.17, 0.35], 0.124, 6, false, night, ice);
    for i in 0..6 {
        let a = TAU * i as f32 / 6.;
        clasp.rod(
            [0., 1.17, 0.39],
            [0.103 * a.cos(), 1.17 + 0.103 * a.sin(), 0.39],
            0.015,
            white,
        );
    }
    // Grow from the seated ice clasp, following its new chest contour.
    for vertex in &mut clasp.vertices {
        vertex[2] -= 0.056;
    }
    clasp.attach(model, "body", [0., 1.17, 0.235]);
}

fn roqueiro(model: &mut Model) {
    let leather = metal(0x392d50);
    let steel = metal(0x9da6bc);
    let pink = lamp(0xef4ba8, 0.12);
    let hot = lamp(0xffafd6, 0.30);
    let purple = metal(0x6a397e);
    let mut hair = Kit::default();
    // Swept individual locks join at their wide bases and narrow into
    // rounded, raised tips. The angled silhouette carries the original
    // mohawk's rhythm, rather than hiding it behind a flat face.
    let direction = v(0.12, 0.92, -0.37).normalize();
    let width = (X - direction * direction.dot(X)).normalize();
    for (i, length) in [0.49, 0.52, 0.49, 0.44, 0.38, 0.31].into_iter().enumerate() {
        let z = 0.19 - i as f32 * 0.078;
        hair.profile(
            v(0.02, 0.39 - i as f32 * 0.012, z),
            direction,
            width,
            8,
            &[
                (0., 0.092, 0.090, purple),
                (length * 0.28, 0.124, 0.092, pink),
                (
                    length * 0.74,
                    0.096,
                    0.065,
                    if i % 2 == 0 { hot } else { pink },
                ),
                (length * 0.94, 0.062, 0.041, pink),
                (length, 0.025, 0.021, hot),
            ],
        );
    }
    for s in [-1., 1.] {
        hair.profile(
            v(s * 0.31, 0.16, -0.02),
            s * X,
            Y,
            12,
            &[
                (0., 0.12, 0.112, leather),
                (0.085, 0.15, 0.145, pink),
                (0.106, 0.13, 0.12, purple),
                (0.13, 0.089, 0.089, steel),
            ],
        );
        hair.rod(
            [s * 0.31, 0.26, -0.02],
            [s * 0.23, 0.48, -0.045],
            0.025,
            leather,
        );
    }
    hair.attach(model, "head", [0., 0.35, 0.]);

    shoulders(model, |kit, s| {
        kit.profile(
            v(s * 0.055, -0.005, 0.),
            Y,
            X,
            8,
            &[
                (-0.15, 0.13, 0.13, leather),
                (-0.11, 0.22, 0.163, pink),
                (0.015, 0.21, 0.16, leather),
                (0.115, 0.13, 0.095, purple),
            ],
        );
        for i in 0..3 {
            kit.badge(
                [
                    s * (0.02 + i as f32 * 0.057),
                    -0.036 - i as f32 * 0.014,
                    0.151,
                ],
                0.035,
                6,
                false,
                steel,
                hot,
            );
        }
    });

    let mut amplifier = Kit::default();
    // Two-stage guitar pack: thick rubber rim, branded metal grille, visible
    // cone and an illuminated meter near the top.
    amplifier.plate(
        v(0., 1.20, -0.29),
        -X,
        Y,
        &[
            [-0.31, 0.22],
            [0.31, 0.22],
            [0.36, -0.17],
            [0.26, -0.30],
            [-0.26, -0.3],
            [-0.36, -0.17],
        ],
        0.25,
        leather,
        purple,
    );
    amplifier.badge([0., 1.09, -0.43], 0.218, 16, true, pink, leather);
    amplifier.badge([0., 1.09, -0.474], 0.151, 12, true, steel, purple);
    amplifier.badge([0., 1.09, -0.51], 0.081, 10, true, pink, hot);
    for i in 0..5 {
        let x = (i as f32 - 2.) * 0.075;
        let height = 0.042 + (4 - (i as i32 - 2).abs()) as f32 * 0.014;
        amplifier.rod(
            [x, 1.34, -0.426],
            [x, 1.34 + height, -0.426],
            0.023,
            if i == 2 { hot } else { pink },
        );
    }
    amplifier.attach(model, "body", [0., 1.2, -0.18]);
}

fn bomba(model: &mut Model) {
    let dark = metal(0x3e414c);
    let rust = metal(0x8c4939);
    let red = metal(0xdc5945);
    let yellow = lamp(0xf8bf52, 0.14);
    let spark = lamp(0xffefaa, 0.5);
    let mut keg = Kit::default();
    // Heavy red barrel reinforcement and brass locking rings with studs.
    keg.profile(
        v(0., 0., -0.06),
        Y,
        X,
        14,
        &[
            (0.81, 0.376, 0.376, dark),
            (0.835, 0.43, 0.428, dark),
            (0.86, 0.43, 0.425, dark),
            (0.912, 0.43, 0.425, yellow),
            (0.95, 0.425, 0.422, rust),
            (1.06, 0.423, 0.42, red),
            (1.22, 0.426, 0.425, rust),
            (1.265, 0.444, 0.44, yellow),
            (1.32, 0.444, 0.44, dark),
            (1.35, 0.442, 0.435, dark),
            (1.38, 0.414, 0.407, rust),
        ],
    );
    // Broad fuse drum at the back with a face readable from either flank.
    keg.badge([0., 1.10, -0.46], 0.245, 12, true, dark, red);
    keg.badge([0., 1.10, -0.506], 0.188, 12, true, yellow, dark);
    for i in 0..6 {
        let a = PI * 0.15 + PI * 1.7 * i as f32 / 6.;
        keg.arc(
            v(0., 1.10, -0.55),
            -X,
            Y,
            (0.113, 0.146),
            0.024,
            (a, a + 0.36),
            3,
            if i > 2 { spark } else { red },
        );
    }
    keg.rod([0., 1.1, -0.566], [-0.087, 1.195, -0.566], 0.018, spark);
    keg.badge([0., 1.10, -0.56], 0.04, 8, true, yellow, spark);
    for i in -1..=1 {
        let x = i as f32 * 0.092;
        keg.profile(
            v(x, 0., 0.38),
            Y,
            X,
            8,
            &[
                (0.95, 0.047, 0.047, dark),
                (0.985, 0.053, 0.053, yellow),
                (1.028, 0.05, 0.05, red),
                (1.28, 0.05, 0.05, red),
                (1.31, 0.053, 0.053, yellow),
            ],
        );
    }
    keg.plate(
        v(0., 1.15, 0.43),
        X,
        Y,
        &[
            [-0.15, -0.045],
            [0.15, -0.045],
            [0.15, 0.045],
            [-0.15, 0.045],
        ],
        0.043,
        dark,
        rust,
    );
    keg.attach(model, "body", [0., 1.16, -0.06]);

    let mut fuse = Kit::default();
    for s in [-1., 1.] {
        fuse.profile(
            v(s * 0.32, 1.25, -0.29),
            Y,
            X,
            10,
            &[
                (-0.17, 0.086, 0.086, dark),
                (-0.12, 0.112, 0.112, yellow),
                (-0.09, 0.103, 0.103, red),
                (0.20, 0.103, 0.103, red),
                (0.235, 0.114, 0.114, yellow),
                (0.27, 0.063, 0.063, dark),
            ],
        );
        fuse.rod(
            [s * 0.32, 1.50, -0.29],
            [s * 0.38, 1.63, -0.37],
            0.027,
            dark,
        );
        fuse.rod(
            [s * 0.38, 1.63, -0.37],
            [s * 0.44, 1.66, -0.35],
            0.025,
            yellow,
        );
        fuse.profile(
            v(s * 0.44, 1.645, -0.35),
            Y,
            X,
            8,
            &[
                (-0.03, 0.028, 0.028, red),
                (0., 0.065, 0.065, yellow),
                (0.07, 0.05, 0.048, spark),
                (0.10, 0.009, 0.008, yellow),
            ],
        );
    }
    fuse.attach(model, "body", [0., 1.26, -0.22]);
}

fn apicultor(model: &mut Model) {
    let gold = metal(0xe7a73f);
    let dark = metal(0x86562e);
    let amber = lamp(0xf2be55, 0.16);
    let cream = lamp(0xffebad, 0.14);
    let wing = lamp(0xa3d5d4, 0.10);

    shoulders(model, |kit, s| {
        kit.plate(
            v(s * 0.09, -0.04, 0.11),
            X,
            Y,
            &[
                [s * -0.13, 0.10],
                [s * 0.05, 0.20],
                [s * 0.225, 0.09],
                [s * 0.19, -0.10],
                [s * 0.04, -0.18],
                [s * -0.10, -0.11],
            ],
            0.19,
            dark,
            gold,
        );
        for i in 0..3 {
            let x = if i == 1 { s * 0.20 } else { s * 0.10 };
            let y = 0.055 - i as f32 * 0.081;
            kit.badge([x, y, 0.21], 0.072, 6, false, cream, amber);
        }
    });

    let mut hive = Kit::default();
    for s in [-1., 1.] {
        // Segmented, folded wing-like heat exchangers behind the hive cans.
        // Their ribs remain attached to the back throughout animation.
        hive.plate(
            v(s * 0.38, 1.29, -0.39),
            X,
            Y,
            &[
                [s * -0.20, -0.16],
                [s * -0.08, 0.13],
                [s * 0.22, 0.30],
                [s * 0.34, 0.22],
                [s * 0.30, 0.02],
                [s * 0.08, -0.21],
            ],
            0.072,
            gold,
            wing,
        );
        hive.rod(
            [s * 0.24, 1.16, -0.454],
            [s * 0.65, 1.51, -0.454],
            0.019,
            gold,
        );
        hive.rod(
            [s * 0.44, 1.33, -0.454],
            [s * 0.69, 1.37, -0.454],
            0.015,
            cream,
        );
        hive.plate(
            v(s * 0.36, 1.04, -0.36),
            X,
            Y,
            &[
                [s * -0.16, 0.09],
                [s * 0.10, 0.15],
                [s * 0.24, -0.07],
                [s * 0.17, -0.18],
                [s * -0.05, -0.15],
            ],
            0.062,
            gold,
            wing,
        );
        hive.plate(
            v(s * 0.38, 1.29, -0.429),
            -X,
            Y,
            &[
                [s * 0.16, -0.13],
                [s * 0.064, 0.104],
                [s * -0.176, 0.24],
                [s * -0.272, 0.176],
                [s * -0.24, 0.016],
                [s * -0.064, -0.168],
            ],
            0.028,
            gold,
            wing,
        );
        hive.plate(
            v(s * 0.36, 1.04, -0.392),
            -X,
            Y,
            &[
                [s * 0.128, 0.072],
                [s * -0.08, 0.12],
                [s * -0.192, -0.056],
                [s * -0.136, -0.144],
                [s * 0.04, -0.12],
            ],
            0.026,
            gold,
            wing,
        );
    }
    // A cluster of reinforced honeycomb cells connects the wing roots.
    for i in 0..7 {
        let a = TAU * i as f32 / 6.;
        let (x, y) = if i == 6 {
            (0., 1.18)
        } else {
            (0.153 * a.cos(), 1.18 + 0.153 * a.sin())
        };
        hive.badge([x, y, -0.397], 0.106, 6, true, dark, amber);
        hive.badge([x, y, -0.435], 0.064, 6, true, gold, cream);
    }
    hive.attach(model, "body", [0., 1.19, -0.25]);

    let mut hat = Kit::default();
    hat.profile(
        v(0., 0., -0.016),
        Y,
        X,
        16,
        &[
            (0.375, 0.35, 0.31, dark),
            (0.41, 0.345, 0.30, gold),
            (0.47, 0.322, 0.285, amber),
            (0.54, 0.28, 0.24, cream),
            (0.615, 0.18, 0.169, amber),
        ],
    );
    for i in 0..3 {
        hat.badge(
            [
                (i as f32 - 1.) * 0.126,
                0.50 + if i == 1 { 0.055 } else { 0. },
                if i == 1 { 0.22 } else { 0.24 },
            ],
            0.089,
            6,
            false,
            gold,
            dark,
        );
    }
    hat.attach(model, "head", [0., 0.40, 0.]);
}

fn maquinista(model: &mut Model) {
    let iron = metal(0x364d5a);
    let copper = metal(0xb67449);
    let brass = metal(0xeab16b);
    let blue = metal(0x587c8c);
    let heat = lamp(0xffc06f, 0.25);
    let mut boiler = Kit::default();
    boiler.profile(
        v(0., 0., -0.28),
        Y,
        X,
        14,
        &[
            (0.86, 0.206, 0.20, iron),
            (0.91, 0.278, 0.245, copper),
            (0.95, 0.28, 0.25, brass),
            (0.985, 0.247, 0.224, iron),
            (1.28, 0.247, 0.224, blue),
            (1.325, 0.281, 0.245, brass),
            (1.385, 0.265, 0.241, copper),
            (1.435, 0.173, 0.18, iron),
        ],
    );
    boiler.badge([0., 1.15, -0.518], 0.169, 12, true, copper, iron);
    boiler.arc(
        v(0., 1.15, -0.56),
        -X,
        Y,
        (0.100, 0.136),
        0.022,
        (0., TAU),
        12,
        heat,
    );
    for i in 0..8 {
        let a = TAU * i as f32 / 8.;
        boiler.rod(
            [0.056 * a.cos(), 1.15 + 0.056 * a.sin(), -0.56],
            [0.117 * a.cos(), 1.15 + 0.117 * a.sin(), -0.56],
            0.015,
            brass,
        );
    }
    boiler.badge([0., 1.15, -0.56], 0.058, 8, true, iron, heat);

    // Twin flared exhausts are part of the boiler, away from the moving rifle
    // and steam-gun rig. The exposed, recessed apertures show from above.
    for s in [-1., 1.] {
        let x = s * 0.365;
        boiler.rod([s * 0.175, 1.34, -0.29], [x, 1.48, -0.36], 0.062, copper);
        boiler.profile(
            v(x, 0., -0.36),
            Y,
            X,
            12,
            &[
                (1.24, 0.053, 0.053, copper),
                (1.36, 0.086, 0.086, brass),
                (1.46, 0.082, 0.082, iron),
                (1.67, 0.082, 0.082, copper),
                (1.71, 0.12, 0.12, brass),
                (1.77, 0.13, 0.13, iron),
                (1.82, 0.13, 0.13, brass),
            ],
        );
        boiler.profile(
            v(x, 1.82, -0.36),
            Y,
            X,
            12,
            &[(-0.004, 0.100, 0.100, iron), (0.008, 0.098, 0.098, iron)],
        );
        for i in 0..3 {
            boiler.profile(
                v(x, 1.46 + i as f32 * 0.065, -0.36),
                Y,
                X,
                8,
                &[(0., 0.095, 0.095, copper), (0.032, 0.095, 0.095, brass)],
            );
        }
    }
    boiler.attach(model, "body", [0., 1.23, -0.25]);

    let mut control = Kit::default();
    control.plate(
        v(0., 1.19, 0.23),
        X,
        Y,
        &[
            [-0.19, 0.175],
            [0.19, 0.175],
            [0.22, 0.11],
            [0.16, -0.17],
            [-0.16, -0.17],
            [-0.22, 0.11],
        ],
        0.103,
        copper,
        iron,
    );
    control.badge([0., 1.25, 0.294], 0.13, 12, false, brass, metal(0x39484d));
    control.arc(
        v(0., 1.25, 0.336),
        X,
        Y,
        (0.072, 0.095),
        0.014,
        (0.14, PI * 0.92),
        12,
        heat,
    );
    control.rod([0., 1.25, 0.347], [0.06, 1.31, 0.347], 0.013, heat);
    for i in 0..3 {
        control.badge(
            [(i as f32 - 1.) * 0.08, 1.085, 0.292],
            0.035,
            8,
            false,
            copper,
            if i == 1 { heat } else { blue },
        );
    }
    control.attach(model, "body", [0., 1.18, 0.18]);

    let mut cap = Kit::default();
    cap.profile(
        v(0., 0., -0.02),
        Y,
        X,
        16,
        &[
            (0.36, 0.336, 0.306, iron),
            (0.40, 0.351, 0.313, iron),
            (0.44, 0.368, 0.306, copper),
            (0.49, 0.354, 0.285, blue),
            (0.575, 0.285, 0.23, iron),
            (0.62, 0.185, 0.16, blue),
        ],
    );
    cap.badge([0., 0.495, 0.265], 0.095, 8, false, brass, iron);
    cap.arc(
        v(0., 0.495, 0.31),
        X,
        Y,
        (0.042, 0.067),
        0.019,
        (0., TAU),
        12,
        heat,
    );
    cap.attach(model, "head", [0., 0.42, 0.]);
}

fn ferreiro(model: &mut Model) {
    let iron = metal(0x3d414e);
    let ash = metal(0x72616a);
    let brass = metal(0xc68b4e);
    let red = lamp(0xd4512a, 0.18);
    let ember = lamp(0xffb145, 0.48);
    shoulders(model, |kit, s| {
        // Anvil-like forged plates with two overlapping lamellae and a narrow
        // seam of hot metal. The inner contour follows the original shoulder.
        kit.profile(
            v(s * 0.10, 0., 0.0),
            Y,
            X,
            10,
            &[
                (-0.19, 0.225, 0.205, iron),
                (-0.15, 0.29, 0.24, ash),
                (-0.12, 0.29, 0.242, iron),
                (-0.09, 0.32, 0.25, red),
                (-0.06, 0.32, 0.25, iron),
                (0.1, 0.28, 0.24, ash),
                (0.18, 0.2, 0.18, iron),
            ],
        );
        kit.plate(
            v(s * 0.13, -0.01, 0.21),
            X,
            Y,
            &[
                [-0.17, -0.11],
                [0.17, -0.11],
                [0.19, 0.06],
                [0.09, 0.14],
                [-0.09, 0.14],
                [-0.19, 0.06],
            ],
            0.12,
            brass,
            iron,
        );
        for i in 0..3 {
            kit.rod(
                [s * 0.02, -0.055 + i as f32 * 0.051, 0.282],
                [s * 0.24, -0.055 + i as f32 * 0.051, 0.282],
                0.018,
                ember,
            );
        }
    });

    let mut breastplate = Kit::default();
    breastplate.plate(
        v(0., 1.095, 0.325),
        X,
        Y,
        &[
            [-0.35, 0.24],
            [0.35, 0.24],
            [0.38, 0.08],
            [0.27, -0.25],
            [0., -0.31],
            [-0.27, -0.25],
            [-0.38, 0.08],
        ],
        0.16,
        brass,
        iron,
    );
    breastplate.plate(
        v(0., 1.10, 0.423),
        X,
        Y,
        &[
            [-0.21, 0.15],
            [0.21, 0.15],
            [0.21, -0.12],
            [0.12, -0.18],
            [-0.12, -0.18],
            [-0.21, -0.12],
        ],
        0.058,
        iron,
        red,
    );
    for i in 0..5 {
        breastplate.rod(
            [-0.155, 1.20 - i as f32 * 0.055, 0.46],
            [0.155, 1.20 - i as f32 * 0.055, 0.46],
            0.018,
            ember,
        );
    }
    for s in [-1., 1.] {
        for i in 0..3 {
            breastplate.badge(
                [s * (0.29 - i as f32 * 0.03), 1.22 - i as f32 * 0.12, 0.405],
                0.042,
                6,
                false,
                ash,
                brass,
            );
        }
    }
    breastplate.attach(model, "body", [0., 1.12, 0.27]);

    let mut back = Kit::default();
    back.plate(
        v(0., 1.12, -0.30),
        -X,
        Y,
        &[
            [-0.32, 0.28],
            [0.32, 0.28],
            [0.38, 0.09],
            [0.27, -0.24],
            [0., -0.32],
            [-0.27, -0.24],
            [-0.38, 0.09],
        ],
        0.14,
        brass,
        iron,
    );
    back.badge([0., 1.14, -0.39], 0.224, 8, true, red, iron);
    // Smith's stamp: a stylized anvil glowing at its working face.
    back.plate(
        v(0., 1.14, -0.44),
        -X,
        Y,
        &[
            [-0.16, 0.105],
            [0.163, 0.105],
            [0.13, 0.037],
            [0.075, 0.01],
            [0.054, -0.067],
            [0.11, -0.10],
            [-0.115, -0.10],
            [-0.063, -0.067],
            [-0.063, 0.025],
        ],
        0.042,
        red,
        ember,
    );
    back.attach(model, "body", [0., 1.12, -0.23]);

    let mut helm = Kit::default();
    helm.profile(
        v(0., 0., -0.046),
        Y,
        X,
        14,
        &[
            (0.40, 0.319, 0.269, iron),
            (0.44, 0.365, 0.318, ash),
            (0.49, 0.36, 0.304, brass),
            (0.566, 0.31, 0.28, iron),
            (0.625, 0.235, 0.217, ash),
            (0.675, 0.12, 0.116, iron),
        ],
    );
    for i in 0..4 {
        let x = (i as f32 - 1.5) * 0.09;
        helm.rod([x, 0.49, 0.245], [x * 0.8, 0.589, 0.199], 0.024, ember);
    }
    helm.attach(model, "head", [0., 0.40, -0.03]);
}

fn arqueiro(model: &mut Model) {
    let shadow = metal(0x263f50);
    let blue = metal(0x577e9b);
    let silver = metal(0xb6cad7);
    let moon = lamp(0xcdf8fa, 0.30);
    let gold = metal(0xc5ac6d);
    let mut hood = Kit::default();
    // A compact silver moon follows the upper hood seam. The opening
    // of the crescent faces the existing fletching, as a single silhouette.
    hood.crescent(v(-0.05, 0.565, 0.161), X, Y, 0.234, 0.085, silver);
    hood.crescent(v(-0.05, 0.565, 0.213), X, Y, 0.195, 0.025, moon);
    // The jewel's concealed mount seats into the thick hood seam.
    hood.cylinder(
        v(0.095, 0.535, 0.065),
        v(0.057, 0.558, 0.16),
        0.038,
        0.051,
        8,
        blue,
    );
    hood.badge([0.057, 0.558, 0.153], 0.076, 8, false, blue, gold);
    hood.plate(
        v(0.057, 0.558, 0.194),
        X,
        Y,
        &[[0., 0.068], [0.04, 0.], [0., -0.068], [-0.04, 0.]],
        0.04,
        silver,
        moon,
    );
    hood.attach(model, "head", [0., 0.37, 0.02]);

    shoulders(model, |kit, s| {
        // Fitted leather and silver scale gauntlets follow the arm rig,
        // leaving the bow hand and string path untouched.
        kit.profile(
            v(s * 0.04, 0., 0.),
            Y,
            X,
            8,
            &[
                (-0.158, 0.13, 0.13, shadow),
                (-0.116, 0.17, 0.16, silver),
                (0.002, 0.183, 0.166, blue),
                (0.095, 0.125, 0.095, shadow),
            ],
        );
        kit.plate(
            v(s * 0.07, -0.05, 0.153),
            X,
            Y,
            &[
                [-0.105, 0.080],
                [0.105, 0.080],
                [0.082, -0.055],
                [0., -0.11],
                [-0.082, -0.055],
            ],
            0.06,
            silver,
            moon,
        );
    });

    let mut cloak = Kit::default();
    // The silver hem and moon phases sit on the articulated fabric. The
    // upper band spreads like wings, with the existing quiver above it.
    for s in [-1., 1.] {
        cloak.plate(
            v(s * 0.24, -0.26, -0.063),
            -X,
            Y,
            &[
                [s * 0.14, 0.24],
                [s * -0.08, 0.23],
                [s * -0.19, -0.15],
                [s * -0.145, -0.32],
                [s * -0.05, -0.19],
                [s * 0.09, -0.05],
            ],
            0.053,
            silver,
            blue,
        );
    }
    cloak.crescent(v(0., -0.34, -0.111), -X, Y, 0.198, 0.04, moon);
    cloak.badge([0., -0.34, -0.105], 0.082, 12, true, silver, blue);
    for i in 0..3 {
        cloak.badge(
            [0., -0.09 - i as f32 * 0.20, -0.133],
            if i == 1 { 0.035 } else { 0.055 },
            8,
            true,
            shadow,
            moon,
        );
    }
    for v in &mut cloak.vertices {
        v[2] -= 0.052;
    }
    cloak.attach(model, "cloak", [0., -0.26, -0.086]);

    let mut clasp = Kit::default();
    clasp.badge([-0.145, 1.28, 0.25], 0.099, 12, false, silver, shadow);
    clasp.arc(
        v(-0.145, 1.28, 0.287),
        X,
        Y,
        (0.051, 0.076),
        0.019,
        (0.45, PI * 1.78),
        12,
        moon,
    );
    clasp.attach(model, "body", [-0.15, 1.28, 0.17]);
}

fn medico(model: &mut Model) {
    let jade = lamp(0x63f4c6, 0.24);
    let silver = metal(0xa5c9bd);
    let teal = metal(0x396969);
    let porcelain = metal(0xeaf8eb);
    let mut emblem = Kit::default();
    emblem.badge([0., 1.18, 0.26], 0.111, 12, false, silver, teal);
    let cross = |kit: &mut Kit, center: Vec3, right: Vec3, size: f32, face| {
        let w = size * 0.32;
        kit.plate(
            center,
            right,
            Y,
            &[
                [-w, size],
                [w, size],
                [w, w],
                [size, w],
                [size, -w],
                [w, -w],
                [w, -size],
                [-w, -size],
                [-w, -w],
                [-size, -w],
                [-size, w],
                [-w, w],
            ],
            0.018,
            face,
            face,
        );
    };
    cross(&mut emblem, v(0., 1.18, 0.298), X, 0.074, jade);
    emblem.attach(model, "body", [0., 1.18, 0.19]);

    // Emergency treats two allies. One ampoule on either side of the clasp.
    let mut pack = Kit::default();
    for side in [-1., 1.] {
        pack.profile(
            v(side * 0.166, 1.16, -0.248),
            Y,
            X,
            10,
            &[
                (-0.193, 0.074, 0.074, teal),
                (-0.161, 0.098, 0.098, silver),
                (-0.131, 0.098, 0.098, teal),
                (-0.12, 0.086, 0.086, jade),
                (0.115, 0.086, 0.086, jade),
                (0.128, 0.098, 0.098, teal),
                (0.164, 0.098, 0.098, silver),
                (0.187, 0.062, 0.062, porcelain),
                (0.216, 0.053, 0.053, teal),
            ],
        );
    }
    pack.profile(
        v(0., 1.16, -0.235),
        Y,
        X,
        8,
        &[
            (-0.16, 0.135, 0.078, teal),
            (-0.10, 0.175, 0.09, silver),
            (0.10, 0.175, 0.09, silver),
            (0.16, 0.135, 0.078, teal),
        ],
    );
    pack.badge([0., 1.16, -0.328], 0.155, 16, true, silver, teal);
    cross(&mut pack, v(0., 1.16, -0.366), -X, 0.104, porcelain);
    pack.attach(model, "body", [0., 1.16, -0.205]);
    shoulders(model, |kit, side| {
        kit.profile(
            v(side * 0.04, 0., 0.),
            Y,
            X,
            10,
            &[
                (-0.13, 0.115, 0.118, teal),
                (-0.065, 0.162, 0.152, silver),
                (0.055, 0.159, 0.136, silver),
                (0.080, 0.100, 0.103, teal),
            ],
        );
        kit.badge([side * 0.04, -0.018, 0.140], 0.068, 8, false, teal, teal);
        cross(kit, v(side * 0.04, -0.018, 0.178), X, 0.051, jade);
    });
}

fn cartografo(model: &mut Model) {
    let brass = metal(0xc2a06a);
    let dark = metal(0x44646a);
    let gold = lamp(0xffd267, 0.17);
    let ivory = lamp(0xfff4c4, 0.13);
    let north = lamp(0x6cf8de, 0.28);
    let compass = |kit: &mut Kit, mount: Vec3, radius: f32, back: bool| {
        let right = if back { -X } else { X };
        let normal = right.cross(Y);
        kit.badge(mount.to_array(), radius, 16, back, brass, dark);
        // A folded ridge on each point stands proud of the recessed dial.
        let dial = mount + normal * 0.034;
        for i in 0..8 {
            let angle = PI * i as f32 * 0.25;
            let direction = right * angle.sin() + Y * angle.cos();
            let across = direction.cross(normal);
            let length = if i % 2 == 0 { 0.84 } else { 0.51 };
            let tip = dial + direction * (length * radius);
            let edge = across * (0.135 * radius);
            let peak = dial + normal * 0.018;
            let light = if i == 0 { north } else { ivory };
            kit.triangle([tip, dial - edge, peak], [light, light, gold]);
            kit.triangle([tip, peak, dial + edge], [gold, gold, brass]);
        }
        kit.cylinder(
            dial,
            dial + normal * 0.025,
            radius * 0.21,
            radius * 0.14,
            8,
            brass,
        );
    };
    let mut emblem = Kit::default();
    compass(&mut emblem, v(0., 1.14, 0.276), 0.118, false);
    emblem.attach(model, "body", [0., 1.14, 0.21]);

    // The compass case clamps to the sloping leather band on the map roll.
    let mut roll = Kit::default();
    let band = v(0.172, 1.12, -0.31);
    roll.profile(
        band,
        v(0.19, 1., 0.).normalize(),
        Z,
        12,
        &[
            (-0.055, 0.124, 0.133, dark),
            (-0.038, 0.146, 0.149, brass),
            (0.038, 0.146, 0.149, brass),
            (0.055, 0.124, 0.133, dark),
        ],
    );
    compass(&mut roll, band - 0.129 * Z, 0.202, true);
    roll.attach(model, "body", band.to_array());
    shoulders(model, |kit, side| {
        kit.profile(
            v(side * 0.04, 0., 0.),
            Y,
            X,
            8,
            &[
                (-0.105, 0.110, 0.107, dark),
                (-0.052, 0.165, 0.152, brass),
                (0.050, 0.150, 0.142, brass),
                (0.095, 0.090, 0.095, gold),
            ],
        );
    });
}

fn ninja(model: &mut Model) {
    let purple = lamp(0xc695ff, 0.24);
    let dark = metal(0x514361);
    let steel = metal(0x99afc9);
    let ink = metal(0x292040);
    let violet = metal(0x8956b2);

    // Sweep the blades around a single pin between the hood and the belt.
    let mut star = Kit::default();
    let pin = v(0., 1.176, -0.257);
    star.cylinder(pin + Z * 0.055, pin - Z * 0.04, 0.105, 0.083, 10, ink);
    for i in 0..4 {
        let angle = PI * (0.15 + 0.5 * i as f32);
        let direction = v(angle.sin(), angle.cos(), 0.);
        let across = direction.cross(-Z);
        let center = pin + direction * 0.097 - Z * 0.017;
        star.plate(
            center,
            across,
            direction,
            &[
                [-0.073, -0.052],
                [0.072, -0.055],
                [0.05, 0.054],
                [-0.08, 0.152],
            ],
            0.035,
            steel,
            violet,
        );
        star.plate(
            center - Z * 0.018,
            across,
            direction,
            &[[-0.051, -0.015], [0.017, -0.012], [-0.058, 0.098]],
            0.012,
            purple,
            purple,
        );
    }
    star.badge([pin.x, pin.y, -0.298], 0.103, 8, true, ink, purple);
    star.cylinder(pin - Z * 0.071, pin - Z * 0.085, 0.051, 0.031, 8, ink);
    star.attach(model, "body", pin.to_array());

    let mut crest = Kit::default();
    crest.plate(
        v(0., 0.35, 0.267),
        X,
        Y,
        &[[0., 0.105], [0.113, 0.008], [0., -0.052], [-0.113, 0.008]],
        0.043,
        steel,
        dark,
    );
    crest.plate(
        v(0., 0.36, 0.289),
        X,
        Y,
        &[[0., 0.064], [0.034, 0.], [0., -0.042], [-0.034, 0.]],
        0.026,
        violet,
        purple,
    );
    crest.attach(model, "head", [0., 0.326, 0.246]);

    for (socket, side) in [("rightFore", 1.), ("leftFore", -1.)] {
        let mut guard = Kit::default();
        guard.profile(
            v(side * 0.013, 0., 0.03),
            Y,
            X,
            8,
            &[
                (-0.18, 0.096, 0.098, dark),
                (-0.13, 0.134, 0.132, steel),
                (-0.041, 0.12, 0.116, dark),
                (0.006, 0.087, 0.094, steel),
            ],
        );
        // Keep the luminous cutting edge on the outside of each forearm.
        guard.plate(
            v(side * 0.118, -0.1, 0.032),
            -side * Z,
            Y,
            &[
                [-0.073, -0.07],
                [0.054, -0.101],
                [0.081, 0.13],
                [-0.061, 0.055],
            ],
            0.054,
            steel,
            violet,
        );
        guard.plate(
            v(side * 0.145, -0.1, 0.032),
            -side * Z,
            Y,
            &[[-0.036, -0.044], [0.025, -0.068], [0.05, 0.083]],
            0.012,
            purple,
            purple,
        );
        guard.attach(model, socket, [side * 0.014, -0.095, 0.03]);
    }
}

pub(super) fn zombie_growth(model: &mut Model) {
    match model.id.as_str() {
        "marujo" => marujo(model),
        "cuspidor" => cuspidor(model),
        "mergulhador" => mergulhador(model),
        "geada" => geada(model),
        "roqueiro" => roqueiro(model),
        "bomba" => bomba(model),
        "apicultor" => apicultor(model),
        "maquinista" => maquinista(model),
        "ferreiro" => ferreiro(model),
        "arqueiro" => arqueiro(model),
        "medico" => medico(model),
        "cartografo" => cartografo(model),
        "ninja" => ninja(model),
        _ => {}
    }
}
