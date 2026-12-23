use gpui::{App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::part::{Part, PartKind};
use crate::internal::text::{TIGHT, Text};
use crate::readouts::Label;
use crate::theme::Theme;

/// The color of a [`Callout`]'s bracket and its first line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CalloutAccent {
    /// The color of text.
    #[default]
    Neutral,
    /// Blue.
    Signal,
    /// Pink.
    Secondary,
}

/// What a [`Callout`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalloutReading {
    /// The first line, in the color of the accent.
    pub first: SharedString,
    /// The second line.
    pub second: SharedString,
    /// The third line, if there is one.
    pub third: Option<SharedString>,
    /// The color of the bracket and the first line.
    pub accent: CalloutAccent,
}

/// The optional parts of a [`Callout`]. It shows its third line unless told otherwise.
pub struct CalloutOm {
    third: Part<CalloutReading, Label>,
}

impl Default for CalloutOm {
    fn default() -> Self {
        Self { third: true.into() }
    }
}

impl CalloutOm {
    /// The third line, if the callout has one.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().third(false)
    }

    /// Show the third line.
    pub fn third(mut self, third: impl Into<Part<CalloutReading, Label>>) -> Self {
        self.third = third.into();
        self
    }
}

/// Two or three lines about something, beside a bracket.
///
/// ```
/// use totemui::{Callout, CalloutAccent};
///
/// let contact = Callout::new("SIG 35", "SNR -7")
///     .third("DUR 6.9s")
///     .accent(CalloutAccent::Signal);
/// ```
#[derive(IntoElement)]
pub struct Callout {
    first: SharedString,
    second: SharedString,
    third: Option<SharedString>,
    accent: CalloutAccent,
    om: CalloutOm,
    shell: Shell<CalloutReading>,
}

impl Callout {
    /// A callout of two lines.
    pub fn new(first: impl Into<SharedString>, second: impl Into<SharedString>) -> Self {
        Self {
            first: first.into(),
            second: second.into(),
            third: None,
            accent: CalloutAccent::Neutral,
            om: CalloutOm::new(),
            shell: Shell::default(),
        }
    }

    /// The third line.
    pub fn third(mut self, third: impl Into<SharedString>) -> Self {
        self.third = Some(third.into());
        self
    }

    /// The color of the bracket and the first line.
    pub fn accent(mut self, accent: CalloutAccent) -> Self {
        self.accent = accent;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: CalloutOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for Callout {
    type Reading = CalloutReading;

    fn shell(&mut self) -> &mut Shell<CalloutReading> {
        &mut self.shell
    }
}

impl Readout for Callout {}

impl RenderOnce for Callout {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = CalloutReading {
            first: self.first,
            second: self.second,
            third: self.third.filter(|line| !line.is_empty()),
            accent: self.accent,
        };
        let accent = match reading.accent {
            CalloutAccent::Neutral => theme.paper,
            CalloutAccent::Signal => theme.blue,
            CalloutAccent::Secondary => theme.pink,
        };
        // Without a third line there is nothing to show.
        let third = match self.om.third {
            Part(PartKind::On) if reading.third.is_none() => Part::default(),
            third => third,
        };
        let shown = third.is_on();
        let words = || Label::new(reading.third.clone().unwrap_or_default()).tracking(TIGHT);
        // A label sits a pixel low, and these lines do not.
        let raise = |label: Label| div().mt(px(-1.0)).pb(px(1.0)).child(label);
        let third = third.render_with(&reading, words, raise, window, cx);

        let bracket = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(px(4.0))
            .border_t(px(1.0))
            .border_l(px(1.0))
            .border_b(px(1.0))
            .border_color(accent);
        let line = |text: &SharedString| Text::new(text.clone()).tracking(TIGHT);
        let core = div()
            .relative()
            .flex()
            .flex_col()
            .items_start()
            .min_w(px(72.0))
            .min_h(px(56.0))
            .pl(px(8.0))
            .child(bracket)
            .child(line(&reading.first).color(accent))
            .child(line(&reading.second))
            .children(third);
        let mut lines = vec![reading.first.clone(), reading.second.clone()];
        lines.extend(reading.third.clone().filter(|_| shown));
        let announcement = Announcement::text(lines.join(", "));
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
