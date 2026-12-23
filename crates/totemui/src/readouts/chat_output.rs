use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, ParentElement, Pixels, RenderOnce, ShapedLine, SharedString, Style,
    Styled, TextStyle, Window, div, fill, point, prelude::FluentBuilder, px, size,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::paragraph::break_line;
use crate::internal::part::{Part, Supplied};
use crate::internal::range::expect;
use crate::internal::text::{Text, paint_line, shape_in};
use crate::internal::timeline::duration_text;
use crate::readouts::{Live, LiveState};
use crate::theme::Theme;
use crate::types::Face;

/// A stretch of a [`ChatOutput`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatRun {
    /// The text. A newline starts a new line.
    pub text: SharedString,
    /// The color it stands out in.
    pub highlight: Option<Face>,
}

impl ChatRun {
    /// Text that does not stand out.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            highlight: None,
        }
    }

    /// The color it stands out in.
    pub fn highlight(mut self, face: Face) -> Self {
        self.highlight = Some(face);
        self
    }
}

/// How the highlights of a [`ChatOutput`] look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatHighlight {
    /// Dark text on a stroke of color.
    #[default]
    Marker,
    /// Colored text.
    Ink,
    /// Like the rest of the text.
    Off,
}

/// How large the text of a [`ChatOutput`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatSize {
    /// Twice the size of other text.
    #[default]
    Reading,
    /// The size of other text.
    Compact,
}

/// What a [`ChatOutput`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatOutputReading {
    /// The text.
    pub runs: Rc<[ChatRun]>,
    /// How highlights look.
    pub highlight: ChatHighlight,
    /// How large the text is.
    pub size: ChatSize,
}

/// The optional parts of a [`ChatOutput`]. All are off by default.
#[derive(Default)]
pub struct ChatOutputOm {
    header: Supplied<ChatOutputReading, SharedString>,
    time: Supplied<ChatOutputReading, f64>,
    streaming: Part<ChatOutputReading, Live>,
}

impl ChatOutputOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Say who is speaking.
    pub fn header(mut self, header: impl Into<Supplied<ChatOutputReading, SharedString>>) -> Self {
        self.header = header.into();
        self
    }

    /// Show how many seconds the response took.
    pub fn time(mut self, time: impl Into<Supplied<ChatOutputReading, f64>>) -> Self {
        self.time = time.into();
        self
    }

    /// Show that more is on its way.
    pub fn streaming(mut self, streaming: impl Into<Part<ChatOutputReading, Live>>) -> Self {
        self.streaming = streaming.into();
        self
    }
}

/// A response in running text, with its key phrases marked.
///
/// ```
/// use totemui::{ChatOutput, ChatOutputOm, ChatRun, Face};
///
/// let response = ChatOutput::new([
///     ChatRun::new("Cut the gap to "),
///     ChatRun::new("5 ms").highlight(Face::Pink),
///     ChatRun::new("."),
/// ])
/// .om(ChatOutputOm::new().header("TOTEMUI").time(12.0));
/// ```
///
/// # Panics
///
/// While rendering, if the time is not finite.
#[derive(IntoElement)]
pub struct ChatOutput {
    reading: ChatOutputReading,
    width: Option<f32>,
    om: ChatOutputOm,
    shell: Shell<ChatOutputReading>,
}

impl ChatOutput {
    /// Show `runs` one after the other.
    pub fn new(runs: impl Into<Rc<[ChatRun]>>) -> Self {
        Self {
            reading: ChatOutputReading {
                runs: runs.into(),
                highlight: ChatHighlight::Marker,
                size: ChatSize::Reading,
            },
            width: None,
            om: ChatOutputOm::new(),
            shell: Shell::default(),
        }
    }

    /// How highlights look.
    pub fn highlight(mut self, highlight: ChatHighlight) -> Self {
        self.reading.highlight = highlight;
        self
    }

    /// How large the text is.
    pub fn size(mut self, size: ChatSize) -> Self {
        self.reading.size = size;
        self
    }

    /// The width in pixels. The default is 768, or 392 when compact. It shrinks to fit its
    /// container.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: ChatOutputOm) -> Self {
        self.om = om;
        self
    }
}

