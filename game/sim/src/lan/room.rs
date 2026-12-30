//! Fixed guest indices belong to the transport. Combat slots and their IDs
//! belong to the arena and survive bot takeovers and escort side switches.
use super::*;

fn roster(plant: bool) -> &'static [Hero] {
    if plant {
        &data().plants
    } else {
        &data().fighters
    }
}

impl Game {
    pub fn new_lan(config: Config, guest: Config, seed: u64) -> Result<Self, String> {
        Self::new_party(config, &[guest], seed)
    }

    /// Start a two-plant defense locally. No room, address or network
    /// connection is needed. Use the same handoff as a mid-wave departure.
    pub fn new_garden_with_bot(config: Config, plant: &str, seed: u64) -> Result<Self, String> {
        if config.mode != "defesa" {
            return Err("Modo incompatível com a dupla.".into());
        }
        let mut guest = config.clone();
        guest.plant = plant.into();
        guest.skin = Skin::Original;
        let mut game = Self::new_lan(config, guest, seed)?;
        game.drop_guest(0);
        Ok(game)
    }

    /// Only the host creates combat bodies. Validate the entire room before
    /// reserving any roster slots or selecting bot health and tactics.
    pub fn new_party(config: Config, guests: &[Config], seed: u64) -> Result<Self, String> {
        if guests.is_empty()
            || guests.len() >= config.player_limit()
            || !guests.iter().all(|c| config.same_room(c))
        {
            return Err("As escolhas da sala não coincidem.".into());
        }
        let hero_for = |c: &Config| {
            let plant = c.side == "plant";
            let id = if plant { &c.plant } else { &c.fighter };
            roster(plant).iter().find(|h| &h.id == id).unwrap()
        };
        let first = hero_for(&guests[0]);
        let mut g = Self::with_players(config, seed, Players::WithGuest(&first.id));
        let rival = guests.iter().any(|c| c.side != g.config.side);
        if g.teams && !rival {
            g.d = content::solo_team_difficulty(g.config.difficulty);
        }
        for (index, guest) in guests.iter().enumerate() {
            g.add_guest(index, guest.clone(), hero_for(guest))?;
        }
        if g.teams {
            g.balance_bot_health();
        }
        if g.duo_garden() {
            g.prepare_duo_defense();
        }
        g.relay_initial();
        Ok(g)
    }

    pub(crate) fn symmetric_bots(&self) -> bool {
        self.party_bots || self.rival_players()
    }

    fn balance_bot_health(&mut self) {
        for slot in (0..self.allies.len())
            .map(Target::Ally)
            .chain((0..self.enemies.len()).map(Target::Enemy))
        {
            if self.is_partner(slot) {
                continue;
            }
            let z = self.bot(slot);
            let hp = self.team_bot_hp(z.hero.unwrap(), z.ally);
            let z = self.bot_mut(slot);
            z.hp = hp;
            z.d.hp = hp;
            z.hp_max = hp;
        }
    }

    fn add_guest(
        &mut self,
        index: usize,
        guest: Config,
        hero: &'static Hero,
    ) -> Result<(), String> {
        let ally = self.config.side == guest.side;
        let mut player = Player::new(hero);
        let slot = if self.teams {
            let lineup = if ally { &self.allies } else { &self.enemies };
            // Preserve the role-balanced draft whenever the requested hero
            // was already selected. Repeated selections take distinct slots.
            let (n, _) = lineup
                .iter()
                .enumerate()
                .filter(|(_, z)| !self.is_human_id(z.id))
                .min_by_key(|(_, z)| {
                    (
                        z.kind != hero.id,
                        Category::of(&z.kind) != Category::of(&hero.id),
                    )
                })
                .ok_or("A equipe está completa.")?;
            self.place_guest(index, &mut player, ally);
            if ally {
                Target::Ally(n)
            } else {
                Target::Enemy(n)
            }
        } else {
            player.pos = self.duo_garden_spawn(self.player.pos);
            let face = self.core.pos - player.pos;
            player.yaw = face.x.atan2(-face.z);
            player.pitch = -0.18;
            self.allies.push(Enemy::default());
            Target::Ally(0)
        };
        let squad = self.bot(slot).squad;
        let mut proxy = self.squad_member(hero, ally, squad);
        if self.teams {
            proxy.id = self.bot(slot).id;
        }
        let id = proxy.id;
        proxy.skin = guest.skin;
        proxy.write_player(&player);
        *self.bot_mut(slot) = proxy;
        if self.host_proxy.is_none() {
            let mut body = self.squad_member(self.hero, true, squad);
            body.id = id;
            body.skin = self.config.skin;
            body.ally = ally;
            body.write_player(&self.player);
            self.host_proxy = Some(Box::new(body));
            self.partner_id = Some(id);
        }
        self.guest_ids[index] = Some(id);
        self.guests[index] = Some(Box::new(Partner {
            player,
            hero,
            config: guest,
            slot,
            input: Input::default(),
            defender: None,
            stats: Stats::default(),
            score: 0,
            perks: vec![],
            choices: None,
            seed_index: 0,
            events: vec![],
            to_host: vec![],
            picking: false,
        }));
        Ok(())
    }

