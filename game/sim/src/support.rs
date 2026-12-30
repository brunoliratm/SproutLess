use super::*;

impl Game {
    /// Reposition only when it extends useful support. Weapon healers already
    /// have long reach; standing in the same space as an ally wastes that
    /// reach and exposes both to the same attack.
    pub(crate) fn bot_support_goal(
        &self,
        actor: Target,
        ally: Target,
        threat: Option<Vec3>,
    ) -> Option<Vec3> {
        let z = self.bot(actor);
        let threat = threat.or_else(|| z.awareness.memory(self.time));
        if z.hp <= 0.
            || z.hidden()
            || z.evading(self.time)
            || z.moving_to_cover()
            || z.frozen > 0.
            || threat.is_some_and(|p| dist(z.pos, p) < 4.5 || z.hp < z.hp_max * 0.46)
        {
            return None;
        }
        let ability_ready = z.ability <= 1. || z.surge.charge >= 100.;
        let (heal, shield, reach, working_distance) = match z.kind.as_str() {
            "hortela" => (true, 0., 15., 8.),
            // Close enough for the field, leaving room for the movement
            // solver to stop a metre short. The beam still works on the way.
            "medico" if z.ability <= 1. => (true, 0., 7., 5.5),
            "medico" => (true, 0., 15., 8.),
            "apicultor" => (false, 48., 15., 8.),
            "lavanda" if ability_ready => (true, 0., 7.8, 5.8),
            "lavanda" => (true, 0., 12.5, 7.),
            "roqueiro" => {
                let (heal, shield) = self.vanguard_rhythm_aid(actor)?;
                (heal, shield, vanguard::RALLY_RADIUS, 6.5)
            }
            _ => return None,
        };
        // Keep the ally chosen by the tactical decision. Ranking again
        // with a distance penalty can leave a critical partner out of reach
        // when a slightly healthier one is already standing beside us.
        if !self.visible_support_target(actor, ally, reach + 4.)
            || self.aid_priority(ally, heal, shield) <= 0.27
        {
            return None;
        }
        let focus = flat(self.target_pos(ally));
        let from = flat(z.pos);
        let gap = dist(from, focus);
        if (3.8..=reach).contains(&gap) {
            return None;
        }
        let friends = self.team_targets(z.ally);
        let away = threat
            .map_or(from - focus, |p| focus - flat(p))
            .normalize_or_zero();
        let away = if away.length_squared() < 0.001 {
            -Vec3::new(z.angle.sin(), 0., z.angle.cos())
        } else {
            away
        };
        let side = Vec3::Y.cross(away) * if z.squad % 2 == 0 { 1. } else { -1. };
        let boxes = &self.world.obstacles;
        let mut best = None;
        let mut cost = f32::INFINITY;
        for angle in [0.52_f32, -0.52, 0.95, -0.95, 0.] {
            let p = focus + (away * angle.cos() + side * angle.sin()) * working_distance;
            let travel = dist(from, p);
            let movement = p - from;
            let passes_near = |point: Vec3, radius: f32| {
                let k = ((flat(point) - from).dot(movement) / movement.length_squared().max(0.001))
                    .clamp(0., 1.);
                dist(from + movement * k, point) < radius
            };
            if !(1.1..=11.).contains(&travel)
                || self.abandons_objective(z, Some(p))
                || !self
                    .world
                    .can_stand_height(p, z.d.radius + 0.12, z.d.height)
                || !clear_path_body(boxes, from, p, z.d.radius, 0., z.d.height)
                || self.hazard_at(p, z.d.radius, z.ally)
                || !visible_segment(
                    boxes,
                    p + Vec3::Y * z.d.height * 0.65,
                    self.target_body(ally),
                    0.025,
                )
                || (gap > 1.4 && passes_near(focus, 1.4))
                || friends.iter().any(|&t| {
                    t != actor && self.exposed_target(t) && dist(p, self.target_pos(t)) < 3.2
                })
            {
                continue;
            }
            let mut value = travel;
            if let Some(rival) = threat {
                let limit = dist(from, rival).min(8.5).max(5.);
                if passes_near(rival, limit - 0.3) {
                    continue;
                }
                // Preserve a firing lane when two equally safe locations can
                // support the ally. Retreat and cover still take precedence.
                let clear = visible_segment(
                    boxes,
                    p + Vec3::Y * z.d.height * 0.65,
                    flat(rival) + Vec3::Y * 1.2,
                    0.025,
                );
                if !clear {
                    value += 1.8;
                }
            }
            if value < cost {
                cost = value;
                best = Some(p);
            }
        }
        best
    }

