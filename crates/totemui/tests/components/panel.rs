//! The frame of an instrument: `Panel`, `Header`, `Controls`, `Chip`, `Status` and `FaceKeys`.

use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, div, prelude::*, px, size};
use totemui::{
    Chip, Controls, ControlsLayout, Face, FaceKey, FaceKeys, FaceKeysLayout, Header, HeaderOm,
    HeaderReadouts, Label, Panel, PanelOm, PanelTitleStyle, Part, Status, StatusFooter, StatusItem,
    StatusOm, Supplied, prelude::*,
};

use crate::support::{Hands, mount};

fn keys() -> [FaceKey; 2] {
    [
        FaceKey::new("J", "CONFIRM", Face::Blue),
        FaceKey::new("L", "EJECT", Face::Red),
    ]
}

/// Draw something, and measure it.
fn measure<E: IntoElement>(
    cx: &mut TestAppContext,
    mut draw: impl FnMut() -> E + 'static,
) -> Bounds<Pixels> {
    let cx: &mut VisualTestContext = mount(cx, move |_, _| {
        div()
            .flex_none()
            .debug_selector(|| "subject".into())
            .child(draw())
    });
    cx.debug_bounds("subject").unwrap()
}

#[gpui::test]
fn a_chip_pairs_a_name_with_a_value(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| Chip::new("GAIN", 0.72).id("gain"));
    let aria = cx.aria("GAIN");
    assert_eq!(aria["role"], "Label");
    assert_eq!(aria["value"], "0.72");
}

#[gpui::test]
fn a_status_reads_its_items_out(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Status::new([StatusItem::new("GAIN", 0.72), StatusItem::new("GATE", "ON")]).id("status")
    });
    assert_eq!(cx.aria("GAIN 0.72, GATE ON")["role"], "Label");
}

#[gpui::test]
fn a_footer_adds_a_rule_and_two_lines(cx: &mut TestAppContext) {
    let items = || ["GAIN", "BIAS", "GATE"].map(|name| StatusItem::new(name, 1));
    let bare = measure(cx, move || Status::new(items()));
    assert_eq!(bare.size, size(px(144.0), px(49.0)));
    let full = measure(cx, move || {
        Status::new(items()).om(StatusOm::new().footer(StatusFooter::new(122, 49)))
    });
    assert_eq!(full.size, size(px(144.0), px(88.0)));
}

#[gpui::test]
fn a_panel_shows_its_children_until_told_not_to(cx: &mut TestAppContext) {
    let child = || Label::new("CHILD").id("child");
    let shown = |cx: &mut TestAppContext, om: fn() -> PanelOm, name: &'static str| {
        let cx = mount(cx, move |_, _| {
            Panel::new("PAN").om(om()).id("pan").child(child())
        });
        assert_eq!(cx.aria("PAN")["role"], "Group");
        cx.has(name)
    };
    assert!(shown(cx, PanelOm::new, "CHILD"));
    assert!(!shown(cx, PanelOm::none, "CHILD"));
    let custom = || {
        PanelOm::new().content(Part::custom(|reading: &totemui::PanelReading, _, _| {
            Label::new(format!("{} OFF", reading.title)).id("off")
        }))
    };
    assert!(shown(cx, custom, "PAN OFF"));
    assert!(!shown(cx, custom, "CHILD"));
}

#[gpui::test]
fn a_filling_panel_takes_the_room_it_is_given(cx: &mut TestAppContext) {
    for style in [PanelTitleStyle::Tab, PanelTitleStyle::Bar] {
        let cx: &mut VisualTestContext = mount(cx, move |_, _| {
            let content = div()
                .debug_selector(|| "content".into())
                .h(px(10.0))
                .w_full();
            let child = div().size_full().child(content);
            let panel = Panel::new("PAN").title_style(style).fill(true).child(child);
            div().flex().w(px(300.0)).h(px(200.0)).child(panel)
        });
        let content = cx.debug_bounds("content").unwrap();
        assert_eq!(content.origin, gpui::point(px(3.0), px(17.0)));
        assert_eq!(content.size.width, px(294.0));
    }
}

#[gpui::test]
fn chips_are_as_wide_as_they_are_told(cx: &mut TestAppContext) {
    let chip = |cx: &mut TestAppContext, width| {
        measure(cx, move || Chip::new("TGT", "A1").min_width(width))
    };
    assert_eq!(chip(cx, 210.0).size.width, px(210.0));
    assert!(chip(cx, 0.0).size.width < px(60.0));
    let status = measure(cx, || Status::new([("A", 1)]).min_width(210.0));
    assert_eq!(status.size.width, px(210.0));
}

#[gpui::test]
fn face_keys_spell_their_actions_out(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        FaceKeys::new(keys())
            .layout(FaceKeysLayout::Keys)
            .id("keys")
    });
    assert_eq!(cx.aria("J CONFIRM · L EJECT")["role"], "Label");
}

#[gpui::test]
fn only_a_legend_takes_a_title_and_a_width(cx: &mut TestAppContext) {
    let measured = |cx: &mut TestAppContext, layout| {
        measure(cx, move || {
            FaceKeys::new(keys()).title("DECK").layout(layout)
        })
        .size
    };
    let legend = measured(cx, FaceKeysLayout::Legend);
    assert_eq!(legend, size(px(274.0), px(43.0)));
    let caps = measured(cx, FaceKeysLayout::Keys);
    assert_eq!(caps.height, px(22.0));
    assert_eq!(measured(cx, FaceKeysLayout::Inline), caps);
}

#[gpui::test]
fn a_header_draws_its_own_parts(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let om = HeaderOm::new()
            .keys(FaceKeys::new(keys()).id("keys"))
            .status(Supplied::custom(
                |reading: &totemui::HeaderReading, _, _| {
                    Label::new(format!("{} READY", reading.title)).id("status")
                },
            ))
            .readouts(HeaderReadouts::new(15, "MOT AUTO"));
        Header::new("DECK").om(om).id("header")
    });
    assert_eq!(cx.aria("DECK")["role"], "Group");
    assert!(cx.has("J CONFIRM · L EJECT"));
    assert!(cx.has("DECK READY"));
}

#[gpui::test]
fn controls_say_their_settings(cx: &mut TestAppContext) {
    for layout in [ControlsLayout::Panel, ControlsLayout::Inline] {
        let cx = mount(cx, move |_, _| {
            Controls::new("GLACIER", "15 FPS", "PX 4")
                .layout(layout)
                .motion_control(Label::new("PICK").id("pick"))
                .id("controls")
        });
        assert!(cx.has("Palette GLACIER, Motion 15 FPS, Variants PX 4"));
        assert!(cx.has("PICK"));
    }
}
