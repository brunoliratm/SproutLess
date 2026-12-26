// Each weapon has an original sound made from the material, mechanism
// and projectile. The layers share the same bounded voice pool as the effects.
use super::{clip, random, Bus, Clip, Mixer, Note, Patch};
use Patch::*;

#[derive(Clone, Copy)]
struct Layer {
    patch: Patch,
    start: f32,
    end: f32,
    duration: f32,
    gain: f32,
    delay: f32,
}

const fn layer(patch: Patch, start: f32, end: f32, duration: f32, gain: f32, delay: f32) -> Layer {
    Layer {
        patch,
        start,
        end,
        duration,
        gain,
        delay,
    }
}

const fn recorded(sound: Clip, speed: f32, gain: f32, delay: f32) -> Layer {
    layer(Sample(sound), speed, 0., sound.duration(speed), gain, delay)
}

pub(super) fn weapon_variant(id: &str, alternate: bool) -> &str {
    match (id, alternate) {
        ("cacau", true) => "cacau_alt",
        ("maquinista", true) => "maquinista_alt",
        _ => id,
    }
}

fn layers(id: &str) -> &'static [Layer] {
    match id {
        // Firm seeds bursting through a rough pineapple rind.
        "abacaxi" => {
            const {
                &[
                    recorded(clip!("seed"), 0.96, 0.76, 0.),
                    layer(Noise, 4900., 1120., 0.064, 0.22, 0.),
                    layer(Wood, 315., 138., 0.073, 0.23, 0.011),
                ]
            }
        }
        // Hollow bamboo tube, snap of the fibre, then the rushing shaft.
        "bambu" => {
            const {
                &[
                    recorded(clip!("husk"), 1.43, 0.73, 0.),
                    recorded(clip!("swish"), 1.72, 0.28, 0.015),
                    layer(Reed, 980., 340., 0.18, 0.09, 0.023),
                    layer(Sine, 160., 81., 0.095, 0.19, 0.),
                ]
            }
        }
        // A heavy, damp pulp thump and soft splatter.
        "melancia" => {
            const {
                &[
                    recorded(clip!("pulp"), 0.88, 0.82, 0.),
                    layer(Sine, 161., 53., 0.22, 0.29, 0.),
                    recorded(clip!("nectar"), 0.8, 0.23, 0.036),
                ]
            }
        }
        // Thin ice-like needles with a short crystalline tail.
        "lirio" => {
            const {
                &[
                    recorded(clip!("crack"), 1.21, 0.71, 0.),
                    layer(Glass, 1350., 1050., 0.15, 0.17, 0.),
                    recorded(clip!("frost"), 1.75, 0.28, 0.016),
                ]
            }
        }
        // Violet electrical arc.
        "orquidea" => {
            const {
                &[
                    recorded(clip!("arc"), 1.35, 0.66, 0.),
                    layer(Buzz, 1450., 240., 0.12, 0.16, 0.),
                    layer(Buzz, 550., 1260., 0.12, 0.08, 0.052),
                ]
            }
        }
        // Several small roasted cacao pieces rattling through a grinder.
        "cacau" => {
            const {
                &[
                    recorded(clip!("beans"), 1.28, 0.66, 0.),
                    layer(Wood, 390., 260., 0.045, 0.19, 0.),
                    layer(Wood, 330., 240., 0.050, 0.16, 0.024),
                    layer(Wood, 440., 300., 0.041, 0.14, 0.050),
                ]
            }
        }
        // Three much heavier cacao beans. Each cracks against the grinder
        // with its own short impact while the low discharge is shared.
        "cacau_alt" => {
            const {
                &[
                    layer(Sine, 220., 79., 0.19, 0.41, 0.),
                    recorded(clip!("beans"), 0.85, 0.55, 0.),
                    layer(Wood, 350., 154., 0.099, 0.25, 0.),
                    layer(Noise, 4800., 730., 0.045, 0.29, 0.038),
                    recorded(clip!("husk"), 1.16, 0.48, 0.038),
                    layer(Noise, 3600., 550., 0.050, 0.33, 0.076),
                    layer(Wood, 292., 145., 0.105, 0.24, 0.076),
                ]
            }
        }
        // A cool, light mist and a hint of rising sap.
        "hortela" => {
            const {
                &[
                    recorded(clip!("spray"), 0.94, 0.56, 0.),
                    recorded(clip!("nectar"), 1.25, 0.46, 0.012),
                    layer(Glass, 880., 1090., 0.13, 0.1, 0.039),
                ]
            }
        }
        // Thorned claws flicking past one another.
        "pitaya" => {
            const {
                &[
                    recorded(clip!("swish"), 1.54, 0.55, 0.),
                    recorded(clip!("crack"), 1.36, 0.47, 0.046),
                    layer(Pluck, 830., 380., 0.074, 0.12, 0.035),
                ]
            }
        }
        // Layered onion skin tearing and a puff of irritant.
        "cebola" => {
            const {
                &[
                    recorded(clip!("leaf"), 1.56, 0.43, 0.),
                    layer(Sine, 310., 110., 0.105, 0.24, 0.005),
                    recorded(clip!("spray"), 0.74, 0.39, 0.031),
                ]
            }
        }
        // A single kernel vents in short bursts. Keep the whole pop shorter
        // than the 69 ms gap to the next shot, including timing variation.
        "milho" => {
            const {
                &[
                    layer(Noise, 8400., 2200., 0.012, 0.43, 0.),
                    recorded(clip!("kernel"), 1.14, 0.63, 0.002),
                    layer(Noise, 6100., 1300., 0.023, 0.36, 0.006),
                    layer(Wood, 1510., 630., 0.021, 0.13, 0.009),
                    layer(Noise, 3600., 440., 0.033, 0.28, 0.014),
                    layer(Sine, 450., 195., 0.038, 0.29, 0.012),
                ]
            }
        }
        // Nectar under pressure, with a bubbling release.
        "maracuja" => {
            const {
                &[
                    recorded(clip!("nectar"), 1.45, 0.72, 0.),
                    layer(Noise, 1800., 260., 0.12, 0.28, 0.),
                    layer(Sine, 520., 260., 0.07, 0.12, 0.045),
                    layer(Sine, 350., 550., 0.066, 0.09, 0.083),
                ]
            }
        }
        // The thick, hollow shell resonates after the cannon discharge.
        "coco" => {
            const {
                &[
                    recorded(clip!("husk"), 0.67, 0.78, 0.),
                    recorded(clip!("flare"), 1.16, 0.4, 0.),
                    layer(Wood, 360., 250., 0.19, 0.18, 0.016),
                    layer(Sine, 86., 46., 0.23, 0.28, 0.012),
                ]
            }
        }
        // Soft flower heads released with a brief airy puff.
        "lavanda" => {
            const {
                &[
                    recorded(clip!("seed"), 1.36, 0.58, 0.),
                    layer(Glass, 740., 980., 0.15, 0.17, 0.008),
                    recorded(clip!("spray"), 1.2, 0.27, 0.023),
                ]
            }
        }
        // A flexible water lily leaf slicing through the air.
        "vitoria" => {
            const {
                &[
                    recorded(clip!("dash"), 1.34, 0.45, 0.),
                    recorded(clip!("leaf"), 1.53, 0.46, 0.023),
                    layer(Reed, 680., 275., 0.15, 0.1, 0.069),
                ]
            }
        }
        // Soft peel slap and the curved fruit spinning away.
        "bananeira" => {
            const {
                &[
                    recorded(clip!("pulp"), 1.39, 0.64, 0.),
                    recorded(clip!("swish"), 1.6, 0.3, 0.03),
                    layer(Pluck, 460., 650., 0.11, 0.11, 0.072),
                ]
            }
        }
        // Wet jaws snap shut, fibrous teeth crunch and the leaf lobes
        // recoil with a soft suction. All layers begin at or after impact.
        "dioneia" => {
            const {
                &[
                    recorded(clip!("bite"), 1.1, 0.72, 0.),
                    layer(Wood, 276., 76., 0.14, 0.31, 0.),
                    layer(Noise, 2550., 340., 0.096, 0.46, 0.020),
                    layer(Noise, 4600., 1150., 0.038, 0.29, 0.049),
                    layer(Sine, 176., 92., 0.15, 0.27, 0.043),
                    layer(Reed, 192., 330., 0.098, 0.14, 0.112),
                    layer(Noise, 1180., 140., 0.13, 0.20, 0.095),
                ]
            }
        }
        // Riveted anchor and the chain dragging through the air.
        "marujo" => {
            const {
                &[
                    layer(Wood, 190., 78., 0.18, 0.34, 0.),
                    recorded(clip!("chain"), 1.12, 0.65, 0.011),
                    recorded(clip!("swish"), 1.15, 0.35, 0.),
                ]
            }
        }
        // A wet gulp, then a sticky projectile.
        "cuspidor" => {
            const {
                &[
                    recorded(clip!("bubble"), 1.28, 0.67, 0.),
                    layer(Sine, 430., 175., 0.12, 0.14, 0.026),
                    recorded(clip!("pulp"), 1.11, 0.38, 0.022),
                ]
            }
        }
        // A brass bolt whipping out of a pressurized harpoon gun.
        "mergulhador" => {
            const {
                &[
                    recorded(clip!("harpoon"), 1.03, 0.77, 0.),
                    recorded(clip!("spray"), 1.5, 0.26, 0.),
                    layer(Pluck, 920., 260., 0.22, 0.16, 0.027),
                ]
            }
        }
        // An icicle snaps and rings as it launches.
        "geada" => {
            const {
                &[
                    recorded(clip!("frost"), 1.11, 0.63, 0.),
                    recorded(clip!("crack"), 0.86, 0.5, 0.),
                    layer(Glass, 2280., 1960., 0.21, 0.085, 0.043),
                ]
            }
        }
        // A low overdriven bass string, with the amplifier buzzing behind it.
        "roqueiro" => {
            const {
                &[
                    recorded(clip!("bass"), 1.03, 0.74, 0.),
                    layer(Pluck, 294., 145., 0.12, 0.14, 0.),
                    layer(Noise, 1900., 600., 0.09, 0.20, 0.024),
                ]
            }
        }
        // Powder propels a heavy barrel; the wooden hoops rattle after it.
        "bomba" => {
            const {
                &[
                    recorded(clip!("cannon"), 1.16, 0.79, 0.),
                    layer(Sine, 170., 37., 0.27, 0.28, 0.),
                    recorded(clip!("husk"), 0.97, 0.32, 0.065),
                ]
            }
        }
        // A swarm of beating wings gathering into a short burst.
        "apicultor" => {
            const {
                &[
                    recorded(clip!("nectar"), 0.89, 0.51, 0.),
                    recorded(clip!("hive"), 1.44, 0.32, 0.015),
                    layer(Noise, 2750., 800., 0.15, 0.19, 0.024),
                ]
            }
        }
        // Steam pressure and a metallic piston clack.
        "maquinista" => {
            const {
                &[
                    recorded(clip!("spray"), 1.19, 0.51, 0.),
                    recorded(clip!("latch"), 1.39, 0.51, 0.008),
                    layer(Wood, 260., 105., 0.075, 0.24, 0.014),
                ]
            }
        }
        // Rivet rifle: a narrow, bright report, a steel bolt and the
        // separate metallic extraction click instead of a steam puff.
        "maquinista_alt" => {
            const {
                &[
                    recorded(clip!("bolt"), 1.04, 0.68, 0.),
                    layer(Sine, 285., 89., 0.085, 0.24, 0.),
                    layer(Bell, 1320., 940., 0.16, 0.12, 0.007),
                    recorded(clip!("latch"), 1.79, 0.27, 0.058),
                ]
            }
        }
        // A resonant hammer hitting iron, with sparks.
        "ferreiro" => {
            const {
                &[
                    recorded(clip!("hammer"), 0.93, 0.81, 0.),
                    layer(Wood, 220., 100., 0.14, 0.27, 0.),
                    layer(Noise, 7200., 1900., 0.061, 0.12, 0.005),
                ]
            }
        }
        // Bowstring snap, vibration of the wood and the arrow's soft whistle.
        "arqueiro" => {
            const {
                &[
                    recorded(clip!("bow"), 1., 0.79, 0.),
                    layer(Wood, 680., 470., 0.062, 0.17, 0.),
                    layer(Noise, 7500., 2250., 0.052, 0.21, 0.),
                    layer(Reed, 1040., 570., 0.17, 0.08, 0.034),
                ]
            }
        }
        // Pneumatic dart, short plunger click and a hollow glass rebound.
        "medico" => {
            const {
                &[
                    recorded(clip!("spray"), 1.42, 0.42, 0.),
                    layer(Pluck, 1090., 495., 0.092, 0.12, 0.003),
                    recorded(clip!("bolt"), 1.49, 0.47, 0.012),
                    layer(Glass, 1760., 1720., 0.096, 0.11, 0.046),
                ]
            }
        }
        // Two tuned echoes over the click of the brass compass.
        "cartografo" => {
            const {
                &[
                    recorded(clip!("compass"), 1., 0.68, 0.),
                    layer(Noise, 4400., 1560., 0.038, 0.24, 0.),
                    layer(Bell, 880., 823., 0.20, 0.14, 0.012),
                    layer(Sine, 1240., 1232., 0.103, 0.08, 0.061),
                ]
            }
        }
        // Air rush first, steel overtone at the middle of the arc.
        "ninja" => {
            const {
                &[
                    recorded(clip!("swish"), 1.73, 0.43, 0.),
                    recorded(clip!("knife"), 1.14, 0.63, 0.037),
                    layer(Bell, 2430., 1790., 0.14, 0.09, 0.065),
                    layer(Sine, 275., 96., 0.10, 0.15, 0.061),
                ]
            }
        }
        _ => {
            const {
                &[
                    layer(Wood, 520., 156., 0.11, 0.34, 0.),
                    layer(Noise, 3900., 624., 0.08, 0.25, 0.),
                ]
            }
        }
    }
}

