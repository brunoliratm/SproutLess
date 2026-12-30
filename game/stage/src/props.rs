use crate::track::{rail_frame, AXLE_OFFSET, GAUGE, TOP, WHEEL_RADIUS};
use crate::{decode, srgb, Mesh};
use broto_sim::{Event, Game};
use glam::{EulerRot, Mat4, Quat, Vec3};
use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, TAU},
};
mod area;
mod artifacts;
mod cast;
mod harpoon;
mod impact;
mod mint;
mod munitions;
mod orchard;
mod powers;
mod shells;
mod shots;
mod soundwave;
mod strikes;
mod support;
mod trap;
mod vanguard;
use shots::{KegFlight, ProjectileVisual};

const BALL: usize = 0;
const BOX: usize = 1;
const TUBE: usize = 2;
const LIGHT: usize = 3;
const PLUS: usize = 4;
const CHIP: usize = 5;
const DISC: usize = 6;
const RING: usize = 7;
const LINE: usize = 8;
const GLOW: usize = 9;
const CLOUD: usize = 10;
const TORUS: usize = 11;
const CONE: usize = 12;
const KEG_WOOD: usize = 13;
const KEG_STEEL: usize = 14;
const KEG_FUSE: usize = 15;
const FLAME: usize = 16;
const TRAP_LEAF: usize = 17;
const POOL: usize = 18;

pub struct Instance {
    pub mesh: usize,
    pub transform: Mat4,
    pub color: Vec3,
    pub emissive: Vec3,
    pub opacity: f32,
    pub tracer: bool,
    /// Small launch and trail effects of a shooter outside this camera.
    pub emitter: bool,
}

impl Instance {
    /// These closed meshes are cosmetic. Keep area outlines, objectives,
    /// character models and aiming previews out of the lens fade.
    pub fn is_particle(&self) -> bool {
        matches!(self.mesh, LINE | GLOW | CLOUD | FLAME)
            || (self.opacity < 1. && matches!(self.mesh, CHIP | LIGHT))
    }

    pub fn soft_edges(&self) -> bool {
        matches!(self.mesh, GLOW | CLOUD)
    }
}

#[derive(Default, Clone, Copy)]
pub struct EffectView {
    pub first_person: bool,
    pub low_detail: bool,
    pub reduced_motion: bool,
}

impl EffectView {
    fn external(reduced_motion: bool) -> Self {
        Self {
            reduced_motion,
            ..Self::default()
        }
    }

    fn simple(self) -> bool {
        self.low_detail || self.reduced_motion
    }
}

pub struct Props {
    pub meshes: Vec<Mesh>,
    scratch: Vec<Instance>,
    dust: Vec<Dust>,
    effects: Vec<Effect>,
    cast_left: f32,
    particles: Vec<Particle>,
    harpoons: HashMap<u64, harpoon::Harpoon>,
    muzzles: HashMap<u64, Vec3>,
    previous_muzzles: HashMap<u64, Vec3>,
    paired_muzzles: HashMap<u64, [Vec3; 2]>,
    shield_emitters: HashMap<u64, Vec3>,
    hive_mounts: HashMap<u64, Mat4>,
    shells: Vec<shells::Shell>,
    keg_rotations: HashMap<u64, Quat>,
    projectiles: HashMap<u64, ProjectileVisual>,
    kegs: HashMap<u64, KegFlight>,
    mortar_origins: HashMap<u64, Vec3>,
    rng: u32,
}

struct Dust {
    pos: Vec3,
    phase: f32,
    size: f32,
}

// Fade before wrapping at either end of the column and before crossing a wall.
fn weather_visibility(world: &broto_sim::Map, p: Vec3) -> f32 {
    let mut clearance = p.y.min(12. - p.y);
    for room in &world.rooms {
        let x = (p.x - room.x).abs() - room.w * 0.5;
        let z = (p.z - room.z).abs() - room.d * 0.5;
        clearance = clearance.min(x.max(z));
    }
    let u = clearance.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

struct Effect {
    kind: String,
    style: String,
    pos: Vec3,
    a: Vec3,
    b: Vec3,
    shot_direction: Vec3,
    color: Vec3,
    radius: f32,
    life: f32,
    ttl: f32,
    phase: f32,
    sweep: Vec<Vec3>,
    weapon: bool,
    missed: bool,
    // A guard can shoot from inside its own footprint. All other
    // shutters and walls are still checked before fixing this ray.
    device: bool,
    shooter: Option<u64>,
    keg_rotation: Option<Quat>,
}

struct Particle {
    pos: Vec3,
    velocity: Vec3,
    color: Vec3,
    size: f32,
    life: f32,
    ttl: f32,
    angle: f32,
    smoke: bool,
}

fn color(hex: &str) -> Vec3 {
    let rgb = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xffffff);
    Vec3::new(
        srgb((rgb >> 16) as u8),
        srgb((rgb >> 8) as u8),
        srgb(rgb as u8),
    )
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn rand(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*seed >> 8) as f32 / 16_777_216.0
}

fn rot(rx: f32, ry: f32, rz: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, ry, rx, rz)
}

struct DrawList(Vec<Instance>);

impl DrawList {
    fn add(
        &mut self,
        mesh: usize,
        pos: Vec3,
        size: Vec3,
        tone: Vec3,
        rotation: Quat,
        opacity: f32,
    ) {
        if size.min_element() <= 0.0 || opacity <= 0.0 {
            return;
        }
        let transform = Mat4::from_scale_rotation_translation(size, rotation, pos);
        self.0.push(Instance {
            mesh,
            transform,
            color: tone,
            emissive: tone,
            opacity,
            tracer: false,
            emitter: false,
        });
    }

    fn mark_emitters(&mut self, start: usize, external: bool) {
        if external {
            for item in &mut self.0[start..] {
                item.emitter = true;
            }
        }
    }

    fn draw(&mut self, mesh: usize, pos: Vec3, size: Vec3, hex: &str) {
        self.add(mesh, pos, size, color(hex), Quat::IDENTITY, 1.0);
    }

    fn spin(&mut self, mesh: usize, pos: Vec3, size: Vec3, hex: &str, rotation: Quat) {
        self.add(mesh, pos, size, color(hex), rotation, 1.0);
    }

    fn fade(&mut self, mesh: usize, pos: Vec3, size: Vec3, tone: Vec3, opacity: f32) {
        self.add(mesh, pos, size, tone, Quat::IDENTITY, opacity);
    }

    fn line(&mut self, a: Vec3, b: Vec3, w: f32, tone: Vec3, opacity: f32) {
        let delta = b - a;
        if delta.length_squared() < 0.000001 {
            return;
        }
        let rotation = Quat::from_rotation_arc(Vec3::Y, delta.normalize());
        self.add(
            LINE,
            (a + b) * 0.5,
            v(w, delta.length(), w),
            tone,
            rotation,
            opacity,
        );
    }

    fn shadow(&mut self, pos: Vec3, r: f32) {
        self.shadow_on(pos, r, 0.);
    }

    fn shadow_on(&mut self, pos: Vec3, r: f32, support: f32) {
        let lift = (pos.y - support).max(0.);
        let floor = v(
            pos.x,
            support + if support > 0.003 { 0.020 } else { 0.108 },
            pos.z,
        );
        for (j, alpha) in [0.052, 0.071, 0.097, 0.118, 0.147].into_iter().enumerate() {
            let width = r * (1.06 - j as f32 * 0.143) / (1. + lift * 0.19);
            self.fade(
                DISC,
                floor + Vec3::Y * (j as f32 * 0.001),
                v(width, 1., width * 0.86),
                color("#101827"),
                alpha / (1. + lift * 0.9),
            );
        }
    }

    fn marker(&mut self, pos: Vec3, r: f32, tone: Vec3, fill: bool, time: f32) {
        let p = v(pos.x, pos.y + 0.136, pos.z);
        self.fade(RING, p, v(r, 1.0, r), tone, 0.90);
        if fill {
            self.fade(DISC, p - Vec3::Y * 0.006, v(r, 1.0, r), tone, 0.16);
            let pulse = 0.78 + 0.17 * (time * 2.0).sin();
            self.fade(
                RING,
                p + Vec3::Y * 0.006,
                v(r * pulse, 1.0, r * pulse),
                tone,
                0.24,
            );
        }
    }

    fn leaves(&mut self, pos: Vec3, s: f32, count: usize, time: f32) {
        for i in 0..count {
            let a = TAU * i as f32 / count as f32;
            let p = pos + v(a.sin() * s * 0.52, s * 0.08, a.cos() * s * 0.52);
            self.spin(
                BALL,
                p,
                v(0.24, 0.105, 0.54) * s,
                if i % 2 == 0 { "#31ac58" } else { "#84cf35" },
                rot(-0.35 + 0.15 * (time * 2.0 + i as f32).sin(), a, 0.0),
            );
            // The vein follows each leaf through the swaying rotation.
            let q = rot(-0.35 + 0.15 * (time * 2.0 + i as f32).sin(), a, 0.0);
            self.spin(
                BALL,
                p + q * v(0.0, s * 0.083, 0.0),
                v(0.022, 0.023, 0.38) * s,
                "#b1e369",
                q,
            );
        }
    }

