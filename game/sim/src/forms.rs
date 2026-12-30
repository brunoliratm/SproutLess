//! Persistent equipment, boss stages and the temporary underground stance.
use super::*;

pub const TUNNEL_SECONDS: f32 = 4.;
pub const TUNNEL_EXIT_SECONDS: f32 = 0.23;
pub const TUNNEL_RETURN_WINDOW: f32 = 3.;
pub(crate) const TUNNEL_SPEED: f32 = 1.8;
const TUNNEL_EXIT_REACH: f32 = 1.2;
pub(crate) const SHELL_SPEED: f32 = 0.7;
pub(crate) const SHELL_DAMAGE: f32 = 0.65;

/// The authoritative player records the traversed feet positions. The route is
/// local simulation state; only the remaining window needs to reach a client HUD.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct TunnelTrace {
    #[serde(skip)]
    route: Vec<Vec3>,
    #[serde(skip)]
    recording: bool,
    returning: bool,
    pub(crate) window: f32,
}

impl TunnelTrace {
    fn record(&mut self, pos: Vec3) {
        if self
            .route
            .last()
            .is_none_or(|p| p.distance_squared(pos) > 0.0001)
        {
            self.route.push(pos);
        }
    }
}

impl Enemy {
    pub fn buried(&self) -> bool {
        self.kind == "dioneia" && self.bonus_time > 0. && self.hp > 0.
    }

    pub fn armored(&self) -> bool {
        self.form == 1 && self.kind == "cacau"
    }

    pub fn stage_name(&self) -> &'static str {
        let phases = match self.kind.as_str() {
            "almirante" => ["Comando", "Bombardeio", "Cerco naval"],
            "sucata" => ["Impacto", "Duplo impacto", "Reator aberto"],
            "matriarca" => ["Vidro", "Coroa de gelo", "Ametista"],
            "faroleiro" => ["Sinal", "Feixe de luz", "Varredura"],
            _ => return "",
        };
        phases[self.form.min(2) as usize]
    }
}

impl Game {
    pub fn buried(&self) -> bool {
        self.hero.id == "dioneia" && (self.player.bonus_time > 0. || self.player.trace.returning)
    }

    pub fn armored(&self) -> bool {
        self.hero.id == "cacau" && self.player.alternate
    }

    pub fn weapon_name(&self) -> &str {
        match (self.hero.id.as_str(), self.player.alternate) {
            ("maquinista", true) => "Rifle de rebites",
            ("cacau", true) => "Rajada de grãos",
            _ => &self.hero.weapon,
        }
    }

    pub fn power_name(&self) -> &str {
        if self.returning() {
            return "Voltando à entrada";
        }
        if self.buried() {
            return "Emergir";
        }
        if self.return_window() > 0. {
            return "Voltar à entrada";
        }
        if let Some(action) = self.repeat_name() {
            return action;
        }
        match (self.hero.id.as_str(), self.player.alternate) {
            ("maquinista", true) => "Voltar à caldeira",
            ("cacau", true) => "Abrir couraça",
            _ => &self.hero.skill,
        }
    }

    pub fn weapon_text(&self) -> &str {
        match (self.hero.id.as_str(), self.player.alternate) {
            ("maquinista", true) => "Dispara um rebite preciso por vez. Dano pleno até 25 m.",
            ("cacau", true) => "Três grãos por rajada. A couraça reduz em 35% o dano recebido e em 30% a velocidade.",
            _ => &self.hero.text,
        }
    }

