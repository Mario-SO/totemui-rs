use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Binding, BindingInput, BindingOm, Face};

use super::Specimen;
use crate::chrome::{Menu, choices, named, stack};
use crate::shared::Shared;

named!(BindingInput { Key, Chord, Gamepad, Midi = "MIDI" });

pub struct BindingSpecimen {
    menu: Entity<Menu>,
    input: BindingInput,
    face: Face,
}

impl Specimen for BindingSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Channel", "Action"], &shared, cx),
            input: BindingInput::Key,
            face: Face::Blue,
        }
    }
}

impl Render for BindingSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = match self.face {
            Face::Blue => "J",
            Face::Green => "I",
            Face::Red => "L",
            Face::Pink => "K",
        };
        let keys = match self.input {
            BindingInput::Chord => vec!["SHIFT", key],
            BindingInput::Midi => vec!["CC 07"],
            BindingInput::Key | BindingInput::Gamepad => vec![key],
        };
        let menu = self.menu.read(cx);
        let om = BindingOm::new()
            .channel(menu.on("Channel").then_some("CH 1"))
            .action(menu.on("Action").then_some("CONFIRM"));
        let choose_input = cx.listener(|specimen, input: &BindingInput, _, cx| {
            specimen.input = *input;
            cx.notify();
        });
        let choose_face = cx.listener(|specimen, face: &Face, _, cx| {
            specimen.face = *face;
            cx.notify();
        });
        stack()
            .child(choices("Input", self.input, choose_input))
            .child(choices("Face", self.face, choose_face))
            .child(self.menu.clone())
            .child(Binding::new(self.input, keys).face(self.face).om(om))
    }
}