    fn seed_body(&mut self, pos: Vec3, s: f32, q: Quat) {
        self.spin(BALL, pos, v(0.61, 1.0, 0.61) * s, "#ffc52c", q);
        self.spin(
            BALL,
            pos + q * v(-0.13, 0.2, 0.48) * s,
            v(0.20, 0.45, 0.15) * s,
            "#fff3a4",
            q,
        );
        for sign in [-1.0, 1.0] {
            self.spin(
                BALL,
                pos + q * v(sign * 0.36, 0.99, 0.0) * s,
                v(0.56, 0.23, 0.22) * s,
                if sign < 0.0 { "#82eb37" } else { "#49b936" },
                q * rot(0.0, 0.0, sign * 0.43),
            );
        }
    }

    fn seed(&mut self, pos: Vec3, s: f32, time: f32) {
        let q = rot(0.15, time * 1.7, 0.22 + (time * 2.0).sin() * 0.07);
        self.seed_body(pos, s, q);
        let pulse = 0.1 + 0.035 * (time * 3.0).sin();
        self.fade(GLOW, pos, v(0.93, 1.35, 0.93) * s, color("#ffdc46"), pulse);
        for i in 0..3 {
            let a = time * 2.2 + i as f32 * TAU / 3.0;
            let p = pos + v(a.cos(), 0.50 * (a * 0.8).sin(), a.sin()) * s * 1.15;
            self.spin(CHIP, p, Vec3::splat(s * 0.075), "#fff8c2", rot(a, time, a));
        }
    }

    fn objective(&mut self, g: &Game, time: f32) {
        let mode = g.mode.as_str();
        for ally in [true, false] {
            let Some(base) = g.base(ally) else {
                continue;
            };
            let tint = if ally { "#4ce8fd" } else { "#ff6951" };
            for &[x, z] in &base.entries {
                let front = (base.z - z).abs() < 0.05;
                let (w, d) = if front { (0.034, 4.80) } else { (3.6, 0.034) };
                let edge = if front {
                    v(0., 0., d * 0.5 - 0.28)
                } else {
                    v(w * 0.5 - 0.28, 0., 0.)
                };
                self.fade(
                    BOX,
                    v(x, 2.225, z),
                    v(w, 4.25, d),
                    color(tint),
                    if ally { 0.095 } else { 0.24 },
                );
                for sign in [-1., 1.] {
                    self.draw(
                        BOX,
                        v(x, 2.12, z) + sign * edge,
                        v(0.055, 3.92, 0.055),
                        tint,
                    );
                }
                self.draw(
                    BOX,
                    v(x, 0.162, z),
                    v(w.max(0.26), 0.026, d.max(0.26)),
                    tint,
                );
            }
        }
        if mode == "defesa" {
            let health = g.core.hp / g.core.hp_max.max(1.0);
            let c = color(if g.core.hit > 0.0 {
                "#ff533a"
            } else if health < 0.3 {
                "#ff9637"
            } else {
                "#9afa48"
            });
            self.marker(g.core.pos, 1.38, c, true, time);
            self.shadow(g.core.pos, 1.08);
            let at = |h: f32| g.core.pos + Vec3::Y * h;
            self.draw(TUBE, at(0.17), v(0.89, 0.25, 0.89), "#54442d");
            self.draw(TUBE, at(0.3), v(0.96, 0.09, 0.96), "#e3bc55");
            self.leaves(at(0.39), 0.84, 9, time);
            self.seed(at(0.89 + (time * 2.4).sin() * 0.047), 0.32, time);
            self.fade(
                RING,
                at(0.35 + 0.45 * (1.0 + (time * 1.5).sin())),
                v(0.66, 1.0, 0.66),
                c,
                0.6,
            );
        }
        if matches!(mode, "escolta" | "dominio") {
            for o in &g.mission.zones {
                // No flagpole through the cart. The chevrons and painted
                // stops match the route on the minimap.
                if mode == "escolta" {
                    let c = if o.done { "#7ed9bd" } else { "#ffdf59" };
                    self.marker(o.pos, 1.46, color(c), false, time);
                    continue;
                }
                let c = if o.owner == 1 {
                    "#56f9d5"
                } else if o.owner == -1 {
                    "#ff5d4a"
                } else if o.done {
                    "#76f86e"
                } else if o.blocked {
                    "#ff5d4a"
                } else {
                    "#ffdb42"
                };
                let p = o.pos;
                self.marker(p, 3.25, color(c), true, time);
                self.draw(
                    TUBE,
                    p + v(0.0, 1.75, 0.0),
                    v(0.067, 3.50, 0.067),
                    "#7d5039",
                );
                self.draw(TUBE, p + v(0.0, 0.15, 0.0), v(0.36, 0.21, 0.36), "#735338");
                self.draw(LIGHT, p + v(0.0, 3.53, 0.0), Vec3::splat(0.125), c);
                // Narrow overlapping panels create a smoothly rolling fabric edge.
                for j in 0..14 {
                    let u = j as f32 / 14.0;
                    let wave = (time * 4.2 - u * 5.4 + p.x).sin();
                    let slope = (time * 4.2 - u * 5.4 + p.x).cos();
                    let x = 0.085 + u * 1.32;
                    let h = 0.99 - 0.59 * u;
                    self.spin(
                        BOX,
                        p + v(x, 3.22 - h * 0.5, wave * u * 0.19),
                        v(0.103, h, 0.036),
                        c,
                        rot(0.0, slope * u * 0.56, 0.055 * slope * u),
                    );
                    self.spin(
                        PLUS,
                        p + v(x, 3.20, wave * u * 0.19),
                        v(0.103, 0.058, 0.042),
                        "#fff5c1",
                        rot(0.0, slope * u * 0.56, 0.0),
                    );
                }
                self.fade(GLOW, p + Vec3::Y * 3.53, Vec3::splat(0.23), color(c), 0.24);
            }
        }
        if mode == "escolta" {
            let c = &g.mission.cart;
            let p = c.pos;
            let q = Quat::from_rotation_y(c.angle);
            let status = if c.contested() {
                "#ffce50"
            } else if c.attacking {
                "#65e7fc"
            } else {
                "#ff7258"
            };
            self.marker(p, broto_sim::ESCORT_RADIUS, color(status), false, time);
            self.shadow(p, 1.08);
            let scale = v(0.82, 1., 0.82);
            let mut part = |mesh, offset: Vec3, size: Vec3, tone, orientation| {
                self.spin(
                    mesh,
                    p + Vec3::Y * 0.095 + q * (offset * scale),
                    size * scale,
                    tone,
                    q * orientation,
                )
            };
            part(
                BOX,
                v(0.0, 0.53, 0.0),
                v(1.45, 0.18, 2.15),
                "#7a4227",
                Quat::IDENTITY,
            );
            for i in [-1.0, 1.0] {
                for row in 0..3 {
                    let y = 0.64 + row as f32 * 0.15;
                    let tone = if row % 2 == 0 { "#d99247" } else { "#edab52" };
                    part(
                        BOX,
                        v(0.65 * i, y, 0.0),
                        v(0.11, 0.138, 2.12),
                        tone,
                        Quat::IDENTITY,
                    );
                    part(
                        BOX,
                        v(0.0, y, 1.0 * i),
                        v(1.44, 0.138, 0.11),
                        tone,
                        Quat::IDENTITY,
                    );
                }
            }
            // Each axle steers along its own tangent, instead of rotating all
            // four wheels with the rigid wagon. The radius here matches the
            // actual unit-radius cylinder and the top of the generated rail.
            let wheel = c.travel / WHEEL_RADIUS;
            for end in [-1., 1.] {
                let (rail, axle) = rail_frame(c, c.travel + end * AXLE_OFFSET);
                let center = rail + Vec3::Y * (TOP + WHEEL_RADIUS);
                let axis = axle * Vec3::X;
                let wr = axle * Quat::from_rotation_z(-FRAC_PI_2);
                let wheel_rotation = axle
                    * Quat::from_rotation_x(wheel)
                    * Quat::from_rotation_z(-FRAC_PI_2)
                    * Quat::from_rotation_y(FRAC_PI_2);
                self.spin(TUBE, center, v(0.047, 1.42, 0.047), "#45474a", wr);
                self.spin(
                    BOX,
                    center + Vec3::Y * 0.066,
                    v(0.88, 0.105, 0.22),
                    "#5a4942",
                    axle,
                );
                for side in [-1., 1.] {
                    let at = center + axis * (side * GAUGE);
                    self.spin(
                        TUBE,
                        at - axis * (side * 0.093),
                        v(WHEEL_RADIUS + 0.026, 0.032, WHEEL_RADIUS + 0.026),
                        "#485158",
                        wheel_rotation,
                    );
                    self.spin(
                        TUBE,
                        at,
                        v(WHEEL_RADIUS, 0.154, WHEEL_RADIUS),
                        "#70797b",
                        wheel_rotation,
                    );
                    self.spin(
                        TUBE,
                        at + axis * (side * 0.068),
                        v(0.265, 0.024, 0.265),
                        "#5d5042",
                        wheel_rotation,
                    );
                    self.spin(
                        TUBE,
                        at + axis * (side * 0.105),
                        v(0.085, 0.095, 0.085),
                        "#aeb6b1",
                        wheel_rotation,
                    );
                    for spoke in 0..6 {
                        let turn = axle * Quat::from_rotation_x(wheel + spoke as f32 * TAU / 6.);
                        self.spin(
                            BOX,
                            at + axis * (side * 0.086) + turn * (Vec3::Y * 0.155),
                            v(0.021, 0.18, 0.037),
                            "#d0a36b",
                            turn,
                        );
                    }
                }
            }
            self.leaves(p + v(0.0, 1.105, 0.0), 0.86, 8, time);
            self.seed(
                p + v(0.0, 1.615 + 0.04 * (time * 3.0).sin(), 0.0),
                0.37,
                time,
            );
            // Space markings along the whole street, not just up to
            // the next corner. They stay put as the wheels pass over them.
            let mut s = 1.25;
            while s < c.total - 0.8 {
                if s > c.travel + 1.25 {
                    let at = c.at(s) + Vec3::Y * 0.176;
                    let delta = c.at(s + 0.22) - c.at(s - 0.22);
                    let heading = Quat::from_rotation_y(delta.x.atan2(delta.z));
                    let pulse = (time * 2.3 - s * 0.75).cos().max(0.).powi(5);
                    for side in [-1., 1.] {
                        self.add(
                            PLUS,
                            at + heading * (Vec3::X * 0.12 * side),
                            v(0.098, 0.014, 0.38),
                            color("#ffe18b"),
                            heading * Quat::from_rotation_y(-0.79 * side),
                            0.46 + 0.45 * pulse,
                        );
                    }
                }
                s += 2.25;
            }
            if let Some(mark) = c.first.filter(|result| !result.complete) {
                let spot = c.at(mark.meters);
                self.marker(spot, 0.84, color("#ffffff"), false, time);
            }
        }
        for d in &g.defenses {
            if let Some(t) = &d.turret {
                self.shadow_on(d.pos, 0.78, d.pos.y);
                if t.shot_age < 0.103 {
                    let s = 1. - t.shot_age / 0.103;
                    let muzzle = t.muzzle(t.fired_side);
                    let rot = Quat::from_rotation_y(t.angle) * Quat::from_rotation_x(-t.pitch);
                    let tone = color(d.kind.color());
                    self.fade(GLOW, muzzle, Vec3::splat(0.22 * s + 0.038), tone, 0.61 * s);
                    for n in 0..5 {
                        let a = n as f32 * TAU / 5. + t.shot_age * 4.;
                        let offset = rot * v(a.cos(), a.sin(), 0.65);
                        self.line(
                            muzzle + offset * (0.25 * (1. - s)),
                            muzzle + offset * (0.33 - 0.08 * s),
                            0.014 * s,
                            tone,
                            s,
                        );
                    }
                }
            }
            let tone = color(if d.friendly { "#62e9cb" } else { "#ff6447" });
            if matches!(d.kind, broto_sim::DefenseKind::Bloom | broto_sim::DefenseKind::Dew) {
                if d.turret.is_none() {
                    self.shadow_on(d.pos, 0.67, d.pos.y);
                    let k = d.pulse_age / 0.85;
                    if k < 1. {
                        let r = 0.5 + broto_sim::DEW_RADIUS * k;
                        self.fade(
                            RING,
                            d.pos + Vec3::Y * 0.08,
                            v(r, 1., r),
                            color(d.kind.color()),
                            0.6 * (1. - k),
                        );
                    }
                }
                self.fade(RING, d.pos + Vec3::Y * 0.055, v(0.82, 1., 0.82), tone, 0.78);
            } else if d.kind == broto_sim::DefenseKind::Icebud {
                let grow = (d.age / 0.44).clamp(0., 1.);
                let grow = grow * grow * (3. - 2. * grow);
                self.shadow_on(d.pos, 0.36 * grow.max(0.006), d.pos.y);
            } else if d.potted {
                self.shadow_on(d.pos, 0.58, d.pos.y);
                if d.kind == broto_sim::DefenseKind::Thorn {
                    let k = d.pulse_age / 0.55;
                    if k < 1. {
                        for j in 0..14 {
                            let yaw = j as f32 * 2.4;
                            let ray = Quat::from_rotation_y(yaw) * Vec3::Z;
                            let tip = d.pos + Vec3::Y * (0.24 + 0.5 * k * (1. - k))
                                + ray * (0.45 + (broto_sim::THORN_RADIUS - 0.45) * (1. - (1. - k).powi(2)));
                            self.add(CONE, tip, v(0.085, 0.37, 0.085), color(d.kind.color()),
                                Quat::from_rotation_arc(Vec3::Y, ray), (1. - k).sqrt());
                        }
                    }
                }
            } else {
                let across = Quat::from_rotation_y(d.yaw) * Vec3::X;
                for j in -2..=2 {
                    self.shadow_on(d.pos + across * j as f32 * 0.62, 0.58, d.pos.y);
                }
            }
        }
        for o in &g.pickups {
            if o.cool > 0.0 {
                continue;
            }
            let p = o.pos;
            let y = 0.69 + 0.10 * (time * 2.5 + p.x).sin();
            let head = p + Vec3::Y * y;
            self.marker(p, 0.49, color("#75ffc2"), true, time);
            let q = Quat::from_rotation_y(time * 1.3);
            self.spin(BALL, head, v(0.314, 0.314, 0.127), "#06985d", q);
            self.fade(GLOW, head, v(0.43, 0.43, 0.29), color("#48ffae"), 0.19);
            for i in 0..2 {
                self.spin(
                    PLUS,
                    head,
                    v(0.37, 0.102, 0.265),
                    "#edffee",
                    q * Quat::from_rotation_z(FRAC_PI_2 * i as f32),
                );
            }
            self.add(
                TORUS,
                head,
                Vec3::splat(0.35),
                color("#80fbd7"),
                q * Quat::from_rotation_x(FRAC_PI_2),
                0.85,
            );
        }
    }

