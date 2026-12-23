use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Treatment, Value, ValueOm};

use super::Specimen;
use crate::chrome::{Menu, choices, stack};
use crate::shared::Shared;

pub struct ValueSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    treatment: Treatment,
}

impl Specimen for ValueSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Prefix", "Unit"], &shared, cx),
            shared,
            treatment: Treatment::Inverse,
        }
    }
}

impl Render for ValueSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = ValueOm::new()
            .prefix(menu.on("Prefix").then_some("GAIN"))
            .unit(menu.on("Unit").then_some("%"));
        let value = Value::new(self.shared.read(cx).gain)
            .treatment(self.treatment)
            .om(om);
        let choose = cx.listener(|specimen, treatment: &Treatment, _, cx| {
            specimen.treatment = *treatment;
            cx.notify();
        });
        stack()
            .child(choices("Style", self.treatment, choose))
            .child(self.menu.clone())
            .child(value)
    }
}
