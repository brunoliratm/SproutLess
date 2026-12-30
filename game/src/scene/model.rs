//! Shared character meshes, materials and menu lighting for the game and the site.
use crate::gpu::{Device, Mesh, Shader};
use broto_cast::{Model, Pose};
use glam::{Mat4, Vec3};

pub(super) const VERTEX: &str = concat!(
    "#version 330 core\n",
    include_str!("../shaders/foliage.glsl"),
    include_str!("../shaders/scene.vert")
);

// Store all four neighbouring values in a single texel. Wrapping at the
// pixel boundary keeps interpolation and its derivatives continuous.
pub(super) fn grain(g: &Device) -> crate::gpu::Texture {
    const D: usize = 512;
    let mut grid = vec![0u8; D * D];
    let signed = |v: usize| ((v + D / 2) % D) as f32 - (D / 2) as f32;
    let fract = |v: f32| v - v.floor();
    for (i, sample) in grid.iter_mut().enumerate() {
        let x = signed(i % D);
        let y = signed(i / D);
        // Match hash() in grain.glsl for the centre of the noise field.
        let a = fract(x * 0.1031);
        let b = fract(y * 0.1030);
        let c = fract(x * 0.0973);
        let k = a * (b + 33.33) + b * (c + 33.33) + c * (a + 33.33);
        *sample = (fract(((a + k) + (b + k)) * (c + k)) * 255.).round() as u8;
    }
    let mut texels = Vec::with_capacity(D * D * 4);
    for y in 0..D {
        for x in 0..D {
            let at = |u, v| grid[(v % D) * D + u % D];
            texels.extend([at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)]);
        }
    }
    crate::gpu::Texture::new(g, D as i32, D as i32, false, Some(&texels))
}

pub(super) fn shader(g: &Device) -> Result<Shader, String> {
    let solid = Shader::new(
        g,
        VERTEX,
        concat!(
            "#version 330 core\n",
            include_str!("../shaders/grain.glsl"),
            include_str!("../shaders/scene.frag")
        ),
    )?;
    // Different GLSL sampler types must use distinct units, even in studio mode.
    solid.bind();
    solid.int("grainAtlas", 5);
    solid.int("shadowMap", 1);
    solid.int("mobileShadow", 2);
    solid.int("ambientVolume", 3);
    solid.int("bounceVolume", 4);
    Ok(solid)
}

pub(super) fn studio(p: &Shader) {
    p.bind();
    p.int("instanced", 0);
    p.int("shadows", 0);
    p.int("actor", 1);
    p.int("studio", 1);
    p.int("hand", 0);
    p.int("paint", 0);
    p.v3("hemi", Vec3::new(1.1, 1.2, 1.35));
    p.v3("soil", Vec3::new(1.2, 0.76, 0.44));
    p.v3("sun", Vec3::new(-0.48, 0.7, 0.53).normalize());
    p.v3("keyLight", Vec3::new(2.9, 2.57, 2.22));
    p.v3("tint", Vec3::ONE);
    p.v3("flash", Vec3::ZERO);
    p.float("opacity", 1.);
}

pub(super) struct Asset {
    pub(super) model: Model,
    meshes: Vec<Mesh>,
}
impl Asset {
    pub(super) fn take(g: &Device, mut model: Model) -> Self {
        let meshes = (0..model.parts.len())
            .map(|i| {
                let fabric = model.keeps_vertices(i);
                let p = &mut model.parts[i];
                let m = Mesh::upload(g, &p.vertices, &p.indices, false);
                if !fabric {
                    p.vertices = Vec::new();
                }
                p.indices = Vec::new();
                m
            })
            .collect();
        Self { model, meshes }
    }
    pub(super) fn draw_part(&self, i: usize, pose: &Pose, prog: &Shader) {
        if let Some(blade) = pose.blade(i) {
            prog.int("bending", 1);
            prog.matrices("blade", blade);
            self.meshes[i].draw();
            prog.int("bending", 0);
        } else if let Some(vertices) = pose.fabric(i) {
            self.meshes[i].draw_deformed(vertices);
        } else {
            self.meshes[i].draw();
        }
    }
    pub(super) fn draw_depth(&self, prog: &Shader, matrix: &str, root: Mat4, pose: &Pose) {
        for (i, m) in pose.matrices.iter().enumerate() {
            if m.x_axis.length_squared() >= 0.000001 {
                prog.mat(matrix, root * *m);
                self.draw_part(i, pose, prog);
            }
        }
    }
    pub(super) fn draw(&self, prog: &Shader, root: Mat4, pose: &Pose) {
        self.draw_palette(prog, root, pose, Vec3::ONE, Vec3::ZERO);
    }
    pub(super) fn draw_palette(
        &self,
        prog: &Shader,
        root: Mat4,
        pose: &Pose,
        tint: Vec3,
        flash: Vec3,
    ) {
        prog.v3("tint", tint);
        prog.v3("flash", flash);
        let mut palette = (tint, flash);
        let mut surface = 0;
        for (i, m) in pose.matrices.iter().enumerate() {
            if m.x_axis.length_squared() < 0.000001 {
                continue;
            }
            // The charging grains take precedence over the Surge tint.
            let glow = (pose.popcorn_glow > 0.)
                .then(|| self.model.popcorn_surface(i, pose.popcorn_glow))
                .flatten();
            let mut next = glow
                .or_else(|| self.model.surge_surface(i, pose.surge))
                .map_or((tint, flash), |(accent, glow)| {
                    (tint * accent, flash + glow)
                });
            if pose.equipment_charge > 0. {
                let hot = match (self.model.id.as_str(), self.model.parts[i].surface) {
                    ("cacau", 2) => Vec3::new(0.40, 0.078, 0.007),
                    ("maquinista", 5) => Vec3::new(0.08, 0.17, 0.22),
                    _ => Vec3::ZERO,
                };
                next.1 += hot * pose.equipment_charge;
            }
            if palette != next {
                prog.v3("tint", next.0);
                prog.v3("flash", next.1);
                palette = next;
            }
            let finish = self.model.parts[i].surface;
            if finish != surface {
                surface = finish;
                prog.int("surface", surface as i32);
            }
            prog.mat("model", root * *m);
            self.draw_part(i, pose, prog);
        }
        if surface != 0 {
            prog.int("surface", 0);
        }
        if palette != (tint, flash) {
            prog.v3("tint", tint);
            prog.v3("flash", flash);
        }
    }
}
