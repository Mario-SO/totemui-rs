use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{LampState, StateLamp, StateLampOm, Time};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(LampState {
    On,
    Off,
    Selected,
    Pending
});

pub struct StateLampSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    /// Overrides the shared switch.
    state: Option<LampState>,
}

impl Specimen for StateLampSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let mut active = shared.read(cx).active;
        cx.observe(&shared, move |specimen: &mut Self, shared, cx| {
            // A flip of the shared switch shows, unless the lamp was given another state.
            let next = shared.read(cx).active;
            if std::mem::replace(&mut active, next) != next
                && matches!(specimen.state, Some(LampState::On | LampState::Off))
            {
                specimen.state = None;
            }
            cx.notify();
        })
        .detach();
        Self {
            menu: Menu::readout(&["Word", "Elapsed"], &shared, cx).starts_with(&["Word"], cx),
            shared,
            state: None,
        }
    }
}

impl Render for StateLampSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self
            .state
            .unwrap_or_else(|| self.shared.read(cx).active.into());
        let menu = self.menu.read(cx);
        let om = StateLampOm::new()
            .word(menu.on("Word"))
            .elapsed(menu.on("Elapsed").then(|| Time::elapsed(0)));
        let choose = cx.listener(|specimen, state: &LampState, _, cx| {
            specimen.state = Some(*state);
            cx.notify();
        });
        stack()
            .child(choices("State", state, choose))
            .child(self.menu.clone())
            .child(StateLamp::new(state).om(om))
    }
}
