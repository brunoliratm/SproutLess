//! Only the view is localized. In particular a LAN guest can choose a
//! different language without changing any identifiers or simulation state.
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "es")]
    Spanish,
    #[default]
    #[serde(rename = "pt-BR", other)]
    Portuguese,
}

impl Language {
    pub fn cycle(self, direction: i32) -> Self {
        let all = [Self::Portuguese, Self::English, Self::Spanish];
        let index = all.iter().position(|&lang| lang == self).unwrap() as i32;
        all[(index + direction.signum()).rem_euclid(3) as usize]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Portuguese => "Português (Brasil)",
            Self::English => "English",
            Self::Spanish => "Español",
        }
    }

    pub fn text(self, text: &str) -> Cow<'_, str> {
        let column = match self {
            Self::Portuguese => return Cow::Borrowed(text),
            Self::English => 0,
            Self::Spanish => 1,
        };
        if text.is_empty() || !text.contains(char::is_alphabetic) && !text.contains(',') {
            return Cow::Borrowed(text);
        }
        dictionary().localize(text, column, 0)
    }
}

type Table = HashMap<String, [String; 2]>;
struct Dictionary {
    fixed: Table,
    patterns: Vec<Pattern>,
}

/// Messages arriving from the simulation already have their numbers, button
/// bindings and names filled in. Match the entire phrase, never a substring
/// inside a name, then localize each captured value separately.
struct Pattern {
    parts: Vec<String>,
    output: [String; 2],
}

impl Pattern {
    fn fields<'a>(&self, text: &'a str) -> Option<[&'a str; 4]> {
        let mut values = [""; 4];
        let mut rest = text.strip_prefix(&self.parts[0])?;
        let (suffix, middle) = self.parts[1..].split_last()?;
        rest = rest.strip_suffix(suffix)?;
        for (i, part) in middle.iter().enumerate() {
            let (v, tail) = rest.split_once(part)?;
            if v.is_empty() || v.contains('·') {
                return None;
            }
            values[i] = v;
            rest = tail;
        }
        if rest.is_empty() || rest.contains('·') {
            return None;
        }
        values[middle.len()] = rest;
        Some(values)
    }
}

fn dictionary() -> &'static Dictionary {
    static BOOK: OnceLock<Dictionary> = OnceLock::new();
    BOOK.get_or_init(|| {
        let mut fixed = Table::new();
        let mut patterns = Vec::new();
        for json in [
            include_str!("menus.json"),
            include_str!("elenco.json"),
            include_str!("partida.json"),
            include_str!("formatos.json"),
        ] {
            for (key, output) in serde_json::from_str::<Table>(json).expect("idiomas") {
                if key.contains("{}") {
                    let parts: Vec<_> = key.split("{}").map(str::to_owned).collect();
                    assert!((2..=5).contains(&parts.len()) && !key.contains("{}{}"));
                    assert!(output
                        .iter()
                        .all(|s| s.matches("{}").count() + 1 == parts.len()));
                    patterns.push(Pattern { parts, output });
                } else {
                    fixed.insert(key, output);
                }
            }
        }
        // Prefer a complete notification over an abbreviated counter.
        patterns.sort_by(|a, b| {
            let weight = |p: &Pattern| p.parts.iter().map(String::len).sum::<usize>();
            weight(b)
                .cmp(&weight(a))
                .then_with(|| a.parts.cmp(&b.parts))
        });
        Dictionary { fixed, patterns }
    })
}

impl Dictionary {
    fn localize<'a>(&'a self, text: &'a str, lang: usize, depth: u8) -> Cow<'a, str> {
        if let Some(words) = self.fixed.get(text) {
            return Cow::Borrowed(&words[lang]);
        }
        if depth < 3 && text.contains(' ') {
            for pattern in &self.patterns {
                let Some(values) = pattern.fields(text) else {
                    continue;
                };
                let mut parts = pattern.output[lang].split("{}");
                let mut result = String::with_capacity(text.len());
                result.push_str(parts.next().unwrap());
                for (field, tail) in values.iter().zip(parts) {
                    result.push_str(&self.localize(field, lang, depth + 1));
                    result.push_str(tail);
                }
                return Cow::Owned(result);
            }
            // Preserve the HUD's deliberate separation of key hints,
            // counters and short labels laid out on a single line.
            for separator in [
                "      ·      ",
                "    ·    ",
                "   ·   ",
                "  ·  ",
                " · ",
                "    ",
                "   ",
                "  ",
                ": ",
            ] {
                if text.contains(separator) {
                    let mut parts = text.split(separator);
                    let mut result = self
                        .localize(parts.next().unwrap(), lang, depth + 1)
                        .into_owned();
                    for part in parts {
                        result.push_str(separator);
                        result.push_str(&self.localize(part, lang, depth + 1));
                    }
                    return Cow::Owned(result);
                }
            }
        }
        // Decimal values from the simulator use the Brazilian decimal comma.
        if lang == 0
            && text
                .as_bytes()
                .windows(3)
                .any(|s| s[1] == b',' && s[0].is_ascii_digit() && s[2].is_ascii_digit())
        {
            return Cow::Owned(text.replace(',', "."));
        }
        Cow::Borrowed(text)
    }
}

