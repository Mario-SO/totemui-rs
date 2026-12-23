use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Binding, Button, ButtonOm, Face, Live, LiveState, Time, Value};

use super::Specimen;
use crate::chrome::{Menu, specimen, stack, status};
use crate::shared::Shared;

pub struct ButtonSpecimen {
    menu: Entity<Menu>,
    fires: u32,
}

impl Specimen for ButtonSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Binding", "Id", "Activity", "Target", "Count", "Last"];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            fires: 0,
        }
    }
}

impl Render for ButtonSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = ButtonOm::new()
            .binding(
                menu.on("Binding")
                    .then(|| Binding::key("K").face(Face::Green)),
            )
            .id(menu.on("Id").then_some("01"))
            .activity(menu.on("Activity").then(|| Live::new(LiveState::Held)))
            .target(menu.on("Target").then(|| "KICK".into()))
            .count(menu.on("Count").then(|| Value::new(self.fires)))
            .last_trigger(menu.on("Last").then(|| Time::elapsed(0)));
        let trigger = Button::new("trigger", "TRIGGER")
            .disabled(menu.disabled())
            .on_click(cx.listener(|specimen, _, _, cx| {
                specimen.fires += 1;
                cx.notify();
            }))
            .om(om);
        stack()
            .child(self.menu.clone())
            .child(specimen(trigger))
            .child(status(format!("FIRES {}", self.fires)))
    }
}
