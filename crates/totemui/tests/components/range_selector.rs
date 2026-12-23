use std::cell::Cell;
use std::rc::Rc;

use gpui::{TestAppContext, VisualTestContext};
use totemui::{Edit, EditSource, Interval, RangeSelector};

use crate::support::{Hands, Log, mount};

/// The middle of the pixel that stands for a value.
fn along(value: f32) -> f32 {
    value * 3.0 + 0.5
}

fn repeat(start: f64, end: f64) -> RangeSelector {
    RangeSelector::new("loop", "LOOP", (start, end)).range(0, 60)
}

fn ends(cx: &mut VisualTestContext) -> (f64, f64) {
    let mut end = |name| cx.aria(name)["numeric_value"].as_f64().unwrap();
    (end("LOOP start"), end("LOOP end"))
}

fn edit(start: f64, end: f64, source: EditSource) -> Edit<Interval> {
    let value = Interval { start, end };
    Edit { value, source }
}

#[gpui::test]
fn a_drag_moves_the_nearest_end(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| repeat(12.0, 36.0).on_commit(log.listener()));
    cx.press(along(10.0), 10.0);
    assert_eq!(cx.focused().as_deref(), Some("LOOP start"));
    cx.drag(along(20.0), 10.0);
    cx.release(along(20.0), 10.0);
    assert_eq!(commits.take(), [edit(20.0, 36.0, EditSource::Pointer)]);
    cx.click(along(50.0), 10.0);
    assert_eq!(cx.focused().as_deref(), Some("LOOP end"));
    assert_eq!(ends(cx), (20.0, 50.0));
}

#[gpui::test]
fn coincident_ends_come_apart_either_way(cx: &mut TestAppContext) {
    for (to, apart, name) in [
        (40.0, (30.0, 40.0), "LOOP end"),
        (20.0, (20.0, 30.0), "LOOP start"),
    ] {
        let cx = mount(cx, |_, _| repeat(30.0, 30.0));
        cx.press(along(30.0), 10.0);
        cx.drag(along(to), 10.0);
        cx.release(along(to), 10.0);
        assert_eq!(ends(cx), apart);
        assert_eq!(cx.focused().as_deref(), Some(name));
    }
}

#[gpui::test]
fn keys_move_one_end_as_far_as_the_other(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| {
        repeat(12.0, 36.0).min_span(2).on_commit(log.listener())
    });
    cx.keys("tab right end");
    assert_eq!(ends(cx), (34.0, 36.0));
    assert_eq!(cx.aria("LOOP start")["max_numeric_value"], 34.0);
    cx.keys("tab home end left");
    assert_eq!(ends(cx), (34.0, 59.0));
    let last = commits.take().pop();
    assert_eq!(last, Some(edit(34.0, 59.0, EditSource::Keyboard)));
}

#[gpui::test]
fn escape_puts_both_back(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| repeat(12.0, 36.0).on_commit(log.listener()));
    cx.press(along(20.0), 10.0);
    cx.keys("escape");
    cx.drag(along(30.0), 10.0);
    cx.release(along(30.0), 10.0);
    assert_eq!(ends(cx), (12.0, 36.0));
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn becoming_disabled_puts_a_drag_back_at_once(cx: &mut TestAppContext) {
    let disabled = Rc::new(Cell::new(false));
    let prop = disabled.clone();
    let cx = mount(cx, move |_, _| repeat(12.0, 36.0).disabled(prop.get()));
    cx.press(along(20.0), 10.0);
    assert_eq!(ends(cx), (20.0, 36.0));
    disabled.set(true);
    cx.update(|window, _| window.refresh());
    assert_eq!(ends(cx), (12.0, 36.0));
}

#[gpui::test]
#[should_panic(expected = "RangeSelector: Expected 0 ≤ min_span")]
fn names_itself_when_the_least_span_does_not_fit(cx: &mut TestAppContext) {
    mount(cx, |_, _| repeat(12.0, 36.0).min_span(61));
}
