mod actors;
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
mod bench;
mod budget;
mod husks;
mod lighting;
mod model;
mod rally;
use model::Asset;
mod sentry;
mod spectator;
mod tunnel;
mod visibility;
#[cfg(target_arch = "wasm32")]
use crate::web::assets as resources;
use crate::{
    gpu::{Device, Mesh, Quad, Shader, Target},
    paint::{around, Rect},
    profile::Settings,
};
use broto_cast::{Model, Pose, State};
use broto_sim::{Event, Game, Skin};
use broto_stage::{EffectView, Instance, Props, World};
#[cfg(not(target_arch = "wasm32"))]
mod resources {
    pub use broto_cast::{actor, weapon};
    pub use broto_stage::world;
}
use glam::{Mat4, Quat, Vec2, Vec3};
use glow::{self as gl, HasContext};
use std::{collections::HashMap, f32::consts::PI};

fn fit_hero(model: &mut Model, skin: Skin) {
    if skin == Skin::Original {
        return;
    }
    if Skin::costume(&model.id) == Some(skin) {
        model.apply_costume();
    } else {
        model.apply_skin(skin.id());
    }
}

const QUAD: &str = include_str!("shaders/quad.vert");

#[derive(Clone, Copy)]
pub struct Camera {
    pub eye: Vec3,
    pub vp: Mat4,
}
impl Camera {
    fn from(eye: Vec3, look: Vec3, up: Vec3, aspect: f32, fov: f32) -> Self {
        Self {
            eye,
            vp: Mat4::perspective_rh_gl(fov.to_radians(), aspect, 0.045, 280.)
                * Mat4::look_at_rh(eye, look, up),
        }
    }
    pub fn project(self, p: Vec3) -> (Vec2, f32) {
        let a = self.vp * p.extend(1.);
        let b = a.truncate().truncate() / a.w.abs().max(0.001);
        (Vec2::new(0.5 + 0.5 * b.x, 0.5 - 0.5 * b.y), a.w)
    }
}

fn scenery_time(time: f32, reduced: bool) -> f32 {
    if reduced {
        0.65
    } else {
        time
    }
}

struct Environment {
    id: String,
    world: World,
    meshes: Vec<visibility::LevelPart>,
    shadow: Target,
    ambient: crate::gpu::Texture,
    bounce: Option<crate::gpu::Texture>,
    light_mat: Mat4,
}
impl Environment {
    fn load(g: &Device, id: &str, shadow: &Shader) -> Self {
        let mut world = resources::world(id);
        let meshes: Vec<_> = world
            .meshes
            .iter_mut()
            .map(|mesh| {
                let m = visibility::LevelPart::upload(g, mesh);
                mesh.vertices = Vec::new();
                mesh.indices = Vec::new();
                m
            })
            .collect();
        let sun = world.sky.sun_dir.normalize();
        let (span, radius, resolution): (f32, f32, i32) = if id == "sala" {
            (11., 44., 1536)
        } else if id.starts_with("arena-longa-") {
            (90., 114., 4096)
        } else if id.starts_with("arena-") {
            (54., 74., 3072)
        } else {
            (42., 74., 2560)
        };
        #[cfg(target_arch = "wasm32")]
        let resolution = resolution.min(unsafe { g.get_parameter_i32(gl::MAX_TEXTURE_SIZE) });
        let light_mat = Mat4::orthographic_rh_gl(-span, span, -span, span, 1., radius * 2. + 12.)
            * Mat4::look_at_rh(sun * radius, Vec3::ZERO, Vec3::Y);
        let atlas = Target::new(g, resolution, resolution, 1, true);
        atlas.begin();
        unsafe {
            g.enable(gl::DEPTH_TEST);
            g.depth_mask(true);
            g.disable(gl::CULL_FACE);
            g.clear(gl::DEPTH_BUFFER_BIT);
            g.enable(gl::POLYGON_OFFSET_FILL);
            g.polygon_offset(1.3, 1.7);
        }
        shadow.bind();
        for (i, (mesh, m)) in meshes.iter().zip(world.poses(0.)).enumerate() {
            if world.is_static(i) {
                shadow.mat("mvp", light_mat * m);
                mesh.draw();
            }
        }
        unsafe { g.disable(gl::POLYGON_OFFSET_FILL) }
        atlas.end();
        Self {
            id: id.into(),
            world,
            meshes,
            shadow: atlas,
            ambient: lighting::volume(g, id),
            bounce: lighting::bounce(g, id),
            light_mat,
        }
    }
}

struct Effects {
    props: Props,
    meshes: Vec<Mesh>,
    batches: Vec<Vec<[f32; 24]>>,
}
impl Effects {
    fn new(g: &Device) -> Self {
        let mut props = Props::new();
        // The final instanced mesh is the unit triangle for the aim overlay.
        let vertex = |x, z| [x, 0., z, 0., 1., 0., 0.20, 0.20, 0.20, 0.89, 0.89, 0.89];
        props.meshes.push(broto_stage::Mesh {
            vertices: vec![vertex(0., 0.), vertex(1., 0.), vertex(0., 1.)],
            indices: vec![0, 1, 2],
        });
        let meshes: Vec<_> = props
            .meshes
            .iter_mut()
            .map(|m| {
                let gpu = Mesh::upload(g, &m.vertices, &m.indices, true);
                m.vertices = Vec::new();
                m.indices = Vec::new();
                gpu
            })
            .collect();
        let batches = vec![Vec::new(); meshes.len() * 2];
        Self {
            props,
            meshes,
            batches,
        }
    }
    fn draw(&mut self, g: &Device, program: &Shader, draw: Vec<Instance>) {
        for items in &mut self.batches {
            items.clear()
        }
        let n = self.meshes.len();
        for item in &draw {
            let mut data = [0.; 24];
            data[..16].copy_from_slice(&item.transform.to_cols_array());
            data[16..20].copy_from_slice(&item.color.extend(item.opacity).to_array());
            data[20..23].copy_from_slice(&item.emissive.to_array());
            // The unused fourth component travels with the instanced glow.
            // Particles may become translucent as they pass the camera.
            if item.is_particle() {
                data[23] = if item.tracer {
                    1.25
                } else if item.soft_edges() {
                    2.
                } else {
                    1.
                };
                // Negative tags identify the small release effects on another
                // actor. Keep the same instance layout and batch count.
                if item.emitter {
                    data[23] = -data[23];
                }
            }
            let blended = item.opacity < 0.999 || item.is_particle();
            self.batches[item.mesh + if blended { n } else { 0 }].push(data);
        }
        self.props.recycle(draw);
        program.int("instanced", 1);
        program.int("actor", 0);
        program.int("paint", 0);
        program.v3("tint", Vec3::ONE);
        program.v3("flash", Vec3::ZERO);
        unsafe {
            g.disable(gl::CULL_FACE);
            for (i, b) in self.batches.iter().enumerate() {
                if i == n {
                    g.enable(gl::BLEND);
                    g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                    g.depth_mask(false);
                }
                self.meshes[i % n].draw_many(b);
            }
            g.disable(gl::BLEND);
            g.depth_mask(true);
        }
        program.int("instanced", 0);
    }
}

// The simulation owns the impulse. Only its short visual release lives here.
#[derive(Clone, Copy, Default)]
struct DashView {
    elapsed: f32,
    gain: f32,
    direction: Vec2,
}
impl DashView {
    const DURATION: f32 = broto_sim::DASH_SECONDS + 0.085;

    fn update(&mut self, game: &Game, dt: f32, visible: bool) {
        let p = &game.player;
        if !visible || p.hp <= 0. || p.down > 0. || game.over.is_some() || game.result_left > 0. {
            *self = Self::default();
            return;
        }
        if self.elapsed > 0. {
            // Advance on the render clock between LAN snapshots.
            self.elapsed += dt;
        } else if p.dash > 0. {
            // A guest may first see a dash already in progress.
            self.elapsed = broto_sim::DASH_SECONDS - p.dash + dt.min(1. / 45.);
        } else {
            return;
        }
        if self.elapsed >= Self::DURATION {
            // A late packet must not replay an expired dash.
            self.elapsed = if p.dash > 0. { Self::DURATION } else { 0. };
            self.gain = 0.;
            return;
        }
        let ease = |x: f32| {
            let t = x.clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        self.gain = ease(self.elapsed / 0.042)
            * ease((Self::DURATION - self.elapsed) / (Self::DURATION - 0.085));
        let (sin, cos) = p.yaw.sin_cos();
        let v = p.dash_direction;
        self.direction = Vec2::new(v.x * cos + v.z * sin, v.x * sin - v.z * cos);
    }

    fn uniform(self) -> [f32; 4] {
        if self.gain == 0. {
            return [0.; 4];
        }
        [
            self.gain,
            self.elapsed / Self::DURATION,
            self.direction.x,
            self.direction.y,
        ]
    }
}

#[derive(Clone, Copy, Default)]
pub struct Motion {
    dash: DashView,
    bite: actors::BiteMotion,
    walk: actors::LocalStride,
    pub sway: Vec2,
    landing: f32,
    spin: f32,
    grounded: bool,
    velocity: f32,
    last_kick: f32,
    pluck: f32,
    lowered: f32,
    form: f32,
    glide: f32,
    chase: tunnel::Chase,
    ability: tunnel::AbilityChase,
    spectator: Option<spectator::Spectator>,
}
impl Motion {
    pub fn mouse(&mut self, x: f32, y: f32) {
        self.sway = (self.sway + Vec2::new(x, y) * 0.009).clamp(Vec2::splat(-1.), Vec2::ONE)
    }
    fn step(&mut self, g: &Game, dt: f32) {
        let p = &g.player;
        if p.down > 0. && g.result_left <= 0. && g.over.is_none() {
            *self = Self {
                spectator: Some(spectator::Spectator::follow(self.spectator, g, dt)),
                ..Self::default()
            };
            return;
        }
        self.spectator = None;
        let target = if p.alternate { 1. } else { 0. };
        self.form += (target - self.form).clamp(-dt * 3.8, dt * 3.8);
        let glide = if g.hero.id == "orquidea" && p.hp > 0. && p.down <= 0. {
            p.glide
        } else {
            0.
        };
        self.glide += (glide - self.glide).clamp(-dt * 6.5, dt * 7.5);
        self.chase.step(g, dt);
        self.ability.step(g, dt);
        self.sway *= (-dt * 8.).exp();
        self.landing = (self.landing - dt * 4.1).max(0.);
        if !self.grounded && p.grounded {
            self.landing = (-self.velocity / 8.).clamp(0., 1.);
        }
        self.grounded = p.grounded;
        self.velocity = p.vy;
        self.spin = (self.spin + dt * (p.spin * 19. + 2.)) % (PI * 2.);
        // A chord outlasts a muzzle flash. Ease from rest even on the first
        // rendered frame of a shot, including when the weapon is boosted.
        self.pluck = if p.kick > self.last_kick {
            1.
        } else {
            (self.pluck - dt / 0.285).max(0.)
        };
        self.last_kick = p.kick;
        // Open the lower part of the view for planting. Transform the
        // muzzle and the weapon together, in fractions of the viewport.
        let planting = g.mission.prep > 0.
            && p.next_shot <= 0.
            && p.reload <= 0.
            && p.skill <= 0.
            && !p.swing.active()
            && g.nearby_pot().is_some();
        let target = if planting { 1. - p.aim } else { 0. };
        self.lowered += (target - self.lowered) * (1. - (-dt * 16.).exp());
    }
}

pub struct Figure<'a> {
    pub id: &'a str,
    pub skin: Skin,
    pub area: Rect,
    pub yaw: f32,
    pub state: State,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PortraitForm {
    Base,
    Equipment,
    Gliding,
    Charging,
    Burst,
}

impl PortraitForm {
    pub(crate) fn suffix(self, surge: bool) -> &'static str {
        match (self, surge) {
            (Self::Base, false) => "",
            (Self::Base, true) => "-surto",
            (Self::Equipment, false) => "-forma",
            (Self::Equipment, true) => "-forma-surto",
            (Self::Gliding, false) => "-planando",
            (Self::Gliding, true) => "-planando-surto",
            (Self::Charging, false) => "-preparando",
            (Self::Charging, true) => "-preparando-surto",
            (Self::Burst, false) => "-estouro",
            (Self::Burst, true) => "-estouro-surto",
        }
    }

