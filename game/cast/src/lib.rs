//! Native, procedural character and first-person animation over Broto Bravo's
//! offline-converted sculptures. +Z is forward for actors; FPS models use -Z.

use flate2::read::GzDecoder;
use glam::{EulerRot, Mat4, Quat, Vec3, Vec4};
use serde::Deserialize;
use std::{f32::consts::PI, io::Read};

mod ability;
mod armamento;
mod contacts;
mod emission;
mod expression;
mod flex;
mod foliage;
mod grounded;
mod handling;
mod orchid;
mod poses;
mod riff;
mod skins;
mod wardrobe;
pub use flex::{FlexMotion, Sway};
pub use handling::weapon_side;
mod surge;
pub use surge::surge_blend;

pub const PLANT_IDS: [&str; 17] = [
    "abacaxi",
    "pimenta",
    "bambu",
    "melancia",
    "lirio",
    "orquidea",
    "cacau",
    "hortela",
    "pitaya",
    "cebola",
    "milho",
    "maracuja",
    "coco",
    "lavanda",
    "vitoria",
    "bananeira",
    "dioneia",
];
pub const ZOMBIE_IDS: [&str; 25] = [
    "marujo",
    "sprinter",
    "cuspidor",
    "escudo",
    "bruto",
    "bomba",
    "medico",
    "morcego",
    "mergulhador",
    "roqueiro",
    "ninja",
    "geada",
    "mineiro",
    "capitao",
    "almirante",
    "sucata",
    "matriarca",
    "apicultor",
    "maquinista",
    "ferreiro",
    "arqueiro",
    "cartografo",
    "ilusionista",
    "zelador",
    "faroleiro",
];
pub const UNDEAD_WEAPON_IDS: [&str; 13] = [
    "marujo",
    "cuspidor",
    "mergulhador",
    "geada",
    "roqueiro",
    "bomba",
    "apicultor",
    "maquinista",
    "ferreiro",
    "arqueiro",
    "medico",
    "cartografo",
    "ninja",
];

#[derive(Clone, Debug)]
pub struct Part {
    /// Position, normal, linear RGB and linear emissive RGB.
    pub vertices: Vec<[f32; 12]>,
    pub indices: Vec<u32>,
    /// Finish used by the native character shader.
    pub surface: u8,
    node: usize,
    surge_root: Option<Vec3>,
    surge_accent: bool,
    swing: Option<Box<wardrobe::Hinge>>,
}

#[derive(Clone, Debug)]
pub struct Model {
    pub id: String,
    pub parts: Vec<Part>,
    pub center: Vec3,
    pub size: Vec3,
    /// Height used only to fit the hero into a selection or party slot.
    pub display_height: f32,
    rig: Rig,
    idle_phase: f32,
    cape: Option<flex::Cape>,
    loose_clothing: bool,
    leaves: Vec<foliage::Leaf>,
    detachable_harpoon: Vec<usize>,
    grip: Option<armamento::Grip>,
    contacts: Option<Box<contacts::Contacts>>,
    back: Option<contacts::BackMount>,
}

/// Continuous runtime inputs. Attack, special, recoil and hurt are decaying
/// impulses; reload and dead advance from zero to one. Gait is an absolute
/// contact phase for distance-driven NPCs, an optional angle for previews and
/// weapons. Phase differentiates individual idle motions.
#[derive(Clone, Copy, Default, Debug)]
pub struct State {
    pub movement: f32,
    /// Locomotion blend, 0 for walking and 1 for a full run.
    pub running: f32,
    /// Signed turn lean and lateral travel, both in the range -1..=1.
    pub turn: f32,
    pub strafe: f32,
    /// Signed longitudinal travel, positive forwards. A nonzero step length
    /// identifies a distance-driven body, rather than a timed menu preview.
    pub forward: f32,
    /// Actual distance in metres between successive foot contacts.
    pub step_length: f32,
    /// Short-lived acceleration in actor space, used for follow-through.
    pub motion_lag: Vec3,
    pub sway: Option<Sway>,
    /// Horizontal forced-motion reaction in actor space, with a peak magnitude
    /// of one. It follows the displacement and may reverse briefly as it settles.
    pub impulse: Vec3,
    /// Horizontal ankle goals in actor space (metres), supplied by the scene
    /// when a shoe is planted. Previews and airborne characters use free IK.
    pub ankles: [Option<Vec3>; 2],
    /// Attack preparation advances from zero towards one before contact.
    pub windup: f32,
    /// Stem reach goal in actor space. An evaded bite still needs a return path.
    pub bite_point: Option<Vec3>,
    pub bite_missed: bool,
    /// Continuous progress through equipment changes or the two boss thresholds.
    pub form: f32,
    /// Visual growth of an earned, temporary Surge, independently of form.
    pub surge: f32,
    pub attack: f32,
    /// Alternate unarmed and paired-weapon strikes between sides.
    pub attack_side: f32,
    /// Number of the released shot, used by viewmodels with several mouths.
    pub shot_index: u32,
    /// NPCs with ranged attacks.
    pub ranged: bool,
    /// A normally ranged boss has committed to a close strike.
    pub boss_melee: bool,
    pub combo_step: u8,
    pub catch_breath: f32,
    pub special: f32,
    /// Popcorn charge progress and the short elastic release of the burst.
    /// Charge of the shell or steam valve, applied only to their material.
    pub equipment_charge: f32,
    pub pop_load: f32,
    pub pop_burst: f32,
    /// Weight of a grounded pose and fixed footing relative to live aim.
    pub shield_lift: f32,
    pub grounded_pose: f32,
    pub base_turn: f32,
    /// Orchid's deployed leaves during the glide.
    pub glide: f32,
    /// Attenuates secondary wind motion without suppressing gameplay poses.
    pub reduced_motion: bool,
    /// Cable tension and the direction towards the anchoring point in actor space.
    pub tow: f32,
    pub tow_yaw: f32,
    /// Named ability phase and its progress from zero to one.
    pub ability_pose: Option<(&'static str, f32)>,
    /// The physical spear is currently rendered by the tether effect.
    pub detached_harpoon: bool,
    pub hurt: f32,
    /// -1 for disappointment, +1 for celebration. Zero during combat.
    pub result: f32,
    pub dead: f32,
    pub kick: f32,
    /// Time remaining in the fret and picking movement, normalized to 1..0.
    pub pluck: f32,
    /// Viewmodel swing. One is the actual contact frame, two is recovery.
    pub swing: f32,
    pub melee: bool,
    pub draw: f32,
    pub aim: f32,
    /// NPC sightline relative to the actor, positive towards +Y and +X.
    pub aim_pitch: f32,
    pub aim_yaw: f32,
    pub sprint: f32,
    pub skill: f32,
    pub reload: f32,
    pub sway_x: f32,
    pub sway_y: f32,
    pub phase: f32,
    pub gait: f32,
    /// Signed vertical motion, from full descent (-1) to full ascent (1).
    pub jump: f32,
    /// A grounded actor's flight envelope, including the apex at zero speed.
    pub airborne: f32,
    /// Intensity of the contact and recovery from a landing, from 0 to 1.
    pub landing: f32,
    pub spin: f32,
}

pub struct Pose {
    blades: Vec<foliage::BladePose>,
    fabric: Vec<flex::Fabric>,
    pub matrices: Vec<Mat4>,
    pub muzzle: Vec3,
    pub emitters: [Vec3; 2],
    pub keg_rotation: Option<Quat>,
    pub shield_socket: Option<Vec3>,
    pub surge: f32,
    pub equipment_charge: f32,
    pub popcorn_glow: f32,
}

#[derive(Clone, Debug, Deserialize)]
struct Rig {
    kind: Kind,
    nodes: Vec<Node>,
    muzzle: Option<usize>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Plant,
    Zombie,
    Weapon,
    Undead,
}

#[derive(Clone, Debug, Deserialize)]
struct Node {
    name: String,
    parent: i32,
    position: Vec3,
    data: NodeData,
}

#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct NodeData {
    tip: Vec3,
    fold: Vec3,
    phase: f32,
    amount: f32,
    frequency: f32,
    height: f32,
    big: bool,
    ghost: bool,
    wings: bool,
    stance: [f32; 6],
    weapon_pose: [f32; 6],
}

#[derive(Deserialize)]
struct Metadata {
    id: String,
    center: Vec3,
    size: Vec3,
    parts: Vec<PackedPart>,
    #[serde(flatten)]
    rig: Rig,
}

#[derive(Deserialize)]
struct PackedPart {
    count: usize,
    indices: usize,
    wide: bool,
    emissive: [f32; 3],
    #[serde(default)]
    surface: u8,
    node: usize,
}

pub fn unpack(asset: &[u8]) -> Model {
    // Assets generated by export.mjs are decompressed only upon explicit
    // construction of this model.
    let mut bytes = Vec::new();
    GzDecoder::new(asset)
        .read_to_end(&mut bytes)
        .expect("embedded cast gzip");
    let end = 4 + u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    let meta: Metadata = serde_json::from_slice(&bytes[4..end]).expect("embedded cast metadata");
    let mut offset = end;
    let linear = std::array::from_fn::<_, 256, _>(|i| {
        let s = i as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    });
    let mut parts = Vec::with_capacity(meta.parts.len());
    for part in &meta.parts {
        let vertex_end = offset + part.count * 12;
        let vertices = bytes[offset..vertex_end]
            .chunks_exact(12)
            .map(|v| {
                let position = |i| i16::from_le_bytes([v[i], v[i + 1]]) as f32 / 8192.0;
                let n = Vec3::new(v[6] as i8 as f32, v[7] as i8 as f32, v[8] as i8 as f32)
                    .try_normalize()
                    .unwrap_or(Vec3::Y);
                [
                    position(0),
                    position(2),
                    position(4),
                    n.x,
                    n.y,
                    n.z,
                    linear[v[9] as usize],
                    linear[v[10] as usize],
                    linear[v[11] as usize],
                    part.emissive[0],
                    part.emissive[1],
                    part.emissive[2],
                ]
            })
            .collect();
        offset = vertex_end;
        let width = if part.wide { 4 } else { 2 };
        let index_end = offset + part.indices * width;
        let indices = bytes[offset..index_end]
            .chunks_exact(width)
            .map(|v| {
                if part.wide {
                    u32::from_le_bytes(v.try_into().unwrap())
                } else {
                    u16::from_le_bytes(v.try_into().unwrap()) as u32
                }
            })
            .collect();
        offset = index_end;
        parts.push(Part {
            vertices,
            indices,
            surface: part.surface,
            node: part.node,
            surge_root: None,
            surge_accent: false,
            swing: None,
        });
    }
    assert_eq!(offset, bytes.len(), "embedded asset length");
    let mut model = Model {
        cape: None,
        loose_clothing: false,
        leaves: Vec::new(),
        detachable_harpoon: Vec::new(),
        grip: None,
        contacts: None,
        back: None,
        idle_phase: meta.id.bytes().map(f32::from).sum::<f32>() * 0.037,
        id: meta.id,
        parts,
        center: meta.center,
        size: meta.size,
        display_height: meta.size.y,
        rig: meta.rig,
    };
    surge::prepare(&mut model);
    emission::prepare_world_emitters(&mut model);
    orchid::prepare(&mut model);
    poses::prepare_harpoon(&mut model);
    model.grip = armamento::Grip::find(&model);
    model.contacts = contacts::Contacts::find(&model).map(Box::new);
    model.back = contacts::BackMount::find(&model);
    model.cape = flex::Cape::new(&model);
    model.leaves = model.leaves();
    model
}

#[cfg(any(not(target_arch = "wasm32"), test))]
macro_rules! asset {
    ($kind:literal, $id:literal) => {
        include_bytes!(concat!("../assets/", $kind, "-", $id, ".bin.gz"))
    };
}

#[cfg(any(not(target_arch = "wasm32"), test))]
pub fn actor(id: &str) -> Model {
    let bytes: &[u8] = match id {
        "abacaxi" => asset!("plant", "abacaxi"),
        "pimenta" => asset!("plant", "pimenta"),
        "bambu" => asset!("plant", "bambu"),
        "melancia" => asset!("plant", "melancia"),
        "lirio" => asset!("plant", "lirio"),
        "orquidea" => asset!("plant", "orquidea"),
        "cacau" => asset!("plant", "cacau"),
        "hortela" => asset!("plant", "hortela"),
        "pitaya" => asset!("plant", "pitaya"),
        "cebola" => asset!("plant", "cebola"),
        "milho" => asset!("plant", "milho"),
        "maracuja" => asset!("plant", "maracuja"),
        "coco" => asset!("plant", "coco"),
        "lavanda" => asset!("plant", "lavanda"),
        "vitoria" => asset!("plant", "vitoria"),
        "bananeira" => asset!("plant", "bananeira"),
        "dioneia" => asset!("plant", "dioneia"),
        "sprinter" => asset!("zombie", "sprinter"),
        "cuspidor" => asset!("zombie", "cuspidor"),
        "escudo" => asset!("zombie", "escudo"),
        "bruto" => asset!("zombie", "bruto"),
        "bomba" => asset!("zombie", "bomba"),
        "medico" => asset!("zombie", "medico"),
        "morcego" => asset!("zombie", "morcego"),
        "mergulhador" => asset!("zombie", "mergulhador"),
        "roqueiro" => asset!("zombie", "roqueiro"),
        "ninja" => asset!("zombie", "ninja"),
        "geada" => asset!("zombie", "geada"),
        "mineiro" => asset!("zombie", "mineiro"),
        "capitao" => asset!("zombie", "capitao"),
        "almirante" => asset!("zombie", "almirante"),
        "sucata" => asset!("zombie", "sucata"),
        "matriarca" => asset!("zombie", "matriarca"),
        "apicultor" => asset!("zombie", "apicultor"),
        "maquinista" => asset!("zombie", "maquinista"),
        "ferreiro" => asset!("zombie", "ferreiro"),
        "arqueiro" => asset!("zombie", "arqueiro"),
        "cartografo" => asset!("zombie", "cartografo"),
        "ilusionista" => asset!("zombie", "ilusionista"),
        "zelador" => asset!("zombie", "zelador"),
        "faroleiro" => asset!("zombie", "faroleiro"),
        _ => asset!("zombie", "marujo"),
    };
    unpack(bytes)
}

/// Some attacks come from the body and have no separate first-person model.
#[cfg(any(not(target_arch = "wasm32"), test))]
pub fn weapon(id: &str) -> Option<Model> {
    let bytes: &[u8] = match id {
        "abacaxi" => asset!("weapon", "abacaxi"),
        "pimenta" => asset!("weapon", "pimenta"),
        "bambu" => asset!("weapon", "bambu"),
        "melancia" => asset!("weapon", "melancia"),
        "lirio" => asset!("weapon", "lirio"),
        "orquidea" => asset!("weapon", "orquidea"),
        "cacau" => asset!("weapon", "cacau"),
        "hortela" => asset!("weapon", "hortela"),
        "pitaya" => asset!("weapon", "pitaya"),
        "cebola" => asset!("weapon", "cebola"),
        "milho" => asset!("weapon", "milho"),
        "maracuja" => asset!("weapon", "maracuja"),
        "coco" => asset!("weapon", "coco"),
        "lavanda" => asset!("weapon", "lavanda"),
        "vitoria" => asset!("weapon", "vitoria"),
        "bananeira" => asset!("weapon", "bananeira"),
        "dioneia" => return None,
        "cuspidor" => asset!("undead", "cuspidor"),
        "mergulhador" => asset!("undead", "mergulhador"),
        "geada" => asset!("undead", "geada"),
        "roqueiro" => asset!("undead", "roqueiro"),
        "bomba" => asset!("undead", "bomba"),
        "apicultor" => asset!("undead", "apicultor"),
        "maquinista" => asset!("undead", "maquinista"),
        "ferreiro" => asset!("undead", "ferreiro"),
        "arqueiro" => asset!("undead", "arqueiro"),
        "medico" => asset!("undead", "medico"),
        "cartografo" => asset!("undead", "cartografo"),
        "ninja" => asset!("undead", "ninja"),
        _ => asset!("undead", "marujo"),
    };
    Some(unpack(bytes))
}

fn smoothstep(start: f32, end: f32, x: f32) -> f32 {
    let t = ((x - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn ease(x: f32) -> f32 {
    smoothstep(0.0, 1.0, x)
}

fn rotation(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_euler(EulerRot::XYZ, x, y, z)
}

fn trap_reach(state: &State) -> f32 {
    let hold = if state.bite_missed { 1. } else { 0.66 };
    smoothstep(0.18, 0.96, state.windup).max(smoothstep(0.12, hold, state.attack))
}

// The stem bends between the planted rosette and the jaw socket. The
// crown, face and both hinges share one rigid frame at the end of it.
fn trap_lunge(body: Mat4, hinge: Vec3, target: Vec3, state: &State) -> Mat4 {
    let reach = trap_reach(state);
    let flat = Vec3::new(target.x, 0., target.z);
    let forward = flat.normalize_or(Vec3::Z);
    let yaw = Quat::from_rotation_y(forward.x.atan2(forward.z));
    let distance = flat.length();
    // Reserve the last stretch of the stem for a confirmed catch. Otherwise
    // the teeth can envelop an opponent who just escaped the 2.8 m limit.
    let catch = if state.bite_missed || state.windup > 0. {
        0.
    } else {
        smoothstep(0., 0.14, 1. - state.attack)
    };
    let throat = (distance - 1.12).clamp(0.05, 0.87 + 0.79 * catch);
    let height = target.y.clamp(0.70, 1.65);
    let pitch = 0.22
        - (target.y - height)
            .atan2(distance - throat)
            .clamp(-0.64, 0.64);
    let goal = forward * throat + Vec3::Y * height;
    let socket = body.transform_point3(hinge).lerp(goal, reach);
    let (scale, rest, _) = body.to_scale_rotation_translation();
    let turn = rest
        .normalize()
        .slerp(yaw * Quat::from_rotation_x(pitch), reach);
    let head = matrix(socket, turn, scale.lerp(Vec3::ONE, reach)) * Mat4::from_translation(-hinge);
    body.inverse() * head
}

fn trap_jaw_pose(node: &Node, time: f32, state: &State) -> Mat4 {
    let rest = 0.29 + 0.055 * (time * 2.6 + state.phase).sin();
    // The stem lunges before the leaves close. Let the opposing cilia
    // interlock, hold the catch for a beat, then peel the leaves apart.
    let open = smoothstep(0., 0.58, state.windup);
    let snap = smoothstep(0.72, 1., state.windup).max(smoothstep(0.20, 0.73, state.attack));
    let ready = rest - (rest + 0.15) * open;
    // A caught torso holds the valves apart. An empty snap shuts fully.
    let aimed = state.bite_point.is_some();
    let stop = if !aimed {
        0.87
    } else if state.bite_missed {
        0.63 + 0.24 * smoothstep(0., 0.17, 1. - state.attack)
    } else {
        0.63
    };
    let fold = ready + (stop - ready) * snap.max(smoothstep(0., 0.55, state.grounded_pose));
    // Counter the forward tilt of the stem at the hinge so the mouth
    // reaches the torso instead of folding down towards the ground.
    let reach = trap_reach(state);
    let aim = if aimed { 0. } else { reach };
    let pitch = node.data.fold.x * fold - aim * (0.18 + 0.42 * state.aim_pitch.clamp(-0.7, 0.7));
    let yaw = aim * state.aim_yaw.clamp(-0.45, 0.45);
    // Both leaves have their resting angles baked into the mesh. Stretch
    // the entire hinge plane to preserve those angles and the cilia spacing.
    let extension = if aimed {
        0.46
    } else if state.reduced_motion {
        0.
    } else {
        0.24
    };
    let length = 1. + extension * reach;
    matrix(
        node.position,
        Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch),
        Vec3::new(1., length, length),
    )
}

fn matrix(translation: Vec3, orientation: Quat, scale: Vec3) -> Mat4 {
    Mat4::from_scale_rotation_translation(scale, orientation, translation)
}

/// Amplitude and phase are evaluated independently of rendering frame rate.
fn gait_angle(time: f32, state: &State, cadence: f32) -> f32 {
    if state.step_length > 0.0 {
        state.gait
    } else if state.gait != 0.0 {
        state.gait + state.phase
    } else {
        time * cadence + state.phase
    }
}

/// Default the actor previews to forward movement, while NPCs provide their
/// measured direction even when turning on the spot.
fn travel_direction(state: &State) -> Vec3 {
    if state.step_length <= 0.0 && state.forward == 0.0 {
        let side = state.strafe.clamp(-1.0, 1.0);
        Vec3::new(side, 0.0, (1.0 - side * side).sqrt())
    } else {
        Vec3::new(state.strafe, 0.0, state.forward).clamp_length_max(1.0)
    }
}

#[derive(Clone, Copy)]
struct FootCycle {
    reach: f32,
    lift: f32,
    pitch: f32,
    swing: f32,
}

/// One complete cycle in chronological order. The foot moves at constant
/// speed through the contact interval, matching the distance-driven gait.
/// The returning foot follows through the end of the stride before swinging
/// forward. Both its horizontal velocity and height meet the ground
/// smoothly at the two contact boundaries.
fn foot_cycle(gait: f32, duty: f32, right: bool) -> FootCycle {
    let cycle = (gait / (2.0 * PI) + if right { 0.0 } else { 0.5 }).rem_euclid(1.0);
    if cycle < duty {
        let p = cycle / duty;
        let heel = 1.0 - smoothstep(0.0, 0.20, p);
        let toe = smoothstep(0.70, 1.0, p);
        FootCycle {
            reach: 1.0 - 2.0 * p,
            lift: 0.0,
            pitch: -0.24 * heel + 0.36 * toe,
            swing: 0.0,
        }
    } else {
        let p = (cycle - duty) / (1.0 - duty);
        // Match the rearward velocity of the support phase at toe-off and
        // heel-strike. Limit the follow-through to a short part of the swing,
        // especially in a run, so the leg never has to overextend far.
        let contact_speed = 2.0 * (1.0 - duty) / duty;
        let edge = p.min(1.0 - p);
        let settle = (0.28 / contact_speed).min(0.20);
        let follow = contact_speed * edge * (1.0 - smoothstep(0.0, settle, edge));
        let reach = 2.0 * ease(p) - 1.0 + if p < 0.5 { -follow } else { follow };
        FootCycle {
            reach,
            lift: (PI * p).sin().powi(2),
            pitch: 0.36 * (1.0 - smoothstep(0.0, 0.5, p)) - 0.24 * smoothstep(0.55, 1.0, p),
            swing: p,
        }
    }
}

/// The nominal ankle placement and flight progress of a grounded shoe.
#[derive(Clone, Copy)]
pub struct FootContact {
    pub position: Vec3,
    pub swing: f32,
}

#[derive(Clone, Copy)]
struct ZombieGait {
    airborne: f32,
    movement: f32,
    running: f32,
    travel: Vec3,
    turn: f32,
    gait: f32,
    extent: f32,
    right_step: FootCycle,
    left_step: FootCycle,
}

impl ZombieGait {
    fn new(time: f32, state: &State, data: &NodeData, agile: bool) -> Self {
        let airborne = if data.wings {
            0.0
        } else {
            state
                .airborne
                .clamp(0.0, 1.0)
                .max(state.jump.abs().min(1.0))
        };
        let movement = state.movement.clamp(0.0, 1.0) * (1.0 - airborne);
        let travel = travel_direction(state);
        let running = ease(state.running) * movement * travel.z.max(0.0);
        let turn = state.turn.clamp(-1.0, 1.0) * (1.0 - airborne);
        let base_rate = if agile {
            8.5
        } else if data.big {
            5.4
        } else {
            6.8
        };
        let gait = gait_angle(time, state, base_rate * (1.0 + 0.66 * running));
        let duty_walk = if data.big { 0.66 } else { 0.60 };
        // Long running steps spend less time on the ground; retreating
        // maintains support for longer instead of playing a run backwards.
        let contact_distance = 0.64 * duty_walk * (1.0 - running) + 1.47 * 0.29 * running;
        let retreat = (-travel.z * movement).max(0.0);
        let mut duty = contact_distance / (0.64 + 0.83 * running) + 0.08 * retreat;
        let extent = if state.step_length > 0.0 {
            // Shorten support, not just ankle displacement. Otherwise the
            // inside boot hits the other leg and skates until toe-off.
            // At takeoff the boot starts under the hip, not at the front
            // of a full stride. Release it earlier while the body leans in.
            let reach = (0.37 - 0.18 * travel.x.abs()) * travel.length().max(0.35);
            let length = state.step_length / (data.height * 0.5);
            duty = duty.min(reach / length);
            length * duty
        } else if data.big {
            0.18 + 0.12 * running
        } else {
            0.22 + 0.15 * running
        } * movement;
        Self {
            airborne,
            movement,
            running,
            travel,
            turn,
            gait,
            extent,
            right_step: foot_cycle(gait, duty, true),
            left_step: foot_cycle(gait, duty, false),
        }
    }

    fn horizontal_target(&self, hip_x: f32, sign: f32, step: FootCycle) -> Vec3 {
        let strafe = self.travel.x * self.movement;
        let mut target = Vec3::new(
            hip_x + sign * (0.026 + 0.07 * strafe.abs()),
            0.0,
            0.025 + sign * 0.04 * strafe.abs(),
        );
        target += self.travel * (self.extent * step.reach);
        target = Quat::from_rotation_y(self.turn * 0.22 * step.reach) * target;
        // Prevent crossing the legs during lateral steps.
        target.x = sign * (sign * target.x).max(0.049);
        target
    }
}

#[derive(Clone, Copy, Default)]
struct AttackFrame {
    torso: Vec3,
    head: Vec3,
    head_forward: f32,
    // Shoulder pitch, yaw, roll and elbow flexion.
    right: Vec4,
    left: Vec4,
}

impl AttackFrame {
    fn new(
        torso: [f32; 3],
        head: [f32; 3],
        head_forward: f32,
        right: [f32; 4],
        left: [f32; 4],
    ) -> Self {
        Self {
            torso: Vec3::from_array(torso),
            head: Vec3::from_array(head),
            head_forward,
            right: Vec4::from_array(right),
            left: Vec4::from_array(left),
        }
    }

    fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            torso: self.torso.lerp(other.torso, t),
            head: self.head.lerp(other.head, t),
            head_forward: self.head_forward + (other.head_forward - self.head_forward) * t,
            right: self.right.lerp(other.right, t),
            left: self.left.lerp(other.left, t),
        }
    }

    fn mirrored(self) -> Self {
        Self {
            torso: self.torso * Vec3::new(1., -1., -1.),
            head: self.head * Vec3::new(1., -1., -1.),
            head_forward: self.head_forward,
            right: self.left * Vec4::new(1., -1., -1., 1.),
            left: self.right * Vec4::new(1., -1., -1., 1.),
        }
    }
}

