//! Text over several lines, on the same pixel grid as [`Text`](super::text::Text).

use std::ops::Range;

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId, Hsla, InspectorElementId,
    LayoutId, Pixels, ShapedLine, SharedString, Style, TextStyle, Window, point, px, size,
};

use crate::internal::text::{TRACKING, paint_line, shape_in, tracked_width};

/// Text that breaks at spaces to fit its box, and at every newline.
///
/// It takes its font, size, line height and color from the surrounding style. A word longer than
/// a line breaks anywhere. In a flex row, let its parent shrink with `min_w_0`.
pub(crate) struct Paragraph {
    text: SharedString,
    tracking: f32,
    color: Option<Hsla>,
}

impl Paragraph {
    pub(crate) fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            tracking: TRACKING,
            color: None,
        }
    }

    pub(crate) fn tracking(mut self, tracking: f32) -> Self {
        self.tracking = tracking;
        self
    }

    pub(crate) fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// Split `text`, which has no newlines, into lines at most `width` wide. `end` is how far along
/// an unbroken line a character that starts at a byte ends. Spaces at the end of a line may stick
/// out.
fn wrap(text: &str, width: f32, end: impl Fn(usize) -> f32) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let (mut start, mut start_x) = (0, 0.0);
    // The place after the last space, which is where the next word starts.
    let (mut word, mut word_x) = (0, 0.0);
    let mut previous_x = 0.0;
    for (at, letter) in text.char_indices() {
        let x = end(at);
        if letter == ' ' {
            (word, word_x) = (at + 1, x);
        } else {
            if x - start_x > width && word > start {
                lines.push(start..word);
                (start, start_x) = (word, word_x);
            }
            if x - start_x > width && at > start {
                lines.push(start..at);
                (start, start_x) = (at, previous_x);
            }
        }
        previous_x = x;
    }
    lines.push(start..text.len());
    lines
}

/// Split `line`, the shape of `text`, into lines at most `width` wide.
pub(crate) fn break_line(
    text: &str,
    line: &ShapedLine,
    width: Pixels,
    tracking: f32,
) -> Vec<Range<usize>> {
    let ends: Vec<(usize, f32)> = text
        .char_indices()
        .enumerate()
        .map(|(index, (at, letter))| {
            let x = line.x_for_index(at + letter.len_utf8());
            (at, f32::from(x) + tracking * (index + 1) as f32)
        })
        .collect();
    let end = |at| {
        let index = ends.partition_point(|(start, _)| *start < at);
        ends[index].1
    };
    wrap(text, width.into(), end)
}

fn shape_lines(
    text: &str,
    width: Option<Pixels>,
    tracking: f32,
    style: &TextStyle,
    window: &Window,
) -> Vec<ShapedLine> {
    let mut lines = Vec::new();
    for text in text.split('\n') {
        let line = shape_in(text.to_string().into(), style, window);
        let ranges = width.map(|width| break_line(text, &line, width, tracking));
        match ranges {
            Some(ranges) if ranges.len() > 1 => {
                lines.extend(ranges.into_iter().map(|range| {
                    let text = text[range].trim_end_matches(' ').to_string();
                    shape_in(text.into(), style, window)
                }));
            }
            _ => lines.push(line),
        }
    }
    lines
}

impl Element for Paragraph {
    type RequestLayoutState = ();
    type PrepaintState = Vec<ShapedLine>;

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
        let (text, tracking) = (self.text.clone(), self.tracking);
        let (style, line_height) = (window.text_style(), window.line_height());
        let layout =
            window.request_measured_layout(Style::default(), move |known, available, window, _| {
                let width = known.width.or(match available.width {
                    AvailableSpace::Definite(width) => Some(width),
                    AvailableSpace::MinContent => Some(px(0.0)),
                    AvailableSpace::MaxContent => None,
                });
                let lines = shape_lines(&text, width, tracking, &style, window);
                let widest = lines.iter().map(|line| tracked_width(line, tracking));
                size(
                    widest.fold(px(0.0), Pixels::max).ceil(),
                    line_height * lines.len() as f32,
                )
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
    ) -> Vec<ShapedLine> {
        // Layout may round the box down by less than a pixel.
        let width = bounds.size.width + px(0.99);
        shape_lines(
            &self.text,
            Some(width),
            self.tracking,
            &window.text_style(),
            window,
        )
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        lines: &mut Vec<ShapedLine>,
        window: &mut Window,
        _: &mut App,
    ) {
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        let line_height = window.line_height();
        for (index, line) in lines.iter().enumerate() {
            let origin = bounds.origin + point(px(0.0), line_height * index as f32);
            paint_line(line, origin, line_height, self.tracking, color, window);
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{InteractiveElement, ParentElement, Styled, TestAppContext, div};

    use super::*;

    /// Wrap text whose characters are all one unit wide.
    fn lines(text: &str, width: f32) -> Vec<&str> {
        let end = |at: usize| text[..at].chars().count() as f32 + 1.0;
        wrap(text, width, end)
            .into_iter()
            .map(|range| &text[range])
            .collect()
    }

    #[test]
    fn breaks_after_the_last_space_that_fits() {
        assert_eq!(lines("one two three", 7.0), ["one two ", "three"]);
        assert_eq!(lines("one two three", 6.0), ["one ", "two ", "three"]);
        assert_eq!(lines("one", 3.0), ["one"]);
        assert_eq!(lines("", 3.0), [""]);
    }

    #[test]
    fn breaks_a_long_word_anywhere() {
        assert_eq!(lines("a abcdefg", 3.0), ["a ", "abc", "def", "g"]);
        assert_eq!(lines("äöü", 2.0), ["äö", "ü"]);
        assert_eq!(lines("ab", 0.0), ["a", "b"]);
    }

    #[gpui::test]
    fn grows_by_a_line_height_per_line(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        let space = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        cx.draw(point(px(0.0), px(0.0)), space, |_, _| {
            div()
                .debug_selector(|| "paragraph".into())
                .line_height(px(13.0))
                .child(Paragraph::new("ONE\nTWO"))
        });
        let height = cx.debug_bounds("paragraph").unwrap().size.height;
        assert_eq!(height, px(26.0));
    }
}
