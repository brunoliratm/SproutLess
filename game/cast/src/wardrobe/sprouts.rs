//! Cuffs and fittings on the botanical viewmodels. The local +Z of each
//! ornament faces the player, while +Y points back towards the muzzle.
use super::*;

const BRASS: u32 = 0xf5be54;
const SHADE: u32 = 0x8d4726;
const IVORY: u32 = 0xfff3d8;
const SILVER: u32 = 0xcbd9ed;
const LEATHER: u32 = 0x763624;

pub(super) fn dress(model: &mut Model) {
    match model.id.as_str() {
        "abacaxi" => fit(model, 32, -45, 0.86, compass),
        "pimenta" => fit(model, 32, -52, -0.89, mariachi),
        "bambu" => fit(model, 58, -98, 0.8, lamellar),
        "melancia" => fit(model, 32, -130, 0.58, jersey),
        "lirio" => fit(model, 32, -60, 0.87, satin),
        "orquidea" => fit(model, 32, -64, -0.88, orrery),
        "cacau" => fit(model, 32, -38, 0.72, heraldry),
        "hortela" => fit(model, 32, -29, 0.73, first_aid),
        "pitaya" => {
            for (joint, side) in [("fps", 1), ("pitaya-left", -1)] {
                kit(model, joint, 0, |m| {
                    m.material(4, |m| {
                        m.local(
                            p(0, 70, -117),
                            Quat::from_rotation_z(0.18 * side as f32),
                            |m| cutlass(m, side),
                        )
                    });
                });
            }
        }
        "cebola" | "maracuja" => {
            let witch = model.id == "cebola";
            let (center, angle) = if witch {
                (p(0, 24, -93), 0.89)
            } else {
                (p(0, 33, -25), 0.46)
            };
            for (hand, side) in [("pod-a", 1), ("pod-b", -1)] {
                kit(model, hand, 0, |m| {
                    m.material(4, |m| {
                        m.local(center, Quat::from_rotation_z(angle * side as f32), |m| {
                            if witch {
                                potion(m, side);
                            } else {
                                goggles(m, side);
                            }
                        })
                    });
                });
            }
        }
        "milho" => fit(model, 32, -197, 0.79, badge),
        "coco" => fit(model, 32, -115, 0.72, buoy),
        "lavanda" => fit(model, 32, -22, -0.82, cameo),
        "vitoria" => kit(model, "fps", 0, lanterns),
        "bananeira" => fit(model, 52, -63, -0.82, carnival),
        _ => {}
    }
}

fn fit(model: &mut Model, height: i32, depth: i32, angle: f32, sew: fn(&mut Mesh)) {
    socket(model, "weapon-body", Vec3::ZERO, |m| {
        m.material(4, |m| {
            m.local(p(0, height, depth), Quat::from_rotation_z(angle), sew)
        });
    });
}

// The saddle sits across the stem. Pitch the raised part back so the
// inscription can be seen over the shoulder of the fruit.
fn mount(m: &mut Mesh, center: Vec3, pitch: f32, build: impl FnOnce(&mut Mesh)) {
    m.material(5, |m| {
        m.local(center, Quat::from_rotation_x(pitch - PI * 0.5), build)
    });
}

// Follow the cross-section of the fruit with a broad cloth strip, turned
// hems and tucked ends. Adjacent panels share edges, including the piping.
fn sash(m: &mut Mesh, radius: f32, width: f32, cloth: u32, trim: u32) {
    let hem = width * 0.5;
    let rows = [
        (-hem, -0.024, trim),
        (-hem, 0.001, trim),
        (0.006 - hem, 0.004, trim),
        (0.009 - hem, 0.001, cloth),
        (hem - 0.009, 0.001, trim),
        (hem - 0.006, 0.004, trim),
        (hem, 0.001, trim),
        (hem, -0.024, trim),
    ];
    for i in -9..9 {
        let point = |step: i32, (z, lift, _): (f32, f32, u32)| {
            let (s, c) = (step as f32 * 0.17).sin_cos();
            let r = radius + lift - 0.002 * (step.abs() - 6).max(0).pow(2) as f32;
            v(s * r, c * r, z)
        };
        for w in rows.windows(2) {
            m.quad(
                point(i, w[0]),
                point(i, w[1]),
                point(i + 1, w[1]),
                point(i + 1, w[0]),
                w[0].2,
            );
        }
    }
}

