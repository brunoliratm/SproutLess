use super::*;
use crate::{actor, FlexMotion, State, PLANT_IDS, UNDEAD_WEAPON_IDS};

// Sudden brake, lateral cut, jump and landing while the character is firing.
// The cloth keeps its own inertia through the change of direction.
fn step(frame: usize, flex: &mut FlexMotion, id: &str) -> (f32, State) {
    let t = frame as f32 / 30.;
    let moving = (8..50).contains(&frame);
    let side = if frame < 24 { 1. } else { -1. };
    let airborne = (25..41).contains(&frame);
    let charge = |start: f32| (1. - ((frame as f32 - start) / 8.).abs()).max(0.);
    let time = t + 0.6;
    let mut state = State {
        movement: moving as u8 as f32,
        running: moving as u8 as f32,
        gait: 15. * t,
        forward: if frame < 38 { 1. } else { -0.8 },
        turn: side * charge(24.),
        strafe: if moving { side * 0.75 } else { 0. },
        motion_lag: v(-side * charge(24.), 0., charge(50.) - charge(8.)),
        airborne: airborne as u8 as f32,
        jump: if airborne {
            (33. - frame as f32) / 8.
        } else {
            0.
        },
        landing: charge(41.),
        surge: ((frame as f32 - 21.) / 12.).clamp(0., 1.),
        attack: charge(35.),
        windup: charge(18.),
        aim_pitch: 0.60 * (charge(20.) - charge(47.)),
        aim_yaw: 0.42 * (charge(39.) - charge(22.)),
        ranged: !matches!(id, "ninja" | "ferreiro" | "vitoria" | "dioneia"),
        special: charge(49.),
        shield_lift: if matches!(id, "vitoria" | "ferreiro") {
            charge(17.)
        } else {
            0.
        },
        grounded_pose: if id == "milho" { charge(60.) } else { 0. },
        glide: if id == "orquidea" { charge(33.) } else { 0. },
        ..Default::default()
    };
    state.sway = Some(flex.step(time, 1. / 30., side * t, &state, 1.));
    (time, state)
}

#[test]
fn loose_clothing_moves_without_displacing_the_seam_or_the_weapon() {
    for id in PLANT_IDS.into_iter().chain(UNDEAD_WEAPON_IDS) {
        let mut model = actor(id);
        let base = model.parts.len();
        model.apply_costume();
        assert!(model.loose_clothing && model.flexible(), "{id}");
        let mut flex = FlexMotion::default();
        let mut fixed = model.clone();
        for part in &mut fixed.parts {
            part.swing = None;
        }
        let mut moved = vec![0_f32; model.parts.len()];
        for frame in 0..74 {
            let (t, state) = step(frame, &mut flex, id);
            let pose = model.pose(t, &state);
            let rigid = fixed.pose(t, &state);
            assert_eq!(pose.muzzle, rigid.muzzle, "{id}");
            assert_eq!(pose.shield_socket, rigid.shield_socket, "{id}");
            assert_eq!(pose.emitters, rigid.emitters, "{id}");
            for (i, part) in model.parts.iter().enumerate() {
                let Some(hinge) = &part.swing else { continue };
                assert!(i >= base, "{id} part {i} overrides an original joint");
                let a = pose.matrices[i];
                let b = rigid.matrices[i];
                assert!(a.is_finite() && b.is_finite());
                assert!(
                    a.transform_point3(hinge.origin)
                        .distance(b.transform_point3(hinge.origin))
                        < 0.00001,
                    "{id} part {i} came loose"
                );
                assert!(
                    (a.determinant() - b.determinant()).abs() < 0.0001,
                    "{id} part {i} stretched"
                );
                assert!(hinge.tilt(&state).abs().cmple(hinge.limits.abs()).all());
                assert_eq!(
                    hinge.tilt(&State {
                        reduced_motion: true,
                        ..state
                    }),
                    Vec3::ZERO
                );
                assert_eq!(hinge.tilt(&State { dead: 1., ..state }), Vec3::ZERO);
                moved[i] = moved[i].max(hinge.tilt(&state).length());
            }
        }
        for (i, part) in model.parts.iter().enumerate() {
            if part.swing.is_some() {
                assert!(moved[i] > 0.005, "{id} part {i} is frozen");
            }
        }
    }
}

// The inner half can overlap a fixed mount (a sleeve, knot, or collar).
// The free end must stay clear, including when the underlying mesh deforms.
#[derive(Clone, Copy)]
struct Bounds(Vec3, Vec3);

impl Bounds {
    fn of(points: &[Vec3]) -> Self {
        Self(
            points.iter().copied().fold(Vec3::MAX, Vec3::min),
            points.iter().copied().fold(Vec3::MIN, Vec3::max),
        )
    }

