//! The temporary C forms grow at existing sockets in the original sculpture.
//! Every added surface belongs to a rig node and shares its animation and shadow.
mod botanical;
mod undead;
mod weapon;
use super::{smoothstep, Kind, Mat4, Model, Node, Part, Quat, Vec3};
use botanical::plant_growth;
use undead::zombie_growth;

/// A short, continuous entry and exit within the simulation's Surge lifetime.
pub fn surge_blend(remaining: f32, duration: f32) -> f32 {
    if remaining <= 0. || duration <= 0. {
        return 0.;
    }
    smoothstep(0., 0.32, duration - remaining) * smoothstep(0., 0.38, remaining)
}

/// Whole assemblies unfold around their modelled attachment, including
/// the return stroke. At rest and at full extension the design is unchanged.
pub(super) fn deployment(kind: Kind, id: &str, socket: &str, root: Vec3, t: f32) -> Mat4 {
    let growth = t.max(0.0001);
    let ease_out = t * (1. - t);
    let hinge = 4. * ease_out;
    let mut scale = Vec3::splat(growth);
    let mut rotation = Quat::IDENTITY;
    // Do not scale each leaf or bolt independently. The whole group
    // shares this matrix, with enough clearance to pass behind the rig.
    match kind {
        Kind::Plant => match id {
            "cacau" => scale.z += ease_out,
            "abacaxi" | "pimenta" | "bambu" | "milho" | "lavanda" => {
                scale.y += 0.83 * ease_out;
                scale.x -= 0.41 * ease_out;
                rotation = Quat::from_rotation_y(0.33 * hinge);
            }
            "vitoria" => {
                // Clear the bottom row of petals on both sides of the face
                // before the five water shields lift off the pad.
                scale.x += 0.55 * ease_out;
                scale.z += 0.55 * ease_out;
                scale.y -= 0.25 * ease_out;
            }
            "lirio" | "orquidea" | "pitaya" | "cebola" => {
                scale.z += 0.65 * ease_out;
                rotation = Quat::from_rotation_z(0.55 * hinge);
            }
            "coco" | "melancia" | "bananeira" | "dioneia" => {
                scale.x += 0.63 * ease_out;
                rotation = Quat::from_rotation_x(-0.27 * hinge);
            }
            _ => {}
        },
        Kind::Zombie if id != "mergulhador" => {
            if socket == "head" {
                // The hood and visor rise out of the head before opening.
                scale.y += 0.74 * ease_out;
            } else if socket == "body" && root.z < 0. {
                scale.z += 0.82 * ease_out;
                rotation = match id {
                    "ninja" => Quat::from_rotation_z(-1.2 * hinge),
                    "roqueiro" | "cartografo" | "marujo" => Quat::from_rotation_z(0.31 * hinge),
                    _ => Quat::from_rotation_x(0.33 * hinge),
                };
            } else {
                // Open pauldrons outwards, with a gentler stroke for the
                // clasp and chest plate visible next to the weapon.
                scale.x += if socket == "body" { 0.32 } else { 0.72 } * ease_out;
            }
        }
        Kind::Weapon | Kind::Undead if !matches!(id, "maracuja" | "mergulhador") => {
            // The sight and projectile exit remain fixed. Only the Surge
            // attachments deploy along the barrel and then widen.
            scale.z += 0.52 * ease_out;
            scale.x -= 0.25 * ease_out;
        }
        _ => {}
    }
    Mat4::from_scale_rotation_translation(scale, rotation, root - rotation * (scale * root))
}

#[test]
fn surge_attachments_turn_around_their_socket_throughout_the_stroke() {
    let root = Vec3::new(0.21, 1.1, -0.35);
    for (kind, id, socket) in [
        (Kind::Plant, "abacaxi", "plant-body"),
        (Kind::Plant, "lirio", "plant-body"),
        (Kind::Plant, "melancia", "plant-body"),
        (Kind::Zombie, "ninja", "body"),
        (Kind::Zombie, "medico", "body"),
        (Kind::Zombie, "marujo", "head"),
        (Kind::Undead, "arqueiro", "weapon-body"),
    ] {
        for i in 0..=24 {
            let t = i as f32 / 24.;
            let m = deployment(kind, id, socket, root, t);
            assert!(m.determinant() > 0., "{id} {t}");
            assert!(m.transform_point3(root).distance(root) < 1e-5, "{id} {t}");
            if i == 24 {
                assert_eq!(m, Mat4::IDENTITY, "{id}");
            }
            if i == 12 {
                assert!((m.transform_vector3(Vec3::ONE) - Vec3::splat(t)).length() > 0.1);
            }
        }
    }
}