fn disc(m: &mut Mesh, z: i32, radius: f32, thickness: i32, color: u32) {
    m.cone(
        p(0, 0, z),
        p(0, 0, z + thickness),
        radius,
        radius,
        24,
        color,
    );
}

fn rim(m: &mut Mesh, center: Vec3, radius: f32, thickness: f32, color: u32) {
    m.local(center, Quat::from_rotation_x(PI * 0.5), |m| {
        m.ring(Vec3::ZERO, radius, radius, thickness, color);
    });
}

fn compass(m: &mut Mesh) {
    sash(m, 0.137, 0.077, 0x17505b, 0x23c7b5);
    mount(m, p(0, 159, 0), 0.53, |m| {
        // Leather cradle, loop and knurled brass case.
        disc(m, -46, 0.064, 50, LEATHER);
        rim(m, p(0, 70, 0), 0.016, 0.005, BRASS);
        m.block(p(0, 58, 1), p(24, 14, 14), 0.003, SHADE);
        disc(m, 1, 0.060, 12, BRASS);
        disc(m, 13, 0.053, 3, IVORY);
        rim(m, p(0, 0, 15), 0.055, 0.005, 0xffdc89);
        for i in 0..8 {
            m.local(
                Vec3::ZERO,
                Quat::from_rotation_z(PI * 0.25 * i as f32),
                |m| {
                    m.block(
                        p(0, 40, 16),
                        p(4, if i % 2 == 0 { 14 } else { 7 }, 3),
                        0.001,
                        0x17505b,
                    );
                },
            );
        }
        m.local(p(0, 0, 18), Quat::from_rotation_z(0.36), |m| {
            for (sign, ink) in [(1, 0xe42a26), (-1, 0x17505b)] {
                m.plate(
                    &[p(-11, 0, 1), p(11, 0, 1), p(0, 46 * sign, 1)],
                    -Z * 0.005,
                    ink,
                );
            }
            m.ball(p(0, 0, 2), p(9, 9, 5), BRASS);
        });
    });
}

fn mariachi(m: &mut Mesh) {
    m.local(p(0, 0, 14), Quat::from_rotation_x(-0.12), |m| {
        sash(m, 0.126, 0.105, 0x641731, BRASS)
    });
    // An enamel vihuela brooch pinned to a woven serape.
    mount(m, p(0, 135, 0), 0.42, |m| {
        for side in [-1, 1] {
            for (i, ink) in [0xec5335, 0xffcf52, 0x28adb0].into_iter().enumerate() {
                m.block(
                    p(side * 55, 20 * (i as i32 - 1), -12),
                    p(22, 13, 50),
                    0.005,
                    ink,
                );
            }
        }
        m.local(Vec3::ZERO, Quat::from_rotation_z(-0.51), |m| {
            m.block(p(0, 39, 2), p(20, 86, 30), 0.005, BRASS);
            m.block(p(0, 43, 19), p(13, 65, 6), 0.002, 0x34192c);
            m.block(p(0, 81, 12), p(25, 26, 21), 0.004, LEATHER);
            for (y, r) in [(-29, 43), (8, 31)] {
                m.ball(p(0, y, 0), p(r, r, 27), BRASS);
                m.ball(p(0, y, 5), p(r - 5, r - 5, 27), 0x422136);
            }
            m.ball(p(0, -10, 30), p(16, 16, 5), BRASS);
            m.ball(p(0, -10, 33), p(12, 12, 5), 0x28192e);
            m.block(p(0, -43, 30), p(37, 9, 9), 0.002, 0x28192e);
            for s in [-1, 1] {
                m.rod(p(4 * s, -43, 36), p(4 * s, 79, 25), 0.0016, IVORY);
                for y in [75, 86] {
                    m.ball(p(s * 14, y, 12), p(6, 4, 4), BRASS);
                }
            }
        });
    });
}

fn lamellar(m: &mut Mesh) {
    // Curved overlapping indigo plates with vermilion cross-lacing.
    for (row, (depth, angle)) in [(-56, 0.20), (0, 0.10), (56, 0.)].into_iter().enumerate() {
        m.local(p(0, 0, depth), Quat::from_rotation_z(angle), |m| {
            sash(m, 0.099 + row as f32 * 0.004, 0.049, 0x203365, 0x7293bb);
        });
    }
    for i in -2..=2 {
        let angle = i as f32 * 0.43;
        m.local(Vec3::ZERO, Quat::from_rotation_z(angle), |m| {
            for z in [-28, 28] {
                for s in [-1, 1] {
                    let a = p(11 * s, 102, z - 17);
                    let b = p(-11 * s, 106, z + 17);
                    m.rod(a, b, 0.005, 0xcb2739);
                    m.ball(a, p(7, 6, 7), BRASS);
                    m.ball(b, p(7, 6, 7), BRASS);
                }
            }
        });
    }
}

