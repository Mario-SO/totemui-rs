use std::time::{Duration, UNIX_EPOCH};

use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Time, TimeOm};

use super::Specimen;
use crate::chrome::{Menu, choices, named, stack};
use crate::shared::Shared;

#[derive(Clone, Copy)]
enum Format {
    Clock,
    Relative,
    Elapsed,
    Remaining,
}

named!(Format {
    Clock,
    Relative,
    Elapsed,
    Remaining
});

/// 2026-12-19, 13:04:32 UTC.
pub(super) const STAMP: Duration = Duration::from_secs(1_797_685_472);

pub struct TimeSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    format: Format,
}

impl Specimen for TimeSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Label", "Fraction"], &shared, cx),
            shared,
            format: Format::Clock,
        }
    }
}

impl Render for TimeSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let seconds = self.shared.read(cx).playhead;
        let time = match self.format {
            Format::Clock => Time::clock(UNIX_EPOCH + STAMP),
            Format::Relative => Time::relative(seconds),
            Format::Elapsed => Time::elapsed(seconds),
            Format::Remaining => Time::remaining(seconds),
        };
        let menu = self.menu.read(cx);
        let om = TimeOm::new()
            .label(menu.on("Label"))
            .fraction(menu.on("Fraction"));
        let choose = cx.listener(|specimen, format: &Format, _, cx| {
            specimen.format = *format;
            cx.notify();
        });
        stack()
            .child(choices("Format", self.format, choose))
            .child(self.menu.clone())
            .child(time.om(om))
    }
}
