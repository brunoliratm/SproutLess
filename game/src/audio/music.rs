// Original eight-bar map themes. Melodies are intervals relative to the tonic,
// and each chord includes a color tone. The rhythm and orchestration are
// adapted to the mission without interrupting the musical phrase.
use super::{midi, Bus, Mixer, Note, Patch, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Prepare,
    Defense,
    Survival,
    Boss,
    Harvest,
    Escort,
    Training,
    Team,
    Dominion,
}

impl Mode {
    pub(super) fn from_game(id: &str, preparing: bool, boss: bool) -> Self {
        if id == "treino" {
            return Self::Training;
        }
        if id == "defesa" && preparing {
            return Self::Prepare;
        }
        if boss {
            return Self::Boss;
        }
        match id {
            "infinito" => Self::Survival,
            "colheita" => Self::Harvest,
            "escolta" => Self::Escort,
            "equipes" => Self::Team,
            "dominio" => Self::Dominion,
            _ => Self::Defense,
        }
    }

    fn arrangement(self) -> Arrangement {
        // Tempo multiplier, bass, percussion, melody, sustained harmony,
        // additional bass notes, and supporting rhythmic accents.
        let (tempo, bass, drums, lead, pad, pulse, accent) = match self {
            Self::Prepare => (0.76, 0.65, 0.22, 0.94, 1.05, 0, 0),
            Self::Defense => (1.00, 1.00, 0.84, 0.95, 0.80, 0, 0),
            Self::Survival => (1.10, 1.05, 1.00, 0.83, 0.70, 0x4040, 0x2000),
            Self::Boss => (0.90, 1.22, 1.10, 0.72, 1.15, 0x1040, 0x0808),
            Self::Harvest => (0.89, 0.72, 0.52, 1.12, 0.82, 0, 0x0202),
            Self::Escort => (0.94, 0.94, 0.78, 0.90, 0.90, 0x1111, 0),
            Self::Training => (0.81, 0.52, 0.15, 0.62, 0.57, 0, 0),
            Self::Team => (1.12, 0.96, 0.95, 0.79, 0.65, 0x1010, 0x4004),
            Self::Dominion => (1.06, 1.02, 0.95, 0.83, 0.73, 0x0909, 0x0880),
        };
        Arrangement {
            tempo,
            bass,
            drums,
            lead,
            pad,
            pulse,
            accent,
        }
    }
}

// Only use information available on the HUD. A wave gets a short accent,
// but a decisive objective keeps its music until the situation changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moment {
    Quiet,
    Wave(u32),
    Objective,
    Clock,
    Overtime,
}

fn moment(g: &broto_sim::Game) -> Moment {
    let m = &g.mission;
    if m.overtime {
        return Moment::Overtime;
    }
    if m.remaining > 0. && m.remaining <= 15. {
        return Moment::Clock;
    }
    // Losing a life can end a solo run, but not a team match or duo defense.
    let last_life = g.partner_id().is_none() && g.player.hp <= g.player.hp_max * 0.25;
    let close = match g.mode.as_str() {
        "escolta" => {
            let c = &m.cart;
            // On the return leg the finish can be a partial delivery mark.
            let goal = c
                .first
                .filter(|r| !r.complete)
                .map_or(c.total, |r| r.meters);
            c.countdown <= 0. && goal - c.travel <= 12.
        }
        "equipes" => m.friendly.max(m.hostile) >= m.goal_score.saturating_sub(3),
        "dominio" => m.friendly.max(m.hostile) >= m.goal_score.saturating_sub(15),
        "defesa" => {
            m.prep <= 0.
                && (last_life
                    || g.core.hp <= g.core.hp_max * 0.25
                    || (m.wave == broto_sim::DEFENSE_WAVES
                        && m.queue.len() + g.alive().count() <= 4))
        }
        "infinito" => m.prep <= 0. && last_life,
        "colheita" => last_life || (m.captured == 2 && m.harvest_sealing()),
        _ => false,
    };
    if close {
        Moment::Objective
    } else if g.hard_wave() || (g.mode == "defesa" && m.wave == 1 && m.prep <= 0.) {
        // In Guardiões the planting phase outlasts the map introduction.
        Moment::Wave(m.wave)
    } else {
        Moment::Quiet
    }
}

pub(super) struct MatchMusic {
    moment: Moment,
    since: f32,
    pub(super) level: f32,
}

