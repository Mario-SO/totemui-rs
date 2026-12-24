use std::cell::Cell;
use std::rc::Rc;

use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};
use totemui::{Curve, Edit, EditSource, Encoder};

use crate::support::{Hands, Log, at, mount};

fn level(cx: &mut VisualTestContext) -> f64 {
    cx.aria("CUT")["numeric_value"].as_f64().unwrap()
}

fn cut() -> Encoder {
    Encoder::new("cut", "CUT", 40).default_value(64)
}

fn edit(value: f64, source: EditSource) -> Edit<f64> {
    Edit { value, source }
}

#[gpui::test]
fn right_and_up_raise_it_and_shift_slows_it_down(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| cut().on_commit(log.listener()));
    cx.press(28.0, 28.0);
    assert_eq!(level(cx), 40.0);
    cx.drag(48.0, 8.0);
    assert_eq!(level(cx), 50.0);
    cx.simulate_mouse_move(at(128.0, 8.0), MouseButton::Left, Modifiers::shift());
    assert_eq!(level(cx), 52.0);
    // Letting go of Shift does not make it jump.
    cx.drag(128.0, 8.0);
    assert_eq!(level(cx), 52.0);
    assert!(commits.take().is_empty());
    cx.release(128.0, 8.0);
    assert_eq!(commits.take(), [edit(52.0, EditSource::Pointer)]);
}

#[gpui::test]
fn it_stops_at_its_ends_and_counts_from_where_it_started(cx: &mut TestAppContext) {
    let changes = Log::new();
    let log = changes.clone();
    let cx = mount(cx, move |_, _| {
        cut().sensitivity(1).on_change(log.listener())
    });
    cx.press(28.0, 28.0);
    cx.drag(-90.0, 28.0);
    cx.drag(27.0, 28.0);
    assert_eq!(changes.take(), [0.0, 39.0]);
}

#[gpui::test]
fn escape_puts_a_drag_back_until_the_button_comes_up(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| cut().on_commit(log.listener()));
    cx.press(28.0, 28.0);
    cx.drag(68.0, 28.0);
    assert_eq!(level(cx), 50.0);
    cx.keys("escape");
    assert_eq!(level(cx), 40.0);
    cx.drag(108.0, 28.0);
    cx.release(108.0, 28.0);
    assert_eq!(level(cx), 40.0);
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn keys_step_and_commit_on_release(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| cut().on_commit(log.listener()));
    cx.keys("tab up pagedown end right home delete");
    let edits = [41.0, 31.0, 100.0, 0.0, 64.0].map(|value| edit(value, EditSource::Keyboard));
    assert_eq!(commits.take(), edits);
    assert_eq!(cx.aria("CUT")["role"], "Slider");
}

#[gpui::test]
fn a_double_click_restores_the_default(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| cut().on_commit(log.listener()));
    cx.double_click(28.0, 28.0);
    assert_eq!(commits.take(), [edit(64.0, EditSource::Pointer)]);
}

#[gpui::test]
fn the_wheel_commits_when_it_rests(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| cut().wheel(true).on_commit(log.listener()));
    cx.scroll(28.0, 28.0, -2.0);
    assert_eq!(level(cx), 38.0);
    cx.wait(300);
    assert_eq!(commits.take(), [edit(38.0, EditSource::Wheel)]);
}

#[gpui::test]
fn a_press_alone_leaves_a_log_curve_where_it_is(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Encoder::new("cut", "CUT", 20)
            .range(20, 20_000)
            .step(10)
            .curve(Curve::Log)
    });
    cx.press(28.0, 28.0);
    cx.drag(29.0, 28.0);
    assert_eq!(level(cx), 20.0);
    cx.drag(32.0, 28.0);
    assert_eq!(level(cx), 30.0);
}

#[gpui::test]
fn becoming_disabled_puts_a_drag_back(cx: &mut TestAppContext) {
    let disabled = Rc::new(Cell::new(false));
    let prop = disabled.clone();
    let cx = mount(cx, move |_, _| cut().disabled(prop.get()));
    cx.press(28.0, 28.0);
    cx.drag(68.0, 28.0);
    disabled.set(true);
    cx.update(|window, _| window.refresh());
    cx.release(68.0, 28.0);
    assert_eq!(level(cx), 40.0);
    cx.keys("tab");
    assert_eq!(cx.focused(), None);
}

#[gpui::test]
fn a_resting_wheel_commits_to_the_handler_of_the_day(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let song = Rc::new(Cell::new(1));
    let prop = song.clone();
    let cx = mount(cx, move |_, _| {
        let (song, log) = (prop.get(), log.clone());
        cut()
            .wheel(true)
            .on_commit(move |edit, _, _| log.push((song, edit.value)))
    });
    cx.scroll(28.0, 28.0, 1.0);
    song.set(2);
    cx.update(|window, _| window.refresh());
    cx.wait(300);
    assert_eq!(commits.take(), [(2, 41.0)]);
}

#[gpui::test]
fn becoming_disabled_puts_the_wheel_and_keys_back_at_once(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let disabled = Rc::new(Cell::new(false));
    let prop = disabled.clone();
    let cx = mount(cx, move |_, _| {
        cut()
            .wheel(true)
            .disabled(prop.get())
            .on_commit(log.listener())
    });
    let turns: [fn(&mut VisualTestContext); 2] = [
        |cx| cx.scroll(28.0, 28.0, 1.0),
        |cx| cx.simulate_keystrokes("tab right"),
    ];
    for turn in turns {
        disabled.set(false);
        cx.update(|window, _| window.refresh());
        turn(cx);
        assert_eq!(level(cx), 41.0);
        disabled.set(true);
        cx.update(|window, _| window.refresh());
        assert_eq!(level(cx), 40.0);
        cx.wait(300);
        assert_eq!(level(cx), 40.0);
        assert!(commits.take().is_empty());
    }
}

#[gpui::test]
#[should_panic(expected = "Encoder: Expected a positive finite sensitivity")]
fn names_itself_when_its_sensitivity_is_zero(cx: &mut TestAppContext) {
    mount(cx, |_, _| cut().sensitivity(0));
}