fn jersey(m: &mut Mesh) {
    sash(m, 0.150, 0.098, 0x1650b4, 0xf78a2d);
    mount(m, p(0, 143, 0), 0.58, |m| {
        // Padded squad-number panel with a stitched double border.
        m.block(p(0, 0, -7), p(154, 117, 55), 0.017, IVORY);
        m.block(p(0, 0, 15), p(142, 105, 24), 0.010, 0x1650b4);
        m.block(p(-31, 0, 28), p(14, 70, 6), 0.002, IVORY);
        m.block(p(-40, 29, 28), p(23, 12, 6), 0.002, IVORY);
        m.block(p(-31, -30, 28), p(37, 12, 6), 0.002, IVORY);
        m.block(p(26, 0, 28), p(49, 72, 6), 0.002, IVORY);
        m.block(p(26, 0, 32), p(22, 47, 5), 0.002, 0x1650b4);
        for s in [-1, 1] {
            for y in [-32, 0, 32] {
                m.ball(p(62 * s, y, 25), p(4, 5, 4), 0xf78a2d);
            }
        }
    });
}

fn satin(m: &mut Mesh) {
    const ROSE: u32 = 0xd43562;
    const BLUSH: u32 = 0xff8ea7;
    sash(m, 0.100, 0.094, BLUSH, IVORY);
    // Double loops, trailing ribbons and a string of pearls.
    mount(m, p(-31, 132, 0), 0.59, |m| {
        m.material(4, |m| {
            m.ball(p(0, 0, -24), p(52, 21, 32), ROSE);
            for side in [-1, 1] {
                let s = side as f32;
                m.local(p(7 * side, 0, 0), Quat::from_rotation_z(-0.41 * s), |m| {
                    m.cone(p(0, 0, -1), p(49 * side, 0, 0), 0.009, 0.030, 12, ROSE);
                    m.cone(
                        p(5 * side, 0, 4),
                        p(45 * side, 0, 5),
                        0.008,
                        0.025,
                        12,
                        BLUSH,
                    );
                    m.ball(p(45 * side, 0, 7), p(9, 21, 19), ROSE);
                    m.ball(p(46 * side, 0, 12), p(6, 16, 16), 0xffcacc);
                });
                m.plate(
                    &[
                        p(4 * side, -4, 6),
                        p(23 * side, -4, 6),
                        p(52 * side, -60, 6),
                        p(21 * side, -52, 6),
                    ],
                    p(0, 0, -11),
                    ROSE,
                );
            }
            m.block(p(0, 0, 3), p(29, 34, 36), 0.011, ROSE);
        });
        m.ball(p(0, 0, 21), p(15, 15, 12), IVORY);
        for i in -3..=3 {
            m.ball(p(13 * i, -30 + 2 * i * i, 7), p(7, 7, 7), IVORY);
        }
    });
}

// Faceted rays with alternating light and shade on either side of the ridge.
fn star(m: &mut Mesh, points: usize, size: f32, base: u32, bevel: u32) {
    let tip = Z * 0.014;
    let ray = |i| {
        let (x, y) = (i as f32 * PI / points as f32).sin_cos();
        v(x, y, 0.) * size * if i % 2 == 0 { 1. } else { 0.48 }
    };
    for i in 0..points * 2 {
        let a = ray(i);
        let b = ray(i + 1);
        m.tri(b, a, tip, if i % 2 == 0 { base } else { bevel });
        m.quad(a, b, b - Z * 0.009, a - Z * 0.009, base);
    }
}

