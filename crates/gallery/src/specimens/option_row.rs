use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window, prelude::FluentBuilder};
use totemui::{Binding, Face, Label, OptionRow, OptionRowOm, Sparkline, Tone, Value, prelude::*};

use super::Specimen;
use crate::chrome::{Menu, choices, named, setting, specimen, stack, status};
use crate::shared::Shared;

#[derive(Clone, Copy)]
enum Selection {
    Selected,
    Unselected,
}

named!(Selection {
    Selected,
    Unselected
});

pub struct OptionRowSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    selected: bool,
    no_confidence: bool,
}

impl Specimen for OptionRowSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Binding", "Metadata", "Confidence", "Preview"];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            shared,
            selected: true,
            no_confidence: false,
        }
    }
}

impl Render for OptionRowSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let confident = menu.on("Confidence");
        let confidence = if self.no_confidence { 0 } else { 82 };
        let preview = || Sparkline::new(self.shared.read(cx).samples.clone());
        let mut om = OptionRowOm::new()
            .binding(
                menu.on("Binding")
                    .then(|| Binding::key("K").face(Face::Green)),
            )
            .confidence(confident.then(|| Value::new(confidence)))
            .preview(menu.on("Preview").then(preview));
        if menu.on("Metadata") {
            om = om.metadata(("LANE", "08"));
        }
        let row = OptionRow::new("kick", "KICK 03", self.selected)
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, selected: &bool, _, cx| {
                specimen.selected = *selected;
                cx.notify();
            }))
            .trailing(|_, _, _| Label::new("ROW").tone(Tone::Muted))
            .om(om);
        let (selection, word) = if self.selected {
            (Selection::Selected, "SELECTED")
        } else {
            (Selection::Unselected, "UNSELECTED")
        };
        let choose = cx.listener(|specimen, selection: &Selection, _, cx| {
            specimen.selected = matches!(selection, Selection::Selected);
            cx.notify();
        });
        stack()
            .child(choices("Selection", selection, choose))
            .child(self.menu.clone())
            .when(confident, |stack| {
                let change = cx.listener(|specimen, zero: &bool, _, cx| {
                    specimen.no_confidence = *zero;
                    cx.notify();
                });
                stack.child(setting("zero", "CONFIDENCE 0", self.no_confidence, change))
            })
            .child(specimen(row))
            .child(status(word))
    }
}
