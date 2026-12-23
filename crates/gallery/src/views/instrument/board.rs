//! The instrument as one board, from `src/demo/instrument/Board.tsx`.
//!
//! The board is 1248 pixels wide in a wide browser window and half that in others. GPUI cannot
//! draw a part of a window at twice its size, so it is always the small one here.

use gpui::{
    App, AppContext, Bounds, Context, Div, Entity, Hsla, InteractiveElement, IntoElement,
    ParentElement, Render, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, TextAlign, TextRun, Window, WindowBounds, WindowOptions, canvas, div, font, point, px,
    size,
};
use totemui::{
    Controls, ControlsLayout, FONT_FAMILY, Live, LiveState, Theme, Treatment, WheelSelector,
    WheelSlot,
};

use super::channel::Channel;
use super::data::{header, keys};
use super::scanner::Scanner;
use super::tracking::Tracking;
use crate::shared::directions;
use crate::views::parts::section;

const WIDTH: f32 = 624.0;
const HEIGHT: f32 = 602.0;

/// A line of text in one of the board's own typefaces.
#[derive(IntoElement)]
struct Print {
    text: &'static str,
    face: Typeface,
    color: Hsla,
}

struct Typeface {
    family: &'static str,
    size: f32,
    line: f32,
    /// The width of every glyph, and the space after it.
    advance: f32,
}

const TITLE: Typeface = Typeface {
    family: "DotGothic16",
    size: 16.0,
    line: 20.0,
    advance: 8.5,
};
const HEADING: Typeface = Typeface {
    family: "DotGothic16",
    size: 8.0,
    line: 10.0,
    advance: 4.5,
};
const EDITION: Typeface = Typeface {
    family: "IBM Plex Mono",
    size: 7.0,
    line: 10.0,
    advance: 4.2,
};
const NOTE: Typeface = Typeface {
    family: "IBM Plex Mono",
    size: 6.0,
    line: 8.0,
    advance: 4.1,
};

impl RenderOnce for Print {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { text, face, color } = self;
        let width = face.advance * text.chars().count() as f32;
        let height = px(face.line);
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                for (index, glyph) in text.chars().enumerate() {
                    let run = TextRun {
                        len: glyph.len_utf8(),
                        font: font(face.family),
                        color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let glyph = glyph.to_string().into();
                    let glyph = window
                        .text_system()
                        .shape_line(glyph, px(face.size), &[run], None);
                    let origin = bounds.origin + point(px(face.advance * index as f32), px(0.0));
                    glyph
                        .paint(origin, height, TextAlign::Left, None, window, cx)
                        .ok();
                }
            },
        )
        .flex_none()
        .w(px(width))
        .h(height)
    }
}

pub struct Board {
    direction: SharedString,
}

impl Board {
    pub fn new() -> Self {
        Self {
            direction: "expand".into(),
        }
    }

    /// Open the board in a window of its own.
    pub fn open(cx: &mut App) {
        let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        let window = cx.open_window(options, |window, cx| {
            window.set_window_title("TOTEMUI / BOARD");
            cx.new(|_| Self::new())
        });
        cx.spawn(async move |_| {
            if let Err(error) = window.await {
                eprintln!("Could not open the board: {error}");
            }
        })
        .detach();
    }
}

fn row() -> Div {
    div().flex().items_center().justify_between().gap(px(8.0))
}

/// A panel with its heading, what stands at the far end of that, and a sample below.
fn panel(
    name: &'static str,
    heading: &'static str,
    note: impl IntoElement,
    sample: impl IntoElement,
    theme: &Theme,
) -> Stateful<Div> {
    let title = Print {
        text: heading,
        face: HEADING,
        color: theme.ink,
    };
    let title = div()
        .id("title")
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(heading)
        .py(px(1.0))
        .pl(px(3.0))
        .pr(px(2.5))
        .bg(theme.paper)
        .child(title);
    section(name)
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(6.0))
        .px(px(8.0))
        .py(px(11.0))
        .bg(theme.panel)
        .child(row().h(px(14.0)).child(title).child(note))
        .child(div().flex().justify_center().child(sample))
}

impl Render for Board {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let note = |text| Print {
            text,
            face: NOTE,
            color: theme.muted,
        };
        let board: Entity<Self> = cx.entity();
        let wheel = WheelSelector::new(
            "wheel",
            "Idea direction",
            self.direction.clone(),
            directions(),
        )
        .on_change(move |id: &SharedString, _, cx| {
            board.update(cx, |board, cx| {
                board.direction = id.clone();
                cx.notify();
            });
        });
        let title = Print {
            text: "TOTEMUI  /  BOARD",
            face: TITLE,
            color: theme.paper,
        };
        let edition = Print {
            text: "01   INSTRUMENT     /     FACE",
            face: EDITION,
            color: theme.muted,
        };
        let colors = [theme.blue, theme.green, theme.red, theme.pink]
            .map(|color| div().size(px(8.0)).bg(color));

        let left = |panel: Stateful<Div>| panel.w(px(270.0));
        let right = |panel: Stateful<Div>| panel.w(px(312.0));
        let panels = [
            [
                left(panel(
                    "Idea wheel",
                    "01  IDEA WHEEL",
                    note("8 SLOTS"),
                    wheel,
                    &theme,
                )),
                right(panel(
                    "Scope",
                    "02  SCOPE",
                    note("5 TARGETS"),
                    Tracking::at(0.0),
                    &theme,
                )),
            ],
            [
                left(panel(
                    "Scanner",
                    "03  SCANNER",
                    Live::new(LiveState::Live),
                    Scanner,
                    &theme,
                )),
                right(panel(
                    "Signal",
                    "04  SIGNAL",
                    note("CH 03"),
                    Channel {
                        treatment: Treatment::Inverse,
                    },
                    &theme,
                ))
                .py(px(9.0)),
            ],
        ]
        .map(|pair| div().flex().gap(px(10.0)).children(pair));

        let controls = Controls::new("GLACIER", "15 FPS", "PX 5").layout(ControlsLayout::Inline);
        let selected = WheelSlot::new(self.direction.to_uppercase());
        div()
            .id("board")
            .size_full()
            .overflow_scroll()
            .bg(theme.ink)
            .text_color(theme.paper)
            .font_family(FONT_FAMILY)
            .text_size(px(11.0))
            .line_height(px(13.0))
            .child(
                div()
                    .w(px(WIDTH))
                    .mx_auto()
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        row()
                            .h(px(29.0))
                            .child(
                                div()
                                    .id("title")
                                    .role(Role::Heading)
                                    .aria_level(1)
                                    .aria_label("TOTEMUI / BOARD")
                                    .child(title),
                            )
                            .child(row().child(edition).children(colors)),
                    )
                    .child(div().h(px(0.5)).bg(theme.line))
                    .child(row().child(header(14)).child(controls))
                    .children(panels)
                    .child(
                        row()
                            .child(keys().title("TOTEMUI"))
                            .child(row().child(note("SELECTED")).child(selected)),
                    ),
            )
    }
}
