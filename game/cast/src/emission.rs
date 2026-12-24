//! Emission sockets on the world and first-person sculptures. Coordinates are authored in
//! the same local frame as the geometry under each articulated rig node.
use super::*;

// External seed and pollen outlets live on their actual anatomical mounts.
// The two natural mouths already have articulated lips and need no new mesh.
const LEFT: &str = "shot-nozzle-left";
const RIGHT: &str = "shot-nozzle-right";
const CENTER: &str = "shot-nozzle-center";
const INJECTOR_LEFT: &str = "npc-injector-left";
const INJECTOR_RIGHT: &str = "npc-injector-right";
const COMPASS: &str = "npc-compass-barrel";
pub(super) const INJECTOR_BORE: Vec3 = Vec3::new(0., 0.07, 0.10);

#[derive(Clone, Copy)]
struct Outlet {
    parent: usize,
    point: Vec3,
    radius: f32,
    tint: u32,
    lip: u32,
    cup: u32,
    // Some existing fruit tips are smooth. A small visible calyx makes their
    // release point identifiable even before the plant fires.
    rest: f32,
}

pub(super) fn prepare_world_emitters(model: &mut Model) {
    if matches!(model.rig.kind, Kind::Zombie) {
        prepare_held_emitters(model);
        return;
    }
    if !matches!(model.rig.kind, Kind::Plant) {
        return;
    }
    let body = model
        .rig
        .nodes
        .iter()
        .position(|n| n.name == "plant-body")
        .unwrap();
    let outlet = |parent, point, radius, tint, lip, cup, rest| Outlet {
        parent,
        point,
        radius,
        tint,
        lip,
        cup,
        rest,
    };
    let at = |x, y, z| Vec3::new(x, y, z);
    let center =
        |point, r, tint, lip, cup, rest| vec![outlet(body, point, r, tint, lip, cup, rest)];
    let pair = |x: f32, y, z, r, tint, lip, cup, rest| {
        [-1., 1.]
            .map(|side| outlet(body, at(x * side, y, z), r, tint, lip, cup, rest))
            .to_vec()
    };
    let hinge = |anchor: Vec3, occurrence: usize| {
        model
            .rig
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                n.name == "flutter"
                    && n.parent == body as i32
                    && n.position.distance_squared(anchor) < 0.00001
            })
            .nth(occurrence)
            .expect("external emission hinge")
            .0
    };

    let mouths = match model.id.as_str() {
        "abacaxi" => pair(0.57, 0.70, 0.523, 0.057, 0xbc6938, 0xf7c65e, 0, 0.),
        "bambu" => center(at(0.51, 0.81, 0.466), 0.079, 0x75984a, 0xc7e281, 0, 0.),
        "melancia" => center(at(0.63, 0.47, 0.619), 0.060, 0xa95252, 0xf5bc86, 0, 0.),
        "lirio" => pair(0.34, 1.21, 0.366, 0.042, 0x79b6d3, 0xd3f8f5, 0, 0.),
        "orquidea" => pair(0.21, 1.26, 0.394, 0.033, 0x83bbaf, 0xdcfff0, 0, 0.),
        "cacau" => pair(0.57, 0.62, 0.436, 0.057, 0x765137, 0xe0bd79, 0, 0.),
        "hortela" => pair(0.38, 0.69, 0.326, 0.044, 0x73b68f, 0xd6f6af, 0, 0.),
        "cebola" => pair(0.50, 0.51, 0.438, 0.041, 0xa8af64, 0xd6e9a5, 0, 0.),
        // The old point lay 9 cm behind the forward popcorn lobe.
        "milho" => center(at(0.105, 1.865, 0.178), 0.043, 0xd6b35a, 0xffedb3, 0, 0.),
        "maracuja" => pair(0.63, 0.73, 0.438, 0.060, 0x658f4b, 0xe9d690, 0x5e492b, 0.74),
        // Select the front floret lip (z=0.157 in the authored asset).
        "lavanda" => vec![outlet(
            hinge(at(0., 1.54, 0.08), 0),
            at(-0.063, 0.604, 0.077),
            0.026,
            0x9b76b4,
            0xe6cef4,
            0,
            0.,
        )],
        "bananeira" => center(at(0.554, 1.101, 0.371), 0.036, 0xa46f42, 0xe0ba71, 0, 0.),
        _ => return,
    };

    let paired = mouths.len() == 2;
    for (i, mouth) in mouths.into_iter().enumerate() {
        let name = if paired {
            if i == 0 {
                LEFT
            } else {
                RIGHT
            }
        } else {
            CENTER
        };
        let node = model.rig.nodes.len();
        model.rig.nodes.push(Node {
            name: name.into(),
            parent: mouth.parent as i32,
            position: mouth.point,
            data: NodeData {
                amount: mouth.rest,
                ..Default::default()
            },
        });
        model.parts.push(outlet_mesh(node, mouth));
    }
}

