use super::*;
use glam::Quat;

const LIFE: f32 = 5.5;
pub const BLOOM_AT: f32 = 4.4;
pub const BLOOM_RADIUS: f32 = 2.6;
pub const BUD_HEALTH: f32 = 32.;
const PICKUP_RADIUS: f32 = 0.76;
const COLLECT_INTERVAL: f32 = 2.6;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LavenderBud {
    pub id: u64,
    pub owner: u64,
    pub friendly: bool,
    pub pos: Vec3,
    pub source: Vec3,
    pub age: f32,
    pub life: f32,
    pub hp: f32,
    pub delay: f32,
    pub flight: f32,
    pub arc: f32,
    pub bloomed: bool,
}
impl LavenderBud {
    pub fn flying(&self) -> bool {
        self.age < self.delay + self.flight
    }
    pub fn flight_position(&self) -> Option<Vec3> {
        if self.age < self.delay || !self.flying() {
            return None;
        }
        let u = ((self.age - self.delay) / self.flight.max(0.001)).clamp(0., 1.);
        Some(
            self.source.lerp(self.pos + Vec3::Y * 0.15, u)
                + Vec3::Y * (4. * u * (1. - u) * self.arc),
        )
    }
    pub(super) fn valid(&self) -> bool {
        sane_pos(self.pos)
            && sane_pos(self.source)
            && [self.age, self.life, self.delay, self.flight, self.arc]
                .into_iter()
                .all(sane_time)
            && self.hp.is_finite()
            && (0. ..=BUD_HEALTH + 0.01).contains(&self.hp)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LavenderCollection {
    pub target: Recipient,
    pub life: f32,
}
impl LavenderCollection {
    pub(super) fn valid(&self) -> bool {
        sane_time(self.life)
    }
}

impl Game {
    fn lavender_arc(&self, source: Vec3, to: Vec3) -> Option<f32> {
        for lift in [0.60, 0.36, 0.10] {
            let end = to + Vec3::Y * 0.15;
            let mut a = source;
            let mut clear = true;
            for i in 1..=12 {
                let u = i as f32 / 12.;
                let b = source.lerp(end, u) + Vec3::Y * (4. * u * (1. - u) * lift);
                if !visible_segment(&self.world.obstacles, a, b, 0.09) {
                    clear = false;
                    break;
                }
                a = b;
            }
            if clear {
                return Some(lift);
            }
        }
        None
    }

    pub(super) fn lavender_locations(&self, origin: Vec3, heading: Vec3) -> Vec<Vec3> {
        let direction = flat(heading).normalize_or(Vec3::NEG_Z);
        let source = origin + Vec3::Y * 0.91;
        let mut places: Vec<Vec3> = Vec::with_capacity(3);
        // Prefer the aimed route. Find a nearby, safe alternate patch
        // rather than planting through a wall or silently dropping a bud.
        for distance in [1.35, 2.9, 4.6] {
            let mut choice = None;
            // A throw from the edge of a crate needs room to fall clear
            // of the lip. Test a longer arc when the normal ring is blocked.
            'arcs: for distance in [distance, distance + 0.52, distance - 0.62] {
                for turn in [0., 0.22, -0.22, 0.50, -0.50, 0.92, -0.92, 1.67, -1.67] {
                    let wish = origin + Quat::from_rotation_y(turn) * direction * distance;
                    let terrain = self.world.ground_position(wish, 0.12);
                    let pos = if (terrain.y - origin.y).abs() <= 0.27 {
                        terrain
                    } else {
                        self.surface(wish)
                    };
                    if self.world.can_stand_height(pos, 0.20, 0.66)
                        && places.iter().all(|p| dist(*p, pos) > 0.87)
                        && self.lavender_arc(source, pos).is_some()
                    {
                        choice = Some(pos);
                        break 'arcs;
                    }
                }
            }
            if let Some(pos) = choice {
                places.push(pos);
            }
        }
        places
    }

    pub(super) fn lavender_preview(&self) -> PowerPreview {
        let pos = self.player.pos;
        let mut p = PowerPreview::new(pos, 0., LIFE, "botoes", true);
        p.centers = self.lavender_locations(pos, self.forward());
        if p.centers.len() != 3 {
            return p.invalid("Sem espaço para os três botões.");
        }
        p
    }

    pub(super) fn cast_lavender(&mut self, actor: Target, centers: &[Vec3]) {
        if centers.len() != 3 {
            return;
        }
        let source = self.target_pos(actor) + Vec3::Y * 0.91;
        let owner = self.actor_id(actor);
        let friendly = self.target_friendly(actor);
        let mut buds = Vec::with_capacity(3);
        for (i, &pos) in centers.iter().enumerate() {
            let Some(arc) = self.lavender_arc(source, pos) else {
                return;
            };
            buds.push(LavenderBud {
                id: self.id(),
                owner,
                friendly,
                pos,
                source,
                age: 0.,
                life: LIFE,
                hp: BUD_HEALTH,
                delay: i as f32 * 0.085,
                flight: (source.distance(pos) / 10.).clamp(0.27, 0.54),
                arc,
                bloomed: false,
            });
        }
        self.orchard.buds.retain(|b| b.owner != owner);
        if self.orchard.buds.len() + 3 <= 3 * MAX_GROUPS {
            self.orchard.buds.extend(buds);
        }
    }

    pub(crate) fn orchard_bud_contact(
        &self,
        from: Vec3,
        dir: Vec3,
        limit: f32,
        radius: f32,
        friendly: bool,
    ) -> Option<(u64, f32)> {
        self.orchard
            .buds
            .iter()
            .filter(|b| {
                b.friendly != friendly && b.hp > 0. && b.life > 0. && !b.flying() && !b.bloomed
            })
            .filter_map(|b| {
                let range = body_distance(from, dir, b.pos, 0.19 + radius, 0.49, limit);
                range.is_finite().then_some((b.id, range))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub(crate) fn orchard_damage_bud(&mut self, id: u64, amount: f32, friendly: bool) -> bool {
        if !amount.is_finite() || amount <= 0. {
            return false;
        }
        let Some(i) = self.orchard.buds.iter().position(|b| {
            b.id == id && b.friendly != friendly && b.hp > 0. && !b.flying() && !b.bloomed
        }) else {
            return false;
        };
        let bud = &mut self.orchard.buds[i];
        bud.hp = (bud.hp - amount).max(0.);
        let pos = bud.pos;
        let dead = bud.hp <= 0.;
        if dead {
            self.orchard.buds.remove(i);
        }
        self.burst(pos + Vec3::Y * 0.3, if dead { 10 } else { 3 }, "#ceabdf");
        true
    }

    pub(crate) fn orchard_bud_area(
        &mut self,
        center: Vec3,
        radius: f32,
        amount: f32,
        friendly: bool,
    ) {
        let targets: Vec<_> = self
            .orchard
            .buds
            .iter()
            .filter(|b| {
                b.friendly != friendly
                    && !b.flying()
                    && !b.bloomed
                    && b.hp > 0.
                    && center.distance(b.pos + Vec3::Y * 0.25) <= radius
                    && visible_segment(&self.world.obstacles, center, b.pos + Vec3::Y * 0.25, 0.)
            })
            .map(|b| b.id)
            .collect();
        for id in targets {
            self.orchard_damage_bud(id, amount, friendly);
        }
    }

    pub(super) fn tick_lavender(&mut self, dt: f32) {
        for c in &mut self.orchard.collections {
            c.life = (c.life - dt).max(0.);
        }
        self.orchard.collections.retain(|c| c.life > 0.);
        let buds = std::mem::take(&mut self.orchard.buds);
        for mut b in buds {
            b.age += dt;
            b.life = (b.life - dt).max(0.);
            if b.life <= 0. || b.hp <= 0. {
                continue;
            }
            if b.flying() {
                self.orchard.buds.push(b);
                continue;
            }
            if b.age - dt < b.delay + b.flight {
                self.burst(b.pos + Vec3::Y * 0.11, 3, "#aacd8e");
            }
            // Bloom once when the uncollected bud reaches its maturity.
            if b.age >= BLOOM_AT {
                if !b.bloomed {
                    b.bloomed = true;
                    for t in self.team_targets(b.friendly) {
                        if self.target_alive(t)
                            && dist(b.pos, self.target_pos(t)) <= BLOOM_RADIUS
                            && (b.pos.y - self.target_pos(t).y).abs() < 1.2
                            && self.orchard_visible(b.pos + Vec3::Y * 0.30, t)
                        {
                            self.orchard_heal(b.owner, b.friendly, t, 13., "#d7baf9");
                        }
                    }
                    self.ring(b.pos + Vec3::Y * 0.06, BLOOM_RADIUS, "#c4e9a6");
                }
                self.orchard.buds.push(b);
                continue;
            }
            if b.age >= b.delay + b.flight + 0.16 {
                let patient = self
                    .team_targets(b.friendly)
                    .into_iter()
                    .filter(|&t| {
                        self.target_alive(t)
                            && dist(b.pos, self.target_pos(t)) <= PICKUP_RADIUS
                            && (b.pos.y - self.target_pos(t).y).abs() < 0.60
                            && self.orchard_visible(b.pos + Vec3::Y * 0.22, t)
                            && !self
                                .orchard
                                .collections
                                .iter()
                                .any(|c| c.target == self.orchard_key(t))
                            && {
                                let (hp, max) = self.target_health(t);
                                max - hp > 1.
                            }
                    })
                    .max_by(|&a, &b| {
                        self.aid_priority(a, true, 0.)
                            .total_cmp(&self.aid_priority(b, true, 0.))
                    });
                if let Some(t) = patient {
                    if self.orchard_heal(b.owner, b.friendly, t, 34., "#d7baf9") > 0. {
                        let target = self.orchard_key(t);
                        if self.orchard.collections.len() < MAX_GROUPS {
                            self.orchard.collections.push(LavenderCollection {
                                target,
                                life: COLLECT_INTERVAL,
                            });
                        }
                        self.world_sound(b.pos, "heal", 0.57);
                        self.burst(b.pos + Vec3::Y * 0.27, 8, "#e4c9fc");
                        continue;
                    }
                }
            }
            self.orchard.buds.push(b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchard::tests::{ally, arena};

    #[test]
    fn solo_can_collect_but_interval_reserves_next_bud_and_survivor_blooms() {
        let mut g = arena("lavanda");
        g.player.hp = 20.;
        let p = g.orchard_preview();
        assert_eq!(p.centers.len(), 3);
        g.orchard_cast(&p);
        g.tick_orchard(0.95);
        g.player.pos = p.centers[0];
        g.tick_orchard(0.1);
        assert_eq!(g.orchard.buds.len(), 2);
        assert!(g.player.hp > 20.);
        g.player.pos = p.centers[1];
        g.tick_orchard(0.1);
        assert_eq!(g.orchard.buds.len(), 2);
        // Destructible, faction-aware; the remaining bud opens in place.
        let first = g.orchard.buds[0].id;
        assert!(!g.orchard_damage_bud(first, 100., true));
        assert!(g.orchard_damage_bud(first, 100., false));
        assert_eq!(g.orchard.buds.len(), 1);
        let mate = ally(&mut g, "vitoria", p.centers[2] + Vec3::X);
        g.bot_mut(mate).hp = 20.;
        g.tick_orchard(3.3);
        assert!(g.orchard.buds[0].bloomed);
        assert!(g.bot(mate).hp > 20.);
    }
}
