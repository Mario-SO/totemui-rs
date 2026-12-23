use gpui::{App, IntoElement, ParentElement, RenderOnce, Role, Styled, Window, div, px};

use crate::internal::art;
use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::number;
use crate::internal::part::Part;
use crate::internal::pixels::{Cells, Turn, drawing};
use crate::internal::range::{clamped_fraction, expect, pixels};
use crate::readouts::Scale;
use crate::theme::Theme;
use crate::types::Orientation;

/// How a meter fills up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MeterFill {
    /// One unbroken bar.
    #[default]
    Continuous,
    /// Segments of 8 pixels.
    Segmented,
}

/// What a [`Meter`] shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeterReading {
    /// The value at the low end.
    pub min: f64,
    /// The value at the high end.
    pub max: f64,
    /// The level.
    pub value: f64,
    /// The level along the travel, from 0 to 1.
    pub fraction: f64,
    /// The direction it fills in.
    pub orientation: Orientation,
    /// How it fills up.
    pub fill: MeterFill,
}

/// The optional parts of a [`Meter`]. It has a scale unless told otherwise.
#[derive(Default)]
pub struct MeterOm {
    peak: Option<f64>,
    threshold: Option<f64>,
    scale: Option<Part<MeterReading, Scale>>,
}

impl MeterOm {
    /// A scale and nothing else.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().scale(false)
    }

    /// Mark the highest level reached.
    pub fn peak(mut self, peak: impl Into<Option<f64>>) -> Self {
        self.peak = peak.into();
        self
    }

    /// Mark the level not to exceed.
    pub fn threshold(mut self, threshold: impl Into<Option<f64>>) -> Self {
        self.threshold = threshold.into();
        self
    }

    /// Draw a scale beside the bar, numbered at both ends.
    pub fn scale(mut self, scale: impl Into<Part<MeterReading, Scale>>) -> Self {
        self.scale = Some(scale.into());
        self
    }
}

/// A level between two limits.
///
/// ```
/// use totemui::{Meter, MeterFill, MeterOm};
///
/// let level = Meter::new(64)
///     .fill(MeterFill::Segmented)
///     .om(MeterOm::new().peak(82.0).threshold(90.0));
/// ```
///
/// # Panics
///
/// If the length is not finite.
#[derive(IntoElement)]
pub struct Meter {
    value: f64,
    min: f64,
    max: f64,
    orientation: Orientation,
    fill: MeterFill,
    length: Option<f32>,
    om: MeterOm,
    shell: Shell<MeterReading>,
}

impl Meter {
    /// A meter from 0 to 100.
    pub fn new(value: impl Into<f64>) -> Self {
        Self {
            value: value.into(),
            min: 0.0,
            max: 100.0,
            orientation: Orientation::Horizontal,
            fill: MeterFill::Continuous,
            length: None,
            om: MeterOm::new(),
            shell: Shell::default(),
        }
    }

    /// The limits. The bar stays inside them whatever the value.
    pub fn range(mut self, min: impl Into<f64>, max: impl Into<f64>) -> Self {
        (self.min, self.max) = (min.into(), max.into());
        self
    }

    /// The direction it fills in.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// How it fills up.
    pub fn fill(mut self, fill: MeterFill) -> Self {
        self.fill = fill;
        self
    }

    /// The travel in pixels. The default is 181.
    pub fn length(mut self, length: f32) -> Self {
        self.length = Some(length);
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: MeterOm) -> Self {
        self.om = om;
        self
    }

    /// Set the length of a meter that has none.
    pub(crate) fn length_or(mut self, length: f32) -> Self {
        self.length.get_or_insert(length);
        self
    }

    /// Whether to draw a scale beside a meter that does not say.
    pub(crate) fn scale_or(mut self, scale: bool) -> Self {
        self.om.scale.get_or_insert_with(|| scale.into());
        self
    }
}

impl Regions for Meter {
    type Reading = MeterReading;

    fn shell(&mut self) -> &mut Shell<MeterReading> {
        &mut self.shell
    }
}

impl Readout for Meter {}

impl RenderOnce for Meter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            value,
            min,
            max,
            orientation,
            fill,
            om,
            ..
        } = self;
        let rail = expect("Meter", pixels(self.length.unwrap_or(181.0), 24.0));
        let fraction = clamped_fraction(value, min, max);
        let reading = MeterReading {
            min,
            max,
            value,
            fraction,
            orientation,
            fill,
        };
        let position = move |value: f64| {
            (f64::from(rail - 1.0) * clamped_fraction(value, min, max)).round() as f32
        };
        let vertical = orientation.is_vertical();

        let peak = om.peak.map(position).map(|at| {
            let color = theme.tone(crate::MarkerShape::Peak.default_tone());
            if vertical {
                drawing(6.0, rail, move |pen, _| {
                    let top = (rail - 6.0 - at).clamp(0.0, rail - 10.0);
                    pen.art(0.0, top, &art::MARKER_PEAK, Turn::Quarter, color);
                })
            } else {
                drawing(rail, 6.0, move |pen, _| {
                    let left = (at - 5.0).clamp(0.0, rail - 10.0);
                    pen.art(left, 0.0, &art::MARKER_PEAK, Turn::Half, color);
                })
            }
        });

        let length = (f64::from(rail) * fraction).round() as f32;
        let threshold = om.threshold.map(|value| position(value).min(rail - 2.0));
        let (track, level, alarm) = (theme.line, theme.blue, theme.red);
        let (width, height) = if vertical { (10.0, rail) } else { (rail, 10.0) };
        let bar = drawing(width, height, move |pen, _| {
            // Lay a stretch of the travel out along its axis.
            let area = |start: f32, end: f32| {
                if vertical {
                    (0.0, rail - end, 10.0, end - start)
                } else {
                    (start, 0.0, end - start, 10.0)
                }
            };
            for (start, end) in segments(rail, fill) {
                let (x, y, width, height) = area(start, end);
                pen.rect(x, y, width, height, track);
                let (x, y, width, height) = area(start, end.min(length).max(start));
                pen.dither(x, y, width, height, 1.0, Cells::Even, level);
            }
            if let Some(at) = threshold {
                let (x, y, width, height) = area(at, at + 2.0);
                pen.rect(x, y, width, height, alarm);
            }
        });

        let scale = om.scale.unwrap_or_else(|| true.into()).render_with(
            &reading,
            || Scale::new(min, max).orientation(orientation),
            |scale| scale.length_or(rail).labels_or(false),
            window,
            cx,
        );

        let core = div().flex().items_center().gap(px(2.0));
        let core = if vertical { core } else { core.flex_col() };
        let core = core.children(peak).child(bar).children(scale);
        let announcement = Announcement::new(Role::Meter, "Level")
            .value(number::text(value))
            .range(value, min, max);
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}

/// The filled stretches of a track, as start and end pixels.
fn segments(rail: f32, fill: MeterFill) -> Vec<(f32, f32)> {
    match fill {
        MeterFill::Continuous => vec![(0.0, rail)],
        MeterFill::Segmented => (0..rail as usize)
            .step_by(9)
            .map(|start| (start as f32, (start as f32 + 8.0).min(rail)))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_leave_a_pixel_between_them() {
        assert_eq!(
            segments(20.0, MeterFill::Segmented),
            [(0.0, 8.0), (9.0, 17.0), (18.0, 20.0)]
        );
        assert_eq!(segments(20.0, MeterFill::Continuous), [(0.0, 20.0)]);
    }
}
