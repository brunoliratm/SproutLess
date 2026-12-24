//! Gameplay takes for the ability reels. Both human participants enter through
//! the ordinary LAN controller; only the opening positions and cast are staged.
use super::*;
use broto_sim::Enemy;
use std::f32::consts::FRAC_PI_2;

const DT: f32 = 1. / 60.;
const TAKES: &[(&str, usize)] = &[
    ("abacaxi", 228),
    ("pimenta", 240),
    ("hortela", 216),
    ("cebola", 216),
    ("lavanda", 228),
    ("lirio", 228),
    ("arqueiro", 204),
    ("vitoria", 216),
    ("pitaya", 240),
    ("marujo", 204),
    ("ferreiro", 216),
    ("roqueiro", 228),
    ("apicultor", 216),
    ("cuspidor", 216),
    ("maquinista", 240),
    ("cacau", 240),
    ("milho", 204),
    ("mergulhador", 204),
    ("hortela-solo", 192),
    ("cebola-aliado", 192),
    ("roqueiro-solo", 216),
    ("apicultor-solo", 216),
    ("milho-rapido", 192),
];

fn at(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, 0., z)
}

fn guest(g: &Game) -> &Enemy {
    let id = g.partner_id().expect("segundo controle");
    g.allies
        .iter()
        .chain(&g.enemies)
        .find(|z| z.id == id)
        .expect("personagem convidado")
}

#[derive(Clone, Copy)]
struct Take {
    name: &'static str,
    hero: &'static str,
    frames: usize,
    start: Vec3,
    partner: Vec3,
    host: &'static str,
    ally: bool,
    extra: Option<Vec3>,
    wounded: bool,
    center: Vec3,
    distance: f32,
    rise: f32,
}
impl Take {
    fn new(name: &'static str, frames: usize) -> Self {
        let hero = name.split('-').next().unwrap();
        let plant = data().plants.iter().any(|h| h.id == hero);
        let ally = matches!(
            name,
            "hortela" | "lavanda" | "cebola-aliado" | "roqueiro" | "apicultor"
        );
        let mut s = Self {
            name,
            hero,
            frames,
            start: at(-2.9, -1.4),
            partner: at(3.3, -1.4),
            host: match (plant, ally) {
                (true, true) => "milho",
                (false, true) => "ferreiro",
                (true, false) => "cuspidor",
                (false, false) => "cacau",
            },
            ally,
            extra: None,
            wounded: matches!(hero, "hortela" | "lavanda" | "roqueiro" | "cuspidor"),
            center: at(0.2, -1.4),
            distance: 7.8,
            rise: 2.2,
        };
        match name {
            "abacaxi" => {
                s.distance = 9.;
                s.rise = 3.1;
            }
            "pimenta" => {
                s.partner = at(-0.3, 0.8);
                s.center = at(0.0, -0.9);
                s.rise = 3.1;
            }
            "hortela" => s.partner = at(1.55, -1.4),
            "hortela-solo" => {
                s.partner = at(2.1, -0.4);
                s.distance = 6.7;
            }
            "cebola" => {
                s.partner = at(-0.2, -1.4);
                s.host = "mergulhador";
                s.center = at(-1.55, -1.4);
                s.distance = 6.6;
            }
            "cebola-aliado" => {
                s.partner = at(0.2, -1.4);
                s.extra = Some(at(4.0, -0.4));
            }
            "lavanda" => {
                s.partner = at(-0.6, 0.2);
                s.center = at(-0.65, -0.8);
            }
            "lirio" => {
                s.start = at(-2.9, -1.);
                s.partner = at(3.1, -1.);
                s.rise = 3.1;
            }
            "arqueiro" => {
                s.start = at(-2.9, -1.);
                s.partner = at(3.7, -1.);
                s.rise = 3.0;
            }
            "vitoria" => {
                s.partner = at(2.6, -1.4);
                s.center = at(-0.2, -1.4);
                s.distance = 7.2;
            }
            "pitaya" => {
                s.start = at(-3.1, -2.4);
                s.partner = at(2.5, -1.0);
                s.rise = 2.;
            }
            "marujo" => {
                s.extra = Some(at(2.1, 0.3));
                s.distance = 9.5;
                s.rise = 3.4;
            }
            "ferreiro" => {
                s.partner = at(0.6, -1.85);
                s.extra = Some(at(3.5, -0.95));
                s.center = at(0.9, -1.4);
                s.distance = 9.2;
            }
            "roqueiro" | "apicultor" => {
                s.start = at(-2.9, -2.0);
                s.partner = at(-0.3, -1.0);
                s.extra = Some(at(3.8, -1.3));
                s.distance = 8.4;
            }
            "apicultor-solo" => s.host = "milho",
            "cuspidor" => {
                s.partner = at(2.55, 0.1);
                s.distance = 8.5;
                s.rise = 3.0;
            }
            "cacau" => {
                s.host = "apicultor";
                s.partner = at(0.0, -1.4);
                s.center = at(-1.4, -1.4);
                s.distance = 6.5;
            }
            "milho" | "milho-rapido" => {
                s.host = "ferreiro";
                s.partner = at(-0.5, -1.4);
                s.center = at(-1.4, -1.4);
                s.distance = 7.4;
                s.rise = 3.;
            }
            "mergulhador" => {
                // Actual high window jamb on the western building (x=-4.75).
                s.start = at(2.6, -1.82);
                s.partner = at(-0.1, 1.15);
                s.center = at(-0.65, -0.75);
                s.distance = 8.2;
                s.rise = 2.6;
            }
            _ => {}
        }
        s
    }
}

