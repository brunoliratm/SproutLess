//! Static devices and the short, authoritative paths of their effects.
use super::*;
use broto_sim::artifacts::{Leaf, Wire};
use broto_sim::space::direction;

fn device_side(friendly: bool) -> Vec3 {
    color(if friendly { "#9dd8c3" } else { "#ff906b" })
}

impl DrawList {
    pub(super) fn artifacts(&mut self, g: &Game, t: f32, reduced: bool) {
        for wire in &g.artifacts.wires {
            if wire.life > 0. {
                self.hunting_wire(g, wire);
            }
        }
        for m in &g.artifacts.marks {
            if m.friendly {
                let fade = (m.life / 0.45).clamp(0., 1.);
                let pos = m.pos + Vec3::Y * 0.14;
                let r = 0.62 + (t * 7.).sin() * 0.05;
                self.fade(DISC, pos, v(r, 1., r), color("#dcaa59"), fade * 0.12);
                self.fade(
                    RING,
                    pos + Vec3::Y * 0.008,
                    v(r, 1., r),
                    color("#ffd27d"),
                    fade * 0.92,
                );
                for i in 0..4 {
                    let angle = i as f32 * TAU / 4.;
                    let ray = v(angle.sin(), 0., angle.cos());
                    self.line(
                        pos + ray * (r - 0.1),
                        pos + ray * (r + 0.08),
                        0.025,
                        color("#ffe8a7"),
                        fade,
                    );
                }
            }
        }
        for garden in &g.artifacts.gardens {
            if let Some([a, b]) = g.garden_link(garden) {
                self.ice_root(a, b, t, reduced, garden.friendly);
            }
        }
        for leaf in &g.artifacts.shields {
            if let Some(leaf) = g.live_leaf(leaf) {
                self.folded_leaf(&leaf, leaf.friendly && leaf.owner == 0);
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

    fn hunting_wire(&mut self, g: &Game, wire: &Wire) {
        let tips = wire.tips();
        let tangent = (tips[1] - tips[0]).normalize_or_zero();
        let side = Vec3::new(-tangent.z, 0., tangent.x);
        for (i, tip) in tips.into_iter().enumerate() {
            let base = wire.ends[i] + Vec3::Y * 0.12;
            let shaft = tip + Vec3::Y * 0.11;
            self.spin(
                BOX,
                base + Vec3::Y * 0.025,
                v(0.26, 0.10, 0.26),
                "#78654d",
                Quat::from_rotation_y(0.45),
            );
            self.rod_artifact(base, shaft, 0.065, "#936a44");
            self.rod_artifact(tip - side * 0.18, tip + side * 0.16, 0.035, "#e8c998");
            self.crystal_artifact(tip + side * 0.12, tip + side * 0.25, 0.14, "#9a9e96", 1.);
            for sign in [-1., 1.] {
                self.spin(
                    BOX,
                    tip - side * 0.15 + tangent * sign * 0.055,
                    v(0.065, 0.13, 0.11),
                    "#a45f35",
                    Quat::from_rotation_arc(Vec3::X, tangent),
                );
            }
            self.fade(
                RING,
                base + Vec3::Y * 0.035,
                v(0.23, 1., 0.23),
                device_side(wire.friendly),
                0.55,
            );
        }
        if g.wire_open(wire) {
            // Match the exact triggering height. A taut low filament remains
            // visible when the player crouches or approaches from either side.
            self.line(tips[0], tips[1], 0.022, color("#d9b578"), 0.98);
            self.line(
                tips[0] + Vec3::Y * 0.018,
                tips[1] + Vec3::Y * 0.018,
                0.009,
                color("#fff0af"),
                0.66,
            );
        }
        let bell = tips[1] - tangent * 0.14 + Vec3::Y * 0.24;
        self.rod_artifact(
            tips[1] + Vec3::Y * 0.10,
            bell + Vec3::Y * 0.07,
            0.026,
            "#8e754b",
        );
        self.spin(CONE, bell, v(0.22, 0.24, 0.22), "#d6a34e", Quat::IDENTITY);
        self.spin(
            TORUS,
            bell - Vec3::Y * 0.105,
            v(0.21, 0.04, 0.21),
            "#f6d187",
            Quat::IDENTITY,
        );
        self.draw(BALL, bell - Vec3::Y * 0.13, Vec3::splat(0.067), "#6b523b");
        if wire.ring > 0. {
            let k = (wire.ring / 0.8).clamp(0., 1.);
            for i in 0..3 {
                let radius = 0.16 + i as f32 * 0.15 + 0.58 * (1. - k);
                self.add(
                    RING,
                    bell,
                    v(radius, 1., radius),
                    color("#ffda85"),
                    Quat::from_rotation_x(FRAC_PI_2),
                    k * (0.86 - i as f32 * 0.2),
                );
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
        self.fade(
            RING,
            a - Vec3::Y * 0.11,
            v(0.36, 1., 0.36),
            device_side(friendly),
            0.62,
        );
        self.fade(
            RING,
            b - Vec3::Y * 0.11,
            v(0.36, 1., 0.36),
            device_side(friendly),
            0.62,
        );
    }

    fn folded_leaf(&mut self, leaf: &Leaf, local: bool) {
        let opacity = if local { 0.42 } else { 0.94 };
        let center = leaf.center();
        let forward = direction(leaf.pose.yaw, 0.);
        let side = leaf.side();
        let q = Quat::from_rotation_arc(Vec3::Z, forward);
        let height = leaf.half_height();
        let wear = (leaf.hp / 160.).clamp(0., 1.);
        let base = color("#40783c").lerp(color("#a3d77b"), leaf.hit * 0.6);
        let front = center + forward * 0.055;
        self.add(
            BALL,
            center,
            v(leaf.width * 2., height * 2., 0.16),
            base,
            q,
            opacity,
        );
        let panel = color("#6fae5b").lerp(color("#cce8a3"), leaf.hit * 0.55);
        for i in -2..=2 {
            let u = i as f32 * 0.34;
            let h = height * (1. - u * u).sqrt();
            self.add(
                BALL,
                front + side * leaf.width * u,
                v(leaf.width * 0.49, h * 1.86, 0.12),
                panel,
                q,
                opacity * 0.79,
            );
        }
        let spine = front + forward * 0.045;
        self.rod_artifact(
            spine - Vec3::Y * height * 0.91,
            spine + Vec3::Y * height * 0.89,
            0.035,
            "#d3e89d",
        );
        for i in 0..4 {
            let y = -0.68 + i as f32 * 0.40;
            let tip_y = (y + 0.20).clamp(-0.86, 0.86);
            let width = leaf.width * (1. - tip_y * tip_y).sqrt() * 0.89;
            for sign in [-1., 1.] {
                let a = spine + Vec3::Y * y * height;
                let b = front + side * sign * width + Vec3::Y * tip_y * height;
                self.rod_artifact(a, b, 0.021, "#b9db86");
            }
        }
        let rim = device_side(leaf.friendly);
        for i in 0..20 {
            let a = i as f32 * TAU / 20.;
            let b = (i + 1) as f32 * TAU / 20.;
            let edge =
                |a: f32| center + side * (leaf.width * a.cos()) + Vec3::Y * (height * a.sin());
            self.line(
                edge(a),
                edge(b),
                0.033,
                rim.lerp(color("#dfe6a0"), wear * 0.42),
                0.62 + leaf.hit * 0.26,
            );
        }
        if wear < 0.6 {
            let a = front + side * leaf.width * 0.43 + Vec3::Y * 0.35;
            let b = front + side * leaf.width * 0.19 + Vec3::Y * 0.13;
            let c = front + side * leaf.width * 0.52 - Vec3::Y * 0.04;
            self.line(a, b, 0.024, color("#455f38"), 0.85);
            self.line(b, c, 0.024, color("#455f38"), 0.85);
        }
    }
}
