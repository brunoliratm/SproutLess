use serde::{Deserialize, Serialize};

// Keep stable serialized identifiers separate from the localized labels.
// The first alternative is the original finish, the second a fitted costume.
macro_rules! outfits {
    ($($hero:literal => $paint:ident, $paint_id:literal, $paint_name:literal |
             $costume:ident, $costume_id:literal, $costume_name:literal;)+) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum Skin {
            $(#[serde(rename = $paint_id)] $paint,
              #[serde(rename = $costume_id)] $costume,)+
            #[default]
            #[serde(other)]
            Original,
        }

        impl Skin {
            pub fn choices(hero: &str) -> Option<[Self; 3]> {
                match hero {
                    $($hero => Some([Self::Original, Self::$paint, Self::$costume]),)+
                    _ => None,
                }
            }

            pub fn id(self) -> &'static str {
                match self {
                    $(Self::$paint => $paint_id, Self::$costume => $costume_id,)+
                    Self::Original => "original",
                }
            }

            // Namespaced because the map and character sprites share an atlas.
            pub fn portrait(self, hero: &str) -> &str {
                match self.for_hero(hero) {
                    $(Self::$paint => concat!("skin-", $paint_id),
                      Self::$costume => concat!("skin-", $costume_id),)+
                    Self::Original => hero,
                }
            }

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$paint => $paint_name, Self::$costume => $costume_name,)+
                    Self::Original => "Original",
                }
            }
        }
    };
}

outfits! {
    "abacaxi" => Solstice, "solsticio", "Solstício" | Explorer, "exploradora", "Exploradora";
    "pimenta" => Embers, "brasas", "Fornalha" | Mariachi, "mariachi", "Mariachi";
    "bambu" => Porcelain, "porcelana", "Porcelana" | StrawHat, "andarilho", "Andarilho";
    "melancia" => Lemonade, "limonada", "Limonada" | Quarterback, "artilheiro", "Touchdown";
    "lirio" => Opal, "opala", "Opala" | Ballerina, "bailarina", "Bailarina";
    "orquidea" => Eclipse, "eclipse", "Eclipse" | Oracle, "oraculo", "Oráculo";
    "cacau" => Praline, "praline", "Praliné" | Paladin, "paladino", "Paladino";
    "hortela" => Dew, "orvalho", "Orvalho" | Nurse, "enfermeira", "Enfermeira";
    "pitaya" => Nectarine, "nectarina", "Nectarina" | Buccaneer, "bucaneira", "Bucaneira";
    "cebola" => Amethyst, "ametista", "Ametista" | Witch, "bruxinha", "Bruxinha";
    "milho" => Caramel, "caramelo", "Caramelo" | Sheriff, "xerife", "Xerife";
    "maracuja" => Aurora, "aurora", "Aurora" | Aviator, "aviadora", "Aviadora";
    "coco" => Tide, "mare", "Maré" | Lifeguard, "salvavidas", "Salva-vidas";
    "lavanda" => Sakura, "sakura", "Sakura" | Countess, "condessa", "Condessa";
    "vitoria" => Imperial, "imperial", "Imperial" | Lantern, "lanternas", "Lanternas";
    "bananeira" => Toucan, "tucano", "Tucano" | Carnival, "folia", "Folia";
    "dioneia" => Venom, "veneno", "Veneno" | Fossil, "fossil", "Fóssil";

    "marujo" => Corsair, "corsario", "Corsário" | Viking, "viking", "Viking";
    "cuspidor" => Chemist, "quimico", "Químico" | Plague, "peste", "Peste";
    "mergulhador" => Abyss, "abissal", "Abissal" | Cosmonaut, "cosmonauta", "Cosmonauta";
    "geada" => Polar, "polar", "Polar" | Pharaoh, "farao", "Faraó";
    "roqueiro" => Voltage, "voltagem", "Voltagem" | Showtime, "astro", "Astro";
    "bomba" => Demolition, "demolicao", "Demolição" | Fireman, "bombeiro", "Bombeiro";
    "apicultor" => Hornet, "vespa", "Vespa" | Samurai, "samurai", "Samurai";
    "maquinista" => Express, "expresso", "Expresso" | Baron, "barao", "Barão";
    "ferreiro" => Magma, "magma", "Magma" | Gladiator, "gladiador", "Gladiador";
    "arqueiro" => Autumn, "outono", "Outono" | Fox, "raposa", "Raposa";
    "medico" => Medic, "plantao", "Plantão" | Chef, "chef", "Chef";
    "cartografo" => Celestial, "celeste", "Celeste" | Detective, "detetive", "Detetive";
    "ninja" => Ronin, "ronin", "Ronin" | Oni, "oni", "Oni";
}

impl Skin {
    pub fn alternate(hero: &str) -> Option<Self> {
        Self::choices(hero).map(|[_, paint, _]| paint)
    }

    pub fn costume(hero: &str) -> Option<Self> {
        Self::choices(hero).map(|[_, _, costume]| costume)
    }

    pub fn for_hero(self, hero: &str) -> Self {
        if Self::choices(hero).is_some_and(|set| set.contains(&self)) {
            self
        } else {
            Self::Original
        }
    }

    pub(super) fn is_original(&self) -> bool {
        *self == Self::Original
    }
}

#[cfg(test)]
mod tests {
    use super::Skin;
    use crate::data;

    #[test]
    fn every_alternate_round_trips_only_for_its_hero_and_has_a_unique_portrait() {
        let db = data();
        let heroes = db.plants.iter().chain(&db.fighters);
        let mut portraits = std::collections::HashSet::new();
        for h in heroes.clone() {
            let [original, paint, costume] =
                Skin::choices(&h.id).unwrap_or_else(|| panic!("{}", h.id));
            assert_eq!(original, Skin::Original);
            assert!(portraits.insert(h.id.as_str()));
            for skin in [paint, costume] {
                let value = serde_json::to_value(skin).unwrap();
                assert_eq!(value, skin.id());
                assert_eq!(serde_json::from_value::<Skin>(value).unwrap(), skin);
                assert!(portraits.insert(skin.portrait(&h.id)));
                for other in heroes.clone() {
                    assert_eq!(skin.for_hero(&other.id) == skin, h.id == other.id);
                }
            }
        }
        assert_eq!(Skin::choices("unknown"), None);
    }
}
