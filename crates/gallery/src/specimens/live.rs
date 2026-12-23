use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Live, LiveOm, LiveState};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(LiveState {
    Live,
    Held,
    Offline
});

pub struct LiveSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    /// Overrides the shared playback, until that changes.
    state: Option<LiveState>,
}

impl Specimen for LiveSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let mut playback = shared.read(cx).playback;
        cx.observe(&shared, move |specimen: &mut Self, shared, cx| {
            let next = shared.read(cx).playback;
            if std::mem::replace(&mut playback, next) != next {
                specimen.state = None;
            }
            cx.notify();
        })
        .detach();
        Self {
            menu: Menu::readout(&["Word"], &shared, cx).starts_with(&["Word"], cx),
            shared,
            state: None,
        }
    }
}

impl Render for LiveSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.unwrap_or_else(|| self.shared.read(cx).live());
        let om = LiveOm::new().word(self.menu.read(cx).on("Word"));
        let choose = cx.listener(|specimen, state: &LiveState, _, cx| {
            specimen.state = Some(*state);
            cx.notify();
        });
        stack()
            .child(choices("State", state, choose))
            .child(self.menu.clone())
            .child(Live::new(state).om(om))
    }
}
