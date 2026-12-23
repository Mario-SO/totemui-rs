use gpui::{
    App, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::part::Supplied;
use crate::internal::text::{TIGHT, Text};
use crate::readouts::{FaceKeys, FaceKeysLayout, Quantity};
use crate::theme::Theme;

/// How the title of a [`Header`] looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HeaderTreatment {
    /// Dark text on a bright box.
    #[default]
    Inverse,
    /// Bright text.
    Plain,
}

/// The rates in a [`Header`]. A number gets a caption, and text is shown as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct HeaderReadouts {
    /// The rate of the simulation.
    pub simulation: Quantity,
    /// The rate of what moves on screen.
    pub motion: Quantity,
}

impl HeaderReadouts {
    /// Show these two rates.
    pub fn new(simulation: impl Into<Quantity>, motion: impl Into<Quantity>) -> Self {
        Self {
            simulation: simulation.into(),
            motion: motion.into(),
        }
    }
}

/// What a [`Header`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderReading {
    /// The title.
    pub title: SharedString,
    /// How the title looks.
    pub treatment: HeaderTreatment,
}

/// The optional parts of a [`Header`]. All are off by default.
#[derive(Default)]
pub struct HeaderOm {
    keys: Supplied<HeaderReading, FaceKeys>,
    status: Supplied<HeaderReading, SharedString>,
    readouts: Supplied<HeaderReading, HeaderReadouts>,
}

impl HeaderOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show the caps of these keys after the title.
    pub fn keys(mut self, keys: impl Into<Supplied<HeaderReading, FaceKeys>>) -> Self {
        self.keys = keys.into();
        self
    }

    /// Say how things are, below the title.
    pub fn status(mut self, status: impl Into<Supplied<HeaderReading, SharedString>>) -> Self {
        self.status = status.into();
        self
    }

    /// Show the rates at the far end.
    pub fn readouts(
        mut self,
        readouts: impl Into<Supplied<HeaderReading, HeaderReadouts>>,
    ) -> Self {
        self.readouts = readouts.into();
        self
    }
}

/// The top of an instrument: its name, its keys and how it is doing.
///
/// ```
/// use totemui::{Header, HeaderOm, HeaderReadouts};
///
/// let header = Header::new("TOTEMUI")
///     .om(HeaderOm::new().status("READY").readouts(HeaderReadouts::new(15, "MOT AUTO")));
/// ```
#[derive(IntoElement)]
pub struct Header {
    reading: HeaderReading,
    om: HeaderOm,
    shell: Shell<HeaderReading>,
}

impl Header {
    /// A header for `title`.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            reading: HeaderReading {
                title: title.into(),
                treatment: HeaderTreatment::Inverse,
            },
            om: HeaderOm::new(),
            shell: Shell::default(),
        }
    }

    /// How the title looks.
    pub fn treatment(mut self, treatment: HeaderTreatment) -> Self {
        self.reading.treatment = treatment;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: HeaderOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for Header {
    type Reading = HeaderReading;

    fn shell(&mut self) -> &mut Shell<HeaderReading> {
        &mut self.shell
    }
}

impl Readout for Header {}

impl RenderOnce for Header {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let (reading, om) = (self.reading, self.om);
        let title = Text::new(reading.title.clone()).tracking(TIGHT);
        let title = div()
            .flex_none()
            .w(title.boxed(4.5, &theme, window))
            .pl(px(2.0))
            .child(title)
            .map(|title| match reading.treatment {
                HeaderTreatment::Inverse => title.pb(px(1.0)).bg(theme.paper).text_color(theme.ink),
                HeaderTreatment::Plain => title.pt(px(1.0)),
            });
        let caps = |keys: FaceKeys| keys.layout(FaceKeysLayout::Keys).shifted();
        let keys = om.keys.render(&reading, caps, window, cx);
        let words = |status: SharedString| Text::new(status).tracking(TIGHT).color(theme.muted);
        let status = om.status.render(&reading, words, window, cx);

        let line = |name, value: Quantity, color| {
            let text = match &value {
                Quantity::Number(_) => format!("{name} {}", value.text()).into(),
                Quantity::Text(text) => text.clone(),
            };
            Text::new(text).color(color)
        };
        let rates = |HeaderReadouts { simulation, motion }| {
            div()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(2.0))
                .child(line("SIM", simulation, theme.green))
                .child(line("MOT", motion, theme.pink))
        };
        let readouts = om.readouts.render(&reading, rates, window, cx);

        let core = div()
            .flex()
            .items_start()
            .justify_between()
            .gap(theme.gap)
            .min_w(px(216.0))
            .min_h(px(48.0))
            .child(
                div()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .min_h(px(22.0))
                            .child(title)
                            .children(keys),
                    )
                    .children(status.map(|status| div().mt(px(3.0)).child(status))),
            )
            .children(readouts.map(|readouts| div().pt(px(1.0)).child(readouts)));
        let announcement = Announcement::new(Role::Group, reading.title.clone());
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