fn config(id: &str) -> Config {
    let plant = data().plants.iter().any(|h| h.id == id);
    let mut c = Config {
        mode: "equipes".into(),
        map: "vila".into(),
        side: if plant {
            "plant".into()
        } else {
            "zombie".into()
        },
        ..Default::default()
    };
    if plant {
        c.plant = id.into();
    } else {
        c.fighter = id.into();
    }
    c
}

fn setup(s: Take) -> io::Result<Game> {
    let mut g = Game::new_lan(config(s.host), config(s.hero), 37).map_err(io::Error::other)?;
    let id = g.partner_id().unwrap();
    g.time = 12.;
    g.pickups.clear();
    g.player.pos = s.partner;
    g.player.yaw = -FRAC_PI_2;
    g.player.pitch = -0.085;
    g.player.spawn_protection = 0.;
    g.player.grounded = true;
    if s.ally && s.wounded {
        g.player.hp *= 0.49;
    }
    if s.name == "cebola" {
        // The foe starts with a shield left over from the preceding fight.
        g.player.shield = 55.;
        g.player.shield_time = 6.;
    }
    // Choose a ranged figurant for the support cases, so the favo can react
    // to a real shot. A melee partner is preferred for the forge/wave cases.
    let extra_id = s.extra.and_then(|_| {
        let opponents = if s.ally { &g.enemies } else { &g.allies };
        opponents
            .iter()
            .filter(|z| z.id != id)
            .max_by(|a, b| {
                let score = |z: &Enemy| {
                    let light = !matches!(
                        z.kind.as_str(),
                        "pimenta"
                            | "cebola"
                            | "orquidea"
                            | "melancia"
                            | "coco"
                            | "bananeira"
                            | "roqueiro"
                            | "cuspidor"
                            | "bomba"
                    );
                    if s.name == "apicultor" {
                        z.d.range + if light { 60. } else { 0. }
                    } else if s.ally {
                        z.hp_max + z.d.range
                    } else {
                        -z.d.range
                    }
                };
                score(a).total_cmp(&score(b))
            })
            .map(|z| z.id)
    });
    for z in g.allies.iter_mut().chain(&mut g.enemies) {
        if z.id == id {
            z.pos = s.start;
            z.angle = FRAC_PI_2;
            z.spawn_protection = 0.;
            if s.wounded {
                z.hp *= 0.47;
            }
        } else if Some(z.id) == extra_id {
            z.pos = s.extra.unwrap();
            z.angle = -FRAC_PI_2;
            z.spawn_protection = 0.;
            z.hp = z.hp_max;
            z.death = 0.;
            z.respawn_wait = 0.;
            z.ability = 30.;
            z.cd = if s.ally { 0.55 } else { 1.7 };
        } else {
            z.hp = 0.;
            z.death = 1.;
            z.respawn_wait = 35.;
        }
    }
    g.partner_look(FRAC_PI_2, 0.);
    g.events.clear();
    Ok(g)
}

fn angles(from: Vec3, to: Vec3) -> (f32, f32) {
    let v = to - from;
    (v.x.atan2(-v.z), v.y.atan2(v.x.hypot(v.z)))
}

