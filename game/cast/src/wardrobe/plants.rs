//! Patterns measured on the fruit, in millimetres in the stem's rest frame.
//! The fitted pieces leave the expression joints and crown leaves free to move.
use super::super::smoothstep;
use super::*;

const BRASS: u32 = 0xffbf48;
const LINEN: u32 = 0xfff1ce;
const HIDE: u32 = 0x743820;
const SIDES: [i32; 2] = [-1, 1];

pub(super) fn dress(model: &mut Model) {
    fit_foliage(model);
    let cut: fn(&mut Mesh) = match model.id.as_str() {
        "abacaxi" => explorer,
        "pimenta" => mariachi,
        "bambu" => wanderer,
        "melancia" => striker,
        "lirio" => ballerina,
        "orquidea" => oracle,
        "cacau" => knight,
        "hortela" => nurse,
        "pitaya" => privateer,
        "cebola" => witch,
        "milho" => {
            fit_harvest(model);
            sheriff
        }
        "maracuja" => pilot,
        "coco" => lifeguard,
        "lavanda" => {
            lace_stems(model);
            countess
        }
        "vitoria" => festival,
        "bananeira" => carnival,
        "dioneia" => return fossil_armor(model),
        _ => return,
    };
    let joint = if model.id == "milho" {
        "corn-head"
    } else {
        "plant-body"
    };
    kit(model, joint, 0, cut);
}

// Follow an elliptical pattern around an opening (brim, flounce, collar).
// A row gives height, two radii and the fabric facing the next row.
fn facing(
    m: &mut Mesh,
    rows: &[(i32, i32, i32, u32)],
    sides: usize,
    cut: impl Fn(f32, usize) -> Vec3,
) {
    let point = |i: usize, j: usize| {
        let a = (j % sides) as f32 * TAU / sides as f32;
        let (h, w, d, _) = rows[i];
        v(w as f32 * a.sin(), h as f32, d as f32 * a.cos()) * 0.001 + cut(a, i)
    };
    for i in 0..rows.len() - 1 {
        for j in 0..sides {
            m.quad(
                point(i, j),
                point(i, j + 1),
                point(i + 1, j + 1),
                point(i + 1, j),
                rows[i].3,
            );
        }
    }
}

fn band(m: &mut Mesh, rows: &[(i32, i32, i32, u32)]) {
    facing(m, rows, 32, |_, _| Vec3::ZERO);
}

fn bib(m: &mut Mesh, points: &[(i32, i32)], depth: i32, color: u32) {
    let edge = points.iter().map(|&(x, y)| p(x, y, 0)).collect::<Vec<_>>();
    m.plate(&edge, p(0, 0, -depth), color);
}

fn jewel(m: &mut Mesh, center: Vec3, r: i32, c: u32) {
    let s = r as f32 * 0.001;
    m.ball(center, v(s, s, s), c);
}

fn lozenge(m: &mut Mesh, w: i32, h: i32, c: u32) {
    bib(m, &[(-w, 0), (0, -h), (w, 0), (0, h)], 12, c);
}

fn explorer(m: &mut Mesh) {
    let khaki = 0xe8b66d;
    let canvas = 0xbc7837;
    let teal = 0x17505b;
    let silk = 0x23c7b5;
    // Pith helmet cut away for the living pineapple crown.
    band(
        m,
        &[
            (1520, 370, 300, canvas),
            (1500, 565, 495, HIDE),
            (1535, 582, 505, khaki),
            (1585, 435, 363, canvas),
            (1685, 354, 300, khaki),
            (1706, 296, 239, LINEN),
            (1706, 228, 178, canvas),
            (1670, 200, 162, canvas),
        ],
    );
    band(
        m,
        &[
            (1574, 443, 372, teal),
            (1590, 441, 370, silk),
            (1636, 405, 342, teal),
            (1646, 385, 328, teal),
        ],
    );
    m.ball(p(0, 1609, 361), p(79, 73, 23), BRASS);
    m.ball(p(0, 1609, 381), p(60, 56, 15), teal);
    m.local(p(0, 1609, 401), Quat::from_rotation_z(-0.5), |m| {
        bib(m, &[(-17, 0), (0, 50), (17, 0)], 12, 0xf25232);
        bib(m, &[(-17, 0), (0, -50), (17, 0)], 12, LINEN);
    });
    // Fitted field jacket, neckerchief and two box pockets.
    band(
        m,
        &[
            (529, 165, 143, HIDE),
            (612, 287, 237, canvas),
            (660, 344, 299, khaki),
            (839, 460, 379, khaki),
            (903, 439, 360, canvas),
        ],
    );
    band(
        m,
        &[
            (778, 435, 361, teal),
            (825, 471, 399, silk),
            (888, 489, 418, teal),
            (941, 505, 430, silk),
            (975, 502, 428, teal),
            (988, 451, 381, teal),
        ],
    );
    for i in 0..22 {
        let a = (i as f32 + 0.5) * TAU / 22.;
        let (x, z) = a.sin_cos();
        m.local(
            v(0.492 * x, 0.888, 0.421 * z),
            Quat::from_rotation_y(a),
            |m| {
                m.block(Vec3::ZERO, p(58, 11, 13), 0.003, silk);
            },
        );
    }
    m.ball(p(0, 824, 404), p(84, 71, 68), teal);
    // Keep the knot sewn into the scarf. The tails start ahead of the pockets.
    m.swing(p(0, 814, 462), v(0.44, 0.08, 0.18), Swing::Cloth, |m| {
        for s in SIDES {
            m.local(
                p(s * 36, 814, 471),
                Quat::from_rotation_z(0.39 * s as f32),
                |m| {
                    bib(
                        m,
                        &[(-43, 0), (-41, -135), (0, -109), (34, -132), (42, 0)],
                        25,
                        silk,
                    );
                },
            );
        }
    });
    for s in SIDES {
        m.local(
            p(s * 219, 714, 326),
            Quat::from_rotation_y(0.48 * s as f32),
            |m| {
                m.block(Vec3::ZERO, p(164, 165, 68), 0.018, canvas);
                m.local(p(0, 0, 45), Quat::IDENTITY, |m| {
                    bib(
                        m,
                        &[(-84, 42), (-81, -2), (0, -36), (81, -2), (84, 42)],
                        24,
                        khaki,
                    )
                });
                jewel(m, p(0, -16, 48), 17, BRASS);
            },
        );
    }
    // Blanket roll lashed above a square knapsack.
    m.block(p(0, 841, -395), p(452, 383, 208), 0.052, HIDE);
    m.block(p(0, 881, -486), p(415, 210, 77), 0.026, canvas);
    m.rod(p(-293, 1068, -469), p(293, 1068, -469), 0.102, khaki);
    for s in SIDES {
        m.rod(p(s * 154, 1068, -469), p(s * 210, 1068, -469), 0.111, HIDE);
        m.block(p(s * 115, 879, -529), p(52, 220, 36), 0.008, HIDE);
        m.block(p(s * 115, 832, -551), p(69, 58, 22), 0.006, BRASS);
    }
}

fn mariachi(m: &mut Mesh) {
    let wine = 0x942133;
    let felt = 0x28192e;
    m.local(p(190, 1670, 15), Quat::from_rotation_z(-0.083), |m| {
        band(
            m,
            &[
                (-18, 193, 162, felt),
                (5, 236, 211, felt),
                (15, 329, 306, wine),
                (22, 526, 490, felt),
                (101, 660, 579, BRASS),
                (139, 672, 592, BRASS),
                (149, 648, 571, wine),
                (102, 587, 520, felt),
                (67, 331, 313, BRASS),
                (83, 321, 302, wine),
                (159, 282, 269, BRASS),
                (182, 274, 263, felt),
                (288, 190, 176, felt),
                (312, 161, 147, BRASS),
                (312, 10, 9, felt),
            ],
        );
        for i in 0..24 {
            let a = i as f32 * TAU / 24.;
            m.local(
                v(0.616 * a.sin(), 0.082, 0.543 * a.cos()),
                Quat::from_rotation_y(a) * Quat::from_rotation_x(1.05),
                |m| {
                    lozenge(m, 39, 31, LINEN);
                },
            );
        }
    });
    m.local(p(222, 0, 110), Quat::IDENTITY, |m| {
        facing(
            m,
            &[
                (606, 405, 357, wine),
                (633, 461, 416, BRASS),
                (663, 466, 420, felt),
                (688, 459, 412, LINEN),
                (728, 442, 397, wine),
                (783, 427, 389, felt),
                (814, 422, 382, wine),
                (1060, 352, 318, BRASS),
                (1111, 352, 316, felt),
                (1178, 266, 204, felt),
            ],
            32,
            |a, i| v(0., -0.167 * a.cos().abs() * (1. - i as f32 / 9.), 0.),
        );
        for i in 0..16 {
            let a = (i as f32 + 0.5) * TAU / 16.;
            let (x, z) = a.sin_cos();
            m.rod(
                v(0.415 * x, 0.65 - 0.166 * z.abs(), 0.374 * z),
                v(0.46 * x, 0.519 - 0.167 * z.abs(), 0.42 * z),
                0.018,
                LINEN,
            );
            m.local(
                v(0.398 * x, 0.918 - 0.032 * z.abs(), 0.363 * z),
                Quat::from_rotation_y(a),
                |m| {
                    lozenge(m, 49, 66, BRASS);
                },
            );
        }
        for s in SIDES {
            m.local(
                p(98 * s, 1091, 306),
                Quat::from_rotation_z(0.29 * s as f32),
                |m| {
                    m.ball(Vec3::ZERO, p(111, 70, 53), wine);
                    m.ball(p(22 * s, 0, 34), p(76, 44, 23), 0xd13a3c);
                },
            );
        }
        m.ball(p(0, 1084, 366), p(63, 63, 72), BRASS);
        m.swing(p(0, 1063, 411), v(0.44, 0.04, 0.16), Swing::Cloth, |m| {
            for s in SIDES {
                m.local(
                    p(11 * s, 1063, 438),
                    Quat::from_rotation_z(0.47 * s as f32),
                    |m| {
                        bib(
                            m,
                            &[(-28, 0), (-54, -171), (0, -143), (54, -171), (28, 0)],
                            26,
                            wine,
                        );
                        m.rod(p(-38, -133, 4), p(38, -133, 4), 0.013, BRASS);
                    },
                );
            }
        });
    });
}