    fn fields(&mut self, g: &Game, t: f32, reduced: bool, kegs: &HashMap<u64, KegFlight>) {
        // The boss owns this footprint even after its warning field expires.
        for z in &g.enemies {
            if let Some((point, radius, tint)) = z.strike_zone() {
                self.strike(z, point, radius, color(tint), reduced);
            }
        }
        for f in &g.fields {
            if powers::custom_field(&f.kind) || f.kind == "pulse" {
                continue;
            }
            if f.kind == "warning" && f.owner != 0 {
                let Some(z) = g.enemies.iter().find(|z| {
                    z.id == f.owner && z.hp > 0. && z.wind > 0. && !z.boss_melee
                }) else {
                    continue;
                };
                if z.kind == "bomba" {
                    // The horde bomber carries the two charges on his back.
                    let turn = Quat::from_rotation_y(z.angle);
                    for side in [-1., 1.] {
                        let tip = z.pos + turn * v(side * 0.44, 1.7, -0.35) * z.scale;
                        self.burning_fuse(tip, 0.23 * z.scale, t, reduced, Some(f));
                    }
                    continue;
                }
            }
            let p = f.pos;
            let c = color(&f.color);
            let radius = f.r;
            let progress = (1.0 - f.life / f.max.max(0.01)).clamp(0.0, 1.0);
            let warn = matches!(f.kind.as_str(), "danger" | "spires" | "warning");
            let edge = if f.bot_side == Some(false) {
                color("#ff5835")
            } else if f.bot_side == Some(true) {
                color("#58ffdf")
            } else {
                c
            };
            if warn || f.kind == "heal" {
                self.marker(p, radius, edge, true, t);
            }
            if warn {
                let r = radius * progress;
                self.marker(p, r, c, true, t);
                for i in 0..12 {
                    let a = i as f32 * TAU / 12.0 + t * 0.45;
                    let direction = v(a.cos(), 0.0, a.sin());
                    let center = p + Vec3::Y * 0.175 + direction * radius * 0.89;
                    self.add(
                        PLUS,
                        center,
                        v(0.085, 0.034, radius * 0.15),
                        c,
                        Quat::from_rotation_y(FRAC_PI_2 - a),
                        0.4 + 0.55 * (t * 4.0 + a).sin().abs(),
                    );
                }
            } else if f.kind == "keg" {
                self.keg(f, t, reduced, kegs.get(&f.id));
            } else if f.kind == "peel" {
                for i in 0..9 {
                    let a = i as f32 * 2.4;
                    let q = p
                        + Vec3::Y * 0.195
                        + v(a.cos(), 0., a.sin()) * radius * (0.18 + 0.08 * i as f32);
                    for j in 0..3 {
                        let turn = Quat::from_rotation_y(a + j as f32 * TAU / 3.);
                        self.spin(
                            BALL,
                            q + turn * v(0., 0., 0.17),
                            v(0.085, 0.042, 0.21),
                            "#ffcf24",
                            turn,
                        );
                        self.spin(
                            BALL,
                            q + turn * v(0., 0.03, 0.17),
                            v(0.061, 0.023, 0.167),
                            "#fff29a",
                            turn,
                        );
                    }
                    self.spin(
                        TUBE,
                        q + Vec3::Y * 0.095,
                        v(0.055, 0.23, 0.055),
                        "#ffcf24",
                        rot(0.24, a, 0.1),
                    );
                    self.draw(BALL, q + v(0., 0.21, 0.), Vec3::splat(0.052), "#804325");
                }
            } else if f.kind == "swarm" {
                let time = if reduced { t * 0.25 } else { t };
                for i in 0..16 {
                    let seed = i as f32 * 2.4;
                    let a = seed + time * (0.98 + 0.35 * seed.sin());
                    let q = p
                        + Vec3::Y * (1.05 + 0.46 * (time * 3. + seed).sin())
                        + v(a.cos(), 0., a.sin()) * radius * (0.58 + 0.32 * (seed * 2.).cos());
                    let turn = Quat::from_rotation_y(-a);
                    self.spin(BALL, q, v(0.08, 0.08, 0.125), "#ffc62e", turn);
                    self.spin(BALL, q, v(0.084, 0.085, 0.046), "#371e37", turn);
                    for side in [-1., 1.] {
                        let flap = side * (0.45 + 0.57 * (time * 29. + seed).sin());
                        self.spin(
                            BALL,
                            q + turn * v(side * 0.085, 0.081, 0.015),
                            v(0.084, 0.021, 0.047),
                            "#d4ffff",
                            turn * Quat::from_rotation_z(flap),
                        );
                    }
                }
            } else if f.kind == "mine" {
                self.spin(
                    BALL,
                    v(p.x, p.y + 0.28, p.z),
                    v(0.33, 0.24, 0.33),
                    "#be6933",
                    Quat::from_rotation_y(if reduced { 0. } else { t * 1.2 }),
                );
                self.burning_fuse(p + Vec3::Y * 0.51, 0.2, t, reduced, Some(f));
            } else {
                self.residue(g, f, edge, reduced);
            }
        }
    }

