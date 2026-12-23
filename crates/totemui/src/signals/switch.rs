use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, StatefulInteractiveElement, Styled, Toggled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::art;
use crate::internal::control::{Control, Ringed, claim_activation, click_source};
use crate::internal::frame::{Regions, Shell};
use crate::internal::part::{Part, Supplied};
use crate::internal::pixels::{Pen, Turn, drawing};
use crate::internal::state::{Bindable, Handler, key};
use crate::readouts::{Binding, Label, Live, StateLamp, Time};
use crate::theme::Theme;
use crate::types::{Edit, Tone};

/// What a [`Switch`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchReading {
    /// What it switches.
    pub label: SharedString,
    /// Whether it is on.
    pub checked: bool,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`Switch`]. All are off by default.
#[derive(Default)]
pub struct SwitchOm {
    label: Part<SwitchReading, Label>,
    binding: Supplied<SwitchReading, Binding>,
    state: Part<SwitchReading, StateLamp>,
    activity: Supplied<SwitchReading, Live>,
    effect: Supplied<SwitchReading, Label>,
    last_change: Supplied<SwitchReading, Time>,
}

impl SwitchOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show the label above the switch. Clicking it switches too.
    pub fn label(mut self, label: impl Into<Part<SwitchReading, Label>>) -> Self {
        self.label = label.into();
        self
    }

    /// Name the key that does the same.
    pub fn binding(mut self, binding: impl Into<Supplied<SwitchReading, Binding>>) -> Self {
        self.binding = binding.into();
        self
    }

    /// Show a lamp that is on or off with the switch.
    pub fn state(mut self, state: impl Into<Part<SwitchReading, StateLamp>>) -> Self {
        self.state = state.into();
        self
    }

    /// Show whether what it switches is running.
    pub fn activity(mut self, activity: impl Into<Supplied<SwitchReading, Live>>) -> Self {
        self.activity = activity.into();
        self
    }

    /// Say what switching does.
    pub fn effect(mut self, effect: impl Into<Supplied<SwitchReading, Label>>) -> Self {
        self.effect = effect.into();
        self
    }

    /// Show when it last switched.
    pub fn last_change(mut self, last_change: impl Into<Supplied<SwitchReading, Time>>) -> Self {
        self.last_change = last_change.into();
        self
    }
}

/// A contact that is open or closed.
///
/// ```
/// use totemui::{Edit, Switch, SwitchOm};
///
/// let armed = Switch::new("arm", "ARM", false)
///     .on_commit(|edit: &Edit<bool>, _, _| println!("armed: {}", edit.value))
///     .om(SwitchOm::new().label(true).state(true));
/// ```
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    label: SharedString,
    checked: bool,
    on_change: Option<Handler<bool>>,
    on_commit: Option<Handler<Edit<bool>>>,
    disabled: bool,
    om: SwitchOm,
    shell: Shell<SwitchReading>,
}

impl Switch {
    /// A switch for `label`, on when `checked`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            checked,
            on_change: None,
            on_commit: None,
            disabled: false,
            om: SwitchOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the value: run this with each new one, and pass it back in `checked`.
    pub fn on_change(mut self, on_change: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Run this after it switches.
    pub fn on_commit(
        mut self,
        on_commit: impl Fn(&Edit<bool>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(on_commit));
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: SwitchOm) -> Self {
        self.om = om;
        self
    }
}

/// The colors of the parts of a switch.
#[derive(Clone, Copy)]
struct Look {
    lead: Hsla,
    contact: Hsla,
    terminal: Hsla,
    hint: Option<Hsla>,
    ink: Hsla,
}

impl Look {
    fn new(theme: &Theme, checked: bool, hovered: bool, pressed: bool) -> Self {
        let terminal = match (checked, hovered, pressed) {
            (true, _, true) => theme.paper,
            (false, _, true) => theme.red,
            (true, _, _) => theme.green,
            (false, true, _) => theme.paper,
            (false, false, _) => theme.muted,
        };
        let open = if pressed {
            theme.red
        } else if hovered {
            theme.paper
        } else {
            theme.muted
        };
        Self {
            lead: theme.muted,
            contact: if checked { terminal } else { open },
            terminal,
            hint: (hovered || pressed).then_some(theme.green),
            ink: theme.ink,
        }
    }

