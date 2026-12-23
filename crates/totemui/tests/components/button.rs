use gpui::{ClickEvent, TestAppContext};
use totemui::Button;

use crate::support::{Hands, Log, mount};

#[gpui::test]
fn fires_from_pointer_and_keyboard(cx: &mut TestAppContext) {
    let clicks = Log::<ClickEvent>::new();
    let log = clicks.clone();
    let cx = mount(cx, move |_, _| {
        Button::new("fire", "FIRE").on_click(log.listener())
    });
    cx.click(10.0, 10.0);
    assert_eq!(clicks.take().len(), 1);
    cx.keys("enter space");
    assert_eq!(clicks.take().len(), 2);

    let aria = cx.aria("FIRE");
    assert_eq!(aria["role"], "Button");
    assert_eq!(cx.focused().as_deref(), Some("FIRE"));
}

#[gpui::test]
fn a_press_that_leaves_does_not_fire(cx: &mut TestAppContext) {
    let clicks = Log::<ClickEvent>::new();
    let log = clicks.clone();
    let cx = mount(cx, move |_, _| {
        Button::new("fire", "FIRE").on_click(log.listener())
    });
    cx.press(10.0, 10.0);
    cx.release(500.0, 500.0);
    assert!(clicks.take().is_empty());
}

#[gpui::test]
fn disabled_it_ignores_everything(cx: &mut TestAppContext) {
    let clicks = Log::<ClickEvent>::new();
    let log = clicks.clone();
    let cx = mount(cx, move |_, _| {
        Button::new("fire", "FIRE")
            .disabled(true)
            .on_click(log.listener())
    });
    cx.click(10.0, 10.0);
    cx.keys("tab enter");
    assert!(clicks.take().is_empty());
    assert_eq!(cx.focused(), None);
}

#[gpui::test]
fn says_what_it_switches(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Button::new("size", "LG")
            .aria_label("Large text")
            .aria_pressed(true)
    });
    let aria = cx.aria("Large text");
    assert_eq!(aria["role"], "Button");
    assert_eq!(aria["toggled"], "True");
}
