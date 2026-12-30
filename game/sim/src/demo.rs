//! The browser preview exposes a deliberately small playable catalogue.
//! Native builds keep the complete data and their existing defaults.
use crate::{Config, Data};

pub const PLANTS: [&str; 6] = ["milho", "abacaxi", "hortela", "lirio", "bambu", "orquidea"];
pub const FIGHTERS: [&str; 6] = [
    "ferreiro",
    "marujo",
    "mergulhador",
    "medico",
    "cartografo",
    "ninja",
];
pub const MODES: [&str; 3] = ["equipes", "defesa", "escolta"];
pub const MAPS: [&str; 2] = ["vila", "neve"];

/// Both team modes share the short arena. Guardiões uses its own authored
/// garden, preserving the six beds, wave lanes and protected core.
pub fn map_allowed(mode: &str, map: &str) -> bool {
    map == "vila" || (map == "neve" && matches!(mode, "equipes" | "escolta"))
}

pub(super) fn initial_config() -> Config {
    Config {
        mode: "equipes".into(),
        plant: "milho".into(),
        side: "plant".into(),
        fighter: "ferreiro".into(),
        skin: Default::default(),
        map: "vila".into(),
        difficulty: 1,
    }
}

/// Normalize old full-edition preferences at the preview boundary.
pub fn normalize(config: &mut Config) {
    if !MODES.contains(&config.mode.as_str()) {
        config.mode = MODES[0].into();
    }
    if !PLANTS.contains(&config.plant.as_str()) {
        config.plant = PLANTS[0].into();
    }
    if !FIGHTERS.contains(&config.fighter.as_str()) {
        config.fighter = FIGHTERS[0].into();
    }
    if config.side != "zombie" || config.mode == "defesa" {
        config.side = "plant".into();
    }
    if !map_allowed(&config.mode, &config.map) {
        config.map = MAPS[0].into();
    }
    config.skin = config.skin.for_hero(config.hero_id());
}

pub(super) fn restrict(data: &mut Data) {
    data.modes.retain(|m| MODES.contains(&m.id.as_str()));
    data.modes
        .sort_by_key(|m| MODES.iter().position(|&id| id == m.id).unwrap());
    for (roster, ids) in [(&mut data.plants, PLANTS), (&mut data.fighters, FIGHTERS)] {
        roster.retain(|h| ids.contains(&h.id.as_str()));
        roster.sort_by_key(|h| ids.iter().position(|&id| id == h.id).unwrap());
    }
    // Unselected fighters still appear in Guardiões' scripted horde as NPCs.
    // Removing their playable roles also keeps them out of squad generation.
    data.categories
        .retain(|id, _| PLANTS.contains(&id.as_str()) || FIGHTERS.contains(&id.as_str()));
    data.maps.retain(|m| MAPS.contains(&m.id.as_str()));
    data.arenas_by_team
        .retain(|id, _| MAPS.contains(&id.as_str()));
    data.gardens.retain(|id, _| id == "vila");
    data.escorts.clear();
    data.routes.retain(|id, _| MAPS.contains(&id.as_str()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Category;

    #[test]
    fn preview_catalogue_preserves_horde_and_all_role_compositions() {
        let mut db: Data = serde_json::from_str(include_str!("../../assets/data.json")).unwrap();
        let npc_count = db.zombies.len();
        restrict(&mut db);
        assert_eq!(db.plants.len(), 6);
        assert_eq!(db.fighters.len(), 6);
        assert!(db.plants.iter().map(|h| h.id.as_str()).eq(PLANTS));
        assert!(db.fighters.iter().map(|h| h.id.as_str()).eq(FIGHTERS));
        assert_eq!(db.zombies.len(), npc_count);
        for roster in [&db.plants, &db.fighters] {
            let categorized = |id: &str| db.categories[id];
            assert!(roster
                .iter()
                .any(|h| categorized(&h.id) == Category::Defense));
            assert!(roster
                .iter()
                .any(|h| categorized(&h.id) == Category::Support));
            let sniper = |id: &str| matches!(id, "bambu" | "mergulhador" | "arqueiro");
            assert!(roster.iter().any(|h| sniper(&h.id)));
            assert!(
                roster
                    .iter()
                    .filter(|h| !sniper(&h.id) && categorized(&h.id) == Category::Attack)
                    .count()
                    >= 2
            );
        }
        assert_eq!(db.categories.len(), 12);
        let mut layouts = std::collections::HashSet::from(["vila"]);
        for mode in &db.modes {
            for map in &db.maps {
                if map_allowed(&mode.id, &map.id) {
                    layouts.insert(db.arena(map, mode).id.as_str());
                }
            }
        }
        assert_eq!(
            layouts,
            std::collections::HashSet::from(["vila", "arena-vila", "defesa-vila", "arena-neve"])
        );
    }

    #[test]
    fn old_full_config_is_normalized_and_guardians_cannot_select_a_zombie() {
        let mut config = Config {
            mode: "dominio".into(),
            map: "porto".into(),
            side: "zombie".into(),
            plant: "dioneia".into(),
            fighter: "arqueiro".into(),
            skin: Default::default(),
            difficulty: 2,
        };
        normalize(&mut config);
        assert_eq!(config.mode, "equipes");
        assert_eq!(config.map, "vila");
        assert_eq!(config.side, "zombie");
        assert_eq!(config.plant, "milho");
        assert_eq!(config.fighter, "ferreiro");
        config.mode = "defesa".into();
        config.map = "neve".into();
        normalize(&mut config);
        assert_eq!(config.map, "vila");
        assert_eq!(config.side, "plant");
        assert_eq!(initial_config().plant, "milho");
    }
}
