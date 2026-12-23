use gpui::{Context, Entity, IntoElement, ParentElement, Render, SharedString, Window};
use totemui::{Binding, Selector, SelectorOm, SelectorOption, Sparkline, Value};

use super::Specimen;
use crate::chrome::{Menu, choices, named, specimen, stack};
use crate::shared::Shared;

#[derive(Clone, Copy)]
enum Choice {
    A,
    B,
    C,
}

named!(Choice { A, B, C });

pub struct SelectorSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    choice: Choice,
}

impl Specimen for SelectorSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = [
            "Label",
            "Bindings",
            "Mode",
            "Description",
            "Preview",
            "Previous",
            "Trend",
        ];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            shared,
            choice: Choice::A,
        }
    }
}

impl Render for SelectorSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::chrome::Named;

        let menu = self.menu.read(cx);
        let trend = || Sparkline::new(self.shared.read(cx).samples.clone());
        let om = SelectorOm::new()
            .label(menu.on("Label"))
            .bindings(menu.on("Bindings").then(|| vec![Binding::key("J")]))
            .mode(menu.on("Mode").then_some("PAD"))
            .description(menu.on("Description"))
            .preview(menu.on("Preview").then(|| Value::new(self.choice.name())))
            .previous(menu.on("Previous").then_some("A"))
            .trend(menu.on("Trend").then(trend));
        let sources = [("A", "PAD"), ("B", "MIC"), ("C", "AUX")]
            .map(|(id, label)| SelectorOption::new(id, label).code(id));
        let source = Selector::new("source", "SOURCE", self.choice.name(), sources)
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, id: &SharedString, _, cx| {
                specimen.choice = match id.as_ref() {
                    "A" => Choice::A,
                    "B" => Choice::B,
                    _ => Choice::C,
                };
                cx.notify();
            }))
            .om(om);
        let choose = cx.listener(|specimen, choice: &Choice, _, cx| {
            specimen.choice = *choice;
            cx.notify();
        });
        stack()
            .child(choices("Choice", self.choice, choose))
            .child(self.menu.clone())
            .child(specimen(source))
    }
}
