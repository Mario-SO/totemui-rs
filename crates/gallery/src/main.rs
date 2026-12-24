//! The TOTEMui catalog as a native app.
//!
//! `cargo run -p gallery` opens the landing page. Add the name of a view or a specimen to open that,
//! or `--screenshot <name> <out.png>` to draw it to a file.

// This crate is an app. Nothing outside it reads its items.
#![allow(missing_docs)]

mod app;
mod chrome;
mod registry;
#[cfg(feature = "screenshot")]
mod screenshot;
mod shared;
mod specimens;
mod views;

use std::borrow::Cow;
use std::process::ExitCode;

use gpui::{App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};

use crate::app::{Gallery, Route};

const USAGE: &str = "\
Usage: gallery [NAME]
       gallery --screenshot NAME OUT.png [--om] [--width PIXELS] [--height PIXELS]

NAME is a view (home, catalog, recipes, instrument, consoles, parallax, templates) or the id of a
specimen, such as fader. --om turns every optional part of a specimen on. --height is for views.
template/monitor, template/synth, template/agent and template/launch open one of the templates, and
/source after one opens its source.";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.first().map(String::as_str) {
        Some("--help" | "-h") => {
            println!("{USAGE}");
            Ok(())
        }
        #[cfg(feature = "screenshot")]
        Some("--screenshot") => screenshot::run(&arguments[1..]),
        name => match name.map_or(Some(Route::default()), Route::parse) {
            Some(route) => {
                open(route);
                Ok(())
            }
            None => Err(format!("Unknown view or specimen\n\n{USAGE}")),
        },
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn open(route: Route) {
    gpui_platform::application().run(move |cx: &mut App| {
        prepare(cx);
        let bounds = Bounds::centered(None, size(px(1280.0), px(860.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(720.0), px(480.0))),
            ..WindowOptions::default()
        };
        let window = cx.open_window(options, move |window, cx| {
            window.set_window_title("TOTEMui");
            cx.new(|cx| Gallery::new(route, window, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(error) = window.await {
                eprintln!("Could not open a window: {error}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}

/// Load the library, and the fonts that only the demos use.
fn prepare(cx: &mut App) {
    totemui::init(cx);
    let fonts: [&[u8]; 2] = [
        include_bytes!("../assets/fonts/DotGothic16-Regular.ttf"),
        include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf"),
    ];
    cx.text_system()
        .add_fonts(fonts.map(Cow::Borrowed).into())
        .expect("the bundled fonts should load");
}
