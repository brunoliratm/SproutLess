//! Match totals use the roster's stable actor ids across deaths and both escort legs.
use super::*;
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct MatchStats {
    pub kills: u32,
    pub deaths: u32,
    /// Actual enemy character HP removed, excluding shields and overkill.
    pub damage: f32,
    /// HP restored to others, damage prevented by allied shields and rhythm assists.
    pub support: f32,
    /// Points for moving or blocking the cart, capturing or contesting a flag.
    pub objective: f32,
}

impl MatchStats {
    pub fn merit(self) -> u32 {
        // Round each displayed metric first so that the ranking is reproducible
        // from the numbers visible on the results screen.
        let support = self.support.round() * 1.25;
        (self.damage.round() + support + self.objective.round() + self.kills as f32 * 40.).round()
            as u32
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MatchRow {
    pub id: u64,
    pub hero: &'static Hero,
    pub skin: Skin,
    pub friendly: bool,
    pub player: bool,
    pub stats: MatchStats,
}

#[derive(Debug, Clone, Copy)]
struct ShieldSlice {
    caster: Option<u64>,
    hp: f32,
}

/// The oldest remaining shield is consumed first. New applications that
/// merely refresh the duration confer no additional credit.
#[derive(Default)]
pub(crate) struct Scoreboard {
    actors: BTreeMap<u64, MatchStats>,
    shields: BTreeMap<u64, VecDeque<ShieldSlice>>,
}

impl Scoreboard {
    pub(crate) fn scores(&self) -> &BTreeMap<u64, MatchStats> {
        &self.actors
    }

    pub(crate) fn replace_scores(&mut self, scores: BTreeMap<u64, MatchStats>) {
        self.actors = scores;
        self.shields.clear();
    }

    // The local player is always actor zero in their own perspective.
    pub(crate) fn swap_players(&mut self, id: u64) {
        if id == 0 {
            return;
        }
        let local = self.actors.remove(&0);
        let remote = self.actors.remove(&id);
        if let Some(stats) = local {
            self.actors.insert(id, stats);
        }
        if let Some(stats) = remote {
            self.actors.insert(0, stats);
        }

        let local = self.shields.remove(&0);
        let remote = self.shields.remove(&id);
        if let Some(shields) = local {
            self.shields.insert(id, shields);
        }
        if let Some(shields) = remote {
            self.shields.insert(0, shields);
        }
        for slice in self.shields.values_mut().flatten() {
            slice.caster = match slice.caster {
                Some(0) => Some(id),
                Some(caster) if caster == id => Some(0),
                other => other,
            };
        }
    }

    fn stats(&self, id: u64) -> MatchStats {
        self.actors.get(&id).copied().unwrap_or_default()
    }

    fn damage(&mut self, actor: u64, victim: u64, actual: f32, killed: bool) {
        let s = self.actors.entry(actor).or_default();
        s.damage += actual;
        if killed {
            s.kills += 1;
            self.actors.entry(victim).or_default().deaths += 1;
            self.shields.remove(&victim);
        }
    }

    /// Any discrepancy with the current shield comes from a dispel, expiry
    /// or an uncredited personal shield. It gives no support reward.
    fn sync_shield(&mut self, id: u64, before: f32) {
        let shield = self.shields.entry(id).or_default();
        let tracked: f32 = shield.iter().map(|s| s.hp).sum();
        if tracked > before {
            Self::consume(shield, tracked - before);
        } else if before > tracked {
            shield.push_back(ShieldSlice {
                caster: None,
                hp: before - tracked,
            });
        }
    }

    fn consume(shield: &mut VecDeque<ShieldSlice>, mut amount: f32) -> Vec<ShieldSlice> {
        let mut spent = Vec::new();
        while amount > 0.00001 {
            let Some(slice) = shield.front_mut() else {
                break;
            };
            let hp = slice.hp.min(amount);
            spent.push(ShieldSlice { hp, ..*slice });
            slice.hp -= hp;
            amount -= hp;
            if slice.hp <= 0.00001 {
                shield.pop_front();
            }
        }
        spent
    }

    fn grant_shield(&mut self, caster: Option<u64>, id: u64, before: f32, after: f32) {
        self.sync_shield(id, before);
        if after > before {
            self.shields.entry(id).or_default().push_back(ShieldSlice {
                caster,
                hp: after - before,
            });
        }
    }

    fn absorb_shield(&mut self, id: u64, before: f32, absorbed: f32) {
        if absorbed <= 0. {
            return;
        }
        self.sync_shield(id, before);
        let spent = Self::consume(self.shields.get_mut(&id).unwrap(), absorbed);
        for slice in spent {
            if let Some(caster) = slice.caster {
                self.actors.entry(caster).or_default().support += slice.hp;
            }
        }
    }

    // Health and protection reset between escort rounds, match totals do not.
    pub(crate) fn clear_shields(&mut self) {
        self.shields.clear();
    }
}

impl Game {
    /// Rows correspond only to actual team members, including fallen actors.
    /// Solo modes retain their own individual summary.
    pub fn match_rows(&self) -> Vec<MatchRow> {
        if !self.teams {
            return Vec::new();
        }
        let mut rows = vec![MatchRow {
            id: 0,
            hero: self.hero,
            skin: self.config.skin,
            friendly: true,
            player: true,
            stats: self.scoreboard.stats(0),
        }];
        for (friendly, squad) in [(true, &self.allies), (false, &self.enemies)] {
            rows.extend(squad.iter().filter_map(|bot| {
                Some(MatchRow {
                    id: bot.id,
                    hero: bot.hero?,
                    skin: bot.skin,
                    friendly,
                    player: false,
                    stats: self.scoreboard.stats(bot.id),
                })
            }));
        }
        rows.sort_by_key(|row| (!row.friendly, std::cmp::Reverse(row.stats.merit()), row.id));
        rows
    }

    fn match_actor(&self, actor: Target) -> Option<u64> {
        if !self.teams {
            return None;
        }
        match actor {
            Target::Player => Some(0),
            Target::Ally(i) => self.allies.get(i).map(|z| z.id),
            Target::Enemy(i) => self.enemies.get(i).map(|z| z.id),
            _ => None,
        }
    }

    pub(crate) fn score_hit(&mut self, actor: Target, victim: Target, actual: f32, killed: bool) {
        if actual <= 0. || self.target_friendly(actor) == self.target_friendly(victim) {
            return;
        }
        if let (Some(actor), Some(victim)) = (self.match_actor(actor), self.match_actor(victim)) {
            self.scoreboard.damage(actor, victim, actual, killed);
        }
    }

    /// Use before/after HP, since the simulation handles protection, armor and
    /// difficulty. Credit the decisive hit even if bot_damage sets the outcome.
    pub(crate) fn scored_bot_damage(
        &mut self,
        actor: Option<Target>,
        victim: Target,
        damage: f32,
        from: Vec3,
        friendly: bool,
    ) {
        let tracked = actor.filter(|_| self.match_actor(victim).is_some());
        let before = tracked.map(|_| self.target_health(victim).0);
        self.bot_damage(victim, damage, from, friendly);
        if let (Some(actor), Some(before)) = (tracked, before) {
            let after = self.target_health(victim).0;
            self.score_hit(actor, victim, before - after, after <= 0.);
        }
    }

    pub(crate) fn score_support(&mut self, caster: Target, recipient: Target, actual: f32) {
        if caster == recipient
            || actual <= 0.
            || self.target_friendly(caster) != self.target_friendly(recipient)
            || self.match_actor(recipient).is_none()
        {
            return;
        }
        if let Some(id) = self.match_actor(caster) {
            self.scoreboard.actors.entry(id).or_default().support += actual;
        }
    }

    pub(crate) fn score_shield_grant(
        &mut self,
        caster: Target,
        recipient: Target,
        before: f32,
        after: f32,
    ) {
        if let Some(id) = self.match_actor(recipient) {
            let source = self.match_actor(caster).filter(|&source| source != id);
            self.scoreboard.grant_shield(source, id, before, after);
        }
    }

    pub(crate) fn score_shield_absorbed(&mut self, recipient: Target, before: f32, absorbed: f32) {
        if let Some(id) = self.match_actor(recipient) {
            self.scoreboard.absorb_shield(id, before, absorbed);
        }
    }

    pub(crate) fn score_objective(&mut self, actor: Target, share: f32) {
        if share > 0. {
            if let Some(id) = self.match_actor(actor) {
                self.scoreboard.actors.entry(id).or_default().objective += share * 25.;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arena(mode: &str) -> Game {
        let mut g = Game::new(
            Config {
                mode: mode.into(),
                plant: "milho".into(),
                ..Default::default()
            },
            192,
        );
        if mode != "escolta" {
            g.world.bases = None;
        }
        g.player.spawn_protection = 0.;
        for bot in g.allies.iter_mut().chain(&mut g.enemies) {
            bot.spawn_protection = 0.;
        }
        g
    }

    // Let the ordinary simulation expire protection and boosts while nobody
    // can fire or activate another ability.
    fn advance_quietly(g: &mut Game, steps: usize) {
        for bot in g.allies.iter_mut().chain(&mut g.enemies) {
            bot.frozen = 100.;
        }
        for _ in 0..steps {
            g.step(0.2, &Input::default());
        }
    }

    #[test]
    fn perspectives_swap_both_totals_and_shield_credits() {
        let mut board = Scoreboard::default();
        let id = 17;
        board.damage(0, id, 30., false);
        board.damage(id, 0, 20., false);
        board.grant_shield(Some(id), 0, 0., 25.);
        board.grant_shield(Some(0), id, 0., 30.);
        board.swap_players(id);
        assert_eq!(board.stats(0).damage, 20.);
        assert_eq!(board.stats(id).damage, 30.);
        board.absorb_shield(id, 25., 10.);
        board.absorb_shield(0, 30., 15.);
        assert_eq!(board.stats(0).support, 10.);
        assert_eq!(board.stats(id).support, 15.);
        board.swap_players(id);
        assert_eq!(board.stats(0).damage, 30.);
        assert_eq!(board.stats(0).support, 15.);
        assert_eq!(board.stats(id).damage, 20.);
        assert_eq!(board.stats(id).support, 10.);
    }

    #[test]
    fn actual_damage_and_death_count_at_the_decisive_hit() {
        let mut g = arena("equipes");
        g.mission.friendly = g.mission.goal_score - 1;
        let id = g.enemies[0].id;
        g.enemies[0].hp = 12.;
        g.enemies[0].shield = 15.;
        assert_eq!(g.hit(0, 10., false, "gun"), 0.);
        assert_eq!(g.scoreboard.stats(0).damage, 0.);
        assert_eq!(g.hit(0, 500., false, "gun"), 12.);
        assert!(g.over.as_ref().unwrap().won);
        assert_eq!(g.scoreboard.stats(0).kills, 1);
        assert_eq!(g.scoreboard.stats(0).damage, 12.);
        assert_eq!(g.scoreboard.stats(id).deaths, 1);
        g.hit(1, 1000., false, "gun");
        assert_eq!(g.scoreboard.stats(0).kills, 1);
    }

    #[test]
    fn rival_credited_for_decisive_kill_of_the_player() {
        let mut g = arena("equipes");
        g.mission.hostile = g.mission.goal_score - 1;
        let id = g.enemies[0].id;
        g.player.hp = 7.;
        g.scored_bot_damage(
            Some(Target::Enemy(0)),
            Target::Player,
            500.,
            Vec3::ZERO,
            false,
        );
        assert!(!g.over.as_ref().unwrap().won);
        assert_eq!(g.scoreboard.stats(id).damage, 7.);
        assert_eq!(g.scoreboard.stats(id).kills, 1);
        assert_eq!(g.scoreboard.stats(0).deaths, 1);
    }

    #[test]
    fn healing_and_shields_credit_only_real_help_to_other_characters() {
        let mut g = arena("equipes");
        let target = Target::Ally(0);
        let hp = g.allies[0].hp_max;
        g.allies[0].hp = hp - 15.;
        assert_eq!(g.restore_by(Some(Target::Player), target, 200.), 15.);
        assert_eq!(g.restore_by(Some(Target::Player), target, 200.), 0.);
        g.player.hp -= 10.;
        g.restore_by(Some(Target::Player), Target::Player, 10.);
        // Both casters contribute shield, but only the absorbed portion counts.
        let helper = Target::Ally(1);
        let helper_id = g.allies[1].id;
        g.shield_target(Target::Player, target, 20., 1.);
        g.shield_target(helper, target, 35., 1.);
        advance_quietly(&mut g, 3);
        assert_eq!(g.allies[0].shield, 35.);
        // A different caster renews exactly the same shield. It survives its
        // original deadline but its remaining HP keeps the original owners.
        g.shield_target(Target::Player, target, 35., 4.);
        advance_quietly(&mut g, 3);
        assert_eq!(g.allies[0].shield, 35.);
        assert_eq!(g.scoreboard.stats(0).support, 15.);
        assert_eq!(g.scoreboard.stats(helper_id).support, 0.);
        // The two casters should absorb exactly 20 + 5 after difficulty scaling.
        let hit = 25. / g.d.damage;
        g.scored_bot_damage(Some(Target::Enemy(0)), target, hit, Vec3::ZERO, false);
        assert_eq!(g.allies[0].shield, 10.);
        assert_eq!(g.allies[0].hp, hp);
        assert_eq!(g.scoreboard.stats(0).support, 35.);
        assert_eq!(g.scoreboard.stats(helper_id).support, 5.);
        // Let the renewed shield actually expire on the game clock.
        advance_quietly(&mut g, 18);
        assert_eq!(g.allies[0].shield_time, 0.);
        assert_eq!(g.allies[0].shield, 0.);
        assert_eq!(g.scoreboard.stats(helper_id).support, 5.);
        g.shield_target(target, target, 30., 4.);
        let hit = 30. / g.d.damage;
        g.scored_bot_damage(Some(Target::Enemy(0)), target, hit, Vec3::ZERO, false);
        assert_eq!(g.allies[0].shield, 0.);
        assert_eq!(g.scoreboard.stats(helper_id).support, 5.);
    }

    #[test]
    fn rhythm_credits_only_effective_recovery_and_boosted_weapon_damage() {
        use crate::aid::tests::{add_bot, team_arena};
        let mut g = team_arena();
        g.world.bases = None;
        g.world.walkable.clear();
        let caster = add_bot(&mut g, "roqueiro", false, Vec3::ZERO);
        let shooter = add_bot(&mut g, "marujo", false, Vec3::X * 3.);
        let victim = add_bot(&mut g, "bambu", true, Vec3::Z * 5.);
        let caster_id = g.actor_id(caster);

        g.bot_mut(shooter).hp -= 12.;
        g.start_rhythm(caster);
        assert_eq!(g.scoreboard.stats(caster_id).support, 0.);
        g.end_rhythm(caster_id);
        assert_eq!(g.scoreboard.stats(caster_id).support, 12.);
        assert_eq!(g.bot(shooter).speed_up, 0.);
        g.start_rhythm(caster);
        assert!(g.bot(shooter).speed_up > 0.);
        assert_eq!(g.bot(shooter).boost_owner, Some(caster_id));
        assert_eq!(g.scoreboard.stats(caster_id).support, 12.);

        let before = g.bot(victim).hp;
        g.weapon_damage(shooter, victim, 25., Vec3::ZERO);
        let loss = before - g.bot(victim).hp;
        let supported = 12. + loss * 0.22;
        assert!(loss > 0.);
        assert!((g.scoreboard.stats(caster_id).support - supported).abs() < 0.0001);
        // The caster's own boosted shots do not generate support points.
        g.weapon_damage(caster, victim, 25., Vec3::ZERO);
        assert!((g.scoreboard.stats(caster_id).support - supported).abs() < 0.0001);

        advance_quietly(&mut g, 34);
        assert_eq!(g.bot(shooter).speed_up, 0.);
        let before = g.bot(victim).hp;
        g.weapon_damage(shooter, victim, 25., Vec3::ZERO);
        assert!(g.bot(victim).hp < before);
        assert!((g.scoreboard.stats(caster_id).support - supported).abs() < 0.0001);
    }

    #[test]
    fn scoreboard_skins_distinguish_players_on_the_same_hero_in_both_views() {
        let host = Config {
            mode: "equipes".into(),
            plant: "maracuja".into(),
            skin: Skin::Aurora,
            ..Default::default()
        };
        let guest = Config {
            skin: Skin::Original,
            ..host.clone()
        };
        let rival = Config {
            side: "zombie".into(),
            fighter: "mergulhador".into(),
            skin: Skin::Abyss,
            ..host.clone()
        };
        let mut game = Game::new_party(host, &[guest.clone(), rival], 192).unwrap();
        let id = game.guest_id(0).unwrap();
        let rival_id = game.guest_id(1).unwrap();
        let mut client = Game::new_replica(guest, 192, id).unwrap();
        client
            .apply_snapshot(&game.guest_snapshot(0).unwrap())
            .unwrap();
        for (view, equipped, plain) in [(&game, 0, id), (&client, id, 0)] {
            let rows = view.match_rows();
            let portrait = |id| {
                let row = rows.iter().find(|r| r.id == id).unwrap();
                row.skin.portrait(&row.hero.id)
            };
            assert_eq!(portrait(equipped), "skin-aurora");
            assert_eq!(portrait(plain), "maracuja");
            assert_eq!(portrait(rival_id), "skin-abissal");
            assert!(rows
                .iter()
                .filter(|r| r.id != 0 && !view.is_human_id(r.id))
                .all(|bot| bot.skin == Skin::Original));
        }
    }

    #[test]
    fn objective_shares_and_match_totals_survive_escort_rounds_and_reordering() {
        let mut g = arena("escolta");
        let id = g.allies[0].id;
        g.credit_objective_surge(true, [true, false, false, false], true, 2.);
        g.score_hit(Target::Player, Target::Enemy(0), 90., true);
        g.score_hit(Target::Ally(0), Target::Enemy(0), 40., false);
        let before = g.match_rows();
        let leg = g.mission.cart.result();
        g.start_escort(!g.mission.cart.attacking, Some(leg));
        g.allies.swap(0, 1);
        g.score_objective(Target::Ally(1), 1.);
        assert_eq!(g.scoreboard.stats(id).objective, 50.);
        assert_eq!(g.scoreboard.stats(0).objective, 25.);
        assert_eq!(g.scoreboard.stats(0).kills, 1);
        assert!(before.iter().any(|r| r.id == id && r.stats.damage == 40.));
        assert!(g
            .match_rows()
            .iter()
            .any(|r| r.id == id && r.stats.damage == 40.));
        assert_eq!(g.match_rows().len(), 8);
        assert!(Game::new(Config::default(), 1).match_rows().is_empty());
    }

    #[test]
    fn merit_values_support_and_objective_even_without_kills() {
        let fighter = MatchStats {
            kills: 4,
            damage: 450.,
            ..Default::default()
        };
        let healer = MatchStats {
            damage: 120.,
            support: 410.,
            ..Default::default()
        };
        let objective = MatchStats {
            damage: 200.,
            objective: 435.,
            ..Default::default()
        };
        assert!(healer.merit() > fighter.merit());
        assert!(objective.merit() > fighter.merit());
    }
}
