//! Close attacks use their simulation footprint and clock, including when
//! the boss turns. Keep the center unobstructed for a player standing in it.
use super::*;

impl DrawList {
    pub(super) fn strike(
        &mut self,
        z: &broto_sim::Enemy,
        center: Vec3,
        radius: f32,
        tint: Vec3,
        reduced: bool,
    ) {
        let p = center + Vec3::Y * 0.14;
        let impact = z.wind <= 0.;
        let t = if impact {
            1. - z.attack
        } else {
            (1. - z.wind / z.melee_windup()).clamp(0., 1.)
        };
        let follow = z.combo_attack_step() == 2;
        let light = tint.lerp(Vec3::ONE, if follow { 0.65 } else { 0.45 });
        let opacity = if impact { z.attack } else { 0.56 + t * 0.44 };
        let direction = |a: f32| v(a.sin(), 0., a.cos());
        if !impact {
            self.fade(
                DISC,
                p - Vec3::Y * 0.012,
                v(radius, 1., radius),
                tint,
                0.09 + 0.07 * t,
            );
            self.fade(RING, p, v(radius, 1., radius), tint, 0.94);
            self.fade(
                RING,
                p + Vec3::Y * 0.016,
                v(radius * t, 1., radius * t),
                light,
                0.85,
            );
            // The follow-up gets a second narrow rim inside the danger
            // footprint. The outer edge is always the damage boundary.
            if follow {
                self.fade(
                    RING,
                    p + Vec3::Y * 0.024,
                    v(radius * 0.92, 1., radius * 0.92),
                    light,
                    0.70,
                );
            }
        }
        match z.kind.as_str() {
            "sucata" => {
                // Six fissures across the floor. The shock front never rises
                // above the legs, leaving the jump clear to read.
                if impact {
                    let r = radius * (1. - (1. - t).powi(5));
                    for y in [0.08, 0.19] {
                        self.fade(RING, p + Vec3::Y * y, v(r, 1., r), light, opacity);
                    }
                }
                let outer = radius * if impact { 0.97 } else { 0.985 - 0.24 * t };
                for i in 0..6 {
                    let a = i as f32 * TAU / 6.;
                    let end = p + direction(a) * outer;
                    let bend = p + direction(a + 0.09) * outer * 0.76;
                    self.line(end, bend, 0.054, tint, opacity);
                    self.line(
                        bend,
                        p + direction(a - 0.08) * outer * 0.59,
                        0.038,
                        light,
                        opacity,
                    );
                    if impact && !reduced {
                        let pos = end + Vec3::Y * (t * (1. - t) * 1.56);
                        self.add(
                            CHIP,
                            pos,
                            v(0.11, 0.13, 0.16),
                            tint,
                            rot(t * 4., a, 0.),
                            opacity,
                        );
                    }
                }
            }
            "matriarca" => {
                // Crystal points break the surface at the rim, never at eye level.
                let n = if reduced {
                    5
                } else if follow {
                    13
                } else {
                    9
                };
                for i in 0..n {
                    let a = TAU * i as f32 / n as f32;
                    let q = p + direction(a) * radius * 0.81;
                    let h = if impact {
                        0.30 + 0.65 * (1. - (2. * t - 1.).powi(2))
                    } else {
                        0.07 + 0.21 * t
                    };
                    self.add(
                        CONE,
                        q + Vec3::Y * h * 0.45,
                        v(0.13, h, 0.13),
                        tint,
                        rot(-0.12, a, 0.),
                        opacity,
                    );
                    self.line(q, p + direction(a) * radius * 0.53, 0.041, light, opacity);
                }
            }
            "faroleiro" => {
                let axis = (center - z.pos).normalize_or_zero();
                let side = axis.cross(Vec3::Y);
                for i in 0..3 {
                    let tip = p + axis * radius * ((i as f32 - 1.) * 0.52 + 0.38 * t);
                    for sign in [-1., 1.] {
                        let tail = tip + side * sign * 0.39 - axis * 0.31;
                        self.line(tip, tail, 0.07, light, opacity);
                        if impact {
                            let rise = Vec3::Y * (0.28 + 0.14 * i as f32);
                            self.line(
                                tail + rise - axis * 0.54,
                                tail + rise + axis * 0.83,
                                0.046,
                                tint,
                                opacity,
                            );
                        }
                    }
                }
            }
            _ => {
                let steps = if reduced { 5 } else { 10 };
                let sweep = if follow { -1. } else { 1. };
                let start = sweep * if impact { 1.6 + 0.9 * t } else { 1.6 * t };
                for side in [0., TAU * 0.5] {
                    let mut last = p + direction(side + start) * radius * 0.69;
                    for i in 1..=steps {
                        let k = i as f32 / steps as f32;
                        let next = p
                            + direction(side + start + sweep * 1.74 * k)
                                * radius
                                * (0.69 + k * 0.18)
                            + Vec3::Y * if impact { k * 0.46 } else { 0. };
                        self.line(
                            last,
                            next,
                            0.025 + 0.062 * k,
                            light,
                            opacity * (0.2 + 0.8 * k),
                        );
                        last = next;
                    }
                }
            }
        }
    }
}