/// Stance and contact key poses in the original sculpture's joint axes.
/// The anticipation follows the simulation's countdown; only a real attack
/// impulse can trigger recoil or hold the extended strike during recovery.
fn zombie_attack(id: &str, state: &State) -> (AttackFrame, f32) {
    if let Some(action) = poses::ability_frame(id, state) {
        return (action.frame, action.weight);
    }
    let wind = state.windup.clamp(0., 1.);
    let impact = state.attack.clamp(0., 1.);
    let breath = state.catch_breath.clamp(0., 1.);
    if wind <= 0. && impact <= 0. && breath <= 0.0001 {
        return (AttackFrame::default(), 0.);
    }
    let ranged = !state.boss_melee
        && !matches!(id, "marujo" | "ferreiro" | "ninja")
        && (state.ranged
            || matches!(
                id,
                "cuspidor"
                    | "morcego"
                    | "mergulhador"
                    | "geada"
                    | "almirante"
                    | "matriarca"
                    | "apicultor"
                    | "arqueiro"
                    | "ilusionista"
                    | "faroleiro"
            ));
    let frame = AttackFrame::new;
    let (ready, contact) = match (id, ranged) {
        // Spitting has its own head and shoulder impulse, with the vial held
        // clear of the face.
        ("cuspidor", _) => (
            frame(
                [-0.22, 0.06, 0.0],
                [-0.24, -0.04, 0.0],
                -0.055,
                [-0.37, 0.12, 0.24, -1.18],
                [-0.25, -0.08, -0.48, -0.60],
            ),
            frame(
                [0.41, -0.04, 0.0],
                [-0.12, 0.03, 0.0],
                0.075,
                [-0.62, 0.04, 0.28, -0.64],
                [-0.94, 0.06, -0.55, -0.20],
            ),
        ),
        ("morcego", _) => (
            frame(
                [-0.17, 0.0, 0.0],
                [-0.28, 0.0, 0.0],
                -0.04,
                [-0.49, 0.02, 0.68, -0.77],
                [-0.49, -0.02, -0.68, -0.77],
            ),
            frame(
                [0.56, 0.0, 0.0],
                [-0.22, 0.0, 0.0],
                0.065,
                [-0.25, 0.06, 0.85, -0.17],
                [-0.25, -0.06, -0.85, -0.17],
            ),
        ),
        ("arqueiro", _) => (
            frame(
                [-0.03, 0.68, -0.03],
                [0.03, -0.59, 0.0],
                0.0,
                [-0.55, -0.46, 0.58, -1.58],
                [-0.92, 0.18, -0.62, -0.27],
            ),
            frame(
                [-0.12, 0.78, -0.02],
                [0.02, -0.68, 0.0],
                0.0,
                [0.17, -0.43, 0.88, -1.24],
                [-0.98, 0.19, -0.64, -0.15],
            ),
        ),
        ("medico", true) => (
            frame(
                [0.015, -0.12, 0.01],
                [-0.04, 0.075, 0.0],
                0.0,
                [-1.12, 0.05, 0.24, -0.48],
                [-0.46, -0.04, -0.34, -0.72],
            ),
            frame(
                [-0.025, -0.085, 0.025],
                [-0.041, 0.043, 0.0],
                0.0,
                [-1.04, 0.04, 0.27, -0.57],
                [-0.40, -0.04, -0.34, -0.70],
            ),
        ),
        ("cartografo", true) => (
            frame(
                [0.02, -0.17, 0.01],
                [-0.06, 0.10, 0.0],
                0.01,
                [-1.30, 0.03, 0.25, -0.36],
                [-0.40, 0.02, -0.42, -0.85],
            ),
            frame(
                [-0.018, -0.13, 0.015],
                [-0.04, 0.075, 0.0],
                0.0,
                [-1.21, 0.04, 0.28, -0.46],
                [-0.38, 0.02, -0.40, -0.82],
            ),
        ),
        ("geada", _) => (
            frame(
                [-0.12, 0.24, -0.05],
                [-0.12, -0.18, 0.0],
                -0.02,
                [-0.46, -0.15, 0.46, -1.16],
                [-0.82, 0.12, -0.40, -0.90],
            ),
            frame(
                [0.26, -0.34, 0.03],
                [-0.14, 0.27, 0.0],
                0.032,
                [0.37, -0.20, 0.32, -0.08],
                [-1.26, 0.08, -0.42, -0.14],
            ),
        ),
        // Wind back from the first sweep. The cannon stays on the same
        // arm even as the torso turns through the opposite arc.
        ("almirante", false) if state.combo_step == 2 => (
            frame(
                [0.04, -0.67, 0.18],
                [-0.08, 0.48, -0.06],
                -0.024,
                [-0.90, -0.26, 0.12, -0.42],
                [0.19, 0.09, -0.71, -0.50],
            ),
            frame(
                [0.36, 0.71, -0.09],
                [-0.20, -0.47, 0.07],
                0.062,
                [-1.06, 0.29, 0.87, -0.21],
                [-0.46, 0.17, -0.24, -0.95],
            ),
        ),
        // A leading punch on the charge, both fists for the follow-up.
        ("sucata", false) if state.combo_step == 1 => (
            frame(
                [-0.08, 0.42, 0.06],
                [-0.13, -0.29, 0.],
                -0.02,
                [-1.84, 0.13, 0.81, -0.56],
                [-0.42, 0.08, -0.58, -0.64],
            ),
            frame(
                [0.66, -0.36, -0.10],
                [-0.29, 0.21, 0.09],
                0.07,
                [-0.90, 0.13, 0.23, -0.10],
                [0.10, -0.12, -0.77, -0.48],
            ),
        ),
        // The queen opens both palms to fan the second crystal crown.
        ("matriarca", false) if state.combo_step == 2 => (
            frame(
                [-0.25, -0.10, 0.02],
                [-0.03, 0.12, 0.02],
                -0.045,
                [-1.62, 0.15, 0.44, -0.57],
                [-1.62, -0.15, -0.44, -0.57],
            ),
            frame(
                [0.35, 0.16, -0.04],
                [-0.19, -0.10, 0.02],
                0.04,
                [-0.72, 0.33, 1.04, -0.12],
                [-0.78, -0.31, -1.01, -0.17],
            ),
        ),
        // Tuck the lantern in low, then drive it up for the return thrust.
        ("faroleiro", false) if state.combo_step == 2 => (
            frame(
                [0.42, -0.18, 0.13],
                [-0.25, 0.11, 0.],
                -0.024,
                [-0.26, 0.12, 0.18, -1.06],
                [-0.82, 0.14, -0.63, -0.79],
            ),
            frame(
                [0.24, 0.40, -0.12],
                [-0.20, -0.31, 0.06],
                0.071,
                [-1.61, 0.02, 0.32, -0.09],
                [0.54, -0.06, -0.76, -0.50],
            ),
        ),
        // Wide cannon sweep. Turn the shoulders before the barrel leads.
        ("almirante", false) => (
            frame(
                [-0.16, 0.80, -0.14],
                [-0.08, -0.57, 0.0],
                -0.04,
                [-0.31, 0.45, 0.96, -0.34],
                [-0.80, -0.07, -0.45, -0.87],
            ),
            frame(
                [0.31, -0.73, 0.12],
                [-0.16, 0.53, 0.0],
                0.06,
                [-0.84, 0.24, 0.06, -0.08],
                [0.32, 0.03, -0.61, -0.48],
            ),
        ),
        // Both fists descend together to launch the low ground wave.
        ("sucata", false) if state.boss_melee => (
            frame(
                [-0.21, 0., 0.],
                [-0.05, 0., 0.],
                -0.034,
                [-2.53, -0.10, 0.65, -0.64],
                [-2.53, 0.10, -0.65, -0.64],
            ),
            frame(
                [0.81, 0., 0.],
                [-0.39, 0., 0.],
                0.06,
                [-1.04, 0.16, 0.14, -0.09],
                [-1.04, -0.16, -0.14, -0.09],
            ),
        ),
        // Raise the crystal, then plant it with a pronounced forward bow.
        ("matriarca", false) => (
            frame(
                [-0.18, 0.26, -0.10],
                [-0.04, -0.19, 0.12],
                -0.032,
                [-1.24, -0.22, 0.76, -0.85],
                [-0.95, 0.17, -0.86, -0.68],
            ),
            frame(
                [0.55, -0.48, 0.13],
                [-0.26, 0.33, -0.09],
                0.05,
                [-0.45, -0.05, 0.21, -0.04],
                [-1.65, 0.15, -0.53, -0.15],
            ),
        ),
        // A narrow, straight lunge with the light, free hand pulled back.
        ("faroleiro", false) => (
            frame(
                [0.03, 0.42, -0.08],
                [0.02, -0.36, 0.06],
                -0.045,
                [0.70, -0.14, 0.39, -1.59],
                [-1.20, 0.03, -0.32, -0.37],
            ),
            frame(
                [0.52, -0.45, 0.08],
                [-0.24, 0.31, 0.0],
                0.066,
                [-1.38, -0.17, 0.08, -0.05],
                [0.52, 0.05, -0.65, -0.31],
            ),
        ),
        ("matriarca", true) => (
            frame(
                [-0.17, 0.24, -0.04],
                [-0.08, -0.18, 0.0],
                -0.025,
                [-0.54, -0.22, 0.63, -1.14],
                [-1.11, 0.15, -0.52, -0.88],
            ),
            frame(
                [0.32, -0.37, 0.04],
                [-0.17, 0.27, 0.0],
                0.04,
                [0.38, -0.22, 0.50, -0.04],
                [-1.50, 0.12, -0.42, -0.06],
            ),
        ),
        ("ilusionista", _) => (
            frame(
                [-0.08, 0.43, -0.07],
                [-0.09, -0.31, 0.0],
                -0.02,
                [-0.26, 0.04, 0.60, -1.13],
                [-0.40, 0.14, -0.19, -0.95],
            ),
            frame(
                [0.21, -0.41, 0.08],
                [-0.12, 0.31, 0.0],
                0.02,
                [0.54, -0.18, 0.17, -0.16],
                [-0.64, -0.06, -0.52, -0.46],
            ),
        ),
        // Arm-mounted cannon and lantern have heavier recoil than the harpoon.
        ("almirante" | "faroleiro", true) => (
            frame(
                [-0.09, -0.20, 0.02],
                [0.02, 0.17, 0.0],
                -0.01,
                [-0.38, 0.07, 0.30, 0.02],
                [-0.22, 0.04, -0.22, -0.84],
            ),
            frame(
                [-0.34, 0.13, -0.10],
                [0.15, -0.10, 0.03],
                -0.045,
                [-0.09, -0.08, 0.36, -0.61],
                [-0.46, 0.05, -0.34, -1.22],
            ),
        ),
        ("roqueiro", false) => (
            frame(
                [-0.13, -0.53, 0.12],
                [-0.05, 0.43, -0.06],
                -0.03,
                [-0.82, 0.07, -0.33, -0.94],
                [-0.47, 0.05, -0.51, -0.95],
            ),
            frame(
                [0.40, 0.49, -0.15],
                [-0.17, -0.34, 0.05],
                0.05,
                [0.02, -0.11, 0.31, -0.18],
                [-1.35, -0.21, -0.10, -0.12],
            ),
        ),
        ("roqueiro", true) => (
            frame(
                [-0.09, -0.24, -0.05],
                [0.04, 0.19, 0.0],
                0.0,
                [-0.35, 0.10, -0.46, -0.86],
                [-0.33, 0.05, 0.19, -0.26],
            ),
            frame(
                [0.25, 0.30, 0.06],
                [-0.12, -0.23, 0.0],
                0.02,
                [-0.81, 0.08, -0.44, -0.39],
                [-0.67, 0.02, 0.12, -0.14],
            ),
        ),
        ("bomba", false) => (
            frame(
                [0.28, 0.0, -0.07],
                [0.12, 0.0, 0.06],
                0.02,
                [-0.40, 0.10, 0.18, -1.38],
                [-0.68, -0.15, -0.20, -1.21],
            ),
            frame(
                [0.38, 0.0, 0.0],
                [0.06, 0.0, 0.0],
                0.04,
                [-1.17, 0.0, 0.42, -0.22],
                [-1.09, 0.03, -0.45, -0.22],
            ),
        ),
        ("bomba", true) => (
            frame(
                [-0.10, 0.38, -0.05],
                [-0.04, -0.30, 0.0],
                0.0,
                [-1.94, 0.14, 0.47, -0.66],
                [-0.53, -0.05, -0.36, -0.58],
            ),
            frame(
                [0.32, -0.40, 0.09],
                [-0.16, 0.32, 0.0],
                0.03,
                [-1.42, -0.15, 0.16, -0.04],
                [-0.12, 0.02, -0.49, -0.62],
            ),
        ),
        ("mergulhador", true) => (
            frame(
                [-0.05, -0.12, 0.0],
                [0.01, 0.10, 0.0],
                0.0,
                [-0.37, 0.03, 0.14, 0.02],
                [-0.55, 0.10, 0.15, -0.65],
            ),
            frame(
                [-0.24, 0.09, -0.04],
                [0.09, -0.07, 0.0],
                -0.03,
                [-0.07, -0.05, 0.18, -0.37],
                [-0.64, 0.10, 0.12, -0.83],
            ),
        ),
        (_, true) => (
            frame(
                [-0.05, -0.13, 0.0],
                [0.03, 0.10, 0.0],
                0.0,
                [-0.40, 0.04, 0.20, 0.0],
                [-0.44, 0.02, -0.14, -0.88],
            ),
            frame(
                [-0.23, 0.12, -0.045],
                [0.10, -0.09, 0.0],
                -0.025,
                [-0.13, -0.10, 0.24, -0.46],
                [-0.60, 0.02, -0.19, -0.86],
            ),
        ),
        ("escudo", false) => (
            frame(
                [-0.10, -0.52, 0.05],
                [-0.08, 0.36, 0.0],
                -0.02,
                [-0.34, 0.03, 0.37, -1.04],
                [0.09, -0.09, -0.18, -0.64],
            ),
            frame(
                [0.34, 0.39, -0.10],
                [-0.15, -0.28, 0.0],
                0.035,
                [-0.68, 0.15, 0.40, -0.65],
                [-0.58, 0.08, -0.20, -0.02],
            ),
        ),
        ("ferreiro", false) => (
            frame(
                [-0.19, -0.44, 0.09],
                [-0.08, 0.32, 0.0],
                -0.02,
                [-0.44, 0.02, 0.35, -0.77],
                [-2.41, 0.09, -0.49, -0.65],
            ),
            frame(
                [0.45, 0.46, -0.07],
                [-0.24, -0.30, 0.0],
                0.04,
                [0.14, 0.04, 0.42, -0.65],
                [-1.57, -0.18, -0.15, -0.25],
            ),
        ),
        // Carry the point at chest height, then extend the leading elbow.
        // The blade follows the forearm's -Y axis, not the +Z of a barrel.
        ("ninja", false) => (
            frame(
                [-0.04, 0.31, -0.045],
                [-0.02, -0.23, 0.],
                -0.016,
                [-0.11, 0.12, 0.44, -1.49],
                [-0.62, 0.05, -0.19, -1.13],
            ),
            frame(
                [0.14, -0.39, 0.045],
                [-0.09, 0.30, 0.],
                0.045,
                [-1.48, 0.13, 0.22, -0.41],
                [-0.13, -0.03, -0.46, -1.46],
            ),
        ),
        ("bruto" | "sucata", false) => (
            frame(
                [-0.16, 0.61, -0.11],
                [-0.10, -0.44, 0.0],
                -0.025,
                [-0.37, 0.10, 0.48, -1.42],
                [-0.65, -0.03, -0.46, -0.88],
            ),
            frame(
                [0.46, -0.51, 0.11],
                [-0.24, 0.38, 0.0],
                0.06,
                [-1.53, -0.08, 0.25, -0.04],
                [-0.12, -0.08, -0.62, -0.77],
            ),
        ),
        ("sprinter", false) => (
            frame(
                [-0.10, 0.43, -0.09],
                [-0.07, -0.30, 0.0],
                -0.02,
                [-0.09, 0.01, 0.34, -1.39],
                [-0.80, 0.04, -0.27, -0.74],
            ),
            frame(
                [0.38, -0.47, 0.08],
                [-0.17, 0.33, 0.0],
                0.04,
                [-1.44, -0.07, 0.17, -0.07],
                [-0.17, 0.04, -0.34, -0.84],
            ),
        ),
        ("mineiro" | "maquinista" | "medico", false) => (
            frame(
                [-0.12, 0.42, -0.07],
                [-0.06, -0.27, 0.0],
                -0.018,
                [0.30, 0.10, 0.35, -0.81],
                [-0.77, 0.12, -0.35, -0.92],
            ),
            frame(
                [0.40, -0.38, 0.08],
                [-0.19, 0.26, 0.0],
                0.035,
                [-0.61, -0.03, 0.18, -0.03],
                [-0.23, 0.03, -0.46, -0.66],
            ),
        ),
        ("capitao", false) => (
            frame(
                [-0.10, 0.54, -0.06],
                [-0.07, -0.39, 0.0],
                -0.02,
                [-0.49, -0.18, 0.88, -0.66],
                [-0.54, 0.10, -0.33, -0.92],
            ),
            frame(
                [0.38, -0.59, 0.06],
                [-0.19, 0.42, 0.0],
                0.03,
                [0.40, -0.45, 0.28, -0.02],
                [-0.28, -0.07, -0.50, -0.57],
            ),
        ),
        ("cartografo", false) => (
            frame(
                [-0.07, 0.35, -0.07],
                [-0.03, -0.22, 0.0],
                -0.01,
                [-0.31, -0.04, 0.43, -1.23],
                [-0.51, 0.13, -0.16, -0.82],
            ),
            frame(
                [0.32, -0.35, 0.08],
                [-0.15, 0.26, 0.0],
                0.04,
                [-1.32, -0.08, 0.17, -0.13],
                [-0.31, 0.04, -0.22, -0.83],
            ),
        ),
        ("zelador", false) => (
            frame(
                [-0.04, 0.72, -0.12],
                [-0.06, -0.58, 0.0],
                -0.02,
                [-0.93, 0.18, 0.84, -0.53],
                [-0.24, 0.02, -0.34, -0.56],
            ),
            frame(
                [0.31, -0.61, 0.12],
                [-0.18, 0.47, 0.0],
                0.04,
                [-1.24, -0.24, 0.20, -0.08],
                [-0.16, -0.07, -0.48, -0.46],
            ),
        ),
        // The anchor's striking head rests below the gripping hand.
        (_, false) => (
            frame(
                [-0.11, 0.56, -0.10],
                [-0.07, -0.38, 0.0],
                -0.025,
                [-1.98, -0.05, 0.67, -0.34],
                [-0.51, -0.06, -0.43, -0.83],
            ),
            frame(
                [0.38, -0.48, 0.085],
                [-0.19, 0.35, 0.0],
                0.045,
                [-1.43, -0.22, 0.16, -0.06],
                [-0.17, -0.02, -0.37, -0.72],
            ),
        ),
    };
    let recoil = ranged
        && !matches!(
            id,
            "cuspidor" | "morcego" | "geada" | "matriarca" | "ilusionista" | "roqueiro" | "bomba"
        );
    let fast = matches!(id, "sprinter" | "ninja");
    let recovering = smoothstep(0., if fast { 0.94 } else { 0.76 }, impact);
    // An attack can still be settling when the next anticipation begins.
    // Carry its residual pose into the new wind-up instead of snapping from
    // the extended limb back to the ready stance as soon as wind becomes nonzero.
    let anticipated = smoothstep(0., 0.42, wind);
    let residual = recovering * (1. - anticipated);
    let weight = anticipated + residual;
    let anticipation_pose = if recoil {
        0.
    } else {
        smoothstep(if id == "ninja" { 0.43 } else { 0.65 }, 1., wind)
    };
    let recovery_pose = if recoil {
        smoothstep(0.20, 0.81, impact) * (1. - 0.92 * smoothstep(0.81, 1., impact))
    } else {
        1.
    };
    let t = (anticipated * anticipation_pose + residual * recovery_pose)
        / weight.max(f32::MIN_POSITIVE);
    let mut pose = ready.lerp(contact, t);
    if !state.boss_melee
        && matches!(id, "sprinter" | "ninja" | "bruto" | "sucata")
        && state.attack_side < 0.
    {
        pose = pose.mirrored();
    }
    if breath > 0. {
        let sag = frame(
            [0.29, 0., 0.04],
            [0.10, 0., -0.05],
            0.052,
            [-0.12, 0.04, 0.24, -0.43],
            [-0.09, -0.04, -0.22, -0.40],
        );
        let rest = (1. - weight) * breath;
        let total = weight + rest;
        return (pose.lerp(sag, rest / total.max(0.0001)), total);
    }
    (pose, weight)
}

const ARCHER_GRIP: Vec3 = Vec3::new(0., 0., 0.116);
const ARCHER_NOCK: Vec3 = Vec3::new(-0.063, 0., 0.112);
const ARCHER_REST: Vec3 = Vec3::new(0.06, 0.099, 0.);

fn archer_motion(state: &State) -> (f32, f32, f32) {
    let alive = 1. - ease(state.dead);
    let wind = state.windup.clamp(0., 1.) * alive;
    let recoil = if wind > 0. {
        0.
    } else {
        smoothstep(0., 0.65, state.attack) * alive
    };
    let raise = smoothstep(0., 0.31, wind).max(recoil);
    let draw = smoothstep(0.26, 0.94, wind).max(recoil);
    (wind, raise, draw)
}

impl Model {
    pub fn pose(&self, time: f32, state: &State) -> Pose {
        self.pose_with_leaves(time, state, false)
    }

    /// In first person only two foreground leaf meshes reach the GPU.
    /// Reuse the same joint motion without skinning all the hidden foliage.
    pub fn husk_pose(&self, time: f32, state: &State) -> Pose {
        debug_assert_eq!(self.id, "milho");
        self.pose_with_leaves(time, state, true)
    }

