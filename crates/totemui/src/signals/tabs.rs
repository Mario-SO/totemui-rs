use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, RenderOnce, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, claim_activation, is_plain, ring};
use crate::internal::frame::{Regions, Shell};
use crate::internal::state::{Bindable, Handler, key};
use crate::internal::text::Text;
use crate::theme::Theme;

/// One tab of [`Tabs`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabItem {
    /// What the value is while this tab is open. Unique within its tabs.
    pub id: SharedString,
    /// The text on the tab.
    pub label: SharedString,
    /// A number after the label, such as unread items.
    pub count: Option<u32>,
    /// Whether it cannot be opened.
    pub disabled: bool,
}

impl TabItem {
    /// A tab that says `label`.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            count: None,
            disabled: false,
        }
    }

    /// Put a number after the label, such as unread items.
    pub fn count(mut self, count: u32) -> Self {
        self.count = Some(count);
        self
    }

    /// Keep it from being opened.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// What [`Tabs`] show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabsReading {
    /// Every tab.
    pub tabs: Rc<[TabItem]>,
    /// The id of the open tab.
    pub value: SharedString,
    /// The open tab, unless the value fits none.
    pub selected: Option<TabItem>,
    /// Whether they ignore input.
    pub disabled: bool,
}

/// Views that share a place, and the tabs that switch between them.
///
/// The child is the open tab's view, so pick it by the same value. Left, Right, Home and End move
/// along the tabs, and skip disabled ones.
///
/// ```
/// use gpui::ParentElement;
/// use totemui::{Label, TabItem, Tabs};
///
/// let channel = Tabs::new("channel", "Channel", "levels", [
///     TabItem::new("levels", "LEVELS"),
///     TabItem::new("events", "EVENTS").count(3),
/// ])
/// .child(Label::new("PEAK -6 DB"));
/// ```
#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    label: SharedString,
    value: SharedString,
    tabs: Rc<[TabItem]>,
    on_change: Option<Handler<SharedString>>,
    disabled: bool,
    children: Vec<AnyElement>,
    shell: Shell<TabsReading>,
}

impl Tabs {
    /// Tabs with the one whose id is `value` open. Assistive technology calls them `label`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        tabs: impl Into<Rc<[TabItem]>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            tabs: tabs.into(),
            on_change: None,
            disabled: false,
            children: Vec::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the value: run this with the id of each tab that opens, and pass it back in
    /// `value`.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl ParentElement for Tabs {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Regions for Tabs {
    type Reading = TabsReading;

    fn shell(&mut self) -> &mut Shell<TabsReading> {
        &mut self.shell
    }
}

/// Where a key goes from the tab at `index` among `count` that can be opened.
fn destination(key: &str, index: usize, count: usize) -> Option<usize> {
    Some(match key {
        "right" => (index + 1) % count,
        "left" => (index + count - 1) % count,
        "home" => 0,
        "end" => count - 1,
        _ => return None,
    })
}

