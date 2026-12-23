use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};
use totemui::{
    Binding, Label, MovementTrail, MovementTrailPath, OptionRow, OptionRowOm, Point, Supplied,
    XYPad, XYPadOm,
};

use super::Specimen;
use crate::chrome::{Menu, setting, specimen, stack};
use crate::shared::Shared;

pub struct XYPadSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    grid: bool,
    solid: bool,
    trail: bool,
}

impl Specimen for XYPadSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Axis", "Grid", "Coordinates", "Trail", "Binding"];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            shared,
            grid: false,
            solid: false,
            trail: false,
        }
    }
}

impl Render for XYPadSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shared = self.shared.read(cx);
        let menu = self.menu.read(cx);
        let path = if self.solid {
            MovementTrailPath::Solid
        } else {
            MovementTrailPath::Fading
        };
        let trail = || MovementTrail::new(shared.points.clone()).path(path);
        let om = XYPadOm::new()
            .axis_labels(menu.on("Axis") || self.grid)
            .grid(menu.on("Grid") || self.grid)
            .coordinates(menu.on("Coordinates"))
            .trail((menu.on("Trail") || self.trail).then(trail))
            .binding(menu.on("Binding").then(|| Binding::midi("CC 07")));
        let (point, _) = shared.position();
        let pad = XYPad::new("position", "Position", point)
            .x_label("X PAN")
            .y_label("Y TILT")
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, point: &Point, _, cx| {
                specimen
                    .shared
                    .update(cx, |shared, cx| shared.move_to(*point, cx));
            }))
            .om(om);
        let word = Supplied::custom(|_, _, _| Label::new("TRAIL").tracking(1.0));
        let row = OptionRow::new("trail", "MOVEMENT TRAIL", self.trail)
            .on_change(cx.listener(|specimen, trail: &bool, _, cx| {
                specimen.trail = *trail;
                cx.notify();
            }))
            .om(OptionRowOm::new().preview(word));
        let show_grid = cx.listener(|specimen, grid: &bool, _, cx| {
            specimen.grid = *grid;
            cx.notify();
        });
        let make_solid = cx.listener(|specimen, solid: &bool, _, cx| {
            specimen.solid = *solid;
            cx.notify();
        });
        stack()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(setting("grid", "GRID", self.grid, show_grid))
                    .child(setting("solid", "SOLID", self.solid, make_solid)),
            )
            .child(self.menu.clone())
            .child(specimen(pad))
            .child(row)
    }
}
