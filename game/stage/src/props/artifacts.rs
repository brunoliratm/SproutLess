//! Static devices and the short, authoritative paths of their effects.
use super::*;
use broto_sim::artifacts::{Leaf, Whirlpool, Wire};
use broto_sim::space::direction;

fn device_side(friendly: bool) -> Vec3 {
    color(if friendly { "#9dd8c3" } else { "#ff906b" })
}

impl Props {
    /// Animated hand or stem socket in world coordinates for this frame.
    pub fn set_shield_emitter(&mut self, owner: u64, pos: Vec3) {
        if pos.is_finite() {
            self.shield_emitters.insert(owner, pos);
        }
    }
}

impl DrawList {
    pub(super) fn artifacts(
        &mut self,
        g: &Game,
        t: f32,
        view: EffectView,
        emitters: &HashMap<u64, Vec3>,
    ) {
        let reduced = view.simple();
        for wire in &g.artifacts.wires {
            if wire.life > 0. {
                self.hunting_wire(g, wire, reduced);
            }
        }
        for m in &g.artifacts.marks {
            if m.friendly {
                let fade = (m.life / 0.45).clamp(0., 1.);
                let pos = m.pos + Vec3::Y * 0.14;
                // Mark the crossing, not a damage radius. The four small
                // chevrons stay on the ground where the filament broke.
                let r = if reduced {
                    0.45
                } else {
                    0.45 + (t * 7.).sin() * 0.055
                };
                for ray in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
                    let side = Vec3::Y.cross(ray);
                    for sign in [-1., 1.] {
                        self.line(
                            pos + ray * r,
                            pos + ray * (r + 0.24) + side * sign * 0.15,
                            0.032,
                            color("#ffd276"),
                            fade,
                        );
                    }
                }
            }
        }
        for garden in &g.artifacts.gardens {
            if let Some([a, b]) = g.garden_link(garden) {
                self.ice_root(a, b, t, reduced, garden.friendly);
            }
        }
        for bud in &g.defenses {
            if bud.kind != broto_sim::DefenseKind::Icebud || bud.pulse_age >= 0.70 || bud.hp <= 0. {
                continue;
            }
            let pair = g
                .artifacts
                .gardens
                .iter()
                .find(|a| a.first == bud.id || a.second == Some(bud.id))
                .and_then(|a| g.garden_buds(a));
            if let Some([first, second]) = pair {
                if bud.id == first.id {
                    self.ice_bloom(g, first, Some(second), reduced);
                }
            } else {
                self.ice_bloom(g, bud, None, reduced);
            }
        }
        for pool in &g.artifacts.whirlpools {
            self.petal_vortex(g, pool, reduced);
        }
        for leaf in &g.artifacts.shields {
            // Use the frame's clipped footprint, including the short visual
            // retraction. Live collision is still gated on the held button.
            if leaf.width > 0. && (leaf.raised || leaf.projection > 0. && !view.reduced_motion) {
                let local = view.first_person && leaf.friendly && leaf.owner == 0;
                let emitter = emitters.get(&leaf.owner).copied().unwrap_or_else(|| {
                    let forward = direction(leaf.pose.yaw, 0.);
                    if leaf.forge {
                        leaf.pose.pos + Vec3::Y * 1.15 - leaf.side() * 0.62 + forward * 0.80
                    } else {
                        leaf.pose.pos + Vec3::Y * 0.54 - leaf.side() * 0.43 + forward * 0.22
                    }
                });
                if leaf.forge {
                    self.forge_barrier(leaf, emitter, local, view.reduced_motion, t);
                } else {
                    self.folded_leaf(leaf, emitter, local, view.reduced_motion);
                }
            }
        }
    }

    fn rod_artifact(&mut self, from: Vec3, to: Vec3, width: f32, tone: &str) {
        let delta = to - from;
        if delta.length_squared() > 0.000001 {
            self.spin(
                TUBE,
                (from + to) * 0.5,
                v(width, delta.length(), width),
                tone,
                Quat::from_rotation_arc(Vec3::Y, delta.normalize()),
            );
        }
    }

    fn crystal_artifact(&mut self, base: Vec3, tip: Vec3, width: f32, tone: &str, opacity: f32) {
        let delta = tip - base;
        if delta.length_squared() > 0.000001 {
            self.add(
                CONE,
                (base + tip) * 0.5,
                v(width, delta.length(), width),
                color(tone),
                Quat::from_rotation_arc(Vec3::Y, delta.normalize()),
                opacity,
            );
        }
    }

    fn hunting_wire(&mut self, g: &Game, wire: &Wire, reduced: bool) {
        let tips = wire.tips();
        let tangent = (tips[1] - tips[0]).normalize_or_zero();
        let across = Vec3::new(-tangent.z, 0., tangent.x).normalize_or(Vec3::Z);
        let along = across.cross(Vec3::Y);
        let up = Vec3::Y;
        // Anchor each arrow at the exact contact point. Feather vanes,
        // binding and bronze shoes separate the shaft from pale paving.
        for (i, tip) in tips.into_iter().enumerate() {
            let base = wire.ends[i];
            let axis = (up + along * if i == 0 { 0.14 } else { -0.14 }).normalize();
            let foot = tip - axis * ((tip.y - base.y) / axis.y);
            self.rod_artifact(foot, tip + axis * 0.38, 0.039, "#63402e");
            self.crystal_artifact(foot, foot + axis * 0.19, 0.112, "#344553", 1.);
            self.rod_artifact(foot + axis * 0.10, foot + axis * 0.15, 0.082, "#d09747");
            self.rod_artifact(tip - axis * 0.07, tip + axis * 0.079, 0.067, "#283e43");
            self.rod_artifact(tip - axis * 0.026, tip + axis * 0.026, 0.078, "#fac46d");
            for side in [along, -along, across, -across] {
                let from = tip + axis * 0.086;
                let to = tip + axis * 0.31 + side * 0.102;
                self.add(
                    BALL,
                    (from + to) * 0.5,
                    v(0.044, 0.15, 0.040),
                    device_side(wire.friendly),
                    Quat::from_rotation_arc(up, (to - from).normalize()),
                    1.,
                );
            }
            self.rod_artifact(tip + axis * 0.33, tip + axis * 0.38, 0.05, "#e4b057");
        }
        if g.wire_open(wire) {
            self.line(tips[0], tips[1], 0.026, color("#6a4229"), 1.);
            self.line(
                tips[0] + up * 0.016,
                tips[1] + up * 0.016,
                0.014,
                color("#ffe097"),
                1.,
            );
        }

        // The bell hangs on the left, clear of Silvo's bow. Pivot it
        // about the hook and keep the clapper and rim attached.
        let hook = tips[0] + tangent * 0.32 + up * 0.39;
        self.rod_artifact(tips[0] + up * 0.33 - along * 0.05, hook, 0.026, "#8c6940");
        let k = (wire.ring / 0.8).clamp(0., 1.);
        let swing = if reduced {
            0.
        } else {
            k * 0.72 * (k * TAU * 3.).sin()
        };
        let rot = Quat::from_axis_angle(across, swing);
        let axis = rot * up;
        self.rod_artifact(hook, hook - axis * 0.15, 0.025, "#63402e");
        self.spin(
            CONE,
            hook - axis * 0.18,
            v(0.154, 0.22, 0.154),
            "#dc943e",
            rot,
        );
        self.spin(
            TORUS,
            hook - axis * 0.285,
            v(0.154, 0.18, 0.154),
            "#ffe396",
            rot,
        );
        self.draw(BALL, hook - axis * 0.30, Vec3::splat(0.047), "#60412e");
        if k > 0. {
            for sign in [-1., 1.] {
                for tilt in [-0.50, 0., 0.50] {
                    let ray = (along * sign + up * tilt).normalize();
                    let from = hook + ray * if reduced { 0.3 } else { 0.3 + 0.34 * (1. - k) };
                    self.line(from, from + ray * 0.19, 0.023, color("#ffdb78"), k);
                }
            }
        }
    }

    fn ice_root(&mut self, a: Vec3, b: Vec3, t: f32, reduced: bool, friendly: bool) {
        let tangent = (b - a).normalize_or_zero();
        let side = Vec3::new(-tangent.z, 0., tangent.x);
        let count = ((b - a).length() * 5.).ceil().clamp(7., 26.) as usize;
        let point = |i: usize| {
            let u = i as f32 / count as f32;
            a.lerp(b, u) + side * (u * TAU * 3.).sin() * 0.045 - Vec3::Y * 0.09
        };
        for i in 0..count {
            let p = point(i);
            let q = point(i + 1);
            self.rod_artifact(p, q, 0.075, "#477e9e");
            self.line(
                p + Vec3::Y * 0.06,
                q + Vec3::Y * 0.06,
                0.025,
                color("#b9f5ff"),
                0.92,
            );
            if i % if reduced { 4 } else { 2 } == 0 {
                let h = 0.10 + (i as f32 * 2.1).sin().abs() * 0.12;
                let tip = p + Vec3::Y * h + side * if i % 4 == 0 { 0.06 } else { -0.06 };
                self.crystal_artifact(p, tip, 0.11, "#8ce7ff", 0.86);
                if !reduced && (i as f32 * 1.4 + t * 3.).sin() > 0.7 {
                    self.fade(LIGHT, tip, Vec3::splat(0.06), color("#dffbff"), 0.6);
                }
            }
        }
        for p in [a, b] {
            for sign in [-1., 1.] {
                let at = p + side * 0.30 * sign - Vec3::Y * 0.06;
                self.add(
                    CHIP,
                    at,
                    v(0.084, 0.23, 0.072),
                    device_side(friendly),
                    Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + side * sign * 0.58).normalize()),
                    0.9,
                );
            }
        }
    }

    fn ice_bloom(
        &mut self,
        g: &Game,
        bud: &broto_sim::Defense,
        partner: Option<&broto_sim::Defense>,
        reduced: bool,
    ) {
        let age = bud.pulse_age;
        let first = (age - bud.age).abs() < 0.001;
        let partner = partner.filter(|_| !first);
        let end = partner.map_or(bud.pos, |b| b.pos);
        let width = if first {
            broto_sim::ICEBUD_RADIUS
        } else {
            broto_sim::ICEBUD_PULSE_RADIUS
        };
        let count = if reduced {
            11
        } else if partner.is_some() {
            31
        } else {
            21
        };
        for i in 0..count {
            let angle = i as f32 * 2.4;
            let dir = v(angle.cos(), 0., angle.sin());
            let reach = ((i * 7 % count) as f32 / count as f32).sqrt().max(0.24);
            let along = ((angle * 0.69).sin() * 0.68 + 0.5).clamp(0., 1.);
            let from = bud.pos.lerp(end, along);
            let u = ((age - reach * 0.22) / 0.47).clamp(0., 1.);
            if u <= 0. || u >= 1. {
                continue;
            }
            // Ignore only the pot emitting this part of the pulse, just as
            // the attack does. Stop each frost shoot at walls and steps.
            let at = from + dir * width * reach;
            let floor = at.with_y(g.world.support_below(at, 0., at.y));
            let emitter = if along > 0.5 {
                partner.unwrap_or(bud)
            } else {
                bud
            };
            if (floor.y - from.y).abs() > 0.34
                || !g.clear_from_defense(
                    emitter.id,
                    from + Vec3::Y * 0.45,
                    floor + Vec3::Y * 0.14,
                    0.,
                )
            {
                continue;
            }
            let base = floor + Vec3::Y * if floor.y > 0.003 { 0.04 } else { 0.115 };
            let h = (u * 3.7).min(1.) * (1. - u * u);
            let tip = base + (Vec3::Y * (0.29 + 0.28 * reach) + dir * 0.19) * h;
            self.crystal_artifact(
                base,
                tip,
                0.14 * h,
                if i % 3 == 0 { "#e7feff" } else { "#73d6ff" },
                0.95 * h,
            );
            self.fade(
                GLOW,
                base,
                v(0.44, 0.14, 0.44) * h,
                device_side(bud.friendly),
                0.44 * h,
            );
            if !reduced {
                self.add(
                    CHIP,
                    tip + Vec3::Y * 0.17 * u,
                    v(0.046, 0.085, 0.046) * h,
                    color("#ebfdff"),
                    rot(angle, angle + u, 0.45),
                    h,
                );
            }
        }
    }

    fn petal_vortex(&mut self, g: &Game, pool: &Whirlpool, steady: bool) {
        let fade = pool.fade();
        let open = pool.warning();
        let radius = pool.radius() * (0.13 + 0.87 * fade.sqrt());
        let center = pool.center + Vec3::Y * 0.15;
        let edge = device_side(pool.friendly);
        let foam = color("#e7ffff");
        let water = color("#1caacb");
        let turn = if steady { 0. } else { pool.age * 4.1 };
        // A broad current leads the crest, then contracts with the pull.
        // Staggered ends and spray keep the three curls distinct.
        let count = if steady { 9 } else { 16 };
        for arm in 0..3 {
            let offset = arm as f32 * TAU / 3. - turn;
            let mut last = center;
            for step in 1..=count {
                let u = step as f32 / count as f32;
                let angle = offset + 3.95 * u - (1. - fade) * u;
                let ray = v(angle.sin(), 0., angle.cos());
                let wish = center + ray * radius * u;
                let crest = (u * std::f32::consts::PI).sin().max(0.).sqrt();
                let height = 0.08 + 0.12 * crest + (1. - u) * (1. - fade) * 0.58;
                let end = wish + Vec3::Y * height;
                if !broto_sim::space::visible_segment(&g.world.obstacles, center, end, 0.01) {
                    break;
                }
                let path = end - last;
                let along = path.x.atan2(path.z);
                let q = Quat::from_rotation_y(along);
                let half = path.length() * 0.74;
                let width = (0.11 + 0.42 * crest) * (0.36 + fade * 0.64);
                let middle = last.lerp(end, 0.5);
                let surface = middle.with_y(center.y + 0.012 * arm as f32);
                self.add(
                    POOL,
                    surface,
                    v(width * 1.14, height * 0.95, half),
                    water.lerp(edge, u * u),
                    q,
                    fade * 0.56,
                );
                self.add(
                    BALL,
                    middle,
                    v(width * 0.41, 0.034 + 0.07 * crest, half * 0.91),
                    color("#52e4e6").lerp(edge, u * u),
                    q,
                    fade * 0.74,
                );
                let roll = 0.045 * (angle * 1.8).cos();
                let lip = middle + ray * (width * 0.35) + Vec3::Y * (0.029 + roll);
                self.add(
                    BALL,
                    lip,
                    v(0.034 + crest * 0.047, 0.052, half * 0.83),
                    foam,
                    q,
                    0.84 * fade,
                );
                if !steady && step % 2 == 0 {
                    let splash = (pool.age * 2.75 + step as f32 * 0.41).fract();
                    let height = splash * (1. - splash);
                    let p = lip - ray * splash * 0.22 + Vec3::Y * height * (0.64 + 1.05 * u);
                    self.fade(LIGHT, p, v(0.15, 0.25, 0.15) * height, foam, fade * 0.84);
                }
                if step % 4 == 2 {
                    let spin = rot(-0.23, along + 0.47, 0.38);
                    let tint = color(if arm == 0 { "#fff0be" } else { "#ff8aba" });
                    let at = middle + Vec3::Y * 0.115;
                    self.add(BALL, at, v(0.126, 0.054, 0.26), tint, spin, fade);
                    self.add(
                        BALL,
                        at + ray * 0.049,
                        v(0.070, 0.058, 0.16),
                        color("#ffe9f3"),
                        spin,
                        fade,
                    );
                }
                last = end;
            }
        }
        self.fade(
            GLOW,
            center + Vec3::Y * 0.18,
            Vec3::splat(0.56 + open * 0.49),
            water,
            0.62 * fade,
        );
    }

    fn forge_barrier(&mut self, leaf: &Leaf, emitter: Vec3, local: bool, steady: bool, time: f32) {
        let progress = if steady { 1. } else { leaf.projection };
        let project = (progress * 3.).min(1.);
        let fill = ((progress - 0.22) / 0.78).clamp(0., 1.);
        let fill = fill * fill * (3. - 2. * fill);
        let side = leaf.side();
        let face = Quat::from_rotation_y(-leaf.pose.yaw) * Quat::from_rotation_x(-FRAC_PI_2);
        let anchor = leaf.center() - side * leaf.width * if local { 0.24 } else { 0.46 } - Vec3::Y * if local { 0.072 } else { 0.36 };
        let hub = emitter.lerp(anchor, project);
        let center = hub.lerp(leaf.center(), fill);
        let width = leaf.width * fill;
        let height = leaf.half_height() * fill;
        let hot = color("#ff963a").lerp(color("#fff4bb"), leaf.hit);
        let brass = color("#ffdf85");
        let glow = if leaf.raised { 1. - progress } else { 0. };
        self.fade(
            GLOW,
            emitter,
            Vec3::splat(0.17 + 0.25 * glow),
            hot,
            0.62 + glow * 0.35,
        );
        // Concentric heat ripples travel with the gauntlet. Fade them out
        // before they can reach the player's sight line.
        let path = hub - emitter;
        if !steady && path.length_squared() > 0.0025 {
            let facing = Quat::from_rotation_arc(Vec3::Y, path.normalize());
            let phase = time * 1.55;
            for i in 0..3 {
                let u = (phase + i as f32 / 3.).fract();
                let width = (0.055 + 0.100 * u) * (1. + 0.14 * leaf.hit);
                let fade = (std::f32::consts::PI * u).sin() * if local { 0.72 } else { 0.83 };
                let pulse = emitter.lerp(hub, u);
                let tone = color("#ff6b2d").lerp(color("#ffd0a1"), 1. - u);
                self.add(RING, pulse, v(width, 1., width), tone, facing, fade);
                self.add(DISC, pulse, v(width, 1., width), tone, facing, fade * 0.19);
            }
        }
        if fill <= 0.001 {
            return;
        }
        let material = if leaf.friendly { "#55c5d6" } else { "#ff6745" };
        let tint = color(material).lerp(hot, leaf.hit * 0.54);
        let size = v(width, 1., height);
        self.add(
            DISC,
            center,
            size,
            tint,
            face,
            if local { 0.23 } else { 0.39 },
        );
        self.add(RING, center, size, hot, face, 0.91);
        self.add(RING, center, size * 0.95, brass, face, 0.61);
        self.add(RING, center, size * 0.90, tint, face, 0.52);
        // A small brass socket and four pairs of rivets leave the sight line open.
        self.add(RING, hub, Vec3::splat(0.155), brass, face, 0.98);
        self.add(DISC, hub, Vec3::splat(0.068), hot, face, 0.27);
        self.fade(GLOW, hub, Vec3::splat(0.29 + 0.20 * leaf.hit), hot, 0.55);
        let edge = |a: f32| side * width * a.cos() + Vec3::Y * height * a.sin();
        for corner in 0..4 {
            let angle = (corner as f32 + 0.5) * FRAC_PI_2;
            let joint = center + edge(angle) * 0.81;
            for sign in [-1., 1.] {
                let end = center + edge(angle + 0.17 * sign) * 0.95;
                self.line(joint, end, 0.035, brass, 0.83);
                self.fade(LIGHT, end, Vec3::splat(0.06), hot, 0.93);
            }
        }
        if leaf.hit > 0. && !steady {
            self.add(
                RING,
                center,
                size * (1. - leaf.hit * 0.52),
                brass,
                face,
                0.38 * leaf.hit,
            );
        }
    }

    fn folded_leaf(&mut self, leaf: &Leaf, emitter: Vec3, local: bool, steady: bool) {
        let age = if steady { 1. } else { leaf.projection };
        let grow = (age * 3.75).min(1.);
        let rise = ((age - 0.24) / 0.58).clamp(0., 1.);
        let open = ((age - 0.32) / 0.68).clamp(0., 1.);
        let spread = open * open * (3. - 2. * open);
        let opacity = if local { 0.19 } else { 0.34 };
        let forward = direction(leaf.pose.yaw, 0.);
        let side = leaf.side();
        // Grow from the same bud in both views. A lateral vein receives
        // the stalk, keeping the pad and the centre of the face clear.
        let offset = if local {
            side * leaf.width * 0.26 - Vec3::Y * 0.32
        } else {
            side * leaf.width * 0.43 - Vec3::Y * 0.20
        };
        let seat = leaf.center() - offset;
        let root = if local {
            emitter + forward * 0.12 + Vec3::Y * 0.046 + side * 0.065
        } else {
            emitter + forward * 0.42 + Vec3::Y * 0.07 - side * 0.10
        };
        let bend = seat - forward * 0.076 - Vec3::Y * if local { 0.070 } else { 0.38 };
        let arc = |t| {
            let b = root.lerp(bend, t);
            emitter.lerp(root, t).lerp(b, t).lerp(b.lerp(bend.lerp(seat, t), t), t)
        };
        let mut start = emitter;
        for i in 1..=9 {
            let t = (i as f32 / 9.).min(grow);
            let end = arc(t);
            let width = (0.042 - t * 0.021) * if local { 0.84 } else { 1. };
            self.rod_artifact(start, end, width, "#4d9955");
            self.draw(BALL, end, Vec3::splat(width), "#4d9955");
            start = end;
            if t >= grow { break; }
        }
        let bud = (0.023 + 0.043 * (1. - spread)) * grow;
        self.draw(BALL, start, v(bud, bud * 1.2, bud), "#8ccb69");
        if rise <= 0.001 { return; }
        let center = seat + side * offset.dot(side) * spread + Vec3::Y * offset.y * rise;
        let height = leaf.half_height() * rise;
        let width = leaf.width * (0.028 * rise + 0.972 * spread);
        // Match the visible membrane to the exact ellipse used by hit tests.
        let q = Quat::from_rotation_y(-leaf.pose.yaw) * Quat::from_rotation_x(-FRAC_PI_2);
        let wear = (leaf.hp / leaf.max_hp()).clamp(0., 1.);
        let base = color("#40783c").lerp(color("#a3d77b"), leaf.hit * 0.6);
        let front = center + forward * 0.012;
        self.add(DISC, center, v(width, 1., height), base, q, opacity);
        let panel = color("#95d478").lerp(color("#e6ffa7"), leaf.hit * 0.55);
        for i in -2..=2 {
            let u = i as f32 * 0.34;
            let h = height * (1. - u * u).sqrt();
            self.add(
                DISC,
                front + side * width * u,
                v(width * 0.206, 1., h * 0.90),
                panel,
                q,
                opacity * 0.52,
            );
        }
        let spine = front + forward * 0.012;
        let vein = color("#c4e88d");
        let junction = spine + Vec3::Y * height * 0.12;
        self.line(start, junction, 0.023, vein, 0.67);
        for sign in [-1., 1.] {
            let vein_tip = front - side * width * (0.68 + 0.09 * sign)
                + Vec3::Y * height * (0.37 + 0.18 * sign);
            self.line(start, vein_tip, 0.015, vein, 0.53 * spread);
        }
        self.line(
            spine - Vec3::Y * height * 0.91,
            spine + Vec3::Y * height * 0.89,
            0.031,
            color("#d3e89d"),
            if local { 0.24 } else { 0.66 },
        );
        for i in 0..4 {
            let y = -0.68 + i as f32 * 0.40;
            let tip_y = (y + 0.20).clamp(-0.86, 0.86);
            let reach = width * (1. - tip_y * tip_y).sqrt() * 0.89;
            let unfurl = ((open - (y + 0.68) * 0.17) * 1.85).clamp(0., 1.);
            for sign in [-1., 1.] {
                let a = spine + Vec3::Y * y * height;
                let b = front + side * sign * reach + Vec3::Y * tip_y * height;
                self.line(
                    a,
                    a.lerp(b, unfurl),
                    0.021,
                    color("#b9db86"),
                    if local { 0.33 } else { 0.71 },
                );
            }
        }
        let rim = device_side(leaf.friendly);
        for i in 0..20 {
            let a = i as f32 * TAU / 20.;
            let b = (i + 1) as f32 * TAU / 20.;
            let edge = |a: f32| center + side * (width * a.cos()) + Vec3::Y * (height * a.sin());
            self.line(
                edge(a),
                edge(b),
                0.033,
                rim.lerp(color("#dfe6a0"), wear * 0.42),
                0.85 + leaf.hit * 0.15,
            );
        }
        if wear < 0.6 {
            let a = front + side * width * 0.43 + Vec3::Y * 0.35;
            let b = front + side * width * 0.19 + Vec3::Y * 0.13;
            let c = front + side * width * 0.52 - Vec3::Y * 0.04;
            self.line(a, b, 0.024, color("#455f38"), 0.85);
            self.line(b, c, 0.024, color("#455f38"), 0.85);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunting_wire_matches_the_trigger_and_swings_only_on_alert() {
        let mut g = Game::new(broto_sim::Config::default(), 5);
        g.world.obstacles.clear();
        let draw = |ring, steady| {
            let wire = Wire {
                id: 1,
                owner: 0,
                friendly: true,
                ends: [-Vec3::X, Vec3::X],
                life: 1.,
                hp: [28.; 2],
                ring,
            };
            let mut list = DrawList(Vec::new());
            list.hunting_wire(&g, &wire, steady);
            assert!(list.0.iter().all(|p| p.transform.is_finite()));
            let strands = list
                .0
                .iter()
                .filter(|p| p.mesh == LINE && p.transform.y_axis.length() > 1.)
                .collect::<Vec<_>>();
            if ring == 0. {
                let thread = strands[0].transform;
                for (sign, end) in [-0.5, 0.5].into_iter().zip(wire.tips()) {
                    assert!(thread.transform_point3(Vec3::Y * sign).distance(end) < 0.001);
                }
            } else {
                assert!(strands.is_empty());
            }
            list.0.iter().find(|p| p.mesh == TORUS).unwrap().transform
        };
        assert_eq!(draw(0., false), draw(0.6, true));
        assert_ne!(draw(0., false), draw(0.6, false));
    }

    #[test]
    fn currents_contract_with_the_pull_in_both_motion_settings() {
        let mut g = Game::new(broto_sim::Config::default(), 5);
        g.world.obstacles.clear();
        let draw = |age, steady| {
            let pool = Whirlpool {
                owner: 0,
                friendly: true,
                center: Vec3::ZERO,
                age,
            };
            let mut list = DrawList(Vec::new());
            list.petal_vortex(&g, &pool, steady);
            let mut extent = 0_f32;
            for i in &list.0 {
                assert!(i.transform.is_finite() && !matches!(i.mesh, DISC | RING));
                if i.mesh == POOL {
                    let p = i.transform.w_axis;
                    extent = extent.max(p.x.hypot(p.z));
                }
            }
            (extent, list.0.len())
        };
        for steady in [true, false] {
            let (open, _) = draw(0.4, steady);
            let (closing, _) = draw(0.68, steady);
            assert!(open > 3. && closing > 1. && closing < open * 0.75);
        }
        assert!(draw(0.4, true).1 < draw(0.4, false).1);
    }
}
