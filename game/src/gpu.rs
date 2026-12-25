//! Shared GL 3.3 and WebGL2 resource owners. All objects are dropped on the
//! rendering thread. Vertices contain f32s, indices are u16 or u32.
use glam::{Mat4, Vec2, Vec3};
use glow::{self as gl, HasContext};
use std::{collections::HashMap, rc::Rc};

pub type Device = Rc<gl::Context>;

pub fn as_bytes(values: &[f32]) -> &[u8] {
    // SAFETY: f32 is fully initialized, and the returned view is immutable.
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast(), std::mem::size_of_val(values)) }
}
fn indices_as_bytes(values: &[u32]) -> &[u8] {
    // SAFETY: as above, including for empty slices.
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast(), std::mem::size_of_val(values)) }
}

pub struct Shader {
    g: Device,
    id: gl::Program,
    uniforms: HashMap<String, gl::UniformLocation>,
}
impl Shader {
    pub fn new(g: &Device, vertex: &str, fragment: &str) -> Result<Self, String> {
        unsafe {
            let id = g.create_program()?;
            for (kind, src) in [(gl::VERTEX_SHADER, vertex), (gl::FRAGMENT_SHADER, fragment)] {
                let shader = g.create_shader(kind)?;
                // WebGL 2 uses the ES dialect. Match precision across stages
                // and retain full precision for the sampled light volumes.
                #[cfg(target_arch = "wasm32")]
                let source = src.replacen(
                    "#version 330 core",
                    concat!(
                        "#version 300 es\n",
                        "precision highp float;\n",
                        "precision highp int;\n",
                        "precision highp sampler2D;\n",
                        "precision highp sampler2DShadow;\n",
                        "precision highp sampler3D;",
                    ),
                    1,
                );
                #[cfg(target_arch = "wasm32")]
                let src = source.as_str();
                g.shader_source(shader, src);
                g.compile_shader(shader);
                if !g.get_shader_compile_status(shader) {
                    let error = g.get_shader_info_log(shader);
                    g.delete_shader(shader);
                    g.delete_program(id);
                    return Err(format!("Erro no programa gráfico {kind} — {error}"));
                }
                g.attach_shader(id, shader);
                g.delete_shader(shader);
            }
            g.link_program(id);
            if !g.get_program_link_status(id) {
                let error = g.get_program_info_log(id);
                g.delete_program(id);
                return Err(error);
            }
            let mut uniforms = HashMap::new();
            for i in 0..g.get_active_uniforms(id) {
                if let Some(u) = g.get_active_uniform(id, i) {
                    let base = u.name.trim_end_matches("[0]");
                    if let Some(loc) = g.get_uniform_location(id, base) {
                        uniforms.insert(base.to_string(), loc);
                    }
                }
            }
            Ok(Self {
                g: g.clone(),
                id,
                uniforms,
            })
        }
    }
    pub fn bind(&self) {
        unsafe { self.g.use_program(Some(self.id)) }
    }
    pub fn mat(&self, key: &str, x: Mat4) {
        unsafe {
            self.g
                .uniform_matrix_4_f32_slice(self.uniforms.get(key), false, &x.to_cols_array())
        }
    }
    pub fn matrices<const N: usize>(&self, key: &str, values: &[Mat4; N]) {
        let cols = values.map(|m| m.to_cols_array());
        unsafe {
            self.g
                .uniform_matrix_4_f32_slice(self.uniforms.get(key), false, cols.as_flattened())
        }
    }
    pub fn v3(&self, key: &str, x: Vec3) {
        unsafe { self.g.uniform_3_f32(self.uniforms.get(key), x.x, x.y, x.z) }
    }
    pub fn v2(&self, key: &str, x: Vec2) {
        unsafe { self.g.uniform_2_f32(self.uniforms.get(key), x.x, x.y) }
    }
    pub fn list(&self, key: &str, x: &[[f32; 4]]) {
        unsafe {
            self.g
                .uniform_4_f32_slice(self.uniforms.get(key), x.as_flattened())
        }
    }
    pub fn float(&self, key: &str, x: f32) {
        unsafe { self.g.uniform_1_f32(self.uniforms.get(key), x) }
    }
    pub fn int(&self, key: &str, x: i32) {
        unsafe { self.g.uniform_1_i32(self.uniforms.get(key), x) }
    }
}
impl Drop for Shader {
    fn drop(&mut self) {
        unsafe { self.g.delete_program(self.id) }
    }
}

