use std::rc::Rc;

use gpui::{App, IntoElement, ParentElement, RenderOnce, Role, Styled, Window, div, px};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::number;
use crate::internal::part::Part;
use crate::internal::pixels::drawing;
use crate::internal::range::{expect, from_fraction, pixels, require, to_fraction};
use crate::readouts::Scale;
use crate::theme::Theme;
use crate::types::{Curve, Interval, RangeError, Tone};

/// The strongest sample of a [`Spectrum`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpectrumPeak {
    /// Its level.
    pub value: f64,
    /// Where it sits in the range.
    pub at: f64,
}

/// What a [`Spectrum`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct SpectrumReading {
    /// The levels, evenly spaced across the range.
    pub samples: Rc<[f64]>,
    /// The level at the floor.
    pub min: f64,
    /// The level at the top.
    pub max: f64,
    /// What the first and last samples stand for.
    pub span: Interval,
    /// The strongest sample.
    pub peak: Option<SpectrumPeak>,
    /// The part of the range that is lit.
    pub band: Option<Interval>,
    /// The place the hairline marks.
    pub cursor: Option<f64>,
}

/// The optional parts of a [`Spectrum`]. All are off by default.
#[derive(Default)]
pub struct SpectrumOm {
    peaks: Option<Vec<f64>>,
    axis: Part<SpectrumReading, Scale>,
    waterfall: Vec<Rc<[f64]>>,
}

impl SpectrumOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Hold these levels above the bars, one for each sample.
    pub fn peaks(mut self, peaks: impl Into<Option<Vec<f64>>>) -> Self {
        self.peaks = peaks.into();
        self
    }

    /// Put a scale along the range.
    pub fn axis(mut self, axis: impl Into<Part<SpectrumReading, Scale>>) -> Self {
        self.axis = axis.into();
        self
    }

    /// Let earlier spectra fall away below the bars, newest first. Each adds 2 pixels.
    pub fn waterfall<S: Into<Rc<[f64]>>>(mut self, spectra: impl IntoIterator<Item = S>) -> Self {
        self.waterfall = spectra.into_iter().map(Into::into).collect();
        self
    }
}

/// Levels across a range, such as the frequencies in a sound.
///
/// ```
/// use totemui::{Curve, Interval, Spectrum, SpectrumOm};
///
/// let spectrum = Spectrum::new([12.0, 48.0, 90.0, 30.0])
///     .span((20.0, 20_000.0))
///     .curve(Curve::Log)
///     .band(Interval::new(400.0, 4000.0))
///     .cursor(1000.0)
///     .om(SpectrumOm::new().peaks(vec![20.0, 60.0, 90.0, 40.0]).axis(true));
/// ```
///
/// # Panics
///
/// If the levels or the span do not increase or are not finite, or if a [`Curve::Log`] starts at
/// zero or below.
#[derive(IntoElement)]
pub struct Spectrum {
    samples: Rc<[f64]>,
    min: f64,
    max: f64,
    span: Option<Interval>,
    curve: Curve,
    band: Option<Interval>,
    cursor: Option<f64>,
    width: f32,
    height: f32,
    tone: Tone,
    om: SpectrumOm,
    shell: Shell<SpectrumReading>,
}

impl Spectrum {
    /// A spectrum of levels from 0 to 100, spaced by their index.
    pub fn new(samples: impl Into<Rc<[f64]>>) -> Self {
        Self {
            samples: samples.into(),
            min: 0.0,
            max: 100.0,
            span: None,
            curve: Curve::Linear,
            band: None,
            cursor: None,
            width: 165.0,
            height: 47.0,
            tone: Tone::Pink,
            om: SpectrumOm::new(),
            shell: Shell::default(),
        }
    }

    /// The levels at the floor and at the top.
    pub fn range(mut self, min: impl Into<f64>, max: impl Into<f64>) -> Self {
        (self.min, self.max) = (min.into(), max.into());
        self
    }

    /// What the first and last samples stand for, such as frequencies.
    pub fn span(mut self, span: impl Into<Interval>) -> Self {
        self.span = Some(span.into());
        self
    }

    /// How the span spreads across the plot.
    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }

    /// The part of the span to light. The rest dims.
    pub fn band(mut self, band: impl Into<Option<Interval>>) -> Self {
        self.band = band.into();
        self
    }

    /// Mark one place in the span with a hairline.
    pub fn cursor(mut self, cursor: impl Into<Option<f64>>) -> Self {
        self.cursor = cursor.into();
        self
    }

    /// The width in pixels. The default is 165.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The height of the bars in pixels. The default is 47.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// The color of the bars. The default is pink.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: SpectrumOm) -> Self {
        self.om = om;
        self
    }
}

