//! Scrolling over a control, as whole steps of its value.

use std::time::Duration;

use gpui::{App, ElementId, ScrollDelta, ScrollEvent, Task, Window};

use crate::internal::gesture::Editing;
use crate::internal::state::key;
use crate::types::{EditSource, RangeError};

const PIXELS_PER_STEP: f32 = 30.0;
const SETTLE: Duration = Duration::from_millis(250);

struct Wheel<T: 'static, D: 'static> {
    /// As of the last render, for the timer, which outlives the render that started it.
    editing: Editing<T, D>,
    travel: f32,
    settle: Option<Task<()>>,
}

/// A scroll listener that moves `editing` to what `next` returns for a number of steps, positive
/// when scrolling up, and commits once scrolling pauses. It keeps the page still.
///
/// Call this in every render, also while the control does not listen, so that a turn that is under
/// way still ends.
pub(crate) fn wheel<T, D, N>(
    id: &ElementId,
    editing: &Editing<T, D>,
    window: &mut Window,
    cx: &mut App,
    next: N,
) -> impl Fn(&ScrollEvent, &mut Window, &mut App) + use<T, D, N>
where
    T: Clone + PartialEq + 'static,
    D: Clone + 'static,
    N: Fn(f64, &App) -> Result<T, RangeError> + 'static,
{
    let state = window.use_keyed_state(key(id, "wheel"), cx, |_, _| Wheel {
        editing: editing.clone(),
        travel: 0.0,
        settle: None,
    });
    state.update(cx, |wheel, _| wheel.editing = editing.clone());
    let editing = editing.clone();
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
            let state = state.downgrade();
            async move |cx| {
                cx.background_executor().timer(SETTLE).await;
                cx.update(|window, cx| {
                    let editing = state.update(cx, |wheel, _| {
                        wheel.travel = 0.0;
                        wheel.editing.clone()
                    });
                    if let Ok(editing) = editing
                        && editing.source(cx) == Some(EditSource::Wheel)
                    {
                        editing.finish(window, cx);
                    }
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
        // Whatever else moves the value goes first.
        let free = matches!(editing.source(cx), None | Some(EditSource::Wheel));
        if count != 0.0 && free {
            editing.ensure(EditSource::Wheel, window, cx);
            if let Ok(next) = next(f64::from(count), cx) {
                editing.set(next, window, cx);
            }
        }
    }
}
