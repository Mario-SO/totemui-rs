//! State that lives as long as a component keeps being drawn.

use std::rc::Rc;

use gpui::{App, ElementId, Entity, FocusHandle, Subscription, Window};

/// A callback a component shares between its event listeners.
///
/// The value arrives by reference so that `cx.listener(..)` fits.
pub(crate) type Handler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// The key of a piece of state that belongs to the component `id`.
pub(crate) fn key(id: &ElementId, name: &'static str) -> ElementId {
    (id.clone(), name).into()
}

struct Copy<T> {
    /// The component's own value, used without a handler.
    own: T,
    /// The prop as of the last render.
    seen: T,
    /// What the next event should read back, before anything has rendered again.
    latest: T,
}

/// A two-way property.
///
/// With `on_change` the caller owns the value: the handler hears about an edit, and the control
/// shows whatever the next render passes in. Without it the component keeps its own copy, which
/// follows the property whenever the property changes.
pub(crate) struct Bindable<T: 'static> {
    state: Entity<Copy<T>>,
    on_change: Option<Handler<T>>,
}

impl<T: 'static> Clone for Bindable<T> {
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
            on_change: self.on_change.clone(),
        }
    }
}

impl<T: Clone + PartialEq + 'static> Bindable<T> {
    /// Bind the component `id` to `prop`. Call this once, while rendering.
    pub(crate) fn new(
        id: &ElementId,
        prop: T,
        on_change: Option<Handler<T>>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let state = window.use_keyed_state(key(id, "value"), cx, |_, _| Copy {
            own: prop.clone(),
            seen: prop.clone(),
            latest: prop.clone(),
        });
        let controlled = on_change.is_some();
        state.update(cx, |state, _| {
            if state.seen != prop {
                state.seen = prop.clone();
                state.own = prop.clone();
            }
            state.latest = if controlled { prop } else { state.own.clone() };
        });
        Self { state, on_change }
    }

    pub(crate) fn get(&self, cx: &App) -> T {
        self.state.read(cx).latest.clone()
    }

    pub(crate) fn set(&self, next: T, window: &mut Window, cx: &mut App) {
        if self.state.read(cx).latest == next {
            return;
        }
        self.state.update(cx, |state, _| {
            state.latest = next.clone();
            if self.on_change.is_none() {
                state.own = next.clone();
            }
        });
        if let Some(on_change) = &self.on_change {
            on_change(&next, window, cx);
        }
        // Render even if the caller rejects the value, so that `latest` returns to the property.
        self.state.update(cx, |_, cx| cx.notify());
    }
}

type Callback = Rc<dyn Fn(&mut Window, &mut App)>;

struct Blur {
    handler: Callback,
    _subscription: Subscription,
}

/// Run `handler` when `focus` leaves the component `id`. The latest handler wins.
pub(crate) fn on_blur(
    id: &ElementId,
    focus: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
    handler: impl Fn(&mut Window, &mut App) + 'static,
) {
    let handler: Callback = Rc::new(handler);
    let state = window.use_keyed_state(key(id, "blur"), cx, |window, cx| Blur {
        handler: handler.clone(),
        _subscription: cx.on_blur(focus, window, |blur: &mut Blur, window, cx| {
            let handler = blur.handler.clone();
            // Deferred, so that the handler may update the state it was called from.
            window.defer(cx, move |window, cx| handler(window, cx));
        }),
    });
    state.update(cx, |state, _| state.handler = handler);
}
