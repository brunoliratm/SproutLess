//! Readable, ground-aligned effects for the reworked targeted powers.
use super::*;
use broto_sim::Field;

pub(super) fn custom_field(kind: &str) -> bool {
    matches!(
        kind,
        "mortar" | "shard" | "updraft" | "plantao" | "baliza" | "pollen" | "hail" | "furrow"
    )
}

fn age(f: &Field) -> f32 {
    (f.max - f.life).max(0.)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

const VENT_HEIGHT: f32 = 0.38;

// Reserve room for the entire puff on each spoke, including at a corner.
pub(super) fn steam_jets(g: &Game, e: &Event) -> Vec<Vec3> {
    let start = e.pos + Vec3::Y * VENT_HEIGHT;
    (0..12)
        .map(|i| {
            let a = TAU * i as f32 / 12.;
            let dir = v(a.cos(), 0.08, a.sin()).normalize();
            let reach = broto_sim::space::wall_distance(&g.world.obstacles, start, dir, e.r, 0.22);
            start + dir * reach
        })
        .collect()
}

fn envelope(f: &Field) -> f32 {
    smooth(age(f) / 0.18) * smooth(f.life / 0.30)
}

pub(super) fn edge(f: &Field) -> Vec3 {
    match f.bot_side {
        Some(false) => color("#ff744a"),
        Some(true) => color("#73ead5"),
        None => color(&f.color),
    }
}

/// Retain the physical field centre on the actual floor. Small bits of a
/// footprint may cross a step; each samples the support beneath itself.
fn ground(g: &Game, p: Vec3) -> Option<Vec3> {
    let at = if g.world.walkable.is_empty() && p.y <= 0.003 {
        p.with_y(0.)
    } else {
        p.with_y(g.world.support_below(p, 0., p.y))
    };
    g.world.can_stand_height(at, 0.025, 0.025).then_some(at)
}

// Use the same footprint on stairs as on the ground, and avoid painting
// pieces of an attack on the far side of solid cover.
pub(super) fn field_floor(g: &Game, center: Vec3, angle: f32, radius: f32) -> Option<Vec3> {
    let p = ground(g, center + v(angle.cos(), 0., angle.sin()) * radius)?;
    let lift = Vec3::Y * 0.23;
    broto_sim::space::visible_segment(&g.world.obstacles, center + lift, p + lift, 0.01)
        .then_some(p + Vec3::Y * floor_offset(p))
}

fn floor_offset(p: Vec3) -> f32 {
    if p.y > 0.003 {
        0.039
    } else {
        0.121
    }
}

impl Props {
    /// The authoritative arc remains in world space. Capture a visible muzzle
    /// just once at the start of each mortar salvo and blend out the small
    /// rendering offset during the initial metre or two of flight.
    pub(super) fn track_mortar_origins(&mut self, g: &Game, muzzle: Vec3) {
        self.mortar_origins
            .retain(|id, _| g.fields.iter().any(|f| f.id == *id && f.kind == "mortar"));
        for f in g.fields.iter().filter(|f| f.kind == "mortar") {
            let elapsed = age(f);
            let Some(first) = f.flight_position(elapsed) else {
                continue;
            };
            let Some(origin) = f.thrown else { continue };
            if self.mortar_origins.contains_key(&f.id) {
                continue;
            }
            let early = elapsed <= 0.12 || f.flight_position((elapsed - 0.12).max(0.)).is_none();
            let candidate = if f.owner == 0 {
                muzzle
            } else {
                self.muzzle(f.owner).unwrap_or(origin)
            };
            // Do not pull a salvo backwards to an actor that has already run
            // away, or let an interpolated cosmetic launch go through cover.
            let source = if early && candidate.is_finite() && candidate.distance(origin) < 1.65 {
                shots::safe_origin(g, origin, candidate, first)
            } else {
                origin
            };
            self.mortar_origins.insert(f.id, source - origin);
        }
    }
}

fn flight(g: &Game, f: &Field, elapsed: f32, offset: Vec3) -> Option<Vec3> {
    let p = f.flight_position(elapsed)?;
    let origin = f.thrown.unwrap_or(p);
    let blend = (1. - p.distance(origin) / 1.65).clamp(0., 1.).powi(2)
        * smooth((p.distance(f.pos) - 0.28) / 0.60);
    if blend < 0.001 || offset.length_squared() < 1.0e-6 {
        return Some(p);
    }
    Some(shots::safe_origin(g, p, p + offset * blend, p))
}

impl DrawList {
    pub(super) fn power_rim(&mut self, g: &Game, p: Vec3, radius: f32, tone: Vec3, alpha: f32) {
        if radius < 0.05 || alpha < 0.005 {
            return;
        }
        if g.world.walkable.is_empty() && p.y < 0.003 {
            self.fade(
                RING,
                p + Vec3::Y * floor_offset(p),
                v(radius, 1., radius),
                tone,
                alpha,
            );
            return;
        }
        // Follow each part of the radius on decks and stairs without a
        // hovering disc or a line erroneously projected through a building.
        let count = (radius * 10.).clamp(12., 36.) as usize;
        for i in 0..count {
            let a = TAU * i as f32 / count as f32;
            let q = Quat::from_rotation_y(a);
            if let Some(at) = ground(g, p + q * v(0., 0., radius)) {
                self.add(
                    PLUS,
                    at + Vec3::Y * floor_offset(at),
                    v((radius * TAU / count as f32) * 0.55, 0.015, 0.055),
                    tone,
                    q,
                    alpha,
                );
            }
        }
    }

    pub(super) fn power_fields(
        &mut self,
        g: &Game,
        t: f32,
        reduced: bool,
        origins: &HashMap<u64, Vec3>,
    ) {
        for f in &g.fields {
            if !custom_field(&f.kind) || f.life <= 0. {
                continue;
            }
            match f.kind.as_str() {
                "mortar" | "shard" => self.power_projectile(
                    g,
                    f,
                    t,
                    reduced,
                    origins.get(&f.id).copied().unwrap_or(Vec3::ZERO),
                ),
                "updraft" => self.updraft(g, f, reduced),
                "plantao" | "baliza" => self.support_station(g, f, reduced),
                "furrow" => self.furrow(g, f, reduced),
                "pollen" => self.pollen(g, f, reduced),
                "hail" => self.hail(g, f, reduced),
                _ => unreachable!(),
            }
        }
    }

    fn mortar_fruit(&mut self, p: Vec3, q: Quat, r: f32, opacity: f32) {
        // A real whole striped fruit tumbles through the arc. Each smaller
        // ovoid intersects the rind to produce a curved dark-green stripe.
        let mesh = if opacity >= 0.999 { BALL } else { LIGHT };
        self.add(mesh, p, v(r, r * 1.20, r), color("#4aab42"), q, opacity);
        for i in 0..7 {
            let turn = q * Quat::from_rotation_y(i as f32 * TAU / 7.);
            self.add(
                mesh,
                p + turn * v(0., 0., r * 0.45),
                v(r * 0.27, r * 1.12, r * 0.585),
                color(if i % 2 == 0 { "#246b39" } else { "#2c7735" }),
                turn,
                opacity,
            );
        }
        self.add(
            CHIP,
            p + q * v(0., r * 1.19, 0.),
            v(r * 0.13, r * 0.15, r * 0.12),
            color("#9caa51"),
            q,
            opacity,
        );
    }

    fn power_projectile(&mut self, g: &Game, f: &Field, t: f32, reduced: bool, offset: Vec3) {
        let mortar = f.kind == "mortar";
        let elapsed = age(f);
        let body = flight(g, f, elapsed, offset);
        let tint = color(if mortar { "#f5c868" } else { "#ff9d45" });
        // A salvo queues six melons, including two on the same spot. Mark
        // each landing zone when its projectile actually leaves the muzzle.
        let Some(center) = body else { return };
        let danger = smooth(1. - f.life / 0.76);
        let warning = edge(f);
        // Loose seeds and fragments, with one at full reach and the rest
        // scattered across the landing zone. Keep their footing on stairs.
        let count = if reduced { 4 } else { 7 };
        for i in 0..count {
            let a = i as f32 * 2.4 + f.sequence as f32;
            let distance = f.r * (i as f32 / (count - 1) as f32).sqrt();
            let Some(p) = field_floor(g, f.pos, a, distance) else {
                continue;
            };
            let angle = Quat::from_rotation_y(-a);
            let size = 0.86 + 0.39 * danger;
            let tone = warning.lerp(tint, (0.25 + 0.55 * danger) * (i % 2) as f32);
            self.add(
                if mortar { BALL } else { CHIP },
                p + Vec3::Y * 0.024,
                v(0.17, 0.032, 0.075) * size,
                tone,
                angle,
                0.56 + 0.35 * danger,
            );
            if mortar && !reduced {
                self.add(
                    BALL,
                    p + Vec3::Y * 0.049,
                    v(0.083, 0.021, 0.032) * size,
                    color("#582938"),
                    angle,
                    0.88,
                );
            }
        }
        let before = flight(g, f, (elapsed - 0.025).max(0.), offset).unwrap_or(center);
        let direction = (center - before).normalize_or(Vec3::Y);
        let spin = if reduced {
            0.
        } else {
            elapsed * if mortar { 7.8 } else { 13. }
        };
        let q = Quat::from_rotation_arc(Vec3::Y, direction) * Quat::from_rotation_x(spin);
        let height = (center.y - f.pos.y).max(0.);
        let landed = center.distance_squared(before) < 0.00004 && center.distance(f.pos) < 0.45;
        let size = if mortar { 0.29 } else { 0.105 };
        let p = if landed {
            center.with_y(center.y.max(f.pos.y + size * 1.2))
        } else {
            center
        };
        if mortar {
            let growth = smooth(f.thrown.map_or(1., |source| center.distance(source) / 1.1));
            let opacity = if f.owner == 0 {
                smooth((p.distance(g.eye()) - 0.12) / 0.48)
            } else {
                1.
            };
            self.mortar_fruit(p, q, size * (0.68 + 0.32 * growth), opacity);
        } else {
            let heading =
                broto_sim::space::flat(f.pos - f.thrown.unwrap_or(center)).normalize_or(Vec3::Z);
            let spin_axis = Quat::from_rotation_y(heading.x.atan2(heading.z));
            let settle = smooth((0.48 - center.distance(f.pos)) / 0.34);
            let turn = (spin_axis * Quat::from_rotation_x(spin)).slerp(Quat::IDENTITY, settle);
            self.barrel(p, turn, size, t, reduced, Some(f));
        }
        if !landed && height > 0.05 {
            // A short sampled history follows the validated ballistic arc.
            // No beam connects the firing point to a distant, airborne fruit.
            let mut last = center;
            for i in 1..=if reduced { 3 } else { 6 } {
                let previous = elapsed - i as f32 * 0.024;
                if previous < 0. {
                    break;
                }
                let Some(at) = flight(g, f, previous, offset) else {
                    break;
                };
                if last.distance_squared(at) < 0.0002 {
                    continue;
                }
                let fade = 0.70 * (1. - i as f32 * 0.12);
                if mortar {
                    self.fade(
                        CLOUD,
                        at,
                        Vec3::splat(0.085 + i as f32 * 0.018),
                        color("#d7e4aa"),
                        fade * 0.46,
                    );
                } else {
                    self.fade(
                        LIGHT,
                        at,
                        Vec3::splat(0.034 + 0.006 * (6 - i) as f32),
                        tint,
                        fade,
                    );
                    self.line(at, last, 0.015, tint, fade * 0.7);
                }
                last = at;
            }
            let support = if g.world.walkable.is_empty() {
                0.
            } else {
                g.world.support_below(p, 0., p.y)
            };
            self.shadow_on(p, size * 0.88, support);
        }
    }

    fn updraft(&mut self, g: &Game, f: &Field, reduced: bool) {
        let fade = envelope(f);
        let p = f.pos;
        let drift = age(f) * if reduced { 0.8 } else { 3.2 };
        self.power_rim(g, p, f.r, edge(f), 0.58 * fade);
        let count = if reduced { 7 } else { 14 };
        for i in 0..count {
            let u = (i as f32 / count as f32 + drift * 0.29).fract();
            let a = i as f32 * 2.4 + drift * 1.6;
            let r = f.r * (0.47 + 0.38 * u);
            let pos = p + v(a.cos() * r, 0.14 + 2.22 * u, a.sin() * r);
            let end = p + v(
                (a + 0.32).cos() * r,
                pos.y - p.y + 0.13,
                (a + 0.32).sin() * r,
            );
            let lift = (u * std::f32::consts::PI).sin();
            self.line(pos, end, 0.025, color("#d6f9e8"), 0.43 * lift * fade);
            self.add(
                CHIP,
                pos + Vec3::Y * 0.035,
                v(0.071, 0.105, 0.028),
                color(if i % 3 == 0 { "#e9a5fa" } else { "#e6f4be" }),
                rot(a + drift, a, 0.5 + drift),
                fade * lift * 0.83,
            );
        }
    }

    fn support_station(&mut self, g: &Game, f: &Field, reduced: bool) {
        let strength = envelope(f);
        let tint = edge(f);
        let beat = if reduced { 0. } else { age(f).fract() };
        self.power_rim(g, f.pos, f.r, tint, 0.82 * strength);
        if beat > 0. {
            self.power_rim(g, f.pos, f.r * beat, tint, 0.42 * (1. - beat) * strength);
        }
        if f.kind == "plantao" {
            // A moving perimeter of medical crosses leaves the caster's view clear.
            for i in 0..6 {
                let theta = i as f32 * TAU / 6.;
                let face = Quat::from_rotation_y(theta);
                let far = f.pos + face * (Vec3::Z * (f.r - 0.38));
                let Some(floor) = ground(g, far) else { continue };
                let center = floor + Vec3::Y * (0.40 + 0.42 * beat);
                for axis in [v(0.28, 0.088, 0.043), v(0.088, 0.28, 0.043)] {
                    self.add(PLUS, center, axis, tint, face, strength * (0.95 - beat * 0.64));
                }
            }
            return;
        }

        // Rumo's fixed brass compass. The rims share the cast's team colour.
        let p = f.pos + Vec3::Y * floor_offset(f.pos);
        let brass = color("#f4ba5c");
        let dark = color("#203754");
        for (y, r, height, tone) in [
            (0.05, 0.44, 0.10, dark),
            (0.12, 0.38, 0.06, brass),
            (0.23, 0.21, 0.20, dark),
            (0.35, 0.38, 0.08, brass),
            (0.40, 0.33, 0.04, dark),
        ] {
            self.fade(TUBE, p + Vec3::Y * y, v(r, height, r), tone, strength);
        }
        let center = p + Vec3::Y * 0.44;
        let turn = if reduced { 0. } else { age(f) * 1.2 };
        for i in 0..8 {
            let yaw = Quat::from_rotation_y(i as f32 * TAU / 8.);
            let len = if i % 2 == 0 { 0.11 } else { 0.06 };
            self.add(BOX, center + yaw * (Vec3::Z * 0.286), v(0.033, 0.022, len), brass, yaw, strength);
        }
        let pointer = Quat::from_rotation_y(turn) * Quat::from_rotation_x(FRAC_PI_2);
        for side in [-1., 1.] {
            let q = if side > 0. { pointer } else { pointer * Quat::from_rotation_x(2. * FRAC_PI_2) };
            self.add(CONE, center + q * Vec3::Y * 0.13, v(0.062, 0.27, 0.045),
                if side > 0. { tint } else { brass }, q, strength);
        }
        let light = center + Vec3::Y * (0.38 + 0.06 * turn.sin());
        self.line(center, light, 0.022, tint, 0.65 * strength);
        let rot = Quat::from_rotation_y(turn) * Quat::from_rotation_z(FRAC_PI_2 * 0.5);
        self.add(LIGHT, light, v(0.16, 0.16, 0.16), tint, rot, strength);
        self.fade(RING, light, v(0.24, 1., 0.24), tint, strength * 0.85);
    }

    fn furrow(&mut self, g: &Game, f: &Field, reduced: bool) {
        let elapsed = age(f);
        let sink = smooth((elapsed - 0.28) / 1.15);
        let fade = smooth(f.life / 0.37);
        let mut seed = f.id as u32 ^ 0xc189;
        for i in 0..if reduced { 3 } else { 5 } {
            let a = rand(&mut seed) * TAU;
            let distance = f.r * (0.25 + rand(&mut seed) * 0.55);
            let Some(at) = ground(g, f.pos + v(a.cos() * distance, 0., a.sin() * distance)) else {
                continue;
            };
            let bounce = (elapsed * (0.72 + rand(&mut seed) * 0.38)).clamp(0., 0.48);
            let lift = (bounce * 4.17 - bounce * bounce * 8.69).max(0.) * 0.25;
            let p = at + Vec3::Y * (floor_offset(at) - 0.045 + lift - sink * 0.039);
            let s = (0.085 + rand(&mut seed) * 0.048) * (1. - sink * 0.38);
            self.add(
                CHIP,
                p,
                v(s, s * (0.42 + lift * 1.4), s * 1.21),
                color(if i % 2 == 0 { "#b98149" } else { "#8f5a35" }),
                rot(0.33 * (1. - sink), a, a * 0.4 + lift),
                fade,
            );
        }
        if !reduced {
            let dust = (1. - elapsed / 0.40).clamp(0., 1.);
            self.fade(
                CLOUD,
                f.pos + Vec3::Y * (0.18 + elapsed * 0.22),
                Vec3::splat(0.19 + elapsed * 0.25),
                color("#c19b6b"),
                0.19 * dust,
            );
        }
    }

    // Flowers mark the planted area. Stems and open petals stay low, with
    // a few loose petals and pollen grains drifting through the silhouettes.
    fn pollen(&mut self, g: &Game, f: &Field, reduced: bool) {
        let fade = envelope(f);
        let elapsed = age(f) * if reduced { 0.28 } else { 1. };
        let mut seed = f.id as u32 ^ 0x8177a;
        let flowers = if reduced { 6 } else { 9 };
        for i in 0..flowers {
            let a = i as f32 * TAU / flowers as f32 + 0.28 * rand(&mut seed);
            let r = if i == 0 {
                0.
            } else {
                f.r * (0.76 + 0.17 * rand(&mut seed))
            };
            let size = (0.67 + 0.43 * rand(&mut seed)) * smooth((age(f) - 0.035 * r) / 0.33);
            let Some(at) = field_floor(g, f.pos, a, r) else {
                continue;
            };
            let wind = 0.1 * (elapsed * 2.3 + a * 3.).sin();
            let head = at + v(wind * 0.43, 0.15 + 0.04 * a.sin(), 0.) * size;
            self.line(at, head, 0.028, color("#7eb973"), fade);
            for j in 0..5 {
                let yaw = a + j as f32 * TAU / 5.;
                let tilt = 0.18 + 0.55 * (1. - size.min(1.)) + wind;
                let q = rot(-tilt, yaw, 0.13);
                let petal = if (i + j) % 2 == 0 {
                    "#edb1ff"
                } else {
                    "#ba75ee"
                };
                self.add(
                    BALL,
                    head + q * Vec3::Z * (0.136 * size),
                    v(0.108, 0.038, 0.166) * size,
                    color(petal),
                    q,
                    0.91 * fade,
                );
            }
            self.fade(
                LIGHT,
                head + Vec3::Y * (size * 0.057),
                v(0.091, 0.071, 0.091) * size,
                color("#ffdf64"),
                fade,
            );
            self.fade(GLOW, head, v(0.60, 0.17, 0.60) * size, edge(f), fade * 0.26);
        }
        for i in 0..if reduced { 19 } else { 38 } {
            let phase = TAU * rand(&mut seed);
            let a = phase + elapsed * 0.21;
            let r = f.r * (0.10 + 0.86 * rand(&mut seed).sqrt());
            let h = (rand(&mut seed) + elapsed * (0.21 + 0.13 * rand(&mut seed))).fract();
            let s = 0.035 + rand(&mut seed) * 0.038;
            let Some(at) = field_floor(g, f.pos, a, r) else {
                continue;
            };
            let pos = at + v(0.14 * (elapsed + phase).sin(), 0.12 + h * 1.35, 0.);
            let alpha = (h * std::f32::consts::PI).sin() * fade;
            if i % 3 == 0 {
                let tone = color(if i % 2 == 0 { "#ffa4ed" } else { "#d2a4ff" });
                self.add(
                    BALL,
                    pos,
                    v(1.55, 0.41, 2.43) * s,
                    tone,
                    rot(phase + h * 5., a + elapsed * 2., 0.63),
                    alpha * 0.94,
                );
                self.fade(
                    GLOW,
                    at + Vec3::Y * (0.09 + h * 0.17),
                    v(0.94, 0.32, 0.78),
                    tone,
                    0.17 * alpha,
                );
            } else {
                self.fade(LIGHT, pos, Vec3::splat(s), color("#ffdc65"), alpha * 0.9);
            }
        }
    }

    fn hail(&mut self, g: &Game, f: &Field, reduced: bool) {
        let fade = envelope(f);
        let elapsed = age(f) * if reduced { 0.45 } else { 1. };
        // Frost gathers in clusters at the limit of the storm.
        for i in 0..if reduced { 9 } else { 17 } {
            let a = i as f32 * 2.4;
            let r = f.r * (0.81 + 0.14 * (a * 2.3).sin());
            if let Some(at) = field_floor(g, f.pos, a, r) {
                self.add(
                    CHIP,
                    at,
                    v(0.19, 0.056, 0.32),
                    edge(f),
                    rot(0.14, a, 0.),
                    fade * 0.63,
                );
                self.add(
                    CONE,
                    at + Vec3::Y * 0.12,
                    v(0.09, 0.39, 0.09),
                    color("#b9e8ff"),
                    rot(0.49, a, 0.),
                    fade * 0.8,
                );
            }
        }
        let mut seed = f.id as u32 ^ 0xbb607;
        for i in 0..if reduced { 20 } else { 40 } {
            let a = TAU * rand(&mut seed);
            let r = f.r * 0.95 * rand(&mut seed).sqrt();
            let phase = (rand(&mut seed) + elapsed * (1.2 + 0.5 * rand(&mut seed))).fract();
            let Some(at) = ground(g, f.pos + v(r * a.cos(), 0., r * a.sin())) else {
                continue;
            };
            let floor = at + Vec3::Y * floor_offset(at);
            let top = shots::clipped_end(g, floor, floor + v(-0.52, 3.16, -0.26));
            let point = top.lerp(floor, phase * phase);
            let tint = color(if i % 3 == 0 { "#bde9ff" } else { "#7ac8f0" });
            let life = smooth(phase / 0.12) * smooth((1. - phase) / 0.13) * fade;
            let s = 0.042 + 0.036 * rand(&mut seed);
            self.add(
                CHIP,
                point,
                v(s, s * 1.65, s),
                tint,
                rot(0.20, a, phase * 3.),
                life * 0.94,
            );
            let tail = point.lerp(top, 0.085 + 0.06 * phase);
            self.line(tail, point, 0.017, color("#d5f5ff"), life * 0.45);
            if phase > 0.84 {
                let spread = (phase - 0.84) / 0.16;
                self.add(
                    CHIP,
                    floor
                        + v(a.cos(), 0., a.sin()) * (spread * 0.21)
                        + Vec3::Y * (spread * (1. - spread) * 0.38),
                    v(0.048, 0.089, 0.047),
                    tint,
                    rot(a, phase, spread * 5.),
                    (1. - spread) * 0.84 * fade,
                );
            }
        }
        if !reduced {
            // Flecks of wind circulate near the outer edge, leaving the
            // central fighting space and eye-level sight clear.
            for i in 0..10 {
                let a = i as f32 * TAU / 10. + elapsed * 1.16;
                let u = f.r * (0.79 + 0.08 * (a * 1.4).sin());
                let pos = f.pos + v(a.cos() * u, 0.17, a.sin() * u);
                let tail = f.pos + v((a - 0.09).cos() * u, 0.14, (a - 0.09).sin() * u);
                self.line(tail, pos, 0.021, color("#b1e5f8"), fade * 0.35);
            }
        }
    }

    pub(super) fn ice_guard(
        &mut self,
        p: Vec3,
        yaw: f32,
        radius: f32,
        height: f32,
        remaining: f32,
        shield: f32,
    ) {
        if remaining <= 0. || shield <= 0. {
            return;
        }
        let fade = smooth(remaining / 0.34) * smooth((3.0 - remaining + 0.04) / 0.22);
        let frame = Quat::from_rotation_y(yaw);
        // Ice plates hug the shoulders and rib cage. They sit well below the
        // eyes and participate in the camera-fading particle pass, so Nival
        // retains a clear reticle when viewed from inside his own body.
        let piece = |x, y, z| p + frame * v(radius * x, height * y, radius * z);
        for s in [-1., 1.] {
            let shoulder = frame * Quat::from_rotation_z(-s * 0.30) * Quat::from_rotation_x(-0.15);
            self.add(
                CHIP,
                piece(s * 0.98, 0.70, -0.13),
                v(radius * 0.48, height * 0.12, radius * 0.58) * fade,
                color("#94d7ec"),
                shoulder,
                fade * 0.95,
            );
            self.add(
                CHIP,
                piece(s * 0.73, 0.63, -0.67),
                v(radius * 0.47, height * 0.11, radius * 0.30) * fade,
                color("#5eabc9"),
                shoulder,
                fade * 0.94,
            );
            self.add(
                CHIP,
                piece(s * 0.82, 0.53, 0.38),
                v(radius * 0.32, height * 0.108, radius * 0.38) * fade,
                color("#a8e7f7"),
                frame * Quat::from_rotation_z(s * 0.16),
                fade * 0.91,
            );
            self.add(
                CHIP,
                piece(s * 0.41, 0.58, 0.70),
                v(radius * 0.39, height * 0.104, radius * 0.28) * fade,
                color("#6dbbd9"),
                frame * Quat::from_rotation_y(s * 0.45),
                fade * 0.93,
            );
        }
        self.add(
            CHIP,
            piece(0., 0.59, 0.89),
            v(radius * 0.50, height * 0.12, radius * 0.27) * fade,
            color("#a9d8ee"),
            frame,
            fade * 0.95,
        );
        self.add(
            CHIP,
            piece(0., 0.64, -0.79),
            v(radius * 0.49, height * 0.13, radius * 0.28) * fade,
            color("#81c8e5"),
            frame,
            fade * 0.95,
        );
    }

    // One rolling front with a fading copper afterglow. Each point is
    // capped at the physical wall sampled on release, including at corners.
    fn shell_front(&mut self, game: &Game, e: &Effect, f: f32, reduced: bool) {
        if e.sweep.len() < 2 {
            return;
        }
        let age = 1. - f;
        let front = if reduced {
            0.96
        } else {
            1. - (1. - age * 1.33).max(0.).powi(3)
        };
        let fade = ((f - 0.02) * 1.75).clamp(0., 1.);
        let reach = (0.42 + (e.radius - 0.42) * front).max(0.25);
        let start = self.0.len();
        for layer in 0..2 {
            let back = layer as f32;
            let distance = reach - back * (0.16 + 0.24 * front);
            let mut previous: Option<Vec3> = None;
            for (i, stop) in e.sweep.iter().enumerate() {
                let delta = *stop - e.a;
                // Do not join adjacent edges across the end of a wall.
                if distance > delta.length() + 0.025 || distance <= 0.25 {
                    previous = None;
                    continue;
                }
                let rim = delta.normalize_or_zero() * distance;
                let u = i as f32 / (e.sweep.len() - 1) as f32;
                let lift = (u * std::f32::consts::PI).sin();
                let d = e.a + rim + Vec3::Y * (0.15 * lift - 0.10 - 0.12 * back);
                if let Some(a) = previous {
                    if broto_sim::space::visible_segment(&game.world.obstacles, a, d, 0.008) {
                        let alpha = fade * (0.5 + lift * 0.5);
                        self.shot_line(
                            a,
                            d,
                            0.046 - back * 0.022,
                            if layer == 0 {
                                color("#ff8b2e")
                            } else {
                                color("#ffbd69")
                            },
                            alpha * (0.80 - 0.4 * back),
                        );
                        if layer == 0 {
                            let offset = Vec3::Y * 0.026;
                            self.shot_line(
                                a + offset,
                                d + offset,
                                0.015,
                                color("#fff2ad"),
                                alpha * 0.9,
                            );
                        }
                    }
                }
                if !reduced && layer == 0 && i % 3 == 1 {
                    let mote = d + Vec3::Y * (age * 0.34 * (1.4 + (i as f32 * 17.).sin()));
                    self.fade(
                        LIGHT,
                        mote,
                        Vec3::splat(0.027 * fade),
                        color("#ffd585"),
                        fade * 0.85,
                    );
                }
                previous = Some(d);
            }
        }
        self.mark_emitters(start, e.shooter.is_some_and(|id| id != 0));
    }

    fn boiler_vent(&mut self, e: &Effect, f: f32, reduced: bool) {
        let start = e.pos + Vec3::Y * VENT_HEIGHT;
        let front = if reduced { 0.87 } else { 1. - f * f };
        let alpha = smooth(f * 1.7);
        let step = if reduced { 2 } else { 1 };
        for (i, &stop) in e.sweep.iter().enumerate().step_by(step) {
            let jet = stop - start;
            let distance = jet.length();
            if distance < 0.64 {
                continue;
            }
            let axis = jet / distance;
            let frame = Quat::from_rotation_arc(Vec3::Y, axis);
            let span = (0.33 + 0.43 * front).min(distance * 0.42);
            let tip = start + axis * (span + (distance - span) * front);
            let width = 0.09 + 0.125 * front;
            self.add(
                CLOUD,
                tip - axis * span * 0.5,
                v(width, span * 0.5, width),
                e.color,
                frame,
                0.48 * alpha,
            );
            // The pressure wave rolls up into a small wisp before dissipating.
            let lift = (1. - f) * if reduced { 0.14 } else { 0.48 };
            let wisp = tip - axis * (span * 0.43) + Vec3::Y * lift;
            self.fade(CLOUD, wisp, Vec3::splat(width), Vec3::ONE, alpha * 0.43);
            if !reduced {
                let puff = tip - axis * span + Vec3::Y * lift * 0.54;
                let size = width * (0.77 + 0.19 * (i as f32 * 4.9).sin());
                self.fade(CLOUD, puff, Vec3::splat(size), e.color, alpha * 0.38);
            }
        }
    }

    pub(super) fn power_impact(&mut self, g: &Game, e: &Effect, f: f32, reduced: bool) -> bool {
        if e.kind == "ring" && e.style == "boiler_vent" {
            self.boiler_vent(e, f, reduced);
            return true;
        }
        if e.kind == "ring" && e.style == "shell_heat" {
            self.shell_front(g, e, f, reduced);
            return true;
        }
        if e.kind != "explosion" || !matches!(e.style.as_str(), "shard" | "mortar") {
            return false;
        }
        let mortar = e.style == "mortar";
        let u = 1. - f;
        let base = e.pos + Vec3::Y * 0.11;
        let radius = e.radius * (0.1 + 0.9 * (1. - f * f));
        if mortar {
            // Flesh, rind and seeds separate visibly, then quickly settle on
            // the support. No opaque explosion cloud hides the damage zone.
            let count = if reduced { 8 } else { 15 };
            for j in 0..count {
                let a = e.phase + TAU * j as f32 / count as f32;
                let limit = e.radius * (0.30 + 0.26 * (j as f32 * 2.4).sin().abs());
                let dir = v(a.cos(), 0., a.sin());
                let lift = 4. * u * (1. - u) * (0.28 + 0.22 * (j as f32 * 1.75).cos().abs());
                let p = shots::clipped_end(g, base, base + dir * (limit * u) + Vec3::Y * lift);
                let q = rot(a + u * 5.8, a, e.phase + u * 6.);
                let s = (0.085 + 0.067 * (j as f32 * 1.83).sin().abs()) * f.sqrt();
                if j % 3 == 0 {
                    self.add(
                        CHIP,
                        p,
                        v(s * 1.45, s * 0.52, s),
                        color("#438c3e"),
                        q,
                        f * 0.95,
                    );
                    self.add(
                        CHIP,
                        p + q * v(0., s * 0.22, 0.),
                        v(s * 1.34, s * 0.31, s * 0.91),
                        color("#dcf19e"),
                        q,
                        f * 0.92,
                    );
                } else {
                    self.add(
                        CHIP,
                        p,
                        v(s, s * 0.79, s * 0.93),
                        color(if j % 2 == 0 { "#ee536a" } else { "#ff8882" }),
                        q,
                        f * 0.96,
                    );
                    if j % 2 == 0 {
                        self.add(
                            CHIP,
                            p + q * v(0.01, s * 0.37, s * 0.12),
                            v(0.014, 0.031, 0.013) * f.sqrt(),
                            color("#42262d"),
                            q,
                            f * 0.91,
                        );
                    }
                }
            }
            self.fade(
                GLOW,
                base,
                v(radius * 0.37, 0.12 + u * 0.24, radius * 0.37),
                color("#ff8d78"),
                f * f * 0.21,
            );
        } else {
            // The small secondary charges spit red sparks and splinters.
            // Their report is sharper and lower than the main keg explosion.
            let count = if reduced { 7 } else { 12 };
            for j in 0..count {
                let a = e.phase + j as f32 * TAU / count as f32;
                let dir = v(a.cos(), 0., a.sin());
                let end = base
                    + dir * (e.radius * u * (0.45 + 0.39 * (a * 1.7).sin().abs()))
                    + Vec3::Y * (4. * u * (1. - u) * (0.33 + 0.35 * a.cos().abs()));
                let p = shots::clipped_end(g, base, end);
                let tone = color(if j % 3 == 0 { "#ffdc86" } else { "#ff7538" });
                self.line(p - dir * 0.11 * f, p, 0.024 * f, tone, f * 0.84);
                if j % 3 == 0 {
                    self.add(
                        CHIP,
                        p,
                        v(0.061, 0.041, 0.093) * f,
                        color("#97513d"),
                        rot(a + u * 12., a, e.phase),
                        f * 0.89,
                    );
                }
            }
            self.fade(
                GLOW,
                base,
                v(radius * 0.30, 0.18 + 0.32 * u, radius * 0.30),
                color("#ff9d45"),
                0.48 * f * f,
            );
            if !reduced {
                self.fade(
                    CLOUD,
                    base + Vec3::Y * u * 0.47,
                    Vec3::splat(0.15 + radius * 0.27),
                    color("#835343"),
                    0.22 * f,
                );
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arena() -> Game {
        let mut g = Game::new(broto_sim::Config::default(), 42);
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.fields.clear();
        g
    }

    #[test]
    fn boiler_vent_leaves_a_gap_at_cover_and_reduces_the_number_of_jets() {
        let mut g = arena();
        g.world.obstacles.push(broto_sim::Obstacle {
            shape: 0,
            x: 0.,
            z: 2.,
            w: 8.,
            d: 0.2,
            base: 0.,
            h: 3.,
        });
        let event = Event {
            kind: "ring".into(),
            style: "boiler_vent".into(),
            color: "#b6efff".into(),
            r: 4.,
            ..Default::default()
        };
        let mut props = Props::new();
        props.event(&g, &event, Vec3::ZERO);
        let effect = &props.effects[0];
        let mut count = 0;
        for reduced in [false, true] {
            let mut draw = DrawList(Vec::new());
            assert!(draw.power_impact(&g, effect, 0.4, reduced));
            assert!(draw.0.iter().all(|i| matches!(i.mesh, CLOUD | LINE)));
            let mut clouds = draw.0.iter().filter(|i| i.mesh == CLOUD);
            assert!(clouds.clone().any(|i| i.transform.w_axis.z < -2.6));
            assert!(clouds.all(|i| i.transform.w_axis.z < 1.75));
            if reduced {
                assert!(draw.0.len() < count);
            }
            count = draw.0.len();
        }
    }

    #[test]
    fn melon_seeds_mark_the_reach_only_after_launch_without_a_ring() {
        let g = arena();
        let mut fruit = Field {
            kind: "mortar".into(),
            sequence: 5,
            thrown: Some(v(0., 1.5, 0.)),
            keg_apex: Some(2.3),
            pos: v(0., 0., 6.),
            r: 3.65,
            max: 3.30,
            life: 3.30,
            color: "#f46b88".into(),
            ..Default::default()
        };
        for reduced in [true, false] {
            let mut d = DrawList(Vec::new());
            fruit.life = fruit.max;
            d.power_projectile(&g, &fruit, 0., reduced, Vec3::ZERO);
            assert!(d.0.is_empty());
            fruit.life = 0.49;
            d.power_projectile(&g, &fruit, 0., reduced, Vec3::ZERO);
            // Only the small cast shadow of the airborne fruit uses discs.
            assert!(d.0.iter().all(|i| match i.mesh {
                RING | PLUS => false,
                DISC => i.color == color("#101827") && i.transform.x_axis.length() < 0.3,
                _ => true,
            }));
            let seeds = d.0.iter().filter(|i| i.mesh == BALL && i.transform.w_axis.y < 0.25);
            assert!(seeds.clone().count() >= 4);
            assert!(seeds.into_iter().any(|i| {
                let delta = i.transform.w_axis.truncate() - fruit.pos;
                (delta.with_y(0.).length() - fruit.r).abs() < 0.001
            }));
        }
    }

    #[test]
    fn mortar_captures_muzzle_once_without_moving_the_landing_point() {
        let mut g = arena();
        let source = v(0., 1.5, 0.);
        let muzzle = source + v(0.3, -0.2, 0.18);
        g.fields = vec![Field {
            id: 9,
            kind: "mortar".into(),
            owner: 0,
            sequence: 0,
            thrown: Some(source),
            keg_apex: Some(2.3),
            pos: v(0., 0., 6.),
            r: 3.65,
            max: 0.88,
            life: 0.88,
            color: "#91bf53".into(),
            ..Default::default()
        }];
        let mut props = Props::new();
        props.track_mortar_origins(&g, muzzle);
        let offset = props.mortar_origins[&9];
        assert!(offset.distance(muzzle - source) < 0.001);
        assert!(
            flight(&g, &g.fields[0], 0., offset)
                .unwrap()
                .distance(muzzle)
                < 0.001
        );
        props.track_mortar_origins(&g, source + Vec3::X);
        assert_eq!(props.mortar_origins[&9], offset);
        let land = g.fields[0].flight_position(0.88).unwrap();
        assert!(
            flight(&g, &g.fields[0], 0.88, offset)
                .unwrap()
                .distance(land)
                < 0.001
        );
        g.fields.clear();
        props.track_mortar_origins(&g, muzzle);
        assert!(props.mortar_origins.is_empty());
    }

    #[test]
    fn support_fields_have_distinct_signals_above_the_floor_in_both_motion_modes() {
        let mut g = arena();
        for (kind, radius, signal) in [("plantao", 7., PLUS), ("baliza", 6., CONE)] {
            g.fields = vec![Field {
                id: 9, kind: kind.into(), pos: v(3., 0., 1.), r: radius,
                max: 4., life: 2.4, color: "#7effb9".into(), ..Default::default()
            }];
            for reduced in [true, false] {
                let mut list = DrawList(Vec::new());
                list.power_fields(&g, 1., reduced, &HashMap::new());
                assert!(list.0.iter().any(|i| i.mesh == signal && i.transform.w_axis.y > 0.25));
                assert!(list.0.iter().all(|i| i.transform.is_finite() && i.mesh != CLOUD));
            }
        }
    }

    #[test]
    fn furrow_shows_soil_instead_of_overlapping_markers() {
        let mut g = arena();
        g.fields = vec![Field {
            id: 7,
            kind: "furrow".into(),
            pos: v(3., 0., 1.),
            max: 2.,
            life: 1.65,
            r: 0.38,
            ..Default::default()
        }];
        let mut list = DrawList(Vec::new());
        list.power_fields(&g, 1., false, &HashMap::new());
        assert!(!list.0.is_empty());
        assert!(list.0.iter().all(|i| !matches!(i.mesh, DISC | RING)));
        assert!(list.0.iter().all(|i| i.transform.w_axis.y < 0.35));
        assert!(list.0.iter().all(|i| {
            let p = i.transform.w_axis.truncate();
            (p.x - 3.).hypot(p.z - 1.) < g.fields[0].r
        }));
    }

    #[test]
    fn area_hazards_render_without_enclosing_the_fighting_space_in_an_opaque_cloud() {
        let mut g = arena();
        for kind in ["updraft", "pollen", "hail"] {
            g.fields = vec![Field {
                id: 13,
                kind: kind.into(),
                pos: v(3., 0., 1.),
                r: 5.,
                max: 4.,
                life: 2.,
                color: "#8bd9ee".into(),
                ..Default::default()
            }];
            let mut list = DrawList(Vec::new());
            list.power_fields(&g, 1., false, &HashMap::new());
            assert_eq!(list.0.iter().any(|i| i.mesh == RING), kind == "updraft");
            assert!(list
                .0
                .iter()
                .all(|i| i.transform.is_finite() && i.opacity <= 1.));
            if kind == "pollen" {
                assert!(list.0.iter().filter(|i| i.mesh == BALL).count() >= 20);
                assert!(list.0.iter().any(|i| i.mesh == GLOW));
            }
            let mut steady = DrawList(Vec::new());
            steady.power_fields(&g, 1., true, &HashMap::new());
            assert!(steady.0.len() < list.0.len() && list.0.len() < 180);
            assert!(steady.0.iter().any(|i| i.mesh == CHIP || i.mesh == LIGHT));
            assert!(list.0.iter().any(|i| i.mesh == CHIP || i.mesh == LIGHT));
            assert!(list.0.iter().all(|i| !matches!(i.mesh, DISC | CLOUD)));
        }
    }

    #[test]
    fn shield_ice_disappears_when_the_timer_or_reserve_runs_out() {
        let mut list = DrawList(Vec::new());
        list.ice_guard(Vec3::ZERO, 0., 0.35, 1.8, 1.5, 15.);
        assert!(list.0.len() >= 6);
        assert!(list.0.iter().all(|i| i.mesh == CHIP && i.is_particle()));
        assert!(list.0.iter().all(|i| i.transform.w_axis.y < 1.5));
        list.0.clear();
        list.ice_guard(Vec3::ZERO, 0., 0.35, 1.8, 0., 15.);
        list.ice_guard(Vec3::ZERO, 0., 0.35, 1.8, 1.5, 0.);
        assert!(list.0.is_empty());
    }
}
