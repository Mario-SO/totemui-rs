use std::cell::Cell;
use std::rc::Rc;

use gpui::{TestAppContext, VisualTestContext};
use totemui::{Chart, ChartOm, ChartSeries, prelude::*};

use crate::support::{Hands, Log, mount};

/// The plot starts at 6. Its samples are 50 pixels apart, starting at 1.
fn load(cursor: Option<usize>) -> Chart {
    let series = [
        ChartSeries::new("x", "X", [0.0, 100.0, 0.0]),
        ChartSeries::new("y", "Y", [100.0, f64::NAN, 0.0]),
    ];
    Chart::new("load", "Load", series)
        .width(103.0)
        .height(67.0)
        .cursor(cursor)
        .om(ChartOm::none())
}

/// Mount a chart whose owner takes every change.
fn follow(cx: &mut TestAppContext) -> (&mut VisualTestContext, Log<Option<usize>>) {
    let log = Log::new();
    let (cursor, changes) = (Rc::new(Cell::new(None)), log.clone());
    let cx = mount(cx, move |_, _| {
        let (owner, changes) = (cursor.clone(), changes.clone());
        load(cursor.get()).on_cursor_change(move |next, window, _| {
            owner.set(*next);
            changes.push(*next);
            window.refresh();
        })
    });
    (cx, log)
}

fn reads(cx: &mut VisualTestContext) -> String {
    cx.aria("Load")["value"].as_str().unwrap().to_string()
}

#[gpui::test]
fn the_pointer_reads_a_sample_until_it_leaves(cx: &mut TestAppContext) {
    let (cx, log) = follow(cx);
    assert_eq!(cx.aria("Load")["role"], "Slider");
    assert_eq!(reads(cx), "X 0, Y 0");
    let hover = |cx: &mut VisualTestContext, x, y| {
        cx.simulate_mouse_move(crate::support::at(x, y), None, gpui::Modifiers::none());
    };
    hover(cx, 57.0, 20.0);
    assert_eq!(reads(cx), "X 100, Y no data");
    hover(cx, 58.0, 22.0);
    hover(cx, 400.0, 300.0);
    assert_eq!(reads(cx), "X 0, Y 0");
    // The same sample is not reported twice.
    assert_eq!(log.take(), [Some(1), None]);
}

#[gpui::test]
fn a_press_reads_too(cx: &mut TestAppContext) {
    let (cx, log) = follow(cx);
    cx.press(11.0, 20.0);
    assert_eq!(cx.focused().as_deref(), Some("Load"));
    assert_eq!(reads(cx), "X 0, Y 100");
    cx.drag(57.0, 20.0);
    cx.drag(57.0, 200.0);
    cx.release(57.0, 200.0);
    assert_eq!(log.take(), [Some(0), Some(1), None]);
}

#[gpui::test]
fn keys_walk_the_samples(cx: &mut TestAppContext) {
    let (cx, log) = follow(cx);
    cx.keys("tab home");
    assert_eq!(reads(cx), "X 0, Y 100");
    cx.keys("left right cmd-right pageup pagedown end escape escape left");
    let expected = [
        Some(0),
        Some(1),
        Some(2),
        Some(0),
        Some(2),
        None,
        // Without a cursor the arrows start from the last sample.
        Some(1),
    ];
    assert_eq!(log.take(), expected);
}

#[gpui::test]
fn without_a_listener_it_is_an_image(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        load(Some(1))
            .format(|value| format!("{value}%"))
            .trailing(|reading, _, _| totemui::Label::new(format!("AT {}", reading.index)))
    });
    assert_eq!(cx.aria("Load: X 100%, Y no data")["role"], "Image");
    cx.keys("tab");
    assert_eq!(cx.focused(), None);
}

#[gpui::test]
fn a_cursor_past_the_end_reads_the_last_sample(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let om = ChartOm::new().scale(true).axis(true).threshold(80.0);
        load(Some(99)).om(om)
    });
    cx.aria("Load: X 0, Y 0");
    let cx = mount(cx, |_, _| Chart::new("load", "Empty", []));
    cx.aria("Empty: ");
}

#[gpui::test]
#[should_panic(expected = "Chart: ")]
fn it_names_itself_when_its_bounds_are_reversed(cx: &mut TestAppContext) {
    mount(cx, |_, _| load(None).range(1, 0));
}
