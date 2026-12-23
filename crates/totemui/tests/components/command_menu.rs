use gpui::{ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px};
use totemui::{Command, CommandMenu, CommandMenuReading, prelude::*};

use crate::support::{Hands, Log, at, mount};

fn commands() -> [Command; 4] {
    [
        Command::new("open", "OPEN FILE").group("FILE"),
        Command::new("reopen", "REOPEN")
            .group("FILE")
            .disabled(true),
        Command::new("run", "RUN TESTS")
            .keywords("check")
            .group("RUN"),
        Command::new("pen", "PEN TOOL").group("FILE"),
    ]
}

/// The menu, and a log of what it shows and one of what it ran.
fn menu(
    cx: &mut TestAppContext,
    adjust: impl Fn(CommandMenu) -> CommandMenu + 'static,
) -> (
    &mut VisualTestContext,
    Log<CommandMenuReading>,
    Log<gpui::SharedString>,
) {
    let (readings, ran) = (Log::new(), Log::new());
    let (reading, run) = (readings.clone(), ran.clone());
    let cx = mount(cx, move |_, _| {
        let reading = reading.clone();
        let menu = CommandMenu::new("run", "Run", commands())
            .on_select(run.listener())
            .trailing(move |now: &CommandMenuReading, _, _| {
                reading.push(now.clone());
                gpui::div()
            });
        adjust(menu)
    });
    (cx, readings, ran)
}

fn last(readings: &Log<CommandMenuReading>) -> (Vec<String>, Option<String>) {
    let reading = readings.take().pop().expect("the menu should have changed");
    let labels = reading
        .matches
        .iter()
        .map(|command| command.label.to_string());
    (
        labels.collect(),
        reading.active.map(|active| active.label.to_string()),
    )
}

#[gpui::test]
fn ranks_whole_words_over_scattered_letters(cx: &mut TestAppContext) {
    let (cx, readings, ran) = menu(cx, |menu| menu.auto_focus(true));
    assert_eq!(cx.focused().as_deref(), Some("Run"));
    let grouped = ["OPEN FILE", "REOPEN", "PEN TOOL", "RUN TESTS"].map(String::from);
    assert_eq!(
        last(&readings),
        (grouped.to_vec(), Some("OPEN FILE".into()))
    );

    cx.simulate_input("pen");
    let ranked = ["PEN TOOL", "OPEN FILE", "REOPEN"].map(String::from);
    assert_eq!(last(&readings), (ranked.to_vec(), Some("PEN TOOL".into())));
    // Past the disabled row and around.
    cx.keys("down");
    assert_eq!(last(&readings).1.as_deref(), Some("OPEN FILE"));
    cx.keys("down");
    assert_eq!(last(&readings).1.as_deref(), Some("PEN TOOL"));
    cx.keys("up");
    assert_eq!(cx.aria("OPEN FILE")["selected"], true);

    cx.keys("backspace backspace backspace");
    cx.simulate_input("check");
    cx.keys("enter");
    assert_eq!(ran.take(), ["run"]);
    let run = cx.aria_role("ComboBox");
    assert_eq!(run["label"], "Run");
    assert_eq!(run["value"], "");
}

#[gpui::test]
fn says_when_nothing_matches(cx: &mut TestAppContext) {
    let (cx, readings, ran) = menu(cx, |menu| menu.auto_focus(true).empty("NOTHING"));
    cx.simulate_input("zzz");
    assert_eq!(last(&readings), (vec![], None));
    assert_eq!(cx.aria("NOTHING")["role"], "Status");
    assert_eq!(cx.aria_role("ComboBox")["expanded"], false);
    cx.keys("down enter");
    assert!(ran.take().is_empty());
    assert_eq!(cx.aria_role("ComboBox")["value"], "zzz");
}

/// The middle of a row under the first heading.
fn row(index: usize) -> f32 {
    1.0 + 27.0 + 21.0 + 22.0 * index as f32 + 11.0
}

#[gpui::test]
fn the_pointer_chooses_and_runs(cx: &mut TestAppContext) {
    let (cx, readings, ran) = menu(cx, |menu| menu);
    cx.keys("tab");
    cx.drag(40.0, row(2));
    assert_eq!(last(&readings).1.as_deref(), Some("PEN TOOL"));
    // A disabled row takes neither.
    cx.click(40.0, row(1));
    assert!(ran.take().is_empty());
    assert_eq!(cx.aria("PEN TOOL")["selected"], true);
    cx.click(40.0, row(2));
    assert_eq!(ran.take(), ["pen"]);
    assert_eq!(cx.focused().as_deref(), Some("Run"), "typing goes on");
}

#[gpui::test]
fn the_choice_scrolls_into_view(cx: &mut TestAppContext) {
    let (cx, readings, ran) = menu(cx, |menu| menu.rows(2).auto_focus(true));
    // Two rows of the list are in view: the heading, and a part of the third row at the end.
    cx.keys("down");
    assert_eq!(last(&readings).1.as_deref(), Some("PEN TOOL"));
    cx.click(40.0, 1.0 + 27.0 + 43.0);
    assert_eq!(ran.take(), ["pen"]);
    // Back at the top. The wheel moves the list, and the choice stays where it is.
    cx.simulate_event(ScrollEvent {
        position: at(40.0, 50.0),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-22.0))),
        ..Default::default()
    });
    cx.wait(10);
    assert_eq!(cx.aria("OPEN FILE")["selected"], true);
    cx.click(40.0, row(2) - 22.0);
    assert!(ran.take().is_empty(), "that is below the menu");
}

#[gpui::test]
fn disabled_it_ignores_everything(cx: &mut TestAppContext) {
    let (cx, _, ran) = menu(cx, |menu| menu.disabled(true));
    cx.keys("tab enter");
    cx.click(40.0, row(0));
    assert!(ran.take().is_empty());
    assert_eq!(cx.focused(), None);
}