fn wanderer(m: &mut Mesh) {
    let navy = 0x203365;
    let silk = 0xb12739;
    m.local(p(0, 0, 55), Quat::IDENTITY, |m| {
        band(
            m,
            &[
                (1650, 149, 147, HIDE),
                (1595, 431, 418, 0x7f4523),
                (1622, 448, 435, 0xefba59),
                (1640, 437, 425, silk),
                (1655, 418, 406, 0xe2a448),
                (1812, 232, 223, 0xffdf87),
                (1890, 112, 107, HIDE),
                (1899, 88, 83, HIDE),
                (1850, 84, 80, HIDE),
            ],
        );
        for i in 0..16 {
            let a = i as f32 * TAU / 16.;
            let (x, z) = a.sin_cos();
            m.rod(
                v(0.109 * x, 1.893, 0.105 * z),
                v(0.414 * x, 1.654, 0.404 * z),
                0.008,
                0xbf773b,
            );
        }
        for s in SIDES {
            m.tube(
                &[
                    p(212 * s, 1630, 22),
                    p(212 * s, 1410, 155),
                    p(73 * s, 1260, 220),
                ],
                0.017,
                silk,
            );
        }
        band(
            m,
            &[
                (1195, 183, 185, silk),
                (1240, 249, 246, 0xde382b),
                (1314, 251, 243, silk),
                (1363, 212, 215, silk),
            ],
        );
        // Tie the chin cords above the top cuirass. Leave the laces fixed.
        jewel(m, p(0, 1250, 277), 69, silk);
        m.swing(p(0, 1244, 325), v(0.53, 0.1, 0.23), Swing::Cloth, |m| {
            for s in SIDES {
                m.local(
                    p(11 * s, 1244, 349),
                    Quat::from_rotation_z(0.31 * s as f32),
                    |m| {
                        bib(m, &[(-24, 0), (-34, -199), (33, -177), (24, 0)], 27, silk);
                        m.rod(p(-30, -144, 0), p(30, -144, 0), 0.008, BRASS);
                    },
                );
            }
        });
        for row in 0..5 {
            let y = 458 + row * 148;
            let r = 292 - row * 12;
            m.lath(
                p(-16, y, 0),
                &[
                    (0., r as f32 * 0.001, 0.277, BRASS),
                    (0.022, r as f32 * 0.001, 0.277, navy),
                    (0.169, r as f32 * 0.001 - 0.035, 0.23, navy),
                ],
                16,
            );
            for s in SIDES {
                m.tube(
                    &[
                        p(-16 + 85 * s, y + 34, 268),
                        p(-16 + 54 * s, y + 105, 263),
                        p(-16 + 84 * s, y + 166, 247),
                    ],
                    0.016,
                    silk,
                );
                m.rod(
                    p(-16 + 78 * s, y + 20, -271),
                    p(-16 + 78 * s, y + 122, -230),
                    0.015,
                    silk,
                );
            }
        }
        for s in SIDES {
            m.local(
                p(259 * s, 1105, 2),
                Quat::from_rotation_z(-0.51 * s as f32),
                |m| {
                    for j in 0..3 {
                        let y = 110 - j * 83;
                        m.block(p(0, y, 0), p(212, 100, 384), 0.021, navy);
                        m.block(p(0, y - 35, 0), p(216, 23, 388), 0.006, BRASS);
                        for x in SIDES {
                            jewel(m, p(x * 58, y + 14, 195), 17, silk);
                        }
                    }
                },
            );
        }
    });
}

fn striker(m: &mut Mesh) {
    let blue = 0x1650b4;
    let orange = 0xf78a2d;
    let white = 0xf7faf2;
    let navy = 0x0c224e;
    band(
        m,
        &[
            (1169, 578, 451, navy),
            (1187, 692, 571, blue),
            (1283, 638, 515, blue),
            (1398, 516, 411, blue),
            (1474, 328, 280, white),
            (1474, 268, 247, navy),
        ],
    );
    for s in SIDES {
        m.ball(p(s * 631, 958, 0), p(148, 306, 278), blue);
        m.ball(p(s * 750, 978, 0), p(53, 155, 154), orange);
        m.ball(p(s * 778, 978, 0), p(38, 106, 100), white);
        m.ball(p(s * 802, 978, 0), p(29, 64, 61), navy);
        m.tube(
            &[
                p(646 * s, 1122, 220),
                p(542 * s, 797, 494),
                p(295 * s, 646, 620),
                p(0, 646, 637),
            ],
            0.034,
            navy,
        );
        m.tube(
            &[
                p(612 * s, 956, 258),
                p(516 * s, 798, 518),
                p(300 * s, 681, 652),
                p(0, 681, 676),
            ],
            0.024,
            white,
        );
        m.tube(
            &[
                p(634 * s, 1010, 231),
                p(468 * s, 938, 525),
                p(408 * s, 741, 588),
            ],
            0.026,
            white,
        );
        jewel(m, p(617 * s, 963, 272), 49, orange);
    }
    // Loose end of the snap strap hangs outside the ear cover and face cage.
    let snap = p(-788, 861, 27);
    jewel(m, snap, 41, orange);
    m.swing(snap, v(0.27, 0.10, 0.16), Swing::Dangle, |m| {
        m.tube(&[snap, p(-824, 754, 49), p(-831, 631, 84)], 0.032, white);
        m.block(p(-831, 638, 84), p(81, 93, 101), 0.017, navy);
        m.rod(p(-880, 646, 83), p(-850, 646, 83), 0.027, orange);
    });
    m.tube(
        &[
            p(0, 1187, 574),
            p(0, 1278, 526),
            p(0, 1404, 417),
            p(0, 1475, 278),
        ],
        0.067,
        white,
    );
    m.tube(
        &[
            p(0, 1187, -574),
            p(0, 1278, -526),
            p(0, 1404, -417),
            p(0, 1475, -278),
        ],
        0.067,
        white,
    );
    band(
        m,
        &[
            (308, 475, 380, white),
            (337, 548, 433, orange),
            (356, 598, 481, blue),
            (495, 667, 538, blue),
            (603, 709, 575, orange),
            (639, 718, 582, white),
            (668, 694, 565, white),
        ],
    );
    for side in SIDES {
        m.local(
            // Match the taper of the jersey on both sides of the fruit.
            p(0, 475, side * 523),
            Quat::from_rotation_y(if side == 1 { 0. } else { PI }) * Quat::from_rotation_x(0.36),
            |m| {
                m.block(p(-61, 0, 11), p(39, 166, 33), 0.006, white);
                m.block(p(-90, 56, 9), p(34, 44, 32), 0.006, white);
                m.block(p(42, 0, 13), p(117, 166, 32), 0.006, white);
                m.block(p(42, 0, 31), p(44, 96, 22), 0.005, navy);
            },
        );
    }
}

fn bow(m: &mut Mesh, color: u32, fold: u32) {
    for s in SIDES {
        m.local(p(0, 0, -17), Quat::from_rotation_z(0.22 * s as f32), |m| {
            bib(
                m,
                &[
                    (s * 19, 21),
                    (s * 133, 77),
                    (s * 162, 47),
                    (s * 151, -58),
                    (s * 115, -68),
                    (s * 16, -16),
                ],
                51,
                color,
            );
            bib(m, &[(s * 28, 5), (s * 116, 26), (s * 107, -21)], 18, fold);
        });
        m.local(
            p(s * 12, 0, -27),
            Quat::from_rotation_z(0.47 * s as f32),
            |m| {
                bib(
                    m,
                    &[(-26, 0), (-38, -146), (0, -115), (39, -146), (28, 0)],
                    23,
                    color,
                );
            },
        );
    }
    m.block(Vec3::ZERO, p(77, 78, 62), 0.018, fold);
}

fn star(m: &mut Mesh, n: i32, r: i32, color: u32) {
    let point = |i: i32| {
        let a = i as f32 * PI / n as f32;
        v(a.sin(), a.cos(), 0.) * r as f32 * if i % 2 == 0 { 0.001 } else { 0.00045 }
    };
    for i in 0..2 * n {
        m.tri(p(0, 0, r / 4), point(i + 1), point(i), color);
        m.tri(p(0, 0, -r / 4), point(i), point(i + 1), color);
    }
}

// Each fold has its own raised rib. Offset the underlayers by half a pleat.
fn flounce(m: &mut Mesh, rows: &[(i32, i32, i32, u32)], folds: usize, fullness: f32) {
    facing(m, rows, folds * 4, |a, i| {
        let t = 1. - i as f32 / (rows.len() - 1) as f32;
        let r = (a * folds as f32).cos() * fullness * t;
        v(a.sin() * r, -r * 0.7, a.cos() * r)
    });
}

fn ballerina(m: &mut Mesh) {
    let rose = 0xff8ea7;
    let silk = 0xce3563;
    let pearl = 0xfff4df;
    let blush = 0xffc5cc;
    // A diadem sits in front of the moving petals.
    m.tube(
        &[
            p(-283, 1520, 151),
            p(-185, 1617, 253),
            p(0, 1635, 302),
            p(185, 1617, 253),
            p(283, 1520, 151),
        ],
        0.026,
        BRASS,
    );
    for i in -3i32..=3 {
        let x = i * 62;
        let y = 1638 - i * i * 3;
        let z = 303 - i * i * 5;
        let h = 184 - i.abs() * 39;
        m.local(p(x, y, z), Quat::from_rotation_z(-0.137 * i as f32), |m| {
            m.cone(Vec3::ZERO, p(0, h, 0), 0.033, 0.011, 8, BRASS);
            jewel(m, p(0, h, 0), 31, pearl);
            jewel(m, p(0, 6, 13), 29, pearl);
            if i == 0 {
                lozenge(m, 66, 78, BRASS);
                m.local(p(0, 0, 15), Quat::IDENTITY, |m| lozenge(m, 47, 55, silk));
            }
        });
    }
    m.local(p(-153, 474, 21), Quat::from_rotation_z(-0.029), |m| {
        // Bias the tulle towards the front to clear the rear ice petals in Surge.
        m.swing(p(0, 167, 0), v(0.061, 0.145, 0.056), Swing::Dangle, |m| {
            for i in 0..3 {
                let r = 492 - i * 31;
                m.local(
                    p(0, 39 * i, 79),
                    Quat::from_rotation_y(i as f32 * 0.18),
                    |m| {
                        let color = [silk, rose, blush][i as usize];
                        flounce(
                            m,
                            &[
                                (-57, r - 59, r - 238, color),
                                (-75, r, r - 181, pearl),
                                (-48, r + 9, r - 173, color),
                                (32, 247, 147, color),
                                (109, 138, 108, color),
                            ],
                            14,
                            0.038,
                        );
                    },
                );
            }
        });
        band(
            m,
            &[
                (165, 161, 133, silk),
                (223, 169, 145, rose),
                (336, 188, 145, rose),
                (514, 244, 162, rose),
                (586, 204, 136, pearl),
            ],
        );
        band(
            m,
            &[
                (137, 200, 179, silk),
                (149, 205, 183, pearl),
                (169, 201, 177, silk),
                (191, 154, 131, silk),
            ],
        );
        for s in SIDES {
            m.tube(
                &[
                    p(102 * s, 181, 134),
                    p(76 * s, 394, 159),
                    p(102 * s, 579, 138),
                ],
                0.012,
                pearl,
            );
            m.local(
                p(0, 179, 207 * s),
                Quat::from_rotation_y(if s == 1 { 0. } else { PI }),
                |m| bow(m, silk, rose),
            );
        }
        m.tube(
            &[
                p(-184, 587, 4),
                p(-148, 553, 121),
                p(0, 483, 168),
                p(148, 553, 121),
                p(184, 587, 4),
            ],
            0.02,
            pearl,
        );
    });
}

