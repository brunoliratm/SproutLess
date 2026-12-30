//! Each finish works in the rest frame of the joint. Dye already contains
//! creases, veins and contact shading from the packed sculpture.
use super::{smoothstep, Finish, Kind, Node, Vec3};

use crate::emission::linear;
use std::sync::LazyLock;

pub(super) fn finish(id: &str, skin: &str) -> Option<Finish> {
    macro_rules! garden {
        ($colors:expr,$recipe:ident) => {
            |k, n, _, p, d| {
                static CHIPS: LazyLock<[Vec3; 3]> = LazyLock::new(|| $colors.map(linear));
                paint(k, n, p, d, *CHIPS, $recipe)
            }
        };
    }
    let f: Finish = match (id, skin) {
        ("abacaxi", "solsticio") => garden!([0xff8d24, 0x693177, 0xffdb64], pineapple),
        ("pimenta", "brasas") => garden!([0xd33320, 0x29223b, 0xffbf36], pepper),
        ("bambu", "porcelana") => garden!([0xfff4de, 0x1855ae, 0x54c7dc], bamboo),
        ("melancia", "limonada") => garden!([0xfede35, 0x84d63a, 0xff6199], melon),
        ("lirio", "opala") => garden!([0xffc2db, 0x5649b3, 0x7ef0d2], lily),
        ("orquidea", "eclipse") => garden!([0x252044, 0x4149ab, 0xffba54], orchid),
        ("cacau", "praline") => garden!([0x76352e, 0x284f44, 0xffe4b5], cocoa),
        ("hortela", "orvalho") => garden!([0x088b78, 0x104651, 0xcefff2], mint),
        ("pitaya", "nectarina") => garden!([0xff7649, 0x217975, 0xffd378], dragon),
        ("cebola", "ametista") => garden!([0x7925b2, 0x281756, 0x7be7ef], onion),
        ("milho", "caramelo") => garden!([0xdb6d2c, 0x76262b, 0xfff0b2], corn),
        ("coco", "mare") => garden!([0x089fbd, 0x17466e, 0xfff2cc], palm),
        ("lavanda", "sakura") => garden!([0xff8fab, 0x49344d, 0xfff1e0], cherry),
        ("vitoria", "imperial") => garden!([0xb3133f, 0x15423a, 0xffc857], lotus),
        ("bananeira", "tucano") => garden!([0xff9f15, 0x17243b, 0x0dc5b0], toucan),
        ("dioneia", "veneno") => garden!([0x0b6877, 0x191531, 0xc1fa28], venom),
        _ => return None,
    };
    Some(f)
}

// Constant sRGB paint chips, converted to linear RGB before interpolation.
macro_rules! rgb {
    ($hex:literal) => {{
        static SWATCH: LazyLock<Vec3> = LazyLock::new(|| linear($hex));
        *SWATCH
    }};
}

struct Sample<'a> {
    name: &'a str,
    p: Vec3,
    dye: Vec3,
    v: f32,
    reach: f32,
    weapon: bool,
    fruit: Vec3,
    leaf: Vec3,
    trim: Vec3,
}

impl Sample<'_> {
    fn green(&self) -> bool {
        self.dye.y > self.dye.x && self.dye.y > self.dye.z
    }

    fn foliage(&self) -> Vec3 {
        let t = self.reach * (0.54 + self.v).min(1.);
        (self.leaf * (0.24 + self.v * 1.12)).lerp(self.trim, 0.83 * t.powi(3))
    }
}

fn paint(
    kind: Kind,
    joint: &Node,
    p: Vec3,
    dye: Vec3,
    palette: [Vec3; 3],
    recipe: fn(&Sample) -> Vec3,
) -> (Vec3, f32) {
    let name = joint.name.as_str();
    let v = dye.max_element();
    if name.starts_with("expression-") {
        return (dye, 0.);
    }
    let [fruit, leaf, trim] = palette;
    if name.starts_with("shot-nozzle-") || name == "weapon-charge" {
        return if v > 0.31 {
            (trim * (0.55 + v * 0.52), 0.12)
        } else {
            (leaf * (0.09 + v), 0.)
        };
    }
    let weapon = matches!(kind, Kind::Weapon);
    if weapon && name == "weapon-body" && v < 0.022 {
        return (dye * 0.5, 0.);
    }
    let axis = joint.data.tip - joint.position;
    let reach = if weapon {
        smoothstep(0.36, -0.14, p.z)
    } else if axis.length_squared() > 0.0001 {
        ((p - joint.position).dot(axis) / axis.length_squared()).clamp(0., 1.)
    } else {
        smoothstep(0.18, 0.92, p.length())
    };
    let s = Sample {
        name,
        p,
        dye,
        v,
        weapon,
        fruit,
        leaf,
        trim,
        reach,
    };
    let color = match name {
        "root-fibre" => leaf * (0.22 + v),
        "plant-base" => leaf * (0.28 + v),
        "rosette-leaf" if joint.position.y < 0.5 => s.foliage(),
        "weapon-leaf" => s.foliage(),
        _ => recipe(&s),
    };
    (color, 0.025 * color.max_element())
}

