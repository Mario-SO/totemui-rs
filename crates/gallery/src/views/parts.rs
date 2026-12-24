//! What the pages of compositions are laid out with.

use std::rc::Rc;

use gpui::{
    App, Div, ElementId, InteractiveElement, ParentElement, Role, Stateful,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use totemui::{Label, LabelOm, Switch, Tone, prelude::*};

/// A part of a page, by the name assistive technology calls it.
pub fn section(name: &'static str) -> Stateful<Div> {
    div().id(name).role(Role::Region).aria_label(name)
}

/// The line above a section: its title, and what sets it up at the far end.
pub fn heading() -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .min_h(px(28.0))
        .mb(px(8.0))
}

/// The title of a section. It pushes the rest of its heading to the far end.
pub fn title(text: &'static str, tone: Tone) -> Stateful<Div> {
    let words = text.to_uppercase();
    div()
        .id((ElementId::from("title"), text))
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(words.clone())
        .mr_auto()
        .child(Label::new(words).tone(tone).om(LabelOm::new().rule(true)))
}

/// A switch with its name in front of it. A click on the name switches too.
pub fn toggle(
    label: &'static str,
    checked: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> Switch {
    let on_change = Rc::new(on_change);
    let change = on_change.clone();
    Switch::new(label, label, checked)
        .on_change(move |checked, window, cx| change(checked, window, cx))
        .leading(move |reading, _, _| {
            let next = !reading.checked;
            div()
                .id("name")
                .cursor_pointer()
                .on_click(move |_, window, cx| on_change(&next, window, cx))
                .child(Label::new(label).tone(Tone::Muted))
        })
}
