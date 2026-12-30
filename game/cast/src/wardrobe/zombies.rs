//! Replacement costumes in bind space. Body coordinates are measured from
//! the floor. The head and moving limbs use the pivot of the matching joint.
use super::*;

const INK: u32 = 0x19192a;
const IVORY: u32 = 0xffedbd;
const GOLD: u32 = 0xffca56;
const HIDE: u32 = 0x5c3227;
const RED: u32 = 0xc52b2f;
const SIDES: [f32; 2] = [-1., 1.];

pub(super) fn dress(model: &mut Model) {
    let costume: fn(&mut Model) = match model.id.as_str() {
        "marujo" => viking,
        "cuspidor" => plague,
        "mergulhador" => space,
        "geada" => pharaoh,
        "roqueiro" => starlet,
        "bomba" => fire,
        "apicultor" => samurai,
        "maquinista" => baron,
        "ferreiro" => gladiator,
        "arqueiro" => fox,
        "medico" => chef,
        "cartografo" => sleuth,
        "ninja" => oni,
        _ => return,
    };
    refit(model);
    // Leg trims on the packed trousers include old patches and inlays.
    if !matches!(model.id.as_str(), "medico" | "mergulhador") {
        boots(model);
    }
    costume(model);
}

// A cuff belongs to the upper arm until the elbow, so it can slide over
// the wrist guard when the character aims.
fn sleeves(model: &mut Model, cloth: u32, edge: u32) {
    let big = model.id == "ferreiro";
    // Bind the separate cuff at the elbow. Several old gauntlets have a
    // stitched band under the new one, so follow its tilt and leave clearance.
    if !big {
        for joint in ["rightFore", "leftFore"] {
            // The throwing hand passes directly over the fuse drum during
            // Surge. Keep the reflective cuff inside the elbow's profile.
            if model.id == "bomba" && joint == "rightFore" {
                kit(model, joint, 0, |m| {
                    m.lath(
                        p(0, 0, 19),
                        &[
                            (-0.073, 0.105, 0.106, cloth),
                            (-0.057, 0.111, 0.112, edge),
                            (-0.027, 0.112, 0.113, edge),
                            (0.001, 0.110, 0.111, cloth),
                            (0.025, 0.096, 0.098, cloth),
                            (0.043, 0.068, 0.07, cloth),
                        ],
                        14,
                    );
                });
                continue;
            }
            let draws_string = model.id == "arqueiro" && joint == "rightFore";
            kit(model, joint, 0, |m| {
                let rings = [
                    (-0.131, 0.102, 0.112, cloth),
                    (-0.123, 0.127, 0.132, edge),
                    (-0.101, 0.128, 0.134, edge),
                    (-0.094, 0.127, 0.133, cloth),
                    (-0.06, 0.124, 0.128, cloth),
                    (-0.049, 0.119, 0.124, edge),
                    (-0.032, 0.116, 0.121, edge),
                    (-0.011, 0.106, 0.107, cloth),
                    (0.002, 0.111, 0.113, cloth),
                    (0.026, 0.097, 0.1, cloth),
                    (0.043, 0.068, 0.072, cloth),
                ];
                // The string hand draws close to the chest. End its cuff
                // before the elbow cap while the bow arm keeps its full cover.
                let count = if draws_string { 8 } else { rings.len() };
                m.lath(v(0., 0., 0.021), &rings[..count], 14);
            });
        }
    }
    for joint in ["right", "left"] {
        replace(model, joint, |m| {
            let r = if big { 0.195 } else { 0.131 };
            m.lath(
                v(0., 0., 0.009),
                &[
                    (-0.328, r * 0.47, r * 0.46, cloth),
                    (-0.299, r * 0.734, r * 0.74, cloth),
                    (-0.251, r * 0.778, r * 0.782, cloth),
                    (-0.235, r * 0.83, r * 0.83, cloth),
                    (-0.208, r * 0.94, r * 0.94, edge),
                    (-0.173, r * 0.98, r * 0.98, edge),
                    (-0.17, r * 0.97, r * 0.97, cloth),
                    (-0.067, r * 1.09, r * 1.05, cloth),
                    (0.039, r, r, cloth),
                    (0.091, r * 0.74, r * 0.72, cloth),
                    (0.112, r * 0.28, r * 0.3, cloth),
                ],
                16,
            );
        });
    }
}

fn tunic(m: &mut Mesh, width: f32, cloth: u32, hem: u32) {
    m.lath(
        Vec3::ZERO,
        &[
            (0.625, width * 0.61, 0.149, hem),
            (0.683, width * 0.86, 0.21, hem),
            (0.79, width, 0.237, hem),
            (0.858, width * 0.96, 0.221, cloth),
            (1.015, width * 0.91, 0.201, cloth),
            (1.218, width, 0.224, cloth),
            (1.33, width, 0.208, cloth),
            (1.407, width * 0.82, 0.17, cloth),
            (1.47, 0.155, 0.138, cloth),
            (1.56, 0.107, 0.11, cloth),
        ],
        24,
    );
}

// A round boss, bezel or dial faces +Z instead of following the upright lathe.
fn medallion(m: &mut Mesh, p: Vec3, r: f32, edge: u32, center: u32) {
    m.rod(p - Z * 0.028, p, r, edge);
    m.rod(p, p + Z * 0.009, r * 0.76, center);
}

fn fur(m: &mut Mesh, p: Vec3, rx: f32, rz: f32, tuft: f32) {
    for i in 0..18 {
        let (x, z) = (TAU * i as f32 / 18.).sin_cos();
        let y = if i % 2 == 0 { 0.012 } else { -0.01 };
        let c = if i % 3 == 0 { 0xead2af } else { 0xffebce };
        m.ball(p + v(rx * x, y, rz * z), v(tuft, tuft * 1.13, tuft), c);
    }
}

// A single articulated crest replaces the old cap at its existing mesh index.
// Keep the Surge material and deployment curve, pinning the new trim to the hat.
fn surge_crest(model: &mut Model, pin: Vec3, build: impl FnOnce(&mut Mesh)) {
    let slot = model
        .parts
        .iter()
        .position(|part| part.surge_root.is_some() && model.rig.nodes[part.node].name == "head")
        .expect("costume requires a Surge cap");
    let surface = model.parts[slot].surface;
    let count = model.parts.len();
    kit(model, "head", 0, |m| m.material(surface, build));
    assert_eq!(model.parts.len(), count + 1);
    let mut crest = model.parts.pop().unwrap();
    crest.surge_root = Some(pin);
    model.parts[slot] = crest;
}

fn viking(model: &mut Model) {
    let crest = p(0, 519, 282);
    surge_crest(model, crest, |m| {
        // Swept gold vanes on the helmet's brow leave both horns exposed.
        for side in SIDES {
            for i in 0..3 {
                let dy = i as f32 * 0.043;
                let a = v(side * 0.042, 0.492 + dy, 0.304);
                let b = v(side * (0.212 + dy), 0.525 + dy * 2.1, 0.196);
                m.cone(a, b, 0.034, 0.003, 8, GOLD);
                m.glow(0.31, |m| {
                    m.rod(a + Z * 0.031, a.lerp(b, 0.70) + Z * 0.013, 0.009, 0x7df4ff)
                });
            }
        }
        medallion(m, crest + Z * 0.048, 0.097, GOLD, 0x15344d);
        m.glow(0.44, |m| {
            m.plate(
                &[
                    p(0, 611, 348),
                    p(-42, 523, 348),
                    p(0, 444, 348),
                    p(42, 523, 348),
                ],
                -Z * 0.014,
                0x7df4ff,
            );
        });
    });
    let steel = 0x708fa2;
    replace(model, "head", |m| {
        // Tip the front edge above the moving eyebrows while keeping the
        // back of the helmet seated on the skull and the horn sockets fixed.
        m.local(p(0, 58, 77), Quat::from_rotation_x(-0.21), |m| {
            m.lath(
                v(0., 0., -0.025),
                &[
                    (0.309, 0.37, 0.299, HIDE),
                    (0.34, 0.38, 0.303, 0x33495a),
                    (0.352, 0.384, 0.308, GOLD),
                    (0.418, 0.375, 0.296, steel),
                    (0.454, 0.349, 0.261, steel),
                    (0.524, 0.271, 0.213, 0x46677f),
                    (0.583, 0.152, 0.126, steel),
                    (0.60, 0.072, 0.061, GOLD),
                ],
                28,
            );
            m.ring(v(0., 0.335, -0.025), 0.373, 0.301, 0.012, GOLD);
            m.tube(
                &[
                    v(0., 0.333, 0.282),
                    v(0., 0.42, 0.274),
                    v(0., 0.524, 0.195),
                    v(0., 0.584, 0.108),
                    v(0., 0.601, 0.),
                    v(0., 0.583, -0.143),
                    v(0., 0.524, -0.24),
                    v(0., 0.42, -0.32),
                ],
                0.031,
                GOLD,
            );
        });
        for s in SIDES {
            // Swept segmented horns with broad brass sockets.
            let root = v(0.29 * s, 0.42, 0.);
            let a = v(0.445 * s, 0.42, -0.018);
            let b = v(0.56 * s, 0.512, -0.043);
            let c = v(0.568 * s, 0.631, -0.065);
            m.cone(root, a, 0.119, 0.1, 14, IVORY);
            m.ball(a, Vec3::splat(0.1), IVORY);
            m.ball(b, Vec3::splat(0.077), IVORY);
            m.ball(c, Vec3::splat(0.041), IVORY);
            m.cone(a, b, 0.1, 0.077, 14, IVORY);
            m.cone(b, c, 0.077, 0.041, 14, IVORY);
            m.cone(c, v(0.495 * s, 0.752, -0.052), 0.041, 0.002, 14, IVORY);
            m.cone(root, a - X * s * 0.044, 0.136, 0.122, 16, HIDE);
            m.rod(a - X * s * 0.069, a - X * s * 0.041, 0.129, GOLD);
            for i in 0..3 {
                let a = s * (0.32 + i as f32 * 0.45);
                m.ball(
                    v(
                        a.sin() * 0.38,
                        0.386 + a.cos() * 0.063,
                        a.cos() * 0.294 - 0.027,
                    ),
                    Vec3::splat(0.018),
                    GOLD,
                );
            }
            // Braid from the helmet clasp forward of the ear. The low tail
            // of a straight plait would hang across the raised weapon arm.
            let root = v(s * 0.354, 0.271, 0.132);
            m.ball(root, v(0.062, 0.087, 0.062), 0xb44a23);
            let tie = v(0.378 * s, 0.247, 0.172);
            m.ball(tie, v(0.05, 0.047, 0.051), GOLD);
            m.swing(tie, v(0.159, 0., 0.142), Swing::Dangle, |m| {
                for (i, t) in [0., 1., 2.].into_iter().enumerate() {
                    m.local(
                        v(s * (0.38 + 0.018 * t), 0.221 - 0.031 * t, 0.184 + 0.011 * t),
                        Quat::from_rotation_z(if i == 1 { -s * 0.51 } else { s * 0.51 }),
                        |m| {
                            m.ball(
                                Vec3::ZERO,
                                v(0.037, 0.041, 0.037),
                                if i == 1 { 0xb44a23 } else { 0xe77728 },
                            );
                        },
                    );
                }
                m.rod(
                    v(0.424 * s, 0.129, 0.209),
                    v(0.418 * s, 0.16, 0.206),
                    0.042,
                    GOLD,
                );
                m.cone(
                    v(0.424 * s, 0.129, 0.209),
                    v(0.446 * s, 0.086, 0.23),
                    0.038,
                    0.012,
                    9,
                    0xde6020,
                );
            });
        }
        medallion(m, v(0., 0.495, 0.306), 0.057, HIDE, 0x82e3fb);
    });
    sleeves(model, 0x38536e, HIDE);
    for side in ["left", "right"] {
        kit(model, side, 0, |m| {
            m.ring(v(0., -0.163, 0.018), 0.131, 0.13, 0.014, GOLD);
            m.ball(v(0., 0.037, 0.), v(0.187, 0.121, 0.161), steel);
            m.ring(v(0., 0.008, 0.), 0.18, 0.153, 0.016, GOLD);
        });
    }
    replace(model, "body", |m| {
        tunic(m, 0.337, 0x28435a, HIDE);
        fur(m, v(0., 1.38, 0.), 0.309, 0.16, 0.084);
        for s in SIDES {
            m.tube(
                &[
                    v(0.264 * s, 1.377, -0.156),
                    v(0.232 * s, 1.325, -0.195),
                    v(-0.24 * s, 0.961, -0.151),
                    v(-0.286 * s, 0.9, 0.),
                    v(-0.24 * s, 0.961, 0.151),
                    v(0., 1.13, 0.223),
                    v(0.212 * s, 1.315, 0.188),
                    v(0.242 * s, 1.38, 0.119),
                ],
                0.04,
                HIDE,
            );
            medallion(m, v(s * 0.179, 1.293, 0.237), 0.057, GOLD, steel);
            for i in 0..3 {
                let y = 0.93 - i as f32 * 0.157;
                m.block(v(s * 0.172, y, 0.198), v(0.112, 0.143, 0.052), 0.019, HIDE);
                m.ball(v(s * 0.172, y + 0.037, 0.222), Vec3::splat(0.016), GOLD);
            }
        }
        m.ring(v(0., 0.938, 0.), 0.319, 0.21, 0.047, 0x40262a);
        medallion(m, v(0., 0.932, 0.26), 0.08, GOLD, steel);
        m.plate(
            &[
                v(0., 0.984, 0.277),
                v(0.029, 0.932, 0.277),
                v(0., 0.88, 0.277),
                v(-0.029, 0.932, 0.277),
            ],
            -Z * 0.014,
            0x82e3fb,
        );
        // A round shield of planks with a dished centre and raised rim.
        m.local(v(0., 1.1, -0.255), Quat::from_rotation_x(-PI * 0.5), |m| {
            m.lath(
                Vec3::ZERO,
                &[
                    (0., 0.322, 0.322, HIDE),
                    (0.044, 0.363, 0.363, steel),
                    (0.078, 0.348, 0.348, 0x8e4326),
                ],
                24,
            );
            m.ring(Y * 0.078, 0.335, 0.335, 0.019, GOLD);
            for i in -2..=2 {
                let x = i as f32 * 0.116;
                let z = (0.099 - x * x).sqrt();
                m.rod(v(x, 0.079, -z), v(x, 0.079, z), 0.008, HIDE);
            }
            m.ball(Y * 0.088, v(0.128, 0.053, 0.128), steel);
            m.ring(Y * 0.089, 0.128, 0.128, 0.014, GOLD);
            for i in 0..8 {
                let (x, z) = (TAU * (i as f32 + 0.5) / 8.).sin_cos();
                m.ball(v(x * 0.28, 0.08, z * 0.28), Vec3::splat(0.018), GOLD);
            }
        });
    });
}

