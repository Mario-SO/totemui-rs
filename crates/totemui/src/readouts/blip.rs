use gpui::{App, IntoElement, RenderOnce, Role, Window};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::pixels::{Pen, Turn, drawing};
use crate::readouts::MarkerShape;
use crate::theme::Theme;
use crate::types::Tone;

/// What a [`Blip`] stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlipKind {
    /// A line 7 pixels tall.
    Tick,
    /// A solid bar.
    Chevron,
    /// A diagonal cross.
    Cross,
    /// An upright cross.
    Plus,
    /// A 3 pixel square.
    Dot,
    /// A hollow diamond.
    Diamond,
}

/// How a kind of blip is drawn.
enum Shape {
    /// A solid box, by its width and height.
    Solid(f32, f32),
    Marker(MarkerShape),
}

impl BlipKind {
    /// Every kind.
    pub const ALL: [Self; 6] = [
        Self::Tick,
        Self::Chevron,
        Self::Cross,
        Self::Plus,
        Self::Dot,
        Self::Diamond,
    ];

    /// The tone a blip has unless you set one.
    pub fn default_tone(self) -> Tone {
        match self {
            Self::Tick => Tone::Blue,
            Self::Chevron | Self::Cross => Tone::Pink,
            Self::Plus | Self::Diamond => Tone::Green,
            Self::Dot => Tone::Red,
        }
    }

    pub(crate) fn name(self) -> String {
        format!("{self:?}").to_lowercase()
    }

    fn shape(self) -> Shape {
        match self {
            Self::Tick => Shape::Solid(1.0, 7.0),
            Self::Chevron => Shape::Solid(8.0, 6.0),
            Self::Cross => Shape::Marker(MarkerShape::Cross),
            Self::Plus => Shape::Marker(MarkerShape::Plus),
            Self::Dot => Shape::Marker(MarkerShape::Dot),
            Self::Diamond => Shape::Marker(MarkerShape::Diamond),
        }
    }

    /// The width and height in pixels.
    pub(crate) fn size(self) -> (f32, f32) {
        match self.shape() {
            Shape::Solid(width, height) => (width, height),
            Shape::Marker(shape) => (shape.art().width() as f32, shape.art().height() as f32),
        }
    }
}

/// What a [`Blip`] shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlipReading {
    /// What it stands for.
    pub kind: BlipKind,
    /// Its color.
    pub tone: Tone,
}

/// A contact on a scope or a map.
///
/// ```
/// use totemui::{Blip, BlipKind, Tone};
///
/// let contact = Blip::new(BlipKind::Cross).tone(Tone::Red);
/// ```
#[derive(IntoElement)]
pub struct Blip {
    kind: BlipKind,
    tone: Option<Tone>,
    shell: Shell<BlipReading>,
}

impl Blip {
    /// A blip in its kind's own tone.
    pub fn new(kind: BlipKind) -> Self {
        Self {
            kind,
            tone: None,
            shell: Shell::default(),
        }
    }

    /// The color.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }
}

impl Regions for Blip {
    type Reading = BlipReading;

    fn shell(&mut self) -> &mut Shell<BlipReading> {
        &mut self.shell
    }
}

impl Readout for Blip {}

impl RenderOnce for Blip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kind = self.kind;
        let reading = BlipReading {
            kind,
            tone: self.tone.unwrap_or(kind.default_tone()),
        };
        let color = Theme::of(cx).tone(reading.tone);
        let (width, height) = kind.size();
        let core = drawing(width, height, move |pen: &mut Pen, _| match kind.shape() {
            Shape::Solid(width, height) => pen.rect(0.0, 0.0, width, height, color),
            Shape::Marker(shape) => pen.art(0.0, 0.0, shape.art(), Turn::None, color),
        });
        let announcement = Announcement::new(Role::Image, kind.name());
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
