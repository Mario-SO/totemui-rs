//! One channel strip three times over: still, on a moving backdrop, and moving itself. From
//! `src/demo/ParallaxTrial.tsx`.

use std::rc::Rc;

use gpui::{
    Bounds, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement, Pixels, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, fill, point,
    prelude::FluentBuilder, px, size,
};
use totemui::{
    Label, Layer, ParallaxContext, ParallaxInput, Point, Selector, SelectorOption, Theme, Tone,
    XYPad, XYPadOm,
};

use super::parts::{heading, section, title, toggle};
use super::recipes::{ChannelStrip, Depths};
use crate::chrome::{Named, named, prose};
use crate::shared::{SAMPLES, Shared};

const OUTPUT: f64 = 50.0;
/// How far a layer at full depth shifts, in pixels.
const TRAVEL: f64 = 4.0;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Compare,
    Still,
    Decor,
    Live,
}

named!(Mode {
    Compare = "COMPARE",
    Still = "STILL",
    Decor = "DECOR",
    Live = "LIVE"
});

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Pointer,
    Manual,
    Tilt,
    Pad,
}

named!(Source {
    Pointer = "POINTER",
    Manual = "MANUAL",
    Tilt = "TILT",
    Pad = "PAD"
});

#[derive(Clone, Copy, PartialEq)]
enum Depth {
    Half,
    Full,
}

named!(Depth {
    Half = "HALF",
    Full = "FULL"
});

impl Depth {
    fn factor(self) -> f64 {
        match self {
            Self::Half => 0.5,
            Self::Full => 1.0,
        }
    }
}

pub struct Parallax {
    shared: Entity<Shared>,
    samples: Rc<[f64]>,
    monitor: bool,
    motion: bool,
    mode: Mode,
    source: Source,
    depth: Depth,
    pad: Point,
}

impl Parallax {
    pub fn new(shared: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self {
            shared,
            samples: SAMPLES.into(),
            monitor: true,
            motion: true,
            mode: Mode::Compare,
            source: Source::Pointer,
            depth: Depth::Full,
            pad: Point::default(),
        }
    }

    fn input(&self) -> ParallaxInput {
        match self.source {
            Source::Pointer => ParallaxInput::Pointer,
            Source::Manual => ParallaxInput::Manual(Point::new(0.6, -0.4)),
            // No computer with a window has a sensor to ask.
            Source::Tilt => ParallaxInput::Tilt {
                gamma: 0.0,
                beta: 0.0,
            },
            Source::Pad => ParallaxInput::pad(self.pad),
        }
    }

    fn strip(&self, cx: &mut Context<Self>) -> ChannelStrip {
        ChannelStrip::new(self.samples.clone(), self.monitor, OUTPUT)
            .on_gain_change(cx.listener(|trial, gain: &f64, _, cx| {
                if trial.samples.last() != Some(gain) {
                    let kept = trial.samples.iter().skip(1).copied();
                    trial.samples = kept.chain([*gain]).collect();
                    cx.notify();
                }
            }))
            .on_monitor_change(cx.listener(|trial, monitor: &bool, _, cx| {
                trial.monitor = *monitor;
                cx.notify();
            }))
    }

    /// A strip between a backdrop and marks that move.
    fn moving(
        &self,
        id: &'static str,
        strip: ChannelStrip,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = Theme::of(cx);
        let depth = self.depth.factor();
        let layer = |depth, part: Div| div().absolute().inset_0().child(Layer::new(depth, part));
        ParallaxContext::new(id, &self.shared.read(cx).clock)
            .travel(TRAVEL)
            .disabled(!self.motion)
            .input(self.input())
            .child(layer(-depth, backdrop(&theme)))
            .child(strip)
            .child(layer(depth, marks(&theme)))
    }