fn oracle(m: &mut Mesh) {
    let night = 0x332063;
    let amethyst = 0x7441bf;
    let starshine = 0xffc243;
    let ice = 0x66e4ff;
    // Cusp of the crescent cut into the front of the crown.
    m.tube(
        &[
            p(-310, 1523, 220),
            p(-232, 1629, 248),
            p(0, 1652, 312),
            p(232, 1629, 248),
            p(310, 1523, 220),
        ],
        0.032,
        starshine,
    );
    for s in SIDES {
        m.local(
            p(263 * s, 1627, 249),
            Quat::from_rotation_z(-0.29 * s as f32),
            |m| {
                bib(m, &[(-46, 0), (0, 213), (46, 0)], 29, starshine);
                jewel(m, p(0, 20, 26), 42, amethyst);
                jewel(m, p(0, 175, 4), 32, ice);
            },
        );
        let hook = p(285 * s, 1533, 245);
        jewel(m, hook, 21, BRASS);
        m.swing(hook, v(0.18, 0.1, 0.16), Swing::Dangle, |m| {
            m.tube(
                &[hook, p(361 * s, 1455, 384), p(397 * s, 1320, 475)],
                0.012,
                BRASS,
            );
            m.local(p(397 * s, 1305, 482), Quat::IDENTITY, |m| {
                star(m, 4, 86, starshine);
                jewel(m, p(0, 0, 11), 26, ice);
            });
        });
    }
    m.local(p(0, 1720, 295), Quat::IDENTITY, |m| {
        for i in 0..14 {
            let point = |j: i32, inside: bool| {
                let a = (j as f32 - 7.) * 0.32 - 0.68;
                v(a.sin(), a.cos(), 0.) * if inside { 0.116 } else { 0.149 }
                    + if inside { p(-28, 24, 0) } else { Vec3::ZERO }
            };
            m.plate(
                &[
                    point(i, false),
                    point(i + 1, false),
                    point(i + 1, true),
                    point(i, true),
                ],
                p(0, 0, -34),
                starshine,
            );
        }
        m.local(p(-46, 48, 0), Quat::IDENTITY, |m| star(m, 4, 76, ice));
    });
    // Keep the top piping below the low petals, including the glide pose.
    m.local(p(66, 0, 16), Quat::IDENTITY, |m| {
        facing(
            m,
            &[
                (316, 438, 352, starshine),
                (352, 461, 376, amethyst),
                (414, 445, 357, night),
                (769, 326, 294, night),
                (850, 372, 336, amethyst),
                (896, 374, 338, starshine),
                (936, 218, 184, night),
                (974, 125, 112, amethyst),
                (988, 94, 96, starshine),
            ],
            48,
            |a, i| {
                let fold = (a * 12.).cos() * 0.03;
                let drop = if i < 3 {
                    0.149 + 0.014 * a.cos() - 0.61 * fold
                } else {
                    0.
                };
                v(fold * a.sin(), drop, fold * a.cos())
            },
        );
        m.tube(
            &[
                p(-284, 880, 239),
                p(-175, 817, 319),
                p(0, 748, 361),
                p(175, 817, 319),
                p(284, 880, 239),
            ],
            0.024,
            starshine,
        );
        for i in 0..12 {
            let a = i as f32 * TAU / 12.;
            let (x, z) = a.sin_cos();
            m.local(
                v(0.436 * x, 0.644 + 0.014 * z, 0.358 * z),
                Quat::from_rotation_y(a) * Quat::from_rotation_x(-0.17),
                |m| {
                    star(
                        m,
                        4,
                        if i % 3 == 0 { 112 } else { 62 },
                        if i % 2 == 0 { starshine } else { ice },
                    );
                },
            );
        }
        m.local(p(0, 758, 386), Quat::IDENTITY, |m| {
            star(m, 8, 154, starshine);
            jewel(m, p(0, 0, 34), 64, amethyst);
            jewel(m, p(0, 0, 79), 35, ice);
        });
    });
}

fn knight(m: &mut Mesh) {
    let steel = 0xacbcd4;
    let shade = 0x526083;
    let shine = 0xeff6fe;
    let velvet = 0x912535;
    m.local(p(-25, 0, 66), Quat::IDENTITY, |m| {
        band(
            m,
            &[
                (1356, 413, 346, shade),
                (1387, 522, 411, shade),
                (1450, 537, 414, BRASS),
                (1477, 533, 411, steel),
                (1620, 412, 342, steel),
                (1737, 262, 224, shine),
                (1773, 118, 118, shade),
            ],
        );
        for s in SIDES {
            m.local(
                p(s * 460, 1281, 155),
                Quat::from_rotation_y(s as f32 * 0.84),
                |m| {
                    bib(
                        m,
                        &[(-87, 132), (-76, -186), (20, -130), (128, 123)],
                        55,
                        steel,
                    );
                    jewel(m, p(0, 76, 4), 44, BRASS);
                },
            );
        }
        // A flanged eyelet where the sprout emerges through the helm.
        m.local(
            p(131, 1731, -205),
            Quat::from_rotation_arc(Vec3::Y, v(0.36, 1., -0.77).normalize()),
            |m| {
                band(
                    m,
                    &[
                        (-51, 91, 86, shade),
                        (7, 80, 78, steel),
                        (16, 76, 73, BRASS),
                    ],
                );
                m.ring(p(0, 16, 0), 0.071, 0.070, 0.012, BRASS);
            },
        );
        // Raised visor and horsehair plume.
        m.local(p(0, 1482, 402), Quat::from_rotation_x(-0.45), |m| {
            bib(
                m,
                &[
                    (-369, 0),
                    (-269, 193),
                    (0, 233),
                    (269, 193),
                    (369, 0),
                    (0, -51),
                ],
                125,
                shade,
            );
            for i in -3i32..=3 {
                let x = i * 82;
                m.block(p(x, 89, 8), p(47, 209 - 33 * i.abs(), 45), 0.012, steel);
            }
            m.rod(p(-318, 7, 0), p(0, -39, 0), 0.026, BRASS);
            m.rod(p(318, 7, 0), p(0, -39, 0), 0.026, BRASS);
        });
        m.rod(p(0, 1718, 0), p(0, 1875, 0), 0.071, BRASS);
        m.swing(p(0, 1844, 8), v(0.135, 0.116, 0.15), Swing::Plume, |m| {
            m.tube(
                &[
                    p(0, 1833, 12),
                    p(92, 1990, 95),
                    p(265, 2072, 179),
                    p(489, 1988, 203),
                    p(532, 1835, 213),
                ],
                0.083,
                velvet,
            );
            m.tube(
                &[
                    p(-43, 1844, 36),
                    p(43, 2030, 128),
                    p(222, 2125, 224),
                    p(438, 2073, 248),
                ],
                0.047,
                0xe93e43,
            );
        });
        for i in 0..3 {
            let y = 454 + i * 138;
            let r = 534 + i * 48;
            band(
                m,
                &[
                    (y, r, r - 105, BRASS),
                    (y + 32, r, r - 105, steel),
                    (y + 155, r - 23, r - 104, shade),
                ],
            );
        }
        for s in SIDES {
            m.local(
                p(s * 585, 768, 164),
                Quat::from_rotation_z(-0.32 * s as f32),
                |m| {
                    m.ball(Vec3::ZERO, p(239, 211, 244), steel);
                    m.ring(p(0, -33, 0), 0.232, 0.241, 0.022, BRASS);
                    for i in -1..=1 {
                        jewel(m, p(i * 93, -21, 234 - i * i * 18), 21, shade);
                    }
                },
            );
            m.local(
                p(0, 606, s * 493),
                Quat::from_rotation_y(if s == 1 { 0. } else { PI }),
                |m| {
                    bib(
                        m,
                        &[
                            (-177, 248),
                            (-173, -173),
                            (0, -302),
                            (173, -173),
                            (177, 248),
                        ],
                        65,
                        BRASS,
                    );
                    m.local(p(0, 0, 9), Quat::IDENTITY, |m| {
                        bib(
                            m,
                            &[
                                (-146, 238),
                                (-143, -151),
                                (0, -258),
                                (143, -151),
                                (146, 238),
                            ],
                            15,
                            velvet,
                        );
                        m.block(p(0, 3, 15), p(48, 264, 31), 0.007, BRASS);
                        m.block(p(0, 45, 16), p(182, 46, 32), 0.007, BRASS);
                    });
                },
            );
        }
    });
}