pub(super) fn palette(id: &str) -> Option<(Vec3, Vec3)> {
    let (tint, glow) = match id {
        "abacaxi" => ([1.22, 1.32, 0.72], [0.030, 0.050, 0.006]),
        "pimenta" => ([1.40, 0.91, 0.70], [0.15, 0.030, 0.002]),
        "bambu" => ([0.91, 1.24, 0.73], [0.040, 0.075, 0.009]),
        "melancia" => ([1.14, 1.27, 0.85], [0.025, 0.035, 0.004]),
        "lirio" => ([0.71, 1.13, 1.36], [0.014, 0.066, 0.11]),
        "orquidea" => ([0.97, 0.72, 1.32], [0.080, 0.014, 0.15]),
        "cacau" => ([1.24, 0.97, 0.65], [0.085, 0.035, 0.008]),
        "hortela" => ([0.80, 1.31, 0.92], [0.018, 0.085, 0.042]),
        "pitaya" => ([1.32, 0.86, 0.93], [0.115, 0.020, 0.055]),
        "cebola" => ([1.13, 0.91, 1.27], [0.050, 0.022, 0.085]),
        "milho" => ([1.36, 1.20, 0.73], [0.078, 0.060, 0.007]),
        "maracuja" => ([1.13, 1.14, 0.96], [0.062, 0.030, 0.065]),
        "coco" => ([1.18, 1.07, 0.78], [0.036, 0.024, 0.005]),
        "lavanda" => ([1.02, 0.94, 1.30], [0.060, 0.035, 0.100]),
        "vitoria" => ([0.85, 1.24, 1.22], [0.016, 0.076, 0.090]),
        "bananeira" => ([1.24, 1.16, 0.74], [0.046, 0.032, 0.006]),
        "dioneia" => ([1.13, 1.24, 0.82], [0.040, 0.050, 0.004]),
        "marujo" => ([0.86, 1.13, 1.25], [0.010, 0.038, 0.065]),
        "cuspidor" => ([0.98, 1.28, 0.72], [0.052, 0.090, 0.006]),
        "mergulhador" => ([0.84, 1.14, 1.28], [0.009, 0.052, 0.084]),
        "geada" => ([0.74, 1.16, 1.34], [0.016, 0.083, 0.130]),
        "roqueiro" => ([1.29, 0.87, 1.15], [0.100, 0.021, 0.084]),
        "bomba" => ([1.37, 1.00, 0.73], [0.115, 0.042, 0.006]),
        "apicultor" => ([1.32, 1.13, 0.65], [0.104, 0.060, 0.006]),
        "maquinista" => ([1.27, 1.01, 0.80], [0.096, 0.045, 0.008]),
        "ferreiro" => ([1.35, 0.91, 0.73], [0.145, 0.043, 0.005]),
        "arqueiro" => ([0.83, 1.02, 1.31], [0.025, 0.051, 0.095]),
        "medico" => ([0.75, 1.28, 1.12], [0.031, 0.120, 0.089]),
        "cartografo" => ([1.30, 1.12, 0.76], [0.124, 0.079, 0.021]),
        "ninja" => ([1.16, 0.78, 1.36], [0.090, 0.032, 0.140]),
        _ => return None,
    };
    Some((Vec3::from_array(tint), Vec3::from_array(glow)))
}