// Keep all precomputed part slots, including the detachable harpoon and
// moving fabric. The new garment is divided between the vacated draw slots.
fn replace(model: &mut Model, joint: &str, sew: impl FnOnce(&mut Mesh)) {
    let start = model.parts.len();
    kit(model, joint, 0, sew);
    // Only use this fitting's main batch. Other materials are additive.
    let Some(source) = model.parts[start..]
        .iter_mut()
        .find(|p| p.surface == 0 && p.swing.is_none())
    else {
        return;
    };
    let node = source.node;
    let surface = source.surface;
    let vertices = std::mem::take(&mut source.vertices);
    let triangles = std::mem::take(&mut source.indices);
    let slots: Vec<_> = model
        .parts
        .iter_mut()
        .enumerate()
        .filter(|(i, p)| {
            p.node == node
                && p.surge_root.is_none()
                && p.swing.is_none()
                && (*i < start || p.surface == surface)
                && (joint != "head" || p.surface != 3)
        })
        .map(|(_, p)| p)
        .collect();
    // Reindex each submesh, including the new slot. This keeps only the
    // vertices used by the draw and leaves no stale geometry in the bounds.
    let n = slots.len();
    let mut remap = vec![u32::MAX; vertices.len()];
    for (j, part) in slots.into_iter().enumerate() {
        part.surface = surface;
        part.vertices.clear();
        part.indices.clear();
        let boundary = |i| triangles.len() / 3 * i / n * 3;
        for &index in &triangles[boundary(j)..boundary(j + 1)] {
            let i = index as usize;
            if remap[i] == u32::MAX {
                remap[i] = part.vertices.len() as u32;
                part.vertices.push(vertices[i]);
            }
            part.indices.push(remap[i]);
        }
        for &index in &triangles[boundary(j)..boundary(j + 1)] {
            remap[index as usize] = u32::MAX;
        }
    }
}

fn refit(model: &mut Model) {
    let [coat, trim, light] = uniform(&model.id).map(linear);
    for part in &mut model.parts {
        let name = model.rig.nodes[part.node].name.as_str();
        if part.surge_root.is_some() || part.swing.is_some() {
            continue;
        }
        if name == "head" && part.surface == 3 {
            // The exporter groups a few dark hat accessories with the skin.
            // Separate the brim and net without touching the expression joints.
            let vertices = &part.vertices;
            let keep = |i: u32| {
                let p = &vertices[i as usize];
                match model.id.as_str() {
                    "roqueiro" | "apicultor" | "cartografo" => p[6] <= p[8],
                    "ninja" => p[6] <= p[7],
                    "marujo" => p[1] < 0.34 || p[6] < p[7] * 0.37,
                    "bomba" => {
                        // The dark mount for the old cheek ring is packed with
                        // the skin, but the ring itself went with the cap.
                        let mount = (0.152..0.268).contains(&p[0])
                            && (0.051..0.159).contains(&p[1])
                            && (0.224..0.254).contains(&p[2])
                            && p[6] < 0.026;
                        !mount && (p[1] < 0.305 || p[1] > 0.38 && p[2] < 0.19)
                    }
                    "cuspidor" => p[2] > -0.211 || p[1] > 0.08,
                    "medico" => p[1] < 0.245 || p[6] < p[8] * 0.7,
                    _ => true,
                }
            };
            let mut j = 0;
            for i in (0..part.indices.len()).step_by(3) {
                let tri = &part.indices[i..i + 3];
                if keep(tri[0]) || keep(tri[1]) || keep(tri[2]) {
                    part.indices.copy_within(i..i + 3, j);
                    j += 3;
                }
            }
            part.indices.truncate(j);
            continue;
        }
        // The stage costume retains the original studded wristbands under
        // its cuffs. Seat both bracelets against the forearm before sewing.
        if model.id == "roqueiro" && name.ends_with("Fore") && part.surface == 3 {
            for vertex in &mut part.vertices {
                if (-0.13..-0.07).contains(&vertex[1]) {
                    vertex[2] = 0.021 + (vertex[2] - 0.021) * 0.72;
                }
            }
        }
        let tool = name.starts_with("npc-")
            || name.ends_with("Fore")
                && matches!(model.id.as_str(), "marujo" | "ferreiro" | "ninja");
        let cloth = matches!(
            name,
            "left" | "right" | "leftFore" | "rightFore" | "tail" | "cloak" | "cape"
        ) || name.starts_with("leg");
        if !tool && !cloth {
            continue;
        }
        for p in &mut part.vertices {
            if part.surface == 3 && !tool {
                continue;
            }
            let dye = Vec3::from_slice(&p[6..]);
            if name.starts_with("npc-string") {
                light.write_to_slice(&mut p[6..]);
                continue;
            }
            let bright = dye.max_element();
            let shade = 0.53 + 0.52 * bright;
            let new = match part.surface {
                0 | 6 => light,
                3 if !matches!(model.id.as_str(), "ferreiro" | "ninja") => continue,
                7 if name.ends_with("Fore")
                    && matches!(model.id.as_str(), "medico" | "mergulhador") =>
                {
                    coat * shade
                }
                7 => linear(HIDE) * shade,
                5 if dye.x > dye.z => trim * shade,
                5 | 3 => coat * 0.48 + Vec3::splat(0.36 * bright),
                _ if name.starts_with("leg") => coat * 0.35 * shade,
                _ => coat * shade,
            };
            new.write_to_slice(&mut p[6..]);
        }
    }
}

fn plague(model: &mut Model) {
    let cloth = 0x32273e;
    let copper = 0xda9f56;
    let glass = 0x96fb82;
    replace(model, "head", |m| {
        m.local(Y * 0.332, Quat::from_rotation_z(-0.065), |m| {
            m.lath(
                Vec3::ZERO,
                &[
                    (0., 0.486, 0.38, INK),
                    (0.026, 0.498, 0.397, cloth),
                    (0.038, 0.49, 0.388, HIDE),
                    (0.052, 0.332, 0.262, INK),
                    (0.12, 0.308, 0.24, 0x854138),
                    (0.127, 0.31, 0.241, copper),
                    (0.138, 0.307, 0.239, cloth),
                    (0.225, 0.286, 0.224, cloth),
                    (0.249, 0.251, 0.206, INK),
                ],
                28,
            );
            m.ring(Y * 0.022, 0.495, 0.393, 0.009, copper);
            m.block(v(0., 0.094, 0.26), v(0.119, 0.087, 0.034), 0.014, copper);
            m.block(v(0., 0.094, 0.278), v(0.075, 0.044, 0.017), 0.007, HIDE);
        });
        // A sample vial hangs from a brass hook below the brim. The leather
        // band is high enough to clear the receiver and the surge apron.
        let stud = p(-368, 327, 243);
        m.rod(p(-334, 352, 246), stud, 0.019, copper);
        m.ball(stud, Vec3::splat(0.027), HIDE);
        m.swing(stud, v(0.191, 0., 0.234), Swing::Dangle, |m| {
            m.rod(stud, p(-398, 283, 250), 0.011, copper);
            m.rod(p(-398, 289, 250), p(-398, 259, 250), 0.022, copper);
            let vial = p(-398, 227, 250);
            m.ball(vial, p(37, 49, 37), glass);
            m.ring(vial, 0.037, 0.037, 0.007, copper);
        });
        // The beak curves down from the bridge, below the moving lids.
        let a = v(0., 0.071, 0.284);
        let b = v(0., 0.041, 0.371);
        let c = v(0., -0.019, 0.421);
        let tip = v(0., -0.091, 0.487);
        m.ball(b, Vec3::splat(0.099), IVORY);
        m.ball(c, Vec3::splat(0.059), IVORY);
        m.cone(a, b, 0.128, 0.1, 12, IVORY);
        m.cone(b, c, 0.1, 0.059, 12, IVORY);
        m.cone(c, tip, 0.059, 0.006, 12, 0xe2ba82);
        m.tube(
            &[a + Y * 0.113, b + Y * 0.096, c + Y * 0.055, tip],
            0.012,
            copper,
        );
        for s in SIDES {
            m.tube(
                &[
                    v(0.12 * s, 0.071, 0.308),
                    v(0.098 * s, 0.03, 0.391),
                    v(0.057 * s, -0.026, 0.43),
                    tip,
                ],
                0.011,
                HIDE,
            );
            for i in 0..3 {
                m.ball(
                    v(
                        s * (0.107 - i as f32 * 0.007),
                        0.064 - i as f32 * 0.018,
                        0.347 + i as f32 * 0.025,
                    ),
                    Vec3::splat(0.013),
                    INK,
                );
            }
            let x = if s < 0. { -0.15 } else { 0.156 };
            m.local(v(x, 0.192, 0.288), Quat::from_rotation_x(PI * 0.5), |m| {
                m.ring(Vec3::ZERO, 0.129, 0.128, 0.028, HIDE);
                m.ring(Y * 0.023, 0.126, 0.126, 0.015, copper);
                m.ring(Y * 0.025, 0.108, 0.108, 0.007, glass);
            });
            m.tube(
                &[
                    v(0.273 * s, 0.205, 0.283),
                    v(0.311 * s, 0.243, 0.135),
                    v(0.333 * s, 0.27, 0.038),
                    v(0.333 * s, 0.267, -0.064),
                    v(0.311 * s, 0.234, -0.11),
                    v(0.277 * s, 0.195, -0.153),
                    v(0.23 * s, 0.161, -0.185),
                    v(0.15 * s, 0.146, -0.218),
                    v(0.08 * s, 0.133, -0.232),
                    v(0., 0.129, -0.236),
                ],
                0.022,
                HIDE,
            );
        }
    });
    sleeves(model, cloth, copper);
    replace(model, "body", |m| {
        tunic(m, 0.322, cloth, 0x20182e);
        m.lath(
            Vec3::ZERO,
            &[
                (0.555, 0.358, 0.273, copper),
                (0.578, 0.356, 0.271, 0x563564),
                (0.636, 0.35, 0.265, cloth),
                (0.844, 0.328, 0.252, cloth),
                (0.921, 0.308, 0.222, INK),
            ],
            24,
        );
        m.tube(
            &[
                v(0., 1.211, 0.232),
                v(0., 0.974, 0.213),
                v(0., 0.836, 0.252),
                v(0., 0.56, 0.275),
            ],
            0.022,
            HIDE,
        );
        for i in 0..4 {
            medallion(
                m,
                v(0., 0.972 + i as f32 * 0.066, 0.244),
                0.024,
                copper,
                INK,
            );
        }
        for s in SIDES {
            m.tube(
                &[
                    v(s * 0.248, 1.342, 0.128),
                    v(s * 0.161, 1.215, 0.204),
                    v(s * 0.125, 0.931, 0.198),
                ],
                0.018,
                HIDE,
            );
            m.tube(
                &[v(s * 0.093, 0.89, 0.236), v(s * 0.142, 0.562, 0.253)],
                0.011,
                copper,
            );
            m.block(
                v(s * 0.228, 0.793, 0.199),
                v(0.108, 0.167, 0.104),
                0.021,
                HIDE,
            );
            m.block(
                v(s * 0.228, 0.828, 0.251),
                v(0.119, 0.092, 0.037),
                0.014,
                0x7c4831,
            );
            medallion(m, v(s * 0.228, 0.807, 0.281), 0.027, copper, glass);
        }
        // Shoulder cape with scalloped, alternating folded panels.
        for i in 0..16 {
            let a = i as f32 * TAU / 16.;
            let (x, z) = a.sin_cos();
            m.local(
                v(0.249 * x, 1.29, 0.169 * z),
                Quat::from_rotation_y(a) * Quat::from_rotation_x(-0.423),
                |m| {
                    m.plate(
                        &[
                            v(-0.038, 0.166, 0.),
                            v(0.038, 0.166, 0.),
                            v(0.086, -0.107, 0.),
                            v(0., -0.195, 0.),
                            v(-0.086, -0.107, 0.),
                        ],
                        -Z * 0.039,
                        if i % 2 == 0 { 0x442f51 } else { 0x523259 },
                    );
                    m.tube(
                        &[
                            v(-0.086, -0.107, 0.),
                            v(0., -0.195, 0.),
                            v(0.086, -0.107, 0.),
                        ],
                        0.008,
                        copper,
                    );
                },
            );
        }
        m.ring(Y * 1.404, 0.196, 0.155, 0.061, INK);
        medallion(m, v(0., 1.232, 0.244), 0.068, copper, INK);
        m.glow(0.34, |m| {
            m.ball(v(0., 1.232, 0.254), v(0.035, 0.051, 0.021), glass)
        });
        m.ring(Y * 0.911, 0.31, 0.22, 0.042, HIDE);
        for s in SIDES {
            // Blown glass flasks held in leather slings.
            let flask = v(s * 0.171, 1.083, -0.31);
            m.lath(
                flask,
                &[
                    (-0.174, 0.05, 0.05, HIDE),
                    (-0.14, 0.124, 0.124, copper),
                    (-0.07, 0.132, 0.132, 0x338672),
                    (0.066, 0.13, 0.13, glass),
                    (0.111, 0.068, 0.068, 0x338672),
                    (0.172, 0.051, 0.051, copper),
                    (0.199, 0.045, 0.045, HIDE),
                ],
                12,
            );
            m.ring(flask - Y * 0.057, 0.133, 0.133, 0.018, HIDE);
            m.rod(
                flask + v(0., -0.04, -0.129),
                flask + v(0., 0.108, -0.129),
                0.031,
                HIDE,
            );
            m.tube(
                &[
                    flask + Y * 0.124,
                    v(0.2 * s, 1.361, -0.217),
                    v(0.237 * s, 1.347, -0.096),
                ],
                0.029,
                INK,
            );
        }
    });
}

