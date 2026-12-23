use gpui::{
    App, IntoElement, ParentElement, RenderOnce, Role, Styled, Window, div, prelude::FluentBuilder,
    px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::pixels::{Cells, drawing};
use crate::internal::text::Text;
use crate::theme::Theme;

/// The states of a [`Live`] strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LiveState {
    /// Following a source.
    #[default]
    Live,
    /// Stopped on the last reading.
    Held,
    /// Without a source.
    Offline,
}

/// What a [`Live`] strip shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveReading {
    /// The state.
    pub state: LiveState,
}

/// The optional parts of a [`Live`] strip. It spells its state out unless told otherwise.
#[derive(Clone, Copy, Debug)]
pub struct LiveOm {
    word: bool,
}

impl Default for LiveOm {
    fn default() -> Self {
        Self { word: true }
    }
}

impl LiveOm {
    /// The word.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().word(false)
    }

    /// Spell the state out.
    pub fn word(mut self, word: bool) -> Self {
        self.word = word;
        self
    }
}

/// Whether the readings beside it are live.
///
/// ```
/// use totemui::{Live, LiveState};
///
/// let strip = Live::new(LiveState::Held);
/// ```
#[derive(IntoElement)]
pub struct Live {
    state: LiveState,
    om: LiveOm,
    shell: Shell<LiveReading>,
}

impl Live {
    /// A strip in `state`.
    pub fn new(state: LiveState) -> Self {
        Self {
            state,
            om: LiveOm::new(),
            shell: Shell::default(),
        }
    }

    /// Set the optional parts.
    pub fn om(mut self, om: LiveOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for Live {
    type Reading = LiveReading;

    fn shell(&mut self) -> &mut Shell<LiveReading> {
        &mut self.shell
    }
}

impl Readout for Live {}

impl RenderOnce for Live {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = LiveReading { state: self.state };
        let (name, word, strip, color) = match self.state {
            LiveState::Live => ("live", "LIVE", theme.line, theme.red),
            LiveState::Held => ("held", "HOLD", theme.muted, theme.pink),
            LiveState::Offline => ("offline", "IDLE", theme.line, theme.muted),
        };
        let core = div()
            .flex()
            .h(px(15.0))
            .gap(px(4.0))
            .child(drawing(96.0, 13.0, move |pen, _| {
                // The board starts a pixel down, level with the capitals.
                pen.move_by(0.0, 1.0);
                pen.dither(0.0, 0.0, 96.0, 12.0, 2.0, Cells::Odd, strip);
            }))
            .when(self.om.word, |core| {
                let word = Text::new(word).tracking(0.875).lowered().color(color);
                core.child(div().flex_none().w(px(32.0)).child(word))
            });
        self.shell.announce(
            &reading,
            Announcement::new(Role::Image, name),
            core,
            window,
            cx,
        )
    }
}
