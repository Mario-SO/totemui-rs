#![allow(
    clippy::single_range_in_vec_init,
    reason = "a list of selections may well hold one"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    ClipboardItem, InteractiveElement, Modifiers, MouseButton, ParentElement, SharedString,
    TestAppContext, VisualTestContext, div,
};
use totemui::{Bindings, Edit, EditSource, TextInput, TextInputOm, prelude::*};

use crate::support::{Hands, Log, at, mount};

/// The place in front of a letter. The field has a border of 1 and a padding of 10. The test
/// platform's glyphs are 6.6 pixels wide, with 1 between them.
fn before(letter: usize) -> f32 {
    11.0 + 7.6 * letter as f32
}

const LINE: f32 = 17.0;

fn text(cx: &mut VisualTestContext) -> String {
    cx.aria("NOTE")["value"].as_str().unwrap().to_string()
}

fn note(value: &str) -> TextInput {
    TextInput::new("note", "NOTE", value.to_string())
}

fn commit(value: &'static str) -> Edit<SharedString> {
    Edit {
        value: value.into(),
        source: EditSource::Text,
    }
}

#[gpui::test]
fn takes_what_is_typed_and_commits_once_it_settles(cx: &mut TestAppContext) {
    let (changes, commits) = (Log::new(), Log::new());
    let (changed, committed) = (changes.clone(), commits.clone());
    let value = Rc::new(RefCell::new(SharedString::from("A")));
    let cx = mount(cx, move |_, _| {
        let (value, changed) = (value.clone(), changed.clone());
        let current = value.borrow().clone();
        note(&current)
            .on_change(move |next, _, _| {
                *value.borrow_mut() = next.clone();
                changed.push(next.clone());
            })
            .on_commit(committed.listener())
    });
    let aria = cx.aria("NOTE");
    assert_eq!(aria["role"], "TextInput");
    cx.click(before(1), LINE);
    cx.simulate_input("bc d");
    assert_eq!(changes.take(), ["Ab", "Abc", "Abc ", "Abc d"]);
    assert!(commits.take().is_empty());
    cx.keys("enter enter");
    assert_eq!(commits.take(), [commit("Abc d")]);
    cx.keys("backspace");
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    assert_eq!(commits.take(), [commit("Abc ")]);
    // The same text again is not a change.
    cx.click(before(4), LINE);
    cx.keys("x backspace enter");
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn a_caller_can_reject_an_edit(cx: &mut TestAppContext) {
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| {
        note("KEEP")
            .on_change(|_, _, _| {})
            .on_commit(log.listener())
    });
    cx.click(before(4), LINE);
    cx.simulate_input("x");
    cx.keys("enter");
    assert_eq!(text(cx), "KEEP");
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn tab_selects_everything_and_typing_replaces_it(cx: &mut TestAppContext) {
    let selections = Log::new();
    let (log, status) = (selections.clone(), Log::new());
    let statuses = status.clone();
    let cx = mount(cx, move |_, _| {
        let status = status.clone();
        note("one two")
            .on_selection_change(log.listener())
            .trailing(move |reading, _, _| {
                status.push(format!("{:?}", reading.status));
                div()
            })
    });
    cx.keys("tab");
    assert_eq!(selections.take(), [0..7]);
    // A selection is not a draft yet.
    assert_eq!(statuses.take().last().unwrap(), "Ready");
    cx.simulate_input("z");
    assert_eq!(text(cx), "z");
    assert_eq!(statuses.take().last().unwrap(), "Draft");
}

#[gpui::test]
fn keys_move_select_and_delete(cx: &mut TestAppContext) {
    let selections = Log::new();
    let log = selections.clone();
    let cx = mount(cx, move |_, _| {
        note("one twö 👩‍🚀").on_selection_change(log.listener())
    });
    let end = "one twö 👩‍🚀".len();
    cx.keys("tab right left");
    // An astronaut is one letter.
    assert_eq!(selections.take(), [0..end, end..end, 9..9]);
    cx.keys("shift-left shift-left home shift-right end shift-home");
    assert_eq!(selections.take().last(), Some(&(0..end)));
    // Without Shift, an arrow drops the selection on its side.
    cx.keys("left");
    assert_eq!(selections.take(), [0..0]);
    cx.keys("delete");
    assert_eq!(text(cx), "ne twö 👩‍🚀");
    cx.keys("end backspace backspace backspace");
    assert_eq!(text(cx), "ne tw");
}

#[gpui::test]
fn the_pointer_selects_letters_words_and_everything(cx: &mut TestAppContext) {
    let selections = Log::new();
    let log = selections.clone();
    let cx = mount(cx, move |_, _| {
        note("one two").on_selection_change(log.listener())
    });
    cx.press(before(5), LINE);
    cx.drag(before(2), LINE);
    cx.drag(-50.0, 300.0);
    cx.release(-50.0, 300.0);
    assert_eq!(selections.take(), [5..5, 2..5, 0..5]);
    // The button is up.
    cx.drag(before(7), LINE);
    assert!(selections.take().is_empty());
    let shift = Modifiers::shift();
    cx.simulate_mouse_down(at(before(3), LINE), MouseButton::Left, shift);
    cx.simulate_mouse_up(at(before(3), LINE), MouseButton::Left, shift);
    assert_eq!(selections.take(), [3..5]);
    cx.double_click(before(5), LINE);
    assert_eq!(selections.take().last(), Some(&(4..7)));
}

#[gpui::test]
fn the_clipboard_and_undo_work_on_the_selection(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| note("one two"));
    let (all, copy, cut, paste, undo, redo) = if cx.cx.read(|cx| cx.platform_info().is_mac()) {
        ("cmd-a", "cmd-c", "cmd-x", "cmd-v", "cmd-z", "cmd-shift-z")
    } else {
        (
            "ctrl-a",
            "ctrl-c",
            "ctrl-x",
            "ctrl-v",
            "ctrl-z",
            "ctrl-shift-z",
        )
    };
    let clipboard = |cx: &mut VisualTestContext| {
        cx.cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap()
    };
    cx.keys("tab");
    cx.keys(all);
    cx.keys(copy);
    assert_eq!(clipboard(cx), "one two");
    cx.keys(cut);
    assert_eq!(text(cx), "");
    cx.keys(undo);
    assert_eq!(text(cx), "one two");
    cx.keys(redo);
    assert_eq!(text(cx), "");
    cx.cx
        .write_to_clipboard(ClipboardItem::new_string("a\r\nb".into()));
    cx.keys(paste);
    assert_eq!(text(cx), "a b");
    // Letters typed in a row go together.
    cx.simulate_input("cd");
    cx.keys(undo);
    assert_eq!(text(cx), "a b");
}

