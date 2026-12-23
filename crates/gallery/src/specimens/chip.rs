use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Chip, Treatment};

use super::Specimen;
use crate::chrome::{choices, stack};
use crate::shared::Shared;

pub struct ChipSpecimen {
    treatment: Treatment,
}

impl Specimen for ChipSpecimen {
    fn new(_: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self {
            treatment: Treatment::Inverse,
        }
    }
}

impl Render for ChipSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choose = cx.listener(|specimen, treatment: &Treatment, _, cx| {
            specimen.treatment = *treatment;
            cx.notify();
        });
        stack()
            .child(choices("Style", self.treatment, choose))
            .child(Chip::new("GAIN", "0.72").treatment(self.treatment))
    }
}
