use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Counter, CounterLayout, CounterOm};

use super::Specimen;
use crate::chrome::{Menu, choices, named, stack};
use crate::shared::Shared;

named!(CounterLayout { Inline, Stacked });

pub struct CounterSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    layout: CounterLayout,
}

impl Specimen for CounterSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Remaining"], &shared, cx),
            shared,
            layout: CounterLayout::Inline,
        }
    }
}

impl Render for CounterSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shared = self.shared.read(cx);
        // Hits on the trigger pad take over from the seed.
        let current = if shared.hits > 0 {
            shared.hits
        } else {
            shared.used
        };
        let counter = Counter::new(current, 1000)
            .layout(self.layout)
            .om(CounterOm::new().remaining(self.menu.read(cx).on("Remaining")));
        let choose = cx.listener(|specimen, layout: &CounterLayout, _, cx| {
            specimen.layout = *layout;
            cx.notify();
        });
        stack()
            .child(choices("Layout", self.layout, choose))
            .child(self.menu.clone())
            .child(counter)
    }
}