    pub fn power_text(&self) -> &str {
        if self.returning() {
            return "Refaz o caminho percorrido por baixo da terra.";
        }
        if self.buried() {
            return "Saia do túnel aqui e volte à visão em primeira pessoa.";
        }
        if self.return_window() > 0. {
            return "Volte pelo caminho percorrido antes de atacar ou perder a janela.";
        }
        if let Some(action) = self.repeat_name() {
            return match self.hero.id.as_str() {
                "abacaxi" => "Puxe os espinhos de volta e acerte quem ficou no caminho.",
                "lirio" => "Mire no chão para ligar o segundo broto ao primeiro.",
                "cebola" => "Consuma a última camada para soltar a nuvem agora.",
                "milho" => "Levante a espiga e volte a se mover e a disparar em rajadas.",
                "mergulhador" => "Solte o cabo para pousar antes do fim da curva.",
                "ferreiro" => "Interrompa a investida e recupere o equilíbrio.",
                "cuspidor" => "Beba o lodo para recuperar vida.",
                "roqueiro" => "Encerre o ritmo para curar você e os aliados próximos.",
                _ => action,
            };
        }
        match (self.hero.id.as_str(), self.player.alternate) {
            ("maquinista", true) => "Volte à caldeira. Com duas marcas de pressão, o vapor dá um passo à frente. A munição é compartilhada.",
            ("cacau", true) => "Abra a couraça. O calor dos impactos frontais vira uma rajada que empurra os rivais à frente. Você perde a proteção.",
            _ => &self.hero.power,
        }
    }

    pub(crate) fn advance_boss(&mut self, index: usize) {
        let z = &mut self.enemies[index];
        // Healing from another NPC never replays an earlier stage. A single
        // strong hit may cross both marks, producing a single transition.
        let next = if z.hp <= z.hp_max / 3. {
            2
        } else if z.hp <= z.hp_max * (2. / 3.) {
            1
        } else {
            0
        };
        if next <= z.form || z.hp <= 0. {
            return;
        }
        z.form = next;
        z.special = 1.;
        z.show_hp = 3.;
        z.ability = 1.3;
        let at = z.center();
        let color = match z.kind.as_str() {
            "matriarca" => "#d187ff",
            "faroleiro" => "#58ffed",
            "almirante" => "#ffce59",
            _ => "#ff7034",
        };
        let label = format!("{}   ·   {}", z.d.name, z.stage_name());
        self.npc_sound(Target::Enemy(index), "boss_phase", 1., None);
        self.ring(at, 2.3, color);
        self.burst(at, 19, color);
        self.tip(&label);
    }

    pub(crate) fn toggle_equipment(&mut self) {
        let p = &mut self.player;
        p.alternate = !p.alternate;
        p.rhythm = 0;
        p.spin = 0.;
        p.burst = 0;
        // Never skip a previous shot's recovery, refill or cancel a reload.
        p.next_shot = p.next_shot.max(0.29);
        let pos = p.pos;
        self.sound(
            if self.hero.id == "cacau" {
                "shell"
            } else {
                "pressure"
            },
            0.88,
        );
        self.ring(pos + Vec3::Y * 0.55, 1.15, &self.hero.color);
        self.finish_switch(Target::Player);
    }

    pub(crate) fn enter_tunnel(&mut self) {
        self.player.trace = TunnelTrace {
            route: vec![self.player.pos],
            recording: true,
            ..Default::default()
        };
        self.begin_burrow(TUNNEL_SECONDS);
    }

    fn begin_burrow(&mut self, seconds: f32) {
        let p = &mut self.player;
        p.bonus_time = seconds;
        p.swing = Swing::default();
        p.sprint = 0.;
        p.aim = 0.;
        p.slow = 0.;
        p.conditions.clear_movement();
        p.kick = 0.;
        self.lose_contact(Target::Player);
        self.sound("dig", 0.88);
        self.tunnel_dirt(self.player.pos);
    }

    fn tunnel_occupied(&self, pos: Vec3) -> bool {
        let overlaps = |z: &Enemy| {
            z.valid()
                && z.pos.y < pos.y + 1.8
                && pos.y < z.pos.y + z.hit_height()
                && space::dist(pos, z.pos) < PLAYER_RADIUS + z.d.radius
        };
        self.allies.iter().any(overlaps)
            || self.enemies.iter().enumerate().any(|(i, z)| {
                !z.hidden()
                    && overlaps(z)
                    && !self.sheltered(z.pos, false)
                    && self.body_in_sight(self.eye(), Target::Enemy(i))
            })
    }

