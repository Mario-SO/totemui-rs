use gpui::{Context, Entity, IntoElement, ParentElement, Render, SharedString, Window};
use totemui::{Globe, GlobeBlip, GlobeOm, GlobeProjection, GlobeRoute, Tone};

use super::Specimen;
use crate::chrome::{Menu, choices, named, specimen, stack};
use crate::shared::Shared;

named!(GlobeProjection { Globe, Flat });

/// Madrid, and where its routes lead.
fn cities() -> [GlobeBlip; 5] {
    [
        GlobeBlip::new("mad", (40.4, -3.7))
            .tag("MAD")
            .label("Madrid")
            .tone(Tone::Pink),
        GlobeBlip::new("nyc", (40.7, -74.0))
            .tag("NYC")
            .label("New York")
            .tone(Tone::Blue),
        GlobeBlip::new("gru", (-23.5, -46.6))
            .tag("GRU")
            .label("São Paulo")
            .tone(Tone::Red),
        GlobeBlip::new("nbo", (-1.3, 36.8))
            .tag("NBO")
            .label("Nairobi"),
        GlobeBlip::new("sin", (1.4, 103.8))
            .tag("SIN")
            .label("Singapore")
            .tone(Tone::Blue),
    ]
}

pub struct GlobeSpecimen {
    shared: Entity<Shared>,
    /// A flat map has an axis where a globe has a dial.
    round: Entity<Menu>,
    flat: Entity<Menu>,
    projection: GlobeProjection,
    region: Option<SharedString>,
    city: SharedString,
}

impl Specimen for GlobeSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            round: Menu::readout(&["Tags", "Coordinates", "Dial"], &shared, cx),
            flat: Menu::readout(&["Tags", "Coordinates", "Axis"], &shared, cx),
            shared,
            projection: GlobeProjection::Globe,
            region: None,
            city: "mad".into(),
        }
    }
}

impl Render for GlobeSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (menu, size) = match self.projection {
            GlobeProjection::Globe => (&self.round, 184.0),
            GlobeProjection::Flat => (&self.flat, 256.0),
        };
        let menu = menu.clone();
        let parts = menu.read(cx);
        let om = GlobeOm::new()
            .tags(parts.on("Tags"))
            .coordinates(parts.on("Coordinates"))
            .dial(parts.on("Dial"))
            .axis(parts.on("Axis"));
        let cities = cities();
        let routes = cities[1..].iter().map(|city| city.id.clone());
        let globe = Globe::new("globe")
            .clock(&self.shared.read(cx).clock)
            .projection(self.projection)
            .size(size)
            .drag(true)
            .routes(routes.map(|city| GlobeRoute::new("mad", city)))
            .blips(cities)
            .selected(Some(&self.city))
            .on_selected_change(cx.listener(|specimen, city: &SharedString, _, cx| {
                specimen.city = city.clone();
                cx.notify();
            }))
            .region(self.region.as_deref())
            .on_region_change(cx.listener(|specimen, region: &SharedString, _, cx| {
                specimen.region = Some(region.clone());
                cx.notify();
            }))
            .om(om);
        let choose = cx.listener(|specimen, projection: &GlobeProjection, _, cx| {
            specimen.projection = *projection;
            cx.notify();
        });
        stack()
            .child(choices("Projection", self.projection, choose))
            .child(menu)
            .child(specimen(globe))
    }
}
