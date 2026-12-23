use std::rc::Rc;

use gpui::{
    App, Hsla, IntoElement, ParentElement, RenderOnce, ShapedLine, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::frame::{Announcement, LINE_HEIGHT, Readout, Regions, Shell};
use crate::internal::number;
use crate::internal::pixels::drawing;
use crate::internal::range::{expect, from_fraction, pixels, to_fraction};
use crate::internal::text::{TRACKING, shape_plain, tracked_width};
use crate::theme::Theme;
use crate::types::{Curve, Orientation, RangeError};

/// What a [`Scale`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ScaleReading {
    /// The value at the low end.
    pub min: f64,
    /// The value at the high end.
    pub max: f64,
    /// The direction of travel.
    pub orientation: Orientation,
    /// The values with a tick, in order.
    pub ticks: Vec<f64>,
}

/// The optional parts of a [`Scale`].
#[derive(Clone, Copy, Debug)]
pub struct ScaleOm {
    limits: bool,
    labels: Option<bool>,
    divisions: bool,
}

impl Default for ScaleOm {
    fn default() -> Self {
        Self {
            limits: true,
            labels: None,
            divisions: false,
        }
    }
}

impl ScaleOm {
    /// Numbers on every tick.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ticks alone.
    pub fn none() -> Self {
        Self::default().limits(false).labels(false)
    }

    /// Number both ends.
    pub fn limits(mut self, limits: bool) -> Self {
        self.limits = limits;
        self
    }

    /// Number the ticks between the ends. A [`Meter`](crate::Meter) leaves them out unless told.
    pub fn labels(mut self, labels: bool) -> Self {
        self.labels = Some(labels);
        self
    }

    /// Halve the space between ticks with shorter ones.
    pub fn divisions(mut self, divisions: bool) -> Self {
        self.divisions = divisions;
        self
    }
}

/// A ruler for the travel beside it.
///
/// ```
/// use totemui::{Curve, Scale};
///
/// let scale = Scale::new(20, 20_000)
///     .curve(Curve::Log)
///     .format(|hz| if hz < 1000.0 { hz.to_string() } else { format!("{}K", hz / 1000.0) });
/// ```
///
/// # Panics
///
/// If the length is not finite, or if a [`Curve::Log`] starts at zero or below.
#[derive(IntoElement)]
pub struct Scale {
    min: f64,
    max: f64,
    orientation: Orientation,
    ticks: Option<Vec<f64>>,
    curve: Curve,
    length: Option<f32>,
    format: number::Format,
    om: ScaleOm,
    shell: Shell<ScaleReading>,
}

impl Scale {
    /// A scale from `min` to `max` with a tick at every quarter.
    pub fn new(min: impl Into<f64>, max: impl Into<f64>) -> Self {
        Self {
            min: min.into(),
            max: max.into(),
            orientation: Orientation::Horizontal,
            ticks: None,
            curve: Curve::Linear,
            length: None,
            format: Rc::new(number::text),
            om: ScaleOm::new(),
            shell: Shell::default(),
        }
    }

    /// The direction of travel.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// The values to mark. Those outside the scale are left out.
    pub fn ticks(mut self, ticks: impl IntoIterator<Item = f64>) -> Self {
        self.ticks = Some(ticks.into_iter().collect());
        self
    }

    /// The spacing of the values. A log scale ticks every power of ten.
    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }

    /// The travel in pixels. The default is 181.
    pub fn length(mut self, length: f32) -> Self {
        self.length = Some(length);
        self
    }

    /// Turn a tick's value into text.
    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: ScaleOm) -> Self {
        self.om = om;
        self
    }

    /// Set the length of a scale that has none.
    pub(crate) fn length_or(mut self, length: f32) -> Self {
        self.length.get_or_insert(length);
        self
    }

    /// Whether to number the ticks of a scale that does not say.
    pub(crate) fn labels_or(mut self, labels: bool) -> Self {
        self.om.labels.get_or_insert(labels);
        self
    }

    fn values(&self) -> Result<Vec<f64>, RangeError> {
        let (min, max) = (self.min, self.max);
        if let Some(ticks) = &self.ticks {
            let mut values: Vec<f64> = ticks
                .iter()
                .copied()
                .filter(|value| (min..=max).contains(value))
                .collect();
            values.sort_by(f64::total_cmp);
            values.dedup();
            return Ok(values);
        }
        if self.curve == Curve::Linear {
            return [0.0, 0.25, 0.5, 0.75, 1.0]
                .into_iter()
                .map(|fraction| from_fraction(fraction, min, max, Curve::Linear))
                .collect();
        }
        // Fails for a minimum of zero or less, which has no logarithm.
        to_fraction(min, min, max, Curve::Log)?;
        let mut values = vec![min];
        let mut exponent = (min.log10() - 1e-9).ceil() as i32;
        while 10f64.powi(exponent) < max {
            let decade = 10f64.powi(exponent);
            // Leave room for the numbers at each end.
            let place = to_fraction(decade, min, max, Curve::Log)?;
            if place > 0.12 && place < 0.88 {
                values.push(decade);
            }
            exponent += 1;
        }
        values.push(max);
        Ok(values)
    }
}

/// Half way between two ticks. Halves of a pixel snap away from the center, which keeps the scale
/// symmetric.
fn division(a: f32, b: f32, center: f32) -> f32 {
    let midpoint = (a + b) / 2.0;
    if midpoint < center {
        midpoint.floor()
    } else {
        midpoint.ceil()
    }
}

