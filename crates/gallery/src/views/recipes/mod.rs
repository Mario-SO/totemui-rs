//! Components at work together, from `src/demo/Recipes.tsx` and `src/demo/recipes/`.

use std::rc::Rc;

use gpui::{
    AnyElement, AppContext, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use totemui::{
    AxisRange, Button, Callout, CalloutAccent, CalloutOm, ChatHighlight, ChatOutput, ChatOutputOm,
    ChatSize, Clock, Encoder, EventLanes, EventLanesOm, Fader, FaderOm, Grid, GridDisplay, GridOm,
    GridSystem, Label, LaneDensity, LaneTrack, Live, LiveState, MovementTrail, MovementTrailPath,
    OptionRow, OptionRowOm, Panel, PanelOm, PanelTitleStyle, Part, Point, Selector, SelectorOm,
    SelectorOption, Stepper, Supplied, TextInput, TextInputOm, Theme, ThemeScope, TimeAxis,
    TimeAxisTicks, Tone, Treatment, Value, ValueOm, XYPad, XYPadOm, XYPadReading, prelude::*,
};

use self::budget::Budget;
use self::message::Message;
use self::parameter_monitor::ParameterMonitor;
use self::performance_pad::PerformancePad;
use self::sample_editor::SampleEditor;
use super::instrument::Instrument;
use super::parts::{heading, section, title, toggle};
use crate::shared::{MOVEMENT, SAMPLES, Shared};
use crate::specimens::{response, tracks};

mod budget;
mod channel_strip;
mod message;
mod parameter_monitor;
mod performance_pad;
mod sample_editor;
#[cfg(test)]
mod tests;
mod trace;

pub use channel_strip::{ChannelStrip, Depths};

/// The width of the wide and the narrow column.
const COLUMNS: [f32; 2] = [430.0, 254.0];
const SPATIAL_COLUMNS: [f32; 2] = [362.0, 284.0];

const HIGHLIGHTS: [(&str, ChatHighlight); 3] = [
    ("MARKER", ChatHighlight::Marker),
    ("INK", ChatHighlight::Ink),
    ("OFF", ChatHighlight::Off),
];
const SYSTEMS: [(&str, GridSystem); 2] =
    [("XY", GridSystem::Cartesian), ("POLAR", GridSystem::Polar)];
const DISPLAYS: [(&str, GridDisplay); 3] = [
    ("PLOT", GridDisplay::Grid),
    ("PAIR", GridDisplay::Coordinates),
    ("BOTH", GridDisplay::Both),
];

/// A row of the page that a link can lead to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Position = 3,
    Instrument = 4,
}

pub struct Recipes {
    samples: Rc<[f64]>,
    /// Whether the samples are the ones the page opened with, which cover ten seconds.
    untouched: bool,
    output: f64,
    used: f64,
    monitor: bool,
    pad: Entity<PerformancePad>,
    editor: Entity<SampleEditor>,
    tracks: Rc<[LaneTrack]>,
    sparse: bool,
    points: Rc<[Point]>,
    system: GridSystem,
    display: GridDisplay,
    plot: bool,
    overlay: bool,
    solid: bool,
    content: bool,
    third: bool,
    instrument: Entity<Instrument>,
    message: Entity<Message>,
    highlight: ChatHighlight,
    reading: bool,
    scroll: ScrollHandle,
}

