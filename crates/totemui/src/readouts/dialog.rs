use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window,
    anchored, deferred, div, point, prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, claim_activation, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::paragraph::Paragraph;
use crate::internal::state::{Bindable, Handler, key};
use crate::internal::text::Text;
use crate::theme::Theme;
use crate::{FocusNext, FocusPrevious};

/// How far a dialog stays from the edges of the window, both sides together.
const MARGIN: f32 = 24.0;

/// What a [`Dialog`] is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DialogTone {
    /// Something ordinary.
    #[default]
    Neutral,
    /// Something that cannot be undone.
    Danger,
}

/// What a [`Dialog`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogReading {
    /// The title.
    pub title: SharedString,
    /// Whether it is on screen.
    pub open: bool,
    /// What it is about.
    pub tone: DialogTone,
}

/// A question that has to be answered before anything else.
///
/// It covers the window, wherever it is in the tree. Tab stays inside it, and focus returns to
/// where it was once it closes. Escape, the close button and a click outside close it.
///
/// ```
/// use totemui::{Button, Dialog, DialogTone};
///
/// let erase = Dialog::new("erase", "ERASE THE TAPE", true)
///     .tone(DialogTone::Danger)
///     .message("This cannot be undone.")
///     .on_change(|open, _, _| println!("{open}"))
///     .action(Button::new("keep", "KEEP"))
///     .action(Button::new("yes", "ERASE"));
/// ```
#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    title: SharedString,
    open: bool,
    tone: DialogTone,
    on_change: Option<Handler<bool>>,
    message: Option<SharedString>,
    children: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    width: f32,
    shell: Shell<DialogReading>,
}

impl Dialog {
    /// A dialog called `title`, which is on screen while it is `open`.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, open: bool) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            open,
            tone: DialogTone::Neutral,
            on_change: None,
            message: None,
            children: Vec::new(),
            actions: Vec::new(),
            width: 340.0,
            shell: Shell::default(),
        }
    }

    /// Take over whether it is open: run this with `false` on Escape, the close button and a click
    /// outside, and pass the answer back in `open`.
    pub fn on_change(mut self, on_change: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// What it is about.
    pub fn tone(mut self, tone: DialogTone) -> Self {
        self.tone = tone;
        self
    }

    /// Say what this is about, in as many lines as it takes. Children follow it.
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Add a button along the bottom.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// The width in pixels of the space in the middle of the window that the dialog may fill, from
    /// the left. The default is 340. It shrinks to fit the window.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Regions for Dialog {
    type Reading = DialogReading;

    fn shell(&mut self) -> &mut Shell<DialogReading> {
        &mut self.shell
    }
}

/// Where the keyboard goes while a dialog is open, and where it was before.
struct Modal {
    focus: FocusHandle,
    open: bool,
    before: Option<FocusHandle>,
}

impl Modal {
    /// Move focus into a dialog that opens, to `first`, and back when it closes.
    fn follow(
        state: &Entity<Self>,
        open: bool,
        first: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        if state.read(cx).open == open {
            return;
        }
        let focused = window.focused(cx);
        let (focus, before) = state.update(cx, |modal, _| {
            modal.open = open;
            let before = modal.before.take();
            if open {
                modal.before = focused.clone();
            }
            (modal.focus.clone(), before)
        });
        if open {
            // A child that wants focus takes it from here when it is drawn.
            window.focus(first, cx);
        } else if focused.is_none() || focus.contains_focused(window, cx) {
            match before {
                Some(before) => window.focus(&before, cx),
                None => window.blur(cx),
            }
        }
    }
}

