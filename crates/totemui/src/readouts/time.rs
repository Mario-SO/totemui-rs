use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{
    App, Div, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::art;
use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::number;
use crate::internal::part::Part;
use crate::internal::pixels::Glyph;
use crate::internal::range::expect;
use crate::internal::text::Text;
use crate::internal::timeline::duration_text;
use crate::readouts::Label;
use crate::theme::Theme;
use crate::types::{RangeError, Tone};

/// An instant, or a duration in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TimeInput {
    /// The time of day, in UTC.
    Clock(SystemTime),
    /// How long ago something happened.
    Relative(f64),
    /// How long something has been running.
    Elapsed(f64),
    /// How long something has left.
    Remaining(f64),
}

impl TimeInput {
    fn caption(self) -> &'static str {
        match self {
            Self::Clock(_) => "AT",
            Self::Relative(_) => "SENT",
            Self::Elapsed(_) => "RUN",
            Self::Remaining(_) => "LEFT",
        }
    }
}

/// What a [`Time`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct TimeReading {
    /// The instant or duration.
    pub input: TimeInput,
    /// Whole seconds as text.
    pub text: SharedString,
    /// The rest, as a point and two digits. It is cut off, not rounded.
    pub fraction: SharedString,
}

/// The optional parts of a [`Time`]. All are off by default.
#[derive(Default)]
pub struct TimeOm {
    label: Part<TimeReading, Label>,
    fraction: Part<TimeReading, Div>,
}

impl TimeOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Say what the time measures. `true` picks a word that fits.
    pub fn label(mut self, label: impl Into<Part<TimeReading, Label>>) -> Self {
        self.label = label.into();
        self
    }

    /// Show hundredths of a second.
    pub fn fraction(mut self, fraction: impl Into<Part<TimeReading, Div>>) -> Self {
        self.fraction = fraction.into();
        self
    }
}

/// A time of day or a duration.
///
/// ```
/// use std::time::SystemTime;
/// use totemui::{Time, TimeOm};
///
/// let now = Time::clock(SystemTime::now());
/// let left = Time::remaining(84.5).om(TimeOm::new().label("ENDS").fraction(true));
/// ```
///
/// # Panics
///
/// If a duration is not finite.
#[derive(IntoElement)]
pub struct Time {
    input: TimeInput,
    tone: Option<Tone>,
    advances: bool,
    om: TimeOm,
    shell: Shell<TimeReading>,
}

impl Time {
    /// Any instant or duration.
    pub fn new(input: TimeInput) -> Self {
        Self {
            input,
            tone: None,
            advances: true,
            om: TimeOm::new(),
            shell: Shell::default(),
        }
    }

    /// The time of day, in UTC.
    pub fn clock(at: SystemTime) -> Self {
        Self::new(TimeInput::Clock(at))
    }

    /// How many seconds ago something happened.
    pub fn relative(seconds: impl Into<f64>) -> Self {
        Self::new(TimeInput::Relative(seconds.into()))
    }

    /// How many seconds something has been running.
    pub fn elapsed(seconds: impl Into<f64>) -> Self {
        Self::new(TimeInput::Elapsed(seconds.into()))
    }

    /// How many seconds something has left.
    pub fn remaining(seconds: impl Into<f64>) -> Self {
        Self::new(TimeInput::Remaining(seconds.into()))
    }

    /// Set the optional parts.
    pub fn om(mut self, om: TimeOm) -> Self {
        self.om = om;
        self
    }

    /// Leave out the sign that an elapsed time is running.
    pub(crate) fn still(mut self) -> Self {
        self.advances = false;
        self
    }

    /// Set the color of the digits.
    pub(crate) fn toned(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }
}

const DAY: i128 = 24 * 60 * 60 * 1000;

fn milliseconds(at: SystemTime) -> i128 {
    match at.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_millis() as i128,
        // Round toward the past, so that the clock never runs backwards.
        Err(before) => -(before.duration().as_nanos().div_ceil(1_000_000) as i128),
    }
}

