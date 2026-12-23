use gpui::{Context, Entity, IntoElement, ParentElement, Render, SharedString, Window};
use totemui::{Command, CommandMenu, Face};

use super::Specimen;
use crate::chrome::{Menu, specimen, stack, status};
use crate::shared::Shared;

pub struct CommandMenuSpecimen {
    menu: Entity<Menu>,
    ran: SharedString,
}

impl Specimen for CommandMenuSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::signal(&[], &shared, cx),
            ran: "NONE".into(),
        }
    }
}

fn commands() -> [Command; 4] {
    [
        Command::new("play", "PLAY")
            .group("TRANSPORT")
            .keys(["SPACE"])
            .face(Face::Green),
        Command::new("loop", "TOGGLE LOOP")
            .group("TRANSPORT")
            .keys(["L"]),
        Command::new("mute", "MUTE TRACK")
            .group("TRACK")
            .keys(["M"])
            .face(Face::Red),
        Command::new("copy", "DUPLICATE TRACK")
            .group("TRACK")
            .keywords("copy")
            .keys(["⌘", "D"]),
    ]
}

impl Render for CommandMenuSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = CommandMenu::new("commands", "Commands", commands())
            .disabled(self.menu.read(cx).disabled())
            .on_select(cx.listener(|specimen, id: &SharedString, _, cx| {
                specimen.ran = id.to_uppercase().into();
                cx.notify();
            }));
        stack()
            .child(self.menu.clone())
            .child(specimen(menu))
            .child(status(format!("RAN {}", self.ran)))
    }
}
