use std::rc::Rc;

use gpui::{App, IntoElement, RenderOnce, Role, Window};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::pixels::drawing;
use crate::internal::range::{expect, pixels, require};
use crate::internal::state::key;
use crate::internal::timeline::duration_text;
use crate::theme::Theme;
use crate::types::{Interval, Tone};

/// What a [`Waveform`] shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveformReading {
    /// The seconds the samples cover.
    pub duration: f64,
    /// The seconds already played.
    pub position: Option<f64>,
    /// The seconds that are lit.
    pub selection: Option<Interval>,
    /// The largest amplitude, whatever its sign.
    pub peak: f64,
}

/// A recording, drawn from its loudest and quietest moments.
///
/// A bar covers every sample below it, so no spike disappears. With an id it reads the samples
/// again only when they change, which matters for a long recording.
///
/// ```
/// use totemui::{Interval, Waveform};
///
/// let samples: Vec<f32> = (0..6000).map(|i| (i as f32 * 0.9).sin()).collect();
/// let clip = Waveform::new(samples)
///     .duration(60)
///     .position(24.0)
///     .selection(Interval::new(12.0, 36.0));
/// ```
///
/// # Panics
///
/// If the duration is not positive, or a number is not finite.
#[derive(IntoElement)]
pub struct Waveform {
    samples: Rc<[f32]>,
    duration: f64,
    position: Option<f64>,
    selection: Option<Interval>,
    width: f32,
    height: f32,
    bar: f32,
    tone: Tone,
    shell: Shell<WaveformReading>,
}

impl Waveform {
    /// A waveform for amplitudes from -1 to 1, such as a channel of audio.
    pub fn new(samples: impl Into<Rc<[f32]>>) -> Self {
        Self {
            samples: samples.into(),
            duration: 1.0,
            position: None,
            selection: None,
            width: 240.0,
            height: 48.0,
            bar: 1.0,
            tone: Tone::Blue,
            shell: Shell::default(),
        }
    }

    /// The seconds the samples cover. The default is 1.
    pub fn duration(mut self, duration: impl Into<f64>) -> Self {
        self.duration = duration.into();
        self
    }

    /// The seconds already played. That part lights up.
    pub fn position(mut self, position: impl Into<Option<f64>>) -> Self {
        self.position = position.into();
        self
    }

    /// The seconds to light. The rest dims.
    pub fn selection(mut self, selection: impl Into<Option<Interval>>) -> Self {
        self.selection = selection.into();
        self
    }

    /// The width in pixels. The default is 240.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The height in pixels. The default is 48.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// The width of a bar in pixels, with a gap of one after it. Zero joins them. The default
    /// is 1.
    pub fn bar(mut self, bar: f32) -> Self {
        self.bar = bar;
        self
    }

    /// The color of what is still to play. The default is blue.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// The rows a bar covers. The bottom one is exclusive.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bar {
    top: f32,
    bottom: f32,
}

#[derive(Clone)]
struct Bars {
    samples: Rc<[f32]>,
    count: usize,
    height: f32,
    bars: Rc<[Bar]>,
    peak: f32,
}

impl Bars {
    fn new(samples: Rc<[f32]>, count: usize, height: f32) -> Self {
        let middle = (height / 2.0).floor();
        let mut peak = 0.0_f32;
        let bars = (0..count)
            .map(|index| {
                let from = index * samples.len() / count;
                let to = ((index + 1) * samples.len() / count).max(from + 1);
                let covered = samples.iter().take(to).skip(from);
                let (low, high) = covered.fold((0.0_f32, 0.0_f32), |(low, high), sample| {
                    (low.min(*sample), high.max(*sample))
                });
                peak = peak.max(high).max(-low);
                Bar {
                    top: middle - (high.min(1.0) * middle).round(),
                    bottom: middle + 1.0 + ((-low).min(1.0) * (height - middle - 1.0)).round(),
                }
            })
            .collect();
        Self {
            samples,
            count,
            height,
            bars,
            peak,
        }
    }

