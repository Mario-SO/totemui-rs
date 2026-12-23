use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::internal::art;
use crate::internal::control::{Control, Ringed, claim_activation};
use crate::internal::frame::{Regions, Shell};
use crate::internal::part::Supplied;
use crate::internal::pixels::Glyph;
use crate::internal::state::Handler;
use crate::internal::text::Text;
use crate::readouts::{Binding, Label, LabelOm, Live, Time, Value};
use crate::theme::Theme;
use crate::types::Tone;

/// What a [`Button`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ButtonReading {
    /// The text between the brackets.
    pub action: SharedString,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`Button`]. All are off by default.
#[derive(Default)]
pub struct ButtonOm {
    id: Supplied<ButtonReading, Label>,
    binding: Supplied<ButtonReading, Binding>,
    activity: Supplied<ButtonReading, Live>,
    target: Supplied<ButtonReading, SharedString>,
    count: Supplied<ButtonReading, Value>,
    last_trigger: Supplied<ButtonReading, Time>,
}

impl ButtonOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Put a number or a code above the button.
    pub fn id(mut self, id: impl Into<Supplied<ButtonReading, Label>>) -> Self {
        self.id = id.into();
        self
    }

    /// Name the key that does the same.
    pub fn binding(mut self, binding: impl Into<Supplied<ButtonReading, Binding>>) -> Self {
        self.binding = binding.into();
        self
    }

    /// Show whether the action is running.
    pub fn activity(mut self, activity: impl Into<Supplied<ButtonReading, Live>>) -> Self {
        self.activity = activity.into();
        self
    }

    /// Name what the action applies to.
    pub fn target(mut self, target: impl Into<Supplied<ButtonReading, SharedString>>) -> Self {
        self.target = target.into();
        self
    }

    /// Show how often it was pressed.
    pub fn count(mut self, count: impl Into<Supplied<ButtonReading, Value>>) -> Self {
        self.count = count.into();
        self
    }

    /// Show when it was last pressed.
    pub fn last_trigger(mut self, last_trigger: impl Into<Supplied<ButtonReading, Time>>) -> Self {
        self.last_trigger = last_trigger.into();
        self
    }
}

/// A button that runs an action.
///
/// ```
/// use totemui::{Binding, Button, ButtonOm};
///
/// let run = Button::new("run", "RUN")
///     .on_click(|_, _, _| println!("running"))
///     .om(ButtonOm::new().binding(Binding::key("R")).count(12));
/// ```
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    action: SharedString,
    name: Option<SharedString>,
    pressed: Option<bool>,
    disabled: bool,
    on_click: Option<Handler<ClickEvent>>,
    om: ButtonOm,
    shell: Shell<ButtonReading>,
}

impl Button {
    /// A button that says `action`.
    pub fn new(id: impl Into<ElementId>, action: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            action: action.into(),
            name: None,
            pressed: None,
            disabled: false,
            on_click: None,
            om: ButtonOm::new(),
            shell: Shell::default(),
        }
    }

    /// Run this on a click, and on Enter or Space.
    pub fn on_click(
        mut self,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(on_click));
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: ButtonOm) -> Self {
        self.om = om;
        self
    }

    /// Tell assistive technology what the button does, if its action alone does not say.
    pub fn aria_label(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Tell assistive technology whether what the button switches is on.
    pub fn aria_pressed(mut self, pressed: bool) -> Self {
        self.pressed = Some(pressed);
        self
    }
}

impl Regions for Button {
    type Reading = ButtonReading;

    fn shell(&mut self) -> &mut Shell<ButtonReading> {
        &mut self.shell
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let control = Control::new(&self.id, self.disabled, window, cx);
        let reading = ButtonReading {
            action: self.action,
            disabled: self.disabled,
        };
        let om = self.om;

        let (pressed, hovered) = (control.pressed(), control.hovered());
        let (bracket, text) = if pressed {
            (theme.ink, theme.ink)
        } else if hovered {
            (theme.paper, theme.pink)
        } else {
            (theme.pink, theme.paper)
        };
        let face = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(6.0))
            .py(px(3.0))
            .when(hovered, |face| face.bg(theme.panel))
            // A pressed face sinks by a pixel.
            .when(pressed, |face| face.bg(theme.pink).pt(px(4.0)).pb(px(2.0)))
            .child(Glyph::new(&art::BRACKET_OPEN).color(bracket))
            .child(Text::new(reading.action.clone()).lowered().color(text))
            .child(Glyph::new(&art::BRACKET_CLOSE).color(bracket));
        let button = div()
            .relative()
            .flex()
            .flex_none()
            .p(px(3.0))
            .child(face)
            .ringed(control.focus_visible(window) && !pressed, theme.pink);
        let button = control
            .attach(button, cx)
            .role(Role::Button)
            .aria_label(self.name.unwrap_or_else(|| reading.action.clone()))
            .when_some(self.pressed, |button, pressed| {
                button.aria_toggled(pressed.into())
            })
            .when(!self.disabled, |button| {
                button
                    .on_key_down(claim_activation)
                    .when_some(self.on_click, |button, on_click| {
                        button.on_click(move |event, window, cx| on_click(event, window, cx))
                    })
            });

        let numbered = |label: Label| label.tone_or(Tone::Blue).om_or(LabelOm::new().rule(true));
        let id = om.id.render(&reading, numbered, window, cx);
        let binding = om.binding.render(&reading, |binding| binding, window, cx);
        let activity = om.activity.render(&reading, |live| live, window, cx);
        let target = |target: SharedString| {
            div().min_h(px(28.0)).pl(px(16.0)).pr(px(1.0)).child(
                div()
                    .min_w(px(61.0))
                    .px(px(2.0))
                    .pb(px(2.0))
                    .border(px(1.0))
                    .border_color(theme.muted)
                    .bg(theme.ink)
                    .line_height(px(11.0))
                    .child(Text::new(target)),
            )
        };
        let target = om.target.render(&reading, target, window, cx);
        let captioned = |caption: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(Label::new(caption).tone(Tone::Muted))
        };
        let count = |value: Value| captioned("HITS").child(value);
        let count = om.count.render(&reading, count, window, cx);
        let last = |time: Time| captioned("LAST").child(time);
        let last_trigger = om.last_trigger.render(&reading, last, window, cx);

        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.0))
            .children(id)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(button)
                    .children(binding.map(|binding| div().pb(px(1.0)).child(binding))),
            )
            .children(activity)
            .children(target)
            .children(count)
            .children(last_trigger);
        self.shell.wrap(&reading, core, window, cx)
    }
}
