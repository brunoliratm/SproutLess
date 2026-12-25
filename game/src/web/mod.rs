//! Browser host for the same simulation, renderer, controls, audio and menus.
pub(crate) mod assets;
pub mod keyboard;

use crate::{app::App, audio::Sound, profile::Profile};
use glam::Vec2;
use keyboard::{MouseButton, Scancode};
use std::{rc::Rc, time::Duration};
use wasm_bindgen::prelude::*;
use web_sys::{Storage as LocalStorage, WebGl2RenderingContext};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn now_ms() -> f64;
    #[wasm_bindgen(js_namespace = Math, js_name = random)]
    fn random() -> f64;
}

/// A monotonic clock for the almanac's preview, independent of the FPS cap.
#[derive(Clone, Copy)]
pub struct Instant(f64);
impl Instant {
    pub fn now() -> Self {
        Self(now_ms())
    }
    pub fn saturating_duration_since(self, earlier: Self) -> Duration {
        Duration::from_secs_f64((self.0 - earlier.0).max(0.0) / 1000.)
    }
}
pub(crate) fn seed() -> u64 {
    (random() * ((1u64 << 53) as f64)) as u64
}

const PROFILE: &str = "sproutless-previa-v1";
pub struct Storage {
    local: Option<LocalStorage>,
    pub error: bool,
}
impl Storage {
    pub fn open(temporary: bool) -> (Profile, Self) {
        let local = web_sys::window().and_then(|w| w.local_storage().ok().flatten());
        let mut storage = Self {
            error: local.is_none() && !temporary,
            local: if temporary { None } else { local },
        };
        let mut profile = Profile::default();
        if let Some(saved) = &storage.local {
            let read = saved.get_item(PROFILE).map_err(|_| ()).and_then(|p| {
                p.map(|json| serde_json::from_str(&json).map_err(|_| ()))
                    .transpose()
            });
            match read {
                Ok(Some(data)) => profile = data,
                Ok(None) => {}
                // Never overwrite an unreadable or incompatible save.
                Err(()) => {
                    storage.error = true;
                    storage.local = None;
                }
            }
        }
        profile.validate();
        profile.settings.fullscreen = false;
        (profile, storage)
    }
    pub fn save(&mut self, profile: &Profile) {
        if let Some(local) = &self.local {
            self.error = serde_json::to_string(profile)
                .map_err(|_| ())
                .and_then(|s| local.set_item(PROFILE, &s).map_err(|_| ()))
                .is_err();
        }
    }
}

#[derive(Copy, Clone)]
pub(crate) enum Loading {
    Ready,
    Start(Option<usize>),
    Scene,
}

#[wasm_bindgen]
pub struct Sproutless {
    app: App,
}

#[wasm_bindgen]
impl Sproutless {
    #[wasm_bindgen(constructor)]
    pub fn new(context: WebGl2RenderingContext, sample_rate: u32) -> Result<Sproutless, JsValue> {
        std::panic::set_hook(Box::new(|panic| {
            web_sys::console::error_1(&panic.to_string().into());
        }));
        let gl = Rc::new(glow::Context::from_webgl2_context(context));
        let app = App::build(Sound::new_web(sample_rate), &gl, false)?;
        Ok(Self { app })
    }

    /// Defer match creation until the geometry needed by navigation is ready.
    /// Start the scene only after all the assets for that roster have arrived.
    pub fn required(&mut self) -> Vec<String> {
        // The active arena and roster stay loaded through respawns,
        // training target changes, waves and both legs of an escort.
        if matches!(self.app.loading, Loading::Ready) && self.app.game.is_some() {
            return Vec::new();
        }
        if let Loading::Start(training) = self.app.loading {
            if !assets::cover_ready() {
                return vec!["assets/cover.bin".into()];
            }
            self.app.prepare_match(training);
        }
        assets::required(&self.app)
    }

    pub fn supply(&mut self, path: &str, bytes: Vec<u8>) -> Result<(), JsValue> {
        assets::supply(path, bytes).map_err(JsValue::from)?;
        self.app.menu.book_assets_loaded();
        Ok(())
    }

    pub fn frame(&mut self, w: i32, h: i32, dt: f32) {
        if matches!(self.app.loading, Loading::Scene) {
            self.app.scene.start(self.app.game.as_ref().unwrap());
            self.app.loading = Loading::Ready;
        }
        self.app.frame(w, h, dt);
    }

    pub fn audio(&mut self, frames: u32) -> Vec<f32> {
        self.app.sound.render_web(frames)
    }

    pub fn key(&mut self, code: &str, down: bool, alt: bool, shift: bool) {
        if let Some(k) = Scancode::from_code(code) {
            self.app.key_event(k, down, alt, shift);
        }
    }

    pub fn motion(&mut self, x: f32, y: f32, dx: i32, dy: i32) {
        self.app.motion(Vec2::new(x, y), dx, dy);
    }

    pub fn clip_blocked(&mut self) {
        if let Some(preview) = &mut self.app.menu.mode_preview {
            preview.paused = true;
        }
    }
    pub fn button(&mut self, button: i16, down: bool, x: f32, y: f32, clicks: u8) {
        let b = match button {
            0 => MouseButton::Left,
            1 => MouseButton::Middle,
            2 => MouseButton::Right,
            _ => return,
        };
        if down {
            self.app.mouse_down(Vec2::new(x, y), b, clicks);
        } else {
            self.app.mouse_up(b);
        }
    }

    pub fn done(&self) -> bool {
        self.app.done
    }
    pub fn playing(&self) -> bool {
        self.app.playing() || matches!(self.app.loading, Loading::Start(_))
    }
    pub fn language(&self) -> u8 {
        use crate::lang::Language;
        match self.app.profile.settings.language {
            Language::Portuguese => 0,
            Language::English => 1,
            Language::Spanish => 2,
        }
    }
    pub fn fullscreen(&self) -> bool {
        self.app.profile.settings.fullscreen
    }
    pub fn screen_changed(&mut self, on: bool) {
        self.app.profile.settings.fullscreen = on;
    }
    pub fn blur(&mut self) {
        self.app.focus_lost();
    }
    pub fn save(&mut self) {
        self.app.save();
    }
}
