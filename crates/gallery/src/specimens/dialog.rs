use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Button, Dialog, DialogTone};

use super::Specimen;
use crate::chrome::{choices, named, stack};
use crate::shared::Shared;

named!(DialogTone { Neutral, Danger });

pub struct DialogSpecimen {
    tone: DialogTone,
    asking: bool,
}

impl Specimen for DialogSpecimen {
    fn new(_: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self {
            tone: DialogTone::Neutral,
            asking: false,
        }
    }
}

impl Render for DialogSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choose = cx.listener(|specimen, tone: &DialogTone, _, cx| {
            specimen.tone = *tone;
            cx.notify();
        });
        let button = |id, action, asking, cx: &mut Context<Self>| {
            Button::new(id, action).on_click(cx.listener(move |specimen, _, _, cx| {
                specimen.asking = asking;
                cx.notify();
            }))
        };
        let open = button("open", "OPEN DIALOG", true, cx);
        let dialog = Dialog::new("dialog", "CLEAR THE LOG", self.asking)
            .tone(self.tone)
            .message("All 6 entries will be removed.")
            .on_change(cx.listener(|specimen, asking: &bool, _, cx| {
                specimen.asking = *asking;
                cx.notify();
            }))
            .action(button("keep", "KEEP", false, cx))
            .action(button("clear", "CLEAR", false, cx));
        stack()
            .child(choices("Tone", self.tone, choose))
            .child(open)
            .child(dialog)
    }
}