// The dark eyes of the rind stay visible inside each raised golden scale.
fn pineapple(s: &Sample) -> Vec3 {
    let p = s.p;
    if s.green() {
        return s.foliage();
    }
    if s.name == "weapon-petal" {
        return rgb!(0xaf2541).lerp(s.trim, s.v);
    }
    let h = if s.weapon {
        smoothstep(0.11, -0.34, p.z)
    } else if p.x.abs() > 0.44 {
        smoothstep(0.49, 0.9, p.y)
    } else {
        smoothstep(0.58, 1.65, p.y + p.x * 0.22)
    };
    let warm = rgb!(0xa32751).lerp(s.fruit, h).lerp(s.trim, h.powi(3));
    let centre = smoothstep(0.14, 0.72, s.dye.y * 1.8);
    (s.leaf * 0.33).lerp(warm, 0.35 + centre * 0.65) * (0.4 + s.v * 0.67)
}

fn pepper(s: &Sample) -> Vec3 {
    if s.green() {
        return s.foliage().lerp(s.leaf, 0.37);
    }
    let p = s.p;
    let heat = if s.weapon {
        smoothstep(0.04, -0.44, p.z)
    } else {
        smoothstep(1.4, 0.72, p.y + 0.10 * (p.x * 16.).sin())
    };
    let ember = s.fruit.lerp(s.trim, heat.powi(3));
    let coal = smoothstep(0.44, 0.87, heat + 0.44 * s.dye.y);
    let ash = s.leaf.lerp(ember, coal);
    let cheek = if s.weapon {
        smoothstep(0.03, 0.16, p.z)
    } else {
        let face = Vec3::new((p.x - 0.20) * 1.4, p.y - 1.29, (p.z - 0.39) * 0.6);
        smoothstep(0.72, 0.28, face.length())
    };
    ash.lerp(rgb!(0xe7471c), cheek) * (0.54 + 0.6 * s.v)
}

fn bamboo(s: &Sample) -> Vec3 {
    if matches!(s.name, "wind-leaf" | "weapon-leaf") {
        return s.foliage();
    }
    let p = s.p;
    let cobalt = s.leaf.lerp(s.trim, smoothstep(0.18, 0.76, s.v));
    let porcelain = if s.weapon {
        let gap = [0.145, 0.033, -0.09, -0.216, -0.339, -0.420]
            .iter()
            .map(|&z| (p.z - z).abs())
            .fold(1., f32::min)
            * 2.3;
        let glaze = s.fruit.lerp(cobalt, smoothstep(0.026, 0.004, gap));
        glaze.lerp(s.leaf, 0.89 * smoothstep(0.03, 0.009, (gap - 0.071).abs()))
    } else if p.z > 0.44 {
        // A dark opening inside the blue rim of the hollow shoot.
        let radius = ((p.x - 0.51).powi(2) + (p.y - 0.81).powi(2)).sqrt();
        rgb!(0x081339).lerp(s.leaf, smoothstep(0.078, 0.091, radius))
    } else if s.v < 0.205 || s.v > 0.715 {
        // The dark and pale rings are separate meshes. Each long culm
        // has vertices only at its two ends, at exactly the same heights.
        cobalt
    } else {
        // Vary the glaze along the longitudinal fibres of the ivory stalks.
        let vein = smoothstep(0.44, 0.68, s.v);
        let cobalt_tip = smoothstep(1.77, 1.98, p.y);
        s.fruit.lerp(s.trim, 0.22 * vein).lerp(s.leaf, cobalt_tip)
    };
    porcelain * (0.57 + 0.68 * s.v)
}

