//! Adjust the 3D target only. Text, sights and menus use the window size.

// Only the near model needs this pass. High resolves four shaded samples
// per pixel up to 1080p. A scaled world can instead keep the near model at
// screen resolution. Reuse native MSAA whenever a new layer would not help.
pub(super) fn hand_size(
    (w, h): (i32, i32),
    (rw, rh, samples): (i32, i32, i32),
    quality: usize,
    limit: i32,
) -> Option<(i32, i32)> {
    let pixels = i64::from(w) * i64::from(h);
    if quality == 2 && pixels <= 2_100_000 && w.max(h) <= limit / 2 {
        return Some((2 * w, 2 * h));
    }
    if samples > 1 && (rw >= w - 1 || quality == 2) {
        return None;
    }
    let scale = (2_400_000. / pixels as f32)
        .sqrt()
        .min(1.)
        .min(limit as f32 / w.max(h) as f32);
    let width = (scale * w as f32).round().max(1.) as i32;
    let height = (scale * h as f32).round().max(1.) as i32;
    (width >= rw && height >= rh && (width > rw || height > rh)).then_some((width, height))
}

#[derive(Default)]
pub(super) struct Budget {
    level: u8,
    frames: u32,
    elapsed: f32,
    gpu: f32,
    samples: u32,
    stable: f32,
}

impl Budget {
    pub(super) fn restart(&mut self) {
        *self = Self {
            level: self.level,
            ..Self::default()
        };
    }

    pub(super) fn scale(&self) -> f32 {
        // The first cut drops MSAA without reducing the size of the image.
        1. - 0.125 * self.level.saturating_sub(1) as f32
    }

    pub(super) fn samples(&self, quality: usize, max_samples: i32) -> i32 {
        match quality {
            0 => 1,
            2 => 4,
            _ if self.level > 0 => 1,
            _ => 2,
        }
        .min(max_samples)
        .max(1)
    }

    pub(super) fn update(&mut self, dt: f32, gpu: Option<f32>, msaa: bool) {
        if !(dt > 0. && dt <= 0.15) {
            return;
        }
        self.frames += 1;
        self.elapsed += dt;
        if let Some(t) = gpu {
            self.gpu += t;
            self.samples += 1;
        }
        let window = if cfg!(target_arch = "wasm32") {
            2.
        } else {
            0.65
        };
        if self.elapsed <= window {
            return;
        }
        let fps = self.frames as f32 / self.elapsed;
        let gpu = self.gpu / self.samples.max(1) as f32;
        let seconds = self.elapsed;
        let stable = self.stable;
        self.restart();

        if cfg!(target_arch = "wasm32") {
            // Keep the browser preview's existing two-second policy.
            if fps < 44. {
                self.level = (self.level + 1).clamp(2, 4);
            } else if fps > 57. {
                self.level = self.level.saturating_sub(1);
                if self.level == 1 {
                    self.level = 0;
                }
            }
            return;
        }

        // A slow display or an external cap can hold a fast GPU at 30 FPS.
        // Without a usable GPU timestamp, fall back to sustained frame time.
        if fps < 52. && (gpu == 0. || gpu > 0.014) {
            let first = if msaa && fps >= 38. { 1 } else { 2 };
            self.level = (self.level + 1).clamp(first, 4);
        } else if self.level > 0 && fps > 57. && gpu < 0.0115 {
            // Leave headroom for the next, more expensive level. Do not
            // swing up and down whenever vsync briefly reaches 60 FPS.
            self.stable = stable + seconds;
            if self.stable >= 5. {
                self.level -= 1;
                if self.level == 1 && !msaa {
                    self.level = 0;
                }
                self.stable = 0.;
            }
        }
    }
}

// One query in flight. Never block this frame to find out how long the
// previous one took, and never include the wait for the display.
#[cfg(not(target_arch = "wasm32"))]
use super::{gl, Device, HasContext};