fn prepare_held_emitters(model: &mut Model) {
    let (mounts, axis, radius, length, tint, rim): (&[(&str, Vec3)], _, _, _, _, _) =
        match model.id.as_str() {
            // On playable medics the guides flank the original syringe.
            "medico" => (
                &[
                    (INJECTOR_LEFT, Vec3::new(-0.056, 0.040, 0.574)),
                    (INJECTOR_RIGHT, Vec3::new(0.060, 0.040, 0.574)),
                ],
                INJECTOR_BORE,
                0.026,
                0.19,
                0x618e8d,
                0x63f4c6,
            ),
            // The compass's bronze housing forms the breech of the guide.
            "cartografo" => (
                &[(COMPASS, Vec3::new(-0.018, -0.220, 0.425))],
                Vec3::Z,
                0.038,
                0.15,
                0xa7854d,
                0xffd267,
            ),
            _ => return,
        };
    let parent = model
        .rig
        .nodes
        .iter()
        .position(|n| n.name == "rightFore")
        .unwrap();
    for &(name, tip) in mounts {
        let node = model.rig.nodes.len();
        model.rig.nodes.push(Node {
            name: name.into(),
            parent: parent as i32,
            position: tip,
            data: NodeData {
                tip: axis,
                ..Default::default()
            },
        });
        // Hollow, machined cylinders attach behind the emission point. A
        // recessed dark ring makes the physical bore readable in silhouette.
        let profile = [
            (1.12, -1., tint),
            (1.12, -0.80, tint),
            (0.91, -0.23, tint),
            (1., -0.10, rim),
            (0.89, 0., rim),
            (0.58, 0., 0x263d45),
            (0.58, -0.22, 0x263d45),
        ];
        const SIDES: usize = 20;
        let mut vertices = Vec::with_capacity(profile.len() * SIDES);
        let mut indices = Vec::new();
        let point = |row: usize, side: usize| {
            let a = 2. * PI * side as f32 / SIDES as f32;
            let (r, z, _) = profile[row];
            Vec3::new(a.cos() * r * radius, a.sin() * r * radius, z * length)
        };
        for (row, &(_, _, color)) in profile.iter().enumerate() {
            let c = linear(color);
            for k in 0..SIDES {
                let p = point(row, k);
                let radial = point(row, (k + 1) % SIDES) - point(row, (k + SIDES - 1) % SIDES);
                let axial =
                    point((row + 1).min(profile.len() - 1), k) - point(row.saturating_sub(1), k);
                let n = radial.cross(axial).normalize_or(Vec3::Z);
                vertices.push([p.x, p.y, p.z, n.x, n.y, n.z, c.x, c.y, c.z, 0., 0., 0.]);
                if row + 1 < profile.len() {
                    let a = (row * SIDES + k) as u32;
                    let b = (row * SIDES + (k + 1) % SIDES) as u32;
                    indices.extend([
                        a,
                        b,
                        a + SIDES as u32,
                        b,
                        b + SIDES as u32,
                        a + SIDES as u32,
                    ]);
                }
            }
        }
        model.parts.push(Part {
            vertices,
            indices,
            surface: 5,
            node,
            surge_root: None,
            surge_accent: true,
        });
    }
}

pub(super) fn held_emitter_pose(node: &Node, state: &State) -> Option<Mat4> {
    if !matches!(node.name.as_str(), INJECTOR_LEFT | INJECTOR_RIGHT | COMPASS) {
        return None;
    }
    // The existing horde sculptures have no extra hardware. Show the
    // attachments only when the character uses its playable ranged action.
    Some(matrix(
        node.position,
        Quat::from_rotation_arc(Vec3::Z, node.data.tip.normalize()),
        Vec3::splat(if state.ranged { 1. } else { 0.0001 }),
    ))
}

fn linear(rgb: u32) -> Vec3 {
    Vec3::from_array([16, 8, 0].map(|shift| {
        let s = ((rgb >> shift) & 255) as f32 / 255.;
        if s < 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }))
}

