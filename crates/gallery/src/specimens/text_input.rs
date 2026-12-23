use gpui::{Context, Entity, IntoElement, ParentElement, Render, SharedString, Window};
use totemui::{Binding, Counter, Meter, TextInput, TextInputOm, Time};

use super::Specimen;
use crate::chrome::{Menu, specimen, stack};
use crate::shared::Shared;

pub struct TextInputSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
}

impl Specimen for TextInputSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = [
            "Label", "Shortcut", "Count", "Mode", "Budget", "Target", "Last",
        ];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            shared,
        }
    }
}

impl Render for TextInputSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let instruction = self.shared.read(cx).instruction.clone();
        // As JavaScript counts them.
        let length = instruction.encode_utf16().count() as u32;
        let menu = self.menu.read(cx);
        let om = TextInputOm::new()
            .label(menu.on("Label"))
            .shortcut(menu.on("Shortcut").then(|| Binding::key("ENTER")))
            .token_count(menu.on("Count").then(|| Counter::new(length, 100)))
            .mode(menu.on("Mode").then_some("DRAFT"))
            .budget(menu.on("Budget").then(|| Meter::new(length)))
            .target(menu.on("Target").then_some("TOTEMUI"))
            .last_submission(menu.on("Last").then(|| Time::elapsed(0)));
        let message = TextInput::new("message", "Message", instruction)
            .placeholder("Enter a message")
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, instruction: &SharedString, _, cx| {
                specimen.shared.update(cx, |shared, cx| {
                    shared.instruction = instruction.clone();
                    cx.notify();
                });
            }))
            .om(om);
        stack().child(self.menu.clone()).child(specimen(message))
    }
}