    fn place_guest(&self, index: usize, player: &mut Player, ally: bool) {
        let n = self.guests[..index]
            .iter()
            .flatten()
            .filter(|p| matches!(p.slot, Target::Ally(_)) == ally)
            .count()
            + usize::from(ally);
        let offset = [0., 1.12, -1.12, 2.24][n];
        let room = self.base(ally).unwrap();
        player.pos = room.center() + Vec3::Z * offset;
        player.spawn_protection = 0.8;
        // Narrow the opening formation just enough to clear both doorposts.
        // Each runner keeps a separate lane on the way through the door.
        let door = room.center() + self.exit_direction(ally) * (room.w * 0.5);
        let face = door + Vec3::Z * (offset * 0.75) - player.pos;
        player.yaw = face.x.atan2(-face.z);
        player.pitch = -0.04;
    }

    pub fn garden_bot(&self) -> bool {
        self.guests[0].as_ref().is_some_and(|p| p.defender.is_some())
    }

    pub fn guest_id(&self, index: usize) -> Option<u64> {
        if index == 0 && self.garden_bot() {
            return None;
        }
        self.guest_ids.get(index).copied().flatten()
    }

    pub fn drop_guest(&mut self, index: usize) {
        if index == 0 && self.duo_garden() {
            // Keep the combat ID, respawn clock, upgrades and owned objects.
            // Ordinary squad bots do not have the second gardener's inventory.
            if let Some(p) = self.guests[0].as_mut().filter(|p| p.defender.is_none()) {
                p.input = Input::default();
                p.events.clear();
                p.defender = Some(Box::default());
                p.config.skin = Skin::Original;
                let slot = p.slot;
                self.bot_mut(slot).skin = Skin::Original;
                self.choose_defender_perk();
            }
            return;
        }
        if !self.teams {
            return;
        }
        let Some(p) = self.guests.get_mut(index).and_then(Option::take) else {
            return;
        };
        let id = self.bot(p.slot).id;
        // Only a human caster's view ticks these burns. Clear its pending hits
        // before retiring the controller, including on the parked host body.
        if self.host_proxy.as_ref().is_some_and(|z| z.burn_owner == id) {
            self.player.conditions.burn_until = 0.;
        }
        for z in self
            .allies
            .iter_mut()
            .chain(&mut self.enemies)
            .chain(self.host_proxy.as_deref_mut())
        {
            if z.burn_owner == id {
                z.burn = 0.;
                z.dot = 0.;
                z.burn_owner = 0;
                z.conditions.burn_until = 0.;
            }
        }
        self.guest_ids[index] = None;
        self.partner_id = self.guest_ids.into_iter().flatten().next();
        if self.partner_id.is_none() {
            self.host_proxy = None;
        }
        let z = self.bot(p.slot);
        let ally = z.ally;
        let mut bot = self.squad_member(p.hero, ally, z.squad);
        for field in &mut self.fields {
            if field.owner == id {
                field.bot_side = Some(ally);
            }
        }
        // Keep the combat ID, score and respawn timer. The AI must not
        // inherit a human's held input, dash immunity or pending command.
        let z = self.bot_mut(p.slot);
        bot.id = z.id;
        bot.hp = (z.hp / z.hp_max).clamp(0., 1.) * bot.hp_max;
        bot.pos = z.pos;
        bot.angle = z.angle;
        bot.death = z.death;
        bot.respawn_wait = z.respawn_wait;
        bot.spawn_protection = p.player.spawn_protection;
        bot.ability = p.player.power_cd;
        bot.surge = z.surge;
        bot.shield = z.shield;
        bot.shield_time = z.shield_time;
        bot.conditions = z.conditions;
        bot.burn = z.burn;
        bot.burn_owner = z.burn_owner;
        bot.dot = z.dot;
        *z = bot;
    }

