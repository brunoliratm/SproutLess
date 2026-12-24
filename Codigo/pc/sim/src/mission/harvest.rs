//! Each leg has a collection phase and a stand at the basket. The active
//! basket is a public objective. Its bell is audible, even if the player hides.
use super::*;

const LOAD: u32 = 5;
const HOLD: [f32; 3] = [7., 9., 11.];

impl Mission {
    pub fn harvest_letter(&self) -> char {
        letter(self.captured.min(2) as usize)
    }
    pub fn harvest_sealing(&self) -> bool {
        self.delivered >= (self.captured + 1) * LOAD
    }
    pub fn harvest_ready(&self) -> bool {
        self.delivered + self.carry >= (self.captured + 1) * LOAD
    }
    pub fn harvest_progress(&self) -> f32 {
        self.zones
            .get(self.captured as usize)
            .map_or(1., |z| z.progress)
    }
    pub(super) fn harvest_status(&self) -> String {
        if self.captured == 3 {
            return "3 cestos protegidos".into();
        }
        if self.harvest_sealing() {
            format!(
                "Cesto {}  ·  Defesa {}%",
                self.harvest_letter(),
                (self.harvest_progress() * 100.) as u32
            )
        } else {
            format!(
                "Cesto {}  {}/5  ·  Mochila  {}",
                self.harvest_letter(),
                self.delivered.saturating_sub(LOAD * self.captured),
                self.carry
            )
        }
    }
    pub(super) fn harvest_goal(&self) -> String {
        if self.captured == 3 {
            return "Colheita concluída".into();
        }
        if !self.harvest_sealing() {
            return if self.harvest_ready() {
                format!("Entregue no cesto {}", self.harvest_letter())
            } else {
                "Recolha as sementes".into()
            };
        }
        if !self.close {
            "Volte ao círculo".into()
        } else if self.blocked {
            "Expulse os zumbis".into()
        } else {
            "Proteja o cesto".into()
        }
    }
}

impl Game {
    pub(super) fn start_harvest(&mut self) {
        // Travel from one wing through the middle to the opposite side.
        // Keep the displayed order A, B, C whichever wing starts.
        if self.pick_index(2) == 1 {
            self.mission.zones.reverse();
            for (i, zone) in self.mission.zones.iter_mut().enumerate() {
                zone.letter = letter(i);
            }
        }
        self.core.pos = self.mission.zones[0].pos;
    }

    fn collect_harvest(&mut self) {
        if self.buried() || self.player.pos.y >= 2.4 {
            return;
        }
        let visible = |to: Vec3| visible_segment(&self.world.obstacles, self.eye(), to, 0.01);
        let can_deposit =
            dist(self.player.pos, self.core.pos) <= 2.65 && visible(self.core.pos + Vec3::Y * 0.9);
        for i in (0..self.drops.len()).rev() {
            if self.mission.harvest_ready() {
                break;
            }
            let seed = self.drops[i].pos;
            if dist(self.player.pos, seed) < 1.65
                && visible_segment(
                    &self.world.obstacles,
                    self.eye(),
                    seed + Vec3::Y * 0.52,
                    0.01,
                )
            {
                self.drops.swap_remove(i);
                self.mission.carry += 1;
                self.sound("seed", 1.);
            }
        }
        let load = self.mission.carry;
        if !can_deposit || load == 0 {
            return;
        }
        self.mission.delivered += load;
        self.mission.carry = 0;
        // Splitting a delivery cannot multiply healing. A full run pays
        // extra points, while an early deposit restores some health now.
        self.player.hp = (self.player.hp + 4. * load as f32).min(self.player.hp_max);
        self.award(120. * load as f32 + if load == LOAD { 150. } else { 0. });
        self.earn_surge(Target::Player, load as f32 * 3.);
        self.sound("clear", 1.);
        if self.mission.harvest_sealing() {
            self.drops.clear();
            // A committed group attacks together, then a breathing space.
            // Use the normal spawn search for each member, never the basket.
            self.mission.queue = match self.mission.captured {
                0 => &["escudo", "sprinter", "cuspidor"][..],
                1 => &["maquinista", "apicultor", "sprinter", "ninja"],
                _ => &["ferreiro", "medico", "sprinter", "bomba", "arqueiro"],
            }
            .iter()
            .map(|id| id.to_string())
            .collect();
            self.mission.spawn_in = 0.;
            self.mission.tick = 0.;
            self.notice(
                "Cesto cheio",
                "Defenda o círculo até completar a barra",
                1.8,
            );
        } else {
            self.notice("Entrega parcial", "+4 de vida por semente", 1.25);
        }
    }

