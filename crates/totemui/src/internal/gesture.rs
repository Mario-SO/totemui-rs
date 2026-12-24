//! An edit from its first change to its commit.

use gpui::{App, ElementId, Entity, Window};

use crate::internal::range::FINE;
use crate::internal::state::{Bindable, Handler, key};
use crate::types::{Edit, EditSource};

/// An edit in progress. `D` is whatever a pointer drag has to remember between events.
#[derive(Clone, Debug)]
pub(crate) struct Session<T, D = ()> {
    /// The value to go back to.
    pub(crate) start: T,
    pub(crate) source: EditSource,
    /// Escape was pressed. The gesture goes on, changing nothing, until it ends.
    pub(crate) cancelled: bool,
    pub(crate) drag: Option<D>,
}

/// A bindable value, and the gesture editing it.
///
/// However a gesture moves the value, it commits once: when it ends on another value than it
/// started from. A cancelled gesture, or one whose control was disabled, puts the value back.
pub(crate) struct Editing<T: 'static, D: 'static = ()> {
    value: Bindable<T>,
    session: Entity<Option<Session<T, D>>>,
    on_commit: Option<Handler<Edit<T>>>,
    disabled: bool,
}

impl<T, D> Clone for Editing<T, D> {
    fn clone(&self) -> Self {
        Self {
            value: self.value.clone(),
            session: self.session.clone(),
            on_commit: self.on_commit.clone(),
            disabled: self.disabled,
        }
    }
}

impl<T: Clone + PartialEq + 'static, D: Clone + 'static> Editing<T, D> {
    /// Bind the component `id` to `value`. Call this once, while rendering. A control that became
    /// disabled puts the value back, without waiting for the gesture to end.
    pub(crate) fn new(
        id: &ElementId,
        value: T,
        on_change: Option<Handler<T>>,
        on_commit: Option<Handler<Edit<T>>>,
        disabled: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let editing = Self {
            value: Bindable::new(id, value, on_change, window, cx),
            session: window.use_keyed_state(key(id, "gesture"), cx, |_, _| None),
            on_commit,
            disabled,
        };
        if disabled && editing.session.read(cx).is_some() {
            let editing = editing.clone();
            window.defer(cx, move |window, cx| editing.cancel(window, cx));
        }
        editing
    }

    pub(crate) fn get(&self, cx: &App) -> T {
        self.value.get(cx)
    }

    pub(crate) fn session(&self, cx: &App) -> Option<Session<T, D>> {
        self.session.read(cx).clone()
    }

    /// What is driving the current gesture.
    pub(crate) fn source(&self, cx: &App) -> Option<EditSource> {
        self.session.read(cx).as_ref().map(|session| session.source)
    }

    /// Whether a gesture is moving the value.
    pub(crate) fn is_active(&self, cx: &App) -> bool {
        !self.disabled
            && self
                .session
                .read(cx)
                .as_ref()
                .is_some_and(|session| !session.cancelled)
    }

    /// Start a gesture, settling any other one first.
    pub(crate) fn begin(
        &self,
        source: EditSource,
        drag: Option<D>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.finish(window, cx);
        let start = self.get(cx);
        self.put(
            Some(Session {
                start,
                source,
                cancelled: false,
                drag,
            }),
            cx,
        );
    }

    /// Continue a gesture from `source`, or start one.
    pub(crate) fn ensure(&self, source: EditSource, window: &mut Window, cx: &mut App) {
        if self.source(cx) != Some(source) {
            self.begin(source, None, window, cx);
        }
    }

    /// Remember where the pointer drag is.
    pub(crate) fn set_drag(&self, drag: D, cx: &mut App) {
        self.session.update(cx, |session, _| {
            if let Some(session) = session {
                session.drag = Some(drag);
            }
        });
    }

    /// Move the value. Without a live gesture this does nothing.
    pub(crate) fn set(&self, next: T, window: &mut Window, cx: &mut App) {
        if self.is_active(cx) {
            self.value.set(next, window, cx);
        }
    }

