//! Vertex finishes for the offline sculptures, in linear RGB. Positions are
//! local to each joint, so the patterns follow even independently bent petals.
use super::{smoothstep, Kind, Model, Node, Vec3};

mod plants;
mod zombies;

type Finish = fn(Kind, &Node, u8, Vec3, Vec3) -> (Vec3, f32);

impl Model {
    /// Dress a freshly unpacked actor or first-person weapon once, before upload.
    /// The original pigments identify materials within shared draw batches.
    pub fn apply_skin(&mut self, skin: &str) {
        let paint: Finish = match (self.id.as_str(), skin) {
            (_, "original") => return,
            ("maracuja", "aurora") => aurora,
            ("mergulhador", "abissal") => abyssal,
            (id, skin) => {
                let Some(finish) = plants::finish(id, skin).or_else(|| zombies::finish(id, skin))
                else {
                    return;
                };
                finish
            }
        };
        for part in &mut self.parts {
            // The exporter inserts unnamed mesh and inverse-pivot nodes.
            let mut joint = &self.rig.nodes[part.node];
            while joint.name.is_empty() && joint.parent >= 0 {
                joint = &self.rig.nodes[joint.parent as usize];
            }
            // Surge blades attach directly to the hinge, without the inverse
            // pivot used on the packed sculpture. Paint in the same rest frame.
            let pivot = if part.surge_root.is_some() {
                joint.position
            } else {
                Vec3::ZERO
            };
            for vertex in &mut part.vertices {
                let original = Vec3::from_slice(&vertex[6..]);
                let (base, light) = paint(
                    self.rig.kind,
                    joint,
                    part.surface,
                    Vec3::from_slice(vertex) + pivot,
                    original,
                );
                base.write_to_slice(&mut vertex[6..]);
                // Keep the authored charge and the lamps on the Surge equipment.
                for (channel, glow) in vertex[9..].iter_mut().zip((base * light).to_array()) {
                    *channel += glow;
                }
            }
            if self.id == "mergulhador" && joint.name == "head" && part.surface == 4 {
                part.surface = 5; // Polished enamel on the diving bell.
            }
        }
    }
}

const VIOLET: Vec3 = Vec3::new(0.19, 0.04, 0.62);
const MINT: Vec3 = Vec3::new(0.18, 1., 0.78);
const GOLD: Vec3 = Vec3::new(1., 0.55, 0.09);
const JADE: Vec3 = Vec3::new(0.012, 0.24, 0.22);

// Violet throat, moving band of turquoise, then a pearlescent edge.
fn petal(t: f32, shade: f32) -> (Vec3, f32) {
    let band = smoothstep(0.22, 0.78, t);
    let rim = smoothstep(0.80, 1., t);
    let pigment = VIOLET.lerp(MINT, band).lerp(Vec3::new(0.98, 0.79, 1.), rim);
    (pigment * shade, 0.025 + 0.085 * rim)
}

