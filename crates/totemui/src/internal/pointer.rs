//! Dragging, in pixels from the corner of the control being dragged.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Canvas, CursorStyle, DispatchPhase, ElementId, Hitbox, HitboxBehavior,
    MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, Pixels, Styled,
    Window, canvas,
};

use crate::internal::state::key;

/// What a drag is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// The primary button went down on the control.
    Start,
    /// The pointer moved, wherever it is now.
    Move,
    /// The button came up.
    End,
    /// The button came up out of sight, so nobody knows where.
    Lost,
}

/// One event of a drag.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Drag {
    pub(crate) phase: Phase,
    /// Pixels from the control's left edge. Outside the control it is negative or past its width.
    pub(crate) x: f64,
    /// Pixels from the control's top edge.
    pub(crate) y: f64,
    /// Whether Shift asks for a fine adjustment.
    pub(crate) fine: bool,
    /// How many clicks in a row this press belongs to.
    pub(crate) clicks: usize,
}

/// An invisible sheet over the surrounding `relative` element that reports drags on it.
///
/// A drag belongs to the sheet it started on until the button comes up. It keeps reporting after
/// the control becomes disabled, so that the gesture can be put back.
pub(crate) fn drag_sheet(
    id: &ElementId,
    enabled: bool,
    window: &mut Window,
    cx: &mut App,
    on_drag: impl Fn(&Drag, &mut Window, &mut App) + 'static,
) -> Canvas<Hitbox> {
    let dragging = window
        .use_keyed_state(key(id, "drag"), cx, |_, _| Rc::new(Cell::new(false)))
        .read(cx)
        .clone();
    let on_drag = Rc::new(on_drag);

    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            if enabled {
                window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
            }
            window.on_mouse_event({
                let (dragging, on_drag) = (dragging.clone(), on_drag.clone());
                move |event: &MouseDownEvent, phase, window, cx| {
                    let starts = phase == DispatchPhase::Bubble
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered(window);
                    if enabled && starts {
                        dragging.set(true);
                        let (shift, clicks) = (event.modifiers.shift, event.click_count);
                        let drag = at(bounds, event.position, Phase::Start, shift, clicks);
                        on_drag(&drag, window, cx);
                    }
                }
            });
            window.on_mouse_event({
                let (dragging, on_drag) = (dragging.clone(), on_drag.clone());
                move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || !dragging.get() {
                        return;
                    }
                    let held = event.pressed_button == Some(MouseButton::Left);
                    dragging.set(held);
                    let phase = if held { Phase::Move } else { Phase::Lost };
                    let drag = at(bounds, event.position, phase, event.modifiers.shift, 1);
                    on_drag(&drag, window, cx);
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                let ends = phase == DispatchPhase::Capture && event.button == MouseButton::Left;
                if ends && dragging.replace(false) {
                    let (shift, clicks) = (event.modifiers.shift, event.click_count);
                    let drag = at(bounds, event.position, Phase::End, shift, clicks);
                    on_drag(&drag, window, cx);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// An invisible sheet over the surrounding `relative` element that reports where the pointer rests
/// on it, in pixels from its corner, and `None` once it leaves. A pointer with the primary button
/// down is dragging, and not reported. It sets the cursor, so put it over a [`drag_sheet`].
pub(crate) fn hover_sheet(
    id: &ElementId,
    cursor: CursorStyle,
    window: &mut Window,
    cx: &mut App,
    on_hover: impl Fn(Option<(f64, f64)>, &mut Window, &mut App) + 'static,
) -> Canvas<Hitbox> {
    let over = window
        .use_keyed_state(key(id, "hover"), cx, |_, _| Rc::new(Cell::new(false)))
        .read(cx)
        .clone();
    let on_hover = Rc::new(on_hover);

    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            window.set_cursor_style(cursor, &hitbox);
            window.on_mouse_event({
                let (over, on_hover) = (over.clone(), on_hover.clone());
                move |event: &MouseMoveEvent, phase, window, cx| {
                    let dragging = event.pressed_button == Some(MouseButton::Left);
                    if phase != DispatchPhase::Capture || dragging {
                        return;
                    }
                    let inside = hitbox.is_hovered(window);
                    if over.replace(inside) || inside {
                        let offset = event.position - bounds.origin;
                        let place = inside.then(|| (offset.x.to_f64(), offset.y.to_f64()));
                        on_hover(place, window, cx);
                    }
                }
            });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && over.replace(false) {
                    on_hover(None, window, cx);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

fn at(
    bounds: Bounds<Pixels>,
    position: gpui::Point<Pixels>,
    phase: Phase,
    fine: bool,
    clicks: usize,
) -> Drag {
    let offset = position - bounds.origin;
    Drag {
        phase,
        x: offset.x.to_f64(),
        y: offset.y.to_f64(),
        fine,
        clicks,
    }
}
