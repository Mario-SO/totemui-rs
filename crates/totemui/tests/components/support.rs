//! A window with a component in its top left corner, and ways to use it and look at it.

use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, IntoElement, KeyUpEvent, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, ScrollDelta, ScrollEvent,
    Styled, TestAppContext, VisualTestContext, Window, div, point, px,
};
use serde_json::Value as Json;

type Draw = Box<dyn FnMut(&mut Window, &mut App) -> AnyElement>;

/// Draws the component under test anew for every frame, as an app would.
struct Bench {
    draw: Draw,
}

impl Render for Bench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_start()
            .child((self.draw)(window, cx))
    }
}

/// Open a window on whatever `draw` returns.
pub fn mount<E: IntoElement>(
    cx: &mut TestAppContext,
    mut draw: impl FnMut(&mut Window, &mut App) -> E + 'static,
) -> &mut VisualTestContext {
    cx.update(totemui::init);
    let draw: Draw = Box::new(move |window, cx| draw(window, cx).into_any_element());
    let (_, cx) = cx.add_window_view(|_, _| Bench { draw });
    cx.update(|window, _| window.activate_window());
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    cx
}

/// What a callback was given, in order. Clone it into the callback.
pub struct Log<T>(Rc<RefCell<Vec<T>>>);

impl<T> Clone for Log<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: Clone + Debug + 'static> Log<T> {
    pub fn new() -> Self {
        Self(Rc::default())
    }

    /// A callback that writes down its argument.
    pub fn listener(&self) -> impl Fn(&T, &mut Window, &mut App) + 'static {
        let log = self.clone();
        move |entry, _, _| log.push(entry.clone())
    }

    pub fn push(&self, entry: T) {
        self.0.borrow_mut().push(entry);
    }

    /// What was written since the last call.
    pub fn take(&self) -> Vec<T> {
        self.0.take()
    }
}

/// A place in the window, in pixels.
pub fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

/// Using a control, in fewer words than GPUI needs.
pub trait Hands {
    fn press(&mut self, x: f32, y: f32);
    fn drag(&mut self, x: f32, y: f32);
    fn release(&mut self, x: f32, y: f32);
    fn click(&mut self, x: f32, y: f32);
    fn double_click(&mut self, x: f32, y: f32);
    /// Press and release keys, separated by spaces.
    fn keys(&mut self, keys: &'static str);
    /// Scroll by lines of a wheel. Up is positive.
    fn scroll(&mut self, x: f32, y: f32, lines: f32);
    /// Let time pass.
    fn wait(&mut self, ms: u64);
    /// What assistive technology is told about the node labelled `name`.
    fn aria(&mut self, name: &str) -> Json;
    /// The same for the only node with a role.
    fn aria_role(&mut self, role: &str) -> Json;
    /// Whether assistive technology is told about a node labelled `name`.
    fn has(&mut self, name: &str) -> bool;
    /// The label of the node that has focus.
    fn focused(&mut self) -> Option<String>;
}

impl Hands for VisualTestContext {
    fn press(&mut self, x: f32, y: f32) {
        self.simulate_mouse_down(at(x, y), MouseButton::Left, Modifiers::none());
    }

    fn drag(&mut self, x: f32, y: f32) {
        self.simulate_mouse_move(at(x, y), MouseButton::Left, Modifiers::none());
    }

    fn release(&mut self, x: f32, y: f32) {
        self.simulate_mouse_up(at(x, y), MouseButton::Left, Modifiers::none());
    }

    fn click(&mut self, x: f32, y: f32) {
        self.simulate_click(at(x, y), Modifiers::none());
    }

    fn double_click(&mut self, x: f32, y: f32) {
        self.click(x, y);
        let (position, button, modifiers) = (at(x, y), MouseButton::Left, Modifiers::none());
        self.simulate_event(MouseDownEvent {
            position,
            button,
            modifiers,
            click_count: 2,
            first_mouse: false,
        });
        self.simulate_event(MouseUpEvent {
            position,
            button,
            modifiers,
            click_count: 2,
        });
    }

    fn keys(&mut self, keys: &'static str) {
        for key in keys.split(' ') {
            self.simulate_keystrokes(key);
            let keystroke = Keystroke::parse(key).unwrap();
            self.simulate_event(KeyUpEvent { keystroke });
        }
    }

    fn scroll(&mut self, x: f32, y: f32, lines: f32) {
        self.simulate_event(ScrollEvent {
            position: at(x, y),
            delta: ScrollDelta::Lines(point(0.0, lines)),
            ..Default::default()
        });
    }

    fn wait(&mut self, ms: u64) {
        self.executor().advance_clock(Duration::from_millis(ms));
        self.run_until_parked();
    }

    fn aria(&mut self, name: &str) -> Json {
        aria(self, "label", name)
    }

    fn aria_role(&mut self, role: &str) -> Json {
        aria(self, "role", role)
    }

    fn has(&mut self, name: &str) -> bool {
        let tree = tree(self);
        let mut nodes = tree["nodes"].as_object().unwrap().values();
        nodes.any(|node| node["aria"]["label"] == name)
    }

    fn focused(&mut self) -> Option<String> {
        let tree = tree(self);
        let node = &tree["nodes"][tree["gpui_focus"].as_str()?];
        node["aria"]["label"].as_str().map(str::to_string)
    }
}

/// The first node whose `field` is `value`.
fn aria(cx: &mut VisualTestContext, field: &str, value: &str) -> Json {
    let tree = tree(cx);
    let nodes = tree["nodes"].as_object().unwrap();
    nodes
        .values()
        .map(|node| &node["aria"])
        .find(|aria| aria[field] == value)
        .unwrap_or_else(|| panic!("no {field} is {value} in {tree:#}"))
        .clone()
}

/// GPUI's report of the last frame's accessibility tree.
fn tree(cx: &mut VisualTestContext) -> Json {
    cx.run_until_parked();
    let report = cx.update(|window, _| window.debug_a11y_tree_json());
    serde_json::from_str(&report.unwrap()).unwrap()
}
