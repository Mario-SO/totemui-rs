//! Whole-pixel drawing.

use gpui::{
    App, BorderStyle, Bounds, Canvas, ContentMask, Hsla, IntoElement, Pixels, Point, RenderOnce,
    ShapedLine, Styled, Window, canvas, checkerboard, fill, point, px, quad, size,
    transparent_black,
};

use crate::internal::art::Art;
use crate::internal::frame::LINE_HEIGHT;
use crate::internal::text::{TRACKING, paint_line};

/// Which cells of a checkerboard are filled, counting from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cells {
    /// The first cell, and every other one after it.
    Even,
    /// The second cell, and every other one after it.
    Odd,
}

/// Draws rectangles at whole logical pixels from the top left corner of an element.
///
/// The corner is snapped to the device grid once, so a drawing keeps its proportions wherever
/// layout puts it.
pub(crate) struct Pen<'a> {
    pub(crate) window: &'a mut Window,
    origin: Point<Pixels>,
}

impl<'a> Pen<'a> {
    pub(crate) fn new(bounds: Bounds<Pixels>, window: &'a mut Window) -> Self {
        let origin = window.pixel_snap_point(bounds.origin);
        Self { window, origin }
    }

    /// Move the pen's origin, and with it the start of every checkerboard.
    pub(crate) fn move_by(&mut self, x: f32, y: f32) {
        self.origin += point(px(x), px(y));
    }

    fn area(&self, x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(
            self.origin + point(px(x), px(y)),
            size(px(width.max(0.0)), px(height.max(0.0))),
        )
    }

    pub(crate) fn rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Hsla) {
        let area = self.area(x, y, width, height);
        self.window.paint_quad(fill(area, color));
    }

    /// A rectangle's one-pixel border, drawn inside its edges.
    pub(crate) fn outline(&mut self, x: f32, y: f32, width: f32, height: f32, color: Hsla) {
        self.rect(x, y, width, 1.0, color);
        self.rect(x, y + height - 1.0, width, 1.0, color);
        self.rect(x, y + 1.0, 1.0, height - 2.0, color);
        self.rect(x + width - 1.0, y + 1.0, 1.0, height - 2.0, color);
    }

    /// A circle one pixel thick, `radius` pixels from the center to its outer edge.
    pub(crate) fn circle(&mut self, x: f32, y: f32, radius: f32, color: Hsla) {
        let area = self.area(x - radius, y - radius, 2.0 * radius, 2.0 * radius);
        self.window.paint_quad(quad(
            area,
            px(radius),
            transparent_black(),
            px(1.0),
            color,
            BorderStyle::Solid,
        ));
    }

    /// Fill an area with a checkerboard of square cells. The board starts at the pen's origin,
    /// so neighboring areas line up.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dither(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        cell: f32,
        cells: Cells,
        color: Hsla,
    ) {
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        // GPUI fills the odd cells of a board that starts at the quad's corner, in device pixels.
        // Start the quad on an even cell, and let the mask cut out the area.
        let shift = if cells == Cells::Even { cell } else { 0.0 };
        let pair = 2.0 * cell;
        let left = ((x + shift) / pair).floor() * pair - shift;
        let top = (y / pair).floor() * pair;
        let board = self.area(left, top, x + width - left, y + height - top);
        let mask = ContentMask {
            bounds: self.area(x, y, width, height),
        };
        let pattern = checkerboard(color, cell * self.window.scale_factor());
        self.window.with_content_mask(Some(mask), |window| {
            window.paint_quad(fill(board, pattern));
        });
    }

    /// One pixel in every `every`, starting with the first.
    pub(crate) fn dots(&mut self, x: f32, y: f32, width: f32, every: usize, color: Hsla) {
        for at in (0..width as usize).step_by(every) {
            self.rect(x + at as f32, y, 1.0, 1.0, color);
        }
    }

    /// A line of text in a box whose corner is at `x`, `y`.
    pub(crate) fn text(&mut self, line: &ShapedLine, x: f32, y: f32, color: Hsla) {
        let origin = self.origin + point(px(x), px(y));
        paint_line(line, origin, px(LINE_HEIGHT), TRACKING, color, self.window);
    }

    pub(crate) fn art(&mut self, x: f32, y: f32, art: &Art, turn: Turn, color: Hsla) {
        let (width, height) = turn.size(art);
        for row in 0..height {
            let mut column = 0;
            while column < width {
                let start = column;
                while column < width && turn.filled(art, column, row) {
                    column += 1;
                }
                if column > start {
                    let length = (column - start) as f32;
                    self.rect(x + start as f32, y + row as f32, length, 1.0, color);
                }
                column += 1;
            }
        }
    }
}

/// A clockwise turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Turn {
    #[default]
    None,
    Quarter,
    Half,
}

impl Turn {
    fn size(self, art: &Art) -> (usize, usize) {
        match self {
            Self::Quarter => (art.height(), art.width()),
            Self::None | Self::Half => (art.width(), art.height()),
        }
    }

    fn filled(self, art: &Art, x: usize, y: usize) -> bool {
        match self {
            Self::None => art.filled(x, y),
            Self::Quarter => art.filled(y, art.height() - 1 - x),
            Self::Half => art.filled(art.width() - 1 - x, art.height() - 1 - y),
        }
    }
}

/// An element of a fixed size that draws itself. It never shrinks.
pub(crate) fn drawing(
    width: f32,
    height: f32,
    draw: impl FnOnce(&mut Pen, &mut App) + 'static,
) -> Canvas<()> {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| draw(&mut Pen::new(bounds, window), cx),
    )
    .w(px(width))
    .h(px(height))
    .flex_none()
}

/// A piece of pixel art as an element.
#[derive(IntoElement)]
pub(crate) struct Glyph {
    art: &'static Art,
    color: Option<Hsla>,
    turn: Turn,
}

impl Glyph {
    /// Draw `art` in the surrounding text color.
    pub(crate) fn new(art: &'static Art) -> Self {
        Self {
            art,
            color: None,
            turn: Turn::None,
        }
    }

    pub(crate) fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub(crate) fn turn(mut self, turn: Turn) -> Self {
        self.turn = turn;
        self
    }
}

impl RenderOnce for Glyph {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (width, height) = self.turn.size(self.art);
        drawing(width as f32, height as f32, move |pen, _| {
            let color = self.color.unwrap_or_else(|| pen.window.text_style().color);
            pen.art(0.0, 0.0, self.art, self.turn, color);
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_art_clockwise() {
        // An L: its foot points left after a quarter turn, and up after a half turn.
        const L: Art = Art(&["#.", "#.", "##"]);
        let turned = |turn: Turn| -> Vec<String> {
            let (width, height) = turn.size(&L);
            (0..height)
                .map(|y| {
                    (0..width)
                        .map(|x| if turn.filled(&L, x, y) { '#' } else { '.' })
                        .collect()
                })
                .collect()
        };
        assert_eq!(turned(Turn::Quarter), ["###", "#.."]);
        assert_eq!(turned(Turn::Half), ["##", ".#", ".#"]);
    }
}
