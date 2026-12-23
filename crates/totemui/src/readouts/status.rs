use std::rc::Rc;

use gpui::{App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::part::Supplied;
use crate::internal::text::{TIGHT, Text};
use crate::readouts::chip::CHIP_WIDTH;
use crate::readouts::{Chip, Quantity, Treatment};
use crate::theme::Theme;

/// A parameter in a [`Status`].
#[derive(Clone, Debug, PartialEq)]
pub struct StatusItem {
    /// What the value is.
    pub label: SharedString,
    /// The value.
    pub value: Quantity,
}

impl StatusItem {
    /// Show `value` under the name `label`.
    pub fn new(label: impl Into<SharedString>, value: impl Into<Quantity>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

impl<L: Into<SharedString>, V: Into<Quantity>> From<(L, V)> for StatusItem {
    fn from((label, value): (L, V)) -> Self {
        Self::new(label, value)
    }
}

/// How a [`Status`] was sampled: its rate and its depth.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusFooter {
    /// How often it was sampled.
    pub rate: Quantity,
    /// How finely it was sampled.
    pub depth: Quantity,
}

impl StatusFooter {
    /// Show this rate and depth.
    pub fn new(rate: impl Into<Quantity>, depth: impl Into<Quantity>) -> Self {
        Self {
            rate: rate.into(),
            depth: depth.into(),
        }
    }
}

/// What a [`Status`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusReading {
    /// The parameters.
    pub items: Rc<[StatusItem]>,
    /// How the values stand out.
    pub treatment: Treatment,
}

/// The optional parts of a [`Status`]. All are off by default.
#[derive(Default)]
pub struct StatusOm {
    footer: Supplied<StatusReading, StatusFooter>,
}

impl StatusOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add the rate and the depth below a rule.
    pub fn footer(mut self, footer: impl Into<Supplied<StatusReading, StatusFooter>>) -> Self {
        self.footer = footer.into();
        self
    }
}

/// The parameters of an instrument, one to a line.
///
/// ```
/// use totemui::{Status, StatusFooter, StatusItem, StatusOm};
///
/// let status = Status::new([StatusItem::new("GAIN", 0.72), StatusItem::new("GATE", "ON")])
///     .om(StatusOm::new().footer(StatusFooter::new(122, 49)));
/// ```
#[derive(IntoElement)]
pub struct Status {
    reading: StatusReading,
    min_width: f32,
    om: StatusOm,
    shell: Shell<StatusReading>,
}

impl Status {
    /// Show each parameter of `items`.
    pub fn new<I: Into<StatusItem>>(items: impl IntoIterator<Item = I>) -> Self {
        Self {
            reading: StatusReading {
                items: items.into_iter().map(Into::into).collect(),
                treatment: Treatment::Inverse,
            },
            min_width: CHIP_WIDTH,
            om: StatusOm::new(),
            shell: Shell::default(),
        }
    }

    /// How the values stand out.
    pub fn treatment(mut self, treatment: Treatment) -> Self {
        self.reading.treatment = treatment;
        self
    }

    /// The least width in pixels. The values sit at its end. Without one it is 144.
    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = min_width;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: StatusOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for Status {
    type Reading = StatusReading;

    fn shell(&mut self) -> &mut Shell<StatusReading> {
        &mut self.shell
    }
}

impl Readout for Status {}

impl RenderOnce for Status {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = self.reading;
        let words: Vec<String> = reading
            .items
            .iter()
            .map(|item| format!("{} {}", item.label, item.value.text()))
            .collect();
        let chips = reading.items.iter().map(|item| {
            Chip::new(item.label.clone(), item.value.clone())
                .treatment(reading.treatment)
                .min_width(self.min_width)
        });
        let parameters = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(2.0))
            .children(chips);

        let line = |name, value: Quantity, color| {
            Text::new(format!("{name}:{}", value.text()))
                .tracking(TIGHT)
                .color(color)
        };
        let (green, muted) = (theme.green, theme.muted);
        let lines = |StatusFooter { rate, depth }| {
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(line("RATE", rate, green))
                .child(line("DEPTH", depth, muted))
        };
        let footer = self.om.footer.render(&reading, lines, window, cx);

        let core = div()
            .min_w(px(self.min_width))
            .child(parameters)
            .children(footer.map(|footer| {
                div()
                    .mt(px(4.0))
                    .border_t(px(1.0))
                    .border_color(theme.line)
                    .pt(px(5.0))
                    .pb(px(2.0))
                    .child(footer)
            }));
        let announcement = Announcement::text(words.join(", "));
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
