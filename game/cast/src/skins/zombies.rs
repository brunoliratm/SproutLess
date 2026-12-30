//! Costume seams and weapon inlays in the packed meshes' joint coordinates.
use super::{smoothstep, Finish, Kind, Node, Vec3};
use crate::emission::linear;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Corsair,
    Chemist,
    Polar,
    Voltage,
    Demolition,
    Hornet,
    Express,
    Magma,
    Autumn,
    Medic,
    Celestial,
    Ronin,
}
use Style::*;

struct Kit {
    style: Style,
    coat: Vec3,
    lining: Vec3,
    trim: Vec3,
    metal: Vec3,
    light: Vec3,
    hide: Vec3,
}

pub(super) fn finish(id: &str, skin: &str) -> Option<Finish> {
    // Each non-capturing painter owns its converted swatches. RGB conversion
    // runs once per costume, never on the individual channels of a mesh.
    macro_rules! uniform {
        ($style:ident, $coat:expr, $lining:expr, $trim:expr, $metal:expr, $light:expr, $hide:expr) => {
            |kind, joint, surface, p, dye| {
                static KIT: LazyLock<Kit> = LazyLock::new(|| Kit {
                    style: $style,
                    coat: linear($coat),
                    lining: linear($lining),
                    trim: linear($trim),
                    metal: linear($metal),
                    light: linear($light),
                    hide: linear($hide),
                });
                KIT.paint(kind, joint, surface, p, dye)
            }
        };
    }
    Some(match (id, skin) {
        ("marujo", "corsario") => {
            uniform!(Corsair, 0xb11d3b, 0x192643, 0xffcd65, 0xe9a54a, 0xffdf95, 0x603441)
        }
        ("cuspidor", "quimico") => {
            uniform!(Chemist, 0x7444c2, 0x292043, 0xb394ff, 0xb0b9dc, 0xcbff4d, 0x362d51)
        }
        ("geada", "polar") => {
            uniform!(Polar, 0xe4f3fa, 0x3b95c6, 0xfbeac4, 0xb5d6eb, 0x94f9f3, 0x374765)
        }
        ("roqueiro", "voltagem") => {
            uniform!(Voltage, 0x131732, 0x6634be, 0xf732ab, 0xbab7ee, 0x39fbff, 0x332246)
        }
        ("bomba", "demolicao") => {
            uniform!(Demolition, 0xffae1b, 0x242938, 0xff5624, 0xb6c2c7, 0xffd358, 0x603333)
        }
        ("apicultor", "vespa") => {
            uniform!(Hornet, 0x302842, 0xffba21, 0xffe176, 0xd88931, 0xfff1a2, 0x513545)
        }
        ("maquinista", "expresso") => {
            uniform!(Express, 0x11725a, 0x183232, 0xffe0a1, 0xf5bc57, 0xffea99, 0x63372e)
        }
        ("ferreiro", "magma") => {
            uniform!(Magma, 0x372738, 0xd8542e, 0xff873c, 0xdc7138, 0xffac41, 0x572a28)
        }
        ("arqueiro", "outono") => {
            uniform!(Autumn, 0xba4724, 0x512938, 0xf7b844, 0xd5954f, 0xffdc8d, 0x642f29)
        }
        ("medico", "plantao") => {
            uniform!(Medic, 0xef633e, 0x15445d, 0xf4f7ea, 0xbddeea, 0x82f7d6, 0x233549)
        }
        ("cartografo", "celeste") => {
            uniform!(Celestial, 0x32378e, 0x121a45, 0xffdc78, 0xe2a963, 0x8ce6ff, 0x4a2d4c)
        }
        ("ninja", "ronin") => {
            uniform!(Ronin, 0xb91e32, 0x272237, 0xf8e4bb, 0xe1af61, 0xff6141, 0x562537)
        }
        _ => return None,
    })
}

// A stitched edge with a solid centre and a narrow falloff to the next ring.
fn piping(distance: f32, width: f32) -> f32 {
    1. - smoothstep(width * 0.45, width, distance.abs())
}

