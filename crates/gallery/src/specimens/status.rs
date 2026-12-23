use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Status, StatusFooter, StatusItem, StatusOm, Treatment};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, stack};
use crate::shared::Shared;

pub struct StatusSpecimen {
    menu: Entity<Menu>,
    values: Treatment,
}

impl Specimen for StatusSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Footer"];
        Self {
            menu: Menu::readout(&parts, &shared, cx).starts_with(&parts, cx),
            values: Treatment::Inverse,
        }
    }
}

impl Render for StatusSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let footer = self.menu.read(cx).on("Footer");
        let om = StatusOm::new().footer(footer.then(|| StatusFooter::new(122, 49)));
        let items = [("GAIN", "0.72"), ("BIAS", "-0.1"), ("GATE", "ON")];
        let status = Status::new(items.map(|(label, value)| StatusItem::new(label, value)))
            .treatment(self.values)
            .om(om);
        let choose = cx.listener(|specimen, values: &Treatment, _, cx| {
            specimen.values = *values;
            cx.notify();
        });
        stack()
            .child(choices("Values", self.values, choose))
            .child(self.menu.clone())
            .child(status)
    }
}