fn outlet_mesh(node: usize, mouth: Outlet) -> Part {
    // A shallow, lobed calyx with a recessed interior. The back of the lip
    // sits inside the fruit; only the front rim expands out on the shot.
    // Fruit that already has a coloured tip keeps it unobstructed.
    let root = linear(mouth.tint);
    let lip = linear(mouth.lip);
    let cup = linear(mouth.cup);
    let mut profile = vec![
        (0.78, -0.45, root * 0.75),
        (0.99, -0.28, root),
        (1.08, -0.04, root.lerp(lip, 0.45)),
        (0.90, 0.20, lip),
        (0.68, 0.19, lip.lerp(root, 0.28)),
        (0.54, 0.03, root * 0.75),
        (0.54, -0.21, root * 0.60),
    ];
    if mouth.cup != 0 {
        profile.extend([(0.36, 0.025, cup), (0.001, 0.025, cup)]);
    }
    const SIDES: usize = 36;
    let point = |row: usize, k: usize| {
        let (radius, h, _) = profile[row];
        let a = 2. * PI * k as f32 / SIDES as f32;
        // Fine overlapping scallops distinguish the calyx from a metal ring.
        let lobe = 1. + 0.09 * (a * 5.).cos() * f32::min(1., radius);
        Vec3::new(
            radius * lobe * a.cos(),
            radius * lobe * a.sin(),
            h + 0.055 * (a * 5.).cos() * radius,
        ) * mouth.radius
    };
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for (row, &(_, _, color)) in profile.iter().enumerate() {
        for k in 0..SIDES {
            let next = (k + 1) % SIDES;
            let prev = (k + SIDES - 1) % SIDES;
            let p = point(row, k);
            let axial =
                point((row + 1).min(profile.len() - 1), k) - point(row.saturating_sub(1), k);
            let radial = point(row, next) - point(row, prev);
            let n = radial.cross(axial).normalize_or(Vec3::Z);
            let c = color * (0.92 + 0.08 * (2. * PI * k as f32 / SIDES as f32 * 5.).cos());
            let glow = if row == 3 { c * 0.07 } else { Vec3::ZERO };
            vertices.push([
                p.x, p.y, p.z, n.x, n.y, n.z, c.x, c.y, c.z, glow.x, glow.y, glow.z,
            ]);
            if row + 1 < profile.len() {
                let a = (row * SIDES + k) as u32;
                let b = (row * SIDES + next) as u32;
                indices.extend([
                    a,
                    b,
                    a + SIDES as u32,
                    b,
                    b + SIDES as u32,
                    a + SIDES as u32,
                ]);
            }
        }
    }
    Part {
        vertices,
        indices,
        surface: 1,
        node,
        surge_root: None,
        surge_accent: false,
    }
}

pub(super) fn world_outlet_pose(node: &Node, state: &State) -> Option<Mat4> {
    let active = match node.name.as_str() {
        LEFT => state.attack_side <= 0.,
        RIGHT => state.attack_side >= 0.,
        CENTER => true,
        _ => return None,
    };
    let live = 1. - ease(state.dead);
    let charge = ease(state.windup) * f32::from(active) * live;
    let release = ease(state.attack) * f32::from(active) * live;
    let recovery = smoothstep(0.04, 0.38, state.attack)
        * (1. - smoothstep(0.38, 0.78, state.attack))
        * f32::from(active)
        * live;
    let rest = node.data.amount * live;
    let opening = (rest + (1. - rest) * (charge * 0.70).max(release)).max(0.0001);
    // Local swelling, recoil and return occur on the releasing bud, rather
    // than moving a luminous discharge independently in front of the body.
    Some(matrix(
        node.position + Vec3::Z * (0.0025 * charge - 0.006 * recovery),
        Quat::IDENTITY,
        Vec3::new(
            opening * (1. + 0.20 * release - 0.1 * recovery),
            opening * (1. + 0.11 * release - 0.15 * recovery),
            opening * (1. + 0.25 * charge - 0.18 * release),
        ),
    ))
}