#[gpui::test]
fn accepts_no_more_than_its_length(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| note("").max_length(3).auto_focus(true));
    assert_eq!(cx.focused().as_deref(), Some("NOTE"));
    cx.simulate_input("abcd");
    assert_eq!(text(cx), "abc");
}

#[gpui::test]
fn plain_keys_stay_in_the_field(cx: &mut TestAppContext) {
    let log = Log::new();
    let shortcuts = log.clone();
    let cx = mount(cx, move |_, _| {
        let (letter, save, enter) = (shortcuts.clone(), shortcuts.clone(), shortcuts.clone());
        Bindings::new("app")
            .on("K", move |_, _, _| letter.push("letter"))
            .on("Mod+S", move |_, _, _| save.push("save"))
            .child(
                div()
                    .on_key_down(move |event, _, _| {
                        if event.keystroke.key == "enter" {
                            enter.push("enter");
                        }
                    })
                    .child(note("")),
            )
    });
    cx.keys("tab k");
    assert_eq!(text(cx), "k");
    assert!(log.take().is_empty());
    cx.simulate_keystrokes("secondary-s");
    cx.keys("enter");
    assert_eq!(log.take(), ["save", "enter"]);
    assert_eq!(text(cx), "k");
}

#[gpui::test]
fn disabled_it_is_locked(cx: &mut TestAppContext) {
    let disabled = Rc::new(Cell::new(false));
    let prop = disabled.clone();
    let commits = Log::new();
    let log = commits.clone();
    let cx = mount(cx, move |_, _| {
        note("one")
            .disabled(prop.get())
            .on_commit(log.listener())
            .om(TextInputOm::new().label(true))
    });
    // The label above the field leads to it. Then the field starts 21 pixels down.
    cx.click(5.0, 6.0);
    assert_eq!(cx.focused().as_deref(), Some("NOTE"));
    cx.simulate_input("x");
    assert_eq!(text(cx), "onex");
    disabled.set(true);
    cx.update(|window, _| window.refresh());
    cx.simulate_input("y");
    cx.click(before(1), 21.0 + LINE);
    cx.simulate_input("y");
    assert_eq!(text(cx), "onex");
    assert!(commits.take().is_empty());
}

#[gpui::test]
fn enter_submits_whether_or_not_the_text_changed(cx: &mut TestAppContext) {
    let sent = Log::new();
    let submit = sent.clone();
    let cx = mount(cx, move |_, _| {
        TextInput::new("message", "MESSAGE", "HI").on_submit(submit.listener())
    });
    cx.keys("tab enter enter");
    cx.simulate_input("!");
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    assert_eq!(sent.take(), ["HI", "HI"]);
}
