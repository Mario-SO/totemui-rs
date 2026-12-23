use gpui::{TestAppContext, div, prelude::*, px};
use totemui::{Alert, Button, Label, LogLevel, prelude::*};

use crate::support::{Hands, Log, mount};

#[gpui::test]
fn only_an_error_interrupts(cx: &mut TestAppContext) {
    let cases = [
        (LogLevel::Info, "Status"),
        (LogLevel::Good, "Status"),
        (LogLevel::Warn, "Status"),
        (LogLevel::Error, "Alert"),
    ];
    for (level, role) in cases {
        let cx = mount(cx, move |_, _| {
            Alert::new("alert", "LOST SYNC")
                .level(level)
                .message("Retry?")
        });
        let aria = cx.aria("LOST SYNC");
        assert_eq!(aria["role"], role);
        assert_eq!(aria["value"], "Retry?");
        assert!(!cx.has("Dismiss LOST SYNC"));
    }
}

#[gpui::test]
fn can_be_dismissed(cx: &mut TestAppContext) {
    let log = Log::new();
    let cx = mount(cx, {
        let log = log.clone();
        move |_, _| {
            let log = log.clone();
            Alert::new("alert", "LOST SYNC").on_dismiss(move |_, _, _| log.push("dismissed"))
        }
    });
    assert_eq!(cx.aria("Dismiss LOST SYNC")["role"], "Button");
    cx.click(300.0, 14.0);
    assert_eq!(log.take(), ["dismissed"]);
    cx.keys("tab enter");
    assert_eq!(cx.focused().as_deref(), Some("Dismiss LOST SYNC"));
    assert_eq!(log.take(), ["dismissed"]);
}

#[gpui::test]
fn takes_an_action_and_children(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        div().debug_selector(|| "alert".into()).child(
            Alert::new("alert", "LOST SYNC")
                .action(Button::new("retry", "RETRY"))
                .child(Label::new("CHANNEL 2").id("channel")),
        )
    });
    assert!(cx.has("RETRY"));
    assert!(cx.has("CHANNEL 2"));
    assert_eq!(cx.debug_bounds("alert").unwrap().size.width, px(320.0));
}