fn nurse(m: &mut Mesh) {
    let mint = 0x17aaa2;
    let white = 0xfffbf5;
    let coral = 0xf5626d;
    m.local(p(0, 1635, 315), Quat::from_rotation_x(-0.19), |m| {
        // The crown is a leaf, wider than it is deep. Leave an opening
        // through the folded band so it can emerge above the cap.
        m.local(p(0, 0, -55), Quat::IDENTITY, |m| {
            band(
                m,
                &[
                    (12, 291, 109, white),
                    (12, 302, 119, white),
                    (20, 310, 126, mint),
                    (52, 309, 125, white),
                    (126, 299, 124, white),
                    (134, 291, 117, white),
                    (134, 278, 105, white),
                    (12, 291, 109, white),
                ],
            );
        });
        m.local(p(0, 0, 92), Quat::IDENTITY, |m| {
            bib(
                m,
                &[
                    (-238, 0),
                    (-308, 185),
                    (-211, 222),
                    (211, 222),
                    (308, 185),
                    (238, 0),
                ],
                47,
                white,
            );
            m.block(p(0, 36, 5), p(497, 47, 21), 0.009, mint);
            for side in SIDES {
                m.ball(p(30 * side, 151, 3), p(36, 36, 12), mint);
            }
            m.local(p(0, 0, 11), Quat::IDENTITY, |m| {
                bib(m, &[(-62, 138), (0, 74), (62, 138)], 13, mint)
            });
        });
    });
    // Wrap only the central stem. The lower mint sprigs have independent joints.
    m.local(p(0, 0, 151), Quat::IDENTITY, |m| {
        band(
            m,
            &[
                (697, 304, 265, mint),
                (766, 336, 289, white),
                (1074, 228, 222, mint),
                (1144, 308, 258, white),
                (1183, 318, 265, white),
                (1204, 275, 179, mint),
            ],
        );

        for s in SIDES {
            m.rod(p(s * 90, 1068, 4), p(s * 239, 1174, -4), 0.044, white);
            m.ball(p(s * 227, 1132, -36), p(127, 115, 152), mint);
        }
        // Hang the case from the bib in the gap between the two front
        // shoots. A shoulder-to-hand strap would cut through the moving mint.
        let clasp = p(0, 996, 327);
        for side in SIDES {
            let path = [
                p(142 * side, 1158, 210),
                p(123 * side, 1135, 241),
                p(103 * side, 1098, 253),
                p(64 * side, 1045, 285),
                p(21 * side, 1004, 324),
            ];
            m.tube(&path, 0.018, HIDE);
            jewel(m, path[1], 23, BRASS);
        }
        jewel(m, clasp, 36, BRASS);
        jewel(m, clasp + p(0, 0, 20), 21, mint);
        // The smock stops the case on its backswing.
        m.swing(clasp, v(0.123, 0.064, 0.112), Swing::Cloth, |m| {
            m.tube(
                &[
                    p(-64, 922, 361),
                    p(-53, 976, 338),
                    p(-35, 990, 330),
                    p(35, 990, 330),
                    p(53, 976, 338),
                    p(64, 922, 361),
                ],
                0.017,
                HIDE,
            );
            m.local(p(0, 828, 368), Quat::IDENTITY, |m| {
                m.block(Vec3::ZERO, p(256, 215, 116), 0.03, 0xb63949);
                m.block(p(0, 2, 23), p(250, 203, 97), 0.027, coral);
                m.block(p(0, 58, 66), p(242, 76, 29), 0.012, 0xff897c);
                for side in SIDES {
                    m.block(p(65 * side, 104, -2), p(41, 21, 42), 0.007, BRASS);
                    jewel(m, p(94 * side, 49, 81), 10, BRASS);
                }
                m.block(p(0, -6, 84), p(120, 40, 28), 0.006, white);
                m.block(p(0, -6, 85), p(40, 120, 28), 0.006, white);
            });
        });
    });
}

fn feather(m: &mut Mesh, span: i32, r: i32, body: u32, light: u32) {
    let row = |i: i32, x: i32| {
        let t = i as f32 / 6.;
        let w = [0, 43, 80, 100, 94, 60, 0][i as usize] * r / 100;
        p(x * w, span * i / 6, if x == 0 { 22 } else { 0 }) + v(t * t * 0.11, 0., -t * t * 0.048)
    };
    for i in 0..6 {
        for s in SIDES {
            let a = row(i, 0);
            let b = row(i + 1, 0);
            let c = row(i + 1, s);
            let d = row(i, s);
            m.quad(a, b, c, d, if s == 1 { body } else { light });
            m.quad(d, c, b, a, body);
        }
        m.rod(row(i, 0), row(i + 1, 0), 0.009, LINEN);
    }
}

fn privateer(m: &mut Mesh) {
    let purple = 0x361837;
    let silk = 0xab203d;
    // A lifted front and two pitched corners give the tricorn its three peaks.
    facing(
        m,
        &[
            (1416, 390, 338, silk),
            (1424, 512, 436, silk),
            (1488, 526, 442, 0x1e142a),
            (1569, 654, 533, purple),
            (1614, 662, 545, BRASS),
            (1644, 651, 535, purple),
            (1625, 621, 497, purple),
            (1520, 504, 408, purple),
            (1632, 406, 342, purple),
            (1664, 344, 279, purple),
        ],
        48,
        |a, i| {
            let edge = [0., 0., 0., 0.74, 1., 1., 1., 0., 0., 0.][i];
            let peak = (3. * a).cos() * 0.5 + 0.5;
            v(
                -0.137 * peak * a.sin(),
                0.178 * peak,
                -0.136 * peak * a.cos(),
            ) * edge
        },
    );
    m.local(p(-411, 1616, 147), Quat::from_rotation_z(0.82), |m| {
        feather(m, 540, 94, 0xf95859, silk)
    });
    m.local(p(0, 1636, 445), Quat::IDENTITY, |m| {
        for s in SIDES {
            m.rod(p(-119, 68 * s, 0), p(119, -68 * s, 0), 0.022, LINEN);
            for t in SIDES {
                jewel(m, p(119 * s, 68 * t, 0), 23, LINEN);
            }
        }
        m.ball(p(0, 41, 32), p(98, 86, 31), LINEN);
        m.block(p(0, -21, 33), p(106, 78, 49), 0.013, LINEN);
        for s in SIDES {
            m.ball(p(39 * s, 42, 60), p(28, 39, 11), purple);
        }
    });
    // Raise the hoop above the claw and set it outside the rind.
    let hook = p(545, 1382, 242);
    m.rod(p(313, 1384, 183), hook, 0.027, BRASS);
    jewel(m, hook, 31, BRASS);
    m.swing(hook, v(0.19, 0.16, 0.119), Swing::Dangle, |m| {
        m.local(p(545, 1286, 242), Quat::from_rotation_x(PI / 2.), |m| {
            m.ring(Vec3::ZERO, 0.068, 0.096, 0.016, BRASS);
            jewel(m, p(0, 0, -96), 32, BRASS);
        });
    });
    m.local(p(0, 0, 32), Quat::IDENTITY, |m| {
        band(
            m,
            &[
                (526, 340, 280, purple),
                (685, 494, 406, purple),
                (882, 526, 447, purple),
                (948, 502, 423, purple),
            ],
        );
        m.local(p(0, 818, 0), Quat::from_rotation_z(-0.124), |m| {
            band(
                m,
                &[
                    (-74, 552, 465, silk),
                    (-34, 558, 471, 0xf14752),
                    (-17, 561, 474, silk),
                    (72, 545, 466, silk),
                ],
            );
            m.local(p(-381, 20, 365), Quat::from_rotation_y(-0.63), |m| {
                bow(m, silk, BRASS)
            });
        });
        band(
            m,
            &[
                (632, 494, 405, HIDE),
                (649, 512, 427, 0x492234),
                (708, 537, 444, HIDE),
                (737, 531, 440, HIDE),
            ],
        );
        m.block(p(0, 684, 444), p(221, 148, 58), 0.018, BRASS);
        m.block(p(0, 684, 467), p(146, 84, 24), 0.008, HIDE);
        m.block(p(55, 684, 476), p(89, 21, 26), 0.004, BRASS);
    });
}

// Fold leaves at their own petioles when the outfit narrows the available
// space. Keep the bind pivot and normals, including the leaf's flexible tip.
fn fold(id: &str, joint: &crate::Node) -> Option<(Quat, f32)> {
    let root = joint.position;
    let delta = joint.data.tip - root;
    let radial = v(delta.x, 0., delta.z).normalize_or_zero();
    Some(match (id, joint.name.as_str()) {
        // Tuck the long leaves inside the pointed hat, clear of the brim.
        ("cebola", "wind-leaf") => (Quat::IDENTITY, 0.17),
        ("bambu", "wind-leaf") if root.y < 1.3 && delta.x < 0. && delta.z > 0. => {
            (Quat::IDENTITY, 0.62)
        }
        // Fold the crown into the opening of the helmet and the tricorn.
        ("melancia", "wind-leaf") => (Quat::from_axis_angle(Y.cross(radial), -0.73), 0.86),
        ("cacau", "wind-leaf") if root.y < 1.7 => (
            Quat::from_rotation_arc(delta.normalize(), v(-0.42, -0.86, 0.29).normalize()),
            0.42,
        ),
        ("pitaya", "wind-leaf") => (Quat::from_axis_angle(Y.cross(radial), -0.38), 0.91),
        // The two front petals sit behind the lantern supports.
        ("vitoria", "rosette-leaf") if root.y > 0.95 && root.z > 0. => {
            (Quat::from_rotation_x(-0.23), 1.)
        }
        ("dioneia", "wind-leaf") => (Quat::from_axis_angle(Y.cross(radial), 0.51), 1.),
        // Flare the husk as a skirt below the sheriff's belt. Both rotate
        // with the cob, including the change to the grounded stance.
        ("milho", "cob-leaf") => (Quat::from_axis_angle(Y.cross(radial), 0.82), 0.69),
        ("pimenta", "wind-leaf") if root.y > 1.45 => {
            let out = v(-0.38, -0.072, -0.25).normalize();
            (
                Quat::from_axis_angle(out, 0.83) * Quat::from_rotation_arc(delta.normalize(), out),
                0.77,
            )
        }
        ("abacaxi", "wind-leaf") => {
            let angle = if delta.y < 0.26 { -0.64 } else { -0.32 };
            (Quat::from_axis_angle(Y.cross(radial), angle), 1.)
        }
        _ => return None,
    })
}