fn space(model: &mut Model) {
    let shell = 0xe6f4f3;
    let orange = 0xff672c;
    let blue = 0x79defa;
    replace(model, "head", |m| {
        m.local(Y * 0.163, Quat::from_rotation_x(PI * 0.5), |m| {
            m.lath(
                Vec3::ZERO,
                &[
                    (-0.383, 0.105, 0.097, shell),
                    (-0.361, 0.193, 0.187, shell),
                    (-0.315, 0.299, 0.274, shell),
                    (-0.223, 0.392, 0.37, shell),
                    (-0.106, 0.45, 0.412, shell),
                    (0.089, 0.451, 0.426, shell),
                    (0.149, 0.426, 0.407, 0x93b1c8),
                    (0.167, 0.404, 0.389, INK),
                    (0.173, 0.389, 0.367, INK),
                    (0.157, 0.356, 0.336, 0x3e5163),
                    (0.026, 0.346, 0.334, INK),
                    (-0.125, 0.341, 0.317, INK),
                ],
                32,
            );
            m.ring(Y * 0.089, 0.443, 0.421, 0.02, orange);
            m.ring(Y * 0.166, 0.362, 0.34, 0.008, blue);

            // Cushion the lower opening. Keep the back panel well behind
            // the animated face, including when the jaw is wide open.
            m.ball(v(0., -0.192, 0.), v(0.345, 0.138, 0.308), INK);
            m.ball(v(0., 0.051, 0.299), v(0.257, 0.051, 0.06), 0x293549);
        });
        for s in SIDES {
            m.rod(
                v(s * 0.413, 0.164, -0.029),
                v(s * 0.468, 0.164, -0.029),
                0.145,
                INK,
            );
            m.rod(
                v(s * 0.463, 0.164, -0.029),
                v(s * 0.498, 0.164, -0.029),
                0.122,
                orange,
            );
            m.rod(
                v(s * 0.49, 0.164, -0.029),
                v(s * 0.515, 0.164, -0.029),
                0.085,
                shell,
            );
            m.rod(
                v(s * 0.512, 0.164, -0.029),
                v(s * 0.526, 0.164, -0.029),
                0.044,
                blue,
            );
        }
        m.block(v(0., 0.549, 0.017), v(0.326, 0.11, 0.233), 0.038, INK);
        m.block(v(0., 0.561, 0.129), v(0.265, 0.074, 0.055), 0.023, shell);
        m.glow(0.35, |m| {
            m.block(v(0., 0.56, 0.157), v(0.221, 0.048, 0.02), 0.009, blue)
        });
        let socket = v(-0.496, 0.274, -0.068);
        m.ball(socket, Vec3::splat(0.029), orange);
        m.swing(socket, v(0.145, 0., 0.084), Swing::Plume, |m| {
            m.rod(socket, v(-0.543, 0.628, -0.089), 0.012, INK);
            m.ball(v(-0.543, 0.628, -0.089), Vec3::splat(0.041), orange);
        });
    });
    sleeves(model, shell, orange);
    for joint in ["legR", "legL"] {
        replace(model, joint, |m| {
            let p = v(0., 0., 0.011);
            m.lath(
                p,
                &[
                    (-0.389, 0.117, 0.117, INK),
                    (-0.356, 0.128, 0.123, shell),
                    (-0.32, 0.131, 0.128, shell),
                    (-0.298, 0.133, 0.134, orange),
                    (-0.267, 0.14, 0.138, orange),
                    (-0.203, 0.14, 0.136, shell),
                    (0.029, 0.153, 0.139, shell),
                ],
                16,
            );
            m.ball(p - Y * 0.347, Vec3::splat(0.116), INK);
            m.block(
                v(0., -0.191, 0.129),
                v(0.188, 0.125, 0.056),
                0.021,
                0x9cb1ce,
            );
            m.block(v(0., -0.164, 0.156), v(0.145, 0.025, 0.018), 0.006, shell);
        });
    }
    for joint in ["legRShin", "legLShin"] {
        replace(model, joint, |m| {
            m.lath(
                Vec3::ZERO,
                &[
                    // The dark gaiter tapers into the boot below its grey collar.
                    (-0.31, 0.073, 0.078, INK),
                    (-0.236, 0.089, 0.093, INK),
                    (-0.215, 0.117, 0.133, INK),
                    (-0.199, 0.131, 0.139, orange),
                    (-0.165, 0.139, 0.146, orange),
                    (-0.144, 0.142, 0.149, shell),
                    (-0.049, 0.139, 0.146, shell),
                    (0.019, 0.121, 0.122, shell),
                ],
                16,
            );
            m.block(
                v(0., -0.058, 0.143),
                v(0.172, 0.146, 0.054),
                0.022,
                0x4a566d,
            );
            m.block(v(0., -0.058, 0.168), v(0.14, 0.113, 0.041), 0.014, shell);
            m.block(v(0., -0.058, 0.19), v(0.092, 0.019, 0.015), 0.005, orange);
        });
    }
    for joint in ["legRFoot", "legLFoot"] {
        replace(model, joint, |m| {
            m.block(v(0., -0.142, 0.085), v(0.294, 0.06, 0.441), 0.025, INK);
            m.block(v(0., -0.082, 0.088), v(0.289, 0.128, 0.427), 0.057, shell);
            m.lath(
                Vec3::ZERO,
                &[
                    (-0.089, 0.131, 0.14, shell),
                    (0.024, 0.122, 0.128, shell),
                    (0.042, 0.123, 0.13, 0x657591),
                    (0.097, 0.108, 0.115, 0x657591),
                ],
                16,
            );
            m.block(v(0., -0.063, 0.209), v(0.295, 0.099, 0.067), 0.022, orange);
            m.block(v(0., -0.052, 0.246), v(0.134, 0.048, 0.024), 0.009, INK);
            m.block(v(0., -0.051, 0.259), v(0.087, 0.025, 0.014), 0.004, blue);
        });
    }
    replace(model, "body", |m| {
        tunic(m, 0.39, shell, 0x485069);
        m.ring(Y * 0.836, 0.375, 0.234, 0.035, 0x45516b);
        m.block(v(0., 0.827, 0.241), v(0.227, 0.104, 0.066), 0.024, orange);
        m.block(v(0., 0.827, 0.269), v(0.172, 0.067, 0.039), 0.014, INK);
        for i in -1..=1 {
            m.block(
                v(0.05 * i as f32, 0.827, 0.291),
                v(0.028, 0.029, 0.015),
                0.005,
                blue,
            );
        }
        m.ring(Y * 1.378, 0.324, 0.271, 0.046, INK);
        m.ring(Y * 1.399, 0.325, 0.274, 0.022, orange);
        m.block(v(0., 1.132, 0.214), v(0.393, 0.331, 0.107), 0.043, 0x485069);
        m.block(v(0., 1.137, 0.266), v(0.357, 0.29, 0.068), 0.023, orange);
        m.block(v(0., 1.195, 0.301), v(0.289, 0.111, 0.033), 0.015, INK);
        m.glow(0.22, |m| {
            m.tube(
                &[
                    v(-0.127, 1.19, 0.321),
                    v(-0.073, 1.19, 0.321),
                    v(-0.049, 1.165, 0.321),
                    v(-0.017, 1.23, 0.321),
                    v(0.011, 1.18, 0.321),
                    v(0.04, 1.197, 0.321),
                    v(0.128, 1.197, 0.321),
                ],
                0.009,
                blue,
            );
        });
        for i in 0..3 {
            medallion(
                m,
                v((i as f32 - 1.) * 0.098, 1.065, 0.327),
                0.034,
                INK,
                [shell, blue, GOLD][i],
            );
        }
        m.block(v(0., 1.145, -0.303), v(0.497, 0.606, 0.264), 0.067, shell);
        m.block(
            v(0., 1.148, -0.434),
            v(0.354, 0.434, 0.055),
            0.025,
            0x52607b,
        );
        for i in 0..5 {
            m.block(
                v(0., 1.026 + 0.057 * i as f32, -0.467),
                v(0.274, 0.027, 0.018),
                0.007,
                0x899eb9,
            );
        }
        for s in SIDES {
            let p = v(s * 0.258, 1.128, -0.335);
            m.lath(
                p,
                &[
                    (-0.308, 0.094, 0.094, INK),
                    (-0.24, 0.07, 0.07, orange),
                    (-0.188, 0.095, 0.095, shell),
                    (0.135, 0.096, 0.096, shell),
                    (0.196, 0.094, 0.094, orange),
                    (0.257, 0.053, 0.053, 0x52607b),
                ],
                16,
            );
            m.tube(
                &[
                    p + Y * 0.205,
                    v(0.341 * s, 1.43, -0.195),
                    v(0.336 * s, 1.375, 0.09),
                    v(0.222 * s, 1.113, 0.215),
                    v(0.16 * s, 1.105, 0.237),
                ],
                0.031,
                0x53607a,
            );
        }
    });
}

// The pharaoh's headdress has two independent striped falls, each swept
// around the cheek and folded back behind the shoulder.
fn pharaoh(model: &mut Model) {
    let lapis = 0x1354a2;
    let gold = 0xf7be38;
    let teal = 0x36efda;
    replace(model, "head", |m| {
        m.lath(
            v(0., 0., -0.058),
            &[
                (0.209, 0.356, 0.237, lapis),
                (0.346, 0.397, 0.298, lapis),
                (0.426, 0.389, 0.28, lapis),
                (0.51, 0.322, 0.243, lapis),
                (0.566, 0.199, 0.163, lapis),
                (0.583, 0.07, 0.067, lapis),
            ],
            24,
        );
        m.ring(v(0., 0.356, -0.045), 0.389, 0.293, 0.046, gold);
        for s in SIDES {
            let lobe = |i: f32| {
                let edge = (i * PI).sin();
                let x = 0.252 + 0.065 * (i * PI * 0.5).sin();
                let y = 0.414 - 0.337 * i;
                let z = 0.016 + i * 0.142;
                [
                    v(s * x, y, z),
                    v(s * (x + 0.087 + 0.119 * edge), y, z - 0.113 - 0.195 * edge),
                    v(s * (x + 0.105 + 0.127 * edge), y, z + 0.015 - 0.158 * edge),
                ]
            };
            for i in 0..16 {
                let [a, b, c] = lobe(i as f32 / 16.);
                let [d, e, f] = lobe((i + 1) as f32 / 16.);
                let cloth = if i % 2 == 0 { gold } else { lapis };
                for quad in [[a, c, f, d], [c, b, e, f], [b, a, d, e]] {
                    let [u, w, q, r] = quad;
                    if s < 0. {
                        m.quad(u, r, q, w, cloth);
                    } else {
                        m.quad(u, w, q, r, cloth);
                    }
                }
            }
            m.tube(
                &(0..=16)
                    .map(|i| lobe(i as f32 / 16.)[0])
                    .collect::<Vec<_>>(),
                0.014,
                gold,
            );
            let hook = v(s * 0.372, 0.073, 0.107);
            m.ball(hook, v(0.079, 0.026, 0.073), gold);
            let pin = hook + v(0.013 * s, -0.007, 0.049);
            m.swing(pin, v(0.21, 0., 0.228), Swing::Dangle, |m| {
                let tip = pin + v(s * 0.026, -0.061, 0.037);
                m.rod(pin, tip, 0.011, HIDE);
                m.ball(tip, v(0.034, 0.041, 0.036), teal);
                m.ring(tip, 0.034, 0.036, 0.006, gold);
            });
        }
        // Uraeus with raised hood and a scarab pectoral.
        m.tube(
            &[v(0., 0.357, 0.271), v(0., 0.43, 0.333), v(0., 0.564, 0.299)],
            0.03,
            gold,
        );
        m.ball(v(0., 0.517, 0.298), v(0.088, 0.107, 0.045), gold);
        m.ball(v(0., 0.586, 0.347), v(0.055, 0.051, 0.053), teal);
        for s in SIDES {
            m.ball(v(s * 0.033, 0.595, 0.387), Vec3::splat(0.011), INK);
        }
        medallion(m, v(0., 0.366, 0.312), 0.055, gold, teal);
        m.cone(
            v(0., -0.102, 0.192),
            v(0., -0.275, 0.233),
            0.049,
            0.071,
            8,
            lapis,
        );
        for i in 0..3 {
            let p = v(0., -0.168 - 0.043 * i as f32, 0.208 + 0.01 * i as f32);
            m.rod(p, p + v(0., -0.014, 0.003), 0.06 + 0.007 * i as f32, gold);
        }
    });
    sleeves(model, lapis, gold);
    replace(model, "body", |m| {
        tunic(m, 0.306, lapis, IVORY);
        m.lath(
            v(0., 0., -0.014),
            &[
                (0.265, 0.417, 0.412, gold),
                (0.302, 0.421, 0.417, gold),
                (0.315, 0.42, 0.413, IVORY),
                (0.345, 0.411, 0.405, IVORY),
                (0.356, 0.408, 0.402, lapis),
                (0.38, 0.405, 0.397, lapis),
                (0.39, 0.398, 0.393, IVORY),
                (0.628, 0.356, 0.351, IVORY),
                (0.91, 0.31, 0.27, IVORY),
                (0.951, 0.29, 0.259, gold),
            ],
            28,
        );
        m.plate(
            &[
                v(-0.113, 0.958, 0.272),
                v(0.114, 0.958, 0.272),
                v(0.151, 0.33, 0.432),
                v(0., 0.249, 0.454),
                v(-0.151, 0.33, 0.432),
            ],
            -Z * 0.067,
            lapis,
        );
        for s in SIDES {
            m.tube(
                &[
                    v(s * 0.099, 0.959, 0.278),
                    v(s * 0.14, 0.342, 0.44),
                    v(0., 0.254, 0.46),
                ],
                0.014,
                gold,
            );
        }
        for i in 0..5 {
            let y = 0.414 + i as f32 * 0.1;
            let z = 0.427 - i as f32 * 0.025;
            m.plate(
                &[
                    v(-0.09, y, z),
                    v(0., y - 0.038, z + 0.009),
                    v(0.09, y, z),
                    v(0., y + 0.04, z - 0.009),
                ],
                -Z * 0.014,
                if i % 2 == 0 { teal } else { gold },
            );
        }
        m.ring(Y * 0.914, 0.296, 0.257, 0.039, gold);
        medallion(m, v(0., 0.915, 0.321), 0.086, gold, teal);
        m.lath(
            Vec3::ZERO,
            &[
                (1.119, 0.279, 0.235, gold),
                (1.146, 0.297, 0.226, gold),
                (1.193, 0.316, 0.236, lapis),
                (1.219, 0.297, 0.221, gold),
                (1.269, 0.293, 0.206, teal),
                (1.284, 0.307, 0.22, gold),
                (1.34, 0.293, 0.205, lapis),
                (1.373, 0.315, 0.209, gold),
                (1.458, 0.154, 0.132, gold),
            ],
            24,
        );
        for i in 0..14 {
            let a = (i as f32 + 0.5) * TAU / 14.;
            let (x, z) = a.sin_cos();
            m.rod(
                v(0.304 * x, 1.17, 0.231 * z),
                v(0.301 * x, 1.33, 0.207 * z),
                0.009,
                gold,
            );
        }
        medallion(m, v(0., 1.196, 0.256), 0.085, gold, RED);
    });
}