    fn clear_tunnel_exit(&mut self) {
        let p = &self.player;
        let from = p.pos;
        if !p.grounded || !self.tunnel_occupied(from) {
            return;
        }
        let safe = |to: Vec3| {
            let mut end = from;
            self.world
                .move_player(&mut end, to - from, self.base_index(false));
            end.distance_squared(to) < 0.00001
                && (to.y - self.world.support_below(to, PLAYER_RADIUS, to.y)).abs() < 0.003
                && self.world.can_stand(to, PLAYER_RADIUS)
                && space::clear_path_body(
                    &self.world.obstacles,
                    from,
                    to,
                    PLAYER_RADIUS,
                    from.y,
                    1.8,
                )
                && !self.tunnel_occupied(to)
        };

        // Back up along the actual approach. Remove the occupied tail so a
        // second press doesn't first send the player back under that body.
        if p.trace.recording {
            let mut previous = from;
            let mut walked = 0.;
            for (i, &to) in p.trace.route.iter().enumerate().rev() {
                walked += previous.distance(to);
                if walked > TUNNEL_EXIT_REACH || (to.y - from.y).abs() > 0.003 {
                    break;
                }
                if safe(to) {
                    self.player.pos = to;
                    self.player.trace.route.truncate(i + 1);
                    return;
                }
                previous = to;
            }
        }

        // A stationary dig or a completed return may have no samples left.
        // Try the closest ring first, starting opposite the last movement.
        let back = -space::flat(p.velocity);
        let yaw = if back.length_squared() > 0.0001 {
            back.x.atan2(-back.z)
        } else {
            p.yaw + std::f32::consts::PI
        };
        for step in 1..=10 {
            let radius = TUNNEL_EXIT_REACH * step as f32 / 10.;
            for i in 0..12 {
                let angle = yaw + i as f32 * std::f32::consts::TAU / 12.;
                let to = from + space::direction(angle, 0.) * radius;
                if safe(to) {
                    self.player.pos = to;
                    return;
                }
            }
        }
    }

    pub(crate) fn leave_tunnel(&mut self) {
        self.clear_tunnel_exit();
        let p = &mut self.player;
        if p.trace.recording && !p.trace.returning {
            p.trace.record(p.pos);
            p.trace.recording = false;
            p.trace.window = TUNNEL_RETURN_WINDOW;
        } else if p.trace.returning {
            p.trace = TunnelTrace::default();
        }
        self.player.bonus_time = 0.;
        // Restore first-person sight before the jaws can close.
        self.player.next_shot = self.player.next_shot.max(TUNNEL_EXIT_SECONDS);
        self.player.skill = 0.;
        self.tunnel_dirt(self.player.pos);
        self.noise(self.player.pos, 10., true);
        self.sound("emerge", 0.95);
    }

    pub fn return_window(&self) -> f32 {
        let p = &self.player;
        if self.hero.id == "dioneia" && p.hp > 0. && p.down <= 0. && !self.buried() {
            p.trace.window
        } else {
            0.
        }
    }

    pub fn returning(&self) -> bool {
        self.hero.id == "dioneia" && self.player.trace.returning
    }

    pub(crate) fn tick_trace(&mut self, dt: f32, attack: bool) {
        if self.hero.id != "dioneia" {
            return;
        }
        let p = &mut self.player;
        if p.hp <= 0. || p.down > 0. || self.over.is_some() {
            p.trace = TunnelTrace::default();
        } else if p.trace.recording {
            p.trace.record(p.pos);
        } else if p.trace.window > 0. {
            if attack {
                p.trace = TunnelTrace::default();
            } else {
                p.trace.window = (p.trace.window - dt).max(0.);
                if p.trace.window == 0. {
                    p.trace = TunnelTrace::default();
                } else {
                    // Keep the real horizontal path to the tunnel mouth. A
                    // jump changes the actor's height, not the tunnel's floor.
                    // Keep the departure level until the feet land again.
                    let pos = if p.grounded {
                        p.pos
                    } else {
                        p.trace
                            .route
                            .last()
                            .map_or(p.pos, |last| p.pos.with_y(last.y))
                    };
                    p.trace.record(pos);
                }
            }
        }
    }