impl Default for MatchMusic {
    fn default() -> Self {
        Self {
            moment: Moment::Quiet,
            since: 0.,
            level: 1.,
        }
    }
}

impl MatchMusic {
    pub(super) fn update(&mut self, g: &broto_sim::Game, dt: f32) {
        // Escort's elapsed clock starts after each countdown, including
        // the return leg. Other modes count from the start of the match.
        let elapsed = if g.mode == "escolta" {
            g.mission.cart.elapsed
        } else {
            g.time
        };
        let next = moment(g);
        if g.mission.cart.countdown > 0. || (elapsed < 8. && next == Moment::Quiet) {
            *self = Self::default();
            return;
        }
        if next != self.moment || g.time < self.since {
            self.moment = next;
            self.since = g.time;
        }
        let target = match next {
            Moment::Quiet => 0.,
            Moment::Wave(_) if g.time - self.since >= 8. => 0.,
            Moment::Wave(_) => 0.85,
            Moment::Objective | Moment::Clock | Moment::Overtime => 1.,
        };
        self.level += (target - self.level).clamp(-dt / 1.45, dt / 0.55);
    }
}

struct Arrangement {
    tempo: f32,
    bass: f32,
    drums: f32,
    lead: f32,
    pad: f32,
    pulse: u16,
    accent: u16,
}

// A phrase uses eighth-note positions; syncopation comes from the groove and
// optional offbeat answers. R marks a rest.
const R: i8 = 99;
type Phrase = [i8; 8];
type Chord = [i8; 4];

const fn major(root: i8) -> Chord {
    [root, root + 4, root + 7, root + 11]
}
const fn minor(root: i8) -> Chord {
    [root, root + 3, root + 7, root + 10]
}
const fn suspended(root: i8) -> Chord {
    [root, root + 5, root + 7, root + 10]
}

#[derive(Clone, Copy)]
struct Theme {
    bpm: f32,
    tonic: i32,
    lead: Patch,
    bass: Patch,
    harmony: Patch,
    melody: [Phrase; 8],
    chords: [Chord; 8],
    bass_hits: u16,
    chord_hits: u16,
    drum_hits: u16,
    tap_hits: u16,
    drum: f32,
    swing: f32,
}

