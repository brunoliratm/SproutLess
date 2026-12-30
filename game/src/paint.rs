//! Sprite and type batch. The safe area is 1280 x 720, centred at any aspect.
use crate::gpu::{as_bytes, png_rgba, Device, Shader, Texture};
use glam::Vec2;
use glow::{self as gl, HasContext};
use std::collections::HashMap;

#[cfg(not(target_arch = "wasm32"))]
mod clip;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = sproutModeClip)]
    fn browser_clip(id: &str, x: f32, y: f32, w: f32, h: f32, paused: bool);
}

pub const INK: Color = rgb(0x102b26);
pub const DEEP: Color = rgb(0x081f20);
pub const CREAM: Color = rgb(0xfff9e1);
pub const WHITE: Color = rgb(0xffffff);
pub const GOLD: Color = rgb(0xffd448);
pub const LIME: Color = rgb(0xb7ed65);
pub const PALE: Color = rgb(0xc4ded0);
pub const SKY: Color = rgb(0x78e6ff);
pub const RED: Color = rgb(0xff7861);
pub const VIOLET: Color = rgb(0xe4a4ff);

#[derive(Clone, Copy, Debug)]
pub struct Color(pub [f32; 4]);
pub const fn rgb(n: u32) -> Color {
    Color([
        ((n >> 16) & 255) as f32 / 255.,
        ((n >> 8) & 255) as f32 / 255.,
        (n & 255) as f32 / 255.,
        1.,
    ])
}
pub fn hex(s: &str) -> Color {
    rgb(u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0xffffff))
}
impl Color {
    pub fn a(mut self, alpha: f32) -> Self {
        self.0[3] *= alpha.clamp(0., 1.);
        self
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
pub fn around(x: f32, y: f32, w: f32, h: f32) -> Rect {
    r(x - w * 0.5, y - h * 0.5, w, h)
}
impl Rect {
    pub fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn end(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn contains(self, p: Vec2) -> bool {
        p.x >= self.x && p.x < self.end() && p.y >= self.y && p.y < self.bottom()
    }
    pub fn grow(self, n: f32) -> Self {
        r(self.x - n, self.y - n, self.w + 2. * n, self.h + 2. * n)
    }
    pub fn offset(self, x: f32, y: f32) -> Self {
        r(self.x + x, self.y + y, self.w, self.h)
    }
}

#[derive(Clone, Copy)]
struct Glyph {
    uv: Rect,
    dx: f32,
    dy: f32,
    advance: f32,
}

const VS: &str = r#"#version 330 core
layout(location=0) in vec2 pos;
layout(location=1) in vec2 coords;
layout(location=2) in vec4 ink;
layout(location=3) in vec3 portrait;
uniform vec2 view;
out vec2 uv;
out vec4 c;
out vec2 circle;
flat out float grayscale;
void main(){
    uv=coords*vec2(1./2048.,1./4096.);
    c=ink;
    circle=portrait.xy;
    grayscale=portrait.z;
    gl_Position=vec4((pos-vec2(640.,360.))*vec2(2.,-2.)/view,0.,1.);
}"#;
const FS: &str = r#"#version 330 core
uniform sampler2D atlas;
in vec2 uv;
in vec4 c;
in vec2 circle;
flat in float grayscale;
out vec4 pixel;
void main(){
    vec4 color=texture(atlas,uv,-0.32);
    if(grayscale>0.5){
        float radius=length(circle);
        float edge=fwidth(radius);
        color.a*=1.0-smoothstep(1.0-edge,1.0,radius);
        float luma=dot(color.rgb,vec3(0.2126,0.7152,0.0722));
        // Shade the bottom of the portrait to give the countdown contrast.
        color.rgb=vec3(luma*(0.94-0.55*smoothstep(0.1,0.84,circle.y)));
    }
    pixel=color*c;
}"#;

const LETTER_PX: f32 = 76.;
fn add_font(
    glyphs: &mut HashMap<(bool, char), Glyph>,
    pixels: &mut [u8],
    line: &mut [usize; 3],
    big: bool,
    bytes: &[u8],
) {
    let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
        .expect("Fonte integrada");
    let extra = "ÁÉÍÓÚÜÀÂÊÔÃÕÇáéíóúüàâêôãõçÑñ¿¡×ºª°·–—‘’“”…";
    for ch in (' '..='~').chain(extra.chars()) {
        if glyphs.contains_key(&(big, ch)) {
            continue;
        }
        let (m, mask) = font.rasterize(ch, LETTER_PX);
        if line[0] + m.width + 8 >= 2048 {
            line[0] = 6;
            line[1] += line[2] + 12;
            line[2] = 0;
        }
        let [x, y, _] = *line;
        assert!(y + m.height < 4096, "A fonte excedeu a folha de sprites");
        for (idx, &a) in mask.iter().enumerate() {
            let i = 4 * ((y + idx / m.width) * 2048 + x + idx % m.width);
            pixels[i + 3] = a;
        }
        let uv = r(
            x as f32 - 2.,
            y as f32 - 2.,
            m.width as f32 + 4.,
            m.height as f32 + 4.,
        );
        let g = Glyph {
            uv,
            dx: m.xmin as f32 - 2.,
            dy: -(m.ymin as f32) - m.height as f32 - 2.,
            advance: m.advance_width,
        };
        glyphs.insert((big, ch), g);
        line[0] += m.width + 12;
        line[2] = line[2].max(m.height);
    }
}

// The lower rows of this same texture are reserved for both UI fonts.
fn rasterize_fonts(pixels: &mut [u8], image_height: usize) -> HashMap<(bool, char), Glyph> {
    let mut glyphs = HashMap::new();
    let mut line = [6, image_height + 6, 0];
    add_font(
        &mut glyphs,
        pixels,
        &mut line,
        true,
        include_bytes!("../assets/lilita-one.ttf"),
    );
    add_font(
        &mut glyphs,
        pixels,
        &mut line,
        false,
        include_bytes!("../assets/nunito.ttf"),
    );
    glyphs
}

pub struct Paint {
    g: Device,
    shader: Shader,
    atlas: Texture,
    #[cfg(not(target_arch = "wasm32"))]
    clip: Option<clip::Clip>,
    #[cfg(target_arch = "wasm32")]
    browser_clip_visible: bool,
    clip_at: Option<i32>,
    vao: gl::VertexArray,
    vbo: gl::Buffer,
    sprites: HashMap<String, Rect>,
    glyphs: HashMap<(bool, char), Glyph>,
    data: Vec<[f32; 11]>,
    pub frame: Rect,
    pub shift: Vec2,
    pub alpha: f32,
    pub language: crate::lang::Language,
}
fn atlas_sprites() -> HashMap<String, Rect> {
    let mut sprites: HashMap<_, _> =
        serde_json::from_str::<HashMap<String, [f32; 4]>>(include_str!("../assets/atlas.json"))
            .unwrap()
            .into_iter()
            .map(|(k, [x, y, w, h])| (k, r(x, y, w, h)))
            .collect();
    // A flat fill must sample a single point. Stretching this 2×2 swatch
    // lets linear filtering mix its transparent neighbours into every edge.
    let white = sprites.get_mut("white").unwrap();
    *white = r(white.cx(), white.cy(), 0., 0.);
    sprites
}

impl Paint {
    pub fn new(g: &Device) -> Result<Self, String> {
        let sprites = atlas_sprites();
        let (aw, ah, mut pixels) = png_rgba(include_bytes!("../assets/atlas.png"));
        assert!(aw == 2048 && ah >= 2048 && ah < 4096);
        let base = pixels.len();
        pixels.resize(2048 * 4096 * 4, 255);
        for a in pixels[base + 3..].iter_mut().step_by(4) {
            *a = 0;
        }
        let glyphs = rasterize_fonts(&mut pixels, ah as usize);
        let atlas = Texture::new(g, 2048, 4096, false, Some(&pixels));
        let shader = Shader::new(g, VS, FS)?;
        unsafe {
            let vao = g.create_vertex_array()?;
            g.bind_vertex_array(Some(vao));
            let vbo = g.create_buffer()?;
            g.bind_buffer(gl::ARRAY_BUFFER, Some(vbo));
            for (i, n, off) in [(0, 2, 0), (1, 2, 8), (2, 4, 16), (3, 3, 32)] {
                g.enable_vertex_attrib_array(i);
                g.vertex_attrib_pointer_f32(i, n, gl::FLOAT, false, 44, off);
            }
            g.bind_vertex_array(None);
            Ok(Self {
                g: g.clone(),
                shader,
                atlas,
                #[cfg(not(target_arch = "wasm32"))]
                clip: None,
                #[cfg(target_arch = "wasm32")]
                browser_clip_visible: false,
                clip_at: None,
                vao,
                vbo,
                sprites,
                glyphs,
                data: Vec::with_capacity(12000),
                frame: r(0., 0., 1280., 720.),
                shift: Vec2::ZERO,
                alpha: 1.,
                language: Default::default(),
            })
        }
    }
    pub fn begin(&mut self, w: i32, h: i32) {
        let (w, h) = (w.max(1) as f32, h.max(1) as f32);
        let factor = (1280. / w).max(720. / h);
        self.frame = around(640., 360., factor * w, factor * h);
        self.shift = Vec2::ZERO;
        self.alpha = 1.;
        self.data.clear();
        self.clip_at = None;
    }
    pub fn point(&self, normalized: Vec2) -> Vec2 {
        Vec2::new(
            self.frame.x + normalized.x * self.frame.w,
            self.frame.y + normalized.y * self.frame.h,
        )
    }
    pub fn mode_clip(&mut self, id: &'static str, d: Rect, _elapsed: f32, _paused: bool) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let clip = self.clip.get_or_insert_with(|| clip::Clip::new(&self.g));
            if clip.show(&self.g, id, _elapsed) {
                self.clip_at = Some(self.data.len() as i32);
                // The UI shader maps these atlas coordinates to the full texture.
                self.blit(d, r(0., 0., 2048., 4096.), [WHITE; 4], false);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let f = self.frame;
            self.clip_at = Some(0);
            self.browser_clip_visible = true;
            browser_clip(
                id,
                (d.x + self.shift.x - f.x) / f.w,
                (d.y + self.shift.y - f.y) / f.h,
                d.w / f.w,
                d.h / f.h,
                _paused,
            );
        }
    }
    pub fn finish(&mut self) {
        unsafe {
            let g = &self.g;
            g.disable(gl::DEPTH_TEST);
            g.disable(gl::CULL_FACE);
            g.enable(gl::BLEND);
            g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
            self.shader.bind();
            self.shader
                .v2("view", Vec2::new(self.frame.w, self.frame.h));
            self.atlas.bind(0);
            self.shader.int("atlas", 0);
            g.bind_vertex_array(Some(self.vao));
            g.bind_buffer(gl::ARRAY_BUFFER, Some(self.vbo));
            g.buffer_data_u8_slice(
                gl::ARRAY_BUFFER,
                as_bytes(self.data.as_flattened()),
                gl::STREAM_DRAW,
            );
            #[cfg(not(target_arch = "wasm32"))]
            let start = if let (Some(at), Some(clip)) = (self.clip_at, &self.clip) {
                g.draw_arrays(gl::TRIANGLES, 0, at);
                clip.texture.bind(0);
                g.draw_arrays(gl::TRIANGLES, at, 6);
                self.atlas.bind(0);
                at + 6
            } else {
                self.clip = None;
                0
            };
            #[cfg(target_arch = "wasm32")]
            let start = {
                if self.browser_clip_visible && self.clip_at.is_none() {
                    browser_clip("", 0., 0., 0., 0., true);
                    self.browser_clip_visible = false;
                }
                0
            };
            g.draw_arrays(gl::TRIANGLES, start, self.data.len() as i32 - start);
            g.bind_vertex_array(None);
            g.disable(gl::BLEND);
        }
    }
    fn quad(&mut self, points: [[f32; 2]; 4], tex: Rect, colors: [Color; 4], portrait: bool) {
        let coords = [
            [tex.x, tex.y],
            [tex.end(), tex.y],
            [tex.end(), tex.bottom()],
            [tex.x, tex.bottom()],
        ];
        let circle = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]];
        for i in [0, 1, 2, 0, 2, 3] {
            let [x, y] = points[i];
            let [u, v] = coords[i];
            let [red, green, blue, a] = colors[i].0;
            self.data.push([
                x + self.shift.x,
                y + self.shift.y,
                u,
                v,
                red,
                green,
                blue,
                a * self.alpha,
                circle[i][0],
                circle[i][1],
                if portrait { 1. } else { 0. },
            ]);
        }
    }
    fn blit(&mut self, d: Rect, tex: Rect, colors: [Color; 4], portrait: bool) {
        self.quad(
            [
                [d.x, d.y],
                [d.end(), d.y],
                [d.end(), d.bottom()],
                [d.x, d.bottom()],
            ],
            tex,
            colors,
            portrait,
        );
    }
    pub fn gradient(&mut self, d: Rect, c1: Color, c2: Color, vertical: bool) {
        self.blit(
            d,
            self.sprites["white"],
            if vertical {
                [c1, c1, c2, c2]
            } else {
                [c1, c2, c2, c1]
            },
            false,
        );
    }
    pub fn block(&mut self, d: Rect, c: Color) {
        self.blit(d, self.sprites["white"], [c; 4], false)
    }
    pub fn poly(&mut self, p: [[f32; 2]; 4], c: Color) {
        self.quad(p, self.sprites["white"], [c; 4], false)
    }
    pub fn slant(&mut self, d: Rect, s: f32, c: Color) {
        self.poly(
            [
                [d.x + s, d.y],
                [d.end() + s, d.y],
                [d.end() - s, d.bottom()],
                [d.x - s, d.bottom()],
            ],
            c,
        );
    }
    pub fn line(&mut self, a: Vec2, b: Vec2, width: f32, c: Color) {
        let n = (b - a).normalize_or_zero().perp() * width * 0.5;
        self.poly(
            [
                (a - n).to_array(),
                (b - n).to_array(),
                (b + n).to_array(),
                (a + n).to_array(),
            ],
            c,
        );
    }
    pub fn ring(&mut self, x: f32, y: f32, r: f32, w: f32, fraction: f32, c: Color) {
        self.arc(
            Vec2::new(x, y),
            r,
            w,
            -std::f32::consts::FRAC_PI_2,
            std::f32::consts::TAU * fraction,
            c,
        );
    }
    pub fn arc(&mut self, center: Vec2, r: f32, w: f32, start: f32, sweep: f32, c: Color) {
        let steps = (r * 2.4).clamp(18., 120.);
        let k = (steps * sweep.abs() / std::f32::consts::TAU).ceil() as i32;
        let mut a = Vec2::from_angle(start);
        for i in 1..=k {
            let b = Vec2::from_angle(start + sweep * (i as f32 / k as f32));
            self.poly(
                [
                    (center + a * (r - w)).to_array(),
                    (center + a * r).to_array(),
                    (center + b * r).to_array(),
                    (center + b * (r - w)).to_array(),
                ],
                c,
            );
            a = b;
        }
    }
    pub fn disc(&mut self, x: f32, y: f32, r: f32, c: Color) {
        self.sprite("disc", around(x, y, 2. * r, 2. * r), c)
    }
    pub fn sprite(&mut self, id: &str, d: Rect, c: Color) {
        if let Some(&uv) = self.sprites.get(id) {
            self.blit(d, uv, [c; 4], false);
        }
    }
    pub fn has_sprite(&self, id: &str) -> bool {
        self.sprites.contains_key(id)
    }
    pub fn crop(&mut self, id: &str, d: Rect, c: Color) {
        if let Some(&uv) = self.sprites.get(id) {
            let s = (uv.w / d.w).min(uv.h / d.h);
            let clipped = around(uv.cx(), uv.cy(), s * d.w, s * d.h);
            self.blit(d, clipped, [c; 4], false);
        }
    }
    pub fn gray_portrait(&mut self, id: &str, x: f32, y: f32, radius: f32) {
        if let Some(&uv) = self.sprites.get(id) {
            // The atlas portraits show the whole character; zoom in on the face.
            let size = uv.w.min(uv.h) * 0.74;
            let clipped = around(uv.cx(), uv.y + uv.h * 0.41, size, size);
            self.blit(
                around(x, y, 2. * radius, 2. * radius),
                clipped,
                [WHITE; 4],
                true,
            );
        }
    }
    pub fn icon(&mut self, name: &str, x: f32, y: f32, size: f32, c: Color) {
        self.sprite(&format!("#{name}"), around(x, y, size, size), c);
    }
    fn glyph(&self, ch: char, big: bool) -> Glyph {
        *self
            .glyphs
            .get(&(big, ch))
            .unwrap_or_else(|| &self.glyphs[&(big, '?')])
    }
    pub fn width(&self, s: &str, size: f32, big: bool) -> f32 {
        self.line_width(&self.language.text(s), size, big)
    }
    fn line_width(&self, s: &str, size: f32, big: bool) -> f32 {
        s.chars().map(|ch| self.glyph(ch, big).advance).sum::<f32>() * (size / LETTER_PX)
    }
    pub fn words(
        &mut self,
        s: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        big: bool,
        anchor: f32,
    ) {
        let localized = self.language.text(s);
        self.draw_line(&localized, x, y, size, color, big, anchor);
    }
    fn draw_line(
        &mut self,
        s: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        big: bool,
        anchor: f32,
    ) {
        let scale = size / LETTER_PX;
        let mut cursor = x - self.line_width(s, size, big) * anchor;
        let base = y + size * if big { 0.345 } else { 0.343 };
        for ch in s.chars() {
            let g = self.glyph(ch, big);
            if ch != ' ' {
                self.blit(
                    r(
                        cursor + scale * g.dx,
                        base + scale * g.dy,
                        g.uv.w * scale,
                        g.uv.h * scale,
                    ),
                    g.uv,
                    [color; 4],
                    false,
                );
            }
            cursor += scale * g.advance;
        }
    }
    pub fn title(&mut self, s: &str, x: f32, y: f32, size: f32, c: Color) {
        self.words(s, x, y, size, c, true, 0.)
    }
    pub fn center(&mut self, s: &str, x: f32, y: f32, size: f32, c: Color) {
        self.words(s, x, y, size, c, true, 0.5)
    }
    pub fn right(&mut self, s: &str, x: f32, y: f32, size: f32, c: Color) {
        self.words(s, x, y, size, c, true, 1.)
    }
    pub fn body(&mut self, s: &str, x: f32, y: f32, size: f32, c: Color) {
        self.words(s, x, y, size, c, false, 0.)
    }
    pub fn mid(&mut self, s: &str, x: f32, y: f32, size: f32, c: Color) {
        self.words(s, x, y, size, c, false, 0.5)
    }
    pub fn fit_title(&mut self, s: &str, x: f32, y: f32, sz: f32, w: f32, c: Color) {
        let localized = self.language.text(s);
        let scale = (w / self.line_width(&localized, sz, true)).clamp(0., 1.);
        self.draw_line(&localized, x, y, sz * scale, c, true, 0.);
    }
    pub fn para(&mut self, s: &str, d: Rect, size: f32, c: Color) -> f32 {
        let localized = self.language.text(s);
        let mut font = size;
        let mut lines = Vec::new();
        // Wrap the translation first. Longer labels must stay inside their panel.
        loop {
            lines.clear();
            let mut line = String::new();
            let mut width = 0.;
            let space = self.line_width(" ", font, false);
            for word in localized.split_whitespace() {
                let next = self.line_width(word, font, false);
                if !line.is_empty() && width + space + next > d.w {
                    lines.push(std::mem::take(&mut line));
                    width = 0.;
                }
                if !line.is_empty() {
                    line.push(' ');
                    width += space;
                }
                line.push_str(word);
                width += next;
            }
            if !line.is_empty() {
                lines.push(line);
            }
            if font * 1.25 * lines.len() as f32 <= d.h || font <= 13. {
                break;
            }
            font -= 0.5;
        }
        let mut y = d.y;
        for line in lines {
            self.draw_line(&line, d.x, y, font, c, false, 0.);
            y += font * 1.25;
        }
        y
    }
}
impl Drop for Paint {
    fn drop(&mut self) {
        unsafe {
            self.g.delete_vertex_array(self.vao);
            self.g.delete_buffer(self.vbo)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_fills_sample_only_opaque_white() {
        let sprites = atlas_sprites();
        let uv = sprites["white"];
        assert_eq!((uv.w, uv.h), (0., 0.));
        let (w, _, pixels) = png_rgba(include_bytes!("../assets/atlas.png"));
        // Check the four texels used by linear filtering at this coordinate.
        for y in [uv.y as usize - 1, uv.y as usize] {
            for x in [uv.x as usize - 1, uv.x as usize] {
                let i = (y * w as usize + x) * 4;
                assert_eq!(&pixels[i..i + 4], &[255; 4]);
            }
        }
    }

    #[test]
    fn portraits_leave_room_for_both_localized_fonts() {
        let (w, h, mut pixels) = png_rgba(include_bytes!("../assets/atlas.png"));
        assert_eq!(w, 2048);
        assert!(h < 4096);
        pixels.resize(2048 * 4096 * 4, 0);
        let glyphs = rasterize_fonts(&mut pixels, h as usize);
        for big in [false, true] {
            for c in "Bóris Íria Ñãç¿¡".chars() {
                let uv = glyphs[&(big, c)].uv;
                assert!(uv.y >= h as f32 && uv.bottom() < 4096.);
            }
        }
    }
}
