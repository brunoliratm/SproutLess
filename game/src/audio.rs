// Mix a streaming stereo score, synthesized voices and short embedded effects.
// SDL owns its mixer; the browser renders from the game thread. Both outputs
// use a fixed voice pool and preallocated delay lines.
use crate::profile::Settings;
use broto_sim::{Event, Game, Vec3};
#[cfg(not(target_arch = "wasm32"))]
use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired};
use std::f32::consts::TAU;

mod clips;
mod music;
mod weapons;
use clips::{clip, Clip};
use music::Mode as MusicMode;
use weapons::weapon_variant;

const VOICES: usize = 80;
const WORLD_VOICES: usize = 16;
const WORLD_GROUPS: usize = 13;
const PAN_SECTORS: usize = 3;
const TABLE_SIZE: usize = 2048;
const ECHO_SIZE: usize = 16_384;
const SILENCE: f32 = 1e-15;
// The result sting has a separate level and lifetime from the map score.
const FANFARE_GAIN: f32 = 2.25;
const MAP_MUSIC_GAIN: f32 = 1.7;
// Only the environmental bed is trimmed here. Footsteps and abilities
// retain their own spatial cues and the player's unmodified effects level.
const AMBIENCE_GAIN: f32 = 0.79;
const MUSIC_FLOOR: f32 = 0.00001;

#[derive(Copy, Clone, PartialEq, Eq)]
enum Bus {
    Ambience,
    Effects,
    Preview,
    WorldEffects,
    Result,
    ResultImpact,
}