impl Kit {
    fn paint(&self, kind: Kind, node: &Node, surface: u8, p: Vec3, dye: Vec3) -> (Vec3, f32) {
        let name = node.name.as_str();
        let fp = matches!(kind, Kind::Undead);
        let weapon = fp || name.starts_with("npc-") || name == "form-1";
        if name.starts_with("expression-") || name == "held-keg" {
            return (dye, 0.);
        }
        // Bare hands use the same skin batch as fingers and stitches. The
        // forged tools and the ronin blades also carry steel in that batch.
        if surface == 3
            && weapon
            && !matches!(self.style, Magma | Ronin)
            && (self.style != Corsair || name == "anchor-hand")
        {
            return (dye, 0.);
        }
        let peak = dye.max_element();
        let warm = dye.x > dye.y && dye.y > dye.z;
        let green = dye.y > dye.x && dye.y > dye.z;
        let shade = 0.64 + 0.38 * peak;
        let lamp = self.light * (0.45 + 0.55 * peak);
        if name == "weapon-charge" || surface == 0 || surface == 6 {
            return (lamp, if surface == 6 { 0.045 } else { 0.10 });
        }
        if weapon {
            return self.equipment(name, surface, p, dye);
        }

        let coat = self.coat * shade;
        let lining = self.lining * shade;
        let trim = self.trim * shade;
        let metal = self.metal * shade;
        let leather = self.hide * shade;
        let x = p.x.abs();
        let y = p.y;
        match name {
            "head" if surface == 3 => match self.style {
                Voltage if dye.x > 3. * dye.y => return (self.trim, 0.035),
                Hornet if dye.x > dye.z => return (metal, 0.),
                _ => return (dye, 0.),
            },
            "head" => return self.head(surface, p, dye),
            "body" => return self.torso(surface, p, dye),
            "cape" => {
                // Polar aurora trails down to the scalloped ice edge.
                let t = -y + 0.46 * x;
                let edge = piping(t - 0.76, 0.075);
                let sky = lining.lerp(coat, smoothstep(0.05, 0.81, t));
                return (
                    sky.lerp(lamp, edge).lerp(trim, piping(t - 0.61, 0.033)),
                    0.06 * edge,
                );
            }
            "cloak" => {
                // Two warm bands run along the leaf-shaped hem, with a dark
                // spine down the centre. Keep the silver Surge moon distinct.
                if surface == 5 {
                    return self.hardware(dye);
                }
                let hem = -y + 0.65 * x;
                let cloth = lining.lerp(coat, smoothstep(0.01, 0.64, hem));
                let edge = piping(hem - 0.73, 0.06).max(piping(hem - 0.61, 0.022));
                return (cloth.lerp(trim, edge), 0.);
            }
            "tail" => {
                let band = piping(y + 0.34, 0.064);
                return (
                    lining
                        .lerp(coat, smoothstep(-0.33, 0.05, y))
                        .lerp(trim, band),
                    0.,
                );
            }
            "left" | "right" => {
                if surface == 3 {
                    return if self.style == Voltage && dye.y > dye.x * 2.5 {
                        (lamp, 0.06)
                    } else {
                        (dye, 0.)
                    };
                }
                if surface == 5 {
                    return self.hardware(dye);
                }
                if surface == 7 {
                    return (lining * 0.58, 0.);
                }
                if warm && self.style != Demolition && dye.y < 0.88 * dye.x && self.style != Hornet
                {
                    return (metal, 0.);
                }
                if self.style == Demolition {
                    let tape = piping(y + 0.12, 0.044);
                    let border = piping(y + 0.12, 0.077);
                    return (coat.lerp(trim, border).lerp(lining, tape), 0.);
                }
                if self.style == Hornet {
                    let rings = piping(y + 0.07, 0.056).max(piping(y + 0.23, 0.041));
                    return (coat.lerp(lining, rings), 0.);
                }
                if self.style == Voltage {
                    let lead = piping(y + 0.14 + 0.4 * p.z, 0.066);
                    return (coat.lerp(trim, lead), 0.);
                }
                let panel = y + 0.32 * p.z;
                let cap = smoothstep(-0.073, 0.027, panel);
                let braid = piping(panel + 0.13, 0.025);
                let fabric = coat.lerp(lining, cap);
                return (fabric.lerp(trim, braid), 0.);
            }
            "leftFore" | "rightFore" => {
                return match surface {
                    3 if self.style == Corsair && name == "rightFore" && y < -0.36 => (trim, 0.),
                    3 if self.style == Magma && p.z > 0.3 => (lamp, 0.09),
                    3 => (dye, 0.),
                    5 if self.style == Ronin => self.blade(dye),
                    5 if self.style == Corsair && !warm => self.anchor(dye),
                    5 if self.style == Magma => self.forge(dye),
                    5 if matches!(self.style, Chemist | Polar | Voltage | Hornet | Medic) => {
                        (lamp, 0.055)
                    }
                    5 => self.hardware(dye),
                    7 if self.style == Autumn && peak > 0.28 => (coat, 0.),
                    7 => (leather, 0.),
                    4 if self.style == Magma && y < -0.14 => (leather, 0.),
                    4 if self.style == Voltage => {
                        (lining.lerp(lamp, piping(y + 0.105, 0.011)), 0.04)
                    }
                    4 if self.style == Ronin && peak < 0.050 => (lining, 0.),
                    _ => (coat.lerp(trim, piping(y + 0.087, 0.019)), 0.),
                }
            }
            _ if name.starts_with("leg") => {
                let boot = name.ends_with("Foot");
                return if self.style == Magma && surface == 5 {
                    self.forge(dye)
                } else if self.style == Magma && boot {
                    (coat.lerp(leather, smoothstep(-0.14, 0.01, y)), 0.)
                } else if self.style == Magma {
                    (coat.lerp(leather, 0.5 * piping(y + 0.21, 0.045)), 0.)
                } else if self.style == Hornet && boot {
                    (coat.lerp(metal, piping(y + 0.04, 0.027)), 0.)
                } else if self.style == Voltage && boot {
                    (coat.lerp(lamp, piping(y + 0.12, 0.027)), 0.)
                } else if self.style == Voltage {
                    (coat.lerp(lining, piping(y + 0.21, 0.044) * 0.65), 0.)
                } else if surface == 5 || (boot && warm && peak > 0.26) {
                    (metal, 0.)
                } else if boot {
                    (leather.lerp(lining, smoothstep(-0.16, -0.1, y)), 0.)
                } else if surface == 7 {
                    (leather, 0.)
                } else if self.style == Chemist || self.style == Hornet {
                    (coat.lerp(lining, smoothstep(-0.29, -0.15, y)), 0.)
                } else {
                    (lining, 0.)
                };
            }
            _ if surface == 5 => return self.hardware(dye),
            _ if surface == 3 => return (dye, 0.),
            _ if green => return (lamp, 0.04),
            _ => {}
        }
        (coat, 0.)
    }

