//! Pixel-sharp instrument controls and readouts for [GPUI](gpui).
//!
//! Signals are the parts you operate, such as a [`Fader`] or a [`Switch`]. Readouts are the parts
//! you read, such as a [`Meter`] or a [`Sparkline`]. Each starts minimal, and grows through its
//! `om(..)` settings: labels, scales, histories and key bindings, each of which you can adjust or
//! replace.
//!
//! ```no_run
//! use gpui::{AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div};
//! use totemui::{Binding, Fader, FaderOm, Theme, prelude::*};
//!
//! struct Mixer {
//!     gain: f64,
//! }
//!
//! impl Render for Mixer {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         div().size_full().p_4().bg(Theme::of(cx).ink).child(
//!             Fader::new("gain", "GAIN", self.gain)
//!                 .on_change(cx.listener(|mixer, gain: &f64, _, cx| {
//!                     mixer.gain = *gain;
//!                     cx.notify();
//!                 }))
//!                 .om(FaderOm::new().label(true).value(true).binding(Binding::key("G"))),
//!         )
//!     }
//! }
//! ```
//!
//! Call [`init`] once when the app starts, before opening a window.
//!
//! # Who owns a value
//!
//! With `on_change`, the caller does: the handler hears about each edit, and the control shows
//! what the next render passes in. Without it the control keeps its own copy, which follows the
//! value whenever that changes. `on_commit` runs once per gesture, when it settles.
//!
//! # Mistakes
//!
//! A component given impossible numbers, such as a minimum above its maximum, panics as it
//! renders and names itself. The conditions are listed under "Panics".

mod bindings;
mod clock;
mod countries;
mod internal;
mod parallax;
mod readouts;
mod signals;
mod theme;
mod types;

use std::borrow::Cow;

use gpui::{App, KeyBinding, actions};

pub use bindings::{Bindings, Chord};
pub use clock::{Channel, Clock, ClockState, Fps};
pub use countries::{COUNTRIES, Country};
pub use internal::frame::{Readout, Regions};
pub use internal::levels::LogLevel;
pub use internal::part::{Part, Supplied};
pub use internal::trace::Plot;
pub use parallax::{
    Layer, ParallaxContext, ParallaxHandle, ParallaxInput, ParallaxProvider, ParallaxSource,
    parallax,
};
pub use readouts::*;
pub use signals::*;
pub use theme::{FONT_FAMILY, Theme, ThemeScope};
pub use types::{
    AxisRange, Curve, Edit, EditSource, Face, Interval, LatLon, Orientation, Point, RangeError,
    Tone,
};

/// The traits behind the methods all components share.
pub mod prelude {
    pub use crate::internal::frame::{Readout as _, Regions as _};
}

actions!(
    totemui,
    [
        /// Move focus to the next control.
        FocusNext,
        /// Move focus to the previous control.
        FocusPrevious
    ]
);

/// Load the font, install the default [`Theme`], and bind Tab and Shift+Tab to move focus.
///
/// # Panics
///
/// If the platform's text system rejects the bundled font.
pub fn init(cx: &mut App) {
    let font: &[u8] = include_bytes!("../assets/fonts/DepartureMono-Regular.otf");
    cx.text_system()
        .add_fonts(vec![Cow::Borrowed(font)])
        .expect("the bundled font should load");
    Theme::default().set(cx);

    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
    cx.on_action(|_: &FocusNext, cx| move_focus(cx, gpui::Window::focus_next));
    cx.on_action(|_: &FocusPrevious, cx| move_focus(cx, gpui::Window::focus_prev));
}

fn move_focus(cx: &mut App, step: fn(&mut gpui::Window, &mut App)) {
    let Some(window) = cx.active_window() else {
        return;
    };
    // The window is busy dispatching the key.
    cx.defer(move |cx| {
        window.update(cx, |_, window, cx| step(window, cx)).ok();
    });
}

/// Compiles the examples in the README.
#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct Readme;
