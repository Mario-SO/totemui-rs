use gpui::{
    App, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window, div, px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::readouts::{Label, Quantity, Treatment, Value};
use crate::types::Tone;

/// The least width of a chip, and of a list of them.
pub(crate) const CHIP_WIDTH: f32 = 144.0;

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
    min_width: f32,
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
            min_width: CHIP_WIDTH,
            shell: Shell::default(),
        }
    }

    /// How the value stands out.
    pub fn treatment(mut self, treatment: Treatment) -> Self {
        self.reading.treatment = treatment;
        self
    }

    /// The least width in pixels. The value sits at its end. Without one it is 144, and with zero
    /// the chip is as wide as its words.
    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = min_width;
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
            .gap(px(8.0))
            .min_w(px(self.min_width))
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