    pub(super) fn update_harvest(&mut self, dt: f32, live: usize) {
        if self.mission.remaining <= 0. {
            self.finish(false, "O tempo da colheita acabou.");
            return;
        }
        let leg = self.mission.captured as usize;
        if !self.mission.harvest_sealing() {
            self.collect_harvest();
        }
        let defending = self.mission.harvest_sealing();
        if defending {
            let pos = self.core.pos;
            self.mission.close = !self.buried() && self.at_zone(self.player.pos, 1.8, pos);
            self.mission.blocked = self
                .enemies
                .iter()
                .any(|z| z.valid() && self.at_zone(z.pos, z.d.height, pos));
            self.mission.tick -= dt;
            if self.mission.tick <= 0. {
                self.noise(pos, 32., true);
                // The beacon attracts the horde but isn't a player's habit.
                self.noises.back_mut().unwrap().objective = true;
                self.mission.tick = 2.;
            }
            if self.mission.close && !self.mission.blocked {
                let zone = &mut self.mission.zones[leg];
                zone.progress = (zone.progress + dt / HOLD[leg]).min(1.);
                if zone.progress >= 1. {
                    zone.done = true;
                    self.mission.captured += 1;
                    self.mission.queue.clear();
                    self.award(400.);
                    self.sound("clear", 1.);
                    if leg + 1 == HOLD.len() {
                        self.finish(true, "Os três cestos estão a salvo!");
                        return;
                    }
                    self.core.pos = self.mission.zones[leg + 1].pos;
                    self.mission.close = false;
                    self.mission.spawn_in = 2.4;
                    self.notice(
                        "Cesto protegido",
                        &format!("Próxima entrega no cesto {}", self.mission.harvest_letter()),
                        2.,
                    );
                    return;
                }
            }
        }
        if self.mission.spawn_in <= 0. && live < 7 + 2 * leg {
            // Escalate with the player's progress instead of sending the
            // easiest enemies for most of a fast player's whole run.
            if !self.mission.queue.is_empty() {
                let id = self.mission.queue.remove(0);
                self.spawn(&id, false);
                let delay = if self.mission.queue.is_empty() {
                    1.7
                } else {
                    0.24
                };
                self.mission.spawn_in = delay * self.d.pace;
                return;
            }
            let pool = DECKS[(leg + 1 + usize::from(defending)).min(4)];
            let i = self.pick_index(pool.len());
            self.spawn(pool[i], false);
            let delay = if defending { 1.05 } else { 1.65 };
            self.mission.spawn_in = (delay - 0.15 * leg as f32) * self.d.pace;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Game {
        let mut g = Game::new(
            Config {
                mode: "colheita".into(),
                ..Default::default()
            },
            19,
        );
        g.world.obstacles.clear();
        g.enemies.clear();
        g.player.pos = g.core.pos;
        g.mission.spawn_in = 10.;
        g
    }

    #[test]
    fn harvest_pays_per_seed_and_seals_only_when_occupied_and_uncontested() {
        let mut g = fixture();
        let start = g.core.pos;
        g.player.hp = 45.;
        g.mission.carry = 1;
        g.collect_harvest();
        assert_eq!(g.player.hp, 49.);
        assert_eq!(g.mission.delivered, 1);
        for id in 0..6 {
            g.drops.push(Drop { id, pos: start });
        }
        g.collect_harvest();
        assert_eq!(g.player.hp, 65.);
        assert_eq!(g.mission.delivered, 5);
        assert!(g.drops.is_empty());
        assert!(g.mission.harvest_sealing());
        g.update_harvest(1., 12);
        let bar = g.mission.harvest_progress();
        assert!(bar > 0.);
        g.player.pos += Vec3::Z * 4.;
        g.update_harvest(1., 12);
        assert_eq!(bar, g.mission.harvest_progress());
        g.player.pos = start;
        g.add_enemy("sprinter", start + Vec3::X * 2.);
        g.update_harvest(1., 12);
        assert!(g.mission.blocked);
        assert_eq!(bar, g.mission.harvest_progress());
        g.world.obstacles.push(Obstacle {
            x: start.x + 1.,
            z: start.z,
            w: 0.2,
            d: 3.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        g.update_harvest(1., 12);
        assert!(!g.mission.blocked);
        assert!(g.mission.harvest_progress() > bar);
        g.update_harvest(6., 12);
        assert_eq!(g.mission.captured, 1);
        assert_eq!(g.mission.harvest_letter(), 'B');
        assert_ne!(g.core.pos, start);
        assert_eq!(g.mission.harvest_progress(), 0.);
        assert!(!g.mission.harvest_ready());
    }

    #[test]
    fn harvest_does_not_collect_or_bank_through_a_wall() {
        let mut g = fixture();
        let p = g.core.pos;
        g.drops.push(Drop { id: 10, pos: p });
        g.player.pos.x += 1.4;
        g.mission.carry = 1;
        g.world.obstacles.push(Obstacle {
            x: p.x + 0.7,
            z: p.z,
            w: 0.2,
            d: 3.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        g.collect_harvest();
        assert_eq!(g.mission.carry, 1);
        assert_eq!(g.mission.delivered, 0);
        assert_eq!(g.drops.len(), 1);
    }
}