impl Recipes {
    pub fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let clock: Clock = shared.read(cx).clock.clone();
        let editor = cx.new(|_| SampleEditor::new(clock.clone()));
        let message = cx.new(|cx| Message::new(clock.clone(), cx));
        cx.observe(&editor, |_, _, cx| cx.notify()).detach();
        cx.observe(&message, |_, _, cx| cx.notify()).detach();
        Self {
            samples: SAMPLES.into(),
            untouched: true,
            output: 50.0,
            used: 700.0,
            monitor: true,
            pad: cx.new(|_| PerformancePad::new()),
            editor,
            tracks: tracks(),
            sparse: false,
            points: MOVEMENT.map(Point::from).into(),
            system: GridSystem::Cartesian,
            display: GridDisplay::Both,
            plot: false,
            overlay: false,
            solid: false,
            content: true,
            third: true,
            instrument: cx.new(|cx| Instrument::new(clock, cx)),
            message,
            highlight: ChatHighlight::Marker,
            reading: false,
            scroll: ScrollHandle::new(),
        }
    }

    /// Open the page at a row further down.
    pub fn at(self, anchor: Anchor) -> Self {
        self.scroll.scroll_to_top_of_item(anchor as usize);
        self
    }

    fn set_gain(&mut self, gain: f64, cx: &mut Context<Self>) {
        if let Some(samples) = pushed(&self.samples, gain) {
            self.samples = samples;
            self.untouched = false;
            cx.notify();
        }
    }

    fn move_to(&mut self, point: Point, cx: &mut Context<Self>) {
        if let Some(points) = pushed(&self.points, point) {
            self.points = points;
            cx.notify();
        }
    }

    fn live(&self) -> LiveState {
        match (self.monitor, self.output) {
            (false, _) => LiveState::Offline,
            (true, 0.0) => LiveState::Held,
            (true, _) => LiveState::Live,
        }
    }

    fn channel_strip(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let set_gain = cx.listener(|page, gain: &f64, _, cx| page.set_gain(*gain, cx));
        let strip = ChannelStrip::new(self.samples.clone(), self.monitor, self.output)
            .on_gain_change(set_gain)
            .on_monitor_change(set(cx, |page, on| page.monitor = on));
        let output = Fader::new("output", "OUTPUT", self.output)
            .on_change(set(cx, |page, output| page.output = output))
            .om(FaderOm::new().label(true).value(Part::with(|value: Value| {
                value.om(ValueOm::new().unit("%"))
            })));
        section("Channel strip")
            .child(
                heading()
                    .child(caption("Channel strip", Tone::Blue))
                    .child(Live::new(self.live())),
            )
            .child(strip)
            .child(output)
    }

    fn performance_pad(&self) -> impl IntoElement + use<> {
        section("Performance pad")
            .child(heading().child(caption("Performance pad", Tone::Blue)))
            .child(self.pad.clone())
    }

    fn budget(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tokens = Stepper::new("tokens", "Tokens", self.used)
            .range(0.0, 1000.0)
            .step(100.0)
            .default_value(700.0)
            .on_change(set(cx, |page, used| page.used = used));
        section("Budget")
            .child(
                heading()
                    .child(caption("Budget", Tone::Green))
                    .child(tokens),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(40.0))
                    .gap_y(px(20.0))
                    .child(Budget::new("tokens-used", self.used, 1000.0))
                    .child(Budget::new("nearly-used", 900.0, 1000.0)),
            )
    }

    fn parameter_monitor(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let gain = self.samples.last().copied().unwrap_or_default();
        let monitor = ParameterMonitor::new("GAIN", 60.0, self.samples.clone())
            .window(self.untouched.then_some(10));
        let encoder = Encoder::new("encoder", "Gain encoder", gain)
            .on_change(cx.listener(|page, gain: &f64, _, cx| page.set_gain(*gain, cx)));
        section("Parameter monitor")
            .child(heading().child(caption("Parameter monitor", Tone::Green)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(24.0))
                    .child(monitor)
                    .child(encoder),
            )
    }

    fn sample_editor(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let looping = self.editor.read(cx).looping();
        let set_looping = cx.listener(|page, looping: &bool, _, cx| {
            page.editor
                .update(cx, |editor, cx| editor.set_looping(*looping, cx));
        });
        section("Sample editor")
            .child(
                heading()
                    .child(caption("Sample editor", Tone::Blue))
                    .child(toggle("LOOP", looping, set_looping)),
            )
            .child(self.editor.clone())
    }

    fn event_lanes(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let position = self.editor.read(cx).position();
        let density = if self.sparse {
            LaneDensity::Sparse
        } else {
            LaneDensity::Full
        };
        let lanes = EventLanes::new(self.tracks.clone(), (0.0, 60.0))
            .density(density)
            .om(EventLanesOm::new().playhead(position));
        let axis = TimeAxis::new(position, 60.0).ticks(TimeAxisTicks::Major);
        section("Event lanes")
            .child(
                heading()
                    .child(caption("Event lanes", Tone::Green))
                    .child(toggle(
                        "SPARSE",
                        self.sparse,
                        set(cx, |page, on| page.sparse = on),
                    )),
            )
            .child(lanes)
            .child(div().ml(px(23.0)).child(axis))
    }

    fn trail(&self) -> impl Fn() -> MovementTrail + use<> {
        let points = self.points.clone();
        let path = if self.solid {
            MovementTrailPath::Solid
        } else {
            MovementTrailPath::Fading
        };
        move || MovementTrail::new(points.clone()).path(path)
    }

    fn xy_pad(&self, point: Point, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let axes = Part::custom(|reading: &XYPadReading, _, _| {
            let axis =
                |label: &SharedString, tone| Label::new(label.clone()).tone(tone).tracking(1.0);
            div()
                .flex()
                .gap(px(16.0))
                .pt(px(8.0))
                .pb(px(9.0))
                .child(axis(&reading.x_label, Tone::Blue))
                .child(axis(&reading.y_label, Tone::Pink))
        });
        let trail = self.trail();
        let pad = XYPad::new("position", "Position", point)
            .x_label("X PAN")
            .y_label("Y TILT")
            .on_change(cx.listener(|page, point: &Point, _, cx| page.move_to(*point, cx)))
            .om(XYPadOm::new()
                .axis_labels(axes)
                .grid(self.plot)
                .coordinates(true)
                .trail(self.overlay.then(&trail)));
        let option = OptionRow::new("trail", "MOVEMENT TRAIL", self.overlay)
            .width(150.0)
            .on_change(set(cx, |page, on| page.overlay = on))
            .om(OptionRowOm::new().preview(Supplied::custom(move |_, _, _| trail())));
        section("XY pad")
            .child(
                heading()
                    .child(caption("XY pad", Tone::Blue))
                    .child(toggle(
                        "GRID",
                        self.plot,
                        set(cx, |page, on| page.plot = on),
                    ))
                    .child(toggle(
                        "SOLID",
                        self.solid,
                        set(cx, |page, on| page.solid = on),
                    )),
            )
            .child(spread().child(pad).child(option))
    }

    fn grid(&self, point: Point, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (system, display) = (self.system, self.display);
        let preview = move || {
            let range = AxisRange::new(-64.0, 64.0);
            Grid::new()
                .point(point)
                .system(system)
                .display(display)
                .x_range(range)
                .y_range(range)
                .om(GridOm::new().point(true))
        };
        let systems = pick("System", &SYSTEMS, system, cx, |page, system| {
            page.system = system;
        });
        let displays = pick("Display", &DISPLAYS, display, cx, |page, display| {
            page.display = display;
        })
        .om(SelectorOm::new().preview(Supplied::custom(move |_, _, _| preview())));
        let theme = Theme {
            gap: px(9.0),
            ..(*Theme::of(cx)).clone()
        };
        section("Grid")
            .child(heading().child(caption("Grid", Tone::Green)).child(systems))
            .child(ThemeScope::new(theme).child(displays))
    }

    fn panel(&self, point: Point, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let panel = |title, style, value: f64| {
            Panel::new(title)
                .title_style(style)
                .om(PanelOm::new().content(self.content))
                .child(Value::new(value).treatment(Treatment::Plain))
        };
        section("Panel")
            .child(heading().child(caption("Panel", Tone::Green)).child(toggle(
                "CONTENT",
                self.content,
                set(cx, |page, on| page.content = on),
            )))
            .child(
                spread()
                    .child(panel("PAN", PanelTitleStyle::Tab, point.x))
                    .child(panel("TILT", PanelTitleStyle::Caption, point.y)),
            )
    }

    fn callout(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let accents = [
            CalloutAccent::Neutral,
            CalloutAccent::Signal,
            CalloutAccent::Secondary,
        ];
        let third = self.third;
        section("Callout")
            .child(
                heading()
                    .child(caption("Callout", Tone::Green))
                    .child(toggle("THIRD", third, set(cx, |page, on| page.third = on))),
            )
            .child(spread().children(accents.map(|accent| {
                Callout::new("SIG 35", "SNR -7")
                    .third("DUR 6.9s")
                    .accent(accent)
                    .om(CalloutOm::new().third(third))
            })))
    }

    fn chat_output(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let message = self.message.read(cx);
        let streaming = message.replaying();
        let runs: Vec<_> = response().into_iter().take(message.revealed).collect();
        let size = if self.reading {
            ChatSize::Reading
        } else {
            ChatSize::Compact
        };
        let answer = ChatOutput::new(runs)
            .id("answer")
            .size(size)
            .highlight(self.highlight)
            .om(ChatOutputOm::new()
                .header("TOTEMUI")
                .time(12.0)
                .streaming(streaming));
        let highlights = pick(
            "Highlight",
            &HIGHLIGHTS,
            self.highlight,
            cx,
            |page, highlight| page.highlight = highlight,
        );
        let action = if self.reading { "SM" } else { "LG" };
        let resize = Button::new("size", action)
            .aria_label(format!("{action} Large text"))
            .aria_pressed(self.reading)
            .on_click(cx.listener(|page, _, _, cx| {
                page.reading = !page.reading;
                cx.notify();
            }));
        section("Chat output")
            .child(
                heading()
                    .child(caption("Chat output", Tone::Green))
                    .child(highlights)
                    .child(resize),
            )
            .child(answer)
    }

    fn trace(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let send = |page: &mut Self, cx: &mut Context<Self>| {
            page.message.update(cx, Message::send);
        };
        let message = self.message.read(cx);
        let trace = message.trace();
        let button = if message.pending() {
            Button::new("apply", "APPLY").on_click(cx.listener(|page, _, _, cx| {
                page.message.update(cx, Message::apply);
            }))
        } else {
            Button::new("send", "SEND")
                .disabled(!message.can_send())
                .on_click(cx.listener(move |page, _, _, cx| send(page, cx)))
        };
        let input = TextInput::new("message", "Message", message.instruction.clone())
            .placeholder("Enter a message")
            .on_change(cx.listener(|page, instruction: &SharedString, _, cx| {
                page.message.update(cx, |message, cx| {
                    message.instruction = instruction.clone();
                    cx.notify();
                });
            }))
            .on_submit(cx.listener(move |page, _: &SharedString, _, cx| send(page, cx)))
            .om(TextInputOm::new().trace(move |_, _, _| trace));
        section("Trace")
            .child(heading().child(caption("Trace", Tone::Blue)).child(button))
            .child(section("Text input").child(input))
    }
}

