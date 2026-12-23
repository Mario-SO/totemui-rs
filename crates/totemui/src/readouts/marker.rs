use gpui::{App, Hsla, IntoElement, RenderOnce, Role, Window};

use crate::internal::art::{self, Art};
use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::pixels::{Pen, Turn, drawing};
use crate::theme::Theme;
use crate::types::Tone;

/// The shapes of a [`Marker`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkerShape {
    /// A 4 pixel square.
    #[default]
    Square,
    /// A line 6 pixels tall.
    Tick,
    /// A 3 pixel square.
    Dot,
    /// A hollow diamond.
    Diamond,
    /// A diagonal cross.
    Cross,
    /// An arrowhead pointing right.
    Chevron,
    /// An upright cross.
    Plus,
    /// An arrow pointing up.
    Rise,
    /// A hollow square.
    Outline,
    /// A hollow bar.
    Bar,
    /// A triangle pointing up.
    Peak,
    /// A T.
    Cap,
}

static SQUARE: Art = Art(&["####", "####", "####", "####"]);
static TICK: Art = Art(&["#", "#", "#", "#", "#", "#"]);
static DOT: Art = Art(&["###", "###", "###"]);

impl MarkerShape {
    /// Every shape.
    pub const ALL: [Self; 12] = [
        Self::Square,
        Self::Tick,
        Self::Dot,
        Self::Diamond,
        Self::Cross,
        Self::Chevron,
        Self::Plus,
        Self::Rise,
        Self::Outline,
        Self::Bar,
        Self::Peak,
        Self::Cap,
    ];

    /// The tone a marker has unless you set one.
    pub fn default_tone(self) -> Tone {
        match self {
            Self::Square | Self::Cap => Tone::Paper,
            Self::Tick | Self::Chevron | Self::Bar => Tone::Blue,
            Self::Dot | Self::Rise => Tone::Red,
            Self::Diamond | Self::Plus | Self::Peak => Tone::Green,
            Self::Cross | Self::Outline => Tone::Pink,
        }
    }

    pub(crate) fn art(self) -> &'static Art {
        match self {
            Self::Square => &SQUARE,
            Self::Tick => &TICK,
            Self::Dot => &DOT,
            Self::Diamond => &art::MARKER_DIAMOND,
            Self::Cross => &art::MARKER_CROSS,
            Self::Chevron => &art::MARKER_CHEVRON,
            Self::Plus => &art::MARKER_PLUS,
            Self::Rise => &art::MARKER_RISE,
            Self::Outline => &art::MARKER_OUTLINE,
            Self::Bar => &art::MARKER_BAR,
            Self::Peak => &art::MARKER_PEAK,
            Self::Cap => &art::MARKER_CAP,
        }
    }

    /// Draw it on the column `x`, in the middle of a band `height` pixels tall at `top`.
    pub(crate) fn draw(self, pen: &mut Pen, x: f32, top: f32, height: f32, color: Hsla) {
        let art = self.art();
        let left = x - (art.width() as f32 / 2.0).floor();
        let top = top + ((height - art.height() as f32) / 2.0).ceil();
        pen.art(left, top, art, Turn::None, color);
    }
}

/// What a [`Marker`] shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkerReading {
    /// The shape.
    pub shape: MarkerShape,
    /// Its color.
    pub tone: Tone,
}

/// A small mark for a chart, a map or a legend.
///
/// ```
/// use totemui::{Marker, MarkerShape, Tone};
///
/// let marker = Marker::new(MarkerShape::Diamond).tone(Tone::Red);
/// ```
#[derive(IntoElement)]
pub struct Marker {
    shape: MarkerShape,
    tone: Option<Tone>,
    shell: Shell<MarkerReading>,
}

impl Marker {
    /// A marker in its shape's own tone.
    pub fn new(shape: MarkerShape) -> Self {
        Self {
            shape,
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

impl Regions for Marker {
    type Reading = MarkerReading;

    fn shell(&mut self) -> &mut Shell<MarkerReading> {
        &mut self.shell
    }
}

impl Readout for Marker {}

impl RenderOnce for Marker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shape = self.shape;
        let reading = MarkerReading {
            shape,
            tone: self.tone.unwrap_or(shape.default_tone()),
        };
        let color = Theme::of(cx).tone(reading.tone);
        let art = shape.art();
        let core = drawing(art.width() as f32, art.height() as f32, move |pen, _| {
            pen.art(0.0, 0.0, art, Turn::None, color);
        });
        let announcement = Announcement::new(Role::Image, format!("{shape:?}").to_lowercase());
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