fn orrery(m: &mut Mesh) {
    const NIGHT: u32 = 0x332063;
    sash(m, 0.094, 0.079, NIGHT, BRASS);
    mount(m, p(0, 108, 0), 0.57, |m| {
        disc(m, -46, 0.059, 48, 0x7441bf);
        disc(m, 0, 0.054, 6, NIGHT);
        rim(m, p(0, 0, 5), 0.054, 0.005, BRASS);
        m.local(p(0, 0, 10), Quat::IDENTITY, |m| {
            star(m, 8, 0.057, 0xffc243, IVORY)
        });
        // The ecliptic and the inclined meridian pivot around a raised jewel.
        m.local(p(0, 0, 20), Quat::from_rotation_z(-0.48), |m| {
            m.ring(Vec3::ZERO, 0.062, 0.027, 0.004, BRASS);
            m.ball(p(-60, 0, 0), p(10, 10, 10), 0xd59eff);
            m.ball(p(60, 0, 0), p(7, 7, 7), IVORY);
        });
        m.local(p(0, 0, 22), Quat::from_rotation_z(1.08), |m| {
            m.ring(Vec3::ZERO, 0.060, 0.022, 0.003, 0xffe5a7);
        });
        m.glow(0.14, |m| m.ball(p(0, 0, 24), p(19, 19, 18), 0x9b58f3));
    });
}

fn heraldry(m: &mut Mesh) {
    sash(m, 0.135, 0.085, 0x912535, BRASS);
    mount(m, p(0, 151, 0), 0.51, |m| {
        // A flanged escutcheon guards the joint behind the cocoa rotor.
        disc(m, -55, 0.052, 42, 0x536786);
        for (z, w, ink) in [(-10, 68, 0x576986), (9, 62, BRASS), (15, 55, 0x912535)] {
            m.plate(
                &[
                    p(-w, w - 9, z),
                    p(0, w + 2, z),
                    p(w, w - 9, z),
                    p(w - 7, -w / 3, z),
                    p(0, -w - 12, z),
                    p(7 - w, -w / 3, z),
                ],
                p(0, 0, -22),
                ink,
            );
        }
        for side in [-1, 1] {
            for i in 0..3 {
                let x = side * (100 - 12 * i);
                let y = 42 - 26 * i;
                m.plate(
                    &[
                        p(40 * side, y, 0),
                        p(x, y + 18, 0),
                        p(x - 10 * side, y - 7, 0),
                        p(40 * side, y - 19, 0),
                    ],
                    p(0, 0, -13),
                    SILVER,
                );
            }
            m.ball(p(42 * side, 36, 17), p(5, 5, 4), BRASS);
        }
        m.plate(
            &[
                p(-10, 12, 22),
                p(10, 12, 22),
                p(9, -26, 22),
                p(0, -50, 22),
                p(-9, -26, 22),
            ],
            p(0, 0, -8),
            IVORY,
        );
        m.block(p(0, 28, 20), p(12, 31, 10), 0.003, 0x654834);
        m.block(p(0, 12, 23), p(70, 11, 12), 0.004, BRASS);
        m.ball(p(0, 41, 24), p(10, 10, 6), BRASS);
        m.ball(p(0, 12, 30), p(9, 9, 5), 0x38cfff);
    });
}

fn first_aid(m: &mut Mesh) {
    // Hold the bag on the fixed mint stem between the opening leaves.
    sash(m, 0.079, 0.071, 0x17aaa2, IVORY);
    mount(m, p(0, 80, 0), 0.59, |m| {
        m.tube(
            &[p(-23, 40, 0), p(-23, 60, 0), p(23, 60, 0), p(23, 40, 0)],
            0.006,
            0x136a74,
        );
        m.block(p(0, -1, -7), p(133, 100, 58), 0.016, 0x138f88);
        m.block(p(0, 0, 4), p(128, 90, 53), 0.011, 0xfffbf5);
        for s in [-1, 1] {
            m.block(p(s * 49, 0, 6), p(9, 92, 56), 0.003, 0x17aaa2);
            m.block(p(s * 49, 10, 34), p(16, 18, 8), 0.003, BRASS);
        }
        m.block(p(0, 0, 31), p(57, 18, 6), 0.002, 0xf54f60);
        m.block(p(0, 0, 32), p(18, 57, 6), 0.002, 0xf54f60);
    });
}

