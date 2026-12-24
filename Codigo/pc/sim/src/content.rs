use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize)]
pub struct Mode {
    pub id: String,
    pub name: String,
    pub short: String,
    pub goal: String,
    pub text: String,
    pub icon: String,
    #[serde(default)]
    pub teams: bool,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Hero {
    pub id: String,
    pub name: String,
    pub identity: String,
    pub role: String,
    pub color: String,
    pub hp: f32,
    pub speed: f32,
    pub ammo: u32,
    pub reload: f32,
    pub rate: f32,
    pub damage: f32,
    pub spread: f32,
    pub kick: f32,
    pub weapon: String,
    pub text: String,
    pub skill: String,
    pub power: String,
    pub cool: f32,
    pub icon: String,
}
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct EnemyDef {
    pub id: String,
    pub name: String,
    pub identity: String,
    pub role: String,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub height: f32,
    pub radius: f32,
    pub info: String,
    pub range: f32,
    pub interval: f32,
    pub windup: f32,
    #[serde(default)]
    pub shot: Option<String>,
    #[serde(default)]
    pub boss: bool,
    #[serde(default)]
    pub fly: bool,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Perk {
    pub id: String,
    pub name: String,
    pub text: String,
    pub icon: String,
    pub color: String,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Difficulty {
    pub name: String,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub pace: f32,
    pub score: f32,
}
// Only the combat stats carry over from the former hard setting.
// Keep the selected grade's label, rewards and wave pacing intact.
pub(super) fn solo_team_difficulty(level: usize) -> &'static Difficulty {
    static LEVELS: OnceLock<[Difficulty; 3]> = OnceLock::new();
    &LEVELS.get_or_init(|| {
        let levels = &data().difficulties;
        let hard = &levels[2];
        std::array::from_fn(|i| Difficulty {
            hp: hard.hp,
            speed: hard.speed,
            damage: hard.damage,
            ..levels[i].clone()
        })
    })[level]
}
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Obstacle {
    pub x: f32,
    pub z: f32,
    pub w: f32,
    pub d: f32,
    pub h: f32,
    #[serde(default)]
    pub base: f32,
    /// Mesh for shots and sight. Walking still uses the solid footprint.
    #[serde(default)]
    pub shape: u16,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Room {
    pub name: String,
    pub x: f32,
    pub z: f32,
    pub w: f32,
    pub d: f32,
    pub entries: Vec<[f32; 2]>,
}
fn arena_half() -> [f32; 2] {
    [24., 24.]
}
#[derive(Debug, Clone, Deserialize)]
pub struct Map {
    #[serde(default = "arena_half")]
    pub half: [f32; 2],
    /// Centres of the two sheltered respawn rooms, west to east.
    #[serde(default)]
    pub bases: Option<[Room; 2]>,
    pub id: String,
    pub name: String,
    pub description: String,
    pub accent: String,
    pub obstacles: Vec<Obstacle>,
    /// Static obstacle indices for the solid stairs and raised floors.
    #[serde(default)]
    pub walkable: Vec<usize>,
    pub spawns: Vec<[f32; 2]>,
    pub pickups: Vec<[f32; 2]>,
    pub zones: Vec<[f32; 2]>,
    #[serde(default)]
    pub rooms: Vec<Room>,
}
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    #[serde(rename = "Ataque")]
    Attack,
    #[serde(rename = "Defesa")]
    Defense,
    #[serde(rename = "Suporte")]
    Support,
    #[serde(skip)]
    Opponents,
}
impl Category {
    pub fn of(id: &str) -> Self {
        data()
            .categories
            .get(id)
            .copied()
            .unwrap_or(Self::Opponents)
    }
}
#[derive(Debug, Deserialize)]
pub struct Garden {
    pub map: Map,
    pub core: [f32; 2],
    pub beds: [[f32; 2]; 5],
    pub spawn: [f32; 2],
    pub home: [f32; 2],
    /// Ordered routes from each corresponding map spawn to the core.
    #[serde(default)]
    pub lanes: Vec<Vec<[f32; 2]>>,
}

#[derive(Debug, Deserialize)]
pub struct Route {
    pub start: [f32; 2],
    pub legs: [Vec<[f32; 2]>; 3],
}
#[derive(Debug, Deserialize)]
pub struct Data {
    pub arenas_by_team: std::collections::BTreeMap<String, Map>,
    pub routes: std::collections::BTreeMap<String, Route>,
    pub categories: std::collections::BTreeMap<String, Category>,
    pub modes: Vec<Mode>,
    pub plants: Vec<Hero>,
    pub fighters: Vec<Hero>,
    pub zombies: Vec<EnemyDef>,
    pub perks: Vec<Perk>,
    pub difficulties: Vec<Difficulty>,
    pub maps: Vec<Map>,
    pub gardens: std::collections::BTreeMap<String, Garden>,
    #[serde(default)]
    pub escorts: std::collections::BTreeMap<String, Map>,
}
impl Data {
    /// Whether this catalogue offers the requested map for a playable mode.
    pub fn supports(&self, mode: &str, map: &str) -> bool {
        self.modes.iter().any(|m| m.id == mode)
            && self.maps.iter().any(|m| m.id == map)
            && (mode != "defesa" || self.gardens.contains_key(map))
    }

    /// Menu previews and playable levels always refer to the same layout.
    pub fn arena<'a>(&'a self, base: &'a Map, mode: &Mode) -> &'a Map {
        if mode.id == "escolta" {
            self.escorts
                .get(&base.id)
                .unwrap_or_else(|| &self.arenas_by_team[&base.id])
        } else if mode.teams {
            &self.arenas_by_team[&base.id]
        } else if mode.id == "defesa" {
            &self
                .gardens
                .get(&base.id)
                .unwrap_or_else(|| &self.gardens["vila"])
                .map
        } else {
            base
        }
    }
    pub fn arenas(&self) -> impl Iterator<Item = &Map> {
        self.maps
            .iter()
            .chain(self.gardens.values().map(|g| &g.map))
            .chain(self.arenas_by_team.values())
            .chain(self.escorts.values())
    }
}
static DATA: OnceLock<Data> = OnceLock::new();
pub fn data() -> &'static Data {
    DATA.get_or_init(|| {
        let data = serde_json::from_str(include_str!("../../assets/data.json"))
            .expect("Dados internos do jogo");
        #[cfg(target_arch = "wasm32")]
        let data = {
            let mut data = data;
            crate::demo::restrict(&mut data);
            data
        };
        data
    })
}

#[test]
fn roster_names_are_unique_and_identical_across_modes() {
    let db = data();
    let mut names = std::collections::HashSet::new();
    for (name, identity) in db
        .plants
        .iter()
        .map(|hero| (&hero.name, &hero.identity))
        .chain(db.zombies.iter().map(|z| (&z.name, &z.identity)))
    {
        assert!(!identity.is_empty() && !name.is_empty() && name != identity);
        assert!(names.insert(name.to_lowercase()), "{name}");
    }
    for hero in &db.fighters {
        let wave = db.zombies.iter().find(|z| z.id == hero.id).unwrap();
        assert_eq!(hero.name, wave.name);
        assert_eq!(hero.identity, wave.identity);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn native_catalogue_and_legacy_mode_fallback() {
    let db = data();
    let ids: Vec<_> = db.modes.iter().map(|mode| mode.id.as_str()).collect();
    assert_eq!(
        ids,
        ["defesa", "infinito", "colheita", "escolta", "treino", "equipes", "dominio"]
    );
    for id in ["conquista", "chefes", "tempo"] {
        let config = crate::Config {
            mode: id.into(),
            ..Default::default()
        };
        assert!(!config.valid_for_lan(), "{id}");
        let game = crate::Game::new(config, 19);
        assert_eq!(game.mode, "defesa", "{id}");
        assert_eq!(game.config.mode, "defesa", "{id}");
        assert_eq!(game.rules.id, "defesa", "{id}");
    }
    for id in ["almirante", "sucata", "matriarca", "faroleiro"] {
        assert!(db.zombies.iter().any(|z| z.id == id && z.boss), "{id}");
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn defense_catalogue_filters_maps_and_normalizes_old_selection() {
    let db = data();
    let supported: Vec<_> = db
        .maps
        .iter()
        .filter(|m| db.supports("defesa", &m.id))
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(supported.len(), 6);
    for id in ["vila", "neve", "neon", "farol", "ruinas", "fungos"] {
        assert!(supported.contains(&id), "{id}");
    }
    for mode in db.modes.iter().filter(|m| m.id != "defesa") {
        assert!(db.maps.iter().all(|map| db.supports(&mode.id, &map.id)));
    }
    let mode = db.modes.iter().find(|m| m.id == "defesa").unwrap();
    for base in db.maps.iter().filter(|m| !db.supports("defesa", &m.id)) {
        let config = crate::Config {
            mode: mode.id.clone(),
            map: base.id.clone(),
            ..Default::default()
        };
        assert!(!config.valid_for_lan());
        assert_eq!(db.arena(base, mode).id, "defesa-vila");
        let game = crate::Game::new(config, 19);
        assert_eq!(game.config.map, "vila");
        assert_eq!(game.world.id, "defesa-vila");
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn playable_roster_contains_each_current_character() {
    let db = data();
    assert_eq!(db.plants.len(), 17);
    assert_eq!(db.fighters.len(), 13);
    assert_eq!(db.zombies.len(), 25);
    for id in ["caju", "carambola", "roma", "cafe"] {
        assert!(!db.plants.iter().any(|h| h.id == id));
        assert!(!db.categories.contains_key(id));
    }
}
