//! The window: a header, an index and the view it points at.

use gpui::{
    AnyView, App, AppContext, Context, ElementId, Entity, EventEmitter, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use totemui::{Button, Fps, Label, Marker, MarkerShape, Theme, Tone};

use crate::chrome::motion_picker;
use crate::registry::{ENTRIES, Entry, Stream};
use crate::shared::Shared;
use crate::views::{Catalog, Page, View};

/// What the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// The catalog, scrolled to a specimen.
    Catalog(&'static str),
    View(View),
    /// The templates, with one of them open.
    Template(Page),
}

impl Default for Route {
    fn default() -> Self {
        Self::View(View::Home)
    }
}

impl Route {
    pub const CATALOG: Self = Self::Catalog("btn");

    /// Find a view by its name, or a specimen by its id.
    pub fn parse(name: &str) -> Option<Self> {
        if name == "catalog" {
            return Some(Self::CATALOG);
        }
        View::parse(name)
            .map(Self::View)
            .or_else(|| Page::parse(name).map(Self::Template))
            .or_else(|| Entry::find(name).map(|entry| Self::Catalog(entry.id)))
    }
}

/// The width of the index, and of the gap beside it.
const INDEX: f32 = 188.0;
const GUTTER: f32 = 28.0;
const PADDING: f32 = 12.0;
/// The widest the index and the stage get together.
const WIDEST: f32 = 1120.0;
/// The templates get the whole width, up to this.
const WIDEST_TEMPLATE: f32 = 1224.0;

/// Where else to read about the components.
pub const SITES: [(&str, &str); 2] = [
    (
        "FIGMA",
        "https://www.figma.com/design/tuosG9NRmJjFBGFJ4oTAMQ",
    ),
    ("GITHUB", "https://github.com/Mario-SO/totemui-rs"),
];

/// A view asks for another page through what they all share.
impl EventEmitter<Route> for Shared {}

pub struct Gallery {
    route: Route,
    shared: Entity<Shared>,
    catalog: Entity<Catalog>,
    view: Option<AnyView>,
    /// The rows of the index, in order.
    rows: Vec<FocusHandle>,
    index: ScrollHandle,
}

impl Gallery {
    pub fn new(route: Route, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shared = cx.new(|cx| Shared::new(cx));
        let clock = shared.read(cx).clock.clone();
        cx.observe(clock.entity(), |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&shared, window, |gallery, _, route: &Route, window, cx| {
            gallery.go(*route, window, cx);
        })
        .detach();
        let mut gallery = Self {
            route,
            catalog: cx.new(|cx| Catalog::new(shared.clone(), cx)),
            shared,
            view: None,
            rows: (0..ENTRIES.len() + View::ALL.len())
                .map(|_| cx.focus_handle().tab_stop(true))
                .collect(),
            index: ScrollHandle::new(),
        };
        if route != Route::CATALOG {
            gallery.go(route, window, cx);
        }
        gallery
    }

    fn go(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        self.route = route;
        self.view = match route {
            Route::Catalog(id) => {
                self.catalog
                    .update(cx, |catalog, cx| catalog.reveal(id, window, cx));
                None
            }
            Route::View(view) => Some(view.build(self.shared.clone(), cx)),
            Route::Template(page) => Some(page.build(&self.shared, cx)),
        };
        cx.notify();
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shared.update(cx, |shared, cx| {
            shared.clock.clone().set_fps(Fps::default(), cx);
            shared.reset(None, cx);
        });
        self.catalog.update(cx, |catalog, cx| catalog.reset(cx));
        if let Route::View(_) | Route::Template(_) = self.route {
            self.go(self.route, window, cx);
        }
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        // The logo is a value at twice its size, and leads to the landing page.
        let logo = "TOTEMui".chars().map(|letter| letter.to_string());
        let logo = div()
            .flex()
            .gap(px(2.0))
            .px(px(4.0))
            .pt(px(2.0))
            .bg(theme.paper)
            .text_color(theme.ink)
            .text_size(px(22.0))
            .line_height(px(24.0))
            .children(logo);
        let home = Route::View(View::Home);
        let logo = link("home", "TOTEMui home", cx)
            .on_click(cx.listener(move |gallery, _, window, cx| gallery.go(home, window, cx)))
            .child(logo);
        let shapes = [
            (MarkerShape::Cross, Tone::Blue),
            (MarkerShape::Rise, Tone::Green),
            (MarkerShape::Diamond, Tone::Red),
            (MarkerShape::Outline, Tone::Pink),
        ];
        let legend = shapes.map(|(shape, tone)| Marker::new(shape).tone(tone));

        let mut views = vec![self.tab("CATALOG", Route::CATALOG, cx)];
        views.extend(View::ALL.map(|view| self.tab(view.title(), Route::View(view), cx)));
        views.extend(SITES.map(|(title, address)| {
            link(key("site", title), title, cx)
                .on_click(move |_, _, cx| cx.open_url(address))
                .child(Label::new(title).tracking(1.0))
                .into_any_element()
        }));

        let clock = self.shared.read(cx).clock.clone();
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(12.0))
            .child(logo)
            .child(div().flex().items_center().gap(px(8.0)).children(legend))
            .child(div().flex().gap(px(8.0)).children(views))
            .child(div().flex_1())
            .child(motion_picker("fps", "Catalog motion FPS", &clock, cx))
            .child(
                Button::new("reset", "RESET")
                    .aria_label("Reset catalog")
                    .on_click(cx.listener(|gallery, _, window, cx| gallery.reset(window, cx))),
            )
    }

    fn is_current(&self, route: Route) -> bool {
        match (self.route, route) {
            (Route::Catalog(_), Route::Catalog(_)) => true,
            (Route::Template(_), there) => there == Route::View(View::Templates),
            (here, there) => here == there,
        }
    }

    fn tab(&self, title: &'static str, route: Route, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tone = if self.is_current(route) {
            Tone::Blue
        } else {
            Tone::Paper
        };
        link(key("tab", title), title, cx)
            .on_click(cx.listener(move |gallery, _, window, cx| gallery.go(route, window, cx)))
            .child(Label::new(title).tone(tone).tracking(1.0))
            .into_any_element()
    }

    fn index(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut handles = self.rows.iter();
        let mut rows = Vec::new();
        for (title, stream) in [
            ("SIGNALS", Stream::Signals),
            ("READOUTS", Stream::Readouts),
            ("HELPERS", Stream::Helpers),
        ] {
            let count = Entry::of(stream).count().to_string();
            rows.push(heading(title, count));
            for entry in Entry::of(stream) {
                let route = Route::Catalog(entry.id);
                let focus = handles.next();
                rows.extend(focus.map(|row| self.row(row, entry.name, entry.code(), route, cx)));
            }
        }
        rows.push(heading("COMPOSITIONS", String::new()));
        for view in View::ALL {
            let (focus, route) = (handles.next(), Route::View(view));
            rows.extend(focus.map(|row| self.row(row, view.name(), String::new(), route, cx)));
        }
        div()
            .id("index")
            .track_scroll(&self.index)
            .flex_none()
            .w(px(INDEX))
            .h_full()
            .overflow_y_scroll()
            .on_key_down(cx.listener(|gallery, event: &KeyDownEvent, window, cx| {
                if gallery.walk(&event.keystroke.key, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .children(rows)
    }

    /// Move focus along the index, stopping at its ends.
    fn walk(&self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let focused = self.rows.iter().position(|row| row.is_focused(window));
        let (Some(index), last) = (focused, self.rows.len() - 1) else {
            return false;
        };
        let next = match key {
            "down" | "right" => last.min(index + 1),
            "up" | "left" => index.saturating_sub(1),
            "home" => 0,
            "end" => last,
            _ => return false,
        };
        window.focus(&self.rows[next], cx);
        // Every group has a heading, which counts as an item of the index too.
        let group = ENTRIES.get(next).map_or(3, |entry| entry.stream as usize);
        self.index.scroll_to_item(next + group + 1);
        cx.notify();
        true
    }

    fn row(
        &self,
        focus: &FocusHandle,
        name: &'static str,
        code: String,
        route: Route,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let current = match route {
            Route::Catalog(_) => self.route == route,
            _ => self.is_current(route),
        };
        let (name_tone, code_tone) = if current {
            (Tone::Blue, Tone::Muted)
        } else {
            (Tone::Paper, Tone::Muted)
        };
        link(key("row", name), name, cx)
            .track_focus(focus)
            .flex()
            .justify_between()
            .py(px(1.0))
            .mb(px(1.0))
            .on_click(cx.listener(move |gallery, _, window, cx| gallery.go(route, window, cx)))
            .child(Label::new(name).tone(name_tone).tracking(1.0))
            .child(Label::new(code).tone(code_tone).tracking(1.0))
            .into_any_element()
    }
}

fn heading(title: &'static str, count: String) -> gpui::AnyElement {
    let muted = |text: SharedString| Label::new(text).tone(Tone::Muted).tracking(1.0);
    div()
        .flex()
        .justify_between()
        .mt(px(10.0))
        .mb(px(4.0))
        .child(muted(title.into()))
        .child(muted(count.into()))
        .into_any_element()
}

fn key(group: &'static str, name: &'static str) -> ElementId {
    (ElementId::from(group), name).into()
}

/// A focusable link, highlighted while it has keyboard focus.
pub fn link(id: impl Into<ElementId>, label: &'static str, cx: &App) -> gpui::Stateful<gpui::Div> {
    let blue = Theme::of(cx).blue;
    div()
        .id(id)
        .role(Role::Link)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .focus_visible(|style| style.bg(blue.opacity(0.25)))
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let page = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .bg(theme.ink)
            .text_color(theme.paper)
            .font_family(theme.font.clone())
            .text_size(px(11.0))
            .line_height(px(13.0));
        let view = self.view.clone();
        // The landing page has a header of its own, and the consoles need the room of the index.
        let view = match (self.route, view) {
            (Route::View(View::Home), Some(home)) => return page.child(home),
            (Route::View(View::Consoles), Some(consoles)) => {
                let header = div()
                    .flex_none()
                    .w_full()
                    .p(px(PADDING))
                    .child(self.header(cx));
                let stage = div().flex_1().min_h_0().w_full().child(consoles);
                return page.child(header).child(stage);
            }
            (_, view) => view,
        };
        let templates = self.is_current(Route::View(View::Templates));
        let widest = if templates { WIDEST_TEMPLATE } else { WIDEST };
        let width = (window.viewport_size().width - px(2.0 * PADDING)).min(px(widest));
        let index = if templates { 0.0 } else { INDEX + GUTTER };
        let stage = width - px(index);
        self.catalog.update(cx, |catalog, _| catalog.fit(stage));
        page.child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(16.0))
                .w(width)
                .pt(px(PADDING))
                .child(self.header(cx))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .gap(px(GUTTER))
                        .when(!templates, |row| row.child(self.index(cx)))
                        .child(div().flex_none().w(stage).h_full().map(|stage| match view {
                            Some(view) => stage.child(view),
                            None => stage.child(self.catalog.clone()),
                        })),
                ),
        )
    }
}
