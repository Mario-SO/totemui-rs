use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Binding, Face, TriggerPad, TriggerPadOm};

use super::Specimen;
use crate::chrome::{Menu, specimen, stack, status};
use crate::shared::Shared;

pub struct TriggerPadSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
}

impl Specimen for TriggerPadSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Binding", "Pressure", "Hold", "Repeat"];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            shared,
        }
    }
}

impl Render for TriggerPadSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = TriggerPadOm::new()
            .binding(
                menu.on("Binding")
                    .then(|| Binding::key("K").face(Face::Green)),
            )
            .pressure(menu.on("Pressure").then_some(0.7))
            .hold(menu.on("Hold").then_some(0.4))
            .repeat(menu.on("Repeat").then_some(4.0));
        let pad = TriggerPad::new("hit", "HIT")
            .shortcut("K")
            .disabled(menu.disabled())
            .on_hit(cx.listener(|specimen, _, _, cx| {
                specimen.shared.update(cx, |shared, cx| {
                    shared.hits += 1;
                    shared.used = (shared.used + 1).min(1000);
                    cx.notify();
                });
            }))
            .om(om);
        let hits = self.shared.read(cx).hits;
        stack()
            .child(self.menu.clone())
            .child(specimen(pad))
            .child(status(format!("HITS {hits}")))
    }
}
