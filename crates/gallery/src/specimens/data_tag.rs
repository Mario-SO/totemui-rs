use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{DataTag, DataTagOm, DataTagState};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(DataTagState {
    Selected,
    Idle,
    Pinned
});

pub struct DataTagSpecimen {
    menu: Entity<Menu>,
    state: DataTagState,
}

impl Specimen for DataTagSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Value", "Leader"];
        Self {
            menu: Menu::readout(&parts, &shared, cx).starts_with(&parts, cx),
            state: DataTagState::Selected,
        }
    }
}

impl Render for DataTagSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = DataTagOm::new()
            .value(menu.on("Value"))
            .leader(menu.on("Leader"));
        let tag = DataTag::new("IDEA 05").value(85).state(self.state).om(om);
        let choose = cx.listener(|specimen, state: &DataTagState, _, cx| {
            specimen.state = *state;
            cx.notify();
        });
        stack()
            .child(choices("State", self.state, choose))
            .child(self.menu.clone())
            .child(tag)
    }
}
