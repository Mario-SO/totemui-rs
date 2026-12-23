use std::rc::Rc;

use gpui::{
    App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::internal::art;
use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::number::{self, places};
use crate::internal::part::Part;
use crate::internal::pixels::Glyph;
use crate::internal::range::expect;
use crate::internal::text::Text;
use crate::readouts::{Treatment, Value};
use crate::theme::Theme;
use crate::types::RangeError;

/// How a [`Delta`] is arranged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DeltaLayout {
    /// The difference follows the baseline.
    #[default]
    Inline,
    /// The difference goes below the baseline.
    Stacked,
}

/// What a [`Delta`] shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeltaReading {
    /// The value compared with.
    pub baseline: f64,
    /// The value now.
    pub current: f64,
    /// How far it moved, without floating point error.
    pub difference: f64,
    /// The arrangement.
    pub layout: DeltaLayout,
}

/// The optional parts of a [`Delta`]. All are off by default.
#[derive(Default)]
pub struct DeltaOm {
    current: Part<DeltaReading, Value>,
}

impl DeltaOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show the current value after the baseline.
    pub fn current(mut self, current: impl Into<Part<DeltaReading, Value>>) -> Self {
        self.current = current.into();
        self
    }
}

/// How far a value has moved from a baseline.
///
/// ```
/// use totemui::{Delta, DeltaOm};
///
/// let change = Delta::new(0.72, 0.96)
///     .format(|value| format!("{value:.2}"))
///     .om(DeltaOm::new().current(true));
/// ```
///
/// # Panics
///
/// If the difference is not finite.
#[derive(IntoElement)]
pub struct Delta {
    baseline: f64,
    current: f64,
    layout: DeltaLayout,
    format: number::Format,
    om: DeltaOm,
    shell: Shell<DeltaReading>,
}

impl Delta {
    /// Compare `current` with `baseline`.
    pub fn new(baseline: impl Into<f64>, current: impl Into<f64>) -> Self {
        Self {
            baseline: baseline.into(),
            current: current.into(),
            layout: DeltaLayout::Inline,
            format: Rc::new(number::text),
            om: DeltaOm::new(),
            shell: Shell::default(),
        }
    }

    /// The arrangement.
    pub fn layout(mut self, layout: DeltaLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Turn a number into text. The difference gets a sign if the text lacks one.
    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: DeltaOm) -> Self {
        self.om = om;
        self
    }

    /// Follow the control this delta is part of.
    pub(crate) fn follow(mut self, current: f64) -> Self {
        self.current = current;
        self
    }
}

/// Subtract, and round to the finer precision of the two inputs.
fn change(current: f64, baseline: f64) -> Result<f64, RangeError> {
    let difference = current - baseline;
    if !difference.is_finite() {
        return Err(RangeError::new("Expected a finite difference"));
    }
    let precision = places(current).max(places(baseline)).max(0) as usize;
    let rounded = if precision <= 100 {
        format!("{difference:.precision$}").parse().ok()
    } else {
        Some(number::tidy(difference))
    };
    // Adding zero turns -0 into 0.
    Ok(rounded.unwrap_or(difference) + 0.0)
}

fn signed(difference: f64, text: String) -> String {
    if difference > 0.0 && !text.starts_with('+') {
        format!("+{text}")
    } else if difference < 0.0 && !text.contains(['-', '−']) {
        format!("-{text}")
    } else {
        text
    }
}

impl Regions for Delta {
    type Reading = DeltaReading;

    fn shell(&mut self) -> &mut Shell<DeltaReading> {
        &mut self.shell
    }
}

impl Readout for Delta {}

impl RenderOnce for Delta {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            baseline,
            current,
            layout,
            format,
            ..
        } = self;
        let difference = expect("Delta", change(current, baseline));
        let reading = DeltaReading {
            baseline,
            current,
            difference,
            layout,
        };
        let change = signed(difference, format(difference));
        let announcement = Announcement::text(format!("{}, {change}", format(baseline)));

        let detail = self.om.current.render_with(
            &reading,
            || Value::new(current).treatment(Treatment::Plain),
            |value| value.format_or(format.clone()),
            window,
            cx,
        );
        let comparison = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(Value::new(format(baseline)).treatment(Treatment::Plain))
            .children(detail.map(|detail| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(Glyph::new(&art::ARROW).color(theme.muted))
                    .child(detail)
            }));
        let core = div()
            .flex()
            .map(|core| match layout {
                DeltaLayout::Inline => core.items_center().gap(px(4.0)),
                DeltaLayout::Stacked => core.flex_col().items_start().gap(px(2.0)),
            })
            .child(comparison)
            .child(
                div()
                    .flex()
                    .items_center()
                    .text_color(theme.muted)
                    .child(Text::new("(").lowered())
                    .child(Value::new(change).treatment(Treatment::Accent))
                    .child(Text::new(")").lowered()),
            );
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtracts_without_floating_point_error() {
        assert_eq!(change(0.3, 0.1), Ok(0.2));
        assert_eq!(change(1e-7, 3e-7), Ok(-2e-7));
        assert_eq!(change(5.0, 5.0).map(f64::is_sign_positive), Ok(true));
        assert!(change(f64::MAX, f64::MIN).is_err());
    }

    #[test]
    fn signs_the_difference_once() {
        assert_eq!(signed(3.0, "3".into()), "+3");
        assert_eq!(signed(3.0, "+3".into()), "+3");
        assert_eq!(signed(-3.0, "3 DB".into()), "-3 DB");
        assert_eq!(signed(-3.0, "−3".into()), "−3");
        assert_eq!(signed(0.0, "0".into()), "0");
    }
}
