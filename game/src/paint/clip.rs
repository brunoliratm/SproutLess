//! Only the open mode drawer needs a decoder. The native clips are silent,
//! independently decodable JPEG frames, so a slow frame never builds a queue.
use super::*;
use zune_jpeg::{
    zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions},
    JpegDecoder,
};

const WIDTH: i32 = 768;
const HEIGHT: i32 = 432;
const BYTES: usize = (WIDTH * HEIGHT * 4) as usize;

fn frames(id: &str) -> Vec<&'static [u8]> {
    let bytes: &'static [u8] = match id {
        "defesa" => include_bytes!("../../assets/modos/defesa.mjpg"),
        "infinito" => include_bytes!("../../assets/modos/infinito.mjpg"),
        "escolta" => include_bytes!("../../assets/modos/escolta.mjpg"),
        "treino" => include_bytes!("../../assets/modos/treino.mjpg"),
        "equipes" => include_bytes!("../../assets/modos/equipes.mjpg"),
        "dominio" => include_bytes!("../../assets/modos/dominio.mjpg"),
        _ => return vec![],
    };
    // The encoder writes raw MJPEG with no metadata or nested thumbnails.
    let mut start = 0;
    bytes
        .windows(2)
        .enumerate()
        .filter_map(|(i, marker)| {
            if marker != [0xff, 0xd9] {
                return None;
            }
            let frame = &bytes[start..i + 2];
            start = i + 2;
            Some(frame)
        })
        .collect()
}

fn decode(frame: &[u8], pixels: &mut [u8]) -> bool {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut jpeg = JpegDecoder::new_with_options(ZCursor::new(frame), options);
    jpeg.decode_into(pixels).is_ok()
}

pub(super) struct Clip {
    id: &'static str,
    frames: Vec<&'static [u8]>,
    shown: Option<usize>,
    pixels: Vec<u8>,
    pub texture: Texture,
}

impl Clip {
    pub fn new(g: &Device) -> Self {
        Self {
            id: "",
            frames: vec![],
            shown: None,
            pixels: vec![0; BYTES],
            texture: Texture::new(g, WIDTH, HEIGHT, false, None),
        }
    }

    pub fn show(&mut self, g: &Device, id: &'static str, elapsed: f32) -> bool {
        if self.id != id {
            self.id = id;
            self.frames = frames(id);
            self.shown = None;
        }
        if self.frames.is_empty() {
            return false;
        }
        let index = (elapsed * 30.) as usize % self.frames.len();
        if self.shown != Some(index) {
            if !decode(self.frames[index], &mut self.pixels) {
                return false;
            }
            self.texture.bind(0);
            unsafe {
                g.tex_sub_image_2d(
                    gl::TEXTURE_2D,
                    0,
                    0,
                    0,
                    WIDTH,
                    HEIGHT,
                    gl::RGBA,
                    gl::UNSIGNED_BYTE,
                    gl::PixelUnpackData::Slice(Some(&self.pixels)),
                );
            }
            self.shown = Some(index);
        }
        true
    }
}

#[test]
fn every_mode_has_six_seconds_of_gameplay() {
    let mut pixels = vec![0; BYTES];
    for mode in &broto_sim::data().modes {
        let frames = frames(&mode.id);
        assert_eq!(frames.len(), 180, "{}", mode.id);
        let mut first = vec![];
        for (i, frame) in frames.iter().enumerate() {
            assert!(decode(frame, &mut pixels), "{} frame {i}", mode.id);
            if i == 0 {
                first.clone_from(&pixels);
            }
            if i == 90 {
                assert_ne!(pixels.as_slice(), first.as_slice(), "{}", mode.id);
            }
        }
    }
}
