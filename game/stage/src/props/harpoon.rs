//! Otto's secondary spear has a physical head, a payout cable and a release.
//! The contact and duration are authoritative; these are render-time phases.
use super::*;
use broto_sim::space::{flat, visible_segment, wall_distance};
use broto_sim::Skin;
use shots::{clipped_end, safe_origin};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hook {
    Wall,
    Pull(u64),
}

struct Recall {
    at: f32,
    tip: Vec3,
    duration: f32,
}

pub(super) struct Harpoon {
    pub(super) anchor: Vec3,
    hook: Hook,
    started: f32,
    launch: f32,
    until: f32,
    last_tip: Vec3,
    last_source: Vec3,
    recall: Option<Recall>,
}

struct Flight {
    source: Vec3,
    tip: Vec3,
    slack: f32,
    impact: f32,
    launch: f32,
    time: f32,
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn body(g: &Game, id: u64) -> Option<Vec3> {
    if id == 0 {
        return (g.player.hp > 0. && g.player.down <= 0.).then_some(g.player.pos + Vec3::Y * 1.18);
    }
    g.allies
        .iter()
        .chain(&g.enemies)
        .find(|z| z.id == id && z.valid())
        .map(|z| z.center())
}

fn diver(g: &Game, id: u64) -> Option<(Vec3, Skin)> {
    if id == 0 {
        return (g.hero.id == "mergulhador" && g.player.hp > 0. && g.player.down <= 0.)
            .then_some((g.eye(), g.config.skin));
    }
    g.allies
        .iter()
        .chain(&g.enemies)
        .find(|z| z.id == id && z.kind == "mergulhador" && z.valid())
        .map(|z| (z.center(), z.skin))
}

fn wall_active(g: &Game, id: u64) -> bool {
    if id == 0 {
        g.player.tow_left > 0. && g.player.tow_target.is_some()
    } else {
        g.allies
            .iter()
            .chain(&g.enemies)
            .any(|z| z.id == id && z.tow_left > 0. && z.tow_target.is_some())
    }
}

impl Harpoon {
    fn new(hook: Hook, source: Vec3, anchor: Vec3, now: f32, duration: f32) -> Self {
        // The Q hit is immediate in the simulation. A quick visual release
        // is just a brief transition into the existing contact and tension.
        let launch = (source.distance(anchor) / 88.)
            .clamp(0.045, 0.13)
            .min(duration * 0.35);
        Self {
            anchor,
            hook,
            started: now,
            launch,
            until: now + duration,
            last_tip: source,
            last_source: source,
            recall: None,
        }
    }

    fn recover(hook: Hook, source: Vec3, anchor: Vec3, now: f32, remaining: f32) -> Self {
        // A snapshot can begin with an already attached cable. Do not play a
        // second launch or an impact while reconstructing that active load.
        let mut rope = Self::new(hook, source, anchor, now, remaining);
        rope.started -= rope.launch + 0.2;
        rope.last_tip = anchor;
        rope
    }

