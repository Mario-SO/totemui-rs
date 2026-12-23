use gpui::TestAppContext;
use totemui::{Counter, CounterOm, Label, Part, prelude::*};

use crate::support::{Hands, mount};

#[gpui::test]
fn says_the_count_and_the_total(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Counter::new(7, 16)
            .format(|value| format!("{value:02}"))
            .id("steps")
    });
    assert_eq!(cx.aria("07 / 16")["role"], "Label");
}

#[gpui::test]
fn what_remains_may_be_nothing_or_less(cx: &mut TestAppContext) {
    let left = |current: i32| {
        Counter::new(current, 1000).om(CounterOm::new().remaining(Part::custom(
            |reading: &totemui::CounterReading, _, _| {
                Label::new(format!("{} LEFT", reading.remaining)).id("left")
            },
        )))
    };
    let window = mount(cx, move |_, _| left(1000));
    assert_eq!(window.aria("0 LEFT")["role"], "Label");
    let window = mount(cx, move |_, _| left(1010));
    assert_eq!(window.aria("-10 LEFT")["role"], "Label");
}
