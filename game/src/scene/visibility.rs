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

// Append just the useful occluders to the same index buffer. Each boundary
// maps a block in the full mesh to its (possibly empty) depth-only range.
// The original prefix stays intact for colour, silhouettes and shadows.
fn append_occluders(raw: &mut broto_stage::Mesh) -> Vec<usize> {
    const MIN_AREA: f32 = 0.05;
    let end = raw.indices.len();
    let mut offsets = Vec::with_capacity(end.div_ceil(BLOCK) + 1);
    for start in (0..end).step_by(BLOCK) {
        offsets.push(raw.indices.len());
        for i in (start..(start + BLOCK).min(end)).step_by(3) {
            let triangle = [raw.indices[i], raw.indices[i + 1], raw.indices[i + 2]];
            let [a, b, c] = triangle.map(|j| Vec3::from_slice(&raw.vertices[j as usize]));
            if (b - a).cross(c - a).length_squared() >= 4. * MIN_AREA * MIN_AREA {
                raw.indices.extend(triangle);
            }
        }
    }
    offsets.push(raw.indices.len());
    offsets
}

pub(super) struct LevelPart {
    mesh: Mesh,
    blocks: Vec<Bounds>,
    runs: Vec<(usize, usize)>,
    count: usize,
    depth_offsets: Vec<usize>,
    depth_runs: Vec<(usize, usize)>,
}

impl LevelPart {
    pub(super) fn upload(g: &Device, raw: &mut broto_stage::Mesh) -> Self {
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
        let count = raw.indices.len();
        let depth_offsets = if cfg!(target_arch = "wasm32") {
            Vec::new()
        } else {
            append_occluders(raw)
        };
        Self {
            mesh: Mesh::upload(g, &raw.vertices, &raw.indices, false),
            count,
            depth_offsets,
            depth_runs: Vec::new(),
            blocks,
            runs: Vec::new(),
        }
    }

    // Occluders outside the camera can still cast shadows into the scene.
    pub(super) fn draw(&self) {
        self.mesh.draw_ranges(&[(0, self.count)]);
    }

    // Cull once per camera. Both passes reuse their storage on the next frame.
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
        if !self.depth_offsets.is_empty() {
            self.depth_runs.clear();
            for &(start, end) in &self.runs {
                let a = self.depth_offsets[start / BLOCK];
                let b = self.depth_offsets[end.div_ceil(BLOCK)];
                if a < b {
                    self.depth_runs.push((a, b));
                }
            }
        }
    }

    pub(super) fn draw_visible(&self, shader: &Shader, pose: Mat4, depth_only: bool) {
        let runs = if depth_only {
            &self.depth_runs
        } else {
            &self.runs
        };
        if runs.is_empty() {
            return;
        }
        shader.mat("model", pose);
        self.mesh.draw_ranges(runs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_ranges_preserve_shadows_and_skip_small_triangles() {
        let mut vertices = vec![[0.; 12]; 4];
        vertices[1][0] = 1.;
        vertices[2][1] = 0.099;
        vertices[3][1] = 0.101;
        let mut indices = [0, 1, 2].repeat(BLOCK / 3);
        indices.extend([0, 1, 3, 2, 1, 0, 3, 1, 0]);
        let count = indices.len();
        let mut raw = broto_stage::Mesh {
            vertices,
            indices: indices.clone(),
        };
        let offsets = append_occluders(&mut raw);
        assert_eq!(offsets, [count, count, count + 6]);
        assert_eq!(&raw.indices[..count], &indices);
        assert_eq!(&raw.indices[count..], &[0, 1, 3, 3, 1, 0]);
    }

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
