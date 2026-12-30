//! First-person fittings. Parts are attached to the moving stock or to the
//! individual blade. Keep loading chambers, sights and firing sockets free.
use super::*;

const BRASS: u32 = 0xe9ac48;
const INK: u32 = 0x1b2336;
const LEATHER: u32 = 0x5c3227;
const IVORY: u32 = 0xffedc9;
const STEEL: u32 = 0xc1d4df;

pub(super) fn dress(model: &mut Model) {
    let palette = uniform(&model.id);
    tailor(model, palette.map(linear));
    let (socket, relief): (&str, fn(&mut Mesh)) = match model.id.as_str() {
        "marujo" => ("fps", shield),
        "cuspidor" => ("body", remedy),
        "mergulhador" => ("body", orbit),
        "geada" => ("body", sun),
        "roqueiro" => ("body", rocker),
        "bomba" => ("body", extinguisher),
        "apicultor" => ("body", kabuto),
        "maquinista" => ("body", baron),
        "ferreiro" => ("fps", eagle),
        "arqueiro" => ("bow-upper", fox),
        "medico" => ("body", kitchen),
        "cartografo" => ("body", magnifier),
        "ninja" => {
            for (joint, hand) in [("escultura", 1), ("knife-left", -1)] {
                kit(model, joint, 0, |m| m.material(5, |m| oni(m, hand)));
            }
            return;
        }
        _ => unreachable!("unknown viewmodel {}", model.id),
    };
    kit(model, socket, 0, |m| m.material(5, relief));
}

// The original AO, fasteners, hand colour and glass survive the change of suit.
fn tailor(model: &mut Model, [cloth, metal, light]: [Vec3; 3]) {
    let leather = linear(LEATHER);
    let id = model.id.as_str();
    for part in &mut model.parts {
        if part.surge_root.is_some() || matches!(part.surface, 6 | 8) {
            continue;
        }
        for vertex in &mut part.vertices {
            let pigment = Vec3::from_slice(&vertex[6..]);
            let value = pigment.max_element();
            let soft = 0.53 + 0.52 * value;
            let warm = pigment.x > pigment.z * 1.09;
            let paint = match part.surface {
                3 if id != "ferreiro" && id != "ninja" => continue,
                0 if value > 0.26 && !warm => light * soft,
                0 if warm => cloth * soft,
                4 if warm && pigment.y > pigment.x * 0.54 => metal * soft,
                4 if value < 0.027 => cloth * 0.19,
                4 => cloth * soft,
                5 if warm && id == "apicultor" => cloth * 0.88 + Vec3::splat(value * 0.063),
                5 if warm => metal * soft,
                3 | 5 if value < 0.055 => pigment,
                3 | 5 => cloth * 0.48 + Vec3::splat(0.36 * value),
                7 if matches!(id, "roqueiro" | "medico" | "bomba" | "mergulhador")
                    && value > 0.08 =>
                {
                    cloth * soft
                }
                7 if id == "geada" => cloth * (0.45 + value * 0.4),
                7 if value > 0.25 && warm => metal * 0.72,
                7 => leather * soft,
                _ => continue,
            };
            paint.write_to_slice(&mut vertex[6..]);
        }
    }
}

// Build on a dial in XY. Its face points along +Z in this frame.
fn disc(m: &mut Mesh, z: f32, radius: f32, depth: f32, color: u32) {
    m.cone(Z * (z - depth), Z * z, radius, radius, 32, color);
}

fn rim(m: &mut Mesh, z: f32, radius: f32, wire: f32, color: u32) {
    m.local(Z * z, Quat::from_rotation_x(PI * 0.5), |m| {
        m.ring(Vec3::ZERO, radius, radius, wire, color)
    });
}

fn radial(m: &mut Mesh, count: usize, mut detail: impl FnMut(&mut Mesh, usize)) {
    for i in 0..count {
        m.local(
            Vec3::ZERO,
            Quat::from_rotation_z(TAU * i as f32 / count as f32),
            |m| detail(m, i),
        );
    }
}

