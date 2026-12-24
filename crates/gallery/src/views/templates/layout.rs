//! What the templates share: the boxes a screen is laid out with, and a ticker for simulations.

use gpui::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window, container_query, div, px,
};
use totemui::{Channel, Clock, Panel, PanelOm, Part, Theme};

/// The space between panels.
pub const GAP: f32 = 4.0;

/// The width from which panels stand side by side.
pub const WIDE: f32 = 760.0;

/// What a panel needs around its content, left and right together.
pub const FRAME: f32 = 18.0;

/// A named region that fills its container and scrolls. `draw` gets the width it has, in whole
/// pixels, because plots take their size as a number.
pub fn screen<V: Render, E: IntoElement>(
    label: &'static str,
    cx: &mut Context<V>,
    draw: impl FnOnce(&mut V, f32, &mut Window, &mut Context<V>) -> E + 'static,
) -> impl IntoElement {
    let view = cx.entity();
    div()
        .id(label)
        .role(Role::Region)
        .aria_label(label)
        .size_full()
        .bg(Theme::of(cx).ink)
        .child(container_query(move |size, window, cx| {
            let width = f32::from(size.width).floor();
            let content = view.update(cx, |view, cx| {
                draw(view, width, window, cx).into_any_element()
            });
            div()
                .id("content")
                .size_full()
                .overflow_y_scroll()
                .child(content)
        }))
}

/// A row with one group at its start and one at its end.
pub fn bar() -> Div {
    row().w_full().justify_between()
}

/// Controls side by side, on more lines when there is no room.
pub fn row() -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(16.0))
        .gap_y(px(8.0))
}

/// Parts below each other.
pub fn stack() -> Div {
    div().flex().flex_col().items_start().gap(px(8.0))
}

/// Panels side by side in a `wide` window, and below each other in a narrow one.
pub fn panels(wide: bool) -> Div {
    let panels = div().flex().gap(px(GAP));
    if wide { panels } else { panels.flex_col() }
}

/// A panel `width` pixels wide and as tall as its neighbors. Its content has [`FRAME`] pixels less.
pub fn panel(title: impl Into<SharedString>, width: f32, content: Div) -> Div {
    let om = PanelOm::new().content(Part::with(|content: Div| {
        content.px(px(7.0)).pt(px(6.0)).pb(px(7.0))
    }));
    let content = content.flex().flex_col().items_start().gap(px(10.0));
    div()
        .flex()
        .flex_none()
        .w(px(width))
        .child(Panel::new(title).fill(true).om(om).child(content))
}

/// Call `tick` with the seconds that passed, until the subscription drops. Nothing runs for
/// someone who asked for less motion.
pub fn ticker<V: 'static>(
    clock: &Clock,
    cx: &mut Context<V>,
    tick: impl Fn(&mut V, f64, &mut Context<V>) + 'static,
) -> Option<Subscription> {
    if cx.reduce_motion() {
        return None;
    }
    let view = cx.weak_entity();
    Some(clock.subscribe(Channel::Motion, cx, move |ms, cx| {
        // A view that is gone has dropped the subscription too.
        view.update(cx, |view, cx| tick(view, ms / 1000.0, cx)).ok();
    }))
}
