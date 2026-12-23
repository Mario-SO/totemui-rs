use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Scope, ScopeOm, ScopeSweep};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::{Shared, targets};

#[derive(Clone, Copy)]
enum Sweep {
    Scanning,
    Still,
}

named!(Sweep { Scanning, Still });

pub struct ScopeSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    sweep: Sweep,
}

impl Specimen for ScopeSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Tags", "Range", "Caption"], &shared, cx)
                .starts_with(&["Range"], cx),
            shared,
            sweep: Sweep::Scanning,
        }
    }
}

impl Render for ScopeSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = ScopeOm::new()
            .tags(menu.on("Tags"))
            .range_grid(menu.on("Range"))
            .caption(menu.on("Caption"));
        let scope = Scope::new("scope", targets())
            .clock(&self.shared.read(cx).clock)
            .sweep(match self.sweep {
                Sweep::Scanning => ScopeSweep::Scanning,
                Sweep::Still => ScopeSweep::Still,
            })
            .om(om);
        let choose = cx.listener(|specimen, sweep: &Sweep, _, cx| {
            specimen.sweep = *sweep;
            cx.notify();
        });
        stack()
            .child(choices("Sweep", self.sweep, choose))
            .child(self.menu.clone())
            .child(scope)
    }
}