/// A tick's text, and where it goes.
struct Number {
    line: ShapedLine,
    /// Pixels from the low end of the travel.
    at: f32,
    place: Place,
    color: Hsla,
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Low,
    Between,
    High,
}

impl Number {
    fn width(&self) -> f32 {
        tracked_width(&self.line, TRACKING).into()
    }

    /// The left edge of the text under a horizontal ruler.
    fn left(&self, rail: f32) -> f32 {
        match self.place {
            Place::Low => self.at,
            // Center on the one-pixel tick.
            Place::Between => self.at + 0.5 - self.width() / 2.0,
            // The space after the last glyph hangs past the ruler.
            Place::High => rail + 1.0 - self.width(),
        }
    }

    /// The top edge of the text beside a vertical ruler, kept level with it.
    fn top(&self, rail: f32) -> f32 {
        let room = rail - LINE_HEIGHT;
        room - (self.at - 6.0).clamp(0.0, room)
    }
}

impl Regions for Scale {
    type Reading = ScaleReading;

    fn shell(&mut self) -> &mut Shell<ScaleReading> {
        &mut self.shell
    }
}

impl Readout for Scale {}

impl RenderOnce for Scale {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let values = expect("Scale", self.values());
        let rail = expect("Scale", pixels(self.length.unwrap_or(181.0), 24.0));
        let travel = rail - 1.0;
        let positions: Vec<f32> = values
            .iter()
            .map(|&value| {
                let fraction = to_fraction(value, self.min, self.max, self.curve);
                (f64::from(travel) * expect("Scale", fraction)).round() as f32
            })
            .collect();

        let labels = self.om.labels.unwrap_or(true);
        let mut numbers = Vec::new();
        for (&value, &at) in values.iter().zip(&positions) {
            let place = if value == self.max {
                Place::High
            } else if value == self.min {
                Place::Low
            } else {
                Place::Between
            };
            let shown = if place == Place::Between {
                labels
            } else {
                self.om.limits
            };
            if shown {
                let middle = at == (travel / 2.0).round();
                numbers.push(Number {
                    line: shape_plain((self.format)(value), &theme, window),
                    at,
                    place,
                    color: if middle { theme.blue } else { theme.muted },
                });
            }
        }
        let divisions: Vec<f32> = if self.om.divisions {
            positions
                .windows(2)
                .map(|pair| division(pair[0], pair[1], travel / 2.0))
                .collect()
        } else {
            Vec::new()
        };

        let vertical = self.orientation.is_vertical();
        let numbered = labels || self.om.limits;
        let color = theme.muted;
        let core = if vertical {
            let ruler = drawing(6.0, rail, move |pen, _| {
                pen.rect(4.0, 0.0, 2.0, rail, color);
                for at in positions {
                    pen.rect(0.0, travel - at, 4.0, 1.0, color);
                }
                for at in divisions {
                    pen.rect(2.0, travel - at, 2.0, 1.0, color);
                }
            });
            let width = numbers.iter().map(Number::width).fold(24.0, f32::max);
            div()
                .flex()
                .gap(px(3.0))
                .child(ruler)
                .when(numbered, |core| {
                    core.child(drawing(width, rail, move |pen, _| {
                        for number in numbers {
                            pen.text(&number.line, 0.0, number.top(rail) + 1.0, number.color);
                        }
                    }))
                })
        } else {
            let ruler = drawing(rail, 6.0, move |pen, _| {
                pen.rect(0.0, 4.0, rail, 2.0, color);
                for at in positions {
                    pen.rect(at, 0.0, 1.0, 4.0, color);
                }
                for at in divisions {
                    pen.rect(at, 2.0, 1.0, 2.0, color);
                }
            });
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(ruler)
                .when(numbered, |core| {
                    core.child(drawing(rail, LINE_HEIGHT, move |pen, _| {
                        for number in numbers {
                            pen.text(&number.line, number.left(rail), 1.0, number.color);
                        }
                    }))
                })
        };

        let announcement = Announcement::text(format!(
            "{} to {}",
            (self.format)(self.min),
            (self.format)(self.max)
        ));
        let reading = ScaleReading {
            min: self.min,
            max: self.max,
            orientation: self.orientation,
            ticks: values,
        };
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_every_quarter() {
        let values = Scale::new(0, 60).values().unwrap();
        assert_eq!(values, [0.0, 15.0, 30.0, 45.0, 60.0]);
    }

    #[test]
    fn ticks_every_decade_with_room_at_the_ends() {
        let values = Scale::new(20, 20_000).curve(Curve::Log).values().unwrap();
        assert_eq!(values, [20.0, 100.0, 1000.0, 20_000.0]);
        assert!(Scale::new(0, 10).curve(Curve::Log).values().is_err());
    }

    #[test]
    fn sorts_and_filters_custom_ticks() {
        let scale = Scale::new(0, 10).ticks([9.0, 2.0, 2.0, 40.0]);
        assert_eq!(scale.values().unwrap(), [2.0, 9.0]);
    }

    #[test]
    fn divisions_mirror_around_the_center() {
        assert_eq!(division(0.0, 45.0, 90.0), 22.0);
        assert_eq!(division(135.0, 180.0, 90.0), 158.0);
    }
}
