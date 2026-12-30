//! A LAN client displays the host's authoritative simulation in its own
//! perspective. Static content and pathfinding caches stay local.
use super::*;
use flate2::{write::ZlibEncoder, Compression, Decompress, FlushDecompress, Status};
use serde_json::Value;
use std::{collections::BTreeSet, io::Write};

// Version 5 drops the auxiliary meter and temporary combat summons.
const VERSION: u32 = 5;
const FRAME_LIMIT: usize = 1024 * 1024;
const MAX_EVENTS: usize = 4096;

#[derive(Serialize, Deserialize)]
struct Snapshot {
    version: u32,
    map: String,
    mode: String,
    hero: String,
    undead: bool,
    difficulty: usize,
    partner: Option<u64>,
    humans: [Option<u64>; 3],
    party_bots: bool,
    uid: u64,
    time: f32,
    score: u32,
    player: Player,
    core: Core,
    enemies: Vec<Enemy>,
    allies: Vec<Enemy>,
    bullets: Vec<Bullet>,
    orchard: orchard::Orchard,
    vanguard: vanguard::Vanguard,
    artifacts: artifacts::Artifacts,
    fields: Vec<Field>,
    pickups: Vec<Pickup>,
    defenses: Vec<Defense>,
    mission: Mission,
    events: Vec<Event>,
    perks: Vec<String>,
    choices: Option<Vec<String>>,
    over: Option<Outcome>,
    result_left: f32,
    stats: Stats,
    scores: BTreeMap<u64, MatchStats>,
}

// Reject excessive collections, strings and numeric magnitudes before casting
// JSON numbers to f32 and before any values reach the rendering math.
fn bounded(value: &Value) -> bool {
    match value {
        Value::String(s) => s.len() <= 1024,
        Value::Number(n) => n.as_f64().is_some_and(|v| v.abs() <= 100_000_000.),
        Value::Array(v) => v.len() <= MAX_EVENTS && v.iter().all(bounded),
        Value::Object(m) => {
            m.len() <= MAX_EVENTS && m.iter().all(|(k, v)| k.len() <= 128 && bounded(v))
        }
        _ => true,
    }
}

fn encode(snapshot: &Snapshot) -> Result<Vec<u8>, String> {
    let json = serde_json::to_vec(snapshot).map_err(|e| e.to_string())?;
    if json.len() > FRAME_LIMIT {
        return Err("Estado LAN excede o limite".into());
    }
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&json).map_err(|e| e.to_string())?;
    let bytes = encoder.finish().map_err(|e| e.to_string())?;
    if bytes.len() > FRAME_LIMIT {
        return Err("Quadro LAN excede o limite".into());
    }
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Result<Snapshot, String> {
    if bytes.len() > FRAME_LIMIT {
        return Err("Quadro LAN excede o limite".into());
    }
    let mut decoder = Decompress::new(true);
    let mut json = Vec::with_capacity(FRAME_LIMIT + 1);
    let status = decoder
        .decompress_vec(bytes, &mut json, FlushDecompress::Finish)
        .map_err(|e| e.to_string())?;
    if status != Status::StreamEnd
        || decoder.total_in() != bytes.len() as u64
        || json.len() > FRAME_LIMIT
    {
        return Err("Quadro LAN inválido ou excede o limite".into());
    }
    let value = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
    if !bounded(&value) {
        return Err("Estado LAN excede os limites de conteúdo".into());
    }
    serde_json::from_value(value).map_err(|e| e.to_string())
}