/// Take focus to the next tab stop inside `focus`, passing over the rest of the window.
fn cycle(focus: &FocusHandle, step: fn(&mut Window, &mut App), window: &mut Window, cx: &mut App) {
    // The close button is always a stop, so this ends.
    loop {
        step(window, cx);
        if focus.contains_focused(window, cx) {
            return;
        }
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let open = Bindable::new(&self.id, self.open, self.on_change, window, cx);
        let shown = open.get(cx);
        let button = Control::new(&key(&self.id, "close"), false, window, cx);
        let modal = window.use_keyed_state(key(&self.id, "modal"), cx, |_, cx| Modal {
            focus: cx.focus_handle(),
            open: false,
            before: None,
        });
        Modal::follow(&modal, shown, &button.focus_handle(cx), window, cx);
        if !shown {
            return div();
        }
        let focus = modal.read(cx).focus.clone();
        let close = move |window: &mut Window, cx: &mut App| open.set(false, window, cx);
        let accent = match self.tone {
            DialogTone::Neutral => theme.paper,
            DialogTone::Danger => theme.red,
        };

        let viewport = window.viewport_size();
        let width = px(self.width).min(viewport.width - px(MARGIN));

        let hovered = button.hovered();
        let sign = div()
            .relative()
            .flex_none()
            .px(px(8.0))
            .pt(px(4.0))
            .pb(px(2.0))
            .when(hovered, |sign| sign.bg(theme.ink).text_color(theme.paper))
            .child(Text::new("×"))
            .when(button.focus_visible(window), |sign| {
                let ring = div().absolute().inset(px(2.0));
                sign.child(ring.border(px(1.0)).border_color(theme.ink))
            });
        let sign = button
            .attach(sign, cx)
            .role(Role::Button)
            .aria_label("Close")
            .on_key_down(claim_activation)
            .on_click({
                let close = close.clone();
                move |_, window, cx| close(window, cx)
            });
        let title = div()
            .min_w_0()
            .px(px(8.0))
            .pt(px(4.0))
            .pb(px(2.0))
            .child(Paragraph::new(self.title.clone()));
        let title = div()
            .flex()
            .items_center()
            .justify_between()
            .bg(accent)
            .text_color(theme.ink)
            .child(title)
            .child(sign);

        let has_content = self.message.is_some() || !self.children.is_empty();
        let message = self.message.clone().map(Paragraph::new);
        let core = div()
            .max_w(width)
            .min_w_0()
            .border(px(1.0))
            .border_color(accent)
            .bg(theme.ink)
            .child(title)
            .when(has_content, |core| {
                let content = div().px(px(10.0)).py(px(12.0)).line_height(px(16.0));
                core.child(content.children(message).children(self.children))
            })
            .when(!self.actions.is_empty(), |core| {
                let row = div().flex().flex_wrap().justify_end().gap(px(6.0));
                core.child(row.px(px(6.0)).pb(px(8.0)).children(self.actions))
            });
        let reading = DialogReading {
            title: self.title.clone(),
            open: shown,
            tone: self.tone,
        };
        let dialog = div()
            .id(self.id.clone())
            .role(Role::Dialog)
            .aria_label(self.title)
            .when_some(self.message, |dialog, message| dialog.aria_value(message))
            .w(width)
            .max_h(viewport.height - px(MARGIN))
            .overflow_y_scroll()
            .occlude()
            .child(self.shell.wrap(&reading, core, window, cx));

        // The backdrop hears a click that starts and ends on it. Closing on the press would let
        // the rest of the click through to the window behind.
        let backdrop = div()
            .id(key(&self.id, "backdrop"))
            .absolute()
            .inset_0()
            .bg(theme.ink.opacity(0.8))
            .on_click({
                let close = close.clone();
                move |_, window, cx| close(window, cx)
            });
        let (next, previous) = (focus.clone(), focus.clone());
        let layer = div()
            .track_focus(&focus)
            .on_action(move |_: &FocusNext, window, cx| {
                cycle(&next, Window::focus_next, window, cx);
            })
            .on_action(move |_: &FocusPrevious, window, cx| {
                cycle(&previous, Window::focus_prev, window, cx);
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if is_plain(event) && event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    close(window, cx);
                }
            })
            .occlude()
            .w(viewport.width)
            .h(viewport.height)
            .flex()
            .items_center()
            .justify_center()
            .child(backdrop)
            .child(dialog);
        let layer = anchored().position(point(px(0.0), px(0.0))).child(layer);
        div().child(deferred(layer).with_priority(1))
    }
}