fn aurora(kind: Kind, joint: &Node, surface: u8, p: Vec3, dye: Vec3) -> (Vec3, f32) {
    let name = joint.name.as_str();
    let brightness = dye.max_element();
    let green = dye.y > dye.x && dye.y > dye.z;
    match name {
        "flutter" if joint.position.y > 1.5 => {
            // The corona, filament pearls and Surge pinwheel share this hinge.
            let r = (p - Vec3::new(0.177, 1.988, 0.)).truncate().length();
            return if green && p.z < 0.22 {
                (JADE * (0.5 + dye.y), 0.)
            } else if p.z > 0.35 || (green && p.z > 0.28) {
                (GOLD * (0.32 + brightness), 0.12)
            } else if dye.x > 0.55 && p.z > 0.27 {
                (Vec3::new(1., 0.9, 0.5), 0.34)
            } else if p.z > 0.27 {
                (Vec3::new(0.54, 0.055, 0.69) * (0.5 + brightness), 0.04)
            } else {
                petal((r - 0.07) / 0.28, 0.58 + brightness * 0.51)
            };
        }
        "wind-leaf" if joint.position.y > 1.5 => {
            let r = (p - Vec3::new(0.177, 1.988, 0.)).truncate().length();
            return petal((r - 0.068) / 0.28, 0.35 + brightness);
        }
        "weapon-petal" => return petal((0.154 - p.z) / 0.19, 0.30 + dye.y * 0.96),
        "weapon-charge" => return (MINT * brightness, 0.12),
        "flutter" => return (MINT * (0.12 + brightness), 0.095),
        "plant-body" if surface == 2 && p.x.abs() < 0.45 => {
            // Keep the passionfruit's golden face framed by a dusk-coloured rind.
            let sun = smoothstep(0.95, 1.64, p.y + 0.58 * p.z);
            let plum = Vec3::new(0.12, 0.018, 0.27);
            let peach = Vec3::new(1., 0.47, 0.115);
            return (
                plum.lerp(peach, sun) * (0.28 + brightness * 0.55 + dye.y * 0.44),
                0.,
            );
        }
        "plant-body" if surface == 2 => {
            return bud(
                p.x > 0.,
                (p.x - p.x.signum() * 0.63) / 0.175,
                (p.y - 0.73) / 0.203,
                (p.z - 0.278) / 0.16,
                0.15,
                brightness,
            )
        }
        "pod-a" | "pod-b" if !green => {
            return bud(
                name == "pod-b",
                p.x / 0.14,
                (p.y - 0.025 + 0.019 * (p.z + 0.049) / 0.192) / 0.154,
                (0.143 - p.z) / 0.384,
                0.066,
                brightness,
            )
        }
        "expression-brow-left" | "expression-brow-right" => return (VIOLET * 0.29, 0.),
        _ if name.starts_with("expression-") => return (dye, 0.),
        _ if name.starts_with("shot-nozzle-") => {
            return if brightness > 0.34 {
                (GOLD, 0.2)
            } else {
                (VIOLET * brightness, 0.)
            };
        }
        _ => {}
    }
    let reach = match kind {
        Kind::Weapon => smoothstep(0.43, 0.1, p.z),
        _ if name == "wind-leaf" || name == "rosette-leaf" => {
            let axis = joint.data.tip - joint.position;
            smoothstep(
                0.05,
                1.,
                (p - joint.position).dot(axis) / axis.length_squared(),
            )
        }
        _ => smoothstep(0.2, 0.88, p.length()),
    };
    let tip = reach * (brightness + 0.29).min(1.);
    let leaf = Vec3::new(0.017, 0.055, 0.13)
        .lerp(JADE, tip)
        .lerp(MINT, tip.powi(4))
        * (0.76 + 1.12 * dye.y);
    if name == "plant-body" && surface == 1 {
        // Fade into the calyx along the curved stem. A cut at a fixed X
        // coordinate also recoloured the outer leaves and made a hard band.
        let calyx = Vec3::new(0.53, 0.59, 0.194);
        let distance = Vec3::new(p.x.abs(), p.y, p.z).distance(calyx);
        let w = 1. - smoothstep(0.15, 0.26, distance);
        let (blade, glow) = petal(distance / 0.25, 0.30 + brightness);
        return (leaf.lerp(blade, w), 0.035 * tip + w * glow);
    }
    (leaf, 0.035 * tip)
}

// The actor shows the front hemisphere, the player sees the opposite end.
// Follow the five twisting flutes of passionPod in normalized rind coordinates.
fn bud(violet: bool, x: f32, y: f32, t: f32, width: f32, brightness: f32) -> (Vec3, f32) {
    let (root, tip) = if violet {
        (Vec3::new(0.095, 0.014, 0.38), Vec3::new(0.88, 0.29, 0.97))
    } else {
        (Vec3::new(0.68, 0.065, 0.13), GOLD)
    };
    let base = root.lerp(tip, smoothstep(-0.14, 0.85, t));
    let shade = 0.38 + 0.67 * brightness;
    let wave = 0.36 + 0.095 * (5. * x.atan2(y) + 0.96 * t).cos();
    let belt = 1. - smoothstep(0.2 * width, width, (t - wave).abs());
    (base.lerp(MINT, 0.74 * belt) * shade, 0.14 * belt)
}

const NAVY: Vec3 = Vec3::new(0.015, 0.027, 0.049);
const PETROL: Vec3 = Vec3::new(0.012, 0.119, 0.136);
const STEEL: Vec3 = Vec3::new(0.105, 0.156, 0.19);
const CYAN: Vec3 = Vec3::new(0.035, 0.78, 0.86);
const BRASS: Vec3 = Vec3::new(0.78, 0.373, 0.095);

