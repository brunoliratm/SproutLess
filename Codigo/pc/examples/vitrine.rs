//! The site needs a single animated character, without a match, map or audio.
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
#[path = "../src/gpu.rs"]
mod gpu;
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
#[path = "../src/scene/model.rs"]
mod model;

#[cfg(target_arch = "wasm32")]
mod viewer {
    use super::{gpu, model};
    use broto_cast::{surge_blend, FlexMotion, State};
    use glam::{Mat4, Vec3};
    use glow::{self as gl, HasContext};
    use std::{f32::consts::PI, rc::Rc};
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub struct Vitrine {
        gl: gpu::Device,
        shader: gpu::Shader,
        actor: Option<model::Asset>,
        flex: FlexMotion,
    }

    #[wasm_bindgen]
    impl Vitrine {
        #[wasm_bindgen(constructor)]
        pub fn new(context: web_sys::WebGl2RenderingContext) -> Result<Vitrine, JsValue> {
            let gl = Rc::new(glow::Context::from_webgl2_context(context));
            let shader = model::shader(&gl)?;
            model::studio(&shader);
            unsafe {
                gl.enable(gl::DEPTH_TEST);
                gl.disable(gl::CULL_FACE);
                gl.clear_color(0., 0., 0., 0.);
            }
            Ok(Self {
                gl,
                shader,
                actor: None,
                flex: FlexMotion::default(),
            })
        }

        pub fn select(&mut self, bytes: &[u8]) {
            self.actor = Some(model::Asset::take(&self.gl, broto_cast::unpack(bytes)));
            self.flex = FlexMotion::default();
        }

        // age is negative for the idle pose. Use the game's own surge curve
        // and mesh growth, including cloth and foliage under the moving rig.
        pub fn frame(&mut self, time: f32, dt: f32, age: f32, turn: f32) -> f32 {
            let Some(actor) = &self.actor else { return 0. };
            let model = &actor.model;
            let mut state = State::default();
            state.ranged = matches!(model.id.as_str(), "medico" | "cartografo");
            if age >= 0. {
                state.landing = (1. - age / 0.37).max(0.).powi(3);
                state.result = (age * 4.8).min(PI).sin().max(0.) * 0.62;
                state.surge = surge_blend(0.85 + 2.55 - age, 2.55);
            }
            let yaw = -0.29 - 0.50 * state.landing + (time * 0.86).sin() * 0.09 + turn;
            if model.flexible() {
                state.sway = Some(self.flex.step(time, dt, yaw, &state, 1.));
            }
            let fov = 32f32.to_radians();
            // Keep the camera steady through growth. The petals and kernels
            // extend beyond the rest-pose bounds, especially above the crown.
            let (height, center) = match model.id.as_str() {
                "medico" => (0.75, 0.49),
                "milho" | "orquidea" => (0.62, 0.50),
                "maracuja" | "cebola" | "lirio" => (0.62, 0.45),
                "abacaxi" | "pimenta" | "bambu" | "pitaya" | "coco" | "lavanda" => (0.66, 0.45),
                _ => (0.70, 0.44),
            };
            let scale = (height / model.size.y).min(0.76 / model.size.x);
            let eye = Vec3::new(0., 0.088, 1.) * (0.5 / (scale * (fov * 0.5).tan()));
            let vp = Mat4::from_translation(Vec3::Y * (1. - 2. * center))
                * Mat4::perspective_rh_gl(fov, 1., 0.035, 125.)
                * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
            let root = Mat4::from_rotation_y(yaw) * Mat4::from_translation(-model.center);
            self.shader.mat("vp", vp);
            self.shader.v3("eye", eye);
            unsafe { self.gl.clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT) }
            actor.draw(&self.shader, root, &model.pose(time, &state));
            state.surge
        }
    }
}

fn main() {}
