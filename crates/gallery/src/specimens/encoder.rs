use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Binding, Delta, Encoder, EncoderOm, Face, Value};

use super::Specimen;
use crate::chrome::{Menu, specimen, stack};
use crate::shared::Shared;

pub struct EncoderSpecimen {
    menu: Entity<Menu>,
    mix: f64,
}

impl Specimen for EncoderSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = [
            "Label",
            "Value",
            "Secondary",
            "Limits",
            "Step",
            "Delta",
            "Binding",
        ];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            mix: 0.72,
        }
    }
}

impl Render for EncoderSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = EncoderOm::new()
            .label(menu.on("Label"))
            .value(menu.on("Value"))
            .secondary_value(menu.on("Secondary").then(|| Value::new(0)))
            .limits(menu.on("Limits"))
            .step(menu.on("Step"))
            .delta(menu.on("Delta").then(|| Delta::new(0, self.mix)))
            .binding(
                menu.on("Binding")
                    .then(|| Binding::key("K").face(Face::Green)),
            );
        let mix = Encoder::new("mix", "MIX", self.mix)
            .range(0, 1)
            .step(0.01)
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, mix: &f64, _, cx| {
                specimen.mix = *mix;
                cx.notify();
            }))
            .om(om);
        stack().child(self.menu.clone()).child(specimen(mix))
    }
}