    fn bullets(
        &mut self,
        g: &Game,
        t: f32,
        view: EffectView,
        projectiles: &mut HashMap<u64, ProjectileVisual>,
    ) {
        let reduced = view.simple();
        for b in &g.bullets {
            let c = color(broto_sim::shot_color(&b.kind));
            let s = b.size;
            let mut visual = projectiles.get_mut(&b.id);
            let pos = visual
                .as_ref()
                .map_or(b.pos, |shot| shot.position(g, b.pos, b.bounced));
            let tail = visual.as_ref().map_or_else(
                || shots::clipped_end(g, pos, pos - (b.v * 0.034).clamp_length_max(1.2)),
                |shot| shot.tail(g, b, pos),
            );
            let direction = visual.as_ref().map_or_else(
                || b.v.normalize_or(Vec3::Y),
                |shot| shot.direction(g, b, pos),
            );
            let q = Quat::from_rotation_arc(Vec3::Y, direction);
            let external = visual.as_ref().is_some_and(|shot| shot.external())
                || b.team_owner.is_some_and(|id| id != 0)
                || b.enemy;
            let lobbed = visual.as_ref().is_some_and(|shot| shot.external())
                && matches!(
                    b.kind.as_str(),
                    "coco" | "bananeira" | "melancia" | "cebola" | "cuspidor"
                );
            let connection = if lobbed {
                visual
                    .as_ref()
                    .and_then(|shot| shot.launch_connection(g, b, tail))
            } else {
                None
            };
            if let Some(shot) = visual.as_mut() {
                shot.last = b.pos;
            }
            let trail = if b.team_owner.is_some() {
                color(if b.enemy { "#ff946a" } else { "#6dffdb" })
            } else {
                c
            };
            if b.kind == "bomba" {
                let (rotation, radius) =
                    visual.map_or((q, s), |shot| shot.primary_barrel(b, q, view));
                self.barrel(pos, rotation, radius, t, reduced, None);
                let start = self.0.len();
                self.shot_line(tail, pos, 0.035, trail, 0.65);
                self.mark_emitters(start, external);
                continue;
            }
            self.shot_head(&b.kind, pos, q, c, s, if reduced { 0. } else { t * 9. });
            if matches!(
                b.kind.as_str(),
                "arrow" | "arqueiro" | "harpoon" | "mergulhador"
            ) {
                let start = self.0.len();
                self.shot_line(tail, pos, 0.012, trail, 0.62);
                self.mark_emitters(start, external);
                self.fade(GLOW, pos, Vec3::splat(0.076), c, 0.24);
                continue;
            }
            self.fade(GLOW, pos, Vec3::splat(s * 1.85), c, 0.27);
            let start = self.0.len();
            if lobbed {
                // A narrow fading exhaust remains connected while a heavy
                // fruit leaves the mouth. The stronger, short leading tail
                // reads the actual flight without turning the fruit into a ray.
                let width = (s * 0.21).min(0.039);
                let pale = c.lerp(Vec3::ONE, 0.58);
                if let Some((mouth, opacity)) = connection {
                    let middle = mouth.lerp(tail, 0.46);
                    self.shot_line(mouth, middle, width * 0.43, pale, opacity * 0.45);
                    self.shot_line(middle, tail, width * 0.62, trail, opacity * 0.52);
                }
                self.shot_wake(tail, pos, width, trail, pale, 0.70);
            } else {
                self.shot_wake(
                    tail,
                    pos,
                    (s * 0.29).min(0.045),
                    trail,
                    c.lerp(Vec3::ONE, 0.58),
                    0.85,
                );
            }
            self.mark_emitters(start, external);
        }
    }

    /// Earth rolls back from the leading edge. Two lime leaves on the tip
    /// carry the plant's silhouette while the jaws are below ground.
    fn tunnel(&mut self, p: Vec3, yaw: f32, velocity: Vec3, t: f32, reduced: bool) {
        let speed = (velocity.length() / 10.).min(1.);
        let forward = if speed > 0.02 {
            velocity.normalize_or_zero()
        } else {
            v(yaw.sin(), 0., yaw.cos())
        };
        let right = forward.cross(Vec3::Y);
        let beat = (t * (if reduced { 4. } else { 15. })).sin() * speed;
        self.shadow_on(p, 0.89, p.y);
        self.draw(BALL, p, v(0.58, 0.32, 0.62), "#694332");
        self.draw(
            BALL,
            p + Vec3::Y * 0.13,
            v(0.46, 0.26 + 0.025 * beat, 0.47),
            "#a5663c",
        );
        for i in 0..12 {
            let a = TAU * i as f32 / 12.;
            let dir = right * a.cos() + forward * a.sin();
            let h = (4. * a + t * 12.).sin() * speed;
            let size = 0.175 + 0.033 * (a * 5.).cos();
            self.spin(
                BALL,
                p + dir * 0.448 + Vec3::Y * (0.066 + 0.031 * h),
                v(size, size * 0.87, size * 1.13),
                ["#825136", "#b57741", "#925433"][i % 3],
                rot(a, 0., h),
            );
        }
        let bud = p + Vec3::Y * (0.39 + 0.03 * beat);
        self.draw(BALL, bud, v(0.09, 0.14, 0.09), "#33934e");
        for side in [-1., 1.] {
            let dir = (right * side + Vec3::Y * (0.55 + 0.12 * side + beat * 0.16)
                - forward * (0.11 + 0.32 * speed))
                .normalize();
            let q = rot(-dir.y.asin(), dir.x.atan2(dir.z), 0.);
            let center = bud + dir * 0.21;
            self.spin(
                BALL,
                center,
                v(0.132, 0.055, 0.247),
                if side > 0. { "#76ce37" } else { "#a4e541" },
                q,
            );
            self.spin(
                BALL,
                center + q * Vec3::Y * 0.05,
                v(0.015, 0.014, 0.184),
                "#e0fa7c",
                q,
            );
        }
        if speed < 0.1 || reduced {
            return;
        }
        for i in 0..18 {
            let seed = i as f32 * 1.618;
            let u = (t * 3.3 + seed).fract();
            let s = (0.028 + seed.sin().abs() * 0.067) * (1. - u * 0.82) * speed;
            let offset = right * (0.48 + 0.38 * u) * seed.cos().signum()
                - forward * (u * (1.4 + 0.5 * seed.sin()) - 0.19) * speed
                + Vec3::Y * (0.1 + (1.42 + 0.65 * seed.cos()) * u * (1. - u));
            if i % 3 == 0 {
                self.fade(
                    CLOUD,
                    p + offset * 0.72,
                    Vec3::splat(0.15 + u * 0.26),
                    color("#d69f61"),
                    0.43 * (1. - u),
                );
            } else {
                self.spin(
                    CHIP,
                    p + offset,
                    Vec3::splat(s),
                    if i % 5 == 0 { "#8fc440" } else { "#ae7540" },
                    rot(seed + t * 7., seed, u * 6.),
                );
            }
        }
    }