/// `history` with `value` at its end in place of its first entry, unless it ends with that already.
fn pushed<T: Clone + PartialEq>(history: &Rc<[T]>, value: T) -> Option<Rc<[T]>> {
    (history.last() != Some(&value)).then(|| {
        let kept = history.iter().skip(1).cloned();
        kept.chain(std::iter::once(value)).collect()
    })
}

/// A listener that writes a new value to the page.
fn set<T: Copy + 'static>(
    cx: &mut Context<Recipes>,
    write: impl Fn(&mut Recipes, T) + 'static,
) -> impl Fn(&T, &mut Window, &mut gpui::App) + 'static {
    cx.listener(move |page, value: &T, _, cx| {
        write(page, *value);
        cx.notify();
    })
}

/// Pick one of a few named values.
fn pick<T: Copy + PartialEq + 'static>(
    label: &'static str,
    choices: &'static [(&'static str, T)],
    value: T,
    cx: &mut Context<Recipes>,
    write: impl Fn(&mut Recipes, T) + 'static,
) -> Selector {
    let options: Vec<_> = choices
        .iter()
        .map(|&(name, _)| SelectorOption::new(name, name))
        .collect();
    let named = |(_, choice): &&(&'static str, T)| *choice == value;
    let current = choices.iter().find(named).map_or_default(|&(name, _)| name);
    Selector::new(label, label, current, options).on_change(cx.listener(
        move |page, name: &SharedString, _, cx| {
            if let Some(&(_, value)) = choices.iter().find(|(choice, _)| name == *choice) {
                write(page, value);
                cx.notify();
            }
        },
    ))
}

/// The title of a section, a pixel lower than its line, where it sits in the original.
fn caption(text: &'static str, tone: Tone) -> impl IntoElement {
    title(text, tone).pt(px(1.0))
}

/// Things at both ends of a section, and between them.
fn spread() -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_start()
        .justify_between()
        .gap(px(12.0))
}

