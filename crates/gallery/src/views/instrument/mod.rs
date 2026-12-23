//! An instrument put together from readouts, from `src/demo/instrument/`.

use gpui::{
    Context, Div, IntoElement, ParentElement, Render, SharedString, Stateful, Styled, Window, div,
    px,
};
use totemui::{
    Button, Clock, Controls, ControlsLayout, Live, LiveState, Selector, SelectorOption, Stepper,
    Tone, Treatment, WheelItem, WheelSelector,
};

use self::channel::Channel;
use self::data::header;
use self::scanner::Scanner;
use self::tracking::Tracking;
use super::parts::{heading, section, title, toggle};
use crate::chrome::{Named, motion_picker};
use crate::shared::directions;

mod board;
mod channel;
mod data;
mod scanner;
mod tracking;

pub use board::Board;

/// The width of each of the two columns.
const COLUMN: f32 = 296.0;

/// The panels of the instrument, with a control for what each of them shows.
pub struct Instrument {
    clock: Clock,
    treatment: Treatment,
    /// The place of the selected direction, from 1.
    slot: usize,
    directions: [WheelItem; 8],
    scanning: bool,
    labels: bool,
    panel: bool,
}

impl Instrument {
    pub fn new(clock: Clock, cx: &mut Context<Self>) -> Self {
        cx.observe(clock.entity(), |_, _, cx| cx.notify()).detach();
        Self {
            clock,
            treatment: Treatment::Inverse,
            slot: 3,
            directions: directions(),
            scanning: true,
            labels: true,
            panel: false,
        }
    }

    fn header(&self, cx: &Context<Self>) -> Stateful<Div> {
        let motion = if self.scanning {
            self.clock.fps(cx).hz()
        } else {
            0
        };
        let open = Button::new("board", "BOARD")
            .aria_label("Open TOTEMui board")
            .on_click(|_, _, cx| Board::open(cx));
        section("Header")
            .child(heading().child(title("Header", Tone::Green)).child(open))
            .child(header(motion))
    }

    fn controls(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let (action, layout, variants) = if self.panel {
            ("INLINE", ControlsLayout::Panel, "PX 4")
        } else {
            ("PANEL", ControlsLayout::Inline, "PX 5")
        };
        let switch = Button::new("layout", action)
            .aria_label("Panel layout")
            .aria_pressed(self.panel)
            .on_click(cx.listener(|instrument, _, _, cx| {
                instrument.panel = !instrument.panel;
                cx.notify();
            }));
        let controls = if self.scanning {
            let motion = format!("{} FPS", self.clock.fps(cx).hz());
            let picker = motion_picker("fps", "Motion FPS", &self.clock, cx);
            Controls::new("GLACIER", motion, variants).motion_control(picker)
        } else {
            Controls::new("GLACIER", "STILL", variants)
        };
        section("Controls")
            .child(
                heading()
                    .child(title("Controls", Tone::Green))
                    .child(switch),
            )
            .child(controls.layout(layout))
    }

    fn wheel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let selected = &self.directions[self.slot - 1];
        let stepper = Stepper::new("slot", "Slot", self.slot as f64)
            .range(1.0, 8.0)
            .on_change(cx.listener(|instrument, slot: &f64, _, cx| {
                instrument.slot = *slot as usize;
                cx.notify();
            }));
        let pin = Button::new("pin", if selected.pinned { "UNPIN" } else { "PIN" })
            .aria_label("Pin slot")
            .aria_pressed(selected.pinned)
            .on_click(cx.listener(|instrument, _, _, cx| {
                let direction = &mut instrument.directions[instrument.slot - 1];
                direction.pinned = !direction.pinned;
                cx.notify();
            }));
        let wheel = WheelSelector::new(
            "wheel",
            "Idea direction",
            selected.id.clone(),
            self.directions.clone(),
        )
        .on_change(cx.listener(|instrument, id: &SharedString, _, cx| {
            let place = instrument.directions.iter().position(|item| item.id == *id);
            if let Some(place) = place {
                instrument.slot = place + 1;
                cx.notify();
            }
        }));
        section("Idea wheel")
            .child(
                heading()
                    .child(title("Idea wheel", Tone::Green))
                    .child(div().flex_none().child(stepper))
                    .child(div().flex_none().child(pin)),
            )
            .child(wheel)
    }

    fn scope(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let label = cx.listener(|instrument, on: &bool, _, cx| {
            instrument.labels = *on;
            cx.notify();
        });
        let scan = cx.listener(|instrument, on: &bool, _, cx| {
            instrument.scanning = *on;
            cx.notify();
        });
        section("Scope")
            .child(
                heading()
                    .child(title("Scope", Tone::Green))
                    .child(toggle("TAGS", self.labels, label))
                    .child(toggle("SWEEP", self.scanning, scan)),
            )
            .child(Tracking::new(self.clock.clone(), self.scanning).labels(self.labels))
    }

    fn status(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let options: Vec<_> = Treatment::ALL
            .iter()
            .map(|treatment| SelectorOption::new(treatment.name(), treatment.name().to_uppercase()))
            .collect();
        let treatments = Selector::new(
            "treatment",
            "Chip treatment",
            self.treatment.name(),
            options,
        )
        .on_change(cx.listener(|instrument, id: &SharedString, _, cx| {
            let mut treatments = Treatment::ALL.iter();
            if let Some(treatment) = treatments.find(|treatment| treatment.name() == id.as_ref()) {
                instrument.treatment = *treatment;
                cx.notify();
            }
        }));
        section("Status")
            .child(
                heading()
                    .child(title("Status", Tone::Green))
                    .child(treatments),
            )
            .child(Channel {
                treatment: self.treatment,
            })
    }
}

