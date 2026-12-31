use broto_sim::{data, Config, Game, Hero, Map, Mode, Skin};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(not(target_arch = "wasm32"))]
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub language: crate::lang::Language,
    pub music: i32,
    pub fx: i32,
    pub muted: bool,
    pub sensitivity: i32,
    pub fov: i32,
    pub brightness: i32,
    pub quality: usize,
    pub radar: bool,
    pub numbers: bool,
    pub reduced: bool,
    pub inverted: bool,
    pub fullscreen: bool,
    pub vsync: bool,
    pub show_fps: bool,
    pub reticle: usize,
    pub bindings: Vec<String>,
    #[serde(default)]
    bindings_version: u8,
}

pub const KEYS: [(&str, &str); 13] = [
    ("Avançar", "W"),
    ("Recuar", "S"),
    ("Esquerda", "A"),
    ("Direita", "D"),
    ("Pular", "Space"),
    ("Recarregar", "R"),
    ("Poder", "Q"),
    ("Impulso", "E"),
    ("Semente / alvo", "T"),
    ("Plantar / mover", "G"),
    ("Disparar", "Return"),
    ("Mirar / defesa", "Z"),
    ("Surto", "C"),
];
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Default::default(),
            music: 28,
            fx: 72,
            muted: false,
            sensitivity: 82,
            fov: 71,
            brightness: 100,
            quality: 1,
            radar: true,
            numbers: true,
            reduced: false,
            inverted: false,
            fullscreen: false,
            vsync: true,
            show_fps: false,
            reticle: 0,
            bindings: KEYS.iter().map(|p| p.1.into()).collect(),
            bindings_version: 3,
        }
    }
}
impl Settings {
    pub fn key(&self, i: usize) -> &str {
        let k = &self.bindings[i];
        match k.as_str() {
            "Left Shift" => "Shift",
            "Right Shift" => "Shift D",
            "Left Ctrl" => "Ctrl",
            "Right Ctrl" => "Ctrl D",
            "Space" => "Espaço",
            "Return" => "Enter",
            "Backspace" => "Apagar",
            "Tab" => "Tab",
            _ => k,
        }
    }
    pub fn assign(&mut self, i: usize, name: &str) {
        if let Some(j) = self.bindings.iter().position(|k| k == name) {
            self.bindings.swap(i, j)
        } else {
            self.bindings[i] = name.to_string()
        }
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Best {
    pub score: u32,
    pub wins: u32,
    pub cleared: u32,
}
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub config: Config,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub skins: BTreeMap<String, Skin>,
    pub settings: Settings,
    pub games: u32,
    pub kills: u32,
    pub heads: u32,
    pub wins: u32,
    pub hard: u32,
    pub xp: u64,
    pub waves: u32,
    pub bosses: u32,
    pub combo: u32,
    pub per_mode: BTreeSet<String>,
    pub per_map: BTreeSet<String>,
    pub plants: BTreeSet<String>,
    pub foes: BTreeSet<String>,
    pub best: BTreeMap<String, Best>,
}
pub struct Medal {
    pub id: &'static str,
    pub name: &'static str,
    pub goal: &'static str,
    pub value: u32,
    pub total: u32,
}
impl Medal {
    pub fn done(&self) -> bool {
        self.value >= self.total
    }
}
#[derive(Default)]
pub struct Summary {
    pub xp: u32,
    pub record: bool,
    pub medals: Vec<&'static str>,
}

pub fn mode(config: &Config) -> &'static Mode {
    data()
        .modes
        .iter()
        .find(|m| m.id == config.mode)
        .unwrap_or(&data().modes[0])
}
pub fn map_available(config: &Config, map: &Map) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        broto_sim::demo::map_allowed(&config.mode, &map.id)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        data().supports(&config.mode, &map.id)
    }
}
pub fn world(config: &Config) -> &'static Map {
    data()
        .maps
        .iter()
        .find(|m| m.id == config.map && map_available(config, m))
        .unwrap_or(&data().maps[0])
}
pub fn undead(c: &Config) -> bool {
    side_choice(c) && c.side == "zombie"
}
/// Team bots are always on Hard. Keep the chosen wave level in the profile.
pub fn match_config(selected: &Config) -> Config {
    let mut c = selected.clone();
    if mode(&c).teams {
        c.difficulty = 2;
    }
    if !side_choice(&c) {
        c.side = "plant".into();
    }
    c
}
pub fn side_choice(c: &Config) -> bool {
    mode(c).teams || c.mode == "treino"
}
pub fn hero(c: &Config) -> &'static Hero {
    let (list, id) = if undead(c) {
        (&data().fighters, &c.fighter)
    } else {
        (&data().plants, &c.plant)
    };
    list.iter().find(|h| h.id == *id).unwrap_or(&list[0])
}
fn key(c: &Config) -> String {
    format!(
        "{}/{}/{}/{}",
        c.mode,
        c.map,
        c.difficulty,
        if undead(c) { "z" } else { "p" }
    )
}

