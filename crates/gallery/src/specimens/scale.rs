use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Orientation, Scale, ScaleOm};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, stack};
use crate::shared::Shared;

pub struct ScaleSpecimen {
    menu: Entity<Menu>,
    orientation: Orientation,
}

impl Specimen for ScaleSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Labels", "Limits", "Divisions"], &shared, cx)
                .starts_with(&["Labels", "Limits"], cx),
            orientation: Orientation::Horizontal,
        }
    }
}

impl Render for ScaleSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = ScaleOm::new()
            .labels(menu.on("Labels"))
            .limits(menu.on("Limits"))
            .divisions(menu.on("Divisions"));
        let choose = cx.listener(|specimen, orientation: &Orientation, _, cx| {
            specimen.orientation = *orientation;
            cx.notify();
        });
        stack()
            .child(choices("Layout", self.orientation, choose))
            .child(self.menu.clone())
            .child(Scale::new(0, 100).orientation(self.orientation).om(om))
    }
}