fn shield(m: &mut Mesh) {
    // A round Viking shield strapped across the shank of the anchor.
    let grip = Y * 0.48 - Z * 0.877;
    m.local(p(0, 115, -212), Quat::from_rotation_arc(Y, grip), |m| {
        for side in [-1, 1] {
            let c = p(0, side * 48, 0);
            m.cone(c - Y * 0.016, c + Y * 0.016, 0.049, 0.049, 16, LEATHER);
            m.ring(c, 0.048, 0.048, 0.006, BRASS);
        }
        m.local(Z * 0.045, Quat::IDENTITY, |m| {
            disc(m, 0.002, 0.098, 0.022, INK);
            disc(m, 0.006, 0.091, 0.008, 0x2e5878);
            rim(m, 0.007, 0.092, 0.007, 0xeabb65);
            radial(m, 8, |m, i| {
                let width = if i % 2 == 0 { 0.015 } else { 0.009 };
                let end = if i % 2 == 0 { 0.081 } else { 0.069 };
                m.plate(
                    &[
                        v(-width, 0.020, 0.006),
                        v(0., end, 0.006),
                        v(width, 0.020, 0.006),
                    ],
                    Z * 0.005,
                    if i % 2 == 0 { 0x82e3fb } else { IVORY },
                );
                m.ball(p(0, 92, 13), v(0.006, 0.006, 0.004), STEEL);
            });
            m.ball(Z * 0.009, v(0.034, 0.034, 0.019), 0x71899e);
            rim(m, 0.012, 0.033, 0.004, BRASS);
        });
    });
}

fn remedy(m: &mut Mesh) {
    // Clamped poison ampoule, with a curved return line sunk into the receiver.
    m.block(p(-87, 80, -157), p(104, 49, 108), 0.013, INK);
    m.tube(
        &[
            p(-113, 163, -158),
            p(-111, 193, -160),
            p(-89, 202, -177),
            p(-53, 199, -202),
            p(-23, 169, -215),
            p(-23, 116, -215),
        ],
        0.009,
        LEATHER,
    );
    m.local(p(-114, 89, -156), Quat::from_rotation_z(0.1), |m| {
        m.glow(0.21, |m| {
            m.lath(
                Vec3::ZERO,
                &[
                    (-0.027, 0.031, 0.031, 0x316953),
                    (-0.021, 0.040, 0.040, 0x5fb54b),
                    (0.039, 0.040, 0.040, 0xa3ff66),
                    (0.055, 0.020, 0.020, 0xddff94),
                    (0.062, 0.020, 0.020, 0x83dd64),
                ],
                18,
            )
        });
        for i in 0..6 {
            let a = TAU * i as f32 / 6.;
            let r = v(a.cos(), 0., a.sin()) * 0.040;
            m.rod(r - Y * 0.024, r + Y * 0.038, 0.0035, BRASS);
        }
        for h in [-0.024, 0.038] {
            m.ring(Y * h, 0.040, 0.040, 0.006, BRASS);
        }
        m.cone(Y * 0.053, Y * 0.078, 0.027, 0.024, 12, 0xd69953);
        m.ring(Y * 0.071, 0.024, 0.024, 0.003, INK);
    });
}

fn orbit(m: &mut Mesh) {
    // Ceramic scope shroud. The sight axis and both lenses are left open.
    m.local(p(0, 155, -153), Quat::IDENTITY, |m| {
        disc(m, 0.041, 0.067, 0.082, 0xf2fafa);
        for side in [-1, 1] {
            rim(m, side as f32 * 0.039, 0.067, 0.006, 0xff672c);
        }
        m.local(p(-61, 6, 0), Quat::from_rotation_y(-PI * 0.5), |m| {
            disc(m, 0.012, 0.035, 0.022, INK);
            rim(m, 0.012, 0.034, 0.003, STEEL);
            m.glow(0.18, |m| {
                m.ball(Z * 0.013, v(0.015, 0.015, 0.008), 0x68dafa);
                m.local(
                    Z * 0.016,
                    Quat::from_rotation_z(0.42) * Quat::from_rotation_x(0.2),
                    |m| {
                        m.ring(Vec3::ZERO, 0.026, 0.012, 0.0025, IVORY);
                    },
                );
            });
        });
    });
    // Low twin fins at the front clamp, well below the crosshair.
    for side in [-1, 1] {
        m.local(
            p(side * 57, 24, -556),
            Quat::from_rotation_y(-PI * 0.5 * side as f32),
            |m| {
                m.block(Vec3::ZERO, p(105, 61, 28), 0.009, 0xe6f4f3);
                m.plate(
                    &[p(-46, 19, 10), p(-27, 59, 10), p(35, 31, 10), p(44, -6, 10)],
                    Z * 0.01,
                    0xff672c,
                );
            },
        );
    }
}