    fn head(&self, surface: u8, p: Vec3, d: Vec3) -> (Vec3, f32) {
        let t = d.max_element();
        let y = p.y;
        let warm = d.x > d.y && d.y > d.z;
        let shade = 0.64 + 0.37 * t;
        let face = match self.style {
            Corsair if surface == 4 && !warm => self.lining,
            Corsair if surface == 4 && y > 0.455 => self.lining,
            Corsair if surface == 4 => self.coat,
            Chemist if surface == 4 => self.coat.lerp(self.trim, smoothstep(0.34, 0.49, y)),
            Chemist if surface == 7 => self.lining,
            Polar if surface == 4 && d.y > d.z => return (self.light, 0.08),
            Polar if surface == 4 => self
                .lining
                .lerp(self.coat, smoothstep(0.25, 0.45, y + 0.35 * p.x.abs())),
            Voltage if surface == 4 && d.x > d.z => {
                // Alternating cyan and pink lacquer on the six mohawk spikes.
                let tip = smoothstep(0.38, 0.62, y);
                return (self.trim.lerp(self.light, tip) * shade, 0.06 * tip);
            }
            Voltage if surface == 4 => self.coat,
            Demolition if surface == 4 && d.x > 4. * d.y => self.coat,
            Demolition if surface == 4 => self.lining,
            Demolition if surface == 5 && (p.z < 0.249 || p.x.abs() > 0.15) => self.trim,
            Demolition if surface == 5 => self.lining,
            Hornet if surface == 4 && d.x > 1.7 * d.y => self.lining,
            Hornet if surface == 4 => self.coat.lerp(self.lining, piping(y - 0.405, 0.022)),
            Express if surface == 4 && warm => self.hide,
            Express if surface == 4 && d.x > d.z * 0.42 => self.trim,
            Express if surface == 4 => self.coat,
            Express if surface == 7 => self.lining,
            Magma if surface == 4 && !warm && p.z > 0.19 => {
                // Smoked glass in the two copper bezels. The reflected slit
                // is offset toward the top edge on both convex lenses.
                let glint = piping(y - 0.386 - 0.18 * p.x, 0.014);
                let glass = self
                    .coat
                    .lerp(self.lining, 0.16 * smoothstep(0.315, 0.43, y));
                return (glass.lerp(self.light, 0.57 * glint), 0.06 * glint);
            }
            Magma if surface == 5 => self.metal,
            Magma if surface == 4 && warm => self.lining,
            Magma if surface == 7 => self.coat,
            Autumn if surface == 4 && warm => self.trim,
            Autumn if surface == 4 => self.lining.lerp(self.coat, smoothstep(0.10, 0.45, y)),
            Autumn if surface == 7 => self.hide,
            // Teal on the insignia, porcelain on the cap, orange on the coat.
            Medic if surface == 4 && d.y > 1.25 * d.x => self.lining,
            Medic if surface == 4 => self.trim,
            Celestial if surface == 4 && !warm => self.metal,
            Celestial if surface == 4 && d.z > 0.41 * d.x => self.coat,
            Celestial if surface == 4 => self.lining,
            Celestial if surface == 7 => self.metal,
            Ronin if surface == 4 => self.lining,
            Ronin if surface == 5 && d.x > 1.6 * d.y => self.coat,
            Ronin if surface == 5 && t > 0.50 => self.trim,
            Ronin if surface == 5 => self.hide,
            _ => return self.hardware(d),
        };
        (face * shade, 0.)
    }

