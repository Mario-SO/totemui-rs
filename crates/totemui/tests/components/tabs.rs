use gpui::{InteractiveElement, IntoElement, ParentElement, Styled, TestAppContext, div, px};
use totemui::{TabItem, Tabs};

use crate::support::{Hands, Log, mount};

fn tabs(value: &'static str) -> Tabs {
    Tabs::new(
        "views",
        "Views",
        value,
        [
            TabItem::new("a", "A"),
            TabItem::new("b", "B").disabled(true),
            TabItem::new("c", "C").count(2),
        ],
    )
}

#[gpui::test]
fn arrows_skip_a_disabled_tab_and_wrap(cx: &mut TestAppContext) {
    let changes = Log::new();
    let log = changes.clone();
    let cx = mount(cx, move |_, _| {
        // The list keeps its own value, unless a handler takes it over.
        let log = log.clone();
        totemui::Bindings::new("app")
            .on("ArrowRight", move |_, _, _| log.push("shortcut"))
            .child(tabs("a").child(div().child("PANEL")))
    });
    assert_eq!(cx.aria("Views")["role"], "TabList");
    assert_eq!(cx.aria_role("TabPanel")["label"], "A");
    cx.keys("tab right");
    assert_eq!(cx.focused().as_deref(), Some("C"));
    assert_eq!(cx.aria_role("TabPanel")["label"], "C");
    cx.keys("right");
    assert_eq!(cx.aria("A")["selected"], true);
    cx.keys("left");
    assert_eq!(cx.aria("C")["selected"], true);
    cx.keys("home");
    assert_eq!(cx.aria("A")["selected"], true);
    // One stop for all tabs, and then the panel.
    cx.keys("end tab");
    let tree = cx.aria_role("TabPanel");
    assert_eq!(cx.focused().as_deref(), tree["label"].as_str());
    assert!(changes.take().is_empty(), "the keys belong to the tabs");
}

#[gpui::test]
fn the_pointer_opens_a_tab(cx: &mut TestAppContext) {
    let changes = Log::new();
    let log = changes.clone();
    let cx = mount(cx, move |_, _| {
        tabs("nowhere").on_change(log.listener()).into_any_element()
    });
    // Each tab has a border of 1 and a padding of 8 beside its 7.6 pixel letter.
    cx.click(12.0, 10.0);
    cx.click(12.0 + 27.6, 10.0);
    cx.click(12.0 + 2.0 * 27.6, 10.0);
    assert_eq!(changes.take(), ["a", "c"]);
    // The caller did not follow, so the first tab still takes the stop.
    cx.update(|window, cx| window.blur(cx));
    cx.keys("tab");
    assert_eq!(cx.focused().as_deref(), Some("A"));
    cx.keys("space");
    assert_eq!(changes.take(), ["a"]);
}

#[gpui::test]
fn without_a_child_there_is_no_panel(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| tabs("a").disabled(true));
    cx.keys("tab right");
    cx.click(12.0 + 2.0 * 27.6, 10.0);
    assert_eq!(cx.focused(), None);
    assert_eq!(cx.aria("A")["selected"], true);
}

#[gpui::test]
fn the_line_under_the_tabs_is_as_wide_as_the_view(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let view = div()
            .debug_selector(|| "view".into())
            .child(div().h(px(9.0)));
        let wide = div().w(px(300.0));
        Tabs::new("tabs", "Tabs", "a", [TabItem::new("a", "A")])
            .child(view)
            .child(wide)
    });
    let view = cx.debug_bounds("view").unwrap();
    assert_eq!(view.size.width, px(300.0));
}