    fn pose_with_leaves(&self, time: f32, state: &State, husks_only: bool) -> Pose {
        let mut sample = *state;
        // Grip clearance, leaves and the skeleton must agree on the form
        // during the death animation, even if a Surge timer is still running.
        sample.surge = if state.dead > 0. {
            0.
        } else {
            state.surge.clamp(0., 1.)
        };
        if sample.sway.is_none() && (self.flexible() || matches!(self.rig.kind, Kind::Plant)) {
            sample.sway = Some(Sway::studio(time, &sample));
        }
        let surge = sample.surge;
        let mut globals = Vec::with_capacity(self.rig.nodes.len());
        let mut lunge = None;
        let mut pelvis = Mat4::IDENTITY;
        let face = matches!(self.rig.kind, Kind::Plant | Kind::Zombie)
            .then(|| expression::Face::sample(self, time, &sample));
        // Keep the expression on the original impulse. Ease the arm lift,
        // petals and charge with the joint motion in both cameras.
        let gesture = ability::sample(&self.id, state);
        if let Some(cast) = gesture {
            sample.special *= cast.weight;
            sample.skill *= cast.weight;
        }
        let state = &sample;
        for (index, node) in self.rig.nodes.iter().enumerate() {
            let mut local = match node.name.as_str() {
                "form-base" | "form-1" | "form-2" => {
                    let amount = match node.name.as_str() {
                        "form-base" => 1. - ease(state.form),
                        "form-2" => ease(state.form - 1.),
                        _ => ease(state.form),
                    };
                    let a = node.data.fold * (1. - amount);
                    // Keep the normal transform invertible even when folded away.
                    matrix(
                        node.position,
                        rotation(a.x, a.y, a.z),
                        Vec3::splat(amount.max(0.0001)),
                    )
                }
                "trap-jaw" => trap_jaw_pose(node, time, state),
                _ => face.as_ref().and_then(|f| f.pose(node)).unwrap_or_else(|| {
                    match self.rig.kind {
                        Kind::Plant => self.plant_joint(node, time, state, gesture),
                        Kind::Zombie => self.zombie_pose(node, index, time, state, pelvis),
                        Kind::Weapon | Kind::Undead => self.weapon_pose(node, time, state, gesture),
                    }
                }),
            };
            if node.name == "fps" {
                local = poses::weapon_adjust(self.id.as_str(), state, local);
            }
            if let Some(cast) = gesture {
                match node.name.as_str() {
                    "upper" => local *= cast.torso(),
                    // The onion's two independent pods share an identity root.
                    "fps" if self.id == "cebola" => {}
                    "fps" | "pod-a" | "pod-b" | "pitaya-left" | "ninja-left" => {
                        local = cast.weapon(node, local);
                    }
                    _ => {}
                }
            }
            if surge > 0. {
                if let Some(deformation) = surge::deform(self, node, surge) {
                    local *= deformation;
                }
            }
            if state.grounded_pose > 0. && matches!(self.rig.kind, Kind::Plant) {
                local = grounded::pose(node, state, self.id == "milho", local);
            }
            if node.name == "bodyRig" {
                pelvis = local;
            }
            let world =
                if node.parent < 0 || matches!(node.name.as_str(), "ninja-left" | "pitaya-left" | "shield-arm") {
                    local
                } else if let Some((body, bend)) =
                    lunge.filter(|&(body, _)| body == node.parent as usize)
                {
                    let parent: Mat4 = globals[body];
                    if node.name.is_empty() || node.name == "rosette-leaf" {
                        parent * local
                    } else {
                        parent * foliage::trap_section(bend, node.position.y) * local
                    }
                } else {
                    globals[node.parent as usize] * local
                };
            if node.name == "plant-body" && state.dead <= 0. && trap_reach(state) > 0. {
                lunge = state.bite_point.and_then(|target| {
                    let hinge = self.rig.nodes.iter().find(|n| n.name == "trap-jaw")?;
                    Some((index, trap_lunge(world, hinge.position, target, state)))
                });
            }
            // Arm-mounted barrels use +Z as their bore. Correct at the elbow
            // pivot so the muzzle, sleeve, glove and accessory stay together.
            // Let the recoil lift the barrel only after the shot has left.
            let world = if !state.boss_melee
                && node.name == "rightFore"
                && (state.windup > 0. || state.attack > 0.)
                && matches!(self.id.as_str(), "almirante" | "faroleiro")
            {
                let strength =
                    smoothstep(0., 0.70, state.windup).max(smoothstep(0., 0.86, state.attack))
                        * (1. - ease(state.dead));
                let kick = 0.14
                    * smoothstep(0.12, 0.80, state.attack)
                    * (1. - smoothstep(0.8, 1., state.attack));
                let aim = Quat::from_rotation_y(state.aim_yaw.clamp(-0.45, 0.45))
                    * Quat::from_rotation_x(-state.aim_pitch.clamp(-0.65, 0.65) - kick);
                let bore = world.z_axis.truncate();
                let turn = Quat::from_rotation_arc(bore.normalize(), aim * Vec3::Z);
                let mut turned = Mat4::from_quat(Quat::IDENTITY.slerp(turn, strength)) * world;
                turned.w_axis = world.w_axis;
                turned
            } else {
                world
            };
            globals.push(world);
        }
        let archer_muzzle = if matches!(self.rig.kind, Kind::Zombie) && self.id == "arqueiro" {
            self.archer_pose(time, state, &mut globals)
        } else {
            None
        };
        if matches!(self.rig.kind, Kind::Zombie) && self.id == "roqueiro" {
            self.riff_pose(time, state, &mut globals);
        }
        if let Some(contacts) = &self.contacts {
            if let Some(grip) = &self.grip {
                grip.pose(self, state, &mut globals, &contacts.body);
            }
            contacts.solve(&mut globals, surge);
        }
        let emitters = poses::detached_emitter(self, &globals, state)
            .unwrap_or_else(|| self.emission(&globals, state, archer_muzzle));
        let mut fabric = self
            .cape
            .as_ref()
            .map(|cape| cape.skin(self, &globals, state, surge))
            .unwrap_or_default();
        if let Some(crown) = orchid::sample(self, state) {
            fabric.push(crown);
        }
        let mut blades = self
            .leaves
            .iter()
            .filter(|leaf| !husks_only || leaf.front_husk())
            .map(|leaf| leaf.skin(self, &globals, state))
            .collect::<Vec<_>>();
        if !husks_only {
            foliage::resolve_contacts(self, &globals, &mut blades);
        }
        if let Some((body, bend)) = lunge {
            foliage::trap_stem(self, body, bend, &mut blades);
        }
        Pose {
            fabric,
            blades,
            matrices: self
                .parts
                .iter()
                .enumerate()
                .map(|(index, p)| {
                    let local = globals[p.node];
                    if state.detached_harpoon && self.detachable_harpoon.contains(&index) {
                        return local * Mat4::from_scale(Vec3::splat(0.0001));
                    }
                    if let Some(hinge) = &p.swing {
                        return hinge.pose(local, state, &globals);
                    }
                    if let Some(root) = p.surge_root {
                        // Match the folded-away form convention used by equipment.
                        if self.id == "hortela" && matches!(self.rig.kind, Kind::Plant) {
                            // New shoots extend vertically through the rear
                            // corridor before the leaves widen. The same growth
                            // matrix at their common socket keeps the moving
                            // petioles and blades joined throughout emergence.
                            let height = (1. - (1. - surge).powf(2.3)).max(0.0001);
                            let spread = surge.powf(2.1).max(0.0001);
                            let midgrowth = 4. * surge * (1. - surge);
                            let rearward =
                                0.10 * midgrowth + 0.50 * (1. - smoothstep(0.08, 0.25, surge));
                            let side = (self.rig.nodes[p.node].position + root).x.signum();
                            let unfurl = Mat4::from_cols(
                                Vec4::new(spread, 0., 0., 0.),
                                Vec4::new(
                                    -side * 0.03 * midgrowth * height,
                                    height,
                                    -rearward * height,
                                    0.,
                                ),
                                Vec4::new(0., 0., spread, 0.),
                                Vec4::W,
                            );
                            local
                                * Mat4::from_translation(root)
                                * unfurl
                                * Mat4::from_translation(-root)
                        } else {
                            local
                                * surge::deployment(
                                    self.rig.kind,
                                    &self.id,
                                    &self.rig.nodes[p.node].name,
                                    root,
                                    surge,
                                )
                        }
                    } else {
                        local
                    }
                })
                .collect(),
            // Both representations of the keg share the forearm rotation,
            // including the frame in which the fingers release the barrel.
            keg_rotation: if self.id == "bomba" && state.ranged {
                self.rig
                    .nodes
                    .iter()
                    .position(|n| n.name == "held-keg")
                    .map(|i| {
                        globals[i].to_scale_rotation_translation().1.normalize()
                            * Quat::from_rotation_x(PI * 0.5)
                    })
            } else {
                None
            },
            shield_socket: if state.shield_lift > 0. {
                let (joint, point) = match self.rig.kind {
                    Kind::Zombie => ("rightFore", Vec3::new(0., -0.244, 0.66)),
                    Kind::Plant => ("shield-bud", Vec3::ZERO),
                    _ => ("shield-arm", Vec3::ZERO),
                };
                self.rig.nodes.iter().position(|n| n.name == joint)
                    .map(|id| globals[id].transform_point3(point))
            } else {
                None
            },
            muzzle: emitters[usize::from(state.attack_side > 0.)],
            emitters,
            surge,
            equipment_charge: state.equipment_charge.clamp(0., 1.),
            popcorn_glow: poses::popcorn_glow(&self.id, time, state),
        }
    }

    /// Local material response on existing foliage or equipment. The renderer
    /// combines this with its normal damage and status lighting.
    pub fn surge_surface(&self, part: usize, amount: f32) -> Option<(Vec3, Vec3)> {
        if amount <= 0. || !self.parts[part].surge_accent {
            return None;
        }
        let (tint, glow) = surge::palette(&self.id)?;
        Some((Vec3::ONE.lerp(tint, amount), glow * amount))
    }

    /// Warm the existing kernel meshes during Pipô's charge and release.
    pub fn popcorn_surface(&self, part: usize, amount: f32) -> Option<(Vec3, Vec3)> {
        poses::popcorn_surface(self, part, amount)
    }

    fn plant_joint(
        &self,
        node: &Node,
        time: f32,
        state: &State,
        gesture: Option<ability::Gesture>,
    ) -> Mat4 {
        if let Some(pose) = emission::world_outlet_pose(node, state) {
            return pose;
        }
        let airborne = state
            .airborne
            .clamp(0.0, 1.0)
            .max(state.jump.abs().min(1.0));
        let pop_load = if self.id == "milho" {
            ease(state.pop_load)
        } else {
            0.
        };
        let popcorn = if self.id == "milho" {
            ease(state.pop_burst)
        } else {
            0.
        };
        let glide = if self.id == "orquidea" {
            ease(state.glide) * airborne
        } else {
            0.
        };
        let move_amount = state.movement.clamp(0.0, 1.0) * (1.0 - airborne) * (1.0 - pop_load);
        let dead = ease(state.dead);
        let alive = 1.0 - dead;
        let impulse = Vec3::new(state.impulse.x, 0.0, state.impulse.z).clamp_length_max(1.0);
        let force = impulse.length();
        let attack = ease(state.attack);
        let preparation = smoothstep(0.0, 0.85, state.windup);
        let settling =
            smoothstep(0.06, 0.50, state.attack) * (1.0 - smoothstep(0.50, 0.92, state.attack));
        // Fruit and seed launchers brace forward, absorb the kick through
        // the stem and spring back. Biting and striking plants load the
        // opposite way and follow the attack forward.
        let melee = state.melee || matches!(self.id.as_str(), "dioneia" | "pitaya" | "vitoria");
        // Lead into contact during the last third of a swing. For a
        // launcher the stem is still braced on the release frame and the
        // recoil travels down it over the following 55 ms.
        let follow = smoothstep(0.57, 1., state.windup);
        let held = smoothstep(0.81, 1., state.attack);
        let action_bend = if melee {
            -0.15 * preparation * (1. - follow) + 0.34 * attack.max(follow) - 0.04 * settling
        } else {
            0.095 * preparation.max(held) - 0.19 * attack * (1. - held) + 0.075 * settling
        };
        let aim = if melee { 0. } else { preparation.max(attack) };
        let twist = if melee {
            let amplitude = match self.id.as_str() {
                "vitoria" => 0.68,
                "pitaya" => 0.42,
                _ => 0.,
            };
            amplitude * state.attack_side * (preparation * (1. - follow) - attack.max(follow))
        } else {
            aim * state.aim_yaw.clamp(-0.45, 0.45)
        };
        let special = ease(state.special);
        let hurt = ease(state.hurt);
        let phase = state.phase + self.idle_phase;
        let t = time + phase;
        // Heavy fruits creep lower to the soil, and tall stems bend with the
        // inertial lag of flexible stems. Roots grip and release radially.
        let (cadence, spring, flexibility) = match self.id.as_str() {
            "melancia" | "coco" | "vitoria" => (6.2, 0.036, 0.63),
            "cacau" | "abacaxi" => (7.0, 0.051, 0.74),
            "bambu" | "pimenta" | "bananeira" => (9.7, 0.088, 1.32),
            "lirio" | "orquidea" | "maracuja" | "lavanda" => (8.2, 0.071, 1.25),
            "hortela" => (8.7, 0.065, 1.17),
            _ => (7.8, 0.061, 0.95),
        };
        let travel = travel_direction(state);
        let running = ease(state.running) * travel.z.max(0.0) * move_amount;
        let gait = gait_angle(time, state, cadence * (1.0 + running * 0.35));
        let stride = gait.sin() * move_amount;
        let contraction = (gait * 2.0).cos() * move_amount;
        let breath = (t * 2.1).sin() * 0.78 + (t * 1.33 + 0.7).sin() * 0.22;
        let bend_step = (gait - 0.65).sin() * move_amount;
        let mut pos = node.position;
        let mut rot = Quat::IDENTITY;
        let mut scale = Vec3::ONE;
        match node.name.as_str() {
            "claw-a" | "claw-b" => {
                let side = node.position.x.signum();
                // The character faces +Z, so its own right is local -X.
                let active = side == if state.attack_side < 0. { 1. } else { -1. };
                // Use the same contact frame as the first-person blade.
                // External actors supply windup and recovery separately.
                let t = if state.swing > 0. {
                    state.swing
                } else if state.attack > 0. {
                    2. - state.attack
                } else {
                    state.windup
                };
                let load = smoothstep(0., 0.60, t) * (1. - smoothstep(0.60, 0.96, t));
                let cut = smoothstep(0.55, 1., t) * (1. - smoothstep(1., 1.56, t));
                let follow = smoothstep(0.98, 1.32, t) * (1. - smoothstep(1.32, 1.98, t));
                // Counter-rotate at the shoulder so the resting claw clears
                // the cheek while the working claw sweeps across the target.
                let (pitch, yaw, roll) = if active {
                    scale.z += 0.50 * cut;
                    (
                        -0.31 * load - 0.65 * cut + 0.13 * follow,
                        0.48 * load - 0.30 * cut - 0.16 * follow,
                        0.24 * load - 0.31 * cut - 0.46 * follow,
                    )
                } else {
                    (0.18 * cut, 0.14 * load + 0.45 * cut, -0.17 * cut)
                };
                rot = rotation(
                    pitch + 0.054 * breath + side * 0.18 * stride,
                    side * yaw,
                    side * roll,
                );
            }
            "orchid-canopy" => {
                let visible = if state.glide > 0.002 && state.dead < 0.99 {
                    1.
                } else {
                    // Follow the same hidden-part convention as temporary
                    // equipment forms. The renderer skips this scale, but
                    // transforms and normal matrices stay invertible.
                    0.0001
                };
                return Mat4::from_scale(Vec3::splat(visible));
            }
            "plant-actor" => {
                // The root crown travels almost level. Spring and weight
                // transfer occur in the stalk above it, leaving roots free
                // to take turns gripping the terrain.
                pos.y += spring * 0.10 * (1.0 - (gait * 2.0).cos()) * move_amount * alive;
                pos.y += (state.jump * 0.04 - state.landing * 0.015) * alive;
                scale = Vec3::new(1.0 + dead * 0.19, 1.0 - dead * 0.76, 1.0 + dead * 0.16);
                // As the plant folds down, reduce its ground tilt with the
                // remaining height so the roots cannot lever through its crown.
                rot = rotation(dead * scale.y * 0.17, 0.0, dead * scale.y * 0.14);
            }
            "plant-base" => {
                // The roots grip the ground even while the body springs up.
                pos.y -= spring * 0.10 * (1.0 - (gait * 2.0).cos()) * move_amount * alive;
            }
            "plant-body" => {
                let squash = -contraction * spring * (0.78 + 0.33 * running) + breath * 0.016
                    - preparation * 0.055
                    - attack * 0.075
                    + settling * 0.027
                    + airborne * 0.025 * state.jump
                    - state.landing * 0.10
                    - 0.065 * force * (1.0 - airborne) * alive
                    + (0.19 * pop_load - 0.15 * popcorn + 0.05 * glide * state.jump) * alive;
                scale = Vec3::new(
                    1.0 - squash * 0.66 + special * 0.044 + 0.07 * glide * alive,
                    1.0 + squash + special * 0.065,
                    1.0 - squash * 0.46 + special * 0.035 + 0.045 * glide * alive,
                );
                let lean = ((0.085 + 0.10 * running) * move_amount * travel.z + action_bend
                    - 0.14 * hurt
                    + 0.115 * state.motion_lag.z
                    + 0.045 * (gait - 0.65).cos() * move_amount * travel.z)
                    * flexibility;
                let pitch = (lean * (1.0 - 0.65 * pop_load) - 0.055 * pop_load
                    + 0.13 * glide * travel.z
                    - 0.255 * impulse.z * flexibility
                    - 0.48 * aim * state.aim_pitch.clamp(-0.65, 0.65))
                    * alive;
                let roll = (0.079 * bend_step + 0.028 * (t * 1.25).sin()
                    - hurt * 0.08
                    - state.turn.clamp(-1.0, 1.0) * 0.08
                    - travel.x * (0.08 + 0.06 * running) * move_amount
                    - state.motion_lag.x * 0.115
                    + 0.255 * impulse.x)
                    * flexibility
                    * alive;
                let cast = gesture.unwrap_or_default();
                scale.y -= 0.72 * cast.reach;
                let mut tilt = Vec3::new(pitch + cast.turn.x, 0., roll + cast.turn.z);
                {
                    // The stem has a finite joint range at the root crown.
                    // Preserve ordinary sway and absorb excess impulse before
                    // the moving crown folds through the planted roots.
                    let magnitude = tilt.length();
                    const SOFT: f32 = 0.19;
                    let limit = if self.id == "hortela" { 0.40 } else { 0.30 };
                    if magnitude > SOFT {
                        let range = limit - SOFT;
                        let limited = SOFT + range * (1. - (-(magnitude - SOFT) / range).exp());
                        tilt *= limited / magnitude;
                    }
                }
                rot = rotation(
                    tilt.x,
                    (0.065 * bend_step + 0.028 * state.turn + twist) * alive + cast.turn.y,
                    tilt.z,
                );
                pos.y -= spring * 0.34 * contraction * alive;
                pos.x += stride * spring * 0.16 * alive;
                // Hold the foot of every stem close to its root crown.
                let pivot = Vec3::new(0.0, 0.18, 0.0);
                return Mat4::from_translation(pos + pivot)
                    * matrix(Vec3::ZERO, rot, scale)
                    * Mat4::from_translation(-pivot);
            }
            "root-fibre" | "rosette-leaf" => {
                let rest = node.data.tip - node.position;
                let radial = rest.normalize_or_zero();
                let bend_axis = Vec3::new(radial.z, 0.0, -radial.x).normalize_or_zero();
                let angular_phase = radial.x.atan2(radial.z);
                // Several roots share support. At toe-off the opposite
                // group carries the plant, then the returning tips settle.
                let wave = gait - angular_phase * 2.0;
                let mut duty = 0.70 - 0.12 * running;
                if node.name == "root-fibre" && state.step_length > 0. {
                    // Hand support to the next root before this tip reaches
                    // the end of its travel. Keep the stem sewn to the base.
                    duty = duty.min(rest.length() * 0.36 / state.step_length);
                }
                // Shorter contacts still carry the weight in the middle of
                // the supporting arc, instead of snapping back early.
                let step = foot_cycle(wave - PI * (0.60 - duty).max(0.), duty, true);
                let low_leaf = node.name == "root-fibre" || node.position.y < foliage::BASAL_HEIGHT;
                let contact = if node.name == "root-fibre" { 1.0 } else { 0.18 };
                if bend_axis.length_squared() > 0.1 {
                    if low_leaf {
                        // Solve the actual end of the root/leaf, keeping
                        // the base attached. During support its height
                        // stays fixed; during swing it curls off the soil.
                        let extent = (state.step_length * duty)
                            .max(if state.step_length == 0.0 { 0.16 } else { 0.0 })
                            .min(rest.length() * 0.36);
                        let tip = rest
                            + travel * (extent * step.reach * move_amount * alive * contact)
                            + Vec3::Y
                                * (step.lift
                                    * (0.12 + 0.06 * running)
                                    * move_amount
                                    * alive
                                    * contact)
                            + Vec3::Y * (airborne * 0.065 * alive * contact);
                        // The corn grips the soil with a widened root crown;
                        // the orchid fans out the leaves while retracting the
                        // smaller roots during flight.
                        let outward = Vec3::new(radial.x, 0., radial.z).normalize_or_zero();
                        let tip = tip
                            // The crown is dragged along; the trailing roots
                            // scrape the ground and the leading tips curl up.
                            + (-impulse * (rest.length() * 0.16)
                                + Vec3::Y * (0.065 * outward.dot(impulse).max(0.0)))
                                * ((1.0 - airborne) * alive * contact)
                            + outward
                                * (rest.length()
                                    * (0.12 * pop_load + 0.09 * popcorn)
                                    * contact
                                    * alive)
                            + if node.name == "rosette-leaf" {
                                // Wind rolls across the free rim of the leaf. Keep the
                                // petiole fixed and the tip on or above the soil.
                                let lift = state.sway.unwrap_or_default().leaf(outward);
                                Vec3::Y * (0.046 * lift.max(0.) * alive * (1.-glide))
                                    + bend_axis * (0.024 * lift * alive)
                                    + outward * (rest.length() * 0.20 * glide * alive)
                                    + Vec3::Y * (0.19 * glide * alive + 0.08 * popcorn * alive)
                            } else {
                                Vec3::Y * (0.045 * glide * alive)
                            };
                        // The returning root folds under the lower leaves. Ease
                        // the last part of the lift instead of clipping its tip.
                        let mut tip = tip;
                        if node.name == "root-fibre" && tip.y > 0.035 {
                            tip.y = 0.035 + 0.016 * ((tip.y - 0.035) / 0.016).tanh();
                        }
                        rot = Quat::from_rotation_arc(radial, tip.normalize())
                            * Quat::from_axis_angle(bend_axis, dead * 0.09);
                        scale = Vec3::splat(tip.length() / rest.length());
                    } else {
                        let bend = -0.074 * state.sway.unwrap_or_default().leaf(radial)
                            - 0.14 * (wave - 0.7).sin() * move_amount
                            + 0.14 * state.motion_lag.dot(radial) * flexibility
                            - 0.13 * impulse.dot(radial) * flexibility
                            - 0.025 * (t * 2.5 + angular_phase).sin()
                            + preparation * 0.085
                            + attack * 0.13
                            - settling * 0.055
                            - special * 0.13
                            - 0.18 * glide
                            + 0.16 * popcorn;
                        // The upper whorls cradle the face. Let them fan out
                        // without folding through the cheeks or the lily pad.
                        let bend = 0.085 * (bend / 0.085).tanh();
                        rot = Quat::from_axis_angle(bend_axis, bend * alive + dead * 0.09);
                        scale *= 1.0 + special * 0.025 * alive;
                    }
                }
            }
            "cob-leaf" => {
                // Each hinge runs along the tangent to the ear. The
                // fitted rest shape is the inward stop, even on reversal.
                let delta = node.data.tip - node.position;
                let radial = Vec3::new(delta.x, 0., delta.z).normalize_or_zero();
                let axis = Vec3::Y.cross(radial);
                let air = state.sway.unwrap_or_default().leaf(radial);
                let bend = (0.025
                    + 0.14 * air
                    + 0.032 * (time * 3. + phase + delta.x * 4.).sin()
                    + 0.055 * pop_load
                    + 0.13 * popcorn)
                    .clamp(0., 0.27);
                rot = Quat::from_axis_angle(axis, bend * alive);
            }
            // These blades form a sheath. Let the collar expand with the
            // charge; bending it independently would cut through the rows.
            "flutter" if self.id == "milho" => {
                let flare = (0.012 * (1. + (time * node.data.frequency + phase).sin())
                    + 0.09 * pop_load
                    + 0.16 * popcorn)
                    * alive;
                scale = Vec3::new(1. + flare, 1., 1. + flare);
            }
            "flutter" => {
                let wave = time * node.data.frequency + node.data.phase + phase;
                let sway = node.data.amount;
                // Long branches respond later than the crown and continue
                // moving momentarily as the actor brakes or changes course.
                let lag = 0.55 + 0.43 * node.position.y.max(0.0);
                let wave_step = (gait - lag).sin() * move_amount;
                rot = rotation(
                    ((wave * 0.7).cos() * sway
                        - 0.105 * travel.z * wave_step
                        - 0.19 * state.motion_lag.z * flexibility
                        - 0.09 * impulse.z * flexibility
                        - action_bend * 0.74
                        + settling * if melee { 0.10 } else { -0.10 }
                        - special * 0.10)
                        * alive,
                    (0.04 * (wave * 0.57).sin() + special * 0.05 - state.turn * 0.065) * alive,
                    (wave.sin() * sway * 1.35
                        + 0.098 * wave_step
                        + 0.19 * state.motion_lag.x * flexibility
                        + 0.09 * impulse.x * flexibility)
                        * alive,
                );
                // The water lily floats on a pad. It rocks with the current
                // instead of following the attack pitch of the flower.
                if self.id == "vitoria"
                    && node.parent >= 0
                    && self.rig.nodes[node.parent as usize].name == "plant-base"
                {
                    rot = Quat::IDENTITY.slerp(rot, 0.15);
                } else if self.id == "lirio" {
                    // The icy corolla shares a socket with the launchers.
                    // Let the petal tips flutter, but stop the whole cup
                    // from pitching into a nozzle on a hard landing.
                    let angle = rot.angle_between(Quat::IDENTITY);
                    if angle > 0.07 {
                        let stop = 0.07 + 0.055 * ((angle - 0.07) / 0.055).tanh();
                        rot = Quat::IDENTITY.slerp(rot, stop / angle);
                    }
                } else if self.id == "bananeira" && node.position.y > 1.7 {
                    // Long hanging fruit has little clearance above the rosette.
                    rot = Quat::IDENTITY.slerp(rot, 0.55);
                }
                scale = Vec3::new(
                    1.0 + special * 0.09 - attack * 0.025
                        + (0.12 * pop_load + 0.16 * popcorn + 0.22 * glide) * alive,
                    1.0 + special * 0.04
                        + breath * 0.012
                        + (0.07 * pop_load - 0.06 * popcorn - 0.08 * glide) * alive,
                    1.0 + special * 0.07
                        + (0.10 * pop_load + 0.14 * popcorn + 0.16 * glide) * alive,
                );
            }
            _ => {}
        }
        matrix(pos, rot, scale)
    }

    /// Return the same nominal positions used by IK, in the actor frame.
    fn zombie_gait(&self, time: f32, state: &State) -> ZombieGait {
        let agile = matches!(self.id.as_str(), "sprinter" | "ninja" | "arqueiro");
        let mut gait = ZombieGait::new(time, state, &self.rig.nodes[0].data, agile);
        // A low gliding step keeps Nival's toes below her long mantle.
        // Share it with the planted foot targets used by the world renderer.
        if self.id == "geada" {
            if state.step_length > 0. {
                // A short support interval fits the shoe under the hem
                // without making it slide at a fraction of body speed.
                let length = state.step_length / (self.rig.nodes[0].data.height * 0.5);
                let opening = 1. - 0.52 * gait.travel.x.abs();
                let duty = (0.16 * opening / length).min(0.6);
                gait.travel *= opening;
                gait.extent = length * duty * gait.movement / opening;
                gait.right_step = foot_cycle(gait.gait, duty, true);
                gait.left_step = foot_cycle(gait.gait, duty, false);
            } else {
                gait.extent = (gait.extent * 0.46).min(0.16);
                gait.travel.x *= 0.48;
            }
            for step in [&mut gait.left_step, &mut gait.right_step] {
                step.lift *= 0.25;
                step.pitch *= 0.28;
            }
        }
        gait
    }

