use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::control::Control;
use crate::internal::editor::{Editor, Setup, TYPING, editor_line};
use crate::internal::frame::{Regions, Shell};
use crate::internal::part::{Part, Region, Supplied, region};
use crate::internal::state::{Bindable, Handler};
use crate::readouts::{Binding, Counter, Label, Meter, Time};
use crate::theme::Theme;
use crate::types::{Edit, EditSource, Tone};

/// What a [`TextInput`] says at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextInputStatus {
    /// Waiting for someone to type.
    Ready,
    /// Someone is typing.
    Draft,
    /// Disabled.
    Locked,
}

impl TextInputStatus {
    fn name(self) -> &'static str {
        match self {
            Self::Ready => "READY",
            Self::Draft => "DRAFT",
            Self::Locked => "LOCKED",
        }
    }

    fn tone(self) -> Tone {
        match self {
            Self::Ready => Tone::Blue,
            Self::Draft => Tone::Pink,
            Self::Locked => Tone::Muted,
        }
    }
}

/// What a [`TextInput`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextInputReading {
    /// What the text is for.
    pub label: SharedString,
    /// The text.
    pub value: SharedString,
    /// Whether it ignores input.
    pub disabled: bool,
    /// What it says at its end.
    pub status: TextInputStatus,
}

/// The optional parts of a [`TextInput`]. All are off by default.
#[derive(Default)]
pub struct TextInputOm {
    label: Part<TextInputReading, Label>,
    shortcut: Supplied<TextInputReading, Binding>,
    token_count: Supplied<TextInputReading, Counter>,
    mode: Supplied<TextInputReading, Label>,
    budget: Supplied<TextInputReading, Meter>,
    target: Supplied<TextInputReading, Label>,
    last_submission: Supplied<TextInputReading, Time>,
    trace: Option<Region<TextInputReading>>,
}

impl TextInputOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show the label above the field.
    pub fn label(mut self, label: impl Into<Part<TextInputReading, Label>>) -> Self {
        self.label = label.into();
        self
    }

    /// Name the key that sends the text.
    pub fn shortcut(mut self, shortcut: impl Into<Supplied<TextInputReading, Binding>>) -> Self {
        self.shortcut = shortcut.into();
        self
    }

    /// Count tokens out of a limit.
    pub fn token_count(
        mut self,
        token_count: impl Into<Supplied<TextInputReading, Counter>>,
    ) -> Self {
        self.token_count = token_count.into();
        self
    }

    /// Say which mode the text is written in.
    pub fn mode(mut self, mode: impl Into<Supplied<TextInputReading, Label>>) -> Self {
        self.mode = mode.into();
        self
    }

    /// Show how much of a budget the text uses.
    pub fn budget(mut self, budget: impl Into<Supplied<TextInputReading, Meter>>) -> Self {
        self.budget = budget.into();
        self
    }

    /// Say where the text goes.
    pub fn target(mut self, target: impl Into<Supplied<TextInputReading, Label>>) -> Self {
        self.target = target.into();
        self
    }

    /// Show when the last text was sent.
    pub fn last_submission(
        mut self,
        last_submission: impl Into<Supplied<TextInputReading, Time>>,
    ) -> Self {
        self.last_submission = last_submission.into();
        self
    }

    /// Draw something about the text below everything else.
    pub fn trace<E: IntoElement>(
        mut self,
        draw: impl FnOnce(&TextInputReading, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.trace = Some(region(draw));
        self
    }
}