    fn overlaps(self, other: Self) -> bool {
        self.0.cmple(other.1).all() && self.1.cmpge(other.0).all()
    }
}

struct Surface {
    bounds: Bounds,
    triangles: Vec<(Bounds, [Vec3; 3])>,
}

impl Surface {
    fn sample(model: &Model, pose: &crate::Pose, i: usize) -> Self {
        let mat = pose.matrices[i];
        let points: Vec<_> = pose
            .points(model, i)
            .into_iter()
            .map(|p| mat.transform_point3(p))
            .collect();
        let mut triangles = Vec::new();
        if mat.determinant().abs() > 1e-8 {
            for t in model.parts[i].indices.chunks_exact(3) {
                let tri = [t[0], t[1], t[2]].map(|idx| points[idx as usize]);
                triangles.push((Bounds::of(&tri), tri));
            }
        }
        Self {
            bounds: Bounds::of(&points),
            triangles,
        }
    }
}

#[test]
fn free_ends_clear_legs_weapons_and_deforming_meshes() {
    for id in PLANT_IDS.into_iter().chain(UNDEAD_WEAPON_IDS) {
        let mut model = actor(id);
        model.apply_costume();
        let mut flex = FlexMotion::default();
        for frame in 0..74 {
            let (t, state) = step(frame, &mut flex, id);
            check_clearance(&model, id, frame, t, &state);
        }
    }
}

#[test]
fn hems_clear_planted_feet_and_equipment_changes_in_reduced_motion() {
    for id in ["ferreiro", "arqueiro", "ninja", "cacau", "maquinista"] {
        let mut model = actor(id);
        model.apply_costume();
        let mut flex = FlexMotion::default();
        for frame in 0..74 {
            let (t, mut state) = step(frame, &mut flex, id);
            state.reduced_motion = true;
            state.step_length = 0.64;
            if let Some(feet) = model.ground_feet(t, &state) {
                state.ankles = feet.map(|foot| Some(foot.position - Z * 0.06));
            }
            let forms: &[f32] = if matches!(id, "cacau" | "maquinista") {
                &[0.5, 1.]
            } else {
                &[0.]
            };
            for &form in forms {
                state.form = form;
                check_clearance(&model, id, frame, t, &state);
            }
        }
    }
}

fn check_clearance(model: &Model, id: &str, frame: usize, t: f32, state: &State) {
    let pose = model.pose(t, state);
    let pieces: Vec<_> = (0..model.parts.len())
        .map(|i| Surface::sample(model, &pose, i))
        .collect();
    for (i, part) in model.parts.iter().enumerate() {
        let Some(hinge) = &part.swing else { continue };
        let pivot = pose.matrices[i].transform_point3(hinge.origin);
        let piece = &pieces[i];
        let radius = piece
            .triangles
            .iter()
            .flat_map(|(_, tri)| tri.iter())
            .map(|p| p.distance(pivot))
            .fold(0_f32, f32::max);
        assert!(radius > 0., "{id} empty garment {i}");
        for (j, other) in pieces.iter().enumerate() {
            if part.swing == model.parts[j].swing {
                continue;
            }
            piece.for_each_contact(other, |hit| {
                assert!(
                    hit.distance(pivot) < 0.5 * radius,
                    "{id} part {i} clips {} ({j}) at frame {frame}",
                    model.rig.nodes[model.parts[j].node].name
                );
            });
        }
    }
}