impl Theme {
    fn for_world(world: World) -> Self {
        use Patch::*;
        match world {
            // Vila dos Ventos: open sixths and a small pastoral dance.
            World::Garden => Self {
                bpm: 108.,
                tonic: 48,
                lead: Wood,
                bass: Pluck,
                harmony: Pluck,
                melody: [
                    [4, R, 7, 9, R, 7, 4, R],
                    [2, 4, R, 7, 9, R, 7, R],
                    [0, R, 4, 7, 9, 7, R, 4],
                    [2, R, 5, 7, R, 2, -1, R],
                    [4, 7, R, 12, 11, R, 9, 7],
                    [9, R, 7, 4, 2, R, 4, 7],
                    [5, R, 9, 12, 14, R, 12, 9],
                    [7, 4, 2, R, 0, R, R, R],
                ],
                chords: [
                    major(0),
                    minor(-3),
                    major(5),
                    suspended(7),
                    minor(-3),
                    major(0),
                    major(5),
                    suspended(7),
                ],
                bass_hits: 0x0909,
                chord_hits: 0x4044,
                drum_hits: 0x0101,
                tap_hits: 0x4444,
                drum: 74.,
                swing: 0.018,
            },
            // Mercado das Dunas: harmonic minor and irregular hand drums.
            World::Desert => Self {
                bpm: 104.,
                tonic: 45,
                lead: Reed,
                bass: Pluck,
                harmony: Wood,
                melody: [
                    [0, R, 2, 3, R, 8, 7, R],
                    [8, R, 11, 8, 7, 3, R, R],
                    [5, R, 7, 8, R, 12, 11, 8],
                    [4, 2, R, 11, 8, R, 7, R],
                    [0, 2, 3, R, 7, 8, 11, R],
                    [12, R, 11, 8, R, 7, 5, R],
                    [5, 7, R, 8, 12, R, 8, 5],
                    [4, R, 2, 11, 0, R, R, R],
                ],
                chords: [
                    minor(0),
                    major(-4),
                    minor(5),
                    [7, 11, 14, 17],
                    minor(0),
                    major(3),
                    minor(5),
                    [7, 11, 14, 17],
                ],
                bass_hits: 0x0121,
                chord_hits: 0x4484,
                drum_hits: 0x0921,
                tap_hits: 0x4484,
                drum: 104.,
                swing: 0.023,
            },
            // Estação da Aurora: suspended chords and isolated glass tones.
            World::Snow => Self {
                bpm: 88.,
                tonic: 50,
                lead: Glass,
                bass: Sine,
                harmony: Pad,
                melody: [
                    [9, R, R, 14, R, 12, R, 9],
                    [7, R, 9, R, 4, R, R, R],
                    [7, R, R, 11, R, 14, R, 16],
                    [14, R, 9, R, 7, R, R, R],
                    [12, R, 16, R, 19, R, 16, R],
                    [14, R, R, 16, R, 12, 9, R],
                    [9, R, R, 11, 12, R, 14, R],
                    [7, R, 4, R, 2, R, R, R],
                ],
                chords: [
                    [0, 4, 7, 14],
                    minor(-1),
                    suspended(5),
                    [7, 11, 14, 21],
                    minor(-3),
                    [0, 4, 7, 14],
                    minor(2),
                    suspended(7),
                ],
                bass_hits: 0x0101,
                chord_hits: 0x0101,
                drum_hits: 0x0001,
                tap_hits: 0x1000,
                drum: 56.,
                swing: 0.,
            },
            // Distrito Elétrico: nocturnal minor ninths and an electronic ostinato.
            World::City => Self {
                bpm: 112.,
                tonic: 42,
                lead: Glass,
                bass: Buzz,
                harmony: Pad,
                melody: [
                    [7, R, 10, 9, R, 7, 3, R],
                    [2, R, 3, R, 7, 9, R, 10],
                    [7, 5, R, 3, 2, R, 5, R],
                    [3, R, 2, 0, R, -2, R, R],
                    [12, R, 10, 7, R, 9, 10, 14],
                    [9, R, 7, 3, R, 5, 7, R],
                    [10, R, 12, 10, R, 7, 5, R],
                    [3, 2, R, 0, R, R, 2, R],
                ],
                chords: [
                    [0, 3, 7, 14],
                    major(-2),
                    major(-4),
                    [7, 10, 14, 17],
                    [0, 3, 7, 14],
                    minor(5),
                    major(-4),
                    major(-2),
                ],
                bass_hits: 0x1515,
                chord_hits: 0x4141,
                drum_hits: 0x1111,
                tap_hits: 0x4444,
                drum: 55.,
                swing: 0.003,
            },
            // Farol da Maré: swaying compound pulse over minor/major alternation.
            World::Coast => Self {
                bpm: 92.,
                tonic: 43,
                lead: Reed,
                bass: Sine,
                harmony: Pad,
                melody: [
                    [7, R, 5, 3, R, 2, R, 0],
                    [3, R, 5, 7, R, 10, R, 7],
                    [5, R, 7, 9, R, 7, 5, R],
                    [2, R, 5, 7, R, R, 2, R],
                    [12, R, 10, 7, R, 5, R, 3],
                    [5, R, 7, 10, R, 12, R, 10],
                    [9, R, 7, 5, R, 3, 2, R],
                    [2, R, 5, 3, R, 0, R, R],
                ],
                chords: [
                    minor(0),
                    major(3),
                    major(5),
                    suspended(7),
                    minor(0),
                    major(3),
                    minor(5),
                    suspended(7),
                ],
                bass_hits: 0x1041,
                chord_hits: 0x1241,
                drum_hits: 0x0041,
                tap_hits: 0x0828,
                drum: 65.,
                swing: 0.029,
            },
            // Jardins Soterrados: sparse minor seconds and resonant stone percussion.
            World::Jungle => Self {
                bpm: 85.,
                tonic: 45,
                lead: Wood,
                bass: Pad,
                harmony: Reed,
                melody: [
                    [7, R, R, 8, R, 3, R, R],
                    [1, R, 3, R, R, 7, 8, R],
                    [6, R, R, 5, R, 1, R, R],
                    [3, R, 1, R, 0, R, R, R],
                    [12, R, 8, R, 7, R, R, 3],
                    [8, R, R, 10, R, 8, 7, R],
                    [6, R, 5, R, 3, R, 1, R],
                    [1, R, R, 0, R, R, R, R],
                ],
                chords: [
                    minor(0),
                    major(1),
                    [6, 8, 13, 15],
                    [0, 3, 7, 13],
                    minor(0),
                    major(-4),
                    [6, 8, 13, 15],
                    major(1),
                ],
                bass_hits: 0x0801,
                chord_hits: 0x0101,
                drum_hits: 0x0811,
                tap_hits: 0x8240,
                drum: 90.,
                swing: 0.012,
            },
            // Forja Rubra: a low Phrygian descent and hammer-like syncopation.
            World::Volcano => Self {
                bpm: 98.,
                tonic: 36,
                lead: Reed,
                bass: Buzz,
                harmony: Pad,
                melody: [
                    [0, R, 1, R, 6, R, 7, 6],
                    [3, R, 1, 0, R, -2, R, R],
                    [8, R, 7, 6, R, 3, R, 1],
                    [1, R, 0, R, -2, R, -5, R],
                    [12, R, 10, R, 8, 7, R, 6],
                    [3, R, 6, R, 7, 6, 3, R],
                    [1, R, 3, 1, R, -2, R, 1],
                    [0, R, -2, R, 0, R, R, R],
                ],
                chords: [
                    [0, 3, 7, 13],
                    major(1),
                    [8, 12, 15, 18],
                    [7, 10, 13, 17],
                    [0, 3, 6, 13],
                    major(3),
                    major(1),
                    [7, 10, 13, 17],
                ],
                bass_hits: 0x1115,
                chord_hits: 0x0101,
                drum_hits: 0x0921,
                tap_hits: 0x1404,
                drum: 48.,
                swing: 0.007,
            },
            // Bosque Bioluminescente: luminous echoes over uneasy minor harmonies.
            World::Fungi => Self {
                bpm: 83.,
                tonic: 50,
                lead: Glass,
                bass: Pad,
                harmony: Sine,
                melody: [
                    [7, R, R, 8, 3, R, 1, R],
                    [5, R, 8, 12, R, 8, 7, R],
                    [6, R, R, 11, 10, R, 6, R],
                    [3, R, 2, R, 1, R, 0, R],
                    [12, R, 14, R, 13, 8, R, 7],
                    [10, R, 8, R, 7, R, 3, 1],
                    [6, R, 8, 11, R, 8, 6, R],
                    [3, R, 1, R, 0, R, R, R],
                ],
                chords: [
                    [0, 3, 7, 13],
                    major(1),
                    [6, 9, 12, 16],
                    minor(0),
                    major(-4),
                    minor(5),
                    [6, 9, 12, 16],
                    major(1),
                ],
                bass_hits: 0x0101,
                chord_hits: 0x0101,
                drum_hits: 0x0401,
                tap_hits: 0x2040,
                drum: 57.,
                swing: 0.016,
            },
            // Vale dos Girassóis: a bright pentatonic call and answer.
            World::Farm => Self {
                bpm: 110.,
                tonic: 48,
                lead: Pluck,
                bass: Wood,
                harmony: Pluck,
                melody: [
                    [0, 2, 4, 7, R, 9, 7, R],
                    [4, R, 2, 4, 7, R, 4, 2],
                    [5, R, 7, 9, 12, R, 9, R],
                    [7, 4, 2, R, 0, R, 2, 4],
                    [7, R, 9, 12, 16, R, 14, 12],
                    [9, 7, 4, R, 2, 4, 7, R],
                    [5, 7, 9, R, 12, 9, 7, R],
                    [4, 2, 4, R, 0, R, R, R],
                ],
                chords: [
                    major(0),
                    major(0),
                    major(5),
                    major(7),
                    minor(-3),
                    major(0),
                    major(5),
                    suspended(7),
                ],
                bass_hits: 0x0505,
                chord_hits: 0x4444,
                drum_hits: 0x0101,
                tap_hits: 0x1010,
                drum: 84.,
                swing: 0.025,
            },
            // Canais de Lótus: delicate arpeggios and modal, floating harmony.
            World::Canal => Self {
                bpm: 94.,
                tonic: 46,
                lead: Pluck,
                bass: Sine,
                harmony: Glass,
                melody: [
                    [2, R, 7, R, 9, 7, R, 2],
                    [4, R, 6, 9, R, 11, R, 9],
                    [7, R, 4, R, 2, 4, R, 6],
                    [9, R, 7, 6, R, 2, R, R],
                    [14, R, 11, R, 9, 7, R, 6],
                    [4, 6, 9, R, 11, R, 14, R],
                    [12, R, 9, R, 7, 6, R, 4],
                    [2, R, 4, R, 2, R, 0, R],
                ],
                chords: [
                    [0, 4, 7, 14],
                    major(2),
                    major(-5),
                    minor(-3),
                    [0, 4, 7, 14],
                    major(2),
                    suspended(7),
                    major(0),
                ],
                bass_hits: 0x0101,
                chord_hits: 0x4848,
                drum_hits: 0x0101,
                tap_hits: 0x1040,
                drum: 68.,
                swing: 0.032,
            },
            // Estaleiro das Sucatas: lurching bass, a minor blues-like tune and metal.
            World::Port => Self {
                bpm: 101.,
                tonic: 41,
                lead: Wood,
                bass: Buzz,
                harmony: Reed,
                melody: [
                    [0, R, 3, 5, R, 6, 7, R],
                    [10, R, 7, R, 6, 5, 3, R],
                    [5, 3, R, 0, R, 3, 5, 6],
                    [7, R, 10, 7, R, 5, R, 3],
                    [12, R, 10, 7, R, 6, 5, R],
                    [3, R, 5, 6, R, 7, 10, R],
                    [5, R, 6, 7, R, 3, 5, R],
                    [6, R, 3, R, 0, R, R, R],
                ],
                chords: [
                    minor(0),
                    minor(0),
                    minor(5),
                    minor(7),
                    major(-2),
                    minor(0),
                    minor(5),
                    [7, 10, 13, 17],
                ],
                bass_hits: 0x1149,
                chord_hits: 0x4404,
                drum_hits: 0x0141,
                tap_hits: 0x2424,
                drum: 62.,
                swing: 0.021,
            },
            // Santuário das Folhas: an intimate descending minor melody.
            World::Autumn => Self {
                bpm: 91.,
                tonic: 47,
                lead: Reed,
                bass: Pluck,
                harmony: Pad,
                melody: [
                    [12, R, 10, 8, R, 7, 5, R],
                    [3, R, 5, R, 7, 8, R, 7],
                    [10, R, 12, R, 10, 8, R, 5],
                    [7, R, 5, 3, R, 2, R, R],
                    [15, R, 14, 12, R, 10, 7, R],
                    [8, R, 10, R, 8, 7, 5, R],
                    [7, R, 5, R, 3, 2, R, 5],
                    [3, R, 2, R, 0, R, R, R],
                ],
                chords: [
                    minor(0),
                    major(-4),
                    major(-2),
                    minor(7),
                    major(3),
                    major(-4),
                    minor(5),
                    minor(0),
                ],
                bass_hits: 0x0109,
                chord_hits: 0x1041,
                drum_hits: 0x0001,
                tap_hits: 0x4040,
                drum: 72.,
                swing: 0.024,
            },
        }
    }
}

