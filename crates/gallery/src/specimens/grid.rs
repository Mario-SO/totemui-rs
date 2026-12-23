use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{AxisRange, Grid, GridDisplay, GridDistance, GridOm, GridSystem};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(GridSystem { Cartesian, Polar });
named!(GridDisplay {
    Grid,
    Coordinates,
    Both
});

pub struct GridSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    system: GridSystem,
    display: GridDisplay,
}

impl Specimen for GridSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = [
            "Axes",
            "Center",
            "Divisions",
            "Point",
            "Previous",
            "Distance",
            "Trail",
            "System",
        ];
        Self {
            menu: Menu::readout(&parts, &shared, cx)
                .starts_with(&["Axes", "Center", "Divisions"], cx),
            shared,
            system: GridSystem::Cartesian,
            display: GridDisplay::Grid,
        }
    }
}

impl Render for GridSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const RANGE: AxisRange = AxisRange::new(-64.0, 64.0);
        let menu = self.menu.read(cx);
        let om = GridOm::new()
            .axes(menu.on("Axes"))
            .center(menu.on("Center"))
            .divisions(menu.on("Divisions"))
            .point(menu.on("Point"))
            .previous(menu.on("Previous"))
            .distance(menu.on("Distance").then_some(GridDistance::Radius))
            .trail(menu.on("Trail"))
            .system(menu.on("System"));
        let (point, previous) = self.shared.read(cx).position();
        let grid = Grid::new()
            .system(self.system)
            .display(self.display)
            .point(point)
            .previous(previous)
            .x_range(RANGE)
            .y_range(RANGE)
            .om(om);
        let choose_system = cx.listener(|specimen, system: &GridSystem, _, cx| {
            specimen.system = *system;
            cx.notify();
        });
        let choose_display = cx.listener(|specimen, display: &GridDisplay, _, cx| {
            specimen.display = *display;
            cx.notify();
        });
        stack()
            .child(choices("System", self.system, choose_system))
            .child(choices("Display", self.display, choose_display))
            .child(self.menu.clone())
            .child(grid)
    }
}