// Permanent garden plants have no expiry. JSON null encodes this explicit
// sentinel, while all temporary devices keep a numeric clock.
pub(crate) mod defense_time {
    use serde::{ser::Error, Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(time: &f32, serializer: S) -> Result<S::Ok, S::Error> {
        if *time == f32::INFINITY {
            Option::<f32>::None.serialize(serializer)
        } else if time.is_finite() {
            Some(*time).serialize(serializer)
        } else {
            Err(S::Error::custom("Tempo de defesa inválido"))
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
        Ok(Option::<f32>::deserialize(deserializer)?.unwrap_or(f32::INFINITY))
    }
}

fn local_pos(p: Vec3) -> bool {
    p.is_finite() && p.abs().max_element() <= 1000.
}

fn valid_hp(hp: f32, max: f32) -> bool {
    (0. ..=100_000.).contains(&max) && (0. ..=max).contains(&hp)
}

fn valid_metric(n: f32) -> bool {
    (0. ..=10_000_000.).contains(&n)
}

impl Snapshot {
    fn capture(g: &Game) -> Self {
        Self {
            version: VERSION,
            map: g.config.map.clone(),
            mode: g.mode.clone(),
            hero: g.hero.id.clone(),
            undead: g.undead,
            difficulty: g.config.difficulty,
            partner: g.partner_id(),
            humans: g.guest_ids,
            party_bots: g.party_bots,
            uid: g.uid,
            time: g.time,
            score: g.score,
            player: g.player.clone(),
            core: g.core.clone(),
            enemies: g.enemies.clone(),
            allies: g.allies.clone(),
            bullets: g.bullets.clone(),
            orchard: g.orchard.clone(),
            vanguard: g.vanguard.clone(),
            artifacts: g.artifacts.clone(),
            fields: g.fields.clone(),
            pickups: g.pickups.clone(),
            defenses: g.defenses.clone(),
            mission: g.mission.clone(),
            events: g.events.clone(),
            perks: g.perks.clone(),
            choices: g
                .choices
                .as_ref()
                .map(|items| items.iter().map(|perk| perk.id.clone()).collect()),
            over: g.over.clone(),
            result_left: g.result_left,
            stats: g.stats.clone(),
            scores: g.scoreboard.scores().clone(),
        }
    }

    fn restore_actors(&mut self, g: &Game) -> Result<(), String> {
        let db = data();
        let allies = self.allies.len();
        let enemies = self.enemies.len();
        let valid_target = |t: &Target| match t {
            Target::Ally(i) => *i < allies,
            Target::Enemy(i) => *i < enemies,
            _ => true,
        };
        for (friendly, actors) in [(true, &mut self.allies), (false, &mut self.enemies)] {
            for z in actors {
                if z.ally != friendly
                    || (z.scope.is_some()
                        && (z.kind != "mergulhador" || !self.humans.contains(&Some(z.id))))
                    || (z.skin != Skin::Original
                        && (!self.humans.contains(&Some(z.id))
                            || z.skin != z.skin.for_hero(&z.kind)))
                    || z.d.id != z.kind
                    || z.scale <= 0.
                    || z.scale > 5.
                    || z.d.height <= 0.
                    || z.d.height > 15.
                    || z.d.radius <= 0.
                    || z.d.radius > 5.
                    || z.hp_max <= 0.
                    || !valid_hp(z.hp, z.hp_max)
                    || !(0. ..=1.).contains(&z.glide)
                    || !(0. ..=3.).contains(&z.ice_guard)
                    || !z.gauge.valid() || !z.tide.sound()
                    || !z.stance.valid(&z.kind)
                    || !z.conditions.valid(self.time)
                    || !local_pos(z.pos)
                    || z.velocity.abs().max_element() > 200.
                    || !(-10_000. ..=10_000.).contains(&z.angle)
                {
                    return Err("Ator LAN inválido".into());
                }
                z.hero = if g.teams || friendly {
                    if z.bot_plant != (friendly != g.undead) {
                        return Err("Equipe LAN inválida".into());
                    }
                    let roster = if z.bot_plant {
                        &db.plants
                    } else {
                        &db.fighters
                    };
                    Some(
                        roster
                            .iter()
                            .find(|h| h.id == z.kind)
                            .ok_or("Herói LAN desconhecido")?,
                    )
                } else {
                    if !db.zombies.iter().any(|zombie| zombie.id == z.kind) {
                        return Err("Adversário LAN desconhecido".into());
                    }
                    None
                };
                // Horde removals and a change of perspective can leave AI
                // references behind. Only existing indices reach the client.
                z.target = z.target.filter(valid_target);
                z.shot_target = z.shot_target.filter(valid_target);
                z.awareness.contact = z.awareness.contact.filter(valid_target);
            }
        }
        Ok(())
    }

    fn validate(&self, g: &Game) -> Result<(), String> {
        if self.version != VERSION
            || self.map != g.config.map
            || self.mode != g.mode
            || self.hero != g.hero.id
            || self.undead != g.undead
            || self.difficulty != g.config.difficulty
            || self.partner != g.partner_id()
        {
            return Err("Partida LAN incompatível".into());
        }
        let actor_ids: BTreeSet<_> = self
            .enemies
            .iter()
            .chain(&self.allies)
            .map(|z| z.id)
            .collect();
        let mut ids = BTreeSet::new();
        for id in self
            .enemies
            .iter()
            .chain(&self.allies)
            .map(|z| z.id)
            .chain(self.bullets.iter().map(|b| b.id))
            .chain(self.fields.iter().map(|f| f.id))
            .chain(self.pickups.iter().map(|p| p.id))
            .chain(self.defenses.iter().map(|d| d.id))
        {
            if id == 0 || id >= self.uid || !ids.insert(id) {
                return Err("ID de objeto LAN inválido ou repetido".into());
            }
        }
        let humans: BTreeSet<_> = self.humans.iter().flatten().copied().collect();
        if humans.len() != self.humans.iter().flatten().count()
            || !humans.is_subset(&actor_ids)
            || self.partner.is_some_and(|id| !humans.contains(&id))
            || self.partner.is_none() && !humans.is_empty()
            || !g.teams && (humans.len() > 1 || self.party_bots)
            || self.uid == 0
            || self
                .scores
                .keys()
                .any(|id| *id != 0 && !actor_ids.contains(id))
        {
            return Err("ID de jogador LAN inválido".into());
        }
        let m = &self.mission;
        let zones = &m.zones;
        if self.mode == "escolta" {
            let route = data()
                .routes
                .get(&self.map)
                .ok_or("Mapa de escolta inválido")?;
            let cart = &m.cart;
            let expected = Cart::new(route, cart.attacking, cart.first);
            if cart.start != expected.start
                || cart.path.len() != expected.path.len()
                || cart.total != expected.total
                || !(0. ..=cart.total).contains(&cart.travel)
                || cart.index > cart.path.len()
                || cart.index != cart.path.partition_point(|w| w.meters <= cart.travel)
                || cart.path.iter().zip(&expected.path).any(|(a, b)| {
                    a.pos != b.pos || a.meters != b.meters || a.checkpoint != b.checkpoint
                })
                || zones.len()
                    != expected
                        .path
                        .iter()
                        .filter(|w| w.checkpoint.is_some())
                        .count()
                || expected.path.iter().any(|w| {
                    w.checkpoint
                        .is_some_and(|i| zones.get(i).is_none_or(|z| z.pos != w.pos))
                })
                || cart.pos.distance(cart.at(cart.travel)) > 0.01
                || !(0. ..=1.).contains(&cart.progress)
                || cart.attackers > 4
                || cart.defenders > 4
                || m.captured > 3
                || cart.first.is_some_and(|d| {
                    !(0. ..=cart.total).contains(&d.meters) || !(0. ..=1000.).contains(&d.seconds)
                })
            {
                return Err("Rota de escolta LAN inválida".into());
            }
        }
        if self.mode == "dominio"
            && (zones.len() != g.world.zones.len()
                || zones.iter().zip(&g.world.zones).any(|(z, &p)| {
                    z.pos != point(p)
                        || !(-1..=1).contains(&z.owner)
                        || !(-1. ..=1.).contains(&z.value)
                }))
        {
            return Err("Zonas LAN inválidas".into());
        }
        if self.mode == "defesa"
            && (m.seed_index >= garden::SEEDS.len()
                || !(1..=DEFENSE_WAVES).contains(&m.wave)
                || m.cleared > m.wave
                || m.entrances.is_empty()
                || m.entrances.len() > g.world.spawns.len()
                || (self.partner.is_some() && m.entrances.len() != g.world.spawns.len())
                || m.entrances.iter().enumerate().any(|(i, gate)| {
                    !g.world.spawns.iter().any(|&p| point(p) == *gate)
                        || m.entrances[..i].contains(gate)
                })
                || m.queue
                    .iter()
                    .any(|id| !data().zombies.iter().any(|z| &z.id == id)))
        {
            return Err("Onda ou semente LAN inválida".into());
        }
        if self.mode == "treino" && m.training_index >= data().zombies.len() {
            return Err("Treino LAN inválido".into());
        }
        if (g.teams && (self.allies.len() != 3 || self.enemies.len() != 4))
            || (!g.teams
                && self.mode == "defesa"
                && self.allies.len() != usize::from(self.partner.is_some()))
        {
            return Err("Quantidade de jogadores LAN inválida".into());
        }
        if self.allies.len() > 8
            || self.enemies.len() > 256
            || !self.orchard.valid()
            || !self.vanguard.valid()
            || !self.artifacts.valid()
            || self.defenses.len() > 256
            || !(0. ..=24. * 3600.).contains(&self.time)
            || !(0. ..=RESULT_TIME).contains(&self.result_left)
            || !local_pos(self.player.pos)
            || self.player.velocity.abs().max_element() > 200.
            || self.player.eye.abs() > 8.
            || self.player.pitch.abs() > 3.
            || self.player.hp_max <= 0.
            || !valid_hp(self.player.hp, self.player.hp_max)
            || self.player.clip > 512
            || self.player.ammo > self.player.clip
            || (melee(&g.hero.id).is_none()
                && (self.player.clip == 0 || self.player.reload_time <= 0.))
            || !(0. ..=1.).contains(&self.player.glide)
            || !(0. ..=3.).contains(&self.player.ice_guard)
            || !self.player.gauge.valid() || !self.player.tide.sound()
            || !self.player.stance.valid(&g.hero.id)
            || !self.player.conditions.valid(self.time)
            || !(0. ..=forms::TUNNEL_RETURN_WINDOW).contains(&self.player.trace.window)
            || self.player.swing.combo > 2
            || self.player.swing.elapsed < 0.
            || !(0. ..=self.player.swing.duration).contains(&self.player.swing.impact)
            || !(0. ..=10.).contains(&self.player.swing.duration)
            || self.core.hp_max <= 0.
            || !valid_hp(self.core.hp, self.core.hp_max)
            || !local_pos(self.core.pos)
            || self.bullets.iter().any(|b| {
                !local_pos(b.pos)
                    || !local_pos(b.source)
                    || b.v.abs().max_element() > 500.
                    || !(0. ..=10.).contains(&b.size)
                    || !(0. ..=1000.).contains(&b.life)
            })
            || self.fields.iter().any(|f| {
                !local_pos(f.pos)
                    || f.thrown.is_some_and(|p| !local_pos(p))
                    || f.keg_apex.is_some_and(|h| !(0. ..=24.).contains(&h))
                    || f.sequence > 5
                    || (f.kind == "shard" && f.sequence > 2)
                    || !(0. ..=100.).contains(&f.r)
                    || !(0. ..=1000.).contains(&f.max)
                    || !(0. ..=f.max + 0.1).contains(&f.life)
            })
            || self.events.iter().any(|e| {
                e.n > 2048
                    || !local_pos(e.pos)
                    || !local_pos(e.a)
                    || !local_pos(e.b)
                    || e.r.abs() > 1000.
            })
            || g.events.len() + self.events.len() > MAX_EVENTS
            || self.choices.as_ref().is_some_and(|v| {
                v.is_empty() || v.len() > 3 || v.iter().collect::<BTreeSet<_>>().len() != v.len()
            })
            || self.perks.len() > 64
            || !valid_metric(self.stats.damage)
            || !valid_metric(self.stats.assistance)
            || self.stats.types.iter().any(|(kind, &count)| {
                count > 1_000_000
                    || (!data().zombies.iter().any(|z| &z.id == kind)
                        && !data()
                            .plants
                            .iter()
                            .chain(&data().fighters)
                            .any(|h| &h.id == kind))
            })
            || self.scores.values().any(|s| {
                s.kills > 1_000_000
                    || s.deaths > 1_000_000
                    || !valid_metric(s.damage)
                    || !valid_metric(s.support)
                    || !valid_metric(s.objective)
            })
            || self.defenses.iter().any(|d| {
                d.turret
                    .as_ref()
                    .is_some_and(|t| t.id != d.id || (t.time.is_infinite() && !d.potted))
                    || (d.time.is_infinite() && !d.potted)
                    || !local_pos(d.pos)
                    || !(0. ..=1.).contains(&d.gate_open)
                    || (d.kind != DefenseKind::Wall && d.gate_open != 0.)
                    || !valid_hp(d.hp, d.max_hp)
                    || (d.kind != DefenseKind::Pot && d.max_hp == 0.)
            })
            || self.pickups.iter().any(|p| !local_pos(p.pos))
        {
            return Err("Estado de partida LAN inválido".into());
        }
        Ok(())
    }
}

fn same_obstacle(a: &Obstacle, b: &Obstacle) -> bool {
    a.x == b.x
        && a.z == b.z
        && a.w == b.w
        && a.d == b.d
        && a.h == b.h
        && a.base == b.base
        && a.shape == b.shape
}

impl Game {
    /// Capture this game in its current player's perspective.
    pub fn snapshot(&self) -> Result<Vec<u8>, String> {
        encode(&Snapshot::capture(self))
    }

    /// Replace visible match state atomically after validating the complete
    /// frame. The render loop may still have events from preceding snapshots.
    pub fn apply_snapshot(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut s = decode(bytes)?;
        s.restore_actors(self)?;
        s.validate(self)?;
        let choices = s
            .choices
            .as_ref()
            .map(|ids| {
                ids.iter()
                    .map(|id| {
                        data()
                            .perks
                            .iter()
                            .find(|p| &p.id == id)
                            .ok_or("Melhoria LAN desconhecida")
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?;
        if s.perks
            .iter()
            .any(|id| !data().perks.iter().any(|p| &p.id == id))
        {
            return Err("Melhoria LAN desconhecida".into());
        }

        // Obstacles contributed by the cart and deployables are the suffix
        // of the local arena; no static geometry crosses the network.
        let escort = self.mode == "escolta";
        let static_count = self
            .world
            .obstacles
            .len()
            .checked_sub(self.defenses.len() + usize::from(escort))
            .ok_or("Geometria local inválida")?;
        let dynamic: Vec<_> = escort
            .then(|| s.mission.cart.body())
            .into_iter()
            .chain(s.defenses.iter().map(Defense::bounds))
            .collect();
        let previous = &self.world.obstacles[static_count..];
        let changed = previous.len() != dynamic.len()
            || previous
                .iter()
                .zip(&dynamic)
                .any(|(a, b)| !same_obstacle(a, b));

        self.guest_ids = s.humans;
        self.party_bots = s.party_bots;
        self.uid = s.uid;
        self.time = s.time;
        self.score = s.score;
        self.player = s.player;
        self.core = s.core;
        self.bullets = s.bullets;
        self.orchard = s.orchard;
        self.vanguard = s.vanguard;
        self.artifacts = s.artifacts;
        self.fields = s.fields;
        self.pickups = s.pickups;
        self.defenses = s.defenses;
        self.mission = s.mission;
        self.events.extend(s.events);
        self.perks = s.perks;
        self.choices = choices;
        self.over = s.over;
        self.result_left = s.result_left;
        self.stats = s.stats;
        self.scoreboard.replace_scores(s.scores);
        if changed {
            self.world.obstacles.truncate(static_count);
            self.world.obstacles.extend(dynamic);
            self.refresh_routes();
        }
        self.enemies = s.enemies;
        self.allies = s.allies;
        if self.teams && (self.party_bots || self.partner_id.is_some()) {
            let cooperative = !self.symmetric_bots();
            self.d = if cooperative {
                content::solo_team_difficulty(self.config.difficulty)
            } else {
                &data().difficulties[self.config.difficulty]
            };
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(mode: &str, hero: &str, seed: u64) -> Game {
        Game::new(
            Config {
                mode: mode.into(),
                plant: hero.into(),
                ..Default::default()
            },
            seed,
        )
    }

    #[test]
    fn mirrors_a_match_in_all_four_modes() {
        for mode in ["equipes", "dominio", "escolta", "defesa"] {
            let mut host = game(mode, "pitaya", 72);
            let mut guest = game(mode, "pitaya", 32);
            host.player.pos = Vec3::new(4., 2., 6.);
            host.player.swing = Swing {
                elapsed: 0.04,
                impact: 0.1,
                duration: 0.4,
                combo: 2,
            };
            host.player.yaw = 0.3;
            host.time = 12.;
            host.score = 42;
            host.mission.friendly = 5;
            host.mission.hostile = 2;
            host.stats.kills = 2;
            if host.teams {
                host.score_objective(Target::Player, 1.);
                host.allies[0].pos.y = 2.5;
                host.allies[0].shield = 20.;
                host.allies[0].death = 0.3;
                host.deploy(Defense::new(DefenseKind::Wall, Vec3::X * 2., 0.1, true, 0));
            } else {
                let pot = &mut host.defenses[0];
                pot.kind = DefenseKind::Bloom;
                pot.max_hp = pot.kind.health();
                pot.hp = pot.max_hp;
                pot.time = f32::INFINITY;
                pot.turret = Some(Turret::plant(pot.id, pot.pos, pot.time, pot.yaw));
                let base = host.world.obstacles.len() - host.defenses.len();
                host.world.obstacles[base] = host.defenses[0].bounds();
                host.choices = Some(data().perks.iter().take(3).collect());
                host.add_enemy(&data().zombies[0].id, Vec3::Z * 4.);
            }
            let pending = guest.events.len();
            guest.events.push(Event {
                kind: "pending".into(),
                ..Default::default()
            });
            host.events.push(Event {
                kind: "sound".into(),
                name: "gun".into(),
                actor: Some(0),
                ..Default::default()
            });
            host.finish(true, "Teste LAN");
            guest.apply_snapshot(&host.snapshot().unwrap()).unwrap();

            assert_eq!(guest.player.pos, host.player.pos);
            assert_eq!(guest.player.swing.combo, 2);
            assert_eq!(guest.player.yaw, host.player.yaw);
            assert_eq!(guest.stats, host.stats);
            assert_eq!(guest.score, host.score);
            assert_eq!(guest.mission.friendly, 5);
            assert_eq!(guest.mission.hostile, 2);
            assert_eq!(guest.over.as_ref().unwrap().reason, "Teste LAN");
            assert_eq!(guest.result_left, host.result_left);
            assert_eq!(guest.enemies.len(), host.enemies.len());
            assert_eq!(guest.allies.len(), host.allies.len());
            for (a, b) in guest
                .enemies
                .iter()
                .chain(&guest.allies)
                .zip(host.enemies.iter().chain(&host.allies))
            {
                assert_eq!(a.id, b.id);
                assert_eq!(a.hero.map(|h| &h.id), b.hero.map(|h| &h.id));
                assert_eq!(a.pos, b.pos);
                assert_eq!(a.shield, b.shield);
                assert_eq!(a.grounded(), b.grounded());
            }
            assert_eq!(guest.scoreboard.scores(), host.scoreboard.scores());
            assert_eq!(guest.defenses.len(), host.defenses.len());
            assert_eq!(guest.defenses[0].kind, host.defenses[0].kind);
            assert_eq!(guest.defenses[0].time, host.defenses[0].time);
            assert_eq!(
                guest.defenses[0].turret.as_ref().map(|t| t.time),
                host.defenses[0].turret.as_ref().map(|t| t.time)
            );
            assert_eq!(guest.world.obstacles.len(), host.world.obstacles.len());
            assert!(guest
                .world
                .obstacles
                .iter()
                .zip(&host.world.obstacles)
                .all(|(a, b)| same_obstacle(a, b)));
            assert_eq!(
                guest.choices.as_ref().map(Vec::len),
                host.choices.as_ref().map(Vec::len)
            );
            assert_eq!(guest.events[pending].kind, "pending");
            assert!(guest
                .events
                .iter()
                .any(|e| e.name == "gun" && e.actor == Some(0)));
        }
    }

    #[test]
    fn rejects_bot_skins_and_incompatible_human_skins() {
        let c = Config {
            mode: "equipes".into(),
            plant: "maracuja".into(),
            ..Default::default()
        };
        let mut host = Game::new_lan(c.clone(), c.clone(), 7).unwrap();
        host.set_party_bots(&["maracuja".into()], &[]).unwrap();
        let id = host.guest_id(0).unwrap();
        let mut replica = Game::new_replica(c, 7, id).unwrap();
        let mut frame = Snapshot::capture(&host);
        let guest = frame.allies.iter().position(|z| z.id == id).unwrap();
        frame.allies[guest].scope = Some(255);
        assert!(replica.apply_snapshot(&encode(&frame).unwrap()).is_err());
        frame.allies[guest].scope = None;
        frame.allies[guest].skin = Skin::Abyss;
        assert!(replica.apply_snapshot(&encode(&frame).unwrap()).is_err());
        frame.allies[guest].skin = Skin::Original;
        let bot = frame
            .allies
            .iter_mut()
            .find(|z| z.id != id && z.kind == "maracuja")
            .unwrap();
        bot.skin = Skin::Aurora;
        assert!(replica.apply_snapshot(&encode(&frame).unwrap()).is_err());
    }

    #[test]
    fn rejects_bad_frames_before_mutating_the_game() {
        let host = game("escolta", "abacaxi", 7);
        let mut guest = game("escolta", "abacaxi", 9);
        let original = guest.player.pos;
        let mut s = Snapshot::capture(&host);
        s.player.pos = Vec3::X * 20.;
        s.mission.cart.index = s.mission.cart.path.len() + 1;
        assert!(guest.apply_snapshot(&encode(&s).unwrap()).is_err());
        assert_eq!(guest.player.pos, original);

        let mut s = Snapshot::capture(&host);
        s.allies[0].kind = "heroi-inexistente".to_owned();
        assert!(guest.apply_snapshot(&encode(&s).unwrap()).is_err());

        let mut s = Snapshot::capture(&host);
        s.enemies[0].id = s.allies[0].id;
        assert!(guest.apply_snapshot(&encode(&s).unwrap()).is_err());

        let mut s = Snapshot::capture(&host);
        s.player.ammo = 100_000_000;
        assert!(guest.apply_snapshot(&encode(&s).unwrap()).is_err());
        let mut s = Snapshot::capture(&host);
        s.enemies.pop();
        assert!(guest.apply_snapshot(&encode(&s).unwrap()).is_err());
        let mut s = Snapshot::capture(&host);
        s.mission.cart.path[0].pos += Vec3::X;
        assert!(guest.apply_snapshot(&encode(&s).unwrap()).is_err());

        let garden = game("defesa", "abacaxi", 7);
        let mut garden_guest = game("defesa", "abacaxi", 8);
        let mut s = Snapshot::capture(&garden);
        s.mission.seed_index = garden::SEEDS.len();
        assert!(garden_guest.apply_snapshot(&encode(&s).unwrap()).is_err());
        let mut s = Snapshot::capture(&garden);
        s.mission.entrances[0] += Vec3::X * 0.5;
        assert!(garden_guest.apply_snapshot(&encode(&s).unwrap()).is_err());

        let mut valid = host.snapshot().unwrap();
        assert!(guest.apply_snapshot(&valid[..valid.len() - 1]).is_err());
        valid.extend([0, 1, 2]);
        assert!(guest.apply_snapshot(&valid).is_err());
        assert!(guest.apply_snapshot(&[1, 2, 3]).is_err());

        let mut large = ZlibEncoder::new(Vec::new(), Compression::fast());
        large.write_all(&vec![b' '; FRAME_LIMIT + 1]).unwrap();
        assert!(guest.apply_snapshot(&large.finish().unwrap()).is_err());
        assert_eq!(guest.player.pos, original);
    }

    #[test]
    fn deployment_removal_updates_only_the_dynamic_geometry() {
        let mut host = game("escolta", "abacaxi", 5);
        let mut guest = game("escolta", "abacaxi", 5);
        let initial = guest.world.obstacles.len();
        host.deploy(Defense::new(DefenseKind::Wall, Vec3::Z, 0., true, 0));
        assert_eq!(host.defenses[0].kind, DefenseKind::Wall);
        guest.apply_snapshot(&host.snapshot().unwrap()).unwrap();
        assert_eq!(guest.defenses[0].kind, DefenseKind::Wall);
        assert_eq!(guest.world.obstacles.len(), initial + 1);
        host.defenses[0].time = 0.;
        host.remove_spent_defenses();
        guest.apply_snapshot(&host.snapshot().unwrap()).unwrap();
        assert!(guest.defenses.is_empty());
        assert_eq!(guest.world.obstacles.len(), initial);
    }
}
