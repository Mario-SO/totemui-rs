use std::cell::Cell;
use std::rc::Rc;

use gpui::{TestAppContext, VisualTestContext};
use totemui::{Edit, EditSource, Scrubber};

use crate::support::{Hands, Log, mount};

/// The middle of the pixel that stands for a second.
fn along(seconds: f32) -> f32 {
    seconds * 3.0 + 0.5
}

fn seek() -> Scrubber {
    Scrubber::new("seek", "SEEK", 24, 60)
}

fn position(cx: &mut VisualTestContext) -> f64 {
    cx.aria("SEEK")["numeric_value"].as_f64().unwrap()
}

fn edit(value: f64, source: EditSource) -> Edit<f64> {
    Edit { value, source }
}

#[gpui::test]
fn it_says_where_it_is(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| seek());
    let aria = cx.aria("SEEK");
    assert_eq!(aria["role"], "Slider");
    assert_eq!(aria["value"], "24 of 60 seconds");
    assert_eq!(aria["max_numeric_value"], 60.0);
}

#[gpui::test]
fn a_drag_commits_once(cx: &mut TestAppContext) {
    let (changes, commits) = (Log::new(), Log::new());
    let (changed, committed) = (changes.clone(), commits.clone());
    let value = Rc::new(Cell::new(24.0));
    let cx = mount(cx, move |_, _| {
        let (value, changed) = (value.clone(), changed.clone());
        Scrubber::new("seek", "SEEK", value.get(), 60)
            .on_change(move |next, _, _| {
                value.set(*next);
                changed.push(*next);
            })
            .on_commit(committed.listener())
    });
    cx.press(along(10.0), 10.0);
    cx.drag(along(30.0), 10.0);
    cx.drag(900.0, 200.0);
    assert!(commits.take().is_empty());
    cx.release(900.0, 200.0);
    assert_eq!(changes.take(), [10.0, 30.0, 60.0]);
    assert_eq!(commits.take(), [edit(60.0, EditSource::Pointer)]);
}

#[gpui::test]
fn escape_puts_a_drag_back(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| seek().on_commit(log.listener()));
    cx.press(along(10.0), 10.0);
    cx.keys("escape");
    assert_eq!(position(cx), 24.0);
    cx.drag(along(50.0), 10.0);
    cx.release(along(50.0), 10.0);
    assert_eq!(position(cx), 24.0);
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn keys_step_and_commit_on_release(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| seek().on_commit(log.listener()));
    cx.keys("tab right");
    assert_eq!(commits.take(), [edit(25.0, EditSource::Keyboard)]);
    cx.keys("pageup down home left");
    assert_eq!(position(cx), 0.0);
    let values: Vec<f64> = commits.take().iter().map(|edit| edit.value).collect();
    assert_eq!(values, [31.0, 30.0, 0.0]);
}

#[gpui::test]
fn disabled_it_stays_put(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| seek().disabled(true));
    cx.click(along(10.0), 10.0);
    cx.keys("tab right");
    assert_eq!(position(cx), 24.0);
}

#[gpui::test]
fn becoming_disabled_puts_it_back_at_once(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let disabled = Rc::new(Cell::new(false));
    let prop = disabled.clone();
    let cx = mount(cx, move |_, _| {
        seek().disabled(prop.get()).on_commit(log.listener())
    });
    cx.press(along(10.0), 10.0);
    assert_eq!(position(cx), 10.0);
    disabled.set(true);
    cx.update(|window, _| window.refresh());
    assert_eq!(position(cx), 24.0);
    cx.release(along(10.0), 10.0);
    assert_eq!(position(cx), 24.0);
    assert!(commits.take().is_empty());
}

#[gpui::test]
#[should_panic(expected = "Scrubber")]
fn names_itself_when_there_is_nothing_to_seek(cx: &mut TestAppContext) {
    mount(cx, |_, _| Scrubber::new("seek", "SEEK", 0, 0));
}
