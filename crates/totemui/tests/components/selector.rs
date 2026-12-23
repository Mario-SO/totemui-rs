use gpui::{SharedString, Styled, TestAppContext, VisualTestContext, div, px};
use totemui::{Edit, EditSource, Selector, SelectorOption};

use crate::support::{Hands, Log, mount};

/// The left edge of an option. Each is 34 pixels wide: a face of 20, its padding and the border.
fn option(index: usize) -> f32 {
    index as f32 * 38.0
}

/// Three routes, of which the second is unavailable.
fn routes<'a>(
    cx: &'a mut TestAppContext,
    commits: &Log<Edit<SharedString>>,
) -> &'a mut VisualTestContext {
    let log = commits.clone();
    mount(cx, move |_, _| {
        let options = [
            SelectorOption::new("a", "PAD"),
            SelectorOption::new("b", "MIC").disabled(true),
            SelectorOption::new("c", "AUX"),
        ];
        Selector::new("route", "ROUTE", "a", options)
            .option(|_, _, _, _| div().w(px(20.0)).h(px(20.0)))
            .on_commit(log.listener())
    })
}

fn edit(value: &'static str, source: EditSource) -> Edit<SharedString> {
    let value = value.into();
    Edit { value, source }
}

#[gpui::test]
fn picks_with_the_pointer_once(cx: &mut TestAppContext) {
    let commits = Log::new();
    let cx = routes(cx, &commits);
    cx.click(option(2) + 5.0, 10.0);
    cx.click(option(2) + 5.0, 10.0);
    cx.click(option(1) + 5.0, 10.0);
    assert_eq!(commits.take(), [edit("c", EditSource::Pointer)]);
    assert_eq!(cx.aria("AUX")["toggled"], "True");
    assert_eq!(cx.aria("PAD")["toggled"], "False");
    assert_eq!(cx.aria("PAD")["role"], "RadioButton");
    assert_eq!(cx.aria("ROUTE")["role"], "RadioGroup");
}

#[gpui::test]
fn arrows_skip_unavailable_options_and_take_focus_along(cx: &mut TestAppContext) {
    let commits = Log::new();
    let cx = routes(cx, &commits);
    cx.keys("tab");
    assert_eq!(cx.focused().as_deref(), Some("PAD"));
    cx.keys("right");
    assert_eq!(cx.focused().as_deref(), Some("AUX"));
    cx.keys("right end home");
    assert_eq!(cx.focused().as_deref(), Some("PAD"));
    let picks = ["c", "a", "c", "a"].map(|id| edit(id, EditSource::Keyboard));
    assert_eq!(commits.take(), picks);
    // One stop for the whole group.
    cx.keys("tab");
    assert_eq!(cx.focused().as_deref(), Some("PAD"));
}