// Egyptian winged sun. Anchor the quills to the stationary ferrule so they
// never wobble with the levitating ice crystal.
fn sun(m: &mut Mesh) {
    m.local(p(0, -15, -397), Quat::IDENTITY, |m| {
        for side in [-1, 1] {
            for i in 0..4 {
                let tint = [0x1a4d88, 0x39bfaa, 0x143372, 0x299c88][i as usize];
                let a = p(48 * side, 20 - i * 18, -i * 3);
                let b = p((212 - i * 23) * side, 101 - i * 49, -83 + i * 15);
                let c = b - p(8 * side, 25, 0);
                let d = a - Y * 0.019;
                m.plate(&[a, b, c, d], -Z * 0.019, tint);
                m.rod(a, b, 0.004, BRASS);
                m.rod(c, b, 0.004, BRASS);
            }
        }
        m.local(
            p(-18, 97, 42),
            Quat::from_rotation_y(-0.73) * Quat::from_rotation_x(-0.6),
            |m| {
                disc(m, 0., 0.061, 0.022, 0x10559f);
                rim(m, 0., 0.058, 0.008, BRASS);
                radial(m, 12, |m, _| {
                    m.rod(Y * 0.029 + Z * 0.001, Y * 0.046 + Z * 0.001, 0.003, IVORY)
                });
                m.glow(0.18, |m| {
                    m.ball(Z * 0.005, v(0.028, 0.028, 0.015), 0x25e6ce)
                });
                rim(m, 0.004, 0.027, 0.004, BRASS);
            },
        );
    });
}

// The star is split into five solid rays so the concave outline never
// produces triangles through its valleys.
fn star(m: &mut Mesh, r: f32, color: u32) {
    radial(m, 5, |m, _| {
        m.plate(
            &[
                Vec3::ZERO,
                v(-0.26, 0.358, 0.) * r,
                Y * r,
                v(0.26, 0.358, 0.) * r,
            ],
            Z * 0.007,
            color,
        );
    });
}

fn rocker(m: &mut Mesh) {
    // A swept wing follows the outside of the pickguard, away from the strings.
    for i in 0..3 {
        let x = -84 - i * 29;
        let a = p(x, 55, 28);
        let b = p(x - 31, 58, 27);
        let c = p(x - 62, 83, -172 + i * 51);
        m.plate(
            &[a, b, c],
            Y * 0.019,
            [IVORY, 0xe93270, 0xfab133][i as usize],
        );
        m.rod(b + Y * 0.018, c + Y * 0.018, 0.005, BRASS);
    }
    m.local(p(-112, 76, 38), Quat::from_rotation_x(-1.26), |m| {
        disc(m, 0., 0.065, 0.029, 0x601840);
        rim(m, 0., 0.061, 0.005, BRASS);
        star(m, 0.081, 0xe83672);
        m.local(Z * 0.007, Quat::IDENTITY, |m| star(m, 0.060, 0xffe856));
        m.ball(Z * 0.015, v(0.013, 0.013, 0.008), IVORY);
    });
    // Riff holds the neck across the bottom of the screen. Fit the
    // stars into its side rails, clear of the fingers on the fretboard.
    for side in [-1, 1] {
        let direction = side as f32 * PI * 0.5;
        m.local(
            p(66 * side, 23, -627),
            Quat::from_rotation_y(direction),
            |m| {
                disc(m, 0.008, 0.043, 0.036, INK);
                rim(m, 0.01, 0.043, 0.004, BRASS);
                star(m, 0.053, BRASS);
                m.local(Z * 0.007, Quat::IDENTITY, |m| star(m, 0.037, 0xe83e77));
            },
        );
        for i in 0..3 {
            let z = -505 + i * 39;
            m.local(
                p((32 + i) * side, 20, z),
                Quat::from_rotation_y(direction),
                |m| {
                    star(m, 0.019, 0xa42c59);
                },
            );
        }
    }
}

