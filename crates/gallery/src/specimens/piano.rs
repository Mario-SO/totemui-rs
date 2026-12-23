use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window, px};
use totemui::{Piano, PianoNames, PianoNote, PianoOm};

use super::Specimen;
use crate::chrome::{Menu, specimen, stack, status};
use crate::shared::Shared;

pub struct PianoSpecimen {
    menu: Entity<Menu>,
    note: String,
}

impl Specimen for PianoSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::signal(&["Names"], &shared, cx),
            note: "--".into(),
        }
    }
}

impl Render for PianoSpecimen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let names = if menu.on("Names") {
            PianoNames::Naturals
        } else {
            PianoNames::Octaves
        };
        let narrow = window.viewport_size().width < px(480.0);
        let keys = Piano::new("keys", "Keys")
            .cell(if narrow { 16.0 } else { 20.0 })
            .disabled(menu.disabled())
            .on_note_on(cx.listener(|specimen, hit: &PianoNote, _, cx| {
                specimen.note = format!("{} / {}", hit.note, hit.velocity);
                cx.notify();
            }))
            .om(PianoOm::new().names(names));
        stack()
            .child(self.menu.clone())
            .child(specimen(keys))
            .child(status(format!("NOTE {}", self.note)))
    }
}
