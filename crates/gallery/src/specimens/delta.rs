use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Delta, DeltaLayout, DeltaOm};

use super::Specimen;
use crate::chrome::{Menu, choices, named, stack};
use crate::shared::Shared;

named!(DeltaLayout { Inline, Stacked });

pub struct DeltaSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    layout: DeltaLayout,
}

impl Specimen for DeltaSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Current"], &shared, cx),
            shared,
            layout: DeltaLayout::Inline,
        }
    }
}

impl Render for DeltaSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shared = self.shared.read(cx);
        let delta = Delta::new(shared.baseline, shared.gain)
            .layout(self.layout)
            .om(DeltaOm::new().current(self.menu.read(cx).on("Current")));
        let choose = cx.listener(|specimen, layout: &DeltaLayout, _, cx| {
            specimen.layout = *layout;
            cx.notify();
        });
        stack()
            .child(choices("Layout", self.layout, choose))
            .child(self.menu.clone())
            .child(delta)
    }
}