    fn copies(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let theme = Theme::of(cx);
        let shows = |mode| self.mode == Mode::Compare || self.mode == mode;
        let mut copies = Vec::new();
        if shows(Mode::Still) {
            let frame = frame()
                .child(backdrop(&theme))
                .child(self.strip(cx))
                .child(marks(&theme));
            copies.push(copy("STILL", frame));
        }
        if shows(Mode::Decor) {
            let strip = self.strip(cx);
            let frame = frame().child(self.moving("decor", strip, cx));
            copies.push(copy("DECORATIVE", frame));
        }
        if shows(Mode::Live) {
            let depth = self.depth.factor();
            let strip = self.strip(cx).layered(Depths {
                gain: depth,
                history: -depth / 2.0,
                monitor: depth / 2.0,
                level: -depth,
            });
            let frame = frame().child(self.moving("live", strip, cx));
            copies.push(copy("INTERACTIVE", frame));
        }
        copies
    }
}

fn frame() -> Div {
    div().relative().flex_none().min_w(px(280.0)).p(px(12.0))
}

/// A frame under its name.
fn copy(name: &'static str, frame: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.0))
        .child(Label::new(name).tone(Tone::Muted))
        .child(frame.id(name))
}

/// Fill the frame and four pixels around it.
fn around() -> Div {
    let out = px(-4.0);
    div().absolute().top(out).right(out).bottom(out).left(out)
}

/// A bordered grid with a line every 16 pixels, a third as bright as other lines.
fn backdrop(theme: &Theme) -> Div {
    const STEP: f32 = 16.0;
    // One opaque color, so that lines do not add up where they cross.
    let color = theme.ink.blend(theme.line.opacity(0.35));
    let lines = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut gpui::App| {
        let Bounds {
            origin,
            size: whole,
        } = bounds;
        let count = |length: Pixels| (length / px(STEP)).ceil() as usize;
        for column in 0..count(whole.width) {
            let at = origin + point(px(column as f32 * STEP), px(0.0));
            window.paint_quad(fill(Bounds::new(at, size(px(1.0), whole.height)), color));
        }
        for row in 0..count(whole.height) {
            let at = origin + point(px(0.0), px(row as f32 * STEP));
            window.paint_quad(fill(Bounds::new(at, size(whole.width, px(1.0))), color));
        }
    };
    around()
        .border(px(1.0))
        .border_color(color)
        .child(canvas(|_, _, _| (), lines).size_full())
}

/// A tick in each corner.
fn marks(theme: &Theme) -> Div {
    let tick = || div().absolute().size(px(9.0)).border_color(theme.pink);
    let line = px(1.0);
    around().children([
        tick().top_0().left_0().border_t(line).border_l(line),
        tick().top_0().right_0().border_t(line).border_r(line),
        tick().bottom_0().left_0().border_b(line).border_l(line),
        tick().bottom_0().right_0().border_b(line).border_r(line),
    ])
}

/// Pick a value by name.
fn pick<T: Named + PartialEq>(
    label: &'static str,
    value: T,
    cx: &mut Context<Parallax>,
    write: fn(&mut Parallax, T),
) -> Selector {
    let options: Vec<_> = T::ALL
        .iter()
        .map(|value| SelectorOption::new(value.name(), value.name()))
        .collect();
    Selector::new(label, label, value.name(), options).on_change(cx.listener(
        move |trial, name: &SharedString, _, cx| {
            if let Some(value) = T::ALL.iter().find(|value| value.name() == name.as_ref()) {
                write(trial, *value);
                cx.notify();
            }
        },
    ))
}

