//! A single perspective camera and a shared floor for the entire party.
use super::*;

const FOCAL: f32 = 820.;
const EYE: Vec3 = Vec3::new(0., 1.61, 5.6);
const FLOOR: f32 = 0.028;

fn position(area: Rect, eye: Vec3, forward: Vec3) -> (Vec3, f32) {
    // The UI gives us a desired foot position, including on letterboxed
    // screens. Intersect its camera ray with the ground, then size the actor
    // at that depth. Cast shadows use this exact same transform.
    let up = Vec3::X.cross(forward);
    let ray =
        forward + Vec3::X * ((area.cx() - 640.) / FOCAL) + up * ((360. - area.bottom()) / FOCAL);
    let depth = (FLOOR - eye.y) / ray.y;
    (eye + ray * depth, depth / FOCAL)
}

impl Scene {
    pub(super) fn rally(
        &mut self,
        plan: &Backdrop,
        view: Rect,
        dt: f32,
        sway: Vec2,
        reduced: bool,
    ) {
        let eye = EYE + Vec3::new(-0.20, -0.11, -0.78) * plan.pan;
        let forward = Vec3::new(0., -0.09, -1.).normalize();
        self.camera = Camera::from(
            eye,
            eye + forward,
            Vec3::Y,
            self.aspect(),
            (view.h * 0.5 / FOCAL).atan().to_degrees() * 2.,
        );
        let mut models = Vec::with_capacity(plan.figures.len());
        let mut shade = [[0.; 4]; 4];
        for (slot, item) in plan.figures.iter().enumerate() {
            self.require(item.id, item.skin);
            let area = item.area;
            let (foot, pixel) = position(area, eye, forward);
            let model = &self.cast[item.id][&item.skin].model;
            let size = (area.h / model.display_height).min(area.w / model.size.x);
            let yaw = (eye.x - foot.x).atan2(eye.z - foot.z)
                + item.yaw
                + (self.time * 0.80 + item.state.phase).sin() * 0.082
                + sway.x * 0.07;
            let center = model.center - Vec3::Y * (model.size.y * 0.5);
            let root = Mat4::from_scale_rotation_translation(
                Vec3::splat(size * pixel),
                Quat::from_rotation_y(yaw),
                foot,
            ) * Mat4::from_translation(-center);
            shade[slot] = [
                (area.cx() - view.x) / view.w,
                1. - (area.bottom() - view.y) / view.h,
                (size * model.size.x).min(area.h) * 0.63 / view.w,
                area.h * 0.075 / view.h,
            ];
            let pose = self.gallery_pose(item, slot, yaw, dt, reduced);
            models.push((item, root, pose));
        }
        let shadows = self.quality > 0 && !models.is_empty();
        if shadows {
            self.project_shadows(|light| {
                for (item, root, pose) in &models {
                    self.cast[item.id][&item.skin].draw_depth(
                        &self.depth,
                        "mvp",
                        light * *root,
                        pose,
                    );
                }
            });
        }
        self.world(shadows, None, &[]);
        // Resolve the sunset separately so the backdrop can be softer than
        // the party. Keep depth so terrain and plants can still occlude feet.
        self.menu_background(&shade, if self.quality > 0 { 2.15 } else { 0. }, 0.06);
        if models.is_empty() {
            return;
        }
        self.begin_figures();
        self.studio();
        self.solid.mat("vp", self.camera.vp);
        self.solid.v3("eye", eye);
        self.solid.v3("keyLight", Vec3::new(2.85, 2.22, 1.77));
        self.solid.v3("hemi", Vec3::new(0.87, 0.9, 1.25));
        for (item, root, pose) in models {
            self.cast[item.id][&item.skin].draw(&self.solid, root, &pose);
        }
        self.finish_world(0., 0., None, true);
    }
}
