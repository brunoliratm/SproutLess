//! Local smoke test for the installed binary. All input is injected directly
//! into the hidden game. No window or user profile is used.
#[cfg(debug_assertions)]
pub mod film;
#[cfg(debug_assertions)]
pub mod lan;
use crate::{
    app::App,
    gpu::Device,
    menu::{Act, Page, Tab},
};
use glow::HasContext;
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::{Mod, Scancode as Key},
    mouse::MouseButton,
};
fn key(a: &mut App, k: Key, down: bool) {
    let e = if down {
        Event::KeyDown {
            timestamp: 0,
            window_id: 0,
            keycode: None,
            scancode: Some(k),
            keymod: Mod::NOMOD,
            repeat: false,
        }
    } else {
        Event::KeyUp {
            timestamp: 0,
            window_id: 0,
            keycode: None,
            scancode: Some(k),
            keymod: Mod::NOMOD,
            repeat: false,
        }
    };
    a.event(e, (1280, 720));
}
fn click(a: &mut App, b: MouseButton, x: i32, y: i32) {
    a.event(
        Event::MouseButtonDown {
            timestamp: 0,
            window_id: 0,
            which: 0,
            mouse_btn: b,
            clicks: 1,
            x,
            y,
        },
        (1280, 720),
    );
    a.event(
        Event::MouseButtonUp {
            timestamp: 0,
            window_id: 0,
            which: 0,
            mouse_btn: b,
            clicks: 1,
            x,
            y,
        },
        (1280, 720),
    );
}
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

fn select_mode(a: &mut App, id: &str) -> Result<(), String> {
    let index = broto_sim::data()
        .modes
        .iter()
        .position(|m| m.id == id)
        .ok_or_else(|| format!("Modo ausente no catálogo: {id}"))?;
    let button = a
        .menu
        .hits
        .iter()
        .find(|h| h.action == Act::Modes)
        .ok_or_else(|| format!("Seletor de modo ausente: {id}"))?
        .rect;
    click(a, MouseButton::Left, button.cx() as i32, button.cy() as i32);
    a.frame(1280, 720, 0.05);
    let previous = a.profile.config.mode.clone();
    pick_card(a, index, id)?;
    a.frame(1280, 720, 0.05);
    ensure(
        a.profile.config.mode == previous
            && a.menu.mode_preview.is_some_and(|m| m.index == index)
            && a.menu.backdrop(&a.profile).figures.is_empty()
            && !a.menu.hits.iter().any(|h| h.action == Act::Start),
        "a leitura do modo antes de confirmar, sem personagens da sala",
    )?;
    let ok = a
        .menu
        .hits
        .iter()
        .find(|h| h.action == Act::Tab(Tab::Mode))
        .ok_or("Selecionar modo ausente")?
        .rect;
    click(a, MouseButton::Left, ok.cx() as i32, ok.cy() as i32);
    ensure(
        a.menu.mode_preview.is_none() && a.profile.config.mode == id,
        &format!("seleção de {id} por clique"),
    )
}

fn pick_card(a: &mut App, index: usize, id: &str) -> Result<(), String> {
    let rect = a
        .menu
        .hits
        .iter()
        .find(|h| h.action == Act::Pick(index))
        .ok_or_else(|| format!("Cartão sem área de clique: {id}"))?
        .rect;
    click(
        a,
        MouseButton::Left,
        rect.cx().round() as i32,
        rect.cy().round() as i32,
    );
    Ok(())
}

fn ensure(test: bool, what: &str) -> Result<(), String> {
    if test {
        Ok(())
    } else {
        Err(format!("Falha ao verificar {what}"))
    }
}
// Let the simulation, including plants and the countdown, run between
// captured frames. This is also used by the installed offline smoke test.
fn prepare_until(game: &mut broto_sim::Game, seconds: f32) {
    for _ in 0..124 {
        let dt = game.mission.prep - seconds;
        if dt < 0.0001 {
            return;
        }
        game.step(dt.min(0.25), &broto_sim::Input::default());
        game.events.clear();
    }
    panic!("A preparação não chegou a {seconds} s");
}

