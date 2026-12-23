use gpui::{ParentElement, Styled, TestAppContext, div};
use totemui::{Bindings, Button};

use crate::support::{Hands, Log, mount};

#[gpui::test]
fn a_whole_window_hears_keys_before_anything_has_focus(cx: &mut TestAppContext) {
    let log = Log::new();
    let (play, save) = (log.clone(), log.clone());
    let cx = mount(cx, move |_, _| {
        let (play, save) = (play.clone(), save.clone());
        Bindings::new("app")
            .whole_window()
            .size_full()
            .on("Space", move |_, _, _| play.push("play"))
            .on("Shift+S", move |_, _, _| save.push("save"))
    });
    cx.keys("space s shift-s");
    assert_eq!(log.take(), ["play", "save"]);
}

#[gpui::test]
fn a_focused_control_keeps_its_own_keys(cx: &mut TestAppContext) {
    let log = Log::new();
    let (play, fire) = (log.clone(), log.clone());
    let cx = mount(cx, move |_, _| {
        let (play, fire) = (play.clone(), fire.clone());
        Bindings::new("app")
            .whole_window()
            .size_full()
            .on("Space", move |_, _, _| play.push("play"))
            .child(Button::new("fire", "FIRE").on_click(move |_, _, _| fire.push("fire")))
    });
    cx.keys("tab space");
    assert_eq!(log.take(), ["fire"]);
}

#[gpui::test]
fn a_part_of_a_window_only_hears_keys_from_inside(cx: &mut TestAppContext) {
    let log = Log::new();
    let shortcut = log.clone();
    let cx = mount(cx, move |_, _| {
        let shortcut = shortcut.clone();
        div()
            .child(
                Bindings::new("panel")
                    .on("K", move |_, _, _| shortcut.push("inside"))
                    .child(Button::new("in", "IN")),
            )
            .child(Button::new("out", "OUT"))
    });
    cx.keys("tab k");
    assert_eq!(log.take(), ["inside"]);
    cx.keys("tab k");
    assert_eq!(cx.focused().as_deref(), Some("OUT"));
    assert!(log.take().is_empty());
}
