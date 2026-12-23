use gpui::{
    App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::text::{TIGHT, Text};
use crate::theme::Theme;

/// How a [`FrequencyTag`] stands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FrequencyTagState {
    /// Dark text on a bright box.
    #[default]
    Selected,
    /// Bright text in a frame.
    Idle,
    /// Green text in a frame.
    Live,
}

/// What a [`FrequencyTag`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrequencyTagReading {
    /// The frequency, as it is shown.
    pub frequency: SharedString,
    /// How it stands out.
    pub state: FrequencyTagState,
}

/// The optional parts of a [`FrequencyTag`]. It has a leader unless told otherwise.
#[derive(Clone, Copy, Debug)]
pub struct FrequencyTagOm {
    leader: bool,
}

impl Default for FrequencyTagOm {
    fn default() -> Self {
        Self { leader: true }
    }
}

impl FrequencyTagOm {
    /// A leader.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().leader(false)
    }

    /// Draw a line down the left side, to the place on the band.
    pub fn leader(mut self, leader: bool) -> Self {
        self.leader = leader;
        self
    }
}

/// A frequency attached to its place on a band.
///
/// ```
/// use totemui::{FrequencyTag, FrequencyTagState};
///
/// let tag = FrequencyTag::new("120.10").state(FrequencyTagState::Live);
/// ```
#[derive(IntoElement)]
pub struct FrequencyTag {
    frequency: SharedString,
    state: FrequencyTagState,
    om: FrequencyTagOm,
    shell: Shell<FrequencyTagReading>,
}

impl FrequencyTag {
    /// A selected tag that says `frequency`.
    pub fn new(frequency: impl Into<SharedString>) -> Self {
        Self {
            frequency: frequency.into(),
            state: FrequencyTagState::Selected,
            om: FrequencyTagOm::new(),
            shell: Shell::default(),
        }
    }

    /// How it stands out.
    pub fn state(mut self, state: FrequencyTagState) -> Self {
        self.state = state;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: FrequencyTagOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for FrequencyTag {
    type Reading = FrequencyTagReading;

    fn shell(&mut self) -> &mut Shell<FrequencyTagReading> {
        &mut self.shell
    }
}

impl Readout for FrequencyTag {}

impl RenderOnce for FrequencyTag {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = FrequencyTagReading {
            frequency: self.frequency,
            state: self.state,
        };
        let (fill, ink, edge) = match reading.state {
            FrequencyTagState::Selected => (theme.paper, theme.ink, None),
            FrequencyTagState::Idle => (theme.ink, theme.paper, Some(theme.muted)),
            FrequencyTagState::Live => (theme.ink, theme.green, Some(theme.green)),
        };
        let text = Text::new(reading.frequency.clone())
            .tracking(TIGHT)
            .color(ink);
        let borders = if edge.is_some() { 2.0 } else { 0.0 };
        let width = text.boxed(3.0 + borders, &theme, window);
        let frequency = div()
            .flex_none()
            .w(width)
            .min_w(px(53.0))
            .h(px(14.0 + borders / 2.0))
            .pl(px(2.0))
            .bg(fill)
            .when_some(edge, |frequency, edge| {
                frequency.border(px(1.0)).border_color(edge)
            })
            .child(text);
        let core = div()
            .relative()
            .pl(px(16.0))
            .pr(px(1.0))
            .when(self.om.leader, |core| {
                let leader = div().absolute().top_0().bottom_0().left(px(11.0));
                core.child(leader.w(px(1.0)).bg(theme.muted))
            })
            .child(frequency);
        let announcement = Announcement::text(reading.frequency.clone());
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
