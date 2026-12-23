use std::time::SystemTime;

use gpui::{App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};
use totemui::{
    EventLanes, EventLanesOm, Interval, Label, LaneEvent, LanePlayhead, LaneTrack, MarkerShape,
    PlayheadOm, Time, Tone,
};

/// The width of a trace.
const WIDTH: f32 = 174.0;

/// What became of a message: when it was sent, when it was applied, and what came back.
///
/// Its lane counts seconds from the moment it was sent. The cursor can move on before the message
/// is applied.
#[derive(IntoElement)]
pub struct Trace {
    pub sent_at: SystemTime,
    pub instruction: SharedString,
    pub cursor: f64,
    /// The seconds it took to apply the message.
    pub applied: Option<f64>,
    /// The start of the answer.
    pub excerpt: &'static str,
    pub window: Interval,
}

impl RenderOnce for Trace {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let sent = LaneEvent::new(0.0, MarkerShape::Dot).tone(Tone::Paper);
        let applied = self
            .applied
            .map(|at| LaneEvent::new(at, MarkerShape::Chevron));
        let events = std::iter::once(sent).chain(applied);
        let (state, tone, direction, words) = match self.applied {
            Some(_) => ("APPLIED", Tone::Blue, "OUT", self.excerpt.into()),
            None => ("PENDING", Tone::Paper, "IN", self.instruction),
        };
        let playhead = LanePlayhead::new(self.cursor)
            .with(|playhead| playhead.om(PlayheadOm::new().now(false)));
        let label = |text: SharedString, tone| Label::new(text).tone(tone).tracking(1.0);
        let row = || div().flex().items_start().gap(px(6.0));
        div()
            .flex()
            .flex_col()
            .w(px(WIDTH))
            .gap(px(2.0))
            .child(
                row()
                    .child(div().mr(px(6.0)).child(label(state.into(), tone)))
                    .child(label("SENT".into(), Tone::Muted))
                    .child(Time::clock(self.sent_at)),
            )
            .child(
                EventLanes::new([LaneTrack::new("message", "Message", events)], self.window)
                    .length(WIDTH)
                    .om(EventLanesOm::new().labels(false).playhead(playhead)),
            )
            .child(
                row()
                    .child(label(direction.into(), Tone::Muted))
                    // A wrapped label has taller lines. Its first is level with the word before it.
                    .child(
                        div()
                            .min_w_0()
                            .mt(px(-2.0))
                            .child(label(words, Tone::Paper).wrap(true)),
                    ),
            )
    }
}