    fn torso(&self, s: u8, p: Vec3, d: Vec3) -> (Vec3, f32) {
        let x = p.x.abs();
        let y = p.y;
        let z = p.z;
        let warm = d.x > d.y && d.y > d.z;
        let peak = d.max_element();
        let shade = 0.61 + 0.41 * peak;
        let coat = self.coat;
        let lining = self.lining;
        let trim = self.trim;
        let brass = self.metal;
        let lamp = self.light;
        let hide = self.hide;

        if s == 5 {
            return match self.style {
                Chemist if d.y > 2. * d.x && d.y > 3. * d.z => (lamp * shade, 0.12),
                Polar if !warm && d.z > 0.37 => (lamp * shade, 0.065),
                Express if d.z > d.y && d.y > d.x => (lining * shade, 0.),
                Magma if warm => (
                    self.metal.lerp(lamp, smoothstep(0.43, 0.86, peak)) * shade,
                    0.13,
                ),
                Autumn if !warm && peak < 0.45 => (lining * shade, 0.),
                Medic if d.y > 1.8 * d.x => (lamp * shade, 0.06),
                Medic if d.y > 1.12 * d.x => (lining * shade, 0.),
                Medic => (trim * shade, 0.),
                Ronin if d.x > 1.8 * d.y => (coat * shade, 0.),
                _ => self.hardware(d),
            };
        }
        if s == 7 {
            return match self.style {
                Demolition if d.z > d.x => (lining * shade, 0.),
                Voltage if peak < 0.055 => (lining * shade * 0.6, 0.),
                Express if !warm => (lining * shade, 0.),
                _ => (hide * shade, 0.),
            };
        }

        let cloth = match self.style {
            // The sailor's three existing white cords become metallic frogging.
            Corsair if s == 3 && d.y < d.z && d.z < 1.6 * d.x => lining,
            Corsair if s == 3 => return (d, 0.),
            Corsair if warm && z > 0.25 => lining,
            Corsair if warm && y > 1.26 => trim,
            Corsair if warm && y > 0.94 => brass,
            Corsair if warm => hide,
            Corsair => coat.lerp(lining, smoothstep(1.23, 1.44, y - 0.46 * x)),
            // Two bands of solution on the chemical tanks, high collar,
            // lined pockets and a seam down the back of the lab coat.
            Chemist if d.y > 1.6 * d.x && d.y > 2. * d.z => return (lamp * shade, 0.07),
            Chemist if s == 3 => return (d, 0.),
            Chemist if z < -0.215 => lining.lerp(lamp, piping(y - 1.18, 0.12)),
            Chemist if z > 0.21 && y > 1.27 => trim,
            Chemist if z > 0.21 && y < 1.12 => lining,
            Chemist => coat.lerp(lining, piping(x - 0.02, 0.053)),
            Polar if s == 3 && d.y < d.z && d.x > d.y * 0.47 => return (d, 0.),
            Polar if s == 3 => return (lamp.lerp(coat, smoothstep(1.22, 1.48, y)), 0.055),
            Polar if z > 0.28 && x < 0.30 => lining.lerp(lamp, smoothstep(0.32, 1., y)),
            Polar => coat.lerp(lining, piping(y - 0.37 - 0.20 * x, 0.10)),
            Voltage if s == 3 && d.z > d.y * 1.5 => {
                (lamp * 0.69).lerp(trim, piping(y - 1.305, 0.034))
            }
            Voltage if s == 3 => return (d, 0.),
            Voltage if d.x > d.y * 2.4 => trim,
            Voltage if warm => lamp,
            Voltage if d.x > d.y * 1.3 => lining,
            Voltage => coat.lerp(lining, piping(y - 1.3 + 0.62 * x, 0.048)),
            // The keg's longitudinal seams meet both steel hoops. Place the
            // alternating warning marks between the hoops, below the fuses.
            Demolition if s == 3 && d.z < 1.6 * d.x => lining,
            Demolition if s == 3 => return (d, 0.),
            Demolition if d.x > 4. * d.y => trim,
            Demolition if z > 0.265 && d.x > 3.0 * d.y => trim,
            Demolition if y > 1.3 && z < 0.2 => coat,
            Demolition if y > 1.3 || y < 0.87 => lining,
            Demolition => self.hazard(p.x + 0.54 * (y - 1.07), 0.24),
            Hornet if z > 0.259 && d.z < 0.26 => {
                if (y - 1.114).abs() < 0.05 {
                    trim
                } else {
                    lining
                }
            }
            Hornet if z < -0.18 => lining.lerp(coat, piping(y - 1.14, 0.095)),
            Hornet => coat.lerp(lining, piping(y - 1.10 - 0.52 * x, 0.069)),
            Express if s == 3 && y < 1.35 => lining,
            Express if s == 3 => return (d, 0.),
            Express if warm => hide,
            Express if d.x > d.z * 0.55 && z > 0.23 => brass,
            Express if z > 0.22 && x < 0.235 => lining,
            Express => coat,
            Magma if warm && p.z > 0.23 => coat.lerp(lining, smoothstep(1.27, 0.72, y + 0.42 * x)),
            Magma if warm => hide,
            Magma => coat,
            Autumn if y > 1.52 && d.y > d.x => coat,
            Autumn if y > 1.52 => trim,
            Autumn if d.y > d.x && d.x > d.z => lining,
            Autumn => coat,
            Medic if s == 3 && d.y > d.z * 0.82 && d.x < 0.19 => lining,
            Medic if s == 3 => return (d, 0.),
            Medic if d.y > 1.16 * d.x => lining,
            Medic if z > 0.20 && (y > 1.26 || y < 1.08) => trim,
            Medic => coat.lerp(trim, piping(y - 1.215 + 0.20 * x, 0.048)),
            Celestial if s == 3 && d.y > 2.3 * d.x => brass,
            Celestial if s == 3 => return (d, 0.),
            Celestial if z < -0.23 => trim,
            Celestial if z > 0.236 => lining,
            Celestial => coat.lerp(lining, smoothstep(1.03, 1.37, y)),
            Ronin if s == 3 && d.x > d.y => coat,
            Ronin if s == 3 => return (d, 0.),
            // A lacquered cuirass under the raised sash and linen waist knot.
            Ronin => lining.lerp(coat, piping(y - 1.17 - 0.18 * x, 0.035)),
        };
        (cloth * shade, 0.)
    }

