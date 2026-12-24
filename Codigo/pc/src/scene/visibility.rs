//! Keep the original index order, including coplanar trim. Skip entire
//! consecutive runs of triangles outside the local camera frustum.
use super::*;
use glam::Vec4;

const BLOCK: usize = 256 * 3;

fn clip_planes(m: Mat4) -> [Vec4; 6] {
    let (x, y, z, w) = (m.row(0), m.row(1), m.row(2), m.row(3));
    [w + x, w - x, w + y, w - y, w + z, w - z]
}

struct Bounds {
    center: Vec3,
    extent: Vec3,
}

impl Bounds {
    fn visible(&self, planes: &[Vec4; 6]) -> bool {
        planes.iter().all(|p| {
            let n = p.truncate();
            n.dot(self.center) + p.w + n.abs().dot(self.extent) >= -0.001
        })
    }
}

pub(super) struct LevelPart {
    mesh: Mesh,
    blocks: Vec<Bounds>,
    runs: Vec<(usize, usize)>,
    count: usize,
}

impl LevelPart {
    pub(super) fn upload(g: &Device, raw: &broto_stage::Mesh) -> Self {
        let blocks = raw
            .indices
            .chunks(BLOCK)
            .map(|indices| {
                let mut min = Vec3::splat(f32::INFINITY);
                let mut max = Vec3::splat(f32::NEG_INFINITY);
                for &i in indices {
                    let p = Vec3::from_slice(&raw.vertices[i as usize]);
                    min = min.min(p);
                    max = max.max(p);
                }
                Bounds {
                    center: (min + max) * 0.5,
                    extent: (max - min) * 0.5,
                }
            })
            .collect();
        Self {
            mesh: Mesh::upload(g, &raw.vertices, &raw.indices, false),
            count: raw.indices.len(),
            blocks,
            runs: Vec::new(),
        }
    }

    // Occluders outside the camera can still cast shadows into the scene.
    pub(super) fn draw(&self) {
        self.mesh.draw();
    }

    // Cull once per camera, then replay the same contiguous ranges in
    // the depth and colour passes. Reuse their storage on the next frame.
    pub(super) fn select(&mut self, m: Mat4) {
        self.runs.clear();
        let planes = clip_planes(m);
        let mut start = 0;
        for (i, b) in self.blocks.iter().enumerate() {
            if !b.visible(&planes) {
                if i * BLOCK > start {
                    self.runs.push((start, i * BLOCK));
                }
                start = (i + 1) * BLOCK;
            }
        }
        if start < self.count {
            self.runs.push((start, self.count));
        }
    }

    pub(super) fn draw_visible(&self, shader: &Shader, pose: Mat4) {
        if self.runs.is_empty() {
            return;
        }
        shader.mat("model", pose);
        self.mesh.draw_ranges(&self.runs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_blocks_that_straddle_the_near_plane_or_an_edge() {
        let p = clip_planes(Mat4::perspective_rh_gl(90f32.to_radians(), 1., 0.1, 10.));
        let visible = |x, z| {
            Bounds {
                center: Vec3::new(x, 0., z),
                extent: Vec3::splat(0.25),
            }
            .visible(&p)
        };
        assert!(visible(0., 0.));
        assert!(visible(-3.4, -3.));
        assert!(visible(3.4, -3.));
        assert!(visible(0., -10.2));
        assert!(!visible(0., 0.5));
        assert!(!visible(3.6, -3.));
        assert!(!visible(0., -10.7));
    }

    #[test]
    fn preserve_visible_corners_under_local_transforms() {
        let vp = Mat4::perspective_rh_gl(1.3, 1.6, 0.045, 280.)
            * Mat4::look_at_rh(Vec3::new(2., 1., 5.), Vec3::ZERO, Vec3::Y);
        let m = vp
            * Mat4::from_rotation_translation(
                glam::Quat::from_rotation_y(0.8),
                Vec3::new(5., 1., -2.),
            );
        let p = clip_planes(m);
        let extent = Vec3::new(1., 2., 1.5);
        let mut crossing = 0;
        for x in -16..=16 {
            for z in -12..=12 {
                let b = Bounds {
                    center: Vec3::new(x as f32, 0., z as f32),
                    extent,
                };
                let inside = |v: Vec3| {
                    let clip = m * v.extend(1.);
                    clip.truncate().abs().max_element() <= clip.w
                };
                if !inside(b.center)
                    && (0..8).any(|i| {
                        let sign = |bit| if i & bit == 0 { -1. } else { 1. };
                        inside(b.center + extent * Vec3::new(sign(1), sign(2), sign(4)))
                    })
                {
                    crossing += 1;
                    assert!(b.visible(&p));
                }
            }
        }
        assert!(crossing > 0);
    }
}