impl Render for Parallax {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let set_motion = cx.listener(|trial, motion: &bool, _, cx| {
            trial.motion = *motion;
            cx.notify();
        });
        let controls = heading()
            .flex_wrap()
            .child(title("Parallax", Tone::Green).pt(px(1.0)))
            .child(toggle("MOTION", self.motion, set_motion))
            .child(pick("View", self.mode, cx, |trial, mode| trial.mode = mode))
            .child(pick("Input", self.source, cx, |trial, source| {
                trial.source = source;
            }))
            .child(pick("Depth", self.depth, cx, |trial, depth| {
                trial.depth = depth;
            }));
        let note = prose(
            "Still keeps every part fixed. Decorative moves only the backdrop and marks. Live puts \
             Channel Strip controls and readouts on separate interactive layers. Drag the live \
             gain fader or toggle its switch; pointer math stays on the stationary parent.",
            504.0,
        );
        let pad = (self.source == Source::Pad).then(|| {
            XYPad::new("pad", "Parallax pad", self.pad)
                .x_label("X")
                .y_label("Y")
                .on_change(cx.listener(|trial, pad: &Point, _, cx| {
                    trial.pad = *pad;
                    cx.notify();
                }))
                .om(XYPadOm::new().axis_labels(true).coordinates(true))
        });
        let compare = self.mode == Mode::Compare;
        let copies = self.copies(cx).into_iter();
        // The frames reach past the stage by a few pixels, and scrolling clips what does.
        let trial = section("Parallax trial")
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(-4.0))
            .right(px(-12.0))
            .pl(px(4.0))
            .pr(px(12.0))
            .overflow_y_scroll()
            .child(controls)
            .child(div().mb(px(16.0)).child(note))
            .children(pad)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(28.0))
                    .children(copies.map(|copy| {
                        // The strips are a little wider than their half of the page.
                        copy.when(compare, |copy| copy.flex_none().w(px(438.0)))
                    })),
            );
        div().relative().size_full().child(trial)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::views::View;
    use crate::views::bench::{Page, open};

    const COPIES: [&str; 3] = ["Channel gain", "Channel gain", "Interactive channel gain"];

    fn gains(cx: &mut VisualTestContext) -> Vec<(String, f64)> {
        let nodes = cx.nodes().into_iter();
        let faders = nodes.filter(|node| COPIES.iter().any(|name| node["label"] == *name));
        let mut gains: Vec<_> = faders
            .map(|node| {
                let name = node["label"].as_str().unwrap().to_string();
                (name, node["numeric_value"].as_f64().unwrap())
            })
            .collect();
        gains.sort_by(|a, b| a.0.cmp(&b.0));
        gains
    }

    #[gpui::test]
    fn the_strips_are_one_channel(cx: &mut TestAppContext) {
        let (cx, _) = open(View::Parallax, cx);
        cx.using("Interactive channel gain", "right");
        assert_eq!(gains(cx), COPIES.map(|name| (name.to_string(), 71.0)));
        cx.using("INTERACTIVE MONITOR", "space");
        assert_eq!(cx.aria("MONITOR")["toggled"], "False");
    }

    #[gpui::test]
    fn the_moving_fader_takes_a_drag(cx: &mut TestAppContext) {
        let (cx, _) = open(View::Parallax, cx);
        cx.using("COMPARE", "right right right");
        // The words above the rail are not as tall in a test, so look for it.
        for y in (100..400).step_by(4) {
            let at = |x: f32| point(px(12.0 + x), px(y as f32));
            cx.simulate_mouse_move(at(126.0), None, Modifiers::none());
            cx.wait(200);
            cx.simulate_mouse_down(at(126.0), MouseButton::Left, Modifiers::none());
            cx.simulate_mouse_move(at(162.0), MouseButton::Left, Modifiers::none());
            cx.wait(200);
            cx.simulate_mouse_up(at(162.0), MouseButton::Left, Modifiers::none());
            let dragged = gains(cx)[0].1;
            if dragged != 70.0 {
                assert!((85.0..=95.0).contains(&dragged), "{dragged}");
                return;
            }
        }
        panic!("the fader never moved");
    }

    #[gpui::test]
    fn each_view_shows_its_copies(cx: &mut TestAppContext) {
        let (cx, _) = open(View::Parallax, cx);
        assert_eq!(gains(cx).len(), 3);
        for expected in [1, 1, 1] {
            let current = ["COMPARE", "STILL", "DECOR", "LIVE"]
                .into_iter()
                .find(|name| cx.aria(name)["toggled"] == "True")
                .unwrap();
            cx.using(current, "right");
            assert_eq!(gains(cx).len(), expected);
        }
        assert!(cx.has("Interactive channel gain"));
    }

    #[gpui::test]
    fn the_pad_is_there_when_it_is_the_input(cx: &mut TestAppContext) {
        let (cx, _) = open(View::Parallax, cx);
        assert!(!cx.has("Parallax pad"));
        cx.using("POINTER", "right right right");
        assert!(cx.has("Parallax pad"));
        cx.using("Parallax pad X", "right");
        cx.using("MOTION", "space");
        cx.using("FULL", "left");
        assert_eq!(cx.aria("HALF")["toggled"], "True");
    }
}