    /// Move the value by a key, until the key comes up. A pointer that holds the value goes first,
    /// and so does a cancelled gesture that has not ended.
    pub(crate) fn press(&self, next: T, window: &mut Window, cx: &mut App) {
        let busy = self
            .session
            .read(cx)
            .as_ref()
            .is_some_and(|session| session.cancelled || session.source == EditSource::Pointer);
        if !busy {
            self.ensure(EditSource::Keyboard, window, cx);
            self.set(next, window, cx);
        }
    }

    /// Forget the gesture and leave the value alone, because the one it started from no longer
    /// fits. Call this while rendering.
    pub(crate) fn forget(&self, cx: &mut App) {
        self.session.update(cx, |session, _| *session = None);
    }

    /// End the gesture, committing where it got to.
    pub(crate) fn finish(&self, window: &mut Window, cx: &mut App) {
        let Some(session) = self.session.read(cx).clone() else {
            return;
        };
        self.put(None, cx);
        if session.cancelled || self.disabled {
            self.value.set(session.start, window, cx);
            return;
        }
        let value = self.get(cx);
        if value != session.start
            && let Some(on_commit) = &self.on_commit
        {
            let source = session.source;
            on_commit(&Edit { value, source }, window, cx);
        }
    }

    /// End the gesture and put the value back.
    pub(crate) fn cancel(&self, window: &mut Window, cx: &mut App) {
        self.abandon(window, cx);
        self.finish(window, cx);
    }

    /// Put the value back, but hold on to the gesture until it ends on its own. This is what
    /// Escape does: a button that is still down must not start another edit.
    pub(crate) fn abandon(&self, window: &mut Window, cx: &mut App) {
        let Some(mut session) = self.session.read(cx).clone() else {
            return;
        };
        self.value.set(session.start.clone(), window, cx);
        session.cancelled = true;
        self.put(Some(session), cx);
    }

    /// A whole gesture in one go, such as a click or a reset.
    pub(crate) fn apply(&self, next: T, source: EditSource, window: &mut Window, cx: &mut App) {
        if self.disabled {
            return;
        }
        self.begin(source, None, window, cx);
        self.set(next, window, cx);
        self.finish(window, cx);
    }

    fn put(&self, next: Option<Session<T, D>>, cx: &mut App) {
        self.session.update(cx, |session, cx| {
            *session = next;
            cx.notify();
        });
    }
}

/// A drag along a travel that slows down while Shift is held.
///
/// Fine movement carries the origin along with the pointer, so that letting go of Shift does not
/// make the value jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Travel {
    /// The pixel that stands for the start of the travel.
    origin: f64,
    last: f64,
}

impl Travel {
    /// Start a drag at `pixel`. With Shift held it picks the handle up where it is, at `handle`
    /// pixels along the travel. Otherwise the handle jumps to the pointer.
    pub(crate) fn new(pixel: f64, handle: f64, fine: bool) -> Self {
        Self {
            origin: if fine { pixel - handle } else { 0.0 },
            last: pixel,
        }
    }

    /// Follow the pointer, and return how far along the travel it is, in pixels.
    pub(crate) fn follow(&mut self, pixel: f64, fine: bool) -> f64 {
        if fine {
            self.origin += (pixel - self.last) * (1.0 - FINE);
        }
        self.last = pixel;
        pixel - self.origin
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_drag_follows_the_pointer() {
        let mut travel = Travel::new(40.0, 10.0, false);
        assert_eq!(travel.follow(40.0, false), 40.0);
        assert_eq!(travel.follow(65.0, false), 65.0);
    }

    #[test]
    fn a_fine_drag_starts_at_the_handle_and_never_jumps() {
        let mut travel = Travel::new(40.0, 10.0, true);
        assert_eq!(travel.follow(40.0, true), 10.0);
        assert!((travel.follow(60.0, true) - 12.0).abs() < 1e-9);
        // Shift comes up. The next pixel counts in full, from where the handle was.
        assert!((travel.follow(61.0, false) - 13.0).abs() < 1e-9);
    }
}
