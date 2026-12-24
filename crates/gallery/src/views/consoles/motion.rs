//! What moves the consoles and the landing panel: ticks, noise and the shortcuts' scope.

use gpui::{Context, IntoElement, Styled, Subscription, canvas, px};
use totemui::{Channel, Clock};

/// Ticks on the shared clock while an area is on screen, unless motion is reduced.
///
/// Off screen it holds still, and goes on from there. It stops for good with the view that owns
/// it.
pub struct Motion {
    clock: Clock,
    channel: Channel,
    visible: bool,
    reducible: bool,
    ticking: Option<Subscription>,
}

impl Motion {
    pub fn new(channel: Channel, clock: &Clock) -> Self {
        Self {
            clock: clock.clone(),
            channel,
            visible: false,
            reducible: true,
            ticking: None,
        }
    }

    /// Keep going where motion is reduced, for what only moves when asked to.
    pub fn despite_reduced_motion(self) -> Self {
        Self {
            reducible: false,
            ..self
        }
    }

    /// Call `tick` with the milliseconds that passed while `playing`. Say so on every render.
    pub fn follow<V: 'static>(
        &mut self,
        playing: bool,
        cx: &mut Context<V>,
        tick: fn(&mut V, f64, &mut Context<V>),
    ) {
        let running = playing && self.visible && !(self.reducible && cx.reduce_motion());
        if running == self.ticking.is_some() {
            return;
        }
        self.ticking = running.then(|| {
            let view = cx.weak_entity();
            self.clock.subscribe(self.channel, cx, move |ms, cx| {
                let ticked = view.update(cx, |view, cx| {
                    tick(view, ms, cx);
                    cx.notify();
                });
                // Without its view there is nothing left to move.
                ticked.ok();
            })
        });
    }

    /// Watches the area of the element it is a child of. `find` leads from the view to this.
    pub fn watch<V: 'static>(
        &self,
        cx: &mut Context<V>,
        find: fn(&mut V) -> &mut Self,
    ) -> impl IntoElement + use<V> {
        let (view, was) = (cx.weak_entity(), self.visible);
        canvas(
            move |bounds, window, cx| {
                let shown = bounds.intersect(&window.content_mask().bounds).size;
                let visible = shown.width > px(0.0) && shown.height > px(0.0);
                if visible != was {
                    cx.defer(move |cx| {
                        let seen = view.update(cx, |view, cx| {
                            find(view).visible = visible;
                            cx.notify();
                        });
                        seen.ok();
                    });
                }
            },
            |_, (), _, _| (),
        )
        .absolute()
        .inset_0()
    }
}

/// Repeatable noise from 0 to 1 for a bin and a frame.
pub fn noise(a: f64, b: f64) -> f64 {
    let n = (a * 127.1 + b * 311.7).sin() * 43758.5453;
    n - n.floor()
}

/// To the nearest whole number, with halves going up, as in the original.
pub fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_repeats_and_stays_in_range() {
        for bin in 0..200 {
            let bin = f64::from(bin);
            let level = noise(bin, 7.0);
            assert!((0.0..1.0).contains(&level));
            assert_eq!(level, noise(bin, 7.0));
        }
        assert_ne!(noise(1.0, 0.0), noise(2.0, 0.0));
    }

    #[test]
    fn halves_go_up() {
        assert_eq!([-2.5, -0.5, 0.5, 2.4].map(round), [-2.0, 0.0, 1.0, 2.0]);
    }
}
