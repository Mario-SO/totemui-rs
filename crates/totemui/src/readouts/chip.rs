use gpui::{
    App, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window, div, px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::readouts::{Label, Quantity, Treatment, Value};
use crate::types::Tone;

/// What a [`Chip`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ChipReading {
    /// What the value is.
    pub label: SharedString,
    /// The value.
    pub value: Quantity,
    /// How the value stands out.
    pub treatment: Treatment,
}

/// A parameter and its value at the two ends of a line.
///
/// ```
/// use totemui::{Chip, Treatment};
///
/// let gain = Chip::new("GAIN", 0.72).treatment(Treatment::Accent);
/// ```
#[derive(IntoElement)]
pub struct Chip {
    reading: ChipReading,
    shell: Shell<ChipReading>,
}

impl Chip {
    /// Show `value` under the name `label`.
    pub fn new(label: impl Into<SharedString>, value: impl Into<Quantity>) -> Self {
        Self {
            reading: ChipReading {
                label: label.into(),
                value: value.into(),
                treatment: Treatment::Inverse,
            },
            shell: Shell::default(),
        }
    }

    /// How the value stands out.
    pub fn treatment(mut self, treatment: Treatment) -> Self {
        self.reading.treatment = treatment;
        self
    }
}

impl Regions for Chip {
    type Reading = ChipReading;

    fn shell(&mut self) -> &mut Shell<ChipReading> {
        &mut self.shell
    }
}

impl Readout for Chip {}

impl RenderOnce for Chip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ChipReading {
            label,
            value,
            treatment,
        } = self.reading.clone();
        let announcement = Announcement::new(Role::Label, label.clone()).value(value.text());
        let core = div()
            .flex()
            .justify_between()
            .items_start()
            .min_w(px(144.0))
            .h(px(15.0))
            .child(Label::new(label).tone(Tone::Muted))
            .child(
                div()
                    .mt(px(1.0))
                    .child(Value::new(value).treatment(treatment)),
            );
        self.shell
            .announce(&self.reading, announcement, core, window, cx)
    }
}