// Small parts do not need a 32-bit index per triangle corner. Reserve
// 0xffff for primitive restart and never truncate an out-of-range index.
fn short_indices(vertex_count: usize, indices: &[u32]) -> Option<Vec<u8>> {
    if vertex_count > u16::MAX as usize || indices.iter().any(|&i| i >= vertex_count as u32) {
        return None;
    }
    Some(
        indices
            .iter()
            .flat_map(|&i| (i as u16).to_ne_bytes())
            .collect(),
    )
}

pub struct Mesh {
    g: Device,
    vao: gl::VertexArray,
    vbo: gl::Buffer,
    elements: gl::Buffer,
    stream: Option<gl::Buffer>,
    index_type: u32,
    count: i32,
}
impl Mesh {
    pub fn upload(g: &Device, vertices: &[[f32; 12]], indices: &[u32], instanced: bool) -> Self {
        unsafe {
            let vao = g.create_vertex_array().unwrap();
            g.bind_vertex_array(Some(vao));
            let vbo = g.create_buffer().unwrap();
            g.bind_buffer(gl::ARRAY_BUFFER, Some(vbo));
            g.buffer_data_u8_slice(
                gl::ARRAY_BUFFER,
                as_bytes(vertices.as_flattened()),
                gl::STATIC_DRAW,
            );
            for n in 0..4 {
                g.enable_vertex_attrib_array(n);
                g.vertex_attrib_pointer_f32(n, 3, gl::FLOAT, false, 48, n as i32 * 12);
            }
            let elements = g.create_buffer().unwrap();
            g.bind_buffer(gl::ELEMENT_ARRAY_BUFFER, Some(elements));
            let index_type = if let Some(short) = short_indices(vertices.len(), indices) {
                g.buffer_data_u8_slice(gl::ELEMENT_ARRAY_BUFFER, &short, gl::STATIC_DRAW);
                gl::UNSIGNED_SHORT
            } else {
                g.buffer_data_u8_slice(
                    gl::ELEMENT_ARRAY_BUFFER,
                    indices_as_bytes(indices),
                    gl::STATIC_DRAW,
                );
                gl::UNSIGNED_INT
            };
            let stream = instanced.then(|| {
                let b = g.create_buffer().unwrap();
                g.bind_buffer(gl::ARRAY_BUFFER, Some(b));
                for n in 0..6 {
                    g.enable_vertex_attrib_array(4 + n);
                    g.vertex_attrib_pointer_f32(4 + n, 4, gl::FLOAT, false, 96, 16 * n as i32);
                    g.vertex_attrib_divisor(4 + n, 1);
                }
                b
            });
            g.bind_vertex_array(None);
            Self {
                g: g.clone(),
                vao,
                vbo,
                elements,
                index_type,
                stream,
                count: indices.len() as i32,
            }
        }
    }
    pub fn draw_deformed(&self, vertices: &[[f32; 12]]) {
        // Orphan the previous stream: another actor of this species may
        // still be using its pose in the preceding draw.
        unsafe {
            self.g.bind_buffer(gl::ARRAY_BUFFER, Some(self.vbo));
            self.g.buffer_data_u8_slice(
                gl::ARRAY_BUFFER,
                as_bytes(vertices.as_flattened()),
                gl::STREAM_DRAW,
            );
        }
        self.draw();
    }

