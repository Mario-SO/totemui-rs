use std::rc::Rc;

use gpui::{
    App, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::number;
use crate::internal::part::Supplied;
use crate::internal::pixels::drawing;
use crate::internal::range::{expect, pixels};
use crate::internal::text::Text;
use crate::internal::timeline::time_pixel;
use crate::readouts::playhead::TRAIL;
use crate::readouts::{MarkerShape, Playhead};
use crate::theme::Theme;
use crate::types::{Interval, RangeError, Tone};

/// Something that happened, on a [`LaneTrack`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaneEvent {
    /// When, in seconds.
    pub time: f64,
    /// The mark it leaves.
    pub shape: MarkerShape,
    /// The color of the mark. Without one it has the shape's own.
    pub tone: Option<Tone>,
    /// Whether it is secondary. [`LaneDensity::Sparse`] leaves it out.
    pub detail: bool,
}

impl LaneEvent {
    /// An event at `time` seconds.
    pub fn new(time: impl Into<f64>, shape: MarkerShape) -> Self {
        Self {
            time: time.into(),
            shape,
            tone: None,
            detail: false,
        }
    }

    /// The color of the mark.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Call it secondary.
    pub fn detail(mut self, detail: bool) -> Self {
        self.detail = detail;
        self
    }
}

/// One row of [`EventLanes`].
#[derive(Clone, Debug, PartialEq)]
pub struct LaneTrack {
    /// What sets it apart. Unique among the lanes.
    pub id: SharedString,
    /// The text in front of it. There is room for three characters.
    pub label: SharedString,
    /// What happened on it.
    pub events: Vec<LaneEvent>,
}

impl LaneTrack {
    /// A row for `events`.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        events: impl IntoIterator<Item = LaneEvent>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            events: events.into_iter().collect(),
        }
    }
}

/// How much [`EventLanes`] show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LaneDensity {
    /// Every event.
    #[default]
    Full,
    /// Every event but the secondary ones.
    Sparse,
}

/// What [`EventLanes`] show.
#[derive(Clone, Debug, PartialEq)]
pub struct EventLanesReading {
    /// Every row, with every event.
    pub tracks: Rc<[LaneTrack]>,
    /// The seconds in view.
    pub window: Interval,
    /// How much of the events is shown.
    pub density: LaneDensity,
}

/// Where to lay a [`Playhead`] over [`EventLanes`]. A number of seconds will do.
pub struct LanePlayhead {
    at: f64,
    playhead: Playhead,
}

impl LanePlayhead {
    /// A playhead at `at` seconds. It hides while that is out of view.
    pub fn new(at: impl Into<f64>) -> Self {
        Self {
            at: at.into(),
            playhead: Playhead::new(),
        }
    }

    /// Adjust the playhead, such as its parts.
    pub fn with(mut self, adjust: impl FnOnce(Playhead) -> Playhead) -> Self {
        self.playhead = adjust(self.playhead);
        self
    }
}

impl<R> From<f64> for Supplied<R, LanePlayhead> {
    fn from(at: f64) -> Self {
        LanePlayhead::new(at).into()
    }
}

impl<R> From<Option<f64>> for Supplied<R, LanePlayhead> {
    fn from(at: Option<f64>) -> Self {
        at.map(LanePlayhead::new).into()
    }
}

/// The optional parts of [`EventLanes`]. They have labels unless told otherwise.
pub struct EventLanesOm {
    labels: bool,
    playhead: Supplied<EventLanesReading, LanePlayhead>,
}

impl Default for EventLanesOm {
    fn default() -> Self {
        Self {
            labels: true,
            playhead: Supplied::default(),
        }
    }
}

impl EventLanesOm {
    /// The labels and nothing else.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().labels(false)
    }

    /// Name each row.
    pub fn labels(mut self, labels: bool) -> Self {
        self.labels = labels;
        self
    }

    /// Mark the present.
    pub fn playhead(
        mut self,
        playhead: impl Into<Supplied<EventLanesReading, LanePlayhead>>,
    ) -> Self {
        self.playhead = playhead.into();
        self
    }
}

/// Events over time, on a row for each source.
///
/// ```
/// use totemui::{EventLanes, EventLanesOm, LaneEvent, LaneTrack, MarkerShape};
///
/// let kick = LaneTrack::new("kick", "KCK", [
///     LaneEvent::new(4, MarkerShape::Square),
///     LaneEvent::new(12, MarkerShape::Square),
/// ]);
/// let lanes = EventLanes::new([kick], (0.0, 60.0)).om(EventLanesOm::new().playhead(24.0));
/// ```
///
/// # Panics
///
/// If the length is not finite. If an event is in view, or a playhead, and the window is not
/// finite.
#[derive(IntoElement)]
pub struct EventLanes {
    tracks: Rc<[LaneTrack]>,
    window: Interval,
    density: LaneDensity,
    length: f32,
    label_width: f32,
    om: EventLanesOm,
    shell: Shell<EventLanesReading>,
}

impl EventLanes {
    /// Lanes for the events in `window`, given in seconds.
    pub fn new(tracks: impl Into<Rc<[LaneTrack]>>, window: impl Into<Interval>) -> Self {
        Self {
            tracks: tracks.into(),
            window: window.into(),
            density: LaneDensity::Full,
            length: 174.0,
            label_width: 26.0,
            om: EventLanesOm::new(),
            shell: Shell::default(),
        }
    }

