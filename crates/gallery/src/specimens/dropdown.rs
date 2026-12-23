use gpui::{Context, Entity, IntoElement, ParentElement, Render, SharedString, Window};
use totemui::{Dropdown, DropdownOm, DropdownOption};

use super::Specimen;
use crate::chrome::{Menu, specimen, stack};
use crate::shared::Shared;

pub struct DropdownSpecimen {
    menu: Entity<Menu>,
    rate: SharedString,
}

impl Specimen for DropdownSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::signal(&["Label"], &shared, cx),
            rate: "48 KHZ".into(),
        }
    }
}

const RATES: [&str; 4] = ["44.1 KHZ", "48 KHZ", "88.2 KHZ", "96 KHZ"];

impl Render for DropdownSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let options = RATES.map(|rate| DropdownOption::new(rate, rate));
        let dropdown = Dropdown::new("rate", "RATE", self.rate.clone(), options)
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, rate: &SharedString, _, cx| {
                specimen.rate = rate.clone();
                cx.notify();
            }))
            .om(DropdownOm::new().label(menu.on("Label")));
        stack().child(self.menu.clone()).child(specimen(dropdown))
    }
}
