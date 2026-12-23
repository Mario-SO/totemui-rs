use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::{Context, SharedString, Subscription};
use totemui::{Channel, Clock, Interval};

use super::trace::Trace;
use crate::specimens::{STAMP, response};

/// A message on its way: what is typed, when it was sent, and the answer as it arrives.
pub struct Message {
    clock: Clock,
    pub instruction: SharedString,
    submitted: Option<SharedString>,
    sent_at: SystemTime,
    /// The same moment on the clock that measures the wait.
    sent: Instant,
    /// The seconds it took to apply the message.
    applied: Option<f64>,
    cursor: f64,
    /// How many runs of the answer have arrived.
    pub revealed: usize,
    /// Moves the cursor until the message is applied.
    following: Option<Subscription>,
    /// Reveals the answer, run by run.
    revealing: Option<Subscription>,
}

impl Message {
    /// A message that was sent and answered before the page opened.
    pub fn new(clock: Clock, cx: &mut Context<Self>) -> Self {
        Self {
            clock,
            instruction: "Use shorter steps.".into(),
            submitted: None,
            sent_at: UNIX_EPOCH + STAMP,
            sent: cx.background_executor().now(),
            applied: Some(9.1),
            cursor: 13.3,
            revealed: response().len(),
            following: None,
            revealing: None,
        }
    }

    /// Whether it is sent, and not yet applied.
    pub fn pending(&self) -> bool {
        self.applied.is_none()
    }

    /// Whether more of the answer is to come.
    pub fn replaying(&self) -> bool {
        self.revealed < response().len()
    }

    pub fn can_send(&self) -> bool {
        !self.pending() && !self.instruction.trim().is_empty()
    }

    fn elapsed(&self, cx: &Context<Self>) -> f64 {
        let wait: Duration = cx.background_executor().now() - self.sent;
        wait.as_secs_f64()
    }

    /// Run `step` on every tick of a channel, until the subscription drops.
    fn tick(
        &self,
        channel: Channel,
        step: fn(&mut Self, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> Option<Subscription> {
        let (message, clock) = (cx.weak_entity(), self.clock.clone());
        Some(clock.subscribe(channel, cx, move |_, cx| {
            message
                .update(cx, |message, cx| {
                    step(message, cx);
                    cx.notify();
                })
                .ok();
        }))
    }

    pub fn send(&mut self, cx: &mut Context<Self>) {
        if !self.can_send() {
            return;
        }
        self.submitted = Some(self.instruction.trim().to_string().into());
        self.sent_at = SystemTime::now();
        self.sent = cx.background_executor().now();
        self.applied = None;
        self.cursor = 0.0;
        let follow = |message: &mut Self, cx: &mut Context<Self>| {
            message.cursor = message.elapsed(cx);
        };
        self.following = self.tick(Channel::Motion, follow, cx);
        cx.notify();
    }

    pub fn apply(&mut self, cx: &mut Context<Self>) {
        let elapsed = self.elapsed(cx);
        self.applied = Some(elapsed);
        self.cursor = elapsed + 1.0;
        self.following = None;
        self.revealed = 0;
        let reveal = |message: &mut Self, _: &mut Context<Self>| {
            message.revealed += 1;
            if !message.replaying() {
                message.revealing = None;
            }
        };
        self.revealing = self.tick(Channel::Readout, reveal, cx);
        cx.notify();
    }

    pub fn trace(&self) -> Trace {
        Trace {
            sent_at: self.sent_at,
            instruction: self
                .submitted
                .clone()
                .unwrap_or_else(|| self.instruction.clone()),
            cursor: self.cursor,
            applied: self.applied,
            excerpt: "Play a click…",
            window: Interval::new(-2.0, (self.cursor + 2.0).max(15.3)),
        }
    }
}