    fn sample(&mut self, g: &Game, owner: u64, source: Vec3, now: f32) -> Option<Flight> {
        let age = (now - self.started).max(0.);
        let target = match self.hook {
            Hook::Wall => Some(self.anchor),
            Hook::Pull(id) => body(g, id),
        };
        let active = g.over.is_none()
            && match self.hook {
                Hook::Wall => wall_active(g, owner),
                Hook::Pull(id) if owner == 0 => {
                    g.player.pull_left > 0. && g.player.pull_target == Some(id) && target.is_some()
                }
                Hook::Pull(_) => now < self.until && target.is_some(),
            };
        if !active && age >= self.launch && self.recall.is_none() {
            let tip = if self.last_tip.distance_squared(source) > 0.0025 {
                self.last_tip
            } else {
                target.unwrap_or(self.anchor)
            };
            let duration = (tip.distance(source) / 35.).clamp(0.11, 0.24);
            self.recall = Some(Recall {
                at: now,
                tip,
                duration,
            });
        }
        let (desired, slack) = if let Some(recall) = &self.recall {
            let u = ((now - recall.at) / recall.duration).clamp(0., 1.);
            if u >= 1. {
                return None;
            }
            (
                recall.tip.lerp(source, smooth(u)),
                0.10 + 0.23 * (u * std::f32::consts::PI).sin(),
            )
        } else {
            let anchor = target.unwrap_or(self.anchor);
            let u = (age / self.launch.max(0.001)).clamp(0., 1.);
            // The nose first emerges directly from the muzzle. The shaft
            // and cable subsequently grow only as actual space opens up.
            let emergence = (0.13 / source.distance(anchor).max(0.13)).min(1.);
            let progress = emergence + (1. - emergence) * u;
            let arc = 0.045 * 4. * u * (1. - u);
            (
                source.lerp(anchor, progress) + Vec3::Y * arc,
                0.035 + 0.12 * (u * std::f32::consts::PI).sin(),
            )
        };
        let tip = clipped_end(g, source, desired);
        self.last_tip = tip;
        self.last_source = source;
        let impact = if self.recall.is_none() && age >= self.launch && tip.distance(desired) < 0.045
        {
            (1. - (age - self.launch) / 0.16).clamp(0., 1.).powi(2)
        } else {
            0.
        };
        Some(Flight {
            source,
            tip,
            slack,
            impact,
            launch: (1. - age / 0.075).clamp(0., 1.),
            time: now,
        })
    }
}

impl Props {
    pub(super) fn harpoon_event(&mut self, g: &Game, event: &Event, muzzle: Vec3) -> bool {
        if event.kind != "beam" {
            return false;
        }
        let explicit = matches!(event.style.as_str(), "tether_wall" | "tether_pull");
        let owner = if explicit {
            event.actor.or_else(|| event.gun.then_some(0))
        } else {
            // Compatibility with an already-active cable produced by the
            // old sniper cue; primary rays remain independent of the Q.
            Self::cable_owner(g, event)
        };
        let Some(owner) = owner else {
            return explicit;
        };
        let hook = if event.style == "tether_pull" {
            Hook::Pull(event.id)
        } else if !explicit && owner == 0 && g.player.pull_left > 0. && g.player.tow_left <= 0. {
            g.player.pull_target.map(Hook::Pull).unwrap_or(Hook::Wall)
        } else {
            Hook::Wall
        };
        let duration = if event.duration.is_finite() && event.duration > 0. {
            event.duration.clamp(0.08, 3.)
        } else if owner == 0 {
            g.cable_remaining().max(0.48)
        } else {
            broto_sim::TOW_SECONDS
        };
        let source = self.weapon_origin(g, Some(owner), event.a, event.b, muzzle);
        self.harpoons.insert(
            owner,
            Harpoon::new(hook, source, event.b, g.scene_time(), duration),
        );
        true
    }

    fn recover_harpoons(&mut self, g: &Game, muzzle: Vec3) {
        let now = g.scene_time();
        if let Some(anchor) = g.cable_point() {
            if !self.harpoons.contains_key(&0) {
                let hook = if g.player.tow_left > 0. {
                    Hook::Wall
                } else {
                    g.player.pull_target.map(Hook::Pull).unwrap_or(Hook::Wall)
                };
                let source = safe_origin(g, g.eye(), muzzle, g.eye());
                self.harpoons.insert(
                    0,
                    Harpoon::recover(hook, source, anchor, now, g.cable_remaining()),
                );
            }
        }
        // The contact is reconstructed only for a late snapshot with an
        // already moving tower. Normal shots keep the exact event contact.
        for z in g
            .allies
            .iter()
            .chain(&g.enemies)
            .filter(|z| z.kind == "mergulhador" && z.valid() && z.tow_left > 0.)
        {
            let Some(target) = z.tow_target else { continue };
            if self.harpoons.contains_key(&z.id) {
                continue;
            }
            let direction = flat(target - z.pos).normalize_or_zero();
            if direction == Vec3::ZERO {
                continue;
            }
            let eye = z.pos + Vec3::Y * (z.d.height * 0.81);
            let reach = wall_distance(&g.world.obstacles, eye, direction, 14., 0.);
            let anchor = if reach < 13.99 {
                eye + direction * reach
            } else {
                target + direction * 0.75 + Vec3::Y * (eye.y - z.pos.y)
            };
            let source = self.muzzle(z.id).unwrap_or(z.center());
            self.harpoons.insert(
                z.id,
                Harpoon::recover(Hook::Wall, source, anchor, now, z.tow_left),
            );
        }
    }

    /// Useful for the launcher pose while a detached spear is in flight or
    /// returning. The release frame itself is additionally identified by the event.
    pub fn tether_rendering(&self, owner: u64) -> bool {
        self.harpoons.contains_key(&owner)
    }