    pub fn draw(&self) {
        self.draw_ranges(&[(0, self.count as usize)]);
    }
    pub fn draw_ranges(&self, ranges: &[(usize, usize)]) {
        let stride = if self.index_type == gl::UNSIGNED_SHORT {
            2
        } else {
            4
        };
        unsafe {
            self.g.bind_vertex_array(Some(self.vao));
            for &(start, end) in ranges {
                debug_assert!(start <= end && end <= self.count as usize);
                self.g.draw_elements(
                    gl::TRIANGLES,
                    (end - start) as i32,
                    self.index_type,
                    (start * stride) as i32,
                );
            }
        }
    }
    pub fn draw_many(&self, instances: &[[f32; 24]]) {
        if instances.is_empty() {
            return;
        }
        unsafe {
            let g = &self.g;
            g.bind_vertex_array(Some(self.vao));
            g.bind_buffer(gl::ARRAY_BUFFER, self.stream);
            g.buffer_data_u8_slice(
                gl::ARRAY_BUFFER,
                as_bytes(instances.as_flattened()),
                gl::STREAM_DRAW,
            );
            g.draw_elements_instanced(
                gl::TRIANGLES,
                self.count,
                self.index_type,
                0,
                instances.len() as i32,
            );
        }
    }
}
impl Drop for Mesh {
    fn drop(&mut self) {
        unsafe {
            self.g.delete_vertex_array(self.vao);
            self.g.delete_buffer(self.vbo);
            self.g.delete_buffer(self.elements);
            if let Some(b) = self.stream {
                self.g.delete_buffer(b)
            }
        }
    }
}

#[test]
fn narrow_indices_round_trip_and_keep_large_meshes_wide() {
    let packed = short_indices(65535, &[0, 1, 65534]).unwrap();
    assert_eq!(packed.len(), 6);
    assert_eq!(u16::from_ne_bytes([packed[4], packed[5]]), 65534);
    assert!(short_indices(65536, &[65535]).is_none());
    assert!(short_indices(32, &[65536]).is_none());
}

pub fn png_rgba(raw: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut decoder = png::Decoder::new(raw);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().expect("PNG integrado");
    let mut v = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut v).unwrap();
    v.truncate(info.buffer_size());
    assert_eq!(info.color_type, png::ColorType::Rgba);
    (info.width, info.height, v)
}

