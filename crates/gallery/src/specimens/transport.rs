use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Binding, Face, Playback, Transport, TransportCommand, TransportOm, Value};

use super::Specimen;
use crate::chrome::{Menu, choices, named, specimen, stack};
use crate::shared::Shared;

named!(Playback {
    Paused,
    Playing,
    Stopped
});

pub struct TransportSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
}

impl Specimen for TransportSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Status", "Clock", "Speed", "Progress", "Binding"];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            shared,
        }
    }
}

fn run(shared: &mut Shared, command: TransportCommand) {
    match command {
        TransportCommand::Forward => shared.playhead = (shared.playhead + 1.0).min(60.0),
        TransportCommand::Back => shared.playhead = (shared.playhead - 1.0).max(0.0),
        TransportCommand::Play => shared.playback = Playback::Playing,
        TransportCommand::Pause => shared.playback = Playback::Paused,
        TransportCommand::Stop => {
            shared.playback = Playback::Stopped;
            shared.playhead = 0.0;
        }
    }
}

impl Render for TransportSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (playback, playhead) = {
            let shared = self.shared.read(cx);
            (shared.playback, shared.playhead)
        };
        let choice = cx.listener(|specimen, playback: &Playback, _, cx| {
            specimen.shared.update(cx, |shared, cx| {
                shared.playback = *playback;
                cx.notify();
            });
        });
        let menu = self.menu.read(cx);
        let om = TransportOm::new()
            .status(menu.on("Status"))
            .clock(menu.on("Clock"))
            .speed(menu.on("Speed").then(|| Value::new(1)))
            .progress(menu.on("Progress"))
            .binding(
                menu.on("Binding")
                    .then(|| Binding::key("SPACE").face(Face::Green)),
            );
        let transport = Transport::new("transport", "Playback", playback, playhead, 60)
            .disabled(menu.disabled())
            .on_command(cx.listener(|specimen, command: &TransportCommand, _, cx| {
                specimen.shared.update(cx, |shared, cx| {
                    run(shared, *command);
                    cx.notify();
                });
            }))
            .om(om);
        stack()
            .child(choices("Playback", playback, choice))
            .child(self.menu.clone())
            .child(specimen(transport))
    }
}
