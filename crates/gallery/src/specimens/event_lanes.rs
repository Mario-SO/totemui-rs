use std::rc::Rc;

use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{EventLanes, EventLanesOm, LaneDensity, LaneEvent, LaneTrack, MarkerShape, Tone};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(LaneDensity { Full, Sparse });

/// Four tracks of a minute. Three in four hats are detail.
pub fn tracks() -> Rc<[LaneTrack]> {
    let square = |time: u32| LaneEvent::new(time, MarkerShape::Square);
    let dot = |time: u32| LaneEvent::new(time, MarkerShape::Dot);
    let hat = (0..29)
        .map(|index| LaneEvent::new(2 * (index + 1), MarkerShape::Tick).detail(index % 4 != 3));
    [
        LaneTrack::new("kick", "KCK", [4, 12, 20, 28, 36, 44, 52].map(square)),
        LaneTrack::new("snare", "SNR", [8, 16, 32, 40, 56].map(dot)),
        LaneTrack::new("hat", "HAT", hat),
        LaneTrack::new(
            "cue",
            "CUE",
            [12, 36, 53].map(|time| dot(time).tone(Tone::Green)),
        ),
    ]
    .into()
}

pub struct EventLanesSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    tracks: Rc<[LaneTrack]>,
    density: LaneDensity,
}

impl Specimen for EventLanesSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Playhead", "Labels"];
        Self {
            menu: Menu::readout(&parts, &shared, cx).starts_with(&parts, cx),
            shared,
            tracks: tracks(),
            density: LaneDensity::Full,
        }
    }
}

impl Render for EventLanesSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playhead = self.shared.read(cx).playhead;
        let menu = self.menu.read(cx);
        let om = EventLanesOm::new()
            .playhead(menu.on("Playhead").then_some(playhead))
            .labels(menu.on("Labels"));
        let lanes = EventLanes::new(self.tracks.clone(), (0.0, 60.0))
            .density(self.density)
            .om(om);
        let choose = cx.listener(|specimen, density: &LaneDensity, _, cx| {
            specimen.density = *density;
            cx.notify();
        });
        stack()
            .child(choices("Density", self.density, choose))
            .child(self.menu.clone())
            .child(lanes)
    }
}
