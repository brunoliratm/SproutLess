//! Temporary, destructible cover and support devices. Their boxes form the
//! suffix of this match's obstacles, so every sweep, shot and path test sees
//! exactly the same geometry. A target stores an ID, never a shifting index.
use super::*;
use std::f32::consts::{FRAC_PI_2, PI};


mod brotos;
mod gate;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DefenseKind {
    Wall,
    Bloom,
    Scrap,
    Dew,
    Coil,
    Pot,
    Thorn,
    Pepper,
    Bamboo,
    Mint,
    Icebud,
}

impl DefenseKind {
    pub fn support(self) -> Option<Support> {
        match self {
            Self::Wall
            | Self::Pot
            | Self::Thorn
            | Self::Pepper
            | Self::Bamboo
            | Self::Mint
            | Self::Icebud => None,
            Self::Bloom => Some(Support::Bloom),
            Self::Scrap => Some(Support::Scrap),
            Self::Dew => Some(Support::Dew),
            Self::Coil => Some(Support::Coil),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Wall => "Portão de fibra",
            Self::Bloom => "Bromélia",
            Self::Scrap => "Torre",
            Self::Dew => "Flor de orvalho",
            Self::Coil => "Bobina",
            Self::Pot => "Vaso",
            Self::Thorn => "Espinheira",
            Self::Pepper => "Pimenta",
            Self::Bamboo => "Bambu",
            Self::Mint => "Hortelã",
            Self::Icebud => "Brotinho de gelo",
        }
    }
    pub fn life(self) -> f32 {
        match self {
            Self::Wall => 9.,
            Self::Pot => 0.,
            Self::Icebud => 8.,
            Self::Thorn | Self::Pepper | Self::Bamboo | Self::Mint => f32::INFINITY,
            kind => kind.support().unwrap().duration(),
        }
    }
    pub fn health(self) -> f32 {
        match self {
            Self::Wall => 240.,
            Self::Bloom => 140.,
            Self::Scrap => 155.,
            Self::Dew => 120.,
            Self::Coil => 130.,
            Self::Pot => 0.,
            Self::Thorn => 215.,
            Self::Pepper => 150.,
            Self::Bamboo | Self::Mint => 125.,
            Self::Icebud => 52.,
        }
    }
    pub fn color(self) -> &'static str {
        match self {
            Self::Wall => "#efc575",
            Self::Pot => "#7ef9ca",
            Self::Thorn => "#edfc5c",
            Self::Pepper => "#ff8b26",
            Self::Bamboo => "#c7ef76",
            Self::Mint => "#75eec1",
            Self::Icebud => "#8ce7ff",
            kind => kind.support().unwrap().color(),
        }
    }
    pub fn for_hero(id: &str) -> Option<Self> {
        match id {
            "coco" => Some(Self::Wall),
            _ => None,
        }
    }
}

