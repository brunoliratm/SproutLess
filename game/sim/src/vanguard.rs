//! Persistent, perspective-neutral state for the approved zombie techniques.
//! Every target stored here is an actor identity, never an index in a roster.
use super::*;
use crate::space::{flat, visible_segment};
mod movement;
mod support;
mod wave;

pub const FORGE_PREPARE: f32 = 0.45;
pub const FORGE_RUSH: f32 = 0.60;
pub const FORGE_RECOVER: f32 = 0.35;
pub const FORGE_REACH: f32 = 9.;
pub const NINJA_PREPARE: f32 = 0.10;
pub const NINJA_RUSH: f32 = 0.40;
pub const NINJA_RECOVER: f32 = 0.15;
pub const NINJA_REACH: f32 = 8.;
pub const RALLY_TIME: f32 = 6.5;
pub const RALLY_RADIUS: f32 = 9.;
pub const HIVE_TIME: f32 = 6.;
pub const WAVE_WARN: f32 = 0.24;
pub const WAVE_TIME: f32 = 0.78;
pub const WAVE_REACH: f32 = 7.5;
pub const WAVE_HALF: f32 = 3.1;
pub const SLIDE_TIME: f32 = 0.48;
pub const SLIDE_REACH: f32 = 4.8;
pub const SLUDGE_TIME: f32 = 6.;
const SLUDGE_HEAL: f32 = 90.;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ForgePhase {
    Prepare,
    Advance,
    Recover,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ForgeRush {
    pub owner: u64,
    pub friendly: bool,
    pub origin: Vec3,
    pub direction: Vec3,
    pub phase: ForgePhase,
    pub elapsed: f32,
    pub distance: f32,
    pub wall: bool,
    pub hits: Vec<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rhythm {
    pub owner: u64,
    pub friendly: bool,
    pub age: f32,
    pub beat: u8,
    pub charged: bool,
    pub recipients: Vec<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hive {
    pub owner: u64,
    pub friendly: bool,
    pub recipient: u64,
    pub age: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Swarm {
    pub owner: u64,
    pub friendly: bool,
    pub target: Option<u64>,
    pub origin: Vec3,
    pub pos: Vec3,
    pub age: f32,
    pub fade: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Wave {
    pub owner: u64,
    pub friendly: bool,
    pub origin: Vec3,
    pub direction: Vec3,
    pub reverse: bool,
    pub age: f32,
    pub hits: Vec<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sludge {
    pub owner: u64,
    pub friendly: bool,
    pub points: Vec<Vec3>,
    pub direction: Vec3,
    pub age: f32,
    pub sliding: bool,
    pub tick: f32,
}
impl Sludge {
    pub fn fraction(&self) -> f32 {
        (1. - self.age / SLUDGE_TIME).clamp(0., 1.)
    }
    pub fn radius(&self) -> f32 {
        1.25 * (0.55 + 0.45 * self.fraction())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Drink {
    pub owner: u64,
    pub friendly: bool,
    pub points: Vec<Vec3>,
    pub fraction: f32,
    pub age: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RhythmCure {
    pub owner: u64,
    pub friendly: bool,
    pub center: Vec3,
    pub charged: bool,
    pub age: f32,
    pub recipients: Vec<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Vanguard {
    pub rushes: Vec<ForgeRush>,
    pub rhythms: Vec<Rhythm>,
    pub hives: Vec<Hive>,
    pub swarms: Vec<Swarm>,
    pub waves: Vec<Wave>,
    pub sludges: Vec<Sludge>,
    pub drinks: Vec<Drink>,
    pub cures: Vec<RhythmCure>,
}

fn sane(p: Vec3) -> bool {
    p.is_finite() && p.abs().max_element() <= 1000.
}
fn unit(p: Vec3) -> bool {
    sane(p) && p.y.abs() < 0.01 && (0.90..=1.10).contains(&p.length_squared())
}
fn time(t: f32, max: f32) -> bool {
    t.is_finite() && (0. ..=max).contains(&t)
}
fn points(p: &[Vec3]) -> bool {
    !p.is_empty() && p.len() <= 16 && p.iter().copied().all(sane)
}
fn ids(p: &[u64]) -> bool {
    p.len() <= 256
}

impl Vanguard {
    pub(crate) fn swap(&mut self, partner_id: u64, rival: bool) {
        let map = |id: u64| {
            if id == 0 {
                partner_id
            } else if id == partner_id {
                0
            } else {
                id
            }
        };
        macro_rules! common {
            ($items:expr) => {
                for x in $items {
                    x.owner = map(x.owner);
                    x.friendly ^= rival;
                }
            };
        }
        common!(&mut self.rushes);
        common!(&mut self.rhythms);
        common!(&mut self.hives);
        common!(&mut self.swarms);
        common!(&mut self.waves);
        common!(&mut self.sludges);
        common!(&mut self.drinks);
        common!(&mut self.cures);
        for x in &mut self.rushes {
            for id in &mut x.hits {
                *id = map(*id)
            }
        }
        for x in &mut self.waves {
            for id in &mut x.hits {
                *id = map(*id)
            }
        }
        for x in &mut self.rhythms {
            for id in &mut x.recipients {
                *id = map(*id)
            }
        }
        for x in &mut self.cures {
            for id in &mut x.recipients {
                *id = map(*id)
            }
        }
        for x in &mut self.hives {
            x.recipient = map(x.recipient)
        }
        for x in &mut self.swarms {
            x.target = x.target.map(map)
        }
    }

    pub(crate) fn valid(&self) -> bool {
        [
            self.rushes.len(),
            self.rhythms.len(),
            self.hives.len(),
            self.swarms.len(),
            self.waves.len(),
            self.sludges.len(),
            self.drinks.len(),
            self.cures.len(),
        ]
        .into_iter()
        .all(|n| n <= 64)
            && self.rushes.iter().all(|s| {
                sane(s.origin)
                    && unit(s.direction)
                    && time(s.elapsed, FORGE_RUSH + 0.01)
                    && time(s.distance, FORGE_REACH + 0.10)
                    && ids(&s.hits)
            })
            && self
                .rhythms
                .iter()
                .all(|s| time(s.age, RALLY_TIME + 0.01) && s.beat <= 3 && ids(&s.recipients))
            && self.hives.iter().all(|s| time(s.age, HIVE_TIME + 0.01))
            && self
                .swarms
                .iter()
                .all(|s| sane(s.origin) && sane(s.pos) && time(s.age, 2.2) && time(s.fade, 0.6))
            && self.waves.iter().all(|s| {
                sane(s.origin)
                    && unit(s.direction)
                    && time(s.age, WAVE_WARN + WAVE_TIME + 0.25)
                    && ids(&s.hits)
            })
            && self.sludges.iter().all(|s| {
                points(&s.points)
                    && unit(s.direction)
                    && time(s.age, SLUDGE_TIME + 0.01)
                    && time(s.tick, 0.4)
            })
            && self
                .drinks
                .iter()
                .all(|s| points(&s.points) && time(s.fraction, 1.) && time(s.age, 0.6))
            && self
                .cures
                .iter()
                .all(|s| sane(s.center) && time(s.age, 0.8) && ids(&s.recipients))
    }
}

fn actor(g: &Game, id: u64) -> Option<Target> {
    if id == 0 {
        Some(Target::Player)
    } else {
        g.allies
            .iter()
            .position(|z| z.id == id)
            .map(Target::Ally)
            .or_else(|| g.enemies.iter().position(|z| z.id == id).map(Target::Enemy))
    }
}
fn live(g: &Game, id: u64) -> Option<Target> {
    actor(g, id).filter(|&a| g.target_alive(a))
}
fn facing(g: &Game, a: Target) -> Vec3 {
    if a == Target::Player {
        flat(g.forward()).normalize_or(Vec3::NEG_Z)
    } else {
        let z = g.bot(a);
        Vec3::new(z.angle.sin(), 0., z.angle.cos())
    }
}
fn ninja(g: &Game, a: Target) -> bool {
    if a == Target::Player {
        g.hero.id == "ninja"
    } else {
        g.bot(a).hero.is_some() && g.bot(a).kind == "ninja"
    }
}
fn rush_timing(g: &Game, a: Target) -> (f32, f32, f32, f32) {
    if ninja(g, a) {
        (NINJA_PREPARE, NINJA_RUSH, NINJA_RECOVER, NINJA_REACH)
    } else {
        (FORGE_PREPARE, FORGE_RUSH, FORGE_RECOVER, FORGE_REACH)
    }
}
fn grounded(g: &Game, a: Target) -> bool {
    if a == Target::Player {
        g.player.grounded
    } else {
        g.bot(a).grounded()
    }
}
fn size(g: &Game, a: Target) -> (f32, f32) {
    if a == Target::Player || g.is_partner(a) {
        (PLAYER_RADIUS, 1.8)
    } else {
        let z = g.bot(a);
        (z.d.radius, z.d.height)
    }
}
fn clear(g: &Game, a: Vec3, b: Vec3) -> bool {
    visible_segment(&g.world.obstacles, a, b, 0.015)
}
fn owns(g: &Game, id: u64, friendly: bool) -> Option<Target> {
    live(g, id).filter(|&a| g.target_friendly(a) == friendly)
}

impl Game {
    pub(crate) fn vanguard_preview(&self) -> PowerPreview {
        match self.hero.id.as_str() {
            "ferreiro" | "ninja" => self.movement_preview(true),
            "roqueiro" => {
                PowerPreview::new(self.player.pos, RALLY_RADIUS, RALLY_TIME, "ritmo", true)
            }
            "apicultor" => self.hive_preview(),
            "marujo" => self.wave_preview(),
            "cuspidor" => self.movement_preview(false),
            _ => PowerPreview::new(self.player.pos, 0., 0., "pessoal", true)
                .invalid("Habilidade indisponível."),
        }
    }

    pub(crate) fn vanguard_cast(&mut self, _p: &PowerPreview) {
        let who = Target::Player;
        let dir = facing(self, who);
        match self.hero.id.as_str() {
            "ferreiro" | "ninja" => self.start_forge(who, dir),
            "roqueiro" => self.start_rhythm(who),
            "apicultor" => {
                let target = self.hive_aim();
                self.attach_hive(who, target)
            }
            "marujo" => self.start_wave(who, dir),
            "cuspidor" => self.start_sludge(who, dir),
            _ => {}
        }
    }

    pub(crate) fn vanguard_bot(&mut self, actor: Target) -> bool {
        let z = self.bot(actor);
        if !self.target_alive(actor) || z.frozen > 0. || self.vanguard_locked(z.id) {
            return false;
        }
        match z.kind.as_str() {
            "ferreiro" | "ninja" => self.bot_forge(actor),
            "roqueiro" => self.bot_rhythm(actor),
            "apicultor" => self.bot_hive(actor),
            "marujo" => self.bot_wave(actor),
            "cuspidor" => self.bot_sludge(actor),
            _ => false,
        }
    }

    pub fn vanguard_locked(&self, owner: u64) -> bool {
        self.vanguard.rushes.iter().any(|q| q.owner == owner)
            || self
                .vanguard
                .sludges
                .iter()
                .any(|s| s.owner == owner && s.sliding)
    }

    pub fn vanguard_action(&self, owner: u64) -> Option<(&'static str, f32)> {
        if let Some(q) = self.vanguard.rushes.iter().find(|r| r.owner == owner) {
            let a = actor(self, owner)?;
            let (prepare, rush, recover, _) = rush_timing(self, a);
            let shadow = ninja(self, a);
            return Some(match q.phase {
                ForgePhase::Prepare => (
                    if shadow {
                        "ninja_prepare"
                    } else {
                        "forge_prepare"
                    },
                    q.elapsed / prepare,
                ),
                ForgePhase::Advance => (
                    if shadow { "ninja_rush" } else { "forge_rush" },
                    q.elapsed / rush,
                ),
                ForgePhase::Recover => (
                    if shadow {
                        "ninja_recover"
                    } else {
                        "forge_recover"
                    },
                    q.elapsed / recover,
                ),
            });
        }
        if let Some(field) = self.fields.iter().find(|field| {
            field.owner == owner
                && matches!(field.kind.as_str(), "plantao" | "baliza")
                && field.max - field.life < 0.32
        }) {
            let pose = if field.kind == "plantao" {
                "medic_inject"
            } else {
                "compass_beacon"
            };
            return Some((pose, ((field.max - field.life) / 0.32).clamp(0., 1.)));
        }
        if let Some(s) = self
            .vanguard
            .sludges
            .iter()
            .find(|s| s.owner == owner && s.sliding)
        {
            return Some(("sludge_slide", (s.age / SLIDE_TIME).clamp(0., 1.)));
        }
        if let Some(s) = self.vanguard.drinks.iter().find(|s| s.owner == owner) {
            return Some(("sludge_drink", (s.age / 0.54).clamp(0., 1.)));
        }
        self.vanguard
            .waves
            .iter()
            .find(|w| w.owner == owner && w.age < WAVE_WARN + WAVE_TIME)
            .map(|w| {
                (
                    if w.reverse {
                        "undertow_reverse"
                    } else {
                        "undertow"
                    },
                    (w.age / (WAVE_WARN + WAVE_TIME)).clamp(0., 1.),
                )
            })
    }

    pub fn vanguard_repeat(&self) -> Option<&'static str> {
        match self.hero.id.as_str() {
            "ferreiro"
                if self
                    .vanguard
                    .rushes
                    .iter()
                    .any(|r| r.owner == 0 && r.phase != ForgePhase::Recover) =>
            {
                Some("Frear")
            }
            "roqueiro" if self.vanguard.rhythms.iter().any(|r| r.owner == 0) => Some("Curar"),
            "cuspidor"
                if self
                    .vanguard
                    .sludges
                    .iter()
                    .any(|s| s.owner == 0 && self.can_drink(Target::Player, s)) =>
            {
                Some("Beber")
            }
            _ => None,
        }
    }

    pub(crate) fn repeat_vanguard(&mut self) {
        match self.vanguard_repeat() {
            Some("Frear") => {
                if let Some(r) = self.vanguard.rushes.iter_mut().find(|r| r.owner == 0) {
                    r.phase = ForgePhase::Recover;
                    r.elapsed = 0.;
                    r.wall = false;
                    self.world_sound(self.player.pos, "snap", 0.65);
                }
            }
            Some("Curar") => self.end_rhythm(0),
            Some("Beber") => self.drink_sludge(0),
            _ => {}
        }
    }

    pub(crate) fn tick_vanguard(&mut self, dt: f32) {
        if dt <= 0. || !dt.is_finite() {
            return;
        }
        if self.over.is_some() || self.result_left > 0. {
            self.vanguard = Vanguard::default();
            return;
        }
        self.tick_forge(dt);
        self.tick_rhythm(dt);
        self.tick_hives(dt);
        self.tick_waves(dt);
        self.tick_sludge(dt);
        for q in &mut self.vanguard.cures {
            q.age += dt;
        }
        self.vanguard.cures.retain(|q| q.age < 0.73);
        for q in &mut self.vanguard.drinks {
            q.age += dt;
        }
        self.vanguard.drinks.retain(|q| q.age < 0.54);
    }
}

#[cfg(test)]
mod tests;
