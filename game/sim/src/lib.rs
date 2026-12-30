mod aid;
#[cfg(any(target_arch = "wasm32", test))]
pub mod demo;
mod special;
mod whirlpool;
mod bastion;
pub use bastion::{Stance, SENTRY_SECONDS, RETRACT_SECONDS, RETRACT_COOLDOWN};
mod tide;
pub mod gauge;
pub mod orchard;
pub mod vanguard;
pub mod artifacts;
pub mod ballistics;
mod bases;
mod combat;
pub use combat::shot_color;
mod content;
mod cover;
#[cfg(target_arch = "wasm32")]
pub use cover::{cover_ready, supply_cover};
mod defenses;
pub use defenses::{Defense, DefenseKind, ICEBUD_PULSE_RADIUS, ICEBUD_RADIUS};
mod escort;
pub use escort::{Cart, Delivery, ESCORT_RADIUS};
mod forms;
pub use forms::{TUNNEL_EXIT_SECONDS, TUNNEL_RETURN_WINDOW, TUNNEL_SECONDS};
mod garden;
mod impulse;
pub use impulse::Impulse;
const PLAYER_RADIUS: f32 = 0.33;
// Use the same firing interval multiplier for both humans and squad bots.
const TEAM_BOOST_INTERVAL: f32 = 0.78;
const MINT_DRAIN: f32 = 0.069;
pub use garden::{DEFENSE_BOSS_INTERVAL, DEFENSE_WAVES, DEW_RADIUS, PLANT_REWARD, THORN_RADIUS};
mod horde;
pub const BOSS_MELEE_WINDUP: f32 = 0.78;
mod kits;
mod lan;
mod snapshot;
pub use kits::{MILHO_AFTER, MILHO_PREPARE, MILHO_RADIUS, ORCHID_WINDOW, TOW_SECONDS};
mod melee;
pub use melee::{melee, Melee, Swing};
mod conditions;
mod mission;
mod movement;
pub use movement::ground_step_length;
mod powers;
pub use conditions::{Conditions, SLIP_TIME};
mod techniques;
pub use techniques::UPDRAFT_RADIUS;
mod priorities;
mod result;
mod scoreboard;
pub use priorities::{Focus, Priorities};
pub use scoreboard::{MatchRow, MatchStats};
mod sentry;
mod support;
mod surge;
pub use surge::{surge, Surge, SurgeSpec};
mod spacing;
mod strategy;
pub use sentry::{Turret, SENTRY_RANGE};
pub mod space;
pub mod tactics;
mod targeting;
mod teams;
pub use tactics::{Awareness, Tactic};
pub use targeting::*;

pub use content::*;
pub use glam::{Vec2, Vec3};
pub use space::Navigation;

use serde::{Deserialize, Serialize};
use space::*;
use std::collections::BTreeMap;

