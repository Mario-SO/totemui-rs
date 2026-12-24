//! Movement that rests while there is nothing to see.

use gpui::{App, Bounds, Canvas, Context, Entity, Pixels, Styled, Subscription, canvas, px};

use crate::clock::{Channel, Clock, Fps};

/// Something that moves by a clock. It listens only while it runs and is in view.
pub(crate) struct Motion<T> {
    pub(crate) value: T,
    /// Moves the value on by some milliseconds.
    advance: fn(&mut T, f64),
    clock: Clock,
    running: bool,
    /// Whether any of the plot was in view when it was last drawn.
    visible: bool,
    ticking: Option<Subscription>,
}

impl<T: 'static> Motion<T> {
    /// Without a clock it gets one of its own, at 15 frames a second.
    pub(crate) fn new(
        value: T,
        advance: fn(&mut T, f64),
        clock: Option<&Clock>,
        cx: &mut App,
    ) -> Self {
        Self {
            value,
            advance,
            clock: clock
                .cloned()
                .unwrap_or_else(|| Clock::new(Fps::default(), cx)),
            running: false,
            visible: false,
            ticking: None,
        }
    }

    /// Say on every render whether it moves, and by which clock.
    pub(crate) fn follow(&mut self, clock: Option<&Clock>, running: bool, cx: &mut Context<Self>) {
        if let Some(clock) = clock
            && clock.entity() != self.clock.entity()
        {
            self.clock = clock.clone();
            self.ticking = None;
        }
        self.running = running;
        self.sync(cx);
    }

    fn see(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.visible = visible;
        self.sync(cx);
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        if !(self.running && self.visible) {
            self.ticking = None;
        } else if self.ticking.is_none() {
            let motion = cx.weak_entity();
            let clock = self.clock.clone();
            self.ticking = Some(clock.subscribe(Channel::Motion, cx, move |ms, cx| {
                motion
                    .update(cx, |motion, cx| {
                        (motion.advance)(&mut motion.value, ms);
                        cx.notify();
                    })
                    .ok();
            }));
        }
    }
}

/// An invisible sheet over the surrounding `relative` element that tells `motion` whether any of
/// it is in view.
pub(crate) fn sight<T: 'static>(motion: Entity<Motion<T>>) -> Canvas<()> {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), window, cx| {
            let shown = bounds.intersect(&window.content_mask().bounds);
            let visible = shown.size.width > px(0.0) && shown.size.height > px(0.0);
            motion.update(cx, |motion, cx| motion.see(visible, cx));
        },
    )
    .absolute()
    .inset_0()
}
