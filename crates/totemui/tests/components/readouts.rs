//! What readouts say. How they look is checked by eye, in the gallery.

use gpui::{InteractiveElement, ParentElement, Styled, TestAppContext, div, px};
use totemui::{Delta, Label, Meter, Sparkline, StateLamp, Value, prelude::*};

use crate::support::{Hands, mount};

#[gpui::test]
fn a_meter_is_a_gauge(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Meter::new(-6)
            .range(-60, 0)
            .id("output")
            .aria_label("OUTPUT")
    });
    let aria = cx.aria("OUTPUT");
    assert_eq!(aria["role"], "Meter");
    assert_eq!(aria["numeric_value"], -6.0);
    assert_eq!(aria["min_numeric_value"], -60.0);
    assert_eq!(aria["max_numeric_value"], 0.0);
}

#[gpui::test]
fn regions_are_drawn_from_the_live_reading(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Meter::new(25)
            .trailing(|reading, _, _| Label::new(format!("{}", reading.fraction)).id("fraction"))
    });
    assert_eq!(cx.aria("0.25")["role"], "Label");
}

/// Each readout has to survive a render on its own, with nothing but what it cannot do without.
#[gpui::test]
fn readouts_need_nothing_else(cx: &mut TestAppContext) {
    mount(cx, |_, _| Label::new("GAIN"));
    mount(cx, |_, _| Value::new(0.5));
    mount(cx, |_, _| Delta::new(50, 70));
    mount(cx, |_, _| StateLamp::new(true));
    mount(cx, |_, _| Sparkline::new(Vec::<f64>::new()));
}

#[gpui::test]
fn a_wrapping_label_breaks_into_lines(cx: &mut TestAppContext) {
    let height = |cx: &mut TestAppContext, wrap| {
        let cx = mount(cx, move |_, _| {
            div()
                .debug_selector(|| "label".into())
                .w(px(60.0))
                .child(Label::new("ONE TWO THREE").wrap(wrap))
        });
        cx.debug_bounds("label").unwrap().size.height
    };
    assert_eq!(height(cx, false), px(13.0));
    assert_eq!(height(cx, true), px(32.0));
}

#[gpui::test]
fn a_value_grows_by_whole_pixels(cx: &mut TestAppContext) {
    let size = |cx: &mut TestAppContext, scale| {
        let cx = mount(cx, move |_, _| {
            div()
                .debug_selector(|| "value".into())
                .child(Value::new("T-00:20").scale(scale))
        });
        cx.debug_bounds("value").unwrap().size
    };
    let (one, three) = (size(cx, 1), size(cx, 3));
    assert_eq!(three.height, one.height * 3.0);
    assert!((three.width - one.width * 3.0).abs() < px(1.0));
}