    fn popcorn_warning(&mut self, g: &Game, p: Vec3, remaining: f32) {
        if remaining <= 0. {
            return;
        }
        let progress = (1. - remaining / broto_sim::MILHO_PREPARE).clamp(0., 1.);
        let radius = broto_sim::MILHO_RADIUS;
        let gold = color("#ffd25e");
        if g.world.walkable.is_empty() && p.y <= 0.003 {
            let at = p + Vec3::Y * 0.136;
            self.fade(RING, at, v(radius, 1., radius), gold, 0.87);
            self.fade(
                DISC,
                at - Vec3::Y * 0.006,
                v(radius, 1., radius),
                gold,
                0.055 + 0.045 * progress,
            );
            let advancing = radius * (0.18 + 0.80 * progress);
            self.fade(
                RING,
                at + Vec3::Y * 0.004,
                v(advancing, 1., advancing),
                gold,
                0.34,
            );
        } else {
            // Do not paint a disc hovering over the street from a raised deck.
            // Each boundary mark follows the floor below that part of the ring.
            for i in 0..36 {
                let a = i as f32 * TAU / 36.;
                let q = Quat::from_rotation_y(a);
                let mut at = p + q * v(0., 0., radius);
                at.y = g.world.support_below(at, 0., p.y);
                if g.world.can_stand_height(at, 0.025, 0.025) {
                    at.y += if at.y > 0.003 { 0.028 } else { 0.136 };
                    self.add(
                        PLUS,
                        at,
                        v(0.70, 0.016, 0.070),
                        gold,
                        q,
                        0.36 + 0.54 * (progress * 36. - i as f32).clamp(0., 1.),
                    );
                }
            }
        }
        for i in 0..8 {
            let a = i as f32 * TAU / 8.;
            let q = Quat::from_rotation_y(a);
            let opacity = 0.20 + 0.75 * (progress * 8. - i as f32).clamp(0., 1.);
            let mut at = p + q * v(0., 0., 0.94);
            at.y = g.world.support_below(at, 0., p.y);
            if g.world.can_stand_height(at, 0.025, 0.025) {
                at.y += if at.y > 0.003 { 0.045 } else { 0.16 };
                self.add(PLUS, at, v(0.10, 0.022, 0.19), gold, q, opacity);
            }
        }
    }

    fn actors(&mut self, g: &Game, t: f32, reduced: bool) {
        if g.hero.id == "milho" && g.player.hp > 0. {
            self.popcorn_warning(g, g.player.pop_origin, g.player.pop_prepare);
        }
        if g.hero.id == "geada" && g.player.hp > 0. {
            let p = &g.player;
            self.ice_guard(
                p.pos,
                std::f32::consts::PI - p.yaw,
                0.34,
                p.eye + 0.25,
                p.ice_guard,
                p.shield,
            );
        }
        if g.buried() {
            let p = &g.player;
            self.tunnel(p.pos, std::f32::consts::PI - p.yaw, p.velocity, t, reduced);
        } else if g.player.hp > 0. && g.player.conditions.crown_acid_until > g.time {
            self.caustic_drops(g.player.pos, 0.56, g.player.conditions.crown_acid_until - g.time, reduced);
        }
        for z in g
            .allies
            .iter()
            .chain(g.enemies.iter())
            .filter(|z| z.hp > 0.0 && (z.ally || !z.hidden() || z.buried()))
        {
            if z.buried() {
                self.tunnel(z.pos, z.angle, z.velocity, t, reduced);
                continue;
            }
            let p = z.pos;
            let r = z.d.radius * z.scale.max(0.65);
            let support = if g.world.walkable.is_empty() {
                0.
            } else {
                g.world.support_below(p, 0., p.y)
            };
            self.shadow_on(p, r * 1.5, support);
            if z.conditions.crown_acid_until > g.time {
                self.caustic_drops(p, r + 0.075, z.conditions.crown_acid_until - g.time, reduced);
            }
            if z.kind == "geada" {
                self.ice_guard(p, z.angle, r, z.d.height * z.scale, z.ice_guard, z.shield);
            }
            if z.kind == "milho" {
                self.popcorn_warning(g, z.pop_origin, z.pop_prepare);
            }
            if z.surge.active() && !z.hidden() && z.burrow <= 0. {
                let ink = color("#d9abff");
                let turn = if reduced { 0. } else { t * 2.1 };
                self.fade(
                    RING,
                    p + Vec3::Y * 0.18,
                    v(r * 1.32, 0.85, r * 1.32),
                    ink,
                    0.87,
                );
                for n in 0..7 {
                    let a = n as f32 * TAU / 7. + turn;
                    let y = (n as f32 * 0.31 + turn * 0.34).fract();
                    let mote = p + v(
                        a.cos() * r * 1.47,
                        0.16 + y * z.d.height,
                        a.sin() * r * 1.47,
                    );
                    self.fade(GLOW, mote, Vec3::splat(0.095), ink, 0.6);
                    self.spin(
                        LIGHT,
                        mote,
                        v(0.027, 0.073, 0.027),
                        "#ebceff",
                        rot(-0.36, a, 0.16),
                    );
                }
            }
            if z.marked > 0. && !z.hidden() && z.burrow <= 0. {
                for j in 0..6 {
                    let a = t * 3.2 + j as f32 * TAU / 6.;
                    let mote = p + v(
                        a.sin() * r * 1.25,
                        z.d.height * (0.53 + 0.29 * (a + t * 2.1).cos()),
                        a.cos() * r * 1.25,
                    );
                    self.fade(GLOW, mote, Vec3::splat(0.064), color("#ffcf40"), 0.78);
                    self.draw(LIGHT, mote, Vec3::splat(0.025), "#ffe878");
                }
            }
            if z.burrow > 0.0 {
                for i in 0..7 {
                    let a = i as f32;
                    let point = v(p.x + a.cos() * 0.44, 0.09, p.z + a.sin() * 0.42);
                    self.spin(
                        BALL,
                        point,
                        v(0.21, 0.19 + 0.08 * (a + 20.0 * t).sin(), 0.21),
                        "#9a6e47",
                        rot(a, t * 2.0, a),
                    );
                }
            } else if z.frozen > 0.0 {
                self.fade(
                    CLOUD,
                    p + Vec3::Y * z.d.height * z.scale * 0.52,
                    v(r * 1.6, z.d.height * z.scale * 0.69, r * 1.6),
                    color("#8df2ff"),
                    0.24,
                );
                for j in 0..5 {
                    let a = t * 0.9 + j as f32 * TAU / 5.0;
                    self.spin(
                        CHIP,
                        p + v(a.sin() * r, 0.4 + (a * 1.3).sin() * 0.25, a.cos() * r),
                        v(0.07, 0.19, 0.07),
                        "#dcfaff",
                        rot(a, t, a * 0.25),
                    );
                }
            }
            if z.burrow <= 0.0
                && (z.burn > 0.0 || z.speed_up > 0.0 || z.slow > 0.0 || z.poison > 0.0)
            {
                let c = color(if z.burn > 0.0 {
                    "#ff681d"
                } else if z.speed_up > 0.0 {
                    "#ff44be"
                } else if z.poison > 0.0 {
                    "#91ed43"
                } else {
                    "#7ee4ff"
                });
                self.marker(p, r * 1.27, c, false, t);
                for j in 0..5 {
                    let a = t * 6.0 + j as f32 * TAU / 5.0;
                    let h = (t * 1.6 + j as f32 * 0.23).rem_euclid(1.0);
                    let point = p + v(a.sin() * r, 0.3 + h, a.cos() * r);
                    self.add(
                        CHIP,
                        point,
                        v(0.063, 0.14, 0.05),
                        c,
                        rot(a, t, a * 0.5),
                        0.95 - h * 0.45,
                    );
                    if z.burn > 0.0 {
                        self.fade(GLOW, point, Vec3::splat(0.18), c, 0.2 * (1.0 - h));
                    }
                }
            }
        }
    }
}