fn watch_face(m: &mut Mesh, case: u32, face: u32, clock: bool) {
    disc(m, 0., 0.068, 0.026, INK);
    disc(m, 0.009, 0.062, 0.011, face);
    rim(m, 0.010, 0.062, 0.008, case);
    radial(m, 24, |m, i| {
        if clock || !(10..15).contains(&i) {
            let (len, r) = if i % 2 == 0 {
                (0.011, 0.0028)
            } else {
                (0.006, 0.0015)
            };
            let tick = if clock {
                case
            } else if i < 4 {
                0xda332d
            } else {
                INK
            };
            m.rod(p(0, 52, 10), p(0, 52, 10) - Y * len, r, tick);
        }
    });
    if clock {
        m.rod(Z * 0.014, p(-19, 19, 14), 0.004, case);
    }
    m.rod(
        Z * 0.015,
        p(36, 19, 15),
        0.003,
        if clock { 0xb2ffe5 } else { 0xe62425 },
    );
    m.ball(Z * 0.017, v(0.008, 0.008, 0.007), case);
}

fn extinguisher(m: &mut Mesh) {
    // Hose snaked around the drum, under the latch of the moving cassette.
    let hose = [
        p(-102, 103, 5),
        p(-147, 94, -3),
        p(-172, 90, -42),
        p(-174, 86, -182),
        p(-159, 83, -244),
        p(-110, 83, -270),
    ];
    m.tube(&hose, 0.016, INK);
    for c in [p(-172, 88, -89), p(-174, 86, -152)] {
        m.rod(c - Z * 0.011, c + Z * 0.011, 0.022, 0xffdf68);
    }
    m.rod(p(-90, 94, -276), p(-123, 160, -273), 0.024, 0xf1bd46);
    m.local(
        p(-121, 155, -273),
        Quat::from_rotation_y(-0.48) * Quat::from_rotation_x(-0.56),
        |m| watch_face(m, 0xd6382b, IVORY, false),
    );
    m.local(Y * 0.034, Quat::IDENTITY, |m| {
        for z in [-0.361, -0.314] {
            rim(m, z, 0.144, 0.009, 0xffcf30);
        }
    });
}

fn kabuto(m: &mut Mesh) {
    // Segmented lacquer plates with a gold crest on the hive's fixed casing.
    for i in 0..3 {
        let z = -176 + i * 49;
        m.local(p(0, 55, z), Quat::IDENTITY, |m| {
            for j in -3..4 {
                m.local(Vec3::ZERO, Quat::from_rotation_z(0.30 * j as f32), |m| {
                    m.block(p(0, 150, 0), p(47, 23, 42), 0.004, 0x20253e);
                    m.block(p(0, 162, 14), p(46, 6, 9), 0.002, 0xe84625);
                    if j % 2 == 0 {
                        m.ball(p(0, 162, -6), v(0.005, 0.004, 0.005), 0xffcc46);
                    }
                })
            }
        });
    }
    m.local(
        p(-142, 91, -100),
        Quat::from_rotation_y(-1.15) * Quat::from_rotation_x(-0.26),
        |m| {
            m.cone(-Z * 0.027, Z * 0.021, 0.063, 0.058, 6, 0x20253e);
            m.cone(Z * 0.021, Z * 0.025, 0.044, 0.041, 6, 0xe84625);
            radial(m, 3, |m, _| {
                m.ball(p(0, 21, 27), v(0.011, 0.016, 0.007), 0xffcc46);
            });
            disc(m, 0.031, 0.009, 0.009, BRASS);
        },
    );
    m.local(p(0, 208, -205), Quat::from_rotation_x(-0.27), |m| {
        for s in [-1, 1] {
            m.plate(
                &[
                    p(0, 0, 0),
                    p(29 * s, 32, 0),
                    p(101 * s, 67, 0),
                    p(63 * s, 8, 0),
                    p(18 * s, -12, 0),
                ],
                -Z * 0.012,
                0xf4b32a,
            );
        }
        disc(m, 0.004, 0.031, 0.021, INK);
        rim(m, 0.006, 0.029, 0.004, BRASS);
        m.ball(Z * 0.009, v(0.017, 0.017, 0.009), 0xe84625);
    });
}

