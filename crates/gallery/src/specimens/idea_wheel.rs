use gpui::{Context, Entity, IntoElement, ParentElement, Render, SharedString, Window};
use totemui::{WheelSelector, WheelSelectorOm};

use super::Specimen;
use crate::chrome::{Menu, Named, StartsWith, choices, named, stack};
use crate::shared::{Shared, directions};

#[derive(Clone, Copy)]
enum Direction {
    Fork,
    Expand,
    Reframe,
    Branch,
    Hold,
    Cut,
    Cite,
    Synth,
}

named!(Direction {
    Fork,
    Expand,
    Reframe,
    Branch,
    Hold,
    Cut,
    Cite,
    Synth
});

pub struct IdeaWheelSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
}

impl Specimen for IdeaWheelSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Needle", "Caption"];
        Self {
            menu: Menu::readout(&parts, &shared, cx).starts_with(&parts, cx),
            shared,
        }
    }
}

impl IdeaWheelSpecimen {
    fn point_at(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.shared.update(cx, |shared, cx| shared.point_at(id, cx));
    }
}

impl Render for IdeaWheelSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.shared.read(cx).direction.clone();
        let menu = self.menu.read(cx);
        let om = WheelSelectorOm::new()
            .slots(false)
            .needle(menu.on("Needle"))
            .caption(menu.on("Caption"));
        let direction = Direction::ALL
            .iter()
            .find(|direction| direction.name().eq_ignore_ascii_case(&current));
        let wheel = WheelSelector::new("wheel", "Idea direction", current, directions())
            .on_change(cx.listener(|specimen, id: &SharedString, _, cx| {
                specimen.point_at(id.clone(), cx);
            }))
            .om(om);
        let choose = cx.listener(|specimen, direction: &Direction, _, cx| {
            specimen.point_at(direction.name().to_lowercase().into(), cx);
        });
        stack()
            .child(choices(
                "Selection",
                *direction.unwrap_or(&Direction::Expand),
                choose,
            ))
            .child(self.menu.clone())
            .child(wheel)
    }
}
