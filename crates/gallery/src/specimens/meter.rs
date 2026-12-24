use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Meter, MeterFill, MeterOm, Orientation, Value, ValueOm, prelude::*};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(MeterFill {
    Continuous,
    Segmented
});

pub struct MeterSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    orientation: Orientation,
    fill: MeterFill,
}

impl Specimen for MeterSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Scale", "Threshold", "Peak"];
        Self {
            menu: Menu::readout(&parts, &shared, cx).starts_with(&parts, cx),
            shared,
            orientation: Orientation::Horizontal,
            fill: MeterFill::Continuous,
        }
    }
}

impl Render for MeterSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let gain = self.shared.read(cx).gain;
        let menu = self.menu.read(cx);
        let om = MeterOm::new()
            .scale(menu.on("Scale"))
            .threshold(menu.on("Threshold").then_some(85.0))
            .peak(menu.on("Peak").then_some(90.0));
        let meter = Meter::new(gain)
            .id("level")
            .aria_label("Gain level")
            .orientation(self.orientation)
            .fill(self.fill)
            .om(om);
        let choose_orientation = cx.listener(|specimen, orientation: &Orientation, _, cx| {
            specimen.orientation = *orientation;
            cx.notify();
        });
        let choose_fill = cx.listener(|specimen, fill: &MeterFill, _, cx| {
            specimen.fill = *fill;
            cx.notify();
        });
        stack()
            .child(choices("Orientation", self.orientation, choose_orientation))
            .child(choices("Fill", self.fill, choose_fill))
            .child(self.menu.clone())
            .child(meter)
            .child(Value::new(gain).om(ValueOm::new().unit("%")))
    }
}