    /// Ghosts and winged characters never plant a shoe on the ground.
    pub fn ground_feet(&self, time: f32, state: &State) -> Option<[FootContact; 2]> {
        let data = &self.rig.nodes[0].data;
        if !matches!(self.rig.kind, Kind::Zombie)
            || data.ghost
            || data.wings
            || state.dead > 0.0
            || state.airborne > 0.01
            || state.jump.abs() > 0.01
        {
            return None;
        }
        let motion = self.zombie_gait(time, state);
        let position = |name, sign, step: FootCycle| {
            let hip = self.rig.nodes.iter().find(|n| n.name == name)?.position;
            Some(FootContact {
                position: motion.horizontal_target(hip.x, sign, step) * (data.height * 0.5),
                swing: step.swing,
            })
        };
        Some([
            position("legR", 1.0, motion.right_step)?,
            position("legL", -1.0, motion.left_step)?,
        ])
    }

    fn zombie_pose(&self, node: &Node, index: usize, time: f32, state: &State, body: Mat4) -> Mat4 {
        let data = &self.rig.nodes[0].data;
        let id = self.id.as_str();
        let jump = state.jump.clamp(-1.0, 1.0);
        let agile = matches!(id, "sprinter" | "ninja" | "arqueiro");
        let motion = self.zombie_gait(time, state);
        let ZombieGait {
            airborne,
            movement: move_amount,
            running,
            travel,
            turn,
            gait,
            extent,
            right_step,
            left_step,
        } = motion;
        let landing = if data.wings { 0.0 } else { ease(state.landing) };
        let rise = jump.max(0.0);
        let fall = (-jump).max(0.0);
        // Extend at takeoff and before contact, fold the knees at the apex.
        let tuck = 1.0 - 0.65 * rise - 0.88 * fall;
        let air_lean = airborne * (0.12 * tuck - 0.06 * rise + 0.12 * fall);
        let dead = ease(state.dead);
        let alive = 1.0 - dead;
        let attack = ease(state.attack);
        let hurt = ease(state.hurt);
        let special = ease(state.special);
        let tow = if id == "mergulhador" {
            ease(state.tow) * alive
        } else {
            0.
        };
        let cable_yaw = state.tow_yaw.clamp(-1.25, 1.25);
        let (strike, attack_weight) = zombie_attack(id, state);
        let attack_weight = attack_weight * (1.0 - 0.22 * special);
        let upper_gait = 1.0 - 0.85 * attack_weight;
        let aimed = matches!(
            id,
            "mergulhador"
                | "mineiro"
                | "almirante"
                | "cuspidor"
                | "apicultor"
                | "maquinista"
                | "faroleiro"
        ) || (state.ranged && matches!(id, "medico" | "cartografo"));
        let caster = matches!(id, "geada" | "matriarca" | "medico" | "ilusionista");
        let heavy = matches!(id, "bruto" | "sucata" | "ferreiro" | "faroleiro");
        let impulse = Vec3::new(state.impulse.x, 0.0, state.impulse.z).clamp_length_max(1.0)
            * if heavy || data.big { 0.78 } else { 1.0 };
        let force = impulse.length();
        let strafe = travel.x * move_amount;
        let forward = travel.z * move_amount;
        let retreat = (-forward).max(0.0);
        let air_strafe = state.strafe.clamp(-1.0, 1.0) * airborne;
        let idle =
            time * if data.big {
                1.9
            } else if agile {
                3.1
            } else {
                2.6
            } + state.phase;
        let breath = 0.76 * idle.sin() + 0.24 * (idle * 0.61 + 1.2).sin();
        let loose = (1.0 - attack_weight) * (1.0 - 0.8 * special);
        // The torso initiates weight transfer; the relaxed shoulders and
        // forearms swing just after it rather than mirroring the hips.
        let stride = -gait.cos() * move_amount * alive;
        let arm_stride =
            -(gait - 0.25).cos() * move_amount * alive * (travel.z + 0.24 * travel.x.abs());
        let chest_stride =
            -(gait - 0.12).cos() * move_amount * alive * (travel.z + 0.24 * travel.x.abs());
        let wrist_stride =
            -(gait - 0.52).cos() * move_amount * alive * (travel.z + 0.24 * travel.x.abs());
        let recoil = hurt * 0.23;
        let [lean, tilt, right_rest, left_rest, right_bend, left_bend] = data.stance;
        let mut pos = node.position;
        let mut scale = Vec3::ONE;
        let mut angles = Vec3::ZERO;
        match node.name.as_str() {
            "rig" => {
                scale = Vec3::splat(data.height * 0.5);
                pos.y = (0.10 * dead + 0.05 * (dead * PI).sin()) * data.height;
                if data.wings {
                    pos.y += 0.025 * state.jump;
                }
                angles.x = -1.46 * dead;
                angles.z = 0.13 * dead + 0.05 * (dead * PI).sin();
            }
            "bodyRig" => {
                let walk_bob = -0.046 + 0.029 * (0.5 - 0.5 * (2.0 * gait).cos());
                let run_bob = -0.085 + 0.045 * (0.5 - 0.5 * (2.0 * gait + 0.26).cos());
                let stride_bob = -0.025 * (1.0 - move_amount)
                    + (walk_bob + (run_bob - walk_bob) * running) * move_amount;
                // Lower the pelvis into long contacts so the ankle remains reachable
                // even while the pelvis rises through the middle of a step.
                let mut outer_reach = extent * right_step.reach.abs().max(left_step.reach.abs())
                    + 0.025 * strafe.abs();
                // Settle into a lateral stance before reaching out. The
                // whole pelvis stays low instead of snapping down at contact.
                if state.step_length > 0. {
                    outer_reach = outer_reach.max((extent + 0.155) * strafe.abs());
                }
                for (name, anchor) in ["legR", "legL"].into_iter().zip(state.ankles) {
                    if let Some(anchor) = anchor {
                        if let Some(hip) = self.rig.nodes.iter().find(|n| n.name == name) {
                            let offset =
                                anchor / (data.height * 0.5) - Vec3::new(hip.position.x, 0.0, 0.0);
                            outer_reach = outer_reach.max(offset.length().min(0.44));
                        }
                    }
                }
                let contact_bob =
                    0.17 + (0.607_f32.powi(2) - outer_reach.powi(2)).max(0.0).sqrt() - 0.802;
                let flight_bob =
                    0.055 * smoothstep(0.0, 0.22, right_step.lift.min(left_step.lift)) * running;
                // Her low steps need less vertical bounce. Keep the full
                // contact correction for a planted foot at the edge of reach.
                let stride_bob = if id == "geada" {
                    stride_bob * 0.45
                } else {
                    stride_bob
                };
                let gait_bob = stride_bob.min(contact_bob) - 0.023 * retreat
                    + flight_bob
                    + airborne * (0.023 * rise - 0.018 * tuck)
                    - 0.15 * landing;

                pos.y += if data.ghost {
                    0.09 + 0.05 * idle.sin() + 0.03 * move_amount - 0.065 * landing - 0.018 * force
                } else if data.wings {
                    0.025 + 0.042 * (time * 9.0 + state.phase).sin() - 0.018 * force
                } else {
                    gait_bob + 0.014 * breath * (1.0 - move_amount)
                        - 0.040 * force * (1.0 - airborne)
                } * alive;
                if data.wings {
                    pos.y -= 0.023 * state.landing * alive;
                }
                // Transfer weight toward the supporting hip and across the
                // direction of travel without shifting the planted ankle.
                pos.x += (0.044 * (gait + 0.32).sin() * move_amount
                    + 0.035 * strafe
                    + 0.035 * air_strafe
                    - 0.025 * turn)
                    * alive;
                pos.z += (0.036 * forward + 0.022 * state.motion_lag.z * (1.0 - airborne)) * alive;
                // The lower body yields to the external motion. Leg IK then
                // compensates against the same ankle targets as locomotion.
                pos -= impulse * (0.045 * alive);
                if let Some(action) = poses::ability_frame(id, state) {
                    pos.y -= action.crouch * action.weight * alive;
                }
                angles.z =
                    ((gait + 0.30).sin() * move_amount * (if data.big { 0.042 } else { 0.057 })
                        + 0.015 * (idle * 0.57).sin())
                        * alive;
                angles.y =
                    (-chest_stride * (0.12 + 0.09 * running) + 0.10 * strafe + 0.08 * turn) * alive;
                angles.z -= (turn * 0.07 + strafe * 0.045 + 0.09 * air_strafe) * alive;
                angles.z += 0.045 * impulse.x * alive;
            }
            "upper" => {
                angles.x = (lean
                    + 0.036 * breath
                    + (forward * (if agile { 0.062 } else { 0.035 })
                        + running * (if data.big { 0.16 } else { 0.30 })
                        - 0.11 * retreat
                        + 0.12 * state.motion_lag.z * (1.0 - airborne))
                        * upper_gait
                    + air_lean
                    + 0.31 * landing
                    - recoil)
                    * alive;
                angles.y = (0.044 * (idle * 0.45).sin()
                    + ((0.24 + running * 0.12) * chest_stride - 0.12 * strafe + 0.15 * turn)
                        * upper_gait)
                    * alive;
                angles.z = (tilt + 0.053 * stride + 0.018 * (idle * 0.67).sin()
                    - turn * 0.10
                    - strafe * 0.08
                    - air_strafe * 0.11
                    - state.motion_lag.x * 0.12 * loose)
                    * alive;
                if heavy {
                    angles.x += 0.13 * special * alive;
                }
                angles += strike.torso * (attack_weight * alive);
                // The torso lags behind a sudden pull or shove, then pitches
                // the opposite way as the displacement comes to rest.
                angles.x -= 0.23 * impulse.z * alive;
                angles.z += 0.23 * impulse.x * alive;
                angles.x -= 0.16 * tow;
                angles.y += 0.34 * cable_yaw * tow;
                angles.z -= 0.10 * cable_yaw * tow;
                if !state.boss_melee
                    && id != "arqueiro"
                    && (state.ranged
                        || matches!(
                            id,
                            "cuspidor"
                                | "morcego"
                                | "geada"
                                | "matriarca"
                                | "ilusionista"
                                | "almirante"
                                | "faroleiro"
                                | "apicultor"
                                | "mergulhador"
                        ))
                {
                    let raised = attack_weight * alive;
                    angles.x -= 0.48 * raised * state.aim_pitch.clamp(-0.65, 0.65);
                    angles.y += 0.78 * raised * state.aim_yaw.clamp(-0.45, 0.45);
                }
                if let Some(grip) = self.grip.as_ref().filter(|g| g.two_handed()) {
                    // Turn the supporting shoulder forward on either side.
                    angles.y += grip.trigger_side() * 0.61 * archer_motion(state).1 * alive;
                }
                // The full-length robe is sewn to the bodice. Let the arms
                // and staff lead the cast while the hem stays over the boots.
                if id == "geada" {
                    angles.x *= 0.18;
                    angles.z *= 0.36;
                }
                if id == "arqueiro" {
                    let (_, raise, draw) = archer_motion(state);
                    angles.x = (0.07
                        + (0.05 * forward + 0.12 * running - 0.095 * retreat) * (1. - raise)
                        + 0.22 * landing
                        - 0.23 * impulse.z * (1. - 0.75 * raise)
                        - recoil)
                        * alive;
                    // Turn during the lift, before the drawing hand reaches across
                    // for the string. Finish the small remaining turn as it draws.
                    angles.y =
                        (0.25 + 1.05 * raise + 0.16 * draw + 0.10 * stride * (1. - raise)) * alive;
                    angles.z *= 1. - 0.75 * raise;
                    // The upper body follows the shot partway, keeping the
                    // drawing shoulder behind the string on inclined shots.
                    let sight = Quat::from_rotation_y(state.aim_yaw.clamp(-0.45, 0.45) * raise)
                        * Quat::from_rotation_x(-state.aim_pitch.clamp(-0.65, 0.65) * 0.68 * raise);
                    return matrix(pos, sight * rotation(angles.x, angles.y, angles.z), scale);
                }
            }
            "head" => {
                let head_tilt = match id {
                    "roqueiro" => 0.16,
                    "marujo" => -0.13,
                    "bomba" => 0.10,
                    "cuspidor" => -0.08,
                    "matriarca" => -0.05,
                    "maquinista" => -0.05,
                    "cartografo" => 0.13,
                    "ilusionista" => -0.12,
                    "zelador" => 0.065,
                    "faroleiro" => -0.07,
                    _ => 0.0,
                };
                pos.y += (-0.018 * move_amount
                    + 0.045 * special
                    + 0.015 * (2.0 * gait - 0.5).sin() * move_amount * loose)
                    * alive;
                pos.z += (lean * 0.10 + strike.head_forward * attack_weight) * alive;
                let nod = 0.25 * ease(-state.result) - 0.16 * ease(state.result);
                angles.x = (-lean * 0.52 - 0.030 * breath
                    + nod
                    + 0.045 * (2.0 * gait - 0.7).cos() * move_amount * loose
                    - 0.095 * state.motion_lag.z * loose
                    - recoil
                    - (running * 0.18 - 0.09 * retreat) * upper_gait
                    - 0.5 * air_lean
                    - 0.17 * landing)
                    * alive;
                angles.y = (0.073 * (idle * 0.52).sin()
                    + (-0.155 * chest_stride - 0.18 * turn - 0.17 * strafe) * upper_gait)
                    * alive;
                angles.z = (head_tilt + 0.047 * (idle * 0.61).sin() - 0.065 * stride
                    + 0.11 * hurt
                    + 0.06 * air_strafe
                    + 0.08 * state.motion_lag.x * loose)
                    * alive;
                angles += strike.head * (attack_weight * alive);
                angles.x += 0.095 * impulse.z * alive;
                angles.z -= 0.095 * impulse.x * alive;
                angles.y += 0.48 * cable_yaw * tow;
                angles.x += 0.08 * tow;
            }
            "right" | "left" | "rightFore" | "leftFore" => {
                let right = node.name.starts_with("right");
                let arm = node.name == "right" || node.name == "left";
                let sign = if right { 1.0 } else { -1.0 };
                let walk_swing = if agile {
                    0.51 + 0.55 * running
                } else if data.big {
                    0.23 + 0.35 * running
                } else {
                    0.42 + 0.50 * running
                };
                let (mut rx, mut lx) = (
                    right_rest - walk_swing * arm_stride - 0.48 * special
                        + recoil
                        + 0.068 * idle.sin(),
                    left_rest + (walk_swing * 0.92) * arm_stride - 0.37 * special + recoil
                        - 0.060 * (idle + 0.38).sin(),
                );
                let (mut rz, mut lz) = if heavy { (0.17, -0.17) } else { (0.14, -0.14) };
                let (mut ry, mut ly) = (0., 0.);
                let (mut rb, mut lb) = (
                    right_bend - 0.22 * special - 0.46 * running + 0.23 * wrist_stride
                        - 0.20 * retreat,
                    left_bend
                        - 0.16 * special
                        - 0.46 * running
                        - 0.21 * wrist_stride
                        - 0.20 * retreat,
                );
                if aimed {
                    rx = right_rest - 0.24 * stride + 0.22 * hurt;
                    rb = right_bend + 0.12 * stride - 0.28 * running;
                    rx += 0.21 * running;
                    rz = 0.02 - 0.07 * special;
                } else if id == "escudo" {
                    lx = -0.50 - 0.07 * special + 0.10 * stride;
                    lb = -0.26 - 0.06 * special;
                    lz = -0.16;
                } else if id == "roqueiro" {
                    let strum = (time * 17.0 + state.phase).sin() * (0.09 + 0.20 * special);
                    rx = -0.22 + strum;
                    rb = -0.48 - 0.10 * strum;
                    rz = -0.56;
                    ry = 0.10;
                    lx = -0.28 - 0.033 * idle.sin();
                    lb = -0.20;
                    lz = 0.20;
                    ly = 0.02;
                } else if heavy {
                    rz = 0.20;
                    lz = -0.20;
                } else if id == "ninja" {
                    let run = 0.22 * running;
                    rx = -0.43 - 0.22 * arm_stride + 0.045 * idle.sin();
                    lx = -0.36 + 0.22 * arm_stride - 0.04 * (idle + 0.38).sin();
                    rb = -1.26 - run + 0.10 * wrist_stride;
                    lb = -1.37 - run - 0.10 * wrist_stride;
                    rz = 0.20;
                    lz = -0.22;
                    ry = -0.19;
                    ly = 0.18;
                } else if caster {
                    rx = right_rest - 0.16 * special;
                    rb = right_bend;
                    rz = 0.13 + 0.20 * special;
                    lz = -0.13 - 0.30 * special;
                    lx -= 0.31 * special;
                } else if id == "arqueiro" {
                    lx = -0.21 - 0.24 * special + 0.12 * stride;
                    ly = 0.35;
                    lz = 0.08;
                    lb = left_bend;
                    rx = -0.35 - 0.17 * special - 0.14 * stride;
                    rb = right_bend;
                    rz = 0.24;
                } else if id == "cartografo" {
                    rx -= 0.35 * special;
                    rb -= 0.44 * special;
                } else if id == "zelador" {
                    rx -= 0.26 * special;
                    rz = 0.16;
                    lx += 0.18 * stride;
                    lz = 0.16;
                } else if id == "sprinter" {
                    rz = 0.19;
                    lz = -0.19;
                    rb -= 0.15 * stride;
                    lb += 0.15 * stride;
                } else if id == "marujo" {
                    lz = -0.17;
                }
                // Give the heavy tools their own rest poses. Lower the
                // shoulders, carry the weight forward and keep a bent elbow.
                if matches!(id, "almirante" | "faroleiro") {
                    rx = -0.48 - 0.08 * stride + 0.055 * idle.sin();
                    rb = if id == "almirante" { 0.27 } else { 0.04 };
                    rz = 0.41;
                    lx = -0.31 + 0.08 * stride;
                    lb = -0.43;
                    lz = -0.34;
                    if arm { pos += Vec3::new(sign * 0.064, -0.017, 0.036); }
                } else if id == "matriarca" {
                    lx = -0.44 - 0.11 * special;
                    rx = -0.34 + 0.09 * stride;
                    lz = -0.18;
                    rz = 0.23;
                    if arm { pos.z += 0.045; }
                } else if id == "zelador" {
                    rz += 0.16;
                    rx = rx.max(-0.52);
                } else if id == "bruto" && arm {
                    pos += Vec3::new(sign * 0.026, 0., 0.036);
                }
                if id == "cartografo" {
                    // The supporting hand carries an unfolded chart in both
                    // the compass and melee stances. Keep its open edge out.
                    ly = -0.20;
                    lz = -0.50 - 0.12 * special;
                    lx = left_rest + 0.60 * (lx - left_rest) - 0.32 * special;
                    lb = left_bend + 0.60 * (lb - left_bend);
                }
                // Arms counterbalance the leading knee. Keep a firmer grip
                // on shields and held weapons, especially during a power.
                let balance = (1.0 - 0.75 * attack_weight.max(special))
                    * if aimed || matches!(id, "roqueiro" | "escudo" | "arqueiro") {
                        0.28
                    } else {
                        1.0
                    };
                let lead = gait.cos() * sign;
                let arm_lift = airborne * (-0.28 - 0.32 * rise + 0.10 * fall) - 0.26 * landing;
                let target = if right { strike.right } else { strike.left };
                if arm {
                    angles = if right {
                        Vec3::new(rx, ry, rz)
                    } else {
                        Vec3::new(lx, ly, lz)
                    };
                    angles.y += 0.10 * turn + 0.08 * strafe;
                    angles.z += sign * (0.12 * retreat + 0.12 * strafe.abs()) * balance;
                    angles.x -= (0.105 * retreat + 0.12 * state.motion_lag.z) * balance;
                    angles.z += 0.12 * state.motion_lag.x * balance;
                    angles.x += (arm_lift + lead * airborne * 0.21) * balance;
                    angles.z += sign * (airborne * (0.14 + 0.18 * fall) + 0.13 * landing) * balance;
                    angles = angles.lerp(target.truncate(), attack_weight);
                    angles.x += recoil * 0.6 * attack_weight;
                    angles.z += sign * (airborne * 0.08 + landing * 0.05) * attack_weight;
                    if right {
                        angles = angles.lerp(Vec3::new(-0.67, 0.52 * cable_yaw, 0.15), tow);
                    } else {
                        angles = angles.lerp(Vec3::new(-0.42, 0.10 * cable_yaw, -0.16), tow * 0.8);
                    }
                    angles.x -= (0.25 * impulse.z + 0.09 * force) * balance;
                    angles.z += (0.15 * impulse.x + sign * 0.20 * force) * balance;
                    angles *= alive;
                    angles.x += -0.46 * dead;
                    angles.z += sign * 0.35 * dead;
                    if !right && id == "escudo" {
                        angles.z = angles.z.min(-0.22);
                        angles.x = angles.x.max(-0.54);
                    } else if right && id == "sprinter" {
                        angles.x = angles.x.max(-0.99);
                    }
                    if !right && id == "cartografo" {
                        // Attack blends and reactive motion must not swing
                        // the wide chart through the coat or under the chin.
                        angles.y = angles.y.min(-0.17);
                        angles.z = angles.z.min(-0.49);
                        angles.x = angles.x.clamp(-1.10, 0.35);
                    }
                } else {
                    let bend = (if right { rb } else { lb })
                        - (airborne * (0.20 + 0.27 * tuck) + 0.20 * landing) * balance;
                    let action_bend = bend + (target.w - bend) * attack_weight;
                    angles.x = (action_bend
                        + ((if right { -0.16 } else { -0.65 }) - action_bend) * tow
                        - 0.17 * force * balance)
                        * alive
                        - 0.19 * dead;
                    if !right && id == "cartografo" {
                        angles.x = angles.x.clamp(-1.17, -0.19);
                    }
                    // Long grips cross the brow if the forearm rolls in
                    // with the shoulder during wind-up or a jump.
                    if right && id == "zelador" {
                        angles.z -= 0.43;
                    } else if right && id == "matriarca" {
                        angles.x += 0.18;
                        angles.y += 0.19;
                    }
                }
                if id == "ferreiro" && right && state.shield_lift > 0. {
                    // The emitter's +Z axis stays horizontal when the elbow bends.
                    let brace = if arm {
                        Vec3::new(-0.55, -0.10, 0.21)
                    } else {
                        Vec3::new(0.52, -0.18, 0.)
                    };
                    angles = angles.lerp(brace, state.shield_lift * alive);
                }
            }
            "legR" | "legL" | "legRShin" | "legLShin" | "legRFoot" | "legLFoot" => {
                let right = node.name.starts_with("legR");
                let sign = if right { 1.0 } else { -1.0 };
                let step = if right { right_step } else { left_step };
                let hip_index = if node.name.ends_with("Foot") {
                    self.rig.nodes[node.parent as usize].parent as usize
                } else if node.name.ends_with("Shin") {
                    node.parent as usize
                } else {
                    index
                };
                let hip_node = &self.rig.nodes[hip_index];
                let shin = self.rig.nodes[hip_index + 1].position;
                let ankle = self.rig.nodes[hip_index + 2].position;
                let body_rot = Quat::from_mat4(&body);
                let flight_lead = gait.cos() * sign;
                let lift = step.lift
                    * move_amount
                    * (if agile {
                        0.15
                    } else if data.big {
                        0.095
                    } else {
                        0.125
                    } + 0.11 * running
                        + 0.045 * retreat)
                    * (1.0 - 0.5 * landing)
                    + airborne * (0.025 * rise + tuck * (0.18 + 0.07 * flight_lead));
                // Reverse travel rolls from the toe, through the sole, to
                // the heel. During side steps nearly the whole sole lands.
                let pitch =
                    step.pitch * forward + airborne * (0.25 * rise + 0.07 * tuck - 0.13 * fall);
                let pitch_lift = pitch.max(0.0) * 0.16 + (-pitch).max(0.0) * 0.09;
                let mut target = motion.horizontal_target(hip_node.position.x, sign, step);
                // Keep high steps below the belt when a rigid skirt covers the
                // front of the thighs. The planted heel and the stride are fixed.
                let tuck_limit = if matches!(id, "ferreiro" | "ninja" | "arqueiro") {
                    0.60
                } else {
                    1.
                };
                target.y = 0.17 + tuck_limit * lift + pitch_lift;
                target.z += airborne * flight_lead * (0.11 + 0.09 * fall + 0.03 * tuck);
                target.x += 0.076 * air_strafe;
                if id == "ferreiro" {
                    target.x += sign * 0.105 * airborne;
                }
                target.x = sign * (sign * target.x).max(0.049);
                if let Some(anchor) = state.ankles[if right { 0 } else { 1 }] {
                    let anchor = anchor / (data.height * 0.5);
                    target.x = sign * (sign * anchor.x).max(0.049);
                    target.z = anchor.z;
                }
                if data.wings {
                    target.y += 0.05;
                }
                let offset = body.inverse().transform_point3(target) - hip_node.position;
                let axis = offset.try_normalize().unwrap_or(Vec3::NEG_Y);
                let upper_length = shin.length();
                let lower_length = ankle.length();
                let reach = offset.length().clamp(
                    (upper_length - lower_length).abs() + 0.004,
                    upper_length + lower_length - 0.003,
                );
                // Bóris has wider greaves. His knees follow the outward
                // spread of his feet during a jump, easing back on contact.
                let spread = if id == "ferreiro" { 0.10 + airborne * 0.80 } else { 0.10 };
                let pole = Vec3::new(sign * spread + strafe * 0.20, 0.0, 1.0);
                let bend_axis = (pole - axis * pole.dot(axis)).normalize_or_zero();
                let along =
                    (upper_length.powi(2) - lower_length.powi(2) + reach.powi(2)) / (2.0 * reach);
                let knee = axis * along
                    + bend_axis * (upper_length.powi(2) - along.powi(2)).max(0.0).sqrt();
                let hip_rot = Quat::from_rotation_arc(shin.normalize(), knee.normalize());
                let shin_rot = Quat::from_rotation_arc(
                    ankle.normalize(),
                    (hip_rot.inverse() * (axis * reach - knee)).normalize(),
                );
                // Cancel pelvis, thigh and shin tilts at the ankle, leaving
                // only the desired direction and the heel/toe roll.
                let shoe = rotation(
                    pitch,
                    sign * 0.085 + strafe * 0.25 + turn * 0.18 * step.lift,
                    0.0,
                );
                let foot_rot = (body_rot * hip_rot * shin_rot).inverse() * shoe;
                let (joint, collapsed) = if node.name.ends_with("Foot") {
                    (foot_rot, rotation(-0.14, 0.0, 0.0))
                } else if node.name.ends_with("Shin") {
                    (shin_rot, rotation(0.22, 0.0, 0.0))
                } else {
                    (hip_rot, rotation(sign * 0.18, 0.0, sign * 0.20))
                };
                return matrix(pos, joint.slerp(collapsed, dead), scale);
            }
            "tail" => {
                angles.x = 0.13
                    + (0.13 * idle.sin() + forward * 0.31 + airborne * (0.24 * tuck + 0.16 * rise)
                        - 0.14 * landing
                        + 0.22 * impulse.z)
                        * alive;
                angles.z = (0.14 * (idle * 0.78).sin() - 0.19 * impulse.x) * alive;
                scale.y = 1.0 + 0.07 * (idle * 1.1).sin() * alive;
            }
            "wingR" | "wingL" => {
                let sign = if node.name == "wingR" { 1.0 } else { -1.0 };
                let wing = time * 14.0 + state.phase;
                angles.z = sign
                    * (((0.42 + 0.14 * move_amount) * wing.sin() + 0.08) * alive - 0.95 * dead);
                angles.y = sign * ((0.24 + 0.06 * move_amount) * wing.cos() + 0.17) * alive;
                angles.x = (-0.13 * wing.sin() + 0.12 * impulse.z) * alive;
                angles.z += 0.10 * impulse.x * alive;
            }
            "beacon" => {
                angles.y = (time * (0.84 + 3.8 * special + 1.1 * attack) + state.phase) * alive;
                scale = Vec3::splat(1.0 + special * 0.10);
            }
            _ => {}
        }
        matrix(pos, rotation(angles.x, angles.y, angles.z), scale)
    }