// Bend the two front and two side shoots around the apron hem. Leave
// the inner stem, rear shoots, buds and the leaf attachments in place.
fn skirt_apron(vertex: &mut [f32; 12]) {
    let [x, y, z, ..] = *vertex;
    if !(0.55..0.965).contains(&y) || x.abs() < 0.077 || z < -0.09 || z > y - 0.29 {
        return;
    }
    let side = x.signum();
    let offset = |height: f32| {
        let rise = smoothstep(0.55, 0.72, height);
        if z > 0.077 {
            // The two front leaves grow at slightly different heights.
            let joint = 0.89 + 0.01 * side;
            let t = ((height - 0.72) / (joint - 0.72)).clamp(0., 1.);
            v(side * 0.15, 0., 0.168) * (rise * (1. - t * t))
        } else {
            v(side * 0.116, 0., -0.012) * (rise * (1. - smoothstep(0.71, 0.965, height)))
        }
    };
    let position = v(x, y, z) + offset(y);
    let mut normal = Vec3::from_slice(&vertex[3..6]);
    let slope = (offset(y + 0.001) - offset(y - 0.001)) / 0.002;
    normal.y -= normal.dot(slope);
    vertex[..3].copy_from_slice(&position.to_array());
    vertex[3..6].copy_from_slice(&normal.normalize_or_zero().to_array());
}

fn fit_foliage(model: &mut Model) {
    let mut refit = false;
    for part in &mut model.parts {
        let mut joint = &model.rig.nodes[part.node];
        let mut origin = Vec3::ZERO;
        while joint.name.is_empty() && joint.parent >= 0 {
            origin -= joint.position;
            joint = &model.rig.nodes[joint.parent as usize];
        }
        if model.id == "bananeira"
            && joint.name == "flutter"
            && joint.position.z < 0.130
            && joint.position.y > 1.7
        {
            // Keep the hanging flower under the skirt during the full sway.
            for vertex in &mut part.vertices {
                let gather = 1. - smoothstep(0.82, 1.31, vertex[1]);
                vertex[0] *= 1. - 0.73 * gather;
                vertex[2] += (0.102 - vertex[2]) * 0.63 * gather;
            }
        }
        // The lip and lateral lobes open above the collar. Give the side
        // petals more reach while retaining the corolla's flutter pivot.
        if model.id == "orquidea" && joint.name == "flutter" && part.surge_root.is_none() {
            for vertex in &mut part.vertices {
                if vertex[1] < 1.35 {
                    let fold = if vertex[2] > 0. { 0.51 } else { 0.46 };
                    vertex[1] = 1.35 + fold * (vertex[1] - 1.35);
                    vertex[4] /= fold;
                    let n = Vec3::from_slice(&vertex[3..6]).normalize_or_zero();
                    vertex[3..6].copy_from_slice(&n.to_array());
                }
            }
        }
        if joint.name == "plant-body" && part.surface == 1 && part.surge_root.is_none() {
            match model.id.as_str() {
                // The eight rigid sepals rest on the neck above the kimono.
                // Leave the new shoots below the sleeves in their own space.
                "vitoria" => {
                    for vertex in &mut part.vertices {
                        if (0.582..0.696).contains(&vertex[1]) {
                            vertex[1] = 0.688 + (vertex[1] - 0.676) * 0.36;
                        }
                    }
                }
                // Fold the two fixed leaves up around the neckline rather
                // than letting them emerge through the sides of the bodice.
                "lirio" if part.vertices.iter().any(|v| v[0] < -0.55) => {
                    for vertex in &mut part.vertices {
                        let [x, y, z, ..] = *vertex;
                        if (0.612..1.022).contains(&y) && (-0.031..0.119).contains(&z) {
                            let reach = (x + 0.144).abs();
                            let fold = smoothstep(0.05, 0.34, reach);
                            vertex[0] = -0.144 + (x + 0.144) * 0.40;
                            vertex[1] += fold * if x < -0.144 { 0.375 } else { 0.306 };
                        }
                    }
                }
                _ => (),
            }
        }
        // The dragon fruit's scales are rigid. Flatten the rows under the
        // jacket and tricorn without touching the claws or crown springs.
        if model.id == "pitaya"
            && joint.name == "plant-body"
            && part.surface == 1
            && part.surge_root.is_none()
        {
            for vertex in &mut part.vertices {
                let y = vertex[1];
                let covered = 1. - smoothstep(1.07, 1.155, y) + smoothstep(1.332, 1.415, y);
                if y > 0.575 && covered > 0. {
                    let scale = 1. - 0.28 * covered;
                    vertex[0] *= scale;
                    vertex[2] = 0.03 + (vertex[2] - 0.03) * scale;
                }
            }
        }
        if matches!(model.id.as_str(), "hortela" | "pimenta" | "orquidea")
            && joint.name == "plant-body"
            && part.surge_root.is_none()
        {
            // Sew rigid foliage into the outfit instead of letting a tall
            // stem poke through the brim, back or sides of the fabric.
            for vertex in &mut part.vertices {
                let y = vertex[1];
                if vertex[7] <= vertex[6] {
                    continue;
                }
                match model.id.as_str() {
                    "hortela" => skirt_apron(vertex),
                    "pimenta" if y > 1.40 => vertex[1] = 1.40 + (y - 1.40) * 0.63,
                    "orquidea" if (0.35..1.16).contains(&y) => {
                        let f = smoothstep(0.35, 0.59, y) * (1. - smoothstep(1.0, 1.16, y));
                        let collar = smoothstep(0.82, 0.944, y) * (1. - smoothstep(0.99, 1.155, y));
                        vertex[0] += (0.062 - vertex[0]) * 0.71 * f;
                        vertex[0] += (0.016 - vertex[0]) * 0.80 * collar;
                        vertex[2] *= 1. - 0.59 * collar;
                    }
                    _ => (),
                }
            }
        }
        let Some((rotation, scale)) = fold(&model.id, joint) else {
            continue;
        };
        for vertex in &mut part.vertices {
            let point = Vec3::from_slice(vertex);
            let normal = Vec3::from_slice(&vertex[3..6]);
            vertex[..3].copy_from_slice(&(origin + rotation * (point - origin) * scale).to_array());
            vertex[3..6].copy_from_slice(&(rotation * normal).to_array());
        }
        refit = true;
    }
    if refit {
        for joint in &mut model.rig.nodes {
            if let Some((rotation, scale)) = fold(&model.id, joint) {
                joint.data.tip =
                    joint.position + rotation * (joint.data.tip - joint.position) * scale;
            }
        }
        model.leaves = model.leaves();
    }
}

fn witch(m: &mut Mesh) {
    let brim = 0x201838;
    let violet = 0x573086;
    let jade = 0x81ef9c;
    facing(
        m,
        &[
            (1115, 302, 264, brim),
            (1110, 760, 617, 0x321845),
            (1138, 788, 649, violet),
            (1174, 754, 631, brim),
            (1211, 436, 358, 0x9a3b74),
            (1322, 390, 303, BRASS),
            (1346, 381, 293, violet),
            (1576, 327, 272, brim),
            (1767, 327, 278, violet),
            (1888, 328, 282, violet),
            (2115, 179, 153, violet),
            (2196, 77, 63, brim),
            (2113, 14, 12, brim),
            (2077, 0, 0, brim),
        ],
        40,
        |a, i| {
            if i <= 4 {
                return v(0., 0.048 * a.cos() + 0.041 * (3. * a).sin(), 0.);
            }
            match i {
                7 => p(-39, 0, 0),
                8 => p(-42, 0, 0),
                9 => p(31, 0, 0),
                10 => p(173, 0, 0),
                11 => p(338, 0, 0),
                12 => p(487, 0, 0),
                13 => p(500, 0, 0),
                _ => Vec3::ZERO,
            }
        },
    );
    m.local(p(0, 1334, 355), Quat::from_rotation_x(-0.39), |m| {
        lozenge(m, 114, 105, BRASS);
        m.local(p(0, 0, 13), Quat::IDENTITY, |m| lozenge(m, 71, 64, jade));
    });
    // The filigree star clears the bent tip even at full tilt.
    let hook = p(509, 2086, 0);
    jewel(m, hook, 23, BRASS);
    m.swing(hook, v(0.36, 0.22, 0.39), Swing::Dangle, |m| {
        m.rod(hook, p(509, 1946, 0), 0.012, BRASS);
        m.local(p(509, 1898, 0), Quat::IDENTITY, |m| star(m, 5, 87, BRASS));
    });
    for (x, y, z, r) in [
        (155, 1492, 276, 51),
        (-166, 1704, 273, 69),
        (158, 1953, 250, 58),
    ] {
        m.local(p(x, y, z), Quat::IDENTITY, |m| star(m, 4, r, BRASS));
    }
    facing(
        m,
        &[
            (269, 643, 481, violet),
            (329, 663, 493, brim),
            (458, 616, 475, violet),
            (552, 591, 461, 0x92366f),
            (615, 605, 478, brim),
            (717, 597, 461, violet),
            (792, 595, 443, violet),
        ],
        36,
        |a, i| {
            v(
                0.,
                if i >= 4 {
                    -0.188 * a.cos()
                } else {
                    0.032 * (9. * a).cos()
                },
                0.,
            )
        },
    );
    m.local(p(0, 476, 485), Quat::from_rotation_z(-0.22), |m| {
        m.rod(p(0, 0, 0), p(0, 93, 0), 0.046, 0x4aaf93);
        m.rod(p(0, 52, 0), p(0, 88, 0), 0.058, BRASS);
        m.rod(p(0, 84, 0), p(0, 115, 0), 0.039, HIDE);
        jewel(m, p(0, -41, 0), 94, 0x39bc97);
        m.ball(p(0, -57, 10), p(85, 65, 91), jade);
        jewel(m, p(-32, -35, 87), 19, LINEN);
    });
}

// Pop the kernels from the dent of the tilted hat, not the bare cob.
// Rebase both the vertices and their opening pivot, so intermediate frames
// also stay inside the crown until the kernels reach the top.
fn fit_harvest(model: &mut Model) {
    for part in &mut model.parts {
        let joint = &model.rig.nodes[part.node];
        if joint.name != "corn-head" {
            continue;
        }
        let Some(root) = part.surge_root.as_mut() else {
            continue;
        };
        let top = p(132, 1964, 0) - joint.position;
        for vertex in &mut part.vertices {
            let offset = Vec3::from_slice(vertex) - *root;
            vertex[..3].copy_from_slice(&(top + offset * 0.79).to_array());
        }
        *root = top;
    }
}