fn cutlass(m: &mut Mesh, side: i32) {
    // A scalloped basket guard over the grip of each claw.
    sash(m, 0.125, 0.091, 0xab203d, BRASS);
    mount(m, p(0, 128, 0), 0.74, |m| {
        m.ball(p(0, 0, -18), p(90, 80, 45), 0x361837);
        for s in [-1, 1] {
            m.tube(
                &[
                    p(0, 58, -26),
                    p(54 * s, 44, -13),
                    p(84 * s, 1, -6),
                    p(73 * s, -36, -1),
                    p(29 * s, -45, 0),
                ],
                0.009,
                BRASS,
            );
            m.ball(p(29 * s, -45, 0), p(14, 14, 11), BRASS);
        }
        // Bone inlay and an eye patch mirrored on the two guards.
        m.ball(p(0, 7, 20), p(43, 35, 17), IVORY);
        m.block(p(0, -20, 21), p(47, 36, 27), 0.008, IVORY);
        for s in [-1, 1] {
            m.ball(p(s * 17, 6, 35), p(11, 12, 5), 0x361837);
            m.block(p(8 * s, -33, 35), p(4, 12, 4), 0.001, 0x361837);
        }
        m.rod(p(-29 * side, 30, 33), p(38 * side, -2, 33), 0.004, 0x361837);
        m.ball(p(17 * side, 6, 37), p(16, 15, 6), 0x361837);
        m.ball(p(0, -11, 36), p(5, 6, 4), 0x361837);
        m.local(p(0, 35, 29), Quat::from_rotation_z(-0.10), |m| {
            m.block(Vec3::ZERO, p(82, 19, 13), 0.006, 0xab203d);
            m.ball(p(38 * side, 0, 0), p(12, 11, 12), 0xe93047);
        });
    });
}

fn potion(m: &mut Mesh, side: i32) {
    sash(m, 0.097, 0.084, 0x201838, 0x9053dc);
    mount(m, p(0, 114, 0), 0.60, |m| {
        // Two different brews share the same leather holster.
        let (tint, liquid) = if side > 0 {
            (0xb0ffd1, 0x17c68c)
        } else {
            (0xedd6ff, 0xb649e0)
        };
        m.ball(p(0, -10, -27), p(56, 55, 33), 0x573086);
        m.lath(
            p(0, 0, 8),
            &[
                (-0.052, 0.024, 0.018, liquid),
                (-0.045, 0.038, 0.029, liquid),
                (-0.022, 0.044, 0.035, liquid),
                (0.000, 0.042, 0.030, tint),
                (0.012, 0.038, 0.026, tint),
                (0.029, 0.017, 0.014, tint),
                (0.042, 0.017, 0.014, BRASS),
                (0.044, 0.023, 0.019, BRASS),
                (0.055, 0.023, 0.019, BRASS),
                (0.056, 0.014, 0.012, 0xcb703a),
                (0.074, 0.017, 0.014, 0xcb703a),
            ],
            16,
        );
        m.ball(p(-23, 2, 31), p(5, 9, 5), IVORY);
        m.ball(p(12, -17, 41), p(4, 5, 4), tint);
        m.ring(p(0, -31, 7), 0.044, 0.035, 0.005, BRASS);
        m.local(p(0, -30, 44), Quat::IDENTITY, |m| {
            star(m, 5, 0.020, BRASS, IVORY)
        });
    });
}

fn badge(m: &mut Mesh) {
    sash(m, 0.147, 0.079, 0xb92529, IVORY);
    // The free tips of the bandanna just clear the kernels and the husk hinge.
    mount(m, p(29, 168, 0), 0.47, |m| {
        m.material(4, |m| {
            for (x, y) in [(-115, -22), (-93, -75)] {
                m.plate(
                    &[
                        p(-35, 0, -1),
                        p(-35, -22, -1),
                        p(x + 21, y - 10, -1),
                        p(x, y + 27, -1),
                    ],
                    p(0, 0, -13),
                    0xbd2430,
                );
            }
        });
        disc(m, -38, 0.053, 39, LEATHER);
        m.local(p(0, 0, 3), Quat::IDENTITY, |m| {
            star(m, 6, 0.080, 0xffc243, 0xffdf83)
        });
        for i in 0..6 {
            let (x, y) = (i as f32 * PI / 3.).sin_cos();
            m.ball(v(x, y, 0.) * 0.074, p(9, 9, 9), BRASS);
        }
        disc(m, 11, 0.032, 7, SHADE);
        rim(m, p(0, 0, 18), 0.030, 0.004, BRASS);
        m.local(p(0, 0, 19), Quat::IDENTITY, |m| {
            star(m, 5, 0.023, BRASS, IVORY)
        });
    });
}