fn melon(s: &Sample) -> Vec3 {
    let p = s.p;
    if !s.green() {
        if s.v < 0.13 {
            return rgb!(0x431939);
        }
        return s.fruit.lerp(rgb!(0xfff492), s.dye.y * 0.8);
    }
    if !s.weapon && (s.name != "plant-body" || p.y < 0.32 || p.x.abs() > 0.91) {
        return s.foliage();
    }
    let stripe = smoothstep(0.16, 0.44, s.dye.y);
    let lime = rgb!(0x2b9850).lerp(s.leaf, stripe);
    let lime = lime.lerp(s.fruit, 0.74 * stripe * stripe);
    let pink = if s.weapon {
        smoothstep(-0.20, -0.29, p.z)
    } else {
        smoothstep(0.41, 0.52, p.z) * smoothstep(0.41, 0.59, p.x)
    };
    lime.lerp(s.trim, pink)
        .lerp(rgb!(0xfff3b8), smoothstep(0.64, 0.85, s.v))
}

fn lily(s: &Sample) -> Vec3 {
    let p = s.p;
    let radius = (p - Vec3::new(0., 1.43, 0.)).truncate().length();
    let t = if s.weapon {
        smoothstep(0.03, -0.40, p.z)
    } else {
        smoothstep(0.14, 0.67, radius)
    };
    if !s.weapon && p.y < 1.13 && p.x.abs() < 0.29 && s.name == "plant-body" {
        return s.foliage();
    }
    // A cool blue ribbon under the pink lip. The ice-bright freckles keep
    // their distinct high value on the six articulated tepals.
    let ribbon = s.trim.lerp(s.fruit, smoothstep(0.25, 0.69, t));
    let opal = s
        .leaf
        .lerp(ribbon, smoothstep(0., 0.57, t))
        .lerp(rgb!(0xfff4df), smoothstep(0.81, 1., t) * 0.7);
    opal.lerp(s.trim, smoothstep(0.75, 0.98, s.v) * 0.67) * (0.34 + 0.72 * s.v)
}

fn orchid(s: &Sample) -> Vec3 {
    let p = s.p;
    if s.name == "orchid-canopy" || s.green() {
        if p.z > 0.28 && !s.weapon || s.weapon && p.z < -0.26 {
            return s.trim * (0.53 + s.v * 0.54);
        }
        return s.foliage().lerp(s.leaf * 0.42, 0.50);
    }
    if s.name == "plant-body" || s.name == "weapon-body" {
        return rgb!(0xc5bcff).lerp(rgb!(0xffebcc), smoothstep(0.46, 0.78, s.v))
            * (0.38 + s.v * 0.67);
    }
    let r = if s.weapon {
        (p - Vec3::new(0., 0.04, 0.)).truncate().length() / 0.16
    } else {
        (p - Vec3::new(0., 1.45, 0.)).truncate().length() / 0.71
    };
    let ring = smoothstep(0.80, 0.98, r.max(s.v));
    let night = s.fruit.lerp(s.leaf, smoothstep(0.34, 0.80, r));
    night.lerp(s.trim, ring * 0.84) * (0.60 + s.v * 0.68)
}

fn cocoa(s: &Sample) -> Vec3 {
    if s.green() {
        return s.foliage();
    }
    let p = s.p;
    // A scalloped white chocolate dip over the ribs, with caramel highlights.
    let y = if s.weapon {
        -p.z * 2.3
    } else if s.name == "form-1" {
        p.y + 1.16
    } else if p.x.abs() > 0.41 {
        p.y * 2.1
    } else {
        p.y
    };
    let drip = 0.10 * (14. * p.x + 4. * p.z).cos() + 0.04 * (22. * p.z).sin();
    let cream = smoothstep(1.42, 1.58, y + drip).max(smoothstep(0.37, 0.68, s.dye.y));
    let bark = rgb!(0x4e1b32).lerp(s.fruit, smoothstep(0.06, 0.35, s.v));
    let ridge = smoothstep(0.071, 0.38, s.dye.y);
    bark.lerp(rgb!(0xe79943), ridge * 0.65).lerp(s.trim, cream) * (0.62 + 0.51 * s.v)
}

fn mint(s: &Sample) -> Vec3 {
    let p = s.p;
    let midrib = s.dye.x / (s.dye.y + 0.01);
    let frost = smoothstep(0.47, 0.84, midrib);
    let centre = s.name == "plant-body" && p.y > 0.88;
    let reach = if centre {
        smoothstep(1.11, 1.99, p.y)
    } else {
        s.reach
    };
    let mint = s.leaf.lerp(s.fruit, smoothstep(0.10, 0.69, s.v));
    let edge = smoothstep(0.68, 1., reach);
    let wet = smoothstep(0.51, 0.9, s.v);
    mint.lerp(s.trim, 0.37 * frost + 0.38 * edge + 0.28 * wet) * (0.58 + 0.58 * s.v)
}