    pub(crate) fn start_return(&mut self) {
        if self.return_window() <= 0. || self.returning() || !self.player.grounded {
            return;
        }
        let p = &mut self.player;
        if p.trace.route.is_empty() {
            // A presentation-only replicated window is not a route.
            return;
        }
        p.trace.record(p.pos);
        let distance: f32 = p
            .trace
            .route
            .windows(2)
            .map(|w| space::dist(w[0], w[1]))
            .sum();
        p.trace.window = 0.;
        p.trace.returning = true;
        p.trace.recording = false;
        let seconds = distance / (p.speed * TUNNEL_SPEED).max(0.1) + 0.3;
        self.begin_burrow(seconds);
    }

    pub(crate) fn advance_return(&mut self, dt: f32) {
        if !self.returning() {
            return;
        }
        let enemy_base = self.base_index(false);
        let p = &mut self.player;
        let from = p.pos;
        let entrance = p.trace.route.first().copied();
        let mut budget = dt * p.speed * TUNNEL_SPEED;
        let mut blocked = false;
        while let Some(&target) = p.trace.route.last() {
            let delta = space::flat(target - p.pos);
            let distance = delta.length();
            if distance < 0.004 {
                if (target.y - p.pos.y).abs() > 0.30 {
                    blocked = true;
                    break;
                }
                p.trace.route.pop();
                continue;
            }
            if budget <= 0.0001 {
                break;
            }
            let travel = budget.min(distance);
            let step = delta * (travel / distance);
            let expected = p.pos + step;
            let previous = p.pos;
            self.world
                .move_player_step(&mut p.pos, step, enemy_base, p.grounded);
            budget -= travel;
            let floor = self.world.support_below(p.pos, PLAYER_RADIUS, p.pos.y);
            if !self.world.can_stand_height(p.pos, PLAYER_RADIUS, 1.8) || p.pos.y > floor + 0.003 {
                // Never float off an edge or descend into another floor.
                // Authored stairs are already handled by move_player_step.
                p.pos = previous;
                blocked = true;
                break;
            }
            if space::dist(p.pos, expected) > 0.008 {
                blocked = true;
                break;
            }
        }
        // Stop at the last clear step before an occupied entrance. Bodies
        // elsewhere on the route still let the buried player pass through.
        if !blocked
            && entrance.is_some_and(|to| {
                from.distance(to) <= TUNNEL_EXIT_REACH
                    && self.tunnel_occupied(to)
                    && self.tunnel_occupied(self.player.pos)
                    && !self.tunnel_occupied(from)
            })
        {
            self.player.pos = from;
            blocked = true;
        }
        let p = &mut self.player;
        p.grounded = p.pos.y <= self.world.support_below(p.pos, PLAYER_RADIUS, p.pos.y) + 0.003;
        if p.grounded {
            p.vy = 0.;
        }
        p.velocity = (p.pos - from) / dt.max(0.0001);
        p.move_amount = (space::flat(p.velocity).length() / (p.speed * TUNNEL_SPEED)).min(1.);
        p.sprint = 0.;
        p.aim = 0.;
        p.impulse = Impulse::default();
        if blocked || p.trace.route.is_empty() {
            self.leave_tunnel();
        }
    }