    /// Solve the two original arm bones in unscaled actor space. The wrist
    /// has its own joint, so its palm can grasp the bow regardless of elbow
    /// orientation or the current walking animation.
    fn archer_arm(
        &self,
        globals: &mut [Mat4],
        rig: Mat4,
        arm: [usize; 3],
        grip: Vec3,
        hand: Quat,
        pole: Vec3,
    ) -> Vec3 {
        let [shoulder, elbow, wrist] = arm;
        let mut start = rig
            .inverse()
            .transform_point3(globals[shoulder].transform_point3(Vec3::ZERO));
        let upper = self.rig.nodes[elbow].position;
        let lower = self.rig.nodes[wrist].position;
        // A two-handed stock may otherwise push the off hand behind its cuff.
        // Roll the clavicle forward first, then lengthen only the sleeve axis.
        // Bow joints retain their fixed lengths and finger offsets.
        let mut sleeve = Vec3::ONE;
        if matches!(self.rig.nodes[wrist].name.as_str(),"rightGrip"|"leftGrip") {
            let reach = upper.length() + lower.length() - 0.018;
            let delta = grip - start;
            start += Vec3::new(0.026 * start.x.signum(), -0.012, 0.041);
            start += delta.normalize_or_zero() * (delta.length()-reach).clamp(0.,0.089);
            sleeve.y = (start.distance(grip) / reach).max(1.);
        }
        let upper = upper * sleeve;
        let lower = lower * sleeve;
        let a = upper.length();
        let b = lower.length();
        let offset = hand
            * match self.rig.nodes[wrist].name.as_str() {
                "rightHand" => ARCHER_NOCK,
                "leftHand" => ARCHER_GRIP,
                _ => Vec3::ZERO,
            };
        let delta = grip - offset - start;
        let axis = delta.try_normalize().unwrap_or(Vec3::NEG_Y);
        let length = delta.length().clamp((a - b).abs() + 0.005, a + b - 0.003);
        let bend_axis = (pole - axis * pole.dot(axis))
            .try_normalize()
            .unwrap_or_else(|| axis.any_orthonormal_vector());
        let along = (a * a - b * b + length * length) / (2. * length);
        let joint = start + axis * along + bend_axis * (a * a - along * along).max(0.).sqrt();
        let end = start + axis * length;
        let shoulder_rot = Quat::from_rotation_arc(upper.normalize(), (joint - start).normalize());
        let elbow_rot = Quat::from_rotation_arc(lower.normalize(), (end - joint).normalize());
        globals[shoulder] = rig * matrix(start, shoulder_rot, sleeve);
        globals[elbow] = rig * matrix(joint, elbow_rot, sleeve);
        globals[wrist] = rig * matrix(end, hand, Vec3::ONE);
        end + offset
    }

    fn archer_pose(&self, time: f32, state: &State, globals: &mut [Mat4]) -> Option<Vec3> {
        let find = |name| self.rig.nodes.iter().position(|node| node.name == name);
        let bow = find("npc-bow")?;
        let index = |name| find(name).expect("complete archer rig");
        let rig = globals[index("rig")];
        let left = [index("left"), index("leftFore"), index("leftHand")];
        let right = [index("right"), index("rightFore"), index("rightHand")];
        let (wind, raise, draw) = archer_motion(state);
        let released = state.attack > 0. && wind <= 0.;
        let recovery = if released {
            smoothstep(0., 0.65, state.attack)
        } else {
            0.
        };
        let scale = 1. - ease(state.dead);
        let pitch = state.aim_pitch.clamp(-0.65, 0.65) * raise;
        let yaw = state.aim_yaw.clamp(-0.45, 0.45) * raise;
        let sight = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch);
        let bow_rotation = sight * rotation(0.10 * (1. - raise), 0., -0.10 * (1. - raise));
        let forward = sight * Vec3::Z;
        let up = sight * Vec3::Y;
        let side = sight * Vec3::X;
        let torso = rig.inverse() * globals[index("upper")];
        // Keep the wrist on the outside of the string plane. Rotating
        // about the handle leaves the fingers wrapped round the same spot.
        let left_hand = bow_rotation * Quat::from_rotation_y(1.36);
        let right_hand =
            (Quat::from_rotation_y(-0.32) * Quat::from_rotation_x(1.08)).slerp(sight, raise);
        let shoulder = |globals: &[Mat4], arm: [usize; 3]| {
            rig.inverse()
                .transform_point3(globals[arm[0]].transform_point3(Vec3::ZERO))
        };
        let sway = (gait_angle(time, state, 8.5) * 2.).sin()
            * 0.020
            * state.movement.clamp(0., 1.)
            * (1. - raise);
        // Lift the bow to the outside of the chest and below the chin. The
        // elbow follows the turned torso as the bow moves into the shot.
        let grip = shoulder(globals, left)
            + forward * (0.409 - 0.019 * raise + 0.04 * draw)
            + side * (0.37 * raise)
            + up * (-0.18 + 0.07 * raise + sway);
        let right_shoulder = shoulder(globals, right);
        let right_reach = self.rig.nodes[right[1]].position.length()
            + self.rig.nodes[right[2]].position.length()
            - 0.003;
        // Inclining the shot changes the distance between the wrist and the
        // arrow's line. Keep that line inside the drawing arm's reach, with
        // enough room to bend the elbow instead of locking it at full reach.
        let delta = grip + bow_rotation * ARCHER_REST - right_hand * ARCHER_NOCK - right_shoulder;
        let across = delta - forward * delta.dot(forward);
        let grip = grip + (across.clamp_length_max(right_reach - 0.025) - across) * raise;
        let left_pole = torso.transform_vector3(Vec3::new(-1., 0., 0.12)) - up * 0.65;
        let grip = self.archer_arm(globals, rig, left, grip, left_hand, left_pole);
        let bow_transform = matrix(grip, bow_rotation, Vec3::ONE);
        globals[bow] = rig * bow_transform;

        // The nock travels along the shot axis. Allow only a draw length
        // reachable by the right wrist; this keeps both hands on the actual
        // grip and string throughout the anticipation.
        let arrow_rest = grip + bow_rotation * ARCHER_REST;
        let delta = arrow_rest - right_hand * ARCHER_NOCK - right_shoulder;
        let along = delta.dot(forward);
        let margin = (right_reach * right_reach - (delta - forward * along).length_squared())
            .max(0.)
            .sqrt();
        let draw_distance = (0.32 + 0.32 * draw).clamp(
            (along - margin).max(0.07),
            (along + margin).max((along - margin).max(0.07)),
        );
        let drawn_nock = arrow_rest - forward * draw_distance;
        // At rest and right after release the string is straight between
        // the two tips, even as the bow leans forward into its carry pose.
        let relaxed_nock = grip + bow_rotation * Vec3::Z
            * self.rig.nodes[index("npc-string-upper")].position.z;
        let string_nock = if released {
            relaxed_nock
        } else {
            relaxed_nock.lerp(drawn_nock, smoothstep(0.14, 0.31, wind))
        };
        let resting_hand =
            right_shoulder + side * 0.18 + forward * 0.12 - up * 0.37 + right_hand * ARCHER_NOCK;
        let pulling_hand = if released {
            drawn_nock - forward * 0.055 * recovery
        } else {
            drawn_nock
        };
        // The reach arcs away from the jacket before returning to the nock.
        // Keep the drawing elbow outside the ribcage as the chest turns.
        let approach = raise * scale;
        let target =
            resting_hand.lerp(pulling_hand, approach) + side * (0.80 * approach * (1. - approach));
        let right_pole = torso.transform_vector3(Vec3::new(1., 0., 1.35)) - up * 0.30;
        self.archer_arm(globals, rig, right, target, right_hand, right_pole);

        for (sign, limb, string) in [
            (1., "npc-bow-upper", "npc-string-upper"),
            (-1., "npc-bow-lower", "npc-string-lower"),
        ] {
            let limb_index = index(limb);
            let string_index = index(string);
            let hinge = self.rig.nodes[limb_index].position;
            let tension = if released { 0. } else { 0.20 * draw };
            let bend = Quat::from_rotation_x(-sign * tension);
            let tip_local = hinge + bend * (self.rig.nodes[string_index].position - hinge);
            let tip = bow_transform.transform_point3(tip_local);
            let line = string_nock - tip;
            globals[limb_index] = rig * bow_transform * matrix(hinge, bend, Vec3::ONE);
            globals[string_index] = rig
                * matrix(
                    tip,
                    Quat::from_rotation_arc(-sign * Vec3::Y, line.normalize()),
                    Vec3::new(1., line.length() / 0.61, 1.),
                );
        }
        // Hide the arrow during recovery and until the next arrow is nocked.
        let arrow = if released {
            0.0001
        } else {
            0.0001 + 0.9999 * smoothstep(0.31, 0.39, wind) * scale
        };
        globals[index("npc-arrow")] = rig * matrix(string_nock, sight, Vec3::splat(arrow));
        let head = index("head");
        if state.dead <= 0. && raise > 0. {
            let original = globals[head];
            let (scale, rest, position) =
                (rig.inverse() * original).to_scale_rotation_translation();
            let aim = rest.slerp(sight * Quat::from_rotation_z(0.025), raise);
            globals[head] = rig * matrix(position, aim, scale);
            // This correction happens after the hierarchy was sampled.
            // Bring the face along with the newly aimed head.
            let correction = globals[head] * original.inverse();
            for (node, m) in self.rig.nodes.iter().zip(globals) {
                if node.parent == head as i32 {
                    *m = correction * *m;
                }
            }
        }
        // Keep the release point at the arrow tip even after its held mesh folds away.
        let nock = if released { drawn_nock } else { string_nock };
        Some(rig.transform_point3(nock + forward * 0.90))
    }

    fn is_blade(&self) -> bool {
        matches!(
            self.id.as_str(),
            "pitaya" | "vitoria" | "marujo" | "ferreiro" | "ninja"
        )
    }
    fn blade_pose(&self, time: f32, state: &State) -> Mat4 {
        let t = state.swing;
        let load = smoothstep(0., 0.60, t) * (1. - smoothstep(0.60, 0.96, t));
        let contact = smoothstep(0.55, 1., t) * (1. - smoothstep(1., 1.56, t));
        let follow = smoothstep(0.98, 1.32, t) * (1. - smoothstep(1.32, 1.98, t));
        let still = 1. - smoothstep(0., 0.28, t) * (1. - smoothstep(1.6, 2., t));
        let alt = if state.attack_side < 0. { -1. } else { 1. };
        let guard = state.aim * still;
        let gait = gait_angle(time, state, 8. + 3. * state.sprint);
        let bob = gait.sin() * state.movement;
        let bounce = (2. * gait).cos() * state.movement;
        let breath = (time * 2.8).sin();
        let (reach, roll, sweep, down) = match self.id.as_str() {
            "pitaya" => (0.22, 0.52 * alt, 0.20, 0.14),
            "vitoria" => (0.315, 0.94 * alt, 0.31, 0.17),
            "marujo" => (0.26, 0.36, 0.15, 0.185),
            _ => unreachable!(),
        };
        let mut posture = Vec3::new(
            0.355 + 0.026 * bob + 0.06 * state.sway_x + 0.11 * load
                - 0.115 * contact
                - sweep * follow
                + 0.052 * guard,
            -0.336 + 0.014 * bounce + 0.007 * breath + 0.04 * load
                - 0.058 * contact
                - 0.105 * follow
                - 0.075 * state.sprint
                - 0.053 * state.landing
                + 0.028 * guard
                - 0.052 * state.skill,
            -0.762 + 0.085 * load - reach * contact + 0.04 * follow - 0.036 * guard,
        );
        let mut orient = rotation(
            0.012 + 0.016 * breath + down * load
                - down * 0.67 * contact
                - down * follow
                - 0.14 * state.sprint,
            0.16 + 0.04 * bob - 0.32 * load + (sweep + 0.044) * contact + 0.28 * follow,
            0.07 + 0.045 * bob
                + roll * (0.51 * load - contact - 0.57 * follow)
                + if self.id == "vitoria" {
                    0.95 * guard
                } else {
                    0.15 * guard
                },
        );
        // Blend out the carry pose as the arm swings into the attack.
        let carry = still * (1. - 0.76 * guard);
        let lag = (gait - 0.62).sin() * state.movement;
        match self.id.as_str() {
            "marujo" => {
                posture += Vec3::new(0.054, -0.042 + 0.014 * lag, -0.043 * lag) * carry;
                orient *= rotation(
                    0.09 * carry,
                    (-0.12 + 0.036 * lag) * carry,
                    (-0.156 + 0.047 * lag) * carry,
                );
            }
            "pitaya" => {
                posture.y += 0.128 * contact;
                posture += Vec3::new(-0.086, -0.065 + 0.016 * bounce, 0.055 - 0.036 * lag) * carry;
                orient *= rotation(-0.172 * carry, 0.17 * carry, (-0.34 + 0.045 * bob) * carry);
            }
            _ => {
                // Show the broad face of Iara's leaf and bend the petiole
                // towards the wrist. The swing keeps its original reach.
                posture += Vec3::new(0.028, -0.061, 0.098 + 0.016 * bob) * carry;
                orient *= rotation(0.143 * carry, 0.038 * carry, (0.126 + 0.064 * lag) * carry);
            }
        }
        matrix(posture, orient, Vec3::splat(0.91))
    }
    fn weapon_pose(
        &self,
        node: &Node,
        time: f32,
        state: &State,
        gesture: Option<ability::Gesture>,
    ) -> Mat4 {
        let plant = matches!(self.rig.kind, Kind::Weapon);
        let move_amount = state.movement.clamp(0.0, 1.0);
        let aim = ease(state.aim);
        let sprint = ease(state.sprint.max(state.running)) * (1.0 - aim);
        let mut kick = state.kick.max(state.attack).clamp(0.0, 1.0);
        let skill = ease(state.skill.max(state.special));
        let dead = ease(state.dead);
        let reload = state.reload.clamp(0.0, 1.0);
        let lift = smoothstep(0.0, 0.27, reload) * (1.0 - smoothstep(0.72, 1.0, reload));
        let action = smoothstep(0.18, 0.40, reload) * (1.0 - smoothstep(0.65, 0.84, reload));
        let insert = smoothstep(0.42, 0.60, reload) * (1.0 - smoothstep(0.74, 0.90, reload));
        let settling = smoothstep(0.65, 0.82, reload) * (1.0 - smoothstep(0.87, 1.0, reload));
        let gait = gait_angle(time, state, 7.6 + 4.0 * sprint);
        let bob = gait.sin() * move_amount;
        let step = (gait * 2.0).cos() * move_amount;
        let inertia = 1.0 - aim * 0.85;
        let breath = (time * 2.1 + state.phase).sin();
        let surge = (time * 7.0 + state.phase).sin();
        let bow_pull =
            (0.035 + 0.10 * aim + 0.12 * skill + 0.15 * state.draw) * (1.0 - kick) + 0.14 * action;
        let bow_release = smoothstep(0.18, 0.85, kick);
        let bow_nock = bow_pull - 0.169 * bow_release;
        let mut pos = node.position;
        let mut scale = Vec3::ONE;
        let mut angles = Vec3::ZERO;
        if node.name == "weapon-charge" && node.parent >= 0 {
            let mount = &self.rig.nodes[node.parent as usize].name;
            if (mount == "pod-a" && state.attack_side > 0.)
                || (mount == "pod-b" && state.attack_side <= 0.)
            {
                kick = 0.;
            }
        }
        let steam_angle = -0.58 * action + 0.018 * kick;
        match node.name.as_str() {
            "fps" if matches!(self.id.as_str(), "maracuja" | "cebola") => {
                return Mat4::IDENTITY;
            }
            "pod-a" | "pod-b" => {
                let side = if node.name == "pod-a" { 1. } else { -1. };
                let active = (node.name == "pod-b") == (state.attack_side > 0.);
                let recoil = if active { kick } else { 0. };
                let spread = if self.id == "cebola" { 0.416 } else { 0.462 };
                let twist = side * (0.47 - 0.10 * aim + 0.18 * lift - 0.06 * action);
                let tilt = 0.166 + 0.072 * aim + 0.113 * recoil - 0.22 * sprint + 0.22 * action;
                pos = Vec3::new(
                    side * (spread - 0.142 * aim - 0.072 * lift + 0.029 * sprint)
                        + 0.013 * bob
                        + 0.08 * state.sway_x,
                    -0.332
                        + 0.178 * aim
                        + (0.008 * breath + 0.018 * side * bob + 0.011 * step) * inertia
                        - 0.060 * sprint
                        - 0.036 * state.landing
                        + 0.038 * state.sway_y
                        + 0.029 * recoil
                        + 0.035 * skill
                        - 0.039 * lift
                        + 0.035 * insert
                        - 0.6 * dead,
                    -0.763 - 0.085 * aim + 0.064 * recoil + 0.072 * lift + 0.025 * side * bob,
                );
                let swell = 1. + 0.07 * recoil + 0.12 * skill + 0.044 * insert;
                scale = Vec3::new(swell, swell, 1. - 0.14 * recoil + 0.07 * skill);
                angles = Vec3::new(
                    tilt,
                    twist,
                    side * (0.09 + 0.48 * lift - 0.32 * insert) + 0.048 * bob,
                );
            }
            "shield-arm" => {
                let lift = state.shield_lift;
                let forge = self.id == "ferreiro";
                let at = if forge {
                    Vec3::new(-0.35, -0.18, -0.78)
                } else {
                    Vec3::new(-0.512, -0.285, -0.654)
                };
                let tilt = Quat::from_rotation_y(-0.46 - 0.18 * (1. - lift))
                    * Quat::from_rotation_x(0.41 - 0.32 * (1. - lift));
                return Mat4::from_rotation_translation(tilt, at + Vec3::new(-0.16, -1.18, 0.12) * (1. - lift));
            }
            "fps" | "forge-arm" if self.id == "ferreiro" => {
                return handling::hammer(time, state, node.name == "forge-arm");
            }
            "lily-arm" if self.id == "vitoria" => {
                return handling::blade_arm(
                    self.blade_pose(time, state),
                    node.position,
                    node.data.tip,
                    1.,
                );
            }
            "knife-arm" if self.id == "ninja" => {
                let side = node.position.x.signum();
                return handling::blade_arm(
                    armamento::knives(time, state, side < 0.),
                    node.position,
                    node.data.tip,
                    side,
                );
            }
            "fps" | "pitaya-left" if self.id == "pitaya" => {
                let left = node.name == "pitaya-left";
                let active = left == (state.attack_side < 0.);
                let sign = if left { -1. } else { 1. };
                let sweep =
                    smoothstep(0.4, 1., state.swing) * (1. - smoothstep(1., 1.88, state.swing));
                let reach = self.blade_pose(
                    time,
                    &State {
                        swing: if active { state.swing } else { 0. },
                        attack_side: 1.,
                        sway_x: sign * state.sway_x,
                        gait: state.gait + if left { PI } else { 0. },
                        ..*state
                    },
                );
                let mirror = Mat4::from_scale(Vec3::new(sign, 1., 1.));
                let withdraw = if active { 0. } else { sweep };
                let shift = Vec3::new(
                    sign * (0.116 + 0.039 * withdraw),
                    -0.032 * withdraw,
                    0.046 * withdraw,
                );
                return Mat4::from_translation(shift) * mirror * reach * mirror;
            }
            "fps" | "ninja-left" if self.id == "ninja" => {
                return armamento::knives(time, state, node.name == "ninja-left");
            }
            "fps" if self.is_blade() => return self.blade_pose(time, state),
            "fps" if self.id == "roqueiro" => return handling::guitar(time, state),
            "fps" => {
                let [x, y, z, yaw, roll, pitch] = if plant {
                    handling::plant_grip(&self.id)
                } else {
                    self.rig.nodes[0].data.weapon_pose
                };
                let side = x.signum();
                // The viewmodel sits below and slightly beside the reticle.
                // Pivot around the muzzle when sighting down a plant stem,
                // so the bloom follows the shot instead of the hip-fire cant.
                let aimed_rot = if plant {
                    rotation(0.24, side * 0.067, roll * 0.38)
                } else {
                    rotation(0., side * 0.01, roll * 0.38)
                };
                let muzzle = self
                    .rig
                    .muzzle
                    .map_or(Vec3::ZERO, |i| self.rig.nodes[i].position);
                let sight = aimed_rot * muzzle;
                let hip_pos = Vec3::new(x, y, z);
                let aim_pos = Vec3::new(-sight.x, -sight.y - 0.043, z - 0.04);
                pos = hip_pos.lerp(aim_pos, aim * (1.0 - lift));
                let weight = match self.id.as_str() {
                    "melancia" | "cacau" | "bomba" | "coco" | "ferreiro" => 1.36,
                    "maquinista" => 1.18,
                    "bambu" | "hortela" | "lirio" | "lavanda" | "arqueiro" => 0.72,
                    _ => 1.0,
                };
                // A light grip pivots at the wrist, a heavy one rides lower,
                // with the shoulder absorbing more of the recoil.
                let lag = (gait - weight * 0.48).sin() * move_amount * inertia;
                let wrist = match self.id.as_str() {
                    "geada" | "apicultor" | "pimenta" | "lirio" | "hortela" => 1.35,
                    "mergulhador" | "bambu" | "arqueiro" => 0.54,
                    _ => 1. / weight,
                };
                let (skill_pitch, skill_yaw, skill_roll, skill_raise) = match self.id.as_str() {
                    "pimenta" | "orquidea" | "lirio" | "faroleiro" => (0.27, 0.06, 0.12, 0.065),
                    "melancia" | "bomba" | "coco" => (0.31, -0.08, -0.15, 0.075),
                    "hortela" | "lavanda" | "maracuja" | "vitoria" => (-0.16, -0.12, 0.15, 0.11),
                    "cacau" | "milho" | "ferreiro" | "maquinista" => (0.17, 0.04, -0.11, 0.04),
                    "pitaya" | "bambu" | "arqueiro" => (0.07, 0.06, 0.18, 0.015),
                    "apicultor" => (0.10, 0.14, 0.21, 0.045),
                    _ => (0.15, 0.07, 0.12, 0.04),
                };
                // The authored gesture carries the wrist. Keep a small amount
                // of the charge lift while the weapon body still powers up.
                let carry = if gesture.is_some() { 0.20 } else { 1. };
                let skill_motion = carry * skill * (1.0 - lift) * (1.0 - aim * 0.70);
                pos += Vec3::new(
                    0.017 * bob * inertia * wrist
                        + 0.017 * state.sway_x * inertia
                        + side * (0.065 * sprint + 0.072 * lift + skill_motion * 0.032 * surge),
                    0.010 * step * inertia * weight
                        + 0.012 * state.sway_y * inertia
                        + 0.014 * lag * (1. - wrist)
                        - 0.082 * sprint
                        - 0.13 * lift
                        + 0.004 * breath * (1.0 - aim)
                        - 0.017 * settling
                        + skill_motion * skill_raise,
                    0.091 * kick * weight + 0.033 * sprint + 0.061 * lift
                        - skill_motion * 0.052
                        - 0.029 * lag * wrist,
                );
                pos.y -= state.landing * 0.025 + dead * 0.36;
                pos.z += dead * 0.16;
                pos.x += dead * 0.10;
                let charge = if self.id == "milho" {
                    ease(state.pop_load)
                } else {
                    0.
                };
                let pop = if self.id == "milho" {
                    ease(state.pop_burst)
                } else {
                    0.
                };
                let glide = if self.id == "orquidea" {
                    ease(state.glide)
                } else {
                    0.
                };
                let tow = if self.id == "mergulhador" {
                    ease(state.tow)
                } else {
                    0.
                };
                pos.y -= 0.043 * charge + 0.05 * pop + 0.055 * glide;
                pos.z += 0.04 * charge + 0.065 * pop - 0.035 * tow;
                pos.x += side * (0.035 * glide + 0.030 * tow);
                let offset = rotation(
                    0.21 * kick * wrist + 0.10 * pop - 0.12 * charge - 0.12 * glide - 0.065 * tow
                        + 0.017 * step * inertia
                        + 0.027 * lag * wrist
                        - 0.32 * lift
                        - 0.23 * sprint
                        + skill_motion * (skill_pitch + surge * 0.065)
                        - dead * 0.76
                        + 0.022 * state.sway_y * inertia
                        + 0.035 * state.landing,
                    0.028 * state.sway_x * inertia
                        + side * (0.35 * sprint + 0.48 * lift + skill_motion * skill_yaw)
                        + state.tow_yaw.clamp(-1.0, 1.0) * tow * 0.12,
                    -0.024 * lag * wrist
                        + side
                            * (-0.31 * sprint - 0.35 * lift
                                + skill_motion * (skill_roll + 0.032 * surge)
                                - 0.025 * settling
                                - dead * 0.42
                                - 0.058 * kick * (wrist - 0.70)),
                );
                let rot = rotation(pitch, yaw, roll).slerp(aimed_rot, aim * (1.0 - lift)) * offset;
                return matrix(pos, rot, scale);
            }
            "weapon-body" => {
                angles.z = 0.012 * breath * (1.0 - aim);
                if plant {
                    let soft = if matches!(self.id.as_str(), "bambu" | "coco" | "cacau") {
                        0.60
                    } else {
                        1.0
                    };
                    let swell = 1.0 + 0.15 * skill + 0.10 * action + 0.012 * breath * (1.0 - aim);
                    scale = Vec3::new(
                        swell + 0.093 * kick * soft,
                        swell + 0.075 * kick * soft,
                        1.0 - 0.13 * kick * soft - 0.09 * action + 0.06 * insert + 0.09 * skill,
                    );
                    angles.x = 0.035 * (gait - 0.5).sin() * move_amount * inertia
                        - 0.075 * kick
                        - 0.07 * action;
                    angles.z += 0.02 * surge * skill;
                    let pivot = Vec3::new(0.0, 0.01, 0.12);
                    return Mat4::from_translation(pivot)
                        * matrix(pos, rotation(angles.x, angles.y, angles.z), scale)
                        * Mat4::from_translation(-pivot);
                }
            }
            "weapon-charge" => {
                // A muzzle crown grows from each seed throat or metal barrel.
                // Skill lasts longer than the shot pulse and energizes the
                // individual geometry underneath the world-space effects.
                let power =
                    (skill * (0.87 + 0.12 * surge) + 0.64 * kick).clamp(0.0, 1.5) * (1.0 - lift);
                let amplitude = if matches!(
                    self.id.as_str(),
                    "orquidea" | "lirio" | "maracuja" | "vitoria" | "roqueiro"
                ) {
                    1.60
                } else {
                    1.15
                };
                scale = Vec3::new(
                    0.0003 + amplitude * power,
                    0.0003 + amplitude * power,
                    0.0003 + power * (0.7 + 0.4 * kick),
                );
                angles.z = time * (0.62 + 2.25 * skill) + 0.33 * kick;
                pos.z -= 0.035 * kick + 0.025 * skill;
            }
            "rotor" => {
                angles.z = if state.spin == 0.0 {
                    time * 1.45 + kick * 0.32 + skill * 0.54
                } else {
                    state.spin
                };
                angles.z += PI * 2.0 * insert;
            }
            "corn-husk" => {
                // The sheath is already fitted to the grain at rest. It may
                // peel away on recoil or reload but never fold through it.
                let radial = node.position - Vec3::Y * 0.032;
                let axis = Vec3::NEG_Z.cross(radial).normalize_or_zero();
                let ripple = (time * 2.8 + pos.x * 19.0).sin();
                let open = 0.045 * kick + 0.087 * skill + 0.24 * action + 0.008 * (1.0 + ripple);
                return matrix(pos, Quat::from_axis_angle(axis, open), scale);
            }
            "weapon-leaf" | "weapon-petal" => {
                let tip = node.data.tip - node.position;
                let outward = Vec3::new(tip.x, tip.y, 0.0).normalize_or_zero();
                // The closed shape hugs the fruit. Rotate the forward edge
                // away from the rind, even during the return from recoil.
                let tangent = Vec3::NEG_Z.cross(outward);
                let petal = node.name == "weapon-petal";
                let ripple = (time * 3.1 + node.position.x * 13.0 + node.position.z * 8.0).sin();
                let opening = if petal {
                    0.28 * skill + 0.16 * kick + 0.32 * action - 0.12 * insert
                } else {
                    0.12 * kick + 0.08 * sprint + 0.19 * action + 0.10 * skill
                };
                if tangent.length_squared() > 0.1 {
                    let flutter = 0.019 * (1.0 + ripple) + 0.022 * bob;
                    let angle = (opening + flutter).clamp(0., if petal { 0.4 } else { 0.26 });
                    let rot = Quat::from_axis_angle(tangent, angle);
                    return matrix(pos, rot, scale);
                }
            }
            "support" | "fret-0" | "fret-1" | "fret-2" | "fret-3" if self.id == "roqueiro" => {
                let (slide, curl) = handling::fret(state, &node.name);
                pos.z += slide - 0.03945 * (2. * action + skill);
                angles.z = curl;
            }
            // The grip is built around the receiver and follows its full
            // transform. Only the steam shotgun opens at a separate hinge.
            "support"
                if matches!(
                    self.id.as_str(),
                    "arqueiro" | "mergulhador" | "bomba" | "cuspidor" | "medico"
                ) => {}
            "support" if self.id == "maquinista" => {
                let hinge = Vec3::new(0., 0.034, -0.13);
                // The rivet rifle replaces the hinged barrels with a fixed stock.
                angles.x = steam_angle * (1. - ease(state.form));
                pos = hinge + rotation(angles.x, 0., 0.) * (pos - hinge);
            }
            "support" => {
                pos.z += 0.035 * lift;
                angles = Vec3::new(0.045 * lift, 0.0, 0.055 * lift);
                match self.id.as_str() {
                    "marujo" => {
                        pos.z += 0.10 * action;
                        pos.y += 0.012 * kick;
                        angles.x -= 0.16 * action;
                    }
                    "geada" => {
                        pos.y += 0.055 * action;
                        angles.x -= 0.12 * action;
                    }
                    "apicultor" => {
                        pos.z += 0.10 * action;
                        pos.x -= 0.065 * action;
                        pos.y += 0.055 * insert;
                        angles.z += 0.22 * action;
                    }
                    "ferreiro" => {
                        pos.y += 0.075 * action;
                        pos.z += 0.11 * insert;
                        angles.z += 0.22 * action;
                    }
                    "cartografo" => {
                        pos.z += 0.040 * action;
                        pos.y += 0.023 * action;
                        angles.x -= 0.085 * action;
                    }
                    _ => {}
                }
            }
            "hammer" => {
                angles.x = -0.16 + 0.96 * kick - 0.82 * action + 0.33 * settling - 0.20 * skill
            }
            "bubbles" => {
                angles.z = if state.spin == 0.0 {
                    time * 1.6 + 0.12 * kick + 0.2 * skill
                } else {
                    state.spin
                };
                pos.y += 0.007 * (time * 8.0).sin() + 0.01 * skill;
                scale = Vec3::splat(1.0 + 0.12 * kick + 0.19 * skill);
            }
            "valve" => angles.y = time * 0.30 + PI * 1.5 * insert + 1.3 * kick + skill * surge,
            "harpoon" => {
                pos.z += -0.14 * kick + 0.22 * action - 0.025 * skill;
                scale.z = 1.0 - 0.09 * action;
            }
            "crystal" | "aura" => {
                let spin = if state.spin == 0.0 {
                    time * 0.85
                } else {
                    state.spin
                };
                let crystal = node.name == "crystal";
                angles.z = if crystal { spin * 0.43 } else { -spin };
                if crystal {
                    pos.z -= 0.025 * kick + 0.008 * (time * 3.4).sin();
                } else {
                    angles.y = 0.16 * (time * 2.8).sin();
                }
                scale = Vec3::splat(1.0 + 0.32 * skill + 0.21 * kick - 0.11 * action);
            }
            "strum" => {
                let stroke = handling::stroke(state);
                angles.z = -0.13 - 0.21 * stroke
                    + (time * 22.).sin() * skill * 0.30
                    + 0.035 * (time * 5.).sin();
                angles.x = 0.22 * action;
                pos.x -= 0.038 * stroke + 0.02 * skill;
            }
            "sparks" => {
                scale = Vec3::splat(
                    (0.005 + (0.99 * kick + 0.92 * skill) * (1. + 0.06 * (time * 19.0).sin()))
                        * (1.0 - action * 0.997),
                );
                angles.z = 0.10 * (time * 17.0).sin() + 0.20 * kick;
            }
            "cartridge" => {
                pos.y += 0.13 * action;
                pos.z += 0.09 * action - 0.04 * insert;
                angles.x = 0.33 * action;
            }
            "fuse" => {
                angles.z = time * 4.0;
                scale = Vec3::splat(
                    (0.70 + 0.14 * (time * 23.0).sin() + 0.72 * kick + 0.45 * skill)
                        * (1.0 - lift * 0.999),
                );
            }
            "hive-chamber" => {
                angles.z = time * 0.24 + 1.08 * kick + PI * 2.0 * insert + skill * surge * 0.45;
                pos.z += 0.055 * action;
            }
            "hive-lid" => {
                angles.y = 1.25 * action + 0.24 * skill;
                angles.z = 0.24 * action;
            }
            "honey-drop" => {
                scale = Vec3::splat(0.43 + 0.72 * skill + 0.54 * kick + 0.16 * breath);
                pos.z -= 0.10 * kick;
            }
            "steam-barrels" => angles.x = steam_angle,
            "steam-shells" => {
                pos.z += 0.20 * action;
                pos.y += 0.035 * action;
                angles.x = -0.25 * action;
                scale = Vec3::splat(1.0 - 0.82 * action * (1.0 - insert));
            }
            "steam-needle" => angles.x = 0.58 * kick + 0.90 * skill + 0.23 * surge,
            "steam-valve" => angles.y = 1.35 * kick + PI * 2.0 * insert + skill * surge * 0.65,
            "forge-piston" => pos.z += 0.125 * kick + 0.06 * skill - 0.04 * settling,
            "forge-drum" => {
                angles.z = 0.78 * kick + PI * 2.0 * insert + skill * surge * 0.22;
                pos.y += 0.135 * action;
                pos.z += 0.04 * action;
            }
            "forge-striker" => angles.x = -0.92 * kick + 0.44 * action - 0.17 * skill,
            "bow-upper" | "bow-lower" => {
                let sign = if node.name == "bow-upper" { 1.0 } else { -1.0 };
                angles.x = sign * bow_pull * 1.14;
            }
            "string-upper" | "string-lower" => {
                let sign = if node.name == "string-upper" {
                    1.0
                } else {
                    -1.0
                };
                let hinge = Vec3::new(0.0, sign * 0.17, -0.27);
                let new_tip =
                    hinge + rotation(sign * bow_pull * 1.14, 0.0, 0.0) * (node.position - hinge);
                let rest_nock = Vec3::new(0.0, 0.045, 0.05);
                let new_nock = rest_nock + Vec3::Z * bow_nock;
                let from = rest_nock - node.position;
                let to = new_nock - new_tip;
                let orient = Quat::from_rotation_arc(from.normalize(), to.normalize());
                let basis = Quat::from_rotation_arc(Vec3::Y, from.normalize());
                return Mat4::from_translation(new_tip)
                    * Mat4::from_quat(orient * basis)
                    * Mat4::from_scale(Vec3::new(1.0, to.length() / from.length(), 1.0))
                    * Mat4::from_quat(basis.inverse());
            }
            "arrow" => {
                pos.z += bow_nock;
                let ready = (1.0 - smoothstep(0.08, 0.30, kick))
                    * (1.0 - lift * (1.0 - smoothstep(0.48, 0.67, reload)));
                scale = Vec3::splat(0.0001 + 0.9999 * ready);
            }
            "draw-hand" | "draw-fingers" => {
                pos.z += bow_pull + 0.048 * bow_release;
                if node.name == "draw-fingers" {
                    // Unhook the three pads at the knuckles as the string
                    // springs forward. The wrist follows through separately.
                    angles.y = -0.62 * bow_release;
                }
            }
            "injector-left" | "injector-right" => {
                let left = node.name == "injector-left";
                let active = left == (state.shot_index % 2 == 0);
                pos.z += 0.075 * action + 0.018 * aim + 0.087 * kick * f32::from(active);
            }
            "compass-needle" => {
                angles.y = 0.30 * (time * 1.1).sin() * (1. - aim)
                    + 0.25 * kick
                    + 2. * PI * skill
                    + 1.1 * insert;
            }
            _ => {}
        }
        matrix(pos, rotation(angles.x, angles.y, angles.z), scale)
    }
}

