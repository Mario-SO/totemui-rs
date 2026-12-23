use gpui::{Context, Entity, IntoElement, ParentElement, Render, SharedString, Window};
use totemui::{WheelSelector, WheelSelectorOm};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, specimen, stack};
use crate::shared::{Shared, directions};

pub struct WheelSelectorSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
}

impl Specimen for WheelSelectorSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::signal(&["Slots", "Needle", "Caption"], &shared, cx)
                .starts_with(&["Slots", "Needle"], cx),
            shared,
        }
    }
}

impl Render for WheelSelectorSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = WheelSelectorOm::new()
            .slots(menu.on("Slots"))
            .needle(menu.on("Needle"))
            .caption(menu.on("Caption"));
        let current = self.shared.read(cx).direction.clone();
        let wheel = WheelSelector::new("direction", "Direction", current, directions())
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, id: &SharedString, _, cx| {
                specimen
                    .shared
                    .update(cx, |shared, cx| shared.point_at(id.clone(), cx));
            }))
            .om(om);
        stack().child(self.menu.clone()).child(specimen(wheel))
    }
}
