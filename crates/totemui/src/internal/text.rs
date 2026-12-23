//! One line of text on the pixel grid.
//!
//! GPUI has no letter spacing, and centers a line on fractions of a pixel. The font's glyphs are
//! 7 pixels wide and need 1 pixel between them, so this element places each glyph itself.

use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, Hsla, InspectorElementId, LayoutId, Pixels,
    ShapedLine, SharedString, Style, TextStyle, Window, point, px, relative, size,
};

use crate::internal::frame::FONT_SIZE;
use crate::theme::Theme;

/// The space after each glyph, unless a component asks for something else.
pub(crate) const TRACKING: f32 = 1.0;

/// A line of text that never wraps.
///
/// It takes its font, size, line height and color from the surrounding style.
pub(crate) struct Text {
    text: SharedString,
    tracking: f32,
    shift: (f32, f32),
    color: Option<Hsla>,
    truncate: bool,
}

impl Text {
    pub(crate) fn new(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            // A shaped line cannot hold a break.
            text: if text.contains(['\n', '\r']) {
                text.replace(['\n', '\r'], " ").into()
            } else {
                text
            },
            tracking: TRACKING,
            shift: (0.0, 0.0),
            color: None,
            truncate: false,
        }
    }

    pub(crate) fn tracking(mut self, tracking: f32) -> Self {
        self.tracking = tracking;
        self
    }

    /// Move the glyphs without moving anything around them.
    pub(crate) fn shift(mut self, x: f32, y: f32) -> Self {
        self.shift = (x, y);
        self
    }

    /// Nudge the line down one pixel, which centers capitals beside a control.
    pub(crate) fn lowered(self) -> Self {
        self.shift(0.0, 1.0)
    }

    pub(crate) fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Let the line shrink, ending it with an ellipsis when it does not fit.
    pub(crate) fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }
}

/// The width of `line` with `tracking` after every glyph.
pub(crate) fn tracked_width(line: &ShapedLine, tracking: f32) -> Pixels {
    line.width + px(tracking) * glyph_count(line) as f32
}

fn glyph_count(line: &ShapedLine) -> usize {
    line.runs.iter().map(|run| run.glyphs.len()).sum()
}

/// Shape text in the surrounding style.
pub(crate) fn shape(text: SharedString, window: &Window) -> ShapedLine {
    shape_in(text, &window.text_style(), window)
}

pub(crate) fn shape_in(text: SharedString, style: &TextStyle, window: &Window) -> ShapedLine {
    let font_size = style.font_size.to_pixels(window.rem_size());
    let run = style.to_run(text.len());
    window
        .text_system()
        .shape_line(text, font_size, &[run], None)
}

/// Shape text as a component would draw it, before any surrounding style is in force.
pub(crate) fn shape_plain(
    text: impl Into<SharedString>,
    theme: &Theme,
    window: &Window,
) -> ShapedLine {
    let text = text.into();
    let run = TextStyle {
        font_family: theme.font.clone(),
        ..TextStyle::default()
    }
    .to_run(text.len());
    window
        .text_system()
        .shape_line(text, px(FONT_SIZE), &[run], None)
}

/// Where the baseline falls in a line box, in whole pixels, rounding up the page as browsers do.
fn baseline(line: &ShapedLine, line_height: Pixels) -> Pixels {
    let (ascent, descent) = (line.ascent.round(), line.descent.abs().round());
    ((line_height - ascent - descent) / 2.0).floor() + ascent
}

/// Paint a shaped line in a box whose corner is `origin`.
pub(crate) fn paint_line(
    line: &ShapedLine,
    origin: gpui::Point<Pixels>,
    line_height: Pixels,
    tracking: f32,
    color: Hsla,
    window: &mut Window,
) {
    let y = window.pixel_snap(origin.y + baseline(line, line_height));
    let mut index = 0;
    for run in &line.runs {
        for glyph in run.glyphs.iter() {
            let x = origin.x + glyph.position.x + px(tracking) * index as f32;
            let at = point(window.pixel_snap(x), y + glyph.position.y);
            // A glyph that fails to rasterize leaves a gap, as it does in GPUI's own text.
            if glyph.is_emoji {
                window
                    .paint_emoji(at, run.font_id, glyph.id, line.font_size)
                    .ok();
            } else {
                window
                    .paint_glyph(at, run.font_id, glyph.id, line.font_size, color)
                    .ok();
            }
            index += 1;
        }
    }
}

/// The longest start of `text` that fits in `width` with an ellipsis after it.
fn truncated(text: &SharedString, tracking: f32, width: Pixels, window: &Window) -> ShapedLine {
    let mut end = text.len();
    loop {
        let line = shape(format!("{}…", &text[..end]).into(), window);
        if end == 0 || tracked_width(&line, tracking) <= width {
            return line;
        }
        end = text[..end]
            .char_indices()
            .next_back()
            .map_or(0, |(at, _)| at);
    }
}

impl Element for Text {
    type RequestLayoutState = ShapedLine;
    type PrepaintState = ();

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
        cx: &mut App,
    ) -> (LayoutId, ShapedLine) {
        let line = shape(self.text.clone(), window);
        let mut style = Style {
            size: size(
                tracked_width(&line, self.tracking).into(),
                window.line_height().into(),
            ),
            flex_shrink: 0.0,
            ..Style::default()
        };
        if self.truncate {
            style.flex_shrink = 1.0;
            style.min_size.width = px(0.0).into();
            style.max_size.width = relative(1.0).into();
        }
        (window.request_layout(style, [], cx), line)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        line: &mut ShapedLine,
        window: &mut Window,
        _: &mut App,
    ) {
        // Layout may round the box down by less than a pixel.
        if self.truncate && tracked_width(line, self.tracking) > bounds.size.width + px(1.0) {
            *line = truncated(&self.text, self.tracking, bounds.size.width, window);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        line: &mut ShapedLine,
        (): &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        let origin = bounds.origin + point(px(self.shift.0), px(self.shift.1));
        paint_line(
            line,
            origin,
            window.line_height(),
            self.tracking,
            color,
            window,
        );
    }
}