fn star(m: &mut Mesh, center: Vec3, r: f32, frame: u32, fill: Option<u32>) {
    let mut path = [Vec3::ZERO; 11];
    for i in 0..10 {
        let (x, y) = (TAU * i as f32 / 10.).sin_cos();
        path[i] = center + v(x, y, 0.) * r * if i % 2 == 0 { 1. } else { 0.53 };
    }
    path[10] = path[0];
    if let Some(c) = fill {
        for edge in path.windows(2) {
            m.tri(center, edge[1], edge[0], c);
        }
    }
    m.tube(&path, r * 0.102, frame);
}

fn starlet(model: &mut Model) {
    let suit = 0xf9e7cc;
    let pink = 0xe83e77;
    let hair = 0x301731;
    let lemon = 0xffe856;
    replace(model, "head", |m| {
        // A single swept quiff, split into large rolled locks.
        m.ball(v(0., 0.32, -0.093), v(0.38, 0.214, 0.224), hair);
        m.local(v(0.057, 0.456, 0.009), Quat::from_rotation_z(0.181), |m| {
            m.ball(Vec3::ZERO, v(0.368, 0.179, 0.25), hair);
            for i in 0..4 {
                let x = 0.21 - 0.108 * i as f32;
                m.ball(
                    v(x, 0.072, 0.103),
                    v(0.132, 0.146, 0.207),
                    if i % 2 == 0 { 0x4d2144 } else { 0x3e193c },
                );
                m.tube(
                    &[
                        v(x, 0.026, 0.299),
                        v(x, 0.099, 0.308),
                        v(x, 0.176, 0.235),
                        v(x, 0.209, 0.135),
                    ],
                    0.012,
                    0x783663,
                );
            }
        });
        for s in SIDES {
            m.ball(v(s * 0.305, 0.212, 0.118), v(0.055, 0.208, 0.073), hair);
            let p = v(s * 0.158, 0.19, 0.311);
            m.local(p, Quat::from_rotation_z(-s * 0.17), |m| {
                star(m, Vec3::ZERO, 0.162, lemon, None);
                star(m, Z * 0.01, 0.136, pink, None);
            });
            m.tube(
                &[
                    v(0.284 * s, 0.224, 0.321),
                    v(0.35 * s, 0.245, 0.197),
                    v(0.378 * s, 0.259, 0.052),
                    v(0.369 * s, 0.251, -0.037),
                    v(0.355 * s, 0.215, -0.083),
                ],
                0.015,
                pink,
            );
        }
        m.rod(
            v(-0.081, 0.204, 0.309),
            v(0.078, 0.204, 0.309),
            0.018,
            lemon,
        );
    });
    sleeves(model, suit, pink);
    for joint in ["legRShin", "legLShin"] {
        replace(model, joint, |m| {
            m.lath(
                Vec3::ZERO,
                &[
                    (-0.312, 0.166, 0.175, pink),
                    (-0.287, 0.174, 0.181, lemon),
                    (-0.264, 0.169, 0.176, suit),
                    (-0.053, 0.118, 0.126, suit),
                    (0.005, 0.111, 0.118, suit),
                ],
                16,
            );
        });
    }
    replace(model, "body", |m| {
        tunic(m, 0.304, suit, suit);
        m.plate(
            &[
                v(-0.194, 1.391, 0.197),
                v(0.194, 1.391, 0.197),
                v(0., 0.979, 0.241),
            ],
            -Z * 0.06,
            hair,
        );
        for s in SIDES {
            m.plate(
                &[
                    v(s * 0.038, 1.111, 0.249),
                    v(s * 0.204, 1.471, 0.16),
                    v(s * 0.337, 1.502, 0.12),
                    v(s * 0.246, 1.241, 0.183),
                ],
                -Z * 0.05,
                pink,
            );
            m.tube(
                &[
                    v(s * 0.278, 1.412, 0.153),
                    v(s * 0.186, 1.29, 0.194),
                    v(s * 0.001, 1.03, 0.243),
                ],
                0.018,
                lemon,
            );
            for i in 0..3 {
                let p = v(
                    s * (0.171 + 0.041 * i as f32),
                    1.264 + i as f32 * 0.072,
                    0.207 - 0.017 * i as f32,
                );
                m.cone(p, p + Z * 0.028, 0.026, 0.011, 5, IVORY);
            }
        }
        m.ring(Y * 0.91, 0.306, 0.215, 0.043, pink);
        star(m, v(0., 0.913, 0.263), 0.103, lemon, Some(pink));
        m.local(v(0., 1.16, -0.241), Quat::from_rotation_y(PI), |m| {
            star(m, Vec3::ZERO, 0.21, pink, Some(lemon));
            star(m, Z * 0.008, 0.11, pink, Some(hair));
        });
    });
    for (side, s) in [("left", -1.), ("right", 1.)] {
        kit(model, side, 0, |m| {
            m.ball(v(s * 0.033, 0.045, 0.), v(0.214, 0.083, 0.168), pink);
            for i in 0..10 {
                let (x, z) = (i as f32 * TAU / 10.).sin_cos();
                if s * x < 0.8 {
                    let base = v(0.18 * x, 0.031, 0.157 * z);
                    m.cone(
                        base,
                        base + v(0.021 * x, -0.144, 0.019 * z),
                        0.016,
                        0.021,
                        7,
                        lemon,
                    );
                }
            }
            m.swing(
                v(0.235 * s, 0.062, 0.),
                v(0.098, 0.023, 0.083),
                Swing::Dangle,
                |m| {
                    for i in -1..=1 {
                        let base = v(
                            (if i == 0 { 0.241 } else { 0.233 }) * s,
                            0.065,
                            0.051 * i as f32,
                        );
                        m.cone(
                            base,
                            base + v(s * 0.129, -0.176, 0.),
                            0.018,
                            0.021,
                            7,
                            lemon,
                        );
                        m.ball(base + v(s * 0.129, -0.172, 0.), Vec3::splat(0.023), pink);
                    }
                },
            );
        });
    }
}

fn fire(model: &mut Model) {
    let red = 0xb42027;
    let reflective = 0xffe059;
    let charcoal = 0x282738;
    replace(model, "head", |m| {
        // The brim extends to the nape and turns up over the brows.
        m.local(v(0., 0.338, -0.077), Quat::from_rotation_x(-0.135), |m| {
            m.lath(
                Vec3::ZERO,
                &[
                    (-0.027, 0.379, 0.419, INK),
                    (-0.011, 0.475, 0.46, INK),
                    (0.003, 0.488, 0.474, red),
                    (0.026, 0.475, 0.465, red),
                    (0.038, 0.39, 0.352, red),
                    (0.093, 0.367, 0.317, red),
                    (0.188, 0.346, 0.294, red),
                    (0.252, 0.285, 0.264, red),
                    (0.292, 0.185, 0.181, red),
                    (0.308, 0.081, 0.083, red),
                ],
                26,
            );
            m.ring(Y * 0.067, 0.375, 0.326, 0.023, reflective);
            for i in -1..=1 {
                let x = i as f32 * 0.129;
                m.tube(
                    &[
                        v(x, 0.063, -0.31),
                        v(x, 0.221, -0.252),
                        v(x, 0.307, -0.093),
                        v(x, 0.307, 0.095),
                        v(x, 0.229, 0.239),
                        v(x, 0.081, 0.315),
                    ],
                    0.028,
                    0xdb3833,
                );
            }
        });
        m.plate(
            &[
                v(-0.132, 0.542, 0.34),
                v(0., 0.614, 0.34),
                v(0.132, 0.542, 0.34),
                v(0.106, 0.411, 0.34),
                v(0., 0.362, 0.34),
                v(-0.106, 0.411, 0.34),
            ],
            -Z * 0.114,
            reflective,
        );
        m.plate(
            &[
                v(-0.097, 0.525, 0.352),
                v(0., 0.584, 0.352),
                v(0.097, 0.525, 0.352),
                v(0.077, 0.434, 0.352),
                v(0., 0.393, 0.352),
                v(-0.077, 0.434, 0.352),
            ],
            -Z * 0.014,
            red,
        );
        m.tube(
            &[
                v(-0.047, 0.502, 0.366),
                v(-0.009, 0.541, 0.366),
                v(0.044, 0.499, 0.366),
                v(-0.044, 0.435, 0.366),
                v(0.053, 0.435, 0.366),
            ],
            0.017,
            IVORY,
        );
        for s in SIDES {
            // The side guards sit behind the ears and below the brim.
            m.block(
                v(s * 0.317, 0.185, -0.185),
                v(0.126, 0.281, 0.157),
                0.04,
                charcoal,
            );
            m.rod(
                v(s * 0.401, 0.278, 0.055),
                v(s * 0.401, 0.278, 0.291),
                0.076,
                INK,
            );
            m.rod(
                v(s * 0.401, 0.278, 0.244),
                v(s * 0.401, 0.278, 0.291),
                0.08,
                reflective,
            );
            m.glow(0.28, |m| {
                m.rod(
                    v(s * 0.401, 0.278, 0.29),
                    v(s * 0.401, 0.278, 0.31),
                    0.058,
                    IVORY,
                )
            });
        }
        // Sew the cape under the lip. A transverse hinge keeps the entire
        // top hem fixed even when the lower reflective band swings out.
        m.block(p(0, 282, -394), p(321, 46, 85), 0.011, red);
        m.block(p(0, 258, -424), p(117, 31, 39), 0.008, charcoal);
        m.swing(p(0, 247, -435), v(0.19, 0., 0.), Swing::Dangle, |m| {
            m.plate(
                &[
                    p(-146, 251, -441),
                    p(146, 251, -441),
                    p(151, 186, -452),
                    p(127, 163, -455),
                    p(-127, 163, -455),
                    p(-151, 186, -452),
                ],
                Z * 0.019,
                charcoal,
            );
            m.rod(p(-142, 205, -454), p(142, 205, -454), 0.014, reflective);
            m.rod(p(-127, 176, -461), p(127, 176, -461), 0.006, IVORY);
        });
    });
    sleeves(model, red, reflective);
    replace(model, "body", |m| {
        tunic(m, 0.371, red, charcoal);
        m.lath(
            Vec3::ZERO,
            &[
                (0.75, 0.379, 0.242, reflective),
                (0.787, 0.381, 0.243, IVORY),
                (0.824, 0.378, 0.239, reflective),
            ],
            22,
        );
        m.lath(
            Vec3::ZERO,
            &[
                (1.24, 0.38, 0.227, reflective),
                (1.277, 0.378, 0.226, IVORY),
                (1.31, 0.375, 0.22, reflective),
            ],
            22,
        );
        m.ring(Y * 1.386, 0.257, 0.178, 0.067, charcoal);
        m.ring(Y * 0.91, 0.342, 0.213, 0.039, charcoal);
        m.block(v(0., 1.094, 0.217), v(0.108, 0.591, 0.047), 0.017, red);
        for i in 0..4 {
            let p = v(0., 0.93 + i as f32 * 0.116, 0.253);
            m.block(p, v(0.141, 0.039, 0.034), 0.011, INK);
            m.block(
                p + X * 0.046 + Z * 0.016,
                v(0.051, 0.043, 0.021),
                0.009,
                GOLD,
            );
        }
        // Compressed-air cylinder with end plugs, retaining bands and hose.
        m.block(v(0., 1.132, -0.22), v(0.471, 0.562, 0.145), 0.039, charcoal);
        m.lath(
            v(0., 0., -0.348),
            &[
                (0.756, 0.056, 0.056, INK),
                (0.826, 0.061, 0.061, GOLD),
                (0.863, 0.118, 0.118, reflective),
                (0.906, 0.142, 0.142, reflective),
                (0.964, 0.144, 0.144, INK),
                (0.999, 0.144, 0.144, reflective),
                (1.241, 0.144, 0.144, reflective),
                (1.285, 0.144, 0.144, INK),
                (1.329, 0.142, 0.142, reflective),
                (1.397, 0.108, 0.108, reflective),
                (1.415, 0.04, 0.04, INK),
            ],
            16,
        );
        for s in SIDES {
            m.tube(
                &[
                    v(0.17 * s, 0.893, -0.237),
                    v(0.268 * s, 1.332, -0.184),
                    v(0.222 * s, 1.417, 0.068),
                    v(0.168 * s, 1.241, 0.214),
                    v(0.224 * s, 0.903, 0.168),
                ],
                0.027,
                INK,
            );
        }
        m.tube(
            &[
                v(0., 0.78, -0.348),
                v(0.172, 0.73, -0.306),
                v(0.244, 0.866, -0.134),
                v(0.251, 1.215, 0.06),
                v(0.186, 1.284, 0.196),
            ],
            0.019,
            0x604334,
        );
    });
}