    /// How much to show.
    pub fn density(mut self, density: LaneDensity) -> Self {
        self.density = density;
        self
    }

    /// The width of the plot in pixels, without its labels. The default is 174.
    pub fn length(mut self, length: f32) -> Self {
        self.length = length;
        self
    }

    /// The width of the labels in pixels. The default, 26, has room for three characters.
    pub fn label_width(mut self, label_width: f32) -> Self {
        self.label_width = label_width;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: EventLanesOm) -> Self {
        self.om = om;
        self
    }
}

const ROW: f32 = 20.0;

fn is_visible(time: f64, window: Interval) -> bool {
    time >= window.start && time <= window.end
}

/// The events to draw, and the pixel each one is centered on.
fn visible(
    track: &LaneTrack,
    window: Interval,
    density: LaneDensity,
    width: f32,
) -> Result<Vec<(LaneEvent, f32)>, RangeError> {
    track
        .events
        .iter()
        .filter(|event| density == LaneDensity::Full || !event.detail)
        .filter(|event| is_visible(event.time, window))
        .map(|event| Ok((*event, time_pixel(event.time, window, width)?)))
        .collect()
}

fn summary(label: &str, events: &[(LaneEvent, f32)]) -> String {
    let events: Vec<String> = events
        .iter()
        .map(|(event, _)| {
            let shape = format!("{:?}", event.shape).to_lowercase();
            format!("{shape} at {}s", number::text(event.time))
        })
        .collect();
    if events.is_empty() {
        format!("{label}, no events")
    } else {
        format!("{label}, {}", events.join(", "))
    }
}

impl Regions for EventLanes {
    type Reading = EventLanesReading;

    fn shell(&mut self) -> &mut Shell<EventLanesReading> {
        &mut self.shell
    }
}

impl Readout for EventLanes {}

impl RenderOnce for EventLanes {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let width = expect("EventLanes", pixels(self.length, 24.0));
        let reading = EventLanesReading {
            tracks: self.tracks,
            window: self.window,
            density: self.density,
        };
        let interval = reading.window;

        let mut rows = Vec::new();
        for track in reading.tracks.iter() {
            let events = visible(track, interval, reading.density, width);
            let events = expect("EventLanes", events);
            let announcement = Announcement::new(Role::Image, summary(&track.label, &events));
            let theme = theme.clone();
            let row = drawing(width, ROW, move |pen, _| {
                pen.rect(0.0, 10.0, width, 1.0, theme.line);
                for (event, x) in events {
                    let color = theme.tone(event.tone.unwrap_or(event.shape.default_tone()));
                    let drop = f32::from(event.shape == MarkerShape::Tick);
                    event.shape.draw(pen, x, drop, ROW, color);
                }
            });
            let row = div().child(row);
            rows.push(self.shell.piece(track.id.clone(), announcement, row));
        }

        let height = rows.len() as f32 * ROW;
        let shell = &self.shell;
        let overlay = |LanePlayhead { at, playhead }: LanePlayhead| {
            is_visible(at, interval).then(|| {
                let x = expect("EventLanes", time_pixel(at, interval, width));
                let label = format!("Playhead at {}s", number::text(at));
                let playhead = playhead.over(height, x + 32.0 > width);
                shell.piece(
                    "playhead",
                    Announcement::new(Role::Image, label),
                    div().absolute().top_0().left(px(x - TRAIL)).child(playhead),
                )
            })
        };
        let playhead = match self.om.playhead {
            _ if rows.is_empty() => None,
            playhead => playhead.render(
                &reading,
                |playhead| div().children(overlay(playhead)),
                window,
                cx,
            ),
        };

        let labels = || {
            let label = |track: &LaneTrack| {
                div()
                    .h(px(ROW))
                    .pt(px(4.0))
                    .child(Text::new(track.label.clone()).color(theme.muted))
            };
            div()
                .flex_none()
                .w(px(self.label_width))
                .overflow_hidden()
                .children(reading.tracks.iter().map(label))
        };
        let core = div()
            .flex()
            .items_center()
            .when(self.om.labels, |core| core.child(labels()))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(width))
                    .overflow_hidden()
                    .children(rows)
                    .children(
                        playhead.map(|playhead| div().absolute().top_0().left_0().child(playhead)),
                    ),
            );
        let announcement = Announcement::new(Role::Group, "Events");
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track() -> LaneTrack {
        LaneTrack::new(
            "hat",
            "HAT",
            [
                LaneEvent::new(0, MarkerShape::Dot),
                LaneEvent::new(2.5, MarkerShape::Tick).detail(true),
                LaneEvent::new(4, MarkerShape::Tick),
            ],
        )
    }

    #[test]
    fn shows_what_is_in_view() {
        let window = Interval::new(0.0, 3.0);
        let events = visible(&track(), window, LaneDensity::Full, 31.0).unwrap();
        assert_eq!(
            events.iter().map(|(_, x)| *x).collect::<Vec<_>>(),
            [0.0, 25.0]
        );
        assert_eq!(
            summary("HAT", &events),
            "HAT, dot at 0s, tick at 2.5s".to_string()
        );
        let events = visible(&track(), window, LaneDensity::Sparse, 31.0).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(summary("HAT", &[]), "HAT, no events");
    }
}
