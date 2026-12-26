//! Map arrangements and musical transitions for the lobby and battle.
mod stream;
use super::{Mixer, Stage, World};
use stream::{Stream, Track};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Prepare,
    Defense,
    Survival,
    Boss,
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
            "escolta" => Self::Escort,
            "equipes" => Self::Team,
            "dominio" => Self::Dominion,
            _ => Self::Defense,
        }
    }

    pub(super) fn gain(self) -> f32 {
        match self {
            Self::Training => 0.70,
            Self::Prepare => 0.84,
            _ => 1.,
        }
    }
}

// Follow visible objectives, including the shorter return trip in Escort.
// A cue for a wave or checkpoint plays once. A contested ending can last
// indefinitely, even if a player is holding down the trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moment {
    Quiet,
    Wave(u32),
    Night(u32),
    Milestone(u32),
    Objective,
    Clock,
    Decider,
}

fn moment(g: &broto_sim::Game) -> Moment {
    let m = &g.mission;
    let mode = g.mode.as_str();
    let match_point = mode == "equipes"
        && m.goal_score > 1
        && m.friendly == m.goal_score - 1
        && m.hostile == m.friendly;
    if m.overtime || match_point {
        return Moment::Decider;
    }
    if m.remaining > 0. && m.remaining <= 15. {
        return Moment::Clock;
    }
    let last_life = g.partner_id().is_none() && g.player.hp <= g.player.hp_max * 0.25;
    let leader = m.friendly.max(m.hostile);
    let close = match mode {
        "escolta" => {
            let c = &m.cart;
            let goal = c
                .first
                .filter(|r| !r.complete)
                .map_or(c.total, |r| r.meters);
            c.countdown <= 0. && goal - c.travel <= 12.
        }
        "equipes" => m.goal_score > 0 && leader >= m.goal_score.saturating_sub(3),
        "dominio" => m.goal_score > 0 && leader >= m.goal_score.saturating_sub(15),
        "defesa" => {
            m.prep <= 0.
                && (last_life
                    || g.core.hp <= g.core.hp_max * 0.25
                    || (m.wave == broto_sim::DEFENSE_WAVES
                        && m.queue.len() + g.alive().count() <= 4))
        }
        "infinito" => m.prep <= 0. && last_life,
        _ => false,
    };
    if close {
        Moment::Objective
    } else if g.hard_wave() {
        Moment::Night(m.wave)
    } else if mode == "defesa" && m.wave == 1 && m.prep <= 0. {
        Moment::Wave(m.wave)
    } else if mode == "escolta" && m.captured > 0 {
        Moment::Milestone(m.captured)
    } else if matches!(mode, "equipes" | "dominio")
        && m.goal_score > 0
        && leader >= m.goal_score / 2
    {
        Moment::Milestone(1)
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
        let age = g.time - self.since;
        let target = match next {
            Moment::Quiet => 0.,
            Moment::Night(_) => {
                if age < 15.5 {
                    0.95
                } else {
                    0.
                }
            }
            Moment::Wave(_) | Moment::Milestone(_) => {
                if age < 7.5 {
                    0.85
                } else {
                    0.
                }
            }
            Moment::Objective | Moment::Clock | Moment::Decider => 1.,
        };
        self.level += (target - self.level).clamp(-dt / 1.45, dt / 0.55);
    }
}

macro_rules! track {
    ($name:literal, $phrases:literal, $repeat:literal) => {
        const {
            Track::new(
                include_bytes!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/assets/music/",
                    $name,
                    ".wav"
                )),
                $phrases,
                $repeat,
            )
        }
    };
}