pub fn run(a: &mut App, g: &Device, save: bool) -> Result<(), String> {
    #[cfg(debug_assertions)]
    if save {
        std::fs::create_dir_all("/tmp/broto-bravo-verificacao").map_err(|e| e.to_string())?;
    }
    let shot = |a: &mut App, name: &str| -> Result<(), String> {
        for _ in 0..4 {
            a.frame(1280, 720, 0.05);
        }
        #[cfg(debug_assertions)]
        if save {
            crate::capture::save(
                g,
                1280,
                720,
                format!("/tmp/broto-bravo-verificacao/pc-{name}.png"),
            )
            .map_err(|e| e.to_string())?;
        }
        let err = unsafe { g.get_error() };
        ensure(err == 0, &format!("{name} em OpenGL ({err})"))
    };
    if save {
        a.menu.age = 1.;
    }
    shot(a, "inicio")?;
    ensure(!a.menu.hits.iter().any(|h| h.action == Act::Release), "sem aviso quando a versão está em dia")?;
    #[cfg(debug_assertions)]
    if save {
        a.menu.new_version = Some("v1.5.10".into());
        shot(a, "atualizacao")?;
        ensure(a.menu.hits.iter().any(|h| h.action == Act::Release)
            && a.menu.focus == Some(Act::Go(Page::Setup)), "o aviso não toma o foco de Jogar")?;
        key(a, Key::Right, true);
        key(a, Key::Right, false);
        ensure(a.menu.focus == Some(Act::Release), "o aviso pelo teclado")?;
        key(a, Key::Left, true);
        key(a, Key::Left, false);
        a.menu.new_version = None;
        ensure(a.menu.focus == Some(Act::Go(Page::Setup)), "o retorno para Jogar")?;
    }
    use crate::menu::{LanAct, LanView};
    ensure(
        !a.menu.hits.iter().any(|h| h.action == Act::Go(Page::Lan)),
        "uma só entrada para jogar",
    )?;
    key(a, Key::Return, true);
    key(a, Key::Return, false);
    ensure(a.menu.page == Page::Setup, "a navegação por teclado")?;
    shot(a, "modo")?;
    let original = a.profile.config.clone();
    select_mode(a, "equipes")?;
    shot(a, "sala")?;
    ensure(
        a.menu
            .hits
            .iter()
            .filter(|h| matches!(h.action, Act::Lan(LanAct::Slot(..))))
            .count()
            == 3
            && !a
                .menu
                .hits
                .iter()
                .any(|h| matches!(h.action, Act::Difficulty(_))),
        "três vagas aliadas sem seletor de dificuldade",
    )?;
    a.act(Act::Lineup(true));
    shot(a, "rivais")?;
    ensure(
        a.menu
            .hits
            .iter()
            .filter(|h| matches!(h.action, Act::Lan(LanAct::Slot(1, _))))
            .count()
            == 4,
        "quatro vagas rivais",
    )?;
    a.act(Act::Lineup(false));
    a.frame(1280, 720, 0.05);
    let slot = a
        .menu
        .hits
        .iter()
        .find(|h| h.action == Act::Lan(LanAct::Slot(0, 0)))
        .unwrap()
        .rect;
    click(a, MouseButton::Left, slot.cx() as i32, slot.cy() as i32);
    shot(a, "convidar")?;
    ensure(
        a.menu.lan.invite_choice == Some((0, 0))
            && !a.menu.hits.iter().any(|h| h.action == Act::Start),
        "convite em primeiro plano",
    )?;
    a.act(Act::Start);
    ensure(!a.playing(), "o convite bloqueia o início da partida")?;
    click(a, MouseButton::Left, 1095, 665);
    ensure(!a.playing() && !a.menu.lan.has_invitation(), "clique fora fecha sem iniciar")?;
    button(a, Act::Lan(LanAct::Slot(0, 0)))?;
    a.frame(1280, 720, 0.05);
    for action in [Act::Lan(LanAct::EditBot), Act::Lan(LanAct::Invite(true))] {
        key(a, Key::Tab, true);
        key(a, Key::Tab, false);
        ensure(a.menu.focus == Some(action), "Tab percorre o menu da vaga")?;
    }
    key(a, Key::Escape, true);
    key(a, Key::Escape, false);
    ensure(!a.menu.lan.has_invitation() && a.menu.page == Page::Setup, "fechar o convite")?;
    button(a, Act::Lan(LanAct::Slot(0, 0)))?;
    button(a, Act::Lan(LanAct::EditBot))?;
    shot(a, "bot")?;
    ensure(a.menu.lan.is_editing(), "escolha de bot aliado")?;
    button(a, Act::Lan(LanAct::Bot(Some(1))))?;
    shot(a, "time")?;
    button(a, Act::Lan(LanAct::Slot(0, 0)))?;
    shot(a, "remover-bot")?;
    button(a, Act::Lan(LanAct::EditBot))?;
    ensure(a.menu.focus == Some(Act::Lan(LanAct::Bot(Some(1)))), "trocar mantém o bot atual em foco")?;
    button(a, Act::Lan(LanAct::Bot(Some(2))))?;
    ensure(a.menu.lan.bots[0][0] == broto_sim::data().plants[2].id, "trocar o bot na vaga")?;
    button(a, Act::Lan(LanAct::Slot(0, 0)))?;
    button(a, Act::Lan(LanAct::Bot(None)))?;
    shot(a, "vaga-livre")?;
    ensure(
        a.menu.lan.bots[0][0].is_empty()
            && a.menu.backdrop(&a.profile).figures.len() == 1,
        "remover o aliado libera a vaga",
    )?;
    button(a, Act::Lan(LanAct::Slot(0, 0)))?;
    button(a, Act::Lan(LanAct::EditBot))?;
    button(a, Act::Lan(LanAct::Bot(Some(1))))?;
    ensure(!a.menu.lan.bots[0][0].is_empty(), "o bot escolhido")?;
    for (side, picks) in [(0, &[7, 10][..]), (1, &[8, 4, 0, 10][..])] {
        a.act(Act::Lineup(side == 1));
        for (i, &choice) in picks.iter().enumerate() {
            let slot = i + usize::from(side == 0);
            a.act(Act::Lan(LanAct::Slot(side, slot)));
            a.act(Act::Lan(LanAct::EditBot));
            a.act(Act::Lan(LanAct::Bot(Some(choice))));
        }
        shot(
            a,
            if side == 0 {
                "sala-cheia"
            } else {
                "sala-rival"
            },
        )?;
        ensure(
            a.menu.backdrop(&a.profile).figures.len() == 4,
            "quatro personagens no mesmo cenário",
        )?;
    }
    a.act(Act::Lineup(false));
    let lineup = a.menu.lan.active_bots();
    let chosen = a.profile.config.clone();
    let reduced = a.profile.settings.reduced;
    a.profile.settings.reduced = true;
    a.act(Act::Modes);
    a.frame(1280, 720, 0.05);
    ensure(
        a.menu
            .mode_preview
            .is_some_and(|v| v.paused && v.elapsed == 0.),
        "mídia pausada com movimento reduzido",
    )?;
    key(a, Key::Tab, true);
    key(a, Key::Tab, false);
    ensure(
        a.menu.tab == Tab::Mode && a.menu.mode_preview.is_some(),
        "Tab permanece na seleção de modos",
    )?;
    key(a, Key::Return, true);
    key(a, Key::Return, false);
    ensure(
        a.menu.mode_preview.is_some() && a.menu.focus == Some(Act::Tab(Tab::Mode)),
        "Enter permite ler antes de selecionar",
    )?;
    a.act(Act::Back);
    a.profile.settings.reduced = reduced;
    a.act(Act::Modes);
    let initial = a.menu.mode_preview.unwrap().index;
    a.act(Act::Random);
    let draft = a.menu.mode_preview.unwrap();
    ensure(draft.index != initial, "sorteio troca somente a prévia")?;
    a.act(Act::Start);
    ensure(
        a.menu.page == Page::Setup && a.game.is_none(),
        "não iniciar na leitura",
    )?;
    if !draft.paused {
        a.act(Act::ToggleClip);
    }
    shot(a, "modos-pausa")?;
    ensure(
        a.menu
            .mode_preview
            .is_some_and(|v| v.elapsed == draft.elapsed),
        "pausa do vídeo",
    )?;
    a.act(Act::ToggleClip);
    a.menu.focus = Some(Act::Pick(initial));
    shot(a, "modos")?;
    ensure(
        a.menu
            .mode_preview
            .is_some_and(|v| v.index == draft.index && v.elapsed > draft.elapsed),
        "foco não troca o vídeo",
    )?;
    key(a, Key::Escape, true);
    key(a, Key::Escape, false);
    ensure(
        a.menu.mode_preview.is_none()
            && a.profile.config.mode == chosen.mode
            && a.profile.config.map == chosen.map
            && a.menu.lan.active_bots() == lineup,
        "cancelar troca de modo preserva a sala",
    )?;
    #[cfg(debug_assertions)]
    if save {
        a.act(Act::Modes);
        for (i, mode) in broto_sim::data().modes.iter().enumerate() {
            a.act(Act::Pick(i));
            a.menu.focus = Some(Act::Pick(i));
            a.menu.mode_preview.as_mut().unwrap().elapsed = 1.8;
            shot(a, &format!("modos-{}", mode.id))?;
        }
        a.act(Act::Back);
    }
    // Browsing a solo mode and a co-op mode must not discard either lineup.
    for id in ["infinito", "defesa", "equipes"] {
        a.frame(1280, 720, 0.05);
        select_mode(a, id)?;
        a.frame(1280, 720, 0.05);
        a.mouse_down(
            glam::Vec2::new(1095. / 1280., 665. / 720.),
            MouseButton::Left,
            2,
        );
        a.mouse_up(MouseButton::Left);
        ensure(
            a.menu.page == Page::Setup && a.menu.lan.active_bots() == lineup,
            "duplo clique não inicia e as equipes continuam configuradas",
        )?;
    }
    // The co-op seat is independent of both 4v4 drafts, even offline.
    a.frame(1280, 720, 0.05);
    select_mode(a, "defesa")?;
    button(a, Act::Lan(LanAct::Slot(0, 0)))?;
    shot(a, "convite-guardioes")?;
    button(a, Act::Lan(LanAct::EditBot))?;
    button(a, Act::Lan(LanAct::Bot(Some(6))))?;
    shot(a, "dupla-guardioes")?;
    ensure(
        !a.network.connected() && a.menu.backdrop(&a.profile).figures.len() == 2,
        "a dupla de Guardiões não depende da rede",
    )?;
    button(a, Act::Start)?;
    ensure(
        a.playing() && !a.menu.online && a.game.as_ref().is_some_and(|g|
            g.garden_bot() && g.allies[0].hero.as_ref().is_some_and(|h| h.id == broto_sim::data().plants[6].id)
        ),
        "o parceiro escolhido entrou na defesa",
    )?;
    shot(a, "defesa-com-bot")?;
    a.act(Act::Back);
    a.act(Act::Leave);
    a.act(Act::Accept);
    button(a, Act::Lan(LanAct::Slot(0, 0)))?;
    button(a, Act::Lan(LanAct::Bot(None)))?;
    a.frame(1280, 720, 0.05);
    ensure(
        a.menu.lan.garden_bot.is_none() && a.menu.lan.active_bots() == lineup
            && a.menu.backdrop(&a.profile).figures.len() == 1,
        "remover o parceiro em Guardiões preserva os times",
    )?;
    select_mode(a, "equipes")?;
    for (tab, tag) in [
        (Tab::Character, "selecionar-personagem"),
        (Tab::Arena, "selecionar-mapa"),
    ] {
        a.act(Act::Tab(tab));
        shot(a, tag)?;
        ensure(
            !a.menu.hits.iter().any(|h| h.action == Act::Start)
                && a.menu.pick(glam::Vec2::new(1095., 665.)).map(|h| h.action)
                    == Some(Act::Tab(Tab::Mode)),
            "Selecionar ocupa o lugar de Iniciar",
        )?;
        a.act(Act::Start);
        ensure(
            !a.playing(),
            "nenhum atalho inicia a partida durante a escolha",
        )?;
        click(a, MouseButton::Left, 1095, 665);
        a.frame(1280, 720, 0.05);
        ensure(
            a.menu.page == Page::Setup
                && a.menu.tab == Tab::Mode
                && a.menu.lan.active_bots() == lineup
                && a.menu.backdrop(&a.profile).figures.len() == 4
                && a.menu.hits.iter().any(|h| h.action == Act::Start),
            "Selecionar volta à equipe completa antes de iniciar",
        )?;
    }
    a.menu.lan.bots = Default::default();
    a.act(Act::Lan(LanAct::Join));
    shot(a, "rede")?;
    ensure(
        a.menu.page == Page::Lan && a.menu.lan.view == LanView::Join,
        "entrar na sala",
    )?;
    a.act(Act::Back);
    ensure(a.menu.page == Page::Setup, "voltar à sala")?;
    a.profile.config = original;
    a.menu.lan.sync(&a.profile.config);
    shot(a, "modo")?;
    #[cfg(debug_assertions)]
    if save {
        let config = a.profile.config.clone();
        for mode in broto_sim::data().modes.iter().filter(|m| m.teams) {
            select_mode(a, &mode.id)?;
            shot(a, &mode.id)?;
            for (w, h) in [(1152, 720), (960, 720), (1280, 540), (800, 450)] {
                a.frame(w, h, 0.05);
                crate::capture::save(
                    g,
                    w,
                    h,
                    format!("/tmp/broto-bravo-verificacao/pc-{}-{w}x{h}.png", mode.id),
                )
                .map_err(|e| e.to_string())?;
                ensure(unsafe { g.get_error() } == 0, "desenho de modo em equipe")?;
            }
            a.frame(1280, 720, 0.05);
        }
        a.profile.config.mode = "escolta".into();
        a.act(Act::Tab(Tab::Arena));
        for id in ["farol", "neon"] {
            a.profile.config.map = id.into();
            shot(a, &format!("rotas-{id}"))?;
            for (w, h) in [(960, 720), (1280, 540), (800, 450)] {
                a.frame(w, h, 0.05);
                crate::capture::save(
                    g,
                    w,
                    h,
                    format!("/tmp/broto-bravo-verificacao/pc-rotas-{id}-{w}x{h}.png"),
                )
                .map_err(|e| e.to_string())?;
                ensure(
                    unsafe { g.get_error() } == 0,
                    "cartões das rotas de Escolta",
                )?;
            }
            a.frame(1280, 720, 0.05);
        }
        a.act(Act::Tab(Tab::Character));
        a.act(Act::Side(true));
        shot(a, "selecao-zumbis")?;
        for (index, hero) in broto_sim::data().fighters.iter().enumerate() {
            pick_card(a, index, &hero.id)?;
            ensure(
                a.profile.config.fighter == hero.id,
                &format!("seleção de {} por clique", hero.name),
            )?;
            a.frame(1280, 720, 0.05);
        }
        click(a, MouseButton::Left, 183, 467);
        ensure(
            a.profile.config.fighter == "apicultor",
            "a escolha do suporte zumbi",
        )?;
        shot(a, "selecao-apicultor")?;
        let preview = |a: &App| a.menu.backdrop(&a.profile).figures[0].state.surge;
        key(a, Key::C, true);
        shot(a, "selecao-surto-entrada")?;
        ensure(
            (0.01..0.99).contains(&preview(a)),
            "a transformação gradual no menu",
        )?;
        shot(a, "selecao-surto")?;
        ensure(preview(a) == 1., "a prévia do Surto ao segurar a tecla")?;
        key(a, Key::C, false);
        for _ in 0..10 {
            a.frame(1280, 720, 0.05);
        }
        ensure(preview(a) == 0., "a volta ao modelo de repouso")?;
        a.act(Act::Side(false));
        shot(a, "selecao-plantas")?;
        click(a, MouseButton::Left, 87, 553);
        ensure(
            a.profile.config.plant == "hortela",
            "a escolha da planta de suporte",
        )?;
        shot(a, "selecao-hortela")?;
        a.profile.config = config;
    }
    if save {
        for (tab, id) in [(Tab::Character, "plantas"), (Tab::Arena, "mapas")] {
            a.act(Act::Tab(tab));
            shot(a, id)?;
        }
        a.act(Act::Back);
        a.act(Act::Back);
        for (page, id) in [
            (Page::Book, "livro"),
            (Page::Options, "opcoes"),
            (Page::Guide, "ajuda"),
            (Page::Career, "carreira"),
        ] {
            a.act(Act::Go(page));
            shot(a, id)?;
            if page == Page::Book {
                let corn = broto_sim::data()
                    .plants
                    .iter()
                    .position(|h| h.id == "milho")
                    .unwrap();
                a.act(Act::Pick(corn));
                shot(a, "milho-espera")?;
                shot(a, "milho-disparo")?;
                shot(a, "milho-rajada")?;
                a.act(Act::Side(true));
                shot(a, "zumbis")?;
                let archer = broto_sim::data()
                    .zombies
                    .iter()
                    .position(|d| d.id == "arqueiro")
                    .unwrap();
                a.act(Act::Pick(archer));
                for i in 0..5 {
                    shot(a, &format!("livro-arco-{i}"))?;
                }
                key(a, Key::C, true);
                for _ in 0..6 {
                    a.frame(1280, 720, 0.05);
                }
                shot(a, "livro-arco-surto")?;
                ensure(
                    a.menu.backdrop(&a.profile).figures[0].state.surge == 1.,
                    "o Surto do Arqueiro no Almanaque",
                )?;
                key(a, Key::C, false);
            }
            if page == Page::Options {
                a.act(Act::Option(2));
                shot(a, "controles")?;
            }
            a.act(Act::Back);
        }
        a.act(Act::Go(Page::Setup));
    }
    a.act(Act::Tab(Tab::Mode));
    shot(a, "modo")?;
    select_mode(a, "treino")?;
    shot(a, "escolha")?;
    click(a, MouseButton::Left, 1098, 665);
    ensure(a.playing(), "o botão de iniciar")?;
    shot(a, "treino")?;
    for (k, id) in [
        (Key::Q, "poder"),
        (Key::E, "impulso"),
        (Key::C, "surto-previa"),
    ] {
        key(a, k, true);
        shot(a, id)?;
        ensure(a.controls.preview().is_some(), "a prévia da habilidade")?;
        click(a, MouseButton::Right, 640, 360);
        key(a, k, false);
        a.frame(1280, 720, 0.025);
        let g = a.game.as_ref().unwrap();
        ensure(
            a.controls.preview().is_none()
                && g.player.power_cd == 0.
                && g.player.dash_cd == 0.
                && g.defenses.is_empty()
                && g.player.surge.charge == 100.
                && !g.player.surge.active(),
            "o cancelamento sem gasto",
        )?;
    }
    let yaw = a.game.as_ref().unwrap().player.yaw;
    key(a, Key::C, true);
    key(a, Key::C, false);
    shot(a, "surto-ativo")?;
    ensure(
        a.game.as_ref().is_some_and(|g| {
            g.player.surge.active()
                && g.player.surge.charge == 0.
                && g.player.power_cd == 0.
                && g.player.dash_cd == 0.
        }),
        "o Surto sem consumo das outras habilidades",
    )?;
    a.event(
        Event::MouseMotion {
            timestamp: 0,
            window_id: 0,
            which: 0,
            mousestate: sdl2::mouse::MouseState::from_sdl_state(0),
            x: 400,
            y: 400,
            xrel: 62,
            yrel: 19,
        },
        (1280, 720),
    );
    ensure(
        a.game.as_ref().unwrap().player.yaw != yaw,
        "a rotação do mouse",
    )?;
    key(a, Key::Q, true);
    key(a, Key::Q, false);
    a.frame(1280, 720, 0.016);
    ensure(
        a.game.as_ref().unwrap().player.skill > 0.,
        "o poder por toque",
    )?;
    shot(a, "ativacao")?;
    click(a, MouseButton::Left, 640, 360);
    a.frame(1280, 720, 0.015);
    ensure(a.game.as_ref().unwrap().stats.shots > 0, "o disparo")?;
    #[cfg(debug_assertions)]
    if save {
        crate::capture::save(g, 1280, 720, "/tmp/broto-bravo-verificacao/pc-disparo.png")
            .map_err(|e| e.to_string())?;
    }
    key(a, Key::Q, true);
    a.event(
        Event::Window {
            timestamp: 0,
            window_id: 0,
            win_event: WindowEvent::FocusLost,
        },
        (1280, 720),
    );
    key(a, Key::Q, false);
    ensure(a.menu.page == Page::Paused, "a pausa ao perder o foco")?;
    shot(a, "pausa")?;
    key(a, Key::Escape, true);
    key(a, Key::Escape, false);
    ensure(a.playing(), "o retorno da pausa")?;
    // Resume, turn and pause in one batch of events, without a game tick.
    let previous = a.scene.camera.vp;
    a.motion(glam::Vec2::ZERO, 52, -3);
    key(a, Key::Escape, true);
    key(a, Key::Escape, false);
    a.frame(1280, 720, 0.016);
    ensure(
        a.menu.page == Page::Paused && a.scene.camera.vp != previous,
        "a atualização da câmera ao pausar novamente",
    )?;
    a.act(Act::Leave);
    a.act(Act::Accept);
    a.profile.config = broto_sim::Config {
        plant: "milho".into(),
        mode: "defesa".into(),
        map: "vila".into(),
        ..Default::default()
    };
    a.act(Act::Start);
    shot(a, "preparo")?;
    ensure(
        a.game.as_ref().is_some_and(|g| {
            g.mission.prep > 29.
                && g.mission.prep <= 30.
                && g.enemies.is_empty()
                && g.defenses.len() == 6
        }),
        "a fase de preparo dos vasos",
    )?;
    let funds = a.game.as_ref().unwrap().mission.funds;
    for seed in [
        "orvalho",
        "espinheira",
        "vaso-pimenta",
        "vaso-bambu",
        "vaso-hortela",
        "bromelia",
    ] {
        key(a, Key::T, true);
        key(a, Key::T, false);
        shot(a, seed)?;
    }
    key(a, Key::G, true);
    a.frame(1280, 720, 0.05);
    key(a, Key::G, false);
    ensure(
        a.game.as_ref().is_some_and(|g| {
            g.defenses[0].kind == broto_sim::DefenseKind::Bloom
                && g.mission.funds + g.defenses[0].kind.cost() == funds
        }),
        "a troca de semente e a compra de uma bromélia",
    )?;
    for _ in 0..15 {
        a.frame(1280, 720, 0.05);
    }
    shot(a, "plantio")?;
    let (funds, cost) = {
        let game = a.game.as_mut().unwrap();
        game.defenses[0].hp -= 42.;
        (game.mission.funds, game.repair_cost(&game.defenses[0]))
    };
    shot(a, "reparo")?;
    key(a, Key::G, true);
    a.frame(1280, 720, 0.05);
    key(a, Key::G, false);
    let game = a.game.as_ref().unwrap();
    ensure(
        cost > 0
            && game.mission.funds + cost == funds
            && game.defenses[0].hp == game.defenses[0].max_hp,
        "o reparo da planta com pontos de plantio",
    )?;
    click(a, MouseButton::Left, 640, 360);
    shot(a, "rajada")?;
    key(a, Key::R, true);
    key(a, Key::R, false);
    shot(a, "recarga")?;
    ensure(
        a.game.as_ref().is_some_and(|g| g.player.reload > 0.),
        "o início da recarga",
    )?;
    prepare_until(a.game.as_mut().unwrap(), 2.9);
    shot(a, "contagem")?;
    let before = a.game.as_ref().unwrap().mission.prep;
    key(a, Key::Escape, true);
    key(a, Key::Escape, false);
    a.frame(1280, 720, 0.05);
    ensure(
        a.game.as_ref().unwrap().mission.prep == before,
        "a contagem suspensa na pausa",
    )?;
    key(a, Key::Escape, true);
    key(a, Key::Escape, false);
    prepare_until(a.game.as_mut().unwrap(), 0.08);
    shot(a, "onda")?;
    ensure(
        a.game
            .as_ref()
            .is_some_and(|g| g.mission.prep == 0. && g.enemies.len() == 1),
        "o início automático da onda",
    )?;
    #[cfg(debug_assertions)]
    if save {
        // Fast-forward only the earlier kills. The perk screen, countdown,
        // night transition and the waves themselves use the regular game loop.
        for wave in 2..=3 {
            let game = a.game.as_mut().unwrap();
            game.enemies.clear();
            game.mission.queue.clear();
            a.frame(1280, 720, 0.025);
            a.act(Act::Perk(0));
            shot(a, &format!("preparo-{wave}"))?;
            prepare_until(a.game.as_mut().unwrap(), 0.08);
            shot(a, &format!("onda-{wave}"))?;
        }
        for _ in 0..27 {
            a.frame(1280, 720, 0.05);
        }
        shot(a, "entardecer")?;
        for _ in 0..35 {
            a.frame(1280, 720, 0.05);
        }
        shot(a, "noite")?;
        ensure(
            a.game
                .as_ref()
                .is_some_and(|g| g.night() > 0.99 && g.mission.wave == 3),
            "a transição noturna da terceira onda",
        )?;
        // Look away to exercise the off-screen objective marker.
        let game = a.game.as_mut().unwrap();
        let delta = game.player.pos - game.core.pos;
        game.player.yaw = delta.x.atan2(-delta.z);
        game.core.hp = game.core.hp_max * 0.72;
        game.core.hit = 0.35;
        game.events.push(broto_sim::Event {
            kind: "sound".into(),
            name: "core".into(),
            ..Default::default()
        });
        shot(a, "alerta")?;
    }
    a.act(Act::Back);
    a.act(Act::Leave);
    a.act(Act::Accept);
    if save {
        for (id, world, mode) in [
            ("melancia", "farol", "treino"),
            ("medico", "ruinas", "treino"),
            ("cartografo", "neon", "treino"),
            ("ninja", "farol", "treino"),
            ("milho", "vila", "treino"),
            ("lirio", "vila", "treino"),
            ("orquidea", "outono", "treino"),
            ("mergulhador", "neon", "treino"),
            ("roqueiro", "neve", "treino"),
            ("bambu", "neve", "equipes"),
            ("lavanda", "neon", "dominio"),
        ] {
            a.profile.config.map = world.into();
            let undead = broto_sim::data().fighters.iter().any(|h| h.id == id);
            a.profile.config.side = if undead { "zombie" } else { "plant" }.into();
            if undead {
                a.profile.config.fighter = id.into();
            } else {
                a.profile.config.plant = id.into();
            }
            a.profile.config.mode = mode.into();
            a.act(Act::Start);
            let game = a.game.as_mut().unwrap();
            // Place Rumo's beacon on open ground a few metres in front.
            game.player.pitch = if id == "cartografo" { -0.49 } else { -0.16 };
            ensure(game.hero.id == id, "o kit selecionado")?;
            if id == "mergulhador" {
                game.player.pitch = 0.;
                let yaw = game.player.yaw;
                let wall = (0..72).any(|j| {
                    game.player.yaw = yaw + (j as f32 * 5.).to_radians();
                    let action = game.power_preview();
                    action.valid && action.kind == "tracao"
                });
                ensure(wall, "uma parede ao alcance do cabo")?;
            }
            shot(a, id)?;
            if id == "roqueiro" {
                key(a, Key::Z, true);
            }
            key(a, Key::Q, true);
            shot(a, &format!("mira-{id}"))?;
            key(a, Key::Q, false);
            shot(a, &format!("efeito-{id}"))?;
            let game = a.game.as_ref().unwrap();
            if matches!(id, "medico" | "cartografo") {
                let field = if id == "medico" { "plantao" } else { "baliza" };
                ensure(
                    game.fields.iter().any(|f| f.owner == 0 && f.kind == field),
                    &format!("o campo de {id} no treino"),
                )?;
            }
            if matches!(
                id,
                "mergulhador"
                    | "milho"
                    | "lirio"
                    | "orquidea"
                    | "roqueiro"
                    | "medico"
                    | "cartografo"
                    | "ninja"
            ) {
                ensure(game.player.power_cd > 0., &format!("ativação de {id}"))?;
            }
            if id == "roqueiro" {
                key(a, Key::Z, false);
            }
            if matches!(id, "lirio" | "milho" | "orquidea") {
                key(a, Key::Space, id == "orquidea");
                for _ in 0..14 {
                    a.frame(1280, 720, 0.05);
                }
                shot(a, &format!("ativo-{id}"))?;
                key(a, Key::Space, false);
            }
            a.act(Act::Back);
            a.act(Act::Leave);
            a.act(Act::Accept);
        }
    }
    // Force the clock to expire during a respawn. The final announcement
    // takes precedence over Tab, ability previews and the respawn overlay.
    a.profile.config = broto_sim::Config {
        mode: "equipes".into(),
        map: "vila".into(),
        ..Default::default()
    };
    a.act(Act::Start);
    let (matches, xp) = (a.profile.games, a.profile.xp);
    let game = a.game.as_mut().unwrap();
    game.mission.friendly = 23;
    game.mission.hostile = 18;
    game.player.hp = 0.;
    game.player.down = game.respawn_delay(true);
    shot(a, "renascimento")?;
    a.game.as_mut().unwrap().mission.remaining = 0.01;
    a.controls.map = true;
    key(a, Key::Q, true);
    a.frame(1280, 720, 0.05);
    let game = a.game.as_ref().unwrap();
    ensure(
        a.playing()
            && game.result_left == broto_sim::RESULT_TIME
            && game.over.as_ref().is_some_and(|end| end.won)
            && a.profile.games == matches + 1
            && a.profile.xp > xp,
        "a vitória registrada antes de abrir o resumo",
    )?;
    let view = (
        game.player.yaw,
        game.player.pitch,
        game.time,
        game.player.down,
    );
    let saved_xp = a.profile.xp;
    a.event(
        Event::MouseMotion {
            timestamp: 0,
            window_id: 0,
            which: 0,
            mousestate: sdl2::mouse::MouseState::from_sdl_state(0),
            x: 4,
            y: 5,
            xrel: 123,
            yrel: 42,
        },
        (1280, 720),
    );
    key(a, Key::Q, false);
    key(a, Key::Return, true);
    key(a, Key::Return, false);
    click(a, MouseButton::Left, 1084, 615);
    shot(a, "vitoria")?;
    let game = a.game.as_ref().unwrap();
    ensure(
        (
            game.player.yaw,
            game.player.pitch,
            game.time,
            game.player.down,
        ) == view
            && !a.controls.map
            && a.controls.preview().is_none(),
        "o último enquadramento durante o resultado",
    )?;
    // A long frame should not drag the notice out past the sound.
    let remaining = game.result_left;
    a.frame(1280, 720, 0.25);
    ensure(
        (a.game.as_ref().unwrap().result_left - (remaining - 0.25)).abs() < 0.0001,
        "a duração do anúncio em um quadro lento",
    )?;
    // Skip the middle of the interval without GPU work on slow systems.
    for _ in 0..12 {
        a.game.as_mut().unwrap().step(0.25, &Default::default());
    }
    ensure(
        a.playing() && a.game.as_ref().unwrap().result_left > 0.,
        "a duração da faixa",
    )?;
    shot(a, "resumo")?;
    ensure(
        a.menu.page == Page::Results && a.profile.games == matches + 1 && a.profile.xp == saved_xp,
        "o resumo sem duplicar a partida nem a experiência",
    )?;
    a.act(Act::Start);
    ensure(
        a.playing()
            && a.game
                .as_ref()
                .is_some_and(|s| s.result_left == 0. && s.over.is_none()),
        "o reinício sem a faixa anterior",
    )?;
    println!(
        "OK • menus, câmera, tiro, recarga, pausa, prévias de habilidades, Surto, vasos, início de onda, renascimento, resultado e XP"
    );
    Ok(())
}

