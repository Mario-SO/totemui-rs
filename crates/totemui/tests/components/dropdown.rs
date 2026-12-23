use gpui::{ParentElement, TestAppContext, VisualTestContext, div};
use totemui::{Bindings, Button, Dropdown, DropdownOption};

use crate::support::{Hands, Log, mount};

fn rate(value: &'static str) -> Dropdown {
    let option = |rate| DropdownOption::new(rate, rate);
    let options = [
        option("44.1 KHZ"),
        option("48 KHZ"),
        option("88.2 KHZ").disabled(true),
        option("96 KHZ"),
    ];
    Dropdown::new("rate", "RATE", value, options)
}

fn value(cx: &mut VisualTestContext) -> String {
    let field = cx.aria_role("ComboBox");
    field["value"].as_str().unwrap_or_default().to_string()
}

fn is_open(cx: &mut VisualTestContext) -> bool {
    let open = cx.aria_role("ComboBox")["expanded"] == true;
    assert_eq!(open, cx.has("96 KHZ"));
    open
}

/// The middle of an option in the open list. It starts 2 below the field, and has a border and
/// a padding of 1.
fn option(index: usize) -> f32 {
    27.0 + 2.0 + 2.0 + 22.0 * index as f32 + 11.0
}

#[gpui::test]
fn keys_open_the_list_and_pick(cx: &mut TestAppContext) {
    let shortcuts = Log::new();
    let log = shortcuts.clone();
    let cx = mount(cx, move |_, _| {
        let (nine, escape) = (log.clone(), log.clone());
        Bindings::new("app")
            .on("9", move |_, _, _| nine.push("9"))
            .on("Escape", move |_, _, _| escape.push("escape"))
            .child(rate("48 KHZ"))
            .child(Button::new("next", "NEXT"))
    });
    cx.keys("tab down");
    assert!(is_open(cx));
    assert_eq!(cx.focused().as_deref(), Some("48 KHZ"));
    // Past the disabled option, and no further than the last.
    cx.keys("down down");
    assert_eq!(cx.focused().as_deref(), Some("96 KHZ"));
    cx.keys("home up 9 enter");
    assert!(!is_open(cx));
    assert_eq!(value(cx), "96 KHZ");
    assert_eq!(cx.focused().as_deref(), Some("RATE"));
    cx.keys("space home escape");
    assert!(!is_open(cx));
    assert_eq!(value(cx), "96 KHZ");
    // Closed, a letter picks at once.
    cx.keys("4");
    assert_eq!(value(cx), "44.1 KHZ");
    cx.keys("enter tab");
    assert!(!is_open(cx));
    assert_eq!(cx.focused().as_deref(), Some("NEXT"));
    assert!(shortcuts.take().is_empty(), "it keeps the keys it uses");
}

#[gpui::test]
fn the_pointer_opens_the_list_and_picks(cx: &mut TestAppContext) {
    let changes = Log::new();
    let log = changes.clone();
    let cx = mount(cx, move |_, _| {
        let log = log.clone();
        rate("48 KHZ").on_change(log.listener())
    });
    cx.click(20.0, 13.0);
    assert!(is_open(cx));
    cx.click(20.0, 13.0);
    assert!(!is_open(cx), "the field closes it again");
    cx.click(20.0, 13.0);
    cx.click(400.0, 300.0);
    assert!(!is_open(cx), "and so does anywhere else");
    cx.click(20.0, 13.0);
    cx.click(20.0, option(2));
    assert!(is_open(cx), "a disabled option does nothing");
    cx.click(20.0, option(3));
    assert!(!is_open(cx));
    // One press can open the list, reach an option and pick it.
    cx.press(20.0, 13.0);
    cx.drag(20.0, option(0));
    cx.release(20.0, option(0));
    assert_eq!(changes.take(), ["96 KHZ", "44.1 KHZ"]);
    assert_eq!(value(cx), "48 KHZ", "the caller keeps the value");
}

#[gpui::test]
fn a_value_that_fits_no_option_shows_nothing(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| div().child(rate("32 KHZ")));
    assert_eq!(value(cx), "");
    cx.keys("tab enter");
    assert_eq!(cx.focused().as_deref(), Some("44.1 KHZ"));
}

#[gpui::test]
fn disabled_it_ignores_everything(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| rate("48 KHZ").disabled(true));
    cx.keys("tab enter 9");
    cx.click(20.0, 13.0);
    assert!(!is_open(cx));
    assert_eq!(value(cx), "48 KHZ");
    assert_eq!(cx.focused(), None);
}
