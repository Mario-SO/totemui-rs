use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Binding, Face, Live, LiveState, Switch, SwitchOm, Time};

use super::Specimen;
use crate::chrome::{Menu, choices, named, specimen, stack};
use crate::shared::Shared;

#[derive(Clone, Copy)]
enum Position {
    On,
    Off,
}

named!(Position { On, Off });

pub struct SwitchSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
}

impl Specimen for SwitchSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Label", "Binding", "State", "Activity", "Effect", "Last"];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            shared,
        }
    }
}

impl SwitchSpecimen {
    fn set(&mut self, active: bool, cx: &mut Context<Self>) {
        self.shared.update(cx, |shared, cx| {
            shared.active = active;
            cx.notify();
        });
    }
}

impl Render for SwitchSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.shared.read(cx).active;
        let (position, activity) = if active {
            (Position::On, LiveState::Live)
        } else {
            (Position::Off, LiveState::Offline)
        };
        let menu = self.menu.read(cx);
        let om = SwitchOm::new()
            .label(menu.on("Label"))
            .binding(
                menu.on("Binding")
                    .then(|| Binding::key("K").face(Face::Green)),
            )
            .state(menu.on("State"))
            .activity(menu.on("Activity").then(|| Live::new(activity)))
            .effect(menu.on("Effect").then_some("CHANNEL"))
            .last_change(menu.on("Last").then(|| Time::elapsed(0)));
        let monitor = Switch::new("monitor", "MONITOR", active)
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, active: &bool, _, cx| specimen.set(*active, cx)))
            .om(om);
        stack()
            .child(choices(
                "Position",
                position,
                cx.listener(|specimen, position: &Position, _, cx| {
                    specimen.set(matches!(position, Position::On), cx);
                }),
            ))
            .child(self.menu.clone())
            .child(specimen(monitor))
    }
}
