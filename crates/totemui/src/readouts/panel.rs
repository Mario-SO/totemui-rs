use gpui::{
    AnyElement, App, Div, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled,
    Window, div, prelude::FluentBuilder, px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::part::{Part, PartKind};
use crate::internal::text::{TIGHT, Text};
use crate::theme::Theme;

/// How the title of a [`Panel`] looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PanelTitleStyle {
    /// Dark text on a bright tab.
    #[default]
    Tab,
    /// Muted text.
    Caption,
    /// Dark text on a bright bar across the top.
    Bar,
}

/// What a [`Panel`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelReading {
    /// The title.
    pub title: SharedString,
    /// How the title looks.
    pub title_style: PanelTitleStyle,
}

/// The optional parts of a [`Panel`]. It shows its children unless told otherwise.
pub struct PanelOm {
    content: Part<PanelReading, Div>,
}

impl Default for PanelOm {
    fn default() -> Self {
        Self {
            content: true.into(),
        }
    }
}

impl PanelOm {
    /// The children.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().content(false)
    }

    /// Show the children. [`Part::with`] adjusts the box around them, and [`Part::custom`] draws
    /// something else in their place.
    pub fn content(mut self, content: impl Into<Part<PanelReading, Div>>) -> Self {
        self.content = content.into();
        self
    }
}

/// A box with a title, around whatever belongs together.
///
/// ```
/// use gpui::ParentElement;
/// use totemui::{Panel, PanelTitleStyle, Value};
///
/// let pan = Panel::new("PAN").title_style(PanelTitleStyle::Caption).child(Value::new(39));
/// ```
#[derive(IntoElement)]
pub struct Panel {
    reading: PanelReading,
    children: Vec<AnyElement>,
    om: PanelOm,
    shell: Shell<PanelReading>,
}

impl Panel {
    /// An empty panel called `title`.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            reading: PanelReading {
                title: title.into(),
                title_style: PanelTitleStyle::Tab,
            },
            children: Vec::new(),
            om: PanelOm::new(),
            shell: Shell::default(),
        }
    }

    /// How the title looks.
    pub fn title_style(mut self, title_style: PanelTitleStyle) -> Self {
        self.reading.title_style = title_style;
        self
    }

    /// Take all the room of the element it is in, for panels laid side by side. The content then
    /// starts closer to the title.
    pub fn fill(mut self, fill: bool) -> Self {
        self.shell.fill = fill;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: PanelOm) -> Self {
        self.om = om;
        self
    }
}

impl ParentElement for Panel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Regions for Panel {
    type Reading = PanelReading;

    fn shell(&mut self) -> &mut Shell<PanelReading> {
        &mut self.shell
    }
}

impl Readout for Panel {}

impl RenderOnce for Panel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let fill = self.shell.fill;
        let reading = self.reading;
        let title = Text::new(reading.title.clone()).tracking(TIGHT);
        let title = match reading.title_style {
            PanelTitleStyle::Tab => div()
                .w(title.boxed(4.0, &theme, window))
                .px(px(2.0))
                .bg(theme.paper)
                .text_color(theme.ink)
                .child(title),
            PanelTitleStyle::Bar => div()
                .w_full()
                .px(px(2.0))
                .bg(theme.paper)
                .text_color(theme.ink)
                .child(title),
            PanelTitleStyle::Caption => div().text_color(theme.muted).child(title),
        };
        let children = self.children;
        // Without children there is nothing to show but what the caller draws.
        let content = match self.om.content {
            Part(PartKind::On | PartKind::With(_)) if children.is_empty() => Part::default(),
            content => content,
        };
        let content = content.render(&reading, || div().children(children), window, cx);

        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .min_w(px(128.0))
            .min_h(px(56.0))
            .p(px(1.0))
            .border(px(1.0))
            .border_color(theme.line)
            .bg(theme.ink)
            .when(fill, |panel| panel.flex_1().min_w_0())
            .child(title.flex_none().py(px(1.0)).line_height(px(11.0)))
            .when_some(content, |panel, content| {
                // A readout in a line of text sits a pixel below its top.
                let content = div().child(content);
                panel.child(if fill {
                    content.self_stretch().mt(px(2.0)).mx(px(1.0)).mb(px(1.0))
                } else {
                    content.mt(px(5.0)).mx(px(2.0)).mb(px(2.0))
                })
            });
        let announcement = Announcement::new(Role::Group, reading.title.clone());
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
