use std::rc::Rc;

use gpui::{App, Div, Hsla, IntoElement, ParentElement, RenderOnce, Role, Styled, Window, div, px};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::number;
use crate::internal::part::{Part, Supplied};
use crate::internal::pixels::{Cells, Pen, drawing};
use crate::internal::range::{expect, pixels};
use crate::internal::trace::{Plot, Sample, project};
use crate::readouts::{Label, Treatment, Value};
use crate::theme::Theme;
use crate::types::{Face, Tone};

/// What a [`Sparkline`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct SparklineReading {
    /// Every sample, oldest first.
    pub samples: Rc<[f64]>,
    /// How they join up.
    pub plot: Plot,
    /// The value at the bottom.
    pub min: f64,
    /// The value at the top.
    pub max: f64,
    /// The last finite sample.
    pub latest: Option<f64>,
    /// The lowest finite sample.
    pub low: Option<f64>,
    /// The highest finite sample.
    pub high: Option<f64>,
}

/// The optional parts of a [`Sparkline`]. It shows its latest value unless told otherwise.
#[derive(Default)]
pub struct SparklineOm {
    window: Supplied<SparklineReading, Label>,
    latest: Option<Part<SparklineReading, Value>>,
    extrema: Part<SparklineReading, Div>,
}

impl SparklineOm {
    /// The latest value and nothing else.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().latest(false)
    }

    /// Say how much time the plot covers, such as `"60s"`.
    pub fn window(mut self, window: impl Into<Supplied<SparklineReading, Label>>) -> Self {
        self.window = window.into();
        self
    }

    /// Show the last sample as a number.
    pub fn latest(mut self, latest: impl Into<Part<SparklineReading, Value>>) -> Self {
        self.latest = Some(latest.into());
        self
    }

    /// Mark the lowest and highest samples, and show them as numbers in a row.
    pub fn extrema(mut self, extrema: impl Into<Part<SparklineReading, Div>>) -> Self {
        self.extrema = extrema.into();
        self
    }
}

/// The recent history of a value.
///
/// Samples that are not finite leave a gap.
///
/// ```
/// use totemui::{Plot, Sparkline, SparklineOm};
///
/// let history = Sparkline::new([12.0, 40.0, 33.0, 71.0])
///     .plot(Plot::Filled)
///     .om(SparklineOm::new().window("60s").extrema(true));
/// ```
///
/// # Panics
///
/// If the size is not finite, or the range is empty.
#[derive(IntoElement)]
pub struct Sparkline {
    samples: Rc<[f64]>,
    plot: Option<Plot>,
    min: f64,
    max: f64,
    width: Option<f32>,
    height: f32,
    om: SparklineOm,
    shell: Shell<SparklineReading>,
}

impl Sparkline {
    /// Plot `samples`, oldest first, from 0 to 100.
    pub fn new(samples: impl Into<Rc<[f64]>>) -> Self {
        Self {
            samples: samples.into(),
            plot: None,
            min: 0.0,
            max: 100.0,
            width: None,
            height: 47.0,
            om: SparklineOm::new(),
            shell: Shell::default(),
        }
    }

    /// How the samples join up.
    pub fn plot(mut self, plot: Plot) -> Self {
        self.plot = Some(plot);
        self
    }

    /// The values at the bottom and at the top.
    pub fn range(mut self, min: impl Into<f64>, max: impl Into<f64>) -> Self {
        (self.min, self.max) = (min.into(), max.into());
        self
    }

    /// The width in pixels. The default is 165.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The height of the plot in pixels. The default is 47.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: SparklineOm) -> Self {
        self.om = om;
        self
    }

    /// Set the width of a sparkline that has none.
    pub(crate) fn width_or(mut self, width: f32) -> Self {
        self.width.get_or_insert(width);
        self
    }

    /// Set the plot of a sparkline that has none.
    pub(crate) fn plot_or(mut self, plot: Plot) -> Self {
        self.plot.get_or_insert(plot);
        self
    }

    /// Whether to show the latest value of a sparkline that does not say.
    pub(crate) fn latest_or(mut self, latest: bool) -> Self {
        self.om.latest.get_or_insert_with(|| latest.into());
        self
    }
}

