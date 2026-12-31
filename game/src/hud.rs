use crate::{
    controls::Ability,
    paint::*,
    profile::Settings,
    scene::{Camera, PortraitForm, Scene},
};
use broto_sim::{ballistics, space, DefenseKind, Event, Game};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

pub(crate) fn outcome_title(end: &broto_sim::Outcome, mode: &str) -> &'static str {
    if end.draw {
        "Empate"
    } else if end.won {
        "Vitória!"
    } else if mode == "infinito" {
        "Fim da partida"
    } else {
        "Derrota"
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn countdown(p: &mut Paint, count: u8) {
    let y = 222.;
    p.disc(640., y, 40., DEEP.a(0.93));
    p.ring(640., y, 36., 3., 1., GOLD);
    p.center(&count.to_string(), 640., y - 1., 49., GOLD);
}

// The first delivery sets a mark to beat. A successful defense here
// wins the round, but the return leg can still decide the match.
fn announcement(p: &mut Paint, g: &Game, reduced: bool) {
    let (stage, title, line, accent) = if let Some(end) = &g.over {
        let color = if end.draw || g.mode == "infinito" {
            SKY
        } else if end.won {
            GOLD
        } else {
            RED
        };
        let score = match g.mode.as_str() {
            "equipes" | "dominio" => format!(
                "Seu time   {}     ×     {}   Rivais",
                g.mission.friendly, g.mission.hostile
            ),
            _ => end.reason.clone(),
        };
        let label = if g.mode == "escolta" {
            "Resultado final"
        } else {
            &g.rules.short
        };
        (label, outcome_title(end, &g.mode), score, color)
    } else {
        let c = &g.mission.cart;
        let mark = c.result();
        let value = mark.label();
        let line = match (c.attacking, mark.complete) {
            (true, true) => format!("Vocês entregaram a carga em {value}"),
            (true, false) => format!("Sua equipe avançou {value}"),
            (false, true) => format!("Os rivais entregaram a carga em {value}"),
            (false, false) => format!("Vocês seguraram os rivais em {value}"),
        };
        let next = if c.attacking {
            "Agora você defende"
        } else {
            "Agora você ataca"
        };
        let (title, color) = if c.attacking == mark.complete {
            ("Vitória!", GOLD)
        } else {
            ("Derrota", RED)
        };
        (
            "Rodada 1 de 2",
            title,
            format!("{line}    ·    {next}"),
            color,
        )
    };
    let t = broto_sim::RESULT_TIME - g.result_left;
    let rise = if reduced {
        0.
    } else {
        (1. - t / 0.28).max(0.).powi(3)
    };
    // Dim the whole viewport, including the side areas on ultrawide monitors.
    let dim = if reduced {
        1.
    } else {
        (t / 0.32).clamp(0., 1.)
    };
    p.block(p.frame, rgb(0x070f14).a(0.18 * dim));
    let y = 163. - 28. * rise;
    let size = 74.;
    let w = (p.width(title, size, true) + 186.).max(466.);
    let ribbon = around(640., y, w, 102.);
    p.alpha = 1. - 0.76 * rise;
    p.gradient(
        r(p.frame.x, p.frame.y, p.frame.w, y + 142. - p.frame.y),
        DEEP.a(0.55),
        DEEP.a(0.),
        true,
    );
    let label = p.language.text(stage).to_uppercase();
    let label_w = p.width(&label, 19., true) + 72.;
    p.slant(around(640., y - 65., label_w, 41.), 5., DEEP.a(0.94));
    p.icon(
        &g.rules.icon,
        640. - label_w * 0.5 + 23.,
        y - 66.,
        21.,
        accent,
    );
    p.center(&label, 655., y - 66., 19., CREAM);
    p.sprite("ribbon", ribbon.offset(0., 6.), DEEP.a(0.93));
    p.sprite("ribbon", ribbon, accent);
    for sign in [-1., 1.] {
        let x = 640. + sign * (w / 2. - 66.);
        p.icon(
            if title == "Vitória!" { "star" } else { "duel" },
            x,
            y,
            30.,
            INK,
        );
    }
    p.center(title, 640., y - 4., size, INK);
    let detail_size = 22. * (1050. / p.width(&line, 22., false)).min(1.);
    let detail_w = p.width(&line, detail_size, false) + 52.;
    p.slant(around(640., y + 84., detail_w, 44.), 6., DEEP.a(0.91));
    p.mid(&line, 640., y + 83., detail_size, CREAM);
    p.alpha = 1.;
}

// Damage is attached to the impact in world space. Only reserve space for
// captions that made it through the same visibility test as the character.
fn show_health(z: &broto_sim::Enemy, training: bool) -> bool {
    z.ally
        || training
        || z.show_hp > 0.
        || if z.d.boss {
            z.wind > 0.
        } else {
            z.hp <= z.hp_max * 0.30
        }
}

fn number_height(impact: Vec2, age: f32, id: u64, labels: &[(u64, Rect)]) -> f32 {
    let mut y = impact.y - 28.;
    for &(owner, area) in labels {
        if impact.x >= area.x - 18.
            && impact.x <= area.end() + 18.
            && (id == owner || (y > area.y - 20. && y < area.bottom() + 20.))
        {
            y = y.min(area.y - 20.);
        }
    }
    y - age * 76.
}

#[test]
fn rival_health_follows_damage_or_low_health() {
    let mut game = Game::new(
        broto_sim::Config {
            mode: "equipes".into(),
            ..Default::default()
        },
        29,
    );
    let z = &mut game.enemies[0];
    z.hp_max = 100.;
    z.hp = 31.;
    z.wind = 0.4;
    assert!(!show_health(z, false));
    assert!(show_health(z, true));
    z.show_hp = 0.1;
    assert!(show_health(z, false));
    z.show_hp = 0.;
    assert!(!show_health(z, false));
    z.hp = 30.;
    assert!(show_health(z, false));
    let a = &mut game.allies[0];
    a.hp = a.hp_max;
    assert!(show_health(a, false));

    let tag = around(620., 316., 92., 32.);
    let q = Vec2::new(644., 337.);
    let y = number_height(q, 0., 8, &[(8, tag)]);
    assert!(y + 16. < tag.y);
    assert!(number_height(q, 0.15, 8, &[(8, tag)]) < y);
    assert_eq!(number_height(q, 0., 8, &[]), 309.);
}

struct Damage {
    id: u64,
    pos: Vec3,
    time: f32,
    value: f32,
    critical: bool,
    help: Option<Color>,
}
#[derive(Default)]
pub struct Hud {
    damage: Vec<Damage>,
    message: String,
    expires: f32,
    line: String,
    tip: String,
    tip_until: f32,
    seed_until: f32,
    alarm_until: f32,
    hurt_dir: Option<Vec3>,
    bite: Option<(Vec3, f32)>,
    shot: f32,
    cast: f32,
    kill: f32,
    streak: u32,
}
pub fn clock(s: f32) -> String {
    let n = s.max(0.).ceil() as u32;
    format!("{}:{:02}", n / 60, n % 60)
}

fn respawn_seconds(ally: &broto_sim::Enemy) -> Option<u32> {
    let remaining = ally.respawn_wait - ally.death;
    (ally.hp <= 0. && remaining > 0.).then(|| remaining.ceil() as u32)
}

#[cfg(test)]
#[test]
fn ally_respawn_countdown() {
    let mut ally = broto_sim::Enemy::default();
    ally.respawn_wait = 6.;
    assert_eq!(respawn_seconds(&ally), Some(6));
    ally.death = 1.5;
    assert_eq!(respawn_seconds(&ally), Some(5));
    ally.death = 5.99;
    assert_eq!(respawn_seconds(&ally), Some(1));
    ally.death = 6.;
    assert_eq!(respawn_seconds(&ally), None);
    ally.death = 6.1;
    assert_eq!(respawn_seconds(&ally), None);
    ally.death = 0.;
    ally.hp = 100.;
    assert_eq!(respawn_seconds(&ally), None);
}

fn bar(p: &mut Paint, d: Rect, f: f32, c: Color) {
    p.slant(d.grow(2.), 1.7, DEEP.a(0.9));
    p.slant(d, 1.7, PALE.a(0.25));
    let w = d.w * f.clamp(0., 1.);
    if w > 1. {
        p.slant(r(d.x, d.y, w, d.h), 1.7, c);
    }
}

// A fixed radius keeps the count still as recoil opens the crosshair.
// Drain towards the number. Small magazines have one notch per shot.
fn magazine(p: &mut Paint, center: Vec2, rounds: u32, capacity: u32) {
    let color = if rounds * 5 <= capacity {
        RED
    } else if rounds * 3 <= capacity {
        GOLD
    } else {
        CREAM
    };
    let start = 0.62;
    let sweep = -1.46;
    p.arc(center, 49., 6., start + 0.034, sweep - 0.068, DEEP.a(0.84));
    p.arc(center, 47.45, 2.9, start, sweep, PALE.a(0.22));
    if capacity <= 12 {
        let step = sweep / capacity as f32;
        for i in 0..rounds {
            p.arc(
                center,
                47.5,
                3.,
                start + i as f32 * step - 0.012,
                step + 0.024,
                color,
            );
        }
    } else {
        p.arc(
            center,
            47.5,
            3.,
            start,
            sweep * rounds as f32 / capacity as f32,
            color,
        );
    }
    let text = rounds.to_string();
    let pos = center + Vec2::new(34., 38.);
    for (x, y) in [(-1., -1.), (1., -1.), (-1., 1.5), (1., 1.5)] {
        p.center(&text, pos.x + x, pos.y + y, 18., DEEP.a(0.92));
    }
    p.center(&text, pos.x, pos.y, 18., color);
}

// The string, unlike the ammunition gauge, moves as the arrow is drawn.
fn bow_tension(p: &mut Paint, center: Vec2, draw: f32) {
    let bow = center - Vec2::X * 53.;
    let nock = bow - Vec2::X * (1. + 13. * draw);
    let arrow = bow + Vec2::X * 18.;
    let tint = if draw > 0.85 { GOLD } else { LIME };
    for (stroke, ink) in [(4., DEEP.a(0.91)), (1.9, tint)] {
        p.arc(
            bow - Vec2::X * 6.,
            16. + stroke * 0.5,
            stroke,
            -1.18,
            2.36,
            ink,
        );
        for y in [-1., 1.] {
            p.line(nock, bow + Vec2::Y * (14.5 * y), stroke, ink);
            p.line(arrow, arrow + Vec2::new(-5., 4. * y), stroke, ink);
        }
        p.line(nock, arrow, stroke, ink);
    }
}

/// Negative effects live with the health readout, clear of sights, reload
/// and the ability preview. Multiple causes share space without rotation.
fn adverse_effects(p: &mut Paint, g: &Game, left: f32, bottom: f32) {
    let a = &g.player;
    if a.hp <= 0. || a.down > 0. || g.over.is_some() {
        return;
    }
    let c = a.conditions;
    let now = g.time;
    let pollen = (c.pollen_until - now).min(a.slow);
    let ice = (c.ice_until - now).min(a.slow);
    let peel = (c.peel_until - now).min(a.slow).max(c.slip_until - now);
    let mut y = bottom
        - 119.
        - (if a.shield > 0.5 { 22. } else { 0. })
        - (if g.armored() { 30. } else { 0. });
    let mut badge = |icon: &str, label: &str, seconds: f32, tone: Color| {
        if seconds <= 0. {
            return;
        }
        let w = (p.width(label, 17., true) + 110.).max(192.);
        p.slant(r(left + 5., y - 15., w, 30.), 3., DEEP.a(0.9));
        p.slant(r(left + 5., y - 15., 4., 30.), 3., tone);
        if icon == "sleep" {
            p.title("Z", left + 17., y + 2., 16., tone);
            p.title("z", left + 28., y - 6., 13., tone);
        } else {
            p.icon(icon, left + 25., y, 19., tone);
        }
        p.title(label, left + 43., y, 17., CREAM);
        let time = format!("{:.1} s", (seconds * 10.).ceil() / 10.).replace('.', ",");
        p.right(&time, left + w - 6., y, 16., tone);
        y -= 35.;
    };
    badge("target", "Marcado  +22% de dano", a.marked, RED);
    badge("sleep", "Sonolência", pollen, rgb(0xe3b4ff));
    if c.slip_until > now {
        badge("dash", "Escorregando", c.slip_until - now, GOLD);
    } else {
        badge("dash", "Lentidão das cascas", peel, GOLD);
    }
    badge("snow", "Gelado", ice, SKY);
    badge("fire", "Em chamas", c.burn_until - now, rgb(0xff9a5c));
    let acid = c.acid_until.max(c.crown_acid_until);
    badge("flask", "Corrosão", acid - now, LIME);
    if pollen <= 0. && ice <= 0. && peel <= 0. && acid <= now {
        badge("clock", "Lentidão", a.slow, GOLD);
    }
    badge(
        "wind",
        if a.impulse.pulling() {
            "Puxado"
        } else {
            "Empurrado"
        },
        a.impulse.remaining(),
        GOLD,
    );
}

fn caption(p: &mut Paint, text: &str, x: f32, y: f32, size: f32, c: Color) {
    p.center(text, x + 1., y + 2., size, DEEP.a(0.92 * c.0[3]));
    p.center(text, x, y, size, c);
}

// Keep labels readable on both sky and shadow without obscuring the scene.
fn outlined(color: Color, mut draw: impl FnMut(f32, f32, Color)) {
    for (x, y) in [(-1.2, 0.), (1.2, 0.), (0., -1.), (0., 1.6)] {
        draw(x, y, DEEP.a(0.92));
    }
    draw(0., 0., color);
}

fn scaled(x: f32) -> String {
    if x > 1. {
        format!("{}", x.ceil() as i32)
    } else {
        format!("{:0.1}", x.max(0.))
    }
}

fn chevrons(p: &mut Paint, at: Vec2, dir: Vec2, size: f32, c: Color, double: bool) {
    let side = dir.perp();
    for row in 0..if double { 2 } else { 1 } {
        let tip = at + dir * (size * row as f32);
        for sign in [-1., 1.] {
            let from = tip + (side * sign - dir * 0.72) * size;
            p.line(from, tip, if size >= 9. { 7. } else { 4.5 }, INK);
            p.line(from, tip, if size >= 9. { 4. } else { 2.5 }, c);
        }
    }
}

impl Hud {
    fn under_attack(&self, g: &Game) -> bool {
        g.mode == "defesa" && g.mission.prep <= 0. && g.time < self.alarm_until
    }
    pub fn update(&mut self, g: &Game, events: &[Event]) {
        self.damage.retain(|d| g.time - d.time < 0.73);
        for e in events {
            match e.kind.as_str() {
                "shot" => {
                    self.shot = g.time;
                    self.bite = None;
                }
                "bite" if e.actor == Some(0) => self.bite = Some((e.b, g.time)),
                "cast" => self.cast = g.time,
                "seed" => self.seed_until = g.time + 3.,
                "planted" => self.seed_until = 0.,
                "sound" if e.name == "core" && g.mode == "defesa" => {
                    self.alarm_until = g.time + 1.8
                }
                "notice" => {
                    self.message = e.title.clone();
                    self.line = e.line.clone();
                    self.expires = g.time + e.duration;
                }
                // The cable already has a timed status or a release hint.
                // A second banner here covers Otto in the shoulder view.
                "tip" if g.hero.id == "mergulhador" && e.text == g.hero.skill => {}
                "tip" => {
                    self.tip = e.text.clone();
                    self.tip_until = g.time + 1.55;
                }
                "heal" => {
                    self.tip = format!("+{} de vida", e.value as u32);
                    self.tip_until = g.time + 1.2;
                }
                "kill" => {
                    self.kill = g.time;
                    self.streak = e.streak;
                }
                "hurt" => self.hurt_dir = Some(e.pos),
                "damage" | "aid" => {
                    if let Some(d) = self.damage.iter_mut().rev().find(|d| {
                        d.id == e.id
                            && d.help.is_some() == (e.kind == "aid")
                            && g.time - d.time < 0.107
                    }) {
                        d.value += e.value;
                        d.critical |= e.head;
                        d.pos = e.pos;
                    } else {
                        self.damage.push(Damage {
                            id: e.id,
                            pos: e.pos,
                            time: g.time,
                            value: e.value,
                            critical: e.head,
                            help: (e.kind == "aid").then(|| hex(&e.color)),
                        });
                    }
                }
                _ => {}
            }
        }
    }
    pub fn draw(&self, p: &mut Paint, g: &Game, scene: &Scene, s: &Settings, map: bool) {
        if g.result_left > 0. {
            announcement(p, g, s.reduced);
            if g.player.hp > 0. && g.player.down <= 0. && g.player.reload <= 0. && !g.buried() {
                p.disc(640., 360., 3., DEEP.a(0.74));
                p.disc(640., 360., 1.8, CREAM.a(0.86));
            }
            return;
        }
        if map {
            self.radar(p, g, Vec2::new(640., 360.), true);
            return;
        }
        let v = p.frame;
        let t = g.time;
        let pl = &g.player;
        let pov = scene.camera;
        let boss = g.alive().find(|e| e.d.boss);
        let scope = pl.down <= 0.
            && matches!(g.hero.id.as_str(), "bambu" | "mergulhador" | "arqueiro")
            && pl.aim > 0.77
            && pl.reload <= 0.
            && !scene.in_ability_view();
        if scope {
            let rad = v.h * 0.46;
            for i in 0..88 {
                let a = TAU * i as f32 / 88.;
                let b = TAU * (i + 1) as f32 / 88.;
                let w =
                    |a: f32, f: f32| (Vec2::new(640., 360.) + Vec2::from_angle(a) * f).to_array();
                p.poly(
                    [w(a, rad), w(a, 4000.), w(b, 4000.), w(b, rad)],
                    DEEP.a(0.91),
                );
            }
            p.ring(640., 360., rad, 4., 1., GOLD.a(0.8));
            for i in 0..4 {
                let d = Vec2::from_angle(i as f32 * PI * 0.5);
                let center = Vec2::new(640., 360.);
                p.line(center + d * 19., center + d * rad, 1.5, DEEP);
                for n in 1..=4 {
                    let a = center + d * (n as f32 * 38.);
                    p.line(a - d.perp() * 5., a + d.perp() * 5., 2., DEEP);
                }
            }
        }
        let m = &g.mission;
        let left = v.x + 31.;
        let top = v.y + 27.;
        let right = v.end() - 31.;
        let bottom = v.bottom() - 25.;
        let mut allies_top = top;
        let alarm = self.under_attack(g);
        // Team modes already announce the goal once and keep a central scoreboard.
        let (width, panel_h) = if g.teams {
            (0., 0.)
        } else {
            let status = g.status();
            let label = if alarm {
                "Broto sob ataque!".into()
            } else {
                g.goal()
            };
            let width = 306f32
                .max(p.width(&status, 16., false) + 38.)
                .max(p.width(&label, 23., true) + 39.);
            let d = r(left, top, width, if g.mode == "defesa" { 88. } else { 70. });
            let accent = if alarm { RED } else { GOLD };
            p.slant(d, 5., DEEP.a(0.85));
            p.slant(r(d.x, d.y, 5., d.h), 5., accent);
            p.fit_title(
                &label,
                left + 21.,
                top + 21.,
                23.,
                width - 39.,
                if alarm { RED } else { CREAM },
            );
            p.body(
                &status,
                left + 20.,
                top + 50.,
                16. * ((width - 38.) / p.width(&status, 16., false)).min(1.),
                PALE,
            );
            if g.mode == "defesa" {
                p.right(
                    &format!("{}%", (g.core.hp / g.core.hp_max * 100.).ceil() as i32),
                    left + width - 19.,
                    top + 21.,
                    18.,
                    if alarm { RED } else { LIME },
                );
                bar(
                    p,
                    r(left + 19., top + 69., width - 43., 8.),
                    g.core.hp / g.core.hp_max,
                    if alarm { RED } else { LIME },
                );
            }
            (width, d.h)
        };
        if g.mode == "escolta" {
            self.escort_panel(p, g, top);
        } else if m.remaining > 0. || g.teams {
            let d = around(640., top + 23., if g.teams { 280. } else { 145. }, 47.);
            p.slant(d, 5., DEEP.a(0.9));
            let timer = clock(m.remaining);
            p.center(
                if m.overtime {
                    "Prorrogação"
                } else if g.mode == "dominio" {
                    "150"
                } else {
                    &timer
                },
                640.,
                d.cy(),
                if m.overtime { 17. } else { 25. },
                if m.remaining < 20. && m.remaining > 0. {
                    RED
                } else {
                    CREAM
                },
            );
            if g.teams {
                p.center(&m.friendly.to_string(), 542., d.cy(), 30., SKY);
                p.center(&m.hostile.to_string(), 739., d.cy(), 30., RED);
            }
        }
        if pl.down > 0. {
            p.gradient(
                r(v.x, v.bottom() - 195., v.w, 195.),
                DEEP.a(0.),
                DEEP.a(0.68),
                true,
            );
            let y = v.bottom() - 65.;
            let label = format!("Você renasce em {} s", pl.down.ceil() as u32);
            let watching = scene
                .watching(g)
                .map(|z| format!("Observando {}", z.d.name));
            let name_width = watching
                .as_ref()
                .map_or(0., |name| p.width(name, 18., true));
            let width = p.width(&label, 26., true).max(name_width) + 50.;
            let h = if watching.is_some() { 80. } else { 52. };
            p.slant(around(640., y + 26. - h * 0.5, width, h), 5., DEEP.a(0.91));
            if let Some(name) = watching {
                p.center(&name, 640., y - 34., 18., SKY);
            }
            p.center(&label, 640., y - 1., 26., GOLD);
            if g.teams {
                self.ally_respawns(p, g, left, top);
            }
            return;
        }
        if let Some(b) = boss {
            let y = top + 21.;
            p.slant(around(640., y + 7., 397., 57.), 4., DEEP.a(0.9));
            p.fit_title(&b.d.name, 460., y - 3., 22., 154., CREAM);
            let phase = format!("{} / 3   ·   {}", b.form + 1, b.stage_name());
            let size = (192. * 18. / p.width(&phase, 18., true)).min(18.);
            p.right(&phase, 820., y - 3., size, GOLD);
            bar(p, around(640., y + 17., 361., 10.), b.hp / b.hp_max, RED);
            for x in [580., 700.] {
                p.slant(around(x, y + 17., 3., 12.), 1.5, DEEP);
            }
            if b.wind > 0. && g.in_close_strike(b) {
                if let Some((_, _, color)) = b.strike_zone() {
                    let cue = match b.kind.as_str() {
                        "sucata" => "Pule a onda",
                        "faroleiro" => "Desvie de lado",
                        "matriarca" => "Saia dos cristais",
                        _ => "Saia do alcance",
                    };
                    let tint = hex(color);
                    let step = b.combo_attack_step();
                    let width = if step > 0 { 262. } else { 218. };
                    p.slant(around(640., y + 53., width, 36.), 3., DEEP.a(0.89));
                    p.center(cue, if step > 0 { 617. } else { 640. }, y + 50., 21., tint);
                    if step > 0 {
                        p.center(
                            if step == 1 { "1/2" } else { "2/2" },
                            741.,
                            y + 50.,
                            19.,
                            CREAM,
                        );
                    }
                    bar(
                        p,
                        around(640., y + 66., width - 14., 4.),
                        1. - b.wind / b.melee_windup(),
                        tint,
                    );
                }
            } else if b.combo_recovery() > 0. && b.attack < 0.55 && b.frozen <= 0. {
                let a = (b.combo_recovery() / 0.24).min(1.);
                p.slant(around(640., y + 51., 222., 31.), 3., DEEP.a(0.84 * a));
                p.center("Contra-ataque!", 640., y + 51., 20., LIME.a(a));
            }
        }
        let pot = if g.mode == "defesa" && !scope && !g.buried() {
            g.nearby_pot()
        } else {
            None
        };
        let repair = if g.mode == "defesa" && !scope && !g.buried() {
            g.repairable_pot()
        } else {
            None
        };
        let blocked_pot = pot
            .filter(|d| d.time <= 0.)
            .and_then(|d| g.pot_obstruction(d));
        let seed_panel = !scope
            && !g.buried()
            && (repair.is_some()
                || ((pot.is_some() || t < self.seed_until)
                    && g.defenses.iter().any(|obj| obj.kind == DefenseKind::Pot)));
        if m.prep > 0. && !scope {
            let timer = format!("Onda {} em {} s", m.wave, m.prep.ceil() as u32);
            let w = p.width(&timer, 24., true) + 54.;
            let urgent = m.prep <= 3.;
            p.slant(
                around(640., top + 22., w, 44.),
                4.,
                if urgent { GOLD } else { DEEP.a(0.89) },
            );
            p.center(
                &timer,
                640.,
                top + 22.,
                24.,
                if urgent { DEEP } else { GOLD },
            );
            let hint = if m.wave == 1 && g.announced_secondary_entrance().is_some() {
                "Dividam a defesa entre as duas entradas em laranja."
            } else if m.wave == 1 {
                if s.radar {
                    "Vasos em amarelo. A horda vem pela seta laranja."
                } else {
                    "A seta laranja indica por onde vem a horda."
                }
            } else {
                g.garden_hint()
            };
            caption(p, hint, 640., top + 64., 17., CREAM);
        }
        if s.radar && !scope {
            self.radar(p, g, Vec2::new(right - 77., top + 72.), false);
        }
        if !scope {
            let y = top + if s.radar { 169. } else { 15. };
            let text = if g.mode == "treino" {
                format!("{}  alvo   ·   {}  movimento", s.key(8), s.key(9))
            } else {
                format!("{} pts", g.score)
            };
            let w = p.width(&text, 18., true) + 28.;
            p.slant(r(right - w, y - 15., w, 30.), 2., DEEP.a(0.7));
            p.right(&text, right - 14., y, 18., CREAM);
            let mut y = if g.teams { top } else { top + panel_h + 7. };
            if g.mode == "defesa" {
                let just_earned = self.kill > 0. && t - self.kill < 1.3;
                p.slant(r(left, y, width, 33.), 3., DEEP.a(0.88));
                p.icon("sprout", left + 21., y + 16., 20., GOLD);
                let balance = format!("{} pts de plantio", m.funds);
                p.title(&balance, left + 39., y + 16., 17., GOLD);
                let reward = if just_earned {
                    format!("+{} pts", broto_sim::PLANT_REWARD)
                } else {
                    format!("+{} por zumbi", broto_sim::PLANT_REWARD)
                };
                p.right(
                    &reward,
                    left + width - 14.,
                    y + 16.,
                    if just_earned { 18. } else { 15. },
                    if just_earned { LIME } else { PALE },
                );
                y += 37.;
            }
            if seed_panel {
                let seed = repair.map_or_else(|| g.garden_seed(), |d| d.kind);
                let (sprite, desc) = match seed {
                    DefenseKind::Bloom => ("vaso-bromelia", "Atira nos inimigos"),
                    DefenseKind::Dew => ("vaso-orvalho", "Cura você e o broto"),
                    DefenseKind::Pepper => ("vaso-pimenta", "Queima grupos de perto"),
                    DefenseKind::Bamboo => ("vaso-bambu", "Tiro forte de longe"),
                    DefenseKind::Mint => ("vaso-hortela", "Cura outros vasos"),
                    _ => ("vaso-espinheira", "Fere e desacelera"),
                };
                let price = repair.map_or_else(|| seed.cost(), |d| g.repair_cost(d));
                let ink = if m.funds >= price { LIME } else { RED };
                let cost = format!("{price} pts");
                let title_x = left + 95.;
                p.slant(r(left, y, width, 113.), 4., DEEP.a(0.87));
                p.disc(left + 48., y + 41., 35., LIME.a(0.12));
                p.sprite(sprite, around(left + 48., y + 40., 78., 78.), WHITE);
                p.fit_title(seed.label(), title_x, y + 18., 21., width - 109., CREAM);
                if let Some(d) = repair {
                    p.body(
                        &format!("Vida   {} / {}", d.hp.ceil() as u32, d.max_hp as u32),
                        title_x,
                        y + 41.,
                        16.,
                        PALE,
                    );
                } else {
                    p.body(desc, title_x, y + 41., 16., PALE);
                }
                p.title(&cost, title_x, y + 63., 18., ink);
                let txt = if let Some(d) = repair {
                    if let Some(reason) = g.pot_obstruction(d) {
                        reason.into()
                    } else if price > m.funds {
                        format!("Faltam {} pts para reparar", price - m.funds)
                    } else {
                        format!("{}   Recuperar toda a vida", s.key(9))
                    }
                } else if blocked_pot.is_none()
                    && pot.is_some_and(|d| d.time <= 0.)
                    && m.funds >= seed.cost()
                {
                    format!("{}   Trocar semente       {}   Plantar", s.key(8), s.key(9))
                } else {
                    format!("{}   Trocar semente", s.key(8))
                };
                p.block(r(left + 14., y + 80., width - 28., 1.), PALE.a(0.23));
                p.fit_title(&txt, left + 16., y + 96., 17., width - 32., GOLD);
            } else if let Some(room) = g.world.rooms.iter().find(|room| {
                (pl.pos.x - room.x).abs() <= room.w * 0.5
                    && (pl.pos.z - room.z).abs() <= room.d * 0.5
            }) {
                let y = y + 15.;
                outlined(GOLD, |dx, dy, ink| {
                    p.icon("map", left + 17. + dx, y + dy, 18., ink)
                });
                outlined(WHITE, |dx, dy, ink| {
                    p.title(&room.name, left + 32. + dx, y + dy, 17., ink)
                });
                allies_top += 37.;
            }
        }
        let marker = |p: &mut Paint, pos: Vec3, txt: &str, c: Color, fraction: f32| {
            let (xy, w) = pov.project(pos);
            let mut a = p.point(xy);
            let clamp = r(v.x + 48., top + 125., v.w - 96., v.h - 285.);
            let behind = w < 0.02;
            if behind {
                let delta = pos - g.eye();
                let side = delta.x * pl.yaw.cos() + delta.z * pl.yaw.sin();
                a.x = if side < 0. { clamp.x } else { clamp.end() };
                a.y = 487.;
            }
            let x = a.x.clamp(clamp.x, clamp.end());
            let safe_top = if x < left + width + 32. && g.mode == "defesa" {
                top + if seed_panel { 310. } else { 169. }
            } else if g.teams && t == 0. && (x - 640.).abs() < 200. {
                // Keep objective markers clear of the LAN countdown.
                286.
            } else if x > right - 190. && s.radar {
                top + 218.
            } else {
                clamp.y
            };
            let y = a.y.clamp(safe_top, clamp.bottom());
            if (x - 640.).abs() < 43. && (y - 360.).abs() < 45. {
                a.y = 302.
            } else {
                a.y = y
            }
            let y = a.y;
            if behind || a.x < clamp.x || a.x > clamp.end() {
                let dir = Vec2::X * (x - 640.).signum();
                chevrons(p, Vec2::new(x, y) + dir * 34., dir, 9., c, false);
            }
            p.disc(x, y, 18., DEEP.a(0.9));
            p.ring(x, y, 17., 2.5, 1., c.a(0.46));
            if fraction > 0. {
                p.ring(x, y, 18., 3., fraction, c)
            }
            if txt.len() == 1 {
                p.center(txt, x, y, 19., CREAM);
            } else {
                p.icon(txt, x, y, 22., c);
            }
            caption(
                p,
                &format!("{} m", space::dist(pl.pos, pos).round() as u32),
                x,
                y + 28.,
                15.,
                WHITE,
            );
        };
        if !scope {
            for alarm in g.artifacts.marks.iter().filter(|m| m.friendly && m.life > 0.) {
                // Mark the trip point, not the moving opponent behind cover.
                marker(p, alarm.pos + Vec3::Y * 0.94, "!", GOLD, alarm.life / 2.7);
            }
            match g.mode.as_str() {
                "defesa" if space::dist(pl.pos, g.core.pos) > 8. || alarm => marker(
                    p,
                    g.core.pos + Vec3::Y * 2.3,
                    "sprout",
                    if alarm { RED } else { LIME },
                    g.core.hp / g.core.hp_max,
                ),
                "escolta" if !m.close => marker(
                    p,
                    m.cart.pos + Vec3::Y * 2.4,
                    "cart",
                    if m.blocked {
                        GOLD
                    } else if m.cart.attacking {
                        SKY
                    } else {
                        RED
                    },
                    m.cart.progress,
                ),
                "dominio" => {
                    for z in &m.zones {
                        if z.done {
                            continue;
                        }
                        let c = if z.blocked {
                            RED
                        } else if z.owner == 1 {
                            SKY
                        } else if z.owner < 0 {
                            RED
                        } else {
                            GOLD
                        };
                        marker(
                            p,
                            z.pos + Vec3::Y * 3.2,
                            &z.letter.to_string(),
                            c,
                            z.value.abs(),
                        );
                    }
                }
                _ => {}
            }
            // Only announce the next approach while preparing or between
            // squads. The cue indicates a gate, never an unseen enemy.
            if !alarm {
                let mut first: Option<Vec2> = None;
                for gate in [g.announced_entrance(), g.announced_secondary_entrance()]
                    .into_iter()
                    .flatten()
                {
                    let (uv, depth) = pov.project(gate + Vec3::Y * 3.2);
                    let screen = p.point(uv);
                    let offset = gate - g.eye();
                    let side = if offset.x * pl.yaw.cos() + offset.z * pl.yaw.sin() < 0. {
                        -1.
                    } else {
                        1.
                    };
                    let outside = depth < 0.02 || screen.x < left + 31. || screen.x > right - 31.;
                    let x = if outside {
                        if side < 0. {
                            left + 27.
                        } else {
                            right - 27.
                        }
                    } else {
                        screen.x
                    };
                    let mut y = if x < left + width + 24. && seed_panel {
                        top + 318.
                    } else if x > right - 180. && s.radar {
                        top + 235.
                    } else {
                        (screen.y - 54.).clamp(top + 165., top + 224.)
                    };
                    if let Some(pos) = first {
                        if (pos.x - x).abs() < 85. && (pos.y - y).abs() < 52. {
                            y = pos.y + 54.;
                        }
                    }
                    first = Some(Vec2::new(x, y));
                    let orange = rgb(0xff944b);
                    let dir = if outside { Vec2::X * side } else { Vec2::Y };
                    chevrons(p, Vec2::new(x, y), dir, 10., orange, true);
                    if m.prep > 0. {
                        caption(p, "Entrada", x, y - 23., 16., CREAM);
                    }
                }
            }
        }
        for object in &g.defenses {
            let (uv, d) = pov.project(object.pos + Vec3::Y * (object.bounds().h + 0.18));
            let mut a = p.point(uv);
            // Keep names below the objective and away from the sight.
            if a.x < left + width + 85. {
                let free = top
                    + if seed_panel {
                        292.
                    } else if g.mode == "defesa" {
                        174.
                    } else {
                        125.
                    };
                if a.y < free - 70. {
                    continue;
                }
                a.y = a.y.max(free);
            }
            if (a.x - 640.).abs() < 97. && (a.y - 360.).abs() < 49. {
                a.y = 307.;
            }
            if d <= 0.4
                || d > 24.
                || a.x < v.x + 38.
                || a.x > v.end() - 38.
                || a.y < top + 65.
                || a.y > bottom - 75.
                || !g.defense_clear(g.eye(), object.id)
            {
                continue;
            }
            if object.kind == DefenseKind::Pot {
                if object.time > 0. {
                    caption(
                        p,
                        &format!("{} s", object.time.ceil() as u32),
                        a.x,
                        a.y - 35.,
                        16.,
                        PALE,
                    );
                } else if pot.is_some_and(|q| q.id == object.id) {
                    let needed = g.garden_seed().cost().saturating_sub(m.funds);
                    let hint = if needed > 0 {
                        format!("Faltam {needed} pts")
                    } else if let Some(reason) = blocked_pot {
                        reason.into()
                    } else {
                        format!("{}  Plantar", s.key(9))
                    };
                    caption(
                        p,
                        &hint,
                        a.x,
                        (a.y - 47.).min(if a.x > 710. { 404. } else { 530. }),
                        18.,
                        if needed > 0 || blocked_pot.is_some() {
                            RED
                        } else {
                            GOLD
                        },
                    );
                } else if m.prep > 0. && d < 16. {
                    caption(p, "Vaso", a.x, a.y - 36., 15., GOLD);
                }
                continue;
            }
            let color = if object.friendly { SKY } else { RED };
            let w = (675. / d).clamp(42., 94.);
            bar(p, around(a.x, a.y, w, 4.), object.hp / object.max_hp, color);
            let n = g.defense_focus(object.id);
            if object.potted {
                if d < 9. || object.hit > 0. {
                    caption(
                        p,
                        &format!("{}  ·  {}", object.kind.label(), object.hp.ceil() as u32),
                        a.x,
                        a.y - 16.,
                        15.,
                        CREAM,
                    );
                }
            } else if object.friendly && n > 0 {
                caption(
                    p,
                    &format!(
                        "{} {}   ·   {} s",
                        n,
                        if n == 1 { "distraído" } else { "distraídos" },
                        scaled(object.time)
                    ),
                    a.x,
                    a.y - 16.,
                    15.,
                    WHITE,
                );
            } else if d < 13. {
                let name = object.kind.label();
                caption(
                    p,
                    &format!("{name}   {} s", scaled(object.time)),
                    a.x,
                    a.y - 16.,
                    15.,
                    color,
                );
            }
        }
        let mut labels = Vec::new();
        let training = g.mode == "treino";
        for z in g.allies.iter().chain(g.alive()) {
            if !z.valid() || (!z.ally && z.hidden()) {
                continue;
            }
            let (uv, d) = pov.project(z.pos + Vec3::Y * (z.d.height + 0.17));
            let a = p.point(uv);
            if d < 0.2
                || a.x < v.x + 38.
                || a.x > v.end() - 38.
                || a.y < top + 65.
                || a.y > bottom - 75.
            {
                continue;
            }
            // At arm's length the floating bar sits over the boss's face
            // and competes with the timed prompt under its main health bar.
            if !training
                && !g.teams
                && boss.is_some_and(|b| b.id == z.id)
                && (z.boss_melee || d < 6.)
            {
                continue;
            }
            let health = show_health(z, training);
            if !health && z.wind <= 0.05 {
                continue;
            }
            if !space::visible_segment(&g.world.obstacles, g.eye(), z.center(), 0.) {
                continue;
            }
            let c = if z.spawn_protection > 0. {
                GOLD
            } else if z.ally {
                SKY
            } else if z.frozen > 0. {
                VIOLET
            } else {
                RED
            };
            if !health {
                p.disc(a.x, a.y, 11., RED);
                p.center("!", a.x, a.y, 17., INK);
                continue;
            }
            let w = (740. / d).clamp(40., 98.);
            if training || g.teams || (!z.ally && !z.d.boss) {
                let txt = if training {
                    format!(
                        "{} m   ·   {}",
                        space::dist(pl.pos, z.pos).round() as i32,
                        z.hp.ceil() as u32
                    )
                } else {
                    z.d.name.clone()
                };
                if s.numbers && !self.damage.is_empty() {
                    let width = w.max(p.width(&txt, 15., true));
                    labels.push((z.id, around(a.x, a.y - 11., width, 32.)));
                }
                caption(
                    p,
                    &txt,
                    a.x,
                    a.y - 17.,
                    15.,
                    if z.ally { SKY } else { WHITE },
                );
            }
            bar(p, around(a.x, a.y, w, 4.), z.hp / z.hp_max, c);
            if z.wind > 0.05 {
                p.disc(a.x + w * 0.5 + 14., a.y, 11., RED);
                p.center("!", a.x + w * 0.5 + 14., a.y, 17., INK);
            }
        }
        if s.numbers {
            for hit in &self.damage {
                let (uv, d) = pov.project(hit.pos);
                if d < 0. {
                    continue;
                }
                let q = p.point(uv);
                let age = g.time - hit.time;
                let x = q.x + 24. + ((hit.time * 45.).sin() * 11.);
                let y = number_height(Vec2::new(x, q.y), age, hit.id, &labels);
                let alpha = ((0.73 - age) / 0.29).clamp(0., 1.);
                let size = if hit.critical { 26. } else { 21. } + (1. - age / 0.19).max(0.) * 7.;
                let text = format!(
                    "{}{}",
                    if hit.help.is_some() { "+" } else { "" },
                    hit.value.ceil() as i32
                );
                p.center(&text, x + 1., y + 2., size, DEEP.a(alpha));
                p.center(
                    &text,
                    x,
                    y,
                    size,
                    hit.help
                        .unwrap_or(if hit.critical { GOLD } else { WHITE })
                        .a(alpha),
                );
            }
        }
        if pl.down <= 0. && !scene.in_tunnel_view() && !g.buried() {
            if !scene.in_ability_view() {
                self.weapon_fx(p, g, s, scene, scope);
            }
            if pl.reload <= 0. {
                if g.hero.id == "dioneia" {
                    self.bite_reticle(p, g, s.reduced, pov);
                } else {
                    let center = p.point(scene.reticle);
                    self.aim(p, g, s, scope, center);
                }
            }
        }
        let notice = m.prep <= 0. && self.expires > t && !self.message.is_empty();
        if notice {
            let y = if boss.is_some() { 151. } else { 120. };
            let fade = ((self.expires - t) / 0.25).min(1.);
            p.sprite("ribbon", around(640., y, 374., 51.), DEEP.a(0.87 * fade));
            p.center(&self.message, 640., y, 26., GOLD.a(fade));
            if !self.line.is_empty() {
                caption(p, &self.line, 640., y + 40., 20., WHITE.a(fade))
            }
        }
        if self.tip_until > t {
            let w = p.width(&self.tip, 20., true) + 44.;
            p.slant(around(640., 531., w, 34.), 3., DEEP.a(0.8));
            p.center(&self.tip, 640., 531., 20., LIME);
        }
        if !notice && m.cart.countdown <= 0. && pl.down <= 0. {
            if g.sheltered(pl.pos, true) {
                let hint = if pl.spin > 0.1 {
                    "Saia da base para disparar"
                } else {
                    "Base protegida"
                };
                caption(p, hint, 640., v.y + 110., 18., SKY);
            } else if pl.spawn_protection > 0.05 {
                caption(p, "Proteção ao renascer", 640., v.y + 110., 18., GOLD);
            }
        }
        if self.kill > 0. && t - self.kill < 1.1 && self.streak > 1 {
            // Group streaks with the score, away from damage and the reticle.
            let label = format!("{} em sequência", self.streak);
            let w = p.width(&label, 18., true) + 28.;
            let y = top + if s.radar && !scope { 205. } else { 51. };
            p.slant(r(right - w, y - 15., w, 30.), 2., DEEP.a(0.78));
            p.right(&label, right - 14., y, 18., GOLD);
        }
        if let Some(pos) = self.hurt_dir.filter(|_| pl.hurt > 0.01) {
            let delta = pos - pl.pos;
            let a = delta.x.atan2(-delta.z) - pl.yaw;
            let center = Vec2::new(640., 360.);
            for i in -8..8 {
                let f = |k: i32| center + Vec2::from_angle(a - PI * 0.5 + k as f32 * 0.05) * 94.;
                p.line(
                    f(i),
                    f(i + 1),
                    7. - (i as f32).abs() * 0.34,
                    RED.a(pl.hurt * 3.),
                );
            }
        }
        self.vitals(p, g, s, left, right, bottom);
        adverse_effects(p, g, left, bottom);
        if g.teams && g.over.is_none() {
            self.ally_respawns(p, g, left, allies_top);
        }
    }
    fn ally_respawns(&self, p: &mut Paint, g: &Game, left: f32, top: f32) {
        for (i, (ally, seconds)) in g
            .allies
            .iter()
            .filter_map(|ally| respawn_seconds(ally).map(|seconds| (ally, seconds)))
            .enumerate()
        {
            let x = left + 30. + i as f32 * 68.;
            let y = top + 30.;
            p.disc(x, y + 2., 30., DEEP.a(0.85));
            p.disc(x, y, 30., rgb(0x333738));
            p.gray_portrait(ally.skin.portrait(&ally.kind), x, y, 28.);
            p.ring(x, y, 30., 1.8, 1., rgb(0xb8c4c3));
            caption(p, &seconds.to_string(), x, y + 15., 21., WHITE);
        }
    }
    fn escort_panel(&self, p: &mut Paint, g: &Game, top: f32) {
        let m = &g.mission;
        let c = &m.cart;
        let color = if c.attacking { SKY } else { RED };
        let side = if c.attacking { "Ataque" } else { "Defesa" };
        let lap = if c.first.is_some() { 2 } else { 1 };
        let y = top + 19.;
        let label = format!("{lap}/2  {side}");
        outlined(color, |dx, dy, ink| {
            p.icon("cart", 475. + dx, y + dy, 21., ink)
        });
        outlined(CREAM, |dx, dy, ink| {
            p.title(&label, 493. + dx, y + dy, 18., ink)
        });
        let time = if m.overtime {
            "Tempo extra".to_owned()
        } else {
            clock(m.remaining)
        };
        let size = if m.overtime { 16. } else { 23. };
        let tint = if m.overtime || m.remaining <= 15. {
            GOLD
        } else {
            WHITE
        };
        outlined(tint, |dx, dy, ink| {
            p.center(&time, 640. + dx, y + dy, size, ink)
        });
        let status = if c.contested() {
            "Em disputa".into()
        } else if c.moving() {
            let percent = format!("{}%", (100. * c.progress) as u32);
            outlined(color, |dx, dy, ink| {
                p.right(&percent, 743. + dx, y + dy, 18., ink)
            });
            outlined(color, |dx, dy, ink| {
                p.icon("person", 762. + dx, y + dy, 17., ink)
            });
            format!("{}/{}", c.pushers(), broto_sim::Cart::PUSH_LIMIT)
        } else if c.defenders > 0 {
            "Bloqueado".into()
        } else {
            format!("{}%", (100. * c.progress) as u32)
        };
        outlined(if c.contested() { GOLD } else { color }, |dx, dy, ink| {
            p.right(&status, 810. + dx, y + dy, 18., ink)
        });
        let (x, y, w) = (468., top + 42., 342.);
        bar(p, r(x, y - 3., w, 6.), c.progress, color);
        for z in &m.zones {
            let cx = x + z.progress * w;
            p.disc(cx, y, 6., DEEP);
            p.disc(cx, y, 4., if z.done { color } else { CREAM });
        }
        if let Some(previous) = c.first.filter(|d| !d.complete) {
            let cx = x + (previous.meters / c.total) * w;
            p.block(r(cx - 3., y - 9., 6., 18.), INK);
            p.block(r(cx - 1.5, y - 8., 3., 16.), GOLD);
        }
        if c.countdown > 0. {
            let count = c.countdown.ceil() as u32;
            let action = if c.attacking { "ataca" } else { "defende" };
            let title = if lap == 1 {
                format!("Você {action} em {count} s")
            } else {
                format!("Troca de lados   ·   Você {action} em {count} s")
            };
            let hint = if let Some(old) = c.first {
                let mark = old.label();
                match (c.attacking, old.complete) {
                    (true, true) => format!("Entregue em menos de {mark}."),
                    (false, true) => format!("Segure a carga por {mark}."),
                    (true, false) => format!("Supere os {mark} dos rivais."),
                    (false, false) => format!("Defenda sua marca de {mark}."),
                }
            } else if c.attacking {
                "Saia da base e acompanhe o carrinho.".into()
            } else {
                "Intercepte o carrinho antes da primeira parada.".into()
            };
            let width = p.width(&hint, 17., false).max(p.width(&title, 25., true)) + 50.;
            p.slant(around(640., top + 112., width, 74.), 4., DEEP.a(0.87));
            p.center(&title, 640., top + 97., 25., GOLD);
            p.mid(&hint, 640., top + 127., 17., CREAM);
        } else if m.overtime {
            bar(
                p,
                around(640., top + 65., 240., 5.),
                c.extra_fraction(),
                GOLD,
            );
        }
    }
    fn vitals(&self, p: &mut Paint, g: &Game, s: &Settings, left: f32, right: f32, bottom: f32) {
        let a = &g.player;
        let c = hex(&g.hero.color);
        let (form, surge) = PortraitForm::current(g);
        let suffix = form.suffix(surge);
        let base = g.config.skin.portrait(&g.hero.id);
        let portrait = r(left - 4., bottom - 93., 96., 96.);
        if suffix.is_empty() {
            p.sprite(base, portrait, WHITE);
        } else {
            let active = format!("{base}{suffix}");
            let id = if p.has_sprite(&active) { &active } else { base };
            p.sprite(id, portrait, WHITE);
        }
        let life = if a.hp / a.hp_max < 0.3 { RED } else { LIME };
        let hp = (a.hp.ceil() as u32).to_string();
        let maximum = format!("/ {}", a.hp_max as u32);
        outlined(life, |dx, dy, ink| {
            p.icon("heart", left + 107. + dx, bottom - 49. + dy, 23., ink)
        });
        outlined(WHITE, |dx, dy, ink| {
            p.title(&hp, left + 127. + dx, bottom - 49. + dy, 32., ink)
        });
        outlined(PALE, |dx, dy, ink| {
            p.right(&maximum, left + 250. + dx, bottom - 47. + dy, 20., ink)
        });
        bar(
            p,
            r(left + 99., bottom - 26., 153., 11.),
            a.hp / a.hp_max,
            life,
        );
        if a.shield > 0.5 {
            p.icon("shield", left + 104., bottom - 93., 22., SKY);
            caption(
                p,
                &format!("+{}", a.shield.ceil()),
                left + 142.,
                bottom - 92.,
                22.,
                SKY,
            )
        }
        if g.buried() {
            if g.returning() {
                caption(p, g.power_name(), 640., bottom - 49., 21., LIME);
                return;
            }
            let label = format!("{}    {}", s.key(Ability::Power.key()), g.power_name());
            let width = (p.width(&label, 23., true) + 114.).max(224.);
            let x = 640. - width * 0.5;
            p.slant(r(x, bottom - 69., width, 63.), 5., DEEP.a(0.92));
            p.title(&label, x + 20., bottom - 46., 23., CREAM);
            p.right(
                &format!("{} s", scaled(a.bonus_time)),
                x + width - 20.,
                bottom - 46.,
                21.,
                LIME,
            );
            bar(
                p,
                r(x + 19., bottom - 25., width - 38., 7.),
                a.bonus_time / broto_sim::TUNNEL_SECONDS,
                LIME,
            );
            return;
        }
        if g.armored() {
            let y = bottom - if a.shield > 0. { 125. } else { 94. };
            p.icon("shield", left + 105., y, 22., GOLD);
            caption(p, "-35% de dano", left + 186., y, 17., GOLD);
        }
        // The only round count lives next to the sight. A melee stance
        // carries separate information (reach, guard and combo progress).
        if let Some(m) = broto_sim::melee(&g.hero.id) {
            let inner = p.width(g.weapon_name(), 20., true).clamp(145., 170.);
            let x = right - inner - 17.;
            p.slant(r(x - 17., bottom - 76., inner + 34., 76.), 6., DEEP.a(0.88));
            p.fit_title(g.weapon_name(), x, bottom - 56., 20., inner, c);
            if let Some(guard) = g.hand_shield(0, true) {
                let (text, tone) = if guard.lock > 0. {
                    (format!("Quebrado  ·  {} s", scaled(guard.lock)), RED)
                } else {
                    let hp = guard.hp.ceil() as u32;
                    let max = guard.max_hp() as u32;
                    let color = if guard.raised { SKY } else { PALE };
                    (format!("Mouse 2   {hp}/{max}"), color)
                };
                p.slant(r(x - 17., bottom - 120., inner + 34., 40.), 5., DEEP.a(0.85));
                p.icon("shield", x + 9., bottom - 103., 19., tone);
                p.fit_title(&text, x + 25., bottom - 103., 17., inner - 25., tone);
                bar(
                    p,
                    r(x, bottom - 90., inner, 4.),
                    guard.hp / guard.max_hp(),
                    tone,
                );
            } else if g.hero.id == "dioneia" {
                let stance = a.stance;
                let (time, fill, tone) = if stance.recovery > 0. {
                    (stance.recovery, 1. - stance.recovery / broto_sim::RETRACT_COOLDOWN, PALE)
                } else if stance.active() {
                    (stance.left, stance.left / broto_sim::RETRACT_SECONDS, SKY)
                } else {
                    (0., 1., LIME)
                };
                let text = if time > 0. {
                    format!("Mouse 2   {} s", scaled(time))
                } else {
                    "Mouse 2   Recolher".to_owned()
                };
                p.slant(r(x - 17., bottom - 120., inner + 34., 40.), 5., DEEP.a(0.85));
                p.icon("sprout", x + 9., bottom - 103., 19., tone);
                p.fit_title(&text, x + 25., bottom - 103., 17., inner - 25., tone);
                bar(p, r(x, bottom - 90., inner, 4.), fill, tone);
            }
            p.icon("duel", x + 10., bottom - 29., 22., CREAM);
            let text = if a.swing.active() && g.hero.id == "pitaya" {
                format!("Golpe {} de 3", a.swing.combo + 1)
            } else {
                format!("{} m", m.reach).replace('.', ",")
            };
            p.fit_title(&text, x + 29., bottom - 30., 21., inner - 29., WHITE);
            let fill = if a.swing.active() {
                a.swing.elapsed / a.swing.duration
            } else {
                1.
            };
            bar(p, r(x, bottom - 13., inner, 4.), fill, c);
        } else if a.reload > 0. {
            let size = p.width("Recarregando", 19., true);
            let x = right - size - 16.;
            p.slant(r(x - 14., bottom - 45., size + 30., 45.), 4., DEEP.a(0.76));
            p.title("Recarregando", x, bottom - 28., 19., GOLD);
            bar(
                p,
                r(x, bottom - 12., size, 4.),
                1. - a.reload / a.reload_time.max(0.01),
                GOLD,
            );
        }
        let now = g.time;
        let surge = broto_sim::surge(&g.hero.id);
        let lilac = rgb(0xd9abff);
        let (q_cd, q_ring) = if g.repeat_name().is_some() {
            (0., 1.)
        } else if g.return_window() > 0. {
            (0., g.return_window() / broto_sim::TUNNEL_RETURN_WINDOW)
        } else {
            (a.power_cd, 1. - a.power_cd / (g.hero.cool * a.cooldown))
        };
        let powers = [
            (
                if a.alternate {
                    "swap"
                } else {
                    g.hero.icon.as_str()
                },
                Ability::Power,
                q_cd,
                q_ring,
                c,
            ),
            (
                "dash",
                Ability::Dash,
                a.dash_cd,
                1. - a.dash_cd / (3.8 * a.cooldown),
                LIME,
            ),
            (
                "bolt",
                Ability::Surge,
                if a.surge.active() {
                    a.surge.remaining
                } else if a.surge.charge >= 100. {
                    0.
                } else {
                    -1.
                },
                if a.surge.active() {
                    a.surge.remaining / surge.seconds
                } else {
                    a.surge.charge * 0.01
                },
                lilac,
            ),
        ];
        for (i, (icon, ability, cool, ratio, col)) in powers.into_iter().enumerate() {
            let x = 640. + (i as f32 - 1.) * 84.;
            let y = bottom - 39.;
            let boost = if self.cast > 0. && ability == Ability::Power {
                (1. - (now - self.cast) / 0.42).max(0.)
            } else {
                0.
            };
            let rad = 32. + if s.reduced { 0. } else { 8. * boost };
            let ready = cool == 0.;
            p.disc(x, y, rad + 3., DEEP.a(0.89));
            if ability == Ability::Surge && a.surge.active() {
                p.disc(x, y, rad - 2., lilac.a(0.24));
                p.ring(x, y, rad + 4., 1.8, 1., lilac.a(0.8));
            }
            p.ring(x, y, rad, 3.5, 1., PALE.a(0.22));
            p.ring(x, y, rad, 3.5, ratio.clamp(0., 1.), col);
            if ability == Ability::Power && g.hero.id == "maquinista" {
                for j in 0..2 {
                    let lit = j < a.gauge.pressure;
                    let tone = if a.gauge.steady > 0. { SKY } else if lit { GOLD } else { PALE.a(0.28) };
                    let px = x + (j as f32 - 0.5) * 12.;
                    p.disc(px, y - rad - 3., 6., DEEP);
                    p.disc(px, y - rad - 3., 3.8, tone);
                }
            }
            if ability == Ability::Power && g.hero.id == "cacau" && a.alternate {
                p.ring(x, y, rad + 5., 3.3, 1., DEEP);
                p.ring(x, y, rad + 5., 3.3, a.gauge.heat, rgb(0xff9038));
            }
            p.icon(icon, x, y, 32., col.a(if ready { 1. } else { 0.22 }));
            if !ready {
                p.center(
                    &if cool > 0. {
                        scaled(cool)
                    } else {
                        format!("{}%", a.surge.charge as u32)
                    },
                    x,
                    y,
                    if cool > 0. { 22. } else { 18. },
                    CREAM,
                );
            }
            let key = s.key(ability.key());
            let kw = (p.width(key, 15., true) + 12.).max(25.);
            p.slant(
                around(x, y + 33., kw, 20.),
                2.,
                if ready { col } else { PALE },
            );
            p.center(key, x, y + 33., 15., INK);
        }
        let active = a.bonus_time.max(a.shield_time).max(a.team_boost);
        let return_hint;
        let status = if a.pop_prepare > 0. {
            Some(("Estouro de pipoca", a.pop_prepare, GOLD))
        } else if g.cable_remaining() > 0. {
            let label = if a.tow_left > 0. {
                "Tração"
            } else {
                "Puxando rival"
            };
            Some((label, g.cable_remaining(), SKY))
        } else if g.return_window() > 0. {
            return_hint = format!("{}   {}", s.key(Ability::Power.key()), g.power_name());
            Some((return_hint.as_str(), g.return_window(), c))
        } else if a.ice_guard > 0. && a.shield > 0.5 {
            Some(("Couraça de gelo", a.ice_guard, SKY))
        } else if active > 0. {
            let label = if a.bonus_time >= active {
                if g.hero.id == "milho" {
                    "Pipoca em expansão"
                } else {
                    g.hero.skill.as_str()
                }
            } else if a.team_boost >= active {
                "Aceleração"
            } else {
                "Escudo"
            };
            Some((label, active, c))
        } else {
            None
        };
        let y = bottom - 96.;
        let timed = if g.hero.id == "milho" && a.stance.active() && a.pop_prepare <= 0. {
            let key = s.key(Ability::Power.key());
            Some((format!("{key}   Sair da sentinela   ·   {} s", scaled(a.stance.left)), GOLD))
        } else if let Some(name) = g.repeat_name() {
            let key = s.key(Ability::Power.key());
            let label = if a.pop_prepare > 0. {
                format!("{key}   {name}   ·   {} s", scaled(a.pop_prepare))
            } else {
                format!("{key}   {name}")
            };
            Some((label, GOLD))
        } else if g.hero.id == "orquidea" && !a.grounded && a.dash <= 0. {
            let label = if a.glide > 0.1 {
                "Planando".to_owned()
            } else {
                format!("Segure {} para planar", s.key(4))
            };
            Some((label, c))
        } else {
            status.map(|(label, time, color)| (format!("{label}   {} s", scaled(time)), color))
        };
        let surge_text = a
            .surge
            .active()
            .then(|| format!("{}  ·  {} s", surge.name, scaled(a.surge.remaining)));
        let half_width = |text: &str| p.width(text, 18., true) / 2. + 12.;
        let right = surge_text.as_deref().map_or(0., half_width);
        let left = timed.as_ref().map_or(0., |(t, _)| half_width(t));
        if let Some((text, color)) = timed {
            caption(p, &text, 640. - right, y, 18., color);
        }
        if let Some(text) = surge_text {
            caption(p, &text, 640. + left, y, 18., lilac);
        }
    }
    fn bite_reticle(&self, p: &mut Paint, g: &Game, reduced: bool, pov: Camera) {
        let sight = Vec2::new(640., 360.);
        let a = &g.player;
        let t = a.swing.phase();
        let smooth = |v: f32| {
            let x = v.clamp(0., 1.);
            x * x * (3. - 2. * x)
        };
        let snap = smooth((t - 0.72) / 0.28) * (1. - smooth((t - 1.13) / 0.50));
        let wind = smooth(t / 0.58) * (1. - smooth((t - 0.72) / 0.28));
        // A defeated victim can vanish on the contact frame. Use the
        // confirmed bite for the squeeze, never the next enemy in reach.
        let caught = self
            .bite
            .filter(|&(_, at)| (0.0..0.16).contains(&(g.time - at)));
        let focus = if (1.0..1.4).contains(&t) {
            caught.map(|(point, _)| point)
        } else {
            g.bite_focus()
        };
        let ready = focus.is_some();
        let color = if a.hit > 0. {
            if a.hit_kill {
                RED
            } else {
                GOLD
            }
        } else if caught.is_some() {
            GOLD
        } else if ready {
            LIME
        } else {
            CREAM
        };
        // A pair of dark-edged jaws. Their spacing also indicates reach
        // on displays where the lime and cream are hard to distinguish.
        let rest = if ready { 10.5 } else { 14. };
        // Keep the aiming dot fixed. Only the jaws reach toward the body.
        // Limit travel so a flank beyond the frustum still reads on screen.
        let reach = if reduced {
            0.
        } else {
            smooth(t / 0.86) * (1. - smooth((t - 1.05) / 0.34))
        };
        let projected = focus.and_then(|pos| {
            let (uv, depth) = pov.project(pos);
            (depth > 0.).then_some(p.point(uv))
        });
        let offset = projected.map_or(Vec2::ZERO, |pos| (pos - sight).clamp_length_max(128.));
        let center = sight + offset * reach;
        let gap = if reduced {
            rest - 2. * snap
        } else {
            let stop = if caught.is_some() { 13. } else { 5. };
            rest + (if ready { 29. } else { 6. }) * wind + (stop - rest) * snap
        };
        let half = if ready { 26. + 22. * reach } else { 28. };
        // A fang points to the actual candidate even outside a narrow FOV.
        if let Some(pos) = focus {
            let delta = pos - a.pos;
            let side = delta.x * a.yaw.cos() + delta.z * a.yaw.sin();
            let lateral = side / delta.x.hypot(delta.z).max(0.01);
            if lateral.abs() > 0.18 && (reach < 0.2 || offset.length() >= 127.) {
                let dir = Vec2::X * lateral.signum();
                chevrons(
                    p,
                    center + dir * (half + 10. + 10. * lateral.abs()),
                    dir,
                    6.5,
                    color,
                    false,
                );
            }
        }
        // When the real leaves are on screen, let them take over from
        // the aiming cue. Keep the dot and off-screen indicator legible.
        let opacity = p.alpha;
        if let (Some((_, at)), Some(body)) = (caught, projected) {
            if p.frame.grow(-30.).contains(body) {
                p.alpha *= smooth((g.time - at - 0.10) / 0.06);
            }
        }
        for sign in [-1., 1.] {
            let jaw = |x: f32| {
                center + Vec2::new(x, sign * (gap - gap.min(9.) * 0.6 * (x / half).powi(2)))
            };
            // Dioneia has no viewmodel. Extra outer fangs mark the active
            // Surge without covering the centre or changing the reach cue.
            if a.surge.active() {
                let growth = if reduced {
                    1.
                } else {
                    broto_cast::surge_blend(a.surge.remaining, broto_sim::surge("dioneia").seconds)
                };
                for side in [-1., 1.] {
                    let base = jaw(side * half * 0.78);
                    let tip = base + Vec2::new(5. * side, 8. * sign) * growth;
                    for (width, ink) in [(5.2, DEEP), (2.6, VIOLET)] {
                        p.line(base, tip, width, ink.a(growth));
                    }
                }
            }
            for (stroke, ink, edge) in [(4.8, DEEP, 1.25), (2.2, color, 0.)] {
                for i in -8..8 {
                    let x = half / 8.;
                    p.line(jaw(x * i as f32), jaw(x * (i + 1) as f32), stroke, ink);
                }
                for side in [-1., 1.] {
                    let x = side * half * if sign < 0. { 0.40 } else { 0.66 };
                    let root = jaw(x);
                    let w = 2.45 + edge;
                    let tip = root - Vec2::new(side * 0.96, sign * (4.8 + edge));
                    p.poly(
                        [
                            (root - Vec2::X * w).to_array(),
                            (root + Vec2::X * w).to_array(),
                            tip.to_array(),
                            tip.to_array(),
                        ],
                        ink,
                    );
                    let end = jaw(side * half);
                    p.disc(end.x, end.y, stroke * 0.5, ink);
                }
            }
        }
        p.alpha = opacity;
        p.disc(sight.x, sight.y, 2.85, DEEP);
        p.disc(sight.x, sight.y, 1.55, color);
    }

    fn aim(&self, p: &mut Paint, g: &Game, s: &Settings, scope: bool, center: Vec2) {
        let a = &g.player;
        let spread = ballistics::spread(g.hero, a);
        let gap = if scope {
            5.
        } else {
            (5. + spread * 280.).clamp(5., 31.)
        };
        if a.clip > 0 {
            if g.mode == "treino" {
                let pos = center + Vec2::new(39., 25.);
                p.icon("infinity", pos.x, pos.y + 1., 22., DEEP);
                p.icon("infinity", pos.x, pos.y, 19., CREAM);
            } else {
                magazine(p, center, a.ammo, a.clip);
            }
        }
        let aid = g.aiding();
        let linked = g.hero.id == "hortela" && g.orchard.mint.iter().any(|m|
            m.owner == 0 && m.friendly && m.target.is_some() && m.active
        );
        if linked {
            caption(p, "Raiz conectada", 640., 421., 17., LIME);
        } else if let Some(action) = aid {
            caption(p, action, 640., 421., 17., LIME);
        } else if a.draw > 0. {
            bow_tension(p, center, a.draw);
        }
        let color = if aid.is_some() {
            LIME
        } else if a.hit > 0.01 {
            if a.hit_head {
                GOLD
            } else {
                RED
            }
        } else {
            WHITE
        };
        if matches!(s.reticle, 0 | 3) {
            for i in 0..4 {
                let d = Vec2::from_angle(i as f32 * PI * 0.5);
                p.line(
                    center + d * (gap - 1.),
                    center + d * (gap + 9.),
                    4.,
                    DEEP.a(0.87),
                );
                p.line(center + d * gap, center + d * (gap + 8.), 2., color);
            }
        }
        if s.reticle == 2 {
            p.ring(center.x, center.y, gap + 6., 4., 1., DEEP.a(0.86));
            p.ring(center.x, center.y, gap + 5., 2., 1., color);
        }
        if s.reticle == 1 || s.reticle == 3 || scope || a.aim > 0.5 {
            p.disc(center.x, center.y, 3.1, DEEP);
            p.disc(center.x, center.y, 2.1, color);
        }
        if a.hit > 0. {
            for i in 0..4 {
                let d = Vec2::from_angle(PI * 0.25 + i as f32 * PI * 0.5);
                let k = 8. + a.hit * 27.;
                p.line(center + d * k, center + d * (k + 9.), 5., DEEP.a(0.69));
                p.line(
                    center + d * k,
                    center + d * (k + 9.),
                    3.,
                    if a.hit_kill {
                        RED
                    } else if a.hit_head {
                        GOLD
                    } else {
                        WHITE
                    },
                );
            }
        }
    }
    fn weapon_fx(&self, p: &mut Paint, g: &Game, s: &Settings, scene: &Scene, scope: bool) {
        let c = hex(&g.hero.color);
        let age = g.time - self.shot;
        let pos = p.point(scene.muzzle);
        let center = Vec2::new(640., 360.);
        if self.shot > 0.
            && age < 0.137
            && !scope
            && g.hero.id != "arqueiro"
            && broto_sim::melee(&g.hero.id).is_none()
        {
            let f = 1. - age / 0.137;
            let strength = if s.reduced { 0.26 } else { 1. };
            let radius = (33. + g.hero.kick * 24.) * (0.89 + 0.38 * f);
            // Keep the light on the real bore. Fade near the crosshair
            // instead of shifting a flash away from its weapon.
            let q = pos;
            let clearance = ((pos.distance(center) - 24.) / 48.).clamp(0., 1.);
            let factor = f * strength * (1. - g.player.aim * 0.56) * clearance;
            p.sprite(
                "spot",
                around(q.x, q.y, radius * 1.68, radius * 1.68),
                c.a(factor * 0.55),
            );
            for i in 0..5 {
                let d = Vec2::from_angle(i as f32 * TAU / 5. + self.shot * 97.);
                let point = q + d * (4. + radius * 0.42 * (1. - f));
                p.line(
                    point,
                    point + d * (0.35 * radius * f),
                    2.3,
                    c.a(factor * 0.95),
                );
            }
            p.disc(q.x, q.y, radius * 0.13 * f, CREAM.a(factor * 0.85));
        }
        let age = g.time - self.cast;
        if self.cast > 0. && age < 0.73 && g.hero.id != "dioneia" {
            let f = 1. - age / 0.73;
            if !s.reduced {
                for i in 0..15 {
                    let d = Vec2::from_angle(i as f32 * TAU / 15. + age * 0.28);
                    let a = center + d * (75. + (1. - f * f) * 355.);
                    p.line(
                        a,
                        a + d * ((i % 4) as f32 * 17. + 15.) * f,
                        3.,
                        c.a(f * 0.55),
                    );
                }
                p.ring(
                    640.,
                    360.,
                    39. + (1. - f) * 99.,
                    2. + f * 2.,
                    1.,
                    c.a(f * f * 0.73),
                );
            }
            let q = Vec2::new(640., 474.);
            p.disc(q.x, q.y, 22., DEEP.a(f));
            p.icon(&g.hero.icon, q.x, q.y, 31., c.a(f));
        }
    }
    fn radar(&self, p: &mut Paint, g: &Game, at: Vec2, large: bool) {
        let a = &g.player;
        if large {
            p.block(p.frame, DEEP.a(0.77));
        }
        let radius = if large { 253. } else { 72. };
        let rot = Vec2::from_angle(if large { 0. } else { -a.yaw });
        let origin = if large { Vec3::ZERO } else { a.pos };
        let [half_x, half_z] = g.world.half;
        let scale = if large {
            (radius / half_z).min((p.frame.w - 100.) * 0.5 / half_x)
        } else {
            radius / 21.
        };
        let plot = |v: Vec3| at + rot.rotate(Vec2::new(v.x - origin.x, v.z - origin.z)) * scale;
        if large {
            let (w, h) = (2. * half_x * scale, 2. * half_z * scale);
            p.block(around(at.x, at.y, w + 12., h + 12.), INK);
            p.block(around(at.x, at.y, w, h), rgb(0x154239));
            if let Some(rooms) = &g.world.bases {
                for (i, base) in rooms.iter().enumerate() {
                    let q = plot(base.center());
                    let tone = if i == g.base_index(true) { SKY } else { RED };
                    p.block(
                        around(q.x, q.y, base.w * scale, base.d * scale),
                        tone.a(0.23),
                    );
                    p.center(
                        if i == g.base_index(true) {
                            "Sua base"
                        } else {
                            "Base rival"
                        },
                        q.x,
                        q.y - base.d * scale * 0.5 - 15.,
                        17.,
                        tone,
                    );
                }
            }
            p.center(&g.world.name, 640., 64., 30., CREAM);
        } else {
            p.disc(at.x, at.y, radius + 2., DEEP.a(0.82));
            p.ring(at.x, at.y, radius, 2., 1., CREAM.a(0.68));
            p.ring(at.x, at.y, radius * 0.56, 1., 1., PALE.a(0.28));
        }
        for (index, o) in g.world.obstacles.iter().enumerate() {
            if o.base > 0. || o.h <= 0. {
                continue;
            }
            let pt = plot(Vec3::new(o.x, 0., o.z));
            let (dx, dz) = (o.w * 0.5 * scale, o.d * 0.5 * scale);
            let corner = |x: f32, y: f32| {
                let d = pt + rot.rotate(Vec2::new(dx * x, dz * y)) - at;
                (at + if large {
                    d
                } else {
                    d.clamp_length_max(radius - 1.)
                })
                .to_array()
            };
            if large || (pt - at).length() - dx.hypot(dz) < radius {
                p.poly(
                    [
                        corner(-1., -1.),
                        corner(1., -1.),
                        corner(1., 1.),
                        corner(-1., 1.),
                    ],
                    if g.world.walkable.binary_search(&index).is_ok() {
                        GOLD.a(0.16 + (o.h * 0.083).min(0.27))
                    } else {
                        PALE.a(if o.h > 1.55 { 0.38 } else { 0.16 })
                    },
                );
            }
        }
        if large {
            for room in &g.world.rooms {
                if g.world
                    .bases
                    .as_ref()
                    .is_some_and(|bases| bases.iter().any(|b| b.inside(room.center())))
                {
                    continue;
                }
                let q = plot(Vec3::new(room.x, 0., room.z));
                let max = room.w * scale - 4.;
                let sz = 14f32.min(max / p.width(&room.name, 1., true));
                caption(p, &room.name, q.x, q.y, sz, CREAM.a(0.7));
            }
        }
        let dot = |p: &mut Paint, pos: Vec3, icon: &str, c: Color, sz: f32| {
            let d = plot(pos) - at;
            if !large && d.length() > radius {
                return;
            }
            let q = at + d;
            if icon.is_empty() {
                p.disc(q.x, q.y, sz + 1., DEEP);
                p.disc(q.x, q.y, sz, c)
            } else {
                p.icon(icon, q.x, q.y, sz, c);
            }
        };
        for h in &g.pickups {
            if h.cool <= 0. {
                dot(p, h.pos, "health", LIME, if large { 17. } else { 10. });
            }
        }
        for z in &g.mission.zones {
            if g.mode == "dominio" {
                dot(
                    p,
                    z.pos,
                    "flag",
                    if z.owner < 0 {
                        RED
                    } else if z.owner > 0 || z.done {
                        SKY
                    } else {
                        GOLD
                    },
                    if large { 25. } else { 14. },
                );
            }
        }
        if g.mode == "escolta" {
            let cart = &g.mission.cart;
            let mut meters = cart.travel;
            while meters < cart.total {
                let q = plot(cart.at(meters));
                if large || q.distance(at) < radius - 2. {
                    p.disc(q.x, q.y, if large { 2. } else { 1.35 }, GOLD.a(0.82));
                }
                meters += if large { 8. / scale } else { 5. / scale };
            }
            for way in &cart.path[cart.index..] {
                let b = plot(way.pos);
                if let Some(k) = way.checkpoint {
                    if large {
                        p.disc(b.x, b.y, 11., INK);
                        p.center(&g.mission.zones[k].letter.to_string(), b.x, b.y, 15., GOLD);
                    } else {
                        dot(p, way.pos, "flag", GOLD, 12.);
                    }
                }
            }
            dot(
                p,
                cart.pos,
                "cart",
                if cart.attacking { SKY } else { RED },
                if large { 29. } else { 21. },
            );
        }
        if g.mode == "defesa" {
            dot(
                p,
                g.core.pos,
                "sprout",
                if self.under_attack(g) { RED } else { LIME },
                18.,
            )
        }
        let lanes = g.defense_lanes();
        let lane_point = |[x, z]: [f32; 2]| Vec3::new(x, 0., z);
        if large {
            for lane in lanes {
                for pair in lane.windows(2) {
                    p.line(plot(lane_point(pair[0])), plot(lane_point(pair[1])), 2., GOLD.a(0.45));
                }
            }
        }
        if let Some(next) = g.next_entrance() {
            // Chevrons point inward from the announced approaches. They
            // remain legible even if the gate itself lies off the minimap.
            let mut draw_gate = |gate: Vec3, active: bool| {
                let d = plot(gate) - at;
                let tip = at + d.clamp_length_max(radius - if large { 16. } else { 11. });
                // Gates rotate in network play, but paths keep their authored order.
                let inward = lanes
                    .iter()
                    .find(|path| path.first().is_some_and(|&start| lane_point(start) == gate))
                    .and_then(|path| path.get(1).copied())
                    .map(lane_point)
                    .unwrap_or(g.core.pos);
                let dir = (plot(inward) - plot(gate)).normalize_or_zero();
                let size = if large { 11. } else { 5.5 };
                let color = if active { rgb(0xff944b) } else { CREAM.a(0.80) };
                chevrons(p, tip, dir, size, color, active);
            };
            let second = g.announced_secondary_entrance();
            if large || g.mission.prep > 0. {
                for &gate in &g.mission.entrances {
                    if gate != next && Some(gate) != second {
                        draw_gate(gate, false);
                    }
                }
            }
            if let Some(gate) = second {
                draw_gate(gate, true);
            }
            draw_gate(next, true);
        }
        for d in g.defenses.iter().filter(|d| d.potted) {
            let c = if d.kind == DefenseKind::Pot {
                if d.time > 0. {
                    PALE
                } else {
                    GOLD
                }
            } else {
                SKY
            };
            dot(
                p,
                d.pos,
                if large { "sprout" } else { "" },
                c,
                if large { 14. } else { 4. },
            );
        }
        for z in &g.allies {
            if z.valid() {
                dot(p, z.pos, "", SKY, if large { 6. } else { 3.6 });
            }
        }
        for z in g.alive() {
            if z.burrow <= 0. && !z.hidden() {
                dot(
                    p,
                    z.pos,
                    "",
                    RED,
                    if z.d.boss {
                        6.
                    } else if large {
                        4.6
                    } else {
                        3.2
                    },
                );
            }
        }
        let point = plot(a.pos);
        let dir = if large {
            Vec2::new(a.yaw.sin(), -a.yaw.cos())
        } else {
            -Vec2::Y
        };
        p.poly(
            [
                (point + dir * 11.).to_array(),
                (point - dir * 6. + dir.perp() * 7.).to_array(),
                (point - dir * 3.).to_array(),
                (point - dir * 6. - dir.perp() * 7.).to_array(),
            ],
            CREAM,
        );
        if large {
            p.mid(
                if g.mode == "defesa" {
                    "Setas laranja indicam por onde vêm os inimigos    ·    Vasos livres em amarelo"
                } else {
                    "Você em branco    ·    Aliados em azul    ·    Rivais em vermelho"
                },
                640.,
                657.,
                18.,
                CREAM,
            );
        }
    }
}
