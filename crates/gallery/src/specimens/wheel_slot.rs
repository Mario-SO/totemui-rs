use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{WheelSlot, WheelSlotEdge, WheelSlotOm, WheelSlotState};

use super::Specimen;
use crate::chrome::{Menu, choices, named, setting, stack};
use crate::shared::Shared;

named!(WheelSlotState { Selected, Idle });
named!(WheelSlotEdge { Square, Notched });

pub struct WheelSlotSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    state: WheelSlotState,
    edge: WheelSlotEdge,
    pinned: bool,
}

impl Specimen for WheelSlotSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Pinned"], &shared, cx),
            shared,
            state: WheelSlotState::Selected,
            edge: WheelSlotEdge::Square,
            pinned: false,
        }
    }
}

impl Render for WheelSlotSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pinned = self.pinned || self.menu.read(cx).on("Pinned");
        let slot = WheelSlot::new(self.shared.read(cx).direction.to_uppercase())
            .state(self.state)
            .edge(self.edge)
            .om(WheelSlotOm::new().pinned(pinned));
        let choose_state = cx.listener(|specimen, state: &WheelSlotState, _, cx| {
            specimen.state = *state;
            cx.notify();
        });
        let choose_edge = cx.listener(|specimen, edge: &WheelSlotEdge, _, cx| {
            specimen.edge = *edge;
            cx.notify();
        });
        let pin = cx.listener(|specimen, pinned: &bool, _, cx| {
            specimen.pinned = *pinned;
            cx.notify();
        });
        stack()
            .child(choices("State", self.state, choose_state))
            .child(choices("Edge", self.edge, choose_edge))
            .child(setting("pin", "PINNED", self.pinned, pin))
            .child(self.menu.clone())
            .child(slot)
    }
}