fn hits(pattern: u16, step: usize) -> bool {
    pattern & (1 << step) != 0
}

pub(super) fn step(m: &mut Mixer) {
    const LENGTH: usize = 8 * 16;
    let bar = m.step / 16 % 8;
    let n = m.step % 16;
    // Adopt the new arrangement at the next quarter note. Keep the current
    // harmony and beat position through preparation, combat, and boss changes.
    if n % 4 == 0 {
        m.score_mode = m.mode;
    }
    let mode = m.score_mode;
    let mut a = mode.arrangement();
    // Bring the map back with a faster low pulse, leaving the higher
    // frequencies to footsteps, weapon reports and ability cues.
    if m.match_music.moment != Moment::Quiet {
        a.tempo *= match m.match_music.moment {
            Moment::Clock | Moment::Overtime => 1.17,
            _ => 1.09,
        };
        // Keep the signature melody intelligible over sustained weapons.
        a.lead *= if matches!(m.match_music.moment, Moment::Wave(_)) {
            1.
        } else {
            1.25
        };
        a.drums *= 1.10;
        a.pulse |= 0x4141;
    }
    let theme = Theme::for_world(m.world);
    let target = theme.bpm * a.tempo;
    if m.score_tempo == 0. {
        m.score_tempo = target;
    } else {
        // Let tempo breathe over a measure as the arrangement changes.
        m.score_tempo += (target - m.score_tempo) * 0.14;
    }
    let beat = 60. / m.score_tempo;
    let swing = if n % 2 == 1 { theme.swing } else { 0. };
    let chord = theme.chords[bar].map(|offset| theme.tonic + i32::from(offset));
    let root = chord[0];
    let quiet = matches!(mode, Mode::Prepare | Mode::Training);
    let boss = mode == Mode::Boss;

    let bass_pattern = if quiet {
        0x0101
    } else {
        theme.bass_hits | a.pulse
    };
    if hits(bass_pattern, n) {
        let key = if n == 0 || n == 8 || boss {
            root
        } else {
            chord[2]
        };
        let duration = beat * if quiet { 1.55 } else { 0.68 };
        let gain = 0.125 * a.bass;
        m.map_note(theme.bass, key, duration, gain, 0., swing, 0.022);
        if !quiet {
            m.map_note(
                Patch::Sine,
                key - 12,
                duration,
                gain * 0.56,
                0.,
                swing,
                0.025,
            );
        }
    }

    // Sustained tones are soft and centered. Leave the stereo extremes and
    // sharp transients free for world cues.
    if n == 0 || n == 8 && theme.harmony == Patch::Pad {
        let duration = beat * if n == 0 { 2.4 } else { 1.8 };
        for (i, key) in chord[1..].iter().enumerate() {
            m.map_note(
                Patch::Pad,
                *key + 12,
                duration,
                0.042 * a.pad,
                (i as f32 - 1.) * 0.17,
                0.,
                0.15,
            );
        }
        if boss {
            m.map_note(Patch::Pad, root + 7, duration, 0.085, 0., 0., 0.16);
            // The minor second against the tonic gives even bright maps a
            // sinister boss texture without losing the map's melody.
            m.map_note(Patch::Pad, root + 13, duration, 0.035, 0.10, 0.03, 0.20);
        }
    }
    if !quiet && hits(theme.chord_hits, n) {
        let key = chord[1 + (n / 2 + bar) % 3] + 12;
        m.map_note(
            theme.harmony,
            key,
            beat * 0.58,
            0.061 * a.pad,
            0.18,
            swing,
            0.018,
        );
    }

    if n % 2 == 0 {
        let interval = theme.melody[bar][n / 2];
        if interval != R && (mode != Mode::Training || n % 4 == 0) {
            let key = theme.tonic + 24 + i32::from(interval) - if boss { 12 } else { 0 };
            let duration = beat * if quiet { 1.1 } else { 0.72 };
            let attack = if theme.lead == Patch::Glass {
                0.045
            } else {
                0.016
            };
            let patch = if boss { Patch::Reed } else { theme.lead };
            m.map_note(patch, key, duration, 0.15 * a.lead, -0.15, swing, attack);
            if !quiet && bar >= 4 && n % 4 == 0 {
                m.map_note(
                    theme.lead,
                    key + 12,
                    beat * 0.40,
                    0.027 * a.lead,
                    0.22,
                    0.075,
                    0.025,
                );
            }
        }
    }

    let drive = a.drums * (0.85 + 0.15 * m.tension);
    let drum_pattern = if quiet { 0x0001 } else { theme.drum_hits };
    if hits(drum_pattern, n) {
        let patch = if boss || theme.bass == Patch::Buzz {
            Patch::Wood
        } else {
            Patch::Sine
        };
        let hz = theme.drum * if boss { 0.83 } else { 1. };
        m.add(Note::new(patch, hz * 2.4, hz, 0.16, 0.18 * drive).on(Bus::Music));
    }
    if !quiet && hits(theme.tap_hits | a.accent, n) {
        let metal = matches!(m.world, World::City | World::Volcano | World::Port);
        let (patch, hz) = if metal {
            (Patch::Glass, 380.)
        } else {
            (Patch::Wood, 196.)
        };
        m.add(
            Note::new(patch, hz, hz * 0.80, 0.10, 0.075 * drive)
                .pan(0.13)
                .at(swing)
                .on(Bus::Music),
        );
        if matches!(mode, Mode::Team | Mode::Dominion) {
            m.add(Note::new(Patch::Noise, 2320., 940., 0.047, 0.042 * drive).on(Bus::Music));
        }
    }
    m.step = (m.step + 1) % LENGTH;
    m.until_step += m.rate * beat / 4.;
}

