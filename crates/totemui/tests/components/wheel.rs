use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Modifiers, SharedString, TestAppContext};
use totemui::{
    IdeaWheel, Label, WheelItem, WheelSelector, WheelSelectorOm, WheelSlot, WheelSlotOm, prelude::*,
};

use crate::support::{Hands, Log, at, mount};

/// Four ways, clockwise from the top.
fn ways() -> [WheelItem; 4] {
    ["n", "e", "s", "w"].map(|id| WheelItem::new(id, id.to_uppercase()).pinned(id == "w"))
}

fn wheel(value: &'static str) -> WheelSelector {
    WheelSelector::new("wheel", "HEADING", value, ways())
}

#[gpui::test]
fn a_wheel_says_what_it_points_at(cx: &mut TestAppContext) {
    let at = mount(cx, |_, _| IdeaWheel::new("e", ways()).id("wheel"));
    assert_eq!(at.aria("Wheel, E")["role"], "Image");
    let at = mount(cx, |_, _| IdeaWheel::new("up", ways()).id("wheel"));
    at.aria("Wheel");
    mount(cx, |_, _| IdeaWheel::new("", []));
}

#[gpui::test]
fn a_slot_says_whether_it_is_pinned(cx: &mut TestAppContext) {
    let slot = |pinned| {
        WheelSlot::new("SYNTH")
            .om(WheelSlotOm::new().pinned(pinned))
            .id("slot")
    };
    mount(cx, move |_, _| slot(false)).aria("SYNTH");
    mount(cx, move |_, _| slot(true)).aria("SYNTH, pinned");
}

#[gpui::test]
fn a_selector_is_a_slider_over_its_choices(cx: &mut TestAppContext) {
    let at = mount(cx, |_, _| wheel("e"));
    let aria = at.aria("HEADING");
    assert_eq!(aria["role"], "Slider");
    assert_eq!(aria["value"], "E");
    assert_eq!(aria["numeric_value"], 2.0);
    assert_eq!(aria["min_numeric_value"], 1.0);
    assert_eq!(aria["max_numeric_value"], 4.0);
    let at = mount(cx, |_, _| wheel("up"));
    let aria = at.aria("HEADING");
    assert_eq!(aria["value"], "None");
    assert_eq!(aria["numeric_value"], 1.0);
    mount(cx, |_, _| WheelSelector::new("wheel", "NOTHING", "", [])).keys("tab right");
}

#[gpui::test]
fn keys_go_around_the_wheel(cx: &mut TestAppContext) {
    let picks = Log::new();
    let log = picks.clone();
    let cx = mount(cx, move |_, _| wheel("e").on_change(log.listener()));
    // The value belongs to the caller, who does not move it.
    cx.keys("tab right up left down home end a");
    assert_eq!(picks.take(), ["s", "s", "n", "n", "n", "w"]);
    assert_eq!(cx.aria("HEADING")["value"], "E");
}

#[gpui::test]
fn the_needle_follows_the_pointer_and_a_click_picks(cx: &mut TestAppContext) {
    let picks = Log::new();
    let aimed: Rc<RefCell<Option<SharedString>>> = Rc::default();
    let (log, seen) = (picks.clone(), aimed.clone());
    let cx = mount(cx, move |_, _| {
        let seen = seen.clone();
        wheel("e")
            .on_change(log.listener())
            .trailing(move |reading, _, _| {
                *seen.borrow_mut() = reading.aimed.as_ref().map(|item| item.id.clone());
                Label::new("")
            })
    });
    let aim = |id: Option<&'static str>| assert_eq!(aimed.borrow().as_deref(), id);
    cx.simulate_mouse_move(at(127.0, 170.0), None, Modifiers::none());
    aim(Some("s"));
    // On the hub it aims at nothing.
    cx.simulate_mouse_move(at(128.0, 97.0), None, Modifiers::none());
    aim(None);
    cx.simulate_mouse_move(at(37.0, 96.0), None, Modifiers::none());
    aim(Some("w"));
    cx.simulate_mouse_move(at(600.0, 600.0), None, Modifiers::none());
    aim(None);
    assert!(picks.take().is_empty());

    cx.click(37.0, 96.0);
    assert_eq!(picks.take(), ["w"]);
    cx.click(127.0, 96.0);
    assert!(picks.take().is_empty());
    // A drag may end off the wheel.
    cx.press(127.0, 14.0);
    cx.drag(127.0, 900.0);
    aim(Some("s"));
    cx.release(127.0, 900.0);
    aim(None);
    assert_eq!(picks.take(), ["s"]);
}

#[gpui::test]
fn a_bare_dial_aims_from_its_own_middle(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        wheel("n").om(WheelSelectorOm::none().caption(true))
    });
    cx.click(56.0, 110.0);
    assert_eq!(cx.aria("HEADING")["value"], "S");
    // The caption hangs below the dial and does not move its middle.
    cx.click(4.0, 56.0);
    assert_eq!(cx.aria("HEADING")["value"], "W");
}

#[gpui::test]
fn a_disabled_selector_ignores_input(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| wheel("e").disabled(true));
    cx.click(37.0, 96.0);
    cx.keys("tab right");
    assert_eq!(cx.aria("HEADING")["value"], "E");
    assert_eq!(cx.focused(), None);
}
