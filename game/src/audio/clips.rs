//! Short, dry effects embedded in both native and WebAssembly builds.
//! Check the file format at compile time so the callback only reads PCM.
use super::{random, Cue, Note, Patch};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Clip(&'static [u8]);

impl Clip {
    pub(super) const RATE: f32 = 24_000.;

    pub(super) const fn from_wav(wav: &'static [u8]) -> Self {
        const fn word(bytes: &[u8], i: usize) -> u32 {
            u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]])
        }
        // Canonical WAV header, mono PCM16, no optional chunks.
        assert!(word(wav, 0) == u32::from_le_bytes(*b"RIFF"));
        assert!(word(wav, 8) == u32::from_le_bytes(*b"WAVE"));
        assert!(word(wav, 12) == u32::from_le_bytes(*b"fmt ") && word(wav, 16) == 16);
        assert!(word(wav, 20) == 0x0001_0001 && word(wav, 24) == Self::RATE as u32);
        assert!(word(wav, 32) == 0x0010_0002 && word(wav, 36) == u32::from_le_bytes(*b"data"));
        let (_, pcm) = wav.split_at(44);
        assert!(pcm.len() >= 4 && pcm.len() % 2 == 0 && word(wav, 40) as usize == pcm.len());
        Self(pcm)
    }

    pub(super) const fn duration(self, speed: f32) -> f32 {
        (self.0.len() / 2) as f32 / (Self::RATE * speed)
    }

    pub(super) fn note(self, speed: f32, gain: f32) -> Note {
        Note::new(
            Patch::Sample(self),
            Self::RATE * speed,
            0.,
            self.duration(speed),
            gain,
        )
    }

    pub(super) fn at(self, frame: f32) -> f32 {
        // Fractional reads keep timing independent of the device sample rate.
        let i = frame as usize;
        let Some(pair) = self.0.get(i * 2..i * 2 + 4) else {
            return 0.;
        };
        let a = i16::from_le_bytes([pair[0], pair[1]]) as f32;
        let b = i16::from_le_bytes([pair[2], pair[3]]) as f32;
        (a + (b - a) * (frame - i as f32)) / 32768.
    }
}

macro_rules! clip {
    ($name:literal) => {{
        const {
            $crate::audio::clips::Clip::from_wav(include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/sfx/",
                $name,
                ".wav"
            )))
        }
    }};
}
pub(super) use clip;

// The same material identifies the caster to the player and to listeners
// around them. Surge has a common attack followed by a second, personal layer.
fn signature(id: &str, surge: bool) -> Option<(Clip, f32)> {
    let (ability, burst) = match id {
        "abacaxi" => ((clip!("swish"), 1.25), (clip!("beans"), 1.28)),
        "pimenta" => ((clip!("flare"), 1.05), (clip!("flare"), 0.68)),
        "bambu" => ((clip!("husk"), 1.19), (clip!("bow"), 0.91)),
        "melancia" => ((clip!("pulp"), 0.67), (clip!("bubble"), 0.94)),
        "lirio" => ((clip!("frost"), 1.15), (clip!("chime"), 1.34)),
        "orquidea" => ((clip!("dash"), 0.81), (clip!("arc"), 0.82)),
        "cacau" => ((clip!("husk"), 0.77), (clip!("beans"), 0.72)),
        "hortela" => ((clip!("healing"), 0.98), (clip!("leaf"), 0.77)),
        "pitaya" => ((clip!("swish"), 0.78), (clip!("knife"), 0.71)),
        "cebola" => ((clip!("leaf"), 1.32), (clip!("spray"), 0.61)),
        "milho" => ((clip!("lock"), 1.), (clip!("kernel"), 0.68)),
        "maracuja" => ((clip!("chime"), 1.14), (clip!("swish"), 0.64)),
        "coco" => ((clip!("crack"), 0.68), (clip!("husk"), 0.54)),
        "lavanda" => ((clip!("nectar"), 0.76), (clip!("healing"), 1.26)),
        "vitoria" => ((clip!("bubble"), 1.22), (clip!("vortex"), 1.2)),
        "bananeira" => ((clip!("scuff"), 1.14), (clip!("pulp"), 1.2)),
        "dioneia" => ((clip!("gravel"), 0.95), (clip!("bite"), 0.82)),
        "marujo" => ((clip!("vortex"), 0.84), (clip!("chain"), 0.85)),
        "cuspidor" => ((clip!("bubble"), 0.74), (clip!("pulp"), 0.62)),
        "mergulhador" => ((clip!("harpoon"), 0.81), (clip!("vortex"), 0.73)),
        "geada" => ((clip!("frost"), 0.76), (clip!("crack"), 0.88)),
        "roqueiro" => ((clip!("bass"), 0.76), (clip!("bass"), 1.33)),
        "bomba" => ((clip!("latch"), 0.76), (clip!("flare"), 0.94)),
        "apicultor" => ((clip!("hive"), 1.12), (clip!("hive"), 0.9)),
        "maquinista" => ((clip!("spray"), 0.63), (clip!("lock"), 0.83)),
        "ferreiro" => ((clip!("hammer"), 0.72), (clip!("flare"), 0.59)),
        "arqueiro" => ((clip!("bow"), 1.18), (clip!("chime"), 0.88)),
        "medico" => ((clip!("healing"), 1.3), (clip!("arc"), 1.21)),
        "cartografo" => ((clip!("compass"), 0.84), (clip!("compass"), 1.18)),
        "ninja" => ((clip!("knife"), 0.86), (clip!("swish"), 1.14)),
        _ => return None,
    };
    Some(if surge { burst } else { ability })
}