#[cfg(not(target_arch = "wasm32"))]
pub(super) struct Meter {
    g: Device,
    query: Option<gl::Query>,
    pending: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl Meter {
    pub(super) fn new(g: &Device) -> Self {
        Self {
            g: g.clone(),
            query: unsafe { g.create_query().ok() },
            pending: false,
        }
    }

    pub(super) fn begin(&self, budget: &Budget) -> bool {
        if self.pending || budget.frames % 4 != 0 {
            return false;
        }
        if let Some(q) = self.query {
            unsafe { self.g.begin_query(gl::TIME_ELAPSED, q) };
            return true;
        }
        false
    }

    pub(super) fn end(&mut self) {
        unsafe { self.g.end_query(gl::TIME_ELAPSED) };
        self.pending = true;
    }

    pub(super) fn poll(&mut self) -> Option<f32> {
        let q = self.query?;
        unsafe {
            if !self.pending
                || self
                    .g
                    .get_query_parameter_u32(q, gl::QUERY_RESULT_AVAILABLE)
                    == 0
            {
                return None;
            }
            self.pending = false;
            let ns = self.g.get_query_parameter_u32(q, gl::QUERY_RESULT);
            (ns > 0).then_some((ns as f32 * 1e-9).min(0.08))
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Meter {
    fn drop(&mut self) {
        if let Some(q) = self.query {
            unsafe { self.g.delete_query(q) };
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn hand_budget_preserves_near_detail_and_respects_device_limits() {
        let view = (1920, 1080);
        let full = (1920, 1080, 2);
        assert_eq!(hand_size(view, full, 2, 4096), Some((3840, 2160)));
        assert_eq!(hand_size(view, full, 2, 2048), None);
        assert_eq!(hand_size(view, full, 1, 4096), None);
        assert_eq!(hand_size((1280, 720), (1280, 720, 1), 0, 4096), None);
        assert_eq!(hand_size(view, (1920, 1080, 1), 1, 4096), None);
        assert_eq!(hand_size(view, (1280, 720, 1), 0, 4096), Some(view));
        assert_eq!(hand_size(view, (1200, 675, 1), 1, 4096), Some(view));
        assert_eq!(hand_size((3840, 2160), (3840, 2160, 4), 2, 8192), None);
        let (w, h) = hand_size((7680, 2160), (1260, 354, 1), 1, 2048).unwrap();
        assert!(w <= 2048 && h <= 2048 && w * h <= 2_405_000);
    }

    fn run(b: &mut Budget, fps: u32, ms: f32, seconds: u32) {
        for _ in 0..fps * seconds {
            b.update(1. / fps as f32, Some(ms * 0.001), true);
        }
    }

    #[test]
    fn ignore_one_hitch_and_a_cap_with_gpu_headroom() {
        let mut b = Budget::default();
        b.update(0.08, Some(0.06), true);
        run(&mut b, 60, 15., 1);
        run(&mut b, 30, 8., 6);
        assert_eq!(b.level, 0);
    }

    #[test]
    fn shed_msaa_first_and_recover_only_with_sustained_headroom() {
        let mut b = Budget::default();
        run(&mut b, 48, 19., 1);
        assert_eq!((b.scale(), b.samples(1, 4)), (1., 1));
        b.restart();
        run(&mut b, 60, 15., 10);
        run(&mut b, 60, 9., 4);
        assert_eq!(b.level, 1);
        run(&mut b, 60, 9., 3);
        assert_eq!(b.level, 0);
        assert_eq!(b.samples(1, 4), 2);
    }

    #[test]
    fn severe_pressure_is_bounded_and_manual_samples_are_fixed() {
        let mut b = Budget::default();
        run(&mut b, 24, 37., 1);
        assert_eq!(b.scale(), 0.875);
        run(&mut b, 24, 37., 6);
        assert_eq!(b.scale(), 0.625);
        assert_eq!(b.samples(0, 4), 1);
        assert_eq!(b.samples(2, 4), 4);
        assert_eq!(b.samples(2, 2), 2);
    }

    #[test]
    fn missing_timer_and_no_multisampling() {
        let mut b = Budget::default();
        for _ in 0..45 {
            b.update(1. / 45., None, false);
        }
        assert_eq!(b.scale(), 0.875);
        for _ in 0..420 {
            b.update(1. / 60., None, false);
        }
        assert_eq!(b.level, 0);
    }
}
