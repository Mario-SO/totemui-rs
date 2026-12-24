//! A page of its own in a window, used as assistive technology does: by name, from the keyboard.

use std::time::Duration;

use gpui::{
    AnyView, AppContext, Context, IntoElement, KeyUpEvent, Keystroke, ParentElement, Render,
    Styled, TestAppContext, VisualTestContext, Window, div, px, size,
};
use serde_json::Value as Json;
use totemui::Clock;

use super::View;
use crate::app::{Gallery, Route};
use crate::shared::Shared;

struct Stage(AnyView);

impl Render for Stage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(904.0)).h_full().child(self.0.clone())
    }
}

/// Open a window tall enough for all of `view`. Its clock is the second result.
pub fn open(view: View, cx: &mut TestAppContext) -> (&mut VisualTestContext, Clock) {
    cx.update(crate::prepare);
    let shared = cx.new(|cx| Shared::new(cx));
    let clock = shared.read_with(cx, |shared, _| shared.clock.clone());
    let (_, cx) = cx.add_window_view(|_, cx| Stage(view.build(shared, cx)));
    (settle(cx, 904.0, 2400.0), clock)
}

/// Open the app at `route`, as wide as it starts out.
pub fn launch(route: Route, height: f32, cx: &mut TestAppContext) -> &mut VisualTestContext {
    cx.update(crate::prepare);
    let (_, cx) = cx.add_window_view(|window, cx| Gallery::new(route, window, cx));
    settle(cx, 1280.0, height)
}

fn settle(cx: &mut VisualTestContext, width: f32, height: f32) -> &mut VisualTestContext {
    cx.simulate_resize(size(px(width), px(height)));
    cx.update(|window, _| window.activate_window());
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    cx
}

/// The number that a slider or a meter called `name` is at.
pub fn number(cx: &mut VisualTestContext, name: &str) -> f64 {
    cx.aria(name)["numeric_value"].as_f64().unwrap()
}

pub trait Page {
    /// Every node assistive technology is told about.
    fn nodes(&mut self) -> Vec<Json>;
    /// The label of the control that has focus.
    fn focused(&mut self) -> Option<String>;
    /// Press and release keys, separated by spaces.
    fn keys(&mut self, keys: &'static str);
    /// Let time pass.
    fn wait(&mut self, ms: u64);

    /// What assistive technology is told about the node labelled `name`.
    fn aria(&mut self, name: &str) -> Json {
        let node = self.nodes().into_iter().find(|node| node["label"] == name);
        node.unwrap_or_else(|| panic!("nothing is called {name}"))
    }

    fn has(&mut self, name: &str) -> bool {
        self.nodes().iter().any(|node| node["label"] == name)
    }

    /// Walk to the control called `name` with Tab, and press keys there.
    fn using(&mut self, name: &str, keys: &'static str) {
        for _ in 0..400 {
            if self.focused().as_deref() == Some(name) {
                return self.keys(keys);
            }
            self.keys("tab");
        }
        panic!("Tab does not reach {name}");
    }
}

fn tree(cx: &mut VisualTestContext) -> Json {
    cx.run_until_parked();
    let report = cx.update(|window, _| window.debug_a11y_tree_json());
    serde_json::from_str(&report.unwrap()).unwrap()
}

impl Page for VisualTestContext {
    fn nodes(&mut self) -> Vec<Json> {
        let tree = tree(self);
        let nodes = tree["nodes"].as_object().unwrap();
        nodes.values().map(|node| node["aria"].clone()).collect()
    }

    fn focused(&mut self) -> Option<String> {
        let tree = tree(self);
        let node = &tree["nodes"][tree["gpui_focus"].as_str()?];
        node["aria"]["label"].as_str().map(str::to_string)
    }

    fn keys(&mut self, keys: &'static str) {
        for key in keys.split(' ') {
            self.simulate_keystrokes(key);
            let keystroke = Keystroke::parse(key).unwrap();
            self.simulate_event(KeyUpEvent { keystroke });
        }
    }

    fn wait(&mut self, ms: u64) {
        self.executor().advance_clock(Duration::from_millis(ms));
        self.run_until_parked();
    }
}
