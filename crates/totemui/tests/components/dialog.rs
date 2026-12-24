use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, Hsla, Pixels, TestAppContext, VisualTestContext, div, prelude::*, px};
use totemui::{Button, Dialog, Label, TextInput, Theme, ThemeScope, prelude::*};

use crate::support::{Hands, Log, mount};

/// A button that opens a dialog with a field and a button in it, and a button after that.
fn ask(cx: &mut TestAppContext) -> (&mut VisualTestContext, Log<bool>) {
    let open = Rc::new(Cell::new(false));
    let log = Log::new();
    let cx = mount(cx, {
        let log = log.clone();
        move |_, _| {
            let set = |value: bool| {
                let open = open.clone();
                move |window: &mut gpui::Window| {
                    open.set(value);
                    window.refresh();
                }
            };
            let (show, hide, change, log) = (set(true), set(false), set(false), log.clone());
            div()
                .child(Button::new("ask", "ASK").on_click(move |_, window, _| show(window)))
                .child(
                    Dialog::new("erase", "ERASE", open.get())
                        .message("Really?")
                        .on_change(move |open, window, _| {
                            log.push(*open);
                            change(window);
                        })
                        .child(TextInput::new("why", "WHY", ""))
                        .action(Button::new("yes", "YES").on_click(move |_, window, _| {
                            hide(window);
                        }))
                        .below(|reading, _, _| {
                            Label::new(format!("{:?}", reading.tone)).id("tone")
                        }),
                )
                .child(Button::new("behind", "BEHIND"))
        }
    });
    (cx, log)
}

/// The colors that boxes are filled with.
fn fills(cx: &mut VisualTestContext) -> Vec<Hsla> {
    cx.run_until_parked();
    let quads = cx.update(|window, _| window.painted_quads());
    quads
        .iter()
        .filter_map(|quad| quad.background.as_solid())
        .collect()
}

#[gpui::test]
fn a_field_in_it_keeps_the_theme_around_it(cx: &mut TestAppContext) {
    let theme = Theme {
        blue: gpui::red(),
        ..Theme::default()
    };
    let scoped = theme.clone();
    let cx = mount(cx, move |_, _| {
        let field = TextInput::new("why", "WHY", "BECAUSE").auto_focus(true);
        ThemeScope::new(scoped.clone()).child(Dialog::new("ask", "ASK", true).child(field))
    });
    cx.keys(if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    });
    let fills = fills(cx);
    assert!(fills.contains(&theme.blue));
    assert!(!fills.contains(&Theme::default().blue));
}

#[gpui::test]
fn closes_three_ways_and_gives_focus_back(cx: &mut TestAppContext) {
    let (cx, log) = ask(cx);
    assert!(!cx.has("ERASE"));
    let closes: [fn(&mut VisualTestContext); 3] = [
        |cx| cx.keys("escape"),
        |cx| cx.click(5.0, 5.0),
        |cx| cx.keys("shift-tab enter"),
    ];
    for (index, close) in closes.into_iter().enumerate() {
        cx.click(20.0, 14.0);
        assert_eq!(cx.aria("ERASE")["role"], "Dialog");
        assert_eq!(cx.focused().as_deref(), Some("Close"));
        assert!(cx.has("Neutral"));
        cx.keys("tab");
        assert_eq!(cx.focused().as_deref(), Some("WHY"));
        close(cx);
        assert!(!cx.has("ERASE"), "way {index}");
        assert_eq!(log.take(), [false]);
        assert_eq!(cx.focused().as_deref(), Some("ASK"));
    }

    cx.click(20.0, 14.0);
    cx.keys("shift-tab enter");
    assert!(!cx.has("ERASE"));
    assert!(log.take().is_empty());
    assert_eq!(cx.focused().as_deref(), Some("ASK"));
}

#[gpui::test]
fn keeps_the_keyboard_and_the_pointer_to_itself(cx: &mut TestAppContext) {
    let (cx, log) = ask(cx);
    cx.click(20.0, 14.0);
    for name in ["WHY", "YES", "Close", "WHY"] {
        cx.keys("tab");
        assert_eq!(cx.focused().as_deref(), Some(name));
    }
    for name in ["Close", "YES"] {
        cx.keys("shift-tab");
        assert_eq!(cx.focused().as_deref(), Some(name));
    }

    // A press that ends or starts on the dialog is not a click outside.
    let viewport = cx.update(|window, _| window.viewport_size());
    let (x, y) = (
        f32::from(viewport.width) / 2.0,
        f32::from(viewport.height) / 2.0,
    );
    cx.press(5.0, 5.0);
    cx.release(x, y);
    cx.press(x, y);
    cx.release(5.0, 5.0);
    assert!(log.take().is_empty());
    assert!(cx.has("ERASE"));
    // The press on the button behind it closed the dialog, and did not reach the button.
    cx.click(20.0, 14.0);
    assert_eq!(log.take(), [false]);
    assert!(!cx.has("ERASE"));
}

#[gpui::test]
fn a_child_may_ask_for_focus(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Dialog::new("name", "NAME", true)
            .child(TextInput::new("field", "FIELD", "").auto_focus(true))
    });
    assert_eq!(cx.focused().as_deref(), Some("FIELD"));
    // Nobody listens, so the dialog closes itself.
    cx.keys("escape");
    assert!(!cx.has("NAME"));
}

#[gpui::test]
fn fits_the_window(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let tall = div()
            .debug_selector(|| "tall".into())
            .w_full()
            .h(px(5000.0));
        Dialog::new("tall", "TALL", true)
            .width(9000.0)
            .child(div().w(px(9000.0)))
            .child(tall)
    });
    let viewport = cx.update(|window, _| window.viewport_size());
    let tall: Bounds<Pixels> = cx.debug_bounds("tall").unwrap();
    // The margin, the border, and the padding.
    assert_eq!(tall.size.width, viewport.width - px(24.0 + 2.0 + 20.0));
    let top = tall.top();
    assert_eq!(top, px(12.0 + 1.0 + 19.0 + 12.0));
    cx.scroll(100.0, 100.0, -3.0);
    cx.run_until_parked();
    assert!(cx.debug_bounds("tall").unwrap().top() < top);
}

#[gpui::test]
fn is_as_wide_as_it_says(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let ruler = div().debug_selector(|| "ruler".into()).w_full().h(px(1.0));
        Dialog::new("short", "SHORT", true).child(ruler)
    });
    // The border and the padding.
    let ruler = cx.debug_bounds("ruler").unwrap();
    assert_eq!(ruler.size.width, px(340.0 - 2.0 - 20.0));
}