impl Model {
    pub(super) fn emission(
        &self,
        globals: &[Mat4],
        state: &State,
        archer_muzzle: Option<Vec3>,
    ) -> [Vec3; 2] {
        let node = |name: &str| {
            let index = self
                .rig
                .nodes
                .iter()
                .position(|node| node.name == name)
                .expect("emitter rig node");
            globals[index]
        };
        let point = |name: &str, position: Vec3| node(name).transform_point3(position);
        let attached = |name: &str, parent: &str, anchor: Vec3, position: Vec3| {
            let index = self
                .rig
                .nodes
                .iter()
                .position(|node| {
                    node.name == name
                        && node.parent >= 0
                        && self.rig.nodes[node.parent as usize].name == parent
                        && node.position.distance_squared(anchor) < 0.00001
                })
                .expect("emitter equipment node");
            globals[index].transform_point3(position)
        };
        let both = |p| [p, p];
        let mouth = || point("expression-mouth-left", Vec3::new(0., 0., 0.009));
        let right = |x, y, z| point("rightFore", Vec3::new(x, y, z));

        match self.rig.kind {
            // The original FPS muzzle is a sightline reference. Each shot uses
            // the actual opening or tip on its own animated mount.
            Kind::Weapon | Kind::Undead if self.is_blade() => {
                both(self.rig.muzzle.map_or(Vec3::ZERO, |index| {
                    globals[index].transform_point3(Vec3::ZERO)
                }))
            }
            Kind::Weapon => {
                let throat = |x, y, z| both(point("weapon-body", Vec3::new(x, y, z)));
                let triple = [0., -1., 1.][(state.shot_index % 3) as usize];
                match self.id.as_str() {
                    "abacaxi" => throat(0., 0.036, -0.466),
                    "pimenta" => throat(0., 0.051, -0.461),
                    "bambu" => throat(0., 0.031, -0.488),
                    "melancia" => throat(0., 0.029, -0.399),
                    "lirio" => throat(0., 0.037, -0.472),
                    "orquidea" => throat(0., 0.04, -0.484),
                    "cacau" if state.form >= 0.5 => both(attached(
                        "form-1",
                        "weapon-body",
                        Vec3::new(0., 0.03, -0.185),
                        Vec3::new(0., 0., -0.27),
                    )),
                    "cacau" => {
                        let barrel = state.shot_index % 7;
                        let local = if barrel == 0 {
                            Vec3::new(0., 0., -0.483)
                        } else {
                            let angle = (barrel - 1) as f32 * PI / 3.;
                            Vec3::new(0.08346 * angle.sin(), 0.078 * angle.cos(), -0.465)
                        };
                        both(point("rotor", local))
                    }
                    "hortela" => throat(0., 0.037, -0.477),
                    "cebola" => throat(0., 0.038, -0.472),
                    "milho" => throat(
                        triple * 0.0511,
                        if triple == 0. { 0.096 } else { 0.0105 },
                        -0.45,
                    ),
                    "maracuja" => throat(0., 0.04, -0.478),
                    "coco" => throat(0., 0.025, -0.385),
                    "lavanda" => throat(0., 0.04, -0.475),
                    "bananeira" => throat(triple * 0.07221, 0.075, -0.461),
                    _ => unreachable!("plant viewmodel emission"),
                }
            }
            Kind::Undead => match self.id.as_str() {
                "cuspidor" => both(point("body", Vec3::new(0., 0.035, -0.538))),
                "mergulhador" => both(point("harpoon", Vec3::new(0., 0., -0.790))),
                "geada" => both(point("crystal", Vec3::new(0., 0., -0.186))),
                "roqueiro" => both(point("body", Vec3::new(0., 0.059, -0.704))),
                "bomba" => both(point("body", Vec3::new(0., 0.034, -0.555))),
                "apicultor" => both(point("body", Vec3::new(0., 0.055, -0.528))),
                "maquinista" if state.form >= 0.5 => both(attached(
                    "form-1",
                    "weapon-body",
                    Vec3::new(0., 0.06, -0.145),
                    Vec3::new(0., 0., -0.499),
                )),
                "maquinista" => {
                    [-0.062, 0.062].map(|x| point("steam-barrels", Vec3::new(x, 0.026, -0.498)))
                }
                "arqueiro" => {
                    // On release the held arrow is scaled away. Its nock and
                    // direction still describe the full-length projectile.
                    let arrow = node("arrow");
                    let axis = arrow.z_axis.truncate().normalize();
                    both(arrow.transform_point3(Vec3::ZERO) - axis * 0.725)
                }
                "medico" => [-0.058, 0.058].map(|x| point("body", Vec3::new(x, 0.045, -0.46))),
                "cartografo" => both(point("body", Vec3::new(0., 0.036, -0.414))),
                _ => unreachable!("undead viewmodel emission"),
            },
            Kind::Plant => {
                if matches!(self.id.as_str(), "pimenta" | "coco") {
                    return both(mouth());
                }
                if self.rig.nodes.iter().any(|n| n.name == CENTER) {
                    both(point(CENTER, Vec3::ZERO))
                } else if self.rig.nodes.iter().any(|n| n.name == LEFT) {
                    [point(LEFT, Vec3::ZERO), point(RIGHT, Vec3::ZERO)]
                } else {
                    both(Vec3::ZERO) // contact weapons
                }
            }
            Kind::Zombie => match self.id.as_str() {
                // The fitted oral cavities on the desktop sculptures are
                // shallower than the original cartoon mouths.
                "cuspidor" => both(point("expression-bite", Vec3::new(0., 0., 0.022))),
                "morcego" => both(point("expression-bite", Vec3::new(0., 0., 0.014))),
                "mergulhador" => both(right(-0.003, -0.16, 0.874)),
                "geada" | "matriarca" => both(right(-0.004, 0.54, 0.224)),
                "almirante" if state.form >= 1.5 => [-1., 1.].map(|side| {
                    attached(
                        "form-2",
                        "upper",
                        Vec3::new(side * 0.76, 0.96, -0.13),
                        Vec3::new(0., 0., 0.455),
                    )
                }),
                "almirante" => both(right(-0.018, -0.28, 0.642)),
                "apicultor" => both(right(-0.018, -0.17, 0.523)),
                "maquinista" if state.form >= 0.5 => both(attached(
                    "form-1",
                    "rightFore",
                    Vec3::new(-0.018, -0.175, 0.255),
                    Vec3::new(0., 0., 0.497 * 1.16),
                )),
                "maquinista" => [-0.068, 0.032].map(|x| {
                    attached(
                        "form-base",
                        "rightFore",
                        Vec3::ZERO,
                        Vec3::new(x, -0.175, 0.676),
                    )
                }),
                // The IK solver owns the real arrow tip even after folding
                // away the held mesh on release.
                "arqueiro" => both(archer_muzzle.expect("archer arrow tip")),
                "medico" if state.ranged => {
                    [INJECTOR_LEFT, INJECTOR_RIGHT].map(|name| point(name, Vec3::ZERO))
                }
                "cartografo" if state.ranged => both(point(COMPASS, Vec3::ZERO)),
                "ilusionista" => both(right(-0.018, 0.28, 0.174)),
                "faroleiro" if state.form >= 1.5 => both(attached(
                    "form-2",
                    "beacon",
                    Vec3::new(0., 0.01, 0.15),
                    Vec3::new(0., 0., 0.181),
                )),
                "faroleiro" if state.form >= 0.5 => [-1., 1.].map(|side| {
                    attached(
                        "form-1",
                        "upper",
                        Vec3::new(side * 0.71, 0.72, 0.),
                        Vec3::new(0., 0., 0.25),
                    )
                }),
                "faroleiro" => both(right(-0.018, -0.28, 0.584)),
                "roqueiro" => both(point("npc-guitar", Vec3::ZERO)),
                // The barrel is centred on its own node, so its release
                // point follows the hand even when the held mesh folds away.
                "bomba" => both(point("held-keg", Vec3::ZERO)),
                _ => both(Vec3::ZERO),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface_distance(model: &Model, pose: &Pose, socket: Vec3) -> f32 {
        model
            .parts
            .iter()
            .zip(&pose.matrices)
            .flat_map(|(part, transform)| {
                part.vertices.iter().map(move |v| {
                    transform
                        .transform_point3(Vec3::new(v[0], v[1], v[2]))
                        .distance_squared(socket)
                })
            })
            .fold(f32::INFINITY, f32::min)
            .sqrt()
    }

    #[test]
    fn plant_outlets_open_on_the_releasing_side_and_stay_on_the_original_surface() {
        for id in [
            "abacaxi",
            "bambu",
            "melancia",
            "lirio",
            "orquidea",
            "cacau",
            "hortela",
            "cebola",
            "milho",
            "maracuja",
            "lavanda",
            "bananeira",
        ] {
            let model = actor(id);
            let outlets: Vec<_> = model
                .parts
                .iter()
                .enumerate()
                .filter(|(_, part)| {
                    matches!(
                        model.rig.nodes[part.node].name.as_str(),
                        LEFT | RIGHT | CENTER
                    )
                })
                .map(|(i, _)| i)
                .collect();
            assert!(!outlets.is_empty(), "{id}");
            let ready = State {
                ranged: true,
                ..Default::default()
            };
            let still = model.pose(0.83, &ready);
            for side in [-1., 1.] {
                let fire = model.pose(
                    0.83,
                    &State {
                        attack: 1.,
                        attack_side: side,
                        surge: 0.8,
                        aim_pitch: 0.31,
                        ..ready
                    },
                );
                let selected = if outlets.len() == 1 {
                    outlets[0]
                } else {
                    outlets[usize::from(side > 0.)]
                };
                assert!(fire.matrices[selected].x_axis.length() > 0.9, "{id}");
                assert!(
                    fire.matrices[selected].x_axis.length()
                        > still.matrices[selected].x_axis.length(),
                    "{id}"
                );
                assert!(
                    fire.muzzle
                        .distance(fire.matrices[selected].transform_point3(Vec3::ZERO))
                        < 0.0001,
                    "{id}: release is not attached to the moving nozzle"
                );
                if outlets.len() == 2 {
                    let opposite = outlets[usize::from(side < 0.)];
                    assert!(
                        fire.matrices[selected].x_axis.length()
                            > 1.18 * fire.matrices[opposite].x_axis.length(),
                        "{id}"
                    );
                }
                // Do not let the new collar satisfy this check itself: the
                // firing socket must still lie beside the original sculpture.
                let nearest = model
                    .parts
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !outlets.contains(i))
                    .flat_map(|(i, part)| {
                        let matrix = fire.matrices[i];
                        let muzzle = fire.muzzle;
                        part.vertices.iter().map(move |v| {
                            matrix
                                .transform_point3(Vec3::from_slice(v))
                                .distance(muzzle)
                        })
                    })
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    nearest < 0.04,
                    "{id}: socket {nearest} m from original geometry"
                );
            }
        }
    }

    #[test]
    fn natural_jaws_and_contact_plants_do_not_gain_artificial_buds() {
        for id in ["pimenta", "coco", "pitaya", "vitoria", "dioneia"] {
            let model = actor(id);
            assert!(!model
                .rig
                .nodes
                .iter()
                .any(|n| matches!(n.name.as_str(), LEFT | RIGHT | CENTER)));
            let pose = model.pose(
                0.6,
                &State {
                    attack: 1.,
                    ..Default::default()
                },
            );
            assert_eq!(pose.muzzle != Vec3::ZERO, id == "pimenta" || id == "coco");
        }
    }

    #[test]
    fn world_shooters_keep_emission_attached_through_motion_and_surge() {
        let shooters = [
            "abacaxi",
            "pimenta",
            "bambu",
            "melancia",
            "lirio",
            "orquidea",
            "cacau",
            "hortela",
            "cebola",
            "milho",
            "maracuja",
            "coco",
            "lavanda",
            "bananeira",
            "cuspidor",
            "morcego",
            "mergulhador",
            "geada",
            "matriarca",
            "almirante",
            "apicultor",
            "maquinista",
            "arqueiro",
            "medico",
            "cartografo",
            "ilusionista",
            "faroleiro",
            "roqueiro",
            "bomba",
        ];
        let states = [
            State {
                ranged: true,
                ..State::default()
            },
            State {
                ranged: true,
                windup: 1.,
                movement: 0.49,
                ..State::default()
            },
            State {
                ranged: true,
                attack: 1.,
                aim_pitch: 0.27,
                surge: 1.,
                ..State::default()
            },
        ];
        for id in shooters {
            let model = actor(id);
            for state in states {
                let pose = model.pose(1.23, &state);
                for socket in pose.emitters {
                    assert!(
                        socket.is_finite() && socket.length() > 0.25,
                        "{id}: {socket:?}"
                    );
                    // The arrow is visible only when nocked, and the tip
                    // retains its launch position while the mesh folds away.
                    if id != "bomba" && (id != "arqueiro" || state.windup > 0.39) {
                        let distance = surface_distance(&model, &pose, socket);
                        assert!(
                            distance < 0.075,
                            "{id}: {socket:?} sits {distance} from its equipment"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn alternate_weapons_use_their_visible_mounts() {
        for (id, form) in [
            ("maquinista", 1.),
            ("almirante", 2.),
            ("faroleiro", 1.),
            ("faroleiro", 2.),
        ] {
            let model = actor(id);
            let state = State {
                ranged: true,
                windup: 1.,
                ..State::default()
            };
            let base = model.pose(0.9, &state);
            let changed = model.pose(0.9, &State { form, ..state });
            assert_ne!(base.emitters, changed.emitters, "{id}");
            for (side, socket) in changed.emitters.into_iter().enumerate() {
                if id == "almirante" {
                    // The newly opened broadside gun has an annular mouth.
                    // Its centre is intentionally far from the nearest vertex;
                    // check its position in the plane of the sculpted ring.
                    let sign = if side == 0 { -1. } else { 1. };
                    let mount = model
                        .rig
                        .nodes
                        .iter()
                        .position(|node| node.name == "form-2" && node.position.x * sign > 0.7)
                        .unwrap();
                    let (part, matrix) = model
                        .parts
                        .iter()
                        .zip(&changed.matrices)
                        .find(|(part, _)| {
                            model.rig.nodes[part.node].parent == mount as i32
                                && part.vertices.iter().any(|v| {
                                    (v[2] - 0.446).abs() < 0.005
                                        && Vec3::new(v[0], v[1], 0.).length() > 0.1
                                })
                        })
                        .expect("broadside gun ring");
                    let local = matrix.inverse().transform_point3(socket);
                    assert!(local.truncate().length() < 0.001 && (local.z - 0.446).abs() < 0.015);
                    for direction in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y] {
                        assert!(part.vertices.iter().any(|v| {
                            (v[2] - 0.446).abs() < 0.005
                                && Vec3::new(v[0], v[1], 0.).dot(direction) > 0.10
                        }));
                    }
                    continue;
                }
                assert!(
                    socket.is_finite() && surface_distance(&model, &changed, socket) < 0.16,
                    "{id}: {socket:?}"
                );
            }
        }
    }

    #[test]
    fn paired_world_weapons_have_distinct_mouths_during_attack() {
        let state = State {
            ranged: true,
            attack: 1.,
            surge: 1.,
            ..State::default()
        };
        for id in ["abacaxi", "cacau", "cebola", "maquinista"] {
            let pose = actor(id).pose(0.9, &state);
            assert!(pose.emitters[0].distance(pose.emitters[1]) > 0.06, "{id}");
        }
        let rifle = actor("maquinista");
        let single = rifle.pose(0.9, &State { form: 1., ..state });
        assert_eq!(single.emitters[0], single.emitters[1]);
    }

    #[test]
    fn world_pineapple_and_frost_staff_follow_their_sculpted_tips() {
        for id in ["abacaxi", "geada"] {
            let model = actor(id);
            for (pitch, yaw) in [(-0.45, 0.31), (0.0, 0.0), (0.52, -0.30)] {
                for attack in [0., 1., 0.58] {
                    let state = State {
                        attack,
                        windup: if attack == 0. { 0.91 } else { 0. },
                        ranged: true,
                        aim_pitch: pitch,
                        aim_yaw: yaw,
                        movement: 0.65,
                        surge: 1.,
                        ..State::default()
                    };
                    for side in [-1., 1.] {
                        let pose = model.pose(
                            1.1,
                            &State {
                                attack_side: side,
                                ..state
                            },
                        );
                        let distance = surface_distance(&model, &pose, pose.muzzle);
                        assert!(
                            distance < 0.01,
                            "{id} {pitch}/{yaw} {side}/{attack}: {distance}"
                        );
                        assert_eq!(pose.muzzle, pose.emitters[usize::from(side > 0.)]);
                    }
                }
            }
        }
    }

    #[test]
    fn thrown_barrel_origin_is_its_grip_center() {
        let model = actor("bomba");
        let keg = model
            .rig
            .nodes
            .iter()
            .find(|node| node.name == "held-keg")
            .expect("separate carried barrel");
        let hand = keg.parent as usize;
        assert_eq!(model.rig.nodes[hand].name, "rightFore");
        let hand_part = model
            .parts
            .iter()
            .position(|part| part.node == hand)
            .unwrap();
        for state in [
            State::default(),
            State {
                ranged: true,
                windup: 0.9,
                ..State::default()
            },
            State {
                ranged: true,
                attack: 1.,
                surge: 1.,
                ..State::default()
            },
        ] {
            let pose = model.pose(0.9, &state);
            let grip = pose.matrices[hand_part].transform_point3(keg.position);
            assert!(pose.emitters[0].distance(grip) < 0.001);
            assert_eq!(pose.emitters[0], pose.emitters[1]);
        }
    }

    #[test]
    fn first_person_shots_stay_on_the_visible_equipment() {
        for id in PLANT_IDS.into_iter().chain(UNDEAD_WEAPON_IDS) {
            let Some(model) = weapon(id) else { continue };
            if model.is_blade() || id == "arqueiro" {
                continue;
            }
            for state in [
                State::default(),
                State {
                    kick: 0.83,
                    skill: 0.61,
                    surge: 1.,
                    movement: 0.75,
                    ..State::default()
                },
                State {
                    aim: 1.,
                    reload: 0.48,
                    ..State::default()
                },
            ] {
                let pose = model.pose(0.9, &state);
                for socket in pose.emitters {
                    let distance = surface_distance(&model, &pose, socket);
                    assert!(
                        distance < 0.065,
                        "{id}: socket sits {distance} from its equipment"
                    );
                }
            }
        }
    }

    #[test]
    fn first_person_moving_tips_follow_their_own_mounts() {
        for (id, name, length) in [
            ("geada", "crystal", 0.186),
            ("mergulhador", "harpoon", 0.790),
            ("arqueiro", "arrow", 0.725),
        ] {
            let model = weapon(id).unwrap();
            let mesh = model
                .parts
                .iter()
                .position(|part| {
                    let node = &model.rig.nodes[part.node];
                    node.parent >= 0 && model.rig.nodes[node.parent as usize].name == name
                })
                .unwrap();
            for state in [
                State {
                    aim: 1.,
                    draw: 1.,
                    ..State::default()
                },
                State {
                    kick: 1.,
                    skill: 0.7,
                    ..State::default()
                },
            ] {
                let pose = model.pose(0.9, &state);
                let matrix = pose.matrices[mesh];
                let direction = if id == "arqueiro" {
                    matrix.z_axis.truncate().normalize()
                } else {
                    matrix.z_axis.truncate()
                };
                let tip = matrix.transform_point3(Vec3::ZERO) - direction * length;
                assert!(pose.muzzle.distance(tip) < 0.001, "{id}");
            }
        }
    }

    #[test]
    fn first_person_volleys_use_the_real_openings() {
        let state = State {
            aim: 1.,
            kick: 0.7,
            spin: 0.6,
            ..State::default()
        };
        for (id, count) in [("milho", 3), ("bananeira", 3), ("cacau", 7)] {
            let model = weapon(id).unwrap();
            let mut previous = Vec::new();
            for shot_index in 0..count {
                let pose = model.pose(
                    0.9,
                    &State {
                        shot_index,
                        ..state
                    },
                );
                assert!(
                    surface_distance(&model, &pose, pose.muzzle) < 0.01,
                    "{id}/{shot_index}"
                );
                assert!(
                    previous.iter().all(|p| pose.muzzle.distance(*p) > 0.035),
                    "{id}/{shot_index}"
                );
                previous.push(pose.muzzle);
            }
        }
        let model = weapon("maquinista").unwrap();
        for form in [0., 1.] {
            let left = model.pose(
                0.9,
                &State {
                    form,
                    attack_side: -1.,
                    ..state
                },
            );
            let right = model.pose(
                0.9,
                &State {
                    form,
                    attack_side: 1.,
                    ..state
                },
            );
            assert_eq!(left.muzzle, left.emitters[0]);
            assert_eq!(right.muzzle, right.emitters[1]);
            assert_eq!(left.emitters, right.emitters);
            assert_eq!(left.muzzle.distance(right.muzzle) > 0.1, form == 0.);
            assert!(surface_distance(&model, &left, left.muzzle) < 0.015);
            assert!(surface_distance(&model, &right, right.muzzle) < 0.015);
        }
        let model = weapon("cacau").unwrap();
        let alternate = model.pose(0.9, &State { form: 1., ..state });
        assert_eq!(
            alternate.muzzle,
            model
                .pose(
                    0.9,
                    &State {
                        form: 1.,
                        shot_index: 4,
                        ..state
                    }
                )
                .muzzle
        );
        assert!(surface_distance(&model, &alternate, alternate.muzzle) < 0.025);
    }

    #[test]
    fn world_contact_attacks_have_no_firing_socket() {
        let state = State {
            attack: 1.,
            ..State::default()
        };
        for id in [
            "marujo",
            "ferreiro",
            "pitaya",
            "vitoria",
            "dioneia",
            "bruto",
            "ninja",
            "sprinter",
            "medico",
            "cartografo",
        ] {
            assert_eq!(
                actor(id).pose(0.9, &state).emitters,
                [Vec3::ZERO; 2],
                "{id}"
            );
        }
    }

    #[test]
    fn playable_medic_and_cartographer_release_from_the_physical_openings() {
        for model in [
            actor("medico"),
            actor("cartografo"),
            weapon("medico").unwrap(),
            weapon("cartografo").unwrap(),
        ] {
            for attack_side in [-1., 1.] {
                let state = State {
                    ranged: true,
                    attack: 1.,
                    attack_side,
                    shot_index: u32::from(attack_side > 0.),
                    aim: 1.,
                    ..Default::default()
                };
                let pose = model.pose(0.9, &state);
                assert_eq!(pose.muzzle, pose.emitters[usize::from(attack_side > 0.)]);
                if model.id == "medico" {
                    assert!(pose.emitters[0].distance(pose.emitters[1]) > 0.075);
                } else {
                    assert_eq!(pose.emitters[0], pose.emitters[1]);
                }
                for emitter in pose.emitters {
                    assert!(surface_distance(&model, &pose, emitter) < 0.05);
                }
            }
        }
    }
}