/// Scale foliage around its own stem/hinge, leaving the simulated floor
/// contacts, eyes, skeleton, Q stances and FPS muzzle transforms intact.
pub(super) fn deform(model: &Model, node: &Node, amount: f32) -> Option<Mat4> {
    let id = model.id.as_str();
    let name = node.name.as_str();
    let scale = match model.rig.kind {
        Kind::Plant if name == "flutter" => match id {
            "abacaxi" => [0.76, 1.40, 0.79], // closed, upright crown
            "pimenta" => [1.16, 1.31, 1.12],
            "bambu" => [1.39, 1.24, 1.29],
            "melancia" => [1.37, 1.19, 1.36],
            "lirio" => [1.27, 1.26, 1.05],
            "orquidea" => [1.33, 1.25, 1.10],
            "cacau" => [1.42, 1.27, 1.13],
            "hortela" => [1.30, 1.26, 1.24],
            "pitaya" => [1.20, 1.30, 1.19],
            "cebola" => [1.66, 1.23, 1.46],
            "milho" => [1.22, 1., 1.22],
            "maracuja" if node.position.y < 1. => [1.40, 1.12, 1.20],
            "maracuja" => [1.40, 1.18, 1.08],
            // Fruit and fronds begin at the same hub. Fronds have a greater
            // authored sway amplitude and extend more than the young fruit.
            "coco" if node.data.amount > 0.045 => [1.19, 1.24, 1.19],
            "coco" => [1.10, 1.10, 1.10],
            "lavanda" => [1.32, 1.20, 1.20],
            "vitoria" if node.position.y < 0.20 => [1.09, 1., 1.09],
            "vitoria" => [1.18, 1.25, 1.14],
            "bananeira" if node.position.z < 0. => [1.38, 1.09, 1.25],
            "bananeira" => [1.17, 1.05, 1.08],
            "dioneia" => [1.20, 1.16, 1.17],
            _ => return None,
        },
        Kind::Plant if id == "vitoria" && name == "rosette-leaf" && node.position.y > 0.24 => {
            let radial = (node.data.tip - node.position).normalize_or_zero();
            let axis = Vec3::new(radial.z, 0., -radial.x).normalize_or_zero();
            let unfold = if axis.length_squared() > 0.5 {
                Mat4::from_quat(Quat::from_axis_angle(axis, 0.18 * amount))
            } else {
                Mat4::IDENTITY
            };
            return Some(
                unfold * Mat4::from_scale(Vec3::ONE.lerp(Vec3::new(1.28, 1.04, 1.28), amount)),
            );
        }
        Kind::Plant if id == "dioneia" && name == "trap-jaw" => [1.16, 1., 1.15],
        _ => return None,
    };
    Some(Mat4::from_scale(
        Vec3::ONE.lerp(Vec3::from_array(scale), amount),
    ))
}

fn accented(kind: Kind, id: &str, name: &str) -> bool {
    match kind {
        Kind::Plant => {
            matches!(name, "flutter" | "trap-jaw" | "mint-leaf")
                || (id == "vitoria" && name == "rosette-leaf")
        }
        Kind::Weapon => {
            matches!(
                name,
                "weapon-petal" | "weapon-leaf" | "corn-husk" | "form-base" | "form-1" | "escultura"
            ) || (id == "bambu" && name == "weapon-body")
        }
        Kind::Undead => match id {
            "marujo" | "ferreiro" => matches!(name, "escultura" | "brasas"),
            "arqueiro" => matches!(name, "bow-lower" | "bow-upper" | "arrow"),
            "maquinista" => matches!(name, "form-base" | "form-1" | "support"),
            "geada" => matches!(name, "crystal" | "support"),
            "roqueiro" => matches!(name, "strum" | "body"),
            "mergulhador" => matches!(name, "harpoon" | "support"),
            "cuspidor" => matches!(name, "valve" | "support"),
            "bomba" => matches!(name, "cartridge" | "fuse"),
            "apicultor" => matches!(name, "hive-chamber" | "hive-lid"),
            "medico" => matches!(name, "injector-left" | "injector-right" | "body"),
            "cartografo" => matches!(name, "compass-needle" | "body"),
            "ninja" => matches!(name, "escultura" | "knife-left"),
            _ => false,
        },
        Kind::Zombie => match id {
            "marujo" | "roqueiro" => name == "head",
            "mergulhador" => matches!(name, "head" | "rightFore"),
            "geada" => matches!(name, "cape" | "rightFore"),
            "cuspidor" | "bomba" | "apicultor" | "maquinista" => name == "body",
            "ferreiro" => matches!(name, "right" | "left" | "rightFore" | "leftFore"),
            "arqueiro" => matches!(name, "cloak" | "npc-bow-lower" | "npc-bow-upper"),
            "medico" => matches!(name, "body" | "rightFore"),
            "cartografo" => matches!(name, "body" | "rightFore"),
            "ninja" => matches!(name, "rightFore" | "leftFore"),
            _ => false,
        },
    }
}

pub(super) fn prepare(model: &mut Model) {
    if palette(&model.id).is_none() {
        return;
    }
    let mut accent = Vec::with_capacity(model.rig.nodes.len());
    for node in &model.rig.nodes {
        accent.push(
            accented(model.rig.kind, &model.id, &node.name)
                || (node.parent >= 0 && accent[node.parent as usize]),
        );
    }
    for part in &mut model.parts {
        part.surge_accent = accent[part.node];
    }
    match model.rig.kind {
        Kind::Plant => plant_growth(model),
        Kind::Zombie => zombie_growth(model),
        Kind::Weapon | Kind::Undead => weapon::weapon_growth(model),
    }
}

fn color(rgb: u32) -> Vec3 {
    Vec3::from_array([16, 8, 0].map(|shift| {
        let s = ((rgb >> shift) & 255) as f32 / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }))
}
