use gpui::{Context, Entity, IntoElement, ParentElement, Render, SharedString, Window};
use totemui::{Label, TabItem, Tabs};

use super::Specimen;
use crate::chrome::{Menu, specimen, stack};
use crate::shared::Shared;

pub struct TabsSpecimen {
    menu: Entity<Menu>,
    bank: SharedString,
}

impl Specimen for TabsSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::signal(&[], &shared, cx),
            bank: "levels".into(),
        }
    }
}

impl Render for TabsSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let banks = [
            TabItem::new("levels", "LEVELS"),
            TabItem::new("events", "EVENTS").count(3),
            TabItem::new("notes", "NOTES"),
        ];
        let text = match self.bank.as_ref() {
            "levels" => "PEAK -6 DB",
            "events" => "3 CLIPS SINCE 13:04",
            _ => "TRIM THE LOW END",
        };
        let tabs = Tabs::new("channel", "Channel", self.bank.clone(), banks)
            .disabled(self.menu.read(cx).disabled())
            .on_change(cx.listener(|specimen, bank: &SharedString, _, cx| {
                specimen.bank = bank.clone();
                cx.notify();
            }))
            .child(Label::new(text));
        stack().child(self.menu.clone()).child(specimen(tabs))
    }
}
