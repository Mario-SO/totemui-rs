use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px};

use crate::app::Route;
use crate::views::bench::{Page, launch, number};

/// Tall enough for the panel, but not for the consoles below it.
const HEIGHT: f32 = 560.0;

/// Scroll by lines of a wheel. Up is positive.
fn scroll(cx: &mut VisualTestContext, lines: f32) {
    cx.simulate_event(ScrollEvent {
        position: point(px(100.0), px(100.0)),
        delta: ScrollDelta::Lines(point(0.0, lines)),
        ..Default::default()
    });
    cx.run_until_parked();
}

fn position(cx: &mut VisualTestContext) -> [f64; 2] {
    ["Position X", "Position Y"].map(|axis| number(cx, axis))
}

/// What the parts of the panel that move on their own show.
fn moving(cx: &mut VisualTestContext) -> [f64; 4] {
    ["Seek", "Output 1", "Left", "Position X"].map(|name| number(cx, name))
}

#[gpui::test]
fn opens_first_and_leads_to_every_page(cx: &mut TestAppContext) {
    assert_eq!(Route::parse("home"), Some(Route::default()));
    let cx = launch(Route::default(), HEIGHT, cx);
    for link in ["CATALOG", "RECIPES", "TEMPLATES", "PARALLAX"] {
        assert!(cx.has("Parameter readings"));
        cx.using(link, "enter");
        assert!(!cx.has("Parameter readings"), "{link}");
        // The header of the gallery leads back.
        cx.using("TOTEMui home", "enter");
    }
    cx.using("GITHUB", "enter");
    let opened = cx.opened_url();
    assert_eq!(
        opened.as_deref(),
        Some("https://github.com/Mario-SO/totemui-rs")
    );
}

#[gpui::test]
fn rests_off_screen(cx: &mut TestAppContext) {
    let cx = launch(Route::default(), HEIGHT, cx);
    let before = moving(cx);
    cx.wait(700);
    let after = moving(cx);
    for (index, (before, after)) in before.into_iter().zip(after).enumerate() {
        assert_ne!(before, after, "{index} moves");
    }

    scroll(cx, -1000.0);
    let held = moving(cx);
    cx.wait(700);
    assert_eq!(moving(cx), held);
    assert!(cx.has("Pause"), "it still plays");

    scroll(cx, 1000.0);
    cx.wait(700);
    assert_ne!(moving(cx), held);
}

#[gpui::test]
fn holds_still_where_motion_is_reduced(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let cx = launch(Route::default(), 2700.0, cx);
    let names = ["Pattern position", "RSSI meter"];
    let consoles = names.map(|name| number(cx, name));
    let before = moving(cx);
    cx.wait(700);
    assert_eq!(moving(cx), before);
    assert_eq!(names.map(|name| number(cx, name)), consoles);
    // Playing is a choice.
    cx.using("Play", "space");
    cx.wait(700);
    assert_ne!(number(cx, "Seek"), before[0]);
}

#[gpui::test]
fn the_pad_waits_for_whoever_holds_it(cx: &mut TestAppContext) {
    let cx = launch(Route::default(), HEIGHT, cx);
    let before = position(cx);
    cx.wait(400);
    assert_ne!(position(cx), before);

    // The pad is 128 wide, at 448 and 144 on a field that starts at 282 and 43.
    let on_pad = |x: f32, y: f32| point(px(282.0 + 448.0 + x), px(43.0 + 144.0 + y));
    cx.simulate_click(on_pad(20.0, 40.0), Modifiers::none());
    let held = position(cx);
    assert!(held[0] < -30.0 && held[1] > 10.0, "{held:?}");
    cx.wait(400);
    assert_eq!(position(cx), held);
    cx.keys("up");
    assert_eq!(position(cx), [held[0], held[1] + 1.0]);

    // A press beside it lets go.
    cx.simulate_click(point(px(20.0), px(300.0)), Modifiers::none());
    cx.wait(400);
    assert_ne!(position(cx), held);
}

#[gpui::test]
fn pads_play_from_anywhere_but_a_text_field(cx: &mut TestAppContext) {
    let cx = launch(Route::default(), HEIGHT, cx);
    cx.using("Pause", "space");
    let step = number(cx, "Seek").round();
    cx.keys("i");
    assert!(cx.has(&format!("SNARE  +  {step:02}")));
    assert!(cx.has("37 / 128"));
    assert_eq!(number(cx, "Seek"), step + 1.0);
    cx.using("CUE", "space");
    assert_eq!(number(cx, "Seek"), step + 2.0);

    cx.using("Note", "i k space h i enter");
    assert!(cx.has("ik hi"));
    assert_eq!(cx.aria("Note")["value"], "");
    assert_eq!(number(cx, "Seek"), step + 2.0);
}

#[gpui::test]
fn the_wheel_the_stepper_and_the_pin_share_a_slot(cx: &mut TestAppContext) {
    let cx = launch(Route::default(), HEIGHT, cx);
    let slot = |cx: &mut VisualTestContext| {
        let wheel = cx.aria("Idea direction");
        let direction = wheel["value"].as_str().unwrap().to_string();
        (direction, cx.aria("PIN")["toggled"] == "True")
    };
    assert_eq!(slot(cx), ("EXPAND".into(), true));
    cx.using("Increase Slot", "space");
    assert_eq!(slot(cx), ("CUT".into(), false));
    cx.using("PIN", "space");
    assert_eq!(slot(cx), ("CUT".into(), true));
    cx.using("Idea direction", "end");
    assert_eq!(slot(cx), ("SYNTH".into(), true));
    assert!(cx.has("8"));
}

#[gpui::test]
fn the_controls_drive_the_readouts(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let cx = launch(Route::default(), HEIGHT, cx);
    cx.using("PAN", "end");
    assert!(cx.has("142.00"));
    assert_eq!(number(cx, "Left"), 0.0);
    cx.using("OUT", "home");
    assert_eq!(number(cx, "Output 1"), 0.0);
    cx.using("Channel 1", "end");
    cx.using("A", "right");
    assert_eq!(number(cx, "Channel 1"), 72.0);
    cx.using("B", "left");
    assert_eq!(number(cx, "Channel 1"), 100.0);
    cx.using("SCAN", "space");
    assert!(cx.has("off"));
    cx.using("Seek", "home");
    assert_eq!(cx.aria("Seek")["value"], "0 of 32 seconds");
    // The control before it steps ahead.
    cx.keys("shift-tab space");
    assert_eq!(cx.focused().as_deref(), Some("Forward"));
    assert_eq!(number(cx, "Seek"), 1.0);
}