pub struct Texture {
    g: Device,
    pub id: gl::Texture,
    target: u32,
}
impl Texture {
    pub fn new(g: &Device, w: i32, h: i32, depth: bool, pixels: Option<&[u8]>) -> Self {
        Self::try_new(g, w, h, depth, pixels).expect("OpenGL texture")
    }
    fn try_new(g: &Device, w: i32, h: i32, depth: bool, pixels: Option<&[u8]>) -> Option<Self> {
        unsafe {
            let id = g.create_texture().ok()?;
            g.bind_texture(gl::TEXTURE_2D, Some(id));
            let params = |key, v| g.tex_parameter_i32(gl::TEXTURE_2D, key, v as i32);
            params(gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE);
            params(gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE);
            params(gl::TEXTURE_MIN_FILTER, gl::LINEAR);
            params(gl::TEXTURE_MAG_FILTER, gl::LINEAR);
            let (format, internal, kind) = if depth {
                params(gl::TEXTURE_COMPARE_MODE, gl::COMPARE_REF_TO_TEXTURE);
                params(gl::TEXTURE_COMPARE_FUNC, gl::LEQUAL);
                (gl::DEPTH_COMPONENT, gl::DEPTH_COMPONENT24, gl::UNSIGNED_INT)
            } else {
                (gl::RGBA, gl::RGBA8, gl::UNSIGNED_BYTE)
            };
            g.tex_image_2d(
                gl::TEXTURE_2D,
                0,
                internal as i32,
                w,
                h,
                0,
                format,
                kind,
                gl::PixelUnpackData::Slice(pixels),
            );
            if pixels.is_some() {
                params(gl::TEXTURE_MIN_FILTER, gl::LINEAR_MIPMAP_LINEAR);
                g.generate_mipmap(gl::TEXTURE_2D);
            }
            Some(Self {
                g: g.clone(),
                id,
                target: gl::TEXTURE_2D,
            })
        }
    }
    pub fn volume(g: &Device, size: [i32; 3], pixels: &[u8], rgb: bool) -> Self {
        let [w, d, h] = size;
        let (internal, format, channels) = if rgb {
            (gl::RGB8, gl::RGB, 3)
        } else {
            (gl::RG8, gl::RG, 2)
        };
        assert_eq!(pixels.len(), (w * d * h * channels) as usize);
        unsafe {
            let id = g.create_texture().unwrap();
            let target = gl::TEXTURE_3D;
            g.active_texture(gl::TEXTURE0 + 3);
            g.bind_texture(target, Some(id));
            for wrap in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T, gl::TEXTURE_WRAP_R] {
                g.tex_parameter_i32(target, wrap, gl::CLAMP_TO_EDGE as i32);
            }
            for filter in [gl::TEXTURE_MAG_FILTER, gl::TEXTURE_MIN_FILTER] {
                g.tex_parameter_i32(target, filter, gl::LINEAR as i32);
            }
            // glow 0.16 passes border before depth to WebGL's texImage3D.
            // Immutable storage avoids that call and keeps the native GL 3.3 path.
            #[cfg(target_arch = "wasm32")]
            {
                // WebGL 2 permits 256-wide volumes. Only the X axis of
                // our light grids can exceed it. Average adjacent voxels
                // in that case, preserving the same normalized world UVs.
                let half;
                let (w, pixels) = if w > g.get_parameter_i32(gl::MAX_3D_TEXTURE_SIZE) {
                    let n = channels as usize;
                    half = pixels
                        .chunks_exact(2 * n)
                        .flat_map(|pair| {
                            (0..n)
                                .map(move |c| ((pair[c] as u16 + pair[c + n] as u16 + 1) / 2) as u8)
                        })
                        .collect::<Vec<_>>();
                    (w / 2, half.as_slice())
                } else {
                    (w, pixels)
                };
                g.tex_storage_3d(target, 1, internal, w, d, h);
                g.tex_sub_image_3d(
                    target,
                    0,
                    0,
                    0,
                    0,
                    w,
                    d,
                    h,
                    format,
                    gl::UNSIGNED_BYTE,
                    gl::PixelUnpackData::Slice(Some(pixels)),
                );
            }
            #[cfg(not(target_arch = "wasm32"))]
            g.tex_image_3d(
                target,
                0,
                internal as i32,
                w,
                d,
                h,
                0,
                format,
                gl::UNSIGNED_BYTE,
                gl::PixelUnpackData::Slice(Some(pixels)),
            );
            Self {
                g: g.clone(),
                id,
                target,
            }
        }
    }
    pub fn bind(&self, slot: u32) {
        unsafe {
            self.g.active_texture(gl::TEXTURE0 + slot);
            self.g.bind_texture(self.target, Some(self.id));
        }
    }
}
impl Drop for Texture {
    fn drop(&mut self) {
        unsafe { self.g.delete_texture(self.id) }
    }
}

