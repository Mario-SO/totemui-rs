//! A blip on a plot, with its tag kept inside the edges. It is a button when it can be picked.

use gpui::{
    App, Div, ElementId, InteractiveElement, ParentElement, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::internal::control::{Control, claim_activation, ring};
use crate::internal::position::Pixel;
use crate::internal::state::{Handler, key};
use crate::internal::text::Text;
use crate::readouts::{Blip, BlipKind};
use crate::theme::Theme;
use crate::types::Tone;

/// The box around a blip, for the pointer to hit.
const TARGET: f32 = 17.0;

pub(crate) struct Target<'a> {
    pub(crate) id: &'a SharedString,
    pub(crate) kind: BlipKind,
    pub(crate) tone: Option<Tone>,
    pub(crate) tag: Option<&'a SharedString>,
    pub(crate) label: Option<&'a SharedString>,
    pub(crate) at: Pixel,
    /// The width and height of the plot.
    pub(crate) plot: (f32, f32),
    /// Whether tags show.
    pub(crate) tagged: bool,
    pub(crate) selected: bool,
}

/// Center something of `size` pixels on a pixel of the plot, rounding toward it.
pub(crate) fn centered(at: i32, size: f32) -> f32 {
    at as f32 + (1.0 - size / 2.0).floor()
}

/// The top of a tag, relative to its blip. A tag stays inside the plot.
fn tag_top(y: i32, height: i32) -> i32 {
    (height - 16 - y).min(-8).max(1 - y)
}

impl Target<'_> {
    /// Draw it on the plot of the component `owner`, over all of the surrounding `relative` element.
    pub(crate) fn render(
        &self,
        owner: &ElementId,
        on_select: Option<Handler<SharedString>>,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let Pixel { x, y } = self.at;
        let theme = Theme::of(cx);
        let tone = self.tone.unwrap_or(self.kind.default_tone());
        let (plot_width, plot_height) = self.plot;
        let tag = self.tag.filter(|_| self.tagged).map(|tag| {
            let text = Text::new(tag.clone()).color(theme.ink);
            let tag = div()
                .absolute()
                .top(px((y + tag_top(y, plot_height as i32)) as f32))
                .h(px(15.0))
                .px(px(2.0))
                .bg(theme.tone(tone));
            if x as f32 > plot_width / 2.0 {
                tag.right(px(plot_width - (x - 7) as f32))
            } else {
                tag.left(px((x + 8) as f32))
            }
            .child(text)
        });
        let (width, height) = self.kind.size();
        let mark = div()
            .absolute()
            .left(px(centered(x, width)))
            .top(px(centered(y, height)))
            .child(Blip::new(self.kind).tone(tone));
        let button = on_select.map(|on_select| {
            self.button(owner, on_select, window, cx)
                .absolute()
                .left(px(centered(x, TARGET)))
                .top(px(centered(y, TARGET)))
        });
        div()
            .absolute()
            .inset_0()
            .children(tag)
            .child(mark)
            .children(button)
    }

    fn button(
        &self,
        owner: &ElementId,
        on_select: Handler<SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let theme = Theme::of(cx);
        let id = (key(owner, "blip"), self.id.clone()).into();
        let control = Control::new(&id, false, window, cx);
        let outline = if control.focus_visible(window) {
            Some(theme.blue)
        } else if self.selected {
            Some(theme.pink)
        } else if control.hovered() {
            Some(theme.muted)
        } else {
            None
        };
        let target = div()
            .relative()
            .size(px(TARGET))
            .children(outline.map(|color| ring(color).inset(px(-1.0))));
        let id = self.id.clone();
        control
            .attach(target, cx)
            .role(Role::Button)
            .aria_label(format!("Select {}", self.spoken()))
            .aria_toggled(self.selected.into())
            .on_key_down(claim_activation)
            .on_click(move |_, window, cx| on_select(&id, window, cx))
    }

    /// The name for assistive technology. Speech control looks for the words on screen, so it
    /// contains a tag that shows.
    fn spoken(&self) -> String {
        let name = self.label.or(self.tag).unwrap_or(self.id);
        let words = |text: &str| format!(" {} ", text.to_lowercase());
        match self.tag {
            Some(tag) if self.tagged && !tag.is_empty() && !words(name).contains(&words(tag)) => {
                format!("{name}, {tag}")
            }
            _ => name.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_stay_inside_the_plot() {
        assert_eq!(tag_top(64, 128), -8);
        assert_eq!(tag_top(2, 128), -1);
        assert_eq!(tag_top(126, 128), -14);
    }

    #[test]
    fn marks_of_any_size_sit_on_whole_pixels() {
        assert_eq!(centered(40, 1.0), 40.0);
        assert_eq!(centered(40, 3.0), 39.0);
        assert_eq!(centered(40, 7.0), 37.0);
        assert_eq!(centered(40, 10.0), 36.0);
        assert_eq!(centered(40, 17.0), 32.0);
    }

    #[test]
    fn a_name_contains_the_tag_that_shows() {
        let spoken = |label: &'static str, tagged| {
            Target {
                id: &"mad".into(),
                kind: BlipKind::Dot,
                tone: None,
                tag: Some(&"MAD".into()),
                label: Some(&label.into()),
                at: Pixel::default(),
                plot: (128.0, 128.0),
                tagged,
                selected: false,
            }
            .spoken()
        };
        assert_eq!(spoken("Madrid", true), "Madrid, MAD");
        assert_eq!(spoken("Madrid", false), "Madrid");
        assert_eq!(spoken("Mad city", true), "Mad city");
    }
}
