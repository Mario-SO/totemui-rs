use std::rc::Rc;

use gpui::{
    App, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::keycap::Keycap;
use crate::internal::paragraph::Paragraph;
use crate::internal::text::TIGHT;
use crate::theme::Theme;
use crate::types::Face;

/// A key in [`FaceKeys`], and what it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaceKey {
    /// The name on the cap.
    pub key: SharedString,
    /// What it does.
    pub action: SharedString,
    /// The color of the cap.
    pub face: Face,
}

impl FaceKey {
    /// A key that does `action`.
    pub fn new(key: impl Into<SharedString>, action: impl Into<SharedString>, face: Face) -> Self {
        Self {
            key: key.into(),
            action: action.into(),
            face,
        }
    }
}

/// How [`FaceKeys`] are arranged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FaceKeysLayout {
    /// A title, the caps, and the actions spelled out below.
    #[default]
    Legend,
    /// The caps.
    Keys,
    /// The caps, in line with a sentence.
    Inline,
}

/// What [`FaceKeys`] show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaceKeysReading {
    /// The keys.
    pub keys: Rc<[FaceKey]>,
    /// The arrangement.
    pub layout: FaceKeysLayout,
    /// The title above the legend.
    pub title: Option<SharedString>,
}

/// The keys of an instrument, by color.
///
/// ```
/// use totemui::{Face, FaceKey, FaceKeys};
///
/// let keys = FaceKeys::new([
///     FaceKey::new("J", "CONFIRM", Face::Blue),
///     FaceKey::new("L", "EJECT", Face::Red),
/// ])
/// .title("DECK");
/// ```
#[derive(IntoElement)]
pub struct FaceKeys {
    reading: FaceKeysReading,
    width: f32,
    shifted: bool,
    shell: Shell<FaceKeysReading>,
}

impl FaceKeys {
    /// Show each of `keys`.
    pub fn new(keys: impl Into<Rc<[FaceKey]>>) -> Self {
        Self {
            reading: FaceKeysReading {
                keys: keys.into(),
                layout: FaceKeysLayout::Legend,
                title: None,
            },
            width: 274.0,
            shifted: false,
            shell: Shell::default(),
        }
    }

    /// The arrangement.
    pub fn layout(mut self, layout: FaceKeysLayout) -> Self {
        self.reading.layout = layout;
        self
    }

    /// The title above the legend.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.reading.title = Some(title.into());
        self
    }

    /// The width of the legend in pixels. The default is 274.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Center the letters without the space after them, whatever the layout.
    pub(crate) fn shifted(mut self) -> Self {
        self.shifted = true;
        self
    }
}

impl Regions for FaceKeys {
    type Reading = FaceKeysReading;

    fn shell(&mut self) -> &mut Shell<FaceKeysReading> {
        &mut self.shell
    }
}

impl Readout for FaceKeys {}

impl RenderOnce for FaceKeys {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = self.reading;
        let words: Vec<String> = reading
            .keys
            .iter()
            .map(|FaceKey { key, action, .. }| format!("{key} {action}"))
            .collect();
        let legend = words.join(" · ");
        let expanded = reading.layout == FaceKeysLayout::Legend;
        let shifted = self.shifted || reading.layout != FaceKeysLayout::Keys;

        let caps = reading.keys.iter().map(|FaceKey { key, face, .. }| {
            Keycap::new(key.clone(), Some(*face)).offset(if shifted { -1.0 } else { 0.0 })
        });
        let title = reading
            .title
            .clone()
            .filter(|title| expanded && !title.is_empty())
            .map(|title| {
                div()
                    .min_w_0()
                    .pl(px(2.0))
                    .pr(px(2.0))
                    .pb(px(1.0))
                    .bg(theme.paper)
                    .text_color(theme.ink)
                    .child(Paragraph::new(title).tracking(TIGHT))
            });
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.0))
            .children(title)
            .child(div().flex().flex_wrap().children(caps));
        let core = div()
            .min_w_0()
            .when(expanded, |core| core.w(px(self.width)))
            .child(row)
            .when(expanded && !legend.is_empty(), |core| {
                core.child(
                    div()
                        .mt(px(6.0))
                        .line_height(px(15.0))
                        .text_color(theme.muted)
                        .child(Paragraph::new(legend.clone()).tracking(0.88)),
                )
            });
        let announcement = Announcement::new(Role::Label, legend.clone()).value(legend);
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