    fn hazard(&self, u: f32, period: f32) -> Vec3 {
        let d = (u / period).rem_euclid(1.);
        self.lining.lerp(self.coat, piping(d - 0.5, 0.39))
    }

    fn hardware(&self, d: Vec3) -> (Vec3, f32) {
        let peak = d.max_element();
        let paint = if self.style == Magma && d.x < d.z {
            self.coat.lerp(self.metal, 0.35 * peak)
        } else if peak > 0.53 && d.x < 0.56 * d.y {
            self.light
        } else if d.x > d.z && d.x > d.y {
            self.metal.lerp(self.trim, smoothstep(0.40, 0.95, peak))
        } else {
            self.lining.lerp(self.metal, smoothstep(0.11, 0.79, peak))
        };
        (paint * (0.53 + 0.47 * peak), 0.)
    }

    fn anchor(&self, d: Vec3) -> (Vec3, f32) {
        let t = smoothstep(0.1, 0.60, d.z);
        (self.lining.lerp(self.metal, t).lerp(self.trim, t * t), 0.)
    }

    fn blade(&self, d: Vec3) -> (Vec3, f32) {
        if d.x > d.y * 2.5 {
            return (self.coat, 0.);
        }
        if d.x > d.y {
            return (self.metal, 0.);
        }
        (self.lining.lerp(self.trim, smoothstep(0.12, 0.77, d.z)), 0.)
    }