    fn draw(self, pen: &mut Pen, checked: bool) {
        pen.rect(3.0, 15.0, 7.0, 2.0, self.lead);
        pen.rect(42.0, 15.0, 7.0, 2.0, self.lead);
        if checked {
            pen.rect(13.0, 15.0, 26.0, 2.0, self.contact);
        } else {
            pen.art(14.0, 6.0, &art::CONTACT, Turn::None, self.contact);
        }
        if let Some(hint) = self.hint {
            pen.rect(24.0, if checked { 9.0 } else { 5.0 }, 5.0, 2.0, hint);
        }
        for (x, live) in [(9.0, true), (35.0, checked)] {
            pen.rect(x, 12.0, 8.0, 8.0, self.terminal);
            pen.rect(x + 2.0, 14.0, 4.0, 4.0, self.ink);
            if live {
                pen.rect(x + 3.0, 15.0, 2.0, 2.0, self.terminal);
            }
        }
    }
}

impl Regions for Switch {
    type Reading = SwitchReading;

    fn shell(&mut self) -> &mut Shell<SwitchReading> {
        &mut self.shell
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self { id, disabled, .. } = self;
        let control = Control::new(&id, disabled, window, cx);
        let value = Bindable::new(&id, self.checked, self.on_change, window, cx);
        let checked = value.get(cx);
        let reading = SwitchReading {
            label: self.label,
            checked,
            disabled,
        };
        let om = self.om;

        let on_commit = self.on_commit;
        let toggle = Rc::new(
            move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                let next = !value.get(cx);
                value.set(next, window, cx);
                if let Some(on_commit) = &on_commit {
                    let edit = Edit {
                        value: next,
                        source: click_source(event),
                    };
                    on_commit(&edit, window, cx);
                }
            },
        );

        let (hovered, pressed) = (control.hovered(), control.pressed());
        let look = Look::new(&theme, checked, hovered, pressed);
        let button = div()
            .relative()
            .flex_none()
            .when(hovered && !pressed, |button| button.bg(theme.panel))
            .child(drawing(52.0, 28.0, move |pen, _| look.draw(pen, checked)))
            .ringed(control.focus_visible(window) && !pressed, theme.green);
        let button = control
            .attach(button, cx)
            .role(Role::Switch)
            .aria_label(reading.label.clone())
            .aria_toggled(if checked {
                Toggled::True
            } else {
                Toggled::False
            })
            .when(!disabled, |button| {
                let toggle = toggle.clone();
                button
                    .on_key_down(claim_activation)
                    .on_click(move |event, window, cx| toggle(event, window, cx))
            });

        let text = reading.label.clone();
        let label = om
            .label
            .render(&reading, || Label::new(text), window, cx)
            .map(|label| {
                div()
                    .id(key(&id, "label"))
                    .mb(px(6.0))
                    .child(label)
                    .when(!disabled, |label| {
                        label
                            .cursor_pointer()
                            .on_click(move |event, window, cx| toggle(event, window, cx))
                    })
            });
        let beside = || div().flex().items_center().h(px(28.0));
        let binding = om.binding.render(&reading, |binding| binding, window, cx);
        let state = om
            .state
            .render(&reading, || StateLamp::new(checked), window, cx);
        let activity = om.activity.render(&reading, |live| live, window, cx);
        let muted = |label: Label| label.tone_or(Tone::Muted);
        let effect = om.effect.render(&reading, muted, window, cx);
        let changed = |time: Time| {
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(Label::new("CHANGED").tone(Tone::Muted))
                .child(time)
        };
        let last_change = om.last_change.render(&reading, changed, window, cx);

        let row = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(button)
            .children(binding.map(|binding| beside().child(binding)))
            .children(state.map(|state| beside().pb(px(1.0)).child(state)));
        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .children(label)
                    .child(row),
            )
            .children(activity)
            .children(effect)
            .children(last_change);
        self.shell.wrap(&reading, core, window, cx)
    }
}
