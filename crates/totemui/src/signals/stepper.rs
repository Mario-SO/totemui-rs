use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::internal::art;
use crate::internal::control::{DISABLED_OPACITY, click_source};
use crate::internal::frame::{Readout, Regions, Shell};
use crate::internal::number::{self, Format};
use crate::internal::part::{Part, PartKind, Supplied};
use crate::internal::pixels::Glyph;
use crate::internal::range::{expect, setting};
use crate::internal::state::{Bindable, Handler, key};
use crate::readouts::{Binding, Delta, Label, Treatment, Value};
use crate::signals::Button;
use crate::theme::Theme;
use crate::types::Edit;

/// What a [`Stepper`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct StepperReading {
    /// What it sets.
    pub label: SharedString,
    /// The value, on a step and in range.
    pub value: f64,
    /// The least it can be.
    pub min: f64,
    /// The most it can be.
    pub max: f64,
    /// How far one press goes.
    pub step: f64,
    /// Where it started, if it says so.
    pub default_value: Option<f64>,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`Stepper`]. All are off by default.
#[derive(Default)]
pub struct StepperOm {
    label: Part<StepperReading, Label>,
    limits: Part<StepperReading, (Value, Value)>,
    default_value: Part<StepperReading, Value>,
    delta: Supplied<StepperReading, Delta>,
    binding: Supplied<StepperReading, Binding>,
}

impl StepperOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show the label above the buttons.
    pub fn label(mut self, label: impl Into<Part<StepperReading, Label>>) -> Self {
        self.label = label.into();
        self
    }

    /// Show the least and the most it can be.
    pub fn limits(mut self, limits: impl Into<Part<StepperReading, (Value, Value)>>) -> Self {
        self.limits = limits.into();
        self
    }

    /// Show the default value, if the stepper has one.
    pub fn default_value(mut self, default_value: impl Into<Part<StepperReading, Value>>) -> Self {
        self.default_value = default_value.into();
        self
    }

    /// Show how far the value has moved. The delta follows the stepper.
    pub fn delta(mut self, delta: impl Into<Supplied<StepperReading, Delta>>) -> Self {
        self.delta = delta.into();
        self
    }

    /// Name a key that steps it.
    pub fn binding(mut self, binding: impl Into<Supplied<StepperReading, Binding>>) -> Self {
        self.binding = binding.into();
        self
    }
}

/// A value that moves one step at a time.
///
/// ```
/// use totemui::{Stepper, StepperOm};
///
/// let voices = Stepper::new("voices", "VOICES", 8)
///     .range(1, 16)
///     .default_value(8)
///     .format(|voices| format!("{voices:02}"))
///     .om(StepperOm::new().label(true).limits(true).default_value(true));
/// ```
///
/// # Panics
///
/// If the range is empty, or the step is not positive.
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    label: SharedString,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    default_value: Option<f64>,
    format: Format,
    on_change: Option<Handler<f64>>,
    on_commit: Option<Handler<Edit<f64>>>,
    disabled: bool,
    om: StepperOm,
    shell: Shell<StepperReading>,
}

impl Stepper {
    /// A stepper for `label`, at `value`. It goes from 0 to 100 in steps of 1.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<f64>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            default_value: None,
            format: Rc::new(number::text),
            on_change: None,
            on_commit: None,
            disabled: false,
            om: StepperOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the value: run this with each new one, and pass it back in `value`.
    pub fn on_change(mut self, on_change: impl Fn(&f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Run this after every step.
    pub fn on_commit(
        mut self,
        on_commit: impl Fn(&Edit<f64>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(on_commit));
        self
    }

    /// The least and the most it can be.
    pub fn range(mut self, min: impl Into<f64>, max: impl Into<f64>) -> Self {
        (self.min, self.max) = (min.into(), max.into());
        self
    }

    /// How far one press goes.
    pub fn step(mut self, step: impl Into<f64>) -> Self {
        self.step = step.into();
        self
    }

    /// Say where the value started. [`StepperOm::default_value`] shows it.
    pub fn default_value(mut self, value: impl Into<f64>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    /// Turn a value into text.
    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: StepperOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for Stepper {
    type Reading = StepperReading;

    fn shell(&mut self) -> &mut Shell<StepperReading> {
        &mut self.shell
    }
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            id,
            min,
            max,
            step,
            disabled,
            format,
            ..
        } = self;
        let settle = move |value: f64| setting(value, min, max, step);
        let bound = Bindable::new(&id, self.value, self.on_change, window, cx);
        let value = expect("Stepper", settle(bound.get(cx)));
        let reading = StepperReading {
            label: self.label,
            value,
            min,
            max,
            step,
            default_value: self.default_value,
            disabled,
        };

        let on_commit = self.on_commit;
        let change = |direction: f64| {
            let (bound, on_commit) = (bound.clone(), on_commit.clone());
            move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                // The range was checked above, so these only fail if the value is not a number.
                let Ok(from) = settle(bound.get(cx)) else {
                    return;
                };
                let Ok(next) = settle(from + direction * step) else {
                    return;
                };
                if from == next {
                    return;
                }
                bound.set(next, window, cx);
                if let Some(on_commit) = &on_commit {
                    let source = click_source(event);
                    on_commit(
                        &Edit {
                            value: next,
                            source,
                        },
                        window,
                        cx,
                    );
                }
            }
        };
        let less = Button::new(key(&id, "less"), "-")
            .aria_label(format!("Decrease {}", reading.label))
            .disabled(disabled || value <= min)
            .on_click(change(-1.0));
        let more = Button::new(key(&id, "more"), "+")
            .aria_label(format!("Increase {}", reading.label))
            .disabled(disabled || value >= max)
            .on_click(change(1.0));
        let shown = Value::new(format(value)).id(key(&id, "text"));
        let group = div()
            .id(id.clone())
            .role(Role::Group)
            .aria_label(reading.label.clone())
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(less)
            .child(
                div()
                    .flex()
                    .when(disabled, |value| value.opacity(DISABLED_OPACITY))
                    .child(shown),
            )
            .child(more);

        let om = self.om;
        let text = reading.label.clone();
        let label = om.label.render(&reading, || Label::new(text), window, cx);
        let captioned = |value: Value, prefix| {
            value
                .treatment_or(Treatment::Plain)
                .format_or(format.clone())
                .prefix_or(prefix)
        };
        let ends = |(min, max): (Value, Value)| {
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(captioned(min, "MIN"))
                .child(captioned(max, "MAX"))
        };
        let limits = || (Value::new(min), Value::new(max));
        let limits = om.limits.render_with(&reading, limits, ends, window, cx);
        // Without a default there is nothing to show, except what the caller draws.
        let default = match om.default_value {
            Part(PartKind::On | PartKind::With(_)) if reading.default_value.is_none() => {
                Part::default()
            }
            default => default,
        };
        let home = |value: Value| {
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(Glyph::new(&art::HOME).color(theme.pink))
                .child(captioned(value, "DEFAULT"))
        };
        let base = || Value::new(reading.default_value.unwrap_or_default());
        let default = default.render_with(&reading, base, home, window, cx);
        let follow = |delta: Delta| delta.follow(value);
        let delta = om.delta.render(&reading, follow, window, cx);
        let binding = om.binding.render(&reading, |binding| binding, window, cx);

        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.0))
            .children(label)
            .child(group)
            .children(limits)
            .children(default)
            .children(delta)
            .children(binding);
        self.shell.wrap(&reading, core, window, cx)
    }
}