    pub(crate) fn current(game: &Game) -> (Self, bool) {
        let p = &game.player;
        if p.hp <= 0. || p.down > 0. {
            return (Self::Base, false);
        }
        let form = match game.hero.id.as_str() {
            "cacau" | "maquinista" if p.alternate => Self::Equipment,
            "orquidea" if p.glide > 0.5 => Self::Gliding,
            "milho" if p.pop_prepare > 0. => Self::Charging,
            "milho" if p.bonus_time > broto_sim::MILHO_AFTER - 0.24 => Self::Burst,
            _ => Self::Base,
        };
        (form, p.surge.active())
    }

    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    pub(crate) fn variants(id: &str) -> &'static [Self] {
        match id {
            "cacau" | "maquinista" => &[Self::Base, Self::Equipment],
            "orquidea" => &[Self::Base, Self::Gliding],
            "milho" => &[Self::Base, Self::Charging, Self::Burst],
            _ => &[Self::Base],
        }
    }

    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    fn state(self, surge: bool) -> State {
        State {
            form: f32::from(self == Self::Equipment),
            glide: f32::from(self == Self::Gliding),
            airborne: f32::from(self == Self::Gliding),
            pop_load: f32::from(self == Self::Charging),
            pop_burst: f32::from(self == Self::Burst),
            surge: f32::from(surge),
            ..Default::default()
        }
    }
}

pub struct Backdrop<'a> {
    pub map: &'a str,
    pub rail: Option<&'a str>,
    pub figures: Vec<Figure<'a>>,
    pub blur: f32,
    pub tint: f32,
    pub pan: f32,
}

pub struct Scene {
    g: Device,
    solid: Shader,
    grain: crate::gpu::Texture,
    prepass: Option<Shader>,
    depth: Shader,
    sky: Shader,
    post: Shader,
    quad: Quad,
    max_samples: i32,
    max_side: i32,
    target: Target,
    target_request: (i32, i32, i32),
    hand_layer: Option<Target>,
    hand_request: Option<(i32, i32, i32)>,
    hand_visible: bool,
    mobile_depth: Target,
    strides: HashMap<u64, actors::Stride>,
    local_flex: broto_cast::FlexMotion,
    gallery_motion: Vec<(String, broto_cast::FlexMotion)>,
    level: Option<Environment>,
    track: Option<Mesh>,
    cast: HashMap<String, HashMap<Skin, Asset>>,
    gun: Option<Asset>,
    sentry: sentry::Sentry,
    effects: Effects,
    flashes: Vec<lighting::Flash>,
    pub exposure: f32,
    pub motion: Motion,
    pub camera: Camera,
    pub muzzle: Vec2,
    pub reticle: Vec2,
    pub quality: usize,
    width: i32,
    height: i32,
    time: f32,
    budget: budget::Budget,
    frozen: Option<(f32, i32, i32, bool)>,
    #[cfg(not(target_arch = "wasm32"))]
    meter: budget::Meter,
}

