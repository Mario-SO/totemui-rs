use gpui::TestAppContext;
use totemui::{Edit, EditSource, OptionRow};

use crate::support::{Hands, Log, mount};

#[gpui::test]
fn toggles_from_pointer_and_keyboard(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| {
        OptionRow::new("snare", "SNARE", false).on_commit(log.listener())
    });
    cx.click(150.0, 15.0);
    assert_eq!(cx.aria("SNARE")["toggled"], "True");
    cx.keys("enter");
    assert_eq!(cx.aria("SNARE")["toggled"], "False");
    let edit = |value, source| Edit { value, source };
    assert_eq!(
        commits.take(),
        [
            edit(true, EditSource::Pointer),
            edit(false, EditSource::Keyboard),
        ]
    );
}

#[gpui::test]
fn is_as_wide_as_asked(cx: &mut TestAppContext) {
    let changes = Log::new();
    let log = changes.clone();
    let cx = mount(cx, move |_, _| {
        OptionRow::new("snare", "SNARE", false)
            .width(80.0)
            .on_change(log.listener())
    });
    cx.click(79.0, 15.0);
    cx.click(81.0, 15.0);
    assert_eq!(changes.take(), [true]);
}