fn face(plot: Plot) -> Face {
    match plot {
        Plot::Line => Face::Blue,
        Plot::Stepped => Face::Green,
        Plot::Bars => Face::Pink,
        Plot::Filled => Face::Red,
    }
}

impl Regions for Sparkline {
    type Reading = SparklineReading;

    fn shell(&mut self) -> &mut Shell<SparklineReading> {
        &mut self.shell
    }
}

impl Readout for Sparkline {}

impl RenderOnce for Sparkline {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let plot = self.plot.unwrap_or_default();
        let width = expect("Sparkline", pixels(self.width.unwrap_or(165.0), 16.0));
        let height = expect("Sparkline", pixels(self.height, 12.0));
        let trace = expect(
            "Sparkline",
            project(
                &self.samples,
                plot,
                self.min,
                self.max,
                width as i32,
                height as i32,
            ),
        );
        let value = |sample: Option<Sample>| sample.map(|sample| sample.value);
        let reading = SparklineReading {
            samples: self.samples,
            plot,
            min: self.min,
            max: self.max,
            latest: value(trace.latest),
            low: value(trace.low),
            high: value(trace.high),
        };
        let ends = trace.low.zip(trace.high);
        let summary = match (ends, trace.latest) {
            (Some((low, high)), Some(latest)) => format!(
                "{} samples, low {}, high {}, latest {}",
                trace.count,
                number::text(low.value),
                number::text(high.value),
                number::text(latest.value)
            ),
            _ => "No samples".into(),
        };

        let row = || div().flex().items_center().gap(px(4.0)).pt(px(6.0));
        let muted = |label: Label| label.tone_or(Tone::Muted).inside();
        let span = self.om.window.render(&reading, muted, window, cx);
        let marked = self.om.extrema.is_on();
        let extrema = ends.and_then(|(low, high)| {
            let end = |name, tone, sample: Sample| {
                [
                    Label::new(name).tone(tone).inside().into_any_element(),
                    Value::new(sample.value)
                        .treatment(Treatment::Plain)
                        .into_any_element(),
                ]
            };
            let numbers = || {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .children(end("L", Tone::Pink, low))
                    .children(end("H", Tone::Green, high))
            };
            self.om.extrema.render(&reading, numbers, window, cx)
        });
        let latest = reading.latest.and_then(|latest| {
            let part = self.om.latest.unwrap_or_else(|| true.into());
            part.render(&reading, || Value::new(latest), window, cx)
        });

        let gap = theme.gap;
        let graph = drawing(width, height, move |pen, _| {
            let axis = ((height - 1.0) / 2.0).floor();
            pen.dots(0.0, axis, width, 4, theme.line);
            let color = theme.face(face(plot));
            for column in &trace.columns {
                let (x, top) = (column.x as f32, column.top as f32);
                if let Some(fill) = column.fill {
                    let depth = height - 1.0 - fill as f32;
                    let shade = theme.red.opacity(0.56);
                    pen.dither(x, fill as f32, 1.0, depth, 1.0, Cells::Even, shade);
                }
                pen.rect(x, top, 1.0, column.bottom as f32 - top, color);
            }
            if let Some(latest) = trace.latest {
                point(pen, latest, 1, theme.paper);
            }
            if marked && let Some((low, high)) = ends {
                for (sample, color) in [(low, theme.pink), (high, theme.green)] {
                    point(pen, sample, 2, theme.ink);
                    point(pen, sample, 1, color);
                }
            }
        });
        let core = div()
            .flex()
            .flex_wrap()
            .justify_end()
            .w(px(width))
            .gap_x(gap)
            .child(graph)
            .children(
                [span, extrema, latest]
                    .map(|part| part.map(|part| row().child(part)))
                    .into_iter()
                    .flatten(),
            );
        self.shell.announce(
            &reading,
            Announcement::new(Role::Image, summary),
            core,
            window,
            cx,
        )
    }
}

/// A square around a sample that reaches `reach` pixels each way.
fn point(pen: &mut Pen, sample: Sample, reach: i32, color: Hsla) {
    let size = (2 * reach + 1) as f32;
    let (x, y) = (sample.x - reach, sample.y - reach);
    pen.rect(x as f32, y as f32, size, size, color);
}