    fn forge(&self, d: Vec3) -> (Vec3, f32) {
        let heat = smoothstep(0.30, 0.97, d.x);
        if d.x > d.y * 1.4 {
            return (
                self.metal.lerp(self.light, heat) * (0.53 + 0.47 * d.x),
                0.11 * heat,
            );
        }
        (self.coat.lerp(self.metal, 0.56 * d.z), 0.)
    }

    // Chamber, stock and glove pieces are shared by the receiver and each
    // moving joint. World receivers mirror depth, so measure along |Z|.
    fn equipment(&self, name: &str, s: u8, p: Vec3, d: Vec3) -> (Vec3, f32) {
        let warm = d.x > d.y && d.y > d.z;
        let t = d.max_element();
        let shade = 0.55 + 0.48 * t;
        let coat = self.coat * shade;
        let lining = self.lining * shade;
        let trim = self.trim * shade;
        let metal = self.metal * shade;
        let hide = self.hide * shade;
        let lamp = self.light * shade;
        let z = p.z.abs();
        if s == 4 && !matches!(name, "npc-arrow" | "npc-guitar") {
            // Cuff, folded fabric, seam thread and sleeve buttons came out of
            // the same loft. Distinguish the cuff by its original pigment.
            let cuff = match self.style {
                Corsair | Polar | Express => t > 0.27,
                Chemist | Hornet | Medic => d.x > 1.2 * d.y && d.y > 1.7 * d.z || d.y > 1.65 * d.x,
                Ronin | Voltage => d.x > 2. * d.y,
                Magma => warm,
                Autumn => warm,
                Celestial => !warm,
                Demolition => d.y > 2.35 * d.z,
            };
            if self.style == Ronin && t < 0.04 {
                return (lining, 0.);
            }
            if self.style == Magma && warm {
                return (self.lining * shade, 0.);
            }
            return if cuff { (trim, 0.) } else { (coat, 0.) };
        }
        if s == 8 {
            return match self.style {
                Hornet => (lining.lerp(metal, smoothstep(0.12, 0.75, t)), 0.),
                Autumn => (hide.lerp(coat, smoothstep(0.1, 0.26, t)), 0.),
                _ => (hide, 0.),
            };
        }
        match self.style {
            Corsair if warm && s == 7 && t > 0.23 => (trim, 0.),
            Corsair if warm && s == 7 => (hide, 0.),
            Corsair if warm => (metal, 0.),
            Corsair => self.anchor(d),
            // Lime assay ticks, satin receiver and a bright alloy valve.
            Chemist if d.y > 1.65 * d.z && d.y > d.x => (lamp, 0.055),
            Chemist if warm || name == "valve" => (metal, 0.),
            Chemist if s == 7 => (lining, 0.),
            Chemist => (
                lining
                    .lerp(coat, smoothstep(0.07, 0.2, t))
                    .lerp(metal, smoothstep(0.28, 0.68, t)),
                0.,
            ),
            Polar if s == 7 => (lining.lerp(coat, smoothstep(0.07, 0.36, t)), 0.),
            Polar if warm => (trim, 0.),
            Polar if t > 0.60 => (lamp, 0.045),
            Polar => (lining.lerp(coat, smoothstep(0.06, 0.54, t)), 0.),
            // Lacquer, binding, pickups and fret markers. Give the lightning
            // bolt on the soundboard the same light as the mohawk tips.
            Voltage if d.x > 1.6 * d.y && d.z > d.y && t < 0.8 => (trim, 0.02),
            Voltage if d.x > d.z && t > 0.53 => (lamp, 0.065),
            Voltage if d.z > d.x && t > 0.30 => (self.metal * shade, 0.),
            Voltage if warm => (hide, 0.),
            Voltage if s == 7 => (coat, 0.),
            Voltage if s == 4 => (lining, 0.),
            Voltage => (lining.lerp(metal, smoothstep(0.11, 0.45, t)), 0.),
            // Stripe the twelve staves between the two solid metal hoops.
            Demolition if name == "cartridge" && d.x > 2.5 * d.y => (trim, 0.),
            Demolition if warm && s == 7 && z < 0.48 => {
                let line = (p.y - 0.034).atan2(p.x) * 2. + 7. * z;
                let mask = smoothstep(-0.27, 0.27, line.sin());
                (lining.lerp(coat, mask), 0.)
            }
            Demolition if warm && t > 0.71 => (coat, 0.),
            Demolition if warm && t > 0.28 => (trim, 0.),
            Demolition => (lining.lerp(metal, smoothstep(0.09, 0.48, t)), 0.),
            Hornet if warm && s == 7 => (coat.lerp(lining, piping(z - 0.097, 0.035)), 0.),
            Hornet if warm && d.y > 0.46 * d.x => (trim, 0.),
            Hornet if warm => (metal, 0.),
            Hornet if t > 0.38 => (lamp, 0.045),
            Hornet => (hide, 0.),
            Express if name == "steam-needle" => (trim, 0.),
            Express if warm && s == 7 => (hide, 0.),
            Express if warm => (metal.lerp(trim, smoothstep(0.38, 0.92, t)), 0.),
            Express if name == "form-1" && t > 0.32 => (trim, 0.),
            Express => (
                lining
                    .lerp(coat, smoothstep(0.06, 0.24, t))
                    .lerp(trim, smoothstep(0.35, 0.86, t)),
                0.,
            ),
            Magma if s == 7 && !warm => (self.coat * shade, 0.),
            Magma => self.forge(d),
            // Leaf-tip fade on the flexible bow limbs. String and nock are
            // independent joints in both rigs, with different rest origins.
            Autumn if name.contains("string-") => (trim, 0.),
            Autumn if name.contains("bow-") && s == 7 => {
                let reach = p.y.abs();
                let leaf = lining.lerp(coat, smoothstep(0.02, 0.24, reach));
                let edge = piping(reach - 0.345, 0.048).max(smoothstep(0.39, 0.45, reach));
                (leaf.lerp(trim, edge) * (0.64 + 0.36 * t), 0.)
            }
            Autumn if name == "npc-arrow" || name == "arrow" => {
                if d.y > d.x && d.y > d.z {
                    (coat, 0.)
                } else if warm {
                    (trim, 0.)
                } else {
                    (lamp, 0.07)
                }
            }
            Autumn if warm && s == 7 => (hide, 0.),
            Autumn => self.hardware(d),
            // The syringe cross is dark teal on porcelain, like the cap.
            Medic if d.y > 2. * d.x && d.y > d.z && t > 0.39 => (lamp, 0.055),
            Medic if d.y > d.x && d.y > d.z && t > 0.65 => (trim, 0.),
            Medic if d.z > d.x && d.y > d.z => (lining, 0.),
            Medic if s == 7 => (hide, 0.),
            Medic => (
                lining
                    .lerp(coat, smoothstep(0.05, 0.26, t))
                    .lerp(metal, smoothstep(0.30, 0.55, t)),
                0.,
            ),
            // The brass compass card carries a navy dial, a pale north pole
            // and a double-colour needle visible above the radial markings.
            Celestial if name == "compass-needle" && !warm => (lamp, 0.06),
            Celestial if warm && d.z > 0.55 * d.y && t > 0.60 => (lining, 0.),
            Celestial if warm && s == 7 && t < 0.18 => (hide, 0.),
            Celestial if warm && s == 7 => (coat, 0.),
            Celestial if warm => (metal.lerp(trim, smoothstep(0.31, 0.85, t)), 0.),
            Celestial if t > 0.1 => (lamp, 0.055),
            Celestial => (lining, 0.),
            Ronin if s == 7 || s == 4 => (lining, 0.),
            Ronin if d.x > d.y && d.z > d.y * 2. && d.x < 0.4 => (trim, 0.),
            Ronin if d.x > d.y && d.z > d.y * 2. => (coat, 0.),
            Ronin if d.z > 0.70 && d.x > 0.65 => (trim, 0.),
            Ronin => self.blade(d),
        }
    }
}
