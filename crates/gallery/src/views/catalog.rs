//! Every specimen on one page.

use std::collections::HashMap;

use gpui::{
    AnyView, App, Context, Entity, InteractiveElement, IntoElement, ParentElement, Pixels, Render,
    Role, ScrollAnchor, ScrollHandle, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use totemui::{Button, Label, Theme, Tone};

use super::parts;
use crate::registry::{ENTRIES, Entry, Span, Stream};
use crate::shared::Shared;

/// The narrowest a column gets.
const COLUMN: f32 = 220.0;

struct Slot {
    view: AnyView,
    anchor: ScrollAnchor,
}

pub struct Catalog {
    shared: Entity<Shared>,
    slots: HashMap<&'static str, Slot>,
    scroll: ScrollHandle,
    columns: u16,
}

impl Catalog {
    pub fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let scroll = ScrollHandle::new();
        let slots = ENTRIES
            .iter()
            .map(|entry| {
                let slot = Slot {
                    view: (entry.build)(shared.clone(), cx),
                    anchor: ScrollAnchor::for_handle(scroll.clone()),
                };
                (entry.id, slot)
            })
            .collect();
        Self {
            shared,
            slots,
            scroll,
            columns: 1,
        }
    }

    /// Lay out as many columns as `width` holds.
    pub fn fit(&mut self, width: Pixels) {
        self.columns = ((width / px(COLUMN)) as u16).max(1);
    }

    /// Scroll to a specimen.
    pub fn reveal(&mut self, id: &str, window: &mut Window, cx: &mut App) {
        if let Some(slot) = self.slots.get(id) {
            slot.anchor.scroll_to(window, cx);
            window.refresh();
        }
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        for entry in ENTRIES {
            self.rebuild(entry, cx);
        }
    }

    fn rebuild(&mut self, entry: &Entry, cx: &mut Context<Self>) {
        if let Some(slot) = self.slots.get_mut(entry.id) {
            slot.view = (entry.build)(self.shared.clone(), cx);
            cx.notify();
        }
    }

    fn reset_one(&mut self, entry: &Entry, cx: &mut Context<Self>) {
        self.shared
            .update(cx, |shared, cx| shared.reset(Some(entry.id), cx));
        self.rebuild(entry, cx);
    }

    fn grid(&self, stream: Stream, cx: &mut Context<Self>) -> impl IntoElement {
        let line = Theme::of(cx).line;
        let blocks = Entry::of(stream).filter_map(|entry| {
            let slot = self.slots.get(entry.id)?;
            let reset = cx.listener(move |catalog, _, _, cx| catalog.reset_one(entry, cx));
            let block = block(entry, slot.view.clone())
                .child(
                    div().absolute().top(px(6.0)).right(px(8.0)).child(
                        Button::new("reset", "RESET")
                            .aria_label(format!("Reset {}", entry.name))
                            .on_click(reset),
                    ),
                )
                .border_r(px(1.0))
                .border_b(px(1.0))
                .border_color(line)
                .map(|block| match entry.span {
                    Span::One => block,
                    Span::Two => block.col_span(self.columns.min(2)),
                    Span::Full => block.col_span_full(),
                });
            Some(
                block
                    .id(entry.id)
                    .role(Role::Region)
                    .aria_label(entry.name)
                    .anchor_scroll(Some(slot.anchor.clone())),
            )
        });
        div()
            .grid()
            .grid_cols(self.columns)
            .mb(px(8.0))
            .border_t(px(1.0))
            .border_l(px(1.0))
            .border_color(line)
            .children(blocks)
    }
}

/// An entry's name over its specimen.
pub fn block(entry: &Entry, specimen: AnyView) -> gpui::Div {
    div()
        .relative()
        .min_w_0()
        .px(px(8.0))
        .pt(px(6.0))
        .pb(px(8.0))
        .child(
            div()
                .flex()
                .gap(px(4.0))
                .h(px(31.0))
                .child(Label::new(entry.name.to_uppercase()).tracking(1.0))
                .child(Label::new(entry.code()).tone(Tone::Muted).tracking(1.0)),
        )
        .child(specimen)
}

impl Render for Catalog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = |text: &'static str, tone| {
            div()
                .mt(px(6.0))
                .mb(px(4.0))
                .child(parts::title(text, tone))
        };
        div()
            .id("catalog")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(title("SIGNALS", Tone::Blue))
            .child(self.grid(Stream::Signals, cx))
            .child(title("READOUTS", Tone::Green))
            .child(self.grid(Stream::Readouts, cx))
            .child(title("HELPERS", Tone::Pink))
            .child(self.grid(Stream::Helpers, cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext};

    use crate::app::Route;
    use crate::views::bench::{Page, launch};

    fn level(cx: &mut VisualTestContext) -> f64 {
        cx.aria("Gain level")["numeric_value"].as_f64().unwrap()
    }

    #[gpui::test]
    fn arrows_walk_the_index_and_stop_at_its_ends(cx: &mut TestAppContext) {
        let cx = launch(Route::Catalog("btn"), 2400.0, cx);
        cx.using("Button", "down");
        assert_eq!(cx.focused().as_deref(), Some("Switch"));
        cx.keys("left up");
        assert_eq!(cx.focused().as_deref(), Some("Button"));
        cx.keys("end right");
        assert_eq!(cx.focused().as_deref(), Some("Templates"));
        cx.keys("home");
        assert_eq!(cx.focused().as_deref(), Some("Button"));
    }

    #[gpui::test]
    fn one_reset_puts_back_what_the_specimens_share(cx: &mut TestAppContext) {
        let cx = launch(Route::Catalog("btn"), 2400.0, cx);
        cx.using("GAIN", "end");
        assert_eq!(level(cx), 100.0);
        cx.using("Reset Meter", "space");
        assert_eq!(level(cx), 70.0);
        cx.using("GAIN", "home");
        cx.using("Reset catalog", "space");
        assert_eq!(level(cx), 70.0);
    }

    #[gpui::test]
    fn the_helpers_lead_to_the_parallax_trial(cx: &mut TestAppContext) {
        let cx = launch(Route::Catalog("btn"), 2400.0, cx);
        cx.using("Open parallax trial", "enter");
        assert!(cx.has("Parallax trial"));
        // The page starts over, and the clock with it.
        cx.using("INTERACTIVE MONITOR", "space");
        cx.using("Reset catalog", "space");
        assert_eq!(cx.aria("INTERACTIVE MONITOR")["toggled"], "True");
    }
}