fn dragon(s: &Sample) -> Vec3 {
    let p = s.p;
    let height = if s.weapon {
        smoothstep(-0.12, -0.57, p.z)
    } else {
        smoothstep(0.49, 1.65, p.y)
    };
    if s.green() {
        let edge = smoothstep(0.36, 0.76, s.dye.x);
        return s.leaf.lerp(s.trim, edge) * (0.34 + s.v);
    }
    if s.dye.z > s.dye.y && s.v < 0.065 {
        return rgb!(0x602133) * (0.36 + s.v * 8.);
    }
    if s.dye.y > s.dye.x * 0.50 {
        return rgb!(0xffedd0) * (0.5 + 0.53 * s.v);
    }
    let rind = rgb!(0xcf2248)
        .lerp(s.fruit, height)
        .lerp(s.trim, height.powi(4));
    rind * (0.39 + 0.76 * s.v)
}

fn onion(s: &Sample) -> Vec3 {
    if s.name == "wind-leaf" || s.green() {
        return s.foliage().lerp(s.trim, smoothstep(0.46, 0.72, s.v));
    }
    // The authored onion has ten twisting furrows. Carry a band of quartz
    // over the shoulders of each one, across both smaller side bulbs too.
    let p = s.p;
    let (x, y, height) = if s.weapon {
        (p.x * 11., (p.y - 0.036) * 11., smoothstep(0.13, -0.25, p.z))
    } else if p.x.abs() > 0.45 {
        (
            (p.x - p.x.signum() * 0.5) * 11.,
            (p.y - 0.51) * 11.,
            smoothstep(0.13, 0.44, p.z),
        )
    } else {
        (p.x / 0.56, p.z / 0.43, smoothstep(0.16, 1.31, p.y))
    };
    let side = (x.atan2(y) * 10. - height * 1.6).cos();
    let facet = smoothstep(0.20, 0.62, s.v);
    let quartz = smoothstep(0.55, 0.98, height + side * 0.10);
    s.leaf
        .lerp(s.fruit, facet)
        .lerp(rgb!(0xe7b7ff), quartz * 0.72 + 0.12 * facet)
        .lerp(s.trim, smoothstep(0.86, 1.04, height + side * 0.19) * 0.52)
}

fn corn(s: &Sample) -> Vec3 {
    if s.green() {
        return s.foliage().lerp(s.leaf, 0.18);
    }
    let p = s.p;
    let hot = if s.weapon {
        smoothstep(-0.06, -0.43, p.z)
    } else {
        smoothstep(0.74, 1.76, p.y)
    };
    // Brown sugar gathers in the kernel valleys and the folds of the popcorn.
    let cream = smoothstep(0.52, 0.80, s.dye.y).max(smoothstep(0.14, 0.50, s.dye.z));
    let toffee = s.leaf.lerp(s.fruit, smoothstep(0.06, 0.53, s.v));
    toffee
        .lerp(s.trim, cream)
        .lerp(rgb!(0xfff8e5), 0.47 * hot * cream)
        * (0.55 + s.v * 0.55)
}

fn palm(s: &Sample) -> Vec3 {
    if s.green() {
        if s.name == "flutter" {
            return rgb!(0xe4664e).lerp(rgb!(0xffc16c), s.v);
        }
        return s.foliage().lerp(s.fruit, 0.28 * s.reach);
    }
    let p = s.p;
    if s.name == "weapon-petal" {
        return s.trim * (0.24 + s.v);
    }
    if !s.weapon && (p.y < 0.79 || p.z < -0.16 || p.x > 0.33) {
        return s.leaf.lerp(rgb!(0x5993ac), smoothstep(0.22, 0.65, s.v));
    }
    // Two crests run across the shell, following its curve below the mouth.
    let wave = if s.weapon {
        -p.z * 3. + p.x * 0.65 + 0.10 * (23. * p.x).sin()
    } else {
        p.y + 0.027 * (8. * p.x + 0.47).sin()
    };
    let ocean = s.leaf.lerp(s.fruit, smoothstep(0.75, 1.24, wave));
    let foam = smoothstep(0.086, 0.015, (wave - 1.004).abs())
        + 0.51 * smoothstep(0.052, 0., (wave - 0.823).abs());
    ocean.lerp(s.trim, foam) * (0.50 + 0.66 * s.v)
}