// A held trigger refreshes the same stream. Only actual shots feed it, so
// interruption, reload and a lost network update all leave a finite tail.
#[derive(Clone, Copy)]
pub(super) struct Jet {
    actor: u64,
    dt: f32,
    left: f32,
    right: f32,
    flow: f32,
    turbulence: f32,
    body: f32,
    bass: f32,
    ember: f32,
}

impl Jet {
    const RELEASE: f32 = 0.14;

    pub(super) fn remaining(&self, frames: u32) -> f32 {
        (frames as f32 * self.dt / Self::RELEASE).min(1.)
    }

    pub(super) const fn new(actor: u64, dt: f32, left: f32, right: f32) -> Self {
        Self {
            actor,
            dt,
            left,
            right,
            flow: 0.,
            turbulence: 0.,
            body: 0.,
            bass: 0.,
            ember: 0.,
        }
    }
}

impl super::Voice {
    pub(super) fn flame_sample(&mut self) -> f32 {
        let j = &mut self.jet;
        let dt = j.dt;
        let remaining = (self.length - self.age) as f32 * dt;
        let pressure = if remaining > Jet::RELEASE { 1. } else { 0. };
        j.flow += (pressure - j.flow) * dt * if pressure > 0. { 85. } else { 32. };
        // Interpolate direction and distance as the other player moves.
        self.left += (j.left - self.left) * dt * 75.;
        self.right += (j.right - self.right) * dt * 75.;

        // A warm, turbulent core, a little air at ignition, and occasional
        // soft flecks of burning material. None is timed to the damage ticks.
        let white = random(&mut self.noise);
        self.filter += self.filter_rate * (white - self.filter);
        self.filter_slow += self.filter_low_rate * (self.filter - self.filter_slow);
        j.body += self.filter_low_rate * (self.filter_slow - j.body);
        j.bass += (j.body - j.bass) * (dt * 320.);
        j.turbulence += (random(&mut self.noise) - j.turbulence) * (dt * 54.);
        let gust = (j.turbulence * 14.).clamp(-0.34, 0.42);
        if random(&mut self.noise) > 1. - dt * 22. {
            j.ember = 0.5 + 0.45 * random(&mut self.noise);
        }
        j.ember *= 1. - dt * 190.;
        let ignition = (1. - self.age as f32 * dt / 0.19).max(0.);
        let roar = (j.body - j.bass) * 2.65 + (self.filter_slow - j.body) * 0.68;
        let air = (self.filter - self.filter_slow) * (0.14 + ignition * 0.32 + gust * 0.18);
        let crackle = (white - self.filter) * j.ember * 0.14;
        let flare = if ignition > 0. {
            clip!("flare").at(self.age as f32 * dt * Clip::RATE * 1.4) * ignition * 0.38
        } else {
            0.
        };
        ((roar + air) * (1. + gust) + crackle + flare) * j.flow * (remaining * 90.).min(1.)
    }
}

