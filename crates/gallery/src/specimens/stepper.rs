use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Binding, Delta, Face, Stepper, StepperOm};

use super::Specimen;
use crate::chrome::{Menu, specimen, stack};
use crate::shared::Shared;

pub struct StepperSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
}

impl Specimen for StepperSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Label", "Limits", "Default", "Delta", "Binding"];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            shared,
        }
    }
}

impl Render for StepperSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let step = self.shared.read(cx).step;
        let menu = self.menu.read(cx);
        let om = StepperOm::new()
            .label(menu.on("Label"))
            .limits(menu.on("Limits"))
            .default_value(menu.on("Default"))
            .delta(menu.on("Delta").then(|| Delta::new(8, step)))
            .binding(
                menu.on("Binding")
                    .then(|| Binding::key("K").face(Face::Green)),
            );
        let stepper = Stepper::new("step", "STEP", step)
            .default_value(8)
            .format(|value| format!("{value:02}"))
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, step: &f64, _, cx| {
                specimen.shared.update(cx, |shared, cx| {
                    shared.step = *step;
                    cx.notify();
                });
            }))
            .om(om);
        stack().child(self.menu.clone()).child(specimen(stepper))
    }
}
