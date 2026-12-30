#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod audio;
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
mod capture;
mod controls;
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
mod gallery;
mod gpu;
mod hud;
mod lang;
mod menu;
#[cfg(not(target_arch = "wasm32"))]
mod net;
mod paint;
mod preview;
mod profile;
mod scene;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
fn main() {}
#[cfg(not(target_arch = "wasm32"))]
mod verify;
#[cfg(not(target_arch = "wasm32"))]
mod updates;
#[cfg(not(target_arch = "wasm32"))]
use app::App;
#[cfg(not(target_arch = "wasm32"))]
use glow::HasContext;
#[cfg(not(target_arch = "wasm32"))]
use sdl2::{
    pixels::PixelFormatEnum,
    surface::Surface,
    video::{FullscreenType, GLProfile, SwapInterval},
};
#[cfg(not(target_arch = "wasm32"))]
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    if let Err(err) = run() {
        eprintln!("Sproutless — {err}");
        if std::env::args_os()
            .nth(1)
            .is_none_or(|option| cfg!(windows) && option == "--janela")
        {
            let _ = sdl2::messagebox::show_simple_message_box(
                sdl2::messagebox::MessageBoxFlag::ERROR,
                "Sproutless",
                &err,
                None,
            );
        }
        std::process::exit(1);
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn run() -> Result<(), String> {
    let option = std::env::args().nth(1).unwrap_or_default();
    if option == "--versao" || option == "--version" {
        println!("Sproutless {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if option == "--help" || option == "--ajuda" {
        println!("Sproutless\n  --verificar  Testa a instalação sem alterar seu perfil.\n  --janela     Abre o jogo em uma janela.\n  --versao     Mostra a versão.");
        return Ok(());
    }
    #[cfg(debug_assertions)]
    if option == "sons" {
        audio::samples(std::path::Path::new("/tmp/broto-bravo-verificacao"))
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    let test = option == "--verificar"
        || (cfg!(debug_assertions) && option == "armas")
        || cfg!(debug_assertions)
            && matches!(
                option.as_str(),
                "teste" | "galeria" | "elenco" | "cenas" | "filme" | "dupla" | "idiomas"
            );
    if test {
        // Some SDL builds, including the portable Linux runtime, only have
        // desktop drivers. Keep the test window hidden and let SDL pick one.
        #[cfg(not(windows))]
        if std::env::var_os("SDL_VIDEODRIVER").is_none()
            && sdl2::video::drivers().any(|driver| driver == "offscreen")
        {
            std::env::set_var("SDL_VIDEODRIVER", "offscreen");
        }
        if std::env::var_os("SDL_AUDIODRIVER").is_none() {
            std::env::set_var("SDL_AUDIODRIVER", "dummy");
        }
    }
    sdl2::hint::set("SDL_VIDEO_X11_WMCLASS", "broto-bravo");
    sdl2::hint::set("SDL_APP_NAME", "Sproutless");
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let attr = video.gl_attr();
    attr.set_context_profile(GLProfile::Core);
    attr.set_context_version(3, 3);
    attr.set_double_buffer(true);
    attr.set_depth_size(24);
    let (w, h) = if test && option == "armas" {
        (1680, 1050)
    } else if test
        && option == "filme"
        && std::env::args().nth(2).as_deref() == Some("visuais")
        && matches!(std::env::args().nth(3).as_deref(), Some("4k" | "auto" | "vitrine" | "figurinos"))
    {
        (3840, 2160)
    } else if test
        && option == "filme"
        && matches!(
            std::env::args().nth(2).as_deref(),
            Some("arsenal" | "site" | "visuais")
        )
    {
        (1920, 1080)
    } else if test {
        (1280, 720)
    } else {
        let (dw, dh) = video
            .display_usable_bounds(0)
            .map(|b| (b.width(), b.height()))
            .unwrap_or((1390, 808));
        let width = 1920
            .min(dw.saturating_sub(40))
            .min(dh.saturating_sub(80) * 16 / 9)
            .max(800);
        (width, width * 9 / 16)
    };
    let mut builder = video.window("Sproutless", w, h);
    builder
        .opengl()
        .allow_highdpi()
        .position_centered()
        .resizable();
    if test {
        builder.hidden();
    }
    let mut window = builder
        .build()
        .map_err(|e| format!("Não consegui abrir a janela do jogo.\n{e}"))?;
    let _ = window.set_minimum_size(800, 450);
    let (iw, ih, mut rgba) = gpu::png_rgba(include_bytes!("../assets/broto-bravo.png"));
    if let Ok(icon) = Surface::from_data(&mut rgba, iw, ih, iw * 4, PixelFormatEnum::RGBA32) {
        window.set_icon(icon);
    }
    let _ctx = window
        .gl_create_context()
        .map_err(|e| format!("O jogo precisa de OpenGL 3.3 ou superior.\n{e}"))?;
    let g = Rc::new(unsafe {
        glow::Context::from_loader_function(|name| video.gl_get_proc_address(name) as _)
    });
    if test {
        println!(
            "GL {} — {}",
            unsafe { g.get_parameter_string(glow::VERSION) },
            unsafe { g.get_parameter_string(glow::RENDERER) }
        );
    }
    #[cfg(debug_assertions)]
    if option == "galeria" || option == "elenco" || option == "cenas" {
        let mut stage = scene::Scene::new(&g)?;
        if option == "cenas" {
            gallery::action(&mut stage, &g).map_err(|e| e.to_string())?;
        } else if option == "galeria" {
            let dir = "../Imagens/Mapas/Vistas";
            std::fs::create_dir_all(dir).map_err(|e| format!("Erro ao criar {dir}: {e}"))?;
            gallery::maps(&mut stage, &g, dir);
        } else {
            gallery::cast(&mut stage);
        }
        return Ok(());
    }
    let mut app = App::new(&sdl, &g, test)?;
    #[cfg(debug_assertions)]
    if option == "dupla" {
        return verify::lan::run(&mut app, &g);
    }
    #[cfg(debug_assertions)]
    if option == "filme" {
        return verify::film::run(&mut app, &g).map_err(|e| e.to_string());
    }
    #[cfg(debug_assertions)]
    if option == "idiomas" {
        return verify::languages(&mut app, &g);
    }
    #[cfg(debug_assertions)]
    if option == "armas" {
        return verify::weapons(&mut app, &g);
    }
    if test {
        return verify::run(&mut app, &g, option == "teste");
    }
    if option == "--janela" {
        app.profile.settings.fullscreen = false;
    }
    // One optional check per real session. Tests, captures and the web demo
    // never contact GitHub. Closing the game never waits for the worker.
    let mut update = updates::check();
    let mut pump = sdl.event_pump()?;
    let mouse = sdl.mouse();
    let mut relative = false;
    let mut editing = false;
    let mut vsync = None;
    let mut fullscreen = false;
    let mut last = Instant::now();
    while !app.done {
        let start = Instant::now();
        let dt = (start - last).as_secs_f32();
        last = start;
        if let Some(task) = update.take_if(|task| task.is_finished()) {
            app.menu.new_version = task.join().ok().flatten();
        }
        for e in pump.poll_iter() {
            app.event(e, window.size());
        }
        if app.done {
            break;
        }
        if app.profile.settings.fullscreen != fullscreen {
            let requested = app.profile.settings.fullscreen;
            let mode = if requested {
                FullscreenType::Desktop
            } else {
                FullscreenType::Off
            };
            if let Err(e) = window.set_fullscreen(mode) {
                app.menu.toast("Não foi possível trocar o modo de tela.");
                app.profile.settings.fullscreen = fullscreen;
                eprintln!("{e}");
            } else {
                fullscreen = requested;
                vsync = None;
            }
        }
        if vsync != Some(app.profile.settings.vsync) {
            let sync = app.profile.settings.vsync;
            let _ = video.gl_set_swap_interval(if sync {
                SwapInterval::VSync
            } else {
                SwapInterval::Immediate
            });
            vsync = Some(sync);
        }
        let entry = app.menu.page == menu::Page::Lan && app.menu.lan.view == menu::LanView::Join;
        if entry != editing {
            if entry {
                video.text_input().start();
            } else {
                video.text_input().stop();
            }
            editing = entry;
        }
        if relative != app.playing() {
            relative = app.playing();
            mouse.set_relative_mouse_mode(relative);
            window.set_mouse_grab(relative);
            mouse.show_cursor(!relative);
            if relative && !mouse.relative_mouse_mode() {
                app.menu
                    .toast("Captura do mouse indisponível neste sistema de janelas.");
            }
        }
        let (w, h) = window.drawable_size();
        if window.is_minimized() || w == 0 || h == 0 {
            app.background(dt);
            std::thread::sleep(Duration::from_millis(if app.network.connected() {
                20
            } else {
                60
            }));
            continue;
        }
        app.frame(w as i32, h as i32, dt);
        window.gl_swap_window();
        let target = Duration::from_secs_f64(
            1. / if relative {
                165.
            } else if window.has_input_focus() {
                60.
            } else {
                20.
            },
        );
        if let Some(rest) = target.checked_sub(start.elapsed()) {
            std::thread::sleep(rest);
        }
    }
    mouse.set_relative_mouse_mode(false);
    mouse.show_cursor(true);
    window.set_mouse_grab(false);
    app.save();
    Ok(())
}