    pub(crate) fn actor_id(&self, t: Target) -> u64 {
        if t == Target::Player {
            0
        } else {
            self.bot(t).id
        }
    }
    pub(crate) fn source_actor(&self, owner: u64, friendly: bool) -> Option<Target> {
        if friendly && owner == 0 {
            Some(Target::Player)
        } else if friendly {
            self.allies
                .iter()
                .position(|a| a.id == owner)
                .map(Target::Ally)
        } else {
            self.enemies
                .iter()
                .position(|a| a.id == owner)
                .map(Target::Enemy)
        }
    }
    pub(crate) fn exposed_target(&self, t: Target) -> bool {
        // A bot can focus a destructible object as well as a character.
        // Only player bodies can be hidden, protected or receive support.
        if matches!(t, Target::Core | Target::Defense(_)) {
            return false;
        }
        if !self.target_alive(t) || self.protected(t) || self.target_pos(t).y < 0. {
            return false;
        }
        if t == Target::Player {
            !self.hidden()
        } else {
            let z = self.bot(t);
            z.valid() && !z.hidden()
        }
    }
    pub(crate) fn device_damage(
        &mut self,
        owner: u64,
        friendly: bool,
        victim: Target,
        damage: f32,
        from: Vec3,
    ) {
        if self.is_human_id(owner) {
            self.partner_device_damage(owner, victim, damage);
        } else if owner == 0 {
            if let Target::Enemy(i) = victim {
                self.hit(i, damage, false, "turret");
            }
        } else {
            self.scored_bot_damage(
                self.source_actor(owner, friendly),
                victim,
                damage,
                from,
                friendly,
            );
        }
    }
    pub(crate) fn weapon_damage(&mut self, actor: Target, victim: Target, damage: f32, from: Vec3) {
        let before = self.target_health(victim).0;
        self.scored_bot_damage(
            Some(actor),
            victim,
            damage,
            from,
            self.target_friendly(actor),
        );
        let after = self.target_health(victim).0;
        if after < before {
            if self.teams
                && matches!(victim, Target::Enemy(_) | Target::Ally(_))
                && !self.is_partner(victim)
            {
                let now = self.time;
                self.bot_mut(victim).notice_impact(from, now);
            }
            self.surge_hit(actor, victim, before - after, true);
            if self.bot(actor).kind == "hortela" && self.target_alive(actor) {
                self.heal_target(actor, (before - after) * MINT_DRAIN);
            }
            if !matches!(victim, Target::Core | Target::Defense(_)) {
                match self.bot(actor).kind.as_str() {
                    "geada" => self.ice_round(actor, victim, damage, shot_color("ice")),
                    "maracuja" => self.pollen_round(victim),
                    _ => {}
                }
            }
            if self.bot(actor).kind == "lirio"
                && !matches!(victim, Target::Core | Target::Defense(_))
                && self.target_alive(victim)
            {
                let now = self.time;
                if victim == Target::Player || self.is_partner(victim) {
                    // Humans keep aiming and shooting, including the LAN guest.
                    self.status_target(victim, 1.1, 0.);
                    let conditions = if victim == Target::Player {
                        &mut self.player.conditions
                    } else {
                        &mut self.bot_mut(victim).conditions
                    };
                    conditions.ice_until = conditions.ice_until.max(now + 1.1);
                } else {
                    self.bot_mut(victim).polar_needle(now, 1.1, 0.48);
                }
            }
            if self.bot(actor).kind == "apicultor" {
                self.status_target(victim, 0.35, 0.);
            }
            if self.bot(actor).kind == "lavanda" {
                if let Some(friend) = self
                    .friends_in_area(actor, 15.)
                    .into_iter()
                    .filter(|&t| {
                        let (hp, max) = self.target_health(t);
                        t != actor && hp < max
                    })
                    .min_by(|&a, &b| {
                        from.distance(self.target_pos(a))
                            .total_cmp(&from.distance(self.target_pos(b)))
                    })
                {
                    self.restore_by(Some(actor), friend, 6.);
                    if self.exposed_target(friend) {
                        self.beam_from(
                            from,
                            self.target_body(friend),
                            "lavender_aid",
                            "#88efb7",
                            false,
                            Some(self.actor_id(actor)),
                        );
                    }
                } else {
                    self.heal_target(actor, 1.25);
                }
            }
        }
    }