/// Two columns of sections, or one where there is no room for two.
fn row<const N: usize>(widths: [f32; 2], sections: [AnyElement; N]) -> Div {
    let sections = sections.into_iter().enumerate().map(|(index, section)| {
        let width = px(widths[index % 2]);
        div().flex_none().w(width).max_w_full().child(section)
    });
    div()
        .flex()
        .flex_wrap()
        .items_start()
        .justify_between()
        .gap_y(px(60.0))
        .children(sections)
}

impl Render for Recipes {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let height = window.viewport_size().height;
        let gap = (height * 0.06).clamp(px(36.0), px(72.0));
        let point = self.points.last().copied().unwrap_or_default();
        let answer = self.chat_output(cx);
        let trace = self.trace(cx);
        let [wide, narrow] = COLUMNS;
        div()
            .id("recipes")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(24.0))
                    .child(caption("Recipes", Tone::Green)),
            )
            .child(
                row(
                    COLUMNS,
                    [
                        self.channel_strip(cx).into_any_element(),
                        self.performance_pad().into_any_element(),
                        self.budget(cx).into_any_element(),
                        self.parameter_monitor(cx).into_any_element(),
                    ],
                )
                .mt(gap),
            )
            .child(
                row(
                    COLUMNS,
                    [
                        self.sample_editor(cx).into_any_element(),
                        self.event_lanes(cx).into_any_element(),
                    ],
                )
                .mt(gap),
            )
            .child(
                row(
                    SPATIAL_COLUMNS,
                    [
                        self.xy_pad(point, cx).into_any_element(),
                        self.grid(point, cx).into_any_element(),
                        self.panel(point, cx).into_any_element(),
                        self.callout(cx).into_any_element(),
                    ],
                )
                .mt(gap),
            )
            .child(
                div()
                    .mt((height * 0.1).clamp(px(60.0), px(112.0)))
                    .child(self.instrument.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap_y(px(60.0))
                    .mt(gap)
                    .child(answer.map(|answer| {
                        if self.reading {
                            answer.w_full()
                        } else {
                            answer.w(px(wide)).max_w_full()
                        }
                    }))
                    .child(div().w(px(narrow)).child(trace)),
            )
    }
}
