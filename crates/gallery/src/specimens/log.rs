use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Log, LogEntry, LogLevel, LogOm};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Detail {
    Full,
    Bare,
}

named!(Detail { Full, Bare });

fn entries() -> [LogEntry; 6] {
    let entry =
        |id: usize, time: u32, source, text| LogEntry::new(id, text).time(time).source(source);
    [
        entry(1, 0, "RX", "LINK UP").level(LogLevel::Good),
        entry(2, 4, "RX", "BURST 433.920"),
        entry(3, 9, "DEC", "WEAK SYNC").level(LogLevel::Warn),
        entry(4, 11, "DEC", "CRC MISMATCH").level(LogLevel::Error),
        entry(5, 14, "RX", "BURST 434.150"),
        entry(6, 15, "DEC", "PACKET OK").level(LogLevel::Good),
    ]
}

pub struct LogSpecimen {
    menu: Entity<Menu>,
    detail: Detail,
}

impl Specimen for LogSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Time", "Level", "Source"];
        Self {
            menu: Menu::readout(&parts, &shared, cx).starts_with(&parts, cx),
            detail: Detail::Full,
        }
    }
}

impl Render for LogSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = match self.detail {
            Detail::Full => LogOm::new()
                .time(menu.on("Time"))
                .level(menu.on("Level"))
                .source(menu.on("Source")),
            Detail::Bare => LogOm::none(),
        };
        let log = Log::new("log", "Decoder log", entries())
            .lines(5)
            .width(260.0)
            .om(om);
        let choose = cx.listener(|specimen, detail: &Detail, _, cx| {
            specimen.detail = *detail;
            cx.notify();
        });
        stack()
            .child(choices("Detail", self.detail, choose))
            .child(self.menu.clone())
            .child(log)
    }
}