// Deserialization resolves a species in the static roster, without
// borrowing any string from the incoming network buffer.
type BloomSpecies = Option<&'static str>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Defense {
    pub id: u64,
    pub kind: DefenseKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub friendly: bool,
    pub hp: f32,
    pub max_hp: f32,
    pub age: f32,
    #[serde(with = "crate::snapshot::defense_time")]
    pub time: f32,
    pub hit: f32,
    pub pulse_age: f32,
    #[serde(default)]
    pub gate_open: f32,
    next_pulse: f32,
    pub turret: Option<Turret>,
    pub potted: bool,
    #[serde(with = "crate::snapshot::bloom_hero")]
    bloom_hero: BloomSpecies,
    pub(crate) owner: u64,
}
impl Defense {
    /// F summons keep the caster's species for their entire lifetime,
    /// including after a bot dies or the player respawns.
    pub fn bloom_hero(&self) -> Option<&'static str> {
        if self.kind == DefenseKind::Bloom && !self.potted {
            self.bloom_hero
        } else {
            None
        }
    }
    pub fn bounds(&self) -> Obstacle {
        if self.kind == DefenseKind::Wall {
            return self.gate_bounds(self.gate_open);
        }
        let (w, d, h) = match self.kind {
            DefenseKind::Wall => unreachable!(),
            DefenseKind::Pot => (0.94, 0.94, 0.38),
            DefenseKind::Thorn => (0.94, 0.94, 1.44),
            DefenseKind::Icebud => (0.64, 0.64, 1.02),
            _ if self.potted => (0.94, 0.94, 1.78),
            _ => (0.98, 0.98, 1.50),
        };
        Obstacle {
            shape: 0,
            x: self.pos.x,
            z: self.pos.z,
            w,
            d,
            h: self.pos.y + h,
            base: self.pos.y,
        }
    }
    pub fn center(&self) -> Vec3 {
        if self.kind == DefenseKind::Wall {
            let b = self.bounds();
            return Vec3::new(b.x, self.pos.y + 1.08, b.z);
        }
        self.pos
            + Vec3::Y
                * if self.kind == DefenseKind::Pot {
                    0.25
                } else if self.kind == DefenseKind::Icebud {
                    0.66
                } else if self.potted {
                    1.08
                } else {
                    0.84
                }
    }
    fn nearest(&self, from: Vec3) -> Vec3 {
        let b = self.bounds();
        Vec3::new(
            from.x.clamp(b.x - b.w * 0.5, b.x + b.w * 0.5),
            from.y.clamp(b.base, b.h),
            from.z.clamp(b.z - b.d * 0.5, b.z + b.d * 0.5),
        )
    }
    fn contains(&self, p: Vec3, r: f32) -> bool {
        (p - self.nearest(p)).abs().max_element() < r
    }
    pub(crate) fn sight_endpoint(&self, from: Vec3) -> Vec3 {
        let delta = self.center() - from;
        let unit = delta.normalize_or_zero();
        let contact = wall_distance(&[self.bounds()], from, unit, delta.length(), 0.);
        from + unit * (contact - 0.05).max(0.)
    }
    pub(crate) fn new(kind: DefenseKind, pos: Vec3, yaw: f32, friendly: bool, owner: u64) -> Self {
        Self {
            id: 0,
            kind,
            pos,
            yaw,
            friendly,
            hp: kind.health(),
            max_hp: kind.health(),
            age: 0.,
            time: kind.life(),
            hit: 0.,
            gate_open: 0.,
            next_pulse: if kind == DefenseKind::Icebud {
                0.85
            } else {
                0.45
            },
            pulse_age: 5.,
            turret: None,
            potted: kind == DefenseKind::Pot,
            bloom_hero: None,
            owner,
        }
    }
}

