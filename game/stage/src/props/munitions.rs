use super::*;

impl DrawList {
    pub(super) fn shot_head(
        &mut self,
        kind: &str,
        tip: Vec3,
        q: Quat,
        tint: Vec3,
        r: f32,
        spin: f32,
    ) {
        let axis = q * Vec3::Y;
        match kind {
            "arrow" | "arqueiro" => {
                self.arrow(tip, q, tint);
                return;
            }
            "harpoon" | "mergulhador" => {
                self.shot_line(tip - axis * 0.53, tip, 0.047, color("#9a7344"), 0.97);
                let base = tip - axis * 0.18;
                for side in [-1., 1.] {
                    self.shot_line(base + q * (Vec3::X * 0.11 * side), tip, 0.045, tint, 0.99);
                }
                self.shot_line(tip - axis * 0.43, tip - axis * 0.32, 0.077, Vec3::ONE, 0.96);
                return;
            }
            _ => {}
        }

        // Thrown fruit tumbles through its arc. Bolts rotate about their path,
        // preserving the direction of the point and the connection to the trail.
        let frame = match kind {
            "melancia" | "cebola" | "coco" | "bananeira" | "kernel" | "milho" => {
                q * Quat::from_rotation_x(spin)
            }
            "slime" | "cuspidor" | "honey" | "apicultor" => q,
            _ => q * Quat::from_rotation_y(spin),
        };
        let straight = Quat::IDENTITY;
        // Keep the detailed surfaces in the camera-faded particle pass, just
        // like the original projectile heads. All offsets and scales are local
        // to the flight and proportional to its physical size.
        let mut part = |mesh, offset: Vec3, scale: Vec3, tone, turn| {
            self.add(
                mesh,
                tip + frame * (offset * r),
                scale * r,
                tone,
                frame * turn,
                0.99,
            );
        };
        match kind {
            "melancia" => {
                // A slice with the rind, pale pith and dark seeds exposed.
                part(
                    LIGHT,
                    v(0., -0.27, 0.),
                    v(0.85, 0.57, 0.70),
                    color("#287843"),
                    straight,
                );
                part(
                    LIGHT,
                    v(0., -0.13, 0.),
                    v(0.82, 0.47, 0.67),
                    color("#adf084"),
                    straight,
                );
                part(CHIP, v(0., 0.17, 0.), v(0.91, 0.86, 0.72), tint, straight);
                for (x, y, z) in [
                    (-0.34, 0.26, 0.54),
                    (0.34, 0.14, 0.54),
                    (0.27, 0.32, -0.54),
                    (-0.34, 0.12, -0.54),
                ] {
                    part(
                        CHIP,
                        v(x, y, z),
                        v(0.080, 0.17, 0.062),
                        color("#461b2c"),
                        Quat::from_rotation_z(x),
                    );
                }
            }
            "cebola" => {
                // The violet bulb narrows into its neck; pale layers curve
                // around its shoulders on both sides as it turns over.
                part(
                    LIGHT,
                    v(0., -0.20, 0.),
                    v(0.75, 0.73, 0.71),
                    color("#8d4eac"),
                    straight,
                );
                part(LIGHT, v(0., 0.07, 0.), v(0.58, 0.78, 0.60), tint, straight);
                for side in [-1., 1.] {
                    part(
                        LIGHT,
                        v(side * 0.43, -0.09, 0.),
                        v(0.17, 0.54, 0.52),
                        color("#d9a6f0"),
                        Quat::from_rotation_z(side * 0.27),
                    );
                }
                part(
                    CHIP,
                    v(0., 0.69, 0.),
                    v(0.21, 0.30, 0.22),
                    color("#f3cae1"),
                    straight,
                );
            }
            "coco" => {
                // Fibrous husk and the three distinctive germination pores.
                part(
                    LIGHT,
                    Vec3::ZERO,
                    v(0.85, 0.95, 0.78),
                    color("#965b36"),
                    straight,
                );
                for side in [-1., 1.] {
                    part(
                        LIGHT,
                        v(side * 0.57, -0.13, 0.),
                        v(0.18, 0.66, 0.48),
                        tint,
                        Quat::from_rotation_z(side * -0.14),
                    );
                }
                for i in 0..3 {
                    let a = i as f32 * TAU / 3.;
                    part(
                        LIGHT,
                        v(0.28 * a.cos(), 0.84, 0.28 * a.sin()),
                        v(0.12, 0.11, 0.12),
                        color("#422b22"),
                        straight,
                    );
                }
            }
            "bananeira" => {
                // Interlocking segments give the curved peel a continuous
                // silhouette that survives the tumble and floor bounce.
                for side in [-1., 1.] {
                    part(
                        LIGHT,
                        v(0.08, side * 0.68, 0.),
                        v(0.32, 0.63, 0.36),
                        tint,
                        Quat::from_rotation_z(side * 0.55),
                    );
                }
                part(
                    LIGHT,
                    v(0.35, 0., 0.),
                    v(0.35, 0.60, 0.38),
                    color("#f8bd2d"),
                    straight,
                );
                part(
                    CHIP,
                    v(-0.18, 1.18, 0.),
                    v(0.18, 0.26, 0.20),
                    color("#907138"),
                    Quat::from_rotation_z(0.55),
                );
                part(
                    CHIP,
                    v(-0.17, -1.18, 0.),
                    v(0.18, 0.20, 0.20),
                    color("#76502c"),
                    Quat::from_rotation_z(-0.55),
                );
            }
            "slime" | "cuspidor" => {
                // A heavy bead of viscous spit with a stretched tail and a
                // small irregular shoulder, rather than a round green flash.
                part(LIGHT, v(0., 0.16, 0.), v(0.67, 0.94, 0.59), tint, straight);
                part(
                    LIGHT,
                    v(0.04, -0.67, 0.),
                    v(0.28, 0.71, 0.25),
                    color("#62a736"),
                    Quat::from_rotation_z(0.13),
                );
                part(
                    LIGHT,
                    v(-0.48, -0.24, 0.18),
                    v(0.23, 0.40, 0.25),
                    color("#82cd35"),
                    Quat::from_rotation_z(-0.25),
                );
                part(
                    LIGHT,
                    v(0.36, 0.37, 0.32),
                    v(0.20, 0.28, 0.16),
                    color("#ddff96"),
                    straight,
                );
            }
            "bat" => {
                // Narrow fangs and two swept violet vanes distinguish the
                // airborne spit even against the purple twilight maps.
                part(
                    CHIP,
                    v(0., -0.06, 0.),
                    v(0.37, 1.15, 0.38),
                    color("#bc61d3"),
                    straight,
                );
                for side in [-1., 1.] {
                    part(
                        CHIP,
                        v(side * 0.54, -0.38, 0.),
                        v(0.31, 0.77, 0.16),
                        tint,
                        Quat::from_rotation_z(side * 0.64),
                    );
                }
                part(
                    CHIP,
                    v(0., 0.69, 0.),
                    v(0.17, 0.44, 0.18),
                    color("#ffd7f4"),
                    straight,
                );
            }
            "honey" | "apicultor" => {
                part(
                    LIGHT,
                    v(0., 0.26, 0.),
                    v(0.70, 0.73, 0.67),
                    color("#d88820"),
                    straight,
                );
                part(LIGHT, v(0., -0.50, 0.), v(0.40, 0.88, 0.39), tint, straight);
                part(
                    CHIP,
                    v(0.32, 0.36, 0.47),
                    v(0.18, 0.29, 0.14),
                    color("#ffe6a0"),
                    straight,
                );
            }
            "cannon" => {
                // Heavy shot: a dark metal body with a glowing band and
                // a brass nose. The axial band holds its shape during roll.
                part(
                    LIGHT,
                    v(0., -0.04, 0.),
                    v(0.73, 0.93, 0.73),
                    color("#5d5360"),
                    straight,
                );
                part(LIGHT, v(0., -0.24, 0.), v(0.78, 0.16, 0.78), tint, straight);
                part(
                    CHIP,
                    v(0., 0.66, 0.),
                    v(0.54, 0.38, 0.54),
                    color("#cf9250"),
                    straight,
                );
            }
            "ice" | "geada" => {
                part(CHIP, v(0., -0.36, 0.), v(0.65, 1.45, 0.58), tint, straight);
                part(
                    CHIP,
                    v(0.22, 0.31, 0.32),
                    v(0.23, 0.82, 0.20),
                    color("#d3faff"),
                    Quat::from_rotation_z(-0.19),
                );
            }
            "crystal" => {
                // Amethyst fracture, with two offset shorter shards forming
                // a distinctive fork; stays compact during the boss volleys.
                part(CHIP, v(0., -0.18, 0.), v(0.54, 1.25, 0.56), tint, straight);
                for side in [-1., 1.] {
                    part(
                        CHIP,
                        v(side * 0.43, -0.45, 0.05),
                        v(0.30, 0.74, 0.32),
                        color("#a488ff"),
                        Quat::from_rotation_z(side * -0.38),
                    );
                }
                part(
                    CHIP,
                    v(0., 0.72, 0.),
                    v(0.23, 0.40, 0.24),
                    color("#ffd1f7"),
                    straight,
                );
            }
            "spark" => {
                // Three thin cuts of a zigzag read more clearly than a broad
                // sphere of energy, especially in an ambush at close range.
                part(
                    CHIP,
                    v(0., 0.23, 0.),
                    v(0.27, 0.99, 0.27),
                    tint,
                    Quat::from_rotation_z(-0.52),
                );
                part(
                    CHIP,
                    v(-0.14, -0.43, 0.),
                    v(0.22, 0.72, 0.22),
                    color("#b776ed"),
                    Quat::from_rotation_z(0.85),
                );
                part(
                    CHIP,
                    v(0.25, 0.68, 0.),
                    v(0.13, 0.41, 0.13),
                    color("#ffedf9"),
                    Quat::from_rotation_z(-0.52),
                );
            }
            "beacon" => {
                // The lighthouse sends a short, intense point with a golden
                // collar behind it; keeps the light's cone tightly collimated.
                part(CHIP, v(0., 0.12, 0.), v(0.28, 1.35, 0.28), tint, straight);
                part(
                    CHIP,
                    v(0., 0.58, 0.),
                    v(0.13, 0.60, 0.13),
                    color("#fff8c8"),
                    straight,
                );
                part(
                    LIGHT,
                    v(0., -0.62, 0.),
                    v(0.52, 0.18, 0.52),
                    color("#d5a73d"),
                    straight,
                );
            }
            "abacaxi" => {
                // A faceted seed with a small green crown trailing it.
                part(CHIP, v(0., 0.18, 0.), v(0.91, 1.04, 0.85), tint, straight);
                part(
                    LIGHT,
                    v(0., 0.66, 0.),
                    v(0.50, 0.48, 0.50),
                    color("#fff4a5"),
                    straight,
                );
                for side in [-1., 1.] {
                    part(
                        CHIP,
                        v(side * 0.29, -0.72, 0.),
                        v(0.23, 0.73, 0.29),
                        color("#a3da46"),
                        Quat::from_rotation_z(side * 0.55),
                    );
                }
            }
            "bambu" => {
                // Tapered cane, a light node and a darker cut tip.
                part(CHIP, Vec3::ZERO, v(0.39, 1.80, 0.39), tint, straight);
                part(
                    LIGHT,
                    v(0., -0.64, 0.),
                    v(0.46, 0.16, 0.46),
                    color("#ffec90"),
                    straight,
                );
                part(
                    CHIP,
                    v(0., 0.94, 0.),
                    v(0.28, 0.72, 0.28),
                    color("#549240"),
                    straight,
                );
            }
            "cacau" => {
                // Two lobes around the seam of a cocoa bean.
                part(
                    LIGHT,
                    Vec3::ZERO,
                    v(0.61, 1.03, 0.54),
                    color("#713621"),
                    straight,
                );
                for side in [-1., 1.] {
                    part(
                        LIGHT,
                        v(side * 0.34, 0., 0.),
                        v(0.49, 1.06, 0.60),
                        tint,
                        Quat::from_rotation_z(side * 0.12),
                    );
                }
            }
            "hortela" | "maracuja" => {
                // Mint sap has two leaf fins. Nectar keeps a violet calyx.
                let mint = kind == "hortela";
                let fins = if mint {
                    color("#88da58")
                } else {
                    color("#bb76d6")
                };
                let spread = if mint { 0.68 } else { 0.34 };
                part(LIGHT, v(0., 0.28, 0.), v(0.75, 0.86, 0.75), tint, straight);
                for side in [-1., 1.] {
                    part(
                        CHIP,
                        v(side * 0.40, -0.44, 0.),
                        v(0.33, 0.89, 0.32),
                        fins,
                        Quat::from_rotation_z(side * spread),
                    );
                }
                part(
                    LIGHT,
                    v(0., 0.91, 0.),
                    v(0.32, 0.32, 0.32),
                    color("#fffad5"),
                    straight,
                );
            }
            "lavanda" => {
                part(CHIP, v(0., 0.48, 0.), v(0.50, 0.95, 0.50), tint, straight);
                for side in [-1., 1.] {
                    part(
                        LIGHT,
                        v(side * 0.36, -0.14, 0.),
                        v(0.40, 0.72, 0.40),
                        color("#ab6de1"),
                        Quat::from_rotation_z(-side * 0.52),
                    );
                }
                part(
                    CHIP,
                    v(0., -0.82, 0.),
                    v(0.21, 0.62, 0.21),
                    color("#8cca6a"),
                    straight,
                );
            }
            "medico" => {
                part(LIGHT, v(0., -0.21, 0.), v(0.48, 0.89, 0.48), tint, straight);
                part(
                    CHIP,
                    v(0., 0.84, 0.),
                    v(0.17, 0.95, 0.17),
                    color("#d5faff"),
                    straight,
                );
                part(
                    LIGHT,
                    v(0., -0.92, 0.),
                    v(0.64, 0.19, 0.64),
                    color("#ee7054"),
                    straight,
                );
            }
            "cartografo" => {
                // A two-colour compass needle and brass hub.
                part(
                    CHIP,
                    v(0., 0.68, 0.),
                    v(0.44, 0.91, 0.44),
                    color("#ff6846"),
                    straight,
                );
                part(
                    CHIP,
                    v(0., -0.68, 0.),
                    v(0.44, 0.91, 0.44),
                    color("#f9f2cf"),
                    straight,
                );
                part(LIGHT, Vec3::ZERO, v(0.59, 0.51, 0.59), tint, straight);
            }
            "kernel" | "milho" => {
                part(LIGHT, Vec3::ZERO, v(0.86, 1.04, 0.62), tint, straight);
                part(
                    LIGHT,
                    v(0., 0.66, 0.),
                    v(0.43, 0.54, 0.51),
                    color("#fff1ac"),
                    straight,
                );
                part(
                    CHIP,
                    v(0., -0.74, 0.),
                    v(0.37, 0.32, 0.40),
                    color("#d99731"),
                    straight,
                );
            }
            _ => part(CHIP, Vec3::ZERO, v(0.65, 1.05, 0.65), tint, straight),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn travelling_heads_are_compact_camera_faded_and_match_the_flight() {
        // Compact shots use the particle pass. Long shafts and barrels have
        // their own geometry and contact constraints.
        for (kind, radius) in [
            ("abacaxi", 0.075),
            ("bambu", 0.09),
            ("cacau", 0.083),
            ("hortela", 0.068),
            ("maracuja", 0.068),
            ("lavanda", 0.068),
            ("medico", 0.062),
            ("cartografo", 0.09),
            ("milho", 0.068),
            ("kernel", 0.068),
            ("apicultor", 0.068),
            ("melancia", 0.20),
            ("cebola", 0.125),
            ("coco", 0.22),
            ("bananeira", 0.16),
            ("cuspidor", 0.125),
            ("slime", 0.17),
            ("bat", 0.17),
            ("honey", 0.17),
            ("cannon", 0.23),
            ("ice", 0.17),
            ("crystal", 0.23),
            ("spark", 0.17),
            ("beacon", 0.23),
        ] {
            let tint = color(broto_sim::shot_color(kind));
            let tip = v(2., 3., -5.);
            let frame = Quat::from_rotation_z(0.71);
            let mut draw = DrawList(Vec::new());
            draw.shot_head(kind, Vec3::ZERO, Quat::IDENTITY, tint, radius, 0.);
            let mut moved = DrawList(Vec::new());
            moved.shot_head(kind, tip, frame, tint, radius, 0.);
            assert!((2..=7).contains(&draw.0.len()), "{kind}");
            assert_eq!(draw.0.len(), moved.0.len(), "{kind}");
            for (a, b) in draw.0.iter().zip(&moved.0) {
                assert!(a.is_particle() && !a.soft_edges(), "{kind}");
                let p = a.transform.transform_point3(Vec3::ZERO);
                let actual = b.transform.transform_point3(Vec3::ZERO);
                assert!(actual.distance(tip + frame * p) < 0.0001, "{kind}");
                assert!(p.length() <= 1.35 * radius, "{kind}");
                assert!(a.transform.x_axis.length() <= radius, "{kind}");
                assert!(a.transform.z_axis.length() <= radius, "{kind}");
            }
        }
    }
}
