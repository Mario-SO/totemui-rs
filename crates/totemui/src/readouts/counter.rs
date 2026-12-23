use std::rc::Rc;

use gpui::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, px};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::number;
use crate::internal::part::Part;
use crate::internal::text::Text;
use crate::readouts::{Treatment, Value};
use crate::theme::Theme;

/// How a [`Counter`] is arranged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CounterLayout {
    /// The total follows the count.
    #[default]
    Inline,
    /// The total goes below the count.
    Stacked,
}

/// What a [`Counter`] shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CounterReading {
    /// How many there are.
    pub current: f64,
    /// How many there can be.
    pub total: f64,
    /// How many are left. Negative past the total.
    pub remaining: f64,
    /// The arrangement.
    pub layout: CounterLayout,
}

/// The optional parts of a [`Counter`]. All are off by default.
#[derive(Default)]
pub struct CounterOm {
    remaining: Part<CounterReading, Value>,
}

impl CounterOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show how many are left.
    pub fn remaining(mut self, remaining: impl Into<Part<CounterReading, Value>>) -> Self {
        self.remaining = remaining.into();
        self
    }
}

/// A count out of a total.
///
/// ```
/// use totemui::{Counter, CounterOm};
///
/// let tokens = Counter::new(700, 1000).om(CounterOm::new().remaining(true));
/// ```
#[derive(IntoElement)]
pub struct Counter {
    current: f64,
    total: f64,
    layout: CounterLayout,
    format: number::Format,
    om: CounterOm,
    shell: Shell<CounterReading>,
}

impl Counter {
    /// Count `current` out of `total`.
    pub fn new(current: impl Into<f64>, total: impl Into<f64>) -> Self {
        Self {
            current: current.into(),
            total: total.into(),
            layout: CounterLayout::Inline,
            format: Rc::new(number::text),
            om: CounterOm::new(),
            shell: Shell::default(),
        }
    }

    /// The arrangement.
    pub fn layout(mut self, layout: CounterLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Turn a number into text.
    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: CounterOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for Counter {
    type Reading = CounterReading;

    fn shell(&mut self) -> &mut Shell<CounterReading> {
        &mut self.shell
    }
}

impl Readout for Counter {}

impl RenderOnce for Counter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            current,
            total,
            layout,
            format,
            ..
        } = self;
        let remaining = total - current;
        let reading = CounterReading {
            current,
            total,
            remaining,
            layout,
        };
        let announcement = Announcement::text(format!("{} / {}", format(current), format(total)));

        let caption = |text| Text::new(text).lowered().color(theme.muted);
        let left = |value: Value| {
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(
                    value
                        .treatment_or(Treatment::Plain)
                        .format_or(format.clone()),
                )
                .child(caption("REMAINING"))
        };
        let detail =
            self.om
                .remaining
                .render_with(&reading, || Value::new(remaining), left, window, cx);
        let plain = |number| Value::new(format(number)).treatment(Treatment::Plain);
        let total = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .child(caption("/"))
            .child(plain(total));
        let count = div().flex().child(plain(current)).child(total);
        let core = match layout {
            CounterLayout::Inline => div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(count.items_center().gap(px(2.0)))
                .children(detail),
            CounterLayout::Stacked => div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(4.0))
                .child(count.flex_col().items_end())
                .children(detail.map(|detail| div().pb(px(1.0)).child(detail))),
        };
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
