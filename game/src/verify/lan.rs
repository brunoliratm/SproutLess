//! Run in two to four debug processes via tools/check-lan.py. Only the invitation
//! and the barriers use the temporary directory. The game uses real TCP.
use super::*;
use crate::menu::{LanAct, LanView};
use broto_sim::Skin;
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};
const MODES: [&str; 4] = ["defesa", "equipes", "dominio", "escolta"];

pub fn run(a: &mut App, g: &Device) -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let [who, mode, side, out, exchange] = args.as_slice() else {
        return Err("Use tools/check-lan.py".into());
    };
    let host = who == "host";
    let total = std::env::var("BROTO_TEST_PLAYERS")
        .ok()
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(2);
    if !(2..=4).contains(&total) || mode == "defesa" && total > 2 {
        return Err("Tamanho da sala inválido".into());
    }
    let participants = &["host", "guest", "guest2", "guest3"][..total];
    let ally = side == "ally" || who == "guest2";
    // Four-player Battle can display all three versions of Serena together.
    let host_hero = if mode == "equipes" {
        "maracuja"
    } else {
        "abacaxi"
    };
    let guest_hero = match (who.as_str(), ally, mode.as_str()) {
        ("guest2", _, _) => "maracuja",
        ("guest3", true, _) => "cebola",
        ("guest3", false, _) => "cuspidor",
        (_, true, "equipes") => "maracuja",
        (_, true, _) => "milho",
        (_, false, "equipes") => "mergulhador",
        (_, false, "dominio") => "cartografo",
        (_, false, "escolta") => "ninja",
        _ => return Err("Convidado inválido.".into()),
    };
    let dir = Path::new(exchange);
    let alternate = match mode.as_str() {
        "equipes" if total == 2 && ally => "defesa",
        "equipes" => "dominio",
        _ => "equipes",
    };
    let pick_mode = |a: &mut App, id: &str| {
        let index = broto_sim::data()
            .modes
            .iter()
            .position(|m| m.id == id)
            .ok_or("Modo inexistente")?;
        button(a, Act::Pick(index))
    };
    let index = MODES
        .iter()
        .position(|m| m == mode)
        .ok_or("Modo inválido")?;
    if !ally && index == 0 {
        return Err("Guardiões é cooperativo.".into());
    }
    let wait = |a: &mut App, ready: &dyn Fn(&App) -> bool| -> Result<(), String> {
        let start = Instant::now();
        while !ready(a) {
            if start.elapsed().as_secs() > 20 || !a.menu.toast.is_empty() {
                return Err(format!(
                    "{} em {:?} {:?} | {}",
                    who, a.menu.page, a.menu.lan.view, a.menu.toast
                ));
            }
            a.background(1. / 60.);
            thread::sleep(Duration::from_millis(4));
        }
        Ok(())
    };
    let shot = |a: &mut App, tag: &str| -> Result<(), String> {
        // Complete the drawer and camera transitions without advancing a match.
        if !a.playing() {
            a.menu.update(0.46, &a.profile.settings);
        }
        a.frame(1280, 720, 1. / 60.);
        ensure(
            unsafe { g.get_error() } == glow::NO_ERROR,
            "a tela do modo em rede",
        )?;
        crate::capture::save(
            g,
            1280,
            720,
            Path::new(out).join(format!("{mode}-{side}-{who}-{tag}.png")),
        )
        .map_err(|e| e.to_string())
    };
    button(a, Act::Go(Page::Setup))?;
    if host {
        let choice = broto_sim::data()
            .modes
            .iter()
            .position(|m| m.id == *mode)
            .unwrap();
        button(a, Act::Modes)?;
        button(a, Act::Pick(choice))?;
        shot(a, "modos")?;
        button(a, Act::Tab(Tab::Mode))?;
        button(a, Act::Tab(Tab::Character))?;
        let hero = broto_sim::data()
            .plants
            .iter()
            .position(|h| h.id == host_hero)
            .unwrap();
        button(a, Act::Pick(hero))?;
        button(a, Act::Looks(true))?;
        button(a, Act::Skin(Skin::costume(host_hero).unwrap()))?;
        button(a, Act::Tab(Tab::Arena))?;
        let map = broto_sim::data()
            .maps
            .iter()
            .position(|m| crate::profile::map_available(&a.profile.config, m))
            .unwrap();
        button(a, Act::Pick(map))?;
        shot(a, "mapas")?;
        button(a, Act::Tab(Tab::Mode))?;
        shot(a, "rede")?;
        ensure(a.menu.lan.config.mode == *mode, "a escolha do modo")?;
        let plus = Act::Lan(if mode == "defesa" {
            LanAct::Slot(0, 0)
        } else {
            LanAct::InviteMenu(true)
        });
        button(a, plus)?;
        shot(a, "escolha")?;
        ensure(
            a.menu.lan.invite_choice.is_some()
                && a.menu.hits.iter().any(|h| h.action == Act::Lan(LanAct::Invite(true)))
                && a.menu.hits.iter().any(|h| h.action == Act::Lan(LanAct::EditBot)),
            "as duas opções de convite",
        )?;
        ensure(
            a.menu.lan.act(LanAct::Invite(true)) == crate::menu::LanCmd::Host,
            "o convite",
        )?;
        a.menu.open(Page::Lan);
        a.network.local_test_room(&mut a.menu.lan)?;
        a.menu.lan_focus();
        shot(a, "convite")?;
        let code = a.menu.lan.code.clone();
        let address = a.menu.lan.address.clone();
        ensure(a.menu.lan.invite_open && !a.menu.hits.iter().any(|h| h.action == Act::Start), "código no modal")?;
        if a.menu.lan.config.mode != "defesa" {
            key(a, Key::Tab, true);
            key(a, Key::Tab, false);
            ensure(a.menu.focus == Some(Act::Lan(LanAct::Invite(true))), "Tab alcança o lado do convite")?;
        }
        key(a, Key::Escape, true);
        key(a, Key::Escape, false);
        ensure(!a.menu.lan.has_invitation() && a.network.connected(), "fechar sem encerrar a sala")?;
        button(a, Act::Tab(Tab::Character))?;
        button(a, Act::Tab(Tab::Mode))?;
        button(a, plus)?;
        button(a, Act::Lan(LanAct::Invite(true)))?;
        ensure(a.menu.lan.invite_open && a.menu.lan.code == code && a.menu.lan.address == address, "o mesmo convite")?;
        button(a, Act::Back)?;
        shot(a, "sala")?;
        fs::write(
            dir.join("nova"),
            format!("{} {}", a.menu.lan.address, a.menu.lan.code),
        )
        .map_err(|e| e.to_string())?;
        fs::rename(dir.join("nova"), dir.join("convite")).map_err(|e| e.to_string())?;
        wait(a, &|a| {
            a.menu.lan.view == LanView::Ready && a.menu.lan.guests.len() == total - 1
        })?;
        ensure(
            a.menu.lan.guests.iter().all(Option::is_some),
            "todo convidado confirmado",
        )?;
        shot(a, "pronto")?;
        wait(a, &|_| {
            participants[1..]
                .iter()
                .all(|role| dir.join(format!("{role}-ready")).exists())
        })?;
        let seats = a.menu.lan.seats.clone();
        let code = a.menu.lan.code.clone();
        button(a, Act::Modes)?;
        pick_mode(
            a,
            if total > 2 || !ally {
                "defesa"
            } else {
                "treino"
            },
        )?;
        shot(a, "limite")?;
        ensure(
            !a.menu.hits.iter().any(|h| h.action == Act::Tab(Tab::Mode))
                && a.menu.lan.seats == seats
                && a.menu.lan.config.mode == *mode,
            "limite de grupo sem desconectar nem trocar o modo",
        )?;
        button(a, Act::Back)?;
        button(a, Act::Modes)?;
        pick_mode(a, alternate)?;
        button(a, Act::Tab(Tab::Mode))?;
        ensure(
            a.menu.lan.config.mode == alternate
                && a.menu.lan.seats == seats
                && a.menu.lan.code == code,
            "a nova regra mantém a sala",
        )?;
        shot(a, "troca")?;
        wait(a, &|_| {
            participants[1..]
                .iter()
                .all(|role| dir.join(format!("{role}-changed")).exists())
        })?;
        button(a, Act::Modes)?;
        pick_mode(a, mode)?;
        button(a, Act::Tab(Tab::Mode))?;
        ensure(
            a.menu.lan.seats == seats && a.menu.lan.config.mode == *mode,
            "volta ao modo de origem",
        )?;
        button(a, Act::Lan(LanAct::Start))?;
    } else {
        button(a, Act::Lan(LanAct::Join))?;
        shot(a, "entrar")?;
        wait(a, &|_| dir.join("convite").exists())?;
        let invite = fs::read_to_string(dir.join("convite")).map_err(|e| e.to_string())?;
        for field in invite.split_whitespace() {
            a.event(
                Event::TextInput {
                    timestamp: 0,
                    window_id: 0,
                    text: field.into(),
                },
                (1280, 720),
            );
            key(a, Key::Tab, true);
            key(a, Key::Tab, false);
        }
        button(a, Act::Lan(LanAct::Connect))?;
        wait(a, &|a| a.menu.lan.view == LanView::Pick)?;
        if index > 0 {
            button(a, Act::Lan(LanAct::Ally(ally)))?;
        }
        let data = broto_sim::data();
        let hero = if ally {
            data.plants.iter().position(|h| h.id == guest_hero)
        } else {
            data.fighters.iter().position(|h| h.id == guest_hero)
        }
        .unwrap();
        button(a, Act::Lan(LanAct::Pick(hero)))?;
        if guest_hero != host_hero || who == "guest2" {
            let skin = if who == "guest2" {
                Skin::alternate(guest_hero)
            } else {
                Skin::costume(guest_hero)
            };
            button(a, Act::Looks(true))?;
            button(a, Act::Skin(skin.unwrap()))?;
        }
        shot(a, "equipe")?;
        button(a, Act::Lan(LanAct::Ready))?;
        wait(a, &|a| {
            let room = &a.menu.lan;
            room.guests.len() == total - 1 && room.guests.iter().all(Option::is_some)
        })?;
        let room = &a.menu.lan;
        ensure(
            room.guest_index
                .and_then(|i| room.guests.get(i)?.as_ref())
                .is_some_and(|c| {
                    c.side == room.config.side && crate::profile::hero(c).id == guest_hero
                }),
            "a confirmação do personagem e do time na sala",
        )?;
        shot(a, "confirmado")?;
        ensure(
            !a.menu.hits.iter().any(|h| h.action == Act::Modes),
            "modo controlado pelo anfitrião",
        )?;
        fs::write(dir.join(format!("{who}-ready")), "ok").map_err(|e| e.to_string())?;
        wait(a, &|a| a.menu.lan.config.mode == alternate)?;
        ensure(
            a.menu.lan.view == LanView::Waiting
                && crate::profile::hero(&a.menu.lan.config).id == guest_hero
                && a.menu.lan.guests.len() == total - 1,
            "o grupo e o personagem após a troca",
        )?;
        shot(a, "troca")?;
        fs::write(dir.join(format!("{who}-changed")), "ok").map_err(|e| e.to_string())?;
    }
    wait(a, &|a| a.playing())?;
    let first = a.game.as_ref().unwrap().player.pos;
    ensure(a.menu.online, "a entrada em rede")?;
    shot(a, "entrada")?;
    if matches!(mode.as_str(), "equipes" | "dominio") {
        for n in (1..=3).rev() {
            wait(a, &|a| a.network.countdown() == n)?;
            shot(a, &format!("largada-{n}"))?;
            let game = a.game.as_ref().unwrap();
            ensure(
                game.time == 0. && game.player.pos == first && game.stats.shots == 0,
                "a partida parada antes da largada",
            )?;
        }
    }
    key(a, Key::W, true);
    a.controls.mouse(MouseButton::Left, true);
    let threshold = if index == 3 { 5.55 } else { 1.65 };
    wait(a, &|a| a.game.as_ref().is_some_and(|v| v.time >= threshold))?;
    shot(a, "jogo")?;
    key(a, Key::W, false);
    a.controls.mouse(MouseButton::Left, false);
    let v = a.game.as_ref().unwrap();
    let hero = if host { host_hero } else { guest_hero };
    let expected = if who == "guest2" {
        Skin::alternate(hero).unwrap()
    } else if !host && hero == host_hero {
        Skin::Original
    } else {
        Skin::costume(hero).unwrap()
    };
    ensure(
        v.config.skin == expected,
        "o visual local depois da troca de modo",
    )?;
    let mut peers = 0;
    let mut host_outfit = usize::from(host);
    let mut guest_paint = usize::from(who == "guest2");
    for z in v
        .allies
        .iter()
        .chain(&v.enemies)
        .filter(|z| v.is_human_id(z.id))
    {
        peers += 1;
        if z.kind == host_hero && z.skin == Skin::Original {
            continue;
        }
        if z.kind == "maracuja" && Skin::alternate(&z.kind) == Some(z.skin) {
            guest_paint += 1;
            continue;
        }
        ensure(
            Skin::costume(&z.kind) == Some(z.skin),
            "o visual de cada jogador depois da largada",
        )?;
        host_outfit += usize::from(z.kind == host_hero);
    }
    ensure(host_outfit == 1, "o visual exclusivo do anfitrião")?;
    ensure(guest_paint == usize::from(total > 2), "a pintura da segunda convidada")?;
    ensure(peers + 1 == total, "os outros jogadores visíveis")?;
    if v.teams {
        ensure(
            v.config.difficulty == 2 && v.allies.len() == 3 && v.enemies.len() == 4,
            "times completos com bots no Difícil",
        )?;
        let same_team = if side == "ally" {
            total
        } else if host || ally {
            (total + 1) / 2
        } else {
            total / 2
        };
        ensure(
            v.allies.iter().filter(|z| v.is_human_id(z.id)).count() + 1 == same_team,
            "o lado escolhido por cada jogador",
        )?;
    }
    println!(
        "{mode} {side} {who} {} + {peers} | {:.1} m | {} tiros | {}",
        v.hero.id,
        first.distance(v.player.pos),
        v.stats.shots,
        v.config.skin.id()
    );
    ensure(
        v.mode == *mode
            && v.hero.id == hero
            && v.stats.shots > 0
            && first.distance(v.player.pos) > 0.4,
        "os comandos de cada PC",
    )?;
    fs::write(dir.join(who), "ok").map_err(|e| e.to_string())?;
    wait(a, &|_| {
        participants.iter().all(|role| dir.join(role).exists())
    })?;
    if mode == "defesa" {
        if host {
            let id = a.game.as_ref().unwrap().allies[0].id;
            wait(a, &|a| a.game.as_ref().is_some_and(|g| g.garden_bot()))?;
            ensure(a.playing() && a.game.as_ref().unwrap().allies[0].id == id
                && a.menu.toast == "Seu parceiro saiu. Um bot assumiu a planta.",
                "a defesa continua com a mesma planta e avisa o anfitrião")?;
            shot(a, "substituicao")?;
        } else {
            a.act(Act::Back);
            a.act(Act::Leave);
            a.act(Act::Accept);
            ensure(!a.network.connected(), "saída do convidado pelo menu")?;
        }
    }
    if mode == "equipes" {
        // Use the actual timer and result flow after all clients have moved
        // and fired. Each view must credit exactly one match, even when
        // they are on opposite teams.
        let before = a.profile.xp;
        let solo = a.profile.games;
        if host {
            let m = &mut a.game.as_mut().unwrap().mission;
            m.friendly = 18;
            m.hostile = 6;
            m.remaining = 0.15;
        }
        wait(a, &|a| a.menu.page == Page::Results)?;
        let outcome = a.game.as_ref().unwrap().over.as_ref().unwrap();
        ensure(
            outcome.won == (host || ally) && !outcome.draw,
            "o resultado visto por cada equipe",
        )?;
        let earned = u64::from(a.menu.summary.xp);
        ensure(
            !outcome.won || earned >= 100,
            "o bônus de vitória na partida em rede",
        )?;
        shot(a, "placar")?;
        a.background(0.08);
        ensure(
            a.profile.xp == before + earned && a.profile.games == solo,
            "a experiência em rede sem alterar os recordes individuais",
        )?;
        fs::write(dir.join(format!("fim-{who}")), "ok").map_err(|e| e.to_string())?;
        wait(a, &|_| {
            participants
                .iter()
                .all(|role| dir.join(format!("fim-{role}")).exists())
        })?;
    }
    Ok(())
}
