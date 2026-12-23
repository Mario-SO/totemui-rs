use gpui::{
    App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::art::{self, Art};
use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::keycap::Keycap;
use crate::internal::part::Supplied;
use crate::internal::pixels::Glyph;
use crate::internal::text::Text;
use crate::readouts::Label;
use crate::theme::Theme;
use crate::types::{Face, Tone};

/// The kinds of input a [`Binding`] can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BindingInput {
    /// One key, or several that do the same.
    Key,
    /// Keys pressed together.
    Chord,
    /// A face button on a gamepad.
    Gamepad,
    /// A MIDI control.
    Midi,
}

/// What a [`Binding`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingReading {
    /// The kind of input.
    pub input: BindingInput,
    /// The names on the caps.
    pub keys: Vec<SharedString>,
    /// The color, and on a gamepad the symbol.
    pub face: Face,
}

/// The optional parts of a [`Binding`]. All are off by default.
#[derive(Default)]
pub struct BindingOm {
    channel: Supplied<BindingReading, Label>,
    action: Supplied<BindingReading, Label>,
}

impl BindingOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Say where the input comes from, in front of it.
    pub fn channel(mut self, channel: impl Into<Supplied<BindingReading, Label>>) -> Self {
        self.channel = channel.into();
        self
    }

    /// Say what the input does, after it.
    pub fn action(mut self, action: impl Into<Supplied<BindingReading, Label>>) -> Self {
        self.action = action.into();
        self
    }
}

/// The key, chord or button that operates something.
///
/// This only names an input. [`Bindings`](crate::Bindings) listens for one.
///
/// ```
/// use totemui::{Binding, BindingOm, Face};
///
/// let palette = Binding::chord(["CTRL", "K"]).om(BindingOm::new().action("PALETTE"));
/// let confirm = Binding::gamepad(Face::Blue);
/// ```
#[derive(IntoElement)]
pub struct Binding {
    reading: BindingReading,
    om: BindingOm,
    shell: Shell<BindingReading>,
}

impl Binding {
    /// Name any kind of input. A gamepad button shows its symbol and speaks its keys.
    pub fn new<K: Into<SharedString>>(
        input: BindingInput,
        keys: impl IntoIterator<Item = K>,
    ) -> Self {
        Self {
            reading: BindingReading {
                input,
                keys: keys.into_iter().map(Into::into).collect(),
                face: Face::Blue,
            },
            om: BindingOm::new(),
            shell: Shell::default(),
        }
    }

    /// One key.
    pub fn key(key: impl Into<SharedString>) -> Self {
        Self::new(BindingInput::Key, [key])
    }

    /// Keys pressed together. The last one gets the color.
    pub fn chord<K: Into<SharedString>>(keys: impl IntoIterator<Item = K>) -> Self {
        Self::new(BindingInput::Chord, keys)
    }

    /// The face button of a gamepad with this color.
    pub fn gamepad(face: Face) -> Self {
        Self::new(BindingInput::Gamepad, [] as [SharedString; 0]).face(face)
    }

    /// A MIDI control, such as `"CC 21"`.
    pub fn midi(control: impl Into<SharedString>) -> Self {
        Self::new(BindingInput::Midi, [control])
    }

    /// The color, and on a gamepad the symbol.
    pub fn face(mut self, face: Face) -> Self {
        self.reading.face = face;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: BindingOm) -> Self {
        self.om = om;
        self
    }
}

fn symbol(face: Face) -> (&'static Art, &'static str) {
    match face {
        Face::Blue => (&art::FACE_CROSS, "Cross"),
        Face::Green => (&art::FACE_TRIANGLE, "Triangle"),
        Face::Red => (&art::FACE_CIRCLE, "Circle"),
        Face::Pink => (&art::FACE_SQUARE, "Square"),
    }
}

impl Regions for Binding {
    type Reading = BindingReading;

    fn shell(&mut self) -> &mut Shell<BindingReading> {
        &mut self.shell
    }
}

impl Readout for Binding {}

impl RenderOnce for Binding {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = self.reading;
        let BindingReading { input, face, .. } = reading;
        let keys = reading.keys.clone();
        let (art, name) = symbol(face);
        let announcement = Announcement::text(match input {
            BindingInput::Gamepad if keys.is_empty() => name.into(),
            BindingInput::Chord => keys.join("+"),
            _ => keys.join(" "),
        });

        let mut caption = |part: Supplied<BindingReading, Label>, tone| {
            let finish = |label: Label| label.tone_or(tone).inside();
            part.render(&reading, finish, window, cx)
                .map(|caption| div().flex().flex_none().pb(px(1.0)).child(caption))
        };
        let channel = caption(self.om.channel, Tone::Muted);
        let action = caption(self.om.action, Tone::Paper);

        let row = || div().flex().flex_none().items_center().gap(px(4.0));
        let caps = match input {
            BindingInput::Gamepad => row().child(
                div()
                    .flex_none()
                    .bg(theme.face(face))
                    .child(Glyph::new(art).color(theme.ink)),
            ),
            BindingInput::Midi => row().when(!keys.is_empty(), |row| {
                row.child(Keycap::new(keys.join(" "), Some(face)))
            }),
            BindingInput::Key => {
                row().children(keys.into_iter().map(|key| Keycap::new(key, Some(face))))
            }
            BindingInput::Chord => {
                let last = keys.len().saturating_sub(1);
                row().children(keys.into_iter().enumerate().map(|(index, key)| {
                    row()
                        .when(index > 0, |row| {
                            let plus = Text::new("+").color(theme.muted);
                            row.child(div().pt(px(1.0)).child(plus))
                        })
                        .child(Keycap::new(key, (index == last).then_some(face)))
                }))
            }
        };
        let core = row().children(channel).child(caps).children(action);
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