fn read(input: TimeInput) -> Result<TimeReading, RangeError> {
    let (text, fraction) = match input {
        TimeInput::Clock(at) => {
            let time = milliseconds(at).rem_euclid(DAY);
            let (seconds, rest) = (time / 1000, time % 1000);
            let text = format!(
                "{:02}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            );
            (text, format!(".{:02}", rest / 10))
        }
        TimeInput::Relative(seconds)
        | TimeInput::Elapsed(seconds)
        | TimeInput::Remaining(seconds) => {
            let text = duration_text(seconds)?;
            let text = match input {
                TimeInput::Relative(_) => number::text(seconds.abs().floor()),
                TimeInput::Remaining(_) => format!("-{text}"),
                _ => text,
            };
            (text, hundredths(seconds.abs()))
        }
    };
    Ok(TimeReading {
        input,
        text: text.into(),
        fraction: fraction.into(),
    })
}

/// Cut decimal digits off rather than do arithmetic, which would lose one at values like 0.29.
fn hundredths(seconds: f64) -> String {
    let text = number::text(seconds);
    let digits = match text.split_once('.') {
        Some((_, digits)) if seconds >= 0.01 => &digits[..digits.len().min(2)],
        _ => "",
    };
    format!(".{digits:0<2}")
}

impl Regions for Time {
    type Reading = TimeReading;

    fn shell(&mut self) -> &mut Shell<TimeReading> {
        &mut self.shell
    }
}

impl Readout for Time {}

impl RenderOnce for Time {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = expect("Time", read(self.input));
        let input = self.input;
        let advances = self.advances && matches!(input, TimeInput::Elapsed(_));
        let relative = matches!(input, TimeInput::Relative(_));
        let announcement = Announcement {
            role: Role::Time,
            ..Announcement::text(if relative {
                format!("{} seconds ago", reading.text)
            } else {
                reading.text.to_string()
            })
        };

        let label = self.om.label.render_with(
            &reading,
            || Label::new(input.caption()),
            |label| label.tone_or(Tone::Muted).inside(),
            window,
            cx,
        );
        let digits = Text::new(reading.fraction.clone()).lowered();
        let fraction = self.om.fraction.render(
            &reading,
            || div().text_color(theme.muted).child(digits),
            window,
            cx,
        );
        let core = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .children(label)
            .child(
                div()
                    .flex()
                    .items_center()
                    .when(advances, |row| {
                        row.child(Glyph::new(&art::ADVANCE).color(theme.green))
                    })
                    .child(Text::new(reading.text.clone()).lowered().color(
                        match (self.tone, input) {
                            (Some(tone), _) => theme.tone(tone),
                            (None, TimeInput::Remaining(_)) => theme.red,
                            (None, _) => theme.paper,
                        },
                    ))
                    .children(fraction)
                    .when(relative, |row| row.child(Label::new("s").inside())),
            )
            .when(relative, |core| {
                core.child(Label::new("AGO").tone(Tone::Pink).inside())
            });
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn parts(input: TimeInput) -> (String, String) {
        let reading = read(input).unwrap();
        (reading.text.into(), reading.fraction.into())
    }

    fn strings(text: &str, fraction: &str) -> (String, String) {
        (text.into(), fraction.into())
    }

    #[test]
    fn reads_a_clock_in_utc() {
        let noon = UNIX_EPOCH + Duration::from_millis(1_700_000_000_987);
        assert_eq!(parts(TimeInput::Clock(noon)), strings("22:13:20", ".98"));
        let before = UNIX_EPOCH - Duration::from_secs(1);
        assert_eq!(parts(TimeInput::Clock(before)), strings("23:59:59", ".00"));
    }

    #[test]
    fn reads_durations() {
        assert_eq!(parts(TimeInput::Elapsed(84.29)), strings("01:24", ".29"));
        assert_eq!(parts(TimeInput::Remaining(5.0)), strings("-00:05", ".00"));
        assert_eq!(parts(TimeInput::Relative(-12.5)), strings("12", ".50"));
        assert_eq!(parts(TimeInput::Elapsed(1e-7)), strings("00:00", ".00"));
        assert!(read(TimeInput::Elapsed(f64::NAN)).is_err());
    }
}
