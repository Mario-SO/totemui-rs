use std::rc::Rc;

use gpui::{
    App, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::pixels::{Pen, drawing};
use crate::internal::text::{TIGHT, Text};
use crate::internal::trace::round;
use crate::theme::Theme;

/// One choice on a wheel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WheelItem {
    /// What the wheel's value is when this is picked. Unique within a wheel.
    pub id: SharedString,
    /// The text on its slot.
    pub label: SharedString,
    /// Whether its slot is marked as pinned.
    pub pinned: bool,
}

impl WheelItem {
    /// A choice that says `label`.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            pinned: false,
        }
    }

    /// Mark its slot as pinned.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }
}

/// What an [`IdeaWheel`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdeaWheelReading {
    /// Every choice, clockwise from the top.
    pub items: Rc<[WheelItem]>,
    /// The id of the choice the needle is for.
    pub selection: SharedString,
    /// That choice, unless the selection fits none.
    pub selected: Option<WheelItem>,
}

/// The optional parts of an [`IdeaWheel`]. All are on unless told otherwise.
#[derive(Clone, Copy, Debug)]
pub struct IdeaWheelOm {
    needle: bool,
    caption: bool,
}

impl Default for IdeaWheelOm {
    fn default() -> Self {
        Self {
            needle: true,
            caption: true,
        }
    }
}

impl IdeaWheelOm {
    /// A needle and a caption.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().needle(false).caption(false)
    }

    /// Point at the selection.
    pub fn needle(mut self, needle: bool) -> Self {
        self.needle = needle;
        self
    }

    /// Write WHEEL below the dial.
    pub fn caption(mut self, caption: bool) -> Self {
        self.caption = caption;
        self
    }
}

/// A dial whose needle points at one of a few evenly spaced choices.
///
/// [`WheelSelector`](crate::WheelSelector) turns it into a control.
///
/// ```
/// use totemui::{IdeaWheel, WheelItem};
///
/// let wheel = IdeaWheel::new("cut", [
///     WheelItem::new("fork", "FORK"),
///     WheelItem::new("hold", "HOLD"),
///     WheelItem::new("cut", "CUT"),
/// ]);
/// ```
#[derive(IntoElement)]
pub struct IdeaWheel {
    items: Rc<[WheelItem]>,
    selection: SharedString,
    angle: Option<f64>,
    om: IdeaWheelOm,
    shell: Shell<IdeaWheelReading>,
}

impl IdeaWheel {
    /// The side of the dial in pixels.
    pub(crate) const DIAL: f32 = 112.0;

    /// The height of the caption below it.
    pub(crate) const CAPTION: f32 = 15.0;

    /// A wheel of `items`, clockwise from the top, that points at the one whose id is `selection`.
    pub fn new(selection: impl Into<SharedString>, items: impl Into<Rc<[WheelItem]>>) -> Self {
        Self {
            items: items.into(),
            selection: selection.into(),
            angle: None,
            om: IdeaWheelOm::new(),
            shell: Shell::default(),
        }
    }

    /// Turn the needle away from the selection, to an angle in degrees clockwise from the top.
    pub fn angle(mut self, angle: impl Into<Option<f64>>) -> Self {
        self.angle = angle.into();
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: IdeaWheelOm) -> Self {
        self.om = om;
        self
    }
}

/// The cells of a needle at `angle`, from the hub to the tip, on the dial's grid of 48 by 48.
fn needle(angle: f64) -> Vec<(i32, i32)> {
    let radians = angle.to_radians();
    let dx = round(22.0 * radians.sin());
    let dy = round(-22.0 * radians.cos());
    let steps = dx.abs().max(dy.abs());
    (0..=steps)
        .map(|step| {
            let along = |distance: i32| round(f64::from(distance * step) / f64::from(steps));
            (24 + along(dx), 24 + along(dy))
        })
        .collect()
}

/// Draw a needle in cells of two pixels, with a square at each end.
fn draw_needle(pen: &mut Pen, cells: &[(i32, i32)], theme: &Theme) {
    let mut cell = |x: i32, y: i32, size: f32, color| {
        let place = |at: i32| 8.0 + 2.0 * at as f32;
        pen.rect(place(x), place(y), 2.0 * size, 2.0 * size, color);
    };
    for &(x, y) in cells {
        cell(x, y, 1.0, theme.paper);
    }
    cell(23, 23, 3.0, theme.paper);
    cell(24, 24, 1.0, theme.line);
    if let Some((x, y)) = cells.last() {
        cell(x - 1, y - 1, 3.0, theme.paper);
    }
}

impl Regions for IdeaWheel {
    type Reading = IdeaWheelReading;

    fn shell(&mut self) -> &mut Shell<IdeaWheelReading> {
        &mut self.shell
    }
}

impl Readout for IdeaWheel {}

impl RenderOnce for IdeaWheel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let index = self.items.iter().position(|it| it.id == self.selection);
        let rest = index.map(|index| index as f64 * 360.0 / self.items.len() as f64);
        let angle = self.angle.filter(|angle| angle.is_finite());
        let cells = rest
            .filter(|_| self.om.needle)
            .map(|rest| needle(angle.unwrap_or(rest)));
        let reading = IdeaWheelReading {
            selected: index.map(|index| self.items[index].clone()),
            items: self.items,
            selection: self.selection,
        };

        let palette = theme.clone();
        let dial = drawing(Self::DIAL, Self::DIAL, move |pen, _| {
            let side = Self::DIAL;
            pen.rect(0.0, 0.0, side, side, palette.ink);
            pen.outline(0.0, 0.0, side, side, palette.line);
            for radius in [39.0, 22.0] {
                pen.circle(side / 2.0, side / 2.0, radius, palette.muted);
            }
            if let Some(cells) = cells {
                draw_needle(pen, &cells, &palette);
            }
        });
        let core =
            div()
                .flex()
                .flex_col()
                .items_start()
                .child(dial)
                .when(self.om.caption, |core| {
                    let caption = Text::new("WHEEL").tracking(TIGHT).color(theme.muted);
                    core.child(div().h(px(Self::CAPTION)).pt(px(1.0)).child(caption))
                });
        let name = match &reading.selected {
            Some(selected) => format!("Wheel, {}", selected.label),
            None => "Wheel".into(),
        };
        let announcement = Announcement::new(Role::Image, name);
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needles_reach_the_rim_from_the_hub() {
        for (angle, tip) in [
            (0.0, (24, 2)),
            (90.0, (46, 24)),
            (180.0, (24, 46)),
            (270.0, (2, 24)),
            (45.0, (40, 8)),
        ] {
            let cells = needle(angle);
            assert_eq!(cells[0], (24, 24));
            assert_eq!(cells.last(), Some(&tip));
        }
    }

    #[test]
    fn needles_have_no_gaps() {
        for angle in (0..360).step_by(7) {
            for pair in needle(f64::from(angle)).windows(2) {
                let ((x, y), (next_x, next_y)) = (pair[0], pair[1]);
                assert_eq!((next_x - x).abs().max((next_y - y).abs()), 1);
            }
        }
    }
}
