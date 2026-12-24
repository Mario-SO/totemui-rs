//! Three instruments, each a small simulation behind a deck of panels.

use gpui::{
    AppContext, Context, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use totemui::{Bindings, FaceKey, Header, Panel, PanelTitleStyle, Theme, Value};

use crate::shared::Shared;

mod intercept;
pub mod motion;
mod sequencer;
#[cfg(test)]
mod tests;
mod traffic;

use intercept::Intercept;
use sequencer::Sequencer;
use traffic::Traffic;

/// From this width on, the panels of a console lie side by side.
const WIDE: f32 = 1200.0;
const WIDEST: f32 = 1240.0;
const PADDING: f32 = 8.0;

pub struct Consoles {
    intercept: Entity<Intercept>,
    traffic: Entity<Traffic>,
    sequencer: Entity<Sequencer>,
    scrolls: bool,
}

impl Consoles {
    pub fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            scrolls: true,
            ..Self::embedded(&shared, cx)
        }
    }

    /// The consoles on a page that scrolls by itself.
    pub fn embedded(shared: &Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let clock = shared.read(cx).clock.clone();
        Self {
            intercept: cx.new(|cx| Intercept::new(&clock, cx)),
            traffic: cx.new(|cx| Traffic::new(&clock, cx)),
            sequencer: cx.new(|cx| Sequencer::new(&clock, cx)),
            scrolls: false,
        }
    }
}

impl Render for Consoles {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let consoles = div()
            .id("instruments")
            .role(Role::Region)
            .aria_label("Instruments")
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(18.0))
            .w_full()
            .max_w(px(WIDEST))
            .px(px(PADDING))
            .pt(px(12.0))
            .pb(px(56.0))
            .child(self.intercept.clone())
            .child(self.traffic.clone())
            .child(self.sequencer.clone());
        div()
            .id("consoles")
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .when(self.scrolls, |page| page.h_full().overflow_y_scroll())
            .child(consoles)
    }
}

/// Whether there is room for the panels side by side.
fn is_wide(window: &Window) -> bool {
    window.viewport_size().width >= px(WIDE)
}

/// Runs an action by its place among a console's keys.
type Run<V> = fn(&mut V, usize, &mut Context<V>);

/// A console: its name and header above its deck, and shortcuts while focus is inside it.
fn console<V: 'static>(
    [id, number, name]: [&'static str; 3],
    header: Header,
    deck: Div,
    focus: &FocusHandle,
    (keys, run): (&[FaceKey], Run<V>),
    cx: &mut Context<V>,
) -> Bindings {
    let theme = Theme::of(cx);
    // Text at the size of a page, and not of the components.
    let words = |text: &'static str| letters(text).text_size(px(13.0)).line_height(px(16.0));
    let title = div()
        .id("title")
        .role(Role::Heading)
        .aria_label(format!("{number} {name}"))
        .flex()
        .flex_1()
        .gap(px(9.0))
        .child(
            words(number)
                .px(px(2.0))
                .bg(theme.paper)
                .text_color(theme.ink),
        )
        .child(words(name));
    let masthead = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(6.0))
        .gap_y(px(2.0))
        .child(title)
        .child(header);
    let page = div()
        .id(id)
        .role(Role::Region)
        .aria_label(name)
        .track_focus(focus)
        .relative()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .text_color(theme.paper)
        .font_family(theme.font.clone())
        .child(masthead)
        .child(deck);
    let scope = Bindings::new(ElementId::from((ElementId::from(id), "keys"))).w_full();
    let scope = keys.iter().enumerate().fold(scope, |scope, (index, key)| {
        let run = cx.listener(move |view, _, _, cx| {
            run(view, index, cx);
            cx.notify();
        });
        scope.on(&key.key, run)
    });
    scope.child(page)
}

/// Spaced text in the color and the size around it.
pub fn letters(text: &str) -> Div {
    let letters = text.chars().map(|letter| letter.to_string());
    div().flex().gap(px(1.0)).children(letters)
}

/// A panel and the name of its place on the deck.
type Placed = (&'static str, Panel);

/// The names of places from left to right, each with its width. One without takes what is left.
type Places = &'static [(&'static str, Option<f32>)];

/// Lay panels out in rows of places, or below each other in their own order without the room.
fn deck<const N: usize>(wide: bool, places: [Places; 2], panels: [Placed; N]) -> Div {
    let deck = div().flex().flex_col().gap(px(1.0)).w_full();
    if !wide {
        let row = |(_, panel)| div().flex().w_full().child(panel);
        return deck.children(panels.map(row));
    }
    let mut panels = Vec::from(panels);
    let mut take = |name: &str| {
        let index = panels.iter().position(|(place, _)| *place == name);
        panels
            .swap_remove(index.expect("every place has a panel"))
            .1
    };
    let rows = places.map(|places| {
        let cells = places.iter().map(|&(name, width)| {
            div()
                .flex()
                .map(|cell| match width {
                    Some(width) => cell.flex_none().w(px(width)),
                    None => cell.flex_1().min_w_0(),
                })
                .child(take(name))
        });
        let cells: Vec<Div> = cells.collect();
        div().flex().gap(px(1.0)).w_full().children(cells)
    });
    deck.children(rows)
}

/// A panel of a deck, with its contents below each other.
fn panel(title: impl Into<SharedString>) -> DeckPanel {
    DeckPanel {
        title: title.into(),
        contents: column(),
    }
}

struct DeckPanel {
    title: SharedString,
    contents: Div,
}

impl DeckPanel {
    fn child(mut self, child: impl IntoElement) -> Self {
        self.contents = self.contents.child(child);
        self
    }

    fn at(self, place: &'static str) -> Placed {
        let panel = Panel::new(self.title)
            .title_style(PanelTitleStyle::Bar)
            .fill(true)
            .child(self.contents);
        (place, panel)
    }
}

fn column() -> Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(2.0))
        .w_full()
        .min_w_0()
}

/// A row that breaks into lines.
fn row() -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(2.0))
        .max_w_full()
}

/// The room inside a panel of a deck: all of it but the borders and margins.
fn inside(width: f32) -> f32 {
    width - 4.0
}

/// The width of a panel that has the deck to itself.
fn deck_width(window: &Window) -> f32 {
    f32::from(window.viewport_size().width).min(WIDEST) - 2.0 * PADDING
}

/// Text on a chip or a value that keeps its case.
fn text(value: impl Into<SharedString>) -> Value {
    Value::new(value.into())
}

/// Turns a change to a console's simulation into a handler for a control.
pub fn edit<V: 'static, T: Clone + 'static, F: Fn(&mut V, T) + 'static>(
    cx: &Context<V>,
    edit: F,
) -> impl Fn(&T, &mut Window, &mut gpui::App) + 'static + use<V, T, F> {
    let view = cx.weak_entity();
    move |value, _, cx| {
        let edited = view.update(cx, |view, cx| {
            edit(view, value.clone());
            cx.notify();
        });
        // A control outlives its view by no more than a frame.
        edited.ok();
    }
}
