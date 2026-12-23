use gpui::{
    App, IntoElement, ParentElement, RenderOnce, Role, Styled, Window, div, prelude::FluentBuilder,
    px,
};

use crate::internal::art::{self, Art};
use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::part::Supplied;
use crate::internal::pixels::Glyph;
use crate::internal::text::Text;
use crate::readouts::Time;
use crate::theme::Theme;
use crate::types::Tone;

/// The states of a [`StateLamp`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LampState {
    /// Lit.
    On,
    /// Dark.
    #[default]
    Off,
    /// Picked out of several.
    Selected,
    /// On its way to another state.
    Pending,
}

impl From<bool> for LampState {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

impl LampState {
    fn name(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
            Self::Selected => "selected",
            Self::Pending => "pending",
        }
    }

    fn look(self) -> (&'static Art, Tone) {
        match self {
            Self::On => (&art::LAMP_ON, Tone::Green),
            Self::Off => (&art::LAMP_OFF, Tone::Muted),
            Self::Selected => (&art::LAMP_SELECTED, Tone::Blue),
            Self::Pending => (&art::LAMP_PENDING, Tone::Pink),
        }
    }
}

/// What a [`StateLamp`] shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateLampReading {
    /// The state.
    pub state: LampState,
}

/// The optional parts of a [`StateLamp`]. It spells its state out unless told otherwise.
pub struct StateLampOm {
    word: bool,
    elapsed: Supplied<StateLampReading, Time>,
}

impl Default for StateLampOm {
    fn default() -> Self {
        Self {
            word: true,
            elapsed: Supplied::default(),
        }
    }
}

impl StateLampOm {
    /// The word and nothing else.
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

    /// Say how long it has been in this state, with [`Time::elapsed`].
    pub fn elapsed(mut self, elapsed: impl Into<Supplied<StateLampReading, Time>>) -> Self {
        self.elapsed = elapsed.into();
        self
    }
}

/// A lamp that is on, off, selected or pending.
///
/// ```
/// use totemui::{LampState, StateLamp, StateLampOm, Time};
///
/// let armed = true;
/// let lamp = StateLamp::new(armed);
/// let render = StateLamp::new(LampState::Pending).om(StateLampOm::new().elapsed(Time::elapsed(84)));
/// ```
#[derive(IntoElement)]
pub struct StateLamp {
    state: LampState,
    om: StateLampOm,
    shell: Shell<StateLampReading>,
}

impl StateLamp {
    /// A lamp in `state`. `true` is on and `false` is off.
    pub fn new(state: impl Into<LampState>) -> Self {
        Self {
            state: state.into(),
            om: StateLampOm::new(),
            shell: Shell::default(),
        }
    }

    /// Set the optional parts.
    pub fn om(mut self, om: StateLampOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for StateLamp {
    type Reading = StateLampReading;

    fn shell(&mut self) -> &mut Shell<StateLampReading> {
        &mut self.shell
    }
}

impl Readout for StateLamp {}

impl RenderOnce for StateLamp {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let reading = StateLampReading { state: self.state };
        let (art, tone) = self.state.look();
        let name = self.state.name();
        let elapsed = self.om.elapsed.render(&reading, |time| time, window, cx);

        let core = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_color(Theme::of(cx).tone(tone))
            .child(Glyph::new(art))
            .when(self.om.word, |core| {
                core.child(Text::new(name.to_uppercase()).lowered())
            })
            .children(elapsed);
        self.shell.announce(
            &reading,
            Announcement::new(Role::Image, name),
            core,
            window,
            cx,
        )
    }
}