impl Bus {
    fn is_result(self) -> bool {
        matches!(self, Self::Result | Self::ResultImpact)
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Patch {
    Sample(Clip),
    Sine,
    Wood,
    Pluck,
    Reed,
    Bell,
    Buzz,
    Noise,
    Flame,
    Pad,
    Glass,
}

#[derive(Copy, Clone)]
struct Note {
    patch: Patch,
    hz: f32,
    end_hz: f32,
    duration: f32,
    attack: f32,
    volume: f32,
    pan: f32,
    delay: f32,
    bus: Bus,
    occluded: bool,
    actor: u64,
}

impl Note {
    fn new(patch: Patch, hz: f32, end_hz: f32, duration: f32, volume: f32) -> Self {
        Self {
            patch,
            hz,
            end_hz,
            duration,
            volume,
            attack: 0.004,
            pan: 0.,
            delay: 0.,
            bus: Bus::Effects,
            occluded: false,
            actor: 0,
        }
    }

    fn at(mut self, delay: f32) -> Self {
        self.delay = delay;
        self
    }

    fn pan(mut self, pan: f32) -> Self {
        self.pan = pan;
        self
    }

    fn on(mut self, bus: Bus) -> Self {
        self.bus = bus;
        self
    }

    fn attack(mut self, seconds: f32) -> Self {
        self.attack = seconds;
        self
    }

    fn in_world(mut self, occluded: bool) -> Self {
        self.bus = Bus::WorldEffects;
        self.occluded = occluded;
        self
    }
}

#[derive(Copy, Clone)]
struct Voice {
    patch: Patch,
    bus: Bus,
    left: f32,
    right: f32,
    phase: f32,
    hz: f32,
    end_hz: f32,
    age: u32,
    length: u32,
    attack: u32,
    delay: u32,
    noise: u32,
    filter: f32,
    filter_slow: f32,
    filter_rate: f32,
    filter_low_rate: f32,
    wall_filter: f32,
    wall_rate: f32,
    fade: f32,
    fade_rate: f32,
    jet: weapons::Jet,
}

impl Voice {
    const EMPTY: Self = Self {
        patch: Patch::Sine,
        bus: Bus::Effects,
        left: 0.,
        right: 0.,
        phase: 0.,
        hz: 0.,
        end_hz: 0.,
        age: 0,
        length: 0,
        attack: 1,
        delay: 0,
        noise: 1,
        filter: 0.,
        filter_slow: 0.,
        filter_rate: 0.,
        filter_low_rate: 0.,
        wall_filter: 0.,
        wall_rate: 0.,
        fade: 1.,
        fade_rate: 0.,
        jet: weapons::Jet::new(0, 0., 0., 0.),
    };

    fn new(note: Note, rate: f32, seed: u32) -> Self {
        let pan = (note.pan.clamp(-1., 1.) + 1.) * std::f32::consts::FRAC_PI_4;
        let left = note.volume * pan.cos();
        let right = note.volume * pan.sin();
        Self {
            patch: note.patch,
            jet: weapons::Jet::new(note.actor, 1. / rate, left, right),
            bus: note.bus,
            left,
            right,
            hz: note.hz / rate,
            end_hz: note.end_hz / rate,
            length: (note.duration * rate).max(2.) as u32,
            attack: (note.attack * rate).max(1.) as u32,
            delay: (note.delay * rate).max(0.) as u32,
            noise: seed.max(1),
            filter_rate: 1. - (-TAU * note.hz.min(rate * 0.42) / rate).exp(),
            filter_low_rate: 1. - (-TAU * note.end_hz.min(rate * 0.42) / rate).exp(),
            wall_rate: if note.occluded {
                1. - (-TAU * 950. / rate).exp()
            } else {
                0.
            },
            ..Self::EMPTY
        }
    }

    fn active(&self) -> bool {
        self.age < self.length && self.fade > 0.
    }

    fn importance(&self) -> f32 {
        let priority = match self.bus {
            Bus::Ambience => 0.35,
            Bus::Effects | Bus::Preview | Bus::Result | Bus::ResultImpact => 1.,
            Bus::WorldEffects => 0.65,
        };
        let remaining = if self.patch == Patch::Flame {
            self.jet.remaining(self.length - self.age)
        } else {
            1. - self.age as f32 / self.length.max(1) as f32
        };
        remaining * (self.left + self.right) * priority
    }

    fn sample(&mut self, table: &[f32; TABLE_SIZE]) -> f32 {
        if self.delay != 0 {
            self.delay -= 1;
            return 0.;
        }
        let t = self.age as f32 / self.length as f32;
        let onset = (self.age as f32 / self.attack as f32).min(1.);
        let tail = 1. - t;
        let release = (tail * 5.).min(1.);
        let s = |phase: f32| sine(table, phase);
        let p = self.phase;
        let signal = match self.patch {
            Patch::Sample(clip) => clip.at(self.age as f32 * self.hz),
            Patch::Sine => s(p),
            Patch::Wood => {
                // Resonant struck wood, with the inharmonic overtone disappearing first.
                (s(p) * 0.72 + s(p * 3.01) * 0.19 * tail * tail + s(p * 7.06) * 0.09 * tail)
                    * tail.sqrt()
            }
            Patch::Pluck => {
                s(p) * 0.58
                    + s(p * 2.) * 0.22 * tail
                    + s(p * 3.) * 0.13 * tail * tail
                    + s(p * 4.) * 0.07 * tail
            }
            Patch::Reed => s(p) * 0.67 + s(p * 3.) * 0.22 + s(p * 5.) * 0.08 + s(p * 2.) * 0.03,
            Patch::Bell => {
                s(p) * 0.57 + s(p * 2.76) * 0.26 * tail + s(p * 5.4) * 0.17 * tail * tail
            }
            Patch::Buzz => {
                // The modulation index drops with the envelope for a less abrasive release.
                s(p + s(p * 2.03) * (0.06 + 0.18 * tail)) * 0.78 + s(p * 0.5) * 0.22
            }
            Patch::Pad => {
                // A gentle bowed texture with beating upper partials.
                s(p) * 0.70 + s(p * 1.003) * 0.16 + s(p * 2.) * 0.10 + s(p * 3.) * 0.04
            }
            Patch::Glass => {
                s(p) * 0.79 + s(p * 2.01) * 0.15 * tail + s(p * 3.92) * 0.06 * tail * tail
            }
            Patch::Flame => self.flame_sample(),
            Patch::Noise => {
                let white = random(&mut self.noise);
                self.filter += self.filter_rate * (white - self.filter);
                self.filter_slow += self.filter_low_rate * (white - self.filter_slow);
                (self.filter - self.filter_slow) * 1.7
            }
        };
        // Slightly curved pitch slides only on effects. Musical notes stay in tune.
        if !matches!(self.patch, Patch::Noise | Patch::Flame | Patch::Sample(_)) {
            let slide = (t * 1.22).min(1.);
            self.phase += self.hz + (self.end_hz - self.hz) * slide;
            // Keep precision over long notes; retain the integral cycles for inharmonic partials.
            if self.phase > 1024. {
                self.phase -= 1024.;
            }
        }
        self.age += 1;
        let signal = if self.wall_rate > 0. {
            self.wall_filter += self.wall_rate * (signal - self.wall_filter);
            self.wall_filter * 0.8 + signal * 0.2
        } else {
            signal
        };
        if self.fade_rate > 0. {
            self.fade = (self.fade - self.fade_rate).max(0.);
        }
        if matches!(self.patch, Patch::Flame | Patch::Sample(_)) {
            signal * self.fade
        } else {
            signal * onset * (tail * 0.65 + tail * tail * 0.35) * release * self.fade
        }
    }
}

fn sine(table: &[f32; TABLE_SIZE], phase: f32) -> f32 {
    let position = phase * TABLE_SIZE as f32;
    let base = position.floor();
    let i = (base as i32 as usize) & (TABLE_SIZE - 1);
    let j = (i + 1) & (TABLE_SIZE - 1);
    table[i] + (table[j] - table[i]) * (position - base)
}

fn random(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed >> 8) as f32 * (2. / 16_777_216.) - 1.
}

fn midi(note: i32) -> f32 {
    440. * 2f32.powf((note - 69) as f32 / 12.)
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Stage {
    Menu,
    Play,
    Pause,
    Silent,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ResultCue {
    Win,
    Loss,
    Draw,
}

impl ResultCue {
    fn from_game(game: &Game) -> Option<Self> {
        if game.result_left <= 0. {
            return None;
        }
        let won = if let Some(end) = &game.over {
            if end.draw {
                return Some(Self::Draw);
            }
            end.won
        } else {
            let cart = &game.mission.cart;
            cart.attacking == cart.result().complete
        };
        Some(if won { Self::Win } else { Self::Loss })
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum World {
    Garden,
    Desert,
    Snow,
    City,
    Coast,
    Jungle,
    Volcano,
    Fungi,
    Farm,
    Canal,
    Port,
    Autumn,
}

impl World {
    fn from_id(id: &str) -> Self {
        match id {
            "deserto" => Self::Desert,
            "neve" => Self::Snow,
            "neon" => Self::City,
            "farol" => Self::Coast,
            "ruinas" => Self::Jungle,
            "vulcao" => Self::Volcano,
            "fungos" => Self::Fungi,
            "fazenda" => Self::Farm,
            "canais" => Self::Canal,
            "porto" => Self::Port,
            "outono" => Self::Autumn,
            _ => Self::Garden,
        }
    }

    // Gain, wind color and resonance. The quieter bed leaves room for directional cues.
    fn bed(self) -> (f32, f32, f32) {
        match self {
            Self::Garden | Self::Farm => (0.045, 2100., 300.),
            Self::Desert => (0.09, 1350., 180.),
            Self::Snow => (0.09, 2700., 720.),
            Self::City => (0.055, 850., 130.),
            Self::Coast => (0.11, 1100., 95.),
            Self::Jungle => (0.07, 1800., 240.),
            Self::Volcano => (0.09, 240., 24.),
            Self::Fungi => (0.045, 870., 210.),
            Self::Canal => (0.06, 1450., 150.),
            Self::Port => (0.08, 620., 75.),
            Self::Autumn => (0.065, 2000., 470.),
        }
    }
}

struct Mixer {
    voices: [Voice; VOICES],
    table: [f32; TABLE_SIZE],
    echo_left: [f32; ECHO_SIZE],
    echo_right: [f32; ECHO_SIZE],
    echo_pos: usize,
    rate: f32,
    channels: usize,
    stage: Stage,
    score_stage: Stage,
    mode: MusicMode,
    score_mode: MusicMode,
    match_music: music::MatchMusic,
    match_time: f32,
    score: music::Score,
    step: usize,
    until_step: f32,
    random: u32,
    volume_music: f32,
    volume_fx: f32,
    gain_music: f32,
    gain_fanfare: f32,
    gain_fx: f32,
    gain_ambience: f32,
    gain_master: f32,
    muted: bool,
    glide: f32,
    result_announced: bool,
    result_mix: f32,
    result_filter: [f32; 2],
    result_filter_rate: f32,
    tension: f32,
    world: World,
    until_world: f32,
    world_detail: bool,
    wind_phase: f32,
    wind_fast: [f32; 2],
    wind_slow: [f32; 2],
    wind_gain: f32,
    wind_high: f32,
    wind_low: f32,
    frame: u64,
    last_cue: [Option<u64>; Cue::COUNT],
    last_world_cue: [[Option<u64>; PAN_SECTORS]; WORLD_GROUPS],
}

impl Mixer {
    fn new(rate: i32, channels: u8) -> Self {
        let rate = rate.max(8000) as f32;
        let mut table = [0.; TABLE_SIZE];
        for (i, x) in table.iter_mut().enumerate() {
            *x = (i as f32 * TAU / TABLE_SIZE as f32).sin();
        }
        let mut mixer = Self {
            voices: [Voice::EMPTY; VOICES],
            table,
            echo_left: [0.; ECHO_SIZE],
            echo_right: [0.; ECHO_SIZE],
            echo_pos: 0,
            rate,
            channels: usize::from(channels.max(1)),
            stage: Stage::Menu,
            score_stage: Stage::Menu,
            mode: MusicMode::Defense,
            score_mode: MusicMode::Defense,
            match_music: Default::default(),
            match_time: 0.,
            score: Default::default(),
            step: 0,
            until_step: rate * 0.06,
            random: 0x8371_acd5,
            volume_music: 0.28,
            volume_fx: 0.72,
            gain_music: 0.,
            gain_fanfare: 0.,
            gain_fx: 0.,
            gain_ambience: 0.,
            gain_master: 0.,
            muted: false,
            glide: 1. - (-1. / (rate * 0.035)).exp(),
            result_announced: false,
            result_mix: 0.,
            result_filter: [0.; 2],
            result_filter_rate: 1. - (-TAU * 720. / rate).exp(),
            tension: 0.,
            world: World::Garden,
            until_world: rate * 0.7,
            world_detail: false,
            wind_phase: 0.,
            wind_fast: [0.; 2],
            wind_slow: [0.; 2],
            wind_gain: 0.,
            wind_high: 0.,
            wind_low: 0.,
            frame: 0,
            last_cue: [None; Cue::COUNT],
            last_world_cue: [[None; PAN_SECTORS]; WORLD_GROUPS],
        };
        mixer.set_world(World::Garden);
        mixer
    }

    fn set_world(&mut self, world: World) {
        if self.world != world {
            self.world_detail = false;
            for voice in &mut self.voices {
                if voice.active() && voice.bus == Bus::Ambience {
                    voice.fade_rate = 1. / (self.rate * 0.12);
                }
            }
            self.until_world = self.rate * 0.75;
            if self.score_stage == Stage::Play {
                self.restart_score();
            }
        }
        self.world = world;
        let (gain, high, low) = world.bed();
        self.wind_gain = gain * 0.46;
        self.wind_high = 1. - (-TAU * high / self.rate).exp();
        self.wind_low = 1. - (-TAU * low / self.rate).exp();
    }

    fn set_stage(&mut self, stage: Stage) {
        if self.stage == stage {
            return;
        }
        if self.stage == Stage::Play {
            for voice in self
                .voices
                .iter_mut()
                .filter(|v| v.active() && v.patch == Patch::Flame)
            {
                voice.fade_rate = 1. / (self.rate * 0.04);
            }
        }
        self.stage = stage;
        if stage != Stage::Play {
            self.stop_result();
            if matches!(stage, Stage::Menu | Stage::Silent) {
                self.result_announced = false;
            }
        }
        if matches!(stage, Stage::Play | Stage::Menu) && self.score_stage != stage {
            self.world_detail = false;
            self.score_stage = stage;
            self.match_time = 0.;
            self.match_music = Default::default();
            self.restart_score();
            self.until_world = self.rate * 0.75;
            self.last_world_cue = [[None; PAN_SECTORS]; WORLD_GROUPS];
        }
    }

    fn restart_score(&mut self) {
        if self.gain_music <= MUSIC_FLOOR {
            // A frozen, inaudible cursor must not fade back in with the new cue.
            self.score = Default::default();
        } else {
            self.score.release(self.rate);
        }
        self.step = 0;
        self.until_step = self.rate * 0.18;
    }

    fn start_result(&mut self, result: ResultCue) {
        self.restart_score();
        if self.muted || (self.volume_fx == 0. && self.volume_music == 0.) {
            return;
        }
        // A soft low impact marks the decisive moment, then a different
        // measured cadence announces each outcome over the slowing battle.
        if self.volume_fx > 0. {
            for (patch, hz, end, duration, gain, attack) in [
                (Patch::Sine, 110., 52., 0.85, 0.25, 0.018),
                (Patch::Wood, 205., 105., 0.43, 0.16, 0.008),
                (Patch::Noise, 940., 135., 0.78, 0.29, 0.045),
            ] {
                self.add(
                    Note::new(patch, hz, end, duration, gain)
                        .attack(attack)
                        .on(Bus::ResultImpact),
                );
            }
        }
        if self.volume_music == 0. {
            return;
        }
        let (lead, keys, chord) = match result {
            ResultCue::Win => (Patch::Bell, [60, 64, 67, 72], [48, 52, 55]),
            ResultCue::Loss => (Patch::Reed, [67, 63, 62, 60], [48, 51, 55]),
            ResultCue::Draw => (Patch::Glass, [69, 67, 69, 62], [50, 55, 57]),
        };
        for (i, key) in keys.into_iter().enumerate() {
            let hz = midi(key);
            let delay = 0.10 + 0.35 * i as f32;
            let duration = if i == 3 { 1.54 } else { 0.75 };
            let pan = [0., -0.15, 0.15, 0.][i];
            self.add(
                Note::new(lead, hz, hz, duration, 0.25)
                    .at(delay)
                    .pan(pan)
                    .attack(0.035)
                    .on(Bus::Result),
            );
            self.add(
                Note::new(Patch::Pad, hz * 0.5, hz * 0.5, duration, 0.10)
                    .at(delay + 0.015)
                    .pan(-pan)
                    .attack(0.10)
                    .on(Bus::Result),
            );
        }
        for (i, key) in chord.into_iter().enumerate() {
            let hz = midi(key);
            self.add(
                Note::new(Patch::Pad, hz, hz, 1.70, 0.095)
                    .at(1.16)
                    .pan(-0.36 + 0.36 * i as f32)
                    .attack(0.19)
                    .on(Bus::Result),
            );
        }
    }

    fn stop_result(&mut self) {
        for voice in self
            .voices
            .iter_mut()
            .filter(|v| v.active() && v.bus.is_result())
        {
            if voice.age == 0 {
                *voice = Voice::EMPTY;
            } else {
                voice.fade_rate = 1. / (self.rate * 0.055);
            }
        }
    }

    fn add(&mut self, note: Note) {
        let world_full = note.bus == Bus::WorldEffects
            && self
                .voices
                .iter()
                .filter(|v| v.active() && v.bus == Bus::WorldEffects)
                .count()
                >= WORLD_VOICES;
        let free = if world_full {
            None
        } else {
            self.voices.iter().position(|v| !v.active())
        };
        let slot = free.or_else(|| {
            let candidate = note.volume
                * if note.bus == Bus::WorldEffects {
                    0.8
                } else {
                    1.2
                };
            self.voices
                .iter()
                .enumerate()
                .filter(|(_, v)| v.active())
                .filter(|(_, v)| !v.bus.is_result())
                .filter(|(_, v)| match note.bus {
                    Bus::Effects | Bus::Preview | Bus::Result | Bus::ResultImpact => true,
                    Bus::WorldEffects if world_full => v.bus == Bus::WorldEffects,
                    Bus::WorldEffects => v.bus != Bus::Effects,
                    Bus::Ambience => v.bus == Bus::Ambience,
                })
                .filter(|(_, v)| note.bus.is_result() || v.importance() < candidate)
                .min_by(|(_, a), (_, b)| a.importance().total_cmp(&b.importance()))
                .map(|(i, _)| i)
        });
        if let Some(i) = slot {
            let _ = random(&mut self.random);
            self.voices[i] = Voice::new(note, self.rate, self.random);
        }
    }

    fn world_event(&mut self) {
        // Keep the continuous wind underneath irregular, map-specific sounds.
        // Narrower panning leaves the sides clear for footsteps and projectiles.
        let garden = [(clip!("garden"), 0.088), (clip!("canopy"), 0.114)];
        let sounds = match self.world {
            World::Snow => [(clip!("snow"), 0.091), (clip!("icicles"), 0.076)],
            // The browser demo only includes Vila and Neve. Keep the other
            // locations' recordings out of WebAssembly.
            _ if cfg!(target_arch = "wasm32") => garden,
            World::Garden => garden,
            World::Farm => [(clip!("farm"), 0.075), (clip!("rooster"), 0.056)],
            World::Autumn => [(clip!("autumn"), 0.096), (clip!("garden"), 0.051)],
            World::Desert => [(clip!("desert"), 0.081), (clip!("awning"), 0.063)],
            World::City => [(clip!("city"), 0.079), (clip!("tram"), 0.075)],
            World::Coast => [(clip!("coast"), 0.114), (clip!("gulls"), 0.054)],
            World::Jungle => [(clip!("jungle"), 0.077), (clip!("canopy"), 0.086)],
            World::Volcano => [(clip!("volcano"), 0.121), (clip!("embers"), 0.096)],
            World::Fungi => [(clip!("fungi"), 0.086), (clip!("crickets"), 0.046)],
            World::Canal => [(clip!("canal"), 0.099), (clip!("frog"), 0.055)],
            World::Port => [(clip!("port"), 0.105), (clip!("mooring"), 0.090)],
        };
        let (sound, gain) = sounds[self.world_detail as usize];
        self.world_detail = !self.world_detail;
        let pan = random(&mut self.random) * 0.52;
        let speed = 1. + random(&mut self.random) * 0.10;
        let note = sound.note(speed, gain).on(Bus::Ambience).pan(pan);
        self.add(note);
        self.until_world += self.rate * (note.duration + 2.6 + random(&mut self.random) * 2.3);
    }

    fn wind(&mut self) -> [f32; 2] {
        let rise = sine(&self.table, self.wind_phase) * 0.28 + 0.55;
        self.wind_phase += 0.12 / self.rate;
        if self.wind_phase >= 1. {
            self.wind_phase -= 1.;
        }
        let center = random(&mut self.random) * 0.48;
        let mut out = [0.; 2];
        for (i, sample) in out.iter_mut().enumerate() {
            let white = center + random(&mut self.random) * 0.52;
            self.wind_fast[i] += self.wind_high * (white - self.wind_fast[i]);
            self.wind_slow[i] += self.wind_low * (white - self.wind_slow[i]);
            *sample = (self.wind_fast[i] - self.wind_slow[i]) * rise * self.wind_gain;
        }
        out
    }

    fn sample(&mut self) -> [f32; 2] {
        let play = self.stage == Stage::Play;
        let announcing = play && self.result_announced;
        let music =
            self.stage == Stage::Menu || (play && !announcing && self.match_music.level > 0.);
        let render_score = music || self.gain_music > MUSIC_FLOOR;
        // During the short pause fade, advance the beat and the audio together.
        if music || (render_score && !play && self.score.playing()) {
            self.until_step -= 1.;
            if self.until_step <= 0. {
                music::step(self);
            }
        }
        if play && !announcing {
            self.until_world -= 1.;
            if self.until_world <= 0. {
                self.world_event();
            }
        }
        self.frame = self.frame.wrapping_add(1);
        let active = !self.muted && self.stage != Stage::Silent;
        let target_music = if announcing {
            0.
        } else if play {
            self.volume_music
                * MAP_MUSIC_GAIN
                * self.match_music.level
                * self.score_mode.gain()
                * (1. - 0.24 * self.tension)
        } else if music {
            self.volume_music * self.score.menu_gain()
        } else {
            0.
        };
        self.result_mix += self.glide * (if announcing { 1. } else { 0. } - self.result_mix);
        if !announcing && self.result_mix < 0.0001 {
            self.result_mix = 0.;
            self.result_filter = [0.; 2];
        }
        let target_ambience = if play {
            self.volume_fx
                * AMBIENCE_GAIN
                * (1. - 0.50 * self.tension)
                * (1. - 0.72 * self.result_mix)
        } else {
            0.
        };
        self.gain_master += self.glide * (if active { 1. } else { 0. } - self.gain_master);
        self.gain_music += self.glide * (target_music - self.gain_music);
        self.gain_fanfare += self.glide * (self.volume_music * FANFARE_GAIN - self.gain_fanfare);
        self.gain_ambience += self.glide * (target_ambience - self.gain_ambience);
        self.gain_fx += self.glide * (self.volume_fx - self.gain_fx);
        let wind = self.wind();
        let mut left = wind[0] * self.gain_ambience;
        let mut right = wind[1] * self.gain_ambience;
        if render_score {
            let [l, r] = self.score.sample();
            left += l * self.gain_music;
            right += r * self.gain_music;
        }
        let mut world_left = 0.;
        let mut world_right = 0.;
        let mut result_left = 0.;
        let mut result_right = 0.;
        let mut reverb_left = 0.;
        let mut reverb_right = 0.;
        for voice in self.voices.iter_mut().filter(|v| v.active()) {
            let (gain, wet) = match voice.bus {
                Bus::Ambience => (self.gain_ambience, 0.14),
                Bus::Effects => (self.gain_fx * (1. - 0.74 * self.result_mix), 0.075),
                Bus::Preview => (self.gain_fx, 0.),
                Bus::WorldEffects => (self.gain_fx * (1. - 0.82 * self.result_mix), 0.035),
                Bus::Result => (self.gain_fanfare, 0.18),
                Bus::ResultImpact => (self.gain_fx, 0.18),
            };
            let sample = voice.sample(&self.table) * gain;
            let l = sample * voice.left;
            let r = sample * voice.right;
            if voice.bus == Bus::WorldEffects {
                world_left += l;
                world_right += r;
            } else if voice.bus.is_result() {
                result_left += l;
                result_right += r;
            } else {
                left += l;
                right += r;
            }
            reverb_left += l * wet;
            reverb_right += r * wet;
        }
        // Distant combatants leave room for nearby shots and hits.
        left += limit(world_left / 0.65) * 0.65;
        right += limit(world_right / 0.65) * 0.65;
        // Keep directional combat audible while softening its upper
        // frequencies. The announcement itself bypasses this treatment.
        if self.result_mix > 0. {
            for (i, channel) in [&mut left, &mut right].into_iter().enumerate() {
                self.result_filter[i] +=
                    self.result_filter_rate * (*channel - self.result_filter[i]);
                *channel += 0.80 * self.result_mix * (self.result_filter[i] - *channel);
            }
        }
        left += result_left;
        right += result_right;
        // Two unequal stereo delay taps with cross-feedback. No memory allocation
        // or denormal growth in the callback.
        let tap_l = (self.rate * 0.112) as usize % ECHO_SIZE;
        let tap_r = (self.rate * 0.173) as usize % ECHO_SIZE;
        let a = self.echo_left[(self.echo_pos + ECHO_SIZE - tap_l) % ECHO_SIZE];
        let b = self.echo_right[(self.echo_pos + ECHO_SIZE - tap_r) % ECHO_SIZE];
        self.echo_left[self.echo_pos] = reverb_left + b * 0.29 + SILENCE;
        self.echo_right[self.echo_pos] = reverb_right + a * 0.29 + SILENCE;
        self.echo_pos = (self.echo_pos + 1) % ECHO_SIZE;
        [
            limit((left + a) * self.gain_master),
            limit((right + b) * self.gain_master),
        ]
    }
}

fn limit(input: f32) -> f32 {
    // Soft knee leaves ordinary passages untouched and bounds dense battles.
    let input = input * 0.91;
    let magnitude = input.abs();
    if magnitude <= 0.64 {
        input
    } else {
        input.signum() * (0.64 + 0.34 * (magnitude - 0.64) / (0.34 + magnitude - 0.64))
    }
}

impl Mixer {
    fn render(&mut self, out: &mut [f32]) {
        for frame in out.chunks_mut(self.channels) {
            let [left, right] = self.sample();
            for (i, channel) in frame.iter_mut().enumerate() {
                *channel = match (self.channels, i) {
                    (1, _) => (left + right) * 0.5,
                    (_, 0) => left,
                    (_, 1) => right,
                    _ => (left + right) * 0.5,
                };
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl AudioCallback for Mixer {
    type Channel = f32;

    fn callback(&mut self, out: &mut [f32]) {
        self.render(out);
    }
}

#[derive(Copy, Clone)]
#[repr(usize)]
enum Cue {
    Click,
    Hover,
    Back,
    Select,
    Heal,
    Seed,
    Wave,
    Rumble,
    Ready,
    Clear,
    Win,
    Lose,
    Reload,
    Loaded,
    Aim,
    Jump,
    Step,
    Dash,
    Power,
    Sentry,
    Spit,
    Plant,
    Kill,
    Critical,
    Hit,
    Sizzle,
    Cannon,
    Blast,
    Hurt,
    Core,
    Danger,
    Shield,
    Nearby,
    NpcStep,
    NpcLand,
    Timber,
    Assemble,
    ScrapShot,
    Taunt,
    Swipe,
    NpcPower,
    Bow,
    NpcGun,
    Bite,
    Dig,
    Emerge,
    Shell,
    Pressure,
    Surge,
    SurgeEnd,
    Release,
    Projector,
    Root,
    Pop,
    PopBurst,
    Vortex,
    BossPhase,
    Slip,
    TripwireBell,
    IceCrackle,
    LeafFold,
    CrystalSpark,
    DeviceSnap,
    GhostWhizz,
}

impl Cue {
    const COUNT: usize = Self::GhostWhizz as usize + 1;

    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "click" => Self::Click,
            "hover" => Self::Hover,
            "back" => Self::Back,
            "select" => Self::Select,
            "heal" => Self::Heal,
            "seed" => Self::Seed,
            "wave" => Self::Wave,
            "rumble" => Self::Rumble,
            "ready" => Self::Ready,
            "clear" => Self::Clear,
            "win" => Self::Win,
            "lose" => Self::Lose,
            "reload" => Self::Reload,
            "loaded" => Self::Loaded,
            "aim" => Self::Aim,
            "jump" => Self::Jump,
            "step" => Self::Step,
            "dash" => Self::Dash,
            "power" => Self::Power,
            "sentry" => Self::Sentry,
            "spit" => Self::Spit,
            "plant" => Self::Plant,
            "timber" => Self::Timber,
            "taunt" => Self::Taunt,
            "assemble" => Self::Assemble,
            "scrap_shot" => Self::ScrapShot,
            "swipe" => Self::Swipe,
            "kill" => Self::Kill,
            "critical" => Self::Critical,
            "hit" => Self::Hit,
            "cannon" => Self::Cannon,
            "blast" => Self::Blast,
            "hurt" => Self::Hurt,
            "core" => Self::Core,
            "danger" => Self::Danger,
            "shield" => Self::Shield,
            "nearby" => Self::Nearby,
            "npc_step" => Self::NpcStep,
            "land" | "npc_land" => Self::NpcLand,
            "npc_power" => Self::NpcPower,
            "bow" => Self::Bow,
            "npc_gun" => Self::NpcGun,
            "bite" => Self::Bite,
            "dig" => Self::Dig,
            "emerge" => Self::Emerge,
            "shell" => Self::Shell,
            "pressure" => Self::Pressure,
            "surge" => Self::Surge,
            "surge_end" => Self::SurgeEnd,
            "release" => Self::Release,
            "projector" => Self::Projector,
            "root" => Self::Root,
            "pop" => Self::Pop,
            "vortex" => Self::Vortex,
            "boss_phase" => Self::BossPhase,
            "slip" => Self::Slip,
            "bell" => Self::TripwireBell,
            "ice" => Self::IceCrackle,
            "leaf" => Self::LeafFold,
            "spark" => Self::CrystalSpark,
            "snap" => Self::DeviceSnap,
            "whizz" => Self::GhostWhizz,
            _ => return None,
        })
    }

    // Independent rates by sound family and stereo sector.
    fn world_group(self) -> Option<usize> {
        Some(match self {
            Self::Danger => 0,
            Self::Power
            | Self::NpcPower
            | Self::Dig
            | Self::Emerge
            | Self::Shell
            | Self::Pressure
            | Self::Heal => 1,
            Self::Cannon | Self::Spit | Self::Sentry | Self::ScrapShot | Self::Bow => 2,
            Self::NpcGun | Self::Bite => 7,
            Self::BossPhase => 8,
            Self::Timber | Self::Plant | Self::Taunt => 5,
            Self::Swipe => 6,
            Self::Blast => 3,
            Self::NpcStep | Self::NpcLand | Self::Jump | Self::Dash | Self::Slip => 4,
            Self::TripwireBell
            | Self::Release
            | Self::Projector
            | Self::Root
            | Self::IceCrackle
            | Self::LeafFold
            | Self::CrystalSpark
            | Self::DeviceSnap
            | Self::GhostWhizz
            | Self::Shield => 9,
            // These warnings must survive a simultaneous heal or explosion.
            Self::Surge => 10,
            Self::Vortex => 11,
            Self::Pop | Self::PopBurst => 12,
            _ => return None,
        })
    }

    fn world_range(self) -> f32 {
        match self {
            Self::NpcStep => 10.,
            Self::NpcLand => 14.,
            Self::Cannon | Self::Blast | Self::PopBurst | Self::Danger => 40.,
            Self::BossPhase => 45.,
            _ => 30.,
        }
    }

    fn interval(self) -> f32 {
        match self {
            Self::Hover | Self::Hit | Self::Critical => 0.065,
            Self::Sizzle => 0.23,
            Self::Kill => 0.11,
            Self::Cannon | Self::Blast => 0.125,
            Self::Core | Self::Danger => 0.48,
            Self::Nearby => 1.25,
            Self::NpcStep | Self::NpcLand => 0.13,
            Self::NpcPower => 0.28,
            Self::TripwireBell => 0.33,
            Self::IceCrackle
            | Self::LeafFold
            | Self::CrystalSpark
            | Self::DeviceSnap
            | Self::GhostWhizz => 0.13,
            Self::BossPhase => 0.55,
            Self::Hurt | Self::Shield => 0.11,
            Self::Step => 0.13,
            Self::Aim => 0.24,
            Self::Slip => 0.38,
            _ => 0.032,
        }
    }
}

impl Mixer {
    fn cue(&mut self, cue: Cue, volume: f32, pan: f32) {
        self.local_cue(cue, volume, pan, "");
    }

    fn local_cue(&mut self, cue: Cue, volume: f32, pan: f32, style: &str) {
        if self.muted || self.volume_fx == 0. || self.stage == Stage::Silent {
            return;
        }
        // Some hits arrive as many simulation events in the same frame.
        let i = cue as usize;
        let interval = (cue.interval() * self.rate) as u64;
        if self.last_cue[i].is_some_and(|last| self.frame.wrapping_sub(last) < interval) {
            return;
        }
        self.last_cue[i] = Some(self.frame);
        self.cue_notes(cue, volume, pan, style, None);
    }

    fn world_cue(&mut self, sound: WorldCue<'_>, group: usize, sector: usize) {
        if self.muted || self.volume_fx == 0. || self.stage == Stage::Silent {
            return;
        }
        // Anonymous weapon cues still share the sector's crowd limit.
        let min_gap = match (sound.cue, sound.style) {
            (Cue::NpcGun, "milho") => 0.040,
            (Cue::NpcGun, "cacau_alt") => 0.055,
            _ => 0.10,
        };
        let interval = (sound.cue.interval().max(min_gap) * self.rate) as u64;
        if self.last_world_cue[group][sector]
            .is_some_and(|last| self.frame.wrapping_sub(last) < interval)
        {
            return;
        }
        self.last_world_cue[group][sector] = Some(self.frame);
        self.cue_notes(sound.cue, sound.volume, sound.pan, sound.style, Some(sound));
    }

    fn cue_notes(
        &mut self,
        cue: Cue,
        volume: f32,
        pan: f32,
        style: &str,
        world: Option<WorldCue<'_>>,
    ) {
        use Cue::*;
        let world_style = world.map(|s| s.style);
        let occluded = world.is_some_and(|s| s.occluded);
        let volume = volume.clamp(0., 1.2);
        let pan = pan.clamp(-1., 1.);
        let position = |note: Note| {
            if world_style.is_some() {
                note.in_world(occluded)
            } else {
                note
            }
        };
        // Give the material the attack. Keep the synthesis behind it to
        // convey pitch, weight and motion, including on small speakers.
        let mut body = volume;
        if let Some(mut note) = cue.material(style, &mut self.random) {
            note.volume *= volume;
            self.add(position(note.pan(pan)));
            body *= match cue {
                Power | NpcPower => 0.25,
                Surge => 1.,
                _ => 0.62,
            };
        }
        let mut tone = |patch, hz, end, duration, gain: f32, lag| {
            self.add(position(
                Note::new(patch, hz, end, duration, body * gain)
                    .pan(pan)
                    .at(lag),
            ));
        };
        use Patch::{Bell, Buzz, Noise, Pluck, Reed, Sine, Wood};
        match cue {
            Hover => tone(Wood, 560., 710., 0.075, 0.105, 0.),
            Back => {
                tone(Wood, 620., 315., 0.13, 0.22, 0.);
                tone(Sine, 310., 225., 0.14, 0.12, 0.035);
            }
            Click => {
                tone(Wood, 490., 320., 0.065, 0.26, 0.);
                tone(Bell, 800., 1150., 0.12, 0.14, 0.04);
            }
            Select => self.chime(&[72, 76], 0.055, 0.19 * volume, pan, 0.24),
            Heal => self.chime_at(
                &[79, 84],
                0.063,
                0.12 * volume,
                pan,
                0.47,
                world_style.map(|_| occluded),
            ),
            Seed => self.chime(&[79, 83, 88], 0.043, 0.18 * volume, pan, 0.25),
            Wave => {
                tone(Reed, 130.8, 130.8, 0.66, 0.18, 0.);
                self.chime(&[60, 67, 72, 76], 0.09, 0.27 * volume, pan, 0.48);
            }
            Rumble => {
                // The two impacts coincide with the ground tremor. Its upper
                // harmonics also carry the cue on small desktop speakers.
                for (lag, weight) in [(0., 1.), (0.31, 0.64)] {
                    tone(Noise, 860., 105., 0.54, 0.34 * weight, lag);
                    tone(Wood, 146., 70., 0.42, 0.28 * weight, lag);
                    tone(Buzz, 74., 36., 0.77, 0.35 * weight, lag);
                }
                tone(Reed, 146.83, 138.59, 1.36, 0.136, 0.16);
                tone(Reed, 110., 92.50, 1.43, 0.121, 0.19);
            }
            Ready => self.chime(&[67, 72, 76, 79], 0.07, 0.20 * volume, pan, 0.33),
            Clear => self.chime(&[67, 72, 76, 79, 84], 0.078, 0.28 * volume, pan, 0.46),
            Win => {
                tone(Reed, 130.81, 130.81, 1.24, 0.20, 0.);
                tone(Reed, 196., 196., 1.10, 0.16, 0.1);
                tone(Sine, 65.4, 65.4, 1.5, 0.17, 0.);
                self.chime(
                    &[60, 64, 67, 72, 76, 79, 84],
                    0.115,
                    0.33 * volume,
                    pan,
                    0.72,
                );
                self.chime(&[72, 76, 79], 0.025, 0.18 * volume, 0.25, 0.96);
            }
            Lose => {
                tone(Reed, 130.8, 98., 1.25, 0.17, 0.);
                self.chime(&[65, 63, 60, 55, 51, 48], 0.19, 0.28 * volume, pan, 0.57);
            }
            Reload => {
                tone(Noise, 2600., 410., 0.10, 0.23, 0.);
                tone(Wood, 310., 195., 0.14, 0.22, 0.05);
                tone(Noise, 5600., 1400., 0.105, 0.19, 0.17);
                tone(Pluck, 230., 385., 0.17, 0.18, 0.21);
            }
            Loaded => {
                tone(Noise, 5900., 1400., 0.06, 0.28, 0.);
                tone(Wood, 530., 854., 0.11, 0.22, 0.022);
            }
            Aim => tone(Noise, 2100., 450., 0.09, 0.17, 0.),
            Jump => {
                tone(Sine, 150., 310., 0.16, 0.20, 0.);
                tone(Noise, 1250., 240., 0.14, 0.13, 0.);
            }
            Step => {
                tone(Noise, 1550., 310., 0.11, 0.42, 0.);
                tone(Wood, 97., 43., 0.11, 0.35, 0.);
            }
            Dash => {
                self.add(position(
                    Note::new(Noise, 3100., 260., 0.38, 0.22 * volume)
                        .pan(pan)
                        .attack(0.055),
                ));
                self.add(position(
                    Note::new(Reed, 395., 87., 0.28, 0.10 * volume).pan(pan),
                ));
            }
            Slip => {
                // A peel slides underfoot, followed by a soft landing and rustle.
                tone(Sine, 320., 780., 0.10, 0.18, 0.);
                tone(Reed, 780., 165., 0.22, 0.15, 0.065);
                tone(Wood, 165., 68., 0.20, 0.25, 0.25);
                tone(Noise, 1100., 190., 0.18, 0.16, 0.25);
                tone(Noise, 1700., 470., 0.19, 0.09, 0.43);
            }
            Sentry => {
                let (patch, pitch) = match world_style.unwrap_or("") {
                    "lirio" | "geada" | "hortela" | "lavanda" => (Bell, 1180.),
                    "orquidea" | "roqueiro" | "apicultor" => (Buzz, 890.),
                    "bambu" | "mergulhador" | "arqueiro" => (Pluck, 1050.),
                    "coco" | "melancia" | "bomba" | "bananeira" | "marujo" => (Wood, 420.),
                    _ => (Wood, 840.),
                };
                tone(patch, pitch, pitch / 3., 0.13, 0.23, 0.);
                tone(Noise, 3100., 620., 0.065, 0.15, 0.);
            }
            NpcStep => {
                tone(Noise, 1430., 240., 0.09, 0.27, 0.);
                tone(Wood, 146., 69., 0.12, 0.36, 0.012);
            }
            NpcLand => {
                tone(Sine, 178., 47., 0.20, 0.44, 0.);
                tone(Noise, 2100., 230., 0.21, 0.34, 0.);
                tone(Wood, 290., 155., 0.105, 0.18, 0.075);
            }
            Surge => {
                tone(Sine, 174., 61., 0.30, 0.16, 0.);
                tone(Bell, 390., 785., 0.29, 0.056, 0.033);
                self.add(position(clip!("surge").note(1., 0.81 * volume).pan(pan)));
            }
            SurgeEnd => {
                tone(Bell, 880., 440., 0.31, 0.23, 0.);
                tone(Sine, 247., 96., 0.30, 0.19, 0.065);
            }
            Release => tone(Wood, 215., 89., 0.15, 0.31, 0.022),
            Projector => {
                tone(Buzz, 170., 690., 0.23, 0.21, 0.);
                tone(Bell, 690., 695., 0.28, 0.15, 0.17);
            }
            Root => {
                tone(Wood, 160., 370., 0.18, 0.28, 0.);
                tone(Bell, 530., 788., 0.24, 0.18, 0.08);
            }
            Pop => tone(Wood, 390., 110., 0.08, 0.42, 0.),
            Vortex => {
                tone(Noise, 3400., 185., 0.49, 0.37, 0.);
                tone(Sine, 230., 58., 0.37, 0.41, 0.02);
            }
            Power | NpcPower => {
                let (patch, pitch) = match style {
                    "geada" | "hortela" | "lavanda" | "lirio" => (Bell, 740.),
                    "milho" | "bomba" | "ferreiro" => (Wood, 148.),
                    "marujo" | "cuspidor" | "vitoria" => (Sine, 215.),
                    "abacaxi" | "cebola" | "pitaya" | "ninja" => (Noise, 2370.),
                    "pimenta" | "roqueiro" => (Buzz, 124.),
                    "bambu" | "mergulhador" | "arqueiro" => (Pluck, 580.),
                    "coco" | "bananeira" | "melancia" => (Wood, 300.),
                    _ => (Buzz, 440.),
                };
                tone(patch, pitch, pitch * 1.42, 0.21, 0.29, 0.);
                tone(Noise, 3300., 690., 0.12, 0.19, 0.04);
                tone(patch, pitch * 1.5, pitch * 0.85, 0.23, 0.18, 0.11);
                // The botanical links and physical placements have a
                // recognisable extra attack, even with no weapons firing.
                // These notes keep the same spatial bus and crowd budget.
                match style {
                    "hortela" => {
                        tone(Wood, 260., 105., 0.33, 0.38, 0.);
                        tone(Sine, 294., 392., 0.42, 0.24, 0.04);
                        tone(Bell, 784., 784., 0.46, 0.25, 0.12);
                    }
                    "lavanda" => {
                        tone(Noise, 2100., 370., 0.29, 0.26, 0.);
                        for (lag, hz) in [(0.04, 523.25), (0.12, 659.25), (0.20, 783.99)] {
                            tone(Bell, hz, hz, 0.35, 0.24, lag);
                        }
                    }
                    "lirio" => {
                        tone(Wood, 280., 100., 0.14, 0.33, 0.);
                        tone(Bell, 1120., 1650., 0.33, 0.30, 0.06);
                        tone(Noise, 3600., 1260., 0.20, 0.22, 0.12);
                    }
                    "arqueiro" => {
                        tone(Pluck, 790., 310., 0.21, 0.42, 0.);
                        for lag in [0.065, 0.19] {
                            tone(Wood, 520., 110., 0.16, 0.36, lag);
                        }
                    }
                    "cuspidor" => {
                        tone(Noise, 1900., 260., 0.24, 0.37, 0.);
                        tone(Buzz, 175., 72., 0.32, 0.34, 0.025);
                        tone(Sine, 130., 330., 0.22, 0.23, 0.14);
                    }
                    _ => {}
                }
            }
            TripwireBell => {
                // Two strikes of the small bell at the actual crossing.
                for (lag, weight) in [(0., 1.), (0.17, 0.62)] {
                    tone(Bell, 1425., 1395., 0.48, 0.39 * weight, lag);
                    tone(Wood, 950., 530., 0.075, 0.31 * weight, lag);
                }
            }
            IceCrackle => {
                tone(Noise, 5300., 1200., 0.16, 0.27, 0.);
                tone(Bell, 1380., 950., 0.22, 0.29, 0.025);
            }
            LeafFold => {
                tone(Noise, 2200., 185., 0.27, 0.34, 0.);
                tone(Wood, 225., 87., 0.24, 0.31, 0.08);
            }
            CrystalSpark => {
                tone(Bell, 1700., 880., 0.20, 0.30, 0.);
                tone(Noise, 6400., 1350., 0.14, 0.20, 0.);
            }
            DeviceSnap => {
                tone(Wood, 470., 85., 0.15, 0.41, 0.);
                tone(Noise, 4900., 460., 0.20, 0.28, 0.018);
            }
            GhostWhizz => {
                tone(Noise, 1300., 3800., 0.23, 0.29, 0.);
                tone(Reed, 192., 680., 0.21, 0.23, 0.025);
            }
            Bow => {
                self.gun_at("arqueiro", volume, pan, world);
            }
            NpcGun => self.gun_at(world_style.unwrap_or(""), volume, pan, world),
            Bite => self.gun_at("dioneia", volume, pan, world),
            Dig => {
                // Loose soil falls in successive, receding scrapes.
                tone(Noise, 2100., 210., 0.23, 0.45, 0.);
                tone(Wood, 185., 64., 0.19, 0.26, 0.04);
                tone(Noise, 1390., 160., 0.31, 0.41, 0.12);
                tone(Noise, 920., 85., 0.22, 0.25, 0.29);
            }
            Emerge => {
                tone(Noise, 970., 85., 0.19, 0.31, 0.);
                tone(Reed, 170., 430., 0.14, 0.20, 0.035);
                tone(Wood, 340., 97., 0.15, 0.44, 0.105);
                tone(Noise, 4350., 380., 0.23, 0.40, 0.105);
            }
            Shell => {
                // Thick shell plates slide and lock in two hard clacks.
                tone(Noise, 2600., 410., 0.11, 0.27, 0.);
                tone(Wood, 380., 145., 0.10, 0.43, 0.046);
                tone(Wood, 230., 95., 0.17, 0.51, 0.162);
                tone(Bell, 570., 420., 0.14, 0.17, 0.168);
            }
            Pressure => {
                tone(Noise, 6200., 1150., 0.36, 0.52, 0.);
                tone(Reed, 190., 680., 0.28, 0.24, 0.04);
                tone(Bell, 1150., 940., 0.16, 0.22, 0.27);
                tone(Noise, 8000., 2800., 0.065, 0.37, 0.30);
            }
            BossPhase => {
                tone(Noise, 1450., 95., 0.60, 0.43, 0.);
                tone(Buzz, 68., 193., 0.72, 0.37, 0.035);
                tone(Reed, 150., 106., 0.68, 0.30, 0.25);
                tone(Reed, 212., 147., 0.58, 0.27, 0.35);
                tone(Wood, 155., 48., 0.34, 0.36, 0.56);
            }
            Spit => {
                tone(Buzz, 355., 125., 0.28, 0.23, 0.);
                tone(Sine, 440., 160., 0.22, 0.13, 0.);
                tone(Noise, 1850., 290., 0.18, 0.15, 0.);
            }
            Timber => {
                tone(Wood, 240., 67., 0.20, 0.34, 0.);
                tone(Noise, 2380., 245., 0.15, 0.19, 0.012);
                tone(Wood, 430., 130., 0.14, 0.20, 0.046);
            }
            Taunt => {
                // Short rising call and teasing downward answer.
                tone(Reed, 535., 896., 0.136, 0.29, 0.);
                tone(Reed, 852., 420., 0.20, 0.29, 0.144);
                tone(Wood, 300., 196., 0.082, 0.18, 0.008);
                tone(Bell, 1280., 980., 0.14, 0.10, 0.135);
            }
            Assemble => {
                tone(Wood, 361., 75., 0.145, 0.41, 0.);
                tone(Noise, 4700., 1680., 0.068, 0.23, 0.046);
                tone(Buzz, 149., 502., 0.294, 0.17, 0.08);
                tone(Wood, 480., 180., 0.08, 0.37, 0.378);
                tone(Bell, 1290., 1160., 0.18, 0.24, 0.4);
            }
            ScrapShot => {
                tone(Noise, 4240., 431., 0.128, 0.23, 0.);
                tone(Buzz, 610., 65., 0.093, 0.24, 0.);
                tone(Wood, 251., 87., 0.137, 0.39, 0.);
                tone(Bell, 1570., 1110., 0.123, 0.11, 0.042);
            }
            Swipe if matches!(world_style, Some("almirante")) => {
                tone(Noise, 1750., 172., 0.28, 0.43, 0.);
                tone(Wood, 178., 52., 0.22, 0.39, 0.018);
                tone(Bell, 543., 284., 0.39, 0.23, 0.025);
            }
            Swipe if matches!(world_style, Some("sucata")) => {
                tone(Noise, 1950., 119., 0.28, 0.40, 0.);
                tone(Sine, 142., 46., 0.40, 0.46, 0.);
                tone(Wood, 241., 65., 0.22, 0.28, 0.032);
                tone(Bell, 370., 188., 0.36, 0.18, 0.064);
            }
            Swipe if matches!(world_style, Some("matriarca")) => {
                tone(Noise, 3200., 660., 0.19, 0.3, 0.);
                tone(Pluck, 740., 185., 0.24, 0.32, 0.);
                for (i, hz) in [988., 1480., 1976.].into_iter().enumerate() {
                    tone(Bell, hz, hz * 0.86, 0.33, 0.17, i as f32 * 0.049);
                }
            }
            Swipe if matches!(world_style, Some("faroleiro")) => {
                tone(Buzz, 1130., 122., 0.21, 0.24, 0.);
                tone(Noise, 3440., 171., 0.16, 0.39, 0.02);
                tone(Sine, 268., 69., 0.23, 0.3, 0.);
            }
            Swipe => {
                let heavy = matches!(
                    world_style,
                    Some("ferreiro" | "sucata" | "bruto" | "maquinista")
                );
                tone(
                    Noise,
                    if heavy { 1120. } else { 2600. },
                    320.,
                    0.19,
                    0.38,
                    0.,
                );
                tone(Reed, if heavy { 258. } else { 435. }, 82., 0.138, 0.205, 0.);
                if matches!(
                    world_style,
                    Some("ferreiro" | "ninja" | "marujo" | "escudo")
                ) {
                    tone(Bell, 970., 600., 0.155, 0.15, 0.023);
                }
            }
            Plant => {
                tone(Wood, 260., 76., 0.19, 0.42, 0.);
                self.chime(&[76, 79], 0.06, 0.26 * volume, pan, 0.35);
            }
            Kill => {
                tone(Pluck, 360., 910., 0.13, 0.25, 0.);
                tone(Bell, 760., 1210., 0.18, 0.15, 0.060);
            }
            Critical => self.chime(&[81, 88], 0.048, 0.24 * volume, pan, 0.22),
            Sizzle => {
                self.add(position(
                    Note::new(Noise, 5100., 1450., 0.135, 0.28 * volume)
                        .attack(0.014)
                        .pan(pan),
                ));
            }
            Hit => {
                tone(Wood, 880., 442., 0.075, 0.22, 0.);
                tone(Noise, 7600., 2400., 0.050, 0.13, 0.);
            }
            PopBurst => {
                tone(Sine, 160., 42., 0.41, 0.55, 0.);
                for (lag, speed) in [(0., 0.75), (0.05, 1.), (0.14, 0.83), (0.19, 1.17)] {
                    self.add(position(
                        clip!("kernel").note(speed, 0.66 * volume).pan(pan).at(lag),
                    ));
                }
            }
            Cannon | Blast => {
                tone(Noise, 2600., 140., 0.52, 0.52, 0.);
                tone(Sine, 138., 32., 0.56, 0.56, 0.);
                tone(Noise, 750., 48., 0.78, 0.27, 0.025);
                self.add(position(
                    Note::new(Noise, 3200., 210., 0.48, 0.13 * volume)
                        .pan(if world_style.is_some() {
                            pan
                        } else {
                            -pan * 0.4
                        })
                        .at(0.11)
                        .attack(0.04),
                ));
            }
            Hurt => {
                tone(Noise, 2150., 180., 0.23, 0.38, 0.);
                tone(Reed, 151., 59., 0.27, 0.39, 0.);
            }
            Shield => {
                tone(Buzz, 540., 390., 0.19, 0.21, 0.);
                tone(Bell, 1020., 820., 0.16, 0.13, 0.);
            }
            Core | Danger => {
                let hz = match (cue, world_style) {
                    (Core, _) => 408.,
                    (Danger, Some("sucata")) => 269.,
                    (Danger, Some("matriarca")) => 740.,
                    (Danger, Some("almirante")) => 392.,
                    (Danger, Some("faroleiro")) => 625.,
                    _ => 525.,
                };
                tone(Reed, hz, hz * 0.81, 0.16, 0.36, 0.);
                tone(Reed, hz, hz * 0.81, 0.19, 0.31, 0.20);
                tone(Sine, hz * 0.5, hz * 0.5, 0.37, 0.16, 0.);
            }
            Nearby => {
                tone(Buzz, 101., 73., 0.32, 0.25, 0.);
                tone(Noise, 780., 150., 0.42, 0.19, 0.045);
                tone(Wood, 75., 54., 0.18, 0.13, 0.19);
            }
        }
    }

    fn chime(&mut self, keys: &[i32], spacing: f32, gain: f32, pan: f32, duration: f32) {
        self.chime_at(keys, spacing, gain, pan, duration, None);
    }

    fn chime_at(
        &mut self,
        keys: &[i32],
        spacing: f32,
        gain: f32,
        pan: f32,
        duration: f32,
        world: Option<bool>,
    ) {
        let position = |note: Note| match world {
            Some(occluded) => note.in_world(occluded),
            None => note,
        };
        for (i, &key) in keys.iter().enumerate() {
            let hz = midi(key);
            let spread = if i % 2 == 0 { -0.15 } else { 0.15 };
            self.add(position(
                Note::new(Patch::Bell, hz, hz, duration, gain)
                    .pan(pan + spread)
                    .at(i as f32 * spacing),
            ));
            self.add(position(
                Note::new(Patch::Sine, hz, hz, duration * 0.85, gain * 0.35)
                    .pan(pan)
                    .at(i as f32 * spacing),
            ));
        }
    }

    fn gun(&mut self, id: &str) {
        self.gun_at(id, 1., 0.10, None);
    }

    fn preview_weapon(&mut self, id: &str) {
        self.stop_preview();
        if self.muted || self.volume_fx == 0. || self.stage != Stage::Menu {
            return;
        }
        for &delay in demonstration_shots(id) {
            self.weapon_notes(id, 0.91, 0., Bus::Preview, None, delay);
        }
    }

    fn stop_preview(&mut self) {
        for voice in self
            .voices
            .iter_mut()
            .filter(|v| v.active() && v.bus == Bus::Preview)
        {
            // Future shots from the previous selection are simply dropped.
            // The currently audible shots get a short release.
            if voice.delay > 0 {
                *voice = Voice::EMPTY;
            } else {
                voice.fade_rate = 1. / (self.rate * 0.025);
            }
        }
    }

    fn update_game(&mut self, game: &Game, events: &[Event], dt: f32) {
        let world = World::from_id(&game.config.map);
        if self.world != world {
            self.set_world(world);
        }
        let result = ResultCue::from_game(game);
        if let Some(result) = result {
            // A network match can finish while the options panel is still
            // open. Consume the one-shot only once the game becomes audible.
            if !self.result_announced && self.stage == Stage::Play {
                self.start_result(result);
                self.result_announced = true;
            }
        } else if self.result_announced {
            // The return leg starts on the same mixer. Release the old
            // announcement and resume the score from the new round.
            self.stop_result();
            self.result_announced = false;
            self.match_music = Default::default();
            self.restart_score();
            self.until_world = self.rate * 0.75;
        }
        if result.is_none() {
            // Restarting from pause replaces the simulation without passing
            // through the menu. Resuming the same match keeps its clock.
            if game.time < self.match_time {
                self.match_music = Default::default();
                self.restart_score();
            }
            self.match_time = game.time;
            let quiet = self.match_music.level == 0.;
            self.match_music.update(game, dt);
            if quiet && self.match_music.level > 0. {
                self.restart_score();
            }
        }
        let mut nearby = 0.;
        let mut boss = game.hard_wave();
        for enemy in game.alive().filter(|e| e.valid() && !e.hidden()) {
            let distance = game.player.pos.distance(enemy.pos);
            if distance < 12. {
                nearby += 1.;
            }
            boss |= enemy.d.boss;
        }
        self.mode = MusicMode::from_game(&game.mode, game.mission.prep > 0., boss);
        let risk = 1. - game.player.hp / game.player.hp_max.max(1.);
        self.tension = (risk * 0.55 + nearby * 0.10 + if boss { 0.35 } else { 0. }).clamp(0., 1.);
        let mut world_cues = WorldCues::default();
        for event in events {
            match event.kind.as_str() {
                "sound" => {
                    if let Some(cue) = Cue::from_name(&event.name) {
                        if self.result_announced && matches!(cue, Cue::Win | Cue::Lose | Cue::Clear)
                        {
                            continue;
                        }
                        if event.source == "world" {
                            if event.id != 0
                                && game
                                    .alive()
                                    .any(|e| e.id == event.id && (!e.valid() || e.hidden()))
                            {
                                continue;
                            }
                            let style = if matches!(cue, Cue::NpcGun)
                                && event.id != 0
                                && matches!(event.style.as_str(), "cacau" | "maquinista")
                            {
                                let alternate = game.enemies.iter().chain(&game.allies).any(|e| {
                                    e.id == event.id && e.kind == event.style && e.form == 1
                                });
                                weapon_variant(&event.style, alternate)
                            } else {
                                &event.style
                            };
                            let mut sound =
                                WorldCue::new(game, cue, event.pos, event.volume, style);
                            sound.actor = event.id;
                            if event.style == "fort"
                                && sound.occluded
                                && game.defense_clear(game.eye(), event.id)
                            {
                                sound.occluded = false;
                                sound.volume /= 0.60;
                            }
                            sound.submit(self, &mut world_cues);
                        } else {
                            let pan = if matches!(cue, Cue::Core) {
                                spatial_pan(game, game.core.pos)
                            } else {
                                0.
                            };
                            self.local_cue(cue, event.volume, pan, &game.hero.id);
                        }
                    }
                }
                // Dioneia's swing begins here; only its contact emits the bite.
                "shot" if event.name != "dioneia" => {
                    self.gun(weapon_variant(&event.name, game.player.alternate));
                }
                "damage" if matches!(event.source.as_str(), "gun" | "blast") => {
                    let cue = if event.head {
                        Cue::Critical
                    } else if event.source == "gun" && game.hero.id == "pimenta" {
                        Cue::Sizzle
                    } else {
                        Cue::Hit
                    };
                    self.cue(cue, 1., 0.);
                }
                "kill" => self.cue(Cue::Kill, 1., spatial_pan(game, event.pos) * 0.35),
                "hurt" => self.cue(
                    if event.absorbed {
                        Cue::Shield
                    } else {
                        Cue::Hurt
                    },
                    1.,
                    spatial_pan(game, event.pos),
                ),
                "explosion" => {
                    WorldCue::new(
                        game,
                        if event.style == "popcorn" {
                            Cue::PopBurst
                        } else {
                            Cue::Blast
                        },
                        event.pos,
                        (0.42 + event.r * 0.08).min(1.),
                        &event.style,
                    )
                    .submit(self, &mut world_cues);
                }
                _ => {}
            }
        }
        for (group, sectors) in world_cues.sectors.into_iter().enumerate() {
            for (sector, sound) in sectors.into_iter().enumerate() {
                if let Some(sound) = sound {
                    self.world_cue(sound, group, sector);
                }
            }
        }
    }
}

#[derive(Default)]
struct WorldCues<'a> {
    sectors: [[Option<WorldCue<'a>>; PAN_SECTORS]; WORLD_GROUPS],
    shooters: [u64; WORLD_VOICES],
}

#[derive(Clone, Copy)]
struct WorldCue<'a> {
    actor: u64,
    onset: f32,
    cue: Cue,
    pan: f32,
    volume: f32,
    occluded: bool,
    style: &'a str,
}

impl<'a> WorldCue<'a> {
    fn new(game: &Game, cue: Cue, pos: Vec3, volume: f32, style: &'a str) -> Self {
        // Human LAN partners retain the event name "power" in the protocol.
        // At another listener, use the same spatial, material-aware cue as
        // a bot instead of dropping it through the world-family filter.
        let cue = if matches!(cue, Cue::Power) {
            Cue::NpcPower
        } else {
            cue
        };
        let pan = spatial_pan(game, pos);
        let distance = game.eye().distance(pos);
        let range = cue.world_range();
        let falloff = (1. - distance / range).clamp(0., 1.);
        let attenuation = falloff / (1. + distance / 7.);
        let occluded =
            !broto_sim::space::visible_segment(&game.world.obstacles, game.eye(), pos, 0.);
        Self {
            actor: 0,
            onset: 0.,
            cue,
            pan,
            volume: volume * attenuation * if occluded { 0.60 } else { 1. },
            occluded,
            style,
        }
    }

    fn submit(mut self, mixer: &mut Mixer, cues: &mut WorldCues<'a>) {
        let Some(group) = self.cue.world_group() else {
            return;
        };
        if self.volume < 0.018 {
            return;
        }
        // Each muzzle event is one shot. Several snapshots can arrive together,
        // so space attacks by the same actor without silencing nearby shooters.
        // The continuous flame already coalesces by actor in the voice pool.
        if matches!(self.cue, Cue::NpcGun) && (self.actor != 0 || self.style == "pimenta") {
            if self.style != "pimenta" {
                let previous = cues.shooters.iter().filter(|&&id| id == self.actor).count();
                let Some(slot) = cues.shooters.iter_mut().find(|id| **id == 0) else {
                    return;
                };
                *slot = self.actor;
                self.onset = previous as f32 * self.cue.interval();
            }
            mixer.gun_at(self.style, self.volume, self.pan, Some(self));
            return;
        }
        let sector = if self.pan < -0.27 {
            0
        } else if self.pan > 0.27 {
            2
        } else {
            1
        };
        let slot = &mut cues.sectors[group][sector];
        if slot.is_none_or(|previous| self.volume > previous.volume) {
            *slot = Some(self);
        }
    }
}

fn spatial_pan(game: &Game, pos: Vec3) -> f32 {
    let delta = pos - game.player.pos;
    let horizontal = (delta.x * delta.x + delta.z * delta.z).sqrt();
    // Player forward is (sin(yaw), 0, -cos(yaw)).
    let lateral = delta.x * game.player.yaw.cos() + delta.z * game.player.yaw.sin();
    (lateral / horizontal.max(1.) * 0.88).clamp(-0.88, 0.88)
}

/// Contact times relative to the first shot. The book animation and mixer
/// share the same timing as the burst weapons use during play.
pub(crate) fn demonstration_shots(id: &str) -> &'static [f32] {
    match id {
        "milho" => &[0., 0.069, 0.138],
        "maracuja" => &[0., 0.158],
        _ => &[0.],
    }
}

pub struct Sound {
    #[cfg(not(target_arch = "wasm32"))]
    device: Option<AudioDevice<Mixer>>,
    #[cfg(target_arch = "wasm32")]
    mixer: Option<Box<Mixer>>,
}

impl Sound {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(sdl: &sdl2::Sdl) -> Self {
        let desired = AudioSpecDesired {
            freq: Some(48_000),
            channels: Some(2),
            samples: Some(512),
        };
        let device = sdl.audio().ok().and_then(|audio| {
            audio
                .open_playback(None, &desired, |spec| Mixer::new(spec.freq, spec.channels))
                .ok()
        });
        if let Some(device) = &device {
            device.resume();
        }
        Self { device }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn new_web(sample_rate: u32) -> Self {
        let mixer = i32::try_from(sample_rate)
            .ok()
            .filter(|&rate| rate > 0)
            .map(|rate| Box::new(Mixer::new(rate, 2)));
        Self { mixer }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn render_web(&mut self, frames: u32) -> Vec<f32> {
        let Some(samples) = (frames as usize).checked_mul(2) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if out.try_reserve_exact(samples).is_err() {
            return out;
        }
        out.resize(samples, 0.);
        self.with_mixer(|mixer| mixer.render(&mut out));
        out
    }

    pub fn available(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.device.is_some()
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.mixer.is_some()
        }
    }

    fn with_mixer(&mut self, update: impl FnOnce(&mut Mixer)) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(device) = &mut self.device {
            update(&mut device.lock());
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(mixer) = &mut self.mixer {
            update(mixer);
        }
    }

    pub fn configure(&mut self, settings: &Settings) {
        self.with_mixer(|mixer| {
            mixer.volume_music = settings.music.clamp(0, 100) as f32 / 100.;
            mixer.volume_fx = settings.fx.clamp(0, 100) as f32 / 100.;
            mixer.muted = settings.muted;
        });
    }

    pub fn mode(&mut self, stage: &str) {
        let stage = match stage {
            "menu" => Stage::Menu,
            "play" => Stage::Play,
            "pause" => Stage::Pause,
            "silent" => Stage::Silent,
            _ => return,
        };
        self.with_mixer(|mixer| mixer.set_stage(stage));
    }

    pub fn play(&mut self, name: &str) {
        if let Some(cue) = Cue::from_name(name) {
            self.with_mixer(|mixer| mixer.cue(cue, 1., 0.));
        }
    }

    pub fn preview_weapon(&mut self, id: &str) {
        self.with_mixer(|mixer| mixer.preview_weapon(id));
    }

    pub fn stop_preview(&mut self) {
        self.with_mixer(|mixer| mixer.stop_preview());
    }

    pub fn tick(&mut self, game: &Game, events: &[Event], dt: f32) {
        self.with_mixer(|mixer| mixer.update_game(game, events, dt));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn audio_game(obstacles: Vec<broto_sim::Obstacle>) -> Game {
        let mut game = Game::new(broto_sim::Config::default(), 42);
        let mut world = game.world.clone();
        world.obstacles = obstacles;
        game.world = world;
        game.player.pos = Vec3::ZERO;
        game.player.yaw = 0.;
        game.enemies.clear();
        game
    }

    fn sound_event(name: &str, pos: Vec3) -> Event {
        Event {
            kind: "sound".into(),
            name: name.into(),
            source: "world".into(),
            pos,
            volume: 1.,
            ..Default::default()
        }
    }

    #[test]
    fn slip_sound_marks_the_local_slide_and_landing() {
        let game = audio_game(vec![]);
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Pause);
        let events = [Event {
            kind: "sound".into(),
            name: "slip".into(),
            volume: 0.85,
            ..Default::default()
        }];

        mixer.update_game(&game, &events, 0.016);
        mixer.update_game(&game, &events, 0.016);
        let voices: Vec<_> = mixer.voices.iter().filter(|v| v.active()).collect();
        assert_eq!(voices.len(), 6);
        assert!(voices.iter().all(|v| {
            v.bus == Bus::Effects
                && (v.left - v.right).abs() < 0.00001
                && v.length + v.delay <= (0.76 * mixer.rate) as u32
        }));
        assert!(voices
            .iter()
            .any(|v| v.patch == Patch::Wood && v.delay == (0.25 * mixer.rate) as u32));

        let mut slide_peak = 0f32;
        let mut landing_peak = 0f32;
        let mut out = [0.; 960];
        for block in 0..76 {
            mixer.render(&mut out);
            assert!(out.iter().all(|x| x.is_finite() && x.abs() < 0.35));
            let peak = out.iter().fold(0f32, |peak, x| peak.max(x.abs()));
            if block < 20 {
                slide_peak = slide_peak.max(peak);
            }
            if (25..40).contains(&block) {
                landing_peak = landing_peak.max(peak);
            }
        }
        assert!(slide_peak > 0.02 && landing_peak > 0.02);
        assert!(!mixer.voices.iter().any(Voice::active));
    }

    #[test]
    fn result_cues_are_distinct_audible_and_play_once() {
        for (won, draw, expected, legacy, lead, key) in [
            (true, false, ResultCue::Win, "win", Patch::Bell, 60),
            (false, false, ResultCue::Loss, "lose", Patch::Reed, 67),
            (false, true, ResultCue::Draw, "clear", Patch::Glass, 69),
        ] {
            let mut game = audio_game(vec![]);
            game.over = Some(broto_sim::Outcome {
                won,
                draw,
                reason: String::new(),
            });
            game.result_left = broto_sim::RESULT_TIME;
            let mut mixer = Mixer::new(48_000, 2);
            mixer.set_stage(Stage::Play);
            let events = [Event {
                kind: "sound".into(),
                name: legacy.into(),
                volume: 1.,
                ..Default::default()
            }];
            assert_eq!(ResultCue::from_game(&game), Some(expected));
            mixer.update_game(&game, &events, 0.016);
            mixer.update_game(&game, &events, 0.016);
            let notes: Vec<_> = mixer.voices.iter().filter(|v| v.active()).collect();
            assert_eq!(notes.len(), 14, "{expected:?}");
            assert!(notes.iter().all(|v| v.bus.is_result()));
            assert!(notes.iter().any(|v| {
                v.patch == lead
                    && v.delay == (0.10 * mixer.rate) as u32
                    && (v.hz * mixer.rate - midi(key)).abs() < 0.01
            }));

            let mut out = [0.; 960];
            let mut peak = 0f32;
            let mut energy = 0.;
            for block in 0..350 {
                mixer.render(&mut out);
                for sample in out {
                    assert!(sample.is_finite() && sample.abs() < 1.);
                    if block < 240 {
                        peak = peak.max(sample.abs());
                        energy += sample * sample;
                    }
                }
            }
            assert!(
                peak > 0.10 && energy > 100.,
                "{expected:?}: peak {peak}, energy {energy}"
            );
            assert_eq!(mixer.step, 0);
            mixer.update_game(&game, &events, 0.016);
            assert!(!mixer.voices.iter().any(|v| v.active() && v.bus.is_result()));
        }
    }

    #[test]
    fn result_mix_preserves_announcement_under_dense_combat() {
        let mut game = audio_game(vec![]);
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Play);
        mixer.volume_fx = 1.;
        mixer.volume_music = 1.;
        let mut out = [0.; 960];
        for _ in 0..30 {
            mixer.render(&mut out);
        }
        assert!(mixer.gain_music > 0.5);
        for _ in 0..48 {
            mixer.gun("melancia");
            mixer.gun("milho");
        }
        game.finish(true, "teste");
        mixer.update_game(&game, &game.events, 0.016);
        for _ in 0..48 {
            mixer.gun("melancia");
        }
        assert_eq!(
            mixer
                .voices
                .iter()
                .filter(|v| v.active() && v.bus.is_result())
                .count(),
            14
        );
        let mut shot_peak = 0f32;
        for block in 0..350 {
            if block < 240 && block % 10 == 0 {
                mixer.gun("milho");
            } else if block == 315 {
                mixer.gun("melancia");
            }
            mixer.render(&mut out);
            for sample in out {
                assert!(sample.is_finite() && sample.abs() < 1.);
                if block > 315 {
                    shot_peak = shot_peak.max(sample.abs());
                }
            }
        }
        assert!(mixer.result_mix > 0.99 && mixer.gain_music < 0.001);
        assert!(shot_peak > 0.025, "shot peak {shot_peak}");
    }

    #[test]
    fn result_cue_cancels_and_resumes_score_on_escort_round_change() {
        let mut game = Game::new(
            broto_sim::Config {
                mode: "escolta".into(),
                ..Default::default()
            },
            19,
        );
        game.mission.cart.attacking = true;
        game.mission.cart.index = game.mission.cart.path.len();
        game.result_left = broto_sim::RESULT_TIME;
        assert_eq!(ResultCue::from_game(&game), Some(ResultCue::Win));
        game.mission.cart.attacking = false;
        assert_eq!(ResultCue::from_game(&game), Some(ResultCue::Loss));

        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Play);
        mixer.update_game(&game, &[], 0.016);
        let mut out = [0.; 960];
        for _ in 0..20 {
            mixer.render(&mut out);
        }
        game.result_left = 0.;
        mixer.update_game(&game, &[], 0.016);
        assert!(mixer
            .voices
            .iter()
            .filter(|v| v.active() && v.bus.is_result())
            .all(|v| v.delay == 0 && v.fade_rate > 0.));
        for _ in 0..50 {
            mixer.render(&mut out);
        }
        assert!(!mixer.voices.iter().any(|v| v.active() && v.bus.is_result()));
        assert!(mixer.step > 0 && mixer.gain_music > 0.1 && mixer.result_mix < 0.001);

        game.over = Some(broto_sim::Outcome {
            won: false,
            draw: true,
            reason: String::new(),
        });
        game.result_left = broto_sim::RESULT_TIME;
        mixer.update_game(&game, &[], 0.016);
        assert!(mixer.voices.iter().any(|v| v.active() && v.bus.is_result()));
        mixer.set_stage(Stage::Pause);
        for _ in 0..10 {
            mixer.render(&mut out);
        }
        mixer.set_stage(Stage::Play);
        mixer.update_game(&game, &[], 0.016);
        assert!(!mixer.voices.iter().any(|v| v.active() && v.bus.is_result()));
    }

    #[test]
    fn result_cue_respects_muting_and_zero_volumes() {
        let mut game = audio_game(vec![]);
        game.finish(false, "teste");
        for muted in [false, true] {
            let mut mixer = Mixer::new(48_000, 2);
            mixer.set_stage(Stage::Play);
            mixer.muted = muted;
            mixer.volume_fx = if muted { 1. } else { 0. };
            mixer.volume_music = mixer.volume_fx;
            mixer.update_game(&game, &game.events, 0.016);
            assert!(!mixer.voices.iter().any(Voice::active));
            let mut out = [0.; 960];
            mixer.render(&mut out);
            assert!(out.iter().all(|sample| sample.abs() < 1e-5));
        }
    }

    #[test]
    fn human_lan_power_is_audible_for_allies_and_opponents() {
        use broto_sim::{Config, Input};
        for ally in [false, true] {
            let host = Config {
                mode: "equipes".into(),
                map: "vila".into(),
                side: if ally {
                    "plant".into()
                } else {
                    "zombie".into()
                },
                plant: "milho".into(),
                fighter: "maquinista".into(),
                ..Default::default()
            };
            let guest = Config {
                side: "plant".into(),
                plant: "hortela".into(),
                ..host.clone()
            };
            let mut game = Game::new_lan(host, guest, 37).unwrap();
            game.time = 12.;
            game.player.pos = Vec3::new(4., 0., -1.);
            game.player.yaw = -std::f32::consts::FRAC_PI_2;
            game.player.spawn_protection = 0.;
            game.player.grounded = true;
            game.player.hp *= 0.5;
            let id = game.partner_id().unwrap();
            for z in game.allies.iter_mut().chain(&mut game.enemies) {
                if z.id == id {
                    z.pos = Vec3::new(-2., 0., -1.);
                    z.hp *= 0.5;
                    z.spawn_protection = 0.;
                } else {
                    z.hp = 0.;
                    z.death = 1.;
                    z.respawn_wait = 35.;
                }
            }
            game.partner_look(std::f32::consts::FRAC_PI_2, -0.08);
            game.events.clear();
            game.step_lan(
                1. / 60.,
                &Input::default(),
                &Input {
                    power: true,
                    ..Default::default()
                },
            );
            let event = game
                .events
                .iter()
                .find(|e| {
                    e.kind == "sound" && e.source == "world" && e.name == "power" && e.id == id
                })
                .expect("LAN activation sound");
            assert_eq!(event.style, "hortela");

            let mut mixer = Mixer::new(48_000, 2);
            mixer.set_stage(Stage::Pause);
            mixer.volume_fx = 1.;
            mixer.update_game(&game, std::slice::from_ref(event), 1. / 60.);
            let voices: Vec<_> = mixer.voices.iter().filter(|v| v.active()).collect();
            assert!(voices.len() >= 6);
            assert!(voices.iter().all(|v| v.bus == Bus::WorldEffects));
            let mut buffer = [0.; 1024];
            let mut peak = 0.0_f32;
            for _ in 0..48 {
                mixer.render(&mut buffer);
                peak = buffer.iter().fold(peak, |p, &x| p.max(x.abs()));
            }
            assert!(peak > 0.015, "ally={ally} peak={peak}");
        }
    }

    #[test]
    fn activation_timbre_matches_bot_and_local_power_keeps_its_own_bus() {
        let game = audio_game(vec![]);
        for hero in ["hortela", "lavanda", "arqueiro", "cuspidor", "lirio"] {
            let mut event = sound_event("power", Vec3::new(3., 1.3, 0.));
            event.style = hero.into();
            let mut partner = Mixer::new(48_000, 2);
            let mut bot = Mixer::new(48_000, 2);
            partner.set_stage(Stage::Pause);
            bot.set_stage(Stage::Pause);
            partner.update_game(&game, std::slice::from_ref(&event), 0.016);
            event.name = "npc_power".into();
            bot.update_game(&game, std::slice::from_ref(&event), 0.016);
            let a: Vec<_> = partner.voices.iter().filter(|v| v.active()).collect();
            let b: Vec<_> = bot.voices.iter().filter(|v| v.active()).collect();
            assert!(a.len() >= 6, "{hero}");
            assert!(a.iter().map(|v| v.patch).eq(b.iter().map(|v| v.patch)));
            assert!(a
                .iter()
                .all(|v| v.bus == Bus::WorldEffects && v.right > v.left));
        }

        let mut event = sound_event("power", Vec3::ZERO);
        event.source.clear();
        let mut local = Mixer::new(48_000, 2);
        local.set_stage(Stage::Pause);
        local.update_game(&game, &[event], 0.016);
        let voices: Vec<_> = local.voices.iter().filter(|v| v.active()).collect();
        assert!(!voices.is_empty());
        assert!(voices.iter().all(|v| v.bus == Bus::Effects));
    }

    #[test]
    fn shared_equipment_motion_and_artifact_events_use_spatial_voices() {
        let game = audio_game(vec![]);
        for cue in [
            "jump",
            "dash",
            "swipe",
            "shell",
            "pressure",
            "dig",
            "emerge",
            "danger",
            "surge",
            "heal",
            "bell",
            "ice",
            "leaf",
            "spark",
            "snap",
            "whizz",
            "shield",
            "projector",
            "root",
            "release",
            "pop",
            "vortex",
            "bite",
        ] {
            let mut mixer = Mixer::new(48_000, 2);
            mixer.set_stage(Stage::Pause);
            mixer.update_game(&game, &[sound_event(cue, Vec3::new(-3., 1.3, 0.))], 0.016);
            let voices: Vec<_> = mixer.voices.iter().filter(|v| v.active()).collect();
            assert!(!voices.is_empty(), "{cue}");
            assert!(
                voices
                    .iter()
                    .all(|v| v.bus == Bus::WorldEffects && v.left > v.right),
                "{cue}"
            );
        }
    }

    #[test]
    fn new_world_cues_are_finite_and_directional() {
        let game = audio_game(vec![]);
        for name in [
            "sentry",
            "spit",
            "cannon",
            "danger",
            "npc_step",
            "npc_land",
            "vortex",
            "projector",
            "release",
            "pop",
            "root",
            "npc_power",
            "bow",
            "boss_phase",
        ] {
            for side in [-1., 1.] {
                let mut mixer = Mixer::new(48_000, 2);
                mixer.volume_fx = 1.;
                mixer.set_stage(Stage::Pause);
                let pos = Vec3::new(side * 3., 1.3, 0.);
                mixer.update_game(&game, &[sound_event(name, pos)], 0.016);
                let mut out = [0.; 1024];
                let mut energy = [0.; 2];
                for _ in 0..48 {
                    mixer.render(&mut out);
                    for pair in out.chunks_exact(2) {
                        for i in 0..2 {
                            assert!(pair[i].is_finite() && pair[i].abs() < 1.);
                            energy[i] += pair[i] * pair[i];
                        }
                    }
                }
                let channel = if side > 0. { 1 } else { 0 };
                assert!(energy[channel] > 0.01, "{name}");
                assert!(energy[channel] > 4. * energy[1 - channel], "{name}");
            }
        }
    }

    #[test]
    fn concurrent_healing_and_blast_do_not_hide_ability_cues() {
        let game = audio_game(vec![]);
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Pause);
        let pos = Vec3::new(0., 1.3, -2.);
        let blast = Event {
            kind: "explosion".into(),
            pos,
            r: 3.,
            ..Default::default()
        };
        mixer.update_game(&game, std::slice::from_ref(&blast), 0.016);
        mixer.render(&mut [0.; 5760]);
        let mut surge = sound_event("surge", pos);
        surge.style = "milho".into();
        let events = [
            sound_event("heal", pos),
            surge,
            sound_event("vortex", pos),
            Event {
                style: "popcorn".into(),
                ..blast
            },
        ];
        mixer.update_game(&game, &events, 0.016);
        for clip in [
            clip!("surge"),
            clip!("vortex"),
            clip!("kernel"),
            clip!("healing"),
        ] {
            assert!(mixer
                .voices
                .iter()
                .any(|v| v.active() && v.patch == Patch::Sample(clip)));
        }
    }

    #[test]
    fn each_map_has_a_distinct_bed_that_ducks_in_combat_and_fades_on_exit() {
        let mut mixer = Mixer::new(44_100, 2);
        mixer.set_stage(Stage::Play);
        mixer.volume_music = 0.;
        let mut seen = vec![];
        for map in &broto_sim::data().maps {
            mixer.set_world(World::from_id(&map.id));
            mixer.tension = 0.;
            mixer.until_world = 0.;
            let mut out = [0.; 882];
            for _ in 0..30 {
                mixer.render(&mut out);
            }
            let mut beds = mixer
                .voices
                .iter()
                .filter(|v| v.active() && v.bus == Bus::Ambience);
            let bed = beds.next().unwrap().patch;
            assert!(matches!(bed, Patch::Sample(_)) && beds.next().is_none());
            assert!(!seen.contains(&bed), "{}", map.id);
            seen.push(bed);
            let gain = mixer.gain_ambience;
            mixer.tension = 1.;
            for _ in 0..30 {
                mixer.render(&mut out);
            }
            assert!(gain > 0. && mixer.gain_ambience < gain * 0.56);
        }
    }

    #[test]
    fn form_changes_emit_audible_local_cues() {
        let game = audio_game(vec![]);
        for name in ["dig", "emerge", "shell", "pressure"] {
            let mut mixer = Mixer::new(48_000, 2);
            mixer.volume_fx = 1.;
            mixer.set_stage(Stage::Pause);
            let event = Event {
                kind: "sound".into(),
                name: name.into(),
                volume: 1.,
                ..Default::default()
            };
            mixer.update_game(&game, &[event], 0.016);
            assert!(mixer
                .voices
                .iter()
                .filter(|v| v.active())
                .all(|v| { v.bus == Bus::Effects && (v.left - v.right).abs() < 0.00001 }));
            let mut out = [0.; 1024];
            let mut peak = 0f32;
            for _ in 0..48 {
                mixer.render(&mut out);
                for sample in out {
                    assert!(sample.is_finite() && sample.abs() < 1., "{name}");
                    peak = peak.max(sample.abs());
                }
            }
            assert!(peak > 0.03, "{name} peak {peak}");
        }
    }

    #[test]
    fn world_distance_and_walls_reduce_volume() {
        let clear = audio_game(vec![]);
        let blocked = audio_game(vec![broto_sim::Obstacle {
            x: 2.,
            z: 0.,
            w: 0.5,
            d: 2.,
            h: 3.,
            base: 0.,
            shape: 0,
        }]);
        let near = Vec3::new(4., 1.5, 0.);
        let far = Vec3::new(16., 1.5, 0.);
        let close_sound = WorldCue::new(&clear, Cue::Sentry, near, 1., "");
        let far_sound = WorldCue::new(&clear, Cue::Sentry, far, 1., "");
        let wall_sound = WorldCue::new(&blocked, Cue::Sentry, near, 1., "");
        assert!(!close_sound.occluded && wall_sound.occluded);
        assert!(close_sound.volume > far_sound.volume * 2.);
        assert!(close_sound.volume > wall_sound.volume);
        assert_eq!(close_sound.pan, wall_sound.pan);
    }

    #[test]
    fn world_group_handles_both_sides_and_bounds_polyphony() {
        let game = audio_game(vec![]);
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Pause);
        let events = [
            sound_event("spit", Vec3::new(-3., 1.5, 0.)),
            sound_event("sentry", Vec3::new(3., 1.5, 0.)),
        ];
        mixer.update_game(&game, &events, 0.016);
        fn active_world(m: &Mixer) -> impl Iterator<Item = &Voice> {
            m.voices
                .iter()
                .filter(|v| v.active() && v.bus == Bus::WorldEffects)
        }
        assert!(active_world(&mixer).any(|v| v.left > v.right * 4.));
        assert!(active_world(&mixer).any(|v| v.right > v.left * 4.));
        let crowd: Vec<_> = ["danger", "npc_power", "cannon", "blast", "npc_land"]
            .into_iter()
            .flat_map(|name| [-1., 0., 1.].map(|x| sound_event(name, Vec3::new(x * 3., 1.5, 0.))))
            .collect();
        mixer.update_game(&game, &crowd, 0.016);
        assert_eq!(active_world(&mixer).count(), WORLD_VOICES);
    }

    #[test]
    fn hidden_enemy_does_not_emit_automatic_or_actor_cues() {
        let mut game = audio_game(vec![]);
        let mut enemy = broto_sim::Enemy::default();
        enemy.id = 42;
        enemy.hp = 10.;
        enemy.kind = "pitaya".into();
        enemy.bonus_time = 3.;
        enemy.pos = Vec3::new(3., 0., 0.);
        game.enemies.push(enemy);
        let mut event = sound_event("npc_step", Vec3::new(3., 0.2, 0.));
        event.id = 42;
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Play);
        mixer.update_game(&game, &[event], 0.016);
        assert!(!mixer.voices.iter().any(Voice::active));
        assert_eq!(mixer.tension, 0.);
    }

    #[test]
    fn result_melody_and_impact_follow_independent_sliders() {
        let mut game = audio_game(vec![]);
        game.finish(true, "teste");
        for music_only in [true, false] {
            let mut mixer = Mixer::new(48_000, 2);
            mixer.set_stage(Stage::Play);
            if music_only {
                mixer.volume_fx = 0.;
            } else {
                mixer.volume_music = 0.;
            }
            mixer.update_game(&game, &game.events, 0.01);
            let mut pcm = [0.; 960];
            let mut first = 0f32;
            let mut melody = 0f32;
            for frame in 0..220 {
                mixer.render(&mut pcm);
                let peak = pcm.iter().copied().map(f32::abs).fold(0., f32::max);
                if frame < 9 {
                    first = first.max(peak);
                } else if frame > 120 {
                    melody = melody.max(peak);
                }
            }
            assert_eq!(first > 0.02, !music_only);
            assert_eq!(melody > 0.02, music_only);
        }
    }

    #[test]
    fn two_lan_brasas_do_not_restart_or_cancel_each_other() {
        let config = broto_sim::Config {
            plant: "pimenta".into(),
            ..Default::default()
        };
        let mut game = Game::new_lan(config.clone(), config, 80).unwrap();
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Play);
        let mut pcm = [0.; 960];
        let firing = |fire| broto_sim::Input {
            fire,
            ..Default::default()
        };
        for i in 0..160 {
            game.events.clear();
            game.step_lan(0.01, &firing(i < 80), &firing(true));
            mixer.update_game(&game, &game.events, 0.01);
            mixer.render(&mut pcm);
            if i > 25 {
                let jets = |bus| {
                    mixer
                        .voices
                        .iter()
                        .filter(|v| v.active() && v.bus == bus && v.patch == Patch::Flame)
                        .count()
                };
                assert_eq!(jets(Bus::WorldEffects), 1, "remote stream at {i}");
                if i < 80 || i >= 110 {
                    assert_eq!(
                        jets(Bus::Effects),
                        usize::from(i < 80),
                        "local stream at {i}"
                    );
                }
            }
        }
        mixer.set_stage(Stage::Pause);
        for _ in 0..6 {
            mixer.render(&mut pcm);
        }
        assert!(!mixer
            .voices
            .iter()
            .any(|v| v.active() && v.patch == Patch::Flame));
    }