    pub(crate) fn tunnel_dirt(&mut self, pos: Vec3) {
        let foot = pos + Vec3::Y * 0.12;
        self.burst(foot, 10, "#9d632e");
        self.burst(foot, 5, "#95d838");
        self.ring(foot, 1.05, "#ffc569");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tunnel() -> Game {
        let mut g = Game::new(
            Config {
                plant: "dioneia".into(),
                mode: "treino".into(),
                ..Default::default()
            },
            61,
        );
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.world.bases = None;
        g.enemies.clear();
        g.allies.clear();
        g.player.pos = Vec3::ZERO;
        g.player.grounded = true;
        g
    }

    #[test]
    fn occupied_exit_retraces_only_the_last_steps_and_keeps_the_return() {
        let mut g = tunnel();
        g.enter_tunnel();
        for i in 1..=20 {
            g.player.pos = Vec3::NEG_Z * (i as f32 * 0.15);
            g.tick_trace(1. / 60., false);
        }
        let end = g.player.pos;
        let index = g.add_enemy("marujo", end);
        let gap = PLAYER_RADIUS + g.enemies[index].d.radius;
        g.leave_tunnel();
        assert!((gap..gap + 0.16).contains(&(g.player.pos.z - end.z)));
        assert_eq!(g.player.pos.x, 0.);
        assert_eq!(g.enemies[index].pos, end);
        assert_eq!(g.return_window(), TUNNEL_RETURN_WINDOW);
        assert_eq!(g.player.next_shot, TUNNEL_EXIT_SECONDS);

        let mut mate = g.enemies.remove(index);
        mate.ally = true;
        mate.pos = Vec3::ZERO;
        g.allies.push(mate);
        g.start_return();
        for _ in 0..60 {
            let from = g.player.pos;
            g.advance_return(1. / 60.);
            assert!(g.player.pos.z >= from.z);
            if !g.returning() {
                break;
            }
        }
        assert!(!g.buried());
        assert!((gap..gap + 0.16).contains(&-g.player.pos.z));
        assert_eq!(g.allies[0].pos, Vec3::ZERO);
        assert_eq!(g.return_window(), 0.);
    }

    #[test]
    fn tunnel_exit_ignores_hidden_buried_and_dead_bodies() {
        let mut g = tunnel();
        g.enter_tunnel();
        g.player.pos = Vec3::X;
        let i = g.add_enemy("marujo", g.player.pos);
        g.enemies[i].kind = "pitaya".into();
        g.enemies[i].bonus_time = 1.;
        let j = g.add_enemy("marujo", g.player.pos);
        g.enemies[j].kind = "dioneia".into();
        g.enemies[j].bonus_time = 1.;
        let k = g.add_enemy("marujo", g.player.pos);
        g.enemies[k].hp = 0.;
        g.leave_tunnel();
        assert_eq!(g.player.pos, Vec3::X);
    }

    #[test]
    fn stationary_tunnel_exit_uses_free_space_on_this_side_of_a_wall() {
        let mut g = tunnel();
        g.enter_tunnel();
        g.add_enemy("marujo", Vec3::ZERO);
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 0.4,
            w: 4.,
            d: 0.1,
            h: 2.,
            base: 0.,
            shape: 0,
        });
        g.leave_tunnel();
        assert!(g.player.pos.z < 0.1);
        assert!(g.world.can_stand(g.player.pos, PLAYER_RADIUS));
        assert!(g.player.pos.length() >= PLAYER_RADIUS + g.enemies[0].d.radius);
    }

    #[test]
    fn returns_through_the_recorded_corner_with_one_window() {
        let mut g = tunnel();
        let dt = 1. / 60.;
        g.player.power_cd = 11.;
        g.enter_tunnel();
        for pos in [Vec3::X, Vec3::X * 2., Vec3::X * 2. + Vec3::Z * 2.] {
            g.player.pos = pos;
            g.tick_trace(dt, false);
        }
        g.leave_tunnel();
        assert_eq!(g.return_window(), TUNNEL_RETURN_WINDOW);
        g.start_return();
        assert!(g.buried() && g.returning());
        let mut old = g.player.pos;
        for _ in 0..90 {
            g.advance_return(dt);
            let new = g.player.pos;
            assert!(space::dist(old, new) <= g.player.speed * TUNNEL_SPEED * dt + 0.005);
            assert!(new.z < 0.20 || (new.x - 2.).abs() < 0.005);
            old = new;
            if !g.returning() {
                break;
            }
        }
        assert!(g.player.pos.length() < 0.005);
        assert!(!g.buried() && !g.returning());
        assert_eq!(g.return_window(), 0.);
        assert_eq!(g.player.power_cd, 11.);
    }

    #[test]
    fn ordinary_jump_after_the_full_tunnel_preserves_the_return() {
        // Use a binary-exact tick to reach the natural expiry at four seconds,
        // rather than emulating emergence by changing bonus_time manually.
        let dt = 1. / 64.;
        for moving in [false, true] {
            let mut g = tunnel();
            g.enter_tunnel();
            for step in 0..256 {
                g.step(
                    dt,
                    &Input {
                        side: if step < 36 { 1. } else { 0. },
                        ..Default::default()
                    },
                );
                if step < 255 {
                    assert!(g.buried());
                }
            }
            assert!(!g.buried());
            assert!(g.return_window() >= TUNNEL_RETURN_WINDOW - dt - 0.001);
            let exit = g.player.pos;
            let forward = if moving { 0.85 } else { 0. };
            g.step(
                dt,
                &Input {
                    jump: true,
                    forward,
                    ..Default::default()
                },
            );
            assert!(!g.player.grounded);
            let mut apex: f32 = 0.;
            for _ in 0..100 {
                apex = apex.max(g.player.pos.y);
                g.step(
                    dt,
                    &Input {
                        forward,
                        ..Default::default()
                    },
                );
                if g.player.grounded {
                    break;
                }
            }
            assert!(g.player.grounded && apex > 1.0);
            if moving {
                assert!(space::dist(exit, g.player.pos) > 1.);
            } else {
                assert!(space::dist(exit, g.player.pos) < 0.005);
            }
            assert!(g.return_window() > 1.0);
            g.step(
                dt,
                &Input {
                    power: true,
                    ..Default::default()
                },
            );
            assert!(g.returning() && g.buried());
            for _ in 0..256 {
                let previous = g.player.pos;
                g.step(dt, &Input::default());
                assert!(g.player.pos.y.abs() < 0.003);
                assert!(
                    space::dist(previous, g.player.pos)
                        <= g.player.speed * TUNNEL_SPEED * dt + 0.006
                );
                if !g.returning() {
                    break;
                }
            }
            assert!(g.player.pos.length() < 0.005);
            assert!(!g.buried() && !g.returning());
            assert_eq!(g.return_window(), 0.);
        }
    }

    #[test]
    fn jumping_to_another_floor_cannot_create_a_vertical_tunnel_connection() {
        let mut g = tunnel();
        g.enter_tunnel();
        g.player.pos = Vec3::X;
        g.leave_tunnel();
        // A raised solid platform cannot be entered or left through its walls.
        g.world.obstacles.push(Obstacle {
            x: 2.6,
            z: 0.,
            w: 1.8,
            d: 2.,
            h: 1.,
            base: 0.,
            shape: 0,
        });
        g.player.grounded = false;
        g.player.pos = Vec3::new(2.1, 1.3, 0.);
        g.tick_trace(0.1, false);
        g.player.grounded = true;
        g.player.pos = Vec3::new(2.3, 1.0, 0.);
        g.tick_trace(0.1, false);
        g.start_return();
        for _ in 0..30 {
            g.advance_return(1. / 64.);
            if !g.returning() {
                break;
            }
        }
        assert!(!g.buried() && !g.returning());
        assert!((g.player.pos.y - 1.).abs() < 0.005);
        assert!(g.world.can_stand(g.player.pos, PLAYER_RADIUS));
        assert_eq!(g.return_window(), 0.);
    }

    #[test]
    fn attack_and_timeout_consume_the_return_and_new_wall_stops_the_route() {
        for attack in [false, true] {
            let mut g = tunnel();
            g.enter_tunnel();
            g.player.pos = Vec3::X * 2.;
            g.leave_tunnel();
            g.tick_trace(if attack { 0.01 } else { 3.0 }, attack);
            assert_eq!(g.return_window(), 0.);
            g.start_return();
            assert!(!g.buried());
        }
        let mut g = tunnel();
        g.enter_tunnel();
        g.player.pos = Vec3::X * 3.;
        g.leave_tunnel();
        g.world.obstacles.push(Obstacle {
            x: 1.5,
            z: 0.,
            w: 0.25,
            d: 3.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        g.start_return();
        for _ in 0..90 {
            g.advance_return(1. / 60.);
            if !g.returning() {
                break;
            }
        }
        assert!(g.player.pos.x > 1.5);
        assert!(g.world.can_stand(g.player.pos, PLAYER_RADIUS));
        assert!(!g.buried() && !g.returning());
        assert_eq!(g.return_window(), 0.);
    }
}
