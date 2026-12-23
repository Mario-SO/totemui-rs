use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Binding, BindingInput, Face, Interval, RangeSelector, RangeSelectorOm, Sparkline};

use super::Specimen;
use crate::chrome::{Menu, specimen, stack};
use crate::shared::Shared;

pub struct RangeSelectorSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
}

impl Specimen for RangeSelectorSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = [
            "Label",
            "Endpoints",
            "Span",
            "Scale",
            "Distribution",
            "Binding",
        ];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            shared,
        }
    }
}

impl Render for RangeSelectorSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let shared = self.shared.read(cx);
        let distribution = || Sparkline::new(shared.samples.clone());
        let binding = || Binding::new(BindingInput::Key, ["←", "→"]).face(Face::Blue);
        let om = RangeSelectorOm::new()
            .label(menu.on("Label"))
            .endpoints(menu.on("Endpoints"))
            .span(menu.on("Span"))
            .scale(menu.on("Scale"))
            .distribution(menu.on("Distribution").then(distribution))
            .binding(menu.on("Binding").then(binding));
        let range = RangeSelector::new("loop", "LOOP", shared.range)
            .range(0, 60)
            .min_span(1)
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, range: &Interval, _, cx| {
                specimen.shared.update(cx, |shared, cx| {
                    shared.range = *range;
                    cx.notify();
                });
            }))
            .om(om);
        stack().child(self.menu.clone()).child(specimen(range))
    }
}