// The demo offers two arenas. Exclude all other map recordings at compile time.
fn theme(world: World) -> Track {
    match world {
        World::Garden => track!("winds", 4, 2),
        World::Snow => track!("aurora", 4, 2),
        #[cfg(target_arch = "wasm32")]
        _ => track!("winds", 4, 2),
        #[cfg(not(target_arch = "wasm32"))]
        other => match other {
            World::Desert => track!("dunes", 4, 2),
            World::City => track!("neon", 4, 2),
            World::Coast => track!("beacon", 4, 2),
            World::Jungle => track!("temple", 4, 2),
            World::Volcano => track!("anvil", 4, 2),
            World::Fungi => track!("cavern", 4, 2),
            World::Farm => track!("sun", 4, 2),
            World::Canal => track!("lotus", 4, 2),
            World::Port => track!("dock", 4, 2),
            World::Autumn => track!("leaves", 4, 2),
            World::Garden | World::Snow => unreachable!(),
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    Menu,
    Arrival,
    Answer,
    Push,
    Night,
    Decider,
}

impl Section {
    fn track(self, world: World) -> (Track, usize) {
        match self {
            Self::Menu => (track!("home", 10, 1), 0),
            Self::Night => (track!("night", 3, 1), 0),
            Self::Decider => (track!("laststand", 4, 1), 0),
            Self::Arrival => (theme(world), 0),
            Self::Answer => (theme(world), 1),
            Self::Push => (theme(world), 2),
        }
    }
}

// Music has its own two cursors, so a burst of effects cannot steal a voice
// from the score. Only transitions need both cursors.
#[derive(Default)]
pub(super) struct Score {
    active: Option<(Section, Stream)>,
    outgoing: Option<Stream>,
    fade: f32,
    increment: f32,
    beat: f32,
}

impl Score {
    // The title call plays once. Settle beneath UI sounds for the rest
    // of the visit, including all returns to the lobby loop.
    pub(super) fn menu_gain(&self) -> f32 {
        match &self.active {
            Some((Section::Menu, stream)) if !stream.first_phrase() => 1.01,
            _ => 1.23,
        }
    }

    pub(super) fn playing(&self) -> bool {
        self.active.is_some()
    }

    #[cfg(test)]
    pub(super) fn releasing(&self) -> bool {
        self.active.is_none() && self.outgoing.is_some()
    }

    pub(super) fn release(&mut self, rate: f32) {
        if let Some((_, stream)) = self.active.take() {
            self.outgoing = Some(stream);
            self.fade = 0.;
            self.increment = 1. / (0.18 * rate);
        }
    }

    fn select(&mut self, section: Section, world: World, rate: f32) {
        if self
            .active
            .as_ref()
            .is_some_and(|(current, _)| *current == section)
        {
            return;
        }
        // Only crossfade directly between two playing sections. A stage
        // change already gave the outgoing stream its entire release.
        self.outgoing = self.active.take().map(|(_, stream)| stream);
        let (track, phrase) = section.track(world);
        self.active = Some((section, track.play(phrase, rate)));
        self.beat = track.beat();
        self.fade = 0.;
        self.increment = 1. / (rate * if self.outgoing.is_some() { 0.18 } else { 0.012 });
    }

    pub(super) fn sample(&mut self) -> [f32; 2] {
        let mut frame = self.active.as_mut().map_or([0.; 2], |(_, s)| s.sample());
        if self.fade < 1. {
            let tail = self.outgoing.as_mut().map_or([0.; 2], Stream::sample);
            for i in 0..2 {
                frame[i] = tail[i] + self.fade * (frame[i] - tail[i]);
            }
            self.fade += self.increment;
            if self.fade >= 1. {
                self.outgoing = None;
            }
        }
        frame
    }
}

pub(super) fn step(m: &mut Mixer) {
    // Changes follow the outgoing quarter note. Never pitch-shift a theme
    // while it is playing or replay the introduction during a fade-out.
    if m.step % 4 == 0 && matches!(m.stage, Stage::Play | Stage::Menu) {
        m.score_mode = m.mode;
        let section = if m.stage == Stage::Menu {
            Section::Menu
        } else {
            match m.match_music.moment {
                Moment::Quiet => m
                    .score
                    .active
                    .as_ref()
                    .map_or(Section::Arrival, |(s, _)| *s),
                Moment::Wave(_) | Moment::Milestone(_) => Section::Answer,
                Moment::Objective | Moment::Clock => Section::Push,
                Moment::Night(_) => Section::Night,
                Moment::Decider => Section::Decider,
            }
        };
        m.score.select(section, m.world, m.rate);
    }
    m.step = (m.step + 1) % 128;
    m.until_step += m.rate * m.score.beat * 0.25;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lobby_settles_after_the_title_without_touching_effects_or_sliders() {
        let mut m = Mixer::new(24_000, 2);
        for _ in 0..24000 {
            m.sample();
        }
        let intro = m.gain_music;
        assert!((intro - 0.28 * 1.23).abs() < 0.001);
        for _ in 0..9 * 24000 {
            m.sample();
        }
        assert!((m.gain_music - 0.28 * 1.01).abs() < 0.001);
        assert!(m.gain_music < intro);
        assert_eq!(m.volume_music, 0.28);
        assert_eq!(m.volume_fx, 0.72);
        assert!((m.gain_fx - 0.72).abs() < 0.001);
        assert_eq!(m.gain_ambience, 0.);
    }

    #[test]
    fn paused_stream_and_beat_clock_stop_together() {
        let mut m = Mixer::new(32_000, 2);
        m.set_stage(Stage::Play);
        m.volume_fx = 0.;
        let mut reference = theme(World::Garden).play(0, 32000.);
        for _ in 0..32000 {
            m.sample();
        }
        m.set_stage(Stage::Pause);
        for _ in 0..32000 {
            m.sample();
        }
        let elapsed =
            (m.step as f32 * m.score.beat * m.rate * 0.25 - m.until_step).round() as usize;
        m.set_stage(Stage::Play);
        // The downbeat itself has already been rendered.
        for _ in 0..=elapsed {
            reference.sample();
        }
        assert_eq!(m.score.sample(), reference.sample());
    }

    #[test]
    fn returning_from_silence_does_not_replay_the_previous_tail() {
        let mut g = broto_sim::Game::new(
            broto_sim::Config {
                mode: "equipes".into(),
                ..Default::default()
            },
            4,
        );
        let mut m = Mixer::new(24000, 2);
        m.volume_fx = 0.;
        m.set_stage(Stage::Play);
        let mut pcm = [0.; 480];
        for t in 0..1100 {
            g.time = t as f32 * 0.01;
            m.update_game(&g, &[], 0.01);
            m.render(&mut pcm);
        }
        assert_eq!(m.match_music.level, 0.);
        g.mission.friendly = 39;
        g.mission.hostile = 39;
        for _ in 0..16 {
            g.time += 0.01;
            m.update_game(&g, &[], 0.01);
            m.render(&mut pcm);
            assert!(
                pcm.iter().all(|v| v.abs() < 0.00001),
                "old intro resurfaced"
            );
        }
        for _ in 0..20 {
            m.render(&mut pcm);
        }
        assert!(pcm.iter().any(|v| v.abs() > 0.001));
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
    fn battle_passes_halfway_once_then_a_tie_switches_to_the_faster_score() {
        let mut g = broto_sim::Game::new(
            broto_sim::Config {
                mode: "equipes".into(),
                ..Default::default()
            },
            4,
        );
        let mut m = Mixer::new(48000, 2);
        m.set_stage(Stage::Play);
        let volume = m.volume_music;
        g.time = 90.;
        g.mission.friendly = 19;
        assert_eq!(moment(&g), Moment::Quiet);
        g.mission.friendly += 1;
        m.update_game(&g, &[], 0.01);
        step(&mut m);
        assert_eq!(m.score.active.as_ref().unwrap().0, Section::Answer);
        for _ in 0..1100 {
            g.time += 0.01;
            m.update_game(&g, &[], 0.01);
        }
        assert_eq!(m.match_music.level, 0.);
        g.mission.hostile = 20;
        m.update_game(&g, &[], 0.01);
        assert_eq!(m.match_music.level, 0.);
        g.mission.friendly = 37;
        m.update_game(&g, &[], 0.01);
        step(&mut m);
        assert_eq!(m.score.active.as_ref().unwrap().0, Section::Push);
        let beat = m.score.beat;
        g.mission.friendly = 39;
        g.mission.hostile = 39;
        g.mission.remaining = 10.;
        m.update_game(&g, &[], 0.01);
        for _ in 0..4 {
            step(&mut m);
        }
        assert_eq!(m.score.active.as_ref().unwrap().0, Section::Decider);
        assert!(m.score.beat < beat);
        assert_eq!(m.volume_music, volume);
        g.mission.overtime = true;
        assert_eq!(moment(&g), Moment::Decider);
    }

    #[test]
    fn the_same_number_of_points_is_not_decisive_in_domination() {
        let mut g = broto_sim::Game::new(
            broto_sim::Config {
                mode: "dominio".into(),
                ..Default::default()
            },
            4,
        );
        g.mission.friendly = 39;
        g.mission.hostile = 39;
        assert_eq!(moment(&g), Moment::Quiet);
        g.mission.friendly = 75;
        assert_eq!(moment(&g), Moment::Milestone(1));
        g.mission.hostile = 135;
        assert_eq!(moment(&g), Moment::Objective);
        g.mission.remaining = 14.;
        assert_eq!(moment(&g), Moment::Clock);
    }

    #[test]
    fn the_map_cues_have_distinct_stereo_recordings_and_clean_loops() {
        let mut first_notes = Vec::new();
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
            let track = theme(world);
            let mut stream = track.play(0, 32000.);
            let intro: Vec<_> = (0..8192).map(|_| stream.sample()).collect();
            assert!(intro.iter().any(|[l, r]| (l - r).abs() > 0.001));
            assert!(!first_notes.contains(&intro));
            first_notes.push(intro);
            let mut end = track.play(3, 32000.);
            let mut expected = track.play(2, 32000.);
            let frames = (track.beat() * 16. * 32000.).round() as usize;
            let mut last = [0.; 2];
            for _ in 0..frames {
                last = end.sample();
            }
            let start = end.sample();
            assert_eq!(start, expected.sample());
            for i in 0..2 {
                assert!((last[i] - start[i]).abs() < 0.035);
            }
        }
    }

    #[test]
    fn menu_and_special_cues_loop_after_the_pickup() {
        for (section, phrases) in [
            (Section::Menu, 10),
            (Section::Night, 3),
            (Section::Decider, 4),
        ] {
            let (track, start) = section.track(World::Garden);
            assert_eq!(start, 0);
            let mut stream = track.play(phrases - 1, 32000.);
            let mut expected = track.play(1, 32000.);
            let frames = (track.beat() * 16. * 32000.).round() as usize;
            for _ in 0..frames {
                stream.sample();
            }
            for _ in 0..64 {
                assert_eq!(stream.sample(), expected.sample());
            }
        }
    }

    #[test]
    fn all_mission_ids_select_their_arrangements() {
        for (id, mode) in [
            ("defesa", Mode::Defense),
            ("infinito", Mode::Survival),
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
        assert!(Mode::Prepare.gain() < Mode::Defense.gain());
    }
}
