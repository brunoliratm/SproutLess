//! A single cupped leaf in units of body radius. The lower half is the
//! same mesh turned over, including the alternating row of hooked cilia.
use super::*;

pub(super) const SPAN: f32 = 1.88;

fn margin(angle: f32) -> (Vec3, Vec3, Vec3) {
    let (sin, cos) = angle.sin_cos();
    let outward = v(sin, 0., cos);
    let tangent = v(cos, 0., -sin);
    let height = 0.16 + 0.13 * cos + 0.016 * (angle * 9.).cos();
    (outward + Vec3::Y * height, outward, tangent)
}

fn vertex(mesh: &mut Mesh, p: Vec3, n: Vec3, tone: Vec3, light: f32) {
    let glow = tone * light;
    mesh.vertices.push([
        p.x, p.y, p.z, n.x, n.y, n.z, tone.x, tone.y, tone.z, glow.x, glow.y, glow.z,
    ]);
}

pub(super) fn leaf() -> Mesh {
    let mut mesh = Mesh { vertices: Vec::new(), indices: Vec::new() };
    // One continuous rolled edge, from the coral lining to the dark
    // outer leaf. Taper the shoulders towards the hinge on either side.
    let profile = [
        (0., 0., color("#be414b")),
        (0.039, 0.042, color("#ff947a")),
        (0.052, 0.076, color("#c4ed83")),
        (0.041, 0.116, color("#75cf67")),
        (-0.014, 0.195, color("#338652")),
        (-0.034, 0.242, color("#1b6146")),
    ];
    let steps = 56;
    for i in 0..=steps {
        let x = 2. * i as f32 / steps as f32 - 1.;
        let angle = SPAN * x;
        let (base, radial, _) = margin(angle);
        let width = 1. - 0.80 * x * x;
        let vein = 0.88 + 0.12 * (angle * 19.).cos();
        for (j, &(depth, rise, tint)) in profile.iter().enumerate() {
            let p = base + (radial * depth + Vec3::Y * rise) * width;
            let n = (radial + Vec3::Y * (j as f32 * 0.4 - 1.)).normalize();
            vertex(&mut mesh, p, n, tint * vein, 0.23);
            if i > 0 && j > 0 {
                let stride = profile.len() as u32;
                let a = (i - 1) * stride + j as u32 - 1;
                mesh.indices.extend([a, a + stride, a + 1, a + 1, a + stride, a + stride + 1]);
            }
        }
    }

    // Each cilium leaves the living margin, bows out then hooks back.
    // A quarter-pitch offset becomes half a pitch between opposing rows.
    for i in 0..11 {
        let angle = (i as f32 - 4.75) * 0.31;
        let (base, radial, tangent) = margin(angle);
        let length = 0.20 + 0.16 * angle.cos();
        let start = mesh.vertices.len() as u32;
        for j in 0..=6 {
            let t = j as f32 / 6.;
            let curl = radial * (0.03 + t * (0.22 - 0.17 * t));
            let drift = tangent * (-angle * 0.075 * t * t);
            let spine = base + curl + drift + Vec3::Y * (0.053 - length * t);
            let half = tangent * (0.054 * (1. - t).powf(1.18));
            let ink = color("#c9e56f").lerp(color("#fff8cb"), t);
            vertex(&mut mesh, spine - half, radial, ink, 0.44);
            if j < 6 {
                vertex(&mut mesh, spine + half, radial, ink, 0.44);
            }
            if j > 0 {
                let a = start + (j - 1) * 2;
                mesh.indices.extend([a, a + 2, a + 1]);
                if j < 6 {
                    mesh.indices.extend([a + 1, a + 2, a + 3]);
                }
            }
        }
    }
    mesh
}
