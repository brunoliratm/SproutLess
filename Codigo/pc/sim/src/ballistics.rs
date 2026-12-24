//! Distances are metres. Players, bots, training feedback and the HUD use this
//! table. The first distance is the last point with full stopping power.
use crate::{space::visible_segment, Game, Hero, Player, Vec3};

pub const KEG_RADIUS: f32 = 0.31;
pub const KEG_STEPS: usize = 16;

pub fn keg_path(from: Vec3, floor: Vec3, apex: f32, t: f32) -> Vec3 {
    let end = floor + Vec3::Y * (KEG_RADIUS * 1.1);
    from.lerp(end, t) + Vec3::Y * (4. * t * (1. - t) * apex)
}

impl Game {
    /// The preview, the bots and the renderer must agree on whether a
    /// barrel fits. Try successively flatter throws under a low ceiling.
    pub fn keg_arc(&self, from: Vec3, floor: Vec3) -> Option<f32> {
        let preferred = (from.distance(keg_path(from, floor, 0., 1.)) * 0.15).clamp(0.7, 2.2);
        [preferred, preferred * 0.70, preferred * 0.40, 0.12, 0.]
            .into_iter()
            .find(|&apex| {
                let mut last = from;
                (1..=KEG_STEPS).all(|i| {
                    let next = keg_path(from, floor, apex, i as f32 / KEG_STEPS as f32);
                    let clear = visible_segment(&self.world.obstacles, last, next, KEG_RADIUS);
                    last = next;
                    clear
                })
            })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Range {
    pub full: f32,
    pub far: f32,
    pub minimum: f32,
    pub limit: f32,
}

/// A rivet is a single, precise projectile with its own falloff curve.
pub(crate) fn profile(id: &str, alternate: bool) -> &str {
    if alternate && id == "maquinista" {
        "rebite"
    } else {
        id
    }
}

pub fn range(id: &str) -> Range {
    if let Some(m) = crate::melee(id) {
        return Range {
            full: m.reach,
            far: m.reach,
            minimum: 1.,
            limit: m.reach,
        };
    }
    let (full, far, minimum, limit) = match id {
        "bambu" | "mergulhador" | "arqueiro" => (37., 60., 0.87, 76.),
        "pimenta" => (6.5, 12., 0.50, 12.1),
        "rebite" => (25., 47., 0.66, 60.),
        "maquinista" => (5., 15., 0.19, 20.),
        "vitoria" | "maracuja" => (18., 39., 0.71, 53.),
        "apicultor" | "lavanda" | "medico" => (13., 27., 0.61, 36.),
        "cartografo" => (19., 37., 0.75, 48.),
        "coco" | "bananeira" => (19., 35., 0.76, 47.),
        "orquidea" => (12., 23., 0.58, 29.),
        "roqueiro" => (8., 16., 0.43, 17.),
        "pitaya" => (10., 24., 0.46, 37.),
        "cacau" => (13., 30., 0.52, 45.),
        "hortela" => (14., 32., 0.61, 46.),
        "lirio" | "geada" => (16., 32., 0.62, 47.),
        "melancia" | "bomba" => (19., 36., 0.76, 53.),
        "cebola" | "cuspidor" => (14., 30., 0.65, 45.),
        "milho" => (18., 34., 0.50, 51.),
        _ => (16., 33., 0.54, 51.),
    };
    Range {
        full,
        far,
        minimum,
        limit,
    }
}
pub fn falloff(id: &str, distance: f32) -> f32 {
    let r = range(id);
    if distance > r.limit {
        return 0.;
    }
    if distance <= r.full {
        return 1.;
    }
    let t = ((distance - r.full) / (r.far - r.full)).clamp(0., 1.);
    let scale = 1. - (1. - r.minimum) * (t * t * (3. - 2. * t));
    // Keep automatic weapons usable for suppressing an exposed lane,
    // but reserve the far end of the street for precision weapons.
    if distance > r.far && matches!(id, "milho" | "abacaxi" | "cacau" | "hortela") {
        let tail = (distance - r.far) / (r.limit - r.far);
        scale * (1. - 0.30 * tail * tail * (3. - 2. * tail))
    } else {
        scale
    }
}
/// Moving toward the edge of a marked blast reduces damage, including
/// when it was an NPC that placed the explosive.
pub fn blast_scale(distance: f32, radius: f32) -> f32 {
    1. - 0.46 * (distance / radius.max(0.001)).clamp(0., 1.)
}
/// Approximate cone radius in radians. The first steady, aimed round is
/// centred. Pellet weapons retain their intrinsic spread, even when aimed.
pub fn spread(h: &Hero, p: &Player) -> f32 {
    base_spread(h, p) * p.surge.spread(&h.id, p.alternate)
}
fn base_spread(h: &Hero, p: &Player) -> f32 {
    let short = h.id == "maquinista";
    let sniper = matches!(h.id.as_str(), "bambu" | "mergulhador" | "arqueiro");
    let bloom = (p.spin - 0.10).max(0.);
    let moving = p.move_amount * if p.sprint > 0.28 { 1.65 } else { 1. };
    let air = if p.grounded { 0. } else { 1. };
    if p.alternate && h.id == "maquinista" {
        let cone = 0.011 - 0.010 * p.aim + 0.01 * moving + 0.031 * air;
        return if p.gauge.steady > 0. { cone * 0.45 } else { cone };
    }
    if p.alternate && h.id == "cacau" {
        return (0.014 + 0.015 * moving + 0.025 * air) * (1. - p.aim * 0.58);
    }
    if short {
        return h.spread * (1. - 0.22 * p.aim) * (1. + 0.12 * moving + 0.17 * air);
    }
    if h.id == "pimenta" {
        return 0.226 - 0.045 * p.aim;
    }
    if sniper {
        return (0.014 * (1. - p.aim) + 0.00022 * p.aim)
            + 0.009 * moving * (1. - 0.79 * p.aim)
            + 0.031 * air;
    }
    let wobble = if h.id == "cacau" { 0.55 } else { 0.96 };
    let stance = (0.61 + bloom * wobble + 0.55 * moving + air * 1.35) * (1. - 0.70 * p.aim);
    let precise = (1. - p.aim) * 0.46 + moving * 0.6 + air + bloom;
    if precise < 0.05 {
        0.
    } else {
        h.spread * stance
    }
}

/// A duel needs room to answer fire. Hordes contain many more simultaneous
/// threats and have a separate damage curve from competitive modes.
pub fn primary_scale(id: &str, teams: bool) -> f32 {
    match (id, teams) {
        ("bambu", true) => 0.48,
        ("arqueiro", true) => 0.50,
        ("mergulhador", true) => 0.55,
        ("melancia" | "bomba", true) => 0.56,
        ("coco", true) => 0.52,
        ("maquinista", true) => 0.54,
        ("milho", true) => 0.58,
        ("orquidea" | "roqueiro", true) => 0.70,
        ("cebola" | "cuspidor", true) => 0.61,
        ("pimenta", true) => 0.59,
        (_, true) => 0.64,
        ("bambu" | "arqueiro" | "mergulhador", false) => 0.78,
        (_, false) => 0.93,
    }
}

/// A critical requires a hit on the smaller volume around the face.
/// Shotguns and fans already have several independent chances to connect.
pub fn critical(id: &str, teams: bool) -> f32 {
    match id {
        "bambu" | "mergulhador" | "arqueiro" => {
            if teams {
                1.55
            } else {
                1.62
            }
        }
        "maquinista" => 1.24,
        _ => {
            if teams {
                1.40
            } else {
                1.56
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data;
    #[test]
    fn full_damage_then_progressive_falloff() {
        for h in data().plants.iter().chain(&data().fighters) {
            let k = &h.id;
            let r = range(k);
            assert_eq!(falloff(k, r.full), 1.);
            assert_eq!(falloff(k, r.limit + 1.), 0.);
            let mut last = 1.;
            for i in 0..800 {
                let m = falloff(k, i as f32 * 0.1);
                assert!(m >= 0. && m <= last + 1e-6);
                last = m;
            }
        }
        assert_eq!(falloff("milho", 18.), 1.);
        assert!(falloff("milho", 36.) < 0.50);
        assert!((0.34..0.37).contains(&falloff("milho", 50.)));
        assert!(falloff("maquinista", 14.) < 0.24);
        assert!(falloff("bambu", 48.) > 0.90);
    }
    #[test]
    fn healthy_duels_and_aim() {
        for h in data().plants.iter().chain(&data().fighters) {
            let mut p = Player {
                grounded: true,
                aim: 1.,
                ..Default::default()
            };
            let still = spread(h, &p);
            p.aim = 0.;
            p.spin = 0.9;
            p.move_amount = 1.;
            assert!(spread(h, &p) >= still);
            if h.id == "abacaxi" {
                for (distance, min, max) in [(8., 0.8, 1.25), (30., 1.35, 2.1)] {
                    let d = h.damage * primary_scale(&h.id, true) * falloff(&h.id, distance);
                    let seconds = ((135. / d).ceil() - 1.) * h.rate;
                    assert!((min..=max).contains(&seconds), "{distance} m: {seconds}s");
                }
            }
        }
    }
}
