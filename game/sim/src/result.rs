use super::*;

// Keep the match clock and score at the decisive tick. Integrating the speed
// curve (rather than sampling it per frame) also keeps the transition identical
// at 30, 60 or 144 Hz.
fn elapsed(left: f32) -> f32 {
    let t = RESULT_TIME - left;
    let ramp = (1. - t / 0.24).max(0.);
    t * 0.40 + 0.048 * (1. - ramp.powi(3))
}

impl Game {
    pub fn scene_time(&self) -> f32 {
        if self.result_left > 0. || self.over.is_some() {
            self.time + elapsed(self.result_left)
        } else {
            self.time
        }
    }

    pub fn scene_delta(&self, dt: f32) -> f32 {
        if self.result_left > 0. {
            elapsed((self.result_left - dt.min(0.25)).max(0.)) - elapsed(self.result_left)
        } else {
            dt
        }
    }

    /// Only locomotion, weapon presentation and collisions run after the bell.
    /// In particular, never run mission, respawn, damage-over-time or AI plans.
    pub(super) fn play_result(&mut self, dt: f32, i: &Input) {
        let mut left = self.scene_delta(dt);
        let seed = self.seed;
        self.seed ^= self.result_left.to_bits();
        let mut input = Input {
            forward: i.forward,
            side: i.side,
            turn: i.turn,
            look: i.look,
            jump: i.jump,
            jump_held: i.jump_held,
            sprint: i.sprint,
            fire: i.fire,
            cancel_fire: i.cancel_fire,
            aim: i.aim,
            reload: i.reload,
            ..Default::default()
        };
        while left > 0.000001 {
            let tick = left.min(1. / 45.);
            left -= tick;
            self.advance_impulses(tick);
            self.begin_gait_tick();
            self.result_human(tick, &input);
            self.update_partner_result(tick);
            self.update_projectiles(tick);
            for j in 0..self.allies.len() {
                self.result_bot(Target::Ally(j), tick);
            }
            for j in 0..self.enemies.len() {
                self.result_bot(Target::Enemy(j), tick);
            }
            self.resolve_crowd();
            self.keep_bases();
            self.settle_ground_bots(tick);
            self.finish_gait_tick(tick);
            input.jump = false;
            input.reload = false;
        }
        // Triggering a shot in the interval must not influence the next leg.
        self.seed = seed;
    }

    pub(super) fn result_human(&mut self, tick: f32, input: &Input) {
        if self.player.hp > 0. && self.player.down <= 0. {
            if self.buried() {
                self.leave_tunnel();
            }
            let p = &mut self.player;
            countdown(&mut [&mut p.hit, &mut p.bonus_time], tick);
            p.kick = (p.kick - 7.5 * tick).max(0.);
            p.skill = (p.skill - 2.7 * tick).max(0.);
            p.dash = (p.dash - tick).max(0.);
            p.pop_prepare = 0.;
            p.stance = Stance::default();
            if input.cancel_fire {
                p.draw = 0.;
            }
            let fire = input.fire && !input.cancel_fire;
            if self.weapon_clock(tick, fire) {
                self.sound("loaded", 0.65);
            }
            self.move_player(tick, input);
            if input.reload {
                self.reload();
            }
            if self.player.tow_target.is_none() {
                self.primary_fire(tick, fire);
            }
        }
    }

