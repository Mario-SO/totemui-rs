use std::cell::Cell;
use std::rc::Rc;

use gpui::{Role, TestAppContext, VisualTestContext, div, prelude::*, px};
use totemui::{Label, Log, LogEntry, LogLevel, LogOm, prelude::*};

use crate::support::{Hands, mount};

/// A log of 3 lines out of as many as the cell says, and a node that says which line is on top.
fn lines(cx: &mut TestAppContext, count: usize) -> (&mut VisualTestContext, Rc<Cell<usize>>) {
    let total = Rc::new(Cell::new(count));
    let count = total.clone();
    let cx = mount(cx, move |_, _| {
        let entries: Vec<_> = (0..count.get())
            .map(|line| LogEntry::new(line, format!("LINE {line}")))
            .collect();
        div()
            .debug_selector(|| "log".into())
            .child(Log::new("log", "Lines", entries).lines(3).om(LogOm::none()))
    });
    (cx, total)
}

fn grow(cx: &mut VisualTestContext, count: &Cell<usize>, to: usize) {
    count.set(to);
    cx.update(|window, _| window.refresh());
}

/// How far the line is from the top of the log.
fn top(cx: &mut VisualTestContext, line: &'static str) -> f32 {
    cx.run_until_parked();
    cx.debug_bounds(line).unwrap().top().into()
}

#[gpui::test]
fn follows_the_newest_line_until_the_reader_scrolls_up(cx: &mut TestAppContext) {
    let (cx, count) = lines(cx, 10);
    assert_eq!(top(cx, "log line 9"), 30.0);
    grow(cx, &count, 11);
    assert_eq!(top(cx, "log line 10"), 30.0);

    cx.scroll(10.0, 10.0, 2.0);
    let before = top(cx, "log line 10");
    assert!(before > 30.0);
    grow(cx, &count, 12);
    assert_eq!(top(cx, "log line 10"), before);

    cx.scroll(10.0, 10.0, -20.0);
    assert_eq!(top(cx, "log line 11"), 30.0);
    grow(cx, &count, 13);
    assert_eq!(top(cx, "log line 12"), 30.0);
}

#[gpui::test]
fn a_short_log_starts_at_the_top(cx: &mut TestAppContext) {
    let (cx, _) = lines(cx, 2);
    assert_eq!(top(cx, "log line 0"), 0.0);
    assert_eq!(cx.debug_bounds("log").unwrap().size.height, px(45.0));
}

#[gpui::test]
fn scrolls_from_the_keyboard(cx: &mut TestAppContext) {
    let (cx, _) = lines(cx, 10);
    cx.keys("tab");
    assert_eq!(cx.focused().as_deref(), Some("Lines"));
    let mut check = |keys, expected| {
        cx.keys(keys);
        assert_eq!(top(cx, "log line 0"), expected, "after {keys}");
    };
    check("home", 0.0);
    check("up", 0.0);
    check("down", -40.0);
    check("pagedown", -79.0);
    check("space", -105.0);
    check("pageup", -66.0);
    check("shift-space", -27.0);
    check("ctrl-end", -27.0);
    check("end", -105.0);
}

#[gpui::test]
fn reads_each_line_with_its_parts(cx: &mut TestAppContext) {
    let entries = [
        LogEntry::new("a", "LINK UP")
            .time(4)
            .source("RX")
            .level(LogLevel::Good),
        LogEntry::new("b", "DONE").time("NOW"),
    ];
    let cx = mount(cx, move |_, _| {
        Log::new("log", "Decoder", entries.clone())
            .om(LogOm::new().level(false))
            .below(|reading, _, _| {
                let latest = reading.latest.as_ref().map(|entry| entry.text.clone());
                Label::new(latest.unwrap_or_default()).id("latest")
            })
    });
    assert_eq!(cx.aria("Decoder")["role"], format!("{:?}", Role::Log));
    assert!(cx.has("00:04 RX LINK UP"));
    assert!(cx.has("NOW DONE"));
    assert!(cx.has("DONE"));
}
