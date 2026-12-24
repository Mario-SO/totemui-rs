//! The files behind a template, to read and to copy.

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, ClipboardItem, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ListHorizontalSizingBehavior, ParentElement, Render, Role, ScrollStrategy, SharedString,
    StatefulInteractiveElement, Styled, Task, UniformListScrollHandle, Window, div, px,
    uniform_list,
};
use totemui::{Button, Label, TabItem, Tabs, Theme, Tone};

use super::highlight::highlight;

/// The height of a line of code.
const LINE: f32 = 17.0;

/// A file, by name, and what is in it.
pub type File = (&'static str, &'static str);

pub struct Source {
    files: Vec<File>,
    open: usize,
    lines: Rc<[Vec<(String, Tone)>]>,
    copied: bool,
    /// Takes the COPIED back.
    _reset: Option<Task<()>>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
}

impl Source {
    pub fn new(files: Vec<File>, cx: &mut Context<Self>) -> Self {
        let mut source = Self {
            files,
            open: 0,
            lines: Rc::default(),
            copied: false,
            _reset: None,
            focus: cx.focus_handle().tab_stop(true),
            scroll: UniformListScrollHandle::new(),
        };
        source.show(0);
        source
    }

    fn show(&mut self, file: usize) {
        self.open = file;
        self.lines = highlight(self.files[file].1.trim_end()).into();
        self.copied = false;
        self.scroll = UniformListScrollHandle::new();
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let (_, code) = self.files[self.open];
        cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));
        self.copied = true;
        self._reset = Some(cx.spawn(async move |source, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            source
                .update(cx, |source, cx| {
                    source.copied = false;
                    cx.notify();
                })
                .ok();
        }));
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        // Every line is as high, so the offset says which one is at the top.
        let offset = self.scroll.0.borrow().base_handle.offset().y;
        let top = (-offset / px(LINE)).floor() as usize;
        let last = self.lines.len() - 1;
        let line = match event.keystroke.key.as_str() {
            "up" => top.saturating_sub(3),
            "down" => top + 3,
            "pageup" => top.saturating_sub(24),
            "pagedown" => top + 24,
            "home" => 0,
            "end" => last,
            _ => return,
        };
        self.scroll
            .scroll_to_item_strict(line.min(last), ScrollStrategy::Top);
        cx.stop_propagation();
        cx.notify();
    }

    fn code(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let blue = theme.blue;
        let lines = self.lines.clone();
        let length = |line: &[(String, Tone)]| -> usize {
            line.iter().map(|(text, _)| text.chars().count()).sum()
        };
        let widest = (0..lines.len()).max_by_key(|index| length(&lines[*index]));
        let list = uniform_list("lines", lines.len(), move |range, _, _| {
            range.map(|index| line(&lines[index])).collect()
        })
        .track_scroll(&self.scroll)
        .with_width_from_item(widest)
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .size_full();
        let (name, _) = self.files[self.open];
        div()
            .id("code")
            .role(Role::Document)
            .aria_label(name)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .flex_1()
            .min_h_0()
            .w_full()
            .px(px(14.0))
            .py(px(12.0))
            .border(px(1.0))
            .border_color(theme.line)
            .bg(theme.panel)
            .focus_visible(|style| style.border_color(blue))
            .child(list)
    }
}

fn line(tokens: &[(String, Tone)]) -> AnyElement {
    let tokens = tokens
        .iter()
        .map(|(text, tone)| Label::new(text.clone()).tone(*tone).tracking(1.0));
    div()
        .flex()
        .h(px(LINE))
        .pr(px(14.0))
        .children(tokens)
        .into_any_element()
}

impl Render for Source {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs: Vec<TabItem> = self
            .files
            .iter()
            .map(|(name, _)| TabItem::new(*name, *name))
            .collect();
        let (open, _) = self.files[self.open];
        let change = cx.listener(|source: &mut Self, name: &SharedString, _, cx| {
            let place = source.files.iter().position(|(file, _)| name == file);
            source.show(place.expect("every tab is a file"));
            cx.notify();
        });
        let copy = Button::new("copy", if self.copied { "COPIED" } else { "COPY" })
            .on_click(cx.listener(|source, _, _, cx| source.copy(cx)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .pb(px(8.0))
            .child(
                Tabs::new("files", "Files", open, tabs)
                    .on_change(change)
                    .child(div().w(px(2000.0)).max_w_full().flex().child(copy)),
            )
            .child(self.code(cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, point, size};

    use super::*;

    #[gpui::test]
    fn arrows_scroll_on_from_where_the_code_is(cx: &mut TestAppContext) {
        cx.update(crate::prepare);
        let files = vec![("source.rs", include_str!("source.rs"))];
        let (source, cx) = cx.add_window_view(|_, cx| Source::new(files, cx));
        cx.simulate_resize(size(px(600.0), px(400.0)));
        cx.update(|window, cx| window.focus(&source.read(cx).focus.clone(), cx));
        let top = |cx: &mut gpui::VisualTestContext| {
            cx.run_until_parked();
            let list = cx.update(|_, cx| source.read(cx).scroll.0.borrow().base_handle.clone());
            (-list.offset().y / px(LINE), list)
        };
        cx.simulate_keystrokes("down down");
        assert_eq!(top(cx).0, 6.0);
        cx.simulate_keystrokes("pagedown up");
        let (line, list) = top(cx);
        assert_eq!(line, 27.0);
        // The wheel may leave it anywhere.
        list.set_offset(point(px(0.0), px(-10.5 * LINE)));
        cx.simulate_keystrokes("down");
        assert_eq!(top(cx).0, 13.0);
    }
}
