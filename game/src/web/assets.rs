//! Compressed assets delivered by the browser before the next scene is built.
//! Scenery downloads are bounded to the two most recently requested maps.
use crate::app::App;
use broto_cast::{Model, PLANT_IDS, UNDEAD_WEAPON_IDS, ZOMBIE_IDS};
use std::{cell::RefCell, collections::HashMap};

const COVER: &str = "assets/cover.bin";

#[derive(Default)]
struct MapFiles {
    id: String,
    files: HashMap<String, Vec<u8>>,
}

#[derive(Default)]
struct Cache {
    cast: HashMap<String, Vec<u8>>,
    maps: Vec<MapFiles>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
}

fn actor_path(id: &str) -> String {
    if PLANT_IDS.contains(&id) {
        format!("cast/assets/plant-{id}.bin.gz")
    } else if ZOMBIE_IDS.contains(&id) {
        format!("cast/assets/zombie-{id}.bin.gz")
    } else {
        "cast/assets/zombie-marujo.bin.gz".into()
    }
}

fn weapon_path(id: &str) -> Option<String> {
    if id == "dioneia" {
        None
    } else if PLANT_IDS.contains(&id) {
        Some(format!("cast/assets/weapon-{id}.bin.gz"))
    } else if UNDEAD_WEAPON_IDS.contains(&id) {
        Some(format!("cast/assets/undead-{id}.bin.gz"))
    } else {
        Some("cast/assets/undead-marujo.bin.gz".into())
    }
}

fn world_path(id: &str) -> String {
    format!("stage/assets/{id}.gz")
}

fn ambient_path(id: &str) -> String {
    format!("stage/assets/ambient/{id}.rg.gz")
}

fn bounce_path(id: &str) -> Option<String> {
    match id {
        "neon" | "fungos" | "vulcao" | "defesa-neon" | "defesa-fungos"
        | "arena-neon" | "arena-fungos" | "arena-vulcao" | "arena-longa-vulcao"
        | "arena-longa-fungos" => Some(format!("stage/assets/ambient/{id}.rgb.gz")),
        _ => None,
    }
}

fn map_paths(id: &str) -> impl Iterator<Item = String> {
    std::iter::once(world_path(id))
        .chain((id != "sala").then(|| ambient_path(id)))
        .chain(bounce_path(id))
}

impl Cache {
    fn select_map(&mut self, id: &str) -> &MapFiles {
        // The last entry is the active map. Preserve one recent map for
        // toggling between the home screen, setup and gameplay.
        if self.maps.last().is_none_or(|map| map.id != id) {
            if let Some(index) = self.maps.iter().position(|map| map.id == id) {
                let map = self.maps.remove(index);
                self.maps.push(map);
            } else {
                if self.maps.len() == 2 {
                    self.maps.remove(0);
                }
                self.maps.push(MapFiles {
                    id: id.into(),
                    ..Default::default()
                });
            }
        }
        self.maps.last().unwrap()
    }
}

/// Assets still missing for the next frame, including any actors that may
/// appear during the simulation step before the scene renders.
pub fn required(app: &App) -> Vec<String> {
    let (id, actors, weapon) = if let Some(game) = &app.game {
        let mut actors = vec![game.hero.id.as_str()];
        actors.extend(
            game.enemies
                .iter()
                .chain(&game.allies)
                .map(|z| z.kind.as_str()),
        );
        actors.extend(game.defenses.iter().filter_map(|d| d.bloom_hero()));
        if !game.teams {
            // Training allows cycling targets during the step; waves and
            // boss reinforcements select and spawn enemies in the same step.
            actors.extend(ZOMBIE_IDS);
        }
        (game.world.id.as_str(), actors, weapon_path(&game.hero.id))
    } else {
        let plan = app.menu.backdrop(&app.profile);
        (plan.map, plan.figures.iter().map(|f| f.id).collect(), None)
    };

    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let map = cache.select_map(id);
        let mut paths: Vec<_> = map_paths(id)
            .filter(|path| !map.files.contains_key(path))
            .collect();
        paths.extend(
            actors
                .into_iter()
                .map(actor_path)
                .chain(weapon)
                .filter(|path| !cache.cast.contains_key(path)),
        );
        paths.sort_unstable();
        paths.dedup();
        paths
    })
}

pub fn cover_ready() -> bool {
    broto_sim::cover_ready()
}

/// Called after the browser validates the downloaded file against the manifest.
pub fn supply(path: &str, bytes: Vec<u8>) -> Result<(), String> {
    if path == COVER {
        return broto_sim::supply_cover(bytes);
    }
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Err(format!("Invalid gzip for {path}"));
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if path.starts_with("cast/assets/") {
            let valid_actor = PLANT_IDS
                .into_iter()
                .chain(ZOMBIE_IDS)
                .any(|id| actor_path(id) == path);
            let valid_weapon = PLANT_IDS
                .into_iter()
                .chain(UNDEAD_WEAPON_IDS)
                .filter_map(weapon_path)
                .any(|name| name == path);
            if valid_actor || valid_weapon {
                cache.cast.insert(path.into(), bytes);
                return Ok(());
            }
        } else if path.starts_with("stage/assets/") {
            if let Some(map) = cache
                .maps
                .iter_mut()
                .find(|map| map_paths(&map.id).any(|name| name == path))
            {
                map.files.insert(path.into(), bytes);
                return Ok(());
            }
            // A download may finish after its map has been evicted.
            if broto_sim::data()
                .arenas()
                .any(|map| map_paths(&map.id).any(|name| name == path))
            {
                return Ok(());
            }
        }
        Err(format!("Unknown asset {path}"))
    })
}

fn cast_file<T>(path: &str, decode: impl FnOnce(&[u8]) -> T) -> T {
    CACHE.with(|cache| {
        let cache = cache.borrow();
        decode(
            cache
                .cast
                .get(path)
                .unwrap_or_else(|| panic!("Missing asset {path}")),
        )
    })
}

fn map_file<T>(id: &str, path: &str, decode: impl FnOnce(&[u8]) -> T) -> T {
    CACHE.with(|cache| {
        let cache = cache.borrow();
        let bytes = cache
            .maps
            .iter()
            .find(|map| map.id == id)
            .and_then(|map| map.files.get(path))
            .unwrap_or_else(|| panic!("Missing asset {path}"));
        decode(bytes)
    })
}

pub fn actor(id: &str) -> Model {
    cast_file(&actor_path(id), broto_cast::unpack)
}

pub fn weapon(id: &str) -> Option<Model> {
    weapon_path(id).map(|path| cast_file(&path, broto_cast::unpack))
}

pub fn world(id: &str) -> broto_stage::World {
    map_file(id, &world_path(id), broto_stage::decode)
}

pub fn ambient(id: &str, size: [i32; 3]) -> Vec<u8> {
    map_file(id, &ambient_path(id), |bytes| {
        broto_stage::decode_volume(bytes, size, 2)
    })
}

pub fn bounce(id: &str, size: [i32; 3]) -> Option<Vec<u8>> {
    bounce_path(id).map(|path| {
        map_file(id, &path, |bytes| {
            broto_stage::decode_volume(bytes, size, 3)
        })
    })
}