/// The measures of a [`ChatSize`].
struct Measures {
    width: f32,
    padding: f32,
    gap: f32,
    font_size: f32,
    line_height: f32,
    /// The top and the height of a marker's stroke within a line.
    marker: (f32, f32),
}

impl ChatSize {
    fn measures(self) -> Measures {
        match self {
            Self::Reading => Measures {
                width: 768.0,
                padding: 16.0,
                gap: 16.0,
                font_size: 22.0,
                line_height: 34.0,
                marker: (3.0, 26.0),
            },
            Self::Compact => Measures {
                width: 392.0,
                padding: 12.0,
                gap: 8.0,
                font_size: 11.0,
                line_height: 18.0,
                marker: (2.0, 13.0),
            },
        }
    }
}

/// How a stretch of the response is drawn.
#[derive(Clone, Copy)]
struct Ink {
    text: Option<Hsla>,
    stroke: Option<Hsla>,
}

/// The running text of a response.
struct Response {
    text: SharedString,
    /// Where in `text` each stretch lies. Together they cover it.
    stretches: Vec<(Range<usize>, Ink)>,
    /// The height of a blank line between paragraphs.
    gap: Pixels,
    marker: (f32, f32),
}

/// A line of a response: what it covers of the text, without its trailing spaces, and its place.
#[derive(Debug, PartialEq)]
struct Line {
    range: Range<usize>,
    top: Pixels,
}

/// The paragraphs of `text`, and whether each is a blank line after another one. The last newline
/// does not start a paragraph.
fn paragraphs(text: &str) -> impl Iterator<Item = (Range<usize>, bool)> {
    let mut start = 0;
    text.split_inclusive('\n').map(move |paragraph| {
        let from = start;
        start += paragraph.len();
        let length = paragraph.trim_end_matches('\n').len();
        (from..from + length, length == 0 && from > 0)
    })
}

/// Break the text into lines. Returns them with their height together.
fn lines(
    text: &str,
    width: Option<Pixels>,
    gap: Pixels,
    line_height: Pixels,
    style: &TextStyle,
    window: &Window,
) -> (Vec<Line>, Pixels, Pixels) {
    let (mut lines, mut top, mut widest) = (Vec::new(), px(0.0), px(0.0));
    for (paragraph, blank) in paragraphs(text) {
        if blank {
            top += gap;
            continue;
        }
        let words = &text[paragraph.clone()];
        let shape = shape_in(words.to_string().into(), style, window);
        widest = widest.max(shape.width);
        let width = width.unwrap_or(shape.width);
        for range in break_line(words, &shape, width, 0.0) {
            let length = words[range.clone()].trim_end_matches(' ').len();
            let start = paragraph.start + range.start;
            lines.push(Line {
                range: start..start + length,
                top,
            });
            top += line_height;
        }
    }
    (lines, widest, top)
}

impl Element for Response {
    type RequestLayoutState = ();
    type PrepaintState = Vec<Line>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let (text, gap) = (self.text.clone(), self.gap);
        let (style, line_height) = (window.text_style(), window.line_height());
        let layout =
            window.request_measured_layout(Style::default(), move |known, available, window, _| {
                let width = known.width.or(match available.width {
                    AvailableSpace::Definite(width) => Some(width),
                    AvailableSpace::MinContent => Some(px(0.0)),
                    AvailableSpace::MaxContent => None,
                });
                let (_, widest, height) = lines(&text, width, gap, line_height, &style, window);
                size(width.unwrap_or(widest).min(widest).ceil(), height)
            });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        _: &mut App,
    ) -> Vec<Line> {
        // Layout may round the box down by less than a pixel.
        let width = Some(bounds.size.width + px(0.99));
        let (style, line_height) = (window.text_style(), window.line_height());
        lines(&self.text, width, self.gap, line_height, &style, window).0
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        lines: &mut Vec<Line>,
        window: &mut Window,
        _: &mut App,
    ) {
        let (style, line_height) = (window.text_style(), window.line_height());
        let shape = |range: Range<usize>, window: &Window| -> ShapedLine {
            shape_in(self.text[range].to_string().into(), &style, window)
        };
        for line in lines {
            let mut origin = bounds.origin + point(px(0.0), line.top);
            for (stretch, ink) in &self.stretches {
                let start = stretch.start.max(line.range.start);
                let end = stretch.end.min(line.range.end);
                if start >= end {
                    continue;
                }
                let piece = shape(start..end, window);
                if let Some(stroke) = ink.stroke {
                    let (top, height) = self.marker;
                    let left = window.pixel_snap(origin.x);
                    let right = window.pixel_snap(origin.x + piece.width);
                    let corner = point(left, origin.y + px(top));
                    let area = Bounds::new(corner, size(right - left, px(height)));
                    window.paint_quad(fill(area, stroke));
                }
                let color = ink.text.unwrap_or(style.color);
                paint_line(&piece, origin, line_height, 0.0, color, window);
                origin.x += piece.width;
            }
        }
    }
}

