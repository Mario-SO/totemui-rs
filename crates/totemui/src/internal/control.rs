//! What every pressable or focusable control needs: focus, hover, press and disabled states.

use gpui::{
    App, ClickEvent, Div, ElementId, Entity, FocusHandle, Hsla, InteractiveElement, KeyDownEvent,
    MouseButton, ParentElement, Stateful, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::state::key;
use crate::types::EditSource;

/// How opaque a disabled control is.
pub(crate) const DISABLED_OPACITY: f32 = 0.44;

struct Interaction {
    focus: FocusHandle,
    hovered: bool,
    pressed: bool,
}

/// The interaction state of the control `id`, read once per render.
///
/// CSS restyles the parts of a control with descendant selectors. Here `render` reads the state
/// and picks each part's style, so a control states every look it has in one place.
pub(crate) struct Control {
    id: ElementId,
    state: Entity<Interaction>,
    disabled: bool,
    hovered: bool,
    pressed: bool,
    focused: bool,
}

impl Control {
    pub(crate) fn new(id: &ElementId, disabled: bool, window: &mut Window, cx: &mut App) -> Self {
        let state = window.use_keyed_state(key(id, "control"), cx, |_, cx| Interaction {
            focus: cx.focus_handle().tab_stop(true),
            hovered: false,
            pressed: false,
        });
        let keyboard = window.last_input_was_keyboard();
        let interaction = state.read(cx);
        let focused = !disabled && interaction.focus.is_focused(window);
        Self {
            id: id.clone(),
            disabled,
            hovered: !disabled && !keyboard && interaction.hovered,
            pressed: !disabled && interaction.pressed,
            focused,
            state,
        }
    }

    pub(crate) fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.read(cx).focus.clone()
    }

    /// Whether Tab stops here. A group of radio buttons has one stop between them.
    pub(crate) fn tab_stop(&self, stop: bool, cx: &App) {
        self.focus_handle(cx).tab_stop(stop);
    }

    /// Whether the pointer is over the control. A control being driven from the keyboard ignores
    /// a pointer that happens to rest on it.
    pub(crate) fn hovered(&self) -> bool {
        self.hovered
    }

    pub(crate) fn pressed(&self) -> bool {
        self.pressed
    }

    /// Whether the control has focus and the keyboard put it there.
    pub(crate) fn focus_visible(&self, window: &Window) -> bool {
        self.focused && window.last_input_was_keyboard()
    }

    /// Turn `element` into the control itself.
    pub(crate) fn attach(&self, element: Div, cx: &App) -> Stateful<Div> {
        let element = element.id(self.id.clone());
        if self.disabled {
            return element.opacity(DISABLED_OPACITY);
        }
        let set = |change: fn(&mut Interaction, bool)| {
            let state = self.state.downgrade();
            move |on: bool, cx: &mut App| {
                state
                    .update(cx, |state, cx| {
                        change(state, on);
                        cx.notify();
                    })
                    .ok();
            }
        };
        let hover = set(|state, on| state.hovered = on);
        let press = set(|state, on| state.pressed = on);
        let (release, release_outside) = (press.clone(), press.clone());
        let pressed = self.pressed;
        element
            .track_focus(&self.focus_handle(cx))
            .cursor_pointer()
            .on_hover(move |on, _, cx| hover(*on, cx))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| press(true, cx))
            .on_mouse_up(MouseButton::Left, move |_, _, cx| release(false, cx))
            .when(pressed, |element| {
                element.on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    release_outside(false, cx);
                })
            })
    }
}

/// What produced a click.
pub(crate) fn click_source(event: &ClickEvent) -> EditSource {
    match event {
        ClickEvent::Keyboard(_) => EditSource::Keyboard,
        ClickEvent::Mouse(_) | ClickEvent::Touch(_) => EditSource::Pointer,
    }
}

/// Keep Enter and Space for a focused button, so that no shortcut outside it takes them.
/// GPUI turns the key's release into a click.
pub(crate) fn claim_activation(event: &KeyDownEvent, _: &mut Window, cx: &mut App) {
    if is_plain(event) && matches!(event.keystroke.key.as_str(), "enter" | "space") {
        cx.stop_propagation();
    }
}

/// Whether a key went down without ⌘, Ctrl or Alt.
pub(crate) fn is_plain(event: &KeyDownEvent) -> bool {
    let modifiers = event.keystroke.modifiers;
    !(modifiers.control || modifiers.platform || modifiers.alt)
}

/// A one-pixel ring just inside the edges of the surrounding element, which has to be `relative`.
pub(crate) fn ring(color: Hsla) -> Div {
    div()
        .absolute()
        .inset_0()
        .border(px(1.0))
        .border_color(color)
}

/// Adds a [`ring`] when a control has keyboard focus.
pub(crate) trait Ringed: ParentElement + Sized {
    fn ringed(self, show: bool, color: Hsla) -> Self {
        if show { self.child(ring(color)) } else { self }
    }
}

impl<E: ParentElement> Ringed for E {}