impl Scene {
    pub fn new(g: &Device) -> Result<Self, String> {
        // Identical vertex math in both passes keeps edges and coplanar trim
        // at exactly the same depth. Shadow maps use a different transform.
        let solid = model::shader(g)?;
        let prepass = if cfg!(target_arch = "wasm32") {
            None
        } else {
            Some(Shader::new(
                g,
                model::VERTEX,
                "#version 330 core\nvoid main(){}",
            )?)
        };
        let depth = Shader::new(
            g,
            concat!(
                "#version 330 core\n",
                include_str!("shaders/foliage.glsl"),
                include_str!("shaders/shadow.vert")
            ),
            "#version 330 core\nvoid main(){}",
        )?;
        let sky = Shader::new(
            g,
            QUAD,
            concat!(
                "#version 330 core\n",
                include_str!("shaders/grain.glsl"),
                include_str!("shaders/sky.frag")
            ),
        )?;
        sky.bind();
        sky.int("grainAtlas", 5);
        let post = Shader::new(g, QUAD, include_str!("shaders/post.frag"))?;
        let max_samples = unsafe { g.get_parameter_i32(gl::MAX_SAMPLES) };
        let max_side = unsafe {
            g.get_parameter_i32(gl::MAX_TEXTURE_SIZE)
                .min(g.get_parameter_i32(gl::MAX_RENDERBUFFER_SIZE))
        };
        let quad = Quad::new(g);
        Ok(Self {
            g: g.clone(),
            solid,
            grain: model::grain(g),
            prepass,
            depth,
            sky,
            post,
            quad,
            max_samples,
            max_side,
            target: Target::new(g, 320, 180, 1, false),
            target_request: (320, 180, 1),
            hand_layer: None,
            hand_request: None,
            hand_visible: false,
            mobile_depth: Target::new(g, 1536, 1536, 1, true),
            strides: HashMap::new(),
            local_flex: Default::default(),
            gallery_motion: Vec::new(),
            level: None,
            track: None,
            cast: HashMap::new(),
            gun: None,
            sentry: sentry::Sentry::new(g),
            effects: Effects::new(g),
            flashes: Vec::with_capacity(6),
            exposure: 1.,
            motion: Motion::default(),
            camera: Camera {
                vp: Mat4::IDENTITY,
                eye: Vec3::ZERO,
            },
            muzzle: Vec2::ZERO,
            reticle: Vec2::splat(0.5),
            quality: 1,
            width: 320,
            height: 180,
            time: 0.,
            budget: budget::Budget::default(),
            frozen: None,
            #[cfg(not(target_arch = "wasm32"))]
            meter: budget::Meter::new(g),
        })
    }
    pub fn resume(&mut self) {
        // A new pause can arrive before the first unpaused frame.
        self.frozen = None;
    }
    pub fn start(&mut self, g: &Game) {
        self.resume();
        self.motion = Motion::default();
        self.flashes.clear();
        self.strides.clear();
        self.local_flex = Default::default();
        self.budget.restart();
        self.effects.props.reset();
        self.gun = None;
        // Team rosters are fixed. Keep the existing wave cache in solo
        // defence so returning enemies need no uploads during a fight.
        if cfg!(target_arch = "wasm32") || g.teams {
            self.cast.retain(|id, variants| {
                variants.retain(|skin, _| {
                    (id == &g.hero.id && *skin == g.config.skin)
                        || g.enemies
                            .iter()
                            .chain(&g.allies)
                            .any(|z| &z.kind == id && z.skin == *skin)
                });
                !variants.is_empty()
            });
        }
        self.gun = resources::weapon(&g.hero.id).map(|mut model| {
            fit_hero(&mut model, g.config.skin);
            Asset::take(&self.g, model)
        });
        self.level(&g.world.id);
        self.track = (g.mode == "escolta").then(|| {
            let track = broto_stage::track(&g.mission.cart, &g.config.map);
            Mesh::upload(&self.g, &track.vertices, &track.indices, false)
        });
        if matches!(
            g.hero.id.as_str(),
            "dioneia" | "orquidea" | "milho" | "mergulhador"
        ) {
            self.require(&g.hero.id, g.config.skin);
        }
        for z in g.enemies.iter().chain(&g.allies) {
            self.require(&z.kind, z.skin);
        }
    }
    fn require(&mut self, id: &str, skin: Skin) {
        if self
            .cast
            .get(id)
            .is_some_and(|variants| variants.contains_key(&skin))
        {
            return;
        }
        let mut model = resources::actor(id);
        fit_hero(&mut model, skin);
        self.cast
            .entry(id.into())
            .or_default()
            .insert(skin, Asset::take(&self.g, model));
    }
    fn level(&mut self, id: &str) {
        if self.level.as_ref().is_none_or(|s| s.id != id) {
            self.track = None;
            // Release the previous level before uploading the next one.
            self.level = None;
            self.level = Some(Environment::load(&self.g, id, &self.depth));
        }
    }
    pub fn resize(&mut self, w: i32, h: i32, quality: usize, dt: f32, in_match: bool) {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h, quality) != (self.width, self.height, self.quality) {
            self.frozen = None;
            self.hand_layer = None;
            self.hand_request = None;
        }
        self.width = w;
        self.height = h;
        if quality != self.quality {
            self.quality = quality;
            self.budget = budget::Budget::default();
        }
        if quality == 1 && in_match && dt > 0. {
            #[cfg(not(target_arch = "wasm32"))]
            let gpu = self.meter.poll();
            #[cfg(target_arch = "wasm32")]
            let gpu = None;
            self.budget.update(dt, gpu, self.max_samples > 1, (w, h));
        } else {
            self.budget.restart();
        }
        let size = self.budget.target_size(
            (w, h), quality, in_match, (self.max_side, self.max_samples),
        );
        if size != self.target_request {
            self.frozen = None;
            self.target_request = size;
            let (rw, rh, samples) = size;
            // Some WebGL drivers cannot allocate a multisampled UHD target.
            // Preserve resolution first and avoid retrying on every frame.
            if self.target.w as i64 * self.target.h as i64 > 3_700_000 {
                // Release the previous large attachments before allocating
                // the next set. Avoid holding two full UHD buffers at once.
                self.target = Target::new(&self.g, 1, 1, 1, false);
            }
            let mut target = Target::try_new(&self.g, rw, rh, samples, false);
            if target.is_none() && samples > 1 {
                target = Target::try_new(&self.g, rw, rh, 1, false);
            }
            self.target = target.unwrap_or_else(|| {
                Target::new(&self.g, (rw / 2).max(1), (rh / 2).max(1), 1, false)
            });
        }
    }
    fn aspect(&self) -> f32 {
        self.width as f32 / self.height as f32
    }
    fn prepare_hand(&mut self) {
        self.hand_visible = false;
        let size = self.gun.as_ref().and_then(|_| {
            budget::hand_size(
                (self.width, self.height),
                (self.target.w, self.target.h, self.target.samples),
                self.quality,
                (self.max_side, self.max_samples),
            )
        });
        if self.hand_request != size {
            // An unsupported optional layer falls back to the scene depth
            // buffer. Do not retry the same allocation on every frame.
            self.hand_request = size;
            self.hand_layer = None;
            self.hand_layer =
                size.and_then(|(w, h, msaa)| Target::try_new(&self.g, w, h, msaa, false));
        }
    }
    fn world(&mut self, moving: bool, game: Option<&Game>, bodies: &[actors::Body]) {
        let env = self.level.as_mut().unwrap();
        let poses = env.world.poses(self.time);
        for (mesh, &pose) in env.meshes.iter_mut().zip(&poses) {
            mesh.select(self.camera.vp * pose);
        }
        let env = self.level.as_ref().unwrap();
        let sky = env.world.sky;
        let night = game.map_or(0., Game::night);
        let cam = self.camera;
        let g = &self.g;
        self.target.begin();
        unsafe {
            g.depth_mask(true);
            g.disable(gl::BLEND);
            g.disable(gl::CULL_FACE);
            g.clear_color(0.0, 0.0, 0.0, 1.);
            g.clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
            g.enable(gl::DEPTH_TEST);
            g.depth_func(gl::LEQUAL)
        }
        let draw_level = |program: &Shader, depth_only| {
            for (i, (mesh, &pose)) in env.meshes.iter().zip(&poses).enumerate() {
                let ground = env.world.soil(i);
                if ground != 0 {
                    program.int("ground", ground.into());
                }
                mesh.draw_visible(program, pose, depth_only);
                if ground != 0 {
                    program.int("ground", 0);
                }
            }
            if let Some(rails) = &self.track {
                program.mat("model", Mat4::IDENTITY);
                rails.draw();
            }
        };
        // Reject hidden fragments before evaluating paint, lighting and
        // shadows. Keep LEQUAL and the original draw order for ties.
        if let Some(depth) = &self.prepass {
            depth.bind();
            depth.mat("vp", cam.vp);
            unsafe { g.color_mask(false, false, false, false) };
            self.near_depth(depth, bodies);
            // Only large, front-facing surfaces are worth drawing twice.
            // The colour pass still draws and writes depth for every face.
            unsafe {
                g.enable(gl::CULL_FACE);
                g.cull_face(gl::BACK);
            }
            draw_level(depth, true);
            unsafe {
                g.disable(gl::CULL_FACE);
                g.color_mask(true, true, true, true);
            }
        }
        let s = &self.solid;
        s.bind();
        s.mat("vp", cam.vp);
        s.v3("eye", cam.eye);
        // HUD coordinates run down from the top. OpenGL's fragment grid
        // runs up from the bottom, including on a scaled render target.
        s.v2("fxAim", Vec2::new(self.reticle.x, 1. - self.reticle.y));
        s.v3(
            "fxView",
            Vec3::new(
                self.target.w as f32,
                self.target.h as f32,
                cam.vp.row(1).truncate().length(),
            ),
        );
        self.light_scene(
            env,
            night,
            game.filter(|g| g.mode == "defesa").map(|g| g.core.pos),
        );
        s.v3("sun", sky.sun_dir);
        env.shadow.texture.bind(1);
        self.mobile_depth.texture.bind(2);
        s.int("mobile", moving as i32);
        s.mat("shadowMat", env.light_mat);
        s.float("shadowTexel", 1. / env.shadow.w as f32);
        s.int("shadows", 1);
        s.int("softShadows", (self.quality > 0) as i32);
        self.grain.bind(5);
        s.int("hand", 0);
        s.int("actor", 0);
        s.int("studio", 0);
        s.int("instanced", 0);
        s.int("paint", (self.quality > 0) as i32);
        s.v3("tint", Vec3::ONE);
        s.v3("flash", Vec3::ZERO);
        s.float("opacity", 1.);
        draw_level(s, false);
        // Only shade the sky where the opaque level left a clear depth.
        // Keep the depth buffer available for characters and translucent FX.
        unsafe {
            g.depth_mask(false);
            g.depth_func(gl::EQUAL);
        }
        self.sky.bind();
        self.sky.mat("invVP", cam.vp.inverse());
        self.sky.v3("zenith", sky.zenith);
        self.sky.v3("horizon", sky.horizon);
        self.sky.v3("solar", sky.solar);
        self.sky.v3("sun", sky.sun_dir);
        self.sky.v3("eye", cam.eye);
        let clouds = if self.quality == 0 {
            Vec3::ZERO
        } else {
            lighting::cloud_layer(&env.id, self.time)
        };
        self.sky.v3("clouds", clouds);
        self.sky.float("glow", sky.glow);
        self.sky.float("night", night);
        self.sky.float("exposure", self.exposure);
        self.quad.draw();
        unsafe {
            g.depth_func(gl::LEQUAL);
            g.depth_mask(true);
        }
        s.bind();
    }
    fn finish_world(&self, blur: f32, fade: f32, game: Option<&Game>, layer: bool) {
        self.target.end();
        self.present(blur, fade, game, layer);
    }
    fn present(&self, blur: f32, fade: f32, game: Option<&Game>, layer: bool) {
        let g = &self.g;
        unsafe {
            g.viewport(0, 0, self.width, self.height);
            g.disable(gl::DEPTH_TEST);
            g.disable(gl::CULL_FACE);
            if layer {
                g.enable(gl::BLEND);
                g.blend_func(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
            }
        }
        let p = &self.post;
        p.bind();
        self.target.texture.bind(0);
        p.int("image", 0);
        // A paused frame reuses the same two resolved textures. Menus,
        // spectator shots, scopes and third-person abilities have no hand.
        let hand = self
            .hand_layer
            .as_ref()
            .filter(|_| self.hand_visible && game.is_some());
        if let Some(t) = hand {
            t.texture.bind(1);
        }
        p.int("handImage", hand.is_some() as i32);
        p.int(
            "handPass",
            // Scaled buffers already interpolate neighbouring texels.
            // Reserve the four-tap filter for a native single sample.
            hand.map_or(0, |t| {
                if t.samples == 1 && t.w == self.width {
                    1
                } else {
                    2
                }
            }),
        );
        p.v2(
            "stepSize",
            Vec2::new(1. / self.width as f32, 1. / self.height as f32),
        );
        p.int("layer", layer as i32);
        p.float("blur", blur);
        p.float("fade", fade);
        let watching = game.is_some() && self.motion.spectator.is_some();
        p.float("saturation", if watching { 0.26 } else { 1.12 });
        let game = game.filter(|_| !watching);
        // Fade frost and impact as the result appears.
        let fx = game.map_or(1., transient_gain);
        p.float("impact", game.map_or(0., |g| g.player.hurt * 1.8 * fx));
        let dash = game.map_or([0.; 4], |_| self.motion.dash.uniform());
        p.list("dash", &[dash]);
        p.float(
            "frost",
            game.map_or(0., |g| {
                (g.player.conditions.ice_until - g.time)
                    .clamp(0., 1.)
                    .min(g.player.slow)
                    * fx
            }),
        );
        p.float(
            "shroud",
            if game.is_some_and(|g| g.hidden() && !g.buried()) {
                fx
            } else {
                0.
            },
        );
        self.quad.draw();
        unsafe {
            g.disable(gl::BLEND);
        }
    }
    fn gallery_pose(
        &mut self,
        item: &Figure,
        slot: usize,
        yaw: f32,
        dt: f32,
        reduced: bool,
    ) -> Pose {
        let t = self.time;
        let model = &self.cast[item.id][&item.skin].model;
        // Keep the same inertial response as gameplay, even when the
        // model is just turning on the character selection screen.
        if slot == self.gallery_motion.len() {
            self.gallery_motion.push(Default::default());
        }
        let mut state = item.state;
        let (id, flex) = &mut self.gallery_motion[slot];
        if id != item.id || dt < 0. {
            *id = item.id.to_owned();
            *flex = Default::default();
        }
        if model.flexible() {
            state.sway = Some(if reduced {
                Default::default()
            } else {
                flex.step(t, dt, yaw, &state, 1.)
            });
        }
        model.pose(t, &state)
    }

    fn studio(&self) {
        self.grain.bind(5);
        model::studio(&self.solid);
    }
    fn menu_background(&self, contacts: &[[f32; 4]; 4], blur: f32, tint: f32) {
        self.post.bind();
        self.post.list("contacts", contacts);
        self.finish_world(blur, tint, None, false);
        self.post.list("contacts", &[[0.; 4]; 4]);
    }
    fn begin_figures(&self) {
        self.target.begin();
        unsafe {
            self.g.enable(gl::DEPTH_TEST);
            self.g.disable(gl::CULL_FACE);
            self.g.clear_color(0., 0., 0., 0.);
            self.g.clear(gl::COLOR_BUFFER_BIT);
        }
    }
    pub fn menu(&mut self, plan: &Backdrop, t: f32, view: Rect, mouse: Vec2, reduced: bool) {
        self.frozen = None;
        self.hand_layer = None;
        self.hand_request = None;
        self.hand_visible = false;
        self.flashes.clear();
        let t = scenery_time(t, reduced);
        let sway = if reduced {
            Vec2::ZERO
        } else {
            ((mouse - Vec2::new(640., 360.)) / Vec2::new(640., 360.)).clamp(-Vec2::ONE, Vec2::ONE)
        };
        let dt = t - self.time;
        self.time = t;
        self.gallery_motion.truncate(plan.figures.len());
        #[cfg(target_arch = "wasm32")]
        {
            self.gun = None;
            self.cast
                .retain(|id, _| plan.figures.iter().any(|figure| figure.id == id));
        }
        self.level(plan.map);
        if plan.map == "sala" {
            self.rally(plan, view, dt, sway, reduced);
            return;
        }
        if let Some(id) = plan.rail {
            self.track.get_or_insert_with(|| {
                let cart = broto_sim::data().routes[id].preview_cart();
                let track = broto_stage::track(&cart, id);
                Mesh::upload(&self.g, &track.vertices, &track.indices, false)
            });
        } else {
            self.track = None;
        }
        let eye = Vec3::new(
            (t * 0.19).sin() * 0.27 + sway.x * 0.13,
            1.75 + (t * 0.48).sin() * 0.025,
            5.85,
        );
        let yaw = plan.pan + (t * 0.13).sin() * 0.045 + sway.x * 0.027;
        let dir = Vec3::new(yaw.sin(), 0.014 - sway.y * 0.021, -yaw.cos());
        if let Some(id) = plan.map.strip_prefix("defesa-") {
            let core = broto_sim::space::point(broto_sim::data().gardens[id].core);
            let radial = core.normalize();
            let eye = core + radial * 5.4 + Vec3::Y * 3.95;
            let dir = Quat::from_rotation_y(yaw) * -radial - Vec3::Y * 0.25;
            self.camera = Camera::from(eye, eye + dir, Vec3::Y, self.aspect(), 56.);
        } else if let Some(id) = plan.map.strip_prefix("arena-") {
            let data = broto_sim::data();
            let map = match id.strip_prefix("longa-") {
                Some(theme) => &data.escorts[theme],
                None => &data.arenas_by_team[id],
            };
            // Compose the central bend in the visible half, clear of roofs and
            // of the map grid on the left, even with the menu letterboxed.
            let long = id.starts_with("longa-");
            let focus = if long {
                (broto_sim::space::point(map.zones[0]) + broto_sim::space::point(map.zones[1]))
                    * 0.5
            } else {
                broto_sim::space::point(map.zones[1])
            };
            let depth = if long { 51. } else { 34. };
            let forward = Quat::from_rotation_y(yaw) * Vec3::new(0.45, -1.1, -0.66).normalize();
            let right = forward.cross(Vec3::Y).normalize();
            let up = right.cross(forward);
            let h = depth * (27.5_f32.to_radians()).tan();
            let target = focus - (right * (640. / view.h) + up * 0.12) * h;
            self.camera = Camera::from(
                target - forward * depth,
                target,
                Vec3::Y,
                self.aspect(),
                55.,
            );
        } else {
            self.camera = Camera::from(eye, eye + dir, Vec3::Y, self.aspect(), 57.);
        }
        self.world(false, None, &[]);
        let mut contacts = [[0.; 4]; 4];
        for (contact, item) in contacts.iter_mut().zip(&plan.figures) {
            let d = item.area;
            *contact = [
                (d.cx() - view.x) / view.w,
                1. - (d.cy() + d.h * 0.466 - view.y) / view.h,
                d.w * 0.49 / view.w,
                d.h * 0.086 / view.h,
            ];
        }
        self.menu_background(&contacts, plan.blur, plan.tint);
        if plan.figures.is_empty() {
            return;
        }
        for item in &plan.figures {
            self.require(item.id, item.skin);
        }
        self.begin_figures();
        self.studio();
        let fov = 32f32.to_radians();
        for (slot, item) in plan.figures.iter().enumerate() {
            let asset = &self.cast[item.id][&item.skin];
            let model = &asset.model;
            let area = item.area;
            let scale = (area.h / model.size.y).min(area.w / model.size.x);
            let radius = 0.5 * view.h / (scale * (fov * 0.5).tan());
            let eye = Vec3::new(0., 0.088, 1.) * radius;
            let offset = Vec3::new(
                (area.cx() - 640.) * 2. / view.w,
                (360. - area.cy()) * 2. / view.h,
                0.,
            );
            let vp = Mat4::from_translation(offset)
                * Mat4::perspective_rh_gl(fov, self.aspect(), 0.035, 125.)
                * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
            let yaw = item.yaw + (t * 0.86 + item.state.phase).sin() * 0.09 + sway.x * 0.105;
            let root = Mat4::from_rotation_y(yaw) * Mat4::from_translation(-model.center);
            let pose = self.gallery_pose(item, slot, yaw, dt, reduced);
            self.solid.mat("vp", vp);
            self.solid.v3("eye", eye);
            unsafe { self.g.clear(gl::DEPTH_BUFFER_BIT) }
            self.cast[item.id][&item.skin].draw(&self.solid, root, &pose);
        }
        self.finish_world(0., 0., None, true);
    }
    // All camera angles must use the same attack, stride and ability phases.
    fn player_state(&mut self, game: &Game, events: &[Event], steady: bool) -> State {
        let p = &game.player;
        if game.hero.id == "dioneia" && p.hp > 0. && p.down <= 0. {
            self.motion.bite.step(
                events,
                0,
                p.swing.active() && p.swing.elapsed < p.swing.impact,
                p.swing.phase() >= 1.,
                || game.bite_focus(),
            );
        } else {
            self.motion.bite = Default::default();
        }
        let a = &self.motion;
        let third = a.ability.blend();
        let aim = p.aim;
        let vigor = if steady { 0. } else { 1. };
        let force = p.impulse.reaction() * vigor * (1. - 0.8 * aim);
        let impulse = Vec3::new(
            force.x * p.yaw.cos() + force.z * p.yaw.sin(),
            0.,
            force.x * p.yaw.sin() - force.z * p.yaw.cos(),
        );
        let cable = game.cable_point();
        // Network snapshots can include several releases in a single frame.
        let shot_index = p.shot_index();
        let melee = broto_sim::melee(&game.hero.id).is_some();
        State {
            form: a.form,
            ability_pose: game.vanguard_action(0),
            shield_lift: actors::shield_lift(game, 0, true, steady),
            equipment_charge: p.gauge.heat.max(p.gauge.pressure as f32 * 0.5),
            detached_harpoon: game.hero.id == "mergulhador"
                && (cable.is_some() || self.spear_out(0, events)),
            impulse,
            pop_load: if p.pop_prepare > 0. {
                1. - p.pop_prepare / broto_sim::MILHO_PREPARE
            } else {
                0.
            },
            pop_burst: if game.hero.id == "milho" && p.bonus_time > 0. {
                (1. - (broto_sim::MILHO_AFTER - p.bonus_time) / 0.24).clamp(0., 1.) * vigor
            } else {
                0.
            },
            glide: a.glide,
            reduced_motion: steady,
            tow: (game.cable_remaining() / 0.10).min(1.) * third,
            tow_yaw: cable.map_or(0., |at| {
                let v = at - p.pos;
                let delta = v.x.atan2(-v.z) - p.yaw;
                delta.sin().atan2(delta.cos())
            }),
            surge: local_surge(game, steady),
            movement: p.move_amount * vigor,
            airborne: f32::from(!p.grounded),
            melee,
            shot_index,
            swing: p.swing.phase(),
            attack_side: if p.primary_side(melee) { 1. } else { -1. },
            draw: p.draw,
            gait: p.steps * PI,
            kick: p.kick * (0.28 + 0.72 * vigor),
            pluck: a.pluck * vigor,
            aim,
            sprint: p.sprint,
            skill: p.skill,
            reload: if p.reload > 0. {
                1. - p.reload / p.reload_time
            } else {
                0.
            },
            sway_x: a.sway.x * vigor,
            sway_y: a.sway.y * vigor,
            spin: a.spin,
            jump: (p.vy / 9.).clamp(-1., 1.) * vigor,
            landing: a.landing * vigor,
            ..State::default()
        }
    }

    pub fn game(
        &mut self,
        game: &Game,
        dt: f32,
        events: &[Event],
        settings: &Settings,
        paused: bool,
        preview: Option<&crate::preview::Forecast>,
    ) {
        // The solo world is stationary behind pause and result screens.
        // Reuse the resolved colour texture, never a live LAN frame.
        let frozen = (cfg!(not(target_arch = "wasm32"))
            && paused
            && game.partner_id().is_none()
            && events.is_empty()
            && preview.is_none())
        .then(|| {
            (
                game.scene_time(),
                settings.fov,
                settings.brightness,
                settings.reduced,
            )
        });
        if frozen.is_some() && self.frozen == frozen {
            self.present(4.6, 0., Some(game), false);
            return;
        }
        self.frozen = frozen;
        self.prepare_hand();
        let p = &game.player;
        let steady = settings.reduced;
        // Use the same clock for the sky, decorative meshes and their shadows.
        // Gameplay and character actions still use the live simulation.
        self.time = scenery_time(game.scene_time(), steady);
        let dt = if paused { 0. } else { dt };
        self.motion.step(game, dt);
        self.motion.dash.update(game, dt, !steady && !paused);
        let state = self.player_state(game, events, steady);
        let a = &self.motion;
        let third = a.ability.blend();
        let vigor = if steady { 0. } else { 1. };
        let lens_motion = vigor * (1. - third);
        let scope = matches!(game.hero.id.as_str(), "bambu" | "mergulhador" | "arqueiro");
        let aim = p.aim;
        let phase = p.steps * PI;
        let bob =
            p.move_amount * (1. - 0.89 * aim) * lens_motion * if p.grounded { 1. } else { 0. };
        // Rotation about the exact aiming ray and a tiny change in lens
        // angle leave the reticle and the simulated shot direction fixed.
        let impact = transient_gain(game);
        let shock = if game.hard_wave() && !steady && !paused {
            lighting::tremor(self.time - game.mission.started_at) * (1. - 0.86 * aim) * impact
        } else {
            0.
        };
        let impulse = state.impulse;
        let skid = p.conditions.slip(game.time) * lens_motion * (1. - 0.82 * aim);
        let roll = -0.073 * skid + phase.sin() * 0.007 * bob - 0.016 * impulse.x * (1. - third)
            + lens_motion * (self.time * 41.).sin() * p.hurt * 0.017 * impact
            + 0.0075 * shock * (1. - third);
        let height = (phase * 2.).cos() * 0.019 * bob
            - 0.063 * lens_motion * (a.landing * PI).sin()
            - 0.31 * skid;
        let eye = game.eye() + Vec3::Y * height;
        let fov = settings.fov as f32 * (1. - aim * (1. - third) * if scope { 0.66 } else { 0.25 })
            + lens_motion * (p.sprint * 4.5 + a.dash.gain * 5. * (1. - 0.8 * aim))
            + (0.31 * shock + 1.85 * impulse.z) * (1. - third);
        // The shoulder view converges on the aiming ray. The HUD projects
        // the actual hit point while the weapon animation remains independent.
        let watching = a.spectator.is_some();
        let (eye, direction, up, fov) = if let Some(view) = a.spectator {
            let (eye, direction) = view.view();
            (eye, direction, Vec3::Y, settings.fov as f32)
        } else {
            let (eye, direction) = if third > 0. {
                a.ability.view(game, eye)
            } else {
                a.chase.view(game, eye, fov)
            };
            let up = Quat::from_axis_angle(direction, roll * (1. - a.chase.blend())) * Vec3::Y;
            (eye, direction, up, fov)
        };
        self.camera = Camera::from(eye, eye + direction, up, self.aspect(), fov);
        self.reticle = if watching {
            Vec2::splat(-2.)
        } else if game.sentry_view() {
            // The bore converges on this sight. Changing depth must not move the HUD.
            Vec2::splat(0.5)
        } else if third > 0. || skid > 0. {
            let (uv, depth) = self.camera.project(game.ability_aim_point());
            if depth > 0.045 {
                uv
            } else {
                Vec2::splat(0.5)
            }
        } else {
            Vec2::splat(0.5)
        };
        let body_mix = a.ability.body_mix(game);
        let body_visible = a.ability.body_visible(game);
        let weapon = self
            .gun
            .as_ref()
            .map(|asset| asset.model.pose(game.scene_time(), &state));
        let tip = weapon.as_ref().map_or(Vec3::NEG_Z, |pose| pose.muzzle);
        let hand_proj =
            Mat4::from_translation(-Vec3::Y * (0.32 * a.lowered + 1.1 * body_mix + 0.17 * skid))
                * Mat4::from_rotation_z(-0.14 * skid)
                * weapon_view(self.aspect(), &state, &game.hero.id);
        if let Some(at) = weapon.as_ref().and_then(|w| w.shield_socket) {
            // FPS geometry is drawn with its own projection. Recover its
            // screen ray in the arena before drawing the physical field.
            let ndc = hand_proj.project_point3(at);
            let ray = self.camera.vp.inverse().project_point3(ndc.with_z(0.9)) - self.camera.eye;
            self.effects.props.set_shield_emitter(0, self.camera.eye + ray.normalize_or_zero() * at.length());
        }
        let muzzle = hand_proj.project_point3(tip);
        self.muzzle = Vec2::new((1. + muzzle.x) * 0.5, (1. - muzzle.y) * 0.5);
        let mut start = self
            .camera
            .vp
            .inverse()
            .project_point3(Vec3::new(muzzle.x, muzzle.y, 0.9));
        // Only resolve the foreground blades if at least one tip can
        // enter the view. The third-person pose still drives the muzzle.
        let husk_drop = husks::drop(p.pitch, aim, a.lowered, body_mix);
        let show_husks = game.hero.id == "milho" && husk_drop < 0.67;
        let actor = if body_mix > 0.10 || show_husks {
            Some(self.local_body(game, &state, dt, steady, body_mix <= 0.10))
        } else {
            self.motion.walk = Default::default();
            None
        };
        let local = actor.as_ref().filter(|_| body_mix > 0.10);
        if let Some(body) = local {
            start = body.muzzle;
            if body_visible {
                if let Some(at) = body.pose.shield_socket {
                    self.effects.props.set_shield_emitter(0, body.transform.transform_point3(at));
                }
            }
        }
        let bodies = self.poses(game, dt, steady, events);
        let view = EffectView {
            first_person: !body_visible && !watching,
            low_detail: self.quality == 0,
            reduced_motion: steady,
        };
        let mut props = self
            .effects
            .props
            .frame_in_view(game, dt, events, start, view);
        if let Some(preview) = preview {
            preview.geometry(game, steady, self.effects.meshes.len() - 1, &mut props);
        }
        let hand_to_world = Mat4::look_at_rh(eye, eye + direction, up).inverse()
            * Mat4::from_scale(Vec3::splat(0.45));
        self.pulses(
            game,
            events,
            dt,
            steady,
            local.map_or_else(|| hand_to_world.transform_point3(tip), |body| body.muzzle),
        );
        #[cfg(not(target_arch = "wasm32"))]
        let timing = self.quality == 1 && !paused && self.meter.begin(&self.budget);
        self.characters(game, &bodies, local.filter(|_| body_visible), steady);
        if self.in_tunnel_view() {
            self.diving(game, state.surge);
        }
        self.effects.draw(&self.g, &self.solid, props);
        if let Some((asset, pose)) = self
            .gun
            .as_ref()
            .zip(weapon.as_ref())
            .filter(|_| p.down <= 0. && !body_visible && !(scope && aim > 0.77 && third == 0.))
        {
            if let Some(t) = &self.hand_layer {
                self.target.end();
                t.begin();
                self.hand_visible = true;
                unsafe {
                    self.g.clear_color(0., 0., 0., 0.);
                    self.g.clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
                }
            } else {
                unsafe { self.g.clear(gl::DEPTH_BUFFER_BIT) }
            }
            self.solid.int("actor", 1);
            self.solid.int("hand", 1);
            // Instanced effects disable pigment. Restore it for the local
            // weapon and husks, which occupy the largest area in view.
            self.solid.int("paint", 1);
            self.solid.mat("handToWorld", hand_to_world);
            if let Some(plant) = actor.as_ref().filter(|_| show_husks) {
                self.husks(game.config.skin, &plant.pose, &state, husk_drop);
                unsafe { self.g.clear(gl::DEPTH_BUFFER_BIT) }
            }
            // Overlapping leaves and fittings cover many of the same
            // pixels. Use this frame's exact pose and projection twice.
            if let Some(depth) = &self.prepass {
                depth.bind();
                depth.mat("vp", hand_proj);
                unsafe { self.g.color_mask(false, false, false, false) }
                asset.draw_depth(depth, "model", Mat4::IDENTITY, pose);
                unsafe { self.g.color_mask(true, true, true, true) }
                self.solid.bind();
            }
            self.solid.mat("vp", hand_proj);
            asset.draw_palette(
                &self.solid,
                Mat4::IDENTITY,
                pose,
                Vec3::ONE,
                Vec3::new(0.052, 0.026, 0.0) * vigor * p.kick.powi(4),
            );
        }
        if let Some(t) = self.hand_layer.as_ref().filter(|_| self.hand_visible) {
            t.end();
        } else {
            self.target.end();
        }
        self.present(if paused { 4.6 } else { 0. }, 0., Some(game), false);
        #[cfg(not(target_arch = "wasm32"))]
        if timing {
            self.meter.end();
        }
    }
}