/// A field for one line of text.
///
/// It edits like the platform's own fields: select with the mouse or with Shift, double-click a
/// word, cut, copy, paste, undo, and type through an input method. `on_commit` runs on Enter and
/// when focus leaves, if the text changed. Enter then goes on to the elements around the field,
/// so an `on_key_down` there can send the text.
///
/// ```
/// use totemui::{Binding, TextInput, TextInputOm};
///
/// let message = TextInput::new("message", "Message", "Use shorter steps.")
///     .placeholder("Enter a message")
///     .on_commit(|edit, _, _| println!("{}", edit.value))
///     .om(TextInputOm::new().label(true).shortcut(Binding::key("ENTER")));
/// ```
#[derive(IntoElement)]
pub struct TextInput {
    id: ElementId,
    label: SharedString,
    value: SharedString,
    placeholder: SharedString,
    max_length: Option<usize>,
    auto_focus: bool,
    disabled: bool,
    on_change: Option<Handler<SharedString>>,
    on_commit: Option<Handler<Edit<SharedString>>>,
    on_submit: Option<Handler<SharedString>>,
    on_selection_change: Option<Handler<Range<usize>>>,
    on_focus: Option<Handler<bool>>,
    om: TextInputOm,
    shell: Shell<TextInputReading>,
}

impl TextInput {
    /// A field for `label`, containing `value`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            placeholder: SharedString::default(),
            max_length: None,
            auto_focus: false,
            disabled: false,
            on_change: None,
            on_commit: None,
            on_submit: None,
            on_selection_change: None,
            on_focus: None,
            om: TextInputOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the value: run this with each new one, and pass it back in `value`.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Run this on Enter and when focus leaves, if the text changed since the last time.
    pub fn on_commit(
        mut self,
        on_commit: impl Fn(&Edit<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(on_commit));
        self
    }

    /// Run this on Enter with the value, whether or not it changed. It is for sending a message or
    /// giving an answer, which a field should not do because focus left it.
    pub fn on_submit(
        mut self,
        on_submit: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_submit = Some(Rc::new(on_submit));
        self
    }

    /// Run this when the caret moves or the selection changes, with the selected bytes. An empty
    /// range is the caret.
    pub fn on_selection_change(
        mut self,
        on_selection_change: impl Fn(&Range<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Rc::new(on_selection_change));
        self
    }

    /// Run this with `true` when the field gets focus, and with `false` when it loses it.
    pub fn on_focus_change(
        mut self,
        on_focus_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_focus = Some(Rc::new(on_focus_change));
        self
    }

    /// What to show while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The most characters to accept. As on the web, one outside the basic plane, such as most
    /// emoji, counts as two.
    pub fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = Some(max_length);
        self
    }

    /// Take focus when the field first appears.
    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: TextInputOm) -> Self {
        self.om = om;
        self
    }
}

/// A row with a caption in front of it.
fn captioned(caption: &'static str) -> Div {
    row().child(Label::new(caption).tone(Tone::Muted))
}

fn row() -> Div {
    div().flex().items_center().gap(px(6.0))
}

impl Regions for TextInput {
    type Reading = TextInputReading;

    fn shell(&mut self) -> &mut Shell<TextInputReading> {
        &mut self.shell
    }
}