fn abyssal(kind: Kind, joint: &Node, surface: u8, p: Vec3, dye: Vec3) -> (Vec3, f32) {
    let name = joint.name.as_str();
    let brightness = dye.max_element();
    let warm = dye.x > dye.y && dye.y > dye.z;
    let brass = BRASS * (0.24 + 0.74 * brightness);
    let enamel = NAVY.lerp(PETROL, 0.14 + brightness);
    let neoprene = NAVY * (0.72 + 1.6 * brightness);
    let rubber = Vec3::new(0.014, 0.02, 0.029) * (0.65 + 3. * brightness);

    if name.starts_with("expression-") {
        return (dye, 0.);
    }
    if name == "weapon-charge" {
        return (CYAN, 0.12);
    }
    if matches!(name, "harpoon" | "npc-harpoon") {
        return if warm {
            (brass, 0.)
        } else if p.z.abs() > 0.60 {
            (CYAN * (0.24 + brightness), 0.095)
        } else {
            (STEEL * (0.48 + brightness), 0.)
        };
    }
    if matches!(kind, Kind::Undead) || name == "npc-receiver" {
        // The two receivers share authored material batches and pigments.
        // Follow the ferrules and inlays rather than drawing across the stock.
        return match surface {
            6 => (Vec3::new(0.007, 0.27, 0.32) * (0.24 + brightness), 0.035),
            5 if warm && dye.x > 1.50 * dye.y => (brass, 0.),
            5 if warm && p.y > 0.078 => (Vec3::new(0.95, 0.71, 0.34) * brightness, 0.),
            5 if warm => (NAVY * (0.75 + brightness * 2.), 0.),
            5 if dye.y > dye.x * 1.55 && p.y > 0.08 => (PETROL * (0.50 + 2.1 * brightness), 0.),
            5 => (STEEL * (0.32 + brightness), 0.),
            4 if warm => (neoprene, 0.),
            // Slate glove panels retain the articulation at the trigger,
            // even against the dark cuff of the pressure suit.
            7 if dye.y > dye.x * 1.82 && dye.z > dye.y * 1.22 => (dye * 0.76, 0.),
            7 if warm => (
                Vec3::new(0.23, 0.086, 0.031) * (0.18 + 1.37 * brightness),
                0.,
            ),
            _ => (rubber, 0.),
        };
    }
    match name {
        "head" if surface == 3 && !warm => {
            // The opening faces +Z. Keep the face readable inside the helmet.
            if p.z > 0.12 && dye.z <= dye.y * 1.07 {
                return (Vec3::new(0.23, 0.89, 0.79) * (brightness + 0.1), 0.);
            }
            (enamel, 0.)
        }
        "head" if surface == 4 && p.z > 0.108 => (CYAN * 0.53, 0.17),
        "head" if surface == 4 => (NAVY.lerp(PETROL, brightness * 0.8), 0.),
        // The pressure valves and lamp share the helmet's metal batch. Only
        // the sea-glass lenses carry a light, even at full Surge.
        "head" if surface == 5 && dye.y > 0.6 && !warm => (CYAN * 0.64, 0.04),
        "head" if surface == 5 && warm => (brass, 0.),
        "body" if surface == 5 && !warm && p.z < 0. => (PETROL * (0.5 + brightness), 0.),
        "body" if surface == 5 && !warm && p.z > 0.31 => (CYAN * (0.16 + brightness), 0.075),
        // The sleeve, cuff and glove share rings along the forearm. Several
        // triangles at each seam use a different material but the same vertex.
        // Colour those copies from the same profile to avoid a sawtooth cuff.
        "leftFore" | "rightFore" if p.y < -0.065 && warm => (brass * 0.96, 0.),
        "leftFore" | "rightFore" if p.y < -0.055 => (rubber, 0.),
        "leftFore" | "rightFore" => (neoprene, 0.),
        "legR" | "legL" if warm && p.x.abs() > 0.1 => (CYAN * brightness, 0.05),
        "legRShin" | "legLShin" if surface == 5 && !warm => (PETROL * (0.54 + brightness), 0.),
        "legRFoot" | "legLFoot" if warm => (brass * 0.63, 0.),
        _ if surface == 5 && warm => (brass, 0.),
        _ if surface == 4 => (neoprene, 0.),
        _ if surface == 7 => (rubber, 0.),
        _ => (enamel, 0.),
    }
}

#[cfg(test)]
mod tests {
    use crate::{actor, weapon, State};

    #[test]
    fn skins_preserve_both_rigs_and_dress_the_surge_equipment() {
        for (id, skin, other) in [
            ("maracuja", "aurora", "abissal"),
            ("mergulhador", "abissal", "aurora"),
        ] {
            for original in [actor(id), weapon(id).unwrap()] {
                let mut dressed = original.clone();
                for unknown in ["", other, "future"] {
                    dressed.apply_skin(unknown);
                    for (a, b) in original.parts.iter().zip(&dressed.parts) {
                        assert_eq!(a.surface, b.surface);
                        assert_eq!(a.vertices, b.vertices);
                    }
                }
                dressed.apply_skin(skin);
                let mut lit = false;
                let mut surge = false;
                assert_eq!(original.parts.len(), dressed.parts.len());
                for (a, b) in original.parts.iter().zip(&dressed.parts) {
                    assert_eq!(a.indices, b.indices);
                    assert_eq!(a.vertices.len(), b.vertices.len());
                    if a.surge_root.is_some() {
                        assert_ne!(a.vertices, b.vertices);
                        surge = true;
                    }
                    for (v, w) in a.vertices.iter().zip(&b.vertices) {
                        assert_eq!(v[..6], w[..6]);
                        assert!(w[6..].iter().all(|c| c.is_finite() && *c >= 0.));
                        lit |= v[9..] != w[9..];
                    }
                }
                assert!(lit && surge);
                for amount in [0., 0.5, 1.] {
                    let state = State {
                        surge: amount,
                        detached_harpoon: amount == 1.,
                        attack: 0.65,
                        ..Default::default()
                    };
                    let a = original.pose(0.45, &state);
                    let b = dressed.pose(0.45, &state);
                    assert_eq!(a.emitters, b.emitters);
                    assert_eq!(a.muzzle, b.muzzle);
                    assert_eq!(a.matrices, b.matrices);
                }
            }
        }
    }
}