    #[test]
    fn remote_fire_tracks_two_moving_sources() {
        let game = audio_game(vec![]);
        let mut mixer = Mixer::new(44_100, 2);
        mixer.set_stage(Stage::Pause);
        let mut shot = sound_event("npc_gun", Vec3::new(-2., 1.2, 0.));
        shot.style = "pimenta".into();
        shot.id = 11;
        mixer.update_game(&game, &[shot.clone()], 0.01);
        let mut out = [0.; 882];
        for _ in 0..15 {
            mixer.render(&mut out);
        }
        let v = mixer.voices.iter().find(|v| v.active()).unwrap();
        assert!(v.left > 4. * v.right);
        let age = v.age;
        let mut other = shot.clone();
        other.id = 12;
        shot.pos.x = 2.;
        mixer.update_game(&game, &[shot, other], 0.01);
        for _ in 0..8 {
            mixer.render(&mut out);
        }
        let voices: Vec<_> = mixer.voices.iter().filter(|v| v.active()).collect();
        assert_eq!(voices.len(), 2);
        assert!(voices.iter().any(|v| v.age > age && v.right > 4. * v.left));
        assert!(voices.iter().any(|v| v.age < age && v.left > 4. * v.right));
    }

    #[test]
    fn remote_flame_survives_louder_shots_on_the_same_side() {
        let game = audio_game(vec![]);
        let mut mixer = Mixer::new(24_000, 2);
        mixer.set_stage(Stage::Pause);
        let mut jet = sound_event("npc_gun", Vec3::new(4., 1.2, 0.));
        jet.style = "pimenta".into();
        jet.id = 11;
        let mut gun = sound_event("npc_gun", Vec3::new(2., 1.2, 0.));
        gun.style = "milho".into();
        gun.id = 12;
        let mut frame = [0.; 480];
        for t in 0..85 {
            if t % 7 == 0 {
                mixer.update_game(&game, &[jet.clone(), gun.clone()], 0.01);
            }
            mixer.render(&mut frame);
        }
        let active = |v: &&Voice| v.active() && v.bus == Bus::WorldEffects;
        let mut voices = mixer.voices.iter().filter(active);
        assert!(voices.clone().any(|v| v.patch != Patch::Flame));
        assert!(voices.any(|v| v.patch == Patch::Flame && v.age == 85 * 240));
    }

