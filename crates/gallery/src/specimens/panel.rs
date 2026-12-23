use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Panel, PanelOm, PanelTitleStyle, Treatment, Value};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, setting, stack};
use crate::shared::Shared;

named!(PanelTitleStyle { Tab, Caption, Bar });

pub struct PanelSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    title_style: PanelTitleStyle,
    content: bool,
}

impl Specimen for PanelSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Content"];
        Self {
            menu: Menu::readout(&parts, &shared, cx).starts_with(&parts, cx),
            shared,
            title_style: PanelTitleStyle::Tab,
            content: true,
        }
    }
}

impl Render for PanelSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let point = self
            .shared
            .read(cx)
            .points
            .last()
            .copied()
            .unwrap_or_default();
        let content = self.content && self.menu.read(cx).on("Content");
        let panel = Panel::new("PAN")
            .title_style(self.title_style)
            .om(PanelOm::new().content(content))
            .child(Value::new(point.x).treatment(Treatment::Plain));
        let choose = cx.listener(|specimen, title_style: &PanelTitleStyle, _, cx| {
            specimen.title_style = *title_style;
            cx.notify();
        });
        let show = cx.listener(|specimen, content: &bool, _, cx| {
            specimen.content = *content;
            cx.notify();
        });
        stack()
            .child(choices("TitleStyle", self.title_style, choose))
            .child(setting("content", "CONTENT", self.content, show))
            .child(self.menu.clone())
            .child(panel)
    }
}
