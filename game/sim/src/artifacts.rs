//! Persistent devices. Actors and devices use durable IDs so a swap of the
//! local controller, a respawn or removal from the bot roster preserves ownership.
use crate::space::*;
pub use crate::whirlpool::Whirlpool;
use crate::*;
use std::f32::consts::{PI, TAU};

mod crossing;
mod ghosts;
mod placement;
mod shots;

const MAX_DEVICES: usize = 16;
const MAX_ACTORS: usize = 260;
const WIRE_LIFE: f32 = 14.;
const WIRE_HP: f32 = 28.;
const WIRE_HEIGHT: f32 = 0.52;
const GARDEN_WINDOW: f32 = 3.5;
const ROOT_HEIGHT: f32 = 0.25;
const SHIELD_LOCK: f32 = 3.;
const LEAF_HP: f32 = 160.;
const LEAF_WIDTH: f32 = 1.08;
const LEAF_HEIGHT: f32 = 0.95;
const FORGE_HP: f32 = 180.;
const FORGE_WIDTH: f32 = 1.4;
const FORGE_HEIGHT: f32 = 1.2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Wire {
    pub id: u64,
    pub owner: u64,
    pub friendly: bool,
    /// Ground points beneath each arrow's attachment.
    pub ends: [Vec3; 2],
    pub hp: [f32; 2],
    pub life: f32,
    /// A triggered connection is spent but rings visibly for a moment.
    pub ring: f32,
}
impl Wire {
    pub fn tips(&self) -> [Vec3; 2] {
        self.ends.map(|p| p + Vec3::Y * WIRE_HEIGHT)
    }
    pub fn armed(&self) -> bool {
        self.life > 0. && self.ring <= 0. && self.hp.iter().all(|&hp| hp > 0.)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mark {
    pub owner: u64,
    pub friendly: bool,
    pub pos: Vec3,
    pub life: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Garden {
    pub owner: u64,
    pub friendly: bool,
    pub first: u64,
    pub second: Option<u64>,
    pub pending: f32,
    planned: Option<Vec3>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Pose {
    pub pos: Vec3,
    /// Same convention as Player::yaw; a bot's model faces PI - yaw.
    pub yaw: f32,
    pub moving: f32,
    pub crouch: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ghost {
    pub id: u64,
    pub owner: u64,
    pub friendly: bool,
    pub pose: Pose,
    pub life: f32,
    pub duration: f32,
    path: Vec<Pose>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Leaf {
    pub id: u64,
    pub owner: u64,
    pub friendly: bool,
    pub pose: Pose,
    pub hp: f32,
    pub raised: bool,
    pub forge: bool,
    /// Seconds since the barrier was projected, or since it was lowered.
    pub age: f32,
    /// Presentation only. A short tap reverses the unfolding motion in place.
    pub projection: f32,
    /// Reuse delay after the last hit shattered the barrier.
    pub lock: f32,
    pub hit: f32,
    pub width: f32,
}
impl Leaf {
    pub fn max_hp(&self) -> f32 {
        if self.forge {
            FORGE_HP
        } else {
            LEAF_HP
        }
    }
    fn origin(pose: Pose, forge: bool) -> (Vec3, Vec3) {
        let (reach, height) = if forge { (1.18, 1.27) } else { (0.86, 1.03) };
        let from = pose.pos + Vec3::Y * height;
        (from, from + direction(pose.yaw, 0.) * reach)
    }
    pub fn center(&self) -> Vec3 {
        Self::origin(self.pose, self.forge).1
    }
    pub fn side(&self) -> Vec3 {
        direction(self.pose.yaw + PI * 0.5, 0.)
    }
    pub fn half_height(&self) -> f32 {
        if self.forge {
            FORGE_HEIGHT
        } else {
            LEAF_HEIGHT
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ActorFrame {
    id: u64,
    friendly: bool,
    pose: Pose,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct History {
    owner: u64,
    friendly: bool,
    since: f32,
    path: Vec<Pose>,
    was_hidden: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Artifacts {
    pub wires: Vec<Wire>,
    pub marks: Vec<Mark>,
    pub gardens: Vec<Garden>,
    pub ghosts: Vec<Ghost>,
    pub shields: Vec<Leaf>,
    pub whirlpools: Vec<Whirlpool>,
    frames: Vec<ActorFrame>,
    history: Vec<History>,
}

fn swap_id(id: &mut u64, partner: u64) {
    if *id == 0 {
        *id = partner;
    } else if *id == partner {
        *id = 0;
    }
}
fn remap(id: &mut u64, side: &mut bool, partner: u64, rival: bool) {
    swap_id(id, partner);
    if rival {
        *side = !*side;
    }
}
fn bounded(v: f32, max: f32) -> bool {
    v.is_finite() && (0. ..=max).contains(&v)
}
fn point_valid(v: Vec3) -> bool {
    v.is_finite() && v.abs().max_element() <= 1000.
}
impl Pose {
    fn valid(&self) -> bool {
        point_valid(self.pos)
            && self.yaw.is_finite()
            && bounded(self.moving, 10.)
            && bounded(self.crouch, 1.)
    }
}
impl Artifacts {
    pub(crate) fn swap(&mut self, partner: u64, rival: bool) {
        for x in &mut self.wires {
            remap(&mut x.owner, &mut x.friendly, partner, rival);
        }
        for x in &mut self.marks {
            remap(&mut x.owner, &mut x.friendly, partner, rival);
        }
        for x in &mut self.gardens {
            remap(&mut x.owner, &mut x.friendly, partner, rival);
        }
        for x in &mut self.ghosts {
            remap(&mut x.owner, &mut x.friendly, partner, rival);
        }
        for x in &mut self.whirlpools {
            remap(&mut x.owner, &mut x.friendly, partner, rival);
        }
        for x in &mut self.shields {
            remap(&mut x.owner, &mut x.friendly, partner, rival);
        }
        for x in &mut self.frames {
            remap(&mut x.id, &mut x.friendly, partner, rival);
        }
        for x in &mut self.history {
            remap(&mut x.owner, &mut x.friendly, partner, rival);
        }
    }
    pub(crate) fn valid(&self) -> bool {
        [
            self.wires.len(),
            self.marks.len(),
            self.gardens.len(),
            self.ghosts.len(),
            self.whirlpools.len(),
            self.history.len(),
        ]
        .into_iter()
        .all(|n| n <= MAX_DEVICES)
            && self.frames.len() <= MAX_ACTORS
            && self.wires.iter().all(|x| {
                x.ends.into_iter().all(point_valid)
                    && x.ends[0].distance(x.ends[1]) <= 8.
                    && x.hp.into_iter().all(|h| bounded(h, WIRE_HP))
                    && bounded(x.life, WIRE_LIFE)
                    && bounded(x.ring, 0.8)
            })
            && self
                .marks
                .iter()
                .all(|x| point_valid(x.pos) && bounded(x.life, 3.))
            && self.gardens.iter().all(|x| {
                x.first != 0
                    && x.second != Some(x.first)
                    && bounded(x.pending, GARDEN_WINDOW)
                    && x.planned.is_none_or(point_valid)
            })
            && self.ghosts.iter().all(|x| {
                x.pose.valid()
                    && bounded(x.life, 2.)
                    && bounded(x.duration, 2.)
                    && x.path.len() <= 22
                    && !x.path.is_empty()
                    && x.path.iter().all(Pose::valid)
            })
            && self.whirlpools.iter().all(Whirlpool::valid)
            && self.shields.len() <= MAX_ACTORS
            && self.shields.iter().all(|x| {
                x.pose.valid()
                    && bounded(x.hp, x.max_hp())
                    && bounded(x.age, 10.)
                    && bounded(x.projection, 1.)
                    && bounded(x.lock, SHIELD_LOCK)
                    && (!x.raised || x.hp > 0. && x.lock == 0.)
                    && bounded(x.hit, 1.)
                    && bounded(x.width, if x.forge { FORGE_WIDTH } else { LEAF_WIDTH })
            })
            && self.frames.iter().all(|x| x.pose.valid())
            && self.history.iter().all(|x| {
                bounded(x.since, 0.2) && x.path.len() <= 21 && x.path.iter().all(Pose::valid)
            })
    }
}

/// Ray contacts do not expose vector indices. A shot may destroy a device,
/// and later shots in the same frame must still resolve against fresh state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ArtifactContact {
    Wire(u64, usize),
    Ghost(u64),
    Leaf(u64),
}

impl Game {
    pub fn hand_shield(&self, owner: u64, friendly: bool) -> Option<&Leaf> {
        self.artifacts
            .shields
            .iter()
            .find(|x| x.owner == owner && x.friendly == friendly)
    }

    pub fn forge_shield(&self, owner: u64, friendly: bool) -> Option<&Leaf> {
        self.hand_shield(owner, friendly)
            .filter(|x| x.forge && x.raised)
    }

    fn artifact_actor(&self, actor: Target) -> (u64, bool, Pose) {
        if actor == Target::Player {
            (
                0,
                true,
                Pose {
                    pos: self.player.pos,
                    yaw: self.player.yaw,
                    moving: self.player.move_amount.clamp(0., 1.),
                    crouch: 0.,
                },
            )
        } else {
            let z = self.bot(actor);
            (
                z.id,
                z.ally,
                Pose {
                    pos: z.pos,
                    yaw: PI - z.angle,
                    moving: z.moving.clamp(0., 1.),
                    crouch: 0.,
                },
            )
        }
    }
    fn artifact_owner_alive(&self, id: u64, friendly: bool) -> bool {
        self.source_actor(id, friendly)
            .is_some_and(|a| self.target_alive(a))
    }
    fn artifact_kind(&self, actor: Target) -> &str {
        if actor == Target::Player {
            &self.hero.id
        } else {
            &self.bot(actor).kind
        }
    }
    fn artifact_eye(&self, actor: Target) -> Vec3 {
        if actor == Target::Player {
            self.eye()
        } else {
            let z = self.bot(actor);
            z.pos + Vec3::Y * z.d.height * 0.81
        }
    }
    pub fn artifacts_repeat(&self) -> Option<&'static str> {
        if self.player.hp <= 0. || self.player.down > 0. {
            return None;
        }
        match self.hero.id.as_str() {
            "lirio"
                if self.artifacts.gardens.iter().any(|x| {
                    x.owner == 0
                        && x.friendly
                        && x.pending > 0.
                        && self.target_alive(Target::Defense(x.first))
                }) =>
            {
                Some("Plantar segundo broto")
            }
            _ => None,
        }
    }
    pub(crate) fn repeat_artifacts(&mut self) {
        if self.artifacts_repeat().is_some() {
            let p = self.artifacts_preview();
            if p.valid {
                self.plant_second(Target::Player, p.center);
            }
        }
    }

    pub(crate) fn artifact_attack(&mut self, actor: Target) {
        match self.artifact_kind(actor) {
            "pitaya" => self.reveal_ghost(actor),
            "vitoria" | "ferreiro" => self.set_shield(actor, false),
            _ => {}
        }
    }
}
