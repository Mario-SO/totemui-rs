//! Scrolling over a control, as whole steps.

use std::rc::Rc;
use std::time::Duration;

use gpui::{App, ElementId, ScrollDelta, ScrollEvent, Task, Window};

use crate::internal::state::key;

const PIXELS_PER_STEP: f32 = 30.0;
const SETTLE: Duration = Duration::from_millis(250);

#[derive(Default)]
struct Wheel {
    travel: f32,
    settle: Option<Task<()>>,
}

/// A scroll listener that calls `on_step` with whole steps, positive when scrolling up, and
/// `on_end` once scrolling pauses. It keeps the page still.
pub(crate) fn wheel<S, E>(
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
    on_step: S,
    on_end: E,
) -> impl Fn(&ScrollEvent, &mut Window, &mut App) + use<S, E>
where
    S: Fn(f64, &mut Window, &mut App) + 'static,
    E: Fn(&mut Window, &mut App) + 'static,
{
    let state = window.use_keyed_state(key(id, "wheel"), cx, |_, _| Wheel::default());
    let on_end = Rc::new(on_end);
    move |event, window, cx| {
        // Ctrl turns the wheel into zoom.
        if event.modifiers.control {
            return;
        }
        cx.stop_propagation();
        let (delta, scale) = match event.delta {
            ScrollDelta::Pixels(delta) => (delta.map(f32::from), 1.0),
            ScrollDelta::Lines(delta) => (delta, PIXELS_PER_STEP),
        };
        let delta = scale * if delta.y == 0.0 { delta.x } else { delta.y };
        let settle = window.spawn(cx, {
            let (state, on_end) = (state.downgrade(), on_end.clone());
            async move |cx| {
                cx.background_executor().timer(SETTLE).await;
                cx.update(|window, cx| {
                    state.update(cx, |wheel, _| wheel.travel = 0.0).ok();
                    on_end(window, cx);
                })
                .ok();
            }
        });
        let count = state.update(cx, |wheel, _| {
            wheel.settle = Some(settle);
            wheel.travel += delta;
            let count = (wheel.travel / PIXELS_PER_STEP).trunc();
            wheel.travel -= count * PIXELS_PER_STEP;
            count
        });
        if count != 0.0 {
            on_step(f64::from(count), window, cx);
        }
    }
}