impl Mixer {
    fn map_note(
        &mut self,
        patch: Patch,
        key: i32,
        duration: f32,
        volume: f32,
        pan: f32,
        delay: f32,
        attack: f32,
    ) {
        let hz = midi(key);
        self.add(
            Note::new(patch, hz, hz, duration, volume)
                .pan(pan)
                .at(delay)
                .attack(attack)
                .on(Bus::Music),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_waits_for_the_last_harvest_basket() {
        let mut game = broto_sim::Game::new(broto_sim::Config::default(), 12);
        game.mission.remaining = 45.;
        game.mode = "colheita".into();
        game.mission.captured = 2;
        game.mission.delivered = 14;
        assert_eq!(moment(&game), Moment::Quiet);
        game.mission.delivered = 15;
        assert_eq!(moment(&game), Moment::Objective);
        game.mission.remaining = 14.9;
        assert_eq!(moment(&game), Moment::Clock);
    }

    #[test]
    fn critical_health_is_decisive_only_when_it_can_end_the_match() {
        let config = broto_sim::Config {
            mode: "defesa".into(),
            ..Default::default()
        };
        let mut solo = broto_sim::Game::new(config.clone(), 4);
        let mut duo = broto_sim::Game::new_lan(config.clone(), config, 4).unwrap();
        for game in [&mut solo, &mut duo] {
            game.mission.wave = 2;
            game.mission.prep = 0.;
            game.player.hp = 1.;
        }
        assert_eq!(moment(&solo), Moment::Objective);
        assert_eq!(moment(&duo), Moment::Quiet);
        duo.core.hp = 1.;
        assert_eq!(moment(&duo), Moment::Objective);
        duo.mission.prep = 5.;
        assert_eq!(moment(&duo), Moment::Quiet);
        solo.mode = "infinito".into();
        assert_eq!(moment(&solo), Moment::Objective);
        solo.player.hp = solo.player.hp_max;
        assert_eq!(moment(&solo), Moment::Quiet);
        solo.mode = "defesa".into();
        solo.mission.wave = broto_sim::DEFENSE_WAVES;
        solo.mission.queue.clear();
        solo.enemies.clear();
        assert_eq!(moment(&solo), Moment::Objective);
    }

    #[test]
    fn final_seconds_pick_up_the_pulse_without_a_volume_jump() {
        let mut m = Mixer::new(48000, 2);
        m.mode = Mode::Escort;
        step(&mut m);
        let opening = m.score_tempo;
        let volume = m.volume_music;
        m.match_music.moment = Moment::Objective;
        step(&mut m);
        assert!(m.score_tempo > opening && m.score_tempo < opening * 1.09);
        m.match_music.moment = Moment::Clock;
        for _ in 0..16 {
            step(&mut m);
        }
        assert!(m.score_tempo > opening * 1.13 && m.score_tempo <= opening * 1.17);
        assert_eq!(m.volume_music, volume);
    }

    #[test]
    fn map_themes_have_distinct_phrases_and_harmonies() {
        let themes = [
            World::Garden,
            World::Desert,
            World::Snow,
            World::City,
            World::Coast,
            World::Jungle,
            World::Volcano,
            World::Fungi,
            World::Farm,
            World::Canal,
            World::Port,
            World::Autumn,
        ]
        .map(Theme::for_world);
        for (i, theme) in themes.iter().enumerate() {
            for other in &themes[..i] {
                assert_ne!(theme.melody, other.melody);
                assert_ne!(theme.chords, other.chords);
            }
        }
    }

    #[test]
    fn all_mission_ids_select_their_arrangements() {
        for (id, mode) in [
            ("defesa", Mode::Defense),
            ("infinito", Mode::Survival),
            ("colheita", Mode::Harvest),
            ("escolta", Mode::Escort),
            ("treino", Mode::Training),
            ("equipes", Mode::Team),
            ("dominio", Mode::Dominion),
        ] {
            assert_eq!(Mode::from_game(id, false, false), mode);
        }
        assert_eq!(Mode::from_game("defesa", true, false), Mode::Prepare);
        assert_eq!(Mode::from_game("defesa", false, true), Mode::Boss);
        assert_eq!(Mode::from_game("treino", false, true), Mode::Training);
        let prepare = Mode::Prepare.arrangement();
        let defense = Mode::Defense.arrangement();
        assert!(prepare.tempo < defense.tempo && prepare.drums < defense.drums);
    }
}