impl Profile {
    pub fn skin_for(&self, id: &str) -> Skin {
        self.skins.get(id).copied().unwrap_or_default().for_hero(id)
    }

    pub fn equip(&mut self, id: &str, skin: Skin) {
        if skin == Skin::Original {
            self.skins.remove(id);
        } else if skin.for_hero(id) == skin {
            self.skins.insert(id.into(), skin);
        }
        self.sync_skin();
    }

    pub fn sync_skin(&mut self) {
        self.config.skin = self.skin_for(self.config.hero_id());
    }

    pub fn validate(&mut self) {
        let c = &mut self.config;
        #[cfg(target_arch = "wasm32")]
        broto_sim::demo::normalize(c);
        c.mode = mode(c).id.clone();
        c.map = world(c).id.clone();
        if c.side != "zombie" {
            c.side = "plant".into();
        }
        if !data().plants.iter().any(|h| c.plant == h.id) {
            c.plant = data().plants[0].id.clone()
        }
        if !data().fighters.iter().any(|h| c.fighter == h.id) {
            c.fighter = data().fighters[0].id.clone()
        }
        c.difficulty = c.difficulty.min(2);
        self.skins
            .retain(|id, skin| *skin != Skin::Original && skin.for_hero(id) == *skin);
        self.sync_skin();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let catalog = data();
            self.plants
                .retain(|id| catalog.plants.iter().any(|h| &h.id == id));
            self.per_mode
                .retain(|id| catalog.modes.iter().any(|m| &m.id == id));
            self.best.retain(|key, _| {
                let mut parts = key.split('/');
                matches!((parts.next(), parts.next()), (Some(mode), Some(map)) if catalog.supports(mode, map))
            });
        }
        let s = &mut self.settings;
        s.quality = s.quality.min(2);
        s.reticle = s.reticle.min(3);
        s.music = s.music.clamp(0, 100);
        s.fx = s.fx.clamp(0, 100);
        s.sensitivity = s.sensitivity.clamp(12, 200);
        s.fov = s.fov.clamp(52, 100);
        s.brightness = s.brightness.clamp(75, 125);
        // Old lists include Assist at slot 9. In versionless saves the
        // optional fifteenth entry started a wave instead of triggering Surge.
        if s.bindings_version == 0 && s.bindings.len() == 15 {
            s.bindings.pop();
        }
        let had_assist = s.bindings_version < 2 && matches!(s.bindings.len(), 14 | 15);
        if had_assist {
            s.bindings.remove(9);
        }
        // Sprint occupied slot 5 through version 2. Remove the action even
        // when Shift has been swapped with another key.
        if had_assist || (s.bindings_version == 2 && matches!(s.bindings.len(), 13 | 14)) {
            s.bindings.remove(5);
        }
        if s.bindings.len() == KEYS.len() - 1 {
            let key = std::iter::once('C')
                .chain(('A'..='Z').filter(|&c| c != 'C' && c != 'P'))
                .map(|c| c.to_string())
                .find(|key| !s.bindings.iter().any(|b| b.eq_ignore_ascii_case(key)))
                .unwrap();
            s.bindings.push(key);
        }
        if s.bindings.len() != KEYS.len()
            || s.bindings
                .iter()
                .any(|b| b.is_empty() || b.len() > 32 || b.contains('\0'))
            || s.bindings.iter().collect::<BTreeSet<_>>().len() != KEYS.len()
        {
            s.bindings = Settings::default().bindings;
        }
        s.bindings_version = 3;
    }
    pub fn level(&self) -> u64 {
        1 + self.xp / 1000
    }
    pub fn best(&self) -> Best {
        self.best
            .get(&key(&match_config(&self.config)))
            .cloned()
            .unwrap_or_default()
    }
    pub fn medals(&self) -> Vec<Medal> {
        let winnable = data()
            .modes
            .iter()
            .filter(|m| !matches!(m.id.as_str(), "treino" | "infinito"));
        [
            (
                "sprout",
                "Primeiro broto",
                "Vença uma partida",
                self.wins,
                1,
            ),
            (
                "skull",
                "Espanta-horda",
                "Faça 100 eliminações",
                self.kills,
                100,
            ),
            (
                "target",
                "Na mosca",
                "Elimine 50 com tiros na cabeça",
                self.heads,
                50,
            ),
            (
                "bolt",
                "Sem descanso",
                "Faça 10 eliminações em série",
                self.combo,
                10,
            ),
            (
                "shield",
                "Guardião",
                "Vença em Guardiões do broto",
                self.per_mode.contains("defesa") as u32,
                1,
            ),
            (
                "infinity",
                "Raízes profundas",
                "Passe dez ondas em Sobrevivência",
                self.waves,
                10,
            ),
            (
                "crown",
                "Caça graúda",
                "Derrote nove chefes",
                self.bosses,
                9,
            ),
            (
                "book",
                "Catálogo completo",
                "Derrote cada tipo de zumbi",
                self.foes.len() as u32,
                data().zombies.len() as u32,
            ),
            (
                "map",
                "Volta ao mundo",
                if cfg!(target_arch = "wasm32") {
                    "Vença nos dois mapas"
                } else {
                    "Vença nas 12 arenas"
                },
                if cfg!(target_arch = "wasm32") {
                    data()
                        .maps
                        .iter()
                        .filter(|m| self.per_map.contains(&m.id))
                        .count() as u32
                } else {
                    self.per_map.len() as u32
                },
                if cfg!(target_arch = "wasm32") {
                    data().maps.len() as u32
                } else {
                    12
                },
            ),
            (
                "leaf",
                "Botânico",
                "Vença com cada planta",
                if cfg!(target_arch = "wasm32") {
                    data()
                        .plants
                        .iter()
                        .filter(|h| self.plants.contains(&h.id))
                        .count() as u32
                } else {
                    self.plants.len() as u32
                },
                data().plants.len() as u32,
            ),
            (
                "flag",
                "Versátil",
                if cfg!(target_arch = "wasm32") {
                    "Vença nos três modos"
                } else {
                    "Vença nos quatro modos com final"
                },
                winnable
                    .clone()
                    .filter(|m| self.per_mode.contains(&m.id))
                    .count() as u32,
                winnable.count() as u32,
            ),
            ("trophy", "Mão verde", "Vença no Difícil", self.hard, 1),
        ]
        .into_iter()
        .filter(|(id, _, _, _, _)| !cfg!(target_arch = "wasm32") || *id != "infinity")
        .map(|(id, name, goal, value, total)| Medal {
            id,
            name,
            goal,
            value: value.min(total),
            total,
        })
        .collect()
    }
    // The offline bests and medals belong to solo runs. In a private match
    // only the local hero's experience carries over, never a remote profile.
    pub fn record_lan(&mut self, g: &Game) -> Summary {
        let Some(end) = &g.over else {
            return Summary::default();
        };
        let xp = (g.score / 14 + g.stats.kills.min(5000) * 2 + 100 * u32::from(end.won)).min(10000);
        self.xp = self.xp.saturating_add(xp as u64);
        Summary {
            xp,
            ..Summary::default()
        }
    }
    pub fn record(&mut self, g: &Game) -> Summary {
        let Some(end) = &g.over else {
            return Summary::default();
        };
        if g.mode == "treino" {
            return Summary::default();
        }
        let before = self.medals();
        let s = &g.stats;
        let best = self.best.entry(key(&g.config)).or_default();
        let mut result = Summary {
            record: g.score > best.score,
            xp: g.score / 14 + s.kills.saturating_mul(2).min(1_000_000) + 100 * (end.won as u32),
            ..Default::default()
        };
        best.score = best.score.max(g.score);
        best.cleared = best.cleared.max(g.mission.cleared);
        self.games = self.games.saturating_add(1);
        self.kills = self.kills.saturating_add(s.kills);
        self.heads = self.heads.saturating_add(s.heads);
        self.combo = self.combo.max(s.best_combo);
        self.bosses = self.bosses.saturating_add(s.bosses);
        self.xp = self.xp.saturating_add(result.xp as u64);
        if g.mode == "infinito" {
            self.waves = self.waves.max(g.mission.cleared);
        }
        for id in s
            .types
            .keys()
            .filter(|id| data().zombies.iter().any(|z| z.id == **id))
        {
            self.foes.insert(id.clone());
        }
        if end.won {
            best.wins = best.wins.saturating_add(1);
            self.wins = self.wins.saturating_add(1);
            self.per_mode.insert(g.mode.clone());
            self.per_map.insert(g.config.map.clone());
            if !g.undead {
                self.plants.insert(g.hero.id.clone());
            }
            if g.config.difficulty == 2 {
                self.hard = self.hard.saturating_add(1);
            }
        }
        for (a, b) in before.iter().zip(self.medals()) {
            if !a.done() && b.done() {
                result.medals.push(b.name);
            }
        }
        result
    }
}

