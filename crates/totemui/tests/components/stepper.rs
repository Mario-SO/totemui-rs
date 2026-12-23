use gpui::TestAppContext;
use totemui::{Edit, EditSource, Stepper, StepperOm, prelude::*};

use crate::support::{Hands, Log, mount};

fn step(value: f64, source: EditSource) -> Edit<f64> {
    Edit { value, source }
}

#[gpui::test]
fn steps_until_the_limits(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| {
        Stepper::new("voices", "VOICES", 2.4)
            .range(1, 4)
            .format(|voices| format!("{voices:02}"))
            .on_commit(log.listener())
    });
    assert_eq!(cx.aria("VOICES")["role"], "Group");
    // Between the steps it settles on the nearest one.
    assert_eq!(cx.aria("02")["role"], "Label");
    cx.keys("tab");
    assert_eq!(cx.focused().as_deref(), Some("Decrease VOICES"));
    cx.keys("enter");
    assert_eq!(commits.take(), [step(1.0, EditSource::Keyboard)]);
    // The button is off at the limit.
    cx.keys("enter");
    assert!(commits.take().is_empty());
    cx.keys("tab space space space space");
    assert_eq!(cx.aria("04")["role"], "Label");
    let up = [2.0, 3.0, 4.0].map(|value| step(value, EditSource::Keyboard));
    assert_eq!(commits.take(), up);
    cx.click(12.0, 10.0);
    assert_eq!(commits.take(), [step(3.0, EditSource::Pointer)]);
}

#[gpui::test]
fn a_caller_can_reject_a_step(cx: &mut TestAppContext) {
    let changes = Log::new();
    let log = changes.clone();
    let cx = mount(cx, move |_, _| {
        Stepper::new("level", "LEVEL", 0.3)
            .range(0, 1)
            .step(0.1)
            .on_change(log.listener())
    });
    cx.keys("tab tab enter enter");
    assert_eq!(changes.take(), [0.4, 0.4]);
    assert_eq!(cx.aria("0.3")["role"], "Label");
}

#[gpui::test]
fn without_a_default_there_is_none_to_show(cx: &mut TestAppContext) {
    let shown = |default: Option<i32>| {
        move |_: &mut gpui::Window, _: &mut gpui::App| {
            let stepper = Stepper::new("step", "STEP", 8).om(StepperOm::new().default_value(
                totemui::Part::with(|value: totemui::Value| value.id("default")),
            ));
            match default {
                Some(default) => stepper.default_value(default),
                None => stepper,
            }
        }
    };
    let window = mount(cx, shown(Some(5)));
    assert!(window.has("5"));
    let window = mount(cx, shown(None));
    assert!(!window.has("0"));
}

#[gpui::test]
fn disabled_it_ignores_everything(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| {
        Stepper::new("step", "STEP", 8)
            .disabled(true)
            .on_commit(log.listener())
    });
    cx.keys("tab enter");
    cx.click(12.0, 10.0);
    assert!(commits.take().is_empty());
    assert_eq!(cx.focused(), None);
}

#[gpui::test]
#[should_panic(expected = "Stepper")]
fn names_itself_when_its_range_is_empty(cx: &mut TestAppContext) {
    mount(cx, |_, _| Stepper::new("step", "STEP", 8).range(5, 5));
}
