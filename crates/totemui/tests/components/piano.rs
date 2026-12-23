use std::cell::Cell;
use std::rc::Rc;

use gpui::{IntoElement, TestAppContext, div};
use totemui::{EditSource, Piano};

use crate::support::{Hands, Log, mount};

/// C4 to B4, because the black keys at both ends bring in their neighbors.
fn piano(log: &Log<String>) -> Piano {
    let (on, off) = (log.clone(), log.clone());
    Piano::new("keys", "Keys")
        .range(61, 70)
        .cell(20.0)
        .on_note_on(move |hit, _, _| {
            let by = match hit.source {
                EditSource::Keyboard => "key",
                _ => "pointer",
            };
            on.push(format!("{} on {} {by}", hit.note, hit.velocity));
        })
        .on_note_off(move |note, _, _| off.push(format!("{note} off")))
}

#[gpui::test]
fn it_shows_what_is_played_elsewhere(cx: &mut TestAppContext) {
    let log = Log::new();
    let cx = mount(cx, move |_, _| piano(&log).active([64]));
    assert_eq!(cx.aria("E4")["toggled"], "True");
    assert_eq!(cx.aria("C4")["toggled"], "False");
    assert_eq!(cx.aria("B4")["role"], "Button");
}

#[gpui::test]
fn a_drag_glides_between_keys(cx: &mut TestAppContext) {
    let log = Log::new();
    let notes = log.clone();
    let cx = mount(cx, move |_, _| piano(&notes));
    cx.press(5.0, 71.9);
    assert_eq!(cx.focused().as_deref(), Some("C4"));
    assert_eq!(cx.aria("C4")["toggled"], "True");
    // Along the same key, onto the next, onto a black one, and off the piano.
    cx.drag(6.0, 60.0);
    cx.drag(30.0, 60.0);
    cx.drag(17.0, 0.0);
    cx.drag(17.0, 200.0);
    cx.release(17.0, 200.0);
    assert_eq!(
        log.take(),
        [
            "60 on 1 pointer",
            "60 off",
            "62 on 0.88 pointer",
            "62 off",
            "61 on 0.3 pointer",
            "61 off",
        ]
    );
}

#[gpui::test]
fn keys_play_while_they_are_down(cx: &mut TestAppContext) {
    let log = Log::new();
    let notes = log.clone();
    let cx = mount(cx, move |_, _| piano(&notes));
    cx.keys("tab right right space");
    assert_eq!(log.take(), ["62 on 0.8 key", "62 off"]);
    // Moving on lets go.
    cx.simulate_keystrokes("space right");
    assert_eq!(cx.focused().as_deref(), Some("D#4"));
    assert_eq!(log.take(), ["62 on 0.8 key", "62 off"]);
    cx.keys("end up home down");
    assert_eq!(cx.focused().as_deref(), Some("C4"));
    assert!(log.take().is_empty());
}

#[gpui::test]
fn a_held_note_stops_when_the_piano_is_disabled(cx: &mut TestAppContext) {
    let log = Log::new();
    let disabled = Rc::new(Cell::new(false));
    let (notes, prop) = (log.clone(), disabled.clone());
    let cx = mount(cx, move |_, _| piano(&notes).disabled(prop.get()));
    cx.press(5.0, 71.9);
    disabled.set(true);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(log.take(), ["60 on 1 pointer", "60 off"]);
    cx.drag(30.0, 60.0);
    cx.release(30.0, 60.0);
    assert!(log.take().is_empty());
}

#[gpui::test]
fn a_held_note_stops_when_the_piano_goes_away(cx: &mut TestAppContext) {
    let log = Log::new();
    let gone = Rc::new(Cell::new(false));
    let (notes, prop) = (log.clone(), gone.clone());
    let cx = mount(cx, move |_, _| {
        if prop.get() {
            div().into_any_element()
        } else {
            piano(&notes).into_any_element()
        }
    });
    cx.press(5.0, 71.9);
    gone.set(true);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(log.take(), ["60 on 1 pointer", "60 off"]);
}

#[gpui::test]
fn a_held_note_stops_when_the_window_loses_focus(cx: &mut TestAppContext) {
    let log = Log::new();
    let notes = log.clone();
    let cx = mount(cx, move |_, _| piano(&notes));
    cx.press(5.0, 71.9);
    cx.deactivate_window();
    cx.run_until_parked();
    assert_eq!(log.take(), ["60 on 1 pointer", "60 off"]);
}

#[gpui::test]
#[should_panic(expected = "Piano")]
fn names_itself_when_there_are_no_keys(cx: &mut TestAppContext) {
    mount(cx, |_, _| Piano::new("keys", "Keys").range(60, 60));
}
