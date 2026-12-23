use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Envelope, EnvelopeOm, EnvelopeShape};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, specimen, stack};
use crate::shared::Shared;

pub struct EnvelopeSpecimen {
    menu: Entity<Menu>,
    shape: EnvelopeShape,
}

impl Specimen for EnvelopeSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::signal(&["Values", "Fill"], &shared, cx).starts_with(&["Fill"], cx),
            shape: EnvelopeShape {
                attack: 0.08,
                decay: 0.35,
                sustain: 0.6,
                release: 0.7,
            },
        }
    }
}

impl Render for EnvelopeSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = EnvelopeOm::new()
            .values(menu.on("Values"))
            .fill(menu.on("Fill"));
        let amp = Envelope::new("amp", "Amp", self.shape)
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, shape: &EnvelopeShape, _, cx| {
                specimen.shape = *shape;
                cx.notify();
            }))
            .om(om);
        stack().child(self.menu.clone()).child(specimen(amp))
    }
}
