//! Local space geometry for the coconut barricade.
use super::*;
use broto_sim::{Defense, DefenseKind};

const CROWNS: usize = 2;
const PANELS: usize = 6;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn gate_post() -> Form {
    let mut form = Form::default();
    let low = swatch(0x80523c);
    let high = swatch(0xd4a369);
    form.skin(
        28,
        56,
        |a, t| {
            let ring = (t * TAU * 13. + 0.43 * (a * 2.).sin()).cos().powi(8);
            let radius = (0.085 + 0.017 * (1. - t).powi(5) - 0.006 * ring)
                * (1. - smooth((t - 0.96) / 0.04));
            vec3(radius * a.sin(), t * 1.78, radius * a.cos())
        },
        |a, t| {
            let grain = (a * 11. + 4. * t).cos().powi(4);
            low.lerp(high, 0.35 + 0.40 * t + 0.22 * grain)
        },
        0.,
    );
    for h in [0.11, 0.44, 1.18, 1.68] {
        form.globe(
            vec3(0., h, 0.),
            vec3(0.103, 0.032, 0.103),
            0x825530,
            0xd4aa6e,
            0.,
        );
    }
    for i in 0..2 {
        for j in 0..18 {
            let p = |u: f32| {
                let a = u * TAU * 3. + i as f32 * PI;
                vec3(a.cos() * 0.091, 0.13 + 1.53 * u, a.sin() * 0.091)
            };
            let a = p(j as f32 / 18.);
            let b = p((j + 1) as f32 / 18.);
            form.curve(a, a.lerp(b, 0.5), b, 0.011, 0xc89d63);
        }
    }
    form
}

/// A flexible palm mat in local X/Y, one unit wide. The renderer
/// joins six copies along the same accordion footprint used by collision.
fn gate_panel() -> Form {
    let mut form = Form::default();
    for i in 0..4 {
        let x = (i as f32 - 1.5) * 0.25;
        let dark = swatch(if i % 2 == 0 { 0x526b2f } else { 0x6e873b });
        let light = swatch(if i % 2 == 0 { 0xb2bb6d } else { 0xa0b65b });
        form.skin(
            16,
            24,
            |a, t| {
                let taper = smooth(t / 0.075) * smooth((1. - t) / 0.075);
                vec3(
                    x + 0.13 * a.sin() * taper + 0.018 * (t * TAU + i as f32).sin(),
                    0.10 + 1.63 * t,
                    0.036 * a.cos() * taper + 0.012 * (t * TAU).sin(),
                )
            },
            |a, t| {
                let midrib = a.cos().powi(8);
                dark.lerp(light, 0.24 + 0.44 * t + 0.23 * midrib)
            },
            0.,
        );
    }
    for face in [-1., 1.] {
        // Two-tone coir strands form a woven surface and hold the leaves
        // together when each mat folds against its neighbours.
        for row in 0..7 {
            let y = 0.23 + row as f32 * 0.19;
            for col in 0..4 {
                let x = -0.5 + col as f32 * 0.25;
                let up = if (row + col) % 2 == 0 { 0.12 } else { -0.12 };
                let a = vec3(x, y, face * 0.044);
                let b = vec3(x + 0.25, y + up, face * 0.044);
                form.curve(
                    a,
                    a.lerp(b, 0.5) + Vec3::Z * (face * 0.008),
                    b,
                    0.022,
                    0xb89052,
                );
            }
        }
        for y in [0.14, 0.91, 1.69] {
            for k in 0..2 {
                let a = vec3(-0.50, y + k as f32 * 0.045, face * 0.048);
                let b = vec3(0.50, y + k as f32 * 0.045, face * 0.048);
                let ink = if k == 0 { 0x896138 } else { 0xd7b77c };
                form.curve(a, a.lerp(b, 0.5), b, 0.022, ink);
            }
        }
    }
    form
}