fn towards(input: &mut Input, from: Vec3, yaw: f32, to: Vec3, speed: f32) {
    let d = space::flat(to - from);
    // Ease the last step to avoid the body oscillating when destination is reached.
    let m = d.length().min(0.42) / 0.42 * speed;
    let v = d.normalize_or_zero();
    input.forward = (v.x * yaw.sin() - v.z * yaw.cos()) * m;
    input.side = (v.x * yaw.cos() + v.z * yaw.sin()) * m;
}

fn controls(g: &mut Game, s: Take, n: usize) -> (Input, Input) {
    let z = guest(g);
    let here = z.pos;
    let eye = here + Vec3::Y * 1.6;
    let body = z.center();
    let host_pos = g.player.pos;
    let host_body = host_pos + Vec3::Y * 1.21;
    let mut aim = host_body;
    let mut host_aim = body;
    let mut principal = Input {
        power: n == 18,
        ..Default::default()
    };
    let mut local = Input::default();
    let mut move_guest = None;
    let mut move_host = None;
    match s.name {
        "abacaxi" => {
            aim = host_body;
            if (67..116).contains(&n) {
                move_guest = Some((at(-1.35, 0.8), 0.8));
            }
            principal.power |= n == 116;
        }
        "pimenta" => {
            aim = here + Vec3::X * 4. + Vec3::Y * 1.2;
            if (28..92).contains(&n) {
                move_guest = Some((at(3.0, -1.4), 0.94));
            }
            if n >= 94 {
                let seeds = g.orchard.embers.iter().find(|t| t.owner == z.id);
                // Light a deposited seed with the ordinary cone of flame.
                if let Some(seed) = seeds.and_then(|t| t.seeds.get(t.seeds.len() / 2)) {
                    aim = seed.pos + Vec3::Y * 0.11;
                }
                principal.fire = (104..117).contains(&n);
            }
            if (54..95).contains(&n) {
                move_host = Some((at(-0.3, -1.25), 0.68));
            }
        }
        "hortela" => {
            if (56..118).contains(&n) {
                move_host = Some((at(2.25, 0.0), 0.44));
            }
        }
        "hortela-solo" => {
            aim = here + Vec3::X * 3. + Vec3::Y * 1.2;
        }
        "cebola" => {
            // Allow one glob to arrive, then burst the remaining layer.
            local.fire = n == 58;
            principal.power |= n == 120;
        }
        "cebola-aliado" => {
            if (58..125).contains(&n) {
                move_host = Some((at(1.15, -0.9), 0.4));
            }
        }
        "lavanda" => {
            aim = here + Vec3::X * 4. + Vec3::Y * 1.05;
            if n >= 62 {
                if let Some(bud) = g
                    .orchard
                    .buds
                    .iter()
                    .filter(|b| !b.flying())
                    .min_by(|a, b| {
                        a.pos
                            .distance_squared(host_pos)
                            .total_cmp(&b.pos.distance_squared(host_pos))
                    })
                {
                    move_host = Some((bud.pos, 0.58));
                }
            }
        }
        "lirio" => {
            // Aim at two free patches of ground on opposite sides of the
            // crossing lane; the real aim trace intersects the floor there.
            let heading = if n < 70 {
                Vec3::new(0.9, 0., -0.53)
            } else {
                Vec3::new(0.9, 0., 0.53)
            };
            aim = here + heading * 3.8;
            principal.power |= n == 78;
            if n >= 94 {
                move_host = Some((at(-1.5, -1.0), 0.68));
            }
        }
        "arqueiro" => {
            aim = here + Vec3::X * 3.9;
            if n >= 60 {
                let cross = g
                    .artifacts
                    .wires
                    .iter()
                    .find(|w| w.owner == z.id)
                    .map_or(at(0.0, -1.0), |w| {
                        (w.ends[0] + w.ends[1]) * 0.5 - Vec3::X * 1.2
                    });
                move_host = Some((cross, 0.72));
            }
        }
        "vitoria" => {
            local.fire = matches!(n, 52 | 102);
            if (26..72).contains(&n) {
                move_guest = Some((at(-1.7, -1.4), 0.46));
            }
            principal.power |= n == 125;
            principal.fire = n == 145;
        }
        "pitaya" => {
            principal.power = n == 90;
            // Fill the ghost's real history with an approach and a turn.
            if n < 72 {
                move_guest = Some((at(-0.8, -0.7), 0.63));
            } else if (96..150).contains(&n) {
                move_guest = Some((at(1.5, -2.0), 0.8));
            }
            if n >= 119 {
                aim = host_body;
            }
            principal.fire = (151..170).contains(&n);
        }
        "marujo" => {
            aim = eye + Vec3::X * 5. - Vec3::Y * 0.22;
            principal.fire = n == 112;
        }
        "ferreiro" => {
            aim = eye + Vec3::X * 8.0;
        }
        "roqueiro" | "roqueiro-solo" => {
            if s.ally {
                if let Some(foe) = g.enemies.iter().find(|e| e.hp > 0. && e.id != z.id) {
                    aim = foe.center();
                }
                if (46..96).contains(&n) {
                    move_host = Some((at(0.8, 0.0), 0.52));
                }
            }
            principal.fire = (40..112).contains(&n);
            principal.power |= n == 132;
        }
        "apicultor" => {
            if (38..112).contains(&n) {
                move_host = Some((at(0.7, -0.8), 0.48));
            }
        }
        "apicultor-solo" => {
            local.fire = matches!(n, 54 | 120);
            if (80..124).contains(&n) {
                move_guest = Some((at(-1.4, -0.6), 0.64));
            }
        }
        "cuspidor" => {
            aim = eye + Vec3::X * 5.;
            // Slide by the adversary, leave the puddle then step back into it.
            if (63..93).contains(&n) {
                move_guest = Some((at(1.75, -3.0), 0.7));
            } else if (96..131).contains(&n) {
                move_guest = Some((at(1.25, -1.4), 0.76));
            }
            if (132..138).contains(&n) {
                principal.power = n == 132;
            }
            if n >= 145 {
                aim = host_body;
            }
        }
        "maquinista" => {
            principal.fire = (1..53).contains(&n) || (85..153).contains(&n);
            principal.power = n == 61 || n == 170;
            // A defensive opponent stays alive for both pairs of hits.
            local.power = n == 1;
        }
        "cacau" => {
            local.fire = (48..79).contains(&n);
            principal.power |= n == 129;
            if n >= 145 {
                move_host = Some((at(0.7, -1.4), 0.26));
            }
        }
        "milho" | "milho-rapido" => {
            if s.name == "milho-rapido" {
                principal.power |= n == 53;
            }
            local.fire = n == 46;
        }
        "mergulhador" => {
            aim = Vec3::new(-4.55, 2.2, -1.82);
            // Turn after the real cable has pulled Otto off his opening mark.
            principal.power |= n == 37;
            if n >= 40 {
                aim = host_body;
            }
            if (97..102).contains(&n) {
                principal.fire = true;
            }
            host_aim = body;
        }
        _ => {}
    }
    let (yaw, pitch) = angles(eye, aim);
    let (ly, lp) = angles(g.eye(), host_aim);
    if let Some((to, speed)) = move_guest {
        towards(&mut principal, here, yaw, to, speed);
    }
    if let Some((to, speed)) = move_host {
        towards(&mut local, host_pos, ly, to, speed);
    }
    g.player.yaw = ly;
    g.player.pitch = lp;
    g.partner_look(yaw, pitch);
    (local, principal)
}