    pub(crate) fn opponents_in_area(&self, caster: Target, r: f32) -> Vec<Target> {
        self.team_targets(!self.target_friendly(caster))
            .into_iter()
            .filter(|&t| {
                self.exposed_target(t)
                    && dist(self.target_pos(caster), self.target_pos(t)) <= r
                    && visible_segment(
                        &self.world.obstacles,
                        self.target_body(caster),
                        self.target_body(t),
                        0.015,
                    )
            })
            .collect()
    }
    pub(crate) fn friends_in_area(&self, caster: Target, r: f32) -> Vec<Target> {
        self.team_targets(self.target_friendly(caster))
            .into_iter()
            .filter(|&t| {
                self.target_alive(t)
                    && dist(self.target_pos(caster), self.target_pos(t)) <= r
                    && visible_segment(
                        &self.world.obstacles,
                        self.target_body(caster),
                        self.target_body(t),
                        0.015,
                    )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aid::tests::{add_bot, team_arena};

    #[test]
    fn nival_shatters_only_the_second_damaging_hit_and_respects_cover() {
        let mut g = team_arena();
        let shooter = add_bot(&mut g, "geada", false, Vec3::ZERO);
        let at = Vec3::Z * 5.;
        let target = add_bot(&mut g, "coco", true, at);
        let near = add_bot(&mut g, "abacaxi", true, at + Vec3::X * 1.8);
        let hidden = add_bot(&mut g, "lirio", true, at - Vec3::X * 1.8);
        g.world.obstacles.push(Obstacle {
            x: -0.9,
            z: 5.,
            w: 0.15,
            d: 2.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        g.bot_mut(target).spawn_protection = 1.;
        g.weapon_damage(shooter, target, 10., Vec3::ZERO);
        assert_eq!(g.bot(target).slow, 0.);
        g.bot_mut(target).spawn_protection = 0.;
        g.weapon_damage(shooter, target, 10., Vec3::ZERO);
        assert_eq!(g.bot(target).slow, 1.2);
        assert_eq!(g.bot(near).hp, g.bot(near).hp_max);
        let after_first = g.bot(target).hp;
        g.weapon_damage(shooter, target, 10., Vec3::ZERO);
        assert!((g.bot(target).hp - (2. * after_first - g.bot(target).hp_max)).abs() < 0.001);
        assert!(g.bot(near).hp < g.bot(near).hp_max);
        assert_eq!(g.bot(near).slow, 0., "shards cannot prime another blast");
        assert_eq!(g.bot(hidden).hp, g.bot(hidden).hp_max);
        let after_shatter = g.bot(near).hp;
        g.weapon_damage(shooter, target, 10., Vec3::ZERO);
        g.clear_slow(target);
        g.weapon_damage(shooter, target, 10., Vec3::ZERO);
        assert_eq!(g.bot(near).hp, after_shatter);
    }

    #[test]
    fn nival_cannot_reuse_an_expired_mark_during_another_slow() {
        let mut g = team_arena();
        let shooter = add_bot(&mut g, "geada", false, Vec3::ZERO);
        let target = add_bot(&mut g, "coco", true, Vec3::Z * 5.);
        g.weapon_damage(shooter, target, 10., Vec3::ZERO);
        g.time += 1.3;
        g.bot_mut(target).slow = 0.;
        g.bot_peel_hit(target);
        assert!(g.bot(target).slow > 0.);
        g.weapon_damage(shooter, target, 10., Vec3::ZERO);
        assert_eq!(g.bot(target).slow, 1.2);
        assert_eq!(g.bot(target).frost, 1);
    }

    #[test]
    fn nival_cannot_reuse_a_mark_after_a_dash_and_a_peel() {
        let mut g = team_arena();
        let shooter = add_bot(&mut g, "geada", false, Vec3::ZERO);
        g.player.spawn_protection = 0.;
        g.weapon_damage(shooter, Target::Player, 10., Vec3::ZERO);
        assert_eq!(g.player.slow, 1.2);
        g.move_player(
            0.02,
            &Input {
                dash: true,
                ..Default::default()
            },
        );
        assert_eq!(g.player.slow, 0.);
        g.time += 0.4;
        g.player.invulnerable = 0.;
        g.bot_peel_hit(Target::Player);
        assert!(g.player.slow > 0.);
        g.weapon_damage(shooter, Target::Player, 10., Vec3::ZERO);
        assert_eq!(g.player.slow, 1.2);
        assert_eq!(g.player.frost, 1);
    }

    #[test]
    fn nival_keeps_the_mark_across_guest_views_but_ignores_other_ice() {
        let host = Config {
            mode: "equipes".into(),
            ..Default::default()
        };
        let guest = Config {
            plant: "milho".into(),
            ..host.clone()
        };
        let mut g = Game::new_lan(host, guest, 58).unwrap();
        let victim = g.source_actor(g.guest_id(0).unwrap(), true).unwrap();
        let shooter = add_bot(&mut g, "geada", false, Vec3::ZERO);
        g.ice_round(shooter, victim, 10., "#ffffff");
        g.guest_snapshot(0).unwrap();
        g.ice_round(shooter, victim, 10., "#ffffff");
        assert_eq!(g.bot(victim).frost, 0);
        g.ice_round(shooter, victim, 10., "#ffffff");
        g.guest_snapshot(0).unwrap();
        g.time += 1.3;
        g.bot_mut(victim).slow = 2.;
        g.bot_mut(victim).conditions.ice_until = g.time + 2.;
        g.ice_round(shooter, victim, 10., "#ffffff");
        assert_eq!(g.bot(victim).frost, 1);
    }

    #[test]
    fn serena_tracks_each_victim_without_consuming_ice() {
        let mut g = team_arena();
        let shooter = add_bot(&mut g, "maracuja", true, Vec3::ZERO);
        let one = add_bot(&mut g, "marujo", false, Vec3::Z * 5.);
        let two = add_bot(&mut g, "medico", false, Vec3::X * 4.);
        g.bot_mut(one).frost = 1;
        g.bot_mut(one).spawn_protection = 1.;
        g.weapon_damage(shooter, one, 2., Vec3::ZERO);
        g.bot_mut(one).spawn_protection = 0.;
        for _ in 0..5 {
            for t in [one, two] {
                g.weapon_damage(shooter, t, 2., Vec3::ZERO);
                assert_eq!(g.bot(t).frozen, 0.);
                assert_eq!(g.bot(t).slow, 0.);
            }
        }
        g.weapon_damage(shooter, one, 2., Vec3::ZERO);
        assert_eq!(g.bot(one).frozen, 0.58);
        assert_eq!(g.bot(one).frost, 1);
        assert!(g.bot(one).conditions.pollen_until > g.time);
        g.weapon_damage(shooter, two, 2., Vec3::ZERO);
        assert_eq!(g.bot(two).frozen, 0.58);
        assert!(g.bot(two).conditions.pollen_until > g.time);
    }

    #[test]
    fn polar_needles_count_four_damaging_hits_per_bot_and_respect_recovery() {
        let mut g = team_arena();
        let lily = add_bot(&mut g, "lirio", true, Vec3::ZERO);
        let one = add_bot(&mut g, "marujo", false, Vec3::Z * 5.);
        let two = add_bot(&mut g, "medico", false, Vec3::X * 5.);
        g.bot_mut(one).frost = 2; // A different weapon must not prime the needles.
        g.bot_mut(one).spawn_protection = 1.;
        g.weapon_damage(lily, one, 1., Vec3::ZERO);
        g.bot_mut(one).spawn_protection = 0.;
        for who in [one, one, two, one] {
            g.weapon_damage(lily, who, 3., Vec3::ZERO);
            assert_eq!(g.bot(who).frozen, 0.);
            assert!(g.bot(who).slow > 0.);
        }
        g.weapon_damage(lily, one, 3., Vec3::ZERO);
        assert!((g.bot(one).frozen - 0.48).abs() < 0.001);
        assert_eq!(g.bot(one).frost, 2);
        assert_eq!(g.bot(two).frozen, 0.);
        g.time += 0.6;
        g.bot_mut(one).frozen = 0.;
        for _ in 0..4 {
            g.weapon_damage(lily, one, 3., Vec3::ZERO);
        }
        assert_eq!(g.bot(one).frozen, 0.);
    }

    #[test]
    fn last_cart_medic_holds_position_until_a_teammate_takes_over() {
        let mut g = team_arena();
        g.mode = "escolta".into();
        g.mission.cart.attacking = false;
        g.mission.cart.pos = -Vec3::Z * 2.;
        let medic = add_bot(&mut g, "medico", false, Vec3::ZERO);
        let patient = add_bot(&mut g, "marujo", false, Vec3::Z * 11.);
        g.bot_mut(patient).hp *= 0.2;
        g.bot_mut(medic).ability = 0.;
        assert!(g.last_escort(g.bot(medic)));
        assert_eq!(g.bot_support_goal(medic, patient, None), None);
        add_bot(&mut g, "ferreiro", false, -Vec3::Z * 3.5);
        assert!(!g.last_escort(g.bot(medic)));
        assert!(g.bot_support_goal(medic, patient, None).is_some());
    }

    #[test]
    fn duty_field_closes_the_gap_only_while_ready_and_heals_on_arrival() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "medico", false, Vec3::ZERO);
        let patient = add_bot(&mut g, "marujo", false, Vec3::Z * 11.);
        g.bot_mut(patient).hp *= 0.2;
        let wounded = g.bot(patient).hp;
        assert_eq!(
            g.choose_focus(medic, None, false),
            (Focus::Aid, Some(patient))
        );
        assert_eq!(g.bot_support_goal(medic, patient, None), None);
        g.bot_mut(medic).ability = 0.;
        let goal = g.bot_support_goal(medic, patient, None).unwrap();
        assert!((3.8..6.).contains(&dist(goal, g.target_pos(patient))));
        g.bot_mut(medic).pos = goal;
        g.maybe_bot_power(medic);
        assert!(g.bot(medic).ability > 1.);
        assert!(g.fields.iter().any(|field| field.kind == "plantao"));
        g.update_bot_fields(1. / 45.);
        assert!(g.bot(patient).hp > wounded);
    }

    #[test]
    fn a_nearby_minor_wound_does_not_cancel_the_field_for_the_critical_partner() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "medico", false, Vec3::ZERO);
        let near = add_bot(&mut g, "marujo", false, Vec3::X * 5.);
        let critical = add_bot(&mut g, "bomba", false, Vec3::Z * 10.);
        g.bot_mut(medic).ability = 0.;
        g.bot_mut(near).hp *= 0.36;
        g.bot_mut(critical).hp *= 0.30;
        let (focus, mate) = g.choose_focus(medic, None, false);
        assert_eq!((focus, mate), (Focus::Aid, Some(critical)));
        let goal = g.bot_support_goal(medic, mate.unwrap(), None).unwrap();
        assert!(dist(goal, g.target_pos(critical)) < 7.);
        assert!(dist(goal, g.target_pos(near)) > 3.);
    }

    #[test]
    fn rocker_positions_for_a_recovery_beat_before_shields_are_charged() {
        let mut g = team_arena();
        let rocker = add_bot(&mut g, "roqueiro", false, Vec3::ZERO);
        let patient = add_bot(&mut g, "mergulhador", false, Vec3::Z * 11.);
        g.bot_mut(patient).hp *= 0.2;
        let before = g.bot(patient).hp;
        g.bot_mut(rocker).ability = 3.;
        assert_eq!(g.bot_support_goal(rocker, patient, None), None);
        g.bot_mut(rocker).ability = 0.;
        assert_eq!(
            g.choose_focus(rocker, None, false),
            (Focus::Aid, Some(patient))
        );
        let position = g.bot_support_goal(rocker, patient, None).unwrap();
        assert!((3.8..=vanguard::RALLY_RADIUS).contains(&dist(position, g.target_pos(patient))));
        g.bot_mut(rocker).pos = position;
        g.maybe_bot_power(rocker);
        assert_eq!(g.bot(patient).hp, before);
        assert!(g.bot(patient).speed_up > 0.);
        assert!(g.bot(rocker).ability > 1.);
        assert_eq!(g.vanguard_rhythm_aid(rocker), Some((true, 0.)));
        g.tick_vanguard(1. / 60.);
        assert_eq!(g.bot(patient).hp, before + 24.);
        assert_eq!(g.bot(patient).speed_up, 0.);
        g.bot_mut(rocker).surge.charge = 100.;
        assert_eq!(g.vanguard_rhythm_aid(rocker), Some((false, 10.)));
        g.bot_mut(rocker).ability = 0.;
        assert_eq!(g.vanguard_rhythm_aid(rocker), Some((true, 10.)));
    }

    #[test]
    fn medic_keeps_working_distance_and_does_not_join_another_ally_in_the_same_space() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "hortela", true, Vec3::ZERO);
        let patient = add_bot(&mut g, "coco", true, Vec3::Z * 2.);
        let other = add_bot(&mut g, "milho", true, Vec3::new(-4., 0., -5.));
        let rival = Vec3::Z * 14.;
        g.bot_mut(patient).hp *= 0.25;
        let p = g.bot_support_goal(medic, patient, Some(rival)).unwrap();
        assert!(dist(p, g.target_pos(patient)) >= 5.5);
        assert!(dist(p, g.target_pos(other)) >= 3.2);
        assert!(dist(p, rival) >= dist(g.target_pos(medic), rival) - 0.3);
        g.bot_mut(medic).pos = p;
        assert_eq!(g.bot_support_goal(medic, patient, Some(rival)), None);
        // A healthy team does not cause the healer to crowd the tank again.
        g.bot_mut(patient).hp = g.bot(patient).hp_max;
        g.bot_mut(medic).pos = Vec3::ZERO;
        assert_eq!(g.bot_support_goal(medic, patient, None), None);
    }

    #[test]
    fn support_repositioning_does_not_chase_a_hidden_wounded_ally() {
        let mut g = team_arena();
        let medic = add_bot(&mut g, "hortela", true, Vec3::ZERO);
        let patient = add_bot(&mut g, "coco", true, Vec3::Z * 16.);
        g.bot_mut(patient).hp *= 0.20;
        assert!(g.bot_support_goal(medic, patient, None).is_some());
        g.world.obstacles.push(Obstacle {
            x: 0.,
            z: 8.,
            w: 8.,
            d: 1.,
            h: 3.,
            base: 0.,
            shape: 0,
        });
        assert_eq!(g.bot_support_goal(medic, patient, None), None);
    }
}