fn baron(m: &mut Mesh) {
    // The clock, crown and watch chain ride with the stock through both forms.
    m.block(p(-108, 56, -44), p(58, 109, 95), 0.014, LEATHER);
    m.local(
        p(-137, 85, -46),
        Quat::from_rotation_y(-1.03) * Quat::from_rotation_x(-0.56),
        |m| {
            watch_face(m, BRASS, 0x204148, true);
            m.rod(Y * 0.059, Y * 0.078, 0.008, BRASS);
            m.rod(Y * 0.073, Y * 0.084, 0.013, BRASS);
            m.local(Y * 0.089, Quat::IDENTITY, |m| {
                rim(m, 0., 0.014, 0.003, BRASS)
            });
        },
    );
    for i in 0..10 {
        let a = i as f32 / 9.;
        let c = v(
            -0.123 - 0.025 * (a * PI).sin(),
            0.052 - a * 0.049 - 0.046 * (PI * a).sin(),
            -0.003 + a * 0.121,
        );
        m.local(
            c,
            Quat::from_rotation_z(if i % 2 == 0 { 0.5 } else { -0.64 }),
            |m| {
                m.ring(Vec3::ZERO, 0.009, 0.012, 0.0026, BRASS);
            },
        );
    }
    m.rod(p(-90, 3, 115), p(-126, 3, 115), 0.012, BRASS);
}

// A winged relief and a crimson crest rise from the sloped hammer poll.
fn eagle(m: &mut Mesh) {
    m.local(p(0, 167, -218), Quat::from_rotation_x(-0.48), |m| {
        m.block(p(0, 0, -16), p(281, 148, 61), 0.017, 0x76232c);
        for side in [-1, 1] {
            for i in 0..3 {
                let a = p(36 * side, 26 - i * 22, 16);
                let b = p((161 - i * 16) * side, 73 - i * 41, 16);
                m.plate(
                    &[a, b, b + p(-16 * side, -21, 0), a - Y * 0.019],
                    Z * 0.012,
                    BRASS,
                );
            }
        }
        disc(m, 0.034, 0.069, 0.026, 0x3a2930);
        rim(m, 0.034, 0.066, 0.009, 0xe9ae51);
        m.plate(
            &[p(0, -57, 36), p(-34, 2, 36), p(0, 55, 36), p(34, 2, 36)],
            Z * 0.009,
            0xe1ac62,
        );
        m.plate(
            &[p(0, -40, 45), p(-18, 0, 45), p(0, 38, 45), p(18, 0, 45)],
            Z * 0.007,
            0xad1d25,
        );
    });
    for i in -3..=3 {
        let h = 383 - 3 * i * i;
        m.block(
            p(0, h - 55, -404 + i * 22),
            p(52, 100, 24),
            0.006,
            if i % 2 == 0 { 0xab2427 } else { 0xd9382b },
        );
    }
    m.block(p(0, 317, -405), p(86, 53, 172), 0.012, BRASS);
}

// Carved mask on the outward bow limb. Neither cheek crosses the nocking
// point, including when the string and arrow are pulled to full draw.
fn fox(m: &mut Mesh) {
    m.local(p(-16, 168, -66), Quat::from_rotation_y(-0.52), |m| {
        let red = 0xb54020;
        m.plate(
            &[
                p(0, -80, 0),
                p(-63, -17, 0),
                p(-46, 39, 0),
                p(0, 57, 0),
                p(46, 39, 0),
                p(63, -17, 0),
            ],
            -Z * 0.029,
            red,
        );
        for s in [-1, 1] {
            let cheek = |x, y, z| p(s * x, y, z);
            m.plate(
                &[cheek(13, 36, 0), cheek(65, 85, 0), cheek(54, 7, 0)],
                -Z * 0.014,
                red,
            );
            m.plate(
                &[cheek(30, 32, 4), cheek(56, 62, 4), cheek(47, 21, 4)],
                -Z * 0.007,
                IVORY,
            );
            m.plate(
                &[
                    p(0, -80, 2),
                    cheek(59, -17, 2),
                    cheek(27, 2, 2),
                    p(0, -21, 2),
                ],
                Z * 0.008,
                IVORY,
            );
            m.rod(cheek(16, -16, 11), cheek(39, 0, 11), 0.005, INK);
        }
        m.ball(p(0, -53, 11), v(0.014, 0.010, 0.008), INK);
        m.plate(
            &[p(0, 26, 2), p(9, 11, 2), p(0, -6, 2), p(-9, 11, 2)],
            Z * 0.005,
            0x8efad0,
        );
    });
}

