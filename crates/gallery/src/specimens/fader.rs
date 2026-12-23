use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};
use totemui::{
    Binding, Delta, DeltaOm, Fader, FaderOm, Label, Meter, MeterOm, OptionRow, Orientation, Part,
    Sparkline, Tone, Value, ValueOm, prelude::*,
};

use super::Specimen;
use crate::chrome::{Menu, choices, named, specimen, stack};
use crate::shared::Shared;

#[derive(Clone, Copy, PartialEq)]
enum Density {
    Minimal,
    Standard,
    Maximal,
}

named!(Density {
    Minimal,
    Standard,
    Maximal
});

const DETAILS: [&str; 8] = [
    "Label", "Value", "Scale", "Meter", "Peak", "History", "Binding", "Custom",
];

impl Density {
    fn shows(self, detail: &str) -> bool {
        match self {
            Self::Minimal => false,
            Self::Standard => matches!(detail, "Label" | "Value" | "Scale" | "History"),
            Self::Maximal => true,
        }
    }
}

pub struct FaderSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    orientation: Orientation,
    density: Density,
    details: [bool; DETAILS.len()],
}

impl Specimen for FaderSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::signal(&[], &shared, cx),
            shared,
            orientation: Orientation::Horizontal,
            density: Density::Maximal,
            details: [true; DETAILS.len()],
        }
    }
}

fn percent() -> Part<totemui::FaderReading, Value> {
    Part::with(|value: Value| value.om(ValueOm::new().unit("%")))
}

impl Render for FaderSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let details = self.details;
        let on = move |name| {
            DETAILS
                .iter()
                .zip(details)
                .any(|(it, on)| *it == name && on)
        };
        let shared = self.shared.read(cx);
        let (gain, output) = (shared.gain, shared.output);
        let keys = match self.orientation {
            Orientation::Horizontal => ["←", "→"],
            Orientation::Vertical => ["↓", "↑"],
        };
        let binding = || Binding::new(totemui::BindingInput::Key, keys);
        let meter =
            || Meter::new(output).om(MeterOm::new().threshold(85.0).peak(90.0).scale(false));
        let om = FaderOm::new()
            .label(on("Label"))
            .value(on("Value").then(percent))
            .scale(on("Scale"))
            .history(on("History").then(|| Sparkline::new(shared.samples.clone())))
            .binding(on("Binding").then(binding))
            .meter(on("Meter").then(meter))
            .peak(on("Peak").then(|| Value::new(90)));
        let fader = Fader::new("gain", "GAIN", gain)
            .orientation(self.orientation)
            .disabled(self.menu.read(cx).disabled())
            .on_change(cx.listener(|specimen, gain: &f64, _, cx| {
                specimen
                    .shared
                    .update(cx, |shared, cx| shared.set_gain(*gain, cx));
            }))
            .om(om);
        let fader = if on("Custom") {
            fader.below(move |reading, _, _| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(Label::new("OUT").tone(Tone::Green))
                    .child(Delta::new(output, reading.value).om(DeltaOm::new().current(true)))
                    .child(Label::new("PP").tone(Tone::Muted))
            })
        } else {
            fader
        };
        let output = Fader::new("output", "OUTPUT", output)
            .on_change(cx.listener(|specimen, output: &f64, _, cx| {
                specimen.shared.update(cx, |shared, cx| {
                    shared.output = *output;
                    cx.notify();
                });
            }))
            .om(FaderOm::new().label(true).value(percent()));

        let rows = DETAILS.iter().zip(details).enumerate();
        let rows = rows.map(|(index, (name, on))| {
            OptionRow::new(*name, name.to_uppercase(), on)
                .width(96.0)
                .on_change(cx.listener(move |specimen, on: &bool, _, cx| {
                    specimen.details[index] = *on;
                    cx.notify();
                }))
        });
        let choose_orientation = cx.listener(|specimen, orientation: &Orientation, _, cx| {
            specimen.orientation = *orientation;
            cx.notify();
        });
        let choose_density = cx.listener(|specimen, density: &Density, _, cx| {
            specimen.density = *density;
            specimen.details = DETAILS.map(|detail| density.shows(detail));
            cx.notify();
        });
        stack()
            .child(
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(div().child(choices(
                        "Orientation",
                        self.orientation,
                        choose_orientation,
                    )))
                    .child(div().child(choices("Density", self.density, choose_density))),
            )
            .child(self.menu.clone())
            .child(div().flex().flex_wrap().children(rows))
            .child(specimen(fader))
            .child(output)
    }
}