    pub(super) fn draw_harpoons(
        &mut self,
        draw: &mut DrawList,
        g: &Game,
        muzzle: Vec3,
        reduced: bool,
    ) {
        self.recover_harpoons(g, muzzle);
        let now = g.scene_time();
        let sockets = &self.muzzles;
        let previous = &self.previous_muzzles;
        self.harpoons.retain(|owner, hook| {
            let Some((physical, skin)) = diver(g, *owner) else {
                return false;
            };
            let candidate = if *owner == 0 {
                muzzle
            } else {
                sockets
                    .get(owner)
                    .copied()
                    .or_else(|| previous.get(owner).copied())
                    .unwrap_or(hook.last_source)
            };
            let candidate = if candidate.distance_squared(physical) < 6.25 {
                candidate
            } else {
                physical
            };
            let source = safe_origin(g, physical, candidate, physical);
            let Some(flight) = hook.sample(g, *owner, source, now) else {
                return false;
            };
            draw.harpoon(g, flight, *owner == 0, reduced, skin);
            true
        });
    }
}

impl DrawList {
    fn spear_segment(
        &mut self,
        mesh: usize,
        a: Vec3,
        b: Vec3,
        radius: f32,
        tone: &str,
        opacity: f32,
    ) {
        let delta = b - a;
        let len = delta.length();
        if len < 0.008 || radius < 0.001 {
            return;
        }
        self.add(
            mesh,
            (a + b) * 0.5,
            v(radius, len, radius),
            color(tone),
            Quat::from_rotation_arc(Vec3::Y, delta / len),
            opacity,
        );
    }

    /// Show only the part of the spear that is outside the launcher. A
    /// rigid pair of flukes is swept rearwards and the rope joins the shaft.
    fn spear(
        &mut self,
        g: &Game,
        source: Vec3,
        tip: Vec3,
        first_person: bool,
        abyss: bool,
    ) -> Vec3 {
        let delta = tip - source;
        let distance = delta.length();
        if distance < 0.008 {
            return source;
        }
        let axis = delta / distance;
        let side = axis.cross(Vec3::Y).normalize_or(Vec3::X);
        let scale = if first_person { 0.80 } else { 1. };
        let visible = distance.min(0.67 * scale);
        let at = |length: f32| tip - axis * (length * scale).min(visible);
        let rear = tip - axis * visible;
        let nose = (visible / (0.23 * scale)).min(1.);
        let shaft = if abyss { "#184863" } else { "#344e55" };
        let point = if abyss { "#6cffff" } else { "#c8e5e5" };
        let edge = if abyss { "#36cfed" } else { "#81b1bd" };
        self.spear_segment(TUBE, rear, at(0.18), 0.026 * scale, shaft, 0.98);
        self.spear_segment(TUBE, at(0.58), at(0.35), 0.033 * scale, "#ad793c", 0.98);
        for seat in [0.60, 0.42, 0.30] {
            if visible > seat * scale {
                self.spear_segment(
                    TUBE,
                    at(seat),
                    at(seat - 0.026),
                    0.042 * scale,
                    "#e0b66b",
                    0.98,
                );
            }
        }
        self.spear_segment(CONE, at(0.23), tip, 0.077 * scale * nose, point, 0.98);
        self.spear_segment(
            CONE,
            at(0.245),
            at(0.045),
            0.049 * scale * nose,
            "#65949d",
            0.95,
        );
        let fluke = smooth((visible / scale - 0.23) / 0.13);
        if fluke > 0.01 {
            for s in [-1., 1.] {
                let hinge = at(0.14);
                let barb = clipped_end(g, hinge, at(0.32) + side * (s * 0.13 * scale * fluke));
                self.spear_segment(CONE, hinge, barb, 0.045 * scale * fluke, edge, 0.98);
                self.spear_segment(TUBE, hinge, barb, 0.009 * scale * fluke, "#e5d9aa", 0.94);
            }
        }
        rear
    }