#[cfg(debug_assertions)]
pub fn languages(a: &mut App, g: &Device) -> Result<(), String> {
    use crate::lang::Language::*;
    let out = "/tmp/broto-bravo-verificacao";
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let show = |a: &mut App, scene: &str| -> Result<(), String> {
        for _ in 0..5 {
            a.frame(1280, 720, 0.05);
        }
        let lang = a.profile.settings.language;
        ensure(a.paint.language == lang, "o idioma do quadro")?;
        ensure(unsafe { g.get_error() } == 0, "a fonte do idioma")?;
        crate::capture::save(g, 1280, 720, format!("{out}/idioma-{lang:?}-{scene}.png"))
            .map_err(|e| e.to_string())
    };
    ensure(
        a.profile.settings.language == Portuguese,
        "o idioma inicial",
    )?;
    a.act(Act::Go(Page::Options));
    show(a, "menu")?;
    ensure(a.paint.has_sprite("#translate"), "o ícone de tradução")?;
    click(a, MouseButton::Left, 200, 404);
    show(a, "sobre")?;
    for (key_code, url) in [
        (Key::Right, "https://brunoliratm.github.io/SproutLess/"),
        (Key::Down, "https://github.com/brunoliratm/SproutLess"),
    ] {
        key(a, key_code, true);
        key(a, key_code, false);
        ensure(
            a.menu.focus == Some(Act::OpenLink(url)),
            "os links da aba Sobre pelo teclado",
        )?;
    }
    a.act(Act::Option(0));
    a.frame(1280, 720, 0.05);
    for lang in [English, Spanish] {
        click(a, MouseButton::Left, 330, 498);
        ensure(
            a.profile.settings.language == lang,
            "a seta direita do idioma",
        )?;
        show(a, "menu")?;
        key(a, Key::Left, true);
        key(a, Key::Left, false);
        ensure(
            a.profile.settings.language == lang.cycle(-1),
            "a seta esquerda do teclado",
        )?;
        key(a, Key::Right, true);
        key(a, Key::Right, false);
        ensure(
            a.profile.settings.language == lang,
            "a seta direita do teclado",
        )?;
        a.act(Act::Restore);
        ensure(
            a.profile.settings.language == lang,
            "o idioma após restaurar os controles",
        )?;
        for (tab, name) in [(1, "som"), (2, "teclas"), (3, "sobre")] {
            a.act(Act::Option(tab));
            show(a, name)?;
        }
        a.act(Act::Option(0));
        a.act(Act::Back);
        show(a, "inicio")?;
        a.menu.new_version = Some("v1.5.10".into());
        show(a, "atualizacao")?;
        a.menu.new_version = None;
        for (page, name) in [
            (Page::Career, "carreira"),
            (Page::Guide, "guia"),
            (Page::Book, "livro"),
        ] {
            a.act(Act::Go(page));
            show(a, name)?;
            a.act(Act::Back);
        }
        a.profile.config.mode = "escolta".into();
        a.profile.config.map = "neve".into();
        a.profile.config.plant = "milho".into();
        a.act(Act::Go(Page::Setup));
        for (tab, name) in [
            (Tab::Mode, "modo"),
            (Tab::Arena, "mapas"),
            (Tab::Character, "elenco"),
        ] {
            a.act(Act::Tab(tab));
            show(a, name)?;
            if tab == Tab::Mode {
                a.act(Act::Modes);
                show(a, "modos")?;
                a.act(Act::Back);
            }
        }
        click(a, MouseButton::Left, 1095, 665);
        ensure(
            a.menu.page == Page::Setup && a.menu.tab == Tab::Mode,
            "a seleção do personagem no idioma ativo",
        )?;
        show(a, "equipe")?;
        click(a, MouseButton::Left, 1095, 665);
        ensure(a.playing(), "a entrada na Escolta")?;
        show(a, "carga")?;
        key(a, Key::Escape, true);
        key(a, Key::Escape, false);
        show(a, "pausa")?;
        click(a, MouseButton::Left, 163, 410);
        ensure(a.menu.page == Page::Options, "as opções da pausa")?;
        show(a, "opcoes-pausa")?;
        click(a, MouseButton::Left, 82, 498);
        ensure(
            a.profile.settings.language == lang.cycle(-1),
            "a seta esquerda do idioma",
        )?;
        click(a, MouseButton::Left, 330, 498);
        a.act(Act::Back);
        ensure(
            a.game.is_some() && a.menu.page == Page::Paused,
            "a partida preservada",
        )?;
        a.act(Act::Leave);
        a.act(Act::Accept);
        a.act(Act::Back);
        a.act(Act::Go(Page::Options));
        show(a, "retorno")?;
    }
    click(a, MouseButton::Left, 330, 498);
    ensure(
        a.profile.settings.language == Portuguese,
        "o retorno ao português",
    )
}