#[cfg(test)]
mod tests {
    use super::{dictionary, Language::*};
    use crate::profile::Profile;
    use broto_sim::{data, surge};

    #[test]
    fn old_saves_and_unknown_language_tags_retain_progress() {
        for raw in [
            r#"{"xp":491,"settings":{"fx":17}}"#,
            r#"{"xp":491,"settings":{"fx":17,"language":"xx"}}"#,
        ] {
            let mut p: Profile = serde_json::from_str(raw).unwrap();
            assert_eq!(p.settings.language, Portuguese);
            for (language, code) in [(English, "en"), (Spanish, "es"), (Portuguese, "pt-BR")] {
                p.settings.language = p.settings.language.cycle(1);
                assert_eq!(p.settings.language, language);
                let save = serde_json::to_value(&p).unwrap();
                assert_eq!(save["settings"]["language"], code);
                let q: Profile = serde_json::from_value(save).unwrap();
                assert_eq!(q.settings, p.settings);
                assert_eq!((q.settings.fx, q.xp), (17, 491));
            }
            assert_eq!(Portuguese.cycle(-1), Spanish);
        }
    }

    #[test]
    fn both_translations_cover_playable_kits_and_preserve_player_names() {
        let d = dictionary();
        for hero in data().plants.iter().chain(&data().fighters) {
            let boost = surge(&hero.id);
            for s in [
                hero.identity.as_str(),
                &hero.role,
                &hero.skill,
                &hero.power,
                &hero.weapon,
                &hero.text,
                boost.name,
                boost.description,
            ] {
                assert!(d.fixed.contains_key(s), "{} {s}", hero.id);
            }
            for lang in [English, Spanish] {
                assert_eq!(lang.text(&hero.name), hero.name);
            }
        }
        for words in d.fixed.values() {
            assert!(words.iter().all(|s| !s.trim().is_empty()));
        }
    }

    #[test]
    fn dynamic_text_preserves_bindings_counts_and_placeholders() {
        assert_eq!(
            English.text("Raio de 15 m   ·   explosão 3 m   ·   10 s"),
            "15 m radius   ·   3 m blast   ·   10 s"
        );
        assert_eq!(Spanish.text("cura 3,5 m"), "curación de 3,5 m");
        let hook = "Avanço 4,2 m  ·  Subida 3 m";
        assert_eq!(English.text(hook), "Forward 4.2 m  ·  Up 3 m");
        assert_eq!(Spanish.text(hook), "Avance 4,2 m  ·  Ascenso 3 m");
        for separator in ["      ·      ", "    ·    "] {
            let medals = [
                "Primeiro broto",
                "Espanta-horda",
                "Na mosca",
                "Primeiro broto",
                "Na mosca",
            ];
            let expected = [
                "First sprout",
                "Horde buster",
                "Bullseye",
                "First sprout",
                "Bullseye",
            ];
            assert_eq!(
                English.text(&medals.join(separator)),
                expected.join(separator)
            );
        }
        assert_eq!(
            English.text("Resultado final").to_uppercase(),
            "FINAL RESULT"
        );
        assert_eq!(Spanish.text("Rodada 1 de 2").to_uppercase(), "RONDA 1 DE 2");
        assert_eq!(English.text("Você ataca em 4 s"), "You attack in 4 s");
        assert_eq!(Spanish.text("Você defende em 8 s"), "Tú defiendes en 8 s");
        assert_eq!(
            English.text("Onda 14 de 20  ·  12 restantes"),
            "Wave 14 of 20  ·  12 left"
        );
        assert_eq!(Spanish.text("Onda 20 de 20"), "Oleada 20 de 20");
        assert_eq!(
            Spanish.text("Onda 10 de 20  ·  1 restante"),
            "Oleada 10 de 20  ·  Queda 1"
        );
        assert_eq!(
            English.text("Onda 5 de 20  ·  8 inimigos"),
            "Wave 5 of 20  ·  8 enemies"
        );
        assert_eq!(
            Spanish.text("Onda 3  ·  1 restante"),
            "Oleada 3  ·  Queda 1"
        );
        assert_eq!(English.text("Segure K para planar"), "Hold K to glide");
        assert_eq!(
            Spanish.text("Segure K para planar"),
            "Mantén K para planear"
        );
        assert_eq!(English.text("Disponível em 4,5 s"), "Ready in 4.5 s");
        assert_eq!(
            English.text("Surto  ·  Pipoqueira  ·  7 s"),
            "Surge  ·  Popper  ·  7 s"
        );
        assert_eq!(Spanish.text("1/2  Defesa"), "1/2  Defensa");
        assert_eq!(English.text("Q   Investida da forja"), "Q   Forge Charge");
        assert_eq!(English.text("Menta  ·  Batalha"), "Menta  ·  Battle");
        for lang in [Portuguese, English, Spanish] {
            for value in [
                "C",
                "+62",
                "124801",
                "192.168.0.2:20000",
                "A",
                "B",
                "Sproutless",
            ] {
                assert_eq!(lang.text(value), value);
            }
        }
    }
}