fn kitchen(m: &mut Mesh) {
    // A miniature balloon whisk clipped into the left steel guide.
    let a = p(-124, 75, -25);
    m.block(a, p(75, 54, 85), 0.009, IVORY);
    m.cone(a + Z * 0.083, a - Z * 0.107, 0.021, 0.019, 14, 0xc51a24);
    m.rod(a - Z * 0.101, a - Z * 0.131, 0.024, BRASS);
    m.rod(a + Z * 0.081, a + Z * 0.094, 0.021, BRASS);
    for i in 0..8 {
        let t = i as f32 * TAU / 8.;
        let r = v(t.cos(), t.sin(), 0.);
        let path = std::array::from_fn::<_, 13, _>(|step| {
            let a0 = step as f32 * PI / 12.;
            a - Z * (0.120 + 0.178 * (1. - a0.cos()) * 0.5)
                + r * (a0.sin() * (0.034 - 0.013 * a0.cos()))
        });
        m.tube(&path, 0.0036, STEEL);
    }
    // A red cravat under the two plungers.
    for side in [-1, 1] {
        m.plate(
            &[p(0, 6, 110), p(59 * side, 31, 110), p(51 * side, -16, 110)],
            -Z * 0.024,
            0xd82432,
        );
    }
    m.block(p(0, 6, 108), p(29, 33, 22), 0.006, 0x97111a);
}

fn magnifier(m: &mut Mesh) {
    // The open loupe clips to the side of the brass case, leaving the actual
    // needle and the engraved scale readable underneath.
    m.block(p(-107, 62, -44), p(62, 45, 92), 0.008, LEATHER);
    m.local(
        p(-149, 149, -129),
        Quat::from_rotation_y(-0.32) * Quat::from_rotation_x(-0.73),
        |m| {
            m.rod(p(0, -74, 0), p(15, -131, 0), 0.015, BRASS);
            m.rod(p(6, -102, 0), p(33, -212, 0), 0.019, LEATHER);
            m.rod(p(32, -207, 0), p(33, -220, 0), 0.019, BRASS);
            rim(m, 0., 0.075, 0.012, BRASS);
            rim(m, 0.006, 0.067, 0.005, 0x254e54);
            m.tube(
                &[p(-48, 23, 5), p(-40, 37, 5), p(-25, 47, 5), p(-11, 52, 5)],
                0.004,
                0x95ecf4,
            );
        },
    );
}

// Separate left and right knife joints keep the horns on their own guard.
fn oni(m: &mut Mesh, hand: i32) {
    let point = |x, y, z| p(x * hand, y, z);
    m.local(point(0, 70, -131), Quat::from_rotation_x(0.43), |m| {
        m.block(Vec3::ZERO, p(218, 66, 61), 0.012, 0xb92022);
        for s in [-1, 1] {
            let a = p(92 * s, 8, -9);
            let b = p(126 * s, 49, -44);
            let c = p(130 * s, 104, -99);
            m.cone(a, b, 0.027, 0.016, 12, 0xedb265);
            m.cone(b, c, 0.017, 0.001, 12, IVORY);
            m.ball(b, Vec3::splat(0.0163), 0xf7d999);
            m.plate(
                &[
                    p(6 * s, 9, 34),
                    p(71 * s, 26, 34),
                    p(48 * s, -6, 34),
                    p(24 * s, -12, 34),
                ],
                -Z * 0.013,
                INK,
            );
            m.rod(p(23 * s, 0, 35), p(50 * s, 9, 35), 0.005, 0xffca57);
            m.cone(
                p(40 * s, -22, 25),
                p(36 * s, -56, 45),
                0.013,
                0.001,
                10,
                IVORY,
            );
        }
        m.plate(
            &[p(0, -28, 34), p(13, 4, 34), p(0, 31, 34), p(-13, 4, 34)],
            Z * 0.011,
            BRASS,
        );
    });
}
