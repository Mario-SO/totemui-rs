use std::rc::Rc;

use gpui::{
    App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::frame::{Announcement, FONT_SIZE, Readout, Regions, Shell};
use crate::internal::number;
use crate::internal::part::{Supplied, SuppliedKind};
use crate::internal::text::{TRACKING, Text};
use crate::readouts::Label;
use crate::theme::Theme;
use crate::types::Tone;

/// How a value stands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Treatment {
    /// Dark text on a bright box.
    #[default]
    Inverse,
    /// Bright text.
    Plain,
    /// Blue text.
    Accent,
}

/// A number, or text that stands in for one.
#[derive(Clone, Debug, PartialEq)]
pub enum Quantity {
    /// A number.
    Number(f64),
    /// Text, shown as it is.
    Text(SharedString),
}

impl Quantity {
    pub(crate) fn text(&self) -> SharedString {
        match self {
            Self::Number(value) => number::text(*value).into(),
            Self::Text(text) => text.clone(),
        }
    }
}

macro_rules! quantity_from {
    ($($number:ty),*) => {$(
        impl From<$number> for Quantity {
            fn from(value: $number) -> Self {
                Self::Number(value as f64)
            }
        }

        impl<R> From<$number> for Supplied<R, Value> {
            fn from(value: $number) -> Self {
                Value::new(value).into()
            }
        }
    )*};
}

quantity_from!(f64, f32, i32, u32, usize);

macro_rules! quantity_from_text {
    ($($text:ty),*) => {$(
        impl From<$text> for Quantity {
            fn from(text: $text) -> Self {
                Self::Text(text.into())
            }
        }
    )*};
}

quantity_from_text!(&'static str, String, SharedString);

/// What a [`Value`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueReading {
    /// The value before formatting.
    pub value: Quantity,
    /// The text on screen.
    pub text: SharedString,
    /// How it stands out.
    pub treatment: Treatment,
}

/// The optional parts of a [`Value`]. All are off by default.
#[derive(Default)]
pub struct ValueOm {
    prefix: Supplied<ValueReading, Label>,
    unit: Supplied<ValueReading, Label>,
}

impl ValueOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Say what the value is, in front of it.
    pub fn prefix(mut self, prefix: impl Into<Supplied<ValueReading, Label>>) -> Self {
        self.prefix = prefix.into();
        self
    }

    /// Say what the value is measured in, after it.
    pub fn unit(mut self, unit: impl Into<Supplied<ValueReading, Label>>) -> Self {
        self.unit = unit.into();
        self
    }
}

/// A number, or the text that stands in for one.
///
/// ```
/// use totemui::{Treatment, Value, ValueOm};
///
/// let gain = Value::new(70).om(ValueOm::new().unit("%"));
/// let pan = Value::new(-0.25)
///     .treatment(Treatment::Plain)
///     .format(|value| format!("{value:+.2}"));
/// ```
#[derive(IntoElement)]
pub struct Value {
    value: Quantity,
    format: Option<number::Format>,
    treatment: Option<Treatment>,
    scale: u8,
    om: ValueOm,
    shell: Shell<ValueReading>,
}

impl Value {
    /// Show `value`.
    pub fn new(value: impl Into<Quantity>) -> Self {
        Self {
            value: value.into(),
            format: None,
            treatment: None,
            scale: 1,
            om: ValueOm::new(),
            shell: Shell::default(),
        }
    }

    /// Turn a number into text. Text is left alone.
    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(format));
        self
    }

    /// How the value stands out.
    pub fn treatment(mut self, treatment: Treatment) -> Self {
        self.treatment = Some(treatment);
        self
    }

    /// Draw the value this many times as large, for a clock or a title. Its captions keep their
    /// size.
    pub fn scale(mut self, scale: u8) -> Self {
        self.scale = scale.max(1);
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: ValueOm) -> Self {
        self.om = om;
        self
    }

    /// Set a treatment for a value that has none.
    pub(crate) fn treatment_or(mut self, treatment: Treatment) -> Self {
        self.treatment.get_or_insert(treatment);
        self
    }

    /// Set a format for a value that has none.
    pub(crate) fn format_or(mut self, format: number::Format) -> Self {
        self.format.get_or_insert(format);
        self
    }

    /// Say what a value is, if it does not say so itself.
    pub(crate) fn prefix_or(mut self, prefix: &'static str) -> Self {
        if !self.om.prefix.is_on() {
            self.om = self.om.prefix(prefix);
        }
        self
    }

    /// Say what a value is measured in, if it does not say so itself.
    pub(crate) fn unit_or(mut self, unit: &'static str) -> Self {
        if !self.om.unit.is_on() {
            self.om = self.om.unit(unit);
        }
        self
    }

    /// Say what the value is, and what it is measured in.
    pub(crate) fn captioned(mut self, prefix: &'static str, unit: Option<SharedString>) -> Self {
        self.om = ValueOm::new().prefix(prefix).unit(unit);
        self
    }

    /// The unit, if it is a plain label.
    pub(crate) fn unit_text(&self) -> Option<SharedString> {
        match &self.om.unit.0 {
            SuppliedKind::Given(label) => Some(label.plain_text().clone()),
            SuppliedKind::Off | SuppliedKind::Custom(_) => None,
        }
    }
}

impl Regions for Value {
    type Reading = ValueReading;

    fn shell(&mut self) -> &mut Shell<ValueReading> {
        &mut self.shell
    }
}

impl Readout for Value {}

impl RenderOnce for Value {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let treatment = self.treatment.unwrap_or_default();
        let text = match (&self.value, &self.format) {
            (Quantity::Number(value), Some(format)) => format(*value).into(),
            (value, _) => value.text(),
        };
        let reading = ValueReading {
            value: self.value,
            text: text.clone(),
            treatment,
        };
        let mut caption = |part: Supplied<ValueReading, Label>| {
            let finish = |label: Label| label.tone_or(Tone::Muted).inside();
            part.render(&reading, finish, window, cx)
                .map(|caption| div().flex().flex_none().pb(px(2.0)).child(caption))
        };
        let prefix = caption(self.om.prefix);
        let unit = caption(self.om.unit);

        let scale = f32::from(self.scale);

        let core = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .children(prefix)
            .child(
                div()
                    .flex_none()
                    .px(px(2.0 * scale))
                    .py(px(scale))
                    .text_size(px(FONT_SIZE * scale))
                    .line_height(px(11.0 * scale))
                    .text_color(match treatment {
                        Treatment::Inverse => theme.ink,
                        Treatment::Plain => theme.paper,
                        Treatment::Accent => theme.blue,
                    })
                    .when(treatment == Treatment::Inverse, |value| {
                        value.bg(theme.paper)
                    })
                    .child(Text::new(text.clone()).tracking(TRACKING * scale)),
            )
            .children(unit);
        self.shell
            .announce(&reading, Announcement::text(text), core, window, cx)
    }
}