    /// Bot lists follow roster order, skipping the occupied human slots.
    /// Empty names retain the automatic selection. Validate before editing.
    pub fn set_party_bots(&mut self, allies: &[String], rivals: &[String]) -> Result<(), String> {
        if !self.teams {
            return if allies.is_empty() && rivals.is_empty() {
                Ok(())
            } else {
                Err("Este modo não tem equipes de robôs.".into())
            };
        }
        let mut changes = Vec::new();
        for (ally, choices) in [(true, allies), (false, rivals)] {
            let side = if ally { &self.allies } else { &self.enemies };
            let heroes = roster(ally != self.undead);
            let slots: Vec<_> = side
                .iter()
                .enumerate()
                .filter(|(_, z)| !self.is_human_id(z.id))
                .collect();
            if choices.len() > slots.len() {
                return Err("A lista de robôs excede as vagas da equipe.".into());
            }
            let mut used = Vec::new();
            if ally {
                used.push(self.hero.id.as_str());
            }
            used.extend(
                side.iter()
                    .filter(|z| self.is_human_id(z.id))
                    .map(|z| z.kind.as_str()),
            );
            used.extend(choices.iter().map(String::as_str).filter(|s| !s.is_empty()));
            for (i, (squad, z)) in slots.into_iter().enumerate() {
                let name = choices.get(i).map_or("", String::as_str);
                let hero = if name.is_empty() {
                    if !used.contains(&z.kind.as_str()) {
                        used.push(&z.kind);
                        continue;
                    }
                    let hero = heroes
                        .iter()
                        .filter(|h| !used.contains(&h.id.as_str()))
                        .min_by_key(|h| Category::of(&h.id) != Category::of(&z.kind))
                        .ok_or("Personagem indisponível.")?;
                    used.push(&hero.id);
                    hero
                } else {
                    heroes
                        .iter()
                        .find(|h| h.id == name)
                        .ok_or("Personagem incompatível com a equipe.")?
                };
                if hero.id != z.kind {
                    changes.push((ally, squad, hero));
                }
            }
        }
        self.party_bots = true;
        self.solo_team_level = None;
        self.d = &data().difficulties[self.config.difficulty];
        self.balance_bot_health();
        for (ally, i, hero) in changes {
            let slot = if ally {
                Target::Ally(i)
            } else {
                Target::Enemy(i)
            };
            let mut bot = self.squad_member(hero, ally, i);
            bot.id = self.bot(slot).id;
            *self.bot_mut(slot) = bot;
            self.place_bot(slot, true);
        }
        Ok(())
    }

    pub(crate) fn partner_new_leg(&mut self) {
        let Some(proxy) = self.host_proxy.as_mut() else {
            return;
        };
        **proxy = Enemy {
            id: proxy.id,
            kind: proxy.kind.clone(),
            skin: proxy.skin,
            hero: proxy.hero,
            d: proxy.d.clone(),
            hp_max: proxy.hp_max,
            ally: proxy.ally,
            bot_plant: proxy.bot_plant,
            squad: proxy.squad,
            phase: proxy.phase,
            scale: 1.,
            ..Default::default()
        };
        proxy.write_player(&self.player);
        for index in 0..self.guests.len() {
            let Some(mut p) = self.guests[index].take() else {
                continue;
            };
            p.player = Player::new(p.hero);
            let ally = matches!(p.slot, Target::Ally(_));
            self.place_guest(index, &mut p.player, ally);
            p.input = Input::default();
            p.events.clear();
            p.to_host.clear();
            self.bot_mut(p.slot).write_player(&p.player);
            self.guests[index] = Some(p);
        }
    }
}
