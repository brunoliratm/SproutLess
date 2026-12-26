//! Stateful botanical abilities. Stable recipient IDs survive snapshots and
//! team-view conversion; phase transitions remain authoritative on the host.
use crate::{space::*, tactics::Tactic, *};
use std::collections::HashSet;

mod crown;
mod ember;
mod guard;
mod lavender;
mod mint;
pub use crown::{Crown, Spine};
pub(crate) use crown::CROWN_REACH;
pub use ember::{EmberSeed, EmberTrail, EMBER_BURN, EMBER_RADIUS};
pub use guard::{OnionGuard, WeakCloud, CLOUD_RADIUS};
pub use lavender::{LavenderBud, LavenderCollection, BLOOM_AT, BLOOM_RADIUS, BUD_HEALTH};
pub use mint::{HealQuota, MintLink, MINT_GARDEN_RADIUS};

const MAX_GROUPS: usize = 64;

pub fn supported(id: &str) -> bool {
    matches!(id, "hortela" | "pimenta" | "abacaxi" | "cebola" | "lavanda")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Recipient {
    Actor(u64),
    Core,
    Defense(u64),
}

impl Recipient {
    fn swap(&mut self, partner: u64) {
        if let Self::Actor(id) = self {
            swap_actor(id, partner);
        }
    }
}

fn swap_actor(id: &mut u64, partner: u64) {
    if *id == 0 {
        *id = partner;
    } else if *id == partner {
        *id = 0;
    }
}
fn swap_owner(owner: &mut u64, friendly: &mut bool, partner: u64, rival: bool) {
    swap_actor(owner, partner);
    if rival {
        *friendly = !*friendly;
    }
}

fn sane_pos(p: Vec3) -> bool {
    p.is_finite() && p.abs().max_element() <= 256.
}
fn sane_time(x: f32) -> bool {
    x.is_finite() && (0. ..=32.).contains(&x)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Orchard {
    pub mint: Vec<MintLink>,
    pub embers: Vec<EmberTrail>,
    pub crowns: Vec<Crown>,
    // Only the host schedules pulses. Replicas display the victim's Conditions.
    #[serde(skip)]
    acid: Vec<crown::CrownAcid>,
    pub guards: Vec<OnionGuard>,
    pub clouds: Vec<WeakCloud>,
    pub buds: Vec<LavenderBud>,
    pub collections: Vec<LavenderCollection>,
    pub quotas: Vec<HealQuota>,
}

impl Orchard {
    pub(crate) fn swap(&mut self, partner_id: u64, rival: bool) {
        for m in &mut self.mint {
            swap_owner(&mut m.owner, &mut m.friendly, partner_id, rival);
            if let Some(target) = &mut m.target {
                target.swap(partner_id);
            }
        }
        for t in &mut self.embers {
            swap_owner(&mut t.owner, &mut t.friendly, partner_id, rival);
        }
        for c in &mut self.crowns {
            swap_owner(&mut c.owner, &mut c.friendly, partner_id, rival);
            for id in c.hit_out.iter_mut().chain(&mut c.hit_back) {
                id.swap(partner_id);
            }
        }
        for a in &mut self.acid {
            swap_owner(&mut a.owner, &mut a.friendly, partner_id, rival);
            a.target.swap(partner_id);
        }
        for g in &mut self.guards {
            swap_owner(&mut g.owner, &mut g.friendly, partner_id, rival);
            g.target.swap(partner_id);
        }
        for c in &mut self.clouds {
            swap_owner(&mut c.owner, &mut c.friendly, partner_id, rival);
            for id in &mut c.affected {
                id.swap(partner_id);
            }
        }
        for b in &mut self.buds {
            swap_owner(&mut b.owner, &mut b.friendly, partner_id, rival);
        }
        for c in &mut self.collections {
            c.target.swap(partner_id);
        }
        for q in &mut self.quotas {
            q.target.swap(partner_id);
        }
    }

    pub(crate) fn valid(&self) -> bool {
        let capped = [
            self.mint.len(),
            self.embers.len(),
            self.crowns.len(),
            self.guards.len(),
            self.clouds.len(),
            self.collections.len(),
            self.quotas.len(),
        ]
        .into_iter()
        .all(|n| n <= MAX_GROUPS);
        let mut ids = HashSet::new();
        capped
            && self.buds.len() <= 3 * MAX_GROUPS
            && self
                .buds
                .iter()
                .all(|b| b.id != 0 && ids.insert(b.id) && b.valid())
            && self.mint.iter().all(MintLink::valid)
            && self.embers.iter().all(EmberTrail::valid)
            && self.crowns.iter().all(Crown::valid)
            && self.guards.iter().all(OnionGuard::valid)
            && self.clouds.iter().all(WeakCloud::valid)
            && self.collections.iter().all(LavenderCollection::valid)
            && self.quotas.iter().all(HealQuota::valid)
    }
}

impl Game {
    fn orchard_key(&self, t: Target) -> Recipient {
        match t {
            Target::Player => Recipient::Actor(0),
            Target::Core => Recipient::Core,
            Target::Defense(id) => Recipient::Defense(id),
            _ => Recipient::Actor(self.actor_id(t)),
        }
    }

    fn orchard_target(&self, recipient: Recipient, friendly: bool) -> Option<Target> {
        let t = match recipient {
            Recipient::Actor(id) => self.source_actor(id, friendly)?,
            Recipient::Core if friendly && self.mode == "defesa" => Target::Core,
            Recipient::Defense(id) if self.defense(id).is_some_and(|d| d.friendly == friendly) => {
                Target::Defense(id)
            }
            _ => return None,
        };
        self.target_alive(t).then_some(t)
    }

    fn orchard_actor(&self, owner: u64, friendly: bool) -> Option<Target> {
        self.orchard_target(Recipient::Actor(owner), friendly)
    }

    fn orchard_health(&self, t: Target) -> (f32, f32) {
        if let Target::Defense(id) = t {
            self.defense(id).map_or((0., 1.), |d| (d.hp, d.max_hp))
        } else {
            self.target_health(t)
        }
    }

    fn orchard_visible(&self, from: Vec3, t: Target) -> bool {
        if let Target::Defense(id) = t {
            self.defense_clear(from, id)
        } else {
            visible_segment(&self.world.obstacles, from, self.target_body(t), 0.012)
        }
    }

    fn orchard_friends(&self, friendly: bool) -> Vec<Target> {
        let mut targets = self.team_targets(friendly);
        if friendly && self.mode == "defesa" {
            targets.push(Target::Core);
        }
        targets.extend(
            self.defenses
                .iter()
                .filter(|d| d.friendly == friendly && d.max_hp > 0.)
                .map(|d| Target::Defense(d.id)),
        );
        targets.retain(|&t| self.target_alive(t));
        targets
    }

    fn orchard_hidden(&self, target: Target) -> bool {
        match target {
            Target::Player => self.hidden(),
            Target::Ally(_) | Target::Enemy(_) => self.bot(target).hidden(),
            _ => false,
        }
    }

    fn orchard_heal(
        &mut self,
        owner: u64,
        friendly: bool,
        target: Target,
        amount: f32,
        color: &str,
    ) -> f32 {
        let heal = if let Target::Defense(id) = target {
            let (hp, max) = self.orchard_health(target);
            let value = self.orchard_cap_heal(target, amount.min((max - hp).max(0.)));
            if let Some(d) = self.defenses.iter_mut().find(|d| d.id == id && d.hp > 0.) {
                d.hp = (d.hp + value).min(d.max_hp);
                value
            } else {
                0.
            }
        } else {
            self.restore_by(self.orchard_actor(owner, friendly), target, amount)
        };
        if heal > 0. {
            // The garden can heal a cloaked ally without giving them away.
            if !self.orchard_hidden(target) {
                let at = self.target_pos(target);
                self.burst(at + Vec3::Y * 0.35, 4, color);
            }
            if target == Target::Player {
                self.emit(
                    "heal",
                    Event {
                        value: heal,
                        ..Default::default()
                    },
                );
            } else if self.is_partner(target) {
                self.partner_feedback(
                    target,
                    Event {
                        kind: "heal".into(),
                        value: heal,
                        ..Default::default()
                    },
                );
            }
        }
        heal
    }

    fn orchard_commit_pose(&mut self, actor: Target) {
        if actor == Target::Player {
            self.player.skill = self.player.skill.max(0.75);
        } else {
            self.bot_mut(actor).special = self.bot(actor).special.max(0.75);
        }
    }

    pub(crate) fn orchard_preview(&self) -> PowerPreview {
        let pos = self.player.pos;
        match self.hero.id.as_str() {
            "hortela" => self.mint_preview(),
            "pimenta" => PowerPreview::new(pos, 0., ember::LIFE, "sementes", true),
            "abacaxi" => self.crown_preview(),
            "cebola" => self.guard_preview(),
            "lavanda" => self.lavender_preview(),
            _ => {
                PowerPreview::new(pos, 0., 0., "pessoal", false).invalid("Habilidade indisponível.")
            }
        }
    }

    pub(crate) fn orchard_cast(&mut self, p: &PowerPreview) {
        if !p.valid {
            return;
        }
        match self.hero.id.as_str() {
            "hortela" => self.cast_mint(Target::Player),
            "pimenta" => self.cast_ember(Target::Player),
            "abacaxi" => self.cast_crown(Target::Player, self.forward()),
            "cebola" => self.cast_guard(Target::Player),
            "lavanda" => self.cast_lavender(Target::Player, &p.centers),
            _ => {}
        }
    }

    pub(crate) fn orchard_bot(&mut self, actor: Target) -> bool {
        let z = self.bot(actor).clone();
        if !z.valid() || z.frozen > 0. || z.ability > 0. || self.is_partner(actor) {
            return false;
        }
        let visible = self
            .team_targets(!z.ally)
            .into_iter()
            .filter(|&t| self.target_alive(t) && self.sees(&z, t, 14.))
            .min_by(|&a, &b| {
                dist(self.target_pos(a), z.pos).total_cmp(&dist(self.target_pos(b), z.pos))
            });
        let threat = visible.map(|t| self.target_pos(t)).or_else(|| z.awareness.memory(self.time));
        let nearby = threat.is_some_and(|p| dist(p, z.pos) < 10.0);
        match z.kind.as_str() {
            "hortela" => {
                if self.mint_garden_needed(actor) {
                    self.cast_mint(actor);
                    true
                } else {
                    false
                }
            }
            "pimenta" => {
                // Draw a route when retreating instead of spending Q on
                // a stationary seed with no credible firing opportunity.
                if nearby && z.grounded() && matches!(z.tactic, Tactic::Retreat | Tactic::Cover)
                    || nearby && z.hp < 0.60 * z.hp_max && z.velocity.length() > 1.0
                {
                    self.cast_ember(actor);
                    true
                } else {
                    false
                }
            }
            "abacaxi" => {
                let Some(threat) = threat.filter(|p| dist(*p, z.pos) <= CROWN_REACH) else {
                    return false;
                };
                if z.grounded() && z.wind <= 0. {
                    let heading = flat(threat - z.pos).normalize_or(Vec3::Z);
                    let eye = Self::observer_eye(&z);
                    let aim = visible.and_then(|target| {
                        self.exposed_part(target, |p| {
                            crate::tactics::line_of_sight(&self.world.obstacles, eye, p)
                        })
                    }).unwrap_or(threat + Vec3::Y * 1.1);
                    self.cast_crown(actor, (aim - eye).normalize_or(heading));
                    self.crown_flank(actor, heading);
                    true
                } else {
                    false
                }
            }
            "cebola" => {
                let patient = self.guard_recipient(actor);
                let danger = self.recently_hurt(patient, 1.1) || nearby;
                let (hp, max) = self.orchard_health(patient);
                if danger && (hp < max * 0.90 || nearby) {
                    self.cast_guard(actor);
                    true
                } else {
                    false
                }
            }
            "lavanda" => {
                let patient = self
                    .team_targets(z.ally)
                    .into_iter()
                    .filter(|&t| {
                        self.target_alive(t)
                            && dist(z.pos, self.target_pos(t)) <= lavender::REACH
                            && self.orchard_visible(z.center(), t)
                    })
                    .filter(|&t| {
                        let (hp, max) = self.target_health(t);
                        max - hp > 20.
                    })
                    .max_by(|&a, &b| {
                        self.aid_priority(a, true, 0.)
                            .total_cmp(&self.aid_priority(b, true, 0.))
                    });
                let Some(patient) = patient else { return false };
                let route = if patient == actor {
                    threat.map_or(flat(z.velocity), |p| flat(z.pos - p))
                } else {
                    let p = self.target_pos(patient);
                    let velocity = flat(self.target_velocity(patient));
                    flat(p - z.pos) + velocity * 0.8
                };
                let heading = route.normalize_or(Vec3::new(z.angle.sin(), 0., z.angle.cos()));
                let centers = self.lavender_locations(z.pos, heading);
                if centers.len() != 3 {
                    return false;
                }
                self.cast_lavender(actor, &centers);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn tick_orchard(&mut self, dt: f32) {
        if dt <= 0. || !dt.is_finite() || self.over.is_some() || self.result_left > 0. {
            return;
        }
        self.tick_mint(dt);
        self.tick_embers(dt);
        self.tick_crowns(dt);
        self.tick_guards(dt);
        self.tick_lavender(dt);
    }

    pub fn orchard_repeat(&self) -> Option<&'static str> {
        if !self.target_alive(Target::Player) {
            return None;
        }
        match self.hero.id.as_str() {
            "abacaxi" if self.crown_ready(0) => Some("Chamar espinhos"),
            "cebola" if self.guard_ready(0) => Some("Estourar última camada"),
            _ => None,
        }
    }

    pub(crate) fn repeat_orchard(&mut self) {
        match self.orchard_repeat() {
            Some("Chamar espinhos") => self.recall_crown(Target::Player),
            Some("Estourar última camada") => self.release_guard(Target::Player),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn arena(id: &str) -> Game {
        let mut g = Game::new(
            Config {
                plant: id.into(),
                mode: "treino".into(),
                ..Default::default()
            },
            51,
        );
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.world.bases = None;
        g.enemies.clear();
        g.allies.clear();
        g.defenses.clear();
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        g.player.grounded = true;
        g.player.spawn_protection = 0.;
        g
    }
    pub(super) fn ally(g: &mut Game, id: &str, pos: Vec3) -> Target {
        let hero = data().plants.iter().find(|h| h.id == id).unwrap();
        let mut z = g.squad_member(hero, true, g.allies.len());
        z.hp = z.hp_max;
        z.pos = pos;
        z.spawn_protection = 0.;
        g.allies.push(z);
        Target::Ally(g.allies.len() - 1)
    }
    pub(super) fn hostile(g: &mut Game, id: &str, pos: Vec3) -> Target {
        let i = g.add_enemy(id, pos);
        g.enemies[i].spawn_protection = 0.;
        Target::Enemy(i)
    }

    #[test]
    fn swaps_only_actor_ids_and_factions_in_snapshot() {
        let mut g = arena("lavanda");
        let p = g.orchard_preview();
        g.orchard_cast(&p);
        let ids: Vec<_> = g.orchard.buds.iter().map(|b| b.id).collect();
        assert!(g.orchard.valid());
        g.orchard.swap(998, true);
        assert!(g.orchard.buds.iter().all(|b| b.owner == 998 && !b.friendly));
        assert_eq!(ids, g.orchard.buds.iter().map(|b| b.id).collect::<Vec<_>>());
        g.orchard.swap(998, true);
        assert!(g.orchard.buds.iter().all(|b| b.owner == 0 && b.friendly));
        assert!(g.orchard.valid());
    }
}
