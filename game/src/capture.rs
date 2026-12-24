use glow::{self as gl, HasContext};
use std::{
    fs::File,
    io::{self, BufWriter},
    path::Path,
};

pub fn save(g: &gl::Context, w: i32, h: i32, path: impl AsRef<Path>) -> io::Result<()> {
    let top = rgb(g, w, h);
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&top)?;
    Ok(())
}

pub fn rgb(g: &gl::Context, w: i32, h: i32) -> Vec<u8> {
    let mut pixels = vec![0u8; w as usize * h as usize * 4];
    unsafe {
        g.read_pixels(
            0,
            0,
            w,
            h,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            gl::PixelPackData::Slice(Some(&mut pixels)),
        );
    }
    // OpenGL's origin is the bottom left. Keep the PNG strictly opaque.
    let mut top = Vec::with_capacity(w as usize * h as usize * 3);
    for row in pixels.rchunks_exact(w as usize * 4) {
        for rgb in row.chunks_exact(4) {
            top.extend_from_slice(&rgb[..3]);
        }
    }
    top
}