impl<'a> Figure<'a> {
    pub fn at(id: &'a str, x: f32, y: f32, w: f32, h: f32, yaw: f32) -> Self {
        Self {
            id,
            skin: Skin::Original,
            area: around(x, y, w, h),
            yaw,
            state: State::default(),
        }
    }
}

#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
impl Scene {
    pub(crate) fn render_size(&self) -> (i32, i32, i32) {
        (self.target.w, self.target.h, self.target.samples)
    }

    pub fn still(&mut self, id: &str, eye: Vec3, target: Vec3, fov: f32) {
        self.flashes.clear();
        self.level(id);
        self.time = 1.7;
        self.camera = Camera::from(eye, target, Vec3::Y, self.aspect(), fov);
        self.world(false, None, &[]);
        self.finish_world(0., 0., None, false);
    }
    pub fn cast_still(&mut self, game: &Game, eye: Vec3, target: Vec3) {
        self.action_view(game, eye, target, 54., 0.);
    }
    pub fn costume_height(&mut self, id: &str, skin: Skin) -> f32 {
        self.require(id, skin);
        self.cast[id][&skin].model.display_height
    }
    pub fn actor_height(&self, id: &str) -> f32 {
        self.cast[id].values().next().unwrap().model.size.y
    }
    pub fn reset_action(&mut self) {
        self.strides.clear();
        self.motion.walk = Default::default();
        self.local_flex = Default::default();
        self.flashes.clear();
        self.effects.props.reset();
    }
    pub fn action_view(&mut self, game: &Game, eye: Vec3, target: Vec3, fov: f32, dt: f32) {
        self.action_camera(game, eye, target, fov, dt, false)
    }
    pub fn action_camera(
        &mut self,
        game: &Game,
        eye: Vec3,
        target: Vec3,
        fov: f32,
        dt: f32,
        show_player: bool,
    ) {
        self.level(&game.world.id);
        self.time = game.scene_time();
        self.camera = Camera::from(eye, target, Vec3::Y, self.aspect(), fov);
        let bodies = self.poses(game, dt, false, &game.events);
        let local = (show_player && !game.buried()).then(|| {
            self.require(&game.hero.id, game.config.skin);
            self.motion.step(game, dt);
            let mut state = self.player_state(game, &game.events, false);
            // The world rig uses a single preparation channel. The first
            // person rig has separate channels for the bow and melee.
            state.windup = if state.melee && state.swing < 1. {
                state.swing
            } else {
                state.draw
            };
            self.local_body(game, &state, dt, false, false)
        });
        if let Some(body) = local.as_ref() {
            if let Some(at) = body.pose.shield_socket {
                self.effects.props.set_shield_emitter(0, body.transform.transform_point3(at));
            }
        }
        let muzzle = local.as_ref().map_or_else(|| game.eye(), |b| b.muzzle);
        let props = self
            .effects
            .props
            .frame(game, dt, &game.events, muzzle, false);
        self.pulses(game, &game.events, dt, false, muzzle);
        self.characters(game, &bodies, local.as_ref(), false);
        // This camera has no reticle. The next world pass resets fxAim.
        self.solid.v2("fxAim", Vec2::splat(-2.));
        self.effects.draw(&self.g, &self.solid, props);
        self.finish_world(0., 0., None, false);
    }
}
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
impl Scene {
    pub fn seed_portrait(&mut self, game: &Game, path: &str) {
        let n = 320;
        let plant = &game.defenses[0];
        let (height, radius) = match plant.kind {
            broto_sim::DefenseKind::Thorn => (0.68, 3.24),
            broto_sim::DefenseKind::Pepper => (0.71, 3.15),
            broto_sim::DefenseKind::Bamboo => (0.79, 3.50),
            broto_sim::DefenseKind::Mint => (0.63, 2.95),
            _ => (0.9, 3.88),
        };
        self.resize(n, n, 2, 0., false);
        let focus = plant.pos + Vec3::Y * height;
        let facing = plant
            .turret
            .as_ref()
            .map_or(plant.yaw, |turret| turret.angle);
        let eye = focus + Quat::from_rotation_y(facing - 0.20) * Vec3::new(0., 0.15, 1.) * radius;
        let camera = Camera::from(eye, focus, Vec3::Y, 1., 32.);
        self.target.begin();
        unsafe {
            self.g.enable(gl::DEPTH_TEST);
            self.g.disable(gl::CULL_FACE);
            self.g.clear_color(0., 0., 0., 0.);
            self.g.clear(gl::DEPTH_BUFFER_BIT | gl::COLOR_BUFFER_BIT);
        }
        self.studio();
        self.solid.mat("vp", camera.vp);
        self.solid.v3("eye", eye);
        self.sentry.draw(&self.solid, game, None);
        self.target.end();
        self.save_portrait(path, n, n);
    }
    fn expressions(&mut self, id: &str, path: &str, n: i32) {
        let w = 5 * n;
        self.require(id, Skin::Original);
        self.resize(w, n, 2, 0., false);
        self.target.begin();
        unsafe {
            self.g.enable(gl::DEPTH_TEST);
            self.g.disable(gl::CULL_FACE);
            self.g.disable(gl::BLEND);
            self.g.clear_color(0., 0., 0., 0.);
            self.g.clear(gl::DEPTH_BUFFER_BIT | gl::COLOR_BUFFER_BIT);
        }
        self.studio();
        let asset = &self.cast[id][&Skin::Original];
        for i in 0..5 {
            let state = State {
                // Hold the same gaze without raising a bow across the face.
                aim: f32::from(i == 1),
                hurt: if i == 2 { 0.85 } else { 0. },
                result: f32::from(i == 3) - f32::from(i == 4),
                ..State::default()
            };
            let pose = asset.model.pose(0.7, &state);
            let (center, span) = asset.model.eye_line(&pose);
            let (drop, distance) = if broto_sim::data().zombies.iter().any(|z| z.id == id) {
                (span * 0.48, span * 5.7)
            } else if id == "dioneia" {
                (0.48, 3.24)
            } else {
                (span * 0.24, (span * 6.98).max(1.48))
            };
            let focus = center - Vec3::Y * drop;
            let eye = focus + Vec3::new(0.09, 0.06, 1.) * distance;
            let camera = Camera::from(eye, focus, Vec3::Y, 1., 32.);
            unsafe { self.g.viewport(i * n, 0, n, n) }
            self.solid.mat("vp", camera.vp);
            self.solid.v3("eye", eye);
            asset.draw(&self.solid, Mat4::IDENTITY, &pose);
        }
        self.target.end();
        self.save_portrait(path, w, n);
    }
    pub fn portrait(&mut self, id: &str, zombie: bool, path: &str, view: crate::gallery::Portrait) {
        use crate::gallery::Portrait;
        // A full-width inspection panel has three 512px columns on a
        // high-density screen. Keep the same 4x multisampling for exports.
        let n = match view {
            Portrait::Active(_, _, _, size) => size,
            Portrait::Turntable(..) => 768,
            Portrait::Icon => 384,
            _ => 640,
        };
        let angles: &[f32] = match view {
            Portrait::Turntable(_, ref yaw) => std::slice::from_ref(yaw),
            Portrait::Expressions => return self.expressions(id, path, n),
            Portrait::Forms => &[-0.47, -0.47, -0.47],
            Portrait::Surge => &[-0.45, -0.45, 1.31, -2.61],
            Portrait::Combat => &[-0.10, 0.73, -0.58, 0.95, -0.30],
            Portrait::Angles => &[-0.05, -0.98, 1.54],
            Portrait::Icon | Portrait::Active(..) if zombie => &[-0.245],
            Portrait::Icon | Portrait::Active(..) => &[0.14],
        };
        let w = n * angles.len() as i32;
        let width = 720. * angles.len() as f32;
        self.resize(w, n, 2, 0., false);
        let figures = angles
            .iter()
            .enumerate()
            .map(|(i, &yaw)| {
                let mut figure = Figure::at(
                    id,
                    640. - width * 0.5 + 720. * (i as f32 + 0.5),
                    if id == "medico" { 420. } else { 360. },
                    575.,
                    if id == "coco" { 530. } else { 554. },
                    yaw,
                );
                if let Portrait::Active(form, surge, skin, _) = view {
                    figure.skin = skin;
                    figure.state = form.state(surge);
                } else if let Portrait::Turntable(skin, _) = view {
                    // A constant framing across angles prevents zoom pulses.
                    figure.skin = skin;
                    let (cy, height) = if id == "dioneia" {
                        // Include the fossil crest even when the spikes face the lens.
                        (389., 445.)
                    } else {
                        (figure.area.cy(), 480.)
                    };
                    figure.area = around(figure.area.cx(), cy, 504., height);
                } else if view == Portrait::Combat {
                    let cy = if id == "medico" { 413. } else { 362. };
                    figure.area = around(figure.area.cx(), cy, 465., 475.);
                    figure.state.movement = f32::from(i == 1);
                    figure.state.running = figure.state.movement;
                    figure.state.windup = f32::from(i == 2);
                    figure.state.attack = f32::from(i == 3);
                    figure.state.hurt = f32::from(i == 4) * 0.8;
                    figure.state.attack_side = 1.;
                    figure.state.ranged = broto_sim::data()
                        .zombies
                        .iter()
                        .find(|z| z.id == id)
                        .is_some_and(|z| z.shot.is_some());
                } else if view == Portrait::Surge {
                    figure.state.surge = f32::from(i > 0);
                    let height = if matches!(id, "bambu" | "milho") {
                        474.
                    } else {
                        510.
                    };
                    figure.area = around(figure.area.cx(), 376., 507., height);
                } else if view == Portrait::Forms {
                    figure.state.form = if matches!(id, "cacau" | "maquinista") {
                        i as f32 * 0.5
                    } else {
                        i as f32
                    };
                    if id == "dioneia" {
                        figure.state.windup = f32::from(i == 1);
                        figure.state.attack = f32::from(i == 2);
                    }
                    figure.area = around(figure.area.cx(), 388., 482., 468.);
                }
                if matches!(id, "medico" | "cartografo") {
                    figure.state.ranged = true;
                }
                figure
            })
            .collect();
        let mut plan = Backdrop {
            map: "vila",
            rail: None,
            figures,
            pan: 0.,
            blur: 0.,
            tint: 0.,
        };
        loop {
            self.menu(
                &plan,
                0.7,
                around(640., 360., width, 720.),
                Vec2::new(640., 360.),
                false,
            );
            let pixels = self.portrait_pixels(w, n);
            if !matches!(view, Portrait::Active(..))
                || portrait_has_margin(&pixels, n as usize, n as usize / 32)
            {
                Self::write_portrait(path, w, n, &pixels);
                break;
            }
            // Keep the original angle and magnification when the new parts
            // fit. Pull back only when the transformed silhouette needs room.
            let d = plan.figures[0].area;
            assert!(d.h > 180., "Silhueta fora do retrato: {path}");
            plan.figures[0].area = around(
                d.cx(),
                360. + (d.cy() - 360.) * 0.90,
                d.w * 0.90,
                d.h * 0.90,
            );
        }
    }
    fn save_portrait(&self, path: &str, w: i32, n: i32) {
        Self::write_portrait(path, w, n, &self.portrait_pixels(w, n));
    }
    fn portrait_pixels(&self, w: i32, n: i32) -> Vec<u8> {
        let mut px = vec![0; w as usize * n as usize * 4];
        unsafe {
            self.target.texture.bind(0);
            self.g.get_tex_image(
                gl::TEXTURE_2D,
                0,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                gl::PixelPackData::Slice(Some(&mut px)),
            );
        }
        px
    }
    fn write_portrait(path: &str, w: i32, n: i32, px: &[u8]) {
        let mut raw = Vec::with_capacity(px.len());
        assert!(
            px.chunks_exact(4).any(|p| p[3] > 0),
            "Retrato vazio: {path}"
        );
        for row in px.rchunks_exact(w as usize * 4) {
            for pix in row.chunks_exact(4) {
                let a = pix[3];
                for &x in &pix[..3] {
                    raw.push((x as u32 * 255 / a.max(1) as u32).min(255) as u8);
                }
                raw.push(a);
            }
        }
        let dest = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        let mut enc = png::Encoder::new(dest, w as u32, n as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&raw).unwrap();
    }
}

