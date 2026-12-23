//! The name of a key on a solid cap.

use gpui::{App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

use crate::internal::text::Text;
use crate::theme::Theme;
use crate::types::Face;

#[derive(IntoElement)]
pub(crate) struct Keycap {
    text: SharedString,
    face: Option<Face>,
    offset: f32,
}

impl Keycap {
    pub(crate) fn new(text: impl Into<SharedString>, face: Option<Face>) -> Self {
        Self {
            text: text.into(),
            face,
            offset: 0.0,
        }
    }

    /// Move the text right on the cap, to center a glyph that sits off center in its cell.
    pub(crate) fn offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }
}

impl RenderOnce for Keycap {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        div()
            .flex_none()
            .pt(px(5.0))
            .pb(px(4.0))
            .pl(px(7.0 + self.offset))
            .pr(px(7.0 - self.offset))
            .bg(self.face.map_or(theme.paper, |face| theme.face(face)))
            .text_color(theme.ink)
            .child(Text::new(self.text))
    }
}