// The sole follows the existing ankle and the bottom of its original tread.
// The boot, knee and breeches occupy separate slots so the ankle still rolls.
fn boots(model: &mut Model) {
    let [coat, trim, _] = uniform(&model.id);
    let big = model.id == "ferreiro";
    let r = if big { 0.173 } else { 0.116 };
    let long_coat = matches!(model.id.as_str(), "cartografo" | "cuspidor");
    let (pants, leather, edge) = match model.id.as_str() {
        "marujo" => (0x36475d, HIDE, GOLD),
        "cuspidor" => (INK, HIDE, trim),
        "geada" => (IVORY, 0x76442f, GOLD),
        "roqueiro" => (coat, coat, trim),
        "bomba" => (0x252738, INK, trim),
        "apicultor" => (INK, 0x312436, trim),
        "maquinista" => (0x412437, INK, 0x743446),
        "ferreiro" => (0x442831, HIDE, trim),
        "arqueiro" => (0x483332, 0x552c23, 0xf9d6ac),
        "cartografo" => (0x58403c, 0x48261f, 0xb6834c),
        _ => (coat, INK, trim),
    };
    for (sign, hip, knee, ankle) in [
        (1., "legR", "legRShin", "legRFoot"),
        (-1., "legL", "legLShin", "legLFoot"),
    ] {
        replace(model, hip, |m| {
            m.cone(
                v(0., 0.013, 0.),
                v(sign * 0.014, -0.349, 0.015),
                if long_coat { r * 0.926 } else { r * 1.11 },
                r * 0.91,
                16,
                pants,
            );
            m.ball(v(sign * 0.014, -0.345, 0.015), Vec3::splat(r * 0.91), pants);
        });
        replace(model, knee, |m| {
            m.lath(
                v(0., 0., 0.01),
                &[
                    (-0.313, r * 0.637, r * 0.66, leather),
                    (-0.159, r * 0.97, r, leather),
                    (-0.127, r * 1.056, r * 1.079, edge),
                    (-0.087, r * 1.09, r * 1.103, edge),
                    (-0.082, r * 1.041, r * 1.053, pants),
                    (0.003, r * 0.893, r * 0.895, pants),
                ],
                14,
            );
            if leather == HIDE {
                for i in 0..2 {
                    let h = -0.226 + 0.048 * i as f32;
                    m.tube(
                        &[
                            v(sign * r * 0.8, h, -0.019),
                            v(0., h + 0.036, r * 0.93),
                            v(-sign * r * 0.8, h, -0.019),
                        ],
                        0.013,
                        0x915034,
                    );
                }
            } else {
                m.block(
                    v(0., -0.109, r * 1.09),
                    v(r * 0.863, 0.046, 0.034),
                    0.009,
                    leather,
                );
            }
        });
        replace(model, ankle, |m| {
            m.lath(
                Z * 0.082,
                &[
                    (-0.172, r * 1.09, 0.184, INK),
                    (-0.153, r * 1.284, 0.212, INK),
                    (-0.124, r * 1.29, 0.213, INK),
                    (-0.114, r * 1.22, 0.207, leather),
                    (-0.069, r * 1.23, 0.205, leather),
                    (-0.031, r * 1.12, 0.182, leather),
                    (-0.013, r * 0.67, 0.133, leather),
                ],
                20,
            );
            m.ball(v(0., -0.008, 0.019), v(r * 1.034, 0.076, 0.118), leather);
            m.ring(v(0., 0.021, 0.011), r * 0.93, 0.103, 0.016, edge);
        });
    }
}

// Layered lacquer armour. The cords and studs ride on the moving plates.
fn samurai(model: &mut Model) {
    let indigo = 0x182438;
    let vermilion = 0xe84625;
    let gilt = 0xffcc46;
    replace(model, "head", |m| {
        let center = p(0, 0, -26);
        m.lath(
            center,
            &[
                (0.296, 0.385, 0.317, INK),
                (0.335, 0.381, 0.317, indigo),
                (0.355, 0.383, 0.316, gilt),
                (0.379, 0.378, 0.309, indigo),
                (0.453, 0.349, 0.275, indigo),
                (0.529, 0.275, 0.219, indigo),
                (0.566, 0.16, 0.136, indigo),
                (0.583, 0.075, 0.07, gilt),
            ],
            20,
        );
        for i in 0..12 {
            let (x, z) = (i as f32 * TAU / 12.).sin_cos();
            m.tube(
                &[
                    v(x * 0.372, 0.369, z * 0.307),
                    v(x * 0.342, 0.455, z * 0.271),
                    v(x * 0.273, 0.528, z * 0.217),
                    v(x * 0.158, 0.566, z * 0.135),
                    Y * 0.58,
                ]
                .map(|q| q - Z * 0.026),
                0.011,
                0x3d435e,
            );
        }
        m.lath(
            p(0, 0, 111),
            &[
                (0.312, 0.397, 0.271, INK),
                (0.324, 0.412, 0.281, gilt),
                (0.333, 0.405, 0.277, vermilion),
                (0.364, 0.302, 0.189, vermilion),
            ],
            24,
        );
        for s in SIDES {
            for row in 0..4 {
                let y = 0.291 - row as f32 * 0.089;
                let x = s * (0.353 + row as f32 * 0.032);
                m.local(v(x, y, -0.067), Quat::from_rotation_z(s * 0.263), |m| {
                    m.block(Vec3::ZERO, p(101, 143, 404), 0.025, indigo);
                    m.block(p(0, -48, 3), p(113, 33, 407), 0.009, vermilion);
                    m.rod(p(0, -65, 129), p(0, -65, -247), 0.009, gilt);
                    m.ball(p(0, 13, 202), Vec3::splat(0.019), gilt);
                });
            }
            m.plate(
                &[
                    v(0.217 * s, 0.36, 0.269),
                    v(0.37 * s, 0.489, 0.269),
                    v(0.398 * s, 0.46, 0.269),
                    v(0.365 * s, 0.306, 0.269),
                    v(0.264 * s, 0.283, 0.269),
                ],
                -Z * 0.11,
                indigo,
            );
            // A crescent, built as a narrowing ribbon, frames the beetle.
            let mut q = p(0, 412, 379);
            for i in 1..=10 {
                let a = i as f32 / 10.;
                let next = v(
                    0.338 * s * (a * 1.66).sin(),
                    0.412 + 0.347 * a * a,
                    0.379 - 0.121 * a * a,
                );
                m.cone(q, next, 0.058 * (1.1 - a), 0.058 * (1.008 - a), 9, gilt);
                q = next;
            }
            m.ball(
                v(0.048 * s, 0.396, 0.394),
                v(0.042, 0.074, 0.017),
                vermilion,
            );
        }
        medallion(m, p(0, 425, 401), 0.099, gilt, indigo);
        m.ball(p(0, 436, 422), p(30, 64, 17), gilt);
        for s in SIDES {
            m.block(v(0.036 * s, 0.45, 0.431), p(48, 17, 14), 0.004, vermilion);
            m.block(v(0.032 * s, 0.415, 0.431), p(44, 17, 14), 0.004, vermilion);
        }
    });
    sleeves(model, indigo, gilt);
    for (s, joint) in [(1., "right"), (-1., "left")] {
        kit(model, joint, 0, |m| {
            for i in 0..3 {
                m.local(
                    v(s * (0.119 + i as f32 * 0.033), 0.054 - i as f32 * 0.078, 0.),
                    Quat::from_rotation_z(s * 0.29),
                    |m| {
                        m.block(Vec3::ZERO, p(81, 99, 345), 0.018, indigo);
                        m.block(p(0, -36, 2), p(87, 24, 353), 0.008, vermilion);
                        for j in -1..=1 {
                            m.ball(v(s * 0.042, 0., 0.097 * j as f32), Vec3::splat(0.015), gilt);
                        }
                    },
                );
            }
        });
    }
    replace(model, "body", |m| {
        tunic(m, 0.348, indigo, 0x31172c);
        for i in 0..5 {
            let y = 0.918 + i as f32 * 0.09;
            let r = 0.348 + 0.008 * i as f32;
            m.lath(
                Y * y,
                &[
                    (-0.031, r, 0.258, vermilion),
                    (-0.011, r, 0.258, vermilion),
                    (-0.007, r, 0.257, indigo),
                    (0.077, r - 0.012, 0.242, indigo),
                ],
                16,
            );
            for s in SIDES {
                for side in SIDES {
                    for j in 0..2 {
                        m.ball(
                            v(s * (0.115 + 0.041 * j as f32), y + 0.027, 0.23 * side),
                            v(0.012, 0.026, 0.016),
                            gilt,
                        );
                    }
                }
            }
        }
        m.ring(Y * 0.865, 0.326, 0.231, 0.048, vermilion);
        m.tube(
            &[
                p(-111, 865, 253),
                p(-154, 727, 286),
                p(-63, 771, 289),
                p(0, 855, 285),
                p(134, 799, 274),
            ],
            0.023,
            vermilion,
        );
        medallion(m, p(0, 861, 278), 0.069, gilt, vermilion);
        for i in 0..10 {
            let a = i as f32 * TAU / 10.;
            m.local(
                Y * 0.84,
                Quat::from_rotation_y(a) * Quat::from_rotation_x(-0.28),
                |m| {
                    // Hang from the waist, clear of the knees.
                    m.block(p(0, -198, 240), p(184, 279, 53), 0.019, indigo);
                    for j in 0..3 {
                        m.block(p(0, -302 + j * 89, 268), p(165, 24, 11), 0.003, vermilion);
                    }
                },
            );
        }
        // The flexible pair opens behind the deployed hive. Spread the
        // sockets to separate the tips in the strongest sideways gust.
        for s in SIDES {
            let hub = v(0.209 * s, 1.314, -0.583);
            m.rod(v(s * 0.246, 1.314, -0.126), hub, 0.021, indigo);
            m.ball(hub, Vec3::splat(0.047), gilt);
            m.local(hub, Quat::from_rotation_z(-s * 0.302), |m| {
                m.swing(Vec3::ZERO, v(0.096, 0.06, 0.078), Swing::Dangle, |m| {
                    m.ball(-Y * 0.174, p(94, 218, 42), 0x86c1ba);
                    m.ball(p(0, -173, -27), p(43, 184, 31), 0x487182);
                    m.tube(
                        &[p(0, -371, -30), p(77, -156, -32), p(0, 9, -1)],
                        0.011,
                        gilt,
                    );
                });
            });
        }
    });
}

fn clock(m: &mut Mesh, r: f32) {
    medallion(m, Vec3::ZERO, r, GOLD, 0x263346);
    for i in 0..12 {
        let (x, y) = (i as f32 * TAU / 12.).sin_cos();
        let d = v(x, y, 0.) * r;
        m.rod(d * 0.54 + Z * 0.012, d * 0.693 + Z * 0.012, r * 0.04, IVORY);
    }
    m.tube(
        &[
            v(-0.44, 0.281, 0.) * r + Z * 0.018,
            Z * 0.019,
            v(0.251, 0.412, 0.) * r + Z * 0.018,
        ],
        r * 0.061,
        GOLD,
    );
    m.ball(Z * 0.024, Vec3::splat(0.011), RED);
}