#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
fn portrait_has_margin(pixels: &[u8], side: usize, margin: usize) -> bool {
    pixels.chunks_exact(4).enumerate().all(|(i, pixel)| {
        pixel[3] == 0 || {
            let (x, y) = (i % side, i / side);
            x >= margin && x < side - margin && y >= margin && y < side - margin
        }
    })
}

fn surge_amount(id: &str, remaining: f32, reduced: bool) -> f32 {
    if remaining <= 0. {
        0.
    } else if reduced {
        1.
    } else {
        broto_cast::surge_blend(remaining, broto_sim::surge(id).seconds)
    }
}

fn local_surge(g: &Game, reduced: bool) -> f32 {
    // Camouflage hides the hero from opponents, not their own claws.
    // The tunnel camera handles the local body's visibility separately.
    let p = &g.player;
    if p.hp > 0. && p.down <= 0. {
        surge_amount(&g.hero.id, p.surge.remaining, reduced)
    } else {
        0.
    }
}

fn transient_gain(g: &Game) -> f32 {
    if g.result_left > 0. || g.over.is_some() {
        (1. - (broto_sim::RESULT_TIME - g.result_left) / 0.32).max(0.)
    } else {
        1.
    }
}

fn weapon_view(aspect: f32, s: &State, id: &str) -> Mat4 {
    // Keep the gameplay ray on the reticle while the physical weapon sits
    // below the sight line. Translate in clip space so every depth follows.
    let guitar = id == "roqueiro";
    let side = broto_cast::weapon_side(id);
    // The swing and strum already carry their own recoil. An extra camera
    // kick here would pop the entire arm down on the impact frame.
    let kick = if guitar || matches!(id, "ferreiro" | "pitaya") {
        0.
    } else {
        s.kick
    };
    let aim = if s.melee || guitar {
        0.
    } else {
        s.aim * s.aim * (3. - 2. * s.aim)
    };
    let scale = (aspect * 0.75).min(1.);
    // A cast starts at 1 and decays to zero. Translating by that timer
    // snapped the whole arm down at the very start of an otherwise smooth
    // gesture. Let the rig lead, and yield to aiming or reduced motion.
    let pulse = s.skill.clamp(0., 1.);
    let lift = if s.reduced_motion {
        0.
    } else {
        let hold = s.aim.max(s.draw).max(s.shield_lift).max(s.kick).clamp(0., 1.);
        let arc = 4. * pulse * (1. - pulse);
        0.45 * arc * arc * (1. - hold)
    };
    let shift = Vec3::new(
        (side * (0.16 + 0.10 * lift + 0.02 * kick) - 0.062 * s.impulse.x) * scale / aspect,
        (-0.112
            - 0.393 * aim
            - if guitar {
                0.
            } else {
                0.118 * kick + 0.108 * lift
            }
            - 0.052 * s.impulse.length())
            * scale
            - 0.85 * (1. - scale),
        0.,
    );
    Mat4::from_translation(shift)
        * Mat4::from_scale(Vec3::new(scale, scale, 1.))
        * Mat4::perspective_rh_gl(76f32.to_radians(), aspect, 0.012, 5.)
        * Mat4::from_translation(Vec3::new(side * 0.055, -0.036, -0.05) * (1. - aim))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reduced_motion_holds_the_scenery_clock() {
        assert_eq!(scenery_time(0., true), scenery_time(85., true));
        assert_eq!(scenery_time(85., false), 85.);
    }

    #[test]
    fn cast_projection_has_no_first_frame_snap_or_camera_shift_when_aiming() {
        for id in ["abacaxi", "arqueiro", "medico", "roqueiro", "vitoria"] {
            let mut s = State::default();
            let rest = weapon_view(16. / 9., &s, id);
            s.skill = 1.;
            assert_eq!(weapon_view(16. / 9., &s, id), rest);
            s.skill = 0.5;
            s.reduced_motion = true;
            assert_eq!(weapon_view(16. / 9., &s, id), rest);
            s.reduced_motion = false;
            s.aim = 1.;
            let aimed = weapon_view(16. / 9., &s, id);
            s.skill = 0.;
            assert_eq!(weapon_view(16. / 9., &s, id), aimed);
        }
    }

    #[test]
    fn dash_camera_uses_accepted_motion_and_finishes_in_real_time() {
        assert!(!Settings::default().reduced);
        for fps in [30, 60, 144] {
            let mut g = Game::new(
                broto_sim::Config {
                    mode: "treino".into(),
                    ..Default::default()
                },
                33,
            );
            g.player.yaw = 1.39;
            let dt = 1. / fps as f32;
            for (side, forward) in [(0., 1.), (1., 0.), (-1., 0.), (0., -1.)] {
                let mut view = DashView::default();
                let mut peak = 0_f32;
                g.player.dash_cd = 0.;
                for frame in 0..fps / 2 {
                    // The second press happens after release but during cooldown.
                    g.step(
                        dt,
                        &broto_sim::Input {
                            dash: frame == 0 || frame == fps / 3,
                            forward,
                            side,
                            ..Default::default()
                        },
                    );
                    view.update(&g, dt, true);
                    assert!((0. ..=1.).contains(&view.gain));
                    let t = (frame + 1) as f32 * dt;
                    if t <= 0.17 {
                        assert!(view.gain > 0.);
                        assert!(view.direction.abs_diff_eq(Vec2::new(side, forward), 0.001));
                    }
                    if t >= 0.30 {
                        assert_eq!(view.uniform(), [0.; 4]);
                    }
                    peak = peak.max(view.gain);
                }
                assert!(peak > 0.98);
            }
        }
    }

    #[test]
    fn dash_interpolates_between_snapshots_and_does_not_replay_a_stale_one() {
        let mut game = Game::new(broto_sim::Config::default(), 81);
        let mut view = DashView::default();
        let dt = 1. / 144.;
        for i in 0..23 {
            // Hold each authoritative value for multiple rendered frames.
            let tick = (i as f32 * dt * 45.).floor();
            game.player.dash = broto_sim::DASH_SECONDS - tick / 45.;
            let previous = view.elapsed;
            view.update(&game, dt, true);
            assert!(view.elapsed > previous);
            assert!((view.elapsed - previous - dt).abs() < 0.0001);
        }
        for _ in 0..50 {
            view.update(&game, dt, true);
        }
        assert_eq!(view.uniform(), [0.; 4]);
        game.player.dash = 0.;
        view.update(&game, dt, true);
        game.player.dash = broto_sim::DASH_SECONDS * 0.5;
        view.update(&game, dt, true);
        assert!(view.gain > 0.9);
    }

    #[test]
    fn dash_view_does_not_leak_from_previews_pauses_or_death() {
        let mut g = Game::new(Default::default(), 15);
        let mut v = DashView::default();
        let _ = g.dash_preview(1., 0.);
        v.update(&g, 0.02, true);
        assert_eq!(v.gain, 0.);
        g.player.dash = broto_sim::DASH_SECONDS / 2.;
        v.update(&g, 0.02, true);
        assert!(v.gain > 0.9);
        v.update(&g, 0., false);
        assert_eq!(v.uniform(), [0.; 4]);
        v.update(&g, 0.02, true);
        g.player.hp = 0.;
        v.update(&g, 0.02, true);
        assert_eq!(v.uniform(), [0.; 4]);
        g.player.hp = 50.;
        g.result_left = broto_sim::RESULT_TIME;
        v.update(&g, 0.02, true);
        assert_eq!(v.uniform(), [0.; 4]);
    }

    #[test]
    fn local_claws_stay_transformed_while_camouflaged() {
        let mut g = Game::new(
            broto_sim::Config {
                plant: "pitaya".into(),
                ..Default::default()
            },
            39,
        );
        g.player.bonus_time = 1.;
        g.player.surge.remaining = 3.5;
        assert!(g.hidden());
        assert_eq!(local_surge(&g, false), 1.);
        g.player.surge.remaining = 0.19;
        assert!((local_surge(&g, false) - 0.5).abs() < 0.001);
        assert_eq!(local_surge(&g, true), 1.);
        g.player.down = 1.;
        assert_eq!(local_surge(&g, true), 0.);
        g.player.down = 0.;
        g.player.surge.remaining = 0.;
        assert_eq!(local_surge(&g, true), 0.);
    }

    #[test]
    fn impact_does_not_reappear_behind_the_scoreboard() {
        let mut g = Game::new(Default::default(), 39);
        g.player.hurt = 0.48;
        g.finish(false, "Fim");
        assert_eq!(transient_gain(&g), 1.);
        g.step(0.2, &Default::default());
        assert!((0.2..0.6).contains(&transient_gain(&g)));
        g.step(0.2, &Default::default());
        assert_eq!(transient_gain(&g), 0.);
        for _ in 0..13 {
            g.step(0.25, &Default::default());
        }
        assert_eq!(g.result_left, 0.);
        assert_eq!(transient_gain(&g), 0.);
    }

    #[test]
    fn all_paints_preserve_the_original_geometry_and_shots() {
        let db = broto_sim::data();
        for hero in db.plants.iter().chain(&db.fighters) {
            let id = hero.id.as_str();
            let skin = Skin::alternate(id).unwrap();
            let models = std::iter::once(broto_cast::actor(id)).chain(broto_cast::weapon(id));
            for original in models {
                let mut dressed = original.clone();
                dressed.apply_skin(skin.id());
                assert_eq!(original.parts.len(), dressed.parts.len(), "{id}");
                let mut painted = false;
                for (a, b) in original.parts.iter().zip(&dressed.parts) {
                    assert_eq!(a.indices, b.indices, "{id}");
                    assert_eq!(a.vertices.len(), b.vertices.len(), "{id}");
                    for (v, w) in a.vertices.iter().zip(&b.vertices) {
                        assert_eq!(v[..6], w[..6], "{id}");
                        assert!(w[6..].iter().all(|c| c.is_finite() && *c >= 0.), "{id}");
                        painted |= v[6..9] != w[6..9];
                    }
                }
                assert!(painted, "missing pigments for {id}");
                for surge in [0., 0.5, 1.] {
                    let state = State {
                        surge,
                        attack: 0.65,
                        ..Default::default()
                    };
                    let a = original.pose(0.45, &state);
                    let b = dressed.pose(0.45, &state);
                    assert_eq!(a.emitters, b.emitters, "{id}");
                    assert_eq!(a.muzzle, b.muzzle, "{id}");
                    assert_eq!(a.shield_socket, b.shield_socket, "{id}");
                    assert_eq!(a.matrices, b.matrices, "{id}");
                }
            }
        }
    }

    #[test]
    fn every_costume_adds_real_geometry_without_moving_any_gameplay_socket() {
        let db = broto_sim::data();
        for hero in db.plants.iter().chain(&db.fighters) {
            let id = &hero.id;
            let skin = Skin::costume(id).unwrap();
            for base in std::iter::once(broto_cast::actor(id)).chain(broto_cast::weapon(id)) {
                let mut dressed = base.clone();
                fit_hero(&mut dressed, skin);
                assert_eq!(
                    (base.center, base.size),
                    (dressed.center, dressed.size),
                    "{id}"
                );
                let extra = &dressed.parts[base.parts.len()..];
                let count = extra.iter().map(|p| p.indices.len()).sum::<usize>();
                assert!(count >= 3 * 32, "{id} lacks a modeled accessory");
                for part in &dressed.parts {
                    assert!(
                        !part.indices.is_empty() && part.indices.len() % 3 == 0,
                        "{id}"
                    );
                    assert!(
                        part.indices
                            .iter()
                            .all(|&i| (i as usize) < part.vertices.len()),
                        "{id}"
                    );
                }
                for v in extra.iter().flat_map(|p| &p.vertices) {
                    assert!(v.iter().all(|c| c.is_finite()), "{id}");
                    assert!(
                        (Vec3::from_slice(&v[3..]).length() - 1.).abs() < 0.001,
                        "{id}"
                    );
                    assert!(v[6..].iter().all(|c| *c >= 0.), "{id}");
                }
                for t in [0., 0.42, 1.] {
                    let state = State {
                        surge: t,
                        form: t,
                        skill: t,
                        swing: t,
                        glide: t,
                        attack: 0.7,
                        movement: 0.65,
                        ..Default::default()
                    };
                    let a = base.pose(t, &state);
                    let b = dressed.pose(t, &state);
                    assert_eq!(b.matrices.len(), dressed.parts.len(), "{id}");
                    assert!(b.matrices.iter().all(|m| m.is_finite()), "{id}");
                    assert_eq!(a.emitters, b.emitters, "{id}");
                    assert_eq!(a.muzzle, b.muzzle, "{id}");
                    assert_eq!(a.shield_socket, b.shield_socket, "{id}");
                    assert_eq!(a.keg_rotation, b.keg_rotation, "{id}");
                    assert_eq!(a.equipment_charge, b.equipment_charge, "{id}");
                    assert_eq!(a.popcorn_glow, b.popcorn_glow, "{id}");
                }
            }
        }
    }

    #[test]
    fn hud_portraits_follow_visual_states_and_keep_normal_icons() {
        let atlas: std::collections::HashMap<String, [u32; 4]> =
            serde_json::from_str(include_str!("../assets/atlas.json")).unwrap();
        let db = broto_sim::data();
        let mut g = Game::new(broto_sim::Config::default(), 35);
        let name = |g: &Game| {
            let (form, surge) = PortraitForm::current(g);
            format!(
                "{}{}",
                g.config.skin.portrait(&g.hero.id),
                form.suffix(surge)
            )
        };
        for hero in db.plants.iter().chain(&db.fighters) {
            g.hero = hero;
            let normal = &hero.id;
            assert_eq!(&name(&g), normal);
            g.player.surge.remaining = 1.;
            let active = name(&g);
            assert_eq!(active, format!("{normal}-surto"));
            assert_ne!(atlas[normal], atlas[&active]);
            g.player.down = 1.;
            assert_eq!(&name(&g), normal);
            g.player.down = 0.;
            g.player.surge.remaining = 0.;
            assert_eq!(&name(&g), normal);
            for skin in Skin::choices(normal).unwrap().into_iter().skip(1) {
                g.config.skin = skin;
                let base = name(&g);
                assert_eq!(base, format!("skin-{}", skin.id()));
                assert_ne!(atlas[&base], atlas[normal]);
                g.player.surge.remaining = 1.;
                let powered = name(&g);
                assert_eq!(powered, format!("{base}-surto"));
                assert_ne!(atlas[&powered], atlas[&base]);
                assert_ne!(atlas[&powered], atlas[&active]);
                g.player.surge.remaining = 0.;
                g.config.skin = Skin::Original;
            }
        }
        for (id, suffix) in [
            ("cacau", "forma"),
            ("maquinista", "forma"),
            ("orquidea", "planando"),
            ("milho", "preparando"),
            ("milho", "estouro"),
        ] {
            g.hero = db
                .plants
                .iter()
                .chain(&db.fighters)
                .find(|h| h.id == id)
                .unwrap();
            g.player.alternate = suffix == "forma";
            g.player.grounded = suffix != "planando";
            g.player.pop_prepare = f32::from(suffix == "preparando");
            g.player.glide = 0.;
            g.player.bonus_time = if suffix == "estouro" {
                broto_sim::MILHO_AFTER
            } else {
                0.
            };
            if suffix == "planando" {
                // A jump by itself keeps the usual portrait. The passive can
                // open without a Q timer, even during a normal descent.
                assert_eq!(name(&g), id);
                g.player.glide = 1.;
            }
            for remaining in [0., 1., 0.] {
                g.player.surge.remaining = remaining;
                let key = name(&g);
                assert_eq!(
                    key,
                    format!(
                        "{id}-{suffix}{}",
                        if remaining > 0. { "-surto" } else { "" }
                    )
                );
                assert!(atlas.contains_key(&key), "{key}");
                for skin in Skin::choices(id).unwrap().into_iter().skip(1) {
                    g.config.skin = skin;
                    let equipped = name(&g);
                    assert_ne!(atlas[&equipped], atlas[&key]);
                }
                g.config.skin = Skin::Original;
            }
        }
    }

    #[test]
    fn aimed_flower_barrels_point_from_the_muzzle_towards_the_reticle() {
        for id in ["lirio", "orquidea"] {
            let model = broto_cast::weapon(id).unwrap();
            // The rigid stem is the largest continuous plant surface.
            // Individual petals swivel independently during the shot.
            let stem = model
                .parts
                .iter()
                .enumerate()
                .filter(|(_, part)| part.surface == 1)
                .max_by_key(|(_, part)| part.vertices.len())
                .unwrap()
                .0;
            for kick in [0., 0.25, 0.5, 0.75, 1.] {
                let state = State {
                    aim: 1.,
                    kick,
                    ..Default::default()
                };
                let pose = model.pose(1., &state);
                let forward = pose.matrices[stem]
                    .transform_vector3(Vec3::NEG_Z)
                    .normalize();
                for aspect in [4. / 3., 16. / 9., 21. / 9.] {
                    let view = weapon_view(aspect, &state, id);
                    let screen = |v| view.project_point3(v).truncate() * Vec2::new(aspect, 1.);
                    let tip = screen(pose.muzzle);
                    let bore = screen(pose.muzzle + forward * 0.25) - tip;
                    let alignment = bore.normalize().dot(-tip.normalize());
                    assert!(
                        alignment > 0.97,
                        "{id} kick {kick} aspect {aspect}: {alignment}"
                    );
                }
            }
        }
    }

    #[test]
    fn centro_de_mira_livre_em_todas_as_armas() {
        let mut blocked = Vec::new();
        for h in broto_sim::data()
            .plants
            .iter()
            .chain(&broto_sim::data().fighters)
        {
            let id = &h.id;
            let Some(mut model) = broto_cast::weapon(id) else {
                assert_eq!(id, "dioneia");
                continue;
            };

            // The painted finish has identical geometry. Exercise both distinct meshes.
            for skin in [Skin::Original, Skin::costume(id).unwrap()] {
                fit_hero(&mut model, skin);
                let cases = [
                    ("solta", 0., 0., 0., 0., 0.),
                    ("mira", 1., 0., 0., 0., 0.),
                    ("disparo", 1., 1., 0., 0., 0.),
                    ("transição", 0.64, 0.56, 0., 0., 0.),
                    ("solto", 0., 1., 0., 0., 0.),
                    ("recarga", 0., 0., 0.49, 0., 0.),
                    ("habilidade", 0., 0., 0., 1., 0.),
                    ("preparo", 0., 0., 0., 0.80, 0.),
                    ("liberação", 0., 0., 0., 0.55, 0.),
                    ("retorno", 0., 0., 0., 0.40, 0.),
                    ("corrida", 0., 0., 0., 0., 1.),
                ];
                let melee = broto_sim::melee(id).is_some();
                let steps = if melee { 24 } else { 0 };
                let poses = cases
                    .into_iter()
                    .flat_map(|c| {
                        let stages: &[f32] = if matches!(id.as_str(), "cacau" | "maquinista") {
                            &[0., 0.5, 1.]
                        } else {
                            &[0.]
                        };
                        stages.iter().map(move |&form| (c, 0., 1., form))
                    })
                    .chain((0..steps).map(|i| {
                        (
                            ("golpe", 0., 0., 0., 0., 0.),
                            (i % 12) as f32 / 6.,
                            if i < 12 { 1. } else { -1. },
                            0.,
                        )
                    }));
                for (((name, aim, kick, reload, skill, sprint), swing, attack_side, form), surge) in
                    poses.flat_map(|pose| [0., 0.5, 1.].map(|surge| (pose, surge)))
                {
                    if aim > 0.77 && matches!(id.as_str(), "bambu" | "mergulhador" | "arqueiro") {
                        continue;
                    }
                    let s = State {
                        aim,
                        kick,
                        reload,
                        skill,
                        sprint,
                        movement: sprint,
                        melee,
                        form,
                        swing,
                        attack_side,
                        surge,
                        gait: 1.2,
                        ..Default::default()
                    };
                    let pose = model.pose(2., &s);
                    for (w, h) in [
                        (1680, 1050),
                        (960, 540),
                        (1280, 960),
                        (2560, 1080),
                        (5120, 1440),
                        (820, 1030),
                        (3440, 1440),
                        (801, 479),
                    ] {
                        let aspect = w as f32 / h as f32;
                        let proj = weapon_view(aspect, &s, id);
                        let mut clearance = 10f32;
                        for (part, m) in model.parts.iter().zip(&pose.matrices) {
                            if m.x_axis.length_squared() < 0.000001 {
                                continue;
                            }
                            let full = proj * (*m);
                            for v in &part.vertices {
                                let p = full * Vec3::new(v[0], v[1], v[2]).extend(1.);
                                if p.w < 0.012 {
                                    continue;
                                }
                                let y = p.y / p.w;
                                let x = p.x / p.w * aspect;
                                clearance =
                                    clearance.min((-y).max(x.abs() * 0.76) / aspect.min(1.));
                            }
                        }
                        if clearance < 0.155 {
                            blocked.push(format!(
                                "{id}/{skin:?}/{name} (forma {form}, surto {surge}) {swing:.2}/{attack_side} {w}×{h} {clearance:.3}"
                            ));
                        }
                    }
                }
            }
        }
        assert!(
            blocked.is_empty(),
            "arma na área protegida da mira: {blocked:?}"
        );
    }
}
