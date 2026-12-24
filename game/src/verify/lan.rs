//! Run in two debug processes via tools/check-lan.py. Only the invitation
//! and the barriers use the temporary directory. The game uses real TCP.
use super::*;
use crate::menu::{LanAct, LanView};
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};
const MODES: [&str; 4] = ["defesa", "equipes", "dominio", "escolta"];

fn button(a: &mut App, act: Act) -> Result<(), String> {
    a.menu.age = 1.;
    a.frame(1280, 720, 0.016);
    let r = a
        .menu
        .hits
        .iter()
        .find(|h| h.action == act)
        .ok_or_else(|| {
            format!(
                "Sem {act:?} na tela {:?} ({:?})",
                a.menu.page, a.menu.lan.view
            )
        })?
        .rect;
    let f = a.paint.frame;
    click(
        a,
        MouseButton::Left,
        ((r.x + r.w * 0.5 - f.x) * 1280. / f.w) as i32,
        ((r.y + r.h * 0.5 - f.y) * 720. / f.h) as i32,
    );
    Ok(())
}

pub fn run(a: &mut App, g: &Device) -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let [who, mode, side, out, exchange] = args.as_slice() else {
        return Err("Use tools/check-lan.py".into());
    };
    let host = who == "host";
    let ally = side == "ally";
    let guest_hero = match (ally, mode.as_str()) {
        (true, _) => "milho",
        (false, "equipes") => "medico",
        (false, "dominio") => "cartografo",
        (false, "escolta") => "ninja",
        _ => return Err("Convidado inválido.".into()),
    };
    let dir = Path::new(exchange);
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
        a.menu.age = 1.;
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
    button(a, Act::Go(Page::Lan))?;
    if host {
        shot(a, "rede")?;
        button(a, Act::Lan(LanAct::Create))?;
        button(a, Act::Lan(LanAct::Pick(index)))?;
        shot(a, "modos")?;
        button(a, Act::Lan(LanAct::Tab(Tab::Character)))?;
        button(a, Act::Lan(LanAct::Pick(0)))?;
        button(a, Act::Lan(LanAct::Tab(Tab::Arena)))?;
        button(a, Act::Lan(LanAct::Pick(index)))?;
        shot(a, "mapas")?;
        ensure(a.menu.lan.config.mode == *mode, "a escolha do modo")?;
        ensure(
            a.menu
                .hits
                .iter()
                .any(|h| h.action == Act::Lan(LanAct::Host)),
            "o comando de abrir sala",
        )?;
        a.network.local_test_room(&mut a.menu.lan)?;
        a.menu.lan_focus();
        shot(a, "sala")?;
        fs::write(
            dir.join("nova"),
            format!("{} {}", a.menu.lan.address, a.menu.lan.code),
        )
        .map_err(|e| e.to_string())?;
        fs::rename(dir.join("nova"), dir.join("convite")).map_err(|e| e.to_string())?;
        wait(a, &|a| a.menu.lan.view == LanView::Ready)?;
        shot(a, "pronto")?;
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
        shot(a, "equipe")?;
        button(a, Act::Lan(LanAct::Ready))?;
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
    let hero = if host { "abacaxi" } else { guest_hero };
    let squad = if ally { &v.allies } else { &v.enemies };
    let other = squad
        .iter()
        .find(|z| Some(z.id) == v.partner_id())
        .ok_or("Parceiro ausente")?;
    println!(
        "{mode} {side} {who} {} + {} | {:.1} m | {} tiros",
        v.hero.id,
        other.kind,
        first.distance(v.player.pos),
        v.stats.shots
    );
    ensure(
        v.mode == *mode
            && v.hero.id == hero
            && v.stats.shots > 0
            && first.distance(v.player.pos) > 0.4,
        "os comandos de cada PC",
    )?;
    fs::write(dir.join(who), "ok").map_err(|e| e.to_string())?;
    let peer = if host { "guest" } else { "host" };
    wait(a, &|_| dir.join(peer).exists())?;
    if mode == "equipes" {
        // Use the actual timer and result flow after both clients have moved
        // and fired. Both views must credit exactly one match, even when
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
        wait(a, &|_| dir.join(format!("fim-{peer}")).exists())?;
    }
    Ok(())
}