/// Log the real state so the editor can identify the contact and release
/// without guessing the timing from a hand-authored effects timeline.
fn log_state(g: &Game, s: Take, n: usize) {
    let z = guest(g);
    if matches!(s.hero,"maquinista"|"cacau"|"mergulhador") {
        eprintln!("{} t{n:03} pos={:?} calor={:.2} pressão={} firme={:.2}",s.hero,z.pos,z.gauge.heat,z.gauge.pressure,z.gauge.steady);
    }
    eprintln!(
        "{} f{n:03} habilidade={:.2} pose={:.2} forma={} vida={:.1}/{:.1}          coroa={} raiz={} sementes={} camadas={:?} nuvens={} flores={}          fios={} marcas={} jardins={} folhas={} fantasmas={}          forja={} ritmos={} curas={} favos={} enxames={} ondas={} lodo={}          goles={} milho={:.2} cabo={:.2}",
        s.name, z.ability, z.special, z.form, z.hp, g.player.hp,
        g.orchard.crowns.len(), g.orchard.mint.len(),
        g.orchard.embers.iter().map(|t| t.seeds.len()).sum::<usize>(),
        g.orchard.guards.iter().map(|c| c.layers).collect::<Vec<_>>(),
        g.orchard.clouds.len(), g.orchard.buds.len(), g.artifacts.wires.len(),
        g.artifacts.marks.len(), g.artifacts.gardens.len(),
        g.artifacts.shields.len(), g.artifacts.ghosts.len(), g.vanguard.rushes.len(),
        g.vanguard.rhythms.len(), g.vanguard.cures.len(), g.vanguard.hives.len(),
        g.vanguard.swarms.len(), g.vanguard.waves.len(), g.vanguard.sludges.len(),
        g.vanguard.drinks.len(), z.pop_prepare, z.tow_left,
    );
    if let Some(c) = g.orchard.crowns.iter().find(|c| c.owner == z.id) {
        eprintln!("  coroa retorno={} espinhos={}", c.returning, c.pins.len());
    }
    if let Some(t) = g.orchard.embers.iter().find(|t| t.owner == z.id) {
        eprintln!(
            "  brasa acesas={}",
            t.seeds.iter().filter(|s| s.ignite.is_some()).count()
        );
    }
    if let Some(i) = g.artifacts.gardens.iter().find(|i| i.owner == z.id) {
        eprintln!("  jardim segundo={:?}", i.second);
    }
    if let Some(r) = g.vanguard.rhythms.iter().find(|r| r.owner == z.id) {
        eprintln!("  acorde {} reforçado={}", r.beat, r.charged);
    }
}

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let out = std::env::var_os("OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| path.join("partidas"));
    let proof = std::env::var_os("STILL").is_some();
    let selected = std::env::var("TOMADAS").unwrap_or_default();
    let mut takes = Vec::new();
    if selected.trim().is_empty() {
        takes.extend(TAKES.iter().take(19).copied());
    } else {
        for key in selected.split(',').map(str::trim) {
            let take = TAKES.iter().find(|x| x.0 == key).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("Tomada desconhecida {key}"),
                )
            })?;
            takes.push(*take);
        }
    }
    std::fs::create_dir_all(&out)?;
    a.scene.resize(W, H, 2, DT, false);
    a.profile.settings.reduced = false;
    a.sound.record_frame(&mut io::sink())?;
    for (name, frames) in takes {
        let s = Take::new(name, frames);
        let mut g = setup(s)?;
        a.scene.start(&g);
        a.scene.reset_action();
        let mut track = crate::audio::Track::new();
        let mut movie = (!proof)
            .then(|| File::create(out.join(format!("{name}.rgb"))).map(BufWriter::new))
            .transpose()?;
        let mut pcm = (!proof)
            .then(|| File::create(out.join(format!("{name}.pcm"))).map(BufWriter::new))
            .transpose()?;
        let mut center = s.center;
        let mut first_cast = None;
        for n in 0..s.frames {
            g.events.clear();
            let before = guest(&g).ability;
            let form = guest(&g).form;
            let (local, principal) = controls(&mut g, s, n);
            g.step_lan(DT, &local, &principal);
            let z = guest(&g);
            if principal.power
                && first_cast.is_none()
                && (z.ability > before + 0.005 || z.form != form || z.special > 0.85)
            {
                first_cast = Some(n);
            }
            let key = matches!(
                n,
                12 | 18 | 28 | 45 | 60 | 78 | 90 | 105 | 120 | 132 | 150 | 165 | 180 | 210
            ) || principal.power
                || n + 1 == frames;
            if key {
                log_state(&g, s, n);
            }
            if let Some(audio) = &mut pcm {
                track.demonstration(&g, audio)?;
            }
            // A restrained spectator dolly. Follow the midpoint while retaining
            // the original playing field, where lasting effects and traps live.
            let middle = (z.pos + g.player.pos) * 0.5;
            let target = s.center.lerp(middle, 0.38);
            center = center.lerp(target, 0.045);
            let target = center + Vec3::Y * 0.91;
            let u = n as f32 / (s.frames - 1) as f32;
            let angle = if s.hero == "cuspidor" { 0.055 } else { 0.29 }
                + 0.13 * (u * u * (3. - 2. * u));
            let cam =
                target + Vec3::new(s.distance * angle.sin(), s.rise, s.distance * angle.cos());
            // All frames run through the renderer, also in STILL mode, so
            // trails, secondary emitters and interpolated poses keep history.
            a.scene.action_camera(&g, cam, target, 46., DT, true);
            if key {
                capture::save(gl, W, H, out.join(format!("{name}-{n:03}.png")))?;
            }
            if let Some(video) = &mut movie {
                video.write_all(&capture::rgb(gl, W, H))?;
            }
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        }
        if let Some(mut video) = movie {
            video.flush()?;
        }
        if let Some(mut audio) = pcm {
            audio.flush()?;
        }
        eprintln!("{name} {frames} frames 60fps cast={first_cast:?}");
        if first_cast.is_none() {
            return Err(io::Error::other(format!("{name}: Q não foi executado")));
        }
    }
    Ok(())
}