fn goggles(m: &mut Mesh, side: i32) {
    // Leather flying goggles buckled to each fruit. The temples point
    // outboard, leaving the flowering seam at the top of each pod free.
    sash(m, 0.146, 0.069, 0x733522, 0xffd064);
    mount(m, p(0, 135, 0), 0.56, |m| {
        m.block(p(0, 0, -4), p(162, 42, 35), 0.011, LEATHER);
        for s in [-1, 1] {
            m.local(
                p(44 * s, 0, 0),
                Quat::from_rotation_y(s as f32 * 0.22),
                |m| {
                    disc(m, -32, 0.046, 31, 0x4b241b);
                    disc(m, -3, 0.042, 21, 0xffd064);
                    disc(m, 17, 0.034, 5, 0x172a4c);
                    m.ball(p(0, 0, 19), p(31, 31, 12), 0x2476a4);
                    m.tube(
                        &[p(-22, 8, 28), p(-16, 16, 29), p(-7, 20, 29)],
                        0.003,
                        0xeef9f5,
                    );
                    rim(m, p(0, 0, 21), 0.035, 0.004, 0xffd064);
                },
            );
        }
        m.block(p(91 * side, 0, -8), p(21, 42, 29), 0.004, BRASS);
        m.block(p(91 * side, 0, 7), p(10, 27, 6), 0.002, LEATHER);
    });
}

fn buoy(m: &mut Mesh) {
    const RESCUE: u32 = 0xff5332;
    sash(m, 0.169, 0.077, 0x0ca9ba, IVORY);
    mount(m, p(0, 179, 0), 0.42, |m| {
        // A life ring with four reflective wraps and a perimeter grab line.
        disc(m, -46, 0.068, 43, 0x087885);
        rim(m, p(0, 0, 7), 0.091, 0.004, 0xffdb89);
        for i in 0..4 {
            m.local(
                p(0, 0, 8),
                Quat::from_rotation_z(i as f32 * PI * 0.5),
                |m| {
                    let arc = |step: i32| {
                        let (s, c) = (step as f32 * PI / 24.).sin_cos();
                        v(s, c, 0.) * 0.060
                    };
                    let red = (2..=10).map(arc).collect::<Vec<_>>();
                    m.material(7, |m| {
                        m.tube(&red, 0.023, RESCUE);
                        m.tube(&[arc(-2), arc(-1), arc(0), arc(1), arc(2)], 0.024, IVORY);
                    });
                    m.rod(p(0, 79, 0), p(0, 91, 0), 0.007, LEATHER);
                },
            );
        }
        m.local(p(0, 0, 14), Quat::from_rotation_z(-0.64), |m| {
            disc(m, -18, 0.016, 17, 0xffd440);
            m.block(p(0, -13, 0), p(20, 38, 16), 0.004, 0xffcf27);
            m.block(p(0, -12, 8), p(13, 6, 3), 0.001, 0x76411b);
        });
    });
}

fn cameo(m: &mut Mesh) {
    const WINE: u32 = 0x702554;
    // Scalloped lace flares out from the base of the lavender flowers.
    sash(m, 0.112, 0.058, WINE, IVORY);
    for i in -5..=5 {
        let angle = i as f32 * 0.25;
        m.local(Vec3::ZERO, Quat::from_rotation_z(angle), |m| {
            m.ball(p(0, 112, -29), p(20, 12, 21), IVORY);
            m.ball(p(0, 117, -30), p(12, 11, 12), 0xdd89be);
            m.ball(p(0, 113, 28), p(13, 11, 11), IVORY);
        });
    }
    mount(m, p(0, 127, 3), 0.60, |m| {
        for s in [-1, 1] {
            m.local(
                p(s * 47, 5, -5),
                Quat::from_rotation_z(-0.27 * s as f32),
                |m| {
                    m.ball(Vec3::ZERO, p(40, 31, 23), WINE);
                    m.ball(p(3 * s, 0, 4), p(36, 26, 23), 0xad487b);
                    m.ball(p(13 * s, 0, 11), p(20, 16, 18), WINE);
                },
            );
        }
        m.ball(p(0, 0, 5), p(41, 50, 20), BRASS);
        for i in 0..14 {
            let (x, y) = (i as f32 * TAU / 14.).sin_cos();
            m.ball(v(x * 0.036, y * 0.046, 0.014), p(8, 8, 8), IVORY);
        }
        m.ball(p(0, 0, 17), p(31, 39, 19), 0x702554);
        m.ball(p(0, 0, 21), p(27, 35, 18), 0xdd89be);
        m.ball(p(0, -11, 38), p(12, 13, 3), IVORY);
        for (x, y, tilt) in [(-9, 3, 0.25), (11, 1, -0.45)] {
            m.local(p(x, y, 38), Quat::from_rotation_z(tilt), |m| {
                m.ball(p(0, 6, -1), p(6, 18, 4), IVORY);
            });
        }
        m.ball(p(0, -63, 11), p(11, 16, 11), IVORY);
    });
}