fn baron(model: &mut Model) {
    let plum = 0x491d33;
    let gold = 0xf3b64b;
    let mint = 0x67ebc0;
    let liner = 0x8e3146;
    // An escapement unfolds around the watch, following the tilt of the hat.
    let crown = p(0, 345, -32);
    let tilt = Quat::from_rotation_z(-0.11);
    let watch = p(-15, 115, 284);
    surge_crest(model, crown + tilt * watch, |m| {
        m.local(crown + tilt * watch, tilt, |m| {
            m.local(Vec3::ZERO, Quat::from_rotation_x(PI * 0.5), |m| {
                m.ring(Vec3::ZERO, 0.112, 0.112, 0.013, gold);
                m.glow(0.44, |m| m.ring(Y * 0.014, 0.104, 0.104, 0.006, mint));
            });
            for i in 0..12 {
                m.local(
                    Vec3::ZERO,
                    Quat::from_rotation_z(i as f32 * TAU / 12.),
                    |m| {
                        m.block(p(0, 126, 0), p(32, 32, 27), 0.005, gold);
                    },
                );
            }
            for side in SIDES {
                for i in 0..3 {
                    let y = i as f32 * 0.039;
                    let start = v(side * 0.11, y - 0.029, -0.007);
                    let end = v(side * (0.204 + y * 0.61), y * 1.36 - 0.015, -0.068);
                    m.cone(start, end, 0.021, 0.012, 8, gold);
                    m.glow(0.31, |m| {
                        m.rod(start + Z * 0.021, end + Z * 0.012, 0.006, mint)
                    });
                }
            }
        });
    });
    replace(model, "head", |m| {
        m.local(crown, tilt, |m| {
            m.lath(
                Vec3::ZERO,
                &[
                    (-0.026, 0.412, 0.333, INK),
                    (-0.014, 0.44, 0.346, INK),
                    (0.003, 0.45, 0.35, gold),
                    (0.017, 0.443, 0.346, INK),
                    (0.03, 0.342, 0.274, INK),
                    (0.063, 0.329, 0.262, plum),
                    (0.138, 0.32, 0.257, liner),
                    (0.151, 0.32, 0.258, gold),
                    (0.163, 0.317, 0.258, 0x28192c),
                    (0.333, 0.346, 0.274, 0x28192c),
                    (0.377, 0.363, 0.289, INK),
                    (0.392, 0.361, 0.288, gold),
                    (0.415, 0.348, 0.28, 0x28192c),
                ],
                24,
            );
            m.ring(Y * 0.399, 0.344, 0.272, 0.009, gold);
            m.local(watch, Quat::IDENTITY, |m| clock(m, 0.103));
            for i in 0..4 {
                let a = i as f32 * 0.243;
                m.rod(
                    v(0.332 * a.sin(), 0.062, 0.266 * a.cos()),
                    v(0.327 * a.sin(), 0.123, 0.26 * a.cos()),
                    0.009,
                    gold,
                );
            }
            let clip = p(285, 128, 197);
            m.ball(clip, p(47, 51, 37), gold);
            m.swing(clip, v(0.118, 0., 0.131), Swing::Plume, |m| {
                for i in 0..3 {
                    m.local(clip, Quat::from_rotation_z(-1.02 + i as f32 * 0.368), |m| {
                        m.ball(
                            Y * 0.17,
                            v(0.032, 0.126, 0.024),
                            [0x23816c, mint, 0x317983][i],
                        );
                        m.rod(Vec3::ZERO, Y * 0.273, 0.008, gold);
                    });
                }
            });
        });
        m.local(p(154, 191, 286), Quat::from_rotation_x(PI * 0.5), |m| {
            m.ring(Vec3::ZERO, 0.125, 0.125, 0.013, gold);
            m.ring(Y * 0.005, 0.107, 0.107, 0.005, mint);
        });
        m.tube(
            &[
                p(262, 133, 289),
                p(316, 14, 236),
                p(309, -65, 136),
                p(334, 74, 39),
            ],
            0.009,
            gold,
        );
        for s in SIDES {
            m.local(
                v(s * 0.293, 0.202, 0.029),
                Quat::from_rotation_z(s * 0.146),
                |m| {
                    m.ball(Vec3::ZERO, v(0.057, 0.193, 0.104), 0x34203a);
                },
            );
            m.ball(
                v(s * 0.116, -0.011, 0.264),
                v(0.131, 0.056, 0.067),
                0xead3aa,
            );
            m.cone(
                v(s * 0.16, -0.023, 0.257),
                v(s * 0.298, 0.048, 0.214),
                0.046,
                0.003,
                11,
                IVORY,
            );
        }
        m.ball(p(0, 3, 305), p(71, 51, 47), 0xf5dec1);
    });
    sleeves(model, plum, gold);
    replace(model, "body", |m| {
        tunic(m, 0.342, plum, 0x28192c);
        m.plate(
            &[
                p(-176, 1387, 219),
                p(178, 1387, 219),
                p(92, 968, 233),
                p(0, 895, 244),
                p(-104, 968, 233),
            ],
            -Z * 0.054,
            0xce7642,
        );
        for s in SIDES {
            m.plate(
                &[
                    v(0.25 * s, 1.365, 0.18),
                    v(0.142 * s, 1.397, 0.218),
                    v(0., 1.028, 0.257),
                    v(0.235 * s, 1.264, 0.197),
                ],
                -Z * 0.065,
                liner,
            );
            m.tube(
                &[
                    v(0.205 * s, 1.39, 0.212),
                    v(0.088 * s, 1.203, 0.245),
                    v(0., 1.029, 0.258),
                ],
                0.012,
                gold,
            );
            m.cone(
                p(0, 1309, 267),
                v(s * 0.125, 1.306, 0.277),
                0.039,
                0.079,
                7,
                0x178177,
            );
            m.plate(
                &[
                    v(s * 0.111, 0.889, -0.176),
                    v(s * 0.241, 0.941, -0.123),
                    v(s * 0.316, 0.525, -0.191),
                    v(s * 0.216, 0.399, -0.25),
                    v(s * 0.044, 0.614, -0.269),
                ],
                Z * 0.061,
                plum,
            );
            m.tube(
                &[
                    v(s * 0.31, 0.533, -0.196),
                    v(s * 0.214, 0.421, -0.248),
                    v(s * 0.063, 0.602, -0.267),
                ],
                0.012,
                gold,
            );
        }
        m.ball(p(0, 1312, 284), p(51, 55, 46), mint);
        for i in 0..3 {
            medallion(m, v(0., 1.077 + 0.073 * i as f32, 0.261), 0.022, gold, plum);
        }
        for i in 0..12 {
            let t = i as f32 / 11.;
            m.ball(
                v(
                    -0.176 + 0.387 * t,
                    0.981 - 0.091 * (PI * t).sin(),
                    0.169 + 0.071 * (PI * t).sin(),
                ),
                Vec3::splat(0.019),
                gold,
            );
        }
        m.block(p(0, 1139, -218), p(309, 373, 78), 0.039, HIDE);
        m.local(p(0, 1139, -297), Quat::from_rotation_y(PI), |m| {
            clock(m, 0.162);
            m.rod(p(0, -164, 0), p(0, -267, 0), 0.012, gold);
            medallion(m, p(0, -269, 13), 0.059, gold, mint);
        });
    });
}

fn gladiator(model: &mut Model) {
    let bronze = 0xd68c3b;
    let red = 0xad1d32;
    let dark = 0x702728;
    replace(model, "head", |m| {
        m.lath(
            p(0, 0, -42),
            &[
                (0.292, 0.364, 0.286, INK),
                (0.343, 0.372, 0.302, bronze),
                (0.372, 0.395, 0.336, GOLD),
                (0.392, 0.388, 0.328, 0xa65325),
                (0.46, 0.344, 0.282, bronze),
                (0.54, 0.224, 0.198, bronze),
                (0.589, 0.114, 0.118, bronze),
            ],
            22,
        );
        m.ring(p(0, 343, -42), 0.362, 0.297, 0.027, HIDE);
        for s in SIDES {
            m.plate(
                &[
                    v(0.251 * s, 0.39, 0.212),
                    v(0.39 * s, 0.367, 0.128),
                    v(0.42 * s, 0.041, 0.15),
                    v(0.306 * s, -0.099, 0.224),
                    v(0.251 * s, -0.009, 0.245),
                ],
                -Z * 0.064,
                bronze,
            );
            m.tube(
                &[
                    v(0.251 * s, 0.333, 0.216),
                    v(0.266 * s, -0.009, 0.244),
                    v(0.306 * s, -0.099, 0.224),
                    v(0.407 * s, 0.044, 0.157),
                ],
                0.014,
                GOLD,
            );
            medallion(m, v(0.341 * s, 0.123, 0.205), 0.046, GOLD, red);
        }
        // The fan is curved around the temples. Its individual brush bundles
        // open out at their tips, leaving a narrow groove along each parting.
        m.block(p(0, 571, -35), p(192, 87, 173), 0.023, HIDE);
        for i in -9..=9 {
            let a = i as f32 * 0.124;
            m.local(p(0, 383, -22), Quat::from_rotation_z(a), |m| {
                m.block(Y * 0.213, p(47, 82, 117), 0.008, GOLD);
                m.block(Y * 0.252, p(49, 29, 128), 0.006, INK);
                m.cone(
                    Y * 0.253,
                    Y * 0.443,
                    0.04,
                    0.056,
                    7,
                    if i % 3 == 0 { 0x8a162f } else { red },
                );
                m.rod(p(0, 288, 33), p(0, 429, 43), 0.01, 0xe9473a);
            });
        }
        medallion(m, p(0, 406, 292), 0.081, GOLD, red);
        m.ball(p(0, 413, 305), p(32, 53, 18), 0xffb543);
    });
    sleeves(model, dark, bronze);
    for (s, joint) in [(1., "right"), (-1., "left")] {
        kit(model, joint, 0, |m| {
            m.lath(
                Vec3::ZERO,
                &[
                    (-0.157, 0.229, 0.231, INK),
                    (-0.133, 0.252, 0.257, GOLD),
                    (-0.102, 0.254, 0.259, bronze),
                    (-0.039, 0.263, 0.268, bronze),
                    (-0.027, 0.272, 0.271, GOLD),
                    (-0.012, 0.266, 0.267, bronze),
                    (0.075, 0.248, 0.254, bronze),
                    (0.151, 0.195, 0.204, bronze),
                    (0.189, 0.136, 0.133, bronze),
                    (0.201, 0.046, 0.045, GOLD),
                ],
                14,
            );
            medallion(m, v(0.074 * s, 0.014, 0.256), 0.069, GOLD, dark);
            for z in [-0.105, 0., 0.105] {
                let p = v(0.173 * s, 0.121, z);
                m.cone(p, p + v(0.08 * s, 0.101, z * 0.328), 0.044, 0.002, 7, GOLD);
            }
        });
    }
    replace(model, "body", |m| {
        // Broad hammered breastplate, fitted to the blacksmith's longer arms.
        m.lath(
            Vec3::ZERO,
            &[
                (0.623, 0.36, 0.191, HIDE),
                (0.749, 0.507, 0.298, HIDE),
                (0.887, 0.505, 0.299, dark),
                (0.944, 0.484, 0.277, bronze),
                (1.074, 0.528, 0.31, bronze),
                (1.287, 0.544, 0.33, bronze),
                (1.362, 0.527, 0.327, bronze),
                (1.415, 0.447, 0.26, bronze),
                (1.487, 0.164, 0.152, INK),
                (1.59, 0.117, 0.125, INK),
            ],
            24,
        );
        m.ring(Y * 1.418, 0.321, 0.222, 0.064, red);
        m.ring(Y * 1.392, 0.411, 0.273, 0.047, dark);
        m.ring(Y * 0.891, 0.493, 0.3, 0.051, HIDE);
        for s in SIDES {
            m.ball(v(s * 0.201, 1.258, 0.264), v(0.21, 0.155, 0.117), bronze);
            for i in 0..2 {
                m.ball(
                    v(s * 0.117, 1.134 - 0.111 * i as f32, 0.278),
                    v(0.183, 0.087, 0.071),
                    bronze,
                );
            }
            m.tube(
                &[
                    v(s * 0.398, 1.319, -0.14),
                    v(s * 0.297, 1.391, -0.213),
                    v(0., 1.333, -0.316),
                ],
                0.044,
                HIDE,
            );
            m.tube(
                &[
                    v(s * 0.363, 1.361, 0.213),
                    v(s * 0.267, 1.231, 0.369),
                    v(0., 1.113, 0.381),
                ],
                0.018,
                GOLD,
            );
        }
        for i in 0..16 {
            let a = i as f32 * TAU / 16.;
            let (x, z) = a.sin_cos();
            m.local(
                v(0.521 * x, 0.873, if i == 0 { 0.364 } else { 0.354 * z }),
                Quat::from_rotation_y(a)
                    * Quat::from_rotation_x(if i == 0 { -0.482 } else { -0.181 }),
                |m| {
                    let strip = |m: &mut Mesh| {
                        m.plate(
                            &[
                                p(-73, 0, 22),
                                p(73, 0, 22),
                                p(68, -181, 51),
                                p(0, -199, 54),
                                p(-68, -181, 51),
                            ],
                            -Z * 0.031,
                            if i % 2 == 0 { dark } else { red },
                        );
                        m.rod(p(-48, -165, 63), p(48, -165, 63), 0.017, bronze);
                        m.ball(p(0, -112, 59), Vec3::splat(0.025), GOLD);
                    };
                    if i == 0 {
                        m.swing(Vec3::ZERO, v(0.339, 0., 0.041), Swing::Cloth, strip);
                    } else {
                        strip(m);
                    }
                },
            );
        }
        medallion(m, p(0, 1101, 394), 0.104, GOLD, red);
        medallion(m, p(0, 894, 347), 0.089, bronze, HIDE);
        m.local(p(0, 1134, -315), Quat::from_rotation_y(PI), |m| {
            medallion(m, Vec3::ZERO, 0.171, GOLD, dark);
            for s in SIDES {
                m.tube(
                    &[
                        v(0.174 * s, 0.152, 0.012),
                        v(0.034 * s, 0.059, 0.019),
                        v(0., -0.087, 0.021),
                    ],
                    0.028,
                    GOLD,
                );
            }
            m.ball(p(0, -97, 26), p(44, 53, 21), bronze);
        });
    });
}