impl Game {
    fn bloom_hero(&self, d: &Defense) -> Option<&'static str> {
        if d.kind != DefenseKind::Bloom || d.potted {
            return None;
        }
        let id = match self.source_actor(d.owner, d.friendly)? {
            Target::Player => self.hero.id.as_str(),
            actor => self.bot(actor).kind.as_str(),
        };
        match id {
            "abacaxi" => Some("abacaxi"),
            "pimenta" => Some("pimenta"),
            "milho" => Some("milho"),
            "coco" => Some("coco"),
            _ => None,
        }
    }
    pub(crate) fn defense(&self, id: u64) -> Option<&Defense> {
        self.defenses.iter().find(|d| d.id == id)
    }
    pub fn defense_focus(&self, id: u64) -> usize {
        self.enemies
            .iter()
            .chain(&self.allies)
            .filter(|z| {
                z.valid()
                    && z.awareness.has_visual
                    && z.awareness.contact == Some(Target::Defense(id))
                    && self.time >= z.awareness.react_at
            })
            .count()
    }
    /// Snap a row of trunks to the cross-axis of the approach. The same
    /// footprint is used by the forecast, collision system and renderer.
    pub(crate) fn placement(
        &self,
        kind: DefenseKind,
        origin: Vec3,
        aim: Vec3,
        friendly: bool,
        owner: u64,
    ) -> (Defense, bool) {
        let facing = flat(aim - origin).normalize_or_zero();
        let yaw = facing.x.atan2(facing.z);
        let yaw = if kind == DefenseKind::Wall {
            (yaw / FRAC_PI_2).round() * FRAC_PI_2
        } else if kind.support().is_some() {
            facing.x.atan2(-facing.z)
        } else {
            yaw + PI
        };
        let distance =
            dist(origin, aim).clamp(1.25, if kind == DefenseKind::Wall { 5.5 } else { 9. });
        let mut d = Defense::new(kind, flat(origin) + facing * distance, yaw, friendly, owner);
        d.bloom_hero = self.bloom_hero(&d);
        let start = d.pos;
        // Pull the object back towards the caster in tight spaces. Never
        // materialize in a doorway behind a wall, or on top of an actor.
        for i in 0..=32 {
            let length = distance - i as f32 * 0.25;
            if length < 1.05 {
                break;
            }
            d.pos = self
                .world
                .ground_position(flat(origin) + facing * length, 0.);
            if self.placement_issue(&d).is_none()
                && visible_segment(
                    &self.world.obstacles,
                    origin + Vec3::Y * 1.12,
                    d.center(),
                    0.05,
                )
            {
                return (d, true);
            }
        }
        d.pos = start;
        (d, false)
    }
    pub(crate) fn placement_issue(&self, d: &Defense) -> Option<&'static str> {
        let b = d.bounds();
        let ignore = self
            .defenses
            .iter()
            .position(|old| d.potted && old.id == d.id)
            .map(|i| self.world.obstacles.len() - self.defenses.len() + i);
        if self.world.bases.as_ref().is_some_and(|rooms| {
            rooms.iter().any(|room| {
                (b.x - room.x).abs() < (room.w + b.w) * 0.5 + 2.8
                    && (b.z - room.z).abs() < (room.d + b.d) * 0.5 + 2.8
            })
        }) {
            return Some("Mantenha as saídas da base livres.");
        }
        if !self.world.walkable.is_empty() {
            for x in [-0.48, 0.48] {
                for z in [-0.48, 0.48] {
                    let corner = d.pos + Vec3::new(x * b.w, 0., z * b.d);
                    if (self.world.terrain_height(corner, 0.) - d.pos.y).abs() > 0.01 {
                        return Some("Escolha uma superfície plana.");
                    }
                }
            }
        }
        // The center is the sight target for both squads. A device built
        // over it would lock out even a fighter on the unobstructed side.
        if self.mode == "dominio" && self.mission.zones.iter().any(|z| d.contains(z.pos, 0.12)) {
            return Some("Mantenha o centro da zona livre.");
        }
        // Reserve the full gate footprint while the moving panel is folded.
        // The passage must not be permanently jammed by another deployment.
        let blocks = |o: &Obstacle| {
            o.base < b.h + 0.05
                && (b.base == 0. || o.h > b.base + 0.001)
                && (o.x - b.x).abs() < (o.w + b.w) * 0.5 + 0.035
                && (o.z - b.z).abs() < (o.d + b.d) * 0.5 + 0.035
        };
        if self.defenses.iter().any(|gate| {
            gate.kind == DefenseKind::Wall && gate.gate_open > 0. && blocks(&gate.gate_bounds(0.))
        }) || b.x.abs() + b.w * 0.5 > self.world.half[0] - 0.05
            || b.z.abs() + b.d * 0.5 > self.world.half[1] - 0.05
            || self
                .world
                .obstacles
                .iter()
                .enumerate()
                .any(|(i, o)| Some(i) != ignore && blocks(o))
        {
            return Some("Outra estrutura ocupa este espaço.");
        }
        // Planting changes only the height of an existing pot. The extra
        // clearance for new structures would reject a player touching its rim.
        let player_overlap = if d.potted {
            body_overlaps(&b, self.player.pos, PLAYER_RADIUS, 1.8)
        } else {
            d.contains(self.player.pos.with_y(d.pos.y), 0.43)
        };
        if player_overlap {
            return Some("Saia de cima do vaso.");
        }
        for z in self
            .enemies
            .iter()
            .chain(&self.allies)
            .filter(|z| z.hp > 0.)
        {
            let occupied = if d.potted {
                body_overlaps(&b, z.pos, z.d.radius, z.d.height)
            } else {
                d.contains(z.pos.with_y(d.pos.y), z.d.radius + 0.08)
            };
            if occupied {
                return Some("Um zumbi está sobre o vaso.");
            }
            if z.motion
                .jump
                .as_ref()
                .is_some_and(|jump| !jump.remaining_clear(&[b], z))
                || z.leap.as_ref().is_some_and(|l| {
                    let start = ((l.elapsed - 0.32) / 1.12).clamp(0., 1.);
                    (0..=18).any(|i| {
                        let k = start + (1. - start) * i as f32 / 18.;
                        body_overlaps(&b, l.at(k), z.d.radius, z.d.height)
                    })
                })
            {
                return Some("Espere o zumbi terminar o salto.");
            }
        }
        if self.mode == "defesa" && d.contains(self.core.pos, 0.86)
            || self.mode == "escolta"
                && !self
                    .mission
                    .cart
                    .clear_of_route(&b, escort::ROUTE_CLEARANCE, true)
            || self.pickups.iter().any(|p| d.contains(p.pos, 0.4))
        {
            return Some("Há um obstáculo no vaso.");
        }
        None
    }
    pub(crate) fn refresh_routes(&mut self) {
        self.nav
            .set_dynamic_count(self.defenses.len() + usize::from(self.mode == "escolta"));
        for z in self.allies.iter_mut().chain(self.enemies.iter_mut()) {
            z.repath = 0.;
            z.via = None;
        }
    }
    pub(crate) fn deploy(&mut self, mut d: Defense) {
        d.bloom_hero = self.bloom_hero(&d);
        // A character can have a Q and an F in play at the same time.
        if let Some(old) = self.defenses.iter_mut().find(|a| {
            d.kind != DefenseKind::Icebud
                && a.kind != DefenseKind::Icebud
                && !a.potted
                && a.owner == d.owner
                && a.kind.support().is_some() == d.kind.support().is_some()
        }) {
            old.time = 0.;
            self.remove_spent_defenses();
        }
        d.id = self.id();
        if matches!(d.kind, DefenseKind::Bloom | DefenseKind::Scrap) {
            d.turret = Some(Turret::plant(d.id, d.pos, d.time, d.yaw));
        }
        self.world.obstacles.push(d.bounds());
        self.burst(d.pos + Vec3::Y * 0.25, 20, d.kind.color());
        self.noise(
            d.pos,
            if d.kind == DefenseKind::Wall {
                8.
            } else {
                12.
            },
            d.friendly,
        );
        self.noises.back_mut().unwrap().defense = Some(d.id);
        self.defense_sound(
            &d,
            match d.kind {
                DefenseKind::Wall => "timber",
                DefenseKind::Scrap | DefenseKind::Coil => "assemble",
                _ => "plant",
            },
            0.8,
        );
        self.defenses.push(d);
        self.refresh_routes();
    }
    pub(crate) fn defense_sound(&mut self, d: &Defense, name: &str, volume: f32) {
        self.emit(
            "sound",
            Event {
                id: d.id,
                pos: d.center(),
                name: name.into(),
                source: "world".into(),
                style: "fort".into(),
                volume,
                ..Default::default()
            },
        );
    }
    pub(crate) fn update_defenses(&mut self, dt: f32) {
        let mut routes_changed = false;
        for i in 0..self.defenses.len() {
            if self.result_left > 0. {
                break;
            }
            let d = &mut self.defenses[i];
            d.age += dt;
            d.time = (d.time - dt).max(0.);
            d.hit = (d.hit - dt * 6.5).max(0.);
            d.pulse_age += dt;
            if d.kind == DefenseKind::Wall && d.time > 0. && d.hp > 0. {
                routes_changed |= self.update_gate(i, dt);
                continue;
            }
            if matches!(
                d.kind,
                DefenseKind::Thorn
                    | DefenseKind::Dew
                    | DefenseKind::Coil
                    | DefenseKind::Pepper
                    | DefenseKind::Bamboo
                    | DefenseKind::Mint
                    | DefenseKind::Icebud
            ) && d.age >= d.next_pulse
                && d.time > 0.1
                && d.hp > 0.
            {
                let device = d.clone();
                let active = match device.kind {
                    DefenseKind::Thorn => self.thorn_pulse(&device),
                    DefenseKind::Pepper => self.pepper_pulse(&device),
                    DefenseKind::Bamboo => self.bamboo_pulse(&device),
                    DefenseKind::Mint => self.mint_pulse(&device),
                    DefenseKind::Icebud => self.icebud_pulse(&device),
                    _ => self.pulse_support(&device),
                };
                // A failed search schedules another check. Only an actual
                // action may rewind the visual pulse clock.
                let d = &mut self.defenses[i];
                if active {
                    d.pulse_age = 0.;
                }
                d.next_pulse = d.age
                    + match (active, d.kind) {
                        (false, DefenseKind::Thorn) => 0.20,
                        (false, _) => 0.24,
                        (true, DefenseKind::Thorn) => 1.70,
                        (true, DefenseKind::Dew) => 1.25,
                        (true, DefenseKind::Pepper) => 1.45,
                        (true, DefenseKind::Bamboo) => 2.65,
                        (true, DefenseKind::Mint) => 1.65,
                        (true, DefenseKind::Icebud) => 1.65,
                        (true, _) => 1.35,
                    };
                continue;
            }
        }
        if routes_changed {
            self.refresh_routes();
        }
        self.remove_spent_defenses();
    }
    pub(crate) fn damage_defense(&mut self, id: u64, amount: f32) {
        if self.result_left > 0. {
            return;
        }
        if let Some(d) = self.defenses.iter_mut().find(|d| d.id == id && d.hp > 0.) {
            d.hp = (d.hp - amount.max(0.)).max(0.);
            let sound = d.hit < 0.5;
            d.hit = 1.;
            if sound {
                let d = d.clone();
                self.defense_sound(&d, "timber", 0.36);
            }
        }
    }
    /// Called only on an actual first obstacle contact (not the end of a ray).
    pub(crate) fn hit_cover(
        &mut self,
        point: Vec3,
        extra: f32,
        amount: f32,
        shooter_friendly: bool,
    ) -> bool {
        let Some(d) = self
            .defenses
            .iter()
            .find(|d| shooter_friendly != d.friendly && d.contains(point, extra + 0.005))
        else {
            return false;
        };
        self.damage_defense(d.id, amount);
        true
    }
    pub(crate) fn remove_spent_defenses(&mut self) {
        for i in (0..self.defenses.len()).rev() {
            if self.defenses[i].kind == DefenseKind::Pot
                || (self.defenses[i].time > 0. && self.defenses[i].hp > 0.)
            {
                continue;
            }
            if self.defenses[i].potted {
                self.empty_pot(i);
                continue;
            }
            let base = self.world.obstacles.len() - self.defenses.len();
            self.world.obstacles.remove(base + i);
            let d = self.defenses.remove(i);
            self.refresh_routes();
            self.lose_contact(Target::Defense(d.id));
            self.burst(d.center(), 18, d.kind.color());
            self.defense_sound(
                &d,
                if matches!(d.kind, DefenseKind::Coil | DefenseKind::Scrap) {
                    "assemble"
                } else {
                    "timber"
                },
                0.82,
            );
        }
    }
    // A muzzle or pulse can start inside its own collider. Other devices
    // still stop it, even when deployed by the same side.
    pub fn clear_from_defense(&self, id: u64, from: Vec3, to: Vec3, r: f32) -> bool {
        let Some(i) = self.defenses.iter().position(|d| d.id == id) else {
            return false;
        };
        let boxes = &self.world.obstacles;
        let (left, right) = boxes.split_at(boxes.len() - self.defenses.len() + i);
        visible_segment(left, from, to, r) && visible_segment(&right[1..], from, to, r)
    }
    /// The sight test ends just outside the box instead of trying to see
    /// through the target itself. Other cover still occludes the target.
    pub fn defense_clear(&self, from: Vec3, id: u64) -> bool {
        let Some(d) = self.defense(id) else {
            return false;
        };
        visible_segment(&self.world.obstacles, from, d.sight_endpoint(from), 0.)
    }
    pub(crate) fn clear_between_defenses(&self, source: &Defense, target: &Defense) -> bool {
        let from = source.center();
        self.clear_from_defense(source.id, from, target.sight_endpoint(from), 0.015)
    }
    pub(crate) fn attack_gap(&self, from: Vec3, t: Target) -> f32 {
        if let Target::Defense(id) = t {
            return self
                .defense(id)
                .map_or(f32::INFINITY, |d| dist(from, d.nearest(from)) + 0.12);
        }
        dist(from, self.target_pos(t))
    }
}

