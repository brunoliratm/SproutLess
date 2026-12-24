//! Support weapons spend the same rounds and cooldown as an attack. Both
//! player and bots must be able to trace an unobstructed line to the ally.
use super::*;
const AID_RANGE: f32 = 18.;
const HONEY: f32 = 48.;

impl Game {
    fn credit_aid(&mut self, actor: Target, value: f32) {
        self.earn_surge(actor, value * if self.teams { 0.082 } else { 0.031 });
    }

    /// Attribution is optional for autonomous pots and fields left behind.
    /// Count only restored health on other living members of the same team.
    pub(crate) fn restore_by(&mut self, actor: Option<Target>, t: Target, amount: f32) -> f32 {
        if self.result_left > 0. {
            return 0.;
        }
        if !self.target_alive(t) || (t == Target::Core && self.mode != "defesa") {
            return 0.;
        }
        let (hp, max) = self.target_health(t);
        let value = self.orchard_cap_heal(t, (max - hp).min(amount));
        if value <= 0. {
            return 0.;
        }
        if t == Target::Core {
            self.core.hp += value;
        } else {
            self.heal_target(t, value);
        }
        if let Some(source) =
            actor.filter(|&a| a != t && self.target_friendly(a) == self.target_friendly(t))
        {
            self.score_support(source, t, value);
            self.credit_aid(source, value);
            self.credit_human_assistance(source, value);
        }
        value
    }

    fn aid_need(&self, id: &str, ally: Target) -> f32 {
        if !self.target_alive(ally) {
            return 0.;
        }
        let (hp, max) = self.target_health(ally);
        match id {
            "hortela" | "medico" => (1. - hp / max).max(0.),
            "apicultor" if ally != Target::Core => {
                let shield = if ally == Target::Player {
                    self.player.shield
                } else {
                    self.bot(ally).shield
                };
                (1. - shield / HONEY).max(0.) * (1.25 - 0.65 * (hp / max))
            }
            _ => 0.,
        }
    }

    pub(crate) fn recently_hurt(&self, t: Target, seconds: f32) -> bool {
        match t {
            Target::Player => self.player.since_damage < seconds,
            Target::Core => true,
            _ => self.time - self.bot(t).damage_at < seconds,
        }
    }

    /// The recipient's missing health, remaining protection and recent hits
    /// determine the value of a round. A healthy, unshielded teammate in a
    /// fight can need protection more than a mildly injured teammate in cover.
    pub(crate) fn aid_priority(&self, t: Target, heal: bool, shield_goal: f32) -> f32 {
        if !self.target_alive(t) {
            return 0.;
        }
        let (hp, max) = self.target_health(t);
        let shield = match t {
            Target::Player => self.player.shield,
            Target::Core => 0.,
            _ => self.bot(t).shield,
        };
        let missing = (1. - hp / max.max(1.)).clamp(0., 1.);
        let exposed = (1. - (hp + shield) / max.max(1.)).clamp(0., 1.);
        let danger = if self.recently_hurt(t, 1.8) { 0.30 } else { 0. };
        let healing = if heal {
            missing * (0.82 + 0.5 * exposed) + (missing * 4.).min(1.) * danger
        } else {
            0.
        };
        let shielding = if shield_goal > 0. {
            (1. - shield / shield_goal).clamp(0., 1.) * (0.22 + 0.95 * exposed + danger)
        } else {
            0.
        };
        healing.max(shielding)
    }

    pub(crate) fn visible_support_target(&self, actor: Target, ally: Target, range: f32) -> bool {
        let z = self.bot(actor);
        actor != ally
            && matches!(ally, Target::Player | Target::Ally(_) | Target::Enemy(_))
            && self.target_friendly(ally) == z.ally
            && self.exposed_target(ally)
            && dist(z.pos, self.target_pos(ally)) <= range
            && visible_segment(
                &self.world.obstacles,
                z.center(),
                self.target_body(ally),
                0.025,
            )
    }