/// The columns of the plot.
#[derive(Clone, Copy)]
struct Plan {
    count: usize,
    columns: usize,
    /// The width of a bar and the gap after it.
    pitch: f32,
    min: f64,
    max: f64,
    span: Interval,
    curve: Curve,
}

impl Plan {
    /// The width the bars take up, which leaves out the gap after the last.
    fn drawn(self) -> f32 {
        self.columns as f32 * self.pitch - 1.0
    }

    /// The pixel for a place in the span.
    fn pixel(self, at: f64) -> Result<f32, RangeError> {
        let Interval { start, end } = self.span;
        // Below zero there is no logarithm, and nothing is further left than the start.
        let fraction = to_fraction(at.max(start), start, end, self.curve)?;
        Ok((fraction.clamp(0.0, 1.0) * f64::from(self.drawn() - 1.0)).round() as f32)
    }

    /// The samples nearest to each column. Narrow plots keep the loudest of several.
    fn bins(self) -> Result<Vec<(usize, usize)>, RangeError> {
        let Interval { start, end } = self.span;
        // Reject a curve that cannot start here, even if no column needs it.
        from_fraction(0.0, start, end, self.curve)?;
        let edge = |column: usize| -> Result<usize, RangeError> {
            if self.count == self.columns {
                return Ok(column);
            }
            let fraction = column as f64 / self.columns as f64;
            let at = from_fraction(fraction, start, end, self.curve)?;
            let room = self.count.saturating_sub(1) as f64;
            Ok(((at - start) / (end - start) * room).round() as usize)
        };
        (0..self.columns)
            .map(|column| {
                let first = edge(column)?;
                Ok((first, edge(column + 1)?.max(first + 1)))
            })
            .collect()
    }

    /// The level of each column, from 0 to 1.
    fn levels(self, bins: &[(usize, usize)], samples: &[f64]) -> Vec<f64> {
        let level = |(from, to): &(usize, usize)| {
            let near = samples.iter().take(*to).skip(*from);
            near.filter(|sample| sample.is_finite())
                .map(|sample| (sample - self.min) / (self.max - self.min))
                .fold(0.0, f64::max)
                .min(1.0)
        };
        bins.iter().map(level).collect()
    }
}

/// How many shades the waterfall has: muted, blue and paper.
const SHADES: usize = 3;

/// The shade of a level, counting from 1. Zero leaves no trace.
fn shade(level: f64) -> usize {
    ((level * (SHADES as f64 + 1.4)) as usize).min(SHADES)
}

const ROW: f32 = 2.0;

fn loudest(samples: &[f64], span: Interval) -> Option<SpectrumPeak> {
    let mut loudest: Option<(usize, f64)> = None;
    for (index, &value) in samples.iter().enumerate() {
        if value.is_finite() && loudest.is_none_or(|(_, most)| value > most) {
            loudest = Some((index, value));
        }
    }
    let room = samples.len().saturating_sub(1).max(1) as f64;
    loudest.map(|(index, value)| SpectrumPeak {
        value,
        at: span.start + (span.end - span.start) * index as f64 / room,
    })
}

impl Regions for Spectrum {
    type Reading = SpectrumReading;

    fn shell(&mut self) -> &mut Shell<SpectrumReading> {
        &mut self.shell
    }
}

impl Readout for Spectrum {}