    fn rope(
        &mut self,
        g: &Game,
        flight: &Flight,
        rear: Vec3,
        first_person: bool,
        reduced: bool,
        abyss: bool,
    ) {
        let Flight {
            source,
            time,
            slack,
            ..
        } = *flight;
        let (braid, thread) = if abyss {
            (["#214565", "#12324d"], "#69faff")
        } else {
            (["#725038", "#58453a"], "#f2d499")
        };
        let delta = rear - source;
        let distance = delta.length();
        if distance < 0.025 {
            return;
        }
        let side = delta.cross(Vec3::Y).normalize_or(Vec3::X);
        let sag = (slack * (0.40 + distance * 0.08)).min(0.36);
        let mid = source.lerp(rear, 0.5) - Vec3::Y * sag;
        let sag = if visible_segment(&g.world.obstacles, source, mid, 0.)
            && visible_segment(&g.world.obstacles, mid, rear, 0.)
        {
            sag
        } else {
            0.
        };
        let steps = if reduced {
            (distance / 1.4).ceil().clamp(4., 12.) as usize
        } else {
            (distance / 0.85).ceil().clamp(5., 24.) as usize
        };
        let radius = if first_person { 0.010 } else { 0.025 };
        let mut from = source;
        for i in 1..=steps {
            let u = i as f32 / steps as f32;
            let wobble = if reduced {
                0.
            } else {
                (time * 14. - u * TAU * 2.).sin() * sag * 0.12
            };
            let point =
                source.lerp(rear, u) + (-Vec3::Y * sag + side * wobble) * (4. * u * (1. - u));
            let end = clipped_end(g, from, point);
            self.spear_segment(
                TUBE,
                from,
                end,
                radius,
                braid[i % 2],
                0.94,
            );
            // A narrow contrasting fibre runs over the dark, lit cord.
            let offset = Vec3::Y * (radius * 0.64);
            let first = self.0.len();
            let shine = clipped_end(g, from + offset, end + offset);
            self.shot_line(from + offset, shine, radius * 0.31, color(thread), 0.66);
            self.mark_emitters(first, !first_person);
            if end.distance_squared(point) > 0.0004 {
                break;
            }
            from = point;
        }
    }

