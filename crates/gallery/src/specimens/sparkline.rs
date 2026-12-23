use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Plot, Sparkline, SparklineOm};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(Plot {
    Line,
    Stepped,
    Bars,
    Filled
});

pub struct SparklineSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    plot: Plot,
}

impl Specimen for SparklineSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Window", "Latest", "Extrema"], &shared, cx)
                .starts_with(&["Latest"], cx),
            shared,
            plot: Plot::Line,
        }
    }
}

impl Render for SparklineSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = SparklineOm::new()
            .window(menu.on("Window").then_some("10s"))
            .latest(menu.on("Latest"))
            .extrema(menu.on("Extrema"));
        let samples = self.shared.read(cx).samples.clone();
        let choose = cx.listener(|specimen, plot: &Plot, _, cx| {
            specimen.plot = *plot;
            cx.notify();
        });
        stack()
            .child(choices("Plot", self.plot, choose))
            .child(self.menu.clone())
            .child(Sparkline::new(samples).plot(self.plot).om(om))
    }
}
