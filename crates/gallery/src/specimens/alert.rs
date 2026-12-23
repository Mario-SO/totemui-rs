use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window, prelude::FluentBuilder};
use totemui::{Alert, LogLevel};

use super::Specimen;
use crate::chrome::{Menu, choices, named, stack};
use crate::shared::Shared;

named!(LogLevel {
    Info,
    Good,
    Warn,
    Error
});

pub struct AlertSpecimen {
    menu: Entity<Menu>,
    level: LogLevel,
}

impl Specimen for AlertSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Dismiss"], &shared, cx),
            level: LogLevel::Info,
        }
    }
}

impl Render for AlertSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, message) = match self.level {
            LogLevel::Info => ("CAPTURE ARMED", "Waiting for a signal above the squelch."),
            LogLevel::Good => ("LINK UP", "Both channels locked."),
            LogLevel::Warn => ("WEAK SYNC", "Signal is 4 dB above the noise floor."),
            LogLevel::Error => ("CRC MISMATCH", "Packet 12 was dropped."),
        };
        let dismissable = self.menu.read(cx).on("Dismiss");
        let alert = Alert::new("alert", title)
            .level(self.level)
            .message(message)
            .when(dismissable, |alert| {
                let menu = self.menu.clone();
                alert.on_dismiss(move |_, _, cx| menu.update(cx, Menu::turn_off))
            });
        let choose = cx.listener(|specimen, level: &LogLevel, _, cx| {
            specimen.level = *level;
            cx.notify();
        });
        stack()
            .child(choices("Level", self.level, choose))
            .child(self.menu.clone())
            .child(alert)
    }
}