impl Mixer {
    fn feed_flame(&mut self, note: Note) {
        if let Some(v) = self.voices.iter_mut().find(|v| {
            v.patch == Flame
                && v.active()
                && v.fade_rate == 0.
                && v.bus == note.bus
                && v.jet.actor == note.actor
        }) {
            let target = super::Voice::new(note, self.rate, 1);
            v.length = v.age + target.length;
            v.jet.left = target.left;
            v.jet.right = target.right;
            v.wall_rate = target.wall_rate;
        } else {
            self.add(note);
        }
    }

    pub(super) fn gun_at(
        &mut self,
        id: &str,
        volume: f32,
        pan: f32,
        world: Option<super::WorldCue<'_>>,
    ) {
        if self.muted || self.volume_fx == 0. || self.stage == super::Stage::Silent {
            return;
        }
        let bus = if world.is_some() {
            Bus::WorldEffects
        } else {
            Bus::Effects
        };
        let onset = world.map_or(0., |s| s.onset);
        self.weapon_notes(id, volume, pan, bus, world, onset);
    }

    pub(super) fn weapon_notes(
        &mut self,
        id: &str,
        volume: f32,
        pan: f32,
        bus: Bus,
        world: Option<super::WorldCue<'_>>,
        onset: f32,
    ) {
        let volume = volume.clamp(0., 1.2);
        let occluded = world.is_some_and(|s| s.occluded);
        if id == "pimenta" {
            // Nearby NPCs fire less often, and multiple network updates
            // may be coalesced into one spatial cue.
            let duration = match bus {
                Bus::Preview => 0.55,
                Bus::WorldEffects => 0.42,
                _ => 0.25,
            };
            let mut note = Note::new(Flame, 1900., 320., duration, volume)
                .pan(pan)
                .at(onset)
                .on(bus);
            note.occluded = occluded;
            note.actor = world.map_or(0, |s| s.actor);
            self.feed_flame(note);
            return;
        }
        let pitch = 1. + 0.045 * random(&mut self.random);
        for layer in layers(id) {
            let jitter = random(&mut self.random);
            let variation = if id == "milho" { 0.13 } else { 0.05 };
            let frequency = pitch * (1. + variation * jitter);
            let delay = layer.delay * (1. + jitter * 0.10);
            let attack = if layer.patch == Noise { 0.0015 } else { 0.003 };
            let gain = layer.gain * volume * (1. + jitter * 0.045);
            let mut note = match layer.patch {
                Sample(sound) => sound.note(layer.start * pitch * (1. + 0.018 * jitter), gain),
                _ => Note::new(
                    layer.patch,
                    layer.start * frequency,
                    layer.end * frequency,
                    layer.duration,
                    gain,
                )
                .attack(attack),
            }
            .pan(pan)
            .at(delay + onset)
            .on(bus);
            if bus == Bus::WorldEffects {
                note = note.in_world(occluded);
            }
            self.add(note);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corn_pop_leaves_a_gap_between_kernels() {
        let tail = layers("milho")
            .iter()
            .map(|l| l.delay * 1.1 + l.duration)
            .fold(0f32, f32::max);
        assert!((0.04..0.0538).contains(&tail), "{tail}");
    }

    #[test]
    fn bite_recovers_before_the_next_attack() {
        let tail = layers("dioneia")
            .iter()
            .map(|l| l.delay * 1.1 + l.duration)
            .fold(0f32, f32::max);
        assert!((0.16..0.56).contains(&tail), "{tail}");
    }

    #[test]
    fn each_weapon_has_audible_finite_synthesis() {
        let data = broto_sim::data();
        let ids = data
            .plants
            .iter()
            .chain(&data.fighters)
            .map(|hero| hero.id.as_str());
        for id in ids.chain([
            weapon_variant("cacau", true),
            weapon_variant("maquinista", true),
        ]) {
            let mut mixer = Mixer::new(48_000, 2);
            mixer.set_stage(super::super::Stage::Pause);
            mixer.volume_fx = 1.;
            mixer.gun_at(id, 1., 0., None);
            let mut out = [0.; 1024];
            let mut peak = 0f32;
            for _ in 0..28 {
                mixer.render(&mut out);
                for sample in out {
                    assert!(sample.is_finite() && sample.abs() < 1., "{id}");
                    peak = peak.max(sample.abs());
                }
            }
            assert!(peak > 0.03, "{id} peak {peak}");
        }
    }
}
