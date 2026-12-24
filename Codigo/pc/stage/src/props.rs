use crate::track::{rail_frame, AXLE_OFFSET, GAUGE, TOP, WHEEL_RADIUS};
use crate::{decode, srgb, Mesh};
use broto_sim::{Event, Game};
use glam::{EulerRot, Mat4, Quat, Vec3};
use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, TAU},
};
mod orchard;
mod vanguard;
mod artifacts;
mod mint;
mod harpoon;
mod impact;
mod munitions;
mod powers;
mod shells;
mod shots;
mod soundwave;
mod strikes;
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

pub struct Props {
    pub meshes: Vec<Mesh>,
    scratch: Vec<Instance>,
    dust: Vec<Dust>,
    effects: Vec<Effect>,
    particles: Vec<Particle>,
    harpoons: HashMap<u64, harpoon::Harpoon>,
    muzzles: HashMap<u64, Vec3>,
    previous_muzzles: HashMap<u64, Vec3>,
    paired_muzzles: HashMap<u64, [Vec3; 2]>,
    sentry_muzzles: HashMap<u64, [Vec3; 2]>,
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

    fn harvest_basket(&mut self, g: &Game, time: f32) {
        let mission = &g.mission;
        let sealing = mission.harvest_sealing();
        let tint = if sealing && mission.blocked {
            "#ff7861"
        } else if sealing && mission.close {
            "#b7ed65"
        } else {
            "#ffd448"
        };
        let tone = color(tint);
        let p = g.core.pos;
        let radius = if sealing { 3.25 } else { 2.65 };
        self.marker(p, radius, tone, false, time);
        self.shadow(p, 1.08);
        if sealing {
            // Keep the protection indicator on the soil, so both the basket
            // and approaching enemies remain visible at eye level. Softly
            // fill the progress marks as protection time accumulates.
            self.fade(
                DISC,
                p + Vec3::Y * 0.130,
                v(radius, 1.0, radius),
                tone,
                0.06,
            );
            let progress = mission.harvest_progress().clamp(0.0, 1.0);
            for i in 0..24 {
                let angle = i as f32 * TAU / 24.0;
                let q = Quat::from_rotation_y(angle);
                let filled = (progress * 24.0 - i as f32).clamp(0.0, 1.0);
                self.add(
                    PLUS,
                    p + q * v(0.0, 0.152, radius - 0.23),
                    v(0.58, 0.022, 0.065),
                    tone,
                    q,
                    0.20 + 0.80 * filled,
                );
            }
        }

        // A shallow, open wicker basket leaves the contents visible. The
        // tapered staves end under the hoops. A raised bed of straw supports
        // each seed high enough to peek out above the rim.
        let at = |h: f32| p + Vec3::Y * h;
        self.draw(TUBE, at(0.17), v(0.61, 0.16, 0.61), "#87552d");
        self.draw(TUBE, at(0.255), v(0.57, 0.037, 0.57), "#bc8546");
        self.draw(TUBE, at(0.43), v(0.59, 0.34, 0.59), "#b98b4d");
        for i in 0..16 {
            let a = i as f32 * TAU / 16.0;
            let q = Quat::from_rotation_y(a);
            self.spin(
                BOX,
                p + q * v(0.0, 0.48, 0.68),
                v(0.255, 0.49, 0.075),
                if i % 2 == 0 { "#dba052" } else { "#ca8b41" },
                q * Quat::from_rotation_x(0.34),
            );
        }
        self.draw(TORUS, at(0.29), v(0.61, 0.26, 0.61), "#986433");
        // One, two or three rattan bands distinguish the successive baskets.
        let bands = match mission.harvest_letter() {
            'B' => 2,
            'C' => 3,
            _ => 1,
        };
        for i in 0..bands {
            let y = 0.42 + i as f32 * 0.085;
            let r = 0.68 + (y - 0.48) * 0.34;
            self.draw(TORUS, at(y), v(r, 0.23, r), "#a46a34");
        }
        self.draw(TORUS, at(0.72), v(0.78, 0.36, 0.78), "#9d642f");
        self.draw(TORUS, at(0.753), v(0.78, 0.20, 0.78), "#f4ce8a");
        self.draw(TORUS, at(0.69), v(0.765, 0.095, 0.765), tint);

        // Each deposited seed takes a fixed slot in the current basket. No
        // levitating glow or particles obscure the number of stored seeds.
        let count = mission
            .delivered
            .saturating_sub(mission.captured * 5)
            .min(5);
        for i in 0..count {
            let a = i as f32 * TAU / 5.0;
            let pos = p + v(
                a.sin() * 0.39,
                0.80 + 0.025 * (a * 2.0).cos(),
                a.cos() * 0.39,
            );
            self.seed_body(pos, 0.215, rot(0.12, a, 0.10));
        }
    }