fn render_tab(
    tab: &TabItem,
    selected: bool,
    control: &Control,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::of(cx);
    let (edge, fill, text) = if control.pressed() {
        (theme.pink, theme.pink, theme.ink)
    } else if selected {
        (theme.paper, theme.paper, theme.ink)
    } else if control.hovered() {
        (theme.line, theme.panel, theme.paper)
    } else {
        (theme.line, theme.ink, theme.muted)
    };
    let count = if selected { text } else { theme.blue };
    let button = div()
        .relative()
        .flex()
        .flex_none()
        .gap(px(6.0))
        .px(px(8.0))
        .pt(px(4.0))
        .pb(px(2.0))
        .border(px(1.0))
        .border_b(px(0.0))
        .border_color(edge)
        .bg(fill)
        .text_color(text)
        .child(Text::new(tab.label.clone()))
        .children(
            tab.count
                .map(|number| Text::new(number.to_string()).color(count)),
        )
        .when(control.focus_visible(window), |button| {
            button.child(ring(theme.blue).bottom(px(1.0)))
        });
    control
        .attach(button, cx)
        .role(Role::Tab)
        .aria_label(tab.label.clone())
        .aria_selected(selected)
        .when_some(tab.count, |button, count| {
            button.aria_description(count.to_string())
        })
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id, tabs, disabled, ..
        } = self;
        let bound = Bindable::new(&id, self.value, self.on_change, window, cx);
        let value = bound.get(cx);
        let selected = tabs.iter().find(|tab| tab.id == value).cloned();
        let enabled = |tab: &TabItem| !disabled && !tab.disabled;
        // Tab stops once, even when the value names no tab or a disabled one.
        let stop = selected
            .iter()
            .chain(tabs.iter())
            .find(|tab| !tab.disabled)
            .map(|tab| tab.id.clone());
        let controls: Vec<Control> = tabs
            .iter()
            .map(|tab| {
                let id = (key(&id, "tab"), tab.id.clone()).into();
                let control = Control::new(&id, !enabled(tab), window, cx);
                control.tab_stop(stop.as_ref() == Some(&tab.id), cx);
                control
            })
            .collect();
        let scroll = window
            .use_keyed_state(key(&id, "scroll"), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();

        let buttons = tabs.iter().zip(&controls).map(|(tab, control)| {
            let (id, bound) = (tab.id.clone(), bound.clone());
            render_tab(tab, tab.id == value, control, window, cx).when(enabled(tab), |button| {
                button
                    .on_key_down(claim_activation)
                    .on_click(move |_, window, cx| bound.set(id.clone(), window, cx))
            })
        });
        let buttons: Vec<_> = buttons.collect();
        let stops: Rc<[(usize, SharedString, FocusHandle)]> = tabs
            .iter()
            .zip(&controls)
            .enumerate()
            .filter(|(_, (tab, _))| enabled(tab))
            .map(|(place, (tab, control))| (place, tab.id.clone(), control.focus_handle(cx)))
            .collect();
        let navigate = {
            let scroll = scroll.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let index = stops
                    .iter()
                    .position(|(_, id, _)| stop.as_ref() == Some(id));
                if is_plain(event)
                    && let Some(index) = index
                    && let Some(next) = destination(&event.keystroke.key, index, stops.len())
                {
                    cx.stop_propagation();
                    let (place, id, focus) = &stops[next];
                    bound.set(id.clone(), window, cx);
                    window.focus(focus, cx);
                    scroll.scroll_to_item(*place);
                }
            }
        };
        let theme = Theme::of(cx).clone();
        let list = div()
            .id(id.clone())
            .role(Role::TabList)
            .aria_label(self.label)
            .flex()
            .gap(px(2.0))
            .max_w_full()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&scroll)
            .border_b(px(1.0))
            .border_color(theme.paper)
            .on_key_down(navigate)
            .children(buttons);

        let children = self.children;
        let panel = (!children.is_empty()).then(|| {
            let control = Control::new(&key(&id, "panel"), false, window, cx);
            let ring = ring(theme.blue).inset(px(-3.0));
            let panel = div()
                .relative()
                .pt(px(8.0))
                .children(children)
                .when(control.focus_visible(window), |panel| panel.child(ring));
            control
                .attach(panel, cx)
                .cursor_default()
                .role(Role::TabPanel)
                .when_some(selected.clone(), |panel, tab| panel.aria_label(tab.label))
        });

        let reading = TabsReading {
            tabs,
            value,
            selected,
            disabled,
        };
        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .min_w_0()
            .max_w_full()
            .child(list)
            .children(panel);
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_wrap_around() {
        assert_eq!(destination("right", 2, 3), Some(0));
        assert_eq!(destination("left", 0, 3), Some(2));
        assert_eq!(destination("home", 2, 3), Some(0));
        assert_eq!(destination("end", 0, 3), Some(2));
        assert_eq!(destination("down", 0, 3), None);
    }
}
