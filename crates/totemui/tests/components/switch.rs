use std::cell::Cell;
use std::rc::Rc;

use gpui::TestAppContext;
use totemui::{Edit, EditSource, Switch};

use crate::support::{Hands, Log, mount};

#[gpui::test]
fn keeps_its_own_state_and_commits_each_change(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| {
        Switch::new("mute", "MUTE", false).on_commit(log.listener())
    });
    assert_eq!(cx.aria("MUTE")["role"], "Switch");
    assert_eq!(cx.aria("MUTE")["toggled"], "False");
    cx.click(20.0, 14.0);
    assert_eq!(cx.aria("MUTE")["toggled"], "True");
    cx.keys("space");
    assert_eq!(cx.aria("MUTE")["toggled"], "False");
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
fn a_caller_can_reject_a_change(cx: &mut TestAppContext) {
    let changes = Log::new();
    let log = changes.clone();
    let cx = mount(cx, move |_, _| {
        Switch::new("mute", "MUTE", false).on_change(log.listener())
    });
    cx.click(20.0, 14.0);
    cx.click(20.0, 14.0);
    assert_eq!(changes.take(), [true, true]);
    assert_eq!(cx.aria("MUTE")["toggled"], "False");
}

#[gpui::test]
fn its_own_state_follows_the_property(cx: &mut TestAppContext) {
    let checked = Rc::new(Cell::new(false));
    let prop = checked.clone();
    let cx = mount(cx, move |_, _| Switch::new("mute", "MUTE", prop.get()));
    checked.set(true);
    cx.update(|window, _| window.refresh());
    assert_eq!(cx.aria("MUTE")["toggled"], "True");
    cx.click(20.0, 14.0);
    assert_eq!(cx.aria("MUTE")["toggled"], "False");
}