    pub(crate) fn bot_aid_target(&self, actor: Target, foe: Option<Target>) -> Option<Target> {
        let z = self.bot(actor);
        if !matches!(z.kind.as_str(), "hortela" | "medico" | "apicultor")
            || z.wind > 0.
            || z.cd > 0.44
            || z.hp <= 0.
            || z.frozen > 0.
            || z.hidden()
            || z.moving_to_cover()
            || z.evading(self.time)
        {
            return None;
        }
        // The foe used for firing may temporarily leave the field of view as
        // the medic turns toward a friend. Retain the local threat memory.
        let threat = foe
            .filter(|&t| self.target_alive(t))
            .map(|t| self.target_pos(t))
            .or_else(|| z.awareness.memory(self.time));
        let gap = threat.map_or(f32::INFINITY, |p| dist(z.pos, p));
        if gap < 3.8 || (gap < 7. && z.hp < z.hp_max * 0.50) {
            return None;
        }
        let mut best = None;
        let mut score = if gap < 8. {
            0.62
        } else if threat.is_some() {
            0.30
        } else {
            0.075
        };
        for t in self.team_targets(z.ally) {
            if !self.visible_support_target(actor, t, AID_RANGE) {
                continue;
            }
            let distance = dist(z.pos, self.target_pos(t));
            let heal = matches!(z.kind.as_str(), "hortela" | "medico");
            let shield = if heal { 0. } else { HONEY };
            let need = self.aid_priority(t, heal, shield);
            let turn = z.heading_error(self.target_pos(t) - z.pos).abs();
            let urgency = need / (1. + distance * 0.026) - turn * 0.045;
            if urgency > score {
                best = Some(t);
                score = urgency;
            }
        }
        best
    }
    fn under_reticle(&self) -> Option<Target> {
        let id = self.hero.id.as_str();
        if !matches!(id, "hortela" | "medico" | "apicultor") {
            return None;
        }
        let eye = self.eye();
        let ray = self.forward();
        let mut gap = wall_distance(&self.world.obstacles, eye, ray, AID_RANGE, 0.);
        if let Some(&(_, t, _)) = self.body_hits(eye, ray, gap, 0.01).first() {
            gap = t
        }
        let mut result = None;
        let candidates = (0..self.allies.len())
            .map(Target::Ally)
            .chain((self.mode == "defesa").then_some(Target::Core));
        for t in candidates {
            if self.aid_need(id, t) <= 0. {
                continue;
            }
            let (r, h) = if t == Target::Core {
                (0.84, 1.54)
            } else {
                let a = self.bot(t);
                (a.d.radius + 0.13, a.d.height)
            };
            let n = body_distance(eye, ray, self.target_pos(t), r, h, gap);
            if n < gap && visible_segment(&self.world.obstacles, eye, self.target_body(t), 0.) {
                result = Some(t);
                gap = n;
            }
        }
        result
    }
    pub fn aiding(&self) -> Option<&'static str> {
        self.under_reticle().map(|t| match t {
            Target::Core => "Cuidar do broto",
            _ if matches!(self.hero.id.as_str(), "hortela" | "medico") => "Curar aliado",
            _ => "Proteger aliado",
        })
    }
    pub(crate) fn help_shot(&mut self) -> bool {
        let Some(ally) = self.under_reticle() else {
            return false;
        };
        self.give_aid(Target::Player, ally);
        true
    }
    pub(crate) fn give_aid(&mut self, actor: Target, t: Target) -> bool {
        if actor == t
            || self.target_friendly(t) != self.target_friendly(actor)
            || !self.target_alive(t)
        {
            return false;
        }
        let player = actor == Target::Player;
        if !player && (!self.target_alive(actor) || t != Target::Core && !self.exposed_target(t)) {
            return false;
        }
        let (from, id) = if player {
            (self.eye(), self.hero.id.as_str())
        } else {
            let z = self.bot(actor);
            (z.center(), z.hero.unwrap().id.as_str())
        };
        let to = self.target_body(t);
        if self.aid_need(id, t) <= 0.
            || from.distance(to) > AID_RANGE + 0.6
            || !visible_segment(&self.world.obstacles, from, to, 0.)
        {
            return false;
        }
        let (value, color) = if matches!(id, "hortela" | "medico") {
            let add = self.restore_by(
                Some(actor),
                t,
                if t == Target::Core {
                    5.5
                } else if id == "medico" {
                    12.
                } else if player {
                    8.5
                } else {
                    14.
                },
            );
            (add, "#80ffc1")
        } else {
            let shield = if t == Target::Player {
                self.player.shield
            } else {
                self.bot(t).shield
            };
            let add = (HONEY - shield).min(12.);
            self.shield_target(actor, t, shield + add, 4.2);
            (add, "#ffcd54")
        };
        // Refreshing an expired shield on an idle teammate does not build C.
        let taking_hits = self.recently_hurt(t, 4.);
        if id == "apicultor" {
            if taking_hits {
                self.credit_aid(actor, value);
            }
            self.credit_human_assistance(actor, value);
        }
        self.beam_from(
            from,
            to,
            if id == "medico" { "medico" } else { "spark" },
            color,
            player,
            Some(self.actor_id(actor)),
        );
        self.burst(to, 4, color);
        // Only successful, visible support fire gives the shooter away.
        let flash = self.time + 0.42;
        if player {
            self.player.aid_flash_until = flash;
            self.grant_charge(
                value
                    * if matches!(id, "hortela" | "medico") {
                        0.108
                    } else {
                        0.066
                    },
            );
            self.emit(
                "aid",
                Event {
                    pos: to + Vec3::Y * 0.66,
                    value,
                    color: color.into(),
                    ..Default::default()
                },
            );
        } else {
            let z = self.bot_mut(actor);
            z.aid_flash_until = flash;
            z.attack = 1.;
            z.charge = (z.charge
                + value
                    * if matches!(id, "hortela" | "medico") {
                        0.108
                    } else {
                        0.066
                    })
            .min(100.);
            self.npc_sound(actor, "heal", 0.38, Some(to));
        }
        value > 0.
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn team_arena() -> Game {
        let mut game = Game::new(
            Config {
                mode: "equipes".into(),
                ..Default::default()
            },
            13,
        );
        game.world.obstacles.clear();
        game.enemies.clear();
        game.allies.clear();
        game.defenses.clear();
        game.fields.clear();
        game.pickups.clear();
        game.player.pos = Vec3::new(20., 0., 20.);
        game.player.since_damage = 10.;
        game.time = 10.;
        game
    }

    pub(crate) fn add_bot(g: &mut Game, id: &str, friendly: bool, pos: Vec3) -> Target {
        let roster = if friendly {
            &data().plants
        } else {
            &data().fighters
        };
        let hero = roster.iter().find(|h| h.id == id).unwrap();
        let bot = Enemy {
            id: g.id(),
            kind: id.into(),
            hero: Some(hero),
            ally: friendly,
            bot_plant: friendly,
            pos,
            hp: hero.hp,
            hp_max: hero.hp,
            d: EnemyDef {
                height: 1.9,
                radius: 0.55,
                range: 18.,
                hp: hero.hp,
                speed: hero.speed,
                damage: 16.,
                ..Default::default()
            },
            cadence: 0.45,
            scale: 1.,
            ability: 999.,
            damage_at: -100.,
            ..Default::default()
        };
        if friendly {
            g.allies.push(bot);
            Target::Ally(g.allies.len() - 1)
        } else {
            g.enemies.push(bot);
            Target::Enemy(g.enemies.len() - 1)
        }
    }

    #[test]
    fn medic_turns_during_cooldown_to_the_ally_in_greatest_danger() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "hortela", true, Vec3::ZERO);
        let near = add_bot(&mut g, "milho", true, Vec3::Z * 4.);
        let urgent = add_bot(&mut g, "coco", true, Vec3::Z * 10.);
        let foe = add_bot(&mut g, "marujo", false, Vec3::new(9., 0., 8.));
        g.bot_mut(medic).cd = 0.40;
        g.bot_mut(near).hp *= 0.72;
        g.bot_mut(near).damage_at = 9.7;
        g.bot_mut(urgent).hp *= 0.25;
        g.bot_mut(urgent).damage_at = 9.8;
        assert_eq!(g.bot_aid_target(medic, Some(foe)), Some(urgent));
        let health = g.bot(urgent).hp;
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 7.,
            w: 2.,
            d: 0.5,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        assert_eq!(g.bot_aid_target(medic, Some(foe)), Some(near));
        g.give_aid(medic, urgent);
        assert_eq!(g.bot(urgent).hp, health);
    }

    #[test]
    fn protector_prefers_the_ally_under_fire_and_then_resumes_combat() {
        let mut g = team_arena();
        let protector = add_bot(&mut g, "apicultor", false, Vec3::ZERO);
        let idle = add_bot(&mut g, "marujo", false, Vec3::Z * 3.);
        let exposed = add_bot(&mut g, "ferreiro", false, Vec3::Z * 7.);
        g.player.pos = Vec3::X * 12.;
        g.bot_mut(exposed).damage_at = 9.8;
        assert_eq!(
            g.bot_aid_target(protector, Some(Target::Player)),
            Some(exposed)
        );
        g.give_aid(protector, exposed);
        assert_eq!(g.bot(exposed).shield, 12.);
        let beam = g.events.iter().find(|e| e.kind == "beam").unwrap();
        assert_eq!(beam.actor, Some(g.bot(protector).id));
        assert!(!beam.gun);
        assert_eq!(g.bot(idle).shield, 0.);
        g.bot_mut(exposed).shield = 40.;
        assert_eq!(g.bot_aid_target(protector, Some(Target::Player)), None);
    }

    #[test]
    fn aid_does_not_turn_away_from_a_close_attack_or_interrupt_retreat() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "hortela", true, Vec3::ZERO);
        let ally = add_bot(&mut g, "milho", true, Vec3::Z * 5.);
        let foe = add_bot(&mut g, "marujo", false, Vec3::X * 3.);
        g.bot_mut(ally).hp *= 0.12;
        assert_eq!(g.bot_aid_target(medic, Some(foe)), None);
        g.bot_mut(foe).pos = Vec3::X * 6.;
        g.bot_mut(medic).hp *= 0.40;
        assert_eq!(g.bot_aid_target(medic, Some(foe)), None);
        let z = g.bot_mut(medic);
        z.tactic = Tactic::Retreat;
        z.plan = Some(Vec3::NEG_X * 8.);
        assert_eq!(g.bot_aid_target(medic, None), None);
    }
}