fn lanterns(m: &mut Mesh) {
    // Keep the charm on the outer lip of the blade, away from the wrist and
    // the second leaf that opens independently when blocking.
    for (x, y, z, r) in [(164, 130, -333, 55), (127, 74, -223, 39)] {
        m.local(p(x, y, z), Quat::IDENTITY, |m| {
            m.material(5, |m| {
                m.tube(
                    &[p(-27, 0, 0), p(-65, 87, -17), p(2, 94, -17), p(8, 48, -9)],
                    0.006,
                    BRASS,
                );
                m.rod(p(-35, 0, 0), p(35, 0, 0), 0.004, 0x1f344b);
                for s in [-1, 1] {
                    m.ball(p(s * 35, 0, 0), p(7, 7, 7), BRASS);
                    m.rod(p(0, r * s, 0), p(0, (r + 12) * s, 0), 0.024, BRASS);
                }
            });
            m.glow(0.13, |m| {
                let f = r as f32 * 0.001;
                m.lath(
                    Vec3::ZERO,
                    &[
                        (-f, 0.024, 0.024, 0xbe161a),
                        (-f * 0.78, f * 0.80, f * 0.80, 0xdc342f),
                        (0., f * 0.94, f * 0.94, 0xff793b),
                        (f * 0.78, f * 0.80, f * 0.80, 0xdc342f),
                        (f, 0.024, 0.024, 0xbe161a),
                    ],
                    16,
                );
            });
            for i in [-2, -1, 1, 2] {
                let h = r * i / 3;
                let radius = r as f32 * if i.abs() == 1 { 0.00090 } else { 0.00084 };
                m.ring(p(0, h, 0), radius, radius, 0.003, 0xa21928);
            }
            m.rod(p(0, -r, 0), p(0, -r - 29, 0), 0.004, BRASS);
            m.cone(
                p(0, -r - 25, 0),
                p(0, -r - 73, 0),
                0.007,
                0.016,
                9,
                0xdc342f,
            );
        });
    }
}

fn carnival(m: &mut Mesh) {
    sash(m, 0.111, 0.065, 0x1ec9bb, BRASS);
    mount(m, p(0, 117, 0), 0.43, |m| {
        // Feather fan on a jewelled comb. Ribs on the convex face make the
        // feathers readable even against the yellow arch of the bananas.
        for i in -2..=2 {
            let color = match i {
                -1 | 1 => 0xe6216a,
                0 => 0x1ec9bb,
                _ => 0xffc354,
            };
            m.local(
                p(i * 15, 0, 2),
                Quat::from_rotation_z(-0.50 * i as f32),
                |m| {
                    m.lath(
                        Vec3::ZERO,
                        &[
                            (-0.020, 0.007, 0.006, color),
                            (0.036, 0.024, 0.011, color),
                            (0.068, 0.022, 0.011, color),
                            (0.102, 0.011, 0.005, color),
                            (0.115, 0., 0., color),
                        ],
                        8,
                    );
                    m.tube(
                        &[p(0, 5, 5), p(0, 35, 11), p(0, 66, 11), p(0, 97, 6)],
                        0.003,
                        IVORY,
                    );
                },
            );
        }
        m.ball(p(0, 0, -20), p(74, 40, 40), 0x953666);
        m.ball(p(0, 0, 12), p(44, 39, 17), BRASS);
        for i in -4..=4 {
            m.ball(
                p(15 * i, -42 + 2 * i * i, 16),
                p(8, 8, 8),
                if i % 2 == 0 { BRASS } else { IVORY },
            );
        }
        m.cone(p(0, 0, 25), p(0, 0, 42), 0.031, 0.013, 8, 0x10caba);
        m.ball(p(-9, 10, 38), p(7, 6, 5), IVORY);
    });
}