    // Finish the current movement and keep visible opponents in the sights.
    // No objective search or new tactical orders are needed for this short tail.
    fn result_bot(&mut self, who: Target, dt: f32) {
        if self.is_partner(who) {
            return;
        }
        let z = self.bot_mut(who);
        if z.hp <= 0. {
            if z.death < 1. {
                z.death = (z.death + dt).min(1.);
            }
            return;
        }
        if z.buried() {
            z.bonus_time = 0.;
        }
        z.pop_prepare = 0.;
        z.stance = Stance::default();
        z.special = (z.special - dt * 1.35).max(0.);
        z.attack = (z.attack - 4. * dt).max(0.);
        z.hit = (z.hit - 4. * dt).max(0.);
        let releasing = z.wind > 0. && z.wind <= dt;
        countdown(
            &mut [
                &mut z.wind,
                &mut z.cd,
                &mut z.frozen,
                &mut z.burrow,
                &mut z.bonus_time,
            ],
            dt,
        );

        if let Target::Enemy(i) = who {
            if !self.teams && self.advance_air(i, dt, self.scene_time()) {
                return;
            }
        }
        if self.advance_tow(who, dt) {
            return;
        }
        let z = self.bot(who);
        if z.frozen > 0. {
            self.freeze_movement(who, dt);
            return;
        }
        if !z.valid() {
            return;
        }
        let speed = z.d.speed * z.travel_pace();
        let mut velocity = flat(z.velocity).clamp_length_max(speed * 1.45);
        if velocity.length_squared() < 0.01 {
            if let Some(goal) = z.via.or(z.plan) {
                let direction = flat(goal - z.pos);
                if direction.length() > 1.2 {
                    velocity = direction.normalize() * speed * 0.7;
                }
            }
        }
        self.travel(who, velocity, speed, z.running > 0.5, dt);
        let z = self.bot(who);
        let visible = |&t: &Target| {
            self.target_friendly(t) != z.ally && self.sees(z, t, z.d.range * 1.15 + 0.6)
        };
        // The decisive hit may have destroyed the original target or the sprout.
        let Some(foe) = z
            .shot_target
            .filter(visible)
            .or_else(|| z.target.filter(visible))
            .or_else(|| {
                self.team_targets(!z.ally)
                    .into_iter()
                    .filter(visible)
                    .min_by(|a, b| {
                        let distance = |t| z.pos.distance_squared(self.target_pos(t));
                        distance(*a).total_cmp(&distance(*b))
                    })
            })
        else {
            return;
        };
        let aim = self.target_body(foe);
        let delta = aim - z.center();
        let turn = z.heading_error(delta);
        let last_aim = if self.teams {
            aim
        } else {
            self.target_pos(foe)
        };
        let z = self.bot_mut(who);
        z.target = Some(foe);
        z.angle += turn.clamp(-dt * 5., dt * 5.);
        if z.wind > 0. || (!releasing && z.cd > 0.) || turn.abs() > 0.52 {
            return;
        }
        z.last_aim = last_aim;
        z.shot_target = Some(foe);
        if !releasing {
            if z.hero.is_some() && melee(&z.kind).is_some() {
                z.melee_side = !z.melee_side;
            }
            z.wind = z.d.windup.clamp(0.09, 0.45);
            return;
        }
        z.attack = 1.;
        z.cd = z.d.interval.max(0.14);
        let melee =
            melee(&z.kind).is_some() || (z.hero.is_none() && (z.d.shot.is_none() || z.boss_melee));
        z.boss_melee = false;
        let mut muzzle = z.center() + delta.normalize_or_zero() * z.d.radius;
        if !melee {
            if self.teams {
                let actor = self.bot(who).clone();
                muzzle = self.team_muzzle(&actor, actor.pos, aim);
                let (_, precision) = Self::shot_spread(&actor, aim.distance(muzzle), 0.);
                self.team_tracer(&actor, muzzle, aim, precision, true);
            } else if let Target::Enemy(i) = who {
                self.enemy_shot(i, aim, 0.);
            }
        }
        self.npc_sound(
            who,
            if melee { "timber" } else { "npc_gun" },
            0.46,
            Some(muzzle),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn duel(hero: &str, zombie: bool) -> Game {
        let mut g = Game::new(
            Config {
                mode: "equipes".into(),
                side: if zombie { "zombie" } else { "plant" }.into(),
                plant: hero.into(),
                fighter: hero.into(),
                ..Default::default()
            },
            1002,
        );
        g.world.bases = None;
        g.world.obstacles.clear();
        g.world.walkable.clear();
        g.player.pos = Vec3::ZERO;
        g.player.yaw = 0.;
        g.player.pitch = -0.12;
        g.player.hp = 1.;
        g.player.since_damage = 20.;
        g.player.spawn_protection = 0.;
        g.allies.clear();
        g.enemies.truncate(1);
        let (roster, id) = if zombie {
            (&data().plants, "milho")
        } else {
            (&data().fighters, "arqueiro")
        };
        let other = roster.iter().find(|h| h.id == id).unwrap();
        let mut foe = g.squad_member(other, false, 0);
        foe.pos = Vec3::NEG_Z * 3.;
        foe.hp = 1.;
        foe.spawn_protection = 0.;
        foe.cd = 0.;
        foe.wind = 0.05;
        foe.target = Some(Target::Player);
        foe.shot_target = foe.target;
        foe.last_aim = Vec3::Y;
        foe.velocity = Vec3::X * 1.25;
        foe.angle = 0.;
        g.enemies[0] = foe;
        g.mission.remaining = 0.;
        g.events.clear();
        g
    }

    #[test]
    fn announcement_cancels_bow_draw_for_host_and_lan_guest() {
        let config = Config {
            mode: "escolta".into(),
            side: "zombie".into(),
            fighter: "arqueiro".into(),
            ..Default::default()
        };
        let mut g = Game::new_lan(config.clone(), config, 58).unwrap();
        g.result_left = RESULT_TIME;
        let guest = g.partner_id().unwrap();
        let hold = Input {
            fire: true,
            ..Default::default()
        };
        let cancel = Input {
            cancel_fire: true,
            ..Default::default()
        };
        let release = Input::default();
        let step = |g: &mut Game, i: &Input| g.step_lan(1. / 60., i, i);
        let fired = |g: &Game| {
            let host = g.events.iter().any(|e| e.kind == "shot");
            let partner = g.events.iter().any(|e| e.name == "npc_gun" && e.id == guest);
            (host, partner)
        };
        step(&mut g, &hold);
        assert!(g.player.draw > 0.);
        g.events.clear();
        step(&mut g, &cancel);
        assert_eq!(g.player.draw, 0.);
        step(&mut g, &release);
        assert_eq!(fired(&g), (false, false));

        step(&mut g, &hold);
        step(&mut g, &release);
        assert_eq!(fired(&g), (true, true));
    }

    #[test]
    fn announcement_keeps_play_and_npc_fire_in_slow_motion_without_scoring() {
        let mut g = duel("milho", false);
        g.finish(true, "Fim");
        let stats = g.stats.clone();
        let score = g.score;
        let enemy = g.enemies[0].pos;
        let time = g.time;
        let input = Input {
            side: 1.,
            fire: true,
            turn: 0.3,
            ..Default::default()
        };
        for _ in 0..60 {
            g.step(1. / 60., &input);
        }
        assert!(
            g.player.pos.x > 0.5 && g.player.pos.x < g.hero.speed * 0.65,
            "{:?}",
            g.player.pos
        );
        assert!(g.player.yaw > 0.);
        assert!(g.enemies[0].pos.distance(enemy) > 0.05);
        assert!(g.events.iter().any(|e| e.kind == "shot"));
        assert!(
            g.events.iter().any(|e| e.kind == "beam" && !e.gun),
            "NPC {:?}, eventos {:?}",
            g.enemies[0],
            g.events
                .iter()
                .map(|e| (&e.kind, &e.name))
                .collect::<Vec<_>>()
        );
        assert!(g.enemies[0].hp == 1. && g.player.hp == 1.);
        assert_eq!(g.stats, stats);
        assert_eq!(g.time, time);
        assert_eq!(g.score, score);
        assert!((g.result_left - 2.5).abs() < 0.0001);
    }

    #[test]
    fn announcement_clock_eases_once_at_different_frame_rates() {
        for fps in [24, 30, 60, 75, 144, 240] {
            let mut g = duel("bambu", false);
            g.finish(true, "Fim");
            let mut scene = 0.;
            let dt = 1. / fps as f32;
            let mut last = dt;
            let mut frames = 0;
            while g.result_left > 0. {
                let step = g.scene_delta(dt);
                assert!(step > 0. && step <= last + 0.00001);
                last = step;
                scene += step;
                g.step(dt, &Input::default());
                frames += 1;
                assert!((g.scene_time() - scene).abs() < 0.0001);
                assert!(frames <= fps * 4);
            }
            assert!((frames as f32 * dt - RESULT_TIME).abs() <= dt + 0.00001);
            assert!((scene - 1.448).abs() < 0.0001, "{fps} Hz, {scene} s");
        }
    }

    #[test]
    fn announcement_in_flight_hit_cannot_turn_victory_into_death() {
        for finished in [false, true] {
            let mut g = duel("abacaxi", false);
            let source = Vec3::new(0., 1., -1.8);
            g.bullets.push(Bullet {
                pos: source,
                source,
                v: Vec3::Z * 20.,
                kind: "slime".into(),
                size: 0.14,
                life: 4.,
                damage: 100.,
                enemy: true,
                ..Default::default()
            });
            if finished {
                g.finish(true, "Fim");
            }
            for _ in 0..6 {
                g.update_shots(1. / 45.);
            }
            assert!(g.bullets.is_empty());
            assert_eq!(g.player.hp > 0., finished);
            if finished {
                assert_eq!(g.player.hp, 1.);
                assert!(g.over.as_ref().unwrap().won);
                assert_eq!(g.player.down, 0.);
            }
        }
    }

    #[test]
    fn announcement_last_elimination_by_icebud_handles_an_empty_noise_queue() {
        let mut g = duel("lirio", false);
        g.mission.friendly = g.mission.goal_score - 1;
        g.mission.remaining = 60.;
        g.enemies[0].pos = Vec3::X * 10.;
        g.player.pitch = -0.43;
        g.player.yaw = -0.65;
        assert!(g.power_preview().valid);
        g.use_power();
        g.player.yaw = 0.65;
        assert!(g.power_preview().valid);
        g.repeat_power();
        assert_eq!(g.defenses.len(), 2);
        g.damage_defense(g.defenses[1].id, 100.);
        g.remove_spent_defenses();
        let origin = g.defenses[0].pos;
        g.enemies[0].pos = origin + Vec3::NEG_Z * 1.2;
        g.defenses[0].age = 1.7;
        g.noises.clear();
        g.step(1. / 45., &Input::default());
        assert!(g.over.as_ref().is_some_and(|o| o.won));
        assert_eq!(g.stats.kills, 1);
    }

    #[test]
    fn announcement_last_elimination_does_not_trigger_later_heals() {
        for pop in [false, true] {
            let mut g = duel("milho", false);
            g.player.since_damage = 0.;
            g.mission.friendly = g.mission.goal_score - 1;
            if pop {
                g.player.pop_prepare = 0.01;
                g.player.pop_origin = g.player.pos;
                g.player.grounded = true;
                g.pickups = vec![Pickup::default()];
            } else {
                g.fields = vec![
                    Field {
                        kind: "heal".into(),
                        pos: Vec3::Y,
                        r: 8.,
                        life: 3.,
                        max: 3.,
                        ..Default::default()
                    },
                    Field {
                        kind: "pulse".into(),
                        pos: Vec3::Y,
                        r: 8.,
                        life: 0.01,
                        max: 1.,
                        ..Default::default()
                    },
                ];
            }
            g.step(1. / 45., &Input::default());
            assert!(g.over.as_ref().is_some_and(|o| o.won), "pop={pop}");
            assert_eq!(g.player.hp, 1., "pop={pop}");
        }
    }

    #[test]
    fn announcement_frozen_glider_still_lands() {
        let mut g = duel("abacaxi", true);
        let orchid = data().plants.iter().find(|h| h.id == "orquidea").unwrap();
        let mut foe = g.squad_member(orchid, false, 0);
        foe.pos = g.enemies[0].pos;
        foe.hp = foe.hp_max;
        foe.motion.jump = Some(g.orchid_glide(&foe, Vec3::ZERO).unwrap());
        g.enemies[0] = foe;
        // Start the announcement at the crest of the 2.3 s glide.
        for _ in 0..52 {
            g.freeze_movement(Target::Enemy(0), 1. / 45.);
        }
        assert!(g.enemies[0].pos.y > 2.9);
        g.enemies[0].frozen = 2.;
        g.finish(true, "Fim");
        for _ in 0..100 {
            g.step(1. / 30., &Input::default());
        }
        assert!(g.enemies[0].motion.jump.is_none());
        assert!(g.enemies[0].pos.y.abs() < 0.001);
    }

    #[test]
    fn announcement_releases_tunnels_roots_and_tethers() {
        let mut g = duel("dioneia", false);
        g.player.bonus_time = 5.;
        g.enemies[0].pop_prepare = MILHO_PREPARE;
        g.enemies[0].tow_target = Some(Vec3::new(3., 0., -3.));
        g.enemies[0].tow_left = TOW_SECONDS;
        g.finish(false, "Fim");
        for _ in 0..90 {
            g.step(
                1. / 45.,
                &Input {
                    fire: true,
                    ..Default::default()
                },
            );
        }
        assert!(!g.buried());
        assert!(g.enemies[0].tow_target.is_none());
        assert_eq!(g.enemies[0].pop_prepare, 0.);
        assert!(g
            .events
            .iter()
            .any(|e| e.kind == "shot" && e.name == "dioneia"));
        assert_eq!((g.player.hp, g.enemies[0].hp), (1., 1.));
    }

    #[test]
    fn announcement_horde_lands_and_can_fire_after_the_sprout_falls() {
        let mut g = duel("bambu", false);
        g.enemies.clear();
        g.mode = "defesa".into();
        g.teams = false;
        g.core.hp = 0.;
        let kind = &data()
            .zombies
            .iter()
            .find(|z| z.shot.is_some() && !z.boss && !z.fly)
            .unwrap()
            .id;
        let i = g.add_enemy(kind, Vec3::NEG_Z * 6.);
        let z = &mut g.enemies[i];
        z.target = Some(Target::Core);
        z.shot_target = Some(Target::Core);
        z.angle = 0.;
        z.wind = 0.06;
        z.cd = 0.;
        let boss = g.add_enemy("sucata", Vec3::X * 6.);
        g.enemies[boss].leap = Some(Leap {
            from: Vec3::X * 6.,
            to: Vec3::X * 3.,
            elapsed: 0.7,
        });
        g.finish(false, "O broto foi destruído.");
        let mut shot = false;
        for _ in 0..120 {
            g.step(1. / 45., &Input::default());
            shot |= g.bullets.iter().any(|b| b.enemy);
        }
        assert!(shot);
        assert_eq!(g.player.hp, 1.);
        assert!(g.enemies[boss].leap.is_none());
        assert!(g.enemies[boss].pos.y.abs() < 0.001);
    }

    #[test]
    fn announcement_decisive_shot_precedes_an_already_active_heal() {
        let mut g = duel("bambu", false);
        g.player.since_damage = 0.;
        g.mission.friendly = g.mission.goal_score - 1;
        g.fields.push(Field {
            kind: "heal".into(),
            pos: Vec3::ZERO,
            r: 8.,
            life: 3.,
            max: 3.,
            ..Default::default()
        });
        g.step(
            1. / 45.,
            &Input {
                fire: true,
                ..Default::default()
            },
        );
        assert!(g.over.as_ref().is_some_and(|o| o.won));
        assert_eq!(g.player.hp, 1.);
        assert_eq!(g.stats.kills, 1);
    }

    #[test]
    fn announcement_all_primary_weapons_are_cosmetic_even_during_first_leg() {
        for (roster, zombie) in [(&data().plants, false), (&data().fighters, true)] {
            for h in roster {
                let mut g = duel(&h.id, zombie);
                // No final outcome during the first announcement of Escolta.
                g.result_left = RESULT_TIME;
                g.mode = "escolta".into();
                g.pickups = vec![Pickup::default()];
                let stats = g.stats.clone();
                let input = Input {
                    fire: true,
                    power: true,
                    surge: true,
                    ..Default::default()
                };
                let released = Input::default();
                for f in 0..96 {
                    g.step(1. / 30., if f < 78 { &input } else { &released });
                }
                assert!(g.events.iter().any(|e| e.kind == "shot"), "{}", h.id);
                assert_eq!(g.stats, stats, "{}", h.id);
                assert_eq!(
                    (g.score, g.player.hp, g.enemies[0].hp, g.pickups[0].cool),
                    (0, 1., 1., 0.),
                    "{}",
                    h.id
                );
                assert!(g.over.is_none());
            }
        }
    }
}