impl Game {
    pub(crate) fn approach_defense(&self, z: &Enemy, t: Target) -> Vec3 {
        let Target::Defense(id) = t else { return z.pos };
        let Some(d) = self.defense(id) else {
            return z.pos;
        };
        let near = d.nearest(z.pos);
        flat(near) + flat(z.pos - near).normalize_or_zero() * (z.d.radius + 0.16)
    }
    pub(crate) fn blast_cover(&mut self, from: Vec3, r: f32, damage: f32, friendly: bool) {
        self.orchard_bud_area(from, r, damage, friendly);
        self.artifact_area(from, r, damage, friendly);
        for i in 0..self.defenses.len() {
            let d = &self.defenses[i];
            if d.friendly == friendly {
                continue;
            }
            let gap = from.distance(d.nearest(from));
            if gap <= r && self.defense_clear(from, d.id) {
                self.damage_defense(d.id, damage * ballistics::blast_scale(gap, r));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lane(hero: &str) -> Game {
        let mut g = Game::new(
            Config {
                mode: "infinito".into(),
                plant: hero.into(),
                ..Config::default()
            },
            229,
        );
        g.enemies.clear();
        g.pickups.clear();
        g.events.clear();
        g.world.obstacles.clear();
        g.nav = Navigation::default();
        g.mission.spawn_in = 900.;
        g.player.pos = Vec3::Z * 3.;
        g.player.yaw = 0.;
        g.player.pitch = -0.43;
        g
    }
    fn advance(g: &mut Game, steps: usize) {
        for _ in 0..steps {
            g.step(1. / 60., &Input::default())
        }
    }
    #[test]
    fn f_sentinels_retain_their_species_for_player_and_both_npc_teams() {
        for hero in ["abacaxi", "pimenta", "milho", "coco"] {
            let mut g = lane(hero);
            let preview = g.support_preview().deployment.unwrap();
            assert_eq!(preview.bloom_hero(), Some(hero));
            g.use_support();
            let d = g.support_device().unwrap();
            assert_eq!(d.bloom_hero(), Some(hero));
            assert_eq!(d.hp, 140.);
            assert_eq!(
                (d.bounds().w, d.bounds().d, d.bounds().h - d.pos.y),
                (0.98, 0.98, 1.50)
            );
            assert!(!d.potted);

            for friendly in [true, false] {
                let id = g.id();
                let pos = Vec3::X * if friendly { 7. } else { -7. };
                let bot = Enemy {
                    id,
                    kind: hero.into(),
                    pos,
                    ally: friendly,
                    ..Default::default()
                };
                if friendly {
                    g.allies.push(bot);
                } else {
                    g.enemies.push(bot);
                }
                let (d, _) = g.placement(DefenseKind::Bloom, pos, pos + Vec3::Z * 2., friendly, id);
                assert_eq!(d.bloom_hero(), Some(hero));
                g.deploy(d);
                // Identity is captured on deployment; the owner can disappear.
                let bots = if friendly {
                    &mut g.allies
                } else {
                    &mut g.enemies
                };
                bots.retain(|z| z.id != id);
                let d = g.defenses.last().unwrap();
                assert_eq!(d.bloom_hero(), Some(hero));
                assert_eq!(d.friendly, friendly);
            }

            let mut potted = preview.clone();
            potted.potted = true;
            assert_eq!(potted.bloom_hero(), None);
            let scrap = Defense::new(DefenseKind::Scrap, Vec3::ZERO, 0., true, 0);
            assert_eq!(scrap.bloom_hero(), None);
        }
    }
    #[test]
    fn icebuds_grow_then_chill_and_can_be_destroyed_individually() {
        let mut g = lane("lirio");
        g.player.yaw = -0.65;
        let preview = g.power_preview();
        assert!(preview.valid);
        assert_eq!(preview.centers.len(), 1);
        g.use_power();
        assert_eq!(g.defenses.len(), 1);
        assert_eq!(g.defenses[0].kind, DefenseKind::Icebud);
        assert_eq!(g.defenses[0].pos, preview.center);
        assert_eq!((g.defenses[0].hp, g.defenses[0].time), (52., 8.));
        let first = g.defenses[0].pos;
        let i = g.add_enemy("marujo", first + Vec3::NEG_Z * 1.1);
        let hp = g.enemies[i].hp;
        g.update_defenses(0.8);
        assert_eq!(g.enemies[i].hp, hp);
        g.update_defenses(0.1);
        assert!(g.enemies[i].hp < hp && g.enemies[i].slow > 0.);

        g.player.yaw = 0.65;
        let preview = g.power_preview();
        assert!(preview.valid, "{}", preview.reason);
        assert_eq!(preview.centers.len(), 2);
        let remaining = g.defenses[0].time;
        g.repeat_power();
        assert_eq!(g.defenses.len(), 2);
        assert_eq!(g.defenses[1].kind, DefenseKind::Icebud);
        assert_eq!(g.defenses[1].pos, preview.center);
        assert_eq!((g.defenses[1].hp, g.defenses[1].time), (52., remaining));
        assert!(g.garden_link(&g.artifacts.gardens[0]).is_some());

        // Once joined, the pots do not deal independently pulsing damage.
        let after = g.enemies[i].hp;
        g.update_defenses(0.9);
        assert_eq!(g.enemies[i].hp, after);
        g.damage_defense(g.defenses[0].id, 60.);
        g.remove_spent_defenses();
        assert_eq!(g.defenses.len(), 1);
        assert_eq!(g.world.obstacles.len(), 1);
        assert!(g.garden_link(&g.artifacts.gardens[0]).is_none());
        g.enemies[i].pos = Vec3::NEG_Z * 12.;
        g.update_defenses(1.);
        assert_eq!(g.enemies[i].hp, after);
        g.enemies[i].pos = g.defenses[0].pos + Vec3::NEG_Z * 1.2;
        g.update_defenses(0.3);
        assert!(g.enemies[i].hp < after);
        g.update_defenses(6.);
        assert!(g.defenses.is_empty() && g.world.obstacles.is_empty());
    }

    #[test]
    fn raised_buds_stand_on_the_deck_and_cannot_attack_through_a_wall() {
        let mut g = lane("lirio");
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.,
            w: 10.,
            d: 10.,
            h: 2.5,
            base: 0.,
            shape: 0,
        });
        g.world.walkable.push(0);
        g.player.pos.y = 2.5;
        g.player.yaw = -0.65;
        assert!(g.power_preview().valid);
        g.use_power();
        g.player.yaw = 0.65;
        assert!(g.power_preview().valid);
        g.repeat_power();
        assert_eq!(g.defenses.len(), 2);
        for d in &g.defenses {
            assert_eq!(d.pos.y, 2.5);
            assert_eq!(d.bounds().base, 2.5);
            assert!((d.bounds().h - 3.52).abs() < 0.001);
        }
        assert!(g.garden_link(&g.artifacts.gardens[0]).is_some());
        g.damage_defense(g.defenses[1].id, 100.);
        g.remove_spent_defenses();
        let origin = g.defenses[0].pos;
        let i = g.add_enemy("marujo", origin + Vec3::NEG_Z * 1.2);
        g.enemies[i].pos.y = 2.5;
        let hp = g.enemies[i].hp;
        g.world.obstacles.insert(
            1,
            Obstacle {
                x: origin.x,
                z: origin.z - 0.6,
                w: 3.,
                d: 0.1,
                h: 5.,
                base: 2.5,
                shape: 0,
            },
        );
        g.update_defenses(1.2);
        assert_eq!(g.enemies[i].hp, hp);
        g.world.obstacles.remove(1);
        g.update_defenses(0.3);
        assert!(g.enemies[i].hp < hp);
    }

    #[test]
    fn a_device_can_guard_a_capture_point_without_sealing_its_center() {
        for kind in [DefenseKind::Wall, DefenseKind::Bloom] {
            for direction in [Vec3::Z, Vec3::X] {
                let mut g = lane("coco");
                g.mode = "dominio".into();
                g.mission.zones = vec![Zone::default()];
                g.player.pos = direction * 3.;
                let (d, valid) = g.placement(kind, g.player.pos, Vec3::ZERO, true, 0);
                assert!(valid);
                g.deploy(d);
                assert!(g.at_zone(-g.player.pos, 1.8, Vec3::ZERO));
                assert!(!g.at_zone(g.player.pos, 1.8, Vec3::ZERO));
            }
        }
    }

    #[test]
    fn preview_and_real_footprint_match_on_both_axes() {
        for (yaw, horizontal) in [
            (0., true),
            (PI, true),
            (FRAC_PI_2, false),
            (-FRAC_PI_2, false),
        ] {
            let mut g = lane("coco");
            g.player.yaw = yaw;
            let p = g.power_preview();
            assert!(p.valid);
            assert_eq!(g.world.obstacles.len(), 0);
            g.use_power();
            assert_eq!(g.defenses.len(), 1);
            let d = &g.defenses[0];
            assert_eq!(d.pos, p.center);
            assert_eq!(d.time, p.seconds);
            assert_eq!(g.world.obstacles.len(), 1);
            assert_eq!(d.bounds().w > d.bounds().d, horizontal);
            assert_eq!(p.paths.len(), 6);
            assert_eq!(d.max_hp, 240.);
            assert!(g.player.power_cd > 0.);
        }
    }
    #[test]
    fn placement_does_not_trap_player_clip_roof_or_charge_for_failure() {
        let mut g = lane("coco");
        g.world.obstacles.push(Obstacle {
            shape: 0,
            x: 0.,
            z: -2.,
            w: 14.,
            d: 8.6,
            h: 3.,
            base: 1.18,
        });
        g.player.spawn_protection = 0.9;
        let preview = g.power_preview();
        assert!(!preview.valid, "{preview:?}");
        g.use_power();
        assert_eq!(g.player.spawn_protection, 0.9);
        assert_eq!(g.player.power_cd, 0.);
        assert!(g.defenses.is_empty());
        assert!(!g.events.iter().any(|e| e.kind == "cast"));
    }
    #[test]
    fn wall_changes_path_shots_and_visibility_then_opens_when_destroyed() {
        let mut g = lane("coco");
        let start = g.player.pos;
        let end = -Vec3::Z * 4.;
        let route = |g: &mut Game| g.nav.route_height(&g.world.obstacles, start, end, 0.5, 1.9);
        assert_eq!(route(&mut g).len(), 1);
        g.use_power();
        let id = g.defenses[0].id;
        let zi = g.add_enemy("marujo", end);
        g.enemies[zi].angle = 0.;
        assert!(route(&mut g).len() > 1);
        assert!(!g.sees(&g.enemies[zi], Target::Player, 15.));
        assert!(g.sees(&g.enemies[zi], Target::Defense(id), 15.));
        let mut at = start;
        g.world.move_body(&mut at, end - start, 0.38, 0.);
        assert!(at.z > g.defenses[0].pos.z + 0.65);
        let (stop, enemy) = g.projectile_contact(start + Vec3::Y, Vec3::NEG_Z, 10., 0.2);
        assert!(stop < 4. && enemy.is_none());
        assert!(!g.hit_cover(g.defenses[0].pos, 0., 100., true));
        assert_eq!(g.defenses[0].hp, 240.);
        g.damage_defense(id, 245.);
        g.remove_spent_defenses();
        assert!(g.defenses.is_empty() && g.world.obstacles.is_empty());
        assert_eq!(route(&mut g).len(), 1);
        assert!(g.sees(&g.enemies[zi], Target::Player, 15.));
        assert_eq!(
            g.projectile_contact(start + Vec3::Y, Vec3::NEG_Z, 10., 0.2)
                .1,
            Some(zi)
        );
    }
    #[test]
    fn ranged_enemy_and_melee_both_damage_cover_without_hitting_caster() {
        for kind in ["arqueiro", "marujo"] {
            let mut g = lane("coco");
            g.use_power();
            let initial = g.player.hp;
            let pos = g.defenses[0].pos - Vec3::Z * if kind == "arqueiro" { 7. } else { 2.25 };
            let i = g.add_enemy(kind, pos);
            g.enemies[i].angle = 0.;
            g.enemies[i].ability = 30.;
            advance(&mut g, 170);
            assert_eq!(g.player.hp, initial, "{kind}");
            assert!(g.defenses[0].hp < 240., "{kind}");
            assert_eq!(g.defense_focus(g.defenses[0].id), 1);
        }
    }
    #[test]
    fn garden_dew_pulses_only_for_missing_health() {
        let mut g = lane("hortela");
        g.mode = "defesa".into();
        let pos = g.core.pos + Vec3::X * 2.;
        g.deploy(Defense::new(DefenseKind::Dew, pos, 0., true, 0));
        g.update_defenses(0.5);
        assert!(g.defenses[0].pulse_age > 1.4);
        g.core.hp -= 4.;
        g.update_defenses(1.3);
        assert_eq!(g.core.hp, g.core.hp_max);
        assert_eq!(g.defenses[0].pulse_age, 0.);
        g.update_defenses(1.6);
        assert!(g.defenses[0].pulse_age > 1.4);
    }
    #[test]
    fn garden_upgrade_extends_real_support_and_forecast() {
        for id in ["abacaxi", "hortela", "bambu", "maracuja", "cebola"] {
            let mut g = lane(id);
            g.player.turret_life += 4.;
            g.player.charge = 100.;
            let i = g.add_enemy("marujo", -Vec3::Z * 3.);
            let seconds = support(id).duration() + 4.;
            let preview = g.support_preview();
            assert!(preview.valid, "{id}");
            assert_eq!(preview.seconds, seconds, "{id}");
            g.use_support();
            assert_eq!(g.player.charge, 0.);
            match support(id) {
                Support::Gale => assert_eq!(g.player.team_boost, seconds),
                Support::Roots => assert_eq!(g.player.shield_time, seconds),
                Support::Pollen => assert_eq!(g.enemies[i].marked, seconds),
                _ => assert_eq!(g.defenses[0].time, seconds),
            }
        }
    }
    #[test]
    fn destroyed_cover_cancels_an_existing_attack_lock() {
        let mut g = lane("coco");
        let i = g.add_enemy("bruto", Vec3::new(0., 0., -7.5));
        g.deploy(Defense::new(DefenseKind::Wall, Vec3::ZERO, 0., true, 0));
        let id = g.defenses[0].id;
        let z = &mut g.enemies[i];
        z.target = Some(Target::Defense(id));
        z.shot_target = z.target;
        z.awareness.contact = z.target;
        z.wind = 0.13;
        g.damage_defense(id, 999.);
        g.remove_spent_defenses();
        assert_eq!(g.enemies[i].wind, 0.);
        assert!(g.enemies[i].target.is_none() && g.enemies[i].shot_target.is_none());
        assert!(g.enemies[i].awareness.contact.is_none());
        assert!(!g.target_alive(Target::Defense(id)));
    }

    #[test]
    fn replacing_or_removing_a_defense_preserves_other_casts() {
        let mut g = lane("abacaxi");
        g.deploy(Defense::new(DefenseKind::Wall, Vec3::ZERO, 0., true, 101));
        g.deploy(Defense::new(DefenseKind::Bloom, Vec3::Z * 6., 0., true, 102));
        let id = g.defenses[1].id;
        g.deploy(Defense::new(DefenseKind::Wall, Vec3::X * 8., 0., true, 101));
        assert!(g.target_alive(Target::Defense(id)));
        assert_eq!(g.defenses.len(), 2);
        for (d, b) in g.defenses.iter().zip(&g.world.obstacles) {
            assert_eq!(d.pos.x, b.x);
            assert_eq!(d.pos.z, b.z);
        }
    }
}