#[cfg(test)]
fn intersects_edge(from: Vec3, to: Vec3, tri: [Vec3; 3]) -> Option<Vec3> {
    let direction = to - from;
    let ab = tri[1] - tri[0];
    let ac = tri[2] - tri[0];
    let h = direction.cross(ac);
    let determinant = ab.dot(h);
    if determinant.abs() < 1e-10 {
        return None;
    }
    let offset = from - tri[0];
    let u = offset.dot(h) / determinant;
    let q = offset.cross(ab);
    let v = direction.dot(q) / determinant;
    let position = ac.dot(q) / determinant;
    (u >= 0. && v >= 0. && u + v <= 1. && (0.0..=1.0).contains(&position))
        .then(|| from.lerp(to, position))
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Model {
        // Standalone joint checks bypass the shared pose pass.
        fn plant_pose(&self, node: &Node, time: f32, state: &State) -> Mat4 {
            self.plant_joint(node, time, state, ability::sample(&self.id, state))
        }
    }

    #[test]
    fn corn_leaves_wrap_the_cob_in_every_stance() {
        let model = actor("milho");
        let nodes = &model.rig.nodes;
        let parent = |k: usize| usize::try_from(nodes[k].parent).ok();
        let body = model
            .parts
            .iter()
            .position(|part| {
                parent(part.node).is_some_and(|i| nodes[i].name == "corn-head")
                    && part.surface == 2
                    && part.vertices.len() > 5000
            })
            .unwrap();
        let leaves: Vec<_> = model
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| {
                parent(part.node)
                    .and_then(parent)
                    .is_some_and(|i| nodes[i].name == "cob-leaf")
                    && part.surface == 1
            })
            .collect();
        assert_eq!(leaves.len(), 6);
        // Measure the outside of every row in the leaning cob's own frame.
        let radius = |p: Vec3| (p.x - 0.045 - (p.y - 1.16) * 0.075).hypot(p.z * 1.15);
        let band = |y: f32| (y * 100.).clamp(0., 199.) as usize;
        let mut kernel = [0f32; 200];
        for v in &model.parts[body].vertices {
            if v[6] > v[7] {
                let p = Vec3::from_slice(v);
                let r = &mut kernel[band(p.y)];
                *r = r.max(radius(p));
            }
        }
        assert!(kernel.iter().filter(|&&r| r > 0.32).count() > 55);
        for i in 0..48 {
            let t = i as f32 / 47.;
            let pose = model.pose(
                t * 5.,
                &State {
                    movement: 1.,
                    attack: (t * 18.).sin().max(0.),
                    skill: t,
                    pop_load: (t * 12.).sin().max(0.),
                    pop_burst: (t * 16.).cos().max(0.),
                    surge: if i < 24 { 0. } else { 1. },
                    ..Default::default()
                },
            );
            for &(i, _) in &leaves {
                let to_cob = pose.matrices[body].inverse() * pose.matrices[i];
                for v in pose.points(&model, i) {
                    let p = to_cob.transform_point3(v);
                    assert!(
                        radius(p) > kernel[band(p.y)] + 0.002,
                        "leaf cuts through cob at {p:?} t={t}"
                    );
                }
            }
        }
    }

    #[test]
    fn weapon_leaves_stay_rooted_and_open_away_from_the_barrel() {
        // Check the exported pivots in the moving weapon's frame. A reversed
        // axis looks fine at rest but drives the leaf into the fruit on fire.
        for id in PLANT_IDS {
            let Some(model) = weapon(id) else { continue };
            let nodes = &model.rig.nodes;
            let parent = |i: usize| usize::try_from(nodes[i].parent).ok();
            let mut leaves = Vec::new();
            for (i, part) in model.parts.iter().enumerate() {
                let Some(pivot) = parent(part.node).and_then(parent) else {
                    continue;
                };
                let hinge = &nodes[pivot];
                if matches!(hinge.name.as_str(), "weapon-leaf" | "weapon-petal") {
                    let tip = hinge.data.tip - hinge.position;
                    let outward = Vec3::new(tip.x, tip.y, 0.).normalize();
                    let mount = parent(pivot).unwrap();
                    let body = model
                        .parts
                        .iter()
                        .position(|part| parent(part.node) == Some(mount))
                        .unwrap();
                    leaves.push((i, body, hinge.position, outward));
                }
            }
            if leaves.is_empty() {
                assert!(matches!(id, "vitoria" | "pitaya" | "milho"), "{id}");
                continue;
            }
            for i in 0..=16 {
                let t = i as f32 / 16.;
                let pose = model.pose(
                    t * 3.,
                    &State {
                        movement: 1.,
                        sprint: 1. - t,
                        aim: t,
                        kick: (t * 17.).sin().max(0.),
                        skill: (t * 12.).sin().max(0.),
                        reload: t,
                        surge: t,
                        ..Default::default()
                    },
                );
                for &(part, body, root, outward) in &leaves {
                    let local = pose.matrices[body].inverse() * pose.matrices[part];
                    let opening = local.transform_vector3(Vec3::NEG_Z).dot(outward);
                    assert!(
                        local.transform_point3(root).distance(root) < 0.0002,
                        "{id} {part} {t}"
                    );
                    assert!(opening >= -0.0002, "{id} {part} {t} {opening}");
                    if i == 7 {
                        assert!(opening > 0.06, "stuck hinge {id} {part}");
                    }
                }
            }
        }
    }

    #[test]
    fn banana_petals_clear_the_peel_from_rest_to_full_opening() {
        let model = weapon("bananeira").unwrap();
        let nodes = &model.rig.nodes;
        let parent = |i: usize| usize::try_from(nodes[i].parent).ok();
        let peel = model
            .parts
            .iter()
            .position(|part| {
                part.surface == 0
                    && parent(part.node).is_some_and(|i| nodes[i].name == "weapon-body")
            })
            .unwrap();
        let petals: Vec<_> = model
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| {
                parent(part.node)
                    .and_then(parent)
                    .is_some_and(|i| nodes[i].name == "weapon-petal")
            })
            .collect();
        assert_eq!(petals.len(), 2);
        for t in [0., 0.25, 0.5, 0.75, 1.] {
            let pose = model.pose(
                t,
                &State {
                    aim: t,
                    kick: t,
                    reload: 0.4 * t,
                    ..Default::default()
                },
            );
            for &(i, petal) in &petals {
                let to_peel = pose.matrices[peel].inverse() * pose.matrices[i];
                let mut gap = f32::INFINITY;
                for v in &petal.vertices {
                    let p = to_peel.transform_point3(Vec3::from_slice(v));
                    // Compare the height of each blade to the upper peel at
                    // that spot, allowing for the spacing of the mesh rings.
                    for q in &model.parts[peel].vertices {
                        if (p.x - q[0]).abs() < 0.012 && (p.z - q[2]).abs() < 0.012 {
                            gap = gap.min(p.y - q[1]);
                        }
                    }
                }
                assert!(
                    gap.is_finite() && gap > 0.005,
                    "petal {i}, phase {t}, gap {gap}"
                );
            }
        }
    }

    #[test]
    fn corn_husks_clear_the_grains_during_recoil_and_reload() {
        let model = weapon("milho").unwrap();
        let nodes = &model.rig.nodes;
        // A surge mount can be attached directly to the root. Only the
        // original leaves have a second ancestor and a corn-husk pivot.
        let parent = |index: usize| usize::try_from(nodes[index].parent).ok();
        let body = model
            .parts
            .iter()
            .position(|part| {
                parent(part.node).is_some_and(|i| nodes[i].name == "weapon-body")
                    && part.vertices.len() > 5000
            })
            .unwrap();
        let husks: Vec<_> = model
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| {
                parent(part.node)
                    .and_then(parent)
                    .is_some_and(|i| nodes[i].name == "corn-husk")
            })
            .collect();
        assert_eq!(husks.len(), 4);
        let radius = |p: Vec3| p.x.hypot(p.y - 0.032);
        // The little sepals on the stock once cut right through the four
        // moving blades. Above the collar each one needs its own sector,
        // including during a reload when the long blades peel away.
        let socket = model
            .parts
            .iter()
            .find(|p| p.node == model.parts[body].node && p.surface == 1)
            .unwrap();
        let shoulders: Vec<_> = socket
            .vertices
            .iter()
            .map(|v| Vec3::from_slice(v))
            // The stem behind the shoulder is now continuous with the cup.
            .filter(|&p| p.z < 0.20 && radius(p) > 0.148)
            .collect();
        assert!(!shoulders.is_empty());
        let angle = |p: Vec3| p.x.atan2(p.y - 0.032);
        let band = |z: f32| ((z + 0.28) * 100.).clamp(0., 39.) as usize;
        let mut outer = [0f32; 40];
        for v in &model.parts[body].vertices {
            let pt = Vec3::from_slice(v);
            if v[6] > v[7] && (-0.248..=0.083).contains(&pt.z) {
                let z = band(pt.z);
                outer[z] = outer[z].max(radius(pt));
            }
        }
        assert!(outer.iter().filter(|&&r| r > 0.1).count() >= 30);
        for (surge, i) in [0., 0.5, 1.]
            .into_iter()
            .flat_map(|s| (0..=32).map(move |i| (s, i)))
        {
            let t = i as f32 / 32.;
            let pose = model.pose(
                t * 4.,
                &State {
                    surge,
                    aim: t,
                    reload: t,
                    kick: (t * 19.).sin().max(0.),
                    skill: (t * 13.).sin().max(0.),
                    movement: 1.,
                    ..Default::default()
                },
            );
            let inv = pose.matrices[body].inverse();
            for &(j, part) in &husks {
                let to_cob = inv * pose.matrices[j];
                let mut first = f32::INFINITY;
                let mut last = f32::NEG_INFINITY;
                for v in &part.vertices {
                    let p = to_cob.transform_point3(Vec3::from_slice(v));
                    assert!(
                        radius(p) > outer[band(p.z)] + 0.003,
                        "husk {j}, t={t}, p={p:?}"
                    );
                    if p.z > 0.01 && radius(p) > 0.144 {
                        first = first.min(angle(p));
                        last = last.max(angle(p));
                    }
                }
                assert!(first < last);
                for &p in &shoulders {
                    assert!(
                        angle(p) < first - 0.01 || angle(p) > last + 0.01,
                        "sepal inside husk {j}, t={t}, p={p:?}, arc={first}..{last}"
                    );
                }
            }
        }
    }

    fn verify_model(model: Model, fps: bool) {
        assert!(model.size.min_element() > 0.0);
        assert!(!model.parts.is_empty());
        for part in &model.parts {
            assert!(!part.vertices.is_empty());
            assert!(
                part.surface <= 8,
                "{} invalid surface {}",
                model.id,
                part.surface
            );
            assert_eq!(part.indices.len() % 3, 0);
            assert!(part
                .indices
                .iter()
                .all(|i| (*i as usize) < part.vertices.len()));
            assert!(part.vertices.iter().flatten().all(|f| f.is_finite()));
        }
        let still = model.pose(0.0, &State::default());
        let action = model.pose(
            0.71,
            &State {
                movement: 0.9,
                attack: 0.68,
                special: 0.23,
                kick: 0.73,
                aim: 0.42,
                reload: 0.3,
                skill: 0.38,
                sprint: 0.71,
                hurt: 0.18,
                impulse: Vec3::new(0.7, 0., -0.6),
                ..State::default()
            },
        );
        let collapsed = model.pose(
            2.38,
            &State {
                dead: 1.0,
                ..State::default()
            },
        );
        for pose in [&still, &action, &collapsed] {
            assert_eq!(pose.matrices.len(), model.parts.len());
            assert!(pose
                .matrices
                .iter()
                .all(|m| m.is_finite() && m.determinant().abs() > 0.0));
            assert!(pose.muzzle.is_finite());
        }
        assert_ne!(still.matrices, action.matrices);
        if fps {
            assert!(action.muzzle.length() > 0.3);
            let aimed = model.pose(
                0.0,
                &State {
                    aim: 1.0,
                    ..State::default()
                },
            );
            if model.is_blade() {
                // Keep the guard on the carrying side and drive the edge
                // towards the target at the end of the wind-up.
                let strike = model.pose(
                    0.,
                    &State {
                        swing: 1.,
                        ..Default::default()
                    },
                );
                assert!(
                    aimed.muzzle.x > 0.08 && strike.muzzle.z < still.muzzle.z - 0.035,
                    "{} idle {:?}, aimed {:?}, strike {:?}",
                    model.id,
                    still.muzzle,
                    aimed.muzzle,
                    strike.muzzle
                );
            } else if model.id == "roqueiro" {
                for tip in [still.muzzle, aimed.muzzle] {
                    assert!(tip.x < -0.59 && tip.y < -0.15 && tip.z < -0.43, "{tip:?}");
                }
            } else {
                let center = (aimed.emitters[0] + aimed.emitters[1]) * 0.5;
                assert!(center.x.abs() < 0.015 && center.y.abs() < 0.065);
            }
        } else {
            assert_ne!(still.matrices, collapsed.matrices);
        }
    }

    #[test]
    fn all_actors_and_weapons_decode_and_pose() {
        for id in PLANT_IDS.into_iter().chain(ZOMBIE_IDS) {
            let model = actor(id);
            assert_eq!(model.id, id);
            verify_model(model, false);
        }
        for id in PLANT_IDS.into_iter().chain(UNDEAD_WEAPON_IDS) {
            if id == "dioneia" {
                assert!(weapon(id).is_none());
                continue;
            }
            let model = weapon(id).unwrap();
            assert_eq!(model.id, id);
            verify_model(model, true);
        }
    }

    #[test]
    fn surges_grow_and_retract_within_the_lifetime() {
        assert_eq!(surge_blend(7., 7.), 0.);
        assert_eq!(surge_blend(6.5, 7.), 1.);
        assert!(surge_blend(6.84, 7.) > 0.4 && surge_blend(6.84, 7.) < 0.6);
        assert_eq!(surge_blend(0.5, 7.), 1.);
        assert!(surge_blend(0.19, 7.) > 0.4 && surge_blend(0.19, 7.) < 0.6);
        assert_eq!(surge_blend(0., 7.), 0.);
    }

    #[test]
    fn each_hero_has_an_articulated_reversible_surge_form() {
        for id in PLANT_IDS.into_iter().chain(UNDEAD_WEAPON_IDS) {
            let model = actor(id);
            let state = State {
                movement: 0.4,
                attack: 0.2,
                ..Default::default()
            };
            let base = model.pose(1.2, &state);
            let middle = model.pose(
                1.2,
                &State {
                    surge: 0.5,
                    ..state
                },
            );
            let grown = model.pose(1.2, &State { surge: 1., ..state });
            assert_ne!(grown.matrices, base.matrices, "{id}");
            assert_ne!(middle.matrices, base.matrices, "{id}");
            assert_ne!(middle.matrices, grown.matrices, "{id}");
            assert_eq!(model.pose(1.2, &state).matrices, base.matrices, "{id}");
            assert!(grown
                .matrices
                .iter()
                .all(|m| m.is_finite() && m.determinant().abs() > 0.));
            let mut moved = 0f32;
            for (i, part) in model.parts.iter().enumerate() {
                if part.surge_root.is_some() {
                    assert!(
                        base.matrices[i].x_axis.length_squared() < 0.000001,
                        "{id} growth remains visible"
                    );
                    assert!(
                        grown.matrices[i].x_axis.length_squared() > 0.000001,
                        "{id} growth remains hidden"
                    );
                }
                for v in &part.vertices {
                    let p = Vec3::from_slice(v);
                    moved = moved.max(
                        (grown.matrices[i].transform_point3(p)
                            - base.matrices[i].transform_point3(p))
                        .length(),
                    );
                }
            }
            assert!(moved > 0.055, "{id} transformed by only {moved} m");
            assert!(
                model
                    .parts
                    .iter()
                    .enumerate()
                    .any(|(i, _)| model.surge_surface(i, 1.).is_some()),
                "{id} has no material response"
            );
            let dead = State { dead: 0.6, ..state };
            assert_eq!(
                model.pose(1.2, &dead).matrices,
                model.pose(1.2, &State { surge: 1., ..dead }).matrices,
                "{id} death"
            );
        }
    }

    #[test]
    fn first_person_surge_preserves_sightline_and_animation() {
        for id in PLANT_IDS.into_iter().chain(UNDEAD_WEAPON_IDS) {
            let Some(model) = weapon(id) else { continue };
            for base in [
                State::default(),
                State {
                    aim: 1.,
                    kick: 0.4,
                    ..Default::default()
                },
                State {
                    reload: 0.5,
                    form: 1.,
                    ..Default::default()
                },
            ] {
                let old = model.pose(1.1, &base);
                let active = model.pose(1.1, &State { surge: 1., ..base });
                let mut details = 0;
                for (i, part) in model.parts.iter().enumerate() {
                    if let Some(root) = part.surge_root {
                        details += 1;
                        let a = old.matrices[i].transform_point3(root);
                        let b = active.matrices[i].transform_point3(root);
                        assert!(a.distance(b) < 0.0001, "{id} loose attachment");
                        assert!(old.matrices[i].x_axis.length_squared() < 0.000001);
                    } else {
                        assert_eq!(old.matrices[i], active.matrices[i], "{id}");
                    }
                }
                assert!(details > 0, "{id} needs a physical Surge detail");
                assert_eq!(old.muzzle, active.muzzle, "{id}");
                assert!(
                    model
                        .parts
                        .iter()
                        .enumerate()
                        .any(|(i, _)| model.surge_surface(i, active.surge).is_some()
                            && active.matrices[i].x_axis.length_squared() > 0.000001),
                    "{id} has no visible material response"
                );
            }
        }
        assert!(weapon("dioneia").is_none());
    }

    #[test]
    fn npc_gait_is_absolute_even_at_zero_contact_phase() {
        let state = State {
            step_length: 0.64,
            gait: 0.0,
            phase: 1.7,
            ..Default::default()
        };
        assert_eq!(gait_angle(5.0, &state, 8.0), 0.0);
        let state = State { gait: PI, ..state };
        assert_eq!(gait_angle(5.0, &state, 8.0), PI);
    }

    #[test]
    fn contact_foot_stays_planted_in_forward_reverse_and_lateral_steps() {
        let model = actor("marujo");
        let foot = model
            .parts
            .iter()
            .position(|p| model.rig.nodes[p.node].name == "legRFoot")
            .unwrap();
        for (direction, distance) in [(Vec3::Z, 0.64), (Vec3::NEG_Z, 0.46), (Vec3::X, 0.51)] {
            let state = State {
                movement: 1.0,
                forward: direction.z,
                strafe: direction.x,
                step_length: distance,
                gait: 0.20 * 2.0 * PI,
                ..Default::default()
            };
            let later = State {
                gait: 0.30 * 2.0 * PI,
                ..state
            };
            // Both samples are in the flat, weight-bearing part of the step.
            // The actual actor moves 0.2 steps between them.
            let first = model.pose(0.0, &state).matrices[foot];
            let second = model.pose(0.0, &later).matrices[foot];
            let before = first.transform_point3(Vec3::ZERO);
            let after = second.transform_point3(Vec3::ZERO) + direction * (distance * 0.2);
            assert!(
                before.distance(after) < 0.035,
                "{direction:?}: {before:?} {after:?}"
            );
            for foot_pose in [first, second] {
                assert!(foot_pose.transform_vector3(Vec3::Y).normalize().y > 0.99);
            }
        }
    }

    #[test]
    fn lateral_shoes_stay_planted_from_touchdown_to_liftoff() {
        // Include the inside edge of each step, where the ankle used to
        // hit the anti-crossing limit and drag across the floor.
        for id in UNDEAD_WEAPON_IDS {
            if id == "medico" {
                // The floating ghost has no legs.
                continue;
            }
            let mut model = actor(id);
            model.apply_costume();
            let shoes = ["legRFoot", "legLFoot"].map(|name| {
                model
                    .parts
                    .iter()
                    .position(|p| model.rig.nodes[p.node].name == name)
                    .unwrap()
            });
            for strafe in [-1., 1.] {
                for step_length in [0.51, 0.94, 1.65, 2.40] {
                    let mut max_drift = 0_f32;
                    for (index, shoe) in shoes.into_iter().enumerate() {
                        let mut start = None;
                        let mut samples = 0;
                        for n in 0..100 {
                            let phase = n as f32 / 200.;
                            let state = State {
                                movement: 1.,
                                strafe,
                                step_length,
                                gait: (phase * 2. + index as f32) * PI,
                                ..Default::default()
                            };
                            if model.ground_feet(0., &state).unwrap()[index].swing > 0. {
                                break;
                            }
                            let ankle = model.pose(0., &state).matrices[shoe].w_axis.truncate();
                            let world = ankle + Vec3::X * (strafe * phase * 2. * step_length);
                            max_drift = max_drift.max(world.distance(*start.get_or_insert(world)));
                            samples += 1;
                        }
                        assert!(
                            samples >= if id == "geada" { 6 } else { 12 },
                            "{id} missing ground contact"
                        );
                    }
                    assert!(
                        max_drift < 0.005,
                        "{id} side {strafe} step {step_length} drift {max_drift}"
                    );
                }
            }
        }
    }

    #[test]
    fn planted_ankle_override_reaches_the_ground_and_ignores_attacks() {
        let model = actor("marujo");
        let state = State {
            step_length: 0.64,
            gait: 0.2 * 2.0 * PI,
            forward: 1.0,
            movement: 1.0,
            ..Default::default()
        };
        let feet = model.ground_feet(0., &state).unwrap();
        let target = feet[0].position - Vec3::Z * 0.06;
        let state = State {
            ankles: [Some(target), None],
            ..state
        };
        let foot = model
            .parts
            .iter()
            .position(|part| model.rig.nodes[part.node].name == "legRFoot")
            .unwrap();
        let point = model.pose(0., &state).matrices[foot].transform_point3(Vec3::ZERO);
        assert!(Vec3::new(point.x, 0., point.z).distance(target) < 0.025);
        let striking = State {
            attack: 1.,
            ..state
        };
        assert_eq!(
            model.pose(0., &striking).matrices[foot],
            model.pose(0., &state).matrices[foot]
        );
        let airborne = State {
            airborne: 1.,
            ..state
        };
        assert!(model.ground_feet(0., &airborne).is_none());
    }

    #[test]
    fn roots_hold_their_height_and_lift_from_an_anchored_base() {
        let model = actor("bambu");
        let root = model
            .rig
            .nodes
            .iter()
            .find(|node| node.name == "root-fibre")
            .unwrap();
        let rest = root.data.tip - root.position;
        let phase = rest.x.atan2(rest.z) * 2.;
        let state = State {
            movement: 1.,
            forward: 1.,
            step_length: 0.64,
            gait: phase + 0.20 * (2. * PI),
            ..Default::default()
        };
        let contact = model.plant_pose(root, 0., &state);
        let swing = model.plant_pose(
            root,
            0.,
            &State {
                gait: phase + 0.85 * (2. * PI),
                ..state
            },
        );
        let before = contact.transform_point3(rest);
        let lifted = swing.transform_point3(rest);
        assert!((before.y - root.data.tip.y).abs() < 0.001);
        assert!(lifted.y > before.y + 0.1);
        assert_eq!(contact.transform_point3(Vec3::ZERO), root.position);
        assert_eq!(swing.transform_point3(Vec3::ZERO), root.position);
    }

    #[test]
    fn root_tips_hold_the_floor_during_lateral_support() {
        for id in PLANT_IDS {
            let mut model = actor(id);
            model.apply_costume();
            let mut count = 0;
            for root in model.rig.nodes.iter().filter(|n| n.name == "root-fibre") {
                let rest = root.data.tip - root.position;
                let phase = rest.x.atan2(rest.z) * 2.;
                for strafe in [-1., 1.] {
                    for step_length in [0.65, 1.6, 2.4] {
                        let mut contact = None;
                        for offset in [-0.24, 0., 0.24] {
                            let delta = offset * rest.length();
                            let state = State {
                                movement: 1.,
                                strafe,
                                step_length,
                                gait: phase + PI * (0.60 + delta / step_length),
                                ..State::default()
                            };
                            let pose = model.plant_pose(root, 0., &state);
                            let tip = pose.transform_point3(rest) + Vec3::X * (strafe * delta);
                            assert!((tip.y - root.data.tip.y).abs() < 0.001, "{id}");
                            assert!(tip.distance(*contact.get_or_insert(tip)) < 0.001, "{id}");
                            assert_eq!(pose.transform_point3(Vec3::ZERO), root.position);
                        }
                    }
                }
                count += 1;
            }
            assert!(count > 0, "{id}");
        }
    }

    #[test]
    fn returning_foot_lifts_and_reverse_contact_rolls_from_toe() {
        let duty = 0.60;
        let contact = foot_cycle(0.20 * 2.0 * PI, duty, true);
        let swing = foot_cycle(0.80 * 2.0 * PI, duty, true);
        assert_eq!(contact.lift, 0.0);
        assert!(swing.lift > 0.95);
        let model = actor("marujo");
        let foot = model
            .parts
            .iter()
            .position(|p| model.rig.nodes[p.node].name == "legRFoot")
            .unwrap();
        let state = State {
            movement: 1.,
            gait: 0.001,
            step_length: 0.60,
            forward: 1.,
            ..Default::default()
        };
        let backwards = State {
            forward: -1.,
            ..state
        };
        let front = model.pose(0.0, &state).matrices[foot];
        let reverse = model.pose(0.0, &backwards).matrices[foot];
        assert!(front.transform_vector3(Vec3::Z).y > 0.12);
        assert!(reverse.transform_vector3(Vec3::Z).y < -0.12);
    }

    #[test]
    fn swing_has_continuous_velocity_at_heel_strike_and_toe_off() {
        let epsilon = 0.0001;
        for duty in [0.29, 0.60, 0.72] {
            for boundary in [0.0, duty] {
                let before = foot_cycle((boundary - epsilon) * 2.0 * PI, duty, true);
                let at = foot_cycle(boundary * 2.0 * PI, duty, true);
                let after = foot_cycle((boundary + epsilon) * 2.0 * PI, duty, true);
                let contact_speed = -2.0 / duty;
                for velocity in [
                    (at.reach - before.reach) / epsilon,
                    (after.reach - at.reach) / epsilon,
                ] {
                    assert!(
                        (velocity - contact_speed).abs() < 0.15,
                        "duty {duty}, boundary {boundary}, velocity {velocity}"
                    );
                }
                assert!(before.lift < 0.00001 && after.lift < 0.00001);
            }
            for i in 0..1000 {
                let step = foot_cycle((i as f32 / 1000.0) * 2.0 * PI, duty, true);
                assert!(step.reach.abs() < 1.1);
            }
        }
    }

    #[test]
    fn popcorn_load_keeps_roots_anchored_and_extends_the_stem() {
        let model = actor("milho");
        let root = model
            .rig
            .nodes
            .iter()
            .find(|n| n.name == "root-fibre")
            .unwrap();
        let stem = model
            .rig
            .nodes
            .iter()
            .find(|n| n.name == "plant-body")
            .unwrap();
        let rest = root.data.tip - root.position;
        let normal = State::default();
        let charge = State {
            pop_load: 1.,
            ..normal
        };
        let release = State {
            pop_burst: 1.,
            ..normal
        };
        let root_pose = model.plant_pose(root, 0.2, &charge);
        assert!(
            root_pose
                .transform_point3(Vec3::ZERO)
                .distance(root.position)
                < 0.0001
        );
        let tip = root_pose.transform_point3(rest);
        assert!((tip.y - root.data.tip.y).abs() < 0.001);
        assert!(
            Vec3::new(tip.x, 0., tip.z).length()
                > Vec3::new(root.data.tip.x, 0., root.data.tip.z).length() + 0.025
        );
        let height = |state: &State| {
            model
                .plant_pose(stem, 0.2, state)
                .transform_vector3(Vec3::Y)
                .length()
        };
        assert!(height(&charge) > height(&normal) + 0.15);
        assert!(height(&release) < height(&normal) - 0.12);
    }

    #[test]
    fn orchid_opens_its_fan_in_flight_and_diver_braces_its_cable() {
        let model = actor("orquidea");
        let leaf = model
            .rig
            .nodes
            .iter()
            .find(|n| n.name == "rosette-leaf")
            .unwrap();
        let rest = leaf.data.tip - leaf.position;
        let flight = State {
            airborne: 1.,
            ..Default::default()
        };
        let normal = model.plant_pose(leaf, 0.2, &flight);
        let glide = model.plant_pose(
            leaf,
            0.2,
            &State {
                glide: 1.,
                ..flight
            },
        );
        assert!(glide.transform_point3(Vec3::ZERO).distance(leaf.position) < 0.0001);
        assert!(glide.transform_point3(rest).y > normal.transform_point3(rest).y + 0.17);
        let diver = actor("mergulhador");
        let idle = diver.pose(0.2, &State::default());
        let towing = diver.pose(
            0.2,
            &State {
                tow: 1.,
                tow_yaw: 0.8,
                ..Default::default()
            },
        );
        assert_ne!(idle.matrices, towing.matrices);
        for (part, (a, b)) in diver
            .parts
            .iter()
            .zip(idle.matrices.iter().zip(towing.matrices.iter()))
        {
            if diver.rig.nodes[part.node].name.starts_with("leg") {
                assert_eq!(a, b);
            }
            assert!(b.is_finite());
        }
    }

    #[test]
    fn trap_jaws_finish_a_dodged_lunge_with_an_empty_snap() {
        let model = actor("dioneia");
        let goal = State {
            bite_point: Some(Vec3::new(2.3, 1.18, 0.94)),
            ..Default::default()
        };
        let ready = model.pose(0., &State { windup: 1., ..goal });
        let impact = model.pose(
            0.,
            &State {
                attack: 1.,
                bite_missed: true,
                ..goal
            },
        );
        let miss = model.pose(
            0.,
            &State {
                attack: 0.83,
                bite_missed: true,
                ..goal
            },
        );
        let held = model.pose(
            0.,
            &State {
                attack: 0.83,
                ..goal
            },
        );
        let valve = model
            .parts
            .iter()
            .position(|part| {
                let node = &model.rig.nodes[part.node];
                node.parent >= 0 && model.rig.nodes[node.parent as usize].name == "trap-jaw"
            })
            .unwrap();
        let hinge = |p: &Pose| p.matrices[valve].transform_point3(Vec3::ZERO);
        let tip = |p: &Pose| p.matrices[valve].transform_point3(Vec3::Z);
        assert!(hinge(&ready).distance(hinge(&impact)) < 0.001);
        assert!(tip(&ready).distance(tip(&impact)) < 0.001);
        assert!(hinge(&miss).length() < hinge(&held).length());
        assert!(tip(&miss).distance(tip(&held)) > 0.10);

        // A runner just beyond the 2.8 m limit must not appear inside
        // the empty trap, even when the previous aim was at maximum range.
        let mut farthest = 0_f32;
        for attack in [1., 0.94, 0.88, 0.82, 0.76] {
            let pose = model.pose(
                0.,
                &State {
                    attack,
                    bite_point: Some(Vec3::new(0., 1.27, 2.78)),
                    bite_missed: true,
                    ..Default::default()
                },
            );
            for (i, part) in model.parts.iter().enumerate() {
                let node = &model.rig.nodes[part.node];
                if node.parent >= 0 && model.rig.nodes[node.parent as usize].name == "trap-jaw" {
                    for v in &part.vertices {
                        let tip = pose.matrices[i].transform_point3(Vec3::from_slice(v));
                        farthest = farthest.max(tip.z);
                    }
                }
            }
        }
        assert!(farthest < 2.46, "tips reached {farthest}");
    }

    #[test]
    fn trap_jaws_surround_the_actual_body_at_range_and_on_the_flank() {
        let model = actor("dioneia");
        let valves: Vec<_> = model
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| {
                let node = &model.rig.nodes[part.node];
                node.parent >= 0
                    && model.rig.nodes[node.parent as usize].name == "trap-jaw"
                    && part.surface == 1
            })
            .collect();
        assert_eq!(valves.len(), 2);
        for (distance, angle) in [(1.85, 0.), (2.7, 0.), (2.8, 1.31), (2.2, -1.34)] {
            let forward = Quat::from_rotation_y(angle) * Vec3::Z;
            let side = Vec3::Y.cross(forward);
            let body = forward * distance + Vec3::Y * 1.18;
            let pose = model.pose(
                0.,
                &State {
                    // At the end of the 35 ms follow-through the valves
                    // must enclose the body, even at the edge of the arc.
                    attack: 0.86,
                    bite_point: Some(body),
                    ..Default::default()
                },
            );
            let mut margins = Vec::new();
            for &(index, part) in &valves {
                let mut tip = Vec3::splat(f32::NEG_INFINITY);
                let mut reach = f32::NEG_INFINITY;
                for vertex in &part.vertices {
                    let p = pose.matrices[index].transform_point3(Vec3::from_slice(vertex)) - body;
                    if p.dot(forward) > reach {
                        reach = p.dot(forward);
                        tip = p;
                    }
                }
                assert!(
                    reach > 0.08 && tip.dot(side).abs() < 0.3,
                    "{body:?} {tip:?}"
                );
                margins.push(tip.y);
            }
            assert!(
                margins[0] > 0.20 && margins[1] < -0.20,
                "{body:?} {margins:?}"
            );
        }
    }

    #[test]
    fn trap_jaws_reach_together_and_hold_at_contact() {
        let model = actor("dioneia");
        // Sample the exported leaf margins beside the notch, excluding
        // the staggered cilia which intentionally cross at contact.
        let jaws: Vec<_> = model
            .parts
            .iter()
            .filter_map(|part| {
                let parent = usize::try_from(model.rig.nodes[part.node].parent).ok()?;
                let jaw = &model.rig.nodes[parent];
                if jaw.name != "trap-jaw" || part.surface != 1 {
                    return None;
                }
                let tip = part
                    .vertices
                    .iter()
                    .map(|v| Vec3::from_slice(v))
                    .filter(|p| p.x.abs() < 0.13)
                    .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))?;
                Some((jaw, tip))
            })
            .collect();
        assert_eq!(jaws.len(), 2);
        let lips = |windup, attack| {
            let state = State {
                windup,
                attack,
                ..Default::default()
            };
            let lip =
                |(jaw, tip): (&Node, Vec3)| trap_jaw_pose(jaw, 0., &state).transform_point3(tip);
            let a = lip(jaws[0]);
            let b = lip(jaws[1]);
            ((a.y - b.y).abs(), (a + b) * 0.5)
        };
        let (rest, origin) = lips(0., 0.);
        let (open, _) = lips(0.6, 0.);
        let (gap, contact) = lips(0., 1.);
        assert!(open > rest + 0.25, "open={open}, rest={rest}");
        assert!(
            (0.12..0.45).contains(&gap),
            "gap={gap}, contact={contact:?}"
        );
        assert!(
            contact.z > origin.z + 0.2,
            "origin={origin:?}, contact={contact:?}"
        );
        let (closing, end) = lips(1., 0.);
        assert!((closing - gap).abs() < 0.001 && end.distance(contact) < 0.001);
        assert_eq!(lips(0., 0.8), lips(0., 1.));
        assert_eq!(lips(0., 0.1), lips(0., 0.));
    }

    #[test]
    fn plants_brace_recoil_and_rebound_or_follow_through_on_contact() {
        for (id, direction) in [("bambu", -1.0), ("dioneia", 1.0)] {
            let model = actor(id);
            let stem = model
                .rig
                .nodes
                .iter()
                .find(|node| node.name == "plant-body")
                .unwrap();
            let bend = |state: State| {
                model
                    .plant_pose(stem, 0.3, &state)
                    .transform_vector3(Vec3::Y)
                    .normalize()
                    .z
            };
            let idle = bend(State::default());
            let ready = bend(State {
                windup: 0.55,
                ..Default::default()
            });
            let contact = bend(State {
                attack: 1.0,
                ..Default::default()
            });
            let recover = bend(State {
                attack: 0.50,
                ..Default::default()
            });
            assert!((ready - idle) * direction < -0.05, "{id}");
            let last_wind = bend(State {
                windup: 0.99,
                ..Default::default()
            });
            assert!(
                (contact - last_wind).abs() < 0.018,
                "{id}: {last_wind} -> {contact}"
            );
            let peak = if direction < 0. {
                bend(State {
                    attack: 0.81,
                    ..Default::default()
                })
            } else {
                contact
            };
            assert!((peak - idle) * direction > 0.12, "{id}");
            assert!((recover - peak) * direction < -0.07, "{id}");
        }
        let model = actor("bambu");
        let root = model
            .rig
            .nodes
            .iter()
            .find(|node| node.name == "root-fibre")
            .unwrap();
        let rest = root.data.tip - root.position;
        let flight = State {
            movement: 1.0,
            running: 1.0,
            airborne: 1.0,
            step_length: 0.64,
            ..Default::default()
        };
        let tip = |gait| {
            model
                .plant_pose(root, 0.0, &State { gait, ..flight })
                .transform_point3(rest)
        };
        assert!(tip(0.0).distance(tip(PI)) < 0.0001);
        assert!(tip(0.0).y > root.data.tip.y + 0.05);
    }

    #[test]
    fn overlapping_attack_and_windup_blend_without_a_pose_jump() {
        for (id, ranged) in [("marujo", false), ("cuspidor", true), ("mergulhador", true)] {
            let recovery = State {
                ranged,
                attack: 0.60,
                ..Default::default()
            };
            let entering = State {
                windup: 0.001,
                ..recovery
            };
            let (previous, old_weight) = zombie_attack(id, &recovery);
            let (next, new_weight) = zombie_attack(id, &entering);
            assert!(
                (previous.torso * old_weight).distance(next.torso * new_weight) < 0.005,
                "{id}"
            );
            assert!(
                (previous.right * old_weight).distance(next.right * new_weight) < 0.005,
                "{id}"
            );
            let prepared = State {
                ranged,
                windup: 0.55,
                ..Default::default()
            };
            let (fresh, fresh_weight) = zombie_attack(id, &prepared);
            let (overlap, overlap_weight) = zombie_attack(
                id,
                &State {
                    attack: 0.3,
                    ..prepared
                },
            );
            assert_eq!(fresh_weight, overlap_weight);
            assert_eq!(fresh.right, overlap.right);
        }
    }

    #[test]
    fn airborne_limbs_blend_across_the_leading_leg_change() {
        let model = actor("sprinter");
        let base = State {
            airborne: 1.0,
            gait: PI * 0.5,
            step_length: 0.64,
            ..Default::default()
        };
        let before = model.pose(
            0.0,
            &State {
                gait: base.gait - 0.001,
                ..base
            },
        );
        let after = model.pose(
            0.0,
            &State {
                gait: base.gait + 0.001,
                ..base
            },
        );
        for (i, part) in model.parts.iter().enumerate() {
            let name = &model.rig.nodes[part.node].name;
            if name.starts_with("leg")
                || matches!(name.as_str(), "right" | "left" | "rightFore" | "leftFore")
            {
                for point in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z] {
                    assert!(
                        before.matrices[i]
                            .transform_point3(point)
                            .distance(after.matrices[i].transform_point3(point))
                            < 0.01,
                        "{name}"
                    );
                }
            }
        }
    }

    #[test]
    fn plant_stem_and_leaves_follow_direction_and_acceleration() {
        let model = actor("bambu");
        let body = model
            .rig
            .nodes
            .iter()
            .find(|n| n.name == "plant-body")
            .unwrap();
        let leaf = model
            .rig
            .nodes
            .iter()
            .find(|n| n.name == "flutter")
            .unwrap();
        let state = State {
            movement: 1.0,
            running: 0.6,
            forward: 1.0,
            step_length: 0.75,
            gait: 0.8,
            ..Default::default()
        };
        let reverse = State {
            forward: -1.0,
            ..state
        };
        let front = model
            .plant_pose(body, 0.1, &state)
            .transform_vector3(Vec3::Y);
        let back = model
            .plant_pose(body, 0.1, &reverse)
            .transform_vector3(Vec3::Y);
        assert!(front.z > 0.1 && back.z < -0.1);
        let accelerating = State {
            motion_lag: Vec3::Z,
            ..state
        };
        let braking = State {
            motion_lag: Vec3::NEG_Z,
            ..state
        };
        let leaf_front = model
            .plant_pose(leaf, 0.1, &accelerating)
            .transform_vector3(Vec3::Y);
        let leaf_back = model
            .plant_pose(leaf, 0.1, &braking)
            .transform_vector3(Vec3::Y);
        assert!(leaf_back.z > leaf_front.z + 0.20);
    }

    #[test]
    fn forced_motion_bends_the_plant_without_detaching_its_roots() {
        let model = actor("bambu");
        let body = model
            .rig
            .nodes
            .iter()
            .find(|node| node.name == "plant-body")
            .unwrap();
        let root = model
            .rig
            .nodes
            .iter()
            .find(|node| node.name == "root-fibre")
            .unwrap();
        let rest = root.data.tip - root.position;
        let idle = State::default();
        let upright = model.plant_pose(body, 0.2, &idle);
        let pivot = Vec3::new(0., 0.18, 0.);
        for direction in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let forced = State {
                impulse: direction,
                ..idle
            };
            let leaning = model.plant_pose(body, 0.2, &forced);
            assert!(
                (leaning.transform_vector3(Vec3::Y) - upright.transform_vector3(Vec3::Y))
                    .dot(direction)
                    < -0.20
            );
            assert!(
                leaning
                    .transform_point3(pivot)
                    .distance(upright.transform_point3(pivot))
                    < 0.001
            );
        }
        let direction = Vec3::new(rest.x, 0., rest.z).normalize();
        let root_pose = |impulse| model.plant_pose(root, 0.2, &State { impulse, ..idle });
        let lifted = root_pose(direction);
        let dragging = root_pose(-direction);
        assert_eq!(lifted.transform_point3(Vec3::ZERO), root.position);
        assert_eq!(dragging.transform_point3(Vec3::ZERO), root.position);
        assert!(lifted.transform_point3(rest).y > root.data.tip.y + 0.04);
        assert!((dragging.transform_point3(rest).y - root.data.tip.y).abs() < 0.001);
    }

    #[test]
    fn forced_motion_transfers_zombie_weight_and_preserves_ankle_targets() {
        let model = actor("marujo");
        let part = |name| {
            model
                .parts
                .iter()
                .position(|p| model.rig.nodes[p.node].name == name)
                .unwrap()
        };
        let idle = State::default();
        let contacts = model.ground_feet(0.2, &idle).unwrap();
        let idle = State {
            ankles: contacts.map(|foot| Some(foot.position)),
            ..idle
        };
        let normal = model.pose(0.2, &idle);
        for direction in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let forced = State {
                impulse: direction,
                ..idle
            };
            let reacted = model.pose(0.2, &forced);
            let head = part("head");
            let delta = reacted.matrices[head].transform_point3(Vec3::ZERO)
                - normal.matrices[head].transform_point3(Vec3::ZERO);
            assert!(delta.dot(direction) < -0.08, "{direction:?}: {delta:?}");
            for (name, contact) in ["legRFoot", "legLFoot"].into_iter().zip(contacts) {
                let ankle = reacted.matrices[part(name)].transform_point3(Vec3::ZERO);
                assert!(Vec3::new(ankle.x, 0., ankle.z).distance(contact.position) < 0.025);
                assert!(
                    reacted.matrices[part(name)]
                        .transform_vector3(Vec3::Y)
                        .normalize()
                        .y
                        > 0.99
                );
            }
        }
        let dead = State { dead: 1., ..idle };
        assert_eq!(
            model.pose(0.2, &dead).matrices,
            model
                .pose(
                    0.2,
                    &State {
                        impulse: Vec3::Z,
                        ..dead
                    }
                )
                .matrices
        );
    }

    #[test]
    fn airborne_knees_fold_then_extend_for_contact() {
        let model = actor("sprinter");
        let node = model
            .rig
            .nodes
            .iter()
            .position(|n| n.name == "legRShin")
            .unwrap();
        let apex = State {
            gait: 0.001,
            movement: 1.0,
            running: 1.0,
            airborne: 1.0,
            ..Default::default()
        };
        let descent = State { jump: -1.0, ..apex };
        let shin_direction = |state: &State| {
            let body = model
                .rig
                .nodes
                .iter()
                .position(|n| n.name == "bodyRig")
                .unwrap();
            let pelvis =
                model.zombie_pose(&model.rig.nodes[body], body, 0.0, state, Mat4::IDENTITY);
            model
                .zombie_pose(&model.rig.nodes[node], node, 0.0, state, pelvis)
                .transform_vector3(Vec3::NEG_Y)
        };
        assert!(shin_direction(&apex).y > shin_direction(&descent).y + 0.35);
        let no_ground_motion = State {
            movement: 0.0,
            running: 0.0,
            ..apex
        };
        assert_eq!(
            model.pose(0.0, &apex).matrices,
            model.pose(0.0, &no_ground_motion).matrices
        );
    }

    #[test]
    fn zombie_attacks_prepare_strike_and_recover_without_moving_feet() {
        let base = State {
            movement: 0.78,
            running: 0.54,
            gait: 0.76,
            ..Default::default()
        };
        let prep = State {
            windup: 0.55,
            ..base
        };
        let impact = State { attack: 1., ..base };
        let recovery = State {
            attack: 0.20,
            ..base
        };
        for id in ZOMBIE_IDS {
            let model = actor(id);
            let walking = model.pose(0.35, &base);
            let ready = model.pose(0.35, &prep);
            let contact = model.pose(0.35, &impact);
            let settling = model.pose(0.35, &recovery);
            assert_ne!(walking.matrices, ready.matrices, "{id}");
            assert_ne!(ready.matrices, contact.matrices, "{id}");
            assert_ne!(contact.matrices, settling.matrices, "{id}");
            for (i, part) in model.parts.iter().enumerate() {
                assert!(contact.matrices[i].is_finite(), "{id}");
                if model.rig.nodes[part.node].name.starts_with("leg") {
                    assert_eq!(walking.matrices[i], contact.matrices[i], "{id}");
                }
            }
        }
    }

    #[test]
    fn brute_reaches_forward_and_alternates_hands() {
        let model = actor("bruto");
        let index = model
            .parts
            .iter()
            .position(|part| model.rig.nodes[part.node].name == "rightFore")
            .unwrap();
        let hand = |state: &State| {
            model.pose(0., state).matrices[index].transform_point3(Vec3::new(0., -0.26, 0.09))
        };
        let ready = State {
            windup: 0.55,
            attack_side: 1.,
            ..Default::default()
        };
        let contact = State {
            attack: 1.,
            attack_side: 1.,
            ..Default::default()
        };
        let other = State {
            attack_side: -1.,
            ..contact
        };
        assert!(hand(&contact).z > hand(&ready).z + 0.25);
        assert!(hand(&contact).z > hand(&other).z + 0.20);
    }

    #[test]
    fn anchor_and_hammer_drive_the_weapon_arm_to_the_target() {
        for (id, forearm) in [("marujo", "rightFore"), ("ferreiro", "leftFore")] {
            let model = actor(id);
            let i = model
                .parts
                .iter()
                .position(|part| model.rig.nodes[part.node].name == forearm)
                .unwrap();
            let tip = |state: State| {
                model.pose(0., &state).matrices[i].transform_point3(Vec3::new(0., -0.70, 0.12))
            };
            let ready = tip(State {
                windup: 0.48,
                ..Default::default()
            });
            let contact = tip(State {
                attack: 1.,
                ..Default::default()
            });
            assert!(
                contact.z > ready.z + 0.35 && contact.z > 0.94,
                "{id}: {ready:?} -> {contact:?}"
            );
            assert_eq!(
                contact,
                tip(State {
                    ranged: true,
                    attack: 1.,
                    ..Default::default()
                })
            );
        }
    }

    #[test]
    fn cartographer_chart_clears_the_body_throughout_its_poses() {
        let model = actor("cartografo");
        let part = |name| {
            model
                .parts
                .iter()
                .position(|part| model.rig.nodes[part.node].name == name)
                .unwrap()
        };
        let mut chart = Vec::new();
        for mesh in &model.parts {
            if model.rig.nodes[mesh.node].name == "leftFore" && mesh.surge_root.is_none() {
                // The parchment and its roll extend beyond the glove in X
                // and Z. Include the fingers at the grip as well.
                chart.extend(mesh.vertices.iter().filter_map(|vertex| {
                    let v = Vec3::new(vertex[0], vertex[1], vertex[2]);
                    (v.x < -0.125 || v.z > 0.11).then_some(v)
                }));
            }
        }
        assert!(!chart.is_empty());
        let inside = |point: Vec3, center: Vec3, radii: Vec3| {
            ((point - center) / radii).length_squared() < 1.0
        };
        for ranged in [false, true] {
            for i in 0..=24 {
                let progress = i as f32 / 24.;
                let gait = progress * 2. * PI;
                let states = [
                    State::default(),
                    State {
                        movement: 1.,
                        running: 1.,
                        forward: 1.,
                        ..Default::default()
                    },
                    State {
                        movement: 1.,
                        forward: -1.,
                        strafe: 0.4,
                        ..Default::default()
                    },
                    State {
                        movement: 1.,
                        forward: 0.2,
                        strafe: -1.,
                        turn: 1.,
                        ..Default::default()
                    },
                    State {
                        windup: progress,
                        ..Default::default()
                    },
                    State {
                        attack: progress,
                        ..Default::default()
                    },
                    State {
                        special: 1.,
                        ability_pose: Some(("compass_beacon", progress)),
                        ..Default::default()
                    },
                    State {
                        jump: 2. * progress - 1.,
                        airborne: 1.,
                        ..Default::default()
                    },
                    State {
                        landing: progress,
                        ..Default::default()
                    },
                    State {
                        hurt: progress,
                        impulse: Vec3::new(-0.8, 0., 0.6),
                        ..Default::default()
                    },
                    State {
                        dead: progress,
                        ..Default::default()
                    },
                    State {
                        surge: 1.,
                        movement: 0.6,
                        special: progress,
                        ..Default::default()
                    },
                ];
                for mut state in states {
                    state.ranged = ranged;
                    state.gait = gait;
                    let pose = model.pose(progress * 2., &state);
                    let chart_matrix = pose.matrices[part("leftFore")];
                    let to_body = pose.matrices[part("body")].inverse() * chart_matrix;
                    let to_head = pose.matrices[part("head")].inverse() * chart_matrix;
                    for &point in &chart {
                        assert!(
                            !inside(
                                to_body.transform_point3(point),
                                Vec3::new(0., 1.09, 0.),
                                Vec3::new(0.31, 0.40, 0.25)
                            ),
                            "chart crosses the torso: {state:?}"
                        );
                        assert!(
                            !inside(
                                to_head.transform_point3(point),
                                Vec3::new(0., 0.19, 0.005),
                                Vec3::new(0.285, 0.31, 0.26)
                            ),
                            "chart crosses the head: {state:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn npc_archer_string_clears_bow_hand_and_both_sleeves() {
        let model = actor("arqueiro");
        let index = |name| model.parts.iter().position(|p| model.rig.nodes[p.node].name == name).unwrap();
        let mut hits = std::collections::BTreeMap::new();
        for pitch in [-0.65, 0., 0.65] {
            for yaw in [-0.45, 0., 0.45] {
                for release in [false, true] {
                    for step in 0..=40 {
                        let phase = step as f32 / 40.;
                        let state = State {
                            windup: if release {0.} else {phase},
                            attack: if release {phase} else {0.},
                            aim_pitch: pitch, aim_yaw:yaw, gait:phase*6., movement:0.8, running:0.6, surge:phase, ..Default::default()
                        };
                        let pose = model.pose(0.4, &state);
                        for (string, sign) in [("npc-string-upper", -1.), ("npc-string-lower", 1.)] {
                            for (i, part) in model.parts.iter().enumerate() {
                                let arm = model.rig.nodes[part.node].name.as_str();
                                if !matches!(arm, "left" | "leftHand" | "leftFore" | "right" | "rightFore") || pose.matrices[i].determinant().abs()<1e-8 {continue;}
                                let to_string = pose.matrices[index(string)].inverse() * pose.matrices[i];
                                let v = part.vertices.iter().map(|a| to_string.transform_point3(Vec3::from_slice(a))).collect::<Vec<_>>();
                                let hit = part.indices.chunks_exact(3).any(|tri| {
                                    let [a,b,c] = [tri[0],tri[1],tri[2]].map(|k| v[k as usize]);
                                    let min = a.min(b).min(c);
                                    let max = a.max(b).max(c);
                                    if min.x>0.007 || max.x< -0.007 || min.z>0.007 || max.z< -0.007 {return false;}
                                    [Vec3::ZERO,Vec3::X,-Vec3::X,Vec3::Z,-Vec3::Z].into_iter().any(|p| {
                                        let p=p*0.006;
                                        intersects_edge(p, p+sign*0.61*Vec3::Y, [a,b,c]).is_some()
                                    })
                                });
                                if hit { let v = hits.entry((arm,release)).or_insert((0,41,0,pitch,yaw)); v.0+=1; v.1=v.1.min(step); v.2=v.2.max(step); }
                            }
                        }
                    }
                }
            }
        }
        assert!(hits.is_empty(),"{hits:?}");
    }

    #[test]
    fn npc_archer_grip_string_and_arrow_follow_sightline() {
        let model = actor("arqueiro");
        let part = |name| {
            model
                .parts
                .iter()
                .position(|part| model.rig.nodes[part.node].name == name)
                .unwrap()
        };
        for (pitch, yaw) in [(0., 0.), (0.5, 0.3), (-0.5, -0.3)] {
            let state = State {
                windup: 0.97,
                aim_pitch: pitch,
                aim_yaw: yaw,
                movement: 0.5,
                gait: 0.8,
                impulse: Vec3::new(0.6, 0., -0.8),
                ..Default::default()
            };
            let pose = model.pose(0.4, &state);
            let point = |name, local| pose.matrices[part(name)].transform_point3(local);
            let grip = point("npc-bow", Vec3::ZERO);
            let nock = point("npc-arrow", Vec3::ZERO);
            assert!(grip.distance(point("leftHand", ARCHER_GRIP)) < 0.001);
            assert!(nock.distance(point("rightHand", ARCHER_NOCK)) < 0.001);
            assert!(nock.distance(point("npc-string-upper", -0.61 * Vec3::Y)) < 0.001);
            assert!(nock.distance(point("npc-string-lower", 0.61 * Vec3::Y)) < 0.001);
            let tip = point("npc-arrow", Vec3::new(0., 0., 0.90));
            let sight = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch);
            assert!((tip - nock).normalize().dot(sight * Vec3::Z) > 0.999);
            assert!((tip - grip).dot(sight * Vec3::Z) > 0.10);
        }
        // At every visible stage of drawing the arrow, both hands have
        // to reach their target, including all corners of the aim envelope.
        for pitch in [-0.65, -0.35, 0., 0.35, 0.65] {
            for yaw in [-0.45, 0., 0.45] {
                for i in 0..=20 {
                    let windup = i as f32 / 20.;
                    let state = State {
                        windup,
                        aim_pitch: pitch,
                        aim_yaw: yaw,
                        gait: windup * 6.,
                        movement: 1.,
                        running: 1.,
                        surge: windup,
                        ..Default::default()
                    };
                    let pose = model.pose(0.4, &state);
                    let point = |name, local| pose.matrices[part(name)].transform_point3(local);
                    assert!(
                        point("npc-bow", Vec3::ZERO).distance(point("leftHand", ARCHER_GRIP))
                            < 0.001
                    );
                    if windup >= 0.32 {
                        let gap = point("npc-arrow", Vec3::ZERO)
                            .distance(point("rightHand", ARCHER_NOCK));
                        assert!(gap < 0.001, "aim {pitch}/{yaw}, draw {windup}, gap {gap}");
                    }
                }
            }
        }
        let idle = model.pose(0., &State::default());
        let shot = model.pose(
            0.,
            &State {
                attack: 1.,
                ..Default::default()
            },
        );
        for pose in [idle, shot] {
            assert!(
                pose.matrices[part("npc-arrow")]
                    .transform_vector3(Vec3::Z)
                    .length()
                    < 0.001
            );
            let grip = pose.matrices[part("npc-bow")].transform_point3(Vec3::ZERO);
            assert!(
                grip.distance(pose.matrices[part("leftHand")].transform_point3(ARCHER_GRIP))
                    < 0.001
            );
        }
    }

    #[test]
    fn npc_archer_arms_clear_the_head_and_chest_throughout_the_shot() {
        let model = actor("arqueiro");
        let part = |name| {
            model
                .parts
                .iter()
                .position(|part| model.rig.nodes[part.node].name == name)
                .unwrap()
        };
        // Interior volumes of the base sculpture in its head and body
        // coordinates. Checking the transformed mesh catches penetrations
        // from the elbows and gloves as well as misplaced joint pivots.
        let inside = |point: Vec3, center: Vec3, radii: Vec3| {
            ((point - center) / radii).length_squared() < 0.90 * 0.90
        };
        for (pitch, yaw) in [
            (0., 0.),
            (-0.65, -0.45),
            (0.65, 0.45),
            (-0.65, 0.45),
            (0.65, -0.45),
        ] {
            for release in [false, true] {
                for i in 0..=40 {
                    let progress = i as f32 / 40.;
                    let state = State {
                        windup: if release { 0. } else { progress },
                        attack: if release { progress } else { 0. },
                        aim_pitch: pitch,
                        aim_yaw: yaw,
                        movement: 0.6,
                        running: 0.4,
                        gait: progress * 6.,
                        ..Default::default()
                    };
                    let pose = model.pose(0.4, &state);
                    let head = pose.matrices[part("head")].inverse();
                    let body = pose.matrices[part("body")].inverse();
                    for (index, part) in model.parts.iter().enumerate() {
                        let name = model.rig.nodes[part.node].name.as_str();
                        let upper = matches!(name, "left" | "right");
                        if part.surge_root.is_some()
                            || (!upper
                                && !matches!(
                                    name,
                                    "leftFore" | "rightFore" | "leftHand" | "rightHand"
                                ))
                        {
                            continue;
                        }
                        let to_head = head * pose.matrices[index];
                        let to_body = body * pose.matrices[index];
                        for vertex in &part.vertices {
                            let local = Vec3::new(vertex[0], vertex[1], vertex[2]);
                            // The upper arm joins the shoulder, so its root is
                            // expected to overlap that part of the costume.
                            if !upper || local.y < -0.14 {
                                assert!(
                                    !inside(
                                        to_head.transform_point3(local),
                                        Vec3::new(0., 0.19, 0.005),
                                        Vec3::new(0.288, 0.33, 0.27)
                                    ),
                                    "{name} intersects head at aim {pitch}/{yaw}, release {release}, phase {progress}"
                                );
                            }
                            if !upper || local.y < -0.22 {
                                assert!(
                                    !inside(
                                        to_body.transform_point3(local),
                                        Vec3::new(0., 1.09, 0.),
                                        Vec3::new(0.305, 0.40, 0.223)
                                    ),
                                    "{name} intersects chest at aim {pitch}/{yaw}, release {release}, phase {progress}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn robe_covers_boot_tops_through_the_stride() {
        let model = actor("geada");
        let body = model
            .parts
            .iter()
            .position(|p| model.rig.nodes[p.node].name == "body")
            .unwrap();
        for (forward, strafe, running) in [
            (1., 0., 1.),
            (1., 0., 0.),
            (-1., 0., 0.),
            (0., 1., 0.),
            (0., -1., 0.),
        ] {
            for step in 0..128 {
                // Check the preview cycle and the distance-driven game cycle.
                let gait = (step % 64) as f32 * PI / 32.;
                let step_length = if step >= 64 { 1.4 } else { 0. };
                let state = State {
                    gait,
                    forward,
                    strafe,
                    movement: 1.,
                    running,
                    step_length,
                    ..State::default()
                };
                let pose = model.pose(0., &state);
                let local = pose.matrices[body].inverse();
                for (i, part) in model.parts.iter().enumerate() {
                    let name = model.rig.nodes[part.node].name.as_str();
                    if !name.ends_with("Foot") || part.surge_root.is_some() {
                        continue;
                    }
                    let foot = local * pose.matrices[i];
                    for v in &part.vertices {
                        let p = foot.transform_point3(Vec3::from_slice(v));
                        // Inside the narrow edge of the folds at the hem.
                        if p.y >= 0.305 {
                            let radius = (p.x / 0.412).hypot((p.z - 0.015) / 0.430);
                            assert!(radius < 1., "{name} through hem at {p:?}, step {step}, {forward}/{strafe}/{running}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn fps_arrow_nock_meets_the_bowstring() {
        let model = weapon("arqueiro").unwrap();
        let state = State {
            aim: 1.,
            ..Default::default()
        };
        let pose = model.pose(0., &state);
        let part = |name| {
            model
                .parts
                .iter()
                .position(|part| {
                    let node = &model.rig.nodes[part.node];
                    node.parent >= 0 && model.rig.nodes[node.parent as usize].name == name
                })
                .unwrap()
        };
        let point = |name, local| pose.matrices[part(name)].transform_point3(local);
        let nock = point("arrow", Vec3::ZERO);
        let upper = Vec3::new(0., 0.045 - 0.638, 0.05 + 0.119);
        let lower = Vec3::new(0., 0.045 + 0.638, 0.05 + 0.119);
        assert!(nock.distance(point("string-upper", upper)) < 0.001);
        assert!(nock.distance(point("string-lower", lower)) < 0.001);
        let hook = part("draw-fingers");
        for aim in [0., 1.] {
            for draw in [0., 0.5, 1.] {
                let held = model.pose(
                    0.,
                    &State {
                        aim,
                        draw,
                        ..Default::default()
                    },
                );
                let local = held.matrices[part("arrow")].inverse();
                let fingers = local * held.matrices[hook];
                // One pad above the nock, two below. Measure the actual
                // distance to the tilted string in the arrow's local space.
                for y in [0.030_f32, -0.031, -0.066] {
                    let string = if y > 0. {
                        "string-upper"
                    } else {
                        "string-lower"
                    };
                    let axis = (local * held.matrices[part(string)])
                        .transform_point3(Vec3::ZERO)
                        .normalize();
                    let distance = model.parts[hook]
                        .vertices
                        .iter()
                        .map(|v| fingers.transform_point3(Vec3::from_slice(v)))
                        .filter(|p| (p.y - y).abs() < 0.012)
                        .map(|p| p.cross(axis).length())
                        .fold(f32::INFINITY, f32::min);
                    assert!(
                        distance < 0.012,
                        "pad {y}, aim {aim}, draw {draw}: {distance}"
                    );
                }
            }
        }
        let shot = model.pose(0., &State { kick: 1., ..state });
        let released = shot.matrices[part("string-upper")].transform_point3(upper);
        assert!(
            shot.matrices[hook]
                .transform_point3(Vec3::ZERO)
                .distance(released)
                > 0.12
        );
        assert!(
            shot.matrices[part("arrow")]
                .transform_vector3(Vec3::Z)
                .length()
                < 0.001
        );
    }
}
