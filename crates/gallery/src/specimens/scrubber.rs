use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{
    Binding, BindingInput, Face, Interval, MarkerShape, Scrubber, ScrubberMarker, ScrubberOm,
};

use super::Specimen;
use crate::chrome::{Menu, specimen, stack};
use crate::shared::Shared;

pub struct ScrubberSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
}

impl Specimen for ScrubberSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Label", "Timecode", "Markers", "Buffer", "Scale", "Binding"];
        Self {
            menu: Menu::signal(&parts, &shared, cx),
            shared,
        }
    }
}

impl Render for ScrubberSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let markers = || {
            vec![
                ScrubberMarker::new(12, MarkerShape::Square),
                ScrubberMarker::new(36, MarkerShape::Dot),
            ]
        };
        let binding = || Binding::new(BindingInput::Key, ["←", "→"]).face(Face::Blue);
        let om = ScrubberOm::new()
            .label(menu.on("Label"))
            .timecode(menu.on("Timecode"))
            .markers(menu.on("Markers").then(markers))
            .buffered_range(menu.on("Buffer").then_some(Interval::new(0.0, 48.0)))
            .scale(menu.on("Scale"))
            .binding(menu.on("Binding").then(binding));
        let seek = Scrubber::new("seek", "SEEK", self.shared.read(cx).playhead, 60)
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, playhead: &f64, _, cx| {
                specimen.shared.update(cx, |shared, cx| {
                    shared.playhead = *playhead;
                    cx.notify();
                });
            }))
            .om(om);
        stack().child(self.menu.clone()).child(specimen(seek))
    }
}