fn palm_crown(i: usize) -> Form {
    let mut form = Form::default();
    let phase = i as f32 * 2.1;
    let larger = i % 2 == 1;
    form.globe(
        vec3(0., -0.075, 0.),
        vec3(0.20, 0.12, 0.19),
        0x895b2e,
        0xb3ab4e,
        0.,
    );
    // A short unopened spear and five feather-like fronds make each crown distinct.
    form.blade(
        vec3(0., -0.045, 0.),
        vec3(0.027, 0.13, -0.018),
        vec3(0.071 * phase.cos(), 0.28, 0.035),
        Vec3::X,
        0.067,
        0x24754c,
        0xd8e561,
    );
    for j in 0..5 {
        let a = phase + TAU * j as f32 / 5.;
        let out = vec3(a.sin(), 0., a.cos());
        let across = vec3(a.cos(), 0., -a.sin());
        let short = (i == 0 && out.x < -0.2) || (i == CROWNS - 1 && out.x > 0.2);
        let length = if short {
            0.29
        } else if larger {
            0.45
        } else {
            0.37
        };
        let start = vec3(0., -0.05, 0.);
        let mid = out * (length * 0.62) + Vec3::Y * 0.22;
        let end = out * length + Vec3::Y * (-0.16 + 0.09 * (a * 2. + phase).cos());
        let bright = if j % 2 == 0 { 0xafd34a } else { 0x79be4c };
        form.blade(start, mid, end, across, 0.074, 0x166c46, bright);
        // The outer pinnae point toward the tip, keeping the leaf silhouette
        // readable against the other palms without requiring flat textures.
        if j % 2 == 0 {
            for side in [-1., 1.] {
                for k in 0..2 {
                    let t = 0.29 + k as f32 * 0.23;
                    let attach = start.lerp(mid, t).lerp(mid.lerp(end, t), t);
                    let tip = attach + out * 0.12 + across * side * (0.135 - 0.027 * k as f32)
                        - Vec3::Y * 0.075;
                    let arc = attach.lerp(tip, 0.55) + Vec3::Y * 0.032;
                    form.blade(attach, arc, tip, across, 0.034, 0x287b43, bright);
                }
            }
        }
    }
    if larger {
        for j in 0..3 {
            let a = phase + TAU * j as f32 / 3.;
            let out = vec3(a.sin(), 0., a.cos());
            let nut = out * 0.213 - Vec3::Y * (0.094 + 0.031 * (j % 2) as f32);
            form.globe(nut, vec3(0.092, 0.108, 0.094), 0x654329, 0xc99854, 0.);
            for eye in -1..=1 {
                let across = vec3(a.cos(), 0., -a.sin());
                let spot = nut
                    + out * 0.084
                    + across * eye as f32 * 0.022
                    + Vec3::Y * (if eye == 0 { -0.028 } else { -0.003 });
                form.globe(spot, Vec3::splat(0.010), 0x452f27, 0x754326, 0.);
            }
        }
    }
    form
}

pub(in crate::scene) struct Defenses {
    post: Mesh,
    panel: Mesh,
    palms: [Mesh; CROWNS],
}

impl Defenses {
    pub(in crate::scene) fn new(g: &Device) -> Self {
        Self {
            post: gate_post().upload(g),
            panel: gate_panel().upload(g),
            palms: std::array::from_fn(|i| palm_crown(i).upload(g)),
        }
    }

    pub(in crate::scene) fn draw(&self, shader: &Shader, d: &Defense, light: Option<Mat4>) {
        fn part(mesh: &Mesh, shader: &Shader, light: Option<Mat4>, model: Mat4) {
            if let Some(light) = light {
                shader.mat("mvp", light * model);
            } else {
                shader.mat("model", model);
            }
            mesh.draw();
        }

        let health = (d.hp / d.max_hp.max(1.)).clamp(0., 1.);
        let hit = d.hit.clamp(0., 1.);
        let urgent = 1. - smooth((d.time - 0.55) / 1.75);
        let grow = smooth(d.age / 0.40);
        let retire = smooth(d.time / 0.52);
        let height = (grow * retire * if health > 0. { 1. } else { 0.35 }).max(0.025);
        let root = Mat4::from_translation(d.pos) * Mat4::from_rotation_y(d.yaw);
        if light.is_none() {
            let fading = 0.53 * (1. - health) + 0.12 * urgent;
            shader.v3("tint", Vec3::ONE.lerp(vec3(0.90, 0.76, 0.63), fading));
            shader.v3("flash", vec3(0.15, 0.058, 0.025) * hit.powi(2));
        }
        if d.kind == DefenseKind::Wall {
            let open = d.gate_open.clamp(0., 1.);
            let width = d.gate_width();
            let start = -Defense::GATE_SPAN * 0.5 + 0.105;
            let end = -Defense::GATE_SPAN * 0.5 + width - 0.105;
            // Alternating panel edges fold in depth while the leading
            // stile slides toward the stationary left-hand post. No
            // invisible post is left obstructing the open doorway.
            let edge = |i: usize| {
                let u = i as f32 / PANELS as f32;
                let fold = if i == 0 || i == PANELS {
                    0.
                } else if i % 2 == 0 {
                    0.205 * open
                } else {
                    -0.205 * open
                };
                vec3(start + (end - start) * u, 0., fold)
            };
            let ground = root * Mat4::from_scale(vec3(1., height, 1.));
            for i in 0..PANELS {
                let a = edge(i);
                let b = edge(i + 1);
                let delta = b - a;
                let model = ground
                    * Mat4::from_translation(a.lerp(b, 0.5))
                    * Mat4::from_rotation_y(-delta.z.atan2(delta.x))
                    * Mat4::from_scale(vec3(delta.length(), 1., 1.));
                part(&self.panel, shader, light, model);
            }
            for (i, (p, palm)) in [edge(0), edge(PANELS)]
                .into_iter()
                .zip(&self.palms)
                .enumerate()
            {
                let post = ground * Mat4::from_translation(p);
                part(&self.post, shader, light, post);
                let phase = d.age * 2.8 + i as f32 * 1.49;
                let lean = 0.035 * phase.sin() + 0.065 * hit * (phase * 6.).cos();
                let crown = post
                    * Mat4::from_translation(Vec3::Y * 1.77)
                    * Mat4::from_rotation_x(0.12 * urgent + lean)
                    * Mat4::from_scale(Vec3::splat(0.70));
                part(palm, shader, light, crown);
            }
        }
        if light.is_none() {
            shader.v3("tint", Vec3::ONE);
            shader.v3("flash", Vec3::ZERO);
        }
    }
}
