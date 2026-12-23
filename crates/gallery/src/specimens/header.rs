use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Header, HeaderOm, HeaderReadouts, HeaderTreatment};

use super::{Specimen, face_keys::keys};
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(HeaderTreatment { Inverse, Plain });

pub struct HeaderSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    treatment: HeaderTreatment,
}

impl Specimen for HeaderSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Keys", "Status", "Readouts"];
        Self {
            menu: Menu::readout(&parts, &shared, cx).starts_with(&parts, cx),
            shared,
            treatment: HeaderTreatment::Inverse,
        }
    }
}

impl Render for HeaderSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fps = self.shared.read(cx).clock.fps(cx);
        let menu = self.menu.read(cx);
        let om = HeaderOm::new()
            .keys(menu.on("Keys").then(keys))
            .status(menu.on("Status").then(|| "READY".into()))
            .readouts(
                menu.on("Readouts")
                    .then(|| HeaderReadouts::new(15, fps.hz())),
            );
        let header = Header::new("TOTEMUI").treatment(self.treatment).om(om);
        let choose = cx.listener(|specimen, treatment: &HeaderTreatment, _, cx| {
            specimen.treatment = *treatment;
            cx.notify();
        });
        stack()
            .child(choices("Style", self.treatment, choose))
            .child(self.menu.clone())
            .child(header)
    }
}
