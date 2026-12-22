//! 7zipr: interfaz para 7-Zip.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod catalog;
mod form;
mod runner;
#[cfg(test)]
mod tests;
mod view;

use rune::{AppSpec, CloseResponse};

use app::App;

fn main() {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some(runner::INTERRUPT) {
        let sent = args.next().and_then(|p| p.parse().ok()).is_some_and(runner::send_break);
        std::process::exit(!sent as i32);
    }
    // El icono número 1 que `build.rs` deja en el ejecutable.
    #[cfg(windows)]
    rune::set_app_icon_resource(1);
    let spec = AppSpec::<App> {
        min_size: Some((940.0, 620.0)),
        setup: Some(App::attach),
        poll: Some(|s, _, _| s.poll()),
        scenes: app::SCENES,
        ..AppSpec::new("7zipr", (1180.0, 800.0), App::default, view::view)
    };
    rune::App::new(spec)
        .on_ready(app::keep_window)
        .on_focus(|s, focused, _| {
            // Al cambiar de ventana la contraseña vuelve a taparse.
            if !focused {
                s.reveal(false);
            }
        })
        .on_close_request(|s, _| {
            if s.running() {
                s.closing = true;
                return CloseResponse::Defer;
            }
            CloseResponse::Close
        })
        .on_close(|s, _| s.forget_password())
        .run();
}