fn sheriff(m: &mut Mesh) {
    let saddle = 0xac5428;
    let red = 0xb92529;
    let dark = 0x4e281b;
    m.local(p(57, 0, 0), Quat::from_rotation_z(-0.038), |m| {
        facing(
            m,
            &[
                (1556, 333, 300, dark),
                (1541, 568, 491, saddle),
                (1549, 695, 564, 0xd78a49),
                (1581, 707, 573, saddle),
                (1596, 677, 549, saddle),
                (1604, 420, 386, dark),
                (1627, 414, 382, HIDE),
                (1719, 398, 361, saddle),
                (1942, 387, 326, saddle),
                (2017, 276, 240, 0xc57339),
                (1965, 185, 161, saddle),
                (1964, 0, 0, dark),
            ],
            40,
            |a, i| {
                v(
                    0.,
                    if (1..=4).contains(&i) {
                        0.17 * a.sin().powi(4)
                    } else {
                        0.
                    },
                    0.,
                )
            },
        );
        m.local(p(0, 1654, 380), Quat::IDENTITY, |m| {
            m.ball(Vec3::ZERO, p(92, 88, 33), BRASS);
            m.ball(p(0, 0, 27), p(58, 55, 21), 0x22c0a6);
        });
        // The cob leans toward the brim. Centre the belt on the grain rows
        // instead of the crown; fold both edges back against the kernels.
        m.local(p(-67, 0, 0), Quat::IDENTITY, |m| {
            facing(
                m,
                &[
                    (720, 327, 281, dark),
                    (723, 394, 343, dark),
                    (773, 422, 374, saddle),
                    (981, 451, 387, red),
                    (1030, 457, 399, 0xe34227),
                    (1108, 447, 387, red),
                    (1128, 432, 393, red),
                    (1130, 337, 294, red),
                ],
                40,
                |a, i| {
                    v(
                        0.,
                        if i == 3 || i == 4 {
                            -0.193 * a.cos().max(0.).powi(6)
                        } else {
                            0.
                        },
                        0.,
                    )
                },
            );
            m.local(p(-297, 963, 313), Quat::from_rotation_y(-0.66), |m| {
                star(m, 6, 165, BRASS);
                for i in 0..6 {
                    let (x, y) = (i as f32 * TAU / 6.).sin_cos();
                    jewel(m, v(0.152 * x, 0.152 * y, 0.), 22, BRASS);
                }
                jewel(m, p(0, 0, 19), 57, saddle);
                jewel(m, p(0, 0, 45), 38, BRASS);
            });
            m.ball(p(0, 1019, -418), p(93, 77, 76), red);
            // The loose ends of the bandana clear the two holsters.
            m.local(p(0, 1010, -475), Quat::from_rotation_y(PI), |m| {
                bow(m, red, 0xe34227);
                m.swing(p(0, -7, 3), v(0.48, 0.07, 0.127), Swing::Cloth, |m| {
                    for s in SIDES {
                        m.local(
                            p(s * 14, 0, 6),
                            Quat::from_rotation_z(s as f32 * 0.184),
                            |m| {
                                bib(
                                    m,
                                    &[(-24, 0), (-41, -224), (0, -176), (42, -226), (29, 0)],
                                    24,
                                    red,
                                );
                                m.rod(p(-32, -149, 0), p(31, -149, 0), 0.012, LINEN);
                            },
                        );
                    }
                });
            });
            for s in SIDES {
                m.block(p(245 * s, 806, -293), p(169, 167, 111), 0.023, HIDE);
                m.block(p(245 * s, 845, -345), p(177, 95, 34), 0.009, saddle);
                jewel(m, p(245 * s, 829, -367), 20, BRASS);
            }
        });
    });
}

fn pilot(m: &mut Mesh) {
    let leather = 0x733522;
    let gold = 0xffd064;
    let fleece = 0xeef9f5;
    m.local(p(0, 0, 40), Quat::IDENTITY, |m| {
        band(
            m,
            &[
                (1416, 374, 327, HIDE),
                (1456, 454, 379, leather),
                (1535, 415, 349, leather),
                (1632, 324, 277, leather),
                (1680, 156, 145, leather),
            ],
        );
        m.ring(p(0, 1491, 0), 0.431, 0.361, 0.044, 0x331f23);
        m.rod(p(-137, 1550, 365), p(137, 1550, 365), 0.024, BRASS);
        for s in SIDES {
            m.ball(p(394 * s, 1252, -65), p(102, 245, 165), leather);
            m.ball(p(462 * s, 1276, -65), p(67, 153, 151), HIDE);
            m.ball(p(512 * s, 1276, -65), p(43, 113, 116), BRASS);
            m.local(
                p(189 * s, 1550, 337),
                Quat::from_rotation_y(s as f32 * 0.36) * Quat::from_rotation_x(-0.36),
                |m| {
                    m.ball(Vec3::ZERO, p(172, 151, 75), 0x251d2c);
                    m.ball(p(0, 3, 31), p(149, 133, 67), BRASS);
                    m.material(2, |m| m.ball(p(0, 3, 65), p(126, 108, 51), 0x0c5870));
                    m.rod(p(-72, 8, 104), p(-11, 69, 104), 0.016, 0x93ffff);
                },
            );
        }
        band(
            m,
            &[
                (679, 292, 251, leather),
                (839, 422, 362, leather),
                (904, 445, 382, gold),
                (949, 457, 396, fleece),
                (1010, 459, 396, fleece),
                (1051, 438, 387, fleece),
            ],
        );
        m.ball(p(-286, 981, 311), p(98, 98, 87), gold);
        // Put the trailing (-X) scarf into the local -Z wind frame.
        m.local(p(-316, 978, 344), Quat::from_rotation_y(PI / 2.), |m| {
            m.swing(Vec3::ZERO, v(0.34, 0.085, 0.135), Swing::Tail, |m| {
                m.local(Vec3::ZERO, Quat::from_rotation_y(-PI / 2.), |m| {
                    for i in 0..2 {
                        m.local(
                            p(0, 0, 44 - i * 49),
                            Quat::from_rotation_z(0.046 - i as f32 * 0.255),
                            |m| {
                                bib(
                                    m,
                                    &[
                                        (0, 48),
                                        (-254, 109),
                                        (-616, 53),
                                        (-502, 0),
                                        (-613, -64),
                                        (-238, -8),
                                        (0, -57),
                                    ],
                                    28,
                                    fleece,
                                );
                            },
                        );
                    }
                });
            });
        });
        m.local(p(0, 833, 397), Quat::IDENTITY, |m| {
            for s in SIDES {
                bib(
                    m,
                    &[(0, 0), (146 * s, 3), (206 * s, 61), (46 * s, 61)],
                    21,
                    BRASS,
                );
            }
            star(m, 5, 71, LINEN);
        });
    });
}

fn lifeguard(m: &mut Mesh) {
    let rescue = 0xff5332;
    let milk = 0xfff3d3;
    let sea = 0x0ca9ba;
    m.local(p(-120, 0, 246), Quat::IDENTITY, |m| {
        facing(
            m,
            &[
                (1440, 429, 396, milk),
                (1452, 445, 413, rescue),
                (1524, 409, 372, rescue),
                (1558, 358, 333, rescue),
            ],
            32,
            |a, i| {
                v(
                    0.,
                    0.,
                    if i == 1 || i == 2 {
                        a.cos().max(0.) * 0.287
                    } else {
                        0.
                    },
                )
            },
        );
        m.local(p(0, 1503, 666), Quat::from_rotation_x(-0.12), |m| {
            m.block(p(0, 0, 39), p(153, 45, 44), 0.007, milk);
            m.block(p(0, 0, 40), p(43, 134, 44), 0.007, milk);
        });
        m.local(p(0, 881, 70), Quat::from_rotation_z(-0.08), |m| {
            m.ring(Vec3::ZERO, 0.474, 0.412, 0.109, rescue);
            for i in 0..4 {
                let a = (i as f32 + 0.5) * PI / 2.;
                let (x, z) = a.sin_cos();
                m.local(v(0.474 * x, 0., 0.412 * z), Quat::from_rotation_y(a), |m| {
                    m.rod(p(-78, 0, 0), p(78, 0, 0), 0.119, milk);
                });
            }
        });
        // Clip the lanyard to the front of the float, outside its rolled edge.
        let loop_end = p(0, 756, 594);
        for s in SIDES {
            let clip = p(s * 211, 876 - 17 * s, 554);
            jewel(m, clip, 36, BRASS);
            m.tube(
                &[clip, p(s * 151, 829 - s * 11, 601), loop_end],
                0.016,
                0x175070,
            );
        }
        m.swing(loop_end, v(0.18, 0.13, 0.36), Swing::Dangle, |m| {
            m.rod(loop_end, p(0, 701, 605), 0.022, BRASS);
            m.local(p(0, 653, 616), Quat::from_rotation_z(-0.26), |m| {
                m.block(p(56, 25, -7), p(176, 76, 99), 0.014, BRASS);
                m.rod(p(141, 28, -6), p(162, 28, -6), 0.066, sea);
                m.rod(p(0, 0, -84), p(0, 0, 70), 0.093, sea);
                m.rod(p(0, 0, 70), p(0, 0, 93), 0.075, BRASS);
                m.rod(p(0, 0, 93), p(0, 0, 106), 0.044, 0x20436a);
                m.block(p(84, 61, 0), p(43, 9, 65), 0.002, HIDE);
            });
        });
    });
    m.local(p(63, 0, -113), Quat::from_rotation_z(-0.212), |m| {
        band(
            m,
            &[
                (364, 253, 230, sea),
                (405, 255, 233, milk),
                (438, 254, 224, rescue),
                (761, 234, 206, milk),
                (799, 217, 183, rescue),
            ],
        );
        m.local(p(0, 694, 207), Quat::IDENTITY, |m| bow(m, milk, sea));
    });
}

// The six side shoots rise from below the skirt. Gather their lower leaves
// under the dress, then let the stems fan out above the sash. Roots and
// flowering tips keep their original bind points and follow their own springs.
fn lace_stems(model: &mut Model) {
    for part in &mut model.parts {
        let mut joint = &model.rig.nodes[part.node];
        while joint.name.is_empty() && joint.parent >= 0 {
            joint = &model.rig.nodes[joint.parent as usize];
        }
        let side_branch = joint.name == "flutter" && joint.position.y < 0.2;
        let flowering_branch = joint.name == "plant-body" && part.surge_root.is_some();
        if !side_branch && !flowering_branch {
            continue;
        }
        for vertex in &mut part.vertices {
            let y = vertex[1];
            let gather = smoothstep(0.17, 0.44, y) * (1. - smoothstep(0.84, 1.092, y));
            vertex[0] *= 1. - 0.881 * gather;
            vertex[2] += (0.151 - vertex[2]) * 0.867 * gather;
            // The six stems exit together at the back of the waist.
            // Keep the sprays behind the lace as they fan out.
            // The two Surge branches grow up through the sash. They have
            // no flutter and need a shorter bend while their buds unfold.
            let bend = if flowering_branch {
                0.24 * (1. - smoothstep(1.38, 1.82, y))
            } else {
                (0.378 + joint.position.z) * (1. - smoothstep(1.69, 2.12, y))
            };
            vertex[2] -= bend * smoothstep(0.79, 1.08, y);
        }
    }
}