    #[test]
    fn brasa_holds_one_flame_across_damage_ticks_and_releases() {
        let mut game = Game::new(
            broto_sim::Config {
                plant: "pimenta".into(),
                mode: "treino".into(),
                ..Default::default()
            },
            41,
        );
        game.enemies.clear();
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Pause);
        let mut pcm = [0.; 960];
        let mut pulses = 0;
        for frame in 0..250 {
            game.events.clear();
            game.step(
                0.01,
                &broto_sim::Input {
                    fire: frame < 200,
                    ..Default::default()
                },
            );
            game.events.retain(|e| e.kind == "shot");
            pulses += game.events.len();
            mixer.update_game(&game, &game.events, 0.01);
            mixer.render(&mut pcm);
            if (10..200).contains(&frame) {
                let mut live = mixer.voices.iter().filter(|v| v.active());
                let jet = live.next().unwrap();
                assert!(live.next().is_none(), "stacked jets at {frame}");
                assert_eq!(jet.age, (frame + 1) * 480, "restarted at {frame}");
                assert!(pcm.iter().any(|v| v.abs() > 0.01));
            }
        }
        assert!(pulses > 25);
        assert!(!mixer.voices.iter().any(Voice::active));
        assert!(pcm.iter().all(|s| s.abs() < 0.002));
    }

    #[test]
    fn brasa_contact_has_no_percussive_hit_and_other_weapons_keep_it() {
        for plant in ["pimenta", "abacaxi"] {
            let game = Game::new(
                broto_sim::Config {
                    plant: plant.into(),
                    ..Default::default()
                },
                41,
            );
            let mut mixer = Mixer::new(48_000, 2);
            let event = Event {
                kind: "damage".into(),
                source: "gun".into(),
                ..Default::default()
            };
            mixer.update_game(&game, &[event], 0.01);
            assert!(mixer.voices.iter().any(Voice::active));
            assert_eq!(
                mixer
                    .voices
                    .iter()
                    .any(|v| v.active() && v.patch == Patch::Wood),
                plant == "abacaxi"
            );
        }
    }

    #[test]
    fn map_theme_reaches_the_first_active_seconds_of_each_escort_leg_and_first_wave() {
        for mode in [
            "escolta", "defesa", "equipes", "dominio", "infinito",
        ] {
            let mut game = Game::new(
                broto_sim::Config {
                    mode: mode.into(),
                    ..Default::default()
                },
                41,
            );
            let mut mixer = Mixer::new(24_000, 2);
            mixer.volume_fx = 0.;
            mixer.set_stage(Stage::Play);
            let mut pcm = [0.; 480];
            let mut energy = 0.;
            for i in 0..1400 {
                // A return leg and a first wave both start long after game.time == 0.
                let t = i as f32 * 0.01;
                game.time = match mode {
                    "escolta" => 100. + t,
                    "defesa" => 30. + t,
                    _ => t,
                };
                if mode == "escolta" {
                    game.mission.cart.countdown = 0.;
                    game.mission.cart.elapsed = t;
                } else if mode == "defesa" {
                    game.mission.prep = 0.;
                    game.mission.started_at = 30.;
                }
                mixer.update_game(&game, &[], 0.01);
                mixer.render(&mut pcm);
                if (500..750).contains(&i) {
                    energy += pcm.iter().map(|v| v * v).sum::<f32>();
                }
            }
            assert!(energy > 4., "{mode}: {energy}");
            assert_eq!(mixer.match_music.level, 0., "{mode} failed to settle");
        }
    }

    #[test]
    fn result_received_while_in_lan_options_is_audible_on_return() {
        let mut game = audio_game(vec![]);
        game.finish(true, "teste");
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Play);
        mixer.set_stage(Stage::Pause);
        mixer.update_game(&game, &[], 0.01);
        mixer.set_stage(Stage::Play);
        mixer.update_game(&game, &[], 0.01);
        assert!(mixer.voices.iter().any(|v| v.active() && v.bus.is_result()));
    }

    #[test]
    fn dense_mix_is_finite_and_bounded() {
        let mut mixer = Mixer::new(48_000, 2);
        mixer.volume_music = 1.;
        mixer.volume_fx = 1.;
        mixer.tension = 1.;
        mixer.set_stage(Stage::Play);
        for _ in 0..48 {
            for gun in [
                "melancia", "orquidea", "medico", "lirio", "pimenta", "bambu",
            ] {
                mixer.gun(gun);
            }
        }
        mixer.cue(Cue::Blast, 1., -0.75);
        mixer.cue(Cue::Win, 1., 0.);
        let mut out = [0.; 1024];
        let mut peak = 0f32;
        for _ in 0..120 {
            mixer.render(&mut out);
            for x in out {
                assert!(x.is_finite() && x.abs() < 1.);
                peak = peak.max(x.abs());
            }
        }
        assert!(peak > 0.10);
    }

    #[test]
    fn stereo_and_muting() {
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Pause);
        mixer.volume_fx = 1.;
        mixer.cue(Cue::Hurt, 1., -0.8);
        let mut out = [0.; 1024];
        let mut l = 0.;
        let mut r = 0.;
        for _ in 0..12 {
            mixer.render(&mut out);
            for pair in out.chunks_exact(2) {
                l += pair[0] * pair[0];
                r += pair[1] * pair[1];
            }
        }
        assert!(l > r * 4.);
        mixer.muted = true;
        for _ in 0..96 {
            mixer.render(&mut out);
        }
        assert!(out.iter().all(|x| x.abs() < 1e-5));
    }

    #[test]
    fn normal_play_keeps_ambience_and_spatial_effects_without_restarting_music() {
        let mut game = audio_game(vec![]);
        game.mode = "treino".into();
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Play);
        let mut pcm = [0.; 960];
        for i in 0..1100 {
            game.time = i as f32 * 0.01;
            mixer.update_game(&game, &[], 0.01);
            mixer.render(&mut pcm);
            if i == 150 {
                assert!(mixer.gain_music > 0.20);
            }
        }
        assert_eq!(mixer.match_music.level, 0.);
        assert!(mixer.gain_music < 0.0001 && (0.55..0.58).contains(&mixer.gain_ambience));
        assert!((mixer.gain_fx - mixer.volume_fx).abs() < 0.001);
        let step = mixer.step;
        mixer.set_stage(Stage::Pause);
        mixer.set_stage(Stage::Play);
        let event = sound_event("npc_step", Vec3::new(-2., 0.25, 0.));
        mixer.update_game(&game, &[event], 0.01);
        mixer.render(&mut pcm);
        assert!(mixer
            .voices
            .iter()
            .any(|v| v.active() && v.bus == Bus::WorldEffects));
        assert_eq!(step, mixer.step);
        assert_eq!(mixer.match_music.level, 0.);
        mixer.set_stage(Stage::Menu);
        for _ in 0..60 {
            mixer.render(&mut pcm);
        }
        assert!(mixer.gain_music > 0.20);
    }

    #[test]
    fn music_restarts_from_the_opening_after_restart_even_from_pause() {
        for closing in [false, true] {
            let mut game = audio_game(vec![]);
            game.mode = "equipes".into();
            game.mission.goal_score = 40;
            game.mission.remaining = 70.;
            let mut m = Mixer::new(48000, 2);
            m.set_stage(Stage::Play);
            let mut samples = [0.; 960];
            for i in 0..1250 {
                game.time = i as f32 * 0.01;
                if closing && i > 1080 {
                    game.mission.remaining = 11.;
                }
                m.update_game(&game, &[], 0.01);
                m.render(&mut samples);
            }
            if closing {
                assert!(m.step > 0 && m.match_music.level > 0.6);
            } else {
                assert_eq!(m.match_music.level, 0.);
            }
            m.set_stage(Stage::Pause);
            m.set_stage(Stage::Play);
            game.time = 0.01;
            game.mission.remaining = 90.;
            m.update_game(&game, &[], 0.01);
            assert_eq!(m.match_music.level, 1.);
            assert_eq!(m.step, 0);
            for _ in 0..40 {
                m.render(&mut samples);
            }
            assert!((1..=4).contains(&m.step));
        }
    }

    #[test]
    fn snow_escort_keeps_music_under_brasa_until_a_long_overtime_ends() {
        let mut g = Game::new(
            broto_sim::Config {
                mode: "escolta".into(),
                map: "neve".into(),
                plant: "pimenta".into(),
                ..Default::default()
            },
            41,
        );
        g.mission.cart.countdown = 0.;
        g.mission.cart.elapsed = 65.;
        g.mission.cart.travel = g.mission.cart.total - 6.;
        g.mission.remaining = 50.;
        g.time = 69.;
        // Same seed and combat sounds. Only the music slider differs.
        let mut mix = Mixer::new(24_000, 2);
        let mut effects = Mixer::new(24_000, 2);
        effects.volume_music = 0.;
        mix.set_stage(Stage::Play);
        effects.set_stage(Stage::Play);
        let mut a = [0.; 480];
        let mut b = [0.; 480];
        for phase in ["stalled", "overtime"] {
            let overtime = phase == "overtime";
            g.mission.overtime = overtime;
            g.mission.remaining = if overtime { 0. } else { 50. };
            let wait = if overtime { 2400 } else { 1600 };
            let shot = Event {
                kind: "shot".into(),
                name: "pimenta".into(),
                ..Default::default()
            };
            let mut energy = 0.;
            for i in 0..wait + 300 {
                g.time += 0.01;
                g.mission.cart.elapsed += 0.01;
                g.mission.remaining = (g.mission.remaining - 0.01).max(0.);
                let events = if i >= wait && (i - wait) % 7 == 0 {
                    std::slice::from_ref(&shot)
                } else {
                    &[]
                };
                mix.update_game(&g, events, 0.01);
                effects.update_game(&g, events, 0.01);
                mix.render(&mut a);
                effects.render(&mut b);
                energy += a
                    .iter()
                    .zip(&b)
                    .map(|(l, r)| (l - r) * (l - r))
                    .sum::<f32>();
                if (i + 1) % 100 == 0 {
                    assert!(energy > 3., "{phase} at {i}, music energy {energy}");
                    energy = 0.;
                }
            }
        }
    }

    #[test]
    fn escort_music_follows_the_return_mark_clock_and_overtime() {
        let mut game = Game::new(
            broto_sim::Config {
                mode: "escolta".into(),
                ..Default::default()
            },
            4,
        );
        let mut score = music::MatchMusic::default();
        game.time = 100.;
        game.mission.cart.first = Some(broto_sim::Delivery {
            meters: 35.,
            seconds: 85.,
            complete: false,
        });
        game.mission.cart.countdown = 5.;
        score.update(&game, 0.02);
        assert_eq!(score.level, 1.);
        game.mission.cart.countdown = 0.;
        game.mission.cart.travel = 22.;
        game.mission.cart.elapsed = 12.;
        let advance = |g: &mut Game, score: &mut music::MatchMusic, frames| {
            for _ in 0..frames {
                g.time += 0.02;
                score.update(g, 0.02);
            }
        };
        advance(&mut game, &mut score, 100);
        assert_eq!(score.level, 0.);
        game.mission.cart.travel = 23.;
        advance(&mut game, &mut score, 75);
        assert_eq!(score.level, 1.);
        advance(&mut game, &mut score, 620);
        assert_eq!(score.level, 1.);
        // A stop adds time far from the goal. Normal combat should settle again.
        game.mission.cart.travel = 12.;
        game.mission.remaining = 15.;
        advance(&mut game, &mut score, 45);
        assert!(score.level > 0.35);
        game.mission.remaining += 45.;
        advance(&mut game, &mut score, 100);
        assert_eq!(score.level, 0.);
        game.mission.overtime = true;
        advance(&mut game, &mut score, 1450);
        assert_eq!(score.level, 1.);
    }

    #[test]
    fn music_sustains_match_point_but_releases_regular_wave_accents() {
        for (mode, goal, lead) in [
            ("equipes", 40, 37),
            ("dominio", 150, 135),
            ("infinito", 0, 0),
            ("defesa", 0, 0),
        ] {
            let mut g = audio_game(vec![]);
            g.mode = mode.into();
            g.time = 10.;
            g.mission.wave = 3;
            g.mission.goal_score = goal;
            g.mission.prep = 0.;
            g.mission.hostile = lead;
            let mut mix = music::MatchMusic::default();
            for _ in 0..1000 {
                g.time += 0.02;
                mix.update(&g, 0.02);
                if (13. ..15.).contains(&g.time) {
                    assert!(mix.level > 0.60, "{mode}");
                }
            }
            assert_eq!(mix.level, if goal == 0 { 0. } else { 1. }, "{mode}");
        }
    }

    #[test]
    fn score_tracks_mission_and_changes_at_beat_boundary() {
        let mut game = audio_game(vec![]);
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Play);
        game.mode = "defesa".into();
        game.mission.prep = 5.;
        mixer.update_game(&game, &[], 0.016);
        music::step(&mut mixer);
        assert_eq!(mixer.score_mode, MusicMode::Prepare);
        game.mission.prep = 0.;
        mixer.update_game(&game, &[], 0.016);
        assert_eq!(mixer.mode, MusicMode::Defense);
        for _ in 0..3 {
            music::step(&mut mixer);
            assert_eq!(mixer.score_mode, MusicMode::Prepare);
        }
        music::step(&mut mixer);
        assert_eq!(mixer.score_mode, MusicMode::Defense);
        game.mission.wave = broto_sim::DEFENSE_BOSS_INTERVAL;
        mixer.update_game(&game, &[], 0.016);
        assert_eq!(mixer.mode, MusicMode::Boss);

        // Playing a different map resets the phrase and releases the old recording.
        mixer.render(&mut [0.; 2048]);
        mixer.set_world(World::Volcano);
        assert_eq!(mixer.step, 0);
        assert!(mixer.score.releasing());
    }

    #[test]
    fn all_map_scores_loop_with_finite_samples() {
        for world in [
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
        ] {
            let mut mixer = Mixer::new(44_100, 2);
            mixer.set_stage(Stage::Play);
            mixer.set_world(world);
            mixer.mode = MusicMode::Boss;
            mixer.volume_music = 1.;
            let mut out = [0.; 256];
            let mut peak = 0f32;
            for _ in 0..128 {
                mixer.until_step = 0.;
                mixer.render(&mut out);
                for sample in out {
                    assert!(sample.is_finite() && sample.abs() < 1.);
                    peak = peak.max(sample.abs());
                }
            }
            assert_eq!(mixer.step, 0);
            assert!(peak > 0.03);
        }
    }

    #[test]
    fn rapid_bursts_keep_their_second_note_and_preserve_crowd_limits() {
        for (style, gap, twice) in [
            ("milho", 0.069, true),
            ("milho", 0.0538, true),
            ("milho", 0.043, true),
            ("cacau_alt", 0.088, true),
            ("milho", 0.033, false),
            ("cacau", 0.088, false),
        ] {
            let mut mixer = Mixer::new(48_000, 2);
            mixer.set_stage(Stage::Pause);
            let group = Cue::NpcGun.world_group().unwrap();
            let note = WorldCue {
                actor: 0,
                onset: 0.,
                cue: Cue::NpcGun,
                pan: 0.,
                volume: 0.7,
                occluded: false,
                style,
            };
            mixer.world_cue(note, group, 1);
            let first = mixer.last_world_cue[group][1].unwrap();
            mixer.frame += (gap * mixer.rate) as u64;
            mixer.world_cue(note, group, 1);
            assert_eq!(
                mixer.last_world_cue[group][1] != Some(first),
                twice,
                "{style}"
            );
        }
        for power in [Cue::Heal, Cue::Emerge] {
            assert_eq!(power.world_group(), Cue::NpcPower.world_group());
        }
    }

    #[test]
    fn remote_bursts_survive_snapshot_timing_and_attack_speed_bonuses() {
        // Exercise short gaps after 45 Hz snapshots reach 45, 60 and 90 fps.
        let game = audio_game(vec![]);
        for (style, gaps) in [
            ("abacaxi", [2, 2, 4]),
            ("cacau", [1, 1, 2]),
            ("lirio", [4, 5, 8]),
            ("hortela", [4, 5, 8]),
            ("milho", [1, 1, 2]),
            ("lavanda", [4, 5, 8]),
        ] {
            let mut shot = sound_event("npc_gun", Vec3::new(-3., 1.3, 0.));
            shot.id = 42;
            shot.style = style.into();
            for (fps, gap) in [45, 60, 90].into_iter().zip(gaps) {
                let mut mixer = Mixer::new(9_000, 1);
                mixer.set_stage(Stage::Pause);
                let dt = gap as f32 / fps as f32;
                for _ in 0..3 {
                    mixer.update_game(&game, std::slice::from_ref(&shot), dt);
                    assert!(
                        mixer.voices.iter().any(|v| v.active()
                            && v.bus == Bus::WorldEffects
                            && v.age == 0
                            && v.delay == 0),
                        "{style} at {fps} fps"
                    );
                    mixer.render(&mut [0.; 1_000][..gap * 9_000 / fps]);
                }
            }
        }
    }

    #[test]
    fn batched_shots_from_a_stationary_shooter_are_spaced_independently_of_a_neighbor() {
        let game = audio_game(vec![]);
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Pause);
        let mut shot = sound_event("npc_gun", Vec3::new(-3., 1.3, 0.));
        shot.id = 11;
        shot.style = "abacaxi".into();
        let mut other = shot.clone();
        other.id = 12;
        let events = [shot.clone(), other, shot.clone(), shot];
        mixer.update_game(&game, &events, 0.016);
        let mut attacks: Vec<_> = mixer
            .voices
            .iter()
            .filter(|v| {
                v.active() && v.bus == Bus::WorldEffects && v.patch == Patch::Sample(clip!("seed"))
            })
            .map(|v| v.delay)
            .collect();
        attacks.sort_unstable();
        assert_eq!(attacks, [0, 0, 1_536, 3_072]);
    }

    #[test]
    fn npc_weapon_uses_material_and_direction() {
        let game = audio_game(vec![]);
        let mut mixer = Mixer::new(48_000, 2);
        mixer.set_stage(Stage::Pause);
        mixer.volume_fx = 1.;
        let mut event = sound_event("npc_gun", Vec3::new(-3., 1.3, 0.));
        event.style = "milho".into();
        mixer.update_game(&game, &[event], 0.016);
        let voices: Vec<_> = mixer.voices.iter().filter(|v| v.active()).collect();
        let mut local = Mixer::new(48_000, 2);
        local.set_stage(Stage::Pause);
        local.gun("milho");
        let pattern: Vec<_> = local
            .voices
            .iter()
            .filter(|v| v.active())
            .map(|v| v.patch)
            .collect();
        assert!(!pattern.is_empty());
        assert!(voices.iter().map(|v| v.patch).eq(pattern));
        assert!(voices
            .iter()
            .all(|v| v.bus == Bus::WorldEffects && v.left > 4. * v.right));
    }

    #[test]
    fn player_and_npc_shots_select_alternate_weapon() {
        fn pattern(mixer: &Mixer) -> Vec<Patch> {
            mixer
                .voices
                .iter()
                .filter(|v| v.active())
                .map(|v| v.patch)
                .collect()
        }

        for id in ["cacau", "maquinista"] {
            let mut game = audio_game(vec![]);
            let mut reference = Mixer::new(48_000, 2);
            reference.gun(weapon_variant(id, true));
            let expected = pattern(&reference);
            let mut primary = Mixer::new(48_000, 2);
            primary.gun(id);
            assert!(pattern(&primary) != expected, "{id}");

            let shot = Event {
                kind: "shot".into(),
                name: id.into(),
                ..Default::default()
            };
            let mut mixer = Mixer::new(48_000, 2);
            game.player.alternate = true;
            mixer.update_game(&game, &[shot], 0.016);
            assert!(pattern(&mixer) == expected, "{id}");

            let mut actor = broto_sim::Enemy::default();
            actor.id = 42;
            actor.kind = id.into();
            actor.hp = 10.;
            actor.form = 1;
            game.enemies.push(actor);
            let mut event = sound_event("npc_gun", Vec3::new(3., 1.3, 0.));
            event.id = 42;
            event.style = id.into();
            let mut mixer = Mixer::new(48_000, 2);
            mixer.update_game(&game, &[event], 0.016);
            assert!(pattern(&mixer) == expected, "{id}");
            assert!(mixer
                .voices
                .iter()
                .filter(|v| v.active())
                .all(|v| { v.bus == Bus::WorldEffects && v.right > 4. * v.left }));
        }
    }

    #[test]
    fn bite_sounds_at_contact_and_in_book() {
        let game = audio_game(vec![]);
        let mut mixer = Mixer::new(48_000, 2);
        mixer.update_game(
            &game,
            &[Event {
                kind: "shot".into(),
                name: "dioneia".into(),
                ..Default::default()
            }],
            0.016,
        );
        assert!(!mixer.voices.iter().any(Voice::active));
        mixer.update_game(
            &game,
            &[Event {
                kind: "sound".into(),
                name: "bite".into(),
                volume: 1.,
                ..Default::default()
            }],
            0.016,
        );
        let bite_layers = mixer.voices.iter().filter(|v| v.active()).count();
        assert!(bite_layers > 2);

        let mut preview = Mixer::new(48_000, 2);
        preview.preview_weapon("dioneia");
        assert_eq!(
            preview
                .voices
                .iter()
                .filter(|v| v.active() && v.bus == Bus::Preview)
                .count(),
            bite_layers
        );
    }

    #[test]
    fn book_preview_schedules_bursts_and_cancels_pending_shots() {
        let mut mixer = Mixer::new(48_000, 2);
        mixer.volume_music = 0.;
        mixer.preview_weapon("milho");
        let active_preview = |m: &Mixer| {
            m.voices
                .iter()
                .filter(|v| v.active() && v.bus == Bus::Preview)
                .count()
        };
        assert_eq!(demonstration_shots("milho"), &[0., 0.069, 0.138]);
        assert_eq!(demonstration_shots("maracuja"), &[0., 0.158]);
        assert_eq!(active_preview(&mixer), 18);
        for &delay in demonstration_shots("milho") {
            let frames = (delay * mixer.rate) as u32;
            assert!(mixer
                .voices
                .iter()
                .any(|v| { v.bus == Bus::Preview && v.active() && v.delay == frames }));
        }
        let mut out = [0.; 960];
        for _ in 0..3 {
            mixer.render(&mut out);
        }
        mixer.stop_preview();
        assert!(mixer
            .voices
            .iter()
            .filter(|v| v.active() && v.bus == Bus::Preview)
            .all(|v| v.delay == 0 && v.fade_rate > 0.));
        for _ in 0..4 {
            mixer.render(&mut out);
        }
        assert_eq!(active_preview(&mixer), 0);
        mixer.muted = true;
        mixer.preview_weapon("coco");
        assert_eq!(active_preview(&mixer), 0);
        mixer.muted = false;
        mixer.volume_fx = 0.;
        mixer.preview_weapon("coco");
        assert_eq!(active_preview(&mixer), 0);
    }

    #[test]
    fn score_loops_without_device() {
        let mut mixer = Mixer::new(44_100, 1);
        let mut out = [0.; 1024];
        // Visit two complete cycles of the beat scheduler without waiting.
        for _ in 0..256 {
            mixer.until_step = 0.;
            mixer.render(&mut out);
            assert!(out.iter().all(|x| x.is_finite() && x.abs() < 1.));
        }
        assert_eq!(mixer.step, 0);
    }
}

