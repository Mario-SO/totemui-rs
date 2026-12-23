use gpui::{
    App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::frame::{Announcement, LINE_HEIGHT, Readout, Regions, Shell};
use crate::internal::paragraph::Paragraph;
use crate::internal::text::{Text, shape_plain, tracked_width};
use crate::theme::Theme;
use crate::types::Tone;

/// A quarter of a pixel tighter than other text.
const TRACKING: f32 = 0.75;

/// The height of a line in a label of several.
const PROSE_LINE_HEIGHT: f32 = 16.0;

/// What a [`Label`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelReading {
    /// The text.
    pub text: SharedString,
    /// Its color.
    pub tone: Tone,
}

/// The optional parts of a [`Label`]. All are off by default.
#[derive(Clone, Debug, Default)]
pub struct LabelOm {
    rule: bool,
    id: Option<SharedString>,
}

impl LabelOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stand a rule in front of the text.
    pub fn rule(mut self, rule: bool) -> Self {
        self.rule = rule;
        self
    }

    /// Put a number or a code in front of the text.
    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }
}

/// A short piece of text in one of the theme's tones.
///
/// ```
/// use totemui::{Label, LabelOm, Tone};
///
/// let label = Label::new("GAIN").tone(Tone::Blue).om(LabelOm::new().rule(true).id("01"));
/// ```
#[derive(IntoElement)]
pub struct Label {
    text: SharedString,
    tone: Option<Tone>,
    tracking: Option<f32>,
    wrap: bool,
    om: Option<LabelOm>,
    shell: Shell<LabelReading>,
}

impl Label {
    /// A label that says `text`.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            tone: None,
            tracking: None,
            wrap: false,
            om: None,
            shell: Shell::default(),
        }
    }

    /// The color. A label is [`Tone::Paper`] unless the component around it says otherwise.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The space after each glyph, in pixels. Labels inside other components use 1, so that they
    /// line up with the text beside them.
    pub fn tracking(mut self, tracking: f32) -> Self {
        self.tracking = Some(tracking);
        self
    }

    /// Go on below when the container is full, and at every newline, with room between the lines
    /// to read a sentence or two. Without it, a label is one line.
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: LabelOm) -> Self {
        self.om = Some(om);
        self
    }

    pub(crate) fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = text.into();
        self
    }

    pub(crate) fn plain_text(&self) -> &SharedString {
        &self.text
    }

    /// Set a tone for a label that has none.
    pub(crate) fn tone_or(mut self, tone: Tone) -> Self {
        self.tone.get_or_insert(tone);
        self
    }

    /// Set the parts of a label that has none.
    pub(crate) fn om_or(mut self, om: LabelOm) -> Self {
        self.om.get_or_insert(om);
        self
    }

    /// Line the glyphs up with the text of the component this label is part of.
    pub(crate) fn inside(mut self) -> Self {
        self.tracking.get_or_insert(crate::internal::text::TRACKING);
        self
    }

    /// How wide a column has to be for `labels`, in whole pixels.
    pub(crate) fn widest<'a>(
        labels: impl IntoIterator<Item = &'a SharedString>,
        theme: &Theme,
        window: &Window,
    ) -> f32 {
        let widths = labels.into_iter().map(|label| {
            let line = shape_plain(label.clone(), theme, window);
            f32::from(tracked_width(&line, TRACKING))
        });
        widths.fold(0.0, f32::max).round()
    }
}

impl Regions for Label {
    type Reading = LabelReading;

    fn shell(&mut self) -> &mut Shell<LabelReading> {
        &mut self.shell
    }
}

impl Readout for Label {}

impl RenderOnce for Label {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = LabelReading {
            text: self.text.clone(),
            tone: self.tone.unwrap_or_default(),
        };
        let color = theme.tone(reading.tone);
        let om = self.om.unwrap_or_default();
        let tracking = self.tracking.unwrap_or(TRACKING);

        // Half the tracking adjustment, to center each glyph in its cell.
        let shift = (1.0 - tracking) / 2.0;
        let text = if self.wrap {
            // A line moves its glyphs alone. A paragraph moves as a whole.
            div()
                .relative()
                .left(px(shift))
                .top(px(1.0))
                .min_w_0()
                .line_height(px(PROSE_LINE_HEIGHT))
                .child(Paragraph::new(self.text).tracking(tracking))
        } else {
            let line = Text::new(self.text).tracking(tracking);
            div().flex_none().child(line.shift(shift, 1.0))
        };

        let core = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_color(color)
            .when(om.rule, |core| {
                core.child(div().flex_none().w(px(2.0)).h(px(LINE_HEIGHT)).bg(color))
            })
            .children(om.id.map(|id| Text::new(id).color(theme.muted).lowered()))
            .child(text);
        let announcement = Announcement::text(reading.text.clone());
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
