use gpui::{Context, IntoElement, ParentElement, Render, Styled, Subscription, Window, div, px};
use totemui::{
    Binding, Channel, Clock, Face, Interval, MarkerShape, Playback, RangeSelector, RangeSelectorOm,
    Scrubber, ScrubberMarker, ScrubberOm, Transport, TransportCommand, TransportOm, Value,
};

/// The length of the sample, in seconds.
const DURATION: f64 = 60.0;

/// Seeks in a sample and plays it, around a loop or to its end.
pub struct SampleEditor {
    clock: Clock,
    position: f64,
    looping: bool,
    range: Interval,
    playback: Playback,
    /// Advances the position. It lives while the sample plays.
    playing: Option<Subscription>,
}

impl SampleEditor {
    pub fn new(clock: Clock) -> Self {
        Self {
            clock,
            position: 24.0,
            looping: true,
            range: Interval::new(12.0, 36.0),
            playback: Playback::Paused,
            playing: None,
        }
    }

    pub fn position(&self) -> f64 {
        self.position
    }

    pub fn looping(&self) -> bool {
        self.looping
    }

    pub fn set_looping(&mut self, looping: bool, cx: &mut Context<Self>) {
        self.looping = looping;
        cx.notify();
    }

    fn set_playback(&mut self, playback: Playback, cx: &mut Context<Self>) {
        self.playback = playback;
        if playback != Playback::Playing {
            self.playing = None;
        } else if self.playing.is_none() {
            let (editor, clock) = (cx.weak_entity(), self.clock.clone());
            let playing = clock.subscribe(Channel::Motion, cx, move |ms, cx| {
                editor.update(cx, |editor, cx| editor.advance(ms, cx)).ok();
            });
            self.playing = Some(playing);
        }
        cx.notify();
    }

    fn seek(&mut self, position: f64, cx: &mut Context<Self>) {
        self.position = position.clamp(0.0, DURATION);
        self.set_playback(Playback::Paused, cx);
    }

    fn run(&mut self, command: TransportCommand, cx: &mut Context<Self>) {
        let Interval { start, end } = self.range;
        match command {
            TransportCommand::Forward => self.seek(self.position + 1.0, cx),
            TransportCommand::Back => self.seek(self.position - 1.0, cx),
            TransportCommand::Play => {
                if self.looping && !(start..end).contains(&self.position) {
                    self.position = start;
                } else if self.position >= DURATION {
                    self.position = 0.0;
                }
                self.set_playback(Playback::Playing, cx);
            }
            TransportCommand::Pause => self.set_playback(Playback::Paused, cx),
            TransportCommand::Stop => {
                self.position = 0.0;
                self.set_playback(Playback::Stopped, cx);
            }
        }
    }

    fn advance(&mut self, ms: f64, cx: &mut Context<Self>) {
        let Interval { start, end } = self.range;
        let next = self.position + ms / 1000.0;
        if self.looping && next < start {
            self.position = start;
        } else if self.looping && next >= end {
            self.position = start + (next - end) % (end - start);
        } else if next >= DURATION {
            self.seek(DURATION, cx);
        } else {
            self.position = next;
        }
        cx.notify();
    }
}

impl Render for SampleEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let markers = vec![
            ScrubberMarker::new(12.0, MarkerShape::Square),
            ScrubberMarker::new(36.0, MarkerShape::Dot),
            ScrubberMarker::new(53.0, MarkerShape::Tick),
        ];
        let scrubber = Scrubber::new("seek", "SEEK", self.position, DURATION)
            .on_change(cx.listener(|editor, position: &f64, _, cx| editor.seek(*position, cx)))
            .om(ScrubberOm::new()
                .label(true)
                .scale(true)
                .buffered_range(Interval::new(0.0, 48.0))
                .markers(markers));
        let range = RangeSelector::new("loop", "LOOP", self.range)
            .range(0.0, DURATION)
            .min_span(1.0)
            .on_change(cx.listener(|editor, range: &Interval, _, cx| {
                editor.range = *range;
                cx.notify();
            }))
            .om(RangeSelectorOm::new()
                .label(true)
                .endpoints(true)
                .span(true));
        let transport = Transport::new(
            "transport",
            "Playback",
            self.playback,
            self.position,
            DURATION,
        )
        .on_command(cx.listener(|editor, command: &TransportCommand, _, cx| {
            editor.run(*command, cx);
        }))
        .om(TransportOm::new()
            .status(true)
            .clock(true)
            .speed(Value::new(1))
            .progress(true)
            .binding(Binding::key("SPACE").face(Face::Green)));
        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap_x(px(32.0))
            .gap_y(px(24.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(scrubber)
                    .child(range),
            )
            .child(transport)
    }
}