impl Props {
    pub fn new() -> Self {
        let mut meshes = decode(include_bytes!("../assets/props.gz")).meshes;
        debug_assert_eq!(meshes.len(), TRAP_LEAF);
        meshes.push(trap::leaf());
        meshes.push(area::pool_mesh());
        Self::with_meshes(meshes)
    }

    // The renderer uploads meshes once. A round transition only resets
    // simulation-dependent state, including the original particle seed.
    pub fn reset(&mut self) {
        *self = Self::with_meshes(std::mem::take(&mut self.meshes));
    }

    fn with_meshes(meshes: Vec<Mesh>) -> Self {
        let mut rng = 954;
        let dust = (0..220)
            .map(|_| Dust {
                pos: v(
                    rand(&mut rng) * 2. - 1.,
                    rand(&mut rng) * 12.0,
                    rand(&mut rng) * 2. - 1.,
                ),
                phase: rand(&mut rng) * TAU,
                size: 0.012 + rand(&mut rng) * 0.027,
            })
            .collect();
        Self {
            meshes,
            scratch: Vec::with_capacity(1200),
            dust,
            effects: Vec::new(),
            cast_left: 0.,
            particles: Vec::new(),
            harpoons: HashMap::new(),
            muzzles: HashMap::new(),
            previous_muzzles: HashMap::new(),
            paired_muzzles: HashMap::new(),
            shield_emitters: HashMap::new(),
            hive_mounts: HashMap::new(),
            shells: Vec::new(),
            keg_rotations: HashMap::new(),
            projectiles: HashMap::new(),
            kegs: HashMap::new(),
            mortar_origins: HashMap::new(),
            rng,
        }
    }

