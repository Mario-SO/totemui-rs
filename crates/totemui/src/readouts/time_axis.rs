use std::time::SystemTime;

use gpui::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, px};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::number;
use crate::internal::part::Supplied;
use crate::internal::pixels::drawing;
use crate::internal::range::{expect, pixels};
use crate::internal::text::Text;
use crate::internal::timeline::duration_text;
use crate::readouts::Time;
use crate::theme::Theme;
use crate::types::Tone;

/// The ticks on a [`TimeAxis`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimeAxisTicks {
    /// A bare line.
    #[default]
    None,
    /// A tick at every quarter.
    Major,
}

/// What a [`TimeAxis`] shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeAxisReading {
    /// Seconds since the start.
    pub elapsed: f64,
    /// Seconds in view.
    pub span: f64,
    /// The ticks on the line.
    pub ticks: TimeAxisTicks,
}

/// The optional parts of a [`TimeAxis`]. All are off by default.
#[derive(Default)]
pub struct TimeAxisOm {
    clock: Supplied<TimeAxisReading, SystemTime>,
}

impl TimeAxisOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show a time of day, in UTC.
    pub fn clock(mut self, clock: impl Into<Supplied<TimeAxisReading, SystemTime>>) -> Self {
        self.clock = clock.into();
        self
    }
}

/// The elapsed time and the span of the plot below it.
///
/// ```
/// use std::time::SystemTime;
/// use totemui::{TimeAxis, TimeAxisOm, TimeAxisTicks};
///
/// let axis = TimeAxis::new(24, 60)
///     .ticks(TimeAxisTicks::Major)
///     .om(TimeAxisOm::new().clock(SystemTime::now()));
/// ```
///
/// # Panics
///
/// If the elapsed time or the length is not finite.
#[derive(IntoElement)]
pub struct TimeAxis {
    elapsed: f64,
    span: f64,
    ticks: TimeAxisTicks,
    length: f32,
    om: TimeAxisOm,
    shell: Shell<TimeAxisReading>,
}

impl TimeAxis {
    /// An axis over `span` seconds, `elapsed` seconds in.
    pub fn new(elapsed: impl Into<f64>, span: impl Into<f64>) -> Self {
        Self {
            elapsed: elapsed.into(),
            span: span.into(),
            ticks: TimeAxisTicks::None,
            length: 180.0,
            om: TimeAxisOm::new(),
            shell: Shell::default(),
        }
    }

    /// The ticks on the line.
    pub fn ticks(mut self, ticks: TimeAxisTicks) -> Self {
        self.ticks = ticks;
        self
    }

    /// The width in pixels. The default is 180.
    pub fn length(mut self, length: f32) -> Self {
        self.length = length;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: TimeAxisOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for TimeAxis {
    type Reading = TimeAxisReading;

    fn shell(&mut self) -> &mut Shell<TimeAxisReading> {
        &mut self.shell
    }
}

impl Readout for TimeAxis {}

impl RenderOnce for TimeAxis {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = TimeAxisReading {
            elapsed: self.elapsed,
            span: self.span,
            ticks: self.ticks,
        };
        let travel = expect("TimeAxis", pixels(self.length, 100.0));
        let elapsed = expect("TimeAxis", duration_text(self.elapsed));
        let span = format!("{}s", number::text(self.span));
        let announcement = Announcement::text(format!("{elapsed}, {span}"));

        let clock = |at: SystemTime| Time::clock(at).toned(Tone::Blue);
        let clock = self.om.clock.render(&reading, clock, window, cx);
        let color = theme.muted;
        let line = drawing(travel, 6.0, move |pen, _| {
            pen.rect(0.0, 4.0, travel, 2.0, color);
            if reading.ticks == TimeAxisTicks::Major {
                for quarter in 0..=4 {
                    let at = (quarter as f32 * (travel - 1.0) / 4.0).floor();
                    pen.rect(at, 0.0, 1.0, 4.0, color);
                }
            }
        });
        let core = div()
            .relative()
            .w(px(travel))
            .h(px(28.0))
            .child(
                div()
                    .absolute()
                    .top(px(7.0))
                    .left_0()
                    .min_w(px(43.0))
                    .pl(px(2.0))
                    .pr(px(1.0))
                    .bg(theme.paper)
                    .child(Text::new(elapsed).color(theme.ink)),
            )
            .children(clock.map(|clock| {
                div()
                    .absolute()
                    .top(px(6.0))
                    .left(px(58.0))
                    .flex()
                    .text_color(theme.blue)
                    .child(clock)
            }))
            .child(
                div()
                    .absolute()
                    .top(px(7.0))
                    .right_0()
                    .child(Text::new(span).color(theme.muted)),
            )
            .child(line.absolute().bottom_0().left_0());
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