    fn fits(&self, samples: &Rc<[f32]>, count: usize, height: f32) -> bool {
        let same = Rc::ptr_eq(&self.samples, samples) || self.samples == *samples;
        same && self.count == count && self.height == height
    }
}

impl Regions for Waveform {
    type Reading = WaveformReading;

    fn shell(&mut self) -> &mut Shell<WaveformReading> {
        &mut self.shell
    }
}

impl Readout for Waveform {}

impl RenderOnce for Waveform {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            samples,
            duration,
            position,
            selection,
            ..
        } = self;
        require(
            "Waveform",
            duration > 0.0 && duration.is_finite(),
            "Expected a positive duration",
        );
        let width = expect("Waveform", pixels(self.width, 16.0));
        let height = expect("Waveform", pixels(self.height, 9.0));
        let bar = expect("Waveform", pixels(self.bar, 0.0));
        let (ink, step) = if bar > 0.0 {
            (bar, bar + 1.0)
        } else {
            (1.0, 1.0)
        };
        let count = (width / step).floor() as usize;

        let bars = match self.shell.id() {
            Some(id) => {
                let made = window.use_keyed_state(key(id, "bars"), cx, |_, _| {
                    Bars::new(samples.clone(), count, height)
                });
                if !made.read(cx).fits(&samples, count, height) {
                    let bars = Bars::new(samples, count, height);
                    made.update(cx, |made, _| *made = bars);
                }
                made.read(cx).clone()
            }
            None => Bars::new(samples, count, height),
        };

        let place = |time: f64| {
            let fraction = (time / duration).clamp(0.0, 1.0);
            (fraction * f64::from(width - 1.0)).round() as f32
        };
        let lit = selection.map(|range| (place(range.start), place(range.end)));
        let head = position.map(place);
        let rest = theme.tone(self.tone);
        let core = drawing(width, height, move |pen, _| {
            let (start, end) = lit.unwrap_or((0.0, width));
            if lit.is_some() {
                let wide = (end - start + 1.0).max(1.0);
                pen.rect(start, 0.0, wide, height, theme.panel);
            }
            for (index, Bar { top, bottom }) in bars.bars.iter().enumerate() {
                let x = index as f32 * step;
                let color = if x < start || x > end {
                    theme.line
                } else if head.is_some_and(|head| x <= head) {
                    theme.paper
                } else {
                    rest
                };
                pen.rect(x, *top, ink, bottom - top, color);
            }
            if let Some(head) = head {
                pen.rect(head, 0.0, 1.0, height, theme.pink);
            }
        });

        let clock = |time| expect("Waveform", duration_text(time));
        let mut summary = format!("Waveform, {}", clock(duration));
        if let Some(position) = position {
            summary += &format!(", at {}", clock(position));
        }
        let reading = WaveformReading {
            duration,
            position,
            selection,
            peak: f64::from(bars.peak),
        };
        let announcement = Announcement::new(Role::Image, summary);
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_keeps_the_spike_below_it() {
        let mut samples = vec![0.0; 100];
        samples[50] = 1.0;
        samples[51] = -0.5;
        let bars = Bars::new(samples.into(), 4, 9.0);
        let silent = Bar {
            top: 4.0,
            bottom: 5.0,
        };
        let spike = Bar {
            top: 0.0,
            bottom: 7.0,
        };
        assert_eq!(*bars.bars, [silent, silent, spike, silent]);
        assert_eq!(bars.peak, 1.0);
    }

    #[test]
    fn fewer_samples_than_bars_repeat() {
        let bars = Bars::new([1.0, 0.0].into(), 4, 9.0);
        let tops: Vec<f32> = bars.bars.iter().map(|bar| bar.top).collect();
        assert_eq!(tops, [0.0, 0.0, 4.0, 4.0]);
        assert_eq!(Bars::new([].into(), 4, 9.0).bars.len(), 4);
    }
}
