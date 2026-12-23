use gpui::{TestAppContext, prelude::*, px};
use totemui::{ChatOutput, ChatOutputOm, ChatRun, ChatSize, Face, Label, Supplied, prelude::*};

use crate::support::{Hands, mount};

#[gpui::test]
fn is_read_as_one_text(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        ChatOutput::new([
            ChatRun::new("Cut the gap to "),
            ChatRun::new("5 ms").highlight(Face::Pink),
            ChatRun::new(".\r\n\r\nTwice"),
        ])
        .id("response")
    });
    assert!(cx.has("Cut the gap to 5 ms.\n\nTwice"));
}

#[gpui::test]
fn a_blank_line_is_as_tall_as_the_space_between_parts(cx: &mut TestAppContext) {
    let cases = [
        ("ONE", ChatSize::Compact, 42.0),
        ("ONE\nTWO", ChatSize::Compact, 60.0),
        ("ONE\n\nTWO", ChatSize::Compact, 68.0),
        ("ONE\n\nTWO\n", ChatSize::Reading, 116.0),
    ];
    for (text, size, height) in cases {
        let cx = mount(cx, move |_, _| {
            gpui::div()
                .debug_selector(|| "chat".into())
                .child(ChatOutput::new([ChatRun::new(text)]).size(size))
        });
        let bounds = cx.debug_bounds("chat").unwrap();
        assert_eq!(bounds.size.height, px(height), "{text:?}");
    }
}

#[gpui::test]
fn parts_can_be_drawn_from_the_reading(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let om = ChatOutputOm::new()
            .header(Supplied::custom(
                |reading: &totemui::ChatOutputReading, _, _| {
                    Label::new(format!("{} RUNS", reading.runs.len())).id("runs")
                },
            ))
            .time(12.0)
            .streaming(true);
        ChatOutput::new([ChatRun::new("HI")]).om(om)
    });
    assert!(cx.has("1 RUNS"));
}
