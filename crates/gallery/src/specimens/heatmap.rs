use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{Face, Heatmap, HeatmapOm, HeatmapRow, prelude::*};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, stack};
use crate::shared::Shared;

fn hours() -> impl Iterator<Item = String> {
    (0..12).map(|index| format!("{:02}", 2 * index))
}

fn traffic(day: f64) -> Vec<f64> {
    let load = |hour: f64| {
        let wave = 96.0 * ((hour - 1.5) / 3.4).sin() - day * 7.0;
        (wave + 14.0 * (hour * 3.0 + day * 5.0).sin()).max(0.0)
    };
    (0..12).map(|hour| load(f64::from(hour)).round()).collect()
}

pub struct HeatmapSpecimen {
    menu: Entity<Menu>,
    tone: Face,
}

impl Specimen for HeatmapSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Labels", "Key"], &shared, cx).starts_with(&["Labels"], cx),
            tone: Face::Blue,
        }
    }
}

impl Render for HeatmapSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let days = ["MON", "TUE", "WED", "THU", "FRI"].into_iter().zip(0..);
        let rows = days.map(|(name, day)| HeatmapRow::new(name, name, traffic(f64::from(day))));
        let menu = self.menu.read(cx);
        let om = HeatmapOm::new()
            .labels(menu.on("Labels"))
            .columns(2)
            .key(menu.on("Key"));
        let choose = cx.listener(|specimen, tone: &Face, _, cx| {
            specimen.tone = *tone;
            cx.notify();
        });
        stack()
            .child(choices("Tone", self.tone, choose))
            .child(self.menu.clone())
            .child(
                Heatmap::new("Traffic by hour", rows, hours())
                    .tone(self.tone)
                    .cell(18.0)
                    .om(om)
                    .id("traffic"),
            )
    }
}