fn cherry(s: &Sample) -> Vec3 {
    if s.dye.y >= s.dye.z || s.dye.y > s.dye.x && s.dye.z < 1.06 * s.dye.y {
        return s.leaf.lerp(rgb!(0x9e5e6e), smoothstep(0.11, 0.57, s.v));
    }
    let p = s.p;
    if s.name == "plant-body" {
        return rgb!(0xe0618e).lerp(rgb!(0xffdac9), smoothstep(0.82, 1.53, p.y))
            * (0.60 + 0.65 * s.v);
    }
    // Pink cups carry a narrow strawberry throat and an ivory scalloped lip.
    let lip = smoothstep(0.31, 0.70, s.v);
    let bud = rgb!(0xa32d68).lerp(s.fruit, smoothstep(0.08, 0.45, s.v));
    bud.lerp(s.trim, lip) * (0.72 + 0.28 * s.v)
}

fn lotus(s: &Sample) -> Vec3 {
    let p = s.p;
    if s.green() {
        let vein = smoothstep(0.36, 0.67, s.dye.x);
        let jade = s.leaf.lerp(rgb!(0x188178), smoothstep(0.10, 0.52, s.v));
        return jade.lerp(s.trim, vein);
    }
    // The cheek ovals and the front petals are separate meshes. Give the
    // cheeks a warm blush and keep all three rows of petals in ruby velvet.
    if s.name == "plant-body" {
        let blush = smoothstep(0.46, 0.31, s.dye.y / (s.dye.x + 0.001));
        return rgb!(0xffdaab).lerp(rgb!(0xff7b7a), blush) * (0.38 + s.v * 0.64);
    }
    if s.name == "flutter" {
        return if p.y > 1.18 {
            s.trim * (0.47 + 0.63 * s.v)
        } else {
            s.leaf * (0.44 + s.v)
        };
    }
    let rim = if s.weapon {
        smoothstep(0.30, 0.83, s.dye.y)
    } else {
        smoothstep(0.64, 0.99, s.reach) * smoothstep(0.92, 1.50, p.y)
    };
    let red = rgb!(0x570f43).lerp(s.fruit, smoothstep(0.17, 0.76, s.v));
    red.lerp(rgb!(0xf85965), smoothstep(0.08, 0.81, s.dye.y) * 0.74)
        .lerp(s.trim, rim)
        * (0.53 + 0.58 * s.v)
}

fn toucan(s: &Sample) -> Vec3 {
    if s.green() {
        let leaf = s.leaf.lerp(s.trim, smoothstep(0.15, 0.54, s.v));
        return leaf.lerp(s.fruit, s.reach.powi(4) * 0.70);
    }
    if s.dye.z > s.dye.y {
        return rgb!(0xde3055).lerp(s.fruit, s.v * 0.54);
    }
    // The peel becomes a beak, black-tipped with a narrow vermilion saddle.
    let p = s.p;
    let end = if s.weapon {
        -p.z * 2.25
    } else if s.name == "flutter" {
        p.x.abs() * 1.25
    } else {
        p.x * 1.20 + 0.30
    };
    let bill = s
        .fruit
        .lerp(rgb!(0xffda5e), smoothstep(0.24, 0.64, s.dye.y));
    let red = bill.lerp(rgb!(0xef4229), smoothstep(0.50, 0.77, end));
    red.lerp(s.leaf, smoothstep(0.75, 0.88, end)) * (0.55 + s.v * 0.60)
}

fn venom(s: &Sample) -> Vec3 {
    let p = s.p;
    if s.name == "trap-jaw" {
        if s.dye.x > s.dye.y {
            return rgb!(0x7e154c).lerp(rgb!(0xff446b), smoothstep(0.23, 0.82, s.v));
        }
        // Keep the sensory cilia bright along both lobes of the hinge.
        let rim = smoothstep(0.41, 0.76, s.dye.x / (s.dye.y + 0.001));
        return s.leaf.lerp(s.fruit, s.v).lerp(s.trim, rim) * (0.51 + s.v * 0.55);
    }
    let head = smoothstep(0.86, 1.85, p.y + 0.17 * p.x);
    let chevron = p.y + 0.46 * p.x.abs();
    let band = smoothstep(0.09, 0.01, (chevron - 1.52).abs());
    let cheek = smoothstep(0.27, 0.41, p.x.abs());
    let distance = (p.x.abs() - 0.405).hypot(p.y - 1.83);
    let spot = smoothstep(0.064, 0.018, distance);
    let teal = s.leaf.lerp(s.fruit, head);
    teal.lerp(s.trim, (band * cheek + spot).min(1.)) * (0.59 + 0.95 * s.v)
}
