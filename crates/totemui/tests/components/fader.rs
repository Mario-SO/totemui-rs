use std::cell::Cell;
use std::rc::Rc;

use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};
use totemui::{Edit, EditSource, Fader, Orientation};

use crate::support::{Hands, Log, at, mount};

/// The middle of the pixel that stands for a percentage of the default travel.
fn along(percent: f32) -> f32 {
    percent * 1.8 + 0.5
}

fn level(cx: &mut VisualTestContext) -> f64 {
    cx.aria("GAIN")["numeric_value"].as_f64().unwrap()
}

fn gain() -> Fader {
    Fader::new("gain", "GAIN", 50)
}

fn edit(value: f64, source: EditSource) -> Edit<f64> {
    Edit { value, source }
}

#[gpui::test]
fn a_drag_follows_the_pointer_and_commits_once(cx: &mut TestAppContext) {
    let (changes, commits) = (Log::new(), Log::new());
    let (changed, committed) = (changes.clone(), commits.clone());
    let value = Rc::new(Cell::new(50.0));
    let cx = mount(cx, move |_, _| {
        let (value, changed) = (value.clone(), changed.clone());
        Fader::new("gain", "GAIN", value.get())
            .on_change(move |next, _, _| {
                value.set(*next);
                changed.push(*next);
            })
            .on_commit(committed.listener())
    });
    cx.press(along(20.0), 10.0);
    cx.drag(along(30.0), 10.0);
    // Off the control and past its end.
    cx.drag(900.0, 400.0);
    assert!(commits.take().is_empty());
    cx.release(900.0, 400.0);
    assert_eq!(changes.take(), [20.0, 30.0, 100.0]);
    assert_eq!(commits.take(), [edit(100.0, EditSource::Pointer)]);
    // The button is up, so the fader no longer listens.
    cx.drag(along(10.0), 10.0);
    assert_eq!(level(cx), 100.0);
}

#[gpui::test]
fn shift_picks_the_handle_up_and_moves_it_finely(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| gain());
    let shift = Modifiers::shift();
    cx.simulate_mouse_down(at(10.5, 10.0), MouseButton::Left, shift);
    assert_eq!(level(cx), 50.0);
    cx.simulate_mouse_move(at(100.5, 10.0), MouseButton::Left, shift);
    assert_eq!(level(cx), 55.0);
}

#[gpui::test]
fn escape_puts_a_drag_back_until_the_button_comes_up(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| gain().on_commit(log.listener()));
    cx.press(along(20.0), 10.0);
    assert_eq!(level(cx), 20.0);
    cx.keys("escape");
    assert_eq!(level(cx), 50.0);
    cx.drag(along(80.0), 10.0);
    assert_eq!(level(cx), 50.0);
    cx.release(along(80.0), 10.0);
    assert!(commits.take().is_empty());
    cx.click(along(80.0), 10.0);
    assert_eq!(commits.take(), [edit(80.0, EditSource::Pointer)]);
}

#[gpui::test]
fn keys_step_and_commit_on_release(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| {
        gain().default_value(30).on_commit(log.listener())
    });
    cx.keys("tab right");
    assert_eq!(commits.take(), [edit(51.0, EditSource::Keyboard)]);
    cx.keys("pageup end home");
    assert_eq!(level(cx), 0.0);
    let values: Vec<f64> = commits.take().iter().map(|edit| edit.value).collect();
    assert_eq!(values, [61.0, 100.0, 0.0]);
    cx.keys("backspace");
    assert_eq!(commits.take(), [edit(30.0, EditSource::Keyboard)]);
}

#[gpui::test]
fn a_double_click_restores_the_default(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| gain().default_value(30));
    cx.double_click(along(80.0), 10.0);
    assert_eq!(level(cx), 30.0);
}

#[gpui::test]
fn the_wheel_commits_when_it_rests(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| gain().wheel(true).on_commit(log.listener()));
    cx.scroll(50.0, 10.0, 1.0);
    cx.scroll(50.0, 10.0, 2.0);
    assert_eq!(level(cx), 53.0);
    assert!(commits.take().is_empty());
    cx.wait(300);
    assert_eq!(commits.take(), [edit(53.0, EditSource::Wheel)]);
}

#[gpui::test]
fn a_wheel_that_is_switched_off_still_commits(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let wheel = Rc::new(Cell::new(true));
    let prop = wheel.clone();
    let cx = mount(cx, move |_, _| {
        gain().wheel(prop.get()).on_commit(log.listener())
    });
    cx.scroll(50.0, 10.0, 1.0);
    wheel.set(false);
    cx.update(|window, _| window.refresh());
    cx.wait(300);
    assert_eq!(commits.take(), [edit(51.0, EditSource::Wheel)]);
}

#[gpui::test]
fn without_wheel_it_lets_the_page_scroll(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| gain());
    cx.scroll(50.0, 10.0, 1.0);
    assert_eq!(level(cx), 50.0);
}

#[gpui::test]
fn vertical_it_rises_upwards(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| gain().orientation(Orientation::Vertical));
    cx.click(10.0, 0.5);
    assert_eq!(level(cx), 100.0);
    cx.click(10.0, 180.5);
    assert_eq!(level(cx), 0.0);
    assert_eq!(cx.aria("GAIN")["orientation"], "Vertical");
}

#[gpui::test]
fn becoming_disabled_puts_a_drag_back(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let disabled = Rc::new(Cell::new(false));
    let prop = disabled.clone();
    let cx = mount(cx, move |_, _| {
        gain().disabled(prop.get()).on_commit(log.listener())
    });
    cx.press(along(20.0), 10.0);
    disabled.set(true);
    cx.update(|window, _| window.refresh());
    cx.release(along(20.0), 10.0);
    assert_eq!(level(cx), 50.0);
    cx.click(along(20.0), 10.0);
    assert_eq!(level(cx), 50.0);
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn a_resting_wheel_commits_to_the_handler_of_the_day(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let song = Rc::new(Cell::new(1));
    let prop = song.clone();
    let cx = mount(cx, move |_, _| {
        let (song, log) = (prop.get(), log.clone());
        gain()
            .wheel(true)
            .on_commit(move |edit, _, _| log.push((song, edit.value)))
    });
    cx.scroll(50.0, 10.0, 1.0);
    song.set(2);
    cx.update(|window, _| window.refresh());
    cx.wait(300);
    assert_eq!(commits.take(), [(2, 51.0)]);
}

#[gpui::test]
fn becoming_disabled_puts_the_wheel_and_keys_back_at_once(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let disabled = Rc::new(Cell::new(false));
    let prop = disabled.clone();
    let cx = mount(cx, move |_, _| {
        gain()
            .wheel(true)
            .disabled(prop.get())
            .on_commit(log.listener())
    });
    let turns: [fn(&mut VisualTestContext); 2] = [
        |cx| cx.scroll(50.0, 10.0, 1.0),
        |cx| cx.simulate_keystrokes("tab right"),
    ];
    for turn in turns {
        disabled.set(false);
        cx.update(|window, _| window.refresh());
        turn(cx);
        assert_eq!(level(cx), 51.0);
        disabled.set(true);
        cx.update(|window, _| window.refresh());
        assert_eq!(level(cx), 50.0);
        cx.wait(300);
        assert_eq!(level(cx), 50.0);
        assert!(commits.take().is_empty());
    }
}

#[gpui::test]
#[should_panic(expected = "Fader")]
fn names_itself_when_its_range_is_empty(cx: &mut TestAppContext) {
    mount(cx, |_, _| gain().range(10, 0));
}