impl Surface {
    fn for_each_contact(&self, other: &Self, mut check: impl FnMut(Vec3)) {
        if !self.bounds.overlaps(other.bounds) {
            return;
        }
        // Consecutive triangles are local in the generated meshes. Reject
        // a patch at once before checking its edges against a moving leaf.
        for patch in self.triangles.chunks(24) {
            let span = patch
                .iter()
                .fold(Bounds(Vec3::MAX, Vec3::MIN), |a, (b, _)| {
                    Bounds(a.0.min(b.0), a.1.max(b.1))
                });
            if !span.overlaps(other.bounds) {
                continue;
            }
            for &(bb, b) in &other.triangles {
                if !span.overlaps(bb) {
                    continue;
                }
                for &(ba, a) in patch {
                    if !ba.overlaps(bb) {
                        continue;
                    }
                    for (edge, target) in [(a, b), (b, a)] {
                        for k in 0..3 {
                            if let Some(hit) =
                                crate::intersects_edge(edge[k], edge[(k + 1) % 3], target)
                            {
                                check(hit);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn plant_leaves_clear_the_entire_outfit_including_fixed_straps() {
    // Check the full garment, including the fixed straps on the nurse's
    // satchel. The free-end test intentionally allows overlap near a seam.
    for id in PLANT_IDS {
        let mut model = actor(id);
        let base = model.parts.len();
        model.apply_costume();
        let mut flex = FlexMotion::default();
        for frame in 0..74 {
            let (t, state) = step(frame, &mut flex, id);
            for reduced_motion in [false, true] {
                let pose = model.pose(
                    t,
                    &State {
                        reduced_motion,
                        ..state
                    },
                );
                let garments: Vec<_> = (base..model.parts.len())
                    .map(|i| Surface::sample(&model, &pose, i))
                    .collect();
                let mut tested = 0;
                for j in 0..base {
                    if pose.blade(j).is_none() {
                        continue;
                    }
                    let leaf = Surface::sample(&model, &pose, j);
                    for garment in &garments {
                        garment.for_each_contact(&leaf, |hit| {
                            panic!(
                                "{id} costume crosses leaf {j} at {hit:?}, frame {frame}, reduced={reduced_motion}"
                            );
                        });
                    }
                    tested += 1;
                }
                assert!(tested > 0 && !garments.is_empty(), "{id}");
            }
        }
    }
}

#[test]
fn mint_shoots_and_crown_clear_the_apron_and_cap() {
    // The rigid shoots and the central leaf share the uniform's joint.
    // Unlike the flexible blades, their fit is invariant in every pose.
    let mut mint = actor("hortela");
    let base = mint.parts.len();
    mint.apply_costume();
    let pose = mint.pose(0., &State::default());
    let mut checked = false;
    for i in base..mint.parts.len() {
        if mint.parts[i].swing.is_some() {
            continue;
        }
        let smock = Surface::sample(&mint, &pose, i);
        let local = pose.matrices[i].inverse();
        for j in 0..base {
            if pose.blade(j).is_some() || mint.parts[j].surge_root.is_some() {
                continue;
            }
            let stalks = Surface::sample(&mint, &pose, j);
            checked |= smock.bounds.overlaps(stalks.bounds);
            smock.for_each_contact(&stalks, |hit| {
                let p = local.transform_point3(hit);
                // The shoulders attach to the neck and the collar pins
                // extend into the central stalk. Only those seams can meet.
                let pin = p.y >= 1.024 && p.y < 1.074 && p.x.hypot(p.z - 0.151) < 0.18;
                let shoulder = (1.074..=1.247).contains(&p.y);
                assert!(
                    pin || shoulder,
                    "mint {j} crosses the cap or smock at {p:?}"
                );
            });
        }
    }
    assert!(checked);
}

#[test]
fn the_sheriffs_popcorn_opens_at_the_crown_not_through_the_hatband() {
    let mut model = actor("milho");
    model.apply_costume();
    let part = model
        .parts
        .iter()
        .find(|p| p.surge_root.is_some() && model.rig.nodes[p.node].name == "corn-head")
        .unwrap();
    let pivot = model.rig.nodes[part.node].position;
    let hat = Mat4::from_rotation_translation(Quat::from_rotation_z(-0.038), p(57, 0, 0)).inverse();
    for frame in 0..=24 {
        let deployment = crate::surge::deployment(
            Kind::Plant,
            "milho",
            "corn-head",
            part.surge_root.unwrap(),
            frame as f32 / 24.,
        );
        for vertex in &part.vertices {
            let q =
                hat.transform_point3(pivot + deployment.transform_point3(Vec3::from_slice(vertex)));
            if q.y < 1.94 {
                assert!((q.x / 0.38).hypot(q.z / 0.32) < 1., "frame {frame} {q:?}");
            }
        }
    }
}

#[test]
fn refitting_only_changes_the_motion_of_tailored_leaves_and_surge_crests() {
    for id in PLANT_IDS.into_iter().chain(UNDEAD_WEAPON_IDS) {
        for base in std::iter::once(actor(id)).chain(crate::weapon(id)) {
            let mut dressed = base.clone();
            dressed.apply_costume();
            for t in [0., 0.42, 1.] {
                let state = State {
                    surge: t,
                    form: t,
                    skill: t,
                    swing: t,
                    glide: t,
                    attack: 0.7,
                    movement: 0.65,
                    ..Default::default()
                };
                let a = base.pose(t, &state);
                let b = dressed.pose(t, &state);
                for (i, part) in base.parts.iter().enumerate() {
                    let fitted = &dressed.parts[i];
                    assert_eq!(part.node, fitted.node, "{id} part {i}");
                    let joint = &base.rig.nodes[part.node];
                    if part.surge_root != fitted.surge_root {
                        // Popcorn and crests open on the surface of the new hats.
                        assert!(matches!(
                            (id, joint.name.as_str()),
                            ("milho", "corn-head") | ("marujo" | "maquinista", "head")
                        ));
                        assert!(part.surge_root.is_some() && fitted.surge_root.is_some());
                    } else if let (Some(old), Some(new)) = (a.blade(i), b.blade(i)) {
                        // Leaf angles depend on their tips. The attachment must stay put.
                        let root = old[0].x_axis.truncate();
                        assert_eq!(root, new[0].x_axis.truncate());
                        let before = a.matrices[i].transform_point3(root);
                        let after = b.matrices[i].transform_point3(root);
                        assert!(
                            before.distance(after) < 1e-5,
                            "{id} part {i}: {before} -> {after}"
                        );
                    } else {
                        assert_eq!(a.matrices[i], b.matrices[i], "{id} part {i}");
                    }
                }
            }
        }
    }
}

fn attachment_name<'a>(model: &'a Model, part: &crate::Part) -> &'a str {
    let mut node = &model.rig.nodes[part.node];
    while node.name.is_empty() && node.parent >= 0 {
        node = &model.rig.nodes[node.parent as usize];
    }
    &node.name
}

// Flexible blades have their own comprehensive contact test. Fixed scales,
// sepals and fluttering flowers use the body mesh instead. Check the height
// occupied by the fabric, leaving the mounting seam outside that interval.
#[test]
fn foliage_stays_out_of_collars_waistbands_and_visors() {
    for (id, surface, zone) in [
        ("lirio", 1, 0.61..1.08),
        ("pitaya", 1, 0.60..1.15),
        ("vitoria", 1, 0.63..0.70),
        ("coco", 2, 1.41..1.56),
        ("bananeira", 1, 0.40..0.77),
        ("orquidea", 1, 0.45..1.24),
        ("lavanda", 1, 1.09..1.82),
    ] {
        let mut model = actor(id);
        let base = model.parts.len();
        model.apply_costume();
        let moving = matches!(id, "orquidea" | "lavanda");
        let joint = if moving { "flutter" } else { "plant-body" };
        let mut flex = FlexMotion::default();
        // The rigid parts and the garment share one transform.
        let frames = if moving { 74 } else { 1 };
        for frame in 0..frames {
            let (t, state) = step(frame, &mut flex, id);
            let pose = model.pose(t, &state);
            let mut checked = false;
            for i in base..model.parts.len() {
                if model.parts[i].swing.is_some() {
                    continue;
                }
                let garment = Surface::sample(&model, &pose, i);
                let local = pose.matrices[i].inverse();
                for (j, part) in model.parts[..base].iter().enumerate() {
                    if part.surface != surface
                        || attachment_name(&model, part) != joint
                        || pose.blade(j).is_some()
                        || part.surge_root.is_some()
                    {
                        continue;
                    }
                    let foliage = Surface::sample(&model, &pose, j);
                    checked |= garment.bounds.overlaps(foliage.bounds);
                    garment.for_each_contact(&foliage, |point| {
                        let p = local.transform_point3(point);
                        assert!(
                            !zone.contains(&p.y),
                            "{id} crosses garment at {p:?}, frame {frame}"
                        );
                    });
                }
            }
            assert!(checked, "{id} missing {joint} mesh");
        }
    }
}

#[test]
fn headgear_clears_the_animated_eyes() {
    for id in PLANT_IDS.into_iter().chain(UNDEAD_WEAPON_IDS) {
        let mut model = actor(id);
        let base = model.parts.len();
        model.apply_costume();
        let plant = PLANT_IDS.contains(&id);
        let mut flex = FlexMotion::default();
        for frame in 0..74 {
            let (t, mut state) = step(frame, &mut flex, id);
            if ![0, 18, 25, 33, 39, 47, 62, 73].contains(&frame) {
                continue;
            }
            state.hurt = if frame == 62 { 1. } else { 0. };
            state.result = match frame {
                0 => 1.,
                73 => -1.,
                _ => 0.,
            };
            let pose = model.pose(t, &state);
            let mut eyes = Vec::new();
            // The exposed brims of the Viking, Chef and Detective also have
            // to clear the brows. Wraparound masks cover them on purpose.
            for (i, part) in model.parts.iter().enumerate() {
                let name = attachment_name(&model, part);
                if name.starts_with("expression-eye-")
                    || name.starts_with("expression-lid-")
                    || name.starts_with("expression-brow-")
                    || matches!(id, "marujo" | "medico" | "cartografo")
                        && name.starts_with("expression-ridge-")
                {
                    eyes.push((name, Surface::sample(&model, &pose, i)));
                }
            }
            assert!(eyes.len() >= 2, "{id} eyes");
            for (i, part) in model.parts.iter().enumerate() {
                // Zombie helmets replace the old hat batches in place.
                if plant && i < base
                    || !plant && (model.rig.nodes[part.node].name != "head" || part.surface == 3)
                {
                    continue;
                }
                let gear = Surface::sample(&model, &pose, i);
                for (name, eye) in &eyes {
                    gear.for_each_contact(eye, |p| {
                        panic!("{id} part {i} crosses {name} at {p:?}, frame {frame}")
                    });
                }
            }
        }
    }
}