#[cfg(debug_assertions)]
pub fn weapons(a: &mut App, g: &Device) -> Result<(), String> {
    let db = broto_sim::data();
    let option = std::env::args().nth(2);
    let surge = option.as_deref() == Some("surto");
    let portraits = option.as_deref() == Some("retratos");
    let selected: Vec<_> = std::env::args().skip(3).collect();
    let prefix = if surge { "arma-surto" } else { "arma" };
    for (n, hero) in db.plants.iter().chain(&db.fighters).enumerate() {
        let id = hero.id.as_str();
        if !selected.is_empty() && !selected.contains(&hero.id) {
            continue;
        }
        let c = &mut a.profile.config;
        let undead = broto_sim::data().fighters.iter().any(|h| h.id == id);
        c.mode = "treino".into();
        c.side = if undead { "zombie" } else { "plant" }.into();
        if undead {
            c.fighter = id.into();
        } else {
            c.plant = id.into();
        }
        a.act(Act::Start);
        let game = a.game.as_mut().unwrap();
        game.events.clear();
        if surge {
            game.player.surge.remaining = broto_sim::surge(id).seconds - 0.4;
        }
        if portraits {
            let save = |a: &mut App, step: &str, active: bool| -> Result<(), String> {
                for _ in 0..4 {
                    a.frame(1680, 1050, 0.05);
                }
                let player = &a.game.as_ref().unwrap().player;
                ensure(player.surge.active() == active, "estado do retrato")?;
                let file = format!("/tmp/broto-bravo-verificacao/hud-{id}-{step}.png");
                crate::capture::save(g, 1680, 1050, file).map_err(|e| e.to_string())
            };
            save(a, "normal", false)?;
            key(a, Key::C, true);
            key(a, Key::C, false);
            save(a, "surto", true)?;
            if matches!(id, "cacau" | "maquinista") {
                key(a, Key::Q, true);
                key(a, Key::Q, false);
                save(a, "forma-surto", true)?;
                ensure(
                    a.game.as_ref().unwrap().player.alternate,
                    "mudança de forma",
                )?;
            }
            a.game.as_mut().unwrap().player.surge.remaining = 0.05;
            save(a, "fim", false)?;
        } else {
            for (i, aim) in [false, true].into_iter().enumerate() {
                key(a, Key::Z, aim);
                for _ in 0..6 {
                    a.frame(1680, 1050, 0.067);
                }
                ensure(
                    a.game.as_ref().unwrap().hero.id == id,
                    "o personagem no treino",
                )?;
                let file = format!("/tmp/broto-bravo-verificacao/{prefix}-{n:02}-{id}-{i}.png");
                crate::capture::save(g, 1680, 1050, file).map_err(|e| e.to_string())?;
            }
            key(a, Key::Z, false);
        }
        a.act(Act::Back);
        a.act(Act::Leave);
        a.act(Act::Accept);
    }
    Ok(())
}