    fn cable_owner(game: &Game, e: &Event) -> Option<u64> {
        if e.kind != "beam" || e.style != "sniper" {
            return None;
        }
        if let Some(id) = e.actor {
            if id == 0 {
                return (game.hero.id == "mergulhador"
                    && (game.cable_point().is_some() || !e.gun && game.player.tow_left > 0.))
                    .then_some(0);
            }
            return game
                .enemies
                .iter()
                .chain(game.allies.iter())
                .find(|z| {
                    z.id == id
                        && z.kind == "mergulhador"
                        && z.hp > 0.
                        && z.tow_left > 0.
                        && z.tow_target.is_some()
                })
                .map(|z| z.id);
        }
        if e.gun {
            return None;
        }
        let matches = |center: Vec3, feet: Vec3, target: Vec3| {
            center.distance(e.a) < 1.6
                && broto_sim::space::flat(target - feet)
                    .normalize_or_zero()
                    .dot(broto_sim::space::flat(e.b - feet).normalize_or_zero())
                    > 0.94
                && broto_sim::space::dist(e.b, feet) + 0.15 >= broto_sim::space::dist(target, feet)
        };
        let player = game
            .player
            .tow_target
            .filter(|&target| {
                game.hero.id == "mergulhador"
                    && game.player.tow_left > 0.
                    && matches(game.eye(), game.player.pos, target)
            })
            .map(|_| (0, game.eye().distance(e.a)));
        game.enemies
            .iter()
            .chain(game.allies.iter())
            .filter(|z| z.kind == "mergulhador" && z.hp > 0. && z.tow_left > 0.)
            .filter_map(|z| {
                z.tow_target
                    .filter(|&target| matches(z.center(), z.pos, target))
                    .map(|_| (z.id, z.center().distance(e.a)))
            })
            .chain(player)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    fn event(&mut self, game: &Game, e: &Event, muzzle: Vec3) {
        let kind = e.kind.as_str();
        if kind == "cast" {
            if e.actor.unwrap_or(0) == 0 && e.name == game.hero.id {
                self.cast_left = cast::DURATION;
            }
            return;
        }
        if self.projectile_event(game, e, muzzle) {
            return;
        }
        if self.harpoon_event(game, e, muzzle) {
            return;
        }
        let default = if kind == "kill" {
            "#88dfa6"
        } else if e.head {
            "#ffce26"
        } else {
            "#c6ff6e"
        };
        let c = color(if e.color.is_empty() {
            default
        } else {
            &e.color
        });
        let actor = e.actor.or_else(|| e.gun.then_some(0));
        let weapon = kind == "beam"
            && (actor.is_some()
                || matches!(e.style.as_str(), "seed" | "shell_return" | "keg_splinter"));
        if matches!(
            kind,
            "beam" | "ring" | "explosion" | "slash" | "bite" | "clash" | "support_pulse"
        ) && (weapon || matches!(kind, "slash" | "bite" | "clash") || self.effects.len() < 96)
        {
            let ttl = match kind {
                "support_pulse" => 0.67,
                "slash" if e.name == "ferreiro" => 0.26,
                "slash" => 0.21,
                "clash" => 0.235,
                "bite" => 0.20,
                "explosion" if e.style == "shard" => 0.36,
                "explosion" if e.style == "mortar" => 0.54,
                "explosion" => 0.57,
                "ring" if e.style == "shell_heat" => 0.29,
                "ring" => 0.44,
                _ if weapon => match e.style.as_str() {
                    "fire" | "barrel" => 0.22,
                    "chord" => 0.305,
                    "windblade" => 0.22,
                    "sniper" => 0.25,
                    "scatter" | "pellet" | "fan" | "spike" => 0.185,
                    _ => 0.227,
                },
                _ => match e.style.as_str() {
                    "fire" => 0.26,
                    "spark" => 0.17,
                    "sniper" => 0.20,
                    _ => 0.11,
                },
            };
            // Freeze the arc at the contact pose. Clip every segment against
            // real cover so a slash cannot misleadingly appear behind a wall.
            let mut sweep = Vec::new();
            if kind == "ring" && e.style == "boiler_vent" {
                sweep = powers::steam_jets(game, e);
            } else if kind == "slash" {
                let reach = if e.name == "shadow_cut" {
                    e.r
                } else {
                    e.r * 0.79
                };
                for j in 0..=18 {
                    let u = j as f32 / 9. - 1.;
                    let angle = e.value * u * if e.n == 1 { -1. } else { 1. };
                    let dir = (Quat::from_rotation_y(angle) * e.a + Vec3::Y * (-0.05 + u * 0.10))
                        .normalize_or_zero();
                    let distance = broto_sim::space::wall_distance(
                        &game.world.obstacles,
                        e.pos,
                        dir,
                        reach,
                        0.,
                    );
                    sweep.push(e.pos + dir * (distance - 0.045).max(0.));
                }
            }
            let device = weapon
                && e.id != 0
                && actor.is_none()
                && game.clear_from_defense(e.id, e.a, e.b, 0.);
            let origin = if kind == "beam" && !device {
                self.weapon_origin(game, actor, e.a, e.b, muzzle)
            } else {
                e.a
            };
            if weapon && matches!(e.style.as_str(), "chord" | "fire") && e.r > 0. {
                sweep = soundwave::cone_rim(game, origin, e);
            } else if kind == "ring" && e.style == "shell_heat" {
                sweep = game.shell_front(e.a, e.b - e.a, e.r);
            }
            let style = if weapon && e.style == "seed" && actor == Some(0) {
                &game.hero.id
            } else if weapon && e.style == "medico" && e.color == "#80ffc1" {
                // give_aid uses this fixed tint for both teams, unlike a damaging round.
                "healing"
            } else if kind == "slash" {
                &e.name
            } else {
                &e.style
            };
            self.effects.push(Effect {
                sweep,
                kind: e.kind.clone(),
                style: style.into(),
                pos: e.pos,
                a: origin,
                b: e.b,
                shot_direction: (e.b - e.a).normalize_or_zero(),
                color: c,
                radius: e.r.max(0.05),
                life: ttl,
                ttl,
                phase: rand(&mut self.rng) * TAU,
                weapon,
                device,
                missed: e.missed,
                shooter: actor,
                keg_rotation: actor.and_then(|id| self.keg_rotations.get(&id).copied()),
            });
        }
        if matches!(kind, "kill" | "burst" | "explosion" | "damage")
            && !(kind == "explosion" && matches!(e.style.as_str(), "mortar" | "shard"))
        {
            let heavy = matches!(kind, "kill" | "explosion");
            let n = if e.n > 0 {
                e.n
            } else if e.source == "dot" {
                1
            } else if heavy {
                24
            } else {
                4
            };
            for i in 0..n {
                if self.particles.len() >= 420 {
                    break;
                }
                let a = rand(&mut self.rng) * TAU;
                let speed = (if heavy { 8.0 } else { 3.7 }) * rand(&mut self.rng);
                let smoke = heavy && i % 4 == 0;
                let ttl = (if smoke {
                    0.55
                } else if heavy {
                    0.32
                } else {
                    0.15
                }) + rand(&mut self.rng) * 0.22;
                let size = (if smoke {
                    0.18
                } else if heavy {
                    0.102
                } else {
                    0.052
                }) * (0.5 + rand(&mut self.rng));
                self.particles.push(Particle {
                    pos: e.pos,
                    velocity: v(
                        a.sin() * speed,
                        (if heavy { 7.0 } else { 3.0 }) * rand(&mut self.rng),
                        a.cos() * speed,
                    ),
                    color: if smoke {
                        color("#8c7769").lerp(c, 0.25)
                    } else if i % 4 == 0 {
                        color("#fff3b1")
                    } else {
                        c
                    },
                    size,
                    life: ttl,
                    ttl,
                    angle: a,
                    smoke,
                });
            }
        }
    }

    fn fx(&mut self, draw: &mut DrawList, game: &Game, dt: f32, view: EffectView) {
        let reduced = view.simple();
        for e in &mut self.effects {
            let f = (e.life / e.ttl).clamp(0.0, 1.0);
            let u = 1.0 - f;
            if e.weapon {
                // The flash rides the moving weapon briefly. The trace keeps
                // its original contact even if the shooter turns or dies.
                let muzzle = e.shooter.and_then(|id| {
                    let point = self
                        .paired_muzzles
                        .get(&id)
                        .map(|pair| {
                            pair[usize::from(
                                pair[1].distance_squared(e.a) < pair[0].distance_squared(e.a),
                            )]
                        })
                        .or_else(|| self.muzzles.get(&id).copied())?;
                    let reach = if id == 0 {
                        0.125
                    } else if matches!(e.style.as_str(), "launch" | "fire") {
                        0.81
                    } else {
                        0.36
                    };
                    (point.distance_squared(e.a) < reach).then_some(point)
                });
                draw.weapon_effect(game, e, f, view, muzzle);
            } else if e.kind == "support_pulse" {
                draw.support_pulse(game, e, u, view);
            } else if e.kind == "bite" {
                // The external rig already closes its own jaws around the target.
                if view.first_person && e.shooter == Some(0) {
                    draw.close_attack(game, e, f, view.reduced_motion);
                }
            } else if matches!(e.kind.as_str(), "slash" | "clash") {
                draw.close_attack(game, e, f, reduced);
            } else if draw.power_impact(game, e, f, reduced) {
                // The impact geometry is supplied by the corresponding power.
            } else if matches!(e.kind.as_str(), "ring" | "explosion") {
                draw.scatter(game, e, f, reduced);
            } else if e.style == "spark" {
                let mut last = e.a;
                let amplitude = (e.a.distance(e.b) * 0.052).min(0.19);
                for j in 1..=8 {
                    let along = j as f32 / 8.;
                    let mut point = e.a.lerp(e.b, along);
                    if j < 8 {
                        let a = e.phase + u * 22.0 + j as f32 * 2.4;
                        point += v(a.sin(), (a * 1.8).cos(), (a * 2.1).sin())
                            * (amplitude * (along * TAU * 0.5).sin());
                    }
                    draw.line(last, point, 0.026 * f, e.color, 0.79 * f);
                    draw.line(last, point, 0.009, Vec3::ONE, 0.9 * f);
                    last = point;
                }
            } else if e.style == "fire" {
                for j in 0..8 {
                    let a = e.a.lerp(e.b, (u + j as f32 * 0.05).min(1.0));
                    let s = 0.09 + 0.56 * u + 0.06 * j as f32;
                    let angle = e.phase + j as f32 * 2.2 + u * 4.0;
                    let p = a + v(0.44 * angle.sin() * u, u * u, 0.42 * angle.cos() * u);
                    draw.fade(
                        CLOUD,
                        p,
                        v(s, s * 0.87, s),
                        color(if j % 3 == 0 { "#ffc037" } else { "#ff6222" }),
                        0.54 * f,
                    );
                    draw.fade(GLOW, a, Vec3::splat(s * 0.72), color("#ffbb38"), 0.38 * f);
                }
            } else {
                let r = match e.style.as_str() {
                    "sniper" => 0.065,
                    "pellet" => 0.016,
                    _ => 0.029,
                };
                let a = e.a.lerp(e.b, u * 0.88);
                let b = e.a.lerp(e.b, (0.59 + u).min(1.0));
                draw.line(a, b, r * (f + 0.13), e.color, 0.95 * f);
                draw.line(a, b, r * 0.31, Vec3::ONE, 0.72 * f);
                draw.fade(GLOW, b, Vec3::splat(r * 3.3), e.color, 0.5 * f);
            }
            e.life -= dt;
        }
        self.effects.retain(|e| e.life > 0.0);
        for p in &mut self.particles {
            let f = (p.life / p.ttl).clamp(0.0, 1.0);
            p.pos += p.velocity * dt;
            p.velocity.y -= dt * if p.smoke { 3.0 } else { 12.0 };
            if p.smoke {
                let s = p.size * (1.0 + 2.1 * (1.0 - f));
                draw.fade(CLOUD, p.pos, v(s, s * 1.3, s), p.color, 0.32 * f);
            } else {
                if p.pos.y < 0.08 && p.velocity.y < 0.0 {
                    p.pos.y = 0.08;
                    p.velocity.y *= -0.27;
                    p.velocity.x *= 0.55;
                    p.velocity.z *= 0.55;
                }
                let s = p.size * f;
                draw.add(
                    CHIP,
                    p.pos,
                    v(s, s * 1.6, s),
                    p.color,
                    rot(p.angle + p.life * 12.0, p.velocity.y, p.velocity.x),
                    f.min(0.98) * 1.02,
                );
            }
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0 && p.pos.y > -0.3);
    }

    fn weather(&self, draw: &mut DrawList, map: &str, world: &broto_sim::Map, t: f32) {
        let hues: &[&str] = match map {
            "deserto" => &["#ffcf8b", "#ffe4b7"],
            "neve" => &["#ffffff", "#d8f5ff"],
            "neon" => &["#7dd8ff", "#7574cc"],
            "farol" => &["#fff4c4", "#bdefff"],
            "ruinas" => &["#daee79", "#fff1c5"],
            "vulcao" => &["#ffc040", "#ff4b24"],
            "fungos" => &["#ef85ff", "#68fff6"],
            "fazenda" => &["#ffe589", "#fbe4be"],
            "canais" => &["#ffc5ed", "#ff9ccf"],
            "porto" => &["#fff0cd", "#e1edff"],
            "outono" => &["#ff8636", "#ffc34e", "#ff452c"],
            _ => &["#fff1ad", "#fffadb", "#ff9d66"],
        };
        let (count, speed, drift) = match map {
            "neon" => (self.dust.len(), -11., 0.),
            "neve" => (self.dust.len(), -1.45, 1.2),
            "vulcao" => (self.dust.len(), 1.05, 0.48),
            "fungos" => (self.dust.len(), 0.35, 0.65),
            "canais" => (120, -0.85, 1.35),
            "outono" => (120, -1.15, 1.85),
            "deserto" => (68, -0.22, 3.2),
            "farol" | "porto" => (68, -0.62, 2.4),
            "fazenda" => (68, -0.54, 1.8),
            "ruinas" => (68, -0.28, 0.85),
            _ => (68, -0.46, 1.4),
        };
        let [half_x, half_z] = world.half;
        for (i, a) in self.dust.iter().take(count).enumerate() {
            let rate = 0.8 + 10. * a.size;
            let phase = a.phase + t * rate;
            let (sway, bank) = (phase * 0.85 + a.phase).sin_cos();
            let lift = match map {
                "canais" | "outono" => 0.24 * sway * bank,
                "fungos" => 0.33 * sway,
                _ => 0.,
            };
            let y = (a.pos.y + speed * rate * t + lift).rem_euclid(12.);
            let mut p = v(
                a.pos.x * half_x + drift * sway,
                y,
                a.pos.z * half_z + drift * 0.45 * bank,
            );
            let s = a.size;
            let (shape, turn, alpha) = match map {
                "neon" => {
                    // Keep the streak aligned with the wind throughout the fall.
                    p.x -= p.y * 0.09;
                    p.z += p.y * 0.18;
                    (v(s * 0.65, 0.32, s * 0.65), rot(0.18, 0., 0.09), 0.55)
                }
                "canais" | "outono" => {
                    // Tilt into each change of direction, then dip on the backswing.
                    let length = if map == "canais" { 2.35 } else { 3.45 };
                    (
                        v(1.8, 0.34, length) * s,
                        rot(0.42 * sway, phase * 0.58, 0.87 * bank),
                        0.86,
                    )
                }
                "neve" => (v(1.1, 0.55, 1.) * s, rot(phase, a.phase, bank), 0.85),
                "fungos" => (Vec3::splat(s * 1.2), Quat::IDENTITY, 0.66 + 0.18 * bank),
                "vulcao" => {
                    let heat = 1. - 0.045 * y;
                    (
                        v(0.85, 1.65, 0.75) * s * heat,
                        rot(0.42 * sway, phase, 0.53 * bank),
                        0.89 * heat,
                    )
                }
                "deserto" => (v(1.65, 0.55, 0.78) * s, rot(0., 0.3 * bank, 0.), 0.62),
                "fazenda" => (v(0.78, 1.7, 0.54) * s, rot(phase, a.phase, sway), 0.76),
                _ => (v(1., 1.12, 0.78) * s, rot(phase, t * 0.5, bank), 0.76),
            };
            let opacity = alpha * weather_visibility(world, p);
            if opacity > 0.004 {
                draw.add(CHIP, p, shape, color(hues[i % hues.len()]), turn, opacity);
            }
        }
    }

    pub fn recycle(&mut self, mut frame: Vec<Instance>) {
        frame.clear();
        self.scratch = frame;
    }

    pub fn frame(
        &mut self,
        g: &Game,
        dt: f32,
        events: &[Event],
        muzzle: Vec3,
        reduced: bool,
    ) -> Vec<Instance> {
        self.frame_in_view(g, dt, events, muzzle, EffectView::external(reduced))
    }

    pub fn frame_in_view(
        &mut self,
        g: &Game,
        dt: f32,
        events: &[Event],
        muzzle: Vec3,
        view: EffectView,
    ) -> Vec<Instance> {
        let reduced = view.simple();
        self.set_muzzle(0, muzzle);
        for e in events {
            self.event(g, e, muzzle);
        }
        self.track_visible_projectiles(g, muzzle);
        self.release_shells(g, events, reduced);
        self.track_kegs(g, muzzle);
        self.track_mortar_origins(g, muzzle);
        let mut draw = DrawList(std::mem::take(&mut self.scratch));
        let t = g.scene_time();
        draw.objective(g, t);
        draw.actors(g, t, reduced);
        self.draw_harpoons(&mut draw, g, muzzle, reduced);
        draw.fields(g, t, reduced, &self.kegs);
        draw.orchard(g, t, view, &self.muzzles);
        draw.vanguard(g, t, reduced, &self.hive_mounts);
        self.hive_mounts.clear();
        draw.artifacts(g, t, view, &self.shield_emitters);
        self.shield_emitters.clear();
        draw.power_fields(g, t, reduced, &self.mortar_origins);
        draw.bullets(g, t, view, &mut self.projectiles);
        self.projectiles
            .retain(|id, _| g.bullets.iter().any(|b| b.id == *id));
        if !reduced {
            self.weather(&mut draw, &g.config.map, &g.world, t);
        }
        self.draw_shells(&mut draw, g, dt.min(0.1), reduced);
        if self.cast_left > 0. {
            draw.cast(g, muzzle, self.cast_left, view);
            self.cast_left -= dt.min(0.1);
        }
        self.fx(&mut draw, g, dt.min(0.1), view);
        draw.0
    }
}

impl Default for Props {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_fades_at_both_ends_of_the_cycle_and_outside_doors() {
        let mut layout = broto_sim::data().maps[0].clone();
        layout.rooms.truncate(1);
        let world = &layout;
        let room = &world.rooms[0];
        let wall = room.center().with_y(3.) + Vec3::X * (room.w * 0.5);
        assert!(weather_visibility(world, wall) < 0.001);
        let outside = weather_visibility(world, wall + Vec3::X * 0.5);
        assert!((outside - 0.5).abs() < 0.001);
        let open = wall + Vec3::X * 1.5;
        for y in [0., 12.] {
            assert_eq!(weather_visibility(world, open.with_y(y)), 0.);
        }
        for y in [0.5, 11.5] {
            assert_eq!(weather_visibility(world, open.with_y(y)), 0.5);
        }
        assert_eq!(weather_visibility(world, open.with_y(6.)), 1.);
    }