impl RenderOnce for TextInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self { id, disabled, .. } = self;
        let control = Control::new(&id, disabled, window, cx);
        let focus = control.focus_handle(cx);
        let value = Bindable::new(&id, self.value, self.on_change, window, cx);
        let editor = Editor::keyed(
            &id,
            value.get(cx),
            Setup {
                focus: focus.clone(),
                disabled,
                max_length: self.max_length,
                auto_focus: self.auto_focus,
                on_edit: {
                    let value = value.clone();
                    Rc::new(move |text, window, cx| value.set(text.clone(), window, cx))
                },
                on_select: self.on_selection_change,
            },
            window,
            cx,
        );
        let commit = {
            let (editor, on_commit) = (editor.downgrade(), self.on_commit);
            move |window: &mut Window, cx: &mut App| {
                let change = editor.update(cx, |editor, _| editor.take_change());
                if let Some(value) = change.ok().flatten()
                    && let Some(on_commit) = &on_commit
                    && !disabled
                {
                    let source = EditSource::Text;
                    on_commit(&Edit { value, source }, window, cx);
                }
            }
        };
        let (on_focus, on_submit) = (self.on_focus, self.on_submit);
        editor.update(cx, |editor, _| {
            let commit = commit.clone();
            editor.on_focus(move |focused, window, cx| {
                if !focused {
                    commit(window, cx);
                }
                if let Some(on_focus) = &on_focus {
                    on_focus(focused, window, cx);
                }
            });
        });

        let focused = !disabled && focus.is_focused(window) && window.is_window_active();
        let status = if disabled {
            TextInputStatus::Locked
        } else if focused && !editor.read(cx).has_selection() {
            TextInputStatus::Draft
        } else {
            TextInputStatus::Ready
        };
        let reading = TextInputReading {
            label: self.label,
            value: value.get(cx),
            disabled,
            status,
        };

        let (border, fill) = if focused {
            let draft = status == TextInputStatus::Draft;
            (theme.blue, if draft { theme.panel } else { theme.ink })
        } else if control.hovered() {
            (theme.muted, theme.panel)
        } else {
            (theme.line, theme.ink)
        };
        let line = editor_line(
            &id,
            &editor,
            self.placeholder.clone(),
            theme.blue,
            window,
            cx,
        );
        let field = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.0))
            .w(px(248.0))
            .p(px(10.0))
            .border(px(1.0))
            .border_color(border)
            .bg(fill)
            .child(line)
            .child(Label::new(status.name()).tone(status.tone()).inside());
        let field = control
            .attach(field, cx)
            .role(Role::TextInput)
            .aria_label(reading.label.clone())
            .aria_value(reading.value.clone())
            .aria_placeholder(self.placeholder)
            .when(!disabled, |field| {
                field
                    .cursor_text()
                    .key_context(TYPING)
                    .on_key_down(move |event, window, cx| {
                        let handled =
                            editor.update(cx, |editor, cx| editor.press(event, window, cx));
                        if handled {
                            cx.stop_propagation();
                        } else if event.keystroke.key == "enter" && !editor.read(cx).is_composing()
                        {
                            commit(window, cx);
                            if let Some(on_submit) = &on_submit {
                                cx.stop_propagation();
                                on_submit(&value.get(cx), window, cx);
                            }
                        }
                    })
            });

        let om = self.om;
        let text = reading.label.clone();
        let label = om.label.render_with(
            &reading,
            || Label::new(text),
            |label| label.tone_or(Tone::Muted),
            window,
            cx,
        );
        // Like a label in a browser, it puts focus in the field it names.
        let label = label.map(|label| {
            div().flex().child(label).when(!disabled, |label| {
                label.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.focus(&focus, cx);
                    window.prevent_default();
                })
            })
        });
        let count = |count: Counter| {
            row()
                .child(count)
                .child(Label::new("TOK").tone(Tone::Muted))
        };
        let token_count = om.token_count.render(&reading, count, window, cx);
        let bar = |meter: Meter| meter.scale_or(false);
        let budget = om.budget.render(&reading, bar, window, cx);
        let mode = |mode: Label| captioned("MODE").child(mode.tone_or(Tone::Green));
        let mode = om.mode.render(&reading, mode, window, cx);
        let target = |target: Label| captioned("TO").child(target);
        let target = om.target.render(&reading, target, window, cx);
        let shortcut = om.shortcut.render(&reading, |binding| binding, window, cx);
        let sent = |time: Time| captioned("SENT").child(time);
        let last_submission = om.last_submission.render(&reading, sent, window, cx);
        let trace: Option<AnyElement> = om.trace.map(|draw| draw(&reading, window, cx));

        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .children(label)
            .child(field)
            .children(token_count)
            .children(budget)
            .children(mode)
            .children(target)
            .children(shortcut)
            .children(last_submission)
            .children(trace);
        self.shell.wrap(&reading, core, window, cx)
    }
}
