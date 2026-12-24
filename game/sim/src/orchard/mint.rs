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
    pub(super) fn mint_recipient(&self, actor: Target) -> Option<Target> {
        let friendly = self.target_friendly(actor);
        let pos = self.target_pos(actor);
        let from = self.target_body(actor);
        let gaze = if actor == Target::Player {
            self.forward()
        } else {
            let z = self.bot(actor);
            Vec3::new(z.angle.sin(), 0., z.angle.cos())
        };
        self.orchard_friends(friendly)
            .into_iter()
            .filter(|&t| {
                t != actor
                    && self.orchard_visible(from, t)
                    && dist(pos, self.target_pos(t)) <= REACH
                    && (self.target_pos(t).y - pos.y).abs() < 1.4
            })
            .filter_map(|t| {
                let (hp, max) = self.orchard_health(t);
                let missing = (max - hp).max(0.);
                if missing < 1. {
                    return None;
                }
                let delta = self.target_body(t) - from;
                let aim = gaze.dot(delta.normalize_or_zero());
                // Prefer wounded front-line allies; an explicit aim has
                // additional weight but never heals a healthy body first.
                let score = missing / max.max(1.)
                    + 0.18 * (missing / 75.).min(1.)
                    + 0.23
                        * if actor == Target::Player {
                            ((aim - 0.94) / 0.06).clamp(0., 1.)
                        } else {
                            0.
                        }
                    - 0.016 * dist(pos, self.target_pos(t));
                Some((t, score))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(t, _)| t)
    }

    pub(super) fn mint_preview(&self) -> PowerPreview {
        let from = self.surface(self.player.pos);
        if let Some(t) = self.mint_recipient(Target::Player) {
            let to = self.target_pos(t);
            let mut p = PowerPreview::new(to, 0., DURATION, "raiz", true);
            p.centers.push(from);
            p.centers.push(to);
            p
        } else {
            PowerPreview::new(from, MINT_GARDEN_RADIUS, DURATION, "jardim", true)
        }
    }

    pub(super) fn cast_mint(&mut self, actor: Target) {
        let owner = self.actor_id(actor);
        let friendly = self.target_friendly(actor);
        let center = self.surface(self.target_pos(actor));
        let target = self.mint_recipient(actor);
        let to = target.map_or(center, |t| self.target_pos(t));
        self.orchard.mint.retain(|m| m.owner != owner);
        if self.orchard.mint.len() >= MAX_GROUPS {
            return;
        }
        let key = target.map(|t| self.orchard_key(t));
        self.orchard.mint.push(MintLink {
            owner,
            friendly,
            target: key,
            center,
            from: center,
            to,
            age: 0.,
            life: DURATION,
            active: true,
            next: 0.42,
        });
    }

    /// Called by the common healing path after it has computed the actual
    /// missing health. Only recipients of a currently active root are capped.
    pub(crate) fn orchard_cap_heal(&mut self, recipient: Target, value: f32) -> f32 {
        if value <= 0. || !value.is_finite() {
            return 0.;
        }
        let key = self.orchard_key(recipient);
        let roots = self
            .orchard
            .mint
            .iter()
            .any(|m| m.active && (m.target == Some(key) || key == Recipient::Actor(m.owner)));
        if !roots {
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

    pub(super) fn tick_mint(&mut self, dt: f32) {
        for q in &mut self.orchard.quotas {
            q.life = (q.life - dt).max(0.);
        }
        self.orchard.quotas.retain(|q| q.life > 0.);
        for i in 0..self.orchard.mint.len() {
            let m = self.orchard.mint[i].clone();
            let Some(owner) = self.orchard_actor(m.owner, m.friendly) else {
                self.orchard.mint[i].life = 0.;
                continue;
            };
            let from = self.target_pos(owner);
            let target = m.target.and_then(|t| self.orchard_target(t, m.friendly));
            let active = if m.target.is_some() {
                target.is_some_and(|t| {
                    dist(from, self.target_pos(t)) <= REACH
                        && (from.y - self.target_pos(t).y).abs() < 1.4
                        && self.orchard_visible(self.target_body(owner), t)
                })
            } else {
                dist(from, m.center) <= MINT_GARDEN_RADIUS
                    && (from.y - m.center.y).abs() <= 0.9
                    && visible_segment(
                        &self.world.obstacles,
                        m.center + Vec3::Y * 0.16,
                        self.target_body(owner),
                        0.012,
                    )
            };
            let to = target.map_or(m.center, |t| self.target_pos(t));
            let root = &mut self.orchard.mint[i];
            root.from = from;
            root.to = to;
            root.active = active;
            root.age += dt;
            root.life = (root.life - dt).max(0.);
            root.next = (root.next - dt).max(0.);
            let pulse = active && root.life > 0. && root.next <= 0.;
            if root.next <= 0. {
                root.next = INTERVAL;
            }
            if pulse {
                let amount = if m.target.is_some() { 6.0 } else { 6.5 };
                let mut healed = self.orchard_heal(m.owner, m.friendly, owner, amount, "#83edac");
                if let Some(t) = target {
                    healed += self.orchard_heal(m.owner, m.friendly, t, amount, "#83edac");
                }
                if healed > 0. {
                    self.world_sound(m.center, "heal", 0.32);
                }
            }
        }
        self.orchard.mint.retain(|m| m.life > 0.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchard::tests::{ally, arena};

    #[test]
    fn root_shares_healing_but_a_wall_or_leaving_the_garden_stops_it() {
        let mut g = arena("hortela");
        let mate = ally(&mut g, "bambu", Vec3::X * 3.);
        g.player.hp = 30.;
        g.bot_mut(mate).hp = 25.;
        let p = g.orchard_preview();
        assert_eq!(p.kind, "raiz");
        g.orchard_cast(&p);
        g.tick_orchard(0.45);
        assert!(g.player.hp > 30. && g.bot(mate).hp > 25.);
        let hp = (g.player.hp, g.bot(mate).hp);
        g.world.obstacles.push(Obstacle {
            x: 1.5,
            z: 0.,
            w: 0.2,
            d: 4.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        g.tick_orchard(0.7);
        assert_eq!(hp, (g.player.hp, g.bot(mate).hp));
        assert!(!g.orchard.mint[0].active);

        let mut g = arena("hortela");
        g.player.hp = 30.;
        let p = g.orchard_preview();
        assert_eq!(p.kind, "jardim");
        g.orchard_cast(&p);
        g.tick_orchard(0.45);
        assert!(g.player.hp > 30.);
        g.player.pos = Vec3::X * 4.;
        let hp = g.player.hp;
        g.tick_orchard(0.7);
        assert_eq!(g.player.hp, hp);
    }
}