    #[test]
    fn petals_fall_while_spores_and_embers_rise() {
        let mut world = broto_sim::data().maps[0].clone();
        world.rooms.clear();
        let mut props = Props::with_meshes(Vec::new());
        props.dust.truncate(1);
        props.dust[0].pos.y = 4.;
        let mut draw = DrawList(Vec::new());
        for map in ["canais", "outono", "fungos", "vulcao"] {
            draw.0.clear();
            props.weather(&mut draw, map, &world, 0.);
            props.weather(&mut draw, map, &world, 1.);
            let p = draw.0[0].transform.w_axis;
            let q = draw.0[1].transform.w_axis;
            assert_eq!(q.y > p.y, matches!(map, "fungos" | "vulcao"));
            assert!(p.x != q.x || p.z != q.z);
        }
    }

    #[test]
    fn weather_respects_shelter_and_the_particle_budget_in_every_layout() {
        let props = Props::with_meshes(Vec::new());
        let mut draw = DrawList(Vec::new());
        for world in broto_sim::data().arenas() {
            let map = world.id.rsplit('-').next().unwrap();
            let limit = match map {
                "neon" | "neve" | "fungos" | "vulcao" => 220,
                "canais" | "outono" => 120,
                _ => 68,
            };
            for t in [0., 1.5, 37.] {
                draw.0.clear();
                props.weather(&mut draw, map, world, t);
                assert!((1..=limit).contains(&draw.0.len()));
                for item in &draw.0 {
                    let p = item.transform.w_axis.truncate();
                    assert!(item.is_particle() && item.transform.is_finite());
                    assert!(world.rooms.iter().all(|r| !r.inside(p)), "{}", world.id);
                }
            }
        }
    }

    #[test]
    fn recycling_a_frame_keeps_storage_and_clears_old_instances() {
        let game = Game::new(broto_sim::Config::default(), 5);
        let mut props = Props::new();
        let seed = props.rng;
        let first = props.frame(&game, 0., &[], game.eye(), false);
        let count = first.len();
        assert!(count > 0);
        let buffer = first.as_ptr();
        props.recycle(first);
        let again = props.frame(&game, 0., &[], game.eye(), false);
        assert_eq!(again.len(), count);
        assert_eq!(again.as_ptr(), buffer);

        let meshes = props.meshes.as_ptr();
        props.rng = 0;
        props.reset();
        assert_eq!(props.meshes.as_ptr(), meshes);
        assert_eq!(props.rng, seed);
        assert!(props.muzzles.is_empty());
    }

    #[test]
    fn terrace_fields_translate_the_complete_effect() {
        let mut game = Game::new(broto_sim::Config::default(), 5);
        for kind in ["danger", "keg", "peel", "swarm"] {
            game.fields = vec![broto_sim::Field {
                kind: kind.into(),
                r: 4.,
                life: 1.,
                max: 2.,
                color: "#ffaa22".into(),
                ..Default::default()
            }];
            let mut ground = DrawList(Vec::new());
            let mut high = DrawList(Vec::new());
            ground.fields(&game, 1., false, &HashMap::new());
            game.fields[0].pos.y = 3.25;
            high.fields(&game, 1., false, &HashMap::new());
            assert!(ground.0.len() > 3);
            assert_eq!(ground.0.len(), high.0.len());
            for (a, b) in ground.0.iter().zip(high.0.iter()) {
                let dy = b.transform.w_axis.y - a.transform.w_axis.y;
                assert!((dy - 3.25).abs() < 0.001, "{kind} offset {dy}");
            }
        }
    }

    #[test]
    fn cast_warning_and_shadow_follow_the_ground() {
        let mut game = Game::new(broto_sim::Config::default(), 5);
        game.world.walkable.clear();
        game.world.obstacles.clear();
        let mut list = DrawList(Vec::new());
        let origin = v(4., 0., -2.);
        list.popcorn_warning(&game, origin, broto_sim::MILHO_PREPARE * 0.5);
        assert_eq!(list.0[0].mesh, RING);
        assert!((list.0[0].transform.x_axis.length() - broto_sim::MILHO_RADIUS).abs() < 0.001);
        assert!(
            list.0[0]
                .transform
                .transform_point3(Vec3::ZERO)
                .distance(origin + Vec3::Y * 0.136)
                < 0.001
        );
        list.0.clear();
        list.shadow_on(v(4., 2.2, -2.), 0.85, 2.2);
        assert!(list
            .0
            .iter()
            .all(|i| i.transform.transform_point3(Vec3::ZERO).y > 2.2));
        assert!((list.0[0].transform.x_axis.length() - 0.85 * 1.06).abs() < 0.001);
    }
}