/// RGBA + depth render target for the game, or a depth-only shadow atlas.
pub struct Target {
    g: Device,
    fbo: gl::Framebuffer,
    depth: Option<gl::Renderbuffer>,
    multisample: Option<(gl::Framebuffer, gl::Renderbuffer)>,
    pub texture: Texture,
    pub w: i32,
    pub h: i32,
    pub samples: i32,
}
impl Target {
    pub fn new(g: &Device, w: i32, h: i32, samples: i32, shadow: bool) -> Self {
        Self::try_new(g, w, h, samples, shadow).expect("OpenGL framebuffer")
    }
    pub fn try_new(g: &Device, w: i32, h: i32, samples: i32, shadow: bool) -> Option<Self> {
        unsafe {
            g.active_texture(gl::TEXTURE0);
            let texture = Texture::try_new(g, w, h, shadow, None)?;
            let fbo = g.create_framebuffer().ok()?;
            // Own attachments as they are created so a failed optional
            // allocation also releases the texture and partial framebuffer.
            let mut target = Self {
                g: g.clone(),
                fbo,
                depth: None,
                multisample: None,
                texture,
                w,
                h,
                samples,
            };
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(fbo));
            let attach = if shadow {
                gl::DEPTH_ATTACHMENT
            } else {
                gl::COLOR_ATTACHMENT0
            };
            g.framebuffer_texture_2d(
                gl::FRAMEBUFFER,
                attach,
                gl::TEXTURE_2D,
                Some(target.texture.id),
                0,
            );
            if shadow {
                g.draw_buffers(&[gl::NONE]);
                g.read_buffer(gl::NONE)
            }
            let storage = |fmt, attachment| {
                let b = g.create_renderbuffer().ok()?;
                g.bind_renderbuffer(gl::RENDERBUFFER, Some(b));
                if samples > 1 {
                    g.renderbuffer_storage_multisample(gl::RENDERBUFFER, samples, fmt, w, h)
                } else {
                    g.renderbuffer_storage(gl::RENDERBUFFER, fmt, w, h)
                }
                g.framebuffer_renderbuffer(gl::FRAMEBUFFER, attachment, gl::RENDERBUFFER, Some(b));
                Some(b)
            };
            let complete =
                || g.check_framebuffer_status(gl::FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE;
            if samples > 1 && !shadow {
                if !complete() {
                    return None;
                }
                let buf = g.create_framebuffer().ok()?;
                g.bind_framebuffer(gl::FRAMEBUFFER, Some(buf));
                let Some(color) = storage(gl::RGBA8, gl::COLOR_ATTACHMENT0) else {
                    g.delete_framebuffer(buf);
                    return None;
                };
                target.multisample = Some((buf, color));
            }
            if !shadow {
                target.depth = Some(storage(gl::DEPTH_COMPONENT24, gl::DEPTH_ATTACHMENT)?);
            }
            let ready = complete();
            g.bind_framebuffer(gl::FRAMEBUFFER, None);
            ready.then_some(target)
        }
    }
    pub fn begin(&self) {
        unsafe {
            self.g.bind_framebuffer(
                gl::FRAMEBUFFER,
                Some(self.multisample.map_or(self.fbo, |m| m.0)),
            );
            self.g.viewport(0, 0, self.w, self.h);
        }
    }
    pub fn end(&self) {
        unsafe {
            if let Some((src, _)) = self.multisample {
                self.g.bind_framebuffer(gl::READ_FRAMEBUFFER, Some(src));
                self.g
                    .bind_framebuffer(gl::DRAW_FRAMEBUFFER, Some(self.fbo));
                self.g.blit_framebuffer(
                    0,
                    0,
                    self.w,
                    self.h,
                    0,
                    0,
                    self.w,
                    self.h,
                    gl::COLOR_BUFFER_BIT,
                    gl::NEAREST,
                );
            }
            self.g.bind_framebuffer(gl::FRAMEBUFFER, None);
        }
    }
}
impl Drop for Target {
    fn drop(&mut self) {
        unsafe {
            self.g.delete_framebuffer(self.fbo);
            if let Some(d) = self.depth {
                self.g.delete_renderbuffer(d)
            }
            if let Some((f, b)) = self.multisample {
                self.g.delete_framebuffer(f);
                self.g.delete_renderbuffer(b)
            }
        }
    }
}

pub struct Quad {
    g: Device,
    vao: gl::VertexArray,
}
impl Quad {
    pub fn new(g: &Device) -> Self {
        Self {
            g: g.clone(),
            vao: unsafe { g.create_vertex_array().unwrap() },
        }
    }
    pub fn draw(&self) {
        unsafe {
            self.g.bind_vertex_array(Some(self.vao));
            self.g.draw_arrays(gl::TRIANGLES, 0, 3)
        }
    }
}
impl Drop for Quad {
    fn drop(&mut self) {
        unsafe { self.g.delete_vertex_array(self.vao) }
    }
}
