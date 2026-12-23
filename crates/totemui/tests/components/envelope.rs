use std::cell::Cell;
use std::rc::Rc;

use gpui::{TestAppContext, VisualTestContext};
use totemui::{Edit, EditSource, Envelope, EnvelopeShape};

use crate::support::{Hands, Log, mount};

/// Each quarter is 50 pixels wide, and the drop is 80. The decay's handle is at 55, 45.
fn amp() -> Envelope {
    let shape = EnvelopeShape {
        attack: 0.5,
        decay: 0.5,
        sustain: 0.5,
        release: 0.5,
    };
    Envelope::new("amp", "Amp", shape).width(210.0).height(90.0)
}

fn stage(cx: &mut VisualTestContext, name: &str) -> String {
    cx.aria(name)["value"].as_str().unwrap().to_string()
}

#[gpui::test]
fn a_drag_moves_the_nearest_handle(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| amp().on_commit(log.listener()));
    cx.press(57.0, 47.0);
    assert_eq!(cx.focused().as_deref(), Some("Amp decay"));
    // A press alone moves nothing.
    assert_eq!(stage(cx, "Amp decay"), "500 ms");
    cx.drag(67.0, 27.0);
    cx.release(67.0, 27.0);
    let value = EnvelopeShape {
        attack: 0.5,
        decay: 0.98,
        sustain: 0.75,
        release: 0.5,
    };
    let source = EditSource::Pointer;
    assert_eq!(commits.take(), [Edit { value, source }]);
}

#[gpui::test]
fn escape_puts_the_shape_back(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| amp().on_commit(log.listener()));
    cx.press(30.0, 5.0);
    cx.drag(40.0, 5.0);
    assert_eq!(stage(cx, "Amp attack"), "980 ms");
    cx.keys("escape");
    cx.drag(45.0, 5.0);
    cx.release(45.0, 5.0);
    assert_eq!(stage(cx, "Amp attack"), "500 ms");
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn every_stage_is_a_slider(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| amp().on_commit(log.listener()));
    cx.keys("tab tab tab right");
    assert_eq!(cx.focused().as_deref(), Some("Amp sustain"));
    assert_eq!(stage(cx, "Amp sustain"), "51%");
    assert_eq!(commits.take()[0].source, EditSource::Keyboard);
    cx.keys("tab end");
    assert_eq!(stage(cx, "Amp release"), "2 s");
    let aria = cx.aria("Amp release");
    assert_eq!(aria["role"], "Slider");
    assert_eq!(aria["numeric_value"], 100.0);
    // It is there already.
    commits.take();
    cx.keys("end");
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn becoming_disabled_puts_a_drag_back_at_once(cx: &mut TestAppContext) {
    let disabled = Rc::new(Cell::new(false));
    let prop = disabled.clone();
    let cx = mount(cx, move |_, _| amp().disabled(prop.get()));
    cx.press(30.0, 5.0);
    cx.drag(40.0, 5.0);
    disabled.set(true);
    cx.update(|window, _| window.refresh());
    assert_eq!(stage(cx, "Amp attack"), "500 ms");
}

#[gpui::test]
#[should_panic(expected = "Envelope")]
fn names_itself_when_it_has_no_span(cx: &mut TestAppContext) {
    mount(cx, |_, _| amp().span(0));
}
