use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Label, LabelOm, Tone};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, stack};
use crate::shared::Shared;

pub struct LabelSpecimen {
    menu: Entity<Menu>,
    tone: Tone,
}

impl Specimen for LabelSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Rule", "Id"], &shared, cx).starts_with(&["Id"], cx),
            tone: Tone::Paper,
        }
    }
}

impl Render for LabelSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let mut om = LabelOm::new().rule(menu.on("Rule"));
        if menu.on("Id") {
            om = om.id("01");
        }
        let choose = cx.listener(|specimen, tone: &Tone, _, cx| {
            specimen.tone = *tone;
            cx.notify();
        });
        stack()
            .child(choices("Tone", self.tone, choose))
            .child(self.menu.clone())
            .child(Label::new("GAIN").tone(self.tone).om(om))
    }
}
