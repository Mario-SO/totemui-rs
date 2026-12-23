use std::rc::Rc;

use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Chart, ChartOm, ChartSeries, Part, Plot, Scale};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

/// The plots that suit several series. Bars would hide each other.
#[derive(Clone, Copy, PartialEq)]
enum Lines {
    Line,
    Stepped,
    Filled,
}

named!(Lines {
    Line,
    Stepped,
    Filled
});

impl Lines {
    fn plot(self) -> Plot {
        match self {
            Self::Line => Plot::Line,
            Self::Stepped => Plot::Stepped,
            Self::Filled => Plot::Filled,
        }
    }
}

fn load() -> Rc<[ChartSeries]> {
    let samples = |level: fn(f64) -> f64| -> Rc<[f64]> {
        (0..48_u8).map(|index| level(f64::from(index))).collect()
    };
    let inward = samples(|i| 46.0 + 22.0 * (i / 5.0).sin() + 9.0 * (i * 1.9).sin());
    let outward = samples(|i| 32.0 + 14.0 * (i / 7.0 + 2.0).sin() + 5.0 * (i * 2.6).sin());
    [
        ChartSeries::new("in", "IN", inward),
        ChartSeries::new("out", "OUT", outward),
    ]
    .into()
}

pub struct ChartSpecimen {
    menu: Entity<Menu>,
    plot: Lines,
    load: Rc<[ChartSeries]>,
    cursor: Option<usize>,
}

impl Specimen for ChartSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Legend", "Scale", "Axis", "Grid", "Threshold"];
        Self {
            menu: Menu::readout(&parts, &shared, cx).starts_with(&parts[..4], cx),
            plot: Lines::Line,
            load: load(),
            cursor: None,
        }
    }
}

impl Render for ChartSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let scale = Part::with(|scale: Scale| scale.ticks([0.0, 50.0, 100.0]));
        let axis = Part::with(|axis: Scale| axis.ticks([-48.0, -24.0, 0.0]));
        let om = ChartOm::new()
            .legend(menu.on("Legend"))
            .scale(menu.on("Scale").then_some(scale))
            .axis(menu.on("Axis").then_some(axis))
            .grid(menu.on("Grid"))
            .threshold(menu.on("Threshold").then_some(80.0));
        let choose = cx.listener(|specimen, plot: &Lines, _, cx| {
            specimen.plot = *plot;
            cx.notify();
        });
        let read = cx.listener(|specimen, cursor: &Option<usize>, _, cx| {
            specimen.cursor = *cursor;
            cx.notify();
        });
        let chart = Chart::new("throughput", "Throughput", self.load.clone())
            .plot(self.plot.plot())
            .width(230.0)
            .height(90.0)
            .span((-48.0, 0.0))
            .cursor(self.cursor)
            .on_cursor_change(read)
            .format(|value| format!("{value:.0}"))
            .om(om);
        stack()
            .child(choices("Plot", self.plot, choose))
            .child(self.menu.clone())
            .child(chart)
    }
}