#[cfg(debug_assertions)]
pub fn samples(folder: &std::path::Path) -> std::io::Result<()> {
    use std::io::{BufWriter, Write};
    let export = |file: &str,
                  seconds: usize,
                  stage: Stage,
                  schedule: &mut dyn FnMut(&mut Mixer, usize)|
     -> std::io::Result<()> {
        let mut m = Mixer::new(48000, 2);
        m.volume_fx = 0.78;
        m.volume_music = 0.30;
        m.set_stage(stage);
        let mut f = BufWriter::new(std::fs::File::create(folder.join(file))?);
        let mut out = [0.; 960];
        let mut peak = 0f32;
        for n in 0..seconds * 100 {
            schedule(&mut m, n);
            m.render(&mut out);
            for v in &out {
                peak = peak.max(v.abs());
                let gain = ((seconds * 100 - n) as f32 / 60.).min(1.);
                f.write_all(&((v * gain * 32767.) as i16).to_le_bytes())?;
            }
        }
        println!("{file} peak = {peak:0.4}");
        f.flush()
    };
    // Drive the preview from actual trigger events so the audible count,
    // spacing and variation track the weapon even after balance changes.
    let mut corn = Game::new(
        broto_sim::Config {
            plant: "milho".into(),
            mode: "treino".into(),
            ..Default::default()
        },
        41,
    );
    export("milho.raw", 6, Stage::Pause, &mut |m, n| {
        corn.events.clear();
        corn.step(
            0.01,
            &broto_sim::Input {
                fire: matches!(n, 20 | 115 | 210 | 305..=425 | 506),
                ..Default::default()
            },
        );
        for event in &corn.events {
            if event.kind == "shot" {
                m.gun(&event.name);
            }
        }
    })?;
    let mut brasa = Game::new(
        broto_sim::Config {
            plant: "pimenta".into(),
            mode: "treino".into(),
            ..Default::default()
        },
        41,
    );
    brasa.player.pitch = 1.1;
    export("brasa.raw", 6, Stage::Pause, &mut |m, n| {
        // Two taps, a long jet, then a close pass over a training target.
        if n == 380 {
            brasa.player.pos = brasa.enemies[0].pos + Vec3::Z * 5.;
            brasa.player.yaw = 0.;
            brasa.player.pitch = 0.;
        }
        brasa.events.clear();
        brasa.step(
            0.01,
            &broto_sim::Input {
                fire: matches!(n, 18 | 70 | 133..=328 | 406..=515),
                ..Default::default()
            },
        );
        m.update_game(&brasa, &brasa.events, 0.01);
    })?;
    export("efeitos.raw", 16, Stage::Pause, &mut |m, n| match n {
        25 | 36 | 47 | 58 | 69 | 80 => m.gun("abacaxi"),
        107 => m.cue(Cue::Reload, 1., 0.),
        167 => m.cue(Cue::Loaded, 0.85, 0.),
        210 | 253 => m.gun("bambu"),
        266 => m.cue(Cue::Critical, 0.83, 0.),
        332 | 358 | 389 => m.gun("lirio"),
        470 => m.gun("melancia"),
        513 => m.cue(Cue::Blast, 0.94, -0.7),
        591 | 614 | 637 => m.gun("roqueiro"),
        711 | 744 | 777 | 810 => m.cue(Cue::Step, 0.55, 0.),
        848 => m.cue(Cue::Nearby, 0.86, -0.95),
        945 => m.cue(Cue::Dash, 0.97, 0.),
        1019 => m.cue(Cue::Cannon, 0.83, 0.97),
        1056 => m.cue(Cue::Shield, 1., 0.7),
        1122 => m.local_cue(Cue::Power, 1., 0., "hortela"),
        1200 | 1222 | 1244 => m.cue(Cue::Sentry, 0.66, -0.62),
        1251 => m.cue(Cue::Blast, 0.94, 0.76),
        1310 => m.cue(Cue::Heal, 0.9, 0.),
        1411 => m.cue(Cue::Clear, 0.86, 0.),
        _ => {}
    })?;
    export("formas.raw", 8, Stage::Pause, &mut |m, n| match n {
        12 => m.cue(Cue::Dig, 1., 0.),
        112 => m.cue(Cue::Emerge, 1., 0.),
        212 => m.cue(Cue::Shell, 1., 0.),
        312 => m.cue(Cue::Pressure, 1., 0.),
        412 => m.cue(Cue::BossPhase, 1., 0.),
        572 => m.gun(weapon_variant("cacau", true)),
        692 => m.gun(weapon_variant("maquinista", true)),
        _ => {}
    })?;
    export("musica.raw", 24, Stage::Menu, &mut |m, n| {
        if n == 940 {
            m.cue(Cue::Select, 0.84, 0.);
        }
        if n == 1000 {
            m.set_stage(Stage::Play);
        }
        if n > 1430 {
            m.tension = ((n - 1430) as f32 / 600.).min(1.);
        }
        if n > 2300 {
            m.set_stage(Stage::Pause);
        }
    })?;
    export("musica_bosque.raw", 28, Stage::Play, &mut |m, n| {
        if n == 0 {
            m.set_world(World::Fungi);
            m.mode = MusicMode::Defense;
        }
        if n >= 1400 {
            m.tension = 0.65;
        }
    })?;
    export("musica_forja.raw", 28, Stage::Play, &mut |m, n| {
        if n == 0 {
            m.set_world(World::Volcano);
            m.mode = MusicMode::Boss;
            m.tension = 0.75;
        }
    })?;
    export("musica_vila.raw", 30, Stage::Play, &mut |m, n| {
        if n == 0 {
            m.mode = MusicMode::Prepare;
        }
        if n == 1200 {
            m.mode = MusicMode::Defense;
            m.tension = 0.45;
        }
    })?;
    let data = broto_sim::data();
    let roster: Vec<_> = data.plants.iter().chain(&data.fighters).collect();
    // Isolated, fixed-length windows for listening tests, in catalogue order.
    export(
        "ambientes.raw",
        data.maps.len() * 9,
        Stage::Play,
        &mut |m, n| {
            if n % 900 == 0 {
                m.volume_music = 0.;
                m.set_world(World::from_id(&data.maps[n / 900].id));
                m.world_detail = false;
                m.until_world = m.rate * 0.2;
            } else if n % 900 == 100 {
                // Bring the second layer into the same audition window.
                m.until_world = m.rate * 3.6;
            } else if n % 900 == 500 {
                // Avoid a third call bleeding into the next location.
                m.until_world = m.rate * 5.;
            }
        },
    )?;
    export(
        "habilidades.raw",
        roster.len() * 3,
        Stage::Pause,
        &mut |m, n| {
            let id = roster[n / 300].id.as_str();
            match n % 300 {
                8 => {
                    let cue = match id {
                        "dioneia" => Cue::Dig,
                        "cacau" => Cue::Shell,
                        "maquinista" => Cue::Pressure,
                        _ => Cue::Power,
                    };
                    m.local_cue(cue, 1., 0., id);
                }
                158 => m.local_cue(Cue::Surge, 0.91, 0., id),
                _ => {}
            }
        },
    )?;
    export("acoes.raw", 10, Stage::Pause, &mut |m, n| match n {
        8 => m.cue(Cue::LeafFold, 0.65, 0.),
        108 => m.cue(Cue::Projector, 0.65, 0.),
        208 => m.cue(Cue::Root, 0.58, 0.),
        308 => m.cue(Cue::Aim, 0.38, 0.),
        408 => m.cue(Cue::Vortex, 0.84, 0.),
        508 => m.cue(Cue::Release, 0.44, 0.),
        608 => m.cue(Cue::Jump, 0.55, 0.),
        668 => m.cue(Cue::NpcLand, 0.56, 0.),
        708 => m.cue(Cue::SurgeEnd, 0.52, 0.),
        808 | 840 => m.cue(Cue::Step, 0.24, 0.),
        908 => m.cue(Cue::Dash, 1., 0.),
        _ => {}
    })?;
    // An actual training sequence exercises both sides of the event boundary.
    corn.player.surge.charge = 100.;
    export("sentinela.raw", 7, Stage::Play, &mut |m, n| {
        m.volume_music = 0.;
        corn.events.clear();
        corn.step(
            0.01,
            &broto_sim::Input {
                fire: matches!(n, 28 | 210..=369),
                power: matches!(n, 130 | 424),
                surge: n == 502,
                ..Default::default()
            },
        );
        m.update_game(&corn, &corn.events, 0.01);
    })?;
    export("armas.raw", roster.len(), Stage::Pause, &mut |m, n| {
        let id = &roster[n / 100].id;
        let second = if id == "dioneia" { 64 } else { 42 };
        let t = n % 100;
        if id == "pimenta" {
            if (8..=64).contains(&t) && (t - 8) % 7 == 0 {
                m.gun(id);
            }
        } else if t == 8 || t == second {
            m.gun(id);
        }
    })
}