fn fox(model: &mut Model) {
    let rust = 0xaa3e1e;
    let fur = 0xf4d3aa;
    let tip = 0x542335;
    let mint = 0x84ecbc;
    replace(model, "head", |m| {
        m.ball(p(0, 283, -108), p(364, 237, 223), rust);
        m.ball(p(0, 388, -44), p(333, 158, 194), rust);
        for s in SIDES {
            m.local(
                v(s * 0.236, 0.398, -0.034),
                Quat::from_rotation_z(-s * 0.339),
                |m| {
                    m.lath(
                        Vec3::ZERO,
                        &[
                            (-0.096, 0.119, 0.099, rust),
                            (0.029, 0.158, 0.136, rust),
                            (0.142, 0.123, 0.095, rust),
                            (0.231, 0.088, 0.064, rust),
                            (0.241, 0.093, 0.067, tip),
                            (0.35, 0.035, 0.031, tip),
                            (0.387, 0.005, 0.005, tip),
                        ],
                        9,
                    );
                    m.plate(
                        &[
                            p(-106, 27, 116),
                            p(99, 27, 116),
                            p(24, 258, 64),
                            p(0, 308, 44),
                            p(-24, 248, 66),
                        ],
                        -Z * 0.044,
                        fur,
                    );
                    m.plate(
                        &[p(-68, 64, 121), p(67, 64, 121), p(0, 206, 88)],
                        -Z * 0.025,
                        0xcf7351,
                    );
                },
            );
            m.tube(
                &[
                    v(0., 0.418, 0.19),
                    v(0.152 * s, 0.369, 0.193),
                    v(0.233 * s, 0.375, 0.113),
                    v(0.307 * s, 0.211, 0.124),
                    v(0.316 * s, 0.095, 0.116),
                    v(0.274 * s, 0.059, 0.091),
                ],
                0.045,
                rust,
            );
            for i in 0..6 {
                let t = i as f32 / 5.;
                let q = v(
                    s * (0.14 + 0.163 * (PI * t * 0.58).sin()),
                    0.352 - 0.277 * t,
                    0.151 - 0.086 * t,
                );
                m.ball(
                    q,
                    v(0.041, 0.056, 0.033),
                    if i % 2 == 0 { IVORY } else { fur },
                );
            }
            for i in 0..3 {
                // Sweep the tufts behind the ear, away from the bowstring.
                let q = v(s * 0.242, 0.193 - 0.058 * i as f32, -0.151);
                m.cone(
                    q,
                    q + v(0.233 * s, -0.069, 0.019),
                    0.083,
                    0.004,
                    9,
                    if i == 0 { rust } else { fur },
                );
            }
            // Eyes embroidered on the hood, just above the living brows.
            m.tube(
                &[
                    v(s * 0.051, 0.397, 0.232),
                    v(s * 0.129, 0.408, 0.224),
                    v(s * 0.211, 0.435, 0.157),
                ],
                0.023,
                tip,
            );
        }
        m.ball(p(0, 403, 212), p(98, 58, 53), IVORY);
        m.ball(p(0, 372, 257), p(56, 42, 31), tip);
    });
    sleeves(model, rust, fur);
    replace(model, "body", |m| {
        // Cut the mantle and tunic as one shell so the drawing arm still
        // clears the back and the inner layer stays inside the chest.
        let leather = 0x61493a;
        m.lath(
            Vec3::ZERO,
            &[
                (0.625, 0.175, 0.149, HIDE),
                (0.683, 0.247, 0.21, HIDE),
                (0.79, 0.287, 0.237, HIDE),
                (0.858, 0.276, 0.221, leather),
                (1.015, 0.261, 0.201, leather),
                (1.108, 0.271, 0.206, HIDE),
                (1.126, 0.295, 0.212, rust),
                (1.24, 0.291, 0.206, rust),
                (1.314, 0.287, 0.204, rust),
                (1.417, 0.302, 0.216, rust),
                (1.464, 0.206, 0.165, fur),
                (1.47, 0.155, 0.138, leather),
                (1.56, 0.107, 0.11, leather),
            ],
            18,
        );
        // Overlapping tufts on the outside of the lined mantle.
        for i in 0..16 {
            let a = i as f32 * TAU / 16.;
            let (x, z) = a.sin_cos();
            let q = v(x * 0.261, 1.308, z * 0.165);
            m.cone(
                q,
                q + v(x * 0.012, -0.143 + 0.019 * (a * 5.).sin(), z * 0.036),
                0.043,
                0.011,
                9,
                if i % 2 == 0 { IVORY } else { fur },
            );
        }
        m.tube(
            &[
                p(-197, 1391, 154),
                p(-121, 1261, 197),
                p(-52, 1187, 212),
                p(14, 1112, 224),
                p(173, 959, 182),
                p(232, 912, 151),
            ],
            0.031,
            HIDE,
        );
        m.ring(Y * 0.904, 0.299, 0.213, 0.032, 0x673528);
        medallion(m, p(0, 1184, 260), 0.067, GOLD, tip);
        m.plate(
            &[
                p(0, 1245, 274),
                p(41, 1184, 274),
                p(0, 1122, 274),
                p(-41, 1184, 274),
            ],
            -Z * 0.015,
            mint,
        );
        // The flaps open away from the thighs. Limit lateral displacement
        // to 15 mm at the hem to keep the bowstring lane clear.
        for s in SIDES {
            m.swing(
                v(0.139 * s, 0.924, 0.236),
                v(0.33, 0., 0.038),
                Swing::Cloth,
                |m| {
                    m.plate(
                        &[
                            v(0.073 * s, 0.926, 0.258),
                            v(0.206 * s, 0.924, 0.213),
                            v(0.187 * s, 0.762, 0.343),
                            v(0.092 * s, 0.772, 0.366),
                        ],
                        -Z * 0.022,
                        rust,
                    );
                },
            );
        }
        // The straps bridge the quiver and the animated cloak.
        m.local(p(79, 998, -415), Quat::from_rotation_z(-0.446), |m| {
            m.tube(
                &[
                    Y * 0.058,
                    p(-71, 139, 113),
                    p(-143, 314, 184),
                    p(-51, 426, 221),
                ],
                0.049,
                HIDE,
            );
            m.lath(
                Vec3::ZERO,
                &[
                    (-0.01, 0.093, 0.093, GOLD),
                    (0.027, 0.098, 0.098, HIDE),
                    (0.356, 0.119, 0.119, HIDE),
                    (0.39, 0.129, 0.129, GOLD),
                    (0.413, 0.129, 0.129, tip),
                    (0.464, 0.123, 0.123, tip),
                ],
                14,
            );
            for (j, h) in [698, 776, 709].into_iter().enumerate() {
                let x = 74 * j as i32 - 74;
                m.rod(p(x, 416, 0), p(x, h, 0), 0.012, GOLD);
                for s in [-1, 1] {
                    m.plate(
                        &[
                            p(x, h - 115, -7),
                            p(x + s * 37, h - 78, -7),
                            p(x + s * 35, h + 12, -7),
                            p(x, h - 21, -7),
                        ],
                        Z * 0.014,
                        if j % 2 == 0 { IVORY } else { mint },
                    );
                }
            }
        });
    });
}

fn chef(model: &mut Model) {
    let linen = 0xf6eddb;
    let cherry = 0xc51a24;
    let cream = 0xfff8e7;
    replace(model, "head", |m| {
        m.local(
            p(0, 381, -17),
            Quat::from_rotation_x(-0.21) * Quat::from_rotation_z(0.044),
            |m| {
                m.lath(
                    Vec3::ZERO,
                    &[
                        (0., 0.332, 0.278, 0xbcaaa3),
                        (0.016, 0.348, 0.291, cream),
                        (0.058, 0.353, 0.29, cream),
                        (0.079, 0.341, 0.286, cherry),
                        (0.104, 0.342, 0.288, cherry),
                        (0.138, 0.333, 0.28, linen),
                        (0.178, 0.338, 0.281, linen),
                        (0.237, 0.394, 0.31, linen),
                        (0.304, 0.331, 0.273, cream),
                    ],
                    26,
                );
                for i in 0..12 {
                    let a = i as f32 * TAU / 12.;
                    let (x, z) = a.sin_cos();
                    let height = 0.23 + 0.023 * (a * 3.).cos();
                    let q = v(0.286 * x, height, 0.22 * z);
                    m.ball(
                        q,
                        v(0.15, 0.145, 0.127),
                        if i % 2 == 0 { linen } else { cream },
                    );
                    m.tube(
                        &[
                            v(0.313 * x, 0.116, 0.259 * z),
                            v(0.308 * x, 0.158, 0.256 * z),
                            q + v(0.134 * x, -0.02, 0.11 * z),
                        ],
                        0.009,
                        0xddccae,
                    );
                }
                m.ball(v(0., 0.295, 0.), v(0.327, 0.168, 0.268), cream);
                // Three converging pleats meet the band above the brow.
                for i in -1..=1 {
                    m.ball(
                        v(0.131 * i as f32, 0.057, 0.278 - 0.019 * (i as f32).abs()),
                        Vec3::splat(0.017),
                        GOLD,
                    );
                }
            },
        );
        for s in SIDES {
            m.ball(v(s * 0.106, -0.017, 0.281), v(0.108, 0.041, 0.038), INK);
            m.cone(
                v(s * 0.171, -0.018, 0.277),
                v(s * 0.268, 0.041, 0.204),
                0.041,
                0.004,
                11,
                INK,
            );
        }
    });
    sleeves(model, cream, INK);
    replace(model, "body", |m| {
        tunic(m, 0.307, linen, cherry);
        m.lath(
            Vec3::ZERO,
            &[
                (0.546, 0.359, 0.308, 0x3b3241),
                (0.589, 0.352, 0.292, 0x3b3241),
                (0.857, 0.326, 0.253, INK),
                (0.923, 0.313, 0.239, INK),
            ],
            22,
        );
        m.ring(Y * 0.929, 0.312, 0.239, 0.043, cherry);
        m.plate(
            &[
                p(-171, 1177, 237),
                p(169, 1177, 237),
                p(182, 537, 327),
                p(166, 511, 327),
                p(-172, 511, 327),
            ],
            -Z * 0.018,
            cream,
        );
        for s in SIDES {
            m.rod(
                v(s * 0.177, 0.536, 0.322),
                v(s * 0.177, 1.153, 0.245),
                0.011,
                cherry,
            );
            for j in 0..3 {
                m.ball(
                    v(0.107 * s, 1.034 + j as f32 * 0.116, 0.244),
                    Vec3::splat(0.029),
                    INK,
                );
            }
            m.plate(
                &[
                    v(0.218 * s, 0.862, 0.294),
                    v(0.058 * s, 0.862, 0.294),
                    v(0.077 * s, 0.677, 0.311),
                    v(0.159 * s, 0.654, 0.311),
                    v(0.208 * s, 0.691, 0.311),
                ],
                -Z * 0.029,
                0xe4d6b9,
            );
            m.rod(
                v(0.056 * s, 0.83, 0.302),
                v(0.214 * s, 0.83, 0.302),
                0.014,
                cherry,
            );
            m.tube(
                &[
                    v(0.238 * s, 1.421, -0.05),
                    v(0.179 * s, 1.396, 0.158),
                    v(0., 1.292, 0.231),
                ],
                0.046,
                cherry,
            );
            m.cone(
                p(0, 1268, 262),
                v(0.104 * s, 1.149, 0.258),
                0.029,
                0.051,
                5,
                cherry,
            );
        }
        m.ball(p(0, 1284, 255), p(71, 59, 44), 0xe2342e);
        // A leather knife roll with three fitted sleeves and turned handles.
        m.block(p(0, 1080, -241), p(389, 457, 134), 0.039, 0x854635);
        for (i, z) in [(-1, 331), (0, 392), (1, 345)] {
            let x = i * 111;
            m.block(p(x, 1113, -307), p(97, 311, 45), 0.015, 0x522d29);
            m.block(p(x, 1254, -322), p(95, 38, 73), 0.014, HIDE);
            // At 111 mm spacing, the pair of 94 mm spoon heads has 17 mm
            // clearance. Their combined lateral travel stays below 15 mm.
            m.swing(p(x, 1268, -329), v(0.085, 0., 0.032), Swing::Plume, |m| {
                m.rod(p(x, 1253, -329), p(x, 1120 + z, -335), 0.029, 0xc8944e);
                if i < 1 {
                    m.ball(
                        p(x, 1120 + z, -335),
                        p(47, 76, 31),
                        if i == -1 { 0x8e5236 } else { 0xd49647 },
                    );
                } else {
                    for j in -1..=1 {
                        let p = p(x + 23 * j, 1120 + z, -335);
                        m.rod(p - Y * 0.034, p + Y * 0.049, 0.009, 0xadbbcc);
                    }
                }
            });
        }
        m.block(p(0, 1051, -331), p(387, 69, 39), 0.009, cherry);
    });
}

