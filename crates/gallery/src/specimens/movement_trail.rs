use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{MovementTrail, MovementTrailOm, MovementTrailPath};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(MovementTrailPath { Fading, Solid });

pub struct MovementTrailSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    path: MovementTrailPath,
}

impl Specimen for MovementTrailSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Grid", "Points", "Previous"], &shared, cx)
                .starts_with(&["Points", "Previous"], cx),
            shared,
            path: MovementTrailPath::Fading,
        }
    }
}

impl Render for MovementTrailSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = MovementTrailOm::new()
            .grid(menu.on("Grid"))
            .points(menu.on("Points"))
            .previous(menu.on("Previous"));
        let points = self.shared.read(cx).points.clone();
        let choose = cx.listener(|specimen, path: &MovementTrailPath, _, cx| {
            specimen.path = *path;
            cx.notify();
        });
        stack()
            .child(choices("Path", self.path, choose))
            .child(self.menu.clone())
            .child(MovementTrail::new(points).path(self.path).om(om))
    }
}
