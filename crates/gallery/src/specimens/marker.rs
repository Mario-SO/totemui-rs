use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Marker, MarkerShape};

use super::Specimen;
use crate::chrome::{choices, named, stack};
use crate::shared::Shared;

named!(MarkerShape {
    Square,
    Tick,
    Dot,
    Diamond,
    Cross,
    Chevron,
    Plus,
    Rise,
    Outline,
    Bar,
    Peak,
    Cap
});

pub struct MarkerSpecimen {
    shape: MarkerShape,
}

impl Specimen for MarkerSpecimen {
    fn new(_: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self {
            shape: MarkerShape::Diamond,
        }
    }
}

impl Render for MarkerSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choose = cx.listener(|specimen, shape: &MarkerShape, _, cx| {
            specimen.shape = *shape;
            cx.notify();
        });
        stack()
            .child(choices("Shape", self.shape, choose))
            .child(Marker::new(self.shape))
    }
}