// The checked pattern follows the folds of the cap and shoulder cape. Each
// row shares a contour with the previous one, including at the two peaks.
fn checks(m: &mut Mesh, rows: &[(f32, f32, f32)], n: usize) {
    let point = |i: usize, j: usize| {
        let (x, z) = (TAU * i as f32 / n as f32).sin_cos();
        let (h, w, d) = rows[j];
        v(x * w, h, d * z)
    };
    for i in 0..n {
        for j in 0..rows.len() - 1 {
            let tint = match (i % 2, j % 2) {
                (0, 0) => 0x62372c,
                (1, 1) => 0xce9454,
                _ => 0x9f6535,
            };
            m.quad(
                point(i, j),
                point(i + 1, j),
                point(i + 1, j + 1),
                point(i, j + 1),
                tint,
            );
        }
    }
}
fn sleuth(model: &mut Model) {
    let wool = 0x8a582f;
    let brass = 0xebc070;
    let lining = 0x3a2426;
    replace(model, "head", |m| {
        // Tilt the entire cap back so the piping clears the magnifier.
        m.local(p(0, 46, 57), Quat::from_rotation_x(-0.176), |m| {
            let brim = |m: &mut Mesh| {
                m.lath(
                    Vec3::ZERO,
                    &[
                        (0.304, 0.284, 0.231, lining),
                        (0.321, 0.302, 0.249, 0x9d643a),
                        (0.339, 0.296, 0.235, wool),
                        (0.35, 0.265, 0.198, wool),
                    ],
                    19,
                );
                m.ring(Y * 0.321, 0.301, 0.246, 0.011, brass);
            };
            for s in SIDES {
                m.local(Z * (s * 0.172), Quat::IDENTITY, brim);
                m.local(
                    v(0.313 * s, 0.423, -0.027),
                    Quat::from_rotation_z(0.399 * s),
                    |m| {
                        m.ball(Vec3::ZERO, p(67, 176, 211), lining);
                        m.ball(v(0.029 * s, 0.007, 0.001), p(71, 158, 187), wool);
                        m.tube(
                            &[
                                p(0, 104, 159),
                                p(32, 172, 66),
                                p(39, 166, -57),
                                p(0, 109, -136),
                            ],
                            0.015,
                            lining,
                        );
                    },
                );
                m.tube(
                    &[
                        v(0.245 * s, 0.495, -0.014),
                        v(0.149 * s, 0.596, -0.055),
                        v(0., 0.606, -0.028),
                    ],
                    0.019,
                    lining,
                );
                m.ball(v(0.092 * s, 0.621, -0.024), v(0.089, 0.039, 0.051), lining);
            }
            m.local(p(0, 0, -28), Quat::IDENTITY, |m| {
                checks(
                    m,
                    &[
                        (0.303, 0.363, 0.292),
                        (0.347, 0.369, 0.296),
                        (0.396, 0.353, 0.284),
                        (0.45, 0.328, 0.262),
                        (0.502, 0.276, 0.219),
                        (0.542, 0.212, 0.167),
                        (0.571, 0.119, 0.091),
                        (0.582, 0.006, 0.006),
                    ],
                    28,
                );
                m.ring(Y * 0.336, 0.369, 0.296, 0.018, lining);
                m.ball(p(0, 594, 0), p(57, 48, 57), brass);
            });
        });
        // The eyepiece is an open ring, so both pupils remain animated.
        m.local(p(-149, 187, 321), Quat::from_rotation_x(PI * 0.5), |m| {
            m.ring(Vec3::ZERO, 0.161, 0.157, 0.024, lining);
            m.ring(Y * 0.017, 0.159, 0.156, 0.014, brass);
            m.ring(Y * 0.023, 0.135, 0.131, 0.006, 0x8de8ff);
        });
        m.swing(p(-261, 88, 328), v(0.114, 0., 0.165), Swing::Dangle, |m| {
            m.rod(p(-261, 88, 328), p(-389, -109, 279), 0.03, HIDE);
            m.rod(p(-362, -69, 285), p(-398, -121, 276), 0.033, brass);
        });
    });
    sleeves(model, wool, lining);
    replace(model, "body", |m| {
        tunic(m, 0.283, wool, lining);
        m.lath(
            Vec3::ZERO,
            &[
                (0.639, 0.363, 0.292, lining),
                (0.663, 0.361, 0.29, wool),
                (0.762, 0.327, 0.255, wool),
                (0.961, 0.301, 0.216, wool),
            ],
            22,
        );
        m.tube(
            &[p(0, 645, 292), p(0, 762, 255), p(0, 939, 221)],
            0.015,
            lining,
        );
        for s in SIDES {
            m.block(v(0.201 * s, 0.754, 0.209), p(136, 181, 84), 0.017, HIDE);
            m.block(v(0.201 * s, 0.804, 0.253), p(141, 78, 43), 0.015, lining);
            medallion(m, v(0.201 * s, 0.781, 0.283), 0.023, brass, wool);
        }
        checks(
            m,
            &[
                (0.971, 0.313, 0.272),
                (1.043, 0.318, 0.285),
                (1.103, 0.324, 0.285),
                (1.168, 0.318, 0.278),
                (1.232, 0.303, 0.269),
                (1.294, 0.306, 0.252),
                (1.358, 0.317, 0.225),
                (1.423, 0.221, 0.163),
                (1.47, 0.135, 0.117),
            ],
            24,
        );
        m.ring(Y * 0.973, 0.313, 0.272, 0.019, lining);
        m.ring(Y * 1.409, 0.25, 0.192, 0.046, 0x17635f);
        m.ring(Y * 1.366, 0.281, 0.197, 0.033, 0x1e827b);
        m.tube(
            &[p(0, 1375, 233), p(-18, 1284, 288), p(0, 987, 283)],
            0.019,
            lining,
        );
        for i in 0..3 {
            medallion(
                m,
                v(0.005, 1.106 + 0.094 * i as f32, 0.302),
                0.032,
                brass,
                lining,
            );
        }
        m.block(p(0, 1027, -288), p(462, 289, 122), 0.024, HIDE);
        m.block(p(0, 1103, -342), p(479, 162, 64), 0.026, 0x77452d);
        for s in SIDES {
            m.block(v(s * 0.133, 1.033, -0.37), p(56, 256, 39), 0.014, lining);
            m.block(v(s * 0.133, 1.017, -0.397), p(73, 75, 28), 0.013, brass);
        }
        m.tube(
            &[
                p(-199, 1137, -326),
                p(-187, 1261, -317),
                p(185, 1261, -317),
                p(199, 1137, -326),
            ],
            0.022,
            HIDE,
        );
    });
}

fn oni(model: &mut Model) {
    let coal = 0x202039;
    let mask = 0xd63324;
    let amber = 0xffba58;
    replace(model, "head", |m| {
        m.ball(p(0, 233, -79), p(349, 283, 229), INK);
        m.ball(p(0, 348, -17), p(326, 163, 211), coal);
        m.ball(p(0, 499, -136), p(149, 141, 169), INK);
        m.ring(p(0, 504, -136), 0.144, 0.156, 0.024, mask);
        m.ring(p(0, 321, -29), 0.334, 0.27, 0.034, mask);
        m.rod(p(-293, 568, -183), p(302, 545, -94), 0.013, amber);
        medallion(m, p(0, 366, 254), 0.081, GOLD, mask);
        m.block(p(0, 377, 272), p(42, 77, 14), 0.006, GOLD);
        for s in SIDES {
            let a = v(s * 0.245, 0.403, 0.088);
            let b = v(s * 0.324, 0.559, 0.079);
            let c = v(s * 0.359, 0.671, 0.132);
            m.ball(a, v(0.102, 0.109, 0.096), mask);
            m.cone(a, b, 0.086, 0.054, 9, amber);
            m.ball(b, Vec3::splat(0.054), amber);
            m.ball(c, Vec3::splat(0.031), IVORY);
            m.cone(b, c, 0.054, 0.031, 9, IVORY);
            m.cone(c, v(s * 0.343, 0.729, 0.177), 0.031, 0.001, 9, IVORY);
            m.tube(
                &[
                    v(0., 0.328, 0.247),
                    v(s * 0.127, 0.366, 0.237),
                    v(s * 0.246, 0.423, 0.148),
                    v(s * 0.307, 0.464, 0.128),
                ],
                0.038,
                mask,
            );
            // Side ties close the curved cheek guard around both temples.
            m.tube(
                &[
                    v(0.242 * s, 0.385, 0.151),
                    v(0.307 * s, 0.279, 0.128),
                    v(0.292 * s, 0.123, 0.157),
                    v(0.211 * s, 0.021, 0.213),
                ],
                0.052,
                mask,
            );
            for i in 0..3 {
                let y = 0.271 - 0.077 * i as f32;
                m.local(
                    v(s * (0.303 - 0.014 * i as f32), y, 0.127),
                    Quat::from_rotation_y(s * 0.757),
                    |m| {
                        m.block(Vec3::ZERO, p(124, 109, 92), 0.029, mask);
                        m.block(p(0, -28, 49), p(121, 19, 18), 0.007, 0x8f1931);
                        medallion(m, p(0, 13, 54), 0.017, amber, RED);
                    },
                );
            }
            m.ball(v(0.201 * s, 0.048, 0.229), v(0.092, 0.05, 0.065), mask);
            m.cone(
                v(s * 0.181, 0.006, 0.303),
                v(s * 0.161, -0.098, 0.362),
                0.034,
                0.004,
                10,
                IVORY,
            );
            m.cone(
                v(s * 0.212, -0.048, 0.271),
                v(s * 0.281, 0.09, 0.307),
                0.04,
                0.005,
                9,
                GOLD,
            );
        }
        // Open snarl over the ninja's original cloth mask.
        m.ball(p(0, -45, 197), p(264, 137, 147), mask);
        m.ball(p(0, -64, 269), p(199, 71, 103), 0x38142a);
        m.tube(
            &[
                p(-157, -103, 349),
                p(-59, -129, 341),
                p(62, -129, 341),
                p(161, -107, 349),
            ],
            0.019,
            RED,
        );
        for i in -2..=2 {
            m.cone(
                v(0.051 * i as f32, -0.006, 0.358 - 0.014 * (i * i) as f32),
                v(0.049 * i as f32, -0.047, 0.376 - 0.013 * (i * i) as f32),
                0.024,
                0.009,
                5,
                IVORY,
            );
        }
        m.ball(p(0, 36, 336), p(51, 33, 38), 0xf14a27);
    });
    sleeves(model, coal, mask);
    replace(model, "body", |m| {
        tunic(m, 0.291, coal, INK);
        m.ring(Y * 0.882, 0.272, 0.209, 0.057, mask);
        for i in 0..13 {
            let a = i as f32 * TAU / 13.;
            let (x, z) = a.sin_cos();
            m.local(
                v(x * 0.291, 0.883, z * 0.228),
                Quat::from_rotation_y(a) * Quat::from_rotation_z(0.449),
                |m| {
                    m.ball(Vec3::ZERO, p(63, 71, 63), mask);
                    m.ring(Vec3::ZERO, 0.063, 0.064, 0.012, amber);
                },
            );
        }
        for s in SIDES {
            m.tube(
                &[
                    v(0.183 * s, 1.379, 0.133),
                    v(0.142 * s, 1.299, 0.197),
                    v(0.01 * s, 1.096, 0.247),
                    v(-0.136 * s, 0.927, 0.206),
                ],
                0.044,
                mask,
            );
            m.tube(
                &[
                    v(0.213 * s, 1.331, 0.134),
                    v(0.128 * s, 1.246, 0.216),
                    v(0., 1.069, 0.249),
                ],
                0.012,
                GOLD,
            );
            m.tube(
                &[
                    v(0.214 * s, 1.379, -0.131),
                    v(0.175 * s, 1.299, -0.191),
                    v(0.01 * s, 1.096, -0.245),
                    v(-0.126 * s, 0.927, -0.211),
                ],
                0.044,
                mask,
            );
            m.swing(
                v(0.099 * s, 0.899, 0.295),
                v(0.294, 0., 0.066),
                Swing::Cloth,
                |m| {
                    m.plate(
                        &[
                            v(0.162 * s, 0.897, 0.269),
                            v(0.043 * s, 0.909, 0.311),
                            v(0.026 * s, 0.777, 0.445),
                            v(0.144 * s, 0.791, 0.406),
                        ],
                        -Z * 0.022,
                        mask,
                    );
                    for i in 0..3 {
                        m.block(
                            v(
                                0.107 * s,
                                0.795 + i as f32 * 0.032,
                                0.408 - 0.037 * i as f32,
                            ),
                            p(81, 14, 19),
                            0.005,
                            INK,
                        );
                    }
                },
            );
        }
        m.ring(Y * 1.395, 0.244, 0.181, 0.064, mask);
        m.ring(Y * 1.448, 0.217, 0.147, 0.038, 0xf34a31);
        medallion(m, p(0, 1093, 281), 0.084, amber, INK);
        for s in SIDES {
            m.tube(
                &[
                    v(s * 0.131, 1.33, -0.18),
                    p(0, 1206, -214),
                    v(s * 0.106, 1.158, -0.216),
                ],
                0.012,
                amber,
            );
        }
        m.local(p(0, 1093, -288), Quat::from_rotation_y(PI), |m| {
            medallion(m, Vec3::ZERO, 0.074, amber, mask);
            medallion(m, Z * 0.014, 0.044, INK, RED);
        });
        medallion(m, p(0, 1093, 298), 0.037, amber, RED);
        m.tube(
            &[p(-51, 1108, 283), p(0, 1051, 289), p(51, 1108, 283)],
            0.009,
            RED,
        );
        m.ball(p(0, 856, 288), p(83, 71, 58), 0xb23324);
    });
}
