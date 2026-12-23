use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Blip, BlipKind};

use super::Specimen;
use crate::chrome::{choices, named, stack};
use crate::shared::Shared;

named!(BlipKind {
    Tick,
    Chevron,
    Cross,
    Plus,
    Dot,
    Diamond
});

pub struct BlipSpecimen {
    kind: BlipKind,
}

impl Specimen for BlipSpecimen {
    fn new(_: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self {
            kind: BlipKind::Tick,
        }
    }
}

impl Render for BlipSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choose = cx.listener(|specimen, kind: &BlipKind, _, cx| {
            specimen.kind = *kind;
            cx.notify();
        });
        stack()
            .child(choices("Kind", self.kind, choose))
            .child(Blip::new(self.kind))
    }
}