fn countess(m: &mut Mesh) {
    let velvet = 0x702554;
    let lace = 0xfff2cf;
    let satin = 0xdd89be;
    m.local(p(0, 0, 91), Quat::IDENTITY, |m| {
        m.local(p(0, 1336, 77), Quat::from_rotation_x(PI / 2. + 0.11), |m| {
            flounce(
                m,
                &[
                    (-36, 275, 310, velvet),
                    (-11, 369, 404, satin),
                    (56, 416, 446, lace),
                    (78, 420, 456, lace),
                    (77, 391, 426, satin),
                    (43, 353, 394, velvet),
                    (27, 264, 294, velvet),
                ],
                17,
                0.015,
            );
            for s in SIDES {
                m.ring(p(0, 42 + s * 18, 0), 0.331, 0.366, 0.022, lace);
            }
        });
        m.local(p(-302, 1518, 222), Quat::from_rotation_z(0.86), |m| {
            for i in 0..7 {
                let (x, y) = (i as f32 * TAU / 7.).sin_cos();
                m.ball(v(x * 0.071, y * 0.071, 0.), p(58, 58, 36), satin);
            }
            jewel(m, p(0, 0, 17), 61, velvet);
            jewel(m, p(0, 0, 58), 37, BRASS);
        });
        // The overskirt and the lace are sewn together just below the belt.
        m.swing(p(0, 806, 0), v(0.057, 0.093, 0.066), Swing::Dangle, |m| {
            flounce(
                m,
                &[
                    (368, 372, 315, satin),
                    (383, 478, 391, lace),
                    (409, 479, 398, velvet),
                    (440, 467, 398, velvet),
                    (592, 421, 357, velvet),
                    (789, 217, 205, velvet),
                    (831, 178, 170, velvet),
                ],
                12,
                0.025,
            );
            flounce(
                m,
                &[
                    (620, 364, 327, satin),
                    (639, 421, 367, lace),
                    (667, 404, 348, satin),
                    (792, 226, 211, satin),
                ],
                12,
                0.023,
            );
        });
        band(
            m,
            &[
                (783, 241, 221, BRASS),
                (802, 239, 216, velvet),
                (841, 216, 211, velvet),
                (866, 273, 229, velvet),
                (885, 308, 250, velvet),
            ],
        );
        flounce(
            m,
            &[
                (854, 210, 190, lace),
                (917, 348, 275, satin),
                (957, 345, 273, lace),
                (983, 201, 192, lace),
            ],
            15,
            0.024,
        );
        for i in -6..=6 {
            let a = i as f32 * 0.237;
            jewel(
                m,
                v(0.332 * a.sin(), 0.953 - 0.055 * a.cos(), 0.287 * a.cos()),
                29,
                lace,
            );
        }
        m.local(p(0, 898, 305), Quat::IDENTITY, |m| {
            bow(m, velvet, 0xae4169);
            m.ball(p(0, 0, 56), p(58, 69, 32), BRASS);
            m.ball(p(0, 0, 75), p(38, 51, 28), 0x0a9d8a);
        });
        m.local(p(0, 822, -244), Quat::from_rotation_y(PI), |m| {
            bow(m, satin, velvet)
        });
    });
}

fn lantern(m: &mut Mesh) {
    let ink = 0x1f344b;
    m.lath(
        Vec3::ZERO,
        &[
            (-0.236, 0.069, 0.069, ink),
            (-0.187, 0.074, 0.074, BRASS),
            (-0.167, 0.111, 0.111, 0xdc342f),
            (-0.11, 0.142, 0.142, 0xe54431),
            (0., 0.153, 0.153, 0xff653e),
            (0.11, 0.142, 0.142, 0xe54431),
            (0.167, 0.111, 0.111, BRASS),
            (0.19, 0.072, 0.072, ink),
            (0.232, 0.072, 0.072, ink),
        ],
        16,
    );
    for j in -2i32..=2 {
        let y = j * 48;
        let r = 0.154 - y.pow(2) as f32 * 0.00000081;
        m.ring(p(0, y, 0), r, r, 0.008, 0xb12625);
    }
    for s in SIDES {
        m.local(
            p(0, 0, 155 * s),
            Quat::from_rotation_y(if s == 1 { 0. } else { PI }),
            |m| star(m, 5, 94, 0xffe286),
        );
    }
    m.rod(p(0, -236, 0), p(0, -287, 0), 0.025, BRASS);
}

fn festival(m: &mut Mesh) {
    let indigo = 0x1f344b;
    let scarlet = 0xdc342f;
    let gold = 0xffd357;
    m.local(p(0, 0, 98), Quat::IDENTITY, |m| {
        band(
            m,
            &[
                (1332, 280, 242, scarlet),
                (1373, 311, 294, scarlet),
                (1410, 303, 284, gold),
                (1434, 293, 276, scarlet),
                (1467, 270, 231, scarlet),
            ],
        );
        for s in SIDES {
            m.rod(p(274 * s, 1362, 166), p(387 * s, 1602, 241), 0.022, gold);
            jewel(m, p(387 * s, 1602, 241), 52, scarlet);
            m.tube(
                &[
                    p(273 * s, 1389, 195),
                    p(521 * s, 1462, 492),
                    p(735 * s, 1444, 619),
                    p(735 * s, 1351, 631),
                ],
                0.021,
                gold,
            );
            let hook = p(735 * s, 1367, 631);
            jewel(m, hook, 31, gold);
            m.swing(hook, v(0.147, 0.164, 0.149), Swing::Dangle, |m| {
                m.local(p(735 * s, 1143, 631), Quat::IDENTITY, lantern);
            });
            m.local(
                p(284 * s, 1394, 164),
                Quat::from_rotation_y(s as f32 * 0.56),
                |m| {
                    for i in 0..5 {
                        let (x, y) = (i as f32 * TAU / 5.).sin_cos();
                        m.ball(v(x * 0.07, y * 0.07, 0.), p(45, 45, 36), 0xff6743);
                    }
                    jewel(m, p(0, 0, 39), 39, gold);
                },
            );
        }
        flounce(
            m,
            &[
                (357, 335, 276, scarlet),
                (389, 364, 304, indigo),
                (458, 354, 282, indigo),
                (559, 244, 243, indigo),
                (581, 279, 273, gold),
                (604, 288, 284, scarlet),
                (620, 168, 164, indigo),
            ],
            10,
            0.017,
        );
        for s in SIDES {
            m.local(
                p(s * 237, 522, 28),
                Quat::from_rotation_z(s as f32 * 0.56),
                |m| {
                    m.lath(
                        Vec3::ZERO,
                        &[
                            (-0.136, 0.082, 0.134, scarlet),
                            (-0.098, 0.096, 0.151, gold),
                            (-0.082, 0.095, 0.151, indigo),
                            (0.054, 0.103, 0.141, indigo),
                            (0.103, 0.089, 0.099, indigo),
                            (0.123, 0.048, 0.059, gold),
                        ],
                        18,
                    );
                    m.local(p(0, 5, 143), Quat::IDENTITY, |m| star(m, 6, 65, gold));
                },
            );
            m.tube(
                &[p(s * 226, 587, 160), p(s * 131, 574, 270), p(0, 553, 327)],
                0.031,
                scarlet,
            );
        }
        m.block(p(0, 504, 287), p(502, 173, 137), 0.034, gold);
        m.block(p(0, 504, 340), p(515, 100, 94), 0.016, scarlet);
        m.local(p(0, 504, 398), Quat::IDENTITY, |m| lozenge(m, 88, 83, gold));
        for s in SIDES {
            m.local(p(108 * s, 502, -244), Quat::from_rotation_y(PI), |m| {
                bow(m, scarlet, gold)
            });
        }
    });
}

fn carnival(m: &mut Mesh) {
    let teal = 0x1ec9bb;
    let berry = 0xe6216a;
    let plum = 0x722456;
    let gold = 0xffc354;
    // The fruit curves away from the trunk. Fit the headpiece in the fruit frame.
    m.local(
        p(-221, 1496, 339),
        Quat::from_rotation_z(0.16) * Quat::from_rotation_x(-0.29),
        |m| {
            // Keep the tiara fixed. The quills share a spring behind its central gem.
            m.swing(p(0, 20, 145), v(0.116, 0.096, 0.141), Swing::Plume, |m| {
                for i in -3i32..=3 {
                    let color = match i.abs() {
                        0 | 3 => berry,
                        1 => teal,
                        _ => gold,
                    };
                    m.local(
                        p(i * 62, 25, 160 - i * i * 9),
                        Quat::from_rotation_z(i as f32 * 0.37),
                        |m| {
                            feather(m, 584 - 44 * i.abs(), 91, color, plum);
                        },
                    );
                }
            });
            m.tube(
                &[
                    p(-322, -33, 8),
                    p(-206, 3, 141),
                    p(0, -25, 208),
                    p(206, 3, 141),
                    p(322, -33, 8),
                ],
                0.041,
                gold,
            );
            for i in -3i32..=3 {
                let x = i * 74;
                m.local(
                    p(x, 29, 229 - i * i * 12),
                    Quat::from_rotation_z(-0.18 * i as f32),
                    |m| {
                        lozenge(m, 61, if i == 0 { 119 } else { 85 }, gold);
                        m.local(p(0, 0, 13), Quat::IDENTITY, |m| {
                            lozenge(
                                m,
                                41,
                                if i == 0 { 91 } else { 57 },
                                if i % 2 == 0 { teal } else { berry },
                            )
                        });
                    },
                );
            }
        },
    );
    for s in SIDES {
        let cord = [
            p(-201 + 268 * s, 1173, 245),
            p(-184 + 271 * s, 1006, 437),
            p(-124 + 227 * s, 864, 512),
            p(-64, 703, 550),
        ];
        m.tube(&cord, 0.016, plum);
        for (i, pair) in cord.windows(2).enumerate() {
            for j in 0..3 {
                let bead = pair[0].lerp(pair[1], (j as f32 + 0.5) / 3.);
                jewel(m, bead, 34, if (i + j) % 2 == 0 { gold } else { teal });
            }
        }
    }
    // The fruit and flower hang in front of the trunk. Both must sit
    // inside the same skirt, with room for the flower to sway.
    m.local(p(58, 0, 14), Quat::from_rotation_z(0.033), |m| {
        flounce(
            m,
            &[
                (444, 494, 509, berry),
                (484, 548, 543, plum),
                (518, 544, 539, teal),
                (584, 433, 470, teal),
                (688, 420, 453, berry),
                (733, 407, 436, berry),
            ],
            13,
            0.045,
        );
        m.ring(p(0, 733, 0), 0.407, 0.436, 0.008, gold);
        band(
            m,
            &[
                (591, 454, 489, gold),
                (618, 453, 488, berry),
                (679, 443, 480, gold),
                (704, 438, 477, gold),
            ],
        );
        m.local(p(-111, 654, 509), Quat::IDENTITY, |m| {
            star(m, 8, 164, gold);
            jewel(m, p(0, 0, 37), 83, teal);
            jewel(m, p(0, 0, 91), 36, LINEN);
        });
    });
}