    fn objective(&mut self, g: &Game, time: f32, sentries: &HashMap<u64, [Vec3; 2]>) {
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
        } else if mode == "colheita" && g.mission.captured < 3 {
            self.harvest_basket(g, time);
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
                    let muzzle = sentries.get(&t.id).map_or_else(
                        || t.muzzle(t.fired_side),
                        |pair| pair[usize::from(t.fired_side > 0.)],
                    );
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
            if let Some(support) = d.kind.support() {
                if d.turret.is_none() {
                    self.shadow_on(d.pos, 0.67, d.pos.y);
                    let k = d.pulse_age / 0.85;
                    if k < 1. {
                        let r = 0.5 + support.radius() * k;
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
                        let r = 0.45 + (broto_sim::THORN_RADIUS - 0.45) * k;
                        self.fade(
                            RING,
                            d.pos + Vec3::Y * 0.09,
                            v(r, 1., r),
                            color(d.kind.color()),
                            0.7 * (1. - k),
                        );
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
        for o in &g.drops {
            let p = o.pos;
            self.marker(p, 0.38, color("#ffdf44"), false, time);
            self.seed(
                v(p.x, 0.52 + 0.08 * (time * 3.18 + o.id as f32).sin(), p.z),
                0.26,
                time + o.id as f32 * 0.2,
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
            if powers::custom_field(&f.kind)
                || f.kind == "pulse"
                || (f.kind == "warning"
                    && f.owner != 0
                    && !g
                        .enemies
                        .iter()
                        .any(|z| z.id == f.owner && z.hp > 0.0 && z.wind > 0. && !z.boss_melee))
            {
                continue;
            }
            let p = f.pos;
            let c = color(&f.color);
            let radius = if f.kind == "mine" { 0.46 } else { f.r };
            let progress = (1.0 - f.life / f.max.max(0.01)).clamp(0.0, 1.0);
            let warn = matches!(f.kind.as_str(), "danger" | "spires" | "warning");
            let edge = if f.bot_side == Some(false) {
                color("#ff5835")
            } else if f.bot_side == Some(true) {
                color("#58ffdf")
            } else {
                c
            };
            self.marker(p, radius, edge, true, t);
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
                self.keg(g, f, t, reduced, kegs.get(&f.id));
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
                    Quat::from_rotation_y(t * 1.2),
                );
                self.draw(
                    LIGHT,
                    v(p.x, p.y + 0.51, p.z),
                    v(0.086, 0.07, 0.086),
                    if (t * 9.0).sin() > 0.0 {
                        "#ff552f"
                    } else {
                        "#fff794"
                    },
                );
            } else {
                for j in 0..13 {
                    let j = j as f32;
                    let a = j * 2.4 + t * 0.7;
                    let h = (j * 0.27 + t).rem_euclid(1.0);
                    let s = match f.kind.as_str() {
                        "mist" => 0.96,
                        "fire" => 0.43,
                        _ => 0.17,
                    };
                    let point = v(
                        p.x + a.sin() * radius * 0.87,
                        p.y + h * 0.89,
                        p.z + a.cos() * radius * 0.87,
                    );
                    self.fade(CLOUD, point, v(s, s * 1.42, s), c, 0.35 * (1.0 - h));
                    if f.kind == "fire" || f.kind == "acid" {
                        self.fade(GLOW, point, Vec3::splat(s * 0.66), c, 0.25);
                    }
                }
            }
        }
    }

    fn bullets(
        &mut self,
        g: &Game,
        t: f32,
        reduced: bool,
        projectiles: &mut HashMap<u64, ProjectileVisual>,
    ) {
        for b in &g.bullets {
            let c = color(broto_sim::shot_color(&b.kind));
            let s = b.size;
            let visual = projectiles.get_mut(&b.id);
            let pos = visual
                .as_ref()
                .map_or(b.pos, |shot| shot.position(g, b.pos, b.bounced));
            let tail = visual.as_ref().map_or_else(
                || shots::clipped_end(g, pos, pos - b.v * 0.058),
                |shot| shot.tail(g, b, pos),
            );
            let direction = visual.as_ref().map_or_else(
                || b.v.normalize_or(Vec3::Y),
                |shot| shot.direction(g, b, pos),
            );
            let q = Quat::from_rotation_arc(Vec3::Y, direction);
            let keg = visual
                .as_ref()
                .and_then(|shot| shot.thrown_barrel(b, reduced));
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
            if let Some(shot) = visual {
                shot.last = b.pos;
            }
            let trail = if b.team_owner.is_some() {
                color(if b.enemy { "#ff946a" } else { "#6dffdb" })
            } else {
                c
            };
            if b.kind == "bomba" {
                let (rotation, radius) = keg.unwrap_or_else(|| {
                    (
                        q * Quat::from_rotation_x(if reduced { 0. } else { t * 9. }),
                        s,
                    )
                });
                self.barrel(pos, rotation, radius, t);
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
                self.shot_line(tail, pos, width, trail, 0.58);
                self.shot_line(tail.lerp(pos, 0.55), pos, width * 0.42, pale, 0.71);
            } else {
                self.shot_line(tail, pos, (s * 0.32).min(0.055), trail, 0.78);
                self.shot_line(
                    tail.lerp(pos, 0.55),
                    pos,
                    (s * 0.15).min(0.024),
                    Vec3::ONE,
                    0.90,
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
        Self::with_meshes(decode(include_bytes!("../assets/props.gz")).meshes)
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
                    rand(&mut rng) * 52.0 - 26.0,
                    rand(&mut rng) * 12.0,
                    rand(&mut rng) * 52.0 - 26.0,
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
            particles: Vec::new(),
            harpoons: HashMap::new(),
            muzzles: HashMap::new(),
            previous_muzzles: HashMap::new(),
            paired_muzzles: HashMap::new(),
            sentry_muzzles: HashMap::new(),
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
        let weapon = kind == "beam" && (actor.is_some() || e.style == "seed");
        if matches!(
            kind,
            "beam" | "ring" | "explosion" | "slash" | "bite" | "clash"
        ) && (weapon || matches!(kind, "slash" | "bite" | "clash") || self.effects.len() < 96)
        {
            let ttl = match kind {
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
            if kind == "slash" {
                for j in 0..=18 {
                    let u = j as f32 / 9. - 1.;
                    let angle = e.value * u * if e.n == 1 { -1. } else { 1. };
                    let dir = (Quat::from_rotation_y(angle) * e.a + Vec3::Y * (-0.05 + u * 0.10))
                        .normalize_or_zero();
                    let distance = broto_sim::space::wall_distance(
                        &game.world.obstacles,
                        e.pos,
                        dir,
                        e.r * 0.79,
                        0.,
                    );
                    sweep.push(e.pos + dir * (distance - 0.045).max(0.));
                }
            }
            let device = weapon
                && e.id != 0
                && actor.is_none()
                && game.clear_from_defense(e.id, e.a, e.b, 0.);
            let sentry = if device && !e.name.is_empty() {
                self.sentry_muzzles.get(&e.id)
            } else {
                None
            };
            let origin = if let Some(pair) = sentry {
                let bore = pair[usize::from(e.value > 0.)];
                if game.clear_from_defense(e.id, e.a, bore, 0.)
                    && game.clear_from_defense(e.id, bore, e.b, 0.)
                {
                    bore
                } else {
                    e.a
                }
            } else if kind == "beam" {
                self.weapon_origin(game, actor, e.a, e.b, muzzle)
            } else {
                e.a
            };
            if weapon && matches!(e.style.as_str(), "chord" | "fire") && e.r > 0. {
                sweep = soundwave::cone_rim(game, origin, e);
            } else if kind == "ring" && e.style == "shell_heat" {
                sweep = game.shell_front(e.a, e.b-e.a, e.r);
            }
            let style = if weapon && e.style == "seed" && (actor == Some(0) || sentry.is_some()) {
                if sentry.is_some() {
                    e.name.as_str()
                } else {
                    &game.hero.id
                }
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

    fn fx(&mut self, draw: &mut DrawList, game: &Game, dt: f32, reduced: bool) {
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
                draw.weapon_effect(game, e, f, reduced, muzzle);
            } else if matches!(e.kind.as_str(), "bite" | "slash" | "clash") {
                draw.close_attack(game, e, f, reduced);
            } else if draw.power_impact(game, e, f, reduced) {
                // The impact geometry is supplied by the corresponding power.
            } else if matches!(e.kind.as_str(), "ring" | "explosion") {
                let r = e.radius * (1.0 - f * f) + 0.08;
                let p = e.pos + Vec3::Y * (0.10 * u + 0.03);
                draw.fade(RING, p, v(r, 1.0, r), e.color, f);
                draw.fade(
                    RING,
                    p + Vec3::Y * 0.08,
                    v(r * 0.83, 1.0, r * 0.83),
                    e.color,
                    f * 0.7,
                );
                if e.kind == "explosion" && f > 0.16 {
                    let w = r * 0.55;
                    draw.fade(GLOW, e.pos, v(w, w * 0.7, w), e.color, 0.48 * f);
                    draw.fade(
                        CLOUD,
                        e.pos + Vec3::Y * (0.15 + u),
                        v(w * 0.74, w * 0.64, w * 0.74),
                        e.color,
                        0.30 * f,
                    );
                }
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

    fn weather(&self, draw: &mut DrawList, map: &str, t: f32) {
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
        let snow = map == "neve";
        let rain = map == "neon";
        let rise = matches!(map, "vulcao" | "fungos");
        let leaf = matches!(map, "canais" | "outono");
        let count = if snow || rain || rise {
            self.dust.len()
        } else if leaf {
            120
        } else {
            68
        };
        for (i, a) in self.dust.iter().take(count).enumerate() {
            let fall = if rain {
                11.0
            } else if snow {
                1.6
            } else if leaf {
                1.1
            } else {
                0.46
            } * t;
            let y = (a.pos.y + if rise { fall } else { -fall }).rem_euclid(12.0);
            let s = a.size * if leaf { 1.9 } else { 1.0 };
            let x = a.pos.x + (a.phase + t * 0.7).sin() * if rain { 0.2 } else { 2.0 };
            let z = a.pos.z + (a.phase + t * 0.43).cos() * if rain { 0.4 } else { 0.85 };
            let p = v(x, y, z);
            let turn = rot(
                if rain { 0.18 } else { t + a.phase },
                t * 0.5,
                if rain { 0.09 } else { a.phase + t },
            );
            draw.add(
                CHIP,
                p,
                v(
                    s,
                    if rain {
                        0.32
                    } else {
                        s * if leaf { 1.9 } else { 1.1 }
                    },
                    s * 0.78,
                ),
                color(hues[i % hues.len()]),
                turn,
                if rain { 0.55 } else { 0.92 },
            );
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
        draw.objective(g, t, &self.sentry_muzzles);
        draw.actors(g, t, reduced);
        self.draw_harpoons(&mut draw, g, muzzle, reduced);
        draw.fields(g, t, reduced, &self.kegs);
        draw.orchard(g, t, reduced);
        draw.vanguard(g, t, reduced);
        draw.artifacts(g, t, reduced);
        draw.power_fields(g, t, reduced, &self.mortar_origins);
        draw.bullets(g, t, reduced, &mut self.projectiles);
        self.projectiles
            .retain(|id, _| g.bullets.iter().any(|b| b.id == *id));
        if !reduced {
            self.weather(&mut draw, &g.config.map, t);
        }
        self.draw_shells(&mut draw, g, dt.min(0.1), reduced);
        self.fx(&mut draw, g, dt.min(0.1), reduced);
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

    #[test]
    fn harvest_geometry_tracks_the_active_basket_and_its_contents() {
        let mut game = Game::new(
            broto_sim::Config {
                mode: "colheita".into(),
                ..Default::default()
            },
            12,
        );
        game.mission.captured = 1;
        game.mission.delivered = 7;
        game.mission.close = false;
        game.mission.blocked = false;
        game.core.pos = v(-8.0, 0.0, 7.0);
        let draw = |g: &Game| {
            let mut list = DrawList(Vec::new());
            list.harvest_basket(g, 0.0);
            list.0
        };
        let seeds = |items: &[Instance]| {
            items
                .iter()
                .filter(|i| i.mesh == BALL && i.color == color("#ffc52c"))
                .count()
        };
        let collecting = draw(&game);
        assert_eq!(seeds(&collecting), 2);
        assert_eq!(collecting[0].mesh, RING);
        assert_eq!(collecting[0].color, color("#ffd448"));
        assert!((collecting[0].transform.x_axis.length() - 2.65).abs() < 0.001);
        let offset = v(15.0, 0.0, -13.0);
        game.core.pos += offset;
        for (old, new) in collecting.iter().zip(draw(&game)) {
            let moved = new.transform.transform_point3(Vec3::ZERO)
                - old.transform.transform_point3(Vec3::ZERO);
            assert!(moved.distance(offset) < 0.001);
        }
        game.mission.delivered = 10;
        assert_eq!(draw(&game)[0].color, color("#ffd448"));
        game.mission.close = true;
        game.mission.zones[1].progress = 0.5;
        let protecting = draw(&game);
        assert_eq!(seeds(&protecting), 5);
        assert_eq!(protecting[0].color, color("#b7ed65"));
        assert!((protecting[0].transform.x_axis.length() - 3.25).abs() < 0.001);
        assert_eq!(protecting.iter().filter(|i| i.mesh == PLUS).count(), 24);
        assert_eq!(
            protecting
                .iter()
                .filter(|i| i.mesh == PLUS && i.opacity > 0.9)
                .count(),
            12
        );
        game.mission.blocked = true;
        assert_eq!(draw(&game)[0].color, color("#ff7861"));
    }
}