    fn harpoon(&mut self, g: &Game, flight: Flight, first_person: bool, reduced: bool, skin: Skin) {
        let Flight {
            source,
            tip,
            impact,
            launch,
            ..
        } = flight;
        let abyss = skin == Skin::Abyss;
        let rear = self.spear(g, source, tip, first_person, abyss);
        self.rope(g, &flight, rear, first_person, reduced, abyss);
        let axis = (tip - source).normalize_or(Vec3::Z);
        if launch > 0. {
            let first = self.0.len();
            self.fade(
                LIGHT,
                source + axis * 0.025,
                Vec3::splat(0.043 * launch),
                color("#ffe3a8"),
                launch * 0.75,
            );
            self.mark_emitters(first, !first_person);
        }
        if impact > 0. {
            let size = 0.09 + 0.18 * (1. - impact);
            self.add(
                RING,
                tip - axis * 0.028,
                v(size, 1., size),
                color("#bee8e1"),
                Quat::from_rotation_arc(Vec3::Y, axis),
                impact * 0.67,
            );
            self.fade(
                GLOW,
                tip - axis * 0.028,
                Vec3::splat(0.13),
                color("#ffe3aa"),
                impact * 0.31,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broto_sim::{Config, Obstacle};

    fn arena() -> Game {
        let mut g = Game::new(
            Config {
                mode: "treino".into(),
                side: "zombie".into(),
                fighter: "mergulhador".into(),
                ..Default::default()
            },
            44,
        );
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.allies.clear();
        g.enemies.clear();
        g.player.pos = Vec3::ZERO;
        g.player.hp = g.player.hp_max;
        g.time = 12.;
        g
    }

    #[test]
    fn wall_spear_pays_out_from_the_muzzle_then_recalls_after_tow_ends() {
        let mut g = arena();
        let mouth = v(0.28, 1.2, 0.44);
        let contact = v(0., 1.7, 6.5);
        g.player.tow_target = Some(Vec3::Z * 4.);
        g.player.tow_anchor = Some(contact);
        g.player.tow_left = 0.6;
        let e = Event {
            kind: "beam".into(),
            style: "tether_wall".into(),
            actor: Some(0),
            a: g.eye(),
            b: contact,
            duration: 0.6,
            ..Default::default()
        };
        let mut props = Props::new();
        props.event(&g, &e, mouth);
        assert!(props.effects.is_empty());
        assert!(props.tether_rendering(0));
        let hook = props.harpoons.get_mut(&0).unwrap();
        let at = g.scene_time();
        let launch = hook.sample(&g, 0, mouth, at).unwrap();
        assert!(launch.tip.distance(mouth) < 0.16 && launch.tip.distance(mouth) > 0.08);
        let mut draw = DrawList(Vec::new());
        draw.harpoon(&g, launch, true, false, Skin::Original);
        assert!(draw.0.iter().any(|i| i.mesh == CONE));
        let attached = hook.sample(&g, 0, mouth, at + 0.16).unwrap();
        assert!(attached.tip.distance(contact) < 0.002);
        let moved = mouth + Vec3::Z * 2.;
        assert!(
            hook.sample(&g, 0, moved, at + 0.4)
                .unwrap()
                .tip
                .distance(contact)
                < 0.002
        );
        g.player.tow_left = 0.;
        let release = hook.sample(&g, 0, moved, at + 0.6).unwrap();
        let back = hook.sample(&g, 0, moved, at + 0.67).unwrap();
        assert!(back.tip.distance(moved) < release.tip.distance(moved));
        assert!(hook.sample(&g, 0, moved, at + 0.86).is_none());
    }

    #[test]
    fn detached_harpoon_uses_its_owners_skin_without_moving_the_tip_or_cable() {
        let mut g = arena();
        let i = g.add_enemy("mergulhador", Vec3::Z * 8.);
        g.enemies[i].id = 71;
        g.enemies[i].skin = Skin::Abyss;
        let draw = |owner| {
            let (_, skin) = diver(&g, owner).unwrap();
            let mut parts = DrawList(Vec::new());
            let flight = Flight {
                source: Vec3::Y,
                tip: Vec3::Y + Vec3::Z * 4.,
                slack: 0.15,
                impact: 0.,
                launch: 0.,
                time: 1.,
            };
            parts.harpoon(&g, flight, false, false, skin);
            parts.0
        };
        let plain = draw(0);
        let dressed = draw(71);
        assert_eq!(plain.len(), dressed.len());
        assert!(dressed.iter().any(|s| s.color == color("#6cffff")));
        assert!(dressed.iter().any(|s| s.color == color("#214565")));
        assert!(plain.iter().any(|s| s.color == color("#c8e5e5")));
        for (a, b) in plain.iter().zip(dressed) {
            assert_eq!(a.mesh, b.mesh);
            assert_eq!(a.transform, b.transform);
        }
    }

    #[test]
    fn remote_pull_tracks_the_real_target_and_primary_never_creates_a_cable() {
        let mut g = arena();
        let i = g.add_enemy("mergulhador", Vec3::Z * 8.);
        let z = &mut g.enemies[i];
        z.id = 71;
        let source = z.center();
        let mouth = source - Vec3::Z * 0.4;
        let event = Event {
            kind: "beam".into(),
            style: "tether_pull".into(),
            actor: Some(71),
            id: 0,
            a: source,
            b: g.player.pos + Vec3::Y * 1.18,
            duration: 0.48,
            ..Default::default()
        };
        let mut props = Props::new();
        props.set_muzzle(71, mouth);
        props.event(&g, &event, g.eye());
        assert!(props.effects.is_empty());
        let t = g.scene_time();
        g.player.pos += Vec3::Z * 2.;
        let hook = props.harpoons.get_mut(&71).unwrap();
        let flight = hook.sample(&g, 71, mouth, t + 0.20).unwrap();
        assert!(flight.tip.distance(g.player.pos + Vec3::Y * 1.18) < 0.002);
        assert!(hook.sample(&g, 71, mouth, t + 0.50).is_some());
        assert!(hook.sample(&g, 71, mouth, t + 0.80).is_none());
        props.harpoons.clear();
        let primary = Event {
            style: "harpoon".into(),
            id: 0,
            ..event
        };
        props.event(&g, &primary, g.eye());
        assert!(props.harpoons.is_empty());
        assert_eq!(props.effects.len(), 1);
    }

    #[test]
    fn the_spear_and_payoff_do_not_continue_through_cover() {
        let mut g = arena();
        let source = v(0., 1.3, 0.);
        let contact = v(0., 1.5, 5.);
        let t = g.scene_time();
        g.player.tow_target = Some(Vec3::Z * 3.);
        g.player.tow_left = 0.6;
        let mut harpoon = Harpoon::new(Hook::Wall, source, contact, t, 0.6);
        g.world.obstacles.push(Obstacle {
            shape: 0,
            x: 0.,
            z: 2.,
            w: 4.,
            d: 0.2,
            base: 0.,
            h: 4.,
        });
        let flight = harpoon.sample(&g, 0, source, t + 0.20).unwrap();
        assert!(flight.tip.z < 2.01 && flight.impact == 0.);
        let mut draw = DrawList(Vec::new());
        draw.harpoon(&g, flight, false, false, Skin::Original);
        assert!(draw.0.iter().any(|i| i.mesh == TUBE));
        assert!(draw.0.iter().all(|i| i.transform.w_axis.z < 2.02));
    }
}