fn fossil_armor(model: &mut Model) {
    // Follow the unnamed skin joint shared by the head and stem in foliage::trap_stem.
    let stem = model.rig.nodes.iter().position(|j| {
        j.name.is_empty()
            && j.parent >= 0
            && model.rig.nodes[j.parent as usize].name == "plant-body"
    });
    let rust = linear(0x914132);
    let clay = linear(0xd36823);
    // Keep the red gums and eye highlights, shade the hide like dark amber scales.
    for part in &mut model.parts {
        let owner = &model.rig.nodes[part.node];
        let jaw = owner.name == "trap-jaw"
            || (owner.parent >= 0 && model.rig.nodes[owner.parent as usize].name == "trap-jaw");
        if Some(part.node) != stem && !jaw {
            continue;
        }
        for vertex in &mut part.vertices {
            let [r, g, b] = [vertex[6], vertex[7], vertex[8]];
            if g > r {
                let plate = (vertex[1] * 39. + 14. * vertex[0].abs()).cos();
                let mut tone = rust.lerp(clay, 0.53 + 0.28 * plate);
                if jaw && r > 0.44 * g {
                    tone = linear(0xffc273);
                }
                vertex[6..9].copy_from_slice(&(tone * (0.44 + g + 0.2 * b)).to_array());
            }
        }
    }
    attach(model, "trap stem", stem, fossil);
    kit(model, "trap-jaw", 0, |m| jaw_guard(m, true));
    kit(model, "trap-jaw", 1, |m| jaw_guard(m, false));
}

fn fossil(m: &mut Mesh) {
    let ivory = 0xffe0b3;
    let rust = 0x834a3a;
    let amber = 0xea7324;
    m.local(p(0, 0, -309), Quat::IDENTITY, |m| {
        // Bony fan behind the face and a neck guard in front.
        m.ball(p(0, 1867, -217), p(751, 496, 149), rust);
        m.ball(p(0, 1897, -271), p(688, 459, 147), amber);
        // Vertebral keel and pairs of ribs on the back of the frill.
        for i in -2i32..=2 {
            let y = 1881 + i * 128;
            let w = 481 - i.abs() * 70;
            let z = -421 + i * i * 6;
            m.local(p(0, y, z), Quat::from_rotation_y(PI), |m| {
                for side in SIDES {
                    m.tube(
                        &[p(0, 0, 0), p(167 * side, 42, -6), p(w * side, 64, -39)],
                        0.032,
                        ivory,
                    );
                }
                lozenge(m, 94, 92, ivory);
            });
        }
        for i in -5..=5 {
            let (x, y) = (i as f32 * 0.271).sin_cos();
            let a = v(0.561 * x, 1.881 + 0.397 * y, -0.214);
            m.cone(
                a,
                v(0.93 * x, 1.889 + 0.704 * y, -0.084),
                0.103,
                0.006,
                8,
                ivory,
            );
            jewel(m, a + Z * 0.079, 81, amber);
        }
        // Fossil tooth on a leather loop behind the frill. It follows the bite
        // with the neck and stays behind both moving lips, even when they fold.
        let anchor = p(0, 1530, -348);
        jewel(m, anchor, 53, HIDE);
        m.swing(anchor, v(0.22, 0.18, 0.25), Swing::Dangle, |m| {
            m.rod(anchor, p(0, 1394, -386), 0.021, HIDE);
            m.rod(p(-46, 1388, -385), p(46, 1388, -385), 0.054, BRASS);
            m.cone(p(0, 1357, -385), p(0, 1242, -412), 0.083, 0.049, 9, ivory);
            m.cone(p(0, 1242, -412), p(0, 1162, -460), 0.050, 0.002, 9, LINEN);
        });
        band(
            m,
            &[
                (2079, 369, 192, HIDE),
                (2101, 430, 263, rust),
                (2130, 337, 247, ivory),
                (2184, 192, 156, ivory),
                (2211, 0, 0, ivory),
            ],
        );
        for s in SIDES {
            m.ball(p(435 * s, 1874, -21), p(120, 257, 162), ivory);
            m.ball(p(449 * s, 1912, 102), p(80, 124, 66), rust);
            jewel(m, p(448 * s, 1924, 141), 53, amber);
            m.tube(
                &[
                    p(55 * s, 2107, 243),
                    p(207 * s, 2159, 195),
                    p(361 * s, 2107, 103),
                    p(439 * s, 1984, 64),
                ],
                0.054,
                ivory,
            );
            m.cone(
                p(461 * s, 1825, 43),
                p(568 * s, 1646, 197),
                0.099,
                0.002,
                8,
                ivory,
            );
            m.cone(
                p(348 * s, 1767, 146),
                p(422 * s, 1632, 218),
                0.068,
                0.002,
                7,
                ivory,
            );
            m.cone(
                p(282 * s, 2157, 129),
                p(393 * s, 2314, 273),
                0.125,
                0.073,
                10,
                ivory,
            );
            m.cone(
                p(393 * s, 2314, 273),
                p(468 * s, 2398, 454),
                0.074,
                0.001,
                10,
                ivory,
            );
            m.rod(p(275 * s, 2179, 120), p(303 * s, 2201, 154), 0.112, HIDE);
        }
        m.local(p(0, 2113, 255), Quat::IDENTITY, |m| {
            lozenge(m, 123, 91, ivory);
            m.cone(Vec3::ZERO, p(0, 136, 207), 0.072, 0.003, 9, ivory);
        });
        for i in 0..3 {
            let y = 805 + i * 103;
            let r = 182 - i * 12;
            m.local(p(-56 + 18 * i, y, 64 - i * 18), Quat::IDENTITY, |m| {
                band(
                    m,
                    &[
                        (0, r, r, HIDE),
                        (32, r, r, rust),
                        (139, r - 46, r - 48, rust),
                    ],
                );
                bib(
                    m,
                    &[(-r, 22), (0, -68), (r, 22), (r, 91), (-r, 91)],
                    74,
                    ivory,
                );
            });
        }
    });
}

// Both valves are exported in rest orientation; build the bone plates in the
// flat blade's frame, then follow the opening and snap on that valve's hinge.
fn jaw_guard(m: &mut Mesh, upper: bool) {
    let sign = if upper { 1 } else { -1 };
    let tilt = if upper { -0.75 } else { 0.41 };
    let width = if upper { 0.583 } else { 0.546 };
    let bone = 0xffe0b3;
    let edge = 0xc98a53;
    let dark = 0x643328;
    m.local(Vec3::ZERO, Quat::from_rotation_x(tilt), |m| {
        let rim = |a: f32| {
            let (x, z) = a.sin_cos();
            v(
                width * x * (0.94 + 0.10 * z),
                0.,
                0.486 + 0.485 * z - 0.048 * (-9. * x * x).exp(),
            )
        };
        let y = Y * sign as f32;
        let hub = v(0., 0., 0.49);
        let outside = hub + y * 0.197;
        // A saddle on the back of each lobe, with the enamel band wrapping
        // past its lip so the leaf can close on an unobstructed interior.
        for j in 0..32 {
            let a = (j as f32 - 16.) * TAU / 32.;
            let b = a + TAU / 32.;
            let row = |t: f32, depth: f32, h: f32| hub + (rim(t) - hub) * depth + y * h;
            let points = |t: f32| {
                [
                    row(t, 1.045, -0.01),
                    row(t, 1.054, 0.065),
                    row(t, 0.947, 0.118),
                    row(t, 0.53, 0.181),
                ]
            };
            let l = points(a);
            let r = points(b);
            for i in 0..3 {
                let color = [dark, if j % 2 == 0 { bone } else { LINEN }, edge][i];
                if !upper {
                    m.quad(l[i], l[i + 1], r[i + 1], r[i], color);
                } else {
                    m.quad(r[i], r[i + 1], l[i + 1], l[i], color);
                }
            }
            if !upper {
                m.tri(l[3], outside, r[3], bone);
            } else {
                m.tri(r[3], outside, l[3], bone);
            }
        }
        for i in -4i32..=4 {
            let a = i as f32 * 0.31 + if upper { 0. } else { 0.151 };
            let anchor = rim(a);
            let dir = (anchor - hub).normalize();
            let fang = if upper && i.abs() == 2 {
                0.211
            } else if upper {
                0.163
            } else {
                0.143
            };
            let start = anchor + 0.04 * y;
            let bend = anchor + 0.067 * dir - 0.022 * y;
            let end = anchor + 0.111 * dir - fang * y;
            m.cone(start, bend, 0.069, 0.056, 8, bone);
            m.cone(bend, end, 0.057, 0.001, 8, LINEN);
        }
        for s in SIDES {
            // Recesses and a raised nasal ridge in the fossilized snout.
            m.ball(p(151 * s, 191 * sign, 702), p(93, 54, 132), bone);
            m.ball(p(157 * s, 226 * sign, 755), p(51, 27, 76), dark);
            m.rod(
                p(537 * s, 41 * sign, 310),
                p(572 * s, 48 * sign, 423),
                0.062,
                HIDE,
            );
        }
    });
}
