use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{FrequencyTag, FrequencyTagOm, FrequencyTagState};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(FrequencyTagState {
    Selected,
    Idle,
    Live
});

pub struct FrequencyTagSpecimen {
    menu: Entity<Menu>,
    state: FrequencyTagState,
}

impl Specimen for FrequencyTagSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Leader"];
        Self {
            menu: Menu::readout(&parts, &shared, cx).starts_with(&parts, cx),
            state: FrequencyTagState::Selected,
        }
    }
}

impl Render for FrequencyTagSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = FrequencyTagOm::new().leader(menu.on("Leader"));
        let tag = FrequencyTag::new("120.10").state(self.state).om(om);
        let choose = cx.listener(|specimen, state: &FrequencyTagState, _, cx| {
            specimen.state = *state;
            cx.notify();
        });
        stack()
            .child(choices("State", self.state, choose))
            .child(self.menu.clone())
            .child(tag)
    }
}
