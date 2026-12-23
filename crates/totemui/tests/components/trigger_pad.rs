use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, ParentElement, Styled,
    TestAppContext, VisualTestContext, Window, div,
};
use totemui::{EditSource, Label, TriggerPad, TriggerPadHit, TriggerPadOm, TriggerPadRelease};

use crate::support::{Hands, Log, mount};

/// What a pad reported, with its times rounded to milliseconds.
#[derive(Clone, Debug, PartialEq)]
enum Event {
    Hit(EditSource),
    Release { ms: u64, cancelled: bool },
}

fn pad(log: &Log<Event>) -> TriggerPad {
    let (hits, releases) = (log.clone(), log.clone());
    TriggerPad::new("hit", "HIT")
        .shortcut("K")
        .on_hit(move |hit: &TriggerPadHit, _, _| {
            assert_eq!(hit.pressure, None);
            hits.push(Event::Hit(hit.source));
        })
        .on_release(move |release: &TriggerPadRelease, _, _| {
            releases.push(Event::Release {
                ms: (release.held * 1000.0).round() as u64,
                cancelled: release.cancelled,
            });
        })
}

fn bench<'a>(cx: &'a mut TestAppContext, log: &Log<Event>) -> &'a mut VisualTestContext {
    let log = log.clone();
    mount(cx, move |_, _| pad(&log))
}

fn down(cx: &mut VisualTestContext, key: &'static str, is_held: bool) {
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held,
        prefer_character_input: false,
    });
}

fn up(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.simulate_event(KeyUpEvent { keystroke });
}

const POINTER: Event = Event::Hit(EditSource::Pointer);
const KEY: Event = Event::Hit(EditSource::Keyboard);

fn released(ms: u64) -> Event {
    let cancelled = false;
    Event::Release { ms, cancelled }
}

fn cancelled(ms: u64) -> Event {
    let cancelled = true;
    Event::Release { ms, cancelled }
}

#[gpui::test]
fn a_press_lasts_until_the_button_comes_up_anywhere(cx: &mut TestAppContext) {
    let log = Log::new();
    let cx = bench(cx, &log);
    cx.press(30.0, 30.0);
    assert_eq!(log.take(), [POINTER]);
    cx.wait(400);
    cx.drag(200.0, 200.0);
    assert!(log.take().is_empty());
    cx.release(200.0, 200.0);
    assert_eq!(log.take(), [released(400)]);
}

#[gpui::test]
fn holding_a_key_hits_once(cx: &mut TestAppContext) {
    let log = Log::new();
    let cx = bench(cx, &log);
    cx.keys("tab");
    for key in ["k", "enter", "space"] {
        down(cx, key, false);
        down(cx, key, true);
        // Nothing else can strike or lift a pad that is held.
        cx.click(30.0, 30.0);
        assert_eq!(log.take(), [KEY]);
        up(cx, key);
        assert_eq!(log.take(), [released(0)]);
    }
    cx.keys("ctrl-k j");
    assert!(log.take().is_empty());
}

#[gpui::test]
fn losing_focus_cancels_a_hit(cx: &mut TestAppContext) {
    let log = Log::new();
    let cx = bench(cx, &log);
    cx.keys("tab");
    down(cx, "space", false);
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    up(cx, "space");
    assert_eq!(log.take(), [KEY, cancelled(0)]);
}

#[gpui::test]
fn a_window_that_goes_to_the_back_cancels_a_hit(cx: &mut TestAppContext) {
    let log = Log::new();
    let cx = bench(cx, &log);
    cx.press(30.0, 30.0);
    cx.deactivate_window();
    cx.run_until_parked();
    assert_eq!(log.take(), [POINTER, cancelled(0)]);
    cx.release(30.0, 30.0);
    assert!(log.take().is_empty());
}

#[gpui::test]
fn becoming_disabled_cancels_a_hit(cx: &mut TestAppContext) {
    let log = Log::new();
    let disabled = Rc::new(Cell::new(false));
    let (pads, prop) = (log.clone(), disabled.clone());
    let cx = mount(cx, move |_, _| pad(&pads).disabled(prop.get()));
    cx.press(30.0, 30.0);
    disabled.set(true);
    cx.update(|window: &mut Window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(log.take(), [POINTER, cancelled(0)]);
    cx.release(30.0, 30.0);
    cx.click(30.0, 30.0);
    cx.keys("tab enter");
    assert!(log.take().is_empty());
}

#[gpui::test]
fn going_away_cancels_a_hit(cx: &mut TestAppContext) {
    let log = Log::new();
    let shown = Rc::new(Cell::new(true));
    let (pads, prop) = (log.clone(), shown.clone());
    let cx = mount(cx, move |_, _| -> AnyElement {
        if prop.get() {
            pad(&pads).into_any_element()
        } else {
            div().into_any_element()
        }
    });
    cx.press(30.0, 30.0);
    shown.set(false);
    for _ in 0..2 {
        cx.update(|window: &mut Window, _| window.refresh());
        cx.run_until_parked();
    }
    assert_eq!(log.take(), [POINTER, cancelled(0)]);
}

#[gpui::test]
fn zero_is_a_reading_like_any_other(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        div().flex().child(
            TriggerPad::new("hit", "HIT").om(TriggerPadOm::new().pressure(0.0).hold(0.0).repeat(
                totemui::Supplied::custom(|reading: &totemui::TriggerPadReading, _, _| {
                    use totemui::prelude::*;
                    Label::new(format!("{} {}", reading.action, reading.active)).id("repeat")
                }),
            )),
        )
    });
    assert_eq!(cx.aria("Last pressure")["numeric_value"], 0.0);
    assert_eq!(cx.aria("HIT false")["role"], "Label");
}

#[gpui::test]
fn a_wide_pad_can_be_struck_near_its_end(cx: &mut TestAppContext) {
    let log = Log::new();
    let hits = log.clone();
    let cx = mount(cx, move |_, _| {
        let hits = hits.clone();
        TriggerPad::new("hit", "CAPTURE")
            .width(72.0)
            .on_hit(move |_, _, _| hits.push(()))
    });
    cx.click(70.0, 30.0);
    assert_eq!(log.take().len(), 1);
    cx.click(74.0, 30.0);
    assert!(log.take().is_empty());
}