impl RenderOnce for Spectrum {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            samples,
            min,
            max,
            curve,
            band,
            cursor,
            om,
            ..
        } = self;
        let last = samples.len().saturating_sub(1).max(1) as f64;
        let span = self.span.unwrap_or(Interval::new(0.0, last));
        let finite = [min, max, span.start, span.end]
            .into_iter()
            .all(f64::is_finite);
        require(
            "Spectrum",
            finite && min < max && span.start < span.end,
            "Expected finite levels with min < max and an increasing span",
        );
        let width = expect("Spectrum", pixels(self.width, 16.0));
        let height = expect("Spectrum", pixels(self.height, 12.0));
        let pitch = (width / samples.len().max(1) as f32).floor().max(2.0);
        let plan = Plan {
            count: samples.len(),
            columns: (width / pitch).floor() as usize,
            pitch,
            min,
            max,
            span,
            curve,
        };
        let bins = expect("Spectrum", plan.bins());
        let place = |at| expect("Spectrum", plan.pixel(at));
        let lit = band.map(|band| (place(band.start), place(band.end)));
        let hairline = cursor
            .filter(|at| (span.start..=span.end).contains(at))
            .map(place);
        let levels = plan.levels(&bins, &samples);
        let peaks = om.peaks.map(|peaks| plan.levels(&bins, &peaks));
        let waterfall: Vec<Vec<usize>> = om
            .waterfall
            .iter()
            .map(|row| plan.levels(&bins, row).into_iter().map(shade).collect())
            .collect();
        let reading = SpectrumReading {
            peak: loudest(&samples, span),
            samples,
            min,
            max,
            span,
            band,
            cursor,
        };

        let depth = if waterfall.is_empty() {
            height
        } else {
            height + 2.0 + waterfall.len() as f32 * ROW
        };
        let drawn = plan.drawn();
        let bars = theme.tone(self.tone);
        let plot = drawing(width, depth, move |pen, _| {
            let top = |level: f64| {
                let bar = (level * f64::from(height - 2.0)).round().max(1.0);
                height - bar as f32
            };
            if let Some((start, end)) = lit {
                let wide = (end - start + 1.0).max(0.0);
                pen.rect(start, 0.0, wide, height, theme.panel);
            }
            pen.rect(0.0, height - 1.0, drawn, 1.0, theme.line);
            for (column, level) in levels.into_iter().enumerate() {
                let x = column as f32 * pitch;
                let inside = lit.is_none_or(|(start, end)| x + pitch - 1.0 > start && x <= end);
                let color = if inside { bars } else { theme.muted };
                let top = top(level);
                pen.rect(x, top, pitch - 1.0, height - top, color);
            }
            for (column, level) in peaks.into_iter().flatten().enumerate() {
                let y = (top(level) - 2.0).max(0.0);
                pen.rect(column as f32 * pitch, y, pitch - 1.0, 1.0, theme.paper);
            }
            // One pixel of ink between rows gives the trace its scan lines.
            let shades = [theme.muted, theme.blue, theme.paper];
            for (row, cells) in waterfall.into_iter().enumerate() {
                let y = height + 2.0 + row as f32 * ROW;
                let mut x = 0.0;
                for run in cells.chunk_by(|a, b| a == b) {
                    let wide = run.len() as f32 * pitch;
                    if let Some(color) = run[0].checked_sub(1).map(|shade| shades[shade]) {
                        pen.rect(x, y, wide - 1.0, 1.0, color);
                    }
                    x += wide;
                }
            }
            if let Some(x) = hairline {
                pen.rect(x, 0.0, 1.0, depth, theme.green);
            }
        });

        let axis = om.axis.render_with(
            &reading,
            || Scale::new(span.start, span.end).curve(curve),
            |scale| scale.length_or(drawn),
            window,
            cx,
        );
        let short = |value: f64| number::text((value * 100.0).round() / 100.0);
        let summary = match reading.peak {
            Some(SpectrumPeak { value, at }) => {
                format!("Spectrum, peak {} at {}", short(value), short(at))
            }
            None => "Spectrum, no samples".into(),
        };
        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.0))
            .w(px(width))
            .child(plot)
            .children(axis);
        let announcement = Announcement::new(Role::Image, summary);
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(count: usize, columns: usize, curve: Curve) -> Plan {
        Plan {
            count,
            columns,
            pitch: 2.0,
            min: 0.0,
            max: 100.0,
            span: Interval::new(1.0, 100.0),
            curve,
        }
    }

    #[test]
    fn narrow_plots_keep_the_loudest() {
        let plan = plan(9, 2, Curve::Linear);
        let bins = plan.bins().unwrap();
        assert_eq!(bins, [(0, 4), (4, 8)]);
        let samples = [0.0, 80.0, f64::NAN, 10.0, 0.0, 0.0, 0.0, 200.0, 0.0];
        assert_eq!(plan.levels(&bins, &samples), [0.8, 1.0]);
    }

    #[test]
    fn matching_plots_keep_every_sample() {
        let bins = plan(4, 4, Curve::Log).bins().unwrap();
        assert_eq!(bins, [(0, 1), (1, 2), (2, 3), (3, 4)]);
    }

    #[test]
    fn a_log_curve_gives_each_octave_equal_room() {
        let plan = plan(100, 51, Curve::Log);
        assert_eq!(plan.pixel(10.0), Ok(50.0));
        assert_eq!(plan.pixel(-3.0), Ok(0.0));
        let bins = plan.bins().unwrap();
        assert_eq!(bins[0], (0, 1));
        assert!(bins[50].1 - bins[50].0 > 5);
    }

    #[test]
    fn faint_levels_leave_no_trace() {
        assert_eq!([0.0, 0.2, 0.3, 0.5, 0.9].map(shade), [0, 0, 1, 2, 3]);
    }

    #[test]
    fn finds_the_first_of_equal_peaks() {
        let span = Interval::new(0.0, 300.0);
        let peak = loudest(&[f64::NAN, 90.0, 90.0, 1.0], span);
        assert_eq!(
            peak,
            Some(SpectrumPeak {
                value: 90.0,
                at: 100.0
            })
        );
        assert_eq!(loudest(&[], span), None);
    }
}
