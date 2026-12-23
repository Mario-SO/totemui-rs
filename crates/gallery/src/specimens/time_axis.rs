use std::time::UNIX_EPOCH;

use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{TimeAxis, TimeAxisOm, TimeAxisTicks};

use super::Specimen;
use super::time::STAMP;
use crate::chrome::{Menu, choices, named, stack};
use crate::shared::Shared;

named!(TimeAxisTicks { None, Major });

pub struct TimeAxisSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    ticks: TimeAxisTicks,
}

impl Specimen for TimeAxisSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Clock"], &shared, cx),
            shared,
            ticks: TimeAxisTicks::None,
        }
    }
}

impl Render for TimeAxisSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let clock = self.menu.read(cx).on("Clock");
        let axis = TimeAxis::new(self.shared.read(cx).playhead, 60)
            .ticks(self.ticks)
            .om(TimeAxisOm::new().clock(clock.then_some(UNIX_EPOCH + STAMP)));
        let choose = cx.listener(|specimen, ticks: &TimeAxisTicks, _, cx| {
            specimen.ticks = *ticks;
            cx.notify();
        });
        stack()
            .child(choices("Ticks", self.ticks, choose))
            .child(self.menu.clone())
            .child(axis)
    }
}
