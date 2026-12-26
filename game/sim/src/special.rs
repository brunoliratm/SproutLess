//! Shared rules for persistent abilities. Owners are stable combat IDs, not
//! team-vector indices (these change on death and during LAN perspective swaps).
use super::*;

impl Game {
    pub(crate) fn reset_specials(&mut self) {
        self.orchard = Default::default();
        self.artifacts = Default::default();
        self.vanguard = Default::default();
    }

    pub(crate) fn skill_damage(
        &mut self,
        owner: u64,
        friendly: bool,
        victim: Target,
        amount: f32,
        from: Vec3,
    ) {
        if !amount.is_finite()
            || amount <= 0.
            || self.result_left > 0.
            || self.over.is_some()
            || !self.target_alive(victim)
            || self.protected(victim)
            || self.target_friendly(victim) == friendly
        {
            return;
        }
        if self.is_human_id(owner) {
            return self.guest_power_damage(owner, victim, amount, from);
        }
        match victim {
            Target::Defense(id) => self.damage_defense(id, amount),
            Target::Core => self.harm(victim, amount, from, false),
            Target::Enemy(i) if owner == 0 && friendly => {
                self.hit_from(i, amount, false, "power", Some(from));
            }
            _ => self.bot_power_damage(owner, friendly, victim, amount, from),
        }
    }

    /// Only expose commands executable now. Holding a key previews the same
    /// action as a quick tap, and does not buy a second use of the ability.
    pub fn repeat_name(&self) -> Option<&'static str> {
        if self.player.down > 0. || self.player.hp <= 0. || self.result_left > 0. {
            return None;
        }
        if self.hero.id == "milho" && self.player.stance.active() {
            return Some("Sair da sentinela");
        }
        if self.player.tow_target.is_some() {
            return Some("Soltar cabo");
        }
        self.orchard_repeat()
            .or_else(|| self.artifacts_repeat())
            .or_else(|| self.vanguard_repeat())
    }

    pub(crate) fn repeat_power(&mut self) {
        match self.hero.id.as_str() {
            "milho" => {
                self.player.stance.left = 0.;
                self.world_sound(self.player.pos, "release", 0.44);
            }
            "mergulhador" => {
                self.release_cable(Target::Player);
                self.world_sound(self.eye(), "snap", 0.5);
            }
            "abacaxi" | "cebola" => self.repeat_orchard(),
            "lirio" => {
                let p = self.artifacts_preview();
                if !p.valid {
                    self.tip(p.reason);
                    return;
                }
                self.repeat_artifacts()
            }
            "ferreiro" | "cuspidor" | "roqueiro" => self.repeat_vanguard(),
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ShotBlock {
    Bud(u64),
    Device(artifacts::ArtifactContact),
}

impl Game {
    /// Clip a shot to the *nearest* temporary object, within the distance
    /// already allowed by level geometry and character bodies.
    pub(crate) fn shot_block(
        &self,
        from: Vec3,
        dir: Vec3,
        limit: f32,
        radius: f32,
        friendly: bool,
    ) -> Option<(f32, ShotBlock)> {
        let device = self.artifact_contact(from, dir, limit, radius, friendly);
        let limit = device.map_or(limit, |(d, _)| d);
        if let Some((id, d)) = self.orchard_bud_contact(from, dir, limit, radius, friendly) {
            if d < limit {
                return Some((d, ShotBlock::Bud(id)));
            }
        }
        device.map(|(d, hit)| (d, ShotBlock::Device(hit)))
    }

    pub(crate) fn hit_block(&mut self, block: ShotBlock, amount: f32, friendly: bool, from: Vec3) {
        if self.result_left > 0. || self.over.is_some() || amount <= 0. {
            return;
        }
        match block {
            ShotBlock::Bud(id) => {
                self.orchard_damage_bud(id, amount, friendly);
            }
            ShotBlock::Device(contact) => self.artifact_hit(contact, amount, friendly, from),
        }
    }

    /// A hive spends its guard only on a direct light round. Area effects,
    /// melee contacts and environmental damage never consume it.
    pub(crate) fn catch_round(
        &mut self,
        victim: Target,
        attacker: Option<u64>,
        from: Vec3,
        weapon: &str,
    ) -> bool {
        if self.vanguard.hives.is_empty() || matches!(victim, Target::Core | Target::Defense(_)) {
            return false;
        }
        let light = !matches!(
            weapon,
            "bomba"
                | "bananeira"
                | "melancia"
                | "coco"
                | "cebola"
                | "cuspidor"
                | "cannon"
                | "spark"
                | "orquidea"
                | "pimenta"
                | "roqueiro"
                | "windblade"
                | "crystal"
        );
        self.vanguard_intercept(victim, attacker, from, light)
    }
}
