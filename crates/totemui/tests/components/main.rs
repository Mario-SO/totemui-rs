//! Components in a window: what they do when used, and what they tell assistive technology.
//!
//! These share one binary, because linking GPUI takes longer than running them.

#![allow(
    clippy::unwrap_used,
    reason = "a panic is how a test reports a surprise"
)]

mod support;

mod alert;
mod bindings;
mod button;
mod chart;
mod chat_output;
mod command_menu;
mod counter;
mod dialog;
mod dropdown;
mod encoder;
mod envelope;
mod fader;
mod globe;
mod log;
mod option_row;
mod panel;
mod parallax;
mod piano;
mod plots;
mod position;
mod range_selector;
mod readouts;
mod scope;
mod scrubber;
mod selector;
mod step_grid;
mod stepper;
mod switch;
mod table;
mod tabs;
mod tags;
mod text_input;
mod timeline;
mod transport;
mod tree;
mod trigger_pad;
mod wheel;