impl Render for Instrument {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scanner = section("Scanner")
            .child(
                heading()
                    .child(title("Scanner", Tone::Green))
                    .child(Live::new(LiveState::Live)),
            )
            .child(Scanner);
        div()
            .flex()
            .flex_wrap()
            .items_start()
            .justify_between()
            .gap_y(px(48.0))
            .children(
                [
                    self.header(cx),
                    self.controls(cx),
                    self.wheel(cx),
                    self.scope(cx),
                    scanner,
                    self.status(cx),
                ]
                .map(|section| section.flex_none().w(px(COLUMN))),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext};
    use totemui::Fps;

    use crate::views::View;
    use crate::views::bench::{Page, open};

    fn tags(cx: &mut VisualTestContext) -> bool {
        cx.aria("TAGS")["toggled"] == "True"
    }

    #[gpui::test]
    fn the_stepper_and_the_wheel_share_a_slot(cx: &mut TestAppContext) {
        let (cx, _) = open(View::Instrument, cx);
        cx.using("Increase Slot", "space");
        assert_eq!(cx.aria("Idea direction")["value"], "CUT");
        cx.using("Idea direction", "right");
        assert_eq!(cx.aria("Idea direction")["value"], "REFRAME");
        cx.using("Decrease Slot", "space");
        assert_eq!(cx.aria("Idea direction")["value"], "CUT");
    }

    #[gpui::test]
    fn a_pin_stays_with_its_slot(cx: &mut TestAppContext) {
        let (cx, _) = open(View::Instrument, cx);
        assert_eq!(cx.aria("Pin slot")["toggled"], "False");
        cx.using("Pin slot", "space");
        assert_eq!(cx.aria("Pin slot")["toggled"], "True");
        cx.using("Increase Slot", "space");
        assert_eq!(cx.aria("Pin slot")["toggled"], "False");
    }

    #[gpui::test]
    fn the_sweep_carries_the_motion_control(cx: &mut TestAppContext) {
        let (cx, clock) = open(View::Instrument, cx);
        cx.using("Panel layout", "space");
        assert_eq!(cx.aria("Panel layout")["toggled"], "True");
        assert!(cx.has("Motion FPS"));
        cx.update(|_, cx| clock.set_fps(Fps::Fps8, cx));
        cx.wait(1_000);
        cx.using("SWEEP", "space");
        assert!(!cx.has("Motion FPS"));
        assert!(tags(cx));
        cx.using("TAGS", "space");
        assert!(!tags(cx));
    }

    #[gpui::test]
    fn the_board_opens_in_a_window_of_its_own(cx: &mut TestAppContext) {
        let (cx, _) = open(View::Instrument, cx);
        cx.using("Open TOTEMui board", "space");
        assert_eq!(cx.update(|_, cx| cx.windows().len()), 2);
    }

    #[gpui::test]
    fn the_board_points_its_wheel(cx: &mut TestAppContext) {
        let (cx, _) = open(View::Board, cx);
        cx.using("Idea direction", "right");
        assert_eq!(cx.aria("Idea direction")["value"], "CUT");
        for part in ["Idea wheel", "Scope", "Scanner", "Signal"] {
            assert!(cx.has(part), "{part}");
        }
    }
}