impl Cue {
    pub(super) fn material(self, style: &str, seed: &mut u32) -> Option<Note> {
        use Cue::*;
        let (sound, speed, gain) = match self {
            Power | NpcPower | Surge => {
                let burst = matches!(self, Surge);
                let (sound, speed) = signature(style, burst)?;
                return Some(if burst {
                    sound.note(speed, 0.66).at(0.105)
                } else {
                    sound.note(speed, 0.78)
                });
            }
            Step | NpcStep => {
                let foot = if random(seed) < 0. {
                    clip!("tread")
                } else {
                    clip!("heel")
                };
                (foot, 1. + 0.09 * random(seed), 0.67)
            }
            NpcLand => (clip!("heel"), 0.73, 0.64),
            Jump => (clip!("scuff"), 1.12, 0.49),
            Dash => (clip!("dash"), 1.07, 0.65),
            Slip => (clip!("scuff"), 0.69, 0.71),
            Reload => (clip!("latch"), 0.88, 0.57),
            Aim => (clip!("bolt"), 0.85, 0.37),
            Loaded => (clip!("bolt"), 1.09, 0.63),
            Heal => (clip!("healing"), 1.52, 0.42),
            LeafFold => (clip!("leaf"), 1.27, 0.83),
            Projector => (clip!("shield"), 1.14, 0.86),
            Root => (clip!("leaf"), 1.55, 0.78),
            Release => (clip!("gravel"), 1.56, 0.62),
            Vortex => (clip!("vortex"), 1.02, 0.94),
            Pop => (clip!("kernel"), 0.84, 0.8),
            IceCrackle => (clip!("crack"), 1.27, 0.65),
            CrystalSpark => (clip!("arc"), 1.45, 0.53),
            DeviceSnap => (clip!("latch"), 1.37, 0.64),
            GhostWhizz => (clip!("swish"), 1.36, 0.55),
            Dig => (clip!("gravel"), 0.95, 0.71),
            Emerge => (clip!("earth"), 1.1, 0.72),
            Shell => (clip!("husk"), 0.77, 0.7),
            Pressure => (clip!("spray"), 0.63, 0.75),
            Swipe => match style {
                "ninja" => (clip!("knife"), 1.14, 0.6),
                "ferreiro" => (clip!("hammer"), 0.93, 0.69),
                "marujo" => (clip!("chain"), 1.12, 0.62),
                _ => (clip!("swish"), 1.13, 0.44),
            },
            PopBurst => (clip!("earth"), 1.42, 0.65),
            Blast => (clip!("earth"), 0.94 + random(seed) * 0.09, 0.6),
            Cannon => (clip!("cannon"), 0.86, 0.66),
            _ => return None,
        };
        Some(sound.note(speed, gain))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Voice;

    #[test]
    fn all_characters_have_timed_ability_and_surge_layers() {
        let data = broto_sim::data();
        for hero in data.plants.iter().chain(&data.fighters) {
            for cue in [Cue::Power, Cue::Surge] {
                let note = cue.material(&hero.id, &mut 1).expect(&hero.id);
                let Patch::Sample(sound) = note.patch else {
                    panic!("{}", hero.id)
                };
                for rate in [44_100., 48_000.] {
                    let voice = Voice::new(note, rate, 1);
                    let frames = (sound.0.len() / 2) as f32;
                    assert!((voice.length as f32 * voice.hz - frames).abs() < 1.1);
                    assert_eq!(sound.at(frames), 0.);
                    assert_eq!(voice.delay > 0, matches!(cue, Cue::Surge));
                }
            }
        }
    }
}