#[cfg(target_arch = "wasm32")]
pub use crate::web::Storage;
#[cfg(not(target_arch = "wasm32"))]
pub struct Storage {
    path: Option<PathBuf>,
    pub error: bool,
}
#[cfg(not(target_arch = "wasm32"))]
impl Storage {
    pub fn open(transient: bool) -> (Profile, Self) {
        #[cfg(not(windows))]
        let folder = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|s| PathBuf::from(s).join(".local/share")));
        #[cfg(not(windows))]
        let path = folder.map(|p| p.join("broto-bravo/perfil.json"));
        #[cfg(windows)]
        let path = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map(|p| p.join("Sproutless").join("perfil.json"));
        let path = if transient { None } else { path };
        let mut storage = Self {
            error: !transient && path.is_none(),
            path,
        };
        let mut p = Profile::default();
        if let Some(path) = &storage.path {
            match fs::read(path) {
                Ok(bytes) => match serde_json::from_slice(&bytes) {
                    Ok(saved) => p = saved,
                    Err(_) => {
                        storage.error = true;
                        storage.path = None;
                    } // Preserve unreadable saves.
                },
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(_) => {
                    storage.error = true;
                    storage.path = None;
                }
            }
        }
        p.validate();
        (p, storage)
    }
    pub fn save(&mut self, p: &Profile) {
        if let Some(path) = &self.path {
            self.error = Self::write(path, p).is_err();
        }
    }
    fn write(path: &Path, p: &Profile) -> io::Result<()> {
        use io::Write;
        let bytes = serde_json::to_vec_pretty(p)?;
        let parent = path.parent().unwrap();
        fs::create_dir_all(parent)?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)?;
        let write = (|| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            fs::rename(&tmp, path)
        })();
        if write.is_err() {
            let _ = fs::remove_file(tmp);
        }
        write
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn equipping_the_roster_survives_a_reload_and_removing_one_preserves_the_rest() {
        for slot in [1, 2] {
            let mut profile = Profile::default();
            let data = broto_sim::data();
            let heroes = data.plants.iter().chain(&data.fighters);
            for h in heroes.clone() {
                profile.equip(&h.id, Skin::choices(&h.id).unwrap()[slot]);
            }
            let dir = std::env::temp_dir().join(format!("sproutless-outfits-{}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            let file = dir.join("perfil.json");
            Storage::write(&file, &profile).unwrap();
            let bytes = fs::read(&file).unwrap();
            fs::remove_file(file).unwrap();
            fs::remove_dir(dir).unwrap();
            let mut saved: Profile = serde_json::from_slice(&bytes).unwrap();
            saved.validate();
            for h in heroes.clone() {
                assert_eq!(saved.skin_for(&h.id), Skin::choices(&h.id).unwrap()[slot]);
            }
            saved.equip("abacaxi", Skin::Original);
            assert_eq!(saved.skin_for("abacaxi"), Skin::Original);
            profile.skins.remove("abacaxi");
            assert_eq!(profile.skins, saved.skins);
        }
    }

    #[test]
    fn skins_persist_per_hero_and_old_or_unknown_choices_use_the_original() {
        let mut p: Profile =
            serde_json::from_str(r#"{"games":7,"config":{"mode":"treino","plant":"maracuja"}}"#)
                .unwrap();
        p.validate();
        assert_eq!(p.config.skin, Skin::Original);
        p.equip("maracuja", Skin::Aurora);
        p.equip("mergulhador", Skin::Abyss);
        p.equip("maracuja", Skin::Abyss);
        assert_eq!(p.config.skin, Skin::Aurora);
        p.config.fighter = "mergulhador".into();
        p.config.side = "zombie".into();
        p.sync_skin();
        assert_eq!(p.config.skin, Skin::Abyss);
        let mut q: Profile = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        q.validate();
        assert_eq!(q.games, 7);
        assert_eq!(q.config.skin, Skin::Abyss);
        q.config.mode = "defesa".into();
        q.sync_skin();
        assert_eq!(q.config.skin, Skin::Aurora);
        q.equip("maracuja", Skin::Original);
        assert_eq!(q.config.skin, Skin::Original);
        assert_eq!(q.skin_for("mergulhador"), Skin::Abyss);
        let mut old: Profile = serde_json::from_str(
            r#"{"games":42,"skins":{"maracuja":"future","pimenta":"aurora"}}"#,
        )
        .unwrap();
        old.validate();
        assert!(old.skins.is_empty());
        assert_eq!(old.games, 42);
    }

    #[test]
    fn removing_sprint_preserves_custom_bindings_and_round_trips() {
        let mut kept = Settings::default().bindings;
        kept[7] = "Left Shift".into();
        kept[12] = "V".into();
        let mut old = kept.clone();
        old.insert(5, "E".into());
        let mut p: Profile = serde_json::from_value(serde_json::json!({
            "settings": { "bindings_version": 2, "bindings": old }
        }))
        .unwrap();
        p.validate();
        assert_eq!(p.settings.bindings, kept);
        let mut q: Profile = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
        q.validate();
        assert_eq!(q.settings, p.settings);
    }

    #[test]
    fn removing_assist_preserves_other_custom_bindings_and_round_trips() {
        let mut kept = Settings::default().bindings;
        kept[8..].clone_from_slice(&["N".into(), "H".into(), "F".into(), "V".into(), "X".into()]);
        let mut old = kept.clone();
        old.insert(5, "Left Shift".into());
        old.insert(9, "B".into());
        let mut p: Profile = serde_json::from_value(serde_json::json!({
            "settings": { "bindings_version": 1, "bindings": old }
        }))
        .unwrap();
        p.validate();
        assert_eq!(p.settings.bindings, kept);
        let mut q: Profile = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
        q.validate();
        assert_eq!(q.settings, p.settings);
    }

    #[test]
    fn surge_preserves_remapped_controls_from_both_legacy_save_formats() {
        for old_wave in [false, true] {
            let mut original = Settings::default().bindings;
            original.pop();
            original[1] = "N".into();
            let mut old = original.clone();
            old.insert(5, "Left Shift".into());
            old.insert(9, "F".into());
            if old_wave {
                old.push("B".into());
            }
            let mut p: Profile = serde_json::from_value(serde_json::json!({
                "settings": { "bindings": old }
            }))
            .unwrap();
            p.validate();
            assert_eq!(&p.settings.bindings[..12], &original);
            assert_eq!(p.settings.key(12), "C");
            p.settings.assign(12, "V");
            let mut q: Profile = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
            q.validate();
            assert_eq!(q.settings, p.settings);
            assert_eq!(q.settings.key(12), "V");
        }
    }
    #[test]
    fn surge_migration_uses_a_free_key_when_c_is_already_in_use() {
        let mut original = Settings::default().bindings;
        original.pop();
        original[1] = "C".into();
        let mut old = original.clone();
        old.insert(5, "Left Shift".into());
        old.insert(9, "F".into());
        let mut p: Profile = serde_json::from_value(serde_json::json!({
            "settings": { "bindings": old }
        }))
        .unwrap();
        p.validate();
        assert_eq!(&p.settings.bindings[..12], &original);
        assert_ne!(p.settings.key(12), "C");
        assert!(!original.contains(&p.settings.bindings[12]));
    }
    #[test]
    fn zombie_side_is_available_in_training_and_team_modes_only() {
        for rule in &data().modes {
            let c = Config {
                mode: rule.id.clone(),
                side: "zombie".into(),
                ..Config::default()
            };
            assert_eq!(undead(&c), rule.teams || rule.id == "treino");
            assert_eq!(hero(&c).id, if undead(&c) { c.fighter } else { c.plant });
        }
    }
    #[test]
    fn medals_use_the_current_playable_catalog() {
        let mut p = Profile::default();
        p.plants.extend(data().plants.iter().map(|h| h.id.clone()));
        p.per_mode.extend(data().modes.iter().map(|m| m.id.clone()));
        p.validate();
        let medals = p.medals();
        for (id, total) in [("leaf", 17), ("flag", 4)] {
            let medal = medals.iter().find(|m| m.id == id).unwrap();
            assert_eq!((medal.value, medal.total), (total, total));
        }
    }

    #[test]
    fn corrupt_fields_and_key_conflicts() {
        let mut p: Profile = serde_json::from_str(
            r#"{"settings":{"fx":-1,"bindings":[]},"config":{"plant":"x","difficulty":40}}"#,
        )
        .unwrap();
        p.validate();
        assert_eq!((p.settings.fx, p.config.difficulty), (0, 2));
        assert_eq!(hero(&p.config).id, "abacaxi");
        p.settings.assign(0, "D");
        assert_eq!(p.settings.key(3), "W");
        assert_ne!(
            key(&p.config),
            key(&Config {
                mode: "equipes".into(),
                side: "zombie".into(),
                ..p.config.clone()
            })
        );
    }
    #[test]
    fn score_and_round_trip() {
        let mut g = Game::new(Config::default(), 42);
        g.finish(true, "Vitória");
        let mut p = Profile::default();
        let summary = p.record(&g);
        assert!(summary.record && summary.medals.contains(&"Primeiro broto"));
        let mut q: Profile = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        q.validate();
        assert_eq!(q.best().score, g.score);
        assert_eq!(q.settings, p.settings);
        assert_eq!(q.games, 1);
        assert_eq!(q.wins, 1);
    }
}
