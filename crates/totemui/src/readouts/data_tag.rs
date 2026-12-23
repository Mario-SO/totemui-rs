use gpui::{
    App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::part::{Part, PartKind};
use crate::internal::text::{TIGHT, Text};
use crate::readouts::{Label, Quantity};
use crate::theme::Theme;

/// How a [`DataTag`] stands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DataTagState {
    /// Dark text on a bright box.
    #[default]
    Selected,
    /// Bright text in a frame.
    Idle,
    /// Pink text in a frame.
    Pinned,
}

/// What a [`DataTag`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct DataTagReading {
    /// What it is attached to.
    pub title: SharedString,
    /// What is known about that.
    pub value: Option<Quantity>,
    /// How it stands out.
    pub state: DataTagState,
}

/// The optional parts of a [`DataTag`]. All are on unless told otherwise.
pub struct DataTagOm {
    value: Part<DataTagReading, Label>,
    leader: bool,
}

impl Default for DataTagOm {
    fn default() -> Self {
        Self {
            value: true.into(),
            leader: true,
        }
    }
}

impl DataTagOm {
    /// A value, if the tag has one, and a leader.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().value(false).leader(false)
    }

    /// Show the value below the title.
    pub fn value(mut self, value: impl Into<Part<DataTagReading, Label>>) -> Self {
        self.value = value.into();
        self
    }

    /// Draw a line down the left side, to what the tag is attached to.
    pub fn leader(mut self, leader: bool) -> Self {
        self.leader = leader;
        self
    }
}

/// A title and a value attached to something on a map or a plot.
///
/// ```
/// use totemui::{DataTag, DataTagState};
///
/// let tag = DataTag::new("IDEA 05").value(85).state(DataTagState::Pinned);
/// ```
#[derive(IntoElement)]
pub struct DataTag {
    title: SharedString,
    value: Option<Quantity>,
    state: DataTagState,
    om: DataTagOm,
    shell: Shell<DataTagReading>,
}

impl DataTag {
    /// A selected tag that says `title`.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            value: None,
            state: DataTagState::Selected,
            om: DataTagOm::new(),
            shell: Shell::default(),
        }
    }

    /// What is known about it.
    pub fn value(mut self, value: impl Into<Quantity>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// How it stands out.
    pub fn state(mut self, state: DataTagState) -> Self {
        self.state = state;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: DataTagOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for DataTag {
    type Reading = DataTagReading;

    fn shell(&mut self) -> &mut Shell<DataTagReading> {
        &mut self.shell
    }
}

impl Readout for DataTag {}

impl RenderOnce for DataTag {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = DataTagReading {
            title: self.title,
            value: self.value,
            state: self.state,
        };
        let text = reading.value.as_ref().map(Quantity::text);
        // Without a value of its own there is nothing to show.
        let value = match self.om.value {
            Part(PartKind::On) if text.is_none() => Part::default(),
            value => value,
        };
        let words = || Label::new(text.clone().unwrap_or_default());
        // A label has taller lines than a tag, and sits a pixel low in them.
        let raise = |label: Label| div().mt(px(-1.0)).pb(px(1.0)).child(label.inside());
        let value = value.render_with(&reading, words, raise, window, cx);

        let selected = reading.state == DataTagState::Selected;
        let (fill, ink, edge) = match reading.state {
            DataTagState::Selected => (theme.paper, theme.ink, None),
            DataTagState::Idle => (theme.ink, theme.paper, Some(theme.muted)),
            DataTagState::Pinned => (theme.ink, theme.pink, Some(theme.pink)),
        };
        let title = Text::new(reading.title.clone()).tracking(TIGHT).color(ink);
        let borders = if edge.is_some() { 2.0 } else { 0.0 };
        let width = title.boxed(3.875 + borders, &theme, window);
        let title = div()
            .flex_none()
            .w(width)
            .py(px(1.0))
            .pl(px(2.0))
            .bg(fill)
            .when_some(edge, |title, edge| title.border(px(1.0)).border_color(edge))
            .child(title);
        let core = div()
            .flex()
            .pr(px(if selected { 3.0 } else { 1.0 }))
            .line_height(px(11.0))
            .when(self.om.leader, |core| {
                let leader = div().flex_none().w(px(1.0)).ml(px(9.0)).mr(px(6.0));
                core.child(leader.bg(theme.muted))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(title)
                    .children(value),
            );
        let announcement = match text {
            Some(text) => Announcement::text(format!("{} {text}", reading.title)),
            None => Announcement::text(reading.title.clone()),
        };
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
