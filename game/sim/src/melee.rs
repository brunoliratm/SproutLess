//! Close attacks share one contact test between the FPS player and team AI.
//! Wind-up and recovery are real intervals, not a ray cast on button down.
use super::*;

#[derive(Debug, Clone, Copy)]
pub struct Melee {
    pub reach: f32,
    pub wind: f32,
    half_angle: f32,
    targets: usize,
}
pub fn melee(id: &str) -> Option<Melee> {
    let (reach, wind, degrees, targets) = match id {
        "dioneia" => (2.8, 0.18, 78., 1),
        "pitaya" => (2.65, 0.105, 45_f32, 2),
        "vitoria" => (3.45, 0.215, 78., 6),
        "marujo" => (3.65, 0.245, 34., 1),
        "ferreiro" => (3.6, 0.335, 60., 4),
        "ninja" => (3., 0.13, 48., 2),
        _ => return None,
    };
    Some(Melee {
        reach,
        wind,
        half_angle: degrees.to_radians(),
        targets,
    })
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct Swing {
    pub elapsed: f32,
    pub impact: f32,
    pub duration: f32,
    pub combo: u32,
}
impl Swing {
    pub fn active(&self) -> bool {
        self.elapsed < self.duration
    }
    /// World rigs use a descending recovery envelope after contact.
    pub fn recovery(&self) -> f32 {
        if self.active() && self.elapsed >= self.impact {
            (self.duration - self.elapsed) / (self.duration - self.impact)
        } else {
            0.
        }
    }
    pub fn phase(&self) -> f32 {
        if !self.active() {
            return 0.;
        }
        if self.elapsed < self.impact {
            self.elapsed / self.impact
        } else {
            2. - self.recovery()
        }
    }
}

// (timing, damage) for a claw swing. The finisher hits harder and
// takes longer to recover from, whether a human or a bot controls Taya.
fn claw_combo(id: &str, step: u32) -> (f32, f32) {
    match (id, step) {
        ("pitaya", 1) => (0.84, 1.),
        ("pitaya", 2) => (1.5, 1.6),
        _ => (1., 1.),
    }
}

impl Enemy {
    pub(crate) fn begin_melee(&mut self, m: Melee) -> f32 {
        self.melee_side = !self.melee_side;
        if self.combo_cd <= 0. {
            self.volley = 0;
        }
        m.wind * claw_combo(&self.kind, self.volley.into()).0
    }
}

impl Game {
    pub(crate) fn swing_step(&mut self, dt: f32, pressed: bool, m: Melee) {
        let id = self.hero.id.as_str();
        let p = &mut self.player;
        if p.dash > 0. {
            p.swing = Swing::default();
            return;
        }
        if !p.swing.active() && pressed && p.next_shot <= 0. {
            self.artifact_attack(Target::Player);
            let p = &mut self.player;
            let number = if p.swing.duration > 0. && p.swing.elapsed < p.swing.duration + 0.35 {
                (p.swing.combo + 1) % if id == "pitaya" { 3 } else { 2 }
            } else {
                0
            };
            let (rhythm, _) = claw_combo(id, number);
            let speed = p.surge.interval(id, false)
                * if p.team_boost > 0. {
                    TEAM_BOOST_INTERVAL
                } else {
                    1.
                };
            p.swing = Swing {
                elapsed: 0.,
                impact: m.wind * rhythm * speed,
                duration: self.hero.rate * rhythm * speed,
                combo: number,
            };
            p.next_shot = p.swing.duration;
            p.spawn_protection = 0.;
            if self.result_left <= 0. { self.stats.shots += 1; }
            self.emit(
                "shot",
                Event {
                    name: id.into(),
                    value: self.hero.kick,
                    ..Default::default()
                },
            );
            self.player_noise(if id == "pitaya" { 5. } else { 10. });
        }
        let a = &mut self.player.swing;
        let before = a.elapsed;
        a.elapsed += dt;
        if before < a.impact && a.elapsed >= a.impact {
            let (_, multiplier) = claw_combo(id, a.combo);
            let damage = self.hero.damage
                * self.player.damage
                * if self.teams { 1. } else { 1.58 }
                * multiplier;
            if id == "dioneia" {
                self.sound("bite", 1.);
            }
            self.player.kick = 1.;
            self.strike(Target::Player, self.hero, m, self.forward(), damage);
        }
    }

    pub(crate) fn bot_melee(&mut self, actor: Target, m: Melee) {
        self.artifact_attack(actor);
        let z = self.bot_mut(actor);
        let Some(hero) = z.hero else { return };
        let dir = Vec3::new(z.angle.sin(), 0., z.angle.cos());
        let (rhythm, multiplier) = claw_combo(&z.kind, z.volley.into());
        if z.kind == "pitaya" {
            z.cd *= rhythm;
            z.combo_cd = z.cd + 0.35;
            z.volley = (z.volley + 1) % 3;
        }
        let damage = z.d.damage * multiplier;
        z.attack = 1.;
        z.spawn_protection = 0.;
        let (pos, ally, hidden) = (z.pos, z.ally, z.hidden());
        self.npc_sound(actor, "npc_gun", 0.62, None);
        if !hidden {
            self.noise(pos, 10., ally);
        }
        self.strike(actor, hero, m, dir, damage);
    }

    /// The jaw reticle and the instant of contact use the same sector and
    /// occlusion test. Do not latch a victim during wind-up.
    pub fn bite_in_reach(&self) -> bool {
        self.bite_focus().is_some()
    }

    pub fn bite_focus(&self) -> Option<Vec3> {
        if self.hero.id != "dioneia"
            || self.buried()
            || self.player.down > 0.
            || self.player.dash > 0.
        {
            return None;
        }
        self.bite_contact(Target::Player, melee(&self.hero.id)?, self.forward())
            .map(|(_, _, pos)| pos)
    }

    /// Orient the wind-up towards the body the bot could bite right now.
    /// The strike checks again when the jaws actually meet.
    pub fn bot_bite_focus(&self, z: &Enemy) -> Option<Vec3> {
        if z.kind != "dioneia" || z.wind <= 0. || !z.valid() {
            return None;
        }
        let actor = self.source_actor(z.id, z.ally)?;
        let dir = Vec3::new(z.angle.sin(), 0., z.angle.cos());
        self.bite_contact(actor, melee(&z.kind)?, dir)
            .map(|(_, _, pos)| pos)
    }

    // A close flanker may be bitten, but must not steal a bite aimed at
    // someone ahead. Both target indicators and damage choose exactly one.
    fn bite_contact(&self, actor: Target, m: Melee, dir: Vec3) -> Option<(Target, f32, Vec3)> {
        let from = self.target_body(actor);
        let forward = flat(dir).normalize_or_zero();
        let cost = |(_, distance, pos): &(Target, f32, Vec3)| {
            let aim = flat(*pos - from).normalize_or_zero().dot(forward);
            distance / m.reach + 1.6 * (1. - aim)
        };
        self.contacts(actor, m, dir)
            .min_by(|a, b| cost(a).total_cmp(&cost(b)))
    }

    // Planning and wind-up must agree with the actual body-to-body strike.
    // Seeing the top of a target does not let a swing pass through cover.
    pub(crate) fn melee_path_clear(&self, from: Vec3, target: Target, to: Vec3) -> bool {
        if (to.y - from.y).abs() > 1.75 {
            return false;
        }
        match target {
            Target::Defense(id) => self.defense_clear(from, id),
            _ => !self.protected(target) && visible_segment(&self.world.obstacles, from, to, 0.025),
        }
    }

    fn contacts(
        &self,
        actor: Target,
        m: Melee,
        dir: Vec3,
    ) -> impl Iterator<Item = (Target, f32, Vec3)> + '_ {
        let ally = self.target_friendly(actor);
        let from = self.target_body(actor);
        let forward = flat(dir).normalize_or_zero();
        let opponents = if ally {
            self.enemies.len()
        } else {
            self.allies.len()
        };
        let candidates = (0..opponents)
            .map(move |i| {
                if ally {
                    Target::Enemy(i)
                } else {
                    Target::Ally(i)
                }
            })
            .chain((!ally).then_some(Target::Player))
            .chain(
                self.defenses
                    .iter()
                    .filter(move |d| d.friendly != ally)
                    .map(|d| Target::Defense(d.id)),
            );
        candidates.filter_map(move |target| {
            if !self.target_alive(target)
                || matches!(target, Target::Enemy(i) if !self.enemies[i].valid())
            {
                return None;
            }
            let to = self.target_body(target);
            let delta = to - from;
            let distance = self.attack_gap(from, target);
            if distance > m.reach
                || flat(delta).normalize_or_zero().dot(forward) < m.half_angle.cos()
                || (dir.y > 0.85 && delta.y < -0.3)
                || (dir.y < -0.85 && delta.y > 0.3)
            {
                return None;
            }
            self.melee_path_clear(from, target, to)
                .then_some((target, distance, to))
        })
    }

    // Use the same near face as the visibility test. Impact effects are
    // clipped against the collider, so their origin must be outside it.
    pub(crate) fn defense_melee_contact(&self, from: Vec3, target: Target) -> Option<(Vec3, Vec3)> {
        let Target::Defense(id) = target else {
            return None;
        };
        let defense = self.defense(id)?;
        let dir = (defense.center() - from).normalize_or_zero();
        Some((defense.sight_endpoint(from), dir))
    }

    fn strike(&mut self, actor: Target, hero: &Hero, m: Melee, dir: Vec3, damage: f32) {
        let player = actor == Target::Player;
        let from = self.target_body(actor);
        let forward = flat(dir).normalize_or_zero();
        let id = hero.id.as_str();
        let mut hits: Vec<_> = if id == "dioneia" {
            self.bite_contact(actor, m, dir).into_iter().collect()
        } else {
            let mut contacts: Vec<_> = self.contacts(actor, m, dir).collect();
            contacts.sort_by(|a, b| a.1.total_cmp(&b.1));
            contacts
        };
        if let Some((distance, device, pos)) = self.artifact_melee_contact(actor, dir, m.reach, m.half_angle) {
            // Count the device against the same target budget as a character.
            let earlier = hits.iter().take_while(|h| h.1 <= distance).count();
            if earlier < m.targets {
                if matches!(device, artifacts::ArtifactContact::Leaf(_)) {
                    let ally = self.target_friendly(actor);
                    hits.retain(|&(_, _, body)| self.shield_crossing(from, body, ally).is_none());
                }
                self.artifact_hit(device, damage, self.target_friendly(actor), from);
                self.burst(pos, 4, &hero.color);
                hits.truncate(m.targets - 1);
            }
        }
        if !hits.is_empty() {
            if player {
                self.sound(
                    if id == "ferreiro" || id == "marujo" {
                        "timber"
                    } else {
                        "hit"
                    },
                    0.8,
                );
            } else if id != "dioneia" {
                self.npc_sound(actor, "timber", 0.45, Some(hits[0].2));
            }
        }
        if self.result_left > 0. {
            for (target, _, point) in hits.into_iter().take(m.targets) {
                let point = self
                    .defense_melee_contact(from, target)
                    .map_or(point, |(p, _)| p);
                self.burst(point, 3, &hero.color);
            }
            return;
        }
        for (target, distance, point) in hits.into_iter().take(m.targets) {
            if self.over.is_some() {
                break;
            }
            let contact = self.defense_melee_contact(from, target);
            if let Target::Defense(key) = target {
                self.damage_defense(key, damage * if id == "ferreiro" { 1.45 } else { 1. });
                if player {
                    self.player.hit = 0.15;
                    self.player.hit_head = false;
                    self.player.hit_kill = false;
                }
            } else {
                if id == "ferreiro" {
                    let broken;
                    if target == Target::Player {
                        broken = self.player.shield.min(damage);
                        self.player.shield -= broken;
                    } else {
                        let a = self.bot_mut(target);
                        let extra = a.shield.min(damage);
                        a.shield -= extra;
                        if a.wind > 0. && !a.d.boss && a.kind != "bomba" {
                            a.wind = 0.;
                            a.cd = a.cd.max(0.24);
                            a.shot_target = None;
                        }
                        broken = extra;
                    }
                    if broken > 0. {
                        self.burst(point, 8, "#77dfff");
                    }
                }
                let before = self.target_health(target).0;
                if player {
                    if let Target::Enemy(i) = target {
                        self.hit(i, damage, false, "gun");
                    }
                } else {
                    self.weapon_damage(actor, target, damage, from);
                }
                if id == "dioneia" && self.target_health(target).0 < before {
                    let hp = self.target_health(actor).0;
                    let surged = if player {
                        self.player.surge.active()
                    } else {
                        self.bot(actor).surge.active()
                    };
                    self.heal_target(actor, if surged { 30. } else { 12. });
                    let gained = self.target_health(actor).0 - hp;
                    if player && gained > 0. {
                        self.emit(
                            "heal",
                            Event {
                                value: gained,
                                ..Default::default()
                            },
                        );
                    }
                }
                if id == "marujo" && self.target_alive(target) && distance > 1.6 {
                    self.push_target(target, from, -(distance - 1.6).min(1.55));
                }
            }
            // A side bite closes on the near side of the victim, even when
            // the victim is well outside the centre of the screen.
            let impact = if id == "dioneia" {
                flat(point - from).normalize_or_zero()
            } else {
                forward
            };
            let impact = contact.map_or(impact, |(_, dir)| dir);
            let impact_point = |offset| contact.map_or(point - impact * offset, |(p, _)| p);
            self.burst(impact_point(0.35), 5, &hero.color);
            if id != "dioneia" {
                self.emit(
                    "clash",
                    Event {
                        pos: impact_point(0.37),
                        a: impact,
                        style: hero.id.clone(),
                        color: hero.color.clone(),
                        actor: Some(self.actor_id(actor)),
                        ..Default::default()
                    },
                );
            }
            if id == "dioneia" {
                // Keep the bite on the struck body's near face. A wall has
                // already supplied its own contact point and surface normal.
                let radius = match target {
                    Target::Player => PLAYER_RADIUS,
                    Target::Core => 0.42,
                    Target::Defense(_) => 0.,
                    Target::Ally(_) | Target::Enemy(_) => self.bot(target).d.radius,
                };
                self.emit(
                    "bite",
                    Event {
                        pos: impact_point(radius),
                        a: impact,
                        b: contact.map_or(point, |(p, _)| p),
                        r: radius,
                        actor: Some(self.actor_id(actor)),
                        color: hero.color.clone(),
                        ..Default::default()
                    },
                );
            }
        }
        if id == "dioneia" {
            return;
        }
        let side = if player {
            self.player.swing.combo
        } else if id == "ninja" {
            u32::from(!self.bot(actor).melee_side)
        } else if matches!(id, "pitaya" | "vitoria") {
            u32::from(self.bot(actor).melee_side)
        } else {
            0
        };
        self.emit(
            "slash",
            Event {
                pos: from,
                a: forward,
                r: m.reach,
                value: m.half_angle,
                name: hero.id.clone(),
                color: hero.color.clone(),
                gun: player,
                n: side,
                ..Default::default()
            },
        );
        if id == "ninja" && self.result_left <= 0. && self.over.is_none()
            && (if player { self.player.surge } else { self.bot(actor).surge }).active()
        {
            self.shadow_cut(actor, forward, side);
        }
    }

    // One wave per committed swing, including swings that miss at knife range.
    fn shadow_cut(&mut self, actor: Target, dir: Vec3, side: u32) {
        let owner = self.actor_id(actor);
        let from = self.target_body(actor);
        let friendly = self.target_friendly(actor);
        let arc = Melee { reach: 4.6, half_angle: 0.44, targets: 2, wind: 0. };
        self.emit("slash", Event {
            name: "shadow_cut".into(), color: "#bd89ff".into(), actor: Some(owner),
            pos: from, a: dir, r: arc.reach, value: arc.half_angle, n: side,
            gun: actor == Target::Player, ..Default::default()
        });
        let mut targets: Vec<_> = self.contacts(actor, arc, dir)
            .filter(|&(_, _, point)| self.shield_crossing(from, point, friendly).is_none())
            .collect();
        targets.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (victim, _, point) in targets.into_iter().take(arc.targets) {
            self.skill_damage(owner, friendly, victim, 10., from);
            self.burst(point, 3, "#bd89ff");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contact_arena() -> Game {
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                ..Default::default()
            },
            17,
        );
        g.world.obstacles.clear();
        g.defenses.clear();
        g.enemies.clear();
        g.allies.clear();
        g
    }

    #[test]
    fn hammer_sweep_hurts_the_front_leaf_once_and_still_hits_an_open_flank() {
        let mut g = contact_arena();
        g.hero = data().fighters.iter().find(|h| h.id == "ferreiro").unwrap();
        g.player.pos = Vec3::ZERO;
        let hero = data().plants.iter().find(|h| h.id == "vitoria").unwrap();
        for pos in [Vec3::NEG_Z * 2.9, Vec3::new(2., 0., -1.8)] {
            let mut z = g.squad_member(hero, false, 0);
            z.pos = pos;
            z.hp = z.hp_max;
            z.angle = 0.;
            z.spawn_protection = 0.;
            g.enemies.push(z);
        }
        g.set_shield(Target::Enemy(0), true);
        let hp = g.enemies[0].hp;
        let flank = g.enemies[1].hp;
        g.strike(Target::Player, g.hero, melee("ferreiro").unwrap(), Vec3::NEG_Z, 43.);
        assert_eq!(g.artifacts.shields[0].hp, 160. - 43.);
        assert_eq!(g.enemies[0].hp, hp);
        assert!(g.enemies[1].hp < flank);
    }

    #[test]
    fn bite_marks_only_the_body_caught_at_contact() {
        let mut g = contact_arena();
        g.hero = data().plants.iter().find(|h| h.id == "dioneia").unwrap();
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        let bite = melee("dioneia").unwrap();
        let side = direction(73_f32.to_radians(), 0.);
        let i = g.add_enemy("bruto", side * 2.5);
        g.swing_step(0.1, true, bite);
        assert!(g.bite_in_reach());
        assert!(!g.events.iter().any(|e| e.kind == "bite"));
        g.enemies[i].pos = side * 3.;
        g.swing_step(0.1, false, bite);
        assert!(!g.events.iter().any(|e| e.kind == "bite"));

        g.enemies[i].pos = side * 2.5;
        g.strike(Target::Player, g.hero, bite, g.forward(), 1.);
        let mut snaps = g.events.iter().filter(|e| e.kind == "bite");
        let snap = snaps.next().unwrap();
        assert!(snaps.next().is_none());
        assert_eq!(snap.actor, Some(0));
        assert_eq!(snap.r, g.enemies[i].d.radius);
        assert_eq!(snap.b, g.enemies[i].center());
        assert!(snap.pos.distance(snap.b - side * snap.r) < 0.001);
    }

    #[test]
    fn bot_bite_tracks_the_live_target_only_during_wind_up() {
        let mut g = contact_arena();
        let hero = data().plants.iter().find(|h| h.id == "dioneia").unwrap();
        let mut bot = g.squad_member(hero, true, 0);
        bot.hp = bot.hp_max;
        bot.angle = 0.;
        g.allies.push(bot);
        let i = g.add_enemy("bruto", Vec3::Z * 2.5);
        assert_eq!(g.bot_bite_focus(&g.allies[0]), None);
        g.allies[0].wind = 0.1;
        assert_eq!(g.bot_bite_focus(&g.allies[0]), Some(g.enemies[i].center()));
        g.enemies[i].pos = Vec3::Z * 3.;
        assert_eq!(g.bot_bite_focus(&g.allies[0]), None);
        g.enemies[i].pos = Vec3::new(1.5, 0., 1.);
        let focus = g.bot_bite_focus(&g.allies[0]).unwrap();
        g.bot_melee(Target::Ally(0), melee("dioneia").unwrap());
        let snap = g.events.iter().find(|e| e.kind == "bite").unwrap();
        assert_eq!(snap.actor, Some(g.allies[0].id));
        assert_eq!(snap.b, focus);
    }

    #[test]
    fn hammer_sweep_reaches_both_flanks_but_stops_at_cover() {
        let mut g = contact_arena();
        g.hero = data().fighters.iter().find(|h| h.id == "ferreiro").unwrap();
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        g.world.obstacles.push(Obstacle {
            x: 1.,
            z: -1.,
            w: 0.3,
            d: 0.3,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        let cases = [
            (0_f32, 3.59, true),
            (-59., 3.4, true),
            (59., 3.4, true),
            (0., 3.61, false),
            (-61., 2., false),
            (180., 2., false),
            (45., 3.4, false), // Behind the wall.
        ];
        for (angle, distance, _) in cases {
            g.add_enemy("bruto", direction(angle.to_radians(), 0.) * distance);
        }
        let hammer = melee("ferreiro").unwrap();
        g.swing_step(hammer.wind, true, hammer);
        for (enemy, (angle, distance, hit)) in g.enemies.iter().zip(cases) {
            assert_eq!(enemy.hp < enemy.hp_max, hit, "{angle}° at {distance} m");
        }
    }

    #[test]
    fn melee_defense_effects_begin_outside_the_wide_face() {
        for (id, roster, event_kind) in [
            ("ferreiro", &data().fighters, "clash"),
            ("dioneia", &data().plants, "bite"),
        ] {
            for (side, yaw) in [(Vec3::X, 0.), (Vec3::Z, std::f32::consts::FRAC_PI_2)] {
                let mut g = contact_arena();
                g.hero = roster.iter().find(|h| h.id == id).unwrap();
                g.player.pos = side * 2.7;
                g.deploy(Defense::new(DefenseKind::Wall, Vec3::ZERO, yaw, false, 9));
                g.events.clear();
                let hp = g.defenses[0].hp;
                let damage = 40.;
                g.strike(Target::Player, g.hero, melee(id).unwrap(), -side, damage);
                let expected = damage * if id == "ferreiro" { 1.45 } else { 1. };
                assert!((g.defenses[0].hp - (hp - expected)).abs() < 0.001);
                for e in [
                    g.events.iter().find(|e| e.kind == event_kind).unwrap(),
                    g.events
                        .iter()
                        .find(|e| e.kind == "burst" && e.n == 5)
                        .unwrap(),
                ] {
                    assert!((1.65..1.72).contains(&e.pos.dot(side)), "{id}: {:?}", e.pos);
                    assert!(wall_distance(&g.world.obstacles, e.pos, side, 0.4, 0.) > 0.39);
                }
            }
        }
    }

    #[test]
    fn npc_slash_uses_the_committed_melee_side() {
        let mut g = contact_arena();
        for id in ["pitaya", "vitoria"] {
            let hero = data().plants.iter().find(|h| h.id == id).unwrap();
            g.allies.clear();
            g.allies.push(Enemy {
                id: 23,
                hero: Some(hero),
                kind: id.into(),
                ally: true,
                hp: hero.hp,
                hp_max: hero.hp,
                ..Default::default()
            });
            for side in [false, true, false] {
                g.events.clear();
                g.allies[0].melee_side = side;
                g.bot_melee(Target::Ally(0), melee(id).unwrap());
                let slash = g.events.iter().find(|e| e.kind == "slash").unwrap();
                assert_eq!(slash.n, u32::from(side));
            }
        }
    }
}