impl Regions for ChatOutput {
    type Reading = ChatOutputReading;

    fn shell(&mut self) -> &mut Shell<ChatOutputReading> {
        &mut self.shell
    }
}

impl Readout for ChatOutput {}

impl RenderOnce for ChatOutput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let (reading, om) = (self.reading, self.om);
        let measures = reading.size.measures();

        let mut text = String::new();
        let stretches = reading
            .runs
            .iter()
            .map(|run| {
                let start = text.len();
                text.push_str(&run.text.replace('\r', ""));
                let color = run.highlight.map(|face| theme.face(face));
                let ink = match reading.highlight {
                    ChatHighlight::Marker => Ink {
                        text: color.map(|_| theme.ink),
                        stroke: color,
                    },
                    ChatHighlight::Ink => Ink {
                        text: color,
                        stroke: None,
                    },
                    ChatHighlight::Off => Ink {
                        text: None,
                        stroke: None,
                    },
                };
                (start..text.len(), ink)
            })
            .collect();
        let text = SharedString::from(text);
        let response = Response {
            text: text.clone(),
            stretches,
            gap: px(measures.gap),
            marker: measures.marker,
        };

        let header = |header: SharedString| {
            div()
                .px(px(4.0))
                .py(px(2.0))
                .bg(theme.paper)
                .text_color(theme.ink)
                .line_height(px(11.0))
                .child(Text::new(header).truncate())
        };
        let header = om.header.render(&reading, header, window, cx);
        let time = |seconds| {
            let time = expect("ChatOutput", duration_text(seconds));
            Text::new(time).lowered().color(theme.muted)
        };
        let time = om.time.render(&reading, time, window, cx);
        let live = || Live::new(LiveState::Live);
        let streaming = om.streaming.render(&reading, live, window, cx);

        let core = div()
            .flex()
            .flex_col()
            .gap(px(measures.gap))
            .w(px(self.width.unwrap_or(measures.width)))
            .max_w_full()
            .p(px(measures.padding))
            .when(header.is_some() || time.is_some(), |core| {
                core.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .min_h(px(15.0))
                        .children(header.map(|header| div().min_w_0().child(header)))
                        .child(div().flex_1().h(px(1.0)).bg(theme.line))
                        .children(time),
                )
            })
            .child(
                div()
                    .text_size(px(measures.font_size))
                    .line_height(px(measures.line_height))
                    .child(response),
            )
            .children(streaming.map(|streaming| div().flex().child(streaming)));
        self.shell
            .announce(&reading, Announcement::text(text), core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str) -> Vec<(&str, bool)> {
        paragraphs(text)
            .map(|(range, blank)| (&text[range], blank))
            .collect()
    }

    #[test]
    fn a_line_break_after_another_is_a_gap() {
        assert_eq!(
            split("one\n\ntwo\nthree"),
            [("one", false), ("", true), ("two", false), ("three", false)]
        );
    }

    #[test]
    fn a_break_at_either_end_is_not_a_gap() {
        assert_eq!(split("\none\n"), [("", false), ("one", false)]);
        assert_eq!(split(""), []);
    }
}
