use super::*;

const DURATION: f32 = 8.;
const REACH: f32 = 9.5;
pub const MINT_GARDEN_RADIUS: f32 = 2.25;
const INTERVAL: f32 = 0.64;
const CAP: f32 = 32.;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MintLink {
    pub owner: u64,
    pub friendly: bool,
    pub target: Option<Recipient>,
    pub center: Vec3,
    pub from: Vec3,
    pub to: Vec3,
    pub age: f32,
    pub life: f32,
    pub active: bool,
    pub next: f32,
}
impl MintLink {
    pub(super) fn valid(&self) -> bool {
        [self.center, self.from, self.to].into_iter().all(sane_pos)
            && sane_time(self.age)
            && sane_time(self.life)
            && sane_time(self.next)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HealQuota {
    pub target: Recipient,
    pub life: f32,
    pub used: f32,
}
impl HealQuota {
    pub(super) fn valid(&self) -> bool {
        sane_time(self.life) && self.used.is_finite() && (0. ..=CAP + 0.01).contains(&self.used)
    }
}

impl Game {
    fn mint_reaches(&self, actor: Target, t: Target) -> bool {
        let from = self.target_pos(actor);
        let to = self.target_pos(t);
        !self.orchard_hidden(t)
            && dist(from, to) <= REACH
            && (from.y - to.y).abs() < 1.4
            && self.orchard_visible(self.target_body(actor), t)
    }

    fn mint_recipient(&self, actor: Target) -> Option<Target> {
        let pos = self.target_pos(actor);
        self.orchard_friends(self.target_friendly(actor))
            .into_iter()
            .filter_map(|t| {
                let (hp, max) = self.orchard_health(t);
                let missing = max - hp;
                if t == actor || missing <= 0. || !self.mint_reaches(actor, t) {
                    return None;
                }
                let mut score = missing / max.max(1.) + 0.18 * (missing / 75.).min(1.)
                    - 0.016 * dist(pos, self.target_pos(t));
                if actor == Target::Player {
                    let delta = self.target_body(t) - self.eye();
                    let aim = self.forward().dot(delta.normalize_or_zero());
                    if aim < 0.80 {
                        return None;
                    }
                    score += 2. * ((aim - 0.94) / 0.06).clamp(0., 1.);
                }
                Some((t, score))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(t, _)| t)
    }

    pub(crate) fn control_mint(&mut self, i: &Input) {
        let p = &self.player;
        // Q/C previews suppress aim to cancel firearm input. Keep an
        // existing root on physical RMB, but don't acquire one in a preview.
        // Pauses and disconnected guests clear both modifiers.
        let keeping = i.power_alt && self.orchard.mint.iter().any(|m| m.owner == 0 && m.target.is_some());
        let held = ((i.aim && !i.cancel_fire) || keeping)
            && !i.fire
            && !i.dash
            && p.dash <= 0.
            && self.target_alive(Target::Player)
            && !self.sheltered(p.pos, true)
            && !self.vanguard_locked(0);
        if held {
            self.hold_mint(Target::Player);
        } else {
            self.release_mint(0);
        }
    }

    fn release_mint(&mut self, owner: u64) {
        self.orchard
            .mint
            .retain(|m| m.owner != owner || m.target.is_none());
    }

    fn hold_mint(&mut self, actor: Target) {
        let owner = self.actor_id(actor);
        let friendly = self.target_friendly(actor);
        let current = self
            .orchard
            .mint
            .iter()
            .find(|m| m.owner == owner && m.target.is_some())
            .and_then(|m| m.target)
            .and_then(|key| self.orchard_target(key, friendly))
            .filter(|&t| self.mint_reaches(actor, t));
        // Moving the crosshair must not reset the pulse clock. A topped-up
        // partner can keep the root until another wounded ally needs it.
        if let Some(t) = current {
            let (hp, max) = self.orchard_health(t);
            if hp < max {
                return;
            }
        }
        let next = self.mint_recipient(actor);
        if next.is_none() && current.is_some() && actor == Target::Player {
            return;
        }
        self.release_mint(owner);
        if let Some(t) = next {
            self.add_mint(actor, Some(t));
        }
    }

    fn inside_mint_garden(&self, center: Vec3, t: Target) -> bool {
        let pos = self.target_pos(t);
        dist(pos, center) <= MINT_GARDEN_RADIUS
            && (pos.y - center.y).abs() <= 0.9
            && self.orchard_visible(center + Vec3::Y * 0.16, t)
    }

    pub(super) fn mint_garden_needed(&self, actor: Target) -> bool {
        let z = self.bot(actor);
        let center = self.surface(z.pos);
        z.hp < z.hp_max * 0.68
            || self.orchard_friends(z.ally).into_iter().any(|t| {
                let (hp, max) = self.orchard_health(t);
                t != actor && max - hp >= 22. && self.inside_mint_garden(center, t)
            })
    }

    pub(super) fn mint_preview(&self) -> PowerPreview {
        PowerPreview::new(
            self.surface(self.player.pos),
            MINT_GARDEN_RADIUS,
            DURATION,
            "jardim",
            true,
        )
    }

    pub(super) fn cast_mint(&mut self, actor: Target) {
        let owner = self.actor_id(actor);
        self.orchard
            .mint
            .retain(|m| m.owner != owner || m.target.is_some());
        self.add_mint(actor, None);
    }

    fn add_mint(&mut self, actor: Target, target: Option<Target>) {
        if self.orchard.mint.len() >= MAX_GROUPS {
            return;
        }
        let center = self.surface(self.target_pos(actor));
        self.orchard.mint.push(MintLink {
            owner: self.actor_id(actor),
            friendly: self.target_friendly(actor),
            target: target.map(|t| self.orchard_key(t)),
            center,
            from: center,
            to: target.map_or(center, |t| self.target_pos(t)),
            age: 0.,
            life: DURATION,
            active: true,
            // Starting over must never beat the cadence of holding a root.
            next: if target.is_some() { INTERVAL } else { 0.42 },
        });
        if target.is_some() {
            self.world_sound(center + Vec3::Y * 0.7, "root", 0.58);
        }
    }

    /// Called by the common healing path after it has computed the actual
    /// missing health. Overlapping roots and gardens share a recipient quota.
    pub(crate) fn orchard_cap_heal(&mut self, recipient: Target, value: f32) -> f32 {
        if value <= 0. || !value.is_finite() {
            return 0.;
        }
        let key = self.orchard_key(recipient);
        let covered = self.orchard.mint.iter().any(|m| {
            m.active
                && match m.target {
                    Some(t) => t == key || key == Recipient::Actor(m.owner),
                    None => {
                        m.friendly == self.target_friendly(recipient)
                            && self.inside_mint_garden(m.center, recipient)
                    }
                }
        });
        if !covered {
            return value;
        }
        if let Some(q) = self
            .orchard
            .quotas
            .iter_mut()
            .find(|q| q.target == key && q.life > 0.)
        {
            let actual = value.min((CAP - q.used).max(0.));
            q.used += actual;
            return actual;
        }
        if self.orchard.quotas.len() >= MAX_GROUPS {
            // Capacity exhaustion cannot increase healing beyond the cap.
            return 0.;
        }
        let actual = value.min(CAP);
        self.orchard.quotas.push(HealQuota {
            target: key,
            life: 1.,
            used: actual,
        });
        actual
    }

    // When both ends of a root need healing, let it pulse instead of
    // interrupting it every frame to shoot the same teammate. A critical
    // patient, a higher-priority ally or a close threat takes precedence.
    pub(crate) fn sharing_mint_root(
        &self,
        z: &Enemy,
        aid: Option<Target>,
        contact: Option<Target>,
    ) -> bool {
        if z.kind != "hortela" || z.hp_max - z.hp < 6. || z.evading(self.time) {
            return false;
        }
        let threat = contact
            .map(|t| self.target_pos(t))
            .or_else(|| z.awareness.memory(self.time));
        if threat.is_some_and(|p| dist(z.pos, p) < 7.) {
            return false;
        }
        self.orchard.mint.iter().any(|m| {
            if m.owner != z.id || !m.active {
                return false;
            }
            let Some(t) = m.target.and_then(|key| self.orchard_target(key, z.ally)) else {
                return false;
            };
            let (hp, max) = self.orchard_health(t);
            aid.is_none_or(|chosen| chosen == t) && hp > max * 0.45 && max - hp >= 6.
        })
    }

    pub(super) fn tick_mint(&mut self, dt: f32) {
        for q in &mut self.orchard.quotas {
            q.life = (q.life - dt).max(0.);
        }
        self.orchard.quotas.retain(|q| q.life > 0.);
        // Bots can maintain a root during Q cooldown. LAN proxies receive
        // their own input in the player view, including rival guests.
        for t in (0..self.allies.len())
            .map(Target::Ally)
            .chain((0..self.enemies.len()).map(Target::Enemy))
        {
            let z = self.bot(t);
            if z.kind != "hortela" || self.is_human_id(z.id) {
                continue;
            }
            // The primary trigger releases RMB, including support rounds.
            // Wait for recovery instead of playing a fresh root every shot.
            if z.valid()
                && z.frozen <= 0.
                && z.wind <= 0.
                && z.attack <= 0.
                && z.cd <= 0.
                && !self.vanguard_locked(z.id)
                && !self.sheltered(z.pos, z.ally)
            {
                self.hold_mint(t);
            } else {
                self.release_mint(z.id);
            }
        }
        for i in 0..self.orchard.mint.len() {
            let m = self.orchard.mint[i].clone();
            let field = &mut self.orchard.mint[i];
            field.next = (field.next - dt).max(0.);
            // A held root has no deadline. Keep the animation clock moving
            // past the initial growth while staying inside snapshot bounds.
            field.age += dt;
            if field.age >= 2. * DURATION {
                field.age -= DURATION;
            }
            let pulse = field.next <= 0.;
            if pulse {
                field.next = INTERVAL;
            }
            let healed = if let Some(key) = m.target {
                let Some((owner, target)) = self
                    .orchard_actor(m.owner, m.friendly)
                    .zip(self.orchard_target(key, m.friendly))
                    .filter(|&(a, t)| {
                        !self.sheltered(self.target_pos(a), m.friendly) && self.mint_reaches(a, t)
                    })
                else {
                    self.orchard.mint[i].life = 0.;
                    continue;
                };
                let from = self.target_pos(owner);
                let to = self.target_pos(target);
                let root = &mut self.orchard.mint[i];
                root.from = from;
                root.to = to;
                root.center = from;
                if !pulse {
                    continue;
                }
                let own = self.orchard_heal(m.owner, m.friendly, owner, 6., "#83edac");
                let shared = self.orchard_heal(m.owner, m.friendly, target, 6., "#83edac");
                // Only a pulse on the connected teammate identifies a healer.
                // A detached garden never discloses its caster's position.
                if shared > 0. {
                    self.signal_aid(owner, INTERVAL);
                }
                own + shared
            } else {
                field.life = (field.life - dt).max(0.);
                if !pulse || field.life <= 0. {
                    continue;
                }
                let mut total = 0.;
                for t in self.orchard_friends(m.friendly) {
                    if self.inside_mint_garden(m.center, t) {
                        total += self.orchard_heal(m.owner, m.friendly, t, 6.5, "#83edac");
                    }
                }
                total
            };
            if healed > 0. {
                self.world_sound(self.orchard.mint[i].center, "heal", 0.32);
            }
        }
        self.orchard.mint.retain(|m| m.life > 0.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchard::tests::{ally, arena};

    fn hold(g: &mut Game) {
        g.control_mint(&Input {
            aim: true,
            ..Default::default()
        });
    }

    #[test]
    fn root_prioritizes_aim_tracks_the_same_ally_and_retargets_after_healing() {
        let mut g = arena("hortela");
        let mate = ally(&mut g, "bambu", Vec3::NEG_Z * 4.);
        let low = ally(&mut g, "milho", Vec3::new(2., 0., -3.));
        g.bot_mut(mate).hp -= 4.;
        g.bot_mut(low).hp = 10.;
        g.player.hp = 30.;
        let cd = g.player.power_cd;
        hold(&mut g);
        let id = g.orchard_key(mate);
        assert_eq!(g.orchard.mint[0].target, Some(id));
        g.bot_mut(mate).pos = Vec3::X * 6.;
        hold(&mut g);
        g.tick_orchard(INTERVAL);
        assert_eq!(g.orchard.mint[0].to, g.bot(mate).pos);
        assert_eq!(g.player.hp, 36.);
        assert_eq!(g.bot(mate).hp, g.bot(mate).hp_max);
        hold(&mut g);
        assert_eq!(g.orchard.mint[0].target, Some(g.orchard_key(low)));
        assert_eq!(g.player.power_cd, cd);
        for _ in 0..350 {
            hold(&mut g);
            g.tick_orchard(0.1);
        }
        assert!(g.bot(low).hp > 10. && g.orchard.valid());
        assert_eq!(g.orchard.mint.len(), 1);
    }

    #[test]
    fn a_hidden_ally_cannot_be_traced_by_the_root() {
        let mut g = arena("hortela");
        let mate = ally(&mut g, "pitaya", Vec3::NEG_Z * 3.);
        g.bot_mut(mate).hp -= 25.;
        hold(&mut g);
        assert_eq!(g.orchard.mint.len(), 1);
        g.bot_mut(mate).bonus_time = 4.;
        g.tick_orchard(0.05);
        hold(&mut g);
        assert!(g.orchard.mint.is_empty());
        g.bot_mut(mate).bonus_time = 0.;
        hold(&mut g);
        assert_eq!(g.orchard.mint.len(), 1);
    }

    #[test]
    fn root_breaks_before_a_pulse_and_taps_cannot_speed_it_up() {
        let mut g = arena("hortela");
        let mate = ally(&mut g, "bambu", Vec3::NEG_Z * 3.);
        g.bot_mut(mate).hp = 25.;
        for stop in [
            Input::default(),
            Input {
                aim: true,
                fire: true,
                ..Default::default()
            },
            Input {
                aim: true,
                cancel_fire: true,
                ..Default::default()
            },
            Input {
                aim: true,
                dash: true,
                ..Default::default()
            },
        ] {
            hold(&mut g);
            g.tick_orchard(INTERVAL - 0.02);
            g.control_mint(&stop);
            g.tick_orchard(0.05);
            assert!(g.orchard.mint.is_empty());
            assert_eq!(g.bot(mate).hp, 25.);
        }
        hold(&mut g);
        g.bot_mut(mate).pos = Vec3::NEG_Z * (REACH + 0.1);
        g.tick_orchard(INTERVAL);
        assert!(g.orchard.mint.is_empty());
        g.bot_mut(mate).pos = Vec3::NEG_Z * 3.;
        hold(&mut g);
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: -1.5,
            w: 4.,
            d: 0.2,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        g.tick_orchard(INTERVAL);
        assert!(g.orchard.mint.is_empty());
        assert_eq!(g.bot(mate).hp, 25.);
    }

    #[test]
    fn garden_coexists_with_root_and_pulses_where_planted_until_expiry() {
        let mut g = arena("hortela");
        let mate = ally(&mut g, "bambu", Vec3::NEG_Z * 2.);
        let outside = ally(&mut g, "milho", Vec3::X * 2.26);
        let covered = ally(&mut g, "cacau", Vec3::X * -2.);
        for t in [mate, outside, covered] {
            g.bot_mut(t).hp = 25.;
        }
        g.player.hp = 30.;
        g.world.obstacles.push(Obstacle {
            x: -1.,
            z: 0.,
            w: 0.2,
            d: 3.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        hold(&mut g);
        let p = g.orchard_preview();
        assert_eq!((p.kind, p.radius, p.seconds), ("jardim", 2.25, 8.));
        g.orchard_cast(&p);
        assert_eq!(g.orchard.mint.len(), 2);
        g.tick_orchard(INTERVAL);
        assert_eq!((g.player.hp, g.bot(mate).hp), (42.5, 37.5));
        g.control_mint(&Input::default());
        g.player.pos = Vec3::Z * 5.;
        g.tick_orchard(0.7);
        assert_eq!((g.player.hp, g.bot(mate).hp), (42.5, 44.));
        assert_eq!((g.bot(outside).hp, g.bot(covered).hp), (25., 25.));
        g.tick_orchard(7.);
        assert!(g.orchard.mint.is_empty());
    }

    #[test]
    fn garden_heals_living_core_and_pots_and_respects_the_shared_quota() {
        let mut g = arena("hortela");
        g.mode = "defesa".into();
        g.core.pos = Vec3::X * 1.6;
        g.core.hp_max = 100.;
        g.core.hp = 20.;
        let mut pot = Defense::new(DefenseKind::Dew, Vec3::NEG_Z * 1.8, 0., true, 0);
        pot.potted = true;
        pot.hp = 10.;
        g.deploy(pot);
        let dead = ally(&mut g, "milho", Vec3::Z);
        g.bot_mut(dead).hp = 0.;
        g.orchard_cast(&g.orchard_preview());
        g.tick_orchard(0.45);
        assert_eq!(g.bot(dead).hp, 0.);
        assert_eq!(g.core.hp, 26.5);
        assert_eq!(g.defenses[0].hp, 16.5);
        assert_eq!(g.restore_by(None, Target::Core, 60.), CAP - 6.5);
        assert_eq!(g.core.hp, 20. + CAP);
    }

    #[test]
    fn bot_releases_the_root_to_fire_and_keeps_the_planted_garden() {
        let mut g = arena("milho");
        let bot = ally(&mut g, "hortela", Vec3::Z * 4.);
        g.player.hp = 30.;
        g.bot_mut(bot).cd = 0.;
        g.cast_mint(bot);
        g.tick_orchard(INTERVAL * 0.75);
        let has_root = |g: &Game| g.orchard.mint.iter().any(|m| m.target.is_some());
        assert!(has_root(&g));

        // Human fire cancels RMB. A bot can't keep the link pulsing
        // throughout a shot or restart it between consecutive rounds.
        g.bot_mut(bot).wind = 0.12;
        g.tick_orchard(INTERVAL * 0.3);
        assert!(!has_root(&g));
        assert_eq!(g.player.hp, 30.);
        g.bot_mut(bot).wind = 0.;
        g.bot_mut(bot).attack = 1.;
        g.tick_orchard(0.04);
        assert!(!has_root(&g));
        g.bot_mut(bot).attack = 0.;
        g.bot_mut(bot).cd = 0.1;
        g.tick_orchard(0.04);
        assert!(!has_root(&g));

        g.bot_mut(bot).cd = 0.;
        g.tick_orchard(INTERVAL);
        assert_eq!(g.player.hp, 36.);
        assert!(has_root(&g));
        assert!(g.orchard.mint.iter().any(|m| m.target.is_none()));
    }

    #[test]
    fn bots_hold_roots_independently_of_garden_cooldown_and_skip_humans() {
        let mut g = arena("milho");
        let bot = ally(&mut g, "hortela", Vec3::Z * 4.);
        g.player.hp = 30.;
        g.bot_mut(bot).ability = 8.;
        g.tick_orchard(INTERVAL);
        assert_eq!(g.player.hp, 36.);
        assert!(!g.mint_garden_needed(bot));
        g.bot_mut(bot).pos = Vec3::Z;
        assert!(g.mint_garden_needed(bot));
        g.orchard.mint.clear();
        g.partner_id = Some(g.bot(bot).id);
        g.tick_orchard(INTERVAL);
        assert!(g.orchard.mint.is_empty());
    }
}