/// Offline capture uses the same stereo mixer and event scheduling as SDL.
#[cfg(debug_assertions)]
pub(crate) struct Track(Mixer);
#[cfg(debug_assertions)]
impl Track {
    pub fn new() -> Self {
        let mut mixer = Mixer::new(48000, 2);
        mixer.set_stage(Stage::Play);
        mixer.volume_fx = 0.94;
        mixer.volume_music = 0.13;
        Self(mixer)
    }
    /// Expose the same 48 kHz mixer at 60 fps for shot timing checks.
    pub fn demonstration(
        &mut self,
        game: &Game,
        out: &mut impl std::io::Write,
    ) -> std::io::Result<()> {
        self.0.volume_music = 0.;
        self.0.update_game(game, &game.events, 1. / 60.);
        self.0.write_samples(&mut [0.; 1600], out)
    }
    pub fn frame(&mut self, game: &Game, out: &mut impl std::io::Write) -> std::io::Result<()> {
        self.0.update_game(game, &game.events, 1. / 30.);
        self.0.write_frame(out)
    }
}
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
impl Sound {
    pub fn record_frame(&mut self, out: &mut impl std::io::Write) -> std::io::Result<()> {
        let device = self
            .device
            .as_mut()
            .ok_or_else(|| std::io::Error::other("Sem saída de áudio"))?;
        assert_eq!((device.spec().freq, device.spec().channels), (48_000, 2));
        device.pause();
        device.lock().write_frame(out)
    }
}
#[cfg(debug_assertions)]
impl Mixer {
    fn write_frame(&mut self, out: &mut impl std::io::Write) -> std::io::Result<()> {
        self.write_samples(&mut [0.; 3200], out)
    }
    fn write_samples(
        &mut self,
        data: &mut [f32],
        out: &mut impl std::io::Write,
    ) -> std::io::Result<()> {
        self.render(data);
        for &x in data.iter() {
            out.write_all(&((x.clamp(-1., 1.) * 32767.) as i16).to_le_bytes())?;
        }
        Ok(())
    }
}