mod skin;
pub use skin::Skin;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub mode: String,
    pub plant: String,
    pub side: String,
    pub fighter: String,
    #[serde(skip_serializing_if = "Skin::is_original")]
    pub skin: Skin,
    pub map: String,
    pub difficulty: usize,
}
impl Config {
    pub fn hero_id(&self) -> &str {
        if self.side == "zombie"
            && (self.mode == "treino" || data().modes.iter().any(|m| m.id == self.mode && m.teams))
        {
            &self.fighter
        } else {
            &self.plant
        }
    }
}
impl Default for Config {
    fn default() -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            return demo::initial_config();
        }
        #[cfg(not(target_arch = "wasm32"))]
        Self {
            mode: "defesa".into(),
            plant: "abacaxi".into(),
            side: "plant".into(),
            fighter: "marujo".into(),
            skin: Skin::Original,
            map: "vila".into(),
            difficulty: 1,
        }
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Input {
    pub forward: f32,
    pub side: f32,
    pub turn: f32,
    pub look: f32,
    pub fire: bool,
    /// A menu, ability preview or lost connection interrupted the hold.
    #[serde(default)]
    pub cancel_fire: bool,
    pub aim: bool,
    pub sprint: bool,
    pub jump: bool,
    /// Held independently of the initial jump press.
    pub jump_held: bool,
    pub dash: bool,
    pub power: bool,
    /// Physical aim modifier, including while previewing a power.
    pub power_alt: bool,
    pub surge: bool,
    pub reload: bool,
    pub next_target: i32,
    pub target_move: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Player {
    pub pos: Vec3,
    pub impulse: Impulse,
    pub yaw: f32,
    pub pitch: f32,
    pub vy: f32,
    pub grounded: bool,
    pub eye: f32,
    step_offset: f32,
    pub hp: f32,
    pub hp_max: f32,
    pub ammo: u32,
    pub clip: u32,
    pub reload_time: f32,
    pub speed: f32,
    pub damage: f32,
    pub siphon: f32,
    pub cooldown: f32,
    pub next_shot: f32,
    pub burst: u32,
    pub reload: f32,
    pub spin: f32,
    pub swing: Swing,
    pub draw: f32,
    pub rhythm: u32,
    /// Trigger pulls, independent of ammo, pellet count and score freezes.
    pub(crate) releases: u32,
    pub(crate) trace: forms::TunnelTrace,
    #[serde(skip)]
    jump_held: bool,
    #[serde(skip)]
    heard_slip: f32,
    pub alternate: bool,
    pub skill: f32,
    pub kick: f32,
    pub surge: Surge,
    pub marked: f32,
    pub down: f32,
    pub power_cd: f32,
    pub dash_cd: f32,
    pub dash: f32,
    pub dash_direction: Vec3,
    pub slow: f32,
    #[serde(skip)]
    pub(crate) frost: u32,
    #[serde(skip)]
    pub(crate) pollen_hits: u8,
    pub invulnerable: f32,
    pub shield: f32,
    pub wave_shield: f32,
    pub shield_time: f32,
    pub bonus_time: f32,
    /// Openness of Íria's canopy. Independent of her updraft cooldown.
    pub glide: f32,
    pub ice_guard: f32,
    pub conditions: Conditions,
    #[serde(skip)]
    trail: techniques::Trail,
    pub pop_prepare: f32,
    pub pop_origin: Vec3,
    pub stance: Stance,
    pub gauge: gauge::Gauge,
    pub(crate) tide: tide::Tide,
    pub tow_target: Option<Vec3>,
    pub tow_left: f32,
    pub tow_anchor: Option<Vec3>,
    pub pull_target: Option<u64>,
    pub pull_left: f32,
    pub power_alt: bool,
    pub hit: f32,
    pub hurt: f32,
    pub hit_head: bool,
    pub hit_kill: bool,
    pub since_damage: f32,
    pub aid_flash_until: f32,
    pub streak: u32,
    pub combo: f32,
    pub aim: f32,
    pub move_amount: f32,
    pub sprint: f32,
    pub steps: f32,
    pub velocity: Vec3,
    pub spawn_protection: f32,
    pub team_boost: f32,
    pub boost_owner: Option<u64>,
}
impl Player {
    pub fn shot_index(&self) -> u32 {
        self.releases.saturating_sub(1)
    }
    pub fn primary_side(&self, melee: bool) -> bool {
        if melee { self.swing.combo != 1 } else { self.shot_index() % 2 == 0 }
    }
    /// Keep the local keyboard camera and LAN prediction in sync.
    pub fn turn_from_keys(&mut self, i: &Input, dt: f32) {
        let sensitivity = 1. - self.aim * 0.6;
        self.yaw += i.turn * dt * 2.65 * sensitivity;
        self.pitch = (self.pitch + i.look * dt * 1.95 * sensitivity).clamp(-1.31, 1.31);
    }
    fn clear_cable(&mut self) {
        self.tow_target = None;
        self.tow_anchor = None;
        self.tow_left = 0.;
        self.tide = tide::Tide::default();
        self.pull_target = None;
        self.pull_left = 0.;
    }
    fn new(hero: &Hero) -> Self {
        Self {
            pos: Vec3::new(0., 0., 6.11),
            pitch: -0.016,
            grounded: true,
            eye: 1.6,
            hp: hero.hp,
            hp_max: hero.hp,
            ammo: hero.ammo,
            clip: hero.ammo,
            reload_time: hero.reload,
            speed: hero.speed,
            damage: 1.,
            cooldown: 1.,
            ..Default::default()
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Target {
    Player,
    Core,
    Defense(u64),
    Ally(usize),
    Enemy(usize),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Leap {
    from: Vec3,
    to: Vec3,
    elapsed: f32,
}
impl Leap {
    fn at(&self, t: f32) -> Vec3 {
        self.from.lerp(self.to, t) + Vec3::Y * (std::f32::consts::PI * t).sin().max(0.) * 6.4
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Enemy {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Skin::is_original")]
    pub skin: Skin,
    // A raised scope is a pose, independent of the attack and windup clocks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<u8>,
    pub impulse: Impulse,
    pub kind: String,
    pub d: EnemyDef,
    #[serde(skip)]
    pub hero: Option<&'static Hero>,
    pub pos: Vec3,
    pub angle: f32,
    pub hp: f32,
    pub hp_max: f32,
    pub cd: f32,
    pub wind: f32,
    pub moving: f32,
    pub attack: f32,
    /// A boss is preparing or recovering from its close-range strike.
    pub boss_melee: bool,
    pub(crate) close_cd: f32,
    pub(crate) boss_combo: Option<horde::BossCombo>,
    pub(crate) combo_cd: f32,
    pub special: f32,
    pub hit: f32,
    pub ability: f32,
    pub surge: Surge,
    pub marked: f32,
    pub(crate) aid_flash_until: f32,
    pub death: f32,
    /// Locked at the lethal hit, even if the cart crosses a stop this tick.
    pub respawn_wait: f32,
    pub burrow: f32,
    pub rush: f32,
    pub speed_up: f32,
    pub boost_owner: Option<u64>,
    pub frozen: f32,
    pub slow: f32,
    pub frost: u32,
    #[serde(skip)]
    pub(crate) pollen_hits: u8,
    // Only the host resolves hits. Do not share progress with pollen or ice blasts.
    #[serde(skip)]
    pub(crate) polar_hits: u8,
    pub poison: f32,
    pub burn: f32,
    #[serde(skip)]
    pub(crate) burn_owner: u64,
    pub dot: f32,
    pub(crate) acid_until: f32,
    pub show_hp: f32,
    pub repath: f32,
    pub via: Option<Vec3>,
    #[serde(skip)]
    pub(crate) garden_march: Option<garden::March>,
    pub phase: f32,
    pub scale: f32,
    pub ally: bool,
    pub bot_plant: bool,
    pub squad: usize,
    #[serde(skip)]
    pub(crate) watch: Option<strategy::Watch>,
    pub cadence: f32,
    pub velocity: Vec3,
    pub running: f32,
    pub spawn_protection: f32,
    pub shield: f32,
    pub shield_time: f32,
    pub bonus_time: f32,
    /// Openness of Íria's canopy. Independent of her updraft cooldown.
    pub glide: f32,
    pub ice_guard: f32,
    pub conditions: Conditions,
    #[serde(skip)]
    trail: techniques::Trail,
    pub pop_prepare: f32,
    pub pop_origin: Vec3,
    pub stance: Stance,
    pub gauge: gauge::Gauge,
    pub(crate) tide: tide::Tide,
    pub tow_target: Option<Vec3>,
    pub tow_left: f32,
    pub form: u8,
    pub(crate) volley: u8,
    #[serde(skip)]
    wind_shots: u8,
    // A proxy receives these requests between its two human control phases.
    #[serde(skip)]
    gift: techniques::Gift,
    /// Side chosen for a bot swing or the last human primary attack.
    /// Kept on the proxy so a late camera can recover the correct hand.
    pub melee_side: bool,
    pub awareness: Awareness,
    pub tactic: Tactic,
    pub focus: Focus,
    pub(crate) focus_until: f32,
    pub(crate) tactic_until: f32,
    pub(crate) patrol_goal: Option<Vec3>,
    pub(crate) stuck_time: f32,
    pub(crate) damage_at: f32,
    pub(crate) motion: movement::Motion,
    pub(crate) last_noise_at: f32,
    pub(crate) target: Option<Target>,
    pub(crate) leap: Option<Leap>,
    pub(crate) plan: Option<Vec3>,
    pub(crate) capture: bool,
    pub(crate) shot_target: Option<Target>,
    pub(crate) last_aim: Vec3,
}
impl Enemy {
    pub fn hidden(&self) -> bool {
        matches!(self.kind.as_str(), "pitaya" | "dioneia") && self.bonus_time > 0. && self.hp > 0.
    }
    pub fn aim_angles(&self) -> (f32, f32) {
        if self.wind <= 0. && self.attack <= 0. && self.scope.is_none() {
            return (0., 0.);
        }
        let target = if self.hero.is_some() {
            self.last_aim
        } else {
            self.last_aim
                + Vec3::Y
                    * if self.target == Some(Target::Core) {
                        0.7
                    } else {
                        0.99
                    }
        };
        let delta = target - self.center();
        let yaw = delta.x.atan2(delta.z) - self.angle;
        (
            delta.y.atan2(flat(delta).length()).clamp(-0.65, 0.65),
            yaw.sin().atan2(yaw.cos()).clamp(-0.45, 0.45),
        )
    }
    pub fn hit_height(&self) -> f32 {
        self.stance.height(&self.kind, self.d.height)
    }
    pub fn center(&self) -> Vec3 {
        self.pos + Vec3::Y * self.hit_height() * 0.65
    }
    pub fn valid(&self) -> bool {
        self.hp > 0. && self.burrow <= 0. && !self.buried()
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Core {
    pub pos: Vec3,
    pub hp: f32,
    pub hp_max: f32,
    pub hit: f32,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Pickup {
    pub id: u64,
    pub pos: Vec3,
    pub cool: f32,
}
impl Pickup {
    fn reachable(&self, pos: Vec3, boxes: &[Obstacle]) -> bool {
        self.cool <= 0.
            && pos.distance_squared(self.pos) < 1.45 * 1.45
            && visible_segment(boxes, pos + Vec3::Y, self.pos + Vec3::Y * 0.69, 0.015)
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Bullet {
    pub id: u64,
    /// Team bots use the shooter's stable id to credit damage on contact.
    pub team_owner: Option<u64>,
    /// World identity for traps and counterattacks, including horde shots.
    pub shooter: Option<u64>,
    pub pos: Vec3,
    pub v: Vec3,
    pub kind: String,
    pub size: f32,
    pub life: f32,
    pub damage: f32,
    pub enemy: bool,
    pub gravity: f32,
    pub source: Vec3,
    pub bounced: bool,
    /// Committed at release, even if Surge expires before the fuse does.
    #[serde(skip)]
    pub splinters: bool,
}
/// The thrower's hand opens at this point in the warning window.
pub const KEG_RELEASE: f32 = 0.13;
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Field {
    /// Validated launch position. A barrel stuck at a primary-fire impact
    /// has no throw, even if the caster has already left the match.
    pub thrown: Option<Vec3>,
    /// The arc validated at commitment, before the thrower's wind-up.
    pub keg_apex: Option<f32>,
    pub id: u64,
    pub pos: Vec3,
    pub kind: String,
    pub r: f32,
    pub life: f32,
    pub max: f32,
    pub color: String,
    pub damage: f32,
    pub tick: f32,
    pub owner: u64,
    pub bot_side: Option<bool>,
    /// Index within a mortar salvo or a cluster of secondary charges.
    pub sequence: u8,
    pub guard_earned: bool,
    #[serde(skip)]
    pub splinters: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Zone {
    pub pos: Vec3,
    pub letter: char,
    pub progress: f32,
    pub owner: i32,
    pub value: f32,
    pub done: bool,
    pub blocked: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Waypoint {
    pub meters: f32,
    pub pos: Vec3,
    pub checkpoint: Option<usize>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Mission {
    pub wave: u32,
    pub prep: f32,
    /// Planting points belong to this garden, never to the player's record.
    pub funds: u32,
    /// World-space approaches announced during preparation, in attack order.
    pub entrances: Vec<Vec3>,
    pub(crate) pressure: f32,
    pub(crate) rest_until: f32,
    pub(crate) last_progress: f32,
    pub(crate) dusk: f32,
    pub(crate) seed_index: usize,
    pub cleared: u32,
    pub limit: f32,
    pub remaining: f32,
    pub spawn_in: f32,
    pub spawned: u32,
    pub queue: Vec<String>,
    pub total: usize,
    pub zones: Vec<Zone>,
    pub cart: Cart,
    pub captured: u32,
    pub training_index: usize,
    pub moving: bool,
    pub rounds: bool,
    pub started_at: f32,
    pub blocked: bool,
    pub close: bool,
    pub goal_score: u32,
    pub friendly: u32,
    pub hostile: u32,
    pub tick: f32,
    pub overtime: bool,
    pub(crate) training_spots: Vec<Vec3>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    pub kills: u32,
    pub heads: u32,
    pub damage: f32,
    pub shots: u32,
    pub assistance: f32,
    pub best_combo: u32,
    pub bosses: u32,
    pub types: BTreeMap<String, u32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outcome {
    pub won: bool,
    pub draw: bool,
    pub reason: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Event {
    pub kind: String,
    pub name: String,
    pub text: String,
    pub title: String,
    pub line: String,
    pub color: String,
    pub style: String,
    pub pos: Vec3,
    pub a: Vec3,
    pub b: Vec3,
    pub r: f32,
    pub n: u32,
    pub value: f32,
    pub volume: f32,
    pub duration: f32,
    pub head: bool,
    pub kill: bool,
    pub gun: bool,
    /// The shot ended in open space. Render the trail without a contact spark.
    pub missed: bool,
    pub id: u64,
    /// Source weapon's actor; zero identifies the local player.
    pub actor: Option<u64>,
    pub source: String,
    pub streak: u32,
    pub absorbed: bool,
}
impl Event {
    fn ray(a: Vec3, b: Vec3, style: &str, color: &str, actor: Option<u64>) -> Self {
        Self {
            a,
            b,
            style: style.into(),
            color: color.into(),
            gun: actor == Some(0),
            actor,
            ..Default::default()
        }
    }
}
/// Keep the decisive view on screen before changing ends or opening the summary.
pub const RESULT_TIME: f32 = 3.5;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Players {
    Solo,
    Shared,
    WithGuest(&'static str),
}

pub struct Game {
    pub world: Map,
    pub config: Config,
    pub mode: String,
    pub rules: &'static Mode,
    pub teams: bool,
    pub undead: bool,
    pub hero: &'static Hero,
    pub d: &'static Difficulty,
    solo_team_level: Option<usize>,
    party_bots: bool,
    pub nav: Navigation,
    pub uid: u64,
    pub time: f32,
    pub score: u32,
    pub enemies: Vec<Enemy>,
    pub allies: Vec<Enemy>,
    pub bullets: Vec<Bullet>,
    pub orchard: orchard::Orchard,
    pub vanguard: vanguard::Vanguard,
    pub artifacts: artifacts::Artifacts,
    pub fields: Vec<Field>,
    pub events: Vec<Event>,
    pub perks: Vec<String>,
    pub choices: Option<Vec<&'static Perk>>,
    pub over: Option<Outcome>,
    pub result_left: f32,
    pub defenses: Vec<Defense>,
    pub stats: Stats,
    pub(crate) scoreboard: scoreboard::Scoreboard,
    strategy: strategy::Strategy,
    pub pickups: Vec<Pickup>,
    pub core: Core,
    pub player: Player,
    // Guest indices never move, even when an earlier connection closes.
    guests: [Option<Box<lan::Partner>>; 3],
    guest_ids: [Option<u64>; 3],
    host_proxy: Option<Box<Enemy>>,
    active_guest: Option<usize>,
    first_human: usize,
    partner_id: Option<u64>,
    pub mission: Mission,
    seed: u32,
    pub(crate) noises: std::collections::VecDeque<tactics::Noise>,
    pub(crate) spawn_history: std::collections::VecDeque<tactics::SpawnRecord>,
}

pub(crate) fn countdown(values: &mut [&mut f32], dt: f32) {
    for v in values {
        **v = (**v - dt).max(0.)
    }
}
impl Game {
    pub fn new(config: Config, seed: u64) -> Self {
        Self::with_players(config, seed, Players::Solo)
    }

    /// Symmetric bot exhibitions have no player to challenge. Use the
    /// same neutral team rules as local rooms before creating the roster.
    pub fn new_exhibition(config: Config, seed: u64) -> Self {
        Self::with_players(config, seed, Players::Shared)
    }

    // A LAN partner gets an ID only after the first squads have spawned.
    // Select the rules before any bot's health or starting position is set.
    fn with_players(mut config: Config, seed: u64, players: Players) -> Self {
        #[cfg(target_arch = "wasm32")]
        demo::normalize(&mut config);
        let db = data();
        let rules = db
            .modes
            .iter()
            .find(|m| m.id == config.mode)
            .unwrap_or(&db.modes[0]);
        config.mode = rules.id.clone();
        let world = db
            .maps
            .iter()
            .find(|m| m.id == config.map && db.supports(&config.mode, &m.id))
            .unwrap_or_else(|| {
                if config.mode == "defesa" {
                    db.maps.iter().find(|m| m.id == "vila").unwrap()
                } else {
                    &db.maps[0]
                }
            });
        config.map = world.id.clone();
        let garden = (rules.id == "defesa").then(|| &db.gardens[&config.map]);
        let world = db.arena(world, rules);
        #[cfg(target_arch = "wasm32")]
        cover::select_map(&world.id);
        if !db.plants.iter().any(|hero| hero.id == config.plant) {
            config.plant = db.plants[0].id.clone();
        }
        if !db.fighters.iter().any(|hero| hero.id == config.fighter) {
            config.fighter = db.fighters[0].id.clone();
        }
        let undead = (rules.teams || rules.id == "treino") && config.side == "zombie";
        let roster = if undead { &db.fighters } else { &db.plants };
        let hero = roster
            .iter()
            .find(|p| {
                p.id == *if undead {
                    &config.fighter
                } else {
                    &config.plant
                }
            })
            .unwrap_or(&roster[0]);
        config.skin = config.skin.for_hero(&hero.id);
        config.difficulty = config.difficulty.min(db.difficulties.len() - 1);
        let solo_team_level =
            (players == Players::Solo && rules.teams).then_some(config.difficulty);
        let d = match solo_team_level {
            Some(level) => content::solo_team_difficulty(level),
            None if rules.id == "treino" => &db.difficulties[1],
            None => &db.difficulties[config.difficulty],
        };
        let player = Player::new(hero);
        let mut g = Self {
            world: world.clone(),
            mode: rules.id.clone(),
            rules,
            config,
            teams: rules.teams,
            undead,
            hero,
            d,
            solo_team_level,
            party_bots: false,
            nav: Navigation::with_bounds(world.half),
            uid: 1,
            time: 0.,
            score: 0,
            enemies: vec![],
            allies: vec![],
            bullets: vec![],
            orchard: Default::default(),
            vanguard: Default::default(),
            artifacts: Default::default(),
            fields: vec![],
            events: vec![],
            perks: vec![],
            choices: None,
            over: None,
            result_left: 0.,
            defenses: Vec::new(),
            stats: Stats::default(),
            scoreboard: Default::default(),
            strategy: strategy::Strategy::for_map(world),
            pickups: vec![],
            core: Core {
                pos: garden.map_or(Vec3::ZERO, |layout| point(layout.core)),
                hp: 440.,
                hp_max: 440.,
                hit: 0.,
            },
            player,
            guests: Default::default(),
            guest_ids: [None; 3],
            host_proxy: None,
            active_guest: None,
            first_human: 0,
            partner_id: None,
            mission: Mission::default(),
            seed: seed as u32,
            noises: Default::default(),
            spawn_history: Default::default(),
        };
        for &p in &world.pickups {
            let id = g.id();
            g.pickups.push(Pickup {
                id,
                pos: point(p),
                cool: 0.,
            });
        }
        if g.teams {
            g.init_teams(match players {
                Players::WithGuest(id) => Some(id),
                _ => None,
            })
        } else {
            g.init_mission()
        }
        g
    }
    pub(crate) fn id(&mut self) -> u64 {
        let id = self.uid;
        self.uid += 1;
        id
    }
    pub fn rand(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed as f64 / 4294967296.) as f32
    }
    pub(crate) fn pick_index(&mut self, len: usize) -> usize {
        (self.rand() * len as f32).floor() as usize % len
    }
    pub fn eye(&self) -> Vec3 {
        Self::player_eye(&self.player, &self.hero.id)
    }
    fn player_eye(p: &Player, hero: &str) -> Vec3 {
        let y = match hero {
            "milho" => 0.73,
            "dioneia" => 0.45,
            _ => p.eye,
        };
        p.pos + Vec3::Y * (p.eye + (y - p.eye) * p.stance.amount() + p.step_offset)
    }
    pub(crate) fn uses_zoom(&self) -> bool {
        melee(&self.hero.id).is_none() && !matches!(self.hero.id.as_str(), "milho" | "hortela")
    }

    pub fn forward(&self) -> Vec3 {
        direction(self.player.yaw, self.player.pitch)
    }
    pub fn hidden(&self) -> bool {
        matches!(self.hero.id.as_str(), "pitaya" | "dioneia") && self.player.bonus_time > 0.
    }
    pub fn alive(&self) -> impl Iterator<Item = &Enemy> {
        self.enemies.iter().filter(|z| z.hp > 0.)
    }
    pub fn award(&mut self, points: f32) {
        self.score = self
            .score
            .saturating_add((points * self.d.score).round() as u32)
    }
    pub(crate) fn emit(&mut self, kind: &str, event: Event) {
        self.events.push(Event {
            kind: kind.into(),
            ..event
        })
    }
    pub(crate) fn sound(&mut self, name: &str, volume: f32) {
        self.emit(
            "sound",
            Event {
                name: name.into(),
                volume,
                ..Default::default()
            },
        )
    }
    pub(crate) fn world_sound(&mut self, pos: Vec3, name: &str, volume: f32) {
        self.emit(
            "sound",
            Event {
                pos,
                name: name.into(),
                source: "world".into(),
                volume,
                ..Default::default()
            },
        );
    }
    pub(crate) fn npc_sound(&mut self, who: Target, name: &str, volume: f32, at: Option<Vec3>) {
        let z = self.bot(who);
        if z.hidden() {
            return;
        }
        let e = Event {
            name: name.into(),
            volume,
            id: z.id,
            style: z.kind.clone(),
            source: "world".into(),
            pos: at.unwrap_or_else(|| z.center()),
            ..Default::default()
        };
        self.emit("sound", e);
    }
    pub(crate) fn notice(&mut self, title: &str, line: &str, duration: f32) {
        self.emit(
            "notice",
            Event {
                title: title.into(),
                line: line.into(),
                duration,
                ..Default::default()
            },
        )
    }
    // Only explicitly shared cues cross the LAN. The alternate wording is
    // for an opponent's point of view; an empty variant is shared verbatim.
    fn objective_notice(&mut self, title: &str, rival: &str, line: &str, duration: f32) {
        self.emit(
            "notice",
            Event {
                source: "objective".into(),
                title: title.into(),
                text: rival.into(),
                line: line.into(),
                duration,
                ..Default::default()
            },
        );
    }
    fn objective_tip(&mut self, text: &str, rival: &str) {
        self.emit(
            "tip",
            Event {
                source: "objective".into(),
                text: text.into(),
                line: rival.into(),
                ..Default::default()
            },
        );
    }
    fn objective_sound(&mut self, name: &str, rival: &str, volume: f32) {
        self.emit(
            "sound",
            Event {
                source: "objective".into(),
                name: name.into(),
                text: rival.into(),
                volume,
                ..Default::default()
            },
        );
    }

    pub(crate) fn tip(&mut self, text: &str) {
        self.emit(
            "tip",
            Event {
                text: text.into(),
                ..Default::default()
            },
        )
    }
    pub(crate) fn beam(&mut self, a: Vec3, b: Vec3, style: &str, color: &str, gun: bool) {
        self.beam_from(a, b, style, color, gun, gun.then_some(0));
    }
    pub(crate) fn beam_from(
        &mut self,
        a: Vec3,
        b: Vec3,
        style: &str,
        color: &str,
        gun: bool,
        actor: Option<u64>,
    ) {
        self.emit(
            "beam",
            Event {
                gun,
                ..Event::ray(a, b, style, color, actor)
            },
        )
    }
    pub(crate) fn burst(&mut self, pos: Vec3, n: u32, color: &str) {
        self.emit(
            "burst",
            Event {
                pos,
                n,
                color: color.into(),
                ..Default::default()
            },
        )
    }
    pub(crate) fn ring(&mut self, pos: Vec3, r: f32, color: &str) {
        self.emit(
            "ring",
            Event {
                pos,
                r,
                color: color.into(),
                ..Default::default()
            },
        )
    }
    pub fn add_enemy(&mut self, kind: &str, pos: Vec3) -> usize {
        let mut d = data()
            .zombies
            .iter()
            .find(|z| z.id == kind)
            .expect("Tipo de inimigo")
            .clone();
        let level = if self.mode == "infinito" {
            self.mission.wave.saturating_sub(3) as f32
        } else {
            0.
        };
        let boss_scale = if d.boss {
            let duo_scale = if self.duo_garden() {
                [1.35, 1.45, 1.55][self.config.difficulty]
            } else {
                1.
            };
            0.86 * duo_scale
        } else {
            1.
        };
        let defense_block = if self.mode == "defesa" {
            garden::defense_block(self.mission.wave) as f32
        } else {
            0.
        };
        // Reinforcements grow sturdier in later blocks, with only a modest
        // increase in standard attack damage. Boss specials retain their
        // authored timing and damage so their warnings stay meaningful.
        d.damage *= 1. + 0.08 * defense_block;
        let hp = (d.hp * self.d.hp * (1. + 0.065 * level + 0.18 * defense_block) * boss_scale)
            .round();
        let id = self.id();
        let ability = 2. + self.rand() * 2.;
        let phase = self.rand() * std::f32::consts::TAU;
        let delta = self.core.pos - pos;
        self.enemies.push(Enemy {
            id,
            kind: kind.into(),
            pos: Vec3::new(pos.x, if d.fly { FLIGHT_CENTER } else { 0. }, pos.z),
            angle: delta.x.atan2(delta.z),
            hp,
            hp_max: hp,
            cd: 0.4,
            ability,
            phase,
            scale: (1. + level * 0.025).min(1.65),
            damage_at: -100.,
            d,
            ..Default::default()
        });
        self.enemies.len() - 1
    }
    pub(crate) fn target_pos(&self, target: Target) -> Vec3 {
        match target {
            Target::Player => self.player.pos,
            Target::Core => self.core.pos,
            Target::Defense(id) => self
                .defense(id)
                .map_or(Vec3::ZERO, |d| d.center().with_y(d.pos.y)),
            Target::Ally(i) => self.allies[i].pos,
            Target::Enemy(i) => self.enemies[i].pos,
        }
    }
    pub(crate) fn target_alive(&self, target: Target) -> bool {
        match target {
            Target::Player => self.player.hp > 0. && self.player.down <= 0. && !self.buried(),
            Target::Core => self.core.hp > 0.,
            Target::Defense(id) => self.defense(id).is_some_and(|d| d.hp > 0. && d.time > 0.),
            Target::Ally(i) => self.allies.get(i).is_some_and(|e| e.hp > 0. && !e.buried()),
            Target::Enemy(i) => self
                .enemies
                .get(i)
                .is_some_and(|e| e.hp > 0. && !e.buried()),
        }
    }
    pub fn finish(&mut self, won: bool, reason: impl Into<String>) {
        if self.over.is_some() {
            return;
        }
        let victory = 1000. + self.mission.remaining.ceil() * 4.;
        if won {
            self.award(victory);
        }
        self.partner_reward(won, victory);
        self.over = Some(Outcome {
            won,
            draw: false,
            reason: reason.into(),
        });
        self.result_left = RESULT_TIME;
        self.sound(if won { "win" } else { "lose" }, 1.);
    }
    pub fn hit(&mut self, index: usize, amount: f32, head: bool, source: &str) -> f32 {
        self.hit_from(index, amount, head, source, None)
    }
    pub(crate) fn hit_from(
        &mut self,
        index: usize,
        mut amount: f32,
        head: bool,
        source: &str,
        origin: Option<Vec3>,
    ) -> f32 {
        if self.over.is_some()
            || self.result_left > 0.
            || !self.enemies[index].valid()
            || self.enemies[index].spawn_protection > 0.
            || self.sheltered(self.enemies[index].pos, false)
            || amount <= 0.
        {
            return 0.;
        }
        let relentless = self.relentless(&self.enemies[index]);
        let human = self.is_partner(Target::Enemy(index));
        let from = origin.unwrap_or(self.player.pos);
        let signal = self.teams && !human && !self.hidden();
        let z = &mut self.enemies[index];
        if let Some(muzzle) = origin.filter(|_| signal) {
            z.notice_impact(muzzle, self.time);
        }
        z.damage_at = self.time;
        if source == "gun" && z.kind == "escudo" && !head && z.poison <= 0. {
            let delta = self.player.pos - z.pos;
            if z.angle.sin() * delta.x + z.angle.cos() * delta.z > 0. {
                amount *= 0.33
            }
        }
        if head {
            amount *= ballistics::critical(&self.hero.id, self.teams);
        }
        if z.marked > 0. {
            amount *= 1.22;
        }
        let armored = z.armored();
        if armored {
            if source != "dot" {
                z.gauge.absorb(from, z.pos, Vec3::new(z.angle.sin(), 0., z.angle.cos()), amount);
            }
            amount *= forms::SHELL_DAMAGE;
        }
        amount *= z.surge.received(&z.kind) * z.stance.received(&z.kind) * kits::pop_received(&z.kind, z.pop_prepare);
        amount = self.orchard_absorb(Target::Enemy(index), amount);
        let z = &mut self.enemies[index];
        let shield_before = z.shield;
        let absorbed = z.shield.min(amount);
        z.shield -= absorbed;
        amount -= absorbed;
        if amount <= 0. {
            z.hit = 0.145;
            z.show_hp = 1.2;
            self.score_shield_absorbed(Target::Enemy(index), shield_before, absorbed);
            if human {
                self.partner_hurt(Target::Enemy(index), from, 0.);
            }
            return 0.;
        }
        let actual = z.hp.min(amount);
        z.hp = (z.hp - amount).max(0.);
        if source != "dot" && !relentless {
            z.react_to_hit(self.time);
        }
        z.hit = 0.145;
        z.show_hp = 2.3;
        let dead = z.hp <= 0.;
        let (id, kind, pos, height, boss, color) = (
            z.id,
            z.kind.clone(),
            z.pos,
            z.d.height,
            z.d.boss,
            z.hero.map_or("#8cab56", |h| h.color.as_str()),
        );
        self.score_shield_absorbed(Target::Enemy(index), shield_before, absorbed);
        if source != "bot" {
            self.score_hit(Target::Player, Target::Enemy(index), actual, dead);
        }
        if dead && self.teams {
            self.enemies[index].respawn_wait = self.respawn_delay(false);
        }
        if human {
            self.partner_hurt(Target::Enemy(index), from, actual);
        }
        if armored && self.teams {
            self.credit_block(
                Target::Enemy(index),
                actual,
                (source != "dot").then_some(from),
            );
        }
        if boss && !dead {
            self.advance_boss(index);
        }
        if source == "bot" {
            if dead {
                self.on_kill();
                self.burst(pos + Vec3::Y, 9, color);
            }
            return actual;
        }
        self.stats.damage += actual;
        if matches!(source, "gun" | "blast") {
            if self.hero.id == "hortela" {
                self.player.hp = (self.player.hp + actual * MINT_DRAIN).min(self.player.hp_max)
            }
            self.player.hit = 0.15;
            self.player.hit_head = head;
            self.player.hit_kill = dead;
        }
        if source != "turret" {
            self.surge_hit(
                Target::Player,
                Target::Enemy(index),
                actual,
                matches!(source, "gun" | "blast"),
            );
        }
        self.emit(
            "damage",
            Event {
                pos: pos + Vec3::Y * height * 0.92,
                id,
                value: amount,
                head,
                kill: dead,
                source: source.into(),
                ..Default::default()
            },
        );
        if dead {
            self.stats.kills += 1;
            *self.stats.types.entry(kind.clone()).or_default() += 1;
            if boss {
                self.stats.bosses += 1
            }
            if head {
                self.stats.heads += 1
            }
            self.player.streak = if self.player.combo > 0. {
                self.player.streak + 1
            } else {
                1
            };
            self.player.combo = 3.5;
            self.stats.best_combo = self.stats.best_combo.max(self.player.streak);
            self.award(
                (if boss { 750. } else { 85. })
                    + if head { 40. } else { 0. }
                    + self.player.streak.saturating_sub(1).min(10) as f32 * 12.,
            );
            self.player.hp = (self.player.hp + self.player.siphon).min(self.player.hp_max);
            self.emit(
                "kill",
                Event {
                    name: kind,
                    pos: pos + Vec3::Y * height * 0.6,
                    head,
                    streak: self.player.streak,
                    ..Default::default()
                },
            );
            self.on_kill();
        }
        actual
    }
    pub(crate) fn harm(&mut self, target: Target, amount: f32, from: Vec3, ice: bool) {
        if let Target::Defense(id) = target {
            self.damage_defense(id, amount * self.d.damage);
            return;
        }
        if self.over.is_some() || self.result_left > 0. || self.mode == "treino" {
            return;
        }
        if self.duo_garden() && target == Target::Ally(0) {
            self.harm_partner(target, amount, from, ice);
            return;
        }
        let amount = amount * self.d.damage;
        if target == Target::Core {
            if self.mode != "defesa" {
                return;
            }
            self.core.hp = (self.core.hp - amount).max(0.);
            self.mission.pressure += amount / self.core.hp_max * 1.6;
            self.core.hit = 0.35;
            self.sound("core", 0.58);
            if self.core.hp <= 0. {
                self.finish(false, "O broto foi destruído.")
            }
            return;
        }
        if self.buried() || self.sheltered(self.player.pos, true) {
            return;
        }
        let armored = self.armored();
        let amount = if armored {
            amount * forms::SHELL_DAMAGE
        } else {
            amount
        };
        let p = &mut self.player;
        if p.invulnerable > 0. || p.spawn_protection > 0. || p.down > 0. {
            return;
        }
        if armored {
            p.gauge.absorb(from, p.pos, direction(p.yaw, 0.), amount / forms::SHELL_DAMAGE);
        }
        let amount = if p.marked > 0. { amount * 1.22 } else { amount };
        let amount = amount
            * p.surge.received(&self.hero.id)
            * p.stance.received(&self.hero.id)
            * kits::pop_received(&self.hero.id, p.pop_prepare);
        let amount = self.orchard_absorb(Target::Player, amount);
        let p = &mut self.player;
        let hp_before = p.hp;
        let shield_before = p.shield;
        let absorbed = p.shield.min(amount);
        p.shield -= absorbed;
        p.hp = (p.hp - amount + absorbed).max(0.);
        p.hurt = 0.48;
        p.since_damage = 0.;
        if ice {
            p.conditions.ice_until = self.time + 2.4;
            p.slow = 2.4
        }
        let lost = (hp_before - p.hp).max(0.);
        if self.mode == "defesa" {
            self.mission.pressure += lost / p.hp_max;
        }
        self.score_shield_absorbed(Target::Player, shield_before, absorbed);
        if armored {
            self.credit_block(
                Target::Player,
                lost,
                Some(from),
            );
        }
        self.emit(
            "hurt",
            Event {
                pos: from,
                value: lost,
                absorbed: absorbed == amount,
                ..Default::default()
            },
        );
        if self.player.hp <= 0. {
            if self.teams || self.duo_garden() {
                self.down()
            } else if self.mode == "infinito" {
                self.finish(
                    false,
                    format!("Sua última defesa foi na onda {}.", self.mission.wave),
                )
            } else {
                self.finish(false, "A horda derrubou você.")
            }
        }
    }
    pub fn reload(&mut self) {
        let p = &mut self.player;
        if p.reload > 0. || p.ammo >= p.clip || self.mode == "treino" {
            return;
        }
        p.burst = 0;
        p.reload = p.reload_time;
        self.sound("reload", 1.);
    }
    fn move_player(&mut self, dt: f32, i: &Input) {
        let enemy_base = self.base_index(false);
        let buried = self.buried();
        let armored = self.armored();
        let boost =
            self.hero.id == "pitaya" && self.player.bonus_time > 0.;
        let orchid = self.hero.id == "orquidea";
        let locked = self.vanguard_locked(0);
        let aiming = i.aim && self.uses_zoom();
        let p = &mut self.player;
        p.turn_from_keys(i, dt);
        let rooted = p.pop_prepare > 0. || p.stance.active() || locked;
        let towing = p.tow_target.is_some() && p.tow_left > 0.;
        let mag = if rooted || towing {
            0.
        } else {
            i.side.hypot(i.forward)
        };
        let movement = Vec3::new(
            p.yaw.cos() * i.side + p.yaw.sin() * i.forward,
            0.,
            p.yaw.sin() * i.side - p.yaw.cos() * i.forward,
        ) / mag.max(1.);
        let movement = if rooted || towing {
            Vec3::ZERO
        } else {
            movement
        };
        let run = !buried
            && !rooted
            && !towing
            && i.sprint
            && mag > 0.1
            && !i.fire
            && !aiming
            && !p.swing.active();
        p.sprint += (if run { 1. } else { 0. } - p.sprint) * (dt * 11.).min(1.);
        p.move_amount += (mag.min(1.) - p.move_amount) * (dt * 15.).min(1.);
        let previous_aim = p.aim;
        p.aim += (if !buried && aiming && p.reload <= 0. {
            1.
        } else {
            0.
        } - p.aim)
            * (dt * 17.).min(1.);
        let focused = previous_aim < 0.60 && p.aim >= 0.60;
        let speed = if buried {
            p.speed * forms::TUNNEL_SPEED
        } else {
            p.speed
                * movement::WALK_PACE
                * (if armored { forms::SHELL_SPEED } else { 1. })
                * p.surge.speed(&self.hero.id, armored)
                * (1. + 0.48 * p.sprint)
                * (1. - 0.29 * p.aim)
                * (if p.slow > 0. { 0.58 } else { 1. })
                * (if boost || p.team_boost > 0. { 1.4 } else { 1. })
        };
        let dash = !buried && !rooted && !towing && i.dash && p.dash_cd <= 0.;
        if dash {
            p.dash_direction = targeting::dash_direction(p.yaw, i.forward, i.side);
            p.dash = targeting::DASH_SECONDS;
            p.dash_cd = 3.8 * p.cooldown;
            p.invulnerable = 0.31;
            p.slow = 0.;
            p.conditions.clear_movement();
            if orchid {
                p.bonus_time = 0.;
            }
        }
        let jump = !buried && !rooted && !towing && i.jump && p.grounded;
        if jump {
            p.vy = 8.75;
            p.grounded = false
        }
        let old_pos = p.pos;
        let grounded = p.grounded;
        let displacement = if p.dash > 0. {
            p.dash_direction * dt * targeting::DASH_SPEED
        } else {
            movement * dt * speed
        };
        if buried || p.spawn_protection > 0. {
            p.impulse = Impulse::default();
        }
        let shift = p.impulse.advance(dt);
        if shift != Vec3::ZERO {
            self.world.move_player_step(&mut p.pos, shift, enemy_base, grounded);
        }
        // Evaluate the cable from the actual position after any impulse.
        // The same swept solver produced the preview, including the rise.
        let p = &self.player;
        let aerial = towing && p.tide.airborne();
        let tow_dt = dt.min(p.tow_left);
        let tow_end = if towing {
            self.tide_move(
                Target::Player,
                p.pos,
                p.tide.step(p.pos, p.tow_left, dt),
                p.tide.anchor(),
                aerial,
            )
        } else {
            None
        };
        let p = &mut self.player;
        let walk_start = p.pos;
        let gravity_dt = if let Some(end) = tow_end {
            if aerial {
                p.vy = (end.y - p.pos.y) / tow_dt.max(0.0001);
                p.grounded = false;
            }
            p.pos = end;
            if aerial {
                (dt - tow_dt).max(0.)
            } else {
                dt
            }
        } else {
            if aerial {
                p.vy = 0.;
            }
            if !towing {
                self.world
                    .move_player_step(&mut p.pos, displacement, enemy_base, grounded);
            }
            dt
        };
        let mut landing_speed = 0.;
        if gravity_dt > 0. {
            let y = p.pos.y;
            p.vy -= 23. * gravity_dt;
            if orchid {
                if p.dash > 0. {
                    p.glide = 0.;
                } else if i.jump_held && !p.grounded && p.vy < 0. {
                    p.vy = p.vy.max(-kits::ORCHID_FALL);
                    p.glide = (p.glide + dt * 5.).min(1.);
                } else {
                    p.glide = (p.glide - dt * 6.).max(0.);
                }
            }
            p.pos.y += gravity_dt * p.vy;
            if p.vy > 0. {
                let ceiling = ceiling_height(&self.world.obstacles, p.pos, PLAYER_RADIUS, 1.8, y);
                if p.pos.y > ceiling {
                    p.pos.y = ceiling;
                    p.vy = 0.;
                }
            }
            let floor = self.world.support_below(p.pos, PLAYER_RADIUS, y);
            p.grounded = p.pos.y <= floor;
            if p.grounded {
                if !grounded && p.vy < -3. && !buried && !towing {
                    landing_speed = -p.vy;
                }
                p.pos.y = floor;
                p.vy = 0.;
                p.glide = 0.;
                if orchid {
                    p.bonus_time = 0.;
                }
            }
        }
        // Feet follow each riser exactly. Ease the shared view and firing
        // origin together, including on the way down, without moving the body.
        if grounded && p.grounded {
            p.step_offset = (p.step_offset + old_pos.y - p.pos.y).clamp(-0.28, 0.28);
        }
        p.step_offset *= (-15. * dt).exp();
        if towing {
            p.tow_left = (p.tow_left - dt).max(0.);
            if p.tow_left <= 0.000001
                || tow_end.is_none()
                || (!aerial && (!p.grounded || dist(p.pos, p.tow_target.unwrap()) < 0.12))
                || p.pos.distance(old_pos) < dt * 0.20
            {
                p.clear_cable();
                p.next_shot = p.next_shot.max(0.12);
            }
        }
        p.velocity = (p.pos - old_pos) / dt;
        let old = p.steps;
        if mag > 0.2 && grounded && p.grounded && p.dash <= 0. && !buried {
            p.steps += dist(walk_start, p.pos) * 0.39;
        }
        let step = old.floor() != p.steps.floor();
        if focused {
            self.sound("aim", 0.38);
        }
        if dash {
            self.player_noise(14.);
            self.sound("dash", 1.)
        }
        if jump {
            self.player_noise(8.);
            self.sound("jump", 0.55)
        }
        if landing_speed > 0. {
            self.sound("land", (landing_speed * 0.067).min(0.85));
        }
        if step {
            self.player_noise(if run {
                13.
            } else if aiming {
                5.5
            } else {
                8.
            });
            self.sound("step", 0.24)
        }
    }
    fn update_player(&mut self, dt: f32, i: &Input) {
        self.slip_cue();
        self.player.jump_held = i.jump_held || i.jump;
        self.control_player(dt, i);
        if self.result_left <= 0. && self.over.is_none() {
            self.tick_trace(dt, self.player.swing.active());
            self.lay_trail(Target::Player);
        }
    }
    fn control_player(&mut self, dt: f32, i: &Input) {
        self.tick_surge(Target::Player, dt);
        if self.over.is_some() {
            return;
        }
        let underground = self.buried();
        let p = &mut self.player;
        p.power_alt = i.power_alt || i.aim;
        if i.cancel_fire {
            p.draw = 0.;
        }
        countdown(
            &mut [
                &mut p.power_cd,
                &mut p.pull_left,
                &mut p.dash_cd,
                &mut p.dash,
                &mut p.invulnerable,
                &mut p.spawn_protection,
                &mut p.team_boost,
                &mut p.marked,
                &mut p.slow,
                &mut p.hurt,
                &mut p.hit,
                &mut p.combo,
                &mut p.bonus_time,
                &mut p.ice_guard,
                &mut self.core.hit,
            ],
            dt,
        );
        p.skill = (p.skill - 2.7 * dt).max(0.);
        p.kick = (p.kick - 7.5 * dt).max(0.);
        p.since_damage += dt;
        if p.since_damage > 6.5 {
            p.hp = (p.hp + dt * 3.25).min(p.hp_max)
        }
        if p.shield_time > 0. {
            p.shield_time -= dt;
            if p.shield_time <= 0. {
                p.shield = p.shield.min(p.wave_shield)
            }
        }
        let loaded = self.weapon_clock(dt, i.fire);
        if underground && !self.returning() && (i.power || self.player.bonus_time <= 0.) {
            self.leave_tunnel();
        }
        if loaded {
            self.sound("loaded", 0.65)
        }
        if self.mode == "treino" {
            if i.next_target != 0 {
                let n = data().zombies.len() as i32;
                self.train(
                    (self.mission.training_index as i32 + i.next_target).rem_euclid(n) as usize,
                );
            }
            if i.target_move {
                self.mission.moving = !self.mission.moving;
                self.train(self.mission.training_index)
            }
        } else if self.mode == "defesa" && !underground {
            self.garden_input(i);
        }
        self.tick_player_pop(dt);
        if self.result_left > 0. {
            return;
        }
        if self.returning() {
            self.advance_return(dt);
            return;
        }
        self.update_stance(dt, i);
        self.move_player(dt, i);
        self.control_shield(i);
        if self.hero.id == "hortela" {
            self.control_mint(i);
        }
        if self.hero.id == "dioneia" && self.player.stance.active() {
            return;
        }
        if i.reload {
            self.reload()
        }
        if self.sheltered(self.player.pos, true) {
            self.player.spawn_protection = self.player.spawn_protection.max(0.12);
            self.player.burst = 0;
            self.player.draw = 0.;
            self.player.swing = Swing::default();
            return;
        }
        if i.power && !underground && self.repeat_name().is_some() {
            self.repeat_power();
            if self.result_left > 0. { return; }
        } else if i.power && !underground && self.return_window() > 0. {
            self.start_return();
        } else if i.power
            && !underground
            && !self.vanguard_locked(0)
            && self.player.power_cd <= 0.
            && self.player.pop_prepare <= 0.
            && self.player.tow_target.is_none()
        {
            self.use_power();
            if self.result_left > 0. {
                return;
            }
        }
        self.collect_pickups();
        if self.buried() || self.player.pop_prepare > 0. || self.player.tow_target.is_some() || self.vanguard_locked(0) {
            return;
        }
        if i.surge && !underground {
            self.player_surge();
            if self.over.is_some() {
                return;
            }
        }
        if self.player.pop_prepare <= 0. {
            self.primary_fire(dt, i.fire && !i.cancel_fire);
        }
    }
    fn weapon_clock(&mut self, dt: f32, fire: bool) -> bool {
        let p = &mut self.player;
        p.next_shot = (p.next_shot - dt).max(-dt);
        p.spin = (p.spin
            + if fire && p.reload <= 0. {
                1.85 * dt
            } else {
                -2.6 * dt
            })
        .clamp(0., 1.);
        let mut loaded = false;
        if p.reload > 0. {
            let reload_speed =
                if p.surge.active() && self.hero.id == "bomba" {
                    2.
                } else {
                    1.
                };
            p.reload = (p.reload - dt * reload_speed).max(0.);
            if p.reload <= 0. {
                p.ammo = p.clip;
                loaded = true
            }
        }
        loaded
    }
    fn primary_fire(&mut self, dt: f32, fire: bool) {
        if let Some(m) = melee(&self.hero.id) {
            self.swing_step(dt, fire, m);
            return;
        }
        // Only a release looses an arrow. Silvo can wait at full draw while aiming.
        let mut firing = fire;
        if self.hero.id == "arqueiro" {
            let p = &mut self.player;
            if p.reload > 0. || p.dash > 0. || p.ammo == 0 || p.next_shot > 0. {
                p.draw = 0.;
            } else if fire {
                p.draw = (p.draw + dt / p.surge.bow_draw()).min(1.);
            }
            firing = !fire && p.draw > 0.;
        }
        let p = &self.player;
        if (firing || p.burst > 0) && p.reload <= 0. && p.next_shot <= 0. && p.dash <= 0. {
            if p.ammo > 0 {
                self.player.spawn_protection = 0.;
                let radius = if matches!(
                    self.hero.id.as_str(),
                    "melancia" | "bomba" | "bambu" | "mergulhador" | "arqueiro" | "coco"
                ) {
                    30.
                } else {
                    23.
                };
                if self.result_left <= 0. {
                    self.player_noise(radius);
                }
                self.shoot();
                self.player.draw = 0.;
            } else {
                self.reload()
            }
        }
        if self.player.ammo == 0 && self.player.reload <= 0. && self.player.next_shot < 0.18 {
            self.reload()
        }
    }

    fn collect_pickups(&mut self) {
        let buried = self.buried();
        let p = &mut self.player;
        let mut healing = Vec::new();
        for pickup in &mut self.pickups {
            if !buried && p.hp < p.hp_max && pickup.reachable(p.pos, &self.world.obstacles) {
                pickup.cool = 24.;
                let amount = (p.hp_max - p.hp).min(50.);
                p.hp += amount;
                healing.push(amount);
            }
        }
        for amount in healing {
            self.sound("heal", 1.);
            self.emit(
                "heal",
                Event {
                    value: amount.ceil(),
                    ..Default::default()
                },
            )
        }
    }
    pub fn step(&mut self, dt: f32, input: &Input) {
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        if self.result_left > 0. {
            self.play_result(dt, input);
            self.result_left = (self.result_left - dt.min(0.25)).max(0.);
            if self.result_left < 0.00001 {
                self.result_left = 0.;
            }
            if self.result_left == 0. && self.over.is_none() {
                let c = &self.mission.cart;
                self.start_escort(!c.attacking, Some(c.result()));
            }
            return;
        }
        if self.over.is_some() || self.choices.is_some() {
            return;
        }
        // Stable collision and combat even when rendering momentarily stalls.
        let mut remaining = dt.min(0.25);
        let mut input = input.clone();
        while remaining > 0.00001
            && self.result_left == 0.
            && self.over.is_none()
            && self.choices.is_none()
        {
            let tick = remaining.min(1. / 45.);
            remaining -= tick;
            self.time += tick;
            if self.mission.cart.countdown > 0. {
                self.escort_countdown(tick, &input);
                // Do not carry a button press across the countdown boundary.
                input = Input::default();
                continue;
            }
            self.advance_impulses(tick);
            self.begin_gait_tick();
            self.expire_noise();
            // Pickups belong to the arena, even during respawn or spectator play.
            for pickup in &mut self.pickups {
                pickup.cool = (pickup.cool - tick).max(0.);
            }
            self.advance_gauges(tick);
            self.update_humans(tick, &input);
            // A kill in any phase can end the match. The following phases
            // must not heal, score or destroy a defence after that decision.
            if self.result_left <= 0. {
                self.tick_orchard(tick);
            }
            if self.result_left <= 0. {
                self.tick_vanguard(tick);
            }
            if self.result_left <= 0. {
                self.tick_artifacts(tick);
            }
            if self.result_left <= 0. {
                self.update_defenses(tick);
            }
            if self.result_left <= 0. {
                self.update_projectiles(tick);
            }
            if self.result_left <= 0. {
                self.update_areas(tick);
            }
            if self.result_left <= 0. {
                self.update_sentry(tick);
            }
            if self.partner_id.is_some() && self.result_left <= 0. {
                self.tick_partner_burn(tick);
            }
            if !self.teams && self.result_left <= 0. {
                self.update_enemies(tick);
            }
            if self.result_left <= 0. {
                if self.teams {
                    self.update_teams(tick)
                } else {
                    self.update_mission(tick)
                }
            }
            self.remove_spent_defenses();
            if !self.teams {
                for z in &mut self.enemies {
                    if z.hp <= 0. {
                        z.death += tick
                    }
                }
                self.enemies.retain(|z| z.hp > 0. || z.death <= 0.49);
            }
            if self.mode != "treino" || self.mission.moving {
                self.resolve_crowd();
            }
            self.keep_bases();
            self.settle_ground_bots(tick);
            self.finish_gait_tick(tick);
            // One press, even if a long frame has multiple physics steps.
            input.clear_edges();
        }
    }
}

#[cfg(test)]
mod damage_tests;
#[cfg(test)]
mod tactical_tests;
